use crate::support::DARK_BG;
use crate::support::EVENT_DEADLINE;
use crate::support::MARKER;
use crate::support::TITLE;
use crate::support::control::AcceptFailure;
use crate::support::control::read_control_line;
use crate::support::control::try_accept_before_observing;
use crate::support::control::wait_child_output;
use crate::support::control::wait_child_output_observing;
use crate::support::dev_cycle::ShippingLaunchCleanup;
use crate::support::native_window::await_same_native_windows;
use crate::support::native_window::native_window_rows;
use crate::support::native_window::native_windows;
use crate::support::process::await_process_gone;
use crate::support::process::kill_pid;
use crate::support::process::parent_process;
use crate::support::process::process_exists;
use crate::support::process::process_group;
use crate::support::process::signal_process_group;
use crate::support::product::ProductFixture;
use crate::support::renderer::Beacon;
use std::fs;
use std::io::BufReader;
use std::io::Read as _;
use std::io::Write;
use std::os::unix::net::UnixListener;
use std::os::unix::net::UnixStream;
use std::os::unix::process::ExitStatusExt as _;
use std::path::PathBuf;
use std::process::Child;
use std::process::ChildStdin;
use std::process::Command;
use std::process::Output;
use std::process::Stdio;
use std::time::Instant;

pub(crate) struct RecoveryCycle {
    pub(crate) host: Option<Child>,
    pub(crate) dev_lease_writer: Option<ChildStdin>,
    pub(crate) host_pid: u32,
    pub(crate) listener: UnixListener,
    pub(crate) window: Vec<u32>,
    pub(crate) current: Option<RecoveryGeneration>,
    pub(crate) process_groups: Vec<u32>,
}

#[derive(Clone)]
pub(crate) struct RecoveryEvidence {
    pub(crate) guardian_pid: u32,
    pub(crate) bun_pid: u32,
    pub(crate) descendant_pid: u32,
    pub(crate) app_link: String,
    pub(crate) endpoint: PathBuf,
    pub(crate) token: String,
}

impl RecoveryCycle {
    pub(crate) fn launch(fixture: &ProductFixture, name: &str) -> Self {
        Self::launch_host(fixture, name, || {
            let mut command = Command::new(fixture.stage().host());
            command.env("KELD_DEV_LEASE", "stdin-v1");
            command
        })
    }

