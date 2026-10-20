//! Private macOS process-group validation and rejected-registration cleanup.
use std::io;
use std::process::{Child, ChildStdin, ExitStatus};
use std::sync::{Arc, Mutex};
use std::time::Instant;
#[cfg(test)]
use std::{cell::RefCell, sync::mpsc};

use nix::errno::Errno;
use nix::libc;
use nix::sys::signal::{Signal, kill, killpg};
use nix::unistd::{Pid, getpgid};

use super::{
    GENERATION_CONTROL_POLL, GUARDIAN_SHUTDOWN_DEADLINE, RuntimeError, collapse_failures,
    lifecycle_error, nix_io_error,
};

/// Kernel birth identity of the exact enrolled process-group leader.
///
/// A PGID is only a number, not a stable kernel handle. Keep the start time
/// observed *before* acknowledging registration, and recheck it at host-side
/// fail-safe signaling. If the original leader disappears or the number is
/// recycled, never authorize a signal from that stale enrollment alone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GroupIdentity {
    pub(super) pid: u32,
    real_uid: libc::uid_t,
    started_sec: u64,
    started_usec: u64,
}

/// One locally observed Guardian-child group, shared only with the pre-exec
/// reporter until its join. The reporter proves the kernel lineage/birth
/// *before* sending any registration record or receiving an exec permit.
/// Later revocation consumes precisely this identity, not an untrusted PID.
#[derive(Clone, Default)]
pub(super) struct LocalGroupWitness(Arc<Mutex<Option<GroupIdentity>>>);

impl LocalGroupWitness {
    pub(super) fn register_child(&self, pid: u32) -> Result<(), RuntimeError> {
        let identity = validate_guardian_child_group(pid, std::process::id())?;
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(identity);
        Ok(())
    }

    pub(super) fn take(&self) -> Option<GroupIdentity> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }

    #[cfg(test)]
    pub(super) fn seed_for_test(&self, identity: GroupIdentity) {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(identity);
    }
}

// Exact native negative-control receipt. It is local to the calling test
// thread and fires only AFTER the real kernel reports missing leader + EPERM,
// so the external test-owned zombie cannot be reaped before the first probe.
#[cfg(test)]
thread_local! {
    static AMBIGUOUS_GROUP_PROBE_RECEIPT: RefCell<Option<(u32, mpsc::Sender<()>)>> = const { RefCell::new(None) };
}

#[cfg(test)]
pub(super) struct TestAmbiguousProbeReceipt;

#[cfg(test)]
impl Drop for TestAmbiguousProbeReceipt {
    fn drop(&mut self) {
        AMBIGUOUS_GROUP_PROBE_RECEIPT.with(|slot| *slot.borrow_mut() = None);
    }
}

#[cfg(test)]
pub(super) fn install_test_ambiguous_probe_receipt(
    group: u32,
    sender: mpsc::Sender<()>,
) -> TestAmbiguousProbeReceipt {
    AMBIGUOUS_GROUP_PROBE_RECEIPT.with(|slot| {
        assert!(
            slot.borrow().is_none(),
            "only one native probe receipt owner"
        );
        *slot.borrow_mut() = Some((group, sender));
    });
    TestAmbiguousProbeReceipt
}

#[cfg(test)]
fn report_test_ambiguous_probe(group: u32) {
    AMBIGUOUS_GROUP_PROBE_RECEIPT.with(|slot| {
        let mut receipt = slot.borrow_mut();
        if receipt
            .as_ref()
            .is_some_and(|(expected, _)| *expected == group)
            && let Some((_, sender)) = receipt.take()
        {
            let _ = sender.send(());
        }
    });
}

#[cfg(test)]
impl GroupIdentity {
    pub(super) fn altered_birth_for_test(mut self) -> Self {
        self.started_usec = self.started_usec.wrapping_add(1);
        self
    }

    pub(super) const fn unverified_for_test(pid: u32) -> Self {
        Self {
            pid,
            real_uid: 0,
            started_sec: 0,
            started_usec: 0,
        }
    }
}

pub(super) fn validate_group_pid(group: u32) -> Result<i32, RuntimeError> {
    if group == 0 {
        return Err(lifecycle_error(
            "macOS guardian host registration",
            io::Error::new(io::ErrorKind::InvalidInput, "process group is zero"),
        ));
    }
    i32::try_from(group).map_err(|_| {
        lifecycle_error(
            "macOS guardian host registration",
            io::Error::new(io::ErrorKind::InvalidInput, "process group exceeds c_int"),
        )
    })
}

