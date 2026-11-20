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

#[test]
fn admitted_parent_retired_before_publication_still_reports_parent_retired() {
    fixture_observed(|router, peer, _writer, _progress, native, _guardian| {
        let target = router
            .current_primary_writer_target()
            .expect("current target")
            .expect("live link");
        let caller = target.caller();
        let owner = WindowOwner::new(caller.identity, caller.attempt);
        let mut registry = WindowRegistry::new();
        assert!(registry.mark_ready());
        let parent = add_window(&mut registry, owner, 7);
        let windows = Arc::new(Mutex::new(WindowSession::with_dialog_test_registry(
            registry, owner,
        )));
        let mut checked = router.clone();
        checked.windows = Some(Arc::clone(&windows));
        let correlation = CorrelationId(111);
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
        let dialog = checked.dialog.as_ref().expect("dialog owner");
        let work = dialog
            .take_work()
            .expect("pending work")
            .expect("one admitted original");
        windows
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
