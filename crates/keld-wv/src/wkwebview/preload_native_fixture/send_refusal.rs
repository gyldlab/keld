//! Exercise the real one-slot receiver. Only the second request reaches this
//! test port. The original preload and the `WebKit` document stay the same.
use super::super::RendererBridgeRequest;
use super::{
    PreloadFixture, RendererBridgeOperation, RendererBridgeOutcome, WebviewId, WvError, failure,
};
use serde_json::json;
use wry::WebViewExtMacOS;

impl PreloadFixture<'_> {
    pub(super) fn accept_request_preflight(
        &mut self,
        id: WebviewId,
        request: RendererBridgeRequest,
    ) -> Result<bool, WvError> {
        self.check_burst_request(id, &request)?;
        let first = self.progress.stage == 1;
        let expected = if first { 1 } else { 2 };
        if (!first && self.progress.stage != 4)
            || self.burst.preflight_count + 1 != expected
            || request.request() as usize != expected
            || !matches!(request.operation(), RendererBridgeOperation::Preflight {channel} if channel == "rendererReq")
            || request
                .role_witness()
                .is_none_or(|role| !role.is_live() || !role.same_role(&self.receiver_role))
        {
            return Err(failure("unexpected original preflight"));
        }
        let admission = RendererBridgeOutcome::Preflight {
            webview: id,
            navigation: request.navigation(),
            request: request.request(),
            accepted: true,
        };
        let bridge = self.platform.bridge(id)?;
        if first {
            // Keep the observed preflight in the actual channel as a capacity
            // barrier. Remove it once, without ever dispatching it a second time.
            bridge
                .request_sender()
                .0
                .try_send(request)
                .map_err(|_| failure("could not occupy the fixture receiver"))?;
            self.progress.stage = 2;
        }
        self.burst.preflight_count += 1;
        bridge.deliver(&self.platform.view(id)?.webview.webview(), admission)?;
        Ok(first)
    }

    pub(super) fn release_full_receiver(&mut self, id: WebviewId) -> Result<bool, WvError> {
        if self.progress.stage != 2 {
            return Ok(true);
        }
        let bridge = self.platform.bridge(id)?;
        if !bridge.fixture_evaluations_idle()
            || bridge.fixture_finished_calls() < self.progress.base_calls + 1
        {
            return Ok(false);
        }
        let native = bridge.fixture_diagnostics();
        let held = self
            .native_requests
            .try_recv()
            .map_err(|_| failure("lost capacity barrier"))?;
        if held.webview() != id
            || held.request() != 1
            || !matches!(held.operation(), RendererBridgeOperation::Preflight { .. })
            || native["active_call"]["id"] != 1
            || native["active_call"]["send_forwarded"] != false
            || !native["pending_send"].is_null()
            || native["refused_before_entry"] != 0
            || bridge.fixture_terminal_completions() != (1, 0)
            || bridge.fixture_send_terminals() != (1, Some(1), None)
        {
            return Err(failure(
                "expected one local KELD-WV-011 for message 1 with no pending Send",
            ));
        }
        self.progress.stage = 3;
        bridge.service_original_calls(&self.platform.view(id)?.webview.webview())?;
        Ok(true)
    }

    pub(super) fn observe_aborted_preflight(
        &mut self,
        id: WebviewId,
        request: &RendererBridgeRequest,
    ) -> Result<(), WvError> {
        let lease = request
            .document_lease()
            .ok_or_else(|| failure("missing abort lease"))?;
        if self.progress.stage != 3
            || request.request() != 1
            || self.burst.aborted_count != 0
            || !lease.is_current()
            || !lease.belongs_to_source(self.source)
            || lease.stamp().view() != id
            || u64::from(lease.stamp().observed_generation()) != request.navigation()
        {
            return Err(failure("preflight retirement mismatch"));
        }
        self.burst.aborted_count += 1;
        Ok(())
    }

    pub(super) fn accept_followup(
        &mut self,
        id: WebviewId,
        request: &RendererBridgeRequest,
    ) -> Result<(), WvError> {
        // GH544 [{action:"isFullscreen",reqId:2}]. The original preload,
        // not the test page, allocates the next reqId.
        const SECOND: &[u8] = &[
            6, 1, 0, 7, 2, 0, 6, 0, 97, 99, 116, 105, 111, 110, 5, 12, 0, 105, 115, 70, 117, 108,
            108, 115, 99, 114, 101, 101, 110, 5, 0, 114, 101, 113, 73, 100, 4, 0, 0, 0, 0, 0, 0, 0,
            64,
        ];
        self.check_burst_request(id, request)?;
        if self.progress.stage != 4
            || self.burst.preflight_count != 2
            || self.burst.send_count != 0
            || request.request() != 2
            || !matches!(request.operation(), RendererBridgeOperation::Send {channel, invocation_id:2} if channel == "rendererReq")
            || request.payload() != SECOND
        {
            return Err(failure(
                "only the second exact rendererReq may reach the receiver",
            ));
        }
        self.burst.send_count += 1;
        self.platform.bridge(id)?.deliver(
            &self.platform.view(id)?.webview.webview(),
            RendererBridgeOutcome::SendResult {
                webview: id,
                navigation: request.navigation(),
                request: request.request(),
                disposition: crate::wv_link::WvTerminalDisposition::Consumed,
            },
        )
    }

    pub(super) fn advance_send_refusal(&mut self, id: WebviewId) -> Result<(), WvError> {
        let bridge = self.platform.bridge(id)?;
        let view = &self.platform.view(id)?.webview;
        match self.progress.stage {
            0 if self.navigation.finished && bridge.fixture_ready() => {
                self.progress.base_calls = bridge.fixture_finished_calls();
                view.evaluate_script(r"(()=>{
                    const seen = globalThis.__preloadBurst = {released:[],callbacks:[]};
                    document.addEventListener('__keld_page_refusal_data_v1',e=>seen.released.push(e.detail));
                    window.electron.request({action:'isFullscreen'},()=>seen.callbacks.push('first'),()=>seen.callbacks.push('first-error'));
                })()").map_err(|e| failure(e.to_string()))?;
                self.progress.stage = 1;
            }
            3 if bridge.fixture_ready() && self.burst.aborted_count == 1 => {
                self.snapshot_burst_page(id)?;
                if let Some(page) = self.page.value.take() {
                    if page != json!({"released":[1],"callbacks":[]}) {
                        return Err(failure(
                            "first wrapper did not settle exactly once without an app response",
                        ));
                    }
                    self.platform.view(id)?.webview.evaluate_script(r"(()=>{
                        const seen = globalThis.__preloadBurst;
                        window.electron.request({action:'isFullscreen'},v=>seen.callbacks.push(['second',v]),()=>seen.callbacks.push('second-error'));
                    })()").map_err(|e| failure(e.to_string()))?;
                    self.progress.stage = 4;
                }
            }
            4 if self.burst.send_count == 1 && bridge.fixture_ready() => {
                self.delivery.id = 1;
                // Matching local response to observed reqId 2 only.
                self.start_event(
                    id,
                    1,
                    "mainResp",
                    vec![
                        6, 1, 0, 7, 3, 0, 4, 0, 100, 97, 116, 97, 2, 5, 0, 114, 101, 113, 73, 100,
                        4, 0, 0, 0, 0, 0, 0, 0, 64, 7, 0, 115, 117, 99, 99, 101, 115, 115, 3,
                    ],
                )?;
                self.progress.stage = 5;
            }
            5 if self.delivery.consumed && self.delivery.quiesced => {
                self.release_burst_event(id)?;
                self.progress.stage = 6;
            }
            _ => {}
        }
        if self.progress.stage == 6 && self.platform.bridge(id)?.fixture_ready() {
            self.snapshot_burst_page(id)?;
            if let Some(page) = self.page.value.take() {
                let bridge = self.platform.bridge(id)?;
                let state = bridge.fixture_diagnostics();
                let terminals = bridge.fixture_send_terminals();
                let completions = bridge.fixture_terminal_completions();
                if page != json!({"released":[1,2],"callbacks":[["second",false]]})
                    || bridge.fixture_finished_calls() != self.progress.base_calls + 2
                    || terminals != (2, Some(1), Some(2))
                    || completions != (1, 1)
                    || state["consumed_receipts"] != 1
                    || state["control_fault"] != false
                    || state["actual_control_errors"] != json!([])
                    || state["evaluation_failures_control_call_event_replay_binding"]
                        != json!([0, 0, 0, 0, 0])
                    || !state["pending_send"].is_null()
                    || !state["pending_event"].is_null()
                    || self.navigation.commits != 1
                {
                    return Err(failure("same-document Send recovery census mismatch"));
                }
                self.ending.report = Some(json!({
                    "page":page, "commits":self.navigation.commits, "preflights":self.burst.preflight_count,
                    "preflight_aborts":self.burst.aborted_count,"effectful_sends":self.burst.send_count,
                    "terminal_count":terminals.0,"code":"KELD-WV-011",
                    "refused_message":terminals.1,"consumed_message":terminals.2,
                    "queue_full_releases":completions.0,
                    "terminals_without_local_release":completions.1,
                    "pending_evaluations":state["evaluations"],
                    "authenticated_host_bun_preflight_proved":false
                }));
                self.ending.terminal = true;
            }
        }
        Ok(())
    }
}