pub(super) fn validate_group_leader(group: u32) -> Result<i32, RuntimeError> {
    let raw = validate_group_pid(group)?;
    let observed = getpgid(Some(Pid::from_raw(raw))).map_err(|source| {
        lifecycle_error(
            "macOS guardian group-leader validation",
            nix_io_error(source),
        )
    })?;
    if observed.as_raw() == raw {
        Ok(raw)
    } else {
        Err(lifecycle_error(
            "macOS guardian group-leader validation",
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("reported pid {group} belongs to process group {observed}"),
            ),
        ))
    }
}

/// KGR1 is authenticated, but its PID field is still untrusted input. Before
/// returning a retention ACK, verify that the *actual* process-group leader
/// is the retained Guardian's direct child rather than an unrelated group.
#[allow(unsafe_code)] // read-only, exact-size macOS PROC_PIDTBSDINFO observation
fn observe_group_leader_bsdinfo(group_pid: u32) -> Result<libc::proc_bsdinfo, RuntimeError> {
    let pid = validate_group_pid(group_pid)?;
    // SAFETY: proc_bsdinfo is an integer/fixed-array C output structure.
    // The kernel writes at most its exact size and retains no pointer.
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = i32::try_from(std::mem::size_of::<libc::proc_bsdinfo>()).map_err(|source| {
        lifecycle_error(
            "macOS guardian registered group identity",
            io::Error::new(io::ErrorKind::InvalidData, source),
        )
    })?;
    // SAFETY: initialized writable exact-size buffer for a checked c_int PID.
    let observed =
        unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), size) };
    if observed != size || info.pbi_pid != group_pid || info.pbi_pgid != group_pid {
        return Err(lifecycle_error(
            "macOS guardian registered group identity",
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the registered group leader is missing, inaccessible or not its own PGID",
            ),
        ));
    }
    Ok(info)
}

pub(super) fn observe_group_identity(group_pid: u32) -> Result<GroupIdentity, RuntimeError> {
    let info = observe_group_leader_bsdinfo(group_pid)?;
    Ok(GroupIdentity {
        pid: group_pid,
        real_uid: info.pbi_ruid,
        started_sec: info.pbi_start_tvsec,
        started_usec: info.pbi_start_tvusec,
    })
}

/// A private authenticated KGR1/KGC1 PID cannot substitute another process:
/// require the exact Guardian's live direct child before retaining authority.
pub(super) fn validate_guardian_child_group(
    group_pid: u32,
    guardian_pid: u32,
) -> Result<GroupIdentity, RuntimeError> {
    let info = observe_group_leader_bsdinfo(group_pid)?;
    if info.pbi_ppid != guardian_pid {
        return Err(lifecycle_error(
            "macOS guardian registered child lineage",
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "reported group is not the retained Guardian's direct child",
            ),
        ));
    }
    Ok(GroupIdentity {
        pid: group_pid,
        real_uid: info.pbi_ruid,
        started_sec: info.pbi_start_tvsec,
        started_usec: info.pbi_start_tvusec,
    })
}

