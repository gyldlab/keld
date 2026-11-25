//! Disabled C1 verification-only extraction from the exact reviewed W14 component.
//! No store lookup, signer, selected key, installed admission or effect route.
//! Registered only under the existing private `MenuOnly` owner's unit tests until
//! the separate source and production linkage reviews are complete.
#![forbid(unsafe_code)]

use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest as _, Sha256};
use std::io::Read;

type Hash = [u8; 32];
const DOMAIN: &[u8] = b"KELD/GH451/MenuOnly/static-qualification/v1\0";
const TARGET: &[u8] = b"macos-arm64\0";
const MODE: u8 = 1;
const PIN_COUNT: usize = 14;
const CLI: usize = 2;
const HOST: usize = 0;
const GUARDIAN: usize = 1;
const EVIDENCE_COUNT: usize = 6;
const SIG_SIZE: usize = 64;
const MAX_APP_ID: usize = 255;
const FIXED_PAYLOAD_SIZE: usize =
    DOMAIN.len() + TARGET.len() + 2 + 32 * (PIN_COUNT + EVIDENCE_COUNT);
const MAX_RECORD: usize = FIXED_PAYLOAD_SIZE + MAX_APP_ID + SIG_SIZE;

// The exact historic 14-component ordering from W2. CLI is a signed
// historical observation, never inserted into the runtime measurement.
// Runtime array: Host, Guardian, Bun, bootstrap, boot, graph, package,
// lock, Electron, API, KIPC, permissions, resolved resource policy.
#[derive(Clone, Copy)]
struct RuntimeMeasurement<'a> {
    app_id: &'a str,
    pins: [Hash; PIN_COUNT - 1],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Boot {
    Ordinary,
    RequiredGraph,
    RequiredMissingGraph,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Refusal {
    MissingGraph,
    NoConfiguredKey,
    MissingRecord,
    Size,
    InvalidKey,
    Signature,
    Domain,
    Target,
    Mode,
    AppId,
    Evidence,
    Pair,
    Mismatch,
    ChangedRecord,
    Read,
}

// In production this constructor is owned exclusively by a fixed
// reviewed compiled public-key source; never by a caller/record.
// The extracted component is private and test-registered only. No key is selected.
struct PinnedKey(VerifyingKey);
impl PinnedKey {
    fn from_compiled_bytes(bytes: &[u8; 32]) -> Result<Self, Refusal> {
        let key = VerifyingKey::from_bytes(bytes).map_err(|_| Refusal::InvalidKey)?;
        if key.is_weak() {
            return Err(Refusal::InvalidKey);
        }
        Ok(Self(key))
    }
}

// Explicitly separate attested historic CLI from runtime observations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct HistoricalCli(Hash);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Qualified {
    record_sha256: Hash,
    signed_pins: [Hash; PIN_COUNT],
    historical_cli: HistoricalCli,
}

impl Qualified {
    // The new unpublished schema9 contract binds the independently
    // authenticated record as well as the exact fourteen-field tuple.
    fn pair_sha256(&self) -> Hash {
        let mut hasher = Sha256::new();
        hasher.update(b"keld-gh451-menu-only-signed-pair/v1\0");
        hasher.update(self.record_sha256);
        for pin in self.signed_pins {
            hasher.update(pin);
        }
        hasher.finalize().into()
    }

