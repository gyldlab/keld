//! `keld dev` — staged-host delegation plus retained hello diagnostics.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, ErrorKind, Write};
#[cfg(windows)]
use std::io::{BufRead as _, BufReader};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::os::unix::process::CommandExt as _;
#[cfg(windows)]
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
use std::process::{Command, Stdio};
#[cfg(windows)]
use std::sync::mpsc;
#[cfg(windows)]
use std::thread;
use std::time::Duration;

use keld_core::{
    DEFAULT_HELLO_TITLE, DEFAULT_RENDERER, HostOwnedHelloSession, read_config_renderer,
    read_config_title,
};
use keld_runtime::RestartPolicy;
#[cfg(windows)]
use keld_runtime::windows_job::{
    WINDOWS_DEV_STAGE_CLEANUP_RELEASE_V1, WINDOWS_LAUNCH_GATE_ATTEMPT_JOB_V1,
    WINDOWS_LAUNCH_GATE_ENV, WindowsJobProcess, WindowsProcessJob, release_host_start_v1,
};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW};

use crate::boot::{ProjectOwnershipError, ensure_current_principal_owns};
use crate::doctor::{
    facade_mode_for_project, launch_check_ok, renderer_load_message, renderer_path_problem,
    run_checks,
};

pub use crate::doctor::RENDERER_LOAD_CODE;

#[cfg(windows)]
const WINDOWS_STAGE_CLEANUP_READY_TIMEOUT: Duration = Duration::from_secs(10);
#[cfg(windows)]
const WINDOWS_STAGE_CLEANUP_DIAGNOSTIC_LIMIT: usize = 8 * 1024;

/// Errors starting a dev session.
#[derive(Debug)]
pub enum DevError {
    /// Environment, project, or delegated-host failure already rendered with
    /// its own registered code and fix.
    Doctor(String),
    /// Child process or thread failure.
    Io(io::Error),
    /// The owner-private staged host could not be launched.
    StagedHostLaunch {
        /// Exact staged executable path passed to the OS.
        path: PathBuf,
        /// Primary process-spawn failure.
        source: io::Error,
        /// Secondary cleanup failure, when the launch directory could not be removed.
        cleanup: Option<io::Error>,
    },
    /// IPC or host failure surfaced as text.
    Runtime(String),
    /// The supervised app process died while the host owned the window
    /// (KEL-105). Rendered verbatim: `keld-core` already produced a
    /// `KELD-CORE-033` diagnostic carrying the crash and its fix, and
    /// appending `KELD-CLI-031`'s "re-run `keld doctor`" would contradict it.
    WindowPhase(String),
    /// Project renderer HTML could not be loaded.
    Renderer {
        /// Configured or defaulted relative path.
        path: PathBuf,
        /// Why loading failed.
        reason: &'static str,
    },
}

impl std::fmt::Display for DevError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // Both already carry a rendered, registered diagnostic with its
            // own fix; wrapping either in `KELD-CLI-031` would append a second,
            // contradicting one.
            Self::Doctor(msg) | Self::WindowPhase(msg) => write!(f, "{msg}"),
            Self::Io(e) => write!(
                f,
                "KELD-CLI-030: dev session I/O error — {e}. \
                 Check that `bun` is on PATH and the project files are readable."
            ),
            Self::StagedHostLaunch {
                path,
                source,
                cleanup,
            } => {
                write!(
                    f,
                    "KELD-CLI-050: staged host launch failed for `{}` — {source}.",
                    path.display()
                )?;
                if let Some(cleanup) = cleanup {
                    let launch_root = path.parent().unwrap_or(path);
                    write!(
                        f,
                        " Cleanup of `{}` also failed — {cleanup}.",
                        launch_root.display()
                    )?;
                }
                write!(
                    f,
                    " Verify that `keld` and `keld-host` came from the same installation and that the staged path is executable. If cleanup failed, remove only the named launch directory after confirming no staged process remains."
                )
            }
            Self::Runtime(msg) => write!(
                f,
                "KELD-CLI-031: dev session failed — {msg}. \
                 Re-run `keld doctor` and fix the reported checks."
            ),
            Self::Renderer { path, reason } => {
                write!(f, "{}", renderer_load_message(path, reason))
            }
        }
    }
}

impl std::error::Error for DevError {}

impl From<io::Error> for DevError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<keld_core::HelloSessionError> for DevError {
    fn from(value: keld_core::HelloSessionError) -> Self {
        let rendered = value.to_string();
        match value {
            keld_core::HelloSessionError::WindowPhase { .. } => Self::WindowPhase(rendered),
            keld_core::HelloSessionError::Io(_)
            | keld_core::HelloSessionError::Manifest(_)
            | keld_core::HelloSessionError::Profile(_)
            | keld_core::HelloSessionError::Runtime(_)
            | keld_core::HelloSessionError::Timeout { .. }
            | keld_core::HelloSessionError::MarkerPossiblyElided { .. } => Self::Runtime(rendered),
        }
    }
}

/// Outcome of the Bun echo half of `keld dev` (window is separate).
#[derive(Debug)]
pub struct DevEchoResult {
    /// Captured Bun stdout.
    pub stdout: String,
    /// App-link endpoint used for this session.
    pub link: String,
}

/// Finds an owner-controlled project root containing `keld.config.ts`, starting at `cwd`.
///
/// Discovery stops at the first ancestor not owned by the invoking OS principal.
/// If that boundary itself contains a Keld config, the ownership fault is
/// returned instead of being mistaken for an absent project.
///
/// # Errors
///
/// Returns [`ProjectOwnershipError`] (`KELD-CLI-049`) when a candidate project
/// directory or its config is not owned by the invoking principal, or its
/// owner cannot be inspected.
pub fn find_project_root(cwd: &Path) -> Result<Option<PathBuf>, ProjectOwnershipError> {
    find_project_root_with_owner_check(cwd, ensure_current_principal_owns)
}

fn find_project_root_with_owner_check<F>(
    cwd: &Path,
    mut owner_check: F,
) -> Result<Option<PathBuf>, ProjectOwnershipError>
where
    F: FnMut(&Path) -> Result<(), ProjectOwnershipError>,
{
    let mut dir = cwd.to_path_buf();
    loop {
        let config = dir.join("keld.config.ts");
        if let Err(error) = owner_check(&dir) {
            return if config.is_file() {
                Err(error)
            } else {
                Ok(None)
            };
        }
        if config.is_file() {
            owner_check(&config)?;
            return Ok(Some(dir));
        }
        if !dir.pop() {
            return Ok(None);
        }
    }
}

/// Window title for the hello slice: `keld.config.ts` `name`, else `"Keld"`.
#[must_use]
pub fn hello_title_for_project(project_root: &Path) -> String {
    read_config_title(project_root).unwrap_or_else(|| DEFAULT_HELLO_TITLE.to_owned())
}

/// HTML the hello window will render: the project's `renderer` file contents.
///
/// Defaults to [`DEFAULT_RENDERER`] (`index.html`) when the config omits `renderer`.
/// Paths must be relative to `project_root` with no `..` segment. Contents are
/// passed as inline HTML (`NavTarget::Html`); this is not a `file://` load.
///
/// # Errors
///
/// Returns [`DevError::Renderer`] (`KELD-CLI-035`) for a missing file or unsafe
/// path, or [`DevError::Io`] when the file exists but cannot be read.
pub fn load_dev_window_html(project_root: &Path) -> Result<String, DevError> {
    if facade_mode_for_project(project_root).map_err(DevError::Doctor)? {
        return Err(DevError::Doctor(String::from(
            "KELD-CLI-047: initialWindow: 'none' has no initial renderer. Use `keld dev` with the staged Host; the retained hello-window loader cannot create a facade-owned first window.",
        )));
    }
    let renderer =
        read_config_renderer(project_root).unwrap_or_else(|| DEFAULT_RENDERER.to_owned());
    let rel = validate_renderer_relpath(&renderer)?;
    let path = project_root.join(rel);
    match fs::read_to_string(&path) {
        Ok(html) => Ok(html),
        Err(e) if e.kind() == ErrorKind::NotFound => Err(DevError::Renderer {
            path: PathBuf::from(&renderer),
            reason: "file is missing",
        }),
        Err(e) => Err(e.into()),
    }
}

fn validate_renderer_relpath(renderer: &str) -> Result<&Path, DevError> {
    if let Some(reason) = renderer_path_problem(renderer) {
        return Err(DevError::Renderer {
            path: PathBuf::from(renderer.trim()),
            reason,
        });
    }
    Ok(Path::new(renderer.trim()))
}

fn doctor_or_err(project_root: &Path) -> Result<(), DevError> {
    report_checks(run_checks(Some(project_root)).into_iter())
}

fn report_checks(checks: impl Iterator<Item = crate::doctor::Check>) -> Result<(), DevError> {
    let checks: Vec<_> = checks.collect();
    if checks.iter().all(launch_check_ok) {
        return Ok(());
    }
    let mut msg = String::from("KELD-CLI-032: environment checks failed:\n");
    for check in &checks {
        let mark = if check.ok {
            "ok"
        } else if launch_check_ok(check) {
            "host admission required"
        } else {
            "FAIL"
        };
        let _ = writeln!(msg, "  [{mark}] {} — {}", check.label, check.detail);
    }
    Err(DevError::Doctor(msg))
}

fn staged_host_launch_error(
    path: PathBuf,
    source: io::Error,
    cleanup: Result<(), io::Error>,
) -> DevError {
    DevError::StagedHostLaunch {
        path,
        source,
        cleanup: cleanup.err(),
    }
}

