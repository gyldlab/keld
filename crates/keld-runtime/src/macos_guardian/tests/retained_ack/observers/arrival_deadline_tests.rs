//! Actual native cut-time evidence for marker and whole-group observers.
//! An expired absolute phase may not be converted to a timely success by a
//! late available file or a completed, but post-deadline, kernel census.
use super::{assert_deadline_panic, group_gone_with_probe_hook, read_marker_with_hook};
use nix::errno::Errno;
use nix::sys::signal::kill;
use nix::unistd::{Pid, getpgid};
use std::os::unix::process::CommandExt as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

// Only this exact native Child is ever signaled, rather than an observed or
// event-reported PID/PGID. Stdin is not needed for a disposable /bin/sleep.
struct OwnedSleep(Child);

impl OwnedSleep {
    fn spawn(isolated_group: bool) -> Self {
        let mut command = Command::new("/bin/sleep");
        command
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if isolated_group {
            command.process_group(0);
        }
        Self(command.spawn().expect("own a real disposable native child"))
    }
}

impl Drop for OwnedSleep {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}

#[test]
fn observed_native_group_absence_cannot_complete_after_original_phase_deadline() {
    let mut owned = OwnedSleep::spawn(true);
    let group = i32::try_from(owned.0.id()).expect("original owned native leader pid_t");
    assert_ne!(Pid::from_raw(group), nix::unistd::getpgrp());
    assert_eq!(
        getpgid(Some(Pid::from_raw(group))),
        Ok(Pid::from_raw(group))
    );
    owned
        .0
        .kill()
        .expect("kill only the exact owned native Child");
    owned.0.wait().expect("reap exact original native leader");
    assert_eq!(kill(Pid::from_raw(-group), None), Err(Errno::ESRCH));

    let deadline = Instant::now() + Duration::from_millis(250);
    let mut receipt = None;
    let result = catch_unwind(AssertUnwindSafe(|| {
        group_gone_with_probe_hook(group, None, group, deadline, |absent| {
            receipt = Some((absent, Instant::now()));
            #[allow(
                clippy::disallowed_methods,
                reason = "test deliberately crosses the original deadline after a native observation"
            )]
            thread::sleep(deadline.saturating_duration_since(Instant::now()));
        });
    }));
    assert!(receipt.is_some_and(|(absent, at)| absent && at < deadline));
    assert_deadline_panic(
        result,
        "native group absence was not confirmed by original shutdown deadline",
    );
}

#[test]
fn real_native_marker_read_before_cutoff_cannot_return_after_original_deadline() {
    let original = OwnedSleep::spawn(false);
    let descendant = OwnedSleep::spawn(false);
    assert_ne!(original.0.id(), descendant.0.id());
    let root = tempfile::tempdir().expect("own private marker root");
    let marker = root.path().join("real-roles.pid");
    let expected = format!("{} {}\n", original.0.id(), descendant.0.id());
    std::fs::write(&marker, &expected).expect("write actual owned native Child IDs");

    let deadline = Instant::now() + Duration::from_millis(250);
    let mut receipt = None;
    let result = catch_unwind(AssertUnwindSafe(|| {
        read_marker_with_hook(&marker, deadline, |bytes| {
            receipt = Some((bytes == expected.as_str(), Instant::now()));
            #[allow(
                clippy::disallowed_methods,
                reason = "test deliberately crosses the original deadline after a native observation"
            )]
            thread::sleep(deadline.saturating_duration_since(Instant::now()));
        })
    }));
    assert!(receipt.is_some_and(|(complete, at)| complete && at < deadline));
    assert_deadline_panic(
        result,
        "Bun and descendant marker was accepted after original ACK deadline",
    );
}

#[test]
fn real_owned_native_marker_is_accepted_within_original_budget() {
    let original = OwnedSleep::spawn(false);
    let descendant = OwnedSleep::spawn(false);
    let root = tempfile::tempdir().expect("own valid native marker root");
    let marker = root.path().join("valid-roles.pid");
    std::fs::write(
        &marker,
        format!("{} {}\n", original.0.id(), descendant.0.id()),
    )
    .expect("write two actual owned Child IDs");
    let (leader, child) =
        read_marker_with_hook(&marker, Instant::now() + Duration::from_secs(1), |_| {});
    assert_eq!(leader, i32::try_from(original.0.id()).expect("pid_t"));
    assert_eq!(child, i32::try_from(descendant.0.id()).expect("pid_t"));
}

#[test]
fn real_reaped_native_group_can_be_confirmed_within_original_budget() {
    let mut owned = OwnedSleep::spawn(true);
    let group = i32::try_from(owned.0.id()).expect("real original group");
    owned.0.kill().expect("kill only exact owned Child");
    owned.0.wait().expect("reap only exact owned Child");
    group_gone_with_probe_hook(
        group,
        None,
        group,
        Instant::now() + Duration::from_secs(1),
        |_| {},
    );
}
