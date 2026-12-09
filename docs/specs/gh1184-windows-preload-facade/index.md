# Spec: Windows WebView2 preload compatibility through a Host-enforced declared facade (GH-1184 W1, route D)

- Status: draft
- Tracker: GH-1184
- Owner: @amishabenramani
- Updated: 2026-12-06
- Pin: 08f6fb1eb7f0d9cfdf782dc0d02c8f734badcf89

Migration checkpoint only: source equivalence and independent review remain open.
No approval, implementation authorization, or merge permission follows from this split.

## 1. Goal & non-goals

An Electron application migrated with `keld migrate` runs its `contextIsolation: true`
preload against Keld's `contextBridge`/`ipcRenderer` facade inside a Windows WebView2
window, with the facade present before the first inline page script, while **every**
renderer-to-Host call is admitted by the Host alone: top-level `WebMessageReceived`, the
current per-document epoch nonce of a document whose identity was decided once at commit, a
browser-stamped `Source` that passes the per-call scheme/origin/root check (§4.4 step 3), and
an exact literal channel grant that `keld migrate` generated into `keld.permissions.jsonc` for
that window and that preload digest. Navigation is a manifest-declared, Host-enforced policy
separate from document eligibility. A preload that may narrow authority or hold
Host-delivered data in its own JavaScript is flagged statically by `keld migrate`; its window
receives no grants unless the developer attests, for that exact preload digest and that exact
main-code digest (§4.8 rule 3), that every flagged site narrows nothing. Without an
attestation nothing degrades silently, provided the recorded verdict is current — it is bound
to both digests and recomputed by release builds (§4.8 rule 3); with an attestation, a wrong
attestation silently loses the narrowing.
Default-deny is unchanged.

Observable outcome: on a real Windows device, a migrated application's page sees its
preload-published API at first inline, a granted call the page issues produces exactly one Bun
handler entry, and every forged, stale, framed, ineligible-document or ungranted call produces zero
Host/Bun effects with a typed refusal.

Non-goals:

- Any JavaScript-world separation on Windows. Route B (CDP `Page.createIsolatedWorld`
  behind a page `debugger;` pause) is named only as the documented escalation for gating
  preloads; it is out of scope and has no approved spec.
- macOS/Linux preload worlds (#484/#1155, KEL-142 own macOS); `<webview>` tags; a second
  bridge or transport beside the `window.keld` floor; Host-owned popup windows.
- The Windows preload source-integrity trust root (see §10 B-4: unowned).
- Arbitrary dynamic `contextBridge` graph parity, `sendSync`, `MessagePort` transfer,
  multiple preloads per window, Electron `webContents` navigation events.
- Conformance score changes (#464/#567 own cells; nothing here flips a row).

## Parts

This index summarizes the §8 gates. The first blocker part owns their full review prerequisites.

| Part | Owns | Load when |
| --- | --- | --- |
| [02-spec-refs.md](02-spec-refs.md) | §2 | Read §2 |
| [03-acceptance-01.md](03-acceptance-01.md) | Standing conditions; AC-1, AC-2, AC-3 | Read before any AC |
| [03-acceptance-02.md](03-acceptance-02.md) | AC-4, AC-5, AC-18 | Read ACs |
| [03-acceptance-03.md](03-acceptance-03.md) | AC-6, AC-7, AC-8 | Read ACs |
| [03-acceptance-04.md](03-acceptance-04.md) | AC-9, AC-10, AC-11 | Read ACs |
| [03-acceptance-05.md](03-acceptance-05.md) | AC-12, AC-13, AC-14 | Read ACs |
| [03-acceptance-06.md](03-acceptance-06.md) | AC-15, AC-19, AC-16 | Read ACs |
| [03-acceptance-07.md](03-acceptance-07.md) | AC-20, AC-21, AC-22 | Read ACs |
| [03-acceptance-08.md](03-acceptance-08.md) | AC-23, AC-24, AC-25 | Read ACs |
| [03-acceptance-09.md](03-acceptance-09.md) | AC-26, AC-27, AC-28 | Read ACs |
| [03-acceptance-10.md](03-acceptance-10.md) | AC-29, AC-30, AC-31 | Read ACs |
| [03-acceptance-11.md](03-acceptance-11.md) | AC-32, AC-33, AC-34 | Read ACs |
| [03-acceptance-12.md](03-acceptance-12.md) | AC-35, AC-36, AC-37 | Read ACs |
| [03-acceptance-13.md](03-acceptance-13.md) | AC-38, AC-39, AC-40 | Read ACs |
| [03-acceptance-14.md](03-acceptance-14.md) | AC-41, AC-42, AC-43 | Read ACs |
| [03-acceptance-15.md](03-acceptance-15.md) | AC-44, AC-45, AC-46 | Read ACs |
| [03-acceptance-16.md](03-acceptance-16.md) | AC-17 | Read ACs |
| [04-design-01.md](04-design-01.md) | §4.1–4.2 | Read §4 |
| [04-design-02.md](04-design-02.md) | §4.3 | Read §4 |
| [04-design-03.md](04-design-03.md) | §4.4 (first half) | Read §4 |
| [04-design-04.md](04-design-04.md) | §4.4 (sequence table) | Read §4 |
| [04-design-05.md](04-design-05.md) | §4.4 (response rules) | Read §4 |
| [04-design-06.md](04-design-06.md) | §4.5–4.7 | Read §4 |
| [04-design-07.md](04-design-07.md) | §4.8 (first half) | Read §4 |
| [04-design-08.md](04-design-08.md) | §4.8 (second half) | Read §4 |
| [04-design-09.md](04-design-09.md) | §4.9–4.10 | Read §4 |
| [05-boundaries.md](05-boundaries.md) | §5 | Read §5 |
| [06-tasks.md](06-tasks.md) | §6 tasks | Read §6 |
| [07-test-plan.md](07-test-plan.md) | §7 tests | Read §7 |
| [09-performance.md](09-performance.md) | §9 | Read §9 |
| [10-blockers-01.md](10-blockers-01.md) | §8 review prerequisites and §10 B-1 through B-8 | Read before review or approval |
| [10-blockers-02.md](10-blockers-02.md) | §10 B-9 through B-11 | Read blockers |
| [10-questions-01.md](10-questions-01.md) | §10 questions | Read questions |
| [10-questions-02.md](10-questions-02.md) | §10 questions | Read questions |
| [10-questions-03.md](10-questions-03.md) | §10 questions | Read questions |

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

## 8. Review gates triggered

The full original §8 gate conditions are preserved under [review prerequisites](10-blockers-01.md#review-prerequisites-original-section-8). They remain mandatory; this index does not approve or close any gate.

- Permission model: mandatory independent reviewer.
- Public API: mandatory.
- Wire protocol: #540 and GH-531 window-payload owners.
- unsafe: independent final-diff review.
- Dependency addition: yes; owner acceptance and dependency gate apply.
