use super::*;
use std::cell::Cell;

type Ledger = MenuQuit<(u32, u64)>;
const W: (u32, u64) = (7, 13);
const OTHER: (u32, u64) = (7, 14);

fn begun(now: Instant) -> Ledger {
    let mut l = Ledger::new();
    l.begin(1, None, now, |_| {
        panic!("programmatic Begin must not consume N")
    })
    .unwrap();
    l
}
fn prepared(now: Instant) -> (Ledger, u64) {
    let mut l = begun(now);
    let p = l.prepare(1, true, now).unwrap().prepared.unwrap();
    (l, p)
}

#[test]
fn contiguous_q_and_exact_duplicate_begin() {
    let now = Instant::now();
    let mut l = Ledger::new();
    assert_eq!(l.begin(0, None, now, |_| false), Err(Refusal::Sequence));
    assert_eq!(l.begin(2, None, now, |_| false), Err(Refusal::Sequence));
    let n_count = Cell::new(0);
    let first = l
        .begin(1, Some(9), now, |n| {
            assert_eq!(n, 9);
            n_count.set(n_count.get() + 1);
            true
        })
        .unwrap();
    assert_eq!(
        l.begin(1, Some(9), now, |_| panic!("native replay consumed N")),
        Ok(first)
    );
    assert_eq!(n_count.get(), 1);
    assert_eq!(
        l.begin(1, Some(10), now, |_| panic!("conflicting Begin consumed N")),
        Err(Refusal::Conflict)
    );
    assert_eq!(l.begin(2, None, now, |_| false), Err(Refusal::Conflict));
    assert_eq!(l.cancel(1, None, now).unwrap().phase, Phase::Canceled);
    assert_eq!(l.settle(1, Settled::Canceled), Ok(Settled::Canceled));
    assert_eq!(l.begin(1, None, now, |_| false), Err(Refusal::Sequence));
    assert_eq!(l.begin(3, None, now, |_| false), Err(Refusal::Sequence));
    assert_eq!(
        l.begin(2, None, now, |_| false).unwrap().phase,
        Phase::Begun
    );
}

#[test]
fn retirement_requires_ordered_absence_and_replay_preserves_kind() {
    let now = Instant::now();
    let mut l = Ledger::new();
    assert_eq!(l.retire_unadmitted(1), Err(Refusal::Sequence));
    assert_eq!(l.query(1, now), Ok(Query::NotAdmitted));
    assert_eq!(l.retire_unadmitted(1), Ok(Settled::RetiredUnadmitted));
    assert_eq!(l.retire_unadmitted(1), Ok(Settled::RetiredUnadmitted));
    assert_eq!(
        l.query(1, now),
        Ok(Query::Settled(Settled::RetiredUnadmitted))
    );
    assert_eq!(l.begin(1, None, now, |_| false), Err(Refusal::Sequence));
    assert_eq!(l.query(2, now), Ok(Query::NotAdmitted));
    l.begin(2, None, now, |_| false).unwrap();
    assert_eq!(l.retire_unadmitted(2), Err(Refusal::Conflict));
    assert!(matches!(l.query(2, now), Ok(Query::Active(_))));
    l.cancel(2, None, now).unwrap();
    assert_eq!(
        l.settle(2, Settled::Retained),
        Err(Refusal::SettlementMismatch)
    );
    assert_eq!(l.settle(2, Settled::Canceled), Ok(Settled::Canceled));
    assert_eq!(l.settle(2, Settled::Canceled), Ok(Settled::Canceled));
    assert_eq!(l.retire_unadmitted(2), Ok(Settled::Canceled));
    assert_eq!(l.query(1, now), Ok(Query::Stale));
    assert_eq!(l.retire_unadmitted(1), Err(Refusal::Sequence));
}

