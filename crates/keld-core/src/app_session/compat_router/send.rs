//! Renderer-to-main delivery uses the same immutable Guard, Registry, session
//! writer and physical ledger. A preflight is observation, never a saved permit.

use super::CompatSession;
use super::data::{
    DataStorage, PreflightAdmission, RECORD_BYTES, RendererDelivery, RendererEventProgress,
};
use crate::app_session::primary_writer::{RetainedWrite, WriterRefusal, admit_locked};
use crate::app_session::{
    CallError, CorrelationId, FrameKind, HostAppError, PrimaryCallerContext, PrimaryRouterHandle,
    app_detail, app_ipc, with_primary_caller_locked,
};
use keld_guard::{Principal, RendererChannelQuery};
use keld_ipc::compat_control::{self, CompatControlEventValue, ConsumerDisposition};
use keld_ipc::guard_dispatch::typed::dispatch_privileged;
use keld_wv::renderer_bridge::{
    RendererBridgeOperation, RendererBridgeOutcome, RendererBridgeRequest,
};
use keld_wv::renderer_contract::CheckedNativeDocumentLease;
use keld_wv::wv_link::{WvDispatchCertainty, WvTerminalDisposition};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn ledger_error() -> HostAppError {
    app_detail(
        "renderer Send",
        "original compatibility ledger lock poisoned",
    )
}

fn checked_preflight_document<'a>(
    request: &'a RendererBridgeRequest,
    topic: &str,
) -> Result<&'a CheckedNativeDocumentLease, HostAppError> {
    let Some(document) = request.document_lease() else {
        return Err(app_detail(
            "renderer preflight",
            "checked native document is absent",
        ));
    };
    if request.request() == 0
        || request.webview() != document.stamp().view()
        || request.navigation() != u64::from(document.stamp().observed_generation())
        || topic.len() > compat_control::COMPAT_TOPIC_BYTES
    {
        return Err(app_detail(
            "renderer preflight",
            "invalid original call identity",
        ));
    }
    Ok(document)
}

fn claim_renderer_data(
    compat: &CompatSession,
    request: &RendererBridgeRequest,
    topic: &str,
    original_call: u32,
) -> Result<PrimaryCallerContext, HostAppError> {
    let input_bytes = request
        .retained_storage_bytes()
        .ok_or_else(|| app_detail("renderer Send", "physical native input accounting overflow"))?;
    let caller = {
        let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
        if ledger.renderer_data.is_some() {
            return Err(app_detail(
                "renderer Send",
                "native sent a second simultaneous DATA record",
            ));
        }
        let matches = ledger.preflight.as_ref().is_some_and(|preflight| {
            preflight.original_call == original_call
                && preflight.topic == topic
                && request.request() != 0
                && request
                    .document_lease()
                    .is_some_and(|lease| preflight.document.same_binding(lease))
                && request
                    .role_witness()
                    .is_some_and(|role| preflight.role.same_role(role))
                && request.webview() == preflight.document.stamp().view()
                && request.navigation()
                    == u64::from(preflight.document.stamp().observed_generation())
        });
        if !matches {
            return Err(app_detail(
                "renderer Send",
                "Send lacks its exact native original preflight",
            ));
        }
        let preflight = ledger.preflight.take().ok_or_else(ledger_error)?;
        let storage = DataStorage::new(
            RECORD_BYTES
                + input_bytes
                + std::mem::size_of::<RendererDelivery>()
                + 2 * (compat_control::COMPAT_ERROR_CODE_BYTES
                    + compat_control::COMPAT_ERROR_MESSAGE_BYTES),
        )
        .ok_or_else(|| app_detail("renderer Send", "native input exceeds the DATA account"))?;
        let caller = preflight.caller.clone();
        ledger.renderer_data = Some(RendererDelivery {
            window: preflight.window,
            caller: preflight.caller,
            document: preflight.document,
            role: preflight.role,
            message: request.request(),
            storage,
            input_released: false,
            event_write: None,
            event_progress: RendererEventProgress::default(),
            send_result_offered: false,
            consumer: None,
            refused: None,
            control: Some(preflight.control),
        });
        caller
    };
    Ok(caller)
}

