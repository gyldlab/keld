# Spec: CI validation units and execution evidence

- Status: implementing
- Tracker: KEL-313
- Owner: Monish Khandelwal
- Updated: 2026-12-16
- Pin: 6906db678d3088c7bc8082dc596c54fde089f230

## 1. Goal & non-goals

Each candidate should execute only invalidated validation obligations.
The current candidate must retain complete evidence for every applicable obligation.
Monish authorized production implementation of the reviewed TIA design on 5 December 2026.
Qualification precedes each new exclusion or reuse rule.

Non-goals:

- Change product behavior, permissions, wire formats, or native acceptance criteria.
- Optimize provider queue time or claim an unmeasured 1000x improvement.
- Replace Cargo, Nextest, Bun, or the existing input registry.
- Infer general function dependencies from filenames or historical coverage alone.
- Adopt unreviewed changes from another worktree.

## 2. Spec refs

- [KEL-81 routing](kel81-ci-change-routing.md) owns required workflows and conservative applicability.
- [CI playbook](../../.agents/ci.md) owns aggregate checks and routing verification.
- [Testing playbook](../../.agents/testing.md) owns independent oracles and native evidence.
- FACT: `tools/ci_inputs.py:149` owns reviewed input edges and conservative fallback.
- FACT: `tools/ci_local.py:78` currently admits whole Just recipes.
- FACT: `tools/ci_required.sh:128` constrains the current operating-system matrix.
- FACT: `tools/ci_changes.sh:865` promotes changed crate files into package roots.

## 3. Acceptance criteria

### AC-1: Bind the candidate

- **Given:** An actual checkout, comparison identity, and current metadata.
- **When:** The planner considers narrowing execution.
- **Then:** The plan binds those inputs to the actual tested tree. Unproved identity retains conservative execution.
- **Negative control:**
  - **Single fault:** Associate another checkout with the comparison.
  - **At-risk precondition:** A known test input otherwise qualifies for narrowing.
  - **Expected RED:** The precise plan is refused or conservatively widened.

### AC-2: Preserve typed obligations

- **Given:** A reviewed whole-file test input with all compiled and resource-reader owners accounted for.
- **When:** Its membership and ownership guards remain valid across the comparison.
- **Then:** The plan retains its native test target, compilation checks, and relevant reader targets separately.
- **Negative control:**
  - **Single fault:** Remove one required reader or native target from the plan.
  - **At-risk precondition:** The changed file belongs to the admitted family.
  - **Expected RED:** Independent expected-unit reconciliation rejects the incomplete plan.

### AC-3: Preserve conservative fallback

- **Given:** Changed guards, reader drift, unknown ownership, missing history, or uncertain filesystem membership.
- **When:** The router classifies the candidate.
- **Then:** Every possibly affected existing lane remains selected. Malformed authority fails before outputs are published.
- **Negative control:**
  - **Single fault:** Retain a narrow plan after changing its module guard.
  - **At-risk precondition:** Other inputs would qualify for the narrow family.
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

### AC-6: Share execution semantics

- **Given:** A valid plan and the same native configuration.
- **When:** Local or hosted execution consumes that plan.
- **Then:** Both preserve its target selection and prerequisites. Direct full-assurance commands retain their complete scope.
- **Negative control:**
  - **Single fault:** Replace the selected package arguments with workspace execution.
  - **At-risk precondition:** The plan contains fewer packages than the workspace.
  - **Expected RED:** The executor's independent command-contract assertion fails.

### AC-7: Require compatible completed evidence for reuse

- **Given:** An original complete successful unit receipt and a current candidate.
- **When:** A qualified compatibility verifier considers reuse.
- **Then:** It verifies the unit's full relevant inputs, membership, configuration, platform, origin, and applicable freshness.
- **Negative control:**
  - **Single fault:** Change one relevant input while retaining the old receipt.
  - **At-risk precondition:** All other identity fields remain compatible.
  - **Expected RED:** The unit requires fresh execution.

### AC-8: Load planner metadata once

- **Given:** One router invocation with multiple paths and reverse consumers.
- **When:** The router derives ownership and target information.
- **Then:** It loads validated metadata once in the owning shell and preserves the previous routing output.
- **Negative control:**
  - **Single fault:** Remove parent-shell metadata initialization.
  - **At-risk precondition:** Ownership queries execute through command substitutions.
  - **Expected RED:** An independent process counter detects repeated metadata invocations.

