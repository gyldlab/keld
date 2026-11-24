//! Canonical compatibility CALL dispatch and exact native DATA settlement.
//! Prepare outside the Runtime cut, admit once inside it, and perform native
//! wakes/physical-write observation only after every source guard is released.

use super::CompatSession;
use super::data::{
    DataStorage, MainDelivery, RECORD_BYTES, Settlement, TerminalWriteDisposition, native_storage,
};
use crate::app_session::primary_writer::{
    ControlMessage, RetainedWrite, WriterRefusal, admit_locked,
};
use crate::app_session::window_registry::NativeDeliveryRoute;
use crate::app_session::{
    CallError, CorrelationId, FrameKind, HostAppError, PrimaryCallerContext, PrimaryRouterHandle,
    app_detail, app_ipc, with_primary_caller_locked,
};
use keld_guard::{Principal, RendererChannelQuery};
use keld_ipc::compat_control::{
    self, CompatControlRequest, CompatControlResponse, ConsumerDisposition, DispatchCertainty,
    TerminalDisposition,
};
use keld_ipc::guard_dispatch::typed::dispatch_privileged;
use keld_wv::WebviewId;
use keld_wv::renderer_bridge::{
    RendererBridgeOperation, RendererBridgeOutcome, RendererBridgeRequest, RendererRoleWitness,
};
use keld_wv::wv_link::{WvConsumerDisposition, WvDispatchCertainty};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

fn ledger_error() -> HostAppError {
    app_detail(
        "renderer DATA",
        "original compatibility ledger lock poisoned",
    )
}

fn retain_main_event(
    compat: &Arc<CompatSession>,
    caller: &PrimaryCallerContext,
    address: (u32, CorrelationId),
    route: &NativeDeliveryRoute,
    role: RendererRoleWitness,
    accounted: usize,
    value: &mut Option<(String, Vec<u8>)>,
) -> Option<RendererBridgeOutcome> {
    let (webview, correlation) = address;
    let mut ledger = compat.ledger.lock().ok()?;
    if ledger
        .main_data
        .as_ref()
        .is_some_and(MainDelivery::reclaimable)
    {
        ledger.main_data = None;
    }
    if ledger.main_data.is_some() {
        return None;
    }
    let storage = Arc::new(DataStorage::new(accounted)?);
    let (topic, payload) = value.take()?;
    let token = native_storage(compat, &storage);
    ledger.main_data = Some(MainDelivery {
        window: route.window,
        caller: caller.clone(),
        correlation,
        document: route.document.clone(),
        role: role.clone(),
        storage,
        settlement: Settlement::default(),
        terminal_write: None,
        terminal_disposition: TerminalWriteDisposition::Awaiting,
        release_offered: false,
        failure: None,
        failure_reported: false,
    });
    Some(RendererBridgeOutcome::Event {
        webview: WebviewId(webview),
        navigation: u64::from(route.document.stamp().observed_generation()),
        request: correlation.0,
        channel: topic,
        payload,
        document: route.document.clone(),
        role,
        storage: Some(token),
    })
}

fn main_delivery_storage_bytes(
    guard_topic_capacity: usize,
    topic_capacity: usize,
    payload_capacity: usize,
) -> usize {
    guard_topic_capacity
        + RECORD_BYTES
        + 2 * std::mem::size_of::<RendererBridgeOutcome>()
        + std::mem::size_of::<MainDelivery>()
        + std::mem::size_of::<DataStorage>()
        + 4 * std::mem::size_of::<usize>()
        + 2 * (compat_control::COMPAT_ERROR_CODE_BYTES + compat_control::COMPAT_ERROR_MESSAGE_BYTES)
        + topic_capacity
        + payload_capacity
}

fn consumer_disposition(
    disposition: &WvConsumerDisposition,
) -> Result<ConsumerDisposition, HostAppError> {
    Ok(match disposition {
        WvConsumerDisposition::Consumed => ConsumerDisposition::Consumed,
        WvConsumerDisposition::NoListener => ConsumerDisposition::NoListener,
        WvConsumerDisposition::Refused { code, message } => {
            if code.len() > compat_control::COMPAT_ERROR_CODE_BYTES
                || message.len() > compat_control::COMPAT_ERROR_MESSAGE_BYTES
            {
                return Err(app_detail(
                    "renderer receipt",
                    "native diagnostic exceeds its bound",
                ));
            }
            ConsumerDisposition::Refused {
                error: CallError {
                    code: code.clone(),
                    message: message.clone(),
                },
            }
        }
    })
}

