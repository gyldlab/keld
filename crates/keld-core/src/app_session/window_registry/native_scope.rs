//! The existing Registry entry retains the source and current Runtime allocation.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use super::{
    CorrelationId, CreateOutcome, Entry, OriginalWindowResources, PendingWindowCall, Phase,
    WindowError, WindowOwner, WindowRef, WindowRegistry,
};
use crate::app_session::PrimaryCallerContext;
use keld_wv::WebviewId;
use keld_wv::renderer_contract::CheckedNativeDocumentLease;

pub(super) struct OriginalWindowBinding {
    resources: OriginalWindowResources,
    caller: Arc<AtomicBool>,
    native_offers_closed: bool,
    registered_document: Option<CheckedNativeDocumentLease>,
    pub(super) committed_document: Option<CheckedNativeDocumentLease>,
    pub(super) committed_published: bool,
    route_document: Option<CheckedNativeDocumentLease>,
}

impl OriginalWindowBinding {
    pub(super) fn source(&self) -> &Arc<keld_wv::resource_source::AdmittedWebAppSource> {
        &self.resources.source
    }

    pub(super) fn owns_caller(&self, caller: &PrimaryCallerContext) -> bool {
        Arc::ptr_eq(&self.caller, &caller.reader_stop)
    }
}

pub(super) fn adopt_original_binding(
    entry: &mut Entry,
    requested: Option<&OriginalWindowBinding>,
) -> Result<(), WindowError> {
    match (&mut entry.original, requested) {
        (None, None) => Ok(()),
        (Some(existing), Some(requested))
            if Arc::ptr_eq(&existing.resources.source, &requested.resources.source)
                && existing
                    .resources
                    .preload
                    .same_configuration(&requested.resources.preload) =>
        {
            if !Arc::ptr_eq(&existing.caller, &requested.caller) {
                existing.registered_document = None;
                existing.committed_document = None;
                existing.committed_published = false;
                existing.route_document = None;
                existing.caller = Arc::clone(&requested.caller);
            }
            Ok(())
        }
        _ => Err(WindowError::WrongOwner),
    }
}

impl WindowRegistry {
    pub(in crate::app_session) fn create_original_for_caller(
        &mut self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        size: (u32, u32),
        position: (Option<i32>, Option<i32>),
        resources: OriginalWindowResources,
    ) -> Result<CreateOutcome, WindowError> {
        self.create_with_resources(
            PendingWindowCall {
                owner: WindowOwner::new(caller.identity, caller.attempt),
                correlation,
            },
            size,
            position,
            Some(OriginalWindowBinding {
                resources,
                caller: Arc::clone(&caller.reader_stop),
                native_offers_closed: false,
                registered_document: None,
                committed_document: None,
                committed_published: false,
                route_document: None,
            }),
        )
    }

    /// Called with the canonical Runtime caller fence held. Opening is eligible
    /// for document-start registration; closing cannot admit new work.
    pub(in crate::app_session) fn current_original_binding(
        &self,
        caller: &PrimaryCallerContext,
        window: WindowRef,
    ) -> bool {
        self.checked_entry(WindowOwner::new(caller.identity, caller.attempt), window)
            .is_ok_and(|entry| {
                matches!(
                    entry.phase,
                    Phase::Opening(_) | Phase::Open(_) | Phase::ClosePending(_, _)
                ) && entry.original.as_ref().is_some_and(|binding| {
                    !binding.native_offers_closed && binding.owns_caller(caller)
                })
            })
    }

    /// The physical scope survives caller retirement until native release.
    pub(in crate::app_session) fn native_view_scope_status(
        &self,
        window: WindowRef,
    ) -> Option<bool> {
        let entry = self
            .entries
            .get(&window.id.0)
            .filter(|entry| entry.window == window)?;
        entry
            .original
            .as_ref()
            .map(|binding| binding.native_offers_closed)
    }

    pub(in crate::app_session) fn close_native_view_offers(&mut self, window: WindowRef) -> bool {
        let Some(binding) = self
            .entries
            .get_mut(&window.id.0)
            .filter(|entry| entry.window == window)
            .and_then(|entry| entry.original.as_mut())
        else {
            return false;
        };
        binding.native_offers_closed = true;
        true
    }

