use super::{RendererBridgeOutcome, RendererOutcomes};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, TryRecvError};

#[test]
fn capacity_wake_follows_one_actual_outcome_and_disconnect_stays_terminal() {
    let (sender, receiver) = mpsc::sync_channel(1);
    let signals = Arc::new(AtomicUsize::new(0));
    let outcomes = RendererOutcomes::new(sender);
    let observed = Arc::clone(&signals);
    assert!(
        outcomes
            .wake
            .set(Box::new(move || {
                observed.fetch_add(1, Ordering::Relaxed);
                Ok(())
            }))
            .is_ok()
    );

    outcomes.capacity().expect("one actual outcome");
    outcomes.capacity().expect("retry only coalesces");
    assert_eq!(signals.load(Ordering::Relaxed), 1);
    assert!(matches!(
        receiver.try_recv(),
        Ok(RendererBridgeOutcome::ControlCapacity)
    ));
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));

    outcomes.capacity().expect("slot now has another outcome");
    assert_eq!(signals.load(Ordering::Relaxed), 2);
    drop(receiver);
    assert!(
        outcomes
            .capacity()
            .expect_err("receiver gone")
            .to_string()
            .contains("original native receiver disconnected")
    );
    assert_eq!(signals.load(Ordering::Relaxed), 2);
}

/// A full slot can contain paid work. Its dequeue must not erase the separate
/// capacity fact for a released allocation; this is actual Core ledger custody.
#[test]
fn full_paid_outcome_does_not_erase_a_native_capacity_release() {
    use crate::app_session::{
        compat_router::CompatSession, primary_writer::PrimaryWriterWorker,
        tests::initial_ready_router_with_window_loop,
    };
    use keld_ipc::window::{WindowGeneration, WindowId, WindowRef};
    use keld_wv::{WebviewId, renderer_bridge::RendererRoleWitness};
    use std::sync::atomic::AtomicBool;

    let (mut router, _peer, _owner, _commands) = initial_ready_router_with_window_loop();
    let (writer, mut worker) =
        PrimaryWriterWorker::start(router.clone()).expect("real writer owner");
    router.primary_writer = Some(writer.clone());
    let compat = Arc::new(CompatSession::new(writer));
    let (sender, receiver) = mpsc::sync_channel(1);
    let outcomes = Arc::new(RendererOutcomes::new(sender.clone()));
    assert!(outcomes.wake.set(Box::new(|| Ok(()))).is_ok());
    compat
        .attach_renderer_outcomes(&outcomes)
        .expect("original sender");
    let window = WindowRef {
        id: WindowId(1),
        incarnation: WindowGeneration(1),
    };
    let paid = compat
        .reserve_native_control(window, 1, 1025)
        .expect("first actual charge");
    let released = compat
        .reserve_native_control(window, 1, 1025)
        .expect("other actual charge");
    sender
        .try_send(RendererBridgeOutcome::RouteState {
            webview: WebviewId(1),
            navigation: 1,
            ready: true,
            role: RendererRoleWitness::new(Arc::new(AtomicBool::new(false))),
            retirement: None,
            control: Some(paid),
        })
        .expect("paid native slot");
    drop(released);
    compat
        .forward_native_capacity()
        .expect("observe release with full native slot");
    let held = receiver.try_recv().expect("same paid route dequeued");
    assert!(
        !compat.native_storage_is_quiescent(window),
        "dequeue does not release route backing"
    );
    compat
        .forward_native_capacity()
        .expect("service after actual receiver advance");
    let capacity = receiver.try_recv();
    drop(held);
    assert!(
        compat.native_storage_is_quiescent(window),
        "last original allocation disposed"
    );
    let followup = compat
        .reserve_native_control(window, 1, 1025)
        .expect("healthy same-ledger followup");
    drop(followup);
    worker.stop_and_join().expect("writer cleanup");
    assert!(
        matches!(capacity, Ok(RendererBridgeOutcome::ControlCapacity)),
        "the released native capacity was lost behind the paid outcome: {capacity:?}"
    );
}

