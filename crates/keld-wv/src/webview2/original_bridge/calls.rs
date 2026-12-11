//! Original local Function custody on the same bounded native call account.
//! No app Function, value codec, source identity or Core admission is recreated.
mod capture;
mod lifecycle;
mod publication;

pub(super) use capture::OriginalSendInput;
pub(super) use publication::{CallPublication, SendPublication};

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use super::{OriginalBridge, WvError, failure};
use crate::original_call::queue::storage::{StorageSignal, allocation_bytes};
use crate::original_call::{LocalCallBudget, MAX_LOCAL_CALL_RECORDS};
use crate::renderer_bridge::{
    NativeControlReservation, RendererBridgeOutcome, RendererBridgeRequest, RendererRoleWitness,
};
use crate::renderer_contract::CheckedNativeDocumentLease;
use crate::wv_link::AppPageCall;

// One existing record remains available for actual incoming completion capture.
const PENDING_CALLS: usize = MAX_LOCAL_CALL_RECORDS - 1;

/// Bookkeeping for bytes already charged to `LocalCallBudget`, never a second quota.
/// Prepared native backing retains an Rc to this SAME original record.
pub(super) struct CallCharge {
    bytes: Cell<usize>,
}
impl CallCharge {
    fn grow(&self, bridge: &OriginalBridge, bytes: usize) -> Result<(), WvError> {
        let total = self
            .bytes
            .get()
            .checked_add(bytes)
            .ok_or_else(|| failure("original call backing count overflow"))?;
        bridge
            .budget
            .try_borrow_mut()
            .map_err(|_| failure("original call backing account borrowed"))?
            .grow_record_storage(bytes)?;
        self.bytes.set(total);
        Ok(())
    }

    pub(super) fn absorb_paid_capture(
        &self,
        budget: &mut LocalCallBudget,
        bytes: usize,
    ) -> Result<(), WvError> {
        let total = self
            .bytes
            .get()
            .checked_add(bytes)
            .ok_or_else(|| failure("original call captured storage overflow"))?;
        // The original and temporary records already paid all simultaneous
        // allocations. Merge only their record counts; release no live bytes.
        budget.release(0)?;
        self.bytes.set(total);
        Ok(())
    }
}

/// Endpoint observations for the same preflight input and its optional abort.
#[derive(Default)]
struct PreflightProgress {
    sent: bool,
    abort_sent: bool,
}

/// Staging, actual Function entry and native return are separate observations.
#[derive(Default)]
struct PublicationProgress {
    staged: bool,
    entered: bool,
    returned: bool,
}

/// Page completion and bookkeeping release never imply physical input disposal.
#[derive(Default)]
struct FunctionProgress {
    finished: bool,
    released: bool,
}

/// The DATA handoff and terminal native publication retain independent evidence.
#[derive(Default)]
struct SendProgress {
    handed_off: bool,
    result_staged: bool,
    result_returned: bool,
}

struct PendingCall {
    input: AppPageCall,
    document: CheckedNativeDocumentLease,
    role: RendererRoleWitness,
    epoch: [u8; 32],
    topic: Option<String>,
    preflight: Option<RendererBridgeRequest>,
    abort: Option<RendererBridgeRequest>,
    accepted: Option<bool>,
    preflight_control: Option<NativeControlReservation>,
    preflight_progress: PreflightProgress,
    publication: PublicationProgress,
    function: FunctionProgress,
    send_progress: SendProgress,
    cancelled: bool,
    send: Option<RendererBridgeRequest>,
    message: Option<u32>,
    send_result: Option<RendererBridgeOutcome>,
    preflight_storage: Arc<StorageSignal>,
    send_storage: Arc<StorageSignal>,
    // Keep physical witnesses and owned data before the original charge alias.
    charge: Rc<CallCharge>,
}
impl PendingCall {
    fn matches(&self, document: &CheckedNativeDocumentLease, call: u32) -> bool {
        self.input.call == call && self.document.same_binding(document)
    }
    fn matches_outcome(&self, navigation: u64) -> bool {
        u64::from(self.document.stamp().observed_generation()) == navigation
    }
    fn retired(&self, bridge: &OriginalBridge) -> bool {
        bridge.retired.get() || !self.document.is_current() || !self.role.is_live()
    }
    fn publication_ready(&self) -> bool {
        !self.publication.staged
            && self.accepted.is_some()
            && StorageSignal::reusable(&self.preflight_storage)
    }

    /// Core has one exact preflight/DATA slot. A queued local call does not
    /// reserve another: the next request waits for the same source's physical
    /// abort disposal or the actual terminal native result return.
    fn holds_preflight(&self) -> bool {
        self.topic.is_some()
            && self.preflight_progress.sent
            && !self.send_progress.result_returned
            && !(self.accepted == Some(false) && StorageSignal::reusable(&self.preflight_storage))
            && !self.preflight_abort_disposed()
    }

    fn preflight_abort_disposed(&self) -> bool {
        self.preflight_progress.abort_sent
            && self.abort.is_none()
            && StorageSignal::reusable(&self.preflight_storage)
    }

    fn preflight_decided(&self, closed: bool) -> bool {
        self.accepted.is_some()
            || !self.preflight_progress.sent
            || self.preflight_abort_disposed()
            || closed
    }

