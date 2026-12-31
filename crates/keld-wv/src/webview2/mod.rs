//! Windows backend: `WebView2` via direct windows-rs COM bindings (KEL-65).
//!
//! This is the `docs/architecture/05-webview-and-native.md` §1 destination for
//! the create path — environment, controller, permission handler, and
//! navigation are Keld-owned COM calls through `webview2-com` — with tao still
//! providing the window and event loop until keld-core owns the command queue.
//! wry remains the interim scaffolding on macOS only; Windows no longer links
//! it. Layout still mirrors wry's `competitors/wry/src/webview2/` per-platform
//! module pattern.
//!
//! Why direct COM instead of wry's `InnerWebView` (measured under KEL-65):
//! wry 0.56.1 unconditionally injects its `window.ipc` bridge script through
//! a **blocking** cross-process `AddScriptToExecuteOnDocumentCreated`
//! round-trip against a renderer that is still booting — 96–109 ms for a bridge
//! Keld never uses (kipc has its own transport design). Owning the environment
//! also drops wry's default `AdditionalBrowserArguments`, which disabled
//! `SmartScreen` (KEL-66), and makes the KEL-62 initial-bounds fix structural:
//! the controller gets its size before the first navigation, so Chromium never
//! composites a zero-sized surface.
//!
//! Ordering contract inside `create`: **guard permission handler → devtools
//! policy → bounds + visibility → navigate**. Content must never run before
//! the `keld-guard` handler is registered (crate `AGENTS.md`), which the
//! compiler enforces: `navigate_initial` demands the `GuardInstalled` proof
//! only `install_guarded_media_permissions` can mint.
//!
//! Unlike the macOS backend this module owns one extra Windows-only concern:
//! the Evergreen runtime is a separate redistributable that may be absent.
//! [`runtime_version`] probes for it up front so the failure is a typed
//! `KELD-WV-008` with install guidance, not an opaque COM `HRESULT`.
//!
// SAFETY: this module speaks to WebView2 over COM. The WebView2 threading
// contract is a single-threaded apartment: the environment, controller, and
// webview are created on the shipping process main thread (tao's event-loop thread);
// the ignored media-acceptance libtest uses one dedicated Windows UI thread,
// and every later use — resize, navigate, eval, devtools, drop — happens on
// that same thread inside engine methods or tao's event loop, satisfying both
// the COM contract and the crate `AGENTS.md` "UI-thread-only mutations"
// invariant. Async completions are delivered by `webview2_com::wait_with_pump`,
// which pumps this thread's message queue — the documented WebView2 callback
// mechanism (learn.microsoft.com, "Threading model for WebView2 apps").
// `GetAvailableCoreWebView2BrowserVersionString` is a pure query whose
// COM-allocated out-string is released exactly once with `CoTaskMemFree`.
#![allow(
    unsafe_code,
    reason = "reviewed WebView2 COM boundary described in the module proof above"
)]
#![deny(unsafe_op_in_unsafe_fn)]

mod abnormal_stop;
mod activation_observer;
mod app_wake_bridge;
mod browser_instance;
mod desktop_sample;
mod desktop_session;
mod dialog;
mod managed_owner;
pub use dialog::{WindowsDialogDriver, WindowsDialogParent, WindowsDialogParentResolver};
mod managed_app;
#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
mod managed_test_control;
mod managed_windows;
#[cfg(all(feature = "media-acceptance", test))]
pub(crate) mod media_acceptance;
mod native_text;
mod navigation_diagnostics;
mod original_bootstrap;
pub(crate) mod original_bridge;
mod original_callbacks;
mod original_load;
mod original_navigation;
mod original_resource;
mod original_view;
mod startup_retirement;
mod view_build;
mod view_host;
#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
pub use managed_test_control::{
    TEST_WINDOWS_FAIL_BUILD_ENV, TEST_WINDOWS_FRAME_INGRESS_ENV, TEST_WINDOWS_HANG_GUARD_SECS_ENV,
    TEST_WINDOWS_NATIVE_HOLD_ENV, TEST_WINDOWS_PAGE_READBACK_ENV,
    TEST_WINDOWS_WITHHOLD_LATER_GENERATION_RECEIPT_ENV,
};

use crate::renderer_bridge::{
    RendererBridgeEndpoint, RendererBridgeService, RendererBridgeServiceTurn,
};
use activation_observer::{ActivationObserver, EngineEventLoop};
use app_wake_bridge::{AppWakeBridge, AppWakeDelivery};
use browser_instance::{BrowserBinding, BrowserExitReceipt, browser_exit_receipt};
#[cfg(test)]
use browser_instance::{BrowserExitSource, BrowserInstance};
use navigation_diagnostics::{FirstNavigationDiagnostic, record_navigation_start_registration};

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read as _, Write as _};
use std::mem::ManuallyDrop;
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::EventLoopBuilderExtWindows;
use tao::window::Window;

#[cfg(all(feature = "media-acceptance", test))]
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Profile4;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_BROWSER_PROCESS_EXIT_KIND_NORMAL, COREWEBVIEW2_WEB_ERROR_STATUS,
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2, ICoreWebView2_2,
    ICoreWebView2Controller, ICoreWebView2Environment, ICoreWebView2Environment5,
    ICoreWebView2EnvironmentOptions,
};
#[cfg(test)]
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PERMISSION_KIND, COREWEBVIEW2_PERMISSION_KIND_CAMERA,
    COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, COREWEBVIEW2_PERMISSION_STATE_ALLOW,
    COREWEBVIEW2_PERMISSION_STATE_DENY,
};
use webview2_com::{
    BrowserProcessExitedEventHandler, CoreWebView2EnvironmentOptions,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DOMContentLoadedEventHandler, ExecuteScriptCompletedHandler, NavigationCompletedEventHandler,
    NavigationStartingEventHandler,
};
#[cfg(all(feature = "media-acceptance", test))]
use webview2_com::{PermissionRequestedEventHandler, wait_with_pump};
use windows::Win32::Foundation::{
    E_POINTER, E_UNEXPECTED, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_INVALID_STATE,
    FILETIME, HANDLE, HWND, INVALID_HANDLE_VALUE, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Security::SECURITY_ATTRIBUTES;
use windows::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CreateDirectoryW, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
    GetDriveTypeW, GetFileInformationByHandle, GetFinalPathNameByHandleW, GetVolumePathNameW,
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW, VOLUME_NAME_DOS,
};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessTimes, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE,
    RegisterWaitForSingleObject, UnregisterWaitEx, WT_EXECUTEONLYONCE, WaitForSingleObject,
};
use windows::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_RAMDISK, DRIVE_REMOVABLE};
use windows::Win32::UI::HiDpi::{
    AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    GetThreadDpiAwarenessContext, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, MSG, MWMO_INPUTAVAILABLE,
    MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_ALLINPUT, TranslateMessage,
    WINDOW_EX_STYLE, WM_QUIT, WS_OVERLAPPED,
};
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, w};
use windows_permissions::constants::{AccessRights, SeObjectType, SecurityInformation};
use windows_permissions::utilities::current_process_sid;
use windows_permissions::wrappers::{ConvertSidToStringSid, GetSecurityInfo};
use windows_permissions::{Acl, LocalBox, SecurityDescriptor};

use crate::WebviewId;
pub use crate::engine::AppReadyTrigger;
use crate::engine::first_host_init_turn;
use crate::engine::{
    AppWindowCommand, AppWindowEvent, DevtoolsAction, NavTarget, Rect, WebEngine,
    WebView2EngineExt, WebviewSpec,
};
use crate::error::WvError;
#[cfg(all(feature = "media-acceptance", test))]
use crate::media::webview_media_principal;
use crate::profile::{
    EphemeralProfile, ProfileError, ProfileErrorKind, ProfileIdentity, ProfileLifecycleAction,
    ProfileLifecyclePhase, ProfileLifecycleRecord, ProfileMarker, ProfilePlatform,
    ProfileProcessIdentity, ProfilePurgePhase, ProfilePurgeRecord, ProfileRootRole,
    RecordedProcessObservation, WebProfileSelection, next_windows_lifecycle_action,
};

/// Only numeric, bounded Evergreen versions can appear in startup diagnostics.
/// A preflight is owned by the engine that queried it, not by the process:
/// another engine may observe a newer installed Evergreen version.
fn gh814_validated_preflight_version(version: &str) -> Option<String> {
    if version.is_empty()
        || version.len() > 64
        || !version
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
    {
        None
    } else {
        Some(version.to_owned())
    }
}

/// Capture one engine's loader version before starting any `WebView2` launch.
fn gh814_engine_preflight_version() -> Result<Option<String>, WvError> {
    runtime_version().map(|version| gh814_validated_preflight_version(&version))
}

#[cfg(test)]
fn gh814_assert_runtime_probe_is_not_late() {
    assert!(
        std::env::var_os("KELD_GH814_FORBID_LATE_RUNTIME_PROBE").is_none(),
        "GH814: unbounded loader version probe reached after the launch deadline"
    );
}

/// Returns the installed `WebView2` Evergreen runtime version.
///
/// This is the detection path Microsoft documents. We deliberately do not read
/// the `EdgeUpdate` registry keys ourselves: which key is authoritative differs
/// between the Evergreen, fixed-version, and per-user channels, and the loader
/// already encodes those rules.
///
/// # Errors
///
/// Returns [`WvError::WebView2RuntimeMissing`] when the runtime is absent, too
/// old, or the loader reports any other failure.
pub fn runtime_version() -> Result<String, WvError> {
    use webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::core::{PCWSTR, PWSTR};

    #[cfg(all(feature = "media-acceptance", test))]
    media_acceptance::gh814_record_runtime_probe();

    #[cfg(test)]
    gh814_assert_runtime_probe_is_not_late();

    let mut version = PWSTR::null();
    // SAFETY: `PCWSTR::null()` selects the installed Evergreen runtime (the
    // documented "use the default install" argument). `&mut version` is a valid
    // out-pointer for the duration of the call. See the module SAFETY note.
    let probe =
        unsafe { GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &raw mut version) };

    if let Err(err) = probe {
        return Err(WvError::WebView2RuntimeMissing {
            detail: err.to_string(),
        });
    }
    if version.is_null() {
        return Err(WvError::WebView2RuntimeMissing {
            detail: String::from("loader reported success but returned no version"),
        });
    }

    // SAFETY: the loader returned success and a non-null pointer, so `version`
    // points at a NUL-terminated UTF-16 string it allocated with the COM task
    // allocator. We read it before freeing, and free exactly once.
    let text = unsafe { version.to_string() };
    // SAFETY: `version` came from the COM task allocator and has not been freed.
    unsafe { CoTaskMemFree(Some(version.as_ptr().cast())) };

    text.map_err(|err| WvError::WebView2RuntimeMissing {
        detail: format!("runtime version string was not valid UTF-16: {err}"),
    })
}

/// Kill-switch bound on launching `WebView2`: environment resolution plus the
/// browser-process launch inside controller creation.
///
/// The host's startup arms it twice, with a fresh deadline for environment
/// creation and another for controller creation; the exclusive-UDF probe arms
/// it once across both. [`WEBVIEW2_STARTUP_BOUND`] composes those arms.
///
/// Measured on Windows 11 10.0.26300 with runtime 154.x (KEL-132 diagnosis):
/// environment creation 2–10 ms, controller creation 260–506 ms; hosted CI
/// never failed this phase in 165 recorded runs (2026-10-03 to 2026-10-08).
/// It bounds a hung launch only. Browser shutdown is never charged to it.
const PROFILE_LAUNCH_DEADLINE: Duration = Duration::from_secs(15);

/// Grace for `BrowserProcessExited` after the expected browser process handle
/// is signaled.
///
/// `WebView2` raises the event only after the browser collection has released
/// its resources, including the user data folder
/// (`ICoreWebView2Environment5::add_BrowserProcessExited`), so this bounds
/// that documented contract, not shutdown itself. Shutdown is gated on
/// process liveness and bounded by [`BROWSER_SHUTDOWN_HANG_GUARD`] instead:
/// three hosted runs exceeded the former 15 s wall-clock bound while the
/// browser was still shutting down normally (KEL-132).
///
/// Value: 4x the largest observed healthy termination-to-event latency (the
/// poll that first sees the handle signaled to the poll that drains the
/// event), rounded up to a whole second, with a floor of the former 5 s: the
/// hang guard's rule on a 1 s grid. The former 5 s came from the KEL-132
/// diagnosis (about 8 ms over 60 idle runs); it expired in 7 of 70
/// full-core-load fixture runs in <https://github.com/gyldlab/keld/pull/658>
/// and censored that PR's own load sample at 5 s (KEL-270 finding F55).
/// Uncensored re-sample 2026-10-14, Windows 11 10.0.26300 (RAMANI, Ryzen 7
/// 5800H, 16 logical cores), `WebView2` runtime 155.0.4283.45, 84
/// media-acceptance fixture runs under a diagnostic 120 s grace and a 10 min
/// fixture watchdog, none cut (source: the measurement table in
/// <https://github.com/gyldlab/keld/pull/717>):
/// - idle: host-own 42 runs, 2 armed the grace (the other 40 drained the
///   event before the handle poll), armed max 0 ms; probe n=41 armed (1
///   drained before the poll) median 10 ms, p90 19 ms, max 239 ms;
/// - full-core load (16 busy-loop burners on 16 logical cores): host-own
///   n=38 armed (4 drained before the handle poll) median 196 ms, p90 5.3 s,
///   max 21.2 s; probe n=38 armed (4 drained before the poll) median 194 ms,
///   p90 517 ms, max 587 ms.
///
/// 4 x 21.218 s = 84.9 s -> 85 s. The host site rules; the hidden probe
/// stayed below 0.6 s under the same load (a roughly 36x asymmetry, cause not
/// established). As with the hang guard, a false expiry fails a healthy host
/// release typed and retains a healthy leaf as unproven, while a late
/// detection of a lost event only costs time in a session that is already
/// broken.
const BROWSER_EXIT_GRACE: Duration = Duration::from_secs(85);

/// Kill switch on a browser that never exits after `Close`: the shutdown hang
/// guard.
///
/// This is a hang guard, not a performance budget (the pattern of
/// [`crate::INITIAL_NAVIGATION_DEADLINE`]): a browser process that is still
/// alive this long after `Close` becomes a typed `KELD-WV-009` instead of a
/// host, recovery, purge or scavenge that waits forever. It runs from the
/// barrier's arming only while the expected browser process handle is
/// unsignaled; once the handle is signaled only [`BROWSER_EXIT_GRACE`]
/// applies. Expiry never passes the barrier: the probe reports
/// `Unproven` (the scavenger retains the leaf; recovery and purge fail typed,
/// as before KEL-132), and the host's own release fails typed, the host exits,
/// the host-death Job reaps the browser and the next launch recovers through
/// quarantine and the exclusive-UDF probe.
///
/// Value: 4x the largest observed healthy shutdown (`Close()` returning to the
/// handle signaled), rounded up to a multiple of 15 s. Observed:
/// - KEL-132 diagnosis, Windows 11 10.0.26300, `WebView2` runtime 154.x,
///   instrumented `origin/main`: modes 0.17 s / ~3.1 s / ~6.9 s (60 runs);
/// - hosted `windows-latest` (runtime 153.0.4234.48): occurrence #1 (run
///   36765077550) exceeded the former 15 s bound inside a 16.58 s test wall
///   and #3 (run 37746982794) took about 14.2 s; the hosted harness prints no
///   durations, so 16.58 s is the hosted upper-bound observation;
/// - fresh samples 2026-10-08, runtime 154.0.4258.62, 132 media-acceptance
///   fixture runs (source: the measurement table in
///   <https://github.com/gyldlab/keld/pull/658>): idle, host-own n=33 max 7.0 s
///   and probe n=67 max 7.0 s; under full-core load (16 busy-loop burners on
///   16 logical cores), host-own n=57 max 59.1 s and probe n=46 max 43.9 s,
///   every one healthy (its event came).
///
/// That first load sample was right-censored: 19 of 70 load runs were cut by
/// the fixture's own 60 s watchdog. The KEL-270 F55 re-sample (2026-10-14,
/// runtime 155.0.4283.45, diagnostic 10 min fixture watchdog, 84 runs, none
/// cut) observed the same load uncensored: host-own n=42 max 49.6 s and
/// probe n=42 max 57.8 s, both inside the 59.07 s basis, so the value
/// stands. 4 x 59.07 s = 236.3 s -> 240 s. The idle and hosted basis alone would give
/// 4 x 16.58 s = 66.3 s -> 75 s; the saturated-load basis rules, because a
/// false trip quarantines a healthy store while a late true-hang detection
/// only costs time in a session that is already broken.
///
/// Chromium's own shutdown watchdog is no substitute (chromium/src at commit
/// `4b621fc2a154f0869ad7b3b584bb4de05da38caf`, retrieved 2026-10-08):
/// `kShutdownHangDelay` is 300 s (`chrome/browser/chrome_browser_main.cc:2248`,
/// `ChromeBrowserMainParts::PostMainMessageLoopRun`), but
/// `ShutdownWatcherHelper::Arm` multiplies it by 20 on the stable channel, 10
/// on beta, 4 on dev and 2 otherwise
/// (`chrome/browser/metrics/shutdown_watcher_helper.cc:20-42`, with the
/// upstream comment that stable "effectively [is] not looking for shutdown
/// hangs"), and `Alarm` only reports (`metrics::ShutdownHang` ->
/// `base::debug::DumpWithoutCrashing`,
/// `chrome/browser/metrics/thread_watcher_report_hang.cc:19-38`); it never
/// terminates the browser. Whether the Edge `WebView2` runtime keeps any of
/// it is unverified. So this guard is the only kill switch, and its expiry
/// leaves the store exactly as a browser crash or kill would, which the
/// profile contract tolerates (quarantine plus exclusive-UDF probe).
const BROWSER_SHUTDOWN_HANG_GUARD: Duration = Duration::from_mins(4);

/// The longest a healthy UI end takes after a terminal command, such as the
/// session's `Quit` or a handover. The liveness-gated release barrier waits up
/// to the shutdown hang guard (240 s) while the browser lives, then up to the
/// post-exit grace (85 s) once the browser has exited. Its bound is therefore
/// their sum.
///
/// This constant is the one owner of that rule. A caller that must outlast a UI
/// end reads it rather than restating the barrier's parts. Examples are
/// [`WEBVIEW2_TEARDOWN_BOUND`] and the S6c coordinator before it launches a
/// candidate.
/// If the barrier ever gains another wait, this sum changes with it.
pub const WEBVIEW2_UI_END_BOUND: Duration =
    BROWSER_SHUTDOWN_HANG_GUARD.saturating_add(BROWSER_EXIT_GRACE);

/// The longest one healthy hidden exclusive-UDF probe takes: one profile launch
/// deadline shared by the probe's environment and controller, then the probe
/// browser's release barrier ([`WEBVIEW2_UI_END_BOUND`]). Startup recovery and
/// the post-release scavenge each run this probe, so both bounds read it.
const EXCLUSIVE_UDF_PROBE_BOUND: Duration =
    PROFILE_LAUNCH_DEADLINE.saturating_add(WEBVIEW2_UI_END_BOUND);

/// The longest a healthy `WebView2` teardown takes after a terminal command, from
/// the command to the run's return: the session's own UI end
/// ([`WEBVIEW2_UI_END_BOUND`]) and then, on a dev-ephemeral profile, the
/// post-release scavenge of at most `MAX_EPHEMERAL_SCAVENGE_PER_LAUNCH`
/// predecessor leaves, each one exclusive-UDF probe. A persistent profile runs
/// no scavenge and ends sooner, so the bound covers both.
///
/// This constant is the one owner of that rule. A caller that must outlast a
/// host's exit after `Quit` reads it rather than [`WEBVIEW2_UI_END_BOUND`]: a
/// stale leaf left by an earlier dev host (one that was killed, for example)
/// makes a healthy exit run a second probe after its own release. If teardown
/// ever gains another bounded phase, this sum changes with it.
pub const WEBVIEW2_TEARDOWN_BOUND: Duration = WEBVIEW2_UI_END_BOUND
    .saturating_add(EXCLUSIVE_UDF_PROBE_BOUND.saturating_mul(MAX_EPHEMERAL_SCAVENGE_PER_LAUNCH));

/// The longest a healthy `WebView2` startup takes, from the engine's
/// construction to the initial navigation that makes the session `Ready`.
/// Startup runs these bounded phases one after another, so its bound is their
/// sum:
/// - recovery of a profile quarantined by a crash: one exclusive-UDF probe
///   (`EXCLUSIVE_UDF_PROBE_BOUND`: its launch and then the probe browser's
///   release barrier, [`WEBVIEW2_UI_END_BOUND`]);
/// - environment creation (the profile launch deadline, armed afresh);
/// - controller creation, which launches the browser process (the profile launch
///   deadline, armed afresh);
/// - the initial navigation (the initial-navigation deadline, KELD-WV-005).
///
/// This constant is the one owner of that rule, the startup counterpart of
/// [`WEBVIEW2_UI_END_BOUND`]. A caller that must outlast a startup reads it
/// rather than restating the phases; an example is a test harness's kill
/// switch on `Ready`. If startup ever gains another bounded phase, this sum
/// changes with it. Work that carries no deadline of its own is outside it: the
/// runtime version query, profile selection, window creation, and on persistent
/// profiles the saved media-permission reconciliation during webview creation.
pub const WEBVIEW2_STARTUP_BOUND: Duration = EXCLUSIVE_UDF_PROBE_BOUND
    .saturating_add(PROFILE_LAUNCH_DEADLINE)
    .saturating_add(PROFILE_LAUNCH_DEADLINE)
    .saturating_add(crate::INITIAL_NAVIGATION_DEADLINE);

const LAUNCH_DEADLINE_EXPIRED: &str = "the WebView2 launch deadline expired before environment, controller, or saved-permission setup completed";
/// Preserve the public KELD-WV-009 category while identifying which COM
/// completion missed its own unchanged launch deadline.
#[derive(Clone, Copy)]
enum WebView2LaunchPhase {
    Environment,
    Controller,
}

impl WebView2LaunchPhase {
    const fn name(self) -> &'static str {
        match self {
            Self::Environment => "environment",
            Self::Controller => "controller",
        }
    }

    const fn timeout_context(self) -> &'static str {
        match self {
            Self::Environment => {
                "the WebView2 launch deadline expired before environment, controller, or saved-permission setup completed; phase=environment"
            }
            Self::Controller => {
                "the WebView2 launch deadline expired before environment, controller, or saved-permission setup completed; phase=controller"
            }
        }
    }
}

/// Cold COM completion-channel observation. The capture timestamp is taken
/// when the `WebView2` callback executes, immediately before its channel send.
/// It does not claim the earlier, unobservable OS/COM event-queue time.
struct LaunchCallback<T> {
    captured_at: Instant,
    captured_on_thread: std::thread::ThreadId,
    value: T,
}

impl<T> LaunchCallback<T> {
    fn captured(value: T) -> Self {
        Self {
            captured_at: Instant::now(),
            captured_on_thread: std::thread::current().id(),
            value,
        }
    }
}

const MESSAGE_WAIT_FAILED: &str = "the Win32 message wait failed while waiting for WebView2";
const MESSAGE_PUMP_QUIT: &str = "WM_QUIT reached the profile wait before WebView2 completed";
const BROWSER_EXIT_WAKE_UNREGISTERED: &str = "the browser-exit wake could not be registered, so the release barrier could not observe the browser's exit";
const PROBE_BROWSER_ID_MISSING: &str =
    "the exclusive-UDF probe controller reported no browser process id";
const PROBE_CLOSE_FAILED: &str = "the exclusive-UDF probe controller could not be closed";
const PROFILE_MARKER: &str = "profile.owner.v1";
const PROFILE_LEASE: &str = "profile.lock";
const PROFILE_LIFECYCLE: &str = "profile.lifecycle.v1";
const PROFILE_LIFECYCLE_PENDING: &str = "profile.lifecycle.pending";
const PROFILE_PURGE: &str = "profile.purge.v1";
const PROFILE_PURGE_PENDING: &str = "profile.purge.pending";
const MAX_PROFILE_CONTROL_RECORD_BYTES: u64 = 4 * 1024;
/// Predecessor dev-ephemeral leaves one teardown may probe; `u32` because
/// [`WEBVIEW2_TEARDOWN_BOUND`] multiplies a `Duration` by it.
const MAX_EPHEMERAL_SCAVENGE_PER_LAUNCH: u32 = 1;

/// Directory `WebView2` keeps its profile in.
///
/// Without an explicit user-data folder the loader defaults to
/// `<exe-name>.WebView2\` **beside the executable** (KEL-63). A shipped app
/// lives in `C:\Program Files\<App>\`, which a standard user cannot write, so
/// first launch would fail there while working fine from `target\release\`. It
/// is also per-install-path rather than per-user, so two OS users would share
/// one cookie/localStorage store.
///
#[derive(Debug, Clone, PartialEq, Eq)]
struct WindowsProfilePlan {
    local_app_data: PathBuf,
    control_dir: PathBuf,
    user_data_dir: PathBuf,
    marker: Vec<u8>,
    identity: Option<ProfileIdentity>,
    require_new_control: bool,
    cleanup_on_release: bool,
}

#[derive(Debug)]
struct SelectedWindowsProfile {
    plan: WindowsProfilePlan,
    ancestor_handles: Vec<File>,
    control_handle: File,
    user_data_handle: File,
    lease: File,
    lifecycle: Option<ProfileLifecycleRecord>,
    recovery_required: bool,
}

/// The command a wake turn has taken from the app bridge but not yet consumed.
fn retained_command(delivery: Option<&AppWakeDelivery>) -> Option<&AppWindowCommand> {
    match delivery {
        Some(AppWakeDelivery::Command(command)) => command.as_ref(),
        _ => None,
    }
}

#[derive(Clone)]
pub(crate) enum WindowsLoopEvent {
    BridgeWake,
    ProfileReleaseWake,
    DeferredBuildWake,
    ControllerFocus(WebviewId),
    // Notification only; retained records own every actual target and receipt.
    OriginalWake,
}

struct PersistentPurgeOwner {
    plan: WindowsProfilePlan,
    ancestor_handles: Vec<File>,
    control_handle: File,
    user_data_handle: Option<File>,
    lease: File,
    lifecycle: ProfileLifecycleRecord,
}

#[derive(Clone)]
struct PersistentStopTransition {
    plan: WindowsProfilePlan,
    record: Rc<Cell<ProfileLifecycleRecord>>,
    failed: Arc<AtomicBool>,
}

impl PersistentStopTransition {
    fn from_profile(profile: Option<&SelectedWindowsProfile>) -> Option<Self> {
        let profile = profile?;
        let record = profile.lifecycle?;
        Some(Self {
            plan: profile.plan.clone(),
            record: Rc::new(Cell::new(record)),
            failed: Arc::new(AtomicBool::new(false)),
        })
    }

    fn commit(&self) {
        let record = self.record.get();
        if record.phase() == ProfileLifecyclePhase::Stopping {
            return;
        }
        let Ok(stopping) = record.advance(ProfileLifecyclePhase::Stopping) else {
            self.failed.store(true, Ordering::Release);
            return;
        };
        if replace_lifecycle(&self.plan, stopping).is_err() {
            self.failed.store(true, Ordering::Release);
        } else {
            self.record.set(stopping);
        }
    }

    fn update_profile(&self, profile: Option<&mut SelectedWindowsProfile>) -> Result<(), WvError> {
        if self.failed.load(Ordering::Acquire) {
            return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
        }
        let profile =
            profile.ok_or_else(|| profile_failure(ProfileErrorKind::LifecycleUnproven))?;
        profile.lifecycle = Some(self.record.get());
        Ok(())
    }
}

fn profile_failure(kind: ProfileErrorKind) -> WvError {
    ProfileError::platform_failure(kind).into()
}

/// A `KELD-WV-009` that names the exact barrier or observable that failed.
fn profile_failure_with(kind: ProfileErrorKind, context: &'static str) -> WvError {
    ProfileError::platform_failure_with_context(kind, context).into()
}

/// One successful COM initialization, released on its initializing thread.
#[derive(Debug)]
#[must_use]
struct ComSta(std::marker::PhantomData<Rc<()>>);

impl Drop for ComSta {
    fn drop(&mut self) {
        // SAFETY: only successful initialization constructs this non-Clone,
        // !Send/!Sync owner. Callers retain it until all their COM objects have
        // dropped. S_FALSE owns a reference too; a failed call owns none.
        // https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-couninitialize
        unsafe { CoUninitialize() };
    }
}

fn initialize_com_sta() -> Result<ComSta, WvError> {
    // SAFETY: the caller invokes this before creating thread-affine WebView2
    // objects. S_OK/S_FALSE are success; RPC_E_CHANGED_MODE and other errors
    // fail before profile filesystem or engine work. Contract:
    // https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-coinitializeex
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .map(|()| ComSta(std::marker::PhantomData))
        .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))
}

fn initialize_process_dpi_awareness() -> Result<(), WvError> {
    // SAFETY: Keld calls this once before creating any HWND. The per-monitor-v2
    // context is the same preference tao otherwise applies while building its
    // event loop. Contract:
    // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setprocessdpiawarenesscontext
    match unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) } {
        Ok(()) => Ok(()),
        Err(error) if error.code() == windows::core::HRESULT::from_win32(ERROR_ACCESS_DENIED.0) => {
            // SAFETY: both DPI-context operations are process/thread queries.
            // A failed setter is accepted only when the effective context is
            // already the exact policy Keld requested. Contracts:
            // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-getthreaddpiawarenesscontext
            // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-aredpiawarenesscontextsequal
            let matches = unsafe {
                AreDpiAwarenessContextsEqual(
                    GetThreadDpiAwarenessContext(),
                    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
                )
            };
            if matches.as_bool() {
                Ok(())
            } else {
                Err(WvError::Window(error.to_string()))
            }
        }
        Err(error) => Err(WvError::Window(error.to_string())),
    }
}

fn milliseconds_until(deadline: Instant) -> Result<u32, WvError> {
    u32::try_from(
        deadline
            .saturating_duration_since(Instant::now())
            .as_millis()
            .saturating_add(1)
            .min(u128::from(u32::MAX)),
    )
    .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))
}