struct PaidSource {
    router: crate::app_session::PrimaryRouterHandle,
    outcomes: Arc<RendererOutcomes>,
    compat: Arc<crate::app_session::compat_router::CompatSession>,
    writer: crate::app_session::primary_writer::PrimaryWriter,
    worker: crate::app_session::primary_writer::PrimaryWriterWorker,
    receiver: mpsc::Receiver<RendererBridgeOutcome>,
    commands: mpsc::Receiver<crate::app_session::AppWindowCommand>,
    _peer: crate::app_session::BootstrapStream,
    _owner: mpsc::Receiver<crate::app_session::DirectPrimaryOwnerCommand>,
}

impl PaidSource {
    fn new() -> Self {
        use crate::app_session::{
            compat_router::CompatSession, primary_writer::PrimaryWriterWorker,
            tests::initial_ready_router_with_window_loop,
        };
        let (router, peer, owner, commands) = initial_ready_router_with_window_loop();
        let (writer, worker) =
            PrimaryWriterWorker::start(router.clone()).expect("real writer owner");
        let compat = Arc::new(CompatSession::new(writer.clone()));
        let (sender, receiver) = mpsc::sync_channel(1);
        let outcomes = Arc::new(RendererOutcomes::new(sender));
        assert!(outcomes.wake.set(Box::new(|| Ok(()))).is_ok());
        assert!(outcomes.progress.set(writer.clone()).is_ok());
        compat
            .attach_renderer_outcomes(&outcomes)
            .expect("weak source backlink");
        Self {
            router,
            outcomes,
            compat,
            writer,
            worker,
            receiver,
            commands,
            _peer: peer,
            _owner: owner,
        }
    }

    fn window(id: u32) -> keld_ipc::window::WindowRef {
        use keld_ipc::window::{WindowGeneration, WindowId, WindowRef};
        WindowRef {
            id: WindowId(id),
            incarnation: WindowGeneration(1),
        }
    }

    fn retain(&self, id: u32, role: &keld_wv::renderer_bridge::RendererRoleWitness) -> bool {
        self.outcomes
            .retain_route(|| {
                let charge = self
                    .compat
                    .reserve_native_control(Self::window(id), 1, 1025)?;
                Some(RendererBridgeOutcome::RouteState {
                    webview: keld_wv::WebviewId(id),
                    navigation: u64::from(id),
                    ready: true,
                    role: role.clone(),
                    retirement: None,
                    control: Some(charge),
                })
            })
            .expect("same paid source admission")
    }

    fn dequeue_progress(&self) {
        use keld_wv::renderer_bridge::RendererOutcomeProgress as _;
        self.outcomes
            .outcome_dequeued()
            .expect("actual Core observer");
        assert!(matches!(
            self.commands
                .recv_timeout(std::time::Duration::from_secs(3))
                .expect("existing source-progress command"),
            crate::app_session::AppWindowCommand::HostWriterProgress,
        ));
        self.writer
            .acknowledge_progress()
            .expect("same progress owner");
        self.compat
            .forward_native_capacity()
            .expect("service original pending source");
    }

    fn finish(mut self) {
        self.worker.stop_and_join().expect("writer cleanup");
    }
}

