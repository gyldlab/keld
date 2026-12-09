# GH-1185: Original acceptance matrix (3/3)

Part of: [index](index.md)
Owns: Original lines 463–472; Original acceptance matrix

## 3. Acceptance criteria: Original acceptance matrix (3/3)

### AC-23: Coverage cells with UNKNOWN status

Original row: 463.

- **Given:** favicon (probe `r-favicon` timed out), `<link rel=prefetch>`, `navigator.sendBeacon`, web app manifest, media `Range` (probe media cells used filler bytes; `mediaError 4` proves nothing), `blob:`/`data:` workers (measured in E11 and moved to AC-28), Shared/Service Worker construction attempts, `<embed>`/`<object>` PDF, `<a download>`,
  `<script type=module crossorigin>` and dynamic `import()` (default Vite/electron-vite output) — measured in E11 and moved to AC-24, and the environment worker filter's survival when the first webview closes (the Host re-registers it on the next live webview; cell: close the first window, open a second, attempt a shared worker)
- **When:** Report the listed coverage cells and their evidence status.
- **Then:** Each is run as its own cell on the real device and reported served/refused/UNKNOWN with the request kind observed; none is claimed from the probe.
- **Negative control:** Claim any of them from the probe → validator RED.
  - **Single fault:** Claim a listed unproved cell from the historical probe.
  - **At-risk precondition:** The cell lacks the source's stated discriminating evidence.
  - **Expected RED:** The receipt validator rejects the claim.

### AC-24: Request classification (A7)

Original row: 464.

- **Given:** One load issuing a top-level document, an `<iframe>`, an `<object>` and an `<embed>` HTML document, classic `<script>`, `<script type=module>` (same and other directory, static `import`), `import()`, `<link rel=modulepreload>`, `<script crossorigin>`, `<img crossorigin>`, `<link rel=stylesheet crossorigin>`, `<link rel=preload as=font
  crossorigin>`, `@font-face` (inline, external stylesheet, `FontFace` API), plain `<img>`, plain stylesheet, XHR and `fetch()` to in-root `file:` URLs; the same classic script, plain image, plain stylesheet and media file with a case variant of the root prefix; **dev/release differential (r10)**: the same application under `keld dev` (`hsa`) and
  as an installed launch, with an `onHeadersReceived` listener, recording response headers on a classic script and an image, `Content-Type` for `.wasm`, `.svg` and `.mjs`, and a media seek (also on a request past the 256-hold bound); the listener cells and NC (5) run in T5, which lands S1 (B13)
- **When:** Issue the listed resource kinds and compare the classification and listener cases.
- **Then:** WRR log per request: contexts 1 and 7 (8 if reported) and every request whose WRR headers carry `Origin` (E11: value `null`, no `Sec-Fetch-*` visible) → **Host-served**; classic script, plain image, plain stylesheet, `@font-face` (no `Origin`) and other 16 → **verified, held, no response**; a case variant of the root prefix →
  **Host-served** whatever its context, no hold (AC-30), a media seek on it recorded like the dev/release one (no `Range`, §4.4). Page oracle (E11 `cm-hso`, 2/2 runs): every module, `import()`, `modulepreload`, `crossorigin` script/image/stylesheet and crossorigin font-preload cell loads and executes, without `Access-Control-Allow-Origin`; classic
  script, plain image and the three `@font-face` forms load on pass-through. In-root `fetch`/XHR `200` with no switch; out-of-root `403` empty (E10). Dev/release: app headers reach exactly the release classes in both modes and `Content-Type` matches per class; any media-seek difference is recorded as a divergence (Range is UNKNOWN, AC-23).
