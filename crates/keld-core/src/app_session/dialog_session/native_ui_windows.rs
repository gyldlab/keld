//! GH-1189 Windows dialog UI owner (Open/Save T-1/T-2, Message T-3) on the
//! existing STA UI thread.
//!
//! keld-wv calls `present` only from Tao's outer message hook, so the modal
//! starts after the `WebView2` callback that produced the request has
//! returned. While the modal's own loop runs, Tao re-enters keld-wv's handler,
//! which calls `service` and holds back every other App command. There is no
//! second message loop, poller thread or per-dialog Worker, and no lock or
//! `RefCell` borrow is held across a native call.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use keld_ipc::IpcError;
use keld_native::dialog::windows_file::{
    HWND, WindowsFileDialog, WindowsFileOutcome, owner_accepts_input,
};
use keld_native::dialog::windows_message::WindowsMessageDialog;
use keld_native::dialog::{DialogReplyV1, MessageOptions};
use keld_wv::WvError;
use keld_wv::webview2::{ModalParent, NativeModalOwner};

use super::{
    AppWindowEvent, DialogOwner, DialogSession, DialogWorkOptions, HostAppError,
    MacDialogUiOutcome, WebviewId, app_detail, deadline_elapsed,
};

/// Why Keld dismissed a visible dialog. A cleanup is never a user Cancel
/// (spec D-5); custody already owns the terminal cause, or retirement does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CleanupCause {
    /// The UI loop is ending.
    Stopping,
    /// Caller Cancel or role retirement committed a tombstone.
    Custody,
    /// The parent view left the live map or its Destroy is held.
    ParentGone,
    /// The 600-second interaction deadline elapsed.
    Deadline,
}

/// Dismisses the shown dialog. Production holds an `AddRef`ed `IFileDialog`
/// or the task dialog's callback state.
type NativeClose = Rc<dyn Fn() -> Result<(), IpcError>>;

/// A dismissal can fail, arrive before the dialog window exists, or be an
/// `S_OK` Close that a settled dialog ignores, so `service` repeats it on the
/// loop's existing wait until `Show` returns.
const CLOSE_RETRY: Duration = Duration::from_millis(50);
/// If `Show` is still on the stack one retry after this many attempts
/// (40 x 50 ms, two seconds), the loop ends as Fatal, held until `Show`
/// returns, and no further attempt is sent. Only `Show` returning is proof.
///
/// Accepted limit (L1): each attempt also answers No to and closes the
/// dialog's own visible confirmation or error box (one level). A nested box
/// that takes neither (an OK-only task dialog without cancellation, say) can
/// keep the dialog open past the bound, and the session ends as Fatal.
const CLOSE_ATTEMPTS: u32 = 40;

/// The native Open, Save or Message panel. Production is [`WindowsPanel`];
/// tests use a stand-in, because the real one needs a desktop.
trait ModalPanel {
    /// Spec D-3: the resolved owner is visible and enabled.
    fn owner_accepts_input(&self, owner: HWND) -> bool;
    fn closer(&self) -> NativeClose;
    fn show(&self, owner: HWND) -> Result<WindowsFileOutcome, IpcError>;
}

/// A Common Item dialog or a task dialog.
enum WindowsPanel {
    File(WindowsFileDialog),
    Message(WindowsMessageDialog),
}

impl ModalPanel for WindowsPanel {
    fn owner_accepts_input(&self, owner: HWND) -> bool {
        owner_accepts_input(owner)
    }

    fn closer(&self) -> NativeClose {
        match self {
            Self::File(dialog) => {
                let closer = dialog.closer();
                Rc::new(move || closer.close())
            }
            Self::Message(dialog) => {
                let closer = dialog.closer();
                Rc::new(move || closer.close())
            }
        }
    }