/// Host fallback for an *enrolled kernel birth*, not a caller-provided PGID.
/// Refuse a live leader whose birth no longer matches. If the original leader
/// has been reaped but its process group survives through descendants, retain
/// the existing group cleanup: on Darwin the PID allocator reserves a PGID
/// while that group has members. This is not a kernel-held group handle, so an
/// empty/recycled group between inspections remains a documented race.
pub(super) fn terminate_attested_group(group: GroupIdentity) -> Result<(), RuntimeError> {
    match observe_group_identity(group.pid) {
        Ok(current) if current == group => terminate_registered_group(group.pid),
        Ok(_) => Err(lifecycle_error(
            "macOS guardian registered group identity changed",
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "process-group leader PID was reused; refusing unowned group signal",
            ),
        )),
        Err(observation) => {
            let raw = validate_group_pid(group.pid)?;
            // Darwin may report EPERM for kill(-PGID, 0) when the enrolled
            // leader has been reaped but another already-killed group member
            // is still a zombie awaiting its *own* parent's wait(). A single
            // such observation does not prove either that a live member is
            // authorized to signal or that an empty group can be forgotten.
            // Retain the original fail-closed rule and retry ONLY the safe
            // absence probe, within a fraction of the existing shutdown
            // deadline. Never signal on an ambiguous EPERM or an extant PID.
            let reap_deadline = Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE / 4;
            let mut saw_ambiguous_group = false;
            loop {
                let leader = getpgid(Some(Pid::from_raw(raw)));
                let group_live = kill(Pid::from_raw(-raw), None);
                #[cfg(test)]
                if matches!(
                    (&leader, &group_live),
                    (Err(Errno::ESRCH), Err(Errno::EPERM))
                ) {
                    report_test_ambiguous_probe(group.pid);
                }
                match (leader, group_live) {
                    (_, Err(Errno::ESRCH)) => break Ok(()),
                    // A reaped leader can still have a live same-group
                    // descendant; retain the original group-wide cleanup.
                    (Err(Errno::ESRCH), Ok(())) if !saw_ambiguous_group => {
                        break terminate_registered_group(group.pid);
                    }
                    (Err(Errno::ESRCH), Err(Errno::EPERM)) if Instant::now() < reap_deadline => {
                        // EPERM may also denote an inaccessible group. If
                        // that numeric PGID is later recycled and becomes
                        // signallable, its new members are NOT ours. After
                        // one ambiguous observation only ESRCH may succeed;
                        // never start a new killpg from a delayed probe.
                        saw_ambiguous_group = true;
                        std::thread::sleep(GENERATION_CONTROL_POLL);
                    }
                    _ => {
                        break Err(collapse_failures(vec![
                            observation,
                            lifecycle_error(
                                "macOS guardian registered group identity unavailable",
                                io::Error::new(
                                    io::ErrorKind::PermissionDenied,
                                    "live process-group leader identity is unproven",
                                ),
                            ),
                        ]));
                    }
                }
            }
        }
    }
}

/// A successful SIGKILL only proves signal delivery. It does not prove that
/// the original process group disappeared: the exact leader or an inherited
/// descendant can remain as a zombie until its parent reaps it. After the
/// single birth-attested signal, permit CLEAR only if both *read-only* kernel
/// observations report ESRCH within the existing shutdown budget.
///
/// This function never signals a raw PGID. A reused live leader is an error,
/// not new authority, and all inaccessible or persistent groups fail closed.
/// The two reads remain a point-in-time witness, not a kernel-pinned handle.
pub(super) fn require_attested_group_absence(
    group: GroupIdentity,
    deadline: Instant,
) -> Result<(), RuntimeError> {
    let raw = validate_group_pid(group.pid)?;
    loop {
        if Instant::now() >= deadline {
            return Err(lifecycle_error(
                "macOS guardian generation clear group absence",
                io::Error::new(
                    io::ErrorKind::TimedOut,
                    "original group absence remains unproven after the shutdown budget",
                ),
            ));
        }
        let leader = getpgid(Some(Pid::from_raw(raw)));
        let whole_group = kill(Pid::from_raw(-raw), None);
        // Both reads and the decision must fall inside the original budget;
        // dual ESRCH observed only after expiration cannot authorize CLEARED.
        if leader == Err(Errno::ESRCH)
            && whole_group == Err(Errno::ESRCH)
            && Instant::now() < deadline
        {
            return Ok(());
        }
        match leader {
            Ok(_) => {
                if let Ok(observed) = observe_group_identity(group.pid)
                    && observed != group
                {
                    return Err(lifecycle_error(
                        "macOS guardian generation clear group absence",
                        io::Error::new(
                            io::ErrorKind::PermissionDenied,
                            "group leader birth changed before confirmed native absence",
                        ),
                    ));
                }
            }
            Err(Errno::ESRCH) => {}
            Err(error) => {
                return Err(lifecycle_error(
                    "macOS guardian generation clear group absence",
                    nix_io_error(error),
                ));
            }
        }
        if let Err(error) = whole_group
            && !matches!(error, Errno::EPERM | Errno::ESRCH)
        {
            return Err(lifecycle_error(
                "macOS guardian generation clear group absence",
                nix_io_error(error),
            ));
        }
        if Instant::now() >= deadline {
            return Err(lifecycle_error(
                "macOS guardian generation clear group absence",
                io::Error::new(
                    io::ErrorKind::TimedOut,
                    "original group absence remains unproven after the shutdown budget",
                ),
            ));
        }
        std::thread::sleep(GENERATION_CONTROL_POLL);
    }
}

