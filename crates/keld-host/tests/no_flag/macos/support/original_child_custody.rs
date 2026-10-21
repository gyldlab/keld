//! Test-process-local, fail-closed custodian for exact original Child.
//! This avoids unbounded Drop wait after ineffective kill and retains owner
//! identity. It does not survive the test-runner death: not product custody.
use std::io;
use std::process::Child;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::Duration;

type Slot = Arc<Mutex<Option<Child>>>;

struct Custodian {
    children: Mutex<Vec<Slot>>,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
}
static CUSTODIAN: OnceLock<Arc<Custodian>> = OnceLock::new();

fn owned_lock<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Only the original Child may signal. Failed kill/wait inspection retains it,
/// never reconstructing a new authority from a numeric PID.
pub(crate) fn disposition_of_original_child(child: &mut Option<Child>) {
    disposition_with_signal(child, Child::kill);
}

fn disposition_with_signal(
    child: &mut Option<Child>,
    mut signal: impl FnMut(&mut Child) -> io::Result<()>,
) {
    let Some(mut original) = child.take() else {
        return;
    };
    // An inspection failure (including ECHILD) does NOT authorize a signal:
    // the original PID may already have been reaped outside this Child.
    match original.try_wait() {
        Ok(Some(_)) => return,
        Ok(None) => {
            let _ = signal(&mut original);
            if matches!(original.try_wait(), Ok(Some(_))) {
                return;
            }
        }
        Err(_) => {} // Preserve exact Child, but do not signal uncertain PID.
    }
    let keeper = CUSTODIAN.get_or_init(|| {
        Arc::new(Custodian {
            children: Mutex::new(Vec::new()),
            worker: Mutex::new(None),
        })
    });
    owned_lock(&keeper.children).push(Arc::new(Mutex::new(Some(original))));
    let mut worker = owned_lock(&keeper.worker);
    if worker.as_ref().is_some_and(thread::JoinHandle::is_finished) {
        // This join is proven nonblocking by is_finished; a panicked reaper
        // must never prevent new original-Child custody from restarting it.
        if let Some(completed) = worker.take() {
            let _ = completed.join();
        }
    }
    if worker.is_none() {
        let owner = Arc::clone(keeper);
        // On thread spawn failure the original Child stays in static custody.
        if let Ok(handle) = thread::Builder::new()
            .name("keld-macos-fixture-child-custodian".into())
            .spawn(move || run_custodian(&owner))
        {
            *worker = Some(handle);
        }
    }
}

fn run_custodian(owner: &Custodian) {
    loop {
        let slots = owned_lock(&owner.children).clone();
        for slot in &slots {
            let mut child = owned_lock(slot);
            let Some(original) = child.as_mut() else {
                continue;
            };
            match original.try_wait() {
                Ok(Some(_)) => *child = None,
                Ok(None) => {
                    let _ = original.kill();
                }
                Err(_) => {}
            }
        }
        owned_lock(&owner.children)
            .retain(|slot| slot.try_lock().map_or(true, |child| child.is_some()));
        // Only fixture housekeeping. No product deadline changes.
        thread::sleep(Duration::from_millis(25));
    }
}

#[cfg(test)]
struct RetainedChildRescue(u32);

#[cfg(test)]
impl Drop for RetainedChildRescue {
    fn drop(&mut self) {
        let Some(keeper) = CUSTODIAN.get() else {
            return;
        };
        let slot = owned_lock(&keeper.children)
            .iter()
            .find(|slot| {
                owned_lock(slot)
                    .as_ref()
                    .is_some_and(|child| child.id() == self.0)
            })
            .cloned();
        let Some(slot) = slot else { return };
        let mut owner = owned_lock(&slot);
        if let Some(child) = owner.as_mut() {
            let _ = child.kill();
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if std::time::Instant::now() < deadline => thread::yield_now(),
                    _ => return, // Keep exact original Child statically retained.
                }
            }
            *owner = None;
        }
    }
}

