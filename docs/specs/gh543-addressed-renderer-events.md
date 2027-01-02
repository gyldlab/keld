# Spec: addressed host-to-renderer named events

- Status: draft
- Tracker: GH-543
- Owner: Monish Khandelwal (approval pending)
- Updated: 2027-01-02
- Pin: 46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef

Linear: GH-543 (#517)

## 1. Goal & non-goals

Deliver an admitted named event to its captured native document through the existing renderer bridge.
Expose frozen `window.keld.on` registration and preserve issue order, bounded retention and no-listener drop.
Every acceptance criterion is future work. This draft grants no implementation, native qualification or merge authority.

Non-goals: Electron facade registration, invoke/handle, sendSync, subframes, larger payloads, multiple pending invokes,
new transport or registry, priority queues, replay, global order across windows, and Electron conformance claims without an oracle.

## 2. Spec refs

- [GH543](https://github.com/gyldlab/keld/issues/543) and its [route/lifetime clarification](https://github.com/gyldlab/keld/issues/543#issuecomment-6371796168) own this delivery slice.
- [Architecture 02](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/architecture/02-ipc.md) §§1,2,5,7 govern carriage, identity and retirement.
- [Architecture 03](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/architecture/03-security.md) governs host authorization.
- [Architecture 04](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/architecture/04-electron-compat.md) §4 governs qualified evidence.
- [Native envelope](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-wv/src/wv_link.rs) carries Bind, Send, Consumed and numeric Invoke. Invoke payloads stay capped at 4096 bytes, named Send at 8 MiB.
- [macOS bridge](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-wv/src/wkwebview/macos_bridge.rs) owns pending native work. Its `window.keld` facade exposes only invoke.
- [Original preload runtime](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/packages/@keld/electron/src/preload-runtime.ts) already receives addressed events for `ipcRenderer.on`.
- [GH-545](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/specs/gh545-document-sized-messages.md) (implementing) owns the shipped value limit and queues.
- [GH540 contract](https://github.com/gyldlab/keld/blob/16b00a2e388449c4525a30913937bc2f6e11c472/docs/specs/gh540-compat-ipc.md) §§4.3-4.10 is a draft revision that did not land. Main's `compat_control.rs` is the shipped carrier.
- [GH542 binding](https://github.com/gyldlab/keld/blob/c889a0f054b89de9b838a1a3451238cf638f86e2/docs/specs/gh542-native-document-dual-world-binding.md) owns the document identity mint.
- [GH467 facade](https://github.com/gyldlab/keld/blob/b8b15392cce51fbf848f5a47841250100df7535f/docs/specs/gh467-contextbridge-ipcrenderer.md) consumes delivery without owning its native lifetime.
- [Electron ipcRenderer](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/ipc-renderer.md) is the v44.4.5 external API reference, not a Keld-native observation.

Verified baseline (FACT): `webContents.send` and `event.reply` already reach original-app `ipcRenderer` listeners, and an event
without a listener ends as `no-listener`. The frozen `window.keld.on` floor does not exist.
GH541/GH552 own grants, GH544 the value codec, GH449 shared Subscribe, GH623 aggregate outbound admission,
and GH1095/GH1096 settlement. This spec consumes their approved contracts and introduces no architecture amendment itself.
Reusing the envelope for `window.keld.on` remains gated on the owning KEL-142 amendment.

## 3. Acceptance criteria

### AC-1: Ordered delivery uses the real endpoint

- **Given:** an admitted subscribed document and a listener
- **When:** N distinguishable events are sent under available credits
- **Then:** The callback observes each payload exactly once in admitted cross-topic issue order. Count and
  independent sequence markers must agree; a fabricated host receipt cannot satisfy the page witness. N includes
  sequential reuse after physical release, not an unsupported burst above the one-record profile.
- **Negative control:**
  - **Single fault:** Reverse two admitted event deliveries.
  - **At-risk precondition:** Two or more events are admitted for one listener.
  - **Expected RED:** The page count or sequence differs from the sender manifest.

### AC-2: Original and current routes remain different

- **Given:** a delivery captured for document A
- **When:** B and later C commit before it runs
- **Then:** Capture A for DeliverToOriginalDocument, commit B, then attempt A's queued delivery. A's event reaches
  neither B nor a recreated window. A current-window send started after B captures B once. A later commit C cannot
  retarget that queued delivery. Host and native callback identities must agree.
- **Negative control:**
  - **Single fault:** Retarget stale original delivery to current.
  - **At-risk precondition:** A native commit of B happens while the delivery is queued.
  - **Expected RED:** A document other than the captured one receives the event.

### AC-3: Same-document changes preserve admission

- **Given:** an addressed event and an admitted document
- **When:** a same-document hash change is confirmed
- **Then:** After a native-confirmed same-document hash change, an already addressed event reaches its listener.
  Cross-document retirement revokes the old route. Cancelled navigation does not become a speculative commit. The
  test obtains these classifications from the GH542 owner, not from an arbitrary page URL assertion.
- **Negative control:**
  - **Single fault:** Rotate generation on every hash change.
  - **At-risk precondition:** GH542 classifies the change as same-document.
  - **Expected RED:** The admitted event does not reach its listener.

### AC-4: No listener means no retained application event

- **Given:** a document with no listener for the topic
- **When:** an event arrives and a listener registers later
- **Then:** An event with no listener is discarded with the canonical NoListener disposition. Registering a
  listener later reveals no history. The empty callback path still releases its framework retention. The Keld
  behavior test may pass while the uncited Electron no-listener cell remains unknown.
- **Negative control:**
  - **Single fault:** Buffer unhandled event for later replay.
  - **At-risk precondition:** The event arrives before registration.
  - **Expected RED:** The late listener receives a callback.

### AC-5: Capacity refusal preserves a healthy route

- **Given:** one admitted DATA operation held at a native-completion barrier
- **When:** another is attempted beyond the approved profile
- **Then:** Hold one admitted DATA operation at a native-completion barrier and attempt another beyond the approved
  profile. The internal sender receives the approved typed refusal; no allocation or scheduling exceeds any owner
  quota. After genuine release, another valid event arrives. Public webContents.send/event.reply retain their
  separate void contract.
- **Negative control:**
  - **Single fault:** Omit pre-enqueue credit check.
  - **At-risk precondition:** The barrier is held when the second send starts.
  - **Expected RED:** The owner high-water exceeds the quota or no refusal appears.

### AC-6: Consumption cannot refund native retention early

- **Given:** a page that has reported consumed
- **When:** native evaluation is still active
- **Then:** Let the page report consumed while native evaluation remains active. Normal Deliver settlement waits
  for both endpoint disposition and independent native release. Retirement may settle correlation first, but
  charges remain until owner-proved quiescence. A delayed completion releases only its own charge and never
  produces a second terminal response.
- **Negative control:**
  - **Single fault:** Refund on page receipt alone.
  - **At-risk precondition:** The native barrier is still held.
  - **Expected RED:** Charged bytes drop before native release.

### AC-7: Control progress survives full DATA

- **Given:** DATA capacity that is full
- **When:** consumed, retirement or readiness control arrives
- **Then:** With DATA full, consumed/retirement/readiness use reserved CONTROL capacity through the same
  FIFO owner. Malformed, duplicate, wrong-direction, stale or future receipts release no unowned charge. Control
  exhaustion closes admission and retires through the canonical owner; no silent live continuation is allowed.
- **Negative control:**
  - **Single fault:** Let DATA consume CONTROL reservation.
  - **At-risk precondition:** DATA is full when the control record arrives.
  - **Expected RED:** The control record cannot progress or releases an unowned charge.

### AC-8: Listener registration and cleanup are document local

- **Given:** registrations in one document
- **When:** the page disposes, navigates or is retired
- **Then:** The frozen facade rejects invalid channels/callbacks before registration. A disposer removes only its
  own registration and is idempotent; duplicate callback registrations remain distinct. Navigation, destroy and
  role retirement release framework subscriptions through their existing owner. Late callbacks from a retired
  document cannot register, mutate or consume capacity in its successor.
- **Negative control:**
  - **Single fault:** Share a listener entry with successor.
  - **At-risk precondition:** A successor document registers on the same channel.
  - **Expected RED:** A retired callback or entry affects the successor.

### AC-9: Real native and evidence gates stay separate

- **Given:** a macOS fixture and other-platform cells
- **When:** delivery evidence is published
- **Then:** A macOS fixture proves actual original/current delivery, native navigation and completion barriers.
  Mock tests alone cannot qualify native callback ordering. Linux and Windows remain unknown until equivalent lane
  evidence exists. Only the covered delivery cells change; no-listener oracle and full product workflow scores stay
  with their owners.
- **Negative control:**
  - **Single fault:** Substitute a mock-only receipt.
  - **At-risk precondition:** Only a mock receipt exists for a cell.
  - **Expected RED:** The evidence audit finds no native artifact for the claimed cell.

## 4. Design

The host already owns routing and the native queue already owns evaluation lifetime. Reuse both.
Adding a page listener table solves endpoint registration; it does not authorize a second link or a second credit ledger.
The application-value codec stays opaque to Rust. No page-provided webview, generation or release quantity is trusted.

Proposed floor API, subject to the public API gate:

```ts
type RendererEventListener = (payload: ReadonlyArray<number>) => void;
type DisposeRendererListener = () => void;
interface RendererEventFloor {
  on(channel: string, listener: RendererEventListener): DisposeRendererListener;
}
```

The array contains codec bytes, not decoded Electron arguments. Its transport representation and copy ownership must
match GH540/GH544; the approval record must settle this API shape before implementation. The frozen facade retains invoke.
The Electron facade owns its own EventEmitter-facing argument reconstruction and exception behavior.

The canonical compat entry carries only DeliverToOriginalDocument. For a current-window send, Bun resolves the document once
before it sends (`packages/@keld/api/src/link.ts:545`). No route substitutes a successor. Both retain host-authenticated
role/document state.
GH542 supplies the checked non-reusing identity; do not cast the current wrapping u64 navigation counter to u32.

Delivery phases are reserve, capture, queue, final identity check, endpoint dispatch/discard, native completion and terminal release.
Page receipt and native completion are independent facts. A callback Promise is not awaited as a transport receipt.
Listener failure executes the release path without deciding the Electron facade's exception-observation policy.

Reuse the shipped compat limits and queues (GH-545 §4): an 8 MiB value, one document beside the ring, and a refusal past 4,096
deliveries or four largest documents. The earlier GH540 4,096-byte profile is superseded. Whether this floor needs a smaller
payload cap is open. No fresh allowance appears on navigation or role restart.
GH623 must bound the canonical total queues across producers before this feature is enabled.

Native enqueue and completion both revalidate role/document identity. A same-document change retains the existing admitted identity.
Retirement closes producers before drain; successor readiness requires old queue, active work and framework continuations to quiesce.
A timeout abandons correlation, not remote execution or retained native bytes. There is no automatic replay.

Capabilities: no new manifest permission. Renderer-originated setup/control cannot expand exact el:channel grants.
Host delivery uses the existing authenticated route and approved subscription; a public topic name is never routing authority.
Wire: reuse the shipped private v2 envelope and compat-control channel; add no second format.

Migration unit: the native envelope, queue owner, core Deliver integration, page registration and corresponding facade adapter move together.
Permanent Electron compatibility APIs remain. No temporary forwarding transport is introduced.
macOS is the first native witness; other engines reuse semantics only after their own lifetime bindings qualify.

## 5. Boundaries

Implement in the existing keld-wv envelope/macOS bridge, keld-core compat delivery and canonical @keld/kipc/native queue owners.
Keep @keld/electron integration with GH467/GH465. Place conformance fixtures with keld-compat's existing evidence owner.
Do not touch shared policy, frozen evidence baselines, grants syntax, channel allocation, payload limits or another platform's claimed proof.
This draft PR edits only this specification.

## 6. Tasks

### T-1: Land one addressed native event end to end

- **Blocked by:** none

After predecessor approvals, connect canonical Deliver to the existing envelope and frozen page registration.
Prove AC-1/AC-2 with distinct page markers and original/current route fixtures. Keep the sequential profile.

### T-2: Close listener and navigation lifetimes

- **Blocked by:** T-1

Integrate the GH542 identity/retirement facts with listener/disposer cleanup, same-document preservation and no-listener drop.
Prove AC-3/AC-4/AC-8 with actual callback barriers and stale continuations.

### T-3: Prove bounded retirement and control progress

- **Blocked by:** T-1

Connect independent consumed/native completion to existing retention accounting.
Exercise full DATA, CONTROL exhaustion and ambiguous retirement for AC-5/AC-6/AC-7; preserve public void facade behavior.

### T-4: Qualify the macOS delivery slice

- **Blocked by:** T-2, T-3

Run real native end-to-end fixtures against the pinned facade and publish immutable evidence for AC-9.
Update only owned covered cells through the existing evidence process; retain unqualified engines and oracle cells explicitly.

## 7. Test plan & evidence

| Criteria | Independent witness | Single mutation that must fail |
| --- | --- | --- |
| AC-1 | Page payload count and sequence versus sender manifest | Reverse two admitted event deliveries |
| AC-2 | Unique old/new document markers and native commit barrier | Retarget stale original delivery to current |
| AC-3 | Native same-document/commit classification plus callback | Rotate generation on every hash change |
| AC-4 | Late listener receives zero callbacks | Buffer unhandled event for later replay |
| AC-5 | Queue high-water census and successful post-release event | Omit pre-enqueue credit check |
| AC-6 | Held native barrier and charged bytes after consumed | Refund on page receipt alone |
| AC-7 | DATA-full release/retirement completion and unchanged ownership | Let DATA consume CONTROL reservation |
| AC-8 | Registration identity and retired callback counters | Share a listener entry with successor |
| AC-9 | Native artifact/platform/version and exact cell provenance | Substitute a mock-only receipt |

Use explicit test-controlled barriers, not sleeps or assumed callback names. A mutation must reach its intended live path;
an unrelated permission or subscription refusal is not a valid negative-control result. No tests or native runs were executed for this draft.

## 8. Review gates triggered

Public API, wire protocol, security/permission composition and native lifecycle review.
Require GH542, GH541/GH552, GH623 and facade-owner review of the exact integration diff.
No dependency addition or unsafe code is proposed here; an implementation introducing either triggers its own gate.

## 9. Perf impact

Queue retention, bridge copies, callback dispatch and wakeups may affect architecture 01 §5 budgets.
Record per-hop high-water bytes/records including retired generations and conversion overlap, plus payload-size workload.
No latency, throughput, memory improvement or native heap ceiling is claimed by this document.

## 10. Open questions, blockers & unknowns

- GH543/GH467 API owners: approve the byte-array callback and disposer signature, listener limits and exception observation.
- KEL-142 owners: approve how `window.keld.on` reuses the shipped v2 envelope, and decide its payload cap.
- GH542/GH623 owners: provide approved identity, aggregate admission and quiescence implementations.
- Native operator: provide actual macOS same-document and consumed-versus-completion evidence; other platforms remain unqualified.
- Evidence owner: keep the Electron no-listener cell unknown until a qualified independent oracle exists.
