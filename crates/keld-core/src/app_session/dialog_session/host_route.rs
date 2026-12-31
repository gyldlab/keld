use std::io::Write as _;

use super::{
    ActivePrimaryGeneration, CallError, CancelDisposition, CorrelationId, DialogFault, DialogOwner,
    DialogReplyV1, DialogSession, DialogWorkOptions, FrameKind, HostAppError, MacDialogUiOutcome,
    PrimaryCallerContext, PrimaryRouterHandle, WebviewId, WindowOwner, app_detail, app_ipc,
    app_reply_write, encode, with_primary_caller_locked, write_frame,
};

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

impl PrimaryRouterHandle {
    fn dialog_parent_view(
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
    ) -> Result<(), HostAppError> {
        let Some(parent) = parent else {
            // True parentless modal presentation is a separate deferred
            // CFRunLoop contract; never run a blocking AppKit modal loop here.
            return write_error(active, correlation, &DialogFault::Unsupported.call_error());
        };
        // GH-1189 T-2/T-3 implement Windows Open, Save and Message. Options the
        // Windows adapter cannot show faithfully (a path hint that is not
        // drive-rooted, a widening filter, text with NUL) get the typed
        // refusal before any reservation.
        #[cfg(windows)]
        if !match &options {
            DialogWorkOptions::Open(open) => keld_native::dialog::windows_file::supports_open(open),
            DialogWorkOptions::Save(save) => keld_native::dialog::windows_file::supports_save(save),
            DialogWorkOptions::Message(message) => {
                keld_native::dialog::windows_message::supports_message(message)
            }
        } {
            return write_error(active, correlation, &DialogFault::Unsupported.call_error());
        }
        let owner = WindowOwner::new(active.identity, active.attempt);
        let view = match self.dialog_parent_view(owner, parent) {
            Ok(view) => view,
            Err(reason) => return write_error(active, correlation, &reason.call_error()),
        };
        if !dialog.has_capacity() {
            return write_error(active, correlation, &DialogFault::Busy.call_error());
        }
        let previous = active.dialog_nonce_high_water;
        if !active.accept_dialog_nonce(nonce) {
            return write_error(
                active,
                correlation,
                &DialogFault::InvalidRequest.call_error(),
            );
        }
        let effect_owner = DialogOwner {
            identity: active.identity,
            attempt: active.attempt,
            correlation,
            nonce,
            parent: Some(parent),
        };
        let reservation = match options {
            DialogWorkOptions::Message(message) => dialog.reserve(effect_owner, message, view),
            file @ (DialogWorkOptions::Open(_) | DialogWorkOptions::Save(_)) => {
                dialog.reserve_file(effect_owner, file, view)
            }
        };
        if let Err(reason) = reservation {
            // No UI was admitted. This still runs under the existing one
            // generation writer lock, so rollback cannot race a second CALL.
            active.dialog_nonce_high_water = previous;
            return write_error(active, correlation, &reason.call_error());
        }
        Ok(())
    }
    /// This is the only shipping entry from the primary app-link's validated
    /// DIALOG CALL. It owns Guard evaluation and existing Runtime caller/nonce
    /// fences, then reserves one native effect before queuing a Tao wake.
    pub(in super::super) fn dispatch_dialog(
        &self,
        caller: &PrimaryCallerContext,
        correlation: CorrelationId,
        payload: &[u8],
    ) -> Result<(), HostAppError> {
        let Some(dialog) = &self.dialog else {
            return Ok(()); // The channel validator cannot admit an unconfigured owner.
        };
        with_primary_caller_locked(&self.current, &self.shutdown, caller, |current| {
            let active = current.as_mut().ok_or_else(|| {
                app_detail("dialog admission", "authenticated generation disappeared")
            })?;
            if !active.identity.is_primary() {
                return write_error(
                    active,
                    correlation,
                    &DialogFault::InvalidRequest.call_error(),
                );
            }
            if dialog.owns_correlation(active.identity, active.attempt, correlation)? {
                return Err(app_detail(
                    "dialog correlation",
                    "DIALOG CALL reuses a pending correlation",
                ));
            }
            if let Err(denied) = dialog.authorize() {
                return write_error(active, correlation, &denied);
            }
            let Ok(request) = keld_native::dialog::decode_dialog_request(payload) else {
                return write_error(
                    active,
                    correlation,
                    &DialogFault::InvalidRequest.call_error(),
                );
            };
            match request {
                keld_native::dialog::DialogRequestV1::Cancel { nonce } => {
                    match dialog.cancel_for_wire(
                        active.identity,
                        active.attempt,
                        nonce,
                        correlation,
                    ) {
                        Ok(Some(disposition)) => {
                            write_reply(active, correlation, &DialogReplyV1::Cancel { disposition })
                        }
                        Ok(None) => Ok(()),
                        Err(reason) => write_error(active, correlation, &reason.call_error()),
                    }
                }
                keld_native::dialog::DialogRequestV1::Message {
                    nonce,
                    parent,
                    options,
                } => self.admit_dialog_effect(
                    active,
                    dialog,
                    correlation,
                    nonce,
                    parent,
                    DialogWorkOptions::Message(options),
                ),
                keld_native::dialog::DialogRequestV1::Open {
                    nonce,
                    parent,
                    options,
                } => self.admit_dialog_effect(
                    active,
                    dialog,
                    correlation,
                    nonce,
                    parent,
                    DialogWorkOptions::Open(options),
                ),
                keld_native::dialog::DialogRequestV1::Save {
                    nonce,
                    parent,
                    options,
                } => self.admit_dialog_effect(
                    active,
                    dialog,
                    correlation,
                    nonce,
                    parent,
                    DialogWorkOptions::Save(options),
                ),
            }
        })
    }

