# Wire Formats and Contracts

Keld has no database. It has no ORM, no migrations, no schema.sql. What it has instead — and
what plays the same role, in that getting it wrong breaks compatibility for everyone downstream
— is a set of **durable shapes**: bytes on a socket, filenames the tooling agrees to look for,
environment variables handed to a child process, and error codes that appear in other people's
logs and issue trackers.

This document is the reference for those shapes. Everything here is read out of the code in
this repository; where a normative spec describes a shape that has no implementation, it is
labeled **specified, not implemented** and you should not assume it exists.

This is document 04 of the onboarding set;
[`02 — Architecture guide`](./02-architecture-guide.md) covers the system shape and the reasoning
behind it, and is the better place to start if you have not read it. See also
[`03 — API and CLI surface`](./03-api-and-cli-surface.md) for the developer-facing surface built on
these contracts. Normative source for the protocol:
[`docs/architecture/02-ipc.md`](../architecture/02-ipc.md).

> **Review gate.** Wire-protocol changes — kipc frames, manifest schema, update feed — require
> named independent protocol/security evidence under the standing repository-owner delegation,
> listed under `## Review gates` in the PR (root [`AGENTS.md`](../../AGENTS.md)).
> `crates/keld-ipc/AGENTS.md` adds the mechanics: a change to
> the frame layout, `FrameKind`, flags, or the handshake means a version bump plus the spec §2
> edit plus the code, **in one PR**. There is no such thing as landing the code first.

---

## 1. The kipc frame header

Every message on the control plane is a 16-byte little-endian header followed by `len` bytes of
payload. The size is a protocol constant, tested independently of any Rust struct layout so that
a field reordering can never silently change the wire
(`crates/keld-ipc/src/frame.rs:155-159` asserts `HEADER_LEN == 16`).

```text
frame  := header(16B) payload(len B)
header := magic:u16 | ver:u8 | kind:u8 | flags:u16 | channel:u16 | corr:u32 | len:u32
```

| Offset | Size | Field | Type | Source of value | Notes |
|---:|---:|---|---|---|---|
| 0 | 2 | `magic` | `u16` LE | Constant `MAGIC` | `u16::from_le_bytes(*b"KI")` = `0x494B`. On the wire the bytes read `4B 49`, i.e. ASCII `K`, `I` |
| 2 | 1 | `ver` | `u8` | Constant `PROTOCOL_VERSION` | Currently `2` (v2 HELLO token; KEL-60) |
| 3 | 1 | `kind` | `u8` | `FrameKind as u8` | See §2. Values `0..=10` |
| 4 | 2 | `flags` | `u16` LE | `FrameHeader.flags` | Bitfield. Only `FLAG_RAW` (`1 << 0`) is defined |
| 6 | 2 | `channel` | `u16` LE | `FrameHeader.channel` (a `ChannelId`) | Handle, not a name. See §4 |
| 8 | 4 | `corr` | `u32` LE | `CorrelationId.0` | `0` for uncorrelated kinds |
| 12 | 4 | `len` | `u32` LE | Payload byte count | Bytes following the header |

Two details that surprise people reading `FrameHeader` for the first time:

**`magic` and `ver` are not struct fields.** `FrameHeader` carries only `kind`, `flags`,
`channel`, `corr`, and `len`. The first three bytes are written from constants at encode time and
checked against constants at decode time, which means it is *impossible* to construct a header
claiming a version other than the current one. Version negotiation, when it arrives, will need a
deliberate change here rather than a new field assignment.

```rust
// crates/keld-ipc/src/frame.rs:112-122
pub fn encode(&self) -> [u8; HEADER_LEN] {
    let mut out = [0u8; HEADER_LEN];
    out[0..2].copy_from_slice(&MAGIC.to_le_bytes());
    out[2] = PROTOCOL_VERSION;
    out[3] = self.kind as u8;
    out[4..6].copy_from_slice(&self.flags.to_le_bytes());
    out[6..8].copy_from_slice(&self.channel.0.to_le_bytes());
    out[8..12].copy_from_slice(&self.corr.0.to_le_bytes());
    out[12..16].copy_from_slice(&self.len.to_le_bytes());
    out
}
```

**Little-endian is a protocol choice, not a host artifact.** Every multi-byte field is written with
an explicit `to_le_bytes()` and read with `from_le_bytes()`, so the encoding is identical on a
big-endian host. Do not replace these with pointer casts or `#[repr(C)]` transmutes.

### A real frame, byte for byte

An echo `CALL` carrying `EchoRequest { message: "kipc", count: 3 }` — these bytes were produced by
running the actual `encode` path, not derived by hand:

```text
header   4B 49 02 01 00 00 01 00 01 00 00 00 06 00 00 00
         └─┬─┘ │  │  └─┬─┘ └─┬─┘ └────┬────┘ └────┬────┘
         magic │  │  flags  chan     corr        len
             ver  kind=Call  =0      =1          =6
                    =1                =1(echo)

payload  04 6B 69 70 63 03
         │  └───┬────┘ │
         │      │      └─ count: u32 = 3          (postcard varint)
         │      └──────── "kipc"                  (UTF-8 bytes)
         └─────────────── string length = 4       (postcard varint)
```

And the v2 HELLO frame that opens every session — kind `0`, `len` 32, then 32 token
bytes (fixture `0xA5` repeated; live tokens are `getrandom`):

```text
4B 49 02 00 00 00 00 00 00 00 00 00 20 00 00 00  a5 × 32
```

---

## 2. Frame kinds

