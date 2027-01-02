//! Control byte/deadline and terminal-diagnostic contracts.

use std::io::{BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::os::windows::process::CommandExt as _;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::support::control::{
    HandshakeKillSwitches, LeasedReadyHost, accept_control_until,
    accept_ready_generation_with_descendant, accept_ready_generation_with_descendant_within,
    accept_ready_generation_with_lease, read_control_line_or_host_failure, try_read_control_line,
};
use crate::support::process::{
    PIPE_DRAIN_KILL_SWITCH, PipeText, exited_child_output, open_process_for_wait, pipe_text_by,
    read_pipe_on_thread, read_pipe_when_drained, wait_for_child_process,
    wait_for_child_process_reporting, wait_for_cleanup_sentinel,
    wait_for_cleanup_sentinel_reporting, wait_for_process_signal,
};
use crate::{CONTROL_LINE_LIMIT, PRODUCT_DEADLINE, startup_kill_switch, wait_child};
use windows_sys::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};

#[test]
fn control_line_preserves_the_byte_limit_and_expired_read_does_not_consume_data() {
    assert_eq!(CONTROL_LINE_LIMIT, 4096);
    for size in [4096, 4097] {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("control boundary listener");
        let mut peer =
            TcpStream::connect(listener.local_addr().expect("address")).expect("control peer");
        let (stream, _) = listener.accept().expect("accept control peer");
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("original timeout");
        let mut reader = BufReader::new(stream);
        let mut message = vec![b'x'; size - 1];
        message.push(b'\n');
        peer.write_all(&message).expect("send control boundary");
        let expired = try_read_control_line(&mut reader, Instant::now());
        assert_eq!(
            expired.err().as_deref(),
            Some("control line deadline elapsed")
        );
        let actual = try_read_control_line(&mut reader, Instant::now() + Duration::from_secs(1));
        if size == 4096 {
            assert_eq!(actual.expect("exact control bound").len(), 4095);
        } else {
            assert_eq!(
                actual.err().as_deref(),
                Some("control line exceeds 4096 bytes")
            );
        }
        assert_eq!(
            reader.get_ref().read_timeout().expect("restored timeout"),
            Some(Duration::from_secs(2))
        );
    }
}

#[test]
fn startup_terminal_record_preserves_host_failure_output() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("diagnostic control listener");
    let mut writer = TcpStream::connect(listener.local_addr().expect("control address"))
        .expect("diagnostic control peer");
    let (stream, _) = listener.accept().expect("accept diagnostic peer");
    let mut reader = BufReader::new(stream);
    writer
        .write_all(b"READY\nLINK_EOF\n")
        .expect("control records");
    let mut child = Command::new("cmd.exe")
        .args([
            "/d",
            "/c",
            "echo KEL265_DIAGNOSTIC_STDOUT & echo KEL265_DIAGNOSTIC_STDERR 1>&2 & exit /b 23",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("diagnostic child");
    let status = wait_child(&mut child, Instant::now() + PRODUCT_DEADLINE);
    assert_eq!(status.code(), Some(23));
    assert_eq!(
        read_control_line_or_host_failure(&mut reader, &mut child, "fixture READY"),
        "READY"
    );
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        read_control_line_or_host_failure(&mut reader, &mut child, "fixture READY")
    }))
    .expect_err("terminal startup record must preserve the failed child diagnostics");
    let message = failure
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| failure.downcast_ref::<&str>().copied())
        .expect("panic message");
    for expected in [
        "LINK_EOF",
        "fixture READY",
        "KEL265_DIAGNOSTIC_STDOUT",
        "KEL265_DIAGNOSTIC_STDERR",
        "exit code: 23",
    ] {
        assert!(message.contains(expected), "missing {expected}: {message}");
    }
    assert!(
        child.stdout.is_none() && child.stderr.is_none(),
        "both captures were consumed"
    );
}

