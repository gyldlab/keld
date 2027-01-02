//! Windows modal custody with stand-ins for the Open panel and its `Close`.
//! The real COM dialog and its physical dismissal are a native-run gate.

use super::{
    ActiveModal, CLOSE_ATTEMPTS, CLOSE_RETRY, CleanupCause, DialogModalOwner, ModalPanel,
    NativeClose, native_outcome,
};
use crate::app_session::dialog_session::tests::{next_operation_sequence, with_manifest};
use crate::app_session::dialog_session::{DialogFault, DialogWorkOptions};
use crate::app_session::{CorrelationId, PrimaryLinkIdentity};
use keld_ipc::IpcError;
use keld_ipc::window::{WindowGeneration, WindowId, WindowRef};
use keld_native::dialog::windows_file::{HWND, WindowsFileOutcome};
use keld_native::dialog::{DialogReplyV1, OpenDialogOptions, OpenProperty};
use keld_wv::{AppWindowEvent, MacDialogUiOutcome, WebviewId};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

const PARENT: WebviewId = WebviewId(4);

fn window(value: usize) -> HWND {
    // A comparison token only. It never reaches a Windows API.
    HWND(std::ptr::without_provenance_mut(value))
}

fn owner() -> super::DialogOwner {
    super::DialogOwner {
        identity: PrimaryLinkIdentity::Fixture,
        attempt: 1,
        correlation: CorrelationId(91),
        nonce: next_operation_sequence(),
        parent: Some(WindowRef {
            id: WindowId(1),
            incarnation: WindowGeneration(1),
        }),
    }
}

fn open_file() -> DialogWorkOptions {
    DialogWorkOptions::Open(OpenDialogOptions {
        default_path: None,
        filters: Vec::new(),
        properties: vec![OpenProperty::OpenFile],
    })
}

fn user_cancel() -> WindowsFileOutcome {
    WindowsFileOutcome::Reply(DialogReplyV1::Open {
        canceled: true,
        file_paths: Vec::new(),
    })
}

fn counting_close(closes: &Rc<Cell<u32>>) -> NativeClose {
    let counter = Rc::clone(closes);
    Rc::new(move || {
        counter.set(counter.get() + 1);
        Ok::<(), IpcError>(())
    })
}

/// The session, its wake and event receivers and the manifest directory stay alive.
struct Session {
    modal: Rc<DialogModalOwner>,
    events: mpsc::Receiver<AppWindowEvent>,
    _wake: mpsc::Receiver<keld_wv::AppWindowCommand>,
    _temp: tempfile::TempDir,
}

fn session() -> Session {
    let (session, wake, temp) = with_manifest(r#"{"app":{"system":["dialog"]}}"#);
    let (events, received) = mpsc::channel();
    Session {
        modal: Rc::new(DialogModalOwner::new(Arc::new(session), events, "Keld App")),
        events: received,
        _wake: wake,
        _temp: temp,
    }
}

impl Session {
    fn queue(&self) -> super::DialogOwner {
        let owner = owner();
        self.modal
            .session
            .reserve_file(owner, open_file(), PARENT)
            .expect("one admitted Open");
        owner
    }

    fn cancel(&self, owner: super::DialogOwner) {
        self.modal
            .session
            .cancel(
                owner.identity,
                owner.attempt,
                owner.nonce,
                CorrelationId(92),
            )
            .expect("caller Cancel commits its tombstone");
    }

    /// The published UI outcome and the wire terminal Core then writes.
    fn terminal(&self) -> (MacDialogUiOutcome, Result<DialogReplyV1, DialogFault>) {
        let Ok(AppWindowEvent::MacDialogFinished {
            attempt,
            nonce,
            outcome,
        }) = self.events.try_recv()
        else {
            panic!("one published native outcome");
        };
        let (_, terminal) = self
            .modal
            .session
            .complete(attempt, nonce, outcome)
            .expect("custody")
            .expect("the original's terminal");
        (outcome, terminal)
    }
}

/// A work item already taken and shown: `service` is under test.
fn presented(closes: &Rc<Cell<u32>>, deadline: Instant) -> (Session, super::DialogOwner) {
    let fixture = session();
    fixture.queue();
    let session = &fixture.modal.session;
    let work = session.take_work().expect("queue").expect("queued Open");
    assert!(session.claim_presentation(work.owner).expect("claim"));
    assert!(!session.finish_presentation(work.owner).expect("barrier"));
    *fixture.modal.active.borrow_mut() = Some(ActiveModal {
        owner: work.owner,
        parent: PARENT,
        deadline,
        close: counting_close(closes),
        cleanup: None,
        close_attempts: 0,
        retry_at: None,
        escalated: false,
    });
    (fixture, work.owner)
}

fn cleanup_of(modal: &DialogModalOwner) -> Option<CleanupCause> {
    modal
        .active
        .try_borrow()
        .expect("no borrow is held across Close")
        .as_ref()
        .and_then(|active| active.cleanup)
}

/// The Open panel stand-in. `during` runs while `show` holds the stack, as
/// the re-entered loop handler would.
struct StandIn<'a> {
    shown: &'a RefCell<Vec<HWND>>,
    closes: &'a Rc<Cell<u32>>,
    during: &'a dyn Fn(),
    accepts: bool,
    outcome: RefCell<Option<WindowsFileOutcome>>,
}

