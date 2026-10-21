//! Native wait regressions; the outer process retains emergency cleanup authority.

use crate::support::EVENT_DEADLINE;
use crate::support::PROCESS_DEADLINE;
use crate::support::control::{accept_before, wait_child_output};
use crate::support::dev_cycle::ShippingLaunchCleanup;
use crate::support::process::ProcessExitObserver;
use crate::support::process::{await_process_gone, process_exists, signal_process_group};
use crate::support::product::LiveCycle;
use std::fs;
use std::io::{BufRead, BufReader, Read, Seek, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt as _;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const HELPER: &str = "wait_capture::wait_fixture";
const MODE: &str = "KELD_WAIT_REGRESSION_MODE";

#[test]
fn live_wait_captures_both_pipe_sized_bursts() {
    run_isolated("burst");
}

#[test]
fn live_wait_timeout_reaps_before_unwinding() {
    run_isolated("timeout");
}

#[test]
fn live_wait_observer_panic_reaps_before_unwinding() {
    run_isolated("panic");
}

#[test]
fn inherited_writer_cannot_hold_capture_past_deadline() {
    run_isolated("inherited");
}

/// A completed, already reaped helper no longer pins its numeric process
/// group. Test the real native refusal against a separate group that this
/// test explicitly spawns, owns, and reaps even if an assertion fails.
#[test]
fn reaped_original_helper_cannot_signal_an_independent_native_group() {
    let original = Command::new("/usr/bin/true")
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("own original isolated helper group");
    let mut cleanup = ShippingLaunchCleanup::new(original);
    assert!(
        cleanup
            .cli
            .as_mut()
            .expect("original Child")
            .wait()
            .expect("reap original helper before negative")
            .success()
    );

    let mut outsider = NativeGroupFixture(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("own independent native negative-control group"),
    );
    let mut outsider_exit = ProcessExitObserver::try_arm(outsider.0.id())
        .expect("prearm actual outsider Child kernel exit before any attempted signal");
    assert!(
        outsider_exit
            .try_poll_exit()
            .expect("original outsider native registration")
            .is_none(),
        "independent outsider already terminal before false-authority attempt"
    );
    let mut signal_attempted = false;
    let result = signal_original_unreaped_group(&mut cleanup, |_original| {
        signal_attempted = true;
        // Only an explicit separate fixture group is ever at risk under the
        // false-acceptance mutation; no recycled/unrelated PID is signaled.
        signal_process_group("-KILL", outsider.0.id())
    });
    drop(cleanup);
    // A native NOTE_EXITSTATUS is sticky even if Child::try_wait races signal
    // delivery. Keep the original outsider Child in custody throughout the
    // bounded independent observation. Unknown observer errors fail closed.
    let observation_deadline = Instant::now() + PROCESS_DEADLINE;
    let observed_exit = loop {
        match outsider_exit.try_poll_exit() {
            Ok(Some(status)) => break Ok(Some(status)),
            Ok(None) if Instant::now() < observation_deadline => std::thread::yield_now(),
            Ok(None) => break Ok(None),
            Err(error) => break Err(error),
        }
    };
    let outsider_survived = outsider
        .0
        .try_wait()
        .expect("inspect exact native outsider Child")
        .is_none();
    // `NativeGroupFixture` retains the original Child for owned cleanup.
    drop(outsider);
    let observed_exit = observed_exit.expect("independent original kernel event read");
    assert!(!result.expect("reaped owner check"));
    assert!(
        !signal_attempted,
        "reaped numeric group became signal authority"
    );
    assert!(
        outsider_survived,
        "stale owner signaled independent native group"
    );
    assert!(
        observed_exit.is_none(),
        "false-authority mutation retired original outsider: {observed_exit:?}"
    );
}

/// A live original group must remain signalable. This control rejects a
/// broken implementation that suppresses all signals to make refusal green.
#[test]
fn unreaped_original_helper_group_remains_owned_signal_authority() {
    use std::os::unix::process::ExitStatusExt as _;

    let original = Command::new("/bin/sleep")
        .arg("30")
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("own live original group leader");
    let mut cleanup = ShippingLaunchCleanup::new(original);
    let original_pid = cleanup.cli.as_ref().expect("live original Child").id();
    assert!(
        signal_original_unreaped_group(&mut cleanup, |owner_group| {
            assert_eq!(
                owner_group, original_pid,
                "signal must derive from original Child"
            );
            signal_process_group("-KILL", owner_group)
        })
        .expect("original owned group signal")
    );
    let status = cleanup
        .cli
        .as_mut()
        .expect("retained original Child")
        .wait()
        .expect("reap original signaled group leader");
    assert_eq!(status.signal(), Some(9));
}

struct NativeGroupFixture(Child);

impl Drop for NativeGroupFixture {
    fn drop(&mut self) {
        // Only the exact owned Child can be signaled and reaped here. A
        // failed/ineffective kill cannot turn cleanup into an infinite wait.
        // Permanent kernel denial remains an explicit test failure: a test
        // process cannot guarantee future custody without another OS parent.
        let kill_result = self.0.kill();
        let deadline = Instant::now() + PROCESS_DEADLINE;
        loop {
            match self.0.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) if Instant::now() < deadline => std::thread::yield_now(),
                Ok(None) => panic!(
                    "original outsider Child did not reap within 5s; owned kill: {kill_result:?}"
                ),
                Err(error) => {
                    panic!(
                        "original outsider Child reap failed: {error}; owned kill: {kill_result:?}"
                    )
                }
            }
        }
    }
}

