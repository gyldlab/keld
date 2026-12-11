//! Bounded ownership regressions; no native execution is modeled as success.
use super::lifecycle::offer;
use super::{CallCharge, Cell, LocalCallBudget, LocalCalls, PendingCall, Rc, StorageSignal};
use crate::WebviewId;
use crate::native_document::{NativeCommitIdentity, NativeDocumentOwner};
use crate::original_call::queue::storage::StorageToken;
use crate::original_call::request_for_lease;
use crate::renderer_bridge::{RendererBridgeOperation, RendererRoleWitness};
use crate::renderer_contract::CheckedNativeDocumentLease;
use crate::resource_source::windows::tests::Fixture;
use crate::wv_link::AppPageCall;
use std::num::NonZeroU64;
use std::sync::{Arc, atomic::AtomicBool, mpsc::sync_channel};

// Owns the retained response's physical-disposal observation for this scenario.
struct RetainedResponse(Arc<AtomicBool>);

impl crate::renderer_bridge::NativeDataCharge for RetainedResponse {
    fn try_extend_storage(&self, _encoded: usize, _additional: usize) -> bool {
        true
    }
}

impl Drop for RetainedResponse {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Release);
    }
}

fn document() -> (
    Fixture,
    NativeDocumentOwner,
    CheckedNativeDocumentLease,
    RendererRoleWitness,
) {
    let fixture = Fixture::new();
    let source = fixture.source_arc();
    let mut owner = NativeDocumentOwner::new(WebviewId(19));
    owner.bind_source(&source).expect("retain source");
    let attempt = owner
        .begin_host_load(source.source_id())
        .expect("start load");
    let stamp = owner
        .commit_admitted(
            attempt,
            source.source_id(),
            NativeCommitIdentity(NonZeroU64::new(173).expect("fixture identity")),
        )
        .expect("modeled native commit");
    let lease = CheckedNativeDocumentLease(owner.lease_for(stamp).expect("checked lease"));
    let role = RendererRoleWitness::new(Arc::new(AtomicBool::new(false)));
    (fixture, owner, lease, role)
}

fn call(
    document: &CheckedNativeDocumentLease,
    role: &RendererRoleWitness,
    sequence: u32,
    effectful: bool,
) -> PendingCall {
    let preflight_storage = Arc::new(StorageSignal::new(None, document.stamp().view()));
    let send_storage = Arc::new(StorageSignal::new(None, document.stamp().view()));
    let preflight = effectful.then(|| {
        let mut request = request_for_lease(
            document.clone(),
            sequence,
            RendererBridgeOperation::Preflight {
                channel: "rendererReq".to_owned(),
            },
            Vec::new(),
        );
        request.role_witness = Some(role.clone());
        request.send_input = StorageToken::try_acquire(&preflight_storage);
        assert!(request.send_input.is_some());
        request
    });
    PendingCall {
        input: AppPageCall {
            document: "0123456789abcdef0123456789abcdef".to_owned(),
            call: sequence,
            method: if effectful { "request" } else { "listenOnce" }.to_owned(),
            args: Vec::new(),
        },
        document: document.clone(),
        role: role.clone(),
        epoch: *b"0123456789abcdef0123456789abcdef",
        topic: effectful.then(|| "rendererReq".to_owned()),
        preflight,
        abort: None,
        accepted: (!effectful).then_some(true),
        preflight_control: None,
        preflight_progress: super::PreflightProgress::default(),
        publication: super::PublicationProgress::default(),
        function: super::FunctionProgress::default(),
        send_progress: super::SendProgress::default(),
        cancelled: false,
        send: None,
        message: None,
        send_result: None,
        preflight_storage,
        send_storage,
        charge: Rc::new(CallCharge {
            bytes: Cell::new(0),
        }),
    }
}

#[test]
fn capture_merge_releases_only_the_temporary_record_not_live_backing() {
    let mut budget = LocalCallBudget::default();
    budget.reserve(64).expect("original backing paid");
    let original = Vec::<u8>::with_capacity(64);
    budget.reserve(32).expect("captured backing paid");
    let captured = Vec::<u8>::with_capacity(32);
    assert_eq!((original.capacity(), captured.capacity()), (64, 32));
    let charge = CallCharge {
        bytes: Cell::new(64),
    };
    let remaining = budget.remaining_storage();
    assert_eq!(budget.retained_records(), 2);

    charge
        .absorb_paid_capture(&mut budget, captured.capacity())
        .expect("merge same credit");

    assert_eq!(budget.retained_records(), 1);
    assert_eq!(charge.bytes.get(), 96);
    assert_eq!(budget.remaining_storage(), remaining);
    drop(captured);
    drop(original);
    budget
        .release(charge.bytes.get())
        .expect("physical disposal");
    assert!(budget.is_empty());
}

