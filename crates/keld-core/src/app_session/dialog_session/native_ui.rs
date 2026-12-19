use super::{
    AppWindowEvent, DialogOwner, DialogSession, DialogWorkOptions, HostAppError,
    MacDialogUiOutcome, WebviewId, app_detail,
};
use keld_native::dialog::DialogReplyV1;
use keld_native::dialog::macos_file::MacFilePanel;
use keld_native::dialog::macos_message::{MacMessageOutcome, MacMessagePanel, MacMessageParent};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

enum NativePanel {
    Message(MacMessagePanel),
    File(MacFilePanel),
}

impl NativePanel {
    fn prepare(main: MainThreadMarker, options: DialogWorkOptions) -> Result<Self, HostAppError> {
        match options {
            DialogWorkOptions::Message(value) => MacMessagePanel::prepare(main, &value)
                .map(Self::Message)
                .map_err(|source| app_detail("native Message preparation", source.to_string())),
            DialogWorkOptions::Open(value) => MacFilePanel::prepare_open(main, &value)
                .map(Self::File)
                .map_err(|source| app_detail("native Open preparation", source.to_string())),
            DialogWorkOptions::Save(value) => MacFilePanel::prepare_save(main, &value)
                .map(Self::File)
                .map_err(|source| app_detail("native Save preparation", source.to_string())),
        }
    }

    fn begin_sheet(&mut self, parent: &MacMessageParent) -> Result<(), HostAppError> {
        let result = match self {
            Self::Message(panel) => panel.begin_sheet(parent),
            Self::File(panel) => panel.begin_sheet(parent),
        };
        result.map_err(|source| app_detail("native dialog sheet", source.to_string()))
    }

    fn request_cancel(&mut self) -> Result<bool, HostAppError> {
        let result = match self {
            Self::Message(panel) => panel.request_cancel(),
            Self::File(panel) => panel.request_cancel(),
        };
        result.map_err(|source| app_detail("native dialog cancellation", source.to_string()))
    }

    fn callback_at(&self) -> Option<Instant> {
        match self {
            Self::Message(panel) => panel.callback_at(),
            Self::File(panel) => panel.callback_at(),
        }
    }

    fn poll_outcome(
        &mut self,
    ) -> Result<Option<(MacDialogUiOutcome, Option<DialogReplyV1>)>, HostAppError> {
        match self {
            Self::Message(panel) => match panel.poll_outcome() {
                Ok(result) => Ok(result.map(|value| {
                    let outcome = match value {
                        MacMessageOutcome::Selected(DialogReplyV1::Message {
                            response,
                            checkbox_checked,
                        }) => MacDialogUiOutcome::Selected {
                            response,
                            checkbox_checked,
                        },
                        MacMessageOutcome::Selected(_) | MacMessageOutcome::Dismissed => {
                            MacDialogUiOutcome::Dismissed
                        }
                    };
                    (outcome, None)
                })),
                Err(_source) if panel.quiescent() => {
                    // A rejected AppKit response after callback and invisibility
                    // is a native failure, not a fabricated click or Cancel.
                    // Normal notify/complete keeps the original correlation.
                    Ok(Some((MacDialogUiOutcome::Failed, None)))
                }
                Err(source) => Err(app_detail("native Message callback", source.to_string())),
            },
            Self::File(panel) => match panel.poll_outcome() {
                Ok(result) => Ok(result.map(|value| (MacDialogUiOutcome::FileResult, Some(value)))),
                Err(_source) if panel.quiescent() => {
                    // A malformed OS path is never a user Cancel. Real native
                    // callback and invisibility have already drained the UI.
                    Ok(Some((MacDialogUiOutcome::Failed, None)))
                }
                Err(source) => Err(app_detail("native file callback", source.to_string())),
            },
        }
    }
}

/// The retained macOS UI owner. All `NSAlert`, callbacks and `NSWindow`
/// references stay on the actual Tao thread and never enter the worker queue.
pub(crate) struct DialogMainOwner {
    session: Arc<DialogSession>,
    events: Sender<AppWindowEvent>,
    active: Option<(DialogOwner, WebviewId, NativePanel, Instant)>,
}

impl DialogMainOwner {
    pub(crate) fn new(session: Arc<DialogSession>, events: Sender<AppWindowEvent>) -> Self {
        Self {
            session,
            events,
            active: None,
        }
    }

    fn notify(
        &self,
        owner: DialogOwner,
        outcome: MacDialogUiOutcome,
        file_result: Option<DialogReplyV1>,
    ) -> Result<(), HostAppError> {
        self.session
            .record_native_outcome(owner, outcome, file_result)?;
        self.events
            .send(AppWindowEvent::MacDialogFinished {
                attempt: owner.attempt,
                nonce: owner.nonce,
                outcome,
            })
            .map_err(|_| {
                app_detail(
                    "native dialog terminal",
                    "Core event coordinator unavailable",
                )
            })
    }

