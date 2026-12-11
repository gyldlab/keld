//! Unique physical-write receipts and payload-free completion observations.

use super::queue::RetirementInterest;
use super::{
    Arc, Instant, POSITIONS, Position, PrimaryWriter, Shared, WriteCompletion, WriterLink,
    WriterRefusal,
};

/// One receipt owner shares the fixed slot itself; no per-frame channel or Arc.
pub(in crate::app_session) struct WriteReceipt {
    pub(super) shared: Arc<Shared>,
    pub(super) position: Position,
    pub(super) deadline: Instant,
}

/// Non-owning completion observation retained by an existing single-flight
/// source record. Only the unique receipt controls release; no payload/channel.
#[derive(Clone)]
pub(in crate::app_session) struct WriteObservation {
    pub(super) shared: Arc<Shared>,
    pub(super) position: Position,
}
impl WriteObservation {
    pub(in crate::app_session) fn arm_direct_retirement(&self) -> bool {
        let mut state = match self.shared.state.lock() {
            Ok(state) => state,
            Err(poisoned) => {
                let mut state = poisoned.into_inner();
                state.arm_retirement(RetirementInterest::WorkerEnd);
                self.shared.changed.notify_all();
                return !state.worker_has_ended;
            }
        };
        if state.pending(self.position) {
            state.arm_retirement(RetirementInterest::Record(self.position));
            return true;
        }
        false
    }

    pub(in crate::app_session) fn same_record(&self, other: &Self) -> bool {
        self.position == other.position && Arc::ptr_eq(&self.shared, &other.shared)
    }
    /// Quiescence is not successful delivery. The original native I/O deadline
    /// remains with the packet. Expiry of an observer's clock, or a poisoned
    /// mutex, cannot prove that the physical call and its backing have returned.
    /// The worker's outer ended guard also proves never-written cleanup on unwind.
    pub(in crate::app_session) fn wait_quiesced(&self) -> Result<(), WriterRefusal> {
        self.wait_quiesced_result().map(|_| ())
    }

    /// Preserve an actual completion still retained by its unique receipt owner.
    /// None means that owner already released the old serial, never Written or
    /// consumer success. This observation cannot release/reuse another receipt.
    pub(in crate::app_session) fn wait_quiesced_result(
        &self,
    ) -> Result<Option<WriteCompletion>, WriterRefusal> {
        let (mut state, mut poisoned) = match self.shared.state.lock() {
            Ok(state) => (state, false),
            Err(error) => (error.into_inner(), true),
        };
        if poisoned {
            self.shared.changed.notify_all();
        }
        while if poisoned {
            !state.worker_has_ended
        } else {
            state.pending(self.position)
        } {
            #[cfg(test)]
            if let Some(observed) = state.quiescence_wait_observer.take() {
                let _ = observed.try_send(());
            }
            state = match self.shared.changed.wait(state) {
                Ok(state) => state,
                Err(error) => {
                    if !poisoned {
                        self.shared.changed.notify_all();
                    }
                    poisoned = true;
                    error.into_inner()
                }
            };
        }
        if poisoned {
            Err(WriterRefusal::Poisoned)
        } else {
            Ok(state.observed_completion(self.position))
        }
    }
}

impl WriteReceipt {
    /// Actual physical write/flush completion time retained in this same slot.
    /// Producer scheduling cannot move the lifecycle handover deadline forward.
    pub(in crate::app_session) fn written_at(&self) -> Result<Option<Instant>, WriterRefusal> {
        self.shared
            .state
            .lock()
            .map_err(|_| WriterRefusal::Poisoned)?
            .written_at(self.position)
    }

    pub(in crate::app_session) fn observation(&self) -> WriteObservation {
        WriteObservation {
            shared: Arc::clone(&self.shared),
            position: self.position,
        }
    }

    pub(in crate::app_session) fn register_completion_interest(&self) -> Result<(), WriterRefusal> {
        let wake = {
            let mut state = self
                .shared
                .state
                .lock()
                .map_err(|_| WriterRefusal::Poisoned)?;
            state.completion(self.position)?;
            state.register_interest(1 << (2 + self.position.index))
        };
        self.shared.wake(wake);
        Ok(())
    }

