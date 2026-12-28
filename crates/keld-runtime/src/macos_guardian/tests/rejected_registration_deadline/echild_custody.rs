//! An externally reaped Child no longer grants numeric PID signal authority,
//! and a refused kill never turns the bounded cleanup into an endless wait.
use std::process::Command;
use std::time::{Duration, Instant};

use crate::RuntimeError;

use super::super::super::GUARDIAN_SHUTDOWN_DEADLINE;
use super::super::super::process_group::{
    reap_pending_guardian, refuse_guardian_kill_for_test, trap_guardian_kill_for_test,
};
use super::super::test_support::NativeChildOwner;

#[test]
fn externally_reaped_pending_guardian_never_signals_stale_pid() {
    let mut child = Command::new("/usr/bin/true")
        .spawn()
        .expect("spawn exactly owned harmless Guardian stand-in");
    let raw_pid = i32::try_from(child.id()).expect("positive child PID");
    let pid = rustix::process::Pid::from_raw(raw_pid).expect("nonzero child PID");
    let waited = rustix::process::waitpid(Some(pid), rustix::process::WaitOptions::empty())
        .expect("externally reap exactly owned Child")
        .expect("owned Child produced an exit status");
    assert!(waited.1.exited(), "reap saw original child termination");

    let inspection = child
        .try_wait()
        .expect_err("Child has no cached exit status after external waitpid");
    assert_eq!(inspection.raw_os_error(), Some(nix::libc::ECHILD));

    // A regression must fail before sending SIGKILL to a numeric PID whose
    // kernel owner may have changed. The trap is local to this test thread.
    let _kill_trap = trap_guardian_kill_for_test();
    let error = reap_pending_guardian(&mut child).expect_err("ECHILD fails closed");
    match error {
        RuntimeError::Lifecycle { phase, source } => {
            assert_eq!(
                phase,
                "macOS guardian rejected-registration process inspection"
            );
            assert_eq!(source.raw_os_error(), Some(nix::libc::ECHILD));
        }
        other => panic!("unexpected failure after ECHILD: {other}"),
    }
}

#[test]
fn refused_pending_guardian_kill_returns_at_the_deadline_with_the_live_child() {
    // The child outlives the cleanup deadline by far, so a wait after the
    // refused kill shows as elapsed time instead of hanging the test.
    let mut child = NativeChildOwner::new(
        Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .expect("own unresponsive Guardian stand-in"),
    );
    let started = Instant::now();
    let error = {
        let _refused = refuse_guardian_kill_for_test();
        reap_pending_guardian(&mut child).expect_err("a refused kill stays fatal")
    };
    assert!(
        started.elapsed() < GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_secs(5),
        "cleanup waited for a Guardian that was never killed"
    );
    let report = error.to_string();
    assert!(report.contains("cleanup deadline"), "{report}");
    assert!(
        report.contains("rejected-registration process kill"),
        "{report}"
    );
    assert!(
        child.try_wait().expect("inspect the owned Child").is_none(),
        "the caller must still hold the exact live Child"
    );
}
