//! GH-1189 T-3 Windows Message dialog: `TaskDialogIndirect` on the Host's
//! existing STA UI thread, mapped like pinned Electron's `message_box_win.cc`
//! (694f458). Core admits it only behind its debug test-hook gate and owns
//! Guard, parent identity, custody and the cleanup cause.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::OnceLock;

use keld_ipc::IpcError;
use windows::Win32::Foundation::{HWND, LPARAM, S_FALSE, S_OK, WPARAM};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOG_COMMON_BUTTON_FLAGS, TASKDIALOG_FLAGS, TASKDIALOG_NOTIFICATIONS,
    TASKDIALOGCONFIG, TASKDIALOGCONFIG_0, TD_ERROR_ICON, TD_INFORMATION_ICON, TD_WARNING_ICON,
    TDCBF_CANCEL_BUTTON, TDCBF_CLOSE_BUTTON, TDCBF_NO_BUTTON, TDCBF_OK_BUTTON, TDCBF_RETRY_BUTTON,
    TDCBF_YES_BUTTON, TDF_ALLOW_DIALOG_CANCELLATION, TDF_POSITION_RELATIVE_TO_WINDOW,
    TDF_SIZE_TO_CONTENT, TDF_USE_COMMAND_LINKS, TDF_VERIFICATION_FLAG_CHECKED, TDN_BUTTON_CLICKED,
    TDN_CREATED, TDN_DESTROYED,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDCANCEL, IDCLOSE, IDNO, IDOK, IDRETRY, IDYES, MESSAGEBOX_RESULT,
};
use windows::core::{BOOL, HRESULT, PCWSTR, s, w};

use super::windows_file::{own_live_window, post_close, wide};
use super::windows_idle::IdleQuiet;
use super::{DialogReplyV1, MessageKind, MessageOptions, validate_message_options};

fn invalid(detail: &'static str) -> IpcError {
    IpcError::Protocol { detail }
}

/// Electron's first custom button id: small ids belong to Windows.
const ID_START: i32 = 100;

/// Whether the Windows adapter admits these Message options. A NUL would cut
/// a `PCWSTR` short and show text the caller did not send, so it gets the
/// Host's typed refusal before any reservation.
#[must_use]
pub fn supports_message(options: &MessageOptions) -> bool {
    let texts = [
        Some(&options.message),
        options.title.as_ref(),
        options.detail.as_ref(),
        options.checkbox_label.as_ref(),
    ];
    !texts
        .into_iter()
        .flatten()
        .chain(&options.buttons)
        .any(|text| text.contains('\0'))
}

/// Pinned Electron's `dialog.ts` default when `cancelId` is absent: index 1
/// when `defaultId` is 0 with several buttons, else 0, unless a button is
/// labelled `cancel` or `no`. Windows leaves access keys untouched.
#[must_use]
fn cancel_index(options: &MessageOptions) -> u32 {
    options.cancel_id.unwrap_or_else(|| {
        options
            .buttons
            .iter()
            .position(|label| {
                label.eq_ignore_ascii_case("cancel") || label.eq_ignore_ascii_case("no")
            })
            .and_then(|index| u32::try_from(index).ok())
            .unwrap_or(u32::from(
                options.default_id == Some(0) && options.buttons.len() > 1,
            ))
    })
}

/// The common button of a label (`GetCommonID`), compared case-insensitively.
fn common_button(label: &str) -> Option<(TASKDIALOG_COMMON_BUTTON_FLAGS, MESSAGEBOX_RESULT)> {
    [
        ("ok", TDCBF_OK_BUTTON, IDOK),
        ("yes", TDCBF_YES_BUTTON, IDYES),
        ("no", TDCBF_NO_BUTTON, IDNO),
        ("cancel", TDCBF_CANCEL_BUTTON, IDCANCEL),
        ("retry", TDCBF_RETRY_BUTTON, IDRETRY),
        ("close", TDCBF_CLOSE_BUTTON, IDCLOSE),
    ]
    .into_iter()
    .find(|(name, ..)| label.eq_ignore_ascii_case(name))
    .map(|(_, flag, id)| (flag, id))
}

