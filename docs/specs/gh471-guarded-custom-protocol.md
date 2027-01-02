# Spec: Host-owned custom schemes and guarded Bun response production

- Status: draft
- Tracker: GH-471
- Owner: Monish Khandelwal (@0monish, exact approval pending)
- Updated: 2027-01-02
- Pin: 46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef

## 1. Goal & non-goals

Define `protocol.handle` for the default Session as one guarded route.
The route goes from a current native document to its authenticated Bun producer and back.
Host construction fixes scheme names.
The existing resource adapter owns native request admission, response delivery and retirement.
This draft approves no implementation.

Non-goals:

- General protocol work stays next-milestone work. It does not gate the narrow built-in resource scheme of GH-473.
- No file, http or https interception, hardening opt-out, service worker support or arbitrary partition.
- No new filesystem grant, Strict virtual Node-fs implementation or cross-platform support claim.

## 2. Spec refs

- [Owning issue GH-471](https://github.com/gyldlab/keld/issues/471). Tracker of record under #517.
- `docs/architecture/03-security.md` owns principals and enforcement.
- `docs/architecture/05-webview-and-native.md:206` marks the resource path as a destination contract.
- `docs/architecture/05-webview-and-native.md:28` sketches `register_scheme`. `crates/keld-wv/src/engine.rs:8` omits it from v0.
- [Resource adapter draft](https://github.com/gyldlab/keld/blob/8e8ec354f03e01b15a043d74a361e263967ef496/docs/specs/gh473-macos-resource-origin.md). It is not on main.
- [Fixed scheme reservation](https://github.com/gyldlab/keld/issues/471#issuecomment-6396933045).
- [Default Session draft](https://github.com/gyldlab/keld/blob/ffdbb828d36b40718f99d7b823830b924c120123/docs/specs/gh474-session-profile-clear.md). It is not on main.
- `docs/specs/kel130-retained-filesystem.md` owns the retained filesystem broker.
- [Electron protocol oracle](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/protocol.md).
- [Original Zettlr producer](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/util/custom-protocols.ts).

FACT: `@keld/electron` exports `session` and no `protocol` (`packages/@keld/electron/src/index.ts:147`).
FACT: `session.defaultSession.protocol` refuses today and names GH-476 (`packages/@keld/electron/src/session-unsupported.ts:74`).
This spec would move that member to GH-471.

FACT: macOS already has one private Host scheme, `keld-resource` (`crates/keld-core/src/app_session/original_webapp.rs:19`).
The GH-473 handler registers it on a selected `WKWebView` configuration (`crates/keld-wv/src/wkwebview/macos_resource_native.rs:463`).
It serves verified original files. It has no Bun producer and no app-selected name.

FACT: The Zettlr producer parses the URL and applies `decodeURIComponent` to the path.
It then calls `fs.access` and `fs.readFile`, and creates `Uint8Array`, `Blob` and `Response` values.
Its type table includes images, PDF, MP4 and WebM.
INFERRED: The producer can allocate before the adapter sees a response.
A transport limit therefore cannot bound Bun handler allocation.
Raw Bun `node:fs` bypasses the Host broker in explicit Legacy.
This facade does not give OS containment or guarded producer reads.

FACT: The Electron oracle says "All methods unless specified can only be used after the `ready` event".
It says `registerSchemesAsPrivileged` "can only be used before the `ready` event" and "can be called only once".
Retrieved 2027-01-02.

## 3. Acceptance criteria

These are future tests. Each negative control changes one named fault while a legitimate positive remains reachable.

### AC-1: Frozen scheme-name table

- **Given:** The trusted scheme-name table is frozen.
- **When:** App code calls `registerSchemesAsPrivileged` before Ready.
- **Then:** Only listed names with no privilege bits are accepted, at most once. Late, absent, duplicate or privileged declarations get a typed error that names the config patch. The table does not change.
- **Negative control:**
  - **Single fault:** Let the app check accept a new name or `bypassCSP`.
  - **At-risk precondition:** The call is before Ready and the table was frozen at engine construction.
  - **Expected RED:** Inspection of the native registration table or the return value shows the widened entry.

### AC-2: One registry per Session

- **Given:** The admitted default Session is Ready.
- **When:** `protocol.handle` registers `safe-file` and `Session.protocol` is then used.
- **Then:** Both facades address one producer registry. `isProtocolHandled` reflects actual registration. `unhandle` removes it for new requests. A nonempty partition or a protected built-in scheme refuses.
- **Negative control:**
  - **Single fault:** Create an independent registry for `Session.protocol`.
  - **At-risk precondition:** Registration happens through one facade and the read through the other.
  - **Expected RED:** The second facade does not see the registration.

### AC-3: Rejected paths never reach Bun

- **Given:** An approved resource scope with one allowed file and one reachable outside marker.
- **When:** Native ingress receives encoded slash or backslash traversal, a malformed escape or an out-of-scope path.
- **Then:** The adapter rejects before Bun producer entry and exposes no outside-file bytes. Dot-dot forms that reach the adapter reject in the same way.
- **Negative control:**
  - **Single fault:** Remove one traversal check, or move the only check after URL normalization.
  - **At-risk precondition:** The test input reaches the adapter with its encoded form intact (U-1).
  - **Expected RED:** The Bun handler observes the request or returns the outside marker.

### AC-4: Current document only

- **Given:** Two current native views and one retired document.
- **When:** Requests carry a foreign, fabricated or stale view or document correlation.
- **Then:** The Host rejects before producer dispatch or response delivery.
- **Negative control:**
  - **Single fault:** Trust a request-supplied view ID, or omit the final current-document check.
  - **At-risk precondition:** A held response belongs to a retired document.
  - **Expected RED:** The independent destination observer sees the retired response.

### AC-5: Exact size limit

- **Given:** An approved bounded response lane with the proposed 8 MiB maximum.
- **When:** A body has exactly the maximum, or one byte more.
- **Then:** The exact body arrives intact. The larger one ends with a named size refusal, never a successful truncation. An unavailable large-body transport refuses explicitly.
- **Negative control:**
  - **Single fault:** Truncate the larger body and report success.
  - **At-risk precondition:** The producer returns one byte over the maximum.
  - **Expected RED:** Native delivered bytes and completion class differ from the independent fixture hash and refusal.

### AC-6: Held work stays charged

- **Given:** Concurrent requests across views and role turnover.
- **When:** Cancellation or local rejection occurs while native delivery is held.
- **Then:** Retained adapter records and bytes stay charged against the view and session totals until actual release. A stale completion cannot release another request.
- **Negative control:**
  - **Single fault:** Refund on caller rejection, or reset totals at role restart.
  - **At-risk precondition:** Native callbacks are held while more requests arrive.
  - **Expected RED:** An independent count of retained owners exceeds the charged total.

### AC-7: Original Zettlr resources

- **Given:** The original `safe-file` producer and a macOS Legacy workspace fixture.
- **When:** The recorded Zettlr resource call sites run.
- **Then:** Allowed images and PDFs have correct bytes, status and MIME type. Out-of-scope resources refuse visibly. No blanket filesystem grant is added.
- **Negative control:**
  - **Single fault:** Replace the producer with a constant `Response`, or remove Host resource admission.
  - **At-risk precondition:** The fixture has real allowed content and an outside marker.
  - **Expected RED:** Rendered content differs, or the outside marker loads.

### AC-8: Replacement and loss

- **Given:** An admitted request.
- **When:** `unhandle`, handler replacement or Bun loss occurs before the old producer responds.
- **Then:** That response cannot reach a successor registration or a new document. The native request ends once. A new healthy request succeeds.
- **Negative control:**
  - **Single fault:** Key pending work only by scheme name.
  - **At-risk precondition:** A replacement producer registers while the old request is pending.
  - **Expected RED:** The old response satisfies the replacement producer's request.

### AC-9: Privilege cells need receipts

- **Given:** Each documented `CustomScheme` privilege on each engine.
- **When:** The compatibility table is recorded.
- **Then:** Each cell is supported by an exact native receipt, an explicit divergence or refusal, or UNKNOWN. Registration alone proves no storage, fetch, relative URL or service worker behavior.
- **Negative control:**
  - **Single fault:** Mark all privilege cells supported when scheme registration succeeds.
  - **At-risk precondition:** A native storage or fetch witness runs for a cell.
  - **Expected RED:** The witness fails the claimed cell.

### AC-10: Deferred surface refuses

- **Given:** This first tranche.
- **When:** App code uses a deprecated `register*` or `intercept*` method, an unsupported method or body stream, or Range.
- **Then:** Each refuses with the owning typed diagnostic and causes no new producer or native effect.
- **Negative control:**
  - **Single fault:** Map `interceptFileProtocol` onto the admitted scheme, or read an unsupported upload body before rejecting.
  - **At-risk precondition:** The admitted scheme has a registered producer.
  - **Expected RED:** The producer or native effect counter moves.

## 4. Design

### D-1: One table and one adapter

GH-471 owns the proposed static scheme-name configuration amendment.
Coordinate the fixed GH-473 reservation in that same table. Do not create two registries for native scheme names.
Native registration precedes WebView construction.
The table carries names, not permissions. No app call changes it at runtime.
Reserve engine and Host-owned names, including `keld-resource`, so a Bun handler cannot replace them.
`keld migrate` lifts scheme names into this table.

### D-2: Default Session facade

Reuse the exported Session of GH-553. GH-474 owns its future profile identity.
Global `protocol` and `defaultSession.protocol` share one producer registry. Other partitions remain refused.
Apply the before-Ready rule only to `registerSchemesAsPrivileged`. The `handle` family requires Ready.
Propose a typed refusal for a duplicate active handler.
The exact error and argument behavior need the GH-554 oracle before approval.
A null or invalid handler is not an implicit `unhandle`.
The deprecated `register*` and `intercept*` methods are not facaded in this tranche.

### D-3: Ingress, authority and producer reads

The resource adapter binds the native requesting view, document and scheme entry before it parses or copies request data.
Reuse its qualified pre-conversion gate. The public Wry callback alone does not bound earlier work.
Accept GET without an upload body in the first tranche. Reject other methods and streams before reading them.
Keep the raw URL evidence that reaches the adapter, so encoded traversal is rejected before further decoding.
Reuse the guard parser and matcher and the retained filesystem owner. Do not add a second path grammar.

### D-4: Scope limit in Legacy

Host resource admission and producer filesystem effects are separate facts.
The Zettlr producer uses raw `node:fs`. Explicit Legacy does not turn those calls into brokered reads.
A passed URL-scope test does not prove retained-object confinement and does not prevent arbitrary Bun reads.
The issue asks for host-enforced read scopes.
Before that claim, the filesystem and migration owners must qualify a producer path through their retained broker.
The other option is an approved, narrower resource-only claim.
Keep the original caller and report this blocker. Do not present a monkeypatch as OS containment.
Strict remains unavailable until its own filesystem facade exists.

### D-5: Bounded response

Use a bounded stream of owner-approved transport records, with a proposed 8 MiB ceiling per response.
Do not enlarge the 4096-byte compat-control frames (`crates/keld-ipc/src/compat_control.rs:21`).
Reuse the resource and transport owners' chunk and credit contracts. This draft allocates no parser or wire constant.
Large bodies are unavailable until that transport lane is approved and live.
Reject an oversize body with an explicit divergence. Never truncate to fit.
Range and media seeking remain refused until separately specified.
FACT: The GH-473 static adapter allows 32 MiB per asset (`crates/keld-wv/src/wkwebview/macos_resource_intake.rs:29`).

### D-6: Totals and completion ownership

Propose at most eight active producer requests per view lifetime and 32 per Host session.
Further admitted tasks wait and hold metadata only, under a task-slot ceiling that T-1 fixes.
Do not use eight as an admission limit.
FACT: The GH-473 owner records that WebKit starts every page request at once and never retries a refused one.
See `crates/keld-wv/src/wkwebview/macos_resource_intake.rs:30`.
Propose 16 MiB of total adapter-owned retained body backing across active requests.
Admission counts queues, copies and unquiesced retired work before the adapter makes its own copy.
The producer `Response` and whole-engine allocation stay outside this bound and are measured separately.
Shared bytes count once. Every additional owned copy is charged.
The implementation must prove backpressure and pre-copy enforcement at each boundary before it enables the lane.

### D-7: Failure and native lifetime

Use Host-minted request and registration incarnations tied to the authenticated role and native document.
Keep native handles on the UI owner.
`unhandle` stops new admission. Old work keeps its identity until completion or proven teardown.
A local cancel revokes delivery, not native completion.
If partial bytes were delivered, report a failed or incomplete transfer. Do not roll back or replay.
Keep bounded retirement state until the native task quiesces. Refuse excess work rather than forget it.

### D-8: Migration and platform evidence

Record the Zettlr path transformation as evidence.
Drive-letter slash stripping and macOS share-path rewriting do not become Host authority.
Record exact raw and mapped cases. The migration owner keeps the UNC and mounted-share policy.
macOS is the first proposed lane.
WebView2, WebKitGTK, custom-origin storage and each privilege need separate native receipts.
Existing error and schema owners allocate new categories and channels.

## 5. Boundaries

Future implementation spans the resource adapter, generated transport, protocol facade and migrate producer.
Each part needs its owner's approval.
Do not change GH-473 built-in resource behavior, other Session APIs, the frozen permission snapshot or wire constants.

## 6. Tasks

### T-1: Freeze contracts and oracles

- **Blocked by:** none
- Approve the static table, the reservation handoff, the task-slot ceiling and the transport contract.
- Resolve the resource-versus-producer authority question.
- Land the GH-554 protocol conformance cells before code, and publish the exact rejected inputs.

### T-2: One safe-file vertical path

- **Blocked by:** T-1, B-1, B-2, B-3, B-4
- Implement one default-Session `safe-file` path through the adapter, guard and Bun producer.
- Check exact bytes, status and MIME type, with traversal and foreign-identity controls.

### T-3: Lifetime and pressure

- **Blocked by:** T-2
- Add replacement, held completion, cancellation, generation turnover and pressure cases.
- Prove pre-copy admission and native retirement separately.

### T-4: Original application and engine cells

- **Blocked by:** T-3
- Run the Zettlr resource callers on macOS. Record out-of-workspace breakage and path transforms.
- Fill privilege, storage and engine cells only from their receipts.

## 7. Test plan & evidence

- AC-1, AC-2, AC-3 and AC-4 use facade, schema and real native-ingress tests.
- AC-5 and AC-6 use exact-size, credit and retained-owner controls.
- AC-7 uses original-app rendering and independent outside markers.
- AC-8 uses fenced registration and completion races.
- AC-9 and AC-10 use the per-engine and reference matrix.

Use actual binary bytes, not JSON length, as the transfer oracle.
A model test proves bookkeeping, not earlier Wry copies or native release.
Synchronize on callbacks and held barriers. Deadlines are kill switches only.
Count the producer's multiple body copies in the memory census.
No test in this spec has run.

## 8. Review gates triggered

Public API, permission model and wire protocol.
New native unsafe code needs its own gate. Configuration changes need their schema owner's review.
No dependency addition is proposed.

## 9. Perf impact

No speed or memory improvement is claimed.
Measure producer allocation, adapter retention, wire buffers, native consumption and rendered-resource latency separately.
The proposed caps need corpus pressure evidence and explicit approval. They bound no whole-process heap.

## 10. Open questions, blockers & unknowns

### B-1: Scheme table and reservation

- **Status:** open
- **Owner:** GH-471, GH-473 and configuration owners
- **Impact:** Blocks native registration of app scheme names.
- **Check:** Approve one static table and the narrow built-in reservation, without making general protocol support a first-proof dependency.

### B-2: Producer read authority

- **Status:** open
- **Owner:** Filesystem and migration owners
- **Impact:** Blocks the host-enforced read-scope acceptance of the issue.
- **Check:** Choose a brokered producer path or a narrower claim. An unmodified Legacy producer is not broker-contained.

### B-3: Response lane and limits

- **Status:** open
- **Owner:** Resource and transport owners
- **Impact:** Blocks response delivery.
- **Check:** Approve the chunk and credit contract, the 8 MiB body, the 8 and 32 active requests and the 16 MiB retention. Prove native pre-conversion admission.

### B-4: Reference and conformance cells

- **Status:** open
- **Owner:** GH-554 owner and the macOS operator
- **Impact:** Blocks implementation and every compatibility cell.
- **Check:** Pin duplicate and invalid-input behavior, the original resource inventory, and storage and privilege receipts. Windows and Linux remain unknown.

### U-1: Engine URL normalization

What the engine changes in a custom-scheme URL before the handler sees it is unmeasured.
The [WHATWG URL Standard](https://url.spec.whatwg.org/) (retrieved 2027-01-02) says:
"A double-dot URL path segment must be ".." or an ASCII case-insensitive match for ".%2e", "%2e.", or "%2e%2e"."
INFERRED: the engine can remove dot-dot forms before native ingress, so a dot-dot-only negative control may not turn RED.
Check: log the native request URL for each AC-3 input on each engine.
