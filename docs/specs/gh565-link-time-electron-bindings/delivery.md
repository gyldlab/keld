# GH-565 delivery and evidence

Part of: [index](index.md)
Owns: boundaries, tasks, test evidence, performance and open blockers

## 5. Boundaries

- Implement in:
  - `packages/@keld/electron/src/{index.ts,unsupported.ts,unsupported-bindings.ts}`;
  - `packages/@keld/electron/src/{module-bindings.test.ts,native-surface.test.ts,dialog.test.ts}`;
  - `packages/@keld/electron/fixtures/{bindings_no_link.ts,web_request_absent.ts}`;
  - `crates/keld-compat/fixtures/main-bindings-corpus/{corpus.json,denominator.json}`;
  - `crates/keld-compat/fixtures/session-corpus/{corpus.json,denominator.json}` (rebaseline only);
  - `crates/keld-compat/tests/session_web_request.rs` (typed-refusal and bounded-child oracle);
  - `crates/keld-compat/fixtures/native-corpus/{corpus.json,denominator.json}` (re-record only);
  - `crates/keld-compat/fixtures/doc-snapshots/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/`
    `{shell,clipboard,clipboard-item,native-image,session}.md`;
  - `crates/keld-compat/tests/support/corpus_manifest.rs` (one `REGISTRY` entry);
  - `docs/engineering/keld-error-codes.md`, regenerated `llms-full.txt`.
- Must not touch: `app.ts`, `browser-window.ts`, `@keld/api`, `@keld/kipc`, production
  Rust implementation source under `crates/*/src/**`, `Cargo.toml`, the kipc channel table,
  `keld-guard`, the architecture docs, the GH-563 transition-gate cases, `tsconfig.json`
  or `package.json` of the package. The allowlisted `crates/keld-compat/tests/**` paths
  above are test fixtures/oracles only; no production Rust source is changed.

## 6. Tasks

### T-1: Owner approval of the corrected GH-565 contract

- **Blocked by:** none

**FACT:** The owner approved the exact corrected contract on 2026-11-15.
This is a design-only decision and does not certify code.

### T-2: Admit red main-binding corpus cases first

- **Blocked by:** none

Record the pinned upstream pages, exact snapshots and manifest digests.
Create the electron-main-bindings-v1 corpus, nine binding cases and registry entry.
Keep the existing negative member corpus RED until its implementing tickets land.
**FACT:** Historical commits captured the red-first evidence before the new bindings.

### T-3: Export the nine typed-refusal bindings

- **Blocked by:** T-2

Implement the error type, refusing member tables, default parity and zero Host traffic.
Register KELD-COMPAT-013, validate canonical ticket construction and guard consistency,
and re-record native absence oracles as typed refusals. Retain mutation results and the
exact linked-import proof.

### T-4: Reconcile ipcMain ownership with PR #1365

- **Blocked by:** T-3

Remove ipcMain from this slice, its corpus row and duplicate snapshot.
Keep eleven owned imports here; PR #1365 supplies the twelfth on composition.
Rebaseline dependent corpus cases when integration changes their observations.

### T-5: Apply approved platform and ClipboardItem corrections

- **Blocked by:** T-1, T-4

Run failure-first regressions for OS-specific absent, present and own-undefined members.
Reject invalid ClipboardItem records and snapshot enumerable payloads once.
Require native macOS, Linux and Windows tests, typed refusal preservation and no Host traffic.
Resolve the independent review findings only after exact-head evidence.

### T-6: Observe deferred Host attempts in the no-link fixture

- **Blocked by:** T-3

The observer remains alive after member Promises settle. Every recorded `LifecycleLink.connect` sets exit code 1. A `setImmediate` barrier precedes the snapshot; natural exit keeps referenced work observable.

Test-only pre-import, refusal-path `app.whenReady` and deferred `setImmediate` connections are negative controls. The normal path must remain `connect=0`. No current touched binding schedules an unref'ed timer.

## 7. Test plan & evidence

| AC               | Test                                                                                                                                                                                                                                                                                                                                                         |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| AC-1             | `module-bindings.test.ts`, nine cell cases `<module>.binding.named-import: …`, each spawning one Bun child with a one-name import (isolated temp file, `file://` specifier)                                                                                                                                                                                  |
| AC-2             | same file, `the eleven names of draw.io's import statement (electron.js:5-6) that this facade exports link in one module graph; ipcMain is PR #1365's` and the `MenuItem` SyntaxError control                                                                                                                                                                |
| AC-3             | same file, `the default export carries every named binding`                                                                                                                                                                                                                                                                                                  |
| AC-4             | same file spawning `fixtures/bindings_no_link.ts` with `KELD_APP_LINK` set; asserts `connect=0` and `touched` equal to the actual platform's available-member count plus two constructors; ClipboardItem uses a valid nonempty record; pre-import, refusal-path `app.whenReady` and deferred `setImmediate` Host-connect negative controls must exit nonzero |
| AC-5, AC-6, AC-7 | same file, one case per table row from the test's own copy of §4.3 (independent of the implementation's table), plus a census case per binding                                                                                                                                                                                                               |
| AC-8             | same file, `ClipboardItem` invalid-shape, valid-record and getter-side-effect/error cases; run before and after the constructor fix                                                                                                                                                                                                                          |
| AC-9             | existing `native-surface.test.ts` `MenuItem` cases, unchanged                                                                                                                                                                                                                                                                                                |
| AC-10            | `cargo test -p keld-cli --test error_registry`; package `module-bindings.test.ts` canonical-ticket constructor and guard-classification cases                                                                                                                                                                                                               |
| AC-11            | `cargo test -p keld-compat` (registry: census, digest, citations, Bun admission); re-recorded cases in `native-surface.test.ts` and `dialog.test.ts`                                                                                                                                                                                                         |
| AC-12            | manual mutation run, recorded in the PR with the failing case names                                                                                                                                                                                                                                                                                          |

