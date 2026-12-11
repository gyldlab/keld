//! Exact retained-source/role/custody controls. These do not prove COM delivery.
use super::super::current::NativePosition;
use super::*;
use crate::native_document::{NativeCommitIdentity, NativeDocumentOwner};
use crate::renderer_bridge::{
    NativeControlCharge, RendererRoleFence, RendererRoleWitness, RendererRouteRetirementFence,
    RouteRetirementPermit,
};
use crate::renderer_contract::NativeAttemptObservation;
use crate::resource_source::windows::tests::Fixture;
use std::num::NonZeroU64;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

const EPOCH: &str = "0123456789abcdef0123456789abcdef";

struct Fence(bool);
impl RendererRoleFence for Fence {
    fn try_admit_native(&self, admit: &mut dyn FnMut() -> bool) -> bool {
        self.0 && admit()
    }
}
impl RendererRouteRetirementFence for Fence {
    fn try_reserve_route_unavailable(
        &self,
        _document: &CheckedNativeDocumentLease,
        _encoded: usize,
        _accounted: usize,
    ) -> Option<NativeControlReservation> {
        panic!("route consumer must not reserve a replacement CONTROL slot");
    }
    fn try_admit_route_unavailable(
        &self,
        _document: &CheckedNativeDocumentLease,
        admit: &mut dyn FnMut() -> bool,
    ) -> bool {
        self.0 && admit()
    }
}

#[derive(Default)]
struct Accounting {
    dropped: AtomicUsize,
    grew: AtomicUsize,
    deny: AtomicBool,
}
struct Charge(Arc<Accounting>);
impl NativeControlCharge for Charge {
    fn try_extend(&self, _encoded: usize, _accounted: usize) -> bool {
        panic!("native preparation must grow the SAME retained slot");
    }
    fn try_extend_storage(&self, _encoded: usize, _additional: usize) -> bool {
        self.0.grew.fetch_add(1, Ordering::AcqRel);
        !self.0.deny.load(Ordering::Acquire)
    }
}
impl Drop for Charge {
    fn drop(&mut self) {
        self.0.dropped.fetch_add(1, Ordering::AcqRel);
    }
}
fn charge() -> (NativeControlReservation, Arc<Accounting>) {
    let accounting = Arc::new(Accounting::default());
    (
        NativeControlReservation::from_owner(Charge(Arc::clone(&accounting))),
        accounting,
    )
}
fn role(allow: bool) -> (RendererRoleWitness, Arc<AtomicBool>) {
    let stopped = Arc::new(AtomicBool::new(false));
    (
        RendererRoleWitness::with_fence(Arc::clone(&stopped), Arc::new(Fence(allow))),
        stopped,
    )
}
fn bind(
    source: &Fixture,
    owner: &mut NativeDocumentOwner,
    state: &mut State,
) -> CheckedNativeDocumentLease {
    bind_with_epoch(source, owner, state, EPOCH)
}

fn bind_with_epoch(
    source: &Fixture,
    owner: &mut NativeDocumentOwner,
    state: &mut State,
    epoch: &str,
) -> CheckedNativeDocumentLease {
    let attempt = NativeAttemptObservation(
        owner
            .begin_host_load(source.source_arc().source_id())
            .unwrap(),
    );
    state
        .binding
        .prepare_attempt(owner, attempt, epoch.into(), epoch.into())
        .unwrap();
    state.binding.clear_for_attempt();
    let stamp = owner
        .commit_admitted(
            attempt.0,
            source.source_arc().source_id(),
            NativeCommitIdentity(NonZeroU64::new(17).unwrap()),
        )
        .unwrap();
    let document = CheckedNativeDocumentLease(owner.lease_for(stamp).unwrap());
    let candidate = state.binding.take_matching_commit(owner).unwrap().unwrap();
    state.binding.finish_commit(owner, candidate).unwrap();
    document
}
fn bound(source: &Fixture) -> (NativeDocumentOwner, State, CheckedNativeDocumentLease) {
    let mut owner = NativeDocumentOwner::new(WebviewId(7));
    owner.bind_source(&source.source_arc()).unwrap();
    let mut state = State::default();
    let document = bind(source, &mut owner, &mut state);
    (owner, state, document)
}
fn outcome(
    document: &CheckedNativeDocumentLease,
    ready: bool,
    role: RendererRoleWitness,
    retirement: Option<RouteRetirementPermit>,
) -> (RendererBridgeOutcome, Arc<Accounting>) {
    let (control, accounting) = charge();
    (
        RendererBridgeOutcome::RouteState {
            webview: document.stamp().view(),
            navigation: u64::from(document.stamp().observed_generation()),
            ready,
            role,
            retirement,
            control: Some(control),
        },
        accounting,
    )
}
fn entry(
    control: &RouteControl,
    state: &mut State,
    owner: &NativeDocumentOwner,
    lease: &CheckedNativeDocumentLease,
    epoch: &[u8; 32],
) -> bool {
    RouteControl::commit_entry(
        &control.outcome,
        &control.document,
        &control.epoch,
        state,
        owner,
        lease,
        epoch,
    )
}

