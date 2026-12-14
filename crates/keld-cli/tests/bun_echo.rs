//! Dev session integration: Bun main + kipc echo (no window).

#![allow(clippy::expect_used)] // extra test crate: expect is the assertion oracle

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use keld_cli::create::create_project;
use keld_cli::echo_link::EchoServer;
use keld_ipc::link::{read_frame, write_frame};
use keld_ipc::{
    APP_LINK_IO_DEADLINE, AppLinkDeadlines, BootstrapAdmission, BootstrapListener,
    BootstrapRejection, BootstrapRejectionObserver, BootstrapStream, ChannelId, CorrelationId,
    ECHO_CHANNEL, EchoRequest, EchoResponse, FrameHeader, FrameKind, LIFECYCLE_CHANNEL,
    LifecycleEvent, LifecycleRequest, LifecycleResponse,
};

#[derive(Clone, Copy)]
enum CapturedStream {
    Stdout,
    Stderr,
}

struct CaptureSnapshot {
    object: Result<std::fs::Metadata, String>,
    path: Result<std::fs::Metadata, String>,
    same_object: Option<bool>,
}

impl CaptureSnapshot {
    fn describe(&self) -> String {
        format!(
            "object={} path={} same_object={:?}",
            capture_metadata_description(&self.object),
            capture_metadata_description(&self.path),
            self.same_object,
        )
    }
}

fn capture_metadata_description(metadata: &Result<std::fs::Metadata, String>) -> String {
    let metadata = match metadata {
        Ok(metadata) => metadata,
        Err(error) => return format!("unavailable({error})"),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        format!(
            "dev={} ino={} type={:?} len={}",
            metadata.dev(),
            metadata.ino(),
            metadata.file_type(),
            metadata.len(),
        )
    }
    #[cfg(not(unix))]
    {
        format!("type={:?} len={}", metadata.file_type(), metadata.len())
    }
}

#[derive(Default, Debug)]
struct ObservationCounts {
    loops: usize,
    reads: usize,
    polls: usize,
    bytes: usize,
}

struct ObservedChild {
    child: Option<Child>,
    stdout_path: PathBuf,
    stderr_path: PathBuf,
    stdout_object: File,
    stderr_object: File,
    pid: u32,
    program: OsString,
    cwd: Option<PathBuf>,
    spawn_duration: Duration,
    observation_started: Option<Instant>,
    counts: ObservationCounts,
    last_try_wait: Option<Result<Option<std::process::ExitStatus>, String>>,
    observed_exit: Option<(std::process::ExitStatus, Instant)>,
}

impl ObservedChild {
    fn wait_for_output(self, timeout: Duration) -> Result<Output, String> {
        self.wait_for_output_until(Instant::now() + timeout)
    }

    fn wait_for_output_until(mut self, deadline: Instant) -> Result<Output, String> {
        self.begin_observation();
        let pid = self.pid;
        let status = loop {
            self.counts.loops += 1;
            match self.poll_child() {
                Ok(Some(status)) => break status,
                Ok(None) => {
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if !remaining.is_zero() {
                        thread::park_timeout(remaining.min(Duration::from_millis(10)));
                        continue;
                    }
                    let diagnostic = self.diagnostics();
                    let reaped = {
                        let child = self.child.as_mut().expect("observed child present");
                        let _ = child.kill();
                        child.wait()
                    };
                    let status = reaped
                        .map_err(|error| self.failure(format!("reap timed-out child: {error}")))?;
                    self.child.take();
                    let output = self.output(status)?;
                    return Err(format!(
                        "child exit not observed before cutoff; pid={pid} reaped_status={:?}; stdout={} stderr={}; {diagnostic}",
                        output.status,
                        String::from_utf8_lossy(&output.stdout),
                        String::from_utf8_lossy(&output.stderr)
                    ));
                }
                Err(error) => return Err(self.failure(format!("poll child exit: {error}"))),
            }
        };
        let (_, observed_at) = self.observed_exit.expect("recorded exit observation");
        self.child.take();
        let output = self.output(status)?;
        if observed_at >= deadline {
            return Err(self.failure(format!(
                "child exit not observed before cutoff; pid={pid}; {}",
                output_diagnostics(&output)
            )));
        }
        Ok(output)
    }

    /// Observes a recorder phase without turning elapsed time into readiness.
    #[cfg(unix)]
    fn wait_for_stdout_marker(&mut self, marker: &str, deadline: Instant) -> Result<(), String> {
        self.begin_observation();
        let pid = self.pid;
        loop {
            self.counts.loops += 1;
            let stdout = self
                .read_capture(CapturedStream::Stdout)
                .map_err(|error| self.failure(error))?;
            if marker_before_deadline(&stdout, marker, Instant::now(), deadline) {
                return Ok(());
            }
            let status = self
                .poll_child()
                .map_err(|error| self.failure(format!("pid={pid} probe recorder exit: {error}")))?;
            if let Some(status) = status {
                let output = self.output(status)?;
                // The marker may have arrived between the first read and the exit poll.
                let observed_at = Instant::now();
                if marker_before_deadline(&output.stdout, marker, observed_at, deadline) {
                    return Ok(());
                }
                if observed_at >= deadline {
                    return Err(self.failure(format!(
                        "pid={pid} recorder marker `{marker}` not observed before cutoff; {}",
                        output_diagnostics(&output)
                    )));
                }
                return Err(self.failure(format!(
                    "pid={pid} exited before marker `{marker}`; {}",
                    output_diagnostics(&output)
                )));
            }
            if Instant::now() >= deadline {
                let stderr = self
                    .read_capture(CapturedStream::Stderr)
                    .map_err(|error| self.failure(error))?;
                return Err(self.failure(format!(
                    "pid={pid} recorder marker `{marker}` not observed before cutoff; stdout={} stderr={}",
                    String::from_utf8_lossy(&stdout),
                    String::from_utf8_lossy(&stderr)
                )));
            }
            thread::yield_now();
        }
    }

    fn begin_observation(&mut self) {
        if self.observation_started.is_none() {
            self.observation_started = Some(Instant::now());
        }
    }

    fn poll_child(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        if let Some((status, _)) = self.observed_exit {
            return Ok(Some(status));
        }
        self.counts.polls += 1;
        let result = self
            .child
            .as_mut()
            .expect("observed child present")
            .try_wait();
        if let Ok(Some(status)) = result {
            self.observed_exit = Some((status, Instant::now()));
        }
        self.last_try_wait = Some(
            result
                .as_ref()
                .copied()
                .map_err(std::string::ToString::to_string),
        );
        result
    }

    fn read_capture(&mut self, stream: CapturedStream) -> Result<Vec<u8>, String> {
        self.counts.reads += 1;
        let (path, label) = match stream {
            CapturedStream::Stdout => (&self.stdout_path, "stdout"),
            CapturedStream::Stderr => (&self.stderr_path, "stderr"),
        };
        let bytes = std::fs::read(path).map_err(|error| format!("read child {label}: {error}"))?;
        self.counts.bytes += bytes.len();
        Ok(bytes)
    }

