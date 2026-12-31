//! Bounded GH540 physical-delivery ledger for the existing Core primary router.
//!
//! Native `DocumentOwner` provides one checked source and actual physical completion;
//! Runtime provides authenticated `PrimaryCallerContext`. This owner only retains
//! separate DATA and CONTROL charges. It mints neither document nor role identity.
//! Uses the canonical DTO, immutable Guard snapshot, existing Registry mapping,
//! current Runtime caller fence, ordered writer and native endpoint. No new
//! reader, transport, principal, policy parser or native document owner is created.

#[cfg(all(test, windows))]
pub(in crate::app_session) mod owned_tests;
#[cfg(windows)]
mod publication;
#[cfg(windows)]
pub(in crate::app_session) use publication::{
    RendererFailureDisposition, RendererRequestDisposition,
};
#[cfg(all(windows, feature = "profile-test-hooks", debug_assertions))]
pub(in crate::app_session) mod fresh_offer_observation;
#[cfg(windows)]
mod native_control;
#[cfg(windows)]
mod native_data;
#[cfg(windows)]
mod native_event_retirement;
#[cfg(windows)]
mod native_input_failure;
#[cfg(windows)]
mod native_scope;
#[cfg(windows)]
mod primary_terminal;
#[cfg(all(windows, feature = "profile-test-hooks", debug_assertions))]
pub(in crate::app_session) mod queued_close_observation;
#[cfg(windows)]
mod retirement;
#[cfg(all(windows, feature = "profile-test-hooks", debug_assertions))]
pub(in crate::app_session) mod x11_pressure;
#[cfg(windows)]
pub(super) use retirement::{CompatRetirementReply, PreparedCompatRetirement};

use super::PrimaryCallerContext;
use super::window_registry::{RendererRoute, WindowOwner};
use super::{
    ActivePrimaryGeneration, HostAppError, PrimaryRouterHandle, app_detail, app_ipc,
    with_primary_caller_locked,
};
#[cfg(any(not(windows), test))]
use super::{app_reply_write, encode, write_frame};
#[cfg(any(not(windows), test))]
use keld_guard::DenyReason;
use keld_guard::verified_manifest::VerifiedManifest;
use keld_guard::{Principal, RendererChannelQuery};
#[cfg(any(not(windows), test))]
use keld_ipc::IpcError;
#[cfg(any(not(windows), test))]
use keld_ipc::compat_control::CompatControlEvent;
#[cfg(not(windows))]
use keld_ipc::compat_control::DispatchCertainty;
use keld_ipc::compat_control::{
    self, CompatControlRequest, CompatControlResponse, ConsumerDisposition, TerminalDisposition,
};
use keld_ipc::frame::{CorrelationId, FrameKind};
use keld_ipc::guard_dispatch::{dispatch_privileged_query, preflight_privileged_query};
#[cfg(not(windows))]
use keld_ipc::link::AppLinkDeadlines as _;
use keld_ipc::{CallError, LifecycleResponse, SubscribeRefusal};
use keld_wv::WebviewId;
use keld_wv::renderer_bridge::{
    RendererBridgeOperation, RendererBridgeOutcome, RendererBridgeRequest, RendererRoleWitness,
};
use keld_wv::renderer_contract::CheckedNativeDocumentLease as MacNativeDocumentLease;
#[cfg(not(windows))]
use keld_wv::wv_link::WvDispatchCertainty;
use keld_wv::wv_link::{WvConsumerDisposition, WvTerminalDisposition};
#[cfg(any(not(windows), test))]
use std::collections::BTreeSet;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::{
    Mutex,
    mpsc::{Sender, SyncSender},
};

/// A native-checked source stamp. These numeric fields are not credentials.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NativeRouteKey {
    webview: u32,
    navigation: u32,
    message: u32,
}
impl NativeRouteKey {
    fn valid(self) -> bool {
        self.webview != 0 && self.navigation != 0 && self.message != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    RendererToMain,
    MainToRenderer,
}
impl Direction {
    const fn index(self) -> usize {
        match self {
            Self::RendererToMain => 0,
            Self::MainToRenderer => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Admission {
    AtCapacity,
    TooLarge,
    InvalidNativeIdentity,
}
/// One lane retains one encoded frame; both bridges admit the same value.
const MAX_DATA_RETAINED_BYTES: usize = compat_control::COMPAT_DATA_FRAME_BYTES;
const _: () =
    assert!(keld_wv::wv_link::MAX_COMPAT_PAYLOAD_LEN == compat_control::COMPAT_VALUE_BYTES);
const MAX_CONTROL_BYTES: usize = compat_control::COMPAT_CONTROL_FRAME_BYTES;
#[cfg(windows)]
const MAX_ALL_CONTROL_RETAINED_BYTES: usize = native_control::CONTROL_ACCOUNTED_BYTES;
#[cfg(not(windows))]
const MAX_ALL_CONTROL_RETAINED_BYTES: usize = 4 * MAX_CONTROL_BYTES;

#[cfg_attr(
    windows,
    expect(
        clippy::struct_excessive_bools,
        reason = "Independent native, consumer, preparation and storage facts share the fixed charged record."
    )
)]
struct Charge {
    key: NativeRouteKey,
    owner: PrimaryCallerContext,
    retained: usize,
    consumer_done: bool,
    native_done: bool,
    retired: bool,
    // Opaque native authority is retained, never recreated from the numeric key.
    document: Option<MacNativeDocumentLease>,
    pending_reply: Option<CorrelationId>,
    // Windows moves the consumer's own result to its retained publisher; the
    // legacy writer stores the already-validated wire terminal.
    #[cfg(windows)]
    terminal: Option<ConsumerDisposition>,
    #[cfg(not(windows))]
    terminal: Option<TerminalDisposition>,
    #[cfg(windows)]
    terminal_preparing: bool,
    // Diagnostic-only bounded sequence; never a permission or custody predicate.
    #[cfg(all(windows, feature = "profile-test-hooks", debug_assertions))]
    selected_source_sequence: u32,
    #[cfg(windows)]
    terminal_deadline: Option<std::time::Instant>,
    #[cfg(windows)]
    primary_write: Option<super::primary_writer::RetainedWrite>,
    #[cfg(windows)]
    retirement_write: Option<super::primary_writer::WriteObservation>,
    // Native backing belongs to this SAME DATA record through EventReleased.
    #[cfg(windows)]
    native_storage: Option<Arc<std::sync::atomic::AtomicBool>>,
    #[cfg(windows)]
    native_window: Option<keld_ipc::window::WindowRef>,
    #[cfg(windows)]
    event_release_sent: bool,
    // Alternative sealed native retirement, never a fabricated consumer/function receipt.
    #[cfg(windows)]
    native_retirement: Option<compat_control::DispatchCertainty>,
    // Exact metadata-only failed Host completion moved here after stale-source
    // classification. No second slot/queue or native DATA token is held here.
    #[cfg(windows)]
    retained_native_failure: Option<keld_wv::renderer_bridge::RetainedRendererEventFailure>,
}
impl Charge {
    fn event_obligations_settled(&self) -> bool {
        #[cfg(windows)]
        if self.native_retirement.is_some() {
            return true;
        }
        self.consumer_done && self.native_done
    }

    #[cfg(windows)]
    fn has_unadmitted_terminal(&self) -> bool {
        self.pending_reply.is_some()
            && (self.terminal_preparing
                || self.terminal.is_some()
                || self.native_retirement.is_some())
    }

    fn owned_by(&self, caller: &PrimaryCallerContext) -> bool {
        self.owner.attempt == caller.attempt
            && self.owner.identity == caller.identity
            && Arc::ptr_eq(&self.owner.reader_stop, &caller.reader_stop)
    }
}
struct ControlCharge {
    owner: PrimaryCallerContext,
    correlation: u32,
    retained: usize,
    // A non-clone native lease owns this exact release notification. It is
    // accounting custody only, never a role/document permission observation.
    #[cfg(windows)]
    native_release: Option<Arc<std::sync::atomic::AtomicBool>>,
    #[cfg(windows)]
    application_done: bool,
    #[cfg(windows)]
    encoded: usize,
    // The original correlated writer remains physically pending after a source
    // timeout. This observes its SAME slot/serial; it owns no payload or receipt.
    #[cfg(windows)]
    primary_write: Option<super::primary_writer::WriteObservation>,
    #[cfg(windows)]
    native_window: Option<keld_ipc::window::WindowRef>,
}
impl ControlCharge {
    fn owned_by(&self, caller: &PrimaryCallerContext) -> bool {
        self.owner.attempt == caller.attempt
            && self.owner.identity == caller.identity
            && Arc::ptr_eq(&self.owner.reader_stop, &caller.reader_stop)
    }
}

/// Lives across role changes for the entire Host application session.
/// Each direction owns one DATA lane and four CONTROL slots are independent.
struct CompatLedger {
    data: [Option<Charge>; 2],
    controls: [Option<ControlCharge>; 4],
    preflight: Option<PreflightAdmission>,
    #[cfg(windows)]
    control_progress: Option<super::primary_writer::PrimaryWriter>,
}
impl CompatLedger {
    const fn new() -> Self {
        Self {
            data: [None, None],
            controls: [None, None, None, None],
            preflight: None,
            #[cfg(windows)]
            control_progress: None,
        }
    }

    /// Caller must first authenticate the role, native document, and exact
    /// per-window topic grant. No raw page input may invoke this method.
    fn reserve(
        &mut self,
        direction: Direction,
        key: NativeRouteKey,
        caller: &PrimaryCallerContext,
        retained: usize,
    ) -> Result<(), Admission> {
        if !key.valid() {
            return Err(Admission::InvalidNativeIdentity);
        }
        if retained > MAX_DATA_RETAINED_BYTES
            || self.retained_bytes().saturating_add(retained)
                > 2 * MAX_DATA_RETAINED_BYTES + MAX_ALL_CONTROL_RETAINED_BYTES
        {
            return Err(Admission::TooLarge);
        }
        let slot = &mut self.data[direction.index()];
        if slot.is_some() || caller.reader_stop.load(Ordering::Acquire) {
            return Err(Admission::AtCapacity);
        }
        *slot = Some(Charge {
            key,
            owner: caller.clone(),
            retained,
            consumer_done: false,
            native_done: false,
            retired: false,
            document: None,
            pending_reply: None,
            terminal: None,
            #[cfg(windows)]
            terminal_preparing: false,
            #[cfg(all(windows, feature = "profile-test-hooks", debug_assertions))]
            selected_source_sequence: 0,
            #[cfg(windows)]
            terminal_deadline: None,
            #[cfg(windows)]
            primary_write: None,
            #[cfg(windows)]
            retirement_write: None,
            #[cfg(windows)]
            native_storage: None,
            #[cfg(windows)]
            native_window: None,
            #[cfg(windows)]
            event_release_sent: false,
            #[cfg(windows)]
            native_retirement: None,
            #[cfg(windows)]
            retained_native_failure: None,
        });
        Ok(())
    }

    fn occupied(&self, direction: Direction) -> bool {
        self.data[direction.index()].is_some()
    }

    fn pending_delivery(&self, caller: &PrimaryCallerContext, correlation: CorrelationId) -> bool {
        self.data[Direction::MainToRenderer.index()]
            .as_ref()
            .is_some_and(|charge| {
                charge.owned_by(caller) && charge.pending_reply == Some(correlation)
            })
    }

