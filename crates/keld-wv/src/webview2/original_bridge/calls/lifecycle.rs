//! Existing endpoint handoff and independently observed local storage disposal.
use std::sync::mpsc::{SyncSender, TrySendError};

use super::{LocalCalls, OriginalBridge, PENDING_CALLS, PendingCall, WvError, failure};
use crate::original_call::queue::storage::{StorageSignal, StorageToken};
use crate::original_call::request_for_lease;
use crate::renderer_bridge::{
    RendererBridgeOperation, RendererBridgeOutcome, RendererBridgeRequest,
};

pub(super) fn offer(
    sender: &SyncSender<RendererBridgeRequest>,
    pending: &mut Option<RendererBridgeRequest>,
) -> Result<bool, WvError> {
    let Some(request) = pending.take() else {
        return Ok(false);
    };
    match sender.try_send(request) {
        Ok(()) => Ok(true),
        Err(TrySendError::Full(request)) => {
            *pending = Some(request);
            Ok(false)
        }
        Err(TrySendError::Disconnected(request)) => {
            *pending = Some(request);
            Err(failure(
                "original call endpoint disconnected with input retained",
            ))
        }
    }
}

impl LocalCalls {
    /// Reuse the existing entries as the Core slot owner; no extra queue,
    /// counter, quota or speculative refusal is introduced.
    pub(super) fn offer_next_preflight(
        &mut self,
        sender: &SyncSender<RendererBridgeRequest>,
    ) -> Result<(), WvError> {
        if self.entries.iter().any(PendingCall::holds_preflight) {
            return Ok(());
        }
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.preflight.is_some() && !entry.preflight_progress.sent)
            && offer(sender, &mut entry.preflight)?
        {
            entry.preflight_progress.sent = true;
        }
        Ok(())
    }
}

impl super::super::state::State {
    /// A callback may queue another local request before its own main-to-renderer
    /// DATA record has returned and physically released its backing.
    /// Keep this same view's next effectful preflight in `LocalCalls` until both
    /// owners are absent. Completion, aborts, and local calls remain independent.
    pub(in crate::webview2::original_bridge) fn offer_next_preflight_after_response(
        &mut self,
        sender: &SyncSender<RendererBridgeRequest>,
    ) -> Result<(), WvError> {
        if self.pending_event.is_some() || self.event_receipt.is_some() {
            return Ok(());
        }
        self.calls.offer_next_preflight(sender)
    }
}

impl PendingCall {
    pub(super) fn service_preflight_abort(
        &mut self,
        sender: &SyncSender<RendererBridgeRequest>,
        retired: bool,
    ) -> Result<(), WvError> {
        let abort = self.preflight_progress.sent
            && (self.accepted == Some(true) || (retired && self.accepted.is_none()))
            && !self.send_progress.handed_off
            && self.send.is_none()
            && (self.function.finished || self.cancelled || retired)
            && !self.preflight_progress.abort_sent;
        if abort && self.abort.is_none() && StorageSignal::reusable(&self.preflight_storage) {
            let Some(token) = StorageToken::try_acquire(&self.preflight_storage) else {
                return Err(failure("original abort lost exclusive input storage"));
            };
            let mut request = request_for_lease(
                self.document.clone(),
                self.input.call,
                RendererBridgeOperation::PreflightAborted,
                Vec::new(),
            );
            request.role_witness = Some(self.role.clone());
            request.send_input = Some(token);
            self.abort = Some(request);
        }
        if self.abort.is_some() && offer(sender, &mut self.abort)? {
            self.preflight_progress.abort_sent = true;
        }
        Ok(())
    }
}

impl OriginalBridge {
    /// Called outside native entry and callback guards, including after same
    /// controller Close. A full endpoint keeps the same request and token.
    pub(in crate::webview2::original_bridge) fn service_calls_on_ui(&self) -> Result<(), WvError> {
        let closed = self.resource.actual_post_controller_closed();
        self.discard_retired_call_inputs(closed)?;

        if !closed {
            let mut state = self
                .state
                .try_borrow_mut()
                .map_err(|_| failure("original call service state borrowed"))?;
            // Completion and abort input always progress before another
            // effectful original is offered to Core's one preflight/DATA slot.
            for entry in &mut state.calls.entries {
                let retired = entry.retired(self);
                if entry.send.is_some() && offer(&self.endpoint.requests, &mut entry.send)? {
                    entry.send_progress.handed_off = true;
                }
                entry.service_preflight_abort(&self.endpoint.requests, retired)?;
            }
            // Early inputs remain in the same prepaid LocalCalls record.
            // The exact paid route must exist before Core receives preflight.
            let route_ready = state
                .calls
                .entries
                .iter()
                .find(|entry| entry.preflight.is_some() && !entry.preflight_progress.sent)
                .is_some_and(|entry| {
                    entry.document.is_current() && state.binding.role_current(&entry.role)
                });
            if route_ready {
                state.offer_next_preflight_after_response(&self.endpoint.requests)?;
            }
        }

        for _ in 0..PENDING_CALLS {
            let disposed = {
                let mut state = self
                    .state
                    .try_borrow_mut()
                    .map_err(|_| failure("original call reaper state borrowed"))?;
                let calls = &mut state.calls;
                let index = calls
                    .entries
                    .iter()
                    .position(|entry| entry.disposal_ready(self, closed));
                index.map(|index| {
                    let entry = &calls.entries[index];
                    let same_active = calls.active == Some(entry.input.call)
                        && calls
                            .document
                            .as_ref()
                            .is_some_and(|current| current.same_binding(&entry.document));
                    if same_active {
                        calls.active = None;
                    }
                    calls.entries.remove(index)
                })
            };
            let Some(disposed) = disposed else {
                break;
            };
            let bytes = disposed.charge.bytes.get();
            // Actual DTOs and their signal owners die before credit returns.
            // Neither State nor navigation is borrowed across their Drop.
            drop(disposed);
            self.budget
                .try_borrow_mut()
                .map_err(|_| failure("original call disposal account borrowed"))?
                .release(bytes)?;
        }
        Ok(())
    }

