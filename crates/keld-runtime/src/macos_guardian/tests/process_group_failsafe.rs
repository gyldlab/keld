// Group-leader disappearance does not establish group disappearance. An
// unrelated process in the same private group can outlive the original leader.
use std::io::Write as _;
use std::os::fd::AsFd as _;
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Instant;

use nix::errno::Errno;
use nix::fcntl::{FcntlArg, OFlag, fcntl};
use nix::sys::signal::kill;
use nix::unistd::Pid;

use super::super::GUARDIAN_SHUTDOWN_DEADLINE;
use super::super::process_group::{
    GroupIdentity, finish_group_termination, install_test_ambiguous_probe_receipt,
    observe_group_identity, reconcile_denied_signal_after_reap,
    reconcile_denied_signal_after_reap_for_test, terminate_attested_group,
    terminate_registered_group, validate_guardian_child_group,
};

mod cleanup_authority;
mod native_descendant;
use self::native_descendant::spawn_held_native_descendant;

// Test-owned direct Child identity ensures a failing negative oracle never
// leaves an unrelated native process alive after panic/unwind.
struct TestOwnedGroupChild(Child);

impl Drop for TestOwnedGroupChild {
    fn drop(&mut self) {
        // A test may have reaped its owned Child already. Never issue a late
        // numeric-PID kill after wait() could have released that identity.
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}

// A test worker may own the LAST native Child handle after an actual member
// SIGKILL. Dropping a raw JoinHandle detaches that last cleanup owner when the
// parent test panics between spawning the reaper and its explicit join. Always
// join on unwind, without allowing a second worker panic to replace the
// original one. This does not claim a hard bound if OS Child.wait is wedged.
struct JoinOwnedReaper<T> {
    owner: Option<thread::JoinHandle<T>>,
    abort_release: Option<std::sync::mpsc::Sender<()>>,
}

impl<T: Send + 'static> JoinOwnedReaper<T> {
    fn spawn(operation: impl FnOnce() -> T + Send + 'static) -> Self {
        Self {
            owner: Some(thread::spawn(operation)),
            abort_release: None,
        }
    }

    // This sender is a clone of the original production ambiguity receipt.
    // A normal join never sends it. Unwind uses it ONLY to release cleanup.
    fn spawn_with_abort_release(
        operation: impl FnOnce() -> T + Send + 'static,
        abort_release: std::sync::mpsc::Sender<()>,
    ) -> Self {
        Self {
            owner: Some(thread::spawn(operation)),
            abort_release: Some(abort_release),
        }
    }
}

impl<T> JoinOwnedReaper<T> {
    fn join(mut self) -> thread::Result<T> {
        self.abort_release.take(); // normal path cannot forge product receipt
        self.owner
            .take()
            .expect("exact owned reaper join handle")
            .join()
    }
}

impl<T> Drop for JoinOwnedReaper<T> {
    fn drop(&mut self) {
        if let Some(owner) = self.owner.take() {
            if let Some(abort_release) = self.abort_release.take() {
                let _ = abort_release.send(());
            }
            // An original panic must retain the last native Child owner until
            // cleanup. This is NOT a guarantee against kernel-stalled wait().
            let _ = owner.join();
        }
    }
}

// Darwin may finish reaping a group leader before an independently owned,
// SIGKILL-targeted same-group member has actually transitioned to zombie.
// Read only the state of the member retained by THIS exact Child owner. A
// leader's wait status alone never proves a zombie-only EPERM group.
// The /bin/ps direct Child can exit while another inherited stdout writer is
// still alive. Waiting for its Child exit therefore does NOT make the pipe read
// bounded. Use the same original monotonic cleanup clock for every byte read.
fn bounded_native_state_byte<R: std::io::Read + std::os::fd::AsFd>(
    reader: &mut R,
    deadline: Instant,
) -> Option<u8> {
    let raw =
        fcntl(reader.as_fd(), FcntlArg::F_GETFL).expect("inspect owned native observer pipe flags");
    fcntl(
        reader.as_fd(),
        FcntlArg::F_SETFL(OFlag::from_bits_truncate(raw) | OFlag::O_NONBLOCK),
    )
    .expect("make owned native observer pipe nonblocking");
    let mut first = [0_u8; 1];
    loop {
        assert!(
            Instant::now() < deadline,
            "native process-state pipe exceeded original cleanup deadline"
        );
        match reader.read(&mut first) {
            Ok(0) => return None,
            Ok(1) => {
                assert!(
                    Instant::now() < deadline,
                    "native state byte arrived after original cleanup deadline"
                );
                return Some(first[0]);
            }
            Ok(_) => unreachable!("one-byte native state read returned multiple bytes"),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                ) =>
            {
                thread::yield_now();
            }
            Err(error) => panic!(
                "native state pipe read failed with class {:?}",
                error.kind()
            ),
        }
    }
}