    /// The real `WorkerLink` must have advanced `R_BYTES` and `R_RECS` first.
    /// True only for the first receipt for this retained charge.
    fn consumer_released(
        &mut self,
        direction: Direction,
        key: NativeRouteKey,
        caller: &PrimaryCallerContext,
    ) -> bool {
        if let Some(charge) = &mut self.data[direction.index()]
            && charge.key == key
            && charge.owned_by(caller)
            && !charge.consumer_done
            && !caller.reader_stop.load(Ordering::Acquire)
        {
            charge.consumer_done = true;
            self.clear_if_complete(direction);
            return true;
        }
        false
    }

    /// This notification is legal only from worker19's native completion
    /// owner, never from a peer's consumed/released payload or timeout.
    fn native_quiesced(&mut self, direction: Direction, key: NativeRouteKey) {
        if let Some(charge) = &mut self.data[direction.index()]
            && charge.key == key
        {
            charge.native_done = true;
        }
        self.clear_if_complete(direction);
    }

    // A refused Send or native abort frees only its own undelivered preflight.
    // Neither a numeric call id nor a copied document stamp grants authority
    // over another native binding, and this never touches either DATA lane.
    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    fn clear_matching_preflight(
        &mut self,
        key: NativeRouteKey,
        invocation_id: u32,
        caller: &PrimaryCallerContext,
        document: Option<&MacNativeDocumentLease>,
    ) -> bool {
        let matched = self.preflight.as_ref().is_some_and(|preflight| {
            preflight.call == invocation_id
                && same_caller(&preflight.caller, caller)
                && document.is_some_and(|document| {
                    exact_document(document, key) && preflight.document.same_binding(document)
                })
        });
        if matched {
            self.preflight = None;
        }
        matched
    }

    #[cfg(any(not(windows), test))]
    fn document_retired(&mut self, webview: u32, navigation: u32) {
        if self.preflight.as_ref().is_some_and(|p| {
            p.document.stamp().view().0 == webview
                && p.document.stamp().observed_generation() == navigation
        }) {
            self.preflight = None; // observation only, no dispatched DATA
        }
        for charge in self.data.iter_mut().flatten() {
            if charge.key.webview == webview && charge.key.navigation == navigation {
                charge.retired = true;
            }
        }
    }

    fn role_retired(&mut self, caller: &PrimaryCallerContext) {
        if self
            .preflight
            .as_ref()
            .is_some_and(|p| same_caller(&p.caller, caller))
        {
            self.preflight = None; // never dispatched; no DATA charge is refunded
        }
        for charge in self.data.iter_mut().flatten() {
            if charge.owned_by(caller) {
                charge.retired = true;
            }
        }
    }

    /// Only canonical WorkerLink/Runtime AFTER proved ring/role drain.
    fn framework_quiesced_after_drain(
        &mut self,
        direction: Direction,
        key: NativeRouteKey,
        caller: &PrimaryCallerContext,
    ) {
        if direction != Direction::RendererToMain {
            return;
        }
        if let Some(charge) = &mut self.data[direction.index()]
            && charge.key == key
            && charge.owned_by(caller)
            && charge.retired
        {
            charge.consumer_done = true;
        }
        self.clear_if_complete(direction);
    }

    fn clear_if_complete(&mut self, direction: Direction) {
        if self.data[direction.index()].as_ref().is_some_and(|c| {
            #[cfg(windows)]
            if c.terminal_preparing || c.primary_write.is_some() || c.retirement_write.is_some() {
                return false;
            }
            #[cfg(windows)]
            if let Some(storage) = &c.native_storage
                && (!storage.load(Ordering::Acquire)
                    || (direction == Direction::MainToRenderer && !c.event_release_sent))
            {
                return false;
            }
            if direction == Direction::MainToRenderer {
                #[cfg(windows)]
                if c.pending_reply.is_some() {
                    return false;
                }
                c.event_obligations_settled()
            } else {
                c.consumer_done && c.native_done
            }
        }) {
            self.data[direction.index()] = None;
        }
    }

    fn reserve_control(
        &mut self,
        caller: &PrimaryCallerContext,
        correlation: u32,
        retained: usize,
    ) -> Result<(), Admission> {
        #[cfg(windows)]
        self.reap_native_controls();
        if retained > MAX_CONTROL_BYTES {
            return Err(Admission::TooLarge);
        }
        #[cfg(windows)]
        if self
            .control_accounted_bytes()
            .saturating_add(retained)
            .saturating_add(native_control::CONTROL_RECORD_BYTES)
            > native_control::CONTROL_ACCOUNTED_BYTES
        {
            return Err(Admission::TooLarge);
        }
        if correlation == 0 {
            return Err(Admission::InvalidNativeIdentity);
        }
        if caller.reader_stop.load(Ordering::Acquire) {
            return Err(Admission::AtCapacity);
        }
        if self
            .controls
            .iter()
            .flatten()
            .any(|c| c.owned_by(caller) && c.correlation == correlation)
        {
            return Err(Admission::AtCapacity);
        }
        let Some(slot) = self.controls.iter_mut().find(|slot| slot.is_none()) else {
            return Err(Admission::AtCapacity);
        };
        *slot = Some(ControlCharge {
            owner: caller.clone(),
            correlation,
            retained,
            #[cfg(windows)]
            native_release: None,
            #[cfg(windows)]
            application_done: false,
            #[cfg(windows)]
            encoded: retained,
            #[cfg(windows)]
            primary_write: None,
            #[cfg(windows)]
            native_window: None,
        });
        Ok(())
    }

    fn release_control(&mut self, caller: &PrimaryCallerContext, correlation: u32) {
        if let Some(slot) = self.controls.iter_mut().find(|slot| {
            slot.as_ref()
                .is_some_and(|c| c.owned_by(caller) && c.correlation == correlation)
        }) {
            #[cfg(windows)]
            if let Some(charge) = slot.as_mut() {
                charge.application_done = true;
            }
            #[cfg(not(windows))]
            {
                *slot = None;
            }
        }
        #[cfg(windows)]
        self.reap_native_controls();
    }

    #[cfg(test)]
    fn controls_in_flight(&self) -> usize {
        self.controls.iter().flatten().count()
    }

    fn retained_bytes(&self) -> usize {
        self.data
            .iter()
            .flatten()
            .map(|c| c.retained)
            .sum::<usize>()
            + self
                .controls
                .iter()
                .flatten()
                .map(|c| c.retained)
                .sum::<usize>()
    }
}

fn same_caller(left: &PrimaryCallerContext, right: &PrimaryCallerContext) -> bool {
    left.attempt == right.attempt
        && left.identity == right.identity
        && Arc::ptr_eq(&left.reader_stop, &right.reader_stop)
}

// Call only inside the existing current-caller fence. The captured native role
// must still own this preflight; resolving the latest caller is not authority.
fn preflight_role_matches(
    caller: &PrimaryCallerContext,
    role: Option<&RendererRoleWitness>,
) -> bool {
    role.is_some_and(|witness| witness.matches(&caller.reader_stop))
}

/// A busy lane is not an answer. The dispatcher keeps the owned request.
#[cfg(any(not(windows), test))]
#[cfg_attr(
    all(windows, test),
    expect(
        dead_code,
        reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
    )
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NamedDispatch {
    Settled,
    LaneBusy,
}

struct PreflightAdmission {
    caller: PrimaryCallerContext,
    document: MacNativeDocumentLease,
    call: u32,
    channel: String,
}

/// One application-session owner; retained across zero-window boot and Bun recovery.
/// The sender is the existing UI endpoint, never a new delivery queue.
pub(super) struct CompatSession {
    verified: VerifiedManifest,
    outcomes: Sender<RendererBridgeOutcome>,
    subscribed: Option<PrimaryCallerContext>,
    ledger: CompatLedger,
    #[cfg(all(windows, feature = "profile-test-hooks", debug_assertions))]
    x11_pressure: x11_pressure::PressureControl,
    #[cfg(all(windows, feature = "profile-test-hooks", debug_assertions))]
    x11_watch: Option<x11_pressure::PressureWatch>,
    /// Permitted preflights that met the occupied DATA lane, at most one per
    /// view. Busy is backpressure: only a real refusal may answer "denied",
    /// because the original call is then dropped without running.
    parked: VecDeque<RendererBridgeRequest>,
    /// The dispatcher's own bounded queue, used only to wake it for `parked`.
    lane_wake: Option<SyncSender<RendererBridgeRequest>>,
    #[cfg(any(not(windows), test))]
    /// Topics whose denial is already in the log, so a page cannot flood it.
    reported_denials: BTreeSet<String>,
}
impl CompatSession {
    /// The log line for a denied topic, once per topic. The page only learns
    /// that its call was refused. The last line says that the list is full, so
    /// a page that fills it cannot make a later denial look like none.
    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    fn denial_line(&mut self, topic: &str, reason: &DenyReason) -> Option<String> {
        const MAX_REPORTED: usize = 64;
        if self.reported_denials.len() >= MAX_REPORTED
            || !self.reported_denials.insert(topic.to_owned())
        {
            return None;
        }
        let mut line = format!("a page's message on {topic:?} was refused: {reason}");
        if self.reported_denials.len() == MAX_REPORTED {
            line.push_str(
                " This is the last refused message named here; restart the application to see others.",
            );
        }
        Some(line)
    }
    pub(super) fn new(verified: VerifiedManifest, outcomes: Sender<RendererBridgeOutcome>) -> Self {
        Self {
            verified,
            outcomes,
            subscribed: None,
            ledger: CompatLedger::new(),
            #[cfg(all(windows, feature = "profile-test-hooks", debug_assertions))]
            x11_pressure: x11_pressure::PressureControl::capture(),
            #[cfg(all(windows, feature = "profile-test-hooks", debug_assertions))]
            x11_watch: None,
            parked: VecDeque::new(),
            lane_wake: None,
            #[cfg(any(not(windows), test))]
            reported_denials: BTreeSet::new(),
        }
    }
    fn lane_busy(&self) -> bool {
        self.ledger.occupied(Direction::RendererToMain) || self.ledger.preflight.is_some()
    }
    /// Call after another thread may have freed the lane. A full queue needs no
    /// wake: its next dequeue re-examines `parked` after this release.
    fn wake_parked(&self) {
        if !self.parked.is_empty()
            && !self.lane_busy()
            && let Some(wake) = &self.lane_wake
        {
            let _ = wake.try_send(RendererBridgeRequest::lane_released());
        }
    }
    fn send(&self, outcome: RendererBridgeOutcome) -> Result<(), HostAppError> {
        self.outcomes
            .send(outcome)
            .map_err(|_| app_detail("compat native outcome", "existing native endpoint ended"))
    }
    // Reply settlement and native custody are separate. Both actual completion
    // witnesses and a settled reply are required, regardless of retirement order.
    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    fn release_completed_native_event_for(
        &mut self,
        key: NativeRouteKey,
    ) -> Result<(), HostAppError> {
        let direction = Direction::MainToRenderer;
        if self.ledger.data[direction.index()]
            .as_ref()
            .is_some_and(|charge| {
                charge.key == key
                    && charge.consumer_done
                    && charge.native_done
                    && charge.pending_reply.is_none()
            })
        {
            self.send(RendererBridgeOutcome::EventReleased {
                webview: WebviewId(key.webview),
                navigation: u64::from(key.navigation),
                request: key.message,
            })?;
            self.ledger.clear_if_complete(direction);
        }
        Ok(())
    }
    // Under the transition, current-generation and ledger locks. The primary
    // reader can reach this cut after both receipts but before the native
    // dispatcher reacquires current. Only one of them may settle this key.
    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    fn write_completed_native_event(
        &mut self,
        active: &mut ActivePrimaryGeneration,
        caller: &PrimaryCallerContext,
        key: NativeRouteKey,
        failed: &mut Option<u32>,
    ) -> Result<(), HostAppError> {
        let Some(charge) = &mut self.ledger.data[Direction::MainToRenderer.index()] else {
            return Ok(());
        };
        if charge.key != key
            || !charge.owned_by(caller)
            || !charge.consumer_done
            || !charge.native_done
        {
            return Ok(());
        }
        let Some(correlation) = charge.pending_reply else {
            return Ok(());
        };
        #[cfg(not(windows))]
        let disposition = charge.terminal.clone();
        #[cfg(windows)]
        let disposition = charge.terminal.clone().map(terminal);
        let Some(disposition) = disposition else {
            return Ok(());
        };
        let payload =
            compat_control::encode_response(&CompatControlResponse::Deliver { disposition })
                .map_err(|source| app_ipc("compat response", &source))?;
        match write_response_frame(active, correlation, &payload) {
            Ok(()) => {
                charge.pending_reply = None;
                self.release_completed_native_event_for(key)
            }
            Err(source) => {
                if matches!(source, IpcError::Io(_) | IpcError::Timeout) {
                    // A partially written terminal must never be retried by retirement.
                    charge.pending_reply = None;
                    *failed = Some(active.attempt);
                }
                Err(app_ipc("compat response writer", &source))
            }
        }
    }