impl ModalPanel for StandIn<'_> {
    fn owner_accepts_input(&self, _owner: HWND) -> bool {
        self.accepts
    }

    fn closer(&self) -> NativeClose {
        counting_close(self.closes)
    }

    fn show(&self, owner: HWND) -> Result<WindowsFileOutcome, IpcError> {
        self.shown.borrow_mut().push(owner);
        (self.during)();
        self.outcome.borrow_mut().take().ok_or(IpcError::Protocol {
            detail: "shown twice",
        })
    }
}

/// Present the queued Open through the stand-in with `parent` as resolver;
/// `accepts` is the owner's visible-and-enabled answer.
fn present(
    fixture: &Session,
    parent: &mut dyn FnMut(WebviewId) -> Option<HWND>,
    accepts: bool,
    during: &dyn Fn(),
    outcome: WindowsFileOutcome,
) -> (Vec<HWND>, u32) {
    let shown = RefCell::new(Vec::new());
    let closes = Rc::new(Cell::new(0));
    let panel = StandIn {
        shown: &shown,
        closes: &closes,
        during,
        accepts,
        outcome: RefCell::new(Some(outcome)),
    };
    let arms = Cell::new(0);
    fixture
        .modal
        .present_work(|_| Ok(panel), parent, false, &|| arms.set(arms.get() + 1))
        .expect("present");
    assert!(fixture.modal.active.borrow().is_none(), "Show returned");
    let shown = shown.into_inner();
    assert_eq!(arms.get(), u32::try_from(shown.len()).expect("count"));
    (shown, closes.get())
}

#[test]
fn service_closes_a_cancelled_presentation_and_retries_on_the_wait() {
    let closes = Rc::new(Cell::new(0));
    let now = Instant::now();
    let deadline = now + Duration::from_secs(600);
    let (fixture, owner) = presented(&closes, deadline);
    let modal = &fixture.modal;

    // A live, uncancelled dialog only asks to be serviced again at its deadline.
    assert_eq!(
        modal
            .service_active(&mut |_| true, false, now)
            .expect("service"),
        Some(deadline)
    );
    assert_eq!((closes.get(), cleanup_of(modal)), (0, None));

    fixture.cancel(owner);
    assert_eq!(
        modal
            .service_active(&mut |_| true, false, now)
            .expect("service"),
        Some(now + CLOSE_RETRY)
    );
    assert_eq!(
        (closes.get(), cleanup_of(modal)),
        (1, Some(CleanupCause::Custody))
    );
    // Wakes before the retry is due never send a second Close; the cause stays.
    assert_eq!(
        modal
            .service_active(&mut |_| false, true, now + CLOSE_RETRY / 2)
            .expect("service again"),
        Some(now + CLOSE_RETRY)
    );
    assert_eq!(
        (closes.get(), cleanup_of(modal)),
        (1, Some(CleanupCause::Custody))
    );
    // An early Close that did nothing is repeated while Show is still running.
    modal
        .service_active(&mut |_| true, false, now + CLOSE_RETRY)
        .expect("retry");
    assert_eq!(closes.get(), 2);
}

