//! Test-only rejected-bootstrap watchdog must not adopt a recycled PID.
use std::io::{self, Read as _, Write as _};
use std::os::fd::AsFd as _;
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use nix::fcntl::{FcntlArg, OFlag, fcntl};
use nix::unistd::{Pid, getpgid, getpgrp};

use super::super::super::RuntimeError;
use super::super::super::process_group::observe_group_identity;
use super::super::super::process_group::reap_pending_guardian;
use super::super::test_support::{NativeChildOwner, long_running_command};
use super::GUARDIAN_SHUTDOWN_DEADLINE;
use super::rescue_wedged_guardian;

struct OwnedNativeGuardian(Child);

impl OwnedNativeGuardian {
    fn spawn() -> Self {
        let child = Command::new("/bin/cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .expect("spawn isolated, test-owned native Guardian stand-in");
        Self(child)
    }
}

impl Drop for OwnedNativeGuardian {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}

fn fresh_native_echo(child: &mut Child) {
    try_fresh_native_echo_until(child, Instant::now() + Duration::from_secs(2))
        .expect("real native child must answer a fresh bounded challenge");
}

// A fresh response from a real native process distinguishes an executing
// original Child from an unreaped zombie. External-custodian tests supply
// their inherited Host-death deadline; this probe never renews that budget.
pub(super) fn try_fresh_native_echo_until(child: &mut Child, deadline: Instant) -> io::Result<()> {
    let stdin = child.stdin.as_mut().ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotConnected, "live sentinel stdin missing")
    })?;
    let stdin_flags = fcntl(stdin.as_fd(), FcntlArg::F_GETFL).map_err(io::Error::other)?;
    fcntl(
        stdin.as_fd(),
        FcntlArg::F_SETFL(OFlag::from_bits_truncate(stdin_flags) | OFlag::O_NONBLOCK),
    )
    .map_err(io::Error::other)?;
    let challenge = b"still-alive\n";
    let mut written = 0;
    while written < challenge.len() {
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "native challenge write deadline",
            ));
        }
        match stdin.write(&challenge[written..]) {
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "native challenge writer closed",
                ));
            }
            Ok(count) => written += count,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                ) =>
            {
                std::thread::yield_now();
            }
            Err(error) => return Err(error),
        }
    }
    let stdout = child.stdout.as_mut().ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotConnected, "live sentinel stdout missing")
    })?;
    let flags = fcntl(stdout.as_fd(), FcntlArg::F_GETFL).map_err(io::Error::other)?;
    fcntl(
        stdout.as_fd(),
        FcntlArg::F_SETFL(OFlag::from_bits_truncate(flags) | OFlag::O_NONBLOCK),
    )
    .map_err(io::Error::other)?;
    let mut response = [0_u8; 12];
    let mut read = 0;
    while read < response.len() {
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "native challenge reply deadline",
            ));
        }
        match stdout.read(&mut response[read..]) {
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "native challenge reader closed",
                ));
            }
            Ok(n) => read += n,
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                ) =>
            {
                std::thread::yield_now();
            }
            Err(error) => return Err(error),
        }
    }
    // A fully buffered response read after expiration cannot retroactively
    // prove activity inside the original Host-death observation window.
    if Instant::now() >= deadline {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "native challenge completed after original deadline",
        ));
    }
    if &response == challenge {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "wrong native challenge reply",
        ))
    }
}

#[test]
fn stale_watchdog_guardian_birth_cannot_kill_a_live_native_outsider() {
    let mut outsider = OwnedNativeGuardian::spawn();
    let raw = i32::try_from(outsider.0.id()).expect("valid owned PID");
    assert_ne!(Pid::from_raw(raw), getpgrp());
    assert_eq!(getpgid(Some(Pid::from_raw(raw))), Ok(Pid::from_raw(raw)));
    let wrong_birth = observe_group_identity(outsider.0.id())
        .expect("observe test-owned outsider's true birth")
        .altered_birth_for_test();
    let error = rescue_wedged_guardian(wrong_birth)
        .expect_err("watchdog may not adopt another live Guardian's PID");
    assert!(
        error.contains("identity changed"),
        "wrong kernel birth must fail closed: {error}"
    );
    fresh_native_echo(&mut outsider.0);
}

#[test]
fn watchdog_can_retire_only_its_attested_original_native_group() {
    let mut original = OwnedNativeGuardian::spawn();
    let birth = observe_group_identity(original.0.id())
        .expect("retain native original Guardian birth before ownership transfer");
    rescue_wedged_guardian(birth).expect("original birth authorizes cleanup");
    let status = original.0.wait().expect("reap exactly owned native group");
    assert_eq!(
        status.signal(),
        Some(9),
        "attested watchdog rescue must terminate its original native group"
    );
}