    fn subscribed_to(&self, caller: &PrimaryCallerContext) -> bool {
        caller.identity.is_primary()
            && !caller.reader_stop.load(Ordering::Acquire)
            && self
                .subscribed
                .as_ref()
                .is_some_and(|owner| same_caller(owner, caller))
    }
}

fn key(request: &RendererBridgeRequest) -> Option<NativeRouteKey> {
    let navigation = u32::try_from(request.navigation()).ok()?;
    let key = NativeRouteKey {
        webview: request.webview().0,
        navigation,
        message: request.request(),
    };
    (key.valid()
        || (matches!(
            request.operation(),
            RendererBridgeOperation::Retired | RendererBridgeOperation::Registered
        ) && key.webview != 0
            && key.navigation != 0))
        .then_some(key)
}
fn exact_document(document: &MacNativeDocumentLease, key: NativeRouteKey) -> bool {
    document.stamp().view().0 == key.webview
        && document.stamp().observed_generation() == key.navigation
}
/// A receipt proves its document with the native lease. Only an event that never
/// reached a document has none; its exact key, matched by the caller, names it.
fn names_charged_document(request: &RendererBridgeRequest, charge: &Charge) -> bool {
    match request.document_lease() {
        Some(lease) => charge
            .document
            .as_ref()
            .is_some_and(|held| held.same_binding(lease)),
        #[cfg(not(windows))]
        None => matches!(
            request.operation(),
            RendererBridgeOperation::EventRetired {
                certainty: WvDispatchCertainty::NotDispatched,
            }
        ),
        #[cfg(windows)]
        None => false,
    }
}
#[cfg(any(not(windows), test))]
#[cfg_attr(
    all(windows, test),
    expect(
        dead_code,
        reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
    )
)]
fn refused_stale_send(
    request: &RendererBridgeRequest,
    key: NativeRouteKey,
) -> RendererBridgeOutcome {
    RendererBridgeOutcome::SendResult {
        webview: request.webview(),
        navigation: request.navigation(),
        request: key.message,
        disposition: WvTerminalDisposition::Refused {
            code: String::from("KELD-WV-011"),
            message: String::from("original send no longer has its admitted role and document"),
        },
        #[cfg(windows)]
        control: None,
    }
}

fn principal(route: &RendererRoute) -> Principal {
    Principal::Webview {
        id: route.document.stamp().view().0,
        generation: route.document.stamp().observed_generation(),
    }
}
fn query<'a>(
    session: &'a CompatSession,
    route: &'a RendererRoute,
    channel: &'a str,
) -> RendererChannelQuery<'a, 'a> {
    RendererChannelQuery {
        channel,
        current_window: session
            .verified
            .manifest()
            .window_channel_grants(route.window_key()),
    }
}
fn refused(detail: &'static str) -> CallError {
    CallError {
        code: String::from("KELD-WV-011"),
        message: detail.to_owned(),
    }
}
fn native_terminal(disposition: ConsumerDisposition) -> WvTerminalDisposition {
    match disposition {
        ConsumerDisposition::Consumed => WvTerminalDisposition::Consumed,
        ConsumerDisposition::NoListener => WvTerminalDisposition::NoListener,
        ConsumerDisposition::Refused { error } => WvTerminalDisposition::Refused {
            code: error.code,
            message: error.message,
        },
    }
}
fn consumer(disposition: &WvConsumerDisposition) -> ConsumerDisposition {
    match disposition {
        WvConsumerDisposition::Consumed => ConsumerDisposition::Consumed,
        WvConsumerDisposition::NoListener => ConsumerDisposition::NoListener,
        WvConsumerDisposition::Refused { code, message } => ConsumerDisposition::Refused {
            error: CallError {
                code: code.clone(),
                message: message.clone(),
            },
        },
    }
}
/// A page writes its own refusal. One that the application link would refuse to
/// encode must not end the session, so a fixed refusal takes its place.
fn terminal(disposition: ConsumerDisposition) -> TerminalDisposition {
    let disposition = match disposition {
        ConsumerDisposition::Consumed => TerminalDisposition::Consumed,
        ConsumerDisposition::NoListener => TerminalDisposition::NoListener,
        ConsumerDisposition::Refused { error } => TerminalDisposition::Refused { error },
    };
    let response = CompatControlResponse::Deliver { disposition };
    let valid = compat_control::validate_response(&response).is_ok();
    match response {
        CompatControlResponse::Deliver { disposition } if valid => disposition,
        _ => TerminalDisposition::Refused {
            error: CallError {
                code: String::from("KELD-COMPAT-103"),
                message: String::from("the page refused this event without a valid reason"),
            },
        },
    }
}
#[cfg(any(not(windows), test))]
#[cfg_attr(
    all(windows, test),
    expect(
        dead_code,
        reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
    )
)]
fn write_response(
    active: &mut ActivePrimaryGeneration,
    correlation: CorrelationId,
    response: &CompatControlResponse,
) -> Result<(), HostAppError> {
    let payload = compat_control::encode_response(response)
        .map_err(|source| app_ipc("compat response", &source))?;
    write_response_frame(active, correlation, &payload)
        .map_err(|source| app_reply_write("compat response writer", &source))
}

#[cfg(any(not(windows), test))]
#[cfg_attr(
    all(windows, test),
    expect(
        dead_code,
        reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
    )
)]
fn write_response_frame(
    active: &mut ActivePrimaryGeneration,
    correlation: CorrelationId,
    payload: &[u8],
) -> Result<(), IpcError> {
    write_frame(
        &mut active.writer,
        FrameKind::Reply,
        0,
        keld_ipc::channel_table::COMPAT_CONTROL.id(),
        correlation,
        payload,
    )
}

// As with GH527 terminal ERR delivery, retirement does not depend on an old
// peer remaining reachable. Encoding faults are not transport loss. The caller
// closes this writer; a failed/partial reply must never be retried.
#[cfg(not(windows))]
fn write_retirement_response(
    active: &mut ActivePrimaryGeneration,
    correlation: CorrelationId,
) -> Result<(), HostAppError> {
    let payload = compat_control::encode_response(&CompatControlResponse::Deliver {
        disposition: TerminalDisposition::RouteRetired {
            certainty: DispatchCertainty::OutcomeUnknown,
        },
    })
    .map_err(|source| app_ipc("compat retirement response", &source))?;
    if active
        .writer
        .set_app_link_write_deadline(Some(super::HOST_ANSWER_BUDGET))
        .is_err()
    {
        return Ok(());
    }
    match write_response_frame(active, correlation, &payload) {
        Ok(()) | Err(IpcError::Io(_) | IpcError::Timeout) => Ok(()),
        Err(source) => Err(app_ipc("compat retirement response writer", &source)),
    }
}
#[cfg(any(not(windows), test))]
#[cfg_attr(
    all(windows, test),
    expect(
        dead_code,
        reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
    )
)]
fn write_error(
    active: &mut ActivePrimaryGeneration,
    correlation: CorrelationId,
    error: &CallError,
) -> Result<(), HostAppError> {
    keld_ipc::write_call_error(
        &mut active.writer,
        keld_ipc::channel_table::COMPAT_CONTROL.id(),
        correlation,
        error,
    )
    .map_err(|source| app_reply_write("compat call refusal", &source))
}

// Record only an actual ordered app-link transport failure. Encoding,
// admission and native endpoint errors remain independent session faults.
#[cfg(any(not(windows), test))]
fn write_compat_event(
    active: &mut ActivePrimaryGeneration,
    payload: &[u8],
    phase: &'static str,
    failed: &mut Option<u32>,
) -> Result<(), HostAppError> {
    write_frame(
        &mut active.writer,
        FrameKind::Event,
        0,
        keld_ipc::channel_table::COMPAT_CONTROL.id(),
        CorrelationId(0),
        payload,
    )
    .map_err(|source| {
        if matches!(source, IpcError::Io(_) | IpcError::Timeout) {
            *failed = Some(active.attempt);
        }
        app_ipc(phase, &source)
    })
}

/// The caller retains the current primary and a Registry-qualified route.
/// This observation grants no channel permission or renderer DATA credit.
#[cfg(any(not(windows), test))]
fn write_document_bound(
    active: &mut ActivePrimaryGeneration,
    route: &RendererRoute,
    failed: &mut Option<u32>,
) -> Result<(), HostAppError> {
    if !route.document.is_current() {
        return Ok(());
    }
    let stamp = route.document.stamp();
    let payload = compat_control::encode_event(&CompatControlEvent::DocumentBound {
        webview: stamp.view().0,
        navigation: stamp.observed_generation(),
        window_id: route.window.id.0,
        window_incarnation: route.window.incarnation.0,
    })
    .map_err(|source| app_ipc("compat document binding", &source))?;
    write_compat_event(active, &payload, "compat document binding writer", failed)
}

// Only called after the existing final Guard and native lease check.
#[cfg(any(not(windows), test))]
#[cfg_attr(
    all(windows, test),
    expect(
        dead_code,
        reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
    )
)]
fn write_renderer_message(
    ledger: &mut CompatLedger,
    active: &mut ActivePrimaryGeneration,
    caller: &PrimaryCallerContext,
    route: &RendererRoute,
    key: NativeRouteKey,
    payload: &[u8],
    failed: &mut Option<u32>,
) -> Result<(), HostAppError> {
    ledger
        .reserve(Direction::RendererToMain, key, caller, payload.len())
        .map_err(|_| {
            app_detail(
                "compat renderer admission",
                "bounded renderer DATA lane is occupied",
            )
        })?;
    if let Some(charge) = &mut ledger.data[Direction::RendererToMain.index()] {
        charge.document = Some(route.document.clone());
    }
    ledger.preflight = None;
    write_compat_event(active, payload, "compat renderer event writer", failed)
}

