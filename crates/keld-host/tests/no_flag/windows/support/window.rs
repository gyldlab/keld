//! Independent native HWND and window-title observation.

use crate::PRODUCT_TITLE;
use serde_json::Value;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

pub(crate) use census::app_top_level_windows;
pub(crate) use observation::NativeWindowSnapshot;

#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
#[path = "window/native_initial_focus.rs"]
pub(crate) mod initial_focus;
#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
pub(crate) mod native_control;
mod observation;
#[cfg(all(feature = "profile-test-hooks", debug_assertions))]
pub(crate) mod user32_input;

/// The independent per-PID top-level census used by product facade acceptance.
mod census {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, TRUE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsWindowVisible,
    };

    /// One top-level window of a process, hidden or not.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) struct TopLevelWindow {
        pub(crate) hwnd: isize,
        pub(crate) class: String,
        pub(crate) visible: bool,
    }

    /// `EnumWindows` state: the process under census and what it owns.
    struct Census {
        pid: u32,
        windows: Vec<TopLevelWindow>,
    }

    /// Every top-level window of `pid`, by `EnumWindows` and `GetWindowThreadProcessId`,
    /// so a hidden window cannot read as absent (`MainWindowHandle == 0` proves nothing).
    pub(crate) fn top_level_windows(pid: u32) -> Vec<TopLevelWindow> {
        unsafe extern "system" fn visit(hwnd: HWND, state: LPARAM) -> i32 {
            // SAFETY: `state` is the address of the `Census` that `top_level_windows` keeps
            // exclusively borrowed across this synchronous `EnumWindows` call.
            let census = unsafe { &mut *(state as *mut Census) };
            let mut owner = 0_u32;
            // SAFETY: `hwnd` is the handle Windows passed this callback; `owner` outlives
            // the synchronous call.
            unsafe { GetWindowThreadProcessId(hwnd, &raw mut owner) };
            if owner == census.pid {
                let mut class = [0_u16; 256];
                // SAFETY: the buffer and its length are this local array's; a window that
                // vanished only yields 0 characters.
                let copied = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), 256) };
                let copied = usize::try_from(copied).unwrap_or(0);
                census.windows.push(TopLevelWindow {
                    hwnd: hwnd as isize,
                    class: String::from_utf16_lossy(&class[..copied]),
                    // SAFETY: a stale handle only reads as not visible.
                    visible: unsafe { IsWindowVisible(hwnd) } != 0,
                });
            }
            TRUE
        }
        let mut census = Census {
            pid,
            windows: Vec::new(),
        };
        // SAFETY: `visit` matches `WNDENUMPROC`; the `Census` address stays valid and is
        // used only by `visit` for the duration of this synchronous call.
        let enumerated = unsafe { EnumWindows(Some(visit), &raw mut census as LPARAM) };
        assert_ne!(
            enumerated,
            0,
            "EnumWindows: {}",
            std::io::Error::last_os_error()
        );
        census.windows
    }

    /// Observed host infrastructure classes on Windows 11 26300.9711, Tao 0.35.3.
    /// The thread event target and default IME exist without an application window.
    /// `GetClassNameW` also reported "MSCTFIME UI" after the real `WebView2` focus transfer
    /// (GH1188 c87629 native first-window receipt). This is an observed class filter,
    /// not a cross-version OS guarantee. Unknown and hidden application classes count.
    const HOST_INFRASTRUCTURE_WINDOW_CLASSES: [&str; 3] =
        ["Tao Thread Event Target", "IME", "MSCTFIME UI"];

    /// [`top_level_windows`] without the host's own infrastructure windows: the census an
    /// application window, shown or hidden, must appear in.
    pub(crate) fn app_top_level_windows(pid: u32) -> Vec<TopLevelWindow> {
        application_windows(top_level_windows(pid))
    }

    fn application_windows(windows: Vec<TopLevelWindow>) -> Vec<TopLevelWindow> {
        windows
            .into_iter()
            .filter(|window| !HOST_INFRASTRUCTURE_WINDOW_CLASSES.contains(&window.class.as_str()))
            .collect()
    }

    #[cfg(test)]
    mod tests {
        use super::{TopLevelWindow, application_windows};

        #[test]
        fn census_keeps_hidden_apps_and_excludes_observed_input_helpers() {
            // The first two entries are the actual native failure's class/visibility
            // pair. The additional hidden and unknown classes prevent a visible-only
            // or broad "known app class" filter from concealing native resources.
            let windows = [
                (1, "Window Class", true),
                (2, "MSCTFIME UI", false),
                (3, "Window Class", false),
                (4, "Unknown native class", false),
                (5, "Tao Thread Event Target", true),
                (6, "IME", false),
            ]
            .into_iter()
            .map(|(hwnd, class, visible)| TopLevelWindow {
                hwnd,
                class: class.to_owned(),
                visible,
            })
            .collect();
            let observed = application_windows(windows);
            assert_eq!(
                observed
                    .iter()
                    .map(|window| window.hwnd)
                    .collect::<Vec<_>>(),
                vec![1, 3, 4],
                "the census must retain hidden/unknown application HWNDs and exclude only observed infrastructure",
            );
            assert!(!observed[1].visible && !observed[2].visible);
        }
    }
}

pub(crate) fn wait_for_host_window(pid: u32, deadline: Instant) -> Value {
    loop {
        let script = format!(
            "$p=Get-Process -Id {pid} -ErrorAction Stop; [pscustomobject]@{{handle=[uint64]$p.MainWindowHandle.ToInt64();title=$p.MainWindowTitle}} | ConvertTo-Json -Compress"
        );
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .output()
            .expect("query host window");
        if output.status.success() {
            let observation: Value =
                serde_json::from_slice(&output.stdout).expect("host window observation JSON");
            if observation["handle"]
                .as_u64()
                .is_some_and(|handle| handle != 0)
                && observation["title"] == PRODUCT_TITLE
            {
                return observation;
            }
        }
        assert!(
            Instant::now() < deadline,
            "host HWND/title observation timed out"
        );
        thread::park_timeout(Duration::from_millis(20));
    }
}

/// The caption-close stimulus for an HWND just observed on the test-owned Host.
pub(crate) fn post_close(hwnd: u64) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    let hwnd = usize::try_from(hwnd).expect("observed HWND fits native pointer");
    assert_ne!(hwnd, 0, "no close to a null HWND");
    assert_ne!(
        // SAFETY: the test retained the live Host and just observed this HWND. This
        // posts the pointer-free caption-close message, never destroys a foreign window.
        // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-postmessagew
        unsafe { PostMessageW(hwnd as _, WM_CLOSE, 0, 0) },
        0,
        "post WM_CLOSE: {}",
        std::io::Error::last_os_error()
    );
}
