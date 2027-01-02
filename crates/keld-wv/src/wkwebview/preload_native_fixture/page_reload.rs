//! A page cannot replace its own document: a reload or a link away would commit
//! without a Host load and leave the window dead. Moving inside the page works.
use super::{NativeBuild, PreloadFixture, WebviewId, WvError, failure, load};
use serde_json::json;
use wry::WebViewExtMacOS;

/// Each step follows the previous one by a turn, so `WebKit` decides them in order.
/// The marker and the history steps survive only in the same document.
const LEAVE: &str = r##"(async () => {
  const turn = () => new Promise((resolve) => setTimeout(resolve, 100));
  globalThis.keptDocument = true;
  location.reload(); await turn();
  location.href = "index.html?other"; await turn();
  location.href = "about:blank"; await turn();
  location.hash = "#one"; await turn();
  location.hash = "#two"; await turn();
  history.back(); await turn();
  if (globalThis.keptDocument) location.hash = "#kept-after" + location.hash.slice(1);
})();"##;

/// The successor's history still holds steps of the document before it.
const LEAVE_BY_HISTORY: &str = r##"(async () => {
  const turn = () => new Promise((resolve) => setTimeout(resolve, 100));
  globalThis.keptDocument = true;
  for (let step = 1 - history.length; step < 0; step += 1) { history.go(step); await turn(); }
  if (globalThis.keptDocument) location.hash = "#kept-history-" + (history.length > 1);
})();"##;

impl PreloadFixture<'_> {
    pub(super) fn advance_page_reload(
        &mut self,
        native: &NativeBuild<'_>,
        id: WebviewId,
    ) -> Result<(), WvError> {
        let script = |fixture: &Self, script: &str| {
            fixture
                .platform
                .view(id)?
                .webview
                .evaluate_script(script)
                .map_err(|error| failure(error.to_string()))
        };
        let bridge = self.platform.bridge(id)?;
        let ready = self.navigation.finished && bridge.fixture_ready();
        match self.progress.stage {
            0 if ready => {
                script(self, LEAVE)?;
                self.progress.stage = 1;
            }
            1 => {
                let url = self.page_url(id)?;
                if !url.ends_with("#kept-afterone") {
                    return Ok(());
                }
                if self.navigation.commits != 1 || self.navigation.failed != 0 || !ready {
                    return Err(failure("the page replaced its own document"));
                }
                self.navigation.finished = false;
                // The page's own step reaches the Host after it asked for the load.
                script(self, "history.replaceState({}, '', '#moved-while-loading')")?;
                self.platform
                    .command(native, &self.events, load(id, 2, &self.query)?)?;
                self.progress.stage = 2;
            }
            2 if self.navigation.commits == 2 && ready => {
                script(self, LEAVE_BY_HISTORY)?;
                self.progress.stage = 3;
            }
            3 => {
                let url = self.page_url(id)?;
                if !url.contains("#kept-history-") {
                    return Ok(());
                }
                if !url.ends_with("true") || self.navigation.commits != 2 || !ready {
                    return Err(failure("page history replaced the document"));
                }
                self.navigation.finished = false;
                // A page step after the Host's own replaces it inside `WebKit`. A click
                // navigates at once; `location.reload()` waits for a timer, which the
                // Host's load can beat.
                self.platform
                    .command(native, &self.events, load(id, 3, &self.query)?)?;
                script(
                    self,
                    "Object.assign(document.createElement('a'), { href: 'index.html?other' }).click()",
                )?;
                self.progress.stage = 4;
            }
            // `WebKit` lost the load without a callback, so only the owner can end it.
            4 if self.navigation.failed == 1 => {
                self.platform
                    .command(native, &self.events, load(id, 4, &self.query)?)?;
                self.progress.stage = 5;
            }
            4 if self.navigation.finished => {
                return Err(failure("the page's link no longer replaces a Host load"));
            }
            // A download leaves the page in place, yet it drops the load as well.
            5 if self.navigation.commits == 3 && ready => {
                self.navigation.finished = false;
                self.platform
                    .command(native, &self.events, load(id, 5, &self.query)?)?;
                script(
                    self,
                    "Object.assign(document.createElement('a'), { href: 'index.html', download: 'kept' }).click()",
                )?;
                self.progress.stage = 6;
            }
            6 if self.navigation.failed == 2 => {
                self.platform
                    .command(native, &self.events, load(id, 6, &self.query)?)?;
                self.progress.stage = 7;
            }
            6 if self.navigation.finished => {
                return Err(failure("the page's download no longer drops a Host load"));
            }
            7 if self.navigation.commits == 4 && ready => {
                self.ending.report =
                    Some(json!({ "document_kept": true, "replaced_load_settled": true }));
                self.ending.terminal = true;
            }
            _ => {}
        }
        Ok(())
    }

    /// The page reports by moving to a fragment, which keeps its document.
    fn page_url(&self, id: WebviewId) -> Result<String, WvError> {
        let view = self.platform.view(id)?.webview.webview();
        #[allow(unsafe_code, reason = "one getter of a live view")]
        // SAFETY: a getter on this window's live view, on the UI thread.
        let url = unsafe { view.URL() }.and_then(|url| url.absoluteString());
        Ok(url.map(|url| url.to_string()).unwrap_or_default())
    }

    /// `WebKit` starts all of a page's requests at once and never repeats one, so
    /// every file of a page with hundreds of them must arrive.
    pub(super) fn advance_resource_fanout(&mut self, id: WebviewId) -> Result<(), WvError> {
        let url = self.page_url(id)?;
        let Some((_, counts)) = url.split_once("#loaded-") else {
            return Ok(());
        };
        if counts != "300-failed-0" {
            return Err(failure(format!("the page's 300 images ended as {counts}")));
        }
        self.ending.report = Some(json!({ "loaded": 300, "failed": 0 }));
        self.ending.terminal = true;
        Ok(())
    }
}
