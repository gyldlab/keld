//! GH-1189 T-1 Windows Common Item Open dialog on the Host's existing STA UI
//! thread. Core admits it only behind a debug test-hook gate; Save and Message
//! are not implemented here. The Host authenticates the role, resolves the
//! parent and owns custody. No filesystem handle, grant or second thread.

use keld_ipc::IpcError;
/// The owner window type of [`WindowsOpenDialog::show`].
pub use windows::Win32::Foundation::HWND;
use windows::Win32::Foundation::{E_ABORT, ERROR_CANCELLED, LPARAM, S_OK, WPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Ole::IOleWindow;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::Shell::{
    FILEOPENDIALOGOPTIONS, FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS,
    FileOpenDialog, IFileDialog, IFileOpenDialog, IShellItem, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowThreadProcessId, IsWindow, IsWindowVisible, PostMessageW, WM_CLOSE,
};
use windows::core::{HRESULT, Interface as _};

use super::{
    DialogReplyV1, MAX_DIALOG_PATHS, OpenDialogOptions, OpenProperty, validate_dialog_reply,
    validate_open_options,
};

fn invalid(detail: &'static str) -> IpcError {
    IpcError::Protocol { detail }
}

/// T-1 admits only the default location and no type filters. Filter groups and
/// path hints need the B-3 Windows oracle; they are refused, never ignored.
#[must_use]
pub fn supports(options: &OpenDialogOptions) -> bool {
    options.filters.is_empty() && options.default_path.is_none()
}

/// What `IModalWindow::Show` returned, before any selection is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ShowStatus {
    /// The user accepted a selection; read it from the dialog.
    Accepted,
    /// A genuine user Cancel, `HRESULT_FROM_WIN32(ERROR_CANCELLED)`.
    Reply(DialogReplyV1),
    /// Keld's own `IFileDialog::Close(E_ABORT)` ended the dialog. Custody owns
    /// the cleanup cause; this is never a user Cancel or a reply.
    Cleanup,
    /// Any other native result.
    Failed(HRESULT),
}

/// Classify `Show`'s result. A programmatic close returns the `E_ABORT` that
/// Keld passed to `Close`; only `ERROR_CANCELLED` is a user Cancel (spec D-5).
#[must_use]
pub(crate) fn map_show_hresult(result: HRESULT) -> ShowStatus {
    if result == S_OK {
        ShowStatus::Accepted
    } else if result == ERROR_CANCELLED.to_hresult() {
        ShowStatus::Reply(DialogReplyV1::Open {
            canceled: true,
            file_paths: Vec::new(),
        })
    } else if result == E_ABORT {
        ShowStatus::Cleanup
    } else {
        ShowStatus::Failed(result)
    }
}

/// Native Open flags. The pinned Electron Windows branch shows the directory
/// picker when both file and directory selection are requested (spec D-4).
#[must_use]
pub(crate) fn open_flags(
    current: FILEOPENDIALOGOPTIONS,
    properties: &[OpenProperty],
) -> FILEOPENDIALOGOPTIONS {
    let mut flags = current | FOS_FORCEFILESYSTEM;
    if properties.contains(&OpenProperty::OpenDirectory) {
        flags |= FOS_PICKFOLDERS;
    }
    if properties.contains(&OpenProperty::MultiSelections) {
        flags |= FOS_ALLOWMULTISELECT;
    }
    flags
}

/// How a shown dialog ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowsOpenOutcome {
    /// A validated selection or a genuine user Cancel.
    Reply(DialogReplyV1),
    /// Keld closed it; see [`ShowStatus::Cleanup`].
    Cleanup,
}

/// One prepared `FileOpenDialog`. Its COM pointer is `!Send`, so it stays on
/// the STA thread that created it.
pub struct WindowsOpenDialog {
    dialog: IFileOpenDialog,
}

impl std::fmt::Debug for WindowsOpenDialog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowsOpenDialog").finish_non_exhaustive()
    }
}

/// Whether `owner` may own a modal dialog now: visible and enabled. A hidden
/// or disabled parent is refused before `Show` (GH-1189 spec D-3). Call it on
/// the window's UI thread, just before `Show`, with a Host-resolved live HWND.
#[must_use]
#[allow(
    unsafe_code,
    reason = "GH1189 IsWindowVisible/IsWindowEnabled on the modal owner"
)]
pub fn owner_accepts_input(owner: HWND) -> bool {
    // SAFETY: both functions take the handle by value, only read window state
    // and retain nothing. An invalid handle reads as FALSE, which refuses.
    // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-iswindowvisible
    // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-iswindowenabled
    unsafe { IsWindowVisible(owner).as_bool() && IsWindowEnabled(owner).as_bool() }
}

/// A second, `AddRef`ed reference to the same dialog, used only to dismiss it
/// from the same thread while `Show` holds the stack. Dropping it releases it.
pub struct WindowsDialogCloser {
    dialog: IFileDialog,
}