/// Waits once for this thread's queue, one of `handles`, or `milliseconds`,
/// then translates and dispatches at most one queued message.
fn pump_message_or_handle(handles: Option<&[HANDLE]>, milliseconds: u32) -> Result<(), WvError> {
    // SAFETY: `handles` are live kernel handles the caller owns for the whole
    // call, or absent; this thread then waits only for its Win32/COM queue,
    // one of those handles, or the timeout. Contract:
    // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-msgwaitformultipleobjectsex
    let wait = unsafe {
        MsgWaitForMultipleObjectsEx(handles, milliseconds, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
    };
    if wait == WAIT_FAILED {
        return Err(profile_failure_with(
            ProfileErrorKind::LifecycleUnproven,
            MESSAGE_WAIT_FAILED,
        ));
    }
    let mut message = MSG::default();
    // SAFETY: `message` is writable and each removed message is translated
    // and dispatched once on its owning thread. Contract:
    // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-peekmessagew
    let posted = unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool();
    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
    managed_test_control::observe_pump_message(posted, message.message, message.hwnd.0 as isize);
    #[cfg(all(feature = "media-acceptance", test))]
    media_acceptance::observe_com_pump(wait == WAIT_TIMEOUT, posted);
    if posted {
        if message.message == WM_QUIT {
            return Err(profile_failure_with(
                ProfileErrorKind::LifecycleUnproven,
                MESSAGE_PUMP_QUIT,
            ));
        }
        // SAFETY: `message` is the live record just removed from this
        // thread's queue. Contracts:
        // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-translatemessage
        // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-dispatchmessagew
        unsafe {
            let _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }
    Ok(())
}

/// Enforces the original launch budget without resetting it between native steps.
fn check_launch_deadline(deadline: Instant) -> Result<(), WvError> {
    if Instant::now() >= deadline {
        #[cfg(all(feature = "media-acceptance", test))]
        media_acceptance::observe_com_phase("launch-deadline-expired");
        return Err(profile_failure_with(
            ProfileErrorKind::LifecycleUnproven,
            LAUNCH_DEADLINE_EXPIRED,
        ));
    }
    Ok(())
}

/// Pumps this thread until `receiver` yields or the launch `deadline` expires.
///
/// This bounds `WebView2` startup and saved-permission reconciliation with one
/// absolute deadline ([`PROFILE_LAUNCH_DEADLINE`]). Browser
/// shutdown goes through [`wait_for_browser_exit`], which has no correctness
/// bound while the browser process is alive, only the
/// [`BROWSER_SHUTDOWN_HANG_GUARD`] kill switch.
fn wait_for_launch_with_message_pump_until<T>(
    receiver: &Receiver<T>,
    deadline: Instant,
) -> Result<T, WvError> {
    loop {
        check_launch_deadline(deadline)?;
        match receiver.try_recv() {
            Ok(value) => return Ok(value),
            Err(TryRecvError::Disconnected) => {
                return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
            }
            Err(TryRecvError::Empty) => {}
        }
        pump_message_or_handle(None, milliseconds_until(deadline)?)?;
    }
}

/// The environment/controller launch wait: the same absolute deadline as
/// [`wait_for_launch_with_message_pump_until`], plus GH-814 failure-only
/// telemetry naming the phase that missed it.
fn wait_for_launch_callback_until<T>(
    receiver: &Receiver<LaunchCallback<T>>,
    deadline: Instant,
    phase: WebView2LaunchPhase,
    phase_started: Instant,
    launch_call_returned_at: Instant,
    preflight_runtime_version: Option<&str>,
) -> Result<T, WvError> {
    // Only compare thread identity with the thread running the COM pump.
    // A match is not an independent proof of the OS apartment type.
    let pump_thread = std::thread::current().id();
    let mut last_pump_returned_at: Option<Instant> = None;
    loop {
        let observed_at = Instant::now();
        if observed_at >= deadline {
            // Bounded, non-sensitive failure-only telemetry. The stable typed
            // error remains KELD-WV-009; a queued completion is inspected
            // only for evidence and can NEVER rescue an expired launch.
            let (callback_channel_state, callback_captured_ms, callback_thread_relation) =
                match receiver.try_recv() {
                    Ok(callback) => (
                        if callback.captured_at < deadline {
                            "captured_before_deadline"
                        } else {
                            "captured_at_or_after_deadline"
                        },
                        Some(
                            callback
                                .captured_at
                                .saturating_duration_since(phase_started)
                                .as_millis(),
                        ),
                        if callback.captured_on_thread == pump_thread {
                            "matches_pump"
                        } else {
                            "different_thread"
                        },
                    ),
                    Err(TryRecvError::Empty) => ("not_observed", None, "not_observed"),
                    Err(TryRecvError::Disconnected) => {
                        ("sender_disconnected", None, "not_observed")
                    }
                };
            let callback_captured_ms = callback_captured_ms
                .map_or_else(|| String::from("none"), |elapsed| elapsed.to_string());
            let pump_returned_ms = last_pump_returned_at.map_or_else(
                || String::from("none"),
                |at| {
                    at.saturating_duration_since(phase_started)
                        .as_millis()
                        .to_string()
                },
            );
            let elapsed_ms = observed_at
                .saturating_duration_since(phase_started)
                .as_millis();
            // The synchronous COM launch may consume the deadline before
            // this thread can pump a single message. Distinguish that from
            // an asynchronous completion that did not arrive after a quick
            // launch return. Both still fail with the original WV-009.
            let launch_call_returned_ms = launch_call_returned_at
                .saturating_duration_since(phase_started)
                .as_millis()
                .min(u128::from(u16::MAX));
            let launch_call_deadline_state = if launch_call_returned_at < deadline {
                "returned_before_deadline"
            } else {
                "returned_at_or_after_deadline"
            };
            let remaining_ms = deadline
                .saturating_duration_since(phase_started)
                .as_millis();
            // The deadline already expired. This is a caller-owned preflight
            // value from this exact engine, not a first-ever process cache.
            // Never query the loader synchronously here: it could block the
            // typed WV-009 and prevent the Host's original failure cleanup.
            let runtime = preflight_runtime_version.unwrap_or("unavailable");
            // Best effort: `eprintln!` panics on a failed write, and a panic
            // aborts release builds before the typed WV-009 can return.
            let _ = writeln!(
                std::io::stderr(),
                "KELD_GH814_WEBVIEW2_LAUNCH_TIMEOUT phase={} elapsed_ms={elapsed_ms} remaining_ms_at_phase_start={remaining_ms} launch_call_returned_ms={launch_call_returned_ms} launch_call_deadline_state={launch_call_deadline_state} callback_channel_state={callback_channel_state} callback_captured_ms={callback_captured_ms} callback_thread_relation={callback_thread_relation} pump_returned_ms={pump_returned_ms} pump_observed_ms={elapsed_ms} loader_runtime_version={runtime}",
                phase.name(),
            );
            #[cfg(all(feature = "media-acceptance", test))]
            media_acceptance::observe_com_phase("launch-deadline-expired");
            return Err(profile_failure_with(
                ProfileErrorKind::LifecycleUnproven,
                phase.timeout_context(),
            ));
        }
        match receiver.try_recv() {
            Ok(callback) => return Ok(callback.value),
            Err(TryRecvError::Disconnected) => {
                return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
            }
            Err(TryRecvError::Empty) => {}
        }
        pump_message_or_handle(None, milliseconds_until(deadline)?)?;
        last_pump_returned_at = Some(Instant::now());
    }
}

fn windows_profile_plan(
    local_app_data: &Path,
    selection: WebProfileSelection,
) -> Result<WindowsProfilePlan, WvError> {
    let root = local_app_data.join("Keld");
    match selection {
        WebProfileSelection::Persistent(identity) => {
            let control_dir = root
                .join("profiles")
                .join("v1")
                .join(identity.namespace_segment());
            let marker =
                ProfileMarker::new(identity, ProfilePlatform::Windows, ProfileRootRole::Control)
                    .to_record_bytes()?;
            Ok(WindowsProfilePlan {
                local_app_data: local_app_data.to_path_buf(),
                user_data_dir: control_dir.join("webview2"),
                control_dir,
                marker,
                identity: Some(identity),
                require_new_control: false,
                cleanup_on_release: false,
            })
        }
        WebProfileSelection::EphemeralDev(profile) => {
            let namespace = profile.namespace_segment();
            let control_dir = root.join("ephemeral").join("v1").join(&namespace);
            Ok(WindowsProfilePlan {
                local_app_data: local_app_data.to_path_buf(),
                user_data_dir: control_dir.join("webview2"),
                control_dir,
                marker: format!("keld.webview2.ephemeral/v1\n{namespace}\n").into_bytes(),
                identity: None,
                require_new_control: true,
                cleanup_on_release: true,
            })
        }
    }
}

fn known_local_app_data() -> Result<PathBuf, WvError> {
    #[cfg(feature = "profile-test-root")]
    if let Some(root) = profile_test_root_override()? {
        println!("KELD_PROFILE_TEST_ROOT_SELECTED {}", root.display());
        return Ok(root);
    }

    // SAFETY: this noninteractive known-folder query writes one COM-allocated
    // NUL-terminated path for the current process token. The allocation is
    // copied and freed exactly once below.
    let raw = unsafe { SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DEFAULT, None) }
        .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    // SAFETY: a successful call returned a live NUL-terminated string.
    let text = unsafe { raw.to_string() };
    // SAFETY: `raw` is the one allocation returned above and is not reused.
    unsafe { CoTaskMemFree(Some(raw.as_ptr().cast())) };
    text.map(PathBuf::from)
        .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))
}

#[cfg(feature = "profile-test-root")]
fn profile_test_root_override() -> Result<Option<PathBuf>, WvError> {
    let Some(root) = std::env::var_os("KELD_PROFILE_TEST_ROOT") else {
        return Ok(None);
    };
    let root = PathBuf::from(root);
    let temp = std::env::temp_dir();
    validate_profile_test_root(&root, &temp).map(Some)
}

#[cfg(feature = "profile-test-root")]
fn validate_profile_test_root(root: &Path, temp: &Path) -> Result<PathBuf, WvError> {
    if !profile_test_root_is_descendant(root, temp) {
        return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
    }
    let canonical_root = root
        .canonicalize()
        .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    let canonical_temp = temp
        .canonicalize()
        .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    if canonical_root == canonical_temp || !canonical_root.starts_with(&canonical_temp) {
        return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
    }
    Ok(root.to_path_buf())
}

#[cfg(feature = "profile-test-root")]
fn profile_test_root_is_descendant(root: &Path, temp: &Path) -> bool {
    root.is_absolute() && temp.is_absolute() && root != temp && root.starts_with(temp)
}

fn open_directory_handle(path: &Path) -> Result<File, WvError> {
    open_directory_handle_with_access(path, AccessRights::ReadControl.bits())
}

fn open_directory_handle_with_access(path: &Path, access_mode: u32) -> Result<File, WvError> {
    let file = OpenOptions::new()
        .access_mode(access_mode)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
        .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
        .open(path)
        .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    let metadata = file
        .metadata()
        .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
    }
    Ok(file)
}

fn create_profile_directory(path: &Path) -> Result<bool, WvError> {
    let current =
        current_process_sid().map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    let sid = ConvertSidToStringSid(&current)
        .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    let sid = sid.to_string_lossy();
    let descriptor: LocalBox<SecurityDescriptor> =
        format!("O:{sid}D:P(A;OICI;FA;;;{sid})(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)")
            .parse()
            .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    let mut path_wide = path.as_os_str().encode_wide().collect::<Vec<_>>();
    if path_wide.contains(&0) {
        return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
    }
    path_wide.push(0);
    let attributes_size = u32::try_from(std::mem::size_of::<SECURITY_ATTRIBUTES>())
        .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: attributes_size,
        lpSecurityDescriptor: descriptor.as_ptr().cast(),
        bInheritHandle: BOOL(0),
    };
    // SAFETY: the path is a live NUL-terminated UTF-16 buffer and the
    // correctly sized attributes point to a live self-relative descriptor.
    // CreateDirectoryW consumes both synchronously and inherits no handle.
    match unsafe {
        CreateDirectoryW(
            PCWSTR(path_wide.as_ptr()),
            Some(std::ptr::from_ref(&attributes)),
        )
    } {
        Ok(()) => Ok(true),
        Err(error) if error.code() == ERROR_ALREADY_EXISTS.to_hresult() => Ok(false),
        Err(_) => Err(profile_failure(ProfileErrorKind::MarkerMismatch)),
    }
}

#[derive(Clone, Copy)]
enum ControlFileMode {
    Read,
    CreateNew,
    Lease,
}

fn open_control_file(path: &Path, mode: ControlFileMode) -> Result<File, WvError> {
    let mut options = OpenOptions::new();
    options
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .share_mode(match mode {
            ControlFileMode::Read => FILE_SHARE_READ.0,
            ControlFileMode::CreateNew | ControlFileMode::Lease => 0,
        });
    match mode {
        ControlFileMode::Read => {
            options.read(true);
        }
        ControlFileMode::CreateNew => {
            options.write(true).create_new(true);
        }
        ControlFileMode::Lease => {
            options.read(true).write(true).create(true).truncate(false);
        }
    }
    let file = options.open(path).map_err(|_| {
        profile_failure(match mode {
            ControlFileMode::Lease => ProfileErrorKind::ProfileInUse,
            ControlFileMode::Read | ControlFileMode::CreateNew => ProfileErrorKind::MarkerMismatch,
        })
    })?;
    let metadata = file
        .metadata()
        .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
    }
    if file_information(&file)?.nNumberOfLinks != 1 {
        return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
    }
    Ok(file)
}

fn control_file_present(path: &Path) -> Result<bool, WvError> {
    match fs::symlink_metadata(path) {
        Ok(metadata)
            if metadata.is_file()
                && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 =>
        {
            Ok(true)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Ok(_) | Err(_) => Err(profile_failure(ProfileErrorKind::MarkerMismatch)),
    }
}

fn read_control_record(path: &Path) -> Result<Vec<u8>, WvError> {
    let mut file = open_control_file(path, ControlFileMode::Read)?;
    if file
        .metadata()
        .map_err(|_| profile_failure(ProfileErrorKind::InvalidRecord))?
        .len()
        > MAX_PROFILE_CONTROL_RECORD_BYTES
    {
        return Err(profile_failure(ProfileErrorKind::InvalidRecord));
    }
    let mut bytes = Vec::new();
    std::io::Read::take(&mut file, MAX_PROFILE_CONTROL_RECORD_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| profile_failure(ProfileErrorKind::InvalidRecord))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_PROFILE_CONTROL_RECORD_BYTES {
        return Err(profile_failure(ProfileErrorKind::InvalidRecord));
    }
    Ok(bytes)
}

fn retain_directory_chain(
    trusted_root: &Path,
    target: &Path,
    create_missing: bool,
    require_new_target: bool,
) -> Result<(Vec<File>, bool), WvError> {
    let relative = target
        .strip_prefix(trusted_root)
        .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    let mut path = trusted_root.to_path_buf();
    let mut handles = vec![open_directory_handle(&path)?];
    let mut target_created = false;
    for component in relative.components() {
        let std::path::Component::Normal(component) = component else {
            return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
        };
        path.push(component);
        if create_missing {
            let created = create_profile_directory(&path)?;
            if path == target && !created && require_new_target {
                return Err(profile_failure(ProfileErrorKind::ProfileInUse));
            }
            if path == target {
                target_created = created;
            }
        }
        let handle = open_directory_handle(&path)?;
        handles.push(handle);
    }
    Ok((handles, target_created))
}

fn validate_or_write_marker(
    plan: &WindowsProfilePlan,
    control_created: bool,
) -> Result<(), WvError> {
    let marker_path = plan.control_dir.join(PROFILE_MARKER);
    if control_created {
        let mut marker = open_control_file(&marker_path, ControlFileMode::CreateNew)?;
        marker
            .write_all(&plan.marker)
            .and_then(|()| marker.sync_all())
            .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
        return Ok(());
    }
    let actual = read_control_record(&marker_path)?;
    if actual != plan.marker {
        return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
    }
    Ok(())
}

fn current_profile_process() -> Result<ProfileProcessIdentity, WvError> {
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: `GetCurrentProcess` returns the caller's non-owning pseudo
    // handle. All four FILETIME outputs live for the synchronous query.
    unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &raw mut creation,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
    }
    .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))?;
    let process_birth =
        (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime);
    ProfileProcessIdentity::from_host_observation(std::process::id(), process_birth)
        .map_err(Into::into)
}

fn write_new_control_record(path: &Path, bytes: &[u8]) -> Result<(), WvError> {
    let mut file = open_control_file(path, ControlFileMode::CreateNew)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))
}

fn replace_control_record(path: &Path, pending: &Path, bytes: &[u8]) -> Result<(), WvError> {
    if control_file_present(pending)? {
        let pending_file = open_control_file(pending, ControlFileMode::Read)?;
        drop(pending_file);
        fs::remove_file(pending)
            .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))?;
    }
    write_new_control_record(pending, bytes)?;
    let source = pending
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let destination = path
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    // SAFETY: both vectors are live NUL-terminated paths inside the retained
    // control directory. The profile lease is held; replace+write-through is
    // the one atomic durable transition writer for this record.
    unsafe {
        MoveFileExW(
            PCWSTR(source.as_ptr()),
            PCWSTR(destination.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    }
    .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))
}

fn write_new_lifecycle(path: &Path, record: ProfileLifecycleRecord) -> Result<(), WvError> {
    write_new_control_record(path, &record.to_record_bytes()?)
}

fn replace_lifecycle(
    plan: &WindowsProfilePlan,
    record: ProfileLifecycleRecord,
) -> Result<(), WvError> {
    replace_control_record(
        &plan.control_dir.join(PROFILE_LIFECYCLE),
        &plan.control_dir.join(PROFILE_LIFECYCLE_PENDING),
        &record.to_record_bytes()?,
    )
}

fn control_can_initialize_lifecycle(plan: &WindowsProfilePlan) -> Result<bool, WvError> {
    let mut expected_marker = false;
    let mut expected_lease = false;
    for entry in fs::read_dir(&plan.control_dir)
        .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))?
    {
        let name = entry
            .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))?
            .file_name();
        if name == PROFILE_MARKER {
            expected_marker = true;
        } else if name == PROFILE_LEASE {
            expected_lease = true;
        } else {
            return Ok(false);
        }
    }
    Ok(expected_marker && expected_lease)
}

fn prepare_persistent_lifecycle(
    plan: &WindowsProfilePlan,
    control_created: bool,
) -> Result<(ProfileLifecycleRecord, bool), WvError> {
    let lifecycle_path = plan.control_dir.join(PROFILE_LIFECYCLE);
    let record = if control_file_present(&lifecycle_path)? {
        let bytes = read_control_record(&lifecycle_path)?;
        ProfileLifecycleRecord::from_windows_record_bytes(&bytes)?
    } else if control_created || control_can_initialize_lifecycle(plan)? {
        let idle = ProfileLifecycleRecord::windows_idle();
        write_new_lifecycle(&lifecycle_path, idle)?;
        idle
    } else {
        return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
    };
    let current = current_profile_process()?;
    let observation = if record.owner() == Some(current) {
        RecordedProcessObservation::Live
    } else {
        // Acquiring the native share-denied lease proves that any different
        // process which owned the prior record released its host-side handle.
        // Windows still requires the independent exclusive-UDF recovery below.
        RecordedProcessObservation::Dead
    };
    match next_windows_lifecycle_action(record, observation)? {
        ProfileLifecycleAction::BeginStartup => {
            let starting = record.begin_startup(current)?;
            replace_lifecycle(plan, starting)?;
            Ok((starting, false))
        }
        ProfileLifecycleAction::WriteQuarantined => {
            let quarantined = record.quarantine()?;
            replace_lifecycle(plan, quarantined)?;
            Ok((quarantined, true))
        }
        ProfileLifecycleAction::RunWindowsExclusiveUdfRecovery => Ok((record, true)),
        ProfileLifecycleAction::RestoreIdleAfterBoot => {
            Err(profile_failure(ProfileErrorKind::LifecycleUnproven))
        }
    }
}

fn prepare_windows_profile_at(
    local_app_data: &Path,
    selection: WebProfileSelection,
) -> Result<SelectedWindowsProfile, WvError> {
    let plan = windows_profile_plan(local_app_data, selection)?;
    let (mut ancestor_handles, control_created) = retain_directory_chain(
        local_app_data,
        &plan.control_dir,
        true,
        plan.require_new_control,
    )?;
    let control_handle = ancestor_handles
        .pop()
        .ok_or_else(|| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    validate_or_write_marker(&plan, control_created)?;
    let lease = open_control_file(
        &plan.control_dir.join(PROFILE_LEASE),
        ControlFileMode::Lease,
    )?;
    let (lifecycle, recovery_required) = if plan.cleanup_on_release {
        (None, false)
    } else {
        if control_file_present(&plan.control_dir.join(PROFILE_PURGE))?
            || control_file_present(&plan.control_dir.join(PROFILE_PURGE_PENDING))?
        {
            return Err(profile_failure(ProfileErrorKind::ActiveIntent));
        }
        let (record, recovery_required) = prepare_persistent_lifecycle(&plan, control_created)?;
        (Some(record), recovery_required)
    };
    let (mut udf_handles, _) =
        retain_directory_chain(&plan.control_dir, &plan.user_data_dir, true, false)?;
    let user_data_handle = udf_handles
        .pop()
        .ok_or_else(|| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    let duplicate_control_handle = udf_handles
        .pop()
        .ok_or_else(|| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    if !udf_handles.is_empty()
        || directory_identity(&control_handle)? != directory_identity(&duplicate_control_handle)?
    {
        return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
    }
    validate_local_volume(&user_data_handle)?;
    validate_profile_acl(&control_handle)?;
    validate_profile_acl(&user_data_handle)?;
    Ok(SelectedWindowsProfile {
        plan,
        ancestor_handles,
        control_handle,
        user_data_handle,
        lease,
        lifecycle,
        recovery_required,
    })
}

fn prepare_profile_before_event_loop(
    local_app_data: &Path,
    selection: WebProfileSelection,
) -> Result<(ComSta, SelectedWindowsProfile), WvError> {
    initialize_process_dpi_awareness()?;
    let com = initialize_com_sta()?;
    let mut profile = prepare_windows_profile_at(local_app_data, selection)?;
    recover_windows_profile(&mut profile)?;
    Ok((com, profile))
}

fn open_persistent_purge_owner(
    local_app_data: &Path,
    identity: ProfileIdentity,
) -> Result<PersistentPurgeOwner, WvError> {
    let plan = windows_profile_plan(local_app_data, WebProfileSelection::Persistent(identity))?;
    let (mut ancestor_handles, _) =
        retain_directory_chain(local_app_data, &plan.control_dir, false, false)?;
    let control_handle = ancestor_handles
        .pop()
        .ok_or_else(|| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    validate_or_write_marker(&plan, false)?;
    let lease = open_control_file(
        &plan.control_dir.join(PROFILE_LEASE),
        ControlFileMode::Lease,
    )?;
    validate_local_volume(&control_handle)?;
    validate_profile_acl(&control_handle)?;
    let lifecycle = ProfileLifecycleRecord::from_windows_record_bytes(&read_control_record(
        &plan.control_dir.join(PROFILE_LIFECYCLE),
    )?)?;

    let user_data_handle = match fs::symlink_metadata(&plan.user_data_dir) {
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Ok(metadata)
            if metadata.is_dir()
                && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 =>
        {
            let (mut handles, _) =
                retain_directory_chain(&plan.control_dir, &plan.user_data_dir, false, false)?;
            let user_data = handles
                .pop()
                .ok_or_else(|| profile_failure(ProfileErrorKind::MarkerMismatch))?;
            let duplicate_control = handles
                .pop()
                .ok_or_else(|| profile_failure(ProfileErrorKind::MarkerMismatch))?;
            if !handles.is_empty()
                || directory_identity(&duplicate_control)? != directory_identity(&control_handle)?
            {
                return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
            }
            validate_local_volume(&user_data)?;
            validate_profile_acl(&user_data)?;
            Some(user_data)
        }
        Ok(_) | Err(_) => return Err(profile_failure(ProfileErrorKind::MarkerMismatch)),
    };
    Ok(PersistentPurgeOwner {
        plan,
        ancestor_handles,
        control_handle,
        user_data_handle,
        lease,
        lifecycle,
    })
}

fn recover_purge_owner(
    mut owner: PersistentPurgeOwner,
    allow_recovery_probe: bool,
) -> Result<PersistentPurgeOwner, WvError> {
    let current = current_profile_process()?;
    let observation = if owner.lifecycle.owner() == Some(current) {
        RecordedProcessObservation::Live
    } else {
        RecordedProcessObservation::Dead
    };
    match next_windows_lifecycle_action(owner.lifecycle, observation)? {
        ProfileLifecycleAction::BeginStartup => return Ok(owner),
        ProfileLifecycleAction::WriteQuarantined => {
            owner.lifecycle = owner.lifecycle.quarantine()?;
            replace_lifecycle(&owner.plan, owner.lifecycle)?;
        }
        ProfileLifecycleAction::RunWindowsExclusiveUdfRecovery => {}
        ProfileLifecycleAction::RestoreIdleAfterBoot => {
            return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
        }
    }
    if !allow_recovery_probe {
        return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
    }
    let user_data_handle = owner
        .user_data_handle
        .take()
        .ok_or_else(|| profile_failure(ProfileErrorKind::LifecycleUnproven))?;
    let candidate = SelectedWindowsProfile {
        plan: owner.plan.clone(),
        ancestor_handles: owner.ancestor_handles,
        control_handle: owner.control_handle,
        user_data_handle,
        lease: owner.lease,
        lifecycle: Some(owner.lifecycle),
        recovery_required: true,
    };
    match prove_exclusive_udf_released_on_cleanup_sta(&candidate)? {
        ExclusiveUdfRelease::Released => {}
        ExclusiveUdfRelease::Busy => {
            return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
        }
        ExclusiveUdfRelease::Unproven(error) => return Err(error),
    }
    let idle = owner.lifecycle.complete_windows_recovery()?;
    replace_lifecycle(&candidate.plan, idle)?;
    Ok(PersistentPurgeOwner {
        plan: candidate.plan,
        ancestor_handles: candidate.ancestor_handles,
        control_handle: candidate.control_handle,
        user_data_handle: Some(candidate.user_data_handle),
        lease: candidate.lease,
        lifecycle: idle,
    })
}

fn replace_purge_record(
    plan: &WindowsProfilePlan,
    record: ProfilePurgeRecord,
) -> Result<(), WvError> {
    replace_control_record(
        &plan.control_dir.join(PROFILE_PURGE),
        &plan.control_dir.join(PROFILE_PURGE_PENDING),
        &record.to_record_bytes()?,
    )
}

fn purge_persistent_profile_at(
    local_app_data: &Path,
    identity: ProfileIdentity,
    allow_recovery_probe: bool,
) -> Result<(), WvError> {
    let owner = open_persistent_purge_owner(local_app_data, identity)?;
    let intent_path = owner.plan.control_dir.join(PROFILE_PURGE);
    let mut intent = if control_file_present(&intent_path)? {
        ProfilePurgeRecord::from_record_bytes(&read_control_record(&intent_path)?)?
    } else {
        let prepared = ProfilePurgeRecord::prepared(identity, ProfilePlatform::Windows);
        write_new_control_record(&intent_path, &prepared.to_record_bytes()?)?;
        #[cfg(feature = "profile-test-hooks")]
        if std::env::var_os("KELD_KEL135_PURGE_CRASH_AFTER_PREPARED").is_some() {
            println!("KELD_KEL135_PURGE_FAULT prepared");
            let _ = std::io::Write::flush(&mut std::io::stdout());
            std::process::abort();
        }
        prepared
    };
    if intent.identity() != identity || intent.platform() != ProfilePlatform::Windows {
        return Err(profile_failure(ProfileErrorKind::ActiveIntent));
    }
    let owner = recover_purge_owner(owner, allow_recovery_probe)?;

    if intent.phase() == ProfilePurgePhase::Prepared {
        if let Some(user_data_handle) = owner.user_data_handle {
            same_directory_as_handle(&owner.plan.user_data_dir, &user_data_handle)?;
            drop(user_data_handle);
            fs::remove_dir_all(&owner.plan.user_data_dir)
                .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))?;
        }
        intent = intent.advance(ProfilePurgePhase::DataRemoved)?;
        replace_purge_record(&owner.plan, intent)?;
    }
    if intent.phase() == ProfilePurgePhase::DataRemoved {
        if !directory_is_absent(&owner.plan.user_data_dir)? {
            return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
        }
        intent = intent.advance(ProfilePurgePhase::Completed)?;
        replace_purge_record(&owner.plan, intent)?;
    }
    if intent.phase() != ProfilePurgePhase::Completed
        || !directory_is_absent(&owner.plan.user_data_dir)?
    {
        return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
    }
    let intent_handle = open_control_file(&intent_path, ControlFileMode::Read)?;
    drop(intent_handle);
    fs::remove_file(intent_path)
        .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))?;
    drop(owner.lease);
    drop(owner.control_handle);
    drop(owner.ancestor_handles);
    Ok(())
}

fn directory_is_absent(path: &Path) -> Result<bool, WvError> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
        Ok(_) => Ok(false),
        Err(_) => Err(profile_failure(ProfileErrorKind::LifecycleUnproven)),
    }
}

fn environment_user_data_folder(
    environment: &ICoreWebView2Environment,
) -> Result<PathBuf, WvError> {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment7;

    let environment7: ICoreWebView2Environment7 = environment
        .cast()
        .map_err(|_| profile_failure(ProfileErrorKind::RegistryCorruption))?;
    let mut raw = PWSTR::null();
    // SAFETY: live environment on its STA and writable COM-owned string output.
    unsafe { environment7.UserDataFolder(&raw mut raw) }
        .map_err(|_| profile_failure(ProfileErrorKind::RegistryCorruption))?;
    // SAFETY: the successful call returned a live NUL-terminated string.
    let text = unsafe { raw.to_string() };
    // SAFETY: `raw` is the one COM allocation returned above.
    unsafe { CoTaskMemFree(Some(raw.as_ptr().cast())) };
    text.map(PathBuf::from)
        .map_err(|_| profile_failure(ProfileErrorKind::RegistryCorruption))
}

fn same_directory_as_handle(path: &Path, expected: &File) -> Result<(), WvError> {
    let actual = open_directory_handle(path)?;
    if directory_identity(&actual)? != directory_identity(expected)? {
        return Err(profile_failure(ProfileErrorKind::RegistryCorruption));
    }
    Ok(())
}