impl PrimaryRouterHandle {
    #[cfg(not(windows))]
    pub(super) fn dispatch_renderer_request(
        &self,
        request: RendererBridgeRequest,
    ) -> Result<Option<RendererBridgeRequest>, HostAppError> {
        self.dispatch_renderer_request_legacy_policy(request)
    }
    #[cfg(not(windows))]
    pub(super) fn dispatch_compat(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        payload: Vec<u8>,
    ) -> Result<(), HostAppError> {
        self.dispatch_compat_legacy_policy(caller, correlation, payload)
    }
    #[cfg(not(windows))]
    pub(super) fn subscribe_compat(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        channel: u16,
    ) -> Result<bool, HostAppError> {
        self.subscribe_compat_legacy_policy(caller, correlation, channel)
    }

    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    fn with_native_compat_caller(
        &self,
        caller: &PrimaryCallerContext,
        dispatch: impl FnOnce(
            &mut Option<ActivePrimaryGeneration>,
            &mut Option<u32>,
        ) -> Result<(), HostAppError>,
    ) -> Result<(), HostAppError> {
        let mut failed = None;
        let result = with_primary_caller_locked(&self.current, &self.shutdown, caller, |current| {
            // The operation's Registry/compat guards must be dropped before
            // retirement re-enters those same owners.
            let result = dispatch(current, &mut failed);
            match (failed, result) {
                (Some(attempt), Err(primary)) => self
                    .retire_current_generation_locked(
                        current,
                        attempt,
                        "application call retired after failed native compatibility event",
                        "failed native compatibility link close",
                    )
                    .map_err(|cleanup| super::append_app_cleanup(primary, [Err(cleanup)])),
                (_, result) => result,
            }
        });
        // Runtime may re-enter retirement and observe old-process drain before
        // this dispatcher drops its original native input. Neither witness
        // refunds the other's retained DATA. Never retry a failed frame.
        if let Some(attempt) = failed {
            super::collapse_app_results([result, self.link_failed(attempt)])
        } else {
            result
        }
    }

    /// Called only with transition/current held and a Registry-qualified native
    /// Registered route for that exact current `WindowOwner`. Windows may be held:
    /// this final availability producer acquires only compat, never current or
    /// windows. It carries no topic permit and cannot authorize any delivery.
    #[cfg(any(not(windows), test))]
    pub(super) fn compat_registered_route_ready_locked(
        &self,
        caller: &PrimaryCallerContext,
        active: &mut ActivePrimaryGeneration,
        route: RendererRoute,
        failed: &mut Option<u32>,
    ) -> Result<(), HostAppError> {
        self.compat_registered_route_state_locked(caller, route, true, Some((active, failed)))
    }

    /// Caller owns the same current/Registry retirement cut and passes the
    /// exact affected registered route before clearing its Entry association.
    /// False is published only while that native lease is physically current;
    /// an already-revoked document is retired by its native owner, never by
    /// selecting a successor route from a late old navigation observation.
    #[cfg(any(not(windows), test))]
    pub(super) fn compat_registered_route_retired_locked(
        &self,
        caller: &PrimaryCallerContext,
        route: RendererRoute,
    ) -> Result<(), HostAppError> {
        self.compat_registered_route_state_locked(caller, route, false, None)
    }

    #[cfg(any(not(windows), test))]
    fn compat_registered_route_state_locked(
        &self,
        caller: &PrimaryCallerContext,
        route: RendererRoute,
        ready: bool,
        binding_writer: Option<(&mut ActivePrimaryGeneration, &mut Option<u32>)>,
    ) -> Result<(), HostAppError> {
        let Some(compat) = &self.compat else {
            return Ok(());
        };
        let state = compat
            .lock()
            .map_err(|_| app_detail("compat availability", "session lock poisoned"))?;
        if !route.document.is_current()
            || (ready && (!self.shutdown.is_running() || !state.subscribed_to(caller)))
        {
            return Ok(());
        }
        if let Some((active, failed)) = binding_writer {
            write_document_bound(active, &route, failed)?;
        }
        #[cfg(windows)]
        let mut state = state;
        #[cfg(windows)]
        let control = state
            .reserve_native_control(caller, 1, 1025, Arc::clone(compat))
            .ok_or_else(|| {
                app_detail(
                    "compat availability",
                    "existing CONTROL storage is occupied",
                )
            })?;
        let result = state.send(RendererBridgeOutcome::RouteState {
            webview: route.document.stamp().view(),
            navigation: u64::from(route.document.stamp().observed_generation()),
            ready,
            role: self.renderer_role_witness(caller),
            #[cfg(windows)]
            retirement: (!ready)
                .then(|| self.renderer_route_retirement(caller, &route))
                .flatten(),
            #[cfg(windows)]
            control: Some(control),
        });
        // Preserve the owned route snapshot through the send, then release it
        // at the existing local-lock-before-parameter end-of-call cut.
        drop(state);
        drop(route);
        result
    }

    /// Replay facts before Subscribe settles, or after a current Registered.
    /// Reuse the same Registry Entries; role loss always clears role binding.
    /// Window admission proves that this owner completed its window replay and
    /// could admit the matching load/commit. Only explicit Subscribe may rebind
    /// a separately retained, fully qualified physical document observation.
    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    fn compat_registered_document_bounds_locked(
        &self,
        caller: &PrimaryCallerContext,
        active: &mut ActivePrimaryGeneration,
        rebind_recovered: bool,
        failed: &mut Option<u32>,
    ) -> Result<bool, HostAppError> {
        let Some(windows) = &self.windows else {
            return Ok(false);
        };
        let mut windows = windows
            .lock()
            .map_err(|_| app_detail("compat document binding", "registry lock poisoned"))?;
        let owner = WindowOwner::new(caller.identity, caller.attempt);
        let rebound = rebind_recovered && windows.rebind_recovered_renderer_documents(owner);
        windows.for_each_registered_renderer_route(owner, |route| {
            if windows
                .admitted_renderer_window(owner, route.document.stamp().view())
                .ok()
                != Some(route.window)
            {
                return Ok(());
            }
            write_document_bound(active, &route, failed)
        })?;
        Ok(rebound)
    }

    /// Caller owns transition/current. Enumerate existing registered Entries;
    /// there is no second document list, retained readiness map or new epoch.
    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    fn compat_registered_routes_state_locked(
        &self,
        caller: &PrimaryCallerContext,
        ready: bool,
    ) -> Result<(), HostAppError> {
        let Some(windows) = &self.windows else {
            return Ok(());
        };
        let windows = windows
            .lock()
            .map_err(|_| app_detail("compat availability", "registry lock poisoned"))?;
        windows.for_each_registered_renderer_route(
            WindowOwner::new(caller.identity, caller.attempt),
            |route| {
                if ready {
                    // The preceding replay already wrote binding facts. Native
                    // availability waits for the successful Subscribed reply.
                    self.compat_registered_route_state_locked(caller, route, true, None)
                } else {
                    self.compat_registered_route_retired_locked(caller, route)
                }
            },
        )
    }

    /// Native Registered is an authenticated identity observation, independent
    /// of whether a Bun link already exists. It consumes no DATA/preflight credit.
    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    fn note_renderer_registered_legacy_policy(
        &self,
        request: &RendererBridgeRequest,
        key: NativeRouteKey,
    ) -> Result<(), HostAppError> {
        let Some(document) = request
            .document_lease()
            .filter(|document| document.is_current() && exact_document(document, key))
        else {
            return Ok(());
        };
        let Some(windows) = &self.windows else {
            return Ok(());
        };
        let registered = windows
            .lock()
            .map_err(|_| app_detail("compat native registration", "registry lock poisoned"))?
            .note_renderer_registered(request.webview(), document.clone());
        // Domain refusal is the default-deny result for stale/wrong-source or
        // unknown native views. It must never create availability or a retry.
        if registered.is_err() {
            return Ok(());
        }
        let caller = self
            .current
            .lock()
            .map_err(|_| app_detail("compat native registration", "generation lock poisoned"))?
            .as_ref()
            .map(|active| PrimaryCallerContext {
                attempt: active.attempt,
                identity: active.identity,
                reader_stop: Arc::clone(&active.reader_stop),
            });
        let Some(caller) = caller else {
            return Ok(());
        };
        self.with_native_compat_caller(&caller, |current, failed| {
            let active = current.as_mut().ok_or_else(|| {
                app_detail("compat native registration", "validated role disappeared")
            })?;
            let Some(compat) = &self.compat else {
                return Ok(());
            };
            let subscribed = compat
                .lock()
                .map_err(|_| app_detail("compat native registration", "session lock poisoned"))?
                .subscribed_to(&caller);
            if subscribed {
                self.compat_registered_document_bounds_locked(&caller, active, false, failed)?;
            }
            self.compat_registered_routes_state_locked(&caller, true)
        })
    }

    /// The existing actor transfers custody of its actual native input here.
    /// Only legacy Invoke is returned; named input is physically dropped before
    /// native-input quiescence can release its DATA charge.
    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    pub(super) fn dispatch_renderer_request_legacy_policy(
        &self,
        request: RendererBridgeRequest,
    ) -> Result<Option<RendererBridgeRequest>, HostAppError> {
        // Waiting calls go first, so no newcomer can overtake one forever.
        if matches!(
            request.operation(),
            RendererBridgeOperation::Preflight { .. }
        ) {
            self.dispatch_parked_preflights()?;
        }
        let legacy = match request.operation() {
            RendererBridgeOperation::Invoke => Some(request),
            RendererBridgeOperation::LaneReleased => None,
            _ => {
                self.dispatch_owned_renderer_request(request)?;
                None
            }
        };
        // Every dequeue ends here, so a preflight parked behind the lane runs
        // as soon as it is free, whichever request or thread released it.
        self.dispatch_parked_preflights()?;
        Ok(legacy)
    }

    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    fn dispatch_parked_preflights(&self) -> Result<(), HostAppError> {
        while let Some(parked) = self.next_parked_preflight()? {
            self.dispatch_owned_renderer_request(parked)?;
        }
        Ok(())
    }

    /// Install the dispatcher's own queue before native windows can use it.
    #[cfg(target_os = "macos")]
    pub(super) fn install_lane_wake(
        &self,
        wake: SyncSender<RendererBridgeRequest>,
    ) -> Result<(), HostAppError> {
        if let Some(compat) = &self.compat {
            compat
                .lock()
                .map_err(|_| app_detail("compat lane wake", "session lock poisoned"))?
                .lane_wake = Some(wake);
        }
        Ok(())
    }

    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    fn next_parked_preflight(&self) -> Result<Option<RendererBridgeRequest>, HostAppError> {
        let Some(compat) = &self.compat else {
            return Ok(None);
        };
        let mut state = compat
            .lock()
            .map_err(|_| app_detail("compat parked preflight", "session lock poisoned"))?;
        if state.lane_busy() {
            return Ok(None);
        }
        Ok(state.parked.pop_front())
    }

    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    fn dispatch_owned_renderer_request(
        &self,
        request: RendererBridgeRequest,
    ) -> Result<(), HostAppError> {
        let physical_input = if matches!(request.operation(), RendererBridgeOperation::Send { .. })
        {
            key(&request).zip(request.document_lease().cloned())
        } else {
            None
        };
        let result = self.dispatch_named_renderer_request_legacy_policy(&request);
        if matches!(result, Ok(NamedDispatch::LaneBusy))
            && let Some(compat) = &self.compat
        {
            let mut state = compat
                .lock()
                .map_err(|_| app_detail("compat parked preflight", "session lock poisoned"))?;
            // A view owns one pending call, so a newer one replaces a dead one.
            state
                .parked
                .retain(|parked| parked.webview() != request.webview());
            state.parked.push_back(request);
            return Ok(());
        }
        drop(request); // releases the actual native payload and charged frame facts
        if let (Some(compat), Some((key, document))) = (&self.compat, physical_input) {
            let mut state = compat.lock().map_err(|_| {
                app_detail("compat inbound physical release", "session lock poisoned")
            })?;
            let exact = state.ledger.data[Direction::RendererToMain.index()]
                .as_ref()
                .is_some_and(|charge| {
                    charge.key == key
                        && charge
                            .document
                            .as_ref()
                            .is_some_and(|held| held.stamp() == document.stamp())
                });
            if exact {
                state.ledger.native_quiesced(Direction::RendererToMain, key);
            }
        }
        result.map(|_| ())
    }

