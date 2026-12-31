#[cfg(any(not(windows), test))]
use std::io::Write as _;

#[cfg(any(not(windows), test))]
use super::super::{app_ipc, app_reply_write, encode, write_frame};
use super::{
    ActivePrimaryGeneration, CallError, CorrelationId, DialogFault, DialogOwner, DialogReplyV1,
    DialogSession, DialogUiOutcome, DialogWorkOptions, HostAppError, PrimaryCallerContext,
    PrimaryRouterHandle, WebviewId, WindowOwner, app_detail,
};
#[cfg(any(not(windows), test))]
use super::{FrameKind, with_primary_caller_locked};
#[cfg(not(windows))]
use keld_native::dialog::CancelDisposition;

pub(super) enum DialogAdmission {
    Native,
    Reply(DialogReplyV1),
    Refused(CallError),
}

impl PrimaryRouterHandle {
    pub(super) fn dialog_parent_view(
        &self,
        owner: WindowOwner,
        parent: keld_ipc::window::WindowRef,
    ) -> Result<WebviewId, DialogFault> {
        let windows = self.windows.as_ref().ok_or(DialogFault::Unsupported)?;
        let mut windows = windows.lock().map_err(|_| DialogFault::NativeFailure)?;
        windows
            .admitted_dialog_view(owner, parent)
            // No effect owns this parent yet. Terminal revalidation separately
            // reports loss of a parent that was valid when the effect began.
            .map_err(|_| DialogFault::InvalidParent)
    }

    fn admit_dialog_effect(
        &self,
        active: &mut ActivePrimaryGeneration,
        dialog: &DialogSession,
        correlation: CorrelationId,
        nonce: u64,
        parent: Option<keld_ipc::window::WindowRef>,
        options: DialogWorkOptions,
    ) -> Result<(), DialogFault> {
        let parent = parent.ok_or(DialogFault::Unsupported)?;
        let view =
            self.dialog_parent_view(WindowOwner::new(active.identity, active.attempt), parent)?;
        if !dialog.has_capacity() {
            return Err(DialogFault::Busy);
        }
        let previous = active.dialog_nonce_high_water;
        if !active.accept_dialog_nonce(nonce) {
            return Err(DialogFault::InvalidRequest);
        }
        let owner = DialogOwner {
            identity: active.identity,
            attempt: active.attempt,
            correlation,
            nonce,
            parent: Some(parent),
        };
        #[cfg(windows)]
        let reservation = dialog.reserve_for_caller(
            owner,
            options,
            view,
            PrimaryCallerContext {
                attempt: active.attempt,
                identity: active.identity,
                reader_stop: std::sync::Arc::clone(&active.reader_stop),
            },
        );
        #[cfg(not(windows))]
        let reservation = match options {
            DialogWorkOptions::Message(message) => dialog.reserve(owner, message, view),
            file @ (DialogWorkOptions::Open(_) | DialogWorkOptions::Save(_)) => {
                dialog.reserve_file(owner, file, view)
            }
        };
        if reservation.is_err() {
            // The existing caller fence owns the same high-water rollback:
            // no native effect was queued and no second CALL can race it.
            active.dialog_nonce_high_water = previous;
        }
        reservation
    }

    /// One shared permission/nonce/cancellation rule. Platform publication only
    /// decides when these existing source results enter the physical writer.
    ///
    /// # Errors
    /// A CALL that reuses a correlation this generation still owes a reply is a
    /// protocol violation: answering it would write a second terminal.
    pub(super) fn admit_dialog_call(
        &self,
        active: &mut ActivePrimaryGeneration,
        dialog: &DialogSession,
        correlation: CorrelationId,
        payload: &[u8],
    ) -> Result<DialogAdmission, HostAppError> {
        if !active.identity.is_primary() {
            return Ok(DialogAdmission::Refused(
                DialogFault::InvalidRequest.call_error(),
            ));
        }
        if dialog.owns_correlation(active.identity, active.attempt, correlation)? {
            return Err(app_detail(
                "dialog correlation",
                "DIALOG CALL reuses a pending correlation",
            ));
        }
        if let Err(denied) = dialog.authorize() {
            return Ok(DialogAdmission::Refused(denied));
        }
        let Ok(request) = keld_native::dialog::decode_dialog_request(payload) else {
            return Ok(DialogAdmission::Refused(
                DialogFault::InvalidRequest.call_error(),
            ));
        };
        let (nonce, parent, options) = match request {
            keld_native::dialog::DialogRequestV1::Cancel { nonce } => {
                return Ok(
                    match dialog.cancel_for_wire(
                        active.identity,
                        active.attempt,
                        nonce,
                        correlation,
                    ) {
                        Ok(Some(disposition)) => {
                            DialogAdmission::Reply(DialogReplyV1::Cancel { disposition })
                        }
                        // The retained Cancel reply is published when native
                        // begin returns, like an admitted native effect.
                        Ok(None) => DialogAdmission::Native,
                        Err(reason) => DialogAdmission::Refused(reason.call_error()),
                    },
                );
            }
            keld_native::dialog::DialogRequestV1::Message {
                nonce,
                parent,
                options,
            } => (nonce, parent, DialogWorkOptions::Message(options)),
            keld_native::dialog::DialogRequestV1::Open {
                nonce,
                parent,
                options,
            } => (nonce, parent, DialogWorkOptions::Open(options)),
            keld_native::dialog::DialogRequestV1::Save {
                nonce,
                parent,
                options,
            } => (nonce, parent, DialogWorkOptions::Save(options)),
        };
        Ok(
            match self.admit_dialog_effect(active, dialog, correlation, nonce, parent, options) {
                Ok(()) => DialogAdmission::Native,
                Err(fault) => DialogAdmission::Refused(fault.call_error()),
            },
        )
    }

