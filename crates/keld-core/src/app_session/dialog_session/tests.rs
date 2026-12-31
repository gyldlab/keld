use super::{
    AppWindowCommand, CancelDisposition, CorrelationId, DialogFault, DialogOwner, DialogReplyV1,
    DialogSession, MacDialogUiOutcome, MessageOptions, PrimaryLinkIdentity, WebviewId,
};
use keld_ipc::window::{WindowGeneration, WindowId, WindowRef};
use sha2::{Digest as _, Sha256};
use std::sync::mpsc;

// The primary-reader fixtures below use Unix socket pairs and macOS sessions.
#[cfg(target_os = "macos")]
#[path = "publication_tests.rs"]
mod publication;

pub(super) fn with_manifest(
    source: &str,
) -> (
    DialogSession,
    mpsc::Receiver<AppWindowCommand>,
    tempfile::TempDir,
) {
    let temp = tempfile::tempdir().expect("private immutable manifest");
    let path = temp.path().join("keld.permissions.jsonc");
    std::fs::write(&path, source).expect("source bytes");
    let digest: [u8; 32] = Sha256::digest(source.as_bytes()).into();
    let verified = keld_guard::verified_manifest::load_verified_manifest(
        std::fs::File::open(&path).expect("retained source"),
        path,
        digest,
    )
    .expect("verified snapshot");
    let (wake, receive) = mpsc::channel();
    (DialogSession::new(verified, wake), receive, temp)
}

// This is the admitted operation sequence scoped to an authenticated role
// generation. It is a replay/cancellation identifier, not cryptographic keying.
// Generate distinct test operations; wrong-sequence paths borrow another owner.
pub(super) fn next_operation_sequence() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn original(correlation: u32) -> DialogOwner {
    DialogOwner {
        identity: PrimaryLinkIdentity::Fixture,
        attempt: 1,
        correlation: CorrelationId(correlation),
        nonce: next_operation_sequence(),
        parent: Some(WindowRef {
            id: WindowId(1),
            incarnation: WindowGeneration(1),
        }),
    }
}

pub(super) fn options() -> MessageOptions {
    MessageOptions {
        message: "Unsaved changes".to_owned(),
        kind: keld_native::dialog::MessageKind::Question,
        buttons: vec!["Save".to_owned(), "Cancel".to_owned(), "Discard".to_owned()],
        default_id: Some(0),
        cancel_id: Some(1),
        normalize_access_keys: true,
        title: Some("Confirm".to_owned()),
        detail: None,
        no_link: true,
        checkbox_label: None,
        checkbox_checked: None,
    }
}

