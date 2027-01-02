# Spec: Bounded renderer request liveness and fair admission
- Status: draft
- Tracker: GH-1097
- Owner: @0monish
- Updated: 2027-01-02
- Pin: 46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef

Program reference: GH-517. Exact contract approval is pending.
Publication: future implementation draft; documentation only. A merge approves no code.

## 1. Goal & non-goals

Give each admitted renderer invoke one bounded Host decision, preserve truthful dispatch-proof errors, and prevent one hung
Bun handler from retaining every window's admission indefinitely. A timeout never proves rollback, cancellation or safe
replay.

No new error-code split, renderer-origin policy, arbitrary retry, automatic replay, general Bun outbound deadline redesign or
competing renderer-credit owner. GH546 owns capacity policy; GH1095 owns outcome classification. A blocked renderer event
loop cannot be promised immediate JavaScript callback execution.

## 2. Spec refs

- [Owning issue GH-1097](https://github.com/gyldlab/keld/issues/1097); current public owner decisions remain authoritative.
- [Current dispatch and pending Echo owner](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-core/src/app_session.rs).
- [Current native/page request state](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-wv/src/wkwebview/macos_bridge.rs).
- [Approved request classification](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/specs/gh1095-request-error-codes.md).
- [Existing recovery ownership](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/specs/kel143-macos-generation-filesystem-recovery.md).
- [Renderer bridge contract](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/specs/kel142-macos-renderer-bridge-api/index.md).
- [Runtime supervisor](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-runtime/src/lib.rs).
- [Renderer credit-window owner](https://github.com/gyldlab/keld/issues/546).
- [Restart-ready notification owner](https://github.com/gyldlab/keld/issues/1098).

Verified source baseline (FACT, at the Pin):

- `wait_renderer_echo_outcome` polls until reply, stop or disconnection (`crates/keld-core/src/app_session.rs:5222-5244`).
  The timeout is a stop-poll interval, not a reply deadline.
- The one dispatch thread waits inline, so later renderer requests wait behind it (`:5276-5372`).
- `PrimaryRouterHandle` holds one `pending_echo` for the session (`:7304`). The native bridge and page facade also each
  hold one pending request (`crates/keld-wv/src/wkwebview/macos_bridge.rs:283`, `:895`).
- GH1095 is approved and shipped: `KELD-WV-012` and `KELD-WV-013` exist (`crates/keld-core/src/app_session.rs:5204-5219`).
  Its S17 row leaves a hung Bun to this spec (`docs/specs/gh1095-request-error-codes.md:323`).
- The compat path has its own session lanes: one data lane per direction, four control slots and one preflight, with
  no deadline (`crates/keld-core/src/app_session/compat_router.rs:111-122`). The
  [issue audit](https://github.com/gyldlab/keld/issues/1097) reports that a frozen page can hold them.
- macOS can already retire the current generation after an app-link failure
  (`crates/keld-runtime/src/macos_guardian/guarded_primary.rs:200-224`; `crates/keld-core/src/app_session.rs:6016-6029`).

The proposed contract below is future work. This publication changes no runtime boundary and grants no implementation or
predecessor approval.

## 3. Acceptance criteria

### AC-1: Settle a held request by its bounded deadline

- **Given:** A runnable live document and a Bun handler held after entry.
- **When:** Its Host deadline expires.
- **Then:** Exactly one unknown-outcome terminal reaches the page within the approved deadline plus qualified
  native-delivery bound.
- **Negative control:**
  - **Single fault:** Disable the deadline while keeping the same held handler and observer.
  - **At-risk precondition:** Keep the handler held after entry in a live runnable document.
  - **Expected RED:** The original pending call remains visible past the bound.

### AC-2: Keep an unrelated window eligible for service

- **Given:** One hung call from window A and an admitted request from B.
- **When:** The fair dispatcher runs.
- **Then:** B obtains service or a truthful bounded pre-dispatch refusal under the frozen policy; A cannot
  indefinitely own the dispatcher.
- **Negative control:**
  - **Single fault:** Keep today's blocking receive loop or let A reinsert ahead of all other documents. Exercise the
    alternatives separately.
  - **At-risk precondition:** A holds one call while B has an admitted request under the same frozen policy.
  - **Expected RED:** B's independent admission and terminal census fails.

### AC-3: Keep an attempted dispatch outcome unknown

- **Given:** The Host attempted a CALL write.
- **When:** Timeout, navigation or link loss wins the terminal race.
- **Then:** The result is `KELD-WV-013` (GH1095 unknown outcome) and the handler execution count for that logical action is at most
  one across generations.
- **Negative control:**
  - **Single fault:** Record the dispatch-attempt bit only after a fully successful write, classify a partial-write
    failure as definitely-not-dispatched, or replay the request on a successor. Exercise each fault separately.
  - **At-risk precondition:** Exercise the attempted dispatch and the corresponding terminal race.
  - **Expected RED:** The wrong outcome class or repeated handler entry fails the independent check.

### AC-4: Prove a queued expiry occurred before dispatch

- **Given:** A request expires while still queued before any write attempt.
- **When:** Refused.
- **Then:** Its classification reflects that proof and no Bun handler ran.
- **Negative control:**
  - **Single fault:** Dispatch a deadline-expired queue item after sending its pre-dispatch refusal.
  - **At-risk precondition:** The queued request expired before any write attempt.
  - **Expected RED:** The independent Bun handler census detects the forbidden execution.

### AC-5: Select the correct terminal exactly once

- **Given:** A valid reply and a deadline.
- **When:** Exercise both strictly ordered Host observations under the frozen timing policy.
- **Then:** The Host settles the caller exactly once. A valid reply observed before expiry produces the reply
  terminal. If expiry comes first, the deadline terminal wins. The losing event cannot overwrite the result or release
  a reservation twice.
- **Negative control:**
  - **Single fault:** Select the deadline terminal despite an on-time valid reply.
  - **At-risk precondition:** Observe the valid reply before the Host deadline under the frozen timing policy.
  - **Expected RED:** The expected-terminal assertion must fail even if settlement count is one.

In a separate trial, use unsynchronized timeout/reply completion paths; assert duplicate settlements or negative capacity.

### AC-6: Keep late replies with their original request

- **Given:** A late reply after retirement, a reused page request number, navigation or a new Bun generation.
- **When:** Delivery is attempted.
- **Then:** No result reaches the wrong document or newer request.
- **Negative control:**
  - **Single fault:** Match only page-local request id or numeric PID and omit Host generation/correlation/document
    lifetime. Exercise the alternatives separately.
  - **At-risk precondition:** Attempt delivery for a late reply after its original request or document is no longer
    current.
  - **Expected RED:** A result reaches the wrong document or newer request.

### AC-7: Keep physical work charged after caller timeout

- **Given:** A timeout whose handler may still be running.
- **When:** Caller state is retired.
- **Then:** Physical in-flight capacity remains accounted until a reply or confirmed generation retirement; repeated
  timeouts cannot grow retained work without bound.
- **Negative control:**
  - **Single fault:** Release all capacity on Promise rejection while the native/Bun work remains live.
  - **At-risk precondition:** Repeat timeouts while the physical work remains live.
  - **Expected RED:** The independent retained-work census exceeds the approved bound.

### AC-8: Keep retirement with the existing owner

- **Given:** The selected terminal-retirement policy.
- **When:** A stuck generation cannot release bounded work.
- **Then:** The existing supervisor/recovery owner performs bounded retirement or a documented terminal failure; no ad
  hoc signal or successor replay is used.
- **Negative control:**
  - **Single fault:** Clear correlation state and start new work without native/link retirement evidence, or kill a
    PID outside the retained owner. Exercise the alternatives separately.
  - **At-risk precondition:** Exercise the selected policy while a stuck generation cannot release bounded work.
  - **Expected RED:** New work starts without the required retirement evidence, or retirement occurs outside the
    retained owner.

### AC-9: Separate Host timing from page observation

- **Given:** A temporarily non-runnable page event loop.
- **When:** The Host deadline passes.
- **Then:** Host terminal timing and delayed page observation are reported separately; no fabricated page-settled
  timestamp is accepted.
- **Negative control:**
  - **Single fault:** Use the Host timeout timestamp as if the JavaScript Promise callback had actually run.
  - **At-risk precondition:** The page event loop is temporarily non-runnable when the Host deadline passes.
  - **Expected RED:** Host terminal timing is reported as the actual page observation even though the callback has not
    run.

### AC-10: Qualify each hosted macOS arm

- **Given:** Each qualified macOS hosted arm.
- **When:** Published.
- **Then:** At least ten real runs print handler count, terminal count, native document identity and
  capacity/retirement observations, with separate negative mutations.
- **Negative control:**
  - **Single fault:** Publish a model-only or mock-host result as native liveness qualification.
  - **At-risk precondition:** The arm under review requires real hosted macOS observations.
  - **Expected RED:** The evidence check cannot establish the required real native runs.

## 4. Design

### 4.1 Atomic ownership model

Core's existing app-session owner owns request admission, Host monotonic deadlines, dispatch-attempt proof and physical work
reservations. keld-wv owns current native document identity and page delivery; the supervisor owns generation retirement. A
caller-terminal latch and an execution-reservation lifetime are distinct records connected by one Host request identity.
Their observable clocks and releases cannot substitute for each other.

### 4.2 Deadline policy proposal

Use one monotonic Host clock, starting at admission before waiting for a dispatch slot. Proposed default total budget is 30
seconds, captured at session creation, with a shorter trusted test policy for deterministic fixtures. This number is a policy
proposal, not measured evidence or an approved user-config surface. Renderer-supplied durations cannot extend it. T1 must
freeze the value, clock/suspension behavior and finite native-delivery allowance before implementation. The total budget
includes queue residence, CALL write and reply wait. A blocking write whose transport bound can exceed the remaining request
budget is not admissible; integrate the owning transport's deadline/progress mechanism rather than putting a timer only after
write completion.

### 4.3 Fair admission reuses GH546

Keep at most the currently approved pending count per document; any increase belongs to GH546. Replace the single blocking
receive loop with one owner that services ready request/reply/deadline events and a finite queue, using round-robin eligible
documents and FIFO within a document. The shared GH546 owner must approve queue/work capacities, admission cost and overflow
behavior; this document does not create a second credit ledger. A queued request has its own admission deadline, so time
behind another window counts against its bound.

### 4.4 Proof-specific terminals

A request denied as invalid/busy/expired before any Host write uses GH1095's applicable not-sent class; absence of an
admitted generation uses `KELD-WV-012`. Other pre-write refusals, including queue expiry with an admitted generation, use
`KELD-WV-011`. Once any CALL write is attempted, timeout is `KELD-WV-013` even if the write later fails or the response is
absent. The deadline adds only a detail string, not a new code. The approved GH1095 retry rules then apply unchanged.

### 4.5 Late results and retained work

Timeout settles the caller once but does not cancel an operation or refund its physical-work reservation. Retain the bounded
correlation/generation record until an actual reply or the generation's confirmed retirement makes late delivery impossible.
Refuse new work at the shared bound instead of accumulating orphaned callbacks. Do not use a timer to evict an identity that
can still authenticate. Correlation wrap/reuse must preserve the existing owner rule; page request-number reuse cannot
identify an old execution.

### 4.6 Recovery choice is explicit

Proposed fallback on an expired in-flight call is to stop new dispatch to that generation and request retirement through its
existing Host/supervisor owner, then allow its already approved successor policy. Timeout itself is not a crash signal or
cleanup receipt. The macOS primitive named in section 2 signals the process group, and the supervisor applies its restart
policy. INFERRED: repeated timeouts can then trip the crash-loop breaker and end the application. A page can cause those
timeouts with a slow call. T1 MUST decide that effect before it selects this policy. All affected requests retain their own dispatch-proof outcomes; none is replayed. T1 must approve whether
this policy or an alternative with equally bounded retained work is used, plus the real retirement bound. Until then the safe
fallback remains refusal, not falsely qualified liveness.

### 4.7 Delivery and lifecycle

A live runnable native/page event loop is a prerequisite for observing JavaScript settlement within a delivery bound. Host
deadline enforcement remains observable separately when UI/page execution is blocked. Navigation/destruction retires only
that document's delivery rights and never converts unknown execution into no-effect. Session stop and generation replacement
settle eligible callers once and follow existing quiescence ordering. The restart-ready event is a later signal, never proof
that a timed-out operation failed.

### 4.8 Migration unit and compatibility

Change the shared request owner, dispatcher, native pending state, page rejection shape and tests together. No new private
decoder or replay queue. Keep the public invoke signature unchanged; remove the old indefinite blocking branch only after the
new terminal/capacity controls pass. Existing runtime outbound KELD-IPC-006 policy remains separate.

## 5. Boundaries

Future changes are limited to the current Core renderer dispatch/PrimaryRouter owner, native bridge request lifecycle and
their generated/public outcome consumers. GH546 owns credit policy; GH1095 owns codes; KEL-143/runtime owns retirement. No
renderer-minted identity, arbitrary process kill, broader permission or wire cancellation message is introduced.

This publication changes only `docs/specs/gh1097-renderer-request-liveness.md` and related grouped-PR/issue handoffs. Shared
architecture, policy, generated contracts, implementations and other owners' documents are not edited.

## 6. Tasks

Keep the listed delivery order and independent review scopes. The draft and section 10 approval gates still apply.

### T-1: Freeze the existing joint ownership and policies

- **Blocked by:** none

- [ ] Resolve GH546 tracker/authority and freeze the joint finite capacity/fairness contract, deadline policy, native-delivery assumptions, generation-retirement choice and compat-lane scope; keep the approved GH1095 outcomes.

### T-2: Deliver one Host request terminal owner

- **Blocked by:** T-1

- [ ] Add independent current-tree failure fixtures, then implement one Host request terminal owner with deadline-versus-reply races, dispatch-proof classification and bounded correlation retention.

### T-3: Integrate fair dispatch and existing retirement

- **Blocked by:** T-2

- [ ] Integrate fair dispatch and existing generation retirement with independent caller/physical-work accounting, navigation and healthy follow-up controls.

### T-4: Qualify the real hosted macOS arms

- **Blocked by:** T-3

- [ ] Run ten-or-more real hosted macOS repetitions per arm, publish raw censuses and negative mutations, and qualify any later engine separately.

## 7. Test plan & evidence

AC-1 and AC-5 use a trusted controllable Host clock and explicit entered/reply/release barriers, plus a real elapsed hosted bound.
For the two race arms, prove the order of Host observation and expiry. Assert the expected terminal as well as its count.
AC-2 holds A while B proceeds or receives its specifically documented bounded refusal; all-B-busy forever cannot pass. AC-3 and AC-4
count actual handler entry and irreversible sentinel effects independently of error text. AC-6 releases old replies into a
newly created document with reused page ids. AC-7 and AC-8 observe both live work and retirement, not just pending Promise count. AC-9
deliberately blocks page execution. AC-10 carries real native receipts; no hosted tests ran here.

Each acceptance criterion has its own observable and negative control above. Documentation verification covers all ten
sections, source-versus-proposal wording, file limits and exact GitHub readback. GitHub CI belongs to the exact published
head. Native/runtime/conformance/OS outcomes remain unrun until the implementing owner executes them; green documentation
checks do not prove those outcomes.

The user restricted this session to GitHub. Local `just ci`, hooks and machine session-closeout were not run. Official
immutable upstream GitHub sources are used where relevant; Context7 was not used under that source restriction. No
external-machine or native receipt is fabricated.

## 8. Review gates triggered

Public API/outcome semantics, runtime/lifecycle and shared credit-owner architecture review. Wire/permission changes are none
unless the owners select a different transport or retirement primitive, which requires an explicit amended gate before
implementation.

Draft publication is not exact-content approval. Pending predecessor approvals and native qualification remain separate
gates.

## 9. Perf impact

Bound admission queue, active calls and retired-but-live reservations using the single GH546 policy. Use an event-driven
deadline structure owned by the current dispatcher, not a thread/timer per request. Measure total retained work and fairness
latency under a hung handler; no measured guarantee is asserted.

## 10. Open questions, blockers & unknowns

The following questions block implementation.

1. Resolve GH546's authority/tracker conflict and approve the single shared finite credit/fairness policy before
queue/concurrency changes.

2. Approve the proposed 30-second Host budget, captured configuration, suspension rule and real native/page delivery bound.

3. Approve bounded generation retirement after an in-flight timeout, or another equally bounded physical-work policy, with
the existing supervisor owner.

4. Obtain native hosted evidence for the selected policy.

5. Decide whether this contract also bounds the compat lanes, or name their owner. The acceptance criteria above test only
`window.keld.invoke`.

Independent review must cover the final published revision. Every remaining owner/native gate stays explicit; this document
is not a completed feature.