    fn capture_snapshot(&self, stream: CapturedStream) -> CaptureSnapshot {
        let (object, path) = match stream {
            CapturedStream::Stdout => (&self.stdout_object, &self.stdout_path),
            CapturedStream::Stderr => (&self.stderr_object, &self.stderr_path),
        };
        let object = object.metadata().map_err(|error| error.to_string());
        let path = std::fs::symlink_metadata(path).map_err(|error| error.to_string());
        #[cfg(unix)]
        let same_object = {
            use std::os::unix::fs::MetadataExt as _;
            match (&object, &path) {
                (Ok(object), Ok(path)) => Some(
                    object.dev() == path.dev()
                        && object.ino() == path.ino()
                        && object.file_type() == path.file_type(),
                ),
                _ => None,
            }
        };
        // Generic metadata is retained on other platforms; length/type alone
        // do not establish object identity. Concurrent writers can change length.
        #[cfg(not(unix))]
        let same_object = None;
        CaptureSnapshot {
            object,
            path,
            same_object,
        }
    }

    fn diagnostics(&self) -> String {
        format!(
            "observation pid={} program=\"{}\" cwd={:?} spawn_duration={:?} observation_elapsed={:?} counts={:?} last_try_wait={:?} stdout_capture=[{}] stderr_capture=[{}]",
            self.pid,
            self.program.to_string_lossy().escape_debug(),
            self.cwd,
            self.spawn_duration,
            self.observation_started.map(|started| started.elapsed()),
            self.counts,
            self.last_try_wait,
            self.capture_snapshot(CapturedStream::Stdout).describe(),
            self.capture_snapshot(CapturedStream::Stderr).describe(),
        )
    }

    fn failure(&self, mut detail: String) -> String {
        detail.push_str("; ");
        detail.push_str(&self.diagnostics());
        detail
    }

    fn output(&mut self, status: std::process::ExitStatus) -> Result<Output, String> {
        let stdout = self
            .read_capture(CapturedStream::Stdout)
            .map_err(|error| self.failure(error))?;
        let stderr = self
            .read_capture(CapturedStream::Stderr)
            .map_err(|error| self.failure(error))?;
        Ok(Output {
            status,
            stdout,
            stderr,
        })
    }
}

impl Drop for ObservedChild {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            if self.observed_exit.is_some() || matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn spawn_observed(command: &mut Command, output_root: &Path) -> ObservedChild {
    let stdout_path = output_root.join("child.stdout.log");
    let stderr_path = output_root.join("child.stderr.log");
    let stdout = File::create(&stdout_path).expect("create child stdout log");
    let stderr = File::create(&stderr_path).expect("create child stderr log");
    let stdout_object = stdout
        .try_clone()
        .expect("retain actual stdout capture object");
    let stderr_object = stderr
        .try_clone()
        .expect("retain actual stderr capture object");
    let program = command.get_program().to_os_string();
    let cwd = command.get_current_dir().map(Path::to_path_buf);
    let spawn_started = Instant::now();
    let child = command
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr))
        .spawn()
        .expect("spawn observed child");
    let spawn_duration = spawn_started.elapsed();
    let pid = child.id();
    ObservedChild {
        child: Some(child),
        stdout_path,
        stderr_path,
        stdout_object,
        stderr_object,
        pid,
        program,
        cwd,
        spawn_duration,
        observation_started: None,
        counts: ObservationCounts::default(),
        last_try_wait: None,
        observed_exit: None,
    }
}

struct IgnoreBootstrapRejections;

impl BootstrapRejectionObserver for IgnoreBootstrapRejections {
    fn rejected(&self, _rejection: BootstrapRejection) {}
}

fn accept_generated_main(
    listener: &BootstrapListener,
    deadline: Instant,
) -> Result<BootstrapStream, String> {
    match listener.accept_authenticated_until(deadline, &IgnoreBootstrapRejections) {
        Ok(BootstrapAdmission::Authenticated(stream)) => Ok(stream),
        Ok(BootstrapAdmission::DeadlineElapsed) => {
            Err("generated main did not authenticate before the admission deadline".to_owned())
        }
        Ok(BootstrapAdmission::Cancelled) => {
            Err("generated-main admission was cancelled".to_owned())
        }
        Err(error) => Err(format!("accept generated-main app-link: {error}")),
    }
}

fn wait_for_output(child: ObservedChild, timeout: Duration) -> Result<Output, String> {
    child.wait_for_output(timeout)
}

#[cfg(unix)]
fn contains_stdout_marker(stdout: &[u8], marker: &str) -> bool {
    String::from_utf8_lossy(stdout)
        .lines()
        .any(|line| line == marker)
}

#[cfg(unix)]
fn marker_before_deadline(
    stdout: &[u8],
    marker: &str,
    observed_at: Instant,
    deadline: Instant,
) -> bool {
    observed_at < deadline && contains_stdout_marker(stdout, marker)
}

fn output_diagnostics(output: &Output) -> String {
    format!(
        "status={:?} stdout={} stderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn finish_lifecycle_fixture(
    server: thread::JoinHandle<Result<(), String>>,
    child: ObservedChild,
    child_timeout: Duration,
) -> Result<Output, String> {
    let child_result = wait_for_output(child, child_timeout);
    match (server.join(), child_result) {
        (Ok(Ok(())), output) => output,
        (Ok(Err(server_error)), Ok(output)) => Err(format!(
            "wire server failed: {server_error}; child {}",
            output_diagnostics(&output)
        )),
        (Ok(Err(server_error)), Err(child_error)) => {
            Err(format!("wire server failed: {server_error}; {child_error}"))
        }
        (Err(_), Ok(output)) => Err(format!(
            "wire server panicked; child {}",
            output_diagnostics(&output)
        )),
        (Err(_), Err(child_error)) => Err(format!("wire server panicked; {child_error}")),
    }
}

fn fixture_admission_deadline() -> Instant {
    Instant::now() + Duration::from_secs(10)
}

fn send_ready_then_reply_to_stock_echo<S: Read + Write>(stream: &mut S) -> CorrelationId {
    let ready = keld_ipc::codec::encode(&LifecycleEvent::Ready).expect("encode Ready");
    write_frame(
        stream,
        FrameKind::Event,
        0,
        LIFECYCLE_CHANNEL,
        CorrelationId(0),
        &ready,
    )
    .expect("send Ready before Echo Reply");

    let (echo_header, echo_payload) = read_frame(stream).expect("read Echo Call");
    assert_eq!(echo_header.kind, FrameKind::Call);
    assert_eq!(echo_header.flags, 0);
    assert_eq!(echo_header.channel, ECHO_CHANNEL);
    assert_ne!(echo_header.corr, CorrelationId(0));
    let request: EchoRequest = keld_ipc::codec::decode(&echo_payload).expect("decode Echo");
    assert_eq!(request.message, "keld");
    assert_eq!(request.count, 1);
    let echo_reply = keld_ipc::codec::encode(&EchoResponse {
        message: request.message,
        count: request.count,
    })
    .expect("encode Echo Reply");
    write_frame(
        stream,
        FrameKind::Reply,
        0,
        ECHO_CHANNEL,
        echo_header.corr,
        &echo_reply,
    )
    .expect("send Echo Reply");
    echo_header.corr
}

fn spawn_generated_main(project: &Path, link: &str) -> ObservedChild {
    spawn_generated_main_with(project, link, OsStr::new("bun"), false)
}

fn spawn_generated_main_with(
    project: &Path,
    link: &str,
    executable: &OsStr,
    preserve_input_spelling: bool,
) -> ObservedChild {
    let (mut command, output_root) =
        generated_main_command(project, link, executable, preserve_input_spelling);
    spawn_observed(&mut command, &output_root)
}

fn generated_main_command(
    project: &Path,
    link: &str,
    executable: &OsStr,
    preserve_input_spelling: bool,
) -> (Command, PathBuf) {
    let project = if preserve_input_spelling {
        project.to_path_buf()
    } else {
        std::fs::canonicalize(project).expect("canonical generated project")
    };
    let main = project.join("src/main.ts");
    let mut command = Command::new(executable);
    command
        .arg("run")
        .arg(&main)
        .current_dir(&project)
        .env("KELD_APP_LINK", link);
    if preserve_input_spelling {
        command
            .env("KELD185_LAUNCH_MAIN", &main)
            .env("KELD185_LAUNCH_CWD", &project);
    }
    (command, project)
}

fn add_entrypoint_diagnostic(project: &Path) {
    const GUARD: &str = "if (import.meta.main) {";
    const DIAGNOSTIC: &str = r#"console.error("KEL185_ENTRYPOINT_DIAGNOSTIC " + JSON.stringify({
  schema: "kel185-entrypoint-diagnostic/v1",
  bunMain: Bun.main,
  bunVersion: Bun.version,
  bunRevision: Bun.revision,
  execPath: process.execPath,
  pid: process.pid,
  cwd: process.cwd(),
  argv: process.argv,
  launchMain: process.env.KELD185_LAUNCH_MAIN,
  launchCwd: process.env.KELD185_LAUNCH_CWD,
  importMetaMain: import.meta.main,
  importMetaPath: import.meta.path,
  keldAppLinkPresent: typeof process.env.KELD_APP_LINK === "string" && process.env.KELD_APP_LINK.length > 0,
}));

