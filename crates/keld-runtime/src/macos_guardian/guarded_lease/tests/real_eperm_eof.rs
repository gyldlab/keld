//! A real Darwin group transition makes the attested Guardian's SIGKILL return
//! EPERM, then closes its authentic KGC1 stream while the host retains custody.
//! Both original Children are owned by this fixture until their exact waits.

use std::io::{self, Read as _, Write as _};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Instant;

use nix::errno::Errno;
use nix::sys::signal::kill;
use nix::sys::wait::{WaitPidFlag, waitpid};
use nix::unistd::{Pid, getpgid, getpgrp};

use super::super::super::GenerationLease as _;
use super::super::super::generation_host::GenerationHostAdmission;
use super::super::super::process_group::{
    GroupIdentity, LocalGroupWitness, TestGroupSignalHookOwner, TestGroupSignalPoint,
    install_test_group_signal_hook, observe_group_identity, terminate_attested_group,
    validate_guardian_child_group,
};
use super::super::super::tests::verified_real_bun;
use super::super::super::{
    BoundRoleGeneration, CONTROL_PREPARE, CONTROL_PREPARED, CONTROL_REGISTERED, CONTROL_SPAWNED,
    GENERATION_CONTROL_POLL, GUARDIAN_SHUTDOWN_DEADLINE, GenerationControlPeer,
    GenerationControlReader, GenerationControlRecord, GuardedPrimaryUpdate, RecoveryState,
    RegisteredPrimaryGeneration, RevocationCause, RuntimeError, control_exchange, lock_generation,
    lock_recovery, parse_app_link, run_generation_host,
};
use super::super::GuardedPrimaryLease;
use super::own_child_reap::{assert_classified_as_denied_signal, assert_signal_phase_eperm};

struct OwnedChild(Child);

impl Drop for OwnedChild {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}

// Keep each real KGC1 worker joined even when a native assertion panics.
// SignalRelease is declared after the workers and releases their last barrier
// first, so a failed test never strands a worker with Child custody.
struct OwnedWorker<T>(Option<thread::JoinHandle<T>>);

impl<T> OwnedWorker<T> {
    fn new(worker: thread::JoinHandle<T>) -> Self {
        Self(Some(worker))
    }

    fn join(&mut self) -> thread::Result<T> {
        self.0.take().expect("one original worker join").join()
    }
}

impl<T> Drop for OwnedWorker<T> {
    fn drop(&mut self) {
        if let Some(worker) = self.0.take() {
            let _ = worker.join();
        }
    }
}

// The controller always releases a native signal fence, including on an
// assertion panic. The bounded worker can then finish its original cleanup;
// only this fixture's retained Child handles own the emergency kill/wait.
struct SignalRelease(Option<mpsc::SyncSender<()>>);

impl SignalRelease {
    fn release(&mut self) {
        self.0
            .take()
            .expect("one native signal release")
            .send(())
            .expect("original attested signal worker receives release");
    }
}

impl Drop for SignalRelease {
    fn drop(&mut self) {
        if let Some(release) = self.0.take() {
            let _ = release.send(());
        }
    }
}

fn running_member(group: i32) -> OwnedChild {
    let mut command = Command::new("/bin/sleep");
    command
        .arg("30")
        .process_group(group)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    OwnedChild(command.spawn().expect("one exact test-owned group Child"))
}

// Keep the original direct Child and independent stdin EOF exit control.
// Unlike a native placeholder, the actual Bun role can authenticate as itself
// through the same canonical test transport used by the supervised fixtures.
fn exiting_leader(fixture_dir: &std::path::Path) -> (OwnedChild, ChildStdin) {
    let script = r#"
import { createInterface } from "node:readline";
import { WorkerLink } from "./kipc-transport.ts";

const lines = createInterface({ input: process.stdin, crlfDelay: Infinity });
const input = lines[Symbol.asyncIterator]();
try {
  const first = await input.next();
  if (first.done) process.exit(73);
  const link = await WorkerLink.open({
    link: JSON.parse(first.value),
    receive: { eventChannels: [], callReceivers: [] },
  });
  const end = await input.next();
  if (!end.done) process.exit(76);
  void link;
  process.exit(0);
} catch {
  console.error("registered Bun fixture could not open its app link");
  process.exit(75);
}
"#;
    let entry = fixture_dir.join("app-role.ts");
    std::fs::write(&entry, script).expect("stage Bun fixture entry");
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/@keld/kipc/src/transport.ts"),
        fixture_dir.join("kipc-transport.ts"),
    )
    .expect("stage the unchanged canonical KIPC transport");
    let mut command = Command::new(verified_real_bun());
    command
        .arg(entry)
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    let mut leader = OwnedChild(command.spawn().expect("one exact test-owned group leader"));
    let exit = leader.0.stdin.take().expect("original leader stdin pipe");
    (leader, exit)
}

