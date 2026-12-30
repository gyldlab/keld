//! Window message-pump behavior under browser exit and launch deadlines.
//! Tests exercise actual Windows message queue and thread CPU accounting.

use super::super::{LaunchCallback, WebView2LaunchPhase, wait_for_launch_callback_until};
use super::{
    ProfileReleaseWait, ReleaseSite, alive_process_handle, exited_process_handle, normal_receipt,
    release_channel, test_binding, wait_for_browser_exit,
};

/// The probe's pump driver wakes on the process handle: a signaled handle
/// with an empty receiver and a zero grace fails at once, attributed to
/// the probe site, instead of spinning or waiting for a message.
#[test]
fn exit_wait_pump_fails_promptly_for_a_signaled_process_without_an_event() {
    let (_sender, receiver) = release_channel();
    let release = ProfileReleaseWait::with_bounds(
        Some(receiver),
        test_binding(),
        Some(exited_process_handle()),
        ReleaseSite::Probe,
        std::time::Duration::ZERO,
        std::time::Duration::ZERO,
    );
    let error = wait_for_browser_exit(&release)
        .expect_err("a gone probe browser without its event must fail");
    assert!(
        error
            .to_string()
            .contains("the exclusive-UDF probe browser process exited without raising"),
        "{error}"
    );
}

/// This thread's kernel plus user CPU time from the scheduler's own
/// accounting, so the oracle is independent of how the pump is written.
fn thread_cpu_time() -> std::time::Duration {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};

    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: `GetCurrentThread` returns the caller's non-owning pseudo
    // handle; all four FILETIME outputs live for the synchronous query.
    // Contract:
    // https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-getthreadtimes
    unsafe {
        GetThreadTimes(
            GetCurrentThread(),
            &raw mut creation,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
    }
    .expect("query this thread's times");
    let ticks =
        |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    std::time::Duration::from_nanos((ticks(kernel) + ticks(user)) * 100)
}

/// Once the grace is armed on an exited process, the pump must block on
/// messages or the remaining grace alone. A signaled handle in the wait
/// set returns at once, which spun one core for the whole grace (KEL-135
/// review). Oracle: the scheduler's CPU accounting for this thread
/// against the wall time the wait took.
#[test]
fn exit_wait_pump_idles_through_the_grace_after_the_process_exited() {
    let grace = std::time::Duration::from_millis(400);
    let (_sender, receiver) = release_channel();
    // A zero hang guard: the exited handle must be judged by the grace
    // alone, so the fault below must be the grace, never the guard.
    let release = ProfileReleaseWait::with_bounds(
        Some(receiver),
        test_binding(),
        Some(exited_process_handle()),
        ReleaseSite::Host,
        grace,
        std::time::Duration::ZERO,
    );
    let cpu_before = thread_cpu_time();
    let started = std::time::Instant::now();
    let error = wait_for_browser_exit(&release)
        .expect_err("a gone browser without its event fails after the grace");
    let wall = started.elapsed();
    let cpu = thread_cpu_time().saturating_sub(cpu_before);
    println!(
        "KELD_WV_GRACE_WAIT cpu_ms={} wall_ms={}",
        cpu.as_millis(),
        wall.as_millis()
    );
    assert!(
        error
            .to_string()
            .contains("the host browser process exited without raising"),
        "{error}"
    );
    assert!(
        wall >= grace,
        "the grace must elapse before the fault: wall={wall:?}"
    );
    assert!(
        cpu * 4 < wall,
        "the grace wait must idle, not spin: cpu={cpu:?} wall={wall:?}"
    );
}