/// Only an original, unreaped Child created with `process_group(0)` in the
/// caller can pin its group's numeric identity. `try_wait` itself can reap;
/// a cached exit, including an exit observed in the caller's polling loop,
/// must suppress group signaling. The caller alone owns this Child and wait.
fn signal_original_unreaped_group(
    cleanup: &mut ShippingLaunchCleanup,
    signal: impl FnOnce(u32) -> std::io::Result<()>,
) -> std::io::Result<bool> {
    let original = cleanup.cli.as_mut().expect("original group-owning Child");
    if original.try_wait()?.is_some() {
        return Ok(false);
    }
    signal(original.id())?;
    Ok(true)
}

fn run_isolated(mode: &str) {
    let root = tempfile::tempdir().expect("isolated wait regression root");
    let mut stdout = tempfile::tempfile().expect("outer stdout capture");
    let mut stderr = tempfile::tempfile().expect("outer stderr capture");
    let child = Command::new(std::env::current_exe().expect("test executable"))
        .args(["--exact", HELPER, "--ignored", "--nocapture"])
        .env(MODE, mode)
        .env("KELD_WAIT_REGRESSION_ROOT", root.path())
        .stdin(Stdio::null())
        .stdout(stdout.try_clone().expect("outer stdout writer"))
        .stderr(stderr.try_clone().expect("outer stderr writer"))
        .process_group(0)
        .spawn()
        .expect("isolated wait regression child");
    let mut cleanup = ShippingLaunchCleanup::new(child);
    let deadline = Instant::now() + EVENT_DEADLINE + Duration::from_secs(5);
    let status = loop {
        if let Some(status) = cleanup
            .cli
            .as_mut()
            .expect("outer child")
            .try_wait()
            .expect("outer exit")
        {
            break Some(status);
        }
        if Instant::now() >= deadline {
            break None;
        }
        std::thread::yield_now();
    };
    // Emergency group cleanup uses only the unreaped original group-owning
    // Child. Polling above may have reaped it, so the numeric PID from spawn
    // cannot authorize another signal after a successful wait.
    let group_cleanup = signal_original_unreaped_group(&mut cleanup, |original_pid| {
        signal_process_group("-KILL", original_pid)
    });
    drop(cleanup);
    let mut diagnostics = String::new();
    for capture in [&mut stdout, &mut stderr] {
        capture.rewind().expect("rewind outer diagnostics");
        capture
            .read_to_string(&mut diagnostics)
            .expect("outer diagnostics");
    }
    assert!(
        group_cleanup.is_ok(),
        "owned group rescue failed: {group_cleanup:?}"
    );
    assert_eq!(
        fs::read(root.path().join("entered")).expect("exact helper was selected"),
        mode.as_bytes()
    );
    assert!(
        status.is_some_and(|status| status.success()),
        "{mode}: {status:?}\n{diagnostics}"
    );
    assert_eq!(
        fs::read(root.path().join("passed")).expect("child completed independent oracles"),
        b"passed"
    );
}

#[test]
#[ignore = "private subprocess endpoint of bounded native wait regressions"]
fn wait_fixture() {
    let mode = std::env::var(MODE).expect("explicit wait regression mode");
    let root =
        PathBuf::from(std::env::var_os("KELD_WAIT_REGRESSION_ROOT").expect("regression root"));
    fs::write(root.join("entered"), &mode).expect("exact helper selection witness");
    match mode.as_str() {
        "burst" => burst(),
        "timeout" | "panic" => failed_wait(&mode),
        "inherited" => inherited_writer(),
        _ => panic!("unknown wait regression mode: {mode}"),
    }
    // Every failure path must leave the same wait usable by a healthy child.
    let output = live_cycle(
        Command::new("/usr/bin/printf")
            .arg("FOLLOWUP")
            .stdout(Stdio::piped())
            .spawn()
            .expect("follow-up child"),
    )
    .wait_host();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"FOLLOWUP");
    assert_eq!(output.stderr, [] as [u8; 0]);
    fs::write(root.join("passed"), b"passed").expect("completed regression witness");
}