#[test]
fn service_closes_for_a_lost_parent_stop_or_deadline() {
    let now = Instant::now();
    let far = now + Duration::from_secs(600);
    for (live, stopping, deadline, cause) in [
        (false, false, far, CleanupCause::ParentGone),
        (true, true, far, CleanupCause::Stopping),
        (true, false, now, CleanupCause::Deadline),
    ] {
        let closes = Rc::new(Cell::new(0));
        let (fixture, _) = presented(&closes, deadline);
        let modal = &fixture.modal;
        modal
            .service_active(&mut |view| live && view == PARENT, stopping, now)
            .expect("service");
        assert_eq!((closes.get(), cleanup_of(modal)), (1, Some(cause)));
    }
}

#[test]
fn the_cleanup_cause_is_recorded_before_close_runs() {
    let closes = Rc::new(Cell::new(0));
    let now = Instant::now();
    let (fixture, _) = presented(&closes, now + Duration::from_secs(600));
    let seen = Rc::new(Cell::new(None));
    let (weak, observed) = (Rc::downgrade(&fixture.modal), Rc::clone(&seen));
    if let Some(active) = fixture.modal.active.borrow_mut().as_mut() {
        active.close = Rc::new(move || {
            let modal = weak.upgrade().expect("modal owner alive");
            observed.set(Some(cleanup_of(&modal)));
            Ok(())
        });
    }
    fixture
        .modal
        .service_active(&mut |_| false, false, now)
        .expect("service");
    assert_eq!(seen.get(), Some(Some(CleanupCause::ParentGone)));
}

#[derive(Clone, Copy, Debug)]
enum CloseStandIn {
    FailsOnceThenSucceeds,
    AlwaysFails,
    /// A settled dialog: `S_OK` and nothing happens.
    NoOp,
}

#[test]
fn close_repeats_until_show_returns_and_escalates_only_at_the_bound() {
    let now = Instant::now();
    let rounds = CLOSE_ATTEMPTS + 5;
    for stand_in in [
        CloseStandIn::FailsOnceThenSucceeds,
        CloseStandIn::AlwaysFails,
        CloseStandIn::NoOp,
    ] {
        let closes = Rc::new(Cell::new(0));
        let (fixture, _) = presented(&closes, now + Duration::from_secs(600));
        let counter = Rc::clone(&closes);
        if let Some(active) = fixture.modal.active.borrow_mut().as_mut() {
            active.close = Rc::new(move || {
                counter.set(counter.get() + 1);
                match stand_in {
                    CloseStandIn::FailsOnceThenSucceeds if counter.get() > 1 => Ok(()),
                    CloseStandIn::NoOp => Ok(()),
                    _ => Err(IpcError::Protocol { detail: "refused" }),
                }
            });
        }
        let mut at = now;
        let mut failed = Vec::new();
        for round in 0..rounds {
            if fixture
                .modal
                .service_active(&mut |_| false, false, at)
                .is_err()
            {
                failed.push(round);
            }
            at += CLOSE_RETRY;
        }
        // Show never returns here: whatever Close reported, the loop goes
        // Fatal once, one retry after the last attempt, and sends no more.
        assert_eq!(failed, [CLOSE_ATTEMPTS], "{stand_in:?}");
        assert_eq!(closes.get(), CLOSE_ATTEMPTS, "{stand_in:?}");
    }
}