pub(super) fn terminate_registered_group(group: u32) -> Result<(), RuntimeError> {
    let group = validate_group_pid(group)?;
    let result = killpg(Pid::from_raw(group), Signal::SIGKILL);
    finish_group_termination(result, || kill(Pid::from_raw(-group), None))
}

// A reaped process-group *leader* does not prove that its descendants left
// that group. In particular, an EPERM from killpg must remain fail-closed
// unless a zero-signal probe of the *group* reports ESRCH.
pub(super) fn finish_group_termination(
    result: Result<(), Errno>,
    probe_group: impl FnOnce() -> Result<(), Errno>,
) -> Result<(), RuntimeError> {
    match result {
        Ok(()) | Err(Errno::ESRCH) => Ok(()),
        Err(Errno::EPERM) if matches!(probe_group(), Err(Errno::ESRCH)) => Ok(()),
        Err(error) => Err(lifecycle_error(
            "macOS guardian process-group signal",
            io::Error::from_raw_os_error(error as i32),
        )),
    }
}

// The Guardian may receive EPERM for a group signal while a killed direct
// child or same-group descendant is still a zombie. Its original direct
// Child is reaped *after* the signal; only then can a failed signal be
// reconsidered. Neither a stale PID nor EPERM grants new kill authority.
// Reconcile the exact signal-phase EPERM only when the kernel reports that
// BOTH the original leader PID and the entire group are absent. An ambiguous
// zombie-only group may become absent within the original revocation budget;
// a newly signallable/reused group is an immediate failure, never a target.
pub(super) fn reconcile_denied_signal_after_reap(
    group: GroupIdentity,
    denied: RuntimeError,
    deadline: Instant,
) -> Result<(), RuntimeError> {
    reconcile_denied_signal_after_reap_with_observers(
        group,
        denied,
        deadline,
        Instant::now,
        |raw| {
            (
                getpgid(Some(Pid::from_raw(raw))),
                kill(Pid::from_raw(-raw), None),
            )
        },
    )
}

// Keep time-of-observation and read-only kernel witnesses explicit, so native
// tests can independently falsify both deadline guards. The shipping caller
// above always supplies the real monotonic clock and exact kernel probes;
// neither observer carries process-group signal authority. This injected seam
// remains private to the module, not another production reconciliation API.
fn reconcile_denied_signal_after_reap_with_observers(
    group: GroupIdentity,
    denied: RuntimeError,
    deadline: Instant,
    mut now: impl FnMut() -> Instant,
    mut probe: impl FnMut(i32) -> (Result<Pid, Errno>, Result<(), Errno>),
) -> Result<(), RuntimeError> {
    if !matches!(
        &denied,
        RuntimeError::Lifecycle {
            phase: "macOS guardian process-group signal",
            source,
        } if source.raw_os_error() == Some(libc::EPERM)
    ) {
        return Err(denied);
    }
    let Ok(raw) = validate_group_pid(group.pid) else {
        return Err(denied);
    };
    loop {
        // A post-reap EPERM may be reconsidered only inside the *original*
        // revocation budget. Even genuine absence observed afterward cannot
        // retroactively convert the terminal signal error into success.
        if now() >= deadline {
            return Err(denied);
        }
        let (leader, group_live) = probe(raw);
        #[cfg(test)]
        if matches!(
            (&leader, &group_live),
            (Err(Errno::ESRCH), Err(Errno::EPERM))
        ) {
            report_test_ambiguous_probe(group.pid);
        }
        match (leader, group_live) {
            (Err(Errno::ESRCH), Err(Errno::ESRCH)) if now() < deadline => {
                return Ok(());
            }
            (Err(Errno::ESRCH), Err(Errno::EPERM)) if now() < deadline => {
                std::thread::sleep(GENERATION_CONTROL_POLL);
            }
            _ => return Err(denied),
        }
    }
}

#[cfg(test)]
pub(super) fn reconcile_denied_signal_after_reap_for_test(
    group: GroupIdentity,
    denied: RuntimeError,
    deadline: Instant,
    now: impl FnMut() -> Instant,
    probe: impl FnMut(i32) -> (Result<Pid, Errno>, Result<(), Errno>),
) -> Result<(), RuntimeError> {
    reconcile_denied_signal_after_reap_with_observers(group, denied, deadline, now, probe)
}