    pub(in crate::app_session) fn poll(&self) -> Result<Option<WriteCompletion>, WriterRefusal> {
        let state = self
            .shared
            .state
            .lock()
            .map_err(|_| WriterRefusal::Poisoned)?;
        state.completion(self.position)
    }

    /// The caller releases every Core/native fence before waiting. Timeout is
    /// ambiguous; dropping this receipt leaves the worker's charged position live.
    pub(in crate::app_session) fn wait(
        &self,
        deadline: Instant,
    ) -> Result<WriteCompletion, WriterRefusal> {
        let mut state = self
            .shared
            .state
            .lock()
            .map_err(|_| WriterRefusal::Poisoned)?;
        loop {
            if let Some(completion) = state.completion(self.position)? {
                return Ok(completion);
            }
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                return Err(WriterRefusal::Deadline);
            };
            let (next, _) = self
                .shared
                .changed
                .wait_timeout(state, remaining)
                .map_err(|_| WriterRefusal::Poisoned)?;
            state = next;
        }
    }
}
impl Drop for WriteReceipt {
    fn drop(&mut self) {
        self.shared.release(self.position, false);
    }
}

/// Normal retirement follows exact packet serials. When a poisoned slot table
/// cannot certify that census, only the sole worker's outer exit proves quiescence.
pub(in crate::app_session) enum RetirementWrites {
    Records([Option<WriteObservation>; POSITIONS]),
    Worker(PrimaryWriter),
}
impl RetirementWrites {
    pub(in crate::app_session) fn arm(&self) -> bool {
        match self {
            Self::Records(records) => records
                .iter()
                .flatten()
                .any(WriteObservation::arm_direct_retirement),
            Self::Worker(writer) => {
                let mut state = writer
                    .shared
                    .state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                state.arm_retirement(RetirementInterest::WorkerEnd);
                !state.worker_has_ended
            }
        }
    }
    pub(in crate::app_session) fn wait_for_worker(&self) {
        if let Self::Worker(writer) = self {
            let mut state = writer
                .shared
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            while !state.worker_has_ended {
                state = writer
                    .shared
                    .changed
                    .wait(state)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        }
    }
}
impl WriterLink {
    /// Real links retain the weak identity of the sole writer at installation.
    /// A missing router handle cannot redirect the census to another writer.
    pub(in crate::app_session) fn retirement_writes(
        self: &Arc<Self>,
        router_writer: Option<&PrimaryWriter>,
    ) -> (RetirementWrites, Result<(), WriterRefusal>) {
        let bound = self.owner.as_ref().and_then(std::sync::Weak::upgrade);
        // Historical paired-stream fixtures construct links before a test writer
        // exists. Every production link requires PrimaryWriter::bind_link.
        #[cfg(test)]
        let bound = if self.owner.is_none() {
            router_writer.map(|writer| Arc::clone(&writer.shared))
        } else {
            bound
        };
        let Some(shared) = bound else {
            // A real worker and charged receipts hold Shared strongly. Absence
            // establishes quiescence only, never successful delivery.
            return (
                RetirementWrites::Records(std::array::from_fn(|_| None)),
                Err(WriterRefusal::Disconnected),
            );
        };
        let owner_matches =
            router_writer.is_some_and(|writer| Arc::ptr_eq(&writer.shared, &shared));
        let observed = match shared.state.lock() {
            Ok(state) => state.target_observations(self),
            Err(poisoned) => {
                drop(poisoned.into_inner());
                // A poisoned mutex does not by itself wake the idle drainer.
                // The worker will fail closed when it next takes the slot lock.
                shared.changed.notify_all();
                return (
                    RetirementWrites::Worker(PrimaryWriter {
                        shared: Arc::clone(&shared),
                    }),
                    Err(WriterRefusal::Poisoned),
                );
            }
        };
        let observations = observed.map(|record| {
            record.map(|position| WriteObservation {
                shared: Arc::clone(&shared),
                position,
            })
        });
        (
            RetirementWrites::Records(observations),
            if owner_matches {
                Ok(())
            } else {
                Err(WriterRefusal::Disconnected)
            },
        )
    }
}
