//! `MenuOnly` transaction ledger owned by the existing authenticated primary
//! generation. Callers hold shutdown transition -> current -> windows.
//! No wire allocation, native-intent minter, window registry, timer, or
//! terminal shutdown state is owned here.

use std::time::{Duration, Instant};

const ATTEMPT_LIFETIME: Duration = Duration::from_secs(600);
const DRAIN_LIFETIME: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Refusal {
    Sequence,
    Conflict,
    IntentUnavailable,
    Phase,
    Token,
    Expired,
    CloseUnavailable,
    Busy,
    SettlementMismatch,
    OwnerUnavailable,
    Exhausted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Settled {
    Canceled,
    Retained,
    RetiredUnadmitted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Phase {
    Begun,
    Sweeping,
    Prepared,
    Invalidated,
    CommitDraining,
    Canceled,
    Retained,
    Committed,
    Accepted,
    TerminalFailed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Sweep<W> {
    pub(super) window: W,
    pub(super) close_seq: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SweepAdmission<W> {
    Admit,
    Replay(Sweep<W>),
    Retained,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CommitAdmission {
    DrainUntil(Instant),
    Replay(Phase),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CancelReceipt {
    NotAdmitted,
    Admitted { prepared: Option<u64> },
}

#[derive(Clone, Copy)]
pub(super) struct CommitCut {
    pub(super) running: bool,
    pub(super) census_zero: bool,
    pub(super) fs_drained: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Snapshot<W> {
    pub(super) sequence: u64,
    pub(super) phase: Phase,
    pub(super) begin_native: Option<u64>,
    pub(super) bound_native: Option<u64>,
    pub(super) sweep: Option<Sweep<W>>,
    pub(super) retained_sweep: Option<W>,
    pub(super) prepare_admitted: bool,
    pub(super) prepared: Option<u64>,
    pub(super) cancel_input: CancelReceipt,
    pub(super) commit_input: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Query<W> {
    NotAdmitted,
    Active(Snapshot<W>),
    Settled(Settled),
    Stale,
}

struct Attempt<W> {
    snapshot: Snapshot<W>,
    expires: Instant,
    drain_until: Option<Instant>,
    released: bool,
}

/// Exactly one unsettled attempt and one latest settled result on this
/// generation. The receipt fields describe admitted actions, not a second
/// copy of GH531's window facts or `SessionShutdownState`'s reserve.
pub(super) struct MenuQuit<W> {
    last: Option<(u64, Settled)>,
    // A successful, ordered same-reader Query observed absence at H+1.
    // This does not admit Q, advance H, or authorize an effect.
    ordered_absence: Option<u64>,
    active: Option<Attempt<W>>,
    last_prepared: u64,
}

impl<W: Copy + Eq> MenuQuit<W> {
    pub(super) const fn new() -> Self {
        Self {
            last: None,
            ordered_absence: None,
            active: None,
            last_prepared: 0,
        }
    }

    fn next(&self) -> Result<u64, Refusal> {
        self.last
            .map_or(0, |(q, _)| q)
            .checked_add(1)
            .ok_or(Refusal::Exhausted)
    }

    fn exact(&mut self, sequence: u64) -> Result<&mut Attempt<W>, Refusal> {
        self.active
            .as_mut()
            .filter(|a| a.snapshot.sequence == sequence)
            .ok_or(Refusal::Sequence)
    }

    /// Called under the existing transition/current fence by the authenticated
    /// ordered reader and by the independently progressing Host expiry owner.
    /// A draining reader retains its reversible admission fence until it
    /// observes the cutoff. Already admitted GH531 work may still settle.
    pub(super) fn expire(&mut self, now: Instant) {
        if let Some(a) = self.active.as_mut()
            && now >= a.expires
            && matches!(
                a.snapshot.phase,
                Phase::Begun
                    | Phase::Sweeping
                    | Phase::Prepared
                    | Phase::Invalidated
                    | Phase::CommitDraining
            )
        {
            a.snapshot.phase = Phase::Canceled;
        }
    }

    /// The native closure must atomically validate/consume the exact current
    /// `MenuOnly` intent in its existing native owner (including its own expiry).
    /// It is never called on an exact replay or conflicting request.
    pub(super) fn begin(
        &mut self,
        sequence: u64,
        native: Option<u64>,
        now: Instant,
        admit_native: impl FnOnce(u64) -> bool,
    ) -> Result<Snapshot<W>, Refusal> {
        self.expire(now);
        if let Some(a) = self.active.as_ref() {
            if a.snapshot.sequence != sequence || a.snapshot.begin_native != native {
                return Err(Refusal::Conflict);
            }
            return Ok(a.snapshot);
        }
        if sequence != self.next()? {
            return Err(Refusal::Sequence);
        }
        let expires = now
            .checked_add(ATTEMPT_LIFETIME)
            .ok_or(Refusal::Exhausted)?;
        if let Some(n) = native
            && (n == 0 || !admit_native(n))
        {
            return Err(Refusal::IntentUnavailable);
        }
        let snapshot = Snapshot {
            sequence,
            phase: Phase::Begun,
            begin_native: native,
            bound_native: native,
            sweep: None,
            retained_sweep: None,
            prepare_admitted: false,
            prepared: None,
            cancel_input: CancelReceipt::NotAdmitted,
            commit_input: None,
        };
        self.ordered_absence = None;
        self.active = Some(Attempt {
            snapshot,
            expires,
            drain_until: None,
            released: false,
        });
        Ok(snapshot)
    }

    pub(super) fn bind_native(
        &mut self,
        sequence: u64,
        native: u64,
        now: Instant,
        admit_native: impl FnOnce(u64) -> bool,
    ) -> Result<Snapshot<W>, Refusal> {
        self.expire(now);
        let a = self.exact(sequence)?;
        if !matches!(
            a.snapshot.phase,
            Phase::Begun | Phase::Sweeping | Phase::Prepared | Phase::Invalidated
        ) {
            return Err(Refusal::Phase);
        }
        if let Some(bound) = a.snapshot.bound_native {
            // Do not touch either native intent or its accepted binding on
            // conflict. A duplicate Bind is not another native action.
            return if bound == native && a.snapshot.begin_native.is_none() {
                Ok(a.snapshot)
            } else {
                Err(Refusal::Conflict)
            };
        }
        if native == 0 || !admit_native(native) {
            return Err(Refusal::IntentUnavailable);
        }
        a.snapshot.bound_native = Some(native);
        Ok(a.snapshot)
    }

    /// Run immediately before actual registry `RequestClose` under the same lock
    /// cut. Existing ordinary close admission never consults this method.
    pub(super) fn sweep_admission(
        &mut self,
        sequence: u64,
        window: W,
        now: Instant,
    ) -> Result<SweepAdmission<W>, Refusal> {
        self.expire(now);
        let a = self.exact(sequence)?;
        if now >= a.expires {
            return Err(Refusal::Expired);
        }
        if let Some(retained) = a.snapshot.retained_sweep {
            return if retained == window {
                Ok(SweepAdmission::Retained)
            } else {
                Err(Refusal::Conflict)
            };
        }
        if !matches!(a.snapshot.phase, Phase::Begun | Phase::Sweeping) {
            return Err(Refusal::Phase);
        }
        match a.snapshot.sweep {
            Some(sweep) if sweep.window == window => Ok(SweepAdmission::Replay(sweep)),
            Some(_) => Err(Refusal::Conflict),
            None => Ok(SweepAdmission::Admit),
        }
    }

    /// Called only for a new successful GH531 `RequestClose`, before emitting
    /// the actual fact or receipt. An unowned Merged is never passed here.
    pub(super) fn record_sweep(&mut self, sequence: u64, sweep: Sweep<W>) -> Result<(), Refusal> {
        let a = self.exact(sequence)?;
        if sweep.close_seq == 0 {
            return Err(Refusal::CloseUnavailable);
        }
        if a.snapshot.phase != Phase::Begun || a.snapshot.sweep.is_some() {
            return Err(Refusal::Phase);
        }
        a.snapshot.sweep = Some(sweep);
        a.snapshot.phase = Phase::Sweeping;
        Ok(())
    }

    pub(super) fn retain_unowned_close(
        &mut self,
        sequence: u64,
        window: W,
    ) -> Result<Snapshot<W>, Refusal> {
        let a = self.exact(sequence)?;
        if a.snapshot.phase != Phase::Begun || a.snapshot.sweep.is_some() {
            return Err(Refusal::Phase);
        }
        a.snapshot.retained_sweep = Some(window);
        a.snapshot.phase = Phase::Retained;
        Ok(a.snapshot)
    }

    /// A real GH531 Veto for this exact sweep is sticky. Later physical release
    /// does not revive Q. The caller supplies the already-applied registry fact.
    pub(super) fn veto_applied(&mut self, sweep: Sweep<W>) {
        if let Some(a) = self.active.as_mut()
            && a.snapshot.sweep == Some(sweep)
            && a.snapshot.phase == Phase::Sweeping
        {
            a.snapshot.phase = Phase::Canceled;
        }
    }

    /// Only the existing physical-release owner calls this. Allow, JS
    /// callbacks, absence of a close sequence and `LastWindowClosed` do not.
    pub(super) fn physical_release(&mut self, window: W) {
        if let Some(a) = self.active.as_mut()
            && a.snapshot.sweep.is_some_and(|sweep| sweep.window == window)
        {
            a.released = true;
        }
    }

    /// Called under transition/current/registry from the real admission cut.
    /// A failed validation or later build failure never calls this twice;
    /// every admitted Create (including adoption) permanently invalidates P.
    pub(super) fn create_admitted(&mut self) {
        if let Some(a) = self.active.as_mut()
            && matches!(a.snapshot.phase, Phase::Prepared | Phase::CommitDraining)
        {
            a.snapshot.phase = Phase::Invalidated;
        }
    }

    /// `census_zero` must come from the authoritative registry and outstanding
    /// native owners at this same lock cut, not a caller-provided count.
    pub(super) fn prepare(
        &mut self,
        sequence: u64,
        census_zero: bool,
        now: Instant,
    ) -> Result<Snapshot<W>, Refusal> {
        self.expire(now);
        let a = self.exact(sequence)?;
        if a.snapshot.prepare_admitted {
            return Ok(a.snapshot); // exact Prepare replay, current phase still visible
        }
        if !matches!(a.snapshot.phase, Phase::Begun | Phase::Sweeping) {
            return Err(Refusal::Phase);
        }
        if !census_zero || (a.snapshot.sweep.is_some() && !a.released) {
            a.snapshot.prepare_admitted = true;
            a.snapshot.phase = Phase::Retained;
            return Ok(a.snapshot);
        }
        let next = self
            .last_prepared
            .checked_add(1)
            .ok_or(Refusal::Exhausted)?;
        self.last_prepared = next;
        let a = self.exact(sequence)?;
        a.snapshot.prepare_admitted = true;
        a.snapshot.prepared = Some(next);
        a.snapshot.phase = Phase::Prepared;
        Ok(a.snapshot)
    }

    pub(super) fn cancel(
        &mut self,
        sequence: u64,
        prepared: Option<u64>,
        now: Instant,
    ) -> Result<Snapshot<W>, Refusal> {
        self.expire(now);
        let a = self.exact(sequence)?;
        if a.snapshot.prepared != prepared {
            return Err(Refusal::Token);
        }
        if a.drain_until.is_some()
            || matches!(
                a.snapshot.phase,
                Phase::Committed | Phase::Accepted | Phase::TerminalFailed | Phase::CommitDraining
            )
        {
            return Err(Refusal::Phase);
        }
        if let CancelReceipt::Admitted { prepared: input } = a.snapshot.cancel_input
            && input != prepared
        {
            return Err(Refusal::Conflict);
        }
        a.snapshot.cancel_input = CancelReceipt::Admitted { prepared };
        if a.snapshot.phase != Phase::Retained {
            a.snapshot.phase = Phase::Canceled;
        }
        Ok(a.snapshot)
    }

    pub(super) fn begin_commit(
        &mut self,
        sequence: u64,
        prepared: u64,
        now: Instant,
    ) -> Result<CommitAdmission, Refusal> {
        self.expire(now);
        let a = self.exact(sequence)?;
        if a.snapshot.prepared != Some(prepared) {
            return Err(Refusal::Token);
        }
        if a.snapshot.commit_input == Some(prepared) {
            return Ok(CommitAdmission::Replay(a.snapshot.phase));
        }
        if a.snapshot.phase == Phase::Invalidated {
            a.snapshot.commit_input = Some(prepared);
            a.snapshot.phase = Phase::Retained;
            return Ok(CommitAdmission::Replay(Phase::Retained));
        }
        if a.snapshot.phase != Phase::Prepared {
            return Err(Refusal::Phase);
        }
        let deadline = now.checked_add(DRAIN_LIFETIME).ok_or(Refusal::Exhausted)?;
        a.snapshot.commit_input = Some(prepared);
        a.snapshot.phase = Phase::CommitDraining;
        a.drain_until = Some(deadline);
        Ok(CommitAdmission::DrainUntil(deadline.min(a.expires)))
    }

    pub(super) fn status(&self, sequence: u64) -> Result<Query<W>, Refusal> {
        if sequence == 0 {
            return Err(Refusal::Sequence);
        }
        if let Some((high, outcome)) = self.last {
            if sequence == high {
                return Ok(Query::Settled(outcome));
            }
            if sequence < high {
                return Ok(Query::Stale);
            }
        }
        if let Some(a) = self.active.as_ref() {
            return if sequence == a.snapshot.sequence {
                Ok(Query::Active(a.snapshot))
            } else {
                Err(Refusal::Conflict)
            };
        }
        if sequence != self.next()? {
            return Err(Refusal::Sequence);
        }
        Ok(Query::NotAdmitted)
    }

    pub(super) fn blocks_fs_admission(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|a| a.drain_until.is_some())
    }

    /// Existing shutdown/current/registry cut. 'running' and the two owner
    /// observations are sampled under that cut; reserve is the existing
    /// `SessionShutdownState::reserve_guarded`, never a new terminal CAS.
    /// No transition/current/registry lock is held during the FS wait itself.
    pub(super) fn finish_commit(
        &mut self,
        sequence: u64,
        prepared: u64,
        now: Instant,
        cut: CommitCut,
        reserve: impl FnOnce() -> bool,
    ) -> Result<Phase, Refusal> {
        self.expire(now);
        let a = self.exact(sequence)?;
        if a.snapshot.commit_input != Some(prepared) {
            return Err(Refusal::Token);
        }
        if !cut.running {
            return Err(Refusal::OwnerUnavailable);
        }
        let Some(deadline) = a.drain_until else {
            // An exact replay is read-only. Never reserve twice.
            return Ok(a.snapshot.phase);
        };
        if a.snapshot.phase == Phase::Canceled {
            a.drain_until = None;
            return Ok(Phase::Canceled);
        }
        if a.snapshot.phase == Phase::Invalidated || !cut.census_zero || now >= deadline {
            a.drain_until = None;
            a.snapshot.phase = Phase::Retained;
            return Ok(Phase::Retained);
        }
        if a.snapshot.phase != Phase::CommitDraining {
            return Err(Refusal::Phase);
        }
        if !cut.fs_drained {
            return Err(Refusal::Busy);
        }
        // No claim of retention if another terminal owner wins.
        if !reserve() {
            return Err(Refusal::OwnerUnavailable);
        }
        a.drain_until = None;
        a.snapshot.phase = Phase::Committed;
        Ok(Phase::Committed)
    }

    /// Only the actual existing post-reserve owner reports its Guardian/
    /// shutdown acceptance outcome. A committed failure stays terminal.
    pub(super) fn terminal(&mut self, sequence: u64, accepted: bool) -> Result<Phase, Refusal> {
        let a = self.exact(sequence)?;
        if a.snapshot.phase != Phase::Committed {
            return Err(Refusal::Phase);
        }
        a.snapshot.phase = if accepted {
            Phase::Accepted
        } else {
            Phase::TerminalFailed
        };
        Ok(a.snapshot.phase)
    }

    pub(super) fn fail_after_reserve(&mut self, sequence: u64) {
        if let Ok(a) = self.exact(sequence)
            && matches!(a.snapshot.phase, Phase::Committed | Phase::Accepted)
        {
            a.snapshot.phase = Phase::TerminalFailed;
        }
    }

    /// Called by the existing ordered reader, not a second reader or socket.
    /// Query never admits an attempt/effect. It can retain observation metadata
    /// for the explicitly specified subsequent same-link absence barrier.
    pub(super) fn query(&mut self, sequence: u64, now: Instant) -> Result<Query<W>, Refusal> {
        self.expire(now);
        let state = self.status(sequence)?;
        if matches!(state, Query::NotAdmitted) {
            self.ordered_absence = Some(sequence);
        }
        Ok(state)
    }

    pub(super) fn retire_unadmitted(&mut self, sequence: u64) -> Result<Settled, Refusal> {
        if let Some((high, outcome)) = self.last
            && high == sequence
        {
            return Ok(outcome);
        }
        if self.active.is_some() {
            return Err(Refusal::Conflict);
        }
        if sequence != self.next()? || self.ordered_absence != Some(sequence) {
            return Err(Refusal::Sequence);
        }
        self.ordered_absence = None;
        self.last = Some((sequence, Settled::RetiredUnadmitted));
        Ok(Settled::RetiredUnadmitted)
    }

    pub(super) fn settle(&mut self, sequence: u64, outcome: Settled) -> Result<Settled, Refusal> {
        if let Some((high, recorded)) = self.last
            && high == sequence
        {
            return if recorded == outcome {
                Ok(recorded)
            } else {
                Err(Refusal::SettlementMismatch)
            };
        }
        let a = self.exact(sequence)?;
        if a.drain_until.is_some() {
            return Err(Refusal::Busy);
        }
        let actual = match a.snapshot.phase {
            Phase::Canceled => Settled::Canceled,
            Phase::Retained => Settled::Retained,
            _ => return Err(Refusal::Phase),
        };
        if outcome != actual {
            return Err(Refusal::SettlementMismatch);
        }
        self.active = None;
        self.last = Some((sequence, actual));
        self.ordered_absence = None;
        Ok(actual)
    }
}

#[cfg(test)]
#[path = "menu_quit/tests.rs"]
mod tests;
