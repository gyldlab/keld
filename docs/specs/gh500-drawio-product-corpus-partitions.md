# Spec: draw.io first-proof product corpus physical partitions (GH-500)

- Status: approved
- Tracker: GH-500
- Owner: @0monish / GYLDLAB
- Updated: 2026-12-30
- Pin: b4e9f4f2e0dc88ccb14407e4e839b50fabb6be50
- Human approval: [GH #500 exact-source implementation approval](https://github.com/gyldlab/keld/issues/500#issuecomment-6383291604), for design commit `284498123e80161042fdf362a62b57f7305fec5b`, original SHA-256 `eb9f2e3fdfcf5d197d09111a2468588d802b446545b06969748436c965ff4ff4`. This status-only amendment changes no design decision.
- Restructure: the 2026-12-30 change to the spec standard layout is editorial. The approved SHA-256 covers the original bytes, so the GH-500 approver must re-confirm this text.
- Linear: GH-500. #517 is the GitHub tracker of record. KEL-237 is reference only. The human approval date is 2026-10-24.
- Disposition: OPEN / DRAFT / DO NOT MERGE. No product runtime, executable receipt, scored draw.io result, committed product registry entry, or merge is authorized by this proposal.
- Basis: `origin/main b4e9f4f2e0dc88ccb14407e4e839b50fabb6be50` (the Pin). GH-587's approved contract is the design authority. Its PR #1146 and test-only shape PR #1147 remain unmerged. [GH-500 handoff](https://github.com/gyldlab/keld/issues/500#issuecomment-6381951609).

## 1. Goal & non-goals

Define the **physical corpus registration, fixture and runner contract** for the first macOS draw.io
product proof under KELD. Keep the exact, already approved GH-587 logical `electron-apps-v0` family.
Split it into three **kind-homogeneous** `keld.compat.corpus/v1` manifests. Each manifest has an
independent committed-byte denominator and operation cells. Preserve the one existing GH-532/GH-566
manifest reader, the KEL-74 scorer and the approved GH-589 acceptance specification. Preserve the
strict interpretation of observed versus merely expected outcomes.

Non-goals:

- This documentation change is **not** a product execution, a new v1 `app_run` operation, a new source-citation grammar, an authenticated Host-origin receipt format, an additional scorer/denominator owner, or a product-ID registration.
- Do not add product `pass`, `fail`, a completion percentage, a bundled app, or an installed-app claim based on source analysis, mocks, a placeholder page, a C15 test-local receipt or a successful Bun/Host broker request.
- Do not change GH-587's approved three-partition contract, GH-588/KEL-78 profile enforcement, #446/#449 Ready/window, #541/#552/#542 navigation-generation/channel security, #499 migration output, or the existing KEL-237 lifecycle corpus.
- No Windows/Linux/Strict lane extrapolation from macOS Legacy.
- No assumption that uncontained same-user Legacy evidence is tamper-proof against a hostile app.

## 2. Spec refs

- `docs/architecture/04-electron-compat.md` §§4,6. This includes the reviewed but **not yet merged** GH-587 architecture §6 correction in draft [#1146](https://github.com/gyldlab/keld/pull/1146).
- `docs/specs/kel74-compat-evidence-schema.md`, `crates/keld-compat/src/evidence.rs`, `src/evidence/scoring.rs`: closed `OperationKind` (`install`, `activation`, `primary_workflow`, `full_feature`), profile and output honesty. FACT: `crates/keld-compat/src/evidence.rs:293` defines `OperationKind`.
- `docs/specs/gh532-first-proof-evidence-rules.md` and `docs/specs/gh566-corpus-manifest-owner.md` own these rules:
  - the accepted Electron 44.4.5 normative reference;
  - `expected_verdict` plus implementing ticket;
  - the exact committed manifest SHA-256 and version-pinned doc snapshots;
  - single parser/test ownership;
  - red/fail/unknown admission and code-owned registration.
- **Approved GH-587** `docs/specs/gh587-electron-apps-v0-corpus-cells.md`, exact source approval [GH #587](https://github.com/gyldlab/keld/issues/587#issuecomment-6376877459): C01–C24, three partitions, actual Host and WebView generation, app source/patch, attempt census and bounded cooperative-app provenance.
- Draft test-only [#1147](https://github.com/gyldlab/keld/pull/1147) fixes duplicate receipt-cell admission. FACT: `validate_committed_runs` still fails closed with `ProductRecordsNeedReceipt` until a genuine collector is qualified (`crates/keld-compat/tests/support/corpus_runs.rs:361`).
- Approved GH-589 scoring-design decision [#589](https://github.com/gyldlab/keld/issues/589#issuecomment-6382252527) and current [draft #1157](https://github.com/gyldlab/keld/pull/1157): actual Mac application workflow and immutable evidence are distinct later stages.
- Owners: #499 owns migrated app/configuration/patch. #588 owns actual Host effective-state witnesses. #541/#552/#542 own document generation. KEL-141 owns real installation.
- Current implementation seams in `crates/keld-compat/tests/support/corpus_manifest.rs`: `REGISTRY`, `V1_SCHEMA`, `ADMITTED_PINS`, `Corpus::load`. FACT: `corpus_manifest.rs:91`, `:123`, `:294` and `:661` define them.
- Further seams: `tests/support/corpus_runs.rs` `validate_committed_runs` and the existing `tests/corpus_registry` suites.
- `crates/keld-compat/fixtures/window-corpus/{corpus.json,denominator.json}` demonstrates the v1 JSON structure. It is a **showcase**, not the draw.io product corpus.
- Pinned two-source closure: `jgraph/drawio-desktop@2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e` contains the actual `drawio` gitlink to `jgraph/drawio@24b76c2cbd55d88e354042e8d329a2e4708972bc`. Both are version 31.7.0.
- Upstream `package-lock.json` resolves **Electron 44.5.1**. The approved normative KELD oracle remains **44.4.5** at `694f45852a0f1726cd23bfd379854de489cccb65`. Never conflate the observed dependency version with the normative comparison pin.

## 3. Acceptance criteria

Each AC becomes a binary test. The ID in brackets is the original row label, then the owner. §7
lists further faults for each AC.

### AC-1: Load exactly three single-kind manifests (M01, GH-566)
- **Given:** The GH-500 physical corpus fixtures are committed.
- **When:** The existing GH-566 v1 parser loads them.
- **Then:** Exactly three physical `keld.compat.corpus/v1` manifests load, with one top-level `kind` per manifest. The parser rejects a mixed install/activation/workflow file or a per-cell kind override.
- **Negative control:**
  - **Single fault:** Add a cell of a second kind, or a per-cell kind override, to one manifest.
  - **At-risk precondition:** The manifest is otherwise valid and registered, so the parser reaches the kind check.
  - **Expected RED:** A parser that accepts the mixed manifest fails the AC-1 test.

### AC-2: Use only the fixed corpus identities (M02, GH-500)
- **Given:** The logical report grouping is `electron-apps-v0`.
- **When:** The registry resolves a physical corpus ID.
- **Then:** The physical IDs are exactly `electron-apps-v0-install`, `electron-apps-v0-activation` and `electron-apps-v0-primary-workflow`. An alias or an unregistered product ID cannot substitute.
- **Negative control:**
  - **Single fault:** Replace one physical ID with an alias of it.
  - **At-risk precondition:** The aliased manifest is otherwise byte-valid, so only the identity check can refuse it.
  - **Expected RED:** A registry that accepts the alias fails the AC-2 test.

### AC-3: Define exactly six unique cells (M03, GH-500)
- **Given:** The three physical manifests.
- **When:** The validator counts cells against the denominator.
- **Then:** Install has one cell, activation has one cell and workflow has four (`open`, `edit`, `save`, `close-unsaved-prompt`). Each `(operation_id,oracle_id)` is unique and has a named target/case and an independent negative control. An omitted or synthetic seventh cell, or a duplicate full `CellKey`, rejects.
- **Negative control:**
  - **Single fault:** Duplicate one full `CellKey`, or add a synthetic seventh cell.
  - **At-risk precondition:** The denominator digest matches the altered manifest, so only the cell census can refuse it.
  - **Expected RED:** A validator that accepts the altered cell set fails the AC-3 test.

### AC-4: Digest the exact committed manifest bytes (M04, GH-532)
- **Given:** A committed `corpus.json` and its `denominator.json`.
- **When:** The validator checks `artifact_digest: manifest_bytes` and the denominator `corpus_sha256`.
- **Then:** Both equal the SHA-256 of the exact committed `corpus.json` bytes. A Host, Bun or app-source SHA is never the corpus digest.
- **Negative control:**
  - **Single fault:** Mutate one byte of `corpus.json`, or substitute a Host/Bun/app-source SHA.
  - **At-risk precondition:** The manifest still parses, so the digest check is the only refusal.
  - **Expected RED:** A validator that accepts the mismatch fails the AC-4 test.

### AC-5: Pin the oracle, engine and platform (M05, GH-566)
- **Given:** The three physical manifests.
- **When:** The validator checks the pin table and engine.
- **Then:** Each manifest carries the Electron v44.4.5 peeled commit, `engine.macos=wkwebview` and `platforms:[macos]`.
- **Negative control:**
  - **Single fault:** Change the oracle prefix, the revision or the engine, or add an unsupported lane.
  - **At-risk precondition:** The rest of the manifest is valid and its digest matches.
  - **Expected RED:** A validator that accepts the change fails the AC-5 test.

### AC-6: Prove the real source closure (M06, #499 consumer)
- **Given:** An app source receipt or code registration for `drawio-desktop`.
- **When:** Admission checks the source closure.
- **Then:** The receipt proves the desktop commit, the actual matching webapp gitlink, the original locked dependency tree and the prepared application SHA. It may also prove **one** reviewed behavioral patch, with its path and hunk census.
- **Negative control:**
  - **Single fault:** Remove the webapp pin, use a self-consistent wrong source pair, or add a second undeclared hunk.
  - **At-risk precondition:** The record stays internally self-consistent, so only the closure check can refuse it.
  - **Expected RED:** An admission that accepts the record fails the AC-6 test.

### AC-7: Report actual versions apart from the normative pin (M07, #499/#589)
- **Given:** A measured run of the prepared application.
- **When:** The report states versions.
- **Then:** It reports actual Host/KELD/Bun/WKWebView image/version/OS identities and the actual installed Electron reference separately from the 44.4.5 normative documentation.
- **Negative control:**
  - **Single fault:** Claim 44.4.5 for a measured 44.5.1 executable.
  - **At-risk precondition:** The measured executable resolves Electron 44.5.1, per §2.
  - **Expected RED:** A report that does not refuse the claim fails the AC-7 test.

### AC-8: Keep unknown apart from genuine red (M08, GH-532)
- **Given:** A cell that is uncited, unexecuted or app-only.
- **When:** The validator reads its `expected_verdict`.
- **Then:** The cell has `expected_verdict: unknown` and no success/failure record. Admit `fail` only with actual mapped RED conformance, applicable byte-checked normative Electron documentation and exactly one `implementing_ticket` or `intentional_divergence`.
- **Negative control:**
  - **Single fault:** Replace an `unknown` with a fabricated `fail` or `pass`.
  - **At-risk precondition:** The cell has no admissible citation or mapped RED test.
  - **Expected RED:** A validator that accepts the fabricated verdict fails the AC-8 test.

An `expected_verdict` is not a predicted result. It is the exact state admitted by existing
citation/test machinery. A test can PASS because it correctly asserts a pending implementation's
fail. That is **not** a draw.io product PASS. U-1 owns the product result. Existing issue #500's
older wording assumed `expected_verdict:fail` for every noninstall cell before execution. That
assumption is **not automatically valid** for app-specific uncited workflows under GH-532/566.
Reconcile the actual native citation/mapped-test evidence. Do not fabricate a citation or weaken the
schema.

### AC-9: Cite only permitted Electron documentation (M09, GH-532)
- **Given:** A normative `pass` or `fail` cell.
- **When:** The closed parser reads its citation.
- **Then:** The cell uses the already permitted immutable Electron docs `doc_citation` and a byte-checked shared snapshot.
- **Negative control:**
  - **Single fault:** Cite arbitrary app JavaScript, or add an invented `source_receipt` field.
  - **At-risk precondition:** The rest of the cell is valid, so the citation grammar is the only refusal.
  - **Expected RED:** A parser that accepts the citation fails the AC-9 test.

### AC-10: Map every case to a real registered test (M10, GH-566)
- **Given:** Every manifested `test_path` and `test_name`.
- **When:** The existing `Runner`/registered target resolves them.
- **Then:** Each resolves to an actual compiled or Bun test selected by that runner.
- **Negative control:**
  - **Single fault:** Name a fictitious case, a stub with no independent assertion, or a source path not in the registry.
  - **At-risk precondition:** The manifest is otherwise valid and registered.
  - **Expected RED:** A resolver that accepts the case fails the AC-10 test.

### AC-11: Back product outcomes with real observations (M11, GH-589)
- **Given:** A real pinned macOS run of draw.io.
- **When:** The run records launch, Open, Edit, Save and dirty-close outcomes.
- **Then:** Actual app page/model, OS file effect and prompt/window evidence back each outcome.
- **Negative control:**
  - **Single fault:** Use a placeholder renderer, a console `save`, or a test-owned imitation dialog.
  - **At-risk precondition:** The run otherwise completes and emits records.
  - **Expected RED:** An admission that passes the imitation fails the AC-11 test.

### AC-12: Bind each receipt to the current trusted generation (M12, GH-587/#588)
- **Given:** A product run receipt.
- **When:** The consumer admits it at action time.
- **Then:** The receipt binds frozen verified policy, genuine effective state, RolePrincipal/current/reader-installed Host generation and active WebView/navigation/document identity.
- **Negative control:**
  - **Single fault:** Present a stale G1, a forged G2, a missing producer, a foreign page or an app-printed receipt.
  - **At-risk precondition:** The receipt is syntactically valid, so only the binding check can refuse it.
  - **Expected RED:** A consumer that does not refuse the receipt fails the AC-12 test.

### AC-13: Keep the full causal attempt census (M13, GH-589)
- **Given:** Every physical run.
- **When:** The scorer reads its attempts.
- **Then:** The run retains a stable attempt and the full initial/failure/unknown/retry census. It has unique request-generation initiation and independently observed effect completion.
- **Negative control:**
  - **Single fault:** Remove an earlier failed attempt, or attribute a delayed G1 write to G2.
  - **At-risk precondition:** The later attempt succeeded, so a cherry-picked score is possible.
  - **Expected RED:** The scorer must reject the score. A scorer that accepts it fails the AC-13 test.

### AC-14: Refuse product records without a qualified receipt (M14, existing corpus reader)
- **Given:** No real Host-origin+OS collector is qualified yet.
- **When:** The reader validates nonempty product-panel committed records.
- **Then:** It returns typed `ProductRecordsNeedReceipt`, also for a syntactically valid test-local ProductReceipt.
- **Negative control:**
  - **Single fault:** Replace the refusal with a naked JSON acceptance branch.
  - **At-risk precondition:** The committed records and the test-local ProductReceipt are syntactically valid.
  - **Expected RED:** The AC-14 test turns RED.

### AC-15: Keep install unknown without a real installation (M15, KEL-141)
- **Given:** No actual built distribution and real OS installation/image is verified.
- **When:** The `install` cell is scored.
- **Then:** `install` remains `unknown`.
- **Negative control:**
  - **Single fault:** Substitute `keld dev` or a compiled staged Host for the installation.
  - **At-risk precondition:** The staged Host launches successfully.
  - **Expected RED:** A score that PASSes the staged Host fails the AC-15 test.

### AC-16: Make no unauthorized product claim (M16, GH-589)
- **Given:** The GH-500 change.
- **When:** It lands.
- **Then:** #500 does **not** add IDs to `DOCUMENTED_COMMITTED_PRODUCT_CORPORA` or print percentages. Later #589 X02-T6 adds an independently reviewed code+docs+manifest+receipt/attempt gate.
- **Negative control:**
  - **Single fault:** Admit a product by whitelist only, by docs only, or without a named reviewer.
  - **At-risk precondition:** FACT: `DOCUMENTED_COMMITTED_PRODUCT_CORPORA` is empty at the Pin (`crates/keld-compat/src/evidence/scoring.rs:177`).
  - **Expected RED:** The X02-T6 gate rejects the admission. A gate that accepts it fails its test.

### AC-17: Claim only the real Mac Legacy profile (M17, GH-588)
- **Given:** A real Mac run under explicit Legacy.
- **When:** The report states platform and profile.
- **Then:** It uses `legacy_sandbox_off` from the existing owned mapping and a genuine effective-state receipt. It claims no Strict or Windows/Linux success. It infers no same-user hostile attestation.
- **Negative control:**
  - **Single fault:** Self-label the run Strict, or label an unverified run Legacy.
  - **At-risk precondition:** The receipt is otherwise valid.
  - **Expected RED:** A report that accepts the label fails the AC-17 test.

### AC-18: Reuse the existing source owners (M18, GH-500)
- **Given:** The GH-500 implementation.
- **When:** A static owner census runs.
- **Then:** It finds one GH-566 manifest parser/registry, one KEL-74 scorer, one GH-587 receipt consumer, the same pin table and the GH-588 Host-generation authority.
- **Negative control:**
  - **Single fault:** Add a duplicate parser, an independent label map, a new wire auth frame or a migrated app special case under the framework-generic scorer.
  - **At-risk precondition:** The duplicate compiles and its own tests pass.
  - **Expected RED:** The census rejects it. A census that accepts it fails the AC-18 test.

## 4. Design

### D-1: Atomic ownership, reuse and boundaries

| Atom (one owner) | Inputs -> output | First falsifier and relation |
|---|---|---|
| Complete source / #499 | Approved immutable app-id→desktop+webapp+lock/patch closure -> reproducibly prepared files | Alter upstream gitlink or hidden extra hunk; do not mint runtime authority |
| Static manifest / GH-566 + #500 | Code-owned registered product IDs, v1 parser, exact committed bytes -> 3 physical validated `Corpus` objects | Mixed kind, duplicate key, phantom target or altered byte refused; source digest distinct |
| Red/unknown citation / GH-532 | Electron 44.4.5 immutable documentation and actual conformance -> cited expected verdict | Forged/app-only citation or unjustified `fail` rejected; exact normative behavior separate from app workflow |
| Actual Host/GUI / GH-588 and GH-541/#552/#542 | Verified profile + active role/WebView/document and independent OS effect -> authenticated product-cell receipt | Child spoof, stale role/page or late G1 operation refuses; parser cannot invent this |
| Scoreboard / KEL-74 and GH-589 | Qualified physically kind-compatible records + denominator + attempts + reviewed registration -> honest per-partition score | Partial/cherry-picked/uncommitted score withheld; no global cross-kind percentage |
| Distribution / KEL-141 | Built package + installed image identity -> install | Development-staged artifact remains UNKNOWN |

This is **no runtime, public API, permission, ownership, IPC or process boundary change**. Reuse is
mandatory. Add no new OperationKind, `app_run` enum, inline manifest parser, SHA helper, profile map
or scorer. FACT: the v1 static `ManifestV1` accepts only
`schema,corpus_id,scope,panel,kind,artifact_digest,engine,doc_snapshots,upstream,cells`
(`crates/keld-compat/tests/support/corpus_manifest.rs:374`). The approved GH-587 receipt/collector
separately verifies draw.io-specific source closure, patch, runtime and attempt provenance. Do not
smuggle them into a closed v1 manifest.

### D-2: Proposed files and physical manifest/denominator contract

After separate approval and registration of real target tests, use **one**
`crates/keld-compat/fixtures/<physical-corpus-id>/` directory for each of:

| Logical first-proof family partition | Exact kind | Cell identities (proposed app-id `drawio-desktop`) | Initial disposition |
|---|---|---|---|
| `electron-apps-v0-install` | `install` | `drawio-desktop.install` | `unknown` until KEL-141 |
| `electron-apps-v0-activation` | `activation` | `drawio-desktop.activate` | `unknown` without real native acceptance |
| `electron-apps-v0-primary-workflow` | `primary_workflow` | `drawio-desktop.open`, `drawio-desktop.edit`, `drawio-desktop.save`, `drawio-desktop.close-unsaved-prompt` | `unknown` until applicable citation/test and real OS evidence |

Each directory holds these files:

- a committed `corpus.json`;
- a matching `denominator.json` (`keld.compat.denominator/v1`);
- only qualified evidence records in the existing owner-approved evidence layout.

The physical corpus manifests use:

- `panel:product` and one listed `kind`;
- `artifact_digest:manifest_bytes` and `engine:{macos:wkwebview}`;
- Electron 44.4.5 normative `upstream`;
- only actually cited version-pinned shared `doc_snapshots` pages.

Each denominator carries the exact full `CellKey` set and the SHA-256 of *those actual committed
manifest bytes*. Altered whitespace counts as an altered corpus digest. Do not store the app source
revision as the corpus digest.

FACT: the only existing `REGISTRY` in `tests/support/corpus_manifest.rs` initially lists
`LIFECYCLE_V0` and `WINDOW_V1` (**both showcase**) (`corpus_manifest.rs:294`). Keep those identities
unchanged. GH-500's later PR may add exactly three registrations **only after** these exist: mapped
target source/tests, physical manifests/denominators and independent acceptance controls. Registry
rows bind each exact `corpus_id`, `fixture_dir`, `Shape::V1` and `platforms:[Macos]`. They also bind
the actual paths with `Runner::Libtest` or `Runner::Bun`. A multi-operation real Mac runner may feed
three partitions.
**Each corpus registration/mapped case and score is still kind-homogeneous.**
Do not create fake extra test targets to satisfy the registration check.

### D-3: Exact citation / red-upgrade policy

The GH-532/GH-566 parser currently permits `doc_citation` **only** into the pinned Electron
`docs/*.md` source. It requires a literal quote, SHA-256, a shared checked-out snapshot and the
exact `oracle_id` version prefix. It cannot accept the draw.io upstream `src/main/electron.js` as a
`doc_citation`. That source informs the separate product-behavior oracle. Hence a real app-specific
open/edit/save effect **does not automatically admit** an Electron-normative `pass`/`fail` cell.

The existing grammar may not cite the actual normative behavior. In that case, obtain a **reviewed
GH-532/GH-566 owner amendment** before converting an app-only cell from `unknown` (B-1). Until then
retain `expected_verdict:unknown` and no fabricated record. A source-pinned application receipt is
supporting independent behavioral evidence. It is not a counterfeit Electron documentation quote.
GH-500 does not invent a new citation key, parser branch or version/pin exception.

A proposed red-until-implemented `fail` cell must first have all of these:

- a real mapped conformance test that is RED for the cited normative behavior;
- an authentic pin snapshot;
- exactly one canonical `GH-n` or `KEL-n` implementing ticket (e.g. #446/#449/#466/#478 where applicable).

Keep those negative-test source locations and no-skips. Implementation may genuinely become green
and product observations may qualify. Then the consuming issue updates that exact cell's
`expected_verdict` and records in the
*same reviewed change*.
Do not silently bulk-flip the denominator to make CI green. A genuine failed expected-pass test
remains RED until its evidence/manifest is reviewed.

### D-4: Execution and submission boundaries

#500 may compile the **real Mac product fixture/test harness** in its own approved implementation
worktree. It may connect each registered test to its physical manifest. However, the actual app
workflow evidence and final claim belong to #589.
#589 consumes the approved #587 receipt collector.
#500 must not disable `ProductRecordsNeedReceipt` or write a synthetic `origin:host` receipt.
#500 must not bypass channel permission or promote a screenshot/log to Host proof.

Test fixture input rules:

- Use source-pinned valid draw.io XML with unique per-attempt shape content.
- Use a distinct wrong-document negative control.
- Independently read back target bytes, and reopen to verify persistence.
- A large case is valid only after measuring the **encoded wire size**. Do not extrapolate from an on-disk file size.
- The actual Mac dirty-close prompt must exercise Save/Cancel/Discard and failed/cancelled saves.
- Retain all attempt records, G1/G2 and navigation/document attribution, zero `will-attach-webview` events and both webRequest startup registrations (GH-589). Do not keep only a selected later green retry.

The app is a **cooperating Legacy** test subject. Uncontained Bun and macOS same-user writable files
alone cannot authenticate against an actively malicious same-UID adversary. The independent
collector/Host in-process+OS control makes only the approved bounded behavioral claim. All
unqualified OS/profile/source/run combinations remain `unknown`.

## 5. Boundaries

**This GH-500 spec-only PR may edit:** `docs/specs/gh500-drawio-product-corpus-partitions.md`,
plus mechanically generated `llms.txt`/`llms-full.txt` if applicable.

- Must not touch: production, current corpus fixtures, `tests/support`, KEL-74 scorer/registry, GH-587 spec, source lockfiles, Host/Core/Guard, IPC, other worktrees or CI workflows.

**After exact-content human approval, separate implementation PR:**

- Implement in: bounded changes under `crates/keld-compat/fixtures/electron-apps-v0-{install,activation,primary-workflow}/`, the existing `tests/support/corpus_manifest.rs` registry and the relevant `tests/corpus_registry/` with executable mapped tests.
- This is a **proposed scope**. It does not authorize overlap with GH-587's `tests/support/corpus_runs.rs` receipt owner or the GH-589 scoring/publish owner.
- T-4 (real macOS Host/product acceptance) remains separately gated.
- Do not update the `src/evidence/scoring.rs` product whitelist or `docs/engineering/compat-scoreboard.md` under GH-500. GH-589's named-reviewer X02-T6 admission owns those after qualified evidence.

## 6. Tasks

Ordered. Each task is one reviewable PR. The original label is in brackets.

### T-1: Publish and approve this specification (T0)
- **Blocked by:** none

Publish this GH-500 *specification* in a managed worktree as OPEN/DRAFT/DO NOT MERGE. Review the
exact v1 schema/pins/closed citation grammar. Run the relevant doc gates and an independent source
review. Obtain exact-content human approval before implementation.

### T-2: Add failing-first registered case mappings (T1)
- **Blocked by:** T-1

Add failing-first actual registered test/case mappings and negative controls for the three physical
partitions. Preserve the GH-532/GH-566 v1 test support and the exact pin. Add no no-op/mocked
product success. Resolve any app-only citation contract gap under its existing owner (B-1) before
claiming a cited `pass` or `fail`. Runs (INFERRED from the §7 owners) AC-1 to AC-5, AC-8 to AC-10
and AC-18.

### T-3: Commit the three manifests, denominators and registrations (T2)
- **Blocked by:** T-2

Commit the exact three distinct product manifests/denominators, digest checks and the macOS platform
declaration. Register them with the existing GH-566 `REGISTRY`. Install and other cells remain
honestly `unknown` where execution or normative citation is missing. Add no product
registry/percentage. Runs (INFERRED from the §7 owners) AC-1 to AC-5, AC-10, AC-15 and AC-16.

### T-4: Run the native Mac fixture with real effects (T3)
- **Blocked by:** T-3, B-2, B-3, B-4, B-5

Reuse the GH-499 approved source/config/patch. Integrate the active #588 Host and #541/#552/#542
navigation receipt producers when available. Run the native Mac fixture with real application
effects and a complete attempt census. Preserve `ProductRecordsNeedReceipt` until a fully
authenticated producer and consumer are qualified. Runs (INFERRED from the §7 owners) AC-6, AC-7,
AC-11 to AC-14 and AC-17.

### T-5: Final native product scoring under GH-589 (T4)
- **Blocked by:** T-4, B-6

GH-589 (separate owner) performs final native product scoring, named reviewer code/docs registration
and any claim. The KEL-141 installer (B-7) and Windows/Linux/Strict lanes remain future independent
acceptance tasks.

## 7. Test plan & evidence

| AC | Test owner and independent negative control |
|---|---|
| AC-1–AC-3 | Existing `Corpus::load`/v1 registry parser + new three case mappings; mixed kind, duplicate/missing cell, fake test path/name and physical ID alias RED |
| AC-4–AC-5 | Existing GH-532/GH-566 pinned manifest/denominator validators; single manifest byte flip, wrong pin, wrong engine, undeclared Windows lane RED |
| AC-6–AC-7 | #499 prepared source/effective runtime identity fixture; change webapp gitlink, lock, allowed source hunk or actual executable version while keeping record self-consistent => admission RED |
| AC-8–AC-9 | Existing GH-532 citation/expected verdict cases; uncited app-only `fail`/`pass`, wrong quote/pinned source or `source_receipt` field RED |
| AC-10 | GH-566 registered targets/runner; fictitious test name, uncompiled case, invariant-free stub or wrong target path RED |
| AC-11 | GH-589 real Mac app/file/UI; open dialog but no loaded content, input without model mutation, save success without changed disk bytes, fake prompt RED |
| AC-12–AC-14 | #588 Host-origin and GH-587 test/collector; forged stdout, dead G1, mismatched G2 effective state, stale navigation, ambiguous delayed effect, missing failed attempt and committed product record without trusted receipt RED |
| AC-15–AC-16 | KEL-141 install and GH-589 product admission; dev stage claimed as installed, whitelist-only product registration and wrong cross-kind percentage RED |
| AC-17–AC-18 | GH-588 profile authority and static owner census; mislabeled Legacy as Strict, platform reuse, second parser/scorer/authority mapping or new receipt IPC frame RED |

The parser/harness test may execute under CI without a real draw.io result. It cannot manufacture
the real Mac OS witness. Each fault control must actually turn the named test RED before GREEN
restoration. Test rules:

- No wall-clock sleeps as proof.
- No unbounded resource lifetime.
- No red-test deletion.
- No mock-only native acceptance.
- No return of `Result::Ok` without an independently observed file/UI/state effect.
- Preserve `ProductRecordsNeedReceipt` until the authenticated producer and collector are verified.

No `E-n` exists yet. No product measurement has run.

## 8. Review gates triggered

- Public API: **later** code registration/product corpus admission consumes existing KEL-74. Independent GH-532/GH-566/KEL-74 review is required. This spec edits no public API.
- Permission model: **later** Host/profile/renderer evidence consumes #588/#541. Independent security review is needed for real product acceptance. This spec grants no authority.
- Wire protocol: none. Never invent a receipt IPC event.
- Unsafe: none.
- Dependency addition: none.
- The later GH-589 product registration needs a named independent reviewer and exact-head approval. A general spec/source GO does not satisfy it.
- Explicit human approval of *this spec* is required before its T-2/T-3 implementation.
- Keep DRAFT/DO NOT MERGE even when CI passes.

## 9. Perf impact

None from this documentation-only specification. No new runtime per-frame observer or local hot-path
serialization is authorized. Real Mac corpus overhead/performance, if later measured, must name
workload/clock/artifact and preserve semantic parity. No speed claim follows from the parser or Rust
host architecture.

## 10. Open questions, blockers & unknowns

The blockers below are external acceptance blockers with owners, not unbounded questions. If a
prerequisite has no implemented source/evidence, leave that cell `unknown` and the task blocked. Do
not invent a product PASS or silently waive the criterion.

### Q-1: Human spec gate (resolved)

The exact GH-500 *physical corpus implementation* plan was approved for implementation on
2026-10-24, at the source bytes and receipt cited in the header. This is not merge, public scoring,
product-result, native OS or installer approval. The already-approved GH-587 three-kind design and
GH-589 scoring specification are consumed unchanged. No new choice of single mixed-kind manifest is
reopened.

### B-1: Citation of app-only workflows
- **Status:** open
- **Owner:** GH-532/GH-566 spec owner
- **Impact:** App-only Open/Edit/Save cells stay `unknown`. No cited `pass` or `fail` is possible beyond Electron-only `doc_citation` (D-3, AC-8, AC-9).
- **Check:** A reviewed GH-532/GH-566 amendment approves a means of citing app-only Open/Edit/Save.

### B-2: Current Host profile and reader receipt
- **Status:** open
- **Owner:** #588 owner
- **Impact:** No genuine current G1/G2 Host profile/reader receipt exists. AC-12, AC-14 and AC-17 cannot pass. T-4 stays blocked.
- **Check:** #588 produces a genuine current G1/G2 Host profile/reader receipt.

### B-3: GUI document generation
- **Status:** open
- **Owner:** #541/#552/#542 owners
- **Impact:** No GUI document generation proof exists. AC-12 cannot pass. T-4 stays blocked.
- **Check:** #541/#552/#542 deliver GUI document generation identity.

### B-4: Facade boot
- **Status:** open
- **Owner:** #446/#449 owners
- **Impact:** Without real #446→#449 facade boot, T-4 stays blocked and its cells stay `unknown`.
- **Check:** Real #446→#449 facade boot runs.

### B-5: Migration and one-edit patch
- **Status:** open
- **Owner:** #499 owner
- **Impact:** Without the #499 reviewed migration/one-edit patch, AC-6 and AC-7 cannot pass. T-4 stays blocked.
- **Check:** #499 lands the reviewed migration and one-edit patch.

### B-6: Native Mac workflow evidence
- **Status:** open
- **Owner:** #589 owner
- **Impact:** Without actual native Mac workflow and all-attempt evidence under #589, AC-11 and AC-13 cannot pass. T-5 stays blocked.
- **Check:** #589 records actual native Mac workflow and all-attempt evidence.

### B-7: Installer
- **Status:** open
- **Owner:** KEL-141 owner
- **Impact:** The `install` cell stays `unknown` (AC-15).
- **Check:** KEL-141 verifies an actual built distribution and real OS installation/image.

### U-1: The draw.io product result

The actual product result remains **UNKNOWN** when no real and admissible KELD observation exists.
T-4 and T-5 decide it, after B-1 to B-7 close.
