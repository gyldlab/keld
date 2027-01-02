# Git, PR and review playbook

## Before you open a PR

Open a PR only to ask for a merge. Unfinished work stays on its pushed branch.

1. Search for the same work with `gh pr list --state all --limit 300 --search "<issue or topic>"`.
   Then run `git log origin/main -- <path>` for the paths that you change.

   | You find | Do this |
   |---|---|
   | `main` already does it | Open no PR. Update the issue. |
   | An open PR for it | Add your commits to that PR. If another agent's claim covers it, comment there and stop. If it cannot merge into `main`, replace it as § Finish or close a PR says. |
   | A closed PR for it | Read why it closed. Continue only if that reason is gone. |

2. One issue has one open PR. Its tests, docs, review fixes and the repair of a CI failure that
   it caused are commits on that PR. Open a second one only for a separate result that can
   merge into `main` alone.
3. Put an audit record, a plan or a progress note on the issue, not in a PR. If there is no
   issue, tell the user.
4. Open a spec PR only when no blocker stops its first task.
5. An experiment that needs hosted CI gets one draft PR with `DO NOT MERGE` in the title. Use
   the same PR for each variant. Write the result on the issue and close the PR that day.

## Finish or close a PR

- If your PR replaces another one, list what the old PR has that `main` lacks. Add each part or
  write it on the issue. Then close the old PR with a link, or ask its owner to close it.
- After 14 days without a step toward the merge, finish your PR or close it with the reason.
  Keep the branch. This does not apply while it waits for a named person or OS.

## Branch and commit contract

- Branch from `origin/main` as `agent/kel-<n>-<slug>` or `agent/gh-<n>-<slug>`.
- MUST NOT force-push `main`. Use `--force-with-lease` only on your feature branch.
- The PR title and the six body headings follow [`ci.md`](ci.md) § KeldBot.
- Base a PR on `main`. Stack at most one PR, on a parent that is green and has no open change
  request.
- Above about 1,500 added lines, divide the PR or say why you cannot.
- After the first review, do not add scope. Start the added scope after this PR merges.
- State in the Summary what you deleted or reused, and why the new code is necessary.
- Before you delete a large part, list what the user or CI loses with it.
- Do not add an AI co-author line to a commit.

## Current-head review

A review counts only for the commit that it covered. A review of every later change extends it
to the new commit. A green status or zero threads is not proof.

If CodeRabbit did not review the final commit, use a reviewer with a fresh context:

1. Give the reviewer the diff and the repository. Do not give your reasons.
2. The reviewer runs the code when that is cheap. Otherwise the report says `read only`. A
   comment or a PR text is not evidence.
3. The reviewer answers these questions:
   - **Simplicity:** What can be deleted? Which code has no present caller or failure?
     Does Bun, Cargo or existing code already do it?
   - **Correctness:** Which input or state breaks it? Do the tests fail without the change?
   - **Boundaries:** Does it touch a review gate, a permission or another crate's rule? Try
     to pass each new refusal with another spelling, letter case, link, worktree or caller.
4. The reviewer first lists every possible finding, then tries to disprove each one. The
   report has at most 500 words.
5. Give each remaining finding one result:
   - **Fixed**, with the smallest change. If the fix needs a new guard, script or layer, look
     for a simpler cause first.
   - **Declined**, because the code costs more than the risk. State the risk in one line. An
     agent may decline only a simplicity finding. For a proved bug, fix it or ask the user.
   - **Wrong**, with the proof.

## Write a review

- Read the full diff before the first verdict. Put every blocking finding in that review. If
  you did not read a file, name it. If the PR is too large to read, ask for smaller PRs.
- Request changes only for a finding that occurs on the current code. A simplicity finding
  counts like a bug. A possible future problem gets one line and no code.
- These are not findings: a CI failure that the PR did not cause, a missing approval,
  another PR, and wording that does not change the meaning. Comment instead.
- Post one change request for each commit. Add later findings to it.
- Search for the same cause elsewhere. List every place in one thread.
- After a full review, review only the later changes. Together they cover the final commit.
  A new finding on old code says "missed before".
- If a finding is about a checker, first try to delete or narrow it. A checker catches an
  ordinary mistake. It does not stop a determined author.

```text
**Blocks: <what goes wrong, in plain words>**
- When: <input or state>. Proof: ran it | read only, <link>
- Fix: <smallest change, or Delete>. Same cause: <other places>
- Done when: <observable result>
```

The verdict is one line and a table of finding, fix and proof. End with `Waiting:` for
everything that is not a finding.

## Fix a review

1. Collect all findings before you edit. Fix a defect of this PR in this PR. Do not open a
   new issue for it.
2. Fix the cause in every place where it occurs, not only in the reported example.
3. Read your fix as a reviewer. Prove its test ([`testing.md`](testing.md)).
4. Push one time. Then reply with one word and one line: **Fixed** in `<commit>`,
   **Declined** with the risk, or **Wrong** with the proof.
5. Resolve a thread after the fix is pushed or the finding is declined or disproved. For a
   blocking finding, the reviewer confirms **Wrong** first.

If a third review still finds a new blocking defect, stop patching. Simplify the design,
divide the PR or ask the user.

Do not wait for CodeRabbit when it is rate-limited. Watch the review threads as well as the
checks.
