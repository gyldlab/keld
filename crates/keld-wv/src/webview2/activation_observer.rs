//! UI-thread work at Tao's outer message boundary: public foreground
//! observation, and entry to Core's test-gated native dialog modal.
//!
//! Core retains public focus state and filtering. This observer remembers only
//! the last foreground HWND sampled, then asks the current live resource owner for facts.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};
use std::time::Instant;

use tao::event::Event;
use tao::event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::EventLoopBuilderExtWindows as _;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, TranslateMessage};

use super::managed_app::ManagedWindows;
use super::{
    ProfileErrorKind, ProfileReleaseFault, ProfileReleaseWait, WindowsLoopEvent,
    profile_failure_with, view_host,
};
use crate::engine::AppWindowCommand;
use crate::{WebviewId, WvError};

/// The engine constructors require this set, including native fixture engines.
pub(super) struct EngineEventLoop {
    pub(super) native: EventLoop<WindowsLoopEvent>,
    pub(super) observer: Rc<ActivationObserver>,
    pub(super) modal: Rc<ModalEntry>,
}

impl EngineEventLoop {
    pub(super) fn build(builder: &mut EventLoopBuilder<WindowsLoopEvent>) -> Self {
        let observer = Rc::new(ActivationObserver::default());
        let hook = Rc::clone(&observer);
        let modal = Rc::new(ModalEntry::default());
        let modal_hook = Rc::clone(&modal);
        // Tao 0.37.2 calls this after outer GetMessageW and before dispatch.
        // Its window callback requests an internal paint even when it suppresses
        // Focused after focus moved to a WebView child. Rust never reads the MSG;
        // only Translate/DispatchMessageW receive it, before a native modal.
        // https://docs.rs/tao/0.37.2/tao/platform/windows/trait.EventLoopBuilderExtWindows.html#tymethod.with_msg_hook
        builder.with_msg_hook(move |msg| {
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            super::t2_test_observation::outer_dispatch_boundary();
            hook.observe();
            modal_hook.enter_from_hook(|| dispatch_now(msg.cast::<MSG>()))
        });
        Self {
            native: builder.build(),
            observer,
            modal,
        }
    }
}

/// Dispatch the message in hand exactly as Tao would after a `false` hook.
///
/// Accepted limit (L3): in an unwinding (test) build, a handler panic during
/// this dispatch is stored by Tao and rethrown only after the hook returns, so
/// the modal entered next runs un-serviced until then. The release profile
/// uses `panic = "abort"`, where the process ends at the panic instead.
#[allow(
    unsafe_code,
    reason = "GH1189 dispatch Tao's MSG before a native modal"
)]
fn dispatch_now(msg: *const MSG) {
    // SAFETY: Tao passes `&mut msg` that its GetMessageW just filled; it stays
    // valid and unaliased for this hook call. These are the same two calls,
    // with the same pointer, that Tao makes when the hook returns `false`.
    // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-dispatchmessagew
    unsafe {
        let _ = TranslateMessage(msg);
        DispatchMessageW(msg);
    }
}

/// Resolves a live registry view to its native window, on the UI thread, at
/// the moment of the call. The HWND must not be retained across queued work.
pub type ModalParent<'a> = dyn FnMut(WebviewId) -> Option<HWND> + 'a;

/// Core's Windows native dialog owner (GH-1189 T-1). Both methods run only on
/// the STA UI thread; neither may hold a lock across a native call.
pub trait NativeModalOwner {
    /// Enter at most one queued native modal. Called only from Tao's outer
    /// message hook: after `GetMessageW`, outside Tao's event handler and
    /// outside every `WebView2` callback. It may block inside the modal's own
    /// message loop; Tao then re-enters the handler, which calls
    /// [`Self::service`] and holds back every other App command. `arm` posts
    /// one wake so that `service` runs once inside the modal loop.
    ///
    /// # Errors
    ///
    /// A custody or event-channel failure; the loop then ends as Fatal.
    fn present(
        &self,
        parent: &mut ModalParent<'_>,
        stopping: bool,
        arm: &dyn Fn(),
    ) -> Result<(), WvError>;