    /// Record only the physical native registration on the existing Entry.
    /// Caller holds the same Runtime fence as native CONTROL admission.
    pub(in crate::app_session) fn note_native_registration(
        &mut self,
        caller: &PrimaryCallerContext,
        view: WebviewId,
        document: &CheckedNativeDocumentLease,
    ) -> Result<(), WindowError> {
        if !document.is_current() {
            return Ok(());
        }
        self.require_ready()?;
        let owner = WindowOwner::new(caller.identity, caller.attempt);
        let entry = self
            .entries
            .values_mut()
            .find(|entry| entry.view() == Some(view))
            .ok_or(WindowError::StaleWindow)?;
        let binding = entry.original.as_mut().ok_or(WindowError::StaleWindow)?;
        if binding.native_offers_closed {
            return Ok(());
        }
        if !matches!(entry.phase, Phase::Open(_) | Phase::ClosePending(_, _))
            || document.stamp().view() != view
            || entry.owner != owner
            || !entry.owner_live
            || !Arc::ptr_eq(&binding.caller, &caller.reader_stop)
            || !document.belongs_to_source(&binding.resources.source)
        {
            return Err(WindowError::WrongOwner);
        }
        if let Some(previous) = &binding.registered_document
            && previous.is_current()
        {
            return previous
                .same_binding(document)
                .then_some(())
                .ok_or(WindowError::WrongOwner);
        }
        // The retained observation remains revocable and establishes neither
        // readiness nor authorization for a later message.
        binding.registered_document = Some(document.clone());
        Ok(())
    }
}

/// An observation retained by the existing Registry source. It becomes an
/// outcome only after the existing CONTROL ledger has paid for its custody.
pub(in crate::app_session) struct NativeRouteChange {
    pub(in crate::app_session) window: WindowRef,
    pub(in crate::app_session) caller: PrimaryCallerContext,
    pub(in crate::app_session) document: CheckedNativeDocumentLease,
    pub(in crate::app_session) ready: bool,
}

impl OriginalWindowBinding {
    fn joined_document(&self) -> Option<&CheckedNativeDocumentLease> {
        self.committed_published
            .then(|| self.observed_document())
            .flatten()
    }

    fn observed_document(&self) -> Option<&CheckedNativeDocumentLease> {
        let committed = self.committed_document.as_ref()?;
        let registered = self.registered_document.as_ref()?;
        (committed.is_current()
            && registered.is_current()
            && committed.same_binding(registered)
            && committed.belongs_to_source(self.source()))
        .then_some(committed)
    }
}

impl WindowRegistry {
    pub(in crate::app_session) fn native_route_is_joined(
        &self,
        caller: &PrimaryCallerContext,
        window: WindowRef,
        document: &CheckedNativeDocumentLease,
    ) -> bool {
        self.current_original_binding(caller, window)
            && self
                .entries
                .get(&window.id.0)
                .and_then(|entry| entry.original.as_ref())
                .and_then(OriginalWindowBinding::joined_document)
                .is_some_and(|joined| joined.same_binding(document))
    }

    /// A stopped caller still owns its original physical entry, but adoption,
    /// native close or replacement of this document irrevocably refuses it.
    pub(in crate::app_session) fn native_route_retirement_matches(
        &self,
        caller: &PrimaryCallerContext,
        window: WindowRef,
        document: &CheckedNativeDocumentLease,
    ) -> bool {
        self.entries.get(&window.id.0).is_some_and(|entry| {
            entry.window == window
                && entry.owner == WindowOwner::new(caller.identity, caller.attempt)
                && (!entry.owner_live
                    || caller
                        .reader_stop
                        .load(std::sync::atomic::Ordering::Acquire))
                && matches!(entry.phase, Phase::Open(_) | Phase::ClosePending(_, _))
                && entry.original.as_ref().is_some_and(|binding| {
                    !binding.native_offers_closed
                        && binding.owns_caller(caller)
                        && binding.committed_published
                        && document.is_current()
                        && document.belongs_to_source(binding.source())
                        && binding
                            .registered_document
                            .as_ref()
                            .is_some_and(|registered| registered.same_binding(document))
                        && binding
                            .committed_document
                            .as_ref()
                            .is_some_and(|committed| committed.same_binding(document))
                })
        })
    }