impl std::fmt::Debug for WindowsDialogCloser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowsDialogCloser")
            .finish_non_exhaustive()
    }
}

/// One dismissal attempt: `IFileDialog::Close`, then `WM_CLOSE` to the dialog
/// window when it exists. A settled dialog ignores an `S_OK` Close, so the
/// message is always sent too (Qt does the same). `Ok` means one path was
/// delivered, not that the dialog has gone; only `Show` returning proves that.
fn dismiss(
    close: impl FnOnce() -> bool,
    window: impl FnOnce() -> Option<HWND>,
    post: impl FnOnce(HWND) -> bool,
) -> Result<(), IpcError> {
    let closed = close();
    let posted = window().is_some_and(post);
    if closed || posted {
        Ok(())
    } else {
        Err(invalid("native Open dialog refused Close and WM_CLOSE"))
    }
}

impl WindowsDialogCloser {
    /// Ask the open dialog to end: `Close(E_ABORT)` and `WM_CLOSE` to its
    /// window. `Show` then returns `E_ABORT` or a Cancel; the caller has
    /// already recorded why, so neither is a user Cancel.
    ///
    /// # Errors
    ///
    /// Returns an IPC error when neither path was delivered.
    #[allow(
        unsafe_code,
        reason = "GH1189 IFileDialog::Close on the owning STA thread"
    )]
    pub fn close(&self) -> Result<(), IpcError> {
        dismiss(
            || {
                // SAFETY: `self.dialog` is a live, AddRef'd interface owned by
                // this value on its creating STA thread (`IFileDialog` is
                // !Send). Close takes only the HRESULT value and retains no
                // Rust memory.
                // https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifiledialog-close
                unsafe { self.dialog.Close(E_ABORT) }.is_ok()
            },
            || self.dialog_window(),
            post_close,
        )
    }

    /// The dialog's own window while it is shown, checked live and owned by
    /// this thread, so a recycled handle can only be one of this thread's.
    #[allow(
        unsafe_code,
        reason = "GH1189 IOleWindow::GetWindow, IsWindow and owner thread of the shown dialog"
    )]
    fn dialog_window(&self) -> Option<HWND> {
        // `cast` is windows-rs's safe QueryInterface; an AddRef'd IOleWindow.
        let window: IOleWindow = self.dialog.cast().ok()?;
        // SAFETY: `window` is a live interface on its creating STA thread;
        // GetWindow writes only its returned HWND and fails before the dialog
        // window exists.
        // https://learn.microsoft.com/windows/win32/api/oleidl/nf-oleidl-iolewindow-getwindow
        let handle = unsafe { window.GetWindow() }.ok()?;
        // SAFETY: IsWindow takes the handle by value and only reads window
        // state. The dialog window belongs to this thread, so it cannot be
        // destroyed before `post_close` runs on the same thread.
        // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-iswindow
        if !unsafe { IsWindow(Some(handle)) }.as_bool() {
            return None;
        }
        // SAFETY: GetWindowThreadProcessId takes the handle by value and a
        // null process-id pointer (`None`), so it writes no Rust memory;
        // GetCurrentThreadId takes nothing. A handle of another thread is
        // refused before any message is posted to it.
        // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-getwindowthreadprocessid
        let owner = unsafe { GetWindowThreadProcessId(handle, None) };
        // SAFETY: as above; reads the calling thread's id only.
        (owner != 0 && owner == unsafe { GetCurrentThreadId() }).then_some(handle)
    }
}

#[allow(
    unsafe_code,
    reason = "GH1189 PostMessageW(WM_CLOSE) to the shown dialog"
)]
fn post_close(window: HWND) -> bool {
    // SAFETY: `window` is the live dialog window that `dialog_window` just
    // checked on, and found owned by, this thread. WM_CLOSE carries no pointers (both parameters
    // are zero) and the message is posted, so nothing runs re-entrantly here.
    // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-postmessagew
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()
}

