//! One main-to-renderer physical DATA record in the existing session ledger.
//! Native backing disposal, native completion, and consumer settlement are
//! independent facts. A logical terminal never refunds physical storage.

use super::CompatSession;
use crate::app_session::primary_writer::RetainedWrite;
use crate::app_session::{CorrelationId, PrimaryCallerContext};
use keld_ipc::compat_control::{ConsumerDisposition, DispatchCertainty, TerminalDisposition};
use keld_ipc::window::WindowRef;
use keld_wv::renderer_bridge::{
    NativeDataCharge, NativeDataReservation, RendererRoleWitness, RetainedRendererEventFailure,
};
use keld_wv::renderer_contract::CheckedNativeDocumentLease;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

pub(super) const DATA_ACCOUNTED_BYTES: usize = 262_144;
pub(super) const RECORD_BYTES: usize = 1024;

/// The fixed record owns this counter; the native capability can only add
/// representation storage to it and report actual backing disposal.
pub(super) struct DataStorage {
    accounted: AtomicUsize,
    released: AtomicBool,
}
impl DataStorage {
    pub(super) fn new(accounted: usize) -> Option<Self> {
        (RECORD_BYTES..=DATA_ACCOUNTED_BYTES)
            .contains(&accounted)
            .then_some(Self {
                accounted: AtomicUsize::new(accounted),
                released: AtomicBool::new(false),
            })
    }

    pub(super) fn extend(&self, encoded: usize, additional: usize) -> bool {
        if encoded > keld_wv::wv_link::MAX_WV_LINK_ENVELOPE_LEN
            || self.released.load(Ordering::Acquire)
        {
            return false;
        }
        self.accounted
            .try_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                current.checked_add(additional).filter(|next| {
                    *next <= DATA_ACCOUNTED_BYTES && *next >= encoded.saturating_add(RECORD_BYTES)
                })
            })
            .is_ok()
    }

    pub(super) fn released(&self) -> bool {
        self.released.load(Ordering::Acquire)
    }
}

struct NativeDataRelease {
    owner: Arc<CompatSession>,
    storage: Arc<DataStorage>,
}
impl NativeDataCharge for NativeDataRelease {
    fn try_extend_storage(&self, encoded_bytes: usize, additional_accounted_bytes: usize) -> bool {
        self.storage
            .extend(encoded_bytes, additional_accounted_bytes)
    }
}
impl Drop for NativeDataRelease {
    fn drop(&mut self) {
        // The outcome/native owner declares its storage token after its buffers.
        // No ledger lock, native/consumer completion, or refund is synthesized.
        self.storage.released.store(true, Ordering::Release);
        self.owner.backing_released.store(true, Ordering::Release);
        self.owner.note_native_capacity();
    }
}

pub(super) fn native_storage(
    owner: &Arc<CompatSession>,
    storage: &Arc<DataStorage>,
) -> NativeDataReservation {
    NativeDataReservation::from_owner(NativeDataRelease {
        owner: Arc::clone(owner),
        storage: Arc::clone(storage),
    })
}

/// First-terminal-wins selection is separate from native physical completion.
#[derive(Default)]
pub(super) struct Settlement {
    consumer: Option<ConsumerDisposition>,
    native_finished: bool,
    retirement: Option<DispatchCertainty>,
}
impl Settlement {
    pub(super) fn consumed(&mut self, disposition: ConsumerDisposition) {
        if self.consumer.is_none() && self.retirement.is_none() {
            self.consumer = Some(disposition);
        }
    }

    pub(super) fn native_finished(&mut self) {
        self.native_finished = true;
    }

    pub(super) fn retired(&mut self, certainty: DispatchCertainty) {
        // Only the opaque same-native-operation certificate calls this method.
        // A normal terminal already selected with both facts keeps precedence.
        if !self.normal_ready() && self.retirement.is_none() {
            self.retirement = Some(certainty);
        }
    }

    fn normal_ready(&self) -> bool {
        self.consumer.is_some() && self.native_finished
    }

    pub(super) fn ready(&self) -> bool {
        self.normal_ready() || self.retirement.is_some()
    }