## 4. Design

### D-1: Reuse existing owners

The input registry owns reviewed relationships. The router owns applicability.
Native tools own target and test discovery. A small adapter reconciles their actual outcomes.
The aggregate owns the current candidate's verdict.
The plan represents validation units before constructing jobs or shards.

No product ownership, crash domain, principal, permission, or wire boundary changes.
The implementation uses standard-library tooling and existing native executables.
An unknown or unsupported unit keeps its current conservative execution.

### D-2: Separate dependency kinds

Production, compiler, test-helper, fixture, generated-input, and source-reader edges remain distinct.
A whole-file test contract names every incoming owner and applicable native platform.
Changed module ancestry, manifests, features, readers, or routing authority invalidate its narrowing proof.
Mixed production/test files remain broad until a changed-item boundary is independently qualified.
Historical coverage alone cannot prove the absence of an edge.

### D-3: Native outcomes precede reuse

Nextest JSON supplies the expected binary and case identities.
The same invocation's JUnit report supplies actual outcomes.
The adapter preserves process failure independently of report content.
Each invocation retains separate artifacts before another package can overwrite them.
Partition membership digests alone do not prove execution.

FACT: Nextest documents machine-readable discovery and JUnit reporting.
Sources: <https://nexte.st/docs/machine-readable/list/> and <https://nexte.st/docs/machine-readable/junit/>, retrieved 2026-12-05.
The JUnit documentation states: "Every test binary forms a single `<testsuite>`. Every test forms a single `<testcase>`."
The installed pin requires a harmless native fixture before adapter qualification.

The initial adapter supports Nextest 0.9.149 ordinary, nonignored tests.
Benchmark cases, setup scripts, executing ignored tests, and successful retries remain unsupported.
Unsupported native report shapes fail before a success receipt is written.
Each receipt marks cross-commit reuse inadmissible.
Dirty local state is recorded and checked again after execution; this is not a hermetic input snapshot.

### D-4: Reuse is an explicit later admission state

Execution receipts preserve the original tested revision and run identity.
A current verifier may accept qualified compatible evidence without relabelling historical execution as fresh.
Prior failure, cancellation, missing outcomes, changed membership, or unproved compatibility requires execution.
Runtime fingerprints do not replace complete input relationships.
Checked-in reader-byte digests remain retired.

Live checks retain their own inputs and freshness rules.
FACT: `tools/ci-inputs.json:588` identifies live records, history, ancestry, and mutable advisory inputs.
No initial outcome receipt alone authorizes cross-commit reuse.

### D-5: Deliver the foundation before exclusions

The initial production change loads router metadata once without changing its selection.
The planner is callable through `just ci-validation-plan`; it reports Rust Nextest units only.
All initial family and reader ownership records remain unresolved.
Their targets are diagnostic candidates; current package execution remains authoritative.
The existing router contract entry point runs the plan, receipt, and invocation tests on hosted CI.

On a clean checkout, the operator supplies the actual base and tested commit:

```sh
just ci-validation-plan --base "$BASE_SHA" --tested "$TESTED_SHA" --event push
just ci-validation-run --package keld-cli --test error_registry
```

For a PR plan, use `--event pull_request --source-head "$SOURCE_HEAD_SHA"`.
The tested commit must have exactly the ordered base and source parents.
The native runner accepts explicit workspace, package, target, filter, and hash/count/slice partition selections.
Use `--locked` to require an up-to-date lockfile in discovery and execution.
Use `--serial` to preserve the existing one-thread, zero-retry native execution and pass-status output.
Neither option changes required CI selection.
Linux GUI execution requires `--xvfb`. Direct `just test` retains its current full scope.
An explicit output directory must be fresh. Put it outside the checkout, or choose a path inside the checkout that its
`.gitignore` ignores and that is outside every reader root.
Omitting it allocates a fresh directory under `target/ci-validation`.
Use the default local output directory unless you need to save the receipt elsewhere.
On POSIX, an external destination must support an atomic move that refuses replacement or hard links.
If neither is available, receipt publication fails without overwriting an existing file or exposing a partial receipt.

