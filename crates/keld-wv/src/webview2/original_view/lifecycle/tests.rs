//! Real bridge/controller custody with one queued CONTROL storage owner.
//! The release probe models only Core accounting; it is not a Core ledger test.
#![forbid(unsafe_code)]

use super::super::{OriginalBridge, OriginalView, ViewInputs, failure};
use crate::preload_image::AppPreloadBudget;
use crate::renderer_bridge::{
    NativeControlCharge, NativeControlReservation, RendererBridgeEndpoint, RendererBridgeOutcome,
    RendererControlOwner, RendererRoleWitness,
};
use crate::resource_source::windows::tests::Fixture;
use crate::webview2::original_callbacks::NavigationCallbacks;
use crate::webview2::original_load::{LoadDispatch, PreparedNativeLoad};
use crate::webview2::original_resource::{ResourceSession, ResourceView};
use crate::webview2::{
    PROFILE_LAUNCH_DEADLINE, WebView2Engine, check_launch_deadline, milliseconds_until,
    pump_message_or_handle,
};
use crate::{
    NativeNavigationContext, OriginalEntryQuery, OriginalNavigationFact, WebviewId, WvError,
};
use sha2::{Digest as _, Sha256};
use std::cell::Cell;
use std::num::NonZeroU64;
use std::rc::Rc;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc,
};
use std::time::Instant;

#[derive(Default)]
struct Storage {
    closed: AtomicBool,
    outstanding: AtomicUsize,
    released: AtomicUsize,
    unexpected_extension: AtomicBool,
}

struct StorageOwner(Arc<Storage>);
impl RendererControlOwner for StorageOwner {
    fn has_native_view_scope(&self) -> bool {
        !self.0.closed.load(Ordering::Acquire)
    }

    fn close_native_offers(&self) -> bool {
        self.0.closed.store(true, Ordering::Release);
        true
    }

    fn native_storage_is_quiescent(&self) -> bool {
        self.0.closed.load(Ordering::Acquire) && self.0.outstanding.load(Ordering::Acquire) == 0
    }

    fn try_reserve_native_control(
        &self,
        _encoded_bytes: usize,
        _accounted_bytes: usize,
    ) -> Option<NativeControlReservation> {
        if self.0.closed.load(Ordering::Acquire)
            || self
                .0
                .outstanding
                .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
        {
            return None;
        }
        Some(NativeControlReservation::from_owner(Charge(Arc::clone(
            &self.0,
        ))))
    }
}

struct Charge(Arc<Storage>);
impl NativeControlCharge for Charge {
    fn try_extend(&self, _: usize, _: usize) -> bool {
        self.0.unexpected_extension.store(true, Ordering::Release);
        false
    }

    fn try_extend_storage(&self, _: usize, _: usize) -> bool {
        self.0.unexpected_extension.store(true, Ordering::Release);
        false
    }
}
impl Drop for Charge {
    fn drop(&mut self) {
        assert_eq!(self.0.outstanding.fetch_sub(1, Ordering::AcqRel), 1);
        self.0.released.fetch_add(1, Ordering::AcqRel);
    }
}

impl OriginalView {
    pub(in crate::webview2) fn queued_route_close_fixture(
        engine: &WebView2Engine,
        id: WebviewId,
    ) -> Result<(), WvError> {
        let fixture = Fixture::new();
        let source = fixture.source_arc();
        let proxy = engine.creation_event_loop()?.create_proxy();
        let session = ResourceSession::new(
            Arc::clone(&source),
            proxy.clone(),
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            None,
        )?;
        let storage = Arc::new(Storage::default());
        let creator = RendererRoleWitness::new(Arc::new(AtomicBool::new(false)))
            .with_controls(Arc::new(StorageOwner(Arc::clone(&storage))));
        let source_bytes = b"void 0;".to_vec();
        let image = AppPreloadBudget::default()
            .reserve_window()?
            .from_qualified_graph(
                source_bytes.clone(),
                Sha256::digest(&source_bytes).into(),
                Vec::new(),
                std::collections::BTreeMap::from([(String::from("keld"), String::from("fixture"))]),
            )?;
        let (requests, _requests_received) = mpsc::sync_channel(1);
        let mut original = Self::prepare(
            ViewInputs {
                source,
                image: Arc::new(image),
                creator: creator.clone(),
                session: Rc::clone(&session),
                renderer_lifetime: None,
                endpoint: RendererBridgeEndpoint::shared_view(requests, 1),
            },
            id,
        )?;
        let native = engine.view(id)?;
        let (send, received) = mpsc::sync_channel(1);
        let unexpected_pinch = Rc::new(Cell::new(false));
        let observed = RouteObservation {
            original: &mut original,
            native,
            engine,
            session: &session,
            id,
            creator: &creator,
            storage: &storage,
            send: &send,
            received: &received,
            unexpected_pinch: &unexpected_pinch,
            proxy,
        }
        .run();

        // Preserve the product verdict before disposing test-owned pending
        // values or attempting cleanup on a failed baseline/mutation run.
        drop(received);
        drop(send);
        let cleanup = (|| {
            session.retire_on_ui()?;
            original.retire_before_close()?;
            if !native.close_custody.close_on_ui() {
                return Err(failure("fixture cleanup controller did not close"));
            }
            original.controller_closed_on_ui();
            drive(&session, || {
                Ok(original.is_drained() && session.is_drained())
            })
        })();
        if let Err(error) = &cleanup {
            eprintln!("KELD_ROUTE_CLOSE_CLEANUP_ERROR {error}");
        }
        reject_unexpected(
            observed.and(cleanup),
            unexpected_pinch.get(),
            storage.unexpected_extension.load(Ordering::Acquire),
        )
    }
}