#[test]
fn sequence_and_token_exhaustion_refuse_without_wrapping() {
    let now = Instant::now();
    let mut l = Ledger::new();
    l.last = Some((u64::MAX, Settled::Canceled));
    assert_eq!(l.begin(0, None, now, |_| false), Err(Refusal::Exhausted));
    assert_eq!(l.query(0, now), Err(Refusal::Sequence));
    let mut l = begun(now);
    l.last_prepared = u64::MAX;
    assert_eq!(l.prepare(1, true, now), Err(Refusal::Exhausted));
    assert!(matches!(
        l.query(1, now),
        Ok(Query::Active(Snapshot {
            phase: Phase::Begun,
            prepared: None,
            ..
        }))
    ));
}

#[test]
fn conflicting_native_binding_preserves_accepted_n() {
    let now = Instant::now();
    let mut l = begun(now);
    assert_eq!(
        l.bind_native(1, 8, now, |_| false),
        Err(Refusal::IntentUnavailable)
    );
    let bound = l.bind_native(1, 9, now, |n| n == 9).unwrap();
    assert_eq!(bound.bound_native, Some(9));
    assert_eq!(
        l.bind_native(1, 10, now, |_| panic!(
            "conflict must not mutate native owner"
        )),
        Err(Refusal::Conflict)
    );
    assert_eq!(
        l.bind_native(1, 9, now, |_| panic!(
            "duplicate must not consume native owner"
        )),
        Ok(bound)
    );
    assert_eq!(
        l.bind_native(2, 9, now, |_| panic!("wrong Q must not touch owner")),
        Err(Refusal::Sequence)
    );
    l.cancel(1, None, now).unwrap();
    assert_eq!(
        l.bind_native(1, 11, now, |_| panic!("canceled Q must not bind")),
        Err(Refusal::Phase)
    );
    assert!(matches!(
        l.query(1, now),
        Ok(Query::Active(Snapshot {
            phase: Phase::Canceled,
            bound_native: Some(9),
            ..
        }))
    ));
}

#[test]
fn native_bind_does_not_reset_expiry_and_late_sweep_refuses_before_effect() {
    let now = Instant::now();
    let mut l = begun(now);
    l.bind_native(1, 9, now + Duration::from_secs(599), |_| true)
        .unwrap();
    let cutoff = now + ATTEMPT_LIFETIME;
    assert_eq!(l.sweep_admission(1, W, cutoff), Err(Refusal::Expired));
    assert!(matches!(
        l.query(1, cutoff),
        Ok(Query::Active(Snapshot {
            phase: Phase::Canceled,
            sweep: None,
            ..
        }))
    ));
    assert_eq!(
        l.bind_native(1, 10, cutoff, |_| panic!("expired Q must not consume N")),
        Err(Refusal::Phase)
    );
}

#[test]
fn exact_sweep_receipt_and_veto_are_sticky_after_destroyed() {
    let now = Instant::now();
    let mut l = begun(now);
    assert_eq!(l.sweep_admission(1, W, now), Ok(SweepAdmission::Admit));
    let sweep = Sweep {
        window: W,
        close_seq: 5,
    };
    l.record_sweep(1, sweep).unwrap();
    assert_eq!(
        l.sweep_admission(1, W, now),
        Ok(SweepAdmission::Replay(sweep))
    );
    assert_eq!(l.sweep_admission(1, OTHER, now), Err(Refusal::Conflict));
    l.veto_applied(Sweep {
        window: OTHER,
        close_seq: 5,
    });
    l.veto_applied(Sweep {
        window: W,
        close_seq: 6,
    });
    assert!(matches!(
        l.query(1, now),
        Ok(Query::Active(Snapshot {
            phase: Phase::Sweeping,
            ..
        }))
    ));
    l.veto_applied(sweep);
    l.physical_release(W);
    assert_eq!(l.prepare(1, true, now), Err(Refusal::Phase));
    assert!(matches!(
        l.query(1, now),
        Ok(Query::Active(Snapshot {
            phase: Phase::Canceled,
            ..
        }))
    ));
    l.settle(1, Settled::Canceled).unwrap();
    l.begin(2, None, now, |_| false).unwrap();
    assert_eq!(l.prepare(2, true, now).unwrap().phase, Phase::Prepared);
}