/// Doctor checks, then one Bun IPC echo round-trip without opening a window.
///
/// Starts the host-owned app-link + supervised Bun, awaits the ready marker,
/// then reaps the child. The hello template stays alive until reaped (KEL-30).
///
/// # Errors
///
/// Returns [`DevError`] when checks fail, Bun cannot be spawned, or the
/// ready marker never appears.
pub fn run_dev_echo(project_root: &Path) -> Result<DevEchoResult, DevError> {
    doctor_or_err(project_root)?;
    let session = HostOwnedHelloSession::start_with_stdout_markers(
        project_root,
        project_root.join("src/main.ts"),
        RestartPolicy::default(),
        &["ipc-echo ok:", "main process ready"],
    )?;
    // Observable wire contract: HELLO + CALL/REPLY printed by the child.
    // Stock template also prints `{name}: main process ready`; crash-recovery
    // fixtures may only print `ipc-echo ok:`, so the second wait stays optional.
    session.wait_until_output_contains("ipc-echo ok:", Duration::from_secs(30))?;
    let _ = session.wait_until_output_contains("main process ready", Duration::from_secs(5));
    let captured = session.output();
    let stdout = captured.stdout.clone();
    let stderr = captured.stderr.clone();
    io::stdout().write_all(stdout.as_bytes())?;
    if let Some(notice) =
        keld_runtime::CapturedOutput::elision_notice(captured.stdout_dropped_bytes)
    {
        io::stdout().write_all(notice.as_bytes())?;
    }
    io::stderr().write_all(stderr.as_bytes())?;
    if let Some(notice) =
        keld_runtime::CapturedOutput::elision_notice(captured.stderr_dropped_bytes)
    {
        io::stderr().write_all(notice.as_bytes())?;
    }
    let link = session.link().to_owned();
    // The windowless echo contract is complete once the observable reply was
    // captured. A child that then ends itself with status zero is still
    // recorded by the supervisor, but it is not a failed echo run (KEL-116).
    session.shutdown_after_completed_work()?;
    Ok(DevEchoResult { stdout, link })
}

