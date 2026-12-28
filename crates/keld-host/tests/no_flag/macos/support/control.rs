use crate::support::process::{ProcessExitObserver, resume_owned_child};
use std::io::BufRead;
use std::io::BufReader;
use std::io::Read;
use std::io::Write as _;
use std::net::TcpListener;
use std::net::TcpStream;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixListener;
use std::os::unix::net::UnixStream;
use std::process::Child;
use std::process::ExitStatus;
use std::process::Output;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use std::time::Instant;

/// A fixture listener whose peers are accepted by polling a NONBLOCKING
/// socket. Every single-peer no-flag macOS fixture accept (observer TCP,
/// control and recovery-generation Unix sockets) goes through
/// [`try_accept_before_observing`]: a completed client `connect` does not mean
/// the server side is already dequeued, so a single immediate `accept` may
/// return `WouldBlock` (Darwin errno 35).
pub(crate) trait FixtureListener {
    type Stream;

    /// One native `accept`, with no flag changes.
    fn accept_stream(&self) -> std::io::Result<Self::Stream>;

    /// BSD `accept` inherits the listener's `O_NONBLOCK`; fixture readers
    /// rely on blocking reads with their own read deadline.
    fn normalize_blocking(stream: &Self::Stream) -> std::io::Result<()>;
}

impl FixtureListener for UnixListener {
    type Stream = UnixStream;

    fn accept_stream(&self) -> std::io::Result<UnixStream> {
        self.accept().map(|(stream, _)| stream)
    }

    fn normalize_blocking(stream: &UnixStream) -> std::io::Result<()> {
        stream.set_nonblocking(false)
    }
}

impl FixtureListener for TcpListener {
    type Stream = TcpStream;

    fn accept_stream(&self) -> std::io::Result<TcpStream> {
        self.accept().map(|(stream, _)| stream)
    }

    fn normalize_blocking(stream: &TcpStream) -> std::io::Result<()> {
        stream.set_nonblocking(false)
    }
}

/// Why [`try_accept_before_observing`] produced no peer.
#[derive(Debug)]
pub(crate) enum AcceptFailure {
    /// The original deadline passed before an accept attempt could start.
    Deadline,
    /// `accept` failed with something other than an empty queue.
    Accept(std::io::Error),
    /// The accepted stream could not be returned to blocking mode.
    Normalize(std::io::Error),
}

pub(crate) fn accept_before<L: FixtureListener>(listener: &L, deadline: Instant) -> L::Stream {
    accept_before_observing(listener, deadline, || {})
}

/// Panicking form of [`try_accept_before_observing`] for test bodies.
pub(crate) fn accept_before_observing<L: FixtureListener>(
    listener: &L,
    deadline: Instant,
    on_empty: impl FnMut(),
) -> L::Stream {
    match try_accept_before_observing(listener, deadline, on_empty) {
        Ok(stream) => stream,
        Err(AcceptFailure::Deadline) => panic!("fixture peer was not accepted before its deadline"),
        Err(AcceptFailure::Accept(error)) => panic!("accept fixture peer: {error}"),
        Err(AcceptFailure::Normalize(error)) => {
            panic!("normalize accepted fixture stream: {error}")
        }
    }
}

