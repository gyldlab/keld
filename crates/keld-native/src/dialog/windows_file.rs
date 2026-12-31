//! GH-1189 Windows Common Item Open and Save dialogs on the Host's existing
//! STA UI thread. Core admits them only behind a debug test-hook gate; Message
//! is not implemented here. The Host authenticates the role, resolves the
//! parent and owns custody. No filesystem handle, grant or second thread; Save
//! returns a location and never creates or truncates a file.

use std::path::Path;

use super::windows_idle::IdleQuiet;
use keld_ipc::IpcError;
/// The owner window type of [`WindowsFileDialog::show`].
pub use windows::Win32::Foundation::HWND;
use windows::Win32::Foundation::{E_ABORT, ERROR_CANCELLED, LPARAM, S_OK, WPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Ole::IOleWindow;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Controls::TDM_CLICK_BUTTON;
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FILEOPENDIALOGOPTIONS, FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FOS_NOTESTFILECREATE,
    FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog,
    IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, GW_OWNER, GetClassNameW, GetWindow, GetWindowThreadProcessId, IDNO,
    IsWindow, IsWindowVisible, PostMessageW, WM_CLOSE,
};
use windows::core::{BOOL, HRESULT, Interface as _, PCWSTR};

use super::{
    DialogReplyV1, FileDialogFilter, MAX_DIALOG_PATHS, OpenDialogOptions, OpenProperty,
    SaveDialogOptions, selected_path, validate_dialog_reply, validate_open_options,
    validate_save_options,
};

fn invalid(detail: &'static str) -> IpcError {
    IpcError::Protocol { detail }
}

/// A Windows path hint is absent or a drive-rooted path that the shared
/// selected-path rule admits (spec D-6). UNC, device, verbatim, relative and
/// bare-name hints are refused with the Host's typed error, never ignored.
#[must_use]
pub fn supports_hint(default_path: Option<&String>) -> bool {
    default_path.is_none_or(|path| selected_path(path))
}

/// Whether every filter extension is one plain `SetFileTypes` pattern. A
/// `;`, `?`, `*` (other than the all-files `*`) or whitespace would make the
/// dialog list files outside the named extensions, so it gets 010.
fn supports_filters(filters: &[FileDialogFilter]) -> bool {
    filters
        .iter()
        .flat_map(|group| &group.extensions)
        .all(|extension| {
            extension == "*"
                || !extension
                    .chars()
                    .any(|ch| matches!(ch, ';' | '?' | '*') || ch.is_whitespace())
        })
}

/// Whether the Windows adapter admits these Open options.
#[must_use]
pub fn supports_open(options: &OpenDialogOptions) -> bool {
    supports_hint(options.default_path.as_ref()) && supports_filters(&options.filters)
}

/// Whether the Windows adapter admits these Save options.
#[must_use]
pub fn supports_save(options: &SaveDialogOptions) -> bool {
    supports_hint(options.default_path.as_ref())
        && supports_filters(&options.filters)
        && !options.security_scoped_bookmarks
}

