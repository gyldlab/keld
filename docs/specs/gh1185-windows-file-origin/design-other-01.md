# GH-1185: Scheme, alternatives, types and resource bounds (1/1)

Part of: [index](index.md)
Owns: Original lines 2020–2185; Scheme, alternatives, types and resource bounds

## 4. Design: Scheme, alternatives, types and resource bounds (1/1)

### 4.8 Scheme boundary

W3 contains `file:` only and its filter never raises `WebResourceRequested` for any other
scheme (AC-19). Whether a `file:` page may navigate to or fetch `https:`, `data:`, `blob:` or
`about:` destinations is the navigation-policy owner's rule (#541 manifest keys, #460/
KEL-79, W1 §4.6 `web.navigation.allow` through `path_in_scope`). A remote document that
commits is not Host-served and receives no eligibility from W3; it is still evaluable
(§4.7) and its `did-navigate` status comes from `HttpStatusCode` at `NavigationCompleted`.

### 4.9 Rejected alternatives

Original table columns: Alternative · Why rejected
- **Alternative:** Virtual host / custom scheme
- **Why rejected:** Forbidden by #1185; Chromium opens the files; changes the origin.

- **Alternative:** Veto-only for **documents** (Chromium loads allowed document bytes)
- **Why rejected:** A pass-through document cannot carry the baseline CSP or S1 headers (no response object; INFERRED from the API surface) and would sit in the race window. For script/stylesheet/image veto-then-load is the adopted design: E9/E10 measured 0 parser differentials, and the residuals are stated in §4.5.

- **Alternative:** Host serves every `file:` byte (r1–r5 C2)
- **Why rejected:** E8: every serving arm regresses `navToReady` ~+34–36 % vs Chromium's loader, CIs within [+28, +42] %, cold and warm (cold medians e 452.1 ms, b 612.9 ms); the per-MB cost is arm-independent (~6.1–6.5 ms/MB for a/b/c/d alike) and arm p (WRR + walk-open without a response: +0.34 % [−4.5, +5.2]) rules out dispatch and the Host open
  — its location in WebView2's response-body path is INFERRED. Over the 5 % budget without a waiver.

- **Alternative:** Verify-then-pass-through for every context, documents included
- **Why rejected:** Cheapest (+0.49 % [−2.4, +4.3]; later pairs +2.67 % [−0.04, +4.75] and +2.77 % [+0.94, +3.68]) but documents would lose the baseline CSP and S1 headers, and `fetch`/XHR fail without the switch (E10).

- **Alternative:** `vh` hold chain (a **separate** share-READ handle chain until `WebResourceResponseReceived`)
- **Why rejected:** Superseded by the adopted hold (A23), which keeps the verification handle itself: E11's separate chain closed the injected race 24/24 but left a verify → hold gap. `vh` cost +3.2 % [−0.3, +6.6] was measured on `v`, not on `hso`.