fn reject_unexpected(
    result: Result<(), WvError>,
    unexpected_pinch: bool,
    unexpected_extension: bool,
) -> Result<(), WvError> {
    if unexpected_pinch || unexpected_extension {
        return result.and(Err(failure(
            "fixture observed unexpected pinch or control extension",
        )));
    }
    result
}

#[test]
fn unexpected_fixture_events_fail_and_preserve_earlier_error() {
    assert!(reject_unexpected(Ok(()), false, false).is_ok());
    assert!(reject_unexpected(Ok(()), true, false).is_err());
    assert!(reject_unexpected(Ok(()), false, true).is_err());
    let prior = reject_unexpected(Err(failure("prior fixture failure")), true, true)
        .expect_err("prior failure must be preserved");
    assert!(prior.to_string().contains("prior fixture failure"));
    for storage_extension in [false, true] {
        let storage = Arc::new(Storage::default());
        storage.outstanding.store(1, Ordering::Release);
        let charge = Charge(Arc::clone(&storage));
        let extended = if storage_extension {
            charge.try_extend_storage(1, 1)
        } else {
            charge.try_extend(1, 1)
        };
        assert!(!extended);
        assert!(storage.unexpected_extension.load(Ordering::Acquire));
        drop(charge);
        assert_eq!(storage.outstanding.load(Ordering::Acquire), 0);
        assert_eq!(storage.released.load(Ordering::Acquire), 1);
    }
}

struct RouteObservation<'a> {
    original: &'a mut OriginalView,
    native: &'a crate::webview2::View,
    engine: &'a WebView2Engine,
    session: &'a Rc<ResourceSession>,
    id: WebviewId,
    creator: &'a RendererRoleWitness,
    storage: &'a Storage,
    send: &'a mpsc::SyncSender<RendererBridgeOutcome>,
    received: &'a mpsc::Receiver<RendererBridgeOutcome>,
    unexpected_pinch: &'a Rc<Cell<bool>>,
    proxy: tao::event_loop::EventLoopProxy<crate::webview2::WindowsLoopEvent>,
}

impl RouteObservation<'_> {
    fn run(self) -> Result<(), WvError> {
        let Self {
            original,
            native,
            engine,
            session,
            id,
            creator,
            storage,
            send,
            received,
            unexpected_pinch,
            proxy,
        } = self;
        original.resource = Some(ResourceView::bind(
            &native.webview,
            &engine.environment,
            Rc::clone(&original.navigation),
            Rc::clone(session),
            id,
            Rc::clone(&native.close_custody),
        )?);
        let resource = original
            .resource
            .as_ref()
            .ok_or_else(|| failure("fixture missing attached resource"))?;
        resource.install_on_ui()?;
        original.callbacks = Some(NavigationCallbacks::prepare(
            native.webview.clone(),
            Rc::clone(&original.navigation),
            Rc::clone(session),
            id,
        ));
        let finished = Rc::new(Cell::new(None));
        let finish_observer = Rc::clone(&finished);
        let pinch_observer = Rc::clone(unexpected_pinch);
        original
            .callbacks
            .as_ref()
            .ok_or_else(|| failure("fixture missing attached callbacks"))?
            .install_on_ui(
                Rc::new(move |_, fact| match fact {
                    OriginalNavigationFact::Finished { .. } => finish_observer.set(Some(true)),
                    OriginalNavigationFact::Failed { .. } => finish_observer.set(Some(false)),
                    OriginalNavigationFact::FinishedUnitPinchV1 { .. } => {
                        pinch_observer.set(true);
                    }
                    _ => {}
                }),
                None,
            )
            .map_err(|_| failure("fixture navigation subscription failed"))?;
        let bridge = OriginalBridge::prepare(
            Rc::clone(resource),
            original
                .endpoint
                .take()
                .ok_or_else(|| failure("fixture missing sole selected endpoint"))?,
            proxy,
        )?;
        let weak = Rc::downgrade(&bridge);
        original.bridge.get_mut().insert(bridge).install_on_ui()?;

        let query = OriginalEntryQuery::from_optional_query(None)
            .map_err(|_| failure("fixture query refused"))?;
        let (qualified, call) = PreparedNativeLoad::prepare(resource, &query)
            .map_err(|_| failure("fixture native load qualification refused"))?
            .into_parts();
        original
            .navigation
            .borrow_mut()
            .begin_host_load(
                qualified,
                NativeNavigationContext::new(NonZeroU64::MIN, id),
                creator.clone(),
                Instant::now(),
            )
            .map_err(|_| failure("fixture native load admission refused"))?;
        original.call = Some(call);
        if !matches!(
            original
                .call
                .as_ref()
                .ok_or_else(|| failure("fixture missing retained call"))?
                .invoke(),
            LoadDispatch::Returned(Ok(()))
        ) {
            return Err(failure("fixture native load did not return"));
        }
        wait_for_fixture_navigation(session, &finished, unexpected_pinch)?;
        queue_current_document(original, creator, id, send)?;

        check_queued_close(original, native, storage, &weak, received, session, id)?;
        Ok(())
    }
}