/// Accept the next queued peer, retrying an empty or interrupted accept
/// until the caller's ORIGINAL deadline. The deadline is checked before every native
/// attempt, so no attempt starts after it. A peer dequeued by the last
/// attempt that started before the deadline is accepted even if that one
/// `accept` syscall returns just after it; that window is one syscall wide.
/// `on_empty` observes each real `WouldBlock`; it cannot substitute an
/// accept result.
pub(crate) fn try_accept_before_observing<L: FixtureListener>(
    listener: &L,
    deadline: Instant,
    mut on_empty: impl FnMut(),
) -> Result<L::Stream, AcceptFailure> {
    loop {
        if Instant::now() >= deadline {
            return Err(AcceptFailure::Deadline);
        }
        match listener.accept_stream() {
            Ok(stream) => {
                L::normalize_blocking(&stream).map_err(AcceptFailure::Normalize)?;
                return Ok(stream);
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                on_empty();
                thread::yield_now();
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {
                thread::yield_now();
            }
            Err(error) => return Err(AcceptFailure::Accept(error)),
        }
    }
}

/// Darwin SDK sys/fcntl.h `O_NONBLOCK`.
pub(crate) const O_NONBLOCK: std::ffi::c_int = 4;

/// Independent census of a live descriptor's file status flags (`F_GETFL`).
pub(crate) fn file_status_flags(descriptor: &impl AsRawFd) -> std::ffi::c_int {
    // Darwin SDK sys/fcntl.h: F_GETFL=3, takes no variadic argument.
    const F_GETFL: std::ffi::c_int = 3;
    // SAFETY: the borrow keeps the descriptor live for this call. F_GETFL
    // only reads descriptor status; no pointer, ownership transfer, lifetime
    // extension or status mutation occurs in this independent census.
    let flags = unsafe { fcntl(descriptor.as_raw_fd(), F_GETFL) };
    assert!(
        flags >= 0,
        "file status flag census: {}",
        std::io::Error::last_os_error()
    );
    flags
}

#[test]
fn accept_before_retries_interruption_without_observing_an_empty_queue() {
    use std::cell::Cell;
    use std::io::{ErrorKind, Result};

    struct ScriptedListener(Cell<u8>);

    impl FixtureListener for ScriptedListener {
        type Stream = ();

        fn accept_stream(&self) -> Result<()> {
            let attempt = self.0.get() + 1;
            self.0.set(attempt);
            match attempt {
                1 => Err(ErrorKind::Interrupted.into()),
                2 => Err(ErrorKind::WouldBlock.into()),
                3 => Ok(()),
                _ => panic!("unexpected accept attempt"),
            }
        }

        fn normalize_blocking(_stream: &()) -> Result<()> {
            Ok(())
        }
    }

    let listener = ScriptedListener(Cell::new(0));
    let mut empty_attempts = Vec::new();
    accept_before_observing(&listener, Instant::now() + super::EVENT_DEADLINE, || {
        empty_attempts.push(listener.0.get());
    });
    assert_eq!(listener.0.get(), 3);
    assert_eq!(empty_attempts, [2]);
}

#[test]
fn expired_accept_deadline_does_not_attempt_native_accept() {
    struct NoAttempt;

    impl FixtureListener for NoAttempt {
        type Stream = ();

        fn accept_stream(&self) -> std::io::Result<()> {
            panic!("expired deadline attempted accept");
        }

        fn normalize_blocking(_stream: &()) -> std::io::Result<()> {
            panic!("expired deadline attempted normalization");
        }
    }

    let result = try_accept_before_observing(&NoAttempt, Instant::now(), || {
        panic!("expired deadline observed an empty queue");
    });
    assert!(matches!(result, Err(AcceptFailure::Deadline)));
}

#[test]
fn accept_before_waits_for_a_peer_that_connects_after_real_would_block() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("own native listener");
    listener
        .set_nonblocking(true)
        .expect("nonblocking fixture accept mode");
    let address = listener.local_addr().expect("native listener address");
    let (release, released) = std::sync::mpsc::channel::<()>();
    // The peer connects only after the helper has observed a real empty
    // queue. If the helper panics first, dropping `release` ends the peer.
    let peer = thread::spawn(move || {
        if released.recv().is_err() {
            return;
        }
        let mut stream = TcpStream::connect(address).expect("connect native peer");
        stream.write_all(b"W").expect("native peer byte");
    });
    let mut empty_polls = 0_u32;
    let mut release = Some(release);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        accept_before_observing(&listener, Instant::now() + super::EVENT_DEADLINE, || {
            empty_polls += 1;
            if let Some(release) = release.take() {
                release.send(()).expect("release native peer");
            }
        })
    }));
    drop(release);
    peer.join().expect("native peer joins");
    let mut accepted = outcome.expect("WouldBlock before the peer is not an accept failure");
    assert!(empty_polls >= 1, "the helper never saw a real empty queue");
    // The listener is nonblocking and Darwin accept inherits that flag; the
    // owner must hand back a blocking stream.
    assert_eq!(
        file_status_flags(&accepted) & O_NONBLOCK,
        0,
        "accepted TCP fixture stream stayed nonblocking"
    );
    let mut byte = [0_u8; 1];
    accepted
        .set_read_timeout(Some(super::EVENT_DEADLINE))
        .expect("bounded accepted read");
    accepted
        .read_exact(&mut byte)
        .expect("accepted native peer byte");
    assert_eq!(byte, *b"W");
}

#[test]
fn accept_before_returns_a_blocking_unix_stream_from_a_nonblocking_listener() {
    let root = tempfile::tempdir().expect("unix accept root");
    let path = root.path().join("control.sock");
    let listener = UnixListener::bind(&path).expect("own unix fixture listener");
    listener
        .set_nonblocking(true)
        .expect("nonblocking fixture accept mode");
    let _peer = UnixStream::connect(&path).expect("queued unix peer");
    let accepted = accept_before(&listener, Instant::now() + super::EVENT_DEADLINE);
    // Darwin accept inherits the listener's O_NONBLOCK; the owner must clear
    // it, or the next control-line read fails with WouldBlock.
    assert_eq!(
        file_status_flags(&accepted) & O_NONBLOCK,
        0,
        "accepted Unix fixture stream stayed nonblocking"
    );
}