// The living Host process owns rejected Guardian children that could not be
// reaped inside the original deadline. This keeper dies with the Host. It is
// NOT a cross-process guardian, a parent-death guarantee, or an OS custody
// handle. A Child cannot be dropped after a
// failed kill: std::process::Child::drop does not kill or wait for its child.
// The custodian owns the *original* Child, never a PID reconstructed later.
struct PendingGuardianCustodian {
    children: std::sync::Mutex<Vec<std::sync::Arc<std::sync::Mutex<Option<RetainedGuardian>>>>>,
    wake: std::sync::Condvar,
    worker: std::sync::Mutex<Option<std::thread::JoinHandle<()>>>,
}

// A registered Guardian and its original host-enrolled group birth are one
// in-process custody unit on abandonment. An unverified numeric PID is never
// accepted as a group signal authority; stale births remain retained on error.
struct RetainedGuardian {
    child: Child,
    group: Option<GroupIdentity>,
}

static PENDING_GUARDIAN_CUSTODIAN: std::sync::OnceLock<std::sync::Arc<PendingGuardianCustodian>> =
    std::sync::OnceLock::new();

fn lock_pending<T>(lock: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) fn retain_registered_guardian(
    child: Child,
    group: Option<GroupIdentity>,
) -> Result<(), RuntimeError> {
    let custodian = PENDING_GUARDIAN_CUSTODIAN.get_or_init(|| {
        std::sync::Arc::new(PendingGuardianCustodian {
            children: std::sync::Mutex::new(Vec::new()),
            wake: std::sync::Condvar::new(),
            worker: std::sync::Mutex::new(None),
        })
    });
    lock_pending(&custodian.children).push(std::sync::Arc::new(std::sync::Mutex::new(Some(
        RetainedGuardian { child, group },
    ))));
    // Keep the worker JoinHandle in a process-lifetime static. If spawning
    // fails, the original Child is still retained by the static keeper.
    let mut worker = lock_pending(&custodian.worker);
    if worker.is_none() {
        let owner = std::sync::Arc::clone(custodian);
        match std::thread::Builder::new()
            .name("keld-pending-guardian-custodian".to_owned())
            .spawn(move || run_pending_guardian_custodian(&owner))
        {
            Ok(join) => *worker = Some(join),
            Err(source) => {
                return Err(lifecycle_error(
                    "macOS guardian deferred owner worker",
                    source,
                ));
            }
        }
    }
    custodian.wake.notify_one();
    Ok(())
}

