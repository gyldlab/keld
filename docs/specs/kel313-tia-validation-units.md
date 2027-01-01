# Spec: Incremental CI for tested pull requests

- Status: implementing
- Tracker: KEL-313
- Owner: Monish Khandelwal
- Updated: 2027-01-01
- Pin: ef0e0ea288004ce0708810b99ae7e2e64d54dd7d

## 1. Goal & non-goals

Run fresh checks for the changes a pull request introduces into its base.
Use one package selection for each tested merge. Keep security checks and native test evidence.
Every selected test runs fresh. Skipped work comes only from routing. Build caches are never pass evidence.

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

### AC-12: Route only the pull request when main advances

- **Given:** The tested merge uses a newer main commit than the event records.
- **When:** The first parent of the tested merge is on the first-parent chain of `origin/main`.
- **Then:** Classify that parent through the tested merge. Keep merge resolutions. Exclude changes that only main made.
- **Negative control:**
  - **Single fault:** Require the event base to equal the merge parent.
  - **At-risk precondition:** Main changes Rust and adds a file. The PR changes prose.
  - **Expected RED:** The docs-only assertion detects a Rust job.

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

For AC-12, GitHub can report a base older than the first parent of the merge that it built.
Compare the merge with that parent. Accept a parent other than the event base only for a pull request
into `main`, and only when the parent is on the first-parent chain of the fetched `origin/main`.
Any other merge selects all lanes.
The changes that main made are not lost. `.github/workflows/ci.yml` runs every main push in its own
concurrency group, over that push's own before-to-after range.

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
The input registry lists the CLI tests that read the whole tree. A missing required case fails the receipt.
Run the full workspace when a diff changes `handover_quit_deadline.rs`, including mixed diffs.
An unregistered runtime reader can read that file from a package outside Core's Cargo reverse dependencies.
Before narrowing this route, independently verify cross-tree reader coverage.
Compare the Core cases and both CLI readers on the same tree across all three platforms.

### D-4: No result reuse or test focus

Reuse of earlier test results and single-file test focus were removed on 2027-01-01 (#1627).
Reuse was limited to two IPC tests and depended on a hand-updated review commit, so changes to shared IPC code disabled it.
Focus matched 2 of the 306 latest merged pull requests, both in December 2026.
Do not add either back without a measurement that shows the saving.

### D-5: macOS tooling contracts

The macOS job runs the router contracts with system Bash only when the router selects the workspace lane.
Edits to the router, its tests, `justfile`, workflows and unknown paths select that lane.
The Ubuntu job runs the same contracts for every event. The native check matrix owns macOS doctests when it selects macOS.
The three Mac shards read the protected check cache without writing.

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

Verify AC-11 and AC-12 on hosted runners. Compare a prose-only pull request before and after main advances.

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
Confirm a cache restore and the selected targets on hosted runners.
