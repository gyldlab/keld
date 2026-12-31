//! GH-1189 AC-10 witness: how many `WebView2` callbacks are on this UI
//! thread's stack. Every Keld `WebView2` handler holds a [`Callback`] for its
//! body; native modal entry records the depth it saw. Outside debug
//! `profile-test-hooks` builds [`Callback`] is an empty value with no `Drop`,
//! so the release build carries nothing.
#![forbid(unsafe_code)]

#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
use std::cell::Cell;

#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    static LAST_ENTRY: Cell<Option<u32>> = const { Cell::new(None) };
}

/// One `WebView2` callback body in progress on this thread.
#[must_use = "the callback depth lasts while this value lives"]
pub(super) struct Callback(());

impl Callback {
    #[inline]
    pub(super) fn enter() -> Self {
        #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
        DEPTH.set(DEPTH.get().saturating_add(1));
        Self(())
    }
}

#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
impl Drop for Callback {
    fn drop(&mut self) {
        DEPTH.set(DEPTH.get().saturating_sub(1));
    }
}

/// Record the depth at native modal entry. It must be 0: the modal is
/// entered from Tao's outer hook, after every `WebView2` callback returned.
#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
pub(super) fn modal_entry() {
    let depth = DEPTH.get();
    LAST_ENTRY.set(Some(depth));
    if super::t2_test_observation::enabled() {
        eprintln!("KELD_GH1189_MODAL_ENTRY callback_depth={depth}");
    }
}

/// The depth the last modal entry on this thread saw.
#[cfg(all(test, feature = "profile-test-hooks", debug_assertions))]
pub(super) fn last_modal_entry() -> Option<u32> {
    LAST_ENTRY.get()
}
