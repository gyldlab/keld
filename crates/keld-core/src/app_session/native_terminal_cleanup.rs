//! One ordered Mac session cleanup, encompassing the `WebView` result and the
//! four actual Core owners. `AppKit` is not an authority here. In particular,
//! a reserved lifecycle Quit and its normal app reply do not reach this cut.

use super::{
    AppWindowCommand, GuardianOwner, HostAppError, PrimaryRouter, RendererDispatch, WvError,
    app_detail, join_renderer_dispatch,
};
use std::{sync::mpsc::Sender, thread::JoinHandle};

/// Concrete movable ownership of the *actual* Core tail, not a precomputed
/// status or a native permission. Construct after startup, before the native
/// loop. Execute only after the existing main custody check; an unproved
/// return transfers these same fields into the existing fatal custodian.
/// AppKit/presentation/profile owners remain on main. Guard and origin
/// custody are retained by the surrounding session frame.
pub(super) struct CoreTailOwners {
    pub(super) window_commands: Sender<AppWindowCommand>,
    pub(super) coordinator: JoinHandle<Result<(), HostAppError>>,
    pub(super) router: PrimaryRouter,
    pub(super) renderer: RendererDispatch,
    pub(super) guardian: GuardianOwner,
}

// Compile-check the actual ownership boundary rather than proving Send using
// a substitute fixture. Neither main-thread handles nor borrowed UI services
// belong to this bundle. This assertion creates no worker or native authority.
const _: fn() = || {
    fn require_send<T: Send>() {}
    require_send::<CoreTailOwners>();
    require_send::<NativeTerminalCleanup<WvError, HostAppError>>();
};

impl CoreTailOwners {
    /// Consume every actual owner in the pre-existing cleanup order, preserving
    /// the complete result. This method has no `AppKit` side effect or reply.
    pub(super) fn run(
        self,
        window_result: Result<(), WvError>,
    ) -> NativeTerminalCleanup<WvError, HostAppError> {
        let Self {
            window_commands,
            coordinator,
            router,
            renderer,
            guardian,
        } = self;
        run_native_terminal_cleanup(
            window_result,
            || drop(window_commands),
            || {
                coordinator
                    .join()
                    .map_err(|_| app_detail("window event coordinator", "thread panicked"))
                    .and_then(std::convert::identity)
            },
            || router.shutdown(),
            || join_renderer_dispatch(renderer),
            || guardian.shutdown(),
        )
    }
}

/// Fold actual ordinary cleanup results in the existing precedence order.
/// An error here is not a native decision or a successful drain receipt.
pub(super) fn fold_ordinary_results(
    cleanup: NativeTerminalCleanup<WvError, HostAppError>,
) -> Result<(), HostAppError> {
    let (
        window_result,
        [
            event_result,
            router_result,
            renderer_result,
            guardian_result,
        ],
    ) = cleanup.into_results();

    match window_result {
        Err(source @ WvError::Navigate(_)) => {
            let primary = super::app_webview_error("initial navigation", &source);
            Err(super::collapse_app_failures(
                &primary,
                [
                    guardian_result,
                    renderer_result,
                    router_result,
                    event_result,
                ],
            ))
        }
        result => super::collapse_app_results([
            result.map_err(|source| super::app_webview_error("macOS app window", &source)),
            event_result,
            router_result,
            renderer_result,
            guardian_result,
        ]),
    }
}

/// These values carry the real owner results, not observations of request
/// delivery, success strings, or "worker is probably gone" flags.
pub(super) struct NativeTerminalCleanup<W, E> {
    window: Result<(), W>,
    owners: [Result<(), E>; 4],
}

impl<W, E> NativeTerminalCleanup<W, E> {
    pub(super) fn into_results(self) -> (Result<(), W>, [Result<(), E>; 4]) {
        (self.window, self.owners)
    }
}

pub(super) fn run_native_terminal_cleanup<W, E>(
    window: Result<(), W>,
    retire_window_commands: impl FnOnce(),
    join_event_coordinator: impl FnOnce() -> Result<(), E>,
    close_router: impl FnOnce() -> Result<(), E>,
    join_renderer_dispatch: impl FnOnce() -> Result<(), E>,
    retire_guardian: impl FnOnce() -> Result<(), E>,
) -> NativeTerminalCleanup<W, E> {
    retire_window_commands();
    // Invoke each owner even after earlier errors. The caller preserves its
    // existing failure precedence, including the navigation-specific order.
    let coordinator = join_event_coordinator();
    let router = close_router();
    let renderer = join_renderer_dispatch();
    let guardian = retire_guardian();
    NativeTerminalCleanup {
        window,
        owners: [coordinator, router, renderer, guardian],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed_owner_results(window: WvError) -> NativeTerminalCleanup<WvError, HostAppError> {
        run_native_terminal_cleanup(
            Err(window),
            || {},
            || Err(app_detail("component coordinator", "coordinator-fault")),
            || Err(app_detail("component router", "router-fault")),
            || Err(app_detail("component renderer", "renderer-fault")),
            || Err(app_detail("component guardian", "guardian-fault")),
        )
    }

    fn assert_order(detail: &str, ordered: &[&str]) {
        let offsets: Vec<_> = ordered
            .iter()
            .map(|label| detail.find(label).expect(label))
            .collect();
        assert!(offsets.windows(2).all(|pair| pair[0] < pair[1]), "{detail}");
    }

    #[test]
    fn ordinary_result_fold_keeps_navigation_specific_precedence() {
        let error = fold_ordinary_results(failed_owner_results(WvError::Navigate(String::from(
            "navigation-fault",
        ))))
        .expect_err("all owner failures remain visible");
        assert_order(
            &error.detail,
            &[
                "navigation-fault",
                "guardian-fault",
                "renderer-fault",
                "router-fault",
                "coordinator-fault",
            ],
        );
    }

    #[test]
    fn ordinary_result_fold_keeps_normal_cleanup_precedence() {
        let error = fold_ordinary_results(failed_owner_results(WvError::EventLoop(String::from(
            "window-fault",
        ))))
        .expect_err("all owner failures remain visible");
        assert_order(
            &error.detail,
            &[
                "window-fault",
                "coordinator-fault",
                "router-fault",
                "renderer-fault",
                "guardian-fault",
            ],
        );
    }

    #[test]
    fn ordinary_result_fold_accepts_only_clean_owner_results() {
        let outcome =
            run_native_terminal_cleanup(Ok(()), || {}, || Ok(()), || Ok(()), || Ok(()), || Ok(()));
        assert!(fold_ordinary_results(outcome).is_ok());
    }
}