    /// Operates on borrowed input while this owner retains its physical charge.
    #[allow(
        clippy::too_many_lines,
        reason = "one native endpoint dispatch keeps final writer/Guard and both release witnesses visible"
    )]
    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    fn dispatch_named_renderer_request_legacy_policy(
        &self,
        request: &RendererBridgeRequest,
    ) -> Result<NamedDispatch, HostAppError> {
        let Some(compat) = &self.compat else {
            return Ok(NamedDispatch::Settled);
        };
        let Some(key) = key(request) else {
            return Err(app_detail(
                "compat native request",
                "native request has an invalid selector",
            ));
        };
        if matches!(request.operation(), RendererBridgeOperation::Registered) {
            self.note_renderer_registered_legacy_policy(request, key)?;
            return Ok(NamedDispatch::Settled);
        }
        // An abandoned call must not be admitted later: nobody would send for
        // it, and its reservation would hold the lane for every window.
        let retired = matches!(request.operation(), RendererBridgeOperation::Retired);
        if retired
            || matches!(
                request.operation(),
                RendererBridgeOperation::PreflightAborted
            )
        {
            compat
                .lock()
                .map_err(|_| app_detail("compat parked preflight", "session lock poisoned"))?
                .parked
                .retain(|parked| {
                    parked.webview() != request.webview()
                        || parked.navigation() != request.navigation()
                        || !(retired || parked.request() == request.request())
                });
        }
        let caller = {
            let state = compat
                .lock()
                .map_err(|_| app_detail("compat ledger", "session lock poisoned"))?;
            match request.operation() {
                RendererBridgeOperation::Send { .. }
                | RendererBridgeOperation::PreflightAborted => {
                    state.ledger.preflight.as_ref().map(|p| p.caller.clone())
                }
                RendererBridgeOperation::Consumed { .. }
                | RendererBridgeOperation::EventQuiesced { .. }
                | RendererBridgeOperation::EventRetired { .. } => state.ledger.data
                    [Direction::MainToRenderer.index()]
                .as_ref()
                .map(|c| c.owner.clone()),
                _ => None,
            }
        };
        let caller = if let Some(caller) = caller {
            Some(caller)
        } else if matches!(
            request.operation(),
            RendererBridgeOperation::Preflight { .. } | RendererBridgeOperation::Retired
        ) {
            self.current
                .lock()
                .map_err(|_| app_detail("compat role", "generation lock poisoned"))?
                .as_ref()
                .map(|active| PrimaryCallerContext {
                    attempt: active.attempt,
                    identity: active.identity,
                    reader_stop: Arc::clone(&active.reader_stop),
                })
        } else {
            None
        };
        let Some(caller) = caller else {
            let state = compat
                .lock()
                .map_err(|_| app_detail("compat ledger", "session lock poisoned"))?;
            match request.operation() {
                RendererBridgeOperation::Preflight { .. } => {
                    state.send(RendererBridgeOutcome::Preflight {
                        webview: request.webview(),
                        navigation: request.navigation(),
                        request: request.request(),
                        accepted: false,
                    })?;
                }
                RendererBridgeOperation::Send { .. } => {
                    #[cfg(windows)]
                    return Err(app_detail(
                        "compat retired terminal",
                        "original pending-record settlement authority is unavailable",
                    ));
                    #[cfg(not(windows))]
                    state.send(RendererBridgeOutcome::SendResult {
                        webview: request.webview(),
                        navigation: request.navigation(),
                        request: request.request(),
                        disposition: WvTerminalDisposition::RouteRetired {
                            certainty: WvDispatchCertainty::NotDispatched,
                        },
                    })?;
                }
                _ => {}
            }
            return Ok(NamedDispatch::Settled);
        };
        // Completion may outlive current role/document. It updates only the original
        // retained charge; final response still goes through that caller's fence.
        if matches!(
            request.operation(),
            RendererBridgeOperation::Consumed { .. }
                | RendererBridgeOperation::EventQuiesced { .. }
                | RendererBridgeOperation::EventRetired { .. }
        ) {
            self.complete_native_event(compat, &caller, key, request)?;
            return Ok(NamedDispatch::Settled);
        }
        let mut dispatched_to_owner = false;
        let mut settled = NamedDispatch::Settled;
        self.with_native_compat_caller(&caller, |current, failed| {
            dispatched_to_owner = true;
            let active = current
                .as_mut()
                .ok_or_else(|| app_detail("compat role", "validated role disappeared"))?;
            let mut state = compat
                .lock()
                .map_err(|_| app_detail("compat ledger", "session lock poisoned"))?;
            // Transition/current are held until admission finishes. Refuse a
            // delayed old-role call before any Registry lookup or reservation.
            if matches!(
                request.operation(),
                RendererBridgeOperation::Preflight { .. }
            ) && !preflight_role_matches(&caller, request.role_witness())
            {
                return state.send(RendererBridgeOutcome::Preflight {
                    webview: request.webview(),
                    navigation: request.navigation(),
                    request: request.request(),
                    accepted: false,
                });
            }
            if matches!(request.operation(), RendererBridgeOperation::Retired) {
                state.ledger.document_retired(key.webview, key.navigation);
                if state.subscribed_to(&caller) {
                    let payload =
                        compat_control::encode_event(&CompatControlEvent::DocumentRetired {
                            webview: key.webview,
                            navigation: key.navigation,
                        })
                        .map_err(|source| app_ipc("compat retirement event", &source))?;
                    write_compat_event(active, &payload, "compat retirement writer", failed)?;
                }
                return Ok(());
            }
            if matches!(
                request.operation(),
                RendererBridgeOperation::PreflightAborted
            ) {
                state.ledger.clear_matching_preflight(
                    key,
                    key.message,
                    &caller,
                    request.document_lease(),
                );
                return Ok(());
            }
            drop(state); // order: transition -> current -> Registry -> compat
            let route = if let Some(windows) = &self.windows {
                let mut windows = windows
                    .lock()
                    .map_err(|_| app_detail("compat window", "registry lock poisoned"))?;
                request
                    .document_lease()
                    .filter(|lease| lease.is_current() && exact_document(lease, key))
                    .and_then(|lease| {
                        windows
                            .admit_renderer_route(
                                WindowOwner::new(caller.identity, caller.attempt),
                                request.webview(),
                                lease.clone(),
                            )
                            .ok()
                    })
            } else {
                None
            };
            let mut state = compat
                .lock()
                .map_err(|_| app_detail("compat ledger", "session lock poisoned"))?;
            let accepted = request.url().is_some()
                && request.origin().is_some()
                && state.subscribed_to(&caller)
                && route
                    .as_ref()
                    .is_some_and(|route| route.document.is_current());
            match request.operation() {
                RendererBridgeOperation::Preflight { channel } => {
                    let decision = route.as_ref().filter(|_| accepted).map(|route| {
                        preflight_privileged_query(
                            state.verified.manifest(),
                            principal(route),
                            query(&state, route, channel),
                        )
                    });
                    if let Some(Err(reason)) = &decision
                        && let Some(line) = state.denial_line(channel, reason)
                    {
                        eprintln!("{line}");
                    }
                    let accepted = matches!(decision, Some(Ok(())))
                        && route.as_ref().is_some_and(|route| {
                            let (Some(url), Some(origin)) = (request.url(), request.origin())
                            else {
                                return false;
                            };
                            compat_control::encode_event(&CompatControlEvent::RendererMessage {
                                webview: key.webview,
                                navigation: key.navigation,
                                message: key.message,
                                window_id: route.window.id.0,
                                window_incarnation: route.window.incarnation.0,
                                url: url.to_owned(),
                                origin: origin.to_owned(),
                                topic: channel.clone(),
                                payload: Vec::new(),
                            })
                            .is_ok()
                        });
                    if accepted && state.lane_busy() {
                        settled = NamedDispatch::LaneBusy;
                        return Ok(());
                    }
                    if accepted {
                        let route = route.as_ref().ok_or_else(|| {
                            app_detail("compat preflight", "admitted native route disappeared")
                        })?;
                        state.ledger.preflight = Some(PreflightAdmission {
                            caller: caller.clone(),
                            document: route.document.clone(),
                            call: key.message,
                            channel: channel.clone(),
                        });
                    }
                    state.send(RendererBridgeOutcome::Preflight {
                        webview: request.webview(),
                        navigation: request.navigation(),
                        request: key.message,
                        accepted,
                    })
                }
                RendererBridgeOperation::Send {
                    channel,
                    original_call,
                } => {
                    #[cfg(windows)]
                    let native_control = state
                        .reserve_native_control(
                            &caller,
                            1,
                            MAX_CONTROL_BYTES + 1024,
                            Arc::clone(compat),
                        )
                        .ok_or_else(|| {
                            app_detail(
                                "compat send terminal",
                                "existing CONTROL storage is occupied",
                            )
                        })?;
                    let admitted = accepted
                        && state.ledger.preflight.as_ref().is_some_and(|p| {
                            p.call == *original_call
                                && same_caller(&p.caller, &caller)
                                && p.channel == *channel
                                && route
                                    .as_ref()
                                    .is_some_and(|route| p.document.same_binding(&route.document))
                        });
                    if !admitted {
                        state.ledger.clear_matching_preflight(
                            key,
                            *original_call,
                            &caller,
                            request.document_lease(),
                        );
                        return state.send(RendererBridgeOutcome::SendResult {
                            webview: request.webview(),
                            navigation: request.navigation(),
                            request: key.message,
                            disposition: WvTerminalDisposition::Refused {
                                code: String::from("KELD-WV-011"),
                                message: String::from(
                                    "original send no longer has its admitted role and document",
                                ),
                            },
                            #[cfg(windows)]
                            control: Some(native_control),
                        });
                    }
                    let route = route.as_ref().ok_or_else(|| {
                        app_detail("compat send", "admitted native route disappeared")
                    })?;
                    let event = CompatControlEvent::RendererMessage {
                        webview: key.webview,
                        navigation: key.navigation,
                        message: key.message,
                        window_id: route.window.id.0,
                        window_incarnation: route.window.incarnation.0,
                        url: request
                            .url()
                            .ok_or_else(|| {
                                app_detail(
                                    "compat native provenance",
                                    "actual native frame URL is unavailable",
                                )
                            })?
                            .to_owned(),
                        origin: request
                            .origin()
                            .ok_or_else(|| {
                                app_detail(
                                    "compat native provenance",
                                    "actual native frame origin is unavailable",
                                )
                            })?
                            .to_owned(),
                        topic: channel.clone(),
                        payload: request.payload().to_vec(),
                    };
                    let payload = compat_control::encode_event(&event)
                        .map_err(|source| app_ipc("compat renderer event", &source))?;
                    // Only this callback can reserve/write. Repeat native currentness
                    // after encoding, then final exact Guard at the actual writer cut.
                    if !route.document.is_current() {
                        state.ledger.clear_matching_preflight(
                            key,
                            *original_call,
                            &caller,
                            request.document_lease(),
                        );
                        return state.send(refused_stale_send(request, key));
                    }
                    let CompatSession {
                        verified,
                        ledger,
                        outcomes,
                        ..
                    } = &mut *state;
                    let dispatched = dispatch_privileged_query(
                        verified.manifest(),
                        principal(route),
                        RendererChannelQuery {
                            channel,
                            current_window: verified
                                .manifest()
                                .window_channel_grants(route.window_key()),
                        },
                        |_| {
                            if !route.document.is_current() {
                                return Ok(());
                            }
                            // The outer custody owner sets native-input quiescence
                            // only after dropping this actual owned native request.
                            write_renderer_message(
                                ledger, active, &caller, route, key, &payload, failed,
                            )
                        },
                    );
                    match dispatched {
                        Ok(result) => {
                            // The final Guard callback can observe revocation
                            // after route admission. No DATA was reserved in that
                            // case, so complete the original Send and its exact
                            // preflight rather than stranding the capacity slot.
                            if !route.document.is_current()
                                && ledger.clear_matching_preflight(
                                    key,
                                    *original_call,
                                    &caller,
                                    request.document_lease(),
                                )
                            {
                                outcomes
                                    .send(refused_stale_send(request, key))
                                    .map_err(|_| {
                                        app_detail(
                                            "compat native refusal",
                                            "existing native endpoint ended",
                                        )
                                    })?;
                            }
                            result
                        }
                        Err(reason) => {
                            ledger.preflight = None;
                            let error = CallError::from(&reason);
                            outcomes
                                .send(RendererBridgeOutcome::SendResult {
                                    webview: request.webview(),
                                    navigation: request.navigation(),
                                    request: key.message,
                                    disposition: WvTerminalDisposition::Refused {
                                        code: error.code,
                                        message: error.message,
                                    },
                                    #[cfg(windows)]
                                    control: Some(native_control),
                                })
                                .map_err(|_| {
                                    app_detail(
                                        "compat native refusal",
                                        "existing native endpoint ended",
                                    )
                                })
                        }
                    }
                }
                _ => Ok(()),
            }
        })?;
        if !dispatched_to_owner {
            let state = compat
                .lock()
                .map_err(|_| app_detail("compat retired admission", "session lock poisoned"))?;
            match request.operation() {
                RendererBridgeOperation::Preflight { .. } => {
                    state.send(RendererBridgeOutcome::Preflight {
                        webview: request.webview(),
                        navigation: request.navigation(),
                        request: request.request(),
                        accepted: false,
                    })?;
                }
                RendererBridgeOperation::Send { .. } => {
                    #[cfg(windows)]
                    return Err(app_detail(
                        "compat retired terminal",
                        "original pending-record settlement authority is unavailable",
                    ));
                    #[cfg(not(windows))]
                    state.send(RendererBridgeOutcome::SendResult {
                        webview: request.webview(),
                        navigation: request.navigation(),
                        request: request.request(),
                        disposition: WvTerminalDisposition::RouteRetired {
                            certainty: WvDispatchCertainty::NotDispatched,
                        },
                    })?;
                }
                _ => {}
            }
        }
        Ok(settled)
    }

    /// Only deferred replies retain a CALL correlation across reader turns.
    /// Renderer messages use a separate namespace. A fresh control CALL must
    /// remain decodable even when both DATA directions are occupied.
    pub(super) fn compat_call_admission(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
    ) -> keld_ipc::link::GuardedCallAdmission {
        use keld_ipc::link::GuardedCallAdmission;
        let Some(compat) = &self.compat else {
            return GuardedCallAdmission::RejectSession;
        };
        let Ok(state) = compat.lock() else {
            return GuardedCallAdmission::RejectSession;
        };
        if state.ledger.pending_delivery(caller, correlation) {
            GuardedCallAdmission::RejectSession
        } else {
            GuardedCallAdmission::Admit
        }
    }

    /// Called by the sole canonical primary reader after shared header admission.
    #[allow(
        clippy::too_many_lines,
        reason = "sole canonical CALL dispatch keeps role fence, final Guard, and deferred terminal ownership together"
    )]
    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    pub(super) fn dispatch_compat_legacy_policy(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        payload: Vec<u8>,
    ) -> Result<(), HostAppError> {
        let Some(compat) = &self.compat else {
            return Err(app_detail("compat call", "compat service unavailable"));
        };
        self.with_native_compat_caller(caller, |current, failed| {
            let active = current
                .as_mut()
                .ok_or_else(|| app_detail("compat call", "validated role disappeared"))?;
            let request = compat_control::decode_request(&payload)
                .map_err(|source| app_ipc("compat request", &source))?;
            drop(payload); // original canonical frame bytes are physically released before effect admission
            let mut state = compat
                .lock()
                .map_err(|_| app_detail("compat ledger", "session lock poisoned"))?;
            if state.ledger.pending_delivery(caller, correlation) {
                return Err(app_ipc(
                    "compat correlation admission",
                    &IpcError::Protocol {
                        detail: "compat CALL reuses an already-pending correlation",
                    },
                ));
            }
            if !state.subscribed_to(caller) {
                return write_error(
                    active,
                    correlation,
                    &refused("current authenticated primary role has no compat subscription"),
                );
            }
            if state
                .ledger
                .reserve_control(
                    caller,
                    correlation.0,
                    compat_control::COMPAT_CONTROL_FRAME_BYTES,
                )
                .is_err()
            {
                return write_error(active, correlation, &CallError::admission_capacity());
            }
            if let CompatControlRequest::ReleaseConsumed {
                webview,
                navigation,
                message,
                disposition,
            } = request
            {
                let key = NativeRouteKey {
                    webview,
                    navigation,
                    message,
                };
                // This request is the actual WorkerLink post-R_BYTES/R_RECS
                // receipt. Unknown/stale/duplicate receipts free nothing and
                // must not emit a second terminal outcome.
                if state
                    .ledger
                    .consumer_released(Direction::RendererToMain, key, caller)
                {
                    #[cfg(windows)]
                    let control = state
                        .lease_existing_control(caller, correlation.0, 0, Arc::clone(compat))
                        .ok_or_else(|| {
                            app_detail(
                                "compat consumer terminal",
                                "original CONTROL custody is unavailable",
                            )
                        })?;
                    state.send(RendererBridgeOutcome::SendResult {
                        webview: WebviewId(webview),
                        navigation: u64::from(navigation),
                        request: message,
                        disposition: native_terminal(disposition),
                        #[cfg(windows)]
                        control: Some(control),
                    })?;
                    state.wake_parked();
                }
                let result = write_response(active, correlation, &CompatControlResponse::Released);
                state.ledger.release_control(caller, correlation.0);
                return result;
            }
            drop(state);
            let (webview, navigation, topic, value) = match request {
                CompatControlRequest::DeliverToOriginalDocument {
                    webview,
                    navigation,
                    topic,
                    payload,
                } => (webview, Some(navigation), topic, payload),
                CompatControlRequest::ReleaseConsumed { .. } => {
                    return Err(app_detail(
                        "compat call",
                        "release dispatch ownership changed",
                    ));
                }
            };
            let route = if let Some(windows) = &self.windows {
                windows
                    .lock()
                    .map_err(|_| app_detail("compat window", "registry lock poisoned"))?
                    .renderer_route(
                        WindowOwner::new(caller.identity, caller.attempt),
                        WebviewId(webview),
                        navigation,
                    )
                    .ok()
            } else {
                None
            };
            let mut state = compat
                .lock()
                .map_err(|_| app_detail("compat ledger", "session lock poisoned"))?;
            let result = (|| {
                let Some(route) = route.filter(|route| route.document.is_current()) else {
                    return write_response(
                        active,
                        correlation,
                        &CompatControlResponse::Deliver {
                            disposition: TerminalDisposition::Stale,
                        },
                    );
                };
                let key = NativeRouteKey {
                    webview,
                    navigation: route.document.stamp().observed_generation(),
                    message: correlation.0,
                };
                // Do not refuse a fresh delivery solely because a completed
                // predecessor is waiting for this same writer.
                if let Some(previous) = &state.ledger.data[Direction::MainToRenderer.index()] {
                    let previous = previous.key;
                    state.write_completed_native_event(active, caller, previous, failed)?;
                }
                if state.ledger.occupied(Direction::MainToRenderer) {
                    return write_error(active, correlation, &CallError::admission_capacity());
                }
                // Own fields are split so the only effect callback can mutate the
                // one ledger while borrowing the same immutable Guard snapshot.
                let CompatSession {
                    verified,
                    ledger,
                    outcomes,
                    ..
                } = &mut *state;
                let guarded = dispatch_privileged_query(
                    verified.manifest(),
                    principal(&route),
                    RendererChannelQuery {
                        channel: &topic,
                        current_window: verified
                            .manifest()
                            .window_channel_grants(route.window_key()),
                    },
                    |_| {
                        if !route.document.is_current() {
                            return write_response(
                                active,
                                correlation,
                                &CompatControlResponse::Deliver {
                                    disposition: TerminalDisposition::Stale,
                                },
                            );
                        }
                        ledger
                            .reserve(Direction::MainToRenderer, key, caller, value.len())
                            .map_err(|_| {
                                app_detail(
                                    "compat native admission",
                                    "bounded native DATA lane is occupied",
                                )
                            })?;
                        if let Some(charge) = &mut ledger.data[Direction::MainToRenderer.index()] {
                            charge.document = Some(route.document.clone());
                            charge.pending_reply = Some(correlation);
                        }
                        outcomes
                            .send(RendererBridgeOutcome::Event {
                                webview: WebviewId(webview),
                                navigation: u64::from(key.navigation),
                                request: key.message,
                                channel: topic.clone(),
                                payload: value,
                                #[cfg(windows)]
                                document: route.document.clone(),
                                #[cfg(windows)]
                                role: self.renderer_role_witness_for_window(caller, route.window),
                                #[cfg(windows)]
                                storage: None,
                            })
                            .map_err(|_| {
                                app_detail(
                                    "compat native event",
                                    "existing native endpoint ended after DATA admission",
                                )
                            })
                    },
                );
                match guarded {
                    Ok(result) => result,
                    Err(reason) => write_error(active, correlation, &CallError::from(&reason)),
                }
            })();
            state.ledger.release_control(caller, correlation.0);
            result
        })
    }

    #[expect(
        clippy::too_many_lines,
        reason = "Exact consumer and physical completion jointly own one deferred terminal write."
    )]
    fn complete_native_event(
        &self,
        compat: &Mutex<CompatSession>,
        caller: &PrimaryCallerContext,
        key: NativeRouteKey,
        request: &RendererBridgeRequest,
    ) -> Result<(), HostAppError> {
        {
            let mut state = compat
                .lock()
                .map_err(|_| app_detail("compat native completion", "session lock poisoned"))?;
            let Some(charge) = &mut state.ledger.data[Direction::MainToRenderer.index()] else {
                return Ok(());
            };
            if charge.key != key
                || !charge.owned_by(caller)
                || !names_charged_document(request, charge)
            {
                return Ok(());
            }
            #[cfg(windows)]
            if !native_event_retirement::request_has_original_role(request, charge) {
                return Ok(());
            }
            match request.operation() {
                RendererBridgeOperation::Consumed { disposition } => {
                    #[cfg(windows)]
                    if charge.native_retirement.is_some() {
                        return Ok(()); // first actual retirement terminal cannot be rewritten
                    }
                    if charge.consumer_done {
                        return Ok(());
                    }
                    #[cfg(windows)]
                    if let WvConsumerDisposition::Refused { code, message } = disposition {
                        let retained = charge
                            .retained
                            .checked_add(code.len())
                            .and_then(|bytes| bytes.checked_add(message.len()))
                            .filter(|bytes| *bytes <= MAX_DATA_RETAINED_BYTES)
                            .ok_or_else(|| {
                                app_detail(
                                    "compat consumer terminal",
                                    "original DATA storage cannot retain its terminal",
                                )
                            })?;
                        charge.retained = retained; // charge before cloning the copied native diagnostic
                    }
                    charge.consumer_done = true;
                    #[cfg(windows)]
                    {
                        charge.terminal = Some(consumer(disposition));
                    }
                    #[cfg(not(windows))]
                    {
                        charge.terminal = Some(terminal(consumer(disposition)));
                    }
                }
                RendererBridgeOperation::EventQuiesced { completed } => {
                    #[cfg(windows)]
                    if charge.native_retirement.is_some() {
                        return Ok(()); // sealed cancellation/Close already selected its terminal
                    }
                    if charge.native_done {
                        return Ok(());
                    }
                    // Windows evaluation has ended either way: the retained
                    // failure input and native retirement own its release. The
                    // legacy release path frees storage only after success.
                    #[cfg(windows)]
                    {
                        charge.native_done = true;
                    }
                    if !completed {
                        // Actual evaluation failure is not a consumer receipt or
                        // proof of no effect. Retain the charge and let the existing
                        // Fatal/session-tail path perform physical teardown.
                        return Err(app_detail(
                            "compat native evaluation",
                            "native event evaluation failed after a possible original effect; end this session without replaying the delivery",
                        ));
                    }
                    #[cfg(not(windows))]
                    {
                        charge.native_done = true; // actual successful WK evaluation completion only
                    }
                }
                #[cfg(not(windows))]
                RendererBridgeOperation::EventRetired { certainty } => {
                    // The native owner's last word: this document is gone, so
                    // neither remaining receipt can follow.
                    if !charge.consumer_done {
                        charge.consumer_done = true;
                        charge.terminal = Some(TerminalDisposition::RouteRetired {
                            certainty: match certainty {
                                WvDispatchCertainty::NotDispatched => {
                                    DispatchCertainty::NotDispatched
                                }
                                WvDispatchCertainty::OutcomeUnknown => {
                                    DispatchCertainty::OutcomeUnknown
                                }
                            },
                        });
                    }
                    charge.native_done = true;
                }
                _ => return Ok(()),
            }
            if !charge.event_obligations_settled() {
                return Ok(());
            }
            #[cfg(windows)]
            if charge.terminal_deadline.is_none() {
                charge.terminal_deadline =
                    Some(std::time::Instant::now() + keld_ipc::APP_LINK_IO_DEADLINE);
            }
            #[cfg(windows)]
            if charge.terminal_preparing
                || charge.primary_write.is_some()
                || charge.retirement_write.is_some()
            {
                drop(state);
                return self.service_compat_writer_progress();
            }
            #[cfg(windows)]
            if charge.pending_reply.is_none() {
                return state.release_completed_native_event();
            }
            #[cfg(not(windows))]
            if charge.pending_reply.is_none() {
                return state.release_completed_native_event_for(key);
            }
        }
        #[cfg(windows)]
        return self.service_compat_writer_progress();
        #[cfg(not(windows))]
        self.finish_completed_native_event(compat, caller, key)
    }

    // The caller has recorded both receipts. Recheck their exact owner under
    // the existing transition fence before attempting the one terminal write.
    #[cfg(not(windows))]
    fn finish_completed_native_event(
        &self,
        compat: &Mutex<CompatSession>,
        caller: &PrimaryCallerContext,
        key: NativeRouteKey,
    ) -> Result<(), HostAppError> {
        let mut failed_attempt = None;
        with_primary_caller_locked(&self.current, &self.shutdown, caller, |current| {
            let active = current.as_mut().ok_or_else(|| {
                app_detail("compat native completion", "validated role disappeared")
            })?;
            let mut state = compat
                .lock()
                .map_err(|_| app_detail("compat native completion", "session lock poisoned"))?;
            let result =
                state.write_completed_native_event(active, caller, key, &mut failed_attempt);
            if let Some(attempt) = failed_attempt {
                drop(state);
                self.retire_current_generation_locked(
                    current,
                    attempt,
                    "application call retired after failed compatibility delivery reply",
                    "failed compatibility delivery link close",
                )
            } else {
                result
            }
        })?;
        if let Some(attempt) = failed_attempt {
            // The generation owner can re-enter retirement. No locks are held.
            self.link_failed(attempt)?;
        }
        Ok(())
    }

    /// Table-derived supported guarded-event subscription, before window fallback.
    #[cfg(any(not(windows), test))]
    #[cfg_attr(
        all(windows, test),
        expect(
            dead_code,
            reason = "Keep the existing legacy publication path type-checked in Windows tests; its runtime callers are non-Windows."
        )
    )]
    pub(super) fn subscribe_compat_legacy_policy(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        channel: u16,
    ) -> Result<bool, HostAppError> {
        let entry = keld_ipc::channel_table::COMPAT_CONTROL;
        if channel != entry.wire_id() {
            return Ok(false);
        }
        with_primary_caller_locked(&self.current, &self.shutdown, caller, |current| {
            let active = current
                .as_mut()
                .ok_or_else(|| app_detail("compat Subscribe", "validated role disappeared"))?;
            let reason = if !entry.class().carries_host_events()
                || !matches!(
                    entry.authority(),
                    keld_ipc::channel_table::Authority::RendererChannelGuardQuery
                )
                || self.compat.is_none()
            {
                Some(SubscribeRefusal::NotSubscribable)
            } else if !caller.identity.is_primary() {
                Some(SubscribeRefusal::RoleNotAdmitted)
            } else {
                None
            };
            let response = reason.map_or(LifecycleResponse::Subscribed, |reason| {
                LifecycleResponse::SubscribeRefused { reason }
            });
            let accepted = matches!(response, LifecycleResponse::Subscribed);
            let already_subscribed = if accepted && let Some(compat) = &self.compat {
                // An in-progress or failed reply is not a live subscription.
                let mut state = compat
                    .lock()
                    .map_err(|_| app_detail("compat Subscribe", "session lock poisoned"))?;
                let previous = state.subscribed_to(caller);
                state.subscribed = None;
                previous
            } else {
                false
            };
            let rebound = if accepted {
                // Ordered on the same writer after this owner's window facts.
                // The API applies this replay before settling its Subscribe;
                // no native availability or DATA grant exists at this cut.
                // This is the primary reader's own synchronous operation.
                self.compat_registered_document_bounds_locked(caller, active, true, &mut None)?
            } else {
                false
            };
            let payload =
                encode(&response).map_err(|source| app_ipc("compat Subscribe", &source))?;
            write_frame(
                &mut active.writer,
                FrameKind::Reply,
                0,
                keld_ipc::LIFECYCLE_CHANNEL,
                correlation,
                &payload,
            )
            .map_err(|source| app_reply_write("compat Subscribe writer", &source))?;
            if accepted {
                if let Some(compat) = &self.compat {
                    compat
                        .lock()
                        .map_err(|_| app_detail("compat Subscribe", "session lock poisoned"))?
                        .subscribed = Some(caller.clone());
                }
                // Registered may have preceded Subscribe. Only this successful
                // writer cut can now publish availability for those live Entries.
                if !already_subscribed || rebound {
                    self.compat_registered_routes_state_locked(caller, true)?;
                }
            }
            Ok(())
        })?;
        Ok(true)
    }

    /// Physical primary-write failure cannot append any further frame to the
    /// damaged stream or wait on its own worker. The enclosing canonical role
    /// owner revokes/closes the same generation immediately after this cut.
    /// Native/ring storage is retained until its actual independent completion;
    /// clearing a dead-link reply correlation does not refund that DATA charge.
    #[cfg(windows)]
    pub(super) fn retire_compat_after_write_failure_locked(
        &self,
        active: &ActivePrimaryGeneration,
    ) -> Result<(), HostAppError> {
        let Some(compat) = &self.compat else {
            return Ok(());
        };
        let caller = PrimaryCallerContext {
            attempt: active.attempt,
            identity: active.identity,
            reader_stop: Arc::clone(&active.reader_stop),
        };
        let mut state = compat
            .lock()
            .map_err(|_| app_detail("compat failed writer retirement", "session lock poisoned"))?;
        if state
            .subscribed
            .as_ref()
            .is_some_and(|owner| same_caller(owner, &caller))
        {
            state.subscribed = None;
        }
        state.ledger.role_retired(&caller);
        let mut retained_selection = false;
        for charge in state.ledger.data.iter_mut().flatten() {
            if charge.owned_by(&caller) {
                if charge.has_unadmitted_terminal() {
                    retained_selection = true;
                } else {
                    charge.pending_reply = None;
                }
            }
        }
        if retained_selection {
            return Err(app_detail(
                "compat failed writer retirement",
                "selected original terminal remains retained without a qualified dead-link publication",
            ));
        }
        Ok(())
    }

    /// Parent already holds transition/current and calls BEFORE reader-stop/close.
    /// A terminal answer never recycles ambiguous native or ring work.
    #[cfg(not(windows))]
    pub(super) fn retire_compat_locked(
        &self,
        active: &mut ActivePrimaryGeneration,
    ) -> Result<(), HostAppError> {
        let Some(compat) = &self.compat else {
            return Ok(());
        };
        let caller = PrimaryCallerContext {
            attempt: active.attempt,
            identity: active.identity,
            reader_stop: Arc::clone(&active.reader_stop),
        };
        // Publish false before the owning Window retirement clears its role
        // binding. Keep cleanup running even if the native endpoint failed.
        let availability = self.compat_registered_routes_state_locked(&caller, false);
        let settlement = (|| {
            let mut state = compat
                .lock()
                .map_err(|_| app_detail("compat retirement", "session lock poisoned"))?;
            if state
                .subscribed
                .as_ref()
                .is_some_and(|owner| same_caller(owner, &caller))
            {
                state.subscribed = None;
            }
            state.ledger.role_retired(&caller);
            let mut terminals = [Ok(()), Ok(())];
            for direction in [Direction::RendererToMain, Direction::MainToRenderer] {
                let Some(charge) = &mut state.ledger.data[direction.index()] else {
                    continue;
                };
                if !charge.owned_by(&caller) {
                    continue;
                }
                let key = charge.key;
                // Each direction owns its independent terminal. A failed
                // native or role endpoint cannot skip the other settlement.
                if let Some(correlation) = charge.pending_reply.take()
                    && let Err(error) = write_retirement_response(active, correlation)
                {
                    terminals[direction.index()] = Err(error);
                    continue;
                }
                if direction == Direction::RendererToMain {
                    // A receipt already published the terminal outcome even
                    // if native input has not yet quiesced.
                    if !charge.consumer_done {
                        terminals[direction.index()] =
                            state.send(RendererBridgeOutcome::SendResult {
                                webview: WebviewId(key.webview),
                                navigation: u64::from(key.navigation),
                                request: key.message,
                                disposition: WvTerminalDisposition::RouteRetired {
                                    certainty: WvDispatchCertainty::OutcomeUnknown,
                                },
                            });
                    }
                } else {
                    // Both receipts may have arrived just before retirement
                    // acquired current. Complete the release here as well as
                    // when the final native receipt arrives after retirement.
                    terminals[direction.index()] = state.release_completed_native_event_for(key);
                }
            }
            super::collapse_app_results(terminals)
        })();
        super::collapse_app_results([availability, settlement])
    }

    /// Consume only the authenticated Runtime owner's actual physical-drain
    /// event. The existing charge retains Core's exact reader-stop Arc; an
    /// attempt number or a new Arc cannot manufacture that original caller.
    pub(super) fn compat_runtime_drained(
        &self,
        principal: keld_runtime::primary::RolePrincipal,
        attempt: u32,
    ) -> Result<(), HostAppError> {
        let caller = if let Some(compat) = &self.compat {
            let state = compat
                .lock()
                .map_err(|_| app_detail("compat Runtime drain", "session lock poisoned"))?;
            state.ledger.data[Direction::RendererToMain.index()]
                .as_ref()
                .filter(|charge| {
                    charge.retired
                        && charge.owner.attempt == attempt
                        && charge.owner.identity == super::PrimaryLinkIdentity::Role(principal)
                })
                .map(|charge| charge.owner.clone())
        } else {
            None
        };
        // Never hold the ledger across the shared drain transition.
        caller
            .as_ref()
            .map_or(Ok(()), |caller| self.compat_framework_drained(caller))
    }

    /// Only Runtime/WorkerLink owner after actual old-process/ring physical drain.
    /// Reader retirement, an EOF, a join alone or a peer field is insufficient.
    pub(super) fn compat_framework_drained(
        &self,
        caller: &PrimaryCallerContext,
    ) -> Result<(), HostAppError> {
        let Some(compat) = &self.compat else {
            return Ok(());
        };
        let mut state = compat
            .lock()
            .map_err(|_| app_detail("compat physical drain", "session lock poisoned"))?;
        let direction = Direction::RendererToMain;
        let key = state.ledger.data[direction.index()]
            .as_ref()
            .filter(|charge| charge.owned_by(caller))
            .map(|charge| charge.key);
        if let Some(key) = key {
            state
                .ledger
                .framework_quiesced_after_drain(direction, key, caller);
            state.wake_parked();
        }
        Ok(())
    }
}