    /// A Message reply has the same shape as a file reply: a value, never
    /// a cleanup. `native_outcome` tells the two operations apart.
    fn show(&self, owner: HWND) -> Result<WindowsFileOutcome, IpcError> {
        match self {
            Self::File(dialog) => dialog.show(owner),
            Self::Message(dialog) => dialog.show(owner).map(WindowsFileOutcome::Reply),
        }
    }
}

struct ActiveModal {
    owner: DialogOwner,
    parent: WebviewId,
    deadline: Instant,
    close: NativeClose,
    cleanup: Option<CleanupCause>,
    /// Dismissal attempts since `cleanup` was recorded, when the next is due,
    /// and whether the bound already escalated.
    close_attempts: u32,
    retry_at: Option<Instant>,
    escalated: bool,
}

/// The Windows dialog UI owner. Its COM objects and callbacks stay on the
/// STA UI thread; only the copyable outcome event crosses to Core.
pub(crate) struct DialogModalOwner {
    session: Arc<DialogSession>,
    events: Sender<AppWindowEvent>,
    /// The app's name: a Message without a title shows it, as Electron does.
    app_name: String,
    // `present` sets and clears it around Show; `service` borrows it briefly
    // from the re-entered handler. Neither keeps a borrow across a native call.
    active: RefCell<Option<ActiveModal>>,
}

/// Build the native panel for admitted work.
fn prepare_panel(options: &DialogWorkOptions, app_name: &str) -> Result<WindowsPanel, IpcError> {
    match options {
        DialogWorkOptions::Open(open) => {
            WindowsFileDialog::prepare_open(open).map(WindowsPanel::File)
        }
        DialogWorkOptions::Save(save) => {
            WindowsFileDialog::prepare_save(save).map(WindowsPanel::File)
        }
        DialogWorkOptions::Message(message) => {
            WindowsMessageDialog::prepare(&titled(message, app_name)).map(WindowsPanel::Message)
        }
    }
}

/// Electron titles an untitled Windows message box with the app name
/// (`message_box_win.cc`, Electron 694f458).
fn titled(message: &MessageOptions, app_name: &str) -> MessageOptions {
    let mut titled = message.clone();
    if titled.title.as_deref().is_none_or(str::is_empty) {
        titled.title = Some(app_name.to_owned());
    }
    titled
}

fn loop_error(error: &HostAppError) -> WvError {
    WvError::EventLoop(error.to_string())
}

fn active_error() -> HostAppError {
    app_detail(
        "native dialog modal",
        "active presentation is borrowed re-entrantly",
    )
}

/// A selection, clicked button or genuine user Cancel is a reply only while
/// Keld has not begun a cleanup. Once a cause is recorded, whatever `Show` returns (its
/// `E_ABORT`, a late `ERROR_CANCELLED`, even a selection) is a dismissal whose
/// cause custody or retirement owns. An `E_ABORT` Keld did not request, or any
/// native failure, is a failure. Neither ever becomes a user Cancel or a
/// Message button: a task dialog closed by Keld ends as the cancel index.
fn native_outcome(
    shown: Result<WindowsFileOutcome, IpcError>,
    cleanup: Option<CleanupCause>,
) -> (MacDialogUiOutcome, Option<DialogReplyV1>) {
    match (shown, cleanup) {
        (Ok(_), Some(_)) => (MacDialogUiOutcome::Dismissed, None),
        (
            Ok(WindowsFileOutcome::Reply(DialogReplyV1::Message {
                response,
                checkbox_checked,
            })),
            None,
        ) => (
            MacDialogUiOutcome::Selected {
                response,
                checkbox_checked,
            },
            None,
        ),
        (
            Ok(WindowsFileOutcome::Reply(
                reply @ (DialogReplyV1::Open { .. } | DialogReplyV1::Save { .. }),
            )),
            None,
        ) => (MacDialogUiOutcome::FileResult, Some(reply)),
        (
            Ok(
                WindowsFileOutcome::Cleanup
                | WindowsFileOutcome::Reply(DialogReplyV1::Cancel { .. }),
            ),
            None,
        )
        | (Err(_), _) => (MacDialogUiOutcome::Failed, None),
    }
}