fn prepare_renderer_event<'a>(
    compat: &CompatSession,
    request: &'a RendererBridgeRequest,
    topic: &'a str,
) -> Result<(u32, CompatControlEventValue<&'a str, &'a [u8]>), HostAppError> {
    let (Some(url), Some(origin)) = (request.url(), request.origin()) else {
        return Err(app_detail(
            "renderer Send",
            "same-callback qualified native facts are absent",
        ));
    };
    let navigation = u32::try_from(request.navigation()).map_err(|_| {
        app_detail(
            "renderer Send",
            "native navigation exceeds its checked identity",
        )
    })?;
    let event = CompatControlEventValue::RendererMessage {
        webview: request.webview().0,
        navigation,
        message: request.request(),
        url,
        origin,
        topic,
        payload: request.payload(),
    };
    compat_control::validate_event(&event).map_err(|e| app_ipc("renderer event bounds", &e))?;
    let encoded =
        keld_ipc::codec::encoded_len(&event).map_err(|e| app_ipc("renderer event account", &e))?;
    {
        let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
        let record = ledger.renderer_data.as_mut().ok_or_else(ledger_error)?;
        if !record.storage.extend(encoded, encoded) {
            return Err(app_detail(
                "renderer Send",
                "encoded original EVENT exceeds DATA storage",
            ));
        }
    }
    Ok((navigation, event))
}

impl PrimaryRouterHandle {
    pub(super) fn native_request_caller(
        &self,
        request: &RendererBridgeRequest,
    ) -> Result<Option<PrimaryCallerContext>, HostAppError> {
        let Some(role) = request.role_witness() else {
            return Ok(None);
        };
        Ok(self
            .current
            .lock()
            .map_err(|_| ledger_error())?
            .as_ref()
            .filter(|active| active.identity.is_primary() && role.matches(&active.reader_stop))
            .map(|active| PrimaryCallerContext {
                identity: active.identity,
                attempt: active.attempt,
                reader_stop: Arc::clone(&active.reader_stop),
            }))
    }