    /// Launch the Host that `prepare` names once the renderer exists.
    pub(crate) fn launch_host(
        fixture: &ProductFixture,
        name: &str,
        prepare: impl FnOnce() -> Command,
    ) -> Self {
        let beacon = Beacon::bind(MARKER);
        fs::write(
            fixture.project.join("index.html"),
            format!(
                "<!doctype html>{DARK_BG}<title>{TITLE}</title><p id=marker>{MARKER}</p><img src=\"http://127.0.0.1:{}/{MARKER}\">\n",
                beacon.port()
            ),
        )
        .expect("T3 renderer with exact beacon");
        let mut command = prepare();
        let control_path = fixture.root.path().join(format!("{name}.sock"));
        let listener = UnixListener::bind(&control_path).expect("bind T3 fixture control");
        listener
            .set_nonblocking(true)
            .expect("nonblocking T3 fixture control");
        let mut presentation = fixture.observe_initial_window();
        command
            .stdin(Stdio::piped())
            .env("KELD_T1B_CONTROL", &control_path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().expect("launch T3 no-flag host");
        let dev_lease_writer = child.stdin.take();
        let host_pid = child.id();
        let mut cleanup = ShippingLaunchCleanup::new(child);
        let mut current = match RecoveryGeneration::try_accept(&listener, "initial") {
            Ok(current) => current,
            Err(error) => {
                let mut host = cleanup.release();
                let _ = host.kill();
                // Retain the original failure if bounded capture itself times out.
                eprintln!("initial recovery control unavailable: {error}");
                let output = wait_child_output(host, EVENT_DEADLINE);
                panic!("{error}; {}", recovery_output_summary(&output));
            }
        };
        cleanup.bun_group = Some(current.bun_pid);
        current.expect_ready_and_echoes();
        beacon.assert_exact();
        assert_eq!(parent_process(current.guardian_pid), host_pid);
        assert_eq!(process_group(current.bun_pid), current.bun_pid);
        assert_eq!(process_group(current.descendant_pid), current.bun_pid);
        let first_group = current.bun_pid;
        let mut cycle = Self {
            host: Some(cleanup.release()),
            dev_lease_writer,
            host_pid,
            listener,
            window: Vec::new(),
            current: Some(current),
            process_groups: vec![first_group],
        };
        let window = presentation.expect_initial(host_pid, "initial T3 native window");
        assert_eq!(window.len(), 1, "initial T3 native window: {window:?}");
        cycle.window = window;
        cycle
    }

    pub(crate) fn crash_and_recover(&mut self) -> RecoveryEvidence {
        self.trigger_and_recover(b"CRASH\n")
    }

    pub(crate) fn close_link_and_recover(&mut self) -> RecoveryEvidence {
        self.trigger_and_recover(b"CLOSE_LINK\n")
    }

    pub(crate) fn trigger_and_recover(&mut self, command: &[u8]) -> RecoveryEvidence {
        let mut retired = self.current.take().expect("live generation");
        let evidence = retired.evidence();
        retired
            .writer
            .write_all(command)
            .expect("terminate current T3 generation");
        let mut successor = match RecoveryGeneration::try_accept(&self.listener, "replacement") {
            Ok(successor) => successor,
            Err(error) => {
                let output = self.wait_host();
                panic!("{error}; {}", recovery_output_summary(&output));
            }
        };
        successor.expect_ready_and_echoes();
        assert_eq!(
            evidence.guardian_pid, successor.guardian_pid,
            "recovery replaced the persistent guardian"
        );
        assert_ne!(
            evidence.bun_pid, successor.bun_pid,
            "Bun generation was reused"
        );
        assert!(
            evidence.app_link != successor.app_link,
            "successor reused the retired endpoint/token"
        );
        assert!(
            evidence.endpoint != successor.endpoint,
            "successor reused endpoint"
        );
        assert!(
            evidence.token != successor.token(),
            "successor reused token"
        );
        assert_eq!(
            await_same_native_windows(self.host_pid, TITLE, &self.window),
            self.window,
            "Bun recovery replaced or closed the host-owned native window; target-PID CoreGraphics rows: {}",
            native_window_rows(self.host_pid)
        );
        assert!(
            UnixStream::connect(&evidence.endpoint).is_err(),
            "retired generation endpoint accepted a stale reconnect"
        );
        await_process_gone(evidence.bun_pid);
        await_process_gone(evidence.descendant_pid);
        assert!(
            process_exists(self.host_pid) && process_exists(evidence.guardian_pid),
            "recoverable Bun crash terminated the host or guardian"
        );
        self.process_groups.push(successor.bun_pid);
        self.current = Some(successor);
        evidence
    }

    pub(crate) fn current_evidence(&self) -> RecoveryEvidence {
        self.current
            .as_ref()
            .expect("current generation")
            .evidence()
    }

    pub(crate) fn quit_and_expect_success(&mut self) {
        let current = self.current.as_mut().expect("current generation");
        current
            .writer
            .write_all(b"QUIT\n")
            .expect("Quit T3 generation");
        current.expect_line("QUIT_REPLY");
        current.expect_line("LINK_EOF");
        let output = self.wait_host();
        assert!(
            output.status.success(),
            "T3 orderly exit failed: {}",
            recovery_output_summary(&output)
        );
        assert!(
            matches!(self.listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock),
            "accepted Quit provisioned a successor generation"
        );
        self.assert_current_group_gone();
    }

    pub(crate) fn kill_host_and_expect_current_group_reaped(&mut self) {
        let status = self
            .host
            .as_mut()
            .expect("live T3 host")
            .kill()
            .and_then(|()| self.host.as_mut().expect("live T3 host").wait())
            .expect("SIGKILL only recovered host");
        assert_eq!(status.signal(), Some(9));
        self.host.take();
        self.current
            .as_mut()
            .expect("current generation")
            .expect_line("LINK_EOF");
        self.assert_current_group_gone();
    }

    pub(crate) fn kill_guardian_and_expect_current_group_reaped(&mut self) {
        let current = self.current_evidence();
        kill_pid(current.guardian_pid);
        let output = self.wait_host();
        assert!(!output.status.success(), "guardian death became success");
        let stderr = String::from_utf8(output.stderr).expect("guardian-death stderr UTF-8");
        assert!(
            stderr.contains("KELD-CORE-033"),
            "missing guardian death diagnostic"
        );
        assert!(
            stderr.contains("KELD-RUNTIME-013"),
            "missing guardian reaping diagnostic"
        );
        self.assert_current_group_gone();
    }

    pub(crate) fn wait_host(&mut self) -> Output {
        self.wait_host_observing(|| {})
    }

    pub(crate) fn wait_host_observing(&mut self, observe: impl FnMut()) -> Output {
        // Observing exit must not inject CLI death: lease EOF starts accepted
        // shutdown and can overtake even an acknowledged Bun crash.
        let output = wait_child_output_observing(
            self.host.take().expect("live T3 host"),
            EVENT_DEADLINE,
            observe,
        );
        drop(self.dev_lease_writer.take());
        output
    }

    pub(crate) fn assert_current_group_gone(&mut self) {
        if let Some(current) = &self.current {
            await_process_gone(current.bun_pid);
            await_process_gone(current.descendant_pid);
            await_process_gone(current.guardian_pid);
        }
        assert_eq!(native_windows(self.host_pid, TITLE), [] as [u32; 0]);
        self.process_groups.clear();
    }
}

impl Drop for RecoveryCycle {
    fn drop(&mut self) {
        if let Some(host) = self.host.as_mut() {
            let _ = host.kill();
            let _ = host.wait();
        }
        for group in &self.process_groups {
            let _ = signal_process_group("-KILL", *group);
        }
    }
}

pub(crate) struct RecoveryGeneration {
    pub(crate) guardian_pid: u32,
    pub(crate) bun_pid: u32,
    pub(crate) descendant_pid: u32,
    pub(crate) app_link: String,
    pub(crate) endpoint: PathBuf,
    pub(crate) reader: BufReader<UnixStream>,
    pub(crate) writer: UnixStream,
}

impl RecoveryGeneration {
    pub(crate) fn accept(listener: &UnixListener, label: &str) -> Self {
        Self::try_accept(listener, label).unwrap_or_else(|error| panic!("{error}"))
    }

