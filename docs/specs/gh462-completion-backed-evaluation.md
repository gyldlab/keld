# Spec: Completion-backed page-world JavaScript evaluation

- Status: draft
- Tracker: GH-462
- Owner: @0monish (approval pending)
- Updated: 2027-01-01
- Pin: 3ed167eb6442569cc423755f486e311bee957074

## 1. Goal & non-goals

Make executeJavaScript resolve or reject from the actual macOS evaluation result using the one endpoint value codec (GH544), with bounded
pending state and navigation/lifetime fencing.

Non-goals: New value encoders, isolated-world public APIs, insertCSS and Windows/Linux completion parity are separate. The
page-world eval permission does not expose bridge or preload worlds.

## 2. Spec refs

- Owning issue: [GH-462](https://github.com/gyldlab/keld/issues/462).
- `docs/architecture/05-webview-and-native.md` governs native ownership and the engine boundary.
- `crates/keld-wv/AGENTS.md:14` requires owner review and a live backend for a `WebEngine` change.
- `docs/specs/kel143-macos-generation-filesystem-recovery.md` separates caller settlement from native quiescence.
- External: [Electron `executeJavaScript`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/web-contents.md), retrieved 2027-01-01: "or is rejected if the result of the code is a
  rejected promise." and "Code execution will be suspended until web page stop loading."

FACT: `WebEngine::eval` returns only admission (`crates/keld-wv/src/engine.rs:873`, `crates/keld-wv/src/wkwebview/mod.rs:1501`). The facade has no `executeJavaScript`.

FACT: the codec exists. It allows 8,388,608 bytes, depth 16 and 256 nodes
(`packages/@keld/kipc/src/endpoint-value-codec.ts:31`). It returns `KELD-COMPAT-100` to `KELD-COMPAT-102`
(`packages/@keld/kipc/src/endpoint-value-codec.ts:47`). A Proxy trap can still run during encoding.

FACT: the macOS bridge already takes WebKit evaluation completions for private-world work
(`crates/keld-wv/src/wkwebview/macos_bridge.rs:4546`). That path is not a public page-world result.

## 3. Acceptance criteria

Run alternative negative faults independently.

### AC-1: Distinct successful values

- **Given:** page-world scripts returning 2, strings, arrays, null and undefined
- **When:** completion arrives
- **Then:** the Promise resolves to the corresponding distinct decoded values.
- **Negative control:**
  - **Single fault:** Use plain JSON or fire-and-forget success; undefined/null or the result
    value must diverge.
  - **At-risk precondition:** Exercise the distinct null and undefined cells and a nonempty return
    value.
  - **Expected RED:** Decoded values are conflated or the successful value is absent.

### AC-2: Reject script errors

- **Given:** a script producing a rejected Promise
- **When:** the wrapper settles
- **Then:** executeJavaScript rejects with the approved name/message/optional-stack shape.
- **Negative control:**
  - **Single fault:** Resolve the error envelope as an ordinary successful value.
  - **At-risk precondition:** The observed result is a rejected Promise with the approved error
    envelope.
  - **Expected RED:** The caller obtains a fulfilled result or loses the required error shape.

### AC-3: Reject unsupported values

- **Given:** Map or another codec-forbidden result
- **When:** encoding runs
- **Then:** `KELD-COMPAT-100` rejects and no lossy plain-object
  conversion occurs.
- **Negative control:**
  - **Single fault:** Convert Map to {} and report success.
  - **At-risk precondition:** Use the shared codec observation for a result outside its admitted
    value set.
  - **Expected RED:** An unsupported result becomes a successful converted object.

### AC-4: Wait for the matching document

- **Given:** evaluation during an admitted pending full-document load
- **When:** the matching operation has not finished
- **Then:** evaluation waits for that operation's completed document. Failure or cancellation rejects without evaluating;
  an unrelated replacement rejects stale work, while a proven hash-only change does not.
- **Negative control:**
  - **Single fault:** Evaluate immediately while loading or compare only current URL text.
  - **At-risk precondition:** Observe a pending load and its documented same-document and
    cross-document cases separately.
  - **Expected RED:** Evaluation runs early or the result follows an unrelated document identity.

### AC-5: Enforce the reservation cap

- **Given:** the reservation caps of section 4.3
- **When:** queued or native-entered evaluations reach the limit
- **Then:** one more call rejects before allocating a queue record, native callback or closure.
  Locally settled but unquiesced native work still counts.
- **Negative control:**
  - **Single fault:** Check the cap only after native callback registration, or exclude locally
    rejected native work.
  - **At-risk precondition:** Observe the approved count at the exact limit before requesting
    another evaluation.
  - **Expected RED:** The additional call allocates a record or native callback, or an owned
    reservation is omitted.

### AC-6: Exact shared-codec ceilings

- **Given:** the codec byte, depth and node limits at their limit and one above it
- **When:** decoding runs
- **Then:** exact-limit results pass and over-limit results reject with `KELD-COMPAT-102`.
- **Negative control:**
  - **Single fault:** Apply a smaller or larger eval-only limit.
  - **At-risk precondition:** Use one input at each limit and one just above it.
  - **Expected RED:** A result at the limit is rejected, or an excessive result is admitted.

### AC-10: Bound retained results by bytes

- **Given:** retained results just below the 64 MiB cap of §4.3 and free reservations
- **When:** one more result completes and would exceed the cap
- **Then:** that call rejects with the typed capacity error. The earlier results still settle once.
- **Negative control:**
  - **Single fault:** Omit the byte charge of a completed result.
  - **At-risk precondition:** The reservation limits have room, so only the byte cap can refuse.
  - **Expected RED:** The excess result is retained and resolves.

### AC-7: Ignore retired completions

- **Given:** a destroyed view or retired role
- **When:** late native completion arrives
- **Then:** it cannot settle another caller and all owned callback state is released once.
- **Negative control:**
  - **Single fault:** Reuse the correlation ID without its lifetime identity.
  - **At-risk precondition:** Hold the original completion until its view or role retires; keep
    the observed successor distinct.
  - **Expected RED:** The old completion settles the wrong caller or leaves owned state retained.

### AC-8: Keep page-world separation

- **Given:** a probe for the privileged bridge handler
- **When:** executeJavaScript evaluates it in the page world
- **Then:** it observes no bridge object.
- **Negative control:**
  - **Single fault:** Execute the same code in the bridge/preload world.
  - **At-risk precondition:** Use the already-defined, ordinary page-world observation and its
    independent world witness.
  - **Expected RED:** The observation reports a bridge object in the page-world result.

### AC-9: Retain outstanding reservations

- **Given:** native evaluation completion is held
- **When:** callers time out, navigate or lose their role and a fresh generation requests more
  work
- **Then:** queued plus native-entered plus locally settled/unquiesced reservations remain within
  both approved caps. No generation or replacement-view transition resets the host-session
  aggregate. After correlated native completion or proved teardown, the reservation releases once
  and a healthy follow-up call can enter.
- **Negative control:**
  - **Single fault:** Release on Promise rejection or reset the aggregate on role restart.
    Independently count retained native callbacks/closures and admitted evaluations; the bound
    must fail even when the active Promise count stays below the cap.
  - **At-risk precondition:** Hold native completions through local settlement and a documented
    generation or view change.
  - **Expected RED:** The independent count reaches beyond an approved ceiling or released work
    remains counted incorrectly.

## 4. Design

### 4.1 Completion seam proposal

Add a design-reviewed completion form to the existing engine/Core command queue, implemented by the live macOS backend in the same
change. Proposed logical result is EvalCompletion { view, attempt, navigation_identity, outcome }; use existing identity types and
owning schema allocation rather than raw page-selected IDs. Other engines remain explicitly unsupported until a live backend
implements the contract.

### 4.2 Single envelope and codec

The host-owned async wrapper captures successful value or {name,message,optional stack} failure and delegates serialization to the
unchanged endpoint value codec. Preserve undefined independently of null. The wrapper's execution result is untrusted page data;
malformed/envelope/proxy errors reject without creating host authority. Evaluate in the page world, never the privileged bridge or
preload app world.

### 4.3 Budgets

Use 32 reservations per immutable native-view lifetime and 128 across the host application session, partitioned for
attribution by authenticated generation. Charge before queue/callback allocation. The aggregate spans retired roles and replaced
views; their still-retained work never disappears by resetting a generation counter. Count queued, native-entered and locally
settled but unquiesced records together. Each record owns its callback/closure references and retained script/result charges.

Cancellation before native entry can release after proving queue removal. After native entry, local rejection only revokes
caller settlement authority. Release its reservation on the correlated native callback or independently proved native
teardown/quiescence, once only. If neither is provable, retain bounded retirement state and refuse further admission when the
cap is reached. Retained encoded results share one 64 MiB cap per Host. A completion that would pass it rejects with the typed cap error.
Do not replay, silently evict retained native work or call a timeout cancellation of the engine.

Code bytes and encoded result bytes also consume their existing transport/codec limits; the owning implementation must account
for queued and retired backing, not only live Promise bytes. The codec byte limit (section 2) is authoritative. Envelope overhead
has separate transport accounting and must not silently reduce the result allowance. These reservation caps do not bound all
engine allocations or CPU work.

### 4.4 Native allocation limitation

A codec byte or node cap does not bound engine evaluation work, a Proxy trap or native conversion before the callback returns.
B-2 qualifies this before arbitrary results are enabled. A bounded JS decoder is not a whole-engine memory bound.

### 4.5 Lifetime and ordering

Capture authenticated caller/view/navigation identity at admission. If a full-document load is pending, bind the queued evaluation to
that view's admitted pending load operation rather than the previous document. On matching successful finish, evaluate in the
operation's committed document; an unrelated replacement rejects stale work. A failed or cancelled pending load rejects with the descriptive terminal load-failure outcome, without evaluation,
even if another document later finishes; section 4.6 retains exact typed-code allocation with the central error owner. For a completed current document retain its existing navigation identity.
Rejection, destruction or retirement settles the caller once and fences stale delivery. Queued work must be removed
before releasing its reservation; native-entered work follows section 4.3's independent quiescence rule. Callback completion
posts to the existing owner and cannot touch native handles on an I/O thread. A hung page script is not safely preempted by a
local timeout. No new role may inherit a retired call's correlation identity or freed-looking budget.

### 4.6 Migration

Keep fire-and-forget internal users unchanged. Add the facade Promise consumer, the live backend callback and the Core record owner
together. The central registry owns new error codes. This spec allocates none.

## 5. Boundaries

Change the existing engine eval seam, the Core completion owner, the Electron `WebContents` facade and the shared codec call sites.
Add no second encoder, worker, privileged world or unsanctioned native handle access.

## 6. Tasks

### T-1: Pin the decisions

- **Blocked by:** B-1
- [ ] Pin the completion shape, the budgets, the page-world codec delivery and each value and lifetime cell.

### T-2: First result slice

- **Blocked by:** T-1, B-2, B-3
- [ ] Implement one macOS native, Core and facade result path with error propagation, load wait, stale settlement, native
  retirement and budget accounting. Expose the public path only with these protections. Run AC-1 to AC-5, AC-7, AC-8 and
  AC-10.

### T-3: Remaining cells

- **Blocked by:** T-2
- [ ] Run AC-6, AC-9 and the restart controls.

### T-4: Qualify the backend

- **Blocked by:** T-3
- [ ] Run the original draw.io result callers and late-callback and pressure fixtures. Keep other engine cells unknown.

## 7. Test plan & evidence

Use independent golden bytes from the codec tests plus native result fixtures. An encode and decode round trip is not an oracle.
AC-4 observes no page execution before the matching finish, on load failure or on an unrelated replacement. It also needs a
positive result for the matching finish. AC-9 holds native completion while callers settle and generations change. It counts the
retained callbacks separately from Promises. A model test proves the ledger only. macOS teardown evidence qualifies the native part.

## 8. Review gates triggered

Public API, `WebEngine` design review, and wire protocol if completion messages change. Unsafe review for any new native call.

## 9. Perf impact

Retained work is bounded only by the B-1 caps. With 8 MiB results, a count cap alone does not give a useful byte bound. No memory,
CPU or latency number is claimed.

## 10. Open questions, blockers & unknowns

### B-1: Budgets and contract approval

- **Status:** open
- **Owner:** @0monish
- **Impact:** Blocks T-1 to T-4.
- **Check:** Approve this spec, timeout behavior and the native quiescence receipt.

Decision (2027-01-01, delegated by @0monish): section 4.3 sets the caps.

### B-2: Extraction safety

- **Status:** open
- **Owner:** GH462 implementer with the codec owner (GH544)
- **Impact:** Blocks T-2 to T-4.
- **Check:** Show the Proxy trap and pre-return allocation behavior of the live backend, and the approved admission rule.

### B-3: Callback and error shape

- **Status:** open
- **Owner:** @0monish with the error registry owner
- **Impact:** Blocks T-2 to T-4.
- **Check:** Approve the native callback shape, envelope byte accounting and new error codes.