#[test]
fn logical_function_completion_cannot_dispose_actual_core_input() {
    let (_fixture, _owner, document, role) = document();
    let mut entry = call(&document, &role, 1, true);
    let (sender, receiver) = sync_channel(1);
    assert!(offer(&sender, &mut entry.preflight).expect("handoff"));
    entry.preflight_progress.sent = true;
    entry.publication.returned = true;
    entry.function.finished = true;
    entry.function.released = true;
    assert!(!entry.input_disposed());
    let request = receiver.recv().expect("same actual DTO");
    assert!(!entry.input_disposed());
    drop(request);
    assert!(entry.input_disposed());
}

#[test]
fn two_effectful_calls_keep_one_core_slot_while_local_calls_and_send_progress() {
    let (_fixture, _owner, document, role) = document();
    let mut calls = LocalCalls {
        entries: vec![
            call(&document, &role, 1, true),
            call(&document, &role, 2, true),
            call(&document, &role, 3, false),
        ],
        ..LocalCalls::default()
    };
    let (sender, receiver) = sync_channel(1);
    // Full retains the same first request without giving it a Core slot.
    let occupied = request_for_lease(
        document.clone(),
        0,
        RendererBridgeOperation::Registered,
        Vec::new(),
    );
    sender.try_send(occupied).expect("occupy bounded endpoint");
    calls.offer_next_preflight(&sender).expect("bounded retry");
    assert!(!calls.entries[0].preflight_progress.sent);
    assert!(calls.entries[0].preflight.is_some());
    drop(receiver.recv().expect("release endpoint position"));

    calls
        .offer_next_preflight(&sender)
        .expect("first preflight");
    calls
        .offer_next_preflight(&sender)
        .expect("second stays native");
    let first = receiver.recv().expect("first original request");
    assert_eq!(first.request, 1);
    assert!(receiver.try_recv().is_err());
    assert!(calls.entries[1].preflight.is_some());
    calls.entries[0].accepted = Some(true);
    calls.entries[0].publication.staged = true;
    drop(first);
    assert_eq!(
        calls
            .entries
            .iter()
            .position(super::PendingCall::publication_ready),
        Some(2),
        "a waiting effectful call does not block a ready local listener",
    );
    calls.entries[0].function.finished = true;
    calls
        .offer_next_preflight(&sender)
        .expect("completion is not slot release");
    assert!(receiver.try_recv().is_err());

    let first = &mut calls.entries[0];
    let mut send = request_for_lease(
        document.clone(),
        1,
        RendererBridgeOperation::Send {
            channel: "rendererReq".to_owned(),
            original_call: 1,
        },
        vec![1, 2, 3],
    );
    send.send_input = StorageToken::try_acquire(&first.send_storage);
    assert!(send.send_input.is_some());
    first.send = Some(send);
    first.message = Some(1);
    assert!(offer(&sender, &mut first.send).expect("Send progresses through same endpoint"));
    first.send_progress.handed_off = true;
    let actual_send = receiver.recv().expect("actual original Send");
    calls
        .offer_next_preflight(&sender)
        .expect("Send still owns slot");
    assert!(receiver.try_recv().is_err());
    drop(actual_send);
    // This unit test supplies only the already-observed native return fact.
    // The production post owner alone can record it after the actual API returns.
    calls.entries[0].send_progress.result_returned = true;
    calls
        .offer_next_preflight(&sender)
        .expect("second original now eligible");
    let second = receiver.recv().expect("second preflight");
    assert_eq!(second.request, 2);
    assert!(matches!(
        second.operation,
        RendererBridgeOperation::Preflight { .. }
    ));
}

