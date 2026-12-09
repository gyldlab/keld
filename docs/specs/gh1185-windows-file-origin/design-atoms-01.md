# GH-1185: Atomic decomposition and input decisions (1/1)

Part of: [index](index.md)
Owns: Original lines 473–527; Atomic decomposition and input decisions

## 4. Design: Atomic decomposition and input decisions (1/1)

### 4. Design

### 4.1 Atomic decomposition (decision input)

Evidence classes: FACT, PROBE (run ids `baseline r1–r3`, `n1–n6`), INFERRED, UNKNOWN (named
probe). Security atoms separate identity, authentication, authorization, OS containment,
lifecycle/revocation and evidence provenance; performance atoms are in §9.

Original table columns: Atom · Owner / boundary · Inputs → outputs · Failure mode · Observable · Evidence · Edges · first falsifier
- **Atom:** A1 Loading path
- **Owner / boundary:** `keld-core` boot → `keld-wv` `navigate`
- **Inputs → outputs:** admitted root + entry components → `Navigate(file URL)` (a header navigation in header-proven mode, §4.6 rule 1)
- **Failure mode:** string load yields `about:blank` identity
- **Observable:** AC-1
- **Evidence:** FACT W1 source probe; code `:3653`/`:3654`
- **Edges · first falsifier:** · AC-1 NC

- **Atom:** A2 Request census and filter scope (coverage, cost)
- **Owner / boundary:** WebView2 filter normalization + `keld-wv` registration
- **Inputs → outputs:** `file:*` + `CONTEXT_ALL`; source kind `DOCUMENT` per webview before first `Navigate`, `SHARED_WORKER \| SERVICE_WORKER` once per environment (together: all source kinds) → every `file://` request a page or worker can issue raises WRR, no other scheme does; worker `fetch`/`import()`/nested-worker loads raise none and Chromium
  blocks them without the switch (E11)
- **Failure mode:** late registration; `*` filter puts every remote request on the UI thread; worker source kinds missing (shared-worker `importScripts` invisible)
- **Observable:** AC-2, AC-19, AC-28
- **Evidence:** PROBE n2 (under `*`; second document only per note 268); PROBE E11 (`data:` SharedWorker `importScripts`: WRR only with the worker source kinds); FACT L1307 normalization, `_22` L51/L63
- **Edges · first falsifier:** precondition of A8 · n2 under `file:*`, both documents

- **Atom:** A3 Admitted root (identity of the root)
- **Owner / boundary:** `keld-core` boot (dev DACL; KEL-254 selection)
- **Inputs → outputs:** admission → one retained `Dir`
- **Failure mode:** handle dropped and reopened by path
- **Observable:** AC-4
- **Evidence:** FACT dev handle dropped today; `tree: Dir` retained
- **Edges · first falsifier:** → A5, A20, A21 · junction swapped in after admission is followed

- **Atom:** A4 URL → components (authentication of the name)
- **Owner / boundary:** `keld-guard` parser
- **Inputs → outputs:** URI + `AdmittedRootUrl` → components or refusal
- **Failure mode:** double decode; authority; ADS; `~`; Win32 spellings
- **Observable:** AC-5
- **Evidence:** PROBE parser cells; FACT grammar; FACT Chromium pre-canonicalises `%2e%2e`
- **Edges · first falsifier:** independent of A5 for `:`/`~`; redundant for `..`/trailing dot · AC-5 NC

- **Atom:** A5 Open (OS containment)
- **Owner / boundary:** `keld-update` `open_regular_beneath`, **per-component** cap-std no-follow walk (normative)
- **Inputs → outputs:** `&Dir` + components → regular-file handle + `nlink`
- **Failure mode:** reparse followed (multi-component `open_with` follows intermediate relative symlinks); directory; Win32 name layer
- **Observable:** AC-3 opener cells, AC-4
- **Evidence:** FACT cap-primitives relative `NtCreateFile` + `FILE_OPEN_REPARSE_POINT`; PROBE `gh1185-capstd-junction-2026-10-30` (3/3 identical, keld-research note 268): cap-std 4.0.3 refuses an intermediate junction in every form (multi-component path and default `open_dir`: "a path led outside of the filesystem", for out-of-root and in-root
  targets alike; `open_dir_nofollow`: os error 681), while the ambient `std::fs` negative control reads the out-of-root sentinel through the same junction; directory/file symlinks UNTESTED (creation needs privilege)