#[test]
fn native_zombie_observer_rejects_expired_deadline() {
    let mut member = running_member(0);
    member
        .0
        .kill()
        .expect("kill original observer control Child");
    await_native_zombie(member.0.id(), Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE);
    let expired = std::panic::catch_unwind(|| await_native_zombie(member.0.id(), Instant::now()));
    assert!(
        expired.is_err(),
        "an expired observer deadline cannot accept a real zombie"
    );
}

fn await_native_zombie(pid: u32, deadline: Instant) {
    loop {
        assert!(
            Instant::now() < deadline,
            "native zombie observation deadline expired"
        );
        // A socket pair gives the owned stdout reader a safe nonblocking API.
        // Child exit alone does not prove that every inherited writer closed.
        let (mut reader, writer) = UnixStream::pair().expect("owned native observer stdout");
        let mut observer = OwnedChild(
            Command::new("/bin/ps")
                .args(["-p", &pid.to_string(), "-o", "stat="])
                .stdin(Stdio::null())
                .stdout(Stdio::from(OwnedFd::from(writer)))
                .stderr(Stdio::null())
                .spawn()
                .expect("own real Darwin process-state observer"),
        );
        let status = wait_native_observer(&mut observer.0, deadline);
        let state = read_native_state(&mut reader, deadline, Instant::now);
        assert!(
            Instant::now() < deadline,
            "native zombie observation deadline expired"
        );
        if status.success() && state == Some(b'Z') {
            return;
        }
        thread::yield_now();
    }
}

fn wait_native_observer(child: &mut Child, deadline: Instant) -> std::process::ExitStatus {
    loop {
        assert!(
            Instant::now() < deadline,
            "native observer exit deadline expired"
        );
        let status = child.try_wait().expect("inspect owned native observer");
        assert!(
            Instant::now() < deadline,
            "native observer exit deadline expired"
        );
        if let Some(status) = status {
            return status;
        }
        thread::yield_now();
    }
}

fn read_native_state(
    reader: &mut UnixStream,
    deadline: Instant,
    mut now: impl FnMut() -> Instant,
) -> Option<u8> {
    reader
        .set_nonblocking(true)
        .expect("nonblocking native observer stdout");
    let mut byte = [0];
    loop {
        assert!(now() < deadline, "native observer read deadline expired");
        let result = reader.read(&mut byte);
        assert!(now() < deadline, "native observer read deadline expired");
        match result {
            Ok(0) => return None,
            Ok(1) => return Some(byte[0]),
            Ok(_) => unreachable!("one-byte native state read"),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                thread::yield_now();
            }
            Err(error) => panic!("native observer read failed: {:?}", error.kind()),
        }
    }
}

#[test]
fn native_observer_silent_stdout_reaches_original_deadline() {
    let (mut reader, _writer) = UnixStream::pair().expect("live silent stdout peer");
    let deadline = Instant::now() + std::time::Duration::from_millis(50);
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        read_native_state(&mut reader, deadline, Instant::now)
    }))
    .expect_err("silent live peer must expire");
    assert!(Instant::now() >= deadline);
    assert_eq!(
        failure.downcast_ref::<&str>().copied(),
        Some("native observer read deadline expired")
    );
}

#[test]
fn native_observer_queued_byte_needs_unexpired_deadline() {
    use std::io::Write as _;
    let (mut reader, mut writer) = UnixStream::pair().expect("native stdout pair");
    writer.write_all(b"Z").expect("queued native byte");
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        read_native_state(&mut reader, Instant::now(), Instant::now)
    }))
    .expect_err("expired reader must reject prequeued success");
    assert_eq!(
        failure.downcast_ref::<&str>().copied(),
        Some("native observer read deadline expired")
    );
    assert_eq!(
        read_native_state(
            &mut reader,
            Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE,
            Instant::now
        ),
        Some(b'Z')
    );
}

