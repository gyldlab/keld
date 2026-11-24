//! GH-528 T1 harness: the Bun role's link against the real host writer.
//!
//! Spec: `docs/specs/gh527-worker-owned-blocking-call-transport.md` §3, §7. This
//! test is the host half. It mints a real `KELD_APP_LINK` with
//! [`BootstrapListener`], spawns `packages/@keld/kipc/test/worker-link-role.ts`
//! under Bun as the role, authenticates it, and drives the link with the real
//! [`keld_ipc::link::write_frame`] writer and its `APP_LINK_IO_DEADLINE` send
//! timeout. The role prints `KELD_WL key=value` observations; both halves are
//! asserted here.
//!
//! The role imports `packages/@keld/api/src/mirror.ts` for GH-531/GH-1142's
//! internal decode/apply/dispatch primitive. The `mirror_*` scenarios below
//! assert that actual helper's identity, order, retention and failure behavior
//! through this same BootstrapListener/host-writer harness.
//! Its narrow cold heap-edge observer is `packages/@keld/kipc/test/mirror-retention.ts`.
//!
//! Anti-flake (spec §7): the only sleep is the arm-B 100 EVENT/s pacing, which is
//! load generation. Every wait is on an observable (a frame, a role line, a
//! process exit) with a kill-switch bound, and no assertion is a duration.
//!
//! Every OS with an app link (spec §6 T5): macOS, Linux and Windows run the
//! same cases against the platform's `BootstrapStream` (a Unix socket, or the
//! KEL-101 named pipe on Windows). The host closes a link the way the
//! production router does, with `AppLinkDeadlines::shutdown_app_link`. A real
//! platform difference is an explicit per-OS expectation that cites its OS
//! fact, never a skip.
#![cfg(any(unix, windows))]
#![allow(clippy::expect_used, clippy::panic)] // extra test crate: expect/panic are the assertion oracles

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use keld_ipc::frame::FLAG_RAW;
use keld_ipc::link::{read_frame, write_frame};
use keld_ipc::{
    APP_LINK_IO_DEADLINE, AppLinkDeadlines, BootstrapAdmission, BootstrapListener,
    BootstrapRejection, BootstrapRejectionObserver, BootstrapStream, CallError, ChannelId,
    CorrelationId, ECHO_CHANNEL, FrameHeader, FrameKind, IpcError, LIFECYCLE_CHANNEL,
    write_call_error,
};

/// #418 arm-B load: a 10,000-EVENT burst, then 1,000 EVENTs at 100 per second.
const ARM_B_BURST: u32 = 10_000;
const ARM_B_PACED: u32 = 1_000;
const ARM_B_PACE: Duration = Duration::from_millis(10);
/// Each arm-B EVENT is one 64-byte frame: a 16-byte header and 48 payload bytes.
const ARM_B_PAYLOAD_LEN: usize = 48;
/// Kill switch for one role process; never a synchronization point.
const ROLE_KILL_SWITCH: Duration = Duration::from_secs(90);

struct IgnoreRejections;

impl BootstrapRejectionObserver for IgnoreRejections {
    fn rejected(&self, _rejection: BootstrapRejection) {}
}

fn role_script() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/@keld/kipc/test/worker-link-role.ts")
}

/// One spawned Bun role process and its line-oriented stdout.
struct Role {
    child: Option<Child>,
    lines: mpsc::Receiver<String>,
    seen: Vec<String>,
    stdout: Option<thread::JoinHandle<()>>,
    stderr: Option<thread::JoinHandle<String>>,
}

struct RoleOutput {
    status: ExitStatus,
    lines: Vec<String>,
    stderr: String,
}

impl RoleOutput {
    fn report(&self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for line in &self.lines {
            if let Some(rest) = line.strip_prefix("KELD_WL ")
                && let Some((key, value)) = rest.split_once('=')
            {
                out.insert(key.to_owned(), value.to_owned());
            }
        }
        out
    }

    fn diagnostics(&self) -> String {
        format!(
            "status={:?}\nstdout:\n{}\nstderr:\n{}",
            self.status.code(),
            self.lines.join("\n"),
            self.stderr
        )
    }
}

impl Role {
    fn spawn(scenario: &str, app_link: &str) -> Self {
        let mut child = Command::new("bun")
            .arg(if scenario.starts_with("source-") {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../packages/@keld/api/src/window-source-link.test-role.ts")
            } else {
                role_script()
            })
            .arg(scenario)
            .env("KELD_APP_LINK", app_link)
            .env("KELD_KIPC_TEST_HOOKS", "1")
            .env(
                "KELD_NATIVE_WINDOW_FACADE",
                if scenario.starts_with("source-") {
                    "1"
                } else {
                    "0"
                },
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("bun must be on PATH (same contract as keld-cli bun_echo)");
        let stdout = child.stdout.take().expect("piped role stdout");
        let mut stderr = child.stderr.take().expect("piped role stderr");
        let (tx, lines) = mpsc::channel();
        let stdout = thread::spawn(move || {
            let mut text = String::new();
            let mut stdout = stdout;
            let mut buf = [0_u8; 4096];
            loop {
                match stdout.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        text.push_str(&String::from_utf8_lossy(&buf[..n]));
                        while let Some(end) = text.find('\n') {
                            let line: String = text.drain(..=end).collect();
                            if tx.send(line.trim_end().to_owned()).is_err() {
                                return;
                            }
                        }
                    }
                }
            }
            if !text.is_empty() {
                let _ = tx.send(text);
            }
        });
        let stderr = thread::spawn(move || {
            let mut text = String::new();
            let _ = stderr.read_to_string(&mut text);
            text
        });
        Self {
            child: Some(child),
            lines,
            seen: Vec::new(),
            stdout: Some(stdout),
            stderr: Some(stderr),
        }
    }

    /// Waits for the role to exit by itself (kill switch: `ROLE_KILL_SWITCH`).
    fn finish(mut self) -> RoleOutput {
        let mut child = self.child.take().expect("role child present");
        let started = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().expect("poll role exit") {
                break status;
            }
            if started.elapsed() > ROLE_KILL_SWITCH {
                let _ = child.kill();
                let status = child.wait().expect("reap role after kill switch");
                let output = self.collect(status);
                panic!("role exceeded the kill switch; {}", output.diagnostics());
            }
            thread::park_timeout(Duration::from_millis(10));
        };
        self.collect(status)
    }

    /// Writes one line to the role's stdin: the host's observable "go" for a
    /// role that must outlive a host-side observation.
    fn release(&mut self) {
        let child = self.child.as_mut().expect("role child present");
        let stdin = child.stdin.as_mut().expect("piped role stdin");
        stdin.write_all(b"go\n").expect("release the role");
        stdin.flush().expect("flush role stdin");
    }

    /// Kills the role and returns what it printed. Used once the host has
    /// already observed the outcome under test.
    fn kill(mut self) -> RoleOutput {
        let mut child = self.child.take().expect("role child present");
        let _ = child.kill();
        let status = child.wait().expect("reap killed role");
        self.collect(status)
    }

    fn collect(&mut self, status: ExitStatus) -> RoleOutput {
        if let Some(stdout) = self.stdout.take() {
            stdout.join().expect("join role stdout reader");
        }
        while let Ok(line) = self.lines.try_recv() {
            self.seen.push(line);
        }
        let stderr = self
            .stderr
            .take()
            .map(|handle| handle.join().expect("join role stderr reader"))
            .unwrap_or_default();
        RoleOutput {
            status,
            lines: std::mem::take(&mut self.seen),
            stderr,
        }
    }
}