Candidate checks reject index hints that can conceal tracked changes.
Unresolved or unavailable diagnostic owners cannot add requirements to a valid current fallback.
Native failure status survives a failure to write the failure artifact.
Input comparisons accept ordered fresh observation sequences; results stay advisory.
TOML path strings preserve Unicode scalar values and escape prohibited control characters.

## 5. Boundaries

- Implement in: existing CI input/router/executor owners, adjacent plan/outcome adapters, their tests, and native reporting configuration.
- Integrate hosted steps and validators only after shared-writer sequencing is reconciled.
- Must not touch: product crates, dependency versions, runtime permissions, accepted native assertions, or foreign worktrees.

## 6. Tasks

### T-1: Establish the plan and outcome contract

- **Blocked by:** none

Implement typed units, strict native outcome reconciliation, and their independent controls.
Bind the actual candidate and retain conservative unsupported-unit behavior.
Correct metadata ownership without changing selection.

### T-2: Integrate local and hosted execution

- **Blocked by:** T-1, B-1

Use one qualified plan at execution and admission boundaries.
Preserve exact failure propagation and current required checks.
Retain complete invocation evidence and direct full-assurance commands.

### T-3: Enable bounded target and platform precision

- **Blocked by:** T-2

Qualify whole-file families represented by PR1616 and the Runtime macOS test helper.
Bind each owner to exact per-platform Nextest case identities, ignored disposition and full
target inventory; bind each raw reader to required active cases. Pin the complete guard
inventory so changes merged before a later family edit also invalidate ownership. Keep
PR1614's mixed source file conservative.

### T-4: Enable qualified completed-result reuse

- **Blocked by:** T-3

Qualify one complete input/environment family and accepted execution origin.
Verify consecutive review-fix pushes (including in-flight CI), identical-tree commits,
rebases, stack sync, changed bases/membership, and prior failure/cancellation.
Construct native jobs only for units requiring execution; retain live checks and
a current-candidate verdict.

## 7. Test plan & evidence

