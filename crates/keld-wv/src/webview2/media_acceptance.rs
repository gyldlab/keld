//! Opt-in Windows fixture. This module is absent from default shipping builds.
#![deny(unsafe_op_in_unsafe_fn)]

pub(super) mod adopted_close_control;
pub(super) mod exit_wake_control;
pub(super) mod host_window_probe;
pub(super) mod release_receipt_control;

use std::cell::{Cell, RefCell};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[path = "../../tests/fixtures/windows_renderer_http.rs"]
mod windows_renderer_http;
use windows_renderer_http::{
    PendingRendererRequest, RendererRequestRead, accept_renderer_connection,
    read_renderer_request_line,
};

use keld_guard::{Decision, PermissionsManifest, Principal};
use tao::platform::windows::EventLoopBuilderExtWindows;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PERMISSION_KIND, COREWEBVIEW2_PERMISSION_KIND_CAMERA,
    COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, COREWEBVIEW2_PERMISSION_STATE,
    COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
    COREWEBVIEW2_PERMISSION_STATE_DENY, ICoreWebView2PermissionRequestedEventArgs,
};
use webview2_com::WebMessageReceivedEventHandler;
use windows::Win32::Foundation::{E_UNEXPECTED, LPARAM, WPARAM};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_NULL};
use windows::core::PWSTR;

use super::tests::run_with_watchdog;
use super::{
    CoreWebView2EnvironmentOptions, E_POINTER, EventLoopBuilder, NavTarget,
    PermissionRequestedEventHandler, WebEngine, WebView2Engine, WebviewSpec, WindowsLoopEvent,
    WvError, create_environment_with_options, matching_browser_exit, runtime_version,
    wait_with_pump, webview_media_principal,
};
use crate::{LogicalSize, media::manifest_fingerprint};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;

const FIXTURE_DEADLINE: Duration = Duration::from_mins(1);
/// Kill switch for the two swallowed-event children (host site and probe
/// site) alone. Each waits out the full production post-exit grace on
/// purpose, and the host child asserts its failure within twice that grace,
/// so the watchdog is the normal fixture budget plus that ceiling. A literal
/// here would silently censor both cases the next time the grace is
/// re-measured (KEL-270 F55: the 60 s fixture budget cut the probe case at
/// an 85 s grace).
const SWALLOWED_EXIT_FIXTURE_DEADLINE: Duration =
    FIXTURE_DEADLINE.saturating_add(super::BROWSER_EXIT_GRACE.saturating_mul(2));
const WATCHDOG_PROBE_DEADLINE: Duration = Duration::from_millis(100);
const PARENT_DEADLINE_MARGIN: Duration = Duration::from_secs(30);

#[derive(Default)]
struct Evidence {
    active: bool,
    manifest: Option<PermissionsManifest>,
    registration: Option<(usize, i64)>,
    adapter_decisions: Vec<(u64, Option<Principal>, String, String, u32)>,
    effects: Vec<(i32, i32, i32, i32, String, usize, u32)>,
}

thread_local! {
    static EVIDENCE: RefCell<Evidence> = RefCell::new(Evidence::default());
    static COM_LIFETIME_PHASES: Cell<bool> = const { Cell::new(false) };
    static GH814_FIXTURE_RUNTIME_PROBES: Cell<u32> = const { Cell::new(0) };
    static COM_PHASE_CLOCK: Cell<Option<Instant>> = const { Cell::new(None) };
    static COM_PUMP_COUNTS: Cell<(u64, u64, u64)> = const { Cell::new((0, 0, 0)) };
    static COM_BROWSER_LOG: RefCell<Option<std::path::PathBuf>> = const { RefCell::new(None) };
}

/// Test-only census of native loader calls on the selected fixture thread.
/// Reset before each fixture generation; a second query is not a receipt of
/// the constructor's original selected preflight.
pub(super) fn gh814_record_runtime_probe() {
    GH814_FIXTURE_RUNTIME_PROBES.with(|probes| probes.set(probes.get() + 1));
}

/// The failure-only native environment argument oracle. It is absent from
/// shipping builds and never permits a real COM launch to succeed.
pub(super) fn gh814_force_fixture_environment_timeout() -> bool {
    std::env::var_os("KELD_GH814_FIXTURE_FORCE_ENV_TIMEOUT").is_some()
}

#[derive(Default)]
struct ControllerCustodyEvidence {
    active: bool,
    expire_after_call: Option<Instant>,
    calls: u32,
    returns: u32,
    callbacks: u32,
    completions: Vec<(i32, bool, u32)>,
    close_results: Vec<i32>,
    retained: Option<super::ICoreWebView2Controller>,
    browser_exits: Vec<(u32, bool)>,
}

thread_local! {
    static CONTROLLER_CUSTODY_EVIDENCE: RefCell<ControllerCustodyEvidence> =
        RefCell::new(ControllerCustodyEvidence::default());
}

fn observe_controller_phase(stage: &'static str) {
    let expire = CONTROLLER_CUSTODY_EVIDENCE.with_borrow_mut(|facts| {
        if !facts.active {
            return None;
        }
        match stage {
            "controller-call-enter" => facts.calls += 1,
            "controller-call-returned" => {
                facts.returns += 1;
                return facts.expire_after_call.take();
            }
            "controller-callback-enter" => facts.callbacks += 1,
            _ => {}
        }
        None
    });
    if let Some(deadline) = expire {
        // Deliberate deadline-expiry stimulus, not a sleep or an estimate of
        // callback progress. Do not pump: the production wait must abandon
        // an accepted native request before its completion is dispatched.
        while Instant::now() < deadline {
            std::thread::yield_now();
        }
    }
}

pub(super) fn observe_controller_completion(
    status: &windows::core::Result<()>,
    controller: Option<&super::ICoreWebView2Controller>,
) {
    CONTROLLER_CUSTODY_EVIDENCE.with_borrow_mut(|facts| {
        if facts.active {
            // SAFETY: read-only current-thread identity; no handle is opened.
            let thread = unsafe { GetCurrentThreadId() };
            facts.completions.push((
                status.as_ref().err().map_or(0, |error| error.code().0),
                controller.is_some(),
                thread,
            ));
            // Keep an independent reference so final COM release cannot mask
            // an omitted explicit Close in the unclaimed-controller owner.
            facts.retained = controller.cloned();
        }
    });
}

pub(super) fn observe_controller_close_result(result: &windows::core::Result<()>) {
    CONTROLLER_CUSTODY_EVIDENCE.with_borrow_mut(|facts| {
        if facts.active {
            facts
                .close_results
                .push(result.as_ref().err().map_or(0, |error| error.code().0));
        }
    });
}

/// Flush each phase before the fixture watchdog can terminate the process.
pub(super) fn observe_com_phase(stage: &'static str) {
    observe_controller_phase(stage);
    COM_LIFETIME_PHASES.with(|enabled| {
        if enabled.get() {
            let elapsed = COM_PHASE_CLOCK.with(|clock| {
                let start = clock.get().unwrap_or_else(|| {
                    let now = Instant::now();
                    clock.set(Some(now));
                    now
                });
                start.elapsed()
            });
            let (waits, timeouts, posted) = COM_PUMP_COUNTS.with(Cell::get);
            println!(
                "KELD_COM_PHASE stage={stage} elapsed_ms={} waits={waits} timeouts={timeouts} posted={posted}",
                elapsed.as_millis()
            );
            let _ = std::io::Write::flush(&mut std::io::stdout());
            if stage == "launch-deadline-expired" {
                COM_BROWSER_LOG.with_borrow(|path| {
                    if let Some(path) = path {
                        use std::io::{Read as _, Seek as _, SeekFrom};
                        let output = (|| -> std::io::Result<Vec<u8>> {
                            let mut file = std::fs::File::open(path)?;
                            let start = file.metadata()?.len().saturating_sub(65_536);
                            file.seek(SeekFrom::Start(start))?;
                            let mut bytes = Vec::new();
                            file.take(65_536).read_to_end(&mut bytes)?;
                            Ok(bytes)
                        })();
                        match output {
                            Ok(bytes) => eprintln!(
                                "KELD_COM_BROWSER_LOG_BEGIN path={}\n{}\nKELD_COM_BROWSER_LOG_END",
                                path.display(),
                                String::from_utf8_lossy(&bytes)
                            ),
                            Err(error) => eprintln!(
                                "KELD_COM_BROWSER_LOG_UNAVAILABLE path={} error={error}",
                                path.display()
                            ),
                        }
                    }
                });
            }
        }
    });
}

/// Diagnostic counters only: never participates in the production wait decision.
pub(super) fn observe_com_pump(timed_out: bool, posted: bool) {
    COM_LIFETIME_PHASES.with(|enabled| {
        if enabled.get() {
            COM_PUMP_COUNTS.with(|counts| {
                let (waits, timeouts, messages) = counts.get();
                counts.set((
                    waits + 1,
                    timeouts + u64::from(timed_out),
                    messages + u64::from(posted),
                ));
            });
        }
    });
}

// Test-only native observation. GetModuleHandleW reads the module table of
// THIS fixture process. A browser version query or an installed file alone
// cannot establish which Evergreen DLL the failing process loaded.
#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "GetModuleHandleW"]
    fn gh814_get_module_handle_w(name: *const u16) -> *mut std::ffi::c_void;
    #[link_name = "GetModuleFileNameW"]
    fn gh814_get_module_file_name_w(
        module: *mut std::ffi::c_void,
        buffer: *mut u16,
        capacity: u32,
    ) -> u32;
}

fn gh814_loaded_module_path(name: &str) -> Result<Option<std::path::PathBuf>, WvError> {
    use std::os::windows::ffi::OsStringExt as _;

    if name.is_empty() || name.contains('\0') {
        return Err(failure("invalid module probe name"));
    }
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: the NUL-terminated name is valid for the duration of this
    // read-only current-process module query; no module reference is acquired.
    let handle = unsafe { gh814_get_module_handle_w(wide.as_ptr()) };
    if handle.is_null() {
        return Ok(None);
    }
    let mut buffer = [0_u16; 4096];
    let capacity = u32::try_from(buffer.len())
        .map_err(|_| failure("current-process module path buffer exceeds Win32 capacity"))?;
    // SAFETY: the handle came from this process's module table; buffer is
    // writable for exactly capacity UTF-16 units. The API copies a path.
    let count =
        unsafe { gh814_get_module_file_name_w(handle, buffer.as_mut_ptr(), capacity) } as usize;
    if count == 0 || count >= buffer.len() {
        return Err(failure(
            "current-process module path query failed or truncated",
        ));
    }
    let path = std::path::PathBuf::from(std::ffi::OsString::from_wide(&buffer[..count]));
    if !path
        .file_name()
        .and_then(|part| part.to_str())
        .is_some_and(|part| part.eq_ignore_ascii_case(name))
    {
        return Err(failure(
            "current-process module name changed during observation",
        ));
    }
    Ok(Some(path))
}

fn gh814_module_file_digest(path: &Path) -> Result<String, WvError> {
    use sha2::Digest as _;

    let mut source = std::fs::File::open(path).map_err(failure)?;
    let mut sha = sha2::Sha256::new();
    let mut block = [0_u8; 8 * 1024];
    loop {
        let count = source.read(&mut block).map_err(failure)?;
        if count == 0 {
            break;
        }
        sha.update(&block[..count]);
    }
    Ok(sha
        .finalize()
        .iter()
        .fold(String::new(), |hex, byte| format!("{hex}{byte:02x}")))
}

fn gh814_observe_first_controller(stage: &'static str, apartment: &'static str, digest: bool) {
    let module = match gh814_loaded_module_path("EmbeddedBrowserWebView.dll") {
        Ok(None) => String::from("module=not_loaded file_sha256=none"),
        Err(_) => String::from("module=query_failed file_sha256=none"),
        Ok(Some(path)) => {
            let file_hash = if digest {
                gh814_module_file_digest(&path).unwrap_or_else(|_| String::from("unreadable"))
            } else {
                String::from("not_sampled_before_launch")
            };
            format!("module=loaded file_sha256={file_hash}")
        }
    };
    // Do not disclose the module path, user profile, PID or COM thread ID.
    // The file digest describes the on-disk image at observation time, not
    // immutable mapped bytes. Existing launch-timeout stderr owns the actual
    // callback-channel, same-STA thread comparison and pump-return evidence.
    println!(
        "KELD_GH814_FIRST_CONTROLLER stage={stage} process=current apartment={apartment} {module}"
    );
    let _ = std::io::Write::flush(&mut std::io::stdout());
}

pub(super) fn fixture_manifest() -> PermissionsManifest {
    EVIDENCE.with_borrow_mut(|e| e.manifest.take().unwrap_or_default())
}

pub(super) fn observe_registration(identity: usize, token: i64) {
    EVIDENCE.with_borrow_mut(|e| {
        if e.active {
            e.registration = Some((identity, token));
        }
    });
}

pub(crate) fn observe_adapter_decision(
    manifest: &PermissionsManifest,
    principal: Option<Principal>,
    capability: &str,
    decision: &Decision,
) {
    EVIDENCE.with_borrow_mut(|evidence| {
        if evidence.active {
            let code = match decision {
                Decision::Allow(_) => "allow",
                Decision::Deny(reason) => reason.code(),
            };
            // SAFETY: querying the current thread needs no handles or initialization.
            let tid = unsafe { GetCurrentThreadId() };
            evidence.adapter_decisions.push((
                manifest_fingerprint(manifest),
                principal,
                capability.to_owned(),
                code.to_owned(),
                tid,
            ));
        }
    });
}

