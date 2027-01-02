# Acceptance criteria

Part of: [index](index.md)

Owns: section 3.

## 3. Acceptance criteria

Each criterion is binary and becomes a test. C01 to C24 are the identifiers of the approved contract.
The required results keep the approved wording. The Given, When and negative-control fields restate the approved rows and their first falsifiers.

### AC-1: C01 One kind

- **Given:** A v1 product manifest and its records exist.
- **When:** The manifest parser and the run check read them.
- **Then:** All cells share the manifest's single `kind`. A per-cell `kind` override or an install-kind record in the workflow manifest is rejected, not silently admitted.
- **Negative control:**
  - **Single fault:** Make the run check ignore the record's `kind`.
  - **At-risk precondition:** An install-kind record sits in the workflow run. All other fields match.
  - **Expected RED:** The faulty check admits the record, so the mixed-kind test fails.

### AC-2: C02 Six named operations

- **Given:** The first-proof corpus partitions are defined.
- **When:** The corpus cells are built.
- **Then:** Exactly the six operation rows in section 4.3 exist in their correct kind partitions, each with a real independent oracle and one named negative control. No generic `app_run` `OperationKind` is added.
- **Negative control:**
  - **Single fault:** Add one unregistered cell to a partition.
  - **At-risk precondition:** The manifest otherwise parses and matches its denominator.
  - **Expected RED:** The membership test finds a cell outside the six rows and fails.

### AC-3: C03 Genuine install

- **Given:** No KEL-141 distribution artifact exists.
- **When:** An install cell is attempted.
- **Then:** The result is `unknown`, never `pass` or `waived`.
- **Negative control:**
  - **Single fault:** Change the evidence to a dev-staged project (`.keld/dev`) and let it count as an installer.
  - **At-risk precondition:** The staged Host starts and works.
  - **Expected RED:** An install `pass` appears, so the test that requires `unknown` fails.

### AC-4: C04 Activation

- **Given:** The app source is pinned.
- **When:** The pinned app is launched.
- **Then:** `pass` only after Host-observed first load of the **app's** document, authenticated live role, successful module evaluation and no fatal initialization error. A placeholder renderer/`whenReady` log alone fails.
- **Negative control:**
  - **Single fault:** Replace the app document with a healthy blank test page.
  - **At-risk precondition:** The Host, role and window are live.
  - **Expected RED:** The activation cell does not pass, so the expected `pass` test turns RED.

### AC-5: C05 Open

- **Given:** A controlled valid file exists.
- **When:** The actual app's Open workflow is used on it.
- **Then:** Independent file selection plus actual app document identity/content corresponds to that file.
- **Negative control:**
  - **Single fault:** Return success from the open dialog but leave the document unchanged.
  - **At-risk precondition:** The app is active and the file is valid.
  - **Expected RED:** The document identity check finds the old document and the cell fails.

### AC-6: C06 Edit

- **Given:** The controlled document is open.
- **When:** A controlled meaningful edit is made through the real app UI.
- **Then:** The app document model/visible artifact changes as observed independently, with before/after content identity.
- **Negative control:**
  - **Single fault:** Emit a keystroke event or console `edited` log without a changed document.
  - **At-risk precondition:** The document is active and editable.
  - **Expected RED:** The before/after content is equal, so the cell fails.

### AC-7: C07 Save

- **Given:** The controlled document has an observed edit.
- **When:** The edited document is saved.
- **Then:** A real on-disk file at the chosen target has bytes/semantic content matching the observed edit, read after the save completion.
- **Negative control:**
  - **Single fault:** Emit a save event with unchanged bytes.
  - **At-risk precondition:** The target path is writable and holds the old bytes.
  - **Expected RED:** The independent readback finds the old content and the cell fails.

### AC-8: C08 Unsaved close