AC-1 through AC-3 use actual temporary Git histories and independently specified expected units. AC-4 and AC-5 use exact native-format fixtures
and a small real Nextest project. `just ci-validation-native-test` runs the dependency-free temporary project on the actual host. The oracle
compares the exact six ordinary library test names against three disjoint slices, keeps the ignored case separate, checks the separate
integration target, and preserves a native failure. The fixture is opt-in and does not replace product qualification or enable receipt reuse.
`just ci-evidence` uses the existing local gate selection and scheduling. When its ordinary Rust test gate is selected, the native adapter runs
the full workspace with the existing CI profile and Linux virtual display, retaining per-invocation evidence. The other gates, default `just ci`,
`just ci-full`, and direct `just test` are unchanged. This opt-in local path does not implement hosted plan admission or new test exclusions. An
explicit comparison observation also records the current plan in the native receipt. Use the full-workspace adapter with `--compare-base`,
`--compare-tested`, and `--compare-event`. For a pull request, supply `--compare-source-head` as well. The adapter requires a clean checkout and
binds the plan hash to the receipt. This mode runs the full workspace. It does not use the plan to omit work or admit past results. The same
explicit comparison options can be passed to `just ci-evidence`. Its ordinary test gate must be selected; it refuses a comparison observation if
that gate is not selected. All other local gates and their ordering remain unchanged. The native fixture compares a fresh full run with a fresh
target run after one ordinary test edit. Both runs execute on the same candidate. The older receipt remains inadmissible for reuse. `just
ci-validation-observe` accepts the same explicit comparison options and an optional `--xvfb` on Linux. It executes a fresh full workspace first
and then the existing router's whole-package units for the native OS. The experiment retains separate receipts and compares the package's exact
binary, passing and ignored identities against the full run. Feature-induced inventory differences stop the experiment; matching inventories do
not establish identical feature sets, binaries or behavior. A failure preserves its exit status. The advisory observation records actual case
counts and phase timings, not an admission verdict, omitted checks or reusable results. OS labels describe routing, not equivalence to a
particular hosted image or architecture. Full execution is retained and the observation adds work, so it is not itself a production speedup.
Full-first execution also warms the Cargo cache; phase timings are not isolated A/B estimates. For local development, `python3 -B
tools/typescript_full.py --jobs 2` (use `python` on Windows) runs all three frozen installs serially, then complete per-package typechecks and
tests with bounded concurrency. The default is one worker. The new log directory records each attempted command, exit code, and elapsed time; a
failed phase prevents dependent phases in that package and does not convert other packages' results into success. When workers observe an
interruption, they stop new phases and report nonzero. On POSIX, interruption observed before phase completion signals the owned process group
and reaps its leader. On Windows, the runner terminates and reaps active direct children. The cooperative stop can race with a child launch.
Cleanup of all descendants is not guaranteed. This convenience command has no required-check authority. Existing `just typescript`, local
CI, and hosted commands remain unchanged. Local warm comparisons showed lower elapsed time with three workers, but higher observed child CPU on
Linux ARM64. A later two-worker macOS run also failed a KIPC test; the serial fallback passed. There is no qualified production-default
scheduling or aggregate compute savings claim. `just ci-validation-execute` runs the current existing-router ordinary whole-package plan directly
on the native platform, without the extra full-workspace observation. It recomputes the plan from the clean candidate, checks its selected
package names against the preserved router output, retains router order, and reconciles fresh native receipts for every selected package. It
refuses an inapplicable or narrowed plan and emits no completion report after a failed invocation. Linux host-package execution retains its
virtual-display prerequisite. The macOS host package remains whole, including its GUI binary; this is not yet the split hosted lane. The existing
workflow, separate acceptance lanes and required checks are unchanged. The report has no required-check authority and cannot authorize
cross-commit reuse. The native fixture checks that the selected package executes without an extra full workspace run, binds the report to the
candidate plan and receipt, and preserves the native failure status. Two native parity fixtures also exercise the existing command shapes on an
independent arithmetic workspace. An empty package produces zero selected and zero passing cases only with the explicit native no-tests policy. A
full run of thirteen cases is compared with fresh ordinary and separate three-slice executions; every full-run identity must appear exactly once,
and both distinct ignored cases remain separate. This qualifies receipt handling, not the product GUI binary or a new selection rule. `just
ci-validation-execute --hosted-ordinary` executes the existing ordinary hosted command layout fresh on the native platform. The explicit existing
`KELD_TIA_*` route values must match the recomputed candidate plan exactly. The observer and executor use one ordinary command specification. On
macOS, the existing separate host GUI binary remains undiscovered and uncompleted in the ordinary receipt; it is never reported as a passing
case. The mandatory hosted `check` job retains the complete existing package route on every native platform. Native failures keep their original
status. Passing native tests are necessary but not sufficient: the job also requires fresh, reconciled receipts. It
does not dispatch reviewed target units or let a target plan replace required package execution. The reviewed target executor is a local
developer path only; it grants no required-check authority.

Before local exact-case target execution, the executor performs a fresh, unfiltered `cargo nextest list` for every reviewed target. It binds the
complete suite and case inventory, selected/ignored/filtered identities, platform, Nextest version and `ci` profile to a reviewed per-platform
inventory digest. Only an exact match permits the subsequent exact `test(=...)` filter. Complete inventory with active-case drift falls back to
the existing full-package route before any target executes. Failed or incomplete discovery stops execution before dispatch. A reviewed active
case becoming ignored, a new ignored target case, or a missing reviewed case is a hard refusal. This prevents hidden new tests and ignored-test
drift from being reported as target success.

