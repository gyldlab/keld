//! Core reply settlement with real paired sockets and modeled native receipts.
//! This does not claim a real `WebKit` evaluation or installed app recovery.

use super::{active_caller, availability_session};
use crate::app_session::compat_router::{
    CompatSession, Direction, NativeRouteKey, PrimaryCallerContext,
};
use crate::app_session::{BootstrapStream, GuardianOwnerCommand, PrimaryRouterHandle};
use keld_ipc::compat_control::{
    CompatControlResponse, DispatchCertainty, TerminalDisposition, decode_response,
};
use keld_ipc::link::{AppLinkDeadlines as _, read_frame};
use keld_ipc::{CorrelationId, FrameKind};
use keld_wv::wkwebview::RendererBridgeOutcome;
use std::sync::{Arc, Mutex, mpsc::Receiver};
use std::time::Duration;

struct DeliveryFixture {
    handle: PrimaryRouterHandle,
    peer: BootstrapStream,
    caller: PrimaryCallerContext,
    state: Arc<Mutex<CompatSession>>,
    outcomes: Receiver<RendererBridgeOutcome>,
    guardian: Receiver<GuardianOwnerCommand>,
    commands: Receiver<keld_wv::AppWindowCommand>,
    key: NativeRouteKey,
}

impl DeliveryFixture {
    fn new(consumer_done: bool, native_done: bool) -> Self {
        let (mut handle, peer, guardian, commands) =
            crate::app_session::tests::initial_ready_router_with_window_loop();
        peer.set_app_link_deadlines(Some(Duration::from_secs(3)))
            .expect("peer deadline");
        let caller = active_caller(&handle);
        let (mut state, outcomes) = availability_session();
        let key = NativeRouteKey {
            webview: 9,
            navigation: 3,
            message: 41,
        };
        let direction = Direction::MainToRenderer;
        state
            .ledger
            .reserve(direction, key, &caller, 64)
            .expect("admitted delivery");
        let charge = state.ledger.data[direction.index()]
            .as_mut()
            .expect("charge");
        charge.pending_reply = Some(CorrelationId(key.message));
        charge.consumer_done = consumer_done;
        charge.native_done = native_done;
        charge.terminal = consumer_done.then_some(TerminalDisposition::Consumed);
        let state = Arc::new(Mutex::new(state));
        handle.compat = Some(Arc::clone(&state));
        Self {
            handle,
            peer,
            caller,
            state,
            outcomes,
            guardian,
            commands,
            key,
        }
    }

    fn close_old_link(&self) {
        self.handle
            .current
            .lock()
            .expect("current")
            .as_ref()
            .expect("active")
            .writer
            .shutdown_app_link()
            .expect("actual old app-link shutdown");
    }

    fn assert_released(&self) {
        assert!(matches!(
            self.outcomes.try_recv().expect("exact native release"),
            RendererBridgeOutcome::EventReleased { webview, navigation, request }
                if webview.0 == self.key.webview && navigation == u64::from(self.key.navigation)
                    && request == self.key.message
        ));
        assert!(self.outcomes.try_recv().is_err(), "exactly one release");
        assert!(
            !self
                .state
                .lock()
                .expect("state")
                .ledger
                .occupied(Direction::MainToRenderer)
        );
        assert!(self.commands.try_recv().is_err(), "no UI fatal command");
    }
}

#[test]
fn retirement_of_closed_link_settles_reply_and_releases_only_completed_native_work() {
    for (consumer_done, native_done) in [(true, true), (true, false), (false, true), (false, false)]
    {
        let fixture = DeliveryFixture::new(consumer_done, native_done);
        fixture.close_old_link();
        fixture
            .handle
            .retire_generation(1)
            .expect("ordinary retirement cannot depend on old peer");
        assert!(fixture.handle.current.lock().expect("current").is_none());
        if !(consumer_done && native_done) {
            assert!(fixture.outcomes.try_recv().is_err(), "no premature release");
            let mut state = fixture.state.lock().expect("state");
            let direction = Direction::MainToRenderer;
            let charge = state.ledger.data[direction.index()]
                .as_mut()
                .expect("retained delivery");
            assert!(charge.retired);
            assert!(
                charge.pending_reply.is_none(),
                "old reply cannot be retried"
            );
            assert_eq!(charge.retained, 64);
            // Model arrival of the last actual receipts; the production release
            // owner must not free native custody until both are recorded.
            charge.consumer_done = true;
            charge.terminal = Some(TerminalDisposition::Consumed);
            state
                .release_completed_native_event(fixture.key)
                .expect("consumer receipt");
            if !native_done {
                assert!(fixture.outcomes.try_recv().is_err());
                state.ledger.data[direction.index()]
                    .as_mut()
                    .expect("native still in flight")
                    .native_done = true;
                state
                    .release_completed_native_event(fixture.key)
                    .expect("native receipt");
            }
        }
        // Simulate the live terminal writer losing the race with retirement.
        fixture
            .handle
            .finish_completed_native_event(&fixture.state, &fixture.caller, fixture.key)
            .expect("retired caller cannot write another reply");
        fixture.assert_released();
    }
}