fn directory_identity(file: &File) -> Result<(u32, u64), WvError> {
    let information = file_information(file)?;
    let index =
        (u64::from(information.nFileIndexHigh) << 32) | u64::from(information.nFileIndexLow);
    Ok((information.dwVolumeSerialNumber, index))
}

fn file_information(file: &File) -> Result<BY_HANDLE_FILE_INFORMATION, WvError> {
    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: `file` owns a live directory handle and `information` is a valid
    // writable output for the duration of this synchronous call.
    unsafe {
        GetFileInformationByHandle(HANDLE(file.as_raw_handle().cast()), &raw mut information)
    }
    .map_err(|_| profile_failure(ProfileErrorKind::RegistryCorruption))?;
    Ok(information)
}

fn validate_local_volume(directory: &File) -> Result<(), WvError> {
    let handle = HANDLE(directory.as_raw_handle().cast());
    let mut final_path = vec![0_u16; 32_768];
    // SAFETY: `directory` retains a live directory object while the writable
    // buffer is used. The DOS form is derived from that object, not from an
    // environment or caller-selected path.
    let length = unsafe { GetFinalPathNameByHandleW(handle, &mut final_path, VOLUME_NAME_DOS) };
    let length =
        usize::try_from(length).map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    if length == 0 || length >= final_path.len() {
        return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
    }
    final_path[length] = 0;
    let mut volume_root = vec![0_u16; 32_768];
    // SAFETY: the first buffer contains the NUL-terminated final DOS path
    // returned for the retained handle and the second is writable.
    unsafe { GetVolumePathNameW(PCWSTR(final_path.as_ptr()), &mut volume_root) }
        .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    // SAFETY: `GetVolumePathNameW` returned a NUL-terminated volume root.
    let drive_type = unsafe { GetDriveTypeW(PCWSTR(volume_root.as_ptr())) };
    if !matches!(drive_type, DRIVE_FIXED | DRIVE_REMOVABLE | DRIVE_RAMDISK) {
        return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
    }
    Ok(())
}

fn validate_profile_acl(directory: &File) -> Result<(), WvError> {
    let current =
        current_process_sid().map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    let descriptor = GetSecurityInfo(
        directory,
        SeObjectType::SE_FILE_OBJECT,
        SecurityInformation::Owner | SecurityInformation::Dacl,
    )
    .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    if descriptor.owner() != Some(&current) {
        return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
    }
    let dacl = descriptor
        .dacl()
        .ok_or_else(|| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    if dacl_has_untrusted_access(dacl, &current.to_string()) {
        return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
    }
    Ok(())
}

fn dacl_has_untrusted_access(dacl: &Acl, current_user_sid: &str) -> bool {
    use windows_permissions::constants::AceType;

    let profile_access = AccessRights::GenericRead
        | AccessRights::GenericWrite
        | AccessRights::GenericExecute
        | AccessRights::GenericAll
        | AccessRights::Delete
        | AccessRights::WriteDac
        | AccessRights::WriteOwner
        | AccessRights::Bit0
        | AccessRights::Bit1
        | AccessRights::Bit2
        | AccessRights::Bit3
        | AccessRights::Bit4
        | AccessRights::Bit5
        | AccessRights::Bit6
        | AccessRights::Bit7
        | AccessRights::Bit8;
    (0..dacl.len()).any(|index| {
        let Some(ace) = dacl.get_ace(index) else {
            return true;
        };
        if !matches!(
            ace.ace_type(),
            AceType::ACCESS_ALLOWED_ACE_TYPE
                | AceType::ACCESS_ALLOWED_CALLBACK_ACE_TYPE
                | AceType::ACCESS_ALLOWED_CALLBACK_OBJECT_ACE_TYPE
                | AceType::ACCESS_ALLOWED_OBJECT_ACE_TYPE
        ) || !ace.mask().intersects(profile_access)
        {
            return false;
        }
        let Some(sid) = ace.sid() else {
            return true;
        };
        let sid = sid.to_string();
        sid != current_user_sid
            && sid != "S-1-5-18"
            && sid != "S-1-5-32-544"
            && !sid.starts_with("S-1-15-2-")
            && !sid.starts_with("S-1-15-3-")
    })
}

/// Creates the shared `WebView2` environment for this engine.
///
/// Options are Keld-owned and deliberately the `webview2-com` defaults, which
/// means **empty** `AdditionalBrowserArguments`: wry's default disabled
/// `SmartScreen` via `--disable-features=…,msSmartScreenProtection` (KEL-66),
/// and Keld does not inherit that. Environment creation is cheap (3–6 ms
/// measured) — it only resolves the runtime; the browser process launches at
/// first controller creation (`learn.microsoft.com`, `WebView2` process
/// model).
fn create_environment_for_profile(
    profile: &SelectedWindowsProfile,
    preflight_runtime_version: Option<&str>,
) -> Result<ICoreWebView2Environment, WvError> {
    create_environment_for_profile_with_options(
        profile,
        CoreWebView2EnvironmentOptions::default(),
        preflight_runtime_version,
    )
}

fn create_environment_for_profile_with_options(
    profile: &SelectedWindowsProfile,
    options: CoreWebView2EnvironmentOptions,
    preflight_runtime_version: Option<&str>,
) -> Result<ICoreWebView2Environment, WvError> {
    create_environment_for_profile_with_options_until(
        profile,
        options,
        Instant::now() + PROFILE_LAUNCH_DEADLINE,
        preflight_runtime_version,
    )
}

fn create_environment_for_profile_with_options_until(
    profile: &SelectedWindowsProfile,
    options: CoreWebView2EnvironmentOptions,
    deadline: Instant,
    preflight_runtime_version: Option<&str>,
) -> Result<ICoreWebView2Environment, WvError> {
    #[cfg(all(feature = "media-acceptance", test))]
    if media_acceptance::gh814_force_fixture_environment_timeout() {
        // Test-only deterministic failure at the ACTUAL fixture-to-environment
        // argument boundary, before COM or profile browser creation. Exercise
        // the original native typed deadline telemetry with the version
        // received by this function. No production deadline is modified.
        let (_sender, receiver) = mpsc::channel::<LaunchCallback<()>>();
        let expired = Instant::now();
        return match wait_for_launch_callback_until(
            &receiver,
            expired,
            WebView2LaunchPhase::Environment,
            expired,
            expired,
            preflight_runtime_version,
        ) {
            Err(error) => Err(error),
            Ok(()) => Err(profile_failure(ProfileErrorKind::LifecycleUnproven)),
        };
    }
    // SAFETY: options is private and unpublished. The pinned implementation
    // exposes the documented EnvironmentOptions2 exclusive-UDF property.
    unsafe { options.set_exclusive_user_data_folder_access(true) };
    let environment = create_environment_with_options_until(
        &profile.plan.user_data_dir,
        options,
        deadline,
        preflight_runtime_version,
    )?;
    let actual = environment_user_data_folder(&environment)?;
    same_directory_as_handle(&actual, &profile.user_data_handle)?;
    validate_profile_acl(&profile.user_data_handle)?;
    Ok(environment)
}

struct BrowserExitObservation {
    receiver: Receiver<BrowserExitReceipt>,
    sender: Weak<Sender<BrowserExitReceipt>>,
    environment: ICoreWebView2Environment5,
    token: i64,
}

const fn matching_browser_exit(expected: u32, actual: u32, normal: bool) -> bool {
    expected != 0 && expected == actual && normal
}

/// Which `BrowserProcessExited` barrier an observation or fault belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReleaseSite {
    /// The engine's own browser process, released at graceful exit.
    Host,
    /// The hidden exclusive-UDF probe used by recovery, purge and scavenging.
    Probe,
}

impl ReleaseSite {
    /// Evidence-line name of the site.
    #[cfg(all(feature = "media-acceptance", test))]
    const fn name(self) -> &'static str {
        match self {
            Self::Host => "host",
            Self::Probe => "probe",
        }
    }
}

/// Why a `BrowserProcessExited` barrier failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProfileReleaseFault {
    /// The expected browser process is gone and no matching event arrived
    /// within [`BROWSER_EXIT_GRACE`].
    GraceExpired,
    /// The expected browser process was still alive when
    /// [`BROWSER_SHUTDOWN_HANG_GUARD`] expired after `Close`.
    HangGuardExpired,
    /// A native browser failure or abnormal environment exit was delivered.
    AbnormalExit,
    /// The observer was dropped before the event was delivered.
    ObserverDropped,
    UnidentifiedController,
    WakeRetireFailed,
    RebindUnproven,
    ReleasingExpired,
    ActivationObservationFailed,
    /// An identified managed controller returned an error from explicit Close.
    ControllerCloseFailed,
}

impl ProfileReleaseFault {
    /// Names the failed barrier and site for `KELD-WV-009` without allocating.
    const fn context(self, site: ReleaseSite) -> &'static str {
        match (self, site) {
            (Self::GraceExpired, ReleaseSite::Host) => {
                "the host browser process exited without raising BrowserProcessExited within the post-exit grace"
            }
            (Self::GraceExpired, ReleaseSite::Probe) => {
                "the exclusive-UDF probe browser process exited without raising BrowserProcessExited within the post-exit grace"
            }
            (Self::HangGuardExpired, ReleaseSite::Host) => {
                "the host browser process was still alive when the shutdown hang guard expired"
            }
            (Self::HangGuardExpired, ReleaseSite::Probe) => {
                "the exclusive-UDF probe browser process was still alive when the shutdown hang guard expired"
            }
            (Self::AbnormalExit, ReleaseSite::Host) => {
                "the host browser process failed or exited abnormally"
            }
            (Self::AbnormalExit, ReleaseSite::Probe) => {
                "the exclusive-UDF probe browser process failed or exited abnormally"
            }
            (Self::ObserverDropped, ReleaseSite::Host) => {
                "the host BrowserProcessExited observer was dropped before the event"
            }
            (Self::ObserverDropped, ReleaseSite::Probe) => {
                "the exclusive-UDF probe BrowserProcessExited observer was dropped before the event"
            }
            (Self::UnidentifiedController, ReleaseSite::Host) => {
                "a host WebView2 controller exists but its browser process could not be identified"
            }
            (Self::UnidentifiedController, ReleaseSite::Probe) => {
                "the exclusive-UDF probe controller exists but its browser process could not be identified"
            }
            (Self::WakeRetireFailed, ReleaseSite::Host) => {
                "the host browser exit wake could not be unregistered before a rebind"
            }
            (Self::WakeRetireFailed, ReleaseSite::Probe) => {
                "the exclusive-UDF probe browser exit wake could not be unregistered"
            }
            (Self::RebindUnproven, ReleaseSite::Host) => {
                "the host browser instance could not be rebound to a watched handle"
            }
            (Self::RebindUnproven, ReleaseSite::Probe) => {
                "the exclusive-UDF probe browser instance could not be bound to a watched handle"
            }
            (Self::ReleasingExpired, ReleaseSite::Host) => {
                "a host window's native teardown was not confirmed within the releasing bound"
            }
            (Self::ReleasingExpired, ReleaseSite::Probe) => {
                "the exclusive-UDF probe has no releasing window, so this fault is never latched there"
            }
            (Self::ControllerCloseFailed, ReleaseSite::Host) => {
                "an identified host WebView2 controller returned an error from Close"
            }
            (Self::ControllerCloseFailed, ReleaseSite::Probe) => {
                "the exclusive-UDF probe has no managed controller close owner"
            }
            (Self::ActivationObservationFailed, ReleaseSite::Host) => {
                "the host activation observer could not read its live owner or forward native focus"
            }
            (Self::ActivationObservationFailed, ReleaseSite::Probe) => {
                "the exclusive-UDF probe has no managed activation observer"
            }
        }
    }
}

/// The existing observer's attribution decision, independently tested from its pump.
fn browser_exit_is_relevant(expected: u32, pid: u32, normal: bool, site: ReleaseSite) -> bool {
    match site {
        // A normal receipt still needs the current PID. An abnormal environment
        // event is a fault even when it belongs to an older browser instance.
        // https://learn.microsoft.com/microsoft-edge/webview2/concepts/process-related-events
        ReleaseSite::Host => !normal || matching_browser_exit(expected, pid, true),
        ReleaseSite::Probe => expected != 0 && expected == pid,
    }
}

fn observe_profile_browser_exit(
    environment: &ICoreWebView2Environment,
    binding: Arc<BrowserBinding>,
    wake: Option<EventLoopProxy<WindowsLoopEvent>>,
    site: ReleaseSite,
) -> Result<BrowserExitObservation, WvError> {
    let environment5: ICoreWebView2Environment5 = environment
        .cast()
        .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))?;
    let (tx, rx) = mpsc::channel();
    // Only the native environment observer keeps a strong sender. Per-view
    // ProcessFailed callbacks use this same channel without concealing its loss.
    let tx = Arc::new(tx);
    let sender = Arc::downgrade(&tx);
    let mut token = 0_i64;
    let handler = BrowserProcessExitedEventHandler::create(Box::new(move |_, args| {
        let args = args.ok_or_else(|| windows::core::Error::from(E_POINTER))?;
        let mut pid = 0_u32;
        let mut kind = COREWEBVIEW2_BROWSER_PROCESS_EXIT_KIND_NORMAL;
        // SAFETY: WebView2 supplies live event args on the environment STA.
        unsafe {
            args.BrowserProcessId(&raw mut pid)?;
            args.BrowserProcessExitKind(&raw mut kind)?;
        }
        let current = binding.load();
        let normal = kind == COREWEBVIEW2_BROWSER_PROCESS_EXIT_KIND_NORMAL;
        #[cfg(all(feature = "media-acceptance", test))]
        media_acceptance::observe_browser_exit(site, pid, current, normal);
        #[cfg(all(feature = "media-acceptance", test))]
        if media_acceptance::swallow_browser_exit(site) {
            return Ok(());
        }
        let receipt = browser_exit_receipt(current, pid, normal, site);
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        if normal && receipt.is_none() {
            t2_test_observation::foreign_normal(current, pid);
        }
        if let Some(receipt) = receipt {
            tx.send(receipt).map_err(|_| {
                #[cfg(all(feature = "media-acceptance", test))]
                eprintln!(
                    "KELD_NATIVE_EXIT_OBSERVER_SEND_FAILED site={site:?} pid={pid} current={current:?}"
                );
                windows::core::Error::from(E_UNEXPECTED)
            })?;
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            if let BrowserExitReceipt::Abnormal { instance, source } = receipt {
                t2_test_observation::abnormal(instance, source);
            }
            #[cfg(all(feature = "media-acceptance", test))]
            media_acceptance::release_receipt_control::after_native_receipt(
                &tx, pid, current, normal, site,
            )?;
            if let Some(wake) = wake.as_ref() {
                wake.send_event(WindowsLoopEvent::ProfileReleaseWake)
                    .map_err(|_| windows::core::Error::from(E_UNEXPECTED))?;
            }
        }
        Ok(())
    }));
    // SAFETY: the environment, handler and writable token live on this STA;
    // WebView2 retains the callback until removal.
    unsafe { environment5.add_BrowserProcessExited(&handler, &raw mut token) }
        .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))?;
    Ok(BrowserExitObservation {
        receiver: rx,
        sender,
        environment: environment5,
        token,
    })
}

#[cfg(all(feature = "media-acceptance", test))]
fn create_environment_with_options(
    directory: &std::path::Path,
    options: CoreWebView2EnvironmentOptions,
) -> Result<ICoreWebView2Environment, WvError> {
    create_environment_with_options_until(
        directory,
        options,
        Instant::now() + PROFILE_LAUNCH_DEADLINE,
        None,
    )
}

fn create_environment_with_options_until(
    directory: &std::path::Path,
    options: CoreWebView2EnvironmentOptions,
    deadline: Instant,
    preflight_runtime_version: Option<&str>,
) -> Result<ICoreWebView2Environment, WvError> {
    let phase_started = Instant::now();
    let user_data = HSTRING::from(directory.as_os_str());
    let (tx, rx) = mpsc::channel();
    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
    t2_test_observation::environment_requested();

    // SAFETY: called on the engine thread with a live STA (module note). The
    // handler is a one-shot completion callback delivered via this thread's
    // message pump; `tx` outlives the wait below because `rx` blocks in
    // `wait_with_pump` until the send happens or the loader fails the call.
    let launched = unsafe {
        CreateCoreWebView2EnvironmentWithOptions(
            windows::core::PCWSTR::null(),
            &user_data,
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
                move |result, environment| {
                    let environment = result
                        .and(environment.ok_or_else(|| windows::core::Error::from(E_POINTER)));
                    tx.send(LaunchCallback::captured(environment))
                        .map_err(|_| windows::core::Error::from(E_UNEXPECTED))
                },
            )),
        )
    };
    let launch_call_returned_at = Instant::now();
    launched.map_err(|error| environment_creation_error("launch", &error))?;

    let environment = wait_for_launch_callback_until(
        &rx,
        deadline,
        WebView2LaunchPhase::Environment,
        phase_started,
        launch_call_returned_at,
        preflight_runtime_version,
    )?;
    environment.map_err(|error| environment_creation_error("completion", &error))
}

fn environment_creation_error(phase: &'static str, error: &windows::core::Error) -> WvError {
    // The Evergreen availability check belongs to runtime_version(). A
    // creation HRESULT can instead mean profile access, COM or launch failure.
    WvError::Webview(format!("WebView2 environment {phase} failed: {error}"))
}

mod controller_custody;
mod controller_request;

enum ControllerCreationError {
    Windows(windows::core::Error),
    Pump(WvError),
}

impl ControllerCreationError {
    fn into_wv_error(self) -> WvError {
        match self {
            // The caller already owns a successfully created environment.
            // A controller HRESULT is not evidence that Evergreen is missing.
            Self::Windows(error) => {
                WvError::Webview(format!("WebView2 controller creation failed: {error}"))
            }
            // Preserve the original pump/deadline error and its public code,
            // rather than hiding it behind false runtime-install guidance.
            Self::Pump(error) => error,
        }
    }

    fn is_invalid_state(&self) -> bool {
        matches!(
            self,
            Self::Windows(error)
                if error.code() == windows::core::HRESULT::from_win32(ERROR_INVALID_STATE.0)
        )
    }
}

impl fmt::Display for ControllerCreationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Windows(error) => error.fmt(f),
            Self::Pump(error) => error.fmt(f),
        }
    }
}

/// Existing hello/probe callers retain their raw-controller and error contracts.
fn create_controller_observed_until(
    environment: &ICoreWebView2Environment,
    hwnd: HWND,
    deadline: Instant,
    preflight_runtime_version: Option<&str>,
) -> Result<ICoreWebView2Controller, ControllerCreationError> {
    create_controller_owned_until(environment, hwnd, deadline, None, preflight_runtime_version)?
        .adopt()
        .map_err(ControllerCreationError::Pump)
}

/// Sole physical controller-creation entry shared by retained build requests
/// and the existing hello/profile-probe adapters. No wait or status policy here.
fn create_controller_native(
    environment: &ICoreWebView2Environment,
    hwnd: HWND,
    callback: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CreateCoreWebView2ControllerCompletedHandler,
) -> windows::core::Result<()> {
    // SAFETY: callers retain the actual environment, parent HWND and handler on
    // their creating STA. The existing completed handler is one-shot; its owner
    // survives native entry and the original bounded pump. WebView2 can create
    // its child before returning, so entered requests cannot discard the parent.
    // https://learn.microsoft.com/microsoft-edge/webview2/reference/win32/icorewebview2environment#createcorewebview2controller
    unsafe { environment.CreateCoreWebView2Controller(hwnd, callback) }
}

fn create_controller_owned_until(
    environment: &ICoreWebView2Environment,
    hwnd: HWND,
    deadline: Instant,
    managed_release: Option<std::rc::Weak<ProfileReleaseWait>>,
    preflight_runtime_version: Option<&str>,
) -> Result<controller_custody::PendingController, ControllerCreationError> {
    check_launch_deadline(deadline).map_err(ControllerCreationError::Pump)?;
    let phase_started = Instant::now();
    let (tx, rx) = mpsc::channel();
    let callback_release = managed_release.clone();
    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
    t2_test_observation::controller_requested();
    #[cfg(all(feature = "media-acceptance", test))]
    media_acceptance::observe_com_phase("controller-call-enter");

    let callback = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |result, controller| {
            #[cfg(all(feature = "media-acceptance", test))]
            media_acceptance::observe_com_phase("controller-callback-enter");
            let controller =
                controller_custody::completion(result, controller, callback_release.clone());
            tx.send(LaunchCallback::captured(controller))
                .map_err(|_| windows::core::Error::from(E_UNEXPECTED))
        },
    ));
    let launched = create_controller_native(environment, hwnd, &callback);
    let launch_call_returned_at = Instant::now();
    #[cfg(all(feature = "media-acceptance", test))]
    media_acceptance::observe_com_phase("controller-call-returned");
    launched.map_err(ControllerCreationError::Windows)?;
    let waited = wait_for_launch_callback_until(
        &rx,
        deadline,
        WebView2LaunchPhase::Controller,
        phase_started,
        launch_call_returned_at,
        preflight_runtime_version,
    );
    controller_custody::finish_wait(waited, rx, || {
        // A successful native request still owns a completion obligation even
        // when this wait ends before its callback. Do not let an unbound
        // managed session claim the zero-controller release exemption.
        if let Some(release) = managed_release.and_then(|release| release.upgrade()) {
            release.latch_fault(ProfileReleaseFault::RebindUnproven);
        }
    })
    .map_err(ControllerCreationError::Pump)?
    .map_err(ControllerCreationError::Windows)
}
fn webview_browser_process_id(webview: &ICoreWebView2) -> Option<u32> {
    let mut pid = 0_u32;
    // SAFETY: the webview is live on its creating STA thread.
    unsafe { webview.BrowserProcessId(&raw mut pid) }
        .ok()
        .and_then(|()| (pid != 0).then_some(pid))
}

fn remove_browser_exit_observer(
    environment: &ICoreWebView2Environment5,
    token: i64,
) -> Result<(), WvError> {
    // SAFETY: the handler token belongs to this live environment on its STA
    // and every caller removes it at most once.
    unsafe { environment.remove_BrowserProcessExited(token) }
        .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))
}

struct RecoveryWindow(HWND);

impl RecoveryWindow {
    fn new() -> Result<Self, WvError> {
        #[cfg(all(feature = "media-acceptance", test))]
        if media_acceptance::fail_probe_window_creation() {
            return Err(WvError::Window(
                "injected hidden profile-probe window creation failure".to_owned(),
            ));
        }
        // SAFETY: the predefined STATIC class needs no registration, all
        // optional owner/menu/instance/parameter inputs are absent, and the
        // hidden top-level window remains on this STA. Contract:
        // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-createwindowexw
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("Keld profile recovery"),
                WS_OVERLAPPED,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
        }
        .map_err(|error| WvError::Window(error.to_string()))?;
        Ok(Self(window))
    }
}

impl Drop for RecoveryWindow {
    fn drop(&mut self) {
        // SAFETY: this wrapper owns the live HWND on its creating STA and
        // destroys it once. Contract:
        // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-destroywindow
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

fn recover_windows_profile(profile: &mut SelectedWindowsProfile) -> Result<(), WvError> {
    if !profile.recovery_required {
        return Ok(());
    }
    let quarantined = profile
        .lifecycle
        .ok_or_else(|| profile_failure(ProfileErrorKind::LifecycleUnproven))?;
    if next_windows_lifecycle_action(quarantined, RecordedProcessObservation::Unknown)?
        != ProfileLifecycleAction::RunWindowsExclusiveUdfRecovery
    {
        return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
    }

    match prove_exclusive_udf_released(profile, PROFILE_LAUNCH_DEADLINE) {
        ExclusiveUdfRelease::Released => {}
        ExclusiveUdfRelease::Busy => {
            return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
        }
        ExclusiveUdfRelease::Unproven(error) => return Err(error),
    }
    let idle = quarantined.complete_windows_recovery()?;
    replace_lifecycle(&profile.plan, idle)?;
    let starting = idle.begin_startup(current_profile_process()?)?;
    replace_lifecycle(&profile.plan, starting)?;
    profile.lifecycle = Some(starting);
    profile.recovery_required = false;
    Ok(())
}

/// Outcome of one hidden exclusive-UDF probe against a validated leaf.
#[derive(Debug)]
enum ExclusiveUdfRelease {
    /// The probe controller launched and `BrowserProcessExited` proved release.
    Released,
    /// `ERROR_INVALID_STATE`: another collection still holds the exclusive UDF.
    Busy,
    /// A probe step could not prove release: launch, observer registration
    /// or removal, browser id, `Close`, or the exit barrier. The carried
    /// error names the step.
    Unproven(WvError),
}

fn prove_exclusive_udf_released_on_cleanup_sta(
    profile: &SelectedWindowsProfile,
) -> Result<ExclusiveUdfRelease, WvError> {
    thread::scope(|scope| {
        scope
            .spawn(|| {
                let _com = initialize_com_sta()?;
                Ok(prove_exclusive_udf_released(
                    profile,
                    PROFILE_LAUNCH_DEADLINE,
                ))
            })
            .join()
            .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))?
    })
}

/// Runs one hidden exclusive-UDF probe with `launch_budget` for environment
/// and controller creation ([`PROFILE_LAUNCH_DEADLINE`] in production).
///
/// Every probe step, including hidden-window setup, that cannot prove release
/// is an [`ExclusiveUdfRelease::Unproven`] outcome (architecture 05). The
/// scavenger retains the leaf; recovery and purge still fail on the carried error.
fn prove_exclusive_udf_released(
    profile: &SelectedWindowsProfile,
    launch_budget: Duration,
) -> ExclusiveUdfRelease {
    let window = match RecoveryWindow::new() {
        Ok(window) => window,
        Err(error) => return ExclusiveUdfRelease::Unproven(error),
    };
    prove_exclusive_udf_released_on_hwnd(profile, window.0, launch_budget)
}

fn prove_exclusive_udf_released_on_hwnd(
    profile: &SelectedWindowsProfile,
    window: HWND,
    launch_budget: Duration,
) -> ExclusiveUdfRelease {
    // One launch budget covers environment and controller creation. The exit
    // wait below is liveness-gated and never shares it: charging a second
    // browser launch and its shutdown to one wall-clock bound is what failed
    // hosted CI (KEL-132 occurrences 2 and 3).
    let launch_deadline = Instant::now() + launch_budget;
    let environment = match create_environment_for_profile_with_options_until(
        profile,
        CoreWebView2EnvironmentOptions::default(),
        launch_deadline,
        None,
    ) {
        Ok(environment) => environment,
        Err(error) => return ExclusiveUdfRelease::Unproven(error),
    };
    let binding = Arc::new(BrowserBinding::new());
    let observation = match observe_profile_browser_exit(
        &environment,
        Arc::clone(&binding),
        None,
        ReleaseSite::Probe,
    ) {
        Ok(observation) => observation,
        Err(error) => return ExclusiveUdfRelease::Unproven(error),
    };
    let outcome = probe_exclusive_udf_with_observer(
        &environment,
        window,
        Arc::clone(&binding),
        observation.receiver,
        launch_deadline,
    );
    match remove_browser_exit_observer(&observation.environment, observation.token) {
        Ok(()) => outcome,
        Err(error) => ExclusiveUdfRelease::Unproven(error),
    }
}

/// Launches the probe controller, closes it, and waits for its exit barrier
/// while `receiver` is observed. The controller is closed on every path past
/// its creation, so the probe never leaves a browser holding the UDF.
fn probe_exclusive_udf_with_observer(
    environment: &ICoreWebView2Environment,
    window: HWND,
    binding: Arc<BrowserBinding>,
    receiver: Receiver<BrowserExitReceipt>,
    launch_deadline: Instant,
) -> ExclusiveUdfRelease {
    let controller =
        match create_controller_observed_until(environment, window, launch_deadline, None) {
            Ok(controller) => controller,
            Err(error) if error.is_invalid_state() => return ExclusiveUdfRelease::Busy,
            Err(error) => return ExclusiveUdfRelease::Unproven(error.into_wv_error()),
        };
    // SAFETY: the controller was created on this STA for the live recovery
    // window. No navigation or content is created by this probe.
    let webview = unsafe { controller.CoreWebView2() }.ok();
    let pid = webview.as_ref().and_then(webview_browser_process_id);
    // Opened before `Close`: the kernel object, not the reusable id,
    // identifies the probe browser from here on.
    let process = pid.and_then(open_browser_process);
    let binding_result = pid.map_or(Ok(()), |pid| binding.bind_once(pid));
    // SAFETY: the recovery controller is live on this STA and is closed once,
    // whether or not its webview or browser id could be read.
    let closed = unsafe { controller.Close() };
    drop(webview);
    drop(controller);
    if pid.is_none() {
        return ExclusiveUdfRelease::Unproven(profile_failure_with(
            ProfileErrorKind::LifecycleUnproven,
            PROBE_BROWSER_ID_MISSING,
        ));
    }
    if let Err(error) = binding_result {
        return ExclusiveUdfRelease::Unproven(error);
    }
    if closed.is_err() {
        return ExclusiveUdfRelease::Unproven(profile_failure_with(
            ProfileErrorKind::LifecycleUnproven,
            PROBE_CLOSE_FAILED,
        ));
    }
    let release = ProfileReleaseWait::new(Some(receiver), binding, process, ReleaseSite::Probe);
    match wait_for_browser_exit(&release) {
        Ok(()) => ExclusiveUdfRelease::Released,
        Err(error) => ExclusiveUdfRelease::Unproven(error),
    }
}

fn delete_ephemeral_profile(profile: SelectedWindowsProfile) -> Result<(), WvError> {
    if !profile.plan.cleanup_on_release {
        return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
    }
    validate_or_write_marker(&profile.plan, false)?;
    same_directory_as_handle(&profile.plan.control_dir, &profile.control_handle)?;
    same_directory_as_handle(&profile.plan.user_data_dir, &profile.user_data_handle)?;
    let user_data_dir = profile.plan.user_data_dir.clone();
    drop(profile.user_data_handle);
    fs::remove_dir_all(&user_data_dir)
        .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))?;
    delete_ephemeral_control(
        &profile.plan,
        profile.ancestor_handles,
        profile.control_handle,
        profile.lease,
    )
}

