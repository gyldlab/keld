//! A page that floods the bridge loses its own document and nothing else. Its
//! load is settled with one failure, and the same window can load again.
use super::{NativeBuild, PreloadFixture, WebviewId, WvError, failure, load};
use serde_json::json;

/// More refused calls than the bridge admits evaluations, in one page turn, so
/// no evaluation can finish before the bound is met.
const FLOOD: &str = r#"for (let call = 1; call <= 200; call += 1)
  document.dispatchEvent(new CustomEvent("__keld_page_call_data_v1", {
    detail: JSON.stringify({ v: 1, kind: "call", call, method: "sendMessage", args: [] }),
  }));"#;

impl PreloadFixture<'_> {
    pub(super) fn advance_call_flood(
        &mut self,
        native: &NativeBuild<'_>,
        id: WebviewId,
    ) -> Result<(), WvError> {
        let bridge = self.platform.bridge(id)?;
        let evaluations = bridge.fixture_diagnostics()["evaluations"].clone();
        let ready = self.navigation.finished && bridge.fixture_ready();
        match self.progress.stage {
            0 if self.case == "preload-call-flood-loading" => {
                if self.navigation.finished {
                    return Err(failure("the page finished before it flooded the bridge"));
                }
                self.progress.stage = 1;
            }
            0 if ready => {
                self.platform
                    .view(id)?
                    .webview
                    .evaluate_script(FLOOD)
                    .map_err(|error| failure(error.to_string()))?;
                self.progress.stage = 1;
            }
            1 if self.navigation.failed == 1 && evaluations == 0 => {
                self.navigation.finished = false;
                self.platform
                    .command(native, &self.events, load(id, 2, &self.query)?)?;
                self.progress.stage = 2;
            }
            2 if ready && self.navigation.commits == 2 => {
                // The runner now closes the window, which must release normally.
                self.ending.report = Some(json!({
                    "failed_loads": self.navigation.failed,
                    "loaded_again": true,
                }));
                self.ending.terminal = true;
            }
            _ => {}
        }
        Ok(())
    }
}