    pub(crate) fn try_accept(listener: &UnixListener, label: &str) -> Result<Self, String> {
        Self::try_accept_before(listener, label, Instant::now() + EVENT_DEADLINE)
    }

    fn try_accept_before(
        listener: &UnixListener,
        label: &str,
        deadline: Instant,
    ) -> Result<Self, String> {
        let mut stream = try_accept_before_observing(listener, deadline, || {}).map_err(
            |failure| match failure {
                AcceptFailure::Deadline => {
                    format!("{label}: Bun did not connect the fixture control")
                }
                AcceptFailure::Accept(error) => {
                    format!("{label}: accept fixture control: {error}")
                }
                AcceptFailure::Normalize(error) => {
                    format!("{label}: normalize T3 control stream: {error}")
                }
            },
        )?;
        if Instant::now() >= deadline {
            return Err(format!(
                "{label}: accepted control completed after deadline"
            ));
        }
        // Keep the subsequent steady-state timeout installed before reading
        // either initial record: a closed Darwin peer can refuse late setup.
        stream
            .set_read_timeout(Some(EVENT_DEADLINE))
            .map_err(|error| format!("{label}: T3 control deadline: {:?}", error.kind()))?;
        stream
            .set_nonblocking(true)
            .map_err(|error| format!("{label}: T3 control poll setup: {:?}", error.kind()))?;
        let hello = read_initial_record_until(&mut stream, deadline, "HELLO", Instant::now)?;
        let mut hello_fields = hello.split_whitespace();
        if hello_fields.next() != Some("HELLO") {
            return Err(format!("{label}: malformed HELLO record"));
        }
        let bun_pid = initial_control_pid(hello_fields.next(), "HELLO")?;
        let app_link = hello_fields
            .next()
            .ok_or_else(|| format!("{label}: missing HELLO app link"))?
            .to_owned();
        let endpoint = PathBuf::from(
            app_link
                .rsplit_once('#')
                .ok_or_else(|| format!("{label}: malformed HELLO app link"))?
                .0,
        );
        let descendant =
            read_initial_record_until(&mut stream, deadline, "DESCENDANT", Instant::now)?;
        stream
            .set_nonblocking(false)
            .map_err(|error| format!("{label}: T3 control normalization: {:?}", error.kind()))?;
        if Instant::now() >= deadline {
            return Err(format!(
                "{label}: initial control normalization exceeded deadline"
            ));
        }
        let mut descendant_fields = descendant.split_whitespace();
        if descendant_fields.next() != Some("DESCENDANT") {
            return Err(format!("{label}: malformed DESCENDANT record"));
        }
        let descendant_pid = initial_control_pid(descendant_fields.next(), "DESCENDANT")?;
        let guardian_pid = parent_process(bun_pid);
        let reader = BufReader::new(
            stream
                .try_clone()
                .map_err(|error| format!("{label}: T3 control reader: {:?}", error.kind()))?,
        );
        if Instant::now() >= deadline {
            return Err(format!(
                "{label}: initial control admission exceeded deadline"
            ));
        }
        Ok(Self {
            guardian_pid,
            bun_pid,
            descendant_pid,
            app_link,
            endpoint,
            reader,
            writer: stream,
        })
    }