impl Drop for Role {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Binds a fresh bootstrap listener, spawns the role, and authenticates it.
fn start(scenario: &str) -> (BootstrapStream, Role) {
    let (stream, role, _link) = start_with_link(scenario);
    (stream, role)
}

/// [`start`], also returning the role's `KELD_APP_LINK`.
fn start_with_link(scenario: &str) -> (BootstrapStream, Role, String) {
    let listener = BootstrapListener::bind().expect("bind bootstrap listener");
    let link = listener.app_link();
    let role = Role::spawn(scenario, &link);
    let deadline = Instant::now() + Duration::from_secs(20);
    let stream = match listener
        .accept_authenticated_until(deadline, &IgnoreRejections)
        .expect("accept role")
    {
        BootstrapAdmission::Authenticated(stream) => stream,
        BootstrapAdmission::Cancelled | BootstrapAdmission::DeadlineElapsed => {
            let output = role.kill();
            panic!("role did not authenticate: {}", output.diagnostics());
        }
    };
    peer_fact(
        stream.set_app_link_deadlines(Some(APP_LINK_IO_DEADLINE)),
        "host app-link deadlines",
    );
    (stream, role, link)
}

fn arm_b_payload(seq: u32) -> [u8; ARM_B_PAYLOAD_LEN] {
    let mut payload = [0xA5_u8; ARM_B_PAYLOAD_LEN];
    payload[..4].copy_from_slice(&seq.to_le_bytes());
    payload
}

/// What the host writer observed while writing a frame sequence.
struct WriteOutcome {
    frames_written: u32,
    error: Option<IpcError>,
}

/// Writes the arm-B EVENT load on `channel`, then `reply` for `corr`, through
/// the real writer. Stops at the first writer error.
fn write_arm_b_load(
    stream: &mut BootstrapStream,
    channel: ChannelId,
    corr: CorrelationId,
    reply: &[u8],
) -> WriteOutcome {
    let mut frames_written = 0;
    let mut paced_from = None;
    for seq in 0..ARM_B_BURST + ARM_B_PACED {
        if seq >= ARM_B_BURST {
            // Load generation only (spec §7): the paced tail keeps the role
            // parked for about ten seconds. No assertion depends on it. Each
            // EVENT is due on an absolute 100/s schedule, so a sleep that
            // overshoots (hosted macOS runners coalesce timers) shortens the
            // next one instead of stretching the park.
            let start = *paced_from.get_or_insert_with(Instant::now);
            let due = start + ARM_B_PACE * (seq - ARM_B_BURST);
            if let Some(wait) = due.checked_duration_since(Instant::now()) {
                thread::sleep(wait);
            }
        }
        if let Err(error) = write_frame(
            stream,
            FrameKind::Event,
            0,
            channel,
            CorrelationId(0),
            &arm_b_payload(seq),
        ) {
            return WriteOutcome {
                frames_written,
                error: Some(error),
            };
        }
        frames_written += 1;
    }
    if let Err(error) = write_frame(stream, FrameKind::Reply, 0, ECHO_CHANNEL, corr, reply) {
        return WriteOutcome {
            frames_written,
            error: Some(error),
        };
    }
    frames_written += 1;
    WriteOutcome {
        frames_written,
        error: None,
    }
}

/// Reads the role's next frame and requires it to be a CALL.
fn read_call(stream: &mut BootstrapStream) -> (FrameHeader, Vec<u8>) {
    let (header, payload) = read_frame(stream).expect("read the role's CALL");
    assert_eq!(
        header.kind,
        FrameKind::Call,
        "expected a role CALL, got {header:?} {:?}",
        String::from_utf8_lossy(&payload)
    );
    (header, payload)
}

/// Reads the role's next CALL and requires its payload text.
fn read_call_named(stream: &mut BootstrapStream, name: &str) -> FrameHeader {
    let (header, payload) = read_call(stream);
    assert_eq!(String::from_utf8_lossy(&payload), name, "{header:?}");
    header
}

/// Reads the role's next EVENT on the lifecycle channel and requires its text.
fn read_role_event(stream: &mut BootstrapStream, name: &str) {
    let (header, payload) = read_frame(stream).expect("read the role's EVENT");
    assert_eq!(header.kind, FrameKind::Event, "{header:?}");
    assert_eq!(header.channel, LIFECYCLE_CHANNEL, "{header:?}");
    assert_eq!(String::from_utf8_lossy(&payload), name, "{header:?}");
}

fn host_write(
    stream: &mut BootstrapStream,
    kind: FrameKind,
    channel: ChannelId,
    corr: CorrelationId,
    payload: &[u8],
) {
    write_frame(stream, kind, 0, channel, corr, payload).expect("host write");
}

fn host_reply(stream: &mut BootstrapStream, call: FrameHeader, payload: &[u8]) {
    host_write(stream, FrameKind::Reply, call.channel, call.corr, payload);
}

/// An EVENT payload: `seq` as `u32` LE, then the bytes `(seq + i) & 0xff`.
fn seq_payload(seq: u32, len: usize) -> Vec<u8> {
    let mut payload: Vec<u8> = (0..len)
        .map(|i| u8::try_from((seq as usize + i) & 0xff).expect("masked to a byte"))
        .collect();
    payload[..4].copy_from_slice(&seq.to_le_bytes());
    payload
}

fn host_event(stream: &mut BootstrapStream, seq: u32, len: usize) {
    host_write(
        stream,
        FrameKind::Event,
        LIFECYCLE_CHANNEL,
        CorrelationId(0),
        &seq_payload(seq, len),
    );
}

/// Lets the host wait for the role across quiet phases; writes keep
/// `APP_LINK_IO_DEADLINE`, so criterion 1's writer contract is unchanged.
fn long_reads(stream: &BootstrapStream) {
    peer_fact(
        stream.set_app_link_read_deadline(Some(Duration::from_mins(1))),
        "host read deadline",
    );
}

/// Applies a socket-deadline result. macOS returns `EINVAL` on an accepted
/// socket whose peer has already closed (`keld_ipc::link::AppLinkDeadlines`):
/// a fact about that peer, which the next read observes as link loss. A role
/// may close that fast (the `local-close` scenario), so only that case passes.
fn peer_fact(result: std::io::Result<()>, what: &str) {
    match result {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::InvalidInput => {}
        Err(error) => panic!("{what}: {error}"),
    }
}

/// Reads until the link is lost; returns the frames read first. Link loss is
/// EOF or a reset, which `read_frame` reports as `KELD-IPC-001`.
fn read_until_link_loss(stream: &mut BootstrapStream) -> Vec<(FrameHeader, Vec<u8>)> {
    let mut frames = Vec::new();
    loop {
        match read_frame(stream) {
            Ok(frame) => frames.push(frame),
            Err(error) => {
                assert!(
                    error.to_string().starts_with("KELD-IPC-001"),
                    "the host observes link loss, not {error}"
                );
                return frames;
            }
        }
    }
}

fn expect_report(output: &RoleOutput, expected: &[(&str, &str)]) {
    let report = output.report();
    for (key, value) in expected {
        assert_eq!(
            report.get(*key).map(String::as_str),
            Some(*value),
            "{key}: {}",
            output.diagnostics()
        );
    }
}

/// Criteria 1, 2 and 3 under the #418 arm-B load against the real writer.
///
/// 1: the host writes every frame and no write returns `KELD-IPC-006` (this
/// test landed failing first, asserting that `KELD-IPC-006`, against today's
/// main-thread client). 2: the call returns the host bytes synchronously, not
/// a thenable, before any listener ran. 3: every EVENT reaches its listener
/// after wake, in order, with no gap or duplicate.
#[test]
fn criterion1_link_drains_during_park() {
    let (mut stream, role) = start("arm-b");
    let call = read_call_named(&mut stream, "arm-b");
    assert_eq!(call.channel, ECHO_CHANNEL);
    let outcome = write_arm_b_load(&mut stream, LIFECYCLE_CHANNEL, call.corr, b"arm-b-reply");
    let output = role.finish();
    assert!(
        outcome.error.is_none(),
        "criterion 1: the writer failed after {} frames: {:?}; {}",
        outcome.frames_written,
        outcome.error.map(|e| e.to_string()),
        output.diagnostics()
    );
    assert_eq!(outcome.frames_written, ARM_B_BURST + ARM_B_PACED + 1);
    assert_arm_b_role(&output);
}

/// The role half of one arm-B run (criteria 2 and 3).
fn assert_arm_b_role(output: &RoleOutput) {
    let report = output.report();
    let diagnostics = output.diagnostics();
    let expected_events = (ARM_B_BURST + ARM_B_PACED).to_string();
    for (key, value) in [
        ("reply", "arm-b-reply"),
        ("thenable", "false"),
        ("listeners-before-return", "0"),
        ("arm-b-events", expected_events.as_str()),
        ("arm-b-in-order", "true"),
        ("arm-b-gaps", "0"),
        ("arm-b-dups", "0"),
        ("done", "true"),
    ] {
        assert_eq!(
            report.get(key).map(String::as_str),
            Some(value),
            "{key}: {diagnostics}"
        );
    }
    assert!(!report.contains_key("call-code"), "{diagnostics}");
    assert!(output.status.success(), "{diagnostics}");
}

/// Criterion 4 (#419 E3): a fact written during the park is visible to a
/// synchronous getter when `callBlocking` returns; its listener runs only
/// after the caller's continuation; a timer armed before the park did not run.
#[test]
fn criterion4_facts_apply_before_return_and_listeners_run_after_continuation() {
    let (mut stream, role) = start("wake-rule");
    let call = read_call_named(&mut stream, "wake");
    for seq in 0..5 {
        host_event(&mut stream, seq, 8);
    }
    host_reply(&mut stream, call, b"wake-reply");
    let output = role.finish();
    expect_report(
        &output,
        &[
            (
                "log",
                "applier:0,applier:1,applier:2,applier:3,applier:4,return,continuation,\
                 listener:0,listener:1,listener:2,listener:3,listener:4",
            ),
            ("getter-after-return", "4"),
            ("timer-callbacks-at-return", "0"),
            ("done", "true"),
        ],
    );
}

/// GH-531/GH-1142 generic mirror proof on the fixture lifecycle channel;
/// no production window channel or source is enabled.
fn mirror_values(scenario: &str, reentrant: bool, duplicate: bool) {
    let (mut stream, role) = start(scenario);
    long_reads(&stream);
    let call = read_call_named(&mut stream, "mirror-values");
    for seq in 0..3 {
        // Equal bytes are distinct records: each needs its own decoded value.
        let payload_seq = if scenario == "mirror-identity" {
            0
        } else {
            seq
        };
        host_event(&mut stream, payload_seq, 8);
    }
    host_reply(&mut stream, call, b"mirror-values-reply");
    if reentrant {
        let nested = read_call_named(&mut stream, "mirror-nested");
        for seq in 3..6 {
            host_event(&mut stream, seq, 8);
        }
        host_reply(&mut stream, nested, b"nested-reply");
    }
    let healthy = read_call_named(&mut stream, "mirror-healthy");
    host_reply(&mut stream, healthy, b"healthy-reply");
    let output = role.finish();
    let count = if reentrant { "6" } else { "3" };
    expect_report(
        &output,
        &[
            ("mirror-reply", "mirror-values-reply"),
            ("mirror-applies-at-return", "3"),
            ("mirror-dispatches-at-return", "0"),
            ("mirror-receiver-exact", "true"),
            ("mirror-object-exact", "true"),
            ("mirror-primitive-exact", "true"),
            ("mirror-bound-valid", "true"),
            ("mirror-callbacks-captured", "true"),
            ("mirror-payloads-exact", "true"),
            ("mirror-events", count),
            ("mirror-in-order", "true"),
            ("mirror-gaps", "0"),
            ("mirror-dups", "0"),
            ("mirror-decodes", count),
            ("mirror-applies", count),
            ("mirror-dispatches", count),
            ("mirror-pending-values", "0"),
            ("mirror-in-flight", "0"),
            ("mirror-bound-checked", "true"),
            ("mirror-second-dispatches", "0"),
            ("mirror-healthy", "healthy-reply"),
            ("done", "true"),
        ],
    );
    let observed = match scenario {
        "mirror-identity" => "object:0,object:0,object:0",
        "mirror-primitives" => "undefined,null,0",
        "mirror-reentrant" => "object:0,object:1,object:2,object:3,object:4,object:5",
        _ => "object:0,object:1,object:2",
    };
    expect_report(&output, &[("mirror-observed-values", observed)]);
    if reentrant {
        expect_report(
            &output,
            &[
                ("mirror-nested-reply", "nested-reply"),
                ("mirror-nested-held", "6"),
                ("mirror-nested-retained", "6"),
            ],
        );
    }
    if duplicate {
        expect_report(
            &output,
            &[
                ("mirror-duplicate-code", "KELD-IPC-005"),
                ("mirror-duplicate-returned", "false"),
            ],
        );
    }
}

/// The physical-release hook cannot impersonate a read-counter advance.
#[test]
fn event_receipt_follows_physical_ring_release_after_reentrant_call() {
    let (mut stream, role) = start("after-ring-release");
    long_reads(&stream);
    let first = read_call_named(&mut stream, "after-ring");
    host_event(&mut stream, 0, 8);
    host_reply(&mut stream, first, b"first-reply");
    let timer_probe = read_call_named(&mut stream, "timer-probe");
    host_reply(&mut stream, timer_probe, b"timer-reply");
    let nested = read_call_named(&mut stream, "ring-nested");
    host_reply(&mut stream, nested, b"nested-reply");
    host_write(
        &mut stream,
        FrameKind::Event,
        keld_ipc::channel_table::WINDOW.id(),
        CorrelationId(0),
        &seq_payload(1, 8),
    );
    let healthy = read_call_named(&mut stream, "ring-healthy");
    host_reply(&mut stream, healthy, b"healthy-reply");
    expect_report(
        &role.finish(),
        &[
            ("ring-before-receipt", "0"),
            ("ring-after-receipt", "true"),
            ("ring-bytes-released", "true"),
            ("ring-same-fact", "true"),
            ("ring-dispatched-fact", "true"),
            ("ring-dispatch-count", "1"),
            ("ring-other-events", "1"),
            ("ring-final-dispatch-count", "1"),
            ("ring-first", "first-reply"),
            ("ring-nested", "nested-reply"),
            ("ring-timer-probe", "timer-reply"),
            ("ring-healthy", "healthy-reply"),
            ("ring-release-block-code", "KELD-IPC-005"),
            ("ring-release-block-returned", "false"),
            ("ring-install-rollback-code", "KELD-IPC-005"),
            ("ring-install-rollback-returned", "false"),
            ("ring-duplicate-code", "KELD-IPC-005"),
            ("ring-duplicate-returned", "false"),
            ("done", "true"),
        ],
    );
}

/// A failed release hook ends the link after physical release, not a false receipt.
#[test]
fn event_release_hook_failure_ends_the_link() {
    let (mut stream, role) = start("after-ring-failure");
    long_reads(&stream);
    let _ = read_call_named(&mut stream, "release-failure");
    host_event(&mut stream, 0, 8);
    expect_report(
        &role.finish(),
        &[
            ("ring-failure-released", "true"),
            ("ring-failure-code", "KELD-IPC-005"),
            ("done", "true"),
        ],
    );
}

/// A throwing consumer cannot strand the already-applied physical receipt.
#[test]
fn event_receipt_survives_dispatch_exception() {
    let (mut stream, role) = start("after-ring-dispatch-failure");
    long_reads(&stream);
    let first = read_call_named(&mut stream, "dispatch-failure");
    host_event(&mut stream, 0, 8);
    host_reply(&mut stream, first, b"first-reply");
    let healthy = read_call_named(&mut stream, "throw-healthy");
    host_reply(&mut stream, healthy, b"healthy-reply");
    expect_report(
        &role.finish(),
        &[
            ("ring-dispatch-error", "dispatch fault"),
            ("ring-throw-same-fact", "true"),
            ("ring-throw-released", "true"),
            ("ring-throw-first", "first-reply"),
            ("ring-throw-healthy", "healthy-reply"),
            ("done", "true"),
        ],
    );
}

/// An internal take failure ends the link without a user exception or receipt.
#[test]
fn event_take_failure_is_terminal_without_application_exception() {
    let (mut stream, role) = start("after-ring-take-failure");
    long_reads(&stream);
    let _ = read_call_named(&mut stream, "take-failure");
    host_event(&mut stream, 0, 8);
    expect_report(
        &role.finish(),
        &[
            ("ring-take-code", "KELD-IPC-005"),
            ("ring-take-uncaught", "0"),
            ("ring-take-dispatched", "0"),
            ("ring-take-released", "0"),
            ("done", "true"),
        ],
    );
}

/// Admission observes Worker death before deferred onEnd dispatch.
#[test]
fn call_admission_closes_before_deferred_end_callback() {
    let (mut stream, role) = start("admission-observe");
    let _ = read_call_named(&mut stream, "admission-observe");
    stream.shutdown_app_link().expect("host closes link");
    drop(stream);
    expect_report(
        &role.finish(),
        &[
            ("admission-while-open", "true"),
            ("admission-after-peer-death", "false"),
            ("admission-before-end-callback", "0"),
            ("admission-after-local-close", "false"),
            ("done", "true"),
        ],
    );
}

/// Selected Window facts apply before the parked caller resumes; callbacks wait.
#[test]
fn selected_original_binding_and_finish_apply_before_blocking_return() {
    use keld_ipc::codec::encode;
    use keld_ipc::window::{Rect, WindowEvent, WindowGeneration, WindowId, WindowRef, WindowState};
    let (mut stream, role) = start("original-mirror-park");
    long_reads(&stream);
    let call = read_call_named(&mut stream, "original-mirror-park");
    let window = WindowRef {
        id: WindowId(7),
        incarnation: WindowGeneration(300),
    };
    let created = WindowEvent::Created {
        window,
        state: WindowState {
            bounds: Rect {
                x: 0,
                y: 0,
                width: 640,
                height: 480,
            },
            focused: true,
            maximized: false,
            full_screen: false,
        },
        pending_close: None,
    };
    let commit = WindowEvent::NavigationCommitted {
        window,
        document_generation: 5,
        native_url: String::from("file:///a"),
    };
    let finish = WindowEvent::NavigationFinishedUnitPinchV1 {
        window,
        document_generation: 5,
    };
    for body in [
        encode(&created).expect("Created"),
        vec![12, 7, 0xac, 2, 5],
        encode(&commit).expect("commit"),
        encode(&finish).expect("finish"),
    ] {
        host_write(
            &mut stream,
            FrameKind::Event,
            keld_ipc::channel_table::WINDOW.id(),
            CorrelationId(0),
            &body,
        );
    }
    host_reply(&mut stream, call, b"park-reply");
    expect_report(
        &role.finish(),
        &[
            ("original-park-reply", "park-reply"),
            ("original-view-at-return", "5"),
            ("original-document-at-return", "5"),
            ("original-finished-at-return", "true"),
            ("original-callbacks-at-return", "0"),
            ("original-pinch-exact", "true"),
            ("original-callbacks-after", "1"),
            ("done", "true"),
        ],
    );
}

/// One decode per record; exact object identity and captured source receiver.
#[test]
fn mirror_decodes_once_and_dispatches_the_exact_applied_object() {
    mirror_values("mirror-identity", false, false);
}

/// Undefined, null and zero are real facts, never empty-slot sentinels.
#[test]
fn mirror_preserves_undefined_null_and_zero_facts() {
    mirror_values("mirror-primitives", false, false);
}

/// A nested park applies more facts while the current callback remains in flight.
#[test]
fn mirror_reentrant_dispatch_keeps_facts_subordinate_to_retained_records() {
    mirror_values("mirror-reentrant", true, false);
}

/// Duplicate attachment fails before any second event callback is registered.
#[test]
fn mirror_duplicate_attachment_preserves_the_first_source() {
    mirror_values("mirror-duplicate", false, true);
}

/// All facts stay intentionally alive in plain-object anchors; only the actual
/// mirror's pending Array edges disappear after consumption. Correct-order
/// append-only/read-head history must fail this physical-reference oracle.
#[test]
fn mirror_releases_consumed_fact_array_references() {
    let (mut stream, role) = start("mirror-release");
    long_reads(&stream);
    let call = read_call_named(&mut stream, "mirror-release");
    for seq in 0..3 {
        host_event(&mut stream, seq, 8);
    }
    host_reply(&mut stream, call, b"release-reply");
    let healthy = read_call_named(&mut stream, "mirror-release-healthy");
    host_reply(&mut stream, healthy, b"healthy-reply");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("mirror-release-reply", "release-reply"),
            ("mirror-release-getter", "2"),
            ("mirror-release-listeners-at-return", "0"),
            ("mirror-release-before-facts", "3"),
            ("mirror-release-before-indexed", "3"),
            ("mirror-release-after-facts", "3"),
            ("mirror-release-after-indexed", "0"),
            ("mirror-release-anchors", "0,1,2"),
            ("mirror-release-decodes", "3"),
            ("mirror-release-applies", "3"),
            ("mirror-release-events", "3"),
            ("mirror-release-in-order", "true"),
            ("mirror-release-gaps", "0"),
            ("mirror-release-dups", "0"),
            ("mirror-release-healthy", "healthy-reply"),
            ("done", "true"),
        ],
    );
}

