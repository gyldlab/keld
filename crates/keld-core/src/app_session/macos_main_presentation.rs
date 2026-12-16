//! The actual Core presentation owners for one main-thread macOS session.
//! The existing window loop invokes this service. It grants no new lifecycle
//! decision, permission or native termination authority.

use super::{HostAppError, PrimaryRouterHandle, WvError, app_detail, dialog_session, menu_router};
use keld_ipc::IpcError;
use keld_native::dialog::macos_message::MacMessageParent;
use keld_wv::WebviewId;
use objc2::{MainThreadMarker, rc::Retained};
use std::time::Instant;

pub(super) struct MacMainPresentationOwners {
    pub(super) auth: keld_native::auth::AsMainOwner,
    pub(super) dialog: Option<dialog_session::DialogMainOwner>,
    pub(super) menu: Option<menu_router::MenuMainOwner>,
    pub(super) first_failure: Option<HostAppError>,
}

impl MacMainPresentationOwners {
    // Preserve the original ordered main service and its actual first failure.
    // The router is borrowed per turn, never retained or cloned by this owner.
    pub(super) fn drive(
        &mut self,
        router: &PrimaryRouterHandle,
        main_thread: MainThreadMarker,
        anchor: &mut dyn FnMut() -> Option<Retained<MacMessageParent>>,
        dialog_parent: &mut dyn FnMut(WebviewId) -> Option<Retained<MacMessageParent>>,
        request_close: &mut dyn FnMut(&MacMessageParent) -> Result<(), WvError>,
        stopping: bool,
    ) -> Result<(bool, Option<Instant>), WvError> {
        if let Err(error) = router.window_main_owner_stopping(stopping) {
            let detail = error.to_string();
            self.first_failure.get_or_insert(error);
            return Err(WvError::EventLoop(detail));
        }
        let stop_scope = router.prepare_auth_presentation_drive(stopping);
        let (auth_drained, auth_deadline) =
            match self.auth.drive(main_thread, &mut |_| anchor(), stop_scope) {
                keld_native::auth::AsMainProgress::Pending { next_deadline } => {
                    (false, next_deadline)
                }
                keld_native::auth::AsMainProgress::Drained => (true, None),
                keld_native::auth::AsMainProgress::Unproved { fault, .. } => {
                    self.first_failure.get_or_insert_with(|| {
                        app_detail("auth presentation custody", format!("{fault:?}"))
                    });
                    return Err(WvError::EventLoop(format!(
                        "native presentation custody unproved: {fault:?}"
                    )));
                }
            };
        let (dialog_drained, dialog_deadline) = if let Some(dialog) = &mut self.dialog {
            dialog
                .drive(main_thread, dialog_parent, stopping)
                .map_err(|error| {
                    let detail = error.to_string();
                    self.first_failure.get_or_insert(error);
                    WvError::EventLoop(detail)
                })?
        } else {
            (true, None)
        };
        if let Some(menu) = &mut self.menu {
            let menu_close: &mut keld_native::menu::macos::MenuCloseRequest<'_> = &mut |window| {
                request_close(window).map_err(|_| IpcError::Protocol {
                    detail: "menu Close requires the current registry-owned focused window",
                })
            };
            menu.drive(router, menu_close, stopping).map_err(|error| {
                let detail = error.to_string();
                self.first_failure.get_or_insert(error);
                WvError::EventLoop(detail)
            })?;
        }
        Ok((
            auth_drained && dialog_drained,
            match (auth_deadline, dialog_deadline) {
                (Some(auth), Some(dialog)) => Some(auth.min(dialog)),
                (auth, dialog) => auth.or(dialog),
            },
        ))
    }
}