/// With a live process the pump has no timer: it keeps pumping unrelated
/// messages until the event arrives from another thread with a wake.
#[test]
fn exit_wait_pump_keeps_pumping_while_the_process_is_alive_until_the_event() {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP, WM_NULL,
    };

    let mut message = MSG::default();
    // SAFETY: the no-remove query creates this test thread's message queue;
    // the output is live. Contract:
    // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-peekmessagew
    let _ = unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_NOREMOVE) };
    // SAFETY: a current-thread id query has no preconditions.
    let thread_id = unsafe { GetCurrentThreadId() };
    let (sender, receiver) = release_channel();
    let release = ProfileReleaseWait::with_bounds(
        Some(receiver),
        test_binding(),
        Some(alive_process_handle()),
        ReleaseSite::Host,
        std::time::Duration::ZERO,
        std::time::Duration::from_hours(1),
    );
    let worker = std::thread::spawn(move || {
        // SAFETY: both posts target this test's own live queue with
        // pointer-free messages; the first is unrelated input the pump
        // must survive, the second is the wake that follows the event.
        // Contract: https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-postthreadmessagew
        unsafe { PostThreadMessageW(thread_id, WM_APP, WPARAM(0), LPARAM(0)) }
            .expect("queue unrelated message");
        sender
            .send(normal_receipt())
            .expect("deliver the release event");
        // SAFETY: as above.
        unsafe { PostThreadMessageW(thread_id, WM_NULL, WPARAM(0), LPARAM(0)) }
            .expect("queue the wake");
    });
    wait_for_browser_exit(&release).expect("a live browser's event must be observed");
    worker.join().expect("worker thread");
    assert!(release.observed.get());
    assert_eq!(
        release.post_exit_deadline.get(),
        None,
        "the live process never armed a grace"
    );
}

/// The launch pump keeps the absolute bound: a ready result arriving at
/// or after the launch deadline loses to it. This bounds launches only;
/// browser shutdown never uses this pump.
#[test]
fn expired_launch_pump_rejects_ready_result_before_queued_messages() {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        MSG, PM_NOREMOVE, PM_REMOVE, PeekMessageW, PostThreadMessageW, WM_NULL,
    };

    let mut message = MSG::default();
    // SAFETY: the no-remove query creates this test thread's message queue;
    // the output is live. Contract:
    // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-peekmessagew
    let _ = unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_NOREMOVE) };
    // SAFETY: posts inert WM_NULL to the current test thread's live queue.
    // Contract: https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-postthreadmessagew
    unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_NULL, WPARAM(0), LPARAM(0)) }
        .expect("queue inert message");
    let (sender, receiver) = std::sync::mpsc::channel();
    sender
        .send(LaunchCallback::captured(7_u8))
        .expect("queue ready result");
    let started = std::time::Instant::now();
    let error = wait_for_launch_callback_until(
        &receiver,
        started,
        WebView2LaunchPhase::Controller,
        started,
        started,
        None,
    )
    .expect_err("expired launch work must lose to the absolute deadline");
    assert!(
        error.to_string().contains("launch deadline expired"),
        "{error}"
    );
    // SAFETY: removes only this test's inert WM_NULL records without
    // dispatch. Contract: PeekMessageW above.
    while unsafe { PeekMessageW(&raw mut message, None, WM_NULL, WM_NULL, PM_REMOVE) }.as_bool() {}
}

/// Failure-first GH-814 observation: an expired launch still fails WV-009,
/// but the real emitted diagnostic must identify whether the callback channel
/// had an entry at the time the deadline was observed. This catches a lost
/// source-level observation even when the typed refusal remains correct.
#[test]
fn expired_launch_reports_callback_channel_without_changing_refusal() {
    let output = std::process::Command::new(
        std::env::current_exe().expect("current keld-wv test executable"),
    )
    .args([
        "--exact",
        "webview2::tests::gh814_launch_timeout_log_child",
        "--nocapture",
    ])
    .env("KELD_GH814_LAUNCH_LOG_PHASE", "controller")
    .output()
    .expect("run real expired-launch diagnostic in a subprocess");
    assert!(
        output.status.success(),
        "original WV-009 must survive: {output:?}"
    );
    let stderr = String::from_utf8(output.stderr).expect("bounded ASCII diagnostic");
    let emitted = stderr
        .lines()
        .find(|line| line.contains("KELD_GH814_WEBVIEW2_LAUNCH_TIMEOUT"))
        .expect("actual failure-side diagnostic");
    assert!(
        emitted.contains("callback_channel_state=not_observed"),
        "missing callback-channel state must be explicit: {emitted}"
    );
    assert!(
        emitted.contains("pump_observed_ms="),
        "the deadline observation must use its phase monotonic clock: {emitted}"
    );
}

/// The timeout line is best effort: a stderr whose reader has gone must not
/// panic (an abort in release) before the typed WV-009 returns.
#[test]
fn expired_launch_returns_refusal_when_stderr_is_broken() {
    // Close the only read end before the child exists, so every child write
    // to stderr fails whatever the scheduling order.
    let (reader, writer) = std::io::pipe().expect("anonymous stderr pipe");
    drop(reader);
    let mut child = std::process::Command::new(
        std::env::current_exe().expect("current keld-wv test executable"),
    )
    .args([
        "--exact",
        "webview2::tests::gh814_launch_timeout_log_child",
        "--nocapture",
    ])
    .env("KELD_GH814_LAUNCH_LOG_PHASE", "controller")
    .stdout(std::process::Stdio::null())
    .stderr(writer)
    .spawn()
    .expect("spawn expired-launch child");
    let status = child.wait().expect("wait for expired-launch child");
    assert!(
        status.success(),
        "a failed diagnostic write must not replace WV-009: {status}"
    );
}

