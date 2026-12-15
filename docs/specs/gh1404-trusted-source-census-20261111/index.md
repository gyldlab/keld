# Spec: GH-1404 immutable review inventory

- Status: draft
- Tracker: GH-1404
- Owner: @0monish
- Updated: 2026-12-15
- Pin: acd4f3e5ec31245a0225459bdd293b951d0438b3

## 1. Goal & non-goals

Keep the November evidence snapshot distinct from the current review record.
The proposed allocation is not approval, an integration, or an adopted policy.
Do not modify CI admission or treat this document as permission to merge.


This file contains an exact filename census of draft [#1472](https://github.com/gyldlab/keld/pull/1472) and a
**candidate inventory allocation** for independent staged review. It does not implement a protected-file edit, a CI
waiver, a historical-secret decision, or an accepted signed application. The separate docs-only design draft is
[#1473](https://github.com/gyldlab/keld/pull/1473) at `e0c0c8db863098f63aa6f6d4e6f80bd2a0b083b9`.

## Parts

| Part | Owns | Load when |
|---|---|---|
| [review.md](review.md) | 2. Spec refs; 3. Acceptance criteria; 4. Design; 5. Boundaries; 6. Tasks; 7. Test plan and evidence | Reviewing the census and proposed staging |
| [inventory-a.md](inventory-a.md) | 7. Historical path allocation, first part | Reviewing historical rows 1–225 |
| [inventory-b.md](inventory-b.md) | 7. Historical path allocation, second part | Reviewing historical rows 226–451 |
| [current-a.md](current-a.md) | 7. Published staging path census, first part | Reviewing current paths 1–240 |
| [current-b.md](current-b.md) | 7. Published staging path census, second part | Reviewing current paths 241–481 |
| [current-authority.md](current-authority.md) | 7. Trusted-base protected-input inventory | Reviewing current protected CI paths |
| [disposition.md](disposition.md) | 9. Perf impact; 10. Blockers | Recording review disposition |

## Current blockers

B-1

## 8. Review gates triggered

Independent maintainer, security and product review under the existing repository policy.
This draft makes no authority, permission, or CI changes.