#[test]
fn keld_close_is_a_dismissal_and_never_a_user_cancel() {
    let cancel = DialogReplyV1::Open {
        canceled: true,
        file_paths: Vec::new(),
    };
    assert_eq!(
        native_outcome(Ok(user_cancel()), None),
        (MacDialogUiOutcome::FileResult, Some(cancel))
    );
    for cleanup in [
        CleanupCause::Stopping,
        CleanupCause::Custody,
        CleanupCause::ParentGone,
        CleanupCause::Deadline,
    ] {
        for shown in [user_cancel(), WindowsFileOutcome::Cleanup] {
            assert_eq!(
                native_outcome(Ok(shown), Some(cleanup)),
                (MacDialogUiOutcome::Dismissed, None)
            );
        }
    }
    assert_eq!(
        native_outcome(Ok(WindowsFileOutcome::Cleanup), None),
        (MacDialogUiOutcome::Failed, None)
    );
    assert_eq!(
        native_outcome(
            Err(IpcError::Protocol { detail: "fixture" }),
            Some(CleanupCause::Deadline)
        ),
        (MacDialogUiOutcome::Failed, None)
    );
}

#[test]
fn a_late_user_cancel_after_each_cleanup_cause_keeps_that_cause() {
    let far = Instant::now() + Duration::from_secs(601);
    for (cause, terminal) in [
        (CleanupCause::Stopping, DialogFault::NativeFailure),
        (CleanupCause::Custody, DialogFault::Cancelled),
        (CleanupCause::ParentGone, DialogFault::NativeFailure),
        (CleanupCause::Deadline, DialogFault::Expired),
    ] {
        let fixture = session();
        let owner = fixture.queue();
        let modal = &fixture.modal;
        // The loop re-enters `service` under Show; then Show reports Cancel.
        let during = || {
            if cause == CleanupCause::Custody {
                fixture.cancel(owner);
            }
            let (live, stopping, now) = match cause {
                CleanupCause::Stopping => (true, true, Instant::now()),
                CleanupCause::ParentGone => (false, false, Instant::now()),
                CleanupCause::Deadline => (true, false, far),
                CleanupCause::Custody => (true, false, Instant::now()),
            };
            modal
                .service_active(&mut |_| live, stopping, now)
                .expect("service under Show");
            assert_eq!(cleanup_of(modal), Some(cause));
        };
        let (shown, closes) = present(
            &fixture,
            &mut |_| Some(window(1)),
            true,
            &during,
            user_cancel(),
        );
        assert_eq!((shown.len(), closes), (1, 1));
        assert_eq!(
            fixture.terminal(),
            (MacDialogUiOutcome::Dismissed, Err(terminal)),
            "{cause:?}"
        );
    }
}

#[test]
fn a_hidden_or_disabled_parent_is_refused_with_010_before_show() {
    let fixture = session();
    fixture.queue();
    let (shown, _) = present(
        &fixture,
        &mut |_| Some(window(1)),
        false,
        &|| {},
        user_cancel(),
    );
    assert_eq!(shown, Vec::<HWND>::new(), "Show never runs");
    assert_eq!(
        fixture.terminal(),
        (MacDialogUiOutcome::Dismissed, Err(DialogFault::Unsupported))
    );
}

#[test]
fn a_deadline_crossed_during_preparation_expires_with_no_panel() {
    let fixture = session();
    fixture.queue();
    // Room for the first check to pass before the deadline on a slow machine.
    let deadline = Instant::now() + Duration::from_millis(500);
    if let Some(work) = fixture
        .modal
        .session
        .state
        .lock()
        .expect("custody")
        .pending
        .as_mut()
    {
        work.deadline = deadline;
    }
    let shown = RefCell::new(Vec::new());
    let closes = Rc::new(Cell::new(0));
    let prepared = Cell::new(false);
    let panel = StandIn {
        shown: &shown,
        closes: &closes,
        during: &|| {},
        accepts: true,
        outcome: RefCell::new(Some(user_cancel())),
    };
    fixture
        .modal
        .present_work(
            |_| {
                prepared.set(true);
                // Preparation outlives the deadline that the first check passed.
                while Instant::now() < deadline {
                    std::hint::spin_loop();
                }
                Ok(panel)
            },
            &mut |_| Some(window(1)),
            false,
            &|| {},
        )
        .expect("present");
    assert!(prepared.get(), "the first deadline check passed");
    assert_eq!(shown.into_inner(), Vec::<HWND>::new(), "Show never runs");
    assert_eq!(
        fixture.terminal(),
        (MacDialogUiOutcome::Dismissed, Err(DialogFault::Expired))
    );
}

