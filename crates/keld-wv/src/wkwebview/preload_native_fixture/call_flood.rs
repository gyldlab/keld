//! A page that floods the bridge loses its own document and nothing else.
use super::{PreloadFixture, WebviewId, WvError, failure};
use serde_json::json;

/// More refused calls than the bridge admits evaluations, in one page turn, so
/// no evaluation can finish before the bound is met.
const FLOOD: &str = r#"for (let call = 1; call <= 200; call += 1)
  document.dispatchEvent(new CustomEvent("__keld_page_call_data_v1", {
    detail: JSON.stringify({ v: 1, kind: "call", call, method: "sendMessage", args: [] }),
  }));"#;

impl PreloadFixture<'_> {
    pub(super) fn advance_call_flood(&mut self, id: WebviewId) -> Result<(), WvError> {
        let bridge = self.platform.bridge(id)?;
        let state = bridge.fixture_diagnostics();
        if self.progress.stage == 0 && self.navigation.finished && bridge.fixture_ready() {
            self.platform
                .view(id)?
                .webview
                .evaluate_script(FLOOD)
                .map_err(|error| failure(error.to_string()))?;
            self.progress.stage = 1;
        } else if self.progress.stage == 1
            && state["current_owner"] == false
            && state["evaluations"] == 0
        {
            // The runner now closes the window, which must release normally.
            self.ending.report = Some(json!({ "document_revoked": true }));
            self.ending.terminal = true;
        }
        Ok(())
    }
}