    /// Whether queued work waits for [`Self::present`] and no modal is shown.
    fn pending(&self) -> bool;

    /// Dismiss an active modal whose cancellation, parent, deadline or session
    /// ended. Returns when it must run again, if no event arrives first.
    ///
    /// # Errors
    ///
    /// A custody failure or a refused native dismissal.
    fn service(
        &self,
        live: &mut dyn FnMut(WebviewId) -> bool,
        stopping: bool,
    ) -> Result<Option<Instant>, WvError>;
}

/// FIFO rule for App commands around a native modal. While `presenting`, every
/// App command except the wake is held, so Quit, Fatal or a parent Destroy can
/// never run under `Show`. Afterwards, while anything is held, each App
/// delivery (a bare wake included) appends its command and dispatches the
/// oldest held one, so commands keep their Core order.
#[derive(Default)]
struct CommandGate {
    presenting: bool,
    held: VecDeque<AppWindowCommand>,
}

impl CommandGate {
    /// The command to dispatch now, and whether another wake is owed.
    fn route(&mut self, command: AppWindowCommand) -> (Option<AppWindowCommand>, bool) {
        if self.presenting {
            if command != AppWindowCommand::MacDialogWake {
                self.held.push_back(command);
            }
            return (None, false);
        }
        if self.held.is_empty() {
            return (Some(command), false);
        }
        if command != AppWindowCommand::MacDialogWake {
            self.held.push_back(command);
        }
        let next = self.held.pop_front();
        (next, !self.held.is_empty())
    }

    fn holds_destroy(&self, view: WebviewId) -> bool {
        self.held
            .iter()
            .any(|command| *command == AppWindowCommand::DestroyWindow { view })
    }

    fn holds_terminal(&self) -> bool {
        self.held
            .iter()
            .any(|command| matches!(command, AppWindowCommand::Quit | AppWindowCommand::Fatal))
    }
}

struct ModalBinding {
    owner: Rc<dyn NativeModalOwner>,
    parent: Box<dyn Fn(WebviewId) -> Option<HWND>>,
    wake: Box<dyn Fn()>,
    /// The loop is ending: terminal intent or a release fault. A dispatch that
    /// records a browser failure keeps the parent alive until it returns, so
    /// the entry after it must still see the stop.
    stopping: Box<dyn Fn() -> bool>,
}

/// The one modal-entry slot. Empty unless Core installed an owner, so the
/// product hook costs one `Option` check per outer message.
#[derive(Default)]
pub(super) struct ModalEntry {
    owner: RefCell<Option<Rc<dyn NativeModalOwner>>>,
    binding: OnceCell<ModalBinding>,
    // Borrowed only inside single statements below; no native call or owner
    // callback runs while it is borrowed mutably.
    gate: RefCell<CommandGate>,
    next_service: Cell<Option<Instant>>,
}

impl ModalEntry {
    pub(super) fn install(&self, owner: Rc<dyn NativeModalOwner>) {
        *self.owner.borrow_mut() = Some(owner);
    }

    /// Bind the installed owner to this loop's live windows and wake proxy.
    pub(super) fn attach(
        &self,
        windows: &Rc<RefCell<ManagedWindows>>,
        wake: EventLoopProxy<WindowsLoopEvent>,
        stopping: Box<dyn Fn() -> bool>,
    ) -> Result<(), WvError> {
        let Some(owner) = self.owner.borrow_mut().take() else {
            return Ok(());
        };
        let windows = Rc::downgrade(windows);
        self.bind(ModalBinding {
            owner,
            parent: Box::new(move |view| {
                windows.upgrade().and_then(|windows| {
                    windows
                        .try_borrow()
                        .ok()
                        .and_then(|windows| windows.hwnd(view))
                })
            }),
            wake: Box::new(move || {
                // Delivery is a prompt only; Core's custody state is authoritative.
                let _ = wake.send_event(WindowsLoopEvent::App(AppWindowCommand::MacDialogWake));
            }),
            stopping,
        })
    }

    fn bind(&self, binding: ModalBinding) -> Result<(), WvError> {
        if self.binding.set(binding).is_err() {
            return Err(WvError::EventLoop(String::from(
                "native dialog owner is already bound",
            )));
        }
        Ok(())
    }