fn delete_ephemeral_control(
    plan: &WindowsProfilePlan,
    ancestor_handles: Vec<File>,
    control_handle: File,
    lease: File,
) -> Result<(), WvError> {
    let mut marker = false;
    let mut lock = false;
    for entry in fs::read_dir(&plan.control_dir)
        .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))?
    {
        let name = entry
            .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))?
            .file_name();
        if name == PROFILE_MARKER {
            marker = true;
        } else if name == PROFILE_LEASE {
            lock = true;
        } else {
            return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
        }
    }
    if !marker || !lock {
        return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
    }
    let marker_path = plan.control_dir.join(PROFILE_MARKER);
    let lease_path = plan.control_dir.join(PROFILE_LEASE);
    let control_dir = plan.control_dir.clone();
    drop(lease);
    drop(control_handle);
    drop(ancestor_handles);
    fs::remove_file(marker_path)
        .and_then(|()| fs::remove_file(lease_path))
        .and_then(|()| fs::remove_dir(control_dir))
        .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))
}

fn try_scavenge_ephemeral_profile(
    local_app_data: &Path,
    profile: EphemeralProfile,
    launch_budget: Duration,
) -> Result<bool, WvError> {
    let plan = windows_profile_plan(local_app_data, WebProfileSelection::ephemeral_dev(profile))?;
    let (mut ancestor_handles, _) =
        retain_directory_chain(local_app_data, &plan.control_dir, false, false)?;
    let control_handle = ancestor_handles
        .pop()
        .ok_or_else(|| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    validate_or_write_marker(&plan, false)?;
    let lease = open_control_file(
        &plan.control_dir.join(PROFILE_LEASE),
        ControlFileMode::Lease,
    )?;
    validate_local_volume(&control_handle)?;
    validate_profile_acl(&control_handle)?;

    match fs::symlink_metadata(&plan.user_data_dir) {
        Err(error) if error.kind() == ErrorKind::NotFound => {
            delete_ephemeral_control(&plan, ancestor_handles, control_handle, lease)?;
            return Ok(true);
        }
        Ok(metadata)
            if metadata.is_dir()
                && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 => {}
        Ok(_) | Err(_) => return Err(profile_failure(ProfileErrorKind::MarkerMismatch)),
    }
    let (mut user_data_handles, _) =
        retain_directory_chain(&plan.control_dir, &plan.user_data_dir, false, false)?;
    let user_data_handle = user_data_handles
        .pop()
        .ok_or_else(|| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    let duplicate_control = user_data_handles
        .pop()
        .ok_or_else(|| profile_failure(ProfileErrorKind::MarkerMismatch))?;
    if !user_data_handles.is_empty()
        || directory_identity(&duplicate_control)? != directory_identity(&control_handle)?
    {
        return Err(profile_failure(ProfileErrorKind::MarkerMismatch));
    }
    validate_local_volume(&user_data_handle)?;
    validate_profile_acl(&user_data_handle)?;
    let candidate = SelectedWindowsProfile {
        plan,
        ancestor_handles,
        control_handle,
        user_data_handle,
        lease,
        lifecycle: None,
        recovery_required: false,
    };
    match prove_exclusive_udf_released(&candidate, launch_budget) {
        ExclusiveUdfRelease::Released => {}
        // Architecture 05: a still-busy leaf stays quarantined for a later
        // pass. The same holds when this pass could not prove release: the
        // predecessor leaf is retained, and the current host's own release is
        // never failed by it.
        ExclusiveUdfRelease::Busy => return Ok(false),
        ExclusiveUdfRelease::Unproven(error) => {
            observe_scavenge_retained(&error);
            return Ok(false);
        }
    }
    delete_ephemeral_profile(candidate)?;
    Ok(true)
}

/// Test-only evidence line for a retained predecessor leaf; a no-op in
/// shipping builds, which carry no profile tracing.
fn observe_scavenge_retained(error: &WvError) {
    #[cfg(all(feature = "media-acceptance", test))]
    media_acceptance::observe_scavenge_retained(error);
    #[cfg(not(all(feature = "media-acceptance", test)))]
    let _ = error;
}

/// Scavenges predecessor dev-ephemeral leaves with `launch_budget` per probe
/// ([`PROFILE_LAUNCH_DEADLINE`] in production).
fn scavenge_ephemeral_profiles(
    local_app_data: &Path,
    launch_budget: Duration,
) -> Result<usize, WvError> {
    // One old leaf is attempted during a subsequent dev host's graceful
    // teardown, after that host's own BrowserProcessExited barrier. This is a
    // bounded cleanup schedule, not a startup-path or performance claim.
    let root = local_app_data.join("Keld").join("ephemeral").join("v1");
    match fs::symlink_metadata(&root) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(0),
        Ok(metadata)
            if metadata.is_dir()
                && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 => {}
        Ok(_) | Err(_) => return Err(profile_failure(ProfileErrorKind::MarkerMismatch)),
    }
    let (_root_handles, _) = retain_directory_chain(local_app_data, &root, false, false)?;
    let mut removed = 0;
    for entry in fs::read_dir(&root)
        .map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?
        .take(MAX_EPHEMERAL_SCAVENGE_PER_LAUNCH as usize)
    {
        let entry = entry.map_err(|_| profile_failure(ProfileErrorKind::MarkerMismatch))?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Ok(profile) = EphemeralProfile::from_namespace_segment(&name) else {
            continue;
        };
        match try_scavenge_ephemeral_profile(local_app_data, profile, launch_budget) {
            Ok(true) => removed += 1,
            Ok(false) => {}
            Err(WvError::ProfileSelection(error))
                if error.kind() == ProfileErrorKind::ProfileInUse => {}
            Err(error) => return Err(error),
        }
    }
    Ok(removed)
}

/// Explicit opt-in for debug native test receipts; ordinary error output stays unchanged.
#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
pub const TEST_WINDOWS_T2_OBSERVE_ENV: &str = "KELD_TEST_WINDOWS_T2_OBSERVE";

#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
mod t2_test_observation;

mod saved_media_permissions;
#[cfg(test)]
use saved_media_permissions::{SavedPermission, saved_media_permission_needs_deny};
#[cfg(all(feature = "media-acceptance", test))]
use saved_media_permissions::{
    profile_permission_settings, set_profile_permission_state, webview_profile,
};
use saved_media_permissions::{
    reconcile_saved_media_permissions, saved_permission_reconciliation_enabled,
};

mod guarded_navigation;
#[cfg(all(feature = "media-acceptance", test))]
use guarded_navigation::canonical_webview_identity;
#[cfg(test)]
use guarded_navigation::webview2_permission_state;
use guarded_navigation::{install_guarded_media_permissions, navigate_initial};

// Called from the COM callback on its owning STA. The injectable event sink
// makes the exact failure dispatch independently testable without moving COM.
fn dispatch_app_navigation_completion(
    completion: windows::core::Result<bool>,
    web_error: Option<String>,
    events: &Sender<AppWindowEvent>,
    ready: &AtomicBool,
    failed: &AtomicBool,
    diagnostic: &Mutex<FirstNavigationDiagnostic>,
    wake: impl FnOnce(WindowsLoopEvent),
) {
    let first_success = diagnostic
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .completed(completion, web_error, ready, failed);
    if first_success {
        let _ = events.send(AppWindowEvent::NavigationReady);
    } else if failed.load(Ordering::Acquire)
        && initial_navigation_failure_is_fatal(ready.load(Ordering::Acquire))
    {
        // Shipping callback posts this event through tao EventLoopProxy.
        // No COM interface escapes the creating STA.
        wake(WindowsLoopEvent::ProfileReleaseWake);
    }
}

// The shipping Tao adapter is also exercised by a real native EventLoop test.
// A missing send_event must fail the test, even when the state reduction works.
fn dispatch_app_navigation_completion_with_proxy(
    completion: windows::core::Result<bool>,
    web_error: Option<String>,
    events: &Sender<AppWindowEvent>,
    ready: &AtomicBool,
    failed: &AtomicBool,
    diagnostic: &Mutex<FirstNavigationDiagnostic>,
    wake: &EventLoopProxy<WindowsLoopEvent>,
) {
    dispatch_app_navigation_completion(
        completion,
        web_error,
        events,
        ready,
        failed,
        diagnostic,
        |event| {
            let _ = wake.send_event(event);
        },
    );
}

fn install_app_navigation_handler(
    webview: &ICoreWebView2,
    events: Sender<AppWindowEvent>,
    ready: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    diagnostic: Arc<Mutex<FirstNavigationDiagnostic>>,
    wake: EventLoopProxy<WindowsLoopEvent>,
) -> Result<(), WvError> {
    let starting_diagnostic = Arc::clone(&diagnostic);
    let diagnostic_for_observer = Arc::clone(&diagnostic);
    let dom_diagnostic = Arc::clone(&diagnostic);
    let dom_registration_diagnostic = Arc::clone(&diagnostic);
    let handler = NavigationCompletedEventHandler::create(Box::new(move |_, args| {
        let (completion, web_error, navigation_id) = if let Some(args) = args {
            let mut succeeded = BOOL::default();
            let result =
                // SAFETY: WebView2 invokes the handler on the creating STA with live
                // COM event args and writes IsSuccess into a local BOOL out-parameter.
                unsafe { args.IsSuccess(&raw mut succeeded) }.map(|()| succeeded.as_bool());
            let status = if matches!(result, Ok(false)) {
                let mut status = COREWEBVIEW2_WEB_ERROR_STATUS(0);
                // SAFETY: the navigation event args remain alive through this callback
                // and `status` is a writable event-local COM out-parameter.
                Some(match unsafe { args.WebErrorStatus(&raw mut status) } {
                    Ok(()) => format!("{status:?}"),
                    Err(error) => format!("status_hresult={:#010x}", error.code().0),
                })
            } else {
                None
            };
            let mut id = 0_u64;
            // SAFETY: WebView2 owns the navigation args during this STA
            // callback. Only the opaque ID is read, never a URI or content.
            let navigation_id = unsafe { args.NavigationId(&raw mut id) }.map(|()| id);
            (result, status, navigation_id)
        } else {
            (
                Err(windows::core::Error::from(E_POINTER)),
                None,
                Err(windows::core::Error::from(E_POINTER)),
            )
        };
        diagnostic
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .navigation_completed_id(navigation_id);
        dispatch_app_navigation_completion_with_proxy(
            completion,
            web_error,
            &events,
            &ready,
            &failed,
            &diagnostic,
            &wake,
        );
        Ok(())
    }));
    let mut token = 0_i64;
    // SAFETY: `webview` and the callback are created and registered on the
    // engine STA. WebView2 retains the handler for the webview lifetime.
    unsafe { webview.add_NavigationCompleted(&handler, &raw mut token) }
        .map_err(|error| WvError::Webview(format!("navigation handler: {error}")))?;

    // Observe the first real NavigationStarting callback before any content
    // is dispatched. Do not read or emit its URL, origin, or frame content.
    let starting_handler = NavigationStartingEventHandler::create(Box::new(move |_, args| {
        let navigation_id = if let Some(args) = args {
            let mut id = 0_u64;
            // SAFETY: NavigationStarting supplies live event-local COM args on
            // this same STA. Read the identity only; no URL or frame data.
            unsafe { args.NavigationId(&raw mut id) }.map(|()| id)
        } else {
            Err(windows::core::Error::from(E_POINTER))
        };
        starting_diagnostic
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .navigation_starting(navigation_id);
        Ok(())
    }));
    let mut starting_token = 0_i64;
    // SAFETY: callback, COM webview and token remain on their creating STA;
    // WebView2 retains the registered handler for the webview lifetime.
    let registered =
        unsafe { webview.add_NavigationStarting(&starting_handler, &raw mut starting_token) };
    // The observer is diagnostic only (unlike the NavigationCompleted handler
    // above, which gates Ready), so a failed registration is recorded in the
    // first-navigation snapshot instead of failing webview creation.
    record_navigation_start_registration(registered, &diagnostic_for_observer);

    // This observer is diagnostic only. It distinguishes an HTML document
    // parsed on the browser process from subsequent image/resource completion.
    // It must never add a new startup failure, permission, or COM authority.
    let dom_handler = DOMContentLoadedEventHandler::create(Box::new(move |_, args| {
        let navigation_id = if let Some(args) = args {
            let mut id = 0_u64;
            // SAFETY: WebView2 supplies event-local COM args on the owning
            // STA; the opaque ID is copied into a temporary stack value.
            unsafe { args.NavigationId(&raw mut id) }.map(|()| id)
        } else {
            Err(windows::core::Error::from(E_POINTER))
        };
        dom_diagnostic
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .dom_content_loaded(navigation_id);
        Ok(())
    }));
    let mut dom_token = 0_i64;
    // SAFETY: the COM interface, handler, and registration token are live on
    // the creating STA. WebView2 retains the handler after this call.
    let registered_dom = webview
        .cast::<ICoreWebView2_2>()
        .and_then(|v2| unsafe { v2.add_DOMContentLoaded(&dom_handler, &raw mut dom_token) });
    if let Err(error) = registered_dom {
        dom_registration_diagnostic
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .dom_registration_failed(&error);
    }
    Ok(())
}

/// One live webview and the host window it fills (v0: one per window).
struct View {
    original: Option<original_view::OriginalView>,
    // A dialog lease can keep this exact parent alive across a reentrant modal
    // pump. The existing release custodian still observes physical HWND teardown.
    window: Rc<Window>,
    controller: ICoreWebView2Controller,
    close_custody: Rc<controller_custody::AdoptedControllerClose>,
    webview: ICoreWebView2,
    hidden_for_minimize: Cell<bool>,
    /// D16 label only; the checked builder ID remains the sole identity source.
    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
    test_view_id: Option<WebviewId>,
    /// Retain the weak release link without adding a strong release-wait owner.
    /// Canonical controller custody owns close/fault observation.
    _managed_release: Option<std::rc::Weak<ProfileReleaseWait>>,
}

impl View {
    fn browser_process_id(&self) -> Option<u32> {
        webview_browser_process_id(&self.webview)
    }
}

/// Opens a `SYNCHRONIZE` handle to the browser process `WebView2` reported.
///
/// The kernel object, not the reusable process id, identifies the browser
/// from here on: the handle stays unsignaled while the process runs and is
/// signaled at termination, which is the liveness fact the release barrier
/// gates on. `None` means the process could not be opened; the waiter then has
/// no liveness proof and bounds the event by the post-exit grace alone.
fn open_browser_process(pid: u32) -> Option<OwnedHandle> {
    if pid == 0 {
        return None;
    }
    // SAFETY: requests only SYNCHRONIZE on the id a live webview reported and
    // never inherits the handle; a failed open yields an error, not a handle.
    // Contract:
    // https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-openprocess
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.ok()?;
    // SAFETY: `handle` is the valid process handle returned above and nothing
    // else owns it; `OwnedHandle` closes it exactly once on drop.
    Some(unsafe { OwnedHandle::from_raw_handle(handle.0) })
}

/// Records the browser process behind the live views and opens its handle
/// before any controller is closed.
fn remember_browser_process_id(
    views: &BTreeMap<u32, View>,
    binding: &BrowserBinding,
) -> Result<Option<OwnedHandle>, WvError> {
    if views.is_empty() {
        return Ok(None);
    }
    let pid = views
        .values()
        .find_map(View::browser_process_id)
        .ok_or_else(|| profile_failure(ProfileErrorKind::LifecycleUnproven))?;
    binding.bind_once(pid)?;
    Ok(open_browser_process(pid))
}

fn commit_profile_stop(stop: Option<&PersistentStopTransition>) {
    if let Some(stop) = stop {
        stop.commit();
    }
}

/// The registered native wait retains exactly this immutable wake input.
/// It contains no source, resource ticket, COM interface, or application callback.
#[derive(Clone, Copy)]
enum NativeWakeKind {
    BrowserRelease,
    ResourceReader,
}

impl NativeWakeKind {
    fn is_resource_reader(self) -> bool {
        matches!(self, Self::ResourceReader)
    }
}

struct NativeWakeContext {
    proxy: EventLoopProxy<WindowsLoopEvent>,
    kind: NativeWakeKind,
}

/// Pool callback only wakes Tao. The UI separately observes the retained kernel
/// object; a reader wake never supplies a browser-process release receipt.
unsafe extern "system" fn browser_exit_wake(context: *mut core::ffi::c_void, _timed_out: bool) {
    // SAFETY: `context` is the `NativeWakeContext` box `register_kind` owns
    // for exactly this registration; `Drop` reclaims it only after
    // `UnregisterWaitEx` has waited for this callback to return.
    let wake = unsafe { &*context.cast::<NativeWakeContext>() };
    let event = match wake.kind {
        NativeWakeKind::BrowserRelease => WindowsLoopEvent::ProfileReleaseWake,
        NativeWakeKind::ResourceReader => WindowsLoopEvent::OriginalWake,
    };
    // A poisoned Rust queue must not unwind across the native pool ABI.
    // The barrier contains no COM or native handle operation.
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = wake.proxy.send_event(event);
    }));
}

/// A failed native retirement cannot become success on a later observation.
#[derive(Clone, Copy)]
enum WaitRegistration {
    Live(HANDLE),
    Unproved,
    Retired,
}

impl WaitRegistration {
    fn begin_retirement(&mut self) -> Result<Option<HANDLE>, ()> {
        match std::mem::replace(self, Self::Unproved) {
            Self::Live(wait) => Ok(Some(wait)),
            Self::Unproved => Err(()),
            Self::Retired => {
                *self = Self::Retired;
                Ok(None)
            }
        }
    }
}

/// One canonical native wait owner. Browser waits post `ProfileReleaseWake`;
/// the single Host resource reader posts `OriginalWake` on actual termination.
/// A wake never substitutes for the browser's separate bound exit receipt.
///
/// The registration owns the process handle it waits on: closing a handle
/// while a registered wait is still pending is undefined
/// (`RegisterWaitForSingleObject` contract), so the handle is closed only
/// after a successful unregistration and leaked otherwise.
struct BrowserExitWake {
    wait: WaitRegistration,
    proxy: *mut NativeWakeContext,
    process: ManuallyDrop<OwnedHandle>,
    kind: NativeWakeKind,
}

impl BrowserExitWake {
    fn register(
        process: OwnedHandle,
        proxy: EventLoopProxy<WindowsLoopEvent>,
    ) -> Result<Self, WvError> {
        Self::register_kind(process, proxy, NativeWakeKind::BrowserRelease)
            .map_err(|(error, _process)| error)
    }

    fn register_for_resource_reader(
        thread: OwnedHandle,
        proxy: EventLoopProxy<WindowsLoopEvent>,
    ) -> Result<Self, WvError> {
        Self::register_kind(thread, proxy, NativeWakeKind::ResourceReader)
            .map_err(|(error, _thread)| error)
    }

    fn register_kind(
        process: OwnedHandle,
        proxy: EventLoopProxy<WindowsLoopEvent>,
        kind: NativeWakeKind,
    ) -> Result<Self, (WvError, OwnedHandle)> {
        let proxy = Box::into_raw(Box::new(NativeWakeContext { proxy, kind }));
        let mut wait = HANDLE::default();
        // SAFETY: `process` is a live owned SYNCHRONIZE handle that this
        // registration owns and closes only after checked retirement or abort
        // Drop has unregistered the wait. `browser_exit_wake` has the callback ABI,
        // `context` is the box leaked above, and `WT_EXECUTEONLYONCE` runs the
        // callback at most once on a pool thread; tao's `EventLoopProxy` is
        // `Send + Sync`. Contract:
        // https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-registerwaitforsingleobject
        let registered = unsafe {
            RegisterWaitForSingleObject(
                &raw mut wait,
                HANDLE(process.as_raw_handle()),
                Some(browser_exit_wake),
                Some(proxy.cast_const().cast()),
                INFINITE,
                WT_EXECUTEONLYONCE,
            )
        };
        if registered.is_err() {
            // SAFETY: no wait was registered, so nothing else can reach the box.
            drop(unsafe { Box::from_raw(proxy) });
            // No wait references this handle; return the exact owner to the caller.
            let error = if kind.is_resource_reader() {
                WvError::EventLoop(String::from(
                    "resource reader native termination wait could not be registered",
                ))
            } else {
                profile_failure_with(
                    ProfileErrorKind::LifecycleUnproven,
                    BROWSER_EXIT_WAKE_UNREGISTERED,
                )
            };
            return Err((error, process));
        }
        Ok(Self {
            wait: WaitRegistration::Live(wait),
            proxy,
            process: ManuallyDrop::new(process),
            kind,
        })
    }

    fn process(&self) -> HANDLE {
        HANDLE(self.process.as_raw_handle())
    }

    fn resource_reader_signaled(&self) -> Result<bool, WvError> {
        if !self.kind.is_resource_reader() {
            return Err(WvError::EventLoop(String::from(
                "a browser wait cannot prove resource reader termination",
            )));
        }
        // SAFETY: this wait retains the cloned handle of the exact owned Rust
        // reader thread. A zero-time kernel observation never waits on the UI.
        // WAIT_OBJECT_0 means the thread and its TLS destructors have terminated;
        // only then may the UI consume that thread's JoinHandle without blocking.
        // https://learn.microsoft.com/windows/win32/api/synchapi/nf-synchapi-waitforsingleobject
        match unsafe { WaitForSingleObject(self.process(), 0) } {
            WAIT_OBJECT_0 => Ok(true),
            WAIT_TIMEOUT => Ok(false),
            _ => Err(WvError::EventLoop(String::from(
                "resource reader native termination observation failed",
            ))),
        }
    }
}

impl BrowserExitWake {
    /// Borrow the same native owner. Failure is terminal and retains its handle
    /// and callback context; neither a second call nor Drop retries it.
    fn retire_checked(&mut self) -> Result<(), WvError> {
        let wait = self
            .wait
            .begin_retirement()
            .map_err(|()| self.retirement_failure())?;
        let Some(wait) = wait else {
            return Ok(());
        };
        // SAFETY: this exact registration is consumed before the call and never
        // retried. Blocking cancellation joins its pool callback; the owning UI
        // thread is not that callback. The process/proxy stay valid throughout.
        // https://learn.microsoft.com/windows/win32/api/threadpoollegacyapiset/nf-threadpoollegacyapiset-unregisterwaitex
        let result = unsafe { UnregisterWaitEx(wait, Some(INVALID_HANDLE_VALUE)) };
        #[cfg(all(feature = "media-acceptance", test))]
        // SAFETY: these are the registration's original live resources. The
        // input is the real blocking native result. An injected error takes the
        // same retain-without-free branch below; only its fixture reclaims them.
        let result = unsafe {
            if self.kind.is_resource_reader() {
                result
            } else {
                media_acceptance::exit_wake_control::after_native_unregister(
                    result,
                    self.proxy,
                    self.process(),
                )
            }
        };
        if result.is_err() {
            // Do not reclaim callback context or close the wait's object without
            // confirmed cancellation. Both are intentionally retained as before,
            // but the checked caller must now refuse successful profile release.
            return Err(self.retirement_failure());
        }
        // SAFETY: actual blocking cancellation confirmed that no callback can
        // still reach this one registered proxy. The consumed token prevents a
        // second reclamation from Drop, including on a returned error.
        drop(unsafe { Box::from_raw(self.proxy) });
        // SAFETY: no native wait can reference this retained process object after
        // successful cancellation. Only this owner closes its handle, exactly once.
        unsafe { ManuallyDrop::drop(&mut self.process) };
        self.wait = WaitRegistration::Retired;
        Ok(())
    }

    fn retirement_failure(&self) -> WvError {
        if self.kind.is_resource_reader() {
            WvError::EventLoop(String::from(
                "resource reader native wait retirement was not confirmed; source release is unproved",
            ))
        } else {
            profile_failure_with(
                ProfileErrorKind::LifecycleUnproven,
                "browser-exit wait retirement was not confirmed; profile release is unproved",
            )
        }
    }
}

impl Drop for BrowserExitWake {
    fn drop(&mut self) {
        // Abort cleanup remains best effort. Success/handover paths call retire
        // explicitly and propagate failure before Idle or ephemeral deletion.
        let _ = self.retire_checked();
    }
}

/// The expected browser process, identified by its kernel object rather than
/// its reusable id.
enum BrowserProcess {
    /// Waited on directly by [`wait_for_browser_exit`] (probe path).
    Polled(OwnedHandle),
    /// Owned by the registered exit wake that posts to the tao loop (host path).
    Watched(BrowserExitWake),
}

impl BrowserProcess {
    fn raw(&self) -> HANDLE {
        match self {
            Self::Polled(process) => HANDLE(process.as_raw_handle()),
            Self::Watched(wake) => wake.process(),
        }
    }
}

/// Liveness-gated wait for the `BrowserProcessExited` release barrier.
///
/// The barrier observable is the event delivered through `receiver`. Whether
/// that event can still arrive is proven by `process`: while the handle is
/// unsignaled the browser is alive and shutting down, and no correctness
/// bound applies (KEL-132: hosted shutdowns exceeded the former 15 s bound);
/// only the shutdown `hang_guard` kill switch bounds that state. Once the
/// handle is signaled only `grace` bounds the event, because `WebView2`
/// raises it after the collection has released its resources. A queued event
/// always wins over both, and the barrier starts at [`Self::arm`], after the
/// controllers were closed.
struct ProfileReleaseWait {
    receiver: Option<Receiver<BrowserExitReceipt>>,
    binding: Arc<BrowserBinding>,
    process: RefCell<Option<BrowserProcess>>,
    ambiguous: Cell<bool>,
    site: ReleaseSite,
    grace: Duration,
    hang_guard: Duration,
    /// The instant the barrier started: `Close` returned and the handle was
    /// still unsignaled. The hang guard runs from here.
    armed_at: Cell<Option<Instant>>,
    observed: Cell<bool>,
    normal_exit_observed_at: Cell<Option<Instant>>,
    fault: Cell<Option<ProfileReleaseFault>>,
    abnormal_stop: abnormal_stop::AbnormalStopBoundary,
    post_exit_deadline: Cell<Option<Instant>>,
    /// The KEL-53 §7 h9 fault fixture: a drained release event is lost instead
    /// of proving release, so the exited browser faults at the post-exit grace
    /// as if `WebView2` never raised the event.
    #[cfg(feature = "profile-test-hooks")]
    withhold_release_event: bool,
    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
    withhold_later_generation_receipt: bool,
}

/// Parks a [`AppReadyTrigger::HostInitialized`] boot's UI thread after loop setup and
/// before the first Init turn, so the host's Init watch must end the process alone
/// (the macOS control's name). A `profile-test-hooks` debug fixture, never in a
/// release build; `keld-core` removes it from the Bun child's environment.
#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
pub const TEST_STALL_BEFORE_INIT_ENV: &str = "KELD_T1B_STALL_BEFORE_INIT";

/// `KELD_TEST_WINDOWS_BARRIER_GRACE_EXPIRY=1` makes the host site's barrier lose
/// its `BrowserProcessExited` event under a 1 s post-exit grace, so the handover's
/// UI end fails typed with `GraceExpired` (KEL-53 §7 "8, 20 (profile handover)",
/// cell h9). A deterministic fault fixture of the `profile-test-hooks` class,
/// never in a release build; `keld-core` removes it from the Bun child's
/// environment through this name.
#[cfg(feature = "profile-test-hooks")]
pub const TEST_WINDOWS_BARRIER_GRACE_EXPIRY_ENV: &str = "KELD_TEST_WINDOWS_BARRIER_GRACE_EXPIRY";

/// The post-exit grace the h9 fixture substitutes for [`BROWSER_EXIT_GRACE`]: long
/// enough to prove the fault is the grace, short enough for a cell.
#[cfg(feature = "profile-test-hooks")]
const TEST_BARRIER_GRACE_EXPIRY_GRACE: Duration = Duration::from_secs(1);

#[cfg(feature = "profile-test-hooks")]
fn barrier_grace_expiry_requested() -> bool {
    std::env::var_os(TEST_WINDOWS_BARRIER_GRACE_EXPIRY_ENV).as_deref()
        == Some(std::ffi::OsStr::new("1"))
}

impl ProfileReleaseWait {
    fn new(
        receiver: Option<Receiver<BrowserExitReceipt>>,
        binding: Arc<BrowserBinding>,
        process: Option<OwnedHandle>,
        site: ReleaseSite,
    ) -> Self {
        Self::with_bounds(
            receiver,
            binding,
            process,
            site,
            BROWSER_EXIT_GRACE,
            BROWSER_SHUTDOWN_HANG_GUARD,
        )
    }

    fn with_bounds(
        receiver: Option<Receiver<BrowserExitReceipt>>,
        binding: Arc<BrowserBinding>,
        process: Option<OwnedHandle>,
        site: ReleaseSite,
        grace: Duration,
        hang_guard: Duration,
    ) -> Self {
        Self {
            receiver,
            binding,
            process: RefCell::new(process.map(BrowserProcess::Polled)),
            ambiguous: Cell::new(false),
            site,
            grace,
            hang_guard,
            armed_at: Cell::new(None),
            observed: Cell::new(false),
            normal_exit_observed_at: Cell::new(None),
            fault: Cell::new(None),
            abnormal_stop: abnormal_stop::AbnormalStopBoundary::default(),
            post_exit_deadline: Cell::new(None),
            #[cfg(feature = "profile-test-hooks")]
            withhold_release_event: false,
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            withhold_later_generation_receipt: false,
        }
    }

    /// The h9 fault fixture: loses the release event and bounds the exited
    /// browser by `grace` alone.
    #[cfg(feature = "profile-test-hooks")]
    fn withholding_release_event(mut self, grace: Duration) -> Self {
        self.withhold_release_event = true;
        self.grace = grace;
        self
    }

    /// AC21 NC3 loses normal receipts for generation 2 and later. The existing h9
    /// control continues to lose every normal receipt; engine construction
    /// rejects requesting both controls together.
    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
    fn withholding_later_generation_receipt(mut self, grace: Duration) -> Self {
        self.withhold_later_generation_receipt = true;
        self.grace = grace;
        self
    }

    /// AC10 shortens the shutdown hang guard so an erroneously armed barrier
    /// faults within a cell (GH1188 D16), and names the bound in effect.
    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
    fn with_test_hang_guard(mut self, hang_guard: Duration) -> Self {
        self.hang_guard = hang_guard;
        eprintln!("HANG_GUARD secs={}", self.hang_guard.as_secs());
        self
    }

    /// Registers the wake that drives [`Self::poll`] from the tao loop once
    /// the browser process exits; the registration then owns the handle.
    /// Without a handle there is nothing to wait on and the post-exit grace
    /// is armed at [`Self::arm`] instead.
    fn with_loop_wake(self, proxy: EventLoopProxy<WindowsLoopEvent>) -> Result<Self, WvError> {
        self.install_loop_wake(proxy)?;
        Ok(self)
    }

