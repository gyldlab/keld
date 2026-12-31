//! The `user32.dll` DPI and input imports, and the one `dwmapi.dll` read, that
//! the native stimuli use. Main's `windows-sys` line enables none of
//! `Win32_UI_HiDpi`, `Win32_UI_Input_KeyboardAndMouse` or `Win32_Graphics_Dwm`;
//! these copy windows-sys 0.61.2's declarations, ABI and values exactly, so no
//! manifest feature changes.
#![allow(
    non_camel_case_types,
    non_snake_case,
    clippy::upper_case_acronyms,
    reason = "mirror the windows-sys Win32 names so call sites keep their spelling"
)]

use std::ffi::c_void;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::SYSTEM_METRICS_INDEX;
use windows_sys::core::{BOOL, HRESULT};

pub(crate) type DPI_AWARENESS_CONTEXT = *mut c_void;
pub(crate) const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: DPI_AWARENESS_CONTEXT =
    -4_isize as DPI_AWARENESS_CONTEXT;

pub(crate) type MOUSE_EVENT_FLAGS = u32;
pub(crate) const INPUT_MOUSE: u32 = 0;
pub(crate) const MOUSEEVENTF_MOVE: MOUSE_EVENT_FLAGS = 1;
pub(crate) const MOUSEEVENTF_LEFTDOWN: MOUSE_EVENT_FLAGS = 2;
pub(crate) const MOUSEEVENTF_LEFTUP: MOUSE_EVENT_FLAGS = 4;
pub(crate) const VK_LBUTTON: u16 = 1;
pub(crate) const DWMWA_CAPTION_BUTTON_BOUNDS: u32 = 5;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct MOUSEINPUT {
    pub(crate) dx: i32,
    pub(crate) dy: i32,
    pub(crate) mouseData: u32,
    pub(crate) dwFlags: MOUSE_EVENT_FLAGS,
    pub(crate) time: u32,
    pub(crate) dwExtraInfo: usize,
}

pub(crate) const INPUT_KEYBOARD: u32 = 1;
pub(crate) const KEYEVENTF_KEYUP: u32 = 2;
pub(crate) const VK_MENU: u16 = 0x12;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct KEYBDINPUT {
    pub(crate) wVk: u16,
    pub(crate) wScan: u16,
    pub(crate) dwFlags: u32,
    pub(crate) time: u32,
    pub(crate) dwExtraInfo: usize,
}

/// Mouse and keyboard input are sent. MOUSEINPUT is the union's largest
/// member, so the size and alignment equal windows-sys's three-member union
/// (checked below).
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) union INPUT_0 {
    pub(crate) mi: MOUSEINPUT,
    pub(crate) ki: KEYBDINPUT,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct INPUT {
    pub(crate) r#type: u32,
    pub(crate) Anonymous: INPUT_0,
}

// SendInput rejects any cbSize except sizeof(INPUT): 40 bytes on 64-bit, 28 on 32-bit.
const _: () = assert!(
    std::mem::size_of::<INPUT>()
        == if cfg!(target_pointer_width = "64") {
            40
        } else {
            28
        }
);

#[link(name = "user32")]
unsafe extern "system" {
    pub(crate) fn GetDpiForWindow(hwnd: HWND) -> u32;
    pub(crate) fn GetSystemMetricsForDpi(nindex: SYSTEM_METRICS_INDEX, dpi: u32) -> i32;
    pub(crate) fn SetThreadDpiAwarenessContext(
        dpicontext: DPI_AWARENESS_CONTEXT,
    ) -> DPI_AWARENESS_CONTEXT;
    pub(crate) fn GetAsyncKeyState(vkey: i32) -> i16;
    pub(crate) fn GetCapture() -> HWND;
    pub(crate) fn IsWindowEnabled(hwnd: HWND) -> BOOL;
    pub(crate) fn SendInput(cinputs: u32, pinputs: *const INPUT, cbsize: i32) -> u32;
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    pub(crate) fn DwmGetWindowAttribute(
        hwnd: HWND,
        dwattribute: u32,
        pvattribute: *mut c_void,
        cbattribute: u32,
    ) -> HRESULT;
}
