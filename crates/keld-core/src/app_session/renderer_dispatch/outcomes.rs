//! One bounded native outcome source. Full retains the same paid DTO; a wake
//! carries no release or route authority.
use super::super::compat_router::native_control::CONTROL_RECORDS;
use super::super::primary_writer::PrimaryWriter;
use super::super::{HostAppError, app_detail};
use keld_wv::WvError;
use keld_wv::renderer_bridge::{RendererBridgeOutcome, RendererOutcomeProgress};
use std::sync::mpsc::{SyncSender, TrySendError};
use std::sync::{Mutex, OnceLock};

pub(super) type Wake = dyn Fn() -> Result<(), WvError> + Send + Sync;

struct OutcomeSource {
    sender: Option<SyncSender<RendererBridgeOutcome>>,
    // Every occupied position owns one of the SAME four session CONTROL slots.
    // Compaction preserves source order when a later offer follows Full.
    pending: [Option<RendererBridgeOutcome>; CONTROL_RECORDS + 1],
    capacity_pending: bool,
}

pub(in crate::app_session) struct RendererOutcomes {
    source: Mutex<OutcomeSource>,
    pub(super) wake: OnceLock<Box<Wake>>,
    pub(super) progress: OnceLock<PrimaryWriter>,
}

impl RendererOutcomes {
    pub(super) fn new(sender: SyncSender<RendererBridgeOutcome>) -> Self {
        Self {
            source: Mutex::new(OutcomeSource {
                sender: Some(sender),
                pending: std::array::from_fn(|_| None),
                capacity_pending: false,
            }),
            wake: OnceLock::new(),
            progress: OnceLock::new(),
        }
    }

    /// Reserve before constructing the retained DTO, while its canonical
    /// Registry cut remains held. This function performs no native wake or I/O.
    pub(in crate::app_session) fn retain_route(
        &self,
        prepare: impl FnOnce() -> Option<RendererBridgeOutcome>,
    ) -> Result<bool, HostAppError> {
        let mut source = self
            .source
            .lock()
            .map_err(|_| app_detail("renderer outcome", "outcome source lock poisoned"))?;
        if source.sender.is_none() {
            return Ok(false);
        }
        if source
            .pending
            .iter()
            .flatten()
            .filter(|outcome| !data_outcome(outcome))
            .count()
            >= CONTROL_RECORDS
        {
            return Ok(false);
        }
        let Some(slot) = source.pending.iter_mut().find(|slot| slot.is_none()) else {
            return Ok(false);
        };
        let Some(outcome) = prepare() else {
            return Ok(false);
        };
        *slot = Some(outcome);
        Ok(true)
    }

    pub(in crate::app_session) fn capacity(&self) -> Result<(), HostAppError> {
        self.source
            .lock()
            .map_err(|_| app_detail("renderer outcome", "outcome source lock poisoned"))?
            .capacity_pending = true;
        self.flush()
    }

    /// Service paid originals before the coalesced capacity hint. A Full or
    /// disconnected sender returns custody of exactly the value it received.
    pub(in crate::app_session) fn flush(&self) -> Result<(), HostAppError> {
        let mut sent = false;
        {
            let mut source = self
                .source
                .lock()
                .map_err(|_| app_detail("renderer outcome", "outcome source lock poisoned"))?;
            if source.sender.is_none() {
                return Ok(());
            }
            while let Some(outcome) = source.pending[0].take() {
                let result = source
                    .sender
                    .as_ref()
                    .ok_or_else(|| app_detail("renderer outcome", "original sender disappeared"))?
                    .try_send(outcome);
                match result {
                    Ok(()) => {
                        source.pending.rotate_left(1);
                        sent = true;
                    }
                    Err(TrySendError::Full(outcome)) => {
                        source.pending[0] = Some(outcome);
                        break;
                    }
                    Err(TrySendError::Disconnected(outcome)) => {
                        source.pending[0] = Some(outcome);
                        return Err(disconnected());
                    }
                }
            }
            if source.pending[0].is_none() && source.capacity_pending {
                let result = source
                    .sender
                    .as_ref()
                    .ok_or_else(|| app_detail("renderer outcome", "original sender disappeared"))?
                    .try_send(RendererBridgeOutcome::ControlCapacity);
                match result {
                    Ok(()) => {
                        source.capacity_pending = false;
                        sent = true;
                    }
                    Err(TrySendError::Full(_)) => {}
                    Err(TrySendError::Disconnected(_)) => return Err(disconnected()),
                }
            }
        }
        if sent {
            self.wake()?;
        }
        Ok(())
    }

    fn wake(&self) -> Result<(), HostAppError> {
        self.wake
            .get()
            .ok_or_else(|| app_detail("renderer outcome", "native wake is unattached"))?()
        .map_err(|error| app_detail("renderer outcome wake", error.to_string()))
    }

    /// Only actual EOF of every native request producer calls this. Source-held
    /// DTOs have never entered native code and are explicitly cancelled here.
    /// Channel/receiver-held originals retain their own charges until disposal.
    pub(super) fn close(&self) -> Result<(), HostAppError> {
        let (pending, sender) = {
            let mut source = self
                .source
                .lock()
                .map_err(|_| app_detail("renderer outcome", "outcome source lock poisoned"))?;
            source.capacity_pending = false;
            (
                std::mem::replace(&mut source.pending, std::array::from_fn(|_| None)),
                source.sender.take(),
            )
        };
        drop(pending);
        drop(sender);
        self.wake()
    }
}

impl RendererOutcomeProgress for RendererOutcomes {
    fn outcome_dequeued(&self) -> Result<(), WvError> {
        self.progress
            .get()
            .ok_or_else(|| {
                WvError::EventLoop(String::from("renderer outcome progress is unattached"))
            })?
            .completed_source_progress()
            .map_err(|error| {
                WvError::EventLoop(
                    error
                        .into_host_error("renderer outcome progress")
                        .to_string(),
                )
            })
    }
}

fn disconnected() -> HostAppError {
    app_detail("renderer outcome", "original native receiver disconnected")
}

/// Event bytes or its fixed release notice belong to the same existing DATA
/// record. This classification does not create another queue or credit owner.
fn data_outcome(outcome: &RendererBridgeOutcome) -> bool {
    matches!(
        outcome,
        RendererBridgeOutcome::Event { .. } | RendererBridgeOutcome::EventReleased { .. }
    )
}

impl RendererOutcomes {
    /// Keep DATA and CONTROL in one original FIFO. prepare is called only when
    /// its one DATA source position is vacant and must retain the same paid record.
    pub(in crate::app_session) fn retain_data(
        &self,
        prepare: impl FnOnce() -> Option<RendererBridgeOutcome>,
    ) -> Result<bool, HostAppError> {
        let mut source = self
            .source
            .lock()
            .map_err(|_| app_detail("renderer outcome", "outcome source lock poisoned"))?;
        if source.sender.is_none() || source.pending.iter().flatten().any(data_outcome) {
            return Ok(false);
        }
        let Some(slot) = source.pending.iter_mut().find(|slot| slot.is_none()) else {
            return Ok(false);
        };
        let Some(outcome) = prepare() else {
            return Ok(false);
        };
        if !data_outcome(&outcome) {
            return Err(app_detail(
                "renderer DATA",
                "non-DATA outcome entered DATA custody",
            ));
        }
        *slot = Some(outcome);
        Ok(true)
    }
}