#[test]
fn capture_and_busy_attachment_preserve_input_until_fenced_route_entry() {
    let source = Fixture::new();
    let (owner, mut state, document) = bound(&source);
    let epoch = state.epoch().unwrap();
    let (current, _) = role(true);
    let (received, accounting) = outcome(&document, true, current.clone(), None);
    RouteControl::validate(&received, WebviewId(7), &owner, &state, &document, &epoch).unwrap();
    assert!(state.binding.route_role().is_none());
    let slot = NativePosition::new();
    let mut pending = Some(received);
    assert!(slot.attach(&mut pending, |value| {
        RouteControl::new(value, document.clone(), epoch)
    }));
    assert!(pending.is_none());
    assert!(state.binding.route_role().is_none());
    let (second, second_accounting) = outcome(&document, true, current.clone(), None);
    let mut pending = Some(second);
    assert!(!slot.attach(&mut pending, |value| {
        RouteControl::new(value, document.clone(), epoch)
    }));
    assert!(matches!(
        pending,
        Some(RendererBridgeOutcome::RouteState {
            control: Some(_),
            ..
        })
    ));
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 0);
    assert_eq!(second_accounting.dropped.load(Ordering::Acquire), 0);
    assert!(
        !slot
            .drive(|control| {
                assert!(state.binding.route_role().is_none());
                assert!(current.try_admit_native(&mut || {
                    entry(control, &mut state, &owner, &document, &epoch)
                }));
                assert!(state.binding.role_current(&current));
                Ok(Action::Keep)
            })
            .unwrap()
    );
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 0);
    assert!(slot.drive(|_| Ok(Action::Dispose)).unwrap());
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 1);
    assert_eq!(second_accounting.dropped.load(Ordering::Acquire), 0);
    drop(pending);
    assert_eq!(second_accounting.dropped.load(Ordering::Acquire), 1);
}

#[test]
fn foreign_same_number_lease_and_wrong_epoch_cannot_eagerly_change_route() {
    let source = Fixture::new();
    let (_owner, state, document) = bound(&source);
    let epoch = state.epoch().unwrap();
    let (incoming, _) = role(true);
    let (received, _) = outcome(&document, true, incoming, None);
    let control = RouteControl::new(received, document.clone(), epoch);
    let (other_owner, mut other_state, other_document) = bound(&source);
    assert_eq!(document.stamp().view(), other_document.stamp().view());
    assert_eq!(
        document.stamp().observed_generation(),
        other_document.stamp().observed_generation()
    );
    let (existing, _) = role(true);
    assert!(other_state.binding.observe_route(
        &other_owner,
        u64::from(other_document.stamp().observed_generation()),
        true,
        existing.clone(),
    ));
    assert!(!entry(
        &control,
        &mut other_state,
        &other_owner,
        &document,
        &epoch
    ));
    assert!(other_state.binding.role_current(&existing));
    assert!(!entry(
        &control,
        &mut other_state,
        &other_owner,
        &other_document,
        &epoch
    ));
    assert!(other_state.binding.role_current(&existing));

    let (received, _) = outcome(&other_document, true, role(true).0, None);
    let control = RouteControl::new(received, other_document.clone(), epoch);
    let mut wrong_epoch = epoch;
    wrong_epoch[0] = b'f';
    assert!(!entry(
        &control,
        &mut other_state,
        &other_owner,
        &other_document,
        &wrong_epoch
    ));
    assert!(other_state.binding.role_current(&existing));
}