/// Which Common Item dialog, for the Cancel reply shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// `FileOpenDialog`.
    Open,
    /// `FileSaveDialog`.
    Save,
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
pub(crate) fn map_show_hresult(result: HRESULT, kind: FileKind) -> ShowStatus {
    if result == S_OK {
        ShowStatus::Accepted
    } else if result == ERROR_CANCELLED.to_hresult() {
        ShowStatus::Reply(match kind {
            FileKind::Open => DialogReplyV1::Open {
                canceled: true,
                file_paths: Vec::new(),
            },
            FileKind::Save => DialogReplyV1::Save {
                canceled: true,
                file_path: String::new(),
            },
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

/// Native Save flags. Without `FOS_NOTESTFILECREATE` the dialog may create and
/// delete a test file at the chosen location; Save returns a location only.
#[must_use]
pub fn save_flags(current: FILEOPENDIALOGOPTIONS) -> FILEOPENDIALOGOPTIONS {
    current | FOS_FORCEFILESYSTEM | FOS_NOTESTFILECREATE
}

/// The folder and proposed file name of a hint, as pinned Electron splits it:
/// an existing directory selects that folder only; any other path proposes its
/// file name inside its parent folder.
#[must_use]
pub fn hint_parts(path: &Path, is_directory: bool) -> (Option<&Path>, Option<&str>) {
    if is_directory {
        return (Some(path), None);
    }
    (
        path.parent(),
        path.file_name().and_then(|name| name.to_str()),
    )
}

/// Pinned Electron's `IsDirectory` (`file_dialog_win.cc`, Electron 694f458):
/// an existing path by its type, a missing one by a trailing separator.
fn hint_is_directory(hint: &str) -> bool {
    std::fs::metadata(hint).map_or_else(
        |_| hint.ends_with(['\\', '/']),
        |metadata| metadata.is_dir(),
    )
}

/// The folder spelling `SHCreateItemFromParsingName` accepts: it refuses `/`
/// separators with `E_INVALIDARG` (`C:/Windows`, observed natively), and a
/// Windows name cannot contain `/`, so the conversion keeps the same path.
fn shell_folder(folder: &Path) -> Option<String> {
    folder.to_str().map(|folder| folder.replace('/', "\\"))
}

/// The `SetFileTypes` pattern of one group: `*.*` for all files, otherwise
/// `*.ext` joined with `;`. Extensions are validated by the shared grammar.
#[must_use]
pub fn filter_pattern(filter: &FileDialogFilter) -> String {
    if filter.extensions == ["*"] {
        return String::from("*.*");
    }
    filter
        .extensions
        .iter()
        .map(|extension| format!("*.{extension}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// The 1-based type index and default extension that pinned Electron sets:
/// the first group whose pattern is not `*.*`, and that group's first
/// extension. With a default extension the dialog appends the selected
/// group's suffix to a name typed without one. `None` when every group is
/// all files; the dialog then keeps group 1 and appends nothing.
fn default_type(filters: &[FileDialogFilter]) -> Option<(u32, &str)> {
    let (index, group) = filters
        .iter()
        .enumerate()
        .find(|(_, group)| filter_pattern(group) != "*.*")?;
    Some((u32::try_from(index + 1).ok()?, group.extensions.first()?))
}

/// Whether the dialog gets file types. `SetFileTypes` fails with
/// `E_UNEXPECTED` under `FOS_PICKFOLDERS`, and filters do not apply to folder
/// picking (as in Electron), so a folder picker gets none.
const fn installs_file_types(has_filters: bool, picks_folders: bool) -> bool {
    has_filters && !picks_folders
}

/// How a shown dialog ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowsFileOutcome {
    /// A validated selection or a genuine user Cancel.
    Reply(DialogReplyV1),
    /// Keld closed it; see [`ShowStatus::Cleanup`].
    Cleanup,
}

enum Dialog {
    Open {
        dialog: IFileOpenDialog,
        directories: bool,
    },
    Save(IFileSaveDialog),
}

impl Dialog {
    fn base(&self) -> &IFileDialog {
        match self {
            Self::Open { dialog, .. } => dialog,
            Self::Save(dialog) => dialog,
        }
    }

    const fn picks_folders(&self) -> bool {
        matches!(
            self,
            Self::Open {
                directories: true,
                ..
            }
        )
    }

    const fn kind(&self) -> FileKind {
        match self {
            Self::Open { .. } => FileKind::Open,
            Self::Save(_) => FileKind::Save,
        }
    }
}

/// One prepared Common Item dialog. Its COM pointers are `!Send`, so it stays
/// on the STA thread that created it.
pub struct WindowsFileDialog {
    // Declared first, so the dialog is released before the filter text.
    dialog: Dialog,
    /// The filter strings and spec array given to `SetFileTypes`. The SDK
    /// does not say whether it copies them, so they live as long as this
    /// value. A [`WindowsDialogCloser`] clone must not outlive it; Core drops
    /// its closer with the active modal right after `show` returns.
    _filter_text: Vec<(Vec<u16>, Vec<u16>)>,
    _filter_specs: Vec<COMDLG_FILTERSPEC>,
    /// The `SetDefaultExtension` text, kept for the same reason.
    _default_extension: Vec<u16>,
}

impl std::fmt::Debug for WindowsFileDialog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowsFileDialog")
            .field("kind", &self.dialog.kind())
            .finish_non_exhaustive()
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
/// message is always sent too (Qt does the same). `post` also closes the
/// windows the dialog owns, such as Save's overwrite confirmation. `Ok` means one path was
/// delivered, not that the dialog has gone; only `Show` returning proves that.
fn dismiss<W>(
    close: impl FnOnce() -> bool,
    window: impl FnOnce() -> Option<W>,
    post: impl FnOnce(W) -> bool,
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
            |window| {
                // A confirmation the dialog owns runs its own modal loop inside
                // `Show`; the dialog cannot end before it does.
                for owned in owned_windows(&window) {
                    answer_no_and_close(&owned);
                }
                post_close(&window)
            },
        )
    }

    /// The dialog's own window while it is shown, checked live and owned by
    /// this thread, so a recycled handle can only be one of this thread's.
    #[allow(
        unsafe_code,
        reason = "GH1189 IOleWindow::GetWindow of the shown dialog"
    )]
    fn dialog_window(&self) -> Option<LiveWindow> {
        // `cast` is windows-rs's safe QueryInterface; an AddRef'd IOleWindow.
        let window: IOleWindow = self.dialog.cast().ok()?;
        // SAFETY: `window` is a live interface on its creating STA thread;
        // GetWindow writes only its returned HWND and fails before the dialog
        // window exists.
        // https://learn.microsoft.com/windows/win32/api/oleidl/nf-oleidl-iolewindow-getwindow
        own_live_window(unsafe { window.GetWindow() }.ok()?)
    }
}

/// A window that `own_live_window` found live and owned by the calling
/// thread. Only `own_live_window` builds one, so holding it is the proof
/// `post_close` relies on.
pub(super) struct LiveWindow(HWND);

/// `handle` if it is a live window owned by the calling thread. A dialog
/// window of this thread cannot be destroyed before a same-thread post.
#[allow(
    unsafe_code,
    reason = "GH1189 IsWindow and owner thread of a shown dialog window"
)]
pub(super) fn own_live_window(handle: HWND) -> Option<LiveWindow> {
    // SAFETY: IsWindow takes the handle by value and only reads window
    // state.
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
    (owner != 0 && owner == unsafe { GetCurrentThreadId() }).then_some(LiveWindow(handle))
}

