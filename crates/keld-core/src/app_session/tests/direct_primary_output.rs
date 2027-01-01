//! Actual direct-owner terminal branches; injected verdicts do not certify an OS fault.

use std::cell::Cell;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use keld_runtime::primary::{PrimaryRoleConfig, PrimaryRoleSupervisor};
use keld_runtime::{RuntimeError, SupervisorOutcome};

use std::sync::atomic::Ordering;

use keld_wv::AppWindowCommand;

use super::super::{
    DirectPrimaryOwner, PrimaryRecoveryGate, SESSION_LIFECYCLE_QUIT, SessionShutdownState,
};

const SCENARIO_ENV: &str = "KELD_CORE_TEST_DIRECT_OUTPUT_SCENARIO";
const CHILD_PORT_ENV: &str = "KELD_CORE_TEST_DIRECT_OUTPUT_PORT";
const STDOUT_SENTINEL: &str = "GH1459_RETAINED_STDOUT";
const STDERR_SENTINEL: &str = "GH1459_RETAINED_STDERR";
const CHILD_READY: &[u8] = b"GH1459_CHILD_PARKED";
const CHILD_SELECTOR: &str = "app_session::tests::direct_primary_output::supervised_output_child";
const BOUND: Duration = Duration::from_secs(20);

thread_local! {
    // Set only by the isolated test's caller, then moved into that one owner thread.
    static SHUTDOWN_FAULT: Cell<Option<&'static str>> = const { Cell::new(None) };
}

pub(in crate::app_session) fn take_shutdown_fault() -> Option<&'static str> {
    SHUTDOWN_FAULT.with(Cell::take)
}

pub(in crate::app_session) fn apply_shutdown_fault(
    fault: &mut Option<&'static str>,
    branch: &'static str,
    outcome: SupervisorOutcome,
) -> SupervisorOutcome {
    let Some(expected) = fault.take() else {
        return outcome;
    };
    assert_eq!(branch, expected, "fault reached the wrong owner branch");
    assert!(
        matches!(outcome, SupervisorOutcome::Stopped),
        "real child shutdown must finish before injecting the verdict fault: {outcome:?}"
    );
    SupervisorOutcome::Failed(RuntimeError::Lifecycle {
        phase: branch,
        source: std::io::Error::other("GH1459_CONTROLLED_SHUTDOWN_FAILURE"),
    })
}

struct ReapedProbe(Child);

impl Drop for ReapedProbe {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn assert_isolated_output(selector: &str, branch: &str) {
    let mut stdout = tempfile::tempfile().expect("private probe stdout");
    let mut stderr = tempfile::tempfile().expect("private probe stderr");
    let mut probe = ReapedProbe(
        Command::new(std::env::current_exe().expect("test executable"))
            .args(["--exact", selector, "--nocapture", "--test-threads=1"])
            .env(SCENARIO_ENV, branch)
            .env_remove(CHILD_PORT_ENV)
            .stdin(Stdio::null())
            .stdout(Stdio::from(stdout.try_clone().expect("probe stdout clone")))
            .stderr(Stdio::from(stderr.try_clone().expect("probe stderr clone")))
            .spawn()
            .expect("spawn exact direct-owner probe"),
    );
    let deadline = Instant::now() + BOUND;
    let status = loop {
        if let Some(status) = probe.0.try_wait().expect("probe status") {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "direct-owner probe exceeded its bound"
        );
        // Observe process completion; time only bounds an unsuccessful observation.
        std::thread::park_timeout(Duration::from_millis(10));
    };
    stdout.seek(SeekFrom::Start(0)).expect("rewind stdout");
    stderr.seek(SeekFrom::Start(0)).expect("rewind stderr");
    let mut out = String::new();
    let mut err = String::new();
    stdout.read_to_string(&mut out).expect("read probe stdout");
    stderr.read_to_string(&mut err).expect("read probe stderr");
    assert!(
        status.success(),
        "probe failed: {status}; stdout={out}; stderr={err}"
    );
    assert!(
        out.contains("GH1459_BRANCH_VERDICT_OBSERVED"),
        "selector did not exercise the branch: {out}"
    );
    assert!(
        out.contains("KELD-RUNTIME-003"),
        "owning typed error vanished: {out}"
    );
    assert!(
        out.contains("GH1459_CONTROLLED_SHUTDOWN_FAILURE"),
        "injected failure vanished: {out}"
    );
    assert!(out.contains(branch), "wrong terminal branch: {out}");
    assert_eq!(
        err.matches(STDERR_SENTINEL).count(),
        1,
        "captured stderr missing or duplicated: {err}"
    );
    assert_eq!(
        out.matches(STDOUT_SENTINEL).count(),
        1,
        "captured stdout missing or duplicated: {out}"
    );
}

/// A real supervisor whose child is parked on the returned control stream.
fn parked_supervisor() -> (PrimaryRoleSupervisor, PrimaryRecoveryGate, TcpStream) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("private readiness control");
    listener
        .set_nonblocking(true)
        .expect("bounded readiness accept");
    let (supervisor, recovery) = PrimaryRoleSupervisor::start_with_bound_generations_gated(
        PrimaryRoleConfig::primary(std::env::current_exe().expect("test executable"))
            .args(["--exact", CHILD_SELECTOR, "--nocapture", "--test-threads=1"])
            .env(
                CHILD_PORT_ENV,
                listener
                    .local_addr()
                    .expect("private port")
                    .port()
                    .to_string(),
            )
            .env_remove(SCENARIO_ENV),
    )
    .expect("real role supervisor");
    let deadline = Instant::now() + BOUND;
    let mut control = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(
                    Instant::now() < deadline,
                    "supervised child never became ready"
                );
                std::thread::yield_now();
            }
            Err(error) => panic!("readiness accept: {error}"),
        }
    };
    control
        .set_nonblocking(false)
        .expect("blocking control read");
    control
        .set_read_timeout(Some(BOUND))
        .expect("bounded control read");
    let mut ready = [0; CHILD_READY.len()];
    control
        .read_exact(&mut ready)
        .expect("actual child readiness");
    assert_eq!(ready, CHILD_READY);
    (supervisor, recovery, control)
}

