//! Managed fault teardown must finish before the shared barrier arms.

use super::{
    ProfileReleaseWait, ReleaseSite, abnormal_receipt, alive_process_handle, release_channel,
    test_binding,
};
use std::cell::Cell;
use std::time::Duration;

#[test]
fn a_fault_closes_every_owner_before_arming_and_repeated_poll_never_renews() {
    let (sender, receiver) = release_channel();
    let release = ProfileReleaseWait::with_bounds(
        Some(receiver),
        test_binding(),
        Some(alive_process_handle()),
        ReleaseSite::Host,
        Duration::from_hours(1),
        Duration::from_hours(1),
    );
    let legacy_retired = Cell::new(false);
    let managed_retired = Cell::new(false);
    let callback_count = Cell::new(0);

    // The full fault-reaction callback closes both owners and then arms the
    // shared barrier. Actual HWND/COM teardown remains the native fixture's duty.
    sender
        .send(abnormal_receipt())
        .expect("native fault receipt");
    assert!(release.poll_host_receipts_with(false, || {
        assert_eq!(
            release.armed_at.get(),
            None,
            "the barrier armed before managed Close"
        );
        assert!(!legacy_retired.replace(true));
        assert!(!managed_retired.replace(true));
        callback_count.set(callback_count.get() + 1);
        release.arm();
    }));
    assert!(legacy_retired.get() && managed_retired.get());
    assert_eq!(callback_count.get(), 1, "the close owner must actually run");
    let first = release
        .armed_at
        .get()
        .expect("armed after every controller closed");

    assert!(release.poll_host_receipts_with(false, || {
        assert!(
            legacy_retired.get() && managed_retired.get(),
            "no owner resurrected"
        );
        assert_eq!(
            release.armed_at.get(),
            Some(first),
            "a repeated fault cannot renew its bound"
        );
        callback_count.set(callback_count.get() + 1);
        release.arm();
    }));
    assert_eq!(
        callback_count.get(),
        2,
        "the idempotent existing fault reaction remains live"
    );
    assert_eq!(release.armed_at.get(), Some(first));
}

#[test]
fn a_healthy_poll_does_not_close_managed_resources_or_arm_shutdown() {
    let (_sender, receiver) = release_channel();
    let release = ProfileReleaseWait::with_bounds(
        Some(receiver),
        test_binding(),
        Some(alive_process_handle()),
        ReleaseSite::Host,
        Duration::from_hours(1),
        Duration::from_hours(1),
    );
    let closed = Cell::new(false);
    assert!(!release.poll_host_receipts_with(false, || closed.set(true)));
    assert!(!closed.get());
    assert_eq!(release.armed_at.get(), None);
}

/// GH-1189: a browser failure under a presenting modal's `Show` goes to the
/// modal owner, which holds the stop. The abnormal boundary does not end the
/// pass, because Tao keeps an Exit set under `Show` and the modal could no
/// longer schedule its Close retries. After `Show` returns, the boundary claims it.
#[test]
fn a_presenting_modal_holds_an_abnormal_stop_without_ending_the_pass() {
    let (sender, receiver) = release_channel();
    let release = ProfileReleaseWait::with_bounds(
        Some(receiver),
        test_binding(),
        Some(alive_process_handle()),
        ReleaseSite::Host,
        Duration::from_hours(1),
        Duration::from_hours(1),
    );
    sender
        .send(abnormal_receipt())
        .expect("native fault receipt");
    let mut pass = 0;
    release.abnormal_stop.run_passes(|| {
        pass += 1;
        if pass == 1 {
            let held = Cell::new(false);
            assert!(release.poll_host_receipts_with(true, || held.set(true)));
            assert!(held.get(), "the stop reaches the modal owner");
            assert!(
                !release.abnormal_stop.returning(),
                "no Exit is set under Show"
            );
            // The loop's ordinary exit decision, with real custody and barrier
            // state: an empty custody and a faulted barrier are exit-ready.
            let managed_ready = crate::webview2::managed_windows::ManagedCustody::<u32>::default()
                .exit_ready(true, release.exit_ready());
            assert!(managed_ready);
            assert!(
                !crate::webview2::app_exit_ready(true, managed_ready),
                "no sticky Exit under Show"
            );
            assert!(crate::webview2::app_exit_ready(false, managed_ready));
            assert!(release.abnormal_stop_claims(false), "after Show returns");
        }
        0
    });
    assert_eq!(pass, 2, "the boundary still runs its second pass");
}