pub(super) fn observe_production_effect(
    kind: COREWEBVIEW2_PERMISSION_KIND,
    before: COREWEBVIEW2_PERMISSION_STATE,
    requested: COREWEBVIEW2_PERMISSION_STATE,
    after: COREWEBVIEW2_PERMISSION_STATE,
    uri: String,
    sender_identity: usize,
) {
    EVIDENCE.with_borrow_mut(|evidence| {
        if evidence.active {
            // SAFETY: the current-thread query has no preconditions.
            let tid = unsafe { GetCurrentThreadId() };
            evidence.effects.push((
                kind.0,
                before.0,
                requested.0,
                after.0,
                uri,
                sender_identity,
                tid,
            ));
        }
    });
}

pub(super) fn observe_browser_exit(
    site: super::ReleaseSite,
    actual: u32,
    current: super::BrowserInstance,
    normal: bool,
) {
    // Raw SDK callback facts precede the production receipt filter and send.
    adopted_close_control::observe_browser_exit(site, actual, current, normal);
    let expected = current.pid;
    CONTROLLER_CUSTODY_EVIDENCE.with_borrow_mut(|facts| {
        if facts.active {
            facts.browser_exits.push((actual, normal));
        }
    });
    println!("KELD_MEDIA_BROWSER_EXIT pid={actual} expected={expected} normal={normal}");
}

/// Environment selector for the deterministic `BrowserProcessExited` fault.
///
/// `host` swallows the engine's own release event; `probe` swallows the
/// exclusive-UDF scavenge probe's event. Only the media-acceptance libtest
/// binary compiles this hook; shipping builds carry no such switch.
const SWALLOW_BROWSER_EXIT_ENV: &str = "KELD_PROFILE_TEST_SWALLOW_BROWSER_EXIT";

static SWALLOWED_BROWSER_EXIT_AT: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

static PROBE_WINDOW_CREATION_FAILED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Injects the hidden predecessor-window setup failure only in this test binary.
pub(super) fn fail_probe_window_creation() -> bool {
    if std::env::var_os(SWALLOW_BROWSER_EXIT_ENV).is_some_and(|site| site == "probe-window") {
        PROBE_WINDOW_CREATION_FAILED.store(true, std::sync::atomic::Ordering::Release);
        println!("KELD_PROFILE_FAULT hidden-probe-window-creation");
        true
    } else {
        false
    }
}

/// Returns `true` when the fixture selected this site's event for swallowing.
///
/// Records the first swallow instant so the child can prove the product
/// failed within the post-exit grace of the fault, not at an unrelated bound.
pub(super) fn swallow_browser_exit(site: super::ReleaseSite) -> bool {
    let Some(selected) = std::env::var_os(SWALLOW_BROWSER_EXIT_ENV) else {
        return false;
    };
    let site = site.name();
    if selected != site {
        return false;
    }
    let _ = SWALLOWED_BROWSER_EXIT_AT.set(Instant::now());
    println!("KELD_PROFILE_FAULT swallowed-browser-exit site={site}");
    true
}

static GRACE_ARMED_AT: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

/// Evidence line for the instant a release barrier observed its browser
/// process handle signaled and armed the post-exit grace.
///
/// Records the first arming instant so a fault child can bound the failure
/// from the grace's own start, not from the swallow instant: the swallowed
/// event and the arming poll are ordered only by the OS, so a swallow-relative
/// lower bound held by timer overshoot alone. `shutdown` is the healthy
/// shutdown this barrier observed, from `Close` to the signaled handle: the
/// measurement behind `BROWSER_SHUTDOWN_HANG_GUARD`. Paired with the release
/// line of the same site and run, the difference is the termination-to-event
/// latency behind `BROWSER_EXIT_GRACE`.
pub(super) fn observe_grace_armed(
    grace_armed_at: Instant,
    site: super::ReleaseSite,
    shutdown: Duration,
    grace: Duration,
) {
    let _ = GRACE_ARMED_AT.set(grace_armed_at);
    println!(
        "KELD_PROFILE_GRACE armed=post-exit site={} shutdown_ms={} grace_ms={}",
        site.name(),
        shutdown.as_millis(),
        grace.as_millis()
    );
}

/// Evidence line for a barrier proven by its event after it was armed.
///
/// `since_arming` runs from `Close` to the event, which `WebView2` raises
/// after the browser process has terminated, so it bounds the healthy
/// shutdown from above. The host path usually drains the event in the same
/// poll that first sees the handle signaled, so this line, not the grace
/// line, is the host-own shutdown measurement behind
/// `BROWSER_SHUTDOWN_HANG_GUARD`.
pub(super) fn observe_barrier_released(site: super::ReleaseSite, since_arming: Duration) {
    println!(
        "KELD_PROFILE_RELEASE observed=event site={} since_arming_ms={}",
        site.name(),
        since_arming.as_millis()
    );
}

/// Evidence line for a predecessor leaf the scavenger retained because its
/// probe could not prove release (architecture 05: quarantined for a later pass).
pub(super) fn observe_scavenge_retained(error: &WvError) {
    println!("KELD_PROFILE_SCAVENGE retained=unproven error={error}");
}

pub(super) fn permission_uri(
    args: &ICoreWebView2PermissionRequestedEventArgs,
) -> windows::core::Result<String> {
    let mut pointer = PWSTR::null();
    // SAFETY: the callback owns live args and this is a writable LPWSTR output.
    unsafe { args.Uri(&raw mut pointer) }?;
    if pointer.is_null() {
        return Err(windows::core::Error::from(E_POINTER));
    }
    // SAFETY: successful Uri returned one COM-allocated NUL-terminated string.
    let value = unsafe { pointer.to_string() };
    // SAFETY: release that allocation exactly once after decoding it.
    unsafe { CoTaskMemFree(Some(pointer.as_ptr().cast())) };
    Ok(value?)
}

fn failure(detail: impl std::fmt::Display) -> WvError {
    WvError::Webview(format!("media acceptance: {detail}"))
}

fn send_and_wake<T>(
    sender: &mpsc::Sender<T>,
    value: T,
    thread_id: u32,
) -> windows::core::Result<()> {
    sender
        .send(value)
        .map_err(|_| windows::core::Error::from(E_UNEXPECTED))?;
    // SAFETY: thread_id identifies the owning UI STA. Only a wake message is
    // posted; no COM object or window is accessed from the HTTP worker.
    // GetMessage can dispatch a sent COM message without returning. A posted
    // WM_NULL makes wait_with_pump return to its receiver check even in that case.
    // https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getmessagew
    unsafe { PostThreadMessageW(thread_id, WM_NULL, WPARAM(0), LPARAM(0)) }
}

fn owned_string(pointer: PWSTR) -> Result<String, WvError> {
    if pointer.is_null() {
        return Err(failure("COM returned a null string"));
    }
    // SAFETY: callers pass successful WebView2 LPWSTR getter output. Decode before
    // releasing its single COM allocation, including on UTF-16 decode failure.
    let value = unsafe { pointer.to_string() };
    // SAFETY: this is the allocation returned by the successful getter above.
    unsafe { CoTaskMemFree(Some(pointer.as_ptr().cast())) };
    value.map_err(failure)
}

fn same_directory(actual: &str, expected: &Path) -> Result<(), WvError> {
    let actual = std::fs::canonicalize(actual).map_err(failure)?;
    let expected = std::fs::canonicalize(expected).map_err(failure)?;
    if actual != expected {
        return Err(failure(format!(
            "UDF override: actual={} expected={}",
            actual.display(),
            expected.display()
        )));
    }
    Ok(())
}

/// Runs one real `WebView2` media-callback case on the libtest-owned Windows UI thread.
///
/// Enabled only in the libtest executable by the non-default `media-acceptance`
/// development feature. `KELD_MEDIA_KIND`, `KELD_MEDIA_MODE`, and
/// `KELD_MEDIA_MANIFEST` select the row. Controls install no Keld adapter and must be
/// rejected by the same provenance oracle. Fake capture devices
/// are confined to a newly created, read-back-verified fixture profile. No fake-UI
/// flag is used; force-allow replaces only this fixture's callback to qualify its
/// synthetic devices. The fixture exits 124 if its process deadline expires.
/// This proves callback provenance, not profile
/// restart/revocation or absence of every transient platform prompt.
///
/// # Errors
/// Returns an error for missing runtime, API/identity/receipt failures, unexpected
/// JavaScript behavior, a control accepted by the oracle, or incomplete cleanup.
fn run_media_acceptance() -> Result<(), WvError> {
    let watchdog_probe = std::env::var("KELD_MEDIA_WATCHDOG_PROBE").ok();
    match watchdog_probe.as_deref() {
        Some("work") => run_with_watchdog(WATCHDOG_PROBE_DEADLINE, block_watchdog_probe),
        Some("outer") => block_outer_deadline_probe(),
        None => run_with_watchdog(FIXTURE_DEADLINE, run_media_acceptance_inner),
        Some(_) => Err(failure("unknown watchdog probe mode")),
    }
}

fn block_watchdog_probe() -> Result<(), WvError> {
    println!("KELD_MEDIA_PHASE watchdog-probe-work-block");
    let _ = std::io::stdout().flush();
    let (_block_tx, block_rx) = mpsc::channel::<()>();
    let _ = block_rx.recv();
    Err(failure("watchdog probe returned before process exit"))
}

/// A real native child blocks after publishing a flush-complete phase marker;
/// the independent PowerShell parent must terminate it within its unchanged
/// five-second outer deadline. Avoid cold-launching legacy powershell.exe,
/// which can exhaust that budget before executing its first statement.
fn block_outer_deadline_probe() -> Result<(), WvError> {
    println!("KELD_MEDIA_PHASE outer-probe-block");
    std::io::stdout().flush().map_err(failure)?;
    let (_block_tx, block_rx) = mpsc::channel::<()>();
    let _ = block_rx.recv();
    Err(failure(
        "outer-deadline probe returned before parent termination",
    ))
}

