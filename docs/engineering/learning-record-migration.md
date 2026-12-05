# Agent learning-record migration

Status: proposed KEL-264 capacity/retrieval repair. Independent instruction review is pending.
This branch targets the PR1319 profile branch. The migration does not modify that parent.
No product boundary changes.

## Cause and correction

The published log had 66,011 bytes against a 65,280-byte limit.
Its 168 entries shared one file. A valid new record also failed instruction
classification because only the old single file could be evidence.

The candidate keeps the root lookup index at 712 bytes.
It stores all 168 source lines in categorized records. The largest record has
1,712 bytes. Every record fits the 2,048-byte default. No exception was needed.
The manifest registers every file. The old index allowance decreases to 2,048 bytes.
The directory AGENTS.md owns lookup, capture and record rules. Root contains its link.
The lookup index contains only owner, evidence and area links.

The initial 168-card migration stored 161,071 bytes of records and metadata.
This is not a claim of lower repository size or faster execution.
Names, metadata and selected facts are separate retrieval steps. Related links do
not cause automatic reads. Historical entries remain historical until revalidated.

## Preservation

Migration source: `244fb285125c2ee9e14c81a1c7b02cd357c7f5b1`.
Source SHA-256: `aa1c76e9079a06e4125d5fa74d5e395c19949266f35c9c68c830e463be5d05fc`.

The migration ledger reconstructs the complete original source, including its
header and line separators. Fixed source hash and count checks reject lost,
changed, duplicated or added historical entries. The two previously shortened
entries use their complete published text. Original profile worktrees remain frozen.

## Instruction cost and alternatives

At the original migration snapshot, root instructions changed from 13,309 to
13,307 bytes.
The router changed from 4,054 to 4,081 bytes at that snapshot.
New path-local owner: 3471 bytes,
with a 3,584-byte registered allowance. Root and existing automatic-chain caps stay unchanged.

The source uses 18,186 comparison tokens.
Per-record metadata and body loads implement bounded retrieval. The prior log already
required query/slice access. No measured task-context reduction is claimed.
These counts use tiktoken 0.12.0 / o200k_base. They are not model billing measurements.
Actual Codex prompt traces cover root, all ten crate owners and the new directory.
They check full root/nested content and absence of migrated entry bodies.
Other clients and semantic agent behavior remain unqualified.

A larger old-file cap, ordinal continuation files and a new external memory store
were rejected. They do not meet the selected discovery and preservation requirements.
The change reuses Git, rg, the existing manifest and the existing gate recipes.

## Language and limits

New descriptions are concise discovery text. Original evidence stays quoted.
The owner applies ASD-STE100 Issue 9 writing rules. The checker validates structure
and description length. It does not certify dictionary or semantic compliance.
The [official standard](https://www.asd-ste100.org/assets/files/ASD-STE100_ISSUE9.pdf)
supports the selected sentence rules. Complete live PDF/dictionary retrieval was
unavailable; publisher-indexed sections supplied the scoped primary evidence.

A complete indivisible fact can use a measured, tracker-linked manifest exception.
The long-record control exercises this path. Truncation and arbitrary continuation
are not acceptance mechanisms.

## Validation and remaining gates

Current forward sync: the record checker passes all 169 records (168 archived
records and the separately pinned GH-1275 record). The 13 learning-record tests
pass. Earlier test receipts below retain their original scope.

- Source reconstruction: 168 records pass.
- New real-filesystem contract tests: 13 pass.
- Instruction classifier tests: 16 pass; new evidence-class test failed before the fix.
- Atomic protocol: 40 pass. LLMS generator: 8 pass, generated corpus check passes.
- Format and warning-denied workspace Clippy pass.
- Existing closeout/hook/workspace tests pass; nine platform-specific workspace cases skip.
- Actual metadata-only reads leave selected record bodies unread.

The v1 router previously rejected stale reader fingerprints. Schema v2 no longer
stores or renews those fingerprints. Changed reader source instead widens test
selection for its registered consumers against the comparison base. The
independent instruction/process review remains required.

Full current-head CI, fresh native workspace acceptance and independent review are
not claimed. Existing SDK/product, memory, Docker and Drawio gates remain separate.
After independent review, run the exact-head gates and integrate only when the
existing hold is cleared. Do not mark the parent ready from this report.

## Rollback

Before integration, close the draft and retain the branch and evidence.
After an authorized integration, revert the migration as one unit. The fixed source
ledger retains every original line. Reverting does not resolve the original capacity defect.