#[test]
fn physical_release_not_allow_or_foreign_incarnation_controls_prepare() {
    let now = Instant::now();
    let mut l = begun(now);
    l.record_sweep(
        1,
        Sweep {
            window: W,
            close_seq: 5,
        },
    )
    .unwrap();
    l.physical_release(OTHER);
    assert_eq!(l.prepare(1, true, now).unwrap().phase, Phase::Retained);
    let mut l = begun(now);
    l.record_sweep(
        1,
        Sweep {
            window: W,
            close_seq: 5,
        },
    )
    .unwrap();
    l.physical_release(W);
    assert_eq!(l.prepare(1, true, now).unwrap().phase, Phase::Prepared);
    let mut l = begun(now);
    assert_eq!(l.retain_unowned_close(1, W).unwrap().phase, Phase::Retained);
    assert_eq!(l.prepare(1, true, now), Err(Refusal::Phase));
}

#[test]
fn transient_admitted_create_invalidates_prepared_token_even_if_registry_zero_again() {
    let now = Instant::now();
    let (mut l, p) = prepared(now);
    l.create_admitted();
    assert_eq!(l.prepare(1, true, now).unwrap().phase, Phase::Invalidated);
    assert_eq!(
        l.begin_commit(1, p, now),
        Ok(CommitAdmission::Replay(Phase::Retained))
    );
    assert_eq!(
        l.finish_commit(
            1,
            p,
            now,
            CommitCut {
                running: true,
                census_zero: true,
                fs_drained: true
            },
            || panic!("invalidated token reserved")
        ),
        Ok(Phase::Retained)
    );
}

#[test]
fn prepare_requires_authoritative_zero_and_tokens_do_not_recycle() {
    let now = Instant::now();
    let mut l = begun(now);
    assert_eq!(l.prepare(1, false, now).unwrap().phase, Phase::Retained);
    l.settle(1, Settled::Retained).unwrap();
    l.begin(2, None, now, |_| false).unwrap();
    let p = l.prepare(2, true, now).unwrap().prepared.unwrap();
    assert_eq!(l.begin_commit(2, p + 1, now), Err(Refusal::Token));
    assert_eq!(l.cancel(2, None, now), Err(Refusal::Token));
    l.cancel(2, Some(p), now).unwrap();
    l.settle(2, Settled::Canceled).unwrap();
    l.begin(3, None, now, |_| false).unwrap();
    assert_ne!(l.prepare(3, true, now).unwrap().prepared.unwrap(), p);
}

#[test]
fn held_fs_terminal_lease_prevents_reserve_then_one_actual_reserve_wins() {
    let now = Instant::now();
    let (mut l, p) = prepared(now);
    assert_eq!(
        l.begin_commit(1, p, now),
        Ok(CommitAdmission::DrainUntil(now + DRAIN_LIFETIME))
    );
    assert!(l.blocks_fs_admission());
    assert_eq!(
        l.begin_commit(1, p, now),
        Ok(CommitAdmission::Replay(Phase::CommitDraining))
    );
    assert_eq!(
        l.finish_commit(
            1,
            p,
            now,
            CommitCut {
                running: true,
                census_zero: true,
                fs_drained: false
            },
            || panic!("FS still owns lease")
        ),
        Err(Refusal::Busy)
    );
    assert!(l.blocks_fs_admission());
    let reserves = Cell::new(0);
    assert_eq!(
        l.finish_commit(
            1,
            p,
            now,
            CommitCut {
                running: true,
                census_zero: true,
                fs_drained: true
            },
            || {
                reserves.set(1);
                true
            }
        ),
        Ok(Phase::Committed)
    );
    assert_eq!(
        l.finish_commit(
            1,
            p,
            now,
            CommitCut {
                running: true,
                census_zero: true,
                fs_drained: true
            },
            || panic!("duplicate reserve")
        ),
        Ok(Phase::Committed)
    );
    assert_eq!(reserves.get(), 1);
    assert_eq!(l.terminal(1, true), Ok(Phase::Accepted));
    assert_eq!(l.terminal(1, false), Err(Refusal::Phase));
    assert_eq!(l.settle(1, Settled::Retained), Err(Refusal::Phase));
    assert_eq!(l.begin(2, None, now, |_| false), Err(Refusal::Conflict));
}

