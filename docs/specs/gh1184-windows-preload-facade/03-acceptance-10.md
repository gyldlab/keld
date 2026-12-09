# GH-1184 acceptance criteria group 10

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-29 through AC-31

## 3. Acceptance criteria: source rows 28 to 30

### AC-29: Startup order: `bound` answers a verified `bind` (r11, §10 Q-1(b); T-2)
- **Given:** T-2's actual bridge and admission path on the KEL-142 floor
- **When:** the AC-26 recorder plus Host counters for `bind` receipts (with their `Source`), `bound` posts (with their target document and the `bind` they answer), mints, typed startup failures, retries and Echo calls. Cells: (a) positive: the application's `loadURL` of the entry; (b) delayed listener: a fixture bridge build defers its start
  (listener, then `bind`) to a later task (`setTimeout`; the delay is recorded and the oracle is the Host's order, not the delay); (c) no listener: a fixture bridge build installs no listener and therefore never posts `bind`; (d) early `bind`: on the window's first navigation the replay hook delivers a recorded `bind` with the entry's `Source`
  after the entry's `NavigationStarting` and before its `ContentLoading`, and a fixture bridge build posts no `bind` of its own; (e) stale `bind`: A (an allowlisted remote `https` document) → B (the entry, by the application's `loadURL`); the replay hook delivers A's recorded `bind`, with A's `Source`, after B's `ContentLoading` and before B's
  own `bind`; (f) duplicate `bind`, in two runs: (f1) after `bound` and one floor `invoke`, the page posts the raw 21-byte `bind` vector twice; (f2) after `bound` and before any message, the page posts it twice; (g) navigation between `bind` and post: A = the entry, B = the entry again by the application's `loadURL`; a Host test hook holds A's
  `bound` after A's verified `bind` until B's `ContentLoading` has been processed, so only §4.4 rule 1 stands between it and the post (as in AC-21); B's first inline script installs a raw `message` counter; (h) recovery: `ProcessFailed(RENDER_PROCESS_EXITED)` with `onLoss: reload-entry` (AC-28 (a)); (i) stale same-root `bind` (r12, 0monish
  4428451720), in two runs: A = the entry and B = another in-root document (eligible under B-3's proposal; under its fallback a second declared entry), each loaded by the application's `loadURL`; and a same-URL reload, A = B = the entry. The replay hook holds A's recorded `bind`; B's bridge is (b)'s deferred fixture build, so B's listener does
  not exist yet; after B's `ContentLoading` the hook delivers A's `bind`, with A's `Source`; then B's bridge installs its listener and posts its own `bind`. Separately, without the hook, A posts `bind` at its latest points under B-7 arm F's forcing (`pagehide`/`unload`, the busy-loop burst), and the receipt records the native at-risk count: how
  many A `bind`s the Host receives after B's `ContentLoading` (UNKNOWN; a count of 0 reads "rule not exercised"); (j) exhaustion (r17, §10 B-9): as (i), with the replay hook delivering A's recorded `bind` twice after B's `ContentLoading`, before B's own; (k) starvation (r17): as (i), with the role held not ready behind AC-27's latch until post 1
  is made and released before B's listener exists, so the Host's one `route-state: ready` reaches no listener
- **Then:** (a) The Host posts no `bound` before it decodes the document's verified `bind`, then exactly one; the first inbound message is that `bound`; a floor `invoke` then resolves. (b) Zero `bound` posts until the deferred `bind` is decoded, then exactly one, received by the recorder; the floor `invoke` resolves. (c) Zero `bind` receipts and
  zero `bound` posts; at the startup deadline (§4.4) the window fails with the typed startup error exactly once; zero retries; never reported as success. (d) The early `bind` mints nothing, buffers nothing and is never answered: zero `bound` posts after `ContentLoading`; the window fails at the startup deadline with the typed startup error
  exactly once, no retry. (e) A's `bind` is refused by the Source rule: zero mints and zero `bound` posts until B's own `bind`, then exactly one `bound` for B. (f1) Zero further `bound` posts, zero mints and zero startup failures; the epoch and the role's #540 ledger counters are unchanged. (f2) The first raw `bind` gets post 2 (same `document`
  and `limits`, `ready` as rule 1 computes it), the second gets no post and the window fails with the typed startup failure exactly once; zero mints. (g) A's `bound` is dropped at the final `PostWebMessageAsString` check (B's raw counter for posts carrying A's `document` reads 0); A's startup route is retired; B receives its own `bound` only
  after its own `bind`. (h) The recovered document's `bind` is answered with one new `bound` whose `document` differs from the pre-crash one; a floor `invoke` after it reaches the Echo handler once. (i) Under §10 B-9's selected two-post design, A's late same-root `bind` consumes post 1 of B's two-post budget and B's own `bind` consumes post 2,
  for exactly two `bound` posts in total, both carrying B's same `document` and `limits`, with `ready` computed at each post by §4.4 rule 1; zero mints, zero replenishment and zero role change; B's own `bind` is answered, never refused as a duplicate; B's recorder receives exactly one usable `bound`, carrying B's `document`, and a floor `invoke`
  reaches the Echo handler once. Today's one-use latch cannot meet this, because the Host cannot tell A's `bind` from B's (§4.4), so the cell fails first and T-2 stays blocked on §10 B-9; under the selected two-post design it must pass on real Windows with A's delayed `bind`, and if two posts do not keep B live the design is blocked, never
  raised. (j) A's two `bind`s take B's two posts; B's own `bind` gets no post and the window fails with the typed startup failure exactly once; zero mints, zero retries, never success. (k) Post 2 carries `ready: true`, B's bridge is ready, no later `route-state: ready` is posted, and a floor `invoke` reaches the Echo handler once.