fn mirror_source_failure(scenario: &str, earlier_answer: bool, prior_close: bool) {
    let (mut stream, role) = start(scenario);
    long_reads(&stream);
    let answer = read_call_named(&mut stream, "mirror-answer");
    read_call_named(&mut stream, "mirror-unanswered");
    let parked = read_call_named(&mut stream, "mirror-fault");
    if earlier_answer {
        host_reply(&mut stream, answer, b"earlier-answer");
    }
    for seq in 0..3 {
        host_event(&mut stream, seq, 8);
    }
    host_reply(&mut stream, parked, b"must-not-return");
    read_until_link_loss(&mut stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("mirror-parked-code", "KELD-IPC-022"),
            ("mirror-parked-returned", "false"),
            ("mirror-unanswered-code", "KELD-IPC-022"),
            ("mirror-unanswered-returned", "false"),
            ("mirror-decodes", "2"),
            ("mirror-applies", "1"),
            ("mirror-events", "1"),
            ("mirror-in-order", "true"),
            ("mirror-pending-values", "0"),
            ("mirror-retained-records", "0"),
            ("mirror-later-code", "KELD-IPC-022"),
            ("mirror-later-returned", "false"),
            ("done", "true"),
        ],
    );
    if prior_close {
        expect_report(
            &output,
            &[
                ("mirror-end-code", "KELD-IPC-022"),
                ("mirror-end-cause-005", "false"),
            ],
        );
        let report = output.report();
        assert!(!report.contains_key("mirror-parked-cause-005"));
        assert!(!report.contains_key("mirror-unanswered-cause-005"));
    } else {
        expect_report(
            &output,
            &[
                ("mirror-parked-cause-005", "true"),
                ("mirror-unanswered-cause-005", "true"),
                ("mirror-end-code", "KELD-IPC-005"),
                ("mirror-end-cause-005", "true"),
                ("mirror-listeners-at-throw", "0"),
            ],
        );
    }
    if earlier_answer {
        expect_report(&output, &[("mirror-answer", "earlier-answer")]);
    } else {
        expect_report(&output, &[("mirror-answer-code", "KELD-IPC-022")]);
    }
    let attempts = if scenario == "mirror-apply-failure" {
        "2"
    } else {
        "1"
    };
    expect_report(&output, &[("mirror-apply-attempts", attempts)]);
    let (facts, anchors) = if scenario == "mirror-apply-failure" {
        ("2", "0,1")
    } else {
        ("1", "0")
    };
    expect_report(
        &output,
        &[
            ("mirror-terminal-facts", facts),
            ("mirror-terminal-indexed", "0"),
            ("mirror-terminal-anchors", anchors),
        ],
    );
}

/// Decoder003 becomes source close cause005; only the earlier fact drains.
#[test]
fn mirror_decode_failure_ends_delivery_at_the_bad_record() {
    mirror_source_failure("mirror-decode-failure", false, false);
}

/// A failed apply is never retained or dispatched; later facts are not served.
#[test]
fn mirror_apply_failure_does_not_retain_or_dispatch_the_failed_fact() {
    mirror_source_failure("mirror-apply-failure", false, false);
}

/// A retained answer preceding the fault still settles its pending call.
#[test]
fn mirror_source_failure_preserves_an_earlier_pending_answer() {
    mirror_source_failure("mirror-earlier-answer", true, false);
}

/// The first terminal recorder keeps priority over a later source failure.
#[test]
fn mirror_source_failure_cannot_replace_a_prior_terminal_cause() {
    mirror_source_failure("mirror-prior-close", false, true);
}

/// Criterion 5: a host close without an `ERR` throws `KELD-IPC-022`, returns no
/// value, and the records that preceded the close are still delivered in order.
///
/// On Windows this holds only while the host's close keeps unread pipe data;
/// with `DisconnectNamedPipe` every busy-CPU run lost the records (#1073 W2).
#[test]
fn criterion5_close_without_err_throws_022_and_keeps_prior_records() {
    let (mut stream, role) = start("close-wake");
    read_call_named(&mut stream, "close");
    for seq in 0..3 {
        host_event(&mut stream, seq, 8);
    }
    stream.shutdown_app_link().expect("host closes the link");
    drop(stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("call-code", "KELD-IPC-022"),
            ("call-returned", "false"),
            ("listeners-at-throw", "0"),
            ("close-events", "3"),
            ("close-in-order", "true"),
            ("later-code", "KELD-IPC-022"),
            ("done", "true"),
        ],
    );
}

/// GH-528 T3: `WorkerLink.onEnd` reports the host's close once, as
/// `KELD-IPC-022`, after the EVENTs that preceded it reached their listener. A
/// listener added after the end still runs, a removed one never does, and a
/// throwing one is isolated (reported once as uncaught) without stopping the
/// others. *Negative control:* notifying before the ring is drained puts
/// `end:` ahead of the events.
///
/// On Windows this holds only while the host's close keeps unread pipe data;
/// with `DisconnectNamedPipe` every busy-CPU run lost `event:1` (#1073 W2).
#[test]
fn on_end_reports_the_close_after_retained_records() {
    let (mut stream, role) = start("on-end");
    long_reads(&stream);
    read_role_event(&mut stream, "ready-for-events");
    for seq in 0..2 {
        host_event(&mut stream, seq, 8);
    }
    stream.shutdown_app_link().expect("host closes the link");
    drop(stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            (
                "order",
                "event:0,event:1,end:KELD-IPC-022,late:KELD-IPC-022",
            ),
            ("uncaught", "1"),
            ("done", "true"),
        ],
    );
}

/// GH-528 T3 (#636 gate review, coordinator decision): the role's Quit is its
/// last call, and the link closes the moment its REPLY returns, on every OS.
/// The host reads EOF right after its REPLY with nothing else written, and
/// the call still pending then rejects with `KELD-IPC-022`; a host answer
/// written after that EOF is never delivered. *Negative control:* a Quit that
/// does not close the link leaves the host waiting for EOF (the read fails at
/// its deadline instead).
#[test]
fn quit_closes_the_link_right_after_the_reply() {
    let (mut stream, role) = start("quit-close");
    long_reads(&stream);
    let pending = read_call_named(&mut stream, "pending");
    let (quit, quit_payload) = read_call(&mut stream);
    assert_eq!(quit.channel, LIFECYCLE_CHANNEL, "{quit:?}");
    assert_eq!(quit_payload, [0x00], "LifecycleRequest::Quit");
    // `LifecycleResponse::Quit`: the one REPLY the Quit accepts.
    host_reply(&mut stream, quit, &[0x00]);
    let after_reply = read_until_link_loss(&mut stream);
    assert!(
        after_reply.is_empty(),
        "the role writes nothing after the Quit REPLY: {after_reply:?}"
    );
    // The answer a host drain would write now finds a closed link; whether
    // the write itself fails is the OS's choice, and its bytes are never read.
    let _ = write_call_error(
        &mut stream,
        LIFECYCLE_CHANNEL,
        pending.corr,
        &CallError::quit_drained(),
    );
    drop(stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("quit", "returned"),
            (
                "order",
                "quit:returned,pending:KELD-IPC-022,end:KELD-IPC-022",
            ),
            ("done", "true"),
        ],
    );
}

/// Fable review of #643: a Worker wedged while it holds `KICK` cannot leave
/// a closed link's promises unsettled or keep the role alive. After
/// `close()`, the pending call rejects with `KELD-IPC-022` and `onEnd` fires
/// within four event-loop tasks (a state check, not a duration), and the
/// role exits once the Worker is terminated `APP_LINK_IO_DEADLINE_MS` after
/// the link finalized. *Negative control:* `close()` requesting dispatch by
/// `KICK`'s compare-and-exchange leaves the pending call and `onEnd` unsettled
/// (`settled-after-close` is empty).
#[test]
fn close_settles_a_link_whose_worker_wedged_holding_kick() {
    let (mut stream, role) = start("wedged-kick");
    long_reads(&stream);
    read_call_named(&mut stream, "pending");
    host_event(&mut stream, 0, 8);
    let _ = read_until_link_loss(&mut stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            (
                "settled-after-close",
                "pending:KELD-IPC-022,end:KELD-IPC-022",
            ),
            ("worker-ended", "true"),
            ("done", "true"),
        ],
    );
}