#[test]
fn silent_owned_native_state_pipe_cannot_block_past_its_monotonic_deadline() {
    use std::os::unix::net::UnixStream;
    use std::time::Duration;
    let (mut reader, silent_peer) = UnixStream::pair().expect("owned native Unix pipe pair");
    let deadline = Instant::now() + Duration::from_millis(70);
    let timed_out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        bounded_native_state_byte(&mut reader, deadline)
    }));
    drop(silent_peer);
    assert!(
        timed_out.is_err(),
        "a live byte-silent native writer cannot block the test observer"
    );
}

#[test]
fn native_state_pipe_receives_exact_first_byte() {
    use std::os::unix::net::UnixStream;
    let (mut reader, mut writer) = UnixStream::pair().expect("owned native Unix pipe pair");
    writer
        .write_all(b"Z")
        .expect("one owned process-state byte");
    assert_eq!(
        bounded_native_state_byte(&mut reader, Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE),
        Some(b'Z')
    );
}

fn native_member_is_zombie(member_pid: u32, deadline: Instant) -> bool {
    assert!(
        Instant::now() < deadline,
        "native state observation cannot start after the cleanup deadline"
    );
    // Keep the actual read-only /bin/ps Child owned and bounded by the SAME
    // monotonic shutdown clock. Command::output() would wait indefinitely if
    // this observer itself stalled before reaching a zombie-state result.
    let mut observer = TestOwnedGroupChild(
        Command::new("/bin/ps")
            .args(["-p", &member_pid.to_string(), "-o", "stat="])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("own read-only Darwin process-state observer"),
    );
    let status = loop {
        match observer.0.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => thread::yield_now(),
            Ok(None) => panic!("native process-state observer exceeded original cleanup deadline"),
            Err(error) => panic!(
                "native process-state observer inspection failed with class {:?}",
                error.kind()
            ),
        }
    };
    let first = bounded_native_state_byte(
        observer
            .0
            .stdout
            .as_mut()
            .expect("original read-only observer stdout"),
        deadline,
    );
    status.success() && first == Some(b'Z')
}

fn await_owned_native_zombie(member: &Child, deadline: Instant) {
    loop {
        if native_member_is_zombie(member.id(), deadline) {
            assert!(
                Instant::now() < deadline,
                "the native member reached zombie state only after the original cleanup bound"
            );
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the retained original member did not reach native zombie state within the cleanup bound"
        );
        thread::yield_now();
    }
}

#[test]
fn real_running_member_must_not_be_accepted_as_native_zombie() {
    let mut member = TestOwnedGroupChild(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("original test-owned live process"),
    );
    let deadline = Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE;
    assert!(
        !native_member_is_zombie(member.0.id(), deadline),
        "a genuine live original Child is not an unreaped zombie"
    );
    member
        .0
        .kill()
        .expect("terminate only the exactly owned Child");
    await_owned_native_zombie(&member.0, deadline);
    assert_eq!(
        member
            .0
            .wait()
            .expect("reap original Child after zombie proof")
            .signal(),
        Some(9)
    );
}

