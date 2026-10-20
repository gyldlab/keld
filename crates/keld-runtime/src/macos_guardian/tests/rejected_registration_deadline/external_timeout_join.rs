//! Two-clock native oracle: original 5s+2s watchdog timeout occurs before
//! a separate bounded, post-timeout kernel-witness / cooperative-join phase.
//! The outer supervisor retains BOTH exact Child objects for every path.
use std::io::{self, Read as _, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::super::super::process_group::observe_group_identity;
use super::super::test_support::NativeChildOwner;
use super::{GUARDIAN_SHUTDOWN_DEADLINE, assert_guardian_cleanup_bounded_observing};

const SOCKET_ENV: &str = "KELD_TEST_REJECTED_JOIN_SOCKET";
const GUARDIAN_ENV: &str = "KELD_TEST_REJECTED_JOIN_GUARDIAN";
const ROLE: &str = "macos_guardian::tests::rejected_registration_deadline::external_timeout_join::native_owner_role";

struct OwnedNativePair {
    guardian: NativeChildOwner,
    helper: Option<NativeChildOwner>,
}

impl Drop for OwnedNativePair {
    fn drop(&mut self) {
        if let Some(helper) = self.helper.as_mut()
            && !matches!(helper.try_wait(), Ok(Some(_)))
        {
            let _ = helper.kill();
        }
        if !matches!(self.guardian.try_wait(), Ok(Some(_))) {
            let _ = self.guardian.kill();
        }
        if let Some(helper) = self.helper.as_mut() {
            let _ = helper.wait();
        }
        let _ = self.guardian.wait();
    }
}

#[test]
fn native_owner_role() {
    let Some(path) = std::env::var_os(SOCKET_ENV) else {
        return;
    };
    let guardian = std::env::var(GUARDIAN_ENV)
        .expect("supervisor owns the original native Guardian")
        .parse::<u32>()
        .expect("positive original Guardian PID");
    let birth = observe_group_identity(guardian).expect("attest original live Guardian birth");
    let mut peer = UnixStream::connect(path).expect("connect sole native release peer");
    let mut reporter = peer.try_clone().expect("receipt writer");
    reporter.write_all(b"ARMED\n").expect("arm child owner");
    let mut start = [0_u8; 1];
    peer.read_exact(&mut start)
        .expect("supervisor starts original clock");
    assert_eq!(start, [b'G']);
    let mut reader_receipt = peer.try_clone().expect("worker entry witness");
    let timeout_receipt = peer.try_clone().expect("pre-join timeout witness");
    let (tx, rx) = mpsc::sync_channel(1);
    let original_failure = std::panic::catch_unwind(move || {
        assert_guardian_cleanup_bounded_observing(
            birth,
            move || {
                reader_receipt
                    .write_all(b"READING\n")
                    .expect("real worker entered socket read");
                let mut release = [0_u8; 1];
                let read = peer.read_exact(&mut release).and_then(|()| {
                    if release == *b"U" {
                        Ok(())
                    } else {
                        Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "wrong native release",
                        ))
                    }
                });
                let _ = tx.send(read);
                None
            },
            Some(timeout_receipt),
        );
    });
    assert!(
        original_failure.is_err(),
        "original expired watchdog must refuse"
    );
    rx.try_recv()
        .expect("actual owner joined before reporting")
        .expect("only the supervisor released the actual worker");
    reporter
        .write_all(b"JOINED\n")
        .expect("confirm joined worker");
}

