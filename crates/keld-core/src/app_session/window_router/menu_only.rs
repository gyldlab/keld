//! `MenuOnly` lifecycle dispatch through the existing authenticated reader and
//! transition/current/window locks. No selection is inferred from the wire.
//! The W2 launch-fact owner must mint the qualification before this is usable.

use super::{
    ActivePrimaryGeneration, CloseOutcome, CorrelationId, FrameKind, HostAppError, IpcError,
    LIFECYCLE_CHANNEL, LifecycleResponse, MenuQuitSweep, Ordering, PrimaryCallerContext,
    PrimaryRouterHandle, WindowOwner, WindowSession, app_detail, app_ipc, collapse_app_results,
    event, owner, with_primary_caller_locked, write_payload,
};
use crate::app_session::{BootstrapStream, menu_quit as state};
use keld_ipc::lifecycle::{
    MenuQuitOperation as Op, MenuQuitPhase as WirePhase, MenuQuitReceipt as Receipt,
    MenuQuitReceiptKind as Kind, MenuQuitRefusal as WireRefusal,
    MenuQuitSettledOutcome as WireSettled, decode_menu_only_request,
};
use keld_ipc::window::WindowRef;
use std::time::Instant;

#[derive(Default)]
struct DispatchProgress {
    failed: Option<u32>,
    drain: Option<(u64, u64, Instant)>,
}

fn settled(value: state::Settled) -> WireSettled {
    match value {
        state::Settled::Canceled => WireSettled::Canceled,
        state::Settled::Retained => WireSettled::Retained,
        state::Settled::RetiredUnadmitted => WireSettled::RetiredUnadmitted,
    }
}
fn from_settled(value: WireSettled) -> state::Settled {
    match value {
        WireSettled::Canceled => state::Settled::Canceled,
        WireSettled::Retained => state::Settled::Retained,
        WireSettled::RetiredUnadmitted => state::Settled::RetiredUnadmitted,
    }
}
fn refusal(value: state::Refusal) -> WireRefusal {
    match value {
        state::Refusal::Sequence | state::Refusal::Exhausted => WireRefusal::Sequence,
        state::Refusal::Conflict => WireRefusal::Conflict,
        state::Refusal::IntentUnavailable => WireRefusal::IntentUnavailable,
        state::Refusal::Phase | state::Refusal::OwnerUnavailable => WireRefusal::Phase,
        state::Refusal::Token => WireRefusal::Token,
        state::Refusal::Expired => WireRefusal::Expired,
        state::Refusal::CloseUnavailable => WireRefusal::CloseUnavailable,
        state::Refusal::Busy => WireRefusal::Busy,
        state::Refusal::SettlementMismatch => WireRefusal::SettlementMismatch,
    }
}
fn wire_phase(s: state::Snapshot<WindowRef>) -> Result<WirePhase, state::Refusal> {
    use state::Phase as P;
    Ok(match s.phase {
        P::Begun => WirePhase::Begun,
        P::Sweeping => WirePhase::Sweeping,
        P::Prepared => WirePhase::Prepared {
            prepared: s.prepared.ok_or(state::Refusal::Token)?,
        },
        P::Invalidated => WirePhase::Invalidated {
            prepared: s.prepared.ok_or(state::Refusal::Token)?,
        },
        P::CommitDraining => WirePhase::CommitDraining {
            prepared: s.prepared.ok_or(state::Refusal::Token)?,
        },
        P::Canceled => WirePhase::Canceled,
        P::Retained => WirePhase::Retained,
        P::Committed => WirePhase::Committed,
        P::Accepted => WirePhase::Accepted,
        P::TerminalFailed => WirePhase::TerminalFailed,
    })
}
fn receipt(s: state::Snapshot<WindowRef>, kind: Kind) -> Receipt {
    match kind {
        Kind::Begin => Receipt::Begun {
            native_intent: s.begin_native,
        },
        Kind::BindNative if s.begin_native.is_none() => s
            .bound_native
            .map_or(Receipt::NoReceipt, |native_intent| Receipt::NativeBound {
                native_intent,
            }),
        Kind::SweepClose => {
            if let Some(sweep) = s.sweep {
                Receipt::CloseRequested {
                    window: sweep.window,
                    close_seq: sweep.close_seq,
                }
            } else if s.retained_sweep.is_some() {
                Receipt::Retained { prepared: None }
            } else {
                Receipt::NoReceipt
            }
        }
        Kind::Prepare if s.prepare_admitted => s
            .prepared
            .map_or(Receipt::Retained { prepared: None }, |prepared| {
                Receipt::Prepared { prepared }
            }),
        Kind::Cancel => match s.cancel_input {
            state::CancelReceipt::NotAdmitted => Receipt::NoReceipt,
            state::CancelReceipt::Admitted { prepared } if s.phase == state::Phase::Retained => {
                Receipt::Retained { prepared }
            }
            state::CancelReceipt::Admitted { prepared } => Receipt::Canceled { prepared },
        },
        Kind::Commit => match (s.phase, s.commit_input) {
            (state::Phase::Accepted, Some(prepared)) => Receipt::Accepted { prepared },
            (state::Phase::Retained, Some(prepared)) => Receipt::Retained {
                prepared: Some(prepared),
            },
            (state::Phase::Canceled, Some(prepared)) => Receipt::Canceled {
                prepared: Some(prepared),
            },
            _ => Receipt::NoReceipt,
        },
        _ => Receipt::NoReceipt,
    }
}