#[cfg(test)]
mod test_fixture;

#[cfg(all(test, target_os = "macos"))]
mod availability_tests;

#[cfg(test)]
mod tests {
    use super::super::PrimaryLinkIdentity;
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn role() -> PrimaryCallerContext {
        PrimaryCallerContext {
            attempt: 1,
            identity: PrimaryLinkIdentity::Fixture,
            reader_stop: Arc::new(AtomicBool::new(false)),
        }
    }
    fn stamp(sequence: u32) -> NativeRouteKey {
        NativeRouteKey {
            webview: 9,
            navigation: 3,
            message: sequence,
        }
    }

    #[test]
    fn preflight_role_witness_accepts_exact_live_caller() {
        let owner = role();
        let witness = RendererRoleWitness::new(Arc::clone(&owner.reader_stop));
        assert!(preflight_role_matches(&owner, Some(&witness)));
        assert!(preflight_role_matches(
            &owner.clone(),
            Some(&witness.clone())
        ));
    }

    #[test]
    fn preflight_role_witness_rejects_foreign_live_reader() {
        let owner = role();
        let foreign = role();
        assert_eq!(owner.attempt, foreign.attempt);
        assert!(owner.identity == foreign.identity);
        let witness = RendererRoleWitness::new(Arc::clone(&foreign.reader_stop));
        assert!(witness.is_live());
        assert!(!preflight_role_matches(&owner, Some(&witness)));
    }