fn live_cycle(mut child: Child) -> LiveCycle {
    let (reader, writer) = UnixStream::pair().expect("unused live-cycle controls");
    LiveCycle {
        host_pid: child.id(),
        dev_lease_writer: child.stdin.take(),
        host: Some(child),
        guardian_pid: 0,
        bun_pid: 0,
        descendant_pid: 0,
        session_dir: PathBuf::new(),
        control_reader: BufReader::new(reader),
        control_writer: writer,
        beacon: None,
        presentation: None,
        group_gone: true,
    }
}

fn burst() {
    let child = Command::new("/usr/bin/python3")
        .args(["-c", "import os\nfor fd, byte in [(1,b'A'),(2,b'B')]:\n data=byte*1048576\n while data:\n  data=data[os.write(fd,data):]\n"])
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("finite burst child");
    let output = live_cycle(child).wait_host();
    assert!(output.status.success(), "{output:?}");
    // Literal external contract: neither expectation derives from capture buffers.
    assert_eq!(output.stdout.len(), 1_048_576);
    assert!(output.stdout.iter().all(|byte| *byte == b'A'));
    assert_eq!(output.stderr.len(), 1_048_576);
    assert!(output.stderr.iter().all(|byte| *byte == b'B'));
}

fn failed_wait(mode: &str) {
    let child = Command::new("/bin/cat")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("blocked live subject");
    let mut cycle = live_cycle(child);
    let pid = cycle.host_pid;
    assert!(process_exists(pid), "subject starts live");
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        cycle.wait_host_observing(|| {
            assert!(mode != "panic", "KEL272_OBSERVER_PANIC");
        })
    }));
    assert!(failure.is_err(), "wait must reject {mode}");
    // Observe before dropping LiveCycle or invoking the outer emergency owner.
    assert!(
        !process_exists(pid),
        "wait failure escaped with live or unreaped subject {pid}"
    );
    let failure = failure.expect_err("wait failure");
    let message = panic_message(&failure);
    if mode == "panic" {
        assert_eq!(message, "KEL272_OBSERVER_PANIC");
    } else {
        assert!(
            message.contains("child exceeded exit/output deadline"),
            "{message}"
        );
    }
}

fn inherited_writer() {
    const PROGRAM: &str = r"
import os, socket, sys
control = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
control.connect(sys.argv[1])
pid = os.fork()
if pid:
    os._exit(0)
control.sendall((str(os.getpid()) + '\n').encode())
assert control.recv(1) == b'R'
os._exit(0)
";
    let root = tempfile::tempdir().expect("inherited writer control root");
    let path = root.path().join("writer.sock");
    let listener = UnixListener::bind(&path).expect("writer control listener");
    listener
        .set_nonblocking(true)
        .expect("bounded writer accept");
    let child = Command::new("/usr/bin/python3")
        .args(["-c", PROGRAM])
        .arg(&path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("inherited writer subject");
    let pid = child.id();
    let control = accept_before(&listener, Instant::now() + EVENT_DEADLINE);
    control
        .set_read_timeout(Some(EVENT_DEADLINE))
        .expect("writer control deadline");
    let mut control = BufReader::new(control);
    let mut line = String::new();
    control.read_line(&mut line).expect("writer PID witness");
    let writer_pid = line.trim().parse().expect("writer PID");
    let failure = std::panic::catch_unwind(|| wait_child_output(child, Duration::from_millis(100)));
    let failure = failure.expect_err("direct exit is not inherited-writer EOF");
    assert!(panic_message(&failure).contains("child exceeded exit/output deadline"));
    assert!(
        !process_exists(pid),
        "direct subject must already be reaped"
    );
    assert!(
        process_exists(writer_pid),
        "writer stays independently live until release"
    );
    control
        .get_mut()
        .write_all(b"R")
        .expect("release inherited writer");
    await_process_gone(writer_pid);
}

fn panic_message(value: &Box<dyn std::any::Any + Send>) -> &str {
    value
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| value.downcast_ref::<&str>().copied())
        .expect("text wait failure")
}
