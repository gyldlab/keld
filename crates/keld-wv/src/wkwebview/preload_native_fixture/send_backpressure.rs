//! Exercise the real one-slot receiver while it is full. The admitted Send must
//! wait for that slot, reach this test port exactly once and keep its caller's
//! callback. The original preload and the `WebKit` document stay the same.
use super::super::RendererBridgeRequest;
use super::{
    PreloadFixture, RendererBridgeOperation, RendererBridgeOutcome, WebviewId, WvError, failure,
    no_receipt,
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
        if (!first && self.progress.stage != 6)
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
        no_receipt(
            bridge
                .deliver(&self.platform.view(id)?.webview.webview(), admission)?
                .as_ref(),
        )?;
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
            || native["pending_send"]["id"] != 1
            || native["pending_send"]["unsent"] != true
            || native["refused_before_entry"] != 0
            || bridge.fixture_terminal_completions() != (0, 0)
            || bridge.fixture_send_terminals() != (0, None, None)
        {
            return Err(failure(
                "a full receiver must retain Send 1 undelivered, without a terminal",
            ));
        }
        self.progress.stage = 3;
        // The same capacity wake Core's actual dequeue produces.
        bridge.service_original_calls(&self.platform.view(id)?.webview.webview())?;
        Ok(true)
    }

    pub(super) fn accept_send(
        &mut self,
        id: WebviewId,
        request: &RendererBridgeRequest,
    ) -> Result<(), WvError> {
        // GH544 [{action:"isFullscreen",reqId:N}]. The original preload,
        // not the test page, allocates each reqId.
        let expected = u32::try_from(self.burst.send_count + 1)
            .map_err(|_| failure("Send census overflow"))?;
        let mut payload = vec![
            6, 1, 0, 7, 2, 0, 6, 0, 97, 99, 116, 105, 111, 110, 5, 12, 0, 105, 115, 70, 117, 108,
            108, 115, 99, 114, 101, 101, 110, 5, 0, 114, 101, 113, 73, 100, 4,
        ];
        payload.extend(f64::from(expected).to_le_bytes());
        self.check_burst_request(id, request)?;
        if self.progress.stage != if expected == 1 { 3 } else { 6 }
            || self.burst.preflight_count != self.burst.send_count + 1
            || request.request() != expected
            || !matches!(request.operation(), RendererBridgeOperation::Send {channel, invocation_id} if channel == "rendererReq" && *invocation_id == expected)
            || request.payload() != payload
        {
            return Err(failure("each exact rendererReq must arrive once, in order"));
        }
        self.burst.send_count += 1;
        self.progress.stage += 1;
        no_receipt(
            self.platform
                .bridge(id)?
                .deliver(
                    &self.platform.view(id)?.webview.webview(),
                    RendererBridgeOutcome::SendResult {
                        webview: id,
                        navigation: request.navigation(),
                        request: request.request(),
                        disposition: crate::wv_link::WvTerminalDisposition::Consumed,
                    },
                )?
                .as_ref(),
        )
    }

    pub(super) fn send_page_request(&self, id: WebviewId, name: &str) -> Result<(), WvError> {
        self.platform
            .view(id)?
            .webview
            .evaluate_script(&format!(
                r"(()=>{{
                    const seen = globalThis.__preloadBurst ??= {{released:[],callbacks:[]}};
                    if (!seen.released.length && !seen.callbacks.length)
                        document.addEventListener('__keld_page_refusal_data_v1',e=>seen.released.push(e.detail));
                    window.electron.request({{action:'isFullscreen'}},v=>seen.callbacks.push(['{name}',v]),()=>seen.callbacks.push('{name}-error'));
                }})()"
            ))
            .map_err(|error| failure(error.to_string()))
    }

    pub(super) fn advance_send_backpressure(&mut self, id: WebviewId) -> Result<(), WvError> {
        let bridge = self.platform.bridge(id)?;
        match self.progress.stage {
            0 if self.navigation.finished && bridge.fixture_ready() => {
                self.progress.base_calls = bridge.fixture_finished_calls();
                self.send_page_request(id, "first")?;
                self.progress.stage = 1;
            }
            // Stages 4 and 7 follow one delivered Send: answer that exact reqId.
            4 | 7 if bridge.fixture_ready() => {
                self.delivery.id += 1;
                let mut payload = vec![
                    6, 1, 0, 7, 3, 0, 4, 0, 100, 97, 116, 97, 2, 5, 0, 114, 101, 113, 73, 100, 4,
                ];
                payload.extend(f64::from(self.delivery.id).to_le_bytes());
                payload.extend([7, 0, 115, 117, 99, 99, 101, 115, 115, 3]);
                self.start_event(id, self.delivery.id, "mainResp", payload)?;
                self.progress.stage += 1;
            }
            5 | 8 if self.delivery.consumed && self.delivery.quiesced => {
                self.release_burst_event(id)?;
                self.progress.stage += 1;
                if self.progress.stage == 6 {
                    self.send_page_request(id, "second")?;
                }
            }
            _ => {}
        }
        if self.progress.stage == 9 && self.platform.bridge(id)?.fixture_ready() {
            self.snapshot_burst_page(id)?;
            if let Some(page) = self.page.value.take() {
                let bridge = self.platform.bridge(id)?;
                let state = bridge.fixture_diagnostics();
                let terminals = bridge.fixture_send_terminals();
                let completions = bridge.fixture_terminal_completions();
                if page != json!({"released":[1,2],"callbacks":[["first",false],["second",false]]})
                    || bridge.fixture_finished_calls() != self.progress.base_calls + 2
                    || terminals != (2, None, Some(2))
                    || completions != (0, 2)
                    || state["consumed_receipts"] != 2
                    || state["refused_before_entry"] != 0
                    || state["control_fault"] != false
                    || state["actual_control_errors"] != json!([])
                    || state["evaluation_failures_control_call_event_replay_binding"]
                        != json!([0, 0, 0, 0, 0])
                    || !state["pending_send"].is_null()
                    || !state["pending_event"].is_null()
                    || self.navigation.commits != 1
                {
                    return Err(failure(format!(
                        "same-document Send census mismatch: page={page} terminals={terminals:?} state={state}"
                    )));
                }
                self.ending.report = Some(json!({
                    "page":page, "commits":self.navigation.commits, "preflights":self.burst.preflight_count,
                    "effectful_sends":self.burst.send_count,
                    "terminal_count":terminals.0,"refused_message":terminals.1,
                    "consumed_message":terminals.2,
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