/// Criterion 8 harness: one Worker fault while main is parked with a 30 s deadline.
fn worker_fault(scenario: &str, liveness_branch: &str, exit_handler: &str) {
    let (mut stream, role) = start(scenario);
    long_reads(&stream);
    read_call(&mut stream);
    let frames = read_until_link_loss(&mut stream);
    assert!(frames.is_empty(), "no frame follows the fault: {frames:?}");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("call-code", "KELD-IPC-025"),
            ("call-returned", "false"),
            ("liveness-branch", liveness_branch),
            ("exit-handler", exit_handler),
            ("later-code", "KELD-IPC-025"),
            ("done", "true"),
        ],
    );
}

/// Criterion 8(a): an uncaught Worker error runs the exit handler, whose
/// `STATE` compare-and-exchange wakes main; main's liveness branch never ran.
#[test]
fn criterion8a_worker_uncaught_error_wakes_through_its_exit_handler() {
    worker_fault("worker-throw", "0", "1");
}

/// Criterion 8(b): `process.exit` in the Worker runs no exit handler; the
/// parked call wakes through main's liveness branch with `KELD-IPC-025`.
#[test]
fn criterion8b_abrupt_worker_exit_wakes_through_the_liveness_branch() {
    worker_fault("worker-exit", "1", "0");
}

/// Criterion 8(c): a wedged Worker loop stops the heartbeat; main throws
/// `KELD-IPC-025` and terminates it, which closes the link at the host.
#[test]
fn criterion8c_wedged_worker_wakes_through_the_liveness_branch() {
    worker_fault("worker-wedge", "1", "0");
}

/// Criterion 9: five concurrent arm-B runs report no `KELD-IPC-025`.
#[test]
fn criterion9_no_false_liveness_failure_over_five_arm_b_runs() {
    let runs: Vec<_> = (0..5)
        .map(|_| {
            thread::spawn(|| {
                let (mut stream, role) = start("arm-b");
                let call = read_call_named(&mut stream, "arm-b");
                let outcome =
                    write_arm_b_load(&mut stream, LIFECYCLE_CHANNEL, call.corr, b"arm-b-reply");
                (outcome, role.finish())
            })
        })
        .collect();
    for run in runs {
        let (outcome, output) = run.join().expect("arm-B run thread");
        assert!(outcome.error.is_none(), "{}", output.diagnostics());
        assert_arm_b_role(&output);
    }
}

/// Criterion 10 harness: the ring fills, the Worker fails closed with 026.
fn overflow(scenario: &str, frames: u32, retained: &str) {
    let (mut stream, role) = start(scenario);
    long_reads(&stream);
    read_call_named(&mut stream, "overflow");
    for seq in 0..frames {
        // Writes after the Worker closed may fail; the host stops there.
        if write_frame(
            &mut stream,
            FrameKind::Event,
            0,
            LIFECYCLE_CHANNEL,
            CorrelationId(0),
            &arm_b_payload(seq),
        )
        .is_err()
        {
            break;
        }
    }
    read_until_link_loss(&mut stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("call-code", "KELD-IPC-026"),
            ("call-returned", "false"),
            ("overflow-events", retained),
            ("overflow-in-order", "true"),
            ("overflow-gaps", "0"),
            ("overflow-dups", "0"),
            ("done", "true"),
        ],
    );
}

/// Criterion 10: one frame past the byte bound (1,024 records of 64 bytes in
/// a 64 KiB ring) closes the link with 026 and keeps every retained record.
#[test]
fn criterion10_byte_bound_overflow_fails_closed_with_026() {
    overflow("overflow-bytes", 1_100, "1024");
}

/// Criterion 10: one frame past the record bound (`ringRecords = 8`).
#[test]
fn criterion10_record_bound_overflow_fails_closed_with_026() {
    overflow("overflow-records", 20, "8");
}

/// No app-overridden typed-array operation may run inside synchronous apply.
#[test]
fn compat_apply_uses_preapplication_typed_array_intrinsics() {
    let (mut stream, role) = start("compat-intrinsic-poison");
    long_reads(&stream);
    let call = read_call_named(&mut stream, "compat-intrinsic-poison");
    let data = [
        0, 1, 2, 3, 9, b'f', b'i', b'l', b'e', b':', b'/', b'/', b'/', b'a', 4, b'n', b'u', b'l',
        b'l', 1, b'x', 3, 0, 1, 255,
    ];
    host_write(
        &mut stream,
        FrameKind::Event,
        keld_ipc::channel_table::COMPAT_CONTROL.id(),
        CorrelationId(0),
        &data,
    );
    host_reply(&mut stream, call, b"ok");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("compat-applied", "1"),
            ("compat-subarray-callbacks", "0"),
            ("compat-length-callbacks", "0"),
            ("compat-instance-callbacks", "0"),
            ("compat-constructor-callbacks", "0"),
            ("compat-iterator-callbacks", "0"),
            ("compat-diagnostic-callbacks", "0"),
        ],
    );
}

/// A second synchronous call does not invoke app-replaced builtins.
#[test]
fn outbound_call_uses_preapplication_intrinsics() {
    let (mut stream, role) = start("outbound-intrinsic-poison");
    long_reads(&stream);
    let first = read_call_named(&mut stream, "outbound-before-poison");
    host_reply(&mut stream, first, b"ok");
    let second = read_call_named(&mut stream, "outbound-after-poison");
    host_reply(&mut stream, second, b"ok");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("outbound-finite-callbacks", "0"),
            ("outbound-integer-callbacks", "0"),
            ("outbound-map-callbacks", "0"),
            ("outbound-instance-callbacks", "0"),
            ("outbound-length-callbacks", "0"),
        ],
    );
}

/// Runtime-preloaded clock and blocking method survive app replacement.
#[test]
fn preloaded_clock_and_call_avoid_late_app_hooks() {
    let (mut stream, role) = start("preloaded-clock-poison");
    long_reads(&stream);
    let first = read_call_named(&mut stream, "clock-before-poison");
    host_reply(&mut stream, first, b"ok");
    if let Ok((header, payload)) = read_frame(&mut stream) {
        assert_eq!(payload, b"clock-after-poison");
        host_reply(&mut stream, header, b"ok");
        let deferred = read_call_named(&mut stream, "clock-deferred");
        host_reply(&mut stream, deferred, b"ok");
        let frames_after_retirement = read_until_link_loss(&mut stream);
        assert!(
            frames_after_retirement.is_empty(),
            "no deferred call after link retirement: {frames_after_retirement:?}"
        );
    }
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("clock-supported", "true"),
            ("clock-values", "true"),
            ("clock-callbacks", "0"),
            ("deferred-during-call", "false"),
            ("deferred-call", "true"),
            ("deferred-hook-callbacks", "0"),
            ("retired-call-skipped", "true"),
            ("forged-admission-refused", "true"),
            ("forged-blocking-refused", "true"),
            ("forged-async-refused", "true"),
        ],
    );
}

/// Criterion 11: a second `open` in the realm is `KELD-IPC-005` before any
/// connect; a second connect to the consumed locator is refused by the OS;
/// the first link keeps working.
///
/// The role-visible code, `KELD-IPC-005` for the second `open`, is asserted
/// on every OS. How the OS refuses the second connect is per OS (#528 T5):
/// - Unix: the bootstrap listener unlinks its one-use socket path once it
///   has accepted, so the role's second connect fails at once with `ENOENT`.
/// - Windows: the pipe has one instance (`nMaxInstances` is 1), and that
///   instance is the connected first link. So `CreateFileW` refuses any other
///   client at once with `ERROR_PIPE_BUSY` (231). The host opens the pipe
///   itself while the first link is up, and that refusal is the oracle. The
///   role makes no raw second connect on Windows: Bun's connect to a busy
///   pipe waits about 30 s (libuv's fixed `WaitNamedPipeW` wait) before it
///   reports `ECONNREFUSED`, as `windows-latest` showed on #666.
#[test]
fn criterion11_second_open_and_second_connect_are_refused() {
    let scenario = if cfg!(windows) {
        "second-open"
    } else {
        "second-link"
    };
    let (mut stream, role, link) = start_with_link(scenario);
    #[cfg(windows)]
    {
        const ERROR_PIPE_BUSY: i32 = 231;
        let (endpoint, _) = keld_ipc::parse_app_link(&link).expect("parse the role's app link");
        let refused = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(endpoint)
            .expect_err("the consumed pipe must refuse a second client");
        assert_eq!(refused.raw_os_error(), Some(ERROR_PIPE_BUSY), "{refused}");
    }
    #[cfg(not(windows))]
    let _ = link;
    let call = read_call_named(&mut stream, "still-up");
    host_reply(&mut stream, call, b"first-link-up");
    let output = role.finish();
    let mut expected = vec![
        ("second-open", "KELD-IPC-005"),
        ("first-link", "first-link-up"),
        ("done", "true"),
    ];
    if cfg!(windows) {
        assert!(
            !output.report().contains_key("second-connect"),
            "the Windows role makes no raw second connect: {}",
            output.diagnostics()
        );
    } else {
        expected.push(("second-connect", "refused:ENOENT"));
    }
    expect_report(&output, &expected);
}

/// Criterion 12: a REPLY for another live id never satisfies the blocking
/// call, and a late REPLY for an abandoned id is discarded, never appended.
#[test]
fn criterion12_reply_is_selected_by_correlation_and_late_reply_is_discarded() {
    let (mut stream, role) = start("correlation");
    long_reads(&stream);
    let other = read_call_named(&mut stream, "other");
    let mine = read_call_named(&mut stream, "mine");
    host_reply(&mut stream, other, b"for-other");
    host_reply(&mut stream, mine, b"for-mine");
    let expired = read_call_named(&mut stream, "expires");
    // Sent only after "expires" threw KELD-IPC-006 at its deadline.
    let fresh = read_call_named(&mut stream, "fresh");
    host_reply(&mut stream, expired, b"late");
    host_reply(&mut stream, fresh, b"fresh-reply");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("blocking", "for-mine"),
            ("other", "for-other"),
            ("expired-code", "KELD-IPC-006"),
            ("fresh", "fresh-reply"),
            ("late-appended", "0"),
            ("done", "true"),
        ],
    );
}

/// Criterion 12: a state applier's `callBlocking` during the step-1 drain is
/// `KELD-IPC-005` before any write, with the reply slot unchanged; the
/// applier's throw then closes the link and the outer call throws 022.
#[test]
fn criterion12_applier_blocking_call_is_refused_before_any_write() {
    let (mut stream, role) = start("inner-blocking-call");
    long_reads(&stream);
    let outer = read_call_named(&mut stream, "outer");
    host_event(&mut stream, 0, 8);
    host_reply(&mut stream, outer, b"outer-reply");
    let frames = read_until_link_loss(&mut stream);
    assert!(
        frames
            .iter()
            .all(|(header, _)| header.kind != FrameKind::Call),
        "the inner call wrote no CALL: {frames:?}"
    );
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("blocking-word-at-drain", "0"),
            ("inner-code", "KELD-IPC-005"),
            ("inner-returned", "false"),
            ("slot-unchanged", "true"),
            ("outer-code", "KELD-IPC-022"),
            ("outer-cause-005", "true"),
            ("outer-returned", "false"),
            ("done", "true"),
        ],
    );
}

/// Criterion 13: a missing or invalid deadline is `KELD-IPC-005` before any
/// frame; an unanswered call throws `KELD-IPC-006` and the link stays up.
#[test]
fn criterion13_every_call_needs_a_finite_deadline() {
    let (mut stream, role) = start("deadlines");
    long_reads(&stream);
    // The first CALL the host reads is the valid one: the five refused calls wrote nothing.
    read_call_named(&mut stream, "silent");
    let after = read_call_named(&mut stream, "after");
    host_reply(&mut stream, after, b"after-reply");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("refused", "5"),
            ("silent-code", "KELD-IPC-006"),
            ("silent-returned", "false"),
            ("after", "after-reply"),
            ("done", "true"),
        ],
    );
}

/// Criteria 14 and 21 harness: one inbound frame the selected policy rejects.
/// The link closes before any append; the parked call throws 022 whose detail
/// names the KELD-IPC-005 cause; no listener, waiter or applier sees it.
fn inbound_violation(write_bad: impl FnOnce(&mut BootstrapStream, FrameHeader)) {
    let (mut stream, role) = start("inbound-violation");
    long_reads(&stream);
    let call = read_call_named(&mut stream, "violation");
    write_bad(&mut stream, call);
    read_until_link_loss(&mut stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("call-code", "KELD-IPC-022"),
            ("call-cause-005", "true"),
            ("call-returned", "false"),
            ("w-recs", "0"),
            ("reply-ready", "0"),
            ("listeners", "0"),
            ("appliers", "0"),
            ("done", "true"),
        ],
    );
}

