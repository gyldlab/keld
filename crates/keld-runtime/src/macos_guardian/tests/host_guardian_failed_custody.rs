//! `HostGuardian`'s legacy fatal owner must not discard a group birth witness
//! when the kernel denies a native signal. A native error is not group absence.
use std::os::unix::process::CommandExt as _;
use std::process::{Command, Stdio};
use std::time::Duration;
use std::time::Instant;

use nix::unistd::{Pid, getpgid, getpgrp};

use super::super::process_group::{
    custodian_holds_original_group_for_test, terminate_attested_group,
};
use super::super::{GUARDIAN_SHUTDOWN_DEADLINE, HostGuardian, RuntimeError};
use super::test_support::{NativeChildOwner, test_group_identity};

fn make_owned_group_and_guardian(
    guardian_program: &str,
) -> (
    NativeChildOwner,
    HostGuardian,
    super::super::process_group::GroupIdentity,
) {
    let group = NativeChildOwner::new(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("own isolated real group leader"),
    );
    let group_pid = group.id();
    let group_raw = i32::try_from(group_pid).expect("positive group PID fits c_int");
    assert_ne!(group_raw, getpgrp().as_raw());
    assert_eq!(
        getpgid(Some(Pid::from_raw(group_raw))).expect("real group leader exists"),
        Pid::from_raw(group_raw)
    );
    let original_birth = test_group_identity(group_pid);
    let mut child = Command::new("/bin/sh")
        .args(["-c", guardian_program])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("own initially live Guardian");
    let writer = child.stdin.take().expect("sole host liveness writer");
    let mut guardian = HostGuardian::from_registered_parts(child, writer, None, original_birth)
        .expect("register actual independent Guardian with genuine kernel birth");
    let altered_birth = guardian.alter_group_birth_for_test();
    (group, guardian, altered_birth)
}

fn assert_retained_after_native_failure(
    guardian: &HostGuardian,
    owned_group: &mut NativeChildOwner,
    original_enrollment: super::super::process_group::GroupIdentity,
) {
    assert_eq!(
        guardian.group_identity_for_test(),
        Some(original_enrollment),
        "failure must retain the exact original enrolled kernel birth"
    );
    assert_eq!(guardian.group_pid(), Some(original_enrollment.pid));
    assert!(
        owned_group
            .try_wait()
            .expect("observe still-owned native group")
            .is_none(),
        "wrong-birth enrollment must NOT authorize SIGKILL to an unrelated group"
    );
    let pid = Pid::from_raw(i32::try_from(owned_group.id()).expect("group pid fits"));
    assert_eq!(
        getpgid(Some(pid)).expect("native group leader must remain"),
        pid
    );
    // Owned Child Drop kills/waits only after these independent kernel facts.
}

fn kill_known_guardian(guardian: &mut HostGuardian) {
    guardian
        .kill_original_child_for_test()
        .expect("stop the exact original owned Guardian Child");
}

fn assert_fatal_has_native_cleanup_error(error: RuntimeError, expected_group: u32) {
    match error {
        RuntimeError::GuardianExited {
            group_pid,
            cleanup_error: Some(error),
            ..
        } => {
            assert_eq!(group_pid, expected_group);
            assert!(
                error
                    .to_string()
                    .contains("process-group leader PID was reused"),
                "must report the actual native group birth mismatch: {error}"
            );
        }
        other => {
            panic!("expected attributed fatal exit with native cleanup failure, got {other:?}")
        }
    }
}

#[test]
fn legacy_poll_fatal_retains_enrollment_after_refused_native_signal() {
    let (mut group, mut guardian, expected) =
        make_owned_group_and_guardian("read ignored || exit 17");
    kill_known_guardian(&mut guardian);
    let deadline = Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE;
    let error = loop {
        if let Err(error) = guardian.poll_fatal() {
            break error;
        }
        assert!(
            Instant::now() < deadline,
            "Guardian death observation deadline"
        );
        std::thread::yield_now();
    };
    assert_fatal_has_native_cleanup_error(error, expected.pid);
    assert_retained_after_native_failure(&guardian, &mut group, expected);
}

#[test]
fn legacy_wait_fatal_retains_enrollment_after_refused_native_signal() {
    let (mut group, mut guardian, expected) =
        make_owned_group_and_guardian("read ignored || exit 17");
    kill_known_guardian(&mut guardian);
    let error = guardian
        .wait_fatal()
        .expect_err("unexpected Guardian exit must be fatal and birth-checked");
    assert_fatal_has_native_cleanup_error(error, expected.pid);
    assert_retained_after_native_failure(&guardian, &mut group, expected);
}