#[cfg(test)]
#[test]
fn initially_refused_original_child_kill_is_reaped_by_retained_custodian() {
    use crate::support::process::ProcessExitObserver;
    use std::os::unix::process::ExitStatusExt as _;
    use std::process::{Command, Stdio};
    use std::time::Instant;

    let original = Command::new("/bin/sleep")
        .arg("30")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("original long-lived native fixture Child");
    let pid = original.id();
    let mut kernel_exit =
        ProcessExitObserver::try_arm(pid).expect("arm exact original process before cleanup");
    let _rescue = RetainedChildRescue(pid);
    let mut owner = Some(original);
    let started = Instant::now();
    disposition_with_signal(&mut owner, |_| Err(io::Error::from_raw_os_error(1)));
    assert!(owner.is_none(), "original Child must be handed over");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "denied native cleanup must not enter blocking Child.wait"
    );
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let observed = kernel_exit.try_poll_exit().expect("original kernel status");
        if observed.is_some_and(|status| status.signal() == Some(9)) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "original retained child must receive eventual native cleanup"
        );
        thread::yield_now();
    }
    // A kernel exit event alone is not proof of reaping. The custodian only
    // releases a slot after its original Child.try_wait returned Some(status).
    // This catches the kill-but-never-wait mutant before test-side rescue.
    let reap_deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let unreaped = CUSTODIAN.get().is_some_and(|keeper| {
            owned_lock(&keeper.children).iter().any(|slot| {
                owned_lock(slot)
                    .as_ref()
                    .is_some_and(|child| child.id() == pid)
            })
        });
        if !unreaped {
            break;
        }
        assert!(
            Instant::now() < reap_deadline,
            "original Child was killed but not reaped by the custodian"
        );
        thread::yield_now();
    }
    // Slot removal is an internal statement, not independent kernel proof.
    // Darwin waitid reports ECHILD only after the actual original OS parent
    // has reaped this exact test child. WNOWAIT cannot create a test-side reap.
    unsafe extern "C" {
        fn waitid(
            id_type: std::ffi::c_int,
            id: u32,
            info: *mut std::ffi::c_void,
            flags: std::ffi::c_int,
        ) -> std::ffi::c_int;
    }
    let mut info = [0_u64; 16]; // SDK siginfo_t aligned native storage.
    // SAFETY: P_PID=1, WEXITED=4, WNOHANG=1, WNOWAIT=32 are the macOS SDK
    // constants; buffer is aligned and large enough for Darwin siginfo_t.
    // This only observes the test's originally spawned Child, never signals.
    let status = unsafe { waitid(1, pid, info.as_mut_ptr().cast(), 4 | 1 | 32) };
    assert_eq!(status, -1, "original Child must already be reaped");
    assert_eq!(
        io::Error::last_os_error().raw_os_error(),
        Some(10), // macOS SDK ECHILD
        "native ECHILD proves product-side original Child reap"
    );
}

/// A different waiter consuming this very original test Child's status must
/// never mint fresh signal authority from the Child's now-stale numeric PID.
/// This test uses waitpid only on the exact subprocess it originally spawned;
/// no unrelated OS process or group can receive a signal.
#[cfg(test)]
#[test]
fn externally_reaped_original_child_never_authorizes_another_signal() {
    use std::cell::Cell;
    use std::process::{Command, Stdio};
    use std::time::Instant;

    unsafe extern "C" {
        fn waitpid(
            pid: std::ffi::c_int,
            status: *mut std::ffi::c_int,
            flags: std::ffi::c_int,
        ) -> std::ffi::c_int;
    }
    let original = Command::new("/usr/bin/true")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn actual original test Child");
    let pid = i32::try_from(original.id()).expect("native child PID fits");
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut status = 0_i32;
    loop {
        // SAFETY: waitpid is a nonblocking original-parent status operation
        // only for the test's own exact spawned Child, never a signal action.
        let observed = unsafe { waitpid(pid, &raw mut status, 1) }; // WNOHANG
        if observed == pid {
            break;
        }
        assert!(observed == 0 && Instant::now() < deadline);
        thread::yield_now();
    }
    let signaled = Cell::new(false);
    let mut child = Some(original);
    disposition_with_signal(&mut child, |_| {
        signaled.set(true);
        Ok(())
    });
    assert!(
        !signaled.get(),
        "externally reaped PID granted signal authority"
    );
    assert!(child.is_none(), "uncertain original Child must be retained");

    // Disarm the known-already-reaped test Child from the process-local keeper.
    // Its OS wait was performed above; no native cleanup is needed here.
    let keeper = CUSTODIAN.get().expect("uncertain original Child custody");
    let slot = owned_lock(&keeper.children)
        .iter()
        .find(|slot| {
            owned_lock(slot)
                .as_ref()
                .is_some_and(|child| child.id() == u32::try_from(pid).unwrap_or(0))
        })
        .cloned()
        .expect("original Child retained after external wait");
    *owned_lock(&slot) = None;
}
