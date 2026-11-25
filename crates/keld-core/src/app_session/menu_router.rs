//! Guarded menu installation on the existing primary app link and WV main owner.
//! Lock order: shutdown transition -> current generation/writer -> menu state.
//! Native handles and one-shot activation stamps remain in keld-native on main.

use std::io::Write as _;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use keld_guard::{Principal, capability, verified_manifest::VerifiedManifest};
use keld_ipc::guard_dispatch::dispatch_privileged;
use keld_ipc::{CallError, CorrelationId, FrameKind, IpcError, LIFECYCLE_CHANNEL, LifecycleEvent};
use keld_native::menu::macos::{
    MacApplicationMenu, MacMenuOutcome, MenuActivation, MenuCloseRequest, MenuFocusEvidence,
};
use keld_native::menu::{
    MenuAction, MenuFault, MenuInstallReceipt, MenuRequestV1, MenuRole, decode_menu_request,
};
use keld_wv::wkwebview::AppWindowCommand;
use objc2::MainThreadMarker;

use super::window_registry::WindowOwner;
use super::{
    ActivePrimaryGeneration, HostAppError, PrimaryCallerContext, PrimaryRouterHandle, app_detail,
    app_ipc, encode, with_primary_caller_locked, write_frame,
};

const GUARD_FIX: &str = "Add the exact menu literal to app.system in the verified permissions source and rebuild the app.";
const RETIRED_FIX: &str = "Install a fresh menu from the current authenticated app role; never replay a retired installation.";
const CAPACITY_FIX: &str =
    "Wait for the outstanding menu installation to finish before submitting another installation.";
const UNKNOWN_FIX: &str = "Inspect the Host installation outcome before a fresh deliberate install; never automatically replay an unknown effect.";
// GH480 first-proof terminal diagnostics have one Host-owned registry identity.
// The original typed ERR and its independently registered cause code remain unchanged.
const DIAGNOSTIC_CODE: &str = "KELD-COMPAT-015";
const DIAGNOSTIC_FIX: &str = "Inspect the Host menu diagnostic phase, result and cause code; correct the verified permission or native failure before a fresh deliberate install. Never replay an unknown effect.";

struct MenuWork {
    caller: PrimaryCallerContext,
    correlation: CorrelationId,
    request: MenuRequestV1,
}
#[derive(Clone)]
struct InstalledOwner {
    caller: PrimaryCallerContext,
    generation: u64,
}
const MENU_INTENT_LIFETIME: Duration = Duration::from_secs(5);

struct UnboundQuitIntent {
    owner: InstalledOwner,
    stamp: MenuActivation,
    id: u64,
    expires: Instant,
}

#[derive(Default)]
struct MenuState {
    pending: Option<MenuWork>,
    installed: Option<InstalledOwner>,
    last_quit_intent: u64,
    unbound_quit_intent: Option<UnboundQuitIntent>,
}
impl MenuState {
    fn expire_intent(&mut self, now: Instant) {
        if self
            .unbound_quit_intent
            .as_ref()
            .is_some_and(|n| now >= n.expires)
        {
            self.unbound_quit_intent = None;
        }
    }

    fn take_intent(&mut self, caller: &PrimaryCallerContext, id: u64, now: Instant) -> bool {
        self.expire_intent(now);
        let eligible = self.unbound_quit_intent.as_ref().is_some_and(|n| {
            n.id == id
                && same_caller(&n.owner.caller, caller)
                && self.installed.as_ref().is_some_and(|installed| {
                    same_caller(&installed.caller, caller)
                        && installed.generation == n.owner.generation
                        && n.stamp.generation == installed.generation
                })
        });
        if eligible {
            self.unbound_quit_intent = None;
        }
        eligible
    }

    // An invalid bind may retire only that exact still-unbound N. Accepted N
    // already belongs exclusively to the current transaction ledger.
    fn retire_intent(&mut self, caller: &PrimaryCallerContext, id: u64) {
        if self
            .unbound_quit_intent
            .as_ref()
            .is_some_and(|n| n.id == id && same_caller(&n.owner.caller, caller))
        {
            self.unbound_quit_intent = None;
        }
    }

