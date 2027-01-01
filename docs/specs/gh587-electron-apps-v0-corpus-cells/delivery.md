# Boundaries, tasks and evidence

Part of: [index](index.md)

Owns: original sections 5–7.

## 5. Boundaries

**This GH-587 specification PR may edit only:**
- The six multipart documentation files listed in [index.md](index.md) under
  `docs/specs/gh587-electron-apps-v0-corpus-cells/`.
- `docs/architecture/04-electron-compat.md` section 6 (the stale corpus storage and CLI statement).
- Generator-produced `llms.txt`/`llms-full.txt` **only** if the tracked generator includes those source changes.

**After explicit approval, in separate implementation PRs:** X02-T5 extends `crates/keld-compat/tests/support/corpus_runs.rs`'s receipt reader under `corpus_manifest.rs` and its existing corpus tests; GH #500/#589 and X02-T4/T6 own the actual app observer, physical corpus, registration and scoreboard. The original KEL-78/#588 Host generation owner supplies trusted admission facts; this
issue does not edit it.

**Must not touch:** `crates/keld-core/src/app_session.rs`, `crates/keld-host` production startup, `keld-guard`, `keld-ipc`, `crates/keld-compat/src/evidence` scoring/mapping, GH #446 Ready/window work, Guardian #824, Electron shim, updater, permission grammar, CI workflows/router, or any existing active worktree. No real product result or percentage is added by this docs-only revision.

## 6. Tasks: ordered vertical deliverables, no placeholders

- [x] **T1 — GH-587 specification:** publish the exact-content draft here and repair architecture 04 section 6; independently review provenance, kind/denominator semantics and one-owner rules; receive exact-source human spec approval. No product record, new runtime receipt, or merge.
- [ ] **T2 — X02-T5 receipt reader:** following T1 approval, extend the existing `corpus_runs` child-module receipt/record admission, validate actual collector provenance and Host generation identity, and kill forged-output, stale-G1, G2-reset, source-pin, executable-digest and wrong-label controls. Preserve existing harness tests/records. No second scorer.
- [ ] **T3 — X02-T4 actual first app run:** reverify both **preselected** draw.io desktop/webapp source pins, full dependency/lockfile closure and exact configured-and-one-behavioral-edit patch/path census; qualify Mac app activation/open/edit/save/unsaved-prompt on real OS with independent effects, pinned active renderer/document generations from GH #541/#552/#542 and immutable
  evidence, leaving unqualified navigation-generation or uncited app-only claims `unknown` pending their separate owners. Install remains `unknown` until KEL-141 supplies a real distribution. Do not claim cross-platform parity from Mac.
- [ ] **T4 — X02-T6 commit/admit product partition:** only after the receipt reader and honest per-cell observations or explicit `unknown`/red dispositions are qualified, commit the relevant *single-kind* v1 manifest, denominator, named cases and any applicable exact-byte receipts. Add an explicit **new** code-to-scoreboard committed-id consistency and attributable named-reviewer
  admission gate (whitelist-only, docs-only and reviewer-omission negatives); record the actual GitHub reviewer handle and exact-source approval in the PR. Do not claim a global cross-kind score.
- [ ] **T5 — KEL-141 install + platform qualification:** qualify install against a prebuilt distribution artifact and add Windows/Linux partitions only with their own OS evidence. Product full completion stays blocked otherwise.

## 7. Test plan & evidence

The spec itself has no executable product claims. Future tests are listed by criterion and first falsifier:

