//! Pure Windows Open/Save mapping. Showing the real COM dialog is a native-run gate.

use super::{
    FileKind, HWND, ShowStatus, WindowsFileDialog, default_type, dismiss, filter_pattern,
    hint_is_directory, hint_parts, installs_file_types, map_show_hresult, open_flags, save_flags,
    shell_folder, supports_hint, supports_open, supports_save, wide,
};
use crate::dialog::{DialogReplyV1, FileDialogFilter, OpenDialogOptions, OpenProperty};
use crate::dialog::{SaveDialogOptions, validate_dialog_reply};
use std::cell::Cell;
use std::path::Path;
use windows::Win32::Foundation::{E_ABORT, E_FAIL, ERROR_CANCELLED, S_OK};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Shell::{
    FILEOPENDIALOGOPTIONS, FOS_ALLOWMULTISELECT, FOS_CREATEPROMPT, FOS_FORCEFILESYSTEM,
    FOS_NOTESTFILECREATE, FOS_OVERWRITEPROMPT, FOS_PICKFOLDERS,
};

#[test]
fn user_cancel_is_an_empty_reply_and_close_abort_is_cleanup_only() {
    assert_eq!(
        map_show_hresult(ERROR_CANCELLED.to_hresult(), FileKind::Open),
        ShowStatus::Reply(DialogReplyV1::Open {
            canceled: true,
            file_paths: Vec::new(),
        })
    );
    assert_eq!(
        map_show_hresult(ERROR_CANCELLED.to_hresult(), FileKind::Save),
        ShowStatus::Reply(DialogReplyV1::Save {
            canceled: true,
            file_path: String::new(),
        })
    );
    for kind in [FileKind::Open, FileKind::Save] {
        assert_eq!(map_show_hresult(E_ABORT, kind), ShowStatus::Cleanup);
        assert_eq!(map_show_hresult(S_OK, kind), ShowStatus::Accepted);
        assert_eq!(map_show_hresult(E_FAIL, kind), ShowStatus::Failed(E_FAIL));
    }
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

fn group(name: &str, extensions: &[&str]) -> FileDialogFilter {
    FileDialogFilter {
        name: name.to_owned(),
        extensions: extensions.iter().map(|ext| (*ext).to_owned()).collect(),
    }
}

#[test]
fn path_hints_must_be_drive_rooted_and_filters_are_admitted() {
    let plain = OpenDialogOptions {
        default_path: None,
        filters: vec![group("Diagrams", &["drawio"])],
        properties: vec![OpenProperty::OpenFile],
    };
    assert!(supports_open(&plain));
    for hint in ["C:\\fixture", "C:\\fixture\\name.drawio", "z:\\"] {
        assert!(supports_hint(Some(&hint.to_owned())), "{hint}");
    }
    for hint in [
        "name.drawio",
        "fixture\\name.drawio",
        "C:name.drawio",
        "\\\\srv\\share\\x",
        "\\\\?\\C:\\x",
        "\\\\.\\pipe\\x",
        "C:\\a\\..\\b",
    ] {
        assert!(!supports_hint(Some(&hint.to_owned())), "{hint}");
    }
    let save = SaveDialogOptions {
        default_path: Some("\\\\srv\\share\\x.xml".to_owned()),
        filters: Vec::new(),
        security_scoped_bookmarks: false,
    };
    assert!(!supports_save(&save));
    assert!(supports_save(&SaveDialogOptions {
        default_path: Some("C:\\out\\x.xml".to_owned()),
        ..save
    }));
}

#[test]
fn hints_split_like_electron_and_patterns_keep_each_group() {
    let file = Path::new("C:\\out\\diagram.drawio");
    assert_eq!(
        hint_parts(file, false),
        (Some(Path::new("C:\\out")), Some("diagram.drawio"))
    );
    let folder = Path::new("C:\\out");
    assert_eq!(hint_parts(folder, true), (Some(folder), None));
    assert_eq!(
        filter_pattern(&group("XML", &["xml", "svg"])),
        "*.xml;*.svg"
    );
    assert_eq!(filter_pattern(&group("All Files", &["*"])), "*.*");
}

#[test]
fn a_forward_slash_hint_reaches_the_shell_with_backslashes() {
    let hint = Path::new("C:/fixture/x.xml");
    assert!(supports_hint(Some(&"C:/fixture/x.xml".to_owned())));
    let (folder, name) = hint_parts(hint, false);
    assert_eq!(name, Some("x.xml"));
    assert_eq!(
        folder.and_then(shell_folder).as_deref(),
        Some("C:\\fixture")
    );
    assert_eq!(
        shell_folder(Path::new("C:\\out")).as_deref(),
        Some("C:\\out")
    );
}

#[test]
fn a_trailing_separator_marks_a_missing_hint_as_a_folder() {
    let temp = tempfile::tempdir().expect("temp dir");
    let missing = temp.path().join("new");
    let missing = missing.to_str().expect("UTF-8 temp path");
    // Electron's IsDirectory: a missing path is a folder only with a trailing separator.
    assert!(hint_is_directory(&format!("{missing}\\")));
    assert!(hint_is_directory(&format!("{missing}/")));
    assert!(!hint_is_directory(missing));
    // An existing path keeps its own type.
    assert!(hint_is_directory(
        temp.path().to_str().expect("UTF-8 temp path")
    ));
    let file = temp.path().join("diagram.drawio");
    std::fs::write(&file, b"").expect("fixture file");
    assert!(!hint_is_directory(file.to_str().expect("UTF-8 temp path")));
}

#[test]
fn the_default_type_is_the_first_group_that_is_not_all_files() {
    // Pinned Electron: SetFileTypeIndex(i + 1) and SetDefaultExtension of the
    // first extension, without the dot, for the first non-`*.*` group.
    let xml_text = &[group("XML", &["xml", "svg"]), group("Text", &["txt"])];
    assert_eq!(default_type(xml_text), Some((1, "xml")));
    let all_first = &[group("All Files", &["*"]), group("XML", &["xml"])];
    assert_eq!(default_type(all_first), Some((2, "xml")));
    assert_eq!(default_type(&[group("All Files", &["*"])]), None);
    assert_eq!(default_type(&[]), None);
}

#[test]
fn save_never_creates_the_file() {
    // FileSaveDialog defaults include an overwrite prompt; Keld adds no
    // create prompt and turns off the dialog's own test-file creation.
    let flags = save_flags(FOS_OVERWRITEPROMPT);
    assert!(flags.contains(FOS_NOTESTFILECREATE));
    assert!(flags.contains(FOS_FORCEFILESYSTEM));
    assert!(!flags.contains(FOS_CREATEPROMPT));
}

#[test]
fn save_reply_paths_pass_the_shared_validator() {
    let save = |path: &str| DialogReplyV1::Save {
        canceled: false,
        file_path: path.to_owned(),
    };
    assert!(validate_dialog_reply(&save("C:\\out\\x.xml")).is_ok());
    for path in ["x.xml", "\\\\srv\\share\\x.xml", "C:x.xml", "/tmp/x.xml"] {
        assert!(validate_dialog_reply(&save(path)).is_err(), "{path}");
    }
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
    assert!(dismiss(|| false, || None, |_: HWND| true).is_err());
}

#[test]
#[allow(
    unsafe_code,
    reason = "test-thread STA around a dialog that is never shown"
)]
fn directory_with_filters_prepares_and_accepts_a_folder_result() {
    let filters = vec![group("Diagrams", &["drawio"])];
    assert!(
        !installs_file_types(true, true),
        "a folder picker gets no file types"
    );
    assert!(installs_file_types(true, false));
    // SAFETY: this test thread enters an STA once and leaves it below, after
    // the dialog is released. No window is shown.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .expect("STA");
    let prepared = WindowsFileDialog::prepare_open(&OpenDialogOptions {
        default_path: None,
        filters: filters.clone(),
        properties: vec![OpenProperty::OpenDirectory, OpenProperty::OpenFile],
    })
    .map(drop);
    // SAFETY: balances the CoInitializeEx above; the dialog was dropped.
    unsafe { CoUninitialize() };
    prepared.expect("SetFileTypes is not called under FOS_PICKFOLDERS");
    let folder = DialogReplyV1::Open {
        canceled: false,
        file_paths: vec!["C:\\fixture\\folder".to_owned()],
    };
    assert!(validate_dialog_reply(&folder).is_ok());
}