#[test]
fn startup_eof_before_ready_reports_last_valid_phase_and_host_failure_output() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("pre-ready control listener");
    let mut peer = TcpStream::connect(listener.local_addr().expect("control address"))
        .expect("pre-ready control peer");
    peer.write_all(b"HELLO 31337 fixture-private-app-link-token\nDESCENDANT 31338\nLINK_EOF\n")
        .expect("pre-ready terminal records");
    let mut child = Command::new("cmd.exe")
        .args([
            "/d",
            "/c",
            "echo KEL257_DIAGNOSTIC_STDOUT & echo KEL257_DIAGNOSTIC_STDERR 1>&2 & exit /b 23",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("pre-ready diagnostic child");
    let child_pid = child.id();
    assert_eq!(
        wait_child(&mut child, Instant::now() + PRODUCT_DEADLINE).code(),
        Some(23)
    );
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        accept_ready_generation_with_descendant(&listener, &mut child)
    }))
    .expect_err("LINK_EOF before READY must fail generation acceptance");
    let message = failure
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| failure.downcast_ref::<&str>().copied())
        .expect("panic message");
    for expected in [
        "awaiting READY",
        "last valid phase=DESCENDANT",
        "LINK_EOF",
        "exit code: 23",
        "stdout:\nKEL257_DIAGNOSTIC_STDOUT",
        "stderr:\nKEL257_DIAGNOSTIC_STDERR",
    ] {
        assert!(message.contains(expected), "missing {expected}: {message}");
    }
    assert!(
        message.contains("observed child exited while awaiting READY")
            && !message.contains("host exited while awaiting READY"),
        "only the passed child HANDLE was observed; the Host has not been proven exited: {message}"
    );
    assert!(
        message.contains(&format!("child pid={child_pid}")),
        "missing actual child identity: {message}"
    );
    assert!(
        !message.contains("fixture-private-app-link-token")
            && !message.contains("last valid phase=READY"),
        "diagnostic disclosed HELLO data or advanced past terminal failure: {message}"
    );
    assert!(
        child.stdout.is_none() && child.stderr.is_none(),
        "both exited-child captures were consumed"
    );
}

#[test]
fn startup_eof_before_ready_reports_live_host_without_consuming_output() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("live pre-ready listener");
    let mut peer = TcpStream::connect(listener.local_addr().expect("control address"))
        .expect("live pre-ready peer");
    peer.write_all(b"HELLO 31337 fixture-private-app-link-token\nDESCENDANT 31338\nLINK_EOF\n")
        .expect("live pre-ready terminal records");
    // The retained stdin writer keeps this command blocked on an observable
    // resource, independently of the control helper's two-second exit wait.
    let mut child = Command::new("cmd.exe")
        .args(["/d", "/c", "set /p KEL257_INPUT="])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("stdin-blocked diagnostic child");
    let child_pid = child.id();
    let started = Instant::now();
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        accept_ready_generation_with_descendant(&listener, &mut child)
    }));
    let elapsed = started.elapsed();
    let observed_status = child.try_wait().expect("observe live child after failure");
    let captures_retained = child.stdout.is_some() && child.stderr.is_some();
    if observed_status.is_none() {
        child.kill().expect("clean up stdin-blocked child");
        wait_child(&mut child, Instant::now() + PRODUCT_DEADLINE);
    }
    let failure = outcome.expect_err("a live child cannot turn LINK_EOF into READY");
    let message = failure
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| failure.downcast_ref::<&str>().copied())
        .expect("panic message");
    for expected in [
        "awaiting READY",
        "last valid phase=DESCENDANT",
        "LINK_EOF",
        "child status=still running",
        "stdout/stderr=not read while child is alive",
    ] {
        assert!(message.contains(expected), "missing {expected}: {message}");
    }
    assert!(
        message.contains(&format!("child pid={child_pid}")),
        "missing actual live-child identity: {message}"
    );
    assert!(
        !message.contains("exit code:")
            && !message.contains("fixture-private-app-link-token")
            && !message.contains("last valid phase=READY"),
        "diagnostic fabricated an exit, disclosed HELLO, or advanced phase: {message}"
    );
    assert!(observed_status.is_none(), "fixture exited before cleanup");
    assert!(
        captures_retained,
        "live-child captures must remain unconsumed"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "terminal failure exceeded the existing bounded wait: {elapsed:?}"
    );
}