fn receive_exact(peer: &mut UnixStream, expected: &[u8], deadline: Instant) -> bool {
    let mut collected = Vec::with_capacity(expected.len());
    while collected.len() < expected.len() && Instant::now() < deadline {
        let mut byte = [0_u8; 1];
        match peer.read(&mut byte) {
            Ok(1) => {
                collected.push(byte[0]);
                if !expected.starts_with(&collected) {
                    return false;
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => thread::yield_now(),
            Ok(0) | Err(_) => return false,
            Ok(_) => unreachable!("one byte native witness"),
        }
    }
    collected == expected
}

fn spawn_exact_native_pair(locator: &Path) -> OwnedNativePair {
    let guardian = NativeChildOwner::new(
        Command::new("/usr/bin/tail")
            .args(["-f", "/dev/null"])
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("own original real Guardian Child"),
    );
    let mut owner = OwnedNativePair {
        guardian,
        helper: None,
    };
    let birth = observe_group_identity(owner.guardian.id()).expect("native original birth");
    let mut helper = Command::new(std::env::current_exe().expect("native test binary"));
    helper
        .args(["--exact", ROLE, "--nocapture"])
        .env(SOCKET_ENV, locator)
        .env(GUARDIAN_ENV, birth.pid.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    owner.helper = Some(NativeChildOwner::new(
        helper.spawn().expect("retain exact native helper Child"),
    ));
    owner
}

#[test]
fn native_timeout_receipt_precedes_owned_worker_join() {
    let temp = tempfile::tempdir().expect("private native watchdog witness");
    let locator = temp.path().join("watchdog.sock");
    let listener = UnixListener::bind(&locator).expect("sole test-owned witness listener");
    listener
        .set_nonblocking(true)
        .expect("finite listener admission");
    let mut owner = spawn_exact_native_pair(&locator);
    let admission = Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE;
    let mut peer = loop {
        match listener.accept() {
            Ok((peer, _)) => break peer,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                assert!(
                    Instant::now() < admission,
                    "native helper admission timeout"
                );
                thread::yield_now();
            }
            Err(error) => panic!("native helper accept: {error}"),
        }
    };
    peer.set_nonblocking(true)
        .expect("finite native receipt reads");
    assert!(
        receive_exact(&mut peer, b"ARMED\n", admission),
        "native helper not armed"
    );
    let started = Instant::now();
    peer.write_all(b"G")
        .expect("start original watchdog exactly once");
    assert!(
        receive_exact(
            &mut peer,
            b"READING\n",
            started + GUARDIAN_SHUTDOWN_DEADLINE
        ),
        "real Rust worker must enter blocked socket read"
    );

    // First clock: the EXISTING helper recv_timeout remains exactly 5s+2s.
    // Its literal TIMEOUT must arrive before the worker can be released.
    let original_timeout = started + GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_secs(2);
    while Instant::now() < original_timeout {
        thread::yield_now();
    }
    // Second clock: test-only native observation/cleanup AFTER original
    // expiration. Never report this as an end-to-end seven-second success.
    let evidence_deadline = Instant::now() + Duration::from_secs(2);
    let timed_out = receive_exact(&mut peer, b"TIMEOUT\n", evidence_deadline);
    let mut actual_signal = None;
    while timed_out && actual_signal.is_none() && Instant::now() < evidence_deadline {
        actual_signal = owner
            .guardian
            .try_wait()
            .expect("inspect exact original Guardian");
        if actual_signal.is_none() {
            thread::yield_now();
        }
    }
    // Always release the *only* blocked worker before claiming pass or RED.
    // The original helper has no detached JoinHandle even on mutations.
    peer.write_all(b"U")
        .expect("release exact waiting Rust worker");
    let custody_deadline = Instant::now() + Duration::from_secs(2);
    let joined = receive_exact(&mut peer, b"JOINED\n", custody_deadline);
    let helper_exited = loop {
        match owner
            .helper
            .as_mut()
            .expect("retain exact helper Child")
            .try_wait()
            .expect("inspect exact native helper")
        {
            Some(status) => break status.success(),
            None if Instant::now() < custody_deadline => thread::yield_now(),
            None => break false,
        }
    };
    assert!(
        timed_out,
        "original seven-second timeout receipt missing before join"
    );
    assert!(
        joined && helper_exited,
        "only the actual joined Child owner may succeed"
    );
    assert_eq!(
        actual_signal.and_then(|status| status.signal()),
        Some(9),
        "real birth-attested timeout rescue must SIGKILL Guardian before worker is released"
    );
}
