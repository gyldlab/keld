//! Native-only debug fixture: schedule replay of SAVED genuine A COM args
//! after B is registered, live, current, and has a paid route. This is NOT a
//! spontaneous late OS callback. Never built into release products; normal
//! production capture decides, with no added Host/Guard/Runtime authority.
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
    sender_identity: usize,
    document: CheckedNativeDocumentLease,
}

fn enabled() -> bool {
    std::env::var_os("KELD_TEST_WINDOWS_CORE_NUMERIC").is_some_and(|v| v == "replay")
}

/// Strict failure oracle: a generic KELD-WV-011 is NOT evidence of the stale
/// document/sequence check. Source, parser and lifecycle failures fail W3 P1.
const EXACT_STALE_DETAIL: &str =
    "numeric Invoke lacks its single current registered document or sequence";

fn exact_stale_document_refusal(error: &WvError) -> bool {
    matches!(
        error,
        WvError::RendererBridge { detail } if detail.as_str() == EXACT_STALE_DETAIL
    )
}

#[cfg(test)]
mod tests {
    use super::{EXACT_STALE_DETAIL, exact_stale_document_refusal};
    use crate::WvError;

    #[test]
    fn native_scheduled_a_replay_requires_exact_stale_reason_not_any_wv011() {
        assert!(exact_stale_document_refusal(&WvError::RendererBridge {
            detail: EXACT_STALE_DETAIL.into(),
        }));
        for unrelated in [
            "numeric Invoke has no current authenticated Runtime route",
            "native message URL is not the selected source document",
            "numeric Invoke document owner is borrowed",
            "retired selected bridge refuses native input",
            "numeric Invoke lacks its single current registered document",
        ] {
            assert!(
                !exact_stale_document_refusal(&WvError::RendererBridge {
                    detail: unrelated.into(),
                }),
                "a nonstale KELD-WV-011 must not qualify delayed A replay",
            );
        }
    }
}

/// The original COM sender identity has already passed the production
/// `canonical_webview_identity` check. Read only bounded actual event arguments.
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
        sender_identity: usize,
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
            sender_identity,
            document,
        });
        HELD_A_GENERATION.store(generation, Ordering::Release);
        println!(
            "KELD_WV_REPLAY_SAVED_A_CAPTURED real_native_callback=true sender_identity_retained=true real_com_args=true A_gen={generation} pending_core_calls=0"
        );
        Ok(true)
    }

    /// Schedule the SAVED A COM arguments through the ordinary production
    /// capture path only after B's actual Registered return and paid ready
    /// `RouteState` post. This is NOT a spontaneous late `WebView2` callback.
    /// B's page uses the existing paid-route Ready event; the scheduler runs
    /// in the same creating-STA turn before that queued JS event can post B.
    pub(super) fn deliver_actual_a_after_b_for_test(&self) -> Result<(), WvError> {
        if !enabled() || self.native_replay_held.borrow().is_none() {
            return Ok(());
        }
        let old_generation = self
            .native_replay_held
            .borrow()
            .as_ref()
            .ok_or_else(|| failure("test saved A COM arguments vanished"))?
            .generation;
        // Begin-load revokes A before B exists. A plain B native commit is
        // NOT sufficient: preserve the original COM arguments until B is
        // Registered, its AppRegistered post returned, and paid route is live.
        let (current, b_generation, current_epoch) = {
            let nav = self
                .navigation
                .try_borrow()
                .map_err(|_| failure("test B native owner borrowed"))?;
            let Some(current) = nav.current_document() else {
                return Ok(());
            };
            let b_generation = current.stamp().observed_generation();
            if b_generation <= old_generation {
                return Ok(());
            }
            let state = self
                .state
                .try_borrow()
                .map_err(|_| failure("test B registered/role owner borrowed"))?;
            let epoch = state.epoch()?;
            let registered = state.binding.registered()
                && state.binding.registration_notice().is_none()
                && state.matches(nav.document(), &current, &epoch, true)
                && state
                    .startup
                    .as_ref()
                    .is_some_and(|receipt| receipt.received(&state.binding, nav.document()));
            let paid_role = nav.host_role().is_some_and(|creator| {
                creator.is_live()
                    && state.binding.route_role().is_some_and(|paid| {
                        paid.is_live()
                            && paid.same_role(creator)
                            && state.binding.role_current(paid)
                    })
            });
            if !current.is_current()
                || !current.belongs_to_owner(nav.document())
                || !registered
                || !paid_role
            {
                return Ok(());
            }
            if state.numeric.is_some() || state.numeric_last != 0 {
                return Err(failure(
                    "test B numeric entered before scheduled A stale refusal",
                ));
            }
            (current, b_generation, epoch)
        };
        let held = self
            .native_replay_held
            .borrow_mut()
            .take()
            .ok_or_else(|| failure("test saved A COM arguments lost at scheduling"))?;
        if held.document.is_current() || !current.is_current() {
            return Err(failure("test saved A/B document lifetime fence failed"));
        }
        // The original event callback recorded this canonical sender only
        // AFTER the ordinary WebMessageReceived sender-identity check. Compare
        // that same pointer to this still-retained selected top-view identity.
        let (_, current_sender_identity, _) = self.resource.original_post_target();
        if held.sender_identity != current_sender_identity {
            return Err(failure(
                "test saved A callback changed native sender identity",
            ));
        }
        if &current_epoch[..] == held.epoch.as_bytes() {
            return Err(failure("test B reused A's Host-minted epoch"));
        }
        let (actual_source, actual_envelope) = read_actual(&held.args)?;
        if actual_source != held.source || actual_envelope != held.envelope {
            return Err(failure("test saved A COM Source or payload changed"));
        }
        // Deliberately use the unchanged production receive admission. Only
        // its EXACT typed KELD-WV-011 stale-document/sequence reason counts:
        // no unrelated parser, Source, ownership, or native failure may pass.
        match self.receive_message_on_ui(&held.args) {
            Err(error) if exact_stale_document_refusal(&error) => {
                println!(
                    "KELD_WV_REPLAY_SCHEDULED_SAVED_A_REFUSED original_A_COM=true original_sender_identity=true B_registered=true B_paid_role_live=true B_current=true B_numeric_unentered=true exact_KELD_WV_011_stale=true A_gen={} B_gen={} no_core_entry=true",
                    held.generation, b_generation,
                );
            }
            Err(error) => {
                eprintln!("KELD_WV_REPLAY_WRONG_REFUSAL expected_exact_stale=true actual={error}");
                return Err(failure(
                    "test saved A received a non-stale KELD-WV-011 refusal",
                ));
            }
            Ok(()) => {
                return Err(failure("test saved A callback entered registered B"));
            }
        }
        REFUSED_ON_B_GENERATION.store(b_generation, Ordering::Release);
        Ok(())
    }

    pub(super) fn clear_replay_on_close_for_test(&self) {
        self.native_replay_held.borrow_mut().take();
    }
}