    pub(in crate::app_session) fn preflight_renderer_send(
        &self,
        request: &RendererBridgeRequest,
        topic: &str,
    ) -> Result<(), HostAppError> {
        let Some(caller) = self.native_request_caller(request)? else {
            return Ok(());
        };
        let document = checked_preflight_document(request, topic)?;
        let compat = self.renderer_compat_session()?.ok_or_else(ledger_error)?;
        let outcomes = compat.renderer_outcomes().ok_or_else(ledger_error)?;
        let policy = self
            .fs
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
            .ok_or_else(ledger_error)?;
        // The original five-second preflight clock is never renewed by capacity.
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let epoch = compat.native_capacity_epoch();
            let mut retained = false;
            let mut eligible = false;
            with_primary_caller_locked(&self.current, &self.shutdown, &caller, |_| {
                let Some(windows) = self.windows.as_ref() else {
                    return Ok(());
                };
                let windows = windows.lock().map_err(|_| ledger_error())?;
                let Some(route) = windows.native_delivery_route(&caller, request.webview()) else {
                    return Ok(());
                };
                if !route.document.same_binding(document)
                    || route.source.verified_manifest_sha256() != policy.verified.verified_sha256()
                {
                    return Ok(());
                }
                eligible = true;
                retained = outcomes.retain_route(|| {
                    // The output token remains with native through its actual
                    // result disposal, independent from retained preflight metadata.
                    let output = compat.reserve_native_control(
                        route.window,
                        1,
                        RECORD_BYTES + 2 * std::mem::size_of::<RendererBridgeOutcome>(),
                    )?;
                    let allowed = dispatch_privileged(
                        policy.verified.manifest(),
                        Principal::Webview {
                            id: request.webview().0,
                            generation: document.stamp().observed_generation(),
                        },
                        RendererChannelQuery {
                            channel: topic,
                            current_window: policy
                                .verified
                                .manifest()
                                .window_channel_grants(route.source.window_key()),
                        },
                        |_| (),
                    )
                    .is_ok();
                    let metadata = allowed
                        .then(|| {
                            compat.reserve_native_control(
                                route.window,
                                1,
                                RECORD_BYTES
                                    + std::mem::size_of::<PreflightAdmission>()
                                    + topic.len(),
                            )
                        })
                        .flatten();
                    let mut ledger = compat.ledger.lock().ok()?;
                    let accepted = allowed
                        && metadata.is_some()
                        && ledger.preflight.is_none()
                        && ledger.renderer_data.is_none()
                        && document.is_current();
                    if accepted {
                        let role = request.role_witness()?.clone();
                        ledger.preflight = Some(PreflightAdmission {
                            window: route.window,
                            caller: caller.clone(),
                            document: document.clone(),
                            role,
                            original_call: request.request(),
                            topic: topic.to_owned(),
                            control: metadata?,
                        });
                    }
                    Some(RendererBridgeOutcome::Preflight {
                        webview: request.webview(),
                        navigation: request.navigation(),
                        request: request.request(),
                        accepted,
                        control: Some(output),
                    })
                })?;
                Ok(())
            })?;
            if retained {
                return outcomes.flush();
            }
            if !eligible {
                return Ok(());
            }
            compat.wait_native_capacity(epoch, deadline)?;
        }
    }

    pub(in crate::app_session) fn abort_renderer_preflight(
        &self,
        request: &RendererBridgeRequest,
    ) -> Result<(), HostAppError> {
        let Some(compat) = self.renderer_compat_session()? else {
            return Ok(());
        };
        let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
        if ledger.preflight.as_ref().is_some_and(|preflight| {
            preflight.original_call == request.request()
                && request
                    .document_lease()
                    .is_some_and(|lease| preflight.document.same_binding(lease))
                && request
                    .role_witness()
                    .is_some_and(|role| preflight.role.same_role(role))
        }) {
            ledger.preflight = None;
        }
        Ok(())
    }

    pub(in crate::app_session) fn send_renderer_data(
        &self,
        request: &RendererBridgeRequest,
        topic: &str,
        original_call: u32,
    ) -> Result<(), HostAppError> {
        let compat = self.renderer_compat_session()?.ok_or_else(ledger_error)?;
        let policy = self
            .fs
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
            .ok_or_else(ledger_error)?;
        let caller = claim_renderer_data(&compat, request, topic, original_call)?;
        let (navigation, event) = prepare_renderer_event(&compat, request, topic)?;
        let deadline = Instant::now() + keld_ipc::APP_LINK_IO_DEADLINE;
        let reservation = match self.primary_writer_owner()?.try_reserve_value(deadline) {
            Ok(value) => value,
            Err(WriterRefusal::Full) => {
                let error = CallError::admission_capacity();
                return Self::refuse_renderer_send(&compat, request, error);
            }
            Err(error) => return Err(error.into_host_error("renderer EVENT reservation")),
        };
        let Some(target) = self.primary_writer_target(&caller)? else {
            return Self::retire_renderer_send(&compat, request);
        };
        let frame = reservation.encode_value(
            target,
            FrameKind::Event,
            keld_ipc::channel_table::COMPAT_CONTROL.id(),
            CorrelationId(0),
            &event,
            compat_control::COMPAT_DATA_FRAME_BYTES,
        )?;
        let mut frame = Some(frame);
        let mut admitted = false;
        let mut denied = None;
        with_primary_caller_locked(&self.current, &self.shutdown, &caller, |current| {
            let Some(windows) = self.windows.as_ref() else {
                return Ok(());
            };
            let windows = windows.lock().map_err(|_| ledger_error())?;
            let Some(route) = windows.native_delivery_route(&caller, request.webview()) else {
                return Ok(());
            };
            if !request
                .document_lease()
                .is_some_and(|lease| route.document.same_binding(lease))
                || route.source.verified_manifest_sha256() != policy.verified.verified_sha256()
            {
                return Ok(());
            }
            let guarded = dispatch_privileged(
                policy.verified.manifest(),
                Principal::Webview {
                    id: request.webview().0,
                    generation: navigation,
                },
                RendererChannelQuery {
                    channel: topic,
                    current_window: policy
                        .verified
                        .manifest()
                        .window_channel_grants(route.source.window_key()),
                },
                |_| {
                    if !route.document.is_current() {
                        return Ok(());
                    }
                    let active = current.as_ref().ok_or_else(ledger_error)?;
                    let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
                    let record = ledger
                        .renderer_data
                        .as_mut()
                        .filter(|record| record.matches_request(request))
                        .ok_or_else(ledger_error)?;
                    let receipt = admit_locked(active, frame.take().ok_or_else(ledger_error)?)?;
                    record.event_progress.admitted = true;
                    record.event_write = Some(RetainedWrite::new(receipt));
                    record
                        .event_write
                        .as_ref()
                        .ok_or_else(ledger_error)?
                        .register_completion_interest()
                        .map_err(|e| e.into_host_error("renderer EVENT interest"))?;
                    admitted = true;
                    Ok(())
                },
            );
            match guarded {
                Ok(result) => result,
                Err(reason) => {
                    denied = Some(CallError::from(&reason));
                    Ok(())
                }
            }
        })?;
        if admitted {
            return Ok(());
        }
        if let Some(error) = denied {
            Self::refuse_renderer_send(&compat, request, error)
        } else {
            Self::retire_renderer_send(&compat, request)
        }
    }

    fn refuse_renderer_send(
        compat: &CompatSession,
        request: &RendererBridgeRequest,
        error: CallError,
    ) -> Result<(), HostAppError> {
        let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
        let record = ledger
            .renderer_data
            .as_mut()
            .filter(|record| record.matches_request(request))
            .ok_or_else(ledger_error)?;
        let error = if error.code.len() <= compat_control::COMPAT_ERROR_CODE_BYTES
            && error.message.len() <= compat_control::COMPAT_ERROR_MESSAGE_BYTES
        {
            error
        } else {
            CallError {
                code: String::from("KELD-WV-011"),
                message: String::from("renderer channel was refused by the immutable Host policy"),
            }
        };
        // A concurrent exact native close may already have selected the
        // first logical terminal. Keep its native retirement disposition.
        record.select_refusal_once(WvTerminalDisposition::Refused {
            code: error.code,
            message: error.message,
        });
        Ok(())
    }

    fn retire_renderer_send(
        compat: &CompatSession,
        request: &RendererBridgeRequest,
    ) -> Result<(), HostAppError> {
        let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
        let record = ledger
            .renderer_data
            .as_mut()
            .filter(|record| record.matches_request(request))
            .ok_or_else(ledger_error)?;
        record.select_refusal_once(WvTerminalDisposition::RouteRetired {
            certainty: WvDispatchCertainty::NotDispatched,
        });
        Ok(())
    }

    pub(in crate::app_session) fn release_renderer_input(
        &self,
        input: &mut Option<RendererBridgeRequest>,
    ) -> Result<(), HostAppError> {
        let original = input.take();
        let Some(request) = original else {
            return Ok(());
        };
        let compat = self.renderer_compat_session()?;
        let receipt = if matches!(request.operation(), RendererBridgeOperation::Send { .. }) {
            Some((
                request.request(),
                request.document_lease().cloned(),
                request.role_witness().cloned(),
            ))
        } else {
            None
        };
        drop(request); // all actual payload/channel/native metadata/token backing drops first
        if let (Some(compat), Some((message, Some(document), Some(role)))) = (compat, receipt) {
            let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
            if let Some(record) = ledger.renderer_data.as_mut().filter(|record| {
                record.message == message
                    && record.document.same_binding(&document)
                    && record.role.same_role(&role)
            }) {
                record.input_released = true;
            }
        }
        Ok(())
    }

    pub(in crate::app_session) fn consume_renderer_data(
        &self,
        caller: &PrimaryCallerContext,
        webview: u32,
        navigation: u32,
        message: u32,
        disposition: ConsumerDisposition,
    ) -> Result<(), HostAppError> {
        let Some(compat) = self.renderer_compat_session()? else {
            return Ok(());
        };
        with_primary_caller_locked(&self.current, &self.shutdown, caller, |_| {
            let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
            let Some(record) = ledger.renderer_data.as_mut().filter(|record| {
                record.message == message
                    && record.document.stamp().view().0 == webview
                    && record.document.stamp().observed_generation() == navigation
                    && record.caller.identity == caller.identity
                    && record.caller.attempt == caller.attempt
                    && Arc::ptr_eq(&record.caller.reader_stop, &caller.reader_stop)
            }) else {
                return Ok(());
            };
            // A native close can select RouteRetired before the real
            // ReleaseConsumed reaches this authenticated reader. Retain its
            // exact paid consumer once even after logical retirement, or
            // the admitted EVENT's physical DATA slot can never reclaim.
            // An unadmitted EVENT owes no fabricated consumer receipt.
            record.record_actual_consumer(disposition);
            Ok(())
        })?;
        self.service_renderer_send()
    }

    pub(in crate::app_session) fn service_renderer_send(&self) -> Result<(), HostAppError> {
        let Some(compat) = self.renderer_compat_session()? else {
            return Ok(());
        };
        let failure = {
            let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
            let Some(record) = ledger.renderer_data.as_mut() else {
                return Ok(());
            };
            if let Some(write) = record.event_write.as_mut() {
                write
                    .settle()
                    .map_err(|e| e.into_host_error("renderer EVENT completion"))?;
            }
            match RetainedWrite::take_completed(&mut record.event_write) {
                Some(None) => {
                    record.event_progress.written = true;
                    None
                }
                Some(Some(failure)) => {
                    // An early consumer is not proof the physical EVENT
                    // reached its peer. Select this real write failure even
                    // after consumer arrival, without overriding an already
                    // chosen refusal/result or hiding the writer fault.
                    record.select_failed_writer_retirement();
                    Some(failure)
                }
                None => None,
            }
        };
        if let Some(failure) = failure {
            self.report_primary_write_failure(failure)?;
        }
        {
            let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
            if let Some(record) = ledger.renderer_data.as_mut()
                && record
                    .caller
                    .reader_stop
                    .load(std::sync::atomic::Ordering::Acquire)
            {
                let certainty = if record.event_progress.admitted {
                    WvDispatchCertainty::OutcomeUnknown
                } else {
                    WvDispatchCertainty::NotDispatched
                };
                record.select_refusal_once(WvTerminalDisposition::RouteRetired { certainty });
            }
        }
        let Some(outcomes) = compat.renderer_outcomes() else {
            return Ok(());
        };
        outcomes.retain_route(|| {
            let mut ledger = compat.ledger.lock().ok()?;
            let record = ledger.renderer_data.as_mut()?;
            if !record.completion_ready() {
                return None;
            }
            // Logical retirement may finish the native Send while the original
            // peer still owes physical DATA release. Keep the SAME DATA slot.
            let disposition = record.refused.take().or_else(|| {
                record.consumer.as_ref().map(|consumer| match consumer {
                    ConsumerDisposition::Consumed => WvTerminalDisposition::Consumed,
                    ConsumerDisposition::NoListener => WvTerminalDisposition::NoListener,
                    ConsumerDisposition::Refused { error } => WvTerminalDisposition::Refused {
                        code: error.code.clone(),
                        message: error.message.clone(),
                    },
                })
            })?;
            record.send_result_offered = true;
            Some(RendererBridgeOutcome::SendResult {
                webview: record.document.stamp().view(),
                navigation: u64::from(record.document.stamp().observed_generation()),
                request: record.message,
                disposition,
                control: record.control.take(),
            })
        })?;
        {
            let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
            if ledger
                .renderer_data
                .as_ref()
                .is_some_and(RendererDelivery::reclaimable)
            {
                ledger.renderer_data = None;
            }
        }
        outcomes.flush()
    }
}

