//! Opt-in two-launch KEL140 real-pointer Quit diagnostics.
//! Debug text never grants process or signal authority. The exact prearmed
//! kernel subscriptions are independent of the public Bun and HTTP receipts.
use super::{
    Policy, ProcessFamily, PublicFsProject, QuitBodyReceipt, run_pointer_with_causal_receipt,
};
use crate::support::EVENT_DEADLINE;
use crate::support::process::ProcessExitObserver;
use std::time::Instant;

#[derive(Clone, Copy)]
enum ExitPhase {
    NoEvent,
    Observed,
    Unproved,
}

impl ExitPhase {
    fn label(self) -> &'static str {
        match self {
            Self::NoEvent => "no_kernel_event",
            Self::Observed => "original_kernel_exit_observed",
            Self::Unproved => "kernel_read_unproved",
        }
    }
}

/// Holds kernel subscriptions to the original four OS-attested processes;
/// these cannot be used for signaling or birth/permission decisions.
pub(super) struct PointerKernelExits {
    watchers: [ProcessExitObserver; 4],
    phases: [ExitPhase; 4],
}

pub(super) fn arm_selected_original_pointer(
    observation_succeeded: bool,
    host: u32,
    family: Option<ProcessFamily>,
) -> Option<Result<PointerKernelExits, &'static str>> {
    observation_succeeded.then(|| {
        family
            .ok_or("original pointer process family was not admitted")
            .and_then(|family| PointerKernelExits::try_arm(host, family))
    })
}

pub(super) fn assert_selected_original_exits(
    exits: Option<Result<PointerKernelExits, &'static str>>,
) {
    if let Some(exits) = exits {
        exits
            .expect("original pointer kernel witness could not arm before Quit")
            .assert_original_exits();
    }
}

impl PointerKernelExits {
    pub(super) fn try_arm(host: u32, family: ProcessFamily) -> Result<Self, &'static str> {
        // A kernel event already queued before the parent releases /quit is
        // not evidence of a successful *post*-Quit shutdown.
        let [host, guardian, bun, descendant] =
            [host, family.guardian, family.bun, family.descendant]
                .map(ProcessExitObserver::try_arm);
        let mut watchers = [
            host.map_err(|_| "original Host kernel watcher registration refused")?,
            guardian.map_err(|_| "original Guardian kernel watcher registration refused")?,
            bun.map_err(|_| "original Bun kernel watcher registration refused")?,
            descendant.map_err(|_| "original descendant kernel watcher registration refused")?,
        ];
        for watcher in &mut watchers {
            match watcher.try_poll_exit() {
                Ok(None) => {}
                Ok(Some(_)) => return Err("original kernel exit occurred before native Quit"),
                Err(_) => return Err("original kernel watcher pre-Quit read failed"),
            }
        }
        Ok(Self {
            watchers,
            phases: [ExitPhase::NoEvent; 4],
        })
    }

    /// Called only while the original Host Child is retained by its actual
    /// deadline-bounded wait. Once kernel observation fails it stays unproved.
    pub(super) fn poll(&mut self, deadline: Instant) {
        for (phase, watcher) in self.phases.iter_mut().zip(self.watchers.iter_mut()) {
            if !matches!(phase, ExitPhase::NoEvent) {
                continue;
            }
            *phase = if Instant::now() >= deadline {
                ExitPhase::Unproved
            } else {
                let observed = watcher.try_poll_exit();
                if Instant::now() >= deadline {
                    ExitPhase::Unproved
                } else {
                    match observed {
                        Ok(Some(_)) => ExitPhase::Observed,
                        Ok(None) => ExitPhase::NoEvent,
                        Err(_) => ExitPhase::Unproved,
                    }
                }
            };
        }
    }

    pub(super) fn stages(&self) -> [&'static str; 4] {
        self.phases.map(ExitPhase::label)
    }

    /// Every required event must already have been read before the original
    /// Host wait clock expired. Reads made after this point cannot mint proof.
    /// The Host Child's actual exit/reap is independently checked by its owner.
    fn verified_exits(mut self) -> Result<[std::process::ExitStatus; 4], &'static str> {
        if !self
            .phases
            .iter()
            .all(|phase| matches!(phase, ExitPhase::Observed))
        {
            return Err("missing original kernel exit event within Host20");
        }
        // Observed phases are backed by the ProcessExitObserver's cached
        // NOTE_EXITSTATUS. These reads cannot wait or start a new clock.
        let [host, guardian, bun, descendant] = self
            .watchers
            .each_mut()
            .map(ProcessExitObserver::try_poll_exit);
        let [host, guardian, bun, descendant] = [
            host.map_err(|_| "cached Host exit status invalid")?
                .ok_or("cached Host exit status absent")?,
            guardian
                .map_err(|_| "cached Guardian exit status invalid")?
                .ok_or("cached Guardian exit status absent")?,
            bun.map_err(|_| "cached Bun exit status invalid")?
                .ok_or("cached Bun exit status absent")?,
            descendant
                .map_err(|_| "cached descendant exit status invalid")?
                .ok_or("cached descendant exit status absent")?,
        ];
        Ok([host, guardian, bun, descendant])
    }

    pub(super) fn assert_original_exits(self) {
        let [host, guardian, bun, descendant] = self
            .verified_exits()
            .expect("original kernel exit receipts missing within Host20");
        assert!(
            host.success() && guardian.success() && bun.success(),
            "original Host/Guardian/Bun exit statuses were not clean"
        );
        // The held descendant may die by the Guardian's owned signal. Its
        // exact NOTE_EXITSTATUS was required above; its code need not be zero.
        let _ = descendant;
    }
}

