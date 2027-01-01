# GH-1185: Historical reported evidence metadata (1/1)

Part of: [index](index.md)
Owns: Source-derived evidence summary; Historical reported evidence metadata

## 7. Test plan & evidence: Historical reported evidence metadata (1/1)

### E-8: P1 serving cost

- **Run:** Historical report in [original lines 85–90](https://github.com/gyldlab/keld/blob/0734b0c3b8ecb26690b2e26fbb96f3b6edc2e05b/docs/specs/gh1185-windows-file-origin.md#L85-L90): gh1185-p1-serving-cost-2026-10-30.
- **n:** 30 measured rounds per arm per profile class; 19 file requests per load.
- **Environment:** Same Windows host and WebView2 156.0.4314.50; pinned draw.io web root.
- **Limits:** No preload; later UI loads and product pre-spawn first-paint clock not covered.

The original report and its limitations remain in the source history, design, and performance parts.

### E-9: Parser and hybrid follow-up

- **Run:** Historical report in [original lines 91–94](https://github.com/gyldlab/keld/blob/0734b0c3b8ecb26690b2e26fbb96f3b6edc2e05b/docs/specs/gh1185-windows-file-origin.md#L91-L94): gh1185-p2-diff-hybrid-2026-10-30.
- **n:** 337 non-race cells × 6 runs in the all-context pass-through support; cost blocks reported in section 9.
- **Environment:** Same device/runtime; hybrid arm h and CSP cells ran with the file-access switch.
- **Limits:** Probe identity and race cells are supporting evidence, not current hsoz qualification.

The original report and its limitations remain in the source history, design, and performance parts.

### E-10: Browser switches, hs parser and cost

- **Run:** Historical report in [original lines 94–98](https://github.com/gyldlab/keld/blob/0734b0c3b8ecb26690b2e26fbb96f3b6edc2e05b/docs/specs/gh1185-windows-file-origin.md#L94-L98): gh1185-p2-hs-2026-10-30.
- **n:** 2 × 349 corpus cells; hs cost blocks n = 60.
- **Environment:** Same device/runtime; no-switch hs corpus.
- **Limits:** The hs design was superseded; its results do not qualify hsoz.

The original report and its limitations remain in the source history, design, and performance parts.

### E-11: Workers, race and CORS cells

- **Run:** Historical report in [original lines 99–103](https://github.com/gyldlab/keld/blob/0734b0c3b8ecb26690b2e26fbb96f3b6edc2e05b/docs/specs/gh1185-windows-file-origin.md#L99-L103): gh1185-p2-cells-2026-10-30.
- **n:** 99 forms × four pass-through contexts; 257 ES modules in the module workload.
- **Environment:** Same device/runtime.
- **Limits:** Request types and worker cells are limited to the reported probes.

The original report and its limitations remain in the source history, design, and performance parts.

### E-12: Verification-handle hold follow-ups

- **Run:** Historical report in [original lines 103–106](https://github.com/gyldlab/keld/blob/0734b0c3b8ecb26690b2e26fbb96f3b6edc2e05b/docs/specs/gh1185-windows-file-origin.md#L103-L106): gh1185-p2-hold-2026-10-30.
- **n:** Two named follow-ups (4 and 5), with separate draw.io and module blocks in section 9.
- **Environment:** Same device/runtime.
- **Limits:** The r9 release path and handler registration are historical; hsoh/hsod are not the selected r10 design.

The original report and its limitations remain in the source history, design, and performance parts.

### E-13: Vite and loader override follow-up

- **Run:** Historical report in [original lines 106–109](https://github.com/gyldlab/keld/blob/0734b0c3b8ecb26690b2e26fbb96f3b6edc2e05b/docs/specs/gh1185-windows-file-origin.md#L106-L109): gh1185-p2-vite-q21-2026-10-30.
- **n:** One named follow-up (6); three per-document comparisons reported in section 9.
- **Environment:** Same device/runtime; Vite 8.3.5 fixture.
- **Limits:** Handler cost and loader override classification do not qualify the product path.

The original report and its limitations remain in the source history, design, and performance parts.

### E-14: Retirement hold cost and correctness

- **Run:** Historical report in [original lines 109–111](https://github.com/gyldlab/keld/blob/0734b0c3b8ecb26690b2e26fbb96f3b6edc2e05b/docs/specs/gh1185-windows-file-origin.md#L109-L111): gh1185-p2-hsoz-2026-10-30.
- **n:** Two named follow-ups (7 and 8); replication four blocks, n = 120 per arm.
- **Environment:** Same device/runtime; A/A arm in the preregistered replication.
- **Limits:** AC-20 (a)–(c) failed for the chosen design; B8 remains reopened.

The original report and its limitations remain in the source history, design, and performance parts.

### E-15: WRR versus ContentLoading census

- **Run:** Historical report in [original lines 111–115](https://github.com/gyldlab/keld/blob/0734b0c3b8ecb26690b2e26fbb96f3b6edc2e05b/docs/specs/gh1185-windows-file-origin.md#L111-L115): gh1185-q24-wrr-order-2026-10-30.
- **n:** 25,440 at-risk WRRs plus 12,840 busy-STA WRRs; forced adverse order 90/90 per arm.
- **Environment:** WebView2 156.0.4314.50; Windows 10.0.26300.9711; one host.
- **Limits:** Sampled order is not a guarantee. Fetch/XHR/module/@import subresources were not sampled.

The original report and its limitations remain in the source history, design, and performance parts.

### E-16: Case-flag read probes

- **Run:** Historical report in [original lines 115–121](https://github.com/gyldlab/keld/blob/0734b0c3b8ecb26690b2e26fbb96f3b6edc2e05b/docs/specs/gh1185-windows-file-origin.md#L115-L121): gh1185-r17-case-flag-probe-2026-10-31.
- **n:** n = 1 run per script; ten reads returned zero.
- **Environment:** Python ctypes and WSL scripts; no Keld, WebView2 or Rust binary; OS build not recorded.
- **Limits:** No read of a set flag; no elevated or Developer Mode proof; malformed WSL share paths.

The original report and its limitations remain in the source history, design, and performance parts.