impl DialogModalOwner {
    pub(crate) fn new(
        session: Arc<DialogSession>,
        events: Sender<AppWindowEvent>,
        app_name: &str,
    ) -> Self {
        Self {
            session,
            events,
            app_name: app_name.to_owned(),
            active: RefCell::new(None),
        }
    }

    fn finish(
        &self,
        owner: DialogOwner,
        outcome: MacDialogUiOutcome,
        file_result: Option<DialogReplyV1>,
    ) -> Result<(), HostAppError> {
        self.session
            .publish_native_outcome(&self.events, owner, outcome, file_result)
    }

    fn present_work<P: ModalPanel>(
        &self,
        prepare: impl FnOnce(&DialogWorkOptions) -> Result<P, IpcError>,
        parent: &mut ModalParent<'_>,
        stopping: bool,
        arm: &dyn Fn(),
    ) -> Result<(), HostAppError> {
        if self
            .active
            .try_borrow()
            .map_err(|_| active_error())?
            .is_some()
        {
            // Tao never re-runs its outer hook during a modal; never stack one.
            return Ok(());
        }
        let Some(work) = self.session.take_work()? else {
            return Ok(());
        };
        let owner = work.owner;
        if deadline_elapsed(Instant::now(), work.deadline, None) {
            self.session.expire(owner)?;
            return self.finish(owner, MacDialogUiOutcome::Dismissed, None);
        }
        if stopping || !self.session.may_present(owner)? {
            return self.finish(owner, MacDialogUiOutcome::Dismissed, None);
        }
        let panel = match prepare(&work.options) {
            Ok(panel) => panel,
            Err(error) => {
                eprintln!(
                    "{}",
                    app_detail("native dialog preparation", error.to_string())
                );
                return self.finish(owner, MacDialogUiOutcome::Failed, None);
            }
        };
        // Preparation can cross the deadline; the macOS owner checks again here too.
        if deadline_elapsed(Instant::now(), work.deadline, None) {
            self.session.expire(owner)?;
            return self.finish(owner, MacDialogUiOutcome::Dismissed, None);
        }
        // Show blocks for the whole modal, so the presentation barrier opens
        // before it: a later Cancel gets its reply at once and wakes `service`.
        if !self.session.claim_presentation(owner)? {
            return self.finish(owner, MacDialogUiOutcome::Dismissed, None);
        }
        if self.session.finish_presentation(owner)? {
            self.events
                .send(AppWindowEvent::MacDialogPresentationReturned {
                    attempt: owner.attempt,
                    nonce: owner.nonce,
                })
                .map_err(|_| {
                    app_detail(
                        "native dialog presentation",
                        "Core event coordinator unavailable",
                    )
                })?;
        }
        // Resolve the registry view to its live HWND now, on this thread, just
        // before Show. A numeric HWND never survives queued work (AC-2).
        let Some(owner_window) = parent(work.parent) else {
            return self.finish(owner, MacDialogUiOutcome::Failed, None);
        };
        if !panel.owner_accepts_input(owner_window) {
            // Spec D-3: a hidden or disabled parent is refused, never shown.
            self.session.refuse_parent(owner)?;
            return self.finish(owner, MacDialogUiOutcome::Dismissed, None);
        }
        // Final admission, the last step before Show: a tombstone committed
        // up to here wins with no panel (AC-7).
        if !self.session.may_present(owner)? {
            return self.finish(owner, MacDialogUiOutcome::Dismissed, None);
        }
        *self.active.try_borrow_mut().map_err(|_| active_error())? = Some(ActiveModal {
            owner,
            parent: work.parent,
            deadline: work.deadline,
            close: panel.closer(),
            cleanup: None,
            close_attempts: 0,
            retry_at: None,
            escalated: false,
        });
        arm();
        let shown = panel.show(owner_window);
        let cleanup = self
            .active
            .try_borrow_mut()
            .map_err(|_| active_error())?
            .take()
            .and_then(|active| active.cleanup);
        if let Err(error) = &shown {
            eprintln!("{}", app_detail("native dialog", error.to_string()));
        }
        // The shared rule: a late answer cannot beat the deadline. Windows has
        // no callback time, so the return time decides, as on macOS without one.
        if cleanup.is_none()
            && shown.is_ok()
            && deadline_elapsed(Instant::now(), work.deadline, None)
        {
            self.session.expire(owner)?;
            return self.finish(owner, MacDialogUiOutcome::Dismissed, None);
        }
        let (outcome, file_result) = native_outcome(shown, cleanup);
        self.finish(owner, outcome, file_result)
    }