| AC | Owning test seam | Mandatory injected failure / negative control |
|---|---|---|
| C01–C02 | `corpus_manifest.rs` existing v1 parser/registry plus new product cases | Mixed `kind`/unknown per-cell field and unregistered sixth cell refuse |
| C03 | Real KEL-141 install observer (later OS acceptance) | `.keld/dev` used as installer leaves result unknown |
| C04 | Host-bound app activation + native WebView observer | Blank test page, fatal app module or dead role never passes |
| C05–C08 | Mac draw.io owned real-file/UI fixture | No document change, no edit, unchanged saved bytes, absent genuine app-owned dirty-close decision UI (native or in-page per pinned source) each fail their own cell |
| C09 | Code-owned approved app-id→desktop/webapp source-closure registry, patch/lockfile/path census | A **different but internally consistent** wrong repo/commit pair, undeclared second source edit, lockfile drift or patch not applied rejects before launch |
| C10 | Existing GH-532 exact manifest digest owner | One raw committed manifest byte flipped, executable hash substituted |
| C11 | New X02-T5 runtime identity validator (the scorer currently does not check all Keld/Bun revisions) | Wrong measured Host/Bun image SHA, wrong Keld or Bun revision, or wrong engine/OS despite matching manifest refuses |
| C12–C13 | Host-origin collector / initial and successor generation fixture | Child prints forged legacy; pre-bind death; reuse previous Host PID with a new process start or replay old collector Host-instance correlation/nonce; stale G1 adds *new* post-retirement success; replay G1 as G2; contradict an **actually Host-witnessed Legacy G2** by resetting only claimed G2 to Unverified; independently force a **real** Unverified G2 in that same frozen Legacy Host and require an admission mismatch (no success). Fresh fully retired/no-profile Host with true Unverified remains a valid positive control |
| C14 | Existing `ProductReceipt.state.required_label()` and `validate_product_run` | Legacy-labelled record paired with Unverified receipt rejects |
| C15 | **New X02-T5 reader** cell uniqueness, nonempty validation and action-time generation binding, *then* existing `Corpus::validate_product_run` | Receipt cells `[A,A]` + one A record, `[]` + no records, missing/extra product record, post-retirement new G1 action or foreign generation all reject |
| C16 | Immutable evidence URI/parser + collector custody review | Same-UID writable file or mutable URL alone cannot authenticate; fail closed |
| C17 | Platform-scoped corpus admission | Mac-only observer on Windows yields unknown, never pass |
| C18 | GH-566 `ProductRecordsNeedReceipt` and existing KEL-74 scorer **plus an X02-T6 new committed-id named-reviewer and code/docs gate** | Nonempty product records without receipt raise a typed error; valid partial/uncommitted/mixed states never claim completion; whitelist-only/docs-only/reviewer-missing registration fails the new gate |
| C19 | GH-532 source-pinned offline snapshot validator and GH-566 verdict admission | Fake quote with matching fake digest but not in pinned source rejected; an expected-`unknown` cell with an asserted `fail` result is `RecordMismatch` and no app-only missing-citation pass is admitted |
| C20 | Docs source checker and review | Reinsert `gitignored fixtures` or unsupported `--headless --smoke` and require fail |
| C21 | Source-owner census | Add a second digest helper/score map or runtime receipt protocol and require rejection |
| C22 | Asynchronous G1/G2 causal attribution in X02-T4 product observer | Hold a G1 save until after G2 is bound, then deliver its old bytes; G2 `pass` must reject despite a genuine late OS file effect unless a separate G2 initiating request and effect are proved |
| C23 | X02-T4/T6 physical run ID, retained attempt census and predeclared report selection | Two attempts A (failure) then B (pass), removing A or publishing B alone is rejected even though B's single-run record matches its manifest; mixed-state split and cancelled attempts remain visible |
| C24 | Existing GH #541/#552/#542 Host navigation-generation/channel owner plus X02-T4 real GUI observer | Initiate a GUI action on one app document, then navigate/reload/cross to a different document and replay the old renderer event after G2; a product `pass` with stale/foreign window, navigation generation or page-source identity fails even if the Bun process is authenticated |

Native app tests use one observed condition as the clock and retained process/OS cleanup; never sleep to synthesize Ready, a dialog, save or completion. A hang expires under the existing owner deadline and remains a failure/unknown, not a waiver. Report exact platform, app-source commit, patch digest, Keld/Bun/engine and artifacts for every real proof. Mutations of records unrelated to
digest must recompute test-owned manifest hashes so the intended failure oracle actually executes (GH-566 negative-control routing).

Required doc/spec validation before this PR's source gate: `just llms-test` and `just llms-check` if these paths are in the generator, `just hygiene`, applicable docs/format routing and hosted PR checks. No changed Mermaid block is expected; do not generate a decorative diagram.