    fn matches_descriptor(
        &self,
        pair: Hash,
        permissions: Hash,
        graph: Hash,
        resource_policy: Hash,
    ) -> bool {
        pair == self.pair_sha256()
            && permissions == self.signed_pins[12]
            && graph == self.signed_pins[6]
            && resource_policy == self.signed_pins[13]
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Selection {
    Ordinary,
    MenuOnly(Box<Qualified>),
}

fn selected_key() -> Option<PinnedKey> {
    // No key or authority is configured. The installed selector remains unchanged.
    None
}

// A single owned byte record, bounded before signature processing.
// This extraction uses memory readers only in its tests. A real retained
// platform reader is a separate review and is not connected here.
fn read_bounded(reader: impl Read) -> Result<Vec<u8>, Refusal> {
    let mut bytes = Vec::with_capacity(MAX_RECORD + 1);
    reader
        .take((MAX_RECORD + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| Refusal::Read)?;
    if bytes.len() > MAX_RECORD {
        return Err(Refusal::Size);
    }
    Ok(bytes)
}

fn take<'a>(cursor: &mut &'a [u8], count: usize) -> Result<&'a [u8], Refusal> {
    let (head, tail) = cursor.split_at_checked(count).ok_or(Refusal::Size)?;
    *cursor = tail;
    Ok(head)
}

fn hashes<const N: usize>(cursor: &mut &[u8]) -> Result<[Hash; N], Refusal> {
    let mut result = [[0; 32]; N];
    for hash in &mut result {
        hash.copy_from_slice(take(cursor, 32)?);
    }
    Ok(result)
}

// Parse exactly one canonical framed literal. Verify the signature over
// the original bytes, never a reserialized representation.
fn authenticate(
    key: &PinnedKey,
    record: &[u8],
    actual: &RuntimeMeasurement<'_>,
) -> Result<Qualified, Refusal> {
    if !(FIXED_PAYLOAD_SIZE + 1 + SIG_SIZE..=MAX_RECORD).contains(&record.len()) {
        return Err(Refusal::Size);
    }
    let (payload, sig) = record.split_at(record.len() - SIG_SIZE);
    let signature = Signature::from_bytes(sig.try_into().map_err(|_| Refusal::Size)?);
    key.0
        .verify_strict(payload, &signature)
        .map_err(|_| Refusal::Signature)?;
    let mut cursor = payload;
    if take(&mut cursor, DOMAIN.len())? != DOMAIN {
        return Err(Refusal::Domain);
    }
    if take(&mut cursor, TARGET.len())? != TARGET {
        return Err(Refusal::Target);
    }
    if take(&mut cursor, 1)? != [MODE] {
        return Err(Refusal::Mode);
    }
    let n = usize::from(take(&mut cursor, 1)?[0]);
    // actual.app_id comes from the *existing* B1 canonical-id validator.
    // Comparing literal bytes to that validated identity avoids a second
    // application-id grammar or an app/caller-supplied identity.
    if n == 0 || take(&mut cursor, n)? != actual.app_id.as_bytes() {
        return Err(Refusal::AppId);
    }
    let pins = hashes::<PIN_COUNT>(&mut cursor)?;
    let evidence = hashes::<EVIDENCE_COUNT>(&mut cursor)?;
    if !cursor.is_empty() {
        return Err(Refusal::Size);
    }
    if pins.contains(&[0; 32]) || evidence.contains(&[0; 32]) {
        return Err(Refusal::Evidence);
    }
    if pins[HOST] != pins[GUARDIAN] || actual.pins[HOST] != actual.pins[GUARDIAN] {
        return Err(Refusal::Pair);
    }
    // Do not synthesize a CLI observation from the signed expected value.
    // Signer measurement of historical CLI use is an explicit separate fact.
    if pins
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != CLI)
        .map(|(_, pin)| pin)
        .ne(actual.pins.iter())
    {
        return Err(Refusal::Mismatch);
    }
    Ok(Qualified {
        record_sha256: Sha256::digest(record).into(),
        signed_pins: pins,
        historical_cli: HistoricalCli(pins[CLI]),
    })
}

fn select(
    boot: Boot,
    key: Option<&PinnedKey>,
    bytes: Option<&[u8]>,
    actual: &RuntimeMeasurement<'_>,
) -> Result<Selection, Refusal> {
    match boot {
        Boot::Ordinary => return Ok(Selection::Ordinary),
        Boot::RequiredMissingGraph => return Err(Refusal::MissingGraph),
        Boot::RequiredGraph => {}
    }
    let key = key.ok_or(Refusal::NoConfiguredKey)?;
    let bytes = bytes.ok_or(Refusal::MissingRecord)?;
    Ok(Selection::MenuOnly(Box::new(authenticate(
        key, bytes, actual,
    )?)))
}