// Inject an original test panic *after* a worker has taken custody of a
// direct native Child. The parent must not finish unwinding while the owned
// worker is still waiting for its independent release or before Child reap.
#[test]
fn original_panic_joins_its_native_reaper_before_returning_to_test_runner() {
    use std::time::Duration;
    let owned = TestOwnedGroupChild(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("own exactly one native reaper child"),
    );
    let (armed_tx, armed_rx) = std::sync::mpsc::channel::<()>();
    let (begin_tx, begin_rx) = std::sync::mpsc::channel::<()>();
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    let (finished_tx, finished_rx) = std::sync::mpsc::channel::<()>();
    // A separate retained coordinator releases the worker in every case.
    // Even a failed mutation must not leave the Child worker stuck or orphaned.
    let coordinator = thread::spawn(move || {
        begin_rx
            .recv_timeout(GUARDIAN_SHUTDOWN_DEADLINE)
            .expect("panic was armed before external release");
        thread::sleep(Duration::from_millis(120));
        release_tx
            .send(())
            .expect("release exact owned Child worker");
    });
    let original = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _reaper = JoinOwnedReaper::spawn(move || {
            armed_tx.send(()).expect("worker owns original Child");
            release_rx
                .recv_timeout(GUARDIAN_SHUTDOWN_DEADLINE)
                .expect("retained coordinator releases owned native Child");
            let mut owned = owned;
            owned.0.kill().expect("kill only actual retained Child");
            assert_eq!(
                owned.0.wait().expect("reap original Child").signal(),
                Some(9)
            );
            finished_tx.send(()).expect("physical native Child reaped");
        });
        armed_rx
            .recv_timeout(GUARDIAN_SHUTDOWN_DEADLINE)
            .expect("exact native reaper owner entered");
        begin_tx.send(()).expect("release coordinator armed");
        panic!("injected original owner panic before explicit worker join");
    }));
    let finished_before_original_return = finished_rx.try_recv().is_ok();
    coordinator.join().expect("owned release coordinator joins");
    if !finished_before_original_return {
        finished_rx
            .recv_timeout(GUARDIAN_SHUTDOWN_DEADLINE)
            .expect("mutant still reaps its exact original Child before assertion");
    }
    let original = original.expect_err("injected panic must remain first failure");
    assert_eq!(
        original.downcast_ref::<&str>(),
        Some(&"injected original owner panic before explicit worker join")
    );
    assert!(
        finished_before_original_return,
        "an unwind dropped the final native reaper JoinHandle before the owned Child was reaped"
    );
}

#[test]
fn original_panic_releases_exact_native_reaper_without_forging_product_receipt() {
    use std::time::Duration;
    let owned = TestOwnedGroupChild(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("own original cancel-test native Child"),
    );
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let (reaped_tx, reaped_rx) = std::sync::mpsc::channel();
    let original = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _owner = JoinOwnedReaper::spawn_with_abort_release(
            move || {
                release_rx
                    .recv_timeout(Duration::from_millis(220))
                    .expect("original panic releases only the owned reaper");
                let mut owned = owned;
                owned
                    .0
                    .kill()
                    .expect("kill only directly owned native Child");
                assert_eq!(
                    owned.0.wait().expect("reap original native Child").signal(),
                    Some(9)
                );
                reaped_tx
                    .send(())
                    .expect("Child reaped before parent unwind");
            },
            release_tx,
        );
        panic!("original native reaper cancellation source panic");
    }));
    let original = original.expect_err("source failure must remain first panic");
    assert_eq!(
        original.downcast_ref::<&str>(),
        Some(&"original native reaper cancellation source panic")
    );
    assert_eq!(
        reaped_rx.try_recv(),
        Ok(()),
        "panic cleanup must release AND join the native Child owner before unwinding"
    );
}

#[test]
fn foreign_group_is_not_a_guardian_owned_direct_child() {
    let mut group = Command::new("/bin/sleep")
        .arg("30")
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn private, test-owned foreign group");
    let group_pid = group.id();
    let actual_parent = std::process::id();
    let own_child = validate_guardian_child_group(group_pid, actual_parent);
    let forged_parent = validate_guardian_child_group(group_pid, u32::MAX);
    // Reap the test-owned process before any assertion, including red cases.
    group.kill().expect("kill exact test-owned child");
    group.wait().expect("reap exact test-owned child");
    own_child.expect("kernel identifies this actual direct child");
    let error = forged_parent.expect_err("an unrelated Guardian must not own this group");
    assert!(error.to_string().contains("direct child"), "{error}");
}

