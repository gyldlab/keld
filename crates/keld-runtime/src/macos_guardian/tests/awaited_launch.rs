//! A real Guardian that starts before its Host has chosen what to launch.
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::super::{
    GUARDIAN_SHUTDOWN_DEADLINE, GuardianBootstrap, run_guarded_primary_awaiting_launch,
};

const ROLE_ENV: &str = "KELD_TEST_AWAITED_LAUNCH_WITNESS";
const ROLE_TEST: &str = "macos_guardian::tests::awaited_launch::awaiting_guardian_role";

#[test]
fn awaiting_guardian_role() {
    let Some(witness) = std::env::var_os(ROLE_ENV).map(PathBuf::from) else {
        return;
    };
    // The fixed shell launcher kept the real acknowledgment pipe on fd 3.
    let ack = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/fd/3")
        .expect("original acknowledgment writer");
    let _ = run_guarded_primary_awaiting_launch(
        io::stdin().lock(),
        move |launch| {
            std::fs::write(witness.join("launch"), launch.join("|")).expect("launch witness");
            Ok(move |_link: &str| {
                let mut command = Command::new("/bin/sh");
                command
                    .args(["-c", "printf x > \"$0\"; exec sleep 60"])
                    .arg(witness.join("child"));
                Ok(command)
            })
        },
        ack,
    );
}

fn waiting_guardian(witness: &Path) -> GuardianBootstrap {
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "exec 3>&1; exec 1>&2; exec \"$@\"", "test-proxy"])
        .arg(std::env::current_exe().expect("test process"))
        .args(["--exact", ROLE_TEST, "--nocapture"])
        .env(ROLE_ENV, witness)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    GuardianBootstrap::spawn_awaiting_launch(command).expect("real waiting Guardian")
}

fn registration_deadline() -> Instant {
    Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE
}

fn assert_started_nothing(witness: &Path) {
    let left: Vec<_> = std::fs::read_dir(witness).expect("witness").collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn guardian_starts_exactly_the_launch_that_was_chosen_later() {
    let witness = tempfile::tempdir().expect("witness");
    let mut pending = waiting_guardian(witness.path());
    pending.set_launch(vec!["a b".to_owned(), String::new(), "c".to_owned()]);
    let mut primary = pending
        .register_guarded_primary_until(registration_deadline())
        .expect("registered Guardian");
    let child = witness.path().join("child");
    let deadline = registration_deadline();
    while !child.exists() {
        primary.poll_fatal().expect("live Guardian");
        assert!(Instant::now() < deadline, "the chosen launch never started");
        #[allow(
            clippy::disallowed_methods,
            reason = "bounded poll: every pass checks an explicit deadline"
        )]
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        std::fs::read_to_string(witness.path().join("launch")).expect("launch witness"),
        "a b||c"
    );
    assert!(primary.shutdown().expect("orderly shutdown").success());
    assert!(primary.group_pid().is_none(), "the child's group is gone");
}

#[test]
fn registration_without_a_chosen_launch_refuses_and_starts_nothing() {
    let witness = tempfile::tempdir().expect("witness");
    let error = waiting_guardian(witness.path())
        .register_guarded_primary_until(registration_deadline())
        .map(drop)
        .expect_err("nothing was chosen");
    assert!(
        error.to_string().contains("no launch was chosen"),
        "{error}"
    );
    assert_started_nothing(witness.path());
}

#[test]
fn waiting_guardian_ends_by_itself_when_its_host_is_gone() {
    let witness = tempfile::tempdir().expect("witness");
    let mut pending = waiting_guardian(witness.path());
    // Without its child the bootstrap only closes what a dead Host would.
    let mut guardian = pending.child.take().expect("retained Guardian");
    drop(pending);
    let deadline = registration_deadline();
    while guardian.try_wait().expect("Guardian status").is_none() {
        assert!(Instant::now() < deadline, "it outlived its Host");
        #[allow(
            clippy::disallowed_methods,
            reason = "bounded poll: every pass checks an explicit deadline"
        )]
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_started_nothing(witness.path());
}