Reviewed-target execution retains `--no-tests=fail`. Whole-package execution permits an explicitly recorded empty package (`--no-tests=pass`).
The Ubuntu host Xvfb prerequisite remains. Local macOS whole-package execution includes the separate GUI binary. Only hosted-ordinary package execution excludes that
binary. Evidence stays under runner temporary storage, not restored Cargo cache. The native adapter fixture suite also runs in each Ubuntu, macOS and Windows `check` matrix
leg; it qualifies the receipt and command adapter without replacing product package tests. The required job still owns process exit; no receipt
grants required-check authority or admits reuse. The current PR changes the ownership registry itself, so its candidate cannot qualify new
precision and remains on the full-package fallback. Use `just ci-validation-qualify target FULL_RECEIPT_DIR TARGET_RECEIPT_DIR` to independently
reconcile the retained native reports with their recorded Git tree and compare one unfiltered ordinary package target with its full-package
projection. The current real `keld-compat` macOS observation contains 110 full and 57 library cases; the exact target identities match. This does
not prove the other 53 cases unaffected by a change. `just ci-validation-qualify inputs EARLIER_DIR LATER_DIR` compares recorded tool/platform
contexts, selections, suite identities and actual tracked revision changes. Even identical observations require fresh execution until the origin,
full transitive inputs, features, generated inputs and relevant environment are qualified. Neither mode admits reuse. `just ci-validation-run
--locked -p PACKAGE --record-build-inputs` additionally records test executable digests and regular tracked source inputs from actual Rust
compiler dependency files, before and after fresh execution. Unknown or unsupported dependency records remain explicit; external/generated
inputs, environment values, linked dependency closure and runtime readers are not proved. The report never treats the absence of a recorded edge
as independence. Input comparison reports observed changed-file matches and actual binary/input differences when both receipts contain these
records. Hosted package observations share one digest-bound tracked-path census per job; the census is captured between candidate identity checks
and reused for each package's before/after compiler-input observation. Discovery and outcomes remain fresh per package. The advisory GitHub-run
observer reads the PR base/head SHAs from their nested API objects and keeps the logged merge checkout as the tested candidate; it rejects a run
whose source head no longer matches the PR. `--build-once` is an opt-in fresh execution experiment for clean, locked, unfiltered ordinary
selections. It generates new Cargo and Nextest binary metadata in the invocation's exclusively allocated evidence directory. It builds once,
checks native inventory and actual binary membership, executes every selected case fresh, and verifies the recorded artifacts and inputs. It
never accepts old build metadata or historical test outcomes as input. The default and existing hosted commands remain unchanged. The warm macOS
library experiment showed a modest median improvement and an expensive first metadata load; adoption as a default is not qualified by those
samples. The explicit local package-plan executor accepts the same evidence option and build-once option. The latter is not qualified for
hosted-ordinary execution; Linux packages needing Xvfb keep their existing native compilation commands. The aggregate identifies the actual
preparation mode for each fresh receipt. The opt-in hosted observer compares the candidate plan with the existing ordinary Rust route and
describes the existing command vectors. Its `--evidence-dir` mode reads a completed PR attempt's saved API metadata and ordinary job logs from
the actual clean merge checkout. Supply job logs in `gh run view --log` format: job name, tab, step name, tab, timestamp, space, message.
The checkout step must record the commit after `git log -1 --format=%H`. Raw timestamp-only logs do not establish a checkout here.
It compares logged checkout and package identities, native platform membership and summary counts. These logs
are not exact native case receipts or authenticated reuse evidence. The report distinguishes matching, different and unavailable observations. No
workflow condition or required result consumes the report. The ordinary hosted `test` step now retains its literal native package loop and adds
fresh discovery, an isolated Nextest JUnit reporting configuration, per-package reconciliation, and final ordered job receipt coverage. The
pinned Python installer and exact revised step inventory are required by the existing workflow validator; no prior gate or package/OS condition
is removed. A failing native process still fails immediately, including exit 100. If receipt allocation or reconciliation fails, no successful job receipt
is available; independent native checks still run after a receipt-finalization failure, and the job remains failed. Evidence is exclusively allocated beneath the runner temporary
directory, not the Cargo build cache. A zero-case package retains an explicit receipt. The ordinary macOS lane still excludes only its already
separated GUI binary. Normalized, digest-bound package and job receipts are emitted in bounded log records without raw test stdout/stderr. The
observer can reconcile those records to the observed merge checkout, attempt, route, native command and positive compiler-input edges. Historical
logs remain summary-only observations. Neither an exported log nor its recorded environment proves authenticated origin or complete input
closure. No report changes current applicability, admits historical results, or substitutes for the independent native gates. Each reconciliation
uses one strict inventory decode and precomputes the known case/suite identity sets. Local and hosted receipt producers and final independent
verification hash the same in-memory native report bytes they parse; normalized groups can be shared within that verification, not across
invocations. Candidate observation combines the final commit and tree queries in one Git process without removing the existing source checks. The
ordinary discovery and completion phases share their own strict native inventory decode with the compiler-input observer. Completion
independently decodes the retained bytes and re-observes current executable and input bytes; no fingerprint or parsed case set is carried across
independent executions. The planner also retains the complete existing package fallback when a reviewed whole-file target plan qualifies. A
comparison that modifies the ownership registry cannot activate its new review status for that same comparison. An active input category outside
the reviewed Rust owner and reader-unit contracts prevents local target precision. An uncovered changed path with any active input obligation
also retains the package route. The original router outputs remain unchanged. `just ci-validation-execute --local-reviewed-targets` with explicit
comparison identities executes the recomputed qualified local library or integration targets, including registered reader targets, and verifies
their native suite membership and nonempty outcomes. If precision is unavailable, the existing package route runs. `just ci-validation-observe
--local-reviewed-targets` compares the exact fresh target projection with an independently executed complete workspace. These local commands
grant no required-check authority. The explicit full-versus-target experiment also records compiler inputs from the fresh complete execution and
challenges the proposed ownership set against every observed direct reader of the changed files. A missing observed owner, unavailable compiler
observation or inconsistent suite identity prevents a completed target comparison. This is a positive falsification check, not proof that
transitive, external, generated or runtime readers are absent. The hosted loop and default executor retain the existing package scope, including
when the planner describes reviewed targets. No production family is marked reviewed by the executor. Local package aggregation and target
qualification consume the same verified receipt digest and native documents, rather than re-reading them after reconciliation. The
full-versus-routed experiment hashes the plan bytes it parses and still verifies that the retained plan did not change. These changes reduce
repeated verification work, not required test coverage.