#[test]
fn replacement_and_late_old_role_retirement_preserve_successor_route() {
    let source = Fixture::new();
    let (mut owner, mut state, old_document) = bound(&source);
    let epoch = state.epoch().unwrap();
    let (old, _) = role(true);
    let (received, _) = outcome(&old_document, true, old.clone(), None);
    let old_control = RouteControl::new(received, old_document.clone(), epoch);
    let new_document = bind(&source, &mut owner, &mut state);
    let (successor, _) = role(true);
    let navigation = u64::from(new_document.stamp().observed_generation());
    assert!(
        state
            .binding
            .observe_route(&owner, navigation, true, successor.clone())
    );
    assert!(!entry(
        &old_control,
        &mut state,
        &owner,
        &old_document,
        &epoch
    ));
    assert!(state.binding.role_current(&successor));

    let (late, _) = outcome(
        &new_document,
        false,
        old,
        Some(RouteRetirementPermit::from_owner(Arc::new(Fence(true)))),
    );
    let late_control = RouteControl::new(late, new_document.clone(), epoch);
    assert!(!entry(
        &late_control,
        &mut state,
        &owner,
        &new_document,
        &epoch
    ));
    assert!(state.binding.role_current(&successor));
}

#[test]
fn once_valid_numeric_epoch_cannot_reopen_recommitted_document_b() {
    const SUCCESSOR_EPOCH: &str = "fedcba9876543210fedcba9876543210";
    let source = Fixture::new();
    let (mut owner, mut state, old_document) = bound(&source);
    let a_epoch = state.epoch().unwrap();
    assert!(
        state.matches(&owner, &old_document, &a_epoch, false),
        "A's original qualified Host-issued app credential was valid",
    );
    let new_document = bind_with_epoch(&source, &mut owner, &mut state, SUCCESSOR_EPOCH);
    let b_epoch = state.epoch().unwrap();
    assert_ne!(a_epoch, b_epoch, "B uses a distinct Host-selected epoch");
    assert!(!old_document.is_current(), "B's commit must revoke A");
    let mut effects = 0_u32;
    for (document, nonce) in [(&old_document, &a_epoch), (&new_document, &a_epoch)] {
        if state.matches(&owner, document, nonce, false) {
            effects += 1;
        }
    }
    assert_eq!(
        effects, 0,
        "a previously valid A epoch must never enter B's numeric effect path",
    );
    assert!(
        state.matches(&owner, &new_document, &b_epoch, false),
        "refusing A cannot block the healthy current B binding",
    );
    assert!(!state.matches(&owner, &old_document, &b_epoch, false));
    owner.destroy();
    assert!(!state.matches(&owner, &new_document, &b_epoch, false));
}

#[test]
fn refused_fence_and_stopped_role_do_not_publish_from_a_live_boolean() {
    let source = Fixture::new();
    let (owner, mut state, document) = bound(&source);
    let epoch = state.epoch().unwrap();
    let (refused, _) = role(false);
    let (received, _) = outcome(&document, true, refused.clone(), None);
    let control = RouteControl::new(received, document.clone(), epoch);
    let mut called = false;
    assert!(!refused.try_admit_native(&mut || {
        called = true;
        entry(&control, &mut state, &owner, &document, &epoch)
    }));
    assert!(!called);
    assert!(state.binding.route_role().is_none());

    let (stopped, flag) = role(true);
    let (received, _) = outcome(&document, true, stopped.clone(), None);
    let control = RouteControl::new(received, document.clone(), epoch);
    flag.store(true, Ordering::Release);
    assert!(
        !stopped
            .try_admit_native(&mut || { entry(&control, &mut state, &owner, &document, &epoch) })
    );
    assert!(state.binding.route_role().is_none());
}

