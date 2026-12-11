//! Normal retirement stages fixed terminals before the canonical revocation cut.
//! The retired link, charged receipts and five payload-free observations remain
//! with this synchronous source until actual writes quiesce and that exact link closes.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};
use std::task::Poll;
use std::time::Instant;

use super::exact_target;
use super::tail::AcceptedTail;
use crate::app_session::primary_writer::{
    self, ControlMessage, PreparedFrame, Reservation, RetirementWrites, WriteCompletion,
    WriteObservation, WriteReceipt, WriterLink,
};
use crate::app_session::{
    ActivePrimaryGeneration, CorrelationId, FS_CHANNEL, FsDispatchSession, FsTerminalWrite,
    HOST_ANSWER_BUDGET, HostAppError, LIFECYCLE_CHANNEL, PendingFsCall, PrimaryRouterHandle,
    RetiredPrimaryLink, app_detail, append_app_cleanup, collapse_app_results,
};

/// The enclosing existing owner chooses a live revocation or its already
/// accepted tail. This carries no independent permission; every cut rechecks it.
enum RetirementScope<'a> {
    Live(&'a Arc<WriterLink>),
    Direct(&'a Arc<WriterLink>),
    Tail(&'a AcceptedTail),
}
impl RetirementScope<'_> {
    fn target(&self) -> &Arc<WriterLink> {
        match self {
            Self::Live(target) | Self::Direct(target) => target,
            Self::Tail(tail) => &tail.target,
        }
    }
    fn owns_record(&self, router: &PrimaryRouterHandle, active: &ActivePrimaryGeneration) -> bool {
        match self {
            Self::Live(target) | Self::Direct(target) => {
                router.shutdown.is_running() && exact_target(active, target)
            }
            Self::Tail(tail) => tail.matches(router, active),
        }
    }
    fn matches(&self, router: &PrimaryRouterHandle, active: &ActivePrimaryGeneration) -> bool {
        self.owns_record(router, active)
            && match self {
                Self::Live(_) | Self::Direct(_) => !active.reader_stop.load(Ordering::Acquire),
                Self::Tail(_) => true,
            }
    }
    fn reserve(
        &self,
        router: &PrimaryRouterHandle,
        deadline: Instant,
    ) -> Result<Reservation, HostAppError> {
        match self {
            Self::Live(target) | Self::Direct(target) => router.reserve_primary_retirement_control(
                target.caller(),
                deadline,
                "fixed primary retirement reservation",
            ),
            Self::Tail(_) => router
                .reserve_primary_tail_control(deadline, "fixed primary retirement reservation"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PendingTerminals {
    fs: Option<PendingFsCall>,
    quit: Option<CorrelationId>,
    dialog: Option<CorrelationId>,
}

struct Snapshot {
    target: Arc<WriterLink>,
    fs: Option<Arc<FsDispatchSession>>,
    pending: PendingTerminals,
}

struct PreparedRetirement {
    snapshot: Snapshot,
    fixed: [Option<PreparedFrame>; 3],
}

pub(in crate::app_session) struct RetirementDrain {
    link: RetiredPrimaryLink,
    receipts: [Option<WriteReceipt>; 3],
    writes: RetirementWrites,
    fs: Option<(Arc<FsDispatchSession>, PendingFsCall)>,
}

impl PrimaryRouterHandle {
    pub(in crate::app_session) fn retire_generation_with_writer(
        &self,
        attempt: u32,
    ) -> Result<(), HostAppError> {
        self.await_retirement(self.start_generation_retirement(attempt, false)?)
    }

    pub(in crate::app_session) fn start_direct_retirement(
        &self,
        attempt: u32,
    ) -> Result<Poll<()>, HostAppError> {
        self.start_generation_retirement(attempt, true)
    }

    fn start_generation_retirement(
        &self,
        attempt: u32,
        direct: bool,
    ) -> Result<Poll<()>, HostAppError> {
        // Numeric Revoked belongs only to the trusted generation owner here.
        // Every unlocked preparation/wait keeps this exact captured A link.
        let target = {
            let _transition = self.shutdown.transition_guard();
            if !self.shutdown.is_running() {
                return Ok(Poll::Ready(()));
            }
            let current = self
                .current
                .lock()
                .map_err(|_| app_detail("primary retirement capture", "current lock poisoned"))?;
            let Some(active) = current.as_ref().filter(|active| active.attempt == attempt) else {
                return Ok(Poll::Ready(()));
            };
            active.writer_link.as_ref().map(Arc::clone).ok_or_else(|| {
                app_detail(
                    "primary retirement capture",
                    "original writer link is unavailable",
                )
            })?
        };
        self.retire_exact_link_with_writer(if direct {
            RetirementScope::Direct(&target)
        } else {
            RetirementScope::Live(&target)
        })
    }

    /// The caller has stopped this exact reader under the original role fence.
    /// This refusal owns no new terminal; already admitted records drain to A.
    pub(in crate::app_session) fn retire_exact_link_after_protocol_refusal(
        &self,
        target: &Arc<WriterLink>,
    ) -> Result<(), HostAppError> {
        self.await_retirement(self.retire_scope_without_terminals(&RetirementScope::Live(target))?)
    }

    pub(super) fn retire_accepted_tail_with_writer(
        &self,
        tail: &AcceptedTail,
    ) -> Result<(), HostAppError> {
        self.await_retirement(self.retire_exact_link_with_writer(RetirementScope::Tail(tail))?)
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "Consume the captured retirement scope once across its actual drain and terminal operations."
    )]
    fn retire_exact_link_with_writer(
        &self,
        scope: RetirementScope<'_>,
    ) -> Result<Poll<()>, HostAppError> {
        let deadline = Instant::now() + HOST_ANSWER_BUDGET;
        self.prepare_and_cut_retirement(&scope, deadline)
            .map_err(|primary| {
                // Synchronous sources have already finished. A direct source keeps
                // its drain in the transition for the owner exit or router join.
                let cleanup = self.retire_scope_without_terminals(&scope).map(|_| ());
                append_app_cleanup(primary, [cleanup])
            })
    }

    fn prepare_and_cut_retirement(
        &self,
        scope: &RetirementScope<'_>,
        deadline: Instant,
    ) -> Result<Poll<()>, HostAppError> {
        loop {
            if Instant::now() >= deadline {
                return Err(app_detail(
                    "primary retirement",
                    "the original terminal deadline expired",
                ));
            }
            let Some(snapshot) = self.capture_retirement(scope)? else {
                return self.retire_scope_without_terminals(scope);
            };
            let prepared = self.prepare_retirement(snapshot, deadline, scope)?;
            #[cfg(test)]
            self.hold_retirement_prepared_for_test()?;
            if let Some(cut) = self.cut_retirement(prepared, scope)? {
                return cut.finish_source();
            }
            // Only never-admitted metadata changed; no effect is retried and
            // the original absolute budget remains unchanged.
        }
    }

    /// A stopped ordinary role cannot publish new terminals, but its trusted
    /// revocation still removes exact A. A different accepted terminal owner or
    /// successor must retain its own custody. Earlier admitted A frames keep
    /// their original deadlines and charges until actual physical completion.
    fn retire_scope_without_terminals(
        &self,
        scope: &RetirementScope<'_>,
    ) -> Result<Poll<()>, HostAppError> {
        let drain = {
            let mut transition = self.shutdown.transition_guard();
            let mut current = self
                .current
                .lock()
                .map_err(|_| app_detail("primary retirement cleanup", "current lock poisoned"))?;
            if current
                .as_ref()
                .is_none_or(|active| !scope.owns_record(self, active))
            {
                return Ok(Poll::Ready(()));
            }
            let (writes, snapshot) = scope
                .target()
                .retirement_writes(self.primary_writer.as_ref());
            self.retire_pending_ready_locked(&mut transition, scope.target().caller());
            let link = self
                .revoke_current_generation_locked(
                    &mut current,
                    scope.target().caller().attempt,
                    "application call retired without a fresh terminal publication",
                    None,
                )?
                .ok_or_else(|| {
                    app_detail("primary retirement cleanup", "exact original disappeared")
                })?;
            RetirementCut::publish(
                RetirementDrain {
                    link,
                    receipts: [None, None, None],
                    writes,
                    fs: None,
                },
                scope,
                &mut transition,
                snapshot.map_err(|error| error.into_host_error("primary retirement cleanup drain")),
            )
        };
        // Canonical revocation and its current/transition guards have ended.
        // This is not retirement completion: the same admitted writes still drain below.
        drain.finish_source()
    }

    #[cfg(test)]
    fn hold_retirement_prepared_for_test(&self) -> Result<(), HostAppError> {
        let hold = self
            .quit_drain_hooks
            .lock()
            .map_err(|_| app_detail("retirement admission fixture", "hook lock poisoned"))?
            .retirement_prepared
            .take();
        if let Some((observed, resume)) = hold {
            observed
                .send(())
                .map_err(|error| app_detail("retirement admission fixture", error.to_string()))?;
            resume
                .recv_timeout(std::time::Duration::from_secs(5))
                .map_err(|error| app_detail("retirement admission fixture", error.to_string()))?;
        }
        Ok(())
    }

    fn retirement_pending_locked(
        &self,
        active: &ActivePrimaryGeneration,
        fs: Option<&Arc<FsDispatchSession>>,
    ) -> Result<PendingTerminals, HostAppError> {
        let fs = fs
            .map(|fs| {
                fs.state
                    .lock()
                    .map_err(|_| {
                        app_detail("primary retirement snapshot", "filesystem state poisoned")
                    })
                    .map(|state| {
                        state
                            .pending_call
                            .filter(|pending| pending.attempt == active.attempt)
                    })
            })
            .transpose()?
            .flatten();
        Ok(PendingTerminals {
            fs,
            quit: active.pending_quit,
            dialog: self
                .dialog
                .as_ref()
                .map_or(Ok(None), |dialog| {
                    dialog.retirement_original_for(active.identity, active.attempt)
                })
                .map_err(|()| app_detail("dialog retirement snapshot", "custody lock poisoned"))?,
        })
    }

    fn capture_retirement(
        &self,
        scope: &RetirementScope<'_>,
    ) -> Result<Option<Snapshot>, HostAppError> {
        let _transition = self.shutdown.transition_guard();
        let current = self
            .current
            .lock()
            .map_err(|_| app_detail("primary retirement snapshot", "current lock poisoned"))?;
        let Some(active) = current
            .as_ref()
            .filter(|active| scope.matches(self, active))
        else {
            return Ok(None);
        };
        let target = active.writer_link.as_ref().ok_or_else(|| {
            app_detail(
                "primary retirement snapshot",
                "exact original writer link is unavailable",
            )
        })?;
        let fs = self.fs.as_ref().and_then(Weak::upgrade);
        let pending = self.retirement_pending_locked(active, fs.as_ref())?;
        Ok(Some(Snapshot {
            target: Arc::clone(target),
            fs,
            pending,
        }))
    }

    fn prepare_retirement(
        &self,
        snapshot: Snapshot,
        deadline: Instant,
        scope: &RetirementScope<'_>,
    ) -> Result<PreparedRetirement, HostAppError> {
        let mut fixed = [None, None, None];
        let pending = [
            snapshot
                .pending
                .fs
                .map(|call| (FS_CHANNEL, call.correlation)),
            snapshot.pending.quit.map(|corr| (LIFECYCLE_CHANNEL, corr)),
            snapshot
                .pending
                .dialog
                .map(|corr| (keld_ipc::channel_table::DIALOG.id(), corr)),
        ];
        for (index, terminal) in pending.into_iter().enumerate() {
            if let Some((channel, correlation)) = terminal {
                let reservation = scope.reserve(self, deadline)?;
                fixed[index] = Some(
                    ControlMessage::GenerationRetired {
                        channel,
                        correlation,
                    }
                    .encode(reservation, Arc::clone(&snapshot.target))?,
                );
            }
        }
        Ok(PreparedRetirement { snapshot, fixed })
    }

    fn cut_retirement(
        &self,
        prepared: PreparedRetirement,
        scope: &RetirementScope<'_>,
    ) -> Result<Option<RetirementCut>, HostAppError> {
        let PreparedRetirement {
            snapshot,
            mut fixed,
        } = prepared;
        let mut transition = self.shutdown.transition_guard();
        let mut current = self
            .current
            .lock()
            .map_err(|_| app_detail("primary retirement admission", "current lock poisoned"))?;
        let Some(active) = current
            .as_mut()
            .filter(|active| scope.matches(self, active) && exact_target(active, &snapshot.target))
        else {
            return Ok(None);
        };
        let now = self.retirement_pending_locked(active, snapshot.fs.as_ref())?;
        if now != snapshot.pending {
            return Ok(None);
        }
        let mut receipts = [None, None, None];
        let mut fs_terminal = None;
        let mut dialog_retirement = None;
        // The fence prevents any other A admission. Capture previous writes
        // before admitting fixed terminals, which retain their own receipts.
        let (writes, captured) = snapshot
            .target
            .retirement_writes(self.primary_writer.as_ref());
        let admission = captured
            .map_err(|error| error.into_host_error("primary retirement drain snapshot"))
            .and_then(|()| {
                if let (Some(frame), Some(pending), Some(fs)) =
                    (fixed[0].take(), snapshot.pending.fs, snapshot.fs.as_ref())
                {
                    let mut native = fs.state.lock().map_err(|_| {
                        app_detail("filesystem retirement admission", "native state poisoned")
                    })?;
                    if native.pending_call == Some(pending) && native.terminal_write.is_none() {
                        let receipt = primary_writer::admit_locked(active, frame)?;
                        native.pending_call = None;
                        native.terminal_write = Some(FsTerminalWrite {
                            pending,
                            completion: receipt.observation(),
                        });
                        receipts[0] = Some(receipt);
                        fs_terminal = Some((Arc::clone(fs), pending));
                    }
                }
                if let Some(frame) = fixed[1].take() {
                    let receipt = primary_writer::admit_locked(active, frame)?;
                    active.pending_quit = None;
                    receipts[1] = Some(receipt);
                }
                if let Some(frame) = fixed[2].take() {
                    receipts[2] = Some(primary_writer::admit_locked(active, frame)?);
                    // Commit the exact dialog tombstone at its original admission
                    // cut. Canonical revocation consumes its cleanup result once.
                    dialog_retirement = Some(self.retire_generation_dialog(active));
                }
                Ok(())
            });
        // Even on a later refusal, retire A with every earlier accepted receipt
        // and its source cleanup key still owned by this same cut.
        self.retire_pending_ready_locked(&mut transition, snapshot.target.caller());
        let link = self
            .revoke_current_generation_locked(
                &mut current,
                snapshot.target.caller().attempt,
                "application call retired with the primary generation",
                dialog_retirement,
            )?
            .ok_or_else(|| {
                app_detail(
                    "primary retirement",
                    "the fenced original generation disappeared",
                )
            })?;
        Ok(Some(RetirementCut::publish(
            RetirementDrain {
                link,
                receipts,
                writes,
                fs: fs_terminal,
            },
            scope,
            &mut transition,
            admission,
        )))
    }
}

// The direct owner is the sole installer of a successor. Its event loop defers
// installation until it finishes this source, or router shutdown takes custody.
struct RetirementCut {
    source: Option<RetirementDrain>,
    admission: Result<(), HostAppError>,
}

impl RetirementCut {
    fn publish(
        drain: RetirementDrain,
        scope: &RetirementScope<'_>,
        transition: &mut crate::app_session::SessionTransition,
        admission: Result<(), HostAppError>,
    ) -> Self {
        if matches!(scope, RetirementScope::Direct(_)) && transition.direct_retirement.is_none() {
            transition.direct_retirement = Some(drain);
            Self {
                source: None,
                admission,
            }
        } else {
            Self {
                source: Some(drain),
                admission,
            }
        }
    }

    fn finish_source(self) -> Result<Poll<()>, HostAppError> {
        let finished = match self.source {
            None => Ok(Poll::Pending),
            Some(drain) => drain.finish().map(Poll::Ready),
        };
        match self.admission {
            Ok(()) => finished,
            Err(primary) => Err(append_app_cleanup(primary, [finished.map(|_| ())])),
        }
    }
}

impl PrimaryRouterHandle {
    fn await_retirement(&self, state: Poll<()>) -> Result<(), HostAppError> {
        if state.is_pending() {
            self.join_direct_retirement()?;
        }
        Ok(())
    }

    /// Shutdown and owner exit both join an admitted source. Whichever owns
    /// the drain returns its error; session teardown joins both owner results.
    pub(in crate::app_session) fn join_direct_retirement(&self) -> Result<(), HostAppError> {
        self.drive_direct_retirement(true).map(|_| ())
    }

    pub(in crate::app_session) fn service_direct_retirement(
        &self,
    ) -> Result<Poll<()>, HostAppError> {
        self.drive_direct_retirement(false)
    }

    fn drive_direct_retirement(&self, joining: bool) -> Result<Poll<()>, HostAppError> {
        let mut transition = self.shutdown.transition_guard();
        while transition.finishing_direct_retirement {
            if !joining {
                return Ok(Poll::Pending);
            }
            #[cfg(test)]
            if let Some(observer) = self
                .quit_drain_hooks
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .retirement_join
                .take()
            {
                let _ = observer.try_send(());
            }
            transition = self
                .shutdown
                .changed
                .wait(transition)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        let Some(drain) = &transition.direct_retirement else {
            return Ok(Poll::Ready(()));
        };
        if !joining
            && (drain.writes.arm()
                || drain
                    .receipts
                    .iter()
                    .flatten()
                    .any(|receipt| receipt.observation().arm_direct_retirement()))
        {
            return Ok(Poll::Pending);
        }
        let drain = transition.direct_retirement.take();
        transition.finishing_direct_retirement = true;
        drop(transition);
        let _closing = FinishingRetirement(&self.shutdown);
        drain
            .map_or(Ok(()), RetirementDrain::finish)
            .map(Poll::Ready)
    }
}

/// Release the join only after the original pipe close, including during unwind.
struct FinishingRetirement<'a>(&'a crate::app_session::SessionShutdownState);
impl Drop for FinishingRetirement<'_> {
    fn drop(&mut self) {
        self.0.transition_guard().finishing_direct_retirement = false;
        self.0.changed.notify_all();
    }
}

fn clear_fs_terminal(
    fs: &FsDispatchSession,
    pending: PendingFsCall,
    observation: &WriteObservation,
) -> Result<(), HostAppError> {
    let mut native = fs
        .state
        .lock()
        .map_err(|_| app_detail("filesystem retirement completion", "native state poisoned"))?;
    if native.terminal_write.as_ref().is_some_and(|terminal| {
        terminal.pending == pending && terminal.completion.same_record(observation)
    }) {
        native.terminal_write = None;
        if native.pending_call.is_none() && native.in_flight == 0 {
            native.call_outstanding = false;
        }
    }
    Ok(())
}

/// A terminating source already owns its exact accepted link. It waits for
/// actual return with the packet's original I/O deadline and never asks the
/// recovery owner to restart a link that this source is closing.
/// The receipt stays charged through quiescence and actual outcome readback.
pub(super) fn finish_terminal_receipt(
    receipt: WriteReceipt,
    phase: &'static str,
) -> Result<WriteCompletion, HostAppError> {
    let drained = receipt
        .observation()
        .wait_quiesced()
        .map_err(|error| error.into_host_error(phase));
    let outcome = receipt
        .poll()
        .map_err(|error| error.into_host_error(phase))
        .and_then(|outcome| {
            outcome.ok_or_else(|| {
                app_detail(phase, "quiesced primary receipt has no actual completion")
            })
        });
    drop(receipt);
    match outcome {
        Ok(outcome) => drained.map(|()| outcome),
        Err(primary) => Err(append_app_cleanup(primary, [drained])),
    }
}

impl RetirementDrain {
    pub(in crate::app_session) fn finish(self) -> Result<(), HostAppError> {
        let RetirementDrain {
            link,
            receipts,
            writes,
            fs,
        } = self;
        writes.wait_for_worker();
        let mut outcomes: [Result<(), HostAppError>; 3] = std::array::from_fn(|_| Ok(()));
        for (index, receipt) in receipts.into_iter().enumerate() {
            if let Some(receipt) = receipt {
                let observation = receipt.observation();
                let completion = finish_terminal_receipt(receipt, "primary retirement terminal");
                // The physical wait has completed even if reading the result failed.
                // These GH527 terminal answers are best effort even if the peer ended.
                outcomes[index] = completion.map(|_| ());
                if index == 0
                    && let Some((fs, pending)) = &fs
                {
                    let previous = std::mem::replace(&mut outcomes[index], Ok(()));
                    outcomes[index] = collapse_app_results([
                        previous,
                        clear_fs_terminal(fs, *pending, &observation),
                    ]);
                }
            }
        }
        let written = collapse_app_results(outcomes);
        let previous = match writes {
            RetirementWrites::Worker(_) => Ok(()),
            RetirementWrites::Records(records) => {
                collapse_app_results(records.into_iter().flatten().map(|write| {
                    write
                        .wait_quiesced_result()
                        .map_err(|error| error.into_host_error("original primary write drain"))
                        .and_then(|outcome| {
                            outcome.map_or(Ok(()), |outcome| {
                                outcome.into_result("original primary write drain")
                            })
                        })
                }))
            }
        };
        // Closing this retained handle never performs a current/successor lookup.
        let closed = link.close("retired primary generation link close");
        collapse_app_results([written, previous, closed])
    }
}
