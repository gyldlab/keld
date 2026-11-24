//! Process-main Windows proof of the existing Core/native route owners.
//! The controlled role uses source codecs; no complete SDK/provider claim follows.
use super::{RendererDispatch, RendererInput, RendererOutcomes};
use crate::app_session::graph_contract::tests::{
    prepared_numeric_route_source, prepared_original_route_source,
    prepared_packed_original_request_source, prepared_public_original_request_source,
};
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
use keld_wv::webview2::{RendererOutcomeWake, WebView2Engine, WindowsAppMainOwner};
use keld_wv::{ApplicationNameForUserAgent, NativeNavigationContext, OriginalNavigationFact};
use std::cell::Cell;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

mod controller;
mod packed_observation;
use controller::Controller;

const BOUND: Duration = Duration::from_secs(35);
type NativeFact = (NativeNavigationContext, OriginalNavigationFact);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NumericCase {
    Allow,
    Deny,
    ApplicationError,
    HeldReply,
    Replay,
    Iframe,
}

fn init_failed(error: &HostAppError) -> ! {
    panic!("actual Windows Init failed: {error}");
}

pub(in crate::app_session) fn run_main() {
    // This selector exists only in the opt-in process-main acceptance target.
    let early_listener = match std::env::var_os("KELD_TEST_WINDOWS_CORE_EARLY_LISTENER") {
        None => false,
        Some(value) if value == "1" => true,
        Some(_) => panic!("early-listener acceptance selector must be absent or 1"),
    };
    let numeric = match std::env::var_os("KELD_TEST_WINDOWS_CORE_NUMERIC") {
        None => None,
        Some(value) if value == "allow" => Some(NumericCase::Allow),
        Some(value) if value == "deny" => Some(NumericCase::Deny),
        Some(value) if value == "error" => Some(NumericCase::ApplicationError),
        Some(value) if value == "held" => Some(NumericCase::HeldReply),
        Some(value) if value == "replay" => Some(NumericCase::Replay),
        Some(value) if value == "iframe" => Some(NumericCase::Iframe),
        Some(_) => {
            panic!(
                "numeric acceptance selector must be absent, allow, deny, error, held, replay or iframe"
            )
        }
    };
    let selected_roundtrip = match std::env::var_os("KELD_TEST_WINDOWS_CORE_ROUNDTRIP") {
        None => false,
        Some(value) if value == "1" => true,
        Some(_) => panic!("roundtrip acceptance selector must be absent or 1"),
    };
    let request_roundtrip = match std::env::var_os("KELD_TEST_WINDOWS_CORE_REQUEST_ROUNDTRIP") {
        None => false,
        Some(value) if value == "1" => true,
        Some(_) => panic!("request-roundtrip selector must be absent or 1"),
    };
    // Opt-in acceptance-only join of the real native request with the exact
    // prior B2 independently qualified packed SDK; no production boot selector.
    let packed_request = match std::env::var_os("KELD_TEST_WINDOWS_CORE_REQUEST_PACKED") {
        None => false,
        Some(value) if value == "1" => true,
        Some(_) => panic!("packed-request selector must be absent or 1"),
    };
    assert!(
        !packed_request || request_roundtrip,
        "packed requires actual request acceptance"
    );
    // Separate opt-in public SDK test only; no production grant or implicit
    // fallback to the old B2 packaged providers/tsconfig override.
    let public_sdk = match std::env::var_os("KELD_TEST_WINDOWS_CORE_REQUEST_PUBLIC_SDK") {
        None => false,
        Some(value) if value == "1" => true,
        Some(_) => panic!("public SDK test selector must be absent or 1"),
    };
    assert!(
        !public_sdk || (request_roundtrip && !packed_request),
        "public SDK mode requires the real request lane without old B2 fallback"
    );
    let roundtrip = selected_roundtrip || numeric.is_some();
    assert!(
        u8::from(early_listener)
            + u8::from(selected_roundtrip)
            + u8::from(request_roundtrip)
            + u8::from(numeric.is_some())
            <= 1,
        "select one native fixture mode"
    );
    let refuse_terminal = match std::env::var_os("KELD_TEST_WINDOWS_CORE_TERMINAL_FENCE_REJECT") {
        None => false,
        Some(value) if value == "1" => true,
        Some(_) => panic!("terminal-fence selector must be absent or 1"),
    };
    let host = install_host_death_job().expect("real process-lifetime Windows custody");
    let families = WindowsPrimaryFamilies::new();
    let name = ApplicationNameForUserAgent::new(String::from("core-native-route/1.0"))
        .expect("valid fixture application name");
    let (_stage, prepared, preload, guard, packed_role) = if public_sdk {
        let provider_root = std::env::var_os("KELD_TEST_PINNED_WINDOWS_PUBLIC_PROVIDERS")
            .map(PathBuf::from)
            .expect("new W6 independently rehashed public provider root must be explicit");
        let (stage, source, preload, guard, role) =
            prepared_public_original_request_source(name, &provider_root);
        (stage, source, preload, guard, Some(role))
    } else if packed_request {
        let provider_root = std::env::var_os("KELD_TEST_PINNED_WINDOWS_PROVIDERS")
            .map(PathBuf::from)
            .expect("exact old B2 provider root must be explicit");
        let (stage, source, preload, guard, role) =
            prepared_packed_original_request_source(name, &provider_root);
        (stage, source, preload, guard, Some(role))
    } else {
        let (stage, source, preload, guard) = match numeric {
            Some(case) => prepared_numeric_route_source(
                name,
                match case {
                    NumericCase::Allow => "allow",
                    NumericCase::Deny => "deny",
                    NumericCase::ApplicationError => "error",
                    NumericCase::HeldReply => "held",
                    NumericCase::Replay => "replay",
                    NumericCase::Iframe => "iframe",
                },
            ),
            None => {
                prepared_original_route_source(name, early_listener, roundtrip, request_roundtrip)
            }
        };
        (stage, source, preload, guard, None)
    };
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
    let mut config = PrimaryRoleConfig::primary("bun")
        .arg("--define=__KELD_RUNTIME_PROCESS_FACTS__:true")
        .arg("--define=__KELD_CORE_ROUTE_ACCEPTANCE__:true")
        .arg(format!(
            "--define=__KELD_CORE_ROUNDTRIP_ACCEPTANCE__:{roundtrip}"
        ))
        .arg(format!(
            "--define=__KELD_CORE_REQUEST_ROUNDTRIP_ACCEPTANCE__:{request_roundtrip}"
        ))
        .require_runtime_process_facts()
        .windows_primary_families(families.clone());
    if request_roundtrip {
        let root = preload
            .parent()
            .expect("verified selected preload parent")
            .parent()
            .expect("verified staged original root")
            .canonicalize()
            .expect("retained Windows original graph root");
        let launch_facts =
            crate::app_session::windows_launch_facts::original_fixture_launch_argument(
                &prepared, &root,
            )
            .expect("real selected Windows launch facts");
        config = config
            .source_recheck(prepared.launch_graph().clone())
            .env_remove(keld_runtime::primary::BUN_OPTIONS_ENV)
            .arg("--no-env-file")
            .arg("--no-install");
        if !packed_request && !public_sdk {
            config = config.arg(format!(
                "--tsconfig-override={}",
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("src/app_session/tests/fixtures/core_original_request_tsconfig.json")
                    .display()
            ));
        }
        config = config
            .arg("--define=process.env.KELD_NATIVE_WINDOW_FACADE:\"1\"")
            .arg("--define=__KELD_WINDOWS_HOST__:true")
            .arg("--define=__KELD_WINDOWS_DESKTOP_SNAPSHOT__:true")
            .arg(launch_facts);
    }
    config = config
        .arg(format!(
            "--define=__KELD_CORE_NUMERIC_ACCEPTANCE__:{}",
            numeric.is_some()
        ))
        .arg(format!(
            "--define=__KELD_CORE_NUMERIC_ERROR_ACCEPTANCE__:{}",
            numeric == Some(NumericCase::ApplicationError)
        ))
        .arg(format!(
            "--define=__KELD_CORE_NUMERIC_HELD_ACCEPTANCE__:{}",
            numeric == Some(NumericCase::HeldReply)
        ));
    let (supervisor, recovery, bound, control) = if let Some(script) = packed_role.as_deref() {
        AcceptedRole::start_gated_with_script(config, script)
    } else {
        AcceptedRole::start_gated_with_config(config)
    };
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
        Some(&guard),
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
    let terminal_handle = handle.clone();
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
        early_listener || selected_roundtrip,
        roundtrip,
        request_roundtrip,
        packed_request || public_sdk,
        public_sdk,
        numeric,
    );
    let controlled = thread::spawn(move || controller.run());
    let terminal_calls = Cell::new(0_u32);
    let release_entered = Cell::new(false);
    let mut before_stop = || {
        terminal_calls.set(terminal_calls.get() + 1);
        if refuse_terminal {
            return Err(keld_wv::WvError::EventLoop(String::from(
                "test refused native terminal fence",
            )));
        }
        terminal_handle
            .window_main_owner_stopping(true)
            .map_err(|error| keld_wv::WvError::EventLoop(error.to_string()))
    };
    let mut no_dialog = |_: &mut keld_wv::webview2::WindowsDialogParentResolver<'_>, _| Ok(());
    let native = engine.run_app_until_quit_with_main_owner(
        command_rx,
        events.clone(),
        AppReadyTrigger::HostInitialized,
        || {
            init.set(Instant::now() + keld_wv::INITIAL_MILESTONE_DEADLINE)
                .expect("one actual UI entry clock");
        },
        |deadline| {
            release_entered.set(true);
            assert_eq!(
                terminal_calls.get(),
                1,
                "actual Core fence precedes release witness"
            );
            assert!(
                terminal_handle
                    .shutdown
                    .reader_stop
                    .load(std::sync::atomic::Ordering::Acquire)
            );
            families.observe_non_family_exit(&host, deadline)
        },
        WindowsAppMainOwner::new(&mut before_stop, &mut no_dialog),
    );
    if refuse_terminal {
        assert_eq!(terminal_calls.get(), 1, "one actual refused callback");
        assert!(
            !release_entered.get(),
            "refusal cannot call the release witness"
        );
        assert!(
            engine.retains_failed_build(),
            "failed fence retains native run even before normal cleanup"
        );
        assert!(native.as_ref().err().is_some_and(|error| {
            error
                .to_string()
                .contains("test refused native terminal fence")
        }));
        println!(
            "KELD_CORE_TERMINAL_FENCE_RETAINED callback_calls=1 release_witness=false retained_owner=true"
        );
        std::io::stdout()
            .flush()
            .expect("refusal evidence before fatal process exit");
        // The engine, actual controller, dispatch, router, Runtime and source
        // owners remain on this stack. This is an intentional failed Host exit,
        // never a cleanup receipt; process-lifetime Job custody ends descendants.
        std::process::exit(73);
    }
    // A failure before the terminal callback must retain its original native
    // cause for this process-main acceptance; a boolean alone hides the fault.
    if !release_entered.get() {
        eprintln!(
            "KELD_CORE_NATIVE_PRE_RELEASE_FAILURE native={native:?} terminal_calls={} release_entered=false",
            terminal_calls.get()
        );
    }
    assert_eq!(
        terminal_calls.get(),
        1,
        "actual native stop called Core fence once"
    );
    assert!(release_entered.get(), "normal run proved physical release");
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
        "KELD_CORE_TERMINAL_FENCE_DONE callback_calls=1 actual_native_release=true all_owners_clean=true"
    );
    if let Some(case) = numeric {
        println!(
            "KELD_CORE_NUMERIC_DONE case={case:?} real_window=true authenticated_bun=true native_invoke=true original_result_posted=true consumer_return=true cleanup=true"
        );
    }
    if request_roundtrip {
        println!(
            "KELD_CORE_REQUEST_ROUNDTRIP_DONE actual_request=true bun_ipc_main=true actual_main_resp=true original_page_callback=true stale_no_replay=true physical_wm_close_dirty_veto=true ring_releases=1 all_owners_clean=true"
        );
        if packed_request || public_sdk {
            println!(
                "KELD_CORE_B2_NATIVE_PACKED_DONE provider_graph_bound=true packed_main_imports=true packed_transport_in_main=true worker_import_requires_separate_b2_witness=true actual_webview_request=true real_native_source_nonce_role=true clean_shutdown=true release_gate_unchanged=true"
            );
        }
        if public_sdk {
            println!(
                "KELD_CORE_B2_PUBLIC_SDK_NATIVE_DONE actual_public_constructor=true actual_public_loadURL=true loaded_after_real_native_finish=true local_refusal_no_effect=true host_refusal_no_effect=true spoof_event_no_settlement=true original_callback=true actual_event_released=true all_owners_clean=true test_only=true"
            );
        }
    } else if roundtrip {
        println!(
            "KELD_CORE_ROUNDTRIP_DONE actual_preflight=true actual_renderer_send=true actual_main_consumer=true addressed_native_reply=true actual_ring_release=true all_owners_clean=true"
        );
    } else {
        println!(
            "KELD_CORE_NATIVE_ROUTE_DONE actual_commit=true actual_registration=true held_receipt_no_route=true exact_paid_route=true native_disposed=true actual_event_consumed=true held_terminal_no_release=true"
        );
    }
    if early_listener {
        println!(
            "KELD_CORE_EARLY_LISTENER_DONE actual_early_capture=true actual_listener_consumer=true all_owners_clean=true"
        );
    }
}