"#;
    let main_path = project.join("src/main.ts");
    let main = std::fs::read_to_string(&main_path).expect("read generated main");
    assert_eq!(
        main.matches(GUARD).count(),
        1,
        "generated main must have one entrypoint guard"
    );
    std::fs::write(
        &main_path,
        main.replacen(GUARD, &format!("{DIAGNOSTIC}{GUARD}"), 1),
    )
    .expect("write diagnostic generated main");
}

const ENTRYPOINT_DIAGNOSTIC_PREFIX: &str = "KEL185_ENTRYPOINT_DIAGNOSTIC ";

fn capture_entrypoint_identity(project: &Path) -> (Output, Result<(), String>, serde_json::Value) {
    let listener = BootstrapListener::bind().expect("bind app-link");
    let link = listener.app_link();
    let admission_deadline = Instant::now() + Duration::from_secs(2);
    let server =
        thread::spawn(move || accept_generated_main(&listener, admission_deadline).map(|_| ()));
    let child = spawn_generated_main_with(project, &link, OsStr::new("bun"), true);
    let output = wait_for_output(child, Duration::from_secs(4)).expect("bounded diagnostic child");
    let admission = server.join().expect("diagnostic server thread");

    let stderr = String::from_utf8_lossy(&output.stderr);
    let record = stderr
        .lines()
        .find_map(|line| line.strip_prefix(ENTRYPOINT_DIAGNOSTIC_PREFIX));
    assert!(
        record.is_some(),
        "diagnostic record missing from file-backed stderr; child {}",
        output_diagnostics(&output)
    );
    let record = record.expect("record presence asserted");
    let parsed = serde_json::from_str(record);
    assert!(
        parsed.is_ok(),
        "invalid entrypoint JSON: {}; raw_record={record:?}; child {}",
        parsed.as_ref().expect_err("parse failure asserted"),
        output_diagnostics(&output)
    );
    let record = parsed.expect("entrypoint JSON validity asserted");
    (output, admission, record)
}

#[cfg(windows)]
fn windows_short_path(path: &Path) -> PathBuf {
    let script = path.join("kel185-short-path.cmd");
    std::fs::write(&script, "@for %%I in (\"%~1\") do @echo %%~sI\r\n")
        .expect("write short-path query script");
    let output = Command::new("cmd.exe")
        .args(["/D", "/C"])
        .arg(&script)
        .arg(path)
        .output()
        .expect("run GetShortPathName command expansion");
    assert!(
        output.status.success(),
        "short-path query failed: {}",
        output_diagnostics(&output)
    );
    let short = String::from_utf8(output.stdout).expect("short path is UTF-8");
    let short = short.trim();
    assert!(!short.is_empty(), "short-path query returned no path");
    PathBuf::from(short)
}

const NO_CLIENT_ADMISSION_CHILD: &str = "created_template_server_admission_without_client_child";