#[test]
fn reaped_leader_does_not_mask_live_process_group_when_signal_is_denied() {
    let (mut rescue, group_pid, _descendant) = spawn_held_native_descendant();
    let birth = rescue
        .original_birth
        .expect("original leader birth is retained");
    let leader = &mut rescue
        .leader
        .as_mut()
        .expect("owned original group leader")
        .0;
    leader
        .stdin
        .as_mut()
        .expect("held shell exit gate")
        .write_all(b"E\n")
        .expect("release original shell");
    leader.stdin.take();
    let raw_group = i32::try_from(group_pid).expect("group ID fits signed PID");
    assert!(leader.wait().expect("reap shell group leader").success());

    // Real macOS group state refutes the old getpgid(leader) heuristic.
    let leader_gone = nix::unistd::getpgid(Some(Pid::from_raw(raw_group)));
    let group_probe = kill(Pid::from_raw(-raw_group), None);
    let outcome = finish_group_termination(Err(Errno::EPERM), || group_probe);
    // Retain original birth for rescue after the leader has been reaped.
    // The surrounding owner runs it on any earlier panic/unwind as well.
    let cleanup = terminate_attested_group(birth);
    assert_eq!(leader_gone, Err(Errno::ESRCH));
    assert_eq!(group_probe, Ok(()), "descendant still owns group");
    assert!(
        outcome.is_err(),
        "EPERM cannot be suppressed for a live group"
    );
    cleanup.expect("reap isolated test process group");
}

#[test]
fn denied_group_signal_is_only_ignorable_after_group_absence_proof() {
    assert!(finish_group_termination(Err(Errno::EPERM), || Err(Errno::ESRCH)).is_ok());
    assert!(finish_group_termination(Err(Errno::EPERM), || Err(Errno::EPERM)).is_err());
    assert!(finish_group_termination(Err(Errno::EPERM), || Ok(())).is_err());
    assert!(finish_group_termination(Err(Errno::EIO), || Err(Errno::ESRCH)).is_err());
}

// Regression for the Guardian's distinct signal-before-Child-reap cut.
// The synthetic EPERM is the exact prior signal-phase error; the independent
// kernel observations below are real Darwin process-group states. A separate
// test-owned parent retains the killed group member until the product probe
// witnesses ESRCH + EPERM, so removing the post-reap retry makes this RED.
#[test]
fn guardian_signal_eperm_reconciles_only_after_native_group_absence() {
    let mut leader = TestOwnedGroupChild(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("own original native group leader"),
    );
    let group = leader.0.id();
    let original = observe_group_identity(group).expect("attest original kernel birth");
    let raw = i32::try_from(group).expect("positive native group");
    let mut member = TestOwnedGroupChild(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(raw)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("own another real same-group process"),
    );
    assert_eq!(
        nix::unistd::getpgid(Some(Pid::from_raw(
            i32::try_from(member.0.id()).expect("member PID")
        ))),
        Ok(Pid::from_raw(raw)),
        "second Child must really be in the registered group"
    );
    let denied = || {
        super::super::lifecycle_error(
            "macOS guardian process-group signal",
            std::io::Error::from_raw_os_error(nix::libc::EPERM),
        )
    };
    assert!(
        reconcile_denied_signal_after_reap(
            original,
            denied(),
            std::time::Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE / 4,
        )
        .is_err(),
        "EPERM cannot be forgiven for an executing group"
    );
    assert!(
        leader.0.try_wait().expect("inspect live leader").is_none(),
        "read-only reconciliation must not kill a live outsider"
    );

    let shutdown_deadline = Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE;
    terminate_registered_group(group).expect("SIGKILL only the test-owned group");
    assert_eq!(
        leader.0.wait().expect("reap exact original Child").signal(),
        Some(9)
    );
    await_owned_native_zombie(&member.0, shutdown_deadline);
    assert_unreaped_native_member_remains_denied(original, raw, denied);

    let (observed_tx, observed_rx) = std::sync::mpsc::channel();
    let abort_release = observed_tx.clone();
    let _receipt = install_test_ambiguous_probe_receipt(group, observed_tx);
    let reaper = JoinOwnedReaper::spawn_with_abort_release(
        move || {
            observed_rx
                .recv_timeout(GUARDIAN_SHUTDOWN_DEADLINE)
                .expect("product observed actual EPERM zombie-group ambiguity");
            member.0.wait().expect("reap independent group member")
        },
        abort_release,
    );
    let resolved = reconcile_denied_signal_after_reap(
        original,
        denied(),
        std::time::Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE / 4,
    );
    assert_eq!(
        reaper
            .join()
            .expect("independent member-reap worker")
            .signal(),
        Some(9)
    );
    resolved.expect("only genuine post-reap ESRCH of leader and group can reconcile EPERM");
    assert_eq!(
        kill(Pid::from_raw(-raw), None),
        Err(Errno::ESRCH),
        "the native group was absent before any fixture rescue"
    );
    assert_other_native_failures_remain_denied(original);
}