/// Criterion 14: a malformed inbound frame (`FLAG_RAW` on a structured EVENT).
#[test]
fn criterion14_malformed_inbound_frame_wakes_with_022() {
    inbound_violation(|stream, _call| {
        write_frame(
            stream,
            FrameKind::Event,
            FLAG_RAW,
            LIFECYCLE_CHANNEL,
            CorrelationId(0),
            &[0],
        )
        .expect("host write");
    });
}

/// Criterion 21: a REPLY whose id is not in the pending-CALL map.
#[test]
fn criterion21_unsolicited_reply_closes_before_append() {
    inbound_violation(|stream, _call| {
        host_write(
            stream,
            FrameKind::Reply,
            ECHO_CHANNEL,
            CorrelationId(999),
            b"x",
        );
    });
}

/// Criterion 21: an EVENT on a channel the receive table does not declare.
#[test]
fn criterion21_undeclared_event_channel_closes() {
    inbound_violation(|stream, _call| {
        host_write(
            stream,
            FrameKind::Event,
            keld_ipc::channel_table::FS.id(),
            CorrelationId(0),
            b"x",
        );
    });
}

/// Criterion 21: an EVENT with a nonzero correlation id on a declared channel.
#[test]
fn criterion21_correlated_event_closes() {
    inbound_violation(|stream, _call| {
        host_write(
            stream,
            FrameKind::Event,
            LIFECYCLE_CHANNEL,
            CorrelationId(4),
            b"x",
        );
    });
}

/// Criterion 21: a REPLY whose id equals `BLOCKING` but whose channel differs
/// from the pending CALL's: validated before the claim, so `REPLY_READY` stays 0.
#[test]
fn criterion21_reply_on_the_wrong_channel_closes_without_a_claim() {
    inbound_violation(|stream, call| {
        host_write(stream, FrameKind::Reply, LIFECYCLE_CHANNEL, call.corr, b"x");
    });
}

/// Criterion 14: main's liveness failure and the Worker's own close race to
/// end the link. Exactly one code is recorded and it never changes.
#[test]
fn criterion14_liveness_and_close_race_records_one_code() {
    let (mut stream, role) = start("liveness-close-race");
    long_reads(&stream);
    read_call_named(&mut stream, "race");
    read_until_link_loss(&mut stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("call-returned", "false"),
            ("code-matches-state", "true"),
            ("later-matches", "true"),
            ("done", "true"),
        ],
    );
    let report = output.report();
    let recorded = report.get("state-at-throw").map(String::as_str);
    assert!(
        matches!(recorded, Some("22" | "25")),
        "{}",
        output.diagnostics()
    );
    assert_eq!(recorded, report.get("state-later").map(String::as_str));
}

/// Criterion 18: with the ring full (1,024 records in 64 KiB), a blocking REPLY
/// of exactly `replyBytes` still returns, with no `KELD-IPC-026`.
#[test]
fn criterion18_blocking_reply_uses_its_slot_when_the_ring_is_full() {
    let (mut stream, role) = start("reply-slot");
    let call = read_call_named(&mut stream, "full-ring");
    for seq in 0..1024 {
        host_write(
            &mut stream,
            FrameKind::Event,
            LIFECYCLE_CHANNEL,
            CorrelationId(0),
            &arm_b_payload(seq),
        );
    }
    let reply: Vec<u8> = (0..4096_u32)
        .map(|i| u8::try_from(i & 0xff).expect("masked to a byte"))
        .collect();
    host_reply(&mut stream, call, &reply);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("reply-len", "4096"),
            ("reply-pattern", "true"),
            ("slot-events", "1024"),
            ("slot-in-order", "true"),
            ("done", "true"),
        ],
    );
}

/// Criterion 18: a blocking REPLY of `replyBytes + 1` payload bytes fails closed.
#[test]
fn criterion18_oversize_blocking_reply_fails_closed_with_026() {
    let (mut stream, role) = start("reply-slot-oversize");
    long_reads(&stream);
    let call = read_call_named(&mut stream, "oversize");
    host_reply(&mut stream, call, &[7; 4097]);
    read_until_link_loss(&mut stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("call-code", "KELD-IPC-026"),
            ("call-returned", "false"),
            ("done", "true"),
        ],
    );
}

/// Criterion 18 harness: the Worker stalls between its claim and `REPLY_READY`
/// past the deadline; once main's deadline compare-and-exchange has failed, the
/// call returns the real reply and never also throws `KELD-IPC-006`. A hook holds
/// main's deadline branch until the Worker has claimed, so the result does not
/// depend on the host round trip beating the 200 ms deadline.
fn claim_stall(reply_delay: Duration) {
    let (mut stream, role) = start("claim-stall");
    long_reads(&stream);
    let call = read_call_named(&mut stream, "stall");
    // Artificial host delay (load shaping): the late-round-trip arm proves
    // that no assertion depends on the deadline outrunning the reply.
    thread::sleep(reply_delay);
    host_reply(&mut stream, call, b"stalled-reply");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("call-returned", "true"),
            ("call-value", "stalled-reply"),
            ("deadline-cas-failed", "1"),
            ("watchdog-advances-below-limit", "true"),
            ("done", "true"),
        ],
    );
}

/// Criterion 18: the claimed reply wins over the deadline.
#[test]
fn criterion18_claimed_reply_wins_over_the_deadline() {
    claim_stall(Duration::ZERO);
}

/// Criterion 18 under a late round trip: the host answers 2 s after the CALL,
/// ten times the 200 ms deadline, and the outcome is unchanged.
#[test]
fn criterion18_claimed_reply_wins_when_the_round_trip_is_late() {
    claim_stall(Duration::from_secs(2));
}

/// Criterion 19 harness: the second EVENT is appended while the dispatch task
/// for the first is running, and the host sends nothing more.
fn stranded(scenario: &str, uncaught: &str) {
    let (mut stream, role) = start(scenario);
    long_reads(&stream);
    host_event(&mut stream, 0, 8);
    read_role_event(&mut stream, "send-second");
    host_event(&mut stream, 1, 8);
    let probe = read_call_named(&mut stream, "still-up");
    host_reply(&mut stream, probe, b"up");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("stranded-events", "2"),
            ("stranded-in-order", "true"),
            ("idle-calls-positive", "true"),
            ("idle-violations", "0"),
            ("uncaught", uncaught),
            ("link-up", "up"),
            ("done", "true"),
        ],
    );
}

/// Criterion 19: no ring record is left without a requested dispatch task.
#[test]
fn criterion19_no_record_is_stranded_in_the_ring() {
    stranded("stranded", "0");
}

/// Criterion 19: a throwing listener does not end the link or strand the next
/// record; its error is reported once, as an uncaught error in a later task.
#[test]
fn criterion19_throwing_listener_is_isolated() {
    stranded("stranded-throwing", "1");
}

/// Criterion 20: an EVENT, an asynchronous CALL and a blocking CALL queued
/// before the Worker handles any reach the host in send order, and no
/// outbound frame advances `W_BYTES` or `W_RECS`.
#[test]
fn criterion20_outbound_frames_keep_send_order() {
    let (mut stream, role) = start("outbound-order");
    long_reads(&stream);
    read_role_event(&mut stream, "e1");
    let c1 = read_call_named(&mut stream, "c1");
    let c2 = read_call_named(&mut stream, "c2");
    host_reply(&mut stream, c2, b"r2");
    read_role_event(&mut stream, "reply-c1");
    host_reply(&mut stream, c1, b"r1");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("c2", "r2"),
            ("w-bytes-delta", "0"),
            ("w-recs-delta", "0"),
            ("c1", "r1"),
            ("done", "true"),
        ],
    );
}

/// Criterion 21: a REPLY for a pending id, an EVENT on a declared channel and a
/// host echo CALL are admitted; a PING is echoed with its channel and
/// correlation id and never enters the ring.
#[test]
fn criterion21_admitted_frames_and_ping_echo() {
    let (mut stream, role) = start("inbound-admitted");
    long_reads(&stream);
    let pending = read_call_named(&mut stream, "pending");
    host_reply(&mut stream, pending, b"pending-reply");
    host_event(&mut stream, 7, 8);
    host_write(
        &mut stream,
        FrameKind::Call,
        ECHO_CHANNEL,
        CorrelationId(77),
        b"host-echo",
    );
    host_write(
        &mut stream,
        FrameKind::Ping,
        ChannelId::for_test(42),
        CorrelationId(9),
        &[],
    );
    let mut ping = None;
    let mut answer = None;
    while ping.is_none() || answer.is_none() {
        let (header, payload) = read_frame(&mut stream).expect("read the role's answers");
        match header.kind {
            FrameKind::Ping => ping = Some((header, payload)),
            FrameKind::Reply => answer = Some((header, payload)),
            other => panic!("unexpected role frame {other:?}"),
        }
    }
    let (ping, ping_payload) = ping.expect("PING echo");
    assert_eq!(
        (ping.channel, ping.corr),
        (ChannelId::for_test(42), CorrelationId(9))
    );
    assert_eq!(ping_payload, Vec::<u8>::new());
    let (answer, answer_payload) = answer.expect("echo CALL answer");
    assert_eq!(
        (answer.channel, answer.corr),
        (ECHO_CHANNEL, CorrelationId(77))
    );
    assert_eq!(answer_payload, b"answer:host-echo");
    let finish = read_call_named(&mut stream, "finish");
    host_reply(&mut stream, finish, b"finish-reply");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("pending", "pending-reply"),
            ("event-seq", "7"),
            ("handled", "host-echo"),
            ("finish", "finish-reply"),
            ("w-recs", "3"),
            ("done", "true"),
        ],
    );
}

/// Criterion 22: `MAX_ABANDONED_CALLS` expiries leave the link up and late
/// replies for them are discarded; the expiry that crosses the cap still
/// throws `KELD-IPC-006`, then every other pending and later call throws 027.
#[test]
fn criterion22_abandoned_set_is_bounded() {
    const MAX_ABANDONED_CALLS: usize = 256;
    let (mut stream, role) = start("abandoned-cap");
    long_reads(&stream);
    let abandoned: Vec<FrameHeader> = (0..MAX_ABANDONED_CALLS)
        .map(|_| read_call(&mut stream).0)
        .collect();
    read_role_event(&mut stream, "send-late-replies");
    for call in &abandoned[..4] {
        host_reply(&mut stream, *call, b"late");
    }
    let probe = read_call_named(&mut stream, "probe");
    host_reply(&mut stream, probe, b"probe-reply");
    for i in 0..4 {
        read_call_named(&mut stream, &format!("refill-{i}"));
    }
    read_call_named(&mut stream, "long");
    read_call_named(&mut stream, "crossing");
    let after = read_until_link_loss(&mut stream);
    assert!(
        after.is_empty(),
        "no CALL is written after the cap: {after:?}"
    );
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("first-006", "256"),
            ("probe", "probe-reply"),
            ("late-appended", "0"),
            ("refill-006", "4"),
            ("crossing-code", "KELD-IPC-006"),
            ("long-code", "KELD-IPC-027"),
            ("later-code", "KELD-IPC-027"),
            ("done", "true"),
        ],
    );
}

/// GH478 A13: 256+1 caller-local timeouts stay on one healthy link. The Host
/// answers every abandoned original with its terminal ERR and every fresh
/// Cancel correlation separately; accumulating originals would hit the
/// 256-entry abandon cap and close the link before the 257th cycle.
#[test]
fn gh478_a13_257_dialog_timeout_cancel_cycles_release_abandoned_originals() {
    const CYCLES: u32 = 257;
    let (mut stream, role) = start("dialog-timeout-cancel");
    long_reads(&stream);
    for cycle in 0..CYCLES {
        let (original, original_payload) = read_call(&mut stream);
        assert_eq!(
            original.channel,
            keld_ipc::channel_table::DIALOG.id(),
            "{original:?}"
        );
        assert_eq!(
            String::from_utf8_lossy(&original_payload),
            format!("original-{cycle}")
        );
        let (cancel, cancel_payload) = read_call(&mut stream);
        assert_eq!(
            cancel.channel,
            keld_ipc::channel_table::DIALOG.id(),
            "{cancel:?}"
        );
        assert_eq!(
            String::from_utf8_lossy(&cancel_payload),
            format!("cancel-{cycle}")
        );
        write_call_error(
            &mut stream,
            original.channel,
            original.corr,
            &CallError {
                code: "KELD-NATIVE-015".to_owned(),
                message: "original dialog abandoned by its caller".to_owned(),
            },
        )
        .expect("host writes the abandoned original's terminal ERR");
        host_reply(
            &mut stream,
            cancel,
            format!("cancel-ack-{cycle}").as_bytes(),
        );
    }
    let healthy = read_call_named(&mut stream, "healthy");
    host_reply(&mut stream, healthy, b"healthy-ok");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("timeouts", "257"),
            ("cancel-acks", "257"),
            ("healthy", "healthy-ok"),
            ("done", "true"),
        ],
    );
}