fn run_pending_guardian_custodian(owner: &PendingGuardianCustodian) {
    loop {
        let children = {
            let mut pending = lock_pending(&owner.children);
            while pending.is_empty() {
                pending = owner
                    .wake
                    .wait(pending)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            pending.clone()
        };
        // Hold no collection lock over a kernel syscall. Even a stalled
        // Child::kill cannot prevent a later rejected child being retained.
        for owned in &children {
            let mut slot = lock_pending(owned);
            if let Some(retained) = slot.as_mut() {
                if let Some(group) = retained.group
                    && terminate_attested_group(group).is_ok()
                {
                    retained.group = None;
                }
                match retained.child.try_wait() {
                    Ok(Some(_)) if retained.group.is_none() => *slot = None,
                    Ok(Some(_)) | Err(_) => {
                        // Retain the group birth after a denied cleanup. An
                        // uncertain inspection cannot authorize Child kill.
                    }
                    Ok(None) => {
                        let _ = retained.child.kill();
                    }
                }
            }
        }
        let mut pending = lock_pending(&owner.children);
        pending.retain(|owned| lock_pending(owned).is_some());
        let (guard, _) = owner
            .wake
            .wait_timeout(pending, GENERATION_CONTROL_POLL)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        drop(guard);
    }
}

#[cfg(test)]
pub(super) fn custodian_holds_original_group_for_test(
    guardian_pid: u32,
    group: GroupIdentity,
) -> bool {
    let Some(custodian) = PENDING_GUARDIAN_CUSTODIAN.get() else {
        return false;
    };
    lock_pending(&custodian.children).iter().any(|slot| {
        lock_pending(slot)
            .as_ref()
            .is_some_and(|owned| owned.child.id() == guardian_pid && owned.group == Some(group))
    })
}

// Registration has not yet transferred ownership. An expired or rejected
// registration returns promptly even if its exact original Child stays live.
// Unfinished custody then belongs to the process-lifetime custodian above.
pub(super) fn reap_pending_guardian(child: Child) -> Result<ExitStatus, RuntimeError> {
    reap_pending_guardian_until(child, Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE)
}

pub(super) fn reap_pending_guardian_until(
    child: Child,
    deadline: Instant,
) -> Result<ExitStatus, RuntimeError> {
    reap_pending_guardian_with_signal(child, deadline, Child::kill)
}

fn reap_pending_guardian_with_signal(
    mut child: Child,
    deadline: Instant,
    mut signal: impl FnMut(&mut Child) -> io::Result<()>,
) -> Result<ExitStatus, RuntimeError> {
    match inspect_pending_guardian(&mut child, deadline, &mut signal) {
        Ok(status) => Ok(status),
        Err(cleanup) => {
            let mut failures = vec![cleanup];
            retain_or_finish_pending_guardian(child, None, &mut failures);
            Err(collapse_failures(failures))
        }
    }
}

// The original owner must keep Child borrowed during inspection. A caller
// with a previously authenticated group can then transfer the *pair* after
// the group cleanup result is known. No observer can create kill authority.
fn inspect_pending_guardian(
    child: &mut Child,
    deadline: Instant,
    signal: &mut impl FnMut(&mut Child) -> io::Result<()>,
) -> Result<ExitStatus, RuntimeError> {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if Instant::now() < deadline => std::thread::yield_now(),
            Ok(None) => {
                let mut failures = vec![lifecycle_error(
                    "macOS guardian rejected-registration cleanup deadline",
                    io::Error::new(
                        io::ErrorKind::TimedOut,
                        "guardian did not exit after host EOF",
                    ),
                )];
                if let Err(source) = signal(child)
                    && source.kind() != io::ErrorKind::InvalidInput
                {
                    failures.push(lifecycle_error(
                        "macOS guardian rejected-registration process kill",
                        source,
                    ));
                }
                return Err(collapse_failures(failures));
            }
            Err(source) => {
                return Err(lifecycle_error(
                    "macOS guardian rejected-registration process inspection",
                    source,
                ));
            }
        }
    }
}

fn retain_or_finish_pending_guardian(
    child: Child,
    group: Option<GroupIdentity>,
    failures: &mut Vec<RuntimeError>,
) {
    let mut child = child;
    match child.try_wait() {
        Ok(Some(_)) if group.is_none() => return,
        Ok(Some(_) | None) => {}
        Err(source) => failures.push(lifecycle_error(
            "macOS guardian rejected-registration final inspection",
            source,
        )),
    }
    if let Err(error) = retain_registered_guardian(child, group) {
        failures.push(error);
    }
}

pub(super) fn reject_host_registration_attested(
    mut child: Child,
    liveness_writer: ChildStdin,
    group: GroupIdentity,
    error: RuntimeError,
) -> RuntimeError {
    drop(liveness_writer);
    let mut failures = vec![error];
    let deadline = Instant::now() + GUARDIAN_SHUTDOWN_DEADLINE;
    match inspect_pending_guardian(&mut child, deadline, &mut Child::kill) {
        Ok(status) if status.success() => {}
        Ok(status) => failures.push(lifecycle_error(
            "macOS guardian rejected-registration wait",
            io::Error::other(format!(
                "guardian exited unsuccessfully during registration cleanup: {status}"
            )),
        )),
        Err(cleanup) => failures.push(cleanup),
    }
    let retained_group = match terminate_attested_group(group) {
        Ok(()) => None,
        Err(cleanup) => {
            failures.push(cleanup);
            Some(group)
        }
    };
    // Keep original Child and failed enrolled group together even if direct
    // child is already reaped. No second observer may adopt a sampled PGID.
    retain_or_finish_pending_guardian(child, retained_group, &mut failures);
    collapse_failures(failures)
}