The local `just ci-validation-partitions -p PACKAGE --slices N` command prepares one ordinary locked package (or one library or integration
target) with fresh Cargo and Nextest binary metadata. All slices must have complete nonempty disjoint native inventories whose union equals the
full ordinary inventory before execution starts. Every slice executes fresh. Native failure stops the batch with its exit status and no completed
aggregate. The batch checks the recorded candidate, preparation metadata, and observed binary/input bytes; this is not a hermetic input snapshot
or historical test-result reuse. It does not replace the required hosted workflow or qualify the separately scheduled GUI lanes. Its preparation
count describes explicit Cargo/Nextest preparation invocations, not actual compiler subprocesses or runner allocation. Use `just
ci-validation-impact --scenarios PATH_LISTS.json` to join the current Cargo manifest graph and target entrypoints with positive Bun literal
import candidates and declared source-reader relationships. Optional fresh receipt logs add observed Rust compiler inputs and actual passing case
identities, only for the same recorded candidate. This distinguishes a manifest's possible feature/target edges from observed native input edges.
Same-directory literal filename mentions are retained separately from imports: for example, a test can launch a helper as a child process rather
than import it. A text mention alone does not prove module resolution or a runtime call. The scanner uses the pinned Bun transpiler and does not
import application modules. Type-only imports, ambiguous module resolution, generated inputs, dynamic resource reads and function-level flow are
not established. A missing edge never authorizes omission or reuse. AC-6 asserts executed arguments and failure propagation against the same
plan. AC-7 needs compatible and invalidated historical-unit receipts before activation. AC-8 counts metadata process invocations and compares
full router outputs. Run the existing routing, hygiene, formatting, Clippy, and workspace gates. Independent review covers the complete
implementation diff and required-check changes.

### Opt-in local IPC reuse on Apple silicon

Run `python3 -B tools/ci_validation_local_reuse.py --root CHECKOUT --package` from the tool checkout.
Use a clean candidate checkout with an applicable macOS IPC route. Send one JSON object per line on standard input.
Each request supplies `event`, `base` and `tested` with full commit IDs. For `pull_request`, also supply `source_head`
and check out the merge commit with the base and source as its ordered parents. Without `--package`, the command
requests only the two Unicode codec tests. Run the opt-in regression suite with
`KELD_LOCAL_ECHO_ROOT=CHECKOUT python3 -B tools/test_ci_validation_local_reuse.py` on a qualifying push candidate.

The first request runs fresh. A single process can retain its own completed success for up to five minutes.
The local planner checks the tree, base, routed units, reviewed IPC sources and lockfile, platform, toolchain,
profile, binary bytes and discovered membership. It reconciles the original reports before reuse.
In package mode, only `keld-ipc::echo_unicode` can be omitted. Nextest still launches for the remaining cases,
including shutdown tests. The active identities must form a disjoint partition and ignored identities must match.
The summary keeps the original receipt digest separate from the current invocation. A changed or missing receipt
at admission requires fresh execution. A failed request clears the session. Drift during execution invalidates
the result. This experiment cannot supply a required check or authorize hosted result reuse.

