use std::io::BufRead;
use std::io::BufReader;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixListener;
use std::os::unix::net::UnixStream;
use std::process::Child;
use std::process::Output;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use crate::support::original_child_custody::disposition_of_original_child;

pub(crate) fn accept_before(listener: &UnixListener, deadline: Instant) -> UnixStream {
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream
                    .set_nonblocking(false)
                    .expect("normalize accepted fixture control");
                return stream;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(
                    Instant::now() < deadline,
                    "Bun did not connect the fixture control"
                );
                thread::yield_now();
            }
            Err(error) => panic!("accept fixture control: {error}"),
        }
    }
}

pub(crate) fn read_control_line(reader: &mut BufReader<UnixStream>) -> String {
    let mut line = String::new();
    let read = reader.read_line(&mut line).expect("read control line");
    assert_ne!(read, 0, "control EOF before observation");
    line.trim_end().to_owned()
}

pub(crate) fn wait_child_output(child: Child, timeout: Duration) -> Output {
    wait_child_output_observing(child, timeout, || {})
}

pub(crate) fn wait_child_output_observing(
    child: Child,
    timeout: Duration,
    mut observe: impl FnMut(),
) -> Output {
    // Install custody before pipe setup or callbacks can fail. Rust's Child
    // alone does not kill/reap on Drop.
    let mut child = ReapOnDrop(Some(child));
    let mut stdout = PipeCapture::new(child.0.as_mut().expect("original Child").stdout.take());
    let mut stderr = PipeCapture::new(child.0.as_mut().expect("original Child").stderr.take());
    let deadline = Instant::now() + timeout;
    let mut status = None;
    loop {
        // Bound work per stream so continuous output cannot starve observation
        // or the deadline. No reader thread can outlive this wait on unwind.
        stdout.read_once();
        stderr.read_once();
        if status.is_none() {
            status = child
                .0
                .as_mut()
                .expect("original Child")
                .try_wait()
                .expect("inspect child exit");
        }
        if let Some(status) = status
            && stdout.pipe.is_none()
            && stderr.pipe.is_none()
        {
            return Output {
                status,
                stdout: stdout.bytes,
                stderr: stderr.bytes,
            };
        }
        if status.is_none() {
            observe();
        }
        assert!(
            Instant::now() < deadline,
            "child exceeded exit/output deadline (status={status:?}, stdout_bytes={}, stderr_bytes={}, stderr_markers={:?})",
            stdout.bytes.len(),
            stderr.bytes.len(),
            redacted_stderr_markers(&stderr.bytes),
        );
        thread::yield_now();
    }
}

/// Reveal only fixed marker names on failure. Raw host stderr may contain
/// temporary file paths or runtime bootstrap details; never print its body.
fn redacted_stderr_markers(stderr: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(stderr)
        .lines()
        .take(24)
        .map(|line| {
            // This one opt-in WK marker accepts only fixed, source-enumerated
            // stage labels. Never forward an untrusted remainder of the line.
            if let Some(stage) = line.strip_prefix("KELD_KEL89_WV_TAIL_STAGE stage=") {
                return match stage {
                    "wake_bridge_quit_received"
                    | "terminal_intent_seen"
                    | "loop_returned"
                    | "main_owner_drained"
                    | "main_owner_unproved"
                    | "wake_bridges_joined"
                    | "profile_shutdown_returned" => format!("wv_text_{stage}"),
                    _ => String::from("[redacted]"),
                };
            }
            line.split_whitespace()
                .next()
                .filter(|word| {
                    matches!(
                        *word,
                        "KELD_KEL142_BIND"
                            | "KELD_KEL140_PUBLIC_APP_COMPONENT"
                            | "KELD_KEL140_APP_RESULT_HTTP_OK"
                            | "KELD_KEL140_QUIT_HTTP_HEADERS_OK"
                            | "KELD_KEL140_QUIT_HTTP_BODY_OK"
                            | "KELD_KEL140_PUBLIC_QUIT_REQUEST"
                            | "KELD_KEL140_PUBLIC_FS_RETIRED"
                    )
                })
                .unwrap_or("[redacted]")
                .to_owned()
        })
        .collect()
}

#[test]
fn bounded_wk_tail_text_does_not_expose_forged_stage_or_private_suffix() {
    let stages = redacted_stderr_markers(
        b"KELD_KEL89_WV_TAIL_STAGE stage=wake_bridge_quit_received\nKELD_KEL89_WV_TAIL_STAGE stage=wake_bridge_quit_received secret=/private\nKELD_KEL89_WV_TAIL_STAGE stage=forged_private_token\n",
    );
    assert_eq!(
        stages,
        [
            "wv_text_wake_bridge_quit_received",
            "[redacted]",
            "[redacted]"
        ]
    );
}

