//! Actual native event publication and its independent completion facts.
use super::{NativeEvent, PostPhase, failure};
use crate::original_call::request_for_lease;
use crate::original_event::PendingOriginalEvent;
use crate::renderer_bridge::{
    RendererBridgeOperation, RendererBridgeOutcome, RendererBridgeRequest,
};
use crate::webview2::original_bridge::control::NativeOperation;
use crate::webview2::original_bridge::post::{PostResult, PreparedData};
use crate::webview2::original_bridge::{OriginalBridge, WvError};
use crate::wv_link::{HostRendererMessage, WvConsumerDisposition};
use std::sync::mpsc::TrySendError;

impl NativeEvent {
    /// Prepare the same retained event or cancel it before native entry.
    fn prepare_on_ui(&mut self, bridge: &OriginalBridge) -> Result<bool, WvError> {
        let (epoch, receipt) = {
            let nav = bridge
                .navigation
                .try_borrow()
                .map_err(|_| failure("event preparation document is borrowed"))?;
            let state = bridge
                .state
                .try_borrow()
                .map_err(|_| failure("event preparation binding is borrowed"))?;
            let epoch = state.epoch()?;
            if state.event_receipt.is_some()
                || !state.matches(nav.document(), &self.document, &epoch, true)
                || !state.binding.role_current(&self.role)
            {
                self.phase.cancel_unentered();
                return Ok(false);
            }
            let credential =
                std::str::from_utf8(&epoch).map_err(|_| failure("event epoch is not UTF-8"))?;
            let receipt = PendingOriginalEvent::begin_windows(
                nav.document(),
                self.delivery(),
                self.document.clone(),
                credential.to_owned(),
                self.role.clone(),
            )
            .map_err(failure)?;
            (epoch, receipt)
        };
        let charge = self
            .storage
            .take()
            .ok_or_else(|| failure("event lost its original DATA storage"))?;
        match PreparedData::prepare(
            &HostRendererMessage::Event {
                delivery: self.delivery,
                channel: &self.channel,
                payload: &self.payload,
            },
            std::str::from_utf8(&epoch).map_err(|_| failure("event epoch is not UTF-8"))?,
            self.document.clone(),
            self.role.clone(),
            charge,
        ) {
            Ok(prepared) => {
                self.prepared = Some(prepared);
                self.receipt = Some(receipt);
                self.epoch = Some(epoch);
            }
            Err(error) => {
                self.storage = Some(error.charge);
                return Err(failure(error.detail));
            }
        }
        Ok(true)
    }

