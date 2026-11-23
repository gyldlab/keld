//! Actual app-call/refusal and `SendResult` publication reuse the sole COM owner.
use super::super::control::NativeOperation;
use super::super::current::Action;
use super::super::post::{PostAuthority, PostResult, PreparedControl, PreparedPost};
use super::{CallCharge, OriginalBridge, PendingCall, Rc, WvError, failure};
use crate::original_call::queue::storage::StorageSignal;
use crate::renderer_bridge::{
    NativeControlReservation, RendererBridgeOutcome, RendererRoleWitness,
};
use crate::renderer_contract::CheckedNativeDocumentLease;
use crate::wv_link::HostRendererMessage;

enum PreparedCall {
    App(PreparedPost<Rc<CallCharge>>),
    Refused(PreparedControl),
}
pub(in crate::webview2::original_bridge) struct CallPublication {
    call: u32,
    document: CheckedNativeDocumentLease,
    refused: bool,
    role: RendererRoleWitness,
    prepared: Option<PreparedCall>,
    // Core's accepted Preflight CONTROL slot is held through actual native
    // disposal; local AppCall bytes belong to the original LocalCallBudget.
    control: Option<NativeControlReservation>,
    _charge: Rc<CallCharge>,
}
impl CallPublication {
    pub(in crate::webview2::original_bridge) fn dispose_if_quiescent(&mut self) -> Action {
        let Some(prepared) = self.prepared.take() else {
            return Action::Dispose;
        };
        match prepared {
            PreparedCall::App(prepared) => match prepared.into_charge_after_close() {
                Ok(charge) => drop(charge),
                Err(retained) => {
                    self.prepared = Some(PreparedCall::App(retained));
                    return Action::Keep;
                }
            },
            PreparedCall::Refused(prepared) => match prepared.into_charge_after_close() {
                Ok(control) => self.control = Some(control),
                Err(retained) => {
                    self.prepared = Some(PreparedCall::Refused(retained));
                    return Action::Keep;
                }
            },
        }
        Action::Dispose
    }

    pub(in crate::webview2::original_bridge) fn drive(
        &mut self,
        bridge: &OriginalBridge,
    ) -> Result<Action, WvError> {
        if bridge.retired.get() || bridge.faulted.get() || !self.document.is_current() {
            return Ok(self.dispose_if_quiescent());
        }
        let refused = self.refused;
        let role = &self.role;
        let call = self.call;
        let mut entry =
            |lease: &CheckedNativeDocumentLease,
             epoch: &[u8; 32],
             owner: &crate::native_document::NativeDocumentOwner| {
                let Ok(mut state) = bridge.state.try_borrow_mut() else {
                    return false;
                };
                if bridge.retired.get()
                    || bridge.faulted.get()
                    || !state.matches(owner, lease, epoch, true)
                    || !state.binding.role_current(role)
                {
                    return false;
                }
                let calls = &mut state.calls;
                if !refused && calls.active.is_some() {
                    return false;
                }
                let Some(record) = calls.find_mut(lease, call) else {
                    return false;
                };
                if record.publication.entered
                    || record.cancelled
                    || !record.publication.staged
                    || record.accepted != Some(!refused)
                    || !StorageSignal::reusable(&record.preflight_storage)
                {
                    return false;
                }
                if !refused {
                    record.publication.entered = true;
                    calls.active = Some(call);
                }
                true
            };
        let prepared = self
            .prepared
            .as_mut()
            .ok_or_else(|| failure("original app publication lost its prepared bytes"))?;
        let result = match prepared {
            PreparedCall::App(post) => post.post_with_entry(&bridge.resource, &mut entry),
            PreparedCall::Refused(post) => post.post_with_entry(&bridge.resource, &mut entry),
        };
        match result {
            PostResult::Returned(Ok(())) => {
                let mut state = bridge
                    .state
                    .try_borrow_mut()
                    .map_err(|_| failure("original app post-return state borrowed"))?;
                let record = state
                    .calls
                    .find_mut(&self.document, self.call)
                    .ok_or_else(|| failure("original app post-return lost its same call"))?;
                record.publication.returned = true;
                drop(state);
                Ok(self.dispose_if_quiescent())
            }
            PostResult::NotAdmitted => {
                let mut state = bridge
                    .state
                    .try_borrow_mut()
                    .map_err(|_| failure("original no-entry cancellation state borrowed"))?;
                let record = state
                    .calls
                    .find_mut(&self.document, self.call)
                    .ok_or_else(|| failure("original no-entry cancellation lost its call"))?;
                if record.publication.entered {
                    return Err(failure(
                        "original no-entry result contradicts Function entry",
                    ));
                }
                record.cancelled = true;
                drop(state);
                Ok(self.dispose_if_quiescent())
            }
            PostResult::AlreadyReturned => Ok(self.dispose_if_quiescent()),
            PostResult::Returned(Err(_)) => Err(failure("actual original app publication failed")),
            PostResult::OutcomeUnknown => {
                Err(failure("original app publication return is unproved"))
            }
        }
    }
}