    pub(in super::super) fn dispatch_dialog(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        payload: &[u8],
    ) -> Result<(), HostAppError> {
        #[cfg(windows)]
        {
            self.dispatch_dialog_writer(caller, correlation, payload)
        }
        #[cfg(not(windows))]
        {
            self.dispatch_dialog_legacy(caller, correlation, payload)
        }
    }

    #[cfg(any(not(windows), test))]
    pub(super) fn dispatch_dialog_legacy(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        payload: &[u8],
    ) -> Result<(), HostAppError> {
        let Some(dialog) = &self.dialog else {
            return Ok(());
        };
        with_primary_caller_locked(&self.current, &self.shutdown, caller, |current| {
            let active = current.as_mut().ok_or_else(|| {
                app_detail("dialog admission", "authenticated generation disappeared")
            })?;
            match self.admit_dialog_call(active, dialog, correlation, payload)? {
                DialogAdmission::Native => Ok(()),
                DialogAdmission::Reply(reply) => write_reply(active, correlation, &reply),
                DialogAdmission::Refused(error) => write_error(active, correlation, &error),
            }
        })
    }

    pub(in super::super) fn dialog_native_finished(
        &self,
        attempt: u32,
        nonce: u64,
        outcome: DialogUiOutcome,
    ) -> Result<(), HostAppError> {
        #[cfg(windows)]
        {
            self.dialog_native_finished_writer(attempt, nonce, outcome)
        }
        #[cfg(not(windows))]
        {
            self.dialog_native_finished_legacy(attempt, nonce, outcome)
        }
    }

    /// This is an internal main-thread receipt, not a wire event. Recheck the
    /// exact still-current role before publishing the retained Cancel response.
    #[cfg(not(windows))]
    pub(in super::super) fn dialog_presentation_returned(
        &self,
        attempt: u32,
        nonce: u64,
    ) -> Result<(), HostAppError> {
        let Some(dialog) = &self.dialog else {
            return Ok(());
        };
        let transition = self.shutdown.transition_guard();
        let mut current = self.current.lock().map_err(|_| {
            app_detail(
                "dialog Cancel publication",
                "generation writer lock poisoned",
            )
        })?;
        let Some(active) = current.as_mut().filter(|active| {
            self.shutdown.is_running()
                && active.attempt == attempt
                && !active
                    .reader_stop
                    .load(std::sync::atomic::Ordering::Acquire)
        }) else {
            return Ok(());
        };
        let Some(correlation) =
            dialog.take_cancel_after_presentation(active.identity, attempt, nonce)?
        else {
            return Ok(());
        };
        let Err(primary) = write_reply(
            active,
            correlation,
            &DialogReplyV1::Cancel {
                disposition: CancelDisposition::Requested,
            },
        ) else {
            return Ok(());
        };
        let cleanup = self.retire_current_generation_locked(
            &mut current,
            attempt,
            "dialog Cancel write lost",
            "dialog Cancel write link close",
        );
        drop(current);
        drop(transition);
        self.finish_dialog_write_failure(attempt, primary, cleanup)
    }

