# Spec: Session permission handlers that only narrow Host authority

- Status: draft
- Tracker: GH-472
- Owner: Monish Khandelwal (@0monish, exact approval pending)
- Updated: 2027-01-02
- Pin: 46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef

## 1. Goal & non-goals

Plan one Session request and check facade over the existing Host permission evaluator.
An application handler can deny a permitted engine operation.
It cannot create authority or turn an unknown engine hook into a guarded permission.
Implementation remains parked. This draft approves no code.

Non-goals:

- No new permission mapping table, schema key or permission cache.
- No HID, USB, serial, Bluetooth or WebAuthn device support.
- No origin inference, screen capture, OS consent bypass or activation of the parked issue.

## 2. Spec refs

- [Owning issue GH-472](https://github.com/gyldlab/keld/issues/472). Milestone `parked`. Tracker of record under #517.
- `docs/architecture/03-security.md` owns principals and enforcement.
- `crates/keld-wv/src/media.rs:1` and `crates/keld-wv/AGENTS.md` own the engine media boundary.
- [Mapping owner GH-505](https://github.com/gyldlab/keld/issues/505).
- `docs/specs/gh594-window-web-grants.md` is the draft for per-window camera and microphone grants.
- [Default Session draft](https://github.com/gyldlab/keld/blob/ffdbb828d36b40718f99d7b823830b924c120123/docs/specs/gh474-session-profile-clear.md). It is not on main.
- [Electron Session oracle](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/session.md).
- [Electron security guide](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/tutorial/security.md).

FACT: The media builder installs a permission handler with a minted `WebviewId` and the shared guard (`crates/keld-wv/src/media.rs:374`).
FACT: The macOS and Linux builder passes an empty manifest (`crates/keld-wv/src/media.rs:351`).
Every Webview media request is denied today, because no window grant exists (`crates/keld-wv/src/media.rs:34`).
FACT: Saved browser permission preferences can bypass the Wry callback (`crates/keld-wv/src/media.rs:363`).

FACT: The Wry callback is synchronous and receives only a permission kind (`crates/keld-wv/src/media.rs:234`).
It supplies no completion callback, origin or frame.
FACT: Wry 0.56.1 calls it twice for a combined macOS request, once per kind, and grants only if both allow.
See [its UI delegate](https://github.com/tauri-apps/wry/blob/14be44842747a62c4110bd982f61f6c1acd705c3/src/wkwebview/class/wry_web_view_ui_delegate.rs).
The callback cannot see that the two calls are one request.

FACT: The six Session handler setters refuse today with KELD-COMPAT-013 and name GH-476.
See `packages/@keld/electron/src/session-unsupported.ts:27`. This spec would move the request and check setters to GH-472.

FACT: Electron allows by default. The security guide says:
"By default, Electron will automatically approve all permission requests unless the developer has manually configured a custom handler."
Retrieved 2027-01-02. Deny without a handler is therefore a recorded divergence.

## 3. Acceptance criteria

These are future tests. Each negative control changes one named fault while a legitimate positive remains reachable.

### AC-1: No handler means deny

- **Given:** A host-surfaced permission request and no matching app handler.
- **When:** The native decision is due.
- **Then:** The result denies. A guard denial uses the KELD-GUARD text that names the manifest patch. Otherwise the diagnostic names the missing handler. Clearing a handler with null restores this state.
- **Negative control:**
  - **Single fault:** Treat a missing or removed handler as allow.
  - **At-risk precondition:** The guard allows the request, so only the handler rule can deny it.
  - **Expected RED:** A real media effect starts where the test expects denial.

### AC-2: A handler can deny

- **Given:** A current view with guard Allow.
- **When:** The request callback gets false or the check handler returns false.
- **Then:** The native decision denies. When guard and handler allow, an available device proceeds to the OS consent decision.
- **Negative control:**
  - **Single fault:** Ignore the app's false.
  - **At-risk precondition:** The device exists and the positive control works.
  - **Expected RED:** The effect starts after the app said false.

### AC-3: A handler cannot widen

- **Given:** Guard Deny.
- **When:** A forged, late or wrongly accepted handler response says true.
- **Then:** The native decision still denies, no effect starts, and a diagnostic records the ignored true. Normal dispatch does not call a narrowing handler after guard Deny.
- **Negative control:**
  - **Single fault:** Replace guard AND app with guard OR app.
  - **At-risk precondition:** A guard-denied request reaches the handler path.
  - **Expected RED:** The native effect counter moves.

### AC-4: All requested media kinds

- **Given:** A camera-only window grant.
- **When:** A request asks for audio and video.
- **Then:** The combined request denies. Video alone may pass the remaining checks. A request covers every entry in `mediaTypes`. A check covers its one `mediaType`, and `unknown` denies.
- **Negative control:**
  - **Single fault:** Use only the first requested kind, or map microphone to camera.
  - **At-risk precondition:** A controlled combined request reaches the decision.
  - **Expected RED:** The combined request is allowed.

### AC-5: Retired identity

- **Given:** A permitted request paused before native completion.
- **When:** Navigation, view destruction or role retirement invalidates its identity before the app calls back.
- **Then:** The late callback denies or does nothing, as the native API allows. It cannot authorize a successor document.
- **Negative control:**
  - **Single fault:** Omit the final Host identity check, or use a numeric view ID without incarnation.
  - **At-risk precondition:** The callback is held across the retirement.
  - **Expected RED:** A forbidden native effect is observed.

### AC-6: Failure before settlement

- **Given:** A pending handler that has not settled.
- **When:** It never responds, throws or supplies a non-boolean, and the failure or deadline is reached.
- **Then:** Permission denies once. Retained callback budgets stay charged until real release. A later failure does not turn a consumed Allow into Deny.
- **Negative control:**
  - **Single fault:** Free a native reservation on local timeout while the callback is held.
  - **At-risk precondition:** Repeated requests arrive while callbacks are held.
  - **Expected RED:** The retained-owner count exceeds the charged budget.

### AC-7: One evaluation for request and check

- **Given:** A request and a check for the same mapped permission and principal.
- **When:** Both are evaluated.
- **Then:** They use one guard mapping and one immutable policy snapshot, each with its own callback or return shape. A check success does not create a completed request or a cached grant.
- **Negative control:**
  - **Single fault:** Keep a separate permissive check table, or return a Promise where the check needs a boolean.
  - **At-risk precondition:** The guard denies the mapped permission.
  - **Expected RED:** The check allows what the request denies.

### AC-8: No invented provenance

- **Given:** An engine-decided or unexposed permission, or no `requestingUrl` or `isMainFrame` provenance.
- **When:** A conformance result is published.
- **Then:** The row stays a named divergence, refusal or UNKNOWN and exposes no fabricated origin.
- **Negative control:**
  - **Single fault:** Copy the top-level URL into subframe provenance, or report an engine fallback as a guard test.
  - **At-risk precondition:** A native subframe fixture issues the request.
  - **Expected RED:** The published row claims an origin or guard decision that the engine did not supply.

### AC-9: Deferred surface refuses

- **Given:** Admitted request and check handlers on the default Session.
- **When:** Another Session selector, a display-media handler or a device API is used without its own supported owner.
- **Then:** It refuses with the owning typed category and creates no native capability.
- **Negative control:**
  - **Single fault:** Route `setDisplayMediaRequestHandler` into camera Allow, or accept a nonempty partition as the default.
  - **At-risk precondition:** A camera Allow path exists.
  - **Expected RED:** A native capability is created.

### AC-10: First decision wins

- **Given:** Guard Allow and a current request identity.
- **When:** The first Host-admitted decision is consumed and the app then responds again, throws or passes the deadline.
- **Then:** True then false keeps Allow. False then true keeps Deny. Each sequence calls the native decision closure exactly once.
- **Negative control:**
  - **Single fault:** Apply the second boolean, revoke a consumed Allow on a later throw, or call the closure twice.
  - **At-risk precondition:** The test holds the native-consumption boundary and then injects the second event.
  - **Expected RED:** The decision or effect counter shows the wrong transition.

## 4. Design

### D-1: One decision, separate observations

GH-505 owns the permission-name and engine-hook table. GH-594 and KEL-102 own per-window grants.
Reuse their typed mapping and verified policy.
Authentication, guard authorization, app narrowing, OS consent and native effect are separate facts.
A facade callback cannot mint a principal, grant, permission name or origin.
Request and check share the evaluator, not one cached answer.

### D-2: Handler registration

Use the default Session object of GH-553, with one request-handler slot and one check-handler slot.
A function replaces the slot for future requests. Null removes it.
An existing request keeps its captured registration. Replacement cannot redirect its callback.
Reject a malformed registration without changing the old slot.
No arbitrary partitions and no per-wrapper registries.

### D-3: API shapes and timing

The request API supplies a boolean completion callback. The check API returns a boolean synchronously.
Missing handlers deny.
While a request is pending, a throw, non-boolean completion or deadline selects Deny.
After the native decision is consumed, a later throw, duplicate or timeout cannot change it or claim to revoke an effect.
Do not block the UI thread on a Bun callback that can reenter the same Host owner.
The current Wry seam is synchronous for requests too (section 2).
An asynchronous request handler therefore needs a new approved native owner on macOS and Linux.
Until request and check routing are qualified, they stay unsupported or denied.
Do not return a fake Promise or an optimistic true.

### D-4: Guard first and final admission

Consult app handlers only after a permitted Host evaluation.
The final native completion rechecks the current document and request incarnation under the shared owner before it grants.
A forged or late true cannot override an earlier Deny.
A broker that app code calls during its callback enforces its own grants.
A camera allow does not authorize screen capture, clipboard, filesystem or shell actions.

### D-5: Media and provenance

Use the mapping owner's all-kinds rule for combined media requests. Unknown, empty or unrepresentable kind sets deny.
The Host-minted `WebviewId` and current document select authority. There is no AppProcess fallback.
A check with no document has no principal and denies.
`requestingUrl`, `isMainFrame` and subframe attribution need their native provenance owner.
Missing fields stay unavailable. Do not build them from a page string.
Saved permission behavior belongs to KEL-135 and needs separate qualification.
A saved allow that skips the native callback also skips handler narrowing.

### D-6: Capacity and lifetime

Propose 16 in-flight native request decisions per view lifetime and 64 per Host session.
Propose a 30-second decision deadline with owner approval.
Deny overflow before allocating another retained callback.
A local timeout settles the app-facing operation and arranges the native deny.
Capacity stays charged until the native completion is consumed or teardown is proven quiescent.
Role restart does not reset retained work.
One Host-owned terminal latch decides between completion, pre-settlement failure, deadline and lifecycle loss.
The first admitted terminal decision wins after the final identity and guard check.
Each native decision closure is called at most once on its owning UI thread.
Revocation belongs to its separate native authority owner.

### D-7: Unsupported surface and parked status

`setDisplayMediaRequestHandler` and device handlers and events stay typed refusals until their owners supply contracts.
This facade does not gate main-process clipboard or Notification.
Document per-engine coverage from GH-505 receipts. Do not copy a permission matrix here.
Implementation needs an explicit reopen decision.

### D-8: Migration unit

The future slice includes registration, generated request and completion messages, guard mapping use,
native callback lifetime and conformance rows together.
Central error and schema owners allocate wire and error identities.
Do not add a second native permission handler. Compose narrowing at the existing guarded decision seam (see B-2).
No new dependency is proposed.

## 5. Boundaries

GH-505 keeps mapping ownership. GH-594 and KEL-102 keep grant and schema authority.
KEL-135 keeps saved permissions and profile lifetime.
Native changes need the platform owner's claim and an exact unsafe and design review.

## 6. Tasks

### T-1: Reopen and oracle

- **Blocked by:** B-4
- Get the reopen decision and exact spec approval. Consume the GH-505 mapping.
- Land the conformance entry before code. It cites the pinned default-approve sentence and handler sentences,
  and records the inversion as a divergence.

### T-2: One media permission

- **Blocked by:** T-1, B-1, B-2, B-3
- Implement one host-surfaced media permission through guard, Session narrowing and native completion.
- Include camera-only and combined-media tests.

### T-3: Lifetime and failure

- **Blocked by:** T-2
- Add replacement, removal, malformed responses, both duplicate orders, throw after completion,
  held completion, deadline and retirement tests, with independent decision and retained-owner counts.

### T-4: Native qualification

- **Blocked by:** T-3
- Qualify the macOS hooks and saved-profile interactions. Record engine-decided and unknown cells.
- Do not activate unqualified Windows, Linux or device APIs.

## 7. Test plan & evidence

- AC-1 to AC-4 need a real device or controlled OS consent positive beside each denied effect.
- Unit truth tables prove only guard and app composition.
- AC-5 to AC-7 fence native request, callback, role loss and deadline events separately.
  Check real closure retirement and the next healthy request.
- AC-8 checks provenance against a native subframe fixture.
- AC-9 exercises direct API intake and verifies no native call.
- AC-10 holds the consumption boundary and observes one decision and its effect, independently of callback logs.

A missing device or an unrelated default denial is never proof that the tested branch enforced the outcome.
No test in this spec has run.

## 8. Review gates triggered

Permission model and public API.
Generated wire changes and new native unsafe operations need their own gates.
No dependency addition. GH-505 and GH-594 approvals remain separate prerequisites.

## 9. Perf impact

No performance claim.
The 16, 64 and 30-second proposals need owner approval and actual callback-retention evidence.
No new polling thread is proposed.

## 10. Open questions, blockers & unknowns

### B-1: Permission mapping and window grants

- **Status:** open
- **Owner:** GH-505 and GH-594 owners
- **Impact:** Blocks any allowed result.
- **Check:** Publish the single mapping with per-engine receipts, and approve the GH-594 window grants and document binding.

### B-2: Native request and check routing

- **Status:** open
- **Owner:** Native and transport owners
- **Impact:** Blocks app handlers. The current Wry callback is synchronous and gives no frame or combined-request identity.
- **Check:** Qualify a check route and an asynchronous request route without UI-thread deadlock or reentrant widening.

### B-3: Limits and deadline

- **Status:** open
- **Owner:** Monish Khandelwal (@0monish)
- **Impact:** Blocks retained callbacks.
- **Check:** Approve the caps and deadline, then show actual native deny and quiescence on timeout and teardown.

### B-4: Parked priority

- **Status:** open
- **Owner:** Monish Khandelwal (@0monish)
- **Impact:** Blocks all implementation. The issue reopens only if a corpus app installs a handler or depends on a renderer permission.
- **Check:** An explicit milestone decision on GH-472.

### Q-1: Does deny-without-handler bind apps that do not use the Electron facade?

The issue says a missing handler means deny. GH-594 grants allow without any app handler.
Recommendation: apply the rule only to the `@keld/electron` Session, and keep GH-594 grants unchanged for other apps.
Approval must record the answer.
