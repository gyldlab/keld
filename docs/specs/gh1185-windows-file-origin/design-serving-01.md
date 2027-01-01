# GH-1185: Request serving and header policy (1/2)

Part of: [index](index.md)
Owns: Original lines 941–1346; Request serving and header policy

## 4. Design: Request serving and header policy (1/2)

### 4.5 Serving contract (hso), filter scope, threading, and app-declared headers

**Filter scope (A2, A17).** Per webview, **in the one controller build body** (W2's factored
controller build, gh1188 `231a212a` D4 and its reuse row, L1040 and L1018) **before that webview's first `Navigate`** — `navigate_initial` for a
schema-1 boot, the first `loadURL` for a compat window; the same anchor holds for the WRR
handler, `NavigationStarting`, the context tracking and the self-test:
`AddWebResourceRequestedFilterWithRequestSourceKinds(L"file:*", CONTEXT_ALL, DOCUMENT)`.
The filter is matched against the normalized URI with the scheme lowercased (L1307), so
`FILE:`, UNC and host spellings all match; `https:`, `data:` and `blob:` never raise the
event and never touch the UI thread. **All source kinds are covered**: the worker kinds
(`SHARED_WORKER | SERVICE_WORKER`) for `file:*` are registered **once per environment** on the
first live webview (L63: those requests are raised for every CoreWebView2 with a matching
filter, so one registration avoids duplicate handling) and re-registered on the next live
webview when that one closes (AC-23 cell). The "registered" mark is set only after the call
succeeds, and a failure is a typed refusal of that webview (its creation, or a typed close of a
live one), never a silent loss of worker coverage. E11: a `data:` SharedWorker's `importScripts` raised
WRR only with the worker kinds registered. Never `*`.

