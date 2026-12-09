# GH-1185: Settled evaluation and custody (1/1)

Part of: [index](index.md)
Owns: Original lines 1641–2019; Settled evaluation and custody

## 4. Design: Settled evaluation and custody (1/1)

### 4.7 Settled `executeJavaScript`

Flow (Windows): Bun `webContents.executeJavaScript(code, userGesture)` → facade waits for
`did-stop-loading` if loading (T4's native producer, §4.6; T3 lands after T4, §6) → control message with `(correlation, role generation)` →
`keld-core` checks the role generation and posts `AppWindowCommand::Eval` → `keld-wv`:

1. **Context binding (mandatory), one clock.** `Runtime.enable` is on from create; the
   Host registers the `executionContextCreated` / `executionContextDestroyed` /
   `executionContextsCleared` receivers **before** calling `Runtime.enable` (the probe
   registered them after, `main.rs` L1090–1119, so the initial event's arrival order is
   UNVERIFIED and nothing below depends on it). **Binding (r13, 0monish 4423613626 re-review: URL
   equality cannot separate two same-URL documents).** No documented datum joins the two
   clocks: `ContentLoading` carries `IsErrorPage` and `NavigationId` only (`bindings.rs` L7325),
   `NavigationStarting` no CDP identifier (L23632), and CDP's `Page.frameNavigated` (`loaderId`,
   `url`) and `Runtime.executionContextCreated` (`uniqueId`, `auxData.isDefault`,
   `auxData.frameId`) no WebView2 `NavigationId`; whether that id equals any Chromium identifier
   is undocumented (UNKNOWN). The Host also enables `Page` and keeps a **CDP slot**, reset only
   by CDP events (a main-frame `frameNavigated(L)` replaces it; `executionContextsCleared` empties
   its candidates): the latest main-frame loader `L`, the STA turn in which it arrived, and the
   default main-frame contexts created after it; and a **WebView2 slot**: the `G`, `Source` and
   `NavigationId` of the latest `ContentLoading`. A G-change clears the bound pair and the
   WebView2 slot, never the CDP slot. `(G, ctx)` binds only when all of these hold:
   (a) **transition gate** — the STA's open-navigation record is empty (§4.3: the one owner state
   the hold key also reads; open from an admitted top-level cross-document
   `NavigationStarting(n)` until `ContentLoading(n)` or `NavigationCompleted(n)`);
   while one is open nothing new binds, and an existing pair stays usable for its own document
   until a member of the G-change set clears it;
   (b) **fresh loader** — `L`'s `frameNavigated` reached the STA **after** the handler of the
   `NavigationStarting(n)` whose `ContentLoading(n)` minted `G` returned; a loader seen earlier is
   never a candidate for `n` (INFERRED causal order: Microsoft documents that a cancelled
   navigation leaves "the content of the current page … intact", so `n` cannot commit before
   that handler decides);
   (c) **uniqueness** — exactly one fresh main-frame loader for `n` and exactly one default
   main-frame context under it;
   (d) **URL check** — `L.url` (CDP excludes the fragment; `unreachableUrl` for an error page) is
   parsed-equal to `Source` without its fragment. URL equality is a consistency check, never
   the correlation.
   A failure of (c) or (d) puts `G` in `TerminalAmbiguous(G)` (phases below); a failure of (a)
   or (b) only delays binding. `Runtime.evaluate` is never dispatched to an unverified pair. Two
   premises are **not** detected by this rule and gate T3 (B17): Q23 (a default context created
   after `frameNavigated(L)` belongs to `L`, including after a process swap) and the **lag
   premise** (no main-frame `frameNavigated` of an earlier commit reaches the STA after a later
   navigation's `NavigationStarting` handler returned). If either is refuted, or unmeasured when
   T3 is ready, binding is withheld and `executeJavaScript` is a typed capability refusal on
   Windows — blocker B17, not a silent fallback. **Unbinding:** `executionContextDestroyed`
   or `executionContextsCleared` for the bound `ctx`, and **every member of the one
   G-change set** — page replacement commit (#1192 L108), the Host load's +1 before the
   engine call (L110), that attempt's commit (L111), an uncorrelated replacement (L114), and
   any further +1 #1192's owner admits for Windows (W1 r9 proposes three, B7 ix) —
   clear the pair; it is complete again only after the next `ContentLoading`/created
   pairing. The same set drives step 4's retirement, so a back/forward-cache restore that
   re-creates `ctx₁` cannot pair with a stale G (the pair was cleared at the commit that
   evicted it; Q14 census). **Phases (r13, 0monish 4425565080; one owner,
   the `keld-wv` STA).** At dispatch the Host reads one per-webview phase:
   - `Bound(G, ctx)`: dispatch with `uniqueContextId: ctx` (steps 2–4).
   - `AwaitingContext(G)`: entered at every G-change and when the bound `ctx` is destroyed or
     cleared, unless an ambiguity rule fired. The Host sends **nothing** to CDP and returns a
     typed `NoDocumentContext(G, s)`, `s` being the phase sequence (below). The **facade**
     converts it into one bounded wait (not a tight re-dispatch: Electron's own wait returns
     immediately when the frame is not loading, `web-contents.ts:44-45`, which would livelock
     here). Settle frames and control records are not ordered against each other (step 4
     rejects a shared FIFO), so a `context-bound` posted after the reply can arrive first. The
     facade therefore keeps the `(G, s)` with the highest `s` among the `context-bound` and `context-refused` events it
     has seen, and the wait ends at once when that `s` is greater than the reply's, otherwise at
     the first such event with a greater `s`: `context-bound` → one re-dispatch, whose outcome is
     final (a second `NoDocumentContext` settles; it never waits again); `context-refused` →
     settle `DocumentReplaced`; the bound → settle `NoDocumentContext`; window death → every
     waiter settles once. The sequence, not `G`, is compared: an unbind by
     `executionContextDestroyed` enters `AwaitingContext` without a G-change (AC-12 c), and an
     earlier `context-bound` of the same `G` must not end the wait. Because nothing was sent,
     the re-dispatch is the script's first and only execution, in the document current when it
     runs — Electron's semantics for an eval issued during a load, which AC-12 (b) requires across
     a G-change (NC7); it is never a replay. T1 entry: such an eval may run in a later remote
     document if the page navigates meanwhile, as Electron's would.
   - `TerminalAmbiguous(G)`: (c) or (d) failed for `G`. `DocumentReplaced` at once, no wait; the
     Host emits `context-refused(G, s)` on entry and never `context-bound` for `G`; the next G-change
     moves to `AwaitingContext(G′)`.
   - `AttemptFailed`: a Host attempt failed or was cancelled (#1192 L112); `DocumentReplaced` at
     once until the next admitted load's G-change (below); the Host emits `context-refused(G, s)`
     on entry. (Named apart from #1192's
     `FailedClosed` document phase, in which step 2 still evaluates a remote or non-entry
     document.)
   - `Destroyed`/`Exhausted`: refused (step 2), no wait; every waiter settles once.
   **Phase sequence:** `s` increments on every phase entry and belongs to the same STA state;
   it is the only ordering token the facade compares, and `context-bound` carries `(G, s)` too.
   The application sees `NoDocumentContext` when the bound elapses or when the single
   re-dispatch meets `AwaitingContext` again; window death settles with step 2's refusal. After a Host
   attempt fails or is cancelled (#1192 L112, FailedClosed), the pair is **not rebound** to
   the surviving engine document: evaluations are refused with the typed `DocumentReplaced`
   outcome (not `NoDocumentContext`, so the facade does not wait) until the next admitted
   load binds a new pair (refuse, not rebind — the revoked document has no authority and W1
   applies `onLoss`). Stated divergence: Electron evaluates in the still-current document
   after a failed `loadURL`; Keld refuses until recovery (T1 entry). An eval whose `G` is old but whose `ctx` is new cannot be formed, so no
   script runs in a document that is then rejected (`G_old, ctx_new` was the r2 defect: side
   effects in the current document followed by `DocumentReplaced`, which for the pinned
   application means an irreversible migration mark).
2. **Generation capture.** `G` is the bound generation, whatever the phase (`Live`,
   `FailedClosed` for a remote/non-entry document): Electron evaluates in the current
   document regardless of IPC eligibility. Only `Destroyed`/`Exhausted` and step 1's phases
   `TerminalAmbiguous` and `AttemptFailed` refuse; `AwaitingContext` returns `NoDocumentContext`.
3. `CallDevToolsProtocolMethod("Runtime.evaluate", { expression, awaitPromise: true,
   userGesture, allowUnsafeEvalBlockedByCSP: false, uniqueContextId: ctx, objectGroup:
   <correlation id>, serializationOptions: { serialization: "deep", maxDepth: <codec depth
   bound> } })`, followed after settlement by `Runtime.releaseObjectGroup(<correlation id>)`
   on every path (deep mode binds a remote object for each object result and a rejected
   error is wrapped by id, `injected-script.cc` L640–648, L1181–1200; without the release they
   live for the document). The Host parses **only CDP failure envelopes** (`code` **and exact
   `message`**: `InvalidParams` "uniqueContextId not found", `v8-runtime-agent-impl.cc` L232,
   and `-32000` "Execution context was destroyed." map to `DocumentReplaced`; `-32000` with
   "exception during deep serialization", "Cannot find context with specified id" or
   "Promise was collected" map to typed `EvalFailed` with the text); a **success body**
   (`result` plus `exceptionDetails`) is forwarded to the facade unparsed and opaque.
4. **One local eval state machine; delivery is the transport's final admission (r14, Q25
   resolved).** Each correlation is `Pending → Retired | Settled`, owned by the `keld-wv` STA;
   the transition is taken exactly once. **Retire:**
   in **every** STA turn of step 1's one G-change set — page replacement commit (#1192
   L108), the Host load's "+1 before the engine call" (L110), that attempt's commit (L111),
   an uncorrelated replacement (L114) — every `Pending` correlation whose `G` **differs from
   the new `G`** becomes `Retired` and **one** rejection (`DocumentReplaced`) is posted for
   it (a G₁ entry can therefore never outlive G₂→G₃); on `Exhausted` and `Destroy`, where
   `G` does not change, **every** `Pending` entry is retired; an attempt fail/cancel (L112)
   changes no `G` and retires nothing, but the pair stays unbound (step 1: refuse, not
   rebind).
   `Retired` entries are owned by their outstanding CDP callback and freed when that
   callback fires or the webview dies (bounded by the in-flight count, no tombstone ledger —
   #1192's "no unbounded tombstone ledger"); until freed they **count against
   `MAX_PENDING_EVALS`** (a back/forward-cached context may never call back). **Settle:**
   the CDP completion handler settles iff the entry is still `Pending`; a `Retired` entry is
   freed without a post. `Settled` is **local settlement only**: it posts one settle record
   carrying the dispatch's eval ticket and authorizes no delivery by itself.
   **Eval ticket (r16; the #1192/#540 owner's B21 decision 2, [#1311 6532409232](https://github.com/gyldlab/keld/pull/1311#issuecomment-6532409232)).**
   At dispatch (step 2) the Host mints **one immutable eval ticket**, held in the one bounded
   correlation ledger below; it replaces r14's four-field stamp subset (WebView lifetime, `G`,
   role generation, correlation), which the owner found insufficient as a stand-alone ticket.
   It carries: the exact `WebViewId` **and** its native lifetime/instance (not a generation
   number alone); the one checked native `G`; the original role identity/owner, its
   `RoleGeneration` and the actual authenticated app-link incarnation (not numeric generation
   equality alone); the correlation and the original Bun caller/window ownership, whose one-time
   pending/terminal disposition the ledger holds, since the ticket is immutable; and a
   **dispatch-time native attestation** that the main-frame
   CDP `uniqueContextId` and loader of step 1's `Bound(G, ctx)` belonged to that WebView and
   `G` — evidence attached to the ticket, not another document mint. The attestation stands
   only on B17's proof of Q23 and the lag premise; without that proof nothing is dispatched
   (step 1). #1192 L141's app-IPC eligible-document bit, app-realm token and live
   app-world/frame/controller proof are **excluded**: this is a Bun-requested Host eval result,
   not a renderer-originated privileged `el:` dispatch, and step 2 makes qualified remote and
   `FailedClosed` documents evaluable. Page-supplied stamps are never accepted, and an equal URL
   is never document identity.
   **One ticket type (r17, W1 r13 `e9b95d0c`; no B21 change).** This is the eval use of W1's one
   `AdmissionTicket` (#1307 §4.4), not a second type: `view`, `lifetime`, `generation`, `role`,
   `role_generation`, `link`, and `work` = `TicketWork::Eval { correlation, caller, attestation }`.
   It is captured on the STA through the opaque fence handle keld-core lends each view at creation
   (`view.admission`; keld-wv cannot name `PrimaryRouterHandle`, `crates/keld-core/Cargo.toml:26`).
   The same owner and fence serve W1's renderer use, `TicketWork::Renderer`, which is W1's and is
   proposed to the owner under W1 Q14: B21 names the eval use only. If Q14 is refused, W1 needs its
   own ticket type over the same fence and nothing here changes. Uses differ in one outcome: W1's
   draft answers a refused `try_send` with a refusal terminal, while the eval use waits (below).
   **Admission owner and linearization (r16; decision 1).** The handoff owner is the Rust Host's
   primary app-link outgoing writer, `keld-core::app_session::PrimaryRouterHandle` for the
   current `ActivePrimaryGeneration` (`app_session.rs:5851`, `:5946` at `457a9c3b`), integrated
   with #540's one bounded credit ledger and one ordered primary-link writer, through a **new**
   nonblocking entry point `PrimaryRouterHandle::try_admit_eval_settle(ticket, outcome)` (or an
   equivalent method on that owner; T3 records the name). **It does not exist at the pin:**
   `window_router::write_payload` (`crates/keld-core/src/app_session/window_router.rs:77`) calls
   `keld_ipc::link::write_frame` (`crates/keld-ipc/src/link.rs:835`), which writes the socket and is not
   a nonblocking admission gate, and the Bun-side `@keld/kipc` `WriteQueue` is the opposite
   direction. T3 reuses and refactors the existing Host primary writer: no second socket writer,
   no parallel FIFO. A settle record is **handed off** only when, in **one short synchronized
   admission transaction**, that owner (i) verifies the exact original authenticated role/link
   and the ticket; (ii) checks the authoritative native #1192 WebView lifetime, the current `G`
   and the role-retirement state; (iii) reserves #540's direction-appropriate record, byte and
   CONTROL/DATA capacity; (iv) `try_send`s the owned frame into the **final bounded per-link
   writer FIFO**; and (v) commits the correlation's one terminal disposition in the ledger **iff
   that enqueue succeeded**, an infallible in-memory write inside the same fence (r17, review
   4429148703; the owner's text orders commit then `try_send`, see B21). A failure at or before
   (iv) is **not admitted**, commits no terminal and has no attempted socket write; an earlier
   Core/UI channel enqueue or the STA's `Settled` mark does not count. The STA's **effective** G-change (every
   member of step 1's G-change set, `Exhausted` and `Destroy` included) and the runtime owner's
   effective Bun-role retirement **update the same admission fence synchronously, before they
   report retirement**; neither relies on a later `DocumentRetired` control or a mirror. Writer
   admission and either revocation therefore have one real total order. The fence is a short
   shared guard or serial gate over the existing owners' live state — not a separately minted
   `G` and not a stale cache — and is **never held** across socket I/O, a callback, blocking
   Guard or Bun work, or an awaited queue slot; the `try_send` and the credit reservation are
   bounded and nonblocking; the one socket writer and #540's reserved CONTROL progress are kept;
   the first of W1 T2b or T3 to land defines one lock order with `PrimaryRouterHandle.current`, the
   existing shutdown transition and the native view lifetime. **If this cross-thread synchronized gate cannot be
   implemented, B21 stays blocking; two unsynchronized prechecks are not a substitute.** After
   admission the frame may finish writing later on the original link, and the write can still
   fail: "no app-link write when revocation wins" means **no fresh writer admission after
   revocation**, not that the OS rolls back an admitted frame.
   **Failed enqueue (r17).** Rust's `try_send` returns the frame in `TrySendError::Full` or
   `Disconnected`. **`Full`** (and a reservation refused at (iii)) on a **value-bearing** record: not
   admitted, no terminal, any reservation released inside the fence, no socket write, and the entry
   stays `Settled`. #540's sequential profile keeps 1 DATA record per direction (`gh540` L486), so
   with two settled evals this is the ordinary path, not a fault. The attempt registers its ticket
   as a waiter inside that fence, and this owner wakes waiters after a FIFO slot or credit frees, so
   a slot freed during the transaction wakes it. A G-change, role retirement, `Exhausted` or
   `Destroy` that covers a waiter wakes it from its own fence update, because no later drain may
   come (a retired link never drains). Admission is re-attempted only for that same ticket, only on
   such a wake, and re-runs the whole fence, so a revocation that won meanwhile decides the outcome
   and a terminal already committed ends the attempt. Waiters are bounded by `MAX_PENDING_EVALS`;
   there is no spin, no timer, no second queue, and nothing moves to CONTROL. A **framework
   terminal** uses reserved CONTROL and does not wait: with that lane exhausted, #540's fail-closed
   link retirement applies (decision 4). **`Disconnected`** (the writer is gone): the correlation closes
   route-retired, `NotDispatched` **only if no write of this frame was attempted**, which the
   returned frame proves; the reservation is released inside the fence (nothing was dispatched, so
   this is no optimistic refund); #540's fail-closed link retirement applies; never a successor.
   A writer that dequeues the frame before (v) runs changes nothing: (v) cannot fail, and the
   writer's failure path takes the fence, so it orders after the commit.
   **Other fallible steps (r17, class sweep).** A synchronous `CallDevToolsProtocolMethod` failure
   leaves a minted ticket with no CDP callback to own it: in that turn the STA posts one `EvalFailed`
   record with no page text, admitted under the value-bearing rule, so a G-change in between makes
   it `DocumentReplaced` and decision 3 gains no third framework-terminal class. A settle or retirement post that fails
   (`EventLoopProxy::send_event` returns tao's `EventLoopClosed`) means the loop is gone: the
   correlation closes through window death, route-retired, `NotDispatched`, so `Settled` cannot
   outlive the loop. A failed `Runtime.releaseObjectGroup` is recorded, not retried; those objects
   live until their document dies.
   **Record kinds (r16; decision 3, which limits #540 §4.9 for this outcome class).** #540 §4.9
   (#1122 `d9211a96`): "Revalidate role and document under the same queue owner on **every**
   enqueue, including delayed core results." For eval outcomes that means original-document
   provenance on **every** record and current-document eligibility on **value-bearing** records
   only. Every record is admitted only when its ticket's original role/link identity and its
   exact per-document and correlation provenance (`WebViewId`, lifetime, original `G`, one-time
   ledger ownership) verify; a foreign, duplicate or future correlation is never a success and
   frees no credit. **Value-bearing** records — the resolved value **and** every page- or
   CDP-derived error: a rejected Promise's details, a throw, `exceptionDetails` and every
   `EvalFailed` carrying CDP text (step 3) — also require the **current live `G`** to equal the
   ticket's at admission; an `EvalFailed` label never bypasses that check. An obsolete
   value-bearing record becomes exactly one framework `DocumentReplaced` if the original role is
   still live. **Framework terminals** carrying no page value — the STA's `DocumentReplaced` on
   retirement and a proven role/route-retirement disposition — do not require `original G ==
   current G` (a post-revocation rejection must stay deliverable) but do require the original
   `G`/correlation ledger binding, a valid retirement reason, the original role/link still live
   if a frame is to be written, and first-terminal-wins; they carry no G₁ JS payload, no
   page-derived text and no authority for G₂. Producers: a `Pending → Retired` entry's
   `DocumentReplaced` comes from the STA; a `Settled` value-bearing record suppressed at the
   writer gets its `DocumentReplaced` from the writer. **One bounded shared correlation
   ledger** makes the two mutually exclusive, and a duplicate or late CDP completion never
   reopens a correlation. #540's distinct CONTROL capacity is kept: a JS value is never
   classified as CONTROL to evade the DATA quota, and the wire owner records the exact eval
   record kind before T3 (B21). r14c's rule that terminal records are "admitted under the role
   check alone" is **withdrawn**: as written it would admit foreign or duplicate terminals.
   **Terminal mapping (r16; decision 4, with its transport-certainty limits).** One logical
   terminal decision per correlation:
   - **Admission won** (before G₁'s revocation and before the role retired): the late-observation
     rule below.
   - **G revocation won before admission, original role still writable:** the value-bearing
     `Settled` record is suppressed and the writer generates **one** `DocumentReplaced`; for an
     entry still `Pending`, the STA produces that one rejection, not the writer.
   - **Role retirement won before admission:** no write to the dead role or its successor. The
     correlation is logically closed as route-retired through #540's canonical
     link-retirement/first-terminal-wins path, `NotDispatched` **only if the writer can prove no
     write was attempted**. No on-wire terminal is promised to a retired or disconnected Bun
     process. #540's `TerminalDisposition::RouteRetired { certainty }` (`gh540` L249, L259–269
     at `d9211a96`) is defined for `Deliver` transport operations and is **not** repurposed as an
     eval-settle wire variant without the protocol gate; the W3/#539 wire integration uses its
     reviewed outcome vocabulary (§8 wire gate).
   - **Write attempted, partial, or outcome unprovable:** `OutcomeUnknown`, never
     `NotDispatched`; the original link is poisoned and retired after partial-frame loss, nothing
     is replayed, no quota is refunded optimistically and charges are kept until owner-observed
     quiescence (#540 §4.8: "No replay, optimistic refund or unhandled internal rejection"; its
     error table, `gh540` L605: "WV-013 outcome unknown; retire poisoned stream; no replay").
     WV-013's uncertainty meaning is kept where the approved eval error surface can represent
     it; otherwise the canonical IPC link-loss terminal and the error-registry owner (B5)
     determine the caller-visible typed code. WV-013 itself is **not** promised to be sendable on
     a broken socket.
   - A full CONTROL lane never silently drops an authoritative retirement; #540's fail-closed
     link retirement applies.
   "Exactly one" means one **logical** terminal decision per original correlation and **at
   most one** terminal wire result on a live link — not one guaranteed delivered frame after EOF
   or role death.
   **Late observation (r16; decision 5).** If the authenticated admission won before G₁'s
   revocation and before the role's retirement, the result stays a G₁ result for the original
   role and correlation. If its complete write also finished before either retirement, the
   original Bun caller may observe it after G₂ commits — an already dispatched G₁ result, never
   a delivery to G₂. If admission won but the socket write was still in flight when a
   retirement occurred, it may finish on that original link **or** end `OutcomeUnknown`; no
   certain delivery, rollback or replay is asserted. No successor-role retarget, no G₂ relabel
   and no G₂ world or page effect is allowed.
   **Blocker B21 — owner decisions RECORDED (r16), implementation still blocking.** The five
   decisions above are the owner's ([#1311 6532409232](https://github.com/gyldlab/keld/pull/1311#issuecomment-6532409232)); recording them
   implements and qualifies nothing. r17 refines the order of steps (iv) and (v) and asks the owner
   to confirm it (B21). T3 is **DO NOT MERGE** until `try_admit_eval_settle` (or its
   recorded equivalent) is implemented and reviewed, the #539/#540 wire and error-owner
   integration passes, real-Windows AC-11 (v)–(viii) negative controls pass and the owner confirms
   that order (§10 B21).
   **Superseded, stated plainly.** r12 and r13 made the STA's `Pending → Delivered` transition
   the handoff and rejected any downstream re-check. The owner overruled that: the STA mark is
   local settlement, and a delayed Core/transport send that has not crossed the final admission
   when revocation or role retirement wins is suppressed. **Still rejected:** a facade-only
   generation guard (a second generation owner in another process); keeping the entry
   cancellable until the facade acknowledges receipt (a cross-process acknowledgement and a
   second state owner); a second document counter or an unbounded tombstone ledger; a forced
   common FIFO for settle and navigation records (#1192 L145 keeps four bounded independent
   CONTROL records, and L63 lists "control deadlocks behind DATA" as a failure; the one final
   per-link writer FIFO above is not that, since it keeps #540's reserved CONTROL capacity). The
   **role** axis stays with KEL-75/KEL-143's existing retirement of role-bound correlations,
   whose effective retirement updates the admission fence (decision 1). Capacity: pending
   evals per window are bounded (`MAX_PENDING_EVALS`, a typed refusal when exceeded; the
   number is set with the #540 owner, §10 B11; an entry counts from its ticket until its terminal
   and its one `Runtime.releaseObjectGroup` completion, so it also bounds outstanding CDP calls
   and drain waiters) because a never-settling script
   (`new Promise(r => window.done = r)`) holds its entry until retirement; Electron has no
   such bound (documented divergence).
5. Counters for every eval AC: the STA's settle-post audit (a `profile-test-hooks` read of the
   settle records the STA posts per correlation) scores the STA's own rule, because the writer's
   revalidation can suppress a stray G₁ success record before any facade sees it (AC-11, r14c);
   r16 adds, at the admission owner (`profile-test-hooks` readbacks), the correlation ledger's
   terminal state per correlation, the exact first socket write per correlation (none, partial,
   complete), the native `G` and role/link incarnation read inside each admission transaction,
   and one monotonic fence sequence recorded by the writer at admission and by the STA and the
   role owner when they report retirement; with the page oracle's G₁/G₂ nonces they score zero
   G₂ effects (no G₁ value, error text or authority in a G₂ document or world, no
   successor-role frame);
   the **Bun facade** (another process) counts settle frames per correlation (≤ 1) as defence in
   depth. In AC-11 and AC-12 fixtures, whose scripts return a page-side
   nonce, it also asserts that every payload carries the nonce of the document its eval was
   dispatched in (for AC-12 (b), the re-dispatch's document). Step 4: a G₁ result may reach
   its original caller after G₂ commits only when its writer admission won before G₁'s
   revocation and the role's retirement, and it is never a G₂ document's value; the facade's
   count is evidence, never a generation guard.

**Value transport — scored, recommendation to the GH-544/GH-540 owners (B3):**

Original table columns: Mechanism · Domain fidelity · CSP integrity (no codegen scope) · One codec · Host attack surface · Stability · Mean
- **Mechanism:** (i) `Runtime.evaluate` `returnByValue:true`
- **Domain fidelity:** 4 (JSON: `Map`/`Set`/`Date`/`-0`/`undefined` lost)
- **CSP integrity (no codegen scope):** 10
- **One codec:** 5 (JSON is a second format)
- **Host attack surface:** 10 (Host forwards text)
- **Stability:** 10
- **Mean:** 7.8

- **Mechanism:** (ii) `Runtime.evaluate` (`returnByValue:false`) → `Runtime.callFunctionOn(objectId, <generated #1190 encoder>)` → `releaseObject`
- **Domain fidelity:** 8
- **CSP integrity (no codegen scope):** **3** — correctly scoped: `innerCallFunctionOn` enables string codegen unconditionally (V8 L151) and the scope stays open across the call and its drained microtasks (L158, L188); the encoder calls page-patchable intrinsics (`Reflect.ownKeys`, `Object.getOwnPropertyDescriptor`, `sort`, `Map`/`Set` iterators —
  #1190 L155–157, L201–204), so **any** patched intrinsic or microtask, not only a Proxy trap, runs with `eval` allowed
- **One codec:** 10
- **Host attack surface:** 10
- **Stability:** 8
- **Mean:** 7.8

- **Mechanism:** (iii) `Runtime.evaluate` with `serializationOptions: { serialization: "deep" }`, **transcoded on the Host** into #1190 bytes
- **Domain fidelity:** 8 (Proxy → `{type:"proxy"}` without running traps, `v8-deep-serializer.cc` L339–341 ≈ Electron's `DataCloneError`; getters run under the page's intact CSP; typed arrays/ArrayBuffer/Error are type-only, L334–357 — a codec-owner domain decision)
- **CSP integrity (no codegen scope):** 10 (runs under `evaluate`; codegen only when the flag is true, L400–402)
- **One codec:** 6 (a second format, but absorbed on the Host)
- **Host attack surface:** **4**: the Host parses a page-controlled nested structure (depth/width/aliases) in Rust — exactly the attack surface #1190 V7 keeps off the Host
- **Stability:** 5 (experimental)
- **Mean:** 6.6

- **Mechanism:** (iv) `returnByValue:false`; primitives taken from the `RemoteObject`; objects via (iii) transcoded on the Host
- **Domain fidelity:** 8
- **CSP integrity (no codegen scope):** 10
- **One codec:** 6
- **Host attack surface:** 4 (same Host parsing for objects)
- **Stability:** 5
- **Mean:** 6.6

- **Mechanism:** **(v) (iii)'s `deepSerializedValue` forwarded Host-OPAQUE as bytes to the Bun facade, decoded there by a decoder the codec owner (#1190) owns**
- **Domain fidelity:** 8
- **CSP integrity (no codegen scope):** 10
- **One codec:** 7 (a second value format, but one owner — the codec owner — and no second encoder)
- **Host attack surface:** **10** (Host forwards opaque bytes exactly as V7 requires; the only Host-side rule is the existing frame bound)
- **Stability:** 5 (experimental; a removed option would surface in the self-test as a missing `deepSerializedValue`, AC-13)
- **Mean:** **8.0**


Means are over the five numeric columns. **Decision: (v).** (i) also has no codegen scope
and no Host parsing; the discriminators against it are domain fidelity (8 vs 4) and one
codec (7 vs 5), and against (ii) CSP integrity (10 vs 3). **Stated plainly: (v) does not meet
#1190 V4.** The deep serializer reads own enumerable properties through `value->Get`, so
getters **run** (`v8-deep-serializer.cc` L222, L257; a throwing getter is `-32000 "exception
during deep serialization"`), symbol-keyed and non-enumerable keys are silently dropped
(`ONLY_ENUMERABLE | SKIP_SYMBOLS`), cycles and aliases are represented rather than refused,
and `maxDepth` defaults to `kMaxInt` (`v8-runtime-agent-impl.cc` L301) — hence the
explicit `maxDepth` in step 3. Electron's structured clone also runs getters, so this is a
fidelity argument the codec owner weighs (B3/Q15), not a W3 waiver of V4. The codec owner
decides the decoder (deep-serialized → the #1190
decoded domain), the domain gaps to accept (typed arrays/ArrayBuffer/Error type-only) and a
bound tied to `MAX_FRAME_LEN` (16 MiB) rather than 4096 bytes (§10 B3). AC-10(g) is the
falsifier that separates (v) from (ii). Until recorded, AC-14 is blocked.

**Capability self-test (A13, AC-13)** runs in `create` after the controller exists and before
that webview's first `Navigate` (W2's factored controller build; `navigate_initial` for
schema-1, the first `loadURL` for compat windows), inside the `GuardInstalled` mint, within
`WEBVIEW2_STARTUP_BOUND`:
receivers registered, `Runtime.enable`, `1+1` by value, `Promise.resolve(3)` awaited, and
one `evaluate` with `serializationOptions: { serialization: "deep" }` whose result **must
contain `deepSerializedValue`** (a runtime that dropped the option would silently fall back,
crdtp L124–128; this is the only way the self-test can see it), and one **negative probe**:
`evaluate` with a **well-formed but unknown** `uniqueContextId` (a syntactically valid
`V8DebuggerId` that no context owns; a malformed string would instead yield "invalid
uniqueContextId", L227–229) must fail `InvalidParams` "uniqueContextId not found" (L232) — the binding AC-12 depends on is thereby shown to be honored, not ignored. It
does not depend on the initial `executionContextCreated` arriving before the first
`Navigate` (UNVERIFIED). The CSP flag: a self-test is **INFERRED possible** — inject a
`<meta http-equiv="Content-Security-Policy" content="script-src 'none'">` into the initial
`about:blank` through `evaluate`, then `evaluate("eval('1')")` with the flag false must
throw — and is a device cell until shown to work (§10 Q11); it is not claimed by this
revision. `Runtime.enable` also makes the engine serialize console arguments (page-
observable timing; T1 divergence) and its event volume is P1 arm (g).

**In-loop builds (r18r).** For a compat window this build runs inside Tao's callback. W2 at
`231a212a` D4 (L1040) arms one `PROFILE_LAUNCH_DEADLINE` at the build's start over controller
creation and reconciliation and states "These are the only pumps Keld runs inside a closure"; D6
derives `RELEASING_DESTROYED_BOUND` from that constant (L1042). Awaiting the self-test's CDP replies
in that build is a further in-closure wait that neither statement covers. The shape is the W2
owner's decision with W3's (§10 B13): (1) the self-test's waits run under the build's one deadline
and W2's D4 names them, or (2) the build only issues the probes and the view's first `HostLoad`
stays queued on the STA until their replies arrive, within `WEBVIEW2_STARTUP_BOUND`, and is refused
typed if any fails. Recommended: (2), which adds no wait inside the closure (INFERRED: the replies
arrive as STA callbacks after the build returns). Until decided, AC-13's in-loop cell reads blocked;
the schema-1 pre-loop `create` is not affected ("No Tao callback waits on that build", D4).
