# Spec: Incremental CI for tested pull requests

- Status: implementing
- Tracker: KEL-313
- Owner: Monish Khandelwal
- Updated: 2026-12-29
- Pin: ef0e0ea288004ce0708810b99ae7e2e64d54dd7d

## 1. Goal & non-goals

Run fresh checks for the changes a pull request introduces into its base.
Use one package selection for each tested merge. Keep security checks and native test evidence.
Reuse a verified successful comparison when independent changes permit it.
Select exact cases only for reviewed test inputs. Keep build caches separate from pass evidence.

## 2. Spec refs

[KEL-81](kel81-ci-change-routing.md) owns applicability and fallback.
The [CI playbook](../../.agents/ci.md) owns required checks.

## 3. Acceptance criteria

### AC-1: Bind the candidate

- **Given:** A pull request and a base that advanced independently.
- **When:** The checked-out merge matches the event and both ordered parents.
- **Then:** Select changes from the base to the merge. Include merge resolutions. Exclude base-only changes.
- **Negative control:**
  - **Single fault:** Compare the base to the source branch.
  - **At-risk precondition:** Only the base adds a workflow. The feature changes prose.
  - **Expected RED:** The docs-only assertion detects a Rust job.

### AC-12: Preserve changes to main after the event

- **Given:** The tested merge uses a newer main commit than the event records.
- **When:** The router verifies the advance under D-1.
- **Then:** Classify the event base through the tested merge. Keep intervening main edits and merge resolutions. Disable test focus and reuse.
- **Negative control:**
  - **Single fault:** Compare only the newer main commit with the tested merge.
  - **At-risk precondition:** Main changes Rust. The PR changes prose.
  - **Expected RED:** The Rust package assertion fails.

### AC-3: Preserve conservative fallback

- **Given:** Changed reader code, unknown ownership, missing history, or uncertain filesystem membership.
- **When:** The router classifies the candidate.
- **Then:** Every possibly affected existing lane remains selected. Malformed authority fails before outputs are published.
- **Negative control:**
  - **Single fault:** Use a preview with reversed parents.
  - **At-risk precondition:** The preview tree contains only a prose change.
  - **Expected RED:** The broad-route assertion fails.

### AC-4: Reconcile exact native outcomes

- **Given:** Native Nextest discovery, the invocation's process status, and its JUnit report.
- **When:** The adapter produces execution evidence.
- **Then:** Every selected executable ID has exactly one successful outcome. Missing, extra, duplicate, failed, or skipped selected IDs fail.
- **Negative control:**
  - **Single fault:** Remove one outcome while preserving reported totals.
  - **At-risk precondition:** The original invocation contains that selected ID.
  - **Expected RED:** Exact-ID reconciliation rejects the report.

### AC-5: Keep completion and exclusions distinct

- **Given:** Ignored or filtered cases, a legitimately empty package, or a failed native process.
- **When:** The adapter classifies outcomes.
- **Then:** Ignored and filtered cases remain separate. Empty execution requires explicit permission. Native failure cannot become success.
- **Negative control:**
  - **Single fault:** Supply a nonzero process status with otherwise passing outcomes.
  - **At-risk precondition:** Every expected case appears in the report.
  - **Expected RED:** The adapter refuses successful completion evidence.

### AC-9: Keep test readers separate from compiled dependencies

- **Given:** An existing source file changes in a leaf crate.
- **When:** CLI integration tests scan that file.
- **Then:** Run the leaf, its Cargo dependents and the CLI tests. Expand changed CLI code independently.
- **Negative control:**
  - **Single fault:** Treat the scan as a change to the CLI library.
  - **At-risk precondition:** Only the updater helper changes.
  - **Expected RED:** The package assertion detects an unrelated Host selection.

### AC-7: Require compatible completed evidence for reuse

- **Given:** A successful first attempt on the previous source of the same PR.
- **When:** The verified merge base stays unchanged and the earlier edits preserve input ownership.
- **Then:** Keep all compilation and security checks. Reuse only matching original native test results.
- **Negative control:**
  - **Single fault:** The required aggregate job was skipped.
  - **At-risk precondition:** The provider reports overall success.
  - **Expected RED:** The two-commit test detects a missing first target.

### AC-10: Preserve focused execution evidence

- **Given:** A change to a reviewed test file.
- **When:** Native discovery confirms its target and case inventory.
- **Then:** Run its selected cases and all registered reader tests. Verify the exact JUnit outcomes.
- **Negative control:**
  - **Single fault:** Fail the selected test.
  - **At-risk precondition:** The reader still passes.
  - **Expected RED:** The workflow must return the failing status and publish no success.

### AC-11: Restore shared dependency builds

- **Given:** A macOS GUI shard.
- **When:** The runner restores Rust dependencies.
- **Then:** Use the native check key and prohibit writes from shards.
- **Negative control:**
  - **Single fault:** Enable saving in a GUI job.
  - **At-risk precondition:** The key still matches.
  - **Expected RED:** Workflow security rejects the changed cache writer.

## 4. Design

No boundary change.

### D-1: Reuse existing owners

