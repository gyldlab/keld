//! Retain one actual Core route control through the existing native post owner.
//! Admission changes local route metadata only. It proves no delivery or Ready.
use super::control::NativeOperation;
use super::current::Action;
use super::post::{PostAuthority, PostResult, PreparedControl};
use super::state::State;
use super::{OriginalBridge, WvError, failure};
use crate::WebviewId;
use crate::native_document::NativeDocumentOwner;
use crate::renderer_bridge::{NativeControlReservation, RendererBridgeOutcome};
use crate::renderer_contract::CheckedNativeDocumentLease;
use crate::wv_link::HostRendererMessage;

/// The unchanged received value precedes all storage reservations at disposal.
/// No successor lookup, replacement CONTROL slot, or synthesized outcome exists.
pub(super) struct RouteControl {
    outcome: RendererBridgeOutcome,
    document: CheckedNativeDocumentLease,
    epoch: [u8; 32],
    prepared: Option<PreparedControl>,
    returned_charge: Option<NativeControlReservation>,
}

impl RouteControl {
    fn new(
        outcome: RendererBridgeOutcome,
        document: CheckedNativeDocumentLease,
        epoch: [u8; 32],
    ) -> Self {
        Self {
            outcome,
            document,
            epoch,
            prepared: None,
            returned_charge: None,
        }
    }

    /// Shape defects stay distinct from a known-unentered stale operation.
    fn validate_shape(outcome: &RendererBridgeOutcome, view: WebviewId) -> Result<(), WvError> {
        let RendererBridgeOutcome::RouteState {
            webview,
            navigation,
            ready,
            retirement,
            control,
            ..
        } = outcome
        else {
            return Err(failure(
                "native route owner requires an actual route outcome",
            ));
        };
        if *webview != view
            || *navigation == 0
            || *navigation > u64::from(u32::MAX)
            || control.is_none()
            || (*ready && retirement.is_some())
        {
            return Err(failure(
                "route outcome has invalid target or CONTROL custody",
            ));
        }
        Ok(())
    }

    /// The pending value has never entered this native position. Only its own
    /// stale/terminal observation can release the original charge without a post.
    fn cancel_stale_pending(
        pending: &mut Option<RendererBridgeOutcome>,
        view: WebviewId,
        owner: &NativeDocumentOwner,
        state: &State,
        terminal: bool,
    ) -> Result<bool, WvError> {
        let Some(outcome) = pending.as_ref() else {
            return Ok(false);
        };
        Self::validate_shape(outcome, view)?;
        let RendererBridgeOutcome::RouteState {
            navigation,
            role,
            retirement,
            ..
        } = outcome
        else {
            return Err(failure(
                "native route owner requires an actual route outcome",
            ));
        };
        let generation = owner.generation().map(u64::from);
        if generation.is_some_and(|current| *navigation > current) {
            return Err(failure(
                "route outcome names an unobserved native generation",
            ));
        }
        let cancelled = terminal
            || generation.is_none_or(|current| *navigation < current)
            || (retirement.is_none() && !role.is_live())
            || (retirement.is_some()
                && state
                    .binding
                    .route_role()
                    .is_none_or(|current| !current.same_role(role)));
        if cancelled {
            drop(pending.take());
        }
        Ok(cancelled)
    }

    /// Borrowed prevalidation cannot consume the input or change route state.
    /// The load creator is not the successor's canonical current-role authority.
    fn validate(
        outcome: &RendererBridgeOutcome,
        view: WebviewId,
        owner: &NativeDocumentOwner,
        state: &State,
        document: &CheckedNativeDocumentLease,
        epoch: &[u8; 32],
    ) -> Result<(), WvError> {
        Self::validate_shape(outcome, view)?;
        let RendererBridgeOutcome::RouteState {
            navigation,
            ready,
            role,
            ..
        } = outcome
        else {
            return Err(failure(
                "native route owner requires an actual route outcome",
            ));
        };
        if document.stamp().view() != view
            || u64::from(document.stamp().observed_generation()) != *navigation
            || !state.matches(owner, document, epoch, false)
            || (!*ready
                && state
                    .binding
                    .route_role()
                    .is_none_or(|current| !current.same_role(role)))
        {
            return Err(failure(
                "route outcome lacks exact native role or document custody",
            ));
        }
        Ok(())
    }

    /// Called only by `PreparedControl`'s final entry closure under its canonical
    /// Core fence and the SAME native document's `begin_post_with` admission.
    fn commit_entry(
        outcome: &RendererBridgeOutcome,
        captured: &CheckedNativeDocumentLease,
        captured_epoch: &[u8; 32],
        state: &mut State,
        owner: &NativeDocumentOwner,
        lease: &CheckedNativeDocumentLease,
        epoch: &[u8; 32],
    ) -> bool {
        let RendererBridgeOutcome::RouteState {
            navigation,
            ready,
            role,
            ..
        } = outcome
        else {
            return false;
        };
        if !captured.same_binding(lease)
            || captured_epoch != epoch
            || !state.matches(owner, lease, epoch, false)
        {
            return false;
        }
        state
            .binding
            .observe_route(owner, *navigation, *ready, role.clone())
    }

