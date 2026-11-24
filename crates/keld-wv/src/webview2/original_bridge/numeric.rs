//! One physically prepaid numeric request and one native reply publication.
//! This shares the existing UI call budget, source fence and native post position.

use super::capture::CaptureCredit;
use super::control::NativeOperation;
use super::current::Action;
use super::post::{PostAuthority, PostResult, PreparedPost};
use super::{OriginalBridge, WvError, failure};
use crate::original_call::queue::numeric::NativeNumericResultReservation;
use crate::original_call::queue::storage::{StorageSignal, allocation_bytes};
use crate::original_call::request_for_lease;
use crate::renderer_bridge::{
    NativeMessageFacts, RendererBridgeOperation, RendererBridgeOutcome, RendererBridgeRequest,
    RendererRoleWitness,
};
use crate::renderer_contract::CheckedNativeDocumentLease;
use crate::wv_link::HostRendererMessage;
use std::num::{NonZeroU16, NonZeroU32};
use std::sync::Arc;
use std::sync::mpsc::TrySendError;

pub(super) struct NumericInvoke {
    pub(super) credential: String,
    pub(super) request: NonZeroU32,
    pub(super) channel: NonZeroU16,
    pub(super) payload: Vec<u8>,
}

pub(super) struct NumericCall {
    pub(super) document: CheckedNativeDocumentLease,
    pub(super) role: RendererRoleWitness,
    pub(super) epoch: [u8; 32],
    pub(super) request: u32,
    pub(super) input: Option<RendererBridgeRequest>,
    pub(super) terminal: bool,
    pub(super) signal: Arc<StorageSignal>,
    pub(super) charged_bytes: usize,
}

pub(super) struct NumericPublication {
    document: CheckedNativeDocumentLease,
    role: RendererRoleWitness,
    epoch: [u8; 32],
    request: u32,
    outcome: Option<RendererBridgeOutcome>,
    prepared: Option<PreparedPost<NativeNumericResultReservation>>,
}

impl OriginalBridge {
    pub(in crate::webview2::original_bridge) fn capture_numeric_invoke(
        &self,
        input: NumericInvoke,
        document: CheckedNativeDocumentLease,
        facts: NativeMessageFacts,
        credit: &CaptureCredit<'_>,
    ) -> Result<(), WvError> {
        let NumericInvoke {
            credential,
            request,
            channel,
            payload,
        } = input;
        if channel.get() != self.endpoint.admitted_channel {
            return Err(failure(
                "numeric Invoke requests an undeclared Host channel",
            ));
        }
        let epoch: [u8; 32] = credential
            .as_bytes()
            .try_into()
            .map_err(|_| failure("numeric Invoke has no fixed document epoch"))?;
        let nav = self
            .navigation
            .try_borrow()
            .map_err(|_| failure("numeric Invoke document owner is borrowed"))?;
        let mut state = self
            .state
            .try_borrow_mut()
            .map_err(|_| failure("numeric Invoke state is borrowed"))?;
        if self.retired.get()
            || self.faulted.get()
            || !state.matches(nav.document(), &document, &epoch, true)
            || state.numeric.is_some()
            || request.get() <= state.numeric_last
        {
            return Err(failure(
                "numeric Invoke lacks its single current registered document or sequence",
            ));
        }
        let role = state
            .binding
            .route_role()
            .filter(|role| role.is_live())
            .cloned()
            .ok_or_else(|| failure("numeric Invoke has no current authenticated Runtime route"))?;
        let retained = NativeNumericResultReservation::prepayment_bytes()
            .checked_add(std::mem::size_of::<NumericCall>())
            .and_then(|bytes| bytes.checked_add(allocation_bytes().ok()?))
            .ok_or_else(|| failure("numeric result storage account overflow"))?;
        credit.grow(retained)?;
        let signal = Arc::new(StorageSignal::new(Some(self.proxy.clone()), self.id));
        let storage =
            NativeNumericResultReservation::mint(&signal, document.clone(), request.get());
        let mut input = request_for_lease(
            document.clone(),
            request.get(),
            RendererBridgeOperation::Invoke,
            payload,
        );
        input.channel = channel.get();
        input.native_facts = Some(facts);
        input.role_witness = Some(role.clone());
        input.numeric_result = Some(storage);
        state.numeric = Some(NumericCall {
            document,
            role,
            epoch,
            request: request.get(),
            input: Some(input),
            terminal: false,
            signal,
            charged_bytes: credit.retained_bytes(),
        });
        state.numeric_last = request.get();
        credit.retain_as_call();
        drop(state);
        drop(nav);
        self.wake();
        Ok(())
    }

