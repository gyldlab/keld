# Acceptance criteria

Part of: [index](index.md)

Owns: original sections 3.

## 3. Acceptance criteria: binary, each becomes a test

### AC-1: C01 (existing identifier)

- **ID:** C01 · One kind
- **Input / action:** Parse a v1 product manifest and records
- **Required result and the specific falsifying mutation:** All cells share its single `kind`; a per-cell `kind` override or install-kind record in the workflow manifest is rejected, not silently admitted

### AC-2: C02 (existing identifier)

- **ID:** C02 · Six named operations
- **Input / action:** Build first-proof corpus cells
- **Required result and the specific falsifying mutation:** Exactly the six operation rows in section 4.3 exist in their correct kind partitions, each with a real independent oracle and one named negative control; no generic `app_run` `OperationKind` is added

### AC-3: C03 (existing identifier)

- **ID:** C03 · Genuine install
- **Input / action:** Attempt an install cell without a KEL-141 distribution artifact
- **Required result and the specific falsifying mutation:** `unknown`, never `pass` or `waived`; change the evidence to a dev-staged project and verify it still cannot pass

### AC-4: C04 (existing identifier)

- **ID:** C04 · Activation
- **Input / action:** Launch pinned app source
- **Required result and the specific falsifying mutation:** `pass` only after Host-observed first load of the **app's** document, authenticated live role, successful module evaluation and no fatal initialization error; a placeholder renderer/`whenReady` log alone fails

### AC-5: C05 (existing identifier)

- **ID:** C05 · Open
- **Input / action:** Use the actual app's Open workflow on a controlled valid file
- **Required result and the specific falsifying mutation:** Independent file selection plus actual app document identity/content corresponds to that file; an open-dialog return with unchanged document fails

### AC-6: C06 (existing identifier)

- **ID:** C06 · Edit
- **Input / action:** Make a controlled meaningful edit through the real app UI
- **Required result and the specific falsifying mutation:** The app document model/visible artifact changes as observed independently, with before/after content identity; a keystroke event or console `edited` log without changed document fails

### AC-7: C07 (existing identifier)

- **ID:** C07 · Save
- **Input / action:** Save the controlled edited document
- **Required result and the specific falsifying mutation:** A real on-disk file at the chosen target has bytes/semantic content matching the observed edit, read after the save completion; an emitted save event with unchanged bytes fails

### AC-8: C08 (existing identifier)

- **ID:** C08 · Unsaved close
- **Input / action:** Make a further **unsaved** edit after any earlier save, then invoke close
- **Required result and the specific falsifying mutation:** Observe the **pinned app's actual decision UI** (native modal or app-owned in-page modal as its source specifies), app stays open on Cancel and the chosen Save/Discard path has the documented effect; closing without a real prompt or displaying a fake test-owned modal fails

### AC-9: C09 (existing identifier)

- **ID:** C09 · App pin
- **Input / action:** Prepare a run from upstream source
- **Required result and the specific falsifying mutation:** The **complete** source closure (for draw.io, its separate desktop and webapp repositories/commits, pinned lockfile/dependencies, and one declared committed patch with SHA-256 and applied-source verification) must match an **independently approved, code-owned app-id→source-closure registry**. A self-consistent but different
  source pair, missing webapp pin, undeclared edit or unapplied patch is refused

### AC-10: C10 (existing identifier)

- **ID:** C10 · One `artifact.sha256` meaning
- **Input / action:** Score a v1 physical product corpus
- **Required result and the specific falsifying mutation:** `artifact.sha256` = denominator `corpus_sha256` = digest of exact **committed corpus manifest bytes**; substituting the Host/Bun executable hash or flipping one manifest byte is rejected

### AC-11: C11 (existing identifier)

- **ID:** C11 · Version and engine
- **Input / action:** Accept a product record
- **Required result and the specific falsifying mutation:** Independently measured actual Keld/Host executable identity, Bun version and **live Bun image** SHA-256, engine token/revision and OS/arch match the observed execution and manifest's engine. Record measurement source/time and live process binding; missing image/engine proof leaves that product claim `unknown`, not inferred
  from a permissions digest

### AC-12: C12 (existing identifier)

- **ID:** C12 · Trusted Host generation
- **Input / action:** Collector observes an initial/successor application generation
- **Required result and the specific falsifying mutation:** It accepts a Host-owned principal only after verified policy admission, real Host/Guardian attachment, authenticated link and successful **current/running/reader** installation **at action time**; printed `admitted legacy` text, pre-bind death, stale G1 or foreign principal cannot create a **new** successful cell

### AC-13: C13 (existing identifier)

- **ID:** C13 · Frozen request, fresh effective state
- **Input / action:** G1 exits and G2 is admitted within one Host session
- **Required result and the specific falsifying mutation:** The Host-origin record binds original verified policy digest and **new** G2 principal and its separately witnessed effective state. In the **same explicitly Legacy-requested frozen Host session**, an actual effective Unverified G2 is an **admission-policy mismatch**, never an admissible successful Legacy or Unverified
  product cell; retain the observed anomaly as a failure diagnostic. A forged G2 state reset against Host-witnessed Legacy or replayed G1 also refuses. A genuinely fresh **no-profile Host session** remains valid Unverified evidence

### AC-14: C14 (existing identifier)

- **ID:** C14 · Profile label
- **Input / action:** Validate product records with bound receipt
- **Required result and the specific falsifying mutation:** Unverified → `unverified`, Legacy → `legacy_sandbox_off` and qualified Strict → `strict_bun` by **consuming X03-T5's KEL-78 profile meaning and X01-T3/GH-532's existing KEL-74 label map**, not defining a new one; a self-labelled Legacy record under unverified receipt or an unqualified Strict claim fails

