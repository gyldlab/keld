//! GH-478 state contract. Real reader, writer and `AppKit` acceptance are separate.

use super::dialog_custody::{CancelResult, DialogCustody, DialogOwner, ReserveError, TerminalKind};
use super::{CorrelationId, PrimaryLinkIdentity};

// The wire field is named `nonce`, but this contract admits a monotonically
// increasing, generation-scoped operation sequence, not a cryptographic secret.
// Mint each test operation at runtime, preserving same/different-sequence assertions.
fn next_operation_sequence() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn owner(attempt: u32, correlation: u32) -> DialogOwner {
    DialogOwner {
        identity: PrimaryLinkIdentity::Fixture,
        attempt,
        correlation: CorrelationId(correlation),
        nonce: next_operation_sequence(),
        parent: None,
    }
}

#[test]
fn cancelled_original_gets_one_terminal_and_retains_capacity_until_quiescence() {
    let mut custody = DialogCustody::default();
    let original = owner(1, 7);
    let successor = owner(1, 9);
    assert_ne!(original.nonce, successor.nonce);
    custody.reserve(original).expect("first panel");
    assert_eq!(
        custody.cancel(original.identity, original.attempt, successor.nonce),
        CancelResult::NotFound,
        "a different operation's sequence cannot cancel the active one"
    );
    assert!(custody.may_present(original));
    assert_eq!(
        custody.cancel(original.identity, original.attempt, original.nonce),
        CancelResult::Requested
    );
    assert_eq!(
        custody.take_original_terminal(original),
        Some((CorrelationId(7), TerminalKind::Cancelled))
    );
    assert_eq!(custody.take_original_terminal(original), None);
    assert_eq!(custody.reserve(successor), Err(ReserveError::Busy));
    assert!(
        !custody.may_present(original),
        "tombstone suppresses queued UI"
    );
    assert!(
        !custody.commit_native_result(original),
        "late native result cannot defeat cancellation"
    );
    custody.quiesced(original).expect("native callback drained");
    assert_eq!(
        custody.cancel(original.identity, original.attempt, original.nonce),
        CancelResult::AlreadyCompleted
    );
    custody
        .reserve(successor)
        .expect("capacity released only after drain");
}

#[test]
fn foreign_generation_cannot_cancel_active_effect() {
    let mut custody = DialogCustody::default();
    let original = owner(1, 7);
    let other_operation = owner(1, 8);
    assert_ne!(original.nonce, other_operation.nonce);
    custody.reserve(original).expect("first panel");
    assert_eq!(
        custody.cancel(original.identity, 2, original.nonce),
        CancelResult::NotFound
    );
    assert_eq!(
        custody.cancel(original.identity, original.attempt, other_operation.nonce),
        CancelResult::NotFound
    );
    assert!(custody.may_present(original));
}

#[test]
fn committed_native_result_cannot_be_replaced_by_cancel_or_sent_twice() {
    let mut custody = DialogCustody::default();
    let original = owner(4, 19);
    let successor = owner(4, 20);
    assert_ne!(original.nonce, successor.nonce);
    custody.reserve(original).expect("first panel");
    assert!(custody.commit_native_result(original));
    assert!(!custody.commit_native_result(original));
    assert_eq!(
        custody.cancel(original.identity, original.attempt, successor.nonce),
        CancelResult::NotFound
    );
    assert_eq!(
        custody.cancel(original.identity, original.attempt, original.nonce),
        CancelResult::AlreadyCompleted
    );
    assert_eq!(
        custody.take_original_terminal(original),
        Some((CorrelationId(19), TerminalKind::NativeResult))
    );
    assert_eq!(custody.take_original_terminal(original), None);
    assert_eq!(custody.reserve(successor), Err(ReserveError::Busy));
    custody.quiesced(original).expect("native callback drained");
    custody.reserve(successor).expect("successor after drain");
}