#[test]
fn absent_charge_and_ready_retirement_permit_refuse_without_consumption() {
    let source = Fixture::new();
    let (owner, state, document) = bound(&source);
    let epoch = state.epoch().unwrap();
    let (current, _) = role(true);
    let (mut received, accounting) = outcome(&document, true, current.clone(), None);
    let RendererBridgeOutcome::RouteState { control, .. } = &mut received else {
        panic!()
    };
    let retained = control.take();
    assert!(
        RouteControl::validate(&received, WebviewId(7), &owner, &state, &document, &epoch,)
            .is_err()
    );
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 0);
    let RendererBridgeOutcome::RouteState { control, .. } = &mut received else {
        panic!()
    };
    *control = retained;
    let RendererBridgeOutcome::RouteState { retirement, .. } = &mut received else {
        panic!()
    };
    *retirement = Some(RouteRetirementPermit::from_owner(Arc::new(Fence(true))));
    assert!(
        RouteControl::validate(&received, WebviewId(7), &owner, &state, &document, &epoch,)
            .is_err()
    );
    assert!(state.binding.route_role().is_none());
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 0);
}

#[test]
fn preparation_uses_same_charge_and_never_establishes_route_or_consumption() {
    let source = Fixture::new();
    let (_owner, state, document) = bound(&source);
    let epoch = state.epoch().unwrap();
    let (received, accounting) = outcome(&document, true, role(true).0, None);
    let mut control = RouteControl::new(received, document, epoch);
    control.prepare().unwrap();
    assert!(control.prepared.is_some());
    assert!(matches!(
        control.outcome,
        RendererBridgeOutcome::RouteState { control: None, .. }
    ));
    assert_eq!(accounting.grew.load(Ordering::Acquire), 1);
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 0);
    assert!(state.binding.route_role().is_none());
    assert!(matches!(control.dispose_if_quiescent(), Action::Dispose));
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 0);
    drop(control);
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 1);
}

#[test]
fn failed_native_storage_preparation_restores_the_original_control_token() {
    let source = Fixture::new();
    let (_owner, state, document) = bound(&source);
    let (received, accounting) = outcome(&document, true, role(true).0, None);
    accounting.deny.store(true, Ordering::Release);
    let mut control = RouteControl::new(received, document, state.epoch().unwrap());
    assert!(control.prepare().is_err());
    assert!(control.prepared.is_none());
    assert!(matches!(
        control.outcome,
        RendererBridgeOutcome::RouteState {
            control: Some(_),
            ..
        }
    ));
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 0);
    assert!(state.binding.route_role().is_none());
    drop(control);
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 1);
}

#[test]
fn retired_original_role_can_only_clear_its_own_still_current_route() {
    let source = Fixture::new();
    let (owner, mut state, document) = bound(&source);
    let epoch = state.epoch().unwrap();
    let (old, stopped) = role(true);
    let navigation = u64::from(document.stamp().observed_generation());
    assert!(
        state
            .binding
            .observe_route(&owner, navigation, true, old.clone())
    );
    stopped.store(true, Ordering::Release);
    let (received, _) = outcome(
        &document,
        false,
        old.clone(),
        Some(RouteRetirementPermit::from_owner(Arc::new(Fence(true)))),
    );
    RouteControl::validate(&received, WebviewId(7), &owner, &state, &document, &epoch).unwrap();
    let control = RouteControl::new(received, document.clone(), epoch);
    assert!(entry(&control, &mut state, &owner, &document, &epoch));
    assert!(state.binding.route_role().is_none());
}

#[test]
fn canonical_successor_can_enter_the_same_document_after_load_role_retirement() {
    let source = Fixture::new();
    let (owner, mut state, document) = bound(&source);
    let epoch = state.epoch().unwrap();
    let (load_caller, stopped) = role(true);
    assert!(state.binding.observe_route(
        &owner,
        u64::from(document.stamp().observed_generation()),
        true,
        load_caller.clone(),
    ));
    stopped.store(true, Ordering::Release);
    let (successor, _) = role(true);
    let (received, accounting) = outcome(&document, true, successor.clone(), None);
    assert!(
        RouteControl::validate(&received, WebviewId(7), &owner, &state, &document, &epoch,).is_ok(),
        "the old load caller is not current route authority"
    );
    let control = RouteControl::new(received, document.clone(), epoch);
    assert!(
        successor
            .try_admit_native(&mut || { entry(&control, &mut state, &owner, &document, &epoch) })
    );
    assert!(document.is_current());
    assert!(state.binding.role_current(&successor));
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 0);
    drop(control);
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 1);
}