- **Edges · first falsifier:** ← A3 · AC-4 NC

- **Atom:** A6 Hardlink authority (authorization)
- **Owner / boundary:** KEL-254; W3 reads back
- **Inputs → outputs:** `nlink` + DACL → served + receipt
- **Failure mode:** namespace write taken as the only authority
- **Observable:** AC-17
- **Evidence:** FACT owner decision + correction
- **Edges · first falsifier:** · role write grant

- **Atom:** A7 Request classification and response contract (hso)
- **Owner / boundary:** `keld-wv` handler
- **Inputs → outputs:** WRR `ResourceContext` 1 (documents incl. `<object>`/`<embed>` HTML), 7, 8 (`fetch`/XHR), any request whose WRR headers carry `Origin` (CORS mode), or any request with a `CaseVariant` root spelling (§4.4): `200` from the verified handle with Host `Content-Type` (one `keld-wv` table), `Content-Length` and S1 headers, the
  baseline CSP on 1 only; any other context: verified and held, **no** response (A23); refusal: `403`/`404` empty
- **Failure mode:** classifying by `RequestedSourceKind` (always `DOCUMENT`: every request served, E8 cost); a document passed through (no Host headers); `fetch`/XHR or CORS-mode loads passed through (they fail from an opaque origin)
- **Observable:** AC-3, AC-9, AC-16, AC-18, AC-24
- **Evidence:** PROBE E9/E10 census; PROBE E11 `cm` (every CORS-mode cell fails passed through, loads Host-served; `Origin: null` at WRR; no `Sec-Fetch-*` visible)
- **Edges · first falsifier:** → A16, A23 · AC-24 NCs

- **Atom:** A8 Served-document identity
- **Owner / boundary:** `keld-wv` per-navigation record for **every** top-level navigation (all schemes)
- **Inputs → outputs:** allowed `NavigationStarting(n)` + DOCUMENT WRR carrying `n`'s attempt nonce (r13; URI equality is not proof) → `ServedDocument`
- **Failure mode:** URL text as identity; a frame record (same URI included) attached to `n`
- **Observable:** AC-6
- **Evidence:** INFERRED timing; UNKNOWN `IsErrorPage` for Host `404` (Q7); FACT no frame or navigation id on WRR (SDK 1.0.3650.58); UNKNOWN nonce on the WRR request (Q22 b) and page-initiated proof (Q27, B19)
- **Edges · first falsifier:** ← A2, A10; → A12 (gate sees all navigations) · AC-6 NC, (d′)

- **Atom:** A9 Navigation events → facade
- **Owner / boundary:** `keld-wv` → `AppWindowEvent` → facade
- **Inputs → outputs:** WebView2 events → Electron emission rules
- **Failure mode:** fabricated/reordered; `did-fail-load` on cancel
- **Observable:** AC-7, AC-9
- **Evidence:** FACT Electron v45.1.0 L2745–2752, L2872, L2932–2933
- **Edges · first falsifier:** ← A8 · AC-7 NC