fn run_owner_branch(branch: &'static str) {
    let (supervisor, recovery, mut control) = parked_supervisor();
    SHUTDOWN_FAULT.with(|fault| fault.set(Some(branch)));
    let (window_commands, _window_events) = std::sync::mpsc::channel();
    let mut owner = DirectPrimaryOwner::start(
        supervisor,
        recovery,
        window_commands,
        SessionShutdownState::new(),
    )
    .expect("actual direct owner");
    let result = if branch == "requested shutdown" {
        owner.shutdown()
    } else {
        // Drop the only real command sender. A disconnected replacement lets Drop
        // retain its invariant while the actual owner selects Disconnected.
        let (replacement, _unused) = std::sync::mpsc::channel();
        drop(std::mem::replace(&mut owner.command_tx, replacement));
        owner.join()
    };
    let error = result.expect_err("controlled supervisor failure must stay terminal");
    println!("GH1459_BRANCH_VERDICT_OBSERVED {branch}: {error}");
    assert!(error.to_string().contains("KELD-RUNTIME-003"));
    // The independent control remains live until the supervisor has reaped the child.
    let mut end = [0];
    match control.read(&mut end) {
        Ok(0) => {}
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted
            ) => {}
        other => panic!("reaped child control remained live: {other:?}"),
    }
}

#[test]
fn requested_shutdown_forwards_output_after_failed_verdict() {
    const BRANCH: &str = "requested shutdown";
    if std::env::var(SCENARIO_ENV).as_deref() == Ok(BRANCH) {
        run_owner_branch(BRANCH);
    } else {
        assert_isolated_output(
            "app_session::tests::direct_primary_output::requested_shutdown_forwards_output_after_failed_verdict",
            BRANCH,
        );
    }
}

#[test]
fn owner_disconnect_forwards_output_after_failed_verdict() {
    const BRANCH: &str = "owner disconnect";
    if std::env::var(SCENARIO_ENV).as_deref() == Ok(BRANCH) {
        run_owner_branch(BRANCH);
    } else {
        assert_isolated_output(
            "app_session::tests::direct_primary_output::owner_disconnect_forwards_output_after_failed_verdict",
            BRANCH,
        );
    }
}

