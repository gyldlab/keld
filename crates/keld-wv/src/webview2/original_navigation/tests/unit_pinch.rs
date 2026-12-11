use super::{Harness, id};
use crate::WebviewId;
use crate::engine::{NativeNavigationContext, OriginalEntryQuery, OriginalNavigationFact};
use crate::renderer_bridge::RendererRoleWitness;
use crate::renderer_contract::NativeDocumentStamp;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

fn selected_harness() -> Harness {
    let mut h = Harness::new();
    h.navigation = super::super::OriginalNavigation::for_renderer(
        WebviewId(7),
        h.fixture.source_arc(),
        Some(crate::native_document::RendererLifetime::default()),
    )
    .unwrap();
    h
}

fn content_loading(h: &mut Harness, nav: u64, stopped: Arc<AtomicBool>) -> NativeDocumentStamp {
    let prepared = h
        .navigation
        .prepare(&OriginalEntryQuery::new("same=1").unwrap())
        .unwrap();
    let header = prepared.header_value().to_owned();
    let uri = prepared.uri().to_owned();
    let context = NativeNavigationContext::new(id(nav), WebviewId(7));
    h.navigation
        .begin_modeled_host_load(
            prepared.clone(),
            context,
            RendererRoleWitness::new(stopped),
            h.now,
        )
        .unwrap();
    assert!(prepared.begin_native_call());
    assert!(prepared.native_returned(true));
    let lease = h.navigation.resource_lease().unwrap();
    h.start(nav, &uri, &header);
    h.serve(usize::try_from(nav).unwrap(), lease, &uri, &header);
    let stamp = h
        .navigation
        .content_loading(id(nav), &uri, false, h.now)
        .unwrap()
        .unwrap();
    NativeDocumentStamp(stamp)
}

fn commit(h: &mut Harness, nav: u64, stopped: Arc<AtomicBool>) -> NativeDocumentStamp {
    let stamp = content_loading(h, nav, stopped);
    assert_eq!(
        h.navigation.navigation_completed(id(nav), true, h.now),
        Some(Ok(stamp.0))
    );
    stamp
}

#[test]
fn early_callback_needs_matching_native_return_and_publishes_only_once() {
    let mut h = selected_harness();
    let stamp = commit(&mut h, 92, Arc::new(AtomicBool::new(false)));
    let read = h
        .navigation
        .begin_unit_pinch_read(stamp, h.now)
        .unwrap()
        .unwrap();
    read.complete(true);
    assert!(h.navigation.take_unit_pinch_finish(h.now).is_none());
    read.submitted();
    assert!(
        h.navigation
            .begin_unit_pinch_read(stamp, h.now)
            .unwrap()
            .is_none()
    );
    let (_, fact) = h.navigation.take_unit_pinch_finish(h.now).unwrap();
    assert!(
        matches!(fact, OriginalNavigationFact::FinishedUnitPinchV1 { proof } if proof.stamp() == stamp)
    );
    assert!(h.navigation.take_unit_pinch_finish(h.now).is_none());
    assert!(
        h.navigation
            .begin_unit_pinch_read(stamp, h.now)
            .unwrap()
            .is_none()
    );
}

#[test]
fn replaced_same_uri_and_revoked_role_cannot_borrow_a_measurement() {
    let mut h = selected_harness();
    let stopped = Arc::new(AtomicBool::new(false));
    let first = commit(&mut h, 93, stopped.clone());
    let old = h
        .navigation
        .begin_unit_pinch_read(first, h.now)
        .unwrap()
        .unwrap();
    old.submitted();
    let newer = commit(&mut h, 94, stopped.clone());
    let fresh = h
        .navigation
        .begin_unit_pinch_read(newer, h.now)
        .unwrap()
        .unwrap();
    fresh.submitted();
    old.complete(true);
    assert!(h.navigation.take_unit_pinch_finish(h.now).is_none());
    stopped.store(true, Ordering::Release);
    fresh.complete(true);
    assert!(matches!(
        h.navigation.take_unit_pinch_finish(h.now),
        Some((_, OriginalNavigationFact::Failed { .. }))
    ));
    assert!(h.navigation.current_document().is_none());
}

#[test]
fn missing_and_nonunit_samples_refuse_the_matching_document() {
    for settle in [true, false] {
        let mut h = selected_harness();
        let stamp = commit(&mut h, 95, Arc::new(AtomicBool::new(false)));
        let read = h
            .navigation
            .begin_unit_pinch_read(stamp, h.now)
            .unwrap()
            .unwrap();
        read.submitted();
        assert_eq!(
            h.navigation.next_deadline(),
            h.now.checked_add(crate::INITIAL_MILESTONE_DEADLINE)
        );
        if settle {
            read.complete(false);
            assert!(matches!(
                h.navigation.take_unit_pinch_finish(h.now),
                Some((_, OriginalNavigationFact::Failed { .. }))
            ));
        } else {
            assert!(h.navigation.expire_unfinished(
                h.now + crate::INITIAL_MILESTONE_DEADLINE + Duration::from_millis(1)
            ));
        }
        assert!(h.navigation.current_document().is_none());
    }
}

#[test]
fn same_uri_successor_requires_its_own_successful_measurement() {
    let mut h = selected_harness();
    let role = Arc::new(AtomicBool::new(false));
    let previous = commit(&mut h, 62, Arc::clone(&role));
    let first_read = h
        .navigation
        .begin_unit_pinch_read(previous, h.now)
        .unwrap()
        .unwrap();
    first_read.submitted();
    let current = commit(&mut h, 63, role);
    let current_read = h
        .navigation
        .begin_unit_pinch_read(current, h.now)
        .unwrap()
        .unwrap();
    current_read.submitted();
    // A's actual result has no path to B's HostAttempt on the UI drive.
    first_read.complete(true);
    assert!(h.navigation.take_unit_pinch_finish(h.now).is_none());
    current_read.complete(true);
    let (context, fact) = h.navigation.take_unit_pinch_finish(h.now).unwrap();
    assert_eq!(context, NativeNavigationContext::new(id(63), WebviewId(7)));
    assert!(
        matches!(fact, OriginalNavigationFact::FinishedUnitPinchV1 {proof} if proof.stamp() == current)
    );
}

#[test]
fn result_available_after_original_load_deadline_cannot_publish_success() {
    let mut h = selected_harness();
    let stamp = commit(&mut h, 64, Arc::new(AtomicBool::new(false)));
    let read = h
        .navigation
        .begin_unit_pinch_read(stamp, h.now)
        .unwrap()
        .unwrap();
    read.submitted();
    read.complete(true);
    assert!(matches!(
        h.navigation
            .take_unit_pinch_finish(h.now + crate::INITIAL_MILESTONE_DEADLINE),
        Some((_, OriginalNavigationFact::Failed { .. }))
    ));
    assert!(h.navigation.current_document().is_none());
}