- **Negative control:** (1) Classify by `RequestedSourceKind == DOCUMENT` (E9: `DOCUMENT` for every request) → every subresource is served → served count = request count (19/19 on the E8 workload) and E8's serving cost returns (+34–36 %) → RED. (2) Drop the `Origin` rule (r7 `hs`) → the module same-/other-directory, static-import, `import()`,
  `modulepreload`, `crossorigin` script/image/stylesheet and crossorigin font-preload cells fail (E11 `cm-hs`, 2/2) → RED. (3) Pass context 7 through → in-root `fetch`/XHR fail (`TypeError`/status 0, E10 `sx-hyb-off`) → RED. (4) Pass frame `DOCUMENT`s through → the frame carries no Host CSP header and the AC-25 `'none'` fixture's scripts run inside
  it → RED. (5) Under `hsa`, apply app headers to every Host-served request regardless of release class → the dev classic script carries the listener's header and the installed one does not → RED.
  - **Single fault:** Classify using RequestedSourceKind equal to DOCUMENT.
  - **At-risk precondition:** The fixture issues document and subresource requests; E9 reports DOCUMENT for all.
  - **Expected RED:** The served count equals request count and the stated serving cost returns.

### AC-25: The served document's CSP governs pass-through subresources; CSP is not containment (A16)

Original row: 465.

- **Given:** Host-served documents carrying, one per cell, `script-src 'none'`; `script-src 'self'`; `script-src 'nonce-…'`; `img-src 'none'; style-src 'none'`; `script-src file:///<root>/csp/ext.js`; no CSP — each loading same-directory `file:` scripts, an inline script, a nonced inline script, a `data:` script, a stylesheet and an image;
  **cross-directory** `'self'`, `'none'` and no-CSP pages at the root and at a deep path loading `js/a.js`, `lib/x/b.js`, `./js/../lib/x/c.js` (root) and `../../js/a.js`-style paths (deep page), plus an out-of-root script and a junction-reached one; **T2 device cell**: a `'sha256-…'` hash source