- **Atom:** A10 `will-navigate` policy and attribution
- **Owner / boundary:** `keld-wv` (allowlist on the original event) + facade (notification) + `keld migrate` (allowlist derivation)
- **Inputs → outputs:** `NavigationStarting` → allow/cancel (+0) and notification
- **Failure mode:** allowlist after +1 (revokes live document, W1 #1307 AC-10); `IsUserInitiated` as initiator; URI equality or event order as proof of Host initiation (r11/r13, AC-8 (l)); redirect hop of a Host attempt cancelled
- **Observable:** AC-8
- **Evidence:** FACT: no deferral; FACT #1192 L107 (+0 on cancel); UNKNOWN history-kind emission (P3); UNKNOWN header exposure for `file:` (Q22, B18)
- **Edges · first falsifier:** edge to #1192 L108–112 and W1 #1307 AC-10 made explicit: W3 performs no Host load for page navigations · AC-8 NC

- **Atom:** A11 Eval mechanism
- **Owner / boundary:** `keld-wv` CDP
- **Inputs → outputs:** script → settled value/rejection/destroyed
- **Failure mode:** `ExecuteScript` targeting; codegen scope
- **Observable:** AC-10
- **Evidence:** PROBE n4; FACT V8 L151, L400–402
- **Edges · first falsifier:** · n4

- **Atom:** A12 Eval lifecycle/revocation
- **Owner / boundary:** one `keld-wv` state machine (`Pending → Retired \| Settled`) over #1192's generation, local settlement only; the handoff is one synchronized admission transaction of the Host primary writer, `PrimaryRouterHandle::try_admit_eval_settle` (new, r16), over one Host-minted eval ticket and one bounded correlation ledger, with the
  STA G-change and the role retirement updating the same fence (§4.7 step 4, r16, B21 decisions recorded) with the main-frame context bound only across a verified transition (§4.7 step 1, r13: transition gate, fresh loader, uniqueness; Q23 and the lag premise, B17); role axis = KEL-75/KEL-143's retirement
- **Inputs → outputs:** `(G, ctx)` and the eval ticket minted at dispatch → settle locally iff the entry is still `Pending` when CDP completes; hand off iff the admission transaction verifies the ticket's provenance and, for a value-bearing record, finds the current `G` equal to the ticket's; retire in the STA turn that advances G
- **Failure mode:** stale delivery, including a late transport send after revocation; a G check released before enqueue; a foreign, duplicate or wrong-role terminal admitted; eval in the gap runs in the new document; a delayed context of an older document paired with a newer generation; a newer same-URL document's context paired with the older
  generation; BFCache never completes
- **Observable:** AC-11, AC-12
- **Evidence:** PROBE r1–r3 (`-32000` on replacement); **no probe evidence for the replay rule** (N6 compared constants — note 268); FACT CDP out-of-order (L1333)
- **Edges · first falsifier:** ← A8 (all schemes) · AC-11 (ii) NC, AC-11 (v)–(viii) NCs (8)–(18), (20), (21); AC-12 NC

- **Atom:** A13 Eval capability (fail loud)
- **Owner / boundary:** create-time self-test
- **Inputs → outputs:** CDP calls → start / typed refusal
- **Failure mode:** silent per-call rejection; unknown-field acceptance mistaken for honoring
- **Observable:** AC-13
- **Evidence:** FACT crdtp L124–128
- **Edges · first falsifier:** · AC-13 NC

- **Atom:** A14 Eval value domain
- **Owner / boundary:** #1190 owner (decoder of the deep-serialized form; domain losses)
- **Inputs → outputs:** `deepSerializedValue` bytes ≤ bound → decoded domain
- **Failure mode:** 4096 bound; getters run and symbol/non-enumerable keys dropped (V4 not met); remote objects leaked without `releaseObjectGroup`
- **Observable:** AC-14, AC-10 (e)–(g)
- **Evidence:** FACT D4; FACT V8 L222/L257, L339–341; FACT `injected-script.cc` L640–648
- **Edges · first falsifier:** B3/Q15 · AC-14 NC

- **Atom:** A15 App response headers (S1)
- **Owner / boundary:** facade listener + `keld-wv` round trip
- **Inputs → outputs:** registered listener → modified headers on **Host-served responses** (1, 7, 8, CORS-mode); pass-through classic script/stylesheet/image carry none (recorded divergence)
- **Failure mode:** pass-through on retirement; second URL matcher; round trip for pass-through contexts
- **Observable:** AC-15
- **Evidence:** FACT D3 (source level); INFERRED from the API surface, untested: a request answered with no response cannot carry Host headers
- **Edges · first falsifier:** → A16, A19 · AC-15 NC

- **Atom:** A16 Baseline CSP
- **Owner / boundary:** `web.csp` owner for content; W3 for emission
- **Inputs → outputs:** policy → own header on every served `DOCUMENT` response; Chromium enforces it on that document's subresources
- **Failure mode:** merged header; type-keyed emission; `file:` host-sources (blocked on 156); treating CSP as containment
- **Observable:** AC-16, AC-25
- **Evidence:** FACT CSP3; PROBE E9 `h-csp` and E10 `hs` corpus: identical outcomes; PROBE E11 `cx`: cross-directory `'self'` works 12/12, and `'self'` raised no violation for out-of-root URLs (only the Host's `403` stopped them); hashes UNKNOWN
- **Edges · first falsifier:** ← A7, A22 · AC-16 NC, AC-25 NC

- **Atom:** A17 Scheme boundary
- **Owner / boundary:** #541/#460
- **Inputs → outputs:** non-`file:` URI → never raised
- **Failure mode:** `*` filter
- **Observable:** AC-19
- **Evidence:** FACT L1307
- **Edges · first falsifier:** · AC-19 NC

- **Atom:** A18 Evidence provenance
- **Owner / boundary:** spec + receipts
- **Inputs → outputs:** hashed runs → claims
- **Failure mode:** second runtime; zero-failure without at-risk; probe cells misattributed
- **Observable:** AC-21–AC-23
- **Evidence:** FACT one runtime
- **Edges · first falsifier:** · validator

- **Atom:** A19 Registration ordering
- **Owner / boundary:** `keld-core` control FIFO (**TARGET**: compat windows have no Host-navigated first document once W2 D2/D3 land) + recovery hold
- **Inputs → outputs:** facade registrations sent before `loadURL` apply to that load's first request; during recovery `file:` requests are held until the successor registers or posts `listeners-settled` (bounded; only if the predecessor had a listener)
- **Failure mode:** FIFO broken; a Host-navigated first document before `ready`
- **Observable:** AC-15 (a), (d), (d′)
- **Evidence:** FACT: today Windows refuses schema-2 (`app_session.rs:3431-3438` `KELD-CORE-034`; `HostInitialized` is macOS-only); TARGET: W2 gh1188 `231a212a` D2–D4 (L1038–1040); FACT: Electron apps register after `ready` (draw.io `electron.js` L987–994)
- **Edges · first falsifier:** → A15; blocked by B13 · AC-15 NC (FIFO order swap)

- **Atom:** A20 Session root pin (lifecycle)
- **Owner / boundary:** `keld-core` boot: the retained root `Dir` shares `READ \| WRITE`, never `DELETE`
- **Inputs → outputs:** admitted root handle → rename/delete of the root fails (32); ancestors cannot be renamed while a handle beneath is open
- **Failure mode:** root shared with `DELETE`: the parent's mutation owner swaps the root and pass-through reads OUT persistently
- **Observable:** AC-26 (i)
- **Evidence:** FACT both existing handles already lack `DELETE` (dev `app_session.rs:1495-1498`; installed cap-std `dir_options()`); PROBE E9 hybrid 0/9 vs control 4/9
- **Edges · first falsifier:** → A23 · AC-26 NC (i)

- **Atom:** A21 Root drive-letter binding (identity of the root's spelling)
- **Owner / boundary:** `keld-core` admission + `AdmittedRootUrl`
- **Inputs → outputs:** requested root path + handle final path → root URL spelled from the final path; fail-early refusal when the requested letter is session-defined (`QueryDosDeviceW` names a `\??\` target)
- **Failure mode:** a literal `subst` letter spelled into the URL: a rebind redirects pass-through reads
- **Observable:** AC-27
- **Evidence:** PROBE E9: literal `K:` 5/12 (the pass-through cells); final-path spelling 0/12 (spare-letter rebind; `K:` URLs not tested); real-letter shadowing UNKNOWN; AppContainer/LPAC `DefineDosDeviceW` → 5; the `\??\` heuristic misses a `DDD_RAW_TARGET_PATH` definition (UX only; R7 still refuses)
- **Edges · first falsifier:** → A23; Strict equivalence #1187 (Q20) · AC-27 NCs

- **Atom:** A22 Keld-owned browser arguments (invariant)
- **Owner / boundary:** `keld-wv` environment creation (KEL-66 owner) + every Keld launcher of `keld-host` (today only `keld-cli dev`, `dev.rs:363`)
- **Inputs → outputs:** options → **empty** `AdditionalBrowserArguments`; the launcher enumerates with `std::env::vars_os()` and removes every variable whose name matches the ASCII prefix `WEBVIEW2_` case-insensitively from the child's environment (`Command::env_remove`, safe); before each environment creation `keld-wv` enumerates the same way and
  refuses with a typed `KELD-*` error naming every match, whatever its suffix or value (safe); a refused rule-(3) policy → typed refusal
- **Failure mode:** `--allow-file-access-from-files` from any source: workers run and read out-of-root files with **no** WRR event; `self.origin` becomes `"file://"`; in-root frames' DOM readable; a case-sensitive or fixed-name check misses `webview2_…` or an unknown suffix
- **Observable:** AC-28, §1 origin observable
- **Evidence:** PROBE E10 switch matrix; PROBE E11: the variable merges with the options and wins on conflict, options `""` does not override it, removing it before creation closes it (`env-af-clearenv`, in-process), refusing closes it (`env-af-refuseenv`); a launcher-side removal is INFERRED equivalent (the variable is absent at creation either
  way); E13 (Q21): `WEBVIEW2_USER_DATA_FOLDER` silently replaces the options' folder, `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` runs a copied runtime (and a missing folder fails `0x80070002` with no fallback); policies UNTESTED on device (B16)
- **Edges · first falsifier:** → A16 (origin under which CSP was measured), §1 · AC-28 NCs

- **Atom:** A23 Pass-through verify-and-hold (OS containment of the object Chromium opens)
- **Owner / boundary:** `keld-wv` handler + the C3 opener; the verification handle is the hold
- **Inputs → outputs:** classic script/stylesheet/image/font/media/other URI with an `Exact` root spelling → verified `(root, components)`; the leaf stays open share `READ` and every directory component stays open without `DELETE`; no response → Chromium opens the pinned object → release **only** at document retirement or webview close (no response
  handler; at the 256-hold bound the request is Host-served; `keld dev` Host-serves every request)
- **Failure mode:** parser differential; a mutation between verification and Chromium's open; a hold that is never released; more than 256 holds outstanding
- **Observable:** AC-3, AC-20, AC-26 (ii)(iii), AC-27, AC-29
- **Evidence:** PROBE E11 `pt` and `sr`; PROBE E12: gap cell verified 288/288 (swaps fail 32, rename-over 5) vs no-hold NC 144/144 attacked; no hold leaked in any release cell; cancelled loads (`src` cleared, `window.stop()`, iframe removed or navigated) get no `WebResourceResponseReceived`; a request in flight when the handler is added never gets
  one; the handler, not the hold, costs on module loads (+11.1 ms vs +0.3 ms); PROBE E13: the dynamic handler costs +6–8 % per Vite document; PROBE E14 (`hsoz`): gap 144/144 ×2 vs NC attacked, retirement releases all, bound cell 256 held / 64 served / 320 decoded, rewrite blocked while held and allowed after
- **Edges · first falsifier:** ← A4, A5, A20, A21, A24 · AC-3 NCs, AC-26 NCs

- **Atom:** A24 Case identity of the root (two locks)
- **Owner / boundary:** lock 1: `keld-core` admission over `keld-update`'s flag read; lock 2: the `keld-guard` parser and the `keld-wv` classifier
- **Inputs → outputs:** root and ancestor handles → admit or refuse; request URL → `RootSpelling` → pass-through only if `Exact`
- **Failure mode:** a case-sensitive ancestor lets R7's ignore-case class name a sibling, and Chromium reopens the raw spelling
- **Observable:** AC-30, AC-5
- **Evidence:** FACT per-directory flag and inheritance, as Microsoft's text only (Learn `wsl/case-sensitivity`, git `7b28cc1e`); FACT `FILE_CASE_SENSITIVE_INFORMATION`; PROBE E16 (not elevated, n = 1): the read is callable on NTFS paths and returns 0 on unflagged ones; UNKNOWN until AC-30's elevated fixture: a read of 1, inheritance, a
  case-colliding sibling, a flag change on a pinned root, and Chromium's behaviour on the sibling (AC-30 NC 2)
- **Edges · first falsifier:** independent: neither lock reads the other's state · AC-30 NCs (1), (2)

- **Atom:** A25 Host-served memory
- **Owner / boundary:** `keld-wv` STA reservation ledger
- **Inputs → outputs:** verified `size` → reserve or refuse before any buffer exists; release on the STA after `Complete` or the error path
- **Failure mode:** whole-file buffers without an aggregate bound; a leaked deferral or reservation
- **Observable:** AC-31
- **Evidence:** FACT demand E8, E11, E13; constants provisional (§4.5); UNKNOWN stream lifetime after `Complete` (Q29)
- **Edges · first falsifier:** ← A7, A23, A24 · AC-31 NCs


### 4.2 Decisions taken as input (kept; evidence re-checked)

Original table columns: Decision · Statement · Evidence this spec re-checked
- **Decision:** L1
- **Statement:** Load with `Navigate(file:///<admitted root>/<entry>)`; `NavigateToString` retired for application documents. Closes W1 B6 jointly with #1192/KEL-102.
- **Evidence this spec re-checked:** W1 #1307 AC-18 (3/3).

- **Decision:** C2 (r8, owner decision relayed 2026-10-30, to be recorded on #1185 with B1)
- **Statement:** **hso.** Every `file://` request raises WRR (filter registered before the first `Navigate`; `file:*`, never `*`; all source kinds across the environment) and is verified by the one parser and the one no-follow walk beneath the session-pinned root; contexts 1 (documents) and 7/8 (`fetch`/XHR) and every CORS-mode request (`Origin`
  present) are Host-served from the verified handle with Host headers (baseline CSP on documents); every other request is passed through while the verification handle is held; refusals are `403`/`404` empty. No virtual host, no custom scheme; browser arguments are Keld-owned (none).
- **Evidence this spec re-checked:** E8: serving every byte +34–36 % (rejected); E9: pass-through 0 parser differentials; E10: r6's switch is a containment escape; E11: r7's `hs` breaks every CORS-mode load and its pass-through raced (24/24), a hold closes the race (24/24), Host-serving modules is faster than Chromium's own loader with the switch
  (−40.9 ms [−51.3, −35.8]) (§4.9, §9).

- **Decision:** C4
- **Statement:** In-root hardlinks served; `nlink > 1` selects per-file DACL read-back and write-denial per role token; Legacy forfeits root integrity (printed).
- **Evidence this spec re-checked:** 6491936458 + 6492237806.

- **Decision:** E1/E5
- **Statement:** CDP `Runtime.evaluate` with `awaitPromise`, `allowUnsafeEvalBlockedByCSP:false`, **mandatory** context binding, generation authority as the one `Pending → Retired \| Settled` machine (captured at dispatch; retired in the turn G changes; settled locally only while `Pending`; handed off only by the Host primary writer's one
  synchronized admission of the eval ticket, §4.7 step 4, r16); create-time self-test fails closed.
- **Evidence this spec re-checked:** D2; probe r1–r3 (settle, `-32000`), n4; V8 L400–402. The replay rule has **no** probe evidence (N6 was not a control, note 268) and is proven only by AC-11 (ii).

- **Decision:** S1
- **Statement:** Per-**Host-served-response** round trip to Bun only when an `onHeadersReceived` listener exists (r8: documents, `fetch`/XHR and CORS-mode loads; pass-through classic script/stylesheet/image carry no app headers — divergence, §4.5); fail closed; `Complete` on the UI thread; separate Keld baseline CSP. **Matcher ownership fixed
  (r2):** the Electron `filter.urls` match-pattern matcher lives once, in the facade (§4.5).
- **Evidence this spec re-checked:** D3.

- **Decision:** Owners
- **Statement:** One generation owner (#1192), one codec owner (#1190), two name owners (§2).
- **Evidence this spec re-checked:** §2.


One input decision was contradicted by measurement: C2 as written in r1–r5 (the Host serves
every byte) costs +34–36 % `navToReady` (E8) against a 5 % budget; the owner replaced it with
a hybrid (r6), r7 replaced r6's document-only hybrid with `hs` after E10 showed that the
browser switch r6 needed is a containment escape, and r8 replaced `hs` with `hso` + hold after
E11 showed that `hs` broke CORS-mode loads and that its pass-through raced. r1's own derived decisions that
the review falsified are replaced in §4.3 (opener), §4.5 (filter, headers), §4.6
(`will-navigate`, `did-fail-load`) and §4.7 (context binding) with the evidence beside each.