/// This is a real Windows kernel-handle negative control: the Host is exited
/// while its unrelated terminal-facing CLI helper is still alive. A diagnostic
/// that only watches the CLI will report the wrong owner and fail this test.
#[test]
fn leased_ready_eof_reports_the_actual_exited_host_and_drained_output() {
    let mut host = Command::new("cmd.exe")
        .args(["/d", "/c", "more"])
        .stdin(Stdio::piped())
        .spawn()
        .expect("test-owned Host stand-in");
    let host_pid = host.id();
    let host_handle = open_process_for_wait(host_pid, false);
    assert_eq!(wait_for_process_signal(&host_handle, 0), WAIT_TIMEOUT);
    drop(host.stdin.take());
    let host_exit = wait_child(&mut host, Instant::now() + PRODUCT_DEADLINE);
    let exit_code = host_exit.code().expect("Host stand-in exit code");
    assert_eq!(wait_for_process_signal(&host_handle, 0), WAIT_OBJECT_0);

    let mut cli = Command::new("cmd.exe")
        .args([
            "/d",
            "/c",
            "echo KELD_GH814_DRAIN_STDOUT & echo KELD-CORE-037: synthetic Host failure 1>&2 & set /p KELD814_INPUT=",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("live terminal-facing CLI stand-in");
    let stdout = read_pipe_on_thread(cli.stdout.take().expect("CLI stdout"));
    let stderr = read_pipe_on_thread(cli.stderr.take().expect("CLI stderr"));
    let published = Instant::now() + PRODUCT_DEADLINE;
    loop {
        if pipe_text_by(&stdout, Instant::now()).contains("KELD_GH814_DRAIN_STDOUT")
            && pipe_text_by(&stderr, Instant::now()).contains("KELD-CORE-037")
        {
            break;
        }
        assert!(
            Instant::now() < published,
            "stand-in did not publish diagnostics"
        );
        thread::yield_now();
    }

    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("lease control listener");
    let mut peer = TcpStream::connect(listener.local_addr().expect("control address"))
        .expect("lease control peer");
    peer.write_all(
        b"HELLO 31337 fixture-private-app-link-token\nDESCENDANT 0\nLEASE_HANDLE 1\nLINK_EOF\n",
    )
    .expect("terminal lease records");
    let witness = LeasedReadyHost {
        pid: host_pid,
        process: &host_handle,
        stdout: &stdout,
        stderr: &stderr,
        runtime: "synthetic-runtime",
    };
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        accept_ready_generation_with_lease(&listener, &mut cli, &witness)
    }));
    let helper_still_running = cli.try_wait().expect("observe actual CLI helper").is_none();
    if helper_still_running {
        cli.kill().expect("terminate only stand-in CLI");
        wait_child(&mut cli, Instant::now() + PRODUCT_DEADLINE);
    }
    let failure = outcome.expect_err("LINK_EOF must not be accepted as leased READY");
    let message = failure
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| failure.downcast_ref::<&str>().copied())
        .expect("panic detail");
    for required in [
        "control failed while awaiting READY",
        "last valid phase=LEASE_HANDLE",
        "LINK_EOF",
        "cli_state=running",
        "KELD_GH814_DRAIN_STDOUT",
        "KELD-CORE-037: synthetic Host failure",
        "webview2_runtime=synthetic-runtime",
    ] {
        assert!(message.contains(required), "missing {required}: {message}");
    }
    assert!(
        message.contains(&format!(
            "actual_host_pid={host_pid} actual_host_state=signaled exit_code={exit_code}"
        )),
        "the helper's liveness must not masquerade as the exited Host: {message}"
    );
    assert!(
        helper_still_running,
        "the CLI was not live for the negative control"
    );
    assert!(
        !message.contains("fixture-private-app-link-token"),
        "a diagnostic leaked the authenticated app link: {message}"
    );
}