impl PrimaryRouterHandle {
    /// The sole authenticated reader already performed shared header admission.
    /// The one canonical bounded decoder classifies DATA versus release CONTROL.
    pub(in crate::app_session) fn dispatch_compat(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        payload: Vec<u8>,
    ) -> Result<(), HostAppError> {
        let request = compat_control::decode_request(&payload)
            .map_err(|error| app_ipc("compat request", &error))?;
        drop(payload);
        match request {
            CompatControlRequest::DeliverToCurrentMain {
                webview,
                topic,
                payload,
            } => self.dispatch_main_delivery(caller, correlation, webview, None, topic, payload),
            CompatControlRequest::DeliverToOriginalDocument {
                webview,
                navigation,
                topic,
                payload,
            } => self.dispatch_main_delivery(
                caller,
                correlation,
                webview,
                Some(navigation),
                topic,
                payload,
            ),
            CompatControlRequest::ReleaseConsumed {
                webview,
                navigation,
                message,
                disposition,
            } => {
                self.consume_renderer_data(caller, webview, navigation, message, disposition)?;
                self.submit_primary_control(
                    caller,
                    ControlMessage::CompatReleased { correlation },
                    Instant::now() + keld_ipc::APP_LINK_IO_DEADLINE,
                    "compat release reply",
                )
            }
        }
    }

    fn dispatch_main_delivery(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        webview: u32,
        navigation: Option<u32>,
        topic: String,
        payload: Vec<u8>,
    ) -> Result<(), HostAppError> {
        let compat = self.renderer_compat_session()?.ok_or_else(|| {
            app_detail(
                "compat delivery",
                "original compatibility owner is unavailable",
            )
        })?;
        let outcomes = compat.renderer_outcomes().ok_or_else(|| {
            app_detail(
                "compat delivery",
                "original native outcome owner is unavailable",
            )
        })?;
        let policy = self
            .fs
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
            .ok_or_else(|| {
                app_detail(
                    "compat delivery",
                    "verified immutable session policy is unavailable",
                )
            })?;
        // Every simultaneously retained DTO capacity, token and metadata record
        // is charged before native representations are allocated.
        let guard_topic = topic.clone();
        let accounted = main_delivery_storage_bytes(
            guard_topic.capacity(),
            topic.capacity(),
            payload.capacity(),
        );
        let mut value = Some((topic, payload));
        let mut admitted = false;
        let mut capacity = false;
        let mut denied = None;
        with_primary_caller_locked(&self.current, &self.shutdown, caller, |_| {
            let Some(windows) = self.windows.as_ref() else {
                return Ok(());
            };
            let windows = windows
                .lock()
                .map_err(|_| app_detail("compat delivery", "Window Registry lock poisoned"))?;
            let Some(route) = windows.native_delivery_route(caller, WebviewId(webview)) else {
                return Ok(());
            };
            if navigation
                .is_some_and(|requested| requested != route.document.stamp().observed_generation())
                || route.source.verified_manifest_sha256() != policy.verified.verified_sha256()
            {
                return Ok(());
            }
            let scope = self.renderer_role_scope(caller).ok_or_else(|| {
                app_detail("compat delivery", "original Runtime owner is unavailable")
            })?;
            let (role, _) = scope.for_route(route.window, route.document.clone(), false);
            let query = RendererChannelQuery {
                channel: &guard_topic,
                current_window: policy
                    .verified
                    .manifest()
                    .window_channel_grants(route.source.window_key()),
            };
            let guarded = dispatch_privileged(
                policy.verified.manifest(),
                Principal::Webview {
                    id: webview,
                    generation: route.document.stamp().observed_generation(),
                },
                query,
                |_| {
                    // Final source/role/registration/current-document cut is
                    // still held. Enqueue commits custody only; flush is outside.
                    if !route.document.is_current() {
                        return Ok(false);
                    }
                    outcomes.retain_data(|| {
                        retain_main_event(
                            &compat,
                            caller,
                            (webview, correlation),
                            &route,
                            role,
                            accounted,
                            &mut value,
                        )
                    })
                },
            );
            match guarded {
                Ok(result) => {
                    admitted = result?;
                    capacity = !admitted && route.document.is_current();
                }
                Err(reason) => denied = Some(CallError::from(&reason)),
            }
            Ok(())
        })?;
        drop(value); // rejected canonical DTO backing is disposed before reply
        if admitted {
            return outcomes.flush();
        }
        self.finish_main_delivery(caller, correlation, denied, capacity)
    }