    pub(super) fn terminal(&self) -> Option<TerminalDisposition> {
        if let Some(certainty) = self.retirement {
            return Some(TerminalDisposition::RouteRetired { certainty });
        }
        if !self.native_finished {
            return None;
        }
        self.consumer.as_ref().map(|disposition| match disposition {
            ConsumerDisposition::Consumed => TerminalDisposition::Consumed,
            ConsumerDisposition::NoListener => TerminalDisposition::NoListener,
            ConsumerDisposition::Refused { error } => TerminalDisposition::Refused {
                error: error.clone(),
            },
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TerminalWriteDisposition {
    Awaiting,
    Written,
    OriginalLinkUnavailable,
}
impl TerminalWriteDisposition {
    pub(super) fn finished(self) -> bool {
        !matches!(self, Self::Awaiting)
    }
}

pub(super) struct MainDelivery {
    pub(super) window: WindowRef,
    pub(super) caller: PrimaryCallerContext,
    pub(super) correlation: CorrelationId,
    pub(super) document: CheckedNativeDocumentLease,
    pub(super) role: RendererRoleWitness,
    pub(super) storage: Arc<DataStorage>,
    pub(super) settlement: Settlement,
    pub(super) terminal_write: Option<RetainedWrite>,
    pub(super) terminal_disposition: TerminalWriteDisposition,
    pub(super) release_offered: bool,
    // Lossless, fixed-only failure metadata stays in this SAME paid DATA record.
    pub(super) failure: Option<RetainedRendererEventFailure>,
    pub(super) failure_reported: bool,
}
impl MainDelivery {
    pub(super) fn matches(
        &self,
        view: keld_wv::WebviewId,
        navigation: u64,
        request: u32,
        document: &CheckedNativeDocumentLease,
        role: &RendererRoleWitness,
    ) -> bool {
        self.correlation.0 == request
            && self.document.stamp().view() == view
            && u64::from(self.document.stamp().observed_generation()) == navigation
            && self.document.same_binding(document)
            && self.role.same_role(role)
    }

    pub(super) fn reclaimable(&self) -> bool {
        self.release_offered && self.terminal_disposition.finished() && self.storage.released()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    #[test]
    fn data_storage_has_a_separate_byte_bound_and_disposal_is_not_completion() {
        let storage = DataStorage::new(RECORD_BYTES).expect("fixed DATA metadata");
        assert!(storage.extend(16_384, DATA_ACCOUNTED_BYTES - RECORD_BYTES));
        assert!(!storage.extend(1, 1));
        assert!(!storage.extend(keld_wv::wv_link::MAX_WV_LINK_ENVELOPE_LEN + 1, 0));
        assert_eq!(
            storage.accounted.load(Ordering::Acquire),
            DATA_ACCOUNTED_BYTES
        );
        storage.released.store(true, Ordering::Release);
        assert!(!storage.extend(1, 0));
        assert!(!Settlement::default().ready());
    }

    #[test]
    fn consumer_and_native_completion_are_both_required_in_either_order() {
        let mut consumer_first = Settlement::default();
        consumer_first.consumed(ConsumerDisposition::Consumed);
        assert!(!consumer_first.ready());
        assert_eq!(consumer_first.terminal(), None);
        consumer_first.native_finished();
        assert_eq!(
            consumer_first.terminal(),
            Some(TerminalDisposition::Consumed)
        );

        let mut native_first = Settlement::default();
        native_first.native_finished();
        assert!(!native_first.ready());
        native_first.consumed(ConsumerDisposition::NoListener);
        assert_eq!(
            native_first.terminal(),
            Some(TerminalDisposition::NoListener)
        );
    }

    #[test]
    fn duplicate_receipt_and_late_retirement_do_not_replace_first_terminal() {
        let mut state = Settlement::default();
        state.consumed(ConsumerDisposition::Consumed);
        state.consumed(ConsumerDisposition::NoListener);
        state.native_finished();
        state.retired(DispatchCertainty::OutcomeUnknown);
        assert_eq!(state.terminal(), Some(TerminalDisposition::Consumed));

        let mut retired = Settlement::default();
        retired.retired(DispatchCertainty::NotDispatched);
        retired.consumed(ConsumerDisposition::Consumed);
        retired.native_finished();
        assert_eq!(
            retired.terminal(),
            Some(TerminalDisposition::RouteRetired {
                certainty: DispatchCertainty::NotDispatched,
            })
        );
    }
}

pub(super) struct PreflightAdmission {
    pub(super) window: WindowRef,
    pub(super) caller: PrimaryCallerContext,
    pub(super) document: CheckedNativeDocumentLease,
    pub(super) role: RendererRoleWitness,
    pub(super) original_call: u32,
    pub(super) topic: String,
    pub(super) control: keld_wv::renderer_bridge::NativeControlReservation,
}

/// Independent facts from the existing physical writer owner.
#[derive(Default)]
pub(super) struct RendererEventProgress {
    pub(super) written: bool,
    pub(super) admitted: bool,
}

pub(super) struct RendererDelivery {
    pub(super) window: WindowRef,
    pub(super) caller: PrimaryCallerContext,
    pub(super) document: CheckedNativeDocumentLease,
    pub(super) role: RendererRoleWitness,
    pub(super) message: u32,
    pub(super) storage: DataStorage,
    pub(super) input_released: bool,
    pub(super) event_write: Option<RetainedWrite>,
    pub(super) event_progress: RendererEventProgress,
    pub(super) send_result_offered: bool,
    pub(super) consumer: Option<ConsumerDisposition>,
    pub(super) refused: Option<keld_wv::wv_link::WvTerminalDisposition>,
    pub(super) control: Option<keld_wv::renderer_bridge::NativeControlReservation>,
}
impl RendererDelivery {
    pub(super) fn matches_request(
        &self,
        request: &keld_wv::renderer_bridge::RendererBridgeRequest,
    ) -> bool {
        self.message == request.request()
            && request.webview() == self.document.stamp().view()
            && request.navigation() == u64::from(self.document.stamp().observed_generation())
            && request
                .document_lease()
                .is_some_and(|lease| self.document.same_binding(lease))
            && request
                .role_witness()
                .is_some_and(|role| self.role.same_role(role))
    }

    pub(super) fn completion_ready(&self) -> bool {
        !self.send_result_offered
            && self.input_released
            && self.event_write.is_none()
            && (self.refused.is_some() || (self.event_progress.written && self.consumer.is_some()))
    }

    pub(super) fn reclaimable(&self) -> bool {
        self.send_result_offered
            && self.input_released
            && self.event_write.is_none()
            && (!self.event_progress.admitted || self.consumer.is_some())
    }
}