/// Output written just before a protocol failure may not be copied yet by
/// the reader thread. The report must give the readers a bounded drain
/// instead of a zero-time snapshot.
#[test]
fn leased_ready_failure_drains_output_not_yet_copied() {
    let mut host = Command::new("cmd.exe")
        .args(["/d", "/c", "more"])
        .stdin(Stdio::piped())
        .spawn()
        .expect("live Host stand-in");
    let host_handle = open_process_for_wait(host.id(), false);
    let mut cli = Command::new("cmd.exe")
        .args(["/d", "/c", "more"])
        .stdin(Stdio::piped())
        .spawn()
        .expect("live CLI stand-in");
    // These bytes reach the captures only once the failure report drains
    // them, so a zero-time snapshot cannot see them on any schedule.
    let stdout = read_pipe_when_drained(&b"GH814_LATE_STDOUT\n"[..]);
    let stderr = read_pipe_when_drained(&b"KELD-CORE-037: late Host failure\n"[..]);
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("lease control listener");
    let mut peer = TcpStream::connect(listener.local_addr().expect("control address"))
        .expect("lease control peer");
    peer.write_all(
        b"HELLO 31337 fixture-private-app-link-token\nDESCENDANT 0\nLEASE_HANDLE 1\nLINK_EOF\n",
    )
    .expect("terminal lease records");
    let witness = LeasedReadyHost {
        pid: host.id(),
        process: &host_handle,
        stdout: &stdout,
        stderr: &stderr,
        runtime: "synthetic-runtime",
    };
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        accept_ready_generation_with_lease(&listener, &mut cli, &witness)
    }));
    let _ = cli.kill();
    let _ = cli.wait();
    let _ = host.kill();
    let _ = host.wait();
    let failure = outcome.expect_err("LINK_EOF must not be accepted as leased READY");
    let message = failure
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| failure.downcast_ref::<&str>().copied())
        .expect("panic detail");
    for required in ["GH814_LATE_STDOUT", "KELD-CORE-037: late Host failure"] {
        assert!(message.contains(required), "missing {required}: {message}");
    }
}

/// A complete lease generation retains the original positive protocol and
/// receives READY/ECHO records without depending on any diagnostic output.
#[test]
fn leased_ready_host_observer_does_not_change_a_valid_generation() {
    let mut host = Command::new("cmd.exe")
        .args(["/d", "/c", "more"])
        .stdin(Stdio::piped())
        .spawn()
        .expect("live Host stand-in");
    let host_handle = open_process_for_wait(host.id(), false);
    let mut cli = Command::new("cmd.exe")
        .args(["/d", "/c", "more"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("live CLI stand-in");
    let stdout = read_pipe_on_thread(cli.stdout.take().expect("CLI stdout"));
    let stderr = read_pipe_on_thread(cli.stderr.take().expect("CLI stderr"));
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("lease control listener");
    let mut peer = TcpStream::connect(listener.local_addr().expect("control address"))
        .expect("lease control peer");
    peer.write_all(
        b"HELLO 31337 fixture-private-app-link-token\nDESCENDANT 0\nLEASE_HANDLE 1\nREADY\nECHO1\nECHO2\n",
    )
    .expect("valid lease records");
    let witness = LeasedReadyHost {
        pid: host.id(),
        process: &host_handle,
        stdout: &stdout,
        stderr: &stderr,
        runtime: "synthetic-runtime",
    };
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        accept_ready_generation_with_lease(&listener, &mut cli, &witness)
    }));
    let host_live = wait_for_process_signal(&host_handle, 0) == WAIT_TIMEOUT;
    let _ = cli.kill();
    let _ = cli.wait();
    let _ = host.kill();
    let _ = host.wait();
    let (_, _, pid, link, lease) = outcome.expect("completed lease READY remains accepted");
    assert_eq!(
        (pid, link.as_str(), lease),
        (31337, "fixture-private-app-link-token", 1)
    );
    assert!(
        host_live,
        "the positive control's actual Host exited too early"
    );
}

