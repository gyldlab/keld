# CI and KeldBot playbook

Load for GitHub Actions, the change router, required checks or KeldBot. The workflow files
and `tools/ci_changes.sh` are the source of truth.

## Required workflow and routing

- Required workflows run for every PR and push. Route with a job-level `if`, not with
  workflow-level `paths`, so that a skipped job still reports.
- A job-level `if` cannot use `matrix`.
- `gitleaks` and `CI required` always run. `CI required` fails when a selected job is
  missing, cancelled, failed or skipped.
- An unknown or shared input selects every job that it can affect. A router error fails the
  job; it never selects nothing.
- `just ci` and hosted CI use the same router. `just ci-full` runs all diagrams.
- A job that builds GTK crates on Ubuntu installs WebKitGTK first, with a 15-minute limit.
- CI routing changes go in their own PR.

## Failure preservation

- Merge-critical jobs MUST NOT use `continue-on-error`, retries or a wrapper that hides an
  exit status.
- A run that executes fork code MUST NOT get secrets. KeldBot runs none.
- Pin each action to a commit SHA. Disable checkout credentials unless a step writes.

## When a job fails

1. Compare the failure with `main`. If `main` has the fix, merge `main` and stop there.
2. If `main` fails too, claim one PR that repairs `main`. Do not repair it again in each
   branch.
3. If the job got no runner, rerun that job: `gh run rerun --job <job-id>`. Do not change code.
4. Otherwise find the cause in your change.

## Before you add a check

Try the existing tool first: a Clippy lint, a Bun lint rule or a compiler error. Delete a
check when a tool or a type makes the failure impossible.

## KeldBot

- PR title: `type(scope): imperative subject`, without a final period. Types: `feat fix docs
  test chore ci style build`. A new type also needs its label and the title lint.
- PR body: `Summary`, `Spec refs`, `Review gates`, `Tests`, `Platforms`, `Perf impact`, each
  with content. Remove the template comments.
- `gatekeeper` and `title-lint` are required. `size-label` is information.
- KeldBot runs on `pull_request_target`. It MUST NOT check out PR code or put PR text into a
  shell command.
- People set the `gate:*` and `crate:*` labels.

## Verification

Run `just ci-router-test` and `just hygiene`. Report the hosted `CI required` result for
the final commit.
