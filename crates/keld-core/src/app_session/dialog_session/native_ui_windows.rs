//! GH-1189 T-1 Windows dialog UI owner on the existing STA UI thread.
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
use std::time::Instant;

use keld_ipc::IpcError;
use keld_native::dialog::DialogReplyV1;
use keld_native::dialog::windows_file::{WindowsOpenDialog, WindowsOpenOutcome};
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

/// Dismisses the shown dialog. Production holds an `AddRef`ed `IFileDialog`.
type NativeClose = Rc<dyn Fn() -> Result<(), IpcError>>;

struct ActiveModal {
    owner: DialogOwner,
    parent: WebviewId,
    deadline: Instant,
    close: NativeClose,
    cleanup: Option<CleanupCause>,
}

/// The Windows dialog UI owner. Its COM objects and callbacks stay on the
/// STA UI thread; only the copyable outcome event crosses to Core.
pub(crate) struct DialogModalOwner {
    session: Arc<DialogSession>,
    events: Sender<AppWindowEvent>,
    // `present` sets and clears it around Show; `service` borrows it briefly
    // from the re-entered handler. Neither keeps a borrow across a native call.
    active: RefCell<Option<ActiveModal>>,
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

/// A selection or genuine user Cancel is a reply. Keld's own `Close(E_ABORT)`
/// is a dismissal whose cause custody already owns; an `E_ABORT` Keld did not
/// request, or any native failure, is a failure. Neither becomes a Cancel.
fn native_outcome(
    shown: Result<WindowsOpenOutcome, IpcError>,
    cleanup: Option<CleanupCause>,
) -> (MacDialogUiOutcome, Option<DialogReplyV1>) {
    match shown {
        Ok(WindowsOpenOutcome::Reply(reply)) => (MacDialogUiOutcome::FileResult, Some(reply)),
        Ok(WindowsOpenOutcome::Cleanup) if cleanup.is_some() => {
            (MacDialogUiOutcome::Dismissed, None)
        }
        Ok(WindowsOpenOutcome::Cleanup) | Err(_) => (MacDialogUiOutcome::Failed, None),
    }
}

impl DialogModalOwner {
    pub(crate) fn new(session: Arc<DialogSession>, events: Sender<AppWindowEvent>) -> Self {
        Self {
            session,
            events,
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

    fn present_work(
        &self,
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
        let DialogWorkOptions::Open(options) = work.options else {
            // The Windows host route admits only Open; anything else is a defect.
            return self.finish(owner, MacDialogUiOutcome::Failed, None);
        };
        let panel = match WindowsOpenDialog::prepare_open(&options) {
            Ok(panel) => panel,
            Err(error) => {
                eprintln!(
                    "{}",
                    app_detail("native Open preparation", error.to_string())
                );
                return self.finish(owner, MacDialogUiOutcome::Failed, None);
            }
        };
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
        // Final admission: a tombstone committed before here wins with no panel.
        if !self.session.may_present(owner)? {
            return self.finish(owner, MacDialogUiOutcome::Dismissed, None);
        }
        // Resolve the registry view to its live HWND now, on this thread, just
        // before Show. A numeric HWND never survives queued work (AC-2).
        let Some(owner_window) = parent(work.parent) else {
            return self.finish(owner, MacDialogUiOutcome::Failed, None);
        };
        let closer = panel.closer();
        *self.active.try_borrow_mut().map_err(|_| active_error())? = Some(ActiveModal {
            owner,
            parent: work.parent,
            deadline: work.deadline,
            close: Rc::new(move || closer.close()),
            cleanup: None,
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
            eprintln!("{}", app_detail("native Open dialog", error.to_string()));
        }
        let (outcome, file_result) = native_outcome(shown, cleanup);
        self.finish(owner, outcome, file_result)
    }

    fn service_active(
        &self,
        live: &mut dyn FnMut(WebviewId) -> bool,
        stopping: bool,
    ) -> Result<Option<Instant>, HostAppError> {
        let close = {
            let mut slot = self.active.try_borrow_mut().map_err(|_| active_error())?;
            let Some(active) = slot.as_mut().filter(|active| active.cleanup.is_none()) else {
                return Ok(None);
            };
            let cause = if stopping {
                Some(CleanupCause::Stopping)
            } else if !self.session.may_present(active.owner)? {
                Some(CleanupCause::Custody)
            } else if !live(active.parent) {
                Some(CleanupCause::ParentGone)
            } else if deadline_elapsed(Instant::now(), active.deadline, None) {
                self.session.expire(active.owner)?;
                Some(CleanupCause::Deadline)
            } else {
                None
            };
            let Some(cause) = cause else {
                return Ok(Some(active.deadline));
            };
            // Record first: a re-entered `service` must not close twice.
            active.cleanup = Some(cause);
            Rc::clone(&active.close)
        };
        close().map_err(|error| app_detail("native dialog dismissal", error.to_string()))?;
        Ok(None)
    }
}

impl NativeModalOwner for DialogModalOwner {
    fn present(
        &self,
        parent: &mut ModalParent<'_>,
        stopping: bool,
        arm: &dyn Fn(),
    ) -> Result<(), WvError> {
        self.present_work(parent, stopping, arm)
            .map_err(|error| loop_error(&error))
    }

    fn service(
        &self,
        live: &mut dyn FnMut(WebviewId) -> bool,
        stopping: bool,
    ) -> Result<Option<Instant>, WvError> {
        self.service_active(live, stopping)
            .map_err(|error| loop_error(&error))
    }
}

#[cfg(test)]
#[path = "native_ui_windows_tests.rs"]
mod tests;