    /// Runs one bounded main-loop turn. No `AppKit` call is made while holding
    /// a shared mutex; the caller's Tao event loop owns autorelease pools.
    ///
    /// The sole parent resolver returns a live Wry-owned native `NSWindow` for
    /// a previously registry-validated `WebviewId`, never a Bun pointer.
    pub(crate) fn drive(
        &mut self,
        main: MainThreadMarker,
        resolve: &mut dyn FnMut(WebviewId) -> Option<Retained<MacMessageParent>>,
        stopping: bool,
    ) -> Result<(bool, Option<Instant>), HostAppError> {
        if self.active.is_none()
            && let Some(work) = self.session.take_work()?
        {
            if Instant::now() >= work.deadline {
                self.session.expire(work.owner)?;
                self.notify(work.owner, MacDialogUiOutcome::Dismissed, None)?;
            } else if stopping || !self.session.may_present(work.owner)? {
                self.notify(work.owner, MacDialogUiOutcome::Dismissed, None)?;
            } else if let Some(parent) = resolve(work.parent) {
                match NativePanel::prepare(main, work.options) {
                    Ok(mut panel) => {
                        if Instant::now() >= work.deadline {
                            self.session.expire(work.owner)?;
                            self.notify(work.owner, MacDialogUiOutcome::Dismissed, None)?;
                        } else if !self.session.claim_presentation(work.owner)? {
                            self.notify(work.owner, MacDialogUiOutcome::Dismissed, None)?;
                        } else {
                            let began = panel.begin_sheet(&parent);
                            if began.is_ok() {
                                // Retain real native custody before fallible
                                // notification. Never drop a begun panel on error.
                                self.active = Some((work.owner, work.parent, panel, work.deadline));
                            }
                            if self.session.finish_presentation(work.owner)? {
                                self.events
                                    .send(AppWindowEvent::MacDialogPresentationReturned {
                                        attempt: work.owner.attempt,
                                        nonce: work.owner.nonce,
                                    })
                                    .map_err(|_| {
                                        app_detail(
                                            "native dialog presentation",
                                            "Core event coordinator unavailable",
                                        )
                                    })?;
                            }
                            if let Err(error) = began {
                                // A failed begin is still in Prepared state;
                                // preserve the original correlation.
                                eprintln!("{error}");
                                self.notify(work.owner, MacDialogUiOutcome::Failed, None)?;
                            }
                        }
                    }
                    Err(error) => {
                        // take_work already owns this reservation. A failed
                        // AppKit preparation must complete it through normal
                        // custody, never leave it retained on a fatal exit.
                        eprintln!("{error}");
                        self.notify(work.owner, MacDialogUiOutcome::Failed, None)?;
                    }
                }
            } else {
                self.notify(work.owner, MacDialogUiOutcome::Failed, None)?;
            }
        }
        let mut next = None;
        if let Some((owner, parent_view, panel, deadline)) = self.active.as_mut() {
            // A registry window may be destroyed while its sheet was visible.
            // Never retain the native panel solely because the former NSWindow
            // pointer still has an AppKit retain count: the UI owner checks
            // the live `WebviewId` map on every active service turn.
            if stopping || !self.session.may_present(*owner)? || resolve(*parent_view).is_none() {
                panel.request_cancel()?;
            }
            let outcome = panel.poll_outcome()?;
            let now = Instant::now();
            // AppKit can deliver its callback between Tao turns. Use the
            // callback time, not the poll time, so an on-time answer survives
            // delayed UI drain but a late answer cannot beat the deadline.
            if deadline_elapsed(now, *deadline, panel.callback_at()) {
                self.session.expire(*owner)?;
                if outcome.is_none() {
                    panel.request_cancel()?;
                }
            }
            if let Some((outcome, file_result)) = outcome {
                let owner = *owner;
                self.notify(owner, outcome, file_result)?;
                self.active = None;
            } else {
                next = Some(next_active_poll(now, *deadline));
            }
        }
        Ok((self.active.is_none() && self.session.fully_drained(), next))
    }
}

fn deadline_elapsed(now: Instant, deadline: Instant, callback_at: Option<Instant>) -> bool {
    now >= deadline && callback_at.is_none_or(|at| at >= deadline)
}

// Once the original deadline is serviced, continue draining the physical
// panel at the normal polling cadence instead of repeatedly waking at expiry.
fn next_active_poll(now: Instant, deadline: Instant) -> Instant {
    let poll_at = now + Duration::from_millis(20);
    if now < deadline {
        deadline.min(poll_at)
    } else {
        poll_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_callback_time_arbitrates_at_the_original_deadline() {
        let before = Instant::now();
        let deadline = before + Duration::from_millis(1);
        let after = deadline + Duration::from_millis(1);
        assert!(!deadline_elapsed(before, deadline, None));
        assert!(deadline_elapsed(deadline, deadline, None));
        assert!(!deadline_elapsed(after, deadline, Some(before)));
        assert!(deadline_elapsed(after, deadline, Some(deadline)));
        assert!(deadline_elapsed(after, deadline, Some(after)));
    }

    #[test]
    fn pending_panel_polls_at_most_twenty_ms_before_original_deadline() {
        let now = Instant::now();
        let near = now + Duration::from_millis(5);
        let far = now + Duration::from_secs(1);
        assert_eq!(next_active_poll(now, near), near);
        assert_eq!(next_active_poll(now, far), now + Duration::from_millis(20));
    }

    #[test]
    fn pending_panel_uses_a_future_poll_at_and_after_original_deadline() {
        let deadline = Instant::now();
        assert_eq!(
            next_active_poll(deadline, deadline),
            deadline + Duration::from_millis(20)
        );
        let late = deadline + Duration::from_millis(75);
        assert_eq!(
            next_active_poll(late, deadline),
            late + Duration::from_millis(20)
        );
    }
}
