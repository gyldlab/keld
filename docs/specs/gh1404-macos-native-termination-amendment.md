# Spec: Selected single-renderer macOS native termination

- Status: draft
- Tracker: GH-1404
- Owner: GYLDLAB (GH-1404, GH-451, KEL-96, GH-446, GH-531 and IPC owners)
- Updated: 2026-12-11
- Pin: 027a8224316298bcc3d464da729ec65abf714f74

## 1. Goal & non-goals

Permit genuine native Quit for the selected, installed single-renderer application with one eligible window at admission.
Retain its existing window and application veto policy. Complete the real terminal
cleanup before affirmative AppKit reply. Preserve ordinary close and unselected
Legacy behavior. This amendment extends the shared GH-451 termination owner.

Non-goals: a second terminal coordinator, new permissions, trust changes or new confirmation UX. Updater or release signing remains separate.
Zero-window native initiation, multiple-window qualification and Windows/Linux native parity remain separate.
No new dependency version or acceptance waiver.

## 2. Spec refs

- FACT: KEL-96 `docs/specs/kel96-no-flag-host-boot.md:452@a7d9ce27078bf02df878cc2288d8d4764c3ee8e2` owns ordinary close, Quit reply and process retirement.
- [Current GH451 draft](gh451-cancelable-two-phase-quit.md) owns the proposed conditional transaction, #451 Q-7 and #451 Q-8.
- [Current IPC proposal](../engineering/gh451-conditional-quit-ipc-amendment.md) owns the related proposed lifecycle contract. Do not allocate independent tags.
- Historical GH451 and IPC references used revision `73628bc24d608e6f2783b7d0996d13de2d925e67`. Current sibling proposals supersede that review text.
- [Packaging tracker GH1404](https://github.com/gyldlab/keld/issues/1404) owns original and generic input gates.
  [Approved packaging specification](https://github.com/gyldlab/keld/blob/76f891c806d419f6772a1ad44beca54b48b45660/docs/specs/gh1404-macos-local-app-packaging/05-execution.md): #1407 B-2 and #1407 B-3 remain separate.
  Its #1407 B-1 approval does not adopt this native amendment.
- FACT: #1603 merged its proposal, not joint adoption of the native mechanism. The draft's Legacy exclusion remains until approved scope changes.
- FACT: #1581 release restriction covers renderer-declared non-registry native Quit. Keep that restriction until this actual path qualifies.
- FACT: [Platform evidence](../engineering/gh451-native-owner-platform-evidence-20261211.md) records a reproduced deferred AppKit experiment. It does not qualify production.
- FACT: [Ordinary lifecycle Quit](https://github.com/gyldlab/keld/blob/a696a41285f8f9dc106c949996daefc14344e3c2/crates/keld-core/src/app_session.rs#L7809-L7842) attempts the reply and ends managed windows before the remaining lifecycle retirement.
- FACT: [Ordinary main cleanup](https://github.com/gyldlab/keld/blob/a696a41285f8f9dc106c949996daefc14344e3c2/crates/keld-wv/src/wkwebview/mod.rs#L1462-L1524) drains presentation, releases views, retires wake workers and records profile cleanup.
- FACT: [Profile store cleanup](https://github.com/gyldlab/keld/blob/a696a41285f8f9dc106c949996daefc14344e3c2/crates/keld-wv/src/wkwebview/macos_profile.rs#L367-L394) retains package/profile locks until the engine drops after Core teardown.
- FACT: [Ordinary Core return boundary](https://github.com/gyldlab/keld/blob/a696a41285f8f9dc106c949996daefc14344e3c2/crates/keld-core/src/app_session.rs#L3058-L3068) invokes the [movable owner tail](https://github.com/gyldlab/keld/blob/a696a41285f8f9dc106c949996daefc14344e3c2/crates/keld-core/src/app_session/native_terminal_cleanup.rs#L34-L61) after proved main custody release.
These source observations describe ordinary shutdown, not a qualified deferred native transaction.

## 3. Acceptance criteria

### AC-1: Selected native intent
- **Given:** One selected renderer, its real Ready primary, one eligible window and a genuine native request.
- **When:** The main owner admits the request.
- **Then:** One deferred request reaches the existing application decision owner. The current window and authenticated reader own its identity. Ordinary titlebar close remains independent.
- **Negative control:**
  - **Single fault:** Replace an explicit native request identity with an ordinary close observation.
  - **At-risk precondition:** A real ordinary close and a pending native intent overlap.
  - **Expected RED:** The owner cannot demonstrate one matched decision for the native request.

For a new native request with no eligible window, retain the existing native refusal.
A live session may have zero windows under KEL-96 section 4.5. Preserve that state and ordinary explicit app.quit.
Without a separate terminal winner, the zero-window refusal keeps the session live.
Do not apply this admission restriction again to an already admitted request when its window later closes.

### AC-2: Veto preserves actual custody
- **Given:** The selected application keeps its window open for a valid user veto.
- **When:** The native request reaches the existing veto owner.
- **Then:** The native owner refuses this vetoed request once. This request starts no terminal cleanup. Without a separate committed
  terminal operation, the same app and window survive. A separate winner retains its cause and cleanup. A live app may consider
  another request after exact disposition.
- **Negative control:**
  - **Single fault:** Discard the actual veto result at the native reply owner.
  - **At-risk precondition:** The current document owner rejects the close and no separate terminal operation has committed.
  - **Expected RED:** The refusal and same-window retention checks fail.

Check a separate committed Exit as a distinct case. The vetoed native request must not take credit for the other winner.

### AC-3: One accepted application decision
- **Given:** The selected application approves the same current native request.
- **When:** The existing terminal coordinator accepts the decision.
- **Then:** The existing owner resolves admitted work and commits one terminal cause. The app receives the matching terminal reply
  before its link retires and the terminal tail releases remaining presentation resources. For registry-managed windows, preserve
  physical release and the authoritative Prepare cut from GH-451. An unrelated ordinary Quit does not prove native acceptance.
- **Negative control:**
  - **Single fault:** Treat a queued send as the completed application reply.
  - **At-risk precondition:** The current application has not received its terminal reply.
  - **Expected RED:** Independent peer-reply observation is missing.

### AC-4: Actual cleanup precedes native reply
- **Given:** The current request has committed through AC-3.
- **When:** The real main owner retires remaining native and presentation resources after commitment.
- **Then:** The main owner completes required presentation and view release, wake-worker retirement and profile-store cleanup.
  Permit required managed-window end and other committed lifecycle work before or during that release.
  Complete those presentation, wake-worker and profile-store obligations before the final movable Core owner joins.
  Retain package/profile lock custody through the last dependent Core work. Observe the required release after that work.
  The native owner replies affirmatively only after all approved pre-reply obligations complete.
  Independent native acceptance and natural kernel exit follow.
- **Negative control:**
  - **Single fault:** Report completed cleanup before an actual worker joins.
  - **At-risk precondition:** One real owned cleanup worker remains held.
  - **Expected RED:** The required join observation is missing before native reply.

### AC-5: Existing peer behavior
- **Given:** An old or unselected application uses ordinary Legacy lifecycle.
- **When:** It closes a window or sends ordinary Quit.
- **Then:** Existing wire bytes, ordinary outcomes and refusal policy remain unchanged. No new selected-native messages are sent to it.
- **Negative control:**
  - **Single fault:** Treat ordinary Ready as selected native support.
  - **At-risk precondition:** An unselected old role has reached Ready.
  - **Expected RED:** The existing legacy-only lifecycle conformance fails.

### AC-6: Actual installed qualification
- **Given:** One independently reviewed local package from the final source and pinned inputs.
- **When:** The original and renamed installations execute genuine native Quit.
- **Then:** Both pass the existing canonical lifecycle oracle. The package refusal matrix uses that exact prior positive. No private platform fixture substitutes for either installed result.
- **Negative control:**
  - **Single fault:** Accept a prior ordinary-close-only result as native acceptance.
  - **At-risk precondition:** Native cancellation occurred but ordinary shutdown succeeded.
  - **Expected RED:** The canonical positive prerequisite rejects the record.

## 4. Design

### D-1: Existing owner, not dependency rewrite

FACT: The replacement E-1 observed deferred termination with locked Tao and Wry.
Propose its main-owner direction for integration review. Keep the existing Tao
class, delegate, normal event dispatch and Wry owner. Do not start a nested
application loop. Do not call into Tao while its callback locks are held.

### D-2: Scope and compatibility selection

The proposed new scope is a selected, admitted local macOS single renderer.
New native admission requires one current eligible window. A new zero-window request remains refused.
KEL-96 permits a live zero-window session. This amendment does not require that session to terminate.
Ordinary app.quit keeps its existing contract. Broader native scope requires a separate qualified owner amendment.
The validated boot and actual primary reader determine eligibility. The boot
producer and application SDK/scaffold must explicitly implement one reviewed
selection contract. An absent selection retains old behavior. A claimed feature
is compatibility metadata, not permission. No new profile authority exists.

Reuse GH-451 Q-3's one authenticated lifecycle owner and its selected contract.
Extend that proposal for this renderer composition only after joint review.
The native intent and decision require an explicit common request identity.
Do not silently reinterpret the existing untagged LastWindowClosed or QuitRequested.
Do not allocate another channel, change HELLO, or create a parallel terminal winner.
The exact compatible payload and selection encoding remains Q-1.

### D-3: Main-thread ownership and release

Move the actual native session resources into a retained main owner before
entering Tao. The existing event-loop callback drives that same owner. A
separate supported main-run-loop service drives the deferred native transaction.
Do not borrow the event-loop callback closure from the modal service.
Retain actual presentation and window owners through their release. No borrowed
native state may outlive its Rust owner. Do not move native handles to workers.

The existing application decision and actual close owner determine disposition.
The main owner keeps request custody until refusal or committed cleanup.
Preserve the admitted request when its window later closes. Do not treat it as a new zero-window request. Retire
only the matched request. Do not use a later ordinary window notification as
its decision. Preserve any physical window release that GH-451 requires before
Prepare. Observe the matched app reply before link retirement and the remaining
postcommit presentation teardown.
If selected presentation and registry custody overlap, Q-1 and Q-2 must resolve applicability before implementation.

### D-4: Actual Core tail and OS completion

Use the existing single terminal coordinator. Distinguish the committed lifecycle tail from the final movable-owner tail.
The former includes the app reply, managed-window end and link retirement. It can enable main-owner release.
Do not wait for all main resources to release before their required lifecycle work can run.
After proved presentation release, wake-worker retirement and profile-store cleanup, retire the final movable Core owners in their existing order.
Preserve command, coordinator, router, renderer and Guardian retirement order.

The ordinary WebView owner drops views, retires wake workers and cleans the profile store before that final tail.
Profile-store cleanup is not package/profile lock release. Retain the profile locks through dependent Core teardown.
Keep required Guard and verified-origin custody through their last dependent work.
Then complete the remaining approved main-owner releases before affirmative reply.
Q-2 must identify which custody must survive until natural process exit.
Do not count process-exit-only release as a completed pre-reply obligation.
Do not wait for natural exit before the native reply.

Trace each release prerequisite through the actual owners before integrating the deferred path.
Resolve any ordering cycle within the existing lifecycle owner. Keep the native path unavailable until Q-2 qualifies.
Do not treat joining one worker or writing one frame as full cleanup. Observe every actual result.

The retained native main owner services the actual modal loop while cleanup
is pending. It issues one native result for the original deferred request.
A precommit veto leaves the existing app intact if no separate terminal
operation has committed. Preserve a separate winner's cause and cleanup.
The vetoed request never claims that winner's success. Postcommit failure is
not rollback or success. The failure and deadline policy requires Q-2.
Affirmative completion cannot rely on subsequent run_return.

### D-5: Canonical app behavior

Reconcile the generated Hello adapter and owning SDK contract under Q-1. Do not change the existing HELLO wire contract.
A selected app explicitly handles native intent through its application owner.
Ordinary last-window closure and ordinary Quit retain their approved contract.
The existing generated transport remains the single link owner. The acceptance
instrumentation only observes the canonical app's real lifecycle.

## 5. Boundaries

Implement in the existing Wv macOS main owner, Core terminal coordinator,
IPC lifecycle schema, selected boot/SDK/scaffold and canonical acceptance tests.
No Guard grant, package identity, recovery authority, trust store, signing policy,
production release or branch protection change. No duplicate lifecycle owner.

## 6. Tasks

### T-1: Adopt the exact owner amendment
- **Blocked by:** Q-1, Q-2, B-1
- Reconcile #1432, #1603 and #1581. Record exact joint approval and updated scope.
- Approve the one-window native admission boundary and retained zero-window refusal under Q-1.
- Approve the actual main-release dependencies, final Core join order and retained profile-lock lifetime under Q-2.

### T-2: Integrate the actual native main owner
- **Blocked by:** T-1
- Deliver the main-owner components for AC-1, AC-2 and AC-4: retain actual main resources and one modal request owner. T-4 qualifies the integrated criteria.

### T-3: Integrate the selected application decision
- **Blocked by:** T-1, #451 T-2
- Deliver the application-decision components for AC-1, AC-2, AC-3 and AC-5: extend the existing shared lifecycle, boot and application consumers. T-4 qualifies the integrated criteria.

### T-4: Qualify the integrated transaction
- **Blocked by:** T-2, T-3
- Use the real Host and application. Complete AC-1 through AC-5. Review the exact final diff independently.
- Consume the approved #451 T-2 transaction. Share applicable #451 T-3 native qualification evidence.
- Qualify #451 AC-13's native request during an active callback and the approved non-success outcomes.
- Record the separately approved precommit refusal and postcommit failure observations under Q-2.
- Qualify zero-window native refusal with a live session and no separate terminal winner. Preserve ordinary explicit Quit.
- Observe the existing admitted request through its later window release.
- Observe required lifecycle work, main release, final Core joins and remaining custody release.
- Check that profile locks survive their last dependent operation. Require actual completion before native success.
- Keep a required cleanup worker held as a separate negative control. Do not report native success while it remains held.

### T-5: Qualify and close GH-1472
- **Blocked by:** T-4
- Complete both canonical installed positives. Run the existing package diagnostic qualification with their actual evidence. Resolve the review thread only after its real checks pass. Reconcile the current base and required review gates.

## 7. Test plan & evidence

### E-1: Actual platform mechanism
- **Run:** Replacement native fixture with locked release libraries. Independent native Quit and window observations.
- **n:** Two passing replacement process runs, three native requests, two natural zero exits. Historical V1 and V2 artifacts are unavailable.
- **Environment:** macOS 26.7.3 arm64, Tao 0.35.3, Wry 0.56.1, disposable local bundle.
- **Limits:** [Evidence receipt](../engineering/gh451-native-owner-platform-evidence-20261211.md). Not actual KELD Host, application link or installer acceptance. The replacement saves fixed bytes before affirmative reply, not between veto and retry.

### E-2: Integrated acceptance
- **Run:** Existing owner conformance and canonical installed smoke, followed by existing package qualification.
- **n:** 0 executed runs. The planned cases cover both installed locations plus veto and ordinary compatibility controls.
- **Environment:** Final reviewed macOS arm64 tree and sealed artifact.
- **Limits:** Not run. E-1 does not qualify E-2.

## 8. Review gates triggered

Native/unsafe ownership, public API, lifecycle, wire, boot compatibility, and
real installed qualification. No dependency or permission change is proposed.
Joint exact-content approval remains required. No approval is asserted here.

## 9. Perf impact

Unmeasured. Measure actual main service and cleanup latency in T-4. Do not add
an unbounded queue or change existing deadline budgets without owner approval.

## 10. Open questions, blockers & unknowns

### Q-1: Selected renderer compatibility and native intent encoding
Use one shared GH-451 lifecycle allocation and explicit native request decision.
IPC, boot, SDK and lifecycle owners must approve the exact selected encoding.
Approve the proposed one-window native admission scope. Keep zero-window native initiation separate until qualified.
Preserve old bytes. No numeric tag, wire version or boot schema is allocated here.

### Q-2: Main-owner failure and deadline policy
GH-443, GH-446, GH-531 and KEL-96 owners must approve exact custody and bounds.
Distinguish precommit refusal from postcommit failure. E-1 supports the native
mechanism, not product deadline selection or full resource custody.
Approve an acyclic dependency order for committed lifecycle work and actual main-owner release.
Separate store cleanup from lock custody and final Core joins.
Identify every required pre-reply release and any custody that persists until natural exit.

### B-1: Joint contract adoption
- **Status:** open
- **Owner:** GYLDLAB lifecycle/native/IPC owners with GH-1404 and GH-451 maintainers.
- **Impact:** Production native activation and final installed qualification remain blocked.
- **Check:** Record exact joint approved amendment and applicable owner decisions. Do not infer approval from a merged draft or E-1.

### U-1: Full actual owner transfer
UNKNOWN: The real KELD main and Core resources are not yet transferred before
native completion. Establish ownership and actual cleanup evidence in T-2/T-4.