#[test]
fn four_paid_routes_survive_full_and_dequeue_without_replacement_credit() {
    use keld_wv::renderer_bridge::RendererRoleWitness;
    use std::sync::atomic::AtomicBool;
    let source = PaidSource::new();
    let stopped = Arc::new(AtomicBool::new(false));
    let old = RendererRoleWitness::new(Arc::clone(&stopped));
    for id in 1..=4 {
        assert!(source.retain(id, &old));
        source
            .outcomes
            .flush()
            .expect("first sends; later calls retain Full return");
    }
    assert!(
        !source.retain(5, &old),
        "exact four session slots; no fifth record"
    );
    stopped.store(true, Ordering::Release);
    let mut held = Vec::new();
    for id in 1..=4 {
        let actual = source.receiver.try_recv().expect("original paid route");
        let RendererBridgeOutcome::RouteState {
            webview,
            navigation,
            ready,
            role,
            retirement,
            control,
        } = &actual
        else {
            panic!("capacity cannot overtake original paid routes");
        };
        assert_eq!(
            (*webview, *navigation, *ready),
            (keld_wv::WebviewId(id), u64::from(id), true)
        );
        assert!(
            role.same_role(&old) && !role.is_live(),
            "retired input was not reminted"
        );
        assert!(retirement.is_none() && control.is_some());
        held.push(actual);
        source.dequeue_progress();
        assert!(
            source
                .compat
                .reserve_native_control(PaidSource::window(5), 1, 1025)
                .is_none(),
            "dequeue/progress cannot refund any retained native representation"
        );
    }
    assert!(matches!(
        source.receiver.try_recv(),
        Err(TryRecvError::Empty)
    ));
    drop(held.remove(0));
    assert!(
        source
            .compat
            .native_storage_is_quiescent(PaidSource::window(1))
    );
    for id in 2..=4 {
        assert!(
            !source
                .compat
                .native_storage_is_quiescent(PaidSource::window(id))
        );
    }
    let next = source
        .compat
        .reserve_native_control(PaidSource::window(5), 1, 1025)
        .expect("one real drop opens exactly one original slot");
    assert!(
        source
            .compat
            .reserve_native_control(PaidSource::window(6), 1, 1025)
            .is_none()
    );
    drop((next, held));
    source.finish();
}

#[test]
fn native_request_eof_cancels_only_source_held_routes_and_breaks_no_custody_cycle() {
    use keld_wv::renderer_bridge::RendererRoleWitness;
    use std::sync::atomic::AtomicBool;
    let source = PaidSource::new();
    let old = RendererRoleWitness::new(Arc::new(AtomicBool::new(false)));
    for id in 1..=4 {
        assert!(source.retain(id, &old));
        source.outcomes.flush().expect("bounded original producer");
    }
    let held = source
        .receiver
        .try_recv()
        .expect("one receiver-held original");
    let (requests, receiver) = mpsc::sync_channel(1);
    let input = std::sync::Mutex::new(super::RendererInput {
        requests: receiver,
        active: None,
    });
    drop(requests);
    super::run(&input, &source.outcomes, &source.router).expect("actual request EOF disposition");
    assert!(
        !source.retain(5, &old),
        "closed source cannot create replacement work"
    );
    assert!(
        !source
            .compat
            .native_storage_is_quiescent(PaidSource::window(1))
    );
    for id in 2..=4 {
        assert!(
            source
                .compat
                .native_storage_is_quiescent(PaidSource::window(id)),
            "known-unentered source record is actually disposed"
        );
    }
    assert!(matches!(
        source.receiver.try_recv(),
        Err(TryRecvError::Disconnected)
    ));
    let available = [2, 3, 4].map(|id| {
        source
            .compat
            .reserve_native_control(PaidSource::window(id), 1, 1025)
            .expect("only the three disposed source slots are reusable")
    });
    assert!(
        source
            .compat
            .reserve_native_control(PaidSource::window(5), 1, 1025)
            .is_none()
    );
    drop(available);
    drop(held);
    assert!(
        source
            .compat
            .native_storage_is_quiescent(PaidSource::window(1))
    );
    let healthy = [1, 2, 3, 4].map(|id| {
        source
            .compat
            .reserve_native_control(PaidSource::window(id), 1, 1025)
            .expect("healthy full-ledger follow-up after last native owner disposal")
    });
    drop(healthy);
    let compat = Arc::downgrade(&source.compat);
    let outcomes = Arc::downgrade(&source.outcomes);
    source.finish();
    assert!(
        compat.upgrade().is_none(),
        "paid outcome must not create a CompatSession self-cycle"
    );
    assert!(
        outcomes.upgrade().is_none(),
        "weak backlink must not retain the producer"
    );
}
