# GH-1185: Original acceptance matrix (1/3)

Part of: [index](index.md)
Owns: Original lines 439–450; Original acceptance matrix

## 3. Acceptance criteria: Original acceptance matrix (1/3)

Original table columns: ID · Given / when · Pass observable · Negative control (one fault → RED).

The canonical subfields restate a discriminating control from each original row. The complete original Given / when, pass observable and negative-control cells follow. Every listed case, condition, and exclusion remains in force. The subfields do not narrow the original matrix.
### AC-1: Loading path (L1)

Original row: 441.

- **Given:** (i) A schema-1 renderer boot whose descriptor `renderer` path is `index.html` (no query; the descriptor's `entry` field is Bun's main module, `app_session.rs:2398` at `457a9c3b`, r18r); (ii) **[TARGET, B13]** a compat window whose first document is the application's `loadURL(file:///<root>/index.html?x)` through the W3 Host seam, with
  the entry `index.html` bound at create by the harness until B22 (a) records its source (r18)
- **When:** Exercise the schema-1 boot and the compat window's first Host load, under the stated gates.
- **Then:** (i) The Host calls `Navigate(file:///<root>/index.html)` from `navigate_initial`; (ii) the Host calls `Navigate` with the application's URL (entry components, query kept) from the `HostLoad` command (r13: in header-proven mode both calls are `NavigateWithWebResourceRequest` carrying the attempt nonce, §4.6 rule 1; in unproven mode both
  are refused typed, B18); in both the first top-level `ContentLoading` carries `IsErrorPage == FALSE`; `location.href` read via CDP parses to the same root-relative components and query (compared with the exported component equality, never as URL text — Chromium may upper-case the drive letter, and the pinned application itself upper-cases it,
  `electron.js` L1012); W1's `Source` parses the same way.
- **Negative control:** Load via `NavigateToString` (`app_session.rs:3653` → `mod.rs:3654`) → `Source = about:blank`, `location.origin == "null"` (W1 #1307 AC-18) → RED.
  - **Single fault:** Load via NavigateToString.
  - **At-risk precondition:** The first document is the named entry and the file URL is observable.
  - **Expected RED:** Source is about:blank and location.origin is null.

### AC-2: `file:*` filter before first navigation (C1)

Original row: 442.

- **Given:** (i) The schema-1 boot of AC-1 (i); (ii) **[TARGET, B13]** a compat window whose first navigation is its first `loadURL`; in both, filter `file:*` + `CONTEXT_ALL` + `DOCUMENT` registered in that webview's controller build before its first `Navigate`
- **When:** Perform the first Navigate in each controller-build case.
- **Then:** Every `file://` request of the load appears in the WRR log with a Host verdict (**new probe cell**: a `file:*` baseline must reproduce the per-run census of the `*` probe, 68 events per run over its two document loads, 3/3 — the probe used `*`, so its evidence does not transfer until this cell runs; E9 used exactly this filter shape
  before the first `Navigate` and mediated every corpus request, which is not the census cell; the shared-worker source kinds are registered once per environment, §4.5); the entry's raw inline script that only runs without the Host CSP header did not run (until P4 settles the production baseline, this oracle uses a **test-only** header policy that
  blocks the fixture's unnonced inline script), checked for **both** documents of the run (note 268: N2's `indexServedByHost` reflected only the second document; the second, `index.html?x=2`, is a Host attempt, since a page-initiated `file:` load is cancelled under B19).
- **Negative control:** (i) Register the filter after the first `Navigate` under `file:*` (probe N2 re-run) → the first `index.html` escapes to Chromium's file loader, the raw inline script runs → RED (at-risk 1 per document load). (ii) Register the filter only in `navigate_initial` (so a compat window built without it has none) → the compat
  window's first `loadURL` document escapes to Chromium's file loader → RED.
  - **Single fault:** Register the filter after the first Navigate.
  - **At-risk precondition:** A first document has not yet navigated; the inline script is blocked by the fixture policy.
  - **Expected RED:** Chromium loads the first document and the raw inline script runs.

### AC-3: Containment matrix (C2 hso, C4)

Original row: 443.

