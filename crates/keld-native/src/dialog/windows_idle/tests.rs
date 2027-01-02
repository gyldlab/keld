#![allow(
    unsafe_code,
    reason = "test-owned message-only window and its counting subclass"
)]

use std::cell::Cell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_MESSAGE, IsWindow, SendMessageW, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_ENTERIDLE, WM_NCDESTROY, WM_USER,
};
use windows::core::w;

use super::{IdleQuiet, SUBCLASS_ID, quiet};

thread_local! {
    static SEEN: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
    /// Whether the guard was still installed when `WM_NCDESTROY` reached `count`.
    static GUARD_AT_NCDESTROY: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Stands in for Tao's window procedure: counts what reaches the owner.
unsafe extern "system" fn count(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        // SAFETY: this thread's window, inside its own subclass chain.
        // Removal succeeds only if the guard is still installed (which then
        // also removes it); `GetWindowSubclass` is exported only by ordinal.
        let guarded = unsafe { RemoveWindowSubclass(window, Some(quiet), SUBCLASS_ID) };
        GUARD_AT_NCDESTROY.with(|seen| seen.set(Some(guarded.as_bool())));
    }
    SEEN.with(|seen| {
        let (idle, other) = seen.get();
        seen.set(match message {
            WM_ENTERIDLE => (idle + 1, other),
            WM_USER => (idle, other + 1),
            _ => (idle, other),
        });
    });
    // SAFETY: called by Windows on this thread inside the subclass chain.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// A message-only window owned by this test thread, with `count` below the
/// guard in its subclass chain.
struct Owner(HWND);

impl Owner {
    fn new() -> Self {
        // SAFETY: a system class, a message-only parent and no create data.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!(""),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }
        .expect("message-only window");
        // SAFETY: the window belongs to this thread; `count` is `'static`.
        assert!(unsafe { SetWindowSubclass(window, Some(count), 1, 0) }.as_bool());
        Self(window)
    }

    /// (`WM_ENTERIDLE`, `WM_USER`) seen by the owner after sending one of each.
    fn deliver(&self) -> (u32, u32) {
        SEEN.with(|seen| seen.set((0, 0)));
        // SAFETY: same-thread sends to a live window this test owns.
        unsafe {
            SendMessageW(self.0, WM_ENTERIDLE, None, None);
            SendMessageW(self.0, WM_USER, None, None);
        }
        SEEN.with(Cell::get)
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: this thread's window and subclass, removed once.
        unsafe {
            let _ = RemoveWindowSubclass(self.0, Some(count), 1);
            let _ = DestroyWindow(self.0);
        }
    }
}

fn early_return(owner: HWND) -> Result<(), &'static str> {
    let _quiet = IdleQuiet::install(owner).ok_or("not installed")?;
    Err("Show failed")
}

#[test]
fn the_guard_swallows_only_enter_idle_and_is_removed_on_every_exit() {
    let owner = Owner::new();
    assert_eq!(owner.deliver(), (1, 1), "no guard: both messages arrive");

    let quiet = IdleQuiet::install(owner.0).expect("same-thread owner");
    assert_eq!(
        owner.deliver(),
        (0, 1),
        "the guard swallows only WM_ENTERIDLE"
    );
    drop(quiet);
    assert_eq!(owner.deliver(), (1, 1), "drop removes the guard");

    assert_eq!(early_return(owner.0), Err("Show failed"));
    assert_eq!(owner.deliver(), (1, 1), "an early return removes the guard");

    let unwound = std::panic::catch_unwind(|| {
        let _quiet = IdleQuiet::install(owner.0).expect("same-thread owner");
        panic!("Show unwound");
    });
    assert!(unwound.is_err());
    assert_eq!(owner.deliver(), (1, 1), "unwinding removes the guard");
}

#[test]
fn destroying_the_owner_under_a_live_guard_then_dropping_it_is_harmless() {
    let owner = Owner::new();
    let guard = IdleQuiet::install(owner.0).expect("same-thread owner");
    GUARD_AT_NCDESTROY.with(|seen| seen.set(None));
    // SAFETY: this thread's window; `quiet` removes itself at WM_NCDESTROY.
    unsafe { DestroyWindow(owner.0) }.expect("destroy the owner");
    // SAFETY: a read of a handle value this test created.
    assert!(!unsafe { IsWindow(Some(owner.0)) }.as_bool());
    // `count` sits below the guard, so it sees WM_NCDESTROY after the guard ran.
    assert_eq!(
        GUARD_AT_NCDESTROY.with(Cell::get),
        Some(false),
        "the guard removes itself at WM_NCDESTROY"
    );
    drop(guard);
}

#[test]
fn another_thread_cannot_install_the_guard() {
    let owner = Owner::new();
    let raw = owner.0.0 as isize;
    let installed = std::thread::spawn(move || IdleQuiet::install(HWND(raw as _)).is_some())
        .join()
        .expect("join");
    assert!(!installed, "Windows refuses a subclass across threads");
    assert_eq!(owner.deliver(), (1, 1));
}
