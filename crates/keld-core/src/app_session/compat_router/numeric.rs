//! One bounded Windows numeric Echo, tied to the original authenticated Runtime.
//! This is a private implementation candidate while GH-1184 authority is draft.

use super::CompatSession;
use crate::app_session::primary_writer::admit_locked;
use crate::app_session::{
    APP_LINK_IO_DEADLINE, CallError, CorrelationId, HostAppError, PrimaryCallerContext,
    PrimaryRouterHandle, app_detail, with_primary_caller_locked,
};
use keld_wv::renderer_bridge::{
    NativeNumericResultReservation, RendererBridgeOperation, RendererBridgeOutcome,
    RendererBridgeRequest,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::time::Instant;

pub(in crate::app_session) enum NumericTerminal {
    Reply(Vec<u8>),
    ApplicationError(CallError),
    Unavailable,
}

/// Bun controls API errors, but cannot mint Host WV errors or exceed the
/// original native result prepayment. The approved legacy WV-011 is
/// non-retryable even when the application may have received the CALL.
fn sanitize_application_error(error: CallError) -> (String, String) {
    if error.code.starts_with("KELD-WV-") || error.code.len() > 128 || error.message.len() > 2048 {
        (
            String::from("KELD-WV-011"),
            String::from("application Echo returned an invalid error code or size"),
        )
    } else {
        (error.code, error.message)
    }
}

pub(super) struct PendingNumericEcho {
    attempt: u32,
    reader_stop: Arc<AtomicBool>,
    correlation: CorrelationId,
    reply: SyncSender<NumericTerminal>,
}

impl PendingNumericEcho {
    fn matches(&self, caller: &PrimaryCallerContext, correlation: CorrelationId) -> bool {
        self.attempt == caller.attempt
            && Arc::ptr_eq(&self.reader_stop, &caller.reader_stop)
            && self.correlation == correlation
    }
}

impl PrimaryRouterHandle {
    pub(in crate::app_session) fn accept_numeric_reply(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        terminal: NumericTerminal,
    ) -> Result<(), HostAppError> {
        let Some(compat) = self.renderer_compat_session()? else {
            return Err(app_detail(
                "renderer Echo reply",
                "original session is absent",
            ));
        };
        let ledger = compat
            .ledger
            .lock()
            .map_err(|_| app_detail("renderer Echo reply", "pending call lock poisoned"))?;
        let Some(pending) = ledger.numeric.as_ref() else {
            return Ok(()); // A retired call has no effect on the replacement Runtime.
        };
        if !pending.matches(caller, correlation) {
            return Ok(()); // An old role/correlation cannot settle a new native call.
        }
        // Full and disconnected represent an already-settled terminal. Never
        // deliver it a second time and never replay the original CALL.
        let _ = pending.reply.try_send(terminal);
        Ok(())
    }

    fn publish_numeric_terminal(
        compat: &CompatSession,
        webview: keld_wv::WebviewId,
        navigation: u64,
        request: u32,
        storage: NativeNumericResultReservation,
        terminal: NumericTerminal,
    ) -> Result<(), HostAppError> {
        let outcome = match terminal {
            NumericTerminal::Reply(payload) if payload.len() <= storage.maximum_payload_len() => {
                RendererBridgeOutcome::Reply {
                    webview,
                    navigation,
                    request,
                    payload,
                    numeric_result: Some(storage),
                }
            }
            NumericTerminal::Reply(_) => RendererBridgeOutcome::Error {
                webview,
                navigation,
                request,
                code: String::from("KELD-WV-011"),
                detail: String::from("numeric reply exceeds the original bounded result"),
                control: None,
                numeric_result: Some(storage),
            },
            NumericTerminal::ApplicationError(error) => {
                let (code, detail) = sanitize_application_error(error);
                RendererBridgeOutcome::Error {
                    webview,
                    navigation,
                    request,
                    code,
                    detail,
                    control: None,
                    numeric_result: Some(storage),
                }
            }
            NumericTerminal::Unavailable => RendererBridgeOutcome::Error {
                webview,
                navigation,
                request,
                code: String::from("KELD-WV-011"),
                detail: String::from("authenticated application Echo was unavailable"),
                control: None,
                numeric_result: Some(storage),
            },
        };
        let outcomes = compat
            .renderer_outcomes()
            .ok_or_else(|| app_detail("renderer Echo result", "native outcome owner is absent"))?;
        let deadline = Instant::now() + APP_LINK_IO_DEADLINE;
        let mut retained = Some(outcome);
        loop {
            let epoch = compat.native_capacity_epoch();
            if outcomes.retain_route(|| retained.take())? {
                return outcomes.flush();
            }
            compat.wait_native_capacity(epoch, deadline)?;
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "One original numeric transaction keeps the same document, role, writer receipt, retirement and prepaid native terminal in a linear custody proof."
    )]
    pub(in crate::app_session) fn dispatch_numeric_invoke(
        &self,
        input: &mut Option<RendererBridgeRequest>,
    ) -> Result<(), HostAppError> {
        let request = input.as_ref().ok_or_else(|| {
            app_detail("renderer Echo call", "original native input is unavailable")
        })?;
        let document = request
            .document_lease()
            .ok_or_else(|| {
                app_detail(
                    "renderer Echo call",
                    "original checked native lease is absent",
                )
            })?
            .clone();
        let role = request
            .role_witness()
            .ok_or_else(|| app_detail("renderer Echo call", "original Runtime role is absent"))?
            .clone();
        let webview = request.webview();
        let navigation = request.navigation();
        let local_request = request.request();
        if !matches!(request.operation(), RendererBridgeOperation::Invoke)
            || request.channel() != keld_ipc::channel_table::ECHO.wire_id()
            || local_request == 0
            || webview != document.stamp().view()
            || navigation != u64::from(document.stamp().observed_generation())
            || request.url().is_none()
            || request.payload().len() > keld_wv::wv_link::MAX_RENDERER_PAYLOAD_LEN
        {
            return Err(app_detail(
                "renderer Echo call",
                "numeric channel, native source or document identity is invalid",
            ));
        }
        let storage = input
            .as_mut()
            .and_then(RendererBridgeRequest::take_numeric_result)
            .ok_or_else(|| {
                app_detail("renderer Echo call", "native result prepayment is absent")
            })?;
        if !storage.matches_request(webview, navigation, local_request, &document)
            || !storage.covers_storage(0)
        {
            return Err(app_detail(
                "renderer Echo call",
                "numeric prepayment differs from its original document",
            ));
        }
        let compat = self
            .renderer_compat_session()?
            .ok_or_else(|| app_detail("renderer Echo call", "compatibility session is absent"))?;
        let Some(caller) = self.native_request_caller(
            input
                .as_ref()
                .ok_or_else(|| app_detail("renderer Echo call", "input vanished"))?,
        )?
        else {
            return Self::publish_numeric_terminal(
                &compat,
                webview,
                navigation,
                local_request,
                storage,
                NumericTerminal::Unavailable,
            );
        };
        let policy = self
            .fs
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
            .ok_or_else(|| app_detail("renderer Echo call", "verified policy is absent"))?;
        let correlation = CorrelationId(
            compat
                .next_numeric_correlation
                .try_update(Ordering::AcqRel, Ordering::Acquire, |value| {
                    value.checked_add(1)
                })
                .map_err(|_| {
                    app_detail(
                        "renderer Echo call",
                        "original numeric correlation exhausted",
                    )
                })?,
        );
        let deadline = Instant::now() + APP_LINK_IO_DEADLINE;
        let Some(target) = self.primary_writer_target(&caller)? else {
            return Self::publish_numeric_terminal(
                &compat,
                webview,
                navigation,
                local_request,
                storage,
                NumericTerminal::Unavailable,
            );
        };
        let Ok(reservation) =
            self.reserve_primary_value(&caller, deadline, "renderer Echo call reservation")
        else {
            return Self::publish_numeric_terminal(
                &compat,
                webview,
                navigation,
                local_request,
                storage,
                NumericTerminal::Unavailable,
            );
        };
        let Ok(frame) = reservation.copy_numeric_echo(
            Arc::clone(&target),
            correlation,
            input
                .as_ref()
                .ok_or_else(|| app_detail("renderer Echo call", "input vanished"))?
                .payload(),
        ) else {
            return Self::publish_numeric_terminal(
                &compat,
                webview,
                navigation,
                local_request,
                storage,
                NumericTerminal::Unavailable,
            );
        };
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        let mut prepared = Some(frame);
        let mut receipt = None;
        with_primary_caller_locked(&self.current, &self.shutdown, &caller, |current| {
            let Some(windows) = self.windows.as_ref() else {
                return Ok(());
            };
            let windows = windows.lock().map_err(|_| {
                app_detail(
                    "renderer Echo call",
                    "original Window Registry lock poisoned",
                )
            })?;
            let Some(route) = windows.native_delivery_route(&caller, webview) else {
                return Ok(());
            };
            if !route.document.same_binding(&document)
                || !document.is_current()
                || !role.is_live()
                || route.source.verified_manifest_sha256() != policy.verified.verified_sha256()
            {
                return Ok(());
            }
            let active = current.as_ref().ok_or_else(|| {
                app_detail(
                    "renderer Echo call",
                    "current primary Runtime is unavailable",
                )
            })?;
            let mut ledger = compat
                .ledger
                .lock()
                .map_err(|_| app_detail("renderer Echo call", "numeric call ledger poisoned"))?;
            if ledger.numeric.is_some() {
                return Ok(()); // One original numeric application call at a time.
            }
            ledger.numeric = Some(PendingNumericEcho {
                attempt: caller.attempt,
                reader_stop: Arc::clone(&caller.reader_stop),
                correlation,
                reply: reply_tx.clone(),
            });
            match admit_locked(
                active,
                prepared.take().ok_or_else(|| {
                    app_detail("renderer Echo call", "prepared original frame vanished")
                })?,
            ) {
                Ok(admitted) => {
                    receipt = Some(admitted);
                    Ok(())
                }
                Err(error) => {
                    ledger.numeric.take();
                    Err(error)
                }
            }
        })?;
        let terminal = if let Some(receipt) = receipt {
            match self.await_primary_write(&target, receipt, deadline, "renderer Echo call") {
                Ok(()) => {
                    match reply_rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    {
                        Ok(reply) => reply,
                        Err(_) => NumericTerminal::Unavailable,
                    }
                }
                Err(_) => NumericTerminal::Unavailable,
            }
        } else {
            NumericTerminal::Unavailable
        };
        {
            let mut ledger = compat.ledger.lock().map_err(|_| {
                app_detail("renderer Echo call", "numeric retirement lock poisoned")
            })?;
            if ledger
                .numeric
                .as_ref()
                .is_some_and(|pending| pending.matches(&caller, correlation))
            {
                ledger.numeric.take();
            }
        }
        Self::publish_numeric_terminal(
            &compat,
            webview,
            navigation,
            local_request,
            storage,
            terminal,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_session::PrimaryLinkIdentity;

    #[test]
    fn bun_error_cannot_spoof_host_codes_or_exceed_native_result_prepaid_bounds() {
        let (code, message) = sanitize_application_error(CallError {
            code: String::from("KELD-API-001"),
            message: String::from("application handler threw"),
        });
        assert_eq!(code, "KELD-API-001");
        assert_eq!(message, "application handler threw");

        for blocked in ["KELD-WV-011", "KELD-WV-012", "KELD-WV-013"] {
            let (code, message) = sanitize_application_error(CallError {
                code: String::from(blocked),
                message: String::from("forged host classification"),
            });
            assert_eq!(code, "KELD-WV-011");
            assert_ne!(message, "forged host classification");
        }
        let (code, message) = sanitize_application_error(CallError {
            code: String::from("KELD-API-001"),
            message: "a".repeat(2049),
        });
        assert_eq!(code, "KELD-WV-011");
        assert!(message.len() < 128);
    }

    #[test]
    fn one_numeric_terminal_is_bound_to_exact_caller_and_correlation() {
        let stop = Arc::new(AtomicBool::new(false));
        let caller = PrimaryCallerContext {
            attempt: 31,
            identity: PrimaryLinkIdentity::Fixture,
            reader_stop: Arc::clone(&stop),
        };
        let (tx, rx) = mpsc::sync_channel(1);
        let pending = PendingNumericEcho {
            attempt: 31,
            reader_stop: Arc::clone(&stop),
            correlation: CorrelationId(51),
            reply: tx,
        };
        assert!(pending.matches(&caller, CorrelationId(51)));
        assert!(!pending.matches(&caller, CorrelationId(52)));
        assert!(!pending.matches(
            &PrimaryCallerContext {
                attempt: 32,
                identity: PrimaryLinkIdentity::Fixture,
                reader_stop: Arc::clone(&stop),
            },
            CorrelationId(51),
        ));
        assert!(!pending.matches(
            &PrimaryCallerContext {
                attempt: 31,
                identity: PrimaryLinkIdentity::Fixture,
                reader_stop: Arc::new(AtomicBool::new(false)),
            },
            CorrelationId(51),
        ));

        pending
            .reply
            .try_send(NumericTerminal::Reply(vec![4, 0, 255]))
            .expect("original single terminal position");
        assert!(
            pending
                .reply
                .try_send(NumericTerminal::Unavailable)
                .is_err(),
            "second reply must not enlarge the original terminal slot"
        );
        match rx.try_recv().expect("exact original terminal") {
            NumericTerminal::Reply(payload) => assert_eq!(payload, [4, 0, 255]),
            NumericTerminal::ApplicationError(_) | NumericTerminal::Unavailable => {
                panic!("unexpected accepted error")
            }
        }
    }
}