#[test]
fn a_selection_returned_after_the_deadline_expires() {
    let fixture = session();
    fixture.queue();
    let deadline = Instant::now() + Duration::from_millis(200);
    if let Some(work) = fixture
        .modal
        .session
        .state
        .lock()
        .expect("custody")
        .pending
        .as_mut()
    {
        work.deadline = deadline;
    }
    let selection = WindowsFileOutcome::Reply(DialogReplyV1::Open {
        canceled: false,
        file_paths: vec!["C:\\d\\late.xml".to_owned()],
    });
    // Show returns the selection after the deadline, before any service turn.
    let (shown, _) = present(
        &fixture,
        &mut |_| Some(window(1)),
        true,
        &|| {
            while Instant::now() < deadline {
                std::hint::spin_loop();
            }
        },
        selection,
    );
    assert_eq!(shown.len(), 1, "Show ran");
    assert_eq!(
        fixture.terminal(),
        (MacDialogUiOutcome::Dismissed, Err(DialogFault::Expired))
    );
}

#[test]
fn a_cancel_committed_before_show_wins_with_no_panel() {
    let fixture = session();
    let owner = fixture.queue();
    // The resolver is the last code before the final admission check.
    let (shown, _) = present(
        &fixture,
        &mut |_| {
            fixture.cancel(owner);
            Some(window(1))
        },
        true,
        &|| {},
        user_cancel(),
    );
    assert_eq!(
        shown,
        Vec::<HWND>::new(),
        "AC-7: a committed tombstone shows nothing"
    );
    assert_eq!(
        fixture.terminal(),
        (MacDialogUiOutcome::Dismissed, Err(DialogFault::Cancelled))
    );
}

#[test]
fn each_queued_open_resolves_its_own_parent_window() {
    let fixture = session();
    let mut resolved = Vec::new();
    for handle in [1, 2] {
        fixture.queue();
        let (shown, _) = present(
            &fixture,
            &mut |view| {
                resolved.push(view);
                Some(window(handle))
            },
            true,
            &|| {},
            user_cancel(),
        );
        // AC-2: Show gets the HWND read for this work, never a cached one.
        assert_eq!(shown, [window(handle)]);
        assert_eq!(
            fixture.terminal(),
            (
                MacDialogUiOutcome::FileResult,
                Ok(DialogReplyV1::Open {
                    canceled: true,
                    file_paths: Vec::new(),
                })
            )
        );
    }
    assert_eq!(resolved, [PARENT, PARENT]);
}

#[test]
fn the_hook_sees_pending_work_only_while_no_modal_is_shown() {
    use keld_wv::webview2::NativeModalOwner as _;
    let fixture = session();
    assert!(!fixture.modal.pending(), "nothing queued");
    let queued = fixture.queue();
    assert!(fixture.modal.pending(), "queued Open waits for the hook");
    *fixture.modal.active.borrow_mut() = Some(ActiveModal {
        owner: queued,
        parent: PARENT,
        deadline: Instant::now() + Duration::from_secs(600),
        close: counting_close(&Rc::new(Cell::new(0))),
        cleanup: None,
        close_attempts: 0,
        retry_at: None,
        escalated: false,
    });
    assert!(!fixture.modal.pending(), "a shown modal is never stacked");
}

impl Session {
    fn queue_message(&self) -> super::DialogOwner {
        let owner = owner();
        self.modal
            .session
            .reserve(
                owner,
                crate::app_session::dialog_session::tests::options(),
                PARENT,
            )
            .expect("one admitted Message");
        owner
    }
}