    pub(crate) fn expect_ready_and_echoes(&mut self) {
        self.expect_line("READY");
        self.expect_line("ECHO1");
        self.expect_line("ECHO2");
    }

    pub(crate) fn expect_line(&mut self, expected: &str) {
        assert!(
            read_control_line(&mut self.reader) == expected,
            "expected recovery record {expected}"
        );
    }

    pub(crate) fn evidence(&self) -> RecoveryEvidence {
        RecoveryEvidence {
            guardian_pid: self.guardian_pid,
            bun_pid: self.bun_pid,
            descendant_pid: self.descendant_pid,
            app_link: self.app_link.clone(),
            endpoint: self.endpoint.clone(),
            token: self.token().to_owned(),
        }
    }

    pub(crate) fn token(&self) -> &str {
        self.app_link
            .rsplit_once('#')
            .expect("recovery app link token")
            .1
    }
}

const MAX_INITIAL_CONTROL_LINE_BYTES: usize = 4096;

fn initial_control_pid(field: Option<&str>, record: &str) -> Result<u32, String> {
    field
        .ok_or_else(|| format!("{record}: missing PID"))?
        .parse()
        .map_err(|_| format!("{record}: invalid PID"))
}

/// Both initial records share the original accept deadline. Read exactly one
/// byte at a time to avoid buffering the subsequent READY/ECHO records.
fn read_initial_record_until(
    stream: &mut UnixStream,
    deadline: Instant,
    record: &str,
    mut now: impl FnMut() -> Instant,
) -> Result<String, String> {
    let mut bytes = Vec::with_capacity(128);
    loop {
        if now() >= deadline {
            return Err(format!("{record}: initial control deadline"));
        }
        let mut byte = [0];
        match stream.read(&mut byte) {
            Ok(1) if byte[0] == b'\n' => {
                if now() >= deadline {
                    return Err(format!("{record}: LF completed after deadline"));
                }
                return String::from_utf8(bytes)
                    .map(|text| text.trim_end().to_owned())
                    .map_err(|_| format!("{record}: invalid UTF-8"));
            }
            Ok(1) => {
                if bytes.len() >= MAX_INITIAL_CONTROL_LINE_BYTES {
                    return Err(format!("{record}: oversized initial record"));
                }
                bytes.push(byte[0]);
            }
            Ok(0) => return Err(format!("{record}: control EOF before LF")),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                ) =>
            {
                std::thread::yield_now();
            }
            Err(error) => {
                return Err(format!(
                    "{record}: control read failed ({:?})",
                    error.kind()
                ));
            }
            Ok(_) => unreachable!("one byte requested"),
        }
    }
}

#[test]
fn recovery_initial_records_share_clock_without_prefetching_ready() {
    let (mut reader, mut writer) = UnixStream::pair().expect("owned control pair");
    reader.set_nonblocking(true).expect("nonblocking control");
    writer
        .write_all(b"HELLO 123 /tmp/fixture#private\nDESCENDANT 456\nREADY\n")
        .expect("actual queued records");
    let deadline = Instant::now() + EVENT_DEADLINE;
    let hello = read_initial_record_until(&mut reader, deadline, "HELLO", Instant::now)
        .expect("timely first record");
    assert!(
        hello == "HELLO 123 /tmp/fixture#private",
        "exact HELLO bytes"
    );
    let descendant = read_initial_record_until(&mut reader, deadline, "DESCENDANT", Instant::now)
        .expect("timely second record");
    assert_eq!(descendant, "DESCENDANT 456");
    reader.set_nonblocking(false).expect("steady-state control");
    assert_eq!(read_control_line(&mut BufReader::new(reader)), "READY");
}

#[test]
fn recovery_initial_lf_observed_after_deadline_refuses_both_record_stages() {
    for record in ["HELLO", "DESCENDANT"] {
        let (mut reader, mut writer) = UnixStream::pair().expect("owned control pair");
        reader.set_nonblocking(true).expect("nonblocking control");
        writer.write_all(b"\n").expect("actual queued LF");
        let before = Instant::now();
        let deadline = before + std::time::Duration::from_secs(1);
        let mut clock = [before, deadline].into_iter();
        let result = read_initial_record_until(&mut reader, deadline, record, || {
            clock.next().expect("deterministic clock")
        });
        assert_eq!(
            result,
            Err(format!("{record}: LF completed after deadline"))
        );
    }
}

