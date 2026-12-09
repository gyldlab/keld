# GH-1185: Original goal, non-goals and delivery conditions (1/1)

Part of: [index](index.md)
Owns: Original lines 138–232; Original goal, non-goals and delivery conditions

## 2. Spec refs: Original goal, non-goals and delivery conditions (1/1)

### 1. Goal & non-goals

On Windows the Host loads a migrated application's document with
`Navigate(file:///<admitted root>/<entry>)` and **verifies every `file://` request** of that
window against a session-pinned handle to the admitted app-code root (one parser, one
no-follow walk). It then answers by request kind (**hso**, §4.5). **Host-served** from the
verified handle, with Host-owned `Content-Type`/`Content-Length` and app-declared headers
(documents also with the Keld baseline CSP): every document (`ResourceContext` 1: top-level,
frame, `<object>`, `<embed>`), every `fetch`/XHR (7; 8 should a runtime report it) and every
**CORS-mode load** — a request whose `WebResourceRequested` headers carry `Origin` (module
scripts, `import()`, `modulepreload`, `crossorigin` scripts, images, stylesheets and font
preloads), and every request whose admitted-root prefix is not spelled ordinal-exact (§4.4).
**Verified and held**: every other request (classic script, stylesheet, image,
font, media, other) — the Host keeps the verification handle open (share `READ` on the leaf,
no-`DELETE` handles on every directory component), sets no response, lets Chromium's loader
open the same pinned object, and releases the hold only at document retirement or webview
close (at most 256 holds per webview; beyond that the Host serves); under `keld dev` the Host
serves every `file:` request. Every containment refusal is `403`/`404` with an
empty body; a capacity outcome is `413` or `503`, empty, exactly once per request (§4.5). Keld is the **sole owner of browser arguments**: it sets none, its `keld dev`
launcher removes every variable whose name starts with `WEBVIEW2_` in any letter case from the
Host's environment, `keld-wv` refuses to create each WebView2 environment while any such
variable is present (both enumerate with `std::env::vars_os()`, §4.5), and the Host refuses to start when a
WebView2 loader policy that injects arguments or replaces the profile is set, or a user-scoped one selects the runtime (A22), because
`--allow-file-access-from-files` lets workers read outside the root without raising
`WebResourceRequested` and an inherited `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` injects it
(E10, E11). It also refuses to create the environment when the runtime the loader selects
fails the allowed-writer rule (§4.5 rule (3), B20). For the verified name no object outside the root, no reparse point, no shell link
(`.lnk`), no ADS spelling and no `~` 8.3 spelling is admitted (the short-name residual is in
§4.4's table); CSP is enforced but is **not** the
containment boundary (§4.5). The residuals that remain are stated with the principals that can
use them (§4.5). Rejected: r1–r5 (Host serves every byte, +34–36 % `navToReady`), r6 (needs the
switch), r7 `hs` (module scripts and CORS-mode loads fail, and pass-through raced) (§4.9, §9).
The Host also emits Electron `webContents` navigation events that are each tied to one
WebView2 navigation and one Host-served document, and returns real settled
`executeJavaScript` values whose delivery is scoped to the document generation and the Bun
role generation current at dispatch. Nothing degrades silently: a Host whose CDP capability
self-test fails refuses to start the application with a typed error (AC-13); if B17's premises
fail, `executeJavaScript` is a typed capability refusal instead (§4.7 step 1), and it does not
ship before B21 (§4.7 step 4).

Observable outcome on a real Windows device, once the delivery condition below holds: an application loaded from `file://` keeps
its genuine `file:///…/index.html` URL (probe: no virtual-host rewrite; `self.origin ==
"null"`, re-measured in E10's no-switch rows under every host mode, with `location.origin ==
"file://"`); every out-of-root, aliased or malformed `file://` request is answered `403` with
an empty body and the outside sentinel's nonce never appears in the page; every allowed
request delivers exactly the file the Host verified (E9–E11); a `file:` worker cannot be
constructed from a `file:` document (`SecurityError`, as in plain WebView2 — a divergence
from Electron, §4.5); `did-start-
navigation`, `will-navigate`, `did-navigate`, `dom-ready`, `did-finish-load`,
`did-fail-load` and `did-stop-loading` arrive in the facade with the emission rules Electron
v45.1.0 applies (§4.6); an awaited `executeJavaScript` promise settles with the page's
completion value, and a result for a replaced document is never newly admitted: unless its
final writer admission won before the revocation (then only its original caller may observe
it late, with its own generation's provenance, Q25), the correlation gets exactly one logical
terminal decision and at most one terminal wire result on a live link (§4.7 step 4, B21).

Non-goals:

- A virtual host, a custom scheme, or any rewrite of the application's `file://` URL
  (#1185 non-goal; W1 #1307 AC-5/#1307 AC-18 rely on the genuine URL).
- Navigation **policy** for non-`file:` destinations (`https:`, `data:`, `blob:`,
  `about:`): §4.8 names the owner; W3's filter never raises `WebResourceRequested` for them.
- A second navigation-generation counter or a second value codec: the generation is
  #1192's checked `u32` document generation plus the existing `RoleGeneration`
  (`crates/keld-runtime/src/role.rs:189`); the value codec is #1190's. §4.7 records a
  recommendation and §10 B3 makes the eval-result domain and bound an owner decision.
- Any navigation replay by the Host. A page-initiated navigation is allowed or cancelled
  on its original `NavigationStarting`; the Host never re-issues it (§4.6), nor, since r13, its
  own attempt (an attempt that cannot be attributed fails to its caller, §4.6 rule 1).
- `asar` archives: Keld packages from source; no `asar` reader exists in `crates/`,
  `packages/` or `docs/` (grep 2026-10-29). Not in scope.
- macOS/Linux loading paths (#542/KEL-142 own macOS; Linux UNKNOWN); `<webview>` tags;
  `will-frame-navigate`, `will-redirect` and `did-frame-*` events; `webContents` methods
  beyond `executeJavaScript` and the events above (`stop`, `reload`, `loadURL` facade
  vocabulary stay with #539/#459); screen/menu/dialog scope.
- Workers under `file://`: WebView2 156 refused the probe's **dedicated** `new Worker`
  from a `file://` document with `SecurityError` (`www/app.js` L93); shared and service
  workers were **not attempted** (note 268), so their behaviour under `file://` is UNKNOWN
  and the environment-level worker filter below is coverage, not evidence. The environment-level worker filter in §4.5 keeps coverage
  for a future runtime; the probe cannot show it (§3 AC-22).
- Conformance score changes (#464/#567 own cells; nothing here flips a row).

**Delivery condition (r13, stated plainly).** W3 delivers **no** Windows `file:` application
unless Q22 (a) and (b) both pass on the supported runtime (B18, B19): without (a) no Host
`file:` attempt is admissible — the schema-1 boot `Navigate` included — and without (b) no
`file:` document is credited Host-served. In-root page-to-page navigation (`in-root:**` and
literal forms) stays cancelled at +0 until Q27 passes or the owner accepts that divergence
(B19). A compat window (schema 2) also needs B22 (a) and (b) (r18): until its entry source and
the window-key contract are recorded, a production compat view has no entry and no bound
policy, so every Host `file:` attempt in it is a typed refusal at +0 (§4.6 rule 4). B22 (b)
binds a schema-1 view's policy too (r18r): until it is recorded, from T4 every page-initiated
navigation in that view, `https:` included, is cancelled at +0, and its boot `Navigate` and `onLoss`
reload-entry keep the entry exemption only if B22 (a) confirms the descriptor's `renderer` path.
`executeJavaScript` additionally waits on B3, B14, B17 and B21 (§6 T3).