    fn install_loop_wake(&self, proxy: EventLoopProxy<WindowsLoopEvent>) -> Result<(), WvError> {
        self.install_loop_wake_with(|process| {
            BrowserExitWake::register_kind(process, proxy, NativeWakeKind::BrowserRelease)
        })
    }

    fn install_loop_wake_with(
        &self,
        register: impl FnOnce(OwnedHandle) -> Result<BrowserExitWake, (WvError, OwnedHandle)>,
    ) -> Result<(), WvError> {
        // The caller retains this release owner before registration. Its native
        // callback only posts the proxy; no RefCell borrow crosses native entry.
        let process = self.process.borrow_mut().take();
        let process = match process {
            Some(BrowserProcess::Polled(process)) => match register(process) {
                Ok(wake) => Some(BrowserProcess::Watched(wake)),
                Err((error, process)) => {
                    self.process.replace(Some(BrowserProcess::Polled(process)));
                    return Err(error);
                }
            },
            other => other,
        };
        self.process.replace(process);
        Ok(())
    }

    /// Only the completed-loop sole strong owner may retire this wait. Keep the
    /// same Rc/Weak identity and restore its actual process owner on every error.
    fn retire_loop_wait(self: &Rc<Self>) -> Result<(), WvError> {
        if Rc::strong_count(self) != 1 {
            return Err(profile_failure_with(
                ProfileErrorKind::LifecycleUnproven,
                "browser-exit wait retirement requires sole completed-loop ownership",
            ));
        }
        self.retire_process_with(|process| match process {
            BrowserProcess::Watched(wake) => wake.retire_checked(),
            BrowserProcess::Polled(_) => Ok(()),
        })
    }

    /// One actual process-owner transfer for completed-loop and live rebind
    /// retirement. A failed call restores that same owner before returning.
    fn retire_process_with(
        &self,
        retire: impl FnOnce(&mut BrowserProcess) -> Result<(), WvError>,
    ) -> Result<(), WvError> {
        // The native pool callback owns only a proxy/kind and posts a wake.
        // No RefCell borrow crosses this exact checked native retirement.
        let mut process = self.process.borrow_mut().take();
        let returned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if let Some(process) = process.as_mut() {
                retire(process)
            } else {
                Ok(())
            }
        }));
        match returned {
            Ok(Ok(())) => {
                // Retired native owners have inert Drop; a polled handle is
                // released here exactly as in the original completed-loop path.
                drop(process);
                Ok(())
            }
            Ok(Err(error)) => {
                self.process.replace(process);
                Err(error)
            }
            Err(_) => {
                self.process.replace(process);
                Err(profile_failure_with(
                    ProfileErrorKind::LifecycleUnproven,
                    "browser-exit wait retirement unwound; original custody is retained",
                ))
            }
        }
    }

    /// Starts the barrier after the controllers were closed. Idempotent: the
    /// first arming instant is kept, so later calls cannot renew the guard.
    fn arm(&self) {
        if self.armed_at.get().is_none() {
            self.armed_at.set(Some(Instant::now()));
        }
        self.poll();
    }

    fn browser_exited(&self) -> bool {
        let process = self.process.borrow().as_ref().map(BrowserProcess::raw);
        let Some(process) = process else {
            return true;
        };
        // SAFETY: `process` is a live owned SYNCHRONIZE handle; a zero timeout
        // only queries whether it is signaled. Contract:
        // https://learn.microsoft.com/windows/win32/api/synchapi/nf-synchapi-waitforsingleobject
        let state = unsafe { WaitForSingleObject(process, 0) };
        state != WAIT_TIMEOUT
    }

    fn poll(&self) {
        // Normal credit is not terminal: another already-delivered failure can
        // invalidate release. Only a latched fault prevents further processing.
        if self.fault.get().is_some() {
            return;
        }
        let Some(receiver) = self.receiver.as_ref() else {
            if !self.observed.replace(true) {
                self.normal_exit_observed_at.set(Some(Instant::now()));
            }
            return;
        };
        #[cfg(feature = "profile-test-hooks")]
        let withhold_release_event = self.withhold_release_event;
        #[cfg(not(feature = "profile-test-hooks"))]
        let withhold_release_event = false;
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        let withhold_later_generation_receipt = self.withhold_later_generation_receipt;
        #[cfg(not(all(feature = "profile-test-hooks", debug_assertions)))]
        let withhold_later_generation_receipt = false;
        // Drain all available native receipts before deciding exit. A normal
        // event cannot hide a following abnormal event or restart its grace.
        loop {
            match receiver.try_recv() {
                Ok(BrowserExitReceipt::Normal(instance))
                    if withhold_release_event
                        || (withhold_later_generation_receipt && instance.generation >= 2)
                        || self.ambiguous.get()
                        || !instance.is_bound()
                        || instance != self.binding.load() => {}
                Ok(BrowserExitReceipt::Normal(instance)) => {
                    if !self.observed.replace(true) {
                        self.normal_exit_observed_at.set(Some(Instant::now()));
                        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
                        t2_test_observation::receipt_credited(instance);
                        let _ = instance;
                        #[cfg(all(feature = "media-acceptance", test))]
                        if let Some(armed_at) = self.armed_at.get() {
                            media_acceptance::observe_barrier_released(
                                self.site,
                                armed_at.elapsed(),
                            );
                        }
                    }
                }
                Ok(BrowserExitReceipt::Abnormal { .. }) => {
                    self.latch_fault(ProfileReleaseFault::AbnormalExit);
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    // Once a matching normal receipt was delivered, closure of
                    // its producer does not erase that fact. Without credit it
                    // remains the existing fail-closed ObserverDropped outcome.
                    if !self.observed.get() {
                        self.latch_fault(ProfileReleaseFault::ObserverDropped);
                    }
                    return;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        if self.observed.get() {
            return;
        }
        let Some(armed_at) = self.armed_at.get() else {
            return;
        };
        if self.post_exit_deadline.get().is_none() {
            if self.browser_exited() {
                let exited_at = Instant::now();
                self.post_exit_deadline.set(Some(exited_at + self.grace));
                #[cfg(all(feature = "media-acceptance", test))]
                media_acceptance::observe_grace_armed(
                    exited_at,
                    self.site,
                    exited_at.saturating_duration_since(armed_at),
                    self.grace,
                );
            } else if Instant::now() >= armed_at + self.hang_guard {
                // Alive past the kill switch: a liveness fact, not a release.
                self.latch_fault(ProfileReleaseFault::HangGuardExpired);
                return;
            }
        }
        if self
            .post_exit_deadline
            .get()
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.latch_fault(ProfileReleaseFault::GraceExpired);
        }
    }

    /// Apply one receipt decision to the existing Host/hello close owner. Every
    /// loop poll uses this path so a preterminal fault cannot leave Running or
    /// wait forever for a later user command. Probe callers retain plain `poll()`.
    fn poll_host_receipts(
        &self,
        views: &mut BTreeMap<u32, View>,
        stop: Option<&PersistentStopTransition>,
    ) -> bool {
        self.poll_host_receipts_with(|| {
            commit_profile_stop(stop);
            views.clear();
            self.arm();
        })
    }

    /// Keep the existing first-fault decision while each native owner performs
    /// its ordered stop reaction before arming this same release barrier.
    fn poll_host_receipts_with(&self, on_fault: impl FnOnce()) -> bool {
        self.poll();
        if self.fault().is_none() {
            return false;
        }
        if !self.abnormal_stop.defer(self.fault()) {
            on_fault();
        }
        true
    }

    /// The next instant the barrier must be re-judged: the post-exit grace
    /// once the handle is signaled, otherwise the shutdown hang guard.
    fn next_deadline(&self) -> Option<Instant> {
        self.post_exit_deadline.get().or_else(|| {
            self.armed_at
                .get()
                .map(|armed_at| armed_at + self.hang_guard)
        })
    }

    fn fault(&self) -> Option<ProfileReleaseFault> {
        self.fault.get()
    }

    /// The census shares the already-started post-exit grace. A normal receipt
    /// observed before terminal arming starts its release budget at that arming;
    /// an already-recorded process-exit deadline is never renewed.
    fn release_witness_deadline(&self) -> Result<Instant, WvError> {
        let armed = self.armed_at.get().ok_or_else(|| {
            profile_failure_with(
                ProfileErrorKind::LifecycleUnproven,
                "profile release was never armed",
            )
        })?;
        let deadline = if let Some(deadline) = self.post_exit_deadline.get() {
            deadline
        } else {
            self.normal_exit_observed_at
                .get()
                .unwrap_or(armed)
                .max(armed)
                .checked_add(self.grace)
                .ok_or_else(|| profile_failure(ProfileErrorKind::LifecycleUnproven))?
        };
        if Instant::now() >= deadline {
            return Err(profile_failure_with(
                ProfileErrorKind::LifecycleUnproven,
                "the existing post-exit grace expired before the host release witness completed",
            ));
        }
        Ok(deadline)
    }

    fn exit_ready(&self) -> bool {
        !self.binding.load().is_bound() || self.observed.get() || self.fault.get().is_some()
    }

    /// Schedules the loop's next wake: the post-exit grace once the handle is
    /// signaled, otherwise the shutdown hang guard. Before the process exits
    /// the exit event or the registered process wake end the wait earlier.
    fn schedule(&self, control_flow: &mut ControlFlow) {
        if self.observed.get() || self.fault.get().is_some() {
            return;
        }
        let Some(deadline) = self.next_deadline() else {
            return;
        };
        if !matches!(*control_flow, ControlFlow::WaitUntil(current) if current <= deadline) {
            *control_flow = ControlFlow::WaitUntil(deadline);
        }
    }
}

/// Pumps this thread until `release` observes the barrier or faults.
///
/// While the browser process is alive the wait wakes on a queued message, on
/// its handle, or at the shutdown hang guard. Once the handle is signaled and
/// the post-exit grace is armed, only messages or the remaining grace end a
/// wait: a signaled handle in the wait set would return at once and spin.
fn wait_for_browser_exit(release: &ProfileReleaseWait) -> Result<(), WvError> {
    release.arm();
    loop {
        release.poll();
        if let Some(fault) = release.fault() {
            return Err(profile_failure_with(
                ProfileErrorKind::LifecycleUnproven,
                fault.context(release.site),
            ));
        }
        if release.observed.get() {
            return Ok(());
        }
        let Some(deadline) = release.next_deadline() else {
            return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
        };
        let process = match release.post_exit_deadline.get() {
            None => release
                .process
                .borrow()
                .as_ref()
                .map(|process| [process.raw()]),
            Some(_) => None,
        };
        pump_message_or_handle(
            process.as_ref().map(<[HANDLE; 1]>::as_slice),
            milliseconds_until(deadline)?,
        )?;
    }
}

fn synchronize_profile_stop(
    stop: Option<&PersistentStopTransition>,
    profile: Option<&mut SelectedWindowsProfile>,
) -> Result<(), WvError> {
    if let Some(stop) = stop {
        stop.update_profile(profile)?;
    }
    Ok(())
}

fn ephemeral_scavenge_root(profile: Option<&SelectedWindowsProfile>) -> Option<PathBuf> {
    let profile = profile?;
    profile
        .plan
        .cleanup_on_release
        .then(|| profile.plan.local_app_data.clone())
}

fn scavenge_after_release(root: Option<PathBuf>) -> Result<(), WvError> {
    let Some(root) = root else {
        return Ok(());
    };
    thread::Builder::new()
        .name("keld-wv-profile-scavenge".to_owned())
        .spawn(move || {
            let _com = initialize_com_sta()?;
            scavenge_ephemeral_profiles(&root, PROFILE_LAUNCH_DEADLINE).map(|_| ())
        })
        .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))?
        .join()
        .map_err(|_| profile_failure(ProfileErrorKind::LifecycleUnproven))?
}

fn close_requested_view(
    views: &mut BTreeMap<u32, View>,
    window_id: tao::window::WindowId,
    stop: Option<&PersistentStopTransition>,
    release: &ProfileReleaseWait,
) -> bool {
    let closes_last = views.len() == 1 && views.values().any(|view| view.window.id() == window_id);
    if closes_last {
        commit_profile_stop(stop);
    }
    let mut unproved_close = false;
    views.retain(|_, view| {
        if view.window.id() != window_id {
            return true;
        }
        let retired = view.retire_on_ui();
        unproved_close |= !retired;
        !retired
    });
    if unproved_close {
        release.latch_fault(ProfileReleaseFault::ControllerCloseFailed);
    }
    views.is_empty()
}

fn event_loop_status(code: i32) -> Result<(), WvError> {
    if code == 0 {
        Ok(())
    } else {
        Err(WvError::EventLoop(format!(
            "event loop exited with status {code}"
        )))
    }
}

/// Forward standalone native facts and preserve its existing last-window stop rule.
fn standalone_window_event(
    views: &mut BTreeMap<u32, View>,
    event: &Event<'_, WindowsLoopEvent>,
    stop: Option<&PersistentStopTransition>,
    release: &ProfileReleaseWait,
) -> Option<bool> {
    let Event::WindowEvent {
        window_id, event, ..
    } = event
    else {
        return None;
    };
    if matches!(event, WindowEvent::CloseRequested) {
        // Drop only the addressed view; the standalone Windows path exits
        // after its last view closes, with the existing stop transition first.
        let exit_requested = close_requested_view(views, *window_id, stop, release);
        if exit_requested {
            release.arm();
        }
        Some(exit_requested)
    } else {
        // The existing owner drives controller bounds, movement and focus.
        for view in views.values() {
            if view.window.id() == *window_id {
                view.handle_host_window_event(event);
            }
        }
        None
    }
}

impl View {
    /// Retire this same native view; only actual releasable custody permits map removal.
    pub(super) fn retire_on_ui(&self) -> bool {
        if let Some(original) = &self.original
            && original.retire_before_close().is_err()
        {
            return false;
        }
        if !self.close_custody.close_on_ui() {
            return false;
        }
        if let Some(original) = &self.original {
            original.controller_closed_on_ui();
            return original.is_drained();
        }
        true
    }
}

impl Drop for View {
    fn drop(&mut self) {
        // The shared custodian closes on this UI thread before Window drops.
        if !self.close_custody.actual_closed() {
            let _ = self.retire_on_ui();
        }
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        t2_test_observation::native_release_step("view-drop.close-returned", None);
    }
}

/// The Windows [`WebEngine`] backend.
///
/// Owns the tao event loop until [`WebView2Engine::run_until_closed`] consumes
/// it. Uses tao `run_return` so the host can reap supervised children after the last
/// window closes (KEL-30 concurrent hello app-link).
pub struct WebView2Engine {
    /// Drop controllers/windows before environments and the event loop.
    views: BTreeMap<u32, View>,
    /// The existing attempt seal owns its actual builder/candidate. Native
    /// candidate fields precede environment/profile and the final COM count.
    view_build_attempt: startup_retirement::NativeViewBuild,
    /// Actual loop, map, wait and bridge owners retained on an unproved app return.
    retained_run: Option<AppRunCustody>,
    /// One environment per engine: every webview shares its profile directory
    /// and browser process (`learn.microsoft.com`, `WebView2` process model).
    environment: ICoreWebView2Environment,
    /// Successful loader preflight owned by this engine's launch generation.
    /// A subsequent engine may have a newer Evergreen version. Never reuse
    /// this as a claim about the browser DLL that was actually loaded.
    diagnostic_runtime_version: Option<String>,
    /// Retained validated directory handles and native exclusive lease.
    profile: Option<SelectedWindowsProfile>,
    browser_exit: Option<Receiver<BrowserExitReceipt>>,
    browser_exit_sender: Weak<Sender<BrowserExitReceipt>>,
    browser_exit_environment: Option<ICoreWebView2Environment5>,
    browser_exit_token: Option<i64>,
    browser_binding: Arc<BrowserBinding>,
    next_id: u32,
    pending_app_events: Option<Sender<AppWindowEvent>>,
    navigation_ready: Arc<AtomicBool>,
    navigation_failed: Arc<AtomicBool>,
    navigation_diagnostic: Arc<Mutex<FirstNavigationDiagnostic>>,
    app_window_created: bool,
    saved_permissions_reconciled: bool,
    #[cfg(feature = "profile-test-hooks")]
    barrier_grace_expiry: bool,
    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
    managed_test_control: Option<managed_test_control::TestControl>,
    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
    page_readback: Option<managed_test_control::PageReadback>,
    /// The loop hook owns no native resources; its managed binding is weak.
    activation_observer: Rc<ActivationObserver>,
    /// Present until the run loop starts; consumed by `run_until_closed`.
    event_loop: Option<EventLoop<WindowsLoopEvent>>,
    /// Last field: all owned COM interfaces and windows drop before this count.
    _com: ComSta,
}

impl fmt::Debug for WebView2Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebView2Engine")
            .field("views", &self.views.len())
            .field("running", &self.event_loop.is_none())
            .field("next_id", &self.next_id)
            .finish_non_exhaustive()
    }
}

impl WebView2Engine {
    /// Whether this backend implements managed window build/close/release.
    ///
    /// Core combines this native implementation fact with its actual borrowed
    /// release witness. The adapter never grants capability without that witness.
    #[must_use]
    pub const fn supports_managed_windows() -> bool {
        true
    }

    /// Creates the engine, its event loop, and the shared environment.
    ///
    /// Must be called on the process main thread: tao pumps the Win32 message
    /// loop, and `WebView2` objects are affine to the thread that created
    /// them.
    ///
    /// It may be called again on that thread after a previous engine's session
    /// ended, that is after [`WebView2Engine::run_app_until_quit`] or
    /// [`WebView2Engine::run_until_closed`] returned `Ok`. That engine wrote
    /// `idle` and released its profile lease behind the `BrowserProcessExited`
    /// barrier, dropped its event loop (whose proxies never outlive the run)
    /// and uninitialised its COM apartment, so the next engine re-acquires the
    /// same persistent profile, initialises a fresh apartment and builds a new
    /// event loop. An `Err` return may leave the profile record non-idle under
    /// this live process (a release fault skips the `idle` write); a later call
    /// in the same process then fails closed with
    /// [`ProfileErrorKind::ProfileInUse`] until a later launch's recovery
    /// quarantines and probes the profile. tao 0.35.3 imposes no once-per-process rule on
    /// `EventLoopBuilder::build`, only the main thread
    /// (`platform_impl/windows/event_loop.rs`); it parks one wait thread per
    /// built loop. The per-monitor DPI policy is a process fact and is accepted
    /// again. A host runs consecutive application sessions this way (KEL-53 §4
    /// "Profile handover", *Rollback and restore*; the §7 two-sessions cell).
    ///
    /// # Errors
    ///
    /// Returns [`WvError::WebView2RuntimeMissing`] when the Evergreen runtime
    /// is not installed, so callers fail with install guidance before a window
    /// ever appears.
    pub fn new(selection: WebProfileSelection) -> Result<Self, WvError> {
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        t2_test_observation::begin();
        let preflight_runtime_version = gh814_engine_preflight_version()?;
        let profile_root = known_local_app_data()?;
        let selected = prepare_profile_before_event_loop(&profile_root, selection);
        #[cfg(feature = "profile-test-root")]
        if let Err(error) = &selected {
            eprintln!("KELD_PROFILE_TEST_PREPARE_FAILED {error}");
        }
        let (com, profile) = selected?;
        #[cfg(feature = "profile-test-root")]
        println!(
            "KELD_PROFILE_TEST_PREPARED {}",
            profile.plan.user_data_dir.display()
        );
        let mut builder = EventLoopBuilder::<WindowsLoopEvent>::with_user_event();
        builder.with_dpi_aware(false);
        let event_loop = EngineEventLoop::build(&mut builder);
        let environment_result =
            create_environment_for_profile(&profile, preflight_runtime_version.as_deref());
        #[cfg(feature = "profile-test-root")]
        if let Err(error) = &environment_result {
            eprintln!("KELD_PROFILE_TEST_ENVIRONMENT_FAILED {error}");
        }
        let environment = environment_result?;
        #[cfg(feature = "profile-test-root")]
        println!("KELD_PROFILE_TEST_ENVIRONMENT_READY");
        let mut engine = Self::from_selected_environment(com, event_loop, environment, profile)?;
        engine.diagnostic_runtime_version = preflight_runtime_version;
        Ok(engine)
    }

    /// Creates the explicit owner-private profile used by unsigned dev hosts.
    ///
    /// # Errors
    ///
    /// Returns [`WvError::ProfileSelection`] when OS randomness or the
    /// owner-private Windows namespace cannot be established.
    pub fn new_dev_ephemeral() -> Result<Self, WvError> {
        let mut nonce = [0_u8; 32];
        getrandom::fill(&mut nonce)
            .map_err(|_| profile_failure(ProfileErrorKind::InvalidEphemeralNonce))?;
        let profile = crate::profile::EphemeralProfile::from_host_random(nonce)?;
        Self::new(WebProfileSelection::ephemeral_dev(profile))
    }

    /// Purges only the validated persistent identity's `WebView2` data while
    /// retaining its control marker, lease namespace, and lifecycle record.
    ///
    /// This is a packaging-owned primitive and must be called on the process
    /// main thread while the outer package lifecycle lock is held.
    ///
    /// # Errors
    ///
    /// Returns `KELD-WV-009` for an in-use, mismatched, redirected, non-idle,
    /// or incompletely recovered profile.
    pub fn purge_persistent_profile(identity: ProfileIdentity) -> Result<(), WvError> {
        // Threading: purge runs on its packaging process main thread and confines
        // any recovery probe COM objects to this STA.
        initialize_process_dpi_awareness()?;
        let _com = initialize_com_sta()?;
        purge_persistent_profile_at(&known_local_app_data()?, identity, true)
    }

    fn from_environment(
        com: ComSta,
        event_loop: EngineEventLoop,
        environment: ICoreWebView2Environment,
    ) -> Self {
        let EngineEventLoop {
            native: event_loop,
            observer: activation_observer,
        } = event_loop;
        Self {
            activation_observer,
            _com: com,
            event_loop: Some(event_loop),
            environment,
            diagnostic_runtime_version: None,
            profile: None,
            browser_exit: None,
            browser_exit_sender: Weak::new(),
            browser_exit_environment: None,
            browser_exit_token: None,
            browser_binding: Arc::new(BrowserBinding::new()),
            views: BTreeMap::new(),
            retained_run: None,
            next_id: 1,
            pending_app_events: None,
            navigation_ready: Arc::new(AtomicBool::new(false)),
            navigation_failed: Arc::new(AtomicBool::new(false)),
            navigation_diagnostic: Arc::new(Mutex::new(FirstNavigationDiagnostic::new())),
            app_window_created: false,
            view_build_attempt: startup_retirement::NativeViewBuild::not_attempted(),
            saved_permissions_reconciled: false,
            #[cfg(feature = "profile-test-hooks")]
            barrier_grace_expiry: false,
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            managed_test_control: None,
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            page_readback: None,
        }
    }

    fn from_selected_environment(
        com: ComSta,
        event_loop: EngineEventLoop,
        environment: ICoreWebView2Environment,
        profile: SelectedWindowsProfile,
    ) -> Result<Self, WvError> {
        #[cfg(feature = "profile-test-hooks")]
        let barrier_grace_expiry = barrier_grace_expiry_requested();
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        let managed_test_control = managed_test_control::TestControl::from_env(
            event_loop.native.create_proxy(),
            barrier_grace_expiry,
        )?;
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        let page_readback = managed_test_control::PageReadback::from_env()?;
        let browser_binding = Arc::new(BrowserBinding::new());
        let browser_exit = observe_profile_browser_exit(
            &environment,
            Arc::clone(&browser_binding),
            Some(event_loop.native.create_proxy()),
            ReleaseSite::Host,
        )?;
        let mut engine = Self::from_environment(com, event_loop, environment);
        engine.profile = Some(profile);
        #[cfg(feature = "profile-test-hooks")]
        {
            engine.barrier_grace_expiry = barrier_grace_expiry;
        }
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        {
            engine.managed_test_control = Some(managed_test_control);
            engine.page_readback = Some(page_readback);
        }
        engine.browser_exit = Some(browser_exit.receiver);
        engine.browser_exit_sender = browser_exit.sender;
        engine.browser_exit_environment = Some(browser_exit.environment);
        engine.browser_exit_token = Some(browser_exit.token);
        engine.browser_binding = browser_binding;
        // The verified environment and exit observer exist before Running is
        // durable. Zero-controller sessions must use the same stop/idle chain.
        engine.mark_profile_running()?;
        Ok(engine)
    }

    /// Runs the event loop until the user closes the last window, then
    /// returns so the caller can tear down host-owned app-link state.
    ///
    /// # Errors
    ///
    /// Returns [`WvError::EventLoop`] if the run loop was already started, or if
    /// tao reports a non-zero `run_return` status.
    pub fn run_until_closed(mut self) -> Result<(), WvError> {
        let Some(mut event_loop) = self.event_loop.take() else {
            return Err(WvError::EventLoop(String::from(
                "run loop already started; call run_until_closed once",
            )));
        };
        let scavenge_root = ephemeral_scavenge_root(self.profile.as_ref());
        let mut views = std::mem::take(&mut self.views);
        let browser_binding = Arc::clone(&self.browser_binding);
        let browser = remember_browser_process_id(&views, &browser_binding)?;
        let stop_transition = PersistentStopTransition::from_profile(self.profile.as_ref());
        let stop_in_loop = stop_transition.clone();
        let release = Rc::new(
            ProfileReleaseWait::new(
                self.browser_exit.take(),
                Arc::clone(&browser_binding),
                browser,
                ReleaseSite::Host,
            )
            .with_loop_wake(event_loop.create_proxy())?,
        );
        let release_in_loop = Rc::clone(&release);
        let mut exit_requested = false;
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        let mut page_readback = self.page_readback.take();
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        let page_readback_error = Rc::new(std::cell::RefCell::new(None));
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        let page_readback_error_in_loop = Rc::clone(&page_readback_error);
        let code = release.abnormal_stop.run(&mut event_loop, move |event, _, control_flow| {
            #[cfg(all(feature = "media-acceptance", test))]
            let native_probe_point = media_acceptance::host_window_probe::Point::capture(&event);
            *control_flow = ControlFlow::Wait;
            exit_requested |= release_in_loop.poll_host_receipts(&mut views, stop_in_loop.as_ref());
            if exit_requested && release_in_loop.exit_ready() {
                *control_flow = ControlFlow::Exit;
                return;
            }
            if let Some(closed) = standalone_window_event(
                &mut views, &event, stop_in_loop.as_ref(), &release_in_loop,
            ) {
                exit_requested = closed;
            }
            #[cfg(all(feature = "media-acceptance", test))]
            if !exit_requested {
                media_acceptance::host_window_probe::after_dispatch(
                    native_probe_point,
                    &views,
                    control_flow,
                );
            }
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            if let Some(readback) = page_readback.as_mut()
                && let Err(error) = readback.tick(Instant::now(),
                    views.iter().map(|(id, view)| (WebviewId(*id), &view.webview)))
            {
                *page_readback_error_in_loop.borrow_mut() = Some(error);
                commit_profile_stop(stop_in_loop.as_ref());
                views.clear();
                release_in_loop.arm();
                exit_requested = true;
            }
            exit_requested |= release_in_loop.poll_host_receipts(&mut views, stop_in_loop.as_ref());
            if exit_requested && release_in_loop.exit_ready() {
                *control_flow = ControlFlow::Exit;
            } else {
                release_in_loop.schedule(control_flow);
                #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
                if let Some(deadline) = page_readback.as_ref()
                    .and_then(managed_test_control::PageReadback::next_deadline)
                    && !matches!(*control_flow, ControlFlow::WaitUntil(current) if current <= deadline)
                {
                    *control_flow = ControlFlow::WaitUntil(deadline);
                    t2_test_observation::page_scheduled(deadline);
                }
            }
        });
        #[cfg(all(feature = "media-acceptance", test))]
        media_acceptance::observe_com_phase("event-loop-exited");
        if let Some(fault) = release.fault() {
            return Err(profile_failure_with(
                ProfileErrorKind::LifecycleUnproven,
                fault.context(release.site),
            ));
        }
        synchronize_profile_stop(stop_transition.as_ref(), self.profile.as_mut())?;
        release.retire_loop_wait()?;
        #[cfg(all(feature = "media-acceptance", test))]
        media_acceptance::observe_com_phase("stop-synchronized");
        self.finish_profile_release(release.observed.get())?;
        #[cfg(all(feature = "media-acceptance", test))]
        media_acceptance::observe_com_phase("profile-release-complete");
        scavenge_after_release(scavenge_root)?;
        #[cfg(all(feature = "media-acceptance", test))]
        media_acceptance::observe_com_phase("profile-scavenge-complete");
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        if let Some(error) = page_readback_error.borrow_mut().take() {
            return Err(error);
        }
        event_loop_status(code)
    }

    fn finish_profile_release(&mut self, release_observed: bool) -> Result<(), WvError> {
        // The standalone hello/media loop has no Host/Core session Job.
        self.finish_profile_release_with(release_observed, || Ok(()))
    }

    fn finish_profile_release_with(
        &mut self,
        release_observed: bool,
        witness: impl FnOnce() -> Result<(), WvError>,
    ) -> Result<(), WvError> {
        let expected_pid = self.browser_binding.load().pid;
        if expected_pid != 0 && !release_observed {
            return Err(profile_failure(ProfileErrorKind::LifecycleUnproven));
        }
        // No observer removal, profile take, Idle write, or deletion precedes
        // the Host's retained non-family census. Error preserves Stopping.
        witness()?;
        if let (Some(environment), Some(token)) = (
            self.browser_exit_environment.as_ref(),
            self.browser_exit_token,
        ) {
            remove_browser_exit_observer(environment, token)?;
            self.browser_exit_token = None;
        }
        let Some(profile) = self.profile.take() else {
            return Ok(());
        };
        if !profile.plan.cleanup_on_release {
            let record = profile
                .lifecycle
                .ok_or_else(|| profile_failure(ProfileErrorKind::LifecycleUnproven))?;
            let idle = record.advance(ProfileLifecyclePhase::Idle)?;
            replace_lifecycle(&profile.plan, idle)?;
            return Ok(());
        }
        delete_ephemeral_profile(profile)
    }

