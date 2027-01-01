//! Pure Windows Message mapping against pinned Electron `message_box_win.cc`
//! and `dialog.ts` (694f458). Showing the real task dialog is a native-run gate.

use super::{
    ButtonPlan, Callback, WindowsMessageCloser, WindowsMessageDialog, button_plan, cancel_index,
    message_reply, on_notification, supports_message,
};
use crate::dialog::{DialogReplyV1, MessageKind, MessageOptions};
use std::cell::Cell;
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, S_FALSE, S_OK, WPARAM};
use windows::Win32::UI::Controls::{
    TASKDIALOG_COMMON_BUTTON_FLAGS, TDCBF_NO_BUTTON, TDCBF_OK_BUTTON, TDCBF_YES_BUTTON,
    TDF_USE_COMMAND_LINKS, TDF_VERIFICATION_FLAG_CHECKED, TDN_BUTTON_CLICKED, TDN_CREATED,
    TDN_DESTROYED,
};
use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDNO, IDOK, IDYES};
use windows::core::BOOL;

fn options(buttons: &[&str]) -> MessageOptions {
    MessageOptions {
        message: "The document has unsaved changes.".to_owned(),
        kind: MessageKind::Question,
        buttons: buttons.iter().map(|label| (*label).to_owned()).collect(),
        default_id: None,
        cancel_id: None,
        normalize_access_keys: false,
        title: None,
        detail: None,
        no_link: false,
        checkbox_label: None,
        checkbox_checked: None,
    }
}

/// The pinned draw.io Windows dirty-close request.
fn drawio() -> MessageOptions {
    MessageOptions {
        default_id: Some(0),
        cancel_id: Some(2),
        no_link: true,
        normalize_access_keys: true,
        title: Some("Confirm".to_owned()),
        ..options(&["&Save", "&Discard Changes", "Cancel"])
    }
}

#[test]
fn drawio_buttons_map_to_save_discard_cancel_and_escape_to_cancel() {
    let plan = button_plan(&drawio());
    // noLink: every label is a custom button in caller order, no links.
    assert_eq!(plan.custom, [(100, 0), (101, 1), (102, 2)]);
    assert_eq!(plan.common, TASKDIALOG_COMMON_BUTTON_FLAGS(0));
    assert!(!plan.command_links);
    assert_eq!(plan.default_button, 100, "Enter is Save");
    // Windows order: Save 0, Discard Changes 1, Cancel 2 (spec D-4). The
    // macOS order (Cancel 1, Discard 2) would fail here (AC-5 A).
    assert_eq!(
        [100, 101, 102].map(|id| plan.response(id)),
        [0, 1, 2],
        "clicked index"
    );
    // Esc, the close button and WM_CLOSE end as IDCANCEL: the cancel index.
    assert_eq!(plan.response(IDCANCEL.0), 2);
}

#[test]
fn common_labels_become_native_buttons_and_others_command_links() {
    let plan = button_plan(&MessageOptions {
        default_id: Some(1),
        ..options(&["Yes", "No", "Maybe"])
    });
    assert_eq!(plan.common, TDCBF_YES_BUTTON | TDCBF_NO_BUTTON);
    assert_eq!(plan.custom, [(102, 2)]);
    assert!(plan.command_links);
    assert!(plan.flags(false).contains(TDF_USE_COMMAND_LINKS));
    assert_eq!(plan.default_button, IDNO.0, "a common default uses its id");
    assert_eq!(
        [IDYES.0, IDNO.0, 102].map(|id| plan.response(id)),
        [0, 1, 2]
    );
    // Without cancelId the "No" label is the cancel index (dialog.ts).
    assert_eq!(plan.cancel, 1);
    assert_eq!(plan.response(IDCANCEL.0), 1);
}

#[test]
fn a_native_cancel_button_beats_cancel_id() {
    // Pinned Electron `message_box_win.cc:294-301`: with links allowed, a
    // label that becomes the native Cancel button owns Esc and the close
    // button, so they return its index, not `cancelId` (spec D-4).
    let plan = button_plan(&MessageOptions {
        cancel_id: Some(2),
        ..options(&["OK", "Cancel", "Later"])
    });
    assert_eq!(plan.cancel, 2, "cancelId is still the fallback");
    assert_eq!(plan.response(IDCANCEL.0), 1);
}

#[test]
fn a_repeated_common_label_keeps_its_last_index() {
    let plan = button_plan(&options(&["OK", "ok"]));
    assert_eq!(plan.common, TDCBF_OK_BUTTON);
    assert_eq!(plan.common_index, [(IDOK.0, 1)]);
    assert_eq!(plan.response(IDOK.0), 1);
}

#[test]
fn cancel_index_follows_electron_defaults() {
    let mut value = options(&["One", "Two", "Three"]);
    assert_eq!(cancel_index(&value), 0);
    value.default_id = Some(0);
    assert_eq!(cancel_index(&value), 1, "never the default button");
    value.buttons[2] = "CANCEL".to_owned();
    assert_eq!(cancel_index(&value), 2);
    value.cancel_id = Some(0);
    assert_eq!(cancel_index(&value), 0, "an explicit cancelId wins");
    let single = MessageOptions {
        default_id: Some(0),
        ..options(&["Only"])
    };
    assert_eq!(cancel_index(&single), 0);
}

