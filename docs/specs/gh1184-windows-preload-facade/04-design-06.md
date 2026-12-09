# GH-1184 design part 6

Part of: [index](index.md)
Owns: Section 4 design: 4.5–4.7 lifecycle, navigation and frames

## 4. Design: 4.5–4.7 lifecycle, navigation and frames

### 4.5 Per-document lifecycle (WebView2 events onto #1192 §4.2)

One rule for revocation: **every top-level `ContentLoading` revokes the previous epoch. A
new epoch is minted iff `IsErrorPage == FALSE`, the `NavigationId` equals that of a
`NavigationStarting` (or its `IsRedirected` hop) that rule A″ allowed or a Host attempt
issued, and the document has verified resource identity under #1192 §4.4: for `file:`, W3's
served record for this `NavigationId` (status 200; a `403`, `404`, `413` or `503` credits nothing) names the admitted root and in-root
components, with the bytes as currently present in that root (W3 §4.4 document correlation at
#1311 `1db53482`: Host-served iff `served.status == 200 && !IsErrorPage`, credited only by the
Host attempt's nonce, so a page-initiated `file:` document is never credited until W3 #1311 B-19
resolves; W3 owner Q-2); for the Keld-owned virtual host, the verified path it maps.
Proposed (§10 B-3, with W3 #1311 B-7 (v)): every such Host-served in-root regular top-level
document is eligible, entry or not, as in Electron. Query and fragment are never identity
(the allowlist decides queries, §4.6). Never URL text, never a `NavigateToString` load.
Identity is decided **once, here**; the epoch binds to that committed document. Otherwise
the document is FailedClosed with `channels: []`.** Equivalent spellings of one in-root
file (`INDEX.HTML`, `index%2Ehtml`, a case variant of a non-ASCII root component) are one
identity under keld-guard's one component equality (§2), so they get the same navigation
decision, the same eligibility and the same preload (§4.3, AC-25). If B-3 rejects the
proposal, eligibility is limited to the window's declared entries, compared with that same
equality; W3's rule 5 then emits the declared entries, never `in-root:**`, and a page
navigation to an ineligible in-root document is FailedClosed **without** triggering `onLoss`
(no loss counted), so a page cannot close its own window by navigating to an in-root
document; page navigations to `about:srcdoc`, an allowlisted remote document or an error
page still apply `onLoss` (§4.5, §4.6) and can exhaust the three recoveries — a stated
residual for the owner (§10 B-3). Each window's entry
resources are #1192's to derive, and no generated key holds them yet (§4.8 **Output decisions**, §10 B-10.1). Same-document history/hash changes (`SourceChanged` with `IsNewDocument == FALSE`)
keep the epoch; the per-call Source rule (§4.4 step 3) then checks only the scheme and the
tuple origin (`https`) or the empty host and in-root path (`file:`).
A document loaded with `NavigateToString` can never satisfy this rule (its `Source` is
`about:blank`), so route D **requires** the loading-path change in §4.6a.

### Scripts registered, controller created
- **#1192 transition:** Unbound(0)
- **Host action:** Nothing admitted; a `bind` here is an early `bind`: refused with zero buffered work, zero nonce and zero authority, never held for the later `ContentLoading` (§4.4, AC-29 (d))
### `NavigationStarting` (top-level, each redirect hop)
- **#1192 transition:** +0
- **Host action:** Rule A″ (§4.6): off-allowlist → `Cancel`, the live document and its IPC survive; record allowed `NavigationId`; allowed or cancelled, add it to the outbound in-flight hold's pending set (§4.4); never post an epoch here
### `ContentLoading`, rule satisfied
- **#1192 transition:** +1 (checked; `MAX` → Exhausted)
- **Host action:** Revoke; mint 128-bit nonce; **post nothing**; start the startup deadline (§4.4). No grant, role readiness or ledger reset is inferred from `ContentLoading` alone. The document's first verified `bind` is answered once with its `bound` (§4.3, AC-29)
### `ContentLoading`, rule not satisfied (error page, remote allowlisted document, unknown `NavigationId`; under B-3's fallback, a non-entry in-root document)
- **#1192 transition:** +1 then FailedClosed
- **Host action:** Revoke; no epoch; apply `onLoss`, except for a page navigation to an in-root document under B-3's fallback or to an in-root target W3 refused (`403`, `404`, `413`, `503`; AC-25 (f)/(h)), and for a Host attempt W3 refused for capacity (`413`, `503`): it fails to its caller typed, is never re-issued and consumes no recovery,
  because a `503` is transient and a page can influence it (W3 §4.5, B-7 (xi); AC-25 (i))
### `document.open()`/`write` in the application document (E5 g: 5/5 replaced, no `NavigationStarting`, no `ContentLoading`)
- **#1192 transition:** +0
- **Host action:** **Host-unvetoable limit #2.** Same document, same epoch, same authority; the page blanked itself. Electron's `will-navigate` cannot see it either. No Host action; recorded in the report
### Hash / `pushState` / cancelled provisional navigation
- **#1192 transition:** +0
- **Host action:** Keep nonce and work (AC-16)
### `NavigationCompleted(IsSuccess == TRUE)` for a pending navigation with no `ContentLoading`, unless at least one `SourceChanged(IsNewDocument == FALSE)` and no `SourceChanged(IsNewDocument == TRUE)` is attributed to it (§4.4 Attribution) (e.g. a back/forward-cache restore, if WebView2 raises no `ContentLoading` for it — UNKNOWN on 156 — or a
same-URL restore that raises no `SourceChanged`)
- **#1192 transition:** +1 then FailedClosed
- **Host action:** Treat as a document change: revoke; release nothing held; apply `onLoss` (AC-24 cases 5, 7, 8). The same-document case releases the held posts once the pending set is empty (AC-24 case 6)
### `ProcessFailed(RENDER_PROCESS_EXITED)` (main frame)
- **#1192 transition:** +1 then FailedClosed
- **Host action:** Empty the pending set; revoke; discard held posts (reservations released); apply `onLoss` on the surviving control through the trusted Host load row below (AC-24 case 11, AC-28 (a)). Microsoft ([process-related events](https://learn.microsoft.com/microsoft-edge/webview2/concepts/process-related-events#handle-process-crashes)):
  "If the main frame is impacted (`RenderProcessExited`), you can use the `Reload` API to reload content in your controls. Alternatively, you can `Close` and recreate the WebView2 controls." Whether a `Navigate` to the entry recovers the control as `Reload` does is AC-28 (a)'s to show, not that text's; for `file:` the trusted load is W3's header
  navigation, never `Reload()`, and if it does not recover the control this row is revised before T-2 merges. The same page says "The content in impacted frames (main or subframe) is replaced with an error page"; whether that raises `NavigationStarting`/`ContentLoading`, and in which order against the trusted load, is UNKNOWN. A `ContentLoading`
  for that error page mints nothing (no allowed `NavigationId`; `IsErrorPage`), but the "rule not satisfied" row would apply `onLoss` a second time: AC-28 (a) records the sequence, and a second `onLoss` for one exit blocks T-2's merge until this row is revised; it is not an accepted divergence
### `ProcessFailed(BROWSER_PROCESS_EXITED)` (r10, 0monish 4427055014)
- **#1192 transition:** +1 then terminal, for every window of that browser
- **Host action:** Empty every pending set; revoke every epoch; discard every held post (reservations released); **no** `onLoss`, and no `Navigate`, `Reload` or other engine call on any closed controller. Microsoft (same page): "All associated WebView2 controls will be closed and your application must handle recovery from this failure. The
  WebView2 controls need to be recreated." The session ends through W2's `AbnormalExit` terminal, not a second one: under #1280 r16 D8 (`be9e9e56`) this `ProcessFailed`, for the bound browser instance, latches `AbnormalExit` at once (its handler queues an abnormal receipt that the loop's next `poll` latches) and no rebind is allowed after it, so
  the end does not wait for `BrowserProcessExited`, whose order relative to `ProcessFailed` is not guaranteed. If that receipt comes first it latches `AbnormalExit` as on main and the later `ProcessFailed` changes nothing, so either order ends the session once with nothing delivered (§10 Q-13; AC-24 cases 14–15, AC-28 (b))
### Other `ProcessFailed` kinds
- **#1192 transition:** +0
- **Host action:** No action
### A navigation pending for `NAV_TERMINAL_BOUND` (§4.4 rule 2 (ii))
- **#1192 transition:** +1 then FailedClosed
- **Host action:** `Stop()`; empty the pending set; revoke; discard held posts (reservations released); **no** `onLoss`; keep the expired `NavigationId` for a late `ContentLoading` (AC-24 cases 10, 12, 13)
### Trusted Host load (`onLoss: reload-entry`)
- **#1192 transition:** +1 before the engine call (the window's entry is always admissible for Host attempts once W3's rule 1 attributes them, rule A″; W3's unproven mode refuses every Host `file:` attempt at +0, W3 #1311 B-18)
- **Host action:** Revoke, then navigate to the entry (for `file:`, W3's header navigation `NavigateWithWebResourceRequest`, never `Reload()`); bounded to **3 automatic recoveries per window lifetime**, then close with a typed error. A recovery W3 refuses, refuses for capacity (`413`, `503`) or cannot attribute fails typed, is never re-issued and
  does not count toward the three (W3 §4.6 rule 1, B-7 (vii), (xi)); the document stays FailedClosed
### App `loadURL`/reload (a #459 Host attempt)
- **#1192 transition:** allowlist pre-check, then +1 before the engine call
- **Host action:** The window's entry, whatever its query, is always admissible once W3's rule 1 attributes the attempt; any other off-allowlist target is a typed refusal to the caller at +0 and the live document is untouched; a `file:` `reload()` is a typed refusal until W3 #1311 Q-22 (c). The +1 commits before a fallible call on purpose: if the
  attempt fails or is cancelled the old document stays revoked and FailedClosed, with no rollback, and a new trusted load is required (#1192 §4.2, `cd30f997` `docs/specs/gh542-native-document-dual-world-binding.md:112@6480e6d433743f3eb554d7efa4fe71b69e8509f2`)
### Bun role restart
- **#1192 transition:** +0
- **Host action:** Keep document and nonce; revoke old correlations. At `route-state: retired`, or at the successor's `ready` if that was lost (§4.3), the bridge settles the old role's pending `send` and floor `invoke` locally as outcome-unknown, with no replay and no refund; sends resume only at the successor's `route-state: ready`, which #540
  §4.9 allows only after the old role quiesces (§4.3, AC-27)
### Destroy
- **#1192 transition:** terminal
- **Host action:** Revoke; numeric id never reused

Every row above that changes the generation or ends the view updates the final admission fence
synchronously, before it reports retirement, and so does the Bun role row's retirement (§4.4).

**W2's empty document (UNKNOWN).** W2 lists an "empty initial document" in the managed build (D4,
`docs/specs/gh1188-windows-window-adapter.md:1040`; "registry windows here load an empty document",
`:55`), and W3 reads a compat window as having no Host-navigated first document (#1311 `17bc89fb`
A19). Neither says whether that step raises `NavigationStarting` or `ContentLoading`. If it does, the
"rule not satisfied" row would FailClose a window and apply `onLoss` before the application's first
`loadURL`. T-2's receipt records the event sequence of a compat window's build; an `onLoss` count above
0 there blocks T-2's merge until this table is revised, and is not an accepted divergence. Source owner: W2's
owner with the W1 implementer. *First action:* name the call D4 makes. Source check: that receipt.

One generation source (#1192 N16): the Windows backend supplies this checked generation to
**both** the media guard principal (today `0`, arch 03 §4.3) and channel queries; T-2 changes
the media principal construction accordingly with the KEL-102 owner.

### 4.6 Navigation policy (manifest-declared, Host-enforced; separate from eligibility)

```jsonc
{
  "$keldWindowChannelGrants": 1,
  "windows": {
    "<w>": {                                         // a label (r17); sites[] binds it, §4.8
      "channels": ["el:rendererReq"],              // generated (AC-13)
      "preload": {                                  // developer-declared, same trust as this file
        "digest": "sha256:…",                      // SHA-256 of the preload bytes (AC-14)
        "verdict": {                                // recorded by keld migrate; Host reads it
          "digest": "sha256:…",                    // must equal preload.digest (AC-19 case vi)
          "mainDigest": "sha256:…",                // main-code input set (§4.8 rule 3, AC-32)
          "classifier": "<keld migrate version>",   // release builds re-run it and compare
          "reachableSinks": ["el:rendererReq"],    // literal sinks reachable from exposures; never a wildcard
          "flags": [                                // §4.8 rule 2: (a) outbound, (b) inbound, (c) argv, (d) indeterminate
            { "at": "preload.js:96-100", "kind": "page-input-branch" },
            { "at": "preload.js:77-85", "kind": "inbound-filter" }
          ]
        },
        "attestation": {                            // required iff verdict.flags is non-empty (AC-19)
          "digest": "sha256:…",                    // must equal preload.digest
          "mainDigest": "sha256:…",                // must equal verdict.mainDigest (AC-32)
          "sites": [                                // must cover every flag
            { "at": "preload.js:96-100", "why": "removes a function value that cannot cross IPC" },
            { "at": "preload.js:77-85", "why": "drops events only for paths the page never registered" }
          ],
          "acknowledgedBy": "<developer>"           // developer acknowledgement; conveys no authority
        }
      },
      "web": {
        "csp": "default",                           // NOT WRITTEN on Windows until a reader exists (§4.8)
        "navigation": {
          "allow": ["in-root:**", "https://app.example/**"], // rule A″ file: forms (#541, W3 #1311 B-12); others: arch 03 §2 scopes
          "onLoss": "reload-entry"                  // or "close"
        }
      }
    }
  }
}
```

- **Navigation rule: W3 #1185 rule A″.** The verbatim rule is owned by #1185 (W3 spec, PR
  #1311 at `1db53482`, r14, open draft, §4.6). The rules below retain that historical proposal.
  W3 r18 retracts the claimed W1 entry mapping ([#1311 comment 6546560920](https://github.com/gyldlab/keld/pull/1311#issuecomment-6546560920)).
  Its later draft records that no compat entry exemption applies until #1311 B-22 (a) is recorded
  (`docs/specs/gh1185-windows-file-origin.md:1473-1481@0734b0c3b8ecb26690b2e26fbb96f3b6edc2e05b`).
  This records the W3 correction, not a new W1 owner decision. W1 binds to the rule's substance; targets are split by
  **who chose them**:
  1. **Page-initiated** top-level navigation proceeds iff the target matches the window's
     `web.navigation.allow`. The allowlist governs **every** page-initiated target, in-root
     `file:` included; in-root membership is **necessary, not sufficient**, and a parser
     failure is off-allowlist. Until W3's #1311 Q-27 passes (#1311 B-19), every page-initiated `file:`
     target is off-allowlist whatever the form (W3 §4.6 rule 2): in-root page-to-page
     navigation is cancelled at +0, with no loss and no `onLoss`.
  2. The query is part of page-initiated matching; the fragment is ignored. The `file:` allow
     forms are `none` (no page-initiated `file:` navigation; what a veto-all or unreadable
     `will-navigate` listener derives), a literal in-root component path carrying the query
     constraint of the predicate it was lifted from (an exact query, or no query; under B-3's
     fallback W3's rule 5 emits declared entries with a third value, any query), and
     `in-root:**` (every in-root regular file, any query; what the absence of a listener
     derives — conditional on W1's eligibility proposal, §4.5 and §10 B-3).
  3. Path components are compared with keld-guard's **one component equality** (§2), which
     W3's allow forms, attribution and W1's eligibility all use; never by spelling. The query
     is compared **byte-exact** on the raw serialized query (the bytes after `?` and before
     `#`, no decoding and no case folding; an empty query `p.html?` differs from no query
     `p.html`, as W3's `Option<String>` does), as W3 §4.6 requires; it never forms document
     identity. A literal lifted from `p.html?mode=a` does not admit `p.html?mode=A`.
  4. The decision is taken on the original `NavigationStarting`, before any generation
     change: off-allowlist → `Cancel`, generation +0, the live document and its IPC survive;
     on-allowlist → proceed, generation +1 only at commit.
  5. `will-navigate` is a notification only; `preventDefault()` is not consulted. The Host
     never replays a page navigation.
  6. **Host attempts** — the first document of a compat window (the application's own
     `loadURL`, #459; W3 r4 withdrew the boot seal, still absent at `1db53482` (W3 A19), and
     `navigate_initial` remains only for
     schema-1 renderer boots), an `onLoss` reload, and the application's `loadURL`/`reload` —
     to the window's entry components are always admissible, whatever the query, once W3's
     rule 1 attributes the event to that attempt by causal proof (its header-proven mode: every
     Host `file:` attempt is a `NavigateWithWebResourceRequest` carrying a Host nonce header; in
     its unproven mode W3 refuses every Host `file:` attempt at +0, W3 #1311 B-18, #1311 Q-22); any other
     Host target is checked against the same allowlist **before** its +1, and an
     off-allowlist Host attempt is a typed refusal at +0, never a revoked document. Redirect
     hops of an admitted Host attempt are checked too; a cancelled hop fails that attempt
     closed (#1192), a stated divergence, not an exemption.

  W1 applies it as follows. The one `NavigationStarting` handler and its `SetCancel` decision
  are W3's (W3 A10; W1 adds its pending-set and generation bookkeeping inside it, §4.10). The
  window's allowlist is `windows.<w>.web.navigation.allow`, `<w>` being the Host's immutable
  binding: keld-core resolves it once at view creation and passes keld-wv W3 T-4's one immutable
  per-view policy value, and a view with no bound policy matches nothing (W3 §4.6 rule 2; r17's
  creation site meets its "no URL, title or page input selects it", §4.8 **Window identity**, §10 Q-2).
  The raw `NavigationStarting` `Uri` is dispatched on its scheme
  prefix by `keld_guard::url_scheme_is` (the parser's own R1 test; §4.4 URL owner): a `file:`
  target goes to `file_url_root_relative`, and the returned components and query are matched
  against the `file:` allow forms by W3's keld-guard navigation entrypoint (the forms and the
  entrypoint are W3 #1311 B-12, #541 owner; here §10 B-6); every other `Uri` is matched as the raw,
  Chromium-canonical string by the arch 03 §2 scope matcher. A `Uri` no allowlist entry
  matches is cancelled, including every `about:`/`data:`/`javascript:`/`blob:` URI in any
  letter case: no allowlist entry can name those authorities, so they never match, and no
  scheme list is hand-maintained. `IsUserInitiated` does not relax it. E5 ran the `about:`
  forms (including `ABOUT:BLANK`); `data:`, `blob:` and `javascript:` are not yet run on
  device (AC-10). Each window's entry components are #1192's to derive, and no generated key holds
  them yet (§4.8 **Output decisions**, §10 B-10.1).
- **W1 adds nothing to rule A″ and relaxes nothing in it.** A page-initiated navigation is +0
  until its `ContentLoading` (+1 at commit). W1 adds no "+1 before the engine call" load
  other than the bounded `onLoss: reload-entry` recovery (§4.5), a Host attempt to the
  window's entry, which is always admissible once attributed and otherwise refused by W3, never
  by W1. An app-issued
  `loadURL` is a #459 Host attempt under #1192's trusted-load row, admitted or pre-checked
  by item 6, never a replay. This answers W3's B-4 and B-7 (iv) for W1; §4.5 and §10 B-5 answer
  its B-7 (vi)–(viii) (#1311 `1db53482`), and §4.5 with AC-25 (i) its B-7 (xi) (W3 r17).
- **Navigation membership is not eligibility.** Rule A″ decides whether a navigation
  proceeds; §4.5 decides whether its document gets an epoch, and §4.3 whether it gets the
  app preload. Equivalent spellings of one in-root file are one identity under the one
  component equality, so all three decisions treat them alike. Navigation permission is not
  channel permission.
- Allowed non-application documents (remote content) get **no epoch and `channels: []`**
  (arch 03 §4.3); navigation permission is not channel permission.
- `FrameNavigationStarting` is not cancelled; frames are governed by CSP (§4.7).
- `AdditionalBrowserArguments` stays empty and the runtime's cancellable-`about:` behaviour is
  never disabled (AC-11). `NewWindowRequested` stays deny-all (AC-12).
- **Host-unvetoable limits (recorded, not handled by a veto):** top-level `about:srcdoc`
  commits an error page despite `Cancel` (E5 b, 5/5; its `Source` is `about:srcdoc`; rule §4.5
  leaves it FailedClosed with `channels: []`; `onLoss` recovers, bounded to 3); and
  `document.open()` replaces the document's content with no navigation event (E5 g, 5/5; no
  Host action, §4.5).
- A preload's own veto (e.g. a `navigation` listener with `preventDefault()` on `about:`) is
  recognised by `keld migrate` as redundant with this policy and not relied on.

### 4.6a Loading-path requirement (not optional)

Today the Windows host loads the application renderer with `NavigateToString`
(`app_session.rs:3653` → `mod.rs:3654`). The source probe shows that such a document reports
`Source = about:blank` and `location.origin = "null"` — the same `Source` as an `about:blank`
a page or attacker reaches (E5 trigger a control). The Host therefore **cannot** tell the
application document from a replacement, and no epoch may be minted for it. Route D
**requires** the application document to be loaded from a Host-identifiable URL:

- either the exact `file://` URL of the entry file under the KEL-102-verified package root —
  the probe shows `Source` carries the full path. Identity is decided once at commit by that
  verified path (§4.5); the per-call Source rule then requires scheme `file`, an empty host
  and a path that keld-guard's one `file:` URL parser places inside the verified package root
  (§4.4 step 3). Origins are never compared for `file:`: they are opaque. Whether that path
  is safe as identity depends on the path verification (B-6), not on the stamp;
- or a Keld-owned virtual host mapped to the verified package root (`DENY_CORS`): identity is
  the verified entry path at commit, and the per-call rule is the tuple-origin check.

The choice is owned by W3 #1185 (file-origin navigation/containment) together with
#1192/KEL-102 (resource identity). W3's spec (PR #1311 at `1db53482`, r14,
open draft; a virtual host is one of its non-goals, §1) proposes the exact `file://` load and the keld-guard parser named above;
until it is approved both options stay open here. T-2 carries the `NavTarget::Html` →
verified-URL change
for compat windows once that decision is recorded. Until then AC-18 is the standing proof
that the current path is refused.

### 4.7 Frames rule

Same-origin iframes reach `top.<exposed key>` and `top.keld.invoke`; their calls arrive on the
top-level event with the top document's `Source` and nonce and are indistinguishable from the
application (admitted; Electron behaves the same; stated in the report). A same-origin
iframe's **own** `chrome.webview.postMessage` routes to `Frame2`, which is not registered
(AC-3). Cross-origin frames cannot reach the top realm (`SecurityError`, E2); for a `file:`
application an in-root iframe is INFERRED to be one too, because Chromium gives `file:`
documents opaque origins, so it reaches neither `top.<key>` nor `top.keld.invoke` (AC-3's
receipt records it). Framing is
governed only by CSP (`frame-src`, `frame-ancestors`): `windows.<w>.web.csp` names the profile, which has
no Windows reader yet (§4.8 **Output decisions**), so until one exists only W3's Host baseline can apply.