fn response(
    sequence: u64,
    status: Result<state::Query<WindowRef>, state::Refusal>,
    kind: Kind,
    refused: Option<state::Refusal>,
) -> LifecycleResponse {
    let (phase, native_intent, r) = match status {
        Ok(state::Query::Active(s)) => match wire_phase(s) {
            Ok(phase) => (phase, s.bound_native, receipt(s, kind)),
            Err(e) => (
                WirePhase::NotAdmitted,
                None,
                Receipt::Refused { reason: refusal(e) },
            ),
        },
        Ok(state::Query::Settled(value)) => {
            let outcome = settled(value);
            let r = match kind {
                Kind::RetireUnadmitted if value == state::Settled::RetiredUnadmitted => {
                    Receipt::RetiredUnadmitted
                }
                Kind::RetireUnadmitted | Kind::Settle => Receipt::Settled { outcome },
                _ => Receipt::NoReceipt,
            };
            (WirePhase::Settled { outcome }, None, r)
        }
        Ok(state::Query::Stale) => (WirePhase::Stale, None, Receipt::NoReceipt),
        Ok(state::Query::NotAdmitted) => (WirePhase::NotAdmitted, None, Receipt::NoReceipt),
        Err(e) => (
            WirePhase::NotAdmitted,
            None,
            Receipt::Refused { reason: refusal(e) },
        ),
    };
    LifecycleResponse::MenuOnly {
        sequence,
        phase,
        native_intent,
        receipt: refused.map_or(r, |e| Receipt::Refused { reason: refusal(e) }),
    }
}

fn request_key(op: Op) -> (u64, Kind) {
    match op {
        Op::Begin { sequence, .. } => (sequence, Kind::Begin),
        Op::BindNative { sequence, .. } => (sequence, Kind::BindNative),
        Op::SweepClose { sequence, .. } => (sequence, Kind::SweepClose),
        Op::Prepare { sequence } => (sequence, Kind::Prepare),
        Op::Cancel { sequence, .. } => (sequence, Kind::Cancel),
        Op::Commit { sequence, .. } => (sequence, Kind::Commit),
        Op::Query {
            sequence,
            receipt_kind,
        } => (sequence, receipt_kind),
        Op::Settle { sequence, .. } => (sequence, Kind::Settle),
        Op::RetireUnadmitted { sequence } => (sequence, Kind::RetireUnadmitted),
    }
}
fn protocol(detail: &'static str) -> HostAppError {
    app_ipc("MenuOnly lifecycle", &IpcError::Protocol { detail })
}