    fn mark_profile_running(&mut self) -> Result<(), WvError> {
        let Some(profile) = self.profile.as_mut() else {
            return Ok(());
        };
        let Some(record) = profile.lifecycle else {
            return Ok(());
        };
        if record.phase() == ProfileLifecyclePhase::Running {
            return Ok(());
        }
        let running = record.advance(ProfileLifecyclePhase::Running)?;
        replace_lifecycle(&profile.plan, running)?;
        profile.lifecycle = Some(running);
        Ok(())
    }

    /// Creates the initial app window and emits live navigation readiness.
    ///
    /// # Errors
    ///
    /// Returns [`WvError`] when the window, `WebView2` controller, guarded
    /// permission hook, navigation callback, or initial navigation fails.
    pub fn create_app(
        &mut self,
        spec: &WebviewSpec,
        events: Sender<AppWindowEvent>,
    ) -> Result<WebviewId, WvError> {
        self.creation_event_loop()?;
        if !app_window_slot_available(
            self.app_window_created,
            self.pending_app_events.is_some(),
            !self.views.is_empty(),
        ) {
            return Err(WvError::EventLoop(String::from(
                "the v0 app window was already created or is pending",
            )));
        }
        self.navigation_ready.store(false, Ordering::Release);
        self.navigation_failed.store(false, Ordering::Release);
        *self
            .navigation_diagnostic
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = FirstNavigationDiagnostic::new();
        self.pending_app_events = Some(events);
        let result = self.create(spec);
        self.pending_app_events = None;
        if result.is_ok() {
            self.app_window_created = true;
        }
        result
    }

    /// Runs the Windows UI loop until Quit or a fatal app-session command.
    ///
    /// Commands cross tao's [`EventLoopProxy`], so I/O threads never mutate
    /// the HWND or `WebView2` controller directly. Closing the last window emits
    /// [`AppWindowEvent::LastWindowClosed`] and waits for the app's Quit.
    /// On any unproved failure the borrowed engine retains the actual native run;
    /// callers must retain it through fatal process exit, without starting a new session.
    /// `on_loop_entry` runs once after loop setup succeeded, before the first turn:
    /// the host arms its external Init watch there. A
    /// [`AppReadyTrigger::HostInitialized`] boot then emits
    /// [`AppWindowEvent::HostInitialized`] from the loop's actual first Init turn.
    /// `release_witness` is mandatory for every application session. Core supplies
    /// its retained host-death Job census after this loop ends and before Idle or
    /// deletion. It receives the remaining absolute post-exit deadline; errors are
    /// diagnosed and returned as `KELD-WV-009`. The standalone hello loop differs.
    ///
    /// # Errors
    ///
    /// Returns [`WvError::Navigate`] when initial navigation fails or exceeds
    /// its deadline, and [`WvError::EventLoop`] for duplicate run, fatal
    /// session command, or a non-zero tao exit.
    pub fn run_app_until_quit<E: fmt::Display>(
        &mut self,
        commands: Receiver<AppWindowCommand>,
        events: Sender<AppWindowEvent>,
        ready_trigger: AppReadyTrigger,
        on_loop_entry: impl FnOnce(),
        release_witness: impl FnOnce(Instant) -> Result<(), E>,
    ) -> Result<(), WvError> {
        let mut retains_main_custody = false;
        self.run_app_until_quit_inner(
            commands,
            events,
            ready_trigger,
            (&mut retains_main_custody, on_loop_entry),
            release_witness,
            None,
            None,
        )
    }

    /// Run the same managed loop with Core's guarded native dialog owner.
    /// The startup flag reports retained native custody on return; Core must move
    /// this actual engine and its session owners before any cleanup or join.
    ///
    /// # Errors
    ///
    /// Reports the same lifecycle/release failures as `run_app_until_quit`, plus
    /// a failure from the existing Core dialog custody driver.
    pub fn run_app_until_quit_with_dialog<E: fmt::Display>(
        &mut self,
        commands: Receiver<AppWindowCommand>,
        events: Sender<AppWindowEvent>,
        ready_trigger: AppReadyTrigger,
        startup: (&mut bool, impl FnOnce()),
        release_witness: impl FnOnce(Instant) -> Result<(), E>,
        drive: &mut WindowsDialogDriver<'_>,
    ) -> Result<(), WvError> {
        self.run_app_until_quit_inner(
            commands,
            events,
            ready_trigger,
            startup,
            release_witness,
            Some(drive),
            None,
        )
    }

    /// Run the same Windows loop with its actual Core renderer endpoint.
    /// The endpoint is taken only after the retained `AppRun` owner exists.
    /// Poll is nonblocking; Drain returns Core's one original absolute deadline
    /// after actual protocol/source drainage, outside every native/UI guard.
    ///
    /// # Errors
    ///
    /// Preserves the actual engine and endpoint on any unproved native,
    /// dispatcher, delivery, or final drain failure.
    #[allow(
        clippy::too_many_arguments,
        reason = "the renderer entry adds Core's endpoint and service beside the dialog driver"
    )]
    pub fn run_app_until_quit_with_renderer<E: fmt::Display>(
        &mut self,
        commands: Receiver<AppWindowCommand>,
        events: Sender<AppWindowEvent>,
        ready_trigger: AppReadyTrigger,
        startup: (&mut bool, impl FnOnce()),
        release_witness: impl FnOnce(Instant) -> Result<(), E>,
        drive: &mut WindowsDialogDriver<'_>,
        endpoint: &mut Option<RendererBridgeEndpoint>,
        service: &mut RendererBridgeService<'_>,
    ) -> Result<(), WvError> {
        self.run_app_until_quit_inner(
            commands,
            events,
            ready_trigger,
            startup,
            release_witness,
            Some(drive),
            Some((endpoint, service)),
        )
    }

    #[allow(
        clippy::too_many_lines,
        clippy::too_many_arguments,
        reason = "native custody and terminal ordering share this UI-loop owner"
    )]
    fn run_app_until_quit_inner<E: fmt::Display>(
        &mut self,
        commands: Receiver<AppWindowCommand>,
        events: Sender<AppWindowEvent>,
        ready_trigger: AppReadyTrigger,
        startup: (&mut bool, impl FnOnce()),
        release_witness: impl FnOnce(Instant) -> Result<(), E>,
        mut dialog_drive: Option<&mut WindowsDialogDriver<'_>>,
        mut renderer: Option<(
            &mut Option<RendererBridgeEndpoint>,
            &mut RendererBridgeService<'_>,
        )>,
    ) -> Result<(), WvError> {
        let (retains_main_custody, on_loop_entry) = startup;
        *retains_main_custody = self.retained_run.is_some();
        let Some(event_loop) = self.event_loop.take() else {
            return Err(WvError::EventLoop(String::from(
                "run loop already started; call run_app_until_quit once",
            )));
        };
        // The actual owners live outside the unwind barrier from the first
        // setup step. A failed return never grants event-loop restart authority.
        let mut run = AppRunCustody::new(event_loop);
        *retains_main_custody = true;
        if let Some((endpoint, _)) = renderer.as_mut() {
            run.renderer_endpoint = endpoint.take();
        }
        let mut renderer_service = renderer.map(|(_, service)| service);
        let stop_bridge = Arc::new(AtomicBool::new(false));
        let terminal_intent = Arc::new(AtomicBool::new(false));
        run.bridge = Some(AppWakeBridge::prepare(
            commands,
            run.renderer_endpoint
                .as_mut()
                .and_then(|endpoint| endpoint.outcomes.take()),
            Arc::clone(&stop_bridge),
            Arc::clone(&terminal_intent),
        ));
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let scavenge_root = ephemeral_scavenge_root(self.profile.as_ref());
            let proxy = run.event_loop.create_proxy();
            let renderer_endpoint = run.renderer_endpoint.as_ref().map(|endpoint| {
                RendererBridgeEndpoint::shared_view(
                    endpoint.requests.clone(),
                    endpoint.admitted_channel,
                )
            });
            let has_renderer = run.renderer_endpoint.is_some();
            if has_renderer != renderer_service.is_some() {
                return Err(WvError::EventLoop(String::from(
                    "renderer endpoint and actual Core service owner must be present together",
                )));
            }
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            if let Some(hold) = self
                .managed_test_control
                .as_ref()
                .and_then(managed_test_control::TestControl::outcome_hold)
            {
                run.bridge
                    .as_mut()
                    .ok_or_else(|| {
                        WvError::EventLoop(String::from(
                            "application wake owner disappeared before test control attachment",
                        ))
                    })?
                    .install_outcome_hold(hold)?;
            }
            run.bridge
                .as_mut()
                .ok_or_else(|| {
                    WvError::EventLoop(String::from(
                        "application wake owner disappeared before start",
                    ))
                })?
                .start(proxy.clone())?;
            let fatal = Arc::new(AtomicBool::new(false));
            let fatal_in_loop = Arc::clone(&fatal);
            let refused_registry_command = Arc::new(AtomicBool::new(false));
            let refused_in_loop = Arc::clone(&refused_registry_command);
            let navigation_timed_out = Arc::new(AtomicBool::new(false));
            let navigation_timed_out_in_loop = Arc::clone(&navigation_timed_out);
            let navigation_ready = Arc::clone(&self.navigation_ready);
            let navigation_failed = Arc::clone(&self.navigation_failed);
            let navigation_deadline = Instant::now() + crate::INITIAL_NAVIGATION_DEADLINE;
            self.navigation_diagnostic
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .loop_setup_started();
            let navigation_diagnostic = Arc::clone(&self.navigation_diagnostic);
            let terminal_intent_in_loop = Arc::clone(&terminal_intent);
            let facade = ready_trigger == AppReadyTrigger::HostInitialized;
            let views = &mut self.views;
            let browser = remember_browser_process_id(views, &self.browser_binding)?;
            let stop_transition = PersistentStopTransition::from_profile(self.profile.as_ref());
            let stop_in_loop = stop_transition.clone();
            let release = ProfileReleaseWait::new(
                self.browser_exit.take(),
                Arc::clone(&self.browser_binding),
                browser,
                ReleaseSite::Host,
            );
            #[cfg(feature = "profile-test-hooks")]
            let release = if self.barrier_grace_expiry {
                release.withholding_release_event(TEST_BARRIER_GRACE_EXPIRY_GRACE)
            } else {
                release
            };
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            let release =
                if self.managed_test_control.as_ref().is_some_and(
                    managed_test_control::TestControl::withholds_later_generation_receipts,
                ) {
                    release.withholding_later_generation_receipt(TEST_BARRIER_GRACE_EXPIRY_GRACE)
                } else {
                    release
                };
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            let release = match self
                .managed_test_control
                .as_ref()
                .and_then(managed_test_control::TestControl::hang_guard)
            {
                Some(hang_guard) => release.with_test_hang_guard(hang_guard),
                None => release,
            };
            run.release = Some(Rc::new(release));
            let release = run.release.as_ref().ok_or_else(|| {
                WvError::EventLoop(String::from("the app release owner is unavailable"))
            })?;
            release.install_loop_wake(proxy.clone())?;
            let release_in_loop = Rc::clone(release);
            let mut native_build = self.view_build_attempt.take_ready_builder(
                &self.environment,
                self.next_id,
                self.saved_permissions_reconciled,
            )?;
            native_build
                .diagnostic_runtime_version
                .clone_from(&self.diagnostic_runtime_version);
            run.managed = Some(managed_owner::ManagedWindowsOwner::new(
                managed_app::ManagedWindows::new(
                    native_build,
                    events.clone(),
                    proxy.clone(),
                    Rc::clone(&self.activation_observer),
                    std::sync::Weak::clone(&self.browser_exit_sender),
                    renderer_endpoint,
                    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
                    self.managed_test_control.take(),
                ),
            ));
            let managed = run.managed.as_mut().ok_or_else(|| {
                WvError::EventLoop(String::from("the managed map owner is unavailable"))
            })?;
            if facade {
                self.activation_observer
                    .attach(managed.shared(), release, proxy)?;
            }
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            let page_readback = &mut self.page_readback;
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            let mut terminal_has_run = false;
            let mut exit_requested = false;
            let mut first_loop_turn = true;
            let mut host_init_emitted = false;
            on_loop_entry();
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            if facade && std::env::var_os(TEST_STALL_BEFORE_INIT_ENV).is_some() {
                loop {
                    std::thread::park();
                }
            }
            let bridge = run.bridge.as_mut().ok_or_else(|| {
                WvError::EventLoop(String::from("application wake owner is unavailable"))
            })?;
            let current_delivery = &mut run.current_delivery;
            let renderer_deadline = &mut run.renderer_deadline;
            let code = release.abnormal_stop.run(&mut run.event_loop, move |event, target, control_flow| {
            // Tao still delivers buffered/tail events after a sticky Exit.
            // A fatal committed exit must not service the retained owner again;
            // fatal paths still draining without Exit keep their existing turns.
            if fatal_in_loop.load(Ordering::Acquire)
                && matches!(*control_flow, ControlFlow::ExitWithCode(_))
            {
                return;
            }
            // Unit wakes carry no selector. Every existing turn observes the
            // same retained source so a busy/occupied delivery cannot lose work.
            let progress = (|| {
                bridge.poll_failure()?;
                if let Some(service) = renderer_service.as_deref_mut() {
                    app_wake_bridge::service::poll(service(RendererBridgeServiceTurn::Poll)?)?;
                }
                bridge.take_delivery(current_delivery)?;
                Ok::<(), WvError>(())
            })();
            if let Err(error) = progress {
                eprintln!("KELD_WV_ENDPOINT_FAILED {error}");
                fatal_in_loop.store(true, Ordering::Release);
                terminal_intent_in_loop.store(true, Ordering::Release);
                *control_flow = ControlFlow::Exit;
                return;
            }
            let mut native_exit_ready = false;
            if matches!(&event, Event::MainEventsCleared)
                && let Some(drive) = dialog_drive.as_deref_mut()
            {
                // Clone the authentic W2 lease while borrowed, then RELEASE the
                // map borrow before Core can enter a synchronous native dialog.
                // MainEventsCleared follows the originating WebView2 callback.
                let result = drive(
                    &mut |view| managed.shared().try_borrow().ok()
                        .and_then(|windows| windows.as_ref().and_then(|windows| windows.dialog_parent(view))),
                    Arc::clone(&terminal_intent_in_loop),
                );
                if let Err(error) = result {
                    eprintln!("KELD-NATIVE-016: dialog UI driver failed: {error}");
                    fatal_in_loop.store(true, Ordering::Release);
                    terminal_intent_in_loop.store(true, Ordering::Release);
                }
            }
            // Stage the exact map in its existing run owner before native
            // entry. Reentry sees unavailable; no RefCell borrow spans the turn.
            let turn = managed.native_turn(|managed| {
            #[cfg(all(feature = "media-acceptance", test))]
            let native_probe_point = media_acceptance::host_window_probe::Point::capture(&event);
            if first_loop_turn {
                first_loop_turn = false;
                navigation_diagnostic.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .first_loop_turn();
            }
            if facade && first_host_init_turn(&event, &mut host_init_emitted)
                && !managed.desktop_first_init(|| exit_requested
                    || terminal_intent_in_loop.load(Ordering::Acquire)
                    || release_in_loop.fault().is_some())
            {
                fatal_in_loop.store(true, Ordering::Release);
                stop_app_views(views, managed, stop_in_loop.as_ref(),
                    &release_in_loop, &fatal_in_loop);
                exit_requested = true;
            }

            // Failure-first release owner remains authoritative. A normal
            // receipt never conceals an abnormal receipt arriving behind it.
            if poll_app_receipts(views, managed, stop_in_loop.as_ref(),
                &release_in_loop, &fatal_in_loop)
            {
                exit_requested = true;
            }
            if release_in_loop.abnormal_stop.returning() {
                managed.fence_abnormal_event(
                    Some(&event), retained_command(current_delivery.as_ref()), &fatal_in_loop,
                    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
                    &mut terminal_has_run,
                );
                *control_flow = ControlFlow::Exit;
                return Ok(());
            }
            if let Err(error) = managed.publish_retired() {
                eprintln!("KELD_WV_NATIVE_OWNER_FAILED {error}");
                fatal_in_loop.store(true, Ordering::Release);
                stop_app_views(views, managed, stop_in_loop.as_ref(),
                    &release_in_loop, &fatal_in_loop);
                exit_requested = true;
            }
            // U7 consumes on a later callback through the real staging owner.
            // It cannot publish until a subsequent callback's top.
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            managed.consume_deferred_destroyed();
            managed.expire(&release_in_loop, Instant::now());
            if poll_app_receipts(views, managed, stop_in_loop.as_ref(),
                &release_in_loop, &fatal_in_loop)
            {
                exit_requested = true;
            }
            if release_in_loop.abnormal_stop.returning() {
                managed.fence_abnormal_event(
                    Some(&event), retained_command(current_delivery.as_ref()), &fatal_in_loop,
                    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
                    &mut terminal_has_run,
                );
                *control_flow = ControlFlow::Exit;
                return Ok(());
            }
            // A real fault ends pumping into the retained fatal Host path.
            // This is refusal, never native drain, observer or profile credit.
            if release_in_loop.fault().is_some() {
                *control_flow = ControlFlow::Exit;
                return Ok(());
            }
            let terminal = exit_requested || terminal_intent_in_loop.load(Ordering::Acquire);
            let initial_renderer = crate::engine::initial_renderer_pending(facade, exit_requested);
            if navigation_failed.load(Ordering::Acquire) && initial_renderer {
                stop_app_views(views, managed, stop_in_loop.as_ref(),
                    &release_in_loop, &fatal_in_loop);
                exit_requested = true;
            }
            *control_flow = ControlFlow::Wait;
            if initial_renderer && !navigation_ready.load(Ordering::Acquire) && !views.is_empty() {
                if crate::navigation_deadline_expired(
                    false, true, terminal, Instant::now(), navigation_deadline,
                ) {
                    navigation_diagnostic.lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .deadline_elapsed();
                    navigation_timed_out_in_loop.store(true, Ordering::Release);
                    stop_app_views(views, managed, stop_in_loop.as_ref(),
                        &release_in_loop, &fatal_in_loop);
                    exit_requested = true;
                } else if !exit_requested {
                    *control_flow = ControlFlow::WaitUntil(navigation_deadline);
                }
            }
            let ending = exit_requested || terminal_intent_in_loop.load(Ordering::Acquire)
                || release_in_loop.fault().is_some();
            // The actual AppRun slot remains attached until this already
            // admitted managed turn consumes its command or bridge outcome.
            let delivery_result = match current_delivery.as_mut() {
                Some(AppWakeDelivery::Command(pending)) if matches!(
                    pending.as_ref(), Some(AppWindowCommand::Quit | AppWindowCommand::Fatal)
                ) => {
                    let command = pending.take().ok_or_else(|| WvError::EventLoop(String::from(
                        "retained terminal command disappeared"
                    )))?;
                    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
                    let terminal_name =
                        if matches!(command, AppWindowCommand::Quit) { "Quit" } else { "Fatal" };
                    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
                    let was_armed = release_in_loop.armed_at.get().is_some();
                    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
                    {
                        terminal_has_run = true;
                        t2_test_observation::terminal(terminal_name);
                    }
                    if matches!(command, AppWindowCommand::Fatal) {
                        fatal_in_loop.store(true, Ordering::Release);
                    }
                    stop_app_views(views, managed, stop_in_loop.as_ref(),
                        &release_in_loop, &fatal_in_loop);
                    // Read the real barrier transition: dequeuing Quit alone
                    // cannot claim that its release barrier was armed.
                    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
                    t2_test_observation::terminal_arming(
                        terminal_name, was_armed, release_in_loop.armed_at.get().is_some(),
                    );
                    exit_requested = true;
                    Ok(())
                }
                Some(AppWakeDelivery::Command(pending)) => {
                    if facade {
                        managed.command_retained(pending, target, &release_in_loop,
                            exit_requested || release_in_loop.fault().is_some(),
                            terminal_intent_in_loop.load(Ordering::Acquire))
                    } else {
                        // Renderer boots have no registry admission. Retain the
                        // refused actual command in AppRun on this fatal path.
                        refused_in_loop.store(true, Ordering::Release);
                        stop_app_views(views, managed, stop_in_loop.as_ref(),
                            &release_in_loop, &fatal_in_loop);
                        exit_requested = true;
                        Err(WvError::EventLoop(String::from("registry command has no facade owner")))
                    }
                }
                Some(AppWakeDelivery::Renderer(pending)) => {
                    managed.deliver_renderer_outcome(pending).map(|_| ())
                }
                None => Ok(()),
            };
            if matches!(current_delivery.as_ref(),
                Some(AppWakeDelivery::Command(None) | AppWakeDelivery::Renderer(None)))
            {
                *current_delivery = None;
            }
            // Never retry a command/outcome after a possibly accepted error.
            delivery_result?;
            let operation = match event {
                Event::UserEvent(WindowsLoopEvent::DeferredBuildWake) => {
                    managed.deferred_wake(target, &release_in_loop, ending)
                }
                Event::UserEvent(WindowsLoopEvent::ControllerFocus(id)) => {
                    managed.controller_focus(id)
                }
                Event::WindowEvent { window_id, event: ref native_event, .. } if facade => {
                    managed.window_event(window_id, native_event).and_then(|()| {
                        if !exit_requested
                            && !terminal_intent_in_loop.load(Ordering::Acquire)
                            && release_in_loop.fault().is_none()
                            && matches!(native_event,
                            WindowEvent::ScaleFactorChanged { .. } | WindowEvent::ThemeChanged(_))
                        {
                            managed.refresh_desktop()
                        } else {
                            Ok(())
                        }
                    })
                }
                Event::WindowEvent {
                    window_id, event: WindowEvent::CloseRequested, ..
                } => {
                    if close_requested_view(views, window_id, stop_in_loop.as_ref(), &release_in_loop) {
                        release_in_loop.arm();
                        let _ = events.send(AppWindowEvent::LastWindowClosed);
                    }
                    Ok(())
                }
                Event::WindowEvent { window_id, event: ref native_event, .. } => {
                    for view in views.values() {
                        if view.window.id() == window_id {
                            view.handle_host_window_event(native_event);
                        }
                    }
                    Ok(())
                }
                _ => Ok(()),
            };
            if let Err(error) = operation {
                eprintln!("KELD_WV_NATIVE_OWNER_FAILED {error}");
                fatal_in_loop.store(true, Ordering::Release);
                stop_app_views(views, managed, stop_in_loop.as_ref(),
                    &release_in_loop, &fatal_in_loop);
                exit_requested = true;
            }
            if release_in_loop.abnormal_stop.defer(release_in_loop.fault()) {
                managed.fence_abnormal_event(
                    None, None, &fatal_in_loop,
                    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
                    &mut terminal_has_run,
                );
                exit_requested = true;
                *control_flow = ControlFlow::Exit;
                return Ok(());
            }
            #[cfg(all(feature = "media-acceptance", test))]
            if !exit_requested {
                media_acceptance::host_window_probe::after_dispatch(
                    native_probe_point, views, control_flow,
                );
            }
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            if let Some(readback) = page_readback.as_mut()
                && let Err(error) = readback.tick(Instant::now(),
                    views.iter().map(|(id, view)| (WebviewId(*id), &view.webview))
                        .chain(managed.live_webviews()))
            {
                eprintln!("KELD_WV_PAGE_READBACK_FAILED {error}");
                fatal_in_loop.store(true, Ordering::Release);
                stop_app_views(views, managed, stop_in_loop.as_ref(),
                    &release_in_loop, &fatal_in_loop);
                exit_requested = true;
            }
            if poll_app_receipts(views, managed, stop_in_loop.as_ref(),
                &release_in_loop, &fatal_in_loop)
            {
                exit_requested = true;
            }
            if release_in_loop.abnormal_stop.returning() {
                managed.fence_abnormal_event(
                    None, None, &fatal_in_loop,
                    #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
                    &mut terminal_has_run,
                );
                *control_flow = ControlFlow::Exit;
                return Ok(());
            }
            // A real fault ends pumping into the retained fatal Host path.
            // This is refusal, never native drain, observer or profile credit.
            if release_in_loop.fault().is_some() {
                *control_flow = ControlFlow::Exit;
                return Ok(());
            }
            managed.drive_original(
                &release_in_loop,
                exit_requested || terminal_intent_in_loop.load(Ordering::Acquire),
            )?;
            if managed.exit_ready(exit_requested, release_in_loop.exit_ready()) {
                if current_delivery.is_some() {
                    return Err(WvError::EventLoop(String::from(
                        "native views drained while an actual renderer delivery remains retained"
                    )));
                }
                native_exit_ready = true;
            } else {
                release_in_loop.schedule(control_flow);
                managed.schedule(control_flow,
                    exit_requested || terminal_intent_in_loop.load(Ordering::Acquire)
                        || release_in_loop.fault().is_some());
                #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
                if let Some(deadline) = page_readback.as_ref()
                    .and_then(managed_test_control::PageReadback::next_deadline)
                    && !matches!(*control_flow, ControlFlow::WaitUntil(current) if current <= deadline)
                {
                    *control_flow = ControlFlow::WaitUntil(deadline);
                    t2_test_observation::page_scheduled(deadline);
                }
            }
            // U7's independent wake is posted once, after the actual exit
            // decision, and never consumes/publishes in this callback.
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            if let Err(error) = managed.post_deferred_destroyed(
                terminal_has_run,
                release_in_loop.fault().is_some() || release_in_loop.exit_ready(),
            ) {
                eprintln!("KELD_WV_DEFERRED_DESTROYED_FAILED {error}");
                fatal_in_loop.store(true, Ordering::Release);
                stop_app_views(views, managed, stop_in_loop.as_ref(),
                    &release_in_loop, &fatal_in_loop);
                exit_requested = true;
            }
                Ok(())
            });
            if let Err(error) = turn {
                eprintln!("KELD_WV_NATIVE_OWNER_FAILED {error}");
                fatal_in_loop.store(true, Ordering::Release);
                terminal_intent_in_loop.store(true, Ordering::Release);
                *control_flow = ControlFlow::Exit;
                return;
            }
            // No managed/native/RefCell guard crosses Core service or a worker
            // observation. Its health cadence is the existing 100 ms poll.
            if native_exit_ready {
                let drained = (|| {
                    if has_renderer {
                        if renderer_deadline.is_none() {
                            let service = renderer_service.as_deref_mut().ok_or_else(|| WvError::EventLoop(String::from("renderer drain service is unavailable")))?;
                            app_wake_bridge::service::drain(
                                renderer_deadline, service(RendererBridgeServiceTurn::Drain)?, Instant::now(),
                            )?;
                        }
                        app_wake_bridge::service::check(*renderer_deadline, Instant::now())?;
                        bridge.request_stop();
                        bridge.poll_failure()?;
                        if bridge.try_finish()? { *control_flow = ControlFlow::Exit; }
                    } else {
                        *control_flow = ControlFlow::Exit;
                    }
                    Ok::<(), WvError>(())
                })();
                if let Err(error) = drained {
                    eprintln!("KELD_WV_ENDPOINT_DRAIN_FAILED {error}");
                    fatal_in_loop.store(true, Ordering::Release);
                    terminal_intent_in_loop.store(true, Ordering::Release);
                    *control_flow = ControlFlow::Exit;
                    return;
                }
            }
            if !matches!(*control_flow, ControlFlow::Exit)
                && let Some(deadline) = bridge.next_failure_observation()
                && !matches!(*control_flow, ControlFlow::WaitUntil(existing) if existing <= deadline)
            {
                *control_flow = ControlFlow::WaitUntil(deadline);
            }
        });
            #[cfg(all(feature = "media-acceptance", test))]
            eprintln!("KELD_ADOPTED_CLOSE_DIAG phase=app-loop-return code={code}");
            // Re-enter the SAME retained managed owner for the actual singleton
            // retire/drain Result. No cached bool supplies this release condition.
            if let Some(managed) = run.managed.as_mut() {
                managed.native_turn(|managed| managed.finish_original_resources())?;
            }
            // Exit and a wake are not native drain receipts. Check the actual map
            // after the closure has returned, before joining any producer.
            if !self.views.is_empty() || !run.managed_drained() {
                return Err(profile_failure_with(
                    ProfileErrorKind::LifecycleUnproven,
                    // Retention remains mandatory, but it must not hide the
                    // first fault already recorded by the same release owner.
                    release.fault().map_or(
                        "native application resources remain owned after the loop; retain the engine",
                        |fault| fault.context(release.site),
                    ),
                ));
            }
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            t2_test_observation::loop_ended(release.armed_at.get().is_some());
            if let Some(fault) = release.fault() {
                #[cfg(all(feature = "media-acceptance", test))]
                eprintln!("KELD_ADOPTED_CLOSE_DIAG phase=app-fault-return fault={fault:?}");
                return Err(profile_failure_with(
                    ProfileErrorKind::LifecycleUnproven,
                    fault.context(release.site),
                ));
            }
            if run.renderer_endpoint.is_some() {
                app_wake_bridge::service::check(run.renderer_deadline, Instant::now())?;
                if run.current_delivery.is_some()
                    || !run
                        .bridge
                        .as_mut()
                        .ok_or_else(|| {
                            WvError::EventLoop(String::from(
                                "application wake owner is absent at release",
                            ))
                        })?
                        .try_finish()?
                {
                    return Err(WvError::EventLoop(String::from(
                        "renderer endpoint custody is not drained",
                    )));
                }
            } else if let Some(bridge) = run.bridge.as_mut() {
                bridge.finish_without_renderer()?;
            }
            run.stop_command_admission();
            synchronize_profile_stop(stop_transition.as_ref(), self.profile.as_mut())?;
            release.retire_loop_wait()?;
            let app_result = if refused_registry_command.load(Ordering::Acquire) {
                Err(WvError::EventLoop(String::from(
                    "Core queued a registry-window command on a renderer boot; refuse it before the UI queue",
                )))
            } else {
                finish_app_run_flags(self, &navigation_timed_out, &fatal, code)
            };
            self.finish_app_profile_release(release, release_witness)?;
            scavenge_after_release(scavenge_root)?;
            // Only proved native wait, Host witness and profile completion allow
            // the actual producer owner to join and leave this retained run.
            drop(run.bridge.take());
            #[cfg(all(feature = "media-acceptance", test))]
            eprintln!("KELD_ADOPTED_CLOSE_DIAG phase=app-bridge-retired");
            *retains_main_custody = false;
            app_result
        }));
        if *retains_main_custody {
            // Stop command admission without joining or dropping actual owners.
            // Core transfers this same engine to its existing fatal Host payload.
            run.stop_command_admission();
            self.retained_run = Some(run);
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            if t2_test_observation::enabled() {
                eprintln!(
                    "KELD_T2_MAIN_CUSTODY retained={}",
                    self.retained_run.is_some()
                );
            }
        }
        match outcome {
            Ok(result) => result,
            Err(_) => Err(profile_failure_with(
                ProfileErrorKind::LifecycleUnproven,
                "native application loop unwound; original engine custody is retained",
            )),
        }
    }

    fn view(&self, id: WebviewId) -> Result<&View, WvError> {
        self.views
            .get(&id.0)
            .ok_or(WvError::UnknownWebview { id: id.0 })
    }
}