#[test]
fn no_buttons_show_the_native_ok_which_returns_the_cancel_index() {
    let plan = button_plan(&MessageOptions {
        default_id: Some(0),
        ..options(&[])
    });
    assert_eq!(plan.common, TASKDIALOG_COMMON_BUTTON_FLAGS(0));
    assert_eq!(plan.custom, Vec::<(i32, usize)>::new());
    assert_eq!(plan.default_button, 0, "no button to default to");
    assert_eq!(plan.allowed, [IDOK.0]);
    assert!(plan.admits_click(IDOK.0));
    assert_eq!(plan.response(IDOK.0), 0);
}

#[test]
fn only_declared_ids_and_idcancel_may_end_the_dialog() {
    let state = Callback {
        plan: button_plan(&drawio()),
        window: Cell::new(None),
    };
    let click =
        |id: usize| on_notification(&state, HWND::default(), TDN_BUTTON_CLICKED, WPARAM(id));
    for id in [100, 101, 102] {
        assert_eq!(click(id), S_OK, "{id}");
    }
    assert_eq!(click(IDCANCEL.0 as usize), S_OK);
    for foreign in [IDOK.0 as usize, 99, 103, usize::MAX] {
        assert_eq!(click(foreign), S_FALSE, "{foreign} is ignored");
    }
}

#[test]
fn the_callback_records_the_dialog_window_until_it_is_destroyed() {
    let state = Rc::new(Callback {
        plan: button_plan(&drawio()),
        window: Cell::new(None),
    });
    let hwnd = HWND(std::ptr::without_provenance_mut(0x1234));
    assert_eq!(on_notification(&state, hwnd, TDN_CREATED, WPARAM(0)), S_OK);
    assert_eq!(state.window.get(), Some(0x1234));
    assert_eq!(
        on_notification(&state, hwnd, TDN_DESTROYED, WPARAM(0)),
        S_OK
    );
    assert_eq!(state.window.get(), None);
    // No window: the closer reports it so Core retries, never a success.
    let closer = WindowsMessageCloser { callback: state };
    assert!(closer.close().is_err());
}

#[test]
fn the_reply_carries_the_final_checkbox_state_in_both_directions() {
    let plan = button_plan(&drawio());
    let reply = |checkbox, checked| message_reply(&plan, 101, checkbox, BOOL(checked));
    // Unchecked -> checked and checked -> unchecked: the final native value.
    assert_eq!(
        reply(true, 1),
        DialogReplyV1::Message {
            response: 1,
            checkbox_checked: true
        }
    );
    assert_eq!(
        reply(true, 0),
        DialogReplyV1::Message {
            response: 1,
            checkbox_checked: false
        }
    );
    // No checkbox shown: false whatever the out parameter holds.
    assert_eq!(
        reply(false, 1),
        DialogReplyV1::Message {
            response: 1,
            checkbox_checked: false
        }
    );
}

#[test]
fn only_an_initially_checked_box_sets_the_native_flag() {
    let plan: ButtonPlan = button_plan(&drawio());
    assert!(plan.flags(true).contains(TDF_VERIFICATION_FLAG_CHECKED));
    assert!(!plan.flags(false).contains(TDF_VERIFICATION_FLAG_CHECKED));
}

#[test]
fn text_with_nul_is_refused_and_ordinary_text_is_admitted() {
    assert!(supports_message(&drawio()));
    let mut value = drawio();
    value.buttons[1] = "Dis\0card".to_owned();
    assert!(!supports_message(&value));
    for field in 0..4 {
        let mut value = drawio();
        let text = Some("a\0b".to_owned());
        match field {
            0 => value.message = "a\0b".to_owned(),
            1 => value.title = text,
            2 => value.detail = text,
            _ => value.checkbox_label = text,
        }
        assert!(!supports_message(&value), "field {field}");
        // Refused for the NUL itself, before the Common Controls 6 lookup.
        let Err(error) = WindowsMessageDialog::prepare(&value) else {
            panic!("field {field}: NUL text must be refused");
        };
        assert!(error.to_string().contains("NUL"), "field {field}: {error}");
    }
}

#[test]
fn an_initial_checkbox_state_without_a_label_is_refused_before_ui() {
    for label in [None, Some(String::new())] {
        let value = MessageOptions {
            checkbox_label: label,
            checkbox_checked: Some(true),
            ..drawio()
        };
        let Err(error) = WindowsMessageDialog::prepare(&value) else {
            panic!("an invalid checkbox must be refused");
        };
        assert!(error.to_string().contains("checkbox"), "{error}");
    }
}

/// This test binary has no Common Controls 6 manifest, so `comctl32.dll` is
/// version 5 without `TaskDialogIndirect`: a typed refusal, and the binary
/// still loads (no static import).
#[test]
fn a_process_without_common_controls_6_gets_a_typed_refusal() {
    let Err(error) = WindowsMessageDialog::prepare(&drawio()) else {
        panic!("this test process has no Common Controls 6 activation");
    };
    assert!(error.to_string().contains("Common Controls 6"), "{error}");
}