#[test]
fn retired_generation_suppresses_wire_reply_but_keeps_native_custody() {
    let mut custody = DialogCustody::default();
    let original = owner(4, 21);
    // A different generation can legitimately restart its sequence at the
    // same value. The retired generation must still lose its authority.
    let successor = DialogOwner {
        nonce: original.nonce,
        ..owner(5, 22)
    };
    assert_ne!(original.attempt, successor.attempt);
    assert_eq!(original.nonce, successor.nonce);
    custody.reserve(original).expect("first panel");
    assert!(custody.retire(original.identity, 4));
    assert!(
        !custody.retire(original.identity, 4),
        "a repeated stop must not wake the main loop again"
    );
    assert!(!custody.may_present(original));
    assert_eq!(custody.take_original_terminal(original), None);
    assert_eq!(custody.reserve(successor), Err(ReserveError::Busy));
    custody
        .quiesced(original)
        .expect("retired native callback drained");
    custody
        .reserve(successor)
        .expect("new generation after drain");
    assert_eq!(
        custody.cancel(original.identity, original.attempt, original.nonce),
        CancelResult::NotFound
    );
}

#[test]
fn quiescence_without_outcome_or_retirement_is_not_a_release() {
    let mut custody = DialogCustody::default();
    let original = owner(1, 7);
    let successor = owner(1, 9);
    custody.reserve(original).expect("first panel");
    assert_eq!(
        custody.quiesced(original),
        Err(ReserveError::InvalidTransition)
    );
    assert!(custody.may_present(original));
    assert_eq!(custody.reserve(successor), Err(ReserveError::Busy));
}

#[test]
fn expiration_is_not_a_user_cancel_and_retains_capacity_until_native_drains() {
    let mut custody = DialogCustody::default();
    let initial = owner(3, 7);
    let successor = owner(3, 8);
    custody.reserve(initial).expect("first operation");
    assert!(custody.expire(initial));
    assert!(!custody.commit_native_result(initial));
    assert!(!custody.expire(initial));
    assert_eq!(
        custody.cancel(initial.identity, initial.attempt, initial.nonce),
        CancelResult::AlreadyCompleted
    );
    assert_eq!(
        custody.take_original_terminal(initial),
        Some((CorrelationId(7), TerminalKind::Expired))
    );
    assert_eq!(custody.reserve(successor), Err(ReserveError::Busy));
    custody
        .quiesced(initial)
        .expect("actual native panel drained");
    custody.reserve(successor).expect("next operation");
}

#[cfg(target_os = "macos")]
#[test]
fn presentation_start_orders_cancel_without_losing_the_native_owner() {
    let mut custody = DialogCustody::default();
    let before = owner(1, 11);
    custody.reserve(before).expect("first panel");
    assert!(custody.may_present(before));
    assert_eq!(
        custody.cancel(before.identity, before.attempt, before.nonce),
        CancelResult::Requested
    );
    assert!(!custody.claim_presentation(before));
    assert!(custody.take_original_terminal(before).is_some());
    custody
        .quiesced(before)
        .expect("cancelled before presentation");

    let after = owner(1, 12);
    custody.reserve(after).expect("second panel");
    assert!(custody.claim_presentation(after));
    assert!(!custody.claim_presentation(after));
    assert_eq!(
        custody.cancel(after.identity, after.attempt, after.nonce),
        CancelResult::Requested
    );
    assert!(custody.active_owner() == Some(after));
    assert!(!custody.may_present(after), "active panel needs dismissal");
}

#[cfg(target_os = "macos")]
#[test]
fn physical_completion_keeps_one_terminal_for_the_retirement_writer() {
    let mut custody = DialogCustody::default();
    let original = owner(1, 13);
    custody.reserve(original).expect("panel");
    assert!(custody.commit_native_result(original));
    custody.quiesced(original).expect("panel drained");
    assert!(custody.active_owner() == Some(original));
    assert_eq!(
        custody.claim_retirement_original_for(original.identity, original.attempt),
        Some(original.correlation)
    );
    assert_eq!(
        custody.claim_retirement_original_for(original.identity, original.attempt),
        None
    );
    assert!(custody.take_original_terminal(original).is_none());
    assert!(custody.active_owner().is_none());
}