/// The dialog class of a confirmation or error box.
const DIALOG_CLASS: [u16; 6] = [
    b'#' as u16,
    b'3' as u16,
    b'2' as u16,
    b'7' as u16,
    b'7' as u16,
    b'0' as u16,
];

/// This thread's visible dialog-class windows owned by `dialog`, one level:
/// the dialog's own confirmation or error box. Hidden helpers (tooltips, IME
/// windows) it also owns are left alone.
#[allow(
    unsafe_code,
    reason = "GH1189 EnumThreadWindows, GetWindow(GW_OWNER), IsWindowVisible and GetClassNameW on the dialog thread"
)]
fn owned_windows(dialog: &LiveWindow) -> Vec<LiveWindow> {
    unsafe extern "system" fn visit(window: HWND, state: LPARAM) -> BOOL {
        // SAFETY: `owned_windows` passes one exclusive slot that outlives this
        // synchronous enumeration; the callback is not retained.
        let (owner, found) = unsafe { &mut *(state.0 as *mut (HWND, Vec<HWND>)) };
        // SAFETY: GetWindow and IsWindowVisible take the handle by value and
        // only read window state; a handle that has gone fails without a
        // memory access.
        // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-getwindow
        let eligible = unsafe { GetWindow(window, GW_OWNER) }
            .is_ok_and(|candidate| candidate == *owner)
            && unsafe { IsWindowVisible(window) }.as_bool();
        let mut class = [0_u16; 8];
        let copied = if eligible {
            // SAFETY: writes at most `class.len()` UTF-16 units, NUL included,
            // into this local buffer and returns the count copied.
            // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-getclassnamew
            unsafe { GetClassNameW(window, &mut class) }
        } else {
            0
        };
        if usize::try_from(copied)
            .is_ok_and(|copied| class.get(..copied) == Some(&DIALOG_CLASS[..]))
        {
            found.push(window);
        }
        BOOL::from(true)
    }
    let mut state = (dialog.0, Vec::new());
    // SAFETY: enumerates the calling thread's own top-level windows. The
    // callback is a 'static fn; `state` is a local that outlives the call and
    // is reached only through the LPARAM during it. The result only says
    // whether any window was visited, so it is ignored.
    // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-enumthreadwindows
    let _ = unsafe {
        EnumThreadWindows(
            GetCurrentThreadId(),
            Some(visit),
            LPARAM(std::ptr::from_mut(&mut state) as isize),
        )
    };
    state.1.into_iter().filter_map(own_live_window).collect()
}

