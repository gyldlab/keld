# Spec: Windows WebView2 `file://` navigation, app-code resource containment, honest navigation signals and settled `executeJavaScript` (GH-1185 W3)

- Status: draft
- Tracker: GH-1185
- Owner: @amishabenramani (real Windows operator)
- Updated: 2026-10-31
- Pin: 457a9c3b37f71179f167bd1f8c706c461cc4c479

## 1. Goal & non-goals

The draft specifies genuine Windows file-origin loading, verified app-code containment, truthful navigation signals, and settled evaluation. It remains a proposal for all Electron file-origin applications. The complete original goal, non-goals and delivery conditions are in [refs-scope-01.md](refs-scope-01.md). The original revision history and
probe limitations are in [refs-history-01.md](refs-history-01.md).

The [original immutable flat source](https://github.com/gyldlab/keld/blob/0734b0c3b8ecb26690b2e26fbb96f3b6edc2e05b/docs/specs/gh1185-windows-file-origin.md) is preserved by Git history. Its SHA-256 is c390ae7007a6e84f4b62cc82e8adf1d6a107216129fda936f4ad8eceac4624a6. Canonical AC, T, B and Q headings retain the original numeric identities. Existing
historical shorthand and foreign-owner references retain their meaning; the source text governs each original control and stage gate.

## Parts

| Part | Owns | Load when |
| --- | --- | --- |
| [refs-history-01.md](refs-history-01.md) | Original lines 3–137 | Original revision and evidence history (1/1) |
| [refs-scope-01.md](refs-scope-01.md) | Original lines 138–232 | Original goal, non-goals and delivery conditions (1/1) |
| [refs-owners-01.md](refs-owners-01.md) | Original lines 233–380 | Governing contracts and source owners (1/1) |
| [acceptance-context-01.md](acceptance-context-01.md) | Original lines 381–438 | Original acceptance context and gates (1/1) |
| [acceptance-01.md](acceptance-01.md) | Original lines 439–450 | Original acceptance matrix (1/3) |
| [acceptance-02.md](acceptance-02.md) | Original lines 451–462 | Original acceptance matrix (2/3) |
| [acceptance-03.md](acceptance-03.md) | Original lines 463–472 | Original acceptance matrix (3/3) |
| [design-atoms-01.md](design-atoms-01.md) | Original lines 473–527 | Atomic decomposition and input decisions (1/1) |
| [design-opener-01.md](design-opener-01.md) | Original lines 528–722 | File opener and containment (1/1) |
| [design-url-01.md](design-url-01.md) | Original lines 723–940 | URL parsing and document correlation (1/1) |
| [design-serving-01.md](design-serving-01.md) | Original lines 941–1346 | Request serving and header policy (1/2) |
| [design-serving-02.md](design-serving-02.md) | Original lines 1347–1412 | Request serving and header policy (2/2) |
| [design-signals-01.md](design-signals-01.md) | Original lines 1413–1640 | Navigation signal and attribution (1/1) |
| [design-eval-01.md](design-eval-01.md) | Original lines 1641–2019 | Settled evaluation and custody (1/1) |
| [design-other-01.md](design-other-01.md) | Original lines 2020–2185 | Scheme, alternatives, types and resource bounds (1/1) |
| [boundaries-01.md](boundaries-01.md) | Original lines 2186–2199 | Implementation boundaries (1/1) |
| [boundaries-gates-01.md](boundaries-gates-01.md) | Original lines 2331–2384 | Detailed original review gates (1/1) |
| [tasks-01.md](tasks-01.md) | Original lines 2200–2303 | Original staged task gates (1/1) |
| [test-plan-01.md](test-plan-01.md) | Original lines 2304–2330 | Original verification matrix (1/1) |
| [evidence-01.md](evidence-01.md) | Source-derived evidence summary | Historical reported evidence metadata (1/1) |
| [performance-01.md](performance-01.md) | Original lines 2385–2434 | Original performance observations and gates (1/1) |
| [blockers-01.md](blockers-01.md) | Original lines 2435–2686 | Original approval and qualification blockers (1/1) |
| [questions-01.md](questions-01.md) | Original lines 2687–2857 | Original questions and unknowns (1/1) |

## Current blockers

- B-1
- B-2
- B-3
- B-4
- B-5
- B-6
- B-7
- B-8
- B-9
- B-10
- B-11
- B-12
- B-13
- B-14
- B-16
- B-17
- B-18
- B-19
- B-20
- B-21
- B-22

## 8. Review gates triggered

Unsafe, public API, permission model, and wire protocol are mandatory. Dependency addition: none; the original feature additions and independent review scope are retained in [boundaries-gates-01.md](boundaries-gates-01.md).
