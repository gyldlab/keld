//! Actual reader EOF/connection-loss facts keep their captured caller through
//! the existing direct owner. They never claim a physical write outcome.

use std::io;
use std::sync::mpsc;
use std::time::Instant;

mod initial;
pub(super) use initial::PendingInitialReadFailure;

use super::primary_writer::FailureDisposition;
use super::{
    DirectPrimaryOwnerCommand, HostAppError, PrimaryCallerContext, PrimaryRouterHandle, app_detail,
    append_app_cleanup, receive_direct_owner_reply_until, with_primary_caller_locked,
};

pub(super) struct PrimaryReadFailure {
    caller: PrimaryCallerContext,
    kind: io::ErrorKind,
    deadline: Instant,
}
impl PrimaryReadFailure {
    /// Called only from the actual reader's existing connection-loss branch.
    /// Protocol/Guard refusals are not reclassified as recoverable EOF.
    pub(super) fn observed(caller: &PrimaryCallerContext, kind: io::ErrorKind) -> Option<Self> {
        matches!(
            kind,
            io::ErrorKind::UnexpectedEof
                | io::ErrorKind::ConnectionReset
                | io::ErrorKind::ConnectionAborted
        )
        .then(|| Self {
            caller: caller.clone(),
            kind,
            deadline: Instant::now() + super::DIRECT_PRIMARY_OWNER_REPLY_DEADLINE,
        })
    }
}

impl PrimaryRouterHandle {
    pub(in crate::app_session) fn report_primary_read_failure(
        &self,
        failure: PrimaryReadFailure,
    ) -> Result<(), HostAppError> {
        // This is the same pending-Ready owner/wait. It rechecks the exact caller
        // after every wait and never lets an old reader latch a successor's Ready.
        self.latch_ready_writer_failure_for(&failure.caller);
        let deadline = failure.deadline;
        let (reply, response) = mpsc::sync_channel(1);
        self.guardian
            .command_tx
            .send(DirectPrimaryOwnerCommand::FailPrimaryReader(failure, reply))
            .map_err(|_| app_detail("primary reader recovery", "primary owner stopped"))?;
        receive_direct_owner_reply_until(&response, "primary reader recovery", false, deadline)
    }

    /// The actual supervisor request and pending Echo settlement occur inside
    /// the same final exact-caller cut. No numeric producer precheck is authority.
    pub(in crate::app_session) fn apply_primary_read_failure(
        &self,
        failure: &PrimaryReadFailure,
        restart: impl FnOnce(u32),
    ) -> Result<FailureDisposition, String> {
        if !matches!(
            failure.kind,
            io::ErrorKind::UnexpectedEof
                | io::ErrorKind::ConnectionReset
                | io::ErrorKind::ConnectionAborted
        ) {
            return Err(String::from(
                "reader failure is not an actual connection-loss kind",
            ));
        }
        let mut restart = Some(restart);
        let mut disposition = FailureDisposition::Ignored;
        with_primary_caller_locked(&self.current, &self.shutdown, &failure.caller, |_| {
            if Instant::now() >= failure.deadline {
                return Err(app_detail(
                    "primary reader recovery",
                    "the original connection-loss deadline expired",
                ));
            }
            self.fail_pending_echo_for_attempt(
                failure.caller.attempt,
                "application call ended because its original app link disconnected",
            )?;
            if let Some(restart) = restart.take() {
                restart(failure.caller.attempt);
            }
            disposition = FailureDisposition::RestartRequested;
            Ok(())
        })
        .map_err(|error| error.to_string())?;
        Ok(disposition)
    }

