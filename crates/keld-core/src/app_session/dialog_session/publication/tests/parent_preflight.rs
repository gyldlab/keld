//! Parent classification at the guarded Core boundary; native windows are modeled.

use super::*;
use crate::app_session::window_registry::{
    BuildOutcome, CreateOutcome, WindowOwner, WindowRegistry,
};
use crate::app_session::window_router::WindowSession;
use keld_ipc::codec::{decode, encode};
use keld_ipc::window::{Rect, WindowGeneration, WindowId, WindowRef, WindowState};
use keld_native::dialog::DialogRequestV1;
use std::sync::Mutex;

fn add_window(registry: &mut WindowRegistry, owner: WindowOwner, view: u32) -> WindowRef {
    let CreateOutcome::Build { build, window, .. } = registry
        .create(owner, CorrelationId(1), 640, 480, None, None)
        .expect("modeled registry create")
    else {
        panic!("expected a newly built modeled window");
    };
    assert!(matches!(
        registry.native_built(
            build,
            WebviewId(view),
            WindowState {
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 640,
                    height: 480
                },
                focused: false,
                maximized: false,
                full_screen: false,
            },
        ),
        BuildOutcome::Created { .. }
    ));
    window
}

#[test]
fn supplied_invalid_parent_is_refused_before_dialog_admission() {
    fixture_observed(|router, peer, _writer, _progress, native, _guardian| {
        let target = router
            .current_primary_writer_target()
            .expect("current target")
            .expect("live link");
        let caller = target.caller();
        let current = WindowOwner::new(caller.identity, caller.attempt);
        let other = WindowOwner::new(caller.identity, caller.attempt + 1);
        let mut registry = WindowRegistry::new();
        assert!(registry.mark_ready());
        let valid = add_window(&mut registry, current, 7);
        let foreign = add_window(&mut registry, other, 8);
        let missing = WindowRef {
            id: WindowId(900),
            incarnation: WindowGeneration(900),
        };
        let stale = WindowRef {
            id: valid.id,
            incarnation: WindowGeneration(valid.incarnation.0 + 100),
        };
        let mut checked = router.clone();
        checked.windows = Some(Arc::new(Mutex::new(
            WindowSession::with_dialog_test_registry(registry, current),
        )));
        // Omitted parent is a Windows behavior preservation control, not a
        // statement about the separate macOS parentless contract.
        for (index, (case, parent)) in [
            ("missing", Some(missing)),
            ("stale", Some(stale)),
            ("wrong-owner", Some(foreign)),
            ("omitted-windows", None),
        ]
        .into_iter()
        .enumerate()
        {
            let correlation = CorrelationId(100 + u32::try_from(index).expect("small index"));
            let request = DialogRequestV1::Message {
                nonce: u64::try_from(index + 1).expect("small nonce"),
                parent,
                options: super::super::super::tests::options(),
            };
            checked
                .dispatch_dialog(
                    caller,
                    correlation,
                    &encode(&request).expect("valid Message"),
                )
                .expect("correlated refusal");
            let (header, bytes) = keld_ipc::link::read_frame(peer).expect("actual pipe reply");
            assert_eq!(
                (header.kind, header.channel, header.corr),
                (
                    FrameKind::Err,
                    keld_ipc::channel_table::DIALOG.id(),
                    correlation
                )
            );
            let error = decode::<CallError>(&bytes).expect("typed error");
            assert_eq!(
                error.code,
                if parent.is_some() {
                    "KELD-NATIVE-011"
                } else {
                    "KELD-NATIVE-010"
                },
                "pre-admission case: {case}"
            );
            let dialog = checked.dialog.as_ref().expect("dialog owner");
            assert!(
                dialog.fully_drained(),
                "refusal cannot reserve native custody"
            );
            assert!(dialog.has_capacity());
            assert!(
                matches!(native.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty)),
                "refusal cannot wake native UI"
            );
            assert!(
                checked
                    .current_primary_writer_target()
                    .expect("current target")
                    .is_some(),
                "refusal keeps link live"
            );
        }
        assert_eq!(
            checked.dialog_parent_view(current, valid),
            Ok(WebviewId(7)),
            "valid parent remains usable"
        );
    });
}

fn admit_parent_message(
    router: &PrimaryRouterHandle,
    caller: &PrimaryCallerContext,
    native: &Receiver<AppWindowCommand>,
    correlation: CorrelationId,
) -> (PrimaryRouterHandle, WindowRef) {
    let owner = WindowOwner::new(caller.identity, caller.attempt);
    let mut registry = WindowRegistry::new();
    assert!(registry.mark_ready());
    let parent = add_window(&mut registry, owner, 7);
    let mut checked = router.clone();
    checked.windows = Some(Arc::new(Mutex::new(
        WindowSession::with_dialog_test_registry(registry, owner),
    )));
    let request = DialogRequestV1::Message {
        nonce: 1,
        parent: Some(parent),
        options: super::super::super::tests::options(),
    };
    checked
        .dispatch_dialog(
            caller,
            correlation,
            &encode(&request).expect("valid Message"),
        )
        .expect("dialog admission");
    assert!(matches!(
        native.recv_timeout(Duration::from_secs(2)),
        Ok(AppWindowCommand::DialogWake)
    ));
    (checked, parent)
}