fn run_media_acceptance_inner() -> Result<(), WvError> {
    let parent_deadline = std::env::var("KELD_MEDIA_PARENT_DEADLINE_MS")
        .map_err(|_| failure("KELD_MEDIA_PARENT_DEADLINE_MS is required"))?;
    if !parent_deadline_is_valid(&parent_deadline) {
        return Err(failure(format!(
            "parent deadline must be at least {} milliseconds",
            (FIXTURE_DEADLINE + PARENT_DEADLINE_MARGIN).as_millis()
        )));
    }
    let kind = std::env::var("KELD_MEDIA_KIND")
        .map_err(|_| failure("KELD_MEDIA_KIND must be camera or microphone"))?;
    let mode = std::env::var("KELD_MEDIA_MODE").map_err(|_| {
        failure("KELD_MEDIA_MODE must be guarded, removed-guard, adapter-bypass, or force-allow")
    })?;
    let (constraints, track_kind) = match kind.as_str() {
        "camera" => ("{video:true}", "video"),
        "microphone" => ("{audio:true}", "audio"),
        _ => return Err(failure("unknown media kind")),
    };
    if !matches!(
        mode.as_str(),
        "guarded" | "removed-guard" | "adapter-bypass" | "force-allow"
    ) {
        return Err(failure("unknown control mode"));
    }
    let manifest_case = std::env::var("KELD_MEDIA_MANIFEST")
        .map_err(|_| failure("KELD_MEDIA_MANIFEST must be empty or app-grants"))?;
    let manifest = match manifest_case.as_str() {
        "empty" => PermissionsManifest::default(),
        "app-grants" => {
            keld_guard::parse_manifest(r#"{"app":{"web":{"camera":["*"],"microphone":["*"]}}}"#)
                .map_err(failure)?
        }
        _ => return Err(failure("unknown manifest case")),
    };
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(failure)?
        .as_nanos();
    let directory = std::env::temp_dir().join(format!("keld-media-{}-{nonce}", std::process::id()));
    std::fs::create_dir(&directory).map_err(failure)?;
    println!("KELD_MEDIA_PROFILE {}", directory.display());
    let result = run_case(
        &kind,
        &mode,
        constraints,
        track_kind,
        nonce,
        &directory,
        manifest,
    );
    // run_case must finish the browser-release barrier before returning success.
    // On error preserve the exact directory for diagnosis; never retry removal.
    if result.is_ok() {
        std::fs::remove_dir_all(&directory).map_err(failure)?;
    } else {
        eprintln!("KELD_MEDIA_RETAINED {}", directory.display());
    }
    result
}

fn blank_spec() -> WebviewSpec {
    WebviewSpec {
        title: "Keld media acceptance".to_owned(),
        initial: NavTarget::Html("<!doctype html><title>setup</title>".to_owned()),
        size: LogicalSize {
            width: 640.0,
            height: 480.0,
        },
    }
}

fn media_spec(url: String) -> WebviewSpec {
    WebviewSpec {
        title: "Keld media acceptance".to_owned(),
        initial: NavTarget::Url(url),
        size: LogicalSize {
            width: 640.0,
            height: 480.0,
        },
    }
}

fn destroy_primers(
    engine: &mut WebView2Engine,
    count: usize,
) -> Result<Option<crate::WebviewId>, WvError> {
    let blank = blank_spec();
    let mut last = None;
    for _ in 0..count {
        let primer = engine.create(&blank)?;
        engine.destroy(primer)?;
        if !matches!(
            engine.navigate(primer, NavTarget::Html(String::new())),
            Err(WvError::UnknownWebview { .. })
        ) {
            return Err(failure("destroyed view remained navigable"));
        }
        println!("KELD_MEDIA_PHASE primer-destroyed id={}", primer.0);
        last = Some(primer);
    }
    Ok(last)
}

fn parent_deadline_is_valid(value: &str) -> bool {
    value.parse::<u64>().is_ok_and(|milliseconds| {
        Duration::from_millis(milliseconds) >= FIXTURE_DEADLINE + PARENT_DEADLINE_MARGIN
    })
}

/// The fixture page: it blocks on its nonce-bound release request until the
/// independent observers exist, then requests media and posts the outcome.
fn media_page_html(nonce: u128, constraints: &str, track_kind: &str) -> String {
    format!(
        r"<!doctype html><script>
(async()=>{{await fetch('/{nonce}/release',{{cache:'no-store'}});
try{{const stream=await navigator.mediaDevices.getUserMedia({constraints});
const matching=stream.getTracks().filter(track=>track.kind==='{track_kind}'&&track.readyState==='live');
if(matching.length===0)throw new DOMException('no requested live track','KeldNoLiveTrack');
for(const track of stream.getTracks())track.stop();
chrome.webview.postMessage('{nonce}:resolved:{track_kind}:'+matching.length+':'+matching.every(track=>track.readyState==='ended'));
}}catch(error){{chrome.webview.postMessage('{nonce}:'+window.isSecureContext+':'+error.name)}}}})();
</script>"
    )
}

fn run_case(
    kind: &str,
    mode: &str,
    constraints: &str,
    track_kind: &str,
    nonce: u128,
    directory: &Path,
    manifest: PermissionsManifest,
) -> Result<(), WvError> {
    let runtime = runtime_version()?;
    let mut event_loop = EventLoopBuilder::<WindowsLoopEvent>::with_user_event();
    // The ignored libtest entrypoint runs on a harness worker. Windows supports
    // a dedicated UI/message thread; every COM object and callback remains on
    // this same fixture thread.
    event_loop.with_any_thread(true);
    let event_loop = super::activation_observer::EngineEventLoop::build(&mut event_loop);
    // This fixture retains environment/observer clones after dropping its
    // engine; its own COM reference must outlive those clones as well.
    let _com = super::initialize_com_sta()?;
    // SAFETY: thread ID query is unconditional.
    let tid = unsafe { GetCurrentThreadId() };
    let environment = fixture_environment(directory)?;
    let browser_binding = Arc::new(super::BrowserBinding::new());
    let browser_exit = super::observe_profile_browser_exit(
        &environment,
        Arc::clone(&browser_binding),
        None,
        super::ReleaseSite::Host,
    )?;
    println!("KELD_MEDIA_PHASE environment-ready");
    let mut engine = WebView2Engine::from_environment(
        super::initialize_com_sta()?,
        event_loop,
        environment.clone(),
    );
    let primer_count = if kind == "camera" { 1 } else { 2 };
    let last_primer = destroy_primers(&mut engine, primer_count)?;
    println!("KELD_MEDIA_PHASE primers-destroyed count={primer_count}");
    let listener = TcpListener::bind("127.0.0.1:0").map_err(failure)?;
    let address = listener.local_addr().map_err(failure)?;
    let url = format!("http://{address}/{nonce}/");
    let expected_origin = format!("http://{address}/");
    let html = media_page_html(nonce, constraints, track_kind);
    let (release_tx, release_rx) = mpsc::channel();
    let (message_tx, message_rx) = mpsc::channel();
    let on_http_error = http_error_reporter(message_tx.clone());
    let server = serve_page(listener, html, nonce, release_rx, on_http_error);
    let expected_manifest = manifest_fingerprint(&manifest);
    EVIDENCE.with_borrow_mut(|e| {
        *e = Evidence {
            active: true,
            manifest: Some(manifest),
            ..Evidence::default()
        };
    });
    // Use the production constructor's first navigation. The page blocks on
    // its nonce-bound release request until the independent observers exist.
    let media_id = engine.create(&media_spec(url.clone()))?;
    if last_primer == Some(media_id) {
        return Err(failure("view id was reused"));
    }
    let principal = webview_media_principal(media_id);
    let view = engine.view(media_id)?;
    let browser_pid = super::webview_browser_process_id(&view.webview)
        .ok_or_else(|| failure("the media view reported no browser process id"))?;
    println!(
        "KELD_MEDIA_VIEW id={} browser_pid={browser_pid}",
        media_id.0
    );
    browser_binding.bind_once(browser_pid)?;
    let registration = EVIDENCE.with_borrow(|e| e.registration);
    let Some((identity, token)) = registration else {
        return Err(failure("production constructor did not register media"));
    };
    if identity != super::canonical_webview_identity(&view.webview).map_err(failure)? {
        return Err(failure("registration belongs to another view"));
    }
    if mode != "guarded" {
        // SAFETY: token was recorded from this live view's actual registration.
        unsafe { view.webview.remove_PermissionRequested(token) }.map_err(failure)?;
    }
    observe_request(&view.webview, mode, &url, message_tx)?;
    println!("KELD_MEDIA_PHASE observers-ready");
    release_tx
        .send(())
        .map_err(|_| failure("HTTP release receiver closed"))?;
    let result = wait_with_pump(message_rx).map_err(failure)?;
    println!("KELD_MEDIA_PROMISE {result:?}");
    let server_result = server.join().map_err(|_| failure("HTTP server panicked"))?;
    engine.destroy(media_id)?;
    println!("KELD_MEDIA_CLOSED waiting_for={browser_pid}");
    drop(engine);
    let receipt = wait_with_pump(browser_exit.receiver).map_err(failure)?;
    if receipt != super::BrowserExitReceipt::Normal(browser_binding.load()) {
        return Err(failure(
            "the media browser did not deliver its bound normal exit receipt",
        ));
    }
    super::remove_browser_exit_observer(&browser_exit.environment, browser_exit.token)?;
    drop(browser_exit.environment);
    drop(environment);
    server_result.map_err(failure)?;
    validate(Validation {
        kind,
        mode,
        nonce,
        principal,
        tid,
        manifest: expected_manifest,
        origin: &expected_origin,
        registration_identity: identity,
        view_id: media_id.0,
        browser_pid,
        result: &result?,
        runtime: &runtime,
    })
}

#[derive(Clone, Copy)]
struct Validation<'a> {
    kind: &'a str,
    mode: &'a str,
    nonce: u128,
    principal: Principal,
    tid: u32,
    manifest: u64,
    origin: &'a str,
    registration_identity: usize,
    view_id: u32,
    browser_pid: u32,
    result: &'a str,
    runtime: &'a str,
}

fn validate(input: Validation<'_>) -> Result<(), WvError> {
    let Validation {
        kind,
        mode,
        nonce,
        principal,
        tid,
        manifest: expected_manifest,
        origin: expected_origin,
        registration_identity,
        view_id,
        browser_pid,
        result,
        runtime,
    } = input;
    let evidence = EVIDENCE.with_borrow_mut(std::mem::take);
    let capability = format!("web.{kind}");
    let expected_kind = if kind == "camera" {
        COREWEBVIEW2_PERMISSION_KIND_CAMERA.0
    } else {
        COREWEBVIEW2_PERMISSION_KIND_MICROPHONE.0
    };
    let manifest_ok =
        evidence.adapter_decisions.first().map(|row| row.0) == Some(expected_manifest);
    let adapter_ok = evidence.adapter_decisions
        == vec![(
            expected_manifest,
            Some(principal),
            capability,
            "KELD-GUARD006".to_owned(),
            tid,
        )];
    let effect_ok = evidence.effects
        == vec![(
            expected_kind,
            COREWEBVIEW2_PERMISSION_STATE_DEFAULT.0,
            COREWEBVIEW2_PERMISSION_STATE_DENY.0,
            COREWEBVIEW2_PERMISSION_STATE_DENY.0,
            expected_origin.to_owned(),
            registration_identity,
            tid,
        )];
    let origin_ok = evidence.effects.len() == 1 && evidence.effects[0].4 == expected_origin;
    let denial_js_ok = result == format!("{nonce}:true:NotAllowedError");
    let accepted = manifest_ok && adapter_ok && effect_ok && origin_ok && denial_js_ok;
    let control_ok = mode != "guarded"
        && evidence.adapter_decisions.is_empty()
        && control_matches(
            ControlExpectation {
                mode,
                nonce,
                result,
                kind: expected_kind,
                origin: expected_origin,
                registration_identity,
                tid,
            },
            &evidence.effects,
        );
    let js_ok = if mode == "force-allow" {
        allow_result_matches(expected_kind, nonce, result)
    } else {
        denial_js_ok
    };
    let case_ok = accepted || control_ok;
    let (observed_kind, before, requested, after, origin_uri, sender_identity) = evidence
        .effects
        .first()
        .map_or((-1, -1, -1, -1, "missing", 0), |effect| {
            (
                effect.0,
                effect.1,
                effect.2,
                effect.3,
                effect.4.as_str(),
                effect.5,
            )
        });
    let (adapter_principal, adapter_capability, adapter_decision, adapter_tid) =
        observed_adapter(&evidence);
    println!(
        "KELD_MEDIA_RESULT kind={kind} mode={mode} nonce={nonce} runtime={runtime} host_pid={} browser_pid={browser_pid} view_id={view_id} tid={tid} manifest_fnv1a64={expected_manifest:016x} adapter_principal={adapter_principal} adapter_capability={adapter_capability} adapter_decision={adapter_decision} adapter_tid={adapter_tid} permission_kind={observed_kind} before={before} requested={requested} after={after} origin_uri={origin_uri} registration_identity={registration_identity:x} sender_identity={sender_identity:x} outcome={result} manifest={manifest_ok} adapter={adapter_ok} effect={effect_ok} origin={origin_ok} js={js_ok} control={control_ok} accepted={accepted} case_ok={case_ok}",
        std::process::id()
    );
    if mode == "guarded" && !accepted {
        return Err(failure(format!(
            "guarded oracle failed; js={result}; adapter_decisions={:?}; effects={:?}",
            evidence.adapter_decisions, evidence.effects
        )));
    }
    if mode != "guarded" && !control_ok {
        return Err(failure(
            "negative control did not isolate a missing adapter invocation",
        ));
    }
    Ok(())
}

fn observed_adapter(evidence: &Evidence) -> (String, &str, &str, u32) {
    evidence.adapter_decisions.first().map_or(
        (String::from("none"), "none", "none", 0),
        |decision| {
            let principal = match decision.1 {
                Some(Principal::Webview { id, generation }) => {
                    format!("webview:{id}:{generation}")
                }
                Some(Principal::AppProcess) => String::from("app"),
                Some(Principal::Plugin { id }) => format!("plugin:{id}"),
                None => String::from("none"),
            };
            (
                principal,
                decision.2.as_str(),
                decision.3.as_str(),
                decision.4,
            )
        },
    )
}

#[derive(Clone, Copy)]
struct ControlExpectation<'a> {
    mode: &'a str,
    nonce: u128,
    result: &'a str,
    kind: i32,
    origin: &'a str,
    registration_identity: usize,
    tid: u32,
}

fn control_matches(
    expected: ControlExpectation<'_>,
    effects: &[(i32, i32, i32, i32, String, usize, u32)],
) -> bool {
    let state = match expected.mode {
        "force-allow" => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
        _ => COREWEBVIEW2_PERMISSION_STATE_DENY,
    };
    let js_ok = if expected.mode == "force-allow" {
        allow_result_matches(expected.kind, expected.nonce, expected.result)
    } else {
        expected.result == format!("{}:true:NotAllowedError", expected.nonce)
    };
    effects
        == [(
            expected.kind,
            COREWEBVIEW2_PERMISSION_STATE_DEFAULT.0,
            state.0,
            state.0,
            expected.origin.to_owned(),
            expected.registration_identity,
            expected.tid,
        )]
        && js_ok
}

fn allow_result_matches(kind: i32, nonce: u128, result: &str) -> bool {
    let track_kind = if kind == COREWEBVIEW2_PERMISSION_KIND_CAMERA.0 {
        "video"
    } else if kind == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE.0 {
        "audio"
    } else {
        return false;
    };
    let prefix = format!("{nonce}:resolved:{track_kind}:");
    let Some(tail) = result.strip_prefix(&prefix) else {
        return false;
    };
    let Some((count, ended)) = tail.split_once(':') else {
        return false;
    };
    count.parse::<usize>().is_ok_and(|count| count > 0) && ended == "true"
}