#[test]
fn startup_ready_echo_sequence_preserves_generation_values() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("ready control listener");
    let mut peer = TcpStream::connect(listener.local_addr().expect("control address"))
        .expect("ready control peer");
    peer.write_all(
        b"HELLO 31337 fixture-private-app-link-token\nDESCENDANT 31338\nREADY\nECHO1\nECHO2\n",
    )
    .expect("complete startup records");
    let mut child = Command::new("cmd.exe")
        .args(["/d", "/c", "exit /b 0"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("positive-flow child");
    assert!(wait_child(&mut child, Instant::now() + PRODUCT_DEADLINE).success());
    let (_, _, pid, link, descendant_pid) =
        accept_ready_generation_with_descendant(&listener, &mut child);
    assert_eq!(pid, 31337);
    assert_eq!(link, "fixture-private-app-link-token");
    assert_eq!(descendant_pid, 31338);
    assert!(
        child.stdout.is_some() && child.stderr.is_some(),
        "successful startup must not consume diagnostic captures"
    );
}

/// A session's READY arrives only after the host's `WebView2` startup, whose own
/// bounded phases (keld-wv's `WEBVIEW2_STARTUP_BOUND`) sum past the per-step product
/// deadline. The harness must accept a READY that is late by per-step standards while
/// the host is still alive, and must not stop at that per-step deadline.
///
/// The handshake runs under injected kill switches: a 250 ms per-step `record`
/// switch stands in for the product deadline, so a READY delayed past it proves the
/// READY read uses the `ready` switch without waiting out 20 s. The product pairing of
/// the two switches is pinned separately below.
#[test]
fn startup_ready_after_the_product_deadline_is_accepted_within_the_startup_bound() {
    let product = HandshakeKillSwitches::product();
    assert_eq!(product.record, PRODUCT_DEADLINE);
    assert_eq!(product.ready, startup_kill_switch());
    assert!(
        product.ready > product.record,
        "a product READY must outlast the per-step deadline: {product:?}"
    );

    let injected = HandshakeKillSwitches {
        record: Duration::from_millis(250),
        ready: Duration::from_secs(30),
    };
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("slow-startup control listener");
    let mut peer = TcpStream::connect(listener.local_addr().expect("control address"))
        .expect("slow-startup control peer");
    peer.write_all(b"HELLO 31337 fixture-private-app-link-token\nDESCENDANT 31338\n")
        .expect("pre-startup records");
    // The live, stdin-blocked child stands in for a host that is still starting.
    let mut child = Command::new("cmd.exe")
        .args(["/d", "/c", "set /p KEL824_INPUT="])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("stdin-blocked slow-startup child");
    let late_by = injected.record * 4;
    let started = Instant::now();
    // Fault injection, not synchronization: this peer is a startup that outlasts the
    // per-step switch, which the ready switch admits.
    let slow_startup = thread::spawn(move || {
        #[allow(
            clippy::disallowed_methods,
            reason = "the fixture must answer late by this exact duration"
        )]
        thread::sleep(late_by);
        peer.write_all(b"READY\nECHO1\nECHO2\n")
            .expect("late startup records");
        peer
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        accept_ready_generation_with_descendant_within(&listener, &mut child, injected)
    }));
    let elapsed = started.elapsed();
    let _peer = slow_startup.join().expect("slow startup peer");
    child.kill().expect("clean up stdin-blocked child");
    wait_child(&mut child, Instant::now() + PRODUCT_DEADLINE);
    let (_, _, pid, link, descendant_pid) =
        outcome.expect("a live host's READY within the ready switch must be accepted");
    assert_eq!(pid, 31337);
    assert_eq!(link, "fixture-private-app-link-token");
    assert_eq!(descendant_pid, 31338);
    assert!(
        elapsed >= late_by,
        "READY was accepted before the injected startup delay: {elapsed:?}"
    );
}