    // Caller holds transition/current/menu and final Guard/native activation
    // checks. Each accepted native invocation has one new identity. Never
    // overwrite an outstanding N or forward an old unit QuitRequested.
    fn publish_intent(
        &mut self,
        active: &mut ActivePrimaryGeneration,
        owner: &InstalledOwner,
        stamp: MenuActivation,
    ) -> Result<bool, IpcError> {
        self.expire_intent(Instant::now());
        if self.unbound_quit_intent.is_some() {
            return Ok(false);
        }
        let id = self
            .last_quit_intent
            .checked_add(1)
            .ok_or(IpcError::Protocol {
                detail: "native MenuOnly intent sequence exhausted",
            })?;
        self.last_quit_intent = id;
        let payload = encode(&LifecycleEvent::MenuQuitIntent { native_intent: id })?;
        write_frame(
            &mut active.writer,
            FrameKind::Event,
            0,
            LIFECYCLE_CHANNEL,
            CorrelationId(0),
            &payload,
        )?;
        // Publication is the successful write, not when the AppKit target was invoked.
        let expires =
            Instant::now()
                .checked_add(MENU_INTENT_LIFETIME)
                .ok_or(IpcError::Protocol {
                    detail: "MenuOnly intent clock exhausted",
                })?;
        self.unbound_quit_intent = Some(UnboundQuitIntent {
            owner: owner.clone(),
            stamp,
            id,
            expires,
        });
        Ok(true)
    }
}

/// Immutable shared Guard snapshot and one bounded main-thread handoff slot.
/// Neither a channel id nor a subscription confers native menu authority.
pub(super) struct MenuSession {
    verified: VerifiedManifest,
    state: Mutex<MenuState>,
    wake: Sender<AppWindowCommand>,
}

fn same_caller(left: &PrimaryCallerContext, right: &PrimaryCallerContext) -> bool {
    left.identity == right.identity
        && left.attempt == right.attempt
        && Arc::ptr_eq(&left.reader_stop, &right.reader_stop)
}
fn window_owner(caller: &PrimaryCallerContext) -> WindowOwner {
    WindowOwner::new(caller.identity, caller.attempt)
}

impl MenuSession {
    pub(super) fn new(verified: VerifiedManifest, wake: Sender<AppWindowCommand>) -> Self {
        Self {
            verified,
            state: Mutex::new(MenuState::default()),
            wake,
        }
    }
    fn authorize<T>(&self, effect: impl FnOnce() -> T) -> Result<T, CallError> {
        dispatch_privileged(
            self.verified.manifest(),
            Principal::AppProcess,
            capability::MENU,
            "menu",
            |_| effect(),
        )
        .map_err(|denial| CallError::from(&denial))
    }
    /// Caller holds the existing shutdown/current-generation fence. A failure
    /// consumes no native state and is answered once by that caller's writer.
    fn reserve(&self, work: MenuWork) -> Result<(), CallError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| MenuFault::NativeFailure.call_error())?;
        if state.pending.is_some() {
            return Err(CallError::admission_capacity());
        }
        state.pending = Some(work);
        // Existing neutral main-service wake: no new event loop/transport/queue.
        if self.wake.send(AppWindowCommand::MacAuthWake).is_err() {
            state.pending = None;
            return Err(MenuFault::NativeFailure.call_error());
        }
        Ok(())
    }
    /// Called under the current-generation lock before closing its link. The
    /// existing retirement writer owns any best-effort ERR; take exactly once.
    pub(super) fn take_pending_for_retirement(
        &self,
        retired: WindowOwner,
        error: &CallError,
    ) -> Result<Option<CorrelationId>, HostAppError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| app_detail("menu retirement", "menu lock poisoned"))?;
        let Some(pending) = state
            .pending
            .as_ref()
            .filter(|work| window_owner(&work.caller) == retired)
        else {
            return Ok(None);
        };
        let correlation = pending.correlation;
        let attempt = pending.caller.attempt;
        state.pending = None;
        report_retired_install(error, attempt, correlation);
        Ok(Some(correlation))
    }
    /// All role-retirement paths already converge on Core's window-owner
    /// retirement; no second generation state machine is introduced here.
    pub(super) fn retire(&self, retired: WindowOwner) -> Result<(), HostAppError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| app_detail("menu retirement", "menu lock poisoned"))?;
        let pending = state
            .pending
            .as_ref()
            .is_some_and(|work| window_owner(&work.caller) == retired);
        let installed = state
            .installed
            .as_ref()
            .is_some_and(|owner| window_owner(&owner.caller) == retired);
        if pending && let Some(work) = state.pending.take() {
            report_retired_install(
                &CallError::generation_retired(),
                work.caller.attempt,
                work.correlation,
            );
        }
        if installed {
            state.installed = None;
        }
        if state
            .unbound_quit_intent
            .as_ref()
            .is_some_and(|n| window_owner(&n.owner.caller) == retired)
        {
            state.unbound_quit_intent = None;
        }
        drop(state);
        if pending || installed {
            let _ = self.wake.send(AppWindowCommand::MacAuthWake);
        }
        Ok(())
    }
    // Existing menu owner lock; caller holds current-generation fence.
    pub(super) fn consume_menu_only_intent(&self, caller: &PrimaryCallerContext, id: u64) -> bool {
        self.state
            .lock()
            .is_ok_and(|mut state| state.take_intent(caller, id, Instant::now()))
    }

    pub(super) fn retire_unbound_menu_only_intent(&self, caller: &PrimaryCallerContext, id: u64) {
        if let Ok(mut state) = self.state.lock() {
            state.retire_intent(caller, id);
        }
    }

    pub(super) fn expire_menu_only_intent(&self, now: Instant) {
        if let Ok(mut state) = self.state.lock() {
            state.expire_intent(now);
        }
    }

    pub(super) fn menu_only_work_clear(&self) -> bool {
        self.state.lock().is_ok_and(|state| state.pending.is_none())
    }

    /// A duplicate outstanding correlation is terminal; distinct fresh calls
    /// remain decodable so the route can emit one typed/captured capacity ERR.
    pub(super) fn admission(
        &self,
        attempt: u32,
        correlation: CorrelationId,
    ) -> keld_ipc::link::GuardedCallAdmission {
        let Ok(state) = self.state.lock() else {
            return keld_ipc::link::GuardedCallAdmission::RejectSession;
        };
        if state
            .pending
            .as_ref()
            .is_some_and(|work| work.caller.attempt == attempt && work.correlation == correlation)
        {
            keld_ipc::link::GuardedCallAdmission::RejectSession
        } else {
            keld_ipc::link::GuardedCallAdmission::Admit
        }
    }
}