pub(in crate::webview2::original_bridge) struct SendPublication {
    outcome: RendererBridgeOutcome,
    document: CheckedNativeDocumentLease,
    role: RendererRoleWitness,
    epoch: [u8; 32],
    call: u32,
    prepared: Option<PreparedControl>,
    _charge: Rc<CallCharge>,
}
impl SendPublication {
    pub(in crate::webview2::original_bridge) fn dispose_if_quiescent(&mut self) -> Action {
        if let Some(prepared) = self.prepared.take() {
            match prepared.into_charge_after_close() {
                Ok(charge) => {
                    if let RendererBridgeOutcome::SendResult { control, .. } = &mut self.outcome {
                        *control = Some(charge);
                    }
                }
                Err(retained) => {
                    self.prepared = Some(retained);
                    return Action::Keep;
                }
            }
        }
        Action::Dispose
    }

    pub(in crate::webview2::original_bridge) fn drive(
        &mut self,
        bridge: &OriginalBridge,
    ) -> Result<Action, WvError> {
        if bridge.retired.get()
            || bridge.faulted.get()
            || !self.document.is_current()
            || !self.role.is_live()
        {
            return Ok(self.dispose_if_quiescent());
        }
        let RendererBridgeOutcome::SendResult {
            request,
            disposition,
            control,
            ..
        } = &mut self.outcome
        else {
            return Err(failure("original Send publication changed outcome shape"));
        };
        let message = *request;
        if self.prepared.is_none() {
            let charge = control
                .take()
                .ok_or_else(|| failure("original SendResult lost its Core CONTROL token"))?;
            let epoch = std::str::from_utf8(&self.epoch)
                .map_err(|_| failure("original SendResult epoch is not UTF8"))?;
            match PreparedControl::prepare(
                &HostRendererMessage::SendResult {
                    message,
                    disposition,
                },
                epoch,
                self.document.clone(),
                PostAuthority::Current(self.role.clone()),
                charge,
            ) {
                Ok(prepared) => self.prepared = Some(prepared),
                Err(error) => {
                    *control = Some(error.charge);
                    return Err(failure(error.detail));
                }
            }
        }
        let call = self.call;
        let prepared = self
            .prepared
            .as_mut()
            .ok_or_else(|| failure("original SendResult native backing disappeared"))?;
        let result = prepared.post_with_entry(&bridge.resource, &mut |document, epoch, owner| {
            let Ok(state) = bridge.state.try_borrow() else {
                return false;
            };
            !bridge.retired.get()
                && !bridge.faulted.get()
                && state.matches(owner, document, epoch, true)
                && state.binding.role_current(&self.role)
                && state.calls.entries.iter().any(|entry| {
                    entry.matches(document, call)
                        && entry.message == Some(message)
                        && entry.send_progress.handed_off
                        && entry.send_progress.result_staged
                        && !entry.send_progress.result_returned
                })
        });
        match result {
            PostResult::Returned(Ok(())) => {
                let mut state = bridge
                    .state
                    .try_borrow_mut()
                    .map_err(|_| failure("original SendResult post-return state borrowed"))?;
                let record = state
                    .calls
                    .find_mut(&self.document, self.call)
                    .ok_or_else(|| failure("original SendResult post-return lost its call"))?;
                record.send_progress.result_returned = true;
                drop(state);
                Ok(self.dispose_if_quiescent())
            }
            PostResult::NotAdmitted => {
                // No successor delivery. Normal service may dispose this retired
                // record only after all original request/native storage owners end.
                let mut state = bridge
                    .state
                    .try_borrow_mut()
                    .map_err(|_| failure("original SendResult cancellation state borrowed"))?;
                let record = state
                    .calls
                    .find_mut(&self.document, self.call)
                    .ok_or_else(|| failure("original SendResult cancellation lost its call"))?;
                record.cancelled = true;
                drop(state);
                Ok(self.dispose_if_quiescent())
            }
            PostResult::AlreadyReturned => Ok(self.dispose_if_quiescent()),
            PostResult::Returned(Err(_)) => {
                Err(failure("actual original SendResult publication failed"))
            }
            PostResult::OutcomeUnknown => {
                Err(failure("original SendResult native return is unproved"))
            }
        }
    }
}