    #[test]
    fn preflight_role_witness_rejects_retired_owner_and_successor() {
        let owner = role();
        let witness = RendererRoleWitness::new(Arc::clone(&owner.reader_stop));
        owner.reader_stop.store(true, Ordering::Release);
        assert!(!preflight_role_matches(&owner, Some(&witness)));

        let successor = role();
        assert!(!preflight_role_matches(&successor, Some(&witness)));
        let current = RendererRoleWitness::new(Arc::clone(&successor.reader_stop));
        assert!(preflight_role_matches(&successor, Some(&current)));
    }

    #[test]
    fn preflight_role_witness_rejects_missing_owner() {
        assert!(!preflight_role_matches(&role(), None));
    }

    #[test]
    fn one_data_per_direction_and_duplicate_or_early_receipts() {
        let owner = role();
        let mut ledger = CompatLedger::new();
        ledger
            .reserve(Direction::RendererToMain, stamp(4), &owner, 2048)
            .expect("admitted");
        assert_eq!(
            ledger.reserve(Direction::RendererToMain, stamp(5), &owner, 0),
            Err(Admission::AtCapacity)
        );
        assert!(ledger.consumer_released(Direction::RendererToMain, stamp(4), &owner));
        assert!(ledger.occupied(Direction::RendererToMain));
        assert!(!ledger.consumer_released(Direction::RendererToMain, stamp(4), &owner));
        assert!(ledger.occupied(Direction::RendererToMain));
        ledger.native_quiesced(Direction::RendererToMain, stamp(4));
        assert!(!ledger.occupied(Direction::RendererToMain));
        assert!(!ledger.consumer_released(Direction::RendererToMain, stamp(4), &owner));
        assert_eq!(
            ledger.reserve(Direction::RendererToMain, stamp(5), &owner, 0),
            Ok(())
        );
    }