FACT: At the pin, `tools/ci_changes.sh:1084` compares the PR base with the source head.
This includes changes that the source lacks and misses changes made during merge.
The router must compare the base with the checked-out event commit after verifying both parents.
A missing parent or unexpected checkout selects all lanes. Push events keep the before-to-after comparison.

For AC-12, require the PR merge ref and the exact event checkout.
Require two parents in order, the fetched `origin/main` tip and the event source.
Require the event base on that tip's first-parent chain.
Compare the event base, the tip and the tested merge.
Accept only regular files with unchanged paths and modes in all three trees.
Reject any file changed on both legs.

Allow only ASCII letters, digits and `._@-` in path components.
Reject `.`, `..` and any spelling of `.git` regardless of case.
Reject file or directory paths that collide after ASCII case folding.
Reject paths that Python's `ntpath.isreserved` flags.
If that function is unavailable or any check fails, select all lanes.

### D-2: Separate dependency kinds

FACT: The source scan belongs to CLI tests. See `crates/keld-cli/tests/channel_table_scan.rs:9`.
FACT: Host uses CLI as a development dependency. See `crates/keld-host/Cargo.toml:32`.
Select each actual Cargo change and its reverse dependencies.
Add a package that reads the changed source only in tests without expanding that read.
Run each Ubuntu fuzz check with its owning package.
Keep all native platforms for source changes. Preserve separate documentation rules and conservative fallback.

### D-3: Native outcomes

Use the selected packages for fresh Nextest runs. Verify discovered cases against their actual results.
Keep the independent macOS GUI inventory and required aggregate.
The input registry lists the reviewed Update, Runtime and IPC tests and standalone Cargo integration binaries.
Run the full workspace when a diff changes `handover_quit_deadline.rs`, including mixed diffs.
An unregistered runtime reader can read that file from a package outside Core's Cargo reverse dependencies.
Before narrowing this route, independently verify cross-tree reader coverage.
Compare full and focused Core cases and both CLI readers on the same tree across all three platforms.
A PR with other edits keeps package coverage. A test-only edit does not change a library consumed by other crates.
Keep the CLI source scanners. Missing required cases fail. Inventory drift runs the whole affected target.
Use native Nextest discovery to check the exact filter before execution. Emit verified outcomes in the job log.

### D-4: Reuse is an explicit admission state

On synchronize, query the public GitHub API for the previous source. Require a successful first attempt within 24 hours.
Require the same PR, repository, base ref and base commit. Require the previous source to be an ancestor of the new source. Verify the original merge parents and reconstructed tree.
Require CI required and the three native jobs to succeed. Each must identify the same run, attempt and source.
Missing metadata, changed history or an unavailable comparison retains fresh execution.

Retain current compilation and discovery on every platform. Limit reuse to reviewed deterministic IPC byte-vector integration tests.
Reject prior executable edits outside reviewed inputs or beyond numeric substitutions in those files.
Compare the base against the reviewed IPC tests, production dependencies and configuration recorded in the registry.
Changes to those inputs disable reuse until independent review updates the pinned commit.
Require fresh original job metadata for each omitted test target. Never forward an earlier reuse as fresh.
Check the same target source, tracked compiler inputs, base, inventory, toolchain, resolved Cargo features, runner image and architecture.
Verify each fresh result against JUnit before recording a fresh target digest. Reconcile all required reader identities on ordinary runs too.
Keep the full PR policy and security comparison. Missing inventory pins widen selection. Only explicit platforms can exclude a target.
Build caches never provide a verdict. The three Mac shards read the protected check cache without writing.

GitHub references for the run identity and results, retrieved 2026-12-19:
[Workflow syntax](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax),
[workflow runs](https://docs.github.com/en/rest/actions/workflow-runs) and
[workflow jobs](https://docs.github.com/en/rest/actions/workflow-jobs).

## 5. Boundaries

The workflow and router own scheduling. No product or permission changes.
Keep direct workspace commands available. Unknown inputs must retain broad coverage.

## 6. Tasks

### T-5: Route the tested merge and remove duplicate execution

- **Blocked by:** none

Verify AC-1, AC-3, AC-4, AC-5, AC-9 and AC-12, including their negative controls.
Retire the experimental planner, comparison jobs and reuse commands.

### T-6: Verify incremental execution

- **Blocked by:** T-5

Verify AC-7, AC-10 and AC-11. Compare a successful follow-up with failed and cancelled controls.

## 7. Test plan & evidence

Run `just ci-router-test` for the event comparison and dependency contracts.
Run `just ci-validation-native-test` for fresh success, failure and missing evidence.
Run `just hygiene`, workflow lint and `just ci`. Verify the exact hosted head before landing.

## 8. Review gates triggered

None of the five product review gates apply. Shared CI requires independent review.

## 9. Perf impact

No product runtime changes. Compare selected jobs and commands separately from elapsed time.

## 10. Open questions, blockers & unknowns

### U-1: Native evidence coverage

UNKNOWN: Hosted results for the revised workflow on all three operating systems.
Require a reviewed base containing the workflow before relying on prior successes. Confirm a cache restore and the selected targets on hosted runners.

### U-2: Filesystem limits

UNKNOWN: Whether Windows 8.3 aliases or filesystem path limits affect an admitted checkout.
Verify the checkout on each affected filesystem before claiming that its paths are distinct and usable.