#[test]
fn accept_before_refuses_a_queued_peer_after_the_original_deadline() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("own native listener");
    listener
        .set_nonblocking(true)
        .expect("make the queue check nonblocking");
    let deadline = Instant::now();
    let peer = TcpStream::connect(listener.local_addr().expect("native listener address"))
        .expect("queued native peer");
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        accept_before(&listener, deadline)
    }));
    let panic = outcome.expect_err("a peer accepted after the deadline is not timely");
    assert_eq!(
        panic.downcast_ref::<&str>().copied(),
        Some("fixture peer was not accepted before its deadline")
    );
    // Connect may complete before the peer becomes acceptable. Test the queue
    // independently of the expired-deadline helper and bound that check too.
    let queue_deadline = Instant::now() + crate::support::EVENT_DEADLINE;
    let late = loop {
        assert!(
            Instant::now() < queue_deadline,
            "the queued peer was not left unaccepted"
        );
        match listener.accept() {
            Ok(connection) => break connection,
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::Interrupted | std::io::ErrorKind::WouldBlock
                ) =>
            {
                thread::yield_now();
            }
            Err(error) => panic!("inspect the queued peer: {error}"),
        }
    };
    assert_eq!(
        late.1,
        peer.local_addr().expect("queued native peer address")
    );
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
    observe: impl FnMut(),
) -> Output {
    // Rust's Child alone does not kill/reap on Drop.
    wait_owned_child_output_observing(ReapOnDrop::new(child), timeout, observe)
}

/// Preserve a caller's existing custody through the bounded output wait.
pub(crate) fn wait_owned_child_output_observing(
    mut child: ReapOnDrop,
    timeout: Duration,
    mut observe: impl FnMut(),
) -> Output {
    let mut stdout = PipeCapture::new(child.0.stdout.take());
    let mut stderr = PipeCapture::new(child.0.stderr.take());
    let deadline = Instant::now() + timeout;
    let mut status = None;
    loop {
        // Bound work per stream so continuous output cannot starve observation
        // or the deadline. No reader thread can outlive this wait on unwind.
        stdout.read_once();
        stderr.read_once();
        if status.is_none() {
            status = child.0.try_wait().expect("inspect child exit");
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

/// Run a stopped child and its native sampler under one Rust owner. Keep the
/// child's PID reserved until the watcher acknowledges its final sample.
pub(crate) fn observe_owned_stopped_child(
    mut child: ReapOnDrop,
    mut watcher: ReapOnDrop,
    timeout: Duration,
    mut observe: impl FnMut(),
) -> (Output, Output) {
    let child_exit = ProcessExitObserver::arm_own_child(&child.0);
    let mut child_capture = ChildCapture::new(&mut child.0);
    let mut watcher_capture = ChildCapture::new(&mut watcher.0);
    let mut watcher_control = watcher.0.stdin.take().expect("owned watcher control pipe");

    let deadline = Instant::now() + timeout;
    loop {
        watcher_capture.drain();
        watcher_capture.assert_running(&mut watcher.0);
        assert!(
            child_exit.try_exit_status().is_none(),
            "child exited before READY"
        );
        if watcher_capture.stdout.bytes == b"READY\n" {
            break;
        }
        assert!(
            b"READY\n".starts_with(&watcher_capture.stdout.bytes),
            "invalid watcher READY"
        );
        yield_before(deadline, "watcher READY");
    }
    assert!(Instant::now() < deadline, "watcher READY was late");
    resume_owned_child(&child.0);

    let terminal = loop {
        child_capture.drain();
        watcher_capture.drain();
        watcher_capture.assert_running(&mut watcher.0);
        if let Some(terminal) = child_exit.try_exit_status() {
            assert!(Instant::now() < deadline, "owned child exit was late");
            break terminal;
        }
        observe();
        yield_before(deadline, "owned child exit");
    };

    // The kernel reported the exact child's terminal state, but Rust has not
    // reaped it. The watcher has no authority to signal or retire the child.
    let token = format!(
        "{:016x}",
        std::hash::BuildHasher::hash_one(&std::hash::RandomState::new(), ())
    );
    writeln!(watcher_control, "F{token}").expect("request watcher final sample");
    drop(watcher_control);
    let watcher_status = watcher_capture.wait(&mut watcher.0, deadline, || {
        child_capture.drain();
    });
    let completion = format!("\nDONE {token}\n");
    assert!(
        watcher_status.success()
            && watcher_capture
                .stdout
                .bytes
                .ends_with(completion.as_bytes()),
        "watcher did not complete final sample: {watcher_status}, {:?}",
        String::from_utf8_lossy(&watcher_capture.stderr.bytes),
    );
    // Return the existing report grammar only after verifying the wire receipt.
    let receipt_start = watcher_capture.stdout.bytes.len() - completion.len();
    assert!(
        !watcher_capture.stdout.bytes[..receipt_start]
            .split(|byte| *byte == b'\n')
            .any(|line| line == b"DONE" || line.starts_with(b"DONE ")),
        "watcher reported completion before the final sample"
    );
    watcher_capture.stdout.bytes.truncate(receipt_start + 1);
    watcher_capture.stdout.bytes.extend_from_slice(b"DONE\n");
    drop(watcher);

    let status = child_capture.wait(&mut child.0, deadline, || {});
    assert_eq!(
        status, terminal,
        "kernel status must match owned child reap"
    );
    (
        child_capture.output(status),
        watcher_capture.output(watcher_status),
    )
}

#[test]
fn native_watch_handoff_refuses_invalid_ready_and_early_eof() {
    use crate::support::process::await_process_state;
    use std::process::{Command, Stdio};

    for (script, expected) in [
        (
            "printf 'INVALID\n'; read -r ignored",
            "invalid watcher READY",
        ),
        ("exit 0", "watcher retired before final sample"),
    ] {
        let fixture = tempfile::tempdir().expect("create handoff fixture");
        let resumed = fixture.path().join("resumed");
        let child = ReapOnDrop::new(
            Command::new("/bin/sh")
                .args([
                    "-c",
                    "kill -STOP $$; printf resumed > \"$1\"",
                    "handoff-fixture",
                ])
                .arg(&resumed)
                .spawn()
                .expect("start owned shell"),
        );
        await_process_state(child.0.id(), 'T');
        let watcher = ReapOnDrop::new(
            Command::new("/bin/sh")
                .args(["-c", script])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("start inert watcher"),
        );
        let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            observe_owned_stopped_child(child, watcher, crate::support::EVENT_DEADLINE, || {});
        }))
        .expect_err("invalid watcher handshake cannot pass");
        let message = failure
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| failure.downcast_ref::<&str>().copied())
            .expect("handoff assertion message");
        assert!(
            message.contains(expected),
            "unexpected rejection: {message}"
        );
        assert!(
            !resumed.exists(),
            "child resumed before verified watcher READY"
        );
    }
}