/// Runs `keld dev` in `project_root`.
///
/// On macOS, Linux, and Windows this compiles one owner-private stage and launches its no-flag
/// host with a private stdin liveness lease. The host owns the window,
/// authenticated app link, and Bun. Other platforms fail closed until their
/// KEL-96/T4 no-flag host slice lands.
///
/// # Errors
///
/// Returns [`DevError`] when checks, staging, host launch, Bun, or the window fails.
pub fn run_dev(project_root: &Path) -> Result<(), DevError> {
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    {
        run_dev_host(project_root)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        crate::boot::stage_dev_boot(project_root, Path::new(""))
            .map(|_| ())
            .map_err(|error| DevError::Doctor(error.to_string()))
    }
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn run_dev_host(project_root: &Path) -> Result<(), DevError> {
    let cli_executable = std::env::current_exe()?;
    let developer_host = cli_executable
        .parent()
        .ok_or_else(|| {
            DevError::Runtime(String::from(
                "the keld executable has no parent directory; install keld and keld-host together",
            ))
        })?
        .join(if cfg!(windows) {
            "keld-host.exe"
        } else {
            "keld-host"
        });
    #[cfg(windows)]
    let captured_graph = crate::boot::prepare_windows_dev_graph(project_root, &developer_host)
        .map_err(|error| DevError::Doctor(error.to_string()))?;
    #[cfg(windows)]
    let stage = if let Some(graph) = captured_graph {
        report_checks(
            crate::doctor::run_checks_with_captured_config(
                Some(project_root),
                Some(graph.doctor_config()),
            )
            .into_iter(),
        )?;
        graph.stage(&developer_host)
    } else {
        doctor_or_err(project_root)?;
        crate::boot::stage_dev_boot(project_root, &developer_host)
    };
    #[cfg(not(windows))]
    let stage = {
        doctor_or_err(project_root)?;
        crate::boot::stage_dev_boot(project_root, &developer_host)
    };
    let stage = stage.map_err(|error| DevError::Doctor(error.to_string()))?;
    let stage_root = stage.root().to_owned();
    let staged_host = stage.host().to_owned();
    #[cfg(windows)]
    let attempt_job = WindowsProcessJob::create().map_err(|error| {
        DevError::Runtime(format!(
            "KELD-CLI-049: could not create Windows host-attempt Job: {error}"
        ))
    })?;
    let mut command = Command::new(&staged_host);
    command
        .current_dir(stage.root())
        .env("KELD_DEV_LEASE", "stdin-v1")
        .stdin(Stdio::piped())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    #[cfg(windows)]
    command.env(WINDOWS_LAUNCH_GATE_ENV, WINDOWS_LAUNCH_GATE_ATTEMPT_JOB_V1);
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    command.process_group(0);
    // The terminal interrupts the CLI; its closed lease must let the host
    // finish ordered shutdown and forward captured output. Windows starts a
    // new process group with Ctrl+C disabled, matching the Unix separation.
    #[cfg(windows)]
    command.creation_flags(CREATE_NEW_PROCESS_GROUP);
    let host = command.spawn();
    let mut host = match host {
        Ok(host) => host,
        Err(source) => {
            drop(stage);
            let cleanup = fs::remove_dir_all(&stage_root);
            return Err(staged_host_launch_error(staged_host, source, cleanup));
        }
    };
    let lease_writer = host.stdin.take().ok_or_else(|| {
        DevError::Runtime(String::from(
            "the staged host did not receive its private stdin lease",
        ))
    })?;
    #[cfg(windows)]
    let completion = finish_windows_dev_host(
        host,
        lease_writer,
        stage,
        stage_root.as_path(),
        &developer_host,
        attempt_job,
    )?;
    #[cfg(not(windows))]
    let status = {
        let status = host.wait()?;
        drop(lease_writer);
        drop(stage);
        status
    };
    #[cfg(target_os = "linux")]
    cleanup_linux_dev_stage(&stage_root)?;
    #[cfg(windows)]
    {
        windows_dev_host_terminal_result(&completion, &stage_root)
    }
    #[cfg(not(windows))]
    {
        dev_host_terminal_result(status)
    }
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn dev_host_terminal_result(status: std::process::ExitStatus) -> Result<(), DevError> {
    if status.success() {
        Ok(())
    } else {
        let message = format!(
            "KELD-CLI-048: staged no-flag host exited with {status}. \
             Fix the preceding host diagnostic, then re-run `keld dev`."
        );
        Err(DevError::Doctor(message))
    }
}

#[cfg(windows)]
fn windows_dev_host_terminal_result(
    completion: &WindowsDevHostCompletion,
    stage_root: &Path,
) -> Result<(), DevError> {
    dev_host_terminal_result(completion.status).map_err(|error| match error {
        DevError::Doctor(message) => {
            let original_len = message.len();
            let message = append_windows_owner_terminal_diagnostic(
                message,
                stage_root,
                completion.host_pid,
                completion.sentinel_pid,
                std::process::id(),
            );
            if message.len() == original_len {
                DevError::Doctor(message)
            } else {
                DevError::Doctor(append_windows_owner_birth_diagnostic(
                    message,
                    completion.host_creation_filetime,
                    completion.sentinel_birth,
                ))
            }
        }
        other => other,
    })
}

// Local first-party diagnostic only. The caller receives this value only after
// the unchanged normal cleanup and zero-Job checks return successfully.
// Process facts and the generated stage name are first-party correlation hints,
// not root-custody, independent observation or admission proof.
#[cfg(windows)]
struct WindowsDevHostCompletion {
    status: std::process::ExitStatus,
    host_pid: u32,
    host_creation_filetime: u64,
    sentinel_pid: u32,
    sentinel_birth: WindowsDiagnosticBirth,
}

#[cfg(windows)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowsDiagnosticBirth {
    Known(u64),
    Zero,
    QueryFailed,
    NotQueried,
}

#[cfg(windows)]
fn windows_sentinel_birth_if_failed<E>(
    status: std::process::ExitStatus,
    query: impl FnOnce() -> Result<u64, E>,
) -> WindowsDiagnosticBirth {
    if status.success() {
        return WindowsDiagnosticBirth::NotQueried;
    }
    match query() {
        Ok(0) => WindowsDiagnosticBirth::Zero,
        Ok(value) => WindowsDiagnosticBirth::Known(value),
        Err(_) => WindowsDiagnosticBirth::QueryFailed,
    }
}

#[cfg(windows)]
fn append_windows_owner_birth_diagnostic(
    mut message: String,
    host_creation_filetime: u64,
    sentinel_birth: WindowsDiagnosticBirth,
) -> String {
    message.push_str(
        "\nWindows owner process-instance correlation (not publication): host_creation_filetime=",
    );
    if host_creation_filetime == 0 {
        message.push_str("unavailable-zero");
    } else {
        let _ = write!(message, "{host_creation_filetime}");
    }
    message.push_str("; sentinel_creation_filetime=");
    match sentinel_birth {
        WindowsDiagnosticBirth::Known(value) if value != 0 => {
            let _ = write!(message, "{value}");
        }
        WindowsDiagnosticBirth::Known(_) | WindowsDiagnosticBirth::Zero => {
            message.push_str("unavailable-zero");
        }
        WindowsDiagnosticBirth::QueryFailed => message.push_str("unavailable-query"),
        WindowsDiagnosticBirth::NotQueried => message.push_str("unavailable-not-queried"),
    }
    message.push('.');
    message
}

#[cfg(windows)]
fn append_windows_owner_terminal_diagnostic(
    mut message: String,
    stage_root: &Path,
    host_pid: u32,
    sentinel_pid: u32,
    launcher_pid: u32,
) -> String {
    // Only the producer's fixed lowercase-hex nonce is eligible. Do not include
    // absolute paths, arbitrary argument strings, environment data or handles.
    if let Some(nonce) = stage_root
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| {
            name.len() == 32
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
    {
        // String writes cannot fail. No new I/O, process access or runtime control.
        let _ = write!(
            message,
            "\nWindows owner terminal diagnostic (correlation only): stage_nonce={nonce}; launcher_pid={launcher_pid}; host_pid={host_pid}; sentinel_pid={sentinel_pid}; sentinel_wait=success; attempt_job_empty=true."
        );
    }
    message
}

#[cfg(windows)]
fn finish_windows_dev_host(
    host: std::process::Child,
    lease_writer: std::process::ChildStdin,
    stage: crate::boot::DevBootStage,
    stage_root: &Path,
    developer_host: &Path,
    attempt_job: WindowsProcessJob,
) -> Result<WindowsDevHostCompletion, DevError> {
    finish_windows_dev_host_with_query(
        host,
        lease_writer,
        stage,
        stage_root,
        developer_host,
        attempt_job,
        |child| WindowsJobProcess::from(child).creation_time(),
    )
}

#[cfg(windows)]
fn finish_windows_dev_host_with_query<E>(
    mut host: std::process::Child,
    mut lease_writer: std::process::ChildStdin,
    mut stage: crate::boot::DevBootStage,
    stage_root: &Path,
    developer_host: &Path,
    mut attempt_job: WindowsProcessJob,
    query: impl FnOnce(&std::process::Child) -> Result<u64, E>,
) -> Result<WindowsDevHostCompletion, DevError> {
    let membership = match attempt_job.assign_child(&host) {
        Ok(membership) => membership,
        Err(error) => {
            drop(lease_writer);
            drop(attempt_job);
            let host_result = host.wait();
            stage.release_launch_guards();
            let cleanup_result = fs::remove_dir_all(stage_root);
            return Err(DevError::Runtime(format!(
                "KELD-CLI-049: Windows attempt Job admission failed before host startup: {error}; \
                 host exit={host_result:?}; stage cleanup={cleanup_result:?}. Fix the Windows Job constraint and retry."
            )));
        }
    };
    let cleanup_sentinel = match start_windows_stage_cleanup_sentinel(
        developer_host,
        stage_root,
        host.id(),
        &attempt_job,
    ) {
        Ok(sentinel) => sentinel,
        Err(sentinel_error) => {
            drop(lease_writer);
            let host_result =
                attempt_job.terminate_and_wait(&host, WINDOWS_STAGE_CLEANUP_READY_TIMEOUT);
            stage.release_launch_guards();
            let cleanup_result = match &host_result {
                Ok(()) => fs::remove_dir_all(stage_root).map_err(|error| error.to_string()),
                Err(_) => Err(String::from(
                    "retained because attempt cleanup was not proven",
                )),
            };
            return Err(DevError::Doctor(format!(
                "KELD-CLI-047: Windows dev-stage cleanup owner failed before handoff: {sentinel_error}; \
                 attempt cleanup={host_result:?}; stage cleanup={cleanup_result:?}. \
                 Confirm the staged host exited, remove `{}`, and retry.",
                stage_root.display()
            )));
        }
    };
    if let Err(error) = release_host_start_v1(&mut lease_writer) {
        drop(lease_writer);
        stage.release_launch_guards();
        drop(stage);
        let cleanup_result = cleanup_sentinel.wait(stage_root);
        return Err(DevError::Runtime(format!(
            "KELD-CLI-049: assigned Windows host start gate could not be released: {error}; \
             stage cleanup={cleanup_result:?}."
        )));
    }
    stage.release_launch_guards();
    let status = host.wait()?;
    drop(lease_writer);
    drop(stage);
    // Both facts refer to already-owned handles. They do not prove publication
    // or independently establish the sentinel's role.
    let host_pid = membership.process_id();
    let host_creation_filetime = membership.creation_time();
    let sentinel_pid = cleanup_sentinel.child.id();
    let sentinel_birth =
        windows_sentinel_birth_if_failed(status, || query(&cleanup_sentinel.child));
    cleanup_sentinel.wait(stage_root)?;
    if attempt_job.active_processes().map_err(|error| {
        DevError::Runtime(format!(
            "KELD-CLI-049: cleanup helper exited without readable attempt Job accounting: {error}."
        ))
    })? != 0
    {
        return Err(DevError::Runtime(String::from(
            "KELD-CLI-049: cleanup helper returned before the launcher observed zero attempt processes.",
        )));
    }
    Ok(WindowsDevHostCompletion {
        status,
        host_pid,
        host_creation_filetime,
        sentinel_pid,
        sentinel_birth,
    })
}

#[cfg(target_os = "linux")]
fn cleanup_linux_dev_stage(stage_root: &Path) -> Result<(), DevError> {
    match fs::remove_dir_all(stage_root) {
        Ok(()) => Ok(()),
        Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(DevError::Doctor(format!(
            "KELD-CLI-047: Linux dev-stage cleanup failed for `{}` after host exit: {source}. \
             Confirm no staged process remains, remove that exact nonce directory, and retry.",
            stage_root.display()
        ))),
    }
}

#[cfg(windows)]
fn start_windows_stage_cleanup_sentinel(
    installed_host: &Path,
    stage_root: &Path,
    staged_host_pid: u32,
    attempt_job: &WindowsProcessJob,
) -> Result<WindowsStageCleanupSentinel, DevError> {
    let cleanup_handle = attempt_job
        .duplicate_cleanup_observer_handle()
        .map_err(|error| {
            DevError::Runtime(format!(
                "KELD-CLI-049: cleanup Job delegation failed: {error}"
            ))
        })?;
    let mut sentinel = Command::new(installed_host);
    sentinel
        .arg("--keld-windows-dev-stage-cleanup-v1")
        .arg(stage_root)
        .arg(staged_host_pid.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::from(cleanup_handle))
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    let mut sentinel = sentinel.spawn()?;
    let stdin = sentinel.stdin.take().ok_or_else(|| {
        DevError::Runtime(String::from(
            "Windows dev-stage cleanup sentinel has no release pipe",
        ))
    })?;
    let stdout = sentinel.stdout.take().ok_or_else(|| {
        DevError::Runtime(String::from(
            "Windows dev-stage cleanup sentinel has no readiness pipe",
        ))
    })?;
    await_windows_stage_cleanup_sentinel(
        sentinel,
        stdin,
        stdout,
        WINDOWS_STAGE_CLEANUP_READY_TIMEOUT,
    )
}

#[cfg(windows)]
fn await_windows_stage_cleanup_sentinel(
    mut sentinel: std::process::Child,
    stdin: std::process::ChildStdin,
    stdout: std::process::ChildStdout,
    timeout: Duration,
) -> Result<WindowsStageCleanupSentinel, DevError> {
    let (ready_tx, ready_rx) = mpsc::sync_channel(1);
    let (diagnostic_tx, diagnostic_rx) = mpsc::sync_channel(1);
    let ready_thread = thread::Builder::new()
        .name(String::from("keld-stage-cleanup-readiness"))
        .spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut ready = String::new();
            if let Err(source) = reader.read_line(&mut ready) {
                let _ = ready_tx.send(Err(source));
                return;
            }
            if ready_tx.send(Ok(ready)).is_err() {
                return;
            }
            let result = read_windows_stage_cleanup_diagnostics(&mut reader);
            let _ = diagnostic_tx.send(result);
        });
    let ready_thread = match ready_thread {
        Ok(thread) => thread,
        Err(source) => {
            return failed_windows_stage_cleanup_readiness(
                &mut sentinel,
                stdin,
                None,
                &diagnostic_rx,
                &format!("could not start readiness reader: {source}"),
            );
        }
    };
    let ready = match ready_rx.recv_timeout(timeout) {
        Ok(Ok(ready)) => ready,
        Ok(Err(source)) => {
            return failed_windows_stage_cleanup_readiness(
                &mut sentinel,
                stdin,
                Some(ready_thread),
                &diagnostic_rx,
                &format!("readiness pipe failed: {source}"),
            );
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            return failed_windows_stage_cleanup_readiness(
                &mut sentinel,
                stdin,
                Some(ready_thread),
                &diagnostic_rx,
                &format!("timed out after {timeout:?}"),
            );
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            return failed_windows_stage_cleanup_readiness(
                &mut sentinel,
                stdin,
                Some(ready_thread),
                &diagnostic_rx,
                "readiness reader stopped without a result",
            );
        }
    };
    if ready.trim_end() != "KELD_WINDOWS_DEV_STAGE_CLEANUP_READY" {
        return failed_windows_stage_cleanup_readiness(
            &mut sentinel,
            stdin,
            Some(ready_thread),
            &diagnostic_rx,
            &format!("unexpected readiness record {ready:?}"),
        );
    }
    Ok(WindowsStageCleanupSentinel {
        child: sentinel,
        stdin: Some(stdin),
        reader_thread: Some(ready_thread),
        diagnostics: diagnostic_rx,
    })
}

#[cfg(windows)]
fn read_windows_stage_cleanup_diagnostics(mut reader: impl io::Read) -> io::Result<String> {
    let mut captured = Vec::with_capacity(WINDOWS_STAGE_CLEANUP_DIAGNOSTIC_LIMIT);
    let mut chunk = [0_u8; 1024];
    let mut truncated = false;
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => {
                let remaining = WINDOWS_STAGE_CLEANUP_DIAGNOSTIC_LIMIT - captured.len();
                let retained = read.min(remaining);
                captured.extend_from_slice(&chunk[..retained]);
                truncated |= retained < read;
            }
            Err(source) if source.kind() == io::ErrorKind::Interrupted => {}
            Err(source) => return Err(source),
        }
    }
    let mut detail = String::from_utf8_lossy(&captured).into_owned();
    if truncated {
        detail.push_str("\n[additional cleanup diagnostics truncated]");
    }
    Ok(detail)
}

#[cfg(windows)]
fn failed_windows_stage_cleanup_readiness(
    sentinel: &mut std::process::Child,
    stdin: std::process::ChildStdin,
    reader_thread: Option<thread::JoinHandle<()>>,
    diagnostics: &mpsc::Receiver<io::Result<String>>,
    reason: &str,
) -> Result<WindowsStageCleanupSentinel, DevError> {
    drop(stdin);
    let _ = sentinel.kill();
    let status = sentinel.wait()?;
    let reader_panicked = reader_thread.is_some_and(|thread| thread.join().is_err());
    let detail = diagnostics
        .recv()
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default();
    Err(DevError::Runtime(format!(
        "Windows dev-stage cleanup sentinel failed readiness ({reason}) with {status}: {}; reader panicked={reader_panicked}",
        detail.trim()
    )))
}