// This is the one formatting/output owner, shared by every install terminal and
// unsupported native activation. Only trusted code/fix metadata, native stamp,
// menu identity result, and static native failure detail are rendered.
struct Diagnostic<'a> {
    error: &'a CallError,
    phase: &'static str,
    result: &'static str,
    correlation: u32,
    role: Option<u32>,
    generation: Option<u64>,
    ticket: Option<&'static str>,
    fix: &'static str,
    activation: Option<ActivationEvidence>,
}
/// Only Host-minted stamp fields and a native-owned static failure reason.
/// No menu label, window address, IPC payload or application callback is logged.
#[derive(Clone, Copy)]
struct ActivationEvidence {
    stamp: MenuActivation,
    action: Option<MenuAction>,
    tree_current_before_dispatch: bool,
    focus: Option<MenuFocusEvidence>,
    reason: &'static str,
}
fn native_reason(error: &IpcError) -> &'static str {
    match error {
        IpcError::Protocol { detail } => detail,
        _ => "native action returned a non-protocol error",
    }
}
impl std::fmt::Display for Diagnostic<'_> {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut record = serde_json::json!({
            "code": DIAGNOSTIC_CODE,
            "cause_code": self.error.code.as_str(),
            "phase": self.phase,
            "result": self.result,
            "correlation": (self.correlation != 0).then_some(self.correlation),
            "role_generation": self.role,
            "menu_generation": self.generation,
            "ticket": self.ticket,
            "fix": DIAGNOSTIC_FIX,
            "cause_fix": self.fix,
        });
        if let Some(evidence) = self.activation {
            let fields = record.as_object_mut().ok_or(std::fmt::Error)?;
            fields.insert(
                "activation_generation".to_owned(),
                serde_json::json!(evidence.stamp.generation),
            );
            fields.insert(
                "activation_command".to_owned(),
                serde_json::json!(evidence.stamp.command),
            );
            fields.insert(
                "activation_sequence".to_owned(),
                serde_json::json!(evidence.stamp.sequence),
            );
            fields.insert(
                "native_action".to_owned(),
                serde_json::json!(evidence.action.map(|action| format!("{action:?}"))),
            );
            fields.insert(
                "native_tree_current_before_dispatch".to_owned(),
                serde_json::json!(evidence.tree_current_before_dispatch),
            );
            fields.insert(
                "native_cause".to_owned(),
                serde_json::json!(evidence.reason),
            );
            if let Some(focus) = evidence.focus {
                for (name, value) in [
                    ("app_active_at_click", focus.at_click.app_active),
                    ("key_window_at_click", focus.at_click.key_window_present),
                    ("main_window_at_click", focus.at_click.main_window_present),
                    (
                        "app_active_before_dispatch",
                        focus.before_dispatch.app_active,
                    ),
                    (
                        "key_window_before_dispatch",
                        focus.before_dispatch.key_window_present,
                    ),
                    (
                        "main_window_before_dispatch",
                        focus.before_dispatch.main_window_present,
                    ),
                ] {
                    fields.insert(name.to_owned(), serde_json::json!(value));
                }
            }
        }
        out.write_str(&record.to_string())
    }
}
fn diagnostic(record: &Diagnostic<'_>) {
    // Logging is best effort; do not retry an already-performed native effect
    // or produce a second terminal when the inherited stderr sink is closed.
    let _ = writeln!(std::io::stderr().lock(), "{record}");
}
/// Existing post-Quit drain and pending-call retirement share this exact
/// diagnostic owner; only the generic writer emits their canonical ERR frame.
pub(super) fn report_retired_install(error: &CallError, attempt: u32, correlation: CorrelationId) {
    let result = if error.code == "KELD-IPC-024" {
        "denied"
    } else {
        "effect-unknown"
    };
    diagnostic(&Diagnostic {
        error,
        phase: "install",
        result,
        correlation: correlation.0,
        role: Some(attempt),
        generation: None,
        ticket: None,
        fix: RETIRED_FIX,
        activation: None,
    });
}