#[test]
fn native_watch_handoff_requires_completion_bound_to_final_request() {
    use crate::support::process::await_process_state;
    use std::process::{Command, Stdio};

    let child_script =
        r#"kill -STOP "$$"; : > "$1/started"; while [ ! -f "$1/released" ]; do sleep 0.01; done"#;
    let watcher_script = r#"
set -eu
printf 'READY\n'
while [ ! -f "$1/started" ]; do sleep 0.01; done
if [ "$2" != ordered ]; then printf 'DONE\n'; fi
: > "$1/released"
IFS= read -r request
if [ "$2" != early ]; then printf 'DONE %s\n' "${request#F}"; fi
"#;
    for mode in ["early", "duplicate", "ordered"] {
        let fixture = tempfile::tempdir().expect("create handoff order fixture");
        let child = ReapOnDrop::new(
            Command::new("/bin/sh")
                .args(["-c", child_script, "handoff-child"])
                .arg(fixture.path())
                .spawn()
                .expect("start owned shell"),
        );
        await_process_state(child.0.id(), 'T');
        let watcher = ReapOnDrop::new(
            Command::new("/bin/sh")
                .args(["-c", watcher_script, "handoff-watcher"])
                .arg(fixture.path())
                .arg(mode)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("start ordered watcher fixture"),
        );
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            observe_owned_stopped_child(child, watcher, crate::support::EVENT_DEADLINE, || {})
        }));
        if mode == "ordered" {
            let (child, watcher) = result.expect("ordered handoff succeeds");
            assert!(child.status.success());
            assert_eq!(watcher.stdout, b"READY\nDONE\n");
        } else {
            let failure = result.expect_err("premature completion must be rejected");
            let message = failure
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| failure.downcast_ref::<&str>().copied())
                .expect("handoff assertion");
            let expected = if mode == "early" {
                "watcher did not complete final sample"
            } else {
                "watcher reported completion before the final sample"
            };
            assert!(message.contains(expected), "{message}");
        }
    }
}

