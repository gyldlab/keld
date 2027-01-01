//! Real paired sockets at the admitted Send writer cut. Native callback
//! provenance and actual Runtime process/ring drain are separate acceptance.

use super::{
    TestResult, active_caller, assert_rebound, availability_session, initial_ready, initial_route,
    install_successor, recovered_snapshot, subscribed,
};
use crate::app_session::compat_router::{
    CompatSession, Direction, NativeRouteKey, PreflightAdmission, write_renderer_message,
};
use crate::app_session::window_registry::{RendererRoute, WindowOwner};
use crate::app_session::window_router::WindowSession;
use crate::app_session::{
    BootstrapStream, GuardianOwnerCommand, HostAppError, PrimaryCallerContext, PrimaryRouterHandle,
};
use keld_ipc::compat_control::{self, CompatControlEvent};
use keld_ipc::link::{AppLinkDeadlines as _, read_frame};
use keld_ipc::{CorrelationId, FrameKind};
use keld_wv::wkwebview::{MacNativeDocumentFixture, RendererBridgeOutcome};
use keld_wv::wv_link::{WvDispatchCertainty, WvTerminalDisposition};
use std::sync::{Arc, Mutex, mpsc::Receiver};
use std::time::Duration;

mod completed_delivery;
mod parked_preflight;

struct SendFixture {
    handle: PrimaryRouterHandle,
    peer: BootstrapStream,
    guardian: Receiver<GuardianOwnerCommand>,
    commands: Receiver<keld_wv::AppWindowCommand>,
    outcomes: Receiver<RendererBridgeOutcome>,
    caller: PrimaryCallerContext,
    state: Arc<Mutex<CompatSession>>,
    route: RendererRoute,
    key: NativeRouteKey,
    event: CompatControlEvent,
    native: MacNativeDocumentFixture,
    _root: tempfile::TempDir,
}

impl SendFixture {
    fn new() -> TestResult<Self> {
        let (mut handle, mut peer, guardian, commands) =
            crate::app_session::tests::initial_ready_router_with_window_loop();
        peer.set_app_link_deadlines(Some(Duration::from_secs(3)))?;
        handle.windows = Some(Arc::new(Mutex::new(WindowSession::new(true))));
        let (compat, outcomes) = availability_session();
        let state = Arc::new(Mutex::new(compat));
        handle.compat = Some(Arc::clone(&state));
        let caller = active_caller(&handle);
        let owner = WindowOwner::new(caller.identity, caller.attempt);
        handle.subscribe_window(
            &caller,
            CorrelationId(10),
            keld_ipc::channel_table::WINDOW.wire_id(),
        )?;
        subscribed(&mut peer, 10)?;
        let guardian = initial_ready(&handle, &mut peer, guardian)?;
        let (root, native, window, _) = handle
            .windows
            .as_ref()
            .ok_or("windows")?
            .lock()
            .map_err(|_| "windows lock")?
            .fixture_original_recovery_document(owner)?;
        initial_route(&handle, &mut peer, &outcomes, &caller)?;
        let document = native.document();
        let stamp = document.stamp();
        let route = handle
            .windows
            .as_ref()
            .ok_or("windows")?
            .lock()
            .map_err(|_| "windows lock")?
            .admit_renderer_route(owner, stamp.view(), document.clone())?;
        let key = NativeRouteKey {
            webview: stamp.view().0,
            navigation: stamp.observed_generation(),
            message: 41,
        };
        let event = CompatControlEvent::RendererMessage {
            webview: key.webview,
            navigation: key.navigation,
            message: key.message,
            window_id: window.id.0,
            window_incarnation: window.incarnation.0,
            url: native.native_url()?.as_str().to_owned(),
            origin: String::from("null"),
            topic: String::from("rendererReq"),
            payload: vec![1, 2, 3],
        };
        // Model the already admitted native preflight, not WK frame capture.
        state.lock().map_err(|_| "compat lock")?.ledger.preflight = Some(PreflightAdmission {
            caller: caller.clone(),
            document,
            call: key.message,
            channel: String::from("rendererReq"),
        });
        Ok(Self {
            handle,
            peer,
            guardian,
            commands,
            outcomes,
            caller,
            state,
            route,
            key,
            event,
            native,
            _root: root,
        })
    }