impl WindowsOpenDialog {
    /// Create the dialog and set its options without showing UI. The caller's
    /// thread must already be in a single-threaded COM apartment.
    ///
    /// # Errors
    ///
    /// Refuses unsupported options and reports COM creation failure.
    #[allow(unsafe_code, reason = "GH1189 FileOpenDialog creation and options")]
    pub fn prepare_open(options: &OpenDialogOptions) -> Result<Self, IpcError> {
        validate_open_options(options)?;
        if !supports(options) {
            return Err(invalid(
                "Windows Open filters and default paths are not yet admitted",
            ));
        }
        // SAFETY: the CLSID is a valid static GUID, there is no aggregation
        // (`None`), and windows-rs supplies the matching IID and returns an owned
        // interface. The Host calls this on its STA UI thread, which initialized COM.
        // https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-cocreateinstance
        let dialog: IFileOpenDialog =
            unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }
                .map_err(|_| invalid("native Open dialog could not be created"))?;
        // SAFETY: `dialog` is the live interface created above on this thread;
        // GetOptions writes only its returned value.
        let current = unsafe { dialog.GetOptions() }
            .map_err(|_| invalid("native Open dialog options could not be read"))?;
        // SAFETY: same live interface and thread; SetOptions takes a flag value.
        unsafe { dialog.SetOptions(open_flags(current, &options.properties)) }
            .map_err(|_| invalid("native Open dialog options could not be set"))?;
        Ok(Self { dialog })
    }

    /// A same-thread reference for [`WindowsDialogCloser::close`].
    #[must_use]
    pub fn closer(&self) -> WindowsDialogCloser {
        WindowsDialogCloser {
            dialog: IFileDialog::clone(&self.dialog),
        }
    }

    /// Run the modal dialog owned by `owner`, then read and validate the result.
    /// `owner` must be a live window that the Host resolved on this thread just
    /// before the call. This blocks inside the dialog's own message loop.
    ///
    /// # Errors
    ///
    /// Reports native failure and refused or malformed selections.
    #[allow(
        unsafe_code,
        reason = "GH1189 IModalWindow::Show on the owning STA thread"
    )]
    pub fn show(&self, owner: HWND) -> Result<WindowsOpenOutcome, IpcError> {
        // SAFETY: `self.dialog` is live on its creating STA thread. `owner` is
        // passed by value; Show retains no Rust memory and returns only after the
        // dialog ends. The caller holds no lock or RefCell borrow across it.
        // https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-imodalwindow-show
        let shown = unsafe { self.dialog.Show(Some(owner)) };
        match map_show_hresult(shown.map_or_else(|error| error.code(), |()| S_OK)) {
            ShowStatus::Accepted => {
                let reply = DialogReplyV1::Open {
                    canceled: false,
                    file_paths: self.selected_paths()?,
                };
                // The shared validator admits only drive-letter rooted paths.
                validate_dialog_reply(&reply)?;
                Ok(WindowsOpenOutcome::Reply(reply))
            }
            ShowStatus::Reply(reply) => Ok(WindowsOpenOutcome::Reply(reply)),
            ShowStatus::Cleanup => Ok(WindowsOpenOutcome::Cleanup),
            ShowStatus::Failed(_) => Err(invalid("native Open dialog Show failed")),
        }
    }

    #[allow(unsafe_code, reason = "GH1189 IFileOpenDialog result enumeration")]
    fn selected_paths(&self) -> Result<Vec<String>, IpcError> {
        // SAFETY: called only after Show returned S_OK on this thread; the
        // returned array is an owned interface released on drop.
        let items = unsafe { self.dialog.GetResults() }
            .map_err(|_| invalid("native Open returned no selection"))?;
        // SAFETY: `items` is the live array above; GetCount writes its result.
        let count = unsafe { items.GetCount() }
            .map_err(|_| invalid("native Open selection count unavailable"))?;
        // Count before materializing any path string.
        if usize::try_from(count).map_or(true, |count| count > MAX_DIALOG_PATHS) {
            return Err(invalid("native Open selection exceeds path limit"));
        }
        (0..count)
            .map(|index| {
                // SAFETY: `index < count` from the same live array; the item is
                // an owned interface released on drop.
                let item = unsafe { items.GetItemAt(index) }
                    .map_err(|_| invalid("native Open selection item unavailable"))?;
                file_system_path(&item)
            })
            .collect()
    }
}

#[allow(
    unsafe_code,
    reason = "GH1189 IShellItem file-system path and its COM string"
)]
fn file_system_path(item: &IShellItem) -> Result<String, IpcError> {
    // SAFETY: `item` is live on this thread. On success GetDisplayName returns a
    // string allocated with CoTaskMemAlloc that the caller owns. windows 0.61.3
    // maps every non-negative HRESULT (S_FALSE too) to `Ok`, so the pointer may
    // still be null; it is checked before any read or free.
    // https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-ishellitem-getdisplayname
    let raw = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }
        .map_err(|_| invalid("native Open selection has no file-system path"))?;
    if raw.is_null() {
        // Nothing was allocated, so there is nothing to free.
        return Err(invalid("native Open selection has no file-system path"));
    }
    // SAFETY: `raw` is the non-null, NUL-terminated allocation above, read once
    // before it is freed below; the slice does not outlive this statement.
    let path = String::from_utf16(unsafe { raw.as_wide() });
    // SAFETY: frees the non-null GetDisplayName allocation exactly once; `raw`
    // is not used afterwards.
    unsafe { CoTaskMemFree(Some(raw.as_ptr().cast())) };
    // Strict conversion: an unpaired surrogate is refused, never replaced.
    path.map_err(|_| invalid("native Open path is not valid UTF-16"))
}

#[cfg(test)]
#[path = "windows_file/tests.rs"]
mod tests;
