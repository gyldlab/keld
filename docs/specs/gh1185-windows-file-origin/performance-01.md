# GH-1185: Original performance observations and gates (1/1)

Part of: [index](index.md)
Owns: Original lines 2385–2434; Original performance observations and gates

## 9. Perf impact: Original performance observations and gates (1/1)

### 9. Perf impact — P1 measured; B8 reopened by E14

Budget: architecture 01 §5 cold start → first paint; > 5 % against Chromium's own file
loader (arm e) needs a written waiver. Metric used by E8–E10: `navToReady` (`Navigate()` → the
page's double-rAF beacon after `load` and the last chain script). E8's first paint is the
"Loading..." spinner before the large scripts (+0–8 ms on 68–80 ms) and is not
decision-grade.

| Atom | E8–E10 result |
| --- | --- |
| Census | E8 workload: 19 `file:` requests and 24,119,045 B per load (18 files; `app.min.js` 9,865,843 B, `stencils.min.js` 7,688,864 B); by context 1 × document, 3 × stylesheet, 2 × image, 11 × script, 2 × other, **0 × `fetch`/XHR** (E10); 0 non-`file:` requests raised; no preload, so draw.io's later UI loads (and any `fetch`/XHR they issue) are outside it |
| Work | Host STA work per load in the serving arms: a 20.1, b 9.2, c 4.7, d 7.9 ms (cold medians); `hs` 6.9 ms; verification 200.7 µs median / 302.3 µs p95 per request (E9 `v`) |
| Queue/copy | served bytes cost ~6.1–6.5 ms/MB (r² ≥ 0.99; arms a/b/c/d/al alike, so not threading, Host buffering or `Content-Length`; location inside WebView2's response-body path INFERRED); arm a's `SHCreateMemStream` copy on the STA; arm d's `IStream` read off the STA |
| Clock | `Instant` (QPC), `Navigate()` → beacon; the product-boot pre-spawn clock is **unmeasured** |
| Statistic | median, p95, percentile bootstrap CI (10,000 resamples) of the ratio of medians and of paired differences; 2 warm-up + 30 measured rounds per arm per class, arms rotated per round; E9/E10 pool two independent blocks (n = 60); idle 96–97 % and no `rustc`/`cargo` during runs |
| Artifact | keld-research note 268, runs `gh1185-p1-serving-cost-2026-10-30` (E8), `gh1185-p2-diff-hybrid-2026-10-30` (E9), `gh1185-p2-hs-2026-10-30` (E10) |

Original table columns: Arm · `navToReady` vs e (ratio of medians, 95 % CI) · Verdict
- **Arm:** e Chromium file loader
- **`navToReady` vs e (ratio of medians, 95 % CI):** cold median 452.1 ms [436.1, 470.3] (E8); 449.0 ms (E10)
- **Verdict:** baseline, not shippable

- **Arm:** a/b/c/d Host serves every byte (sync; deferral + worker read; worker stream; chunked)
- **`navToReady` vs e (ratio of medians, 95 % CI):** cold +34.2 to +36.1 %, warm +34.4 to +35.3 %, CIs within [+28, +42] %; b 612.9 ms, +35.6 % [+29.5, +42.1]
- **Verdict:** rejected (§4.9)

- **Arm:** p WRR + walk-open, no response
- **`navToReady` vs e (ratio of medians, 95 % CI):** +0.34 % [−4.5, +5.2] cold; +0.45 % [−2.5, +2.8] warm
- **Verdict:** attribution: dispatch and the Host open are not the cost

- **Arm:** v verify-then-pass-through, every context
- **`navToReady` vs e (ratio of medians, 95 % CI):** +0.49 % [−2.4, +4.3] (E9 first pair); +2.67 % [−0.04, +4.75] (E9 follow-up); +2.77 % [+0.94, +3.68] (E10)
- **Verdict:** rejected (§4.9)

- **Arm:** vh = v + hold chain
- **`navToReady` vs e (ratio of medians, 95 % CI):** +3.2 % [−0.3, +6.6] (measured on v, not on h/hs)
- **Verdict:** recorded, not adopted

- **Arm:** h r6 hybrid (documents served; ran with the switch)
- **`navToReady` vs e (ratio of medians, 95 % CI):** +2.40 % [+0.26, +4.62] (E9); +2.52 % [+0.52, +4.37] (E10)
- **Verdict:** rejected: needs the switch (§4.9)

- **Arm:** hs (r7: documents and `fetch`/XHR served, no switch, no-`DELETE` root, final-path root)
- **`navToReady` vs e (ratio of medians, 95 % CI):** +3.54 % [+1.16, +4.68] pooled; blocks +2.12 % [−0.40, +6.51] and +4.11 % [+1.31, +5.30]; `hs` − `h` paired −1.8 ms [−11.8, +11.0]
- **Verdict:** rejected after E11 (CORS-mode loads fail; pass-through raced)

- **Arm:** hsm = hs + Host serves every script, module workload (E11: `index.html` + 257 ES modules, 2,930,290 B; metric `navToReadyHost` to the module graph's `load`)
- **`navToReady` vs e (ratio of medians, 95 % CI):** 158.5 ms [155.6, 167.8] vs `eaf` (Chromium's loader **with** the switch, not shippable) 206.6 ms [195.1, 214.0]: ratio −23.3 %, paired −40.9 ms [−51.3, −35.8]; Host STA 69.0 ms per load, per-request median 238.8 µs; `e` and `hs` cannot load the graph
- **Verdict:** `hso` serves the same 258 requests on this workload (every module request carries `Origin`; INFERRED)

- **Arm:** hsmn NC = hsm + 10 ms STA sleep per request
- **`navToReady` vs e (ratio of medians, 95 % CI):** hsmn − hsm +2705.6 ms [2700.8, 2713.5], predicted [2000, 3000]; per-request +10.33 ms in [9.5, 12]
- **Verdict:** passed

- **Arm:** hso (no hold), E12
- **`navToReady` vs e (ratio of medians, 95 % CI):** draw.io +2.93 % [+0.65, +3.95] vs e (E12 f4; e 427.0 ms) and +2.03 % [−0.54, +3.57] (f5; e 420.1 ms); modules −2.00 % [−4.82, +2.04] and −2.77 % [−6.64, +0.05] vs `hsm`
- **Verdict:** reference

- **Arm:** hsoh = hso + hold, `WebResourceResponseReceived` always registered
- **`navToReady` vs e (ratio of medians, 95 % CI):** draw.io +1.65 % [+0.59, +2.82] (pooled upper bound 2.82; blocks 5.19, 3.12) **PASS**; modules +5.72 % [+1.77, +9.53] vs `hsm` (blocks 9.09, 15.36) **FAIL**; attribution on modules: `hsor` − `hso` (handler, no hold) +11.1 ms [+4.7, +18.4], `hsoh` − `hsor` (the hold) +0.3 ms [−5.7, +4.2]
- **Verdict:** rejected

- **Arm:** hsod = hso + hold, handler registered only while a hold exists (r9 basis)
- **`navToReady` vs e (ratio of medians, 95 % CI):** draw.io +0.67 % [−1.65, +2.43] (blocks 4.47, 1.55) **PASS**; modules −1.51 % [−5.53, +1.23] (blocks 1.91, 3.67) **PASS** — with **0** holds on that workload, so the handler never registered; STA on draw.io 7.7 ms per load, longest block 2.9 ms
- **Verdict:** superseded by E13

- **Arm:** hsodr = hsod + re-registration at `NavigationStarting`, Vite 8.3.5 application (E13)
- **`navToReady` vs e (ratio of medians, 95 % CI):** per document vs `hso`: +7.27 / +6.17 / +8.49 %, pooled upper bounds 11.71 / 9.02 / 12.49 % **FAIL**; `hsor` − `hso` +7.2 ms (the handler), hold ≈ 0; the handler stays registered after the first hold
- **Verdict:** rejected

- **Arm:** **hsoz = hso + hold released at retirement/close, bound 256** (chosen, r10), E14 follow-up 7
- **`navToReady` vs e (ratio of medians, 95 % CI):** (c) Vite vs `hso` −3.47 / −1.21 / −2.26 % (upper 2.86 / 4.18 / 0.73) PASS; (a) draw.io vs `e` +3.72 % [+1.27, +7.67] FAIL; (b) modules vs `hsm` +7.63 % [+1.17, +11.68] FAIL; `hsoz` − `hso` +10.3 ms [−7.3, +23.6] and +10.4 ms [−6.1, +13.1]
- **Verdict:** (a), (b) FAIL

- **Arm:** `hsoz`, E14 follow-up 8 (pre-registered replication: 4 blocks, n = 120 per arm, A/A arm `hso2`)
- **`navToReady` vs e (ratio of medians, 95 % CI):** (a) +3.71 % [+0.69, +6.48] FAIL (per-block `e` medians 441–507 ms vs E12's 420–427); (b) +9.01 % [+4.70, +11.83] FAIL, with `hso` itself +6.78 % [+3.13, +10.10] vs `hsm` (E12: −2.0 %, −2.8 %); (c) doc0 +3.81 % [−2.09, +8.55], doc2 +3.59 % [−0.82, +7.92] FAIL; `hsoz` − `hso` +3.4 ms [−4.3, +13.8]
  (a), +1.2 ms [−5.1, +8.6] (b), +1.8 ms [+0.3, +7.0] (c doc0); A/A +0.87 % [−1.47, +2.73] (a), +1.65 % [−2.57, +4.08] (b); every NC passed (12/12 blocks). The registered analyser dropped the `hso2` label (regex); verdicts come from the registered code with the crashing line guarded, A/A numbers from a fixed copy (amendment written before data was
  read)
- **Verdict:** all three gates **FAIL**; the hold's own cost is small and sign-unstable (Vite had no A/A arm); A/A intervals exceed ±2.5 %, so indicative only

- **Arm:** hsa = Host serves every `file:` request (`keld dev`), E14
- **`navToReady` vs e (ratio of medians, 95 % CI):** draw.io +34.76 % [+31.20, +42.75] vs `e`; Vite fixture within ±1.5 % of `hso`
- **Verdict:** development mode only

- **Arm:** E12 NCs (+10 ms STA per request)
- **`navToReady` vs e (ratio of medians, 95 % CI):** draw.io blocks +140.4, +140.9 (f4), +134.6, +145.5 ms (f5) in [110, 170]; modules +2716.1, +2712.6 (f4), +2720.0, +2721.8 ms (f5) in [2000, 3000]
- **Verdict:** all passed

- **Arm:** hsn NC = hs + 10 ms STA sleep per request
- **`navToReady` vs e (ratio of medians, 95 % CI):** hsn − hs +136.6 ms [129.7, 147.4], pre-registered [110, 170]
- **Verdict:** passed (E9's hn − h: +134.2 ms [129.7, 143.7])

- **Arm:** g `Runtime.enable` from create (E1)
- **`navToReady` vs e (ratio of medians, 95 % CI):** additive and serving-independent: +164 to +178 ms (gb − b, ge − e); ge vs e +39.9 % [+34.9, +43.8]
- **Verdict:** **over budget: B14**


Limits the runs state: arm (f) (S1 round trip) was not run (needs a live compat role, B13);
E10's `h` and `hs` served documents used a permissive `default-src` policy; the chosen `hso` +
hold has no end-to-end number; E11's module arms used a synthetic module workload;
the workload issues no `fetch`/XHR before it stops, so `hs` served the same bytes as `h` and
the cost of Host-serving fetched bytes is unmeasured; E8's served responses carried
`Content-Type` only and E9's served documents a permissive `default-src` policy, so no number
includes a restrictive CSP's effect; one runtime, one device; r17's per-directory flag read has no
isolated number (AC-20 covers it). B8 was resolved by measurement
for `hs` and is **reopened by E14** for the chosen `hso`/`hsoz`; the T2 re-measurement with a
preload, arm (f) and the restrictive-CSP effect remain.