pub(super) fn reject_host_registration(
    child: Child,
    liveness_writer: ChildStdin,
    error: RuntimeError,
) -> RuntimeError {
    drop(liveness_writer);
    let mut failures = vec![error];
    match reap_pending_guardian(child) {
        Ok(status) if status.success() => {}
        Ok(status) => {
            failures.push(lifecycle_error(
                "macOS guardian rejected-registration wait",
                io::Error::other(format!(
                    "guardian exited unsuccessfully during registration cleanup: {status}"
                )),
            ));
        }
        Err(cleanup) => failures.push(cleanup),
    }
    // No untrusted numeric PID belongs in this pre-registration cleanup API.
    // Post-enrollment rejection runs its separate birth-attested group cleanup.
    collapse_failures(failures)
}

#[cfg(test)]
mod pending_guardian_custodian_tests {
    use super::*;
    use rustix::process::{WaitId, WaitIdOptions};
    use std::os::unix::process::CommandExt as _;
    use std::process::Command;
    use std::time::Duration;

    // Native mutant cleanup stays with the exact process-owned Child handle
    // already transferred to the custodian. The saved PID is only a lookup
    // key; never use it to mint signal authority or call kill(pid, ...).
    struct PendingNativeChildRescue(u32);

    impl Drop for PendingNativeChildRescue {
        fn drop(&mut self) {
            let Some(owner) = PENDING_GUARDIAN_CUSTODIAN.get() else {
                return;
            };
            let original = {
                let children = lock_pending(&owner.children);
                children
                    .iter()
                    .find(|entry| {
                        lock_pending(entry).as_ref().is_some_and(|child| {
                            child.group.is_none() && child.child.id() == self.0
                        })
                    })
                    .cloned()
            };
            let Some(original) = original else {
                return; // the custodian has already reaped and released it
            };
            let mut guard = lock_pending(&original);
            let Some(original) = guard.as_mut() else {
                return;
            };
            if !matches!(original.child.try_wait(), Ok(None)) {
                return;
            }
            // This is the very same Child minted by Command::spawn, now
            // retained inside the custodian. No sampled PID is signaled.
            original
                .child
                .kill()
                .expect("test rescue kills its original retained Child");
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                match original.child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < deadline => std::thread::yield_now(),
                    other => panic!("test rescue cannot reap its original Child: {other:?}"),
                }
            }
        }
    }

    #[test]
    fn denied_direct_child_kill_keeps_owned_custody_and_bounds_return() {
        let mut command = Command::new("/bin/sleep");
        // The child must remain alive beyond BOTH the oracle's two-second
        // wait and the original five-second cleanup clock. A natural exit
        // can never pass this test when the custodian's kill is removed.
        command.arg("30").process_group(0);
        let child = command
            .spawn()
            .expect("native uncooperative owned Guardian");
        let original = observe_group_identity(child.id())
            .expect("real kernel birth of original directly owned child");
        let _rescue = PendingNativeChildRescue(original.pid);
        let begun = Instant::now();
        let expired = begun
            .checked_sub(Duration::from_millis(1))
            .expect("valid past clock");
        let failure = reap_pending_guardian_with_signal(child, expired, |_| {
            Err(io::Error::from_raw_os_error(libc::EPERM))
        })
        .expect_err("initial denied direct-child signal must preserve failure");
        let rendered = failure.to_string();
        assert!(rendered.contains("cleanup deadline"), "{rendered}");
        assert!(rendered.contains("process kill"), "{rendered}");
        assert!(
            begun.elapsed() < Duration::from_secs(1),
            "failed Child::kill must not enter blocking Child::wait"
        );
        let reap_deadline = Instant::now() + Duration::from_secs(2);
        let pid = rustix::process::Pid::from_raw(
            i32::try_from(original.pid).expect("native process id fits i32"),
        )
        .expect("nonzero owned process id");
        loop {
            // WNOWAIT is read-only: this test cannot steal the Child from
            // the custodian or manufacture a replacement signal owner.
            let reaped = matches!(
                rustix::process::waitid(
                    WaitId::Pid(pid),
                    WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
                ),
                Err(rustix::io::Errno::CHILD)
            );
            if reaped {
                assert_ne!(
                    observe_group_identity(original.pid).ok(),
                    Some(original),
                    "kernel birth must no longer identify the original Guardian"
                );
                break;
            }
            assert!(
                Instant::now() < reap_deadline,
                "process-lifetime custodian must kill and reap the exact original Child"
            );
            std::thread::yield_now();
        }
    }
}