/// Fault injection proves that an already-expired `WebView2` launch does not
/// call the synchronous Evergreen version API as a prerequisite for WV-009.
/// In this dedicated child a late call traps immediately instead of allowing
/// an unbounded loader query to mask the original failure.
#[test]
fn expired_launch_preserves_refusal_when_runtime_probe_is_unavailable() {
    let output = std::process::Command::new(
        std::env::current_exe().expect("current keld-wv test executable"),
    )
    .args([
        "--exact",
        "webview2::tests::gh814_launch_timeout_log_child",
        "--nocapture",
    ])
    .env("KELD_GH814_LAUNCH_LOG_PHASE", "controller")
    .env("KELD_GH814_FORBID_LATE_RUNTIME_PROBE", "1")
    .output()
    .expect("launch synthetic expired-WV child with an unusable loader query");
    assert!(
        output.status.success(),
        "an expired WV-009 refusal must survive a blocked diagnostic version probe: {output:?}"
    );
    let stderr = String::from_utf8(output.stderr).expect("bounded diagnostic stderr");
    let emitted = stderr
        .lines()
        .find(|line| line.contains("KELD_GH814_WEBVIEW2_LAUNCH_TIMEOUT"))
        .expect("typed timeout must be emitted independently of the loader query");
    assert!(
        emitted.contains("phase=controller")
            && emitted.contains("callback_channel_state=not_observed")
            && emitted.contains("loader_runtime_version=unavailable"),
        "failure-only observables must stay bounded and fail closed: {emitted}"
    );
}

/// One Windows process represents two consecutive engine preflights with
/// different observed Evergreen versions. The failure-only log for the second
/// launch must use the second version, not the first-ever process value.
/// Removing version propagation must fail this native emitted-line oracle.
#[test]
fn expired_launch_uses_current_generation_version_after_warm_preflight() {
    let output = std::process::Command::new(
        std::env::current_exe().expect("current keld-wv test executable"),
    )
    .args([
        "--exact",
        "webview2::tests::gh814_launch_timeout_log_child",
        "--nocapture",
    ])
    .env("KELD_GH814_LAUNCH_LOG_PHASE", "controller")
    .env("KELD_GH814_GENERATION_ORACLE", "two")
    .env("KELD_GH814_FORBID_LATE_RUNTIME_PROBE", "1")
    .output()
    .expect("run both preflight generations in one real Windows subprocess");
    assert!(
        output.status.success(),
        "each generation must retain the original WV-009 even without a late loader call: {output:?}"
    );
    let stderr = String::from_utf8(output.stderr).expect("bounded ASCII timeout evidence");
    let lines: Vec<_> = stderr
        .lines()
        .filter(|line| line.contains("KELD_GH814_WEBVIEW2_LAUNCH_TIMEOUT"))
        .collect();
    assert_eq!(
        lines.len(),
        2,
        "both generations must emit independent real timeout diagnostics: {stderr}"
    );
    for (line, expected) in lines.iter().zip(["111.1.1.1", "222.2.2.2"]) {
        assert!(
            line.contains(&format!("loader_runtime_version={expected}"))
                && line.contains("phase=controller")
                && line.contains("callback_channel_state=not_observed"),
            "the version for this generation must not be absent or stale: {line}"
        );
    }
    assert!(
        !stderr.contains("ThreadId(") && !stderr.contains("profile="),
        "timeout diagnostics must stay redacted: {stderr}"
    );
}