fn install_error(
    active: &mut ActivePrimaryGeneration,
    correlation: CorrelationId,
    error: &CallError,
    result: &'static str,
    fix: &'static str,
) -> Result<(), HostAppError> {
    diagnostic(&Diagnostic {
        error,
        phase: "install",
        result,
        correlation: correlation.0,
        role: Some(active.attempt),
        generation: None,
        ticket: None,
        fix,
        activation: None,
    });
    keld_ipc::write_call_error(
        &mut active.writer,
        keld_ipc::channel_table::MENU.id(),
        correlation,
        error,
    )
    .map_err(|source| app_ipc("menu correlated ERR", &source))
}
fn install_reply(
    active: &mut ActivePrimaryGeneration,
    correlation: CorrelationId,
    receipt: MenuInstallReceipt,
) -> Result<(), HostAppError> {
    let result = (|| {
        let bytes = encode(&receipt).map_err(|source| app_ipc("menu receipt encode", &source))?;
        write_frame(
            &mut active.writer,
            FrameKind::Reply,
            0,
            keld_ipc::channel_table::MENU.id(),
            correlation,
            &bytes,
        )
        .map_err(|source| app_ipc("menu correlated receipt", &source))
    })();
    if result.is_err() {
        diagnostic(&Diagnostic {
            error: &MenuFault::NativeFailure.call_error(),
            phase: "install",
            result: "effect-unknown",
            correlation: correlation.0,
            role: Some(active.attempt),
            generation: Some(receipt.generation),
            ticket: None,
            fix: UNKNOWN_FIX,
            activation: None,
        });
    }
    result
}

impl PrimaryRouterHandle {
    /// Forward Dock/AppleEvent Quit only to the already subscribed, Ready,
    /// current original-app owner. `AppKit` has already canceled termination.
    /// Bun's existing before-quit and GH531 RequestClose/CloseReply own veto.
    pub(super) fn native_os_quit_requested(&self, source_attempt: u32) -> Result<(), HostAppError> {
        let _transition = self.shutdown.transition_guard();
        if source_attempt == 0
            || !self.shutdown.is_running()
            || !self.window_ready.load(super::Ordering::Acquire)
        {
            return Ok(());
        }
        let mut current = self
            .current
            .lock()
            .map_err(|_| app_detail("native OS Quit", "current generation lock poisoned"))?;
        let Some(active) = current.as_ref() else {
            return Ok(());
        };
        if active.menu_quit.is_some()
            || active.attempt != source_attempt
            || active.reader_stop.load(super::Ordering::Acquire)
        {
            return Ok(());
        }
        let attempt = active.attempt;
        let selected =
            self.windows
                .as_ref()
                .map_or(Ok::<bool, HostAppError>(false), |windows| {
                    let windows = windows.lock().map_err(|_| {
                        app_detail("native OS Quit", "original registry lock poisoned")
                    })?;
                    Ok(windows.native_quit_ready_attempt == source_attempt
                        && windows
                            .native_quit_source_attempt
                            .load(super::Ordering::Acquire)
                            == source_attempt
                        && windows.original_menu_quit_selected(WindowOwner::new(
                            active.identity,
                            attempt,
                        )))
                })?;
        if !selected {
            return Ok(());
        }
        let result = publish_quit_requested(
            current
                .as_mut()
                .ok_or_else(|| app_detail("native OS Quit", "current generation disappeared"))?,
        );
        match result {
            Ok(()) => Ok(()),
            Err(source) => {
                // A failed write never permits AppKit or another generation to
                // infer a successful close. Preserve the exact error and retire
                // the same current role through the existing shutdown owner.
                let primary = app_ipc("native OS QuitRequested write", &source);
                let retirement = self.retire_current_generation_locked(
                    &mut current,
                    attempt,
                    "native OS Quit intent retired after failed write",
                    "native OS Quit intent link close",
                );
                Err(super::append_app_cleanup(primary, [retirement]))
            }
        }
    }
    fn original_menu_quit_selected(
        &self,
        caller: &PrimaryCallerContext,
    ) -> Result<bool, HostAppError> {
        if !self.window_ready.load(super::Ordering::Acquire) {
            return Ok(false);
        }
        self.windows.as_ref().map_or(Ok(false), |windows| {
            let windows = windows
                .lock()
                .map_err(|_| app_detail("native menu Quit selection", "window lock poisoned"))?;
            Ok(windows.original_menu_quit_selected(window_owner(caller)))
        })
    }
    pub(super) fn dispatch_menu(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        payload: &[u8],
    ) -> Result<(), HostAppError> {
        with_primary_caller_locked(&self.current, &self.shutdown, caller, |current| {
            let active = current
                .as_mut()
                .ok_or_else(|| app_detail("menu request", "current caller disappeared"))?;
            let Some(session) = &self.menu else {
                return install_error(
                    active,
                    correlation,
                    &MenuFault::NativeFailure.call_error(),
                    "native-failed",
                    MenuFault::NativeFailure.fix(),
                );
            };
            // Guard precedes payload decoding/native admission. Caller identity
            // was fenced by the existing authenticated reader immediately above.
            if let Err(error) = session.authorize(|| ()) {
                return install_error(active, correlation, &error, "denied", GUARD_FIX);
            }
            let Ok(request) = decode_menu_request(payload) else {
                return install_error(
                    active,
                    correlation,
                    &MenuFault::InvalidProjection.call_error(),
                    "denied",
                    MenuFault::InvalidProjection.fix(),
                );
            };
            if let Err(error) = session.reserve(MenuWork {
                caller: caller.clone(),
                correlation,
                request,
            }) {
                let fix = if error.code == "KELD-IPC-005" {
                    CAPACITY_FIX
                } else {
                    MenuFault::NativeFailure.fix()
                };
                let result = if error.code == "KELD-IPC-005" {
                    "denied"
                } else {
                    "native-failed"
                };
                return install_error(active, correlation, &error, result, fix);
            }
            Ok(())
        })
    }
}