    pub(super) fn dispose_if_quiescent(&mut self) -> Action {
        if let Some(prepared) = self.prepared.take() {
            match prepared.into_charge_after_close() {
                Ok(charge) => self.returned_charge = Some(charge),
                Err(retained) => {
                    self.prepared = Some(retained);
                    return Action::Keep;
                }
            }
        }
        Action::Dispose
    }

    fn prepare(&mut self) -> Result<(), WvError> {
        if self.prepared.is_some() {
            return Ok(());
        }
        let RendererBridgeOutcome::RouteState {
            ready,
            role,
            retirement,
            control,
            ..
        } = &mut self.outcome
        else {
            return Err(failure("retained route control changed its kind"));
        };
        let epoch =
            std::str::from_utf8(&self.epoch).map_err(|_| failure("route epoch is not UTF-8"))?;
        let authority = retirement.as_ref().map_or_else(
            || PostAuthority::Current(role.clone()),
            |permit| PostAuthority::RetiredRoute(permit.clone()),
        );
        let charge = control
            .take()
            .ok_or_else(|| failure("route publication lost its original CONTROL charge"))?;
        match PreparedControl::prepare(
            &HostRendererMessage::RouteState { ready: *ready },
            epoch,
            self.document.clone(),
            authority,
            charge,
        ) {
            Ok(prepared) => self.prepared = Some(prepared),
            Err(error) => {
                *control = Some(error.charge);
                return Err(failure(error.detail));
            }
        }
        Ok(())
    }

    pub(super) fn drive(&mut self, bridge: &OriginalBridge) -> Result<Action, WvError> {
        let RendererBridgeOutcome::RouteState {
            role, retirement, ..
        } = &self.outcome
        else {
            return Err(failure("retained route control changed its kind"));
        };
        if bridge.retired.get()
            || bridge.faulted.get()
            || !self.document.is_current()
            || (retirement.is_none() && !role.is_live())
        {
            return Ok(self.dispose_if_quiescent());
        }
        self.prepare()?;
        // Keep the carrier in this retained operation even if a fence or
        // callback unwinds. NativePosition restores this SAME operation.
        let prepared = self
            .prepared
            .as_mut()
            .ok_or_else(|| failure("prepared route control disappeared"))?;
        let outcome = &self.outcome;
        let captured = &self.document;
        let captured_epoch = &self.epoch;
        let result = prepared.post_with_entry(&bridge.resource, &mut |lease, epoch, owner| {
            let Ok(mut state) = bridge.state.try_borrow_mut() else {
                return false;
            };
            !bridge.retired.get()
                && !bridge.faulted.get()
                && Self::commit_entry(
                    outcome,
                    captured,
                    captured_epoch,
                    &mut state,
                    owner,
                    lease,
                    epoch,
                )
        });
        match result {
            PostResult::Returned(Ok(()))
            | PostResult::AlreadyReturned
            | PostResult::NotAdmitted => Ok(self.dispose_if_quiescent()),
            PostResult::Returned(Err(_)) => Err(failure("native route CONTROL returned a failure")),
            PostResult::OutcomeUnknown => Err(failure(
                "native route CONTROL return is unproved; custody retained",
            )),
        }
    }
}

impl OriginalBridge {
    pub(in crate::webview2) fn try_attach_route_outcome(
        &self,
        pending: &mut Option<RendererBridgeOutcome>,
    ) -> Result<bool, WvError> {
        if self.driving.get()
            || self.capturing.get()
            || self.installing.get()
            || self.callback_depth.get() != Some(0)
        {
            return Ok(false);
        }
        let (document, epoch) = {
            let nav = self
                .navigation
                .try_borrow()
                .map_err(|_| failure("route capture document owner is borrowed"))?;
            let state = self
                .state
                .try_borrow()
                .map_err(|_| failure("route capture binding is borrowed"))?;
            if RouteControl::cancel_stale_pending(
                pending,
                self.id,
                nav.document(),
                &state,
                self.retired.get()
                    || self.faulted.get()
                    || self.resource.actual_post_controller_closed(),
            )? {
                return Ok(true);
            }
            if !self.current.is_empty() {
                return Ok(false);
            }
            let Some(outcome) = pending.as_ref() else {
                return Ok(false);
            };
            // Preserve existing startup publication order. The same pending
            // outcome stays with SelectedRenderer until AppRegistered returns.
            if state
                .startup
                .as_ref()
                .is_none_or(|receipt| !receipt.received(&state.binding, nav.document()))
            {
                return Ok(false);
            }
            let document = nav
                .current_document()
                .ok_or_else(|| failure("route capture has no exact native document"))?;
            let epoch = state.epoch()?;
            RouteControl::validate(outcome, self.id, nav.document(), &state, &document, &epoch)?;
            (document, epoch)
        };
        // No fallible/native step occurs after prevalidation. Busy/reentered
        // attachment leaves the exact received outcome and its token untouched.
        Ok(self.current.attach(pending, |outcome| {
            NativeOperation::Route(RouteControl::new(outcome, document, epoch))
        }))
    }
}

#[cfg(test)]
mod tests;
