# Spec: Instance, file and URL handoff ordering
- Status: draft
- Tracker: GH-524
- Owner: @0monish (approval pending)
- Updated: 2026-12-15
- Pin: 0eb3ce203187f35c5276a4237189c906a5220d5a

Source baseline: `0eb3ce203187f35c5276a4237189c906a5220d5a`
Publication: grouped future implementation pack (#517). Documentation only, do not merge.

## 1. Goal & non-goals

Deliver bounded second-instance and native open-file/open-url inputs through the existing app lifecycle. Treat all supplied paths, arguments and data as untrusted.

Non-goals: GH453 owns acquisition and verdict. Association registration and packaged URL/document declarations remain separate.
First native qualification is macOS. Windows argv-based file handling and Linux native inputs require separate qualification.
This draft does not promise durable exactly-once delivery across a host crash.

## 2. Spec refs

- [Owning issue GH-524](https://github.com/gyldlab/keld/issues/524) and its latest public owner decisions.
- [Architecture 05](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/05-webview-and-native.md): native ownership, engine boundary and capability separation.
- [App event owner](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/packages/@keld/electron/src/app.ts).
- [Boot owner](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/crates/keld-core/src/app_session/boot_contract.rs).
- [Native ownership](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/05-webview-and-native.md).
- [Electron app events](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/app.md).
- [Handoff owner issue](https://github.com/gyldlab/keld/issues/524).
- [Ready predecessor GH446](https://github.com/gyldlab/keld/issues/446).
- [Agent Brief](https://github.com/gyldlab/keld/issues/524#issuecomment-6026114931).

Verified baseline: The public issue requests after-ready second-instance delivery and pre-ready file/URL queueing. The current
facade uses a shared app event owner. This draft extends that owner rather than making a new event bus. Historical 16 MiB
transport wording must be reconciled with the current encoded envelope and aggregate queue budget.
The tracker proposes connection on first app API use. Its KEL-142 interpretation is an inference, not an adopted rule.
Q-3 must settle connection timing and listener-only startup without treating connection as Ready.
Host Ready is the actual Host readiness fact. Public ready is the application event, not that fact or a connection.
The proposed public event order must retain the complete applicable GH446 readiness contract.

All proposed API, schema, ownership and permission changes below are future contracts. This documentation PR changes no runtime
boundary and approves none of those changes.

## 3. Acceptance criteria

### AC-1: Deliver one second-instance event after public ready

- **Given:** A losing declared instance during primary startup.
- **When:** Its lock-request call admits a handoff.
- **Then:** The primary emits one second-instance event after public ready emission for the admitted record under the approved current-owner contract.
  The admitted record, elected Host lease and app generation remain eligible.
  The callback receives event, admitted argv, cwd as workingDirectory and additionalData.
  Under the proposed Q-4 refinement, normal sender exit after confirmed admission alone does not discard that record.
- **Negative control:** Flush the admitted queue before public ready.
- **Single fault:** Remove the public ready ordering requirement.
- **At-risk precondition:** The primary admits a handoff during startup.
- **Expected RED:** The second-instance listener fires before the public ready event.

The duplicate-dispatch negative also remains required. Replaying the same admitted record must not emit a second callback.
Check normal sender completion after confirmed admission and before public ready. Require one event after public ready under Q-4.
Under Q-4, also test a healthy losing instance with a valid handoff within the existing budget while the primary starts.
Require the lock call to return false. The loser immediately calls its normal `app.quit()` without a test-only admission wait.
Require exactly one matching second-instance event after public ready, with the expected payload.
A mutation that loses this healthy handoff when the sender quits must fail this check.
Check a distinct retirement case under AC-6. Do not promise delivery for an unconfirmed admission.

### AC-2: Deliver native file and URL inputs after listener registration

- **Given:** The Host admits separate native open-file and open-url intents before public ready.
- **When:** The app registers each listener inside will-finish-launching.
- **Then:** Each admitted intent reaches its listener after will-finish-launching callbacks finish and before public ready.
  The file callback receives event and path. The URL callback receives event and URL. Delivery requires the current eligible owner.
  Q-3 must approve the native input scope separately from instance election.
- **Negative control:** Flush the file queue before will-finish-launching callbacks finish.
- **Single fault:** Remove the file launch-callback completion barrier.
- **At-risk precondition:** A real native file intent is queued during will-finish-launching.
- **Expected RED:** The file callback is lost or arrives before will-finish-launching callbacks finish.

Require successful file delivery after launch callbacks finish and before public ready.
Run the same completion-order positive and negative checks separately through actual native URL admission.
Retain the listener-registration requirement for both inputs.
Under approved Q-3 scope, start each cold launch with the app stopped.
Use a valid, within-budget OS file input to trigger one launch and a URL input to trigger the other.
Require exactly one matching callback with the expected payload after will-finish-launching callbacks finish and before public ready.
Keep separate pre-listener ordering controls for both inputs.
Qualify ordinary native inputs for declared and undeclared applications under Q-3. Include the approved post-release application scope.
Retain all applicable input admission, permission and retirement requirements.
Check native file and URL overflow separately before public ready. Require whole-intent refusal at the approved admission bound.
Preserve admitted records. The refused intent produces no callback or automatic retry. Record the refusal without raw paths.

Q-3 must approve running-app delivery of admitted native file and URL inputs to registered listeners after public ready.
The pinned Electron open-file contract describes event.preventDefault(). Its cancellation behavior remains pending Q-3.
Qualify each callback and its payload separately from startup delivery. Until that decision qualifies, make no running-app parity claim.

### AC-3: Keep received paths outside the grant authority

- **Given:** A path in argv or additionalData has no existing grant.
- **When:** App code attempts to read that path.
- **Then:** The guard refuses the read.
- **Negative control:** Convert a delivered pathname into a host read grant.
- **Single fault:** Grant read authority on receipt of one untrusted pathname.
- **At-risk precondition:** The handoff supplies a pathname with no permitted file-read capability.
- **Expected RED:** The guard admits the unauthorized read.

### AC-4: Refuse an oversized or full-budget handoff atomically

- **Given:** A handoff exceeds the approved record or byte budget. The budget includes queued and in-flight records.
- **When:** The losing instance requests admission.
- **Then:** Its lock verdict stays false, the primary emits no matching second-instance callback (partial or complete) for the refused handoff, and the refusal is diagnosed.
- **Negative control:** Omit the additionalData charge when checking the byte budget.
- **Single fault:** Exclude additionalData from the aggregate admission calculation.
- **At-risk precondition:** All other admission limits pass. The full charge exceeds the remaining byte budget.
  The charge without additionalData fits within that budget.
- **Expected RED:** Admission accepts a record that exceeds the byte budget.

Also mutate prefix enqueue before full validation. The atomic-admission assertion must fail independently.

Check retained-record accounting while delivery is pending. Require the same combined budget after a record leaves the queue.
At either limit, refuse further admission. Observe zero matching callbacks for the refused handoff through queue drain and capacity recovery.
Check a distinct valid request after qualified delivery or disposal returns capacity. Require successful admission and delivery.

### AC-5: Retain bounded duplicate protection after long ingress activity

- **Given:** One authenticated ingress has admitted and completed delivery of more than 64 sequential records.
- **When:** Its first record is replayed during the same ingress lifetime.
- **Then:** Duplicate suppression prevents redispatch, and high-water bookkeeping stays within its approved bound.
- **Negative control:** Forget old dispatched IDs without a retained watermark.
- **Single fault:** Evict the ingress watermark while that ingress can still authenticate.
- **At-risk precondition:** The first record has aged beyond the 64-record queue, but the peer remains valid.
- **Expected RED:** The first record redispatches instead of being rejected as a duplicate.

An independent census must also reject a generation-long unbounded ID set, even if duplicate delivery stays suppressed.

### AC-6: Retire queued data with its generation

- **Given:** A G1 queue holds a unique payload nonce without a user-intent grant.
- **When:** G1 retires and G2 connects.
- **Then:** G2 receives zero callbacks with that nonce, and the owner records a dropped/unknown G1 disposition.
- **Negative control:** Omit only queue retirement and deliver old data into G2.
- **Single fault:** Keep one G1 queue entry eligible for delivery after G1 retires.
- **At-risk precondition:** G1 has a pending nonce at the point G2 becomes current.
- **Expected RED:** A G2 listener receives the G1 nonce.

Test grant lifetime separately. A missing read grant must not hide a replayed data callback.

### AC-7: Release actual lock custody and report current state

- **Given:** The current holder owns the native single-instance lock.
- **When:** A qualified release operation completes.
- **Then:** The Host has released custody, hasSingleInstanceLock is false, and a separate contender acquires.
- **Negative control:** Change only the facade lock boolean while native custody remains held.
- **Single fault:** Clear the facade boolean without releasing the native lock.
- **At-risk precondition:** A contender tries to acquire after the release call reports completion.
- **Expected RED:** The contender cannot acquire despite the reported release.

A subsequent request cannot return stale true from the initial election fact. It follows the separately approved reacquisition
contract or typed unsupported behavior. Test the stale initial-true return and the retained native lock independently.

### AC-8: Authenticate cross-Host handoff before queue insertion

- **Given:** A wrong-app peer, stale elected-holder endpoint or foreign/unqualified sender submits a handoff.
- **When:** The elected Host authenticates the submission.
- **Then:** It rejects the request before queue insertion, and the losing instance's lock verdict stays false.
- **Negative control:** Treat a payload app ID or knowledge of the primary app-link address as authentication.
- **Single fault:** Authorize the wrong-app sender using only its claimed app ID.
- **At-risk precondition:** An unqualified sender knows the primary address and a plausible app ID.
- **Expected RED:** An unauthorized record reaches the queue or the intended event listener.

A qualified sender must still enqueue through that same ingress in an independent positive test.

### AC-9: Order handoff admission against lease release

- **Given:** A qualified handoff authenticates against the current elected Host and races release of that lease.
- **When:** The existing lock/ingress owner orders admission, success acknowledgement and release.
- **Then:** Admission first may insert the whole record and publish one success acknowledgement before release.
  Release first refuses admission with no old-endpoint insertion or success acknowledgement, even if authentication began earlier.
  Release retires undispatched records from the old lease as dropped/unknown. It does not replay them to the next holder.
- **Negative control:**
  - **Single fault:** Use the earlier authentication result without rechecking lease custody at admission.
  - **At-risk precondition:** Authentication succeeded, then release completed before queue admission.
  - **Expected RED:** An old-endpoint record is inserted or a new success acknowledgement is published after release.

Run the admission-first control with actual delivery before release. Separately test admitted but undispatched records at release.
A mutation that publishes a new success acknowledgement after release must independently fail.

## 4. Design

### 4.1 One admitted queue owner

Host owns OS input capture and bounded queue admission. Reuse the existing app-link/event applier for the owning Host to its own Bun.
It is not a losing-Host to elected-Host service. Main has no qualified instance ingress. Before implementation, the single-instance/IPC owners must approve the exact composition using existing primitives. Cover lock-bound endpoint custody, app/peer/holder identity, bounded admission acknowledgement and retirement. Wrong-app/stale-holder/foreign-peer inputs
are refused before enqueue. No new transport is silently selected here.

### 4.2 Proposed bounds

For review, cap the combined admitted record count at 64 per receiving app generation.
Cap their aggregate encoded payload at 64 KiB. Include queued records and records awaiting delivery or disposal.
Account for all retained handoff storage within an approved bounded owner budget, including metadata and buffering overhead.
Keep the existing transport, frame and codec limits. Admit all fields atomically under the same owner.
Moving a record out of the queue does not return capacity.
Return capacity only after the approved delivery or disposal disposition and release of its pending storage.
Account for retained old-generation storage until disposal. Do not reset the owner budget while that storage remains.
These are proposed product limits, not measured safe capacities. Owner approval and pressure tests are required.
For review, refuse a native file or URL intent in full when admission would exceed either bound.
Keep all previously admitted records. Do not enqueue a partial event or retry automatically.
Record a bounded refusal diagnostic without raw payload. Q-1 and Q-3 govern the exact native refusal and user feedback contract.

### 4.3 Trust and grant lifetime

argv, cwd, URLs and additionalData remain data. A verified native user-intent source may request the existing one-shot grant flow.
Merely receiving a pathname never mints a grant. Identity, scope, expiry and consumption are determined by the existing guard
owner. Sanitize diagnostics so raw arguments or local paths are not logged by default.

### 4.4 Delivery guarantee

Retain the approved admission and delivery requirements for each input category.
For instance handoff, preserve the existing sender admission checks.
Instance handoff uses the elected Host lease and eligible app generation.
Native file and URL inputs use their separately approved native-input contract. Instance election is not their defining requirement.
Both require an eligible admitted record and current receiving app owner. Preserve all applicable owner and grant checks.
Deliver each eligible admitted record once under the approved delivery contract.
For instance handoff, Q-4 proposes retention of admitted data after normal sender completion following confirmed admission.
This does not retain authority for new sender requests. Do not require the completed sender to stay alive for delivery.
Unconfirmed admission, abnormal loss and owner retirement retain their approved refusal or dropped/unknown dispositions.
Do not replay those outcomes automatically. Joint owner adoption is required before this refinement qualifies.
Proposed bounded duplicate
protocol: an ordered sequence and one high-water value per bounded live ingress identity, owned with that identity. A sequence at
or below the watermark is a duplicate. Gaps/overflow follow the approved refusal policy. Reclaim a watermark only after that
ingress identity can no longer authenticate, so old packets cannot become new. Retain admitted data independently of live sender authority under Q-4. Approve the live-peer cap and sequence
width/retirement with the ingress owner. No unbounded ID set or eviction that admits old replay. Crash ambiguity stays
dropped/unknown without automatic replay.

### 4.5 Release and schema

Release is an authenticated operation on existing Host lock custody, never pathname unlink. It requires a joint GH453/GH452
amendment separating immutable initial election from current lease state. Electron's release/query behavior is synchronous:
preserve it through an approved existing transport/state barrier, or keep release unsupported until qualified. Never return
completion while still reporting stale custody. Define reacquisition after release explicitly. Extend only the owning generated
schema, and preserve the losing instance's false verdict even when handoff admission fails.

The proposed joint contract orders cross-Host queue insertion, success acknowledgement publication and release under the same
existing lease owner. Authentication alone is not admission. Validate current holder/lease custody at the ordered admission cut.
Instance release closes its handoff admission and retires its ingress identity. Before completion, classify undelivered handoff records as dropped or unknown.
That rule includes handoff records that left the queue but have no proven delivery. The existing owner must define the delivery point and
order in-flight records against release. Keep their storage charged to the approved owner budget until actual disposal. Already delivered records stay delivered without replay. The successor starts with its
own queue and identity. Retained old-owner storage cannot expand the approved budget.
Normal completion of a losing sender is not release of the elected Host lease. Apply the approved Q-4 record disposition.
The native-input disposition remains governed by the separately approved app-owner contract in Q-3.
No old endpoint may insert a record or publish a new success acknowledgement after the release cut. An acknowledgement already
published before the cut can arrive later due to transport delay. It identifies the old admitted record, not current custody or
a delivery guarantee across release. If acknowledgement publication cannot complete before release, do not report success later.
Use the approved refusal or unknown disposition. The GH453/GH452/GH524 owners must approve this ordering before implementation.

### 4.6 Evidence and implementation admission

Use the cited immutable source and re-read live owner claims before implementation. A public issue receipt is reported evidence,
not a test run performed by this drafting session. Reuse current owners and generated contracts. Approval of this draft must not
silently approve an upstream draft dependency. Keep each unavailable native or policy prerequisite visible.

## 5. Boundaries

Future implementation spans existing Core instance/native intent admission, app lifecycle delivery and facade. Do not add a grant
shortcut, new IPC transport, arbitrary URL launcher or protocol-registration implementation.

This specification owns GH-524. The grouped draft PR contains six specifications, three engineering notes and seventeen fixture, evidence and regression-test files. No production runtime changes.
Shared policies, architecture, generated schemas, code and unrelated work remain with their existing owners.

## 6. Tasks

### T-1: Set ingress, queue and lifecycle contracts

- **Blocked by:** none

- [ ] Approve the inter-Host ingress/identity/acknowledgement/retirement composition, bounded ordered duplicate protocol, queue
budgets and lifecycle ordering.
- [ ] Land pending conformance cells first for second-instance, open-file, open-url and will-finish-launching.
  Cite the pinned Electron v44.4.5 event contracts. Record the approved outcomes before T-2.
- [ ] Obtain Q-3 decisions for connection, public event order, native-input scope and cancellation. Resolve the KEL-142 inference.
- [ ] Obtain the joint GH453/GH452/GH524 custody and release decisions under Q-3 and Q-6.
- [ ] Approve the sender-completion and admitted-record lifetime contract under Q-4.

### T-2: Implement bounded host admission and delivery

- **Blocked by:** T-1, #453 T-2, Q-1, Q-2, Q-4, Q-5

- [ ] Qualify the complete applicable GH446 readiness contract before implementing delivery. Require T-1's four conformance cells.
- [ ] Add host admission and existing-link delivery with aggregate budgets, deduplication and retirement in one slice.
- [ ] Qualify the combined queued and in-flight accounting throughout delivery and disposal.

### T-3: Implement ordered native inputs and release semantics

- **Blocked by:** T-1, T-2, #453 T-3, #453 B-3, Q-3, Q-6

- [ ] Wire the approved connection and public event order for both native input sources.
- [ ] Qualify listener-only startup and the applicable GH446 readiness contract. Observe AC-1 and AC-2 public event order separately.
- [ ] Qualify the approved native-input scope and running-app delivery. Record the open-file cancellation disposition.
- [ ] Wire the jointly approved synchronous release/current-state/reacquisition contract into existing app/facts owners.
- [ ] Order the qualified instance-handoff admission/acknowledgement cut and lease release, including retirement of undispatched handoff records.

### T-4: Qualify native and hostile-input acceptance

- **Blocked by:** T-2, T-3

- [ ] Run two-process startup races, Finder-style file/URL fixtures, oversize/duplicate/stale controls and unauthorized read
negatives.

## 7. Test plan & evidence

Every AC has a distinct observable and negative mutation in section 3. Map the resulting tests and evidence rows to GH-524.
Preserve pending-fail/unknown status until the actual implementing commit passes the relevant fixture.

Drive explicit barriers for primary boot, listener registration and contender admission. Record host admission ID and role
generation without logging raw sensitive payload. Native intent provenance requires an actual OS-source fixture. Injecting a
facade event proves only the consumer. Use explicit barriers for authentication-before-release/admission-after-release and
admission-before-release. Count old-endpoint insertions and success acknowledgement publications across the release cut.
Distinguish delayed arrival of a pre-release acknowledgement from a new post-release acknowledgement.
Apply AC-9 and the existing lease-release acceptance to queued and in-flight instance handoff records.
Require the existing dropped/unknown disposition and no successor delivery under AC-9.
Test file and URL admission at the approved budget boundary before public ready. Observe refusal and unchanged admitted records.
Check record and byte limits independently while delivery is pending.
Observe retained storage and admission capacity across delivery, disposal and generation retirement.
Verify normal admission after the approved owner returns capacity.
Check confirmed admission followed by normal sender completion before public ready. Observe one event after public ready under Q-4.
Run the AC-1 healthy, within-budget loser through the normal false-verdict and immediate `app.quit()` path during primary startup.
Do not insert a test-only sender wait for admission. Observe exactly one matching callback after public ready.
Keep the existing acknowledgement timing, unconfirmed admission and replay rules unchanged.
Record qualification against the complete applicable GH446 readiness contract.
Record Host Ready independently. Observe will-finish-launching completion, startup native callbacks, public ready, then second-instance.
Apply AC-2 completion-order acceptance independently to file and URL delivery.
Under approved Q-3 scope, qualify a separate OS-triggered cold launch for each input.
Qualify the approved native-input scope and default-action disposition independently of instance handoff.
Keep the record within the existing budget until its approved disposition. Qualify unconfirmed admission separately.

Documentation validation in this batch covers immutable reference/readback, all ten sections, independent controls,
source-versus-proposal wording and file limits. Runtime, native and original-app tests are planned, not executed. GitHub CI status
belongs to the exact published head. A documentation-only green run does not prove platform behavior.
The user restricted this session to GitHub. Local `just ci`, native execution, hooks and machine session closeout were not run.
Official upstream GitHub sources were used within that source restriction. No Context7 or external-machine evidence is claimed.

### E-1: Source baseline inspection

- **Run:** `git show 0eb3ce203187f35c5276a4237189c906a5220d5a:packages/@keld/electron/src/app.ts` and inspect app event ownership.
- **n:** 1 pinned source revision.
- **Environment:** Git repository with source pin `0eb3ce203187f35c5276a4237189c906a5220d5a`. Documentation review only.
- **Limits:** Source inspection does not qualify native input, inter-Host ingress, grant isolation or exact-once behavior.

### E-2: Planned GH-524 runtime and OS acceptance

- **Run:** Not executed. Run the separate AC-1 through AC-9 positive and negative fixtures during implementation.
- **n:** 0 native acceptance runs.
- **Environment:** Exact implementing revision and qualified native host/device must be recorded at execution.
- **Limits:** No acceptance result is claimed for second-instance, file/URL ordering, release, replay or authenticated ingress.

## 8. Review gates triggered

Permission model, wire protocol and public API. GH453/GH446 owner alignment.

Status remains draft. Implementation admission requires the exact owning decisions in section 10 and approval of this contract.
Draft PR publication is not that approval.

## 9. Perf impact

Bound all pending handoff storage by bytes and item count, including bookkeeping. Measure worst-case drain latency at the approved caps. No
latency or durable-delivery claim is made.

No numerical product performance claim is made without a reproducible pinned workload, environment and receipt.

## 10. Open questions, blockers & unknowns

### Q-1: Queue limits

Approve the proposed combined 64-record/64-KiB limits or replace them with receipted bounds.
Approve accounting for queued, in-flight and retiring storage under the existing owner.
Approve the retained-storage bound and the delivery or disposal witness that permits capacity return.
Approve whole-intent refusal and no automatic retry for native file and URL overflow.
Resolve native feedback with the Q-3 owner before implementation.

### Q-2: Role-loss disposition

Approve explicit dropped/unknown behavior across role or host loss and the user's retry surface.

### Q-3: Native intent and release ordering

Approve native user-intent provenance, lifecycle schema and mirror release ordering.
Resolve the first app API use and listener-only connection requirement against KEL-142 and GH446.
Connection alone must not publish ready. Retain the complete applicable [GH446 owner readiness contract](https://github.com/gyldlab/keld/issues/446#issuecomment-6371650353).
Host Ready alone does not qualify public readiness. No new readiness mechanism is selected here.
Approve the public event order in AC-1 and AC-2. Resolve late observer behavior without inventing a retroactive ready event.
Approve the native-input scope for applications with and without declared instance election and after qualified release.
Retain all applicable input admission, permission and retirement requirements.
Approve running-app file and URL delivery separately from startup.
Approve open-file preventDefault behavior or record an explicit compatibility divergence with its owner and acceptance.
Do not claim full Event compatibility from the event argument alone.

### Q-4: Cross-Host ingress

Approve the missing losing-Host to elected-Host ingress using existing IPC primitives, including
wrong-app/foreign-peer/stale-holder authentication and acknowledgement semantics.
Approve the proposed lifetime of admitted data after normal sender completion.
Distinguish admitted data from continuing sender authority. Retain the current-owner and bounded-storage requirements.
Approve unconfirmed admission and retirement dispositions before implementation.

### Q-5: High-water retention

Approve bounded ingress identity/high-water retention and pressure/replay behavior. The combined 64-record limit does not bound
generation-long duplicate history by itself.

### Q-6: Lock state and reacquisition

Jointly approve GH453 initial/current lock-state distinction, synchronous release completion and post-release reacquisition
without stale success.

### U-1: Real native acceptance remains unverified

The implementing commit and qualified OS device have no recorded acceptance result in this draft. E-2 remains unrun.

Independent review must refute or fix concrete findings on the published revision. Remaining platform qualification is an
acceptance gap, not evidence of a completed feature.
