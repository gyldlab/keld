# GH-1185: Original acceptance matrix (2/3)

Part of: [index](index.md)
Owns: Original lines 451–462; Original acceptance matrix

## 3. Acceptance criteria: Original acceptance matrix (2/3)

### AC-11: Generation-scoped delivery (E2)

Original row: 451.

- **Given:** (i) Eval dispatched at generation G; replacement before completion; (ii) **real replay control** (#1185's own NC, UNMET by the probe — N6 compared constants): a debug `profile-test-hooks` seam holds the **actual CDP completion payload** of correlation `c` dispatched in document G1, the harness commits G2, then the held payload is
  delivered to the completion handler as if CDP had just completed; (iii) role G1 awaits an eval, recovers to G2 before completion; (iv) the document enters BFCache or never completes the script; (v) **settled, not admitted** (r14 owner test 2; r16 barriers): a `profile-test-hooks` barrier holds `c`'s settle record after the STA's `Settled` and
  **before** `try_admit_eval_settle`'s transaction; the harness commits G₂, then releases — in both orders (revocation completed before the admission attempt; admission attempted first with the G-change issued at the barrier) and, each, for a JS success value **and** for a script-derived error (a throw with `exceptionDetails`, a rejected Promise,
  an `EvalFailed` text); (vi) **admitted before revocation** (owner test 3): the barrier sits **after** the transaction's commit and, in two sub-cells, before and after the complete socket write, before the Bun caller reads it; the harness commits G₂, then releases; (vii) **role retirement** (owner test 4; split r17): the Bun role retired and
  recovered (KEL-75/KEL-143) at the barrier, in two forced orders: (a) **retirement before admission**, at (v)'s barrier with the retirement's fence update completing first; (b) **admission before retirement**, at (vi)'s barrier, with sub-cells before and after the complete socket write; (viii) **failed enqueue** (r17): a `profile-test-hooks` seam
  between the reservation and the enqueue injects `Full` and, separately, `Disconnected`, each for a value-bearing record and a framework terminal; (ix) **`Destroy` and `Exhausted`** (r17): `Destroy` with one `Pending` and one `Settled` correlation; `Exhausted` in a state-machine fixture with `G` seeded at `u32::MAX`; and for (v)–(viii): forged
  (absent from the ledger), duplicate (already terminal) and wrong-role (another role's live correlation) framework terminals offered to the writer; DATA credit exhausted with CONTROL reserved; and writer-side transport faults — a zero-byte write failure, a partial frame, and link loss after a complete write. (v)–(viii) are pre-declared blocked on
  B21 until the admission is implemented
- **When:** Hold and release the named evaluation payloads across the specified generation and role schedules.
- **Then:** One state machine (`Pending → Retired \| Settled`, §4.7 step 4), counted at the STA by a `profile-test-hooks` audit of the settle records it posts per correlation (r14c: the STA rule's own owner, because the writer's revalidation suppresses a stray G₁ success record before the facade could see it) and, as defence in depth, in the **Bun
  facade** (another process): settle frames per correlation ≤ 1, and every payload carries the page-side nonce of the document its eval was dispatched in (§4.7 step 4) — the second assertion is Host-independent: the evaluated script returns a **page-side document nonce** (planted in each fixture document), and the facade compares it with the page
  oracle's nonce for the document in which the cell dispatched `c` (every cell starts its replacement only after the dispatch), not with any Host stamp. (i) (owner test 1) exactly one `DocumentReplaced` frame and zero G₁ success frames; CDP `-32000` (probe 3/3) or retirement. (ii) the held G₁ payload produces **no** settle post (STA audit: no post
  for `c` after its retirement post) and no frame (the entry is `Retired`); the caller observed exactly one frame, the retirement's; at-risk 1 per run. (iii) retired by KEL-75/KEL-143's role retirement (the role axis's existing owner): its retirement record lists `c`; never delivered to G₂. (iv) one `DocumentReplaced` frame when G changes, in the
  same STA turn; the entry is freed when its CDP callback fires. Counters (§4.7 step 5): ledger terminal state per correlation, the exact first socket write, the native `G` and role/link incarnation read in each admission transaction, the shared fence sequence, the page-side G₁/G₂ nonces and zero G₂ effects. (v) Revocation first: no G₁ value **and
  no G₁ script-derived error** reaches any caller; exactly one terminal for `c` — `DocumentReplaced` from the writer for a `Settled` record (from the STA for a `Pending` one); first socket write of a G₁ value-bearing record: none. Admission first: the record is admitted with the transaction's native `G` = G₁ and its fence sequence precedes the
  STA's G₂ retirement report. (vi) At most one frame for `c`, exactly one when its write completed: the G₁ value with G₁'s nonce, observed by the original role; when the complete write preceded G₂ the original caller observes it after G₂ committed — a late observation of an already dispatched G₁ result, never a G₂ value; when the write was in
  flight the receipt records that it completed on the original link or ended `OutcomeUnknown`, never asserted delivered; zero G₂ effects. (vii) (a) Retirement before admission: the fence sequence orders the retirement first; no admission; first socket write of `c`: none; the ledger holds one logical outcome, route-retired, `NotDispatched` (proven
  by that counter); no on-wire terminal is required once the role's link is gone. (b) Admission before retirement: the fence sequence orders the admission first; the original-link first-socket-write counter reads complete, or the write is lost mid-way; the write completes on the original link and only the original caller may observe the G₁ value,
  **or** the ledger ends `OutcomeUnknown` — both pass, a claimed rollback does not. In both: the successor's frame count and effect counter read 0, nothing is relabelled or redirected, no duplicate frame, no credit refund before quiescence, no automatic replay. Forged, duplicate and wrong-role terminals: refused, zero socket writes, ledger and
  credit unchanged. DATA full: the value-bearing record is never admitted on CONTROL (CONTROL readback unchanged by it), and a retirement terminal progresses on reserved CONTROL or the link retires fail-closed; a freed DATA credit re-runs the fence as in (viii) `Full`. Zero-byte, partial and after-write loss: `OutcomeUnknown`, never
  `NotDispatched`; the link is poisoned and retired, nothing replayed, charges kept until quiescence; the caller-visible code is the one T-3 registers (B-5), not asserted to be WV-013 on the broken socket. (viii) `Full` on a value-bearing record: not admitted; first socket write none, ledger terminal none, the reservation readback back at its
  pre-attempt value inside the same fence sequence, the entry still `Settled`, CONTROL readback unchanged; a writer-drain wake re-runs the whole fence for the same ticket, giving one frame and one terminal, or, with a G-change injected instead, whose fence update wakes it, one `DocumentReplaced` and no G₁ value, or, with the role retired, (vii)
  (a), woken by the retirement with no drain. `Full` on a framework terminal: no wait; the link retires fail-closed and the retirement is not dropped. `Disconnected`: no socket write of this frame, one route-retired `NotDispatched` outcome, the link retired fail-closed, no successor frame, credit readback bounded. (ix) One logical terminal per
  correlation, and a `Settled` record offered after `Destroy` is refused at the fence. At-risk 1 per run and cell.
- **Negative control:** Single faults ((1)–(4) on the STA machine or the role owner, (5)–(7) at the writer, the facade or the role owner): (1) the retire step rejects but leaves the entry `Pending` → the held G₁ payload is settled → the STA audit shows a second post for `c` (a G₁ success record after the retirement post) where the baseline shows
  none → RED; the facade count is defence in depth only, since the writer's current-`G` check suppresses that record. (2) the completion handler settles regardless of state → the same STA-audit observable → RED. (3) the retire step posts no rejection → (iv) hangs the caller (no frame within the test bound) → RED. (4) for (iii): skip the role
  retirement hook → KEL-75/KEL-143's retirement record omits `c` where the baseline lists it → RED ("the G₂ role observes a G₁ frame" is defence in depth only, since the writer's ticket check also suppresses it; pre-declared **rule not exercised** until Q16 confirms that KEL-75/KEL-143's retirement covers eval correlations; if it does not, the hook
  becomes W3's and the NC counts). (5) For (v): let the STA's `Settled` authorize the late transport send (r12/r13's rule) → the G₁ value reaches the caller after G₂'s revocation → RED. (6) For (vi), two single faults run separately: (6a) a facade-side generation guard drops a handed-off frame whose `G` is no longer current (the guard §4.7 step 4
  rejects) → the caller gets `DocumentReplaced` instead of the handed-off G₁ value → RED; (6b) the writer revalidates the ticket a second time after its admission transaction, before the physical write (where the (vi) barrier sits) → the same observable → RED. (7) For (vii): re-ticket the old role's pending `c` with the successor's role identity,
  generation and link incarnation after recovery (a redirect) → the ticket check passes it and the successor observes a G₁ frame → RED (a redirect that keeps the old ticket is suppressed by the ticket check, which is defence in depth and not this NC); separately refund the credit on suppression before quiescence → #540's credit readback rises
  before quiescence → RED. (8) **G checked, gate released before enqueue** (the owner's one-fault mutant): the admission checks the ticket and the current `G` under the fence, releases it, then reserves and `try_send`s; a test-only bounded pause seam between check and enqueue, during which the harness issues the G₂ change → a G₁ value-bearing frame
  whose fence sequence follows the STA's G₂ retirement report reaches the socket → RED (baseline: the G-change's fence update orders against the whole transaction, so 0 such frames). (9) **skip terminal provenance** (r14c's role-check-alone rule): framework terminals admitted without the ledger binding → the forged, duplicate and wrong-role
  terminals are written (first socket write ≥ 1; a second ledger terminal for the duplicate) → RED. (10) **role retirement off the fence**: the runtime owner reports retirement before updating the fence (relying on a later control record) → with the retirement at the pre-admission barrier, a frame for `c` is written to the retired link or the
  successor → RED. (11) **script error as framework terminal**: an `EvalFailed`/`exceptionDetails` record admitted without the current-`G` check → in (v) the G₁ script-derived error reaches the caller after G₂'s revocation → RED, while the success-value cell stays green (single fault). (12) **value as CONTROL**: a value-bearing record charged to
  CONTROL → with DATA full it is admitted and consumes CONTROL → RED. (13) **zero-byte as not dispatched**: a zero-byte write failure classified `NotDispatched` → the ledger records `NotDispatched` where the first-socket-write counter records an attempt → RED. (14) **terminal before enqueue** (r16's literal order): commit the terminal, then return
  the enqueue error → in (viii) `Full` the ledger reads terminal with no frame, the drain wake finds nothing to re-run and the caller never settles → RED. (15) **`Full` keeps the reservation** → the credit readback falls by one per injection → RED. (16) **re-enqueue without the fence**: the wake re-sends the saved frame without re-running (i)–(v) →
  with the G-change injected before the wake the G₁ value is written → RED. (17) **`Disconnected` to a successor**: re-ticket `c` to the successor on `Disconnected` → a successor frame → RED. (18) **admitted frame dropped at retirement**: the writer purges its FIFO at role retirement → in (vii) (b) with the write held before the socket, first
  socket write none where the baseline writes on the original link → RED. NC (6b) is kept and also runs in (vii) (b), so an extra post-admission check cannot pass as a retirement rule. (19) `Exhausted` leaves entries `Pending` → (ix)'s state-machine fixture shows no terminal → RED. (20) **lost wake**: the waiter registers after leaving the fence,
  and a seam frees the last slot in that gap → no later drain wakes it, the caller gets no settle by the harness's kill bound where the baseline settles → RED. (21) **retirement wakes nobody**: in (viii) with the role retired and no drain, the entry stays `Settled` with no terminal where the baseline closes it → RED.
  - **Single fault:** Retire the entry but leave it Pending.
  - **At-risk precondition:** The actual old G1 completion is released after retirement.
  - **Expected RED:** The STA audit shows a second post for the same correlation.

### AC-12: Context binding at dispatch (E4)

Original row: 452.

- **Given:** `executeJavaScript` issued (a) while the main frame's execution context is known; (b) in the gap between `Runtime.executionContextDestroyed` and the next `executionContextCreated` for the main frame; (d) **(r13 phases)** order 1: `ContentLoading(G₂)` → eval → delayed verified `executionContextCreated(ctx₂)`; order 2: a duplicate
  default context for the same loader, and separately a failed Host attempt, before the eval; (e) **(r13 cross-clock)** Host-queue fixture on a page-initiated same-URL `https:` replacement (§3 r13 gating): live A at G₇ → page-initiated `NavigationStarting(n_B)` to the **same URL** → CDP `frameNavigated(L_B)` + `executionContextCreated(ctx_B)`
  released → eval dispatched (the harness bypasses the facade's load wait) → `ContentLoading(n_B)` released; (f) **(r15 wake-up order, facade fixture)** the facade receives `context-bound(G₂, s+1)` before the `NoDocumentContext(G₂, s)` reply it follows, and separately, after an unbind by `executionContextDestroyed` with no G-change, a reply
  `NoDocumentContext(G₂, s)` while the last event it has seen is the earlier `context-bound(G₂, s−1)`
- **When:** Dispatch executeJavaScript at each specified context phase and forced order.
- **Then:** (a) the call carries the `uniqueContextId` **bound to G at `ContentLoading`** (§4.7 step 1); only `InvalidParams` "uniqueContextId not found" and `-32000` "Execution context was destroyed." map to `DocumentReplaced` (§4.7 step 3); (b) typed `NoDocumentContext` returned to the facade, which waits (bounded) for the Host's per-generation
  `context-bound` event and re-dispatches; the application sees one settled result in the new document, never a rejection, and **no script ran in the gap**. Non-entry and remote documents are evaluable; only generation equality decides delivery. (c) `executionContextDestroyed`/`executionContextsCleared` for the bound context unbinds the pair (§4.7
  step 1), so (b)'s gap exists. Two deterministic hooks (at-risk 1 per run each): **hook 1** holds `ContentLoading` and `executionContextDestroyed` in the Host's queue while the engine already shows the new document (Host still holds `(G₁, ctx₁)`); **hook 2** releases `executionContextDestroyed` but holds `executionContextCreated` and
  `ContentLoading` (Host holds no pair). The harness dispatches during each hold. Side-effect oracle: the evaluated script writes a marker into `document.title`; the harness reads both documents' titles through CDP. Baseline under hook 2: `NoDocumentContext` → facade waits → hook released → `context-bound` → one result in the new document. A
  back/forward-cache restore that re-creates `ctx₁` under hook 1 is pre-declared **rule not exercised** until Q14's census says whether 156 raises it. (d) Order 1: `AwaitingContext(G₂)` → `NoDocumentContext` → the facade waits → `context-bound(G₂)` → one result carrying G₂'s nonce, no marker in G₁; order 2: `TerminalAmbiguous(G₂)` (or the
  post-failure refusal) → `DocumentReplaced` at once, no wait, no marker anywhere. (e) Nothing binds while the transition is open; neither A's nor B's title carries the marker before `ContentLoading(n_B)` is released; the dispatch reaches A's still-bound context (refused `DocumentReplaced` when A is gone) or returns `NoDocumentContext`; after
  release `(G₈, ctx_B)` binds and the re-dispatch returns B's nonce (positive bind recorded). (f) The wait ends at once on the early `context-bound(G₂, s+1)` and the single re-dispatch returns the document's nonce; the stale `context-bound(G₂, s−1)` does not end the wait, which ends at the next `context-bound` with a greater `s`.
- **Negative control:** NC1 (hook 1): drop **only** the `uniqueContextId` parameter → the eval runs in the **new** document (its title carries the marker) and is then rejected `DocumentReplaced` → RED (side effect without delivery); with the parameter the same dispatch returns "uniqueContextId not found" → `DocumentReplaced`, no marker. NC2 (hook
  2): drop **only** the unbind on `Destroyed`/`Cleared` (parameter kept) → the Host still dispatches with `(G₁, ctx₁)` → "uniqueContextId not found" → `DocumentReplaced` where the baseline delivers a result → RED. NC3 (r11, event-queue fixture): hold A's `executionContextCreated` until after `ContentLoading(n_B)` but before `frameNavigated(L_B)`,
  then eval; each page's title/nonce is read independently → the baseline does not bind A's context (its loader is not fresh for `n_B`): the eval returns `NoDocumentContext` with nothing sent (`AwaitingContext`), and after `frameNavigated(L_B)` and `ctx_B` bind, the re-dispatch returns B's nonce; the r10 "whichever arrives second" mutant binds
  `(G_B, ctx_A)` → RED. "Runs in A" is pre-declared at-risk 0 unless `ctx_A` is live (back/forward cache only; `file:` documents are INFERRED cache-ineligible); a back/forward-cache variant runs when Q14 shows it reachable. NC4 (d, order 1): map `AwaitingContext` to `DocumentReplaced` → the caller is rejected where the baseline returns G₂'s value →
  RED. NC5 (d, order 2): map `TerminalAmbiguous` to `NoDocumentContext` → the facade waits and re-dispatches into the next bound document (a later generation's marker) or settles only at the bound → RED. NC6 (e): r12's URL-only pairing → binds `(G₇, ctx_B)` → B's title carries the marker before release and the settle carries B's nonce under G₇ →
  RED. NC7: re-dispatch only while G is unchanged → (b), whose G changes during hook 2, is rejected instead of delivered → RED. NC8a (f): end the wait on an event whose `G` is at least the reply's (`G` compared instead of `s`) → the stale `context-bound(G₂, s−1)` ends it at once, the re-dispatch meets `AwaitingContext` and settles
  `NoDocumentContext` where the baseline returns the value → RED. NC8b (f): consider only events that arrive after the reply → the early `context-bound(G₂, s+1)` is missed and the call settles `NoDocumentContext` at the bound where the baseline returns the value at once → RED.
  - **Single fault:** Remove only uniqueContextId from hook 1.
  - **At-risk precondition:** Hook 1 dispatches during the specified document transition.
  - **Expected RED:** The new document receives the title marker despite later DocumentReplaced.

### AC-13: CDP capability self-test (E5)

Original row: 453.

- **Given:** Webview create, before the first `Navigate` (a compat window's in-loop build reads blocked on B13's self-test item, r18r)
- **When:** Create the view and run the capability probes before first Navigate.
- **Then:** Event receivers registered **before** `Runtime.enable`; `Runtime.enable` succeeds; `Runtime.evaluate("1+1", returnByValue)` → `2`; `Runtime.evaluate("Promise.resolve(3)", awaitPromise)` → `3`; one `evaluate` with `serializationOptions: {serialization:"deep"}` returns a `deepSerializedValue`; the negative probe — `evaluate` with a
  well-formed but unknown `uniqueContextId` — fails `InvalidParams` "uniqueContextId not found" (§4.7); each within `WEBVIEW2_STARTUP_BOUND`; the self-test does **not** wait for the initial `executionContextCreated` (its arrival before the first `Navigate` is UNVERIFIED; the probe registered receivers after enabling, `main.rs` L1090–1119). Failure
  → the application does not start, typed `KELD-WV-*`. **Not claimed**: that `allowUnsafeEvalBlockedByCSP:false` is honored (crdtp L124–128; per-runtime cell AC-10 h; §10 Q11). Enterprise CDP policy: UNKNOWN (Q11).
- **Negative control:** Skip the self-test with an injected CDP failure → the framework counter **"application started" = 1** although every later eval rejects → RED (the counter is Keld's own `NavigationReady`/app-started milestone, not any application's behaviour). Separately drop the deep-serialization probe, with the injected CDP seam answering
  it without `deepSerializedValue` (runtime 156 supports the option, so without the injection both builds start and the cell is **rule not exercised**) → the application starts and every object result arrives as a `RemoteObject` stub → RED. Separately drop the negative probe, with the seam answering an unknown `uniqueContextId` as if it bound → the
  application starts although AC-12's binding is unproven → RED (without the injection: **rule not exercised**).
  - **Single fault:** Skip the capability self-test.
  - **At-risk precondition:** The injected CDP failure is present.
  - **Expected RED:** The application-started milestone appears while later evaluations reject.

### AC-14: Eval value domain and bound (E3)

Original row: 454.

- **Given:** A result inside the codec owner's admitted domain and at the bound; one byte over
- **When:** Deliver in-domain, exact-bound and over-bound results.
- **Then:** Delivered bit-exact / typed `CodecLimit` rejection, never a hang. The bound is the codec's 8,388,608 bytes, depth 16 and 256 nodes (§10 B3, closed).
- **Negative control:** Deliver truncated → RED.
  - **Single fault:** Deliver a truncated result.
  - **At-risk precondition:** The value is at the byte, depth or node bound, or one unit over.
  - **Expected RED:** The result is truncated rather than bit-exact or the typed refusal.

### AC-15: App-declared response headers (S1: documents and `fetch`/XHR)

Original row: 455.

- **Given:** **[TARGET, B13] for every listener case ((a), (c)–(e)): a schema-1 boot refuses the registration typed (§4.5).** (a) A compat application registers `onHeadersReceived` inside `app.whenReady()` and then creates its window and calls `loadURL(entry)` (the Electron-correct order; the window's **first** document is that `loadURL`); (b) no
  listener; (c) the listener's role is confirmed gone; (d) the role is recovering (between the `RoleGeneration` move and the successor's re-registration) and the predecessor had a listener; (d′) same, predecessor had none; (d″) a round trip in flight to the predecessor at the `RoleGeneration` move, whose reply the harness releases after the move;
  (d‴) case (d) with the recovery deadline elapsing, and separately with `MAX_HOST_SERVED_IN_FLIGHT` requests held; (e) a listener whose `filter.urls` matches the document's `fetch`/XHR, a module script **and** its classic `<script>`/stylesheet/image subresources
- **When:** Exercise the ordered registration and response cases.
- **Then:** (a) **[TARGET, B13: blocked until W2's D2–D4 land on Windows]** one Host→Bun round trip per **Host-served response** (`ResourceContext` 1, 7, 8 and CORS-mode loads) **including the window's first document** — the registration and the `loadURL` are two records on the one FIFO (a requirement T4/T5 test, §4.5), and no Host navigation
  precedes them (W2's facade boot: no window at boot, `HostInitialized` Ready); the served headers are the listener's (Host-owned fields excepted); (b) zero round trips; (c) Host-served requests `403`/empty; (d) Host-served requests are **held** behind their deferrals until the successor registers, or until its `listeners-settled` record (posted by
  the facade after its `whenReady` callbacks drained) arrives without a registration, then served; bounded by the recovery deadline (then `403`/empty) and by `MAX_HOST_SERVED_IN_FLIGHT` (a further request `503`/empty, §4.5); (d′) with no predecessor listener nothing is held and responses carry the baseline only (as before the loss); (d″) the late
  reply is dropped (correlations are keyed on `RoleGeneration`, §2) and the request is held and served as in (d); (d‴) every held request is answered `403`/empty at the deadline, and at the count a further request is answered `503`/empty at once, each exactly once; (e) one round trip per matching `fetch`/XHR and module script with the listener's
  headers applied; **zero** for the pass-through classic script/stylesheet/image, and for the same classes Host-served at the 256-hold bound or through a `CaseVariant` spelling, whose headers are **not** applied — the recorded divergence from Electron, whose listener sees every response (T1 entry; §4.5). At-risk for (a) = the first DOCUMENT
  response per run (non-empty by construction).
- **Negative control:** (a) Process the `loadURL` record before the earlier registration record (FIFO broken) → the first document is served with the baseline CSP only and the app's inline-script policy is not applied (probe N5 class) → RED. (c) Serve on role loss with baseline-only headers → RED. (d) Answer `403` instead of holding → the page's
  `fetch`/XHR issued during recovery is answered `403` where the baseline holds it and serves it with the successor's headers → RED (the document survives recovery, #1192 N15, so the in-flight request is the observable, not a blank document). (d′) Hold although the predecessor had no listener → the page's `fetch` issued during recovery stalls until
  the recovery bound (then `403`) where the baseline answers it at once with the baseline headers → RED. (d″) Apply a reply that carries the predecessor's `RoleGeneration` → the response carries the predecessor's header after the move → RED. (d‴) Remove the count bound → the held count exceeds the constant at the readback → RED. (e) Skip the round
  trip for `fetch`/XHR → the listener's header is absent from the `fetch` response → RED; separately round-trip pass-through contexts → round-trip count > Host-served count → RED.
  - **Single fault:** Process loadURL before the prior registration.
  - **At-risk precondition:** The registered listener precedes the first compat load in the original FIFO.
  - **Expected RED:** The first document lacks the app's inline-script policy.

### AC-16: Baseline CSP cannot be relaxed

Original row: 456.

- **Given:** The listener returns a permissive CSP, or overrides `Content-Type` to `image/svg+xml`/`application/xhtml+xml` (until B13 lets a compat role register a listener, a keld-wv harness stub answers `HeadersRequested`; a schema-1 boot refuses the registration typed, §4.5)
- **When:** Apply the listener's stated CSP and Content-Type overrides.
- **Then:** The baseline is emitted as its own header on **every `DOCUMENT`-context response** regardless of `Content-Type`; a remote script the baseline forbids stays blocked; in-root scripts load under a baseline written with `'self'` or nonces (AC-25; hashes UNTESTED; cross-directory `'self'` is P4, §10 Q5). Pass-through subresources carry no
  Host header, so the document's policy is the one enforced on them; Host-served `fetch`/XHR responses carry no baseline CSP (a CSP header on a non-document response has no effect on the page).
- **Negative control:** Emit the baseline only for `text/html` → an SVG document served with the app's permissive CSP runs the forbidden script → RED.
  - **Single fault:** Emit the baseline CSP only for text/html.
  - **At-risk precondition:** The SVG document is served with the app's permissive CSP.
  - **Expected RED:** The forbidden SVG script runs.

### AC-17: Hardlink authority read-back (C4)

Original row: 457.

- **Given:** The fixture plants ≥ 1 in-root file with `nlink > 1` whose other name is outside the root
- **When:** Read back link authority and exercise role-token writes.
- **Then:** (a) served (AC-3); (b) for every delivered file (Host-served or passed through) with `nlink > 1`: a write attempt on the linked object under **each admitted role token** (Strict; the Legacy forfeiture printed instead of claimed) is denied (KEL-254 AC-8 class) and the per-file DACL read-back shows no role write grant (AC-7 extension);
  (c) the owner's paired control: the Strict role attempts to **create an entry inside the admitted root** and is refused (KEL-254 app-role isolation on Windows). At-risk = multi-link delivered files; 0 → rule not exercised (fixture MUST plant one).
- **Negative control:** Grant the Strict role write on the linked object → read-back detects, the control writes → RED. Separately grant it create on the root → (c) succeeds → RED.
  - **Single fault:** Grant a Strict role write on the linked object.
  - **At-risk precondition:** The fixture has an in-root linked file and the role-token control reaches it.
  - **Expected RED:** The read-back detects the write grant and the control writes.

### AC-18: Zero bytes on refusal (C5)

Original row: 458.

- **Given:** AC-3's refused cells, elevated ETW Kernel-File session
- **When:** Observe the refused request cells with elevated ETW.
- **Then:** No open of the outside sentinel by `msedgewebview2.exe`; for parser cells the Host opener count is 0; for opener cells bytes read is 0 (the opener returns a handle to the reparse point itself and reads nothing). ETW NOT RUN → INFERRED-strength, printed.
- **Negative control:** AC-3's NC → ETW shows the renderer's own open → RED.
  - **Single fault:** Apply the AC-3 negative control at the deciding rule.
  - **At-risk precondition:** The refused cells run under the elevated ETW Kernel-File session.
  - **Expected RED:** ETW shows the renderer's own open.

### AC-19: Non-`file:` requests never reach W3

Original row: 459.

- **Given:** The page fetches `https://` (policy-allowed) and loads `data:`/`blob:`
- **When:** Issue the policy-allowed HTTPS and data/blob loads.
- **Then:** **Structural**: the `file:*` filter never raises WRR for them — new probe cell: `https` request with WRR event count 0 and Host response count 0; the policy owner's rules apply unchanged.
- **Negative control:** Register `*` instead of `file:*` → the `https` request raises WRR and sits behind the UI thread → RED (count ≠ 0).
  - **Single fault:** Register the star filter instead of file:* .
  - **At-risk precondition:** A policy-allowed HTTPS request is issued.
  - **Expected RED:** The HTTPS WRR count is nonzero.

### AC-20: P1 performance gate (§9)

Original row: 460.

- **Given:** Before T2 merges
- **When:** Collect the prescribed paired-arm performance receipt before T2 merges.
- **Then:** **Probe status (E13/E14): FAILED, carried to T2.** r9's dynamic handler failed (c) on a real Vite application (E13, +6.2–8.5 % per document). The chosen `hsoz` passed (c) once (E14 follow-up 7) and failed (a), (b) and (c) in the pre-registered four-block replication (follow-up 8: (a) +3.71 % [+0.69, +6.48], (b) +9.01 % [+4.70, +11.83],
  (c) doc0 upper +8.55 %, doc2 +7.92 %), while the hold's own cost (`hsoz` − `hso`) was small and sign-unstable across sessions and the session's baselines ran above E12's (draw.io `e` +9–11 %, modules `hsm` +6–11 %); `hso` vs `hsm` itself reversed from E12's −2 % to +6.78 % (B8 reopened). No waiver is claimed from probes; the T2 gate below decides
  on the implementation. **Measured (E8–E12):** `hs` +3.54 % [+1.16, +4.68] vs `e` on draw.io (E10); modules: `hsm` 158.5 ms vs `eaf` 206.6 ms, paired −40.9 ms (E11). E12, `hso` + hold: with `WebResourceResponseReceived` always registered (`hsoh`) (a) draw.io +1.65 % [+0.59, +2.82] **PASS**, (b) modules +5.72 % [+1.77, +9.53] vs `hsm` **FAIL** (the
  handler's registration costs +11.1 ms [+4.7, +18.4]; the hold +0.3 ms); with the handler registered only while holds exist (`hsod`) (a) +0.67 % [−1.65, +2.43] **PASS**, (b) −1.51 % [−5.53, +1.23] **PASS** — but (b) is a **zero-hold** workload, so it never paid for the handler. Per-request NCs passed in every block. **Gates at T2**
  (implementation; the production baseline CSP once P4 settles it, else AC-2's test-only header policy; the application's preload once W1 (#1307) can run it, so real `fetch`/XHR demand is in the census — W1's route D needs T2's loading path (W1 §4.6a), so a T2 receipt without the preload records its absence and T7 re-runs the gate with it; pooled
  ratio-of-medians CI upper bound, with a pre-registered per-request NC in each block): (a) draw.io, chosen design vs `e` ≤ +5 %; (b) module workload vs `hsm` ≤ +5 %; **(c) a realistic module application — Vite output: modules and `crossorigin` CSS Host-served, images and fonts passed through and held, across several documents — chosen design vs
  `hso` (no hold) ≤ +5 %, with holds per document and peak live handles reported**. Every gate block also runs an **A/A arm** (the comparator twice under two labels) and reports each block's baseline median against E12's; n is fixed in the pre-registration; if the A/A CI exceeds ±2.5 %, the gate is re-run once with n doubled, and a second miss is
  INCONCLUSIVE and goes to the owner. E14's (a)/(b) A/A intervals fail this rule, so E14 is indicative only. Any bound exceeded → a written waiver (arch 01 §5) or a design change before merge. STA occupancy and the longest single STA block are reported. Unmeasured as well: arm (f) (S1 round trip, B13) and the product-boot clock.
- **Negative control:** Single arm, no arm (e), no negative control, or paint measured from `NavigationCompleted` → validator RED.
  - **Single fault:** Omit arm e.
  - **At-risk precondition:** The performance receipt is submitted for the T2 gate.
  - **Expected RED:** The receipt validator rejects the omitted baseline arm.

### AC-21: Receipt

Original row: 461.

- **Given:** A Windows acceptance claim
- **When:** Submit the Windows acceptance receipt.
- **Then:** Runtime string, OS build, head, admitted-root mode, per-AC counters, at-risk counts per deciding rule, each RED output, "rule not exercised" rows, UNKNOWN cells (§3 AC-23).
- **Negative control:** Missing fields or a zero-failure row without its at-risk count → validator RED.
  - **Single fault:** Omit the at-risk count from a zero-failure row.
  - **At-risk precondition:** A Windows acceptance claim includes the zero-failure row.
  - **Expected RED:** The receipt validator rejects it.

### AC-22: Non-discriminating controls recorded, not counted

Original row: 462.

- **Given:** Probe N1 (only a dedicated worker was attempted; shared/service workers untested), N3, N6 (compared constants; no CDP result replayed), the exclusive-lock oracle (empty at-risk set); AC-5's double-decode mutant; AC-6's (c′) double fault (scored at the association audit, labelled, never counted as a single-fault kill)
- **When:** Record and score the listed historical non-discriminating controls.
- **Then:** Each reads **rule not exercised** and contributes nothing to scores; N6's claim is replaced by AC-11 (ii).
- **Negative control:** Count any of them → validator RED.
  - **Single fault:** Count a listed non-discriminating control.
  - **At-risk precondition:** The source marks the control non-discriminating or unexercised.
  - **Expected RED:** The receipt validator rejects counting it.