    fn finish_main_delivery(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        denied: Option<CallError>,
        capacity: bool,
    ) -> Result<(), HostAppError> {
        if let Some(error) = denied {
            return self.reply_compat_error(caller, correlation, &error);
        }
        if capacity {
            return self.submit_primary_control(
                caller,
                ControlMessage::Capacity {
                    channel: keld_ipc::channel_table::COMPAT_CONTROL.id(),
                    correlation,
                },
                Instant::now() + keld_ipc::APP_LINK_IO_DEADLINE,
                "compat DATA capacity",
            );
        }
        self.reply_compat(
            caller,
            correlation,
            &CompatControlResponse::Deliver {
                disposition: TerminalDisposition::Stale,
            },
        )
    }

    fn reply_compat(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        response: &CompatControlResponse,
    ) -> Result<(), HostAppError> {
        compat_control::validate_response(response).map_err(|e| app_ipc("compat reply", &e))?;
        let deadline = Instant::now() + keld_ipc::APP_LINK_IO_DEADLINE;
        let Some(target) = self.primary_writer_target(caller)? else {
            return Ok(());
        };
        let reservation = self.reserve_primary_value(caller, deadline, "compat reply value")?;
        let frame = reservation.encode_value(
            Arc::clone(&target),
            FrameKind::Reply,
            keld_ipc::channel_table::COMPAT_CONTROL.id(),
            correlation,
            response,
            compat_control::COMPAT_CONTROL_FRAME_BYTES,
        )?;
        if let Some(receipt) = self.admit_primary_frame(caller, frame)? {
            self.await_primary_write(&target, receipt, deadline, "compat reply")?;
        }
        Ok(())
    }

    fn reply_compat_error(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        error: &CallError,
    ) -> Result<(), HostAppError> {
        let deadline = Instant::now() + keld_ipc::APP_LINK_IO_DEADLINE;
        let Some(target) = self.primary_writer_target(caller)? else {
            return Ok(());
        };
        let reservation = self.reserve_primary_value(caller, deadline, "compat refusal value")?;
        let frame = reservation.encode_error_value(
            Arc::clone(&target),
            keld_ipc::channel_table::COMPAT_CONTROL.id(),
            correlation,
            error,
        )?;
        if let Some(receipt) = self.admit_primary_frame(caller, frame)? {
            self.await_primary_write(&target, receipt, deadline, "compat refusal")?;
        }
        Ok(())
    }