`FrameKind` is `#[repr(u8)]` with 11 variants (`crates/keld-ipc/src/frame.rs:19-45`). All 11 are
*defined* — the roundtrip test encodes and decodes every one. Hello, Call, Reply, Err, Event, and
Ping have senders today; StreamOpen/Chunk/Close, Cancel, and Grant remain defined-only. The byte values are frozen
protocol facts.

| Value | Variant | Purpose | Implemented? |
|---:|---|---|---|
| 0 | `Hello` | Handshake: version + channel table exchange | **Partial** — version only, no channel table (§6) |
| 1 | `Call` | Request expecting exactly one `Reply` or `Err` | **Live** on echo, FS, and lifecycle `Quit` |
| 2 | `Reply` | Successful response to a `Call` | **Live** on echo, FS, and lifecycle `Quit` |
| 3 | `Err` | Failed response to a `Call` | **Live** on FS deny / I/O (`keld-native::fs`) |
| 4 | `Event` | Fire-and-forget notification | **Live** on lifecycle `Ready` / `LastWindowClosed` (KEL-72) |
| 5 | `StreamOpen` | Opens a stream on a channel | Defined only |
| 6 | `StreamChunk` | One stream chunk; payload may reference the bulk lane | Defined only |
| 7 | `StreamClose` | Graceful end of stream | Defined only |
| 8 | `Cancel` | Cancels an in-flight `Call` or stream | Defined only |
| 9 | `Grant` | Grants flow-control credit on a channel | Defined only |
| 10 | `Ping` | Liveness probe | **Live** — echoed back with the same channel and corr |

There is no `Pong`. A liveness reply is a `Ping` frame returned with the sender's `channel` and
`corr` (`crates/keld-ipc/src/session.rs:36-38`).

### Flags

One flag is defined:

```rust
// crates/keld-ipc/src/frame.rs:68-69
/// Header flag: payload is raw bytes (bulk-lane reference or inline), not codec-encoded.
pub const FLAG_RAW: u16 = 1 << 0;
```

`FLAG_RAW` distinguishes "this payload is a postcard-encoded schema type" from "this payload is
opaque bytes — either inline, or a `{ring offset, len, generation}` reference into the shared-memory
bulk lane". Nothing sets it today; the bulk lane it exists for is §10.

---

## 3. Reading and writing frames

`crates/keld-ipc/src/link.rs` provides the framed I/O. It is deliberately minimal and explicitly
labelled "app-link control plane **v0**":

```rust
pub fn read_frame<S: Read>(stream: &mut S) -> Result<(FrameHeader, Vec<u8>), IpcError>
pub fn write_frame<S: Write>(
    stream: &mut S, kind: FrameKind, flags: u16,
    channel: ChannelId, corr: CorrelationId, payload: &[u8],
) -> Result<(), IpcError>
```

`write_frame` writes the header and payload separately, then flushes. Flushing does not make
delivery atomic: the peer can receive a partial frame if a write fails or the link closes.
`read_frame` uses `read_exact` for the 16-byte header and then for the declared `len` bytes;
an incomplete header or payload is an I/O error.
After any `read_frame` error (including invalid headers, oversized payloads, and I/O errors),
or a write-side I/O failure or timeout, **discard the link**. Unread or partially written
bytes can be misinterpreted as a new frame. Do not retry on the damaged stream. The bootstrap
listener consumes the locator after authentication, and `WorkerLink.open` runs at most once
per realm. If the host supports recovery, it must provision a fresh role generation with a
new authenticated connection. Otherwise, restart the session. Each link needs **one serialized
writer**: concurrent `write_frame` calls must not interleave header and payload bytes.

**Know what this is not.** `crates/keld-ipc/AGENTS.md` requires the eventual implementation to be a
state machine with no steady-state allocation, and says so bluntly: "State-machine readers/writers.
No async, no steady-state alloc (`Vec`/frame = wrong design)." The current code is blocking and
allocates a `Vec` per frame. It has the right *format* and the wrong *mechanics*, on purpose, so
that the format could be pinned down and tested before the hot-path work begins. Do not treat
`link.rs` as the model for the reader you are eventually going to write.

### What decoding does not check

`FrameHeader::decode` validates magic, version, and kind. It does not validate the
payload bytes. `read_frame` **does** reject a declared `header.len` above
[`MAX_FRAME_LEN`](../../crates/keld-ipc/src/lib.rs) (**16 MiB**) *before* allocating the
payload `Vec` (`ensure_payload_len` → `KELD-IPC-004`). A forged `u32` must not become a
multi-GiB allocation. The 4 GiB “allocate verbatim” story is stale.

What remains parked (crate `AGENTS.md`, not this slice): a `Vec` per frame instead of a
caller-owned bounded buffer. Blocking `read_exact`/`write_all` now have a 5s OS deadline
(`AppLinkDeadlines` / `KELD-IPC-006`); do not treat `link.rs` as the eventual hot-path
reader. Fuzz decode paths — malformed webview input is expected.

---

## 4. `ChannelId` and `CorrelationId`

```rust
// crates/keld-ipc/src/frame.rs
pub struct ChannelId(pub(crate) u16);
pub struct CorrelationId(pub u32);
```

