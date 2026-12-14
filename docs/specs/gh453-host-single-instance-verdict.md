# Spec: Host-owned single-instance verdict
- Status: draft
- Tracker: GH-453
- Owner: @0monish (draft owner, approval pending)
- Updated: 2026-12-15
- Pin: 0eb3ce203187f35c5276a4237189c906a5220d5a

The original draft was dated 2026-11-06. GH-453 is the tracker of record under #517.
Publication: grouped future implementation pack (documentation only, do not merge).

## 1. Goal & non-goals

Provide synchronous requestSingleInstanceLock and hasSingleInstanceLock from a host-held cooperative lock and an immutable initial election fact.
Still launch the losing Bun role for version/help/export paths. Current lease state after release is a
separate host-owned fact.

Non-goals: GH524 owns second-instance delivery, additionalData transport and releaseSingleInstanceLock. Protocol registration,
profile leasing and Windows/Linux lock qualification are separate.

## 2. Spec refs

- [Owning issue GH-453](https://github.com/gyldlab/keld/issues/453) and its latest public owner decisions.
- [GH453 Agent Brief](https://github.com/gyldlab/keld/issues/453#issuecomment-6026111814).
- [GH445 conformance predecessor](https://github.com/gyldlab/keld/issues/445#issuecomment-6026108194).
- FACT: The reviewed CLI reserves migrate for KEL-17: `crates/keld-cli/src/verb.rs:19-25@ff9bace567545ed890908d4bdc218db9d769bcaa` and `crates/keld-cli/src/verb.rs:56-76@ff9bace567545ed890908d4bdc218db9d769bcaa`.
- [Architecture 05](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/05-webview-and-native.md): native ownership, engine boundary and capability separation.
- [Current app facade](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/packages/@keld/electron/src/app.ts).
- FACT: Existing no-flag Host boot entry: `crates/keld-host/src/main.rs:146-155@9d436455d58a1f6917a5e30ce7182ccb0ac28136`.
- FACT: Existing Core startup with a validated selection: `crates/keld-core/src/app_session.rs:1970-1983@9d436455d58a1f6917a5e30ce7182ccb0ac28136`.
- FACT: Existing compiled boot descriptor: `crates/keld-core/src/app_session/boot_contract.rs:13-58@9d436455d58a1f6917a5e30ce7182ccb0ac28136`.
- [Session facts draft](https://github.com/gyldlab/keld/blob/c2dd2ff53767adf20dc0e91d276310095fe31acf/docs/specs/gh452-app-session-facts.md).
- [Private-lock owner correction](https://github.com/gyldlab/keld/issues/453#issuecomment-6564005869).
- [Reported kernel-lock observations](https://github.com/gyldlab/keld/issues/453#issuecomment-6560426753).
- [Electron lock contract](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/app.md).
- [KEL-75 role lifetime](https://github.com/gyldlab/keld/blob/b5d6f1070eca145695f6e320bb1359366dc8efab/docs/specs/kel75-principalized-bun-child-roles.md#L61-L70).
- [KEL-96 abnormal Host termination qualification](https://github.com/gyldlab/keld/blob/b5d6f1070eca145695f6e320bb1359366dc8efab/docs/specs/kel96-no-flag-host-boot.md#L754-L761).

Historical baseline at the pinned source: the facade had no single-instance member. Public comments report local std::fs::File::try_lock
observations and an approved shared-ancestor/private-service correction. This session did not execute that fixture or inspect
unpublished local code.

All proposed API, schema, ownership and permission changes below are future contracts. This documentation PR changes no runtime
boundary and approves none of those changes.

## 3. Acceptance criteria

### AC-1: A declared winner reads the synchronous verdict at either call time
- **Given:** An app declares one stable lock identity and no other process holds it.
- **When:** Its host wins election and the facade calls before or after Ready, before any release.
- **Then:** `requestSingleInstanceLock()` returns true synchronously, and `hasSingleInstanceLock()` returns true.
- **Negative control:**
  - **Single fault:** Replace the winner's captured host verdict with false.
  - **At-risk precondition:** A declared app starts as the sole lock contender.
  - **Expected RED:** Both facade calls disagree with the host's successful election.

Check omitted additionalData and valid optional JSON data on the declared winner and loser.
Observe the synchronous verdict and preservation of accepted data under the approved storage contract.
Verify the approved invalid-input outcome separately. No handoff event is required here. GH524 owns delivery.

### AC-2: A losing host still runs its selected Bun role
- **Given:** Another host holds the same declared app lock.
- **When:** A second host starts and its selected app requests `--version`.
- **Then:** The second election is false, while its Bun role prints the version and exits successfully.
- **Negative control:**
  - **Single fault:** Exit the losing host before Bun spawn.
  - **At-risk precondition:** The selected losing app has a reachable `--version` path.
  - **Expected RED:** No app-produced version output appears for the second process.

Verify that the selected original app receives the intended launch arguments through its real launch path.
Check version, help and export separately. Require the expected version output, help output and completed export.
Keep a case pending if the real launch path cannot deliver its arguments. Observe the Host election independently.
For the GUI loser, observe the original application's own Quit path after a false verdict.
Do not claim broad application parity from these selected cases.

### AC-3: An undeclared app receives the typed migration error
- **Given:** The compiled boot declaration has no single-instance entry.
- **When:** The app calls `requestSingleInstanceLock()`.
- **Then:** The call synchronously throws a registered typed KELD-COMPAT error that names the missing declaration and points to the approved manual correction. No normal return qualifies.
  Qualify the typed error and the hand-authored first proof (#499) without requiring a generated fix-it.
  Do not present the reserved `keld migrate` command as available in the reviewed baseline.
- **Negative control:**
  - **Single fault:** Return false normally for an undeclared app, even if a diagnostic is emitted.
  - **At-risk precondition:** The app has no compiled lock declaration.
  - **Expected RED:** The call-site synchronous throw assertion fails, even if the diagnostic names the missing declaration.

Catch the synchronous typed error at the call site. Check the missing declaration and approved manual correction. Reject every normal return.

Qualify the automatic fix-it separately under #591 with the real KEL-17 command and the resulting approved declaration.
The generated fix-it remains pending until that qualification passes; it does not block the manual first proof.

### AC-4: A safe shared ancestor is accepted without mutation
- **Given:** The same-user Keld ancestor is stable, mode 0755, and meets the approved effective-permission policy.
- **When:** The host admits a new private service directory.
- **Then:** The ancestor stays unchanged. Private directories stay 0700. The single-link lease stays 0600.
  Each private entry meets the approved effective-permission policy.
- **Negative control:**
  - **Single fault:** Require mode 0700 on every ancestor.
  - **At-risk precondition:** A valid same-user shared ancestor uses mode 0755.
  - **Expected RED:** The valid shared-ancestor admission is refused.

### AC-5: Unsafe namespace entries are refused before role spawn
- **Given:** A symlink, replaced identity, multiply linked lease, or wrong private permission is present.
  Incorrect or unverifiable ACL permissions count as private-permission defects.
- **When:** The host checks namespace admission.
- **Then:** Admission refuses before role spawn and preserves the existing path without chmod, unlink, or truncate.
- **Negative control:**
  - **Single fault:** Follow a symlink during the admission walk.
  - **At-risk precondition:** A symlink appears in the checked namespace path.
  - **Expected RED:** The refusal or stable-identity assertion fails before Bun spawn.

Check private-directory and lease permissions separately under the approved ACL policy.
Include inherited ACLs and otherwise valid mode bits in the permission controls.
Require refusal for unsafe or unverifiable permissions. Confirm that the original entries and their metadata remain unchanged.
Retain the valid private-entry positive control from AC-4.

### AC-6: The kernel lock distinguishes contention from owner death
- **Given:** A live holder owns a lease and later terminates normally or abruptly.
- **When:** Another process retries acquisition using an explicit process-I/O barrier.
- **Then:** It observes contention while the holder lives and acquisition after the kernel releases the lock.
- **Negative control:**
  - **Single fault:** Treat pathname existence as the held-lock verdict.
  - **At-risk precondition:** The original holder crashes without deleting the lease path.
  - **Expected RED:** The replacement cannot acquire after the kernel releases the descriptor.

AC-6 qualifies only kernel election and descriptor lifetime. It does not prove application-role retirement.
The complete selected application qualification also requires the applicable KEL-75/KEL-96 retirement evidence.
Check the approved relationship between old elected-role retirement and new elected-role work.
A no-overlap claim requires evidence of that ordering. Do not infer it from kernel acquisition. Keep the role-lifetime cell pending without the separate evidence.

### AC-7: The pre-spawn election divergence is recorded
- **Given:** A declared app delays its first compatibility call.
- **When:** A second process contends before that call occurs.
- **Then:** The first host already holds the lock, and the documented divergence identifies pre-spawn admission.
- **Negative control:**
  - **Single fault:** Defer host lock acquisition until the facade method runs.
  - **At-risk precondition:** The declared first app delays its first lock method call.
  - **Expected RED:** A second process acquires the lock while the declared first host is alive.

### AC-8: Contention cannot be hidden behind a constant facade result
- **Given:** The first declared host has already acquired the same stable lock.
- **When:** The second host reads its initial verdict before or after Ready.
- **Then:** The second host's `requestSingleInstanceLock()` and `hasSingleInstanceLock()` both return false synchronously.
- **Negative control:**
  - **Single fault:** Make only `requestSingleInstanceLock()` return true regardless of the host verdict.
  - **At-risk precondition:** Both processes declare the same lock identity.
  - **Expected RED:** The second process reports a false winner.

Repeat with only `hasSingleInstanceLock()` returning true. Exercise both assertions before and after Ready.

### AC-9: A writable shared ancestor is rejected
- **Given:** A same-user shared ancestor grants group or other users write access.
- **When:** A host attempts new private service-directory admission.
- **Then:** Admission refuses and does not grant custody to the unsafe shared path.
- **Negative control:**
  - **Single fault:** Accept a writable shared ancestor as safe.
  - **At-risk precondition:** A shared ancestor has a group/other write grant.
  - **Expected RED:** The expected refusal changes to successful admission.

### AC-10: A rejected incumbent lease remains intact
- **Given:** The existing lease has a multiple-link, identity or private-permission defect.
- **When:** The host rejects admission.
- **Then:** The host does not chmod, unlink, truncate, repair or replace the incumbent lease.
- **Negative control:**
  - **Single fault:** Unlink an incompatible incumbent lease during refusal.
  - **At-risk precondition:** A second process presents a defective existing lease.
  - **Expected RED:** The before/after inode and path-preservation checks detect mutation.

## 4. Design

### 4.1 Identity and custody

Propose Host-owned cooperative instance election before Bun starts. Integrate its declaration through the existing boot path in
section 2. Use the approved `std::fs::File::try_lock` proposal. The boot references do not show a shipped instance lock. B-2 tracks
the proposed custody owner. Do not add a lock daemon, second election service or PID-file protocol.

Use compiled application identity and the approved per-user namespace. Do not use argv or a renderer string as identity.
The elected Host holds the descriptor for the complete elected lifetime. Profile leases remain separate.
The proposed primitive guarantees cooperative Host election. It does not guarantee unique live application processes.
AC-2 intentionally permits a losing role to run. KEL-75 and KEL-96 retain role-retirement ownership.
Q-2 must approve the application-lifetime guarantee and its relationship to successor election.
Require separate evidence for the claimed guarantee after abnormal Host termination. Do not infer it from lock release.

### 4.2 Stable namespace

Preserve the public owner correction. Require same-user ownership of the shared ancestor.
Check the ancestor's kind and identity for stability without following links.
The shared ancestor must not be writable by group or others under the approved effective-permission policy.

Require mode `0700` for private `InstanceLocks/v1/application-id` components. Require mode `0600` for the lease.
Require the approved same-user ownership and effective permissions on every private entry.
The owning admission contract must account for ACLs, including inherited grants, on ACL-capable filesystems.
Mode bits alone do not prove private custody. Refuse unsafe or unverifiable effective permissions.
Preserve rejected entries and their metadata. Do not repair permissions as part of admission.
The lease must have a single link and use close-on-exec.
Perform the owning implementation's pre/post identity checks. Never unlink a held lease.
A replacement inode creates a second election domain.

### 4.3 Verdict delivery

Capture the initial election verdict once before Bun spawn and deliver it through GH452. Before any release, request/query can
synchronously read that initial state. GH524's future release requires an explicit joint extension for host-confirmed current
lease state. `hasSingleInstanceLock` must never report the original true verdict after confirmed release. Reacquisition cannot be
inferred from the captured initial verdict. Contention is false, while permission/type/identity failures are typed startup errors.
The losing host still starts the selected app.

### 4.4 Trust limitation

This is cooperative same-user instance election, not protection against a hostile same-user process that can replace its
namespace. Keep that limitation explicit. Do not promote election to a filesystem grant or imply Strict-profile isolation. Lock
custody must not leak through child inheritance.

### 4.5 Schema and migration

The compiled boot-schema owner must allocate the declaration against the current schema. The old issue's schema-v1 wording is
historical. No-flag boot must not parse keld.config.ts. Migrate declaration generation and session facts with their existing
owners. The compatibility facade remains permanent. The `additionalData` value is only validated/stored until GH524 admits delivery.

### 4.6 Evidence and implementation admission

Use the cited immutable source and re-read live owner claims before implementation. A public issue receipt is reported evidence,
not a test run performed by this drafting session. Reuse current owners and generated contracts. Approval of this draft must not
silently approve an upstream draft dependency. Keep each unavailable native or policy prerequisite visible.

## 5. Boundaries

Future implementation uses the proposed lock custody in the existing boot owner, GH452 facts and Electron app facade.
No shipped instance-lock implementation is established here. Preserve profile leases, Strict defaults and shared ancestors.
No production lock-path cleanup is in scope for this documentation batch.

This specification owns GH-453. The grouped draft PR contains six specifications, three engineering notes and seventeen fixture, evidence and regression-test files. No production runtime changes.
Shared policies, architecture, generated schemas, code and unrelated work remain with their existing owners.

## 6. Tasks

### T-1: Pin and approve the declaration and session-fact contracts
- **Blocked by:** B-1
- [ ] Pin the compiled declaration and session-fact schema. Record pending cells and the pre-spawn divergence.
- [ ] Require the qualified GH445 F01-T1 pending cells and mapped tests before implementation.
- [ ] Agree the optional additionalData acceptance/storage contract with the existing API owner.
- [ ] Agree the manual correction with the declaration owner for the first proof; track the generated fix-it separately under #591 with KEL-17 and the declaration owner.

### T-2: Implement host lock admission with independent process controls
- **Blocked by:** T-1, B-2
- [ ] Implement stable lock admission and retained descriptor custody. Qualify the effective-permission requirements of section 4.2.
- [ ] Run real two-process contention, holder-death and filesystem substitution negatives.

### T-3: Expose the synchronous host verdict through the owned facade
- **Blocked by:** T-1, T-2, B-1
- [ ] Thread the captured verdict through GH-452 session facts.
- [ ] Expose both synchronous facade methods and the undeclared typed error.
- [ ] Qualify the typed error and approved manual correction for AC-3 before completing T-3; track generated fix-it qualification separately under #591.
- [ ] Qualify the optional additionalData acceptance and storage in AC-1. Defer delivery to GH524.

### T-4: Qualify the selected original application on macOS
- **Blocked by:** T-3
- [ ] Verify actual launch arguments at the selected original app for version, help and export before qualifying each case.
- [ ] Keep cases pending if the real launch path cannot deliver the intended arguments. Do not introduce a new CLI mechanism.
- [ ] Record the distinct original-app version, help, export and GUI loser outcomes from AC-2. Record Host election separately.
- [ ] Qualify macOS. Record Windows and Linux as unverified.
- [ ] Qualify the approved application-role lifetime contract separately from AC-6. Keep it pending until the actual evidence exists.

## 7. Test plan & evidence

Every AC has a distinct observable and negative mutation in section 3. Map the resulting tests and evidence rows to GH-453.
Preserve pending-fail/unknown status until the actual implementing commit passes the relevant fixture.
Invert the GH453-owned mapped F01-T1 tests and flip their cells to pass in the same qualified implementing diff.
Keep other-platform cells unknown. Do not credit the draft or an unimplemented migration command.

Synchronize lock holders and contenders through process I/O, not sleeps. Record process lifetime, dev/inode identity and exact
permission refusal. Record the approved ACL-policy outcomes and entry preservation for AC-4 and AC-5.
Reproduce the reported kernel fixture independently. A mocked bool or single-process test cannot establish election.
Use the owning lifecycle qualification for the separate role-lifetime claim.
Record the actual selected application acceptance result. Do not promote kernel election alone to that claim.
Observe the arguments received by the original app for each version, help and export launch. Record each unavailable case as pending.

Documentation validation covers immutable source readback, all ten sections, independent controls, proposal wording and file limits.
Runtime, native and original-app tests remain planned, without new execution evidence from this specification migration.
The original publishing session was GitHub-only and reported no local `just ci` or native run.
Documentation checks in the migration cannot qualify any OS behavior.

### E-1: Draft-source and structure evidence only
- **Run:** `git diff --check` and the trusted `spec-structure check` against a separate merge-source verification checkout.
- **n:** 1 GH-453 draft specification with 7 original criteria and 3 separated negative-control cases.
- **Environment:** macOS source worktree at PR #1432 `bba88b22f58b0de6763028a9f6a8ce62bc854a57`.
- **Limits:** Document structure and change hygiene only. No host election, kernel-lock or original-app acceptance is proved.

## 8. Review gates triggered

Public API and wire/compiled-schema owner review. Permission-boundary review for namespace admission. No new capability is
granted.

Status remains draft. Implementation admission requires the exact owning decisions in section 10 and approval of this contract.
Draft PR publication is not that approval.

## 9. Perf impact

One nonblocking kernel acquisition per host admission and synchronous reads thereafter. Measure only under a pinned fixture. No
startup improvement or hostile-process safety claim.

No numerical product performance claim is made without a reproducible pinned workload, environment and receipt.

## 10. Open questions, blockers & unknowns

### Q-1: Which compiled declaration and immutable session-fact schema can be admitted?
Obtain the actual KEL-96 and GH-452 owner decisions before implementing T-1 or T-3.
The historic schema-v1 wording alone does not approve the present schema.
Approve the manual correction and additionalData acceptance/storage contract before T-3. Keep the generated fix-it pending under #591 until qualified with KEL-17 and the declaration owner.

### Q-2: Which owner holds the proposed instance lock?
Confirm the proposed custody owner against the current boot references before T-2.
During T-2, compare the resulting source and two-process fixture with the published private-lock decision.
Confirm the effective-permission policy with the custody owner before T-2, including ACL evaluation and unverifiable permissions.
Obtain the joint election and role-lifetime decision from the KEL-75/KEL-96 owners before T-2.
Specify what the selected application may claim after abnormal Host termination. Kernel election alone is insufficient.

### Q-3: What must qualify on other platforms?
Keep Windows/Linux and hostile same-user replacement outside the macOS acceptance claim until separately specified.

### Q-4: How may GH-524 release and reacquisition update the current lock fact?
Joint approval must define host-confirmed release, the current-state mirror, synchronous methods and post-release reacquisition.
Until that extension qualifies, release/reacquire stay typed unsupported. A stale initial success must never be returned.

### B-1: Compiled declaration and session-fact owner approvals are open
- **Status:** open
- **Owner:** @0monish (GH-453 draft owner), with the KEL-96 and GH-452 contract owners.
- **Impact:** T-1 and T-3 cannot ship an unapproved declaration or facts contract.
- **Check:** Read the approved, pinned KEL-96 and GH-452 decision and record its accepted schema and cells.

### B-2: Proposed private-lock custody and OS proof remain unverified
- **Status:** open
- **Owner:** @0monish (GH-453 tracker), coordinating the no-flag Host and Core boot owners.
- **Impact:** T-2 needs a pinned custody decision. The boot references do not prove stable custody, refusal or kernel release.
- **Check:** Record the approved custody, effective-permission and role-lifetime decisions before T-2.
  T-2 records the owning source and permission, contention, release and substitution results.
  T-4 requires the separate applicable lifecycle qualification before claiming full application-lifetime coverage.

### B-3: GH-524 release contract needs a separate joint amendment
- **Status:** open
- **Owner:** @0monish (GH-524 and GH-453 contract coordination).
- **Impact:** Post-release `hasSingleInstanceLock()` and reacquisition remain unsupported. Initial verdict alone cannot answer them.
- **Check:** Read the jointly approved GH-524/current-state contract and its native negative controls.

### U-1: Windows/Linux election and hostile same-user replacement remain outside this proof
Obtain platform-specific lock identity, kernel lifetime and namespace-substitution acceptance from their owners before claiming support.

Independent review must refute or fix concrete findings on the published revision. Remaining platform qualification is an
acceptance gap, not evidence of a completed feature.