- **Alternative:** Root handle sharing `DELETE` (E9's probe control)
- **Why rejected:** Persistent whole-root swap for pass-through subresources (E9 control: 4/9, exactly script, `fetch`, XHR, image).

- **Alternative:** Root URL spelled with a requested `subst` letter
- **Why rejected:** E9: 5 of 12 cells (the pass-through ones) read the rebound target.

- **Alternative:** Per-request `QueryDosDeviceW` check
- **Why rejected:** Scored in §4.5 (6.5 vs 9.25): racy, unmeasured per-request cost, every request refused after a rebind; required only if Q20 says Strict can redefine a device.

- **Alternative:** Classify by `RequestedSourceKind`
- **Why rejected:** `DOCUMENT` for every request (E9); serves everything (E8 cost).

- **Alternative:** Serve `.lnk` raw / let Chromium follow it (L0)
- **Why rejected:** Scored in §4.5 (7.0 vs 8.2): two behaviours for one name and a browser-side shell-link parse.

- **Alternative:** Rely on empty options only (r7)
- **Why rejected:** E11: `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` merges, wins on conflict and is not overridden by options `""` — an inherited variable silently removes containment. Rejected.

- **Alternative:** `*` WRR filter (r1)
- **Why rejected:** Every remote request blocks behind the UI thread; environment-wide worker events; perf gate blind to it (review P1-4).

- **Alternative:** New `NtCreateFile` read-open in `keld-update` (r1 option a)
- **Why rejected:** A second relative opener beside cap-std's; new `unsafe` where a reviewed safe one exists (review P1-8).

- **Alternative:** Link-count refusal / file-ID allowlist / content hashing
- **Why rejected:** Owner decision 6491936458.

- **Alternative:** `ExecuteScript` / `ExecuteScriptWithResult`
- **Why rejected:** Runs in the new document; no promise settle (probe N4).

- **Alternative:** Preload-bridge eval
- **Why rejected:** Needs `eval` for statement completion values; CSP-blocked; forgeable; W1-dependent (D2).

- **Alternative:** Cancel-and-replay `will-navigate` (r1)
- **Why rejected:** Revokes the live document before the allowlist; replays history/POST; loops on canonicalization mismatch (review P1-1/P1-2).

- **Alternative:** (A′) with every in-root `file:` target on-allowlist (r2)
- **Why rejected:** An entry-only allowlist could not stop in-root page navigations (attacker-chosen entry query; vendored in-root HTML); Electron checklist #13 lost for in-root targets (review r2 P1-1).

- **Alternative:** Eval transport (ii) `callFunctionOn` + encoder (r2)
- **Why rejected:** Unconditional codegen scope across the encoder's page-patchable intrinsic calls and drained microtasks (V8 L151, L158, L188; review r2 P1-3).

- **Alternative:** Host-side transcoding of deep-serialized values ((iii)/(iv))
- **Why rejected:** Puts page-controlled nested structure through a Rust parser on the Host — the surface #1190 V7 keeps off the Host.

- **Alternative:** Three redundant eval guards (r2)
- **Why rejected:** Masked every single-fault control; duplicated lifecycle policy; unbounded retired ledger (review r2 P1-4).

- **Alternative:** Hybrid with replay for conditional listeners (reviewer D)
- **Why rejected:** Still re-issues navigations; needs a #1192 page-attributed-attempt amendment; (A′) reaches the same fidelity statically.

- **Alternative:** `DocumentReplacing` dispatch gate on pending navigations (r1)
- **Why rejected:** Refused evaluations Electron performs in the still-current document; `Live`-only gating refused remote/non-entry documents (review P1-6).

- **Alternative:** Static CSP extraction / meta CSP only
- **Why rejected:** Falsified by runtime policy; meta limitations (D3).

- **Alternative:** `url` crate for parsing
- **Why rejected:** Present in `Cargo.lock` (2.5.8, via tao/wry) but not a workspace dependency of `keld-guard`; its job is canonicalisation (resolves `..`), ours is refusal; its `file:` origin is opaque-per-call. Dependency gate otherwise.

- **Alternative:** Host-side Electron match-pattern matcher for `onHeadersReceived`
- **Why rejected:** A second matcher; the facade owns it once (§4.5).

- **Alternative:** Case identity by admission alone, or by per-request alone
- **Why rejected:** Admission alone trusts one boot-time read for every later reopen; per-request alone would admit a tree that holds siblings differing by case. Two locks flip independently (AC-30).

- **Alternative:** Refuse every case-variant URL (`OutsideRoot`)
- **Why rejected:** Breaks R7's Windows semantics and W1's spelling rule (mixed-case `Source`, #1307 AC-3); Host-serving keeps those and adds no reopen.

- **Alternative:** Queue or stream at the memory limit
- **Why rejected:** An unbounded queue moves the exhaustion elsewhere; streaming is arm (d), rejected (§4.5).


**Serving alternatives after E11, scored 0–10 (confidence):**

Original table columns: Option · Containment · Electron fidelity · Header coverage · Cost · Simplicity / owners · Mean
- **Option:** r6 `h` + switch
- **Containment:** 1 (0.9): workers read out-of-root files with zero WRR events (E10/E11)
- **Electron fidelity:** 7 (0.6): `file:` workers and modules work as in Electron; `self.origin` becomes `"file://"`
- **Header coverage:** 5 (0.8): documents only
- **Cost:** 9 (0.7): +2.52 % [+0.52, +4.37] (E10)
- **Simplicity / owners:** 3 (0.9): breaks KEL-66
- **Mean:** 5.0

- **Option:** r7 `hs`
- **Containment:** 6 (0.8): pass-through raced (E11: replacement/OUT 24/24)
- **Electron fidelity:** 3 (0.8): every module script, `import()`, `modulepreload` and `crossorigin` load fails (E11) — default Vite/electron-vite output does not run; `file:` workers unusable; in-root frame and `<object>` DOM unreadable (E10)
- **Header coverage:** 7 (0.8): documents and `fetch`/XHR
- **Cost:** 9 (0.7): +3.54 % [+1.16, +4.68]; modules cost nothing because they never load
- **Simplicity / owners:** 9 (0.9)
- **Mean:** 6.8

- **Option:** serve every script (`hsm` = `hs` + context 6)
- **Containment:** 8 (0.7): scripts immune; stylesheet/image still raced
- **Electron fidelity:** 6 (0.7): modules work; `crossorigin` images/stylesheets/font preloads still fail
- **Header coverage:** 7 (0.8)
- **Cost:** 3 (0.6): module workload 158.5 ms (−40.9 ms vs `eaf`), but on the classic draw.io bundle chain serving ~24 MB of scripts brings back E8's ~+34–36 % (INFERRED from E8)
- **Simplicity / owners:** 8 (0.8): context-only rule
- **Mean:** 6.4

- **Option:** `hso` + verification-handle hold, dynamic handler (r9)
- **Containment:** 9 (0.7)
- **Electron fidelity:** 6 (0.7)
- **Header coverage:** 8 (0.8)
- **Cost:** 4 (0.7): E13 Vite +6–8 % per document vs `hso` (AC-20 c FAIL), cost in the handler's registration
- **Simplicity / owners:** 6 (0.8): `Origin` classifier, hold table, handler registered per document
- **Mean:** 6.6 (superseded)

- **Option:** **`hso` + hold released at retirement/close, bound 256, `keld dev` = `hsa` (r10, `hsoz`)**
- **Containment:** 9 (0.7): Host-served loads immune; pass-through pinned to the verified object for the document's lifetime (E14 gap 144/144 ×2 vs NC attacked); residual: real-letter shadowing
- **Electron fidelity:** 7 (0.7): every CORS-mode cell loads (E11); `file:` workers unusable; `.lnk` refused; `keld dev` never pins (Host serves everything)
- **Header coverage:** 8 (0.8): documents, `fetch`/XHR, CORS-mode loads; classic script/stylesheet/image none (dev: all)
- **Cost:** 6 (0.5): the hold adds no measurable cost (E14 `hsoz` − `hso` inside the A/A floor), but AC-20 (a)–(c) failed in E14's replication with the session's baselines 9–11 % above E12's; the T2 gate decides
- **Simplicity / owners:** 8 (0.8): `Origin` classifier and a hold table released at retirement; no response handler
- **Mean:** **7.6**


`hso` + hold with the handler **always** registered (`hsoh`, E12) is rejected: module workload
+5.72 % [+1.77, +9.53] vs `hsm`, over the gate.

**Decision (r10, proposed; r8/r9's `hso` + hold kept, its dynamic handler replaced after E13/E14): `hso` + hold released only at retirement/close, bound 256, `keld dev` Host-serves everything (`hsoz`/`hsa`).** E8's per-MB
cost for large classic scripts does not apply: classic scripts stay on pass-through under `hso`.

**Browser-argument ownership, scored 0–10 (confidence)** (empty options alone — r7 — is rejected
in the table above):

| Option | Containment | Availability | Gate cost | Simplicity | Mean |
| --- | --- | --- | --- | --- | --- |
| (s) r8: in-process `remove_var` scrub at `keld-host` start + assertion | 9 (0.8): E11 `env-af-clearenv` | 9 (0.7): launches from any environment keep working | 4 (0.9): new production `unsafe` (`remove_var` is `unsafe` in edition 2024) with an issue-scoped sanction | 7 (0.8) | 7.25 |
| **(r) r9: `keld-wv` refuses while any `WEBVIEW2_*` is present + `Command::env_remove` in every Keld launcher** | 9 (0.8): E11 `env-af-refuseenv`; launcher removal INFERRED equivalent to `clearenv` | 7 (0.7): `keld dev` unaffected; an installed launch from an environment carrying such a variable is refused typed | 10 (0.9): no `unsafe` | 8 (0.8) | **8.5** |

Decision (owner decision relayed 2026-10-30, to be recorded on #1185 with B1): **(r)**.

**Loader-policy check (rule (3)), scored 0–10 (confidence)** (proposed r10):

Original table columns: Option · Containment · Availability · Gate cost · Simplicity · Mean
- **Option:** (p1) value-name enumeration against the resolved AUMID, file name and `*` in `keld-wv`, HKLM runtime keys honoured when the runtime folder is not user-writable
- **Containment:** 5 (0.7): checks the folder only, against the launching user — misses per-file grants to other users, broad groups or AppContainer SIDs (0monish 4425565098)
- **Availability:** 8 (0.7): enterprise fixed-runtime deployments keep working
- **Gate cost:** 6 (0.8): new production `unsafe` registry and AUMID calls; two features on the existing `windows` dependency, no new crate (the workspace `windows-sys` enables `Win32_System_Registry` but not `Win32_Storage_Packaging_Appx`)
- **Simplicity:** 6 (0.8): an ACL reader aimed at the wrong principal
- **Mean:** 6.25

- **Option:** (p2) the same rule through the `windows-registry` crate
- **Containment:** 5 (0.7): as (p1)
- **Availability:** 8 (0.7)
- **Gate cost:** 6 (0.6): dependency-addition gate; its transitive versions against the lockfile unverified
- **Simplicity:** 6 (0.8): as (p1)
- **Mean:** 6.25

- **Option:** (p3) `reg.exe query` child at boot
- **Containment:** 6 (0.7): resolved through `PATH`, parses localized text
- **Availability:** 8 (0.7)
- **Gate cost:** 9 (0.8): no `unsafe`
- **Simplicity:** 4 (0.8): a process spawn per launch, unmeasured
- **Mean:** 6.75

- **Option:** (p4) (p1)'s enumeration, every listed key refused under both roots (r13's first draft)
- **Containment:** 7 (0.6): refuses policy-selected runtimes but leaves a default runtime with a broad write ACE unchecked
- **Availability:** 5 (0.7): every HKLM-pinned runtime refused
- **Gate cost:** 6 (0.8)
- **Simplicity:** 9 (0.8)
- **Mean:** 6.75

- **Option:** (p5) r13d: (p1)'s enumeration; runtime selection refused under HKCU and honoured under HKLM with no check; every selected runtime a same-user residual
- **Containment:** 5 (0.7): misses a machine-wide runtime writable by another ordinary user or `Users` (KEL-254 L135's machine-root promise)
- **Availability:** 8 (0.7)
- **Gate cost:** 6 (0.8)
- **Simplicity:** 8 (0.8)
- **Mean:** 6.75

- **Option:** **(p6) r13e: (p1)'s enumeration; `AdditionalBrowserArguments` and `UserDataFolder` refused under both roots; runtime selection refused under HKCU; every selected runtime (default or HKLM) admitted only under the allowed-writer rule**
- **Containment:** 9 (0.6): closes other users, broad groups and AppContainer/LPAC writers for every runtime; same-user residual kept ((q0)); loader-folder binding UNKNOWN (Q28)
- **Availability:** 8 (0.6): stock runtimes INFERRED to pass (B16 (ii) cell 4)
- **Gate cost:** 6 (0.7): reuses `keld-guard`'s ACL reader and `windows-permissions`; a new public `keld-guard` entrypoint; launch cost unmeasured (T2)
- **Simplicity:** 6 (0.7): a tree walk at every launch
- **Mean:** **7.25**


r13e: (p6) is chosen — the third option after r12's folder-only check (wrong principal, and it
did not hold per file), r13's refuse-all draft (availability lost, default runtime unchecked) and
r13d's honour-all (a machine-wide runtime writable by another ordinary user). Between the two
enumeration mechanisms, (p1)'s is kept over (p2)'s under the root rule that dependencies are
std-first and minimal. Rejected outright: checking after launch (reading the
browser process's command line needs `NtQueryInformationProcess` or WMI, and the browser has
already started with the argument), and ignoring policies (an HKCU value injects the switch
with no Keld code involved, E13 S1/S3).

### 4.10 Types & channels, capabilities, wire, platform, seam, migration

- **Rust (sketches above):** `keld_guard::{AdmittedRootUrl, RootRelativeComponents, ParsedFileUrl, RootSpelling, FileUrlRefusal,
  file_url_root_relative}`; `keld_update::{open_regular_beneath, OpenedRegularFile, DirChain,
  OpenRefusal, Share, DirCase, directory_case}`, `ActivePackageSelection::tree`; `keld_wv::{AppResourceSource, OpenIntent,
  OpenedResource, ResourceChain, ResourceRefusal, WebviewSpec.app_resources, EvalOutcome, NavigationSignal}`;
  `WebEngine::eval(&mut self, id, script: &str, on_settled: EvalCallback) -> Result<(), WvError>`;
  `AppWindowEvent::{Navigation { view, signal, generation }, EvalSettled { correlation, outcome, ticket },
  HeadersRequested { view, correlation, url, headers } }` (**`AppWindowEvent` drops `Copy`**; `ticket` is
  §4.7 step 4's Host-minted immutable eval ticket, r16);
  `AppWindowCommand::{Eval { view, script, correlation, role }, HeadersReply { correlation, headers },
  RegisterListener { view, kind }, HostLoad { view, url, attempt } }` (`HostLoad` carries the §4.5 seam
  to the STA).
- **TypeScript (`@keld/electron`; `webContents` owners #539/#459):** `WebContentsEventMap` gains the §4.6 events;
  `WebContents.executeJavaScript(code: string, userGesture?: boolean): Promise<unknown>`
  (resolved type = the codec owner's decoded domain; never `any`); `session.webRequest.
  onHeadersReceived(filter, listener)` with the match-pattern matcher in the facade.
- **Capabilities / manifest:** W3 adds no capability and edits no manifest schema (#541's, §5),
  but it depends on one key #541 has not approved (r18r). `web.csp` appears in architecture 03 §2's example
  (`03-security.md:99-100` at `457a9c3b`), with no reader on Windows; `web.navigation.allow` is
  **not** an existing key (r18): #541 states "no new web.navigate grammar is authorized" (`gh541` L124 at
  `d7d6c62f`), its `file:` forms are B12, and its proposed reader is T4's per-view value. `keld
  migrate` would write it (§4.6 rule 5), but GH-497's output map has no row for it and "A missing
  implementation means **BLOCKED**, not permission to make up a key" (`gh497` L48, rows L52–63 at
  `2044f22e`), so the writer is BLOCKED (§10 B22 (c)).
- **Wire:** no KIPC framing change. New control-plane kinds on the #539/#540 channel:
  eval request/settle with the eval record kind the wire owner records before T3 (value-bearing
  or framework terminal, §4.7 step 4, B21), headers round trip (own bounded record or FIFO, B11), navigation
  signals, listener registration, the facade's `listeners-settled` record (posted after its
  `whenReady` callbacks drained; recovery hold trigger), the Host's per-generation
  `context-bound` and `context-refused` events carrying `(G, s)` (§4.7 step 1 phases), and the Windows `HostLoad` (`loadURL`/`reload`) command. Wire gate.
- **Platform:** Windows only; macOS/Linux implement the `eval` signature with native
  completion handlers and no W3 generation semantics (§10 Q4).
- **Runtime seam:** `create` registers, inside the `GuardInstalled` mint and before
  that webview's first `Navigate` (in W2's factored controller build; `navigate_initial` for
  schema-1, the first `loadURL` for compat windows): `file:*` filter + handler, `NavigationStarting` policy/attribution,
  `ContentLoading`, `DOMContentLoaded`, `SourceChanged`, `HistoryChanged`,
  `NavigationCompleted`, `Runtime.enable` + context tracking, the self-test (no
  `WebResourceResponseReceived` handler: E12/E13 attribute +7–11 ms per module-heavy load to
  its registration). Handlers live for the WebView lifetime on the STA; renderer crash ≠ Host
  crash; the admitted root `Dir` (shared without `DELETE`, A20) lives for the session and is
  dropped after the webview; the environment carries **no** browser argument and is created
  only when `vars_os()` finds no variable whose name starts with `WEBVIEW2_` in any letter case
  and no refused loader policy applies (A22);
  pass-through holds are released only at document retirement or webview close, at most 256
  per webview, and none exist under `keld dev` (A23);
  config captured once at boot; listener registrations applied in control-channel order.
- **Migration unit:** `app_session.rs` boot and coordinator, `webview2/mod.rs`, `engine.rs`,
  `keld-update` opener + accessor, `keld-guard` parser, `@keld/electron` facade, `keld migrate`
  allowlist derivation, conformance entries. No temporary adapter; `open_relative_file_windows`
  removed in the PR that lands its replacement. Compatibility fallback: not required.

### 4.11 Resource bounds (r17; one table, every queue, counter and registry)

| Resource | Owner | Bound | Outcome at the bound |
| --- | --- | --- | --- |
| Host-served reserved bytes | STA ledger (§4.5) | `MAX_HOST_SERVED_RESERVED_BYTES` (128 MiB) | `503`, empty |
| One Host-served file | same | `MAX_HOST_SERVED_FILE_BYTES` (64 MiB) | `413`, empty; step 1's hold applies first |
| WRR deferrals in flight, read FIFO and its open file handles, S1 round trips, recovery holds | same | `MAX_HOST_SERVED_IN_FLIGHT` (1,024) | `503`, empty |
| Read worker threads | same | `HOST_SERVE_READ_WORKERS` (1), started once | jobs wait in the FIFO above; no per-read deadline (residual 6) |
| Completion posts to the STA | STA ledger, over tao `EventLoopProxy` (an unbounded type) | ≤ one per in-flight entry | bounded by the in-flight cap |
| Pass-through holds | STA hold table | 256 per webview; ≤ 50 handles per hold (R9's 100 bytes allow ≤ 50 components: one leaf, ≤ 49 directories), so ≤ 12,800 per webview | Host-served |
| Directory chain per request | `DirChain` | ≤ 49 handles | R9 refuses longer paths |
| `PendingTopLevel` records | STA | `MAX_PENDING_TOP_LEVEL` = 8 page-initiated records per webview (provisional; the fixtures hold ≤ 2, INFERRED, T2 census), plus the one Host attempt below | a page-initiated navigation is cancelled at +0, coalesced diagnostic |
| Host attempts awaiting attribution | STA | `MAX_PENDING_HOST_ATTEMPTS` = 1 per webview, `HOST_ATTEMPT_START_BOUND` | typed refusal at +0; typed failure at the deadline |
| Pending evals, ledger, drain waiters, outstanding CDP eval and release calls | STA + `PrimaryRouterHandle` | `MAX_PENDING_EVALS` per window (16, provisional: B11); `Retired` and `Settled` entries count | typed refusal; one G-change sends one coalesced CONTROL terminal (B11) |
| Credits, writer FIFO | #540 | #540's retention table | §4.7 step 4 `Full`/`Disconnected` |
| CDP slot candidates | STA | latest loader; first default context plus "more than one" | `TerminalAmbiguous` |
| `context-bound`, `context-refused` | STA | latest `(G, s)` per window, coalesced (the facade keeps only the highest) | older event dropped |
| Navigation signals to Bun | keld-wv, #540 lane | per-window FIFO of 64 (B11, accepted) | `did-navigate-in-page` coalesces to the latest URL and the signals of a navigation the Host cancelled at +0 coalesce to a counted drop, so a page's loop never reaches #540's exhaust rule (close admission, retire); signals of a commit stay lossless, paced by commits (INFERRED) |
| Listener registry | Host | one presence bit per `(view, kind)` | idempotent; the facade's listener list is the app's own heap |
| Facade eval waiters | Bun facade | one per application call; bounded wait after `NoDocumentContext`; the `did-stop-loading` wait has no timer, as in Electron | application-authored, no page path |
| Capacity diagnostics | keld-wv | one record per cause with a counter | coalesced |
| Allowed-writer walk | keld-guard (§4.5) | a runtime tree's objects; T2 records the count and sets the bound | typed refusal; cost fallback per B20 |
| `G`, phase `s`, fence sequence | #1192, STA, writer | checked `u32` (→ `Exhausted`); `u64` counters | `Exhausted`; `u64` does not wrap in practice |
| CDP reply bytes | WebView2 | **none the Host can set** (Q30) | B3's byte bound applies after receipt |
