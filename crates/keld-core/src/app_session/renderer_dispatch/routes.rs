//! Existing source progress joins the original Window facts and transfers paid
//! route controls. No public launch or renderer DATA operation is enabled here.
use super::super::renderer_role::ROUTE_CONTROL_ACCOUNTED_BYTES;
use super::super::{HostAppError, PrimaryCallerContext, PrimaryRouterHandle, app_detail};
use keld_wv::renderer_bridge::RendererBridgeOutcome;
use std::sync::{Arc, atomic::Ordering};

impl PrimaryRouterHandle {
    pub(in crate::app_session) fn service_renderer_routes(&self) -> Result<(), HostAppError> {
        let Some(windows) = self.windows.as_ref() else {
            return Ok(());
        };
        let outcomes = {
            let _transition = self.shutdown.transition_guard();
            let current = self
                .current
                .lock()
                .map_err(|_| app_detail("renderer route", "current owner lock poisoned"))?;
            let caller = current
                .as_ref()
                .filter(|active| {
                    self.shutdown.is_running()
                        && active.identity.is_primary()
                        && !active.reader_stop.load(Ordering::Acquire)
                })
                .map(|active| PrimaryCallerContext {
                    identity: active.identity,
                    attempt: active.attempt,
                    reader_stop: Arc::clone(&active.reader_stop),
                });
            let mut windows = windows
                .lock()
                .map_err(|_| app_detail("renderer route", "Window Registry lock poisoned"))?;
            let Some(compat) = windows.compat().cloned() else {
                return Ok(());
            };
            let Some(outcomes) = compat.renderer_outcomes() else {
                return Ok(());
            };
            while let Some(route) = windows.next_native_route(caller.as_ref()) {
                let scope = self.renderer_role_scope(&route.caller).ok_or_else(|| {
                    app_detail("renderer route", "original Runtime owner is absent")
                })?;
                let retained = outcomes.retain_route(|| {
                    let charge = compat.reserve_native_control(
                        route.window,
                        1,
                        ROUTE_CONTROL_ACCOUNTED_BYTES,
                    )?;
                    let (role, retirement) =
                        scope.for_route(route.window, route.document.clone(), !route.ready);
                    Some(RendererBridgeOutcome::RouteState {
                        webview: route.document.stamp().view(),
                        navigation: u64::from(route.document.stamp().observed_generation()),
                        ready: route.ready,
                        role,
                        retirement,
                        control: Some(charge),
                    })
                })?;
                if !retained {
                    break;
                }
                windows.native_route_retained(&route);
            }
            outcomes
        };
        // No canonical guard survives a native wake.
        outcomes.flush()
    }
}