/// The lifecycle wire fixture must report a generated-main launch/admission
/// failure instead of leaving its server worker blocked for the test binary's
/// lifetime. The child isolates the deliberately absent client so the parent
/// can reap the current unbounded implementation with an independent kill switch.
#[test]
fn created_template_server_admission_without_client_is_bounded() {
    let output_dir = tempfile::tempdir().expect("no-client output tempdir");
    let test_binary = std::env::current_exe().expect("current bun_echo test binary");
    let child = spawn_observed(
        Command::new(test_binary).args([
            "--exact",
            NO_CLIENT_ADMISSION_CHILD,
            "--ignored",
            "--nocapture",
        ]),
        output_dir.path(),
    );

    let output = wait_for_output(child, Duration::from_secs(2))
        .expect("no-client admission fixture must terminate with a bounded result");
    assert!(
        output.status.success(),
        "no-client admission fixture failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[ignore = "spawned only by the bounded no-client admission parent"]
fn created_template_server_admission_without_client_child() {
    let listener = BootstrapListener::bind().expect("bind no-client app-link");
    let error = accept_generated_main(&listener, Instant::now() + Duration::from_millis(250))
        .expect_err("no-client admission must report its absolute deadline");
    assert!(error.contains("admission deadline"), "{error}");
}

/// A generated main that exits before authenticating must leave its status and
/// stderr in every KEL-185 lifecycle fixture failure path.
#[test]
fn created_template_pre_auth_failure_preserves_child_diagnostics() {
    const MARKER: &str = "KEL185_PREAUTH_FAILURE";

    for path in ["last-window-closed", "stalled-frame", "early-close"] {
        let dir = tempfile::tempdir().expect("tempdir");
        create_project(dir.path(), "app").expect("create");
        let project = dir.path().join("app");
        std::fs::write(
            project.join("src/main.ts"),
            format!("console.error({MARKER:?}); process.exit(23);\n"),
        )
        .expect("write pre-auth failure main");

        let listener = BootstrapListener::bind().expect("bind app-link");
        let link = listener.app_link();
        let admission_deadline = Instant::now() + Duration::from_millis(250);
        let server = thread::spawn(move || {
            accept_generated_main(&listener, admission_deadline)
                .map(|_| ())
                .map_err(|error| format!("{path}: {error}"))
        });
        let child = spawn_generated_main(&project, &link);

        let error = finish_lifecycle_fixture(server, child, Duration::from_secs(2))
            .expect_err("pre-auth failure is not a successful lifecycle session");
        assert!(error.contains(path), "{error}");
        assert!(error.contains("status=Some(23)"), "{error}");
        assert!(error.contains(MARKER), "{error}");
    }
}

/// Diagnostic-only fixture for the hosted Windows zero-output exit. The three
/// lifecycle wire tests below remain untouched stock generators, so this
/// record cannot make their acceptance pass. A false entrypoint flag fails
/// with the redacted identity record captured through the same file-backed path.
#[test]
fn created_template_entrypoint_identity_precedes_the_main_guard() {
    let dir = tempfile::tempdir().expect("tempdir");
    create_project(dir.path(), "app").expect("create");
    let project = dir.path().join("app");
    add_entrypoint_diagnostic(&project);

    let (output, admission, record) = capture_entrypoint_identity(&project);
    let evidence = || format!("identity={record}; child {}", output_diagnostics(&output));
    assert_eq!(
        record["schema"],
        "kel185-entrypoint-diagnostic/v1",
        "{}",
        evidence()
    );
    assert_eq!(record["keldAppLinkPresent"], true, "{}", evidence());
    assert!(
        record["bunMain"].as_str().is_some_and(|v| !v.is_empty()),
        "{}",
        evidence()
    );
    assert!(
        record["bunVersion"].as_str().is_some_and(|v| !v.is_empty()),
        "{}",
        evidence()
    );
    assert!(
        record["bunRevision"]
            .as_str()
            .is_some_and(|v| !v.is_empty()),
        "{}",
        evidence()
    );
    assert!(
        record["execPath"].as_str().is_some_and(|v| !v.is_empty()),
        "{}",
        evidence()
    );
    assert!(
        record["pid"].as_u64().is_some_and(|pid| pid > 0),
        "{}",
        evidence()
    );
    assert!(
        record["cwd"].as_str().is_some_and(|v| !v.is_empty()),
        "{}",
        evidence()
    );
    assert!(
        record["argv"].as_array().is_some_and(|v| !v.is_empty()),
        "{}",
        evidence()
    );
    assert!(
        record["importMetaPath"]
            .as_str()
            .is_some_and(|v| !v.is_empty()),
        "{}",
        evidence()
    );
    assert_eq!(
        record["importMetaMain"],
        true,
        "generated entrypoint guard would be skipped; {}",
        evidence()
    );
    assert!(
        admission.is_ok(),
        "main=true diagnostic child did not authenticate: {}; {}",
        admission.as_ref().expect_err("admission failure asserted"),
        evidence()
    );
    println!("{ENTRYPOINT_DIAGNOSTIC_PREFIX}{record}");
}

/// Runs the real Rust launch/file-capture path against two spellings of the
/// same generated project. A short-name mismatch must fail with both Bun path
/// identities before any canonicalization change is considered.
#[cfg(windows)]
#[test]
#[ignore = "requires an explicit Windows temp root with a distinct 8.3 short alias"]
fn created_template_entrypoint_matches_through_a_short_path_alias() {
    let dir = tempfile::tempdir().expect("tempdir");
    create_project(dir.path(), "app").expect("create");
    let project = dir.path().join("app");
    add_entrypoint_diagnostic(&project);
    let short_project = windows_short_path(&project);
    assert_ne!(short_project, project, "8.3 alias is unavailable");
    let canonical_short = std::fs::canonicalize(&short_project);
    assert!(
        canonical_short.is_ok(),
        "canonical short project {short_project:?}: {}",
        canonical_short
            .as_ref()
            .expect_err("canonicalization failure asserted")
    );
    assert_eq!(
        canonical_short.expect("short path canonicalization asserted"),
        std::fs::canonicalize(&project).expect("canonical long project"),
        "long and short paths must identify the same project"
    );

    for (label, path) in [
        ("long", project.as_path()),
        ("short", short_project.as_path()),
    ] {
        let (output, admission, record) = capture_entrypoint_identity(path);
        let evidence = format!(
            "{label} identity={record}; child {}",
            output_diagnostics(&output)
        );
        let expected_main = path.join("src/main.ts");
        assert_eq!(
            record["launchMain"],
            expected_main.to_string_lossy().as_ref(),
            "{label} diagnostic must retain the supplied argv spelling: {evidence}"
        );
        assert_eq!(
            record["launchCwd"],
            path.to_string_lossy().as_ref(),
            "{label} diagnostic must retain the supplied cwd spelling: {evidence}"
        );
        assert_eq!(record["importMetaMain"], true, "{evidence}");
        assert_eq!(record["bunMain"], record["importMetaPath"], "{evidence}");
        assert!(
            admission.is_ok(),
            "{label} admission failed: {}; {evidence}",
            admission.as_ref().expect_err("admission failure asserted")
        );
        println!("{label} {ENTRYPOINT_DIAGNOSTIC_PREFIX}{record}");
    }
}

/// The command child observes argv and launch metadata independently of the
/// helper's implementation. This lexical spelling control is CI plumbing only;
/// it does not simulate or claim a Windows 8.3 alias.
#[cfg(unix)]
#[test]
fn generated_main_launch_preserves_supplied_path_spelling() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("tempdir");
    create_project(dir.path(), "app").expect("create");
    let project = dir.path().join("app").join("..").join("app");
    let canonical = std::fs::canonicalize(&project).expect("canonical generated project");
    assert_ne!(project, canonical, "control spelling must be distinct");

    let recorder = dir.path().join("record-bun");
    std::fs::write(
        &recorder,
        "#!/bin/sh\ngate=\nprintf 'KELD669_STARTED\\n'\nIFS= read -r gate || exit 64\n[ \"$gate\" = RECORD ] || exit 65\nprintf 'main=%s\\n' \"$2\"\nprintf 'launch_main=%s\\n' \"$KELD185_LAUNCH_MAIN\"\nprintf 'launch_cwd=%s\\n' \"$KELD185_LAUNCH_CWD\"\nprintf 'runtime_cwd=%s\\n' \"$(pwd -P)\"\nprintf 'KELD669_COMPLETE\\n'\n",
    )
    .expect("write process-boundary recorder");
    let mut permissions = std::fs::metadata(&recorder)
        .expect("recorder metadata")
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&recorder, permissions).expect("make recorder executable");

    let (mut command, output_root) =
        generated_main_command(&project, "unused-app-link", recorder.as_os_str(), true);
    command.stdin(Stdio::piped());
    let mut child = spawn_observed(&mut command, &output_root);
    let deadline = Instant::now() + Duration::from_secs(2);
    child
        .wait_for_stdout_marker("KELD669_STARTED", deadline)
        .expect("recorder interpreter reached its first marker");
    let mut gate = child
        .child
        .as_mut()
        .expect("retained recorder")
        .stdin
        .take()
        .expect("owned recorder release pipe");
    writeln!(gate, "RECORD").expect("release the recorder after its start observation");
    drop(gate);
    let output = child
        .wait_for_output_until(deadline)
        .expect("bounded command recorder after observed start");
    assert!(output.status.success(), "recorder failed: {output:?}");
    let stdout = String::from_utf8(output.stdout).expect("recorder stdout is UTF-8");
    assert!(
        stdout.lines().any(|line| line == "KELD669_COMPLETE"),
        "recorder exited without completing its records: {stdout}"
    );
    let expected_main = project.join("src/main.ts");
    let expected_main_line = format!("main={}", expected_main.display());
    assert!(
        stdout
            .lines()
            .any(|line| line == expected_main_line.as_str()),
        "actual child argv lost the supplied entry spelling: {stdout}"
    );
    let expected_launch_main_line = format!("launch_main={}", expected_main.display());
    assert!(
        stdout
            .lines()
            .any(|line| line == expected_launch_main_line.as_str()),
        "diagnostic launch entry input lost the supplied spelling: {stdout}"
    );
    let expected_launch_cwd_line = format!("launch_cwd={}", project.display());
    assert!(
        stdout
            .lines()
            .any(|line| line == expected_launch_cwd_line.as_str()),
        "diagnostic launch cwd input lost the supplied spelling: {stdout}"
    );
    let expected_runtime_cwd_line = format!("runtime_cwd={}", canonical.display());
    assert!(
        stdout
            .lines()
            .any(|line| line == expected_runtime_cwd_line.as_str()),
        "runtime cwd should report the normalized directory identity: {stdout}"
    );
}