fn clicked(response: u32, checkbox_checked: bool) -> WindowsFileOutcome {
    WindowsFileOutcome::Reply(DialogReplyV1::Message {
        response,
        checkbox_checked,
    })
}

#[test]
fn a_message_click_is_a_selection_and_a_keld_close_is_a_dismissal() {
    assert_eq!(
        native_outcome(Ok(clicked(2, true)), None),
        (
            MacDialogUiOutcome::Selected {
                response: 2,
                checkbox_checked: true
            },
            None
        )
    );
    // A task dialog closed by Keld ends as the cancel index: never a click.
    for cleanup in [
        CleanupCause::Stopping,
        CleanupCause::Custody,
        CleanupCause::ParentGone,
        CleanupCause::Deadline,
    ] {
        assert_eq!(
            native_outcome(Ok(clicked(2, false)), Some(cleanup)),
            (MacDialogUiOutcome::Dismissed, None)
        );
    }
}

#[test]
fn a_shown_message_returns_the_clicked_index_and_final_checkbox_once() {
    for (response, checked) in [(0, false), (1, true), (2, false)] {
        let fixture = session();
        fixture.queue_message();
        let (shown, closes) = present(
            &fixture,
            &mut |_| Some(window(7)),
            true,
            &|| {},
            clicked(response, checked),
        );
        assert_eq!((shown, closes), (vec![window(7)], 0));
        assert_eq!(
            fixture.terminal(),
            (
                MacDialogUiOutcome::Selected {
                    response,
                    checkbox_checked: checked
                },
                Ok(DialogReplyV1::Message {
                    response,
                    checkbox_checked: checked
                })
            )
        );
        assert!(fixture.events.try_recv().is_err(), "exactly one terminal");
    }
}

#[test]
fn a_message_closed_for_each_cleanup_cause_keeps_that_cause() {
    let far = Instant::now() + Duration::from_secs(601);
    for (cause, terminal) in [
        (CleanupCause::Stopping, DialogFault::NativeFailure),
        (CleanupCause::Custody, DialogFault::Cancelled),
        (CleanupCause::ParentGone, DialogFault::NativeFailure),
        (CleanupCause::Deadline, DialogFault::Expired),
    ] {
        let fixture = session();
        let owner = fixture.queue_message();
        let modal = &fixture.modal;
        let during = || {
            if cause == CleanupCause::Custody {
                fixture.cancel(owner);
            }
            let (live, stopping, now) = match cause {
                CleanupCause::Stopping => (true, true, Instant::now()),
                CleanupCause::ParentGone => (false, false, Instant::now()),
                CleanupCause::Deadline => (true, false, far),
                CleanupCause::Custody => (true, false, Instant::now()),
            };
            modal
                .service_active(&mut |_| live, stopping, now)
                .expect("service under the task dialog");
        };
        // WM_CLOSE ends the task dialog as IDCANCEL: the cancel index 1.
        let (_, closes) = present(
            &fixture,
            &mut |_| Some(window(1)),
            true,
            &during,
            clicked(1, false),
        );
        assert_eq!(closes, 1);
        assert_eq!(
            fixture.terminal(),
            (MacDialogUiOutcome::Dismissed, Err(terminal)),
            "{cause:?}"
        );
    }
}

#[test]
fn an_untitled_message_takes_the_app_name_and_a_titled_one_keeps_its_own() {
    let message = crate::app_session::dialog_session::tests::options();
    assert_eq!(super::titled(&message, "Keld App"), message);
    for untitled in [None, Some(String::new())] {
        let message = keld_native::dialog::MessageOptions {
            title: untitled,
            ..message.clone()
        };
        let titled = super::titled(&message, "Keld App");
        assert_eq!(titled.title.as_deref(), Some("Keld App"));
        assert_eq!(
            keld_native::dialog::MessageOptions {
                title: message.title.clone(),
                ..titled
            },
            message
        );
    }
}