    /// Called by the Core UI event coordinator after the genuine `AppKit` sheet
    /// completed, not by the untrusted caller or the background reader.
    #[cfg(any(not(windows), test))]
    pub(super) fn dialog_native_finished_legacy(
        &self,
        attempt: u32,
        nonce: u64,
        outcome: DialogUiOutcome,
    ) -> Result<(), HostAppError> {
        let Some(dialog) = &self.dialog else {
            return Ok(());
        };
        let transition = self.shutdown.transition_guard();
        let mut current = self
            .current
            .lock()
            .map_err(|_| app_detail("dialog native terminal", "generation writer lock poisoned"))?;
        let active = current.as_mut().filter(|active| {
            self.shutdown.is_running()
                && active.attempt == attempt
                && !active
                    .reader_stop
                    .load(std::sync::atomic::Ordering::Acquire)
        });
        let terminal = dialog.complete_native(attempt, nonce, outcome, |owner| {
            active
                .as_ref()
                .is_some_and(|active| active.identity == owner.identity)
        })?;
        let (Some(active), Some((owner, result))) = (active, terminal) else {
            return Ok(()); // Quiescence never authorizes a reply on a retired link.
        };
        // The real AppKit sheet's callback can arrive after the Host accepted
        // Window Destroy. The same registry which admitted the parent must
        // still validate that exact incarnation when publishing the original
        // terminal; a retained old NSWindow pointer never authorizes success.
        let result = if owner.parent.is_some_and(|parent| {
            self.dialog_parent_view(WindowOwner::new(owner.identity, owner.attempt), parent)
                .is_err()
        }) {
            Err(DialogFault::ParentRetired)
        } else {
            result
        };
        let written = match result {
            Ok(value) => write_reply(active, owner.correlation, &value),
            Err(error) => write_error(active, owner.correlation, &error.call_error()),
        };
        let Err(primary) = written else {
            return Ok(());
        };
        let cleanup = self.retire_current_generation_locked(
            &mut current,
            owner.attempt,
            "dialog terminal write lost",
            "dialog terminal write link close",
        );
        // The existing Guardian owns successor recovery. Release both locks
        // before waiting for its acknowledgment, just as auth publication does.
        drop(current);
        drop(transition);
        self.finish_dialog_write_failure(owner.attempt, primary, cleanup)
    }

    #[cfg(any(not(windows), test))]
    fn finish_dialog_write_failure(
        &self,
        attempt: u32,
        primary: HostAppError,
        cleanup: Result<(), HostAppError>,
    ) -> Result<(), HostAppError> {
        let recovery = self.link_failed(attempt);
        match (cleanup, recovery) {
            (Ok(()), Ok(())) => {
                let _ = writeln!(std::io::stderr().lock(), "{primary}");
                Ok(())
            }
            (cleanup, recovery) => Err(super::super::append_app_cleanup(
                primary,
                [cleanup, recovery],
            )),
        }
    }
}

#[cfg(any(not(windows), test))]
fn write_error(
    active: &mut ActivePrimaryGeneration,
    correlation: CorrelationId,
    error: &CallError,
) -> Result<(), HostAppError> {
    keld_ipc::write_call_error(
        &mut active.writer,
        keld_ipc::channel_table::DIALOG.id(),
        correlation,
        error,
    )
    .map_err(|source| app_reply_write("dialog correlated refusal", &source))
}

#[cfg(any(not(windows), test))]
fn write_reply(
    active: &mut ActivePrimaryGeneration,
    correlation: CorrelationId,
    reply: &DialogReplyV1,
) -> Result<(), HostAppError> {
    let bytes = encode(reply).map_err(|source| app_ipc("dialog reply encode", &source))?;
    write_frame(
        &mut active.writer,
        FrameKind::Reply,
        0,
        keld_ipc::channel_table::DIALOG.id(),
        correlation,
        &bytes,
    )
    .map_err(|source| app_reply_write("dialog correlated reply", &source))
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::app_session::{
        tests::initial_ready_router_with_window_loop, window_router::WindowSession,
    };
    use keld_ipc::codec::decode;
    use keld_ipc::link::{AppLinkDeadlines as _, read_frame};
    use keld_ipc::window::{WindowGeneration, WindowId, WindowRef};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    #[test]
    fn invalid_supplied_parent_returns_011_without_reserving_dialog() {
        let (mut router, mut peer, _guardian, _window) = initial_ready_router_with_window_loop();
        let (dialog, wake, _manifest) =
            super::super::tests::with_manifest(r#"{"app":{"system":["dialog"]}}"#);
        router.windows = Some(Arc::new(Mutex::new(WindowSession::new(true))));
        peer.set_app_link_deadlines(Some(Duration::from_secs(5)))
            .expect("bounded observation");
        let correlation = CorrelationId(701);
        {
            let mut current = router.current.lock().expect("current generation");
            let active = current.as_mut().expect("active writer");
            let refusal = router
                .admit_dialog_effect(
                    active,
                    &dialog,
                    correlation,
                    super::super::tests::next_operation_sequence(),
                    Some(WindowRef {
                        id: WindowId(1),
                        incarnation: WindowGeneration(1),
                    }),
                    DialogWorkOptions::Message(super::super::tests::options()),
                )
                .expect_err("unknown parent is refused before reservation");
            write_error(active, correlation, &refusal.call_error()).expect("correlated refusal");
            assert_eq!(active.dialog_nonce_high_water, 0);
        }
        let (header, body) = read_frame(&mut peer).expect("actual refusal");
        assert_eq!(
            (header.kind, header.channel, header.corr),
            (
                FrameKind::Err,
                keld_ipc::channel_table::DIALOG.id(),
                correlation
            ),
        );
        assert_eq!(
            decode::<CallError>(&body).expect("typed refusal").code,
            "KELD-NATIVE-011"
        );
        assert!(dialog.fully_drained());
        assert!(wake.try_recv().is_err());
    }
}