#[test]
fn queued_successor_waits_for_same_abort_input_to_be_physically_disposed() {
    let (_fixture, _owner, document, role) = document();
    let mut calls = LocalCalls {
        entries: vec![
            call(&document, &role, 1, true),
            call(&document, &role, 2, true),
        ],
        ..LocalCalls::default()
    };
    let (sender, receiver) = sync_channel(1);
    calls
        .offer_next_preflight(&sender)
        .expect("first preflight");
    drop(receiver.recv().expect("Core disposed preflight request"));
    let first = &mut calls.entries[0];
    first.accepted = Some(true);
    first.function.finished = true;
    let mut abort = request_for_lease(
        document.clone(),
        1,
        RendererBridgeOperation::PreflightAborted,
        Vec::new(),
    );
    abort.send_input = StorageToken::try_acquire(&first.preflight_storage);
    assert!(abort.send_input.is_some());
    first.abort = Some(abort);
    assert!(offer(&sender, &mut first.abort).expect("same abort handoff"));
    first.preflight_progress.abort_sent = true;

    calls
        .offer_next_preflight(&sender)
        .expect("queued abort retains slot");
    let abort = receiver.recv().expect("same physical abort");
    assert!(matches!(
        abort.operation,
        RendererBridgeOperation::PreflightAborted
    ));
    calls
        .offer_next_preflight(&sender)
        .expect("received abort still retains slot");
    assert!(receiver.try_recv().is_err());
    drop(abort);
    calls
        .offer_next_preflight(&sender)
        .expect("physical abort disposal releases slot");
    assert_eq!(receiver.recv().expect("second preflight").request, 2);
}

#[test]
fn retired_unanswered_preflight_aborts_before_same_view_successor() {
    let (fixture, mut owner, document, role) = document();
    let mut calls = LocalCalls {
        entries: vec![call(&document, &role, 1, true)],
        ..LocalCalls::default()
    };
    let (sender, receiver) = sync_channel(1);
    calls
        .offer_next_preflight(&sender)
        .expect("original preflight");
    let original = receiver.try_recv().expect("Core retains original input");
    assert_eq!(calls.entries[0].accepted, None);
    calls.entries[0]
        .service_preflight_abort(&sender, false)
        .expect("live unanswered request remains pending");
    assert!(receiver.try_recv().is_err());

    let source = fixture.source_arc();
    let attempt = owner
        .begin_host_load(source.source_id())
        .expect("same view reload");
    let stamp = owner
        .commit_admitted(
            attempt,
            source.source_id(),
            NativeCommitIdentity(NonZeroU64::new(174).expect("successor identity")),
        )
        .expect("modeled successor commit");
    let successor = CheckedNativeDocumentLease(owner.lease_for(stamp).expect("successor lease"));
    assert!(!document.is_current());
    assert!(successor.is_current());
    assert_eq!(document.stamp().view(), successor.stamp().view());
    calls.entries.push(call(&successor, &role, 1, true));

    calls.entries[0]
        .service_preflight_abort(&sender, true)
        .expect("retired input remains physically held");
    calls
        .offer_next_preflight(&sender)
        .expect("successor stays queued");
    assert!(receiver.try_recv().is_err());
    assert!(!calls.entries[0].preflight_decided(false));
    drop(original);

    calls.entries[0]
        .service_preflight_abort(&sender, true)
        .expect("retirement uses existing abort");
    let abort = receiver
        .try_recv()
        .expect("retired unanswered preflight must send its original abort");
    assert!(matches!(
        abort.operation,
        RendererBridgeOperation::PreflightAborted
    ));
    assert_eq!(
        abort.navigation,
        u64::from(document.stamp().observed_generation())
    );
    assert_eq!(abort.request, 1);
    calls
        .offer_next_preflight(&sender)
        .expect("held abort retains slot");
    assert!(receiver.try_recv().is_err());
    assert!(!calls.entries[0].preflight_decided(false));
    drop(abort);

    assert!(calls.entries[0].preflight_decided(false));
    assert!(calls.entries[0].input_disposed());
    calls
        .offer_next_preflight(&sender)
        .expect("same view successor progresses");
    let next = receiver.try_recv().expect("successor preflight");
    assert_eq!(
        next.navigation,
        u64::from(successor.stamp().observed_generation())
    );
    assert_eq!(next.request, 1);
    assert!(matches!(
        next.operation,
        RendererBridgeOperation::Preflight { .. }
    ));
}

#[test]
fn unanswered_preflight_decision_requires_actual_abort_disposal() {
    let (_fixture, _owner, document, role) = document();
    let mut entry = call(&document, &role, 1, true);
    let (sender, receiver) = sync_channel(1);
    assert!(offer(&sender, &mut entry.preflight).expect("original handoff"));
    entry.preflight_progress.sent = true;
    drop(
        receiver
            .try_recv()
            .expect("Core drops original input without outcome"),
    );
    assert!(!entry.preflight_decided(false));

    let mut abort = request_for_lease(
        document.clone(),
        1,
        RendererBridgeOperation::PreflightAborted,
        Vec::new(),
    );
    abort.role_witness = Some(role.clone());
    abort.send_input = StorageToken::try_acquire(&entry.preflight_storage);
    assert!(abort.send_input.is_some());
    entry.abort = Some(abort);
    assert!(offer(&sender, &mut entry.abort).expect("abort handoff"));
    entry.preflight_progress.abort_sent = true;
    let retained = receiver.try_recv().expect("Core holds actual abort input");
    assert!(!entry.preflight_decided(false));
    assert!(!entry.input_disposed());
    drop(retained);
    assert!(
        entry.preflight_decided(false),
        "physical abort disposal settles the unanswered request"
    );
    assert!(entry.input_disposed());
    assert!(!entry.holds_preflight());
}