/// Sends the first-Init milestone, sampled on the native UI owner before enqueueing:
/// the Core receiver may be descheduled past the absolute first-Init deadline even
/// when this genuine event happened on time. `false` means Core's receiver is gone,
/// so nothing can ever observe Ready; the caller ends the session fatally.
fn report_host_initialized(events: &Sender<AppWindowEvent>, observed_at: Instant) -> bool {
    events
        .send(AppWindowEvent::HostInitialized { observed_at })
        .is_ok()
}

const fn app_window_slot_available(created: bool, pending: bool, has_views: bool) -> bool {
    !created && !pending && !has_views
}

const fn initial_navigation_failure_is_fatal(initial_ready: bool) -> bool {
    !initial_ready
}

/// Managed and renderer views close before the existing barrier is armed.
fn stop_app_views(
    views: &mut BTreeMap<u32, View>,
    managed: &mut managed_app::ManagedWindows,
    stop: Option<&PersistentStopTransition>,
    release: &ProfileReleaseWait,
    fatal: &AtomicBool,
) {
    // Terminal and operation-error callers use this same owner. They must
    // not bypass the abnormal receipt's native-stack boundary.
    if release.abnormal_stop.defer(release.fault()) {
        return;
    }
    if let Err(error) = managed.stop(|| {
        commit_profile_stop(stop);
        views.retain(|_, view| !view.retire_on_ui());
        if !views.is_empty() {
            release.latch_fault(ProfileReleaseFault::ControllerCloseFailed);
        }
    }) {
        eprintln!("KELD_WV_NATIVE_OWNER_FAILED {error}");
        fatal.store(true, Ordering::Release);
    }
    release.arm();
}

/// The existing first-fault decision uses the same ordered stop owner as Quit
/// and Fatal: managed controllers close before Stopping; deferred answers drain
/// before this owner's release barrier is armed.
fn poll_app_receipts(
    views: &mut BTreeMap<u32, View>,
    managed: &mut managed_app::ManagedWindows,
    stop: Option<&PersistentStopTransition>,
    release: &ProfileReleaseWait,
    fatal: &AtomicBool,
) -> bool {
    release.poll_host_receipts_with(|| {
        stop_app_views(views, managed, stop, release, fatal);
    })
}

fn finish_app_run_flags(
    engine: &WebView2Engine,
    navigation_timed_out: &AtomicBool,
    fatal: &AtomicBool,
    code: i32,
) -> Result<(), WvError> {
    finish_app_run_with_diagnostic(
        &engine.navigation_diagnostic,
        engine.navigation_failed.load(Ordering::Acquire),
        navigation_timed_out.load(Ordering::Acquire),
        fatal.load(Ordering::Acquire),
        code,
    )
}

fn finish_app_run_with_diagnostic(
    diagnostic: &Mutex<FirstNavigationDiagnostic>,
    navigation_failed: bool,
    navigation_timed_out: bool,
    fatal: bool,
    code: i32,
) -> Result<(), WvError> {
    let result = finish_app_run(navigation_failed, navigation_timed_out, fatal, code);
    match result {
        Err(WvError::Navigate(message)) => {
            let evidence = diagnostic
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .snapshot();
            Err(WvError::Navigate(format!("{message}; {evidence}")))
        }
        other => other,
    }
}

fn finish_app_run(
    navigation_failed: bool,
    navigation_timed_out: bool,
    fatal: bool,
    code: i32,
) -> Result<(), WvError> {
    if navigation_failed {
        return Err(WvError::Navigate(String::from(
            "initial renderer navigation failed",
        )));
    }
    if navigation_timed_out {
        return Err(WvError::Navigate(String::from(
            "initial renderer navigation did not finish before the startup deadline",
        )));
    }
    if fatal {
        return Err(WvError::EventLoop(String::from(
            "primary app session failed while the Windows event loop was live",
        )));
    }
    if code == 0 {
        Ok(())
    } else {
        Err(WvError::EventLoop(format!(
            "event loop exited with status {code}"
        )))
    }
}

/// Actual resources of one application run. Failure moves this whole owner
/// back into its engine; it neither retries native retirement nor starts a loop.
struct AppRunCustody {
    managed: Option<managed_owner::ManagedWindowsOwner>,
    release: Option<Rc<ProfileReleaseWait>>,
    bridge: Option<AppWakeBridge>,
    current_delivery: Option<AppWakeDelivery>,
    renderer_endpoint: Option<RendererBridgeEndpoint>,
    renderer_deadline: Option<Instant>,
    event_loop: EventLoop<WindowsLoopEvent>,
}

impl AppRunCustody {
    fn new(event_loop: EventLoop<WindowsLoopEvent>) -> Self {
        Self {
            managed: None,
            release: None,
            bridge: None,
            current_delivery: None,
            renderer_endpoint: None,
            renderer_deadline: None,
            event_loop,
        }
    }

    fn stop_command_admission(&self) {
        if let Some(bridge) = &self.bridge {
            bridge.request_stop();
        }
    }

    fn managed_drained(&self) -> bool {
        self.managed.as_ref().is_some_and(|owner| {
            owner.shared().try_borrow().is_ok_and(|managed| {
                managed
                    .as_ref()
                    .is_some_and(managed_app::ManagedWindows::native_resources_drained)
            })
        })
    }
}

impl WebEngine for WebView2Engine {
    fn create(&mut self, spec: &WebviewSpec) -> Result<WebviewId, WvError> {
        self.creation_event_loop()?;
        self.view_build_attempt.mark_attempted();
        self.mark_profile_running()?;
        // Borrow actual fields after the existing precondition; borrowing the
        // whole engine through creation_event_loop would hide disjoint custody.
        let event_loop = self.event_loop.as_ref().ok_or_else(|| {
            WvError::EventLoop(String::from("native creation lost its original event loop"))
        })?;
        let navigation =
            self.pending_app_events
                .as_ref()
                .map(|events| view_build::InitialNavigation {
                    proxy: event_loop.create_proxy(),
                    events: events.clone(),
                    ready: Arc::clone(&self.navigation_ready),
                    failed: Arc::clone(&self.navigation_failed),
                    diagnostic: Arc::clone(&self.navigation_diagnostic),
                });
        let builder = self.view_build_attempt.builder(
            &self.environment,
            self.next_id,
            self.saved_permissions_reconciled,
        );
        builder
            .diagnostic_runtime_version
            .clone_from(&self.diagnostic_runtime_version);
        // The builder is in the engine before native entry. Its inner unwind
        // boundary returns a typed failure without moving/dropping its candidate.
        let result = builder.build(
            event_loop,
            &event_loop.create_proxy(),
            spec,
            None,
            view_build::BuildNavigation::Renderer(navigation),
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            None,
        );
        self.next_id = builder.next_id;
        self.saved_permissions_reconciled = builder.saved_permissions_reconciled;
        let completed = match result.map_err(|failure| failure.source)? {
            view_build::BuildProgress::Complete(completed) => completed,
            view_build::BuildProgress::PendingOriginal => {
                return Err(WvError::EventLoop(String::from(
                    "unmanaged renderer unexpectedly retained an original preload",
                )));
            }
        };
        builder.transfer_completed_into(&mut self.views, completed)
    }

    fn navigate(&mut self, id: WebviewId, target: NavTarget) -> Result<(), WvError> {
        let view = self.view(id)?;
        let (NavTarget::Html(text) | NavTarget::Url(text)) = &target;
        let argument = guarded_navigation::pcwstr_argument(text).ok_or_else(|| {
            WvError::Navigate(
                "navigation contains a NUL character; remove it before loading".into(),
            )
        })?;
        // Existing media and popup handlers remain installed for this view's lifetime.
        let loaded = match target {
            // SAFETY: the webview lives on this STA; argument outlives this call.
            NavTarget::Html(_) => unsafe { view.webview.NavigateToString(&argument) },
            // SAFETY: the same STA and argument lifetime apply to URL dispatch.
            NavTarget::Url(_) => unsafe { view.webview.Navigate(&argument) },
        };
        loaded.map_err(|err| WvError::Navigate(err.to_string()))
    }

    fn eval(&mut self, id: WebviewId, script: &str) -> Result<(), WvError> {
        let view = self.view(id)?;
        let argument = guarded_navigation::pcwstr_argument(script).ok_or_else(|| {
            WvError::Script("script contains a NUL character; remove it before evaluation".into())
        })?;
        // Fire-and-forget per the trait contract: the completion handler only
        // satisfies the COM signature. Result plumbing belongs to the
        // command-queue design (engine.rs module docs).
        // SAFETY: webview lives on this thread; the handler is dropped after
        // the script completes on this same thread.
        let queued = unsafe {
            view.webview.ExecuteScript(
                &argument,
                &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
            )
        };
        queued.map_err(|err| WvError::Script(err.to_string()))
    }

    fn set_bounds(&mut self, id: WebviewId, rect: Rect) -> Result<(), WvError> {
        let view = self.view(id)?;
        // v0 webviews fill their host window, so bounds apply to the window…
        view.window
            .set_outer_position(tao::dpi::LogicalPosition::new(rect.x, rect.y));
        view.window
            .set_inner_size(tao::dpi::LogicalSize::new(rect.width, rect.height));
        // …and the controller follows immediately. Before the run loop starts
        // no resize event fires, so waiting for one would leave a stale
        // controller size; `inner_size` reads back what the move actually
        // produced (the OS may clamp).
        view.fit_controller(view.window.inner_size());
        Ok(())
    }

    fn devtools(&mut self, id: WebviewId, action: DevtoolsAction) -> Result<(), WvError> {
        let view = self.view(id)?;
        match action {
            // SAFETY: webview lives on this thread.
            DevtoolsAction::Open => unsafe { view.webview.OpenDevToolsWindow() }
                .map_err(|err| WvError::Webview(format!("devtools open: {err}"))),
            // WebView2 has no close-devtools API (wry no-ops here too); the
            // window is the user's to close. Not an error: the contract is
            // "the inspector is not open afterwards because of us".
            DevtoolsAction::Close => Ok(()),
        }
    }

    fn destroy(&mut self, id: WebviewId) -> Result<(), WvError> {
        // Dropping the `View` closes the controller, then the window.
        self.views
            .remove(&id.0)
            .map(|_| ())
            .ok_or(WvError::UnknownWebview { id: id.0 })
    }
}

impl WebView2EngineExt for WebView2Engine {}

/// Opens a window from `spec` and runs until the user closes it.
///
/// Thin wrapper for the Phase 1 hello slice: probes the runtime, builds a
/// [`WebView2Engine`], creates one webview, and hands the thread to the run
/// loop.
///
/// # Errors
///
/// Returns [`WvError::WebView2RuntimeMissing`] if the Evergreen runtime is
/// absent, or another [`WvError`] if window or webview creation fails.
pub fn run_hello(spec: &WebviewSpec) -> Result<(), WvError> {
    let mut engine = WebView2Engine::new_dev_ephemeral()?;
    engine.create(spec)?;
    engine.run_until_closed()
}

#[cfg(test)]
mod tests {
    use super::{
        COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DENY,
        ExclusiveUdfRelease, PROFILE_LAUNCH_DEADLINE, PROFILE_LEASE, PROFILE_LIFECYCLE,
        PROFILE_MARKER, ProfileReleaseFault, ProfileReleaseWait, ReleaseSite, SavedPermission,
        WebView2Engine, app_window_slot_available, dacl_has_untrusted_access,
        initial_navigation_failure_is_fatal, initialize_com_sta, initialize_process_dpi_awareness,
        open_browser_process, prepare_windows_profile_at, profile_failure, profile_failure_with,
        prove_exclusive_udf_released, purge_persistent_profile_at, runtime_version,
        saved_media_permission_needs_deny, scavenge_ephemeral_profiles,
        try_scavenge_ephemeral_profile, wait_for_browser_exit, webview2_permission_state,
        windows_profile_plan,
    };
    use crate::error::WvError;
    use crate::profile::{
        EphemeralProfile, ProfileErrorKind, ProfileIdentity, ProfileLifecyclePhase,
        ProfileLifecycleRecord, ProfileProcessIdentity, ProfilePurgePhase, ProfilePurgeRecord,
        WebProfileSelection,
    };

    mod adopted_controller_close;
    mod exit_wait_pump;
    mod exit_wake_retirement;
    mod managed_fault_arming;
    mod profile_lifecycle;
    mod release_receipts;

    /// The teardown bound charges the post-release scavenge one full probe (launch
    /// plus release barrier) per leaf it may try, on top of the session's own UI
    /// end, and startup recovery charges the same probe once.
    #[test]
    fn teardown_and_startup_bounds_charge_each_exclusive_udf_probe() {
        use super::{
            BROWSER_EXIT_GRACE, BROWSER_SHUTDOWN_HANG_GUARD, MAX_EPHEMERAL_SCAVENGE_PER_LAUNCH,
            WEBVIEW2_STARTUP_BOUND, WEBVIEW2_TEARDOWN_BOUND, WEBVIEW2_UI_END_BOUND,
        };
        let ui_end = BROWSER_SHUTDOWN_HANG_GUARD + BROWSER_EXIT_GRACE;
        let probe = PROFILE_LAUNCH_DEADLINE + ui_end;
        assert_eq!(WEBVIEW2_UI_END_BOUND, ui_end);
        assert_eq!(
            WEBVIEW2_TEARDOWN_BOUND,
            ui_end + probe * MAX_EPHEMERAL_SCAVENGE_PER_LAUNCH
        );
        assert_eq!(
            WEBVIEW2_STARTUP_BOUND,
            probe + PROFILE_LAUNCH_DEADLINE * 2 + crate::INITIAL_NAVIGATION_DEADLINE
        );
    }

    #[cfg(feature = "profile-test-root")]
    #[test]
    fn profile_test_root_override_accepts_only_existing_temp_children() {
        let temp = std::env::temp_dir();
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after Unix epoch")
            .as_nanos();
        let root = temp.join(format!("keld-profile-test-root-{nonce}"));
        std::fs::create_dir(&root).expect("create unique test profile root");

        assert_eq!(
            super::validate_profile_test_root(&root, &temp)
                .expect("existing temp child is a valid root"),
            root
        );
        assert!(super::validate_profile_test_root(&temp, &temp).is_err());
        assert!(super::validate_profile_test_root(&temp.join("missing"), &temp).is_err());
        assert!(
            super::validate_profile_test_root(std::path::Path::new("relative"), &temp).is_err()
        );
        assert!(
            super::validate_profile_test_root(
                &temp
                    .parent()
                    .expect("temp parent")
                    .join("outside-keld-test-root"),
                &temp
            )
            .is_err()
        );

        std::fs::remove_dir(root).expect("remove unique test profile root");
    }

    /// The CI runners and this developer machine both ship the Evergreen
    /// runtime, so the probe must succeed and return a dotted version. If it
    /// ever fails the message has to name the code and the fix, because that is
    /// the only thing a user sees when their runtime is missing.
    #[test]
    fn runtime_probe_reports_version_or_actionable_error() {
        match runtime_version() {
            Ok(version) => {
                assert!(
                    version.split('.').count() >= 2,
                    "expected a dotted WebView2 version, got: {version}"
                );
            }
            Err(err) => {
                let msg = err.to_string();
                assert!(
                    matches!(err, WvError::WebView2RuntimeMissing { .. }),
                    "probe must fail as WebView2RuntimeMissing, got: {msg}"
                );
                assert!(msg.contains("KELD-WV-008"), "missing code in: {msg}");
                assert!(msg.contains("Evergreen Runtime"), "missing fix in: {msg}");
            }
        }
    }

    #[test]
    fn controller_creation_failure_never_masquerades_as_missing_evergreen() {
        let invalid_state = super::ControllerCreationError::Windows(windows::core::Error::from(
            windows::core::HRESULT::from_win32(windows::Win32::Foundation::ERROR_INVALID_STATE.0),
        ));
        let error = invalid_state.into_wv_error();
        assert!(
            matches!(error, WvError::Webview(_)),
            "a controller HRESULT after environment creation is not a missing runtime: {error}"
        );
        let message = error.to_string();
        assert!(message.contains("KELD-WV-003"), "{message}");
        assert!(message.contains("controller creation failed"), "{message}");
        assert!(!message.contains("KELD-WV-008"), "{message}");

        let pump = super::ControllerCreationError::Pump(WvError::EventLoop(String::from(
            "test-owned pump failure",
        )));
        let error = pump.into_wv_error();
        assert!(
            matches!(error, WvError::EventLoop(_)),
            "the original pump error must survive controller classification: {error}"
        );
        let message = error.to_string();
        assert!(message.contains("KELD-WV-004"), "{message}");
        assert!(message.contains("test-owned pump failure"), "{message}");
        assert!(!message.contains("KELD-WV-008"), "{message}");
    }

    #[test]
    fn real_launch_deadline_reports_exact_com_phase_and_preserves_error_kind() {
        use super::{LaunchCallback, WebView2LaunchPhase};

        for (phase, expected, unexpected) in [
            (
                WebView2LaunchPhase::Environment,
                "phase=environment",
                "phase=controller",
            ),
            (
                WebView2LaunchPhase::Controller,
                "phase=controller",
                "phase=environment",
            ),
        ] {
            let (_sender, receiver) = std::sync::mpsc::channel::<LaunchCallback<()>>();
            let started = std::time::Instant::now();
            let observed = super::wait_for_launch_callback_until(
                &receiver, started, phase, started, started, None,
            )
            .expect_err("an expired COM launch must refuse before pumping messages");
            let error = super::ControllerCreationError::Pump(observed).into_wv_error();
            let WvError::ProfileSelection(profile) = error else {
                panic!("the real pump deadline must retain its typed profile error: {error}");
            };
            assert_eq!(profile.kind(), ProfileErrorKind::LifecycleUnproven);
            let message = profile.to_string();
            assert!(message.contains("KELD-WV-009"), "{message}");
            assert!(
                message.contains(super::LAUNCH_DEADLINE_EXPIRED),
                "{message}"
            );
            assert!(message.contains(expected), "{message}");
            assert!(!message.contains(unexpected), "{message}");
            assert!(!message.contains("KELD-WV-008"), "{message}");
        }

        // A successfully completed asynchronous COM callback remains accepted
        // before the same deadline; the diagnostic path cannot invent failure.
        let (sender, receiver) = std::sync::mpsc::channel::<LaunchCallback<u32>>();
        sender
            .send(LaunchCallback::captured(17))
            .expect("queue callback before deadline");
        let started = std::time::Instant::now();
        assert_eq!(
            super::wait_for_launch_callback_until(
                &receiver,
                started + std::time::Duration::from_secs(1),
                WebView2LaunchPhase::Controller,
                started,
                started,
                None,
            )
            .expect("ready callback before deadline"),
            17,
        );
    }

    /// Exercise consecutive simulated engine versions or the real Evergreen
    /// preflight in the test child's own process and unchanged native waiter.
    fn gh814_generation_timeout_oracle(phase: super::WebView2LaunchPhase) -> bool {
        use super::LaunchCallback;
        let Some(scenario) = std::env::var("KELD_GH814_GENERATION_ORACLE").ok() else {
            return false;
        };
        // Two consecutive generations share one physical Windows process but
        // receive distinct preflight versions. No Evergreen upgrade is needed:
        // the injected version values isolate the handoff from the OS runtime.
        let preflights = match scenario.as_str() {
            "two" => ["111.1.1.1", "222.2.2.2"]
                .into_iter()
                .map(super::gh814_validated_preflight_version)
                .collect::<Vec<_>>(),
            "real" => {
                let preflight = super::gh814_engine_preflight_version()
                    .expect("real Windows Evergreen preflight");
                // The parent compares against this receipt, not its own query.
                eprintln!(
                    "KELD_GH814_CHILD_PREFLIGHT version={}",
                    preflight.as_deref().unwrap_or("unavailable")
                );
                vec![preflight]
            }
            _ => panic!("unknown test-owned generation oracle"),
        };
        for preflight in preflights {
            let (_sender, receiver) = std::sync::mpsc::channel::<LaunchCallback<()>>();
            let started = std::time::Instant::now();
            let fault = super::wait_for_launch_callback_until(
                &receiver,
                started,
                phase,
                started,
                started,
                preflight.as_deref(),
            )
            .expect_err("each expired generation must refuse the original launch");
            assert!(fault.to_string().contains("KELD-WV-009"), "{fault}");
        }
        true
    }

    /// Captures the actual emitted timeout line in a separate test process.
    /// Merely preserving typed metadata would not satisfy this contract.
    #[test]
    fn gh814_launch_timeout_log_child() {
        use super::LaunchCallback;
        let Ok(label) = std::env::var("KELD_GH814_LAUNCH_LOG_PHASE") else {
            return;
        };
        let phase = match label.as_str() {
            "environment" => super::WebView2LaunchPhase::Environment,
            "controller" => super::WebView2LaunchPhase::Controller,
            _ => panic!("unknown test-owned launch phase"),
        };
        if gh814_generation_timeout_oracle(phase) {
            return;
        }
        let (sender, receiver) = std::sync::mpsc::channel::<LaunchCallback<()>>();
        // Both artificial callback times are already in the past when the
        // waiter runs. This tests ordering without relying on a timed sleep,
        // a live WebView2 environment or an assumed COM queue timestamp.
        let started = std::time::Instant::now()
            .checked_sub(std::time::Duration::from_secs(1))
            .expect("test monotonic clock must support one second of history");
        let case = std::env::var("KELD_GH814_CALLBACK_QUEUE_CASE")
            .unwrap_or_else(|_| String::from("none"));
        let deadline = if case == "none" {
            started
        } else {
            started + std::time::Duration::from_millis(500)
        };
        // Synthetic timestamps test the emitted distinction without sleeping
        // or extending any production deadline.
        let launch_call_returned_at = match std::env::var("KELD_GH814_LAUNCH_CALL_CASE").as_deref()
        {
            Ok("before") | Err(_) => started + std::time::Duration::from_millis(100),
            Ok("at") => started + std::time::Duration::from_millis(500),
            Ok("after") => started + std::time::Duration::from_millis(600),
            Ok(_) => panic!("unknown test-owned synchronous launch case"),
        };
        match case.as_str() {
            "before" => sender
                .send(LaunchCallback {
                    captured_at: started + std::time::Duration::from_millis(250),
                    captured_on_thread: std::thread::current().id(),
                    value: (),
                })
                .expect("queue synthetic pre-deadline callback"),
            "after" => sender
                .send(LaunchCallback {
                    captured_at: started + std::time::Duration::from_millis(750),
                    captured_on_thread: std::thread::current().id(),
                    value: (),
                })
                .expect("queue synthetic late callback"),
            "foreign_before" => {
                std::thread::spawn(move || {
                    sender
                        .send(LaunchCallback {
                            captured_at: started + std::time::Duration::from_millis(250),
                            captured_on_thread: std::thread::current().id(),
                            value: (),
                        })
                        .expect("queue cross-thread pre-deadline callback");
                })
                .join()
                .expect("capture and send on an independent real thread");
            }
            "disconnected" => drop(sender),
            "none" => {}
            _ => panic!("unknown test-owned callback case"),
        }
        let failure = super::wait_for_launch_callback_until(
            &receiver,
            deadline,
            phase,
            started,
            launch_call_returned_at,
            None,
        )
        .expect_err("expired native launch must fail even with a callback");
        assert!(
            failure.to_string().contains("KELD-WV-009"),
            "original lifecycle failure category changed"
        );
    }

    #[test]
    fn gh814_launch_timeout_emits_exact_phase_and_bounded_runtime() {
        for (phase, unexpected) in [
            ("environment", "phase=controller"),
            ("controller", "phase=environment"),
        ] {
            let output = std::process::Command::new(
                std::env::current_exe().expect("current keld-wv test executable"),
            )
            .args([
                "--exact",
                "webview2::tests::gh814_launch_timeout_log_child",
                "--nocapture",
            ])
            .env("KELD_GH814_LAUNCH_LOG_PHASE", phase)
            .output()
            .expect("launch isolated WebView2 diagnostic child");
            assert!(
                output.status.success(),
                "the test-owned child must preserve typed WV-009: {output:?}"
            );
            let stderr = String::from_utf8(output.stderr).expect("UTF-8 phase diagnostic");
            let emitted = stderr
                .lines()
                .find(|line| line.contains("KELD_GH814_WEBVIEW2_LAUNCH_TIMEOUT"))
                .expect("real emitted timeout diagnostic");
            assert!(emitted.contains(&format!("phase={phase}")), "{emitted}");
            assert!(!emitted.contains(unexpected), "{emitted}");
            assert!(emitted.contains("elapsed_ms="), "{emitted}");
            assert!(
                emitted.contains("remaining_ms_at_phase_start=0"),
                "{emitted}"
            );
            let runtime = emitted
                .split_once("loader_runtime_version=")
                .expect("bounded Evergreen loader version")
                .1;
            assert!(
                !runtime.is_empty()
                    && runtime.len() <= 64
                    && (runtime == "unavailable"
                        || runtime.bytes().all(|b| b.is_ascii_digit() || b == b'.')),
                "unbounded or unrecognized version: {emitted}"
            );
        }
    }

    #[test]
    fn environment_creation_hresult_keeps_its_phase_and_does_not_claim_missing_runtime() {
        let error = super::environment_creation_error(
            "completion",
            &windows::core::Error::from(windows::Win32::Foundation::E_POINTER),
        );
        assert!(
            matches!(error, WvError::Webview(_)),
            "an environment completion HRESULT is not an Evergreen version probe: {error}"
        );
        let message = error.to_string();
        assert!(message.contains("KELD-WV-003"), "{message}");
        assert!(
            message.contains("environment completion failed"),
            "{message}"
        );
        assert!(!message.contains("KELD-WV-008"), "{message}");
    }

