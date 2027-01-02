# Spec: Two-arm Electron differential oracle harness
- Status: draft
- Tracker: GH-494
- Owner: @0monish
- Updated: 2027-01-02
- Pin: 610f16b5f7d35429d2d050e525918cf2879da878

Program reference: GH-517. Approval is pending.
Publication: future implementation proposal; documentation only; merging approves no code.

## 1. Goal & non-goals

Run the same small fixture under verified Electron and Keld, preserve attributable observations,
and compare only the behaviors a cell declares. A matching transcript is an observation; a cited
upstream contract, executed mapped test and independent negative control establish conformance.

Non-goals: implementing the recorder here, repairing runtime behavior, running Electron's test
suite, introducing product percentages, or enabling a schedule. GH495 owns lifecycle recording
and replay; GH537 and other family owners own their fixtures; GH585 owns a parked drift lane.
This draft does not supply the missing GH411 nondeterminism receipt.

## 2. Spec refs

- [GH494](https://github.com/gyldlab/keld/issues/494) and [GH411 decision packet](https://github.com/gyldlab/keld/issues/411#issuecomment-6022089419).
- [GH532 Rules 1–7](gh532-first-proof-evidence-rules.md) own pin, citations, verdicts, digest classes and labels.
- [GH566 D2/D3/D7/D8](gh566-corpus-manifest-owner.md) owns registration, parsing, denominator and run validation.
- [KEL74](kel74-compat-evidence-schema.md) owns the evidence format and scoring.
- [KEL77 §4.3](kel77-bun-child-process-differential.md) and its private helper at `crates/keld-runtime/tests/child_process_differential.rs:278`.
- [Architecture 01](../architecture/01-overview.md) and [06](../architecture/06-runtime-and-tooling.md) govern ownership and runtime testing.
- [Pinned Electron ESM rules](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/tutorial/esm.md), [release metadata](https://api.github.com/repos/electron/electron/releases/394303164) and [test workflow](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/.github/workflows/pipeline-segment-electron-test.yml).

No shipped runtime boundary changes in this publication. Section 4 proposes a future corpus
format amendment under GH532/GH566; the currently approved v1 contract remains unchanged.

## 3. Acceptance criteria

Each binary criterion becomes a test. Keep separate negative trials independent.

### AC-1: Identical package inputs and listeners

- **Given:** a packaged fixture.
- **When:** Run the two existing fixture arms.
- **Then:** both arms use its identical committed JavaScript and assets; ESM main listeners register before any
  await, and a renderer fixture has a CommonJS `.cjs` preload and static page. A missing family export fails
  that fixture without hiding others.
- **Negative control:**
  - **Single fault:** Register only the listener under test after the target event, from a callback that
    module entry does not await.
  - **At-risk precondition:** An independent observer proves the target event occurred before late
    registration. Do not use a top-level await (§4.2) or a sleep to delay registration.
  - **Expected RED:** The observer sees the event, but the fixture fails for missing listener delivery.

### AC-2: Verified recorder archive

- **Given:** a record invocation.
- **When:** Start the explicit record invocation.
- **Then:** the selected executable comes from the matching verified archive outside the fixture tree; missing
  archive, wrong digest or wrong runtime identity fails before any golden is accepted. Tag, npm and archive
  identities are recorded separately.
- **Negative control:**
  - **Single fault:** Use an archive with the wrong digest.
  - **At-risk precondition:** The selected archive is compared with its pinned identity.
  - **Expected RED:** No golden is accepted.

### AC-3: Row sequence and shape

- **Given:** parsed rows.
- **When:** Validate the parsed process transcript.
- **Then:** each process has contiguous increasing sequence numbers and a declared stable identity; invalid
  kinds, duplicate sequence numbers and malformed arguments fail.
- **Negative control:**
  - **Single fault:** Duplicate one sequence number in a process.
  - **At-risk precondition:** The transcript contains two rows attributed to the same declared process.
  - **Expected RED:** Row validation rejects the duplicate sequence.

### AC-4: Order and causal edges

- **Given:** two transcripts.
- **When:** Compare the two transcripts.
- **Then:** comparison preserves per-process event order and declared causal edges, with timestamps ignored only
  as diagnostic fields. Swapped names/order or a violated edge fails even if all observed events remain present.
- **Negative control:**
  - **Single fault:** Reverse one declared causal edge while keeping both events present.
  - **At-risk precondition:** The fixture has a declared edge with both endpoints observed.
  - **Expected RED:** Comparison fails despite both events being present.

### AC-5: Cell-local normalization

- **Given:** a normalizer.
- **When:** Review a proposed normalization rule.
- **Then:** it is cell-local and names the GH411 raw observation that justifies it. Without that receipt the
  normalizer set is empty. Event name, kind, order, Error.message and exit status are never normalized; an
  undeclared varying field fails deterministically.
- **Negative control:**
  - **Single fault:** Omit its GH411 receipt.
  - **At-risk precondition:** The cell proposes a nonempty normalizer without the required raw observation.
  - **Expected RED:** The undeclared normalization is not accepted.

### AC-6: Single digest owner and historical framing

- **Given:** fixture bytes.
- **When:** Compute the set digest with the shared owner.
- **Then:** one shared KEL77-compatible digest owner computes the length-framed set digest. The KEL77 caller
  migrates to it with byte-identical historical results and no second framing implementation.
  Rename/content-shuffle and length mutations are rejected.
- **Negative control:**
  - **Single fault:** Omit only the file-length field from the shared digest helper.
  - **At-risk precondition:** Fixed named-file bytes have a pinned KEL77 digest captured before migration.
    The test does not compute the expected digest with the shared helper.
  - **Expected RED:** The digest for those same bytes differs from the pinned digest.

### AC-7: Versioned fixture and manifest bindings

- **Given:** a future differential corpus.
- **When:** Validate the proposed corpus and receipt bindings.
- **Then:** its admitted shape declares `fixture_set`; records and denominator bind that set, while a separate
  exact manifest digest binds receipt policy. Existing v0/v1 corpora retain `manifest_bytes`; a v1 manifest
  requesting `fixture_set` fails.
- **Negative control:**
  - **Single fault:** Request fixture_set in a v1 manifest.
  - **At-risk precondition:** The admitted corpus shape is the existing v1 shape.
  - **Expected RED:** The validator rejects the v1 manifest.

### AC-8: Owned child cleanup

- **Given:** a completed arm, timeout, parse failure or parent unwinding.
- **When:** Observe the arm's return and child-process census.
- **Then:** owned children are killed when necessary and reaped before return. An output limit also terminates
  the arm. A fixture module-link failure is a failed observation carrying the selected existing KELD diagnostic.
- **Negative control:**
  - **Single fault:** Omit child cleanup on the timeout path.
  - **At-risk precondition:** An owned fixture child is still live when the timeout path starts.
  - **Expected RED:** The post-return census finds a surviving owned child.

### AC-9: Uncited verdict and failed arms

- **Given:** an uncited observation.
- **When:** Record the KEL74 result for the observed cell.
- **Then:** emitted KEL74 verdict is `unknown` even when transcripts match. A documented pending cell retains
  its implementing owner and declared expected failure. Ladder labels never become record verdicts; an arm
  failure never becomes silent success.
- **Negative control:**
  - **Single fault:** Turn an uncited matched cell into pass.
  - **At-risk precondition:** The arms agree but the cell lacks a citation.
  - **Expected RED:** The result must remain unknown rather than pass.

### AC-10: Offline PR replay

- **Given:** ordinary PR validation.
- **When:** Validate the committed evidence in the ordinary PR route.
- **Then:** it replays committed evidence offline without downloading or starting Electron. Recording is an
  explicit developer command; changed evidence enters through one reviewed fixture/golden/receipt/cell update,
  never a Keld-generated baseline.
- **Negative control:**
  - **Single fault:** Invoke the recorder during PR replay.
  - **At-risk precondition:** The fixture is an ordinary offline PR replay with committed evidence.
  - **Expected RED:** The recorder invocation violates the offline route.

## 4. Design

### 4.1 Owners, trust and current gaps

GH532 owns evidence meaning; GH566 remains the one parser and validator; this spec owns the
differential fixture and transcript contract. GH495 owns the command and child lifetime adapter.
Observation bytes are untrusted input. A JSON row, correct digest or exit zero alone is not proof
that the intended runtime or test ran. GH1162 owns Bun admission provenance separately.

At the source baseline, GH566 only accepts `artifact_digest: manifest_bytes`
(`crates/keld-compat/tests/support/corpus_manifest.rs:1013`); its denominator
digest is the exact manifest bytes. KEL77 has the separate private `digest_named_blobs` helper.
One hand-run Electron 44.4.5 reference exists
(`crates/keld-compat/fixtures/module-process-corpus/oracle/REPRODUCE.txt:1`). It is not a recorder.
There is no GH411 execution receipt in the reviewed thread. Its decision packet specifies
experiments; it does not establish deterministic ordering or any allowed normalizer.

Compatibility fallback: not required for the new harness. Existing KEL77 records, frozen
lifecycle v0 and registered showcase/product v1 corpora retain their meaning.

### 4.2 Fixture package and transcript

Use `package.json` with `type: module`, a plain `main.js`, and when needed
`preload.cjs` plus a static nonempty HTML page. Keep each family's imports isolated.
Register lifecycle and event listeners synchronously before the first top-level await.
No TypeScript compiler, remote page, lazy dependency fetch or timing sleep is part of a fixture.

FACT: Electron 44.4.5 holds startup until the ESM entry finishes loading, while that load keeps
its event loop busy. So a listener added after an awaited timer can still receive `ready`.
Sources, retrieved 2027-01-02: [init.ts](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/lib/browser/init.ts#L193-L200)
(`appCodeLoaded!();` follows the entry import) and
[JoinAppCode](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/common/node_bindings.cc#L1109-L1134)
(`Pump the event loop until we get the signal that the app code has finished`).

Proposed row fields are `process`, `seq`, `kind`, `name`, `args`, plus optional diagnostic
timing outside comparison. `process` is a declared logical role, not a PID. `seq` starts at one
and is contiguous per process. The closed `kind` vocabulary is `event|call|resolve|reject|exit`.
Arguments use exact JSON values with deterministic object-key serialization; unsupported values
must have an explicitly reviewed tagged encoding, never lossy string coercion.

An Error projection retains exact name/message and any contract-relevant code. A dynamic numeric
argument, PID or platform string cannot be discarded simply because it differs. Prefer fixtures
that avoid irrelevant volatile fields. Any transformation still needs the receipt in AC-5.

Causal edges name two exact logical-row identities and the fixture operation that causes them,
for example a request observation preceding its correlated reply. Compare each process sequence
first, then edge obligations; do not infer a global order from wall clocks or pipe arrival.
A missing edge endpoint fails. The GH411 renderer arm must qualify any additional ordering claim.

### 4.3 Electron identity and recorder preparation

| Identity | Value at the reviewed pin | Evidence status |
|---|---|---|
| Electron version | `44.4.5` | Release/tag metadata read |
| Tag commit | `694f45852a0f1726cd23bfd379854de489cccb65` | Annotated tag peeled through GitHub API |
| npm dist shasum | `0be094f8e783febba75d591106f5c61c1e511b70` | Matches [npm metadata](https://registry.npmjs.org/electron/44.4.5), read 2027-01-02 |
| darwin-arm64 archive SHA-256 | `a212eee63ba2f45fd83bd28f77a3e3313a336ad17a4c25adf617942eef5e0e2c` | Matches `SHASUMS256.txt`, read 2027-01-02 |
| linux-x64 archive SHA-256 | `04586a0ec46c3283fbdaef85530f561f71f0b5e136ad0cb9ef63683615609780` | Matches `SHASUMS256.txt`, read 2027-01-02 |
| win32-x64 archive SHA-256 | `11c395820a5aaa8ebcc0686b476d0ac98a730274ebfbdc8cf5538a7c2815cb5d` | Matches `SHASUMS256.txt`, read 2027-01-02 |

The three archive digests match their lines in the release
[SHASUMS256.txt](https://github.com/electron/electron/releases/download/v44.4.5/SHASUMS256.txt),
retrieved 2027-01-02. Before approval, retain those raw bytes and the npm receipt. No binary was
downloaded or executed. A runtime startup witness checks `process.versions.electron` and the actual
main-process API shape. The version alone is not enough:
[Node mode sets it too](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/common/node_bindings.cc#L1235-L1238)
(`versions.SetReadOnly(ELECTRON_PROJECT_NAME, ELECTRON_VERSION_STRING);`, used by `node_main.cc`).
GH495 specifies child-only environment control.

The pinned upstream test workflow sets CrashReporter `DialogType=server` and Electron
`ApplePersistenceIgnoreState=YES` on macOS. Reproduce the relevant settings on a dedicated,
authorized recorder account, capture previous values and restore them on all exits.
Do not copy unrelated setup-assistant termination, screenshot permission or Xcode steps into
a user's machine. macOS arm64 is the first recorder lane; other display qualifications are future.

### 4.4 One fixture-set digest and an explicit owner amendment

Promote the exact KEL77 framing function into proposed test-support owner
`crates/keld-compat/tests/support/fixture_digest.rs`; both test crates consume that source.
Keep enumeration local to each caller, but pass one ordered set of UTF-8 relative POSIX paths
and bytes to the shared pure helper. Reject duplicate paths, escapes, symlinks and empty sets
at the new fixture intake. Preserve the existing KEL77 corpus byte-for-byte during migration.

Framing is SHA-256 over each byte-sorted relative path, a NUL separator, little-endian u64 byte
length and raw file bytes. The fixture root contains only inputs: package, JavaScript, preload,
static page and referenced assets. Archives, installed runtimes, goldens, manifests and receipts
live outside it; otherwise recording changes its own input identity.

For **new differential harness corpora only**, propose registration-owned
`Shape::DifferentialV2`, document tag `keld.compat.corpus/v2`, and
`artifact_digest: fixture_set`. It lowers into GH566's existing Corpus owner.
This is the future class already identified by GH532 Rule 5, not an accepted v1 spelling.

| Binding | Proposed differential value | Current showcase v1 value |
|---|---|---|
| Record `artifact.sha256` | Fixture-set digest | Exact manifest digest |
| Denominator `corpus_sha256` | Same fixture-set digest | Same manifest digest |
| Receipt `manifest_sha256` | Exact raw manifest bytes | GH663 receipt proposal |
| Receipt fixture binding | Exact same fixture-set digest | Optional source evidence, not artifact meaning |

The owner validates registration, manifest shape, exact cell set, document snapshots, fixture
digest and receipt binding before scoring. A one-byte manifest edit invalidates its receipt even
when fixture inputs are unchanged. A one-byte fixture edit invalidates artifact and denominator.
Do not add a second score path or silently loosen `Shape::V1`. The amendment must update GH532's
closed-set explanation and GH566 D2/D3/D7/consumer protocol in one approved change.

Rejected for this differential class: assigning `artifact.sha256` to manifest bytes, installed
Electron binaries, a JSON reserialization, or an arbitrary ZIP. Each has a separate named digest.
GH663's proposed v1 showcase producer keeps manifest bytes.

### 4.5 Failure and lanes

Arm state is prepared → running → terminal → reaped. Timeout, output overflow, parse rejection,
startup mismatch and panic/unwind all reach the owned reap path; terminal observation is not proof
of OS quiescence. Bound output and parsing before allocating from child-controlled lengths.
A run receipt is accepted only after required cleanup succeeds.

A Keld missing-export error is recorded as an arm failure with the relevant existing diagnostic;
it never suppresses neighboring fixtures. Bun reports a missing named export as a `SyntaxError`
without a KELD code ([GH565](gh565-link-time-electron-bindings/index.md)), so the harness attaches the code. For an uncited cell, GH532 still forces evidence
`unknown`; the separate run failure stays visible and fails the harness. No invented KELD code
is allocated by this spec; GH1101 and the implementation owner must approve any unmet code need.

PRs replay committed goldens offline. Developer recording uses the verified Electron arm.
GH585 may later compare fresh recordings with those goldens; it cannot rewrite them.

Rejected alternatives: running or translating Electron's spec tree; the golden transcript as
sole oracle; wall-clock timing comparison; re-recording goldens from the Keld arm; a CDP/Playwright
driver; TypeScript fixtures behind a transpile step; lazy npx download at record time.
These either change the measured subject, add an unnecessary driver or weaken the source contract.

Runtime seam: test parent owns arm processes, pipe buffers and cleanup; no production callback,
principal or capability changes. New types are test-only rows, causal edges and the proposed
GH566 shape. No kipc wire, permissions or shipped API changes. Public document-format review is
required before the future shape or shared test-source migration is implemented.

## 5. Boundaries

Future work may touch keld-compat test support/fixtures, the KEL77 test caller and the exact
GH532/GH566 amendment. This publication adds only this spec file.
Do not modify runtime behavior, product corpus receipts, frozen v0, existing v1 digest meaning,
CI schedules, dependency manifests or architecture policy without the separate applicable gate.
Root owns catalog edits; other family authors own their fixture implementations.

## 6. Tasks

The tasks are ordered and independently reviewable.

### T-1: Collect owner evidence and approval

- **Blocked by:** none

- [ ] Complete GH411 execution receipt and checksum/npm identity receipt; qualify macOS prep
  and independent normalizer controls, then obtain exact spec/owner-amendment approval.
### T-2: Reuse the digest and admit the reviewed corpus shape

- **Blocked by:** T-1

- [ ] Promote the digest helper with KEL77 byte-equivalence and collision-framing controls;
  admit only the reviewed new differential shape through GH566, preserving all old corpora.
### T-3: Validate packages records and comparisons

- **Blocked by:** T-2

- [ ] Implement package/row/edge validation and comparator with malformed, order and
  undeclared-field controls; feed existing evidence validation.
### T-4: Integrate existing process ownership and recording

- **Blocked by:** T-3

- [ ] Integrate GH495 process ownership and developer recording with identity, cleanup and
  per-fixture failure controls; qualify one real macOS fixture.
### T-5: Qualify ordinary offline replay

- **Blocked by:** T-4

- [ ] Add offline PR replay and atomic evidence-update review, keeping GH585 parked.

## 7. Test plan & evidence

| AC | Independent positive and negative proof |
|---|---|
| 1 | ESM/main and CJS/renderer fixture runs; prove registration before first await and confirm event delivery; independently witness the event before late registration and require missing delivery; test absent export separately |
| 2 | Verified archive startup; change one checksum digit, absent archive, Node-mode child |
| 3 | Valid rows; duplicate/missing sequence, malformed argument, unknown kind |
| 4 | Same per-process sequence; swap events, remove an endpoint or reverse a causal edge |
| 5 | Receipt-backed declaration; remove citation or normalize a forbidden field |
| 6 | Fixed KEL77 bytes and a pinned pre-migration digest; omit only the file-length field and require a digest mismatch; test rename/content shuffle and retaining a duplicate owner separately |
| 7 | New shape receipt/denominator binding; mutate manifest, fixture or v1 digest selector separately |
| 8 | Owned successful child; force timeout, overflow, parser error and unwind, then census live children |
| 9 | Cited/pending/uncited cells; mutate unknown to pass or suppress a module-link failure |
| 10 | Network-disabled replay; recorder invocation in PR route or Keld-generated golden is rejected |

No listed experiment ran in this drafting session. Use handshakes and process-exit evidence,
not sleeps. Run per-platform cleanup controls before claiming that lane.

## 8. Review gates triggered

Documentation publication: none. Implementation: human approval of this exact spec plus GH411;
GH532/GH566 public document-format amendment; cross-crate test-support migration review; dependency
review only if the chosen implementation adds a manifest entry. Existing permission and wire
owners are unchanged. Native recording needs an actual capable platform owner.

## 9. Perf impact

No measured change. Proposed work adds test processes and bounded transcript storage only.
Record raw run time, peak retained rows and artifact size during qualification; do not claim an
improvement or relax a production budget. Output/fixture limits must be chosen before approval.

## 10. Open questions, blockers & unknowns

The following questions block implementation.

- GH411 raw repeated-run/renderer receipt, including any allowed normalizer, is still absent.
- Approve the explicit DifferentialV2/digest amendment and the shared test-source location.
- Retain the raw SHASUMS and npm receipts; qualify recorder OS preparation and limits.
- Select existing typed diagnostics for malformed rows, undeclared variability and child cleanup,
  or obtain any necessary allocation through GH1101 before emitting a new identifier.
