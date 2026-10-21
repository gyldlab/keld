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

// Both the injected negative and its recovery execute in the process that
// originally spawned the Guardian. No external PID/PGID is promoted to signal
// authority. The no-op is intentional and must never be followed by wait().
fn signal_original_child(
    guardian: &mut NativeChildOwner,
    signal: impl FnOnce(&mut Child) -> io::Result<()>,
) -> io::Result<()> {
    signal(guardian)
}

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
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "native role byte deadline",
            ));
        }
        let mut byte = [0];
        match stream.read(&mut byte) {
            // A byte/EOF observed only after expiry is not timely merely
            // because it was already buffered at the read boundary.
            Ok(1) if Instant::now() < deadline => return Ok(Some(byte[0])),
            Ok(0) if Instant::now() < deadline => return Ok(None),
            Ok(1 | 0) => {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "native role byte arrived after deadline",
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
            Ok(_) => unreachable!("one-byte read"),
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
#[expect(
    clippy::too_many_lines,
    reason = "test-only original-parent custody transcript keeps native Child transfer, private release, and final wait in one visible OS owner"
)]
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
        "custodian" | "custodian-denied" | "custodian-denied-noop" => {
            let control_path = std::env::var_os(CONTROL_ENV).expect("private controller socket");
            let listener = UnixListener::bind(&lease_path)
                .expect("custodian creates lease before Host starts");
            let mut command = if role == "custodian-denied-noop" {
                // Only the negative needs an independent live activity
                // witness: an unreaped zombie may still have a visible PID.
                let mut command = Command::new("/bin/cat");
                command
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null());
                command
            } else {
                long_running_command()
            };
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

            let mut controller_released = true;
            let mut pending_producer_clock_valid = true;
            let mut pending_first_error_valid = true;
            let mut pending_kill_error_valid = true;
            if role != "custodian" {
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
                // Move the exact original Child out FIRST. Nothing that can
                // assert, format or write to a fallible socket may run while
                // OwnedPending::Drop is still the last wait owner.
                guardian = NativeChildOwner::new(pending.transfer_child());
                pending_first_error_valid = matches!(&pending.first, RuntimeError::Lifecycle {
                    phase: "macOS guardian registration admission", source,
                } if source.kind() == io::ErrorKind::TimedOut);
                pending_kill_error_valid = matches!(&pending.kill_error, RuntimeError::Lifecycle {
                    phase: "macOS guardian rejected-registration process kill", source,
                } if source.raw_os_error() == Some(nix::libc::EPERM));
                drop(pending);
                // The actual callback is a causal predecessor of PENDING.
                // Its timestamp remains fixed if the custodian or controller
                // is delayed after the attempted signal has returned.
                let pending_elapsed = denied_at.unwrap_or(Duration::ZERO);
                pending_kill_error_valid &= denied_at.is_some();
                // Keep the verdict until AFTER this exact parent has rescued
                // and reaped its Child. A one-second deadline mutant must RED
                // without causing OwnedPending::Drop to block before rescue.
                pending_producer_clock_valid = pending_elapsed >= GUARDIAN_SHUTDOWN_DEADLINE
                    && pending_elapsed < GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_secs(1);
                let pending_reported = writeln!(
                    control,
                    "PENDING {original_pid} {}",
                    pending_elapsed.as_micros()
                )
                .is_ok();
                // Child now belongs to the same surviving original parent.
                // If the controller disconnects or this write fails, go on
                // to the actual owned rescue without a blocking wait here.
                // The first control byte is a private test fence. If the
                // controller disappears, EOF/timeout must still reach the
                // real original-parent rescue below before any Child::wait.
                let release_deadline =
                    host_eof + GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_secs(2);
                let first_release = if pending_reported {
                    read_byte_until(&mut control, release_deadline)
                        .ok()
                        .flatten()
                } else {
                    None
                };
                if role == "custodian-denied-noop" {
                    let noop_requested = first_release == Some(b'N');
                    if noop_requested {
                        let noop_succeeded =
                            signal_original_child(&mut guardian, |_child| Ok(())).is_ok();
                        // Real kernel lineage + nonconsuming WNOWAIT are
                        // checked BEFORE emitting a receipt or calling wait.
                        // The controller must observe this receipt before it
                        // grants the exact original parent a real kill.
                        let still_original =
                            validate_guardian_child_group(guardian.id(), std::process::id()).ok()
                                == Some(original_birth);
                        let still_unreaped = matches!(
                            super::product_has_reaped_original_child(&guardian),
                            Ok(false)
                        );
                        // Cat must echo a NEW challenge after the no-op.
                        // Kernel birth and WNOWAIT alone cannot distinguish
                        // a running Guardian from its unreaped zombie.
                        let alive = noop_succeeded
                            && still_original
                            && still_unreaped
                            && super::try_fresh_native_echo_until(&mut guardian, release_deadline)
                                .is_ok();
                        let receipt = if alive {
                            b"NOOP_UNREAPED\n".as_slice()
                        } else {
                            b"NOOP_REJECTED\n".as_slice()
                        };
                        let _ = control.write_all(receipt);
                        controller_released = matches!(
                            read_byte_until(&mut control, release_deadline),
                            Ok(Some(b'R'))
                        );
                    } else {
                        controller_released = false;
                    }
                } else {
                    controller_released = first_release == Some(b'R');
                }
            }
            let original_birth_still_matches =
                validate_guardian_child_group(guardian.id(), std::process::id()).ok()
                    == Some(original_birth);
            // The FIRST exact-Child kill result is a deferred test verdict,
            // not grounds to panic and invoke NativeChildOwner::Drop while
            // the original child is still alive. On a native denial, the
            // same original OS parent remains the only owner and retries its
            // owned handle, or consumes an independently observed child exit.
            // Permanently ineffective kernel kill is intentionally NOT
            // physically bounded: there is no further durable parent here to
            // which Rust's Child wait authority can be transferred.
            let first_owned_kill_succeeded =
                signal_original_child(&mut guardian, Child::kill).is_ok();
            let mut already_reaped = None;
            if !first_owned_kill_succeeded {
                loop {
                    match guardian.try_wait() {
                        Ok(Some(status)) => {
                            already_reaped = Some(status);
                            break;
                        }
                        Ok(None) => {
                            if signal_original_child(&mut guardian, Child::kill).is_ok() {
                                break;
                            }
                        }
                        Err(_) => {
                            // ECHILD/failed inspection gives no fresh live
                            // evidence; never send another numeric signal
                            // against a possibly recycled process identity.
                            // Keep the original Child under this same parent.
                        }
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
            let original_still_waitable_before_wait = already_reaped.is_none()
                && matches!(
                    super::product_has_reaped_original_child(&guardian),
                    Ok(false)
                );
            // Original-parent Child::wait is deliberately custody preserving.
            // There is no physical bound if the kernel accepts SIGKILL but
            // does not make the child waitable, or if kill is refused and its
            // fallback NativeChildOwner::Drop also cannot terminate it. A
            // bounded return would drop the last parent-owned Child and let
            // it run unowned. This test-only prototype has no durable native
            // external reaper to transfer custody to in that failure case.
            let status = match already_reaped {
                Some(status) => status,
                None => guardian.wait().expect("original parent waits exact Child"),
            };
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
            assert!(
                controller_released,
                "controller ended before granting the private original-parent rescue"
            );
            writeln!(control, "REAPED {original_pid} 9")
                .expect("publish kernel-proven original Child reap");
            assert!(
                original_birth_still_matches,
                "original Guardian birth changed before exact owned rescue"
            );
            assert!(
                original_still_waitable_before_wait,
                "signal alone cannot count as an original Child reap"
            );
            assert!(
                first_owned_kill_succeeded,
                "original parent's first exact Child kill was refused"
            );
            assert!(
                pending_first_error_valid,
                "original typed registration failure was changed before owned rescue"
            );
            assert!(
                pending_kill_error_valid,
                "original raw EPERM kill failure was changed before owned rescue"
            );
            assert!(
                pending_producer_clock_valid,
                "original-parent PENDING began before its original five-second deadline"
            );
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

#[expect(
    clippy::too_many_lines,
    reason = "test-only controller transcript keeps actual Host SIGKILL, native receipts, original-parent release and wait evidence together"
)]
fn native_host_sigkill_with_external_original_parent(
    inject_denial: bool,
    inject_post_pending_noop: bool,
) {
    assert!(!inject_post_pending_noop || inject_denial);
    let temp = tempfile::tempdir().expect("private external custodian fixture");
    let control_path = temp.path().join("control.sock");
    let lease_path = temp.path().join("lease.sock");
    let controller = UnixListener::bind(&control_path).expect("bind test controller");
    let custodian = command_for_role(
        if inject_post_pending_noop {
            "custodian-denied-noop"
        } else if inject_denial {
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
    let mut producer_clock_verified = true;
    let mut pending_receipt_verified = true;
    let mut pending_original_birth_verified = true;
    let mut noop_command_sent = true;
    let mut private_release_sent = true;
    let mut noop_receipt_verified = false;
    let mut noop_original_still_live = false;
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
        .ok();
        // Malformed, missing or prematurely produced PENDING is a deferred
        // negative verdict. It must NEVER panic while the custodian waits
        // for a private release and still owns the live original Child.
        let producer_elapsed_us = pending_event.as_deref().and_then(|event| {
            let mut words = event.split_whitespace();
            match (words.next(), words.next(), words.next(), words.next()) {
                (Some("PENDING"), Some(pid), Some(elapsed), None)
                    if pid.parse::<u32>().ok() == Some(guardian_id) =>
                {
                    elapsed.parse::<u128>().ok()
                }
                _ => None,
            }
        });
        pending_receipt_verified = producer_elapsed_us.is_some();
        // Record now, assert only after private R and actual REAPED. On an
        // early-PENDING mutant the controller must still release the original
        // parent and consume its native child-reap witness before failing.
        producer_clock_verified = producer_elapsed_us.is_some_and(|elapsed| {
            elapsed >= GUARDIAN_SHUTDOWN_DEADLINE.as_micros()
                && elapsed < (GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_secs(1)).as_micros()
        });
        pending_original_birth_verified =
            validate_guardian_child_group(guardian_id, custodian_id).ok() == Some(attested_birth);
        if inject_post_pending_noop {
            noop_command_sent = control.write_all(b"N").is_ok();
            // This deadline is the ORIGINAL 5s + 2s from real Host death.
            // The custodian has not called Child::wait; the controller can
            // read this native witness before authorizing the final rescue.
            noop_receipt_verified = noop_command_sent
                && matches!(
                    read_event_until(
                        control,
                        host_death_at + GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_secs(2)
                    ),
                    Ok(ref event) if event == "NOOP_UNREAPED"
                );
            noop_original_still_live = validate_guardian_child_group(guardian_id, custodian_id)
                .ok()
                == Some(attested_birth);
        }
        // Always release the SAME original parent before asserting a
        // negative result, even when a faulty no-op receipt is received.
        // On controller panic, ProcessOwners::Drop closes this control link;
        // the custodian also treats EOF as a reason to rescue before wait.
        private_release_sent = control.write_all(b"R").is_ok();
    }
    let reaped_event = read_event_until(
        control,
        if inject_post_pending_noop {
            host_death_at + GUARDIAN_SHUTDOWN_DEADLINE + Duration::from_secs(2)
        } else {
            Instant::now() + Duration::from_secs(5)
        },
    );
    let reaped_receipt_valid = reaped_event
        .as_deref()
        .is_ok_and(|receipt| receipt == format!("REAPED {guardian_id} 9"));
    let final_observation_margin = if inject_post_pending_noop {
        // The native negative and the same-parent rescue both complete
        // inside the original five-second clock plus two-second watchdog.
        Duration::from_secs(2)
    } else if inject_denial {
        Duration::from_secs(3)
    } else {
        Duration::ZERO
    };
    // Stamp at receipt observation, BEFORE waiting for the custodian. A
    // delayed native owner reaping must not fabricate a late test receipt,
    // and a long wait must not retroactively invalidate a timely receipt.
    let receipt_within_original_clock =
        host_death_at.elapsed() < GUARDIAN_SHUTDOWN_DEADLINE + final_observation_margin;
    // This is an OS-visible, independent read-only oracle. A zombie from
    // kill-only without original Child::wait remains findable until reaped.
    let original_pid = Pid::from_raw(i32::try_from(guardian_id).expect("native PID fits"));
    let custodian = owners.custodian.as_mut().expect("retained custodian Child");
    // Even a malformed/missing REAPED event is not a reason to unwind into
    // ProcessOwners::Drop while this exact custodian remains unconsumed.
    // The original OS parent owns its Guardian until its wait completes.
    // This wait itself cannot be made physically bounded after permanent
    // native kill denial without an additional, surviving OS owner.
    let custodian_status = custodian.wait();
    let original_child_absent = kill(original_pid, None) == Err(Errno::ESRCH);
    assert!(
        reaped_receipt_valid,
        "external custodian returned no valid original Child-reap receipt"
    );
    assert!(
        receipt_within_original_clock,
        "custodian exceeded the original monotonic Host-death observation clock"
    );
    assert!(
        original_child_absent,
        "external custodian did not retire its original native Child"
    );
    if inject_post_pending_noop {
        assert!(
            noop_receipt_verified,
            "a no-op signal must be witnessed as unreaped before original-parent rescue"
        );
        assert!(
            noop_original_still_live,
            "no-op must leave the original Guardian's kernel birth alive before rescue"
        );
    }
    assert!(
        producer_clock_verified,
        "buffered PENDING was produced before its original five-second deadline"
    );
    assert!(
        pending_receipt_verified,
        "original-parent PENDING had invalid private receipt fields"
    );
    assert!(
        pending_original_birth_verified,
        "original Guardian birth changed before the private rescue release"
    );
    assert!(
        noop_command_sent && private_release_sent,
        "controller failed to send the private original-parent test and rescue fences"
    );
    assert!(
        custodian_status.is_ok_and(|status| status.success()),
        "native original-parent custodian must complete without failure"
    );
}

#[test]
fn actual_host_sigkill_cannot_destroy_external_guardian_wait_owner() {
    native_host_sigkill_with_external_original_parent(false, false);
}

#[test]
fn denied_guardian_kill_retains_original_parent_past_host_death_and_first_deadline() {
    native_host_sigkill_with_external_original_parent(true, false);
}

#[test]
fn native_post_pending_noop_requires_original_parent_rescue_before_wait() {
    native_host_sigkill_with_external_original_parent(true, true);
}
