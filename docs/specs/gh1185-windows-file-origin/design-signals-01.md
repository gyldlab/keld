# GH-1185: Navigation signal and attribution (1/1)

Part of: [index](index.md)
Owns: Original lines 1413–1640; Navigation signal and attribution

## 4. Design: Navigation signal and attribution (1/1)

### 4.6 Navigation signals and `will-navigate`

**Oracle facts (Electron v45.1.0):** `did-start-loading` (`DidStartLoading`, L2599) and
`did-start-navigation` (`DidStartNavigation` observer, L2752) are emitted before the
navigation throttle runs; `will-navigate` is emitted by `ElectronNavigationThrottle::
WillStartRequest` only when the navigation is renderer-initiated and in the main frame
(throttle L42–62), never for `loadURL`/`back` (docs L270–276); a vetoed navigation is
`CANCEL` → `ERR_ABORTED`, for which `DidFinishNavigation` emits **no** `did-fail-load`
(L2932–2933) and nothing commits (L2872); `did-stop-loading` follows (L2620); `did-navigate`
is emitted at commit with the response headers' status (L2907).

**Mapping (per top-level `NavigationId`; generation stamped; nothing synthesized):**

Original table columns: Electron event · WebView2 source · Rule
- **Electron event:** `did-start-loading`
- **WebView2 source:** `NavigationStarting` (top-level), **before** the policy decision
- **Rule:** also for navigations the Host then cancels

- **Electron event:** `did-start-navigation(url, isInPlace=false, isMainFrame=true)`
- **WebView2 source:** same event, before the policy decision
- **Rule:** matches Electron's observer-before-throttle order

- **Electron event:** `will-navigate(url)`
- **WebView2 source:** `NavigationStarting` classified page-initiated (below), `NavigationKind == NEW_DOCUMENT`, `IsRedirected == FALSE`
- **Rule:** notification only; `preventDefault()` is not consulted by the Host (no deferral exists); emitted whether the Host allows or cancels

- **Electron event:** `did-navigate(url, httpResponseCode, httpStatusText)`
- **WebView2 source:** `ContentLoading(n)` with `IsErrorPage == FALSE` **and no Host refusal (`403`, `404`, `413`, `503`) DOCUMENT record for `n`**; status from the Host's own served record for `file:`; for allowlisted remote documents from `HttpStatusCode` at `NavigationCompleted` (`ICoreWebView2NavigationCompletedEventArgs2`; no
  `WebResourceResponseReceived` handler, whose registration E12/E13 measured at +7–11 ms per module-heavy load; `httpStatusText` is empty — a T1 divergence, as is the later ordering)
- **Rule:** —

- **Electron event:** `did-navigate-in-page(url, isMainFrame=true)`
- **WebView2 source:** `SourceChanged(IsNewDocument == FALSE)` + `HistoryChanged`
- **Rule:** +0 generation; no `will-navigate`

- **Electron event:** `dom-ready`
- **WebView2 source:** `DOMContentLoaded` (top-level)
- **Rule:** —