fn custom_id(index: usize) -> Option<i32> {
    i32::try_from(index).ok()?.checked_add(ID_START)
}

/// The native buttons of one Message, as Electron builds them.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ButtonPlan {
    /// `dwCommonButtons`; empty under `noLink`.
    common: TASKDIALOG_COMMON_BUTTON_FLAGS,
    /// Native common id to caller index; a repeated label keeps the last.
    common_index: Vec<(i32, u32)>,
    /// Custom buttons: native id and caller index, in caller order.
    custom: Vec<(i32, usize)>,
    /// `nDefaultButton`, or 0 for the native default.
    default_button: i32,
    /// Custom buttons become command links unless `noLink`.
    command_links: bool,
    /// Every id the dialog may end with; any other click is ignored.
    allowed: Vec<i32>,
    /// The index returned for any id that is not a declared button.
    cancel: u32,
}

/// Map the caller's ordered labels to native buttons (Electron
/// `ShowTaskDialogWstr`). The index count is bounded by the shared limit.
#[must_use]
fn button_plan(options: &MessageOptions) -> ButtonPlan {
    let mut common = TASKDIALOG_COMMON_BUTTON_FLAGS(0);
    let mut common_index: Vec<(i32, u32)> = Vec::new();
    let mut custom = Vec::new();
    for (index, label) in options.buttons.iter().enumerate() {
        let shared = (!options.no_link).then(|| common_button(label)).flatten();
        match (shared, u32::try_from(index), custom_id(index)) {
            (Some((flag, id)), Ok(position), _) => {
                common |= flag;
                common_index.retain(|(known, _)| *known != id.0);
                common_index.push((id.0, position));
            }
            (None, _, Some(id)) => custom.push((id, index)),
            _ => {}
        }
    }
    let default_button = options
        .default_id
        .and_then(|id| usize::try_from(id).ok())
        .and_then(|index| Some((index, options.buttons.get(index)?)))
        .and_then(|(index, label)| {
            match (!options.no_link).then(|| common_button(label)).flatten() {
                Some((_, id)) => Some(id.0),
                None => custom_id(index),
            }
        })
        .unwrap_or(0);
    let mut allowed: Vec<i32> = common_index.iter().map(|(id, _)| *id).collect();
    allowed.extend(custom.iter().map(|(id, _)| *id));
    if allowed.is_empty() {
        // No buttons: the dialog shows its own OK.
        allowed.push(IDOK.0);
    }
    ButtonPlan {
        common,
        common_index,
        command_links: !options.no_link && !custom.is_empty(),
        custom,
        default_button,
        allowed,
        cancel: cancel_index(options),
    }
}

impl ButtonPlan {
    /// The caller index for the id `TaskDialogIndirect` returned: a common
    /// button's index, a custom button's index, else the cancel index (Esc,
    /// the close button, the implicit OK).
    #[must_use]
    fn response(&self, id: i32) -> u32 {
        if let Some((_, index)) = self.common_index.iter().find(|(known, _)| *known == id) {
            return *index;
        }
        self.custom
            .iter()
            .find(|(known, _)| *known == id)
            .and_then(|(_, index)| u32::try_from(*index).ok())
            .unwrap_or(self.cancel)
    }

    /// Whether a `TDN_BUTTON_CLICKED` id may end the dialog. `IDCANCEL` (Esc,
    /// the close button, `WM_CLOSE`) always may; other ids must be declared,
    /// so a foreign message with a colliding id cannot dismiss it.
    #[must_use]
    fn admits_click(&self, id: i32) -> bool {
        id == IDCANCEL.0 || self.allowed.contains(&id)
    }

