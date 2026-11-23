//! Process-main Windows proof of the existing Core/native route owners.
//! The controlled role uses source codecs; no complete SDK/provider claim follows.
use super::{RendererDispatch, RendererInput, RendererOutcomes};
use crate::app_session::graph_contract::tests::prepared_original_route_source;
use crate::app_session::tests::accepted_primary_identity_linux::AcceptedRole;
use crate::app_session::{
    AppReadyTrigger, AppWindowCommand, DirectPrimaryOwner, HostAppError, PrimaryCallerContext,
    PrimaryRouter, PrimaryRouterHandle, SessionShutdownState, coordinate_window_events,
};
use keld_runtime::primary::PrimaryRoleConfig;
use keld_runtime::windows_job::{WindowsPrimaryFamilies, install_host_death_job};
use keld_wv::renderer_bridge::{
    RendererBridgeEndpoint, RendererBridgeOperation, RendererBridgeOutcome, RendererBridgeRequest,
    RendererOutcomeProgress,
};
use keld_wv::renderer_contract::CheckedNativeDocumentLease;
use keld_wv::webview2::{RendererOutcomeWake, WebView2Engine};
use keld_wv::{ApplicationNameForUserAgent, NativeNavigationContext, OriginalNavigationFact};
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

mod controller;
use controller::Controller;

const BOUND: Duration = Duration::from_secs(35);
type NativeFact = (NativeNavigationContext, OriginalNavigationFact);

fn init_failed(error: &HostAppError) -> ! {
    panic!("actual Windows Init failed: {error}");
}

