# Boundaries, tasks and evidence

Part of: [index](index.md)

Owns: sections 5 to 7.

## 5. Boundaries

**This GH-587 specification PR may edit only:**
- The six multipart documentation files listed in [index.md](index.md) under
  `docs/specs/gh587-electron-apps-v0-corpus-cells/`.
- `docs/architecture/04-electron-compat.md` section 6 (the stale corpus storage and CLI statement).
- Generator-produced `llms.txt`/`llms-full.txt` **only** if the tracked generator includes those source changes.

**After explicit approval, in separate implementation PRs:** X02-T5 extends `crates/keld-compat/tests/support/corpus_runs.rs`'s receipt reader under `corpus_manifest.rs` and its existing corpus tests; GH #500/#589 and X02-T4/T6 own the actual app observer, physical corpus, registration and scoreboard. The original KEL-78/#588 Host generation owner supplies trusted admission facts; this
issue does not edit it.

**Must not touch:** `crates/keld-core/src/app_session.rs`, `crates/keld-host` production startup, `keld-guard`, `keld-ipc`, `crates/keld-compat/src/evidence` scoring/mapping, GH #446 Ready/window work, Guardian #824, Electron shim, updater, permission grammar, CI workflows/router, or any existing active worktree. No real product result or percentage is added by this docs-only revision.

## 6. Tasks

The tasks are ordered vertical deliverables.

### T-1: GH-587 specification

- **Blocked by:** none

Done for the approved text. Publish the exact-content draft here and repair architecture 04 section 6; independently review provenance, kind/denominator semantics and one-owner rules; receive exact-source human spec approval. No product record, new runtime receipt, or merge.

### T-2: X02-T5 receipt reader

- **Blocked by:** T-1, B-1, B-2

