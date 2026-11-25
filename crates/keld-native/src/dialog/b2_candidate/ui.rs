//! Actual typed `AppKit` constructors and existing physical-drain adapters.
//! Never called by a fixture; compiled only. No native UI launch.
#![forbid(unsafe_code)]
use super::{Choice, Discovery, Purpose, Review, Stage, Stamp, poll_picker};
use crate::dialog::{
    DialogReplyV1, FileDialogFilter, MessageKind, MessageOptions, OpenDialogOptions, OpenProperty,
    SaveDialogOptions,
    macos_file::MacFilePanel,
    macos_message::{MacMessageOutcome, MacMessagePanel, MacMessageParent},
};
use keld_ipc::IpcError;
use objc2::MainThreadMarker;
use objc2::rc::Retained;

// In the future reviewed Core composition the native parent must come from
// the current authentic WindowRef resolver, never from the renderer.
struct PickerPanel {
    stamp: Stamp,
    panel: MacFilePanel,
    parent: Retained<MacMessageParent>,
}
impl PickerPanel {
    fn prepare(
        main: MainThreadMarker,
        stamp: Stamp,
        parent: Retained<MacMessageParent>,
    ) -> Result<Self, IpcError> {
        if stamp.stage != Stage::Picker {
            return Err(super::native_error());
        }
        let filters = vec![FileDialogFilter {
            name: "draw.io document".into(),
            extensions: vec!["drawio".into()],
        }];
        let panel = match stamp.key.purpose {
            Purpose::Open => MacFilePanel::prepare_open(
                main,
                &OpenDialogOptions {
                    default_path: None,
                    filters,
                    properties: vec![OpenProperty::OpenFile],
                },
            )?,
            Purpose::Existing => return Err(super::native_error()),
            Purpose::Fresh => MacFilePanel::prepare_save(
                main,
                &SaveDialogOptions {
                    default_path: None,
                    filters,
                    security_scoped_bookmarks: false,
                },
            )?,
        };
        Ok(Self {
            stamp,
            panel,
            parent,
        })
    }
    fn begin_sheet(&mut self) -> Result<(), IpcError> {
        self.panel.begin_sheet(&self.parent)
    }
    fn request_cancel(&mut self) -> Result<bool, IpcError> {
        self.panel.request_cancel()
    }
    fn quiescent(&self) -> bool {
        self.panel.quiescent()
    }
    fn poll_outcome(&mut self) -> Result<Option<(Stamp, Discovery)>, IpcError> {
        Ok(poll_picker(&mut self.panel, self.stamp.key.purpose)?
            .map(|outcome| (self.stamp, outcome)))
    }
}

struct ReviewPanel {
    stamp: Stamp,
    panel: MacMessagePanel,
    parent: Retained<MacMessageParent>,
    choices: Vec<Choice>,
}
impl ReviewPanel {
    fn prepare(
        main: MainThreadMarker,
        view: Review,
        parent: Retained<MacMessageParent>,
    ) -> Result<Self, IpcError> {
        if !matches!(
            view.stamp.stage,
            Stage::Object | Stage::Bytes | Stage::Fresh | Stage::Existing
        ) {
            return Err(super::native_error());
        }
        let options = MessageOptions {
            message: view.message.into(),
            kind: MessageKind::Question,
            buttons: view.labels(),
            default_id: Some(0),
            cancel_id: Some(0),
            normalize_access_keys: false,
            title: None,
            detail: None,
            no_link: false,
            checkbox_label: None,
            checkbox_checked: None,
        };
        let mut panel = MacMessagePanel::prepare(main, &options)?;
        panel.attach_b2_readonly_page(main, &view.body)?;
        Ok(Self {
            stamp: view.stamp,
            panel,
            parent,
            choices: view.choices,
        })
    }
    fn begin_sheet(&mut self) -> Result<(), IpcError> {
        self.panel.begin_sheet(&self.parent)
    }
    fn request_cancel(&mut self) -> Result<bool, IpcError> {
        self.panel.request_cancel()
    }
    fn quiescent(&self) -> bool {
        self.panel.quiescent()
    }
    fn poll_outcome(&mut self) -> Result<Option<(Stamp, Choice)>, IpcError> {
        let Some(outcome) = self.panel.poll_outcome()? else {
            return Ok(None);
        };
        if !self.panel.quiescent() {
            return Err(super::native_error());
        }
        let choice = match outcome {
            MacMessageOutcome::Selected(DialogReplyV1::Message {
                response,
                checkbox_checked: false,
            }) => *self
                .choices
                .get(response as usize)
                .ok_or_else(super::native_error)?,
            MacMessageOutcome::Dismissed => Choice::Cancel,
            MacMessageOutcome::Selected(_) => return Err(super::native_error()),
        };
        Ok(Some((self.stamp, choice)))
    }
}