pub(in crate::app_session) fn run_main() {
    let host = install_host_death_job().expect("real process-lifetime Windows custody");
    let families = WindowsPrimaryFamilies::new();
    let (_stage, prepared, preload) = prepared_original_route_source(
        ApplicationNameForUserAgent::new(String::from("core-native-route/1.0"))
            .expect("valid fixture application name"),
    );
    let code_root = preload
        .parent()
        .expect("preload directory")
        .parent()
        .expect("retained copied source")
        .join("client/assets")
        .canonicalize()
        .expect("real admitted code root");
    let uri = keld_guard::AdmittedRootUrl::from_normalized_drive_path(&code_root)
        .expect("actual retained source URL")
        .url_for(
            &keld_guard::RootRelativeComponents::from_graph_path("nested/editor.html")
                .expect("selected original entry"),
            None,
        )
        .expect("qualified original entry URL");
    let (supervisor, recovery, bound, control) = AcceptedRole::start_gated_with_config(
        PrimaryRoleConfig::primary("bun")
            .arg("--define=__KELD_RUNTIME_PROCESS_FACTS__:true")
            .arg("--define=__KELD_CORE_ROUTE_ACCEPTANCE__:true")
            .require_runtime_process_facts()
            .windows_primary_families(families.clone()),
    );
    let selected = prepared
        .bind_runtime(&bound)
        .expect("actual authenticated Runtime facts");
    let (commands, command_rx) = mpsc::channel();
    let shutdown = SessionShutdownState::new();
    let mut owner =
        DirectPrimaryOwner::start(supervisor, recovery, commands.clone(), shutdown.clone())
            .expect("actual Runtime recovery and shutdown owner");
    let router = PrimaryRouter::start_bound(
        bound,
        commands.clone(),
        owner.handle(),
        shutdown,
        None,
        Some(true),
        Some(Arc::new(selected)),
    )
    .expect("production original primary router");
    let handle = router.handle();
    owner
        .attach_router(handle.clone())
        .expect("actual primary owner/router attachment");
    let caller = {
        let current = handle.current.lock().expect("canonical current owner");
        let active = current.as_ref().expect("authenticated primary");
        PrimaryCallerContext {
            identity: active.identity,
            attempt: active.attempt,
            reader_stop: Arc::clone(&active.reader_stop),
        }
    };

    // Each relay has one bounded position and moves the SAME original value.
    let (native_requests, request_rx) = mpsc::sync_channel(1);
    let (request_tx, core_requests) = mpsc::sync_channel(1);
    let (core_outcomes, outcome_rx) = mpsc::sync_channel(1);
    let (outcome_tx, native_outcomes) = mpsc::sync_channel(1);
    let outcomes = Arc::new(RendererOutcomes::new(core_outcomes));
    let mut dispatch = RendererDispatch {
        input: Arc::new(Mutex::new(RendererInput {
            requests: core_requests,
            active: None,
        })),
        outcomes: Arc::clone(&outcomes),
        worker: None,
        terminal: Arc::new(OnceLock::new()),
        after_failure: None,
    };
    let terminal = dispatch.completion();
    let endpoint = RendererBridgeEndpoint::new(
        native_requests,
        native_outcomes,
        keld_ipc::channel_table::ECHO.wire_id(),
    )
    .with_outcome_progress(Arc::clone(&outcomes) as Arc<dyn RendererOutcomeProgress>);
    let (facts, fact_rx) = mpsc::sync_channel::<NativeFact>(4);
    let mut engine = WebView2Engine::new_dev_ephemeral().expect("real process-main Windows engine");
    engine
        .select_desktop_observation()
        .expect("actual selected desktop owner");
    let wake = engine
        .attach_selected_renderer(endpoint, move |context, fact| {
            facts
                .try_send((context, fact))
                .map_err(|error| keld_wv::WvError::EventLoop(format!("native fact relay: {error}")))
        })
        .expect("actual managed renderer endpoint");
    let dispatch_wake = wake.clone();
    dispatch
        .start(handle.clone(), move || dispatch_wake.notify())
        .expect("production renderer dispatch");

    let (events, event_rx) = mpsc::channel();
    let (ready, ready_rx) = mpsc::sync_channel(1);
    let init = Arc::new(OnceLock::new());
    let event_init = Arc::clone(&init);
    let event_handle = handle.clone();
    let event_commands = commands.clone();
    let event_terminal = Arc::clone(&terminal);
    let coordinator = thread::spawn(move || {
        coordinate_window_events(
            &event_rx,
            &event_handle,
            &event_commands,
            AppReadyTrigger::HostInitialized,
            |_| {
                ready.try_send(()).expect("one actual selected Ready");
                Ok(())
            },
            Some((&event_init, init_failed)),
            Some(&event_terminal),
        )
    });
    let controller = Controller::new(
        handle,
        caller,
        control,
        preload,
        uri,
        commands.clone(),
        ready_rx,
        request_rx,
        request_tx,
        outcome_rx,
        outcome_tx,
        fact_rx,
        outcomes,
        wake,
    );
    let controlled = thread::spawn(move || controller.run());
    let native = engine.run_app_until_quit(
        command_rx,
        events.clone(),
        AppReadyTrigger::HostInitialized,
        || {
            init.set(Instant::now() + keld_wv::INITIAL_MILESTONE_DEADLINE)
                .expect("one actual UI entry clock");
        },
        |deadline| families.observe_non_family_exit(&host, deadline),
    );
    let controller_result = controlled.join();
    drop(engine);
    drop(events);
    let event_result = coordinator
        .join()
        .expect("actual Window event coordinator joined");
    drop(terminal);
    let router_result = router.shutdown();
    let renderer_result = dispatch.finish_released();
    let owner_result = owner.shutdown();
    eprintln!(
        "KELD_CORE_NATIVE_RESULTS native={native:?} events={event_result:?} router={router_result:?} renderer={renderer_result:?} owner={owner_result:?}"
    );
    controller_result.expect("actual native route controller");
    native.expect("actual Windows UI release and non-family exit census");
    event_result.expect("actual Window coordinator");
    router_result.expect("actual reader/writer cleanup");
    renderer_result.expect("actual request EOF and outcome cleanup");
    owner_result.expect("actual Runtime supervisor cleanup");
    println!(
        "KELD_CORE_NATIVE_ROUTE_DONE actual_commit=true actual_registration=true held_receipt_no_route=true exact_paid_route=true native_disposed=true"
    );
}
