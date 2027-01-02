# Spec: Trusted-page notification after Bun restart readiness

- Status: draft
- Tracker: GH-1098
- Owner: @0monish (exact contract approval pending)
- Updated: 2027-01-02
- Pin: 46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef

Related tracking: #517.
Publication: future implementation draft; documentation only. A merge approves no code.

## 1. Goal & non-goals

Tell an eligible application page once that a replacement Bun generation has reached communication readiness, without
exposing internal identities, reloading the page or implying success of an earlier request.

No automatic request replay, success acknowledgement, hung-handler liveness, reload, fake load/ready event or new
trusted-origin definition. The public notification has no arguments or data. Host routing metadata stays private.

## 2. Spec refs

- [Owning issue GH-1098](https://github.com/gyldlab/keld/issues/1098); current public owner decisions remain authoritative.
- [Owning requirements and direction](https://github.com/gyldlab/keld/issues/1098).
- [Approved request classification and resend rules](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/specs/gh1095-request-error-codes.md).
- [Native/page bridge and document lifetime](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-wv/src/wkwebview/macos_bridge.rs).
- [Host app-session generation/Ready owner](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-core/src/app_session.rs).
- [Generation filesystem recovery](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/specs/kel143-macos-generation-filesystem-recovery.md).
- [Renderer bridge invariant](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/specs/kel142-macos-renderer-bridge-api/index.md).
- [Trusted navigation spec, open and unmerged](https://github.com/gyldlab/keld/pull/1192).
- [App page reload and origin, open](https://github.com/gyldlab/keld/issues/1090).

Verified source baseline: The current native bridge owns webview, navigation generation, document nonce and request state.
Those identifiers are internal authority checks, not a public restart payload. GH1098 records the direction but still
requires a defined trusted-page predicate and an approved spec.

FACT, at the Pin:

- GH1095 is approved. It names this notification as the future `KELD-WV-012` restart trigger
  (`docs/specs/gh1095-request-error-codes.md:431-440`).
- `window.keld` exposes only a frozen `invoke` (`crates/keld-wv/src/wkwebview/macos_bridge.rs:299-300`). It has no
  listener facility. The approved KEL-142 scope excludes `window.keld.on`
  (`docs/specs/kel142-macos-renderer-bridge-api/index.md:45`).
- For original-preload documents, the Host already sends a private route state on app-process retirement and successor
  subscription (`crates/keld-core/src/app_session/compat_router.rs:816-896`;
  `packages/@keld/electron/src/preload-runtime.ts:1019-1030`). It is not a public restart notification. Its page-world
  DOM events are not authority.

The proposed contract below is future work. This publication changes no runtime boundary and grants no implementation or
predecessor approval.

## 3. Acceptance criteria

Where a negative control lists alternatives, run one fault per trial.

### AC-1: Deliver exactly once after Ready

- **Given:** An eligible trusted document surviving a Bun replacement.
- **When:** The new generation reaches the approved communication-Ready barrier.
- **Then:** Exactly one native notification is delivered and each currently registered listener is invoked once with zero arguments.
- **Negative control:**
  - **Single fault:** Trigger on process spawn or HELLO alone while the existing readiness barrier is held; any early callback fails.
  - **At-risk precondition:** Hold the existing Ready barrier while process spawn and HELLO can occur.
  - **Expected RED:** A notification before release or a non-unit delivery count fails.

### AC-2: Notify the trusted document only

- **Given:** One trusted and one untrusted/external document.
- **When:** The same replacement becomes Ready.
- **Then:** Only the trusted document receives the notice.
- **Negative control:**
  - **Single fault:** Authorize by page URL string, a page-provided flag, or the mere presence of window.keld; the external negative must observe zero native delivery.
  - **At-risk precondition:** Pair the real approved-source document with an external document and observe native delivery separately.
  - **Expected RED:** Any native delivery to the external document fails.

### AC-3: Keep the public notification empty

- **Given:** The published public notification.
- **When:** Inspected at the page boundary and its transport serializer.
- **Then:** The argument list/data is empty and contains no id, token, key, generation, counter or outcome field.
- **Negative control:**
  - **Single fault:** Add the current generation number or original request id; literal schema/byte inspection must fail.
  - **At-risk precondition:** Inspect both callback arguments and the literal published payload.
  - **Expected RED:** A nonempty argument list or added field fails the exact-shape check.

### AC-4: Keep the surviving page loaded

- **Given:** A page nonce and load-event count recorded before restart.
- **When:** The notice arrives.
- **Then:** The nonce is unchanged and no new load or initial-ready event is synthesized.
- **Negative control:**
  - **Single fault:** Reload the page or dispatch a fake page-load event to signal recovery.
  - **At-risk precondition:** Record the page nonce and load count before restart.
  - **Expected RED:** A changed nonce or new page-load marker fails.

### AC-5: Keep earlier request outcomes and handler counts

- **Given:** Pending requests with unknown or definitely-not-dispatched outcomes.
- **When:** Restart readiness is announced.
- **Then:** Each retains its own result and handler count; the framework performs zero automatic resends.
- **Negative control:**
  - **Single fault:** Resolve an old Promise as success or enqueue its payload on the new generation.
  - **At-risk precondition:** Hold old requests with unknown and definitely-not-dispatched outcomes before the Ready edge.
  - **Expected RED:** A changed old outcome or an extra handler entry fails.

### AC-6: Deduplicate the same generation and document

- **Given:** Duplicate Ready observations for one generation/document.
- **When:** Processed.
- **Then:** Only one notice crosses that native document boundary.
- **Negative control:**
  - **Single fault:** Deduplicate by event queue position only or reset the latch on each Subscribe callback.
  - **At-risk precondition:** Present the duplicate Ready observations with the same generation and document.
  - **Expected RED:** A second native crossing for that pair fails.

### AC-7: Drop notices whose lifetime ended before delivery

- **Given:** Navigation/destruction or another restart before native delivery.
- **When:** An old notice is dequeued.
- **Then:** The authoritative lifetime/readiness recheck drops it and records that internal disposition without notifying a successor document.
- **Negative control:**
  - **Single fault:** Match only the native window id or deliver an old queued notice into a new page with the same URL.
  - **At-risk precondition:** Force navigation, destruction or another restart while the original notice is queued.
  - **Expected RED:** A stale delivery or a missing internal disposition fails.

### AC-8: Do not replay historical readiness

- **Given:** Initial boot, a failed restart that never reaches Ready, or a document admitted after the relevant Ready edge.
- **When:** Callbacks are observed.
- **Then:** No historical restart event is replayed.
- **Negative control:**
  - **Single fault:** Emit on initial Ready, replay an old notice to a late subscriber, or keep an unbounded list of retired notices without delivering them.
  - **At-risk precondition:** Observe initial boot, failed recovery and late admission separately. For retention, drive successive replacements through the existing retirement barrier and inspect retained notices after each retirement.
  - **Expected RED:** An unexpected restart event fails the delivery check. A growing history of retired notices fails the separate retention check even with no unexpected callbacks.

### AC-9: Preserve listener removal and failure isolation

- **Given:** Registered, removed, repeated and throwing listeners.
- **When:** One valid notice is delivered.
- **Then:** Listener semantics match the approved contract, removal works and one throwing listener cannot corrupt native ownership or another listener.
- **Negative control:**
  - **Single fault:** Keep removed listeners alive across navigation or abort native delivery cleanup on a user exception.
  - **At-risk precondition:** Observe the removed and throwing listener cases under the approved facade behavior.
  - **Expected RED:** A removed listener call, lost independent callback or missing cleanup fails.

### AC-10: Keep native evidence scoped to the qualified engine

- **Given:** Each engine whose bridge and trust predicate are qualified.
- **When:** Results are published.
- **Then:** At least ten real hosted runs per arm include both positive and independent negative evidence; other platforms remain unqualified.
- **Negative control:**
  - **Single fault:** Promote a macOS result to Windows/Linux or replace native delivery with a fabricated DOM event.
  - **At-risk precondition:** Record distinct positive and negative native evidence for each engine arm claimed.
  - **Expected RED:** A promoted or fabricated receipt fails the evidence census.

## 4. Design

### 4.1 Trust is inherited from one owner

The shared navigation/preload owner supplies a native, current-document eligibility decision tied to the selected app source
and declared profile. This spec consumes that predicate only. A matching origin string, data attribute, DOM message or page
listener does not authenticate trust. If the prerequisite has no approved decision for an engine or document, deliver nothing
and report the lane unqualified.

### 4.2 Ready is communication readiness

Use the same existing Host barrier that permits new authenticated application calls after recovery, including required
generation binding and facade subscription. Process existence, token possession, HELLO or an observer log line alone is
insufficient. Record whether this is initial admission or a replacement using private Host state. The notification is an edge
for a currently ready replacement, not a permanent promise that the generation will remain healthy.

### 4.3 Proposed API and empty payload

Proposed public shape is window.keld.onRestartReady(listener: () => void): () => void. The returned function removes that
listener. Naming and exact export ownership require public API approval. The callback has zero arguments; no CustomEvent
detail or generation object is exposed. Existing generated event/transport owners allocate the event kind only after wire
review; public serialized data is empty. A new `window.keld` member revises the approved KEL-142 surface and needs that
owner's approval. Internal native routing may retain generation/document identity but never copies it
into page-visible data.

### 4.4 Exactly-once eligible delivery

At the Ready edge, enumerate current eligible documents from the native owner and enqueue at most one private notice per
document/generation. Recheck generation readiness and document identity at delivery. A generation that dies or a document
that navigates before delivery invalidates that notice; record suppressed/stale internally rather than reporting successful
delivery. The exactly-once promise applies to a Ready edge whose recipient remains eligible through delivery. A page admitted
afterward or a late subscriber receives no replay.

### 4.5 Bounded lifetime and listener semantics

Attach the delivery latch to the existing document record and current replacement generation. Coalesce duplicate observations
of the same edge; retire state with the generation/document. Do not keep a session-long list of all restarts. Page listeners
are owned by the current document and are released with it. `window.keld` has no listener facility today, so T-1 freezes
registration, removal, repeat and function-identity behavior before code.

### 4.6 Request outcomes stay independent

The callback cannot rewrite a pending request, certify rollback or initiate a framework resend. Applications may use it only
as an availability trigger allowed by the exact approved GH1095 contract; unknown outcomes remain unknown. A separate user
action or application idempotency policy is outside this signal. GH1097 deadlines remain independent.

### 4.7 Migration and platform seams

Reuse the existing Host route-state edge where it applies, and extend the page facade together after approval. Preserve original document nonce and
webview ownership, and make the first-boot exclusion explicit in the same state owner. Any generated wire extension follows
the common schema/version owner. Do not create a raw page-native endpoint or reclassify untrusted content to make an engine
pass.

## 5. Boundaries

Future work belongs to Core's recovery Ready owner, the existing native document event route and public page facade.
Trusted-origin policy, process restart, renderer load lifecycle and request-outcome schema remain separately owned. This
publication changes no runtime or policy.

This publication changes only `docs/specs/gh1098-trusted-page-restart-ready.md` and related grouped-PR/issue handoffs. Shared
architecture, policy, generated contracts, implementations and other owners' documents are not edited.

## 6. Tasks

Ordered, each independently reviewable.

### T-1: Freeze readiness, trust and the empty public event

- **Blocked by:** none
- [ ] Freeze the exact trusted-page predicate, communication-Ready barrier, empty public API shape and eligible/superseded delivery rule with navigation, GH1095 and transport owners.

### T-2: Add the native delivery latches and empty route

- **Blocked by:** T-1
- [ ] Add native generation/document latches and one generated empty event route with duplicate, stale, initial-boot and failed-recovery controls.

### T-3: Integrate the existing listener lifecycle

- **Blocked by:** T-2
- [ ] Implement the approved listener lifecycle in the existing facade owner and prove original page continuity and unchanged request outcomes.

### T-4: Qualify each supported native engine arm

- **Blocked by:** T-3
- [ ] Run ten-or-more native positive/negative repetitions per qualified engine and publish per-platform results without promoting unavailable bridge lanes.

## 7. Test plan & evidence

AC-1 uses an explicit Host Ready hold; delivery before release is failure. AC-2 pairs a real approved-source page with an
external page and directly observes native delivery. AC-3 inspects exact public serialized payload and callback arguments. AC-4
preserves an independently recorded page nonce and load count. AC-5 separately counts actual handler entries. AC-6 and AC-7 force
duplicate Ready and navigation/restart ordering with barriers, not sleeps. AC-8 checks absent callbacks and retained restart history separately.
AC-9 checks listener removal and exceptions. No real engine was exercised in this drafting session.

Each acceptance criterion has its own observable and negative control above. Documentation verification covers all ten
sections, source-versus-proposal wording, file limits and exact GitHub readback. GitHub CI belongs to the exact published
head. Native/runtime/conformance/OS outcomes remain unrun until the implementing owner executes them; green documentation
checks do not prove those outcomes.

The user restricted this session to GitHub. Local `just ci`, hooks and machine session-closeout were not run. Official
immutable upstream GitHub sources are used where relevant; Context7 was not used under that source restriction. No
external-machine or native receipt is fabricated.

## 8. Review gates triggered

Public API, permission/trusted-page and wire/event-owner review. Unsafe/dependency changes are not proposed; any platform
adapter requiring them must declare and qualify its own gate.

Draft publication is not exact-content approval. Pending predecessor approvals and native qualification remain separate
gates.

## 9. Perf impact

One bounded private pending notice/latch per eligible document, without retaining restart history or request payloads. No new
polling loop, log channel or performance claim.

## 10. Open questions, blockers & unknowns

### Q-1: Exact trust predicate

Approve the exact trust predicate for each selected origin/profile/engine and preserve any earlier owner's adopted source
decision.

### Q-2: Public name and empty encoding

Approve the public name/signature, generated event kind, zero-data encoding and version rule.

### Q-3: Eligibility through delivery

Approve the eligible-through-delivery rule, late-subscriber behavior and stale-notice suppression so exactly-once does not
imply stale readiness.

### Q-4: Bridge and native qualification

Complete the prerequisite bridge/readiness implementation and native ten-run arms before enabling or claiming this
notification.

Independent review must cover the final published revision. Every remaining owner/native gate stays explicit; this document
is not a completed feature.