### AC-15: C15 (existing identifier)

- **ID:** C15 · Receipt/record coverage
- **Input / action:** Validate an admitted product run
- **Required result and the specific falsifying mutation:** The **new X02-T5 reader** first rejects an empty or duplicated receipt cell set and binds every cell to a generation active at its actual observation time; then the existing KEL-74 record set must equal that receipt set exactly. Two receipt copies of cell A with one record A, `[]` with zero records, a missing cell or an
  uncovered extra pass must all reject

### AC-16: C16 (existing identifier)

- **ID:** C16 · Evidence custody
- **Input / action:** Consume recorded OS and Host evidence
- **Required result and the specific falsifying mutation:** For a **cooperating** app, a genuinely Host-owned in-process observation bound to an independent OS test/collector and immutable published evidence may substantiate a **bounded behavioral** pass. A malicious uncontained same-UID app needs proven stronger independent collector custody for an adversarial authenticity claim;
  otherwise that claim is `unknown`. Writable same-UID files, mutable URLs, `file:` paths, app stdout or self-asserted JSON origins never alone qualify

### AC-17: C17 (existing identifier)

- **ID:** C17 · Platform honesty
- **Input / action:** A cell has no qualified observer/artifact on an OS
- **Required result and the specific falsifying mutation:** That lane is `unknown` with no successful cell or implicit Linux/Windows qualification inherited from a Mac test; making it pass without a native oracle fails

### AC-18: C18 (existing identifier)

- **ID:** C18 · Denominator and percent
- **Input / action:** Validate a noncommitted, partial, mixed-profile or nonempty receipt-free product run
- **Required result and the specific falsifying mutation:** The current `ProductRecordsNeedReceipt` error refuses nonempty product records without a validated receipt; **only** a successfully validated partial/uncommitted board has `complete=false` and no product percentage. X02-T6 must **add** an explicit code+docs+committed-evidence registration check; a whitelist-only edit must
  make that new gate fail (not an existing implemented census)

### AC-19: C19 (existing identifier)

- **ID:** C19 · Citations and pin
- **Input / action:** Declare a v1 `pass`/`fail` cell
- **Required result and the specific falsifying mutation:** It retains the prescribed Electron v44.4.5 pin and byte-verified committed `doc_citation` snapshot (`gh532`). A purely app-specific observation with no applicable citation stays `unknown`, not invented as an Electron normative claim

### AC-20: C20 (existing identifier)

- **ID:** C20 · Source/architecture truth
- **Input / action:** Review architecture 04 section 6 and the new spec
- **Required result and the specific falsifying mutation:** No `gitignored fixtures`, nonexistent `--headless --smoke` CLI or assumed completed install path remains; reintroducing one is rejected by a docs negative check

### AC-21: C21 (existing identifier)

- **ID:** C21 · Single owner
- **Input / action:** Inspect code paths and this spec
- **Required result and the specific falsifying mutation:** Product receipt reader/shape extends the existing `corpus_runs` owner under `corpus_manifest`; no second parser, legacy-state label table, scorer, runtime receipt authority or duplicate host identity owner is introduced

### AC-22: C22 (existing identifier)

- **ID:** C22 · Causal G1/G2 operations
- **Input / action:** A cross-generation asynchronous app action completes after another generation becomes current
- **Required result and the specific falsifying mutation:** A successful cell requires Host-owned initiating request identity **and** independently observed effect commit/completion tied to the same generation; a delayed G1 result observed during G2 cannot be attributed to G2. An ambiguous spanning operation remains `unknown` or is retested with distinct G2-owned data. Inject a
  delayed G1 write after G2 binding and require misattribution to fail

### AC-23: C23 (existing identifier)

- **ID:** C23 · Attempt census
- **Input / action:** Multiple attempts or split runs for one product partition/platform/source/profile exist
- **Required result and the specific falsifying mutation:** Collector gives each physical attempt a stable run identity and retains failures/unknowns, current generation changes and cleanup outcomes. One reviewer-approved, deterministic selected run per declared partition/lane or an explicit all-runs report is published; dropping a failed attempt or cherry-picking a later passing G2
  subset cannot publish an unqualified product percentage

### AC-24: C24 (existing identifier)

- **ID:** C24 · Renderer/document identity
- **Input / action:** A UI cell is observed across navigation, reload or Bun recovery
- **Required result and the specific falsifying mutation:** The collector binds the actual Host-owned WebView/window identity **and** its Host-owned navigation/document generation and the pinned app page identity to the initiating action and observed UI result. A stale renderer message, post-navigation old document or foreign page cannot provide a new successful product UI cell;
  until GH #541/#552/#542 generation/channel enforcement is qualified, UI-cell acceptance remains `unknown`


A `pass` is never awarded by a source-only or mocked fixture. **Verdicts remain constrained by GH-532/566 v1 admission:** a qualified, cited `fail` requires a manifest `expected_verdict:fail` with exactly one `implementing_ticket` or `intentional_divergence`. An uncited/not-attempted/inconclusive cell is `unknown`, and a `fail` record for an expected-`unknown` cell is rejected with
`RecordMismatch`. When a cell expected to pass actually fails, its mapped conformance test must turn RED; an owner-reviewed manifest/denominator/receipt update with citation and red-cell key is required before a matching `fail` record can be admitted. Never silently flip record verdicts to turn a failing test green. Existing GH-532 red-until-implemented fixture semantics stay separate: a
**test** can pass while the product operation's record correctly says `fail` or `unknown`.