fn reply(
    active: &mut ActivePrimaryGeneration,
    correlation: CorrelationId,
    response: &LifecycleResponse,
    failed: &mut Option<u32>,
) -> Result<(), HostAppError> {
    let mut scratch = [0_u8; keld_ipc::lifecycle::MAX_MENU_ONLY_PAYLOAD];
    let bytes = keld_ipc::codec::encode_into(response, &mut scratch)
        .map_err(|source| app_ipc("MenuOnly reply encode", &source))?;
    // The owner codec is the one closed shape contract, including response
    // semantic combinations. Never emit an internally inconsistent receipt.
    keld_ipc::lifecycle::decode_menu_only_reply(bytes)
        .map_err(|source| app_ipc("MenuOnly reply shape", &source))?;
    write_payload(
        active,
        FrameKind::Reply,
        LIFECYCLE_CHANNEL,
        correlation,
        bytes,
        failed,
    )
}

impl PrimaryRouterHandle {
    /// Called only with transition/current held by the actual native menu owner.
    pub(in crate::app_session) fn menu_only_native_selected(
        &self,
        caller: &PrimaryCallerContext,
    ) -> Result<bool, HostAppError> {
        if !self.window_ready.load(Ordering::Acquire) {
            return Ok(false);
        }
        self.windows.as_ref().map_or(Ok(false), |windows| {
            let session = windows
                .lock()
                .map_err(|_| app_detail("MenuOnly", "window lock poisoned"))?;
            Ok(session.menu_only_selected(WindowOwner::new(caller.identity, caller.attempt)))
        })
    }

    fn menu_only_native_work_clear(&self) -> bool {
        self.menu.as_ref().is_some_and(|m| m.menu_only_work_clear())
            && self.dialog.as_ref().is_some_and(|d| d.fully_drained())
            && self.auth.as_ref().is_none_or(|a| a.menu_only_work_clear())
            && self
                .compat
                .as_ref()
                .is_none_or(|c| c.lock().is_ok_and(|c| c.menu_only_work_clear()))
            && self.pending_echo.lock().is_ok_and(|p| p.is_none())
    }

    /// Existing progressing Guardian owner calls this using its existing poll;
    /// effect admission also checks the absolute time under the same fence.
    /// There is no additional thread, timer, reader or terminal claimant.
    pub(in crate::app_session) fn expire_menu_only_guarded(&self) {
        // Do not block the Guardian's command owner while another thread holds
        // the transition and needs a Guardian response. Every effect cut also
        // checks the deadline, so a busy owner cannot enable a late effect.
        let Ok(_transition) = self.shutdown.transition.try_lock() else {
            return;
        };
        if !self.shutdown.is_running() {
            return;
        }
        let Ok(mut current) = self.current.try_lock() else {
            return;
        };
        let Some(active) = current.as_mut() else {
            return;
        };
        if let Some(ledger) = active.menu_quit.as_mut() {
            let now = Instant::now();
            ledger.expire(now);
            if let Some(menu) = &self.menu {
                menu.expire_menu_only_intent(now);
            }
        }
    }

    fn apply_menu_only_sweep(
        session: &mut WindowSession,
        active: &mut ActivePrimaryGeneration,
        sequence: u64,
        window: WindowRef,
        failed: &mut Option<u32>,
    ) -> Result<Result<(), state::Refusal>, HostAppError> {
        Ok(
            match Self::menu_quit_sweep_locked(session, active, sequence, window) {
                Ok(MenuQuitSweep::New(CloseOutcome::Requested {
                    fact: Some(fact), ..
                })) => {
                    // Use the same real GH531 ordered fact publication.
                    event(active, &fact.event, &mut session.navigation_payload, failed)?;
                    Ok(())
                }
                Ok(MenuQuitSweep::Replay(sweep)) => {
                    debug_assert_eq!(sweep.window, window);
                    Ok(())
                }
                Ok(MenuQuitSweep::Retained) => Ok(()),
                Ok(MenuQuitSweep::New(_)) => {
                    return Err(protocol("invalid close owner outcome"));
                }
                Err(e) => Err(e),
            },
        )
    }

