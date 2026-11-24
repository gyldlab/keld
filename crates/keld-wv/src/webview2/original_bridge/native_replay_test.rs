//! Native-only debug fixture: retain one REAL A WebMessageReceived COM event
//! until the same WebView2 has committed B. Never built into release products.
//! The single production capture path still makes the eventual admission
//! decision: no extra Host/Guard/Runtime authority or fabricated event args.
use super::super::native_text::read_task_text;
use super::{OriginalBridge, WvError, failure};
use crate::renderer_contract::CheckedNativeDocumentLease;
use std::sync::atomic::{AtomicU32, Ordering};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2WebMessageReceivedEventArgs;

static HELD_A_GENERATION: AtomicU32 = AtomicU32::new(0);
static REFUSED_ON_B_GENERATION: AtomicU32 = AtomicU32::new(0);

#[must_use]
pub(super) fn observation() -> (u32, u32) {
    (
        HELD_A_GENERATION.load(Ordering::Acquire),
        REFUSED_ON_B_GENERATION.load(Ordering::Acquire),
    )
}

pub(super) struct HeldA {
    args: ICoreWebView2WebMessageReceivedEventArgs,
    source: String,
    envelope: String,
    epoch: String,
    generation: u32,
    document: CheckedNativeDocumentLease,
}

fn enabled() -> bool {
    std::env::var_os("KELD_TEST_WINDOWS_CORE_NUMERIC").is_some_and(|v| v == "replay")
}

/// The original COM sender identity has already passed the production
/// canonical_webview_identity check. Read only bounded actual event arguments.
#[allow(unsafe_code)] // Actual AddRef-owned WebView2 COM event on its creating STA.
fn read_actual(
    args: &ICoreWebView2WebMessageReceivedEventArgs,
) -> Result<(String, String), WvError> {
    let source = read_task_text(|out| unsafe { args.Source(out) }, 8192, 32768)
        .map_err(|_| failure("test delayed A actual WebView2 Source was unreadable"))?;
    let outer = read_task_text(|out| unsafe { args.WebMessageAsJson(out) }, 8192, 32768)
        .map_err(|_| failure("test delayed A actual WebView2 payload was unreadable"))?;
    let envelope: String = serde_json::from_str(&outer)
        .map_err(|_| failure("test delayed A requires actual WebMessageAsJson String"))?;
    Ok((source, envelope))
}

impl OriginalBridge {
    pub(super) fn hold_actual_a_callback_for_test(
        &self,
        args: &ICoreWebView2WebMessageReceivedEventArgs,
    ) -> Result<bool, WvError> {
        if !enabled() {
            return Ok(false);
        }
        if self.native_replay_held.borrow().is_some()
            || HELD_A_GENERATION.load(Ordering::Acquire) != 0
        {
            return Ok(false);
        }
        let (source, envelope) = read_actual(args)?;
        let decoded: serde_json::Value = serde_json::from_str(&envelope)
            .map_err(|_| failure("test callback received invalid canonical JSON"))?;
        if decoded.get("kind").and_then(serde_json::Value::as_str) != Some("invoke")
            || decoded.get("request").and_then(serde_json::Value::as_u64) != Some(1)
        {
            return Ok(false);
        }
        if decoded.get("channel").and_then(serde_json::Value::as_u64) != Some(1) {
            return Err(failure("test original A callback has wrong native channel"));
        }
        let epoch = decoded
            .get("document")
            .and_then(serde_json::Value::as_str)
            .filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| failure("test original A callback lacks genuine document epoch"))?;
        let nav = self
            .navigation
            .try_borrow()
            .map_err(|_| failure("test native A nav borrowed"))?;
        let document = nav
            .current_document()
            .ok_or_else(|| failure("test A lacks actual commit"))?;
        let state = self
            .state
            .try_borrow()
            .map_err(|_| failure("test native A state borrowed"))?;
        let actual_epoch = state.epoch()?;
        if epoch.as_bytes() != &actual_epoch[..]
            || !state.matches(nav.document(), &document, &actual_epoch, true)
        {
            return Err(failure("test A callback was not originally admissible"));
        }
        self.source
            .qualify_document_url(&source)
            .map_err(|_| failure("test A Source was not the selected native entry"))?;
        let generation = document.stamp().observed_generation();
        if HELD_A_GENERATION.load(Ordering::Acquire) != 0 {
            return Err(failure(
                "test duplicate actual A callback attempted to enter",
            ));
        }
        *self.native_replay_held.borrow_mut() = Some(HeldA {
            args: args.clone(),
            source,
            envelope,
            epoch: epoch.to_owned(),
            generation,
            document,
        });
        HELD_A_GENERATION.store(generation, Ordering::Release);
        println!(
            "KELD_WV_REPLAY_HELD_ACTUAL_A_CALLBACK same_sender=true real_com_args=true A_gen={generation} pending_core_calls=0"
        );
        Ok(true)
    }

    /// Called only from the existing creating-STA service turn after the
    /// genuine B commit. The original production capture must reject the
    /// retained A COM callback; any acceptance or COM read failure is fatal.
    pub(super) fn deliver_actual_a_after_b_for_test(&self) -> Result<(), WvError> {
        if !enabled() || self.native_replay_held.borrow().is_none() {
            return Ok(());
        }
        // Between Host begin-load and B's native commit, the original A
        // lease is already revoked but no B lease exists. Keep the REAL A
        // COM args retained throughout this legitimate gap.
        let Some(current) = self
            .navigation
            .try_borrow()
            .map_err(|_| failure("test B document borrowed"))?
            .current_document()
        else {
            return Ok(());
        };
        let old_generation = self
            .native_replay_held
            .borrow()
            .as_ref()
            .ok_or_else(|| failure("test retained A record vanished"))?
            .generation;
        let new_generation = current.stamp().observed_generation();
        if new_generation <= old_generation {
            return Ok(());
        }
        let held = self
            .native_replay_held
            .borrow_mut()
            .take()
            .ok_or_else(|| failure("test retained COM callback was lost"))?;
        if held.document.is_current() || !current.is_current() {
            return Err(failure("test native A/B document lifetime fence failed"));
        }
        let current_epoch = self
            .state
            .try_borrow()
            .map_err(|_| failure("test B binding borrowed"))?
            .epoch()?;
        if &current_epoch[..] == held.epoch.as_bytes() {
            return Err(failure("test B reused A's Host-minted epoch"));
        }
        let (actual_source, actual_envelope) = read_actual(&held.args)?;
        if actual_source != held.source || actual_envelope != held.envelope {
            return Err(failure(
                "test original A COM arguments changed after B commit",
            ));
        }
        // The actual callback Source belongs to A and the actual document epoch
        // was valid for A. There is deliberately NO fixture-created replacement.
        let refusal = self.receive_message_on_ui(&held.args);
        let Err(error) = refusal else {
            return Err(failure("old actual A COM callback entered B after commit"));
        };
        println!(
            "KELD_WV_REPLAY_DELAYED_A_REFUSED actual_A_COM=true A_retired=true B_current=true A_gen={} B_gen={} no_core_entry=true cause={error}",
            held.generation, new_generation,
        );
        REFUSED_ON_B_GENERATION.store(new_generation, Ordering::Release);
        Ok(())
    }

    pub(super) fn clear_replay_on_close_for_test(&self) {
        self.native_replay_held.borrow_mut().take();
    }
}