#[test]
fn legacy_failed_child_inspection_retains_native_birth_for_safe_custody() {
    let (mut group, mut guardian, expected) =
        make_owned_group_and_guardian("read ignored || exit 0");
    let raw_guardian = i32::try_from(guardian.guardian_pid()).expect("positive guardian PID");
    kill_known_guardian(&mut guardian);
    // Independently consume the exact owned Guardian's OS status without
    // setting std::process::Child's cached status; poll_fatal must observe a
    // real ECHILD inspection error and route through fail_observation.
    let guardian_pid = rustix::process::Pid::from_raw(raw_guardian).expect("guardian PID nonzero");
    rustix::process::waitpid(Some(guardian_pid), rustix::process::WaitOptions::empty())
        .expect("reap exact test-owned Guardian externally")
        .expect("native Guardian exit status available");
    let error = guardian
        .poll_fatal()
        .expect_err("already externally reaped Guardian must fail process inspection");
    assert!(
        error.to_string().contains("process-handle inspection"),
        "preserve the original inspection failure: {error}"
    );
    assert!(
        error
            .to_string()
            .contains("process-group leader PID was reused"),
        "native group cleanup refusal remains independently visible: {error}"
    );
    assert_retained_after_native_failure(&guardian, &mut group, expected);
}

#[test]
fn legacy_clean_exit_cannot_miscount_failed_group_cleanup_as_shutdown() {
    let (mut group, mut guardian, expected) =
        make_owned_group_and_guardian("read ignored || exit 0");
    let error = guardian
        .shutdown()
        .expect_err("successful Guardian EOF still requires birth-attested group cleanup");
    assert!(
        error
            .to_string()
            .contains("process-group leader PID was reused"),
        "must expose native refusal, not a clean shutdown: {error}"
    );
    assert_retained_after_native_failure(&guardian, &mut group, expected);
    let again = guardian.shutdown();
    assert!(
        matches!(again, Err(RuntimeError::Lifecycle { ref source, .. })
            if source.kind() == std::io::ErrorKind::NotConnected),
        "a prior failed shutdown cannot turn into a clean reused terminal status: {again:?}"
    );
}

#[test]
fn legacy_shutdown_timeout_retains_failed_group_cleanup_witness() {
    let (mut group, mut guardian, expected) = make_owned_group_and_guardian("exec /bin/sleep 30");
    let error = guardian
        .shutdown_until(Instant::now())
        .expect_err("owned Guardian must hit immediate existing deadline");
    assert!(
        error.to_string().contains("shutdown deadline"),
        "original deadline must remain fatal: {error}"
    );
    assert!(
        error
            .to_string()
            .contains("process-group leader PID was reused"),
        "native cleanup failure must not be swallowed: {error}"
    );
    assert_retained_after_native_failure(&guardian, &mut group, expected);
}

#[test]
fn registered_guardian_refused_direct_kill_retains_original_child_after_owner_drop() {
    use rustix::process::{WaitId, WaitIdOptions};

    let mut group_command = Command::new("/bin/sleep");
    group_command
        .arg("30")
        .process_group(0)
        .stdin(Stdio::null());
    let group = NativeChildOwner::new(group_command.spawn().expect("isolated registered group"));
    let mut guardian_command = Command::new("/bin/sleep");
    guardian_command.arg("2").stdin(Stdio::piped());
    let mut child = guardian_command
        .spawn()
        .expect("real original Guardian Child");
    let guardian_pid = child.id();
    let writer = child.stdin.take().expect("sole host liveness writer");
    let mut owner =
        HostGuardian::from_registered_parts(child, writer, None, test_group_identity(group.id()))
            .expect("private registered owner with genuine group birth");
    let start = Instant::now();
    let error = owner.shutdown_until_with_signal(start, |_owned| {
        Err(std::io::Error::from_raw_os_error(nix::libc::EPERM))
    });
    assert!(
        error
            .as_ref()
            .is_err_and(|failure| failure.to_string().contains("shutdown deadline")),
        "native failed-direct-kill deadline remains a typed failure: {error:?}"
    );
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "failed direct Child kill must not cause a blocking Child.wait"
    );
    // Drop must retain the *same Child* somewhere in this Host process. The
    // original parent alone can reap it. A numerical PID grants no signal
    // authority to this independent read-only oracle.
    drop(owner);
    let original = rustix::process::Pid::from_raw(
        i32::try_from(guardian_pid).expect("owned native child PID fits"),
    )
    .expect("positive native child PID");
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let observation = rustix::process::waitid(
            WaitId::Pid(original),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        );
        if matches!(observation, Err(rustix::io::Errno::CHILD)) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "owner Drop must not abandon the original directly waitable Child: {observation:?}"
        );
        std::thread::yield_now();
    }
}