#[test]
fn a_route_retired_before_capture_does_not_become_a_fatal_protocol_error() {
    let source = Fixture::new();
    let (owner, mut state, document) = bound(&source);
    let (old, stopped) = role(true);
    let (received, accounting) = outcome(&document, true, old, None);
    let (successor, _) = role(true);
    assert!(state.binding.observe_route(
        &owner,
        u64::from(document.stamp().observed_generation()),
        true,
        successor.clone(),
    ));
    let mut pending = Some(received);
    stopped.store(true, Ordering::Release);
    assert!(
        RouteControl::cancel_stale_pending(&mut pending, WebviewId(7), &owner, &state, false,)
            .unwrap()
    );
    assert!(pending.is_none());
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 1);
    assert!(state.binding.role_current(&successor));
    assert!(
        !RouteControl::cancel_stale_pending(&mut pending, WebviewId(7), &owner, &state, false,)
            .unwrap()
    );
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 1);
}

#[test]
fn stale_document_and_late_retirement_release_only_their_unentered_charge() {
    let source = Fixture::new();
    let (mut owner, mut state, old_document) = bound(&source);
    let (old, _) = role(true);
    let (received, accounting) = outcome(&old_document, true, old.clone(), None);
    let mut pending = Some(received);
    let current_document = bind(&source, &mut owner, &mut state);
    let (successor, _) = role(true);
    assert!(state.binding.observe_route(
        &owner,
        u64::from(current_document.stamp().observed_generation()),
        true,
        successor.clone(),
    ));
    assert!(
        RouteControl::cancel_stale_pending(&mut pending, WebviewId(7), &owner, &state, false,)
            .unwrap()
    );
    assert!(pending.is_none());
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 1);
    assert!(state.binding.role_current(&successor));

    let (late, late_accounting) = outcome(
        &current_document,
        false,
        old,
        Some(RouteRetirementPermit::from_owner(Arc::new(Fence(true)))),
    );
    let mut pending = Some(late);
    assert!(
        RouteControl::cancel_stale_pending(&mut pending, WebviewId(7), &owner, &state, false,)
            .unwrap()
    );
    assert!(pending.is_none());
    assert_eq!(late_accounting.dropped.load(Ordering::Acquire), 1);
    assert!(state.binding.role_current(&successor));
}

#[test]
fn terminal_owner_cancels_unentered_control_but_malformed_input_stays_owned() {
    let source = Fixture::new();
    let (owner, state, document) = bound(&source);
    let (current, _) = role(true);
    let (received, accounting) = outcome(&document, true, current.clone(), None);
    let mut pending = Some(received);
    assert!(
        !RouteControl::cancel_stale_pending(&mut pending, WebviewId(7), &owner, &state, false,)
            .unwrap()
    );
    assert!(pending.is_some());
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 0);
    assert!(
        RouteControl::cancel_stale_pending(&mut pending, WebviewId(7), &owner, &state, true,)
            .unwrap()
    );
    assert!(pending.is_none());
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 1);

    let (received, accounting) = outcome(&document, true, current, None);
    let mut pending = Some(received);
    assert!(
        RouteControl::cancel_stale_pending(&mut pending, WebviewId(8), &owner, &state, true,)
            .is_err()
    );
    let Some(RendererBridgeOutcome::RouteState { navigation, .. }) = pending.as_mut() else {
        panic!()
    };
    *navigation += 1;
    assert!(
        RouteControl::cancel_stale_pending(&mut pending, WebviewId(7), &owner, &state, true,)
            .is_err()
    );
    let Some(RendererBridgeOutcome::RouteState {
        navigation,
        control,
        ..
    }) = pending.as_mut()
    else {
        panic!()
    };
    *navigation -= 1;
    let retained = control.take();
    assert!(
        RouteControl::cancel_stale_pending(&mut pending, WebviewId(7), &owner, &state, true,)
            .is_err()
    );
    assert!(pending.is_some());
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 0);
    drop(pending);
    drop(retained);
    assert_eq!(accounting.dropped.load(Ordering::Acquire), 1);
    assert!(state.binding.route_role().is_none());
}