fn observe_request(
    view: &ICoreWebView2,
    mode: &str,
    expected_url: &str,
    message_tx: mpsc::Sender<Result<String, WvError>>,
) -> Result<(), WvError> {
    let mut control_token = 0;
    if mode != "guarded" {
        let registered_identity = super::canonical_webview_identity(view).map_err(failure)?;
        let control_state = match mode {
            "force-allow" => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
            "adapter-bypass" => super::webview2_permission_state(false),
            // Fixture-only completion after observing DEFAULT. The product
            // guard is absent; this callback prevents an unattended prompt
            // from becoming synchronization or acceptance evidence.
            _ => COREWEBVIEW2_PERMISSION_STATE_DENY,
        };
        // Negative controls use one fixture callback after the production
        // registration is removed. It records DEFAULT, applies the control
        // state, and reads it back before returning, so no event-handler order
        // assumption contributes to the oracle.
        // SAFETY: live view and event arguments on the UI STA.
        unsafe {
            view.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(move |sender, args| {
                    let args = args.ok_or_else(|| windows::core::Error::from(E_POINTER))?;
                    let Ok(Some(sender_identity)) = sender
                        .as_ref()
                        .map(super::canonical_webview_identity)
                        .transpose()
                    else {
                        return args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
                    };
                    if sender_identity != registered_identity {
                        return args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
                    }
                    let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                    let mut before = COREWEBVIEW2_PERMISSION_STATE_DEFAULT;
                    let mut after = COREWEBVIEW2_PERMISSION_STATE_DEFAULT;
                    args.PermissionKind(&raw mut kind)?;
                    args.State(&raw mut before)?;
                    args.SetState(control_state)?;
                    args.State(&raw mut after)?;
                    let uri = permission_uri(&args)?;
                    println!(
                        "KELD_MEDIA_CONTROL kind={} before={} requested={} after={} uri={uri}",
                        kind.0, before.0, control_state.0, after.0
                    );
                    // SAFETY: current-thread query has no preconditions.
                    let tid = GetCurrentThreadId();
                    EVIDENCE.with_borrow_mut(|e| {
                        e.effects.push((
                            kind.0,
                            before.0,
                            control_state.0,
                            after.0,
                            uri,
                            sender_identity,
                            tid,
                        ));
                    });
                    Ok(())
                })),
                &raw mut control_token,
            )
        }
        .map_err(failure)?;
    }
    let expected_url = expected_url.to_owned();
    // SAFETY: unconditional query on the registering UI thread.
    let thread_id = unsafe { GetCurrentThreadId() };
    let mut message_token = 0;
    // SAFETY: view remains live until message completion and controller shutdown.
    unsafe {
        view.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                println!("KELD_MEDIA_MESSAGE_RECEIVED");
                let args = args.ok_or_else(|| windows::core::Error::from(E_POINTER))?;
                let mut source = PWSTR::null();
                args.Source(&raw mut source)?;
                let source = owned_string(source);
                let mut value = PWSTR::null();
                args.TryGetWebMessageAsString(&raw mut value)?;
                let result = source.and_then(|source| {
                    if source == expected_url {
                        owned_string(value)
                    } else {
                        // The string still belongs to this callback on mismatch.
                        let _ = owned_string(value);
                        Err(failure("message came from the wrong source"))
                    }
                });
                send_and_wake(&message_tx, result, thread_id)?;
                Ok(())
            })),
            &raw mut message_token,
        )
    }
    .map_err(failure)?;
    Ok(())
}

fn fixture_environment(directory: &Path) -> Result<super::ICoreWebView2Environment, WvError> {
    let options = fixture_environment_options();
    let environment = create_environment_with_options(directory, options)?;
    let actual = super::environment_user_data_folder(&environment)?;
    let actual = actual
        .to_str()
        .ok_or_else(|| failure("actual user-data folder is not Unicode"))?;
    same_directory(actual, directory)?;
    Ok(environment)
}

fn fixture_environment_options() -> CoreWebView2EnvironmentOptions {
    let options = CoreWebView2EnvironmentOptions::default();
    // SAFETY: options is not shared or published yet. This documented development
    // switch supplies devices without changing the permission-request decision.
    // https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/webview-features-flags
    unsafe {
        options.set_additional_browser_arguments("--use-fake-device-for-media-stream".to_owned());
    };
    options
}

fn http_error_reporter(
    sender: mpsc::Sender<Result<String, WvError>>,
) -> impl FnOnce(&std::io::Error) + Send {
    // SAFETY: capture the owning thread, never query it from the worker.
    let thread_id = unsafe { GetCurrentThreadId() };
    move |error| {
        eprintln!("KELD_MEDIA_HTTP_ERROR {error}");
        if let Err(error) = send_and_wake(&sender, Err(failure(error)), thread_id) {
            eprintln!("KELD_MEDIA_HTTP_WAKE_ERROR {error}");
        }
    }
}

fn serve_page(
    listener: TcpListener,
    html: String,
    nonce: u128,
    release: mpsc::Receiver<()>,
    on_error: impl FnOnce(&std::io::Error) + Send + 'static,
) -> thread::JoinHandle<std::io::Result<()>> {
    thread::spawn(move || {
        let result = serve_page_requests(&listener, &html, nonce, &release);
        if let Err(error) = &result {
            on_error(error);
        }
        result
    })
}

