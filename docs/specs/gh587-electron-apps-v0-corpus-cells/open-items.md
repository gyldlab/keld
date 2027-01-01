# Performance and open items

Part of: [index](index.md)

Owns: original sections 9–10.

## 9. Perf impact

No runtime change or performance claim in this PR. Later actual app observation/collector overhead must be measured separately at Host cold startup and per-workflow execution using existing reproducible baselines. No new steady-state transport allocation or hot-path signing is assumed. Any >5% regression follows existing performance waiver rules.

## 10. Open questions, blockers & unknowns

None outstanding for **T2's bounded, fail-closed receipt-consumer scope**. The owner has selected the section 4.1 cooperating-app trust model (not hostile same-UID attestation), the separate single-kind corpus partitions, existing KEL-74 profile mapping, and no global cross-kind product percentage. The exact reviewed design received human approval as recorded above.

**External implementation and product-acceptance gates remain open, not implicit approvals:** actual Host-origin current G2 effective-state observation (#588), independent collector custody (unqualified hostile same-UID authenticity remains `unknown`), source/pin/patch and applicable Electron citation review (GH-532/566 and X02-T4), native Host-owned WebView/navigation-generation
enforcement (#541/#552/#542), and KEL-141 prebuilt distribution for any install pass. T2 must preserve `ProductRecordsNeedReceipt` when producer provenance is absent. No first-proof product pass, cross-kind score, runtime API, or merge is authorized merely by this design approval.