#[test]
fn recovery_initial_malformed_records_refuse_without_payload_diagnostics() {
    const PRIVATE: &str = "PRIVATE_FIXTURE_VALUE_DO_NOT_LOG";
    for (bytes, expected) in [
        (vec![0xff, b'\n'], "invalid UTF-8"),
        (
            vec![b'x'; MAX_INITIAL_CONTROL_LINE_BYTES + 1],
            "oversized initial record",
        ),
        (PRIVATE.as_bytes().to_vec(), "control EOF before LF"),
    ] {
        let (mut reader, mut writer) = UnixStream::pair().expect("owned control pair");
        reader.set_nonblocking(true).expect("nonblocking control");
        writer
            .write_all(&bytes)
            .expect("actual queued malformed record");
        drop(writer);
        let failure = read_initial_record_until(
            &mut reader,
            Instant::now() + EVENT_DEADLINE,
            "HELLO",
            Instant::now,
        )
        .expect_err("malformed record must fail");
        assert!(
            failure == format!("HELLO: {expected}") && !failure.contains(PRIVATE),
            "fixed bounded malformed-record diagnostic expected"
        );
    }
}

#[test]
fn recovery_initial_late_queued_record_is_not_consumed() {
    let (mut reader, mut writer) = UnixStream::pair().expect("owned control pair");
    reader.set_nonblocking(true).expect("nonblocking control");
    writer.write_all(b"READY\n").expect("late actual record");
    let deadline = Instant::now();
    assert_eq!(
        read_initial_record_until(&mut reader, deadline, "HELLO", || deadline),
        Err(String::from("HELLO: initial control deadline"))
    );
    assert_eq!(read_control_line(&mut BufReader::new(reader)), "READY");
}

#[test]
fn recovery_generation_refuses_malformed_initial_app_link_without_private_payload() {
    let root = tempfile::Builder::new()
        .prefix("keld-rc-")
        .tempdir_in("/tmp")
        .expect("short owned control fixture");
    let address = root.path().join("control.sock");
    let listener = UnixListener::bind(&address).expect("owned listener");
    listener.set_nonblocking(true).expect("nonblocking accept");
    let mut peer = UnixStream::connect(&address).expect("owned native control peer");
    peer.write_all(b"HELLO 123 PRIVATE_CONTROL_VALUE_DO_NOT_LOG\nDESCENDANT 456\n")
        .expect("actual malformed control records");
    let refused = RecoveryGeneration::try_accept(&listener, "private-fixture");
    let Err(reason) = refused else {
        panic!("malformed app link must not reach generation admission")
    };
    assert!(
        reason == "private-fixture: malformed HELLO app link",
        "malformed app link needs a fixed diagnostic"
    );
    drop(peer);
}

fn recovery_output_summary(output: &Output) -> String {
    format!(
        "host_success={} stdout_bytes={} stderr_bytes={}",
        output.status.success(),
        output.stdout.len(),
        output.stderr.len()
    )
}

#[test]
fn recovery_output_summary_omits_raw_streams() {
    const PRIVATE: &str = "PRIVATE_CONTROL_RECORD_DO_NOT_LOG";
    let output = Output {
        status: std::process::ExitStatus::from_raw(1 << 8),
        stdout: PRIVATE.as_bytes().to_vec(),
        stderr: PRIVATE.as_bytes().to_vec(),
    };
    let summary = recovery_output_summary(&output);
    assert!(summary.contains("host_success=false") && !summary.contains(PRIVATE));
}

#[test]
fn recovery_accept_refuses_a_queued_control_peer_after_the_original_deadline() {
    let root = tempfile::tempdir().expect("recovery accept root");
    let path = root.path().join("control.sock");
    let listener = UnixListener::bind(&path).expect("own recovery control listener");
    let deadline = Instant::now();
    let peer = UnixStream::connect(&path).expect("queued control peer");
    // A silent, write-closed peer: if accepted, the HELLO read fails at once.
    peer.shutdown(std::net::Shutdown::Write)
        .expect("close queued peer writes");
    match RecoveryGeneration::try_accept_before(&listener, "late", deadline) {
        Ok(_) => panic!("a queued peer after the deadline became a generation"),
        Err(error) => assert_eq!(error, "late: Bun did not connect the fixture control"),
    }
    listener
        .set_nonblocking(true)
        .expect("probe the queue without blocking");
    assert!(
        listener.accept().is_ok(),
        "the late peer was dequeued instead of left unaccepted"
    );
}