// Called only inside the final canonical menu Guard effect and current-role
// fence. This unit carries intent, not a terminal Quit/permission/window cause.
fn publish_quit_requested(active: &mut ActivePrimaryGeneration) -> Result<(), IpcError> {
    let payload = encode(&LifecycleEvent::QuitRequested)?;
    write_frame(
        &mut active.writer,
        FrameKind::Event,
        0,
        LIFECYCLE_CHANNEL,
        CorrelationId(0),
        &payload,
    )
}
fn retire_quit_intent_write_failure(
    router: &PrimaryRouterHandle,
    current: &mut Option<ActivePrimaryGeneration>,
    attempt: u32,
    source: &IpcError,
    menu_state: std::sync::MutexGuard<'_, MenuState>,
) -> HostAppError {
    // Retirement re-enters this same menu owner. The current/transition fence
    // remains held by the caller, while the menu state lock ends before it.
    drop(menu_state);
    let primary = app_ipc("native menu QuitRequested write", source);
    let retirement = router.retire_current_generation_locked(
        current,
        attempt,
        "native menu Quit intent retired after failed write",
        "native menu Quit intent link close",
    );
    super::append_app_cleanup(primary, [retirement])
}

/// Main-thread-only native owner composed into the existing WV service closure.
pub(super) struct MenuMainOwner {
    session: Arc<MenuSession>,
    native: MacApplicationMenu,
}
impl MenuMainOwner {
    pub(super) fn new(main: MainThreadMarker, session: Arc<MenuSession>) -> Self {
        let wake = session.wake.clone();
        Self {
            session,
            native: MacApplicationMenu::new(main, move || {
                let _ = wake.send(AppWindowCommand::MacAuthWake);
            }),
        }
    }
    /// Main-service drive is cold native work. Shutdown/current locks remain
    /// held through the final Guard callback and effect to linearize retirement.
    pub(super) fn drive(
        &mut self,
        router: &PrimaryRouterHandle,
        request_close: &mut MenuCloseRequest<'_>,
        stopping: bool,
    ) -> Result<(), HostAppError> {
        if stopping || !router.shutdown.is_running() {
            self.native.cancel();
            let mut state = self
                .session
                .state
                .lock()
                .map_err(|_| app_detail("menu shutdown", "menu lock poisoned"))?;
            state.installed = None;
            state.unbound_quit_intent = None;
            if let Some(work) = state.pending.take() {
                report_retired_install(
                    &CallError::generation_retired(),
                    work.caller.attempt,
                    work.correlation,
                );
            }
            return Ok(());
        }
        self.install_pending(router)?;
        self.dispatch_activation(router, request_close)
    }
    fn install_pending(&mut self, router: &PrimaryRouterHandle) -> Result<(), HostAppError> {
        let caller = self
            .session
            .state
            .lock()
            .map_err(|_| app_detail("menu install", "menu lock poisoned"))?
            .pending
            .as_ref()
            .map(|work| work.caller.clone());
        let Some(caller) = caller else {
            return Ok(());
        };
        let mut entered = false;
        let result =
            with_primary_caller_locked(&router.current, &router.shutdown, &caller, |current| {
                entered = true;
                let active = current
                    .as_mut()
                    .ok_or_else(|| app_detail("menu install", "current caller disappeared"))?;
                let mut state = self
                    .session
                    .state
                    .lock()
                    .map_err(|_| app_detail("menu install", "menu lock poisoned"))?;
                let work = state
                    .pending
                    .take()
                    .ok_or_else(|| app_detail("menu install", "reserved request disappeared"))?;
                let installed = self
                    .session
                    .authorize(|| self.native.install(&work.request));
                match installed {
                    Err(error) => {
                        install_error(active, work.correlation, &error, "denied", GUARD_FIX)
                    }
                    Ok(Err(_)) => install_error(
                        active,
                        work.correlation,
                        &MenuFault::NativeFailure.call_error(),
                        "native-failed",
                        MenuFault::NativeFailure.fix(),
                    ),
                    Ok(Ok(receipt)) => {
                        // An intent from the replaced native menu is no longer bindable.
                        state.unbound_quit_intent = None;
                        state.installed = Some(InstalledOwner {
                            caller: work.caller,
                            generation: receipt.generation,
                        });
                        install_reply(active, work.correlation, receipt)
                    }
                }
            });
        if !entered {
            self.session.retire(window_owner(&caller))?;
        }
        result
    }
    fn dispatch_activation(
        &mut self,
        router: &PrimaryRouterHandle,
        request_close: &mut MenuCloseRequest<'_>,
    ) -> Result<(), HostAppError> {
        let owner = self
            .session
            .state
            .lock()
            .map_err(|_| app_detail("menu activation", "menu lock poisoned"))?
            .installed
            .clone();
        let Some(owner) = owner else {
            self.native.cancel();
            return Ok(());
        };
        let mut entered = false;
        let result = with_primary_caller_locked(
            &router.current,
            &router.shutdown,
            &owner.caller,
            |current| {
                entered = true;
                let active = current
                    .as_mut()
                    .ok_or_else(|| app_detail("native menu Quit", "current caller disappeared"))?;
                let Some(activation) = self.native.poll_activation() else {
                    return Ok(());
                };
                // Observe the exact AppKit menu before the final dispatch gate.
                // This is never cached as permission or used to skip that gate.
                let tree_current_before_dispatch = self.native.installed_tree_matches_main_menu();
                let focus = self.native.focus_evidence(activation);
                let action = self.native.action(activation);
                let evidence = ActivationEvidence {
                    stamp: activation,
                    action: action.as_ref().ok().copied(),
                    tree_current_before_dispatch,
                    focus,
                    reason: "native menu activation reached dispatch",
                };
                if activation.generation != owner.generation || action.is_err() {
                    discard_invalid_activation(&mut self.native, &owner, &action, evidence);
                    return Ok(());
                }
                // Selection is queried only for Quit, before the menu-state
                // lock; no new window lock/dependency is added to native Edit.
                let (menu_only_selected, original_selected) = quit_route(
                    router,
                    &owner,
                    active,
                    matches!(action, Ok(MenuAction::NativeRole(MenuRole::Quit))),
                )?;
                let mut state = self
                    .session
                    .state
                    .lock()
                    .map_err(|_| app_detail("menu activation", "menu lock poisoned"))?;
                if !state.installed.as_ref().is_some_and(|current| {
                    current.generation == owner.generation
                        && same_caller(&current.caller, &owner.caller)
                }) {
                    self.native.cancel();
                    return Ok(());
                }
                // The sole final guard callback contains native dispatch, rather
                // than returning a transferable permit or cached allow bit.
                let mut quit_requested = false;
                let mut quit_write_failure = None;
                let outcome = self.session.authorize(|| {
                    let outcome = self.native.dispatch(activation, request_close)?;
                    if outcome == MacMenuOutcome::UnsupportedQuit {
                        if menu_only_selected {
                            match state.publish_intent(active, &owner, activation) {
                                Ok(published) => quit_requested = published,
                                Err(source) => quit_write_failure = Some(source),
                            }
                        } else if original_selected {
                            match publish_quit_requested(active) {
                                Ok(()) => quit_requested = true,
                                Err(source) => quit_write_failure = Some(source),
                            }
                        }
                    }
                    Ok::<_, IpcError>(outcome)
                });
                if let Some(source) = quit_write_failure {
                    // Retirement re-enters the existing menu owner: release that
                    // state lock first while retaining transition/current fences.
                    return Err(retire_quit_intent_write_failure(
                        router,
                        current,
                        owner.caller.attempt,
                        &source,
                        state,
                    ));
                }
                finish_menu_activation(
                    &mut self.native,
                    &mut state,
                    &owner,
                    outcome,
                    quit_requested,
                    evidence,
                );
                Ok(())
            },
        );
        if !entered {
            self.native.cancel();
            self.session.retire(window_owner(&owner.caller))?;
        }
        result
    }
}
fn quit_route(
    router: &PrimaryRouterHandle,
    owner: &InstalledOwner,
    active: &ActivePrimaryGeneration,
    native_quit: bool,
) -> Result<(bool, bool), HostAppError> {
    if !native_quit {
        Ok((false, false))
    } else if active.menu_quit.is_some() {
        Ok((router.menu_only_native_selected(&owner.caller)?, false))
    } else {
        Ok((false, router.original_menu_quit_selected(&owner.caller)?))
    }
}