// Keep one original native same-PGID member an unreaped zombie for the entire
// read-only retry budget. The negative oracle is independent of the later
// receipt-driven reaper, and detects an illegal early-Ok on ESRCH + EPERM.
fn assert_unreaped_native_member_remains_denied(
    original: GroupIdentity,
    raw: i32,
    denied: impl Fn() -> super::super::RuntimeError,
) {
    assert_eq!(
        nix::unistd::getpgid(Some(Pid::from_raw(raw))),
        Err(Errno::ESRCH)
    );
    assert_eq!(
        kill(Pid::from_raw(-raw), None),
        Err(Errno::EPERM),
        "the other parent's held zombie must still make the group ambiguous"
    );
    assert!(
        reconcile_denied_signal_after_reap(original, denied(), std::time::Instant::now()).is_err(),
        "reaping only the original leader cannot prove a whole group is gone"
    );
    // A zero-remaining-budget check alone cannot catch a false-positive
    // success in the FUTURE-deadline EPERM retry branch. Keep the separate
    // native member deliberately unreaped for an existing bounded interval:
    // even after the retry budget expires, an occupied zombie-only group
    // is not absence and must never authorize a successful CLEAR.
    assert!(
        reconcile_denied_signal_after_reap(
            original,
            denied(),
            std::time::Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE / 4,
        )
        .is_err(),
        "future-budget EPERM ambiguity cannot be reconciled before the other member is reaped"
    );
    assert_eq!(
        kill(Pid::from_raw(-raw), None),
        Err(Errno::EPERM),
        "the original same-group member must remain an unreaped native zombie"
    );
}

// This separate error-class oracle runs *after* the real two-member native
// group above has been proved absent. Replacing the EPERM-only classifier
// with unconditional success must fail both assertions.
fn assert_other_native_failures_remain_denied(original: GroupIdentity) {
    for (phase, errno) in [
        ("macOS guardian process-group signal", nix::libc::EIO),
        (
            "macOS guardian registered group identity changed",
            nix::libc::EPERM,
        ),
    ] {
        assert!(
            reconcile_denied_signal_after_reap(
                original,
                super::super::lifecycle_error(phase, std::io::Error::from_raw_os_error(errno)),
                std::time::Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE / 4
            )
            .is_err(),
            "unrelated native failure {phase} ({errno}) must not be reconciled"
        );
    }
}

// A later, genuine dual-ESRCH observation must not retroactively reconcile a
// signal-phase EPERM after the original revocation deadline has passed. The
// original group is truly absent, so this is not an ambiguous-zombie oracle.
#[test]
fn expired_post_reap_reconciliation_cannot_accept_late_native_absence() {
    let mut leader = TestOwnedGroupChild(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("own isolated native leader"),
    );
    let group_pid = leader.0.id();
    let original = observe_group_identity(group_pid).expect("pin original native leader birth");
    let raw = i32::try_from(group_pid).expect("positive group id");
    assert_ne!(Pid::from_raw(raw), nix::unistd::getpgrp());

    terminate_attested_group(original).expect("signal only original attested group");
    assert_eq!(
        leader
            .0
            .wait()
            .expect("reap original owned leader")
            .signal(),
        Some(9)
    );
    assert_eq!(
        nix::unistd::getpgid(Some(Pid::from_raw(raw))),
        Err(Errno::ESRCH)
    );
    assert_eq!(
        kill(Pid::from_raw(-raw), None),
        Err(Errno::ESRCH),
        "the kernel must confirm genuine original group absence before the call"
    );

    let signal_denied = || {
        super::super::lifecycle_error(
            "macOS guardian process-group signal",
            std::io::Error::from_raw_os_error(nix::libc::EPERM),
        )
    };
    let expired = std::time::Instant::now()
        .checked_sub(std::time::Duration::from_millis(1))
        .expect("clock represents a deadline already elapsed");
    let refusal = reconcile_denied_signal_after_reap(original, signal_denied(), expired)
        .expect_err("late group absence cannot extend the original revocation deadline");
    assert!(
        refusal.to_string().contains("process-group signal"),
        "keep the original denied-signal error on expired reconciliation: {refusal}"
    );
    let mut expired_probes = 0;
    reconcile_denied_signal_after_reap_for_test(
        original,
        signal_denied(),
        expired,
        std::time::Instant::now,
        |native_group| {
            expired_probes += 1;
            (
                nix::unistd::getpgid(Some(Pid::from_raw(native_group))),
                kill(Pid::from_raw(-native_group), None),
            )
        },
    )
    .expect_err("expired budget must deny BEFORE issuing the read-only probes");
    assert_eq!(
        expired_probes, 0,
        "already expired reconciliation must not observe after its original deadline"
    );

    // The kernel observations below are still real dual ESRCH. Only the
    // monotonic-clock cut is controlled: a valid pre-probe budget expires
    // before the result is considered. Removing ONLY the post-probe guard
    // must make this negative control RED even with the pre-check intact.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
    let before = deadline
        .checked_sub(std::time::Duration::from_millis(1))
        .expect("pre-observation instant");
    let after = deadline + std::time::Duration::from_millis(1);
    let mut clock_reads = 0;
    let mut kernel_probes = 0;
    reconcile_denied_signal_after_reap_for_test(
        original,
        signal_denied(),
        deadline,
        || {
            clock_reads += 1;
            if clock_reads == 1 { before } else { after }
        },
        |native_group| {
            kernel_probes += 1;
            let leader = nix::unistd::getpgid(Some(Pid::from_raw(native_group)));
            let group = kill(Pid::from_raw(-native_group), None);
            assert_eq!(leader, Err(Errno::ESRCH));
            assert_eq!(group, Err(Errno::ESRCH));
            (leader, group)
        },
    )
    .expect_err("dual ESRCH after deadline cannot retroactively forgive EPERM");
    assert_eq!(kernel_probes, 1, "real native probes must execute");
    assert_eq!(clock_reads, 2, "post-observation deadline must be checked");

    reconcile_denied_signal_after_reap(
        original,
        signal_denied(),
        std::time::Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE,
    )
    .expect("the same real absence is acceptable inside a fresh, unexpired budget");
}