**Serving (hso; A7, A23; owner decision relayed 2026-10-30, to be recorded on #1185 with B1).** Every `file:` request is
verified on the STA by the one parser (§4.4) and the one no-follow walk (§4.3) beneath the
pinned root (A20). Then:

- **Host-served** from the verified handle with Host headers (threading below; baseline CSP on
  documents only): `ResourceContext` 1 (top-level, frame, `<object>`, `<embed>` documents;
  WRR carries no frame id; §4.4 credits a top-level navigation only on navigation-specific proof), 7/8 (XHR
  and `fetch`; 156 reports `fetch` as 7), and **every request whose WRR headers carry
  `Origin`** (CORS mode: on 156 the value is `null`; no `Sec-Fetch-*` header is visible at WRR).
  E11 (`cm`, 2 runs each): passed through, every CORS-mode load fails — module scripts in the
  same and another directory, static `import`, `import()`, `modulepreload`, `<script
  crossorigin>`, `<img crossorigin>`, `<link rel=stylesheet crossorigin>`, `preload as=font
  crossorigin`; Host-served, all of them load and execute, without
  `Access-Control-Allow-Origin`. `@font-face` (inline, external, `FontFace` API) and plain
  script/image requests carry no `Origin` and load on pass-through. **A `CaseVariant` root
  spelling is Host-served in every context** (lock 2, §4.4).
- **Verified and held** (pass-through): every other request with an `Exact` root spelling
  (classic script 6, stylesheet 2, image 3, font, media, other 16). The verification walk's leaf open is `Share::Pinned`
  (`READ` only) and every directory component's handle comes from cap-std without `DELETE`;
  the Host **keeps exactly those handles** as the hold, sets no response, and Chromium's loader
  (`GENERIC_READ`, share `READ | WRITE`, compatible with the hold — E9 share-mode table) opens
  the pinned object. **Release** (r10, `hsoz`; proposed, replacing r9's dynamic handler after
E13/E14), on the STA:
  1. **Document retirement or webview close releases every hold of that document** (retirement is
     the main-frame commit that replaces it, §4.3 — never #1192's issue-time +1, r13), and nothing
     else does: no `WebResourceResponseReceived` handler is registered for holds. Reason: E13
     (follow-up 6) measured r9's dynamic handler (`hsodr`) on a real Vite 8.3.5 application at
     +7.27 / +6.17 / +8.49 % per document vs `hso` (pooled upper bounds 11.71 / 9.02 /
     12.49 %, AC-20 c FAIL), attributed to the handler's registration (post-hoc block a1: `hsor` − `hso` +7.2 ms on
     doc0, +1.5 ms [−1.05, +4.65] on doc1, +5.8 ms on doc2),
     not the hold; `hsodr` also stayed registered after the first hold ("sticky"), so it never
     paid less than an always-registered handler. Without the handler (`hsoz`, E14) the hold's
     cost is small and sign-unstable across sessions: `hsoz` − `hso` +3.4 ms [−4.3, +13.8] on
     draw.io against an A/A floor (`hso2` − `hso`) of +6.4 ms [−4.3, +12.4]; on Vite doc0 +1.8 ms
     [+0.3, +7.0] (follow-up 8, no A/A arm) and doc2 −4.6 ms [−6.4, −0.5] (follow-up 7); the
     module workload holds nothing, so it says nothing about the hold.
  2. A per-webview bound `MAX_PASS_THROUGH_HOLDS` = 256: a request arriving at the bound is
     **Host-served** from the verified handle, under the memory budget below, instead of passed
     through. E14: a document issuing
     320 distinct pass-through images held the first 256 and Host-served 64; all 320 decoded;
     peak 768 live handles (leaf + two directories per hold), 0 outstanding after retirement.
     Peak holds per document: Vite fixture 27 (26 images and one font; JS and CSS carry
     `Origin` and are Host-served — real Vite emits `crossorigin` on its CSS `<link>`, E13),
     draw.io 18 (peak 39 handles).
  3. **`keld dev` serves every `file:` request from the Host** (`hsa`): no pass-through and
     no hold, so an editor save never meets a pinned file. Cost, development only: draw.io
     +34.76 % [+31.20, +42.75] vs `e` (E14, confirming E8's ~+35 %); the Vite fixture's point
     estimates within ±1.5 % of `hso` (CIs up to +7.09 %) because its JS and CSS are
     Host-served already. Under `hsa` the Host still classifies every request and applies app
     headers (A15) and `Content-Type` per its **release** class, so dev and release differ only
     in who reads the bytes; AC-24 adds dev/release differential cells. Containment in `keld dev`
     is the strongest of all modes (every byte is the verified handle's).
  E14 correctness (`rel` cells, `hsoz`): gap cell verified bytes 144/144 per run in both runs
  (swaps fail 32: 216, 5: 72) while the no-hold NC delivered the replacement 72/72 and OUT
  72/72; multidoc a → b → c → blank: every hold released at its document's retirement, 0
  outstanding, every exclusive open succeeds afterwards, and the no-retirement NC leaves 18
  holds with 18 exclusive opens failing 32 (3 runs); a held image cannot be rewritten in place
  (32) or replaced by rename (5) and both succeed after retirement (3 runs), while the no-hold
  NC succeeds while "held" (1 run; the gap NC also ran once per run pair). Cancelled pass-through loads (E12) are released at
  retirement like every other hold.
  E11 + E12 race evidence: without a hold an injected leaf rename delivered the replacement and a
  directory → junction swap delivered OUT 24/24 per kind; with the verification handle held the
  verified bytes arrived 288/288 in the gap cell (swaps fail 32, rename-over 5) while the no-hold
  NC was attacked 144/144, and swaps after release succeeded with the delivered bytes already
  verified (E11/E12, under r9's release; r10 releases only at retirement, E14). **Cost:** while a hold is open the leaf cannot be written, renamed or deleted (32/5).
- Evidence for the pass-through parser: E11 `pt` corpus, 0 differentials, 48 at-risk per
  context; E9, 0 over 337 non-race cells × 6 runs of all-context pass-through; without
  enforcement Chromium delivered bytes for 42 of 171 refused cells without the switch and 108
  of 174 with it.
- `RequestedSourceKind` is **not** the classifier: E9 found it `DOCUMENT` for every request.

**Keld-owned browser arguments (A22; KEL-66 invariant kept and extended).** The environment
options keep **empty** `AdditionalBrowserArguments` (`crates/keld-wv/src/webview2/mod.rs:1430-1436`, test
`:4851-4875`), and no source may set `--allow-file-access-from-files` or any switch that lets
`file:` documents start workers. With that switch (E10, E11): a page-constructed `new
Worker('wesc.js')` runs, its `importScripts`/`fetch` of out-of-root files (directly and through
a junction) and the page's own `new Worker('../../out/wout.js')` deliver the OUT nonces (3/3
targets, every host mode), `blob:`/`data:` workers escape the same way, and none of those loads
raises `WebResourceRequested`, even with the worker source kinds registered (two host modes)
— the Host cannot see, let alone refuse, them; the switch also makes `self.origin` `"file://"`
and in-root frames' and `<object>` documents' DOM readable. It did **not** grant `http(s)`
universal access; `--allow-universal-access-from-files` alone changed nothing observable.
Without it (E11): page-constructed `file:` workers throw `SecurityError` (no out-of-root nonce
arrived; whether any load is attempted is not observable), `blob:`/`data:` classic and `data:`
module/shared workers run with origin `null` but every `file:` load from them fails (out-of-root
and junction `importScripts` raise WRR and get `403`; in-root `importScripts` is allowed yet
fails `NetworkError`; `fetch`/`import()`/nested workers raise no WRR and Chromium blocks them,
identically in an observe run), `blob:` module and shared workers fail to start, and
`serviceWorker.register` rejects — B15 resolved: **no escape without the switch**. The switch
also arrives without Keld's options: `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` merges with the
options' arguments, wins on conflict, and is not overridden by options `""` or a missing
options object (E11 `env-*`). Therefore (owner decision relayed 2026-10-30, to be recorded on #1185 with B1, r9; (1) and (2) add no `unsafe`): (1)
**`keld-wv` refuses to create the WebView2 environment** with a typed `KELD-*` error naming every
matching variable. **Enumeration (r16, review 4427992971).** Before **each** environment
creation it enumerates the process environment with `std::env::vars_os()` (Rust std: "Returns
an iterator of (variable, value) pairs of OS strings, for all the environment variables of the
current process"; `std::env::var_os(key)` fetches one named variable and cannot find a name it
is not given) and compares **every** variable name against the ASCII prefix `WEBVIEW2_`
**case-insensitively**: Windows environment variable names are case-insensitive (Microsoft
`windows-commands/cmd`, git `91fa37e1`: "Variable names aren't case-sensitive."; the
environment block's sort "is case-insensitive", `procthread/changing-environment-variables`,
git `3aee48ac`), so a case-sensitive `starts_with` misses an inherited
`webview2_additional_browser_arguments` (on the operator device `GetEnvironmentVariableW`
returned a lowercase-set variable for its uppercase name, PowerShell 5.1 probe, 2026-10-30,
n = 1; whether the loader reads it that way is the guard-off cell of AC-28 (iv′)). A match
refuses whatever its suffix (the whole prefix — Q21 found names of unknown effect, so fail
closed), and whether its value is empty or not Unicode: the decision reads the name only, as
its encoded bytes (`OsStr::as_encoded_bytes`), so a non-Unicode name that begins with the
prefix matches too. Any classification failure refuses. **Enumeration failure:** `vars_os()`
returns no error value; Rust's Windows implementation panics when `GetEnvironmentStringsW`
returns null (std 1.99.1 `library/std/src/sys/env/windows.rs` L76–79), so that branch creates
no environment but is not a typed refusal and cannot be fault-injected on device — **rule not
exercised**; a typed refusal there would need a direct `GetEnvironmentStringsW` call (new
`unsafe`), not adopted. Non-ASCII spellings are outside the ASCII rule: on the same probe
`GetEnvironmentVariableW` did not return a variable spelled with `ı` (U+0131) or `İ` (U+0130)
for its ASCII `WEBVIEW2_…` name (n = 1; INFERRED not folded). E11 `env-af-refuseenv` closes
the uppercase escape; AC-28 (iv′) adds the lowercase and mixed-case cells; (2) **every Keld
launcher of `keld-host` removes them** from the child's environment: it enumerates with the
same `vars_os()` pass and the same case-insensitive comparison and calls `Command::env_remove`
(safe) for each name found, never for a hard-coded uppercase list (Rust std's Windows
`EnvKey` compares keys with `CompareStringOrdinal` ignore-case,
`library/std/src/sys/process/windows.rs` L74–90, so the removal matches the spelling found).
The existing KEL-27 test `crates/keld-cli/tests/webview2_runtime.rs` (L9–12, L39 at
`457a9c3b`) simulates an absent runtime by setting `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` and
asserts `KELD-WV-008`; whether it still observes that code depends on where T2 places the
refusal relative to `runtime_version()` (`crates/keld-wv/src/webview2/mod.rs:163`) — UNKNOWN; T2 keeps or changes
that contract with the KEL-27 owner and never exempts a name. Today the only such launcher is `keld-cli dev`
(`dev.rs:363`; `dev.rs:522` starts the cleanup sentinel, which creates no webview); an
installed application is started by the OS, so (1) alone governs it and a user whose
environment carries such a variable gets the typed refusal with fix text; (3) **loader
policies** (proposed r10, from E13's Q21 classification): before creating the environment,
`keld-wv` reads, under HKLM and then HKCU, `Software\Policies\Microsoft\Edge\WebView2\<key>` for
the keys `AdditionalBrowserArguments`, `UserDataFolder`, `BrowserExecutableFolder`,
`ChannelSearchKind`, `ReleaseChannels` (S1), `ReleaseChannelPreference` and `DowngradeVersion`
(S2; their value-name lookup is INFERRED to follow S1's). The loader matches a value named by
the process's AppUserModelID, else its compiled code name (the executable's file name, S4's
`/v WebView2APISample.exe`), else `*` (S1). **Keld resolves its effective AUMID** (r11, 0monish
4423613615: a legal AUMID may itself end in `.exe`, so the suffix proves nothing): the package
AUMID from `GetCurrentApplicationUserModelId` and the explicit one from
`GetCurrentProcessExplicitAppUserModelID` — **both** names are checked when both exist —
read immediately before **each** environment creation on the creating thread (Electron's
`app.setAppUserModelId`, compat snapshot `app.md:1179`, may change it between creations). It enumerates the
value **names** of each key, and a name applies when it equals that AUMID, the executable's
file name or `*` (ordinal ignore-case) — a superset of the loader's priority order, since any
of them present refuses. "None" results: `APPMODEL_ERROR_NO_APPLICATION` (documented) after
the documented `ERROR_INSUFFICIENT_BUFFER` sizing call; for the explicit query, the HRESULT a
B16 cell measures for an unpackaged launch with no explicit ID (undocumented — Microsoft
documents only `S_OK`). Any other result makes **every** value name apply (fail closed) —
an availability cost, since an enterprise `AdditionalBrowserArguments` set for another
application would then refuse Keld; B16 records how often that branch fires. Existence decides, never
content; any registry status other than success or "not found" refuses. `AdditionalBrowserArguments`
(E13: registry only, read by the runtime client DLL) and `UserDataFolder` are refused under
either root: one injects the switch, the other moves the profile Keld owns. The
runtime-selection keys are refused under HKCU — per-user configuration that Microsoft treats
as user-modifiable and ignores for elevated hosts (S3); on the operator device the default
ACL gives the user read-only access to `HKCU\Software\Policies` (observed 2026-10-30), so
writing it needs an elevated token. Under **HKLM** they are honoured only through the
**allowed-writer rule (r13e)**, which applies before environment creation to **every** runtime the
loader selects — the per-machine default, a per-user default and an HKLM-selected one alike. Over
the runtime folder tree (every directory and every file, recursively) and its ancestors up to the
volume root, a write-class right (`FILE_WRITE_DATA`/`FILE_ADD_FILE`,
`FILE_APPEND_DATA`/`FILE_ADD_SUBDIRECTORY`, `FILE_WRITE_ATTRIBUTES`, `FILE_WRITE_EA`, `DELETE`,
`FILE_DELETE_CHILD`, `WRITE_DAC`, `WRITE_OWNER`, and the generic rights that map to them) may be
granted by an allow ACE only to SYSTEM, TrustedInstaller, Administrators or the launching user's
own SID (the same-user residual, kept as in (q0)); every object's owner must be one of them; an
ACE for CREATOR OWNER is accepted only inherit-only (it then applies to a future object's owner,
which is checked when that object exists). Any other SID holding a write-class allow ACE —
another user, `Users`, `Authenticated Users`, `Everyone`, `INTERACTIVE`, an AppContainer or
capability SID (`S-1-15-2-*`, `S-1-15-3-*`, `ALL APPLICATION PACKAGES` among them) — an ACE form
other than plain allow/deny, an absent DACL, or a reparse point anywhere in the tree refuses
environment creation with a typed `KELD-*` naming the object and the SID. **Ancestors (r13g).**
Inside the runtime product layout, every ancestor up to a stated boundary is checked by the same
allowed-writer rule, `FILE_ADD_SUBDIRECTORY` included: for an Evergreen runtime up to and
including the `EdgeWebView` folder, for a fixed-version or policy-selected runtime the selected
folder's parent. Reason: the existing keld-guard ancestor exception (any trustee may hold
`FILE_ADD_SUBDIRECTORY`; `validate_windows_machine_ancestor_directory` →
`validate_anchor_descriptor`, `crates/keld-guard/src/windows_machine.rs` at `457a9c3b`) is safe
for KEL-254 because Keld's own resolver follows only names it admitted, but here names are
resolved by Microsoft's loader and runtime; another user who can add a folder next to the
version folder (for example a higher-version directory) could be picked if the runtime's
selection or update logic enumerates that parent (INFERRED, undocumented; Q28). Above the
boundary (for example the volume root, which commonly grants `Authenticated Users` that right,
INFERRED) the existing exception stays. Planting in an ordinary `PATH` directory is outside
this rule and is not claimed.
**Why this rule — the third option.** r12 checked only the folder's DACL against the launching
user: it proved nothing about the files (NTFS gives each file its own DACL) and checked a
principal the spec does not defend against. r13's first draft refused every policy-selected
runtime: it cost availability and left the default runtime unchecked. r13d honoured every
runtime with a same-user residual: it missed that an HKLM-selected runtime is machine-wide, so a
file writable by another ordinary user or by `Users` lets that user plant code that runs in every
other user's Keld launch — what KEL-254's machine modes exclude ("Both machine modes install
beneath a protected machine root readable/executable, but not writable, by ordinary users",
`docs/specs/kel254-windows-installed-root-boot.md` L134–135; its standard-user probes, L730).
The allowed-writer rule closes other users, broad groups and AppContainer/LPAC tokens for every
runtime alike and keeps only the same-user residual. **TOCTOU (INFERRED):** once only
admin-class principals and the launching user can write an object in the tree or rename an
ancestor, a change between the check and the runtime's loads needs one of those principals —
trusted, or the same-user residual. **Mechanism (reuse):** `keld-guard`'s machine ACL reader
(`windows_machine.rs`: `GetSecurityInfo` through `windows-permissions` 0.2.4, a workspace
dependency `keld-wv` already declares, `Cargo.toml` L226, `crates/keld-wv/Cargo.toml` L75) and
the C3 per-component no-follow walk for enumeration. No new FFI function and no new dependency
are expected; the allowed-writer entrypoint is a `keld-guard` public-API change (§8), and
whether the enumeration needs new `unsafe` is decided by the unsafe gate at T2, not claimed here.
The folder checked must be the folder the loader uses; binding the two (for example passing the
checked folder as `browserExecutableFolder`, whose precedence against a policy value is UNKNOWN)
is Q28. **Cost (unmeasured, T2):** Microsoft: "The Fixed Version binaries are over 250 MB"
(`webview2/concepts/distribution.md`, git `670ae635`); T2 measures a real runtime tree's object
count and the check's cold-launch cost against architecture 01 §5's 5 % rule. Over budget, the
fallback checks only the executable, the DLLs the runtime loads and their directory chain — stated
as **weaker**: a file the runtime opens later stays unchecked. The boot diagnostics record the
selected runtime's version, image path and class (per-machine; per-user, by the HKCU
`EdgeUpdate` client key Microsoft documents; or policy-selected). Mechanism: `RegOpenKeyExW`,
`RegEnumValueW` (names only), `RegCloseKey`, `GetCurrentApplicationUserModelId` and
`GetCurrentProcessExplicitAppUserModelID` + `CoTaskMemFree` through `keld-wv`'s existing
`windows` 0.61 dependency with added features `Win32_System_Registry` and
`Win32_Storage_Packaging_Appx` (`Win32_UI_Shell` and `Win32_System_Com` are already enabled;
no new crate) — **new production `unsafe` operations** that need an issue-scoped `keld-wv` `AGENTS.md` sanction and the unsafe
gate (scored below; B16). Microsoft's `concepts/security.md` (E13 S3) states that `WEBVIEW2_*`
overrides and HKCU policy overrides are ignored when the host runs elevated and HKLM overrides
are honoured; Keld checks both roots in every launch (an elevated launch may be refused for an
HKCU value the runtime would ignore — conservative, stated). `COREWEBVIEW2_MAX_INSTANCES`
(outside the prefix) only bounds retained runtime versions and is not refused.

**CSP is not a containment boundary.** Chromium enforces the served document's policy on its
subresources, but under `script-src 'self'` an out-of-root or junction-reached `file:` script
raised **no** CSP violation: only the Host's `403` stopped it (E11 `cx`). Containment rests on
the parser, the walk, the pin and the hold; CSP limits what in-root code the page runs.

**Residuals, stated plainly:**

1. **Document-lifetime pinning (release builds).** Every file a document passed through (in
   E14: 18 on draw.io, up to 27 per Vite document, at most 256 per webview) stays open share
   `READ` until that document retires or the webview closes, so it cannot be written, renamed
   or deleted meanwhile (32/5). Keld never writes or replaces a running installed version
   (KEL-254, `windows_baseline.rs:198-201`); A20 still permits in-place writes, so a writer
   outside Keld gets 32/5 until retirement — an availability residual. `keld dev` never pins
   because the Host serves every request there (`hsa`).
2. **Volume-letter shadowing.** Chromium resolves the drive letter on every open in the
   browser process's logon-session DOS-device map; the hold pins the object the Host verified
   but Chromium's open still resolves the letter. A literal `subst` letter cannot reach a
   pass-through read (final-path spelling + R7; E9: with literal `K:` URLs 5 of 12 cells —
   exactly the pass-through ones — read the rebound target). Shadowing the **real** volume
   letter of the final path was **not tested** (UNKNOWN); a shadowed letter would make
   Chromium open a different object while the Host's hold pins the verified one. Who can: a
   same-user medium-IL process (E9: its `DefineDosDeviceW` succeeded and the Host's session saw
   the mapping) and Legacy roles; AppContainer and LPAC children got `ERROR_ACCESS_DENIED`
   (E9). Whether every Keld Strict role is AppContainer/LPAC-equivalent for the DOS-device
   namespace is #1187's to state (Q20).
3. **`file:` workers are unusable** (`SecurityError` at construction, as in plain WebView2) and
   `blob:`/`data:` workers cannot load any `file:` script. The owner states this is a
   divergence from Electron, where `file:` workers work (relayed 2026-10-30; not re-measured on
   Electron in this revision — an oracle cell for the X01-T2 recorder, #494/#495, not yet run).
4. **Runtime file integrity (r13e).** The allowed-writer rule (§4.5 rule (3)) admits a selected
   runtime only when its tree and ancestors grant write-class rights to admin-class principals
   and the launching user alone. Residual: the launching user, a same-user medium-IL process and
   a same-user Legacy role can still write a per-user runtime (or any object the user owns in the
   tree) — principals that already act on a same-user Host ((q0)). Other ordinary users, broad
   groups and AppContainer/LPAC tokens cannot, for every runtime alike (B16 (ii) cells 1–5). What
   the ACL rule cannot express — the loader-folder binding, Strict roles that run under the
   launching user's SID, and the weaker cost fallback — is Q28 (B20).
5. **Stream lifetime after `Complete` (r17, Q29).** The reservation ends at `Complete`, but the
   memory stream lives until WebView2 releases it, and Microsoft does not say when ("Stream must
   have all the content data available by the time the `WebResourceRequested` event deferral of
   this response is completed", `icorewebview2webresourceresponse`, git `38bc5e98`). If a page
   can keep response bodies unread, Host memory could exceed the budget until those responses
   die. AC-31 (vii) measures it and Q29 gates T2's merge.
6. **One read worker (r17).** The FIFO is bounded and fair but has no per-read deadline. A near-cap
   read delays every Host-served response behind it, and a page can keep queuing such reads up to
   the budget, so the delay is that budget over the disk's rate; AC-31 (v) reports the longest wait.
   A read that never returns (a failing disk, or an oplock held by a same-user process, already in
   (q0)'s residual) stalls every Host-served response of the Host, documents included: those
   requests stay unanswered, in-flight reaches its cap and later requests answer `503`. No page
   can cause that stall (INFERRED). A second worker needs an AC-20 result; a read deadline needs
   `CancelSynchronousIo` or overlapped reads, new `unsafe`, not adopted.

**Drive-letter binding (A21), scored (0–10, confidence).** The root URL is spelled from the
admitted handle's final path; admission refuses a root requested through a session-defined
letter (fail-early; §4.3). The open choice is whether to add a per-request check:

Original table columns: Option · Containment vs defended principals · Cost · One owner / simplicity · Availability · Mean
- **Option:** **(q0) final-path spelling + admission refusal; no per-request check**
- **Containment vs defended principals:** 8 (0.7): a literal-letter URL cannot reach a read (R7; E9 5/12 without it); real-letter shadowing stays open to principals that can redefine a device (same-user medium-IL, Legacy; Strict per Q20)
- **Cost:** 10 (0.9): one comparison at admission
- **One owner / simplicity:** 9 (0.8)
- **Availability:** 10 (0.9)
- **Mean:** **9.25**

- **Option:** (q1) q0 + per-request `QueryDosDeviceW(letter)` equal to the admission-time device
- **Containment vs defended principals:** 8 (0.5): E9 0 differentials after a completed rebind, but it cannot close a rebind between the check and Chromium's open, and real-letter shadowing is untested for it too
- **Cost:** 6 (0.3): one more syscall per pass-through request, **unmeasured**, inside a pooled margin whose upper bound is +4.68 %
- **One owner / simplicity:** 6 (0.7): a second per-request root-identity input
- **Availability:** 6 (0.8): after a rebind every later request is refused (E9: 8 of 12 cells, no bytes)
- **Mean:** 6.5


**Decision: (q0).** The principals (q1) would stop either already act on a same-user Host
(INFERRED) or have forfeited root integrity (Legacy), and (q1) is racy and unmeasured. (q1)
becomes required, with an E8-style measurement, if Q20 shows that a Strict role can
redefine the drive letter.

**Shell links (R10), scored.** Chromium's loader follows a `.lnk` as a redirect whose target
raises a new WRR (E9); the Host serves a `.lnk` raw to documents and `fetch`/XHR (E10: the only
three corpus cells that changed class from `h`; the `lnk-in` `fetch`/XHR cells were also served
raw but stayed MATCH).

| Option | Containment | Electron fidelity | Consistency across contexts and consumers | Simplicity | Cost | Mean |
| --- | --- | --- | --- | --- | --- | --- |
| (L0) serve raw where Host-served; let Chromium follow it elsewhere, each hop verified | 8 (0.7): every hop verified; the browser process parses an app-shipped shell link | 5 (0.6): pass-through contexts follow as Electron does, Host-served contexts do not | 3 (0.9): one name, two behaviours | 9 | 10 | 7.0 |
| **(L1) refuse `.lnk` in every context (R10)** | 9 (0.7): no shell-link parse, no redirect hop class | 4 (0.6): refuses where Electron follows (code-decided; not measured) | 10 (0.9): one rule in the one parser for W3, W1 and navigation | 8 (0.8): one parser row | 10 | **8.2** |

**Decision: (L1).** Recorded divergence (T1); AC-3 parser cells.

**Threading (A7, A23; fits `crates/keld-wv/AGENTS.md:6,14@9ad098959dd9c3c22a873b9de3b0af2e51772305`).** The handler runs on the engine STA.
Pass-through verification is **synchronous on the STA** (parser + walk + attribute
read-back; no deferral, no response object): E9 per-request STA median 218.9 µs, verification
p95 302.3 µs; STA occupancy 4.1 ms (`v`) and 6.9 ms (`hs`, E10) per load. The hold's handles are
file handles owned by the STA-side hold table and closed on the STA. Only **Host-served
responses** (documents, `fetch`/XHR, CORS-mode loads, requests beyond the 256-hold bound and,
under `keld dev`, every request) take a deferral, and they use arm (b)
(E8's recommendation): a worker thread reads **from the file handle only** into a buffer and
posts completion through the tao `EventLoopProxy`; the STA creates the stream and calls
`Complete`. Every COM object (args, request, deferral, response, stream) stays on the STA. Arms
(c) and (d) are not adopted: (c) needs an instruction change (§10 B10) and (d)'s chunked
`IStream` is free-threaded — WebView2 called `Read` off the STA (0 of 21,090 reads on it, E8).
Contract: one response per Host-served request; a deferral completed exactly once on the STA on
every path (a read error, a failed stream creation and a worker
that cannot take the job all answer `403`/empty through the same completion; webview close
answers each entry `403`/empty the same way, or, once no response can be set, drops the deferral
uncompleted, because a completion with no response reaches Chromium's loader (below); a read
already running keeps its reservation until the worker's post arrives, so the ledger never reads
below the live buffers, and close never joins the worker; a failed `Complete` is recorded, never
repeated); every path releases its reservation exactly once; the stream complete before `Complete`; the worker reads
at most the `size` reserved, so a file grown by a concurrent write is cut at that size and
`Content-Length` follows the bytes read (the bytes as currently present). **No error path may
end without a response:** a request with no response reaches Chromium's loader, which is how
pass-through works (E9), so a failed read of the URI, `ResourceContext` or headers answers
`403`/empty, and if the refusal response itself cannot be created or set, the handler keeps the
request's deferral uncompleted and the webview is retired typed (AC-31 (vi); a `GetDeferral`
failure on top of that is not injected, UNKNOWN). Served
bytes cost ~6.1–6.5 ms per MB whatever the arm (E8; that the cost sits in WebView2's
response-body path is INFERRED — arm p rules out dispatch and the Host open), so large
documents, `fetch`/XHR payloads and module graphs pay it; classic scripts, stylesheets and images
do not (E11's module workload paid 69.0 ms of STA work per load for 258 requests). The
per-request allocations are the recorded exception in §2.

**Host-served memory budget (A25; Q9 decided r17, review 4429140665).** Arm (b) buffers whole
files, and nothing else bounds them: `keld-pack` admits one canonical ustar member up to 8 GiB − 1
(`validate_v0_members`, `crates/keld-pack/src/lib.rs:88`), the dev stage has no pack bound, and 256
limits holds, not buffers. These constants are W3's and do not wait on a package bound. All four
are **provisional until T2's measurement** (AC-31 (v)); the rule below is not.

| Constant (Host-wide, STA-owned) | Value | Why this value |
| --- | --- | --- |
| `MAX_HOST_SERVED_FILE_BYTES` | 64 MiB | 6.8 × the largest measured file (draw.io `app.min.js`, 9,865,843 B, E8); about 0.42 s of serving cost at E8's rate |
| `MAX_HOST_SERVED_RESERVED_BYTES` | 128 MiB | 2 files at the cap; 5.6 × draw.io's whole `keld dev` load (24,119,045 B, E8), 67 × the whole Vite `dist/assets` (1,984,231 B, E13) |
| `MAX_HOST_SERVED_IN_FLIGHT` | 1,024 | about 4 × E11's 258 module requests, 9.8 × the Vite document's 104 Host-served ones; counts every taken deferral, S1 round trips and recovery holds included |
| `HOST_SERVE_READ_WORKERS` | 1 | E8 arm (b)'s measured shape, one FIFO worker (`spawn_worker`); a second needs an AC-20 result |

On the STA, after the parser and in this order (`open` runs the walk). A **pass-through
candidate** is a release-mode request of the held class with an `Exact` root spelling.

1. A candidate with a hold free is held: no reservation, any size.
2. Otherwise `open(Serve)` gives `size`. `size > MAX_HOST_SERVED_FILE_BYTES` → `413`, empty.
3. In-flight at its cap, or reserved + `size` above the budget → `503`, empty, no queue.
4. Otherwise reserve `size`, count one in flight, take the deferral and queue the read. The FIFO's
   length is therefore bounded by the in-flight cap.

Bytes are reserved **before** any buffer exists and stay reserved through the read, the queue to
the STA and stream creation, until `Complete` has returned or the error path has finished. The
peak of live response buffers is budget + one file cap, because the stream copy holds one buffer
twice for a moment on the single STA (arm (b)'s shape, INFERRED until AC-31 reads it). `413` and
`503` settle the deferral-free request at once, exactly once, and raise one coalesced typed
diagnostic (B5). **No unbounded queue and no streaming** (arm (d) stays rejected).

**At the limit, evaluated.** Step 1 is the ordinary path for classic scripts, stylesheets, images,
fonts and media, so a large file of those classes stays on the verified, held pass-through while
holds remain and costs no Host buffer. Nothing else can use it: a document would lose its Host
headers (§4.9); `fetch`/XHR and CORS-mode loads fail passed through (E10, E11); a `CaseVariant`
request must not be reopened (lock 2); and at 256 holds no hold exists, while an unheld pass-through
raced 24/24 (E11).

**What fails, plainly.** Over the file cap: in every mode a document, a `fetch`/XHR and every
CORS-mode load (module scripts, `import()`, `crossorigin` assets) are refused `413`. In release a
classic script, stylesheet, image, font or media file keeps loading through a hold, and is refused
`413` only when 256 holds are outstanding. **Under `keld dev` (`hsa`) every over-cap file is refused
`413`, including a classic script or image that loads in release**: dev never pins, so it has no
fallback, and this dev/release difference is a T1 divergence. Over the budget or in-flight cap:
`503` for Host-served classes in release and for every request under `keld dev`; it is transient and
a page's retry can succeed, but Chromium does not retry a module import for it (INFERRED). The
measured workloads stay far below these limits; T2 reports their peaks. A workload above half a
constant reopens that value with the owner, not the rule. Electron has no such limits (T1).

**A top-level document refused for capacity.** `413` and `503` are Host refusals: `served.status`
is not `200`, so §4.4 credits nothing, W1 mints no epoch and §4.6 gives one `did-fail-load`, as for
`404`. Unlike `404`, a `503` is transient and a page can influence it, because the budget is
Host-wide. A Host attempt whose nonce-bearing DOCUMENT request is refused for capacity therefore
fails to its caller typed and is never re-issued, and whatever `ContentLoading(n)` reports (Q7) it
MUST NOT consume one of W1's three recoveries; W1 names `413`/`503` in its rows (`gh1184` `e9b95d0c`, B7 xi).