fn discard_invalid_activation(
    native: &mut MacApplicationMenu,
    owner: &InstalledOwner,
    action: &Result<MenuAction, IpcError>,
    evidence: ActivationEvidence,
) {
    let reason = if evidence.stamp.generation == owner.generation {
        action
            .as_ref()
            .err()
            .map_or("native menu action lookup failed", native_reason)
    } else {
        "activation generation differs from installed menu owner"
    };
    native.discard(evidence.stamp);
    activation_fault(
        MenuFault::NativeFailure,
        owner.caller.attempt,
        owner.generation,
        None,
        ActivationEvidence { reason, ..evidence },
    );
}
fn finish_menu_activation(
    native: &mut MacApplicationMenu,
    state: &mut MenuState,
    owner: &InstalledOwner,
    outcome: Result<Result<MacMenuOutcome, IpcError>, CallError>,
    quit_requested: bool,
    evidence: ActivationEvidence,
) {
    match outcome {
        Err(error) => {
            native.cancel();
            state.installed = None;
            diagnostic(&Diagnostic {
                error: &error,
                phase: "activation",
                result: "denied",
                correlation: 0,
                role: Some(owner.caller.attempt),
                generation: Some(owner.generation),
                ticket: None,
                fix: GUARD_FIX,
                activation: None,
            });
        }
        Ok(Err(error)) => activation_fault(
            MenuFault::NativeFailure,
            owner.caller.attempt,
            owner.generation,
            None,
            ActivationEvidence {
                reason: native_reason(&error),
                ..evidence
            },
        ),
        Ok(Ok(MacMenuOutcome::UnsupportedResponder)) => activation_fault(
            MenuFault::NativeFailure,
            owner.caller.attempt,
            owner.generation,
            None,
            ActivationEvidence {
                reason: "native focused responder did not handle menu action",
                ..evidence
            },
        ),
        Ok(Ok(MacMenuOutcome::UnsupportedClick)) => activation_fault(
            MenuFault::UnsupportedClick,
            owner.caller.attempt,
            owner.generation,
            Some("GH556"),
            ActivationEvidence {
                reason: "unsupported native menu callback",
                ..evidence
            },
        ),
        // An intent write is not native/app Quit completion.
        Ok(Ok(MacMenuOutcome::UnsupportedQuit)) if quit_requested => {}
        Ok(Ok(MacMenuOutcome::UnsupportedQuit)) => activation_fault(
            MenuFault::UnsupportedQuit,
            owner.caller.attempt,
            owner.generation,
            Some("GH563"),
            ActivationEvidence {
                reason: "native Quit lacks admitted original selection",
                ..evidence
            },
        ),
        Ok(Ok(MacMenuOutcome::Applied | MacMenuOutcome::CloseRequested)) => {}
    }
}