Bun-spawned probes pass a ten-second timeout to the synchronous child call. The Rust
session refusal probe owns an eight-second child deadline and kills/reaps on timeout,
including under local Cargo. Its stdout/stderr use isolated temporary files to avoid
pipe backpressure. No sleeps for synchronization, ports or OS UI.

### E-1: Historical package-level validation

- **Run:** `cd packages/@keld/electron && bun test`
- **n:** **FACT:** 240 passing cases at the historical reconciliation commit.
- **Environment:** **FACT:** macOS, Bun 1.4.4, commit f09051340f0fc5f71a69df97c25f589e270118d4.
- **Limits:** **FACT:** Before corrected platform census, owner approval and final-head verification.

### E-2: Pre-correction exact-head CI

- **Run:** https://github.com/gyldlab/keld/actions/runs/43702188707
- **n:** **FACT:** 26 jobs, 24 pass and 2 fail.
- **Environment:** **FACT:** GitHub Actions, 2026-11-15, head 98b0b84c19ea3765f75efd0db614d53019a83fc2.
- **Limits:** **FACT:** Spec-structure baseline failure blocks CI; the implementation remains under review.

### E-3: Previous exact-head hosted CI before the deferred-observer correction

- **Run:** https://github.com/gyldlab/keld/actions/runs/48092909777
- **n:** **FACT:** 30/30 workflow jobs passed.
- **Environment:** **FACT:** GitHub Actions, exact head `a66a39eb352d249d405076343171286d610141c7`; the Bun matrix included macOS, Linux and Windows typecheck/test lanes.
- **Limits:** This run predates the follow-up no-Host observer and public error-constructor guard changes. It is not exact-head evidence for those changes.

### E-4: Local follow-up validation on the working patch

- **Run:** `cd packages/@keld/electron && bun test`; `bun run typecheck`; focused `bun test src/module-bindings.test.ts`; `bun fmt --no-script --check packages/@keld/electron/**/*.ts`.
- **n:** **FACT:** 241/241 package tests passed across 11 files; focused module-binding suite passed 95/95; TypeScript 7.0.2 typecheck passed; formatter check passed for all 38 package TypeScript files; spec-structure 131/131, doc-placeholders 17/17 and llms-docs 8/8 tests passed.
- **Environment:** **FACT:** macOS, Bun 1.4.5 revision `a7733435c`, working patch based on `a66a39eb352d249d405076343171286d610141c7`; package dependencies installed with `bun install --frozen-lockfile`.
- **Limits:** The package pins Bun 1.4.4. This local 1.4.5 run is supplemental; hosted exact-head CI on the published follow-up is still required.
- **Negative control:** Before the observer fix, the deferred `setImmediate` Host-connect control incorrectly exited 0 and the new test failed. After the fix, the pre-import, refusal-path `app.whenReady` and deferred `setImmediate` controls reported `connect=1` and exited 1; the normal observer remained `connect=0` and exited 0.
- **Repeatability:** Independent child probes passed 20/20 normal runs and 20/20 runs for each of the three negative controls. Arbitrary unref'ed delayed work is not held alive by this fixture; no current touched binding schedules it.

## 9. Perf impact

No Host/IPC path or module-evaluation work changes. The public error constructor adds one
positive-ticket check per explicit error construction; no frame or event-loop path changes.

## 10. Open questions, blockers & unknowns

The [owner decision](https://github.com/gyldlab/keld/pull/1366#issuecomment-6893253680) resolves the design questions:
retain three native CI lanes and upstream platform-accurate member presence.
Use the corrected ClipboardItem admission from Electron v44.4.5.
Keep GH-476 as interim tracker for unspecified members.
Integrate PR #1366 before #1365; reconcile dialog overlaps with #1306/#1308.
No human design question remains open.

### B-1: Corrected implementation and native checks

- **Status:** open
- **Owner:** @0monish
- **Impact:** Implementation must not merge before exact-head tests prove the approved contract.
- **Check:** All native Bun matrix jobs, spec-structure, corpus, typecheck and required CI pass on the published correction.

### B-2: Independent review and integration hold

- **Status:** open
- **Owner:** @0monish
- **Impact:** As of 2026-12-09, GitHub reports `reviewDecision=CHANGES_REQUESTED` and 8/8 inline threads
  resolved. The latest formal decision is
  [Anirudh's review on f743dc78](https://github.com/gyldlab/keld/pull/1366#pullrequestreview-5912812051). PR
  [#1365](https://github.com/gyldlab/keld/pull/1365) remains open draft; its merge base with #1366 is the
  previous head `a66a39eb`, not the current `865df9e3`. PRs
  [#1306](https://github.com/gyldlab/keld/pull/1306) and [#1308](https://github.com/gyldlab/keld/pull/1308)
  are closed unmerged. Cross-PR conformance can still block merge.
- **Check:** Obtain a fresh independent review on the published follow-up head; preserve prior review
  history; after #1366 lands, fast-forward/rebase #1365 onto the final #1366 ancestry and rerun the combined
  twelve-name import. Reconcile retained dialog corpus changes without treating #1306/#1308 as merged. Do
  not dismiss or replace another reviewer's decision without that reviewer's disposition.
  [Current PR review state](https://github.com/gyldlab/keld/pull/1366).
