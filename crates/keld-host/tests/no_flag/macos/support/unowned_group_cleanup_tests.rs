//! Native falsifiers: an observed Bun/retired process-group number cannot
//! authorize shutdown after the original Child owner has been released.
use super::product::LiveCycle;
use std::io::BufReader;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[cfg(test)]
#[derive(Clone, Copy)]
enum UnownedDropCase {
    Live,
    Shipping,
    Recovery,
    LeaseTimeout,
}

#[cfg(test)]
fn native_unowned_group_drop_fails_closed(case: UnownedDropCase) {
    use crate::support::PROCESS_DEADLINE;
    use crate::support::control::wait_child_output;
    use crate::support::dev_cycle::ShippingDevCycle;
    use crate::support::process::ProcessExitObserver;
    use crate::support::recovery_cycle::RecoveryCycle;
    use std::os::unix::process::CommandExt as _;
    use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
    use std::thread;
    use std::time::{Duration, Instant};

    // The outsider group is disposable and was spawned/owned by this very
    // test. The cleanup actor below receives only its numeric group number;
    // it never receives the original outsider Child or owner-issued birth.
    let mut outsider = Command::new("/bin/sleep")
        .arg("60")
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("launch original independent native group");
    let attempt = catch_unwind(AssertUnwindSafe(|| {
        let mut witness = ProcessExitObserver::try_arm(outsider.id())
            .expect("native kernel witness registered before drop");
        assert!(
            witness
                .try_poll_exit()
                .expect("original live receipt")
                .is_none()
        );
        let (reader, writer) = UnixStream::pair().expect("private test-only control");
        match case {
            UnownedDropCase::Live | UnownedDropCase::LeaseTimeout => {
                let mut cycle = LiveCycle {
                    host: None,
                    dev_lease_writer: None,
                    host_pid: 0,
                    guardian_pid: 0,
                    bun_pid: outsider.id(),
                    descendant_pid: 0,
                    session_dir: PathBuf::new(),
                    control_reader: BufReader::new(reader),
                    control_writer: writer,
                    beacon: None,
                    presentation: None,
                    group_gone: false,
                };
                if matches!(case, UnownedDropCase::LeaseTimeout) {
                    // Exercise the ACTUAL timeout transaction used by the
                    // product selector, not just its cleanup subroutine.
                    // The private socket writer has no reader consuming 1MiB.
                    let (mut blocked_writer, _reader_held_open) =
                        UnixStream::pair().expect("private unread lease control");
                    let result = crate::dev_lifecycle::write_lease_for_cycle(
                        &mut cycle,
                        &mut blocked_writer,
                        Instant::now() + Duration::from_millis(300),
                    );
                    assert_eq!(
                        result
                            .expect_err("unread lease must enter failure cleanup")
                            .kind(),
                        std::io::ErrorKind::TimedOut,
                        "the real lease timeout branch must be selected"
                    );
                }
                drop(cycle);
            }
            UnownedDropCase::Shipping => {
                let root = tempfile::tempdir().expect("private native group test root");
                let listener = UnixListener::bind(root.path().join("shipping.sock"))
                    .expect("private native test listener");
                drop(ShippingDevCycle {
                    cli: None,
                    cli_pid: 0,
                    host_pid: 0,
                    guardian_pid: 0,
                    bun_pid: outsider.id(),
                    descendant_pid: 0,
                    session_dir: PathBuf::new(),
                    listener,
                    control_reader: BufReader::new(reader),
                    control_writer: writer,
                    group_gone: false,
                });
            }
            UnownedDropCase::Recovery => {
                let root = tempfile::tempdir().expect("private native group test root");
                let listener = UnixListener::bind(root.path().join("recovery.sock"))
                    .expect("private native test listener");
                drop((reader, writer));
                drop(RecoveryCycle {
                    host: None,
                    dev_lease_writer: None,
                    host_pid: 0,
                    listener,
                    window: Vec::new(),
                    current: None,
                    process_groups: vec![outsider.id()],
                });
            }
        }
        // An old raw-PGID fallback issues its signal synchronously inside
        // Drop; native NOTE_EXITSTATUS prevents a zombie/reused PID from
        // appearing to prove that the original group was not signaled.
        let deadline = Instant::now() + Duration::from_secs(1);
        let observed_exit = loop {
            match witness.try_poll_exit() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline => thread::yield_now(),
                Ok(None) => break None,
                Err(error) => panic!("native independent exit witness: {error}"),
            }
        };
        let still_live = outsider.try_wait().expect("exact original Child").is_none();
        (observed_exit, still_live)
    }));
    // Always rescue/reap the exact test-spawned original Child BEFORE failing
    // assertions, even when an old unsafe Drop killed it unexpectedly.
    let _ = outsider.kill();
    let _ = wait_child_output(outsider, PROCESS_DEADLINE);
    let (observed_exit, still_live) = match attempt {
        Ok(observation) => observation,
        Err(panic) => resume_unwind(panic),
    };
    assert!(
        observed_exit.is_none() && still_live,
        "an unowned sampled process group was signaled by fixture cleanup"
    );
}

#[cfg(test)]
#[test]
fn live_cycle_drop_refuses_reported_bun_group_authority() {
    native_unowned_group_drop_fails_closed(UnownedDropCase::Live);
}

#[cfg(test)]
#[test]
fn shipping_dev_cycle_drop_refuses_reported_bun_group_authority() {
    native_unowned_group_drop_fails_closed(UnownedDropCase::Shipping);
}

#[cfg(test)]
#[test]
fn recovery_cycle_drop_refuses_historical_group_authority() {
    native_unowned_group_drop_fails_closed(UnownedDropCase::Recovery);
}

#[cfg(test)]
#[test]
fn lease_timeout_cleanup_refuses_reported_bun_group_authority() {
    native_unowned_group_drop_fails_closed(UnownedDropCase::LeaseTimeout);
}