    /// Outer-hook entry. With work pending, the message in hand is dispatched
    /// first (Tao's own wake among them, so its queue never runs one event
    /// ahead during the modal), then the modal is entered. `true` tells Tao
    /// the message was handled; otherwise Tao dispatches it as usual.
    fn enter_from_hook(&self, dispatch: impl FnOnce()) -> bool {
        let Some(binding) = self.binding.get() else {
            return false;
        };
        if !self.gate.borrow().held.is_empty() || !binding.owner.pending() {
            return false;
        }
        dispatch();
        self.enter();
        true
    }

    /// Outer-hook entry. Tao calls the hook only from its own `run_return`
    /// loop, never while its handler or a `WebView2` callback is on the stack,
    /// and not again until this returns.
    fn enter(&self) {
        let Some(binding) = self.binding.get() else {
            return;
        };
        {
            let mut gate = self.gate.borrow_mut();
            // Held commands (a Destroy of the same parent, say) replay first;
            // their owed wake is already posted.
            if !gate.held.is_empty() {
                return;
            }
            gate.presenting = true;
        }
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        super::callback_depth::modal_entry();
        let result = binding.owner.present(
            &mut |view| (binding.parent)(view),
            (binding.stopping)(),
            &*binding.wake,
        );
        self.next_service.set(None);
        let mut gate = self.gate.borrow_mut();
        gate.presenting = false;
        if let Err(error) = result {
            eprintln!("KELD_WV_NATIVE_OWNER_FAILED {error}");
            gate.held.push_back(AppWindowCommand::Fatal);
        }
        drop(gate);
        // The next loop turn replays held commands and schedules a queued build.
        (binding.wake)();
    }

    /// Whether a native modal's `Show` is on the stack.
    pub(super) fn presenting(&self) -> bool {
        self.gate.borrow().presenting
    }

    /// While a modal is presenting, a loop fault must not destroy its parent
    /// under `Show`. Hold the terminal command instead (Fatal when the fault
    /// latched one): `service` dismisses the modal first, and the command runs
    /// through the ordinary stop owner after `Show` returns. `true` means held.
    /// Idempotent: a fault polled again under `Show` adds no command or wake,
    /// but a held Quit still admits a later Fatal.
    pub(super) fn defer_stop(&self, fatal: bool) -> bool {
        let Some(binding) = self.binding.get() else {
            return false;
        };
        {
            let mut gate = self.gate.borrow_mut();
            if !gate.presenting {
                return false;
            }
            let already = if fatal {
                gate.held.contains(&AppWindowCommand::Fatal)
            } else {
                gate.holds_terminal()
            };
            if already {
                return true;
            }
            gate.held.push_back(if fatal {
                AppWindowCommand::Fatal
            } else {
                AppWindowCommand::Quit
            });
        }
        (binding.wake)();
        true
    }

    /// Route one handler event. `None` means a modal is presenting and this
    /// App command was held (or was the wake); the caller returns at once.
    pub(super) fn admit<'a>(
        &self,
        event: Event<'a, WindowsLoopEvent>,
        live: &dyn Fn(WebviewId) -> bool,
        stopping: bool,
    ) -> Option<Event<'a, WindowsLoopEvent>> {
        let Some(binding) = self.binding.get() else {
            return Some(event);
        };
        let routed = match &event {
            Event::UserEvent(WindowsLoopEvent::App(command)) => {
                Some(self.gate.borrow_mut().route(*command))
            }
            _ => None,
        };
        if self.gate.borrow().presenting {
            self.service(binding, live, stopping);
        }
        match routed {
            None => Some(event),
            Some((Some(command), more)) => {
                if more {
                    (binding.wake)();
                }
                Some(Event::UserEvent(WindowsLoopEvent::App(command)))
            }
            Some((None, _)) => None,
        }
    }

    fn service(&self, binding: &ModalBinding, live: &dyn Fn(WebviewId) -> bool, stopping: bool) {
        let stopping = stopping || self.gate.borrow().holds_terminal();
        let result = binding.owner.service(
            &mut |view| live(view) && !self.gate.borrow().holds_destroy(view),
            stopping,
        );
        match result {
            Ok(next) => self.next_service.set(next),
            Err(error) => {
                // Close kept failing with Show still on the stack. Fatal runs
                // after Show returns, through the ordinary terminal owner.
                eprintln!("KELD_WV_NATIVE_OWNER_FAILED {error}");
                self.next_service.set(None);
                self.gate
                    .borrow_mut()
                    .held
                    .push_back(AppWindowCommand::Fatal);
            }
        }
    }

    /// Keep the owner's next service deadline in the loop's wait.
    pub(super) fn schedule(&self, control_flow: &mut ControlFlow) {
        if let Some(deadline) = self.next_service.get()
            && !matches!(*control_flow, ControlFlow::WaitUntil(current) if current <= deadline)
            && !matches!(*control_flow, ControlFlow::ExitWithCode(_))
        {
            *control_flow = ControlFlow::WaitUntil(deadline);
        }
    }
}