/// Native positive control: the same production preflight helper used by a
/// real engine must pass the actual installed Evergreen version into this
/// subprocess's failure-only deadline receipt. If preflight propagation is
/// accidentally deleted, an `unavailable` receipt fails this test. The child
/// reports its own preflight, so an Evergreen update between a parent query
/// and the child's query cannot fail a correct diagnostic.
#[test]
fn expired_launch_records_actual_windows_preflight_version() {
    let output = std::process::Command::new(
        std::env::current_exe().expect("current keld-wv test executable"),
    )
    .args([
        "--exact",
        "webview2::tests::gh814_launch_timeout_log_child",
        "--nocapture",
    ])
    .env("KELD_GH814_LAUNCH_LOG_PHASE", "controller")
    .env("KELD_GH814_GENERATION_ORACLE", "real")
    .output()
    .expect("native preflight and deadline in the same Windows test child");
    assert!(
        output.status.success(),
        "preflight's real runtime query must precede WV-009 without masking it: {output:?}"
    );
    let stderr = String::from_utf8(output.stderr).expect("bounded ASCII diagnostic");
    let emitted = stderr
        .lines()
        .find(|line| line.contains("KELD_GH814_WEBVIEW2_LAUNCH_TIMEOUT"))
        .expect("preflight must produce failure-only runtime evidence");
    let expected = stderr
        .lines()
        .find_map(|line| line.strip_prefix("KELD_GH814_CHILD_PREFLIGHT version="))
        .expect("child must report the preflight it selected");
    assert_ne!(
        expected, "unavailable",
        "the real Windows preflight must yield a bounded version"
    );
    assert!(
        emitted.contains(&format!("loader_runtime_version={expected}"))
            && emitted.contains("phase=controller")
            && emitted.contains("callback_channel_state=not_observed"),
        "actual preflight was lost or replaced by a stale value: {emitted}"
    );
}

/// Synthetic monotonic enqueue timestamps independently falsify attribution:
/// an already queued pre-deadline completion must be distinguished from one
/// whose callback only ran after the deadline. Both MUST still refuse WV-009.
/// These synthetic timestamps do not assert when `WebView2` posted an OS event.
#[test]
fn expired_launch_distinguishes_callback_enqueue_order_without_accepting_late_ready() {
    for (case, expected_state, expected_thread) in [
        ("before", "captured_before_deadline", "matches_pump"),
        ("after", "captured_at_or_after_deadline", "matches_pump"),
        (
            "foreign_before",
            "captured_before_deadline",
            "different_thread",
        ),
        ("disconnected", "sender_disconnected", "not_observed"),
    ] {
        let output = std::process::Command::new(
            std::env::current_exe().expect("current keld-wv test executable"),
        )
        .args([
            "--exact",
            "webview2::tests::gh814_launch_timeout_log_child",
            "--nocapture",
        ])
        .env("KELD_GH814_LAUNCH_LOG_PHASE", "controller")
        .env("KELD_GH814_CALLBACK_QUEUE_CASE", case)
        .output()
        .expect("run exact expired-launch callback case in its own process");
        assert!(
            output.status.success(),
            "late callback must not turn WV-009 into success: {case} {output:?}"
        );
        let stderr = String::from_utf8(output.stderr).expect("bounded ASCII diagnostic");
        let emitted = stderr
            .lines()
            .find(|line| line.contains("KELD_GH814_WEBVIEW2_LAUNCH_TIMEOUT"))
            .expect("callback deadline evidence must be emitted");
        assert!(
            emitted.contains(&format!("callback_channel_state={expected_state}")),
            "{case}: {emitted}"
        );
        assert!(
            emitted.contains(&format!("callback_thread_relation={expected_thread}")),
            "{case}: callback thread must be compared with the actual pump thread: {emitted}"
        );
        assert!(
            emitted.contains("callback_captured_ms=") && emitted.contains("pump_observed_ms="),
            "{case}: missing monotonic phase-only timestamps: {emitted}"
        );
        assert!(
            !emitted.contains("http")
                && !emitted.contains("profile=")
                && !emitted.contains("pid=")
                && !emitted.contains("ThreadId("),
            "diagnostics may not disclose URLs, profiles, PIDs or raw thread ids: {emitted}"
        );
    }
}

/// The post-exit deadline belongs to the one release owner, not to each observer.
#[test]
fn release_witness_preserves_the_existing_post_exit_deadline() {
    let (_sender, receiver) = release_channel();
    let release = ProfileReleaseWait::with_bounds(
        Some(receiver),
        test_binding(),
        None,
        ReleaseSite::Host,
        std::time::Duration::from_secs(10),
        std::time::Duration::from_secs(30),
    );
    let now = std::time::Instant::now();
    release.armed_at.set(Some(now));
    release.normal_exit_observed_at.set(Some(now));
    let existing = now + std::time::Duration::from_secs(1);
    release.post_exit_deadline.set(Some(existing));
    assert_eq!(
        release.release_witness_deadline().expect("remaining grace"),
        existing
    );
    assert_eq!(release.post_exit_deadline.get(), Some(existing));
}