fn wait_for_fixture_navigation(
    session: &ResourceSession,
    finished: &Cell<Option<bool>>,
    unexpected_pinch: &Cell<bool>,
) -> Result<(), WvError> {
    drive(session, || {
        if unexpected_pinch.get() {
            return Err(failure(
                "unselected lifecycle fixture received selected unit-pinch proof",
            ));
        }
        if finished.get() == Some(false) {
            return Err(failure("fixture native navigation failed"));
        }
        Ok(finished.get() == Some(true))
    })
}

fn queue_current_document(
    original: &OriginalView,
    creator: &RendererRoleWitness,
    id: WebviewId,
    send: &mpsc::SyncSender<RendererBridgeOutcome>,
) -> Result<(), WvError> {
    let document = original
        .navigation
        .borrow()
        .current_document()
        .ok_or_else(|| failure("fixture has no actual committed document"))?;
    let control = creator
        .try_reserve_native_control(1, 1025)
        .ok_or_else(|| failure("fixture CONTROL reservation refused"))?;
    send.try_send(RendererBridgeOutcome::RouteState {
        webview: id,
        navigation: u64::from(document.stamp().observed_generation()),
        ready: true,
        role: creator.clone(),
        retirement: None,
        control: Some(control),
    })
    .map_err(|_| failure("fixture route queue refused"))?;
    Ok(())
}

fn check_queued_close(
    original: &mut OriginalView,
    native: &crate::webview2::View,
    storage: &Storage,
    weak: &std::rc::Weak<OriginalBridge>,
    received: &mpsc::Receiver<RendererBridgeOutcome>,
    session: &ResourceSession,
    id: WebviewId,
) -> Result<(), WvError> {
    // The real controller and callbacks close while their paid outcome
    // is still in the real bounded channel, before the UI dequeues it.
    original.retire_before_close()?;
    if !native.close_custody.close_on_ui() {
        return Err(failure("fixture controller did not close"));
    }
    original.controller_closed_on_ui();
    if !weak.upgrade().is_some_and(|bridge| bridge.is_drained())
        || storage.released.load(Ordering::Acquire) != 0
    {
        return Err(failure("fixture lacks a drained bridge and queued charge"));
    }
    let retained = !original.is_drained();
    let bridge_retained = weak.strong_count() == 1;
    let released_before_cancel = storage.released.load(Ordering::Acquire);
    let mut pending = Some(
        received
            .try_recv()
            .map_err(|_| failure("fixture lost its queued route outcome"))?,
    );
    let cancelled = original.try_attach_renderer_outcome(&mut pending);
    println!(
        "KELD_ROUTE_CLOSE_CUT retained={retained} bridge={bridge_retained} before={released_before_cancel} cancellation={cancelled:?} after={}",
        storage.released.load(Ordering::Acquire)
    );
    if !retained
        || !bridge_retained
        || released_before_cancel != 0
        || !matches!(cancelled, Ok(true))
        || pending.is_some()
        || storage.released.load(Ordering::Acquire) != 1
        || storage.outstanding.load(Ordering::Acquire) != 0
    {
        return Err(failure(
            "closed view lost queued route cancellation custody",
        ));
    }
    session.retire_on_ui()?;
    drive(
        session,
        || Ok(original.is_drained() && session.is_drained()),
    )?;
    if weak.upgrade().is_some() || storage.released.load(Ordering::Acquire) != 1 {
        return Err(failure(
            "cancelled route did not release bridge exactly once",
        ));
    }
    println!("KELD_ROUTE_CLOSE_CANCELLED_AND_DRAINED view={}", id.0);
    Ok(())
}

fn drive(
    session: &ResourceSession,
    mut complete: impl FnMut() -> Result<bool, WvError>,
) -> Result<(), WvError> {
    let deadline = Instant::now() + PROFILE_LAUNCH_DEADLINE;
    loop {
        check_launch_deadline(deadline)?;
        session.drain_ui()?;
        if complete()? {
            return Ok(());
        }
        pump_message_or_handle(None, milliseconds_until(deadline)?)?;
    }
}