    pub(in crate::webview2::original_bridge) fn drive(
        &mut self,
        bridge: &OriginalBridge,
    ) -> Result<(), WvError> {
        if self.phase != PostPhase::Prepared {
            return Ok(());
        }
        if bridge.retired.get()
            || bridge.faulted.get()
            || !self.document.is_current()
            || !self.role.is_live()
        {
            self.phase.cancel_unentered();
            if let Some(prepared) = &mut self.prepared {
                prepared.cancel_unentered();
            }
            return Ok(());
        }
        if self.prepared.is_none() && !self.prepare_on_ui(bridge)? {
            return Ok(());
        }
        let prepared = self
            .prepared
            .as_mut()
            .ok_or_else(|| failure("prepared native DATA disappeared"))?;
        let receipt = &mut self.receipt;
        let role = &self.role;
        let document = &self.document;
        let epoch = self
            .epoch
            .as_ref()
            .ok_or_else(|| failure("prepared native DATA lost its epoch"))?;
        let result = prepared.post_with_entry(&bridge.resource, &mut |lease, supplied, owner| {
            let Ok(mut state) = bridge.state.try_borrow_mut() else {
                return false;
            };
            if bridge.retired.get()
                || bridge.faulted.get()
                || !document.same_binding(lease)
                || epoch != supplied
                || state.event_receipt.is_some()
                || receipt.is_none()
                || !state.matches(owner, lease, supplied, true)
                || !state.binding.role_current(role)
            {
                return false;
            }
            // Prepared before the fence. This move allocates nothing and makes
            // the same event's consumer correlation visible to a native reentry.
            state.event_receipt = receipt.take();
            true
        });
        match result {
            PostResult::Returned(result) => {
                let mut state = bridge
                    .state
                    .try_borrow_mut()
                    .map_err(|_| failure("event native return binding is borrowed"))?;
                if !state.event_receipt.as_mut().is_some_and(|receipt| {
                    receipt.observe_native_quiescence(self.delivery, &self.document, result.is_ok())
                }) {
                    return Err(failure("event native return lost its original receipt"));
                }
            }
            PostResult::NotAdmitted => {
                prepared.cancel_unentered();
            }
            PostResult::AlreadyReturned => {}
            PostResult::OutcomeUnknown => {
                bridge.fail("original event native return is unproved; DATA retained");
            }
        }
        self.phase = prepared.phase();
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Completion {
    Quiesced,
    Consumed,
    Retired,
}

impl OriginalBridge {
    pub(in crate::webview2) fn try_attach_outcome(
        &self,
        pending: &mut Option<RendererBridgeOutcome>,
    ) -> Result<bool, WvError> {
        if self.driving.get()
            || self.capturing.get()
            || self.installing.get()
            || self.callback_depth.get() != Some(0)
        {
            return Ok(false);
        }
        match pending.as_ref() {
            Some(RendererBridgeOutcome::Reply { .. } | RendererBridgeOutcome::Error { .. }) => {
                self.attach_numeric_outcome(pending)
            }
            Some(
                RendererBridgeOutcome::Preflight { .. } | RendererBridgeOutcome::SendResult { .. },
            ) => self.offer_call_outcome(pending),
            Some(RendererBridgeOutcome::RouteState { .. }) => {
                self.try_attach_route_outcome(pending)
            }
            Some(RendererBridgeOutcome::Event { .. }) => {
                if !self.current.is_empty() {
                    return Ok(false);
                }
                let state = self
                    .state
                    .try_borrow()
                    .map_err(|_| failure("event attachment binding is borrowed"))?;
                if state.pending_event.is_some() || state.event_receipt.is_some() {
                    return Err(failure(
                        "second Core DATA cannot replace the original event",
                    ));
                }
                drop(state);
                let mut event = NativeEvent::attach(pending, self.id, &self.source)?;
                if event.is_none() {
                    return Err(failure("event attachment lost its actual Core outcome"));
                }
                // Current is empty and this infallible move invokes no native
                // code. The DATA reservation follows the original body.
                if !self
                    .current
                    .attach(&mut event, |event| NativeOperation::Event(Some(event)))
                {
                    return Err(failure("event attachment lost its empty native position"));
                }
                self.wake();
                Ok(true)
            }
            Some(RendererBridgeOutcome::EventReleased {
                webview,
                navigation,
                request,
            }) => {
                if *webview != self.id {
                    return Err(failure("event release names another native view"));
                }
                let mut state = self
                    .state
                    .try_borrow_mut()
                    .map_err(|_| failure("event release binding is borrowed"))?;
                let super::super::state::State {
                    pending_event,
                    event_receipt,
                    ..
                } = &mut *state;
                let Some(event) = pending_event.as_mut() else {
                    return Err(failure("event release has no original retained DATA"));
                };
                if !event.observe_release(*navigation, *request, event_receipt.as_ref())? {
                    return Err(failure("event release does not match the original DATA"));
                }
                drop(state);
                drop(pending.take());
                self.flush_pending_event()?;
                Ok(true)
            }
            _ => Err(failure("native outcome has no attached original owner")),
        }
    }

    pub(in crate::webview2::original_bridge) fn observe_event_consumed(
        &self,
        credential: &str,
        delivery: u32,
        disposition: WvConsumerDisposition,
    ) -> Result<(), WvError> {
        // Capture already checked the actual callback Source. The retained
        // original credential/correlation is cleanup-only, including after
        // that role stops; no successor or new grant is consulted here.
        if let WvConsumerDisposition::Refused { code, message } = &disposition
            && code.capacity().saturating_add(message.capacity()) > 8192
        {
            return Err(failure(
                "consumer completion backing exceeds its prepaid DATA storage",
            ));
        }
        let mut state = self
            .state
            .try_borrow_mut()
            .map_err(|_| failure("consumer completion binding is borrowed"))?;
        let receipt = state
            .event_receipt
            .as_mut()
            .ok_or_else(|| failure("consumer completion has no admitted original event"))?;
        receipt
            .observe_consumed(delivery, credential, disposition)
            .map_err(failure)
    }

    fn next_event_completion(
        &self,
    ) -> Result<Option<(Completion, RendererBridgeRequest)>, WvError> {
        let mut state = self
            .state
            .try_borrow_mut()
            .map_err(|_| failure("event completion binding is borrowed"))?;
        let super::super::state::State {
            pending_event,
            event_receipt,
            ..
        } = &mut *state;
        let Some(event) = pending_event.as_mut() else {
            return Ok(None);
        };
        if event.released {
            return Ok(None);
        }
        if let Some(receipt) = event_receipt.as_ref() {
            let pending = if let Some(completed) = receipt.pending_quiescence() {
                Some((
                    Completion::Quiesced,
                    RendererBridgeOperation::EventQuiesced { completed },
                ))
            } else {
                receipt.pending_consumed().map(|disposition| {
                    (
                        Completion::Consumed,
                        RendererBridgeOperation::Consumed {
                            disposition: disposition.clone(),
                        },
                    )
                })
            };
            if let Some((completion, operation)) = pending {
                let mut request =
                    request_for_lease(receipt.lease().clone(), receipt.id(), operation, Vec::new());
                request.role_witness = receipt.original_role().cloned();
                return Ok(Some((completion, request)));
            }
        }
        let Some(mut request) = event.retirement_request(self.resource.original_post_close())
        else {
            return Ok(None);
        };
        request.role_witness = Some(event.role().clone());
        Ok(Some((Completion::Retired, request)))
    }

    pub(in crate::webview2::original_bridge) fn flush_pending_event(&self) -> Result<(), WvError> {
        // At most three independent original facts. Full preserves the pending
        // fact and body; only successful handoff changes its exact flag.
        for _ in 0..3 {
            let Some((completion, request)) = self.next_event_completion()? else {
                break;
            };
            match self.endpoint.requests.try_send(request) {
                Ok(()) => {
                    let mut state = self
                        .state
                        .try_borrow_mut()
                        .map_err(|_| failure("event handoff binding is borrowed"))?;
                    match completion {
                        Completion::Quiesced => state
                            .event_receipt
                            .as_mut()
                            .ok_or_else(|| failure("event handoff lost its original receipt"))?
                            .quiescence_handed_off()
                            .map_err(failure)?,
                        Completion::Consumed => state
                            .event_receipt
                            .as_mut()
                            .ok_or_else(|| failure("event handoff lost its original receipt"))?
                            .consumed_handed_off()
                            .map_err(failure)?,
                        Completion::Retired => state
                            .pending_event
                            .as_mut()
                            .ok_or_else(|| failure("event handoff lost its original body"))?
                            .retirement_handed_off()?,
                    }
                }
                Err(TrySendError::Full(_)) => break,
                Err(TrySendError::Disconnected(_)) => {
                    return Err(failure(
                        "event completion endpoint disconnected with DATA retained",
                    ));
                }
            }
        }
        let (event, receipt) = {
            let mut state = self
                .state
                .try_borrow_mut()
                .map_err(|_| failure("event disposal binding is borrowed"))?;
            if !state
                .pending_event
                .as_ref()
                .is_some_and(|event| event.can_dispose(self.resource.original_post_close()))
            {
                return Ok(());
            }
            (state.pending_event.take(), state.event_receipt.take())
        };
        // Every body/receipt is disposed before the same native DATA token
        // reports physical backing release to its canonical Core owner.
        drop(receipt);
        drop(event);
        self.wake();
        Ok(())
    }
}