### E-1: Source reconciliation

- **Run:** Compare audit baseline `7eef7049` with implementation pin using Git and the current GitHub source.
- **n:** The router, input registry, local executor, aggregate gate, and main workflow.
- **Environment:** Read-only macOS repository and authenticated GitHub reads, 2026-12-05.
- **Limits:** Those CI owners are unchanged. Source comparison does not qualify the new implementation or other operating systems.

FACT: The original implementation pin was `ec34f5bcc52edfd67d84580ab843c92818365914`. The successor branch replays the same CI changes on the
current reachable base.

### E-2: GH1061 consolidation reconciliation

- **Run:** Isolated `just ci-router-test` and `just hygiene` on the preserved seven-file proposal.
- **n:** Both local commands passed. The Rust hygiene suite passed 149 tests.
- **Environment:** macOS ARM64, base `6906db678d3088c7bc8082dc596c54fde089f230`, 2026-12-05.
- **Limits:** Local contracts do not prove integrated hosted execution or runner time budgets.

FACT: The owner directed reconciliation of the pending consolidation proposal. The complete original patch and all seven files remain preserved
with a verified manifest. Independent review found no missing ordinary native OS or package obligation. The proposal retains the native commands
and groups their execution on shared runners. The existing dedicated validation remains authoritative until the integrated candidate passes
review and hosted CI. The proposed allocation reduction is four jobs on a fully selected workflow. UNKNOWN: The actual integrated job durations
and first-attempt success rate.

## 8. Review gates triggered

Unsafe, product public API, permission model, dependency addition, and wire protocol: none initially. CI applicability, execution, evidence, and
aggregate changes require independent review at the exact final tip. Any later dependency addition must be reviewed explicitly.

### T3 complete-target inventory and preflight

The reviewed test-input contract is `keld.rust-test-inputs/v5`; the plan is `keld.ci-validation-plan/v4`. Each family owner binds exact test
identities per native platform, a complete per-platform ignored-test list, and a per-platform full-target inventory digest for the pinned Nextest
version and `ci` profile. The digest covers every test identity and its selected/ignored disposition, not only the narrowed subset. Reader
obligations bind the same complete inventory and ignored-case baseline, as well as required active test identities per platform. A whole-target
reader keeps the entire target selected without discarding any overlapping family inventory obligation. Unrelated active siblings do not prove
that a required reader case executed.

Each family also pins `guard_inventory_sha256`. The digest covers explicit file guards and directory guards. A directory guard binds every
tracked descendant file, including additions and deletions, while excluding the owned family source paths themselves. Explicit missing paths are
represented by a missing sentinel, so a later root/config creation invalidates the pin. The contract file `tools/ci-inputs.json` is excluded to
avoid self-reference and is separately required to be byte-identical between the comparison base and tested commit. The executor compares the
pinned digest against both trees, not only the current diff; a guard change merged in an earlier PR therefore still blocks precision until the
ownership contract is reviewed and repinned. Any guard mismatch or unknown path retains the complete existing package route.

The root `.gitignore` is a guard because candidate cleanliness uses checkout-owned ignore rules only; mutable `.git/info/exclude` and global
excludes must not hide untracked source inputs.

The contract also pins `dependency_packages`, the exact checkout-local Cargo package closure of every owner target. The planner recomputes this
closure from full `cargo metadata --locked --all-features` resolve edges, including dev, build and target-specific edges. Every local package
root in that closure must have a directory guard; a local path dependency outside the checkout is refused. A newly added or removed dependency,
unavailable resolve graph, or missing dependency-root guard invalidates precision. This prevents a later transitive dependency addition from
bypassing the family guard inventory.

A guard-only change invalidates reviewed-target precision; it does not invent new router obligations. The existing router remains authoritative
for whether Rust packages run. If it selects a Rust package lane, the affected owner package runs through the complete package route. A
documentation-only guard change may still select only the existing documentation/hygiene lanes.

