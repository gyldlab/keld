//! GH-1189: a modal dialog's loop sends `WM_ENTERIDLE` to its owner each time
//! its queue empties. Tao 0.37.2 answers every message to its window with an
//! internal paint of its thread target, which wakes the loop again, so the UI
//! thread spins a full core for as long as the dialog is open. While a native
//! dialog's `Show` is on the stack, [`IdleQuiet`] answers only that message on
//! the owner itself, as `DefWindowProc` would, and passes every other one on.

use std::marker::PhantomData;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{WM_ENTERIDLE, WM_NCDESTROY};

/// This module's subclass id on the owner; the proc pointer also keys it.
const SUBCLASS_ID: usize = 0x1189;

/// Swallows `WM_ENTERIDLE` on one owner window until dropped. Not `Send`: the
/// subclass belongs to the owner's thread, which is the thread that drops it.
pub(super) struct IdleQuiet {
    owner: HWND,
    _thread: PhantomData<*const ()>,
}

impl IdleQuiet {
    /// Subclass `owner` for the duration of a dialog's `Show`. `None` when
    /// Windows refuses, for example for a window of another thread; the
    /// dialog then runs as before.
    #[allow(unsafe_code, reason = "GH1189 SetWindowSubclass on the dialog owner")]
    pub(super) fn install(owner: HWND) -> Option<Self> {
        // SAFETY: `quiet` is a `'static` subclass proc that reads no reference
        // data. SetWindowSubclass fails for a window of another thread or an
        // invalid one, and then nothing is installed. Core presents at most one
        // native dialog at a time (one active custody slot), so guards never
        // nest; a nested install would only replace this same entry and an
        // early drop would remove it, never touch memory.
        // https://learn.microsoft.com/windows/win32/api/commctrl/nf-commctrl-setwindowsubclass
        let installed = unsafe { SetWindowSubclass(owner, Some(quiet), SUBCLASS_ID, 0) };
        installed.as_bool().then_some(Self {
            owner,
            _thread: PhantomData,
        })
    }
}

impl Drop for IdleQuiet {
    #[allow(
        unsafe_code,
        reason = "GH1189 RemoveWindowSubclass on the dialog owner"
    )]
    fn drop(&mut self) {
        // SAFETY: on the thread that installed it (the guard is not `Send`).
        // It removes only this proc and id, and its result is ignored: when
        // `quiet` already removed the entry at WM_NCDESTROY, or the handle is
        // gone or reused, nothing matches and the call changes nothing.
        // https://learn.microsoft.com/windows/win32/api/commctrl/nf-commctrl-removewindowsubclass
        let _ = unsafe { RemoveWindowSubclass(self.owner, Some(quiet), SUBCLASS_ID) };
    }
}

/// `DefWindowProc` returns 0 for `WM_ENTERIDLE` and does nothing else.
fn swallows(message: u32) -> bool {
    message == WM_ENTERIDLE
}

#[allow(unsafe_code, reason = "GH1189 the owner's subclass proc")]
unsafe extern "system" fn quiet(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if swallows(message) {
        return LRESULT(0);
    }
    if message == WM_NCDESTROY {
        // SAFETY: on the owner's thread, inside this proc's own call, as
        // Microsoft's "Subclassing Controls" requires before the window goes.
        // https://learn.microsoft.com/windows/win32/controls/subclassing-overview
        let _ = unsafe { RemoveWindowSubclass(window, Some(quiet), SUBCLASS_ID) };
    }
    // SAFETY: Windows calls this proc only on the owner's thread, inside its
    // subclass chain, with the message's own arguments, which pass on as is.
    // https://learn.microsoft.com/windows/win32/api/commctrl/nf-commctrl-defsubclassproc
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

#[cfg(test)]
#[path = "windows_idle/tests.rs"]
mod tests;