    fn apply_menu_only_operation(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        operation: Op,
        active: &mut ActivePrimaryGeneration,
        session: &mut WindowSession,
        progress: &mut DispatchProgress,
    ) -> Result<Result<(), state::Refusal>, HostAppError> {
        let (sequence, _) = request_key(operation);
        let now = Instant::now();
        let menu = self
            .menu
            .as_ref()
            .ok_or_else(|| protocol("native menu owner unavailable"))?;
        // Read the existing native work owners under this lock cut.
        let clear = self.menu_only_native_work_clear();
        let status = match operation {
            Op::Begin { native_intent, .. } => {
                let ledger = active
                    .menu_quit
                    .as_mut()
                    .ok_or_else(|| protocol("ledger unavailable"))?;
                let r = ledger.begin(sequence, native_intent, now, |n| {
                    menu.consume_menu_only_intent(caller, n)
                });
                if r.is_err()
                    && let Some(n) = native_intent
                {
                    menu.retire_unbound_menu_only_intent(caller, n);
                }
                r.map(|_| ())
            }
            Op::BindNative { native_intent, .. } => {
                let ledger = active
                    .menu_quit
                    .as_mut()
                    .ok_or_else(|| protocol("ledger unavailable"))?;
                let r = ledger.bind_native(sequence, native_intent, now, |n| {
                    menu.consume_menu_only_intent(caller, n)
                });
                if r.is_err() {
                    menu.retire_unbound_menu_only_intent(caller, native_intent);
                }
                r.map(|_| ())
            }
            Op::SweepClose { window, .. } => {
                return Self::apply_menu_only_sweep(
                    session,
                    active,
                    sequence,
                    window,
                    &mut progress.failed,
                );
            }
            Op::Prepare { .. } => {
                Self::menu_quit_prepare_locked(session, active, sequence, clear).map(|_| ())
            }
            Op::Cancel { prepared, .. } => active
                .menu_quit
                .as_mut()
                .ok_or_else(|| protocol("ledger unavailable"))?
                .cancel(sequence, prepared, now)
                .map(|_| ()),
            Op::Query { .. } => active
                .menu_quit
                .as_mut()
                .ok_or_else(|| protocol("ledger unavailable"))?
                .query(sequence, now)
                .map(|_| ()),
            Op::Settle { outcome, .. } => active
                .menu_quit
                .as_mut()
                .ok_or_else(|| protocol("ledger unavailable"))?
                .settle(sequence, from_settled(outcome))
                .map(|_| ()),
            Op::RetireUnadmitted { .. } => active
                .menu_quit
                .as_mut()
                .ok_or_else(|| protocol("ledger unavailable"))?
                .retire_unadmitted(sequence)
                .map(|_| ()),
            Op::Commit { prepared, .. } => {
                let ledger = active
                    .menu_quit
                    .as_mut()
                    .ok_or_else(|| protocol("ledger unavailable"))?;
                match ledger.begin_commit(sequence, prepared, now) {
                    Ok(state::CommitAdmission::DrainUntil(deadline)) => {
                        // Existing pending lifecycle correlation participates
                        // in the existing generation retirement ERR path.
                        active.pending_quit = Some(correlation);
                        progress.drain = Some((sequence, prepared, deadline));
                        return Ok(Ok(()));
                    }
                    Ok(state::CommitAdmission::Replay(_)) => Ok(()),
                    Err(e) => Err(e),
                }
            }
        };
        Ok(status)
    }

