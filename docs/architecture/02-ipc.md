# kipc — Keld's Typed IPC Plane

IPC is where every competitor made different tradeoffs (Electron Structured Clone IPC, Tauri
serde-JSON invoke, Electrobun localhost WebSockets, Deno deleting the boundary
entirely). Keld treats the IPC plane as a core product. Design goals: typed end-to-end,
binary, copy-accounted, backpressured, capability-checked, and fast enough that the
compat layer built on it beats Electron's native IPC.

## 1. Topology: two links, three principals

```text
webview_j ⇄ host       "wv-link"       engine bridge (control) + measured engine-specific bulk lane
host ⇄ app role_i      "app-link[i]"   UDS/named pipe (control) + optional measured shm lane
webview_j ⇄ app role_i                routed via host (both link classes), never direct
```

The generated [Current/Target/Evidence ledger](../engineering/product-status.md) owns
implementation status and evidence; this document owns the protocol and trust contract.

The host mediates everything. That's what makes capability checks, auditing, crash
isolation, and Electron-compat routing possible. Binary framing removes avoidable
serialization overhead; shared memory is added only to an attributed bulk bottleneck.
Mediation and browser-engine copies are measured, not described away.

Principal identity is authenticated **link metadata**, not a frame payload field. The
destination supervisor mints a role principal, creates the listener/token, spawns that
role and binds the accepted link to the principal before dispatch. A frame cannot select,
forge or upgrade its role. KEL-70's live generic supervisor does not yet perform this
binding; the `HELLO` token itself proves possession only.

**Current primary app-link identity (KEL-97):** Runtime's authenticated
`BoundRoleGeneration` retains its canonical owner and generation; Core keeps
that principal in the accepted primary row and reader context. Primary admission
rejects another role owner. Before decoding a Bun-to-Host unprivileged Echo
request, Core requires the current attempt and principal, the same reader-stop
instance, and a running session and reader. A retired or mismatched context is
inert before decoding or replying. macOS qualification exercises actual guardian
retirement and a G2 public-FS successor result, with exact bytes and a scoped
Guard denial that leaves the outside file unchanged. That successor proof does
not claim an outbound app Echo result, renderer continuity, OS containment or
role grants; the full named-role `RoleRegistry` composition remains Target.

**Destination role-instance contract (KEL-75):** a role instance is the host-owned
pair `(declared role, fresh generation)`. It is never inferred from a PID, listener
name, token, environment value or decoded frame. The host creates an endpoint/token
before spawn, admits an authenticated link, then binds that link as trusted metadata.
Revocation invalidates grants, routed virtual-port capabilities and optional mapping
handles before successor provisioning. `KELD_APP_LINK` carries only endpoint plus
possession secret; it never carries role or principal identity.