    #[test]
    fn native_completion_without_after_ring_consumer_receipt_retains_data() {
        let owner = role();
        let mut ledger = CompatLedger::new();
        ledger
            .reserve(Direction::MainToRenderer, stamp(1), &owner, 0)
            .expect("admitted");
        ledger.native_quiesced(Direction::MainToRenderer, stamp(1));
        assert!(ledger.occupied(Direction::MainToRenderer));
        ledger.consumer_released(Direction::MainToRenderer, stamp(1), &owner);
        assert!(!ledger.occupied(Direction::MainToRenderer));
    }

    #[test]
    fn wrong_role_same_numeric_attempt_and_wrong_document_cannot_free_charge() {
        let owner = role();
        let foreign = role();
        let mut ledger = CompatLedger::new();
        ledger
            .reserve(Direction::RendererToMain, stamp(4), &owner, 2)
            .expect("admitted");
        ledger.consumer_released(Direction::RendererToMain, stamp(4), &foreign);
        ledger.consumer_released(Direction::RendererToMain, stamp(99), &owner);
        ledger.native_quiesced(Direction::RendererToMain, stamp(99));
        assert!(ledger.occupied(Direction::RendererToMain));
        ledger.native_quiesced(Direction::RendererToMain, stamp(4));
        assert!(ledger.occupied(Direction::RendererToMain));
        ledger.consumer_released(Direction::RendererToMain, stamp(4), &owner);
        assert!(!ledger.occupied(Direction::RendererToMain));
    }

    #[test]
    fn retirement_never_recycles_ambiguous_work_for_the_successor() {
        let old = role();
        let successor = role();
        let mut ledger = CompatLedger::new();
        ledger
            .reserve(Direction::RendererToMain, stamp(1), &old, 1)
            .expect("admitted");
        ledger.role_retired(&old);
        ledger.document_retired(9, 3);
        assert_eq!(
            ledger.reserve(Direction::RendererToMain, stamp(2), &successor, 1),
            Err(Admission::AtCapacity)
        );
        ledger.consumer_released(Direction::RendererToMain, stamp(1), &successor);
        ledger.native_quiesced(Direction::RendererToMain, stamp(1));
        assert!(ledger.occupied(Direction::RendererToMain));
        ledger.framework_quiesced_after_drain(Direction::RendererToMain, stamp(1), &old);
        assert!(!ledger.occupied(Direction::RendererToMain));
        assert_eq!(
            ledger.reserve(Direction::RendererToMain, stamp(2), &successor, 1),
            Ok(())
        );
    }

    #[test]
    fn four_control_receipts_have_exact_correlation_and_byte_ownership() {
        let mut ledger = CompatLedger::new();
        let owner = role();
        let foreign = role();
        ledger
            .reserve(Direction::RendererToMain, stamp(1), &owner, 4096)
            .expect("data");
        for corr in 1..=4 {
            ledger.reserve_control(&owner, corr, 4096).expect("control");
        }
        assert_eq!(
            ledger.reserve_control(&owner, 5, 1),
            Err(Admission::AtCapacity)
        );
        assert_eq!(
            ledger.reserve_control(&owner, 6, 4097),
            Err(Admission::TooLarge)
        );
        ledger.release_control(&foreign, 1);
        ledger.release_control(&owner, 99);
        assert_eq!(ledger.controls_in_flight(), 4);
        ledger.release_control(&owner, 1);
        ledger.release_control(&owner, 1);
        assert_eq!(ledger.controls_in_flight(), 3);
        assert_eq!(ledger.reserve_control(&owner, 5, 1), Ok(()));
        assert_eq!(ledger.controls_in_flight(), 4);
    }

    #[test]
    fn ring_drain_never_substitutes_for_native_physical_quiescence() {
        let owner = role();
        let mut ledger = CompatLedger::new();
        ledger
            .reserve(Direction::RendererToMain, stamp(8), &owner, 64)
            .expect("renderer DATA");
        ledger.role_retired(&owner);
        ledger.framework_quiesced_after_drain(Direction::RendererToMain, stamp(8), &owner);
        assert!(ledger.occupied(Direction::RendererToMain));
        assert_eq!(ledger.retained_bytes(), 64);
        ledger.native_quiesced(Direction::RendererToMain, stamp(8));
        assert!(!ledger.occupied(Direction::RendererToMain));
    }

    #[test]
    fn framework_ring_drain_cannot_synthesize_native_consumer_completion() {
        let owner = role();
        let mut ledger = CompatLedger::new();
        ledger
            .reserve(Direction::MainToRenderer, stamp(7), &owner, 1024)
            .expect("native DATA");
        ledger.role_retired(&owner);
        ledger.native_quiesced(Direction::MainToRenderer, stamp(7));
        ledger.framework_quiesced_after_drain(Direction::MainToRenderer, stamp(7), &owner);
        assert!(ledger.occupied(Direction::MainToRenderer));
        assert_eq!(ledger.retained_bytes(), 1024);
        ledger.consumer_released(Direction::MainToRenderer, stamp(7), &owner);
        assert!(!ledger.occupied(Direction::MainToRenderer));
    }

    #[test]
    fn invalid_native_ids_and_bytes_refuse_before_retaining() {
        let mut ledger = CompatLedger::new();
        let owner = role();
        for bad in [
            NativeRouteKey {
                webview: 0,
                navigation: 1,
                message: 1,
            },
            NativeRouteKey {
                webview: 1,
                navigation: 0,
                message: 1,
            },
            NativeRouteKey {
                webview: 1,
                navigation: 1,
                message: 0,
            },
        ] {
            assert_eq!(
                ledger.reserve(Direction::RendererToMain, bad, &owner, 0),
                Err(Admission::InvalidNativeIdentity)
            );
        }
        assert_eq!(
            ledger.reserve(
                Direction::RendererToMain,
                stamp(1),
                &owner,
                MAX_DATA_RETAINED_BYTES + 1
            ),
            Err(Admission::TooLarge)
        );
        assert!(!ledger.occupied(Direction::RendererToMain));
    }
}
