//! Raw-byte fuzz target for the Electron-compat control decoders (GH-1404).
//!
//! Property set: arbitrary bytes never panic a decoder, and whatever one admits
//! is inside its frame budget, encodes again, and decodes to the same value.

#![no_main]

use keld_ipc::compat_control::{
    decode_event, decode_request, decode_response, encode_event, encode_request, encode_response,
};

macro_rules! check {
    ($data:expr, $decode:ident, $encode:ident) => {
        if let Ok(value) = $decode($data) {
            let bytes = $encode(&value).expect("an admitted value encodes");
            assert_eq!($decode(&bytes).expect("its own encoding is admitted"), value);
        }
    };
}

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    check!(data, decode_request, encode_request);
    check!(data, decode_event, encode_event);
    check!(data, decode_response, encode_response);
});
