//! Replace the real document while Core still holds an event charge for it.
//! Every event must end in one receipt, and none may end the native session.
use super::{
    PreloadFixture, RendererBridgeOperation, RendererBridgeOutcome, WebviewId, WvError, failure,
    load,
};
use crate::engine::AppWindowCommand;
use crate::wv_link::WvDispatchCertainty;
use serde_json::json;
use std::sync::Arc;
use wry::WebViewExtMacOS;

const LOST: u32 = 1;
const LATE: u32 = 2;
const NEXT: u32 = 3;

fn process_lives(pid: i32) -> Result<bool, WvError> {
    std::process::Command::new("/bin/ps")
        .args(["-p", &pid.to_string()])
        .stdout(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .map_err(|error| failure(error.to_string()))
}

impl PreloadFixture<'_> {
    pub(super) fn advance_event_retired(
        &mut self,
        native: &super::NativeBuild<'_>,
        id: WebviewId,
    ) -> Result<(), WvError> {
        let bridge = self.platform.bridge(id)?;
        match self.progress.stage {
            0 if self.navigation.finished && bridge.fixture_ready() => {
                // The page answers an event addressed to another document with
                // silence. Give this one a foreign stamp to get that exactly.
                bridge.fixture_address_next_event_elsewhere();
                self.delivery.id = LOST;
                self.start_event(id, LOST, "fixture-old", vec![6, 0, 0])?;
                self.progress.stage = 1;
            }
            1 if self.delivery.quiesced => {
                if self.delivery.consumed || bridge.fixture_diagnostics()["pending_event"].is_null()
                {
                    return Err(failure("the foreign event was consumed or released"));
                }
                self.navigation.old_lease.clone_from(&self.navigation.lease);
                self.navigation.finished = false;
                self.progress.stage = 2;
                self.platform
                    .command(native, &self.events, load(id, 2, &self.query)?)?;
            }
            // Stage 3 is reached only by the real bridge's own receipt.
            3 if self.navigation.commits == 2
                && self.navigation.finished
                && self.platform.bridge(id)?.fixture_ready() =>
            {
                self.release_and_address_old_document(id)?;
                self.delivery.id = NEXT;
                self.delivery.quiesced = false;
                self.start_event(id, NEXT, "fixture-old", vec![6, 0, 0])?;
                self.progress.stage = 4;
            }
            4 if self.delivery.consumed && self.delivery.quiesced => {
                let state = bridge.fixture_diagnostics();
                if state["control_fault"] != false || state["consumed_receipts"] != 1 {
                    return Err(failure(format!("receipt census mismatch: {state}")));
                }
                self.ending.report = Some(json!({
                    "commits": self.navigation.commits,
                    "lost_event_receipt": "outcome-unknown",
                    "late_event_receipt": "not-dispatched",
                    "successor_event": self.delivery.disposition,
                }));
                self.ending.terminal = true;
            }
            _ => {}
        }
        Ok(())
    }

    /// `WebKit` fails the evaluation before it reports that the page's process
    /// died. That process ends here while this page is spinning.
    pub(super) fn advance_event_page_killed(&mut self, id: WebviewId) -> Result<(), WvError> {
        if self.progress.stage == 0
            && self.navigation.finished
            && self.platform.bridge(id)?.fixture_ready()
        {
            self.stick_page(id)?;
            let killed = std::process::Command::new("/bin/kill")
                .args(["-KILL", &self.stuck_process.to_string()])
                .status()
                .map_err(|error| failure(error.to_string()))?;
            if !killed.success() {
                return Err(failure("the page's own process was not found"));
            }
        } else if self.progress.stage == 3 {
            self.ending.report = Some(json!({ "lost_event_receipt": "outcome-unknown" }));
            self.ending.terminal = true;
        }
        Ok(())
    }

    /// Closing the window of a page that never returns from its script ends
    /// that window and its web process only. An event the page still held gets
    /// its one receipt, and another window still gets its own events.
    pub(super) fn advance_event_page_stuck(
        &mut self,
        native: &super::NativeBuild<'_>,
        id: WebviewId,
    ) -> Result<(), WvError> {
        if (2..4).contains(&self.progress.stage) {
            super::managed_windows::finish_pending_releases(
                &mut self.platform.views,
                &mut self.platform.bridges,
                &self.events,
            )?;
        }
        match self.progress.stage {
            0 if self.navigation.finished && self.platform.bridge(id)?.fixture_ready() => {
                self.stick_page(id)?;
                self.platform.command(
                    native,
                    &self.events,
                    AppWindowCommand::DestroyWindow { view: id },
                )?;
                if self.platform.views.is_empty() {
                    return Err(failure("the window closed without waiting for its page"));
                }
            }
            stage @ (2 | 3)
                if self.platform.views.is_empty()
                    && (stage == 3) == (self.case == "preload-event-page-stuck")
                    && !process_lives(self.stuck_process)? =>
            {
                self.navigation = super::NavigationObservation::default();
                self.platform.command(
                    native,
                    &self.events,
                    AppWindowCommand::CreateWindow {
                        build: 2,
                        width: 640,
                        height: 480,
                        x: None,
                        y: None,
                        original_source: Some(Arc::clone(self.source)),
                        preload_image: self.image.take(),
                    },
                )?;
                self.progress.stage = 4;
            }
            4 if self.navigation.finished && self.platform.bridge(id)?.fixture_ready() => {
                self.delivery.id = NEXT;
                self.start_event(id, NEXT, "fixture-old", vec![6, 0, 0])?;
                self.progress.stage = 5;
            }
            5 if self.delivery.consumed && self.delivery.quiesced => {
                self.ending.report = Some(json!({
                    "stuck_process_ended": true,
                    "next_window_event": self.delivery.disposition,
                }));
                self.ending.terminal = true;
            }
            _ => {}
        }
        Ok(())
    }

    fn stick_page(&mut self, id: WebviewId) -> Result<(), WvError> {
        let page = &self.platform.view(id)?.webview;
        // SAFETY: this live WKWebView answers with its own process id.
        self.stuck_process = unsafe { objc2::msg_send![&*page.webview(), _webProcessIdentifier] };
        if self.stuck_process <= 0 {
            return Err(failure("the page has no process of its own"));
        }
        // Wry's own evaluation; the bridge under test does not know of it.
        page.evaluate_script("for(;;);")
            .map_err(|error| failure(error.to_string()))?;
        if self.case == "preload-page-stuck" {
            self.progress.stage = 2;
            return Ok(());
        }
        self.navigation.old_lease.clone_from(&self.navigation.lease);
        self.delivery.id = LOST;
        self.start_event(id, LOST, "fixture-old", vec![6, 0, 0])?;
        self.progress.stage = 2;
        Ok(())
    }

    pub(super) fn observe_event_retired(
        &mut self,
        request: &super::super::RendererBridgeRequest,
        certainty: WvDispatchCertainty,
    ) -> Result<(), WvError> {
        let old = self.navigation.old_lease.as_ref();
        if self.progress.stage != 2
            || request.request() != LOST
            || certainty != WvDispatchCertainty::OutcomeUnknown
            || !request
                .document_lease()
                .zip(old)
                .is_some_and(|(lease, old)| lease.same_binding(old) && !lease.is_current())
        {
            return Err(failure("unexpected event retirement receipt"));
        }
        self.progress.stage = 3;
        Ok(())
    }

    /// Core answers the receipt, then addresses the document it last knew.
    fn release_and_address_old_document(&self, id: WebviewId) -> Result<(), WvError> {
        let old = self
            .navigation
            .old_lease
            .as_ref()
            .ok_or_else(|| failure("old lease absent"))?;
        super::release_event(&self.platform.bridges, &self.platform.views, id, old, LOST)?;
        let receipt = self
            .platform
            .bridge(id)?
            .deliver(
                &self.platform.view(id)?.webview.webview(),
                RendererBridgeOutcome::Event {
                    webview: id,
                    navigation: u64::from(old.stamp().observed_generation()),
                    request: LATE,
                    channel: String::from("fixture-old"),
                    payload: vec![6, 0, 0],
                },
            )?
            .ok_or_else(|| failure("an event for an old document owes a receipt"))?;
        if receipt.request() != LATE
            || !matches!(
                receipt.operation(),
                RendererBridgeOperation::EventRetired {
                    certainty: WvDispatchCertainty::NotDispatched
                }
            )
        {
            return Err(failure("the late event got another receipt"));
        }
        Ok(())
    }
}
