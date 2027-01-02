# Spec: Lifecycle recorder and offline differential replay
- Status: draft
- Tracker: GH-495
- Owner: @0monish
- Updated: 2027-01-02
- Pin: 610f16b5f7d35429d2d050e525918cf2879da878

Program reference: GH-517. Approval is pending.
Publication: future implementation proposal; documentation only; merging approves no code.

## 1. Goal & non-goals

Produce attributable Electron lifecycle recordings and replay the same main-process fixtures
under Keld. Each result names its runtime, fixture, host, golden and expected contract. A missing
golden or missing mapped execution cannot become a passing compatibility claim.

The Electron recorder is shared with renderer/preload family fixtures. Keld replay in this slice
is main-process only. Non-goals: implementing BrowserWindow/renderer replay, repairing quit
behavior, creating product corpus receipts, enabling GH585, or refreshing frozen lifecycle v0.

## 2. Spec refs

- [GH495](https://github.com/gyldlab/keld/issues/495), [GH494](https://github.com/gyldlab/keld/issues/494) and [GH411](https://github.com/gyldlab/keld/issues/411) own recording, comparison and the pending raw oracle receipt.
- [GH445](https://github.com/gyldlab/keld/issues/445) owns first-proof readiness cells;
  [GH446](https://github.com/gyldlab/keld/issues/446) owns the Host Ready/startup contract;
  [GH451](https://github.com/gyldlab/keld/issues/451) owns quit and quit-time
  window-all-closed semantics; [GH521](https://github.com/gyldlab/keld/issues/521)
  owns activate/reopen and first-launch observations. GH495 supplies their recorded
  oracle evidence; it does not transfer cell or implementation ownership.
- [GH532](gh532-first-proof-evidence-rules.md), [GH566](gh566-corpus-manifest-owner.md) and [KEL74](kel74-compat-evidence-schema.md).
- The lifecycle integration target `crates/keld-compat/tests/electron_lifecycle.rs:209` is a reuse source, not new recorder evidence.
- [Architecture 06](../architecture/06-runtime-and-tooling.md) owns child supervision; [architecture 01](../architecture/01-overview.md) owns budgets.
- [Pinned Electron app documentation](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/app.md) and [environment variables](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/environment-variables.md).
- [Owner-attributed Node-mode observation](https://github.com/gyldlab/keld/issues/495#issuecomment-6457989043); no local reproduction is claimed.
- Companion [GH494 draft](gh494-two-arm-oracle-harness.md) owns identity values, packaging, comparison and the proposed differential digest class.

No runtime boundary change in this publication. Future recording consumes the approved GH494
amendment; this file does not independently define a corpus shape or a second receipt validator.

## 3. Acceptance criteria

Each binary criterion becomes a test. Keep separate negative trials independent.

### AC-1: Verified recorder executable

- **Given:** a missing, mismatched or wrong-platform Electron archive.
- **When:** Start the recorder from the selected archive.
- **Then:** record mode fails before publishing a golden; the extracted copy of a verified archive launches
  directly and reports Electron `44.4.5`, the selected architecture and main-process API identity.
- **Negative control:**
  - **Single fault:** Permit a wrong-identity archive to produce a golden.
  - **At-risk precondition:** The archive fails the existing platform, digest or runtime identity check.
  - **Expected RED:** Recording refuses the archive before any golden is published.

### AC-2: Child-only environment policy

- **Given:** `ELECTRON_RUN_AS_NODE=1` in the parent environment.
- **When:** Launch the recorder child.
- **Then:** the child-only policy removes it or refuses recording; a deliberately unfiltered control fails
  startup identity. Parent environment and unrelated OS settings remain unchanged.
- **Negative control:**
  - **Single fault:** Keep the parent Node-mode setting in the child environment.
  - **At-risk precondition:** The parent has ELECTRON_RUN_AS_NODE set to 1.
  - **Expected RED:** The unfiltered control fails the recorder startup identity.

### AC-3: Original lifecycle observations

- **Given:** the lifecycle fixture set.
- **When:** Record the actual four lifecycle fixtures.
- **Then:** record mode captures quit order, before-ready behavior, window-all-closed control and first-launch
  activate relative to ready. Listeners exist before the first await. Recordings state the actual first-launch
  observation.
- **Negative control:**
  - **Single fault:** Register only the listener under test after the target event, from a callback that
    module entry does not await.
  - **At-risk precondition:** An independent observer proves the target event occurred before late
    registration. Do not use a top-level await or a sleep to delay registration (#494 §4.2).
  - **Expected RED:** The observer sees the event, but the fixture fails for missing listener delivery.

### AC-4: Renderer process identity

- **Given:** a packaged CommonJS preload and static page.
- **When:** Record the packaged preload and static page.
- **Then:** the shared recorder retains renderer rows with their logical process identity. This does not admit a
  Keld renderer replay claim.
- **Negative control:**
  - **Single fault:** Disable renderer observation.
  - **At-risk precondition:** The actual packaged renderer produces its expected recorder rows.
  - **Expected RED:** The required renderer rows are missing.

### AC-5: Offline replay for a qualified host

- **Given:** a committed lifecycle golden for the actual host lane.
- **When:** Replay committed evidence on the actual host lane.
- **Then:** replay runs offline and compares every mapped main-process fixture. An unqualified or absent lane
  contributes unknown coverage, never a silent skip, copied macOS pass or guessed golden.
- **Negative control:**
  - **Single fault:** Treat an absent native lane as a passing recorded run.
  - **At-risk precondition:** The current host does not have the required qualified lane.
  - **Expected RED:** Coverage stays unknown rather than borrowing a pass.

### AC-6: Order variation and manifest-byte binding

- **Given:** a row-order mutation or undeclared varying field.
- **When:** Compare replay output and binding receipts.
- **Then:** replay fails deterministically with the selected existing diagnostic and offending cell/field. A
  one-byte manifest mutation fails its raw-byte receipt binding even when the fixture-set artifact digest is
  unchanged.
- **Negative control:**
  - **Single fault:** Swap the `before-quit` and `will-quit` event names and their arguments at
    comparator input. Keep each row's process, kind and sequence number fixed.
  - **At-risk precondition:** The original order passes. Both events remain present, row validation
    succeeds and the trial does not change the committed evidence or its bindings.
  - **Expected RED:** The comparator reports an order mismatch for that cell.

### AC-7: Exact replay identity and verdict

- **Given:** a completed replay.
- **When:** Join the replay record and its receipt.
- **Then:** records retain `legacy_sandbox_off`, declared engine token at tested revision and Electron tag
  commit; the receipt also binds exact archive, manifest, fixture set and golden bytes. An uncited matched cell
  remains `unknown`.
- **Negative control:**
  - **Single fault:** Substitute another archive identity in the receipt.
  - **At-risk precondition:** The comparison is pinned to one qualified archive and tested lane.
  - **Expected RED:** The original receipt and record do not join.

### AC-8: Per-fixture module-link failure

- **Given:** one family fixture that cannot link a Keld named export.
- **When:** Replay the failing fixture first and a healthy fixture in the same invocation.
- **Then:** the failing arm reports a KELD diagnostic. The healthy fixture still runs and produces its own
  expected observation in that invocation. Every other independent fixture still receives an observation or
  explicit failure. A link failure cannot vanish behind an empty transcript or a green aggregate.
- **Negative control:**
  - **Single fault:** Stop dispatching fixtures after the missing-export failure.
  - **At-risk precondition:** The broken fixture fails first and the healthy fixture has a known expected
    observation in this invocation.
  - **Expected RED:** The healthy fixture's observation is missing even if a failure is reported for it.

### AC-9: Reap owned processes at every terminal path

- **Given:** timeout, output overflow, parse rejection, abnormal exit or unwinding.
- **When:** Observe cleanup through the actual return.
- **Then:** each spawned child and owned descendant is terminated as necessary and reaped before return. A
  negative control that removes the cleanup path must expose a surviving process and fail.
- **Negative control:**
  - **Single fault:** Remove the recorder's cleanup path.
  - **At-risk precondition:** A terminal-path fixture leaves an owned descendant running before cleanup.
  - **Expected RED:** The process-tree census detects a survivor.

### AC-10: Reviewed refresh and offline PR replay

- **Given:** a proposed golden refresh.
- **When:** Review the proposed fixture, golden and receipt update.
- **Then:** review sees raw observations, runtime identity, fixture digest, normalization receipts, exact
  expected status and independent negative controls. The PR route only replays; no recorder runs automatically
  or uses Keld output as the oracle.
- **Negative control:**
  - **Single fault:** Run the recorder in the ordinary PR route.
  - **At-risk precondition:** The ordinary route is validating committed evidence.
  - **Expected RED:** The recorder invocation violates the offline-only route.

## 4. Design

### 4.1 Current behavior and reuse

Existing keld-compat lifecycle tests and corpus admission provide process/test patterns and
KEL74 integration. They are not evidence that the new Electron recorder, cross-process capture
or complete teardown paths work. The lifecycle test spawns Bun with no kill-on-drop guard
(`crates/keld-compat/tests/electron_lifecycle.rs:234`), so the recorder must not copy that wait path. GH411 still lacks the repeated-run receipt required by GH494.

Reuse GH494's single comparator and promoted fixture digest, GH566's registered corpus owner,
and KEL74 serialization. Do not create a separate reporter/parser/scorer in this target.
GH1162 supplies future Bun admission provenance; a human `(pass)` line alone is insufficient.

Compatibility fallback: existing lifecycle-v0 files and their historical evidence remain frozen.
New differential recordings use a new registration only after GH494/GH566 approval.

### 4.2 Command modes and process lifecycle

Propose one recorder implementation with explicit `record` and `replay` modes.
Record mode requires a caller-selected release archive, fixture set and output directory.
It checks the archive digest, extracts into the private run directory and runs that copy. It never installs Electron into a package manifest, resolves `latest`, or uses npx.
Replay mode accepts only reviewed committed goldens and requires no Electron executable.

The parent owns process handles, bounded stdout/stderr readers and the final exit status.
Use a private per-run directory. Do not accept paths that overwrite fixture inputs or another
run. A successful receipt is finalized only after output collection and reap succeed.
Partial or failed captures remain diagnostic artifacts, never committed accepted goldens.

Proposed limits for first qualification: 60 seconds per arm, 8 MiB combined captured output
and 100,000 rows. Timeout is a failure ceiling, not an ordering oracle. Platform qualification
must accept or revise these values before approval; ordinary retries remain zero.
Reader backpressure cannot leave a full pipe preventing termination.

Termination ownership covers the process tree that this command created. Platform-specific
process-group/job containment and kill/reap behavior must be tested on each claimed OS.
A primary child exit does not prove descendants are gone. Never terminate unrelated processes
by executable name or borrow a broad machine cleanup command.

### 4.3 Environment and effective identity

Snapshot a deliberate child environment at spawn. The reviewed policy removes
`ELECTRON_RUN_AS_NODE`; allowlist any additional Electron/Node override needed by a fixture.
Reject unsupported behavior-changing overrides rather than blindly retaining ambient flags.
Record only nonsecret effective settings; do not dump the parent environment.

After spawning, require a startup witness from the fixture: exact Electron version, role and
required main-process APIs. A valid archive hash cannot detect Node-mode execution by itself.
Neither can the version:
[Node mode sets `process.versions.electron` too](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/common/node_bindings.cc#L1235-L1238)
(`versions.SetReadOnly(ELECTRON_PROJECT_NAME, ELECTRON_VERSION_STRING);`, retrieved 2027-01-02).
The role and API checks must reject it.
Do not replace the selected executable with a PATH lookup after verification.

For Bun replay, preserve current GH566 admission until the GH1162 amendment is approved.
Its child-only `AGENT=0` proposal addresses visibility and is not identity or provenance proof.
Do not silently apply the old blanket `CLAUDECODE`/AI_AGENT note as a complete current policy.

macOS preparation follows the specific pinned GH494 workflow settings on an authorized recorder
account, restoring prior state afterward. No native preparation was performed for this draft.

### 4.4 Fixture inventory and contract split

| Fixture | Required observation | Contract authority |
|---|---|---|
| Ordinary quit | before-quit, window close path, will-quit and final quit/exit ordering | GH451 quit/cancel owner; cited app contract |
| Before-ready | listener installation and readiness boundary | GH445 readiness cells; GH446 Host Ready contract; cited app/ESM contract |
| Window-all-closed control | natural last-window close versus an active app quit | GH451 quit-time suppression; window-close owner remains separate |
| First launch | whether activate occurs, and its position relative to ready | GH521 activate owner; record pin, never invent undocumented total order |
| Recorder renderer control | preload and static-page rows appear with renderer identity | Recorder capability only, no renderer conformance score |

The first-launch sequence is observed-only wherever the pinned docs do not specify the relation.
A fixture can contain several independently mapped cells with different citation strengths.
Do not turn its entire transcript into a single documented pass.

Each lifecycle recording uses a fresh process and controlled fixture state. A previous macOS
application instance, restored window state or inherited Node mode invalidates recording.
Use event handshakes and explicit operations; waiting longer is not evidence of stable ordering.

### 4.5 Evidence bindings

GH494 defines the proposed new differential shape. Here `artifact.sha256` is its fixture-set
digest, identical to that new denominator's `corpus_sha256`. The exact raw manifest digest is
a separate receipt field. These are deliberately different identities with distinct controls.

The proposed differential recording receipt is an extension owned by GH566, reviewed with
GH494. It binds corpus/shape, raw manifest hash, fixture-set hash, archive hash, tag commit,
npm identity receipt, host platform/architecture, recorder revision, effective options,
golden/raw-transcript hashes, normalization receipt IDs, exit status and successful cleanup.
It also names whether it is an Electron recording or Keld replay; one cannot substitute for the other.

Use `sha256:` evidence references to the committed receipt bytes. No circular hash graph:
receipt fields name input and observation hashes, while records name the receipt; receipt does
not contain its own digest or a digest of those records. A hash establishes byte identity,
not trustworthy production by itself.

GH663 proposes a distinct v1 showcase receipt variant under the same GH566 validator.
It is not copied wholesale into this differential mode, and it retains manifest-byte artifacts.
No KEL74 schema change, invented authority profile or product percentage is introduced.

### 4.6 Failures and reporting

Separate operation observation, harness execution and evidence verdict. A process may fail while
an uncited cell remains unknown; the failed run must still be red and attributable.
A passing regression test for a pending cell records its expected `fail` under GH532.
Cited matching behavior may record `pass` only after exact mapped execution and negative control.

Bun reports a missing named export as a `SyntaxError` without a KELD code
([GH565](gh565-link-time-electron-bindings/index.md)), so the replay harness attaches the AC-8 code.
Use the existing error vocabulary where it precisely fits. Diagnostics name corpus, fixture,
arm, platform, stage and remedy without dumping secrets. Missing golden on an undeclared lane
is unknown coverage; missing evidence on a declared required lane is a failed qualification.

Runtime seam: a test parent supervises subprocesses and owns output buffers until reap. No
production transport, OS grant, callback or principal changes. Types and document fields are
test-only and require the GH566 amendment before use.

## 5. Boundaries

Future implementation: keld-compat integration/support code, new differential fixture directories,
GH494/GH566-owned receipt/shape amendment and narrowly reviewed developer command wiring.
This publication adds this file only. Preserve frozen v0, existing v1 manifests, runtime app/quit
semantics, renderer replay, product receipts, dependency manifests and CI schedules.

## 6. Tasks

The tasks are ordered and independently reviewable.

### T-1: Obtain exact evidence and owner approvals

- **Blocked by:** none

- [ ] Land GH411 evidence and obtain exact GH494/GH566 plus this spec approval, including
  run limits, existing diagnostics and real macOS owner.
### T-2: Qualify recording and process cleanup

- **Blocked by:** T-1

- [ ] Build verified record mode with environment/runtime witnesses and cleanup controls;
  capture a plain main fixture and renderer-capable recorder control on macOS arm64.
### T-3: Capture the original lifecycle evidence

- **Blocked by:** T-2

- [ ] Add the four lifecycle fixtures, citations and first-launch observation; commit the
  complete raw/golden/receipt bindings through the one owner.
### T-4: Add main-process offline replay

- **Blocked by:** T-3

- [ ] Add offline Keld main-process replay with per-fixture failures and independent sequence,
  digest, unknown and declared-status controls.
### T-5: Qualify the offline replay route

- **Blocked by:** T-4

- [ ] Qualify the PR replay route and publish exact platform coverage; leave additional
  Electron recorder platforms and scheduled runs to GH585.

## 7. Test plan & evidence

| AC | Test and decisive negative control |
|---|---|
| 1 | Known verified archive; wrong digest/platform/version or missing executable |
| 2 | Parent Node-mode variable; intentionally preserve it and require startup rejection |
| 3 | Four separate lifecycle fixtures; prove registration before first await and confirm event delivery; independently witness the event before late registration and require missing delivery; test deleting the activate fixture separately |
| 4 | CJS preload/static page; disable renderer capture and detect missing required rows |
| 5 | Offline host replay; absent lane emits unknown, declared required golden absence fails |
| 6 | At comparator input, swap only before-quit/will-quit event names and arguments; require an order mismatch with valid row identities; test undeclared PID and raw manifest mutation separately |
| 7 | Exact receipt/record joins; wrong archive, engine, oracle, fixture or golden hash |
| 8 | Missing export first; require its diagnostic and the healthy fixture's expected observation in the same replay; separately reject suppressing the failed arm or stopping before the healthy fixture runs |
| 9 | Force each terminal path and prove process-tree census is empty afterward |
| 10 | Wrong-arm golden, missing receipt and recorder in PR route are independently rejected |

All are planned, not executed. Negative-control receipts must show the unmodified check fails
and a healthy follow-up still runs. Use deterministic fixtures and causal handshakes, not sleeps.

## 8. Review gates triggered

This draft is documentation only. Future implementation requires exact human spec approval,
GH411 and GH494 prerequisites, GH566 document-format approval, and real platform acceptance.
Dependency review applies only if an npm/Cargo entry is added. CI routing changes need the
designated single writer. No wire or permission contract change is planned.

## 9. Perf impact

No measurements or production cost claim. Qualification records per-arm elapsed time, peak
captured bytes and process count under the same fixture. Preserve finite limits and cleanup;
do not trade away a required lane or increase retries to make measurements green.

## 10. Open questions, blockers & unknowns

The following questions block implementation.

- Missing GH411 receipt and raw checksum/npm qualification remain blocking inputs.
- Approve GH494's differential shape and the GH566 recording-receipt extension.
- Approve finite limits and per-platform child-tree containment; select existing diagnostics.
- First-launch ordering and additional recorder OS support remain unknown until real runs.