    /// The real authenticated primary reader routes all closed extension
    /// operations here. Return true only when the existing terminal tail ran.
    pub(in crate::app_session) fn dispatch_menu_only(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        payload: &[u8],
        reader: &mut BootstrapStream,
    ) -> Result<bool, HostAppError> {
        let mut progress = DispatchProgress::default();
        let result = with_primary_caller_locked(&self.current, &self.shutdown, caller, |current| {
            let outcome = (|| {
                let active = current
                    .as_mut()
                    .ok_or_else(|| protocol("current primary disappeared"))?;
                // Only W2's authenticated exact-pair owner may create this
                // ledger; legacy links cannot even decode an extension body.
                if active.menu_quit.is_none() {
                    return Err(protocol("MenuOnly pairing not admitted"));
                }
                let operation = decode_menu_only_request(payload)
                    .map_err(|source| app_ipc("MenuOnly request decode", &source))?;
                let (sequence, kind) = request_key(operation);
                let windows = self
                    .windows
                    .as_ref()
                    .ok_or_else(|| protocol("window owner unavailable"))?;
                let mut session = windows
                    .lock()
                    .map_err(|_| app_detail("MenuOnly", "window registry lock poisoned"))?;
                if !self.window_ready.load(Ordering::Acquire)
                    || !session.menu_only_selected(owner(active))
                {
                    return Err(protocol("MenuOnly window owner not ready/subscribed"));
                }
                let status = self.apply_menu_only_operation(
                    caller,
                    correlation,
                    operation,
                    active,
                    &mut session,
                    &mut progress,
                )?;
                if progress.drain.is_some() {
                    return Ok(());
                }
                let ledger = active
                    .menu_quit
                    .as_ref()
                    .ok_or_else(|| protocol("ledger unavailable"))?;
                let response = response(sequence, ledger.status(sequence), kind, status.err());
                reply(active, correlation, &response, &mut progress.failed)
            })();
            self.finish_window_write(current, progress.failed, outcome)
        });
        if let Some(attempt) = progress.failed {
            collapse_app_results([result, self.link_failed(attempt)])?;
            return Ok(false);
        }
        result?;
        let Some((sequence, prepared, deadline)) = progress.drain else {
            return Ok(false);
        };

        self.finish_menu_only_drain(caller, correlation, sequence, prepared, deadline, reader)
    }

    fn finish_menu_only_drain(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        sequence: u64,
        prepared: u64,
        deadline: Instant,
        reader: &mut BootstrapStream,
    ) -> Result<bool, HostAppError> {
        // Same reader is paused. No transition/current/windows held here.
        if let Some(weak) = &self.fs {
            let fs = weak
                .upgrade()
                .ok_or_else(|| protocol("filesystem owner disappeared"))?;
            fs.menu_quit_drain_until(deadline)?;
        }
        match self.menu_quit_reserve_cut(caller, sequence, prepared, |_, _| {
            self.menu_only_native_work_clear()
        }) {
            Ok(state::Phase::Committed) => {
                // Actual irreversible reservation was taken at the owner cut.
                // The existing post-reserve tail publishes Accepted only after
                // Guardian preparation and accepted session cause.
                self.menu_only_reserved_tail(
                    caller.attempt,
                    sequence,
                    prepared,
                    correlation,
                    reader,
                )?;
                Ok(true)
            }
            Ok(state::Phase::Retained | state::Phase::Canceled) => {
                let mut failed = None;
                let result =
                    with_primary_caller_locked(&self.current, &self.shutdown, caller, |current| {
                        let active = current
                            .as_mut()
                            .ok_or_else(|| protocol("current primary disappeared"))?;
                        if active.pending_quit != Some(correlation) {
                            return Err(protocol("commit correlation retired"));
                        }
                        let ledger = active
                            .menu_quit
                            .as_ref()
                            .ok_or_else(|| protocol("ledger unavailable"))?;
                        let result =
                            response(sequence, ledger.status(sequence), Kind::Commit, None);
                        active.pending_quit = None;
                        reply(active, correlation, &result, &mut failed)
                    });
                if let Some(attempt) = failed {
                    collapse_app_results([result, self.link_failed(attempt)])?;
                } else {
                    result?;
                }
                Ok(false)
            }
            // An ambiguous drain/owner loss is not a safe Retained result.
            _ => Err(protocol(
                "MenuOnly commit did not obtain a definite current outcome",
            )),
        }
    }
}