/// Bun exits after the owner acknowledged the Quit and before the router accepts
/// it, so the router only sees a closed owner. A failed owner must still end the
/// UI loop with `Fatal`; a normal exit must end it with `Quit`.
#[test]
fn owner_that_ends_during_quit_is_fatal_to_the_ui_only_when_it_failed() {
    for failed in [true, false] {
        let (supervisor, recovery, mut control) = parked_supervisor();
        let (mut router, _client, _fixture_owner, window_events) =
            super::initial_ready_router_with_window_loop();
        router.window_ready.store(true, Ordering::Release);
        SHUTDOWN_FAULT.with(|fault| fault.set(failed.then_some("accepted Quit")));
        let mut owner = DirectPrimaryOwner::start(
            supervisor,
            recovery,
            router.window_commands.clone(),
            router.shutdown.clone(),
        )
        .expect("actual direct owner");
        router.guardian = owner.handle();
        owner.attach_router(router.clone()).expect("attach router");

        assert!(router.shutdown.reserve_guarded(SESSION_LIFECYCLE_QUIT));
        router
            .guardian
            .prepare_accepted_shutdown()
            .expect("owner acknowledges the Quit");
        control.write_all(&[0]).expect("let the child exit");
        let deadline = Instant::now() + BOUND;
        while !owner
            .handle
            .as_ref()
            .is_some_and(std::thread::JoinHandle::is_finished)
        {
            assert!(Instant::now() < deadline, "owner outlived its child");
            std::thread::yield_now();
        }
        assert!(
            router
                .shutdown
                .accept_reserved_guarded(SESSION_LIFECYCLE_QUIT)
        );
        router
            .finish_tail("lifecycle Quit")
            .expect("a closed owner reads as success");

        let first = window_events.try_recv().expect("terminal UI command");
        assert_eq!(matches!(first, AppWindowCommand::Fatal), failed);
        assert_eq!(matches!(first, AppWindowCommand::Quit), !failed);
        assert_eq!(owner.join().is_err(), failed);
    }
}

#[test]
fn supervised_output_child() {
    let Some(port) = std::env::var_os(CHILD_PORT_ENV) else {
        return;
    };
    let mut control = TcpStream::connect((
        "127.0.0.1",
        port.to_str()
            .expect("control port")
            .parse::<u16>()
            .expect("numeric port"),
    ))
    .expect("connect readiness control");
    writeln!(std::io::stdout(), "{STDOUT_SENTINEL}").expect("write captured stdout");
    std::io::stdout().flush().expect("flush captured stdout");
    writeln!(std::io::stderr(), "{STDERR_SENTINEL}").expect("write captured stderr");
    std::io::stderr().flush().expect("flush captured stderr");
    control
        .write_all(CHILD_READY)
        .expect("publish independent readiness");
    let mut stop = [0];
    let _ = control.read_exact(&mut stop);
}

#[test]
fn stream_failure_preserves_the_other_stream_and_both_errors() {
    let output = keld_runtime::CapturedOutput {
        stdout: "retained stdout\n".to_owned(),
        stderr: "retained stderr\n".to_owned(),
        stdout_dropped_bytes: 7,
        stderr_dropped_bytes: 11,
        ..Default::default()
    };
    let stdout_path = tempfile::NamedTempFile::new().expect("stdout sink");
    let stderr_path = tempfile::NamedTempFile::new().expect("stderr sink");
    let mut failed_stdout = std::fs::File::open(stdout_path.path()).expect("read-only stdout");
    let mut failed_stderr = std::fs::File::open(stderr_path.path()).expect("read-only stderr");
    let mut good_stdout = Vec::new();
    let mut good_stderr = Vec::new();

    let error = super::super::forward_direct_primary_output_to(
        &output,
        &mut failed_stdout,
        &mut good_stderr,
    )
    .expect_err("read-only stdout must fail");
    assert!(error.to_string().contains("primary stdout forwarding"));
    let stderr_notice = keld_runtime::CapturedOutput::elision_notice(11).expect("stderr notice");
    assert_eq!(
        good_stderr,
        format!("retained stderr\n{stderr_notice}").as_bytes()
    );

    let error = super::super::forward_direct_primary_output_to(
        &output,
        &mut good_stdout,
        &mut failed_stderr,
    )
    .expect_err("read-only stderr must fail");
    assert!(error.to_string().contains("primary stderr forwarding"));
    let stdout_notice = keld_runtime::CapturedOutput::elision_notice(7).expect("stdout notice");
    assert_eq!(
        good_stdout,
        format!("retained stdout\n{stdout_notice}").as_bytes()
    );

    let error = super::super::forward_direct_primary_output_to(
        &output,
        &mut failed_stdout,
        &mut failed_stderr,
    )
    .expect_err("both read-only sinks must fail");
    let detail = error.to_string();
    assert!(detail.contains("primary stdout forwarding"));
    assert!(detail.contains("primary stderr forwarding"));
}