fn serve_page_requests(
    listener: &TcpListener,
    html: &str,
    nonce: u128,
    release: &mpsc::Receiver<()>,
) -> std::io::Result<()> {
    listener.set_nonblocking(true)?;
    let deadline = Instant::now() + FIXTURE_DEADLINE;
    let page = format!("/{nonce}/");
    let gate = format!("/{nonce}/release");
    let mut served_page = false;
    let remaining = || {
        deadline
            .checked_duration_since(Instant::now())
            .filter(|remaining| !remaining.is_zero())
            .ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::TimedOut, "media HTTP deadline elapsed")
            })
    };
    let mut pending = Vec::<PendingRendererRequest>::new();
    loop {
        remaining()?;
        let mut index = 0;
        while index < pending.len() {
            let PendingRendererRequest { stream, request } = &mut pending[index];
            match read_renderer_request_line(request, |buffer| stream.read(buffer))
                .map_err(std::io::Error::other)?
            {
                RendererRequestRead::Pending => index += 1,
                RendererRequestRead::Empty => {
                    pending.swap_remove(index);
                }
                RendererRequestRead::Complete(request) => {
                    let mut stream = pending.swap_remove(index).stream;
                    stream.set_nonblocking(false)?;
                    stream.set_write_timeout(Some(remaining()?.min(Duration::from_secs(3))))?;
                    let path = std::str::from_utf8(&request)
                        .ok()
                        .and_then(|line| line.strip_prefix("GET "))
                        .and_then(|rest| rest.split_once(' '))
                        .map(|(path, _)| path)
                        .unwrap_or_default();
                    if path == page {
                        served_page = true;
                        write!(
                            stream,
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
                            html.len()
                        )?;
                        println!("KELD_MEDIA_HTTP page-sent nonce={nonce}");
                    } else if path == gate && served_page {
                        release
                            .recv_timeout(remaining()?.min(Duration::from_secs(10)))
                            .map_err(std::io::Error::other)?;
                        stream.set_write_timeout(Some(remaining()?.min(Duration::from_secs(3))))?;
                        write!(
                            stream,
                            "HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        )?;
                        println!("KELD_MEDIA_HTTP release-sent nonce={nonce}");
                        return Ok(());
                    } else {
                        write!(
                            stream,
                            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        )?;
                    }
                }
            }
        }
        if accept_renderer_connection(listener, &mut pending, "media HTTP server")
            .map_err(std::io::Error::other)?
        {
            continue;
        }
        // Kernel readiness, complete request headers and the release channel
        // decide progress. This is only a nonblocking-poll backoff.
        thread::park_timeout(remaining()?.min(Duration::from_millis(10)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::webview2::PROFILE_LAUNCH_DEADLINE;

    mod adopted_controller_close_native;
    mod build_identity;
    mod controller_custody_native;
    mod exit_wake_retirement;
    mod first_navigation;
    mod profile_release;
    mod release_receipts;
    mod saved_permission_deadline;
    mod startup_retirement;
    mod view_focus;
    mod view_host;
    mod view_position;
    mod view_retry;

    /// Same-thread activation and keyboard-focus imports for the focus fixtures.
    /// `windows` 0.61 puts them behind `Win32_UI_Input_KeyboardAndMouse`, which this
    /// crate does not enable; these are the same `user32.dll` exports and ABI.
    /// <https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setactivewindow>
    mod user32_focus {
        use windows::Win32::Foundation::HWND;

        #[link(name = "user32")]
        unsafe extern "system" {
            pub(super) fn GetActiveWindow() -> HWND;
            pub(super) fn GetFocus() -> HWND;
            pub(super) fn SetActiveWindow(hwnd: HWND) -> HWND;
            pub(super) fn SetFocus(hwnd: HWND) -> HWND;
        }
    }

    /// The renderer-boot loop of every fixture here: Ready is the navigation milestone,
    /// so loop entry arms no Init watch.
    fn run_renderer_until_quit(
        engine: WebView2Engine,
        commands: mpsc::Receiver<crate::AppWindowCommand>,
        events: mpsc::Sender<crate::AppWindowEvent>,
    ) -> Result<(), WvError> {
        engine.run_app_until_quit(
            commands,
            events,
            crate::webview2::AppReadyTrigger::NavigationReady,
            || {},
            |_| Ok::<(), std::convert::Infallible>(()),
        )
    }

    #[test]
    fn media_http_idle_preconnect_cannot_block_page_and_release() {
        use std::net::TcpStream;

        for idle_before_page in [true, false] {
            let listener = TcpListener::bind("127.0.0.1:0").expect("bind media HTTP regression");
            let address = listener.local_addr().expect("media HTTP address");
            // Connect before the server starts so this idle stream is accepted first.
            // It stays open until both real requests have completed.
            let mut idle = idle_before_page
                .then(|| TcpStream::connect(address).expect("queue idle preconnect"));
            let (release_tx, release_rx) = mpsc::channel();
            release_tx.send(()).expect("release regression page");
            let server = serve_page(listener, "media fixture".to_owned(), 73, release_rx, |_| {});
            let request = |path: &str| -> std::io::Result<String> {
                let mut client = TcpStream::connect(address)?;
                client.set_read_timeout(Some(Duration::from_secs(5)))?;
                write!(client, "GET {path} HTTP/1.1\r\nHost: {address}\r\n\r\n")?;
                let mut response = String::new();
                client.read_to_string(&mut response)?;
                Ok(response)
            };
            let page = request("/73/");
            if !idle_before_page {
                idle = Some(TcpStream::connect(address).expect("queue idle release preconnect"));
            }
            let release = page.as_ref().ok().map(|_| request("/73/release"));
            drop(idle);
            let http_result = server.join().expect("join media HTTP worker");
            assert!(
                http_result.is_ok(),
                "media HTTP server failed: {http_result:?}"
            );
            let page = page.expect("idle preconnect must not block the page");
            assert!(page.starts_with("HTTP/1.1 200 OK\r\n"), "{page}");
            assert!(page.ends_with("media fixture"), "{page}");
            let release = release
                .expect("page was received")
                .expect("release response");
            assert!(
                release.starts_with("HTTP/1.1 204 No Content\r\n"),
                "{release}"
            );
        }
    }

    #[test]
    fn media_http_failure_publishes_result_and_wakes_ui_thread() {
        use std::net::{Shutdown, TcpStream};
        use windows::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW, WM_APP};

        let mut message = MSG::default();
        // SAFETY: initializes this test thread's queue and drains its stale
        // messages. A zero/zero filter means all messages, not only WM_NULL.
        unsafe { while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {} }
        // SAFETY: an unrelated pointer-free message to this test's own queue
        // must neither satisfy the wake oracle nor hide a following WM_NULL.
        unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_APP, WPARAM(0), LPARAM(0)) }
            .expect("queue unrelated message");
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind failed HTTP fixture");
        let address = listener.local_addr().expect("failed HTTP address");
        let (_release, release_rx) = mpsc::channel();
        let (result_tx, result_rx) = mpsc::channel();
        let server = serve_page(
            listener,
            "unused".to_owned(),
            91,
            release_rx,
            http_error_reporter(result_tx),
        );
        let mut client = TcpStream::connect(address).expect("connect truncated request");
        client
            .write_all(b"GET /91/")
            .expect("write partial request");
        client
            .shutdown(Shutdown::Write)
            .expect("end incomplete headers");
        let http_result = server.join().expect("join failed HTTP worker");
        assert!(http_result.is_err(), "truncated HTTP must remain a failure");
        let result = result_rx
            .try_recv()
            .expect("HTTP error must reach the UI receiver");
        assert!(
            result
                .expect_err("not a media result")
                .to_string()
                .contains("header terminator")
        );
        let mut observed_wake = false;
        // SAFETY: the worker has joined. Inspect only this test's own queued
        // messages and require the actual wake identity, not any queued item.
        unsafe {
            while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                observed_wake |= message.message == WM_NULL;
            }
        }
        assert!(
            observed_wake,
            "worker result did not wake the Windows message pump"
        );
    }

    fn profile_fixture_root(label: &str) -> std::path::PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("fixture clock")
            .as_nanos();
        super::super::known_local_app_data()
            .expect("resolve fixture LocalAppData")
            .join("Keld")
            .join("test-fixtures")
            .join(format!(
                "keld-profile-acceptance-{label}-{}-{nonce}",
                std::process::id()
            ))
    }

    fn profile_fixture_engine(
        root: &Path,
        selection: crate::profile::WebProfileSelection,
    ) -> Result<WebView2Engine, WvError> {
        let options = CoreWebView2EnvironmentOptions::default();
        if COM_LIFETIME_PHASES.with(Cell::get) {
            let plan = super::super::windows_profile_plan(root, selection)?;
            COM_BROWSER_LOG.with_borrow_mut(|path| {
                *path = Some(plan.user_data_dir.join("chrome_debug.log"));
            });
            // Preserve production-default browser options in the acceptance case.
            // A runtime may emit a diagnostic log on failure; reading it is optional
            // evidence and never a prerequisite for success or permission admission.
        }
        profile_fixture_engine_with_options(root, selection, options)
    }

    /// Only the native COM lifetime case needs to inspect the exact selected
    /// constructor preflight. Return the same captured value without asking
    /// Evergreen a second time outside the original launch lifetime.
    fn profile_fixture_engine_with_receipt(
        root: &Path,
        selection: crate::profile::WebProfileSelection,
    ) -> Result<(WebView2Engine, Option<String>), WvError> {
        profile_fixture_engine_with_options_receipt(
            root,
            selection,
            CoreWebView2EnvironmentOptions::default(),
        )
    }

    fn profile_fixture_engine_with_options(
        root: &Path,
        selection: crate::profile::WebProfileSelection,
        options: CoreWebView2EnvironmentOptions,
    ) -> Result<WebView2Engine, WvError> {
        profile_fixture_engine_with_options_receipt(root, selection, options)
            .map(|(engine, _receipt)| engine)
    }

    fn profile_fixture_engine_with_options_receipt(
        root: &Path,
        selection: crate::profile::WebProfileSelection,
        options: CoreWebView2EnvironmentOptions,
    ) -> Result<(WebView2Engine, Option<String>), WvError> {
        // This native fixture owns an engine just like production does.
        // Keep its actual preflight for both environment and controller
        // failure diagnostics; never re-query Evergreen after a deadline.
        let preflight_runtime_version = super::super::gh814_engine_preflight_version()?;
        if gh814_force_fixture_environment_timeout() {
            // The original selected native preflight, not a second loader
            // query: compare this to the real failure-side environment log.
            println!(
                "KELD_GH814_FIXTURE_SELECTED_PREFLIGHT loader_runtime_version={}",
                preflight_runtime_version
                    .as_deref()
                    .unwrap_or("unavailable")
            );
        }
        let (com, profile) = super::super::prepare_profile_before_event_loop(root, selection)?;
        let mut builder = EventLoopBuilder::<WindowsLoopEvent>::with_user_event();
        builder.with_any_thread(true).with_dpi_aware(false);
        let event_loop = super::super::activation_observer::EngineEventLoop::build(&mut builder);
        let environment = super::super::create_environment_for_profile_with_options(
            &profile,
            options,
            preflight_runtime_version.as_deref(),
        )?;
        let mut engine =
            WebView2Engine::from_selected_environment(com, event_loop, environment, profile)?;
        let selected_receipt = preflight_runtime_version.clone();
        engine.diagnostic_runtime_version = preflight_runtime_version;
        Ok((engine, selected_receipt))
    }

    fn run_profile_fixture(mut engine: WebView2Engine) -> Result<(), WvError> {
        let (events_tx, _events_rx) = mpsc::channel();
        engine.create_app(&blank_spec(), events_tx)?;
        let (commands_tx, commands_rx) = mpsc::channel();
        commands_tx
            .send(crate::AppWindowCommand::Quit)
            .map_err(|_| failure("queue fixture Quit"))?;
        run_renderer_until_quit(engine, commands_rx, mpsc::channel().0)
    }

    fn assert_saved_media_state(
        profile: &super::super::ICoreWebView2Profile4,
        origin: &str,
        expected: COREWEBVIEW2_PERMISSION_STATE,
    ) -> Result<(), WvError> {
        let settings = super::super::profile_permission_settings(
            profile,
            Instant::now() + PROFILE_LAUNCH_DEADLINE,
        )?;
        for kind in [
            COREWEBVIEW2_PERMISSION_KIND_CAMERA,
            COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
        ] {
            if !settings.iter().any(|setting| {
                setting.kind == kind && setting.origin == origin && setting.state == expected
            }) {
                return Err(failure(format!(
                    "saved media setting kind={} did not read back state={}",
                    kind.0, expected.0
                )));
            }
        }
        Ok(())
    }

    fn assert_no_saved_media_allow(
        profile: &super::super::ICoreWebView2Profile4,
        origin: &str,
    ) -> Result<(), WvError> {
        if super::super::profile_permission_settings(
            profile,
            Instant::now() + PROFILE_LAUNCH_DEADLINE,
        )?
        .iter()
        .any(|setting| {
            setting.origin == origin
                && matches!(
                    setting.kind,
                    COREWEBVIEW2_PERMISSION_KIND_CAMERA | COREWEBVIEW2_PERMISSION_KIND_MICROPHONE
                )
                && setting.state == COREWEBVIEW2_PERMISSION_STATE_ALLOW
        }) {
            Err(failure("saved media Allow survived profile restart"))
        } else {
            Ok(())
        }
    }

    fn assert_saved_permission_state(
        profile: &super::super::ICoreWebView2Profile4,
        origin: &str,
        kind: COREWEBVIEW2_PERMISSION_KIND,
        expected: COREWEBVIEW2_PERMISSION_STATE,
    ) -> Result<(), WvError> {
        let settings = super::super::profile_permission_settings(
            profile,
            Instant::now() + PROFILE_LAUNCH_DEADLINE,
        )?;
        if settings.iter().any(|setting| {
            setting.kind == kind && setting.origin == origin && setting.state == expected
        }) {
            Ok(())
        } else {
            Err(failure(format!(
                "saved media setting kind={} did not read back state={}",
                kind.0, expected.0
            )))
        }
    }

    fn assert_no_saved_permission(
        profile: &super::super::ICoreWebView2Profile4,
        origin: &str,
        kind: COREWEBVIEW2_PERMISSION_KIND,
    ) -> Result<(), WvError> {
        if super::super::profile_permission_settings(
            profile,
            Instant::now() + PROFILE_LAUNCH_DEADLINE,
        )?
        .iter()
        .any(|setting| setting.kind == kind && setting.origin == origin)
        {
            Err(failure("control unexpectedly inherited a saved permission"))
        } else {
            Ok(())
        }
    }

    fn saved_grant_root(
        run_id: &str,
        signed_identity: bool,
    ) -> Result<std::path::PathBuf, WvError> {
        if signed_identity {
            return super::super::known_local_app_data();
        }
        if run_id.len() != 32
            || !run_id
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(failure("saved-grant run id must be 32 lowercase hex bytes"));
        }
        Ok(super::super::known_local_app_data()?
            .join("Keld")
            .join("test-fixtures")
            .join(format!("saved-grant-{run_id}")))
    }

    fn saved_grant_result_matches(result: &str, nonce: u128, phase: &str, track: &str) -> bool {
        let prior = if matches!(phase, "deny" | "control") {
            "persisted"
        } else {
            "none"
        };
        if matches!(
            phase,
            "deny" | "replaced-profile" | "changed-origin" | "omitted-seed" | "dev-fresh"
        ) {
            result == format!("{nonce}:{phase}:{prior}:error:NotAllowedError")
        } else {
            result.starts_with(&format!("{nonce}:{phase}:{prior}:resolved:{track}:"))
                && result.ends_with(":true")
        }
    }

    struct SavedGrantCase {
        phase: String,
        kind_name: String,
        kind: COREWEBVIEW2_PERMISSION_KIND,
        constraints: &'static str,
        track: &'static str,
        root: std::path::PathBuf,
        nonce: u128,
        address: String,
    }

    fn load_saved_grant_case() -> Result<SavedGrantCase, WvError> {
        let phase = std::env::var("KELD_PROFILE_SAVED_PHASE")
            .map_err(|_| failure("KELD_PROFILE_SAVED_PHASE is required"))?;
        if !matches!(
            phase.as_str(),
            "seed"
                | "deny"
                | "control"
                | "replaced-profile"
                | "changed-origin"
                | "omitted-seed"
                | "dev-seed"
                | "dev-fresh"
        ) {
            return Err(failure("unknown saved-grant phase"));
        }
        let kind_name = std::env::var("KELD_PROFILE_SAVED_KIND")
            .map_err(|_| failure("KELD_PROFILE_SAVED_KIND is required"))?;
        let (kind, constraints, track) = match kind_name.as_str() {
            "camera" => (COREWEBVIEW2_PERMISSION_KIND_CAMERA, "{video:true}", "video"),
            "microphone" => (
                COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
                "{audio:true}",
                "audio",
            ),
            _ => return Err(failure("saved kind must be camera or microphone")),
        };
        let run_id = std::env::var("KELD_PROFILE_SAVED_RUN_ID")
            .map_err(|_| failure("KELD_PROFILE_SAVED_RUN_ID is required"))?;
        let signed_identity = std::env::var_os("KELD_PROFILE_SAVED_SIGNED_NAMESPACE").is_some();
        Ok(SavedGrantCase {
            root: saved_grant_root(&run_id, signed_identity)?,
            nonce: u128::from_str_radix(&run_id, 16).map_err(failure)?,
            address: std::env::var("KELD_PROFILE_SAVED_ADDRESS")
                .map_err(|_| failure("KELD_PROFILE_SAVED_ADDRESS is required"))?,
            phase,
            kind_name,
            kind,
            constraints,
            track,
        })
    }

    struct SavedGrantPage {
        url: String,
        origin: String,
        release: mpsc::Sender<()>,
        server: thread::JoinHandle<std::io::Result<()>>,
        message_tx: mpsc::Sender<Result<String, WvError>>,
        message_rx: mpsc::Receiver<Result<String, WvError>>,
    }

    fn start_saved_grant_page(case: &SavedGrantCase) -> Result<SavedGrantPage, WvError> {
        let listener = TcpListener::bind(&case.address).map_err(failure)?;
        let address = listener.local_addr().map_err(failure)?;
        let url = format!("http://{address}/{}/", case.nonce);
        let html = format!(
            r"<!doctype html><script>
(async()=>{{await fetch('/{nonce}/release',{{cache:'no-store'}});
const prior=localStorage.getItem('keld-profile-nonce')||'none';
if('{phase}'==='seed'||'{phase}'==='dev-seed')localStorage.setItem('keld-profile-nonce','persisted');
try{{const stream=await navigator.mediaDevices.getUserMedia({constraints});
const matching=stream.getTracks().filter(track=>track.kind==='{track}'&&track.readyState==='live');
for(const item of stream.getTracks())item.stop();
chrome.webview.postMessage('{nonce}:{phase}:'+prior+':resolved:{track}:'+matching.length+':'+matching.every(track=>track.readyState==='ended'));
}}catch(error){{chrome.webview.postMessage('{nonce}:{phase}:'+prior+':error:'+error.name);}}}})();
</script>",
            nonce = case.nonce,
            phase = case.phase,
            constraints = case.constraints,
            track = case.track,
        );
        let (release, release_rx) = mpsc::channel();
        let (message_tx, message_rx) = mpsc::channel();
        let server = serve_page(
            listener,
            html,
            case.nonce,
            release_rx,
            http_error_reporter(message_tx.clone()),
        );
        Ok(SavedGrantPage {
            url,
            origin: format!("http://{address}/"),
            release,
            server,
            message_tx,
            message_rx,
        })
    }

    struct PreparedSavedGrant {
        profile: super::super::ICoreWebView2Profile4,
        permission: super::super::SavedPermission,
    }

    impl PreparedSavedGrant {
        /// Restore and independently read back the native Allow used by the next
        /// cross-process saved-grant control; both operations keep their own budget.
        fn restore_allow(&self) -> Result<(), WvError> {
            super::super::set_profile_permission_state(
                &self.profile,
                &self.permission,
                COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                Instant::now() + PROFILE_LAUNCH_DEADLINE,
            )?;
            assert_saved_permission_state(
                &self.profile,
                &self.permission.origin,
                self.permission.kind,
                COREWEBVIEW2_PERMISSION_STATE_ALLOW,
            )
        }
    }

    fn prepare_saved_grant_permission(
        engine: &WebView2Engine,
        view_id: crate::WebviewId,
        case: &SavedGrantCase,
        origin: &str,
    ) -> Result<PreparedSavedGrant, WvError> {
        let view = engine.view(view_id)?;
        let profile = super::super::webview_profile(&view.webview)?;
        let permission = super::super::SavedPermission {
            kind: case.kind,
            state: COREWEBVIEW2_PERMISSION_STATE_ALLOW,
            origin: origin.to_owned(),
        };
        let registration = EVIDENCE
            .with_borrow(|evidence| evidence.registration)
            .ok_or_else(|| failure("saved-grant view has no production registration"))?;
        let expected = match case.phase.as_str() {
            "seed" | "control" | "dev-seed" => Some(COREWEBVIEW2_PERMISSION_STATE_ALLOW),
            "deny" => Some(COREWEBVIEW2_PERMISSION_STATE_DENY),
            "replaced-profile" | "changed-origin" | "omitted-seed" | "dev-fresh" => None,
            _ => return Err(failure("unreachable saved phase")),
        };
        if matches!(case.phase.as_str(), "seed" | "dev-seed") {
            super::super::set_profile_permission_state(
                &profile,
                &permission,
                COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                Instant::now() + PROFILE_LAUNCH_DEADLINE,
            )?;
        }
        if let Some(expected) = expected {
            assert_saved_permission_state(&profile, origin, case.kind, expected)?;
        } else {
            assert_no_saved_permission(&profile, origin, case.kind)?;
        }
        if matches!(case.phase.as_str(), "seed" | "dev-seed") {
            // SAFETY: this token came from the production registration on
            // this exact live view; the seed needs the stored Allow oracle.
            unsafe { view.webview.remove_PermissionRequested(registration.1) }.map_err(failure)?;
        }
        Ok(PreparedSavedGrant {
            profile,
            permission,
        })
    }

    fn run_saved_grant_phase() -> Result<(), WvError> {
        use crate::profile::{ProfileIdentity, WebProfileSelection};

        let case = load_saved_grant_case()?;
        if matches!(
            case.phase.as_str(),
            "seed" | "omitted-seed" | "dev-seed" | "dev-fresh"
        ) {
            std::fs::create_dir_all(&case.root).map_err(failure)?;
        } else if !case.root.is_dir() {
            return Err(failure("saved-grant persistent fixture is missing"));
        }
        let page = start_saved_grant_page(&case)?;
        let signed_identity = std::env::var("KELD_PROFILE_SAVED_SIGNED_NAMESPACE").ok();
        let selection = match (signed_identity, case.phase.as_str()) {
            (Some(_namespace), "dev-seed" | "dev-fresh") => {
                return Err(failure("signed saved-grant fixture cannot select dev mode"));
            }
            (Some(namespace), _) => WebProfileSelection::Persistent(
                ProfileIdentity::from_test_namespace_segment(&namespace).map_err(failure)?,
            ),
            (None, "dev-seed") => WebProfileSelection::ephemeral_dev(
                crate::profile::EphemeralProfile::from_host_random([24; 32])?,
            ),
            (None, "dev-fresh") => WebProfileSelection::ephemeral_dev(
                crate::profile::EphemeralProfile::from_host_random([25; 32])?,
            ),
            (None, _) => {
                let publisher = if case.phase == "replaced-profile" {
                    [22; 32]
                } else {
                    [21; 32]
                };
                WebProfileSelection::Persistent(ProfileIdentity::from_host_verified_parts(
                    publisher,
                    &format!("dev.keld.synthetic-saved-{}", case.kind_name),
                )?)
            }
        };
        let mut engine = profile_fixture_engine_with_options(
            &case.root,
            selection,
            fixture_environment_options(),
        )?;
        EVIDENCE.with_borrow_mut(|evidence| {
            *evidence = Evidence {
                active: true,
                manifest: Some(PermissionsManifest::default()),
                ..Evidence::default()
            };
        });
        let view_id = engine.create(&blank_spec())?;
        let origin = page.origin.clone();
        let prepared = prepare_saved_grant_permission(&engine, view_id, &case, &origin)?;
        let view = engine.view(view_id)?;
        observe_request(&view.webview, "guarded", &page.url, page.message_tx)?;
        page.release
            .send(())
            .map_err(|_| failure("release saved-grant page"))?;
        engine.navigate(view_id, NavTarget::Url(page.url))?;
        let result = wait_with_pump(page.message_rx).map_err(failure)?;
        let server_result = page
            .server
            .join()
            .map_err(|_| failure("saved server panicked"))?;
        let result = result?;
        server_result.map_err(failure)?;
        if !saved_grant_result_matches(&result, case.nonce, &case.phase, case.track) {
            return Err(failure(format!(
                "saved-grant {} oracle rejected result {result}",
                case.phase
            )));
        }
        if case.phase == "deny" {
            prepared.restore_allow()?;
        }
        println!(
            "KELD_PROFILE_SAVED_RESULT kind={} phase={} origin={origin} result={result}",
            case.kind_name, case.phase
        );
        drop(prepared.profile);
        let (commands_tx, commands_rx) = mpsc::channel();
        commands_tx
            .send(crate::AppWindowCommand::Quit)
            .map_err(|_| failure("queue saved fixture Quit"))?;
        run_renderer_until_quit(engine, commands_rx, mpsc::channel().0)?;
        // Signed acceptance phases share the caller's run-owned profile root
        // across camera and microphone cases. Their owner purges the exact
        // authenticated identity after both cases complete.
        if std::env::var_os("KELD_PROFILE_SAVED_CLEANUP").is_some()
            && std::env::var_os("KELD_PROFILE_SAVED_SIGNED_NAMESPACE").is_none()
        {
            std::fs::remove_dir_all(case.root).map_err(failure)?;
        }
        Ok(())
    }

    /// Report only the current thread's COM apartment category. This reuses
    /// the fixture's existing non-mutating apartment query and discloses no
    /// thread ID, process ID, HRESULT, directory or profile identity.
    fn gh814_successor_apartment_phase(
        observation: &windows::core::Result<(
            windows::Win32::System::Com::APTTYPE,
            windows::Win32::System::Com::APTTYPEQUALIFIER,
        )>,
    ) -> &'static str {
        use windows::Win32::System::Com::{APTTYPE_MAINSTA, APTTYPE_STA, APTTYPEQUALIFIER_NONE};

        match observation {
            Ok((kind, qualifier))
                if matches!(*kind, APTTYPE_STA | APTTYPE_MAINSTA)
                    && *qualifier == APTTYPEQUALIFIER_NONE =>
            {
                "successor-apartment-sta-observed"
            }
            Ok(_) => "successor-apartment-other-observed",
            Err(_) => "successor-apartment-query-failed",
        }
    }

    fn gh814_assert_initial_engine_sta_apartment(
        observation: windows::core::Result<(
            windows::Win32::System::Com::APTTYPE,
            windows::Win32::System::Com::APTTYPEQUALIFIER,
        )>,
    ) -> Result<(), WvError> {
        use windows::Win32::System::Com::{APTTYPE_MAINSTA, APTTYPE_STA, APTTYPEQUALIFIER_NONE};

        let (kind, qualifier) = observation.map_err(failure)?;
        assert!(matches!(kind, APTTYPE_STA | APTTYPE_MAINSTA));
        assert_eq!(qualifier, APTTYPEQUALIFIER_NONE);
        Ok(())
    }

    /// Check the real native profile-fixture constructor, not a synthetic
    /// deadline child: it must retain the loader version it preflighted and
    /// make that same bounded value available to controller startup.
    fn gh814_assert_profile_fixture_preflight(
        engine: &WebView2Engine,
        observed_runtime: Option<&str>,
        generation: &str,
    ) -> Result<(), WvError> {
        let observed_runtime = observed_runtime
            .ok_or_else(|| failure("the native fixture selected no Evergreen preflight"))?;
        let expected = super::super::gh814_validated_preflight_version(observed_runtime)
            .ok_or_else(|| failure("native Evergreen version failed diagnostic validation"))?;
        let actual = engine
            .diagnostic_runtime_version
            .as_deref()
            .ok_or_else(|| failure("GH814: fixture discarded the successful native preflight"))?;
        if actual != expected {
            return Err(failure(
                "GH814: fixture did not retain this generation's actual Evergreen preflight",
            ));
        }
        println!(
            "KELD_GH814_FIXTURE_PREFLIGHT generation={generation} loader_runtime_version={actual}"
        );
        Ok(())
    }

    fn gh814_begin_fixture_query_census() {
        GH814_FIXTURE_RUNTIME_PROBES.with(|probes| probes.set(0));
    }

    fn gh814_assert_one_native_loader_query(generation: &str) -> Result<(), WvError> {
        GH814_FIXTURE_RUNTIME_PROBES.with(|probes| {
            if probes.get() == 1 {
                Ok(())
            } else {
                Err(failure(format!(
                    "GH814: {generation} fixture queried Evergreen {} times; expected one exact selected preflight",
                    probes.get()
                )))
            }
        })
    }

    /// The real fixture constructor enters the original environment timeout
    /// with exactly the native preflight it selected, never a late loader
    /// query or a version recovered from another engine.
    #[test]
    fn gh814_fixture_environment_timeout_keeps_selected_preflight() {
        let output = std::process::Command::new(
            std::env::current_exe().expect("current keld-wv native test executable"),
        )
        .args([
            "--exact",
            "webview2::media_acceptance::tests::gh814_fixture_environment_timeout_child",
            "--nocapture",
        ])
        .env("KELD_GH814_FIXTURE_FORCE_ENV_TIMEOUT", "1")
        .output()
        .expect("native fixture environment-timeout oracle child");
        assert!(
            output.status.success(),
            "original typed environment refusal must be retained: {output:?}"
        );
        let stdout = String::from_utf8(output.stdout).expect("bounded fixture preflight receipt");
        let expected = stdout
            .lines()
            .find(|line| line.contains("KELD_GH814_FIXTURE_SELECTED_PREFLIGHT"))
            .and_then(|line| line.split_once("loader_runtime_version="))
            .map(|(_, version)| version.trim())
            .expect("exact originally selected native preflight receipt");
        assert!(
            super::super::gh814_validated_preflight_version(expected).as_deref() == Some(expected),
            "the selected native preflight must be bounded dotted digits: {expected}"
        );
        let stderr = String::from_utf8(output.stderr).expect("bounded environment timeout log");
        let emitted = stderr
            .lines()
            .find(|line| line.contains("KELD_GH814_WEBVIEW2_LAUNCH_TIMEOUT"))
            .expect("real native environment-timeout evidence");
        assert!(
            emitted.contains("phase=environment")
                && emitted.contains(&format!("loader_runtime_version={expected}"))
                && emitted.contains("callback_channel_state=not_observed")
                && !emitted.contains("ThreadId("),
            "environment did not receive this fixture's exact selected preflight: {emitted}"
        );
    }

    /// Test-only real profile fixture, with the unchanged environment WV-009
    /// waiter forced expired before any COM browser startup. Uses the existing
    /// fixture watchdog and removes only its own unique test directory.
    #[test]
    fn gh814_fixture_environment_timeout_child() -> Result<(), WvError> {
        if !gh814_force_fixture_environment_timeout() {
            return Ok(());
        }
        run_with_watchdog(FIXTURE_DEADLINE, || {
            let root = profile_fixture_root("gh814-environment-timeout");
            std::fs::create_dir_all(&root).map_err(failure)?;
            let ephemeral = crate::profile::EphemeralProfile::from_host_random([27; 32])?;
            let selection = crate::profile::WebProfileSelection::ephemeral_dev(ephemeral);
            let outcome = match profile_fixture_engine(&root, selection) {
                Ok(engine) => {
                    drop(engine);
                    Err(failure(
                        "expired environment launch incorrectly reached READY",
                    ))
                }
                Err(error)
                    if error.to_string().contains("KELD-WV-009")
                        && error.to_string().contains("phase=environment") =>
                {
                    Ok(())
                }
                Err(error) => Err(failure(format!(
                    "environment launch returned unrelated error: {error}"
                ))),
            };
            std::fs::remove_dir_all(root).map_err(failure)?;
            outcome
        })
    }

    #[test]
    fn gh814_successor_apartment_phase_distinguishes_sta_mta_and_failed_query() {
        use windows::Win32::System::Com::{
            APTTYPE_MAINSTA, APTTYPE_MTA, APTTYPE_STA, APTTYPEQUALIFIER_NONE,
        };

        for kind in [APTTYPE_STA, APTTYPE_MAINSTA] {
            assert_eq!(
                gh814_successor_apartment_phase(&Ok((kind, APTTYPEQUALIFIER_NONE))),
                "successor-apartment-sta-observed"
            );
        }
        assert_eq!(
            gh814_successor_apartment_phase(&Ok((APTTYPE_MTA, APTTYPEQUALIFIER_NONE))),
            "successor-apartment-other-observed"
        );
        assert_eq!(
            gh814_successor_apartment_phase(&Err(windows::core::Error::from(
                windows::Win32::Foundation::E_POINTER,
            ))),
            "successor-apartment-query-failed"
        );
    }

    /// Native failure-first control for the same-process DLL observer. Both a
    /// loaded system DLL and a non-existent module name must yield different
    /// results. A fixed `loaded` or `not_loaded` answer fails this test.
    #[test]
    fn gh814_current_process_module_probe_distinguishes_loaded_and_missing() -> Result<(), WvError>
    {
        let loaded = gh814_loaded_module_path("kernel32.dll")?
            .ok_or_else(|| failure("kernel32.dll must be loaded in this Windows test process"))?;
        assert!(loaded.is_absolute(), "native module path must be absolute");
        assert!(
            loaded
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case("kernel32.dll")),
            "returned native module must match the exact requested DLL"
        );
        assert!(
            gh814_loaded_module_path("gh814-not-loaded-control-20261122.dll")?.is_none(),
            "an uninstalled module must not be inferred from an Evergreen version or disk file"
        );
        Ok(())
    }

    /// Keep the real first-controller result and its original refusal intact
    /// while emitting the same-process module and apartment observations.
    fn gh814_fixture_first_controller(
        engine: &mut WebView2Engine,
        apartment_state: impl Fn() -> &'static str,
    ) -> Result<crate::WebviewId, WvError> {
        gh814_observe_first_controller("pending", apartment_state(), false);
        match engine.create(&blank_spec()) {
            Ok(id) => {
                gh814_observe_first_controller("ready", apartment_state(), true);
                Ok(id)
            }
            Err(error) => {
                // Observe after refusal, without delaying or replacing WV-009.
                gh814_observe_first_controller("failed", apartment_state(), true);
                Err(error)
            }
        }
    }

    #[test]
    #[ignore = "real Windows COM environment ownership and native HWND Close"]
    fn windows_com_engine_lifetime_subprocess() -> Result<(), WvError> {
        run_with_watchdog(FIXTURE_DEADLINE, || {
            use tao::platform::windows::WindowExtWindows as _;
            use windows::Win32::System::Com::{APTTYPE, APTTYPEQUALIFIER, CoGetApartmentType};
            use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

            COM_LIFETIME_PHASES.with(|enabled| enabled.set(true));
            observe_com_phase("initial-engine-start");
            println!("KELD_COM_RUNTIME version={}", runtime_version()?);
            let apartment = || {
                let mut kind = APTTYPE::default();
                let mut qualifier = APTTYPEQUALIFIER::default();
                // SAFETY: writable outputs; this query changes no COM ownership.
                // https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-cogetapartmenttype
                unsafe { CoGetApartmentType(&raw mut kind, &raw mut qualifier) }
                    .map(|()| (kind, qualifier))
            };
            assert_eq!(
                apartment().expect_err("fresh STA").code(),
                windows::Win32::Foundation::CO_E_NOTINITIALIZED
            );
            let root = profile_fixture_root("com-lifetime");
            std::fs::create_dir_all(&root).map_err(failure)?;
            println!("KELD_COM fixture-root={}", root.display());
            let ephemeral = crate::profile::EphemeralProfile::from_host_random([93; 32])?;
            let selection = crate::profile::WebProfileSelection::ephemeral_dev(ephemeral);
            let plan = super::super::windows_profile_plan(&root, selection)?;
            gh814_begin_fixture_query_census();
            let (engine, initial_runtime) = profile_fixture_engine_with_receipt(&root, selection)?;
            gh814_assert_one_native_loader_query("initial")?;
            gh814_assert_profile_fixture_preflight(&engine, initial_runtime.as_deref(), "initial")?;
            observe_com_phase("initial-engine-ready");
            gh814_assert_initial_engine_sta_apartment(apartment())?;
            assert_eq!(
                super::super::environment_user_data_folder(&engine.environment)?,
                plan.user_data_dir
            );
            drop(engine);
            observe_com_phase("initial-engine-dropped");
            // WebView2 can leave an implicit process MTA: CoGetApartmentType
            // can succeed even without a calling-thread reference. No Tao
            // Window exists yet. A new explicit STA must return S_OK rather
            // than S_FALSE, which would reveal the engine's leaked reference.
            // https://learn.microsoft.com/windows/win32/api/objidl/ne-objidl-apttypequalifier
            // SAFETY: this observer acquires and balances only its own count.
            // https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-coinitializeex
            let initialized = unsafe {
                super::super::CoInitializeEx(None, super::super::COINIT_APARTMENTTHREADED)
            };
            if initialized.is_ok() {
                // SAFETY: exactly balances the observer's successful S_OK/S_FALSE.
                // https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-couninitialize
                unsafe { super::super::CoUninitialize() };
            }
            assert_eq!(
                initialized,
                windows::Win32::Foundation::S_OK,
                "engine COM count released"
            );
            println!("KELD_COM engine-environment-dropped balanced");

            observe_com_phase("successor-engine-start");
            let successor = crate::profile::EphemeralProfile::from_host_random([94; 32])?;
            let successor = crate::profile::WebProfileSelection::ephemeral_dev(successor);
            let next_plan = super::super::windows_profile_plan(&root, successor)?;
            gh814_begin_fixture_query_census();
            let (mut engine, successor_runtime) =
                profile_fixture_engine_with_receipt(&root, successor)?;
            gh814_assert_one_native_loader_query("successor")?;
            gh814_assert_profile_fixture_preflight(
                &engine,
                successor_runtime.as_deref(),
                "successor",
            )?;
            observe_com_phase("successor-engine-ready");
            // The old hosted failure occurred after engine-ready and before
            // controller-ready. Sample the existing COM apartment observer
            // at that exact boundary, before the original launch deadline.
            // This is a point observation, not proof of later callback delivery.
            observe_com_phase(gh814_successor_apartment_phase(&apartment()));
            observe_com_phase("successor-create-start");
            let id = gh814_fixture_first_controller(&mut engine, || {
                gh814_successor_apartment_phase(&apartment())
            })?;
            observe_com_phase("successor-create-ready");
            let window = &engine.view(id)?.window;
            observe_com_phase("post-wm-close-start");
            // SAFETY: this fixture owns the live HWND. Posting the actual Close
            // message exercises Tao's normal close event and browser exit wait.
            // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-postmessagew
            unsafe {
                PostMessageW(
                    Some(windows::Win32::Foundation::HWND(window.hwnd() as _)),
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                )
            }
            .map_err(failure)?;
            observe_com_phase("post-wm-close-done");
            observe_com_phase("run-until-closed-start");
            engine.run_until_closed()?;
            observe_com_phase("run-until-closed-done");
            assert!(
                !next_plan.control_dir.exists(),
                "Close must finish profile release"
            );
            assert!(
                !plan.control_dir.exists(),
                "successor must scavenge the released predecessor"
            );
            println!("KELD_COM hwnd-close-release successor-cleanup-complete");
            observe_com_phase("fixture-root-cleanup-start");
            std::fs::remove_dir_all(root).map_err(failure)?;
            observe_com_phase("fixture-root-cleanup-done");
            Ok(())
        })
    }

    #[test]
    #[ignore = "real Windows WebView2 dev-profile cleanup"]
    fn windows_dev_profile_cleanup_subprocess() -> Result<(), WvError> {
        run_with_watchdog(FIXTURE_DEADLINE, || {
            let root = profile_fixture_root("dev");
            std::fs::create_dir_all(&root).map_err(failure)?;
            let old = crate::profile::EphemeralProfile::from_host_random([12; 32])?;
            let old_selection = crate::profile::WebProfileSelection::ephemeral_dev(old);
            let old_plan = super::super::windows_profile_plan(&root, old_selection)?;
            drop(super::super::prepare_windows_profile_at(
                &root,
                old_selection,
            )?);
            let ephemeral = crate::profile::EphemeralProfile::from_host_random([13; 32])?;
            let selection = crate::profile::WebProfileSelection::ephemeral_dev(ephemeral);
            let plan = super::super::windows_profile_plan(&root, selection)?;
            let result = profile_fixture_engine(&root, selection).and_then(run_profile_fixture);
            if result.is_ok() {
                if plan.control_dir.exists() || old_plan.control_dir.exists() {
                    return Err(failure(
                        "graceful cleanup or production stale-leaf scavenging was incomplete",
                    ));
                }
                std::fs::remove_dir_all(&root).map_err(failure)?;
            } else {
                eprintln!("KELD_PROFILE_RETAINED {}", root.display());
            }
            result
        })
    }

    #[test]
    #[ignore = "real production-path busy ephemeral retention"]
    fn windows_busy_ephemeral_scavenge_subprocess() -> Result<(), WvError> {
        run_with_watchdog(FIXTURE_DEADLINE, || {
            let root = profile_fixture_root("dev-busy");
            std::fs::create_dir_all(&root).map_err(failure)?;
            let old = crate::profile::EphemeralProfile::from_host_random([22; 32])?;
            let old_selection = crate::profile::WebProfileSelection::ephemeral_dev(old);
            let old_plan = super::super::windows_profile_plan(&root, old_selection)?;
            let old_owner = super::super::prepare_windows_profile_at(&root, old_selection)?;
            let current = crate::profile::EphemeralProfile::from_host_random([23; 32])?;
            let current = crate::profile::WebProfileSelection::ephemeral_dev(current);
            profile_fixture_engine(&root, current).and_then(run_profile_fixture)?;
            if !old_plan.control_dir.exists() {
                return Err(failure("busy old ephemeral leaf was deleted"));
            }
            drop(old_owner);
            std::fs::remove_dir_all(root).map_err(failure)
        })
    }

    #[test]
    #[ignore = "real Windows WebView2 exclusive-UDF recovery"]
    /// Seeds one synthetic dead `running` record, then proves the real hidden
    /// exclusive-UDF probe and clean `idle` transition. It is not an actual
    /// host-death cut across every durable phase.
    fn windows_persistent_recovery_subprocess() -> Result<(), WvError> {
        run_with_watchdog(FIXTURE_DEADLINE, || {
            use crate::profile::{
                ProfileIdentity, ProfileLifecyclePhase, ProfileLifecycleRecord,
                ProfileProcessIdentity, WebProfileSelection,
            };

            let root = profile_fixture_root("persistent-recovery");
            std::fs::create_dir_all(&root).map_err(failure)?;
            let identity =
                ProfileIdentity::from_host_verified_parts([14; 32], "dev.keld.synthetic-recovery")?;
            let selection = WebProfileSelection::Persistent(identity);
            let plan = super::super::windows_profile_plan(&root, selection)?;
            let (profile_handles, _) =
                super::super::retain_directory_chain(&root, &plan.user_data_dir, true, false)?;
            drop(profile_handles);
            std::fs::write(
                plan.control_dir.join(super::super::PROFILE_MARKER),
                &plan.marker,
            )
            .map_err(failure)?;
            std::fs::write(plan.control_dir.join(super::super::PROFILE_LEASE), [])
                .map_err(failure)?;
            let dead = ProfileLifecycleRecord::windows_idle()
                .begin_startup(ProfileProcessIdentity::from_host_observation(
                    u32::MAX,
                    u64::MAX,
                )?)?
                .advance(ProfileLifecyclePhase::Running)?;
            let lifecycle = plan.control_dir.join(super::super::PROFILE_LIFECYCLE);
            std::fs::write(&lifecycle, dead.to_record_bytes()?).map_err(failure)?;

            let result = profile_fixture_engine(&root, selection).and_then(run_profile_fixture);
            if result.is_ok() {
                let durable = ProfileLifecycleRecord::from_windows_record_bytes(
                    &std::fs::read(&lifecycle).map_err(failure)?,
                )?;
                if durable.phase() != ProfileLifecyclePhase::Idle {
                    return Err(failure("clean recovery did not commit durable idle"));
                }
                std::fs::remove_dir_all(&root).map_err(failure)?;
            } else {
                eprintln!("KELD_PROFILE_RETAINED {}", root.display());
            }
            result
        })
    }

    #[test]
    #[ignore = "real WebView2 Profile4 saved-media reconciliation with synthetic identity"]
    fn windows_saved_media_reconciliation_subprocess() -> Result<(), WvError> {
        run_with_watchdog(FIXTURE_DEADLINE, || {
            use crate::profile::{ProfileIdentity, WebProfileSelection};

            let root = profile_fixture_root("saved-media");
            std::fs::create_dir_all(&root).map_err(failure)?;
            let identity = ProfileIdentity::from_host_verified_parts(
                [15; 32],
                "dev.keld.synthetic-saved-media",
            )?;
            let mut engine =
                profile_fixture_engine(&root, WebProfileSelection::Persistent(identity))?;
            let first = engine.create(&blank_spec())?;
            let profile = super::super::webview_profile(&engine.view(first)?.webview)?;
            let origin = "http://127.0.0.1:41000/";
            for kind in [
                COREWEBVIEW2_PERMISSION_KIND_CAMERA,
                COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
            ] {
                super::super::set_profile_permission_state(
                    &profile,
                    &super::super::SavedPermission {
                        kind,
                        state: COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                        origin: origin.to_owned(),
                    },
                    COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                    Instant::now() + PROFILE_LAUNCH_DEADLINE,
                )?;
            }
            assert_saved_media_state(&profile, origin, COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
            println!("KELD_PROFILE_SAVED_MEDIA seeded=allow camera=true microphone=true");

            drop(profile);
            let (restart_tx, restart_rx) = mpsc::channel();
            restart_tx
                .send(crate::AppWindowCommand::Quit)
                .map_err(|_| failure("queue seeded-profile Quit"))?;
            run_renderer_until_quit(engine, restart_rx, mpsc::channel().0)?;

            let mut engine =
                profile_fixture_engine(&root, WebProfileSelection::Persistent(identity))?;
            let second = engine.create(&blank_spec())?;
            let reconciled = super::super::webview_profile(&engine.view(second)?.webview)?;
            for setting in super::super::profile_permission_settings(
                &reconciled,
                Instant::now() + PROFILE_LAUNCH_DEADLINE,
            )? {
                println!(
                    "KELD_PROFILE_SAVED_MEDIA observed kind={} state={} origin={}",
                    setting.kind.0, setting.state.0, setting.origin
                );
            }
            assert_no_saved_media_allow(&reconciled, origin)?;
            println!("KELD_PROFILE_SAVED_MEDIA reconciled=no-allow camera=true microphone=true");

            for kind in [
                COREWEBVIEW2_PERMISSION_KIND_CAMERA,
                COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
            ] {
                super::super::set_profile_permission_state(
                    &reconciled,
                    &super::super::SavedPermission {
                        kind,
                        state: COREWEBVIEW2_PERMISSION_STATE_DENY,
                        origin: origin.to_owned(),
                    },
                    COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                    Instant::now() + PROFILE_LAUNCH_DEADLINE,
                )?;
            }
            assert_saved_media_state(&reconciled, origin, COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
            println!(
                "KELD_PROFILE_SAVED_MEDIA mutation=restored-allow camera=true microphone=true"
            );

            let (commands_tx, commands_rx) = mpsc::channel();
            commands_tx
                .send(crate::AppWindowCommand::Quit)
                .map_err(|_| failure("queue fixture Quit"))?;
            let result = run_renderer_until_quit(engine, commands_rx, mpsc::channel().0);
            if result.is_ok() {
                std::fs::remove_dir_all(&root).map_err(failure)?;
            } else {
                eprintln!("KELD_PROFILE_RETAINED {}", root.display());
            }
            result
        })
    }

    #[test]
    #[ignore = "real same-profile media saved-grant phase subprocess"]
    fn windows_saved_grant_phase_subprocess() -> Result<(), WvError> {
        run_with_watchdog(FIXTURE_DEADLINE, run_saved_grant_phase)
    }

    #[test]
    #[ignore = "probes only the debug KEL-135 profile test-root feature"]
    #[cfg(feature = "profile-test-root")]
    fn windows_profile_test_root_probe_subprocess() -> Result<(), WvError> {
        let root = super::super::known_local_app_data()?;
        println!("KELD_PROFILE_TEST_ROOT_FEATURE {}", root.display());
        Ok(())
    }

    #[test]
    #[ignore = "real Windows WebView2 media acceptance subprocess"]
    fn windows_media_acceptance_subprocess() -> Result<(), WvError> {
        run_media_acceptance()
    }

    /// Re-runs one ignored fault case in a fresh process with the swallow
    /// selector set, so the fault is confined to that child's handler.
    fn spawn_browser_exit_fault_child(
        case: &str,
        site: &str,
    ) -> Result<std::process::Output, WvError> {
        std::process::Command::new(std::env::current_exe().map_err(failure)?)
            .args([
                &format!("webview2::media_acceptance::tests::{case}"),
                "--ignored",
                "--exact",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(SWALLOW_BROWSER_EXIT_ENV, site)
            .output()
            .map_err(failure)
    }

    fn require_child_markers(
        output: &std::process::Output,
        label: &str,
        markers: &[&str],
    ) -> Result<(), WvError> {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        println!(
            "KELD_PROFILE_FAULT_CHILD case={label} exit={}\n{stdout}\n{stderr}",
            output.status
        );
        if !output.status.success() {
            return Err(failure(format!("{label} child failed its own oracle")));
        }
        for marker in markers {
            if !stdout.contains(marker) {
                return Err(failure(format!("{label} child did not print {marker}")));
            }
        }
        Ok(())
    }

    /// Child role: the engine's own `BrowserProcessExited` is swallowed after
    /// the browser really exits. The release must fail `KELD-WV-009`, name the
    /// host post-exit grace, and do so at that grace measured from its own
    /// arming instant â€” never before it, never at an unrelated wall-clock
    /// bound, and never by hanging until the watchdog. The ceiling is twice
    /// the grace: a kill-switch-sized bound on the loop's wake and the
    /// engine's teardown after the fault, derived from the constant so a
    /// re-measured grace moves it. The swallow instant is printed as evidence
    /// only: the swallowed event and the arming poll are ordered by the OS,
    /// not by this test.
    fn swallowed_host_browser_exit_child() -> Result<(), WvError> {
        let grace = super::super::BROWSER_EXIT_GRACE;
        let root = profile_fixture_root("swallowed-host-exit");
        std::fs::create_dir_all(&root).map_err(failure)?;
        let ephemeral = crate::profile::EphemeralProfile::from_host_random([26; 32])?;
        let selection = crate::profile::WebProfileSelection::ephemeral_dev(ephemeral);
        let plan = super::super::windows_profile_plan(&root, selection)?;
        let result = profile_fixture_engine(&root, selection).and_then(run_profile_fixture);
        let swallowed_at = SWALLOWED_BROWSER_EXIT_AT.get().copied();
        let armed_at = GRACE_ARMED_AT.get().copied();
        let Err(error) = result else {
            return Err(failure(
                "a swallowed BrowserProcessExited must fail the host release",
            ));
        };
        let Some(swallowed_at) = swallowed_at else {
            return Err(failure("the fault was never injected"));
        };
        let Some(armed_at) = armed_at else {
            return Err(failure("the post-exit grace was never armed"));
        };
        let since_arming = armed_at.elapsed();
        println!(
            "KELD_PROFILE_RELEASE_FAULT since_arming_ms={} since_swallow_ms={} error={error}",
            since_arming.as_millis(),
            swallowed_at.elapsed().as_millis()
        );
        let message = error.to_string();
        if !message.contains("KELD-WV-009")
            || !message.contains("host browser process exited without raising")
        {
            return Err(failure(format!(
                "failure was not attributed to the host post-exit grace: {message}"
            )));
        }
        if since_arming < grace {
            return Err(failure(
                "the host release failed before the post-exit grace",
            ));
        }
        if since_arming > grace * 2 {
            return Err(failure(
                "the host release failure was not bounded by the post-exit grace",
            ));
        }
        if !plan.control_dir.exists() {
            return Err(failure("an unproven release must retain the leaf"));
        }
        std::fs::remove_dir_all(root).map_err(failure)
    }

    #[test]
    #[ignore = "real Windows WebView2 swallowed BrowserProcessExited fault injection"]
    fn windows_swallowed_browser_exit_fails_bounded_subprocess() -> Result<(), WvError> {
        if std::env::var_os(SWALLOW_BROWSER_EXIT_ENV).is_some() {
            return run_with_watchdog(
                SWALLOWED_EXIT_FIXTURE_DEADLINE,
                swallowed_host_browser_exit_child,
            );
        }
        let output = spawn_browser_exit_fault_child(
            "windows_swallowed_browser_exit_fails_bounded_subprocess",
            "host",
        )?;
        require_child_markers(
            &output,
            "swallowed-host-exit",
            &[
                "KELD_PROFILE_FAULT swallowed-browser-exit site=host",
                "KELD_PROFILE_GRACE armed=post-exit site=host shutdown_ms=",
                "KELD_PROFILE_RELEASE_FAULT since_arming_ms=",
            ],
        )
    }

    /// Child role: the predecessor leaf's exclusive-UDF probe launches, closes,
    /// and its `BrowserProcessExited` is swallowed, so the probe cannot prove
    /// release. The current host's own teardown must still return `Ok`, delete
    /// its own leaf, and retain the predecessor for a later pass.
    fn unproven_probe_retains_predecessor_child() -> Result<(), WvError> {
        let root = profile_fixture_root("unproven-probe");
        std::fs::create_dir_all(&root).map_err(failure)?;
        let old = crate::profile::EphemeralProfile::from_host_random([27; 32])?;
        let old_selection = crate::profile::WebProfileSelection::ephemeral_dev(old);
        let old_plan = super::super::windows_profile_plan(&root, old_selection)?;
        drop(super::super::prepare_windows_profile_at(
            &root,
            old_selection,
        )?);
        let current = crate::profile::EphemeralProfile::from_host_random([28; 32])?;
        let selection = crate::profile::WebProfileSelection::ephemeral_dev(current);
        let plan = super::super::windows_profile_plan(&root, selection)?;
        let result = profile_fixture_engine(&root, selection).and_then(run_profile_fixture);
        if let Err(error) = result {
            eprintln!("KELD_PROFILE_RETAINED {}", root.display());
            return Err(failure(format!(
                "an unproven predecessor probe failed the current host's own release: {error}"
            )));
        }
        if SWALLOWED_BROWSER_EXIT_AT.get().is_none()
            && !PROBE_WINDOW_CREATION_FAILED.load(std::sync::atomic::Ordering::Acquire)
        {
            return Err(failure("the probe fault was never injected"));
        }
        if plan.control_dir.exists() {
            return Err(failure("the current host did not release its own leaf"));
        }
        if !old_plan.control_dir.exists() || !old_plan.user_data_dir.exists() {
            return Err(failure("the unproven predecessor leaf was deleted"));
        }
        println!("KELD_PROFILE_UNPROVEN_PROBE retained=true");
        std::fs::remove_dir_all(root).map_err(failure)
    }

    #[test]
    #[ignore = "real Windows WebView2 unproven exclusive-UDF probe retains the predecessor"]
    fn windows_unproven_probe_retains_predecessor_subprocess() -> Result<(), WvError> {
        if std::env::var_os(SWALLOW_BROWSER_EXIT_ENV).is_some() {
            // The swallowed probe event makes this child wait out the full
            // post-exit grace before the host's own release proceeds.
            return run_with_watchdog(
                SWALLOWED_EXIT_FIXTURE_DEADLINE,
                unproven_probe_retains_predecessor_child,
            );
        }
        let output = spawn_browser_exit_fault_child(
            "windows_unproven_probe_retains_predecessor_subprocess",
            "probe",
        )?;
        require_child_markers(
            &output,
            "unproven-probe",
            &[
                "KELD_PROFILE_FAULT swallowed-browser-exit site=probe",
                "KELD_PROFILE_SCAVENGE retained=unproven",
                "KELD_PROFILE_UNPROVEN_PROBE retained=true",
            ],
        )
    }

    /// A failed hidden-window setup must retain the old leaf after actual own release.
    #[test]
    #[ignore = "real Windows predecessor probe-window setup fault"]
    fn windows_unproven_probe_window_retains_predecessor_subprocess() -> Result<(), WvError> {
        if std::env::var_os(SWALLOW_BROWSER_EXIT_ENV).is_some() {
            return run_with_watchdog(FIXTURE_DEADLINE, unproven_probe_retains_predecessor_child);
        }
        let output = spawn_browser_exit_fault_child(
            "windows_unproven_probe_window_retains_predecessor_subprocess",
            "probe-window",
        )?;
        require_child_markers(
            &output,
            "unproven-probe-window",
            &[
                "KELD_MEDIA_BROWSER_EXIT",
                "normal=true",
                "KELD_PROFILE_FAULT hidden-probe-window-creation",
                "KELD_PROFILE_SCAVENGE retained=unproven",
                "KELD_PROFILE_UNPROVEN_PROBE retained=true",
            ],
        )
    }

    #[test]
    fn stale_or_abnormal_browser_exit_cannot_release_profile() {
        assert!(!matching_browser_exit(20, 10, true));
        assert!(!matching_browser_exit(20, 20, false));
        assert!(!matching_browser_exit(0, 0, true));
        assert!(matching_browser_exit(20, 20, true));
    }
    #[test]
    fn controls_require_exact_platform_state_kind_and_thread() {
        let kind = COREWEBVIEW2_PERMISSION_KIND_CAMERA.0;
        let state = COREWEBVIEW2_PERMISSION_STATE_DEFAULT.0;
        let origin = "http://127.0.0.1:41000";
        assert!(control_matches(
            ControlExpectation {
                mode: "removed-guard",
                nonce: 7,
                result: "7:true:NotAllowedError",
                kind,
                origin,
                registration_identity: 11,
                tid: 3,
            },
            &[(
                kind,
                state,
                COREWEBVIEW2_PERMISSION_STATE_DENY.0,
                COREWEBVIEW2_PERMISSION_STATE_DENY.0,
                origin.to_owned(),
                11,
                3
            )]
        ));
        for tuple in [
            (
                kind,
                state,
                COREWEBVIEW2_PERMISSION_STATE_DEFAULT.0,
                COREWEBVIEW2_PERMISSION_STATE_DENY.0,
                origin.to_owned(),
                11,
                3,
            ),
            (
                COREWEBVIEW2_PERMISSION_KIND_MICROPHONE.0,
                state,
                COREWEBVIEW2_PERMISSION_STATE_DENY.0,
                COREWEBVIEW2_PERMISSION_STATE_DENY.0,
                origin.to_owned(),
                11,
                3,
            ),
            (
                kind,
                state,
                COREWEBVIEW2_PERMISSION_STATE_DENY.0,
                COREWEBVIEW2_PERMISSION_STATE_DENY.0,
                origin.to_owned(),
                11,
                9,
            ),
        ] {
            assert!(!control_matches(
                ControlExpectation {
                    mode: "removed-guard",
                    nonce: 7,
                    result: "7:true:NotAllowedError",
                    kind,
                    origin,
                    registration_identity: 11,
                    tid: 3,
                },
                &[tuple]
            ));
        }
    }

    #[test]
    fn allow_requires_a_requested_live_track_that_was_stopped() {
        let camera = COREWEBVIEW2_PERMISSION_KIND_CAMERA.0;
        assert!(allow_result_matches(camera, 7, "7:resolved:video:1:true"));
        for result in [
            "7:resolved:video:0:true",
            "7:resolved:video:1:false",
            "7:resolved:audio:1:true",
            "7:resolved",
        ] {
            assert!(!allow_result_matches(camera, 7, result), "{result}");
        }
    }

    #[test]
    fn parent_deadline_stays_above_the_complete_child_bound() {
        assert!(parent_deadline_is_valid("90000"));
        for value in ["89999", "60000", "invalid"] {
            assert!(!parent_deadline_is_valid(value), "{value}");
        }
    }
}
