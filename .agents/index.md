# Agent playbook index

Root [`AGENTS.md`](../AGENTS.md) binds every task. Load a playbook only when its row matches
the task. If two rules conflict, stop, cite both and ask.

External contributors follow [`CONTRIBUTING.md`](../CONTRIBUTING.md). Claim, worktree and
merge rules apply only to maintainers and their agents.

## Task routing

| Task | Read |
|---|---|
| Start, resume or finish repository work | [`workflow.md`](../docs/agents/workflow.md) |
| Worktrees, OS handoff, merge | [`coordination.md`](coordination.md) |
| Branch, PR or review | [`review.md`](review.md) |
| Fix CodeRabbit findings | [`autofix/SKILL.md`](skills/autofix/SKILL.md) |
| Review with the CodeRabbit CLI | [`code-review/SKILL.md`](skills/code-review/SKILL.md) |
| Write, change or review a spec | [`specs.md`](specs.md), [`spec-template.md`](../docs/agents/spec-template.md) |
| Tests, bug fixes, fuzzing, platform behavior | [`testing.md`](testing.md) |
| Move or split test files | [`test-layout.md`](test-layout.md) |
| GitHub Actions, CI router, KeldBot | [`ci.md`](ci.md) |
| Add, update or remove a dependency | [`dependencies.md`](dependencies.md) |
| Generated docs, Mermaid, public audits | [`docs.md`](docs.md) |
| A decision depends on current external facts | [`research.md`](research.md) |
| Recalled memory appears, or a memory service changes | [`memory.md`](memory.md) |
| Agent instructions | [`instructions.md`](instructions.md) |
| A past failure in the same area | Search [`learnings.md`](../docs/agents/learnings.md) by area |
