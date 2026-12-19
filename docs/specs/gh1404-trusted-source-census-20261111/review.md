# Review contract and historical census summary

Part of: [index](index.md)
Owns: Review scope, proposed allocation, evidence checkpoints, and tasks

## 2. Spec refs

- [Maintainer responsibilities](../../../MAINTAINERS.md).
- [CI playbook](../../../.agents/ci.md).
- [Historical proposal #1473](https://github.com/gyldlab/keld/pull/1473).

## 3. Acceptance criteria

### AC-1: Preserve the historical inventory

- **Given:** The November pinned source census of 451 paths.
- **When:** The review record is reformatted.
- **Then:** Every historical row retains its original path and classifications.
- **Negative control:**
  - **Single fault:** Omit one original census row.
  - **At-risk precondition:** A reviewer compares the complete historical inventories.
  - **Expected RED:** The row identity comparison fails.

### AC-2: Keep current approval separate

- **Given:** A changed candidate after the November census.
- **When:** Reviewers assess current readiness.
- **Then:** The review records current exact-head evidence and outstanding decisions.
- **Negative control:**
  - **Single fault:** Attribute a historical stage allocation to the new candidate.
  - **At-risk precondition:** The base or head changed.
  - **Expected RED:** The current-head evidence review remains incomplete.

## 4. Design

No boundary change. The following sections preserve the November proposed inventory and its historical policy descriptions.
They do not describe the current authority configuration.

### Historical candidate staging and dependency gates


| Candidate gate | Exact source-path allocation | CODEOWNERS matches | CI authority inputs | Missing GitHub patches | Required predecessor and disposition |
| --- | ---: | ---: | ---: | ---: | --- |
| G0 — trusted CI authority | 4 | 4 | 4 | 0 | **Owner decision only.** Workflow and tools changes are escrowed. Do not place them in an ordinary feature PR or modify the verifier to self-approve. Trusted-base maintainers choose a separately reviewed revocation-aware route. |
| F1 — Guard/KIPC foundation | 64 | 34 | 2 | 7 | After G0 trust decision and independent Guard/IPC security/wire review. Contains Guard/IPC Rust, `@keld/kipc`, central error registry and its generated corpus; preserve source/consumer/test closure. |
| F2 — runtime/Core/WebView/native | 147 | 2 | 4 | 23 | After an admitted F1. Contains shared Cargo graph and owned Rust runtime/Core/WebView/native code; require Rust OS-specific/unsafe, permission and dependency evidence. |
| F3 — Host/Pack/CLI/API installed producer | 123 | 0 | 3 | 47 | After F1+F2 contracts. Contains Host, packager, CLI, `@keld/api`, original-entry and signed-graph producer. Requires qualified app/provider pins and negative installation controls. |
| F4 — Electron/update/compat consumers | 113 | 0 | 3 | 0 | After F3 published API/facts semantics. Contains `@keld/electron`, updater, compat data and related docs; require consumer compatibility tests. |
| **Total** | **451** | **40** | **16** | **77** | **All staging units remain proposed and do not satisfy merge gates merely by staying below 300 files.** |

**Dependency map:** Guard → IPC → runtime/Core → Host; Guard → Pack → CLI; `@keld/kipc` → `@keld/api` →
`@keld/electron` and updater consumers. Work through actual producers and downstream callers before admitting each
stage. These groups partition inventory exactly and all have fewer than 300 files; they **have not** been built or
demonstrated independently deployable. Where one group requires an API/export, generated contract, test or docs
from another group, split or move the complete boundary unit into the earlier independently passing PR and recheck
every count. Protect the default main verifier from self-approval. Adjacent repair PRs
[#1475](https://github.com/gyldlab/keld/pull/1475), [#1477](https://github.com/gyldlab/keld/pull/1477), and
[#1480](https://github.com/gyldlab/keld/pull/1480) remain separately owned; reconcile their exact final diffs
rather than duplicating or overwriting them.

### Historical 16 CI-authority inputs


- `.github/workflows/ci.yml` — also CODEOWNERS
- `Cargo.toml` — also CODEOWNERS
- `crates/keld-cli/Cargo.toml`
- `crates/keld-core/Cargo.toml`
- `crates/keld-native/Cargo.toml`
- `crates/keld-pack/Cargo.toml`
- `crates/keld-wv/Cargo.toml`
- `packages/@keld/api/package.json`
- `packages/@keld/electron-updater/fixtures/package.json`
- `packages/@keld/electron-updater/package.json`
- `packages/@keld/electron/package.json`
- `packages/@keld/kipc/package.json`
- `packages/@keld/kipc/scripts/echo-codegen.ts`
- `tools/ci_workflow_security.test.ts` — also CODEOWNERS
- `tools/ci_workflow_security.ts` — also CODEOWNERS
- `tools/test_ci_local.py` — also CODEOWNERS

### Historical 40 CODEOWNERS-covered paths


- `.github/workflows/ci.yml` — also CI authority
- `Cargo.lock`
- `Cargo.toml` — also CI authority
- `crates/keld-guard/src/admit.rs`
- `crates/keld-guard/src/lib.rs`
- `crates/keld-guard/src/manifest_profile.rs`
- `crates/keld-guard/src/renderer_channels.rs`
- `crates/keld-guard/src/verified_manifest.rs`
- `crates/keld-guard/src/window_csp.rs`
- `crates/keld-guard/tests/declared_profile.rs`
- `crates/keld-guard/tests/native_system_grants.rs`
- `crates/keld-guard/tests/renderer_channels.rs`
- `crates/keld-guard/tests/window_csp_parser.rs`
- `crates/keld-guard/tests/window_csp_verified.rs`
- `crates/keld-ipc/channel_allocations.txt`
- `crates/keld-ipc/src/bootstrap.rs`
- `crates/keld-ipc/src/channel_table.rs`
- `crates/keld-ipc/src/compat_control.rs`
- `crates/keld-ipc/src/guard_dispatch.rs`
- `crates/keld-ipc/src/lib.rs`
- `crates/keld-ipc/src/lifecycle.rs`
- `crates/keld-ipc/src/link.rs`
- `crates/keld-ipc/src/receive.rs`
- `crates/keld-ipc/src/window.rs`
- `crates/keld-ipc/src/window/tests.rs`
- `crates/keld-ipc/src/window/tests/desktop.rs`
- `crates/keld-ipc/tests/dialog_channel.rs`
- `crates/keld-ipc/tests/dialog_guard.rs`
- `crates/keld-ipc/tests/fixtures/desktop-v0.tsv`
- `crates/keld-ipc/tests/fixtures/receiver-semantics-v0.tsv`
- `crates/keld-ipc/tests/fixtures/window-v0.tsv`
- `crates/keld-ipc/tests/guard_allow_allocation.rs`
- `crates/keld-ipc/tests/receiver_corpus.rs`
- `crates/keld-ipc/tests/renderer_channel_dispatch.rs`
- `crates/keld-ipc/tests/support/receiver_corpus.rs`
- `crates/keld-ipc/tests/worker_link.rs`
- `docs/engineering/keld-error-codes.md`
- `tools/ci_workflow_security.test.ts` — also CI authority
- `tools/ci_workflow_security.ts` — also CI authority
- `tools/test_ci_local.py` — also CI authority

## 5. Boundaries

This draft changes documentation only. It preserves the historical census and review obligations.
Do not change protected authority, CI requirements, or review ownership.

## 6. Tasks

### T-1: Preserve the historical evidence

- **Blocked by:** none

Check the reformatted inventory against the original 451 rows.

### T-2: Reconcile current evidence

- **Blocked by:** T-1, B-1

Record the complete census and review disposition against the final published base and head.

## 7. Test plan & evidence: review checkpoints

Check AC-1 by comparing the ordered rows. Check AC-2 by comparing exact revisions and review status.

### Current reconciliation checkpoint (2026-12-15)


The November census below is retained as immutable historical evidence. Its
coverage and proposed stage allocations are not current approval receipts.
The current local reconciliation uses main
`acd4f3e5ec31245a0225459bdd293b951d0438b3` and candidate
`f9d253b366a9991e789af1792dfd712d5ddf8da7` (whose other parent is the published
#1472 head `b7de8dacb6ca3b72c7ee0caf2f27fdb18eed3846`).

The exact `git diff --name-only` between that base and local candidate returns
478 paths. The SHA-256 of its newline-delimited output is
`63ff050730660b85ec6873234cf3b202dd9b387bbcc3767fde8ec35816286dde`.
Five conflicts have been reconciled locally. Formatting, locked workspace
compilation, and warning-denied Clippy passed. This checkpoint does not
assert publication, final test results, or complete review of those paths.

The next independently reviewed census must use the final published head and
its actual base, include every changed path, and apply the current ownership
and check requirements. Preserve the historical rows rather than treating a
new count as an approval or changing any protected admission policy.

### Published staging checkpoint (2026-12-15)

The earlier 478-path local checkpoint above remains historical. The current
published #1472 candidate is [906e05cabe](https://github.com/gyldlab/keld/commit/906e05cabea57c4e3c8cd6f33bad66f083151e64)
against main `acd4f3e5ec31245a0225459bdd293b951d0438b3`.

- Exact tree: `a263a5a8347bfd0817b0a188b1c0fa59e7db68d2`.
- Exact changed-path count: 481.
- Ordered path output SHA-256: `c451bad110951949f28b9d2b46d98eda16d57922b7faf51c29a5c86b83b1b642`.
- Raw no-rename, unabbreviated Git diff output SHA-256:
  `f582753a439abebb8f092498c0c328b40fa57425292c628befc2309ebd339da2`.
- The complete ordered current census is in [current-a.md](current-a.md) and
  [current-b.md](current-b.md). It does not replace any of the historical 451 rows.

The spec comparison pins were corrected without changing the validator or
the baseline; the unchanged baseline reproduces byte for byte.
The staging candidate's Windows and Ubuntu hosted TypeScript and
CODEOWNERS/template checks passed. See [the qualification record](https://github.com/gyldlab/keld/pull/1472#issuecomment-7716913730).
The earlier combined native qualification retains its original attribution;
it is not a fresh full run at the documentation and test-harness-only follow-up.

Independent review and protected provenance/VeriSentry clearance remain open.
This current path census does not transfer historical owner assignments to the
new diff or grant permission to merge. Verify the final base/head and actual
required decisions before relying on it.

### Follow-up staging security-check checkpoint (2026-12-15)

The preceding checkpoint at `906e05cabea57c4e3c8cd6f33bad66f083151e64` remains immutable historical evidence.
The published follow-up head is
[`fd48cb38e7a4cc4de77ca591f901180084a8947c`](https://github.com/gyldlab/keld/commit/fd48cb38e7a4cc4de77ca591f901180084a8947c), with the
same main base `acd4f3e5ec31245a0225459bdd293b951d0438b3`.

- Exact tree: `6b4baa0c960f6e4803fdd1b88c5e7a6a95a8f418`.
- The complete ordered set of 481 paths is **unchanged**, SHA-256 `c451bad110951949f28b9d2b46d98eda16d57922b7faf51c29a5c86b83b1b642`.
- The new raw, no-rename, unabbreviated diff SHA-256 is `da1606f878dcf7985ae460fca9c3b6c0a5c31d7e821355732f605040c8d6fdb5`.
- Only three Core dialog test files changed since the earlier staging head;
  production code, baseline, validator and the 451 original historical rows
  remain unchanged.
- Existing custody/publication test-only changes retain original tests
  and strengthen operation-sequence assertions. Focused Core tests 17/17
  and warning-denied Clippy passed locally.
- The current-head CodeQL check
  [reports zero new alerts](https://github.com/gyldlab/keld/runs/152117110168).
  Hosted Ubuntu and Windows Rust checks, both platform TypeScript checks and
  CODEOWNERS/templates passed. None of these are independent code-owner or
  security approvals.

Protected CI provenance and VeriSentry remain blocked. A security reviewer
must independently disposition the historical 33 test-fixture annotations
and the entire final implementation diff under existing authority.
This review inventory neither transfers ownership nor approves merging.

### Historical immutable source and coverage receipts


- Repository: `gyldlab/keld`; target base: `f49bc07e16ffb64c7060bc47b05ad755bd2ae4b9`; #1472 feature head: `aac5060602aceb63f521bcaf9164d2a6b6337979`, confirmed with GitHub PR metadata at census time (2026-11-11).
- GitHub paginated `list_pr_changed_filenames`: **451 unique paths**; 451 matching `fetch_pr_patch` file records. Of those, **374 contain patch hunks and 77 have no patch returned**. Do not infer the omitted patch content.
- GitHub unified `get_pr_diff` returned **HTTP 406**, explicitly refusing more than 300 changed files. This is a full **path census**, not a complete readable unified patch. Before approving any stage, reviewers must obtain the actual immutable stage diff, including the paths with missing source hunks.
- Root `.github/CODEOWNERS` at this base has 18 owner patterns, matching **40 distinct changed paths** in this
  source. The separate default-main `.github/workflows/ci-provenance.yml` CI-authority rule matches the **16
  identified inputs** in [#1473's proposed trust
  plan](https://github.com/gyldlab/keld/blob/e0c0c8db863098f63aa6f6d4e6f80bd2a0b083b9/docs/specs/gh1404-ci-trust-integration-plan.md):
  **5 overlap** CODEOWNERS and **11 are CI-authority-only**, giving **51 unique paths** needing at least one of the
  two authority reviews.
- This file is an audit of the source candidate; the 451 rows below are **never evidence of a passing CI gate**. Source changes to any protected input must be authorized and executed by its designated owner, and the resulting stage must be re-enumerated against the *actual* immutable main base/head after every predecessor lands.