    fn send_operation(&self) -> impl FnOnce() -> Result<(), HostAppError> + Send + '_ {
        let Self {
            handle,
            caller,
            state,
            route,
            key,
            event,
            ..
        } = self;
        move || {
            let payload = compat_control::encode_event(event).expect("canonical renderer event");
            handle.with_native_compat_caller(caller, |current, failed| {
                let active = current.as_mut().expect("fenced owner");
                let mut state = state.lock().expect("compat state");
                write_renderer_message(
                    &mut state.ledger,
                    active,
                    caller,
                    route,
                    *key,
                    &payload,
                    failed,
                )
            })
        }
    }
    fn close_old_link(&self) -> TestResult {
        self.handle
            .current
            .lock()
            .expect("current")
            .as_ref()
            .expect("active")
            .writer
            .shutdown_app_link()?;
        Ok(())
    }

    // Real ordered write failure and exact owner command/receipt. The owner
    // fixture does not claim to supervise a real Bun process.
    fn failed_send_with_owner_receipt(&self) -> Result<(), HostAppError> {
        self.failed_write_with_owner_receipt(self.send_operation())
    }
    fn failed_write_with_owner_receipt(
        &self,
        operation: impl FnOnce() -> Result<(), HostAppError> + Send,
    ) -> Result<(), HostAppError> {
        std::thread::scope(|scope| {
            let worker = scope.spawn(operation);
            let Ok(GuardianOwnerCommand::FailGeneration(attempt, reply)) =
                self.guardian.recv_timeout(Duration::from_secs(3))
            else {
                let result = worker.join().expect("writer join");
                panic!("expected owner recovery request; operation returned {result:?}");
            };
            assert_eq!(attempt, self.caller.attempt);
            assert!(self.handle.current.lock().expect("current").is_none());
            reply.send(Ok(())).expect("owner receipt");
            worker.join().expect("writer join")
        })
    }
    fn failed_window_fact_with_owner_receipt(&self) -> Result<(), HostAppError> {
        let handle = &self.handle;
        let view = self.native.document().stamp().view();
        self.failed_write_with_owner_receipt(move || {
            let result = handle.window_native_event(keld_wv::AppWindowEvent::WindowMaximized {
                view,
                maximized: true,
            });
            crate::app_session::report_window_event_failure(result, &handle.window_commands)
        })
    }
}