/// Criterion 25: a 4 MiB ring (a power of two) opens and carries a call.
#[test]
fn dialog_cancel_follows_only_a_local_caller_timeout() {
    let (mut stream, role) = start("dialog-timeout-provenance");
    long_reads(&stream);
    for index in 0_u8..3 {
        let (call, bytes) = read_call(&mut stream);
        assert_eq!(&bytes[..2], &[0, index + 1]);
        host_reply(&mut stream, call, &[0, index, 0]);
    }
    let (remote, bytes) = read_call(&mut stream);
    assert_eq!(remote.channel, keld_ipc::channel_table::DIALOG.id());
    assert_eq!(&bytes[..2], &[0, 4]);
    write_call_error(
        &mut stream,
        remote.channel,
        remote.corr,
        &CallError {
            code: "KELD-IPC-006".to_owned(),
            message: "host terminal timeout".to_owned(),
        },
    )
    .expect("host sends actual terminal error");
    // If the consumer invents a Cancel for the remote ERR, this read sees
    // that extra CALL instead of the expected echo and fails.
    let after_remote = read_call_named(&mut stream, "after-remote");
    host_reply(&mut stream, after_remote, b"remote-ok");
    let (original, bytes) = read_call(&mut stream);
    assert_eq!(&bytes[..2], &[0, 5]);
    host_event(&mut stream, 0, 8); // Host progresses while Bun is parked.
    let (cancel, bytes) = read_call(&mut stream);
    assert_eq!(cancel.channel, original.channel);
    assert_ne!(cancel.corr, original.corr);
    assert_eq!(bytes, [1, 5]); // Cancel carries the original nonce.
    write_call_error(
        &mut stream,
        original.channel,
        original.corr,
        &CallError {
            code: "KELD-NATIVE-015".to_owned(),
            message: "original cancelled".to_owned(),
        },
    )
    .expect("original gets its own terminal");
    host_reply(&mut stream, cancel, &[1, 0]); // Separate Cancel ACK.
    let after_local = read_call_named(&mut stream, "after-local");
    host_reply(&mut stream, after_local, b"local-ok");
    let (async_remote, bytes) = read_call(&mut stream);
    assert_eq!(&bytes[..2], &[0, 6]);
    write_call_error(
        &mut stream,
        async_remote.channel,
        async_remote.corr,
        &CallError {
            code: "KELD-IPC-006".to_owned(),
            message: "host terminal timeout".to_owned(),
        },
    )
    .expect("host sends async terminal error");
    let after_async_remote = read_call_named(&mut stream, "async-after-remote");
    host_reply(&mut stream, after_async_remote, b"async-remote-ok");
    let (async_original, bytes) = read_call(&mut stream);
    assert_eq!(&bytes[..2], &[0, 7]);
    let (async_cancel, bytes) = read_call(&mut stream);
    assert_ne!(async_cancel.corr, async_original.corr);
    assert_eq!(bytes, [1, 7]);
    write_call_error(
        &mut stream,
        async_original.channel,
        async_original.corr,
        &CallError {
            code: "KELD-NATIVE-015".to_owned(),
            message: "async original cancelled".to_owned(),
        },
    )
    .expect("async original gets terminal");
    host_reply(&mut stream, async_cancel, &[1, 0]);
    let after_async_local = read_call_named(&mut stream, "async-after-local");
    host_reply(&mut stream, after_async_local, b"async-local-ok");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("wire-index-0", "0"),
            ("wire-index-1", "1"),
            ("wire-index-2", "2"),
            ("remote-code", "KELD-IPC-006"),
            ("after-remote", "remote-ok"),
            ("local-code", "KELD-IPC-006"),
            ("callbacks-before-return", "0"),
            ("after-local", "local-ok"),
            ("callbacks-after-return", "1"),
            ("async-remote-code", "KELD-IPC-006"),
            ("async-after-remote", "async-remote-ok"),
            ("async-local-code", "KELD-IPC-006"),
            ("async-after-local", "async-local-ok"),
            ("done", "true"),
        ],
    );
}

/// Criterion 25: a 4 MiB ring (a power of two) opens and carries a call.
#[test]
fn remote_and_local_006_have_distinct_timeout_provenance() {
    let (mut stream, role) = start("timeout-provenance");
    long_reads(&stream);
    macro_rules! next_call {
        ($name:expr) => {{
            match read_frame(&mut stream) {
                Ok((header, payload)) => {
                    assert_eq!(header.kind, FrameKind::Call);
                    assert_eq!(String::from_utf8_lossy(&payload), $name);
                    header
                }
                Err(error) => {
                    let output = role.finish();
                    panic!("waiting for {}: {error}; {}", $name, output.diagnostics());
                }
            }
        }};
    }
    for name in ["remote-async", "remote-block"] {
        let call = next_call!(name);
        write_call_error(
            &mut stream,
            call.channel,
            call.corr,
            &CallError {
                code: "KELD-IPC-006".to_owned(),
                message: "host reports a terminal timeout".to_owned(),
            },
        )
        .expect("host sends correlated terminal error");
    }
    let async_original = next_call!("local-async");
    let blocking_original = next_call!("local-block");
    // The subsequent call is sent only after both caller deadlines fired.
    let healthy = next_call!("healthy");
    for call in [async_original, blocking_original] {
        write_call_error(
            &mut stream,
            call.channel,
            call.corr,
            &CallError {
                code: "KELD-NATIVE-015".to_owned(),
                message: "abandoned original retired".to_owned(),
            },
        )
        .expect("host retires abandoned original");
    }
    host_reply(&mut stream, healthy, b"healthy-ok");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("remote-async-code", "KELD-IPC-006"),
            ("remote-async-local", "false"),
            ("remote-block-code", "KELD-IPC-006"),
            ("remote-block-local", "false"),
            ("local-async-code", "KELD-IPC-006"),
            ("local-async-local", "true"),
            ("local-block-code", "KELD-IPC-006"),
            ("local-block-local", "true"),
            ("healthy", "healthy-ok"),
            ("done", "true"),
        ],
    );
}

/// Criterion 25: a 4 MiB ring (a power of two) opens and carries a call.
#[test]
fn criterion25_four_mib_ring_opens() {
    let (mut stream, role) = start("ring-4mib");
    let call = read_call_named(&mut stream, "four-mib");
    host_reply(&mut stream, call, b"four");
    let output = role.finish();
    expect_report(&output, &[("reply", "four"), ("done", "true")]);
}

/// Criterion 25: byte counters start at `2^32 - 64`; 46-byte records straddle
/// the counter wrap intact and in order, and the blocking reply's `REPLY_AT`
/// lands past the wrap: every fact before it is applied before return, none after.
#[test]
fn criterion25_records_straddle_the_counter_wrap_in_order() {
    let (mut stream, role) = start("counter-wrap");
    let call = read_call_named(&mut stream, "wrap");
    for seq in 0..4 {
        host_event(&mut stream, seq, 30);
    }
    host_reply(&mut stream, call, b"wrapped");
    for seq in 4..8 {
        host_event(&mut stream, seq, 30);
    }
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("applied-at-return", "0,1,2,3"),
            ("reply-at-wrapped", "true"),
            ("wrap-events", "8"),
            ("wrap-in-order", "true"),
            ("payloads-intact", "true"),
            ("applied-final", "0,1,2,3,4,5,6,7"),
            ("done", "true"),
        ],
    );
}

/// Criterion 26 harness: the Worker claims the reply and skips the publish while
/// its heartbeat keeps running; main's post-claim bound throws `KELD-IPC-025`
/// before the watchdog counts `2 * window / interval` heartbeat advances. The
/// claim-first hook makes the claim precede the deadline at any round-trip speed.
fn claim_skip_publish(reply_delay: Duration) {
    let (mut stream, role) = start("claim-skip-publish");
    long_reads(&stream);
    let call = read_call_named(&mut stream, "skip");
    // Artificial host delay (load shaping), as in `claim_stall`.
    thread::sleep(reply_delay);
    host_reply(&mut stream, call, b"never-published");
    read_until_link_loss(&mut stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("call-code", "KELD-IPC-025"),
            ("call-returned", "false"),
            ("state", "25"),
            ("post-claim-branch", "1"),
            ("watchdog-advances-below-limit", "true"),
            ("done", "true"),
        ],
    );
}

/// Criterion 26: a claim without a publish is bounded.
#[test]
fn criterion26_claim_without_publish_is_bounded() {
    claim_skip_publish(Duration::ZERO);
}

/// Criterion 26 under a late round trip (2 s host delay, deadline 300 ms).
#[test]
fn criterion26_claim_without_publish_is_bounded_when_the_round_trip_is_late() {
    claim_skip_publish(Duration::from_secs(2));
}

/// Criterion 26 harness: a throw inside the claim step makes the Worker record
/// 25 itself, so main wakes on `STATE`: its post-claim branch, its liveness
/// branch and its 30 s deadline never decided the outcome (counters, no
/// duration). A late host round trip changes nothing; a Worker stall past the
/// liveness window would, by design, because that is the liveness failure.
fn claim_step_throw(reply_delay: Duration) {
    let (mut stream, role) = start("claim-throw");
    long_reads(&stream);
    let call = read_call_named(&mut stream, "claim-throw");
    // Artificial host delay (load shaping), as in `claim_stall`.
    thread::sleep(reply_delay);
    host_reply(&mut stream, call, b"claimed");
    read_until_link_loss(&mut stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("call-code", "KELD-IPC-025"),
            ("call-returned", "false"),
            ("state", "25"),
            ("post-claim-branch", "0"),
            ("deadline-cas-failed", "0"),
            ("liveness-branch", "0"),
            ("done", "true"),
        ],
    );
}

/// Criterion 26: a claim-step throw records 025 from the Worker.
#[test]
fn criterion26_claim_step_throw_records_025() {
    claim_step_throw(Duration::ZERO);
}

/// Criterion 26 throw arm under a late round trip (2 s host delay).
#[test]
fn criterion26_claim_step_throw_records_025_when_the_round_trip_is_late() {
    claim_step_throw(Duration::from_secs(2));
}

/// Criterion 27: asynchronous replies are settled on main by correlation id,
/// after the listener of an earlier EVENT; a late reply after `KELD-IPC-006`
/// changes nothing and leaves the link up.
#[test]
fn criterion27_async_replies_settle_by_correlation_after_listeners() {
    let (mut stream, role) = start("async-dispatch");
    long_reads(&stream);
    let c1 = read_call_named(&mut stream, "c1");
    let c2 = read_call_named(&mut stream, "c2");
    host_event(&mut stream, 0, 8);
    host_reply(&mut stream, c2, b"r2");
    write_call_error(
        &mut stream,
        c1.channel,
        c1.corr,
        &CallError {
            code: "KELD-GUARD001".to_owned(),
            message: "KELD-GUARD001: denied by the test host".to_owned(),
        },
    )
    .expect("host ERR");
    let late = read_call_named(&mut stream, "late");
    read_role_event(&mut stream, "send-late-reply");
    host_reply(&mut stream, late, b"late-reply");
    let probe = read_call_named(&mut stream, "probe");
    host_reply(&mut stream, probe, b"probe-reply");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("log", "event,c2:r2,c1:KELD-GUARD001"),
            ("late-code", "KELD-IPC-006"),
            ("probe", "probe-reply"),
            ("done", "true"),
        ],
    );
}

