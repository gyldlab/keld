# Writing agent instructions

Load before you change `AGENTS.md`, a playbook, a skill or the workflow.

## When to change a rule

1. Name the failure that you saw. Without a real failure, do not add a rule.
2. If a tool can enforce the rule, use the tool and do not add text.
3. Find the owner of the topic. Change that text. Do not add a second copy.
4. Remove a rule that is old, unused or already enforced by a tool.

## How to write

Use the ASD-STE100 rules in [`specs.md`](specs.md) § Writing. In short:

- One instruction in each sentence, at most 20 words. A description has at most 25.
- Use active voice, common words and one term for each thing.
- Say what to do. Say when to stop.
- Use MUST only for a hard rule: security, data loss, secrets, false claims or merge.
- Use a list for steps. For a diagram, use [`docs.md`](docs.md) § Diagram selection.

## Limits

`tools/agents_md.sh` enforces these limits and checks that the index links each playbook.

| File | Limit |
|---|---|
| Root `AGENTS.md` | 8 KiB |
| Crate `AGENTS.md` | 4 KiB |
| Playbook or workflow | 8 KiB |

If a file is full, remove text. Do not raise the limit and do not compress the grammar.

## Review

Ask a reviewer without your context to compare the old and new text. The reviewer lists
each hard rule that is lost, changed or ambiguous. Fix or explain each one in the PR.