    fn discard_retired_call_inputs(&self, closed: bool) -> Result<(), WvError> {
        // A token's Drop can wake the UI through native PostMessage. Move
        // retired owners out of State first, then dispose them without guards.
        // Each iteration removes at least one owner from an existing slot.
        for _ in 0..PENDING_CALLS {
            let disposed = {
                let mut state = self
                    .state
                    .try_borrow_mut()
                    .map_err(|_| failure("original call cleanup state borrowed"))?;
                state.calls.entries.iter_mut().find_map(|entry| {
                    let retired = entry.retired(self);
                    let input = (retired || closed)
                        && (entry.preflight.is_some()
                            || entry.send.is_some()
                            || entry.preflight_control.is_some()
                            || entry.send_result.is_some());
                    if input || (closed && entry.abort.is_some()) {
                        Some((
                            entry.preflight.take(),
                            entry.send.take(),
                            entry.preflight_control.take(),
                            entry.send_result.take(),
                            if closed { entry.abort.take() } else { None },
                        ))
                    } else {
                        None
                    }
                })
            };
            if disposed.is_none() {
                break;
            }
            drop(disposed);
        }
        Ok(())
    }

    /// The outer native owner has already retained this exact outcome. Absence
    /// of a matching old record means stale disposal, never successor lookup.
    pub(in crate::webview2::original_bridge) fn offer_call_outcome(
        &self,
        pending: &mut Option<RendererBridgeOutcome>,
    ) -> Result<bool, WvError> {
        let Some(outcome) = pending.as_ref() else {
            return Ok(false);
        };
        if outcome.webview() != Some(self.id) {
            return Ok(false);
        }
        let mut state = self
            .state
            .try_borrow_mut()
            .map_err(|_| failure("original call outcome state borrowed"))?;
        match outcome {
            RendererBridgeOutcome::Preflight {
                navigation,
                request,
                control,
                ..
            } => {
                if control.is_none() {
                    return Err(failure(
                        "actual Preflight outcome lacks its Core CONTROL charge",
                    ));
                }
                let index = state.calls.entries.iter().position(|entry| {
                    entry.input.call == *request && entry.matches_outcome(*navigation)
                });
                let Some(index) = index else {
                    let unmatched = pending.take();
                    drop(state);
                    drop(unmatched);
                    return Ok(true);
                };
                let entry = &mut state.calls.entries[index];
                if !entry.preflight_progress.sent || entry.accepted.is_some() {
                    return Err(failure(
                        "Preflight result duplicates or precedes the exact request",
                    ));
                }
                let Some(RendererBridgeOutcome::Preflight {
                    accepted, control, ..
                }) = pending.take()
                else {
                    return Err(failure("retained Preflight changed shape"));
                };
                entry.accepted = Some(accepted);
                entry.preflight_control = control;
            }
            RendererBridgeOutcome::SendResult {
                navigation,
                request,
                control,
                ..
            } => {
                if control.is_none() {
                    return Err(failure("actual SendResult lacks its Core CONTROL charge"));
                }
                let index = state.calls.entries.iter().position(|entry| {
                    entry.message == Some(*request) && entry.matches_outcome(*navigation)
                });
                let Some(index) = index else {
                    let unmatched = pending.take();
                    drop(state);
                    drop(unmatched);
                    return Ok(true);
                };
                let entry = &mut state.calls.entries[index];
                if !entry.send_progress.handed_off
                    || entry.send_result.is_some()
                    || entry.send_progress.result_staged
                    || entry.send_progress.result_returned
                {
                    return Err(failure(
                        "SendResult duplicates or precedes original Core Send",
                    ));
                }
                entry.send_result = pending.take();
            }
            _ => return Ok(false),
        }
        drop(state);
        self.wake();
        Ok(true)
    }
}