#[test]
fn admitted_parent_retired_before_publication_still_reports_parent_retired() {
    fixture_observed(|router, peer, _writer, _progress, native, _guardian| {
        let target = router
            .current_primary_writer_target()
            .expect("current target")
            .expect("live link");
        let caller = target.caller();
        let owner = WindowOwner::new(caller.identity, caller.attempt);
        let correlation = CorrelationId(111);
        let (checked, parent) = admit_parent_message(router, caller, native, correlation);
        let dialog = checked.dialog.as_ref().expect("dialog owner");
        let work = dialog
            .take_work()
            .expect("pending work")
            .expect("one admitted original");
        checked
            .windows
            .as_ref()
            .expect("window session")
            .lock()
            .expect("registry")
            .retire_dialog_test_parent(owner, parent, CorrelationId(112))
            .expect("modeled parent retirement");
        let outcome = DialogUiOutcome::Selected {
            response: 0,
            checkbox_checked: false,
        };
        dialog
            .record_native_outcome(work.owner, outcome, None)
            .expect("modeled native return");
        checked
            .dialog_native_finished(caller.attempt, work.owner.nonce, outcome)
            .expect("publish terminal");
        let (header, bytes) = keld_ipc::link::read_frame(peer).expect("actual pipe terminal");
        assert_eq!(
            (header.kind, header.channel, header.corr),
            (
                FrameKind::Err,
                keld_ipc::channel_table::DIALOG.id(),
                correlation
            )
        );
        assert_eq!(
            decode::<CallError>(&bytes).expect("typed error").code,
            "KELD-NATIVE-012"
        );
    });
}

#[test]
fn admitted_dialog_keeps_native_parent_loss_as_its_original_terminal() {
    use keld_native::dialog::CancelDisposition;
    fixture_observed(|router, peer, writer, notifications, native, _guardian| {
        let target = router
            .current_primary_writer_target()
            .expect("capture")
            .expect("live link");
        let caller = target.caller();
        let correlation = CorrelationId(113);
        let (checked, parent) = admit_parent_message(router, caller, native, correlation);
        let dialog = checked.dialog.as_ref().expect("dialog owner");
        let work = dialog
            .take_work()
            .expect("take admitted work")
            .expect("queued dialog");
        // Exercise the same Core transition as the Windows UI owner discovering
        // that the managed view is gone. Registry revalidation remains independent.
        dialog
            .parent_retiring(work.parent)
            .expect("retire the managed parent");
        let outcome = DialogUiOutcome::Dismissed;
        dialog
            .record_native_outcome(work.owner, outcome, None)
            .expect("record dismissed work");
        let attempt = work.owner.attempt;
        let nonce = work.owner.nonce;
        assert_eq!(
            checked.dialog_parent_view(WindowOwner::new(caller.identity, caller.attempt), parent),
            Ok(WebviewId(7))
        );
        assert!(!dialog.has_capacity(), "original still awaits its event");
        let cancel = CorrelationId(114);
        checked
            .dispatch_dialog(
                caller,
                cancel,
                &encode(&DialogRequestV1::Cancel { nonce }).expect("valid Cancel"),
            )
            .expect("late Cancel reply");
        let (ack, bytes) = keld_ipc::link::read_frame(peer).expect("independent ACK");
        let disposition = decode::<DialogReplyV1>(&bytes).expect("Cancel reply");
        checked
            .dialog_native_finished(attempt, nonce, outcome)
            .expect("publish original terminal");
        let (header, bytes) = keld_ipc::link::read_frame(peer).expect("original pipe terminal");
        assert_eq!(
            (header.kind, header.channel, header.corr),
            (
                FrameKind::Err,
                keld_ipc::channel_table::DIALOG.id(),
                correlation
            )
        );
        assert_eq!(
            decode::<CallError>(&bytes).expect("typed terminal").code,
            "KELD-NATIVE-012",
            "native parent loss belongs to the original call"
        );
        assert_eq!((ack.kind, ack.corr), (FrameKind::Reply, cancel));
        assert_eq!(
            disposition,
            DialogReplyV1::Cancel {
                disposition: CancelDisposition::AlreadyCompleted
            }
        );
        progress(notifications, writer);
        checked
            .service_dialog_writer_progress()
            .expect("settle original write");
        assert!(dialog.has_capacity());
    });
}