#[test]
fn drain_cutoff_is_reversible_and_late_completion_cannot_reserve() {
    let now = Instant::now();
    let (mut l, p) = prepared(now);
    l.begin_commit(1, p, now).unwrap();
    let cutoff = now + DRAIN_LIFETIME;
    assert_eq!(
        l.finish_commit(
            1,
            p,
            cutoff,
            CommitCut {
                running: true,
                census_zero: true,
                fs_drained: false
            },
            || panic!("cutoff won")
        ),
        Ok(Phase::Retained)
    );
    assert!(!l.blocks_fs_admission());
    assert_eq!(
        l.finish_commit(
            1,
            p,
            cutoff,
            CommitCut {
                running: true,
                census_zero: true,
                fs_drained: true
            },
            || panic!("late FS completion resurrected Q")
        ),
        Ok(Phase::Retained)
    );
    l.settle(1, Settled::Retained).unwrap();
    assert!(l.begin(2, None, cutoff, |_| false).is_ok());
}

#[test]
fn competing_owner_and_failed_reserve_are_not_retention() {
    let now = Instant::now();
    let (mut l, p) = prepared(now);
    l.begin_commit(1, p, now).unwrap();
    assert_eq!(
        l.finish_commit(
            1,
            p,
            now,
            CommitCut {
                running: false,
                census_zero: true,
                fs_drained: true
            },
            || panic!("not current running")
        ),
        Err(Refusal::OwnerUnavailable)
    );
    assert_eq!(
        l.finish_commit(
            1,
            p,
            now,
            CommitCut {
                running: true,
                census_zero: true,
                fs_drained: true
            },
            || false
        ),
        Err(Refusal::OwnerUnavailable)
    );
    assert!(matches!(
        l.query(1, now),
        Ok(Query::Active(Snapshot {
            phase: Phase::CommitDraining,
            ..
        }))
    ));
    assert!(l.blocks_fs_admission());
    assert_eq!(l.settle(1, Settled::Retained), Err(Refusal::Busy));
}

#[test]
fn create_during_drain_and_q_expiry_fence_reserve() {
    let now = Instant::now();
    let (mut l, p) = prepared(now);
    l.begin_commit(1, p, now).unwrap();
    l.create_admitted();
    assert_eq!(
        l.finish_commit(
            1,
            p,
            now,
            CommitCut {
                running: true,
                census_zero: true,
                fs_drained: true
            },
            || panic!("transient Create invalidated P")
        ),
        Ok(Phase::Retained)
    );
    let (mut l, p) = prepared(now);
    let before_expiry = now + ATTEMPT_LIFETIME.saturating_sub(Duration::from_secs(1));
    assert_eq!(
        l.begin_commit(1, p, before_expiry),
        Ok(CommitAdmission::DrainUntil(now + ATTEMPT_LIFETIME))
    );
    l.expire(now + ATTEMPT_LIFETIME);
    assert!(l.blocks_fs_admission());
    assert_eq!(
        l.finish_commit(
            1,
            p,
            now + ATTEMPT_LIFETIME,
            CommitCut {
                running: true,
                census_zero: true,
                fs_drained: true
            },
            || panic!("Q expired")
        ),
        Ok(Phase::Canceled)
    );
    assert!(!l.blocks_fs_admission());
}

