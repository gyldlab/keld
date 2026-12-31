//! Pure Windows Open mapping; the real COM dialog is a native-run gate.

use super::{HWND, ShowStatus, dismiss, map_show_hresult, open_flags, supports};
use crate::dialog::{DialogReplyV1, FileDialogFilter, OpenDialogOptions, OpenProperty};
use std::cell::Cell;
use windows::Win32::Foundation::{E_ABORT, E_FAIL, ERROR_CANCELLED, S_OK};
use windows::Win32::UI::Shell::{
    FILEOPENDIALOGOPTIONS, FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS,
};

#[test]
fn user_cancel_is_an_empty_reply_and_close_abort_is_cleanup_only() {
    assert_eq!(
        map_show_hresult(ERROR_CANCELLED.to_hresult()),
        ShowStatus::Reply(DialogReplyV1::Open {
            canceled: true,
            file_paths: Vec::new(),
        })
    );
    assert_eq!(map_show_hresult(E_ABORT), ShowStatus::Cleanup);
    assert_eq!(map_show_hresult(S_OK), ShowStatus::Accepted);
    assert_eq!(map_show_hresult(E_FAIL), ShowStatus::Failed(E_FAIL));
}

#[test]
fn combined_file_and_directory_flags_show_the_directory_picker() {
    let none = FILEOPENDIALOGOPTIONS(0);
    let combined = open_flags(none, &[OpenProperty::OpenFile, OpenProperty::OpenDirectory]);
    assert!(combined.contains(FOS_PICKFOLDERS));
    assert!(combined.contains(FOS_FORCEFILESYSTEM));

    for file_mode in [&[][..], &[OpenProperty::OpenFile]] {
        let flags = open_flags(none, file_mode);
        assert!(!flags.contains(FOS_PICKFOLDERS));
        assert!(flags.contains(FOS_FORCEFILESYSTEM));
    }
    let folders = open_flags(
        none,
        &[OpenProperty::OpenDirectory, OpenProperty::MultiSelections],
    );
    assert!(folders.contains(FOS_PICKFOLDERS) && folders.contains(FOS_ALLOWMULTISELECT));
    assert!(!open_flags(none, &[OpenProperty::OpenFile]).contains(FOS_ALLOWMULTISELECT));
}

#[test]
fn filters_and_path_hints_are_refused_until_their_oracle_exists() {
    let plain = OpenDialogOptions {
        default_path: None,
        filters: Vec::new(),
        properties: vec![OpenProperty::OpenFile],
    };
    assert!(supports(&plain));
    let hinted = OpenDialogOptions {
        default_path: Some(String::from("C:\\fixture")),
        ..plain.clone()
    };
    assert!(!supports(&hinted));
    let filtered = OpenDialogOptions {
        filters: vec![FileDialogFilter {
            name: String::from("Diagrams"),
            extensions: vec![String::from("drawio")],
        }],
        ..plain
    };
    assert!(!supports(&filtered));
}

#[test]
fn every_close_attempt_also_posts_wm_close_to_a_live_dialog_window() {
    // A comparison token only. It never reaches a Windows API.
    let dialog = HWND(std::ptr::without_provenance_mut(7));
    let posted = Cell::new(None);
    // A settled dialog's Close is a no-op S_OK: WM_CLOSE must still go out.
    assert!(
        dismiss(
            || true,
            || Some(dialog),
            |window| {
                posted.set(Some(window));
                true
            }
        )
        .is_ok()
    );
    assert_eq!(posted.get(), Some(dialog));
    // Before the dialog window exists only Close can be sent.
    posted.set(None);
    assert!(
        dismiss(
            || true,
            || None,
            |window| {
                posted.set(Some(window));
                true
            }
        )
        .is_ok()
    );
    assert_eq!(posted.get(), None);
    // Either path alone is a delivered attempt; neither is a refusal.
    assert!(dismiss(|| false, || Some(dialog), |_| true).is_ok());
    assert!(dismiss(|| false, || Some(dialog), |_| false).is_err());
    assert!(dismiss(|| false, || None, |_| true).is_err());
}