/// A `keld dev` parent that exits before delegating its host or cleanup sentinel
/// can never delegate it. Both waits fail at once with the parent's status and
/// captured output, rather than waiting out their deadline and reporting only
/// `parent_alive=false` (the unexplained GH-1182 host-death failure under load).
#[test]
fn delegation_waits_report_an_exited_parent_with_its_output() {
    type DelegationWait = fn(&mut std::process::Child, Instant) -> u32;
    let host: DelegationWait =
        |parent, deadline| wait_for_child_process(parent, "keld-host.exe", deadline);
    let sentinel: DelegationWait = wait_for_cleanup_sentinel;
    for (wait, delegate) in [(host, "keld-host.exe"), (sentinel, "cleanup sentinel")] {
        let mut parent = Command::new("cmd.exe")
            .args([
                "/d",
                "/c",
                "echo GH1182_PARENT_STDOUT & echo GH1182_PARENT_STDERR 1>&2 & exit /b 29",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("exiting delegation parent");
        let parent_pid = parent.id();
        let started = Instant::now();
        let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            wait(&mut parent, Instant::now() + PRODUCT_DEADLINE)
        }))
        .expect_err("an exited parent cannot delegate");
        let message = failure
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| failure.downcast_ref::<&str>().copied())
            .expect("panic message");
        for expected in [
            format!("parent {parent_pid} exited before `{delegate}` was observed under it"),
            "exit code: 29".to_owned(),
            "stdout:\nGH1182_PARENT_STDOUT".to_owned(),
            "stderr:\nGH1182_PARENT_STDERR".to_owned(),
        ] {
            assert!(message.contains(&expected), "missing {expected}: {message}");
        }
        assert!(
            started.elapsed() < PRODUCT_DEADLINE,
            "the wait ran out its deadline instead of failing on the parent's exit"
        );
    }
}

/// A caller that drains the parent's pipes from spawn (the leased shipping
/// test) no longer has them on the `Child`. An early parent exit must still
/// report the drained output instead of failing on the missing pipe.
#[test]
fn delegation_waits_report_an_exited_parent_from_drained_pipes() {
    type DelegationWait = fn(&mut std::process::Child, (&PipeText, &PipeText), Instant) -> u32;
    let host: DelegationWait = |parent, captured, deadline| {
        wait_for_child_process_reporting(parent, Some(captured), "keld-host.exe", deadline)
    };
    let sentinel: DelegationWait = |parent, captured, deadline| {
        wait_for_cleanup_sentinel_reporting(parent, Some(captured), deadline)
    };
    for (wait, delegate) in [(host, "keld-host.exe"), (sentinel, "cleanup sentinel")] {
        let mut parent = Command::new("cmd.exe")
            .args([
                "/d",
                "/c",
                "echo GH814_DRAINED_STDOUT & echo GH814_DRAINED_STDERR 1>&2 & exit /b 27",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("exiting delegation parent");
        let stdout = read_pipe_on_thread(parent.stdout.take().expect("parent stdout"));
        let stderr = read_pipe_on_thread(parent.stderr.take().expect("parent stderr"));
        let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            wait(
                &mut parent,
                (&stdout, &stderr),
                Instant::now() + PRODUCT_DEADLINE,
            )
        }))
        .expect_err("an exited parent cannot delegate");
        let message = failure
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| failure.downcast_ref::<&str>().copied())
            .expect("panic message");
        for expected in [
            format!("exited before `{delegate}` was observed under it"),
            "exit code: 27".to_owned(),
            "stdout:\nGH814_DRAINED_STDOUT".to_owned(),
            "stderr:\nGH814_DRAINED_STDERR".to_owned(),
        ] {
            assert!(message.contains(&expected), "missing {expected}: {message}");
        }
    }
}