// Unlike Child::try_wait, this waitid WNOWAIT probe cannot itself reap the
// original Child. ECHILD proves the product has already consumed its wait.
#[allow(unsafe_code)] // test-only, nonreaping observation of a retained Child
fn product_has_reaped_original_child(guardian: &NativeChildOwner) -> std::io::Result<bool> {
    // SAFETY: siginfo_t is output storage, and the exact Child stays owned.
    let mut info = unsafe { std::mem::zeroed::<nix::libc::siginfo_t>() };
    // SAFETY: WNOWAIT makes this a nonconsuming probe; P_PID uses the retained
    // Child handle, not a sampled PID/PGID, and grants no signaling authority.
    let result = unsafe {
        nix::libc::waitid(
            nix::libc::P_PID,
            guardian.id() as nix::libc::id_t,
            &raw mut info,
            nix::libc::WEXITED | nix::libc::WNOHANG | nix::libc::WNOWAIT,
        )
    };
    if result == 0 {
        return Ok(false);
    }
    let error = std::io::Error::last_os_error();
    if error.raw_os_error() == Some(nix::libc::ECHILD) {
        Ok(true)
    } else {
        Err(error)
    }
}

// A borrowed Child retains its single original wait owner while shipping
// rejected-registration cleanup kills and reaps a wedged native Guardian.
#[test]
fn rejected_registration_borrowed_native_child_is_killed_and_reaped_before_return() {
    let mut command = long_running_command();
    command.process_group(0);
    let mut guardian = NativeChildOwner::new(
        command
            .spawn()
            .expect("start actual uncooperative test-owned Guardian group"),
    );
    let birth = observe_group_identity(guardian.id())
        .expect("retain original isolated Guardian group birth before cleanup");
    assert!(
        guardian
            .try_wait()
            .expect("inspect originally owned live Guardian")
            .is_none(),
        "real native Guardian must remain live before rejected cleanup"
    );

    // This product operation retains borrowed Child custody for five seconds.
    // The extra two seconds are only the existing harness observation budget.
    let started = Instant::now();
    let outcome = reap_pending_guardian(&mut guardian);
    let elapsed = started.elapsed();
    // Read-only original-parent wait proof BEFORE any test-side reap. A zombie
    // from product kill-without-wait must remain waitable and fail this oracle.
    let product_reaped = product_has_reaped_original_child(&guardian);
    let original_birth_still_visible = observe_group_identity(birth.pid).ok() == Some(birth);
    let product_status = if matches!(&product_reaped, Ok(true)) {
        guardian.try_wait()
    } else {
        Ok(None)
    };

    // The test owner must clean up the exact same Child even on a RED mutant.
    // Never authorize a signal using a newly observed numeric PID or PGID.
    if !matches!(&product_status, Ok(Some(_))) {
        let _ = guardian.kill();
        let _ = guardian.wait();
    }
    assert!(
        product_reaped.expect("nonreaping waitid of retained original Child"),
        "shipping cleanup returned without reaping the retained original Child"
    );
    assert!(
        matches!(
            &outcome,
            Err(RuntimeError::Lifecycle {
                phase: "macOS guardian rejected-registration cleanup deadline",
                source,
            }) if source.kind() == std::io::ErrorKind::TimedOut
        ),
        "native cleanup must retain the original typed deadline: {outcome:?}"
    );
    assert!(
        elapsed >= GUARDIAN_SHUTDOWN_DEADLINE
            && elapsed <= GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_secs(2),
        "native cleanup exceeded the original five-second plus two-second observation: {elapsed:?}"
    );
    let native_exit = product_status
        .expect("inspect product-retired original Guardian")
        .and_then(|status| status.signal());
    assert_eq!(
        native_exit,
        Some(9),
        "shipping cleanup must SIGKILL and reap its exactly owned native Guardian before returning"
    );
    assert!(
        !original_birth_still_visible,
        "shipping cleanup returned with the original kernel group leader still alive"
    );
}

mod owned_retirement_prototype {
    //! Native ownership proof for a possible Core-owned rejection disposition.
    //!
    //! This is deliberately a test-only API sketch. The shipping rejection API
    //! still returns `RuntimeError` and cannot transfer an unreaped `Child` to Core.
    //! No test in this file qualifies that shipping boundary as bounded on EPERM.

    use std::io;
    use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
    use std::process::{Child, ExitStatus};
    use std::time::Instant;

    use super::super::super::super::{RuntimeError, lifecycle_error};
    use super::super::super::test_support::{NativeChildOwner, long_running_command};
    use super::GUARDIAN_SHUTDOWN_DEADLINE;

    pub(super) enum OwnedDisposition {
        Reaped {
            status: ExitStatus,
            first: RuntimeError,
        },
        Pending(OwnedPending),
    }

    // One future Core owner must retain this exact Child and its typed original
    // error. Drop deliberately waits rather than silently abandoning a live Child;
    // after a permanent kill denial this may block forever. Core must arrange an
    // enduring custodian and an explicit late-retirement handshake before using
    // such an API in production.
    #[must_use = "transfer the original Child to a durable custodian or synchronously reap it"]
    pub(super) struct OwnedPending {
        child: Option<Child>,
        pub(super) first: RuntimeError,
        pub(super) kill_error: RuntimeError,
    }

