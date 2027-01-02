# Spec: first-proof `keld migrate` output, ownership and honest report (GH-497)

- Status: draft
- Tracker: GH-497
- Owner: @0monish
- Updated: 2027-01-02
- Pin: 662d318e33294187fe10337f9d677a00939c4084

## 1. Goal & non-goals

Define one auditable, reversible, fail-closed output contract for the first macOS draw.io migration. Default `keld migrate` only inspects source and prints a **static estimate, not a compatibility score**. `keld migrate --write` may modify only the approved, owned output set after explicit write approval, and
may request Legacy only after **separate affirmative acceptance of its reduced security guarantees**. The specification is the common contract consumed by GH-499's hand-authored fixture, not a hidden second resolver, profile source or permissions evaluator.

Non-goals: implementing the CLI or analyzer scanner (X02-T7/X02-T8); building, installing or executing draw.io (#589); schema inventions for #452/#453; changing #586/#588 profile admission, #541/#552 channel evaluation or #502 package resolution; automatic source patching or dependency installation; asserting
strict sandbox security under Legacy; publishing a KEL-74 product score, install PASS, percentage or native evidence from static source inspection.

Tracker of record: GH-497 (#517). KEL-127 is the sequencing reference.

Approval history: the owner delegation approved the output contract in
[GH497 approval 6538376406](https://github.com/gyldlab/keld/issues/497#issuecomment-6538376406).
Later edits changed the structure and the facts about `main`, and they have no new approval. `keld migrate`
stays reserved (`KELD-CLI-045`); this document does not implement it.

## Parts

| Part | Owns | Load when |
|---|---|---|
| [Acceptance](acceptance.md) | References and acceptance criteria | Reviewing the contract or its acceptance rules |
| [Design](design.md) | Design and boundaries | Checking ownership, output, or launch behavior |
| [Verification](verification.md) | Tasks, evidence, performance, and blockers | Planning or validating work |

## Current blockers

- B-1
- B-2

## 8. Review gates triggered

- **Public API:** yes (future CLI/report and JSON consumer contract; source-only now).
- **Permission model:** yes (explicit Legacy consent, exact per-window literals and host-owned source rule). Independent exact-head security review before implementation.
- **Unsafe:** none. **Dependency addition:** none. **Wire protocol:** none.
- Independent exact-head documentation/architecture review and hosted required CI.
