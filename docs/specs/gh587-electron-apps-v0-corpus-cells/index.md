# Spec: electron-apps-v0 product-run cells and trusted provenance (GH-587)

- Status: draft
- Tracker: GH-587
- Owner: @0monish
- Updated: 2027-01-02
- Pin: 30e640cfe5234cd9ff434abbcce7ab09e0ff6f85

Approval history: the [owner approval of 2026-10-23](https://github.com/gyldlab/keld/issues/587#issuecomment-6376877459) covers the design at commit
`11b5420b2db43b9813fb46bc6fb91b6279158557`, SHA-256 `8113b8689b8ab570bd9d3142f6b9afbc4453427c41adc67aebff5120efa7652a`. That file had `Status: draft`.
Commit `86de4776a05f14c3de675e325fe4943ea99c2377` holds the last single-file text, with `Status: approved`.
Later edits split the file, gave each criterion its required fields and corrected facts about `main`. They have no separate approval. If a rule differs, the approved text governs.

C01 to C24 of the approved text are AC-1 to AC-24. T1 to T5 are T-1 to T-5.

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
| [references](references.md) | Section 2 | Checking owners and sources |
| [acceptance](acceptance.md) | Section 3 | Writing or reviewing a test |
| [design](design.md) | Section 4 | Building the receipt, a partition or a cell |
| [delivery](delivery.md) | Sections 5–7 | Reviewing boundaries, tasks or evidence |
| [open items](open-items.md) | Sections 9–10 | Reviewing performance or unresolved items |

## Current blockers

- B-1
- B-2
- B-3
- B-4
- B-5

## 8. Review gates triggered

- **Public API:** required design review of the proposed closed `ProductReceipt` schema and interaction with existing KEL-74 v1; this specification does not itself change code.
- **Permission model:** security review of Host-origin evidence provenance, authenticated generation and the Legacy same-UID trust limit. No new permission is granted.
- **Wire protocol:** none (no runtime/public IPC change).
- **Unsafe:** none.
- **Dependency addition:** none.
- Additional nonauthor gates: GH-532/GH-566 owner, Electron compatibility first-proof consumer, exact-content spec reviewer; #446 owner is downstream only and not a blocker on drafting this contract.
