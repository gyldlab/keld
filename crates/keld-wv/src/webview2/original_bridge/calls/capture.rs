//! Move actual callback inputs into the existing original local call record.
use std::num::NonZeroU32;

use super::super::capture::CaptureCredit;
use super::{
    Arc, CallCharge, Cell, OriginalBridge, PENDING_CALLS, PendingCall, Rc, WvError, failure,
};
use crate::original_call::queue::storage::{StorageSignal, StorageToken};
use crate::original_call::request_for_lease;
use crate::renderer_bridge::{NativeMessageFacts, RendererBridgeOperation};
use crate::renderer_contract::CheckedNativeDocumentLease;
use crate::wv_link::AppPageCall;

/// The owned fields of one admitted original Send envelope; no second payload.
pub(in crate::webview2::original_bridge) struct OriginalSendInput {
    pub(in crate::webview2::original_bridge) credential: String,
    pub(in crate::webview2::original_bridge) message: NonZeroU32,
    pub(in crate::webview2::original_bridge) channel: String,
    pub(in crate::webview2::original_bridge) payload: Vec<u8>,
}

fn copied_topic(value: &str, credit: &CaptureCredit<'_>) -> Result<String, WvError> {
    credit.grow(value.len())?;
    let mut copy = String::new();
    copy.try_reserve_exact(value.len())
        .map_err(|_| failure("original literal topic allocation failed"))?;
    copy.push_str(value);
    if copy.capacity() > value.len() {
        return Err(failure("original topic exceeded its prepaid capacity"));
    }
    Ok(copy)
}

fn call_topic(call: &AppPageCall, credit: &CaptureCredit<'_>) -> Result<Option<String>, WvError> {
    Ok(match call.method.as_str() {
        "request" => Some(copied_topic("rendererReq", credit)?),
        "sendMessage" => Some(copied_topic(
            call.args
                .first()
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| failure("sendMessage requires its actual literal action"))?,
            credit,
        )?),
        "registerMsgListener" | "listenOnce" => None,
        _ => {
            return Err(failure(
                "original local method is outside the canonical registry",
            ));
        }
    })
}

impl OriginalBridge {
    pub(in crate::webview2::original_bridge) fn capture_app_call(
        &self,
        call: AppPageCall,
        document: CheckedNativeDocumentLease,
        facts: NativeMessageFacts,
        credit: &CaptureCredit<'_>,
    ) -> Result<(), WvError> {
        let topic = call_topic(&call, credit)?;
        let epoch: [u8; 32] = call
            .document
            .as_bytes()
            .try_into()
            .map_err(|_| failure("original local call has no fixed epoch"))?;
        let preflight_topic = topic
            .as_deref()
            .map(|topic| copied_topic(topic, credit))
            .transpose()?;
        let nav = self
            .navigation
            .try_borrow()
            .map_err(|_| failure("local call document owner borrowed"))?;
        let mut state = self
            .state
            .try_borrow_mut()
            .map_err(|_| failure("local call state borrowed"))?;
        if self.retired.get()
            || self.faulted.get()
            || !state.matches(nav.document(), &document, &epoch, true)
        {
            return Err(failure(
                "local call lacks its exact registered native document",
            ));
        }
        // AppRegistered can precede the paid route receipt. Retain this
        // same-document input under its actual load caller while it waits;
        // capture grants no preflight or original Function publication.
        // An existing stale route never falls back to a different caller.
        let role = match state.binding.route_role() {
            Some(role) => Some(role),
            None => nav.host_role(),
        }
        .filter(|role| role.is_live())
        .cloned()
        .ok_or_else(|| failure("local call lacks its original live role"))?;
        state.calls.select_document(&document);
        let calls = &mut state.calls;
        if calls.entries.capacity() != PENDING_CALLS
            || calls.entries.len() >= PENDING_CALLS
            || call.call <= calls.last_call
        {
            return Err(failure(
                "original local call replay or retained record limit",
            ));
        }
        // Both witnesses and charge allocation were included in CaptureCredit's
        // metadata prepayment, before any of these allocations.
        let preflight_storage = Arc::new(StorageSignal::new(Some(self.proxy.clone()), self.id));
        let send_storage = Arc::new(StorageSignal::new(Some(self.proxy.clone()), self.id));
        let preflight = if let Some(channel) = preflight_topic {
            let token = StorageToken::try_acquire(&preflight_storage)
                .ok_or_else(|| failure("new preflight storage is not exclusively owned"))?;
            let mut request = request_for_lease(
                document.clone(),
                call.call,
                RendererBridgeOperation::Preflight { channel },
                Vec::new(),
            );
            request.native_facts = Some(facts);
            request.role_witness = Some(role.clone());
            request.send_input = Some(token);
            Some(request)
        } else {
            drop(facts);
            None
        };
        let accepted = topic.is_none().then_some(true);
        let sequence = call.call;
        let charge = Rc::new(CallCharge {
            bytes: Cell::new(credit.retained_bytes()),
        });
        let entry = PendingCall {
            input: call,
            document,
            role,
            epoch,
            topic,
            preflight,
            abort: None,
            accepted,
            preflight_control: None,
            preflight_progress: super::PreflightProgress::default(),
            publication: super::PublicationProgress::default(),
            function: super::FunctionProgress::default(),
            send_progress: super::SendProgress::default(),
            cancelled: false,
            send: None,
            message: None,
            send_result: None,
            preflight_storage,
            send_storage,
            charge,
        };
        // The fixed queue cannot allocate. Only after its real buffers have an
        // owner does capture stop releasing this SAME record in finish().
        calls.entries.push(entry);
        calls.last_call = sequence;
        credit.retain_as_call();
        drop(state);
        drop(nav);
        self.wake();
        Ok(())
    }