- **Given:** A further **unsaved** edit was made after any earlier save.
- **When:** Close is invoked.
- **Then:** Observe the **pinned app's actual decision UI** (native modal or app-owned in-page modal as its source specifies). The app stays open on Cancel, and the chosen Save/Discard path has the documented effect.
- **Negative control:**
  - **Single fault:** Close without a real prompt, or display a fake test-owned modal.
  - **At-risk precondition:** The document is dirty.
  - **Expected RED:** No app-owned decision UI and state change is observed, so the cell fails.

### AC-9: C09 App pin

- **Given:** An **independently approved, code-owned app-id→source-closure registry** exists.
- **When:** A run is prepared from upstream source.
- **Then:** The **complete** source closure must match the registry. For draw.io it has the separate desktop and webapp repositories/commits, the pinned lockfile/dependencies, and one declared committed patch with SHA-256 and applied-source verification.
  A self-consistent but different source pair, missing webapp pin, undeclared edit or unapplied patch is refused. See Q-1 for the patch rule.
- **Negative control:**
  - **Single fault:** Supply a different but internally consistent desktop/webapp commit pair.
  - **At-risk precondition:** All hashes inside the supplied receipt agree with each other.
  - **Expected RED:** A check that compares only internal hashes admits the run, so the wrong-pair test fails.

### AC-10: C10 One `artifact.sha256` meaning

- **Given:** A v1 physical product corpus is committed.
- **When:** The corpus is scored.
- **Then:** `artifact.sha256` = denominator `corpus_sha256` = digest of exact **committed corpus manifest bytes**.
- **Negative control:**
  - **Single fault:** Substitute the Host/Bun executable hash, or flip one manifest byte.
  - **At-risk precondition:** All other record fields match.
  - **Expected RED:** The digest comparison refuses the record. A scorer that accepts it fails the test.

### AC-11: C11 Version and engine

- **Given:** A product run was observed.
- **When:** A product record is offered for acceptance.
- **Then:** Independently measured actual Keld/Host executable identity, Bun version and **live Bun image** SHA-256, engine token/revision and OS/arch match the observed execution and the manifest's engine. Record measurement source/time and live process binding.
  Missing image/engine proof leaves that product claim `unknown`, not inferred from a permissions digest.
- **Negative control:**
  - **Single fault:** Record a wrong measured Host or Bun image SHA-256.
  - **At-risk precondition:** The manifest digest, platform and profile label match.
  - **Expected RED:** A reader without the image check admits the record, so the wrong-image test fails.

### AC-12: C12 Trusted Host generation

- **Given:** A collector is attached to a Host session.
- **When:** It observes an initial/successor application generation.
- **Then:** It accepts a Host-owned principal only after verified policy admission, real Host/Guardian attachment, authenticated link and successful **current/running/reader** installation **at action time**.
  Printed `admitted legacy` text, pre-bind death, stale G1 or foreign principal cannot create a **new** successful cell.
- **Negative control:**
  - **Single fault:** Let a child-printed `admitted legacy` line count as admission.
  - **At-risk precondition:** The child runs, but its generation was never bound.
  - **Expected RED:** A successful cell appears without a Host fact, so the forged-line test fails.

### AC-13: C13 Frozen request, fresh effective state

- **Given:** One Host session has an explicit Legacy request.
- **When:** G1 exits and G2 is admitted within that session.
- **Then:** The Host-origin record binds the original verified policy digest and the **new** G2 principal and its separately witnessed effective state.
  In the **same explicitly Legacy-requested frozen Host session**, an actual effective Unverified G2 is an **admission-policy mismatch**, never an admissible successful Legacy or Unverified product cell. Retain the observed anomaly as a failure diagnostic.
  A forged G2 state reset against Host-witnessed Legacy or replayed G1 also refuses. A genuinely fresh **no-profile Host session** remains valid Unverified evidence.
- **Negative control:**
  - **Single fault:** Use the G1 effective state as the G2 state.
  - **At-risk precondition:** The real G2 state is Unverified in the frozen Legacy session.
  - **Expected RED:** The faulty reader admits G2 as Legacy, so the mismatch test fails.

### AC-14: C14 Profile label

