//! A dialog must drain after its parent window closes, on real `AppKit` panels.
//!
//! `AppKit` needs the main thread, which libtest never gives a test. So this
//! binary has no harness and answers nextest's listing itself.

#[cfg(target_os = "macos")]
const CASES: [&str; 6] = [
    "message-parent-closed",
    "open-parent-closed",
    "save-parent-closed",
    "message-cancelled-then-closed",
    "open-cancelled-then-closed",
    "save-cancelled-then-closed",
];

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--list") {
        if !args.iter().any(|arg| arg == "--ignored") {
            for case in CASES {
                println!("{case}: test");
            }
        }
        return Ok(());
    }
    let selected: Vec<&String> = args.iter().filter(|arg| !arg.starts_with('-')).collect();
    for case in CASES {
        if selected.is_empty() || selected.iter().any(|name| case.contains(name.as_str())) {
            macos::run(case)?;
            println!("test {case} ... ok");
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
mod macos {
    use std::error::Error;
    use std::time::{Duration, Instant};

    use keld_native::dialog::macos_file::MacFilePanel;
    use keld_native::dialog::macos_message::MacMessagePanel;
    use keld_native::dialog::{MessageKind, MessageOptions, OpenDialogOptions, SaveDialogOptions};
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSEventMask, NSPanel};
    use objc2_foundation::{NSDate, NSSize, NSString};

    enum Panel {
        Message(MacMessagePanel),
        File(MacFilePanel),
    }

    impl Panel {
        fn request_cancel(&mut self) -> Result<bool, String> {
            match self {
                Self::Message(panel) => panel.request_cancel(),
                Self::File(panel) => panel.request_cancel(),
            }
            .map_err(|error| error.to_string())
        }

        fn drained(&mut self) -> Result<bool, String> {
            match self {
                Self::Message(panel) => panel.poll_outcome().map(|_| panel.quiescent()),
                Self::File(panel) => panel.poll_outcome().map(|_| panel.quiescent()),
            }
            .map_err(|error| error.to_string())
        }
    }

    fn turn(application: &NSApplication) {
        let until = NSDate::dateWithTimeIntervalSinceNow(0.02);
        let event = application.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::Any,
            Some(&until),
            // The value of `NSDefaultRunLoopMode`; reading that static needs unsafe.
            &NSString::from_str("kCFRunLoopDefaultMode"),
            true,
        );
        if let Some(event) = event {
            application.sendEvent(&event);
        }
    }

    pub(super) fn run(case: &str) -> Result<(), Box<dyn Error>> {
        let main = MainThreadMarker::new().ok_or("the case must run on the main thread")?;
        let application = NSApplication::sharedApplication(main);
        application.finishLaunching();

        let parent = NSPanel::new(main);
        parent.setContentSize(NSSize::new(480.0, 320.0));
        parent.setHidesOnDeactivate(false);
        parent.orderFrontRegardless();
        let mut panel = if case.starts_with("message") {
            let mut panel = MacMessagePanel::prepare(
                main,
                &MessageOptions {
                    message: "Fixture".to_owned(),
                    kind: MessageKind::None,
                    buttons: vec![],
                    default_id: None,
                    cancel_id: None,
                    normalize_access_keys: false,
                    title: None,
                    detail: None,
                    no_link: false,
                    checkbox_label: None,
                    checkbox_checked: None,
                },
            )?;
            panel.begin_sheet(&parent)?;
            Panel::Message(panel)
        } else {
            let mut panel = if case.starts_with("open") {
                MacFilePanel::prepare_open(
                    main,
                    &OpenDialogOptions {
                        default_path: None,
                        filters: vec![],
                        properties: vec![],
                    },
                )?
            } else {
                MacFilePanel::prepare_save(
                    main,
                    &SaveDialogOptions {
                        default_path: None,
                        filters: vec![],
                        security_scoped_bookmarks: false,
                    },
                )?
            };
            panel.begin_sheet(&parent)?;
            Panel::File(panel)
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        while parent.attachedSheet().is_none() {
            if Instant::now() >= deadline {
                return Err("AppKit never attached the sheet".into());
            }
            turn(&application);
        }

        // The Host closes the window first, or cancels and closes in one turn.
        if case.ends_with("cancelled-then-closed") {
            panel.request_cancel()?;
        }
        parent.close();
        while !panel.drained()? {
            if Instant::now() >= deadline {
                return Err(format!("{case}: the dialog never drained").into());
            }
            panel.request_cancel()?;
            turn(&application);
        }
        Ok(())
    }
}
