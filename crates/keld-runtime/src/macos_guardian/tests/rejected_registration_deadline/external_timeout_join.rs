//! Two-clock native oracle: original 5s+2s watchdog timeout occurs before
//! a separate bounded, post-timeout kernel-witness / cooperative-join phase.
//! The outer supervisor retains BOTH exact Child objects for every path.
use std::fs::File;
use std::io::{self, Read as _, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::super::super::process_group::{GroupIdentity, observe_group_identity};
use super::super::test_support::NativeChildOwner;
use super::{
    GUARDIAN_SHUTDOWN_DEADLINE, TIMEOUT_PROOF_MAGIC, assert_guardian_cleanup_bounded_observing,
};

const SOCKET_ENV: &str = "KELD_TEST_REJECTED_JOIN_SOCKET";
const NONCE_ENV: &str = "KELD_TEST_REJECTED_JOIN_NONCE";
const ROLE: &str = "macos_guardian::tests::rejected_registration_deadline::external_timeout_join::native_owner_role";

struct OwnedNativePair {
    guardian: NativeChildOwner,
    helper: Option<NativeChildOwner>,
}

impl Drop for OwnedNativePair {
    fn drop(&mut self) {
        // Best-effort OS cleanup retains BOTH original Child owners. If the
        // kernel refuses Child.kill or permanently stalls Child.wait, Drop
        // cannot honestly provide a physical deadline; never detach a child.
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
    let mut peer = UnixStream::connect(path).expect("connect sole native release peer");
    let mut reporter = peer.try_clone().expect("receipt writer");
    let nonce = std::env::var(NONCE_ENV).expect("supervisor-issued private helper nonce");
    assert_eq!(nonce.len(), 32, "supervisor nonce length");
    reporter
        .write_all(format!("ARMED {nonce}\n").as_bytes())
        .expect("prove possession of one-use private helper admission");
    // The supervisor owns the actual Guardian Child and alone observes its
    // full birth BEFORE helper spawn. Reconstruct only its immutable issued
    // ticket; never mint signal authority from a post-spawn PID sample.
    let mut issued = [0_u8; 28];
    peer.read_exact(&mut issued)
        .expect("read sole owner-issued original birth ticket");
    let birth = GroupIdentity::from_owner_issued_ticket_for_test(issued)
        .expect("valid authenticated owner-issued original birth ticket");
    assert_eq!(
        observe_group_identity(birth.pid).ok(),
        Some(birth),
        "owner-issued original birth must still match the live native kernel leader"
    );
    reporter
        .write_all(b"TICKET_OK\n")
        .expect("acknowledge verified original owner birth");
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

// Read the helper's fixed producer-side timing receipt without using the
// supervisor's read time as evidence. No variable-sized/untrusted framing.
fn receive_timeout_proof(peer: &mut UnixStream, deadline: Instant) -> Option<(u64, u64)> {
    if !receive_exact(peer, &TIMEOUT_PROOF_MAGIC, deadline) {
        return None;
    }
    let mut fields = [0_u8; 16];
    for byte in &mut fields {
        loop {
            if Instant::now() >= deadline {
                return None;
            }
            match peer.read(std::slice::from_mut(byte)) {
                Ok(1) => break,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => thread::yield_now(),
                Ok(0) | Err(_) => return None,
                Ok(_) => unreachable!("one-byte native watchdog receipt"),
            }
        }
    }
    let requested = u64::from_be_bytes(fields[..8].try_into().ok()?);
    let elapsed = u64::from_be_bytes(fields[8..].try_into().ok()?);
    Some((requested, elapsed))
}

fn spawn_exact_native_pair(locator: &Path) -> (OwnedNativePair, GroupIdentity, String) {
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
    let mut random = [0_u8; 16];
    File::open("/dev/urandom")
        .expect("native private admission entropy")
        .read_exact(&mut random)
        .expect("sixteen independent private admission bytes");
    let mut nonce = String::with_capacity(32);
    for byte in random {
        use std::fmt::Write as _;
        write!(&mut nonce, "{byte:02x}").expect("append fixed native nonce bytes");
    }
    let mut helper = Command::new(std::env::current_exe().expect("native test binary"));
    helper
        .args(["--exact", ROLE, "--nocapture"])
        .env(SOCKET_ENV, locator)
        .env(NONCE_ENV, &nonce)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    owner.helper = Some(NativeChildOwner::new(
        helper.spawn().expect("retain exact native helper Child"),
    ));
    (owner, birth, nonce)
}

#[test]
fn native_timeout_receipt_precedes_owned_worker_join() {
    let temp = tempfile::tempdir().expect("private native watchdog witness");
    let locator = temp.path().join("watchdog.sock");
    let listener = UnixListener::bind(&locator).expect("sole test-owned witness listener");
    listener
        .set_nonblocking(true)
        .expect("finite listener admission");
    let (mut owner, original_birth, nonce) = spawn_exact_native_pair(&locator);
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
        receive_exact(&mut peer, format!("ARMED {nonce}\n").as_bytes(), admission),
        "native helper not armed"
    );
    // Issue the exact full birth previously captured by the original owner,
    // once, over its authenticated private socket. No raw PID is authority.
    peer.write_all(&original_birth.owner_issued_ticket_for_test())
        .expect("issue original retained Child birth ticket");
    assert!(
        receive_exact(&mut peer, b"TICKET_OK\n", admission),
        "helper did not verify the exact owner-issued original birth"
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

    // First clock is measured inside the authenticated helper, on both sides
    // of the actual recv_timeout call. A delayed supervisor cannot turn an
    // early buffered TIMEOUT into a valid seven-second witness.
    let original_timeout = started + GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_secs(2);
    // Force the adversarial schedule that incorrectly GREENed the old oracle:
    // an early receipt can sit buffered until AFTER the original deadline.
    while Instant::now() < original_timeout + Duration::from_millis(200) {
        thread::yield_now();
    }
    // Second clock: test-only native observation/cleanup AFTER original
    // expiration. Never report this as an end-to-end seven-second success.
    let timeout_proof = receive_timeout_proof(&mut peer, Instant::now() + Duration::from_secs(2));
    let evidence_deadline = Instant::now() + Duration::from_secs(2);
    let mut actual_signal = None;
    while timeout_proof.is_some() && actual_signal.is_none() && Instant::now() < evidence_deadline {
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
        timeout_proof.is_some(),
        "original seven-second timeout receipt missing before join"
    );
    assert!(
        timeout_proof.is_some_and(|(requested, elapsed)| {
            let expected =
                u64::try_from((GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_secs(2)).as_micros())
                    .expect("original native watchdog budget fits u64");
            requested == expected && elapsed >= expected
        }),
        "helper's actual recv_timeout budget or producer-side elapsed time was SHORTER than seven seconds: {timeout_proof:?}"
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
