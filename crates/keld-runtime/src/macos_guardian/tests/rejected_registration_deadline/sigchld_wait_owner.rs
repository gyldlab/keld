//! Native OS witness for process-wide SIGCHLD dispositions and direct-child
//! kill authority. Every altered disposition runs in a fresh test process.
use std::io;
use std::os::unix::process::ExitStatusExt as _;
use std::process::Command;
use std::time::{Duration, Instant};

use nix::errno::Errno;
use nix::sys::signal::kill;
use nix::unistd::Pid;

use super::super::super::process_group::{
    kill_owned_unreaped_child, require_waitable_child_sigchld_disposition,
};

const CASE_ENV: &str = "KELD_TEST_GUARDIAN_SIGCHLD_CASE";
const IGNORED_ROLE: &str = "macos_guardian::tests::rejected_registration_deadline::sigchld_wait_owner::ignored_sigchld_auto_reaps_and_refuses_direct_kill";
const NOCLDWAIT_ROLE: &str = "macos_guardian::tests::rejected_registration_deadline::sigchld_wait_owner::nocldwait_auto_reaps_and_refuses_direct_kill";
const DEFAULT_ROLE: &str = "macos_guardian::tests::rejected_registration_deadline::sigchld_wait_owner::default_sigchld_allows_exact_child_kill_and_reap";

fn run_isolated(case: &str, role: &str, shell: &str) {
    let exe = std::env::current_exe().expect("current native Rust test executable");
    let output = Command::new("/bin/sh")
        .arg("-c")
        .arg(shell)
        .arg("keld-sigchld-native")
        .arg(exe)
        .arg(role)
        .env(CASE_ENV, case)
        .output()
        .expect("launch one isolated native signal-disposition test process");
    assert!(
        output.status.success(),
        "native SIGCHLD case {case} failed: status={}, stdout={}, stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("1 passed"),
        "isolated test role did not run: {}",
        String::from_utf8_lossy(&output.stdout)
    );
}

fn prove_auto_reap_and_denied_direct_signal() {
    let inspection = require_waitable_child_sigchld_disposition()
        .expect_err("auto-reaping SIGCHLD disposition cannot own a waitable Child");
    assert_eq!(inspection.kind(), io::ErrorKind::PermissionDenied);
    let mut child = Command::new("/usr/bin/true")
        .spawn()
        .expect("spawn harmless child under inherited auto-reap policy");
    // Darwin may return the original status to a wait that is already
    // pending when the child exits. Observe kernel disappearance first,
    // without consuming its status, to prove the PID was released.
    let pid = Pid::from_raw(i32::try_from(child.id()).expect("positive native child PID"));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match kill(pid, None) {
            Err(Errno::ESRCH) => break,
            Ok(()) if Instant::now() < deadline => std::thread::yield_now(),
            other => panic!("auto-reaped child failed to disappear before deadline: {other:?}"),
        }
    }
    let waited = child
        .wait()
        .expect_err("kernel must discard auto-reaped status");
    assert_eq!(waited.raw_os_error(), Some(nix::libc::ECHILD));
    let refusal = kill_owned_unreaped_child(&mut child)
        .expect_err("cannot send numeric PID SIGKILL after native auto-reap");
    assert_eq!(refusal.kind(), io::ErrorKind::PermissionDenied);
}

#[test]
fn ignored_sigchld_auto_reaps_and_refuses_direct_kill() {
    if std::env::var_os(CASE_ENV).as_deref() == Some(std::ffi::OsStr::new("ignored")) {
        // Darwin's P_NOCLDWAIT flag is set when SIG_IGN is explicitly
        // installed. The inherited ignored handler alone need not set it
        // in a fresh exec image, so install it in this isolated process.
        // SAFETY: only this subprocess's own SIGCHLD disposition changes.
        #[allow(unsafe_code)]
        unsafe {
            let mut action: nix::libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = nix::libc::SIG_IGN;
            assert_eq!(
                nix::libc::sigaction(nix::libc::SIGCHLD, &raw const action, std::ptr::null_mut()),
                0,
                "install SIGCHLD=SIG_IGN in isolated test process"
            );
        }
        prove_auto_reap_and_denied_direct_signal();
        return;
    }
    run_isolated(
        "ignored",
        IGNORED_ROLE,
        "trap '' CHLD; exec \"$1\" --exact \"$2\" --nocapture",
    );
}

#[test]
fn nocldwait_auto_reaps_and_refuses_direct_kill() {
    if std::env::var_os(CASE_ENV).as_deref() == Some(std::ffi::OsStr::new("nocldwait")) {
        // SAFETY: this subprocess runs only this one native test. It has no
        // other child or reader; setting its own SIGCHLD disposition cannot
        // alter the parent test harness.
        #[allow(unsafe_code)]
        unsafe {
            let mut action: nix::libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = nix::libc::SIG_DFL;
            action.sa_flags = nix::libc::SA_NOCLDWAIT;
            assert_eq!(
                nix::libc::sigaction(nix::libc::SIGCHLD, &raw const action, std::ptr::null_mut()),
                0,
                "set isolated SA_NOCLDWAIT"
            );
        }
        prove_auto_reap_and_denied_direct_signal();
        return;
    }
    run_isolated(
        "nocldwait",
        NOCLDWAIT_ROLE,
        "trap - CHLD; exec \"$1\" --exact \"$2\" --nocapture",
    );
}

#[test]
fn default_sigchld_allows_exact_child_kill_and_reap() {
    if std::env::var_os(CASE_ENV).as_deref() == Some(std::ffi::OsStr::new("default")) {
        require_waitable_child_sigchld_disposition()
            .expect("default SIGCHLD retains exact Child wait ownership");
        let mut child = Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .expect("own fresh native child");
        assert!(
            child
                .try_wait()
                .expect("inspect first exact Child")
                .is_none(),
            "positive control is a live unreaped Child"
        );
        kill_owned_unreaped_child(&mut child).expect("kill exactly owned live Child");
        let status = child.wait().expect("reap exactly owned Child");
        assert_eq!(status.signal(), Some(nix::libc::SIGKILL));
        return;
    }
    run_isolated(
        "default",
        DEFAULT_ROLE,
        "trap - CHLD; exec \"$1\" --exact \"$2\" --nocapture",
    );
}