#[test]
fn bun_main_runs_ipc_echo_with_unique_fields() {
    let dir = tempfile::tempdir().expect("tempdir");
    let main_ts = dir.path().join("main.ts");
    std::fs::write(
        &main_ts,
        r#"
const link = process.env.KELD_APP_LINK;
if (!link) {
  console.error("KELD-CLI-010: KELD_APP_LINK is unset");
  process.exit(1);
}
const keld = process.env.KELD_BIN ?? "keld";
const message = process.env.KELD_ECHO_MESSAGE;
const count = process.env.KELD_ECHO_COUNT;
if (!message || !count) {
  console.error("KELD-CLI-011: KELD_ECHO_MESSAGE/COUNT unset");
  process.exit(1);
}
const proc = Bun.spawn(
  [keld, "ipc-client", "echo", "--link", link, "--message", message, "--count", count],
  { stdout: "inherit", stderr: "inherit", env: process.env },
);
const code = await proc.exited;
if (code !== 0) process.exit(code);
console.log("kel30: main process ready (IPC echo ok)");
"#,
    )
    .expect("write main.ts");

    let (ready_tx, ready_rx) = mpsc::channel();
    let server = EchoServer::start(&ready_tx).expect("bind echo server");
    ready_rx.recv().expect("server ready");
    let link = server.link();

    let unique = format!("kel30-{}", std::process::id());
    let keld_bin = env!("CARGO_BIN_EXE_keld");
    let output = Command::new("bun")
        .arg("run")
        .arg(&main_ts)
        .env("KELD_APP_LINK", &link)
        .env("KELD_BIN", keld_bin)
        .env("KELD_ECHO_MESSAGE", &unique)
        .env("KELD_ECHO_COUNT", "9")
        .output()
        .expect("spawn bun");

    server.join().expect("server join");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "bun failed: stdout={stdout} stderr={stderr}"
    );
    assert!(
        stdout.contains(&format!("ipc-echo ok: message={unique:?} count=9")),
        "missing typed echo fields in stdout={stdout}"
    );
    assert!(
        stdout.contains("main process ready"),
        "missing ready line in stdout={stdout}"
    );
    assert!(
        !stdout.contains("message=\"keld\" count=1"),
        "must not print the hardcoded demo payload: {stdout}"
    );
}

#[test]
fn ipc_echo_binary_prints_demo_fields() {
    let output = Command::new(env!("CARGO_BIN_EXE_keld"))
        .arg("ipc-echo")
        .output()
        .expect("spawn ipc-echo");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "ipc-echo failed: stdout={stdout} stderr={stderr}"
    );
    assert!(
        stdout.contains("ipc-echo ok: message=\"keld\" count=1"),
        "stdout={stdout}"
    );
}

#[test]
fn ipc_client_missing_link_is_cli_040() {
    let output = Command::new(env!("CARGO_BIN_EXE_keld"))
        .args(["ipc-client", "echo"])
        .output()
        .expect("spawn");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("KELD-CLI-040"), "{stderr}");
    assert!(stderr.contains("--link"), "{stderr}");
}

#[test]
fn ipc_client_link_flag_without_value_is_cli_040() {
    let output = Command::new(env!("CARGO_BIN_EXE_keld"))
        .args(["ipc-client", "echo", "--link"])
        .output()
        .expect("spawn");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("KELD-CLI-040"), "{stderr}");
    assert!(stderr.contains("requires a value"), "{stderr}");
}

#[test]
fn ipc_client_link_without_token_is_ipc_007() {
    let output = Command::new(env!("CARGO_BIN_EXE_keld"))
        .args([
            "ipc-client",
            "echo",
            "--link",
            "/no/such/keld-echo-kel30.sock",
        ])
        .output()
        .expect("spawn");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("KELD-IPC-007"), "{stderr}");
    assert!(
        !String::from_utf8_lossy(&output.stdout).contains("ipc-echo ok"),
        "must not print a fabricated reply"
    );
}

#[test]
fn ipc_client_missing_socket_is_ipc_001() {
    let hex = "11".repeat(32);
    #[cfg(unix)]
    let link = format!("/no/such/keld-echo-kel30.sock#{hex}");
    #[cfg(windows)]
    let link = format!("1#{hex}");
    let output = Command::new(env!("CARGO_BIN_EXE_keld"))
        .args([
            "ipc-client",
            "echo",
            "--link",
            &link,
            "--message",
            "should-not-echo",
            "--count",
            "3",
        ])
        .output()
        .expect("spawn");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("KELD-IPC-001"), "{stderr}");
    assert!(
        !String::from_utf8_lossy(&output.stdout).contains("should-not-echo"),
        "must not print a fabricated reply"
    );
}

#[test]
fn created_template_main_runs_ipc_echo() {
    let dir = tempfile::tempdir().expect("tempdir");
    create_project(dir.path(), "app").expect("create");
    let project = dir.path().join("app");

    // Template stays alive for the host window; `run_dev_echo` awaits the
    // ready marker then reaps (KEL-30). Do not `.output()` the stay-alive child.
    let result = keld_cli::dev::run_dev_echo(&project).expect("dev echo");
    let stdout = result.stdout;
    assert!(
        stdout.contains("ipc-echo ok: message=\"keld\" count=1"),
        "template must speak kipc echo: stdout={stdout}"
    );
    assert!(
        stdout.contains("app: main process ready (IPC echo ok)"),
        "substituted project name missing: stdout={stdout}"
    );
    assert!(
        !stdout.contains("{{name}}"),
        "unsubstituted template leaked: stdout={stdout}"
    );
}