#[test]
fn closed_renderer_send_retires_only_original_generation_and_preserves_data_custody() -> TestResult
{
    let mut fixture = SendFixture::new()?;
    fixture.close_old_link()?;
    fixture.failed_send_with_owner_receipt()?;
    assert!(fixture.commands.try_recv().is_err());
    assert!(
        fixture
            .caller
            .reader_stop
            .load(std::sync::atomic::Ordering::Acquire)
    );
    assert!(matches!(
        fixture.outcomes.try_recv()?,
        RendererBridgeOutcome::RouteState { ready: false, .. }
    ));
    assert!(
        matches!(fixture.outcomes.try_recv()?, RendererBridgeOutcome::SendResult {
        webview, navigation, request,
        disposition: WvTerminalDisposition::RouteRetired { certainty: WvDispatchCertainty::OutcomeUnknown },
    } if webview.0 == fixture.key.webview && navigation == u64::from(fixture.key.navigation) && request == fixture.key.message)
    );
    assert!(fixture.outcomes.try_recv().is_err());
    assert!(
        fixture.guardian.try_recv().is_err(),
        "one failure notification"
    );
    {
        let state = fixture.state.lock().expect("compat state");
        let charge = state.ledger.data[Direction::RendererToMain.index()]
            .as_ref()
            .expect("retained DATA");
        assert!(charge.retired && !charge.consumer_done && !charge.native_done);
        assert!(charge.owned_by(&fixture.caller));
        assert!(state.ledger.preflight.is_none());
    }
    // The actual successor receives the retained native document, but cannot
    // take the old generation's still-charged DATA lane or replay its event.
    let (_next_handle, _next_guardian, _next_commands) =
        install_successor(&fixture.handle, &mut fixture.peer)?;
    let current = active_caller(&fixture.handle);
    let window = fixture.route.window;
    recovered_snapshot(
        &fixture.handle,
        &mut fixture.peer,
        &fixture.outcomes,
        &current,
        window,
        &fixture.native,
        false,
    )?;
    fixture.handle.subscribe_compat(
        &current,
        CorrelationId(22),
        keld_ipc::channel_table::COMPAT_CONTROL.wire_id(),
    )?;
    assert_rebound(
        &fixture.handle,
        &mut fixture.peer,
        &fixture.outcomes,
        &current,
        &fixture.caller,
        window,
        &fixture.native,
    )?;
    fixture
        .handle
        .with_native_compat_caller(&fixture.caller, |_, _| {
            panic!("retired owner must never enter the successor writer")
        })?;
    let next_key = NativeRouteKey {
        message: fixture.key.message + 1,
        ..fixture.key
    };
    {
        let mut state = fixture.state.lock().expect("compat state");
        assert_eq!(
            state
                .ledger
                .reserve(Direction::RendererToMain, next_key, &current, 1),
            Err(crate::app_session::compat_router::Admission::AtCapacity)
        );
    }
    // Neither modeled witness alone releases the original charge. Runtime's
    // physical process/ring proof remains outside this component fixture.
    fixture.handle.compat_framework_drained(&fixture.caller)?;
    {
        let mut state = fixture.state.lock().expect("compat state");
        assert!(state.ledger.occupied(Direction::RendererToMain));
        state
            .ledger
            .native_quiesced(Direction::RendererToMain, fixture.key);
        assert!(!state.ledger.occupied(Direction::RendererToMain));
    }
    assert!(fixture.commands.try_recv().is_err());
    fixture.handle.retire_generation(2)?;
    if let Some(reader) = fixture.handle.readers.lock().expect("readers").remove(&2) {
        reader.join().expect("successor reader join")?;
    }
    Ok(())
}

#[test]
fn healthy_renderer_send_preserves_wire_event_and_stale_owner_is_inert() -> TestResult {
    let mut fixture = SendFixture::new()?;
    fixture.send_operation()()?;
    let (header, bytes) = read_frame(&mut fixture.peer)?;
    assert_eq!(
        (header.kind, header.channel, header.corr),
        (
            FrameKind::Event,
            keld_ipc::channel_table::COMPAT_CONTROL.id(),
            CorrelationId(0)
        )
    );
    assert_eq!(compat_control::decode_event(&bytes)?, fixture.event);
    assert!(fixture.handle.current.lock().expect("current").is_some());
    assert!(fixture.guardian.try_recv().is_err());
    let mut stale = fixture.caller.clone();
    stale.reader_stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    fixture.handle.with_native_compat_caller(&stale, |_, _| {
        panic!("foreign owner must never enter Send writer")
    })?;
    assert!(fixture.commands.try_recv().is_err());
    Ok(())
}

#[test]
fn native_endpoint_failure_is_not_primary_transport_loss() -> TestResult {
    let fixture = SendFixture::new()?;
    let (state, outcomes) = availability_session();
    drop(outcomes);
    let error = fixture
        .handle
        .with_native_compat_caller(&fixture.caller, |_, _| {
            state.send(RendererBridgeOutcome::ControlCapacity)
        })
        .expect_err("actual native endpoint loss must propagate");
    assert_eq!(error.phase, "compat native outcome");
    assert!(fixture.handle.current.lock().expect("current").is_some());
    assert!(fixture.guardian.try_recv().is_err());
    Ok(())
}