`main` already refuses a duplicate cell (#1147) and an empty run. The rest is open.
Following T-1 approval, extend the existing `corpus_runs` child-module receipt/record admission, validate actual collector provenance and Host generation identity, and kill forged-output, stale-G1, G2-reset, source-pin, executable-digest and wrong-label controls. Preserve existing harness tests/records. No second scorer.

### T-3: X02-T4 actual first app run

- **Blocked by:** T-2, B-3, B-4, Q-1

Reverify both **preselected** draw.io desktop/webapp source pins, full dependency/lockfile closure and exact configured-and-one-behavioral-edit patch/path census; qualify Mac app activation/open/edit/save/unsaved-prompt on real OS with independent effects, pinned active renderer/document generations from GH #541/#552/#542 and immutable
evidence, leaving unqualified navigation-generation or uncited app-only claims `unknown` pending their separate owners. Install remains `unknown` until KEL-141 supplies a real distribution. Do not claim cross-platform parity from Mac.

### T-4: X02-T6 commit/admit product partition

- **Blocked by:** T-2, T-3

Only after the receipt reader and honest per-cell observations or explicit `unknown`/red dispositions are qualified, commit the relevant *single-kind* v1 manifest, denominator, named cases and any applicable exact-byte receipts. Add an explicit **new** code-to-scoreboard committed-id consistency and attributable named-reviewer
admission gate (whitelist-only, docs-only and reviewer-omission negatives); record the actual GitHub reviewer handle and exact-source approval in the PR. Do not claim a global cross-kind score.

### T-5: KEL-141 install + platform qualification

- **Blocked by:** T-4, B-5

Qualify install against a prebuilt distribution artifact and add Windows/Linux partitions only with their own OS evidence. Product full completion stays blocked otherwise.

## 7. Test plan & evidence

The spec itself has no executable product claims. Future tests are listed by criterion and first falsifier:

- Record 1
  - **AC:** C01–C02
  - **Owning test seam:** `corpus_manifest.rs` existing v1 parser/registry plus new product cases
  - **Mandatory injected failure / negative control:** Mixed `kind`/unknown per-cell field and unregistered sixth cell refuse

- Record 2
  - **AC:** C03
  - **Owning test seam:** Real KEL-141 install observer (later OS acceptance)
  - **Mandatory injected failure / negative control:** `.keld/dev` used as installer leaves result unknown

- Record 3
  - **AC:** C04
  - **Owning test seam:** Host-bound app activation + native WebView observer
  - **Mandatory injected failure / negative control:** Blank test page, fatal app module or dead role never passes

- Record 4
  - **AC:** C05–C08
  - **Owning test seam:** Mac draw.io owned real-file/UI fixture
  - **Mandatory injected failure / negative control:** No document change, no edit, unchanged saved bytes, absent genuine app-owned dirty-close decision UI (native or in-page per pinned source) each fail their own cell

- Record 5
  - **AC:** C09
  - **Owning test seam:** Code-owned approved app-id→desktop/webapp source-closure registry, patch/lockfile/path census
  - **Mandatory injected failure / negative control:** A **different but internally consistent** wrong repo/commit pair, undeclared second source edit, lockfile drift or patch not applied rejects before launch

- Record 6
  - **AC:** C10
  - **Owning test seam:** Existing GH-532 exact manifest digest owner
  - **Mandatory injected failure / negative control:** One raw committed manifest byte flipped, executable hash substituted

- Record 7
  - **AC:** C11
  - **Owning test seam:** New X02-T5 runtime identity validator (the scorer currently does not check all Keld/Bun revisions)
  - **Mandatory injected failure / negative control:** Wrong measured Host/Bun image SHA, wrong Keld or Bun revision, or wrong engine/OS despite matching manifest refuses

- Record 8
  - **AC:** C12–C13
  - **Owning test seam:** Host-origin collector / initial and successor generation fixture
  - **Mandatory injected failure / negative control:** Child prints forged legacy; pre-bind death; reuse previous Host PID with a new process start or replay old collector Host-instance correlation/nonce; stale G1 adds *new* post-retirement success; replay G1 as G2; contradict an **actually Host-witnessed Legacy G2** by resetting only claimed G2 to Unverified; independently force a
    **real** Unverified G2 in that same frozen Legacy Host and require an admission mismatch (no success). Fresh fully retired/no-profile Host with true Unverified remains a valid positive control

- Record 9
  - **AC:** C14
  - **Owning test seam:** Existing `ProductReceipt.state.required_label()` and `validate_product_run`
  - **Mandatory injected failure / negative control:** Legacy-labelled record paired with Unverified receipt rejects

- Record 10
  - **AC:** C15
  - **Owning test seam:** **New X02-T5 reader** cell uniqueness, nonempty validation and action-time generation binding, *then* existing `Corpus::validate_product_run`
  - **Mandatory injected failure / negative control:** Receipt cells `[A,A]` + one A record, `[]` + no records, missing/extra product record, post-retirement new G1 action or foreign generation all reject

- Record 11
  - **AC:** C16
  - **Owning test seam:** Immutable evidence URI/parser + collector custody review
  - **Mandatory injected failure / negative control:** Same-UID writable file or mutable URL alone cannot authenticate; fail closed

- Record 12
  - **AC:** C17
  - **Owning test seam:** Platform-scoped corpus admission
  - **Mandatory injected failure / negative control:** Mac-only observer on Windows yields unknown, never pass

- Record 13
  - **AC:** C18
  - **Owning test seam:** GH-566 `ProductRecordsNeedReceipt` and existing KEL-74 scorer **plus an X02-T6 new committed-id named-reviewer and code/docs gate**
  - **Mandatory injected failure / negative control:** Nonempty product records without receipt raise a typed error; valid partial/uncommitted/mixed states never claim completion; whitelist-only/docs-only/reviewer-missing registration fails the new gate

- Record 14
  - **AC:** C19
  - **Owning test seam:** GH-532 source-pinned offline snapshot validator and GH-566 verdict admission
  - **Mandatory injected failure / negative control:** Fake quote with matching fake digest but not in pinned source rejected; an expected-`unknown` cell with an asserted `fail` result is `RecordMismatch` and no app-only missing-citation pass is admitted

- Record 15
  - **AC:** C20
  - **Owning test seam:** Docs source checker and review
  - **Mandatory injected failure / negative control:** Reinsert `gitignored fixtures` or an unsupported `--headless --smoke` command and require fail

- Record 16
  - **AC:** C21
  - **Owning test seam:** Source-owner census
  - **Mandatory injected failure / negative control:** Add a second digest helper/score map or runtime receipt protocol and require rejection

- Record 17
  - **AC:** C22
  - **Owning test seam:** Asynchronous G1/G2 causal attribution in X02-T4 product observer
  - **Mandatory injected failure / negative control:** Hold a G1 save until after G2 is bound, then deliver its old bytes; G2 `pass` must reject despite a genuine late OS file effect unless a separate G2 initiating request and effect are proved

- Record 18
  - **AC:** C23
  - **Owning test seam:** X02-T4/T6 physical run ID, retained attempt census and predeclared report selection
  - **Mandatory injected failure / negative control:** Two attempts A (failure) then B (pass), removing A or publishing B alone is rejected even though B's single-run record matches its manifest; mixed-state split and cancelled attempts remain visible

- Record 19
  - **AC:** C24
  - **Owning test seam:** Existing GH #541/#552/#542 Host navigation-generation/channel owner plus X02-T4 real GUI observer
  - **Mandatory injected failure / negative control:** Initiate a GUI action on one app document, then navigate/reload/cross to a different document and replay the old renderer event after G2; a product `pass` with stale/foreign window, navigation generation or page-source identity fails even if the Bun process is authenticated


Native app tests use one observed condition as the clock and retained process/OS cleanup; never sleep to synthesize Ready, a dialog, save or completion. A hang expires under the existing owner deadline and remains a failure/unknown, not a waiver. Report exact platform, app-source commit, patch digest, Keld/Bun/engine and artifacts for every real proof. Mutations of records unrelated to
digest must recompute test-owned manifest hashes so the intended failure oracle actually executes (GH-566 negative-control routing).

Required doc/spec validation before this PR's source gate: `just llms-test` and `just llms-check` if these paths are in the generator, `just hygiene`, applicable docs/format routing and hosted PR checks. No changed Mermaid block is expected; do not generate a decorative diagram.
