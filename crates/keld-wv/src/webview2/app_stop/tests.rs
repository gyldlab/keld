use super::AppStopFence;
use crate::WvError;
use std::cell::{Cell, RefCell};

#[test]
fn core_terminal_fence_precedes_close_and_release_and_runs_once() {
    let trace = RefCell::new(Vec::new());
    let mut callback = || {
        trace.borrow_mut().push("Core fence");
        Ok(())
    };
    let mut fence = AppStopFence::new(Some(&mut callback));
    assert!(fence.run(|| {
        trace
            .borrow_mut()
            .extend(["controller Close", "release arm"]);
    }));
    assert!(fence.run(|| trace.borrow_mut().push("later drain")));
    assert!(!fence.failed());
    assert_eq!(
        *trace.borrow(),
        [
            "Core fence",
            "controller Close",
            "release arm",
            "later drain"
        ]
    );
}

#[test]
fn refused_core_fence_keeps_zero_view_release_unproved_and_cannot_be_retried() {
    let calls = Cell::new(0);
    let would_now_allow = Cell::new(false);
    let closed = Cell::new(false);
    let released = Cell::new(false);
    let mut callback = || {
        calls.set(calls.get() + 1);
        if would_now_allow.get() {
            Ok(())
        } else {
            Err(WvError::EventLoop(String::from("first Core fence failure")))
        }
    };
    let mut fence = AppStopFence::new(Some(&mut callback));
    assert!(!fence.run(|| {
        closed.set(true);
        released.set(true);
    }));
    would_now_allow.set(true);
    assert!(!fence.run(|| released.set(true)));
    assert_eq!(calls.get(), 1);
    assert!(!closed.get() && !released.get());
    assert!(fence.failed());
    let error = fence.take_failure().expect("same retained first failure");
    assert!(error.to_string().contains("first Core fence failure"));
    assert!(
        fence.failed(),
        "moving the error cannot erase terminal refusal"
    );
    assert!(!fence.run(|| released.set(true)));
    assert!(!released.get());
    assert_eq!(calls.get(), 1);
}

#[test]
fn existing_standalone_stop_keeps_its_native_owner_path() {
    let stopped = Cell::new(false);
    let mut fence = AppStopFence::new(None);
    assert!(fence.run(|| stopped.set(true)));
    assert!(stopped.get());
    assert!(!fence.failed());
}
