//! Replace the real document while Core still holds an event charge for it.
//! Every event must end in one receipt, and none may end the native session.
use super::{
    PreloadFixture, RendererBridgeOperation, RendererBridgeOutcome, WebviewId, WvError, failure,
    load,
};
use crate::wv_link::WvDispatchCertainty;
use serde_json::json;
use wry::WebViewExtMacOS;

const LOST: u32 = 1;
const LATE: u32 = 2;
const NEXT: u32 = 3;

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