/// KEL-185 regression: the untouched generated main must consume the host's
/// lifecycle event and answer Quit on its already-authenticated app-link.
///
/// The Rust server is the wire oracle. It deliberately sends `Ready` before
/// the Echo Reply, then requires `LastWindowClosed`, a correlated `Quit`, its
/// Reply, and EOF. A second `HELLO`, a competing reader, or the old permanent
/// park fails at the exact frame where it appears. The timeout only reaps a faulty child.
#[test]
fn created_template_quits_after_last_window_closed_on_the_same_link() {
    let dir = tempfile::tempdir().expect("tempdir");
    create_project(dir.path(), "app").expect("create");
    let project = dir.path().join("app");

    let listener = BootstrapListener::bind().expect("bind app-link");
    let link = listener.app_link();
    let admission_deadline = fixture_admission_deadline();
    let server = thread::spawn(move || -> Result<(), String> {
        let mut stream = accept_generated_main(&listener, admission_deadline)?;
        stream
            .set_app_link_deadlines(Some(APP_LINK_IO_DEADLINE))
            .expect("set app-link deadlines");

        let echo_corr = send_ready_then_reply_to_stock_echo(&mut stream);

        // Window lifetime is intentionally longer than the request/reply I/O
        // deadline. The timeout is the contract measurement: no message is
        // expected, and the sender stays live so disconnect cannot satisfy it.
        let (_idle_guard, idle_window) = mpsc::channel::<()>();
        assert!(matches!(
            idle_window.recv_timeout(APP_LINK_IO_DEADLINE + Duration::from_millis(250)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));

        let ping_channel = ChannelId::for_test(91);
        let ping_corr = CorrelationId(0x185);
        write_frame(
            &mut stream,
            FrameKind::Ping,
            0,
            ping_channel,
            ping_corr,
            &[],
        )
        .expect("send lifecycle liveness Ping");
        let (ping_header, ping_payload) = read_frame(&mut stream).expect("read echoed Ping");
        assert_eq!(ping_header.kind, FrameKind::Ping);
        assert_eq!(ping_header.flags, 0);
        assert_eq!(ping_header.channel, ping_channel);
        assert_eq!(ping_header.corr, ping_corr);
        assert_eq!(ping_payload, [] as [u8; 0]);

        let closed =
            keld_ipc::codec::encode(&LifecycleEvent::LastWindowClosed).expect("encode close");
        write_frame(
            &mut stream,
            FrameKind::Event,
            0,
            LIFECYCLE_CHANNEL,
            CorrelationId(0),
            &closed,
        )
        .expect("send LastWindowClosed");

        let (quit_header, quit_payload) = read_frame(&mut stream).expect("read Quit Call");
        assert_eq!(quit_header.kind, FrameKind::Call, "no second HELLO");
        assert_eq!(quit_header.flags, 0);
        assert_eq!(quit_header.channel, LIFECYCLE_CHANNEL);
        assert_ne!(quit_header.corr, CorrelationId(0));
        assert_ne!(quit_header.corr, echo_corr);
        let request: LifecycleRequest =
            keld_ipc::codec::decode(&quit_payload).expect("decode Quit Call");
        assert_eq!(request, LifecycleRequest::Quit);
        let quit_reply =
            keld_ipc::codec::encode(&LifecycleResponse::Quit).expect("encode Quit Reply");
        write_frame(
            &mut stream,
            FrameKind::Reply,
            0,
            LIFECYCLE_CHANNEL,
            quit_header.corr,
            &quit_reply,
        )
        .expect("send correlated Quit Reply");

        let mut trailing = [0_u8; 1];
        assert_eq!(
            stream.read(&mut trailing).expect("read client EOF"),
            0,
            "client must close after consuming the Quit Reply"
        );
        Ok(())
    });

    let child = spawn_generated_main(&project, &link);
    let output = finish_lifecycle_fixture(server, child, Duration::from_secs(10))
        .expect("generated main must exit");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "generated main failed: stdout={stdout} stderr={stderr}"
    );
    assert!(
        stdout.contains("ipc-echo ok: message=\"keld\" count=1"),
        "{stdout}"
    );
    assert!(
        stdout.contains("app: main process ready (IPC echo ok)"),
        "{stdout}"
    );
}

/// A peer that starts a lifecycle frame and then stalls must not turn the
/// idle-event exception into an unbounded read. The first header byte starts
/// the adapter's absolute frame deadline; Bun must fail and close the link.
#[test]
fn created_template_rejects_a_stalled_lifecycle_frame() {
    let dir = tempfile::tempdir().expect("tempdir");
    create_project(dir.path(), "app").expect("create");
    let project = dir.path().join("app");

    let listener = BootstrapListener::bind().expect("bind app-link");
    let link = listener.app_link();
    let admission_deadline = fixture_admission_deadline();
    let server = thread::spawn(move || -> Result<(), String> {
        let mut stream = accept_generated_main(&listener, admission_deadline)?;
        stream
            .set_app_link_deadlines(Some(APP_LINK_IO_DEADLINE))
            .expect("set app-link deadlines");
        send_ready_then_reply_to_stock_echo(&mut stream);

        let header = FrameHeader {
            kind: FrameKind::Event,
            flags: 0,
            channel: LIFECYCLE_CHANNEL,
            corr: CorrelationId(0),
            len: 1,
        }
        .encode();
        stream
            .write_all(&header[..1])
            .expect("send first byte of a lifecycle frame");
        stream
            .flush()
            .expect("make the stalled frame byte observable");
        stream
            .set_app_link_read_deadline(Some(APP_LINK_IO_DEADLINE + Duration::from_secs(2)))
            .expect("bound EOF observation");
        let mut trailing = [0_u8; 1];
        assert_eq!(
            stream
                .read(&mut trailing)
                .expect("client closes after frame timeout"),
            0,
            "timed-out client must close its app-link"
        );
        Ok(())
    });

    let child = spawn_generated_main(&project, &link);
    let output = finish_lifecycle_fixture(server, child, Duration::from_secs(10))
        .expect("bounded client failure");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "stalled frame must fail: {stderr}"
    );
    assert!(stderr.contains("KELD-IPC-006"), "{stderr}");
}

/// Peer close while the stock app is waiting for a lifecycle Event remains a
/// hard link failure. It must reject and reap rather than returning to a park.
#[test]
fn created_template_reaps_after_early_lifecycle_link_close() {
    let dir = tempfile::tempdir().expect("tempdir");
    create_project(dir.path(), "app").expect("create");
    let project = dir.path().join("app");

    let listener = BootstrapListener::bind().expect("bind app-link");
    let link = listener.app_link();
    let admission_deadline = fixture_admission_deadline();
    let server = thread::spawn(move || -> Result<(), String> {
        let mut stream = accept_generated_main(&listener, admission_deadline)?;
        stream
            .set_app_link_deadlines(Some(APP_LINK_IO_DEADLINE))
            .expect("set app-link deadlines");
        send_ready_then_reply_to_stock_echo(&mut stream);
        Ok(())
    });

    let child = spawn_generated_main(&project, &link);
    let output = finish_lifecycle_fixture(server, child, Duration::from_secs(5))
        .expect("bounded client failure");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "early close must fail: {stderr}");
    assert!(stderr.contains("KELD-IPC-001"), "{stderr}");
}

