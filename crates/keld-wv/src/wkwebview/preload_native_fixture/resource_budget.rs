//! While other windows hold the shared byte budget, a page read waits for them.
//! It is not refused, which would leave the window blank. A page call or Send
//! that meets the full budget is refused to its caller, and the next one works.
use super::super::RendererBridgeRequest;
use super::super::macos_resource_intake::ORIGINAL_WEBAPP_LIMITS;
use super::super::macos_resource_native::RetainedByteCredit;
use super::{
    PreloadFixture, RendererBridgeOperation, RendererBridgeOutcome, WebviewId, WvError, failure,
    no_receipt,
};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use wry::WebViewExtMacOS;

/// Free bytes beside the held credit while the page loads: enough for request
/// metadata, far less than this fixture's page needs for its copies.
const LOADING_FREE_BYTES: usize = 64 * 1024;

/// The credit that other windows would hold, and when the page read met it.
pub(super) struct HeldBudget {
    account: Arc<AtomicUsize>,
    credit: Option<RetainedByteCredit>,
    waiting_since: Option<Instant>,
}

impl HeldBudget {
    pub(super) fn new(account: Arc<AtomicUsize>) -> Result<Self, WvError> {
        let mut held = Self {
            account,
            credit: None,
            waiting_since: None,
        };
        held.fill(LOADING_FREE_BYTES)?;
        Ok(held)
    }

    fn fill(&mut self, free: usize) -> Result<(), WvError> {
        let used = self.account.load(Ordering::Acquire);
        let bytes = ORIGINAL_WEBAPP_LIMITS.max_retained_bytes - used - free;
        let credit = RetainedByteCredit::reserve(&self.account, bytes)
            .map_err(|_| failure("the byte budget cannot be filled"))?;
        self.credit = Some(credit);
        Ok(())
    }
}

impl PreloadFixture<'_> {
    /// Take this case's own requests; give every other one back.
    pub(super) fn accept_budget_request(
        &mut self,
        id: WebviewId,
        request: RendererBridgeRequest,
    ) -> Result<Option<RendererBridgeRequest>, WvError> {
        if self.held_budget.is_none() {
            return Ok(Some(request));
        }
        match request.operation() {
            RendererBridgeOperation::Preflight { .. } | RendererBridgeOperation::Send { .. } => {}
            // The refused Send's call returns Core's admission.
            RendererBridgeOperation::PreflightAborted
                if self.progress.stage == 3 && self.burst.aborted_count == 0 =>
            {
                self.burst.aborted_count = 1;
                return Ok(None);
            }
            _ => return Ok(Some(request)),
        }
        self.check_burst_request(id, &request)?;
        let (navigation, number) = (request.navigation(), request.request());
        let sent = matches!(request.operation(), RendererBridgeOperation::Send { .. });
        // Its own source facts are charged to the same budget.
        drop(request);
        let outcome = if sent {
            // Message 1 was refused. This one must still be the next in order.
            if self.progress.stage != 4 || number != 2 {
                return Err(failure(format!("unexpected Send {number}")));
            }
            self.progress.stage = 5;
            RendererBridgeOutcome::SendResult {
                webview: id,
                navigation,
                request: number,
                disposition: crate::wv_link::WvTerminalDisposition::Consumed,
            }
        } else {
            if self.progress.stage == 2 {
                // The page's own function now runs and meets a full budget.
                self.held_budget()?.fill(0)?;
                self.progress.stage = 3;
            } else if self.progress.stage != 4 {
                return Err(failure("a refused page call reached the application"));
            }
            RendererBridgeOutcome::Preflight {
                webview: id,
                navigation,
                request: number,
                accepted: true,
            }
        };
        let view = self.platform.view(id)?.webview.webview();
        no_receipt(self.platform.bridge(id)?.deliver(&view, outcome)?.as_ref())?;
        Ok(None)
    }

    fn held_budget(&mut self) -> Result<&mut HeldBudget, WvError> {
        self.held_budget
            .as_mut()
            .ok_or_else(|| failure("this case holds no byte budget"))
    }

    pub(super) fn advance_resource_budget(&mut self, id: WebviewId) -> Result<(), WvError> {
        let handler = &self
            .platform
            .view(id)?
            .resource
            .as_ref()
            .ok_or_else(|| failure("the window has no resource handler"))?
            .handler;
        let (_, _, _, tasks) = handler.lifecycle_status();
        let bridge = self.platform.bridge(id)?;
        let ready = self.navigation.finished && bridge.fixture_ready();
        let idle = ready && bridge.fixture_evaluations_idle();
        let finished = bridge.fixture_finished_calls();
        let terminals = bridge.fixture_send_terminals();
        let loading = self.held_budget()?.credit.is_some();
        let released = match self.progress.stage {
            1 => self.page_released(id, 1)?,
            5 => self.page_released(id, 2)?,
            _ => false,
        };
        match self.progress.stage {
            0 if loading => {
                if self.navigation.finished {
                    return Err(failure("the page finished without its byte budget"));
                }
                if tasks == 1 {
                    let held = self.held_budget()?;
                    let since = *held.waiting_since.get_or_insert_with(Instant::now);
                    if since.elapsed() >= Duration::from_millis(300) {
                        held.credit = None;
                    }
                }
            }
            0 if ready => {
                self.progress.base_calls = finished;
                self.held_budget()?.fill(0)?;
                self.send_page_request(id, "blocked-call")?;
                self.progress.stage = 1;
            }
            1 if released => {
                self.held_budget()?.credit = None;
                self.send_page_request(id, "blocked-send")?;
                self.progress.stage = 2;
            }
            3 if idle && self.burst.aborted_count == 1 && terminals == (1, Some(1), None) => {
                self.held_budget()?.credit = None;
                self.send_page_request(id, "last")?;
                self.progress.stage = 4;
            }
            5 if idle && terminals == (2, Some(1), Some(2)) && released => {
                let page = self.page.value.take();
                // Both refused calls got their callbacks back, and their error.
                let errors = ["blocked-call-error", "blocked-send-error"];
                if page != Some(json!({"released": [1, 2], "callbacks": errors})) {
                    return Err(failure(format!("the page saw {page:?}")));
                }
                self.ending.report = Some(json!({
                    "read_waited": true,
                    "page_loaded": true,
                    "finished_calls": finished - self.progress.base_calls,
                    "send_after_refusal": 2,
                }));
                self.ending.terminal = true;
            }
            _ => {}
        }
        Ok(())
    }

    /// Whether the page got back that many of its calls, answered or refused.
    fn page_released(&mut self, id: WebviewId, calls: usize) -> Result<bool, WvError> {
        let released = |page: &serde_json::Value| page["released"].as_array().map_or(0, Vec::len);
        if self
            .page
            .value
            .as_ref()
            .is_some_and(|page| released(page) >= calls)
        {
            return Ok(true);
        }
        self.page.value = None;
        self.snapshot_burst_page(id)?;
        Ok(false)
    }
}