fn revalidate(
    retained: &Qualified,
    boot: Boot,
    key: Option<&PinnedKey>,
    record: Option<&[u8]>,
    actual: &RuntimeMeasurement<'_>,
) -> Result<(), Refusal> {
    match select(boot, key, record, actual)? {
        Selection::MenuOnly(current) if current.as_ref() == retained => Ok(()),
        _ => Err(Refusal::ChangedRecord),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Published RFC 8032 verification vector only. No signing key, signer or
    // C1 qualification record is generated or installed by these tests.
    const PUBLIC_1: [u8; 32] = [
        0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07,
        0x3a, 0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07,
        0x51, 0x1a,
    ];
    const RFC_SIGNATURE: [u8; 64] = [
        0xe5, 0x56, 0x43, 0x00, 0xc3, 0x60, 0xac, 0x72, 0x90, 0x86, 0xe2, 0xcc, 0x80, 0x6e, 0x82,
        0x8a, 0x84, 0x87, 0x7f, 0x1e, 0xb8, 0xe5, 0xd9, 0x74, 0xd8, 0x73, 0xe0, 0x65, 0x22, 0x49,
        0x01, 0x55, 0x5f, 0xb8, 0x82, 0x15, 0x90, 0xa3, 0x3b, 0xac, 0xc6, 0x1e, 0x39, 0x70, 0x1c,
        0xf9, 0xb4, 0x6b, 0xd2, 0x5b, 0xf5, 0xf0, 0x59, 0x5b, 0xbe, 0x24, 0x65, 0x51, 0x41, 0x43,
        0x8e, 0x7a, 0x10, 0x0b,
    ];

    fn fixture_pins() -> [Hash; PIN_COUNT] {
        [1_u8, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14].map(|byte| [byte; 32])
    }

    fn observed(pins: &[Hash; PIN_COUNT]) -> RuntimeMeasurement<'static> {
        RuntimeMeasurement {
            app_id: "org.example.qualification-fixture",
            pins: std::array::from_fn(|i| pins[if i < CLI { i } else { i + 1 }]),
        }
    }

    #[test]
    fn c1_rfc_public_verification_vector_and_weak_key_refusal() {
        let key = PinnedKey::from_compiled_bytes(&PUBLIC_1).unwrap();
        assert!(
            key.0
                .verify_strict(b"", &Signature::from_bytes(&RFC_SIGNATURE))
                .is_ok()
        );
        assert!(
            key.0
                .verify_strict(b"changed", &Signature::from_bytes(&RFC_SIGNATURE))
                .is_err()
        );
        let mut weak = [0; 32];
        weak[0] = 1;
        assert!(matches!(
            PinnedKey::from_compiled_bytes(&weak),
            Err(Refusal::InvalidKey)
        ));
    }

    #[test]
    fn c1_selected_key_absent_and_ordinary_refusal_boundary() {
        let actual = observed(&fixture_pins());
        let key = PinnedKey::from_compiled_bytes(&PUBLIC_1).unwrap();
        let unsigned = [0; FIXED_PAYLOAD_SIZE + 1 + SIG_SIZE];
        assert!(selected_key().is_none());
        assert!(super::super::selected_approval().is_none());
        assert_eq!(
            select(
                Boot::RequiredGraph,
                selected_key().as_ref(),
                Some(&unsigned),
                &actual
            ),
            Err(Refusal::NoConfiguredKey)
        );
        assert_eq!(
            select(Boot::RequiredGraph, Some(&key), None, &actual),
            Err(Refusal::MissingRecord)
        );
        assert_eq!(
            select(
                Boot::RequiredMissingGraph,
                Some(&key),
                Some(&unsigned),
                &actual
            ),
            Err(Refusal::MissingGraph)
        );
        assert_eq!(
            select(Boot::Ordinary, None, Some(&unsigned), &actual),
            Ok(Selection::Ordinary)
        );
        assert_eq!(
            select(Boot::Ordinary, Some(&key), Some(&unsigned), &actual),
            Ok(Selection::Ordinary)
        );
        assert_eq!(
            select(Boot::RequiredGraph, Some(&key), Some(&unsigned), &actual),
            Err(Refusal::Signature)
        );
    }

    #[test]
    fn c1_bounded_memory_input_and_unsigned_record_refusal() {
        let key = PinnedKey::from_compiled_bytes(&PUBLIC_1).unwrap();
        let actual = observed(&fixture_pins());
        let unsigned = vec![0; MAX_RECORD];
        assert_eq!(read_bounded(unsigned.as_slice()).unwrap(), unsigned);
        assert_eq!(
            read_bounded(vec![0; MAX_RECORD + 1].as_slice()),
            Err(Refusal::Size)
        );
        assert_eq!(
            authenticate(&key, &unsigned, &actual),
            Err(Refusal::Signature)
        );
        assert_eq!(
            authenticate(&key, &unsigned[..FIXED_PAYLOAD_SIZE + SIG_SIZE], &actual),
            Err(Refusal::Size)
        );
        assert_eq!(
            authenticate(&key, &[0; MAX_RECORD + 1], &actual),
            Err(Refusal::Size)
        );
    }

    #[test]
    fn c1_record_bound_descriptor_hash_is_not_a_qualification() {
        // Synthetic equality/hash control only. This value is not produced by
        // authentication, returned outside this test, or treated as admission.
        let pins = fixture_pins();
        let retained = Qualified {
            record_sha256: [19; 32],
            signed_pins: pins,
            historical_cli: HistoricalCli(pins[CLI]),
        };
        let pair = retained.pair_sha256();
        assert_eq!(
            pair,
            [
                159, 28, 180, 154, 142, 112, 24, 1, 99, 4, 130, 7, 183, 224, 155, 111, 58, 59, 158,
                108, 49, 208, 203, 86, 65, 250, 46, 109, 183, 55, 13, 89
            ]
        );
        let fields = [pair, pins[12], pins[6], pins[13]];
        assert!(retained.matches_descriptor(fields[0], fields[1], fields[2], fields[3]));
        for i in 0..4 {
            let mut changed = fields;
            changed[i][0] ^= 1;
            assert!(!retained.matches_descriptor(changed[0], changed[1], changed[2], changed[3]));
        }
        let other = Qualified {
            record_sha256: [20; 32],
            ..retained
        };
        assert_ne!(other.pair_sha256(), pair);
        assert_eq!(
            revalidate(&retained, Boot::Ordinary, None, None, &observed(&pins)),
            Err(Refusal::ChangedRecord)
        );
        assert_eq!(
            revalidate(&retained, Boot::RequiredGraph, None, None, &observed(&pins)),
            Err(Refusal::NoConfiguredKey)
        );
    }
}