    pub(in crate::webview2::original_bridge) fn capture_original_send(
        &self,
        input: OriginalSendInput,
        document: CheckedNativeDocumentLease,
        facts: NativeMessageFacts,
        credit: &CaptureCredit<'_>,
    ) -> Result<(), WvError> {
        let OriginalSendInput {
            credential,
            message,
            channel,
            payload,
        } = input;
        let epoch: [u8; 32] = credential
            .as_bytes()
            .try_into()
            .map_err(|_| failure("original Send has no fixed epoch"))?;
        let nav = self
            .navigation
            .try_borrow()
            .map_err(|_| failure("original Send document owner borrowed"))?;
        let mut state = self
            .state
            .try_borrow_mut()
            .map_err(|_| failure("original Send state borrowed"))?;
        if self.retired.get()
            || self.faulted.get()
            || !state.matches(nav.document(), &document, &epoch, true)
        {
            return Err(failure("original Send lacks its exact registered document"));
        }
        let current_role = state
            .binding
            .route_role()
            .filter(|role| role.is_live())
            .cloned()
            .ok_or_else(|| failure("original Send lacks its original live role"))?;
        state
            .binding
            .accept_message_sequence(message.get())
            .map_err(failure)?;
        let calls = &mut state.calls;
        let original_call = calls
            .active
            .ok_or_else(|| failure("original Send has no actually-entered Function"))?;
        let entry = calls
            .find_mut(&document, original_call)
            .ok_or_else(|| failure("original Send lost its same local call"))?;
        if !entry.publication.entered
            || entry.function.finished
            || entry.message.is_some()
            || entry.accepted != Some(true)
            || !entry.role.same_role(&current_role)
            || entry.topic.as_deref() != Some(channel.as_str())
        {
            return Err(failure(
                "original Send differs from its actual preflight and Function",
            ));
        }
        // Merge while no newly acquired StorageToken can be dropped on a
        // fallible path under the native state guard.
        credit.merge_into(&entry.charge)?;
        let token = StorageToken::try_acquire(&entry.send_storage)
            .ok_or_else(|| failure("original Send storage still has a physical owner"))?;
        let mut request = request_for_lease(
            document,
            message.get(),
            RendererBridgeOperation::Send {
                channel,
                original_call,
            },
            payload,
        );
        request.native_facts = Some(facts);
        request.role_witness = Some(entry.role.clone());
        request.send_input = Some(token);
        // The actual DTO stays under the same already-paid original record.
        entry.send = Some(request);
        entry.message = Some(message.get());
        drop(credential);
        drop(state);
        drop(nav);
        self.wake();
        Ok(())
    }

    pub(in crate::webview2::original_bridge) fn capture_call_finished(
        &self,
        document: &CheckedNativeDocumentLease,
        credential: &str,
        call: u32,
        released: bool,
    ) -> Result<(), WvError> {
        let epoch: &[u8; 32] = credential
            .as_bytes()
            .try_into()
            .map_err(|_| failure("original completion has no fixed epoch"))?;
        let nav = self
            .navigation
            .try_borrow()
            .map_err(|_| failure("original completion owner borrowed"))?;
        let mut state = self
            .state
            .try_borrow_mut()
            .map_err(|_| failure("original completion state borrowed"))?;
        if !state.matches(nav.document(), document, epoch, true) {
            return Err(failure(
                "original completion has a different native document",
            ));
        }
        let calls = &mut state.calls;
        let Some(entry) = calls.find_mut(document, call) else {
            // A duplicate bookkeeping release grants no credit or new identity.
            return Ok(());
        };
        if !entry.publication.entered {
            return Err(failure(
                "original completion precedes actual Function publication",
            ));
        }
        if released {
            entry.function.released = true;
        } else {
            entry.function.finished = true;
            if calls.active == Some(call) {
                calls.active = None;
            }
        }
        drop(state);
        drop(nav);
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        if !released {
            super::observe_finished_local_call_for_test(document, call);
        }
        self.wake();
        Ok(())
    }
}