    impl OwnedPending {
        pub(super) fn transfer_child(&mut self) -> Child {
            self.child
                .take()
                .expect("exact original Child is still owned")
        }
    }

    impl Drop for OwnedPending {
        fn drop(&mut self) {
            if let Some(mut child) = self.child.take() {
                if matches!(child.try_wait(), Ok(None)) {
                    let _ = child.kill();
                }
                // Bounded Drop is impossible under permanent EPERM. Here the
                // destructor must never detach the last original-parent waiter.
                let _ = child.wait();
            }
        }
    }

    // This proof uses a native Child, with the denial seam injected explicitly.
    // It demonstrates the API's ownership obligation but does NOT prove Darwin
    // itself returned EPERM to a shipping Child::kill invocation.
    pub(super) fn attempt_owned_rejection(
        mut child: Child,
        first: RuntimeError,
        deadline: Instant,
        kill: impl FnOnce(&mut Child) -> io::Result<()>,
    ) -> OwnedDisposition {
        loop {
            match child.try_wait() {
                Ok(Some(status)) => return OwnedDisposition::Reaped { status, first },
                Ok(None) if Instant::now() < deadline => std::thread::yield_now(),
                Ok(None) | Err(_) => {
                    let kill_error = match kill(&mut child) {
                        Ok(()) => lifecycle_error(
                            "macOS guardian rejected-registration pending native reap",
                            io::Error::new(
                                io::ErrorKind::WouldBlock,
                                "original child still needs parent wait",
                            ),
                        ),
                        Err(source) => lifecycle_error(
                            "macOS guardian rejected-registration process kill",
                            source,
                        ),
                    };
                    // Neither a failed kill nor a successful signal is proof that
                    // wait() completed. The owned Child remains in the disposition.
                    return OwnedDisposition::Pending(OwnedPending {
                        child: Some(child),
                        first,
                        kill_error,
                    });
                }
            }
        }
    }

    #[test]
    fn native_denied_kill_preserves_exact_original_parent_wait_authority() {
        let mut command = long_running_command();
        command.process_group(0);
        let mut owner =
            NativeChildOwner::new(command.spawn().expect("spawn original native child"));
        let original_id = owner.id();
        let first = lifecycle_error(
            "macOS guardian registration admission",
            io::Error::new(
                io::ErrorKind::TimedOut,
                "original registration deadline elapsed",
            ),
        );
        let began = Instant::now();
        let result = attempt_owned_rejection(
            owner.take(),
            first,
            began + GUARDIAN_SHUTDOWN_DEADLINE,
            |_child| Err(io::Error::from_raw_os_error(nix::libc::EPERM)),
        );
        let elapsed = began.elapsed();
        let mut pending = match result {
            OwnedDisposition::Reaped { status, first } => {
                panic!("denied native child cannot be marked reaped: {status}, first={first}")
            }
            OwnedDisposition::Pending(pending) => pending,
        };
        assert!(
            matches!(&pending.first, RuntimeError::Lifecycle {
                phase: "macOS guardian registration admission", source,
            } if source.kind() == io::ErrorKind::TimedOut),
            "first typed registration error must remain the primary error"
        );
        assert!(
            matches!(&pending.kill_error, RuntimeError::Lifecycle {
                phase: "macOS guardian rejected-registration process kill", source,
            } if source.raw_os_error() == Some(nix::libc::EPERM)),
            "simulated kernel denial must remain separately attributable"
        );
        assert!(
            elapsed >= GUARDIAN_SHUTDOWN_DEADLINE
                && elapsed <= GUARDIAN_SHUTDOWN_DEADLINE + std::time::Duration::from_secs(2),
            "owned return must preserve the original five-second budget: {elapsed:?}"
        );

        // The host test remains the original process parent. Moving the exact
        // Child into a new durable owner is an ownership transfer, not PID adoption.
        let mut exact_owner = NativeChildOwner::new(pending.transfer_child());
        assert_eq!(exact_owner.id(), original_id);
        assert!(
            exact_owner
                .try_wait()
                .expect("kernel liveness of original Child")
                .is_none(),
            "a denied kill must not be mistaken for a completed reap"
        );
        drop(pending);
        exact_owner
            .kill()
            .expect("clean up using retained original Child");
        let status = exact_owner
            .wait()
            .expect("original parent reaps original Child");
        assert_eq!(status.signal(), Some(9));
    }
}

// A separate native process exists before the Host launches. That process
// spawns, owns and ultimately waits its own Guardian Child. The Host is an
// independent subprocess: killing it cannot destroy the Guardian's wait owner.
// This test-only external custodian is not connected to #834's shipping spawn.
mod external_custodian;