#[test]
fn native_observer_success_after_clock_cut_is_rejected() {
    use std::io::Write as _;
    let (mut reader, mut writer) = UnixStream::pair().expect("native stdout pair");
    writer.write_all(b"Z").expect("queued native byte");
    let before = Instant::now();
    let deadline = before + GUARDIAN_SHUTDOWN_DEADLINE;
    let mut calls = 0;
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        read_native_state(&mut reader, deadline, || {
            calls += 1;
            if calls == 1 { before } else { deadline }
        })
    }))
    .expect_err("a successful native read cannot cross the original clock cut");
    assert_eq!(calls, 2);
    assert_eq!(
        failure.downcast_ref::<&str>().copied(),
        Some("native observer read deadline expired")
    );
}

#[test]
fn native_observer_live_child_cannot_extend_original_deadline() {
    let mut child = running_member(0);
    let deadline = Instant::now() + std::time::Duration::from_millis(50);
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wait_native_observer(&mut child.0, deadline)
    }))
    .expect_err("live observer must expire without waiting for child exit");
    assert!(Instant::now() >= deadline);
    assert_eq!(
        failure.downcast_ref::<&str>().copied(),
        Some("native observer exit deadline expired")
    );
    assert!(
        child
            .0
            .try_wait()
            .expect("original Child still owned")
            .is_none()
    );
}

// The existing shipping host worker consumes the real fixed KGC1 record and
// validates the test's direct Child. Keep authenticated app/role streams alive
// until the observed EOF; the lease takes sole Guardian writer ownership.
struct NativeKgc1Host {
    control: Option<Arc<Mutex<GenerationControlPeer>>>,
    host_worker: OwnedWorker<Result<(), RuntimeError>>,
    current: Arc<Mutex<Option<RegisteredPrimaryGeneration>>>,
    _updates_rx: mpsc::Receiver<GuardedPrimaryUpdate>,
    _bound: BoundRoleGeneration,
}

impl NativeKgc1Host {
    fn register(group_pid: u32, leader_input: &mut ChildStdin) -> Self {
        let (host, guardian) = UnixStream::pair().expect("actual KGC1 byte stream");
        guardian
            .set_read_timeout(Some(GENERATION_CONTROL_POLL))
            .expect("real Guardian control read deadline");
        guardian
            .set_write_timeout(Some(GENERATION_CONTROL_POLL))
            .expect("real Guardian control write deadline");
        let (updates_tx, updates_rx) = mpsc::channel();
        let current = Arc::new(Mutex::new(None));
        let recovery = Arc::new(Mutex::new(RecoveryState::new()));
        lock_recovery(&recovery).arm();
        let (host_current, host_recovery) = (Arc::clone(&current), Arc::clone(&recovery));
        let host_worker = OwnedWorker::new(thread::spawn(move || {
            run_generation_host(
                GenerationHostAdmission::new(
                    std::process::id(),
                    Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE,
                ),
                host,
                &updates_tx,
                &host_current,
                &host_recovery,
                None,
                None,
            )
        }));
        let control = Arc::new(Mutex::new(GenerationControlPeer {
            stream: guardian,
            reader: GenerationControlReader::new(),
        }));
        let prepared = control_exchange(
            &control,
            &GenerationControlRecord::new(CONTROL_PREPARE, 1),
            CONTROL_PREPARED,
            1,
        )
        .expect("host minted an authenticated G1 link");
        control_exchange(
            &control,
            &GenerationControlRecord::new(CONTROL_SPAWNED, 1).with_pid(group_pid),
            CONTROL_REGISTERED,
            1,
        )
        .expect("actual host-validated native generation registration");
        let app_link = String::from_utf8(prepared.payload).expect("authenticated app link");
        assert!(
            parse_app_link(&app_link).is_ok(),
            "host-provisioned identity"
        );
        // Deliver only to the registered test-owned child. Keep the pipe open
        // until the independent native observer releases the original exit cut.
        serde_json::to_writer(&mut *leader_input, &app_link).expect("encode fixture input");
        leader_input.write_all(b"\n").expect("send fixture input");
        leader_input.flush().expect("flush fixture input");
        drop(app_link);
        let bound = loop {
            match updates_rx
                .recv_timeout(GUARDIAN_SHUTDOWN_DEADLINE)
                .expect("native registration event")
            {
                GuardedPrimaryUpdate::Bound(bound) => break bound,
                GuardedPrimaryUpdate::Role(_) => {}
            }
        };
        assert_eq!(bound.attempt(), 1);
        Self {
            control: Some(control),
            host_worker,
            current,
            _updates_rx: updates_rx,
            _bound: bound,
        }
    }