impl OriginalBridge {
    /// CONTROL completion is eligible even while a Function waits for its
    /// asynchronous `SendResult`. App calls remain serial until call-finished.
    pub(in crate::webview2::original_bridge) fn stage_call_publication(
        &self,
    ) -> Result<(), WvError> {
        if !self.current.is_empty() || self.retired.get() || self.faulted.get() {
            return Ok(());
        }
        let mut state = self
            .state
            .try_borrow_mut()
            .map_err(|_| failure("original call staging state borrowed"))?;
        let result_index = state.calls.entries.iter().position(|entry| {
            entry.send_result.is_some()
                && !entry.send_progress.result_staged
                && !entry.retired(self)
        });
        if let Some(index) = result_index {
            let record = &mut state.calls.entries[index];
            let outcome = record
                .send_result
                .take()
                .ok_or_else(|| failure("retained SendResult disappeared before staging"))?;
            let mut pending = Some(SendPublication {
                outcome,
                document: record.document.clone(),
                role: record.role.clone(),
                epoch: record.epoch,
                call: record.input.call,
                prepared: None,
                _charge: Rc::clone(&record.charge),
            });
            record.send_progress.result_staged = true;
            drop(state);
            if !self
                .current
                .attach(&mut pending, NativeOperation::SendResult)
            {
                return Err(failure(
                    "original SendResult native position became occupied",
                ));
            }
            return Ok(());
        }
        if state.calls.active.is_some() {
            return Ok(());
        }
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        if let Some(entry) = state.calls.entries.iter().find(|entry| {
            entry.topic.is_none()
                && entry.publication_ready()
                && !entry.retired(self)
                && !state.binding.role_current(&entry.role)
        }) {
            super::observe_early_local_call_for_test(&entry.document, entry.input.call);
        }
        let Some(index) = state.calls.entries.iter().position(|entry| {
            entry.publication_ready()
                && !entry.retired(self)
                && state.binding.role_current(&entry.role)
        }) else {
            return Ok(());
        };
        let record = &mut state.calls.entries[index];
        let Some(accepted) = record.accepted else {
            return Ok(());
        };
        if !StorageSignal::reusable(&record.preflight_storage) {
            return Ok(());
        }
        let mut pending = Some(self.prepare_call_publication(record, accepted)?);
        record.publication.staged = true;
        drop(state);
        if !self.current.attach(&mut pending, NativeOperation::Call) {
            return Err(failure("original app-call native position became occupied"));
        }
        Ok(())
    }

    fn prepare_call_publication(
        &self,
        record: &mut PendingCall,
        accepted: bool,
    ) -> Result<CallPublication, WvError> {
        let epoch = std::str::from_utf8(&record.epoch)
            .map_err(|_| failure("original call epoch is not UTF8"))?;
        let mut control = record.preflight_control.take();
        if record.topic.is_some() && control.is_none() {
            return Err(failure(
                "effectful original call lacks its actual Preflight CONTROL result",
            ));
        }
        let prepared = if accepted {
            match PreparedPost::prepare_charged(
                &HostRendererMessage::app_call(&record.input),
                epoch,
                record.document.clone(),
                PostAuthority::Current(record.role.clone()),
                Rc::clone(&record.charge),
                |charge, _, backing| {
                    charge.grow(self, backing).map_err(
                        |_| "original app-call native backing exceeded its existing account",
                    )
                },
            ) {
                Ok(post) => PreparedCall::App(post),
                Err(error) => {
                    drop(error.charge);
                    record.preflight_control = control;
                    return Err(failure(error.detail));
                }
            }
        } else {
            let charge = control
                .take()
                .ok_or_else(|| failure("refused original call lacks its Core CONTROL token"))?;
            match PreparedControl::prepare(
                &HostRendererMessage::AppRefused {
                    call: record.input.call,
                },
                epoch,
                record.document.clone(),
                PostAuthority::Current(record.role.clone()),
                charge,
            ) {
                Ok(post) => PreparedCall::Refused(post),
                Err(error) => {
                    record.preflight_control = Some(error.charge);
                    return Err(failure(error.detail));
                }
            }
        };
        Ok(CallPublication {
            call: record.input.call,
            document: record.document.clone(),
            refused: !accepted,
            role: record.role.clone(),
            prepared: Some(prepared),
            control,
            _charge: Rc::clone(&record.charge),
        })
    }
}
