//! An externally reaped Child no longer grants numeric PID signal authority.
use std::process::Command;

use crate::RuntimeError;

use super::super::super::process_group::{
    kill_owned_unreaped_child, reap_pending_guardian, trap_pending_guardian_kill_for_test,
};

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
    let _kill_trap = trap_pending_guardian_kill_for_test();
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
fn earlier_try_wait_none_does_not_authorize_kill_after_independent_reap() {
    let mut child = Command::new("/bin/sleep")
        .arg("30")
        .spawn()
        .expect("own original live child");
    assert!(
        child.try_wait().expect("initial live inspection").is_none(),
        "the original Child must execute at the first inspection"
    );
    let pid = nix::unistd::Pid::from_raw(i32::try_from(child.id()).expect("positive Child PID"));
    nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGKILL)
        .expect("terminate only the exact test-owned Child");
    let reaped = nix::sys::wait::waitpid(pid, None)
        .expect("another OS waiter reaps the original Child after try_wait(None)");
    assert_eq!(
        reaped,
        nix::sys::wait::WaitStatus::Signaled(pid, nix::sys::signal::Signal::SIGKILL, false)
    );
    // The earlier Ok(None) does not pin an OS PID. The guard's fresh
    // try_wait must fail ECHILD before it reaches numeric Child::kill.
    let error = kill_owned_unreaped_child(&mut child)
        .expect_err("an externally reaped Child has lost numeric signal authority");
    assert_eq!(error.raw_os_error(), Some(nix::libc::ECHILD));
}