    fn take_guardian_control(&mut self) -> Arc<Mutex<GenerationControlPeer>> {
        self.control
            .take()
            .expect("sole original Guardian KGC1 writer")
    }

    fn assert_fatal_eof_and_retained_birth(&mut self, group_pid: u32, original: GroupIdentity) {
        let eof = self
            .host_worker
            .join()
            .expect("authenticated KGC1 worker joins")
            .expect_err("Guardian failure closes KGC1 with retained host generation");
        assert!(
            matches!(
                eof,
                RuntimeError::Lifecycle {
                    phase: "macOS guardian generation control read",
                    ref source
                } if source.kind() == io::ErrorKind::UnexpectedEof
                    && source.to_string() == "generation-control peer closed mid-session"
            ),
            "actual EOF must remain a fatal typed KGC1 error: {eof}"
        );
        assert!(
            lock_generation(&self.current)
                .as_ref()
                .is_some_and(|group| group.attempt == 1
                    && group.group_pid == group_pid
                    && group.group_identity == Some(original)),
            "failed Guardian signal and control EOF cannot authorize host CLEAR"
        );
    }
}

fn hold_exact_original_zombies(leader_exit: ChildStdin, member: &mut OwnedChild, group_pid: u32) {
    // The same birth-attested leader is held by the Guardian lease as its
    // exact direct Child. Kill only the member's exact Child object and end
    // the leader through its own stdin; neither a stored numeric PID nor the
    // original PGID grants signal authority to this test.
    member
        .0
        .kill()
        .expect("kill exact original group member Child");
    drop(leader_exit);
    let deadline = Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE;
    await_native_zombie(group_pid, deadline);
    await_native_zombie(member.0.id(), deadline);
    let raw = i32::try_from(group_pid).expect("original kernel group");
    assert_eq!(
        getpgid(Some(Pid::from_raw(raw))),
        Err(Errno::ESRCH),
        "Darwin no longer exposes the original zombie leader to getpgid"
    );
    assert_eq!(
        kill(Pid::from_raw(-raw), None),
        Err(Errno::EPERM),
        "two original unreaped native zombies retain an ambiguous group"
    );
}

fn assert_original_guardian_eperm(
    guardian_worker: &mut OwnedWorker<Result<(), RuntimeError>>,
    signal_released_at: Instant,
    group_pid: i32,
) -> RuntimeError {
    let guardian_error = guardian_worker
        .join()
        .expect("Guardian lease worker joins")
        .expect_err("actual native EPERM must remain a failed Guardian revocation");
    // The stack's D3 error contract: the typed signal-phase EPERM carries
    // the absence owner's reason as context, so the kernel's raw EPERM is the
    // wrapped source rather than `raw_os_error()` of the outer error.
    assert_signal_phase_eperm(&guardian_error);
    assert!(
        matches!(
            guardian_error,
            RuntimeError::Lifecycle {
                phase: "macOS guardian process-group signal",
                ref source
            } if source
                .get_ref()
                .and_then(|context| context.source())
                .and_then(|denied| denied.downcast_ref::<io::Error>())
                .and_then(io::Error::raw_os_error)
                == Some(nix::libc::EPERM)
        ),
        "retain exact original native signal-phase EPERM: {guardian_error}"
    );
    // The test-only fence precedes the real signal. The shipping lease starts
    // its original five-second post-signal deadline AFTER that signal; a
    // premature EPERM return must fail this lower-bound witness.
    assert!(
        signal_released_at.elapsed() >= GUARDIAN_SHUTDOWN_DEADLINE,
        "reconciliation accepted an ambiguous group before the original five-second deadline"
    );
    assert!(
        matches!(
            waitpid(Pid::from_raw(group_pid), Some(WaitPidFlag::WNOHANG)),
            Err(Errno::ECHILD)
        ),
        "Guardian must reap the original direct Child before returning signal-phase EPERM"
    );
    guardian_error
}

