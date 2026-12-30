# Spec: Cancelable two-phase application quit
- Status: draft
- Tracker: GH-451
- Owner: @0monish (delegated design choices recorded, joint approval pending)
- Updated: 2026-12-15
- Pin: 0eb3ce203187f35c5276a4237189c906a5220d5a

Tracking: GH-451 (#517). Documentation only, do not merge.
The 26 November council selected the conditional Host-owned design under user delegation for GH451.
Its agent-authored decision is not human approval, joint adoption, runtime implementation or native acceptance.

## 1. Goal & non-goals

Define the full macOS quit transaction: synchronous before-quit intent, per-window veto, will-quit veto and one host-owned
terminal exit. A veto preserves a dirty document unless a separate authorized terminal operation has committed.

Non-goals: Updater quitAndInstall, app.exit, renderer beforeunload parity, Windows shutdown and Linux qualification remain
separate. GH563 owns the menu adapter.

## 2. Spec refs

- [Owning issue GH-451](https://github.com/gyldlab/keld/issues/451) and its latest public owner decisions.
- [Architecture 05](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/05-webview-and-native.md): native ownership, engine boundary and capability separation.
- [Current facade](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/packages/@keld/electron/src/app.ts).
- [Close owner](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/specs/gh531-window-registry-close-state-machine.md).
- [Lifecycle owner](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/crates/keld-core/src/lifecycle.rs).
- [Electron browser state machine](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/browser.cc).
- [Observed quit/veto sequence](https://github.com/gyldlab/keld/issues/451#issuecomment-6381751800).
- [Scoped D2 decision, preserved](https://github.com/gyldlab/keld/issues/451#issuecomment-6561125711).
- [W7 historical terminal review candidate, corrected in this tree](../engineering/gh451-terminal-commit-review-w7.md). This spec takes precedence.
- [GH-523 draft AC-7 and shared terminal owner](gh523-host-authorized-app-exit.md#ac-7-exit-and-quit-commit-only-one-terminal-decision).
- [User-delegated GH-451 design selection](https://github.com/gyldlab/keld/issues/451#issuecomment-7182471840).
- [KEL-96 conditional lifecycle amendment, merged draft #1603](https://github.com/gyldlab/keld/blob/57a2c9c6fac401a29ec50eefba82eef21530334f/docs/specs/kel96-gh451-quit-order-amendment.md). Merging that draft did not adopt its contract.
- [Current IPC negotiation and receipt-consumption proposal](../engineering/gh451-conditional-quit-ipc-amendment.md). Joint adoption remains pending.

Verified historical baseline: app.quit returned a Promise and refused live windows with KELD-COMPAT-012.
[Current public facade](https://github.com/gyldlab/keld/blob/9ad098959dd9c3c22a873b9de3b0af2e51772305/packages/@keld/electron/src/app.ts#L425-L458) supports eligible installed-app window close/veto; this is not full transaction qualification.
The [GH451 source closeout](https://github.com/gyldlab/keld/issues/451#issuecomment-8164759677) retains full conformance and exact native dirty-window acceptance as open work.
The public D2 comment approves the scoped preflight contract. It is not proof of landed code or full native, multiwindow or Dock behavior.

All proposed API, schema, ownership and permission changes are future contracts. No runtime boundary changes.
GH451-side selection does not authorize joint contract, schema or permission changes.

## 3. Acceptance criteria

### AC-1: Before-quit veto

- **Given:** One live clean window, eligible new direct Quit, a before-quit veto listener, no competing terminal winner.
- **When:** The facade starts the attempt.
- **Then:** Listener runs once before return. Promise fulfills; no `close`, window destruction or terminal Host action.
  A separate terminal winner retains its own cause and cleanup.
- **Negative control:** Remove veto branch.
  - **Single fault:** Remove the before-quit veto branch.
  - **At-risk precondition:** Live clean window, vetoed Quit, no competing terminal winner.
  - **Expected RED:** First native-close counter becomes nonzero.

An otherwise identical unvetoed control must increment that counter; vetoed Quit must leave it zero.
Check listener throw for the same fulfillment; next eligible call gets fresh Promise and callback.
Apply the pinned refusal and no-replay baseline. If adopted, qualify the pending-Bind refinement in T-2.

### AC-2: Two clean windows and physical close receipts

- **Given:** two clean windows
- **When:** one quit cycle starts
- **Then:** Each window receives its own GH531 close request. Both actual terminal window receipts precede `will-quit` and `quit`.
  Suppress `window-all-closed` only while quitting stays active.
- **Negative control:** Complete the app transaction from close-request issuance instead of destruction receipts.
  - **Single fault:** Complete the transaction from close-request issuance rather than physical destruction.
  - **At-risk precondition:** Two clean windows exist. One quit cycle starts.
  - **Expected RED:** Will-quit or quit precedes authenticated physical Destroyed receipts.

### AC-3: Veto does not stop remaining close requests

- **Given:** A current eligible two-window attempt without a separate terminal winner.
- **When:** The facade applies the matched ReplyApplied Veto.
- **Then:** Active quitting resets. Each selected close request still runs. A later explicit last-window destruction emits window-all-closed.
  A local listener result or public settlement alone does not prove the matched veto.
- **Negative control:** Stop the sweep at the first veto, or retain active quitting after that veto. Each mutation has a separate assertion.
  - **Single fault:** Stop the sweep at the first veto.
  - **At-risk precondition:** Either window in the two-window oracle fixture vetoes. The sweep runs.
  - **Expected RED:** The other window lacks its close request or suppression remains after matched veto.

Check timing and held receipts under #1603 AC-1. Retain the separate terminal-winner case.
Verify the other suppression reset conditions in Q-2. Retirement clears only the retired role's suppression.

### AC-4: Asynchronous Save and second Quit

- **Given:** draw.io's matched veto and asynchronous save on the surviving role. No separate terminal operation has committed.
- **When:** The final window closes
- **Then:** window-all-closed can trigger a second app.quit and a second before-quit, followed by will-quit and quit.
- **Negative control:** Use remembered application intent as the suppression flag. The second before-quit must disappear and fail.
  - **Single fault:** Use remembered application intent as the suppression flag.
  - **At-risk precondition:** The draw.io sequence includes veto, asynchronous save and destruction. The final window closes.
  - **Expected RED:** The second before-quit is missing following the final window destruction.

### AC-5: Will-quit veto and fresh retry

- **Given:** zero windows, a will-quit veto, and no independently committed terminal operation
- **When:** the current live owner confirms noncommit and settlement of the original preparation. The receipt/no-late barrier completes
- **Then:** The veto leaves the Host alive. A fresh explicit retry may start on the same eligible role.
  If retry starts at zero windows, unvetoed success emits before-quit, will-quit, then quit; no close or window-all-closed fires.
  Local veto settlement alone does not authorize another effect. Held, unknown or failed cancellation cannot release the queued retry.
  An actual failed writer retires that generation. No successor replay or forceful fallback.
- **Negative control:** Leave the application permanently in Quitting after a will-quit veto.
  - **Single fault:** Leave the application permanently in Quitting after a will-quit veto.
  - **At-risk precondition:** Zero windows and a will-quit veto. Exact cancellation, original preparation settlement and receipt release are confirmed.
  - **Expected RED:** The Host exits on veto or the retry lacks its required event sequence.

Hold the Cancel reply and its independent no-late witness separately. Local public cancellation may fulfill. Both owner proofs must permit retry before it emits a new before-quit or Prepare. Inject actual writer failure. Reject the queued retry.

### AC-6: Native Dock Quit uses the veto owner

- **Given:** Dock or another non-menu OS quit source and a dirty window
- **When:** quit is requested
- **Then:** it reaches the same veto owner and never directly terminates the host.
- **Negative control:** Allow the native terminate callback to bypass the authenticated quit-intent path.
  - **Single fault:** Allow the native terminate callback to bypass the authenticated quit-intent path.
  - **At-risk precondition:** A dirty window exists. Dock or another non-menu OS source requests Quit.
  - **Expected RED:** The dirty window loses its veto or Host terminates directly.

### AC-7: Nested synchronous Quit coalesces

- **Given:** a nested quit during a current synchronous callback
- **When:** it re-enters the facade
- **Then:** It returns the same Promise object. It does not wait for native close/save work or emit another before-quit.
- **Negative control:** Await host shutdown on the calling JS stack or create a second overlapping sweep.
  - **Single fault:** Await host shutdown on the calling JavaScript stack.
  - **At-risk precondition:** A nested Quit re-enters the facade during a current synchronous callback.
  - **Expected RED:** The caller blocks on native close/save or overlapping sweeps begin.

Reject a distinct Promise for the active attempt, including repeat calls after public settlement.
A distinct queued retry follows AC-5 and section 4.3. Require its own Promise.

### AC-8: Replacement window and Opening gate

- **Given:** a closed listener creates a replacement window or a create reservation is still Opening
- **When:** the original sweep has received all destruction receipts
- **Then:** Host admission to WillQuit linearizes at the authenticated Prepare cut. Require physical release and an authoritative empty registry (including Opening and Closing). A later admitted Create permanently invalidates that token and prevents its
  Commit, even if the Create fails before delivery. Suppress the callback if invalidation is already observed. Neither a
  Prepared nor a Status reply proves registry emptiness at a later JS callback start.
- **Negative control:** Treat an exhausted sweep snapshot as an empty current registry. The replacement-window survival counter must fail.
  - **Single fault:** Treat an exhausted sweep snapshot as the current empty registry.
  - **At-risk precondition:** A closed listener creates a replacement window or a create reservation is still Opening. The original sweep has received all destruction receipts.
  - **Expected RED:** Prepare is granted against a nonempty registry, or the invalidated token commits.

Hold the Prepare reply and, separately, a recovered Prepared Status reply. Admit Create before JS dispatch. Check that known
invalidation suppresses the callback, and that an unobserved intervening Create still prevents Commit. The proposed Host cut
semantics require explicit approval. If callback-start emptiness is required instead, obtain a separate proven coordination
mechanism before implementation. No stale reply grants terminal authority.

### AC-9: Zero-window terminal/Create serialization

- **Given:** a zero-window app.quit immediately followed by BrowserWindow creation
- **When:** the existing host owner serializes admission
- **Then:** an accepted Create prevents premature terminal quit, or a committed terminal fence rejects Create before a native window exists.
- **Negative control:** Use a stale zero-window snapshot and admit Create after terminal commitment. Assert that no orphan native window can survive.
  - **Single fault:** Use a stale zero-window snapshot and admit Create after terminal commitment.
  - **At-risk precondition:** A zero-window app.quit is immediately followed by BrowserWindow creation. The existing host owner serializes admission.
  - **Expected RED:** An orphan native window survives after terminal commit.

### AC-10: Reversible preparation, exact retirement and one terminal winner

- **Given:** a qualified Prepared attempt races a newly admitted Create, CreateWithPreload, or authorized GH-523 Exit.
- **When:** the existing lifecycle/registry owner orders admission and terminal commitment.
- **Then:** Create invalidates the old token even if the build fails and the registry returns to zero. Exit committing first
  fixes its cause/code and invalidates Quit. Quit committing first fixes its cause/code. The losing operation cannot claim a
  successful receipt, or report a live-link Retained if an independent terminal winner has committed. No second tail runs.
- **Negative control:**
  - **Single fault:** Permit an invalidated token to reserve terminal shutdown after a transient admitted Create.
  - **At-risk precondition:** the admitted Opening has already failed before Commit checks the census.
  - **Expected RED:** the retired token commits or ends a surviving session.

Exercise both Exit/Quit admission orders, including invalid Exit and exact winning status. Independently mutate cause/code overwrite.

### AC-11: Retained link and same-attempt reconciliation

- **Given:** a qualified conditional operation receives Retained, confirmed Cancel, or loses an acknowledgement.
- **When:** the same current link observes a response or obtains an ordered exact-attempt Status result.
- **Then:** Proven noncommit permits a fresh attempt only after settlement of the original preparation. The link must remain eligible without a terminal winner. Nonexecution of a new refused call alone does not establish settlement.
  Prepared authorization is valid at its ordered Host cut, not a later callback-time census. Consume it at most once subject to
  observed invalidation and the final Commit recheck. Known Commit acceptance fences once. Both facade and API converge on the
  same disposition. Indeterminate stays blocked. Generation retirement is not proof of noncommit.
- **Negative control:**
  - **Single fault:** allow a fresh terminal effect before an ambiguous prior operation has an authoritative disposition.
  - **At-risk precondition:** the original operation may have committed although the reply was lost.
  - **Expected RED:** a second effect, wrong-token continuation, duplicate fence or premature success occurs.

Test separate lost Prepare, Cancel and Commit acknowledgements, mismatch, retirement, stale Prepared and correlation reuse.
Hold the original or recovered Prepared reply across Create or competing Exit. No stale success may admit Commit. Distinguish
proven cancellation from a losing attempt after a committed winner, and unknown effect from actual nonexecution.
The real allocator must prevent reuse before write. An old/unselected peer sees no new conditional choreography or frames.
The existing separately approved legacy path and bytes are unchanged.

### AC-12: Reversible FS drain and one terminal reservation

- **Given:** an admitted FS call still owes a real terminal Reply/Err when conditional Commit begins.
- **When:** the existing owner pauses further reader admission and drains while Running.
- **Then:** the terminal reply and lease settle before the final locked check and one reservation. Retained restores the same
  live dispatch path only when no independent terminal winner exists. No second full Quit call or early reserve can lose the
  admitted reply. A competing Exit must obey the shared owner and the already owed reply/lease obligations, not bypass the pause.
- **Negative control:**
  - **Single fault:** reserve terminal shutdown before the admitted FS terminal reply is written.
  - **At-risk precondition:** an admitted worker has a reply that needs the running-state transition/writer path.
  - **Expected RED:** the reply disappears, a lease remains, or cleanup cannot complete.

Hold an actual FS reply/lease while Exit races Draining, then exercise each winner order after the obligations settle. Prove
one reservation, exact cause/code/receipt and one cleanup tail, or a separately qualified non-success outcome on transport
failure. The isolated shared-winner model does not exercise this real I/O or Exit admission.

### AC-13: Native reply and actual termination are separate witnesses

- **Given:** a qualified native Quit strategy and a real signed disposable original with held cleanup work.
- **When:** the OS requests Quit, including while a native event callback is active.
- **Then:** veto or precommit refusal keeps the app alive when no independent terminal operation commits. The canceled Quit
  never claims the other winner. Success is not reported before the required pre-reply obligations
  complete. If delayed reply is selected, the live Host sends one matching main-thread reply. Observe its natural kernel exit independently afterward. No successful exit is inferred from a reservation or a model.
- **Negative control:**
  - **Single fault:** publish successful native reply before an owned cleanup worker has finished.
  - **At-risk precondition:** the worker is held by the test and terminal reservation has committed.
  - **Expected RED:** the native success observation precedes the cleanup obligation.

Exercise nonresponsive precommit and failed postcommit cleanup separately. Both require approved bounded non-success behavior.

## 4. Design

### 4.1 One transaction owner

Proposed phases are Idle, BeforeQuit, Closing, Prepared, WillQuit, Draining and Terminal. GH531 remains the sole window-close
owner. Before-quit veto has no Host close effect. Before the selected sweep, establish one reversible generation-bound active
quitting/suppression owner. This is not terminal reservation. Apply Q-2's reset rules, not optimistic cancellation.
Selected requests finish while the role survives without another terminal winner.
Facade owns suppression. Host retains GH531 release and
LastWindowClosed facts. Bind each close to the exact existing GH531 window, document, generation and close sequence. Include a Merged result from an earlier close. No older attempt's terminal authority transfers. An exhausted snapshot,
CloseRequested, user-facing closed or Allow is not physical Destroyed. Use the existing bounded receipt owner.

Only authenticated preparation by the current role can authorize will-quit under the existing ordered lifecycle/registry cut. Require physical release and an authoritative empty census including Opening/Closing. Admission linearizes at Prepare. The reply
does not establish a later JS callback-time census. Prepare is reversible and mints one bounded attempt token. An admitted
Create, CreateWithPreload or adoption invalidates it at admission even if the build later fails. This includes the interval between
the original/recovered Prepared reply's Host cut and callback dispatch. Suppress a callback on observed invalidation. The
final Commit check must reject the token regardless of delivery timing. Will-quit veto or throw cancels the exact token.
For Commit, pause further reader admission reversibly. Keep Running until admitted FS terminal replies and leases settle. Do not hold their required locks. Then recheck the exact token, current role, registry and drain under the existing serialization. Reserve once and enter the existing post-reservation tail once. Never run the full
legacy Quit again after reservation. Refused/Retained and unknown terminal effects are distinct.

GH-523 AC-7 and KEL-96 must share this single terminal decision. An independently validated authorized Exit committing first
invalidates the reversible Quit and fixes cause/code. Quit winning first fixes its own cause/code. The losing operation cannot
overwrite the winner, repeat terminal cleanup or claim its receipt. A competing committed terminal is a distinct disposition
from Retained/nonexecution on a live link. If the losing caller cannot obtain authoritative status, its effect stays unknown.
Both terminal paths must respect outstanding FS terminal replies/leases and one reader/cleanup owner. A same-reader Exit
queued during Draining is not yet admitted. An independently eligible contender must satisfy the same outstanding drain
obligations before the first successful final locked reservation. A failed drain is non-success/unknown. Resume only on
proved noncommit and settled obligations, otherwise retain exact failure custody under the existing owner.
No early reserve or dropped reply is allowed to manufacture success. Joint owners must approve that ordering in GH-523 and
KEL-96. This adds no Exit API or unilateral policy change to GH-451.
Do not add a second lifecycle/registry owner, terminal timeout or permission grant.

### 4.2 Source and ordering

An eligible directly initiated facade attempt emits before-quit synchronously. Coalesced calls emit no new event.
A queued fresh retry begins only under section 4.3. Refused calls follow the pinned baseline.
Host/OS intent enters the same coordinator. Use the existing authenticated Main link.
The pinned oracle observes W2 then W1. Record creation order, native receipts and any divergence. A JS-only model cannot prove parity.

### 4.3 Return contract and recovery

Retain the approved D2 nonblocking Promise<void> contract. Public handoff settlement is separate from the private attempt and outcome.
Preserve D2 veto, exception and same-Promise requirements. This includes reentry while the attempt remains active after public settlement.
Do not await native close/Save from a callback that must finish. Apply AC-3's matched-veto and continuation rules.
Under the proposed GH563 Q-1 contract, a delayed native menu repeat retains its original attempt disposition.
It cannot initiate a fresh transaction after veto. A distinct eligible user request may start a fresh attempt.
Joint owners must approve this distinction before enabling the broader menu path.
After owner approval, the qualified conditional path replaces the baseline live-window `KELD-COMPAT-012` refusal with the GH531 sweep.
The conditional path still requires Ready and the exact Q-3 binding. An unbound selected role does not start the sweep.
Merged draft #1603 AC-7 retains unavailable Quit before Bound. Its automatic last-window intent never waits for Bind.
Q-1 and Q-3 propose a separate refinement for an explicit call after Ready during in-flight Bind.
If adopted, require synchronous D2 local before-quit preflight on the initiating call.
This required preflight is not implemented in the current facade.
A listener veto or thrown exception must cancel Quit before creating any pending intent.
Coalesce nested and repeated calls into the same Promise while that preflight or its pending intent remains active.
Preserve one pending intent only after successful preflight. Local preflight does not admit conditional Host work.
Do not emit before-quit again when Bind settles. Require completed preflight and qualified Bind before admission.
Only the same eligible current bound role without a terminal winner can admit that intent.
Failed Bind or role retirement settles the caller without retry.
The proposed deadline covers Bound, its control-release proof and admission.
If admission has not occurred before the deadline, settle the caller once under the approved refusal contract.
Later proof cannot admit or resettle the ended intent. Public settlement does not prove control retirement.
Joint owners must approve the preflight, deadline, clock, admission ordering and error.
The refinement requires a joint amendment to #1603 AC-7. Until adoption, retain refusal and no automatic replay.
Keep the existing pre-Ready refusal and unselected or Legacy behavior unchanged. Preserve other typed refusals and the scoped
single-window handoff. The selected multiwindow rule extends first qualified handoff, not all acknowledgements. Settle the public Promise once. Require the first authenticated current dispatched close sequence or a valid correlated CloseRequested/Merged. AlreadyClosing requires an already bound genuine sequence.
A bare send is not settlement. Complete the entire selected newest-first sweep despite settlement or veto, retaining
each exact private receipt. Two council reviewers selected this rule. One preferred all ACKs. Test a held other ACK
while a callback needs the public Promise, and late error custody. No void migration is selected.

Before-quit veto/throw fulfills scoped cancellation with no Host effect by this attempt. A typed error before public
settlement rejects once. After settlement report the original cause through the existing attempt error owner without
resettling or clearing a successor. Existing scoped close-handoff failure retirement stays unchanged. Conditional
unknown retains the original private reconciliation authority instead of blindly retiring the link.
Zero-window success requires known Commit Accepted and local admission/fence completion, not Prepared. Retained or
refusal follows the applicable typed error contract. Known acceptance survives local failure. Reject if pending,
otherwise report a late error. Will-quit veto/throw fulfills local cancellation if pending but private Cancel/Status
must establish settlement of the original preparation before another effect. Nonexecution of a new refused call alone is insufficient.
Keep the preparation in custody under merged draft #1603 B-3. One subsequent explicit retry may queue with its own Promise.
Coalesce further retry calls into that Promise. Start fresh before-quit when the prior settlement qualifies.
Require proven noncommit, settled preparation, the same qualified current link and no terminal winner. Unknown/retirement/winner rejects the retry.

Negotiate conditional support through the existing trusted link owner before starting new conditional choreography.
Do not infer support from Ready, package version or a successful legacy Quit. Preserve existing legacy wire and behavior.
Typed Retained or confirmed Cancel keeps the same live link only when no independent terminal winner has committed.
Commit Accepted proves one irreversible reservation, not clean
exit or public quit event. A known commitment remains known even if subsequent local fencing or cleanup fails.

For an ambiguous reply, the existing allocator and Host owner retain the original operation and identity. Retain the current authenticated link, role, attempt and token when known. Ordered read-only Status on the same link uses a distinct correlation. It returns
the exact authoritative disposition, including invalidated rather than stale Prepared. Do not reuse an unresolved identity,
start a fresh effect, reconnect, replay or downgrade to forceful Quit. The API and facade must converge on the same original attempt. Continue Prepared authorized at the ordered cut at most once. Keep the observed-invalidation and final Commit checks.
Settle confirmed Cancel/Retained without repeating callbacks, or fence a known Accepted once. A competing committed winner
is not this attempt's acceptance or Retained. Missing/mismatched/retired/indeterminate status remains unknown. Retirement revokes the old role's authority. It never proves noncommit, erases a known committed cause or permits replay on a successor.
Keep unknown custody fenced until an authoritative outcome or an approved terminal/retirement disposition establishes what
may proceed, without assuming nonexecution.
Use a bounded existing-owner record. The current authenticated link admits at most one active conditional attempt and one unresolved original effect. Reserve its allocator identity before send, including against ordinary calls.
Serialize Status with a distinct correlation. Select explicit exact receipt-consumption confirmation for reclamation.
Release only after ordered proof that the original cannot execute again and late delivery cannot alias. Missing or
ambiguous confirmation retains the record and fences new conditional effects at capacity. Do not evict by time or
pressure. Preserve a known committed winner separately in the lifecycle owner, including after link retirement.
The IPC owners must choose and approve the exact schema, confirmation and retirement mechanism. No tags or deadlines
are allocated here.

### 4.4 Native terminal boundary

Only the ordered Host terminal owner may end the process. Current native cancellation remains the safe scoped behavior.
It is not proof of successful OS Quit. The council selects delayed AppKit reply only as an experiment candidate under GH443.
Reject immediate termination on initial OS intent. A delayed strategy must prove real callback progress in and outside native
modal dispatch. Veto/precommit refusal denies that native request and keeps the app alive absent a separately committed
terminal winner. The live main-thread owner sends one correlated success reply only after proof of all required obligations. These include actual window release, terminal commitment and pre-reply cleanup. Observe the Host's own kernel exit independently after that reply. Requiring its own exit before reply is circular.
For the proposed GH1404 single-renderer scope, follow its one-window admission boundary.
A new zero-window native request retains the refusal policy. Ordinary explicit Quit is not restricted by that scope.
A postcommit failure cannot roll back the committed cause or promise restored windows. The native/cleanup owners must approve
bounded precommit nonprogress and postcommit failure dispositions. No deadline or native strategy is enabled by this draft.

### 4.5 Contract integration

A host-to-app quit-intent payload must reuse the existing lifecycle schema and its single allocation ledger. Preserve the scoped
GH563 QuitRequested decision. Do not independently allocate another tag. KEL-96 pre-Quitting and suppression wording must be
amended by its owner before implementation approval. No architecture changes are approved by this draft.

### 4.6 Evidence and implementation admission

Use the cited immutable source and re-read live owner claims before implementation. A public issue receipt is reported evidence,
not a test run performed by this drafting session. Reuse current owners and generated contracts. Approval of this draft must not
silently approve an upstream draft dependency. Keep each unavailable native or policy prerequisite visible.

## 5. Boundaries

Future implementation spans the Electron app facade, Core lifecycle coordinator and existing macOS native quit adapter. Do not
rewrite GH531, invent another transport, alter deadlines or edit scoped unpublished work.

GH451 owns this spec. The draft PR contains six specifications, three notes and seventeen fixture/evidence/regression files. No runtime changes.
Shared policies, architecture, generated schemas and unrelated work remain with their existing owners.

## 6. Tasks

### T-1: Record pending conformance and veto-reset fixtures
- **Blocked by:** none

- [ ] Record pending conformance cells and literal phase/order fixtures, including the veto-reset and second-quit oracle. Preserve
scoped D2 behavior until the joint contract is approved.

### T-2: Implement the facade-to-Host transaction and GH531 sweep
- **Blocked by:** T-1, Q-1, Q-2, Q-3, Q-4, Q-5, Q-6

- [ ] Implement one facade-to-host quit transaction. Include the GH531 per-window sweep, the zero-window `will-quit` branch and all veto negative controls.
Test closed-listener replacement, Opening and same-turn zero-window Quit/Create against the current registry.
Implement only the approved existing-owner transaction. Use that transaction for retained-link/status reconciliation, the shared terminal decision and the FS drain.
Implement conditional exact-generation retirement, failed-writer custody and independent receipt/control reclamation here, not in the native task.
Preserve known terminal outcomes and unknown errors across retirement.
Before wiring, verify API/facade convergence, held Commit/Cancel, failed FS writer controls, no successor replay and old-peer refusal.
Qualify AC-1 and AC-7 with exact callback and Promise observations. Check the pinned pre-Bound refusal and no replay.
If adopted, qualify the explicit-call refinement: synchronous preflight, veto, exception, coalescing and successful admission.
Require one callback, no conditional work on cancellation or expiry, and no duplicate event after qualified Bind.
Check expiry with a missing Bound or missing proof. Observe no late admission or resettlement.

### T-3: Wire qualified non-menu native Quit and OS reply custody
- **Blocked by:** T-2, Q-3, Q-7, Q-8

- [ ] Wire the qualified non-menu native Quit adapter into the same coordinator. Qualify exact native intent and reply custody.
Reuse the conditional role-retirement contract from T-2. Reject bypasses and stale native intent.

### T-4: Run real macOS original-app conformance
- **Blocked by:** T-2, T-3

- [ ] Run real macOS clean/dirty/two-window/zero-window fixtures and original draw.io save/cancel/retry. Move only this issue's
evidenced cells to pass.

## 7. Test plan & evidence

Map each AC's distinct observable, negative mutation, tests and evidence to GH-451. Check delivered `quit`: Event object, then the winning integer exit code.
Keep pending-fail/unknown until the implementing commit passes the fixture.

Use a fake authenticated link for deterministic sequencing, then real macOS process/window receipts. A model cannot establish Dock
delivery or natural process exit. Observe native window identity, role generation and terminal cause separately. Drive
acknowledgements rather than sleeping.

Documentation validation in this batch covers immutable reference/readback, all ten sections, independent controls,
source-versus-proposal wording and file limits. Full runtime, native and original-app acceptance tests are planned, not executed. GitHub CI status
belongs to the exact published head. A documentation-only green run does not prove platform behavior.
The original documentation-only session was restricted to GitHub. The later isolated model and specification-check evidence
is identified separately. No full runtime or native acceptance is claimed from these documentation checks.

### E-1: Historical documentation-only review (no native acceptance)
- **Run:** The original GitHub-only drafting session reported source readback and documentation checks, not an executed native-app test.
- **n:** 0 native or installed-app acceptance runs.
- **Environment:** GitHub-only spec publication at source baseline 0eb3ce203187f35c5276a4237189c906a5220d5a. No real macOS original app was exercised.
- **Limits:** Documentation checks do not establish GH-451 runtime, veto, Dock, terminal/cleanup or signed draw.io conformance.

### E-2: Technical council and local nonshipping evidence
- **Run:** independent six-lane technical review of the combined local draft and its owning contracts. Standalone Rust projections
  and Bun scripted model tests were reported in the issue handoff. These are not authenticated/native acceptance.
- **n:** 22/22 current Rust projection/model tests (including four shared-decision additions). Earlier combined 66/66 Bun tests.
- **Environment:** isolated macOS prototype `24187ab15e6294493bf8790e35092d214b109ee8`. Prior combined `9bfb73eff`.
- **Limits:** no real new wire, OS Quit, physical cleanup, process exit, public API migration or owner approval. The four
  shared-decision model additions use simulated reservation outcomes and already validated input. They do not prove malformed
  Exit-code validation, actual owed FS reply/lease settlement, winner-overwrite mutation, cleanup or parent process status.
  Council approved
  architecture direction, requested contract revision and withheld production/native approval.

## 8. Review gates triggered

Public API and wire protocol. Lifecycle/KEL-96 owner amendment. Unsafe review only if the selected native adapter adds a
sanctioned FFI call.

Status remains draft. The agent-authored user-delegated record selects GH-451-side design semantics, not joint owner
approval or independent human sign-off. Implementation admission requires the remaining owning decisions in section 10
and independent exact-content review. Publication cannot approve wire allocation, architecture amendment, native behavior
or release. Isolated test candidates may verify the selected semantics without changing production.

## 9. Perf impact

One bounded snapshot of existing registry IDs per active quit. Measure UI dispatch latency and retained entries during a vetoed
sweep. No latency or startup improvement is claimed.

No numerical product performance claim is made without a reproducible pinned workload, environment and receipt.

## 10. Open questions, blockers & unknowns

### Q-1: D2 settlement and exception contract
Selected on the GH-451 side: first qualified handoff and exact private outcome and error custody. The selection includes confirmed-cancellation retry and the matrix in section 4.3. Joint API review must approve exact error mapping. Void migration stays separate.
Approve or reject the proposed synchronous D2 preflight and bounded explicit-call wait in section 4.3.
Preserve veto, exception and coalescing semantics. Preserve the automatic last-window refusal.

### Q-2: Reversible active-quitting amendment
Selected on the GH451 side: generation-scoped reversible suppression before sweep, separate from terminal reserve.
Reset on matched ReplyApplied Veto or confirmed nonterminal settlement of that attempt.
Unknown alone does not reset suppression. Retain custody.
Retirement clears only its own role's suppression. KEL-96 adoption and native qualification remain separate gates.

### Q-3: Lifecycle payload and role-loss disposition
Selected on the GH-451 side: one unresolved exact effect, ordered same-link Status and explicit receipt-consumption proof. The selection includes bounded fail-closed retention and API/facade convergence in section 4.3. IPC owners approve negotiation, single lifecycle
allocation and exact confirmation/retirement mechanism. The linked IPC proposal describes the concrete candidate for review.
No allocation or adoption is inferred. No fallback on unknown. Preserve existing legacy wire.
Joint owners must approve any change to #1603 AC-7 for pending explicit Quit.
Retain the synchronous local preflight and distinguish it from qualified Host admission.
Require proof of complete ordered delivery before reservation retirement. A separate notification does not prove drain.

### Q-4: Terminal/Create fence and late-created windows
Selected on the GH-451 side: Host Prepare linearization, not JS callback-start emptiness. Permanent Create invalidation.
Joint GH531 review must approve exact merged sequences and physical Destroyed integration against the pinned oracle.
No stale snapshot or prior attempt authorizes terminal admission.

### Q-5: One shared terminal winner
Selected on the GH-451 side: first eligible committed terminal fixes immutable cause, code, receipt and one existing tail.
Joint GH-523/KEL-96 owners must adopt the corresponding decision. No unrelated Exit implementation is authorized here.

### Q-6: Running-state FS drain
Selected on the GH-451 side: reversible running-state pause and owed reply/lease drain for either terminal contender. Then require the final serialized recheck and one reserve. Joint lifecycle/FS/Exit owners must adopt and qualify failure custody.
No bypass or second cleanup tail.

### Q-7: Native cleanup failure and resource qualification
No false precommit success or postcommit rollback. Exact failure custody, bounds and timing require owner approval.
The [packaging tracker](https://github.com/gyldlab/keld/issues/1404) owns #1407 B-2 original and #1407 B-3 generic inputs.
Its #1407 B-1 approval does not adopt native Quit. Retain G0–G12 and later applicable acceptance, release/provenance gates.
Apply the proposed [GH-1404 D-4 cleanup order](gh1404-macos-native-termination-amendment.md#d-4-actual-core-tail-and-os-completion).
Distinguish committed lifecycle work from final Core joins. Retain profile locks through their dependent work.

### Q-8: Qualified native mechanism
Current Cancel is the scoped safe baseline. Delayed AppKit reply remains unapproved for production.
FACT: [GH-1404 E-1](../engineering/gh451-native-owner-platform-evidence-20261211.md) passed with pinned Tao and Wry.
It observed modal service, native cancellation, same-window retention, pre-reply worker cleanup and natural exit.
GH443/KEL-96 must adopt the actual mechanism. See the [selected native proposal](gh1404-macos-native-termination-amendment.md).
Product resource custody, application decision and installed acceptance remain unproved. No native activation is authorized.

Independent review must refute or fix findings on the published revision. Unrun platform qualification remains open.
