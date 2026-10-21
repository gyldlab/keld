//! Test-only original-parent custody witness.
//!
//! The custodian process exists before the Host and owns the real Guardian
//! `Child` until its own wait consumes that exact kernel child. Host SIGKILL
//! cannot remove this independent parent. On injected EPERM, `OwnedPending`
//! carries the original `Child` and typed first error until it is transferred
//! back to the same surviving OS parent for final retirement. No sampled PID
//! grants wait or signal authority.
//!
//! This does not implement an independent custodian of the custodian itself:
//! permanent kill denial or a stalled kernel wait can still block cleanup.
//! It is not a shipping Host-death/Guardian-death containment guarantee.
use std::io::{self, Read as _, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use nix::errno::Errno;
use nix::sys::signal::kill;
use nix::unistd::Pid;

use super::super::super::super::process_group::validate_guardian_child_group;
use super::super::super::super::{RuntimeError, lifecycle_error};
use super::super::super::test_support::{NativeChildOwner, long_running_command};
use super::GUARDIAN_SHUTDOWN_DEADLINE;
use super::owned_retirement_prototype::{OwnedDisposition, attempt_owned_rejection};

const ROLE_ENV: &str = "KELD_TEST_ORIGINAL_PARENT_CUSTODIAN_ROLE";
const CONTROL_ENV: &str = "KELD_TEST_ORIGINAL_PARENT_CUSTODIAN_CONTROL";
const LEASE_ENV: &str = "KELD_TEST_ORIGINAL_PARENT_CUSTODIAN_LEASE";
const ROLE_TEST: &str = "macos_guardian::tests::rejected_registration_deadline::cleanup_authority::external_custodian::native_custodian_role";

fn command_for_role(role: &str, control: &Path, lease: &Path) -> Command {
    let mut cmd = Command::new(std::env::current_exe().expect("current native test executable"));
    cmd.args(["--exact", ROLE_TEST, "--nocapture"])
        .env(ROLE_ENV, role)
        .env(CONTROL_ENV, control)
        .env(LEASE_ENV, lease)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    cmd
}

fn read_byte_until(stream: &mut UnixStream, deadline: Instant) -> io::Result<Option<u8>> {
    stream.set_nonblocking(true)?;
    loop {
        let mut byte = [0];
        match stream.read(&mut byte) {
            Ok(1) => return Ok(Some(byte[0])),
            Ok(0) => return Ok(None),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
            Ok(_) => unreachable!("one-byte read"),
        }
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "native role byte deadline",
            ));
        }
        std::thread::yield_now();
    }
}

fn read_event_until(stream: &mut UnixStream, deadline: Instant) -> io::Result<String> {
    let mut line = Vec::new();
    loop {
        let Some(byte) = read_byte_until(stream, deadline)? else {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "role ended before event",
            ));
        };
        if byte == b'\n' {
            return String::from_utf8(line).map_err(io::Error::other);
        }
        line.push(byte);
        if line.len() > 96 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "role event exceeds 96 bytes",
            ));
        }
    }
}

fn accept_until(listener: &UnixListener, deadline: Instant) -> io::Result<UnixStream> {
    listener.set_nonblocking(true)?;
    loop {
        match listener.accept() {
            Ok((stream, _)) => return Ok(stream),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "native custodian accept deadline",
            ));
        }
        std::thread::yield_now();
    }
}