    /// Record why Keld must dismiss the shown dialog, then send a dismissal
    /// now and every [`CLOSE_RETRY`] until `Show` returns. A delivered attempt
    /// is not proof; [`CLOSE_ATTEMPTS`] attempts with `Show` still running
    /// end the loop as Fatal.
    fn service_active(
        &self,
        live: &mut dyn FnMut(WebviewId) -> bool,
        stopping: bool,
        now: Instant,
    ) -> Result<Option<Instant>, HostAppError> {
        let close = {
            let mut slot = self.active.try_borrow_mut().map_err(|_| active_error())?;
            let Some(active) = slot.as_mut() else {
                return Ok(None);
            };
            if active.cleanup.is_none() {
                let cause = if stopping {
                    Some(CleanupCause::Stopping)
                } else if !self.session.may_present(active.owner)? {
                    Some(CleanupCause::Custody)
                } else if !live(active.parent) {
                    Some(CleanupCause::ParentGone)
                } else if deadline_elapsed(now, active.deadline, None) {
                    self.session.expire(active.owner)?;
                    Some(CleanupCause::Deadline)
                } else {
                    None
                };
                let Some(cause) = cause else {
                    return Ok(Some(active.deadline));
                };
                // Record before Close: whatever Show returns is now a dismissal.
                active.cleanup = Some(cause);
            }
            if active.escalated {
                return Ok(None); // Fatal is held until Show returns.
            }
            if let Some(due) = active.retry_at.filter(|due| now < *due) {
                return Ok(Some(due));
            }
            if active.close_attempts >= CLOSE_ATTEMPTS {
                active.escalated = true;
                return Err(app_detail(
                    "native dialog dismissal",
                    format!("Show is still running after {CLOSE_ATTEMPTS} dismissal attempts"),
                ));
            }
            active.close_attempts += 1;
            active.retry_at = Some(now + CLOSE_RETRY);
            Rc::clone(&active.close)
        };
        // No borrow is held across the native call; it may re-enter `service`.
        if let Err(error) = close() {
            eprintln!(
                "{}",
                app_detail("native dialog dismissal", error.to_string())
            );
        }
        Ok(Some(now + CLOSE_RETRY))
    }
}

impl NativeModalOwner for DialogModalOwner {
    fn present(
        &self,
        parent: &mut ModalParent<'_>,
        stopping: bool,
        arm: &dyn Fn(),
    ) -> Result<(), WvError> {
        self.present_work(
            |options| prepare_panel(options, &self.app_name),
            parent,
            stopping,
            arm,
        )
        .map_err(|error| loop_error(&error))
    }

    fn pending(&self) -> bool {
        self.active
            .try_borrow()
            .is_ok_and(|active| active.is_none())
            && self.session.has_work()
    }

    fn service(
        &self,
        live: &mut dyn FnMut(WebviewId) -> bool,
        stopping: bool,
    ) -> Result<Option<Instant>, WvError> {
        self.service_active(live, stopping, Instant::now())
            .map_err(|error| loop_error(&error))
    }
}

#[cfg(test)]
#[path = "native_ui_windows_tests.rs"]
mod tests;