- **Given:** The page issues `fetch`/XHR/`<img>`/`<script>`/`<script type=module>`/`<link>`/`<iframe>`/top-level/`<object>`/`@font-face` requests for the cells below
- **When:** Issue the listed request kinds across the parser, opener and serving cells.
- **Then:** **Host-served cells** (contexts 1, 7, 8 and every request carrying `Origin`) answer `200` with the bytes of the verified handle and Host headers; **pass-through cells** (classic `<script>`, `<link rel=stylesheet>`, `<img>`, `@font-face`) are verified, **held**, and read by Chromium. In both the delivered identity equals the
  Host-verified identity (E9's oracle: byte-exact sha256 for `fetch`/XHR, executed nonce for `<script>`, PNG width for `<img>`, posted nonce for documents; for pass-through also E11's same-object oracle — an exclusive Host hold makes Chromium's open fail, proving it targets the verified object). Allowed spellings: in-root files, mixed-case
  spellings of components beneath the root (each keeps its class), drive-letter case (a pass-through class stays pass-through, §4.4), a case variant of the root prefix (**Host-served in every context**, AC-30), interior `//` (collapsed, §4.4 R6), an in-root **hardlink** to an outside file (owner decision; delivered on both paths; **excluded from
  every NC's at-risk set**). **Parser-refused** (`403`, empty, opener count 0): **plain outside path**, `%2e%2e`, `%5C`, `%2F`, `%00`, UNC/URL-host forms, `file:////?/C:/…`, `name:stream`, `name.`/`name␠`, `CON`/`COM1`, a `~` spelling, and a **`.lnk`** final component in every context (R10). **Opener-refused** (`403`, empty, opener count 1, bytes
  read 0): a junction as a **leaf**, a junction as an **intermediate** component (mixed case too), a file symlink, a **directory symlink** (real-device cells; E9's fixture created both symlinks and the check refused them). **Evidence, split by path (r7 check P1-2):** Host-served — E10 `hs` 0 differentials over 345 non-race cells × 2 runs, whose
  ~153 allowed-with-bytes cells per run are Host-served `fetch`/XHR/frame/top cells; pass-through — E11 `pt` corpus, 99 forms × {script, stylesheet, image, `@font-face`} = 396 cells per run, **48 at-risk per context, 0 differentials** in 3 runs (content oracle: 47 per context opened and matched, `lnk-out` never opened; exclusive-hold oracle, 2
  runs: Chromium opened 0 of 48 held objects and the held identity equalled the verified one 48/48 per context). E9 (all-context pass-through, 337 non-race cells × 6 runs) is supporting evidence. Without enforcement Chromium delivered bytes for 42 of the 171 refused cells without the switch and 108 of 174 with it, so those refusals are
  load-bearing. The mixed-case served cell is **re-run under (g)** (§4.3). Page nonce 0 for every refused cell, with the nonce oracle validated per request kind. Still not exercised: 8.3 spellings (E9's volume had no 8.3 names), `sendBeacon`. At-risk sets reported separately: parser cells × runs, opener cells × runs, Host-served vs pass-through
  cells per context. Evidence attribution, unchanged: the r1 probe's `url-dotdot`, `url-long` and `url-backslash` rows were Chromium-decided or probe-decided; R3/R4/R6 are proven by the pure goldens (AC-5) until re-run against the Host parser with a request that reaches WRR.
- **Negative control:** One fault each, hardlink cells excluded. **(1a)** no percent-decoding in the check, applied to the **pass-through** contexts (decoys planted at the literal undecoded names) → E11 naive control: 19 differential cells per context (76 with the exclusive-hold oracle), including 2 out-of-root deliveries in the script context →
  RED. **(1b)** raw string-prefix root match with the correct opener → `…/root-sib/f` strips to `["-sib", "f"]`; the fixture plants an in-root decoy at that stripped name so the mutant serves the decoy instead of `404`, else **rule not exercised** (pre-declared) → RED. **(1c)** Win32 path open that follows reparse points → `junction`,
  `junction-mixedcase`, `symlink-dir` deliver OUT bytes → RED (= AC-4's NC). **(2)** pass every request through **without** verification → the plain-outside classic `<script>` delivers the sentinel nonce → RED; baseline 0 across the parser set. **(3)** drop R10 → `lnk-in`/`lnk-out` `fetch`/XHR and `lnk-out-js` `fetch` answer `200` with raw
  shell-link bytes (INFERRED from E10, where `hs` served them raw) and `lnk-out-js` `<script>` follows a second hop → the `403`/opener-0 count drops → RED. A weaker mutant (N2) scored 1/1.
  - **Single fault:** Omit percent decoding in the pass-through check.
  - **At-risk precondition:** The pass-through cells contain planted undecoded-name decoys; hardlink cells are excluded.
  - **Expected RED:** The differential cells or out-of-root delivery witnesses are nonzero.

### AC-4: One opener (C3)

Original row: 444.

- **Given:** Any app-root open in `keld-core` boot, `keld-update` locate/helper or `keld-wv` document serving and subresource verification
- **When:** Exercise each app-root open through its named owner.
- **Then:** Exactly one opener exists (`open_regular_beneath`, §4.3); `open_relative_file_windows` is gone; `open_pinned_leaf` is its single-component call; a source test finds no `OpenOptions::open`/`CreateFileW`/`Dir::open_ambient_dir` on app-root or page-controlled input in `keld-core`/`keld-wv`/`keld-update` serving paths.
- **Negative control:** Replace the opener with a Win32 path open (`CreateFileW` on `root\<components>`), grammar unchanged → the **intermediate-junction** cell (parser passes `junc/x.txt`; only the opener can refuse it) serves the outside sentinel → RED. Separately replace the per-component walk with one multi-component cap-std `open_with` → an
  **intermediate directory-symlink** cell (relative, in-root target) or a cloud-placeholder intermediate is followed and served under an alias spelling → RED (needs Developer Mode or a cloud placeholder on the device; absent both, this second mutant is pre-declared **rule not exercised** and the receipt says so). One fault each, one deciding rule.
  The source test exempts exactly two opens by path, both Host-spelled from the final path and never page-controlled: root admission in `validate_windows_dev_stage_acl` and the one admission helper that reads the ancestors' case flag (§4.4).
  - **Single fault:** Replace the per-component opener with a Win32 path open.
  - **At-risk precondition:** The intermediate-junction URL passes the parser and only the opener can refuse it.
  - **Expected RED:** The outside sentinel is served.

### AC-5: One parser; refusal table (§4.4)

Original row: 445.

- **Given:** Pure goldens in `keld-guard` for every table row plus the probe's 31-cell corpus
- **When:** Run the parser goldens and corpus.
- **Then:** Each vector yields the table's refusal or components, and each accepted vector its `RootSpelling`: `Exact` for the admitted code units with either drive-letter case, `CaseVariant` for any other R7-equal root prefix (ASCII and non-ASCII pairs). The `:` and `~` cells are decided **only** by R8 (`:` is removed from R5 so one rule owns it);
  the W1 Source rule and the W3 handler call this one function (one definition, two call sites).
- **Negative control:** Drop R8's `:` refusal → `index.html:hidden` opens (NTFS parses the stream at the NT layer) and the planted ADS nonce is served → RED. Separately drop R8's `~` refusal → a planted `LONGNA~1.JS` spelling serves the long-named file under a second identity → RED (volume with 8.3 disabled → **rule not exercised**, receipt says
  so). Separately make R7 case-sensitive → the mixed-case and drive-letter-case goldens are refused `OutsideRoot` (and AC-3's allowed mixed-case cell fails) → RED. Separately decode twice → `%252e%252e` yields `..` → R6 refuses anyway: **non-discriminating**, listed, not counted. Separately report `Exact` for every R7-equal root prefix → the
  `CaseVariant` goldens fail → RED (the device half is AC-30 NC (2)). Separately compare the drive letter ordinal → the other-case golden reports `CaseVariant` → RED (AC-30 NC (6)).
  - **Single fault:** Drop the R8 colon refusal.
  - **At-risk precondition:** The NTFS ADS nonce is planted at the named stream.
  - **Expected RED:** The ADS nonce is served.

### AC-6: Served-document correlation (L2)

Original row: 446.

- **Given:** A top-level navigation `n` to an in-root URL is allowed at `NavigationStarting`; (a) the file exists; (b) the file is absent; (c) an `<iframe>` to a **different** in-root URL loads concurrently with a top-level navigation to an **absent** file; (d) **(r13)** an `<iframe>` to the **same exact** URI as `n` (components and query) races
  `n`: the frame's DOCUMENT WRR is served `200` first, then the top-level WRR is refused (`404`, the fixture's owner removes the file between the two opens) or withheld by a declared Host-queue hook; `n` is a Host attempt in header-proven mode (B18) and, separately, page-initiated (blocked on B19 until Q27)
- **When:** Run the allowed top-level navigation and force the competing DOCUMENT request orders.
- **Then:** (a) The WRR log holds one `ResourceContext == DOCUMENT` response for `n`'s URI served from `(root, components)`; `ContentLoading(n)` reports `IsErrorPage == FALSE`; the Host reports the document as Host-served with that identity; **page oracle**: `location.href` parses to `n`'s components (component equality) and raw query — never
  URL-text equality, the drive letter's case may differ — and the body carries the fixture nonce. (b) The Host served `404`/empty for `n`; `ContentLoading(n)` is **not** reported Host-served (W1's epoch holder posts no epoch; page oracle: no fixture nonce); AC-9 fires `did-fail-load(-6)` once T4 lands the signal (T2 scores the Host record and the
  association audit). (c) the frame's served record never attaches to `n`; `n` stays not-Host-served. (d) `n` is credited only by navigation-specific proof (§4.4: the attempt nonce on the DOCUMENT WRR request). **Association oracle (r14b, scored first):** an independent Host audit (a debug `profile-test-hooks` read of `PendingTopLevel(n).served`,
  recorded after the frame's `200` and before any `ContentLoading(n)`) and the pure state-machine fixture `wv_served_document_association` (§7) both show `served == None`; at-risk 1 per variant. **Epoch oracle:** W1's epoch holder posts no epoch for `n`, the Bun effect counter reads 0 and the page oracle shows no top-level nonce, counted only where
  a real `ContentLoading(n)` with `IsErrorPage == FALSE` occurs with no valid nonce-bearing top-level `200` (the `404` arm if Q7 reads `IsErrorPage == FALSE`), or in the separately labelled injected-`ContentLoading` unit fixture; the withheld (no-commit) cells and every cell whose `ContentLoading(n)` reads `IsErrorPage == TRUE` are **rule not
  exercised** for the epoch oracle, because W1 mints no epoch there under baseline or mutant. Positive control: without the frame, the nonce-bearing top-level `200` credits `n` and W1 mints its epoch.
- **Negative control:** **(c′) Double fault, labelled and never counted as a single-fault kill (r15):** attach by `ResourceContext == DOCUMENT` only (the nonce and parsed-URI conjuncts both dropped) → in case (c) the association audit and `wv_served_document_association` show `PendingTopLevel(n).served` bound to the frame's record where the
  baseline shows `None` → RED; the epoch oracle counts only as in (d′). No single fault flips case (c) on the device, because each conjunct alone refuses the frame: the nonce conjunct's single fault is (d′), and the URI conjunct's runs only in `wv_served_document_association`, with an injected nonce-bearing DOCUMENT WRR for other components
  (`served` bound → RED; INFERRED that no device request carries `n`'s nonce for other components, since it rides only on `n`'s own request and `file:`'s two redirects cannot run: R10 refuses `.lnk` and the walk refuses a directory, §4.4's table). **(b′)** Drop `served.status == 200` from the Host-served test → where Q7 reads `IsErrorPage == FALSE`
  for a Host `404`, case (b) is reported Host-served at `ContentLoading(n)` (audit; W1 posts an epoch where B7 is implemented) where the baseline reports it not Host-served → RED; where Q7 reads TRUE, the `!IsErrorPage` conjunct also refuses, so (b′) is **rule not exercised** on the device and only the injected-`ContentLoading(n, IsErrorPage =
  FALSE)` arm of `wv_served_document_association` scores it. Pre-declared: if W1's eligibility (B7) is not implemented on the device, the epoch-holder counter is absent and only the association audit and the page oracle count. (d′) Association-only mutant: credit the first parsed-equal DOCUMENT WRR (r12's rule) → the audit and the state-machine
  fixture show `PendingTopLevel(n).served` bound to the frame's `200` before any `ContentLoading(n)` → RED, in both the `404` and withheld variants (at-risk 1 per variant). The same mutant turns the epoch oracle RED only in a cell with a real non-error `ContentLoading(n)` or in the labelled injected-`ContentLoading` fixture (`n` reported
  Host-served, W1 epoch posted); a withheld or `IsErrorPage == TRUE` cell is never counted as a mutation kill, and an epoch claimed with zero such commits is a false test assertion, not a bypass.
  - **Single fault:** Credit the first parsed-equal DOCUMENT WRR.
  - **At-risk precondition:** The same-URI frame returns 200 before the top-level WRR or ContentLoading.
  - **Expected RED:** The independent association audit binds the frame record instead of None.

### AC-7: Signal emission and order (§4.6; Electron v45.1.0 oracle)

Original row: 447.

- **Given:** (i) In-root Host load (a page-initiated `file:` load is cancelled under B19); (ii) off-allowlist page-initiated navigation; (iii) hash change and `pushState`; (iv) a Host attempt to an absent in-root file; (v) Host-initiated load
- **When:** Compare each stated navigation sequence with its matching Electron fixture.
- **Then:** The signal log is the system under test; every sequence is **compared to an Electron run of the same fixture** (page oracle in both), not asserted from Host records alone: the recorded run is #537's webContents navigation-order cells through the X01-T2 recorder (#537 is blocked by #494/#495 and pins Electron v44.4.5 on macOS arm64,
  while §0's source facts are v45.1.0, so a v44/v45 difference is reported, not scored, Q3); until those cells exist the differential reads blocked and only the source-fact comparison is reported. (i) `did-start-loading`, `did-start-navigation`, `did-navigate`, `dom-ready`, `did-finish-load`, `did-stop-loading`, same `NavigationId`, generation
  stamped. (ii) `did-start-loading`, `did-start-navigation`, `will-navigate` (notification, §4.6), `did-stop-loading`; **no `did-fail-load`** (Electron suppresses `ERR_ABORTED`), no `did-navigate`, no `dom-ready`; the application document survives (W1 #1307 AC-10). (iii) `did-navigate-in-page` only; no `will-navigate`; generation unchanged. (iv)
  `did-fail-load(-6)` exactly once, no `did-finish-load`. (v) no `will-navigate`. Nothing is synthesized from a Bun-side timer.
- **Negative control:** Emit `did-finish-load` from `ContentLoading` → `did-finish-load` before `dom-ready` → RED. Separately emit `did-fail-load(-3)` on a policy cancel → divergence from the oracle (Electron L2932–2933) → RED.
  - **Single fault:** Emit did-finish-load from ContentLoading.
  - **At-risk precondition:** A real document load reaches ContentLoading before dom-ready.
  - **Expected RED:** did-finish-load appears before dom-ready.

### AC-8: `will-navigate` (§4.6)

Original row: 448.

- **Given:** A page-initiated `NEW_DOCUMENT` navigation to (a) an off-allowlist URL, (b) an on-allowlist URL; (c) a `BACK_OR_FORWARD`/`RELOAD` navigation; (d) a redirect hop (`IsRedirected == TRUE`) of a Host attempt; (e) a Host attempt itself; (l) under `allow: none`, a page `location.assign(entry?x)` and a Host `loadURL(entry?x)` queued together,
  each order forced by a declared Host-queue hook, in both modes of rule 1; **missing-trigger variants (r13)**: Host issued → page-first same-URI `NavigationStarting` → (if admitted) page WRR + `ContentLoading` → an app-link call from the page, with **no** second `NavigationStarting`, and separately with the Host's `NavigationStarting` released
  only after that call; harness-only oracle `IsUserInitiated` per `NavigationId` (FALSE for the scripted assign, TRUE for the API navigation, Microsoft doc), never fed to attribution; at-risk 1 per order and variant (r11, r13); (m) **(r13)** header-proven mode, `allow: none`, a live entry document: the app's `webContents.reload()` (at T2 through
  T2's attempt entry point; the facade's `reload()` joins at T4); (n) **(r17, T2's exact head)** a Host attempt with the trigger withheld: a `profile-test-hooks` seam strips the header so the attempt's `NavigationStarting` carries no nonce, and separately drops the engine call after the attempt is registered, so no event arrives; and a
  nonce-bearing event held past the bound and then released; (o) **(r17, T4)** two views created with different per-view policies (rule 2), one target on one allowlist only, and a third view created with no policy and no entry, which also issues a Host `loadURL` of the fixture's `index.html` (header-proven mode; r18r)
- **When:** Exercise the page and Host navigation schedules, including both header modes.
- **Then:** (a) cancelled on the original `NavigationStarting` (+0 generation), `will-navigate(url)` emitted when a listener exists (the `shell.openExternal` pattern keeps working); (b) allowed, `will-navigate(url)` emitted when a listener exists, `preventDefault()` has no effect (documented divergence; `keld migrate` derives the allowlist so this
  case is empty for a veto-all listener); (c) allowlist evaluated, **no** `will-navigate` until P3 settles whether Electron emits it for script history navigations; (d)/(e) never attributed page-initiated (attribution by the attempt's `NavigationId`); no `will-navigate`. (f) **in-root is not enough and the query counts**: a veto-all fixture
  (`web.navigation.allow` derived to `none`) whose page contains an in-root link (`other.html`), a link to `index.html?attacker=1` and a link to the entry's exact URL — all three cancelled, page nonce unchanged, a granted IPC call still succeeds afterwards. (g) **[TARGET, B13]** a Host attempt (`loadURL`) to an off-allowlist target → typed refusal
  at +0, document and IPC untouched; (h) **[TARGET, B13]** a Host attempt to `index.html?x` (entry components, any query) and an `onLoss` reload-entry, with the entry bound at create by the harness as (o) binds the policy, until B22 (a) records its source (r18) — triggered by W1's rule: a page-initiated navigation to the fixture's one allowlisted
  `https:` origin commits a remote document, which W1 leaves FailedClosed and applies `onLoss` to (`gh1184` `9bc56726` L628) — under the same `none` allowlist for `file:` targets (plus that origin; B19 cancels every page-initiated `file:` target) → both admitted in header-proven mode (in unproven mode both are typed refusals at +0, B18); (i)
  **lifted-literal pass cases**: with `index.html` (no-query constraint) a link to `index.html` proceeds and `index.html?attacker=1` is cancelled; with `p.html?mode=a` links to `p.html?mode=b` and `p.html?mode=A` are cancelled, `p.html?mode=a` proceeds; a query needing escaping (`?q=a%20b`, `?q=%C3%A9`, `?q=%41` vs `?q=A`) compares byte-exact on
  the engine-reported serialization (device cell); (j) **component equality**: under `in-root:**`, links to `INDEX.HTML`, `index%2Ehtml` and a Turkish dotless-i spelling decide identically in W3's allow match and W1's eligibility (Q17); (k) `location.reload()` of the live document under `none`: the Host cancels it (`RELOAD` kind, page-initiated);
  Electron's behaviour for a veto-all listener on reload is UNKNOWN until P3 — pre-declared, the cell records both. Generation: +0 on cancel, +1 only when an allowed navigation commits. (l) Header-proven mode: the page event (no nonce) is cancelled at +0 in every order and variant — no page WRR, `ContentLoading`, epoch or app-link effect (page
  grant and effect counters 0); the Host attempt commits with an epoch under the oracle's TRUE id when its event arrives, and fails typed (`KELD-*`, not counted toward W1's cap) when it never arrives; the old document's IPC was revoked by the Host's own +1 at issue (#1192 L110), not by the page. Unproven mode: the Host attempt is refused typed at
  +0 **before** issue (no +1), the page event is cancelled at +0, and the old document and its IPC survive. (m) The reload is issued as rule 1 (i)'s header navigation; the cell records `NavigationKind`, the nonce in `RequestHeaders`, G before/after, `history.length` and a later `onLoss` recovery; the reload is attributed, admitted and commits +1 —
  until this cell passes, `reload()` of a `file:` document is a typed refusal (B18). (n) The un-nonced event is cancelled at +0 (rule 2); the attempt fails to its caller with exactly one typed `KELD-*` within `HOST_ATTEMPT_START_BOUND` (§4.6 rule 1); #1192's attempt-failure row applies (L112); nothing is re-issued; the late nonce-bearing event is
  page-initiated and cancelled at +0. Positive control in the same run: (l)'s committing attempt. T4 re-runs (l), (m) and (n) through `HostLoad`. (o) Each view decides by its own policy; the view with no policy cancels every page-initiated target at +0 and refuses the Host attempt typed at +0 (no entry, so no exemption; no policy, so off-allowlist;
  §4.6 rule 4), generation readback G.
- **Negative control:** (a) (header-proven mode: in unproven mode no Host attempt is issued) Attribute "page-initiated iff `IsUserInitiated == TRUE`" → the application's own `loadURL` (API navigations are user-initiated per Microsoft) emits `will-navigate` while a scripted `location.href` (`FALSE`) emits none — against Electron's documented rule
  (`web-contents.md` L270–276: no `will-navigate` for `loadURL`; renderer-initiated main-frame navigations emit it, throttle L42–62) and #537's recorded cells (AC-7) → mismatch in both directions → RED; at-risk 1 each per run. (b) Advance the generation at `NavigationStarting` → the #1192 generation read back after the cancelled off-allowlist click
  is G+1 where the baseline reads G (the (m) readback) → RED; a page-side IPC round trip failing (W1 #1307 AC-10) counts where W1 is implemented. (c) Treat every in-root `file:` target as on-allowlist → (f)'s links replace the document → RED. (d) **Cut the query in the `file:` allow match** → in (i) the `index.html?attacker=1` link replaces the
  document → RED; separately fold the query through the component equality → `p.html?mode=A` proceeds → RED. (e) Check the allowlist after the Host attempt's +1 → (g)'s refusal comes after a +1: the generation readback is G+1 and #1192's phase is FailedClosed where the baseline refuses at +0 with the document Live → RED (header-proven mode only: in
  unproven mode every Host attempt is refused before issue, so the order is never reached; IPC failing counts where W1 is implemented). (f′) Drop the entry exemption for Host attempts → (h)'s `index.html?x` Host attempt is a typed refusal where the baseline admits it, and, where W1's `onLoss` is implemented, the reload-entry is refused and the
  window never recovers → RED. (j′) Compare components byte-exact in one consumer (W1 or W3) → `INDEX.HTML` is allowed by one and refused by the other → the page lands FailedClosed and `onLoss` fires → RED. **(r13) (c), (d) and (j′) are pre-declared rule not exercised on the device until Q27** (B19's cancel decides those links first); the same
  single faults run in `guard_navigation_allow_forms` (§7). (l′) r12's fallback (the first parsed-equal event is provisionally the Host's) → in the page-first missing-trigger variant the page's `NavigationId` is not cancelled and the STA navigation audit records its `ContentLoading` where the baseline records none (the signal log joins at T4) (page
  oracle: `location.href` carries the assigned `?x`; the live document is the entry without a query, and both documents are the same file, so the body nonce cannot separate them) → RED; the epoch stays absent because §4.4 credits no un-nonced DOCUMENT WRR, which is recorded separately as defence in depth (epoch holder 0, effect counter 0). (l″) In
  header-proven mode, fall back to URI attribution for an event without the nonce → the same flipping observable → RED. (m′) Issue the Host reload through `Reload()` (no request, so no nonce) → it is classified page-initiated `RELOAD` and cancelled under `none` → the reload never commits → RED. (n′) Remove the deadline → the attempt never settles:
  no typed failure by the harness's own kill bound (2 × `HOST_ATTEMPT_START_BOUND`), the caller hangs → RED. (n″) Attribute a nonce after its attempt failed → the late event commits where the baseline cancels it → RED. (o′) Read one session-wide policy instead of the view's → the second view allows the target where the baseline cancels it → RED.
  (o″) Default an unbound entry to the root's `index.html` → the third view's Host attempt is admitted and the generation readback is G+1 where the baseline refuses at +0 → RED.
  - **Single fault:** Attribute page initiation using IsUserInitiated alone.
  - **At-risk precondition:** Header-proven mode; app API load and scripted location navigation both occur.
  - **Expected RED:** The will-navigate attribution disagrees in both directions with the stated oracle.