#[test]
fn release_witness_does_not_renew_an_expired_post_exit_budget() {
    let (_sender, receiver) = release_channel();
    let release = ProfileReleaseWait::with_bounds(
        Some(receiver),
        test_binding(),
        None,
        ReleaseSite::Host,
        std::time::Duration::from_secs(10),
        std::time::Duration::from_secs(30),
    );
    let now = std::time::Instant::now();
    release.armed_at.set(Some(now));
    release.normal_exit_observed_at.set(Some(now));
    release.post_exit_deadline.set(Some(now));
    let error = release
        .release_witness_deadline()
        .expect_err("expired original budget");
    assert!(
        error
            .to_string()
            .contains("existing post-exit grace expired"),
        "{error}"
    );
    assert_eq!(release.post_exit_deadline.get(), Some(now));
}

#[test]
fn release_witness_starts_at_the_later_of_terminal_and_normal_receipt() {
    for receipt_after_terminal in [false, true] {
        let (_sender, receiver) = release_channel();
        let grace = std::time::Duration::from_secs(10);
        let release = ProfileReleaseWait::with_bounds(
            Some(receiver),
            test_binding(),
            None,
            ReleaseSite::Host,
            grace,
            std::time::Duration::from_secs(30),
        );
        let now = std::time::Instant::now();
        let old = now
            .checked_sub(std::time::Duration::from_secs(1))
            .expect("test clock has a preceding instant");
        release
            .armed_at
            .set(Some(if receipt_after_terminal { old } else { now }));
        release
            .normal_exit_observed_at
            .set(Some(if receipt_after_terminal { now } else { old }));
        assert_eq!(
            release
                .release_witness_deadline()
                .expect("one anchored grace"),
            now + grace
        );
    }
}

/// Both a fast-returning COM launch and one that consumed the whole deadline
/// must remain WV-009 on expiry. A fixed emitted number or wrong boundary
/// comparison must fail this independently timed test-owned control.
#[test]
fn expired_launch_distinguishes_synchronous_call_time_from_callback_delay() {
    for (case, returned_ms, deadline_state) in [
        ("before", "100", "returned_before_deadline"),
        ("at", "500", "returned_at_or_after_deadline"),
        ("after", "600", "returned_at_or_after_deadline"),
    ] {
        let output = std::process::Command::new(
            std::env::current_exe().expect("current keld-wv test executable"),
        )
        .args([
            "--exact",
            "webview2::tests::gh814_launch_timeout_log_child",
            "--nocapture",
        ])
        .env("KELD_GH814_LAUNCH_LOG_PHASE", "controller")
        .env("KELD_GH814_CALLBACK_QUEUE_CASE", "before")
        .env("KELD_GH814_LAUNCH_CALL_CASE", case)
        .output()
        .expect("run exact synchronous-call diagnostic child");
        assert!(
            output.status.success(),
            "WV-009 refusal must survive: {output:?}"
        );
        let stderr = String::from_utf8(output.stderr).expect("bounded ASCII diagnostic");
        let emitted = stderr
            .lines()
            .find(|line| line.contains("KELD_GH814_WEBVIEW2_LAUNCH_TIMEOUT"))
            .expect("real launch timeout diagnostic");
        assert!(
            emitted.contains(&format!("launch_call_returned_ms={returned_ms}"))
                && emitted.contains(&format!("launch_call_deadline_state={deadline_state}")),
            "{case}: synchronous return must be distinguished from callback capture: {emitted}"
        );
        assert!(
            emitted.contains("callback_channel_state=captured_before_deadline")
                && emitted.contains("callback_captured_ms=250")
                && emitted.contains("callback_thread_relation=matches_pump"),
            "{case}: independent callback evidence must survive: {emitted}"
        );
        assert!(
            !emitted.contains("ThreadId(")
                && !emitted.contains("profile=")
                && !emitted.contains("pid="),
            "GH814 diagnostics must remain redacted: {emitted}"
        );
    }
}

#[test]
fn release_witness_refuses_a_session_that_was_never_armed() {
    let (_sender, receiver) = release_channel();
    let release = ProfileReleaseWait::with_bounds(
        Some(receiver),
        test_binding(),
        None,
        ReleaseSite::Host,
        std::time::Duration::from_secs(10),
        std::time::Duration::from_secs(30),
    );
    assert!(release.release_witness_deadline().is_err());
}