/// #528 T3: a created app cannot reach the `WorkerLink` test hooks. Its staged
/// transport defines `KELD_KIPC_RELEASE`, so importing it registers no hook
/// seam. *Control:* the in-repo canonical transport, which leaves the constant
/// undefined, does register it.
#[test]
fn created_transport_registers_no_test_hook_seam() {
    let dir = tempfile::tempdir().expect("tempdir");
    create_project(dir.path(), "app").expect("create");
    let probe = |transport: &Path| -> String {
        let script = dir.path().join("seam-probe.ts");
        std::fs::write(
            &script,
            format!(
                "await import({});\nconsole.log(Symbol.for(\"keld.kipc.worker-link-test-seam/v1\") in globalThis);\n",
                serde_json::to_string(&transport.display().to_string()).expect("probe path")
            ),
        )
        .expect("write seam probe");
        let output = Command::new("bun")
            .arg(&script)
            .output()
            .expect("bun must be on PATH (same contract as bun_echo)");
        assert!(output.status.success(), "{}", output_diagnostics(&output));
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    };
    assert_eq!(
        probe(&dir.path().join("app/src/kipc-transport.ts")),
        "false",
        "a created app's transport must not register the test-hook seam"
    );
    assert_eq!(
        probe(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../packages/@keld/kipc/src/transport.ts")
        ),
        "true",
        "control: the canonical transport keeps the seam for in-repo tests"
    );
}

#[test]
fn kipc_ts_golden_vectors_pass_under_bun_test() {
    let hello = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/hello");
    let output = Command::new("bun")
        .args(["test", "src/kipc.test.ts"])
        .current_dir(&hello)
        .output()
        .expect("bun must be on PATH (same contract as bun_echo)");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "kipc.ts golden vectors failed: stdout={stdout} stderr={stderr}"
    );
}

#[test]
fn created_template_session_two_echoes_on_one_connection() {
    let dir = tempfile::tempdir().expect("tempdir");
    create_project(dir.path(), "app").expect("create");
    let project = dir.path().join("app");
    std::fs::write(
        project.join("src/two.ts"),
        r#"
import { AppLinkSession } from "./kipc";

const link = process.env.KELD_APP_LINK;
if (!link) {
  console.error("KELD-CLI-010: KELD_APP_LINK is unset");
  process.exit(1);
}
const firstMsg = process.env.KELD_ECHO_A;
const secondMsg = process.env.KELD_ECHO_B;
if (!firstMsg || !secondMsg) {
  console.error("KELD-CLI-011: KELD_ECHO_A/B unset");
  process.exit(1);
}

const session = await AppLinkSession.connect(link);
try {
  const first = await session.echo({ message: firstMsg, count: 2 });
  const second = await session.echo({ message: secondMsg, count: 9 });
  console.log(`first=${JSON.stringify(first.message)}:${first.count}`);
  console.log(`second=${JSON.stringify(second.message)}:${second.count}`);
} finally {
  session.close();
}
"#,
    )
    .expect("write two.ts");

    let (ready_tx, ready_rx) = mpsc::channel();
    let server = EchoServer::start(&ready_tx).expect("bind echo server");
    ready_rx.recv().expect("server ready");
    let link = server.link();

    let unique_a = format!("kel30-a-{}", std::process::id());
    let unique_b = format!("kel30-b-{}", std::process::id());
    let output = Command::new("bun")
        .arg("run")
        .arg("src/two.ts")
        .current_dir(&project)
        .env("KELD_APP_LINK", &link)
        .env("KELD_ECHO_A", &unique_a)
        .env("KELD_ECHO_B", &unique_b)
        .output()
        .expect("spawn bun");

    server.join().expect("server join");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "two-call session failed: stdout={stdout} stderr={stderr}"
    );
    assert!(
        stdout.contains(&format!("first={unique_a:?}:2")),
        "missing first unique echo: stdout={stdout}"
    );
    assert!(
        stdout.contains(&format!("second={unique_b:?}:9")),
        "missing second unique echo: stdout={stdout}"
    );
    assert_ne!(unique_a, unique_b);
    // two.ts prints `first=${JSON.stringify(message)}:${count}` (same for second),
    // never `message=... count=...`. A demo-payload leak must match that format.
    assert!(
        !stdout.contains("first=\"keld\":1") && !stdout.contains("second=\"keld\":1"),
        "must not print the hardcoded demo payload: {stdout}"
    );
}

#[cfg(unix)]
#[test]
fn recorder_stdout_marker_requires_an_observation_before_cutoff() {
    const MARKER: &str = "KELD669_STARTED";
    let initial_stdout = b"recorder output\n";
    let final_stdout = b"recorder output\nKELD669_STARTED\nrecorder complete\n";
    let early = Instant::now();
    let deadline = early + Duration::from_secs(1);
    assert!(!contains_stdout_marker(initial_stdout, MARKER));
    assert!(marker_before_deadline(
        final_stdout,
        MARKER,
        early,
        deadline
    ));
    assert!(!marker_before_deadline(
        initial_stdout,
        MARKER,
        early,
        deadline
    ));
    assert!(!marker_before_deadline(
        final_stdout,
        MARKER,
        deadline,
        deadline
    ));
    assert!(!marker_before_deadline(
        final_stdout,
        MARKER,
        deadline + Duration::from_nanos(1),
        deadline
    ));
}

#[cfg(unix)]
#[test]
fn recorder_cached_exit_must_have_been_observed_before_cutoff() {
    for late in [false, true] {
        let dir = tempfile::tempdir().expect("cached exit recorder root");
        let start = Instant::now();
        let poll_deadline = start + Duration::from_secs(2);
        let deadline = if late { start } else { poll_deadline };
        let mut command = Command::new("/bin/sh");
        command.args([
            "-c",
            "printf 'cached stdout\\n'; printf 'cached stderr\\n' >&2; exit 7",
        ]);
        let mut child = spawn_observed(&mut command, dir.path());
        loop {
            if child.poll_child().expect("observe child exit").is_some() {
                break;
            }
            let remaining = poll_deadline.saturating_duration_since(Instant::now());
            assert!(!remaining.is_zero(), "fixture child did not exit");
            thread::park_timeout(remaining.min(Duration::from_millis(10)));
        }
        let outcome = child.wait_for_output_until(deadline);
        if late {
            let error = outcome.expect_err("cached late exit must not pass");
            assert!(error.contains("not observed before cutoff"), "{error}");
            assert!(error.contains("stdout=cached stdout"), "{error}");
            assert!(error.contains("stderr=cached stderr"), "{error}");
        } else {
            let output = outcome.expect("cached early exit");
            assert_eq!(output.status.code(), Some(7));
            assert_eq!(output.stdout, b"cached stdout\n");
            assert_eq!(output.stderr, b"cached stderr\n");
        }
    }
}

/// Independent control: start is observable while completion is still gated.
#[cfg(unix)]
#[test]
fn recorder_start_is_observed_before_parent_releases_completion() {
    let dir = tempfile::tempdir().expect("recorder handshake root");
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "gate=; printf 'KELD669_STARTED\\n'; IFS= read -r gate; [ \"$gate\" = RECORD ] || exit 65; printf 'KELD669_COMPLETE\\n'"])
        .stdin(Stdio::piped());
    let mut child = spawn_observed(&mut command, dir.path());
    let deadline = Instant::now() + Duration::from_secs(2);
    child
        .wait_for_stdout_marker("KELD669_STARTED", deadline)
        .expect("actual recorder start");
    assert!(
        child
            .child
            .as_mut()
            .expect("recorder child")
            .try_wait()
            .expect("probe held recorder")
            .is_none()
    );
    assert!(
        !String::from_utf8_lossy(&std::fs::read(&child.stdout_path).expect("started record"))
            .lines()
            .any(|line| line == "KELD669_COMPLETE")
    );
    let mut gate = child
        .child
        .as_mut()
        .expect("recorder child")
        .stdin
        .take()
        .expect("release pipe");
    writeln!(gate, "RECORD").expect("release held recorder");
    drop(gate);
    let output = child
        .wait_for_output_until(deadline)
        .expect("bounded recorder completion");
    assert!(output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line == "KELD669_COMPLETE")
    );
}