impl PrimaryRouterHandle {
    pub(in crate::app_session) fn observe_renderer_document_retired(
        &self,
        request: &RendererBridgeRequest,
    ) -> Result<(), HostAppError> {
        let Some(caller) = self.native_request_caller(request)? else {
            return Ok(());
        };
        let Some(document) = request.document_lease() else {
            return Err(ledger_error());
        };
        if request.webview() != document.stamp().view()
            || request.navigation() != u64::from(document.stamp().observed_generation())
            || request.channel() != 0
            || !request.payload().is_empty()
        {
            return Err(app_detail(
                "renderer retirement",
                "invalid native retirement identity",
            ));
        }
        if let Some(compat) = self.renderer_compat_session()? {
            let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
            if ledger.preflight.as_ref().is_some_and(|preflight| {
                preflight.document.same_binding(document)
                    && request
                        .role_witness()
                        .is_some_and(|role| preflight.role.same_role(role))
            }) {
                ledger.preflight = None;
            }
        }
        self.submit_primary_control(
            &caller,
            crate::app_session::primary_writer::ControlMessage::CompatDocumentRetired {
                webview: request.webview().0,
                navigation: document.stamp().observed_generation(),
            },
            Instant::now() + keld_ipc::APP_LINK_IO_DEADLINE,
            "compat document retirement",
        )
    }
}
