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
use keld_wv::wv_link::{WvDispatchCertainty, WvTerminalDisposition};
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

    #[test]
    fn native_close_retirement_requires_exact_original_window_and_first_terminal() {
        use keld_ipc::window::{WindowGeneration, WindowId};
        let exact = WindowRef {
            id: WindowId(7),
            incarnation: WindowGeneration(300),
        };
        let stale_incarnation = WindowRef {
            incarnation: WindowGeneration(299),
            ..exact
        };
        let other_window = WindowRef {
            id: WindowId(8),
            ..exact
        };
        for foreign in [stale_incarnation, other_window] {
            assert_eq!(
                closed_native_send_retirement(exact, foreign, false, false, false, true),
                None,
                "a different original WindowRef cannot retire this native DATA"
            );
        }
        assert_eq!(
            closed_native_send_retirement(exact, exact, false, false, false, false),
            Some(WvTerminalDisposition::RouteRetired {
                certainty: WvDispatchCertainty::NotDispatched,
            }),
            "before native EVENT admission no effect was dispatched"
        );
        assert_eq!(
            closed_native_send_retirement(exact, exact, false, false, false, true),
            Some(WvTerminalDisposition::RouteRetired {
                certainty: WvDispatchCertainty::OutcomeUnknown,
            }),
            "an admitted EVENT retains uncertain effects after its native route closes"
        );
        for (offered, consumer, refused) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            assert_eq!(
                closed_native_send_retirement(exact, exact, offered, consumer, refused, true),
                None,
                "a later native close may not replace an existing terminal"
            );
        }
    }

    #[test]
    fn native_close_must_not_refund_admitted_data_without_real_consumer() {
        // Held original native input OR held EVENT writer prevents even a
        // selected logical RouteRetired from freeing its CONTROL token.
        assert!(!send_completion_ready(
            false, false, false, true, false, false
        ));
        assert!(!send_completion_ready(
            false, true, true, true, false, false
        ));
        assert!(send_completion_ready(false, true, false, true, true, false));

        // The real SendResult has left native ownership, but one admitted
        // peer EVENT still owes its exact authenticated ReleaseConsumed.
        assert!(!send_reclaimable(true, true, false, true, false));
        assert!(!send_reclaimable(true, false, false, true, true));
        assert!(!send_reclaimable(true, true, true, true, true));
        assert!(may_record_actual_renderer_consumer(true, false));
        assert!(send_reclaimable(true, true, false, true, true));
        assert!(!may_record_actual_renderer_consumer(true, true));
        assert!(!may_record_actual_renderer_consumer(false, false));

        // An unadmitted EVENT can release without manufacturing an app
        // callback. Native write/input custody is still required.
        assert!(send_reclaimable(true, true, false, false, false));
    }

    #[test]
    fn consumer_before_close_or_before_native_result_preserves_normal_precedence() {
        use keld_ipc::window::{WindowGeneration, WindowId};
        let current = WindowRef {
            id: WindowId(17),
            incarnation: WindowGeneration(41),
        };
        // Actual matched consumer before close: the normal terminal wins.
        assert!(may_record_actual_renderer_consumer(true, false));
        assert_eq!(
            closed_native_send_retirement(current, current, false, true, false, true),
            None
        );
        assert!(send_completion_ready(false, true, false, false, true, true));
        // Close first, then genuine ReleaseConsumed before SendResult: the
        // close's uncertain-effects terminal wins, but disposal is counted.
        let close_first =
            closed_native_send_retirement(current, current, false, false, false, true);
        assert!(matches!(
            close_first,
            Some(WvTerminalDisposition::RouteRetired {
                certainty: WvDispatchCertainty::OutcomeUnknown,
            })
        ));
        assert!(may_record_actual_renderer_consumer(true, false));
        assert!(send_completion_ready(false, true, false, true, true, true));
        // Already-offered SendResult followed by exact peer receipt: logical
        // completion stays once, while the physical DATA record becomes free.
        assert!(!send_completion_ready(true, true, false, true, true, true));
        assert!(!send_reclaimable(true, true, false, true, false));
        assert!(send_reclaimable(true, true, false, true, true));
    }

    #[test]
    fn actual_writer_failure_after_early_consumer_must_not_wait_on_successful_write() {
        // The original primary writer supplies this only after a real
        // RetainedWrite::take_completed(Some(failure)); it does not imply
        // any forged EVENT receipt, and an early consumer cannot prove
        // whether the peer ever received the written bytes.
        assert!(may_record_actual_renderer_consumer(true, false));
        assert!(!send_completion_ready(
            false, true, false, false, false, true
        ));
        assert_eq!(
            failed_writer_disposition(false, false),
            Some(WvTerminalDisposition::RouteRetired {
                certainty: WvDispatchCertainty::OutcomeUnknown,
            })
        );
        assert!(send_completion_ready(false, true, false, true, false, true));
        // A prior native-close refusal still wins; the write failure
        // remains visible separately through report_primary_write_failure.
        assert_eq!(failed_writer_disposition(false, true), None);
        assert_eq!(failed_writer_disposition(true, false), None);
        // The genuine admitted consumer already arrived: after native Send
        // result, physical DATA reclamation may proceed exactly once.
        assert!(send_reclaimable(true, true, false, true, true));
        // The opposite sequence still requires the eventual actual peer
        // receipt before any admitted DATA storage can be reclaimed.
        assert!(!send_reclaimable(true, true, false, true, false));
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

/// Only the Registry's already-closed *exact* original WindowRef may retire
/// the current logical Send. Neither the event writer nor the genuine
/// consumer's physical release is thereby completed or synthesized.
pub(super) fn closed_native_send_retirement(
    offered_window: WindowRef,
    closed_window: WindowRef,
    send_result_offered: bool,
    has_consumer: bool,
    has_refusal: bool,
    event_admitted: bool,
) -> Option<WvTerminalDisposition> {
    if offered_window != closed_window || send_result_offered || has_consumer || has_refusal {
        return None;
    }
    Some(WvTerminalDisposition::RouteRetired {
        certainty: if event_admitted {
            WvDispatchCertainty::OutcomeUnknown
        } else {
            WvDispatchCertainty::NotDispatched
        },
    })
}

/// An actual authenticated ReleaseConsumed may arrive after native close
/// selected logical RouteRetired. Capture it once for physical DATA reclamation
/// without overriding that earlier terminal; unadmitted EVENTs owe no receipt.
pub(super) fn may_record_actual_renderer_consumer(admitted: bool, already_seen: bool) -> bool {
    admitted && !already_seen
}

/// RetainedWrite::take_completed reported a physical write failure. A
/// consumer callback may have run already, but it does not certify that
/// EVENT's bytes were successfully written. Existing selected refusal and
/// already-offered terminal are never replaced.
fn failed_writer_disposition(
    send_result_offered: bool,
    previous_refusal: bool,
) -> Option<WvTerminalDisposition> {
    (!send_result_offered && !previous_refusal).then_some(WvTerminalDisposition::RouteRetired {
        certainty: WvDispatchCertainty::OutcomeUnknown,
    })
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
// These are read-only cuts of the ONE paid renderer DATA record. Native
// completion and authenticated peer disposal never substitute for each other.
fn send_completion_ready(
    result_offered: bool,
    input_released: bool,
    event_write_pending: bool,
    has_refusal: bool,
    event_written: bool,
    has_consumer: bool,
) -> bool {
    !result_offered
        && input_released
        && !event_write_pending
        && (has_refusal || (event_written && has_consumer))
}

fn send_reclaimable(
    result_offered: bool,
    input_released: bool,
    event_write_pending: bool,
    event_admitted: bool,
    has_consumer: bool,
) -> bool {
    result_offered && input_released && !event_write_pending && (!event_admitted || has_consumer)
}

impl RendererDelivery {
    /// One logical terminal only. A later native close, Guard refusal or
    /// ordinary route retirement cannot overwrite the first selection.
    /// A failed physical EVENT write uses its separate stronger selector.
    pub(super) fn select_refusal_once(&mut self, refusal: WvTerminalDisposition) -> bool {
        if self.send_result_offered || self.refused.is_some() || self.consumer.is_some() {
            return false;
        }
        self.refused = Some(refusal);
        true
    }

    /// A failed physical writer is stronger than an early consumer callback:
    /// the latter does not prove the EVENT was actually written. Preserve a
    /// previously selected refusal/result but never hide the real write fault.
    pub(super) fn select_failed_writer_retirement(&mut self) -> bool {
        let Some(terminal) =
            failed_writer_disposition(self.send_result_offered, self.refused.is_some())
        else {
            return false;
        };
        self.refused = Some(terminal);
        true
    }

    /// The Registry already certified that THIS full WindowRef has closed
    /// native offers. No additional scope or admission check is minted here.
    pub(super) fn retire_closed_native_offers(&mut self, window: WindowRef) -> bool {
        let Some(retired) = closed_native_send_retirement(
            self.window,
            window,
            self.send_result_offered,
            self.consumer.is_some(),
            self.refused.is_some(),
            self.event_progress.admitted,
        ) else {
            return false;
        };
        self.select_refusal_once(retired)
    }

    /// Only the authenticated reader can call this with the exact original
    /// caller/view/document/message. Keep a genuine admitted consumer even
    /// after a previous logical retirement, without changing its priority.
    pub(super) fn record_actual_consumer(&mut self, consumer: ConsumerDisposition) -> bool {
        if !may_record_actual_renderer_consumer(
            self.event_progress.admitted,
            self.consumer.is_some(),
        ) {
            return false;
        }
        self.consumer = Some(consumer);
        true
    }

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
        send_completion_ready(
            self.send_result_offered,
            self.input_released,
            self.event_write.is_some(),
            self.refused.is_some(),
            self.event_progress.written,
            self.consumer.is_some(),
        )
    }

    pub(super) fn reclaimable(&self) -> bool {
        send_reclaimable(
            self.send_result_offered,
            self.input_released,
            self.event_write.is_some(),
            self.event_progress.admitted,
            self.consumer.is_some(),
        )
    }
}
