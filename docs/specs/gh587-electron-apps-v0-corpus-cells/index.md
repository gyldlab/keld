# Spec: electron-apps-v0 product-run cells and trusted provenance (GH-587)

- Status: draft
- Tracker: GH-587
- Owner: @0monish
- Updated: 2027-01-02
- Pin: 86de4776a05f14c3de675e325fe4943ea99c2377

Historical design approval and original header are retained in the [immutable pre-organization source](https://github.com/gyldlab/keld/blob/86de4776a05f14c3de675e325fe4943ea99c2377/docs/specs/gh587-electron-apps-v0-corpus-cells.md) and
[owner approval receipt](https://github.com/gyldlab/keld/issues/587#issuecomment-6376877459).

This index records a draft documentation-only reorganization, not new approval or runtime qualification. The Pin is the exact pre-organization branch snapshot, not fresh qualification.

Existing criterion labels C01–C24 map one-to-one to AC-1–AC-24.
Existing task labels T1–T5 map one-to-one to T-1–T-5.
The legacy wording and labels remain in the respective parts. This crosswalk is
organizational only; independent review of the required fields remains pending.

## 1. Goal & non-goals

Define the **one product-run evidence contract** required for `electron-apps-v0`, with draw.io as the first candidate. A product cell is an independently observed action in an actual pinned upstream application running on a particular Keld/Bun/engine/OS stack. It is not an import check, a developer-start log, or a mock of an Electron API. The collector binds an actual Host-owned admitted
role generation to the pinned app source, its controlled patch (if any), the execution environment, and the specific observed operation. Only the existing KEL-74 record/scorer can turn a qualified observation into a cell verdict.

The initial cell set is **install, activation, open, edit, save and close-with-unsaved-prompt**. Each has a separate success/negative observable. `install` stays `unknown` until a real, independently identified KEL-141 distribution artifact and installer exist. A `keld dev` staged project is never an installed product. A named physical product manifest may be committed only under X02-T6
with a known denominator, valid product receipts and its own reviewer.

Non-goals:

- No production implementation in this *specification* change, no new KEL-78 security profile, OS containment claim, principal, permission grant, reaper or authority-profile map.
- No second KEL-74 parser, scorer, canonical manifest digest, product-id whitelist, Electron pin, or special draw.io case in framework-generic `keld-compat::evidence`.
- No claims that a child-authored stdout/stderr line, arbitrary local JSON, screenshot alone, or app-authored receipt is Host-origin proof.
- No shipping `keld build` / `keld migrate` implementation, prebuilt installer, first committed corpus, compatible-product percentage, or Electron-median score.
- No change to GH-446 facade Ready/window ownership, GH-588 launch enforcement, or any active runtime/Guardian worktree.
- No assumption that mode 0400 or ownership by the same macOS user makes a receipt unforgeable against an uncontained Legacy Bun role.


## Parts

| Part | Owns | Load when |
|---|---|---|
| [references](references.md) | Section 2 | Checking spec references |
| [acceptance](acceptance.md) | Section 3 | Reviewing existing acceptance wording |
| [design](design.md) | Section 4 | Reviewing existing design wording |
| [delivery](delivery.md) | Sections 5–7 | Reviewing boundaries, tasks or evidence |
| [open items](open-items.md) | Sections 9–10 | Reviewing performance or unresolved items |

## Current blockers

The original open-items section is in [open-items](open-items.md). Its canonical blocker-ID mapping remains pending; this draft does not assert that no blockers remain.

## 8. Review gates triggered

- **Public API:** required design review of the proposed closed `ProductReceipt` schema and interaction with existing KEL-74 v1; this specification does not itself change code.
- **Permission model:** security review of Host-origin evidence provenance, authenticated generation and the Legacy same-UID trust limit. No new permission is granted.
- **Wire protocol:** none (no runtime/public IPC change).
- **Unsafe:** none.
- **Dependency addition:** none.
- Additional nonauthor gates: GH-532/GH-566 owner, Electron compatibility first-proof consumer, exact-content spec reviewer; #446 owner is downstream only and not a blocker on drafting this contract.

