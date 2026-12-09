# GH-1185: Request serving and header policy (2/2)

Part of: [index](index.md)
Owns: Original lines 1347–1412; Request serving and header policy

## 4. Design: Request serving and header policy (2/2)

**S1 app-declared headers (A15, A19).** The facade forwards `session.webRequest.
onHeadersReceived(filter, listener)` registration to the Host as a control message that
carries only "listener present"; **the Electron match-pattern matcher lives once, in the
facade**. When a listener is present the Host takes the WRR deferral for every **Host-served response**
(documents, `fetch`/XHR and CORS-mode loads) and asks the role (a pass-through classic script, stylesheet or image has
no Host response that could carry headers — INFERRED from the API surface, untested — so app
headers are **not** applied to them: a recorded divergence from Electron, whose
`onHeadersReceived` sees every response; T1 entry, AC-15 e; a request of those classes Host-served
only because of the 256-hold bound or a `CaseVariant` spelling keeps its release class, as under
`hsa`: no round trip, no app headers); the facade applies the app's `filter.urls` and replies
"unchanged" or the listener's headers; no listener → no round trip. Host-owned fields
(`Content-Length`, status line) are not overridable; `Content-Type` and the app's CSP are.
No wall-clock deadline while the role is alive: a slow role delays the page, as Electron's
blocking listener would; role retirement (`RoleGeneration` moved) fails every pending
request closed (`403`/empty) **once the role is known to be gone**; between the
`RoleGeneration` move and the successor's registration (or its explicit "no listener"), and
**only when the predecessor role had a listener**, the Host **holds** Host-served requests on the
STA FIFO behind their deferrals instead of refusing them, bounded by the existing recovery
deadline (when it trips, held requests are answered `403`/empty) and by
`MAX_HOST_SERVED_IN_FLIGHT` (a further request is answered `503`/empty); a held request keeps
its reservation, and a round trip that cannot be sent answers `403`/empty;
with no predecessor listener nothing is held (no round trip existed before the loss). A reply that carries the predecessor's `RoleGeneration` after the move is dropped, because round-trip correlations are keyed on it (§2); its request is held and asked of the successor like any other (AC-15 d″). The round trip is **not** one of #540's four CONTROL records (#1192 L145): it
needs its own bounded record type or a dedicated FIFO on the compat-control channel, with
a stated bound and an overflow rule that prefers holding on the STA FIFO over `403`, capped by
`MAX_HOST_SERVED_IN_FLIGHT` — owner decision (§10 B11). **Ordering (A19) — no seal; a TARGET that depends on W2.** The compat
boot model this relies on **does not exist on Windows today**: `app_session.rs:3431-3438`
returns `KELD-CORE-034` "schema 2 is supported on macOS only", `:1340-1351` refuses on
Linux/Windows, `AppReadyTrigger::HostInitialized` is `cfg(macos)` (`:2383` is the macOS
boot; `:4604`, `:4636-4637`), and merged #1286 pins that refusal. W2 (gh1188 at `231a212a`, merged from #1280 head `421b0125`, r19: its T1 Ready without a window behind a debug test admission,
its T2 the D7 release proof and D2's product admission, its T3 the in-loop build D4 with the derived
managed-window flip) plans exactly this: `validate_windows_boot_files` admits `InitialWindow::None`,
`create_app` is skipped for facade boots, `HostInitialized` is widened to Windows and
emitted at the first loop turn, windows are built in-loop from a factored create, and
"registry windows here load an empty document" with file-origin `loadURL` deferred to W3
(gh1188 L54–55; AC "Zero windows at Ready" L203; D2–D4 L1038–1040). Under that target: a
compat boot creates no window at boot, Bun's `app.whenReady()` resolves on
`HostInitialized`, the application registers `session.webRequest.onHeadersReceived` (the
Electron-correct place; the pinned application does so inside `whenReady().then`,
`electron.js` L987–L994), then creates its `BrowserWindow` and calls `loadURL(file:)`.
**Requirement (not a fact about today's code):** the registration and the `loadURL` MUST
travel as two records on **one FIFO** whose order the Host preserves — today window
commands go through `invokeWindow` (`browser-window.ts` L7–16, L539, L656) and no
`webRequest` or `loadURL` facade exists, so T5/T4 make this ordering a tested property, not
an assumption (AC-15 a). **Host seam for `loadURL(file:)` on Windows:** W3 owns the Host
side (as W2 assumes): the `HostLoad { view, url, attempt }` command of §4.10 with the A″
pre-check and the entry exemption; the facade vocabulary (`loadURL`/`reload`/`stop`,
promise semantics) stays with #539/#459. r3's "registrations sealed" record stays
withdrawn (it preceded every Electron-correct registration; after `ready` it would deadlock
`ready` ← Host Ready ← navigation ← seal; `KELD-WV-005` is the renderer hang guard summed
into `WEBVIEW2_STARTUP_BOUND`, not a phase). The `create_app`/`navigate_initial` path
(`app_session.rs:3650-3667`) remains only for schema-1 renderer-descriptor boots; there a
`webRequest` registration is **refused typed** (`KELD-COMPAT-*`, registry owner) because
no Host-navigated first document can be covered, so "baseline only" is enforced, not
assumed. **Recovery:** held as above when the predecessor had a listener; the successor's
"no listener" is the Host-observable fact that its `ready` callbacks drained (the facade
posts `listeners-settled` after `whenReady` resolution) without a registration (AC-15 d/d′).
Until W2's T1, T2 and T3 land D2–D4 on Windows, AC-1 (ii), AC-2 (ii), AC-15's listener cases and AC-8 (g)/(h) are **blocked** (§10 B13). The Keld baseline CSP is always emitted as its own header on every
`DOCUMENT`-context response (CSP3: every policy enforced; AC-16); its content belongs to arch
03 §2 `web.csp` and its owner; W3 contributes probe P4 for `'self'` under an opaque-origin
`file:` document (§10 Q5). Chromium enforces the served document's policy on its
subresources (E9 with the switch, E10 `hs` without it: identical outcomes; E11 cross-directory
12/12; AC-25), so baseline and app policies MUST admit in-root `file:` subresources with `'self'`
or nonces (hashes UNTESTED) and never rely on a `file:` host-source, which this runtime did not
match (an exact `file:///<root>/…/ext.js` source blocked that script — a runtime quirk; CSP3
would admit it). CSP is not the containment boundary (above).