    /// Shared process kill switch for native COM and media fixture children.
    pub(super) fn run_with_watchdog<T>(
        deadline: std::time::Duration,
        work: impl FnOnce() -> Result<T, WvError>,
    ) -> Result<T, WvError> {
        use std::io::Write as _;
        let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
        let watchdog = std::thread::spawn(move || {
            if done_rx.recv_timeout(deadline) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                // Disposable native test process: the deadline bounds nested
                // COM creation/cleanup pumps, unlike a consumed WM_QUIT.
                // Keep the existing media harness's diagnostic/exit contract.
                eprintln!(
                    "KELD_MEDIA_TIMEOUT: fixture exceeded {} seconds; inspect any KELD_MEDIA_PROFILE receipt",
                    deadline.as_secs_f64()
                );
                let _ = std::io::stderr().flush();
                std::process::exit(124);
            }
        });
        let result = work();
        let _ = done_tx.send(());
        watchdog
            .join()
            .map_err(|_| WvError::Webview(String::from("native fixture watchdog panicked")))?;
        result
    }

    fn run_com_lifetime_case(case: &str) {
        use windows::Win32::System::Com::{
            APTTYPE, APTTYPE_MTA, APTTYPEQUALIFIER, COINIT_MULTITHREADED, CoGetApartmentType,
        };

        fn apartment() -> windows::core::Result<APTTYPE> {
            let mut kind = APTTYPE::default();
            let mut qualifier = APTTYPEQUALIFIER::default();
            // SAFETY: both outputs are writable and the query has no ownership effect.
            // https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-cogetapartmenttype
            unsafe { CoGetApartmentType(&raw mut kind, &raw mut qualifier) }?;
            Ok(kind)
        }

        fn assert_uninitialized() {
            assert_eq!(
                apartment()
                    .expect_err("callee must release its COM reference")
                    .code(),
                windows::Win32::Foundation::CO_E_NOTINITIALIZED,
            );
        }

        assert_uninitialized();
        let caller = match case {
            "control" | "purge-sta" | "initialize-sta" => Some(super::COINIT_APARTMENTTHREADED),
            "purge-mta" => Some(COINIT_MULTITHREADED),
            _ => None,
        };
        if let Some(mode) = caller {
            // SAFETY: this fresh child owns one explicit initialization, balanced below.
            // https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-coinitializeex
            unsafe { super::CoInitializeEx(None, mode) }
                .ok()
                .expect("caller COM");
        }
        let before = apartment();
        if case.starts_with("initialize-") {
            let com = initialize_com_sta().expect("owned initialization");
            assert!(apartment().is_ok(), "owned reference must initialize COM");
            drop(com);
        } else if case == "preflight-error" {
            let absent =
                std::env::temp_dir().join(format!("keld-com-absent-{}", std::process::id()));
            assert!(!absent.exists());
            let selection = crate::profile::WebProfileSelection::Persistent(
                crate::profile::ProfileIdentity::from_host_verified_parts(
                    [91; 32],
                    "dev.keld.com-preflight-test",
                )
                .expect("synthetic test identity"),
            );
            assert!(super::prepare_profile_before_event_loop(&absent, selection).is_err());
        } else if case != "control" {
            let identity = crate::profile::ProfileIdentity::from_host_verified_parts(
                [92; 32],
                &format!("dev.keld.com-purge-test-{}", std::process::id()),
            )
            .expect("synthetic absent identity");
            let plan = super::windows_profile_plan(
                &super::known_local_app_data().expect("known folder"),
                crate::profile::WebProfileSelection::Persistent(identity),
            )
            .expect("synthetic plan");
            assert!(
                !plan.control_dir.exists(),
                "probe must not purge existing data"
            );
            assert!(super::WebView2Engine::purge_persistent_profile(identity).is_err());
        }
        println!(
            "KELD_COM case={case} before={before:?} after={:?}",
            apartment()
        );
        if caller.is_some() {
            assert_eq!(
                apartment().expect("caller reference remains"),
                before.expect("caller")
            );
            if case == "purge-mta" {
                assert_eq!(apartment().expect("MTA remains"), APTTYPE_MTA);
            }
            // SAFETY: balances only the successful explicit caller initialization above.
            // https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-couninitialize
            unsafe { super::CoUninitialize() };
        }
        assert_uninitialized();
        println!("KELD_COM balanced case={case}");
    }

    #[test]
    fn com_lifetime_subprocess() {
        const CHILD: &str = "KELD_COM_LIFETIME_CASE";
        if let Ok(case) = std::env::var(CHILD) {
            let deadline = if case == "watchdog-probe" {
                std::time::Duration::from_millis(100)
            } else {
                std::time::Duration::from_secs(30)
            };
            run_with_watchdog(deadline, || {
                if case == "watchdog-probe" {
                    let (_sender, receiver) = std::sync::mpsc::channel::<()>();
                    receiver
                        .recv()
                        .expect("watchdog must terminate blocked child");
                }
                run_com_lifetime_case(&case);
                Ok(())
            })
            .expect("bounded native COM case");
            return;
        }

        let mut failed = Vec::new();
        for case in [
            "control",
            "watchdog-probe",
            "initialize-fresh",
            "initialize-sta",
            "purge-uninitialized",
            "purge-sta",
            "purge-mta",
            "preflight-error",
        ] {
            let output =
                std::process::Command::new(std::env::current_exe().expect("test executable"))
                    .args([
                        "--exact",
                        "webview2::tests::com_lifetime_subprocess",
                        "--nocapture",
                    ])
                    .env(CHILD, case)
                    .output()
                    .expect("fresh COM subprocess");
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            println!(
                "KELD_COM child={case} exit={}\n{stdout}\n{stderr}",
                output.status
            );
            let passed = if case == "watchdog-probe" {
                output.status.code() == Some(124) && stderr.contains("KELD_MEDIA_TIMEOUT")
            } else {
                output.status.success()
                    && stdout.contains(&format!("KELD_COM balanced case={case}"))
                    && !stderr.contains("panicked")
            };
            if !passed {
                failed.push(case);
            }
        }
        assert!(failed.is_empty(), "COM lifetime failures: {failed:?}");
    }

    #[test]
    fn changed_com_apartment_fails_before_profile_work() {
        std::thread::spawn(|| {
            // SAFETY: this fresh test thread initializes MTA once and balances
            // it below. The production STA request must reject the mismatch.
            // Contract: https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-coinitializeex
            unsafe {
                super::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED)
            }
            .ok()
            .expect("initialize test MTA");
            let error = initialize_com_sta().expect_err("changed COM mode must fail");
            assert!(error.to_string().contains("lifecycle state"));
            // SAFETY: balances the successful test-thread MTA initialization.
            // Contract: https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-couninitialize
            unsafe { super::CoUninitialize() };
        })
        .join()
        .expect("COM apartment test thread");
    }

    #[test]
    fn existing_per_monitor_v2_dpi_policy_is_accepted() {
        initialize_process_dpi_awareness().expect("initial DPI policy");
        initialize_process_dpi_awareness().expect("existing identical DPI policy");
    }

    type ReleaseChannel = (
        std::sync::mpsc::Sender<super::BrowserExitReceipt>,
        std::sync::mpsc::Receiver<super::BrowserExitReceipt>,
    );

    fn release_channel() -> ReleaseChannel {
        std::sync::mpsc::channel()
    }

    fn test_binding() -> std::sync::Arc<super::BrowserBinding> {
        let binding = std::sync::Arc::new(super::BrowserBinding::new());
        binding.bind_once(7).expect("one explicit test binding");
        binding
    }

    const fn normal_receipt() -> super::BrowserExitReceipt {
        super::BrowserExitReceipt::Normal(super::BrowserInstance {
            generation: 1,
            pid: 7,
        })
    }

    const fn abnormal_receipt() -> super::BrowserExitReceipt {
        super::BrowserExitReceipt::Abnormal {
            instance: super::BrowserInstance {
                generation: 1,
                pid: 7,
            },
            source: super::BrowserExitSource::Environment,
        }
    }

    /// The production handle helper on this live test process: unsignaled.
    pub(super) fn alive_process_handle() -> std::os::windows::io::OwnedHandle {
        open_browser_process(std::process::id()).expect("open this test process")
    }

    /// The production handle helper on a `cmd /c exit 0` child, opened before
    /// it is reaped and returned after it has really terminated: signaled.
    pub(super) fn exited_process_handle() -> std::os::windows::io::OwnedHandle {
        let mut child = std::process::Command::new("cmd.exe")
            .args(["/d", "/c", "exit", "0"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("spawn exited fixture child");
        let handle = open_browser_process(child.id()).expect("open fixture child");
        assert!(child.wait().expect("fixture child exit").success());
        handle
    }

    /// The KEL-53 §7 h9 fault fixture: with the release event withheld, a queued
    /// event no longer proves release and the exited browser faults at the
    /// (zero) grace; the same queued event without the fixture is observed at
    /// the arming poll and nothing faults (the negative control).
    #[cfg(feature = "profile-test-hooks")]
    #[test]
    fn withheld_release_event_faults_at_the_grace_despite_a_queued_event() {
        let hang_guard = std::time::Duration::from_hours(1);
        let (sender, receiver) = release_channel();
        sender
            .send(normal_receipt())
            .expect("queue the release event");
        let withheld = ProfileReleaseWait::with_bounds(
            Some(receiver),
            test_binding(),
            Some(exited_process_handle()),
            ReleaseSite::Host,
            hang_guard,
            hang_guard,
        )
        .withholding_release_event(std::time::Duration::ZERO);
        withheld.arm();
        assert_eq!(
            withheld.fault(),
            Some(ProfileReleaseFault::GraceExpired),
            "the lost event leaves the exited browser to the grace"
        );
        assert!(
            !withheld.observed.get(),
            "a withheld event never proves release"
        );
        assert_eq!(
            withheld
                .fault()
                .map(|fault| fault.context(ReleaseSite::Host)),
            Some(
                "the host browser process exited without raising BrowserProcessExited within the post-exit grace"
            )
        );

        let (sender, receiver) = release_channel();
        sender
            .send(normal_receipt())
            .expect("queue the release event");
        let plain = ProfileReleaseWait::with_bounds(
            Some(receiver),
            test_binding(),
            Some(exited_process_handle()),
            ReleaseSite::Host,
            std::time::Duration::ZERO,
            hang_guard,
        );
        plain.arm();
        assert!(
            plain.observed.get(),
            "the same event proves release without the fixture"
        );
        assert_eq!(plain.fault(), None);
    }

    /// KEL-132 regression: while the expected browser process is alive no
    /// correctness bound applies. A zero grace is the smallest bound any
    /// absolute deadline could express; it must not fire. Only the shutdown
    /// hang guard is scheduled, and below it nothing fails: this is the
    /// negative control for a too-short guard.
    #[test]
    fn live_browser_process_keeps_the_release_wait_open_below_the_hang_guard() {
        let hang_guard = std::time::Duration::from_hours(1);
        let (_sender, receiver) = release_channel();
        let release = ProfileReleaseWait::with_bounds(
            Some(receiver),
            test_binding(),
            Some(alive_process_handle()),
            ReleaseSite::Host,
            std::time::Duration::ZERO,
            hang_guard,
        );
        release.arm();
        release.poll();
        assert_eq!(
            release.fault(),
            None,
            "a live browser below the hang guard must not be failed by any bound"
        );
        assert!(!release.observed.get());
        assert_eq!(
            release.post_exit_deadline.get(),
            None,
            "no grace may be armed while the browser is alive"
        );
        let armed_at = release
            .armed_at
            .get()
            .expect("the barrier is armed at Close");
        let mut control_flow = super::ControlFlow::Wait;
        release.schedule(&mut control_flow);
        assert_eq!(
            control_flow,
            super::ControlFlow::WaitUntil(armed_at + hang_guard),
            "the loop waits for the exit event, the process wake or the hang guard, never a correctness deadline"
        );
        assert!(!release.exit_ready());
    }

    /// The shutdown hang guard is the only bound while the browser is alive:
    /// it runs from the arming instant, fails with its own context after the
    /// guard and never before it, never arms the grace and never counts as a
    /// release. A zero guard expires at the arming poll (probe site); a short
    /// guard is driven through the pump (host site) and its lower bound is
    /// measured from the arming instant.
    #[test]
    fn live_browser_process_fails_only_after_the_hang_guard() {
        let (_sender, receiver) = release_channel();
        let immediate = ProfileReleaseWait::with_bounds(
            Some(receiver),
            test_binding(),
            Some(alive_process_handle()),
            ReleaseSite::Probe,
            std::time::Duration::from_hours(1),
            std::time::Duration::ZERO,
        );
        immediate.arm();
        assert_eq!(
            immediate.fault(),
            Some(ProfileReleaseFault::HangGuardExpired)
        );
        assert!(
            !immediate.observed.get(),
            "a hang-guard expiry is never a release"
        );
        assert_eq!(
            immediate.post_exit_deadline.get(),
            None,
            "a hang-guard expiry never arms the grace"
        );
        assert!(immediate.exit_ready());
        let mut control_flow = super::ControlFlow::Wait;
        immediate.schedule(&mut control_flow);
        assert_eq!(
            control_flow,
            super::ControlFlow::Wait,
            "a fault schedules nothing"
        );
        let error = wait_for_browser_exit(&immediate)
            .expect_err("an expired hang guard is a typed failure");
        assert!(
            error.to_string().contains(
                "the exclusive-UDF probe browser process was still alive when the shutdown hang guard expired"
            ),
            "{error}"
        );

        let hang_guard = std::time::Duration::from_millis(300);
        let (_sender, receiver) = release_channel();
        let release = ProfileReleaseWait::with_bounds(
            Some(receiver),
            test_binding(),
            Some(alive_process_handle()),
            ReleaseSite::Host,
            std::time::Duration::from_hours(1),
            hang_guard,
        );
        release.arm();
        let armed_at = release
            .armed_at
            .get()
            .expect("the barrier is armed at Close");
        assert_eq!(release.fault(), None, "nothing fails before the guard");
        let error =
            wait_for_browser_exit(&release).expect_err("a browser alive past the hang guard fails");
        let since_arming = armed_at.elapsed();
        println!(
            "KELD_WV_HANG_GUARD since_arming_ms={}",
            since_arming.as_millis()
        );
        assert!(
            error.to_string().contains(
                "the host browser process was still alive when the shutdown hang guard expired"
            ),
            "{error}"
        );
        assert!(
            since_arming >= hang_guard,
            "the guard must elapse from the arming instant: {since_arming:?}"
        );
        // A kill-switch-sized ceiling, not a latency claim: it separates the
        // guard's own wake from a much later unrelated wake without assuming
        // how promptly a loaded runner reschedules this thread.
        assert!(
            since_arming <= hang_guard + std::time::Duration::from_secs(30),
            "the failure is bounded by the guard, not a later wake: {since_arming:?}"
        );
        assert_eq!(release.fault(), Some(ProfileReleaseFault::HangGuardExpired));
        assert_eq!(release.post_exit_deadline.get(), None);
        assert!(!release.observed.get());
    }

    /// Re-arming never renews the hang guard: the guard runs from the first
    /// arming instant only, so a host or probe that polls again cannot extend
    /// how long a never-exiting browser is tolerated.
    #[test]
    fn rearming_the_barrier_never_renews_the_hang_guard() {
        let (_sender, receiver) = release_channel();
        let release = ProfileReleaseWait::with_bounds(
            Some(receiver),
            test_binding(),
            Some(alive_process_handle()),
            ReleaseSite::Host,
            std::time::Duration::from_hours(1),
            std::time::Duration::from_hours(1),
        );
        release.arm();
        let first = release.armed_at.get().expect("armed at Close");
        release.arm();
        release.arm();
        assert_eq!(
            release.armed_at.get(),
            Some(first),
            "a later arm() must not move the guard's start"
        );
        assert_eq!(release.fault(), None);
    }

    /// Once the process handle is signaled, only the post-exit grace bounds
    /// the event: it is armed once at the observed exit, scheduled as the
    /// loop's only timer, and expires into exactly one fault.
    #[test]
    fn exited_browser_process_without_an_event_fails_only_after_the_grace() {
        // A zero hang guard on an exited handle: once the handle is signaled
        // only the grace applies, so the guard must never fire here.
        let (_sender, receiver) = release_channel();
        let release = ProfileReleaseWait::with_bounds(
            Some(receiver),
            test_binding(),
            Some(exited_process_handle()),
            ReleaseSite::Host,
            std::time::Duration::from_hours(1),
            std::time::Duration::ZERO,
        );
        release.poll();
        assert_eq!(
            release.post_exit_deadline.get(),
            None,
            "the barrier starts at Close, not while controllers are open"
        );
        release.arm();
        let deadline = release
            .post_exit_deadline
            .get()
            .expect("grace armed at the observed exit");
        release.arm();
        release.poll();
        assert_eq!(
            release.post_exit_deadline.get(),
            Some(deadline),
            "later polls cannot renew the grace"
        );
        assert_eq!(release.fault(), None, "the grace has not expired yet");
        let mut control_flow = super::ControlFlow::Wait;
        release.schedule(&mut control_flow);
        assert_eq!(control_flow, super::ControlFlow::WaitUntil(deadline));

        let (_sender, receiver) = release_channel();
        let expired = ProfileReleaseWait::with_bounds(
            Some(receiver),
            test_binding(),
            Some(exited_process_handle()),
            ReleaseSite::Host,
            std::time::Duration::ZERO,
            std::time::Duration::ZERO,
        );
        expired.arm();
        assert_eq!(expired.fault(), Some(ProfileReleaseFault::GraceExpired));
        assert!(!expired.observed.get());
        assert!(expired.exit_ready());
        let mut control_flow = super::ControlFlow::Wait;
        expired.schedule(&mut control_flow);
        assert_eq!(
            control_flow,
            super::ControlFlow::Wait,
            "a fault schedules nothing"
        );
    }

    /// The barrier observable is drained first: an event queued before the
    /// poll proves release even when the process is gone and the grace is zero.
    #[test]
    fn queued_exit_event_is_drained_before_the_grace_is_judged() {
        let (sender, receiver) = release_channel();
        sender
            .send(normal_receipt())
            .expect("queue the release event");
        let release = ProfileReleaseWait::with_bounds(
            Some(receiver),
            test_binding(),
            Some(exited_process_handle()),
            ReleaseSite::Host,
            std::time::Duration::ZERO,
            std::time::Duration::ZERO,
        );
        release.arm();
        assert!(release.observed.get());
        assert_eq!(release.fault(), None);
    }

    #[test]
    fn abnormal_exit_and_dropped_observer_fail_while_the_browser_is_alive() {
        let (sender, receiver) = release_channel();
        sender
            .send(abnormal_receipt())
            .expect("queue the abnormal exit");
        let abnormal = ProfileReleaseWait::with_bounds(
            Some(receiver),
            test_binding(),
            Some(alive_process_handle()),
            ReleaseSite::Host,
            std::time::Duration::from_hours(1),
            std::time::Duration::from_hours(1),
        );
        abnormal.arm();
        assert_eq!(abnormal.fault(), Some(ProfileReleaseFault::AbnormalExit));
        assert!(!abnormal.observed.get());

        let (sender, receiver) = release_channel();
        drop(sender);
        let dropped = ProfileReleaseWait::with_bounds(
            Some(receiver),
            test_binding(),
            Some(alive_process_handle()),
            ReleaseSite::Host,
            std::time::Duration::from_hours(1),
            std::time::Duration::from_hours(1),
        );
        dropped.arm();
        assert_eq!(dropped.fault(), Some(ProfileReleaseFault::ObserverDropped));
        assert!(dropped.exit_ready());
    }

    /// Without a process handle there is no liveness proof, so the grace is
    /// the only bound and it starts at Close: fail-closed and bounded.
    #[test]
    fn absent_process_handle_fails_closed_after_the_grace() {
        let (_sender, receiver) = release_channel();
        let release = ProfileReleaseWait::with_bounds(
            Some(receiver),
            test_binding(),
            None,
            ReleaseSite::Host,
            std::time::Duration::ZERO,
            std::time::Duration::ZERO,
        );
        release.poll();
        assert_eq!(release.fault(), None, "the barrier starts at Close");
        release.arm();
        assert_eq!(release.fault(), Some(ProfileReleaseFault::GraceExpired));
        assert!(
            open_browser_process(0).is_none(),
            "a zero id never opens a process"
        );
    }

    #[test]
    fn release_fault_contexts_name_barrier_and_site() {
        let faults = [
            ProfileReleaseFault::GraceExpired,
            ProfileReleaseFault::HangGuardExpired,
            ProfileReleaseFault::AbnormalExit,
            ProfileReleaseFault::ObserverDropped,
            ProfileReleaseFault::UnidentifiedController,
            ProfileReleaseFault::WakeRetireFailed,
            ProfileReleaseFault::RebindUnproven,
            ProfileReleaseFault::ReleasingExpired,
            ProfileReleaseFault::ActivationObservationFailed,
            ProfileReleaseFault::ControllerCloseFailed,
        ];
        let mut contexts = std::collections::BTreeSet::new();
        for site in [ReleaseSite::Host, ReleaseSite::Probe] {
            for fault in faults {
                let context = fault.context(site);
                let site_word = match site {
                    ReleaseSite::Host => "host",
                    ReleaseSite::Probe => "exclusive-UDF probe",
                };
                assert!(context.contains(site_word), "{context}");
                assert!(contexts.insert(context), "duplicate context: {context}");
            }
        }
        let error = profile_failure_with(
            ProfileErrorKind::LifecycleUnproven,
            ProfileReleaseFault::GraceExpired.context(ReleaseSite::Host),
        );
        let message = error.to_string();
        assert!(message.contains("KELD-WV-009"), "{message}");
        assert!(
            message.contains("Observed: the host browser process exited without raising"),
            "{message}"
        );
        let WvError::ProfileSelection(profile) = error else {
            panic!("profile failure must stay typed");
        };
        assert_eq!(profile.kind(), ProfileErrorKind::LifecycleUnproven);
        assert_eq!(
            profile.context(),
            Some(ProfileReleaseFault::GraceExpired.context(ReleaseSite::Host))
        );
        assert_eq!(
            profile_failure(ProfileErrorKind::LifecycleUnproven).to_string(),
            "KELD-WV-009: profile selection failed: durable profile lifecycle state cannot prove safe reuse because recovery state cannot be proven on this platform/version. If persistent profiles are unsupported here, use explicit ephemeral mode; otherwise complete engine-release or boot recovery before lookup.",
            "an unattributed failure keeps the exact prior text"
        );
    }

    /// Keeps the engine type named from the test module so a rename fails the
    /// build here rather than silently orphaning these tests. Constructing one
    /// needs a tao `EventLoop`, which must be built on the process main thread —
    /// the harness gives each test its own thread, so the engine itself is
    /// exercised by the GUI pass in KEL-27, not here.
    fn _assert_engine_type(_: Option<&WebView2Engine>) {}

    /// A stale id must stay a typed error on this backend too (no panics in
    /// libs, per root `AGENTS.md`).
    #[test]
    fn unknown_webview_id_is_typed_not_panic() {
        let err = WvError::UnknownWebview { id: 3 };
        assert!(err.to_string().contains("KELD-WV-007"));
    }

    #[test]
    fn app_window_slot_is_single_use_and_retryable_only_after_failed_setup() {
        assert!(app_window_slot_available(false, false, false));
        assert!(!app_window_slot_available(true, false, false));
        assert!(!app_window_slot_available(false, true, false));
        assert!(!app_window_slot_available(false, false, true));
        assert!(app_window_slot_available(false, false, false));
    }

    #[test]
    fn only_initial_navigation_failure_is_startup_fatal() {
        assert!(initial_navigation_failure_is_fatal(false));
        assert!(!initial_navigation_failure_is_fatal(true));
    }

    #[test]
    fn pre_dispatch_completed_callback_never_sends_application_ready() {
        use std::sync::Mutex;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::{self, TryRecvError};

        let (events_tx, events_rx) = mpsc::channel();
        let (wake_tx, wake_rx) = mpsc::channel();
        let ready = AtomicBool::new(false);
        let failed = AtomicBool::new(false);
        let diagnostic = Mutex::new(super::FirstNavigationDiagnostic::new());

        super::dispatch_app_navigation_completion(
            Ok(true),
            None,
            &events_tx,
            &ready,
            &failed,
            &diagnostic,
            |event| {
                let _ = wake_tx.send(event);
            },
        );
        assert!(!ready.load(Ordering::Acquire));
        assert!(!failed.load(Ordering::Acquire));
        assert!(matches!(events_rx.try_recv(), Err(TryRecvError::Empty)));
        assert!(matches!(wake_rx.try_recv(), Err(TryRecvError::Empty)));

        diagnostic.lock().unwrap().dispatch_attempted();
        super::dispatch_app_navigation_completion(
            Ok(true),
            None,
            &events_tx,
            &ready,
            &failed,
            &diagnostic,
            |event| {
                let _ = wake_tx.send(event);
            },
        );
        assert!(ready.load(Ordering::Acquire));
        assert!(matches!(
            events_rx.try_recv(),
            Ok(super::AppWindowEvent::NavigationReady)
        ));
        assert!(matches!(events_rx.try_recv(), Err(TryRecvError::Empty)));
        assert!(matches!(wake_rx.try_recv(), Err(TryRecvError::Empty)));
    }

    #[test]
    fn com_callback_error_wakes_ui_loop_and_finishes_with_typed_navigation_failure() {
        use std::sync::Mutex;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::{self, TryRecvError};

        let (events_tx, events_rx) = mpsc::channel();
        let (wake_tx, wake_rx) = mpsc::channel();
        let ready = AtomicBool::new(false);
        let failed = AtomicBool::new(false);
        let diagnostic = Mutex::new(super::FirstNavigationDiagnostic::new());
        diagnostic.lock().unwrap().dispatch_attempted();
        super::dispatch_app_navigation_completion(
            Err(windows::core::Error::from(
                windows::Win32::Foundation::E_POINTER,
            )),
            None,
            &events_tx,
            &ready,
            &failed,
            &diagnostic,
            |event| {
                let _ = wake_tx.send(event);
            },
        );

        assert!(
            failed.load(Ordering::Acquire),
            "callback must fail startup immediately"
        );
        assert!(!ready.load(Ordering::Acquire));
        assert!(matches!(events_rx.try_recv(), Err(TryRecvError::Empty)));
        assert!(
            matches!(
                wake_rx.try_recv(),
                Ok(super::WindowsLoopEvent::ProfileReleaseWake)
            ),
            "callback must request a tao event-loop wake for a failed COM result"
        );
        let result = super::finish_app_run_with_diagnostic(
            &diagnostic,
            failed.load(Ordering::Acquire),
            false,
            false,
            0,
        );
        match result {
            Err(WvError::Navigate(message)) => {
                assert!(
                    message.contains("initial renderer navigation failed"),
                    "{message}"
                );
                assert!(
                    message.contains("navigation-completed-com-error"),
                    "{message}"
                );
                assert!(
                    message.contains("is_success_hresult=0x80004003"),
                    "{message}"
                );
            }
            other => panic!("callback failure must produce typed Navigate: {other:?}"),
        }
    }

    #[test]
    fn host_initialized_report_is_sampled_once_and_detects_a_gone_coordinator() {
        let (events, receiver) = std::sync::mpsc::channel();
        let before = std::time::Instant::now();
        assert!(super::report_host_initialized(&events, before));
        match receiver.try_recv() {
            Ok(super::AppWindowEvent::HostInitialized { observed_at }) => {
                assert_eq!(
                    observed_at, before,
                    "use the actual post-acquisition Init time"
                );
            }
            other => panic!("expected the Init milestone, got {other:?}"),
        }
        assert!(receiver.try_recv().is_err(), "one report is one milestone");
        drop(receiver);
        assert!(
            !super::report_host_initialized(&events, before),
            "a dropped coordinator can never publish Ready"
        );
    }

    #[test]
    fn real_tao_navigation_failure_adapter_posts_a_wake() {
        use std::sync::Mutex;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::{self, TryRecvError};
        use std::time::{Duration, Instant};
        use tao::event::Event;
        use tao::event_loop::{ControlFlow, EventLoopBuilder};
        use tao::platform::run_return::EventLoopExtRunReturn;
        use tao::platform::windows::EventLoopBuilderExtWindows;

        // A test-owned Windows event loop exercises the real EventLoopProxy,
        // without creating a WebView2 controller or moving COM off its STA.
        let mut builder = EventLoopBuilder::<super::WindowsLoopEvent>::with_user_event();
        builder.with_any_thread(true);
        builder.with_dpi_aware(false);
        let mut loop_ = builder.build();
        let proxy = loop_.create_proxy();
        let (events_tx, events_rx) = mpsc::channel();
        let ready = AtomicBool::new(false);
        let failed = AtomicBool::new(false);
        let diagnostic = Mutex::new(super::FirstNavigationDiagnostic::new());
        // Simulate shipping's initial navigate_initial() attempt before
        // injecting the native COM error into the real Tao proxy.
        diagnostic.lock().unwrap().dispatch_attempted();

        super::dispatch_app_navigation_completion_with_proxy(
            Err(windows::core::Error::from(
                windows::Win32::Foundation::E_POINTER,
            )),
            None,
            &events_tx,
            &ready,
            &failed,
            &diagnostic,
            &proxy,
        );
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut woke = false;
        let mut first_loop_turn = true;
        loop_.run_return(|event, _, flow| {
            if first_loop_turn {
                first_loop_turn = false;
                diagnostic
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .first_loop_turn();
            }
            if matches!(
                event,
                Event::UserEvent(super::WindowsLoopEvent::ProfileReleaseWake)
            ) {
                woke = true;
                *flow = ControlFlow::Exit;
            } else if Instant::now() >= deadline {
                *flow = ControlFlow::Exit;
            } else {
                *flow = ControlFlow::WaitUntil(deadline);
            }
        });
        assert!(
            woke,
            "production adapter must deliver real Tao wake before 2s"
        );
        assert!(
            diagnostic
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .snapshot()
                .contains("first_loop_turn_at_ms=Some("),
            "the actual Tao callback must record its first message-pump turn"
        );
        assert!(failed.load(Ordering::Acquire));
        assert!(!ready.load(Ordering::Acquire));
        assert!(matches!(events_rx.try_recv(), Err(TryRecvError::Empty)));
        let result = super::finish_app_run_with_diagnostic(
            &diagnostic,
            failed.load(Ordering::Acquire),
            false,
            false,
            0,
        );
        assert!(matches!(result, Err(WvError::Navigate(message)) if
            message.contains("is_success_hresult=0x80004003")));
    }

    #[test]
    fn completed_navigation_and_late_com_error_do_not_wake_or_fail_startup() {
        use std::sync::Mutex;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::{self, TryRecvError};

        let (events_tx, events_rx) = mpsc::channel();
        let (wake_tx, wake_rx) = mpsc::channel();
        let ready = AtomicBool::new(false);
        let failed = AtomicBool::new(false);
        let diagnostic = Mutex::new(super::FirstNavigationDiagnostic::new());
        diagnostic.lock().unwrap().dispatch_attempted();
        super::dispatch_app_navigation_completion(
            Ok(true),
            None,
            &events_tx,
            &ready,
            &failed,
            &diagnostic,
            |event| {
                let _ = wake_tx.send(event);
            },
        );
        assert!(matches!(
            events_rx.try_recv(),
            Ok(super::AppWindowEvent::NavigationReady)
        ));
        assert!(matches!(wake_rx.try_recv(), Err(TryRecvError::Empty)));

        super::dispatch_app_navigation_completion(
            Err(windows::core::Error::from(
                windows::Win32::Foundation::E_POINTER,
            )),
            None,
            &events_tx,
            &ready,
            &failed,
            &diagnostic,
            |event| {
                let _ = wake_tx.send(event);
            },
        );
        assert!(ready.load(Ordering::Acquire));
        assert!(!failed.load(Ordering::Acquire));
        assert!(matches!(events_rx.try_recv(), Err(TryRecvError::Empty)));
        assert!(matches!(wake_rx.try_recv(), Err(TryRecvError::Empty)));
        assert!(super::finish_app_run_with_diagnostic(&diagnostic, false, false, false, 0).is_ok());
    }

    #[test]
    fn permission_mapper_preserves_allow_and_deny() {
        assert_eq!(
            webview2_permission_state(true),
            COREWEBVIEW2_PERMISSION_STATE_ALLOW
        );
        assert_eq!(
            webview2_permission_state(false),
            COREWEBVIEW2_PERMISSION_STATE_DENY
        );
    }

    #[test]
    fn saved_media_grants_are_reconciled_without_touching_other_kinds() {
        for kind in [
            super::COREWEBVIEW2_PERMISSION_KIND_CAMERA,
            super::COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
        ] {
            assert!(saved_media_permission_needs_deny(&SavedPermission {
                kind,
                state: COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                origin: String::from("http://127.0.0.1:41000"),
            }));
            assert!(!saved_media_permission_needs_deny(&SavedPermission {
                kind,
                state: COREWEBVIEW2_PERMISSION_STATE_DENY,
                origin: String::from("http://127.0.0.1:41000"),
            }));
        }
        assert!(!saved_media_permission_needs_deny(&SavedPermission {
            kind: super::COREWEBVIEW2_PERMISSION_KIND(99),
            state: COREWEBVIEW2_PERMISSION_STATE_ALLOW,
            origin: String::from("http://127.0.0.1:41000"),
        }));
    }

    /// KEL-66: the environment options this backend ships must not carry
    /// wry's SmartScreen-disabling browser arguments. `webview2-com` defaults
    /// to an empty argument string; if that default ever changes, or someone
    /// adds `--disable-features` here, this fails.
    #[test]
    fn environment_options_do_not_disable_smartscreen() {
        let options = webview2_com::CoreWebView2EnvironmentOptions::default();
        // SAFETY: reading the freshly constructed options object on this
        // thread; no COM aggregate exists yet.
        let args = unsafe { options.additional_browser_arguments() };
        assert!(
            args.is_empty(),
            "expected no default browser arguments, got: {args}"
        );
        // The options setter is the only way to hand the browser extra flags;
        // the module docs quote wry's old flag string, so scan for the API
        // call rather than the flag text.
        let src = include_str!("mod.rs");
        assert_eq!(
            src.matches("set_additional_browser_arguments").count(),
            1,
            "KEL-66: this backend must not pass browser arguments \
             (the one hit is this test's own scan string)"
        );
    }
}
