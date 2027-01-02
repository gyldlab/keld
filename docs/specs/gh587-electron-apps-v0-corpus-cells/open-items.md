# Performance and open items

Part of: [index](index.md)

Owns: sections 9 and 10.

## 9. Perf impact

No runtime change or performance claim in this PR. Later actual app observation/collector overhead must be measured separately at Host cold startup and per-workflow execution using existing reproducible baselines. No new steady-state transport allocation or hot-path signing is assumed. Any >5% regression follows existing performance waiver rules.

## 10. Open questions, blockers & unknowns

The owner selected the section 4.1 cooperating-app trust model (not hostile same-UID attestation), the separate single-kind corpus partitions, the existing KEL-74 profile mapping, and no global cross-kind product percentage.
T-2 must preserve `ProductRecordsNeedReceipt` when producer provenance is absent. No first-proof product pass, cross-kind score, runtime API or implementation is authorized by merging this file.

### Q-1: Which patch rule applies to draw.io?

Section 4.6 and AC-9 of the approved text allow one reviewed behavioral edit: the asynchronous close dialog.
[GH-499](https://github.com/gyldlab/keld/issues/499) A02 was approved later. It allows two separately gated adaptations: dirty close, and resource entry with navigation and sender.
[GH-1404](../gh1404-existing-migration-reconciliation.md) keeps the synchronous dialog and lists its own exact hunks. A candidate that follows GH-1404 cannot pass section 4.6 as written.
The [GH-499 reconciliation](https://github.com/gyldlab/keld/issues/499#issuecomment-6665421889) asks this owner to decide.

- Option A: admit exactly the patch hunks that the GH-499 owner approved, with one digest for the set. Undeclared hunks stay refused.
- Option B: keep the one-edit rule. The current draw.io patch then gets no product cell.

Recommendation: option A. It keeps the exact-hunk check and drops only the count.

### B-1: No Host-origin effective-state witness

- **Status:** open
- **Owner:** KEL-78 / #588
- **Impact:** No product receipt can show the effective state of the current generation. T-2 cannot finish.
- **Check:** A Host-owned fact, not child output, names the bound generation and its effective state.

### B-2: Collector custody is not qualified

- **Status:** open
- **Owner:** GH-587 receipt owner
- **Impact:** Evidence from a hostile same-UID app stays `unknown`. A cooperating-app claim also needs a real collector.
- **Check:** The collector refuses a forged child line and a same-UID writable file as the only evidence.

### B-3: Source, patch and citation review is open

- **Status:** open
- **Owner:** GH-532/566 and X02-T4
- **Impact:** A cell without an applicable Electron citation stays `unknown`. T-3 cannot claim a pass.
- **Check:** The source closure, patch set and each cell citation have a recorded review.

### B-4: GUI cells need qualified document generations

- **Status:** open
- **Owner:** #541/#552/#542
- **Impact:** Activation, open, edit, save and close cells stay `unknown`.
- **Check:** A stale renderer event after a navigation cannot produce a passing cell.

### B-5: No installed distribution

- **Status:** open
- **Owner:** KEL-141
- **Impact:** The install cell stays `unknown` and product completion is withheld.
- **Check:** A real distribution artifact installs in a fresh namespace and its payload matches.