Before any narrowed target runs, the executor must independently reconstruct the plan from the committed base/tested comparison and committed
ownership contract. A supplied or altered selection is not an authority. It must discover every planned target, including whole-target reader
obligations. A newly added active case or other active inventory drift selects the complete existing package route before target execution, but
does not suppress a hard refusal in a later target. Failed or incomplete discovery cannot authorize narrowing. A missing reviewed case, a newly
ignored case, or an active reviewed case becoming ignored is a hard refusal. A required reader case becoming ignored or filtered is also a hard
refusal, even when sibling cases remain active. A previously ignored case becoming active requires the full package route.

For local reviewed-target execution, create a fresh target archive without a case filter. Discover and execute that same archive with the same
exact-case filter, or without a filter for a whole-target reader or fully owned integration target. Full inventory and disposition verification
remain required in both cases. Verify the complete native inventory before dispatch, reconcile the selected
cases against the fresh outcome report, and bind the archive digest to the receipt. Recheck the archive and checkout identity after execution.
These checks do not establish a hermetic source or runtime snapshot. No partial target run may be reported as a successful complete plan.

The hosted ordinary CI job retains its complete existing package scope. Reviewed-target execution remains a local fresh-execution qualification
path until a separately approved trusted-base policy and authenticated evidence path exist. It grants no required-check authority and no
result-reuse admission.

Retained ordinary run 47691069179 (tested merge `ffd0c9e65ccc5251e82f96fb3fe431e239b339a7`,
ordered base/source parents `9e0f5394fe53c1e1ff97481f073fa7fa762bb1d8` and
`93cbc69531af842137bdc56dc6773dab0ceafff9`) reconciled original inventories in jobs
146213723776 (Ubuntu), 146213723838 (Windows), 146213723864 (macOS): Core 221/230/267,
Windows Update 309, Runtime ten, error_registry nine/OS, channel_table_scan sixteen/OS.
Both reader targets had no ignored cases. All 27 channel-table and three error-registry
required outcomes were present.

Main `cc10bf659ab1958c11d8e868ce8b3f118f2f58d9`, run 49022896691, refreshes the 11 inventories
and 30 required reader outcomes: Update 311, error_registry ten/OS, seven unchanged digests,
all ignored identities unchanged. Run 49029423237 confirms 11 target pins and 30 reader outcomes
on the rebased candidate. Guard pins bind the updated tree. Logs remain non-authorizing
observations; ownership unresolved, hosted precision and reuse inactive.

## 9. Perf impact

Product runtime budgets do not change. Measure execution counts, active runner work, native job launches, and planner/verifier overhead
separately. Exclude provider waiting. Count each avoided execution once. `observed_runner_active_wall_seconds` is the union of observed runner
intervals per attempt, excluding idle gaps. It is not summed runner execution, a critical path, billed minutes, or processor time. The offline
measurement record includes failed attempts. A 1000x claim requires comparable complete traces with at most 0.1 percent residual work, including
overhead. The closest observed GH1061 pair is run 47538916878 at db4aef0f (30 jobs, four failures, 1,121 seconds runner-active wall) and run
47542222753 at 85304d38 (26 jobs, all successful, 1,308 seconds runner-active wall). The job count fell by four (13.3 percent), but observed
runner-active wall increased by 187 seconds. These are not identical source/runner attempts and do not establish a causal speedup. In that pair,
macOS allocations fell from nine to six and Windows allocations from five to four; the earlier 10-to-6 macOS figure also includes a separate
CodeQL migration. UNKNOWN: The production speedup before implementation and qualification.

## 10. Open questions, blockers & unknowns

### B-1: Shared workflow sequencing

- **Status:** closed
- **Owner:** KEL-313 implementation owner.
- **Impact:** The original GH1061 patch is preserved. The owner authorized reconciliation in the current delivery branch.
- **Check:** E-2 records the local validation and preservation. T-2 still requires integrated hosted execution and final review.

### U-1: Native evidence coverage

UNKNOWN: Complete execution and compatibility qualification on Windows and Linux for the proposed adapter and precise families.
Actual native or hosted results must resolve this unknown before claiming those platforms passed.

### U-2: Cross-commit compatibility

UNKNOWN: A complete reusable input/environment contract for every validation family.
Unsupported families remain fresh executions until their contract is qualified.
