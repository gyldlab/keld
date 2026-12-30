//! Synthetic cleanup decision checks. No native creation is submitted by these tests.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::Session;

fn check_pending_creation(pending_environment: bool) {
    let mut session = Session::new(
        Path::new("unused-pure-fixture-profile"),
        String::new(),
        Vec::new(),
    );
    session.cleanup_deadline = Instant::now();
    if pending_environment {
        session.pending_environment = Some(Rc::new(RefCell::new(None)));
    } else {
        session.pending_controller = Some(Rc::new(RefCell::new(None)));
    }
    let cleanup = session.shutdown();
    let pending = session.pending_environment.is_some() || session.pending_controller.is_some();
    // These phantom slots own no COM/window/profile resource and have no native
    // callback. Disarm them so this pure check cannot invoke the fatal Drop path.
    session.pending_environment = None;
    session.pending_controller = None;
    assert!(pending, "unresolved completion custody was discarded");
    assert_eq!(cleanup["fatal_process_exit_required"], true);
    for flag in [
        "controller_closed",
        "window_destroyed",
        "profile_removed",
        "com_uninitialized",
    ] {
        assert_eq!(
            cleanup[flag], false,
            "fatal pending callback was described as orderly cleanup: {flag}"
        );
    }
    assert!(
        cleanup["faults"]
            .as_array()
            .is_some_and(|faults| !faults.is_empty())
    );
}

#[test]
fn unresolved_environment_requires_process_exit_without_orderly_teardown() {
    check_pending_creation(true);
}

#[test]
fn unresolved_controller_requires_process_exit_without_orderly_teardown() {
    check_pending_creation(false);
}

fn work_session(deadline: Instant) -> Session {
    let mut session = Session::new(
        Path::new("unused-pure-fixture-profile"),
        String::new(),
        Vec::new(),
    );
    session.work_deadline = deadline;
    session
}

#[test]
fn completion_ready_at_work_deadline_gets_no_credit_and_stays_pending() {
    let session = work_session(Instant::now());
    let slot = Rc::new(RefCell::new(Some(Ok(7_u32))));
    assert!(session.completion(&slot, "late").is_err());
    assert!(
        matches!(*slot.borrow(), Some(Ok(7))),
        "late native result must stay for creation cleanup"
    );
    let on_time = work_session(Instant::now() + Duration::from_secs(5));
    assert_eq!(on_time.completion(&slot, "on time"), Ok(7));
}

#[test]
fn event_matched_at_work_deadline_gets_no_credit() {
    let session = work_session(Instant::now());
    session
        .trace
        .borrow_mut()
        .record("late-event", serde_json::json!({}));
    assert!(session.wait_event("late-event").is_err());
    let on_time = work_session(Instant::now() + Duration::from_secs(5));
    on_time
        .trace
        .borrow_mut()
        .record("late-event", serde_json::json!({}));
    assert_eq!(on_time.wait_event("late-event"), Ok(()));
}
