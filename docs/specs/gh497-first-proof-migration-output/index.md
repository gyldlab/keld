# Spec: first-proof `keld migrate` output, ownership and honest report (GH-497)

- Status: draft
- Tracker: GH-497
- Owner: @0monish
- Updated: 2026-12-15
- Pin: acd4f3e5ec31245a0225459bdd293b951d0438b3

## 1. Goal & non-goals

Define one auditable, reversible, fail-closed output contract for the first macOS draw.io migration. Default `keld migrate` only inspects source and prints a **static estimate, not a compatibility score**. `keld migrate --write` may modify only the approved, owned output set after explicit write approval, and
may request Legacy only after **separate affirmative acceptance of its reduced security guarantees**. The specification is the common contract consumed by GH-499's hand-authored fixture, not a hidden second resolver, profile source or permissions evaluator.

Non-goals: implementing the CLI or analyzer scanner (X02-T7/X02-T8); building, installing or executing draw.io (#589); schema inventions for #452/#453; changing #586/#588 profile admission, #541/#552 channel evaluation or #502 package resolution; automatic source patching or dependency installation; asserting
strict sandbox security under Legacy; publishing a KEL-74 product score, install PASS, percentage or native evidence from static source inspection.

Tracker of record: GH-497 (#517). KEL-127 is the sequencing reference.

Disposition: **SOURCE CONTRACT APPROVED / PR DRAFT / DO NOT MERGE**. Owner-delegated technical approval of exact `984c355a781dbbd22c9a126ff9e31cbe07bd45cc` content is recorded in [GH497 approval6538376406](https://github.com/gyldlab/keld/issues/497#issuecomment-6538376406) ; historical
exact-`f5fe281be73c96cf75d1da13da61a4ac9934acf2` approval remains recorded in [GH497 approval6537344225](https://github.com/gyldlab/keld/issues/497#issuecomment-6537344225) . These are source-contract decisions, not independent review or runtime/merge approval. Implementation, current-tip formal review/CI and
merge remain gated. The CLI verb remains reserved (`KELD-CLI-045`); this document and its architecture corrections do not implement or execute migration.

The previous source decisions are historical. This structural migration is not a new approval.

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
- Independent exact-head documentation/architecture review and hosted required CI; DRAFT/DO NOT MERGE until spec approval and guards.