- **When:** Load the CSP variants and observe script and outside-root effects.
- **Then:** As E9 `h-csp` (with the switch) and both E10 `hs` corpus runs (no switch; origin as measured in E10's no-switch matrix rows under the same environment configuration), every cell identical: `'none'` blocks every script; `'self'` runs the same-directory `file:` scripts and blocks inline/`data:`; the nonce policy runs only nonced scripts;
  `img-src`/`style-src 'none'` block the pass-through image and stylesheet; no CSP runs everything. Cross-directory (E11 `cx`, 12/12 cells over 2 runs): `'self'` runs every in-root script from the root and from the deep page, inline is blocked, `'none'` blocks all. **CSP is not a containment boundary**: under `'self'` the out-of-root and
  junction-reached script URLs raised **no** CSP violation; only the Host's `403` stopped them (E11). The exact `file:` host-source blocked its own script on this runtime — recorded as a runtime quirk (CSP3 would admit it), not required. Pass-through `Content-Type` is Chromium's extension mapping (E9). Hash sources are UNKNOWN until their cell
  runs.
- **Negative control:** (1) Drop the CSP header from the served document → the `'none'` cell runs its `file:` scripts → RED. (2) Run the `'self'` cross-directory page with the Host's refusal disabled (observe) → the out-of-root script runs with no CSP violation (INFERRED from E11, where only the `403` stopped it) — shows that containment rests on
  the Host, not on CSP.
  - **Single fault:** Drop the CSP header from the served document.
  - **At-risk precondition:** The script-src none document loads its file scripts.
  - **Expected RED:** The forbidden file scripts run.

### AC-26: Root swap and in-root race (A20, A23)

Original row: 466.

- **Given:** (i) After admission the root's **parent** mutation owner renames `<root>` → `<root>.swapped` and plants a junction `<root>` → OUT (look-alike names, other nonces), then the page loads Host-served and pass-through requests. The fixture root has **nothing open beneath it** except the Host's own root handle, because an open handle beneath
  a directory alone makes its rename fail with `ERROR_ACCESS_DENIED` (5, E9 share-mode table; both production roots contain the running `keld-host.exe`, `app_session.rs:1533-1534`, `:3014`); (ii) after verification and before Chromium's open, a pass-through classic `<script>`, `<img>` and stylesheet have their leaf replaced by rename and,
  separately, their directory replaced by a junction to OUT (deterministic injection); (iii) the leaf is replaced by an **in-root** file right after verification (the instant at which E11's separate hold chain had a gap); (iv) **release cells**: success, cancelled (`src` cleared, `window.stop()`, iframe removed or navigated), removed-from-DOM,
  CSP-blocked, duplicate and same-URI loads, page and Host navigation, webview close; (v) **T2 device cell**: three documents in sequence, each holding, then a blank document; and one document issuing 300+ distinct pass-through images (the 256-hold bound); and, under `keld dev` (`hsa`), one document loading `a/b/img.png` (r12); (vi) **subresource
  across the G-change** (r12): a hook holds `ContentLoading` of document G₂ in the Host's queue while G₂'s first pass-through subresource WRR is handled and held, then releases it, and the harness replaces that file by rename-over before Chromium's open; (vii) **hold across a Host attempt's issue** (r13): a hook defers document G₁'s pass-through
  WRR after its hold is taken, the Host issues a `loadURL` (#1192's +1 at issue, L110), the hook completes the deferral, and the harness replaces the file by rename-over before Chromium's open; run once with the attempt committing and once with it failing
- **When:** Force the root and in-root mutation schedules.
- **Then:** (i) The rename fails with **`ERROR_SHARING_VIOLATION` (32)** — the code is counted, so a 5 from a handle beneath does not pass — and every cell matches its verified identity (E9 hybrid with the no-`DELETE` root: 0/9). (ii) The verified bytes are delivered 24/24 per kind and injection, every swap fails (32), and, under r10's
  retirement-only release, a held leaf cannot be rewritten (32) or replaced by rename (5) until retirement and both succeed afterwards (E14 rewrite cell, 3 runs; E11 `hsh`, `hsh-post` measured r9's earlier release). (iii) The verified bytes are delivered: E12 gap cell 288/288 (swaps fail 32, rename-over 5); the hold **is** the verification handle
  (opened share `READ`), so no verify → hold gap exists. (iv) No hold outstanding after retirement or close in any cell (E12, 3 runs each, `hsoh` and `hsod`; E14 `hsoz`, 3 runs); cancelled loads released only by retirement/close; same-URI holds released as a multiset. (v) Each document's holds are all released at its retirement and none earlier;
  while held, a rename of each document's own directory (the documents use disjoint directories; one that renames is renamed back and the cell fails) fails **32** (the retained chain, AC-29) and succeeds after that document's retirement; 0 outstanding after the last retirement and every exclusive open succeeds; at the bound the first 256 are held,
  the rest Host-served, all images decode (E14 `hsoz`: 3/3 each; peak 768 handles). Under `hsa`, after the load completes and while the document lives, a rename of `a/b` succeeds (no chain is retained for `Serve`). (vi) The verified bytes are delivered and the hold is released only at G₂'s retirement; at-risk 1 per run. (vii) The rename-over fails
  (32/5) and the verified bytes are delivered; the hold is released at the attempt's commit, or, when the attempt fails, only at a later commit or webview close; at-risk 1 per variant.
- **Negative control:** (i) Open the session root handle **with** `FILE_SHARE_DELETE` (E9's probe control; built in the STA harness as a std handle wrapped by `Dir::from_std_file` and served in `hso` mode — in production only the dev stage's std handle could carry it, since cap-primitives strips `DELETE` from every directory open,
  `oflags.rs:28-36`, and the dev stage runs `hsa`, where every byte is read through handles beneath the original root) → the rename succeeds where the baseline fails 32 and later pass-through reads come from OUT: E9 control 4/9 under all-context pass-through; under `hso` the predicted at-risk set is 2 of 9 (the classic script and the plain image;
  INFERRED) → RED. If the fixture cannot keep the root free of handles beneath it, the NC is pre-declared **rule not exercised**. (ii) No hold (r7 `hs`) → the replacement 24/24 and OUT 24/24 per kind (E11 `sr-hs`) → RED. (iii) No hold (`hso`) → the gap attack succeeds 144/144 (E12) → RED. (iv) Remove the retirement/close release → 14 (`hsoh`) / 15
  (`hsod`) holds outstanding and the exclusive-open detector fails 32 (E12) → RED. (v) Remove the retirement release (E14 `hsozx`) → 18 holds outstanding and 18 exclusive opens fail 32 → RED; remove the bound → more than 256 holds outstanding in the bound cell → RED; release the leaf but keep the chain at retirement → the directory renames still
  fail 32 → RED; retain the `Serve` chain → under `hsa` the rename of `a/b` fails 32 → RED. (vi) Key the hold by the generation current at the WRR (for G₂'s Host attempt, the attempt's `AwaitingCommit` generation from its issue-time +1, #1192 L110, which stops being current at the attempt's commit, L111) → the released `ContentLoading` frees it,
  the rename-over lands before Chromium's open and the replacement is delivered → RED. (vii) Release holds at the issue-time G-change → the rename-over lands before Chromium's open and the replacement is delivered → RED.
  - **Single fault:** Open the root with FILE_SHARE_DELETE.
  - **At-risk precondition:** The parent mutation owner can attempt the root rename with only the specified Host root handle open.
  - **Expected RED:** The rename or replacement effect violates the original root-pin oracle.

### AC-27: Drive-letter binding (A21)

Original row: 467.

- **Given:** The project is reached through a `subst` letter `K:` → `…\A`; a separate same-user process rebinds `K:` → `…\B` (look-alike files) while the page loads
- **When:** Attempt the subst-root admission and the stated rebinding control.
- **Then:** (i) Admission from the `K:` spelling is **refused** typed (`KELD-*`, naming the final path to launch from) because `QueryDosDeviceW("K:")` names a session-defined target (`\??\…`), not a volume device. This is fail-early UX: containment does not depend on it, because the root URL is spelled from the final path and R7 refuses every `K:`
  URL as `OutsideRoot`. A project reached through a junctioned ancestor, cross-volume included, is **admitted** and re-spelled from its final path. (ii) A root spelled by its final path is unaffected by rebinding a spare letter: E9 0/12 — that run's URLs were spelled with the final path's `D:`, so it does **not** test `K:` URLs. Not exercised
  (pre-declared UNKNOWN): shadowing the **real** volume letter of the final path. E9 `ddd`: an AppContainer and an LPAC child get `ERROR_ACCESS_DENIED` (5) from `DefineDosDeviceW`; a medium-IL same-user child succeeds and the Host's session sees the mapping.
- **Negative control:** (i) Remove the admission refusal → no typed `KELD-*` error at admission (the app boots under the `D:` spelling and every `K:` link is `403` `OutsideRoot`) → RED. (ii) With a declared test seam that admits a `K:`-spelled root URL (precondition printed; STA harness in `hso` mode — under `keld dev` (`hsa`) every byte is read
  through the root handle and a rebind cannot reach a read), spell the URL from the requested letter → E9: 5 of 12 cells, exactly the pass-through ones, deliver `B`'s bytes → RED.
  - **Single fault:** Remove the admission refusal.
  - **At-risk precondition:** The project path uses the K: substitution.
  - **Expected RED:** The typed admission error is absent.

### AC-28: Keld-owned browser arguments (A22)

Original row: 468.

- **Given:** (i) The environment as Keld creates it; the page constructs `new Worker('wesc.js')` (in-root) and `new Worker('../../out/wout.js')` itself, and `blob:`/`data:` classic, module and shared workers whose `importScripts`, `fetch`, `import()` and nested `Worker` target out-of-root, junction-reached and in-root files;
  `navigator.serviceWorker.register`; (ii) `self.origin`/`location.origin` and an in-root `file:` frame's DOM; (iii) in-root and out-of-root `fetch`/XHR and a cross-origin `https:`/`http:` URL without CORS; (iv) `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--allow-file-access-from-files` (and, separately, a benign `--user-agent=…`) is set (a) in the
  environment of `keld dev` and (b) in the environment of a directly launched installed `keld-host`; (iv′) **fail-first case and enumeration cells (r16)**: on a real Windows installed-host launch (no Keld launcher), separately, `webview2_additional_browser_arguments=--allow-file-access-from-files` (lowercase), `WeBvIeW2_UnknownFutureSetting=x`
  (mixed case, unknown suffix) and the canonical `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--allow-file-access-from-files`; under `keld dev`, the same three spellings in the launcher's environment; an isolated guard-off fixture first records, per spelling, whether the loader applies it (worker cells escape); (v) **T2 device cell** (B16): each loader
  policy of rule (3) under HKCU, value names the executable's file name, `*` and the process's AUMID (one ending in `.exe`); `AdditionalBrowserArguments`, `UserDataFolder` and `BrowserExecutableFolder` (administrator-only and user-writable targets) under HKLM; (vi) source test over `keld-wv`/`keld-cli`, and a unit test of the one name classifier
- **When:** Exercise the worker and browser-argument/policy cells.
- **Then:** The oracle counts **out-of-root nonces delivered** (WRR counts are reported, not scored). (i) Page-constructed `file:` workers throw `SecurityError`; `blob:`/`data:` classic and `data:` module/shared workers construct with origin `null`, `blob:` module and `blob:` shared workers fail to start, `serviceWorker.register` rejects; every
  `file:` load from those workers fails — out-of-root and junction `importScripts` raise WRR and get `403`, in-root `importScripts` is allowed and passed through yet still fails `NetworkError`, and `fetch`/`import()`/nested workers raise no WRR and are blocked by Chromium — identically in an observe run (E11 `b15-hs` ×2, `b15-hs-allk`,
  `b15-observe`): **0** out-of-root nonces. (ii) `self.origin == "null"`, `location.origin == "file://"`, the frame's `contentDocument` is `null`. (iii) In-root `200` (Host-served), out-of-root `403` empty, cross-origin fails (E10). (iv) (a) the launcher removes the variable from the Host's environment, the environment is created and 0 nonces
  arrive (INFERRED from E11 `env-af-clearenv`, where it was absent at creation); (b) `keld-wv` refuses environment creation with a typed `KELD-*` error naming the variable and no page loads (E11 `env-af-refuseenv`). (iv′) Each installed-host cell is refused typed, naming the variable as spelled, **before environment creation** (keld-wv's
  environment-creation count 0) with **0** out-of-root nonces; under `keld dev` the launcher removes all three spellings, the Host's enumeration finds none, the environment is created and the sanitized launch reaches its page with 0 out-of-root nonces. A spelling the guard-off fixture shows the loader ignores is reported; its refusal still scores
  and its escape counts as **rule not exercised**. (v) Typed `KELD-*` refusal naming the root, key and value name for every refused policy; an HKLM `BrowserExecutableFolder` at an administrator-only folder launches and the boot diagnostics record that runtime's version and image path; at a user-writable folder it is refused (B16). (vi) Options
  `AdditionalBrowserArguments` empty; the KEL-66 test (`crates/keld-wv/src/webview2/mod.rs:4851-4875`) is extended to refuse `--allow-file-access-from-files` and `--allow-universal-access-from-files` by name; the classifier unit test matches a prefixed name with an empty value, a non-Unicode value and a non-Unicode suffix, does not match `WEBVIEW2`
  without the underscore or `XWEBVIEW2_…`, and finds a match placed last in the enumeration.
- **Negative control:** (1) Put `--allow-file-access-from-files` in the options → every worker kind and the page-constructed out-of-root worker deliver OUT nonces (3/3 targets) with zero WRR events for those loads (E10 every host mode; E11 2 runs and with source kinds `ALL`) → RED. (2) Drop both the launcher removal and the refusal with the
  variable set → OUT nonces 3/3 and `self.origin == "file://"` (E11 `env-af`); separately drop only the refusal → case (b) escapes (installed launches have no Keld launcher); options `""` or no options object does not override it, and on a conflicting argument the environment value wins (E11 `env-af-nullopts`, `env-afua-optua`: the page's user
  agent is the variable's) → RED. (3) (r16) Single faults on the (iv′) cells, each in its own run: (3a) a case-sensitive `starts_with("WEBVIEW2_")` → the lowercase and mixed-case installed-host cells create the environment (count 1 where the baseline reads 0) and, where the guard-off fixture showed the loader applies the lowercase spelling, OUT
  nonces arrive → RED; the uppercase cell stays refused, so the fault is single. (3b) a fixed `var_os` list of Q21's five names → the `WeBvIeW2_UnknownFutureSetting` cell creates the environment → RED (the lowercase cell is not this mutant's at-risk cell: `var_os` on Windows resolves a name through `GetEnvironmentVariableW`, case-insensitively, as
  observed above). (3c) the launcher removes a fixed uppercase list of Q21's five names → under `keld dev` the `WeBvIeW2_UnknownFutureSetting` spelling reaches the Host, which refuses, so the sanitized launch fails where the baseline launches → RED (the lowercase spelling of a listed name is not this mutant's at-risk cell: std's Windows `EnvKey`
  removes it case-insensitively).
  - **Single fault:** Put --allow-file-access-from-files in the options.
  - **At-risk precondition:** The worker fixture reaches the stated in-root and outside-root targets.
  - **Expected RED:** OUT nonces are delivered with zero WRR events for those loads.

### AC-29: Resource-source API: open intent and chain ownership (A23, C3)

Original row: 469.

- **Given:** Windows test of keld-core's `AppResourceSource` through the published trait, over a fixture root `<root>/a/b/f.js` with nothing else open beneath `<root>`: (i) `open([a, b, f.js], Serve)` and, with the result alive, an in-place rewrite of `f.js` and a rename of `f.js`; (ii) on a fresh copy of the fixture ((i) and (ii) each start from
  one; (iii) continues (ii)), `open([a, b, f.js], Hold)` and, with the result alive, the same rewrite and rename, then a rename of `a/b` and of `a`, and then, with its `chain` kept and its `file` dropped (both fields are public), the same two directory renames; (iii) the `OpenedResource` of (ii) dropped (the hold table's retirement step), then the
  same four mutations
- **When:** Use the published AppResourceSource trait with each requested open intent and mutation.
- **Then:** (i) Both succeed (`Served` shares `READ \| WRITE \| DELETE`). (ii) The rewrite fails 32 and the leaf rename fails (5 or 32, counted); the renames of `a/b` and `a` fail with **32** (`ERROR_SHARING_VIOLATION`: the retained chain handle lacks `FILE_SHARE_DELETE`), not 5, which is what a leaf handle beneath produces on its own (E9
  share-mode table), so the code separates a retained chain from a leaf-only hold (INFERRED until run: E9 measured 32 for a directory handle without `DELETE` and 5 for a handle beneath, never both at once); with the leaf dropped and the chain kept, both directory renames fail 32. (iii) All four succeed.
- **Negative control:** (1) `Serve` mapped to `Share::Pinned` → (i) the rewrite fails 32 → RED. (2) `Hold` mapped to `Share::Served` → (ii) the rewrite succeeds → RED. (3) The chain dropped inside `open` (a leaf-only hold) → with the leaf dropped and the chain kept, the renames of `a/b` and `a` succeed where the baseline fails 32 → RED
  (discriminating whatever code Windows returns while the leaf is also open; the 5-vs-32 reading of that combined state stays INFERRED). (4) The source keeps a clone of the chain (a hidden map) → (iii) the directory renames still fail → RED.
  - **Single fault:** Map Serve to Share::Pinned.
  - **At-risk precondition:** The Serve result is alive while the fixture rewrites the leaf.
  - **Expected RED:** The rewrite fails with error 32.

### AC-30: Case identity: two locks (A24)

Original row: 470.

- **Given:** An NTFS fixture built by an elevated operator (a UAC action; without it **rule not exercised**, receipt says so; precondition printed): `<T>\caseparent` case-sensitive; its children `MyApp` and `myapp` distinct; `MyApp` cleared while empty (Microsoft says new directories inherit, and elsewhere that Windows-created ones are not case
  sensitive; unmeasured, E16, so the fixture reads every directory's flag, §7); each holding `js/app.js`, `js/m.js`, `css/a.css`, `img/a.png`, `data.json`, `f.html`, SAFE in `MyApp`, OUT in `myapp` (same names, other nonces); and a regular tree `<T>\plain\MyApp`. (i) Admit `<T>\caseparent\MyApp`; (ii) admit a root that itself carries the flag;
  (iii) **positive, regular case:** admit `<T>\plain\MyApp`; request each kind with the exact spelling, with a lower-case drive letter, and with the variant `<T>/plain/myapp/…`; (iv) **lock 2 alone:** the STA harness in `hso` mode builds the root over `<T>\caseparent\MyApp` directly through the published `AppResourceSource` trait, so keld-core's
  boot admission is not on this path (precondition printed; no hook in admission exists and none is added), and the page requests `file:///<T>/caseparent/myapp/…` as classic `<script>`, stylesheet and `<img>` (pass-through classes) and as module script, `fetch` and `<iframe>` (Host-served classes); (v) a case-sensitive directory beneath a regular
  root holding `A.js` and `a.js`; (vi) with a root admitted and pinned, the elevated operator enables the flag on its parent and on the root; (vii) a seam fails the flag read on a volume that reports `FILE_CASE_SENSITIVE_SEARCH`, and separately a seam clears that bit (a FAT volume has no DACL for the dev stage's check to pass, INFERRED, so it
  cannot reach this read)
- **When:** Exercise the case-sensitive-parent fixture and both independent locks.
- **Then:** (i), (ii) Admission refused typed (`KELD-*`, naming the directory), environment-creation count 0, opener count 0. (iii) Exact and lower-case-drive spellings keep AC-24's classes; the variant is Host-served for every kind from the pinned handle: pass-through count 0, no hold, delivered identity SAFE, each kind loads under the fixture
  document's `script-src 'self'`, and `Content-Type` equals the exact spelling's (§4.4's drift guard). (iv) Every kind `200` from the pinned `MyApp` with SAFE; pass-through count 0, no hold; OUT's nonce 0 in the page; OUT never read: Host opener count on `myapp` 0 and no `msedgewebview2.exe` open of any OUT file in an elevated ETW session (ETW not
  run → INFERRED-strength, printed). (v) `403`, empty, `OpenRefusal::CaseSensitive`, bytes read 0. (vi) The OS result of each set is recorded: Microsoft predicts a refusal on a non-empty directory (§4.4); if a set succeeds on a pinned root, (iv) re-runs through real admission with the flag set afterwards, and the receipt says Microsoft's rule did
  not hold here. (vii) Failed read: admission refused typed. Bit clear: no flag read, `directory_case` returns `Insensitive`. At-risk: 6 kinds per run in (iv), 1 per other cell.
- **Negative control:** One fault each. (1) **Lock 1 reads only the root's flag** → (i)'s admission succeeds (admission count 1 where the baseline reads 0) → RED, scored at admission and never at OUT, because lock 2 still Host-serves the variant; (iv) stays green. (2) **Pass through on ignore-case R7 equality** (`root_spelling` ignored) → in (iv)
  the classification audit counts 3 pass-through requests where the baseline counts 0 → RED; where Chromium then reopens the variant, OUT's nonce reaches the page, the stronger RED; where it refuses or opens SAFE the receipt records that the reviewer's exploit path did not materialize on this runtime, and the audit's RED stands. Admission's refusal
  in (i) would pre-empt this mutant, which is why (iv) runs beneath admission in the harness: with mutant (2) through boot, (i) still refuses, so each lock flips alone. (3) Host-serve by reopening the URL's path instead of the pinned handle (AC-4's `CreateFileW` fault) → (iv)'s Host-served classes deliver OUT → RED. (4) Drop the walk's
  per-directory flag read → (v) serves `200` → RED. (5) Treat a failed flag read as clear → (vii) admits → RED. (6) Compare the drive letter ordinal → AC-5's other-case golden → RED; on the device the URL arrives upper-cased (§4.4), so the lower-case-drive cell is **rule not exercised** unless the WRR URI itself shows a letter case other than the
  admitted one, receipt says so.
  - **Single fault:** Read only the root case flag at admission.
  - **At-risk precondition:** The elevated fixture has a case-sensitive parent and the admitted child is case-insensitive.
  - **Expected RED:** Admission succeeds when the baseline refuses.

### AC-31: Host-served memory budget (A25)

Original row: 471.

- **Given:** A fixture root with near-cap files (each `MAX_HOST_SERVED_FILE_BYTES` − 1 MiB), one file over the cap, and more than `MAX_HOST_SERVED_IN_FLIGHT` small files. (i) The page issues parallel `fetch`es of three near-cap files and 1,100 small ones while `profile-test-hooks` barriers hold first worker completions, then STA delivery, then
  release; (ii) the same under `keld dev` (`hsa`), adding classic scripts and images; (iii) release mode at the 256-hold fallback: 256 holds taken, then near-cap classic images; (iv) the over-cap file in release as classic `<script>` and `<img>` with holds free, then at the bound, then as `crossorigin` script, module, `fetch`, `<iframe>` and with a
  case variant of the root prefix; under `keld dev` as each of those; (v) **positive:** the E8 draw.io workload and the E13 Vite fixture in both modes; (vi) webview close with one read queued and one running at the worker barrier, a second webview refilling the budget meanwhile; a `fetch` aborted in flight; a document navigated away with entries in
  flight; an injected worker read error; and an injected failure to create the refusal response; (vii) **residency (Q29):** the page keeps 8 near-cap `Response` objects with unread bodies
- **When:** Issue the parallel requests and hold the specified response stages.
- **Then:** At the ledger owner (`profile-test-hooks` readback) at every barrier in every mode: peak reserved bytes ≤ `MAX_HOST_SERVED_RESERVED_BYTES`, peak in-flight ≤ `MAX_HOST_SERVED_IN_FLIGHT`, active read workers ≤ `HOST_SERVE_READ_WORKERS`; an independent test accountant around the worker's buffer allocation agrees. Exactly one response per
  request (per-WRR ledger: `200`, `413` or `503`; deferrals completed = deferrals taken); reserved bytes 0 at quiescence, and a request refused `503` succeeds when re-issued then. (iv) Release: classic script and image delivered through the hold, no reservation; at the bound and for every other kind `413`, empty; under `keld dev` `413` for all. (v)
  No `413`, no `503`; peak reserved, peak in-flight and the longest worker-queue wait reported per workload and mode (§4.5). (vi) Every entry settled once, reserved bytes 0, a running read's reservation released only at its worker's post, and no deferral completed with no response set; with no refusal response the webview is retired typed and
  Chromium delivers nothing for that URL. (vii) Host private bytes peak recorded against Q29's gate.
- **Negative control:** One fault each, in the cell it names; (1) and (3)–(6) run in (i), (ii) and (iii). (1) **Disable only the aggregate reservation** → the accountant's peak exceeds the budget → RED. (2) Drop the per-file cap → (iv)'s file is read into a buffer → RED. (3) Drop the in-flight cap → peak in-flight exceeds the constant → RED. (4)
  Release the reservation at worker completion → with STA delivery held the accountant's peak exceeds the budget → RED. (5) The overflow path drops the deferral → that request gets no response by the harness's kill bound → RED. (6) The error path completes twice → the ledger reads 2 → RED. (7) An over-cap `CaseVariant` request falls back to
  pass-through → hold count 1 where the baseline answers `413` → RED. (8) The error path completes with no response set → the file's bytes reach the page in (vi) where the baseline delivers none → RED. (9) Webview close releases a running read's reservation → in (vi) the second webview's reads push the accountant's peak over the budget → RED.
  - **Single fault:** Disable only aggregate reservation.
  - **At-risk precondition:** The named near-cap requests reach the accountant's reservation boundary.
  - **Expected RED:** The accountant's peak exceeds the budget.