### AC-9: `did-fail-load` honesty

Original row: 449.

- **Given:** (i) Absent in-root entry (Host `404`); (ii) parser-accepted, opener-refused entry (Host `403`: directory, reparse); (iii) policy cancel; (iv) renderer error (`NavigationCompleted` failure, other `WebErrorStatus`); (v) a top-level document over `MAX_HOST_SERVED_FILE_BYTES`, and separately one refused for capacity (§4.5)
- **When:** Observe completion for each stated failure and policy cancel.
- **Then:** (i) `-6 ERR_FILE_NOT_FOUND`; (ii) `-10 ERR_ACCESS_DENIED` (documented divergence: Electron would list a directory or follow the link); (iii) **nothing**; (iv) the §4.6 table's code; (v) `-8 ERR_FILE_TOO_BIG` and `-12 ERR_INSUFFICIENT_RESOURCES` (Host `413`, `503`; a documented divergence with no Electron cell to compare), and a Host
  attempt refused so fails typed and consumes none of W1's three recoveries, counted where W1 is implemented (§4.5, B7 xi); exactly one `did-fail-load` per failed `NavigationId`; `did-stop-loading` follows. Verified against #537's recorded Electron cells (AC-7; page oracle + Electron run), not against Host records alone.
- **Negative control:** Map every failure to `-3` → case (i) reports `-3` while the Host served `404` → RED.
  - **Single fault:** Map every failure to -3.
  - **At-risk precondition:** The absent in-root entry has a Host 404 response.
  - **Expected RED:** The facade reports -3 for the 404 case.