    fn disposal_ready(&self, bridge: &OriginalBridge, closed: bool) -> bool {
        let retired = self.retired(bridge);
        let no_native_owner = Rc::strong_count(&self.charge) == 1;
        let abort_settled = !self.preflight_progress.sent
            || self.accepted == Some(false)
            || self.send_progress.handed_off
            || self.preflight_progress.abort_sent
            || closed;
        let decided = self.preflight_decided(closed);
        let local_done = retired
            || (self.cancelled && !self.publication.entered)
            || (self.publication.returned
                && (self.function.finished || self.accepted == Some(false)));
        let send_done = retired
            || self.message.is_none()
            || self.send_progress.result_returned
            || self.cancelled;
        no_native_owner
            && self.input_disposed()
            && abort_settled
            && decided
            && local_done
            && send_done
            && self.preflight_control.is_none()
            && self.send_result.is_none()
    }

    fn input_disposed(&self) -> bool {
        self.preflight.is_none()
            && self.send.is_none()
            && self.abort.is_none()
            && StorageSignal::reusable(&self.preflight_storage)
            && StorageSignal::reusable(&self.send_storage)
    }
}

#[derive(Default)]
pub(super) struct LocalCalls {
    entries: Vec<PendingCall>,
    document: Option<CheckedNativeDocumentLease>,
    last_call: u32,
    active: Option<u32>,
}
impl LocalCalls {
    /// Cold fixed queue storage is charged before allocation; active records use
    /// `LocalCallBudget`'s existing record count and exact retained bytes.
    pub(super) fn prepare(budget: &mut LocalCallBudget) -> Result<Self, WvError> {
        let bytes = PENDING_CALLS
            .checked_mul(std::mem::size_of::<PendingCall>())
            .ok_or_else(|| failure("original call fixed queue layout overflow"))?;
        budget.reserve_fixed_storage(bytes)?;
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(PENDING_CALLS)
            .map_err(|_| failure("original call fixed queue allocation failed"))?;
        if entries.capacity() != PENDING_CALLS {
            return Err(failure("original call queue exceeded prepaid capacity"));
        }
        Ok(Self {
            entries,
            ..Self::default()
        })
    }

    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn select_document(&mut self, document: &CheckedNativeDocumentLease) {
        if self
            .document
            .as_ref()
            .is_none_or(|old| !old.same_binding(document))
        {
            self.document = Some(document.clone());
            self.last_call = 0;
            self.active = None;
        }
    }

    fn find_mut(
        &mut self,
        document: &CheckedNativeDocumentLease,
        call: u32,
    ) -> Option<&mut PendingCall> {
        self.entries
            .iter_mut()
            .find(|entry| entry.matches(document, call))
    }
}

/// Additional heap metadata allocated for an accepted local call. Both Arc
/// witnesses and the Rc charge are prepaid by the incoming capture before use.
pub(super) fn call_metadata_bytes() -> Result<usize, WvError> {
    let (layout, _) = std::alloc::Layout::new::<[usize; 2]>()
        .extend(std::alloc::Layout::new::<CallCharge>())
        .map_err(|_| failure("original call charge layout overflow"))?;
    allocation_bytes()?
        .checked_mul(2)
        .and_then(|bytes| bytes.checked_add(layout.pad_to_align().size()))
        .ok_or_else(|| failure("original call metadata count overflow"))
}

// Passive, fixed-size observation for the explicit native acceptance executable.
// It neither retains a lease/role nor changes any admission, queue or wire value.
#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
static EARLY_CALL_VIEW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
static EARLY_CALL_GENERATION: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
static EARLY_CALL_SEQUENCE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
static EARLY_CALL_FINISHED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
fn observe_early_local_call_for_test(document: &CheckedNativeDocumentLease, call: u32) {
    use std::sync::atomic::Ordering;
    if EARLY_CALL_SEQUENCE.load(Ordering::Relaxed) == 0 {
        EARLY_CALL_VIEW.store(document.stamp().view().0, Ordering::Relaxed);
        EARLY_CALL_GENERATION.store(document.stamp().observed_generation(), Ordering::Relaxed);
        EARLY_CALL_SEQUENCE.store(call, Ordering::Release);
    }
}

#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
fn observe_finished_local_call_for_test(document: &CheckedNativeDocumentLease, call: u32) {
    use std::sync::atomic::Ordering;
    if EARLY_CALL_SEQUENCE.load(Ordering::Acquire) == call
        && EARLY_CALL_VIEW.load(Ordering::Relaxed) == document.stamp().view().0
        && EARLY_CALL_GENERATION.load(Ordering::Relaxed) == document.stamp().observed_generation()
    {
        EARLY_CALL_FINISHED.store(call, Ordering::Release);
    }
}

#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
pub(super) fn local_call_observation_for_test() -> Option<(u32, u32, u32, bool)> {
    use std::sync::atomic::Ordering;
    let call = EARLY_CALL_SEQUENCE.load(Ordering::Acquire);
    if call == 0 {
        return None;
    }
    Some((
        EARLY_CALL_VIEW.load(Ordering::Relaxed),
        EARLY_CALL_GENERATION.load(Ordering::Relaxed),
        call,
        EARLY_CALL_FINISHED.load(Ordering::Acquire) == call,
    ))
}

#[cfg(test)]
mod tests;