    /// Full retains the exact original request; Close cancels only an unentered
    /// request and waits for its physical Core result storage disposal.
    pub(super) fn service_numeric_on_ui(&self) -> Result<(), WvError> {
        let mut state = self
            .state
            .try_borrow_mut()
            .map_err(|_| failure("numeric result cleanup state is borrowed"))?;
        let Some(call) = state.numeric.as_mut() else {
            return Ok(());
        };
        if self.retired.get()
            || self.faulted.get()
            || self.resource.actual_post_controller_closed()
            || !call.document.is_current()
            || !call.role.is_live()
        {
            drop(call.input.take());
            call.terminal = true;
        } else if let Some(input) = call.input.take() {
            match self.endpoint.requests.try_send(input) {
                Ok(()) => {}
                Err(TrySendError::Full(input)) => call.input = Some(input),
                Err(TrySendError::Disconnected(input)) => {
                    call.input = Some(input);
                    return Err(failure("numeric original native sender disconnected"));
                }
            }
        }
        let released =
            call.terminal && call.input.is_none() && StorageSignal::reusable(&call.signal);
        if released {
            let charged = call.charged_bytes;
            state.numeric = None;
            drop(state);
            self.budget
                .try_borrow_mut()
                .map_err(|_| failure("numeric original call budget is borrowed"))?
                .release(charged)?;
        }
        Ok(())
    }

    pub(super) fn attach_numeric_outcome(
        &self,
        pending: &mut Option<RendererBridgeOutcome>,
    ) -> Result<bool, WvError> {
        if !self.current.is_empty() {
            return Ok(false);
        }
        let mut state = self
            .state
            .try_borrow_mut()
            .map_err(|_| failure("numeric outcome original state is borrowed"))?;
        let call = state
            .numeric
            .as_mut()
            .ok_or_else(|| failure("numeric outcome has no original request"))?;
        if call.input.is_some() {
            return Err(failure(
                "numeric outcome cannot replace an unentered original request",
            ));
        }
        let outcome = pending
            .as_ref()
            .ok_or_else(|| failure("numeric outcome input vanished"))?;
        let (webview, navigation, request, token) = match outcome {
            RendererBridgeOutcome::Reply {
                webview,
                navigation,
                request,
                numeric_result,
                ..
            }
            | RendererBridgeOutcome::Error {
                webview,
                navigation,
                request,
                numeric_result,
                ..
            } => (*webview, *navigation, *request, numeric_result.as_ref()),
            _ => return Err(failure("numeric result has an unexpected native operation")),
        };
        if webview != self.id
            || navigation != u64::from(call.document.stamp().observed_generation())
            || request != call.request
            || token.is_none_or(|token| {
                !token.matches_request(webview, navigation, request, &call.document)
            })
        {
            return Err(failure(
                "numeric result differs from exact native source and reservation",
            ));
        }
        if call.terminal {
            // A revoked document or Runtime may still own a Core result.
            // Dispose that exact paid result before refunding the UI record.
            drop(pending.take());
            drop(state);
            self.wake();
            return Ok(true);
        }
        let mut result = Some(NumericPublication {
            document: call.document.clone(),
            role: call.role.clone(),
            epoch: call.epoch,
            request: call.request,
            outcome: pending.take(),
            prepared: None,
        });
        if !self.current.attach(&mut result, NativeOperation::Numeric) {
            return Err(failure("numeric result lost its single native position"));
        }
        call.terminal = true;
        drop(state);
        self.wake();
        Ok(true)
    }
}