    fn flags(&self, checked: bool) -> TASKDIALOG_FLAGS {
        let mut flags =
            TDF_SIZE_TO_CONTENT | TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW;
        if self.command_links {
            flags |= TDF_USE_COMMAND_LINKS;
        }
        if checked {
            flags |= TDF_VERIFICATION_FLAG_CHECKED;
        }
        flags
    }
}

/// The main icon of a style; Question shows the information icon.
fn main_icon(kind: MessageKind) -> PCWSTR {
    match kind {
        MessageKind::None => PCWSTR::null(),
        MessageKind::Info | MessageKind::Question => TD_INFORMATION_ICON,
        MessageKind::Warning => TD_WARNING_ICON,
        MessageKind::Error => TD_ERROR_ICON,
    }
}

/// The shown reply: the caller index of the id and the final checkbox
/// state, `false` when no checkbox was shown.
#[must_use]
fn message_reply(plan: &ButtonPlan, id: i32, checkbox: bool, checked: BOOL) -> DialogReplyV1 {
    DialogReplyV1::Message {
        response: plan.response(id),
        checkbox_checked: checkbox && checked.as_bool(),
    }
}

/// `TaskDialogIndirect`'s ABI. comctl32 exports it only from version 6.
type TaskDialogIndirectFn =
    unsafe extern "system" fn(*const TASKDIALOGCONFIG, *mut i32, *mut i32, *mut BOOL) -> HRESULT;