struct ActivationBinding {
    windows: Weak<RefCell<ManagedWindows>>,
    release: Weak<ProfileReleaseWait>,
    // Tao's proxy carries a sender/target HWND, not ownership of the event loop.
    // It also remains usable when the resource owner is already borrowed.
    wake: EventLoopProxy<WindowsLoopEvent>,
}

#[derive(Default)]
pub(super) struct ActivationObserver {
    binding: OnceCell<ActivationBinding>,
    // Observation-work gate only: no view ID or last-sent public focus state.
    last_foreground: Cell<Option<HWND>>,
}

impl ActivationObserver {
    pub(super) fn attach(
        &self,
        windows: &Rc<RefCell<ManagedWindows>>,
        release: &Rc<ProfileReleaseWait>,
        wake: EventLoopProxy<WindowsLoopEvent>,
    ) -> Result<(), WvError> {
        let binding = ActivationBinding {
            windows: Rc::downgrade(windows),
            release: Rc::downgrade(release),
            wake,
        };
        if let Err(binding) = self.binding.set(binding) {
            Self::fail(release, &binding.wake);
            return Err(profile_failure_with(
                ProfileErrorKind::LifecycleUnproven,
                ProfileReleaseFault::ActivationObservationFailed.context(release.site),
            ));
        }
        Ok(())
    }

    fn observe(&self) {
        let Some(binding) = self.binding.get() else {
            return;
        };
        let Some(release) = binding.release.upgrade() else {
            return;
        };
        // Never turn a failed delivery into a self-sustaining wake loop.
        if release.fault().is_some() {
            return;
        }
        let Some(windows) = binding.windows.upgrade() else {
            return;
        };
        let foreground = view_host::foreground_window();
        // No COM calls, pumping, focus mutation or retained per-window identity.
        // Use the same foreground sample for every member of the current live map.
        let failed = self
            .observe_sample(foreground, |foreground| {
                let windows = windows.try_borrow().map_err(|_| ())?;
                windows.observe_activation(foreground).map_err(|_| ())
            })
            .is_err();
        if failed {
            Self::fail(&release, &binding.wake);
        }
    }

    /// Direct focus facts and new membership can supersede the last hook sample.
    /// Keep no public focus bits: the next outer message must read the live map.
    pub(super) fn invalidate(&self) {
        self.last_foreground.set(None);
    }

    fn observe_sample<E>(
        &self,
        foreground: HWND,
        observe_current: impl FnOnce(HWND) -> Result<(), E>,
    ) -> Result<(), E> {
        if self.last_foreground.replace(Some(foreground)) == Some(foreground) {
            return Ok(());
        }
        observe_current(foreground)
    }

    fn fail(release: &ProfileReleaseWait, wake: &EventLoopProxy<WindowsLoopEvent>) {
        // The existing first-fault owner decides shutdown. Wake delivery is only
        // a prompt; the latch remains authoritative if the loop is unavailable.
        release.latch_fault(ProfileReleaseFault::ActivationObservationFailed);
        let _ = wake.send_event(WindowsLoopEvent::ProfileReleaseWake);
    }
}

#[cfg(test)]
#[path = "tests/activation_observer.rs"]
mod tests;
