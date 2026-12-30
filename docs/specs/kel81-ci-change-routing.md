# Spec: CI change-based dependency routing

Status: approved
Linear: KEL-81 · Owner: GYLDLAB · Updated: 2026-12-29

## 1. Goal & non-goals

Run costly CI jobs only when a changed input can affect their observable contract,
without weakening required checks or security coverage. The workflow itself always
exists for every pull request and push; a repository-owned router controls jobs.

Non-goals:

- Removing the KEL-28 Linux GUI smoke contract.
- Using workflow-level `paths` / `paths-ignore` filters for required CI.
- Guessing ownership from a static crate list, adding a third-party path-filter action,
  or changing Keld product behavior.

## 2. Spec refs

- `AGENTS.md` § Verification floor and `.agents/ci.md` § Required workflow and routing
- `docs/agents/workflow.md` § Review: CI is the arbiter, humans are the architects
- `.agents/testing.md` § CI tiers

## 3. Acceptance criteria (binary, each becomes a test)

1. Given a pull-request diff that changes only `keld-runtime`, when CI classifies it,
   then Rust/MSRV and the Linux GUI smoke run, and the Ubuntu package set is non-empty
   and contains `keld-runtime`. Because CI builds `--all-targets` and the selected
   `keld-runtime` test closure reaches `keld-wv` through its local dev-dependency,
   Ubuntu clippy installs WebKitGTK (`webkitgtk=true`).
2. Given a change under Keld's actual `keld-host` local dependency closure, when CI
   classifies it, then the Linux GUI smoke runs. An IPC-only change whose selected
   `--all-targets` closure reaches `keld-wv` also installs WebKitGTK on Ubuntu clippy.
3. Given a docs-only or `keld-compat`-only diff, when CI classifies it, then
   documentation contracts (docs) or macOS/Windows clippy (compat) run. Docs-only
   leaves Rust and GUI jobs as successful skips; compat-only leaves GUI smoke as a
   successful skip but installs WebKitGTK when its selected closure reaches `keld-wv`.
4. Given an unknown, workspace-graph, or unavailable comparison base, when CI
   classifies it, then every potentially affected non-security job runs, including
   Ubuntu WebKitGTK apt. A workflow/router edit selects every conditional lane.
   The Ubuntu Rust job and GUI smoke install WebKitGTK when required.
   The MSRV check reuses the Rust job's dependency setup.
5. Given every PR or push, when CI starts, then gitleaks runs regardless of classifier
   output, and the workflow itself was not skipped by a path trigger.
6. Given an empty, pull-request or push diff, when the router runs, then its emitted
   outputs match the classifier contract tests.
7. Given a selected workspace package with no tests, when package-scoped nextest runs,
   then it succeeds and the remaining selected package tests still run, matching the
   original workspace-suite behavior.

## 4. Design

**No boundary change.** The router owns only CI scheduling; it cannot alter product
authority, process ownership, permissions, wire bytes, or performance claims.

- The existing GitHub workflow is reused. GitHub documents that workflow-level path
  filtering leaves required checks pending, while job-level skipped checks report
  success. Therefore the router is an always-created Ubuntu job and every expensive job
  consumes its outputs through a job-level condition. `jobs.<job_id>.if` may use
  `needs` (and `github` / `vars` / `inputs`); it MUST NOT use `matrix`, which GitHub
  evaluates only after that condition. A `matrix.os` guard there invalidates the
  workflow file so rustc never starts on any OS. OS-specific apt/package selection
  belongs on steps, where `matrix` is available.
- `tools/ci_changes.sh` is the single classifier. It reads NUL-delimited paths and
  derives both (a) the `keld-host` local dependency closure for the graphical smoke and
  (b) the changed package's Cargo reverse-dependent consumers for Rust checks, from
  `cargo metadata --no-deps`. It also derives whether those selected package closures
  compile `keld-wv` with every dependency kind needed by `--all-targets`. It emits one
  Ubuntu package set: the selected packages when that closure needs GTK, otherwise the
  GTK-free subset. The workflow consumes that output directly rather than recomputing
  package selection. Workflow/router edits select the full workspace, including GTK
  consumers on Ubuntu (#630, landed in #642). Unknown and lockfile inputs retain
  fail-safe GTK coverage. Preserve the native macOS MSRV check without apt.
  The Ubuntu Rust job reuses its dependencies for MSRV. Linux GUI smoke retains its apt step.
- For a PR, compare the event base with the checked-out merge after verifying its
  identity and ordered base and source parents. An unverified preview selects all lanes.
  If main advanced after the event, [KEL-313 D-1](kel313-tia-validation-units.md#d-1-reuse-existing-owners)
  governs verification (#1729 `docs/specs/kel313-tia-validation-units.md:124@6c3b9d4420a9b725c704287c55342756b24a178d`).
  Keep intervening changes in the comparison. Do not focus or reuse tests for this range.
  A push compares the before and after commits.
  For follow-up builds and tests, [KEL-313](kel313-tia-validation-units.md) permits
  a verified previous merge on the same base. Security checks keep the whole PR comparison.
  Reviewed test-only changes select their native test owners and source readers.
  Other Rust changes retain Cargo reverse dependencies.
- A test that scans other crates selects its own package. That scan alone does not
  change its library. Expand actual Cargo changes independently, including dev dependencies.
- Build graph, workflow, router and unknown inputs fail safe to all affected lanes.
  `gitleaks` is unconditional because secret ownership includes every changed file.
- A missing comparison commit enables all conditional lanes. If Cargo metadata or `jq`
  is unavailable, the router fails before it can emit a partial/empty package selection;
  it never turns a routing fault into a skipped-green result.
- Performance: no product-performance claim. Reduced CI work is an operational outcome;
  its correctness baseline is the existing full lane set.

## 5. Boundaries

- Implement in: `.github/workflows/ci.yml`, `tools/ci_changes.sh`, `tools/ci_inputs.py`,
  `tools/ci_changes_test.sh`, `AGENTS.md`, `.agents/testing.md`.
- Must not touch: Keld product crates, Cargo dependency declarations, wire protocol,
  permission model, or webview runtime behavior.

## 6. Tasks (each ≈ one PR; ordered; no placeholders — vertical slices only)

- [x] T1: Add tested, fail-safe path classification with Cargo-derived host closure.
- [x] T2: Make job-level CI routing consume the classifier while keeping gitleaks
  unconditional and the workflow always created.
- [x] T3: Record the agent-facing ownership, fallback and review policy.

## 7. Test plan

`tools/ci_changes_test.sh` exercises empty, runtime-only, docs-only, hygiene-only,
host-dependency, manifest, workflow, unknown, pull-request merge, branch sync, push before/head,
and unavailable-comparison-base cases. It checks the runtime-only Ubuntu package set is
non-empty, and an empty metadata fixture fails before the router can emit an empty
Ubuntu package set. It also checks the live Cargo metadata closure contains the actual
host packages. The router uses NUL-delimited Git output so spaces or unusual file names
cannot split a classification record.

## 8. Review gates triggered

- unsafe: none
- public API: none
- permission model: none
- dependency addition: none
- wire protocol: none
- CI workflow / CODEOWNERS: human sign-off required

## 9. Perf impact

No application performance impact. CI avoids unnecessary platform dependency installs;
the full lane set remains the fallback whenever ownership is not proven.

## 10. Open questions

None. This records the user's 2026-08-19 approval to replace blanket platform-job
execution with fail-safe job-level routing.