    /// Caller holds shutdown -> current -> Registry. Current subscription is a
    /// separate completed-writer fact supplied by this same `WindowSession`.
    pub(in crate::app_session) fn next_native_route(
        &mut self,
        current: Option<&PrimaryCallerContext>,
        subscribed: Option<WindowOwner>,
    ) -> Option<NativeRouteChange> {
        for entry in self.entries.values_mut() {
            let Some(binding) = entry.original.as_mut() else {
                continue;
            };
            if binding.native_offers_closed
                || !matches!(entry.phase, Phase::Open(_) | Phase::ClosePending(_, _))
            {
                // Only metadata is forgotten. Any already paid outcome remains
                // in its producer/channel/native owner until actual disposal.
                binding.route_document = None;
                continue;
            }
            if binding
                .route_document
                .as_ref()
                .is_some_and(|document| !document.is_current())
            {
                binding.route_document = None;
            }
            let caller = PrimaryCallerContext {
                identity: entry.owner.identity,
                attempt: entry.owner.attempt,
                reader_stop: Arc::clone(&binding.caller),
            };
            let live = !self.ending
                && entry.owner_live
                && !caller
                    .reader_stop
                    .load(std::sync::atomic::Ordering::Acquire)
                && current.is_some_and(|current| {
                    current.identity == caller.identity
                        && current.attempt == caller.attempt
                        && Arc::ptr_eq(&current.reader_stop, &caller.reader_stop)
                });
            let joined = (live && subscribed == Some(entry.owner))
                .then(|| binding.joined_document())
                .flatten();
            if let Some(previous) = binding.route_document.as_ref() {
                if joined.is_some_and(|document| document.same_binding(previous)) {
                    continue;
                }
                if !entry.owner_live
                    || caller
                        .reader_stop
                        .load(std::sync::atomic::Ordering::Acquire)
                {
                    return Some(NativeRouteChange {
                        window: entry.window,
                        caller,
                        document: previous.clone(),
                        ready: false,
                    });
                }
            } else if let Some(document) = joined {
                return Some(NativeRouteChange {
                    window: entry.window,
                    caller,
                    document: document.clone(),
                    ready: true,
                });
            }
        }
        None
    }

    /// Mark only after the paid original has entered the retained outcome
    /// source, in the same uninterrupted Registry cut as selection.
    pub(in crate::app_session) fn native_route_retained(&mut self, route: &NativeRouteChange) {
        if let Some(binding) = self
            .entries
            .get_mut(&route.window.id.0)
            .filter(|entry| entry.window == route.window)
            .and_then(|entry| entry.original.as_mut())
        {
            binding.route_document = route.ready.then(|| route.document.clone());
        }
    }
}

#[cfg(all(test, keld_core_native_renderer_main))]
impl WindowRegistry {
    /// Test observation of actual retained facts; this grants no admission.
    pub(in crate::app_session) fn native_route_observation_for_test(
        &self,
        caller: &PrimaryCallerContext,
        window: WindowRef,
        document: &CheckedNativeDocumentLease,
    ) -> Option<(bool, bool)> {
        let entry = self
            .checked_entry(WindowOwner::new(caller.identity, caller.attempt), window)
            .ok()?;
        let binding = entry
            .original
            .as_ref()
            .filter(|binding| binding.owns_caller(caller))?;
        let joined = binding
            .observed_document()
            .is_some_and(|observed| observed.same_binding(document));
        Some((joined, binding.committed_published))
    }
}

/// Trusted source mapping retained by the one existing physical Registry entry.
/// Capturing it grants no later effect; final admission repeats the live cut.
pub(in crate::app_session) struct NativeDeliveryRoute {
    pub(in crate::app_session) window: WindowRef,
    pub(in crate::app_session) document: CheckedNativeDocumentLease,
    pub(in crate::app_session) source: Arc<keld_wv::resource_source::AdmittedWebAppSource>,
}

impl WindowRegistry {
    pub(in crate::app_session) fn native_delivery_route(
        &self,
        caller: &PrimaryCallerContext,
        view: WebviewId,
    ) -> Option<NativeDeliveryRoute> {
        let entry = self
            .entries
            .values()
            .find(|entry| entry.view() == Some(view))?;
        let binding = entry.original.as_ref()?;
        let document = binding.joined_document()?;
        if !self.native_route_is_joined(caller, entry.window, document) {
            return None;
        }
        Some(NativeDeliveryRoute {
            window: entry.window,
            document: document.clone(),
            source: Arc::clone(binding.source()),
        })
    }
}