#[test]
fn stale_group_birth_cannot_signal_a_live_unrelated_native_group() {
    let mut outsider = TestOwnedGroupChild(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("test owns real live group"),
    );
    let pid = outsider.0.id();
    let birth = observe_group_identity(pid).expect("kernel birth of test-owned group");
    let changed_birth = birth.altered_birth_for_test();
    let refusal = terminate_attested_group(changed_birth)
        .expect_err("a mismatched registered birth cannot authorize SIGKILL");
    let alive = outsider
        .0
        .try_wait()
        .expect("inspect exact live outsider")
        .is_none();
    // Product outcome is sampled BEFORE the test's rescue cleanup.
    terminate_attested_group(birth).expect("terminate actual attested native group");
    let status = outsider.0.wait().expect("reap exact test-owned outsider");
    assert!(
        refusal.to_string().contains("identity changed"),
        "missing native birth-mismatch denial: {refusal}"
    );
    assert!(
        alive,
        "forged birth identity killed an unrelated live group"
    );
    assert_eq!(status.signal(), Some(9));
}

#[test]
fn reaped_registered_group_leader_does_not_strand_live_descendant() {
    let (mut rescue, group, child) = spawn_held_native_descendant();
    let birth = rescue
        .original_birth
        .expect("original native group birth retained");
    let group_pid = Pid::from_raw(i32::try_from(group).expect("valid PGID"));
    assert_eq!(
        nix::unistd::getpgid(Some(child)),
        Ok(group_pid),
        "known live descendant is in original group"
    );
    // Now intentionally let the original leader exit and be reaped. Its
    // descendant stays in the enrolled group to exercise the actual fallback.
    let leader = &mut rescue.leader.as_mut().expect("owned native group leader").0;
    leader
        .stdin
        .as_mut()
        .expect("held exit gate")
        .write_all(b"E\n")
        .expect("release original shell leader");
    leader.stdin.take();
    assert!(leader.wait().expect("reap departed group leader").success());
    assert_eq!(
        nix::unistd::getpgid(Some(group_pid)),
        Err(Errno::ESRCH),
        "kernel no longer exposes original leader birth"
    );
    terminate_attested_group(birth)
        .expect("original registered group must still reap surviving descendants");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        if kill(child, None) == Err(Errno::ESRCH) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "host fallback stranded original same-group descendant after leader reap"
        );
        std::thread::yield_now();
    }
    // Product disappearance was proven before attested rescue and Child Drop.
}