#[cfg(windows)]
struct WindowsStageCleanupSentinel {
    child: std::process::Child,
    stdin: Option<std::process::ChildStdin>,
    reader_thread: Option<thread::JoinHandle<()>>,
    diagnostics: mpsc::Receiver<io::Result<String>>,
}

#[cfg(windows)]
impl WindowsStageCleanupSentinel {
    fn wait(mut self, stage_root: &Path) -> Result<(), DevError> {
        let mut stdin = self.stdin.take().ok_or_else(|| {
            DevError::Runtime(String::from(
                "Windows dev-stage cleanup sentinel release was already consumed",
            ))
        })?;
        stdin.write_all(WINDOWS_DEV_STAGE_CLEANUP_RELEASE_V1)?;
        drop(stdin);
        let status = self.child.wait()?;
        let reader_panicked = self
            .reader_thread
            .take()
            .is_some_and(|thread| thread.join().is_err());
        if status.success() {
            return Ok(());
        }
        let detail = self
            .diagnostics
            .recv()
            .map_err(|source| {
                DevError::Runtime(format!(
                    "Windows dev-stage cleanup diagnostic reader ended without a result: {source}"
                ))
            })?
            .map_err(|source| {
                DevError::Runtime(format!(
                    "Windows dev-stage cleanup diagnostic pipe failed: {source}"
                ))
            })?;
        Err(DevError::Doctor(format!(
            "KELD-CLI-047: Windows dev-stage cleanup sentinel exited with {status}: {} (reader panicked={reader_panicked}). \
             Remove `{}` only after confirming the complete attempt process family has exited.",
            detail.trim(),
            stage_root.display()
        )))
    }
}

/// The retained CLI-owned hello path with its window phase injected.
///
/// Shipping macOS/Windows [`run_dev`] delegates to the staged host and other
/// platforms fail closed until their no-flag host slice. This retained
/// diagnostic/test seam exercises the KEL-105 supervision verdict. `window` stands where the
/// legacy `tao` `run_return` phase does: it borrows the
/// thread for the whole window phase, during which the host observes nothing
/// about the app process. Everything after it — reaping Bun, reading the
/// supervision verdict, choosing the returned status — is the KEL-105 seam,
/// and a test that cannot drive it cannot prove `keld dev` stops exiting 0.
///
/// # Errors
///
/// Returns [`DevError`] when checks fail, Bun cannot be spawned, the window
/// fails, or the supervised app process died across the window phase.
pub fn run_dev_with_window<W>(project_root: &Path, window: W) -> Result<(), DevError>
where
    W: FnOnce(&str, &str) -> Result<(), DevError>,
{
    doctor_or_err(project_root)?;
    // Retained diagnostic/test seam can construct only a hello window. A
    // facade app owns its first window after Host Ready; reject before Bun
    // spawn instead of inventing one via the legacy hello window callback.
    let html = load_dev_window_html(project_root)?;
    let ready = format!(
        "{}: main process ready (IPC echo ok)",
        hello_title_for_project(project_root)
    );
    let session = HostOwnedHelloSession::start_with_stdout_markers(
        project_root,
        project_root.join("src/main.ts"),
        RestartPolicy::default(),
        &[&ready],
    )?;
    session.wait_until_output_contains(&ready, Duration::from_secs(30))?;
    let captured = session.output();
    let stdout = captured.stdout.clone();
    let stderr = captured.stderr.clone();
    io::stdout().write_all(stdout.as_bytes())?;
    if let Some(notice) =
        keld_runtime::CapturedOutput::elision_notice(captured.stdout_dropped_bytes)
    {
        io::stdout().write_all(notice.as_bytes())?;
    }
    io::stderr().write_all(stderr.as_bytes())?;
    if let Some(notice) =
        keld_runtime::CapturedOutput::elision_notice(captured.stderr_dropped_bytes)
    {
        io::stderr().write_all(notice.as_bytes())?;
    }

    // Window phase while echo listener + Bun are still live.
    let title = hello_title_for_project(project_root);
    let window_result = window(&title, &html);
    // Window returned (tao `run_return`) — reap Bun, stop the listener, and
    // read how supervision actually ended across the window phase (KEL-105).
    window_phase_outcome(session.shutdown(), window_result)
}

/// Decides `keld dev`'s result after the window phase (KEL-105).
///
/// `supervision` is [`HostOwnedHelloSession::shutdown`]'s verdict on the app
/// process; `window` is the event loop's own result. A terminal supervision
/// failure wins: a dead app process is upstream of any window fault, and its
/// diagnostic is the one naming the crash. The window error is appended as
/// context rather than dropped.
///
/// Pure so the exit decision is testable without a GUI: every `Err` here is
/// exit 1 (`docs/architecture/07-agent-experience.md` §7) via `main`.
fn window_phase_outcome(
    supervision: Result<(), keld_core::HelloSessionError>,
    window: Result<(), DevError>,
) -> Result<(), DevError> {
    match (supervision, window) {
        (Ok(()), window) => window,
        (Err(supervision), Ok(())) => Err(supervision.into()),
        (Err(supervision), Err(window)) => Err(DevError::WindowPhase(format!(
            "{supervision} The window also failed: {window}"
        ))),
    }
}

/// Starts a host-owned hello session for tests that must observe Bun/wire
/// coexistence without entering the GUI event loop.
///
/// # Errors
///
/// Returns [`DevError`] when doctor checks fail or the session cannot start.
pub fn start_dev_session(project_root: &Path) -> Result<HostOwnedHelloSession, DevError> {
    start_dev_session_with_stdout_markers(project_root, &[])
}

/// Starts a diagnostic session with known stdout markers observed before truncation.
///
/// # Errors
/// Returns [`DevError`] if doctor, marker registration or session setup fails.
pub fn start_dev_session_with_stdout_markers(
    project_root: &Path,
    markers: &[&str],
) -> Result<HostOwnedHelloSession, DevError> {
    doctor_or_err(project_root)?;
    HostOwnedHelloSession::start_with_stdout_markers(
        project_root,
        project_root.join("src/main.ts"),
        RestartPolicy::default(),
        markers,
    )
    .map_err(DevError::from)
}

#[cfg(test)]
mod tests {
    #[test]
    fn valid_strict_request_reaches_host_admission_despite_static_doctor_unknown() {
        let root = tempfile::tempdir().expect("owned strict project");
        std::fs::create_dir(root.path().join("src")).expect("owned entry directory");
        std::fs::write(root.path().join("src/main.ts"), "export {};\n").expect("entry");
        std::fs::write(root.path().join("keld.config.ts"), "export default {};\n").expect("config");
        std::fs::write(root.path().join("index.html"), "<!doctype html>").expect("renderer");
        std::fs::write(
            root.path().join("keld.permissions.jsonc"),
            r#"{"profile":"strict"}"#,
        )
        .expect("explicit strict request");
        let static_checks = crate::doctor::run_checks(Some(root.path()));
        let profile = static_checks
            .iter()
            .find(|check| check.label == "security_profile")
            .expect("static profile finding");
        assert!(!profile.ok, "doctor still has no runtime proof");
        assert_eq!(
            profile.error.as_ref().expect("missing proof").code,
            "KELD-GUARD011"
        );
        super::doctor_or_err(root.path())
            .expect("actual host, not static doctor, owns Strict admission");
        std::fs::write(
            root.path().join("keld.permissions.jsonc"),
            r#"{"profile":null}"#,
        )
        .expect("invalid source policy");
        assert!(
            super::doctor_or_err(root.path()).is_err(),
            "invalid policy must still block launch"
        );
        std::fs::write(
            root.path().join("keld.permissions.jsonc"),
            r#"{"profile":"strict"}"#,
        )
        .expect("restore valid request");
        std::fs::remove_file(root.path().join("index.html"))
            .expect("break independent renderer input");
        assert!(
            super::doctor_or_err(root.path()).is_err(),
            "missing renderer must still block launch"
        );
    }

    use super::*;
    use std::fs;
    #[cfg(windows)]
    use std::time::Instant;

    #[cfg(windows)]
    #[test]
    fn owner_process_birth_observation_respects_status_and_unavailability() {
        use std::cell::Cell;
        use std::os::windows::process::ExitStatusExt as _;

        let calls = Cell::new(0);
        let success = std::process::ExitStatus::from_raw(0);
        let failed = std::process::ExitStatus::from_raw(1);
        let skipped = windows_sentinel_birth_if_failed(success, || {
            calls.set(calls.get() + 1);
            Ok::<u64, ()>(44)
        });
        assert_eq!(skipped, WindowsDiagnosticBirth::NotQueried);
        assert_eq!(calls.get(), 0, "success must not query the sentinel");
        assert_eq!(
            windows_sentinel_birth_if_failed(failed, || Ok::<u64, ()>(44)),
            WindowsDiagnosticBirth::Known(44)
        );
        assert_eq!(
            windows_sentinel_birth_if_failed(failed, || Ok::<u64, ()>(0)),
            WindowsDiagnosticBirth::Zero
        );
        assert_eq!(
            windows_sentinel_birth_if_failed(failed, || Err::<u64, _>(())),
            WindowsDiagnosticBirth::QueryFailed
        );
    }

    #[cfg(windows)]
    #[test]
    fn owner_process_birth_diagnostic_marks_unavailable_values() {
        let base = String::from("KELD-CLI-048: original.");
        assert_eq!(
            append_windows_owner_birth_diagnostic(
                base.clone(),
                42,
                WindowsDiagnosticBirth::Known(44)
            ),
            format!(
                "{base}\nWindows owner process-instance correlation (not publication): host_creation_filetime=42; sentinel_creation_filetime=44."
            )
        );
        assert_eq!(
            append_windows_owner_birth_diagnostic(
                base.clone(),
                0,
                WindowsDiagnosticBirth::QueryFailed
            ),
            format!(
                "{base}\nWindows owner process-instance correlation (not publication): host_creation_filetime=unavailable-zero; sentinel_creation_filetime=unavailable-query."
            )
        );
    }