- **Negative control:**
  - **Single fault:**
    - (a) Treat `bind` as a note that is never answered (the r10 rule)
    - . (b) Post `bound` at `ContentLoading` instead of in reply to `bind` (the r10 order)
    - (the receipt also records whether the recorder received that pushed `bound`; whether `chrome.webview` delivers a post to a listener added in a later task is UNKNOWN, and E5's 24/24 push deliveries do not decide it). (c) Remove the startup deadline
    - . (d) Hold an early `bind` and answer it at the next qualifying `ContentLoading`
    - . (e) Skip the Source check on `bind`
    - . (f) Answer every verified `bind` with a fresh mint
    - . (g) Skip the final-post check for `bound`
    - . (h) Keep the once-per-document `bind` latch per WebView instead of per document
    - . (i) Restore a one-use `bind` latch with no re-answer
    - whether B also loses its `bound` depends on whether a post made before the listener exists is delivered (UNKNOWN, recorded). (j) Raise no failure over the budget
    - . allow a third post (the bound raised silently)
    - . (k) Copy post 1's bytes into post 2 (a byte-identical `ready: false`)
  - **At-risk precondition:**
    - Case (a): a qualifying entry loads through the actual bridge.
    - Case (b): the deferred-listener fixture records Host order.
    - Case (c): no listener is installed and no bind is posted.
    - Case (d): the early-bind replay precedes qualification.
    - Case (e): the prior-document bind is replayed before the new document's own bind.
    - Case (f): both duplicate-bind runs exercise the stated latch.
    - Case (g): the reply is held across the document transition.
    - Case (h): renderer recovery loads a new document.
    - Case (i): both same-root replay runs use the deferred listener.
    - Case (j): the exhaustion fixture reaches the stated post budget.
    - Case (j): the exhaustion fixture records the failure counter and post count.
    - Case (k): the readiness latch and deferred listener exercise the stated ordering.
  - **Expected RED:**
    - no `bound` arrives and the floor `invoke` never resolves → → RED
    - the Host's log shows a `bound` post before any `bind` receipt for that document → → RED
    - the window stays open with no `bound` and no typed failure → → RED
    - a `bound` is posted with no post-qualification `bind` → → RED
    - a `bound` is posted in reply to A's `bind` before B's own → → RED
    - each duplicate produces a further `bound` with a new `document` → → RED
    - B's raw counter for A's `bound` reads 1 → → RED
    - the recovered document's `bind` is refused as a duplicate, no `bound` arrives and the floor `invoke` never resolves → → RED
    - A's delayed same-root `bind` consumes the sole `bound` post and B's own `bind` is refused `DuplicateBind` (Host refusal counter 1) → → RED
    - the window stays open with no usable `bound` and no typed failure → → RED
    - B's own `bind` is answered and the failure counter reads 0 where the baseline reads 1 → → RED
    - B's bridge stays not ready, rule 1 posts no further `ready`, and the floor `invoke` rejects not-ready → → RED Source note: .

### AC-30: Page-readable nonce grants nothing (r11, §10 Q-1(c); T-4)
- **Given:** A hostile page reads `bound.document` and every raw Host post through its own `chrome.webview` `message` listener (route D, §4.2) and uses the current nonce in: (a) a wrong-document envelope (a nonce not byte-equal to the current one) and (b) a stale-epoch replay (both AC-6)
- **When:** (c) a foreign-frame post (AC-3); (d) raw v2 envelopes that bypass the preload (AC-2; AC-26's raw posts; AC-27's raw `danger` `send`); (e) a grant bypass (AC-9); (f) forged receipts on the AC-27 harness (r12, 0monish 4428451730): (f1) a matching key before native completion: the held-post hook holds delivery 1's
  `PostWebMessageAsString` (the `on('a')` listener's event) after its record is reserved, the page posts a byte-valid `consumed` with the current `document`, `delivery: 1` (a predicted key, §4.4 rule 4) and disposition `consumed`, and main then sends a second event on the same role; (f2) a matching key after native completion, during dispatch:
  delivery 1 is posted, a page-supplied `ipcRenderer.on('a')` listener, which runs inside the bridge's dispatch and so before the bridge's own `consumed`, posts the matching `consumed` (the predicted key; a raw `message` listener would run after the bridge's, whose listener is installed first, INFERRED from `EventTarget` order) and then runs a
  fixed synchronous loop (its duration recorded) before returning, and main sends a second event; (f3) a double `consumed`: in (f2), the bridge's genuine `consumed` for delivery 1 follows the page's; (f4) an unissued key: while delivery 1 is outstanding, the page posts a `consumed` for delivery 2, which was never reserved; (f5) a dropped post, no
  forgery: the held-post hook holds delivery 1's post after its record is reserved and the application's `loadURL` commits a new document before the release; (f6) a replaced document: a fixture bridge build posts no `consumed` for delivery 1 after its post, and the application's `loadURL` commits a new document
- **Then:** (a)–(e): exactly the zero-effect observables of the ACs named, unchanged. (f1): the forged `consumed` releases nothing (release counter 0; delivery 1's record stays charged); the second event is not admitted while delivery 1 is held (zero posts for delivery 2; Host event-record high-water 1); after the hook releases delivery 1, the
  bridge's genuine `consumed` releases it once and the second event follows. (f2): the page's `consumed` arrives after the native half, so it releases the record as a legitimate immediate `consumed` would and the second event may be posted; the recorder logs delivery 1's dispatch start and end and delivery 2's dispatch start, and delivery 2's
  dispatch is expected to start after delivery 1's ends (JavaScript run-to-completion, INFERRED; a WebView2 nested event loop is UNKNOWN and the receipt records it). No Host rule decides (f2): it records the stated limit that no Host-observable signal shows a page listener finished (§4.4 rule 4). (f3): delivery 1's release counter is exactly 1;
  the bridge's later `consumed` releases nothing. (f4): the release counter is unchanged and delivery 1 stays charged until its first exact-key `consumed` after its post. (f5): rule 1 drops the post, the Host ends the record through #540's own terminal (§4.4 rule 4), the release counter is 1 with no page `consumed`, and the new document's first
  `event` is posted. (f6): at that `ContentLoading` the Host ends the record as `route-retired`, `outcome-unknown`, the release counter is 1 and the new document's first `event` is posted. Page acknowledgments are never authority. No nonce match is counted as preload provenance or an isolated world.
- **Negative control:**
  - **Single fault:**
    - (a)–(e): the mutants of AC-6, AC-3, AC-2, AC-26, AC-27 and AC-9, each in its own process. (f1): release on an exact-key page `consumed` alone, before the Host-observed native completion
    - . (f3): release on every exact-key `consumed` after the native half
    - . (f4): release on any `consumed` whose `document` matches, without the exact ledger key
    - . (f5): release a dropped post only on a page `consumed`
    - . (f6): keep the record for a page `consumed` after its document is gone
  - **At-risk precondition:**
    - Case (f1): the held-post fixture keeps native completion pending.
    - Case (f3): the genuine receipt follows the earlier receipt.
    - Case (f4): the existing outstanding-delivery fixture checks the exact ledger key.
    - Case (f5): the held post crosses a document change.
    - Case (f6): the fixture bridge omits the receipt before the document is replaced.
  - **Expected RED:**
    - the second event is reserved while delivery 1 is still held, and after the hook's release the Host event-record high-water reads 2 and the page receives both events → → RED
    - the bridge's later `consumed` releases delivery 1 a second time (release counter 2; the role's event capacity reads 2) → → RED
    - the delivery-2 `consumed` releases delivery 1's record (release counter 1) → → RED
    - the record stays charged and the new document's first `event` is never posted → → RED
    - the new document's first `event` is not posted until #540's 5,000 ms missing-receipt bound retires the route → → RED Source note: . (f2) has no single-fault Host mutant (rule not exercised by the Host).

### AC-31: Private-state gate (r13, 0monish 4429155170; golden half T-5, device half T-6)
- **Given:** Fixture F-R: `unlocked` is preload-private and only a trusted `click` sets it
- **When:** `ipcMain.on('delete-all')` is registered; window W has no attestation. No trusted click happens. On device the page calls `api.deleteAll()`, then posts a raw v2 `send` on `delete-all` with the current epoch after that call returned
- **Then:** Golden (T-5, `keld migrate` output): F-R is flagged (a), `verdict.flags` names the site, `channels` is `[]` and the report names the site. Device (T-6, T-5's generated manifest on T-4's facade): the exposed call runs 0 `delete-all` handlers; the raw `send` is denied with `KELD-GUARD003` and a `send-result` with disposition `refused`,
  0 `delete-all` handlers. With an attestation for both digests W is granted `el:delete-all` and the raw `send` runs 1 handler: that is the disclosed attestation residual (§4.8), recorded in the receipt, not a pass.
- **Negative control:**
  - **Single fault:**
    - Count only page-input-dependent branches (the r12 rule)
  - **At-risk precondition:**
    - The F-R fixture has no attestation and no trusted click; its golden and device halves exercise the private-state gate.
  - **Expected RED:**
    - F-R passes unflagged, W is granted `el:delete-all`, and the raw `send` produces 1 Bun entry → → RED Source note: .