#[test]
fn unicode_names_pass_through_unchanged() {
    let unicode = group("\u{dc}n\u{ef}c\u{f8}d\u{e9}", &["drawio"]);
    let name = wide(&unicode.name);
    assert_eq!(name.last(), Some(&0));
    assert_eq!(
        String::from_utf16(&name[..name.len() - 1]).expect("UTF-16"),
        unicode.name
    );
    assert_eq!(filter_pattern(&unicode), "*.drawio");
    let path = "C:\\dir\\\u{e9}.drawio";
    assert!(supports_hint(Some(&path.to_owned())));
    let reply = DialogReplyV1::Open {
        canceled: false,
        file_paths: vec![path.to_owned()],
    };
    assert!(validate_dialog_reply(&reply).is_ok());
}

#[test]
fn an_empty_group_fails_closed() {
    assert!(
        crate::dialog::validate_open_options(&OpenDialogOptions {
            default_path: None,
            filters: vec![group("Empty", &[])],
            properties: vec![OpenProperty::OpenFile],
        })
        .is_err()
    );
}

#[test]
fn filter_patterns_the_dialog_would_widen_are_refused() {
    let open = |extension: &str| OpenDialogOptions {
        default_path: None,
        filters: vec![group("G", &[extension])],
        properties: vec![OpenProperty::OpenFile],
    };
    for extension in ["*", "drawio", "tar.gz", "\u{e9}"] {
        assert!(supports_open(&open(extension)), "{extension}");
    }
    for extension in ["a;b", "a?", "a*", "a b", "a\tb", "a\u{a0}b"] {
        assert!(!supports_open(&open(extension)), "{extension}");
        assert!(!supports_save(&SaveDialogOptions {
            default_path: None,
            filters: open(extension).filters,
            security_scoped_bookmarks: false,
        }));
    }
}

#[test]
fn a_compound_extension_keeps_its_full_windows_pattern() {
    assert_eq!(filter_pattern(&group("Archives", &["tar.gz"])), "*.tar.gz");
}