**Destination Bun-side link owner (GH-527, approved
[spec](../specs/gh527-worker-owned-blocking-call-transport.md)):** inside a role
process, one transport Worker owns the client end of the role generation's one
authenticated link, from `HELLO` to close. The role's main thread opens no socket.
Every frame it sends or receives, blocking or asynchronous, passes through that Worker.
Frames it sends reach the Worker by `postMessage` in send order, and the Worker writes
them to the link. Frames it receives arrive through one bounded, ordered shared-memory
ring that only the Worker writes; the blocking call's reply uses a separate reply slot
that keeps its place in that order. The main thread can therefore park in a blocking
host `CALL` while the link keeps draining. A second link for the same
generation is refused, and the Worker's death is that role's link loss. Current
(#528 T3): both Bun consumers, the hello scaffold's `AppLinkSession` and
`@keld/api`'s `LifecycleLink` (which `@keld/electron` re-exports), own their link
this way; the main-thread client path is removed. The role's `Quit` is its last call:
the link closes the moment the Quit REPLY returns, on every OS, so the host's post-Quit
drain ends at that EOF. A call still pending then ends as `KELD-IPC-022`, with
unknown host effect. Only a Host-issued `KELD-IPC-024` proves refusal before
execution. Neither timeout nor a lost reply permits automatic replay. The transport Worker's entry is the
transport file itself, so the transport is never bundled into an app entry, and a
release build strips its test hooks through the `KELD_KIPC_RELEASE` build-time
constant.

**v0 app-link (KEL-60/KEL-70/KEL-30/KEL-101):** one host-owned primary link
(`keld-core::EchoServer` / `HostOwnedHelloSession`) uses the shared
`keld-ipc::BootstrapListener`: a domain socket inside an owner-only (`0o700`)
session directory on Unix and one host-owned
`\\.\pipe\keld-<64 lowercase hex>` instance on Windows. The Windows pipe
rejects remote clients and has one protected allow ACE for the host's current
`TokenUser` SID with mask `0x0012_019B`. Both transports
require a 32-byte session token in the v2 `HELLO` payload,
minted by the host and passed to the child in `KELD_APP_LINK` as
`<endpoint>#<64 hex chars>`. Invalid endpoint/token text is `KELD-IPC-007`
before connect. On the wire, a wrong `HELLO` shape is `KELD-IPC-005`, while
`KELD-IPC-007` is reserved for an exactly shaped foreign token (§2). In
shipping `keld dev`, the staged no-flag host owns the listener and Bun
supervision, not the CLI. The hello-window session belongs to the retained
diagnostic/test path (`crates/keld-cli/src/dev.rs`: compare `run_dev_host`
with `run_dev_with_window`). The separate `ipc-echo` diagnostic starts an
`EchoServer`; `ipc-client echo` takes an explicit link
(`crates/keld-cli/src/main.rs`: `run_ipc_echo_demo`, `run_ipc_client_echo`).
Decimal loopback endpoints remain explicit client-only diagnostic
compatibility; no shipping Windows app-link producer binds or falls back to TCP.
Real Windows KEL-101/T4 evidence observed `ERROR_ACCESS_DENIED` from a distinct
ordinary-user token before admission, followed by an authorized same-user echo
and a fresh successor generation. The DACL does not exclude an administrator or
a malicious process running as the same user; the HELLO token remains mandatory.

**Windows updater lifecycle rendezvous (KEL-53 proof slice):** this is a distinct,
one-peer protocol on the dedicated `\\.\pipe\keld-lifecycle-<64 lowercase hex>`
namespace, disjoint from reusable app-link pipes. Clients reject the other namespace
before connect, so this discriminator selects the separate parser/nonce handshake
before any divergent record is read. After exact peer/process/token validation and
fresh client/server nonces, the server sends a fixed-size `KELD-LC1` binding challenge;
the client returns `KELD-LA1` only after validating install, purpose, both nonces and
both connected-process PIDs. The listener consumes its one-shot before sending a
same-context `KELD-LR1` receipt; the client cannot return an admitted connection before
verifying it. A cold successor may learn attempt/channel from the authenticated
keeper, but must revalidate them against the protected journal after lease acquisition
before mutation. LC1/LA1/LR1 version this KEL-53 protocol separately from generic kipc
frames; production capability handoff remains disconnected until lifecycle proof gates
pass. See KEL-53 for the record and failure contract.

**Windows activation-attempt subprotocol (KEL-53 T4d; endpoint layer, claim and health
record codec, connect-back locator and the claim and health exchange current; host
composition and bootstrap records target):** the candidate connect-back and the
Machine-UAC helper bootstrap use a
third one-peer protocol on the dedicated `\\.\pipe\keld-attempt-<64 lowercase hex>`
namespace, disjoint from app-link and lifecycle pipes. As `keld-ipc` requires for a
separate-version protocol, its clients reject the other `keld-*` namespaces before
connecting. It has its own magic values and message types and reuses only the low-level
framing, nonce, deadline and peer-verification utilities. KEL-53 §4 owns every other
rule, which is wire-gated: "Candidate connect-back" owns the connect-back endpoint, the
claim's quality of service and impersonation, and every record and its failures;
"Machine-UAC bootstrap" owns the bootstrap endpoint, roles, argument shape, quality of
service and impersonation. `keld-ipc` implements the endpoint layer. The exact name
predicate is `WindowsNamedPipeBootstrapStream::is_attempt_endpoint` in `bootstrap.rs`,
beside the app-link and lifecycle predicates and sharing their one locator-shape rule.
`keld-ipc::attempt` owns the three closed descriptors (owner, single-mask protected DACL,
explicit Medium no-write-up label), first-instance creation with readback, and the
identification-only client, which requires the server to be in its own session and its
descriptor to be exact before it sends. Each readback is compared with its form by the
named-pipe owner's one comparison, which the app-link and lifecycle pipes also use with
a DACL-only form. The shared token-fact reader
`query_windows_peer_token_facts` also reports each token's logon session
(`TokenStatistics.AuthenticationId`), elevation and elevation type, the facts KEL-53
requires of the claim writer's token and of the initiating token. On the byte layouts
KEL-53 fixes (owner decision `eff8e2fb`), `keld-ipc::attempt` also owns the claim and
health record codec (`KELD-AH1` to `KELD-AK1`), whose reader takes the 8-byte magic
first and refuses a record its position does not admit before reading further, and
the purpose-`1` connect-back locator, which shares its one prefix constant with
`is_attempt_endpoint` and is the claimant's check before `KELD-AA1`. The codec is
crate-private pure bytes: it builds on Windows, for its tests, and with the
non-product `fuzzing` feature, which exposes only its raw-byte fuzz hook; the locator
is Windows-only. The exchange runs inside the endpoint and the client, which never
expose their stream, so no other crate builds, sends or reads a record. The owner's
connect-back endpoint derives its name from the IDs its `KELD-AC1` carries; per
connection, under the landed per-connection deadline clamped to the claim deadline, it
reads the client's process ID and session, `KELD-AH1`, the claim writer's
identification-level token and the retained process pin that the caller's claimant
policy returns, disconnects and re-arms on any refusal, and consumes its one-shot
before `KELD-AR1`. The claim wait ends without a claimant at the claim deadline
(`KELD-IPC-018`) or when the endpoint's claim canceller, a `Send` handle taken before
the wait that the owner's watcher on its retained launch handle drives, ends it
(`KELD-IPC-028`); both close the endpoint. The cancel and the one-shot are serialised
on the instance:
- A cancel that acts before the one-shot is taken refuses it. This includes a cancel
  already in flight when the owner reaches the one-shot. No `KELD-AR1` is then sent,
  and the claimant reads end of file.
- A cancel after the one-shot is a no-op that aborts none of the accepted channel's
  I/O.
- The app-link bootstrap listener follows the same rule. A `shutdown` in flight at
  admission's one-shot yields `Cancelled`, never an authenticated stream that has been
  aborted.

After `KELD-AR1` the owner reads `KELD-AB1` and `KELD-AY1` by position, decides the health window (30 seconds plus a margin G, which the caller
passes until KEL-53 §6 S6c fixes it from its measurement) as a state machine over an
injected clock, and then either writes `KELD-AK1` accepted and waits for the
candidate's end of file before it closes, or writes `KELD-AK1` rolled back once without
waiting; the candidate arms only on `KELD-AK1` accepted, read under its deadline. No
host component composes the exchange yet (KEL-53 §6 S6c), and the bootstrap records and
purpose-`2` locator land with S11.

**macOS/Windows/Linux no-flag primary (KEL-96 T1a-T4):** the staged `keld-host` process
mints and authenticates one one-use platform bootstrap per Bun generation, then
gives the accepted stream to one logical private router with serialized writes.
Each active stream routes
both echo channel 1 and KEL-72 lifecycle channel 3; there is no lifecycle-side
listener or second HELLO within a generation. Initial `Ready` follows native
renderer navigation; a replacement generation receives `Ready` after its fresh
HELLO while the same native window remains live. The old endpoint/token/stream
is revoked before the platform owner accepts its successor.
Quit atomically quiesces dispatch and records accepted-shutdown attribution,
writes its correlated reply, closes the link, stops and reaps the supervised Bun
child, and only then wakes the platform UI loop to exit. macOS composes the
guardian/process-group owner; Windows consumes T8's `PrimaryRoleSupervisor` over the
current-user-DACL named pipe; the current Ubuntu/Debian x86_64 Linux profile consumes that supervisor through KEL-78's
strict process boundary and exposes only the exact authenticated Unix socket
inode at its original endpoint path.
The locator is consumed at successful authentication. `keld dev` now uses the
staged no-flag host on all three desktop OSes: the CLI owns no app-link endpoint, token, stream,
reader, writer, router, or Bun supervisor. Its separate stdin-v1 writer is only
a host-liveness lease; it never carries a frame, principal, path, digest, or
permission. Linux additionally stages the dedicated strict-role launcher and
retains no sandbox, namespace, or descendant-reaper authority in the CLI.

## 2. Wire protocol (control plane)

Little-endian framed binary, versioned at handshake:

```
frame  := header(16B) payload
header := magic:u16 'KI' | ver:u8 | kind:u8 | flags:u16 | channel:u16 | corr:u32 | len:u32
kind   := HELLO | CALL | REPLY | ERR | EVENT | STREAM_* | GRANT | PING
payload:= postcard-encoded schema type (structured) | raw bytes (flags.RAW)
```

- **ERR payload (v0):** a postcard `CallError { code: String, message: String }`
  (`crates/keld-ipc/src/call_error.rs`), written by `write_call_error` on the
  channel and correlation id of the `CALL` being answered. `code` is the
  registered `KELD-*` code owned by the crate that failed — `DenyReason::code()`
  for a guard denial, the broker's own code (`KELD-NATIVE-001` through
  `KELD-NATIVE-008` for the retained filesystem broker) for a post-allow,
  traversal, limit, interruption, effect, or snapshot failure — and `message`
  is that error's full `Display` text,
  which already contains the imperative fix sentence (07 §2).
  **Two narrowings are approved but not live** (`docs/specs/keld-auth.md` §3,
  AC13(c) and AC13(d)), and they touch different halves of this bullet.
  *`message`:* an `auth.token` denial carries a *constant* per code rather than
  `DenyReason`'s rendering, because that rendering interpolates the requested
  resource and the requested resource is exactly what the capability protects.
  The constant still leads with the code and still names the manifest key to
  edit. *`code` ownership:* on AC13(d)'s host-internal invariant path the guard
  **Allows** and there is no `DenyReason` at all, so the `keld-native` broker
  *synthesizes* a `KELD-GUARD002` reply — byte-identity with the granted-level
  denial is the point of that criterion. So the sentence above about `code`
  being owned by the crate that failed holds for every capability except that
  one path, and `crates/keld-ipc/AGENTS.md` carries the same rule: the PR that
  implements it must reconcile both in the same commit. Both renderings live in
  one function in the auth module, and if a second capability ever needs them
  they move here beside `From<&DenyReason>` rather than being copied. Peers match on
  `code` and do not parse it back out of `message`; every privileged channel
  uses this one payload rather than a per-channel `ERR` encoding (the binding
  rule lives in `crates/keld-ipc/AGENTS.md`). An `ERR` answers one call and
  leaves the session up — that is what distinguishes it from `IpcError`, which
  is a transport or session fault and tears the link down. Before KEL-102 this
  payload was one bare postcard `String` per broker, which forced peers to
  string-parse the code and had already drifted (one writer shipped a payload
  carrying no code at all). The two shapes are mutually undecodable — a bare
  `String` is self-terminating, so it leaves no second field, and a `CallError`
  always leaves trailing bytes a `String` decode rejects — so a mixed rollout
  fails deterministically rather than mis-reporting: `KELD-IPC-003` from
  `keld_ipc::codec::decode`, surfaced by `@keld/electron` as `KELD-IPC-005`
  ("not a CallError"). The generated hello scaffold embeds
  `packages/@keld/kipc/src/transport.ts` as `src/kipc-transport.ts` and concatenates
  the echo adapter (`crates/keld-cli/templates/hello/src/kipc.ts`) into
  `src/main.ts`. The boot compiler stages `src/kipc-transport.ts` when present.
  `@keld/electron` imports that same transport. Both run on the GH-527
  `WorkerLink` (#528 T3): lifecycle Events reach their listeners from the
  Worker's ordered ring, so a host `Ready` never fails stock echo. The stock
  scaffold consumes `LastWindowClosed` and sends a correlated `Quit` on this
  same link, which closes on its Reply; the Worker's reader leaves idle Event
  waits open but starts the five-second frame deadline at the first byte
  (KEL-185). The scaffold does not decode `ERR` payloads.
- **HELLO payload (v2):** exactly 32 bytes — the session token minted by the host
  (KEL-60). It is raw bytes, not postcard. Before token comparison, the receiver
  requires `kind=HELLO`, zero flags/channel/correlation, and declared payload
  length 32. A shape mismatch is `KELD-IPC-005`; `KELD-IPC-007` is reserved for
  an exactly shaped `HELLO` carrying a foreign token. A peer that declares 32
  bytes but closes or stalls before sending them fails as I/O (`KELD-IPC-001`)
  or deadline (`KELD-IPC-006`), not semantic shape or token identity. The client
  writes `HELLO` first. The server reads and verifies before writing its own
  `HELLO`, so a connector that does not already possess the token never learns
  it from the wire. This proves possession of the session token; it is not a
  principal id (peers still do not self-identify). KEL-75's
  reusable listener continues accepting after an invalid `HELLO` until its bounded
  deadline. Its platform `BootstrapListener` primitive is live and used by the host-owned
  echo server (`keld-core`) plus the T1b Unix and T8 Windows primary-generation
  coordinator. T1b/T8 add cancellable admission,
  generation-wide deadline handling, host-only redacted `KELD-IPC-007` rejection
  observation, and consumed-locator cleanup after bind. Multi-role dispatch, role
  grants and privileged Windows dispatch remain destination work. The Windows
  named-pipe/DACL bootstrap and its shipping consumers are live (KEL-101 T2-T4);
  T3 virtual ports remain a Unix library/test surface.
  Channel-table exchange remains later work.
- **Legacy/diagnostic v0 app link is one session, not one endpoint.** On successful authentication
  `BootstrapListener` unlinks the Unix socket path or closes the Windows listener immediately
  (`crates/keld-ipc/src/bootstrap.rs`), so the accepted stream stays live but the
  locator is gone. A successor of a supervised app child that dies after
  authenticating therefore cannot re-enter the session: its `connect` would fail
  at the OS (`ErrorKind::NotFound`, asserted by
  `authenticated_bind_unlinks_stale_locator`), not at the handshake. The session
  therefore provisions no crash successor once its one admission is used
  (GH-674): `HostOwnedHelloSession` gates the supervisor's successor boundary on
  the echo server's single accept, so a crash before authentication still
  restarts (KEL-70 AC1/AC3) and a crash after it ends supervision as
  `SupervisorOutcome::Stopped` with the crash in the ledger, so a host never
  reads that `Stopped` as a clean exit without `Supervisor::crash_ledger`. Two
  bounded cases still differ, and both fail the run. The echo worker records its
  admission only after `accept_authenticated` returns, so a client that dies
  between its HELLO reply and that record, while the worker is descheduled past
  the restart backoff (`backoff_delay` of the window's crash count: 20 ms for a
  first crash, longer after earlier pre-authentication crashes), gets one
  successor; that successor's failed connect
  becomes `ledger.last`, and the gate, closed by then, stops supervision at its
  crash. Closing this exactly needs kipc to publish admission before
  `write_hello`. The crash-loop breaker runs before the gate, so two crashes
  before authentication and one after it, inside the breaker window, end as
  `KELD-RUNTIME-002`: three crashes really happened. A crash after any echo REPLY
  is strictly after the record. Before GH-674 those successors were restarted, failed to
  connect, and tripped the crash-loop breaker whenever teardown came late.
  This retained hello-window path reports the death rather than pretending
  the app is alive: teardown reads the supervisor's `CrashLedger`, which
  records unrequested self-termination independently of exit status. The
  window-phase error is `KELD-CORE-033` quoting the nested
  `KELD-RUNTIME-*` cause (KEL-105/KEL-116 option (a), SURFACE). A completed
  windowless echo explicitly accepts status-zero self-termination after its reply;
  it does not change the ledger fact or weaken the window policy. The shipping
  no-flag primary uses fresh generations (§7); it does not change this
  retained diagnostic contract.
- **v0 session:** one `HELLO` per connection, then N `CALL`/`REPLY` pairs until
  stream EOF. `echo_call` is the one-shot helper (deadline + handshake + one
  CALL). Further CALLs on the same stream use `echo_invoke` and must not send a
  second `HELLO`. Correlation id `0` stays reserved for `HELLO`. After `HELLO`,
  a host-owned persistent echo reader uses the same reader-only short-poll rule
  as lifecycle: idle polls retry, the writer keeps its five-second deadline,
  and a started frame still must finish within that deadline. This is the session
  loop a persistent Bun child needs; it is not a 10k-call latency bench (KEL-30
  AC3 / KEL-39 remain parked).
- **v0 host lifecycle (KEL-72):** `LIFECYCLE_CHANNEL` is `ChannelId(3)`. The host
  sends `Event` frames: `Ready` (tag 0), `LastWindowClosed` (1), and on macOS for an
  installed original app `QuitRequested` (2), `ReopenRequested` (3) and
  `OpenFileRequested { path }` (4). Tags are only ever appended, but an older app-side
  SDK refuses a tag that it does not know and ends the link, so the Host and the SDK
  must come from the same release. The app process sends a
  `Call` `Quit` and the host replies, then the serve loop returns. The GH-531
  lifecycle payload also declares `Subscribe { channel }`, with `Subscribed`
  or a closed `SubscribeRefused` reason. The standalone lifecycle server
  refuses subscriptions; the private managed-window service owns Window
  subscription and ordered replay. Current renderer boot constructors do not
  install that service. Handshake
  still uses `APP_LINK_IO_DEADLINE` (5s `SO_RCVTIMEO`/`SO_SNDTIMEO`). After
  `HELLO`, cleanup is reader-only: `set_app_link_read_deadline` replaces the
  handshake recv timeout with a short poll — not `set_app_link_deadlines(None)`,
  which would also clear `SO_SNDTIMEO`. Writer `SO_SNDTIMEO` stays
  `APP_LINK_IO_DEADLINE`. The persistent reader retries idle timeouts
  (`read_frame_interruptible`) so a quiet `whenReady` wait is not
  `KELD-IPC-006` and so Drop can join — Win32 `TcpStream::shutdown` on a cloned
  handle does not wake a blocking local `read` (rust-lang/rust#121594). After
  the first byte of a frame, the remainder (header rest and payload) must
  finish within `APP_LINK_IO_DEADLINE` or the reader returns `KELD-IPC-006`.
  Non-blocking sockets are unsupported (`WouldBlock` is poll expiry). This is
  not a frame-layout change (protocol version stays 2). `@keld/electron` maps
  these onto `app.whenReady` / `app.quit` / `window-all-closed` — the wire names
  are host-lifecycle, not Electron-isms.
- **Codec**: postcard (serde, compact, no_std-friendly) for structured payloads —
  expected to be materially cheaper than JSON for typical shapes (no committed Keld
  measurement yet; the kipc bench lane owns that number). A JSON fallback codec is
  planned for `--inspect-ipc` debugging (human dump) — none is live today — and would
  never sit on the hot path.
- **Correlation ids** associate requests with replies. The current TypeScript path
  allocates per-call Promise, timer and pending-map state. Allocation-free operation
  remains a target that requires separate evidence. Channels are
  u16 handles whose ids come from the static `keld-ipc` channel table (§4; live since
  X05-T4, #597), so string names never travel per-call. Resolving ids from schema
  names at handshake is destination work (§4).
- **Receiver semantics (KEL-133, live):** one `keld-ipc` validator owns which
  kind/flags/channel/correlation/declared-length combination each session state
  admits. The host selects a static `ReceivePolicy` (no frame chooses its
  policy); reserved combinations — structured `CALL` with correlation `0`,
  `FLAG_RAW`, unknown flag bits, wrong channels, wrong `HELLO` shapes — fail
  `KELD-IPC-005` before payload allocation, with `KELD-IPC-007` reserved for an
  exactly shaped foreign token. Every live Rust receiver, `@keld/electron`, and
  the hello scaffold consume the same rules; Rust and Bun replay one canonical
  hostile-vector corpus (`crates/keld-ipc/tests/fixtures/receiver-semantics-v0.tsv`,
  one owner, one digest).
- **Cancellation (destination):** a future cancellation protocol carries the
  correlation id and defines handler observation through JS and Rust cancellation
  interfaces. The current WorkerLink deadline settles the caller and posts a local
  `abandon`; it does not withdraw a queued CALL or prove remote cancellation.
  Retained payloads, pending records and side effects keep their existing owners.
  A live remote cancellation protocol requires coordinated receiver and wire review.
- **Backpressure (destination):** per-channel credit windows granted in `GRANT`
  frames (SPSC credit counting); senders suspend (JS: promise; Rust:
  state-machine pause) at zero credit. The design goal is no unbounded queues
  anywhere. Credit windows bound admitted credit-accounted units per channel;
  producer queues, handler queues, bytes per unit/window, and scheduling/fairness
  require separate bounds and qualification under load.
  **v0:** `FrameKind::Grant` exists in the
  wire schema but has no live sender/receiver; bounded inline `CALL`/`REPLY`
  and the current drain-driven writer are the v0 backpressure surface; the
  readiness-driven reader remains destination work (see §7). GH-527 (approved spec) gives
  `GRANT` its first payload: optional credit that the role's transport Worker sends to
  the host, which bounds the host's `EVENT`s to that role by the Worker's free ring
  space. It ships only behind a protocol-version bump.

### Aggregate resource contract (proposed GH623 amendment)

This section defines the target contract. It is not a claim of current implementation.
The existing GH623 specification owns local outbound capacity and refusal approval.
Host queues, schema limits, receive profiles and reader retirement retain their existing
subsystem owners. The [dated proposal evidence](../engineering/gh623-proposal-evidence/README.md)
links each finding to that owner.

- One authoritative ledger bounds each role generation's retained outbound bytes
  and operation records before the first framework retention, including encoding,
  readiness waits, message posting, Worker-local output and serialized writes.
- Admission counts backing storage and temporary copy overlap. Zero-length work
  still consumes a record. Failed admission creates no pending transport waiter.
- Accepted frames keep the existing single FIFO. Capacity exhaustion never silently
  drops accepted EVENTs or automatically retries unanswered CALLs.
- Caller settlement does not release another owner's payload, pending correlation,
  handler or tombstone. Release follows actual retirement, exactly once.
- Worker-owned credit release cannot depend on a callback to a parked main thread.
  Permanent tombstone saturation has a bounded terminal path without a new call.
- Handler invocation reserves both concurrency and maximum answer storage before
  application effects. Control and answer reserves cannot admit ordinary data.
- Host UI commands remain charged through forwarding until physical consumption.
  Native facts have a separate bound before filtering. A local queue bound cannot
  be presented as a bound on the full pipeline.
- Absolute queue, write, call, retirement and close budgets are distinct. A successful
  short write or renewed polling timeout cannot renew the operation's original clock.
- Schema owners bound decoded elements and storage before allocation. Receive capacity
  must fit the largest supported encoded response, including its envelope.
- A generation's late callback cannot release successor credit. Physical cleanup is
  observed separately from a terminal state or termination request.
- Fixed buffers, decoded objects, application retention, runtime and OS memory remain
  separate terms. Logical transport accounting alone does not establish total RSS.

## 3. Bulk plane (measured copies, optional shared memory)

- **app-link[i]**: a pair of SPSC shared-memory ring buffers (one per direction) MAY be created by
  the host, passed to Bun at spawn (memfd/`shm_open`/named section + fd/handle
  inheritance). JS reads/writes via `ArrayBuffer` views over the mapping (Bun `mmap` /
  N-API external buffers — bun:ffi remains experimental, so the stable binding path is a
  tiny N-API glue shipped with `@keld/api`). Control frame carries {ring offset, len,
  generation}; payload bytes are never re-serialized after mapping. Inline `RAW` frames
  over the socket remain the mandatory baseline. A role receives a mapping only after
  its own end-to-end benchmark and hostile handle-inheritance proof justify it; one role
  cannot map another role's ring. The P13 new-run did not justify a shared-memory
  baseline: at 16 MiB memfd was near UDS and at 1 MiB explicit-copy memfd was slower.
- **wv-link**: engines don't expose shm to page JS reliably (SAB needs COOP/COEP and
  still doesn't cross to native). Bulk therefore rides the custom scheme: `keld://c/{channel}`
  request/response with streaming bodies (WKURLSchemeHandler / WebView2
  WebResourceRequested / WebKitGTK 2.40+ streams). Engine callbacks keep their
  platform-defined thread affinity; adapters defer expensive work where supported and
  must not block the UI/event loop while producing counted buffers. Keld keeps
  `postMessage` control-only. On WebView2, content-side `postMessage` accepts values
  supported by JSON conversion and the host exposes JSON/string views; it is not a
  generic binary-transfer lane.
- Renderer→app-role file-ish transfers (the Electron `send(bigBuffer)` pattern) are
  routed through the host with bounded credit. A platform adapter MAY forward into that
  role's ring, but the actual engine path reports its copies; choosing a binary codec
  does not itself make a transfer zero-copy.

## 4. Schema-first contracts

The destination general contract model is TypeScript-native (no new IDL to learn) and
compiled to both sides. KEL-98 implements one bounded bootstrap exception: cold
maintainer tooling derives the checked-in TypeScript `EchoRequest` / `EchoResponse`
payload declarations from the already-shipped Rust structs, and the hello adapter
consumes them through type-only imports. The hand-written TypeScript payload mirror is
gone; the independently implemented postcard codec and shared golden-vector validation
remain the runtime wire oracle. This echo-only bootstrap does not make Rust the general
schema language, ship `@keld/schema` or live `keld gen`, or replace runtime validation.

**Channel table: live slice and destination
([GH-508 spec](../specs/gh508-kipc-channel-table.md), approved).** The live slice is one
static, append-only table owned by `keld-ipc` (name, `u16` id, receive-policy class,
guard reference); id `0` stays reserved for `HELLO`, and ids are never renumbered or
reused. TypeScript constants are generated from it by the KEL-98 generator. It is live
since X05-T4 (#597): `keld_ipc::channel_table` holds echo = 1, fs = 2, lifecycle = 3,
the KEL-89 auth allocation = 4, the GH-531 window allocation = 5, guarded native
dialogs = 6 (`system.dialog`), renderer control for the Electron-compatible page link
= 7 (every delivery needs its exact per-window channel grant), and the guarded native
application menu = 8 (`system.menu`);
every production id derives from it, the TypeScript ids are a generated, drift-checked
region of `transport.ts`. Window uses the existing structured Call/Reply/Event
frame shape; its allocation and payload declarations do not change the frame or
ordinary `HELLO` version. The managed registry and bounded macOS Host-backed
`BrowserWindow` subset landed in [PR #1181](https://github.com/gyldlab/keld/pull/1181);
[PR #1285](https://github.com/gyldlab/keld/pull/1285) corrected facade boot-mode provenance.
These scoped landings are not full Electron, cross-platform native, Quit,
physical Retina or product acceptance. Handshake-time name resolution and
full `keld gen` emission remain destination work that needs a `HELLO` change, a protocol
bump and wire review.

The destination authoring shape remains:

```ts
// app/contracts/notes.k.ts
import { channel, stream, z } from "@keld/schema";

export const notes = {
  save:   channel({ input: z.object({ id: z.string().max(64), body: z.string() }),
                    output: z.object({ bytes: z.number() }) }),
  export: stream({ input: z.object({ id: z.string() }), chunk: z.instanceof(Uint8Array) }),
};
```

`keld gen` emits: TS client/server stubs (typed `notes.save(...)` promise API — the
`bindings.x()` ergonomics Deno proved, but typed), Rust `serde` types + handler traits
for native plugins, a channel table for the handshake, and — critically — **the
permission stubs**: every channel declares required capabilities, so the manifest
generator and the guard enforce the same source of truth.

Validation runs where trust changes: host validates schema + capability on every frame
from webviews; app-link frames validate schema in debug, length/window checks always
(the app process is semi-trusted: it's the developer's own code, but treating it as
compromised keeps the host's threat model uniform).

## 5. Electron-compat mapping (why this design carries the shim)

- `ipcRenderer.send/on` ⇄ EVENT frames on a compat channel namespace (`el:*`).
- `ipcRenderer.invoke`/`ipcMain.handle` ⇄ CALL/REPLY with structured-clone-compatible
  codec: a `postcard`-encoded SCV (structured-clone value) sum type covering Electron's
  value domain (incl. Buffer/TypedArray → bulk lane refs, Date, Map/Set, Error).
- `webContents.send` ⇄ host-routed EVENT to a specific webview principal.
- `MessagePort`s ⇄ host-owned virtual-port pairs with dedicated bounded channel routes
  and credit windows. A port capability binds to one authenticated role or webview
  generation; transfer is one-shot, receiver-bound and host-authorized. Browser and Bun
  endpoints never connect directly. Exact Electron `start`, queued-message, close-event
  and transferable-validation behavior is a pinned-oracle conformance requirement.
- `utilityProcess.fork` ⇄ an `@keld/electron` request for a host-declared app-bound or
  window-bound Bun role, not an arbitrary child-process escape hatch. Its PID is
  diagnostic only and never authorizes, identifies, reaps or routes a Keld role.
- Semantics preserved: ordering per channel, `event.sender`/`senderFrame` identity
  (host mints principal ids), sync `sendSync` supported but rate-limited + dev-warned
  (it's a blocking CALL with a deadline; Electron apps abuse it, so it must exist).

## 6. Hot-path implementation rules (Bun-rewrite discipline)

The state-machine and allocation-free rules below are destination constraints.
Current TypeScript writes allocate frame storage and use Promise serialization.
Rust decoding can allocate for owned strings and vectors. The allocating encoder
creates output storage; `encode_into` uses caller-owned storage.
A bounded-memory or performance claim needs measurements of the actual path.

- Reader/writer are explicit state machines (`Idle → Header → Payload → Dispatch`)
  driven by readiness events; zero allocations steady-state (pooled frame buffers,
  arena for decode); no Tokio, no async fn in the frame path.
- Per-link single-producer queues into the main thread's wakeup primitive for UI-bound
  messages; everything else completes on I/O threads.
- Frame header parse is branch-lean; struct layouts audited (`#[repr]`, size asserts in
  tests — the Bun port's "56-byte Path" lesson).
- **Benchmark targets:** small-call RTT, 64 KiB/1 MiB/16 MiB inline bulk (a
  shared-memory lane, once one exists, is measured as its own lane), 1M-msg soak with
  backpressure, restart-storm. Budgets: RTT p99 ≤ 100 µs; bulk ≥ 1 GB/s only when a shm
  lane is enabled (architecture 01 §5); zero drops. See the
  [budget scoreboard](../engineering/budget-scoreboard.md) for the KEL-99
  Windows RTT diagnostic, not a qualification of these targets.

## 7. Failure & lifecycle semantics

- **App-role crash today:** KEL-70 covers child restart. The KEL-96 no-flag
  primary can recover from a qualifying Bun crash by authenticating a fresh
  generation in the same window (see `crates/keld-host/tests/no_flag/`:
  [macOS](../../crates/keld-host/tests/no_flag/macos/recovery.rs),
  [Windows](../../crates/keld-host/tests/no_flag/windows/recovery.rs) and
  [Linux](../../crates/keld-host/tests/no_flag/linux/recovery.rs)).
- **App-role crash target:** the host parks only that role's channels, buffers
  nothing (credit hits zero), emits a role-qualified `runtime-crashed` event
  and restarts per policy. Its in-flight calls reject with a registered
  role-qualified `KELD-*` error; other principals continue.
  Under GH-527 (approved spec), the death of a role's transport Worker is that role's link
  loss and follows this path. A parked caller wakes with `KELD-IPC-025`, not at its
  call deadline; if the link had already ended with another code, the first recorded
  code stands.
- Window close: the destination host revokes that window generation and virtual-port
  routes, then drains only roles declared `window-bound` to it. App-bound roles remain
  live until the host application session stops.
- Webview navigation: principal generation rotates; pending replies to the old principal
  drop; guard re-evaluates capabilities using origin/resource policy context.
- Every individual I/O wait on either peer carries a deadline, and every live
  production receiver reads through the shared KEL-133 validated path, which
  carries one frame-wide stall clock: the first byte of a frame starts it and
  partial reads cannot renew it, so a byte-trickling peer expires with
  `KELD-IPC-006` instead of holding the session open (the gap research 115
  recorded is closed; the legacy `read_frame` helper stays per-receive-bounded
  for raw test fixtures only). Exactness is per reader: the pollable
  interruptible reader observes an absolute deadline within one
  `APP_LINK_READER_POLL`; the plain validated reader cannot shrink the socket
  timeout, so its bound is the stall limit plus one `SO_RCVTIMEO`. Bootstrap admission additionally carries the
  host-minted generation deadline across accept, bad-peer reaccept, and every
  handshake read — byte drip cannot renew it, and it is enforced at connect
  wait, per-peer window, and post-authentication check independently.
  v0 app-link
  applies `APP_LINK_IO_DEADLINE` (5s `SO_RCVTIMEO`/`SO_SNDTIMEO`) during
  authentication and on writes; expiry is `KELD-IPC-006`. That is an OS socket
  timeout, not an async timer. **Persistent-session exception (KEL-30/KEL-72):**
  after a successful echo or lifecycle `HELLO`, cleanup is
  `set_app_link_read_deadline` with a short poll (reader-only). Writer
  `SO_SNDTIMEO` stays `APP_LINK_IO_DEADLINE`. Idle timeouts retry so a quiet
  persistent child or `whenReady` wait is not `KELD-IPC-006` and so Drop can join (Win32
  clone-shutdown does not wake a local blocking `read`; rust-lang/rust#121594).
  A started frame that stalls still expires at `APP_LINK_IO_DEADLINE`
  (`KELD-IPC-006`); per-`recv` `SO_RCVTIMEO` is not that overall deadline.
  Non-blocking sockets are unsupported. `read_frame` still cannot retry after
  Timeout. The readiness-driven reader (and credit windows) remain later work.