- **Given:** A product run has a bound receipt.
- **When:** Its product records are validated.
- **Then:** Unverified → `unverified`, Legacy → `legacy_sandbox_off` and qualified Strict → `strict_bun` by **consuming X03-T5's KEL-78 profile meaning and X01-T3/GH-532's existing KEL-74 label map**, not defining a new one. An unqualified Strict claim fails.
- **Negative control:**
  - **Single fault:** Label a record Legacy under an Unverified receipt.
  - **At-risk precondition:** The cells and digests match.
  - **Expected RED:** The record is refused with `LabelMismatch`. A reader that admits it fails the test.

### AC-15: C15 Receipt/record coverage

- **Given:** A product run has a receipt.
- **When:** The run is validated for admission.
- **Then:** The **new X02-T5 reader** first rejects an empty or duplicated receipt cell set and binds every cell to a generation active at its actual observation time. Then the existing KEL-74 record set must equal that receipt set exactly.
  Two receipt copies of cell A with one record A, `[]` with zero records, a missing cell or an uncovered extra pass must all reject.
- **Negative control:**
  - **Single fault:** Remove the duplicate-cell check.
  - **At-risk precondition:** The receipt has cell A two times and the run has one record A.
  - **Expected RED:** The run is admitted, so the duplicate-cell test fails.

### AC-16: C16 Evidence custody

- **Given:** Recorded OS and Host evidence exists.
- **When:** The reader consumes it.
- **Then:** For a **cooperating** app, a genuinely Host-owned in-process observation bound to an independent OS test/collector and immutable published evidence may substantiate a **bounded behavioral** pass.
  A malicious uncontained same-UID app needs proven stronger independent collector custody for an adversarial authenticity claim; otherwise that claim is `unknown`.
  Writable same-UID files, mutable URLs, `file:` paths, app stdout or self-asserted JSON origins never alone qualify.
- **Negative control:**
  - **Single fault:** Accept a same-UID writable file as the only evidence.
  - **At-risk precondition:** The file has valid receipt syntax and matching digests.
  - **Expected RED:** The reader admits it, so the custody test fails.

### AC-17: C17 Platform honesty

- **Given:** A cell has no qualified observer/artifact on an OS.
- **When:** That OS lane is reported.
- **Then:** That lane is `unknown` with no successful cell or implicit Linux/Windows qualification inherited from a Mac test.
- **Negative control:**
  - **Single fault:** Copy a Mac `pass` to the Windows lane.
  - **At-risk precondition:** No native Windows oracle ran.
  - **Expected RED:** The Windows lane shows a `pass`, so the platform test fails.

### AC-18: C18 Denominator and percent

- **Given:** A product run is noncommitted, partial, mixed-profile, or nonempty without a receipt.
- **When:** The run is validated.
- **Then:** The current `ProductRecordsNeedReceipt` error refuses nonempty product records without a validated receipt. **Only** a successfully validated partial/uncommitted board has `complete=false` and no product percentage.
  X02-T6 must **add** an explicit code+docs+committed-evidence registration check (not an existing implemented census).
- **Negative control:**
  - **Single fault:** Add a product id only to the code whitelist.
  - **At-risk precondition:** The scoreboard document and committed evidence do not name the id.
  - **Expected RED:** The new X02-T6 gate fails.

### AC-19: C19 Citations and pin

- **Given:** A v1 `pass`/`fail` cell is declared.
- **When:** The manifest is admitted.
- **Then:** The cell retains the prescribed Electron v44.4.5 pin and byte-verified committed `doc_citation` snapshot (`gh532`). A purely app-specific observation with no applicable citation stays `unknown`, not invented as an Electron normative claim.
- **Negative control:**
  - **Single fault:** Cite a quote that is not in the pinned source, with a digest that matches the fake quote.
  - **At-risk precondition:** The cell fields are otherwise valid.
  - **Expected RED:** The snapshot check refuses the cell. A check of the digest alone admits it and fails the test.

### AC-20: C20 Source/architecture truth