#[test]
fn bounded_child_timeout_stderr_diagnostics_do_not_echo_untrusted_fields() {
    let markers = redacted_stderr_markers(
        b"KELD_KEL140_PUBLIC_QUIT_REQUEST calls=0 secret=value\nuntrusted /tmp/secret-material\nKELD_KEL142_BIND nonce=private\nKELD_KEL140_APP_RESULT_HTTP_OK path=secret\nKELD_KEL140_QUIT_HTTP_HEADERS_OK token=secret\nKELD_KEL140_QUIT_HTTP_BODY_OK body=private\nKELD_KEL140_QUIT_HTTP_BODY_OK_FORGED secret\nKELD_KEL_BROKEN/path should-not-print\nKELD_KELSECRET_ABC123PRIVATE\n",
    );
    assert_eq!(
        markers,
        [
            "KELD_KEL140_PUBLIC_QUIT_REQUEST",
            "[redacted]",
            "KELD_KEL142_BIND",
            "KELD_KEL140_APP_RESULT_HTTP_OK",
            "KELD_KEL140_QUIT_HTTP_HEADERS_OK",
            "KELD_KEL140_QUIT_HTTP_BODY_OK",
            "[redacted]",
            "[redacted]",
            "[redacted]"
        ]
    );
}

// The exact Child remains owned through panic/unwind. Once it is terminal,
// its wait is already cached by the capture loop. A live or uncertain Child
// transfers to the existing process-local custodian without a blocking Drop.
struct ReapOnDrop(Option<Child>);

impl Drop for ReapOnDrop {
    fn drop(&mut self) {
        let _ = disposition_of_original_child(&mut self.0);
    }
}

#[test]
fn capture_deadline_retires_original_native_child_without_blocking_unwind() {
    use crate::support::process::ProcessExitObserver;
    use std::os::unix::process::ExitStatusExt as _;
    use std::process::{Command, Stdio};

    // This native child is finite even under a deliberately broken Drop
    // mutation. The parent never uses its reported PID as signal authority.
    let original = Command::new("/bin/sleep")
        .arg("4")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("own finite native capture child");
    let mut kernel_exit = ProcessExitObserver::try_arm(original.id())
        .expect("observe native original Child before any capture timeout");
    assert!(
        kernel_exit
            .try_poll_exit()
            .expect("live native Child")
            .is_none()
    );

    let started = Instant::now();
    let failure = std::panic::catch_unwind(|| {
        wait_child_output_observing(original, Duration::from_millis(30), || {})
    })
    .expect_err("the real capture deadline must fail");
    let error = failure
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| failure.downcast_ref::<&str>().copied())
        .expect("capture must report a textual timeout");
    assert!(
        error.contains("child exceeded exit/output deadline"),
        "capture reported a different panic: {error}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "capture unwind may not block on the original Child's kill/wait"
    );

    // An independent Darwin NOTE_EXITSTATUS verifies that the original
    // process was actually signaled. A no-op Drop mutant leaves the native
    // child alive until its finite natural expiry and cannot report SIGKILL.
    let deadline = Instant::now() + Duration::from_secs(2);
    let exit = loop {
        match kernel_exit.try_poll_exit() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::yield_now(),
            Ok(None) => panic!("capture panic failed to retire original native Child"),
            Err(error) => panic!("native original exit observation failed: {error}"),
        }
    };
    assert_eq!(
        exit.signal(),
        Some(9),
        "custodian must kill the original native child after capture timeout"
    );
    let healthy = Command::new("/usr/bin/true")
        .status()
        .expect("healthy independent child after capture failure");
    assert!(
        healthy.success(),
        "capture failure left native test process unusable"
    );
}

struct PipeCapture<P> {
    pipe: Option<P>,
    bytes: Vec<u8>,
}

unsafe extern "C" {
    fn fcntl(fd: std::ffi::c_int, command: std::ffi::c_int, ...) -> std::ffi::c_int;
}

impl<P: Read + AsRawFd> PipeCapture<P> {
    fn new(pipe: Option<P>) -> Self {
        if let Some(pipe) = &pipe {
            // Darwin SDK sys/fcntl.h: retain every existing status flag while
            // enabling nonblocking reads for bounded fixture cleanup.
            const F_GETFL: std::ffi::c_int = 3;
            const F_SETFL: std::ffi::c_int = 4;
            const O_NONBLOCK: std::ffi::c_int = 4;
            // SAFETY: pipe owns this live descriptor for the entire borrow;
            // F_GETFL has no variadic argument and transfers no ownership.
            let flags = unsafe { fcntl(pipe.as_raw_fd(), F_GETFL) };
            assert!(
                flags >= 0,
                "read capture flags: {}",
                std::io::Error::last_os_error()
            );
            // SAFETY: same owned descriptor, integer F_SETFL argument from its
            // flags plus Darwin O_NONBLOCK. No pointers or lifetime extension.
            let result = unsafe { fcntl(pipe.as_raw_fd(), F_SETFL, flags | O_NONBLOCK) };
            assert_eq!(
                result,
                0,
                "nonblocking capture: {}",
                std::io::Error::last_os_error()
            );
        }
        Self {
            pipe,
            bytes: Vec::new(),
        }
    }

    fn read_once(&mut self) {
        let Some(pipe) = &mut self.pipe else { return };
        let mut buffer = [0; 8192];
        match pipe.read(&mut buffer) {
            Ok(0) => {
                self.pipe.take();
            }
            Ok(count) => self.bytes.extend_from_slice(&buffer[..count]),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                ) => {}
            Err(error) => panic!("drain child pipe: {error}"),
        }
    }
}

pub(crate) fn parse_pid(field: Option<&str>, line: &str) -> u32 {
    field
        .unwrap_or_else(|| panic!("missing pid: {line}"))
        .parse()
        .unwrap_or_else(|error| panic!("invalid pid ({error}): {line}"))
}