    /// Late reader cleanup cannot clear B's Echo or send a global Fatal using
    /// A's equal numeric attempt. Only the frame outcome participates in that
    /// decision; the reader's own retirement cleanup always reaches its join.
    pub(in crate::app_session) fn finish_primary_reader_result(
        &self,
        caller: &PrimaryCallerContext,
        result: Result<(), HostAppError>,
        retirement: Result<(), HostAppError>,
    ) -> Result<(), HostAppError> {
        let Err(primary) = result else {
            return retirement;
        };
        let mut owned = false;
        let cleanup = with_primary_caller_locked(&self.current, &self.shutdown, caller, |_| {
            owned = true;
            let pending = self.fail_pending_echo_for_attempt(
                caller.attempt,
                "application call ended with its original primary reader",
            );
            let _ = self.window_commands.send(keld_wv::AppWindowCommand::Fatal);
            pending
        });
        if !owned && cleanup.is_ok() && self.shutdown.is_running() {
            return retirement;
        }
        Err(append_app_cleanup(primary, [cleanup, retirement]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_session::{
        PrimaryReader, PrimaryRouter,
        tests::{initial_ready_router_with_window_loop, primary_test_stream_pair},
    };
    use std::sync::Arc;
    use std::time::Duration;

    fn current_caller(handle: &PrimaryRouterHandle) -> PrimaryCallerContext {
        let current = handle.current.lock().expect("original generation");
        let active = current.as_ref().expect("original active");
        PrimaryCallerContext {
            attempt: active.attempt,
            identity: active.identity,
            reader_stop: Arc::clone(&active.reader_stop),
        }
    }

    #[test]
    fn retired_reader_join_reports_owned_cleanup_without_signaling_the_successor() {
        let (handle, _old_pipe, owner_commands, ui) = initial_ready_router_with_window_loop();
        let caller = current_caller(&handle);
        handle
            .retire_generation(1)
            .expect("retire original generation");
        let (stream, _successor_pipe) = primary_test_stream_pair();
        handle
            .install_generation(2, stream)
            .expect("install successor");
        let ordinary = || app_detail("recorded reader result", "original reader ended");
        assert!(
            handle
                .finish_primary_reader_result(&caller, Err(ordinary()), Ok(()))
                .is_ok()
        );
        let (settled, observe) = mpsc::sync_channel(1);
        let reader_handle = handle.clone();
        let reader: PrimaryReader = std::thread::spawn(move || {
            // Existing diagnostic values exercise result routing without changing
            // either generation's transport or native state.
            let cleanup = app_detail("retained cleanup phase", "original source diagnostic");
            let result =
                reader_handle.finish_primary_reader_result(&caller, Err(ordinary()), Err(cleanup));
            settled.send(()).expect("observer present");
            result
        });
        handle
            .readers
            .lock()
            .expect("retained readers")
            .insert(1, reader);
        observe
            .recv_timeout(Duration::from_secs(3))
            .expect("reader completed while B is current");
        assert!(handle.is_current(2));
        assert!(matches!(ui.try_recv(), Err(mpsc::TryRecvError::Empty)));
        assert!(matches!(
            owner_commands.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
        let router = PrimaryRouter {
            handle,
            primary_writer_worker: None,
            fs_worker: None,
        };
        let failure = router
            .shutdown()
            .expect_err("router join must retain the original cleanup diagnostic");
        assert_eq!(failure.phase, "retained cleanup phase");
        assert_eq!(failure.detail, "original source diagnostic");
    }
    #[test]
    fn accepted_shutdown_keeps_the_frame_result_and_appends_its_cleanup_once() {
        let (handle, _pipe, _commands, ui) = initial_ready_router_with_window_loop();
        let caller = current_caller(&handle);
        assert!(
            handle
                .shutdown
                .claim(crate::app_session::SESSION_LIFECYCLE_QUIT)
        );
        let primary = app_detail("accepted reader phase", "original frame report");
        let cleanup = app_detail("accepted cleanup phase", "retirement report");
        let error = handle
            .finish_primary_reader_result(&caller, Err(primary), Err(cleanup))
            .expect_err("accepted shutdown preserves both diagnostics");
        assert_eq!(error.phase, "accepted reader phase");
        assert_eq!(error.detail.matches("original frame report").count(), 1);
        assert_eq!(error.detail.matches("retirement report").count(), 1);
        assert!(matches!(ui.try_recv(), Err(mpsc::TryRecvError::Empty)));
    }
}