#[test]
fn post_reserve_terminal_failure_is_irreversible() {
    let now = Instant::now();
    let (mut l, p) = prepared(now);
    l.begin_commit(1, p, now).unwrap();
    assert_eq!(
        l.finish_commit(
            1,
            p,
            now,
            CommitCut {
                running: true,
                census_zero: true,
                fs_drained: true
            },
            || true
        ),
        Ok(Phase::Committed)
    );
    assert_eq!(l.terminal(1, false), Ok(Phase::TerminalFailed));
    l.expire(now + ATTEMPT_LIFETIME);
    assert!(matches!(
        l.query(1, now + ATTEMPT_LIFETIME),
        Ok(Query::Active(Snapshot {
            phase: Phase::TerminalFailed,
            ..
        }))
    ));
    assert_eq!(l.cancel(1, Some(p), now), Err(Refusal::Phase));
}

#[test]
fn retained_prepare_replay_never_mints_token_after_census_changes() {
    let now = Instant::now();
    let mut l = begun(now);
    let original = l.prepare(1, false, now).unwrap();
    assert_eq!(original.phase, Phase::Retained);
    assert_eq!(l.prepare(1, true, now), Ok(original));
    assert!(original.prepared.is_none());
}

#[test]
fn zero_native_close_sequence_is_never_a_receipt() {
    let now = Instant::now();
    let mut l = begun(now);
    assert_eq!(
        l.record_sweep(
            1,
            Sweep {
                window: W,
                close_seq: 0
            }
        ),
        Err(Refusal::CloseUnavailable)
    );
    assert!(matches!(l.query(1, now), Ok(Query::Active(s)) if s.sweep.is_none()));
}

#[test]
fn native_bind_replay_survives_preparation_invalidation_without_reconsumption() {
    let now = Instant::now();
    let (mut l, p) = prepared(now);
    l.bind_native(1, 9, now, |n| n == 9).unwrap();
    l.create_admitted();
    let replay = l
        .bind_native(1, 9, now, |_| panic!("replay reconsumed N"))
        .unwrap();
    assert_eq!(replay.phase, Phase::Invalidated);
    assert_eq!(replay.bound_native, Some(9));
    assert_eq!(replay.prepared, Some(p));
    assert_eq!(
        l.bind_native(1, 10, now, |_| panic!("conflict consumed N")),
        Err(Refusal::Conflict)
    );
}

#[test]
fn exact_cancel_does_not_reclassify_retained_outcome() {
    let now = Instant::now();
    let (mut l, p) = prepared(now);
    l.create_admitted();
    assert_eq!(
        l.begin_commit(1, p, now),
        Ok(CommitAdmission::Replay(Phase::Retained))
    );
    assert_eq!(l.cancel(1, None, now), Err(Refusal::Token));
    let first = l.cancel(1, Some(p), now).unwrap();
    assert_eq!(first.phase, Phase::Retained);
    assert_eq!(l.cancel(1, Some(p), now), Ok(first));
    assert_eq!(l.settle(1, Settled::Retained), Ok(Settled::Retained));
}

#[test]
fn post_reserve_failure_never_reopens_the_attempt() {
    let now = Instant::now();
    let (mut l, p) = prepared(now);
    assert!(matches!(
        l.begin_commit(1, p, now),
        Ok(CommitAdmission::DrainUntil(_))
    ));
    assert_eq!(
        l.finish_commit(
            1,
            p,
            now,
            CommitCut {
                running: true,
                census_zero: true,
                fs_drained: true
            },
            || true
        ),
        Ok(Phase::Committed)
    );
    l.fail_after_reserve(1);
    assert!(matches!(l.status(1), Ok(Query::Active(s)) if s.phase == Phase::TerminalFailed));
    assert_eq!(l.cancel(1, Some(p), now), Err(Refusal::Phase));
    assert_eq!(l.begin(2, None, now, |_| false), Err(Refusal::Conflict));
}