#[test]
fn registered_guardian_drop_retains_failed_original_group_birth_and_child() {
    let (mut group, mut guardian, original_birth) =
        make_owned_group_and_guardian("exec /bin/sleep 30");
    let guardian_pid = guardian.guardian_pid();
    let started = Instant::now();
    let error = guardian
        .shutdown_until_with_signal(started, |_owned| {
            Err(std::io::Error::from_raw_os_error(nix::libc::EPERM))
        })
        .expect_err("failed native direct kill must remain terminal");
    let report = error.to_string();
    assert!(report.contains("shutdown deadline"), "{report}");
    assert!(
        report.contains("process-group leader PID was reused"),
        "{report}"
    );
    assert!(report.contains("process kill"), "{report}");
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_retained_after_native_failure(&guardian, &mut group, original_birth);

    drop(guardian);
    assert!(
        custodian_holds_original_group_for_test(guardian_pid, original_birth),
        "Drop must move the original enrolled birth together with its Child"
    );
    assert!(
        group
            .try_wait()
            .expect("independent original group birth")
            .is_none(),
        "failed birth check must not signal the original group using a mismatched ticket"
    );
    // NativeChildOwner subsequently kills/reaps its test-owned original group.
    // The custodian can then release this immutable stale witness on ESRCH.
}

#[test]
fn rejected_proven_registration_keeps_child_and_failed_group_birth_together() {
    let mut command = Command::new("/bin/sleep");
    command.arg("30").process_group(0).stdin(Stdio::null());
    let mut group = NativeChildOwner::new(command.spawn().expect("original isolated Bun group"));
    let rejected_birth = test_group_identity(group.id()).altered_birth_for_test();

    let mut command = Command::new("/usr/bin/true");
    command.stdin(Stdio::piped());
    let mut guardian = command.spawn().expect("original native Guardian Child");
    let guardian_pid = guardian.id();
    let writer = guardian
        .stdin
        .take()
        .expect("sole original host liveness writer");
    let refused = HostGuardian::from_registered_parts(guardian, writer, None, rejected_birth)
        .expect_err("a mismatched original enrolled birth cannot be authorized");
    assert!(
        refused
            .to_string()
            .contains("registration identity changed"),
        "original registration error must remain visible: {refused}"
    );
    assert!(
        custodian_holds_original_group_for_test(guardian_pid, rejected_birth),
        "failed native group cleanup must retain exact original Child with its enrollment"
    );
    assert!(
        group
            .try_wait()
            .expect("observe real independent group")
            .is_none(),
        "tampered birth cannot signal the actual native group"
    );
}

#[test]
fn constructor_natural_exit_native_denial_retains_original_group_and_first_guardian_error() {
    use std::os::unix::process::ExitStatusExt as _;

    let mut group = NativeChildOwner::new(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("original independent enrolled native group"),
    );
    let original_birth = test_group_identity(group.id());
    let mut command = Command::new("/usr/bin/true");
    command.stdin(Stdio::piped());
    let mut child = command
        .spawn()
        .expect("actual naturally exiting Guardian Child");
    let writer = child
        .stdin
        .take()
        .expect("sole original Guardian liveness writer");
    assert!(
        child
            .wait()
            .expect("reap exactly original native Guardian")
            .success(),
        "Guardian truly exits naturally before constructor's process inspection"
    );

    let original_started = Instant::now();
    let error = HostGuardian::from_registered_parts_with_terminal_signal_for_test(
        child,
        writer,
        None,
        original_birth,
        |group_identity| {
            assert_eq!(group_identity, original_birth);
            // Exercise the real macOS birth-attested signal refusal. Alter
            // only the temporary *signal attempt*, never the enrolled birth
            // that constructor Drop must retain for later safe cleanup.
            let denied = terminate_attested_group(group_identity.altered_birth_for_test())
                .expect_err("native kernel birth mismatch forbids group SIGKILL");
            assert!(
                denied
                    .to_string()
                    .contains("process-group leader PID was reused"),
                "native birth check must fail closed: {denied}"
            );
            assert!(
                group
                    .try_wait()
                    .expect("denied signal cannot terminate native group")
                    .is_none(),
                "refused native signal must not have killed the registered group"
            );
            Err(denied)
        },
    )
    .expect_err("naturally exited Guardian must preserve fatal original error");

    match error {
        RuntimeError::GuardianExited {
            group_pid,
            exit_code: Some(0),
            cleanup_error: Some(source),
        } => {
            assert_eq!(group_pid, original_birth.pid);
            assert!(
                source
                    .to_string()
                    .contains("process-group leader PID was reused"),
                "constructor's native refusal must be present alongside first GuardianExited: {source}"
            );
        }
        other => {
            panic!("first typed error must remain GuardianExited after cleanup refusal: {other:?}")
        }
    }
    assert!(
        original_started.elapsed() < GUARDIAN_SHUTDOWN_DEADLINE,
        "the constructor must not restart or extend the original five-second shutdown clock"
    );

    // Only the original enrolled GroupIdentity in the retained owner can
    // authorize this later SIGKILL; the test never signals by sampled PID.
    let deadline = Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE;
    let final_status = loop {
        match group.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::yield_now(),
            other => {
                panic!("constructor dropped failed enrollment without native cleanup: {other:?}")
            }
        }
    };
    assert_eq!(
        final_status.signal(),
        Some(9),
        "original registration's retained birth must authorize custodian SIGKILL"
    );
    // The test controller owns this group's Child and has reaped it.
    // Constructor retention is separately falsified by the required SIGKILL.
}