// One-shot receipt on the shared `BeforeSignal` test hook: it runs on the
// Guardian worker thread after the call's birth check and before its one
// native group signal. The receipt re-reads the kernel birth itself, so it can
// only fire for the exact original live leader, then holds the real signal
// until the controller has produced the native zombie-only group. It
// substitutes no PID, syscall, return value or clock.
fn install_attested_signal_fence(
    original: GroupIdentity,
    observed: mpsc::SyncSender<()>,
    release: mpsc::Receiver<()>,
) -> TestGroupSignalHookOwner {
    let mut fence = Some((observed, release));
    install_test_group_signal_hook(
        original.pid,
        Box::new(move |point| {
            if point != TestGroupSignalPoint::BeforeSignal {
                return;
            }
            let Some((observed, release)) = fence.take() else {
                return;
            };
            assert!(
                observe_group_identity(original.pid).is_ok_and(|seen| seen == original),
                "test signal observation must match the verified native birth"
            );
            observed.send(()).expect("original group birth checked");
            release
                .recv_timeout(GUARDIAN_SHUTDOWN_DEADLINE)
                .expect("release authentic native group signal");
        }),
    )
}

#[test]
fn native_attested_signal_eperm_causes_kgc1_eof_without_clearing_held_group() {
    let fixture = tempfile::tempdir().expect("owned native fixture directory");
    let (mut leader, mut leader_exit) = exiting_leader(fixture.path());
    let pid = leader.0.id();
    let raw = i32::try_from(pid).expect("native group identifier");
    assert!(
        raw > 1 && Pid::from_raw(raw) != getpgrp(),
        "private native group"
    );
    let mut member = running_member(raw);
    assert!(
        getpgid(Some(Pid::from_raw(
            i32::try_from(member.0.id()).expect("member PID")
        ))) == Ok(Pid::from_raw(raw)),
        "second original Child belongs to exactly the same group"
    );
    let original = observe_group_identity(pid).expect("capture original native leader birth");
    assert!(
        validate_guardian_child_group(pid, std::process::id()).is_ok_and(|seen| seen == original),
        "the original birth must belong to this fixture's direct Child"
    );
    let witness = LocalGroupWitness::default();
    witness
        .register_child(pid)
        .expect("local pre-exec birth witness");
    let mut host = NativeKgc1Host::register(pid, &mut leader_exit);

    let lease = GuardedPrimaryLease {
        attempt: 1,
        control: host.take_guardian_control(),
        host_unavailable: Arc::new(AtomicBool::new(false)),
        group_pid: Some(pid),
        group_witness: witness,
        admission: None,
        exec_withheld: false,
        host_closed_registration: false,
        refused_registration_retired: Arc::new(AtomicBool::new(false)),
    };
    let (checked_tx, checked_rx) = mpsc::sync_channel(1);
    let (signal_tx, signal_rx) = mpsc::sync_channel(1);
    let mut guardian_worker = OwnedWorker::new(thread::spawn(move || {
        let _phase = install_attested_signal_fence(original, checked_tx, signal_rx);
        // The shipping supervisor path: the lease owns the exact direct Child
        // and decides a denied group signal only after that Child's reap.
        lease.revoke_with_child(RevocationCause::Shutdown, &mut leader.0)
    }));
    // This guard is declared after the worker so it releases the signal
    // barrier first during test unwinding, before the original Child owners
    // can drop and reap their native group.
    let mut signal_release = SignalRelease(Some(signal_tx));

    checked_rx
        .recv_timeout(GUARDIAN_SHUTDOWN_DEADLINE)
        .expect("actual REVOKED ACK and original birth verification before signal");
    // The only forced scheduling cut follows a real, matching birth check.
    hold_exact_original_zombies(leader_exit, &mut member, pid);
    let signal_released_at = Instant::now();
    signal_release.release();
    let guardian_error =
        assert_original_guardian_eperm(&mut guardian_worker, signal_released_at, raw);

    host.assert_fatal_eof_and_retained_birth(pid, original);
    assert_eq!(
        kill(Pid::from_raw(-raw), None),
        Err(Errno::EPERM),
        "the exact unreaped group member remains a native zombie through EOF"
    );

    // Only the fixture's original Child wait releases the last zombie. A
    // subsequent read-only absence check must then see both native ESRCH.
    assert_eq!(
        member
            .0
            .wait()
            .expect("reap exact original group member")
            .signal(),
        Some(9)
    );
    assert_eq!(getpgid(Some(Pid::from_raw(raw))), Err(Errno::ESRCH));
    assert_eq!(kill(Pid::from_raw(-raw), None), Err(Errno::ESRCH));
    terminate_attested_group(original).expect("native dual ESRCH after original Child reaps");
    // Once the group is really gone, the one classifier accepts this very
    // error as the exact signal-phase denial.
    assert_classified_as_denied_signal(original, guardian_error);
}