#[test]
fn terminal_failure_survives_failed_sink_with_output_forwarded_once() {
    // Exercises the production finishing helper, not a natural supervisor fault.
    let output = keld_runtime::CapturedOutput {
        stdout: "terminal stdout\n".to_owned(),
        stderr: "terminal stderr\n".to_owned(),
        ..Default::default()
    };
    for fail_stdout in [true, false] {
        let sink = tempfile::NamedTempFile::new().expect("read-only sink path");
        let mut failed = std::fs::File::open(sink.path()).expect("read-only sink");
        let mut healthy = Vec::new();
        let owner_error = super::super::app_runtime_fatal(
            "primary supervisor",
            &RuntimeError::Lifecycle {
                phase: "natural terminal fixture",
                source: std::io::Error::other("GH1460_OWNER_FAILURE"),
            },
        );
        let error = if fail_stdout {
            super::super::finish_direct_primary_output(
                Err(owner_error),
                &output,
                &mut failed,
                &mut healthy,
            )
        } else {
            super::super::finish_direct_primary_output(
                Err(owner_error),
                &output,
                &mut healthy,
                &mut failed,
            )
        }
        .expect_err("owner and read-only sink failures must survive");
        assert_eq!(error.code, "KELD-CORE-033");
        assert_eq!(error.phase, "primary supervisor");
        assert!(super::super::owner_cause_outranks_window(&error));
        let detail = error.to_string();
        let owner = detail
            .find("GH1460_OWNER_FAILURE")
            .expect("owner failure retained");
        let phase = if fail_stdout {
            "primary stdout forwarding"
        } else {
            "primary stderr forwarding"
        };
        let forwarding = detail.find(phase).expect("sink failure retained");
        assert!(
            owner < forwarding,
            "owner error must precede cleanup: {detail}"
        );
        assert!(detail.contains("KELD-RUNTIME-003"));
        assert_eq!(
            healthy,
            if fail_stdout {
                output.stderr.as_bytes()
            } else {
                output.stdout.as_bytes()
            },
            "healthy stream must be forwarded exactly once"
        );
    }

    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    super::super::finish_direct_primary_output(Ok(()), &output, &mut stdout, &mut stderr)
        .expect("healthy termination");
    assert_eq!(stdout, output.stdout.as_bytes());
    assert_eq!(stderr, output.stderr.as_bytes());
}

#[test]
fn explicit_owner_failures_keep_their_phase_when_a_sink_fails() {
    // Exercises the production finishing helper, shared by both explicit owner exits.
    let output = keld_runtime::CapturedOutput {
        stdout: "terminal stdout\n".to_owned(),
        stderr: "terminal stderr\n".to_owned(),
        ..Default::default()
    };
    for owner_phase in ["primary shutdown", "direct primary owner"] {
        for fail_stdout in [true, false] {
            let sink = tempfile::NamedTempFile::new().expect("read-only sink path");
            let mut failed = std::fs::File::open(sink.path()).expect("read-only sink");
            let mut healthy = Vec::new();
            let owner_error = super::super::app_runtime(
                owner_phase,
                &RuntimeError::Lifecycle {
                    phase: "explicit owner fixture",
                    source: std::io::Error::other("GH1460_OWNER_FAILURE"),
                },
            );
            let error = if fail_stdout {
                super::super::finish_direct_primary_output(
                    Err(owner_error),
                    &output,
                    &mut failed,
                    &mut healthy,
                )
            } else {
                super::super::finish_direct_primary_output(
                    Err(owner_error),
                    &output,
                    &mut healthy,
                    &mut failed,
                )
            }
            .expect_err("owner and read-only sink failures must survive");
            assert_eq!(error.code, "KELD-CORE-037");
            assert_eq!(error.phase, owner_phase);
            let detail = error.to_string();
            let owner = detail
                .find("GH1460_OWNER_FAILURE")
                .expect("owner failure retained");
            let phase = if fail_stdout {
                "primary stdout forwarding"
            } else {
                "primary stderr forwarding"
            };
            let forwarding = detail.find(phase).expect("sink failure retained");
            assert!(
                owner < forwarding,
                "owner error must precede cleanup: {detail}"
            );
            assert!(detail.contains("KELD-RUNTIME-003"));
            assert_eq!(
                healthy,
                if fail_stdout {
                    output.stderr.as_bytes()
                } else {
                    output.stdout.as_bytes()
                },
                "healthy stream must be forwarded exactly once"
            );
        }
    }
}