fn yield_before(deadline: Instant, phase: &str) {
    assert!(
        Instant::now() < deadline,
        "{phase} exceeded fixture deadline"
    );
    thread::yield_now();
}

struct ChildCapture {
    stdout: PipeCapture<std::process::ChildStdout>,
    stderr: PipeCapture<std::process::ChildStderr>,
}

impl ChildCapture {
    fn new(child: &mut Child) -> Self {
        Self {
            stdout: PipeCapture::new(child.stdout.take()),
            stderr: PipeCapture::new(child.stderr.take()),
        }
    }

    fn drain(&mut self) {
        const MAX_CAPTURE_BYTES_PER_STREAM: usize = 1024 * 1024;
        self.stdout.read_once();
        self.stderr.read_once();
        assert!(
            self.stdout.bytes.len() <= MAX_CAPTURE_BYTES_PER_STREAM
                && self.stderr.bytes.len() <= MAX_CAPTURE_BYTES_PER_STREAM,
            "owned fixture capture exceeded its byte bound",
        );
    }

    fn assert_running(&self, child: &mut Child) {
        assert!(
            child.try_wait().expect("inspect watcher exit").is_none(),
            "watcher retired before final sample: {:?}",
            String::from_utf8_lossy(&self.stderr.bytes),
        );
    }

    fn wait(
        &mut self,
        child: &mut Child,
        deadline: Instant,
        mut observe: impl FnMut(),
    ) -> std::process::ExitStatus {
        let mut status = None;
        loop {
            self.drain();
            observe();
            if status.is_none() {
                status = child.try_wait().expect("inspect child exit");
            }
            yield_before(deadline, "owned child output completion");
            if let Some(status) = status
                && self.stdout.pipe.is_none()
                && self.stderr.pipe.is_none()
            {
                return status;
            }
        }
    }

    fn output(self, status: std::process::ExitStatus) -> Output {
        Output {
            status,
            stdout: self.stdout.bytes,
            stderr: self.stderr.bytes,
        }
    }
}

/// Reveal only fixed marker names on failure. Raw host stderr may contain
/// temporary file paths or runtime bootstrap details; never print its body.
fn redacted_stderr_markers(stderr: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(stderr)
        .lines()
        .take(24)
        .map(|line| {
            line.split_whitespace()
                .next()
                .filter(|word| {
                    matches!(
                        *word,
                        "KELD_KEL142_BIND"
                            | "KELD_KEL140_PUBLIC_APP_COMPONENT"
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
fn bounded_child_timeout_stderr_diagnostics_do_not_echo_untrusted_fields() {
    let markers = redacted_stderr_markers(
        b"KELD_KEL140_PUBLIC_QUIT_REQUEST calls=0 secret=value\nuntrusted /tmp/secret-material\nKELD_KEL142_BIND nonce=private\nKELD_KEL_BROKEN/path should-not-print\nKELD_KELSECRET_ABC123PRIVATE\n",
    );
    assert_eq!(
        markers,
        [
            "KELD_KEL140_PUBLIC_QUIT_REQUEST",
            "[redacted]",
            "KELD_KEL142_BIND",
            "[redacted]",
            "[redacted]"
        ]
    );
}

/// Owns a spawned child so every exit path, including unwinding, kills and
/// reaps it.
pub(crate) struct ReapOnDrop(pub(crate) Child, Option<mpsc::Sender<(u32, ExitStatus)>>);

impl ReapOnDrop {
    pub(crate) fn new(child: Child) -> Self {
        Self(child, None)
    }

    /// Observe the actual Drop wait of this owner in the pre-wait test.
    pub(crate) fn observe_pre_wait_reap(&mut self) -> (u32, mpsc::Receiver<(u32, ExitStatus)>) {
        let pid = self.0.id();
        assert!(self.1.is_none(), "child wait witness already armed");
        let (receipt, observed) = mpsc::channel();
        self.1 = Some(receipt);
        (pid, observed)
    }
}

impl Drop for ReapOnDrop {
    fn drop(&mut self) {
        // Child caches an observed exit, so these do not signal a reused PID.
        let _ = self.0.kill();
        let waited = self.0.wait();
        if let Ok(status) = waited
            && let Some(receipt) = self.1.take()
        {
            let _ = receipt.send((self.0.id(), status));
        }
    }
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
            const F_SETFL: std::ffi::c_int = 4;
            let flags = file_status_flags(pipe);
            // SAFETY: `pipe` owns this live descriptor for the entire borrow.
            // F_SETFL takes one integer: its current status flags (from the
            // census above) plus Darwin O_NONBLOCK. No pointers, ownership
            // transfer or lifetime extension.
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