/// A real child can exit without readiness; an always-ready observer must fail.
#[cfg(unix)]
#[test]
fn recorder_exit_without_start_marker_preserves_exit_and_output() {
    let dir = tempfile::tempdir().expect("no-start recorder root");
    let mut command = Command::new("/bin/sh");
    command.args([
        "-c",
        "printf 'KELD669_EXIT_ONLY\\n'; printf 'KELD669_NO_START_DIAGNOSTIC\\n' >&2; exit 7",
    ]);
    let mut child = spawn_observed(&mut command, dir.path());
    let deadline = Instant::now() + Duration::from_secs(2);
    let error = child
        .wait_for_stdout_marker("KELD669_STARTED", deadline)
        .expect_err("a child that never reports STARTED cannot be ready");
    assert!(
        error.contains("exited before marker `KELD669_STARTED`"),
        "{error}"
    );
    assert!(error.contains("status=Some(7)"), "{error}");
    assert!(error.contains("stdout=KELD669_EXIT_ONLY"), "{error}");
    assert!(
        error.contains("stderr=KELD669_NO_START_DIAGNOSTIC"),
        "{error}"
    );
}

/// macOS process census independently checks Drop after a live missing-marker deadline.
#[cfg(target_os = "macos")]
#[test]
fn recorder_live_missing_marker_deadline_preserves_output_and_drop_reaps() {
    let dir = tempfile::tempdir().expect("live no-start recorder root");
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "printf 'KELD669_LIVE_%s\\n' \"$$\"; printf 'KELD669_HELD_DIAGNOSTIC_%s\\n' \"$$\" >&2; IFS= read -r gate",
        ])
        .stdin(Stdio::piped());
    let mut child = spawn_observed(&mut command, dir.path());
    let pid = child.child.as_ref().expect("owned live recorder").id();
    let deadline = Instant::now() + Duration::from_secs(2);
    let live = format!("KELD669_LIVE_{pid}");
    child
        .wait_for_stdout_marker(&live, deadline)
        .expect("actual child reached its live marker");
    let error = child
        .wait_for_stdout_marker("KELD669_STARTED", deadline)
        .expect_err("the held live recorder never supplies the requested marker");
    assert!(
        error.contains(&format!(
            "pid={pid} recorder marker `KELD669_STARTED` not observed before cutoff"
        )),
        "{error}"
    );
    assert!(
        Instant::now() >= deadline,
        "deadline failure preceded the shared deadline: {error}"
    );
    assert!(error.contains(&format!("stdout={live}")), "{error}");
    assert!(
        error.contains(&format!("stderr=KELD669_HELD_DIAGNOSTIC_{pid}")),
        "{error}"
    );
    assert!(
        child
            .child
            .as_mut()
            .expect("retained timed-out recorder")
            .try_wait()
            .expect("probe child before custody Drop")
            .is_none(),
        "the missing-marker observer must leave its live child in custody"
    );
    drop(child);
    let census = Command::new("/bin/ps")
        .args(["-p", &pid.to_string(), "-o", "pid="])
        .output()
        .expect("independent exact-PID census after Drop");
    assert_eq!(census.status.code(), Some(1), "{census:?}");
    assert!(census.stdout.is_empty(), "{census:?}");
    assert!(census.stderr.is_empty(), "{census:?}");
}

/// The child retains its output object even when its capture pathname is replaced.
#[cfg(unix)]
#[test]
fn held_recorder_capture_path_replacement_is_observed_as_object_mismatch() {
    use std::os::unix::fs::MetadataExt as _;

    let dir = tempfile::tempdir().expect("capture identity root");
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "printf 'KELD669_OBJECT_HELD\\n'; IFS= read -r gate; [ \"$gate\" = RECORD ] || exit 65",
        ])
        .stdin(Stdio::piped());
    let mut child = spawn_observed(&mut command, dir.path());
    let deadline = Instant::now() + Duration::from_secs(2);
    child
        .wait_for_stdout_marker("KELD669_OBJECT_HELD", deadline)
        .expect("actual held child output");
    assert!(
        child
            .poll_child()
            .expect("probe held capture child")
            .is_none(),
        "capture replacement control needs its actual child still in custody"
    );
    let original = child.capture_snapshot(CapturedStream::Stdout);
    assert_eq!(original.same_object, Some(true));
    let original_object = original.object.as_ref().expect("actual capture metadata");
    assert!(original_object.len() > 0);
    std::fs::rename(&child.stdout_path, dir.path().join("moved.stdout.log"))
        .expect("move only the capture pathname");
    File::create(&child.stdout_path).expect("create distinct empty capture pathname");
    let replaced = child.capture_snapshot(CapturedStream::Stdout);
    assert_eq!(replaced.same_object, Some(false));
    assert!(
        replaced
            .object
            .as_ref()
            .expect("retained object metadata")
            .len()
            > 0
    );
    let replacement_path = replaced.path.as_ref().expect("replacement path metadata");
    assert_eq!(replacement_path.len(), 0);
    let mut gate = child
        .child
        .as_mut()
        .expect("owned held recorder")
        .stdin
        .take()
        .expect("owned release pipe");
    writeln!(gate, "RECORD").expect("release held recorder after identity proof");
    drop(gate);
    let error = child
        .wait_for_stdout_marker("KELD669_OBJECT_ABSENT", deadline)
        .expect_err("the released recorder cannot report through its empty replacement path");
    let exited = error.contains("exited before marker `KELD669_OBJECT_ABSENT`");
    let expired =
        error.contains("recorder marker `KELD669_OBJECT_ABSENT` not observed before cutoff");
    assert!(exited || expired, "{error}");
    if exited {
        assert!(error.contains("last_try_wait=Some(Ok(Some("), "{error}");
    } else {
        assert!(
            error.contains("last_try_wait=Some(Ok(None))")
                || error.contains("last_try_wait=Some(Ok(Some("),
            "{error}"
        );
    }
    let observer = format!(
        "observation pid={} program=\"/bin/sh\" cwd=None spawn_duration=",
        child.pid
    );
    let object = format!(
        "stdout_capture=[object=dev={} ino={} ",
        original_object.dev(),
        original_object.ino()
    );
    let path = format!(
        " path=dev={} ino={} ",
        replacement_path.dev(),
        replacement_path.ino()
    );
    let fields = [
        observer.as_str(),
        "observation_elapsed=Some(",
        "counts=ObservationCounts { loops:",
        "reads:",
        "polls:",
        "bytes:",
        object.as_str(),
        path.as_str(),
        "same_object=Some(false)] stderr_capture=[",
    ];
    assert!(fields.iter().all(|field| error.contains(*field)), "{error}");
    let output = child
        .wait_for_output_until(deadline)
        .expect("bounded recorder exit");
    assert!(output.status.success(), "{output:?}");
}
