//! Windows modal custody with a counting stand-in for `IFileDialog::Close`.
//! The real COM dialog and its physical dismissal are a native-run gate.

use super::{ActiveModal, CleanupCause, DialogModalOwner, native_outcome};
use crate::app_session::dialog_session::DialogWorkOptions;
use crate::app_session::dialog_session::tests::{next_operation_sequence, with_manifest};
use crate::app_session::{CorrelationId, PrimaryLinkIdentity};
use keld_ipc::IpcError;
use keld_ipc::window::{WindowGeneration, WindowId, WindowRef};
use keld_native::dialog::windows_file::WindowsOpenOutcome;
use keld_native::dialog::{DialogReplyV1, OpenDialogOptions, OpenProperty};
use keld_wv::{MacDialogUiOutcome, WebviewId};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

const PARENT: WebviewId = WebviewId(4);

/// The session, its wake receiver and the manifest directory stay alive.
struct Presented {
    modal: DialogModalOwner,
    owner: super::DialogOwner,
    _wake: mpsc::Receiver<keld_wv::AppWindowCommand>,
    _temp: tempfile::TempDir,
}

fn presented(closes: &Rc<Cell<u32>>, deadline: Instant) -> Presented {
    let (session, wake, temp) = with_manifest(r#"{"app":{"system":["dialog"]}}"#);
    let session = Arc::new(session);
    let owner = super::DialogOwner {
        identity: PrimaryLinkIdentity::Fixture,
        attempt: 1,
        correlation: CorrelationId(91),
        nonce: next_operation_sequence(),
        parent: Some(WindowRef {
            id: WindowId(1),
            incarnation: WindowGeneration(1),
        }),
    };
    let options = OpenDialogOptions {
        default_path: None,
        filters: Vec::new(),
        properties: vec![OpenProperty::OpenFile],
    };
    session
        .reserve_file(owner, DialogWorkOptions::Open(options), PARENT)
        .expect("one admitted Open");
    let work = session.take_work().expect("queue").expect("queued Open");
    assert!(session.claim_presentation(work.owner).expect("claim"));
    assert!(!session.finish_presentation(work.owner).expect("barrier"));
    let (events, _received) = mpsc::channel();
    let modal = DialogModalOwner::new(session, events);
    let counter = Rc::clone(closes);
    *modal.active.borrow_mut() = Some(ActiveModal {
        owner,
        parent: PARENT,
        deadline,
        close: Rc::new(move || {
            counter.set(counter.get() + 1);
            Ok::<(), IpcError>(())
        }),
        cleanup: None,
    });
    Presented {
        modal,
        owner,
        _wake: wake,
        _temp: temp,
    }
}

fn cleanup_of(modal: &DialogModalOwner) -> Option<CleanupCause> {
    modal
        .active
        .borrow()
        .as_ref()
        .and_then(|active| active.cleanup)
}

#[test]
fn service_closes_a_cancelled_presentation_exactly_once() {
    let closes = Rc::new(Cell::new(0));
    let deadline = Instant::now() + Duration::from_secs(600);
    let fixture = presented(&closes, deadline);
    let (modal, owner) = (&fixture.modal, fixture.owner);

    // A live, uncancelled dialog only asks to be serviced again at its deadline.
    assert_eq!(
        modal.service_active(&mut |_| true, false).expect("service"),
        Some(deadline)
    );
    assert_eq!((closes.get(), cleanup_of(modal)), (0, None));

    modal
        .session
        .cancel(
            owner.identity,
            owner.attempt,
            owner.nonce,
            CorrelationId(92),
        )
        .expect("caller Cancel commits its tombstone");
    assert_eq!(
        modal.service_active(&mut |_| true, false).expect("service"),
        None
    );
    assert_eq!(
        (closes.get(), cleanup_of(modal)),
        (1, Some(CleanupCause::Custody))
    );
    // Further wakes while Show unwinds never dismiss twice.
    modal
        .service_active(&mut |_| true, true)
        .expect("service again");
    assert_eq!(closes.get(), 1);
}

#[test]
fn service_closes_for_a_lost_parent_stop_or_deadline() {
    let far = Instant::now() + Duration::from_secs(600);
    for (live, stopping, deadline, cause) in [
        (false, false, far, CleanupCause::ParentGone),
        (true, true, far, CleanupCause::Stopping),
        (true, false, Instant::now(), CleanupCause::Deadline),
    ] {
        let closes = Rc::new(Cell::new(0));
        let fixture = presented(&closes, deadline);
        let modal = &fixture.modal;
        modal
            .service_active(&mut |view| live && view == PARENT, stopping)
            .expect("service");
        assert_eq!((closes.get(), cleanup_of(modal)), (1, Some(cause)));
    }
}

#[test]
fn keld_close_is_a_dismissal_and_never_a_user_cancel() {
    let cancel = DialogReplyV1::Open {
        canceled: true,
        file_paths: Vec::new(),
    };
    assert_eq!(
        native_outcome(Ok(WindowsOpenOutcome::Reply(cancel.clone())), None),
        (MacDialogUiOutcome::FileResult, Some(cancel))
    );
    assert_eq!(
        native_outcome(Ok(WindowsOpenOutcome::Cleanup), Some(CleanupCause::Custody)),
        (MacDialogUiOutcome::Dismissed, None)
    );
    assert_eq!(
        native_outcome(Ok(WindowsOpenOutcome::Cleanup), None),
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