#[cfg(test)]
mod native_negative_controls {
    use super::*;
    use crate::support::control::wait_child_output;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::process::{Child, Command, Stdio};

    /// All four children retain an original native Child until reaped. Each
    /// blocks on its own stdin; no GUI, process discovery, signal by PID or
    /// background worker is needed to release the negative controls.
    struct HeldProcess(Option<Child>);

    impl HeldProcess {
        fn new() -> Self {
            let child = Command::new("/bin/sh")
                .args(["-c", "IFS= read -r line; exit 0"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("native blocked child");
            Self(Some(child))
        }

        fn pid(&self) -> u32 {
            self.0.as_ref().expect("retained original Child").id()
        }

        fn release(&mut self) {
            let child = self.0.as_mut().expect("retained original Child");
            drop(child.stdin.take().expect("only stdin release authority"));
            assert!(child.wait().expect("reap exact original Child").success());
        }

        fn release_with_bounded_output(&mut self) {
            let mut child = self.0.take().expect("transfer original Child to Host wait");
            drop(child.stdin.take().expect("release test Host stdin"));
            assert!(wait_child_output(child, EVENT_DEADLINE).status.success());
        }
    }

    impl Drop for HeldProcess {
        fn drop(&mut self) {
            if let Some(child) = self.0.as_mut() {
                if child.try_wait().ok().flatten().is_none() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        }
    }

    fn blocked_family() -> [HeldProcess; 4] {
        std::array::from_fn(|_| HeldProcess::new())
    }

    fn watch(children: &[HeldProcess; 4]) -> PointerKernelExits {
        PointerKernelExits::try_arm(
            children[0].pid(),
            ProcessFamily {
                guardian: children[1].pid(),
                bun: children[2].pid(),
                descendant: children[3].pid(),
            },
        )
        .expect("kernel registered all four original live children")
    }

    #[test]
    fn original_native_kernel_receipts_pass_before_single_live_deadline() {
        let mut children = blocked_family();
        let mut witness = watch(&children);
        let deadline = Instant::now() + EVENT_DEADLINE;
        for child in &mut children {
            child.release();
        }
        // A reaped child may deliver its registered NOTE_EXITSTATUS on a later
        // scheduling turn. Await the independent kernel event, not a timing
        // assumption about wait() synchronizing delivery to another kqueue.
        loop {
            witness.poll(deadline);
            if witness
                .phases
                .iter()
                .all(|phase| matches!(phase, ExitPhase::Observed))
            {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "four original kernel events missed the same native deadline"
            );
            std::thread::yield_now();
        }
        witness.assert_original_exits();
    }

    #[test]
    fn native_late_exits_cannot_renew_expired_host_clock() {
        let mut children = blocked_family();
        let mut witness = watch(&children);
        let expired_host_deadline = Instant::now();
        for child in &mut children {
            child.release();
        }
        // Independently prove that every late native NOTE_EXITSTATUS actually
        // exists and is cached. The old fresh-5-second wait would now return
        // four clean statuses and falsely accept them. These reads deliberately
        // DO NOT advance the production witness phases.
        let observation_kill_switch = Instant::now() + EVENT_DEADLINE;
        for watcher in &mut witness.watchers {
            loop {
                if watcher
                    .try_poll_exit()
                    .expect("real late kernel observation")
                    .is_some()
                {
                    break;
                }
                assert!(
                    Instant::now() < observation_kill_switch,
                    "late kernel status did not arrive for negative-control oracle"
                );
                std::thread::yield_now();
            }
        }
        witness.poll(expired_host_deadline);
        assert!(
            witness
                .phases
                .iter()
                .all(|phase| matches!(phase, ExitPhase::Unproved))
        );
        // Simulate a buggy caller offering a new timeout after Host20.
        // The original terminal phases cannot be reset by a fresh timestamp.
        witness.poll(Instant::now() + EVENT_DEADLINE);
        assert!(
            catch_unwind(AssertUnwindSafe(|| witness.assert_original_exits())).is_err(),
            "production acceptance must reject clean kernel statuses first observed after Host20"
        );
    }

    #[test]
    fn native_missing_descendant_event_cannot_be_accepted() {
        let mut children = blocked_family();
        let mut witness = watch(&children);
        let deadline = Instant::now() + EVENT_DEADLINE;
        for child in &mut children[..3] {
            child.release();
        }
        loop {
            witness.poll(deadline);
            if witness.phases[..3]
                .iter()
                .all(|phase| matches!(phase, ExitPhase::Observed))
            {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "independent Host/Guardian/Bun native events missing"
            );
            std::thread::yield_now();
        }
        assert!(matches!(witness.phases[3], ExitPhase::NoEvent));
        assert!(
            catch_unwind(AssertUnwindSafe(|| witness.assert_original_exits())).is_err(),
            "three good statuses cannot substitute for a live original descendant"
        );
    }

    #[test]
    fn refused_native_registration_retains_child_for_bounded_host_wait() {
        let mut host = HeldProcess::new();
        let mut dead = Command::new("/usr/bin/true")
            .spawn()
            .expect("native short-lived registration target");
        let dead_pid = dead.id();
        assert!(
            dead.wait()
                .expect("reap dead registration target")
                .success()
        );
        let family = ProcessFamily {
            guardian: dead_pid,
            bun: dead_pid,
            descendant: dead_pid,
        };
        let refused = PointerKernelExits::try_arm(host.pid(), family);
        assert!(
            refused.is_err(),
            "kernel must refuse registration of already reaped process"
        );
        assert!(
            host.0
                .as_mut()
                .expect("retained original Host")
                .try_wait()
                .expect("native Host still owned")
                .is_none(),
            "failed watcher registration must leave original Host alive and owned"
        );
        host.release_with_bounded_output();
        assert!(
            catch_unwind(AssertUnwindSafe(|| assert_selected_original_exits(Some(
                refused
            ))))
            .is_err(),
            "registration refusal must reject after original Child reap"
        );
    }
}

#[test]
fn opt_in_two_real_pointer_narrow_quits_have_native_body_and_kernel_receipts() {
    let fixture = PublicFsProject::new(Policy::Narrow);
    for launch in 0..2 {
        let mut receipt = QuitBodyReceipt::arm();
        let evidence = run_pointer_with_causal_receipt(&fixture, launch, &mut receipt);
        receipt.assert_verified();
        let result = evidence
            .reports
            .iter()
            .find(|record| record["phase"] == "page-result")
            .expect("real trusted pointer result before native Quit");
        assert_eq!(result["trusted"], true);
        assert_eq!(result["requests"].as_array().map(Vec::len), Some(3));
        assert_eq!(result["outcomes"].as_array().map(Vec::len), Some(3));
    }
}

#[test]
fn pointer_causal_clock_preserves_original_twenty_second_host_bound() {
    assert_eq!(EVENT_DEADLINE.as_secs(), 20);
}
