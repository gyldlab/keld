# Git, PR and review playbook

## Branch and commit contract

- Branch from `origin/main` as `agent/kel-<n>-<slug>` or `agent/gh-<n>-<slug>`.
- MUST NOT force-push `main`. Use `--force-with-lease` only on your feature branch.
- The PR title and the six body headings follow [`ci.md`](ci.md) § KeldBot.
- State in the Summary what you deleted or reused, and why the new code is necessary.
- Before you delete a large part, list what the user or CI loses with it.
- Do not add an AI co-author line to a commit.

## Current-head review

A review counts only for the exact commit that it covered. A green status, zero threads or
an older review is not proof.

If CodeRabbit did not review the final commit, use a reviewer with a fresh context:

1. Give the reviewer the diff and the repository. Do not give your reasons.
2. The reviewer runs the code when that is cheap. Otherwise the report says `read only`. A
   comment or a PR text is not evidence.
3. The reviewer answers these questions:
   - **Simplicity:** What can be deleted? Which code has no present caller or failure?
     Does Bun, Cargo or existing code already do it?
   - **Correctness:** Which input or state breaks it? Do the tests fail without the change?
   - **Boundaries:** Does it touch a review gate, a permission or another crate's rule?
4. The reviewer tries to disprove each finding before the report. The report has at most 500
   words.
5. Give each remaining finding one result:
   - **Fixed**, with the smallest change. If the fix needs a new guard, script or layer, look
     for a simpler cause first.
   - **Declined**, because the code costs more than the risk. State the risk in one line. A
     security, data-loss or permission finding cannot be declined by an agent.

Fix a defect of this PR in this PR. Do not open a new issue for it.

After a full review, review only the later changes. Together they cover the final commit.
A finding blocks the merge only if it occurs on the current code. A possible future problem
gets one line in the PR and no code. A simplicity finding blocks the merge like a bug.

If a finding is about a checker, first try to delete or narrow it. A checker catches
an ordinary mistake. It does not stop a determined author.

Do not wait for CodeRabbit when it is rate-limited. Watch the review threads as well as the
checks.

Resolve a review thread only after the fix is pushed. If the PR is too large to review,
divide it.