#[test]
fn reachable_retirement_preserves_terminal_wire_reply_and_native_custody() {
    let mut fixture = DeliveryFixture::new(true, false);
    fixture
        .handle
        .retire_generation(1)
        .expect("retire reachable role");
    let (header, payload) = read_frame(&mut fixture.peer).expect("retirement reply");
    assert_eq!(
        (header.kind, header.channel, header.corr),
        (
            FrameKind::Reply,
            keld_ipc::channel_table::COMPAT_CONTROL.id(),
            CorrelationId(fixture.key.message)
        )
    );
    assert_eq!(
        decode_response(&payload).expect("decode reply"),
        CompatControlResponse::Deliver {
            disposition: TerminalDisposition::RouteRetired {
                certainty: DispatchCertainty::OutcomeUnknown
            },
        }
    );
    assert!(fixture.outcomes.try_recv().is_err());
    {
        let mut state = fixture.state.lock().expect("state");
        let charge = state.ledger.data[Direction::MainToRenderer.index()]
            .as_mut()
            .expect("retained delivery");
        assert!(charge.pending_reply.is_none());
        charge.native_done = true;
        state
            .release_completed_native_event(fixture.key)
            .expect("native completion");
    }
    fixture.assert_released();
}

#[test]
fn failed_native_send_retirement_still_settles_independent_delivery() {
    let mut fixture = DeliveryFixture::new(false, false);
    {
        let mut state = fixture.state.lock().expect("state");
        state
            .ledger
            .reserve(
                Direction::RendererToMain,
                NativeRouteKey {
                    message: 42,
                    ..fixture.key
                },
                &fixture.caller,
                64,
            )
            .expect("independent admitted send");
    }
    drop(fixture.outcomes);

    // The native receiver is gone but the authenticated role writer can
    // still settle its separately admitted delivery before closing the link.
    let _transition = fixture.handle.shutdown.transition_guard();
    let mut current = fixture.handle.current.lock().expect("current");
    let error = fixture
        .handle
        .retire_compat_locked(current.as_mut().expect("active"))
        .expect_err("failed native outcome remains observable");
    assert!(
        error.to_string().contains("compat native outcome"),
        "{error}"
    );

    let (header, payload) = read_frame(&mut fixture.peer).expect("independent terminal reply");
    assert_eq!(
        (header.kind, header.channel, header.corr),
        (
            FrameKind::Reply,
            keld_ipc::channel_table::COMPAT_CONTROL.id(),
            CorrelationId(fixture.key.message)
        )
    );
    assert_eq!(
        decode_response(&payload).expect("decode independent reply"),
        CompatControlResponse::Deliver {
            disposition: TerminalDisposition::RouteRetired {
                certainty: DispatchCertainty::OutcomeUnknown
            },
        }
    );
    let state = fixture.state.lock().expect("state");
    let charge = state.ledger.data[Direction::MainToRenderer.index()]
        .as_ref()
        .expect("unproved native custody retained");
    assert!(charge.retired);
    assert!(charge.pending_reply.is_none(), "delivery settled once");
}

#[test]
fn live_delivery_completion_returns_real_reply_then_releases_once() {
    let mut fixture = DeliveryFixture::new(true, true);
    fixture
        .handle
        .finish_completed_native_event(&fixture.state, &fixture.caller, fixture.key)
        .expect("complete live delivery");
    let (header, payload) = read_frame(&mut fixture.peer).expect("ordinary terminal reply");
    assert_eq!(header.corr, CorrelationId(fixture.key.message));
    assert_eq!(
        decode_response(&payload).expect("decode reply"),
        CompatControlResponse::Deliver {
            disposition: TerminalDisposition::Consumed,
        }
    );
    fixture.assert_released();
    assert!(fixture.handle.current.lock().expect("current").is_some());
}

#[test]
fn closed_live_delivery_reply_notifies_existing_generation_owner() {
    let fixture = DeliveryFixture::new(true, true);
    fixture.close_old_link();
    // The test services the real owner command; it does not claim a Bun process
    // was launched. The write and Core retirement are the actual paths.
    let handle = fixture.handle.clone();
    let caller = fixture.caller.clone();
    let state = Arc::clone(&fixture.state);
    let key = fixture.key;
    let worker =
        std::thread::spawn(move || handle.finish_completed_native_event(&state, &caller, key));
    let GuardianOwnerCommand::FailGeneration(attempt, reply) = fixture
        .guardian
        .recv_timeout(Duration::from_secs(3))
        .expect("existing generation owner request")
    else {
        panic!("wrong generation owner request");
    };
    assert_eq!(attempt, fixture.caller.attempt);
    assert!(fixture.handle.current.lock().expect("current").is_none());
    reply.send(Ok(())).expect("owner receipt");
    worker
        .join()
        .expect("completion worker")
        .expect("ordinary link failure handled");
    fixture.assert_released();
}