    /// This is an internal main-thread receipt, not a wire event. Recheck the
    /// exact still-current role before publishing the retained Cancel response.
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
    /// Publish the native terminal, then deliver the focus facts that the
    /// modal's teardown produced while its custody was held.
    pub(in super::super) fn dialog_native_finished(
        &self,
        attempt: u32,
        nonce: u64,
        outcome: MacDialogUiOutcome,
    ) -> Result<(), HostAppError> {
        let finished = self.publish_native_terminal(attempt, nonce, outcome);
        #[cfg(windows)]
        if let Some(dialog) = &self.dialog {
            for held in dialog.released_focus() {
                self.window_native_event(held)?;
            }
        }
        finished
    }

    fn publish_native_terminal(
        &self,
        attempt: u32,
        nonce: u64,
        outcome: MacDialogUiOutcome,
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

#[cfg(test)]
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

    fn default_open() -> keld_native::dialog::OpenDialogOptions {
        keld_native::dialog::OpenDialogOptions {
            default_path: None,
            filters: Vec::new(),
            properties: vec![keld_native::dialog::OpenProperty::OpenFile],
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_refuses_nul_text_unrooted_hints_and_wide_patterns_with_010_before_reservation() {
        let (mut router, mut peer, _guardian, _window) = initial_ready_router_with_window_loop();
        // An empty window session: options that pass the adapter check reach
        // the parent lookup and get 011, so a 010 below comes from the check.
        router.windows = Some(Arc::new(Mutex::new(
            crate::app_session::window_router::WindowSession::new(true),
        )));
        let (dialog, wake, _manifest) =
            super::super::tests::with_manifest(r#"{"app":{"system":["dialog"]}}"#);
        peer.set_app_link_deadlines(Some(Duration::from_secs(5)))
            .expect("bounded observation");
        let relative = keld_native::dialog::OpenDialogOptions {
            default_path: Some("fixture\\name.drawio".to_owned()),
            ..default_open()
        };
        let unc = keld_native::dialog::SaveDialogOptions {
            default_path: Some("\\\\srv\\share\\x.xml".to_owned()),
            filters: Vec::new(),
            security_scoped_bookmarks: false,
        };
        let nul_label = keld_native::dialog::MessageOptions {
            buttons: vec!["Save".to_owned(), "Dis\0card".to_owned()],
            ..super::super::tests::options()
        };
        for (corr, code, options) in [
            (
                711,
                "KELD-NATIVE-010",
                DialogWorkOptions::Message(nul_label),
            ),
            (
                716,
                "KELD-NATIVE-011",
                DialogWorkOptions::Message(super::super::tests::options()),
            ),
            (712, "KELD-NATIVE-010", DialogWorkOptions::Save(unc)),
            (713, "KELD-NATIVE-010", DialogWorkOptions::Open(relative)),
            (
                715,
                "KELD-NATIVE-011",
                DialogWorkOptions::Open(default_open()),
            ),
            (
                714,
                "KELD-NATIVE-010",
                DialogWorkOptions::Open(keld_native::dialog::OpenDialogOptions {
                    filters: vec![keld_native::dialog::FileDialogFilter {
                        name: "Widened".to_owned(),
                        extensions: vec!["xml;txt".to_owned()],
                    }],
                    ..default_open()
                }),
            ),
        ] {
            {
                let mut current = router.current.lock().expect("current generation");
                let active = current.as_mut().expect("active writer");
                router
                    .admit_dialog_effect(
                        active,
                        &dialog,
                        CorrelationId(corr),
                        super::super::tests::next_operation_sequence(),
                        Some(WindowRef {
                            id: WindowId(1),
                            incarnation: WindowGeneration(1),
                        }),
                        options,
                    )
                    .expect("correlated refusal");
                assert_eq!(active.dialog_nonce_high_water, 0);
            }
            let (header, body) = read_frame(&mut peer).expect("actual refusal");
            assert_eq!(
                (header.kind, header.corr),
                (FrameKind::Err, CorrelationId(corr))
            );
            assert_eq!(
                decode::<CallError>(&body).expect("typed refusal").code,
                code
            );
        }
        assert!(dialog.fully_drained());
        assert!(wake.try_recv().is_err());
    }

    /// Spec AC-5 (C): an initial checkbox state without a label is refused by
    /// the shared validator with 009 before any reservation or Tao wake.
    #[cfg(windows)]
    #[test]
    fn windows_message_checkbox_state_without_a_label_is_refused_before_reservation() {
        let (mut router, mut peer, _guardian, _window) = initial_ready_router_with_window_loop();
        router.windows = Some(Arc::new(Mutex::new(WindowSession::new(true))));
        let (dialog, wake, _manifest) =
            super::super::tests::with_manifest(r#"{"app":{"system":["dialog"]}}"#);
        let dialog = Arc::new(dialog);
        router.dialog = Some(Arc::clone(&dialog));
        peer.set_app_link_deadlines(Some(Duration::from_secs(5)))
            .expect("bounded observation");
        let caller = {
            let current = router.current.lock().expect("current generation");
            let active = current.as_ref().expect("active writer");
            PrimaryCallerContext {
                attempt: active.attempt,
                identity: active.identity,
                reader_stop: Arc::clone(&active.reader_stop),
            }
        };
        for (corr, label) in [(721, None), (722, Some(String::new()))] {
            let payload = keld_ipc::codec::encode(&keld_native::dialog::DialogRequestV1::Message {
                nonce: super::super::tests::next_operation_sequence(),
                parent: Some(WindowRef {
                    id: WindowId(1),
                    incarnation: WindowGeneration(1),
                }),
                options: keld_native::dialog::MessageOptions {
                    checkbox_label: label,
                    checkbox_checked: Some(true),
                    ..super::super::tests::options()
                },
            })
            .expect("encodable request");
            router
                .dispatch_dialog(&caller, CorrelationId(corr), &payload)
                .expect("correlated refusal");
            let (header, body) = read_frame(&mut peer).expect("actual refusal");
            assert_eq!(
                (header.kind, header.corr),
                (FrameKind::Err, CorrelationId(corr))
            );
            assert_eq!(
                decode::<CallError>(&body).expect("typed refusal").code,
                "KELD-NATIVE-009"
            );
        }
        assert!(dialog.fully_drained());
        assert!(wake.try_recv().is_err());
    }

    #[test]
    fn invalid_supplied_parent_returns_011_without_reserving_dialog() {
        let (mut router, mut peer, _guardian, _window) = initial_ready_router_with_window_loop();
        let (dialog, wake, _manifest) =
            super::super::tests::with_manifest(r#"{"app":{"system":["dialog"]}}"#);
        router.windows = Some(Arc::new(Mutex::new(WindowSession::new(true))));
        peer.set_app_link_deadlines(Some(Duration::from_secs(5)))
            .expect("bounded observation");
        // On Windows, Message, filtered Open and a drive-rooted Save pass the
        // adapter gate and reach the parent check.
        let admitted = if cfg!(windows) {
            vec![
                DialogWorkOptions::Message(super::super::tests::options()),
                DialogWorkOptions::Open(default_open()),
                DialogWorkOptions::Open(keld_native::dialog::OpenDialogOptions {
                    default_path: Some("C:\\fixture".to_owned()),
                    filters: vec![keld_native::dialog::FileDialogFilter {
                        name: "Diagrams".to_owned(),
                        extensions: vec!["drawio".to_owned()],
                    }],
                    ..default_open()
                }),
                DialogWorkOptions::Save(keld_native::dialog::SaveDialogOptions {
                    default_path: Some("C:\\fixture\\x.xml".to_owned()),
                    filters: Vec::new(),
                    security_scoped_bookmarks: false,
                }),
            ]
        } else {
            vec![DialogWorkOptions::Message(super::super::tests::options())]
        };
        for (corr, options) in (701..).zip(admitted) {
            let correlation = CorrelationId(corr);
            {
                let mut current = router.current.lock().expect("current generation");
                let active = current.as_mut().expect("active writer");
                router
                    .admit_dialog_effect(
                        active,
                        &dialog,
                        correlation,
                        super::super::tests::next_operation_sequence(),
                        Some(WindowRef {
                            id: WindowId(1),
                            incarnation: WindowGeneration(1),
                        }),
                        options,
                    )
                    .expect("correlated refusal");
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
        }
        assert!(dialog.fully_drained());
        assert!(wake.try_recv().is_err());
    }
}