    #[cfg(windows)]
    #[test]
    fn owner_process_birth_query_failure_preserves_terminal_failure() {
        use std::os::windows::process::ExitStatusExt as _;

        let status = std::process::ExitStatus::from_raw(1);
        let baseline = dev_host_terminal_result(status)
            .expect_err("nonzero Host status remains failure")
            .to_string();
        let completion = WindowsDevHostCompletion {
            status,
            host_pid: 12,
            host_creation_filetime: 42,
            sentinel_pid: 13,
            sentinel_birth: WindowsDiagnosticBirth::QueryFailed,
        };
        let root =
            Path::new(r"D:\synthetic-private-project").join("0123456789abcdef0123456789abcdef");
        let message = windows_dev_host_terminal_result(&completion, &root)
            .expect_err("query failure cannot change the Host result")
            .to_string();
        assert!(message.starts_with(&baseline));
        assert!(message.contains("sentinel_creation_filetime=unavailable-query"));
    }

    #[cfg(windows)]
    fn owner_fixture_wait_child(
        child: &mut std::process::Child,
        timeout: Duration,
    ) -> io::Result<std::process::ExitStatus> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(status);
            }
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    ErrorKind::TimedOut,
                    "fixture child did not exit",
                ));
            }
            thread::yield_now();
        }
    }

    #[cfg(windows)]
    #[derive(Debug)]
    struct OwnerFixtureLeaseFailure {
        detail: String,
        reaped: bool,
    }

    #[cfg(windows)]
    fn owner_fixture_take_lease(
        child: &mut std::process::Child,
    ) -> Result<std::process::ChildStdin, OwnerFixtureLeaseFailure> {
        if let Some(lease) = child.stdin.take() {
            return Ok(lease);
        }
        let prior = child.try_wait();
        let kill = if matches!(prior, Ok(Some(_))) {
            None
        } else {
            Some(child.kill())
        };
        let reap = owner_fixture_wait_child(child, Duration::from_secs(10));
        Err(OwnerFixtureLeaseFailure {
            reaped: reap.is_ok(),
            detail: format!(
                "fixture Host lease missing; prior={prior:?}; kill={kill:?}; reap={reap:?}"
            ),
        })
    }

    #[cfg(windows)]
    fn owner_fixture_process_absent(pid: u32) {
        use std::io::Write as _;

        let script = format!(
            "$null = [Console]::In.ReadLine(); try {{ Get-Process -Id {pid} -ErrorAction Stop | Out-Null; exit 1 }} catch {{ if ($_.FullyQualifiedErrorId -like 'NoProcessFoundForGivenId*') {{ exit 0 }}; exit 2 }}"
        );
        let mut job = WindowsProcessJob::create().expect("create process-check Job");
        let mut child = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .expect("start owned process-check child");
        if let Err(error) = job.assign_child(&child) {
            let kill = child.kill();
            drop(job);
            let reap = owner_fixture_wait_child(&mut child, Duration::from_secs(10));
            panic!("process-check Job assignment: {error}; kill: {kill:?}; reap: {reap:?}");
        }
        let Some(mut input) = child.stdin.take() else {
            let cleanup = job.terminate_and_wait(&child, Duration::from_secs(10));
            let reap = owner_fixture_wait_child(&mut child, Duration::from_secs(10));
            panic!("process-check stdin missing; cleanup: {cleanup:?}; reap: {reap:?}");
        };
        if let Err(error) = input.write_all(b"\n") {
            drop(input);
            let cleanup = job.terminate_and_wait(&child, Duration::from_secs(10));
            let reap = owner_fixture_wait_child(&mut child, Duration::from_secs(10));
            panic!("process-check release: {error}; cleanup: {cleanup:?}; reap: {reap:?}");
        }
        drop(input);
        let status = match owner_fixture_wait_child(&mut child, Duration::from_secs(10)) {
            Ok(status) => status,
            Err(error) => {
                let cleanup = job.terminate_and_wait(&child, Duration::from_secs(10));
                let reap = owner_fixture_wait_child(&mut child, Duration::from_secs(10));
                panic!("process-check wait: {error}; cleanup: {cleanup:?}; reap: {reap:?}");
            }
        };
        assert_eq!(status.code(), Some(0), "fixture PID {pid}: {status:?}");
    }

    #[cfg(windows)]
    fn owner_fixture_job_then_spawn<E>(
        job: Result<WindowsProcessJob, E>,
        spawn: impl FnOnce() -> std::process::Child,
    ) -> Result<(WindowsProcessJob, std::process::Child), E> {
        let job = job?;
        Ok((job, spawn()))
    }

    #[cfg(windows)]
    struct OwnerQueryFixture {
        _root: tempfile::TempDir,
        stage_root: PathBuf,
        completion: WindowsDevHostCompletion,
        host_pid: u32,
        observed_sentinel_pid: u32,
        queries: u32,
    }

    #[cfg(windows)]
    fn prepare_owner_fixture_project(successful_host: bool) -> (tempfile::TempDir, PathBuf) {
        let root = tempfile::tempdir().expect("isolated owner-query fixture");
        let project = crate::create::create_project(root.path(), "query-fixture")
            .expect("create existing hello fixture");
        let entry = project.join("src/main.ts");
        if successful_host {
            let source = fs::read_to_string(&entry).expect("read created hello entry");
            assert_eq!(source.matches("await windowsClosed;").count(), 1);
            fs::write(
                &entry,
                source.replacen(
                    "await windowsClosed;",
                    "void windowsClosed.catch(() => {});",
                    1,
                ),
            )
            .expect("request orderly Quit from the owned hello fixture");
        } else {
            fs::write(&entry, "process.exit(17);\n").expect("make the owned fixture exit nonzero");
        }
        (root, project)
    }

    #[cfg(windows)]
    fn owner_fixture_host() -> PathBuf {
        let host = std::env::current_exe()
            .expect("test executable")
            .parent()
            .and_then(Path::parent)
            .expect("target debug directory")
            .join("keld-host.exe");
        assert!(
            host.is_file(),
            "matching test Host is required: {}",
            host.display()
        );
        host
    }

    #[cfg(windows)]
    fn owner_fixture_host_command(stage: &crate::boot::DevBootStage, stdin: Stdio) -> Command {
        let mut command = Command::new(stage.host());
        command
            .current_dir(stage.root())
            .env("KELD_DEV_LEASE", "stdin-v1")
            .env(WINDOWS_LAUNCH_GATE_ENV, WINDOWS_LAUNCH_GATE_ATTEMPT_JOB_V1)
            .stdin(stdin)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .creation_flags(CREATE_NEW_PROCESS_GROUP);
        command
    }

    #[cfg(windows)]
    fn check_owner_fixture_job_failure() {
        use std::cell::Cell;

        let (root, project) = prepare_owner_fixture_project(false);
        doctor_or_err(&project).expect("ordinary fixture doctor");
        let stage = crate::boot::stage_dev_boot(&project, &owner_fixture_host())
            .expect("ordinary stage before injected Job failure");
        let stage_root = stage.root().to_owned();
        let spawn_calls = Cell::new(0);
        let result = owner_fixture_job_then_spawn(
            Err::<WindowsProcessJob, _>(io::Error::other("injected Job creation failure")),
            || {
                spawn_calls.set(spawn_calls.get() + 1);
                panic!("a failed Job must not spawn the Host");
            },
        );
        assert!(result.is_err(), "injected Job failure must propagate");
        assert_eq!(spawn_calls.get(), 0, "Host spawn must not run");
        assert!(stage_root.exists(), "the owned stage was created");
        drop(stage);
        let root_path = root.path().to_owned();
        root.close()
            .expect("remove owned fixture after Job failure");
        assert!(!root_path.exists(), "fixture directory must be removed");
    }

    #[cfg(windows)]
    fn check_owner_fixture_missing_lease() {
        let (root, project) = prepare_owner_fixture_project(false);
        doctor_or_err(&project).expect("ordinary fixture doctor");
        let stage = crate::boot::stage_dev_boot(&project, &owner_fixture_host())
            .expect("ordinary stage before missing-lease control");
        let mut command = owner_fixture_host_command(&stage, Stdio::null());
        let (job, mut child) = owner_fixture_job_then_spawn(WindowsProcessJob::create(), || {
            command.spawn().expect("spawn owned missing-lease Host")
        })
        .expect("create Job before missing-lease Host");
        let pid = child.id();
        let failure =
            owner_fixture_take_lease(&mut child).expect_err("null stdin must not supply a lease");
        drop(job);
        drop(stage);
        if !failure.reaped {
            let retained = root.keep();
            panic!(
                "{}; fixture retained at {}",
                failure.detail,
                retained.display()
            );
        }
        owner_fixture_process_absent(pid);
        let root_path = root.path().to_owned();
        root.close().expect("remove reaped missing-lease fixture");
        assert!(!root_path.exists(), "fixture directory must be removed");
    }

    #[cfg(windows)]
    fn check_owner_fixture_assignment_failure() {
        use std::cell::Cell;

        let (root, project) = prepare_owner_fixture_project(false);
        doctor_or_err(&project).expect("ordinary fixture doctor");
        let developer_host = owner_fixture_host();
        let stage = crate::boot::stage_dev_boot(&project, &developer_host)
            .expect("ordinary stage before assignment failure");
        let stage_root = stage.root().to_owned();
        let mut command = owner_fixture_host_command(&stage, Stdio::piped());
        let (mut job, mut child) =
            owner_fixture_job_then_spawn(WindowsProcessJob::create(), || {
                command
                    .spawn()
                    .expect("spawn owned assignment-failure Host")
            })
            .expect("create Job before assignment-failure Host");
        let pid = child.id();
        let lease = match owner_fixture_take_lease(&mut child) {
            Ok(lease) => lease,
            Err(failure) => {
                drop(job);
                drop(stage);
                if !failure.reaped {
                    let retained = root.keep();
                    panic!(
                        "{}; fixture retained at {}",
                        failure.detail,
                        retained.display()
                    );
                }
                panic!("{}", failure.detail);
            }
        };
        if let Err(error) = job.assign_child(&child) {
            drop(lease);
            let kill = child.kill();
            drop(job);
            let reap = owner_fixture_wait_child(&mut child, Duration::from_secs(10));
            drop(stage);
            if reap.is_err() {
                let retained = root.keep();
                panic!(
                    "preassign {error}; kill={kill:?}; reap={reap:?}; retained {}",
                    retained.display()
                );
            }
            panic!("preassign {error}; kill={kill:?}; reap={reap:?}");
        }
        let (sent, received) = mpsc::sync_channel(1);
        let worker_stage = stage_root.clone();
        let worker = thread::spawn(move || {
            let called = Cell::new(false);
            let result = finish_windows_dev_host_with_query(
                child,
                lease,
                stage,
                &worker_stage,
                &developer_host,
                job,
                |_| {
                    called.set(true);
                    Err::<u64, _>(io::Error::other("must not query on assignment failure"))
                },
            );
            let _ = sent.send((result, called.get()));
        });
        let (result, called) = match received.recv_timeout(Duration::from_secs(30)) {
            Ok(result) => result,
            Err(error) => {
                let retained = root.keep();
                panic!(
                    "assignment-failure Host PID {pid} not proven reaped: {error}; retained {}",
                    retained.display()
                );
            }
        };
        worker.join().expect("join assignment-failure worker");
        let error = match result {
            Ok(_) => panic!("second Job assignment must fail"),
            Err(error) => error.to_string(),
        };
        assert!(error.contains("KELD-CLI-049"), "{error}");
        assert!(!called, "sentinel query must not run on assignment failure");
        if std::panic::catch_unwind(|| owner_fixture_process_absent(pid)).is_err() {
            let retained = root.keep();
            panic!(
                "assignment-failure Host PID {pid} not proven absent; retained {}",
                retained.display()
            );
        }
        if stage_root.exists() {
            let retained = root.keep();
            panic!(
                "assignment-failure stage remains; fixture retained at {}",
                retained.display()
            );
        }
        let root_path = root.path().to_owned();
        root.close().expect("remove assignment-failure fixture");
        assert!(!root_path.exists(), "fixture directory must be removed");
    }

    #[cfg(windows)]
    fn execute_owner_query_fixture(
        force_failure: bool,
        successful_host: bool,
    ) -> OwnerQueryFixture {
        use std::cell::Cell;

        let (root, project) = prepare_owner_fixture_project(successful_host);
        doctor_or_err(&project).expect("ordinary fixture doctor");
        let host = owner_fixture_host();
        let stage = crate::boot::stage_dev_boot(&project, &host).expect("ordinary stage");
        let stage_root = stage.root().to_owned();
        let mut command = owner_fixture_host_command(&stage, Stdio::piped());
        let (job, mut child) = owner_fixture_job_then_spawn(WindowsProcessJob::create(), || {
            command.spawn().expect("spawn owned staged Host")
        })
        .expect("create attempt Job before Host spawn");
        let host_pid = child.id();
        let lease = match owner_fixture_take_lease(&mut child) {
            Ok(lease) => lease,
            Err(failure) => {
                drop(job);
                drop(stage);
                if !failure.reaped {
                    let retained = root.keep();
                    panic!(
                        "{}; fixture retained at {}",
                        failure.detail,
                        retained.display()
                    );
                }
                panic!("{}", failure.detail);
            }
        };
        let sentinel_pid = Cell::new(0);
        let queries = Cell::new(0);
        let completion = finish_windows_dev_host_with_query(
            child,
            lease,
            stage,
            &stage_root,
            &host,
            job,
            |sentinel| {
                queries.set(queries.get() + 1);
                sentinel_pid.set(sentinel.id());
                if force_failure {
                    Err(io::Error::other("injected optional query failure"))
                } else {
                    WindowsJobProcess::from(sentinel)
                        .creation_time()
                        .map_err(io::Error::other)
                }
            },
        )
        .expect("normal sentinel and Job cleanup");
        OwnerQueryFixture {
            _root: root,
            stage_root,
            completion,
            host_pid,
            observed_sentinel_pid: sentinel_pid.get(),
            queries: queries.get(),
        }
    }

    #[cfg(windows)]
    fn check_owner_query_fixture(
        fixture: &OwnerQueryFixture,
        force_failure: bool,
        successful_host: bool,
        inject_leftover: bool,
    ) -> i32 {
        let completion = &fixture.completion;
        if successful_host {
            assert!(
                completion.status.success(),
                "fixture Host must exit successfully"
            );
            assert_eq!(
                fixture.queries, 0,
                "successful Host must not query the sentinel"
            );
            assert_eq!(
                completion.sentinel_birth,
                WindowsDiagnosticBirth::NotQueried
            );
        } else {
            assert!(
                !completion.status.success(),
                "fixture Host must exit nonzero"
            );
            assert_eq!(
                fixture.queries, 1,
                "failed Host queries the retained sentinel once"
            );
            if force_failure {
                assert_eq!(
                    completion.sentinel_birth,
                    WindowsDiagnosticBirth::QueryFailed
                );
            } else {
                assert!(
                    matches!(completion.sentinel_birth, WindowsDiagnosticBirth::Known(v) if v != 0)
                );
            }
            assert_eq!(completion.sentinel_pid, fixture.observed_sentinel_pid);
            assert_ne!(fixture.observed_sentinel_pid, 0, "sentinel was observed");
        }
        assert_eq!(completion.host_pid, fixture.host_pid);
        assert_ne!(completion.sentinel_pid, 0, "sentinel was created");
        owner_fixture_process_absent(fixture.host_pid);
        owner_fixture_process_absent(completion.sentinel_pid);
        if inject_leftover {
            fs::create_dir(&fixture.stage_root).expect("inject one leftover owned stage");
        }
        assert!(
            !fixture.stage_root.exists(),
            "normal cleanup must remove the stage root"
        );
        if successful_host {
            assert!(windows_dev_host_terminal_result(completion, &fixture.stage_root).is_ok());
        } else {
            let original = dev_host_terminal_result(completion.status)
                .expect_err("nonzero Host remains failure")
                .to_string();
            let actual = windows_dev_host_terminal_result(completion, &fixture.stage_root)
                .expect_err("diagnostic cannot turn failure into success")
                .to_string();
            assert!(actual.starts_with(&original));
            if force_failure {
                assert!(actual.contains("sentinel_creation_filetime=unavailable-query"));
            }
        }
        completion.status.code().expect("Windows Host exit code")
    }

    /// Operator fixture: the sibling Host is supplied by the isolated test target.
    /// Run this test in a deadline-bounded subprocess; it is not B2 qualification.
    #[cfg(windows)]
    #[test]
    #[ignore = "requires an isolated target with a matching keld-host.exe"]
    fn owner_query_failure_real_windows_cleanup() {
        let run = |force_failure, successful_host, inject_leftover| {
            let fixture = execute_owner_query_fixture(force_failure, successful_host);
            check_owner_query_fixture(&fixture, force_failure, successful_host, inject_leftover)
        };
        let baseline = run(false, false, false);
        let injected = run(true, false, false);
        assert_eq!(
            baseline, injected,
            "query failure must not change Host exit status"
        );
        assert_eq!(
            run(false, true, false),
            0,
            "orderly fixture exits successfully"
        );
        println!("KELD_TEST_OWNER_SUCCESS_QUERY_ZERO_CLEANUP_OK");
        let failure = std::panic::catch_unwind(|| run(false, false, true))
            .expect_err("a leftover owned stage must fail the cleanup oracle");
        let detail = failure
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| failure.downcast_ref::<String>().map(String::as_str))
            .unwrap_or_default();
        assert!(detail.contains("normal cleanup must remove the stage root"));
        println!("KELD_TEST_OWNER_LEFTOVER_STAGE_REJECTED");
        check_owner_fixture_job_failure();
        println!("KELD_TEST_OWNER_JOB_FAILURE_NO_SPAWN");
        check_owner_fixture_missing_lease();
        println!("KELD_TEST_OWNER_MISSING_LEASE_REAPED");
        check_owner_fixture_assignment_failure();
        println!("KELD_TEST_OWNER_ASSIGNMENT_FAILURE_REAPED");
    }

    #[cfg(windows)]
    #[test]
    fn owner_terminal_diagnostic_is_bounded_and_non_authoritative() {
        let base = String::from("KELD-CLI-048: existing terminal diagnostic.");
        let nonce = "0123456789abcdef0123456789abcdef";
        let root = Path::new(r"D:\synthetic-private-project").join(nonce);
        let message = append_windows_owner_terminal_diagnostic(base.clone(), &root, 12, 13, 11);
        assert!(message.starts_with(&base));
        assert_eq!(
            message,
            format!(
                "{base}\nWindows owner terminal diagnostic (correlation only): stage_nonce={nonce}; launcher_pid=11; host_pid=12; sentinel_pid=13; sentinel_wait=success; attempt_job_empty=true."
            )
        );
        assert!(!message.contains("synthetic-private-project"));
    }

    #[cfg(windows)]
    #[test]
    fn owner_terminal_diagnostic_omits_invalid_stage_names() {
        let base = String::from("KELD-CLI-048: existing terminal diagnostic.");
        for leaf in [
            "too-short",
            "ABCDEF0123456789ABCDEF0123456789",
            "0123456789abcdef0123456789abcdeg",
            "0123456789abcdef0123456789abcde\n",
            "",
        ] {
            let root = Path::new(r"D:\synthetic-private-project").join(leaf);
            assert_eq!(
                append_windows_owner_terminal_diagnostic(base.clone(), &root, 12, 13, 11),
                base
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn owner_terminal_result_preserves_success() {
        use std::os::windows::process::ExitStatusExt as _;

        let completion = WindowsDevHostCompletion {
            status: std::process::ExitStatus::from_raw(0),
            host_pid: 12,
            host_creation_filetime: 42,
            sentinel_pid: 13,
            sentinel_birth: WindowsDiagnosticBirth::NotQueried,
        };
        let root =
            Path::new(r"D:\synthetic-private-project").join("0123456789abcdef0123456789abcdef");
        assert!(windows_dev_host_terminal_result(&completion, &root).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn owner_terminal_result_preserves_failure_and_limits_suffix() {
        use std::os::windows::process::ExitStatusExt as _;

        let status = std::process::ExitStatus::from_raw(1);
        let baseline = dev_host_terminal_result(status)
            .expect_err("nonzero Host status must remain failure")
            .to_string();
        let completion = WindowsDevHostCompletion {
            status,
            host_pid: 12,
            host_creation_filetime: 42,
            sentinel_pid: 13,
            sentinel_birth: WindowsDiagnosticBirth::QueryFailed,
        };
        let root = Path::new(r"D:\synthetic-private-project").join("invalid");
        assert_eq!(
            windows_dev_host_terminal_result(&completion, &root)
                .expect_err("invalid nonce must preserve terminal failure")
                .to_string(),
            baseline
        );
        let completion = WindowsDevHostCompletion {
            status,
            host_pid: 12,
            host_creation_filetime: 42,
            sentinel_pid: 13,
            sentinel_birth: WindowsDiagnosticBirth::Known(44),
        };
        let nonce = "0123456789abcdef0123456789abcdef";
        let root = Path::new(r"D:\synthetic-private-project").join(nonce);
        let message = windows_dev_host_terminal_result(&completion, &root)
            .expect_err("valid nonce does not change failure")
            .to_string();
        assert_eq!(
            message,
            append_windows_owner_birth_diagnostic(
                append_windows_owner_terminal_diagnostic(
                    baseline,
                    &root,
                    12,
                    13,
                    std::process::id()
                ),
                42,
                WindowsDiagnosticBirth::Known(44),
            )
        );
    }

    fn window_phase_failure() -> keld_core::HelloSessionError {
        keld_core::HelloSessionError::WindowPhase {
            cause: "KELD-RUNTIME-002: child crashed 3 times within 30s".to_owned(),
        }
    }

    #[test]
    #[cfg(windows)]
    fn cleanup_sentinel_readiness_has_a_deadline_and_reaps_the_child() {
        let mut child = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Start-Sleep -Seconds 60",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .expect("spawn blocked readiness fixture");
        let stdin = child.stdin.take().expect("sentinel release stdin");
        let stdout = child.stdout.take().expect("readiness stdout");
        let started = Instant::now();
        let Err(error) =
            await_windows_stage_cleanup_sentinel(child, stdin, stdout, Duration::from_millis(100))
        else {
            panic!("silent sentinel must time out");
        };
        assert!(started.elapsed() < Duration::from_secs(5));
        assert!(error.to_string().contains("timed out"), "{error}");
    }

    #[test]
    #[cfg(windows)]
    fn cleanup_sentinel_keeps_post_readiness_diagnostics_readable() {
        let mut child = Command::new("cmd.exe")
            .args([
                "/d",
                "/c",
                "echo KELD_WINDOWS_DEV_STAGE_CLEANUP_READY & more & echo KELD_TEST_LATE_CLEANUP_FAILURE & exit /b 7",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .expect("spawn diagnostic cleanup fixture");
        let stdin = child.stdin.take().expect("cleanup release stdin");
        let stdout = child.stdout.take().expect("cleanup diagnostic stdout");
        let sentinel =
            await_windows_stage_cleanup_sentinel(child, stdin, stdout, Duration::from_secs(5))
                .expect("cleanup fixture must announce readiness");

        let error = sentinel
            .wait(Path::new("unused-test-stage"))
            .expect_err("fixture must return a cleanup error");
        assert!(
            error.to_string().contains("KELD_TEST_LATE_CLEANUP_FAILURE"),
            "post-readiness helper output must reach its owner: {error}"
        );

        let oversized =
            std::io::Cursor::new(vec![b'x'; WINDOWS_STAGE_CLEANUP_DIAGNOSTIC_LIMIT + 1]);
        let bounded = read_windows_stage_cleanup_diagnostics(oversized)
            .expect("diagnostic reader must drain beyond its retained cap");
        assert!(bounded.ends_with("[additional cleanup diagnostics truncated]"));
        assert!(bounded.len() < WINDOWS_STAGE_CLEANUP_DIAGNOSTIC_LIMIT + 128);
    }

    #[test]
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    fn shipping_dev_fails_closed_before_resources_on_an_unsupported_platform() {
        let error = run_dev(Path::new("unused-on-an-unsupported-platform"))
            .expect_err("unsupported no-flag host must fail closed");
        let rendered = error.to_string();
        assert!(rendered.contains("KELD-CLI-047"), "{rendered}");
        assert!(rendered.contains("platform availability"), "{rendered}");
    }

    #[test]
    fn clean_window_phase_preserves_the_window_result() {
        // The shipping success path: supervision fine, window closed normally.
        // `keld dev` must still exit 0.
        assert!(window_phase_outcome(Ok(()), Ok(())).is_ok());
    }

    #[test]
    fn staged_host_spawn_failure_names_host_path_not_bun() {
        let path = PathBuf::from("/owner-private/stage/keld-host");
        let error = staged_host_launch_error(
            path.clone(),
            io::Error::new(ErrorKind::PermissionDenied, "spawn denied"),
            Ok(()),
        );
        let rendered = error.to_string();

        assert!(rendered.starts_with("KELD-CLI-050"), "{rendered}");
        assert!(rendered.contains(&path.display().to_string()), "{rendered}");
        assert!(rendered.contains("spawn denied"), "{rendered}");
        assert!(!rendered.contains("bun"), "{rendered}");
        assert!(!rendered.contains("KELD-CLI-047"), "{rendered}");
    }

    #[test]
    fn staged_host_cleanup_failure_is_context_not_a_second_primary_code() {
        let error = staged_host_launch_error(
            PathBuf::from("/owner-private/stage/keld-host"),
            io::Error::new(ErrorKind::NotFound, "staged host missing"),
            Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "cleanup denied",
            )),
        );
        let rendered = error.to_string();

        assert_eq!(rendered.matches("KELD-CLI-").count(), 1, "{rendered}");
        assert!(rendered.starts_with("KELD-CLI-050"), "{rendered}");
        assert!(rendered.contains("staged host missing"), "{rendered}");
        assert!(rendered.contains("cleanup denied"), "{rendered}");
        assert!(!rendered.contains("bun"), "{rendered}");
        assert!(!rendered.contains("KELD-CLI-047"), "{rendered}");
    }

    #[test]
    fn clean_supervision_still_surfaces_a_window_failure() {
        let err = window_phase_outcome(Ok(()), Err(DevError::Runtime("wv boom".to_owned())))
            .expect_err("a window fault must not be swallowed");
        assert!(err.to_string().contains("wv boom"), "{err}");
    }

    #[test]
    fn window_phase_app_death_fails_the_run() {
        let err = window_phase_outcome(Err(window_phase_failure()), Ok(()))
            .expect_err("a dead app process must not exit 0 (KEL-105)");
        let msg = err.to_string();
        assert!(msg.contains("KELD-CORE-033"), "{msg}");
        assert!(msg.contains("KELD-RUNTIME-002"), "{msg}");
        // The crash diagnostic must reach the user intact. `KELD-CLI-031`'s
        // registered fix is "re-run `keld doctor`", which contradicts
        // KELD-CORE-033's "fix the crash shown in the captured stderr" —
        // wrapping the one in the other shipped both at once.
        assert!(!msg.contains("KELD-CLI-031"), "{msg}");
        assert!(!msg.contains("keld doctor"), "{msg}");
        assert!(msg.starts_with("KELD-CORE-033"), "{msg}");
    }

    #[test]
    fn app_death_wins_over_a_window_error_without_discarding_it() {
        let err = window_phase_outcome(
            Err(window_phase_failure()),
            Err(DevError::Runtime("wv boom".to_owned())),
        )
        .expect_err("either failure alone must fail the run");
        let msg = err.to_string();
        assert!(
            msg.find("KELD-CORE-033") < msg.find("wv boom"),
            "supervision failure must lead, window error must follow: {msg}"
        );
        // The window's own error keeps its own registered fix — two faults,
        // two fixes. What must not happen is the crash diagnostic being
        // wrapped so that `KELD-CLI-031`'s advice overrides its own.
        assert!(msg.starts_with("KELD-CORE-033"), "{msg}");
    }

    #[test]
    fn finds_config_from_nested_dir() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().join("app");
        fs::create_dir_all(root.join("src")).expect("src");
        fs::write(root.join("keld.config.ts"), "export default {}\n").expect("config");
        assert_eq!(
            find_project_root(&root.join("src"))
                .expect("owned project discovery")
                .as_deref(),
            Some(root.as_path())
        );
    }

    #[test]
    fn missing_config_is_none() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert_eq!(find_project_root(dir.path()).expect("owned search"), None);
    }

    #[test]
    fn find_project_root_skips_an_ancestor_owned_by_another_principal() {
        let dir = tempfile::tempdir().expect("tempdir");
        let trusted_project = dir.path().join("trusted-project");
        let foreign_boundary = trusted_project.join("foreign-boundary");
        let cwd = foreign_boundary.join("nested");
        fs::create_dir_all(&cwd).expect("nested cwd");
        fs::write(
            trusted_project.join("keld.config.ts"),
            "export default {}\n",
        )
        .expect("higher trusted config");

        let selected = find_project_root_with_owner_check(&cwd, |candidate| {
            if candidate == foreign_boundary {
                Err(ProjectOwnershipError::foreign(candidate.to_owned()))
            } else {
                Ok(())
            }
        })
        .expect("an unowned boundary without a config stops discovery cleanly");

        assert_eq!(
            selected, None,
            "the walk must not skip a foreign boundary and adopt a higher config"
        );
    }

    #[test]
    fn find_project_root_rejects_a_foreign_candidate_config() {
        let dir = tempfile::tempdir().expect("tempdir");
        let foreign_project = dir.path().join("foreign-project");
        let cwd = foreign_project.join("nested");
        fs::create_dir_all(&cwd).expect("nested cwd");
        fs::write(
            foreign_project.join("keld.config.ts"),
            "export default {}\n",
        )
        .expect("foreign config");

        let error = find_project_root_with_owner_check(&cwd, |candidate| {
            if candidate == foreign_project {
                Err(ProjectOwnershipError::foreign(candidate.to_owned()))
            } else {
                Ok(())
            }
        })
        .expect_err("a foreign candidate config must be an explicit ownership fault");

        assert!(error.to_string().contains("KELD-CLI-049"), "{error}");
        assert!(
            error
                .to_string()
                .contains(&foreign_project.display().to_string()),
            "{error}"
        );
    }

    #[test]
    fn run_dev_echo_missing_config_is_cli_032() {
        let dir = tempfile::tempdir().expect("tempdir");
        let err = run_dev_echo(dir.path()).expect_err("missing config must fail before spawn");
        let msg = err.to_string();
        assert!(msg.contains("KELD-CLI-032"), "{msg}");
        assert!(msg.contains("keld.config.ts"), "{msg}");
        assert!(msg.contains("[FAIL] project"), "{msg}");
        assert!(
            !msg.contains("bun child"),
            "must fail at doctor, not at spawn: {msg}"
        );
    }

    #[test]
    fn run_dev_echo_missing_renderer_is_cli_032() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(dir.path().join("keld.config.ts"), "export default {}\n").expect("config");
        fs::create_dir_all(dir.path().join("src")).expect("src");
        fs::write(dir.path().join("src/main.ts"), "export {}\n").expect("main");
        let err = run_dev_echo(dir.path()).expect_err("missing renderer must fail before spawn");
        let msg = err.to_string();
        assert!(msg.contains("KELD-CLI-032"), "{msg}");
        assert!(msg.contains(RENDERER_LOAD_CODE), "{msg}");
        assert!(msg.contains("[FAIL] renderer"), "{msg}");
        assert!(msg.contains("index.html"), "{msg}");
        assert!(
            !msg.contains("bun child"),
            "must fail at doctor, not at spawn: {msg}"
        );
    }

    /// GH-1188 D15 at T2: staged-host preflight and doctor share the admitted
    /// facade contract. Missing renderer and invalid `initialWindow` remain errors;
    /// no separate CLI filter may suppress a doctor finding.
    #[cfg(windows)]
    #[test]
    fn staged_host_preflight_and_doctor_agree_on_windows_facade_admission() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::create_dir_all(dir.path().join("src")).expect("src");
        fs::write(dir.path().join("src/main.ts"), "export {}\n").expect("main");
        let config = dir.path().join("keld.config.ts");

        fs::write(&config, "export default {}\n").expect("renderer config");
        let msg = doctor_or_err(dir.path())
            .expect_err("a missing renderer must fail before staging")
            .to_string();
        assert!(msg.contains("[FAIL] renderer"), "{msg}");
        assert!(msg.contains(RENDERER_LOAD_CODE), "{msg}");

        fs::write(
            &config,
            "export default { initialWindow: \"window\" } as const;\n",
        )
        .expect("invalid facade config");
        let msg = doctor_or_err(dir.path())
            .expect_err("an invalid initialWindow must fail before staging")
            .to_string();
        assert!(msg.contains("KELD-CLI-047"), "{msg}");

        fs::write(
            &config,
            "export default { entry: \"src/main.ts\", initialWindow: \"none\" } as const;\n",
        )
        .expect("facade config");
        if let Err(error) = doctor_or_err(dir.path()) {
            let msg = error.to_string();
            assert!(!msg.contains("renderer"), "{msg}");
        }
        let doctor = run_checks(Some(dir.path()));
        let renderer = doctor
            .iter()
            .find(|check| check.label == "renderer")
            .expect("doctor renderer check");
        assert!(
            renderer.ok,
            "T2 admits the valid zero-renderer facade: {renderer:?}"
        );
        assert!(renderer.error.is_none());
        assert!(
            renderer.detail.contains("no initial renderer"),
            "{renderer:?}"
        );
    }

    #[test]
    fn window_title_comes_from_config_name() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(
            dir.path().join("keld.config.ts"),
            "export default {\n  name: \"from-config\",\n} as const;\n",
        )
        .expect("config");
        assert_eq!(hello_title_for_project(dir.path()), "from-config");
    }

    #[test]
    fn window_title_defaults_when_config_has_no_name() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(dir.path().join("keld.config.ts"), "export default {}\n").expect("config");
        assert_eq!(hello_title_for_project(dir.path()), DEFAULT_HELLO_TITLE);
        assert_eq!(DEFAULT_HELLO_TITLE, "Keld");
    }

    #[test]
    fn load_dev_window_html_uses_created_index_not_hello_constant() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::create::create_project(dir.path(), "demo").expect("create");
        let html = load_dev_window_html(&root).expect("renderer");
        assert!(html.contains("<h1>demo</h1>"), "{html}");
        assert!(html.contains("<title>demo</title>"), "{html}");
        assert!(html.contains("background: #000;"), "{html}");
        assert!(html.contains("color: #fff;"), "{html}");
        assert!(html.contains("color-scheme: dark;"), "{html}");
        assert!(html.contains("Rendered by the Keld host webview"), "{html}");
        assert!(
            !html.contains("Hello from WKWebView"),
            "must not substitute HELLO_HTML: {html}"
        );
        assert!(
            !html.contains("Phase 1 window-on-screen"),
            "must not substitute HELLO_HTML: {html}"
        );
    }

    #[test]
    fn load_dev_window_html_follows_config_renderer_path() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(
            dir.path().join("keld.config.ts"),
            "export default {\n  name: \"custom\",\n  renderer: \"ui/app.html\",\n} as const;\n",
        )
        .expect("config");
        fs::create_dir_all(dir.path().join("ui")).expect("ui");
        fs::write(
            dir.path().join("ui/app.html"),
            "<!DOCTYPE html><h1>kel29-renderer-marker</h1>\n",
        )
        .expect("html");
        let html = load_dev_window_html(dir.path()).expect("renderer");
        assert!(html.contains("kel29-renderer-marker"), "{html}");
        assert!(!html.contains("Hello from WKWebView"), "{html}");
    }

    #[test]
    fn load_dev_window_html_defaults_to_index_when_renderer_omitted() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(dir.path().join("keld.config.ts"), "export default {}\n").expect("config");
        fs::write(
            dir.path().join("index.html"),
            "<!DOCTYPE html><p>default-index</p>\n",
        )
        .expect("html");
        let html = load_dev_window_html(dir.path()).expect("renderer");
        assert!(html.contains("default-index"), "{html}");
    }

    #[test]
    fn legacy_window_loader_refuses_facade_instead_of_inventing_an_index_window() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(
            dir.path().join("keld.config.ts"),
            "export default { initialWindow: 'none' } as const;",
        )
        .expect("facade config");
        fs::write(dir.path().join("index.html"), "<p>must not load</p>").expect("index");
        let error = load_dev_window_html(dir.path())
            .expect_err("facade has no initial renderer, even if index exists");
        let text = error.to_string();
        assert!(text.contains("KELD-CLI-047"), "{text}");
        assert!(text.contains("no initial renderer"), "{text}");
    }

    #[test]
    fn load_dev_window_html_missing_file_is_cli_035() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(
            dir.path().join("keld.config.ts"),
            "export default {\n  renderer: \"index.html\",\n} as const;\n",
        )
        .expect("config");
        let err = load_dev_window_html(dir.path()).expect_err("missing renderer");
        let msg = err.to_string();
        assert!(msg.contains(RENDERER_LOAD_CODE), "{msg}");
        assert!(msg.contains("index.html"), "{msg}");
        assert!(msg.contains("missing"), "{msg}");
        assert!(msg.contains("keld.config.ts"), "{msg}");
        assert!(
            !msg.contains("Hello from WKWebView"),
            "must not fall back to HELLO_HTML: {msg}"
        );
    }

    #[test]
    fn load_dev_window_html_rejects_parent_dir() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(
            dir.path().join("keld.config.ts"),
            "export default {\n  renderer: \"../outside.html\",\n} as const;\n",
        )
        .expect("config");
        let err = load_dev_window_html(dir.path()).expect_err("traversal must fail");
        let msg = err.to_string();
        assert!(msg.contains(RENDERER_LOAD_CODE), "{msg}");
        assert!(msg.contains("relative"), "{msg}");
        assert!(msg.contains("../outside.html"), "{msg}");
    }

    #[test]
    fn load_dev_window_html_rejects_absolute_path() {
        let dir = tempfile::tempdir().expect("tempdir");
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        let abs = "/tmp/keld-dev-abs.html";
        #[cfg(windows)]
        let abs = r"C:\keld-dev-abs.html";
        fs::write(
            dir.path().join("keld.config.ts"),
            format!("export default {{\n  renderer: \"{abs}\",\n}} as const;\n"),
        )
        .expect("config");
        let err = load_dev_window_html(dir.path()).expect_err("absolute must fail");
        let msg = err.to_string();
        assert!(msg.contains(RENDERER_LOAD_CODE), "{msg}");
        assert!(msg.contains("relative"), "{msg}");
        assert!(msg.contains(abs), "{msg}");
    }
}
