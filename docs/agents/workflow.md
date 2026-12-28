# Agent development workflow

For maintainers and their agents. External contributors use
[`CONTRIBUTING.md`](../../CONTRIBUTING.md) and need nothing else from this file.

## The loop (one issue, one agent, one concern)

```mermaid
flowchart TD
  accTitle: Keld agent development loop
  accDescr: From an issue to a merged pull request, with the points where the agent stops.
  A[Read the issue and the code] --> B{Does the problem exist in Keld?}
  B -- no --> X[Report and stop]
  B -- yes --> C{Is the issue free?}
  C -- no --> X
  C -- yes --> D[Post the claim]
  D --> E{Larger than a bug fix?}
  E -- yes --> F[Write a spec and wait for approval]
  E -- no --> G[Write the test and the smallest change]
  F --> G
  G --> H[Run just ci]
  H --> I{Can you delete or simplify?}
  I -- yes --> G
  I -- no --> J[Open the PR and get a review]
  J --> K{All merge conditions pass?}
  K -- no --> G
  K -- yes --> L[Merge and verify main]
```

- **Read.** Read the issue, its comments, the governing spec and the crate `AGENTS.md`.
  Compare the issue with current `origin/main` and open PRs.
- **Spec.** Use `.agents/specs.md`. MUST NOT implement a spec before a human approves it.
- **Isolate.** Run `just work-start <issue-id> <slug> --session <id>`. Use one worktree and
  one writer for each issue.
- **Implement.** Make small commits. Comment on the issue only for a decision, a blocker,
  a scope change or a result.
- **Simplify.** Read the full diff. Ask of each part: "What breaks if I delete this?" If
  the answer is "nothing", delete it.
- **Review and merge.** Use `.agents/review.md` and `.agents/coordination.md`.

Match the process to the change. A documentation fix or a small bug fix needs a claim, the
checks, a short PR and one reviewer. It needs no spec, no plan and no long report.

When you wait for CI or another agent, use one long wait. Do not poll, and do not post a
message when nothing changed.

Stop when one of these is true:

- The task is complete. Do not look for more work.
- The same failure occurred after two attempts.
- The next improvement is not worth its cost. State the expected gain before you start one.

## Tracker issue

The tracker is the KELD Linear issue. Under #517 it is a GitHub issue, when Linear has no
live issue for the work and cannot take one. Post claims, status and handoffs there only.

## Agent claim (mandatory, before any edit)

Agents run on more than one machine, so the tracker shows who owns the work.

```text
## Agent claim
- Agent / device:
- Branch and worktree:
- Expected paths:
- Shared files needed: none | <files>
- Claim expires: <UTC, at most 24h ahead>
- OS acceptance owned: real:<OS + observable> | none
```

1. Take only an issue that is `Todo` and unassigned, or that a human assigned to you. On
   GitHub, `Todo` means open with the label `ready-for-agent`.
2. Post the claim. Then read the comments again. The earliest claim by creation time wins.
3. If another claim wins, or two claims have the same time, stop before you edit. Tell the
   user.
   If you cannot write to the tracker but the user gave you the task, say so and continue.
4. Refresh the claim while you work. An expired claim is free. A human can revoke a claim
   at any time.

## Parallelism rules

- One writer at a time for `Cargo.toml`, `rust-toolchain.toml`, the wire protocol, the
  manifest schema, CI workflows and root `AGENTS.md`. Claim them in "Shared files needed".
- For other files, the first green PR wins and the later PR rebases.
- Run one Cargo build in each worktree at a time.
- Give OS acceptance work only to an agent that has that OS.

## Session continuity and closeout

Use this one time, at the end of work that changes the repository or the tracker.

1. Keep a list of what the user asked for. A new request adds to the list. Only the user
   removes an item.
2. Before you finish, give each item and each finding a result: done with evidence,
   tracked on an issue, disproved, or blocked with an owner.
3. Write the result in one comment on the tracker or the PR. Only step 5 needs another record.
4. If work remains, write a handoff. MUST NOT call the work complete.
5. If the work is complete, release a `just work-start` task before you remove its worktree:
   `just work-finish <task> --session <id> --receipt <path>`. `tools/session_closeout.py`
   checks the receipt.

## Failure etiquette

- A test failure that you did not cause is still a signal. Investigate or report it.
- If a task needs a broken rule, stop. Propose the rule change as its own PR.
- A partial, accurate result is better than a complete, vague one.