### AC-10: Settled eval (E1, E4)

Original row: 450.

- **Given:** After `did-stop-loading`: (a) `new Promise(r => setTimeout(() => r("v"), 500))`; (b) a `try { … } catch (e) { null }` statement with a string completion value; (c) `Promise.reject(new Error("m"))`; (d) `throw new Error("t")`; (e) under page CSP `script-src 'self'`, an expression whose value is an object with a getter that calls `eval`
  and sets a marker; (f) same, with a `Proxy` whose `get` trap calls `eval` and sets a marker; (g) the page has patched `Object.getOwnPropertyDescriptor` (and `Reflect.ownKeys`) to call `eval` and set a marker, then returns a plain object; (h) under `script-src 'self'`, the **evaluated code itself** calls `eval("1")`; (i) **(r17, T3's exact head,
  which contains T4's native producer)** `executeJavaScript` issued through the facade while the document is loading (**[TARGET, B13]** for the Bun process; until then the harness drives the same wait from the native signal)
- **When:** Dispatch the stated scripts and observe their settlement.
- **Then:** (a) `"v"` after ~500 ms (probe 3/3); (b) the completion value; (c) rejection carrying `m`; (d) the facade's fixed sync-throw message (the `webContents` owner #539's shape, §10 Q3); (e) the getter runs **under the page's own CSP** (deep serialization reads own enumerable properties through `Get` inside `evaluate`, V8 L222/L257): its
  `eval` throws, marker **not** set, and the throw surfaces as CDP `-32000 "exception during deep serialization"` → typed `EvalFailed` rejection to the caller; (f) `{type:"proxy"}` is reported and the trap never runs (V8 deep serializer L339–341): marker not set — matches Electron's `DataCloneError` class; (g) marker **not** set under (v) — no
  codegen scope exists; (h) the page's `eval` is refused by its CSP (flag false, V8 L400–402): the rejection names the CSP. (i) The facade waits, the native `did-stop-loading` (§4.6) ends the wait, and the call settles with exactly one value carrying the loaded document's nonce.
- **Negative control:** Use `ExecuteScript` (probe N4) → (a) yields `{}` → RED. Separately pass `allowUnsafeEvalBlockedByCSP` default → (h) succeeds → RED. Separately transport through (ii) `callFunctionOn` + encoder → (g)'s marker is set (codegen scope open across the encoder's intrinsic calls, V8 L151/L158/L188) → RED. Separately remove the
  `did-stop-loading` producer → (i)'s wait never ends: no settle by the harness's kill bound → RED (T3 lands after T4, so this reads RED, never "not implemented").
  - **Single fault:** Use ExecuteScript in place of settled evaluation.
  - **At-risk precondition:** The Promise cell (a) is dispatched.
  - **Expected RED:** The Promise yields {} instead of its settled value.
