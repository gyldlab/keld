//! One bounded Windows numeric Echo, tied to the original authenticated Runtime.
//! This is a private implementation candidate while GH-1184 authority is draft.

use super::CompatSession;
use crate::app_session::primary_writer::admit_locked;
use crate::app_session::{
    APP_LINK_IO_DEADLINE, CallError, CorrelationId, HostAppError, PrimaryCallerContext,
    PrimaryRouterHandle, app_detail, with_primary_caller_locked,
};
use keld_guard::{DenyReason, PermissionsManifest, Principal, RendererChannelQuery};
use keld_ipc::guard_dispatch::typed::dispatch_privileged;
use keld_wv::renderer_bridge::{
    NativeNumericResultReservation, RendererBridgeOperation, RendererBridgeOutcome,
    RendererBridgeRequest,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::time::Instant;

pub(in crate::app_session) enum NumericTerminal {
    Reply(Vec<u8>),
    ApplicationError(CallError),
    GuardRefusal(CallError),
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

/// Only the immutable Host window grant can admit a numeric Echo effect. The
/// caller proves the active Runtime, source and document before invoking this
/// helper while holding the same Registry/generation cut.
fn dispatch_numeric_echo_granted<T>(
    manifest: &PermissionsManifest,
    webview: keld_wv::WebviewId,
    generation: u32,
    window_key: &str,
    echo_channel: &str,
    effect: impl FnOnce() -> T,
) -> Result<T, DenyReason> {
    dispatch_privileged(
        manifest,
        Principal::Webview {
            id: webview.0,
            generation,
        },
        RendererChannelQuery {
            channel: echo_channel,
            current_window: manifest.window_channel_grants(window_key),
        },
        |_| effect(),
    )
}

/// `try_update` returns the old value. The session starts this counter at 1;
/// zero or overflow must fail before any frame can enter the primary writer.
fn mint_numeric_correlation(next: &AtomicU32) -> Result<CorrelationId, HostAppError> {
    let current = next
        .try_update(Ordering::AcqRel, Ordering::Acquire, |value| {
            value.checked_add(1).filter(|_| value != 0)
        })
        .map_err(|_| {
            app_detail(
                "renderer Echo call",
                "original numeric correlation exhausted",
            )
        })?;
    Ok(CorrelationId(current))
}

pub(super) struct PendingNumericEcho {
    attempt: u32,
    reader_stop: Arc<AtomicBool>,
    correlation: CorrelationId,
    reply: SyncSender<NumericTerminal>,
    /// Set only after the original primary writer accepted the CALL.
    call_admitted: bool,
    /// One received terminal cannot be reopened after its channel is drained.
    terminal_received: bool,
}

impl PendingNumericEcho {
    fn matches(&self, caller: &PrimaryCallerContext, correlation: CorrelationId) -> bool {
        self.attempt == caller.attempt
            && Arc::ptr_eq(&self.reader_stop, &caller.reader_stop)
            && !self.reader_stop.load(Ordering::Acquire)
            && self.correlation == correlation
    }

    fn reply_correlation_for(&self, caller: &PrimaryCallerContext) -> Option<CorrelationId> {
        (self.call_admitted && !self.terminal_received && self.matches(caller, self.correlation))
            .then_some(self.correlation)
    }

    fn accept_terminal(
        &mut self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        terminal: NumericTerminal,
    ) -> Result<bool, HostAppError> {
        if !self.matches(caller, correlation) {
            return Ok(false);
        }
        if !self.call_admitted || self.terminal_received {
            return Err(app_detail(
                "renderer Echo reply",
                "numeric reply arrived before CALL admission or after its terminal",
            ));
        }
        // The reader holds the same ledger lock for this transition and the
        // header predicate observes it before admitting the next frame body.
        self.terminal_received = true;
        self.reply.try_send(terminal).map_err(|_| {
            app_detail(
                "renderer Echo reply",
                "numeric original terminal receiver is unavailable or already full",
            )
        })?;
        Ok(true)
    }
}

impl PrimaryRouterHandle {
    /// KEL-133 samples this on the authenticated primary reader BEFORE reading
    /// a Reply/Err body. The exact old Runtime and original admitted CALL
    /// qualify a single correlation. A duplicate has no receive admission.
    pub(in crate::app_session) fn pending_numeric_reply_corr_for(
        &self,
        caller: &PrimaryCallerContext,
    ) -> Option<CorrelationId> {
        let compat = self.renderer_compat_session().ok().flatten()?;
        let ledger = compat.ledger.lock().ok()?;
        ledger.numeric.as_ref()?.reply_correlation_for(caller)
    }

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
        let mut ledger = compat
            .ledger
            .lock()
            .map_err(|_| app_detail("renderer Echo reply", "pending call lock poisoned"))?;
        let Some(pending) = ledger.numeric.as_mut() else {
            return Ok(()); // A retired call has no effect on the replacement Runtime.
        };
        pending
            .accept_terminal(caller, correlation, terminal)
            .map(|_| ())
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
            NumericTerminal::GuardRefusal(error) => RendererBridgeOutcome::Error {
                webview,
                navigation,
                request,
                code: error.code,
                detail: error.message,
                control: None,
                numeric_result: Some(storage),
            },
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
        let Some(policy) = self.fs.as_ref().and_then(std::sync::Weak::upgrade) else {
            return Self::publish_numeric_terminal(
                &compat,
                webview,
                navigation,
                local_request,
                storage,
                NumericTerminal::Unavailable,
            );
        };
        let Ok(correlation) = mint_numeric_correlation(&compat.next_numeric_correlation) else {
            return Self::publish_numeric_terminal(
                &compat,
                webview,
                navigation,
                local_request,
                storage,
                NumericTerminal::Unavailable,
            );
        };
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
        // Derive the one grant literal from the generated wire channel table.
        // This allocation precedes the final Runtime/Registry admission cut.
        let echo_grant_channel = keld_ipc::channel_table::ECHO.wire_id().to_string();
        let mut refused = None;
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
            // No numeric packet enters the primary writer without the same
            // immutable channel permit used by the original Send path.
            let guarded = dispatch_numeric_echo_granted(
                policy.verified.manifest(),
                webview,
                document.stamp().observed_generation(),
                route.source.window_key(),
                &echo_grant_channel,
                || {
                    let active = current.as_ref().ok_or_else(|| {
                        app_detail(
                            "renderer Echo call",
                            "current primary Runtime is unavailable",
                        )
                    })?;
                    let mut ledger = compat.ledger.lock().map_err(|_| {
                        app_detail("renderer Echo call", "numeric call ledger poisoned")
                    })?;
                    if ledger.numeric.is_some() {
                        return Ok(()); // One original numeric application call at a time.
                    }
                    ledger.numeric = Some(PendingNumericEcho {
                        attempt: caller.attempt,
                        reader_stop: Arc::clone(&caller.reader_stop),
                        correlation,
                        reply: reply_tx.clone(),
                        call_admitted: false,
                        terminal_received: false,
                    });
                    match admit_locked(
                        active,
                        prepared.take().ok_or_else(|| {
                            app_detail("renderer Echo call", "prepared original frame vanished")
                        })?,
                    ) {
                        Ok(admitted) => {
                            // The sender may finish its write immediately, but
                            // receipt admission and this flag share the same
                            // ledger lock with the receive header predicate.
                            if let Some(pending) = ledger.numeric.as_mut() {
                                pending.call_admitted = true;
                            }
                            receipt = Some(admitted);
                            Ok(())
                        }
                        Err(error) => {
                            ledger.numeric.take();
                            Err(error)
                        }
                    }
                },
            );
            match guarded {
                Ok(result) => result,
                Err(reason) => {
                    refused = Some(CallError::from(&reason));
                    Ok(())
                }
            }
        })?;
        if let Some(reason) = refused {
            return Self::publish_numeric_terminal(
                &compat,
                webview,
                navigation,
                local_request,
                storage,
                NumericTerminal::GuardRefusal(reason),
            );
        }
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
    fn numeric_echo_requires_the_exact_verified_window_grant_before_effect() {
        let allowed = keld_guard::parse_manifest(
            r#"{"windows":{"editor":{"channels":["el:1"]},"other":{}}}"#,
        )
        .expect("literal Echo grant");
        let no_echo =
            keld_guard::parse_manifest(r#"{"windows":{"editor":{"channels":["el:other"]}}}"#)
                .expect("ungranted numeric fixture");
        let channel = keld_ipc::channel_table::ECHO.wire_id().to_string();
        assert_eq!(
            channel, "1",
            "grant must derive from the canonical Echo wire id"
        );
        let effects = std::cell::Cell::new(0_usize);
        let effect = || effects.set(effects.get() + 1);
        for (manifest, window, view, generation, candidate) in [
            (
                &no_echo,
                "editor",
                keld_wv::WebviewId(7),
                3,
                channel.as_str(),
            ),
            (
                &allowed,
                "other",
                keld_wv::WebviewId(7),
                3,
                channel.as_str(),
            ),
            (
                &allowed,
                "missing",
                keld_wv::WebviewId(7),
                3,
                channel.as_str(),
            ),
            (
                &allowed,
                "editor",
                keld_wv::WebviewId(0),
                3,
                channel.as_str(),
            ),
            (
                &allowed,
                "editor",
                keld_wv::WebviewId(7),
                0,
                channel.as_str(),
            ),
            (&allowed, "editor", keld_wv::WebviewId(7), 3, "el:1"),
            (&allowed, "editor", keld_wv::WebviewId(7), 3, "2"),
        ] {
            let denied = dispatch_numeric_echo_granted(
                manifest, view, generation, window, candidate, effect,
            );
            assert!(
                matches!(denied, Err(DenyReason::ChannelForbidden { .. })),
                "ungranted numeric channel must have an explicit Guard refusal: {denied:?}",
            );
            assert_eq!(effects.get(), 0, "a denied Invoke must write no frame");
        }
        assert!(
            dispatch_numeric_echo_granted(
                &allowed,
                keld_wv::WebviewId(7),
                3,
                "editor",
                &channel,
                effect,
            )
            .is_ok(),
            "only the exact el:1 window grant may enter the primary writer",
        );
        assert_eq!(
            effects.get(),
            1,
            "an allowed Invoke runs its effect exactly once"
        );
    }

    #[test]
    fn first_numeric_correlation_is_nonzero_and_exhaustion_never_wraps() {
        let next = AtomicU32::new(1);
        assert_eq!(
            mint_numeric_correlation(&next)
                .expect("first Core Echo correlation")
                .0,
            1,
            "the first Host Echo must not use KIPC correlation zero",
        );
        assert_eq!(next.load(Ordering::Acquire), 2);
        next.store(u32::MAX - 1, Ordering::Release);
        assert_eq!(
            mint_numeric_correlation(&next)
                .expect("last valid correlation")
                .0,
            u32::MAX - 1,
        );
        assert!(mint_numeric_correlation(&next).is_err(), "must refuse wrap");
        assert_eq!(next.load(Ordering::Acquire), u32::MAX);
        next.store(0, Ordering::Release);
        assert!(
            mint_numeric_correlation(&next).is_err(),
            "zero is never issued"
        );
    }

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
    fn windows_primary_echo_receiver_admits_one_exact_terminal_before_body_read() {
        use keld_ipc::link::read_primary_app_frame_interruptible_with_admission;

        let stop = Arc::new(AtomicBool::new(false));
        let caller = PrimaryCallerContext {
            attempt: 91,
            identity: PrimaryLinkIdentity::Fixture,
            reader_stop: Arc::clone(&stop),
        };
        let (tx, rx) = mpsc::sync_channel(1);
        let mut pending = PendingNumericEcho {
            attempt: 91,
            reader_stop: Arc::clone(&stop),
            correlation: CorrelationId(71),
            reply: tx,
            call_admitted: false,
            terminal_received: false,
        };
        let mut bytes = Vec::new();
        keld_ipc::link::write_frame(
            &mut bytes,
            crate::app_session::FrameKind::Reply,
            0,
            keld_ipc::ECHO_CHANNEL,
            CorrelationId(71),
            &[4, 2, 0],
        )
        .expect("actual KIPC numeric reply frame");
        let first_len = bytes.len() as u64;
        let first_bytes = bytes.clone();
        keld_ipc::link::write_frame(
            &mut bytes,
            crate::app_session::FrameKind::Reply,
            0,
            keld_ipc::ECHO_CHANNEL,
            CorrelationId(71),
            &[9, 9, 9],
        )
        .expect("duplicate framed terminal");

        let mut early = std::io::Cursor::new(first_bytes);
        let rejected = read_primary_app_frame_interruptible_with_admission(
            &mut early,
            &stop,
            || pending.reply_correlation_for(&caller),
            &[],
            |_, _| panic!("Reply never enters privileged CALL admission"),
        )
        .expect_err("a forged early Echo terminal fails at the KIPC header");
        assert!(matches!(rejected, keld_ipc::IpcError::Protocol { .. }));
        assert!(
            early.position() < first_len,
            "pre-admission must refuse before reading untrusted reply bytes"
        );

        pending.call_admitted = true;
        let mut stream = std::io::Cursor::new(bytes);
        let reply = read_primary_app_frame_interruptible_with_admission(
            &mut stream,
            &stop,
            || pending.reply_correlation_for(&caller),
            &[],
            |_, _| panic!("Reply is not a privileged CALL"),
        )
        .expect("matching Windows Echo reply admitted")
        .expect("complete reply");
        assert_eq!(reply.header.kind(), crate::app_session::FrameKind::Reply);
        assert_eq!(reply.header.corr(), CorrelationId(71));
        assert_eq!(reply.payload, [4, 2, 0]);
        assert_eq!(stream.position(), first_len);
        assert!(
            pending
                .accept_terminal(
                    &caller,
                    CorrelationId(71),
                    NumericTerminal::Reply(reply.payload)
                )
                .expect("first terminal accepted")
        );
        let result = rx.try_recv().expect("one original terminal delivered");
        assert!(matches!(result, NumericTerminal::Reply(ref bytes) if bytes == &[4, 2, 0]));
        let duplicate = read_primary_app_frame_interruptible_with_admission(
            &mut stream,
            &stop,
            || pending.reply_correlation_for(&caller),
            &[],
            |_, _| panic!("duplicate Echo never enters CALL admission"),
        )
        .expect_err("duplicate terminal is refused at its KIPC header");
        assert!(matches!(duplicate, keld_ipc::IpcError::Protocol { .. }));
        assert!(
            stream.position() < first_len + first_len,
            "duplicate payload is not read after terminal retirement"
        );
    }

    #[test]
    fn windows_numeric_reply_header_rejects_wrong_correlation_and_stale_roles() {
        use keld_ipc::link::{read_primary_app_frame_interruptible_with_admission, write_frame};

        let reader_stop = Arc::new(AtomicBool::new(false));
        let caller = PrimaryCallerContext {
            attempt: 41,
            identity: PrimaryLinkIdentity::Fixture,
            reader_stop: Arc::clone(&reader_stop),
        };
        let old_attempt = PrimaryCallerContext {
            attempt: 40,
            identity: PrimaryLinkIdentity::Fixture,
            reader_stop: Arc::clone(&reader_stop),
        };
        let replacement_reader = PrimaryCallerContext {
            attempt: 41,
            identity: PrimaryLinkIdentity::Fixture,
            reader_stop: Arc::new(AtomicBool::new(false)),
        };
        let (tx, rx) = mpsc::sync_channel(1);
        let mut pending = PendingNumericEcho {
            attempt: 41,
            reader_stop: Arc::clone(&reader_stop),
            correlation: CorrelationId(73),
            reply: tx,
            call_admitted: true,
            terminal_received: false,
        };
        for (kind, correlation, owner) in [
            (
                crate::app_session::FrameKind::Reply,
                CorrelationId(72),
                &caller,
            ),
            (
                crate::app_session::FrameKind::Err,
                CorrelationId(74),
                &caller,
            ),
            (
                crate::app_session::FrameKind::Reply,
                CorrelationId(73),
                &old_attempt,
            ),
            (
                crate::app_session::FrameKind::Err,
                CorrelationId(73),
                &replacement_reader,
            ),
        ] {
            let mut bytes = Vec::new();
            write_frame(
                &mut bytes,
                kind,
                0,
                keld_ipc::ECHO_CHANNEL,
                correlation,
                &[0x11, 0xff, 0x62],
            )
            .expect("bounded hostile Echo terminal frame");
            let full = bytes.len() as u64;
            let mut stream = std::io::Cursor::new(bytes);
            let refused = read_primary_app_frame_interruptible_with_admission(
                &mut stream,
                &reader_stop,
                || pending.reply_correlation_for(owner),
                &[],
                |_, _| panic!("a Reply/Err must not enter CALL admission"),
            )
            .expect_err("foreign Echo reply must fail at the KIPC header");
            assert!(
                matches!(refused, keld_ipc::IpcError::Protocol { .. }),
                "{kind:?}/{correlation:?}: {refused:?}",
            );
            assert!(
                stream.position() < full,
                "rejected Echo must not consume its hostile body",
            );
            assert_eq!(
                pending.reply_correlation_for(&caller),
                Some(CorrelationId(73)),
                "a rejected foreign terminal cannot retire the legitimate pending CALL",
            );
            assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
        }

        assert_retired_numeric_header_refused(&mut pending, &caller, &rx);
    }

    fn assert_retired_numeric_header_refused(
        pending: &mut PendingNumericEcho,
        caller: &PrimaryCallerContext,
        rx: &mpsc::Receiver<NumericTerminal>,
    ) {
        use keld_ipc::link::{read_primary_app_frame_interruptible_with_admission, write_frame};

        pending.reader_stop.store(true, Ordering::Release);
        assert_eq!(
            pending.reply_correlation_for(caller),
            None,
            "a retired Runtime must lose its previously valid correlation",
        );
        let mut bytes = Vec::new();
        write_frame(
            &mut bytes,
            crate::app_session::FrameKind::Err,
            0,
            keld_ipc::ECHO_CHANNEL,
            CorrelationId(73),
            &[0xee, 0x00],
        )
        .expect("old authenticated peer frame");
        let full = bytes.len() as u64;
        let mut stream = std::io::Cursor::new(bytes);
        let stale = read_primary_app_frame_interruptible_with_admission(
            &mut stream,
            &AtomicBool::new(false),
            || pending.reply_correlation_for(caller),
            &[],
            |_, _| panic!("stale Echo never enters CALL admission"),
        )
        .expect_err("retired generation must be rejected at KIPC header");
        assert!(matches!(stale, keld_ipc::IpcError::Protocol { .. }));
        assert!(stream.position() < full);
        assert!(
            !pending
                .accept_terminal(caller, CorrelationId(73), NumericTerminal::Unavailable)
                .expect("retired terminal has no effect"),
        );
        assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
    }

    #[test]
    fn concurrent_duplicate_numeric_terminals_compete_for_one_ledger_acceptance() {
        use std::sync::{Barrier, Mutex};

        let stop = Arc::new(AtomicBool::new(false));
        let caller = PrimaryCallerContext {
            attempt: 55,
            identity: PrimaryLinkIdentity::Fixture,
            reader_stop: Arc::clone(&stop),
        };
        let (tx, rx) = mpsc::sync_channel(1);
        let pending = Arc::new(Mutex::new(PendingNumericEcho {
            attempt: 55,
            reader_stop: Arc::clone(&stop),
            correlation: CorrelationId(81),
            reply: tx,
            call_admitted: true,
            terminal_received: false,
        }));
        let gate = Arc::new(Barrier::new(3));
        let accepted = std::thread::scope(|scope| {
            let mut tasks = Vec::new();
            for value in [7_u8, 8_u8] {
                let slot = Arc::clone(&pending);
                let start = Arc::clone(&gate);
                let reader_stop = Arc::clone(&stop);
                tasks.push(scope.spawn(move || {
                    let caller = PrimaryCallerContext {
                        attempt: 55,
                        identity: PrimaryLinkIdentity::Fixture,
                        reader_stop,
                    };
                    start.wait();
                    slot.lock()
                        .expect("one original ledger lock")
                        .accept_terminal(
                            &caller,
                            CorrelationId(81),
                            NumericTerminal::Reply(vec![value]),
                        )
                        .is_ok()
                }));
            }
            gate.wait();
            tasks
                .into_iter()
                .map(|task| task.join().expect("joined terminal producer"))
                .collect::<Vec<_>>()
        });
        assert_eq!(
            accepted.iter().filter(|&&admitted| admitted).count(),
            1,
            "even simultaneous authenticated terminal producers can settle only one ledger slot",
        );
        assert!(matches!(
            rx.try_recv().expect("one original result"),
            NumericTerminal::Reply(ref payload) if payload == &[7] || payload == &[8],
        ));
        assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
        let mut slot = pending.lock().expect("retained original ledger");
        assert_eq!(slot.reply_correlation_for(&caller), None);
        assert!(
            slot.accept_terminal(&caller, CorrelationId(81), NumericTerminal::Unavailable)
                .is_err(),
            "after the receiver drained the first result, the old sender cannot reopen it",
        );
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
        let mut pending = PendingNumericEcho {
            attempt: 31,
            reader_stop: Arc::clone(&stop),
            correlation: CorrelationId(51),
            reply: tx,
            call_admitted: false,
            terminal_received: false,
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

        assert_eq!(
            pending.reply_correlation_for(&caller),
            None,
            "pre-admission correlation never enters the receive policy"
        );
        assert!(
            pending
                .accept_terminal(&caller, CorrelationId(51), NumericTerminal::Unavailable)
                .is_err(),
            "guessing the correlation before CALL admission cannot settle it"
        );
        assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
        pending.call_admitted = true;
        assert_eq!(
            pending.reply_correlation_for(&caller),
            Some(CorrelationId(51))
        );
        assert!(
            pending
                .accept_terminal(
                    &caller,
                    CorrelationId(51),
                    NumericTerminal::Reply(vec![4, 0, 255])
                )
                .expect("one admitted terminal")
        );
        assert_eq!(pending.reply_correlation_for(&caller), None);
        match rx.try_recv().expect("exact original terminal") {
            NumericTerminal::Reply(payload) => assert_eq!(payload, [4, 0, 255]),
            NumericTerminal::ApplicationError(_)
            | NumericTerminal::GuardRefusal(_)
            | NumericTerminal::Unavailable => panic!("unexpected accepted error"),
        }
        assert!(
            pending
                .accept_terminal(&caller, CorrelationId(51), NumericTerminal::Unavailable)
                .is_err(),
            "draining the original channel cannot reopen its terminal position"
        );
        assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
    }
}
