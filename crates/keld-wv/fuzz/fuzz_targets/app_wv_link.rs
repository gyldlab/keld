//! Raw page-message fuzz target for the Electron-compat decoders (GH-1404).
//!
//! Property set: arbitrary bytes never panic either decoder, and an admitted
//! message has a well-formed document, nonzero numbers and a bounded size.

#![no_main]

#[path = "../../src/wv_link.rs"]
mod production_wv_link;

use production_wv_link::{
    AppWvLinkEnvelope, MAX_APP_WV_LINK_ENVELOPE_LEN, MAX_COMPAT_PAYLOAD_LEN,
    MAX_RENDERER_PAYLOAD_LEN, MAX_WV_LINK_ENVELOPE_LEN, WvLinkEnvelope, WvLinkMode,
    decode_app_wv_link, decode_wv_link_for_mode,
};

fn document(value: &str) {
    assert!(value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit()));
}

fn transport(envelope: &WvLinkEnvelope) {
    match envelope {
        WvLinkEnvelope::Bind => {}
        WvLinkEnvelope::Invoke { payload, .. } => {
            assert!(payload.len() <= MAX_RENDERER_PAYLOAD_LEN);
        }
        WvLinkEnvelope::Send {
            document: named,
            payload,
            ..
        } => {
            document(named);
            assert!(payload.len() <= MAX_COMPAT_PAYLOAD_LEN);
        }
        WvLinkEnvelope::Consumed {
            document: named, ..
        } => document(named),
    }
}

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(envelope) = decode_wv_link_for_mode(data, WvLinkMode::CompatV2) {
        assert!(data.len() <= MAX_WV_LINK_ENVELOPE_LEN);
        transport(&envelope);
    }
    if let Ok(envelope) = decode_app_wv_link(data) {
        assert!(data.len() <= MAX_APP_WV_LINK_ENVELOPE_LEN);
        match &envelope {
            AppWvLinkEnvelope::Transport(envelope) => transport(envelope),
            AppWvLinkEnvelope::Call(call) => {
                document(&call.document);
                assert_ne!(call.call, 0);
            }
            AppWvLinkEnvelope::Registered {
                document: named, ..
            } => document(named),
            AppWvLinkEnvelope::ReleaseCall {
                document: named,
                call,
            }
            | AppWvLinkEnvelope::CallFinished {
                document: named,
                call,
            } => {
                document(named);
                assert_ne!(*call, 0);
            }
        }
    }
});