/// Criterion 27: a host echo CALL written during a park runs its handler only
/// after `callBlocking` returns; the host reads exactly one answer frame with
/// the CALL's channel and correlation id.
#[test]
fn criterion27_host_call_is_answered_after_the_park() {
    let (mut stream, role) = start("host-call-parked");
    long_reads(&stream);
    let parked = read_call_named(&mut stream, "parked");
    host_write(
        &mut stream,
        FrameKind::Call,
        ECHO_CHANNEL,
        CorrelationId(500),
        b"ping",
    );
    host_reply(&mut stream, parked, b"parked-reply");
    let (answer, payload) = read_frame(&mut stream).expect("read the handler's answer");
    assert_eq!(answer.kind, FrameKind::Reply);
    assert_eq!(
        (answer.channel, answer.corr),
        (ECHO_CHANNEL, CorrelationId(500))
    );
    assert_eq!(payload, b"answer:ping");
    let finish = read_call_named(&mut stream, "finish");
    host_reply(&mut stream, finish, b"finish-reply");
    let rest = read_until_link_loss(&mut stream);
    assert!(
        rest.iter()
            .all(|(header, _)| header.corr != CorrelationId(500)),
        "exactly one frame answers the host CALL: {rest:?}"
    );
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("handler-runs-at-return", "0"),
            ("handler-runs-after", "1"),
            ("finish", "finish-reply"),
            ("done", "true"),
        ],
    );
}

/// Criterion 27: an `echoReceiver` with no call handler set makes a host CALL
/// close the link with `KELD-IPC-005`; every pending call rejects with 022.
#[test]
fn criterion27_host_call_without_a_handler_closes_the_link() {
    let (mut stream, role) = start("host-call-no-handler");
    long_reads(&stream);
    read_call_named(&mut stream, "pending");
    host_write(
        &mut stream,
        FrameKind::Call,
        ECHO_CHANNEL,
        CorrelationId(600),
        b"ping",
    );
    let frames = read_until_link_loss(&mut stream);
    assert!(
        frames
            .iter()
            .all(|(header, _)| header.corr != CorrelationId(600)),
        "a missing handler sends no answer: {frames:?}"
    );
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("pending-code", "KELD-IPC-022"),
            ("pending-cause-005", "true"),
            ("later-code", "KELD-IPC-022"),
            ("done", "true"),
        ],
    );
}

/// Review regression (§4.1 edge A8 to A6): the host writes the REPLY and then
/// closes; a test hook holds main between its `REPLY_READY` and `STATE` loads
/// until the Worker has published and recorded the close. The real reply
/// returns and the slot is emptied, never `KELD-IPC-022`.
///
/// On Windows this holds only while the host's close keeps unread pipe data;
/// with `DisconnectNamedPipe` a busy-CPU run lost the REPLY (#1073 W2).
#[test]
fn review_reply_published_before_the_close_wins() {
    let (mut stream, role) = start("reply-then-close");
    let call = read_call_named(&mut stream, "reply-then-close");
    host_reply(&mut stream, call, b"real-reply");
    stream.shutdown_app_link().expect("host closes the link");
    drop(stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("call-returned", "true"),
            ("call-value", "real-reply"),
            ("reply-ready-after", "0"),
            ("done", "true"),
        ],
    );
}

/// Review regression (§4.6): a state applier running in a dispatch task, not
/// only in the wake drain, is refused `callBlocking` with `KELD-IPC-005` before
/// any write, so no fact is re-applied; the link stays up.
#[test]
fn review_applier_blocking_call_in_dispatch_is_refused() {
    let (mut stream, role) = start("applier-blocking-in-dispatch");
    long_reads(&stream);
    host_event(&mut stream, 0, 8);
    // The first CALL the host reads is the probe: the refused inner call wrote nothing.
    let probe = read_call_named(&mut stream, "probe");
    host_reply(&mut stream, probe, b"up");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("inner-code", "KELD-IPC-005"),
            ("inner-result", "KELD-IPC-005"),
            ("probe", "up"),
            ("done", "true"),
        ],
    );
}

/// Review regression (§4.4): an ERR whose payload is not a `CallError` closes
/// the link as a session-contract violation; the call throws 022 naming 005.
#[test]
fn review_malformed_err_closes_the_link_with_022() {
    let (mut stream, role) = start("malformed-err");
    long_reads(&stream);
    let call = read_call_named(&mut stream, "err");
    host_write(&mut stream, FrameKind::Err, call.channel, call.corr, &[]);
    read_until_link_loss(&mut stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("call-code", "KELD-IPC-022"),
            ("call-cause-005", "true"),
            ("call-returned", "false"),
            ("later-code", "KELD-IPC-022"),
            ("done", "true"),
        ],
    );
}

/// `WorkerLink.close()` records 22 on main: the pending call rejects with
/// `KELD-IPC-022`, later calls and sends throw it, and the CALL posted before
/// the close is still written, in post order, before the host observes link
/// loss. The role stays alive until the host has observed that (stdin "go").
#[test]
fn local_close_rejects_pending_calls_with_022() {
    let (mut stream, mut role) = start("local-close");
    long_reads(&stream);
    let frames = read_until_link_loss(&mut stream);
    role.release();
    assert_eq!(
        frames.len(),
        1,
        "exactly the CALL posted before the close: {frames:?}"
    );
    assert_eq!(frames[0].0.kind, FrameKind::Call);
    assert_eq!(frames[0].1, b"pending");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("pending-code", "KELD-IPC-022"),
            ("pending-returned", "false"),
            ("local-admission-before", "true"),
            ("local-admission-after", "false"),
            ("state", "22"),
            ("later-code", "KELD-IPC-022"),
            ("send-after-close", "KELD-IPC-022"),
            ("done", "true"),
        ],
    );
}

/// §4.6 expiry rule: a `call()` answered while main is parked keeps that reply
/// even when its overdue deadline timer runs before the dispatch task (a hook
/// withholds the dispatch). Failed first, reporting 006, at `17a480bc`.
#[test]
fn expiry_during_park_keeps_a_retained_reply() {
    let (mut stream, role) = start("expiry-during-park");
    long_reads(&stream);
    let early = read_call_named(&mut stream, "early");
    let park = read_call_named(&mut stream, "long-park");
    host_reply(&mut stream, early, b"early-reply");
    // Load shaping, not synchronization: keep the park longer than the async
    // call's 200 ms deadline. The role asserts that precondition itself.
    thread::sleep(Duration::from_millis(600));
    host_reply(&mut stream, park, b"park-reply");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("park-outlasted-deadline", "true"),
            ("early-returned", "true"),
            ("early-value", "early-reply"),
            ("done", "true"),
        ],
    );
}

/// The claim-first hold is bounded: the Worker exits abruptly before any claim
/// (the host never answers), and the parked call still ends in `KELD-IPC-025`
/// through main's liveness branch instead of hanging inside the hold.
#[test]
fn claim_first_hold_ends_in_025_when_the_worker_dies_before_its_claim() {
    let (mut stream, role) = start("claim-first-worker-dies");
    long_reads(&stream);
    read_call_named(&mut stream, "dies-before-claim");
    read_until_link_loss(&mut stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("call-code", "KELD-IPC-025"),
            ("call-returned", "false"),
            ("claimed", "0"),
            ("liveness-branch", "1"),
            ("done", "true"),
        ],
    );
}

/// §4.6: a `call()` still unanswered when the link ends rejects with the code
/// `STATE` records (022 here), not `KELD-IPC-006`, even when its overdue
/// deadline timer runs before the dispatch task (a hook withholds the dispatch).
#[test]
fn expiry_after_the_link_ended_rejects_with_the_recorded_code() {
    let (mut stream, role) = start("expiry-after-close");
    long_reads(&stream);
    read_call_named(&mut stream, "early");
    read_call_named(&mut stream, "long-park");
    // Load shaping, not synchronization: keep the park past the async call's
    // 200 ms deadline before the host closes without answering either call.
    thread::sleep(Duration::from_millis(600));
    stream.shutdown_app_link().expect("host closes the link");
    drop(stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("park-code", "KELD-IPC-022"),
            ("early-code", "KELD-IPC-022"),
            ("early-returned", "false"),
            ("done", "true"),
        ],
    );
}

/// GH1149 Source consumer regressions reuse the actual authenticated writer and
/// role owner above. This fixture adds no Host registry or native implementation.
fn source_replay(scenario: &str) -> (BootstrapStream, Role, keld_ipc::window::WindowRef) {
    use keld_ipc::codec::{decode, encode};
    use keld_ipc::lifecycle::{LifecycleEvent, LifecycleRequest, LifecycleResponse};
    use keld_ipc::window::{Rect, WindowEvent, WindowGeneration, WindowId, WindowRef, WindowState};
    let (mut stream, role) = start(scenario);
    long_reads(&stream);
    let (subscribe, bytes) = read_call(&mut stream);
    assert_eq!(subscribe.channel, LIFECYCLE_CHANNEL);
    assert_eq!(
        decode::<LifecycleRequest>(&bytes).expect("Subscribe codec"),
        LifecycleRequest::Subscribe {
            channel: keld_ipc::channel_table::WINDOW.wire_id()
        }
    );
    let window = WindowRef {
        id: WindowId(7),
        incarnation: WindowGeneration(300),
    };
    for pair in [
        window,
        WindowRef {
            id: WindowId(8),
            incarnation: WindowGeneration(301),
        },
    ] {
        let fact = WindowEvent::Created {
            window: pair,
            state: WindowState {
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 640,
                    height: 480,
                },
                focused: false,
                maximized: false,
                full_screen: false,
            },
            pending_close: Some(300),
        };
        host_write(
            &mut stream,
            FrameKind::Event,
            keld_ipc::channel_table::WINDOW.id(),
            CorrelationId(0),
            &encode(&fact).expect("Created codec"),
        );
    }
    host_write(
        &mut stream,
        FrameKind::Event,
        LIFECYCLE_CHANNEL,
        CorrelationId(0),
        &encode(&LifecycleEvent::Ready).expect("Ready codec"),
    );
    host_reply(
        &mut stream,
        subscribe,
        &encode(&LifecycleResponse::Subscribed).expect("Subscribed codec"),
    );
    (stream, role, window)
}

/// GH-528 AC1: real Windows KIPC named-pipe authentication, one role,
/// one correlated original Window CALL and a HOST-WRITTEN actual reply after
/// the five-second generic waiter would already have expired. This exercises
/// `WorkerLink`'s real blocking transport, not a mocked `LifecycleLink` method.
/// The host intentionally does NOT create an HWND or qualify a real graph:
/// those independent duties belong to the native application acceptance.
#[cfg(windows)]
fn gh528_authenticated_delayed_original_create(mode: &str, original: bool) {
    use keld_ipc::codec::{decode, encode};
    use keld_ipc::window::{WindowRequest, WindowResponse};
    let (mut stream, mut role, original_window) = source_replay(mode);
    let (call, payload) = read_call(&mut stream);
    assert_eq!(call.channel, keld_ipc::channel_table::WINDOW.id());
    assert_ne!(
        call.corr,
        CorrelationId(0),
        "original CALL has a real correlation"
    );
    let request = decode::<WindowRequest>(&payload).expect("actual authenticated Window request");
    if original {
        assert!(matches!(
            request,
            WindowRequest::CreateWithPreload {
                width: 640,
                height: 480,
                x: None,
                y: None,
                ref preload_absolute,
                ref additional_arguments,
            } if preload_absolute == "C:/original/verified/preload.cjs"
                && additional_arguments.is_empty()
        ));
    } else {
        assert!(matches!(
            request,
            WindowRequest::Create {
                width: 640,
                height: 480,
                x: None,
                y: None,
            }
        ));
    }

    // The real Bun Worker has sent the authenticated CALL. The host keeps
    // that exact corr pending beyond 5 seconds; no synthetic reply, clock
    // adjustment, replacement socket or extra auth role enters. The fixed
    // test hold itself is load generation, not a scheduling/retry authority.
    let held_from = Instant::now();
    thread::sleep(Duration::from_millis(5_800));
    let measured = held_from.elapsed();
    assert!(
        measured > Duration::from_secs(5),
        "host hold missed AC1 cutoff"
    );

    if original {
        assert!(
            role.child
                .as_mut()
                .expect("same live role")
                .try_wait()
                .expect("check role alive during host hold")
                .is_none(),
            "a 5-second timeout retired the authenticated original Create before its real REPLY",
        );
        host_reply(
            &mut stream,
            call,
            &encode(&WindowResponse::Created {
                window: original_window,
            })
            .expect("original WindowResponse codec"),
        );
    }
    let output = role.finish();
    assert!(output.status.success(), "{}", output.diagnostics());
    expect_report(
        &output,
        if original {
            &[
                ("authenticated-original-create-call", "entered"),
                ("after-five-second-held-reply", "Created"),
                ("done", "true"),
            ]
        } else {
            &[
                ("authenticated-original-create-call", "entered"),
                ("generic-five-second-timeout", "true"),
                ("done", "true"),
            ]
        },
    );
}