fn activation_fault(
    fault: MenuFault,
    attempt: u32,
    generation: u64,
    ticket: Option<&'static str>,
    evidence: ActivationEvidence,
) {
    let result = if ticket.is_some() {
        "unsupported"
    } else {
        "native-failed"
    };
    diagnostic(&Diagnostic {
        error: &fault.call_error(),
        phase: "activation",
        result,
        correlation: 0,
        role: Some(attempt),
        generation: Some(generation),
        ticket,
        fix: fault.fix(),
        activation: Some(evidence),
    });
}

#[cfg(test)]
mod activation_diagnostic_tests {
    use super::*;
    use keld_native::menu::macos::MenuFocusSnapshot;

    #[test]
    fn native_failure_retains_stamped_command_tree_identity_and_exact_static_cause() {
        let diagnostic = Diagnostic {
            error: &MenuFault::NativeFailure.call_error(),
            phase: "activation",
            result: "native-failed",
            correlation: 0,
            role: Some(1),
            generation: Some(1),
            ticket: None,
            fix: MenuFault::NativeFailure.fix(),
            activation: Some(ActivationEvidence {
                stamp: MenuActivation {
                    generation: 1,
                    command: 13,
                    sequence: 2,
                },
                action: Some(MenuAction::NativeRole(MenuRole::Quit)),
                tree_current_before_dispatch: false,
                focus: Some(MenuFocusEvidence {
                    at_click: MenuFocusSnapshot {
                        app_active: false,
                        key_window_present: false,
                        main_window_present: true,
                    },
                    before_dispatch: MenuFocusSnapshot {
                        app_active: true,
                        key_window_present: true,
                        main_window_present: true,
                    },
                }),
                reason: native_reason(&IpcError::Protocol {
                    detail: "native menu tree is no longer installed",
                }),
            }),
        };
        let line = diagnostic.to_string();
        let parsed: serde_json::Value =
            serde_json::from_str(&line).expect("complete native activation JSONL");
        assert_eq!(parsed["code"], "KELD-COMPAT-015");
        assert_eq!(parsed["cause_code"], "KELD-NATIVE-017");
        assert_eq!(parsed["fix"], DIAGNOSTIC_FIX);
        assert_eq!(parsed["cause_fix"], MenuFault::NativeFailure.fix());
        assert_eq!(parsed["phase"], "activation");
        assert_eq!(parsed["result"], "native-failed");
        assert!(parsed["correlation"].is_null());
        assert_eq!(parsed["role_generation"], 1);
        assert_eq!(parsed["menu_generation"], 1);
        assert!(parsed["ticket"].is_null());
        assert_eq!(parsed["activation_generation"], 1);
        assert_eq!(parsed["activation_command"], 13);
        assert_eq!(parsed["activation_sequence"], 2);
        assert_eq!(parsed["native_action"], "NativeRole(Quit)");
        assert_eq!(parsed["native_tree_current_before_dispatch"], false);
        assert_eq!(
            parsed["native_cause"],
            "native menu tree is no longer installed"
        );
        assert_eq!(parsed["app_active_at_click"], false);
        assert_eq!(parsed["key_window_at_click"], false);
        assert_eq!(parsed["main_window_at_click"], true);
        assert_eq!(parsed["app_active_before_dispatch"], true);
        assert_eq!(parsed["key_window_before_dispatch"], true);
        assert_eq!(parsed["main_window_before_dispatch"], true);
        assert!(!line.contains("0x"), "native handles must stay private");
    }