/// Answer No and close: a Save overwrite confirmation is a task dialog with
/// Yes and No and no Cancel, so it ignores `WM_CLOSE` (observed natively).
/// `TDM_CLICK_BUTTON` with `IDNO` declines the overwrite; Keld never writes
/// the file either way. `WM_CLOSE` ends an OK-only box. Each message is
/// ignored by a window that does not handle it.
#[allow(
    unsafe_code,
    reason = "GH1189 PostMessageW(TDM_CLICK_BUTTON IDNO) to the dialog's own confirmation"
)]
fn answer_no_and_close(window: &LiveWindow) {
    // SAFETY: as for `post_close`: a live window of this thread, a posted
    // message without pointers (`wParam` is the button id, `lParam` zero).
    // https://learn.microsoft.com/windows/win32/controls/tdm-click-button
    let _ = unsafe {
        PostMessageW(
            Some(window.0),
            u32::try_from(TDM_CLICK_BUTTON.0).unwrap_or_default(),
            WPARAM(usize::try_from(IDNO.0).unwrap_or_default()),
            LPARAM(0),
        )
    };
    post_close(window);
}

#[allow(
    unsafe_code,
    reason = "GH1189 PostMessageW(WM_CLOSE) to the shown dialog"
)]
pub(super) fn post_close(window: &LiveWindow) -> bool {
    // SAFETY: a `LiveWindow` exists only from `own_live_window`, which found
    // the handle live and owned by this thread; it is not Send, so the post
    // happens on that thread. Even if the window were destroyed since, a
    // posted message to a dead handle fails with an error, never a memory
    // access. WM_CLOSE carries no pointers (both parameters are zero) and the
    // message is posted, so nothing runs re-entrantly here.
    // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-postmessagew
    unsafe { PostMessageW(Some(window.0), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()
}

/// UTF-16 with a terminating NUL, for one borrowed `PCWSTR` argument.
pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

impl WindowsFileDialog {
    /// Create an Open dialog and set its options without showing UI. The
    /// caller's thread must already be in a single-threaded COM apartment.
    ///
    /// # Errors
    ///
    /// Refuses unsupported options and reports COM failure.
    #[allow(unsafe_code, reason = "GH1189 FileOpenDialog creation and options")]
    pub fn prepare_open(options: &OpenDialogOptions) -> Result<Self, IpcError> {
        validate_open_options(options)?;
        if !supports_open(options) {
            return Err(invalid("Windows dialog path hint is not drive-rooted"));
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
            .map_err(|_| invalid("native dialog options could not be read"))?;
        // SAFETY: same live interface and thread; SetOptions takes a flag value.
        unsafe { dialog.SetOptions(open_flags(current, &options.properties)) }
            .map_err(|_| invalid("native dialog options could not be set"))?;
        let directories = options.properties.contains(&OpenProperty::OpenDirectory);
        Self::finish(
            Dialog::Open {
                dialog,
                directories,
            },
            options.default_path.as_deref(),
            &options.filters,
        )
    }

    /// Create a Save dialog. It returns a location and never creates,
    /// truncates or test-writes the file.
    ///
    /// # Errors
    ///
    /// Refuses unsupported options and reports COM failure.
    #[allow(unsafe_code, reason = "GH1189 FileSaveDialog creation and options")]
    pub fn prepare_save(options: &SaveDialogOptions) -> Result<Self, IpcError> {
        validate_save_options(options)?;
        if !supports_save(options) {
            return Err(invalid("Windows dialog path hint is not drive-rooted"));
        }
        // SAFETY: as in `prepare_open`, with the static FileSaveDialog CLSID.
        // https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-cocreateinstance
        let dialog: IFileSaveDialog =
            unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER) }
                .map_err(|_| invalid("native Save dialog could not be created"))?;
        // SAFETY: live interface on this thread; writes only its returned value.
        let current = unsafe { dialog.GetOptions() }
            .map_err(|_| invalid("native dialog options could not be read"))?;
        // SAFETY: same live interface and thread; SetOptions takes a flag value.
        unsafe { dialog.SetOptions(save_flags(current)) }
            .map_err(|_| invalid("native dialog options could not be set"))?;
        Self::finish(
            Dialog::Save(dialog),
            options.default_path.as_deref(),
            &options.filters,
        )
    }

    /// Install the filter groups and the path hint shared by Open and Save.
    #[allow(
        unsafe_code,
        reason = "GH1189 SetFileTypes/SetFileTypeIndex/SetDefaultExtension, SetFolder and SetFileName"
    )]
    fn finish(
        dialog: Dialog,
        hint: Option<&str>,
        filters: &[FileDialogFilter],
    ) -> Result<Self, IpcError> {
        let has_filters = installs_file_types(!filters.is_empty(), dialog.picks_folders());
        let mut text: Vec<(Vec<u16>, Vec<u16>)> = Vec::new();
        let mut specs: Vec<COMDLG_FILTERSPEC> = Vec::new();
        let mut extension: Vec<u16> = Vec::new();
        // Rebound after the buffers: locals drop in reverse order, so an early
        // `?` return releases the dialog before `specs` and `text`.
        let dialog = dialog;
        let base = dialog.base();
        if has_filters {
            text = filters
                .iter()
                .map(|group| (wide(&group.name), wide(&filter_pattern(group))))
                .collect();
            specs = text
                .iter()
                .map(|(name, pattern)| COMDLG_FILTERSPEC {
                    pszName: PCWSTR(name.as_ptr()),
                    pszSpec: PCWSTR(pattern.as_ptr()),
                })
                .collect();
            // SAFETY: `specs` points into NUL-terminated buffers in `text`;
            // both move into the returned value (heap buffers do not move) and
            // are dropped after the dialog on success and on an early return,
            // and no closer clone outlives that
            // value (see `_filter_text`). At most 32 groups (shared limit), so
            // the count fits the u32 parameter.
            // https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifiledialog-setfiletypes
            unsafe { base.SetFileTypes(&specs) }
                .map_err(|_| invalid("native dialog filters could not be set"))?;
            // Pinned Electron selects the first group that is not all files.
            let default = default_type(filters);
            let index = default.map_or(1, |(index, _)| index);
            // SAFETY: live interface; a 1-based index into the groups just set.
            unsafe { base.SetFileTypeIndex(index) }
                .map_err(|_| invalid("native dialog filter could not be selected"))?;
            if let Some((_, first)) = default {
                extension = wide(first);
                // SAFETY: live interface on this thread; `extension` is a
                // NUL-terminated buffer without a leading dot that moves into
                // the returned value (heap buffers do not move) and is dropped
                // after the dialog, like the filter text.
                // https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifiledialog-setdefaultextension
                unsafe { base.SetDefaultExtension(PCWSTR(extension.as_ptr())) }
                    .map_err(|_| invalid("native dialog default extension could not be set"))?;
            }
        }
        if let Some(hint) = hint {
            let path = Path::new(hint);
            // UI configuration only: no file is opened and no grant results.
            let (folder, name) = hint_parts(path, hint_is_directory(hint));
            if let Some(folder) = folder.and_then(shell_folder) {
                let folder = wide(&folder);
                // SAFETY: `folder` is a NUL-terminated buffer that outlives the
                // call; no bind context. An absent folder fails and is skipped,
                // as Electron does.
                // https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-shcreateitemfromparsingname
                if let Ok(item) = unsafe {
                    SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(folder.as_ptr()), None)
                } {
                    // SAFETY: live dialog and item on this thread; the dialog
                    // AddRefs the item it keeps.
                    unsafe { base.SetFolder(&item) }
                        .map_err(|_| invalid("native dialog folder could not be set"))?;
                }
            }
            if let Some(name) = name {
                let name = wide(name);
                // SAFETY: NUL-terminated buffer that outlives the call; the
                // dialog copies it.
                unsafe { base.SetFileName(PCWSTR(name.as_ptr())) }
                    .map_err(|_| invalid("native dialog file name could not be set"))?;
            }
        }
        Ok(Self {
            dialog,
            _filter_text: text,
            _filter_specs: specs,
            _default_extension: extension,
        })
    }

    /// A same-thread reference for [`WindowsDialogCloser::close`].
    #[must_use]
    pub fn closer(&self) -> WindowsDialogCloser {
        WindowsDialogCloser {
            dialog: self.dialog.base().clone(),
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
    pub fn show(&self, owner: HWND) -> Result<WindowsFileOutcome, IpcError> {
        let quiet = IdleQuiet::install(owner);
        // SAFETY: the dialog is live on its creating STA thread. `owner` is
        // passed by value; Show retains no Rust memory and returns only after the
        // dialog ends. The caller holds no lock or RefCell borrow across it.
        // https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-imodalwindow-show
        let shown = unsafe { self.dialog.base().Show(Some(owner)) };
        drop(quiet);
        let kind = self.dialog.kind();
        match map_show_hresult(shown.map_or_else(|error| error.code(), |()| S_OK), kind) {
            ShowStatus::Accepted => Ok(WindowsFileOutcome::Reply(self.accepted()?)),
            ShowStatus::Reply(reply) => Ok(WindowsFileOutcome::Reply(reply)),
            ShowStatus::Cleanup => Ok(WindowsFileOutcome::Cleanup),
            ShowStatus::Failed(_) => Err(invalid("native file dialog Show failed")),
        }
    }

    /// The selection as the dialog returned it, checked only by the shared
    /// validator: pinned Electron returns a selection outside the selected
    /// filter group unchanged (`file_dialog_win.cc`, Electron 694f458).
    #[allow(unsafe_code, reason = "GH1189 Save GetResult")]
    fn accepted(&self) -> Result<DialogReplyV1, IpcError> {
        let reply = match &self.dialog {
            Dialog::Open { dialog, .. } => DialogReplyV1::Open {
                canceled: false,
                file_paths: selected_paths(dialog)?,
            },
            Dialog::Save(dialog) => {
                // SAFETY: called only after Show returned S_OK on this thread;
                // the item is an owned interface released on drop.
                let item = unsafe { dialog.GetResult() }
                    .map_err(|_| invalid("native Save returned no location"))?;
                DialogReplyV1::Save {
                    canceled: false,
                    file_path: file_system_path(&item)?,
                }
            }
        };
        validate_dialog_reply(&reply)?;
        Ok(reply)
    }
}

#[allow(unsafe_code, reason = "GH1189 IFileOpenDialog result enumeration")]
fn selected_paths(dialog: &IFileOpenDialog) -> Result<Vec<String>, IpcError> {
    // SAFETY: called only after Show returned S_OK on this thread; the
    // returned array is an owned interface released on drop.
    let items =
        unsafe { dialog.GetResults() }.map_err(|_| invalid("native Open returned no selection"))?;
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
        .map_err(|_| invalid("native selection has no file-system path"))?;
    if raw.is_null() {
        // Nothing was allocated, so there is nothing to free.
        return Err(invalid("native selection has no file-system path"));
    }
    // SAFETY: `raw` is the non-null, NUL-terminated allocation above, read once
    // before it is freed below; the slice does not outlive this statement.
    let path = String::from_utf16(unsafe { raw.as_wide() });
    // SAFETY: frees the non-null GetDisplayName allocation exactly once; `raw`
    // is not used afterwards.
    unsafe { CoTaskMemFree(Some(raw.as_ptr().cast())) };
    // Strict conversion: an unpaired surrogate is refused, never replaced.
    path.map_err(|_| invalid("native path is not valid UTF-16"))
}

#[cfg(test)]
#[path = "windows_file/tests.rs"]
mod tests;