    /// Same-source custody remains with `RendererInput` until this operation has
    /// an explicit disposition. A fixed failure transfers losslessly into DATA.
    pub(in crate::app_session) fn dispatch_renderer_delivery(
        &self,
        input: &mut Option<RendererBridgeRequest>,
    ) -> Result<(), HostAppError> {
        let request = input
            .as_ref()
            .ok_or_else(|| app_detail("renderer DATA", "original request is unavailable"))?;
        match request.operation() {
            RendererBridgeOperation::Invoke => return self.dispatch_numeric_invoke(input),
            RendererBridgeOperation::Registered => {
                return self.observe_registered_renderer(request);
            }
            RendererBridgeOperation::Preflight { channel } => {
                return self.preflight_renderer_send(request, channel);
            }
            RendererBridgeOperation::Send {
                channel,
                original_call,
            } => {
                return self.send_renderer_data(request, channel, *original_call);
            }
            RendererBridgeOperation::PreflightAborted => {
                return self.abort_renderer_preflight(request);
            }
            RendererBridgeOperation::Retired => {
                return self.observe_renderer_document_retired(request);
            }
            _ => {}
        }
        let compat = self.renderer_compat_session()?.ok_or_else(|| {
            app_detail(
                "renderer DATA",
                "original compatibility owner is unavailable",
            )
        })?;
        let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
        let Some(record) = ledger.main_data.as_mut() else {
            return match request.operation() {
                RendererBridgeOperation::Consumed { .. }
                | RendererBridgeOperation::EventQuiesced { .. }
                | RendererBridgeOperation::EventRetired { .. } => Ok(()),
                _ => Err(app_detail(
                    "renderer DATA",
                    "request has no admitted original DATA record",
                )),
            };
        };
        let (Some(document), Some(role)) = (request.document_lease(), request.role_witness())
        else {
            return Err(app_detail(
                "renderer DATA",
                "native request lacks original provenance",
            ));
        };
        if !record.matches(
            request.webview(),
            request.navigation(),
            request.request(),
            document,
            role,
        ) {
            return Ok(()); // another role/document cannot complete this record
        }
        match request.operation() {
            RendererBridgeOperation::Consumed { disposition } => {
                let disposition = consumer_disposition(disposition)?;
                record.settlement.consumed(disposition);
            }
            RendererBridgeOperation::EventQuiesced { completed: true } => {
                record.settlement.native_finished();
            }
            RendererBridgeOperation::EventRetired { retirement } => {
                if retirement.delivery() != record.correlation.0
                    || !retirement.document().same_binding(&record.document)
                    || !retirement.role().same_role(&record.role)
                {
                    return Ok(());
                }
                record.settlement.retired(match retirement.certainty() {
                    WvDispatchCertainty::NotDispatched => DispatchCertainty::NotDispatched,
                    WvDispatchCertainty::OutcomeUnknown => DispatchCertainty::OutcomeUnknown,
                });
            }
            RendererBridgeOperation::EventQuiesced { completed: false } => {
                if record.failure.is_none() {
                    record.failure = RendererBridgeRequest::take_fixed_event_failure(input);
                }
                if record.failure.is_none() {
                    return Err(app_detail(
                        "renderer DATA",
                        "malformed fixed native failure",
                    ));
                }
                // Keep this worker receiving the exact eventual native retirement.
                // The canonical Core progress owner reports the failure once.
                return Ok(());
            }
            _ => {
                return Err(app_detail(
                    "renderer dispatch",
                    "renderer operation is not joined",
                ));
            }
        }
        Ok(())
    }

    pub(in crate::app_session) fn settle_renderer_primary_receipt(
        &self,
    ) -> Result<bool, WriterRefusal> {
        let compat = self
            .renderer_compat_session()
            .map_err(|_| WriterRefusal::Poisoned)?;
        let Some(compat) = compat else {
            return Ok(false);
        };
        let mut ledger = compat.ledger.lock().map_err(|_| WriterRefusal::Poisoned)?;
        let main = ledger
            .main_data
            .as_mut()
            .and_then(|record| record.terminal_write.as_mut())
            .map_or(Ok(false), RetainedWrite::settle)?;
        let renderer = ledger
            .renderer_data
            .as_mut()
            .and_then(|record| record.event_write.as_mut())
            .map_or(Ok(false), RetainedWrite::settle)?;
        Ok(main || renderer)
    }