/// Own a descendant's lifetime through a dedicated loopback connection. The
/// descendant holds the parent's inherited pipes until this connection closes.
/// Unlike process-name/command-line cleanup, this cannot stop a sibling fixture.
fn spawn_held_pipe_parent() -> (Child, TcpStream) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind pipe-holder control");
    let port = listener.local_addr().expect("pipe-holder address").port();
    // Raw because cmd.exe does not read the backslash-escaped quotes args
    // emits. start /b leaves the descendant holding the inherited stdio while
    // exit /b ends the parent. The read timeout is a last-resort lifetime bound.
    let parent = Command::new("cmd.exe")
        .raw_arg(format!(
            r#"/d /c start "" /b powershell.exe -NoProfile -NonInteractive -Command "$client = [System.Net.Sockets.TcpClient]::new('127.0.0.1', {port}); try {{ $client.ReceiveTimeout = 60000; $null = $client.GetStream().ReadByte() }} finally {{ $client.Dispose() }}" & echo GH1182_HELD_STDOUT & echo GH1182_HELD_STDERR 1>&2 & exit /b 31"#
        ))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("exiting parent with a pipe-holding descendant");
    // Parent exit is intentional; do not pass it to the control accept helper.
    let holder = accept_control_until(&listener, None, Instant::now() + PRODUCT_DEADLINE);
    (parent, holder)
}

/// A dev CLI's host inherits its stdio, so the CLI can exit while a descendant
/// still holds its pipes. The exited-parent report must still return, within
/// `PIPE_DRAIN_KILL_SWITCH`, with what the parent wrote before exiting and a
/// marker for the held pipe, instead of blocking on it.
#[test]
fn delegation_wait_report_does_not_block_on_a_pipe_a_descendant_holds() {
    let (mut parent, holder) = spawn_held_pipe_parent();
    let (mut sibling, sibling_holder) = spawn_held_pipe_parent();
    // Releasing the sibling must drain only its own inherited pipes. The primary
    // holder remains connected and must still exercise the held-pipe oracle below.
    drop(sibling_holder);
    assert_eq!(
        wait_child(&mut sibling, Instant::now() + PRODUCT_DEADLINE).code(),
        Some(31)
    );
    let sibling_output = exited_child_output(&mut sibling);
    assert!(
        sibling_output.contains("GH1182_HELD_STDOUT"),
        "{sibling_output}"
    );
    assert!(
        sibling_output.contains("GH1182_HELD_STDERR"),
        "{sibling_output}"
    );
    assert!(
        !sibling_output.contains("<pipe still open at its kill switch>"),
        "{sibling_output}"
    );
    let started = Instant::now();
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wait_for_child_process(
            &mut parent,
            "keld-host.exe",
            Instant::now() + PRODUCT_DEADLINE,
        )
    }))
    .expect_err("an exited parent cannot delegate");
    let elapsed = started.elapsed();
    drop(holder);
    let message = failure
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| failure.downcast_ref::<&str>().copied())
        .expect("panic message");
    // What the parent wrote before exiting survives the descendant's open pipe.
    for expected in [
        "exit code: 31",
        "stdout:\nGH1182_HELD_STDOUT",
        "stderr:\nGH1182_HELD_STDERR",
        "<pipe still open at its kill switch>",
    ] {
        assert!(message.contains(expected), "missing {expected}: {message}");
    }
    assert!(
        elapsed < PIPE_DRAIN_KILL_SWITCH + PRODUCT_DEADLINE,
        "the report blocked on the held pipe for {elapsed:?}"
    );
}
