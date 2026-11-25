//! Registry and session evidence only; no authenticated or native UI admission.
use super::{TestResult, WindowOwner, WindowSession};
use crate::app_session::{
    PrimaryLinkIdentity,
    window_registry::{CloseOutcome, WindowError},
};
use keld_ipc::window::{CloseVerdict, WindowEvent, WindowGeneration, WindowRef};

#[test]
fn b2_new_work_refuses_close_pending_until_exact_veto() -> TestResult {
    let owner = WindowOwner::new(PrimaryLinkIdentity::Fixture, 1);
    let wrong = WindowOwner::new(PrimaryLinkIdentity::Fixture, 2);
    let mut session = WindowSession::new(true);
    session.subscribed = Some(owner);
    let (_root, native, window, context) = session.fixture_original_recovery_document(owner)?;
    let lease = native.document();
    let view = context.view();
    let navigation = Some(lease.stamp().observed_generation());
    assert!(
        session
            .observe_b2_open_document(owner, window, &lease)?
            .same_binding(&lease)
    );
    let CloseOutcome::Requested {
        close_seq,
        fact: Some(fact),
    } = session.registry.native_close(view)
    else {
        return Err("native close did not create an owned attempt".into());
    };
    assert_eq!(fact.owner, owner);
    assert_eq!(
        fact.event,
        WindowEvent::CloseRequested { window, close_seq }
    );
    assert_eq!(session.admitted_dialog_view(owner, window)?, view);
    assert!(
        session
            .renderer_route(owner, view, navigation)?
            .document
            .same_binding(&lease)
    );
    assert_eq!(
        session
            .observe_b2_open_document(owner, window, &lease)
            .err(),
        Some(WindowError::StaleWindow),
        "new B2 work must refuse actual ClosePending"
    );
    assert_eq!(
        session
            .registry
            .close_reply_with_retirement(wrong, window, close_seq, CloseVerdict::Veto, |_| panic!(
                "veto must not invoke the retirement callback"
            ))
            .err(),
        Some(WindowError::WrongOwner)
    );
    assert_eq!(
        session.registry.close_reply_with_retirement(
            owner,
            window,
            close_seq + 1,
            CloseVerdict::Veto,
            |_| panic!("veto must not invoke the retirement callback")
        )?,
        CloseOutcome::Stale
    );
    assert_eq!(
        session
            .observe_b2_open_document(owner, window, &lease)
            .err(),
        Some(WindowError::StaleWindow)
    );
    assert_eq!(
        session.registry.close_reply_with_retirement(
            owner,
            window,
            close_seq,
            CloseVerdict::Veto,
            |_| panic!("veto must not invoke the retirement callback")
        )?,
        CloseOutcome::Vetoed
    );
    assert!(lease.is_current());
    assert!(
        session
            .observe_b2_open_document(owner, window, &lease)?
            .same_binding(&lease)
    );
    Ok(())
}

#[test]
fn b2_new_work_requires_exact_live_registry_binding() -> TestResult {
    let owner = WindowOwner::new(PrimaryLinkIdentity::Fixture, 1);
    let wrong = WindowOwner::new(PrimaryLinkIdentity::Fixture, 2);
    let mut session = WindowSession::new(true);
    session.subscribed = Some(owner);
    let (_root, native, window, _) = session.fixture_original_recovery_document(owner)?;
    let lease = native.document();
    assert!(
        session
            .observe_b2_open_document(owner, window, &lease)
            .is_ok()
    );
    assert_eq!(
        session
            .observe_b2_open_document(wrong, window, &lease)
            .err(),
        Some(WindowError::WrongOwner)
    );
    session.subscribed = Some(wrong);
    assert_eq!(
        session
            .observe_b2_open_document(wrong, window, &lease)
            .err(),
        Some(WindowError::WrongOwner)
    );
    session.subscribed = Some(owner);
    let stale = WindowRef {
        incarnation: WindowGeneration(window.incarnation.0 + 1),
        ..window
    };
    assert_eq!(
        session.observe_b2_open_document(owner, stale, &lease).err(),
        Some(WindowError::StaleWindow)
    );
    let mut other = WindowSession::new(true);
    let (_other_root, other_native, _, _) = other.fixture_original_recovery_document(owner)?;
    assert!(!lease.same_binding(&other_native.document()));
    assert!(
        session
            .observe_b2_open_document(owner, window, &other_native.document())
            .is_err()
    );
    assert!(
        session
            .observe_b2_open_document(owner, window, &lease)
            .is_ok()
    );
    session.registry.role_lost(owner, |_| {});
    assert_eq!(
        session
            .observe_b2_open_document(owner, window, &lease)
            .err(),
        Some(WindowError::WrongOwner)
    );
    Ok(())
}