    pub(in crate::app_session) fn service_renderer_data(&self) -> Result<(), HostAppError> {
        let Some(compat) = self.renderer_compat_session()? else {
            return Ok(());
        };
        let mut native_failure = false;
        let failure = {
            let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
            let Some(record) = ledger.main_data.as_mut() else {
                return Ok(());
            };
            if record.failure.is_some() && !record.failure_reported {
                record.failure_reported = true;
                native_failure = true;
            }
            if let Some(write) = record.terminal_write.as_mut() {
                write
                    .settle()
                    .map_err(|e| e.into_host_error("compat terminal observation"))?;
            }
            match RetainedWrite::take_completed(&mut record.terminal_write) {
                Some(None) => {
                    record.terminal_disposition = TerminalWriteDisposition::Written;
                    None
                }
                Some(Some(failure)) => Some(failure),
                None => None,
            }
        };
        if let Some(failure) = failure {
            self.report_primary_write_failure(failure)?;
        }
        self.offer_compat_terminal(&compat)?;
        let Some(outcomes) = compat.renderer_outcomes() else {
            return Ok(());
        };
        outcomes.retain_data(|| {
            let mut ledger = compat.ledger.lock().ok()?;
            let record = ledger.main_data.as_mut()?;
            if !record.terminal_disposition.finished() || record.release_offered {
                return None;
            }
            record.release_offered = true;
            Some(RendererBridgeOutcome::EventReleased {
                webview: record.document.stamp().view(),
                navigation: u64::from(record.document.stamp().observed_generation()),
                request: record.correlation.0,
            })
        })?;
        {
            let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
            if ledger
                .main_data
                .as_ref()
                .is_some_and(MainDelivery::reclaimable)
            {
                ledger.main_data = None;
            }
        }
        outcomes.flush()?;
        if native_failure {
            return Err(app_detail(
                "renderer DATA",
                "original native event failed; retained without replay",
            ));
        }
        Ok(())
    }

    fn offer_compat_terminal(&self, compat: &Arc<CompatSession>) -> Result<(), HostAppError> {
        let prepared = {
            let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
            let Some(record) = ledger.main_data.as_mut() else {
                return Ok(());
            };
            if record.terminal_disposition.finished()
                || record.terminal_write.is_some()
                || !record.settlement.ready()
            {
                return Ok(());
            }
            if record.caller.reader_stop.load(Ordering::Acquire) {
                // The original link cannot receive a terminal. Its physical
                // native record still needs EventReleased followed by disposal.
                record.terminal_disposition = TerminalWriteDisposition::OriginalLinkUnavailable;
                return Ok(());
            }
            let Some(disposition) = record.settlement.terminal() else {
                return Ok(());
            };
            (
                record.caller.clone(),
                record.correlation,
                CompatControlResponse::Deliver { disposition },
            )
        };
        let (caller, correlation, response) = prepared;
        compat_control::validate_response(&response).map_err(|e| app_ipc("compat terminal", &e))?;
        let deadline = Instant::now() + keld_ipc::APP_LINK_IO_DEADLINE;
        let writer = self.primary_writer_owner()?;
        let reservation = match writer.try_reserve_value(deadline) {
            Ok(reservation) => reservation,
            Err(WriterRefusal::Full) => {
                writer
                    .register_value_interest()
                    .map_err(|e| e.into_host_error("compat value interest"))?;
                return Ok(());
            }
            Err(error) => return Err(error.into_host_error("compat terminal reservation")),
        };
        let Some(target) = self.primary_writer_target(&caller)? else {
            return Ok(());
        };
        let frame = reservation.encode_value(
            target,
            FrameKind::Reply,
            keld_ipc::channel_table::COMPAT_CONTROL.id(),
            correlation,
            &response,
            compat_control::COMPAT_CONTROL_FRAME_BYTES,
        )?;
        let mut frame = Some(frame);
        with_primary_caller_locked(&self.current, &self.shutdown, &caller, |current| {
            let active = current.as_ref().ok_or_else(|| {
                app_detail("compat terminal", "validated original caller disappeared")
            })?;
            let mut ledger = compat.ledger.lock().map_err(|_| ledger_error())?;
            let Some(record) = ledger.main_data.as_mut().filter(|record| {
                record.correlation == correlation
                    && Arc::ptr_eq(&record.caller.reader_stop, &caller.reader_stop)
                    && record.terminal_write.is_none()
                    && !record.terminal_disposition.finished()
            }) else {
                return Ok(());
            };
            let receipt = admit_locked(
                active,
                frame.take().ok_or_else(|| {
                    app_detail("compat terminal", "prepared original frame disappeared")
                })?,
            )?;
            record.terminal_write = Some(RetainedWrite::new(receipt));
            record
                .terminal_write
                .as_ref()
                .ok_or_else(ledger_error)?
                .register_completion_interest()
                .map_err(|e| e.into_host_error("compat terminal interest"))?;
            Ok(())
        })
    }
}