#[test]
fn reaped_leader_with_temporarily_unreaped_dead_member_clears_without_false_host_fault() {
    let mut leader = TestOwnedGroupChild(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("test-owned original group leader"),
    );
    let group = leader.0.id();
    let original = observe_group_identity(group).expect("original kernel group birth");
    let group_raw = i32::try_from(group).expect("group fits positive PID");
    let mut member = TestOwnedGroupChild(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(group_raw)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("another test-owned member of the exact group"),
    );
    assert_eq!(
        nix::unistd::getpgid(Some(Pid::from_raw(
            i32::try_from(member.0.id()).expect("member PID")
        ))),
        Ok(Pid::from_raw(group_raw)),
        "the un-reaped member belongs to the enrolled group"
    );
    let shutdown_deadline = Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE;
    terminate_registered_group(group).expect("signal only the test-owned group");
    assert_eq!(
        leader.0.wait().expect("reap original leader").signal(),
        Some(9)
    );
    await_owned_native_zombie(&member.0, shutdown_deadline);
    assert_eq!(
        nix::unistd::getpgid(Some(Pid::from_raw(group_raw))),
        Err(Errno::ESRCH),
        "original leader birth is gone before host CLEAR"
    );
    assert_eq!(
        kill(Pid::from_raw(-group_raw), None),
        Err(Errno::EPERM),
        "Darwin must report a temporarily zombie-only group as ambiguous"
    );
    // A separate actual OS Child owner holds the killed group member until
    // the *shipping* fallback has observed its own first ESRCH + EPERM pair.
    // This exact receipt, rather than a sleep or scheduler hope, prevents a
    // mutant without the retry from accidentally passing after an early reap.
    let (observed_tx, observed_rx) = std::sync::mpsc::channel();
    let abort_release = observed_tx.clone();
    let _probe_receipt = install_test_ambiguous_probe_receipt(group, observed_tx);
    let reaper = JoinOwnedReaper::spawn_with_abort_release(
        move || {
            observed_rx
                .recv_timeout(GUARDIAN_SHUTDOWN_DEADLINE)
                .expect("host observed real ambiguous zombie-only group before reap");
            member.0.wait().expect("reap held killed group member")
        },
        abort_release,
    );
    let result = terminate_attested_group(original);
    assert_eq!(
        reaper.join().expect("group-member reaper joins").signal(),
        Some(9)
    );
    result.expect("originally enrolled group becomes provably absent after OS reap");
    assert_eq!(kill(Pid::from_raw(-group_raw), None), Err(Errno::ESRCH));
}

#[test]
fn reaped_leader_with_persistently_unreaped_member_must_not_claim_clear() {
    let mut leader = TestOwnedGroupChild(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("test-owned originally enrolled group leader"),
    );
    let group = leader.0.id();
    let original = observe_group_identity(group).expect("original group kernel birth");
    let raw = i32::try_from(group).expect("positive native group PID");
    let mut member = TestOwnedGroupChild(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(raw)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("test-owned second member"),
    );
    assert_eq!(
        nix::unistd::getpgid(Some(Pid::from_raw(
            i32::try_from(member.0.id()).expect("native member PID")
        ))),
        Ok(Pid::from_raw(raw))
    );
    let shutdown_deadline = Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE;
    terminate_registered_group(group).expect("signal original real group");
    assert_eq!(
        leader.0.wait().expect("reap original leader").signal(),
        Some(9)
    );
    await_owned_native_zombie(&member.0, shutdown_deadline);
    assert_eq!(
        nix::unistd::getpgid(Some(Pid::from_raw(raw))),
        Err(Errno::ESRCH)
    );
    assert_eq!(kill(Pid::from_raw(-raw), None), Err(Errno::EPERM));

    let error = terminate_attested_group(original)
        .expect_err("unreaped zombie-only group is not a proven-empty native group");
    assert!(
        error
            .to_string()
            .contains("registered group identity unavailable"),
        "permanent ambiguous group must remain a fatal owner-state fault: {error}"
    );
    assert_eq!(
        kill(Pid::from_raw(-raw), None),
        Err(Errno::EPERM),
        "the host did not signal or forget an unproven group"
    );
    assert_eq!(
        member
            .0
            .wait()
            .expect("reap final native group member")
            .signal(),
        Some(9)
    );
    assert_eq!(kill(Pid::from_raw(-raw), None), Err(Errno::ESRCH));
}