- **Given:** Architecture 04 section 6 and this spec are on the branch.
- **When:** They are reviewed.
- **Then:** No `gitignored fixtures`, nonexistent `--headless --smoke` CLI or assumed completed install path remains as a current rule.
- **Negative control:**
  - **Single fault:** Reinsert the sentence that puts product fixtures in a separate, gitignored store.
  - **At-risk precondition:** The rest of section 6 is unchanged.
  - **Expected RED:** The docs review or negative check finds the contradiction with the committed-bytes digest rule and rejects it.

### AC-21: C21 Single owner

- **Given:** The implementation and this spec exist.
- **When:** Their code paths are inspected.
- **Then:** Product receipt reader/shape extends the existing `corpus_runs` owner under `corpus_manifest`. No second parser, legacy-state label table, scorer, runtime receipt authority or duplicate host identity owner is introduced.
- **Negative control:**
  - **Single fault:** Add a second digest helper, score map or runtime receipt protocol.
  - **At-risk precondition:** The second copy gives equal results today.
  - **Expected RED:** The source-owner review finds two owners and rejects the change.

### AC-22: C22 Causal G1/G2 operations

- **Given:** A G1 asynchronous app action is in progress.
- **When:** It completes after another generation becomes current.
- **Then:** A successful cell requires Host-owned initiating request identity **and** independently observed effect commit/completion tied to the same generation. A delayed G1 result observed during G2 cannot be attributed to G2.
  An ambiguous spanning operation remains `unknown` or is retested with distinct G2-owned data.
- **Negative control:**
  - **Single fault:** Attribute an effect to the generation that is current when it is observed.
  - **At-risk precondition:** A held G1 write is delivered after G2 binds.
  - **Expected RED:** G2 gets a `pass` for the G1 write, so the misattribution test fails.

### AC-23: C23 Attempt census

- **Given:** Multiple attempts or split runs exist for one product partition/platform/source/profile.
- **When:** A result is published.
- **Then:** The collector gives each physical attempt a stable run identity and retains failures/unknowns, current generation changes and cleanup outcomes.
  One reviewer-approved, deterministic selected run per declared partition/lane or an explicit all-runs report is published. Dropping a failed attempt or cherry-picking a later passing G2 subset cannot publish an unqualified product percentage.
- **Negative control:**
  - **Single fault:** Remove failed attempt A and publish only passing attempt B.
  - **At-risk precondition:** B's single-run record matches its manifest.
  - **Expected RED:** A publisher without the census accepts B alone, so the census test fails.

### AC-24: C24 Renderer/document identity

- **Given:** A UI cell action was started on one app document.
- **When:** The cell is observed across navigation, reload or Bun recovery.
- **Then:** The collector binds the actual Host-owned WebView/window identity **and** its Host-owned navigation/document generation and the pinned app page identity to the initiating action and observed UI result.
  A stale renderer message, post-navigation old document or foreign page cannot provide a new successful product UI cell. Until GH #541/#552/#542 generation/channel enforcement is qualified, UI-cell acceptance remains `unknown`.
- **Negative control:**
  - **Single fault:** Replay the old renderer event after a navigation to a different document.
  - **At-risk precondition:** The Bun process is authenticated and current.
  - **Expected RED:** A collector that checks only the Bun role admits the event, so the stale-document test fails.

A `pass` is never awarded by a source-only or mocked fixture. **Verdicts remain constrained by GH-532/566 v1 admission:** a qualified, cited `fail` requires a manifest `expected_verdict:fail` with exactly one `implementing_ticket` or `intentional_divergence`. An uncited/not-attempted/inconclusive cell is `unknown`, and a `fail` record for an expected-`unknown` cell is rejected with
`RecordMismatch`. When a cell expected to pass actually fails, its mapped conformance test must turn RED; an owner-reviewed manifest/denominator/receipt update with citation and red-cell key is required before a matching `fail` record can be admitted. Never silently flip record verdicts to turn a failing test green. Existing GH-532 red-until-implemented fixture semantics stay separate: a
**test** can pass while the product operation's record correctly says `fail` or `unknown`.