#[cfg(windows)]
#[test]
fn gh528_windows_original_blocking_create_accepts_authenticated_reply_after_five_seconds() {
    gh528_authenticated_delayed_original_create("source-delayed-original-create", true);
}

#[cfg(windows)]
#[test]
fn gh528_other_window_blocking_create_keeps_generic_five_second_timeout() {
    gh528_authenticated_delayed_original_create("source-delayed-generic-create", false);
}

#[test]
fn source_close_before_deferred_dispatch_drains_before_end() {
    use keld_ipc::codec::{decode, encode};
    use keld_ipc::window::{WindowEvent, WindowRequest, WindowResponse};
    let (mut stream, role, window) = source_replay("source-close-drain");
    let (call, bytes) = read_call(&mut stream);
    assert_eq!(call.channel, keld_ipc::channel_table::WINDOW.id());
    assert_eq!(
        decode::<WindowRequest>(&bytes).expect("Destroy codec"),
        WindowRequest::Destroy { window }
    );
    host_write(
        &mut stream,
        FrameKind::Event,
        keld_ipc::channel_table::WINDOW.id(),
        CorrelationId(0),
        &encode(&WindowEvent::Destroyed { window }).expect("Destroyed codec"),
    );
    host_reply(
        &mut stream,
        call,
        &encode(&WindowResponse::Destroyed).expect("reply codec"),
    );
    assert!(
        read_until_link_loss(&mut stream).is_empty(),
        "close admits no more calls"
    );
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("order", "Created:7,Created:8,return,Destroyed:7,end"),
            ("ordinary-callback-root", "true"),
            ("callback-throws", "0"),
            ("done", "true"),
        ],
    );
}

#[test]
fn source_nested_destroy_keeps_each_terminal_until_its_own_throwing_dispatch() {
    use keld_ipc::codec::{decode, encode};
    use keld_ipc::window::{WindowEvent, WindowRequest, WindowResponse};
    let (mut stream, role, _) = source_replay("source-nested-destroy");
    for expected in [7, 8] {
        let (call, bytes) = read_call(&mut stream);
        assert_eq!(call.channel, keld_ipc::channel_table::WINDOW.id());
        let WindowRequest::Destroy { window } = decode(&bytes).expect("Destroy codec") else {
            panic!("expected Destroy");
        };
        assert_eq!(window.id.0, expected);
        host_write(
            &mut stream,
            FrameKind::Event,
            keld_ipc::channel_table::WINDOW.id(),
            CorrelationId(0),
            &encode(&WindowEvent::Destroyed { window }).expect("Destroyed codec"),
        );
        host_reply(
            &mut stream,
            call,
            &encode(&WindowResponse::Destroyed).expect("reply codec"),
        );
    }
    let after = read_until_link_loss(&mut stream);
    assert!(
        after.is_empty(),
        "nested terminal dispatch admits no further role calls: {after:?}"
    );
    let output = role.finish();
    expect_report(
        &output,
        &[
            (
                "order",
                "Created:7,Created:8,return,Destroyed:7,Destroyed:8,end",
            ),
            ("ordinary-callback-root", "true"),
            ("callback-throws", "1"),
            ("done", "true"),
        ],
    );
}

#[test]
fn source_earlier_reply_applied_survives_later_bad_fact_in_fenced_drain() {
    use keld_ipc::codec::{decode, encode};
    use keld_ipc::window::{CloseVerdict, WindowEvent, WindowRequest, WindowResponse};
    let (mut stream, role, window) = source_replay("source-earlier-answer");
    let (answer, bytes) = read_call(&mut stream);
    assert_eq!(answer.channel, keld_ipc::channel_table::WINDOW.id());
    assert_eq!(
        decode::<WindowRequest>(&bytes).expect("CloseReply codec"),
        WindowRequest::CloseReply {
            window,
            close_seq: 300,
            verdict: CloseVerdict::Veto
        }
    );
    let (fence, bytes) = read_call(&mut stream);
    assert_eq!(fence.channel, keld_ipc::channel_table::WINDOW.id());
    assert_eq!(
        decode::<WindowRequest>(&bytes).expect("fence codec"),
        WindowRequest::SetMaximized {
            window,
            maximized: true
        }
    );
    host_reply(
        &mut stream,
        answer,
        &encode(&WindowResponse::ReplyApplied).expect("ReplyApplied codec"),
    );
    host_write(
        &mut stream,
        FrameKind::Event,
        keld_ipc::channel_table::WINDOW.id(),
        CorrelationId(0),
        &encode(&WindowEvent::Focus {
            window,
            focused: true,
        })
        .expect("Focus codec"),
    );
    let mut wrong = window;
    wrong.incarnation.0 += 1;
    host_write(
        &mut stream,
        FrameKind::Event,
        keld_ipc::channel_table::WINDOW.id(),
        CorrelationId(0),
        &encode(&WindowEvent::Focus {
            window: wrong,
            focused: false,
        })
        .expect("bad-pair codec"),
    );
    host_reply(
        &mut stream,
        fence,
        &encode(&WindowResponse::Accepted).expect("fence reply codec"),
    );
    read_until_link_loss(&mut stream);
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("answer", "ReplyApplied"),
            ("facts", "Created,Created,Focus"),
            ("sticky-source", "KELD-IPC-005"),
            ("done", "true"),
        ],
    );
}

#[test]
fn compat_two_data_cannot_occupy_the_same_role_share() {
    let (mut stream, role) = start("compat-two-data");
    long_reads(&stream);
    let call = read_call_named(&mut stream, "compat-two-data");
    // Independent literal from GH540 §4.7: valid RendererMessage(1,2,3,...).
    let first = [
        0, 1, 2, 3, 9, b'f', b'i', b'l', b'e', b':', b'/', b'/', b'/', b'a', 4, b'n', b'u', b'l',
        b'l', 1, b'x', 3, 0, 1, 255,
    ];
    let mut second = first;
    second[3] = 4;
    let channel = keld_ipc::channel_table::COMPAT_CONTROL.id();
    host_write(
        &mut stream,
        FrameKind::Event,
        channel,
        CorrelationId(0),
        &first,
    );
    host_write(
        &mut stream,
        FrameKind::Event,
        channel,
        CorrelationId(0),
        &second,
    );
    // Existing buggy Worker accepts both and resolves this call; a correct one
    // retires before the reply can turn the over-credit admission into success.
    let _ = write_frame(
        &mut stream,
        FrameKind::Reply,
        0,
        call.channel,
        call.corr,
        b"unexpected",
    );
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("compat-credit-code", "KELD-IPC-026"),
            ("compat-credit-returned", "false"),
            ("compat-delivered", "1"),
        ],
    );
}

#[test]
fn compat_data_and_four_retirements_share_one_fifo() {
    let (mut stream, role) = start("compat-mixed");
    long_reads(&stream);
    let call = read_call_named(&mut stream, "compat-mixed");
    let channel = keld_ipc::channel_table::COMPAT_CONTROL.id();
    let data = [
        0, 1, 2, 3, 9, b'f', b'i', b'l', b'e', b':', b'/', b'/', b'/', b'a', 4, b'n', b'u', b'l',
        b'l', 1, b'x', 3, 0, 1, 255,
    ];
    host_write(
        &mut stream,
        FrameKind::Event,
        channel,
        CorrelationId(0),
        &data,
    );
    for view in 1..=4 {
        host_write(
            &mut stream,
            FrameKind::Event,
            channel,
            CorrelationId(0),
            &[1, view, 1],
        );
    }
    host_reply(&mut stream, call, b"ok");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("compat-control-reply", "ok"),
            ("compat-variants", "0,1,1,1,1"),
        ],
    );
}

#[test]
fn compat_fifth_control_cannot_exceed_role_share() {
    let (mut stream, role) = start("compat-controls");
    long_reads(&stream);
    let call = read_call_named(&mut stream, "compat-controls");
    let channel = keld_ipc::channel_table::COMPAT_CONTROL.id();
    for view in 1..=5 {
        host_write(
            &mut stream,
            FrameKind::Event,
            channel,
            CorrelationId(0),
            &[1, view, 1],
        );
    }
    let _ = write_frame(
        &mut stream,
        FrameKind::Reply,
        0,
        call.channel,
        call.corr,
        b"unexpected",
    );
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("compat-control-code", "KELD-IPC-026"),
            ("compat-control-returned", "false"),
            ("compat-variants", "1,1,1,1"),
        ],
    );
}

fn compat_half_release(scenario: &str) {
    let (mut stream, role) = start(scenario);
    long_reads(&stream);
    let call = read_call_named(&mut stream, "compat-half-start");
    let channel = keld_ipc::channel_table::COMPAT_CONTROL.id();
    let data = [
        0, 1, 2, 3, 9, b'f', b'i', b'l', b'e', b':', b'/', b'/', b'/', b'a', 4, b'n', b'u', b'l',
        b'l', 1, b'x', 3, 0, 1, 255,
    ];
    host_write(
        &mut stream,
        FrameKind::Event,
        channel,
        CorrelationId(0),
        &data,
    );
    host_reply(&mut stream, call, b"ok");
    let next = read_call_named(&mut stream, "compat-half-next");
    host_write(
        &mut stream,
        FrameKind::Event,
        channel,
        CorrelationId(0),
        &data,
    );
    let _ = write_frame(
        &mut stream,
        FrameKind::Reply,
        0,
        next.channel,
        next.corr,
        b"unexpected",
    );
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("compat-first", "ok"),
            ("compat-half-code", "KELD-IPC-026"),
            ("compat-half-returned", "false"),
            ("compat-delivered", "1"),
        ],
    );
}

#[test]
fn compat_byte_release_alone_cannot_return_physical_credit_across_wrap() {
    compat_half_release("compat-half-bytes");
}

#[test]
fn compat_record_release_alone_cannot_return_physical_credit_across_wrap() {
    compat_half_release("compat-half-records");
}

#[test]
fn compat_wrong_reply_operation_cannot_consume_the_pending_call() {
    let (mut stream, role) = start("compat-wrong-operation");
    long_reads(&stream);
    let (call, request) = read_call(&mut stream);
    assert_eq!(request, [2, 1, 2, 3, 0]);
    // The SDK retains the codec cause of this well-formed wrong response variant.
    // The link must still terminate with IPC-022; the later valid reply cannot settle the call.
    host_reply(&mut stream, call, &[0, 0]); // Deliver::Consumed cannot answer ReleaseConsumed.
    let _ = write_frame(
        &mut stream,
        FrameKind::Reply,
        0,
        call.channel,
        call.corr,
        &[1],
    );
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("compat-operation-code", "KELD-IPC-022"),
            ("compat-operation-returned", "false"),
            ("compat-operation-cause-003", "true"),
        ],
    );
}

#[test]
fn compat_malformed_event_never_reaches_a_raw_listener_without_an_applier() {
    let (mut stream, role) = start("compat-malformed");
    long_reads(&stream);
    let call = read_call_named(&mut stream, "compat-malformed");
    host_write(
        &mut stream,
        FrameKind::Event,
        keld_ipc::channel_table::COMPAT_CONTROL.id(),
        CorrelationId(0),
        &[1, 0, 2],
    );
    let _ = write_frame(
        &mut stream,
        FrameKind::Reply,
        0,
        call.channel,
        call.corr,
        b"unexpected",
    );
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("compat-malformed-code", "KELD-IPC-022"),
            ("compat-malformed-returned", "false"),
            ("compat-delivered", "0"),
        ],
    );
}

#[test]
fn compat_selected_reader_preserves_an_ordinary_sixteen_mib_frame() {
    let (mut stream, role) = start("compat-ordinary-max");
    long_reads(&stream);
    let call = read_call_named(&mut stream, "compat-ordinary-max");
    let body = vec![0x5a; 16_777_216];
    host_write(
        &mut stream,
        FrameKind::Event,
        keld_ipc::channel_table::WINDOW.id(),
        CorrelationId(0),
        &body,
    );
    host_reply(&mut stream, call, b"ok");
    let output = role.finish();
    expect_report(
        &output,
        &[
            ("ordinary-reply", "ok"),
            ("ordinary-bytes", "16777216"),
            ("ordinary-first", "90"),
            ("ordinary-last", "90"),
            ("ordinary-delivered", "1"),
        ],
    );
}
