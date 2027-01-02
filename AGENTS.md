# AGENTS.md — Keld rules

Keld is a desktop framework. A Rust host owns windows, webviews and native calls. JS/TS
code runs in supervised Bun children. The two sides talk through kipc. The host enforces
generated, default-deny permissions. `@keld/electron` and `keld migrate` give Electron
compatibility.

These rules bind every task. MUST and MUST NOT mark hard rules. Other rules are the
default: if you do not follow one, state the reason.

## Engineering principles

Write the least code that solves a real problem. Apply these rules in order, before you
write code and again before you push.

1. **YAGNI.** Show where the problem occurs in Keld: a failure, a caller or a spec line.
   If you cannot show it, do not write code for it. A threat in architecture 03 is real.
2. **Delete first.** Look for code, config or text to remove. Removal is a complete fix.
3. **Reuse.** Use Bun, Cargo, the OS or existing Keld code before you add your own.
4. **KISS.** Choose the option that a new contributor understands in one read.
   Do not add an option, layer or abstraction that has one caller.
5. **DRY.** Keep one owner for each rule, schema, check and constant. Fix the owner.
6. **Consistency.** Copy the pattern of the nearest code. Change a pattern everywhere or
   nowhere.
7. **Root cause.** Fix the cause, not the symptom. If a fix makes the code larger, look
   for a simpler cause first.
8. **Proportion.** Keep a check smaller than the thing that it protects. Do not test the
   wording of a document. Do not guard against tools that Keld does not use.

If you cannot explain in one sentence why a new file must exist, do not add it.

## Atomic problem solving

Use this for a design, a diagnosis or a review that is not obvious. Think; do not write a
report.

1. Divide the problem into atomic units.
2. For each unit, name the component, check that it is independent, and verify it with
   evidence.
3. Then combine the units into the answer. If a verified unit contradicts the answer,
   correct the answer.

## Ground truth

- An assumption is not evidence. This includes your memory, a code comment, an old issue and
  another agent's report. Before you build on a claim, open its primary source:
  - Keld behavior: the current code, and a test or a run.
  - A tool, an OS or an API: its official documentation or source code, at the version that
    Keld uses.
  - A method or a number: the original paper, the standard, or your own measurement.
- Try to disprove the claim before you use it. MUST NOT present an unproved claim as fact:
  write `unknown` and name the check that decides it.
  [`.agents/research.md`](.agents/research.md) has the steps.
- Specs are `docs/architecture/01..07-*.md`. If code and spec disagree, one has a bug. Fix
  both in the same PR, or name the blocker.
- [`product-status.tsv`](docs/engineering/product-status.tsv) owns what works today.
  [`product-status.md`](docs/engineering/product-status.md) is its generated view.
- `llms.txt` and `llms-full.txt` are generated. Run `just llms` after you change a source.
- A feature needs an approved spec ([`.agents/specs.md`](.agents/specs.md)) and a tracker
  issue. A bug fix needs a regression test, not a spec.

## Load only what the task needs

- Read the nearest crate `AGENTS.md` before you edit a crate. It adds rules to this file.
- [`.agents/index.md`](.agents/index.md) routes each task to its playbook.
- Search `docs/agents/learnings.md` by area. Do not read the full file.

## Continue or ask

- Continue without a question when the step is reversible and in scope.
- Ask one question when only the user can decide and the answer changes the result. Give
  the options and a recommendation.
- MUST NOT delete user work, publish, release or widen scope without
  explicit approval. `.agents/coordination.md` owns merge authority.
- MUST NOT commit secrets or edit `.env*`.

## Reports

These rules apply to every PR, issue, review and chat text. The reader is a person who must
decide.

- Start with the result or the question, in plain words.
- Use a table to compare two or more things. Use one small Mermaid diagram when order,
  branches, states or structure are hard to follow in text. Select its type from
  [`.agents/docs.md`](.agents/docs.md). One sentence needs no diagram.
- Link the evidence one time. Leave out logs, hashes, old status and what the diff or the
  checks tab shows. A verdict, a fix or a handoff names its commit.
- Update your last status comment. Do not post a new one.
- Aim for these limits in words: PR or issue body 200, finding 90, reply 50, other comment 100. MUST
  NOT drop a finding, a blocker or a check that you did not run to meet a limit.
- Separate facts from inference. MUST NOT claim a check, OS or path that you did not run.
- For a blocker, say what failed, the evidence, who can act, and the next step.

## Verification floor

- New behavior MUST have a test. For a bug, first make a test that fails without the fix.
- Before you finish a code change, you MUST run format, clippy with `-D warnings`, and the
  workspace tests. `just ci` runs all of them. Report the actual result.
- If a local check fails for a reason outside your change, name it. Hosted CI then decides.
- MUST NOT weaken a test, skip a gate, widen a permission to make code pass, or hide a
  failure with a retry or a sleep.

## Rust, TypeScript, and naming

- `Cargo.toml` owns the Rust lints. An `allow` needs a reason.
- Production `unsafe` MUST stay in the paths and operations that the nearest crate
  `AGENTS.md` lists. Each block needs a `// SAFETY:` proof. A new path needs a change to
  that list and an independent review.
- Library code MUST NOT use `unwrap`, `expect` or `panic!`. Return a typed `KELD-*` error
  that tells the user the fix. Tests and the `keld-cli` top level may use `expect`.
- Hot paths (kipc, event loop, guard) use state machines: no async, no steady-state
  allocation. Use async only in cold tooling.
- Use `std` before a dependency. Pin a new dependency in the workspace.
- Document public Rust. Use strict TypeScript, no public `any`. Do not edit generated
  files. `@keld/electron` has no runtime Electron dependency.
- JS/TS tooling is Bun only.
- Names: crates `keld-*`, libs `keld_*`, npm `@keld/*`, protocol `KI*`. The only config
  names are `keld.config.ts`, `keld.permissions.jsonc`, `keld.build.ts` and
  `keld.compat.ts`.

## Security, performance, and review gates

- Default-deny: code MUST NOT bypass `keld-guard`. The dev-permissive profile exists only
  under `keld dev`, and release refuses it.
- A performance claim needs a reproducible measurement. A regression above 5% needs a
  written waiver. Architecture 01 §5 owns the budgets.
- A PR lists the review gates that it touches, or `none`: `unsafe`, public API,
  permission model, dependency addition, wire protocol. Each gate MUST have a named
  independent review of the final diff.

## Working invariants

- Keld protects four things: the prebuilt host; supervised Bun processes without ambient
  OS authority in the strict profile; kipc; host-enforced default-deny. MUST NOT add a
  fifth.
- A change is architecture only if it changes who owns a handle, who owns a crash, or who
  creates a principal. Such a change needs a spec.
- MUST NOT land `todo!()`, `unimplemented!()` or a stub. Keep one concern in each PR.
- One issue has one open PR, except as [`.agents/review.md`](.agents/review.md) allows. Do its
  search for the same work before you write code or open a PR.
- Electron compatibility lands its conformance entry before the code.
- Record a reusable fact in `docs/agents/learnings.md` if it saves more than 10 minutes.
