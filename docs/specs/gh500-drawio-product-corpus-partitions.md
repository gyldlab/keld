# Spec: draw.io first-proof product corpus physical partitions (GH-500)

- Status: draft
Historical human approval: [GH #500 exact-source implementation approval](https://github.com/gyldlab/keld/issues/500#issuecomment-6383291604), for design commit `284498123e80161042fdf362a62b57f7305fec5b`, original SHA-256 `eb9f2e3fdfcf5d197d09111a2468588d802b446545b06969748436c965ff4ff4`. Approval of the current revision is pending.
- Tracker: GH-500
- Owner: @0monish
- Updated: 2027-01-02
- Pin: f7b67f4850193e5e1ef453104e2d2fe41eef4b6c
Disposition: OPEN / DRAFT. Merging this file records the draft and approves no code. The original technical approval is source-pinned. No product runtime, executable receipt, scored draw.io result or committed product registry entry is authorized by this proposal.
Basis: `origin/main` at the Pin. GH-587's approved contract is the design authority. Its spec is on main as a draft in `docs/specs/gh587-electron-apps-v0-corpus-cells/` (#1146). [GH-500 handoff](https://github.com/gyldlab/keld/issues/500#issuecomment-6381951609).

## 1. Goal & non-goals

Define the **physical corpus registration, fixture and runner contract** for the first macOS
draw.io product proof under KELD. Keep the exact, already approved GH-587 logical
`electron-apps-v0` family, but split it into three **kind-homogeneous** `keld.compat.corpus/v1`
manifests, each with an independent committed-byte denominator and operation cells. Preserve the
one existing GH-532/GH-566 manifest reader, KEL-74 scorer, approved GH-589 acceptance
specification, and strict interpretation of observed versus merely expected outcomes.

Non-goals:
- This documentation change is **not** a product execution, a new v1 `app_run` operation, a new source-citation grammar, an authenticated Host-origin receipt format, an additional scorer/denominator owner, or a product-ID registration.
- Do not add product `pass`, `fail`, a completion percentage, a bundled app, or an installed-app claim based on source analysis, mocks, a placeholder page, a C15 test-local receipt or a successful Bun/Host broker request.
- Do not change GH-587's approved three-partition contract, GH-588/KEL-78 profile enforcement, #446/#449 Ready/window, #541/#552/#542 navigation-generation/channel security, #499 migration output, or the existing KEL-237 lifecycle corpus.
- No Windows/Linux/Strict lane extrapolation from macOS Legacy; no assumption that uncontained same-user Legacy evidence is tamper-proof against a hostile app.

## 2. Spec refs

- `docs/architecture/04-electron-compat.md` §§4,6, §6 on main says corpus CI is planned and `keld dev --headless --smoke` is not a live CLI contract.
- `docs/specs/kel74-compat-evidence-schema.md`, `crates/keld-compat/src/evidence.rs`, `src/evidence/scoring.rs`: closed `OperationKind` (`install`, `activation`, `primary_workflow`, `full_feature`), profile and output honesty.
- `docs/specs/gh532-first-proof-evidence-rules.md` and `docs/specs/gh566-corpus-manifest-owner.md`: accepted Electron 44.4.5 normative reference, `expected_verdict` + implementing ticket, exact committed manifest SHA-256, version-pinned doc snapshots, single parser/test ownership, red/fail/unknown admission and code-owned registration.
- **Approved GH-587** #1146 `docs/specs/gh587-electron-apps-v0-corpus-cells.md:1@11b5420b2db43b9813fb46bc6fb91b6279158557`, exact source approval
  [GH #587](https://github.com/gyldlab/keld/issues/587#issuecomment-6376877459): C01–C24, three partitions, actual Host and WebView generation, app source/patch, attempt
  census and bounded cooperative-app provenance. Main refuses a repeated product receipt cell
  (`crates/keld-compat/tests/support/corpus_runs.rs:168`, from #1147).
  `validate_committed_runs` still fails closed with `ProductRecordsNeedReceipt` (`crates/keld-compat/tests/support/corpus_runs.rs:362`).
- Approved GH-589 scoring-design decision [#589](https://github.com/gyldlab/keld/issues/589#issuecomment-6382252527):
  #1157 `docs/specs/gh589-drawio-first-proof-scoring.md:1@2f07af88887be4a4a1100a2773db4ac3704aa951`.
  PR #1157 is closed and not merged. #589 keeps its [scoring-run rules](https://github.com/gyldlab/keld/issues/589#issuecomment-8257025296).
  The Mac application workflow and immutable evidence are distinct later stages. #499 owns the migrated app, configuration and patch.
  #588 owns actual Host effective-state witnesses. #541/#552/#542 own document generation.
  KEL-141 owns real installation.
- Current implementation seams: `crates/keld-compat/tests/support/corpus_manifest.rs:406` `REGISTRY`,
  `crates/keld-compat/tests/support/corpus_manifest.rs:132` `V1_SCHEMA`, `crates/keld-compat/tests/support/corpus_manifest.rs:100` `ADMITTED_PINS`,
  `crates/keld-compat/tests/support/corpus_manifest.rs:788` `Corpus::load`, `crates/keld-compat/tests/support/corpus_admission.rs:194` execution admission,
  existing `tests/corpus_registry` suites;
  `crates/keld-compat/fixtures/window-corpus/{corpus.json,denominator.json}` demonstrates the v1
  JSON structure but is a **showcase**, not the draw.io product corpus.
- FACT: `README.md:28` reports a trial-packed draw.io that opens, edits, saves and reopens on one Mac. That is not a corpus record.
- FACT: Open PRs [#1168](https://github.com/gyldlab/keld/pull/1168) and [#1399](https://github.com/gyldlab/keld/pull/1399) hold shape tests for these partitions. The tests are not on main and do not meet T-1.
- Pinned two-source closure: `jgraph/drawio-desktop@2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e`
  contains the actual `drawio` gitlink to
  `jgraph/drawio@24b76c2cbd55d88e354042e8d329a2e4708972bc`; both version 31.7.0. Upstream
  `package-lock.json` resolves **Electron 44.5.1**, whereas the approved normative KELD oracle
  remains **44.4.5** at `694f45852a0f1726cd23bfd379854de489cccb65`. Never conflate the observed
  dependency version with the normative comparison pin.

## 3. Acceptance criteria

The historical approved M01–M18 oracles map one-to-one to AC-1 through AC-18.
The original owner and required observable remain explicit below.

### AC-1: M01 Single-kind schema (GH-566)

- **Given:** Three proposed physical corpus manifests are presented.
- **When:** GH-566 validates each manifest. The GH-500 T-1 test checks operation membership against §4.2.
- **Then:** The three physical `keld.compat.corpus/v1` manifests have one top-level `kind` each.
  The v1 schema rejects per-cell `kind` overrides. The T-1 test requires exactly the operation IDs listed for each corpus.
- **Negative control:**
  - **Single fault:** Place an activation cell in the install manifest.
  - **At-risk precondition:** The fixture passes the existing schema, denominator and mapped-target checks.
  - **Expected RED:** The GH-500 T-1 membership test rejects the misplaced cell. All three correctly grouped fixtures still pass.

### AC-2: M02 Fixed identity (GH-500)

- **Given:** The logical `electron-apps-v0` family is represented by three physical IDs.
- **When:** The registry checks each physical ID and its product ownership.
- **Then:** Logical report grouping `electron-apps-v0` is a label only. No code groups or aggregates it. Physical IDs are exactly `electron-apps-v0-install`, `electron-apps-v0-activation`, `electron-apps-v0-primary-workflow`. an alias or unregistered product id cannot substitute
- **Negative control:**
  - **Single fault:** Replace one physical corpus ID with an unregistered alias.
  - **At-risk precondition:** The owning GH-500 admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** The alias must fail exact ID/registry matching; the three approved physical IDs still pass.

### AC-3: M03 Six cells (GH-500)

- **Given:** The six approved draw.io operation cells are proposed for physical registration.
- **When:** The parser validates each operation/oracle key and mapped test target.
- **Then:** Install has one cell, activation one, workflow four (`open`, `edit`, `save`, `close-unsaved-prompt`). Each names a target, case and negative control.
  The parser rejects a duplicate full `CellKey`. It accepts an omitted or extra cell when the denominator agrees. The T-1 membership test rejects both.
- **Negative control:**
  - **Single fault:** Duplicate the full operation/oracle CellKey for one workflow cell.
  - **At-risk precondition:** The owning GH-500 admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** The duplicate CellKey must fail uniqueness checks while each original unique cell still passes.

### AC-4: M04 Canonical bytes (GH-532)

- **Given:** A proposed `corpus.json` and matching denominator are committed.
- **When:** The existing checksum owner compares actual committed manifest bytes.
- **Then:** Use `artifact_digest: manifest_bytes`. The denominator's `corpus_sha256` must equal the SHA-256 of the exact committed `corpus.json` bytes. Reject a changed byte or a substituted Host, Bun or app-source digest.
- **Negative control:**
  - **Single fault:** Append one ASCII space after the closing `}` of `corpus.json` without updating the denominator. The JSON must still parse to the same value.
  - **At-risk precondition:** The owning GH-532 admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** The changed manifest byte must fail checksum comparison; the original committed byte set still passes.

### AC-5: M05 Pin and engine (GH-566)

- **Given:** The proposed manifests identify Electron, engine and platform pins.
- **When:** GH-566 validates them, and the GH-500 T-1 test checks the exact `engine` map.
- **Then:** Three physical manifests carry Electron v44.4.5 peeled commit, `engine.macos=wkwebview`, cell `platforms:[macos]`.
  The parser rejects a wrong pin, oracle prefix or unregistered cell platform. It accepts any single engine token
  (`crates/keld-compat/tests/support/corpus_manifest.rs:1059`). The T-1 test requires `engine` to equal `{"macos":"wkwebview"}`.
- **Negative control:**
  - **Single fault:** Substitute a non-WKWebView engine for `macos`.
  - **At-risk precondition:** The fixture passes the GH-566 parser, which accepts the substituted token.
  - **Expected RED:** The GH-500 T-1 engine assertion fails; the declared WKWebView/Mac case still passes.

### AC-6: M06 Real source closure (#499 consumer)

- **Given:** The app preparation record pins desktop and embedded webapp sources.
- **When:** The GH-499 source owner verifies source closure and reviewed patch census.
- **Then:** App source receipt/code registration proves desktop commit, actual matching webapp gitlink, original locked dependency tree, prepared application SHA and optional **one** reviewed behavioral patch/path/hunk census. missing webapp pin, self-consistent wrong source pair or second undeclared hunk rejects
- **Negative control:**
  - **Single fault:** Change the embedded webapp gitlink while leaving the approved source closure unchanged.
  - **At-risk precondition:** The owning #499 consumer admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** The altered webapp pin must fail source-closure validation; the approved desktop/gitlink pair still passes.

### AC-7: M07 Version separation (#499/#589)

- **Given:** Actual runtime and normative Electron reference identities are available.
- **When:** The evidence reader records each separately before admitting a result.
- **Then:** Report actual Host/KELD/Bun/WKWebView image/version/OS identities and actual installed Electron reference separately from the 44.4.5 normative documentation. claiming 44.4.5 for a measured 44.5.1 executable refuses
- **Negative control:**
  - **Single fault:** Mislabel an observed Electron 44.5.1 executable as the normative 44.4.5 reference.
  - **At-risk precondition:** The owning #499/#589 admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** The wrong Electron version claim must fail evidence admission; separate actual and normative version fields still pass.

### AC-8: M08 Unknown vs genuinely red (GH-532)

- **Given:** A proposed app-only cell has no admitted normative oracle or real execution.
- **When:** GH-532 evaluates its expected verdict and any mapped conformance source.
- **Then:** An uncited, unexecuted/app-only cell has `expected_verdict: unknown` and no success/failure record. `fail` is admitted only with a mapped test that passes execution admission, applicable byte-checked normative Electron documentation and exactly one `implementing_ticket` or `intentional_divergence`. replacing uncertainty with fabricated fail/pass rejects
- **Negative control:**
  - **Single fault:** Change one uncited, unexecuted app-only cell from unknown to `fail`.
  - **At-risk precondition:** The owning GH-532 admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** The uncited fabricated fail must be refused; the original unknown cell remains admissible.

### AC-9: M09 Citation exactness (GH-532)

- **Given:** A cell proposes normative Electron `pass` or `fail`.
- **When:** GH-532 checks permitted doc citations and the shared source snapshot.
- **Then:** Every normative `pass`/`fail` uses already permitted immutable Electron docs `doc_citation` and byte-checked shared snapshot. citing arbitrary app JavaScript or inventing `source_receipt` field fails the closed parser
- **Negative control:**
  - **Single fault:** Use app JavaScript as a normative Electron `doc_citation`.
  - **At-risk precondition:** The owning GH-532 admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** The closed parser must refuse app JavaScript as an Electron doc citation; a valid pinned Electron citation still passes.

### AC-10: M10 Executable registered case (GH-566)

- **Given:** A physical manifest names a runner target and test case.
- **When:** GH-566 execution admission runs each registered target.
- **Then:** Every manifested `test_path` and `test_name` resolves to an actual compiled or Bun test selected by existing `Runner`/registered target. A fictitious case or a path not in the registry fails.
  Code cannot detect a stub with no independent assertion, so review must reject it.
- **Negative control:**
  - **Single fault:** Register a fictitious `test_name` as an executable case.
  - **At-risk precondition:** The owning GH-566 admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** The registered runner must fail to resolve the fictitious case; a real compiled/Bun test target still passes.

### AC-11: M11 Real product observations (GH-589)

- **Given:** A real Mac draw.io product case is presented for scoring.
- **When:** GH-589 evaluates actual application, UI and filesystem effects.
- **Then:** Real pinned macOS launch/Open/Edit/Save/dirty-close outcomes are backed by actual app page/model, OS file effect and prompt/window evidence. a placeholder renderer, console `save`, or test-owned imitation dialog cannot pass
- **Negative control:**
  - **Single fault:** Use a placeholder renderer to claim a successful real document save.
  - **At-risk precondition:** The owning GH-589 admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** A placeholder-only save must fail the independently observed real Mac file/model/UI oracle; a genuine effect can pass.

### AC-12: M12 Trusted current-generation proof (GH-587/#588)

- **Given:** A product run requests admission using Host and WebView evidence.
- **When:** GH-587 and GH-588 verify current policy, role and document authority.
- **Then:** Product run receipt binds frozen verified policy, genuine effective state, RolePrincipal/current/reader-installed Host generation and active WebView/navigation/document identity at action time. stale G1, forged G2, missing producer, foreign page and app-printed receipt refuse
- **Negative control:**
  - **Single fault:** Reuse a stale G1 Host generation for a current G2 document action.
  - **At-risk precondition:** The owning GH-587/#588 admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** The G1 witness must fail current-generation admission; a verified active G2 Host/document witness still passes.

### AC-13: M13 Causal attempts (GH-589)

- **Given:** Multiple attempts and asynchronous effects exist for one run.
- **When:** GH-589 retains and orders the complete attempt/effect history.
- **Then:** Every physical run retains stable attempt and full initial/failure/unknown/retry census, unique request-generation initiation and independently observed effect completion. remove an earlier failed attempt or attribute delayed G1 write to G2 => reject score
- **Negative control:**
  - **Single fault:** Remove one earlier failed attempt from the complete score input.
  - **At-risk precondition:** The owning GH-589 admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** The missing failed attempt must fail complete-attempt scoring; retaining the original attempt history still passes.

### AC-14: M14 No receipt bypass (existing corpus reader)

- **Given:** A product record contains only test-local or unqualified receipt data.
- **When:** The existing corpus reader validates committed product records.
- **Then:** Until real Host-origin+OS collector is qualified, nonempty product-panel committed records still return typed `ProductRecordsNeedReceipt`, regardless of a syntactically valid test-local ProductReceipt. replacing refusal with a naked JSON acceptance branch turns test RED
- **Negative control:**
  - **Single fault:** Accept a syntactically valid test-local receipt without a qualified Host collector.
  - **At-risk precondition:** The owning existing corpus reader admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** Removing the receipt refusal must turn the negative test RED: the unqualified test-local record is otherwise refused with `ProductRecordsNeedReceipt`.

### AC-15: M15 No install fiction (KEL-141)

- **Given:** A proposed install observation comes from a development-staged Host.
- **When:** KEL-141 checks OS distribution and installed image evidence.
- **Then:** `install` remains `unknown` until actual built distribution and real OS installation/image verified. substituting `keld dev` or a compiled staged Host must not PASS
- **Negative control:**
  - **Single fault:** Use a staged `keld dev` artifact as evidence of OS installation.
  - **At-risk precondition:** The owning KEL-141 admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** An uninstalled dev stage must fail install admission; a verified OS-installed image can pass.

### AC-16: M16 No unauthorized product claim (GH-589)

- **Given:** A product ID or percentage is proposed for the public registry.
- **When:** GH-589 reviews actual named-product admission and registered evidence.
- **Then:** #500 does **not** add IDs to `DOCUMENTED_COMMITTED_PRODUCT_CORPORA` or print percentages. later #589 X02-T6 adds independently reviewed code+docs+manifest+receipt/attempt gate and rejects whitelist-only, docs-only or missing named-reviewer admission
- **Negative control:**
  - **Single fault:** Publish a product score using a whitelist-only product registration.
  - **At-risk precondition:** The owning GH-589 admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** The test must fail when whitelist-only registration publishes a score; only fully reviewed code/docs/manifest/receipts can publish.

### AC-17: M17 Platform/profile truth (GH-588)

- **Given:** The proposed run declares a platform and profile.
- **When:** GH-588 validates true Host effective-state and the Legacy scope.
- **Then:** Real Mac explicit Legacy only, `legacy_sandbox_off` from existing owned mapping and genuine effective-state receipt. no Strict or Windows/Linux success and no same-user hostile attestation inference. self-labelled Strict/unverified-as-Legacy rejects
- **Negative control:**
  - **Single fault:** Mark an unverified profile as Strict with real Mac Legacy evidence.
  - **At-risk precondition:** The owning GH-588 admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** The inaccurate Strict label must fail effective-profile admission; genuine admitted Mac Legacy evidence still passes.

### AC-18: M18 Source-owner reuse (GH-500)

- **Given:** A draw.io integration proposes custom corpus handling.
- **When:** The owning reviewers verify single parser, scorer and receipt authorities.
- **Then:** One GH-566 manifest parser/registry, one KEL-74 scorer, one GH-587 receipt consumer, same pin table and GH-588 Host-generation authority.
  The owner census (`crates/keld-compat/tests/support/corpus_census.rs:182`) rejects a second manifest parser struct in keld-compat tests.
  Review rejects an independent label map, a new wire auth frame or an app special case in the generic scorer.
- **Negative control:**
  - **Single fault:** Add a second `Deserialize` manifest struct for draw.io in keld-compat test sources.
  - **At-risk precondition:** The owning GH-500 admission or scoring gate is exercised on the proposed corpus.
  - **Expected RED:** The duplicate parser must fail the source-owner census; the single existing registry/parser/scorer path still passes.

An `expected_verdict` is not a predicted result. It is the exact state admitted by existing
citation/test machinery. A test can PASS because it correctly asserts a pending implementation's
fail; that is **not** a draw.io product PASS. The actual product result remains **UNKNOWN** when
no real and admissible KELD observation exists. Existing issue #500's older wording assumed
`expected_verdict:fail` for every noninstall cell before execution. That assumption is **not
automatically valid** for app-specific uncited workflows under GH-532/566; reconcile the actual
native citation/mapped-test evidence instead of fabricating a citation or weakening the schema.

## 4. Design

### 4.1 Atomic ownership, reuse and boundaries

| Atom (one owner) | Inputs -> output | First falsifier and relation |
|---|---|---|
| Complete source / #499 | Approved immutable app-id→desktop+webapp+lock/patch closure -> reproducibly prepared files | Alter upstream gitlink or hidden extra hunk; do not mint runtime authority |
| Static manifest / GH-566 + #500 | Code-owned registered product IDs, v1 parser, exact committed bytes -> 3 physical validated `Corpus` objects | GH-566 rejects schema errors, duplicate keys, phantom targets and altered bytes. GH-500 T-1 rejects misplaced, missing or extra operations and a wrong engine. The source digest stays distinct. |
| Red/unknown citation / GH-532 | Electron 44.4.5 immutable documentation and actual conformance -> cited expected verdict | Forged/app-only citation or unjustified `fail` rejected; exact normative behavior separate from app workflow |
| Actual Host/GUI / GH-588 and GH-541/#552/#542 | Verified profile + active role/WebView/document and independent OS effect -> authenticated product-cell receipt | Child spoof, stale role/page or late G1 operation refuses; parser cannot invent this |
| Scoreboard / KEL-74 and GH-589 | Qualified physically kind-compatible records + denominator + attempts + reviewed registration -> honest per-partition score | Partial/cherry-picked/uncommitted score withheld; no global cross-kind percentage |
| Distribution / KEL-141 | Built package + installed image identity -> install | Development-staged artifact remains UNKNOWN |

This is **no runtime, public API, permission, ownership, IPC or process boundary change**. Reuse
is mandatory: no new OperationKind, `app_run` enum, inline manifest parser, SHA helper, profile
map or scorer. The v1 static `ManifestV1` accepts only
`schema,corpus_id,scope,panel,kind,artifact_digest,engine,doc_snapshots,upstream,cells`.
Draw.io-specific source closure, patch, runtime and attempt provenance are separately verified
in the approved GH-587 receipt/collector—not smuggled into a closed v1 manifest.

### 4.2 Proposed files and physical manifest/denominator contract

After separate approval and registration of real target tests, use **one** `crates/keld-compat/fixtures/<physical-corpus-id>/` directory for each of:

| Logical first-proof family partition | Exact kind | Cell identities (proposed app-id `drawio-desktop`) | Initial disposition |
|---|---|---|---|
| `electron-apps-v0-install` | `install` | `drawio-desktop.install` | `unknown` until KEL-141 |
| `electron-apps-v0-activation` | `activation` | `drawio-desktop.activate` | `unknown` without real native acceptance |
| `electron-apps-v0-primary-workflow` | `primary_workflow` | `drawio-desktop.open`, `drawio-desktop.edit`, `drawio-desktop.save`, `drawio-desktop.close-unsaved-prompt` | `unknown` until applicable citation/test and real OS evidence |

Each directory holds a committed `corpus.json`, a matching `denominator.json`
(`keld.compat.denominator/v1`) and only qualified evidence records in the existing
owner-approved evidence layout. The physical corpus manifests use `panel:product`, one listed
`kind`, `artifact_digest:manifest_bytes`, `engine:{macos:wkwebview}`, Electron 44.4.5 normative
`upstream` and only actually cited version-pinned shared `doc_snapshots` pages. Each denominator
carries exact full `CellKey` set and SHA-256 of *those actual committed manifest bytes*. Altered
whitespace counts as an altered corpus digest. Do not store the app source revision as the
corpus digest.

At the Pin, the single existing `REGISTRY` (`crates/keld-compat/tests/support/corpus_manifest.rs:406`) lists
`LIFECYCLE_V0`, `WINDOW_V1`, `APP_V1`, `NATIVE_V1`, `SESSION_V1`, `MAIN_BINDINGS_V1`,
`IPC_V1`, `RENDERER_PRELOAD_V1` and `MODULE_PROCESS_V1`. None registers the three proposed product corpus IDs.
Preserve every current registration unchanged.
GH-500's later PR may add exactly three registrations **only after** mapped target source/tests,
physical manifests/denominators and independent acceptance controls exist. Registry rows bind
each exact `corpus_id`, `fixture_dir`, `Shape::V1`, `platforms:[Macos]`, and the actual paths
with `Runner::Libtest` or `Runner::Bun`. A multi-operation real Mac runner may feed three
partitions but **each corpus registration/mapped case and score is still kind-homogeneous**; do
not create fake extra test targets to satisfy the registration check.

FACT: A target is `crates/keld-compat/tests/<name>.rs` or a `packages/**/*.test.ts` file (`crates/keld-compat/tests/support/corpus_manifest.rs:1348`).
Execution admission requires one passing case for each cell on each declared host, including an `unknown` cell.
So each mapped case MUST run on the macOS CI host without an installed draw.io. Its pass is not a product result.

### 4.3 Exact citation / red-upgrade policy

The GH-532/GH-566 parser currently permits `doc_citation` **only** into the pinned Electron
`docs/*.md` source, with literal quote, SHA-256, shared checked-out snapshot, and exact
`oracle_id` version prefix. It cannot accept the draw.io upstream `src/main/electron.js` as a
`doc_citation` even though that source informs the separate product-behavior oracle. Hence a
real app-specific open/edit/save effect **does not automatically admit** an Electron-normative
`pass`/ `fail` cell.

Before converting an app-only cell from `unknown`, obtain a **reviewed GH-532/GH-566 owner
amendment** if the existing grammar cannot cite the actual normative behavior. Until then retain
`expected_verdict:unknown` and no fabricated record. A source-pinned application receipt is
supporting independent behavioral evidence; it is not a counterfeit Electron documentation
quote. GH-500 does not invent a new citation key, parser branch or version/pin exception.

A proposed red-until-implemented `fail` cell must first have a real mapped conformance test that
asserts the pending behavior and passes execution admission (#532 AC4), an authentic pin snapshot, and exactly one canonical
`GH-n` or `KEL-n` implementing ticket (e.g. #446/#449/#466 where applicable). Keep those
negative-test source locations and no-skips. When implementation genuinely becomes green and
product observations qualify, the consuming issue updates that exact cell's `expected_verdict`
and records in the *same reviewed change*; no silent bulk-flip of the denominator to make CI
green. A genuine failed expected-pass test remains RED until its evidence/manifest is reviewed.

### 4.4 Execution and submission boundaries

#500 may compile the **real Mac product fixture/test harness** in its own approved
implementation worktree and connect each registered test to its physical manifest; however the
actual app workflow evidence and final claim belong to #589, which consumes the approved #587
receipt collector. #500 must not disable `ProductRecordsNeedReceipt`, write a synthetic
`origin:host` receipt, bypass channel permission, or promote a screenshot/log to Host proof.

Test fixture input must be source-pinned valid draw.io XML with unique per-attempt shape content
and a distinct wrong-document negative control; independently read back target bytes and reopen
to verify persistence. A large case is valid only after measuring the **encoded wire size**, not
extrapolating from an on-disk file size. The actual Mac dirty-close prompt must exercise
Save/Cancel/Discard and failed/cancelled saves. Retain all attempt records, G1/G2 and
navigation/document attribution, zero `will-attach-webview` events and both webRequest startup
registrations (GH-589), not a selected later green retry. Discard must close the window with exactly one
`closed` event. Cancel must keep it open with none ([#589](https://github.com/gyldlab/keld/issues/589#issuecomment-8258596311)).

The app is a **cooperating Legacy** test subject; uncontained Bun and macOS same-user writable files alone cannot authenticate against an actively malicious same-UID adversary. The independent collector/Host in-process+OS control makes only the approved bounded behavioral claim. All unqualified OS/profile/source/run combinations remain `unknown`.

## 5. Boundaries

**This GH-500 spec-only PR may edit:** `docs/specs/gh500-drawio-product-corpus-partitions.md` plus mechanically generated `llms.txt`/`llms-full.txt` if applicable. No production, current corpus fixtures, `tests/support`, KEL-74 scorer/registry, GH-587 spec, source lockfiles, Host/Core/Guard, IPC, other worktrees or CI workflows are touched.

**After exact-content human approval, separate implementation PR:** bounded changes under
`crates/keld-compat/fixtures/electron-apps-v0-{install,activation,primary-workflow}/`, existing
`tests/support/corpus_manifest.rs` registry, relevant `tests/corpus_registry/` checks and
executable mapped tests in admitted target files (§4.2). This is a **proposed scope**, not authorization to overlap GH-587's
`tests/support/corpus_runs.rs` receipt owner or GH-589 scoring/publish owner. T3 real macOS
Host/product acceptance remains separately gated. Do not update `src/evidence/scoring.rs`
product whitelist (`crates/keld-compat/src/evidence/scoring.rs:177`, empty) or
`docs/engineering/compat-scoreboard.md` under GH-500; GH-589's
named-reviewer X02-T6 admission owns those after qualified evidence.

## 6. Tasks

The original T0–T4 work remains staged below as T-0 through T-4. The prior technical source approval does not itself complete task execution or lift this PR's draft/merge hold.

### T-0: Record approved scope without merging a draft

- **Blocked by:** none

Historical T0 scope: Publish this GH-500 *specification* in a managed worktree as OPEN/DRAFT/DO NOT MERGE, review exact v1 schema/pins/closed citation grammar, run relevant doc gates and independent source review, then obtain exact-content human approval before implementation.

### T-1: Register executable three-partition cases

- **Blocked by:** T-0

Historical T1 scope: Add failing-first actual registered test/case mappings and negative controls for three physical partitions, preserving GH-532/GH-566 v1 test support and exact pin; no no-op/mocked product success.
Use the GH-500 T-1 test to assert the exact `operation_id` set listed for each §4.2 `corpus_id`, each ID once.
Assert that each `engine` map equals `{"macos":"wkwebview"}`.
Resolve any app-only citation contract gap under its existing owner before claiming a cited `pass` or `fail`.

### T-2: Commit exact immutable physical corpus manifests

- **Blocked by:** T-1

Historical T2 scope: Commit exact three distinct product manifests/denominators, digest checks, macOS platform declaration and registration with the existing GH-566 `REGISTRY`; install/cells remain honestly `unknown` where execution or normative citation is missing. No product registry/percentage.

### T-3: Admit real Mac Host and WebView product evidence

- **Blocked by:** T-2

Historical T3 scope: Reuse GH-499 approved source/config/patch and integrate the active #588 Host and #541/#552/#542 navigation receipt producers when available; run native Mac fixture with real application effects and complete attempt census. Preserve `ProductRecordsNeedReceipt` until fully authenticated producer and consumer are qualified.

### T-4: Leave final scoring and installation to their owners

- **Blocked by:** T-3

Historical T4 scope: GH-589 (separate owner) performs final native product scoring, named reviewer code/docs registration and any claim. KEL-141 installer and Windows/Linux/Strict lanes remain future independent acceptance tasks.

## 7. Test plan & evidence

| AC | Test owner and independent negative control |
|---|---|
| AC-1 | Existing `Corpus::load`/v1 registry parser checks schema and kind. The GH-500 T-1 test checks exact §4.2 operation membership. A misplaced operation is RED in that test. |
| AC-2 and AC-3 | Parser: duplicate `CellKey` and ID mismatch RED. T-1 test: missing or extra cell RED. Admission: fake test path/name RED |
| AC-4 and AC-5 | Existing GH-532/GH-566 pinned manifest/denominator validators; a one-byte whitespace change with unchanged JSON value must fail the digest check. Test wrong pin and undeclared Windows cell lane in the parser, and a wrong engine token in the T-1 test. |
| AC-6 and AC-7 | #499 prepared source/effective runtime identity fixture; change webapp gitlink, lock, allowed source hunk or actual executable version while keeping record self-consistent => admission RED |
| AC-8 and AC-9 | Existing GH-532 citation/expected verdict cases; uncited app-only `fail`/`pass`, wrong quote/pinned source or `source_receipt` field RED |
| AC-10 | GH-566 registered targets/runner; fictitious test name, uncompiled case or wrong target path RED. Review rejects an invariant-free stub |
| AC-11 | GH-589 real Mac app/file/UI; open dialog but no loaded content, input without model mutation, save success without changed disk bytes, fake prompt RED |
| AC-12 through AC-14 | #588 Host-origin and GH-587 test/collector; forged stdout, dead G1, mismatched G2 effective state, stale navigation, ambiguous delayed effect, missing failed attempt and committed product record without trusted receipt RED |
| AC-15 and AC-16 | KEL-141 install and GH-589 product admission; dev stage claimed as installed, whitelist-only product registration and wrong cross-kind percentage RED |
| AC-17 and AC-18 | GH-588 profile authority and static owner census; mislabeled Legacy as Strict, platform reuse or a second parser RED. Review rejects a second authority mapping or a new receipt IPC frame |

The parser/harness test may execute under CI without a real draw.io result; it cannot
manufacture the real Mac OS witness. Each fault control must actually turn the named test RED
before GREEN restoration. No wall-clock sleeps as proof, no unbounded resource lifetime, no
red-test deletion, no mock-only native acceptance, no return of `Result::Ok` without an
independently observed file/UI/state effect. Preserve `ProductRecordsNeedReceipt` until the
authenticated producer and collector are verified.

## 8. Review gates triggered

- Public API: **later** code registration/product corpus admission consumes existing KEL-74; independent GH-532/GH-566/KEL-74 review required. This spec edits no public API.
- Permission model: **later** Host/profile/renderer evidence consumes #588/#541; independent security review needed for real product acceptance. This spec grants no authority.
- Wire protocol: none; never invent a receipt IPC event.
- Unsafe: none.
- Dependency addition: none.
- Named independent reviewer and exact-head approval needed for the later GH-589 product registration, not satisfied by a general spec/source GO. Explicit human approval of *this spec* is required before its T1/T2 implementation. A merge or a green CI run is not that approval.

## 9. Perf impact

None from this documentation-only specification. No new runtime per-frame observer or local hot-path serialization is authorized. Real Mac corpus overhead/performance, if later measured, must name workload/clock/artifact and preserve semantic parity; no speed claim follows from the parser or Rust host architecture.

## 10. Open questions, blockers & unknowns

**Pinned GH-500 approval only; current revision pending:** the 2026-10-24 implementation approval
applies only to commit `284498123e80161042fdf362a62b57f7305fec5b` and SHA-256
`eb9f2e3fdfcf5d197d09111a2468588d802b446545b06969748436c965ff4ff4`.
The changed contract bytes in this revision require their own explicit approval before T1/T2.
This is not merge, public scoring, product-result, native OS or installer approval. The
already-approved GH-587 three-kind design and GH-589 scoring specification are consumed
unchanged; no new choice of single mixed-kind manifest is reopened.

**External acceptance blockers, with owners rather than unbounded questions:** GH-532/GH-566
approved means of citing app-only Open/Edit/Save beyond Electron-only `doc_citation`; genuine
current G1/G2 Host profile/reader receipt from #588, GUI document generation from
#541/#552/#542, real #446→#449 facade boot and #499 reviewed migration/one-edit patch, actual
native Mac workflow and all-attempt evidence under #589, and KEL-141 installer for install. If a
prerequisite has no implemented source/evidence, leave that cell `unknown` and the task blocked;
do not invent a product PASS or silently waive the criterion.


### B-1: Keep product provenance and citation gates open

- **Status:** open
- **Owner:** GH-532/GH-566 citation owners, GH-587/GH-588 receipt owners, and GH-589 scoring owner
- **Impact:** No app-only product score can be admitted before actual source citation, effective Host generation and OS effect are proven.
- **Check:** Run static parser and citation negative controls (AC-8 through AC-10) without native Mac. Require real Mac Host and OS receipts only for applicable product behavior and provenance (AC-11 through AC-14).

### B-2: Require native distribution evidence before install claims

- **Status:** open
- **Owner:** GH-499 application preparation, GH-589 product scoring and KEL-141 distribution
- **Impact:** Install remains UNKNOWN without a verified OS-installed image. Do not publish cross-kind percentages, even after install passes.
  This does not prevent GH-589 from scoring a separately qualified activation or workflow partition.
  Main also has a local `.app` packaging spec (`docs/specs/gh1404-macos-local-app-packaging/index.md:1`). This spec does not count it as KEL-141 install evidence.
- **Check:** Verify an OS-installed image before an install PASS or a nonnumeric whole-product completion claim.
  That claim must also pass the existing evidence and publication gates. GH-589 may independently score qualified activation or workflow partitions while install stays UNKNOWN.
  Each scored partition requires its complete attempt set. GH-500 T-2 may register UNKNOWN-only manifests and tests.

### Q-1: Decide citations for app-only workflow behavior

GH-532/GH-566 must choose an approved app-only citation path or keep the affected cells unknown.
The original GH-500 technical plan remains approved at its pinned source; this layout change does not independently certify new merge approval.