#[test]
fn native_outcome_failure_during_transport_retirement_stays_fatal() -> TestResult {
    let mut fixture = SendFixture::new()?;
    fixture.close_old_link()?;
    let (_unused_sender, unused_receiver) = std::sync::mpsc::channel();
    drop(std::mem::replace(&mut fixture.outcomes, unused_receiver));
    let error = fixture.failed_send_with_owner_receipt().expect_err(
        "actual native endpoint loss must survive successful old-generation owner acknowledgment",
    );
    assert_eq!(error.phase, "compat renderer event writer");
    assert!(
        error.detail.contains("existing native endpoint ended"),
        "{error}"
    );
    assert!(fixture.handle.current.lock().expect("current").is_none());
    let state = fixture.state.lock().expect("compat state");
    let charge = state.ledger.data[Direction::RendererToMain.index()]
        .as_ref()
        .expect("retained ambiguous DATA");
    assert!(charge.retired && !charge.native_done && !charge.consumer_done);
    Ok(())
}

#[test]
fn native_window_transport_loss_recovers_with_healthy_retirement() -> TestResult {
    use crate::app_session::tests::ReapedRouterProbe;
    use std::io::{Read as _, Seek as _};
    use std::process::{Command, Stdio};

    const CHILD: &str = "KELD_WINDOW_RECOVERY_DIAGNOSTIC_CHILD";
    const OBSERVED: &str = "KELD_CORE_WINDOW_RECOVERY_OBSERVED";
    if std::env::var_os(CHILD).is_none() {
        let mut stderr_file = tempfile::tempfile()?;
        let selector = concat!(
            "app_session::compat_router::availability_tests::original_recovery::send_transport::",
            "native_window_transport_loss_recovers_with_healthy_retirement"
        );
        let mut child = ReapedRouterProbe::new(
            Command::new(std::env::current_exe()?)
                .args(["--exact", selector, "--nocapture"])
                .env(CHILD, "1")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::from(stderr_file.try_clone()?))
                .spawn()?,
        );
        let status = child.wait_bounded_stderr(&stderr_file, 4096)?;
        stderr_file.rewind()?;
        let mut stderr = String::new();
        stderr_file.take(4096).read_to_string(&mut stderr)?;
        assert!(
            status.success(),
            "isolated recovery failed: {status:?} {stderr}"
        );
        assert!(
            stderr.lines().any(|line| line == OBSERVED),
            "recovery did not execute"
        );
        // The installed-app oracle treats this code as fatal, independently of
        // the process exit status. A successfully retired link is not a Host failure.
        assert!(
            !stderr.contains("KELD-CORE-037:"),
            "successful recovery logged a fatal error: {stderr}"
        );
        return Ok(());
    }
    let fixture = SendFixture::new()?;
    fixture.close_old_link()?;
    fixture.failed_window_fact_with_owner_receipt()?;
    assert!(
        fixture
            .caller
            .reader_stop
            .load(std::sync::atomic::Ordering::Acquire)
    );
    assert!(fixture.handle.current.lock().expect("current").is_none());
    assert!(matches!(
        fixture.outcomes.try_recv()?,
        RendererBridgeOutcome::RouteState { ready: false, .. }
    ));
    assert!(fixture.outcomes.try_recv().is_err());
    assert!(fixture.guardian.try_recv().is_err());
    assert!(fixture.commands.try_recv().is_err());
    eprintln!("{OBSERVED}");
    Ok(())
}

#[test]
fn native_window_transport_loss_preserves_independent_retirement_failure() -> TestResult {
    let mut fixture = SendFixture::new()?;
    fixture.close_old_link()?;
    let (_unused_sender, unused_receiver) = std::sync::mpsc::channel();
    drop(std::mem::replace(&mut fixture.outcomes, unused_receiver));
    let error = fixture.failed_window_fact_with_owner_receipt().expect_err(
        "successful Runtime acknowledgment must not erase independent native cleanup failure",
    );
    assert_eq!(error.phase, "window ordered writer");
    assert!(
        error.detail.contains("existing native endpoint ended"),
        "{error}"
    );
    assert!(
        fixture
            .caller
            .reader_stop
            .load(std::sync::atomic::Ordering::Acquire)
    );
    assert!(fixture.handle.current.lock().expect("current").is_none());
    assert!(fixture.guardian.try_recv().is_err());
    assert!(matches!(
        fixture.commands.try_recv()?,
        keld_wv::AppWindowCommand::Fatal
    ));
    assert!(fixture.commands.try_recv().is_err());
    Ok(())
}
