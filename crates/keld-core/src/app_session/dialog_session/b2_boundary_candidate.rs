//! Nonselected Core-side observation proof. No B2 admission or effect route.
//! Native's separate fixed model fixture exposes no effect or authentication API.
//! A document fixture models a native lease; it is not OS acceptance.

use super::{options, original, with_manifest};
use crate::app_session::{
    self as app, HostAppError, PrimaryCallerContext, PrimaryLinkIdentity, PrimaryRouterHandle,
    app_detail, window_registry::WindowOwner, window_router::WindowSession,
    with_primary_caller_locked,
};
use keld_ipc::{CorrelationId, window::WindowRef};
use keld_runtime::primary::{RoleOwner, RolePrincipal};
use keld_wv::{
    WebviewId,
    wkwebview::{MacDialogUiOutcome, MacNativeDocumentLease},
};
use std::sync::{Arc, Mutex};

// An observation is neither a B2 generation nor reusable effect authority.
// Keep the Runtime principal opaque; never derive it from numeric identifiers.
type ContextObservation = (RolePrincipal, u32, WindowRef, MacNativeDocumentLease);

fn exact_route(
    windows: &WindowSession,
    owner: WindowOwner,
    window: WindowRef,
    expected: &MacNativeDocumentLease,
) -> Option<MacNativeDocumentLease> {
    windows
        .observe_b2_open_document(owner, window, expected)
        .ok()
}

fn observe_current(
    router: &PrimaryRouterHandle,
    caller: &PrimaryCallerContext,
    window: WindowRef,
    document: &MacNativeDocumentLease,
) -> Result<Option<ContextObservation>, HostAppError> {
    let mut observation = None;
    with_primary_caller_locked(&router.current, &router.shutdown, caller, |current| {
        let Some(active) = current.as_ref() else {
            return Ok(());
        };
        // The historical paired-stream fixture is not an authenticated role.
        let PrimaryLinkIdentity::Role(principal) = active.identity else {
            return Ok(());
        };
        if principal.owner() != RoleOwner::Primary {
            return Ok(());
        }
        let Some(windows) = &router.windows else {
            return Ok(());
        };
        let windows = windows
            .lock()
            .map_err(|_| app_detail("B2 test observation", "registry lock poisoned"))?;
        let owner = WindowOwner::new(active.identity, active.attempt);
        observation = exact_route(&windows, owner, window, document)
            .map(|lease| (principal, active.attempt, window, lease));
        Ok(())
    })?;
    Ok(observation)
}

#[test]
fn b2_core_boundary_lease_observation_does_not_authenticate_fixture()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut router, _peer, _guardian, _commands) =
        app::tests::initial_ready_router_with_window_loop();
    router.windows = Some(Arc::new(Mutex::new(WindowSession::new(true))));
    let caller = {
        let current = router.current.lock().map_err(|_| "current")?;
        let active = current.as_ref().ok_or("fixture generation")?;
        PrimaryCallerContext {
            attempt: active.attempt,
            identity: active.identity,
            reader_stop: Arc::clone(&active.reader_stop),
        }
    };
    assert!(caller.identity == PrimaryLinkIdentity::Fixture);
    router.subscribe_window(
        &caller,
        CorrelationId(710),
        keld_ipc::channel_table::WINDOW.wire_id(),
    )?;
    let owner = WindowOwner::new(caller.identity, caller.attempt);
    let windows = router.windows.as_ref().ok_or("registry")?;
    let (_owned, mut native, window, context) = windows
        .lock()
        .map_err(|_| "registry")?
        .fixture_original_recovery_document(owner)?;
    let document = native.document();
    assert_eq!(context.view(), document.stamp().view());
    // Positive control for registry state only. No authentication assertion.
    assert!(
        exact_route(
            &*windows.lock().map_err(|_| "registry")?,
            owner,
            window,
            &document,
        )
        .is_some()
    );
    assert!(observe_current(&router, &caller, window, &document)?.is_none());

    let mut other_session = WindowSession::new(true);
    let (_other_owned, other, _, _) = other_session.fixture_original_recovery_document(owner)?;
    assert!(!document.same_binding(&other.document()));
    assert!(
        exact_route(
            &*windows.lock().map_err(|_| "registry")?,
            owner,
            window,
            &other.document(),
        )
        .is_none()
    );
    native.revoke();
    assert!(
        exact_route(
            &*windows.lock().map_err(|_| "registry")?,
            owner,
            window,
            &document,
        )
        .is_none()
    );
    Ok(())
}

#[test]
fn b2_core_boundary_retirement_waits_for_matching_modeled_drain()
-> Result<(), Box<dyn std::error::Error>> {
    let (session, _wake, _owned) = with_manifest(r#"{"app":{"system":["dialog"]}}"#);
    let first = original(711);
    let successor = original(712);
    session
        .reserve(first, options(), WebviewId(3))
        .expect("reserve");
    let work = session.take_work()?.ok_or("pending work")?;
    assert!(work.owner == first);
    session.retire(first.identity, first.attempt);
    assert!(!session.fully_drained());
    assert!(!session.has_capacity());
    // Modeled notification at the real Core callback boundary, not a UI click.
    session.record_native_outcome(first, MacDialogUiOutcome::Dismissed, None)?;
    assert!(!session.fully_drained());
    assert!(
        session
            .complete(
                first.attempt,
                successor.nonce,
                MacDialogUiOutcome::Dismissed
            )?
            .is_none()
    );
    assert!(!session.fully_drained());
    assert!(!session.has_capacity());
    assert!(
        session
            .complete(first.attempt, first.nonce, MacDialogUiOutcome::Dismissed)?
            .is_none()
    );
    assert!(session.fully_drained());
    assert!(session.has_capacity());
    session
        .reserve(successor, options(), WebviewId(3))
        .expect("healthy successor");
    assert!(session.take_work()?.is_some());
    session.retire(successor.identity, successor.attempt);
    assert!(
        session
            .complete(
                successor.attempt,
                successor.nonce,
                MacDialogUiOutcome::Dismissed
            )?
            .is_none()
    );
    assert!(session.fully_drained());
    Ok(())
}

// This is a cross-crate linkage test of the same private Native Machine, not
// a positive Core admission. The actual fixture caller still refuses above.
#[test]
fn b2_core_links_only_the_inert_native_observation_fixture() {
    assert_eq!(
        keld_native::dialog::observe_b2_composition_fixture(),
        Ok(())
    );
}