#[test]
fn native_custodian_role() {
    let Some(role) = std::env::var_os(ROLE_ENV) else {
        return;
    };
    let lease_path =
        std::path::PathBuf::from(std::env::var_os(LEASE_ENV).expect("private test lease socket"));
    match role.to_str().expect("native role is UTF-8") {
        "host" => {
            let mut lease = UnixStream::connect(&lease_path).expect("connect real Host lease");
            lease
                .write_all(b"H")
                .expect("write Host-only presence byte");
            // The controller uses a real SIGKILL. This process never closes
            // its socket voluntarily, and no test thread fakes EOF.
            std::thread::park();
            unreachable!("Host role must die by SIGKILL");
        }
        "custodian" | "custodian-denied" => {
            let control_path = std::env::var_os(CONTROL_ENV).expect("private controller socket");
            let listener = UnixListener::bind(&lease_path)
                .expect("custodian creates lease before Host starts");
            let mut command = long_running_command();
            command.process_group(0);
            let mut guardian = NativeChildOwner::new(
                command
                    .spawn()
                    .expect("actual custodian spawns Guardian Child"),
            );
            let original_pid = guardian.id();
            let original_birth = validate_guardian_child_group(original_pid, std::process::id())
                .expect("custodian is the actual kernel parent of its isolated Child");
            let mut control = UnixStream::connect(control_path)
                .expect("connect native controller after custody exists");
            writeln!(control, "READY {} {}", std::process::id(), original_pid)
                .expect("report original Child identity while live");
            let mut lease = accept_until(&listener, Instant::now() + Duration::from_secs(10))
                .expect("actual Host connects to custodian");
            assert_eq!(
                read_byte_until(&mut lease, Instant::now() + Duration::from_secs(10))
                    .expect("Host presence"),
                Some(b'H'),
                "only the separate Host opens this lease"
            );
            writeln!(control, "HOST_ACTIVE").expect("report Host lease established");
            assert_eq!(
                read_byte_until(&mut lease, Instant::now() + Duration::from_secs(10))
                    .expect("observe physical Host exit"),
                None,
                "custodian may start shutdown only after real Host EOF"
            );
            let host_eof = Instant::now();

            if role == "custodian-denied" {
                let first = lifecycle_error(
                    "macOS guardian registration admission",
                    io::Error::new(io::ErrorKind::TimedOut, "original registration rejection"),
                );
                let mut denied_at = None;
                let result = attempt_owned_rejection(
                    guardian.take(),
                    first,
                    host_eof + GUARDIAN_SHUTDOWN_DEADLINE,
                    |_owned_child| {
                        // Stamp at the actual producer-side kill attempt,
                        // before PENDING exists or can be buffered. A pause
                        // between disposition return and socket write cannot
                        // turn an illegally early attempt into an on-time one.
                        denied_at = Some(host_eof.elapsed());
                        Err(io::Error::from_raw_os_error(nix::libc::EPERM))
                    },
                );
                let mut pending = match result {
                    OwnedDisposition::Pending(pending) => pending,
                    OwnedDisposition::Reaped { status, .. } => {
                        panic!("injected EPERM cannot claim a completed reap: {status}")
                    }
                };
                // The actual callback is a causal predecessor of PENDING.
                // Its timestamp remains fixed if the custodian or controller
                // is delayed after the attempted signal has returned.
                let pending_elapsed = denied_at.expect("pending requires original kill attempt");
                assert!(matches!(&pending.first, RuntimeError::Lifecycle {
                    phase: "macOS guardian registration admission", source,
                } if source.kind() == io::ErrorKind::TimedOut));
                assert!(matches!(&pending.kill_error, RuntimeError::Lifecycle {
                    phase: "macOS guardian rejected-registration process kill", source,
                } if source.raw_os_error() == Some(nix::libc::EPERM)));
                assert!(
                    pending_elapsed >= GUARDIAN_SHUTDOWN_DEADLINE
                        && pending_elapsed < GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_secs(1),
                    "original-parent PENDING must be produced only after the original five-second clock: {pending_elapsed:?}"
                );
                writeln!(
                    control,
                    "PENDING {original_pid} {}",
                    pending_elapsed.as_micros()
                )
                .expect("report owned Child still pending after first expiry");
                // Re-arm the original Child's cleanup guard *before* waiting
                // for the test release. If the controller dies here, its EOF
                // cannot strand a Child in OwnedPending's blocking Drop.
                guardian = NativeChildOwner::new(pending.transfer_child());
                drop(pending);
                // This byte is a test release fence, not a signal target or
                // authorization. The original parent decides its own kill.
                assert_eq!(
                    read_byte_until(&mut control, Instant::now() + Duration::from_secs(10))
                        .expect("controller permits fixture's safe recovery"),
                    Some(b'R')
                );
            }
            assert_eq!(
                validate_guardian_child_group(guardian.id(), std::process::id())
                    .expect("retained original Child still has its enrolled kernel birth"),
                original_birth,
                "external custodian refuses a replaced Guardian birth before signal"
            );
            guardian
                .kill()
                .expect("original parent signals its exact Child");
            assert!(
                !super::product_has_reaped_original_child(&guardian)
                    .expect("kernel nonreaping WNOWAIT probe before original wait"),
                "signaling the exact Child alone cannot count as a reap"
            );
            // Original-parent Child::wait is deliberately custody preserving.
            // There is no physical bound if the kernel accepts SIGKILL but
            // does not make the child waitable, or if kill is refused and its
            // fallback NativeChildOwner::Drop also cannot terminate it. A
            // bounded return would drop the last parent-owned Child and let
            // it run unowned. This test-only prototype has no durable native
            // external reaper to transfer custody to in that failure case.
            let status = guardian.wait().expect("original parent waits exact Child");
            assert_eq!(
                status.signal(),
                Some(9),
                "native Guardian terminated by SIGKILL"
            );
            assert!(
                super::product_has_reaped_original_child(&guardian)
                    .expect("kernel nonreaping ECHILD probe by original parent"),
                "waitid WNOWAIT must show original parent consumed the wait"
            );
            writeln!(control, "REAPED {original_pid} 9")
                .expect("publish kernel-proven original Child reap");
        }
        other => panic!("unknown native custodian role: {other}"),
    }
}

