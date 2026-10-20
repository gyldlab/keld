//! Opt-in two-launch KEL140 real-pointer Quit diagnostics.
//! Debug text never grants process or signal authority. The exact prearmed
//! kernel subscriptions are independent of the public Bun and HTTP receipts.
use super::{
    Policy, ProcessFamily, PublicFsProject, QuitBodyReceipt, run_pointer_with_causal_receipt,
    run_pointer_with_correlated_receipts,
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
) -> Option<PointerKernelExits> {
    observation_succeeded.then(|| {
        PointerKernelExits::arm(host, family.expect("native-attested real pointer family"))
    })
}

pub(super) fn assert_selected_original_exits(exits: Option<PointerKernelExits>) {
    if let Some(exits) = exits {
        exits.assert_original_exits();
    }
}

impl PointerKernelExits {
    pub(super) fn arm(host: u32, family: ProcessFamily) -> Self {
        // A kernel event already queued before the parent releases /quit is
        // not evidence of a successful *post*-Quit shutdown.
        let mut watchers =
            [host, family.guardian, family.bun, family.descendant].map(ProcessExitObserver::arm);
        for watcher in &mut watchers {
            assert!(
                matches!(watcher.try_poll_exit(), Ok(None)),
                "original kernel exit witness already terminal before native Quit"
            );
        }
        Self {
            watchers,
            phases: [ExitPhase::NoEvent; 4],
        }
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

    /// The selected real Host's exit was established by `Child::try_wait`,
    /// independently of these exact kernel event receipts. All other statuses
    /// also derive from the original prearmed kernel subscriptions.
    pub(super) fn assert_original_exits(self) {
        let [host, guardian, bun, _] = self.watchers.map(ProcessExitObserver::wait);
        assert!(
            host.success() && guardian.success() && bun.success(),
            "original Host/Guardian/Bun exit statuses were not clean"
        );
        // The held descendant may die by the Guardian's owned signal. Its
        // exact NOTE_EXITSTATUS still matters; no numeric PID is authority.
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
fn real_pointer_native_correlated_reply_and_original_kernel_exits() {
    // This additional original-product scenario keeps the two-launch stock
    // selector untouched. A second independent native nonce ACK comes ONLY
    // after the real Bun awaited the actual correlated app.quit() reply.
    // The original Host Child still must exit under its unchanged 20s clock.
    let fixture = PublicFsProject::new(Policy::Narrow);
    let mut body = QuitBodyReceipt::arm();
    let mut reply = QuitBodyReceipt::arm();
    let evidence = run_pointer_with_correlated_receipts(&fixture, 0, &mut body, &mut reply);
    body.assert_verified();
    reply.assert_verified();
    let result = evidence
        .reports
        .iter()
        .find(|record| record["phase"] == "page-result")
        .expect("same original pointer's native permitted/denied result");
    assert_eq!(result["trusted"], true);
    assert_eq!(result["requests"].as_array().map(Vec::len), Some(3));
    assert_eq!(result["outcomes"].as_array().map(Vec::len), Some(3));
}

#[test]
fn pointer_causal_clock_preserves_original_twenty_second_host_bound() {
    assert_eq!(EVENT_DEADLINE.as_secs(), 20);
}