#[test]
fn nested_preflight_waits_for_own_response_backing_and_receipt_disposal() {
    use crate::original_event::PendingOriginalEvent;
    use crate::renderer_bridge::{NativeDataReservation, RendererBridgeOutcome};
    use crate::webview2::original_bridge::{event::NativeEvent, state::State};
    use std::sync::atomic::Ordering;

    let (fixture, owner, document, role) = document();
    let generation = u64::from(document.stamp().observed_generation());
    let dropped = Arc::new(AtomicBool::new(false));
    let mut outcome = Some(RendererBridgeOutcome::Event {
        webview: document.stamp().view(),
        navigation: generation,
        request: 9,
        channel: String::from("mainResp"),
        payload: vec![1, 2, 3],
        document: document.clone(),
        role: role.clone(),
        storage: Some(NativeDataReservation::from_owner(RetainedResponse(
            Arc::clone(&dropped),
        ))),
    });
    let event = NativeEvent::attach(&mut outcome, document.stamp().view(), &fixture.source_arc())
        .expect("same original DATA")
        .expect("retained response");
    assert!(outcome.is_none());
    let receipt = PendingOriginalEvent::begin_windows(
        &owner,
        9,
        document.clone(),
        "0123456789abcdef0123456789abcdef".to_owned(),
        role.clone(),
    )
    .expect("same response receipt");
    let mut state = State {
        calls: LocalCalls {
            entries: vec![
                call(&document, &role, 2, true),
                call(&document, &role, 3, false),
            ],
            ..LocalCalls::default()
        },
        pending_event: Some(event),
        event_receipt: Some(receipt),
        ..State::default()
    };
    let (sender, receiver) = sync_channel(1);

    state
        .offer_next_preflight_after_response(&sender)
        .expect("hold response");
    assert!(
        receiver.try_recv().is_err(),
        "nested preflight escaped retained mainResp"
    );
    assert!(!dropped.load(Ordering::Acquire));
    assert!(state.calls.entries[0].preflight.is_some());
    assert!(
        state.calls.entries[1].publication_ready(),
        "local listener remains eligible"
    );

    // Removing just the receipt is not physical disposal. The actual charge
    // remains held by NativeEvent and the same request is still queued.
    let receipt = state.event_receipt.take().unwrap();
    state
        .offer_next_preflight_after_response(&sender)
        .expect("hold backing");
    assert!(receiver.try_recv().is_err());
    assert!(!dropped.load(Ordering::Acquire));

    // Exercise the opposite partial state as a fault control. These explicit
    // drops model the existing flush's disposal cut; no COM or Core terminal
    // is fabricated by this test.
    state.event_receipt = Some(receipt);
    drop(state.pending_event.take());
    assert!(dropped.load(Ordering::Acquire));
    state
        .offer_next_preflight_after_response(&sender)
        .expect("hold receipt");
    assert!(receiver.try_recv().is_err());
    drop(state.event_receipt.take());

    // Existing bounded endpoint still retains the original request on Full.
    let occupied = request_for_lease(
        document.clone(),
        0,
        RendererBridgeOperation::Registered,
        Vec::new(),
    );
    sender.try_send(occupied).expect("fill endpoint");
    state
        .offer_next_preflight_after_response(&sender)
        .expect("full retains request");
    assert!(state.calls.entries[0].preflight.is_some());
    drop(receiver.recv().expect("release occupied endpoint"));
    state
        .offer_next_preflight_after_response(&sender)
        .expect("actual local disposal permits handoff");
    let next = receiver.try_recv().expect("exact same next preflight");
    assert_eq!(next.request, 2);
    assert_eq!(next.navigation, generation);
    assert!(matches!(
        next.operation,
        RendererBridgeOperation::Preflight { .. }
    ));
    state
        .offer_next_preflight_after_response(&sender)
        .expect("no duplicate");
    assert!(receiver.try_recv().is_err());
}