**`ChannelId` is unforgeable outside `keld-ipc` (#634).** Its field is private to the
crate, so other crates get an id only from a `keld_ipc::channel_table` entry (or a
constant derived from one) or from a header `keld-ipc` decoded, and compare it only
with another id. Tests that need an unallocated id use `ChannelId::for_test`, behind
keld-ipc's non-default `test-channel-ids` feature
([gh508 §11](../specs/gh508-kipc-channel-table.md#11-implementation-record-x05-t4-597)).

**v0 contract: channel ids are fixed `u16` values from that one table on both sides.**
HELLO does not exchange a name table. Every frame still carries a two-byte
`ChannelId` handle, never a string — that part of `crates/keld-ipc/src/lib.rs`
("Channel names never travel per-call") is already true. Handshake name/table
negotiation (resolve `"notes.save"` once, then use the handle) is later work
and is what keeps a future call allocation-free enough for the p99 ≤ 100 µs
budget in [`01` §5](../architecture/01-overview.md). The `ECHO_CHANNEL` comment
"resolved at handshake in later versions" names that future, not the current
protocol.

Currently allocated:

| Channel | Value | Purpose | Defined at |
|---|---:|---|---|
| `HANDSHAKE_CHANNEL` | `0` | Handshake frames | `crates/keld-ipc/src/channel_table.rs` (reserved, never allocatable) |
| `ECHO_CHANNEL` | `1` | The echo vertical slice | `crates/keld-ipc/src/echo.rs` |
| `FS_CHANNEL` | `2` | Host `fs.read` / `fs.write` | `crates/keld-native/src/fs.rs` |
| `LIFECYCLE_CHANNEL` | `3` | Host ready / last-window-closed / quit | `crates/keld-ipc/src/lifecycle.rs` |

**`CorrelationId` pairs a `Reply` or `Err` with its `Call`.** The client picks it; the server echoes
it back unchanged. Uncorrelated kinds use `0` (reserved for `HELLO`). `echo_call`
hardcodes `CorrelationId(1)` for its one-shot path. `echo_invoke` takes the caller's
`corr`; the Bun `WorkerLink` under `AppLinkSession` allocates monotonically, skipping
`0` and every id still pending. Its asynchronous calls may overlap; a role has at most
one blocking call in flight (GH-527).

---

## 5. Decode errors

`HeaderError` (`crates/keld-ipc/src/frame.rs:86-107`) has exactly three cases, each carrying the
offending value so the message can name it:

| Variant | Raised when | `Display` output |
|---|---|---|
| `BadMagic(u16)` | First two bytes are not `0x494B` | `bad kipc magic: 0x____` |
| `BadVersion(u8)` | Version byte ≠ `PROTOCOL_VERSION` | `unsupported kipc version: _` |
| `BadKind(u8)` | Kind byte is outside `0..=10` | `unknown kipc frame kind: _` |

Note that `BadVersion` is a strict equality check, not a range or a negotiation — see §6. Two tests
cover the rejection paths (`rejects_bad_magic`, `rejects_unknown_kind`); there is no test for
`BadVersion` today.

`HeaderError` is wrapped by `IpcError::Header` via a `From` impl, which is how it reaches the
error-code taxonomy in §11.

---

## 6. The handshake

Roles are asymmetric so the host does not disclose the session token to an
unauthenticated connector. The client (child) already has the token from
`KELD_APP_LINK` and writes `Hello` first. The server (host) reads and verifies
before writing its own `Hello`.

```rust
// crates/keld-ipc/src/link.rs
pub fn handshake_client<S: Read + Write>(
    stream: &mut S,
    token: &SessionToken,
) -> Result<(), IpcError>
pub fn handshake_server<S: Read + Write>(
    stream: &mut S,
    token: &SessionToken,
) -> Result<(), IpcError>
```

What this actually establishes, and what it doesn't:

| Spec ([`02` §2](../architecture/02-ipc.md), `frame.rs:23`) | v2 reality |
|---|---|
| "Handshake: version + channel table exchange" | Version + **session token**. **No channel table** — both sides hardcode channel `0`, `ECHO_CHANNEL`, `FS_CHANNEL`, and `LIFECYCLE_CHANNEL` |
| "versioned at handshake" | Strict equality: a peer on any version other than `2` is rejected by `decode` before `handshake_client` / `handshake_server` even inspects the frame. No negotiation, no range, no downgrade |
| HELLO payload | 32 raw bytes (KEL-60). Shape is checked before token comparison: `kind=HELLO`, zero flags/channel/correlation, and declared length 32; a mismatch is `KELD-IPC-005`, while only an exactly shaped foreign token is `KELD-IPC-007`. The channel table will still have to live here later |

The token is minted by the host (`getrandom::fill`) and passed to the child in
`KELD_APP_LINK` as `<endpoint>#<64 hex chars>`. Unix binds inside a `0o700`
session directory. Windows binds one host-owned
`\\.\pipe\keld-<64 lowercase hex>` instance with a protected current-`TokenUser`
DACL and rejects remote clients. The token remains mandatory because that DACL
does not exclude another process running as the same user.

The client writes 48 bytes (16-byte header plus 32-byte token) first; that
fits in any socket buffer. The server does not write those bytes until the
payload matches. A later channel table of meaningful size will need revisiting.

`echo_call` is still the one-shot helper: deadline + `handshake_client` + one CALL.
Calling it twice on one stream sends a second `HELLO`. The server fails the session
with `KELD-IPC-005`; the client observes `KELD-IPC-001` because the peer closed.
Further CALLs on a live session use `echo_invoke` (Rust) / `AppLinkSession.echo`
(Bun). The hello template holds that session for its one demo CALL, then closes.

---

## 7. The codec: postcard

Structured payloads are [postcard](https://docs.rs/postcard) over `serde`. Decode
rejects leftover bytes (`take_from_bytes` plus an empty remainder):

```rust
// crates/keld-ipc/src/codec.rs
pub fn decode<T: serde::de::DeserializeOwned>(payload: &[u8]) -> Result<T, IpcError> {
    let (value, rest) = take_from_bytes(payload).map_err(IpcError::Codec)?;
    if rest.is_empty() {
        Ok(value)
    } else {
        Err(IpcError::Codec(postcard::Error::DeserializeBadEncoding))
    }
}
pub fn encode<T: serde::Serialize>(value: &T) -> Result<Vec<u8>, IpcError> {
    to_allocvec(value).map_err(IpcError::Codec)
}
```

Postcard encodes integers wider than `u8` as varints and prefixes sequences with a varint length,
which is why `EchoRequest { message: "kipc", count: 3 }` costs 6 bytes on the wire (§1) rather than
the 12+ a fixed-width or self-describing encoding would need.

### Why postcard and not JSON

The evaluation is in [`10-ipc-state-of-the-art.md`](../research/library/ipc-runtime/10-ipc-state-of-the-art.md) and the
decision is normative in [`02` §2](../architecture/02-ipc.md):

| Candidate | Verdict |
|---|---|
| `serde_json` | Baseline 1×; requires a copy plus UTF-8 validation. Debuggable, but the wrong default for a hot path |
| **postcard** | Compact, `no_std`-friendly, pairs cleanly with `RAW`/shm for bulk. **Chosen** for the control plane |
| flatbuffers / Cap'n Proto | Near zero-copy but schema tooling is heavy. Overkill for command RPC; reconsider for bulk later |
| bincode | Fast Rust↔Rust, less portable to TypeScript. Rejected for public contracts |

The framing is worth stating explicitly, because each competitor made a different tradeoff: Electron
uses Structured Clone IPC, Tauri uses serde-JSON `invoke`, Electrobun uses JSON-RPC over localhost
WebSockets, and Deno Desktop deletes the boundary. Keld's position is that the mediation cost gets
*engineered away* with binary framing plus shared memory — not avoided by removing the security
boundary.

**JSON has exactly one sanctioned use**: the human-readable dump behind `keld dev --inspect-ipc`
([`06` §5](../architecture/06-runtime-and-tooling.md)). `crates/keld-ipc/AGENTS.md` states the rule
as "postcard on hot path; JSON only for `--inspect-ipc` debug." Neither the debug codec nor the flag
exists yet.

---

## 8. Application-level contracts: echo (ungated), FS (guarded), lifecycle

Three channels have handlers today. Echo is the ungated demo. FS is the first
privileged path — guard-checked before any OS call. Lifecycle is session control
on an app-link the host already minted, not an OS-authority grant.

Echo (`ECHO_CHANNEL`) is still the smallest vertical slice: two structs, one
handler, one channel constant.

```rust
// crates/keld-ipc/src/echo.rs:10-28
pub const ECHO_CHANNEL: ChannelId = crate::channel_table::ECHO.id();

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EchoRequest {
    pub message: String,
    /// Repeat count metadata (demonstrates structured fields).
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EchoResponse {
    pub message: String,
    pub count: u32,
}
```

`handle_echo` decodes an `EchoRequest` and re-encodes the same values as an `EchoResponse` — the
`count` field exists purely to prove that a multi-field struct survives the round trip.

### Session behavior

`serve_echo_session` (`crates/keld-ipc/src/session.rs:16-47`) is a blocking loop that fails closed:

| Received | Response |
|---|---|
| `Call` on `ECHO_CHANNEL` | `Reply` on `ECHO_CHANNEL` with the caller's `corr` |
| `Ping` (any channel) | `Ping` back with the same channel and `corr` |
| Clean EOF | Loop exits, session ends `Ok` |
| **Anything else** — including a `Call` on a different channel | `IpcError::Protocol`, session terminates |

Echo is **ungated on purpose**: the frame goes from decode straight to handler.
`keld-guard::evaluate` is not on this path. That is not the privileged-IPC story.
`keld-guard::evaluate` applies `app.*` grants only to `AppProcess`; another
principal presented for those capabilities is `KELD-GUARD006`. The media
wrapper first requires a minted `Webview`: missing identity or `AppProcess` is
`KELD-GUARD007`, while that valid `Webview` reaches `evaluate` and is currently
`KELD-GUARD006` until window-level grants exist. This path is live for MCP
`keld_permissions_explain`, applicable new-request media callbacks, and
privileged kipc via `dispatch_privileged` (KEL-69). Echo does not call the guard.
[Wry 0.56.1 documents](https://docs.rs/wry/0.56.1/wry/struct.WebViewBuilder.html#method.with_permission_handler)
that saved browser preferences can bypass its callback, and its pinned
[`build.rs`](https://github.com/tauri-apps/wry/blob/14be44842747a62c4110bd982f61f6c1acd705c3/build.rs)
cfg-removes the delegate below macOS 12 on debug hosts. Current v0 neither
proves nor claims default denial for those cases; they block full KEL-132
closure until the approved [KEL-135 profile lifecycle](../specs/kel135-persistent-profile-identity.md)
and oldest-supported-macOS evidence land.

**The guarded FS route is implemented on the app link.** `FS_CHANNEL`
(`keld-native::fs`, KEL-130) runs every admitted `fs.read` / `fs.write` `Call`
through `keld_ipc::guard_dispatch::dispatch_privileged`, borrows its first-match
permit, and uses the matching retained `FsBroker` scope before touching disk.
A deny or broker failure is a `FrameKind::Err` carrying a postcard
`CallError { code, message }` (spec 02 §2) whose `code` is the guard's
`KELD-GUARD*` or one of `KELD-NATIVE-001..008` — read as a field, never parsed
out of the text. The guarded app-link filesystem route is implemented
(KEL-102/T3 landed); macOS project-policy verification and absent-policy broker-deny
fallback are verified, while non-macOS policy producers, renderer forwarding, and
full hostile/deadline/quiescence qualification remain incomplete. Echo remaining
ungated does not mean privileged frames skip the guard.

**Lifecycle is session control, not an OS grant.** `LIFECYCLE_CHANNEL` (KEL-72)
sends `FrameKind::Event` `Ready` / `LastWindowClosed` and accepts `Call` `Quit`.
It is not routed through `dispatch_privileged`: ready / last-window / quit ride
the app-link the host already minted (`crates/keld-ipc/src/lifecycle.rs`).
`@keld/electron` maps those onto `app.whenReady` / `window-all-closed` / `app.quit`.

`keld-guard::evaluate` also runs for MCP `keld_permissions_explain` and each
applicable new-request webview media callback under the identity/code rule
above (KEL-73); the saved-preference and older-macOS boundaries remain open. Echo and other ungated
demo paths do not make the
[`03` §1](../architecture/03-security.md) "every privileged operation passes the
guard" property true of *all* IPC — only of the privileged channels that call
`dispatch_privileged`.

Coverage: `crates/keld-ipc/tests/echo_link.rs` and
`crates/keld-cli/tests/bun_echo.rs` for echo; `crates/keld-native/tests/fs_session.rs`
for FS allow/deny; `crates/keld-compat/tests/electron_lifecycle.rs` for lifecycle
Events over a real Bun `@keld/electron` fixture.

---

## 9. Transport: the app-link

[`02` §1](../architecture/02-ipc.md) specifies two links:

```text
webview ⇄ host        "wv-link"   native bridge (control) + keld:// scheme (bulk)
host    ⇄ app process "app-link"  UDS/named pipe (control) + shm rings (bulk)
webview ⇄ app process             routed via host (both links), never direct
```

Only the app-link control plane exists. Its platform listener, session token,
authenticated admission, and endpoint cleanup are implemented by
`keld_ipc::BootstrapListener` (`crates/keld-ipc/src/bootstrap.rs`).
`crates/keld-core/src/echo_link.rs` consumes that primitive for the host-owned echo
session, which CLI diagnostics re-export; the kipc wire/session functions remain
generic over their I/O traits.

| | Unix | Windows |
|---|---|---|
| **Spec** ([`02` §1](../architecture/02-ipc.md)) | Unix domain socket | **Named pipe** |
| **Code** (`crates/keld-ipc/src/bootstrap.rs`) | `UnixListener` / `UnixStream` | `WindowsNamedPipeBootstrapListener` / `WindowsNamedPipeBootstrapStream` |
| Endpoint value | Path + `#` + 64 hex chars | `\\.\pipe\keld-<64 lowercase hex>` + `#` + 64 hex chars |

**The Windows OS-object divergence is closed (KEL-101).** The pipe has exactly one
protected allow ACE for the host's current `TokenUser` SID with mask
`0x0012_019B`, is non-inheritable, permits one local instance, and rejects remote
clients. A real distinct ordinary-user process observed raw
`ERROR_ACCESS_DENIED (5)` while an absent-pipe control observed
`ERROR_FILE_NOT_FOUND (2)`; the denial did not consume admission, and the
intended same-user client then completed HELLO and echo. Same-user processes are
still authenticated by the v2 token, and no protection against administrators
or same-user malware is claimed. Decimal loopback parsing remains client-only
diagnostic compatibility pending KEL-101/T5; new hosts never produce or fall
back to it.

On successful authentication, `BootstrapListener` removes the Unix socket and
owner-only session directory; shutdown and `Drop` also perform best-effort endpoint
cleanup (`crates/keld-ipc/src/bootstrap.rs`). That matters because a stale Unix socket
at the same path would make the next `bind` fail.

---

## 10. Lanes specified but not built

Everything in this section is **specified, not implemented**. The frame kinds that will carry it
already have their byte values assigned (§2), which is the extent of the current investment.

**Shared-memory bulk lane (app-link).** A pair of SPSC ring buffers, one per direction, created by
the host and passed to Bun at spawn via memfd / `shm_open` / named section with fd or handle
inheritance. JS reads and writes through `ArrayBuffer` views over the mapping. A control frame
carries `{ring offset, len, generation}` and the payload bytes are never re-serialized. Fallback:
inline `FLAG_RAW` frames on the socket where shm is unavailable — containers, exotic sandboxes.
The future shm module is one sanctioned `keld-ipc` unsafe owner and does not
exist yet; the reviewed `windows_named_pipe` module is the current other owner.

**`keld://` streaming (wv-link).** Engines do not reliably expose shared memory to page JS, so bulk
data to and from webviews rides a custom scheme instead: `keld://c/{channel}` request/response with
streaming bodies, served through `WKURLSchemeHandler`, WebView2's `WebResourceRequested`, or
WebKitGTK 2.40+ streams. Keld keeps `postMessage` control-only. On WebView2 the page can post
JSON-convertible values and the host can read JSON/string representations; that path is not a
generic binary lane. A renderer→app-process transfer (Electron's `send(bigBuffer)` pattern) is
routed through the host. A platform adapter may forward into a qualified role-private bulk ring, but
each engine path must measure and report its end-to-end copies; neither a custom scheme nor a binary
codec establishes zero-copy by itself.

**Backpressure.** Per-channel credit windows granted in `Grant` frames, SPSC credit counting;
senders suspend at zero credit (a promise in JS, a state-machine pause in Rust). The design rule is
absolute — "No unbounded queues anywhere". Credit windows bound admitted credit-accounted units per
channel; producer queues, handler queues, bytes per unit/window, and scheduling/fairness require
separate bounds and qualification under load.

**Cancellation.** `Cancel` frames carry the `corr` of the target `Call` or stream; handlers observe
an `AbortSignal` in JS and a `CancelToken` in Rust.

**Schema-first contracts.** The general destination is TypeScript `.k.ts` authoring through
`@keld/schema`, from which `keld gen` emits TS client/server stubs, Rust `serde` types and handler
traits, the channel table for the handshake, and — the part that matters most — the **permission
stubs**, so that the manifest generator and the guard enforce the same source of truth
([`02` §4](../architecture/02-ipc.md)). Neither `@keld/schema` nor live `keld gen` exists. KEL-98's
bounded bootstrap derives checked-in compile-time TypeScript payload declarations from the
already-shipped Rust `EchoRequest` / `EchoResponse` structs; the current echo adapter imports and
re-exports those declarations as types while retaining its independently tested postcard codec.
This does not become the general schema-authoring model or replace runtime validation.

---

## 11. Config and manifest file contracts

### The sanctioned filenames

Root [`AGENTS.md`](../../AGENTS.md) § Rust, TypeScript, and naming is unambiguous: these four names, and nothing else,
without a spec change.

| File | Role | Generated by (per [`04` §2](../architecture/04-electron-compat.md)) | Exists today? |
|---|---|---|---|
| `keld.config.ts` | App identity, windows, runtime choice, engine policy, dev server | `keld migrate` / `create-keld` | **Partial** — the macOS/Windows dev compiler reads `name`, `entry`, and `renderer`; the full schema is absent, and the no-flag host consumes only compiled `keld.boot.json` |
| `keld.permissions.jsonc` | Capability manifest — see [`03` §2](../architecture/03-security.md) | `keld migrate` + the doctor recorder | **Partial**: hand-written, read by the macOS project policy and `keld build`; no generator |
| `keld.build.ts` | Packaging: targets, signing, full update feed, optional delta settings | `keld migrate`, from electron-builder config | **Partial**: hand-written, read by `keld build` for macOS arm64 with a local signature; no update feed or generator |
| `keld.compat.ts` | Compat switches: quirks flags, `sendSync` policy, shim logging | `keld migrate`, migrated apps only | **No** |

Two more files are *edited* rather than owned: `package.json` (scripts and `@keld/*` deps replacing
`electron*`) and `bunfig.toml` or the bundler alias config (`electron` → `@keld/electron`). The spec
is emphatic about what is absent from that list: no `src-tauri/`, no Rust files, no new IDL anywhere
in the migration path.

### What `keld.config.ts` actually is today

`keld create <name>` writes eight files (`crates/keld-cli/src/template.rs`):
`keld.config.ts`, `package.json`, `index.html`, `src/kipc-transport.ts`,
`src/echo.generated.ts`, `src/main.ts`, `src/kipc.ts`, and `.gitignore`.
The generated `src/kipc-transport.ts` is the embedded canonical transport
(`packages/@keld/kipc/src/transport.ts`). The generated `src/main.ts` composes the
golden-vector-tested echo adapter with `src/main-body.ts`; the adapter's type-only imports
consume Rust-derived declarations from `src/echo.generated.ts`. That source-time-only file
is not copied into the runtime stage. The generated `src/kipc.ts` is a tiny compatibility
re-export from `src/main.ts`, not a second wire implementation. The repository's
`src/kipc.test.ts` is deliberately not emitted. The config is this, in full, with `{{name}}`
substituted at scaffold time:

```ts
/** Keld app config — compiled by the CLI at dev/build time. */
export default {
  name: "{{name}}",
  entry: "src/main.ts",
  renderer: "index.html",
} as const;
```

Compare that with the sketch in [`04` §2](../architecture/04-electron-compat.md), which imports
`defineConfig` from `@keld/cli` and carries `app`, `runtime`, `windows`, `web`, `compat`, and `dev`
sections. Three honest observations about the gap:

1. **The macOS/Windows dev compiler reads name + entry + renderer.** `keld dev`
   uses the small reviewed project readers to compile those values into a
   strict `keld.boot.json`; the no-flag host never evaluates TypeScript.
   `find_project_root` still walks up looking for the source file and `keld
   doctor` confirms the required inputs. Other keys are not a config schema yet.
2. **`entry`, `renderer`, and the kipc transport sidecar are staged inputs.** The
   compiler copies the contained project-relative entry and renderer, and when
   `src/kipc-transport.ts` exists it copies that file too so Bun can resolve the
   embedded KEL-136 transport from the staged `src/main.ts`. The host starts Bun
   from the descriptor's validated `entry` and loads the validated renderer bytes
   as inline HTML. `keld hello` still uses `HELLO_HTML`.
3. **`defineConfig` cannot exist yet**, because `@keld/cli` has no code.
   `@keld/kipc` and `@keld/electron` are live under `packages/`; the other
   `@keld/*` packages are still absent.

### The permission manifest

`keld.permissions.jsonc` is the highest-stakes contract in the system. Its shape is
normative in [`03` §2](../architecture/03-security.md). v0 code is
`parse_manifest` / `load_manifest` / `evaluate` in `keld-guard` (path scopes for
`app.<group>.<action>`). Recorder and `keld doctor --permissions` are not this slice.
Privileged kipc uses `dispatch_privileged` (KEL-69). Applicable new-request
webview camera/microphone callbacks call `evaluate` (`web.camera` /
`web.microphone`, KEL-59) under the identity/code rule above (KEL-73);
saved-preference/KEL-135 and older-macOS boundaries remain open.

**v0 matcher:** `$VARS` match as **literals**; a `..` path segment is always out of
scope; symlink canonicalization is not in this slice. That is not an Allow.
**Destination** (spec 03): host resolves `$VARS`, then normalizes symlink/`..`
before matching. A channel's declared capability set — derived from its `.k.ts`
contract — must be a subset of the caller's grants; that grant-shape rule is still
the destination. `crates/keld-guard/AGENTS.md` documents the v0 exception and keeps
bypass fixtures (traversal, symlink swap, case folding, wildcard-swallow) as
permanent tests for when the destination matcher lands.

---

## 12. The spawn contract

When the host starts the developer's JS main process, everything the child needs to find its way
back arrives through the environment. This is the contract that lets the Bun process be a plain
`bun run` with no embedding and no patched runtime — [`06` §1](../architecture/06-runtime-and-tooling.md)
calls it "a versioned process contract" and is explicit that it is a contract *instead of* embedding,
because Bun has no stable embedding C API.

### What the code actually passes

On macOS and Windows, `keld dev` first spawns the staged no-flag host. The
macOS authenticated guardian or Windows primary owner composes
`keld_runtime::Supervisor`, which owns Bun's captured stdout/stderr and termination
ledger. The command factory sets argv/cwd/env for the staged entry:

```rust
// crates/keld-host/src/main.rs (private authenticated guardian role)
let mut command = Command::new("bun");
command
    .arg("run")
    .arg(root.join(&entry))
    .current_dir(&root)
    .env("KELD_APP_LINK", &app_link)
    .stdin(Stdio::null());
```

| Variable | Value | Consumed by |
|---|---|---|
| `KELD_APP_LINK` | `<endpoint>#<64 hex chars>` — Unix endpoint is the UDS path; Windows endpoint is `\\.\pipe\keld-<64 lowercase hex>`; both are minted by `keld_ipc::BootstrapListener` | The generated `main.ts`; absence is a hard error; missing `#token` is `KELD-IPC-007` |
| `KELD_DEV_LEASE` | Exact private value `stdin-v1`; the data stream is stdin and carries no authority | The staged macOS and Windows hosts. macOS validates a read-only pipe and marks it non-inheritable before guardian spawn. Windows clears inheritance on the live stdin handle before primary spawn, gives Bun null stdin, and removes the variable. Both ignore bytes and treat EOF as CLI loss; Windows also preserves read/tail errors, while its raw cross-process handle-table census remains an open T4 evidence row. |

`KELD_BIN` (`std::env::current_exe()`, the path to the running `keld` binary) existed only so the
Bun child could shell out to `keld ipc-client` — it was removed in KEL-30 once `main.ts` started
speaking kipc itself via its embedded client, so `run_dev_echo` no longer takes a `keld_bin` parameter at
all. `keld ipc-client echo` still exists as a standalone CLI utility; nothing spawns it anymore.

The child's half of the contract is to refuse to run outside it:

```ts
// generated src/main.ts (body source: templates/hello/src/main-body.ts)
const link = process.env.KELD_APP_LINK;
if (!link) {
  console.error(
    "KELD-CLI-010: KELD_APP_LINK is unset — run the app with `keld dev`, not `bun` directly.",
  );
  process.exit(1);
}
```

That is the error standard (§13) applied to an environment contract: it names the missing variable
and gives the exact command to use instead.

### Canonical names and absent future lanes

`KELD_APP_LINK` is the sole Bun bootstrap contract. `KELD_DEV_LEASE` is a
separate CLI-to-host liveness classification and is deliberately absent from
Bun. `KELD_BIN` disappeared when the direct kipc client landed. `KELD_LINK`,
`KELD_SHM`, `KELD_CONTRACT`, `KELD_IPC_FD`, and `keld.app.json` are not live
contracts; optional measured bulk handles and generated channel metadata remain
future reviewed work rather than parallel environment aliases.

---

## 13. Error code taxonomy

[`07` §2](../architecture/07-agent-experience.md) makes errors a framework-wide contract, on the
premise that a stable greppable code plus an imperative fix is what lets both a human and an agent
recover without reading source. Every developer-facing error carries five things: `code`, `message`
naming the failing value, `cause`, **`fix`** as an imperative next step, and a `docs` URL.

### Codes in the code today

| Code | Meaning | Defined at |
|---|---|---|
| `KELD-IPC-001` | I/O error | `keld-ipc/src/lib.rs:51` |
| `KELD-IPC-002` | Bad frame header (wraps `HeaderError`) | `lib.rs:52` |
| `KELD-IPC-003` | Codec error (postcard) | `lib.rs:53` |
| `KELD-IPC-004` | Payload too large for a kipc frame | `lib.rs:54` |
| `KELD-IPC-005` | Protocol error — unexpected frame or state | `lib.rs:57` |
| `KELD-IPC-006` | App-link I/O deadline exceeded | `keld-ipc/src/lib.rs` (`IpcError::Timeout`) |
| `KELD-IPC-007` | HELLO session token rejected | `keld-ipc/src/lib.rs` (`IpcError::HelloAuth`) |
| `KELD-WV-001` | No webview backend for this OS | `keld-wv/src/error.rs:33` |
| `KELD-WV-002` | Window creation failed | `error.rs:38` |
| `KELD-WV-003` | Webview creation failed | `error.rs:43` |
| `KELD-WV-004` | Event loop error | `error.rs:48` |
| `KELD-WV-005` | Navigation failed | `error.rs:49` |
| `KELD-WV-006` | Script evaluation failed | `error.rs:54` |
| `KELD-WV-007` | Unknown webview id | `error.rs:59` |
| `KELD-WV-008` | WebView2 runtime unavailable | `keld-wv/src/error.rs` (`WvError::WebView2RuntimeMissing`) |
| `KELD-WV-010` | Linux GPU safe-mode preparation failed | `keld-wv/src/error.rs` (`WvError::GpuSafeModePreparation`) |
| `KELD-CLI-010` | `KELD_APP_LINK` unset in the app process | `templates/hello/src/main-body.ts` |
| `KELD-CLI-020` | Invalid project name | `keld-cli/src/create.rs:28` |
| `KELD-CLI-021` | Target directory already exists | `create.rs:34` |
| `KELD-CLI-022` | Failed to write template | `create.rs:38` |
| `KELD-CLI-030` | Dev session I/O error | `keld-cli/src/dev.rs:30` |
| `KELD-CLI-031` | Dev session failed | `dev.rs:31` |
| `KELD-CLI-032` | Environment checks failed | `dev.rs:71` |
| `KELD-CLI-040` | Missing `--link` argument | `keld-cli/src/main.rs:111` |
| `KELD-CLI-044` | Unknown `create` / `dev` / `doctor` / `hello` flag (exit 2) | `keld-cli/src/flags.rs` |
| `KELD-CLI-045` | Reserved verb `build` / `migrate` / `gen` / `ext` (exit 2) | `keld-cli/src/verb.rs` |
| `KELD-CLI-046` | Unknown command (exit 2) | `keld-cli/src/verb.rs` |
| `KELD-CLI-047` | Owner-private no-flag boot staging failed | `keld-cli/src/boot.rs` |
| `KELD-CLI-048` | Delegated staged host exited unsuccessfully | `keld-cli/src/dev.rs` |

### The "errors state the fix" rule, demonstrated

`keld-wv` is the reference implementation, and its fix text is *tested* — `error.rs` asserts
that each of the nine variants renders both its code and a fix hint, so a message that degrades to
a bare description fails CI:

```rust
// crates/keld-wv/src/error.rs (Display for WvError)
Self::UnsupportedPlatform { os, issue } => write!(
    f,
    "KELD-WV-001: no webview backend for `{os}` yet. \
     Track {issue} or run on macOS, Windows, or Linux."
),
```

`os`/`issue` are almost never both live now — macOS (KEL-26), Windows (KEL-27), and Linux
(KEL-28) all have real backends as of 2026-08-16. This variant still exists for any other
target (`hello/mod.rs`'s fallback arm), naming architecture spec 05 §1 instead of a closed
ticket.

`keld-cli` follows the same shape (`KELD-CLI-021` names the colliding path *and* says "Choose
another name or remove the folder").

**The kipc codes do not meet the bar yet.** `KELD-IPC-001` through `005` render a code and a
description but no fix — compare "KELD-IPC-004: payload too large for kipc frame" with the `WV-001`
example above. Likewise `keld-guard`'s `DenyReason` renders the capability and the failing scope but
not the manifest edit that would grant it, which
[`07` §2](../architecture/07-agent-experience.md) names as the floor: `DenyReason` "is the floor —
it must also say what edit would grant it."

### Two conventions still unsettled

Worth knowing before you mint a new code, because both are cheap to fix now and expensive later:

- **Code format.** [`07` §2](../architecture/07-agent-experience.md) writes the pattern as
  `KELD-<area><nnn>` with `KELD-GUARD012` as its example — no separator before the digits. Every
  code actually in the codebase uses `KELD-<AREA>-<nnn>`. The implemented form is more readable and
  more greppable; the spec has not been updated to match.
- **Docs URLs and the registry.** The standard requires each code to resolve at
  `https://keld.dev/e/KELD-<area><nnn>`, and requires CI to fail when a code is added without a docs
  page. Error text does not yet carry that URL. The registry lives at
  [`docs/engineering/keld-error-codes.md`](../engineering/keld-error-codes.md) and is
  checked 1:1 against scanned sources by `crates/keld-cli/tests/error_registry.rs`.

The CLI half of the contract from [`07` §7](../architecture/07-agent-experience.md) is
partially implemented: `keld doctor --json` emits the findings array, and `keld mcp`
misuse exits `2`. Other verbs still exit `1` on failure and have no `--json` flag.

---

## 14. Change checklist

Before you touch anything in this document's scope:

| Change | Requires |
|---|---|
| Shared KIPC frame layout, `FrameKind`, flags, or ordinary handshake | Global protocol version bump + spec [`02` §2](../architecture/02-ipc.md) edit + code, **one PR**, wire review gate |
| A separate protocol with a divergent handshake | It MAY use an independent version only behind a disjoint endpoint namespace selected before parsing/handshake. Document the owner and wire contract in spec [`02` §2](../architecture/02-ipc.md), and test both cross-protocol refusals; a shared endpoint requires the global version bump above. |
| A new channel or a change to an existing payload struct | Public API review gate; contract belongs in a `.k.ts` schema once `@keld/schema` exists |
| Manifest schema (`keld.permissions.jsonc`) | Permission-model review gate **and** wire review gate |
| Update feed format | Wire review gate |
| A new config filename | Spec change — the four names in root `AGENTS.md` § Rust, TypeScript, and naming are exhaustive |
| A new error code | A docs page for it (the standard makes this a CI gate once the registry lands) |

And the standing rules that apply to all of it: test wire constants as protocol facts rather than as
struct layout (`HEADER_LEN == 16` is asserted independently for exactly this reason); fuzz the decode
paths, because malformed input from a webview is expected rather than exceptional; and keep the hot
path free of async and of steady-state allocation.
