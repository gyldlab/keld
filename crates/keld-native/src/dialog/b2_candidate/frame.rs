//! Exact proposed B2 v1 binary envelope; never a grant or durability receipt.
#![forbid(unsafe_code)]
use sha2::{Digest, Sha256};

pub(super) const MAX_PAYLOAD: usize = 8 * 1024 * 1024;
const MAX_COMPONENT: usize = 255;
const MAX_REVISION: u64 = (1u64 << 53) - 1;
pub(super) const MAX_FRAME: usize = MAX_PAYLOAD + 166 + MAX_COMPONENT;

pub(super) fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Meta<'a> {
    pub base: &'a str,
    pub nonce: [u8; 40],
    pub generation: [u8; 16],
    pub operation: [u8; 16],
    pub revision: u64,
}

pub(super) fn valid_leaf(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_COMPONENT
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', '\0'])
        && !name.chars().any(char::is_control)
}

pub(super) fn derivative_name(base: &str, nonce: &[u8; 40]) -> Option<String> {
    if !valid_leaf(base) || nonce[0] == b'0' || !nonce.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let n = std::str::from_utf8(nonce).ok()?;
    let leaf = format!(".${base}_{n}.dtmp");
    valid_leaf(&leaf).then_some(leaf)
}

fn valid_meta(meta: Meta<'_>) -> bool {
    derivative_name(meta.base, &meta.nonce).is_some()
        && meta.generation != [0; 16]
        && meta.operation != [0; 16]
        && (1..=MAX_REVISION).contains(&meta.revision)
}

// The actual approved draw.io parser is an independent gate. This format
// component requires an explicit content predicate; callers cannot omit it.
pub(super) fn encode(
    meta: Meta<'_>,
    payload: &[u8],
    accepts_diagram: impl FnOnce(&str) -> bool,
) -> Option<Vec<u8>> {
    if !valid_meta(meta)
        || payload.is_empty()
        || payload.len() > MAX_PAYLOAD
        || !accepts_diagram(std::str::from_utf8(payload).ok()?)
    {
        return None;
    }
    let mut out = Vec::with_capacity(166 + meta.base.len() + payload.len());
    out.extend_from_slice(b"KELDB2D1");
    out.extend_from_slice(&meta.nonce);
    out.extend_from_slice(&u16::try_from(meta.base.len()).ok()?.to_be_bytes());
    out.extend_from_slice(meta.base.as_bytes());
    out.extend_from_slice(&meta.generation);
    out.extend_from_slice(&meta.operation);
    out.extend_from_slice(&meta.revision.to_be_bytes());
    out.extend_from_slice(&u32::try_from(payload.len()).ok()?.to_be_bytes());
    out.extend_from_slice(&digest(payload));
    out.extend_from_slice(payload);
    out.extend_from_slice(b"KELDEND1");
    out.extend_from_slice(&digest(&out));
    Some(out)
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Decoded<'a> {
    pub meta: Meta<'a>,
    pub payload: &'a [u8],
}

fn take<'a>(input: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (head, tail) = input.split_at_checked(n)?;
    *input = tail;
    Some(head)
}

pub(super) fn decode<'a>(
    original: &'a [u8],
    admitted_base: &str,
    exact_leaf: &str,
    accepts_diagram: impl FnOnce(&str) -> bool,
) -> Option<Decoded<'a>> {
    if original.len() > MAX_FRAME {
        return None;
    }
    let mut input = original;
    if take(&mut input, 8)? != b"KELDB2D1" {
        return None;
    }
    let nonce = take(&mut input, 40)?.try_into().ok()?;
    let base_len = usize::from(u16::from_be_bytes(take(&mut input, 2)?.try_into().ok()?));
    if !(1..=MAX_COMPONENT).contains(&base_len) {
        return None;
    }
    let base = std::str::from_utf8(take(&mut input, base_len)?).ok()?;
    let generation = take(&mut input, 16)?.try_into().ok()?;
    let operation = take(&mut input, 16)?.try_into().ok()?;
    let revision = u64::from_be_bytes(take(&mut input, 8)?.try_into().ok()?);
    let length = usize::try_from(u32::from_be_bytes(take(&mut input, 4)?.try_into().ok()?)).ok()?;
    let meta = Meta {
        base,
        nonce,
        generation,
        operation,
        revision,
    };
    if !valid_meta(meta)
        || base != admitted_base
        || derivative_name(base, &nonce)?.as_str() != exact_leaf
        || !(1..=MAX_PAYLOAD).contains(&length)
    {
        return None;
    }
    let payload_digest = take(&mut input, 32)?;
    let payload = take(&mut input, length)?;
    if payload_digest != digest(payload) || take(&mut input, 8)? != b"KELDEND1" {
        return None;
    }
    let trailer = take(&mut input, 32)?;
    if !input.is_empty()
        || trailer != digest(original.get(..original.len().checked_sub(32)?)?)
        || !accepts_diagram(std::str::from_utf8(payload).ok()?)
    {
        return None;
    }
    Some(Decoded { meta, payload })
}