#[test]
fn dialog_guard_denial_never_allocates_or_wakes_native_owner() {
    let (session, receive, _temp) = with_manifest(r#"{"app":{"system":[]}}"#);
    assert_eq!(session.authorize().unwrap_err().code, "KELD-GUARD001");
    assert!(session.has_capacity());
    assert!(session.fully_drained());
    assert!(receive.try_recv().is_err());
}

// Exercise the actual primary reader and constructor-owned native sessions.
// Removing either the channel registration or its reader dispatch arm must fail
// the correlated Guard ERR; direct handler tests cannot prove that connection.
// The paired-stream fixture proves routing, not Runtime admission or native UI.
#[cfg(any(target_os = "macos", windows))]
fn native_guard_denial_through_primary_reader(channel: keld_ipc::ChannelId) {
    use crate::app_session as app;
    use keld_ipc::codec::{decode, encode};
    use keld_ipc::echo::{EchoRequest, EchoResponse};
    use keld_ipc::frame::FrameKind;
    use keld_ipc::link::{AppLinkDeadlines as _, read_frame, write_frame};
    use std::time::Duration;

    let (source, _source_wake, _temp) = with_manifest(r#"{"app":{"system":[]}}"#);
    let snapshot = app::GuardSnapshot::prepare(source.verified.clone())
        .expect("prepare the existing immutable Guard snapshot");
    // A Unix socket pair, or an authenticated named-pipe pair on Windows.
    let (server, mut peer) = app::tests::primary_test_stream_pair();
    peer.set_app_link_deadlines(Some(Duration::from_secs(3)))
        .expect("bounded wire observations");
    let (window_tx, window_rx) = mpsc::channel();
    let (guardian_tx, _guardian_rx) = mpsc::channel();
    let router = app::PrimaryRouter::start_with_fs_test_gate(
        server,
        window_tx,
        app::PlatformPrimaryOwnerHandle {
            command_tx: guardian_tx,
        },
        app::SessionShutdownState::new(),
        Some(&snapshot),
        None,
    )
    .expect("start the actual guarded primary reader");

    let observed = (|| {
        // Guard must refuse before either native decoder sees this malformed
        // body. A fabricated success or generic decoder error is not the oracle.
        write_frame(
            &mut peer,
            FrameKind::Call,
            0,
            channel,
            CorrelationId(47),
            &[255],
        )?;
        let denied = read_frame(&mut peer)?;
        let echo = encode(&EchoRequest {
            message: "healthy after native Guard denial".to_owned(),
            count: 9,
        })?;
        write_frame(
            &mut peer,
            FrameKind::Call,
            0,
            keld_ipc::ECHO_CHANNEL,
            CorrelationId(48),
            &echo,
        )?;
        Ok::<_, keld_ipc::IpcError>((denied, read_frame(&mut peer)?))
    })();
    // Join the real reader/FS worker before asserting, including for a missing
    // route mutation which causes a bounded read failure instead of a reply.
    let cleanup = router.shutdown();
    let ((denied_header, denied_body), (echo_header, echo_body)) =
        observed.expect("native CALL must reach its Guard and preserve the primary link");
    cleanup.expect("join the actual primary reader and filesystem worker");
    assert_eq!(
        (
            denied_header.kind,
            denied_header.channel,
            denied_header.corr
        ),
        (FrameKind::Err, channel, CorrelationId(47))
    );
    assert_eq!(
        decode::<keld_ipc::CallError>(&denied_body)
            .expect("canonical typed Guard refusal")
            .code,
        "KELD-GUARD001"
    );
    assert_eq!(
        (echo_header.kind, echo_header.channel, echo_header.corr),
        (FrameKind::Reply, keld_ipc::ECHO_CHANNEL, CorrelationId(48))
    );
    assert_eq!(
        decode::<EchoResponse>(&echo_body).expect("healthy follow-up response"),
        EchoResponse {
            message: "healthy after native Guard denial".to_owned(),
            count: 9,
        }
    );
    assert!(
        window_rx.try_recv().is_err(),
        "denial must not wake native UI"
    );
}

#[cfg(any(target_os = "macos", windows))]
#[test]
fn primary_reader_routes_dialog_guard_denial_and_keeps_link_healthy() {
    // Windows constructs the dialog owner only behind its test gate.
    #[cfg(windows)]
    crate::app_session::TEST_ADMIT_WINDOWS_DIALOG.with(|admit| admit.set(true));
    native_guard_denial_through_primary_reader(keld_ipc::channel_table::DIALOG.id());
}

#[cfg(target_os = "macos")]
#[test]
fn primary_reader_routes_menu_guard_denial_and_keeps_link_healthy() {
    native_guard_denial_through_primary_reader(keld_ipc::channel_table::MENU.id());
}

#[test]
fn retiring_fs_only_generation_without_a_dialog_must_not_enqueue_native_ui_wake() {
    let (session, native, _temp) = with_manifest(r#"{"app":{"system":["dialog"]}}"#);
    let identity = PrimaryLinkIdentity::Fixture;
    session.retire(identity, 1);
    assert!(
        native.try_recv().is_err(),
        "no dialog was reserved, so no native work exists"
    );
    assert!(session.fully_drained());
    assert!(session.has_capacity());
}

#[test]
fn dialog_cancel_at_capacity_keeps_distinct_original_and_cancel_correlations() {
    let (session, wake, _temp) = with_manifest(r#"{"app":{"system":["dialog"]}}"#);
    session.authorize().expect("verified exact dialog grant");
    let first = original(7);
    let successor = original(8);
    assert_ne!(first.nonce, successor.nonce);
    session
        .reserve(first, options(), WebviewId(3))
        .expect("one reservation");
    assert!(matches!(
        wake.try_recv(),
        Ok(AppWindowCommand::MacDialogWake)
    ));
    assert_eq!(
        session.pending_original_for(first.identity, first.attempt),
        Some(CorrelationId(7))
    );
    assert_eq!(
        session.reserve(successor, options(), WebviewId(3)),
        Err(DialogFault::Busy)
    );
    assert_eq!(
        session.cancel(
            first.identity,
            first.attempt,
            successor.nonce,
            CorrelationId(9)
        ),
        Err(DialogFault::InvalidRequest),
        "another operation's sequence cannot cancel this reservation",
    );
    assert_eq!(
        session.pending_original_for(first.identity, first.attempt),
        Some(first.correlation),
        "wrong-sequence Cancel must preserve the original",
    );
    assert!(
        wake.try_recv().is_err(),
        "wrong Cancel must not wake native UI"
    );
    assert_eq!(
        session.cancel(first.identity, first.attempt, first.nonce, CorrelationId(7)),
        Err(DialogFault::InvalidRequest),
        "a Cancel may not overwrite its original correlation",
    );
    assert_eq!(
        session.cancel(first.identity, first.attempt, first.nonce, CorrelationId(8)),
        Ok(CancelDisposition::Requested),
    );
    assert!(matches!(
        wake.try_recv(),
        Ok(AppWindowCommand::MacDialogWake)
    ));
    assert!(session.take_work().expect("bounded pending work").is_some());
    assert!(!session.may_present(first).expect("tombstone"));
    session
        .record_native_outcome(first, MacDialogUiOutcome::Dismissed, None)
        .expect("OS callback observed after cancellation");
    assert!(
        session
            .complete(
                first.attempt,
                successor.nonce,
                MacDialogUiOutcome::Dismissed
            )
            .expect("wrong-sequence callback is stale")
            .is_none(),
        "wrong callback must not publish or release the cancelled original"
    );
    assert!(!session.has_capacity());
    let terminal = session
        .complete(first.attempt, first.nonce, MacDialogUiOutcome::Dismissed)
        .expect("OS callback modeled as already physically drained");
    assert!(terminal == Some((first, Err(DialogFault::Cancelled))));
    assert!(session.fully_drained());
    assert!(session.has_capacity());
    assert!(
        session
            .complete(
                first.attempt,
                first.nonce,
                MacDialogUiOutcome::Selected {
                    response: 0,
                    checkbox_checked: false,
                }
            )
            .expect("late native event")
            .is_none()
    );
}

#[test]
fn dialog_committed_native_result_wins_before_late_cancel_and_role_retirement() {
    let (session, _wake, _temp) = with_manifest(r#"{"app":{"system":["dialog"]}}"#);
    let first = original(15);
    let successor = original(16);
    assert_ne!(first.nonce, successor.nonce);
    session
        .reserve(first, options(), WebviewId(2))
        .expect("reserve");
    session.take_work().expect("one work");
    session
        .record_native_outcome(
            first,
            MacDialogUiOutcome::Selected {
                response: 2,
                checkbox_checked: true,
            },
            None,
        )
        .expect("real native click committed before event dispatch");
    assert!(
        session
            .complete(
                first.attempt,
                successor.nonce,
                MacDialogUiOutcome::Selected {
                    response: 2,
                    checkbox_checked: true,
                }
            )
            .expect("foreign operation sequence is stale")
            .is_none(),
        "wrong-sequence native result cannot publish the committed result"
    );
    assert!(!session.has_capacity());
    let reply = session
        .complete(
            first.attempt,
            first.nonce,
            MacDialogUiOutcome::Selected {
                response: 2,
                checkbox_checked: true,
            },
        )
        .expect("observed physical native completion");
    assert!(
        reply
            == Some((
                first,
                Ok(DialogReplyV1::Message {
                    response: 2,
                    checkbox_checked: true,
                })
            ))
    );
    assert_eq!(
        session.cancel(
            first.identity,
            first.attempt,
            first.nonce,
            CorrelationId(99)
        ),
        Ok(CancelDisposition::AlreadyCompleted),
    );
    session.retire(first.identity, first.attempt);
    assert!(
        session
            .complete(first.attempt, first.nonce, MacDialogUiOutcome::Dismissed)
            .unwrap()
            .is_none()
    );
}

#[test]
fn appkit_observed_native_click_is_terminal_before_event_coordinator_receives_it() {
    let (session, _wake, _temp) = with_manifest(r#"{"app":{"system":["dialog"]}}"#);
    let first = original(22);
    session
        .reserve(first, options(), WebviewId(3))
        .expect("reserve one effect");
    session.take_work().expect("Tao owns one physical panel");
    // The Tao thread observed callback + invisibility first; its event
    // packet has not reached Core yet. A later Cancel must not supersede
    // an already observed real click across this scheduling gap.
    session
        .record_native_outcome(
            first,
            MacDialogUiOutcome::Selected {
                response: 2,
                checkbox_checked: false,
            },
            None,
        )
        .expect("UI callback wins at physical observation");
    assert_eq!(
        session.cancel(
            first.identity,
            first.attempt,
            first.nonce,
            CorrelationId(66)
        ),
        Ok(CancelDisposition::AlreadyCompleted),
    );
    let result = session
        .complete(
            first.attempt,
            first.nonce,
            MacDialogUiOutcome::Selected {
                response: 2,
                checkbox_checked: false,
            },
        )
        .expect("coordinator receives already committed native outcome");
    assert!(matches!(result, Some((owner, Ok(DialogReplyV1::Message {
            response: 2, checkbox_checked: false,
        }))) if owner == first));
    assert!(session.fully_drained());
}

#[test]
fn cancel_reply_waits_for_native_begin_return_and_is_claimed_once() {
    let (session, _wake, _temp) = with_manifest(r#"{"app":{"system":["dialog"]}}"#);
    let original = original(90);
    session
        .reserve(original, options(), WebviewId(3))
        .expect("reservation");
    assert!(session.take_work().expect("main owner").is_some());
    assert!(session.claim_presentation(original).expect("begin claim"));
    let ack = CorrelationId(91);
    assert_eq!(
        session.cancel_for_wire(original.identity, original.attempt, original.nonce, ack),
        Ok(None),
        "the reader retains a reply without waiting for the main thread"
    );
    assert!(
        session
            .owns_correlation(original.identity, original.attempt, ack)
            .expect("exact waiter")
    );
    assert_eq!(
        session
            .take_cancel_after_presentation(original.identity, original.attempt, original.nonce)
            .expect("same role"),
        None,
        "a begin claim alone must never permit an ACK"
    );
    let other = CorrelationId(92);
    assert_eq!(
        session.cancel_for_wire(original.identity, original.attempt, original.nonce, other),
        Err(DialogFault::Busy),
        "do not replace the existing owed response"
    );
    assert!(
        session
            .finish_presentation(original)
            .expect("native begin returned")
    );
    assert_eq!(
        session
            .take_cancel_after_presentation(original.identity, original.attempt + 1, original.nonce)
            .expect("successor refusal"),
        None
    );
    assert_eq!(
        session
            .take_cancel_after_presentation(original.identity, original.attempt, original.nonce)
            .expect("exact waiter"),
        Some(ack)
    );
    assert_eq!(
        session
            .take_cancel_after_presentation(original.identity, original.attempt, original.nonce)
            .expect("duplicate internal receipt"),
        None
    );
    session
        .record_native_outcome(original, MacDialogUiOutcome::Dismissed, None)
        .expect("physical dismissal");
    let terminal = session
        .complete(
            original.attempt,
            original.nonce,
            MacDialogUiOutcome::Dismissed,
        )
        .expect("separate original terminal");
    assert!(terminal == Some((original, Err(DialogFault::Cancelled))));
    assert!(session.fully_drained());
}

#[test]
fn generation_retirement_claims_cancel_and_original_before_the_begin_receipt() {
    let (session, _wake, _temp) = with_manifest(r#"{"app":{"system":["dialog"]}}"#);
    let original = original(94);
    let cancel = CorrelationId(95);
    session
        .reserve(original, options(), WebviewId(3))
        .expect("reservation");
    assert!(session.take_work().expect("main owner").is_some());
    assert!(session.claim_presentation(original).expect("begin claim"));
    assert_eq!(
        session.cancel_for_wire(original.identity, original.attempt, original.nonce, cancel),
        Ok(None)
    );
    assert_eq!(
        session
            .claim_retirement_dialog_calls(original.identity, original.attempt + 1)
            .expect("successor retirement"),
        [None, None]
    );
    assert_eq!(
        session
            .claim_retirement_dialog_calls(original.identity, original.attempt)
            .expect("current writer claims both owed correlations"),
        [Some(cancel), Some(original.correlation)]
    );
    assert!(
        !session
            .finish_presentation(original)
            .expect("native begin returned")
    );
    assert_eq!(
        session
            .take_cancel_after_presentation(original.identity, original.attempt, original.nonce)
            .expect("retired waiter"),
        None
    );
    assert!(
        !session.has_capacity(),
        "writer retirement does not prove physical drain"
    );
    assert!(
        session
            .complete_native(
                original.attempt,
                original.nonce,
                MacDialogUiOutcome::Dismissed,
                |_| false
            )
            .expect("physical retirement only")
            .is_none()
    );
    assert!(session.fully_drained());
}

#[test]
fn native_callback_time_arbitrates_at_the_original_deadline() {
    use std::time::{Duration, Instant};
    let before = Instant::now();
    let deadline = before + Duration::from_millis(1);
    let after = deadline + Duration::from_millis(1);
    assert!(!super::deadline_elapsed(before, deadline, None));
    assert!(super::deadline_elapsed(deadline, deadline, None));
    assert!(!super::deadline_elapsed(after, deadline, Some(before)));
    assert!(super::deadline_elapsed(after, deadline, Some(deadline)));
    assert!(super::deadline_elapsed(after, deadline, Some(after)));
}

/// GH-1189 T-3 AC-10: the task dialog's teardown returns focus to its parent
/// before `Show` returns, so that focus fact reaches Core before the modal's
/// outcome. Delivered at once, an app's `focus` listener would open its next
/// dialog while the slot is still held and get Busy. Core holds the gain
/// until custody is free; the blur as the modal opens is not held.
#[cfg(windows)]
#[test]
fn a_parent_focus_gained_while_the_modal_closes_reaches_the_app_after_custody_is_free() {
    use keld_wv::AppWindowEvent;
    let (session, _wake, _temp) = with_manifest(r#"{"app":{"system":["dialog"]}}"#);
    let view = WebviewId(3);
    let first = original(31);
    session
        .reserve(first, options(), view)
        .expect("reserve one effect");
    session.take_work().expect("the UI owner takes the work");
    let early = AppWindowEvent::WindowFocus {
        view,
        focused: true,
    };
    assert_eq!(session.hold_focus(early), Some(early), "no modal yet");
    assert!(session.claim_presentation(first).expect("claim"));
    session.finish_presentation(first).expect("barrier opens");
    assert!(session.native_modal_open());
    let blur = AppWindowEvent::WindowFocus {
        view,
        focused: false,
    };
    assert_eq!(session.hold_focus(blur), Some(blur), "the blur is not held");

    let gained = AppWindowEvent::WindowFocus {
        view,
        focused: true,
    };
    if session.hold_focus(gained).is_some() {
        // The app's focus listener asks for its next dialog right here.
        assert!(
            session.has_capacity(),
            "focus reached the app while the slot was held: its dialog gets Busy"
        );
    }
    let clicked = MacDialogUiOutcome::Selected {
        response: 1,
        checkbox_checked: false,
    };
    session
        .record_native_outcome(first, clicked, None)
        .expect("Show returned");
    assert_eq!(session.released_focus(), []);
    session
        .complete(first.attempt, first.nonce, clicked)
        .expect("Core frees custody and writes the terminal");
    assert!(session.has_capacity());
    assert_eq!(session.released_focus(), [gained]);
    assert_eq!(session.released_focus(), [], "delivered once");
    session
        .reserve(original(32), options(), view)
        .expect("the focus listener's dialog is admitted");
}