// Controller's only signal authority is the two Children it actually
// spawned (Host and custodian). The Guardian is owned inside custodian.
// During a test assertion panic, Host kill closes the lease; custodian
// still reaps Guardian before Drop waits on the custodian process.
struct ProcessOwners {
    host: Option<Child>,
    custodian: Option<Child>,
    control: Option<UnixStream>,
}

impl Drop for ProcessOwners {
    fn drop(&mut self) {
        // Both original OS Child handles remain here until wait/reap. If
        // either kill is ineffective, or the external custodian never exits,
        // a finite Drop bound is impossible with these owners alone: dropping
        // Child would silently detach the last waiter. A truly bounded
        // emergency path would require an independently surviving native
        // custodian and authenticated original-child ownership transfer;
        // this test-only proof neither implements nor claims that contract.
        if let Some(host) = self.host.as_mut() {
            if matches!(host.try_wait(), Ok(None)) {
                let _ = host.kill();
            }
            let _ = host.wait();
        }
        // A denied path waiting for a release reads EOF here; the
        // external parent still retains Child and must clean it.
        drop(self.control.take());
        if let Some(custodian) = self.custodian.as_mut() {
            let _ = custodian.wait();
        }
    }
}

fn native_host_sigkill_with_external_original_parent(inject_denial: bool) {
    let temp = tempfile::tempdir().expect("private external custodian fixture");
    let control_path = temp.path().join("control.sock");
    let lease_path = temp.path().join("lease.sock");
    let controller = UnixListener::bind(&control_path).expect("bind test controller");
    let custodian = command_for_role(
        if inject_denial {
            "custodian-denied"
        } else {
            "custodian"
        },
        &control_path,
        &lease_path,
    )
    .spawn()
    .expect("launch external custodian before Host exists");
    let mut owners = ProcessOwners {
        host: None,
        custodian: Some(custodian),
        control: None,
    };
    let mut control = accept_until(&controller, Instant::now() + Duration::from_secs(10))
        .expect("original parent publishes custody");
    let ready = read_event_until(&mut control, Instant::now() + Duration::from_secs(3))
        .expect("original parent READY receipt");
    let parts: Vec<_> = ready.split_whitespace().collect();
    assert_eq!(parts.len(), 3, "{ready}");
    assert_eq!(parts[0], "READY");
    let custodian_id: u32 = parts[1].parse().expect("original custodian PID");
    let guardian_id: u32 = parts[2].parse().expect("original Guardian PID");
    assert_eq!(
        custodian_id,
        owners.custodian.as_ref().expect("custodian").id()
    );
    let attested_birth = validate_guardian_child_group(guardian_id, custodian_id)
        .expect("kernel original-parent Guardian lineage before Host exists");
    owners.control = Some(control);

    let host = command_for_role("host", &control_path, &lease_path)
        .spawn()
        .expect("spawn separate native Host after original custodian");
    owners.host = Some(host);
    let control = owners.control.as_mut().expect("connected controller");
    assert_eq!(
        read_event_until(control, Instant::now() + Duration::from_secs(5))
            .expect("Host actually holds custodian lease"),
        "HOST_ACTIVE"
    );
    assert_eq!(
        validate_guardian_child_group(guardian_id, custodian_id)
            .expect("Guardian retains same original parent while Host is alive"),
        attested_birth
    );
    let host = owners
        .host
        .as_mut()
        .expect("controller owns actual Host Child");
    let host_death_at = Instant::now();
    host.kill().expect("real SIGKILL of distinct Host");
    assert_eq!(
        host.wait().expect("controller reaps real Host").signal(),
        Some(9)
    );
    assert!(
        owners
            .custodian
            .as_mut()
            .expect("retained custodian")
            .try_wait()
            .expect("inspect custodian after actual Host SIGKILL")
            .is_none(),
        "original-parent custodian must survive Host death"
    );
    if inject_denial {
        // Force a late controller read. An illegal early PENDING can already
        // be buffered here, so the controller's read time cannot prove the
        // original deadline was respected by the producing custodian.
        while Instant::now()
            < host_death_at + GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_millis(200)
        {
            std::thread::yield_now();
        }
        let pending_event = read_event_until(
            control,
            host_death_at + GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_secs(2),
        )
        .expect("original parent returns pending Child after EPERM");
        let pending_fields = pending_event.split_whitespace().collect::<Vec<_>>();
        assert!(
            pending_fields.len() == 3,
            "invalid fixed-field pending receipt"
        );
        assert!(
            pending_fields.first() == Some(&"PENDING"),
            "wrong original-parent receipt kind"
        );
        assert!(
            pending_fields
                .get(1)
                .is_some_and(|field| field.parse::<u32>().ok() == Some(guardian_id)),
            "pending receipt names a different native Child"
        );
        let producer_elapsed_us: u128 = pending_fields[2]
            .parse()
            .expect("custodian-issued monotonic elapsed microseconds");
        assert!(
            producer_elapsed_us >= GUARDIAN_SHUTDOWN_DEADLINE.as_micros()
                && producer_elapsed_us
                    < (GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_secs(1)).as_micros(),
            "buffered PENDING was produced before the original five-second deadline: {producer_elapsed_us} us"
        );
        assert_eq!(
            validate_guardian_child_group(guardian_id, custodian_id)
                .expect("denied cleanup must retain original live native Child"),
            attested_birth
        );
        control
            .write_all(b"R")
            .expect("allow fixture to finish late cleanup");
    }
    assert_eq!(
        read_event_until(control, Instant::now() + Duration::from_secs(5))
            .expect("external parent reaps its original Child"),
        format!("REAPED {guardian_id} 9")
    );
    assert!(
        host_death_at.elapsed()
            < GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_secs(if inject_denial { 3 } else { 0 }),
        "custodian must keep original monotonic Host-death clock"
    );
    // This is an OS-visible, independent read-only oracle. A zombie from
    // kill-only without original Child::wait remains findable until reaped.
    let original_pid = Pid::from_raw(i32::try_from(guardian_id).expect("native PID fits"));
    assert_eq!(
        kill(original_pid, None),
        Err(Errno::ESRCH),
        "external custodian must have truly reaped its original native Child"
    );
    let custodian = owners.custodian.as_mut().expect("retained custodian Child");
    assert!(
        custodian
            .wait()
            .expect("reap successful external custodian")
            .success(),
        "native original-parent custodian must succeed"
    );
}

#[test]
fn actual_host_sigkill_cannot_destroy_external_guardian_wait_owner() {
    native_host_sigkill_with_external_original_parent(false);
}

#[test]
fn denied_guardian_kill_retains_original_parent_past_host_death_and_first_deadline() {
    native_host_sigkill_with_external_original_parent(true);
}
