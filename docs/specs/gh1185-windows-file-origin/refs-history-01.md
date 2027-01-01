# GH-1185: Original revision and evidence history (1/1)

Part of: [index](index.md)
Owns: Original lines 3–137; Original revision and evidence history

## 2. Spec refs: Original revision and evidence history (1/1)

Original status statement: Status: draft (revision r18, local draft, with an independent review's fixes (r18r): W2 r19 calls
the build's controller and reconciliation waits "the only pumps Keld runs inside a closure" under one
deadline, so where the per-view self-test's CDP waits sit in an in-loop build is a B13 item (§4.7);
B22 (b) binds a schema-1 view's policy too, not only a compat view's; every cell that needs a policy or
a compat entry binds it in the harness (§3), and AC-8 (o) gains the no-entry Host-attempt cell; B22
gains its first action and a sourced owner for (a); §4.10 no longer reads "none new" beside a key
that does not exist; AC-1 (i) names the descriptor's `renderer` path; r18 re-checks the three standing change requests (0monish `fc3834f8`, Neelkanth238 `fa49dcfb`, rpipaliya `d60e0a8e`) and the final state of every resolved thread against this text, and finds no finding unanswered; W2 is cited at its merge, `231a212a` (PR #1280 head `421b0125`, W2
r19); rule 2's "no URL, title or page input selects it" stands, because the owner rejected a title selector ([#1307 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287) decision 1), and the window-key contract is an open owner item (§10 B22 (b)); the window's entry no longer cites W1's mapping, which writes none (W1
`6ab2dc9d` L1746), and its source is an open owner item (B22 (a)); `web.navigation.allow` is not an existing key, and the `keld migrate` writer is BLOCKED on a GH-497 output row ([#497 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045) B10.1; B22 (c)); #1191 AC-3 and W1's T2a/T2b split pinned; the owner asks of [#1311
6536240037](https://github.com/gyldlab/keld/pull/1311#issuecomment-6536240037) (B21 step order, B11 `MAX_PENDING_EVALS` and the 64-entry signal FIFO) have no answer at r18; revision r17 answers Neelkanth238's review of `fa49dcfb` (4429132878,
4429140665, 4429148703, 4429148709, 4429148711) and sweeps the whole spec for the same five
classes — two independent case-identity locks: admission reads the flag on the root and every
ancestor, and pass-through requires an ordinal-exact root spelling (§4.4, AC-30); Q9 decided
with a per-file cap, a reserved in-flight budget and a concurrency cap, provisional until T2
(§4.5, AC-31); the eval terminal commits in the fence iff the enqueue succeeds, owner
confirmation requested (§4.7 step 4, B21); AC-11 (vii) splits its two forced orders; T2 owns
the Host-attempt deadline and execution becomes T2 → T4 → T3 (§6); one spelling-differential
table (§4.4) and one resource-bound table (§4.11); E16 publishes the case-flag probes and their limits (§4.4); the eval ticket is the eval use of W1's one `AdmissionTicket` (§4.7 step 4); revision r16 records the #1192/#540 owner's
five B21 decisions
([#1311 6532409232](https://github.com/gyldlab/keld/pull/1311#issuecomment-6532409232)) — one Host-minted immutable eval ticket, admitted by a new
nonblocking `PrimaryRouterHandle::try_admit_eval_settle` in one synchronized transaction that
the STA's G-change and the role retirement update synchronously, record-kind-aware provenance
checks and terminals limited by transport certainty (§4.7 step 4, B21; T3 stays DO NOT
MERGE); the `WEBVIEW2_*` refusal and launcher removal enumerate with `std::env::vars_os()` and
compare the prefix ASCII-case-insensitively (§4.5, A22, AC-28 (iv′)); T0 no longer waits on
B8, which only T2's cells clear (§6); revision r15 — a whole-spec defect-class sweep — every negative
control re-checked against the fail-closed rules of B18, B19 and Q25 and made reachable,
re-targeted to its rule's owner, or pre-declared not exercised with the unit test that
exercises it; §4.6 rule 1 and B19's cancel moved into T2 with the loading path they protect;
cross-owner citations re-read at current heads (W1 `9bc56726`, W2 `95594e88`, #541
`57280204`, keld-research `c1d15a2`; the navigation-signal oracle is #537's, not GH-551's,
and the `webContents` facade owner is #539, not #1154); revision r14 adopts the #1192/#540
owner's Q25 decision — the STA's
eval settlement is local only, and delivery is #540's final authenticated transport admission
revalidating #1192's document and role stamp (B21; r14b scores AC-6's association at a Host
audit and a state-machine fixture, r14c scores AC-11 at the STA's settle-post audit); revision r13 answers 0monish's re-review of `6f245546` — Host attribution only
by causal proof (header-proven mode, no URI/order exemption; unproven mode refuses, B18), one
header mechanism for every `file:` attempt including reload, top-level DOCUMENT credit only by
navigation-specific proof (B19), cross-clock eval binding behind a transition gate and a
fresh-loader rule with explicit eval phases, one allowed-writer ACL rule for every
loader-selected runtime (B20, r13e); W3 delivers no Windows `file:` application unless Q22 (a) and
(b) pass (§1); revision r12 answers rpipaliya's review of `d60e0a8e` — open intent and
directory-chain ownership in the resource API, eval delivery linearized at the STA; revision
r11 answers 0monish's review of `d60e0a8e` — resolved AUMID, Host
attribution that fails closed on ambiguity, CDP context binding inside one clock; revision r10 — **hso** serving; pass-through holds released only at document retirement or webview close, bound 256, `keld dev` Host-serves everything (`hsoz`/`hsa`, E13/E14); loader-policy check (Q21 resolved, B16 widened) adds production `unsafe` registry calls;
AC-20 probe gates failed and are carried to T2 with an A/A arm; r9 → r10 after E13/E14; r8 → r9 after measured hold cost and release path; r3 followed isolated hostile reviews of `571f6bda` and `5ecd3496`)
Linear: GH-1185 (GitHub tracker under #517; parent program #1182 W3; webContents owner #539) ·
Original metadata: Owner: @amishabenramani (real Windows operator) · Updated: 2026-10-31

Code citations are at `origin/main` `457a9c3b37f71179f167bd1f8c706c461cc4c479`. Device
evidence is one runtime and one OS build: WebView2 Evergreen `156.0.4314.50` on Windows 11
`10.0.26300`, `webview2-com(-sys) 0.38.2` (SDK 1.0.3650.58). The native probe is the
[#1185 probe report](https://github.com/gyldlab/keld/issues/1185#issuecomment-6461689232)
(3 identical baseline **runs**, each loading two documents — `index.html` and
`index.html?x=2` — with 68 `WebResourceRequested` events per run of fixture demand, not per
load and not the pinned application's demand; single-fault controls N1–N6; `results.json`
sha256 `acd3cbe4…34e6`; 31 request cells). Its published form is keld-research note 268
(PR [0monish/keld-research#38](https://github.com/0monish/keld-research/pull/38), open and
unmerged, head `1524f3e1`, now `816794e1`, runs `artifacts/runs/gh1185-w3-file-origin-probe-2026-10-28/` and
`artifacts/runs/gh1185-capstd-junction-2026-10-30/`), which also
records the owner's evidence corrections this revision applies: **N6 compared two
constants and never replayed a CDP result (`main.rs` L1170–1174), so #1185's eval-replay
negative control is UNMET and N6 is cited nowhere below as evidence**; only a dedicated
`new Worker` was attempted (`www/app.js` L93), shared/service workers untested; N2's
`indexServedByHost` reflects the second document only; the page-nonce oracle was validated
for `fetch`/XHR only; the exclusive-lock oracle had an empty at-risk set; 8.3, `.lnk`,
drive-case and `sendBeacon` were not exercised; the directory-symlink `403` was
object-not-found (`0xC0000034`), not a reparse refusal; the probe's CSP was a fixture
policy, not a production one. Source-pinned research is the owner's D1–D6
report (Electron v44.9.3 `c542df1e` / v45.1.0 `45d20ec0`, Chromium 152/156, V8
`392e4442`, WebView2 Win32 reference `38bc5e98` folder `1-0-3650-58/`, draw.io desktop
`2edf9fb9`). Electron oracle facts in this revision were re-read at v45.1.0 `45d20ec0`:
`shell/browser/electron_navigation_throttle.cc` L42–62 (`will-navigate` only when
renderer-initiated and main frame, from `WillStartRequest`), L66–86 (`will-redirect`);
`shell/browser/api/electron_api_web_contents.cc` L2745–2752 (`did-start-navigation` from
the `DidStartNavigation` observer, before throttles), L2872 (`DidFinishNavigation` returns
unless committed), L2932–2933 ("Do not emit `did-fail-load` for canceled requests"),
L2599/L2620 (`did-start-loading`/`did-stop-loading`); `docs/api/web-contents.md` L270–276
(`will-navigate` not emitted for `loadURL`/`back`). Owner decisions on resource authority
are [#1185 6491936458](https://github.com/gyldlab/keld/issues/1185#issuecomment-6491936458)
and its correction [6492237806](https://github.com/gyldlab/keld/issues/1185#issuecomment-6492237806);
the independent review that forced them is
[6462197928](https://github.com/gyldlab/keld/issues/1185#issuecomment-6462197928).

**r6/r7 serving evidence (same device and runtime).** All runs are in keld-research note 268
(PR [0monish/keld-research#38](https://github.com/0monish/keld-research/pull/38), open and unmerged, B9).
**E8** — P1 serving cost, run `artifacts/runs/gh1185-p1-serving-cost-2026-10-30/` (first
published at `3bae3001`): the draw.io desktop web root (`jgraph/drawio@24b76c2c`
`src/main/webapp`, the entry of drawio-desktop `2edf9fb9`), 19 `file:` requests and
24,119,045 B per load, 30 measured rounds per arm per profile class (cold, warm), metric
`navToReady` = `Navigate()` → the page's double-rAF beacon queued after `load` and after
`js/PostConfig.js` (the last chain script); no preload, so draw.io stops at "Runtime
Environment not found." and its later UI loads are outside the census. **E9** — parser
differential, injected races, root swap, drive-letter rebinding, CSP and hybrid cost, run
`artifacts/runs/gh1185-p2-diff-hybrid-2026-10-30/` (PR head `ae64046`) with its follow-up;
E9's hybrid arm `h` and its CSP cells ran **with** `--allow-file-access-from-files`. **E10** —
follow-up 2, run `gh1185-p2-hs-2026-10-30`: the browser-switch side-effect matrix (no switch,
`--allow-file-access-from-files`, `--allow-universal-access-from-files`, both; under
all-context pass-through, `h` and `hs`; filter source kinds `DOCUMENT` and `ALL`), the `hs`
corpus (2 × 349 cells, no switch) and the `hs` cost blocks (n = 60) (PR head `e0985d0`).
**E11** — follow-up 3, run `gh1185-p2-cells-2026-10-30`: `blob:`/`data:` workers (B15),
cross-directory `'self'`, the injected pass-through race with and without a hold, CORS-mode
subresources with the module-serving cost (257 ES modules, 2,930,290 B), browser-argument
injection through `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, and a pass-through parser corpus
(99 forms × {script, stylesheet, image, `@font-face`}). **E12** — follow-ups 4 and 5, run
`gh1185-p2-hold-2026-10-30` (`results.json` sha256 `1d601afe…` and `241c3111…`): the cost and
release path of the verification-handle hold with `WebResourceResponseReceived` always
registered (`hsoh`) and registered only while a hold is outstanding (`hsod`). **E13** — follow-up
6, run `gh1185-p2-vite-q21-2026-10-30` (`results.json` sha256 `d1cf28e0…`): r9's `hsodr` on a
real Vite 8.3.5 application, re-registration correctness, and the Q21 classification of
loader overrides. **E14** — follow-ups 7 and 8, run `gh1185-p2-hsoz-2026-10-30` (`results.json`
sha256 `06afcabc…` and `3957116b…`): `hsoz` cost and correctness, `hsa`, and a pre-registered
four-block replication with an A/A arm. **E15** — the Q24 census, run
`gh1185-q24-wrr-order-2026-10-30` (sub-bundle `q24/`; note 268 §4.zzzzzzz; published at
`0monish/keld-research@c1d15a2`, full `c1d15a25f94455dd137b18eefe58553012473afe`, unmerged like
every run in PR #38, B9): the STA order of subresource WRRs against their document's
`ContentLoading`, and AC-26 (vi)'s forced adverse order. **E16** — the r17 case-flag probes, run
`artifacts/runs/gh1185-r17-case-flag-probe-2026-10-31/` (note 268 §4.zzzzzzzz; published at
`0monish/keld-research@816794e1`, full `816794e149c37eaa7df16ad2163bca38952e4b94`, unmerged like
every run in PR #38, B9): Python `ctypes` and WSL scripts, n = 1 run per script, no Keld, WebView2
or Rust binary involved; §4.4 states what it shows and what it does not. Numbers below are quoted
with their 95 % CIs from the runs' `results.json` and are not strengthened.

This draft authorizes no production code, no permission and no public API. Implementation
starts only after an exact-content `Status: approved` decision and T0's blockers; each later
task merges only after the review gates in §8 and the blockers its §6 entry names, because
several blockers (B8, B16–B20) are cleared by T2's own device cells, so none of them gates
T0 (§6).

This is a **framework mechanism for every Electron application whose UI is loaded from
`file://`**. No rule below names or special-cases one application. The pinned draw.io
Desktop (`jgraph/drawio-desktop@2edf9fb9`, `src/main/electron.js`) appears only as the
qualification target and as evidence of real demand (bundle sizes, `onHeadersReceived`
CSP, a `will-navigate` listener that cancels every navigation at L2192, awaited
`executeJavaScript` results whose rejection it converts into an irreversible migration mark
at L586–589 and L640–642). Framework consequences that fall out of pre-existing Keld rules
are stated as such: the Windows package grammar already refuses `~` and paths over 100
bytes, so a bundle named like webpack 4's `vendors~main.js` is neither packaged nor served.