impl NumericPublication {
    pub(super) fn dispose_if_quiescent(&mut self) -> Action {
        if let Some(prepared) = self.prepared.take() {
            match prepared.into_charge_after_close() {
                Ok(charge) => drop(charge),
                Err(original) => {
                    self.prepared = Some(original);
                    return Action::Keep;
                }
            }
        }
        Action::Dispose
    }

    fn prepare(&mut self) -> Result<(), WvError> {
        let epoch = std::str::from_utf8(&self.epoch)
            .map_err(|_| failure("numeric original epoch is invalid"))?;
        let outcome = self
            .outcome
            .as_mut()
            .ok_or_else(|| failure("numeric original result was lost"))?;
        let prepare_reply =
            |carrier: HostRendererMessage<'_>,
             bytes: usize,
             token: &mut Option<NativeNumericResultReservation>| {
                let charge = token
                    .take()
                    .ok_or_else(|| failure("numeric physical result prepayment was lost"))?;
                match PreparedPost::prepare_charged(
                    &carrier,
                    epoch,
                    self.document.clone(),
                    PostAuthority::Current(self.role.clone()),
                    charge,
                    |charge, encoded, backing| {
                        let accounted = bytes
                            .saturating_add(encoded)
                            .saturating_add(backing)
                            .saturating_add(std::mem::size_of::<RendererBridgeOutcome>())
                            .saturating_add(std::mem::size_of::<NumericPublication>());
                        charge
                            .covers_storage(accounted)
                            .then_some(())
                            .ok_or("numeric result exceeds its original storage prepayment")
                    },
                ) {
                    Ok(prepared) => Ok(prepared),
                    Err(error) => {
                        *token = Some(error.charge);
                        Err(failure(error.detail))
                    }
                }
            };
        let prepared = match outcome {
            RendererBridgeOutcome::Reply {
                payload,
                numeric_result,
                ..
            } => prepare_reply(
                HostRendererMessage::Reply {
                    request: self.request,
                    ok: true,
                    payload,
                },
                payload.capacity(),
                numeric_result,
            )?,
            RendererBridgeOutcome::Error {
                code,
                detail,
                numeric_result,
                ..
            } => prepare_reply(
                HostRendererMessage::Error {
                    request: self.request,
                    ok: false,
                    code,
                    detail,
                },
                code.capacity().saturating_add(detail.capacity()),
                numeric_result,
            )?,
            _ => {
                return Err(failure(
                    "numeric publication has an unexpected Core outcome",
                ));
            }
        };
        self.prepared = Some(prepared);
        self.outcome = None;
        Ok(())
    }

    pub(super) fn drive(&mut self, bridge: &OriginalBridge) -> Result<Action, WvError> {
        if bridge.retired.get()
            || bridge.faulted.get()
            || !self.document.is_current()
            || !self.role.is_live()
        {
            return Ok(self.dispose_if_quiescent());
        }
        if self.prepared.is_none() {
            self.prepare()?;
        }
        let prepared = self
            .prepared
            .as_mut()
            .ok_or_else(|| failure("numeric prepared native result is absent"))?;
        let result = prepared.post_with_entry(&bridge.resource, &mut |lease, epoch, owner| {
            if bridge.retired.get() || bridge.faulted.get() {
                return false;
            }
            bridge.state.try_borrow().is_ok_and(|state| {
                state.matches(owner, lease, epoch, true)
                    && state.numeric.as_ref().is_some_and(|call| {
                        call.terminal
                            && call.request == self.request
                            && call.document.same_binding(lease)
                            && call.role.same_role(&self.role)
                    })
            })
        });
        match result {
            PostResult::Returned(Ok(()))
            | PostResult::AlreadyReturned
            | PostResult::NotAdmitted => Ok(self.dispose_if_quiescent()),
            PostResult::Returned(Err(_)) => Err(failure(
                "numeric native PostWebMessageAsString returned a failure",
            )),
            PostResult::OutcomeUnknown => Err(failure(
                "numeric native result return is unproved; original storage retained",
            )),
        }
    }
}
