//! Route eligibility joins the existing Registry with completed subscriptions.
use super::{PrimaryCallerContext, WindowOwner, WindowSession};
use crate::app_session::window_registry::NativeRouteChange;
use keld_ipc::window::WindowRef;
use keld_wv::renderer_contract::CheckedNativeDocumentLease;

impl WindowSession {
    #[cfg(all(test, keld_core_native_renderer_main))]
    pub(in crate::app_session) fn native_route_observation_for_test(
        &self,
        caller: &PrimaryCallerContext,
        window: WindowRef,
        document: &CheckedNativeDocumentLease,
    ) -> Option<(bool, bool)> {
        self.registry
            .native_route_observation_for_test(caller, window, document)
    }

    pub(in crate::app_session) fn native_route_is_ready(
        &self,
        caller: &PrimaryCallerContext,
        window: WindowRef,
        document: &CheckedNativeDocumentLease,
    ) -> bool {
        let owner = WindowOwner::new(caller.identity, caller.attempt);
        self.compat.is_some()
            && self.subscribed == Some(owner)
            && self.compat_subscribed == Some(owner)
            && self
                .registry
                .native_route_is_joined(caller, window, document)
    }

    pub(in crate::app_session) fn next_native_route(
        &mut self,
        current: Option<&PrimaryCallerContext>,
    ) -> Option<NativeRouteChange> {
        let subscribed = self
            .compat
            .as_ref()
            .and(self.compat_subscribed)
            .filter(|owner| self.subscribed == Some(*owner));
        self.registry.next_native_route(current, subscribed)
    }

    pub(in crate::app_session) fn native_route_retained(&mut self, route: &NativeRouteChange) {
        self.registry.native_route_retained(route);
    }

    pub(in crate::app_session) fn native_route_retirement_matches(
        &self,
        caller: &PrimaryCallerContext,
        window: WindowRef,
        document: &CheckedNativeDocumentLease,
    ) -> bool {
        self.compat.is_some()
            && self
                .registry
                .native_route_retirement_matches(caller, window, document)
    }
}

impl WindowSession {
    pub(in crate::app_session) fn native_delivery_route(
        &self,
        caller: &PrimaryCallerContext,
        view: keld_wv::WebviewId,
    ) -> Option<crate::app_session::window_registry::NativeDeliveryRoute> {
        let route = self.registry.native_delivery_route(caller, view)?;
        self.native_route_is_ready(caller, route.window, &route.document)
            .then_some(route)
    }
}

impl WindowSession {
    pub(in crate::app_session) fn compat_call_subscribed(
        &self,
        caller: &PrimaryCallerContext,
    ) -> bool {
        self.compat.is_some()
            && self.compat_subscribed == Some(WindowOwner::new(caller.identity, caller.attempt))
    }
}