    #[test]
    fn focus_diagnostic_preserves_all_six_independent_observations() {
        for mask in 0_u8..64 {
            let flags = std::array::from_fn::<_, 6, _>(|bit| mask & (1 << bit) != 0);
            let diagnostic = Diagnostic {
                error: &MenuFault::NativeFailure.call_error(),
                phase: "activation",
                result: "native-failed",
                correlation: 0,
                role: Some(1),
                generation: Some(1),
                ticket: None,
                fix: MenuFault::NativeFailure.fix(),
                activation: Some(ActivationEvidence {
                    stamp: MenuActivation {
                        generation: 1,
                        command: 17,
                        sequence: 3,
                    },
                    action: Some(MenuAction::NativeRole(MenuRole::Close)),
                    tree_current_before_dispatch: true,
                    focus: Some(MenuFocusEvidence {
                        at_click: MenuFocusSnapshot {
                            app_active: flags[0],
                            key_window_present: flags[1],
                            main_window_present: flags[2],
                        },
                        before_dispatch: MenuFocusSnapshot {
                            app_active: flags[3],
                            key_window_present: flags[4],
                            main_window_present: flags[5],
                        },
                    }),
                    reason: "native menu action had no key window at click",
                }),
            };
            let line = diagnostic.to_string();
            let fields: serde_json::Value =
                serde_json::from_str(&line).expect("native activation JSONL");
            for (index, key) in [
                "app_active_at_click",
                "key_window_at_click",
                "main_window_at_click",
                "app_active_before_dispatch",
                "key_window_before_dispatch",
                "main_window_before_dispatch",
            ]
            .iter()
            .enumerate()
            {
                assert_eq!(fields[*key], flags[index], "mask {mask} field {key}");
            }
        }
    }
}

#[cfg(test)]
mod tests;