/// Resolve `TaskDialogIndirect` once. keld-host's manifest activates
/// Common Controls 6, so `comctl32.dll` loads from `WinSxS`; a process without
/// it loads version 5, which has no such export, and gets `None`. A static
/// import would stop such a process (every test binary) from loading.
#[allow(
    unsafe_code,
    reason = "GH1189 LoadLibraryExW(comctl32)/GetProcAddress(TaskDialogIndirect)"
)]
fn task_dialog_indirect() -> Option<TaskDialogIndirectFn> {
    static RESOLVED: OnceLock<Option<TaskDialogIndirectFn>> = OnceLock::new();
    *RESOLVED.get_or_init(|| {
        // SAFETY: a static NUL-terminated name, no file handle, and the
        // System32-only search, after the process's activation context
        // redirection. The module is never freed, so the export below stays
        // valid for the process.
        // https://learn.microsoft.com/windows/win32/api/libloaderapi/nf-libloaderapi-loadlibraryexw
        let module =
            unsafe { LoadLibraryExW(w!("comctl32.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
                .ok()?;
        // SAFETY: a live module handle and a static NUL-terminated ANSI name.
        // https://learn.microsoft.com/windows/win32/api/libloaderapi/nf-libloaderapi-getprocaddress
        let export = unsafe { GetProcAddress(module, s!("TaskDialogIndirect")) }?;
        // SAFETY: the export named TaskDialogIndirect has exactly this
        // `extern "system"` signature (commctrl.h); only the pointer type
        // changes, between two function pointers of the same size.
        // https://learn.microsoft.com/windows/win32/api/commctrl/nf-commctrl-taskdialogindirect
        Some(unsafe {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, TaskDialogIndirectFn>(
                export,
            )
        })
    })
}

/// State the callback shares with the closer, on the UI thread only.
#[derive(Debug)]
struct Callback {
    plan: ButtonPlan,
    /// The dialog window from `TDN_CREATED` until `TDN_DESTROYED`.
    window: Cell<Option<isize>>,
}

/// What the callback does: record the real dialog window and ignore a click
/// on an id the dialog never declared. Nothing here can panic.
fn on_notification(
    state: &Callback,
    hwnd: HWND,
    notification: TASKDIALOG_NOTIFICATIONS,
    wparam: WPARAM,
) -> HRESULT {
    if notification == TDN_CREATED {
        state.window.set(Some(hwnd.0 as isize));
    } else if notification == TDN_DESTROYED {
        state.window.set(None);
    } else if notification == TDN_BUTTON_CLICKED
        && !i32::try_from(wparam.0).is_ok_and(|id| state.plan.admits_click(id))
    {
        return S_FALSE;
    }
    S_OK
}

/// `PFTASKDIALOGCALLBACK`, forwarding to [`on_notification`].
#[allow(
    unsafe_code,
    reason = "GH1189 TaskDialog callback reads its live Callback data"
)]
unsafe extern "system" fn task_dialog_callback(
    hwnd: HWND,
    notification: TASKDIALOG_NOTIFICATIONS,
    wparam: WPARAM,
    _lparam: LPARAM,
    data: isize,
) -> HRESULT {
    // SAFETY: `show` passes a pointer to the `Callback` its `Rc` keeps alive
    // for the whole synchronous TaskDialogIndirect call, the only time this
    // runs, on the same thread. Only a shared reference is formed; the
    // mutable part is a `Cell`, which the re-entered closer also only reads.
    let state = unsafe { &*(data as *const Callback) };
    on_notification(state, hwnd, notification, wparam)
}

/// One prepared task dialog. Its texts live with it and it stays on the STA
/// thread that shows it.
#[derive(Debug)]
pub struct WindowsMessageDialog {
    show: TaskDialogIndirectFn,
    callback: Rc<Callback>,
    checkbox: bool,
    checked: bool,
    icon: PCWSTR,
    title: Option<Vec<u16>>,
    instruction: Option<Vec<u16>>,
    content: Vec<u16>,
    verification: Option<Vec<u16>>,
    labels: Vec<Vec<u16>>,
}

/// A same-thread handle that dismisses the shown dialog.
#[derive(Debug)]
pub struct WindowsMessageCloser {
    callback: Rc<Callback>,
}

impl WindowsMessageCloser {
    /// Post `WM_CLOSE` to the live dialog window. With
    /// `TDF_ALLOW_DIALOG_CANCELLATION` the dialog ends as `IDCANCEL`; Core
    /// has already recorded why, so it is never a user Cancel. `Ok` means the
    /// message was posted, not that the dialog has gone.
    ///
    /// # Errors
    ///
    /// Returns an IPC error before `TDN_CREATED`, after `TDN_DESTROYED`, or
    /// when the post fails. Core repeats it on its bounded retry.
    pub fn close(&self) -> Result<(), IpcError> {
        let window = self
            .callback
            .window
            .get()
            .map(|handle| HWND(handle as *mut _))
            .and_then(own_live_window)
            .ok_or(invalid("native Message window is not live"))?;
        if post_close(&window) {
            Ok(())
        } else {
            Err(invalid("native Message refused WM_CLOSE"))
        }
    }
}

impl WindowsMessageDialog {
    /// Validate and lay out one Message without showing UI.
    ///
    /// # Errors
    ///
    /// Refuses invalid or unsupported options, and a process without Common
    /// Controls 6.
    pub fn prepare(options: &MessageOptions) -> Result<Self, IpcError> {
        validate_message_options(options)?;
        if !supports_message(options) {
            return Err(invalid("Windows Message text contains NUL"));
        }
        let show = task_dialog_indirect().ok_or(invalid(
            "TaskDialogIndirect is unavailable: Common Controls 6 is not active",
        ))?;
        let detail = options
            .detail
            .as_deref()
            .filter(|detail| !detail.is_empty());
        let label = options
            .checkbox_label
            .as_deref()
            .filter(|label| !label.is_empty());
        let plan = button_plan(options);
        let labels = plan
            .custom
            .iter()
            .map(|(_, index)| {
                options
                    .buttons
                    .get(*index)
                    .map_or_else(Vec::new, |text| wide(text))
            })
            .collect();
        Ok(Self {
            show,
            callback: Rc::new(Callback {
                plan,
                window: Cell::new(None),
            }),
            checkbox: label.is_some(),
            checked: label.is_some() && options.checkbox_checked.unwrap_or(false),
            icon: main_icon(options.kind),
            title: options
                .title
                .as_deref()
                .filter(|title| !title.is_empty())
                .map(wide),
            // Without detail the message is the plain content (Electron).
            instruction: detail.map(|_| wide(&options.message)),
            content: wide(detail.unwrap_or(&options.message)),
            verification: label.map(wide),
            labels,
        })
    }

    /// A same-thread handle for [`WindowsMessageCloser::close`].
    #[must_use]
    pub fn closer(&self) -> WindowsMessageCloser {
        WindowsMessageCloser {
            callback: Rc::clone(&self.callback),
        }
    }

    /// Run the modal task dialog owned by `owner`, a live, visible and
    /// enabled window the Host resolved on this thread just before the call.
    ///
    /// # Errors
    ///
    /// Reports a native failure; it is never button index zero. After a Keld
    /// dismissal the reply holds the cancel index, which Core discards for its
    /// recorded cleanup cause.
    #[allow(
        unsafe_code,
        reason = "GH1189 TaskDialogIndirect on the owning STA thread"
    )]
    pub fn show(&self, owner: HWND) -> Result<DialogReplyV1, IpcError> {
        let text = |value: &Option<Vec<u16>>| {
            value
                .as_ref()
                .map_or_else(PCWSTR::null, |value| PCWSTR(value.as_ptr()))
        };
        let plan = &self.callback.plan;
        let buttons: Vec<TASKDIALOG_BUTTON> = plan
            .custom
            .iter()
            .zip(&self.labels)
            .map(|((id, _), label)| TASKDIALOG_BUTTON {
                nButtonID: *id,
                pszButtonText: PCWSTR(label.as_ptr()),
            })
            .collect();
        let config = TASKDIALOGCONFIG {
            cbSize: u32::try_from(size_of::<TASKDIALOGCONFIG>())
                .map_err(|_| invalid("TASKDIALOGCONFIG size"))?,
            hwndParent: owner,
            dwFlags: plan.flags(self.checked),
            dwCommonButtons: plan.common,
            pszWindowTitle: text(&self.title),
            Anonymous1: TASKDIALOGCONFIG_0 {
                pszMainIcon: self.icon,
            },
            pszMainInstruction: text(&self.instruction),
            pszContent: PCWSTR(self.content.as_ptr()),
            cButtons: u32::try_from(buttons.len()).map_err(|_| invalid("too many buttons"))?,
            pButtons: if buttons.is_empty() {
                std::ptr::null()
            } else {
                buttons.as_ptr()
            },
            nDefaultButton: plan.default_button,
            pszVerificationText: text(&self.verification),
            pfCallback: Some(task_dialog_callback),
            lpCallbackData: Rc::as_ptr(&self.callback) as isize,
            ..TASKDIALOGCONFIG::default()
        };
        let mut id = 0_i32;
        let mut checked = BOOL(0);
        let quiet = IdleQuiet::install(owner);
        // SAFETY: on the STA UI thread that owns `owner`. `config`, the
        // NUL-terminated texts in `self`, `buttons` and the `Callback` behind
        // `lpCallbackData` all outlive this synchronous call, which retains
        // none of them. `id` and `checked` are writable locals. The caller
        // holds no lock or RefCell borrow; the callback and the re-entered
        // closer share only `Cell` state.
        // https://learn.microsoft.com/windows/win32/api/commctrl/nf-commctrl-taskdialogindirect
        let result = unsafe {
            (self.show)(
                &raw const config,
                &raw mut id,
                std::ptr::null_mut(),
                &raw mut checked,
            )
        };
        drop(quiet);
        if result.is_err() {
            return Err(invalid("native TaskDialogIndirect failed"));
        }
        Ok(message_reply(plan, id, self.checkbox, checked))
    }
}

#[cfg(test)]
#[path = "windows_message/tests.rs"]
mod tests;
