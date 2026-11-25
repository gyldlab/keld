//! Fixed modeled observation; no caller data or effect can cross this facade.
use super::{
    CorrelationId, DEADLINE, Discovery, Instant, Key, Machine, Owner, OwnerObservation, Purpose,
    Stage, Stamp, WindowRef,
};
use keld_ipc::window::{WindowGeneration, WindowId};

/// Exercise admission, reservation and cancellation settlement in the same
/// private Native Machine used by its component tests. This runs only a fixed
/// modeled scenario. It returns no attachment, receipt, file, or authority.
///
/// # Errors
/// Returns a diagnostic if an expected modeled observation does not hold.
pub fn observe_b2_composition_fixture() -> Result<(), &'static str> {
    let mut machine = Machine::new().ok_or("modeled session exhausted")?;
    let first_observed = OwnerObservation {
        window: WindowRef {
            id: WindowId(5),
            incarnation: WindowGeneration(6),
        },
        navigation: 7,
        generation: [8; 16],
    };
    let second_observed = OwnerObservation {
        generation: [9; 16],
        ..first_observed
    };
    if machine.current.is_some() || machine.current_live || machine.operation_high_water != 0 {
        return Err("new model is not empty");
    }
    let first = machine
        .admit(first_observed)
        .ok_or("modeled attachment refused")?;
    if machine.admit(first_observed) != Some(first)
        || machine.admit(second_observed).is_some()
        || machine.admission_high_water != 1
    {
        return Err("live modeled attachment was replaced or reminted");
    }
    let mut foreign = Machine::new().ok_or("foreign modeled session exhausted")?;
    let foreign_owner = foreign
        .admit(first_observed)
        .ok_or("foreign modeled attachment refused")?;
    if machine.retire_attachment(foreign_owner) || foreign.retire_attachment(first) {
        return Err("foreign modeled retirement accepted");
    }
    let now = Instant::now();
    let stamp = observe_retired_drain(&mut machine, first, second_observed, now)?;
    observe_successor(&mut machine, second_observed, stamp, now)?;
    if machine.capture.is_some()
        || machine.discovery.is_some()
        || machine.bytes.is_some()
        || machine.running.is_some()
        || machine.existing.is_some()
        || machine.issued_fresh.is_some()
        || machine.custody_stats() != (0, 0, 0)
        || machine.inspection_reads != 0
    {
        return Err("inert model unexpectedly acquired effect state");
    }
    Ok(())
}

fn observe_retired_drain(
    machine: &mut Machine,
    first: Owner,
    second_observed: OwnerObservation,
    now: Instant,
) -> Result<Stamp, &'static str> {
    let first_observed = first.observation();
    // Open without a payload only reserves private state. No picker is built.
    let key = Key {
        owner: first,
        operation: [1; 16],
        sequence: 7,
        purpose: Purpose::Open,
    };
    let stamp = machine
        .begin(key, 1, CorrelationId(1), now, now + DEADLINE, None)
        .ok_or("modeled reservation refused")?;
    if stamp.operation_ordinal != 1
        || !machine.retire_attachment(first)
        || machine.settle_attachment_retirement(first)
        || machine.admit(second_observed).is_some()
    {
        return Err("modeled retirement released unresolved custody");
    }
    for wrong in [
        Stamp {
            operation_ordinal: 2,
            ..stamp
        },
        Stamp {
            stage: Stage::Object,
            ..stamp
        },
        Stamp {
            correlation: CorrelationId(2),
            ..stamp
        },
    ] {
        if machine.picker_drained(wrong, Discovery::Cancel, now) || machine.pending != Some(stamp) {
            return Err("wrong modeled callback settled custody");
        }
    }
    if machine.picker_drained(stamp, Discovery::Cancel, now)
        || machine.pending.is_some()
        || !machine.settle_attachment_retirement(first)
        || machine.admit(first_observed).is_some()
    {
        return Err("exact modeled drain did not settle retired attachment");
    }
    Ok(stamp)
}

fn observe_successor(
    machine: &mut Machine,
    second_observed: OwnerObservation,
    stamp: Stamp,
    now: Instant,
) -> Result<(), &'static str> {
    let second = machine
        .admit(second_observed)
        .ok_or("modeled successor refused")?;
    if second.attachment.ordinal != 2
        || machine.current_sequence != 0
        || machine
            .begin(stamp.key, 2, CorrelationId(2), now, now + DEADLINE, None)
            .is_some()
    {
        return Err("old modeled owner reactivated or successor sequence not reset");
    }
    let next_key = Key {
        owner: second,
        operation: [2; 16],
        sequence: 1,
        purpose: Purpose::Open,
    };
    let next = machine
        .begin(next_key, 2, CorrelationId(2), now, now + DEADLINE, None)
        .ok_or("modeled successor reservation refused")?;
    if next.operation_ordinal != 2
        || machine.picker_drained(stamp, Discovery::Cancel, now)
        || machine.pending != Some(next)
        || machine.picker_drained(next, Discovery::Cancel, now)
        || machine.pending.is_some()
        || machine.operation_high_water != 2
    {
        return Err("modeled successor did not retain exact operation ownership");
    }
    Ok(())
}