- **Electron event:** `did-finish-load`
- **WebView2 source:** `NavigationCompleted(n, IsSuccess == TRUE)` **and no Host refusal (`403`, `404`, `413`, `503`) DOCUMENT record for `n`** (a committed empty error body never finishes "loading" in Electron's sense)
- **Rule:** —

- **Electron event:** `did-fail-load(errorCode, errorDescription, validatedURL, isMainFrame=true)`
- **WebView2 source:** Exactly one per `NavigationId`, decided at `NavigationCompleted(n)`: a Host refusal DOCUMENT record for `n` **takes precedence** (emitted once, whatever `IsSuccess` says, including `IsSuccess == TRUE` for a committed empty body); otherwise `IsSuccess == FALSE` with `WebErrorStatus ≠ OPERATION_CANCELED`
- **Rule:** Host `404` → `-6`; Host `403` → `-10`; Host `413` → `-8` (`ERR_FILE_TOO_BIG`, "The file is too large."); Host `503` → `-12` (`ERR_INSUFFICIENT_RESOURCES`, "There were not enough resources to complete the operation."; both `net/base/net_error_list.h` L52–53, L65–66 at `chromium/chromium` tag `156.0.8078.49`, the Chromium of Electron
  v45.1.0's `DEPS`); **cancelled navigations emit nothing** (`OPERATION_CANCELED` 14 ≙ `ERR_ABORTED`); remaining `COREWEBVIEW2_WEB_ERROR_STATUS` values → the table T4 lands, verified by #537's recorded cells (AC-7)

- **Electron event:** `did-stop-loading`
- **WebView2 source:** after `did-finish-load`, after `did-fail-load`, or after `NavigationCompleted(n, OPERATION_CANCELED)`
- **Rule:** the facade's `isLoadingMainFrame()` turns false here; `executeJavaScript`'s load wait keys on it


**`will-navigate` under WebView2 (A10).** Constraint set: `NavigationStartingEventArgs`
has no deferral, so `Cancel` must be decided on the STA without Bun; the allowlist must be
evaluated on the original event before any generation change (#1192 L107: page-initiated
start/cancel is +0; a trusted Host load is +1 before the engine call and revokes the live
document, L110–112 — which is why any replay would kill IPC on a refused or failed
destination and contradict W1 #1307 AC-10). Designs scored (0–10; confidence of the chosen 0.75):

Original table columns: Design · Fidelity: veto-all listener · Fidelity: conditional listener · Fidelity: no listener · Honesty · Generation/IPC safety · Complexity · Mean
- **Design:** (C) r1 cancel-and-replay (every page navigation)
- **Fidelity: veto-all listener:** 7
- **Fidelity: conditional listener:** 7
- **Fidelity: no listener:** 3 (replays without a listener)
- **Honesty:** 5
- **Generation/IPC safety:** **1** (+1 before allowlist; history/POST/redirect corruption; loops on canonicalization mismatch)
- **Complexity:** 3
- **Mean:** 4.3

- **Design:** (B) default-deny all page-initiated top-level
- **Fidelity: veto-all listener:** 10
- **Fidelity: conditional listener:** 3
- **Fidelity: no listener:** 2
- **Honesty:** 7
- **Generation/IPC safety:** 10
- **Complexity:** 9
- **Mean:** 6.8

- **Design:** (D) reviewer hybrid: no listener → allowlist; veto-all listener (classifier) → cancel + notify; conditional listener → replay `NEW_DOCUMENT` only, page-attributed generation (#1192 amendment)
- **Fidelity: veto-all listener:** 9
- **Fidelity: conditional listener:** 7
- **Fidelity: no listener:** 9
- **Honesty:** 7
- **Generation/IPC safety:** 6 (replay still re-issues; POST/referrer lost; needs B2 amendment)
- **Complexity:** 4
- **Mean:** 7.0

- **Design:** (E) hybrid without replay: listener present → cancel every page-initiated `NEW_DOCUMENT` + notify; no listener → allowlist
- **Fidelity: veto-all listener:** 10
- **Fidelity: conditional listener:** 4
- **Fidelity: no listener:** 9
- **Honesty:** 8
- **Generation/IPC safety:** 10
- **Complexity:** 8
- **Mean:** 8.17

- **Design:** (A′) r2: allowlist-first, notification-only, derived allowlist — **but every in-root `file:` target counted as on-allowlist**
- **Fidelity: veto-all listener:** 4 (with in-root always allowed, "entry only" cannot stop a user-content link from reloading the entry with an attacker-chosen query or reaching any vendored in-root HTML; Electron checklist #13 disappears for in-root targets)
- **Fidelity: conditional listener:** 6
- **Fidelity: no listener:** 9
- **Honesty:** 6
- **Generation/IPC safety:** 10
- **Complexity:** 8
- **Mean:** 7.17

- **Design:** (A″) r3: allowlist governs every page-initiated target incl. in-root, **query cut**
- **Fidelity: veto-all listener:** 7 (an `entry` form still admitted `index.html?attacker=1`, which a veto-all listener cancels in Electron; W1 treats the query as non-identity, so the attacker-query document would have received the epoch)
- **Fidelity: conditional listener:** 8
- **Fidelity: no listener:** 9
- **Honesty:** 8
- **Generation/IPC safety:** 10
- **Complexity:** 7
- **Mean:** 8.17

- **Design:** **(A″) r4: the derived allowlist governs EVERY page-initiated top-level target including in-root `file:`; `file:` forms match components AND query; targets split by who chose them (Host attempts to the window's entry always admissible)**
- **Fidelity: veto-all listener:** 10 (the `none` form cancels every page navigation, entry-with-query included, as the listener did)
- **Fidelity: conditional listener:** 8 (a literal is lifted only when every predicate guarding the allow path is a URL predicate and keeps that predicate's query constraint; anything else `none` + flag/attestation)
- **Fidelity: no listener:** 9 (no listener → `in-root:**`, Electron's default)
- **Honesty:** 9
- **Generation/IPC safety:** 10 (no Host load, no replay, +0 on cancel; allowlist before any +1; entry always reachable for recovery)
- **Complexity:** 6
- **Mean:** **8.67**


Means are over the six numeric columns. **Decision: (A″, r4).** The rule, stated so W1 can
quote it verbatim:

> **W3 navigation rule (A″).** Navigation targets are split by **who chose them**.
> **Page-initiated** top-level navigation proceeds iff the target matches the window's
> `web.navigation.allow`. For a `file:` target the match is on the components
> `file_url_root_relative(target, admitted_root)` returns **and on the query**; the fragment
> is ignored; a parser failure is off-allowlist, and in-root membership is necessary, not
> sufficient. The `file:` allow forms are `none` (no page-initiated `file:` navigation at all
> — what a veto-all or unreadable `will-navigate` listener derives), a literal in-root
> component path carrying the query constraint of the application predicate it was lifted
> from (an exact query, or "no query"), and `in-root:**` (every in-root regular file, any
> query — what the absence of a listener derives). Non-`file:` entries use the vetted
> manifest matcher. **Components** are compared with the parser's one component equality
> (per-component NFC + `CompareStringOrdinal` ignore-case, the R7 class), which
> `keld-guard` exports and every consumer — allow forms, attribution, W1 eligibility — uses;
> **queries** are the raw serialized query of the engine-reported URI and compare ordinal
> byte-exact (`?mode=Edit` does not admit `?MODE=EDIT`, `%41` does not equal `A`), never
> through the component equality and never as identity. "The window's entry" is the
> entry resource bound to the window, and its source is an open owner item (§10 B22 (a); W1
> proposes #1192 for its derivation, which #1192 does not yet state). For a schema-1 renderer boot the boot descriptor names the document
> (`InitialWindow::Renderer`, `app_session.rs:1450-1451` at `457a9c3b`), which AC-1 (i) loads;
> treating that path as the entry is W3's reading (INFERRED), for B22 (a)'s owner to confirm. For a compat window no
> source exists (r18): r17 cited "the window's generated entry resource in W1's window
> mapping", but that mapping writes no entry (W1 `6ab2dc9d` L1746: "No key today", BLOCKED).
> Until B22 (a) is recorded a compat window has no entry, so none of its Host attempts gets the
> entry exemption below and each is checked against the allowlist (rule 4), fail closed.
> The decision is taken on the original `NavigationStarting`, before any generation change:
> off-allowlist → `Cancel`, generation +0, the live document and its IPC survive;
> on-allowlist → proceed, generation +1 only at commit. `will-navigate` is a notification
> only; `preventDefault()` is not consulted. The Host never replays a page navigation.
> **Host attempts** (the boot `Navigate`, an `onLoss` reload, the application's
> `loadURL`/`reload`) to the window's **entry components are always admissible, whatever the
> query** once rule 1 attributes the event to that attempt by causal proof (never by URI or
> order); any other Host target is checked against the same allowlist **before** its +1 — an
> off-allowlist Host attempt is a typed refusal at +0, never a revoked document. Redirect hops
> of an admitted Host attempt are checked too; a cancelled hop fails that attempt closed
> (#1192 L112), which is a stated divergence, not an exemption.

Rules, applied on the original `NavigationStarting` in this order:

1. **Attribution (r13).** A `NavigationStarting` is Host-initiated only when it is causally
   bound to one Host-issued attempt. URI equality and event order never grant the Host
   exemption, an epoch or, for a `file:` attempt, a settlement (r11 and r13, 0monish 4423613624: a page
   `location.assign(entry?x)` racing a pending Host `loadURL(entry?x)` presents inputs
   identical to the Host's, and r12's provisional first-event attribution let such a page
   document commit and call IPC before any ambiguity was visible). The mode is fixed per
   runtime by a pinned T2 result (Q22), never per event.
   (i) **Header-proven mode.** Every Host `file:` attempt — the boot `Navigate`, the app's
   `loadURL`, an `onLoss` reload-entry (a navigation to the entry URL, never `Reload()`) and the
   app's `reload()` of a `file:` document — is issued with `NavigateWithWebResourceRequest`
   (`ICoreWebView2_2`, `bindings.rs` L41075; `GET`, no body) carrying `X-Keld-Host-Attempt:
   <128-bit nonce>`. Microsoft: "This lets you provide post data or additional request headers
   during navigation. The headers in the WebResourceRequest override headers added by WebView2
   runtime except for Cookie headers. Method can only be either "GET" or "POST"."
   (`icorewebview2_2`, git `38bc5e98`); it says nothing about `file:` (UNKNOWN, Q22). The Host
   attributes only the `NavigationStarting` whose `RequestHeaders` ("The HTTP request headers
   for the navigation", `icorewebview2navigationstartingeventargs`) carry that nonce, single
   use; page script cannot add a header to a top-level navigation (INFERRED: no web API sets
   request headers on a navigation; Q22 (a) measures the page side). A redirect hop keeps the
   attributed `NavigationId` ("`IsRedirected` while an attempt is pending" is not used). An
   event without the nonce is page-initiated even while an attempt is pending — never a
   fallback to URI attribution. An attempt whose nonce has not appeared when another top-level
   navigation commits, or within `HOST_ATTEMPT_START_BOUND`, fails to its caller with a
   typed `KELD-*` and is never re-issued; #1192's attempt-failure row applies (L112). **T2 owns
   (r17)** the nonce, this deadline and this failure terminal; T4 adds callers, not the deadline.
   The bound is `keld_wv::INITIAL_MILESTONE_DEADLINE` (15 s, `crates/keld-wv/src/lib.rs:47`), a
   Host deadline on the STA event loop like the initial-navigation deadline
   (`crates/keld-wv/src/webview2/mod.rs:3240`); for the schema-1 boot attempt the typed failure is `KELD-WV-005`. A
   nonce-bearing event after its attempt failed is expired: rule 2 decides it as page-initiated.
   **Issue order (r17):** (1) rule 4's pre-check (T4; T2's boot attempt targets the entry);
   (2) create the `ICoreWebView2WebResourceRequest` and its header — a failure is a typed refusal
   at +0; (3) register the nonce and arm the deadline, with `MAX_PENDING_HOST_ATTEMPTS` = 1
   unattributed attempt per webview, a further attempt being a typed refusal at +0 (a T1
   divergence: Electron's later `loadURL` supersedes); (4) #1192's +1; (5) issue the navigation —
   a failed call is an attempt failure (L112), since the +1 already revoked. `http(s)` attempts never carry the header (no Keld
   header reaches a server or a redirect); they never need the exemption, because rule 4 checks
   every non-entry Host target against the same allowlist and remote documents receive no IPC
   epoch (W1), so their settlement may keep r12's URI correlation with no authority depending
   on it. **Reload (r13, 0monish 4425565118).** `ICoreWebView2::Reload` takes no request
   (`bindings.rs` L1881), so it cannot carry the nonce; header-proven mode issues the app's
   `reload()` of a `file:` document as the header navigation to the committed URI — one
   mechanism for every `file:` attempt. Its `NavigationKind` (`NEW_DOCUMENT` or `RELOAD`),
   `history.length` and scroll/form restoration are UNKNOWN until Q22 (c) records them (`file:`
   loads have no HTTP cache to revalidate, INFERRED). Until that cell passes, `reload()` of a
   `file:` document is a typed refusal (a T1 divergence); `loadURL` and `onLoss` reload-entry
   are navigations, not reloads, and are unaffected.
   (ii) **Unproven mode** (Q22 has not passed on this runtime): **no** event is attributed to a
   Host `file:` attempt; every top-level `NavigationStarting` is decided by rule 2 as
   page-initiated. Because rule 2 treats every page-initiated `file:` target as off-allowlist
   until B19 resolves, **every** Host `file:` attempt — the schema-1 boot `Navigate`, `loadURL`
   and `onLoss` reload-entry alike, under any allowlist — is refused to its caller with a typed
   `KELD-*` at +0, **before** #1192's +1, so a live document and its IPC survive; and even after
   Q27 this mode credits no epoch (§4.4: no navigation-specific proof exists for an un-nonced
   request). Unproven mode is a fail-closed state, not a degraded way to run. Candidate causal
   paths for it — a webview that has never committed a document, and quiesce-then-load through a
   Host-authored `NavigateToString` document — rest on unmeasured premises and are not adopted
   (Q26). **Availability (B18):** W3 delivers no Windows `file:` application in this mode (§1).
   **Residual (stated):** a page whose allowlist admits a navigation can supersede a pending
   Host attempt, as in Electron; that attempt fails typed. Attribution failures **never count
   toward W1's three-recovery cap**. `IsUserInitiated` is never consulted for attribution:
   Microsoft documents that "Navigations initiated via WebView2 APIs are considered as user
   initiated" (`icorewebview2navigationstartingeventargs.md`, `get_IsUserInitiated` remarks),
   so it cannot separate a Host `Navigate` from a user gesture. `javascript:` and `about:` URIs
   are page-initiated and off-allowlist by construction.
2. **Allowlist, before anything else — for every page-initiated target, in-root `file:`
   included.** `file:` targets: `file_url_root_relative(uri, root)` must succeed **and** the
   returned components plus the raw query must match an allow form (`none` matches nothing;
   a literal matches equal components and its query constraint — byte-exact raw query, or
   "no query"; `in-root:**` matches any in-root components with any query); components are
   compared with `keld_guard::components_equal` (the
   exported R7-class equality; the same function W1 eligibility and rule 1 use, so
   `INDEX.HTML` and `index%2Ehtml` decide identically everywhere); other schemes:
   `web.navigation.allow` through `path_in_scope`. Off-allowlist → `SetCancel(TRUE)`;
   generation **+0** (#1192 L107); the live document and its IPC survive
   (W1 #1307 AC-10). On-allowlist → proceed; generation +1 only at commit. Until B19 resolves (Q27),
   every page-initiated `file:` target is off-allowlist whatever the form (§4.4: its document
   could not be credited Host-served). **Selection (r17, W1 r13 `e9b95d0c`):** "the window's" allowlist is
   `windows.<w>.web.navigation.allow`, `<w>` being the Host's immutable window binding for that view
   (#1191 AC-3, `4f246a75` `docs/specs/gh552-exact-channel-grants-guard.md:44@4f246a7501b87e15b569d60debabac18944bb15d`: "The Host resolves
   one immutable configured window key at WebView creation"; W1 §4.10). keld-core resolves it once
   at view creation and passes keld-wv one immutable per-view policy value; keld-wv reads no
   manifest, and no URL, title or page input selects it. A view with no bound policy matches
   nothing (fail closed). **This sentence stands (r18).** W1 r16 asked W3 to narrow it so that a
   `BrowserWindow` `title` could select `<w>` (W1 `6ab2dc9d` §10 Q2, L2679–2687); the owner then
   rejected the title selector — "never select grants from renderer/page-derived title, URL or a
   mutable runtime title" — and left the key to "GH541/GH1191, GH531 and W3 owners", who "must
   record the minimal key/creation contract before T2a" ([#1307 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287) decision 1). Which
   immutable creation-site identity binds `<w>` is therefore open (§10 B22 (b)); until it is
   recorded a production view, schema-1 or compat, has no bound policy (r18r). The `file:` allow forms
   are a #541 decision (§10 B12): they are matched on parser components, never through
   `path_in_scope`, and exposing a navigation entrypoint of `keld-guard` outside `evaluate`
   (which refuses webview principals) is a `keld-guard` public API change (§8).
3. **Notification.** For a page-initiated `NEW_DOCUMENT` event with `IsRedirected == FALSE`
   the facade emits `will-navigate(url)` when the app has a listener, after
   `did-start-navigation`, whether the Host allowed or cancelled. `event.preventDefault()`
   changes nothing (documented divergence). `BACK_OR_FORWARD`/`RELOAD`: allowlist applies,
   no notification until P3 (§10 Q10) settles whether Electron treats script history
   navigations as renderer-initiated (UNKNOWN).
4. **No replay, ever; Host attempts are checked first; the entry is reachable whenever
   attribution is proven.** The Host never re-issues a navigation, a page's or its own (r13).
   A Host attempt (boot `Navigate`, `onLoss` reload-entry, the app's `loadURL`/`reload`, #459)
   whose target has the window's **entry components is always admissible, whatever its
   query, once rule 1 attributes it causally** (so in header-proven mode `onLoss` recovery and an
   `index.html?x` load can never be refused by a derived allowlist that contains no entry
   form; in unproven mode they are typed refusals, B18); any other Host target is checked against the same allowlist **before** #1192's
   "+1 before the engine call": an off-allowlist target is a typed refusal to the caller at
   +0 and the live document is untouched. Redirect hops of an admitted Host attempt are
   checked by rule 2 too; a cancelled hop fails that attempt closed (#1192 L112) — a stated
   divergence from Electron, where the app's own redirect policy decides. Edge recorded for
   #459: its `loadURL` contract consumes this pre-check and the entry exemption.
5. **`keld migrate` derives and writes `web.navigation.allow`** (the write is BLOCKED until
   §10 B22 (c) records a GH-497 output row; framework mechanism, same
   classifier family as W1 §4.8; it never removes developer-added entries and merges by
   union): a `will-navigate` (or main-frame `will-frame-navigate`) listener whose every path
   calls `preventDefault()` → `none`; a listener that lets a navigation through only under
   predicates that are **all** predicates on the target URL (literal, prefix, origin, query
   tests) → those literals become entries (in-root literals in parser-component form **with
   the predicate's query constraint** — exact query or no query; others in vetted-matcher
   grammar); any allow path guarded by a non-URL predicate (`!loggedIn`, a setting, page
   input) → **not lifted**: `none` plus a flag naming the site, the window runs strict with
   the listener as notification, and an attestation (W1 rule 3) is the way to widen; a
   listener the classifier cannot read (minified bundle, listener installed from
   `app.on('web-contents-created')`, computed handlers) → `none` + notification + report
   line, **not** "unsupported"; no listener → `in-root:**` (Electron's default of free
   in-root navigation) **provided W1's eligibility makes every Host-served in-root regular
   top-level document eligible (W3's input in B2 input 4; the #1307 owner decides, B7 v)** — if W1 instead keeps a declared-entry
   eligibility, rule 5 emits exactly the declared entries — each as a literal form with
   an **any-query** constraint (a third constraint value beside "exact" and "none", so a
   declared page keeps Electron's free in-root query behaviour) — and never `in-root:**`, because W3
   must never admit a page navigation to a document W1 would send to FailedClosed and
   `onLoss` (three such clicks would close the window: a page-triggerable loss absent in
   Electron). No application exception exists.

Residuals printed in the report and T1 entries: `preventDefault()` on an allowlisted
destination is ineffective; `shell.openExternal`-from-listener keeps working (the URL is
notified); an app that cancels and then re-issues a navigation through `loadURL` gets the
pre-checked Host attempt of rule 4 (allowed targets behave as in Electron, off-allowlist
targets are a typed refusal instead of Electron's load); a cancelled `http(s)` navigation's
request may already have left the process (non-`file:` owner's concern). Probe P3 (§10
Q10): 30 trials each of link click, `location.href`, `location.replace`, form `POST`,
`history.back()`, `location.reload()` on a real document, recording `NavigationKind`,
whether Electron (same fixture) emits `will-navigate` for the history kinds, and
`history.length` before/after; `did-start-loading` order for cancelled navigations is taken
from #537's recorded order cell (AC-7), not from the emit site alone.
