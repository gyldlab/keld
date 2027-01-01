# GH-1185: Governing contracts and source owners (1/1)

Part of: [index](index.md)
Owns: Original lines 233–380; Governing contracts and source owners

## 2. Spec refs: Governing contracts and source owners (1/1)

### 2. Spec refs

Governing architecture: [03-security](../../architecture/03-security.md) §1 (webview
principal = Host WebView id + navigation generation), §2 (`web.csp`; the vetted path/URL
scope matcher and its documented lexical contract, L140–160), §4.3 (webview hardening) and
§6 honesty ledger; [05-webview-and-native](../../architecture/05-webview-and-native.md) §1
(Windows is direct COM; the destination `WebEngine::eval(id, script, cb: EvalCallback)` at
L26; "a host-backed resource callback … the observable policy and response semantics stay
host-owned", L185–192); [01-overview](../../architecture/01-overview.md) §5 (first-paint
budget; >5 % regression needs a written waiver; §5.1: 30 valid samples per class);
[04-electron-compat](../../architecture/04-electron-compat.md) §3 (documented emulation where
the engine differs).

**Two name owners (decision 1, recorded for T0's arch 03 §2 amendment).** `keld_guard::
path_in_scope` (`crates/keld-guard/src/lib.rs:1276-1293`, reached only through `evaluate`,
`:784-819`) stays the owner of **manifest scope patterns**: byte-exact, case-sensitive,
literal `/` boundary, no percent-decoding ("This is not URL normalization", `:778-780`;
arch 03 §2 L148–156), including non-`file:` `web.navigation.allow` entries (a proposed key,
not yet approved: §4.10, B12, B22 (c)). The W3 parser
`file_url_root_relative` (§4.4) is the owner of **"`file:` URL → admitted-root membership +
root-relative components"** for three consumers: W3's `WebResourceRequested` serving, W1's
per-call `Source` rule, and in-root `file:` navigation decisions. W1 (#1307, revised in
parallel; published head `9bc56726`; its Source rule at L467–468
reads `url_scheme_is(src, "file") && keld_guard::file_url_root_relative(src, &entry.admitted_root).is_ok()`)
uses exactly `scheme == "file" && file_url_root_relative(source, root).is_ok()` and no origin
equality: the `url` crate's
`Origin` for `file:` is a fresh opaque value per call (`url-2.5.8/src/origin.rs:33, 66-68`),
so an origin comparison can never be true. The matcher cannot own `file:` membership
without changing its documented lexical contract for every grant; the parser cannot own
scope patterns without becoming a second matcher. T0 adds both owners to arch 03 §2.

Deviations this spec records (all land in **T0**, the PR that approves this spec):

- Architecture 05 §1 lists `eval` as fire-and-forget in the live trait
  (`crates/keld-wv/src/engine.rs:348`) while naming the callback form as the destination
  (05 L26). W3 moves the live trait to the destination form (§4.10); macOS/Linux keep their
  native completion handlers without W3's generation semantics until #542/KEL-142 adopt
  them (§10 Q4).
- Architecture 03 §4.3 says CSP injection "is not in this slice". W3 adds the Windows
  `file://` baseline CSP on Host-served documents (§4.5); T0 updates that sentence and adds
  the §6 ledger lines "Windows `file://` documents, `fetch`/XHR and CORS-mode loads: the Host
  serves app-code bytes as currently present in the admitted root; a Legacy role can rewrite
  them (#1185 6492237806)", "Windows `file://` classic script, stylesheet, image, font and
  media loads (installed launches; `keld dev` Host-serves them): verified and held by the Host,
  then read by Chromium from the held object; residual: volume-letter shadowing by a principal that can redefine a DOS device (§4.5)" and
  "browser arguments are Keld-owned: none set; `WEBVIEW2_*` removed by the launcher or refused;
  argument and profile policies refused, user-scoped runtime policies refused; a selected
  runtime admitted only under the allowed-writer rule (B20)".
- Root `AGENTS.md` "Hot kipc/event-loop/guard paths … no steady-state allocation": the
  `WebResourceRequested` handler runs on the engine event loop and allocates the parser's
  components and the walk's directory chain (`DirChain`, boxed as `ResourceChain`) for every
  `file:` request and one response buffer per **Host-served response**
  (documents, `fetch`/XHR, CORS-mode loads, requests beyond the 256-hold bound and, under
  `keld dev`, every request; arm (b), §4.5), and the navigation-signal, eval-settle and
  header round-trip payloads allocate on the same loop. T0 records these as one named,
  measured exception (not a kipc path), bounded by E8–E10, the B10 instruction wording and
§4.11's resource bounds.
- `crates/keld-wv/AGENTS.md` (`crates/keld-wv/AGENTS.md:6@9ad098959dd9c3c22a873b9de3b0af2e51772305`: "Pool callback only posts
  EventLoopProxy"; `crates/keld-wv/AGENTS.md:14@9ad098959dd9c3c22a873b9de3b0af2e51772305`: "no AppKit/WebKit handles on I/O/pool
  threads". FACT: the line no longer names WebView2 or COM handles; B10 closed on that text): §4.5
  fits the design to that rule (a worker touches only a Host-served response's file handle;
  subresource verification runs synchronously on the STA; every COM object —
  args, deferral, stream — stays on the STA). Arm (c) of §9 (stream created on a worker)
  would need an instruction change and is therefore measured but not adoptable without one
  (§10 B10).
- KEL-254 AC-7/KEL-254 AC-8: the owner decision extends the ACL read-back from the root to the
  per-file DACL of every in-root file whose link count is > 1, and adds a write-denial
  control per role token for those files. The owner accepted it (§10 B6, closed). T0 records
  it in KEL-254 §3.
- `keld-guard` KEL-53 T3 FFI sanction (`crates/keld-guard/AGENTS.md`, trigger
  `validate_windows_package_paths`): the two NLS calls (`NormalizeString`,
  `CompareStringOrdinal`) exist today only as locals inside that function
  (`crates/keld-guard/src/lib.rs:1151-1222@9ad098959dd9c3c22a873b9de3b0af2e51772305`). The parser needs them for R7/R8 and therefore relocates them into
  shared private helpers with the same bounds; no new FFI function, but the sanction's
  trigger line gains `file_url_root_relative` (unsafe gate, §8).
- `crates/keld-update/AGENTS.md` production-unsafe list ("handle kind/listing"): r17 adds one
  read in `src/windows_fs.rs`, `GetFileInformationByHandleEx(FileCaseSensitiveInfo)` behind the
  safe `directory_case` (§4.3). The function is already bound there (`windows_fs.rs:849`,
  `:887`) and `windows-sys` 0.61.2 exposes `FileCaseSensitiveInfo` (23) and
  `FILE_CASE_SENSITIVE_INFO` under the enabled `Win32_Storage_FileSystem`, so no dependency or
  feature changes; T2 updates the list under an issue-scoped sanction (unsafe gate, §8).

Original table columns: Existing owner (reuse, no duplicate) · Exactly what this spec consumes · Decision / divergence
- **Existing owner (reuse, no duplicate):** [#1192 GH-542 checked navigation binding](https://github.com/gyldlab/keld/pull/1192) (**open draft**, `cd30f997`)
- **Exactly what this spec consumes:** §4.2 `NativeDocumentPhase`, checked `u32`, +1 on real replacement commit, +1 **before** a trusted Host load (L110), **+0 on renderer provisional start/cancel** (L107) and same-document changes; §4.4 eligibility = verified resource identity; §4.5 "stale evaluation completion … never delivers to a new document";
  N15 Bun recovery keeps the document; N16 one generation; N21 Windows UNKNOWN; L145 four bounded CONTROL records per role.
- **Decision / divergence:** Reused as the only generation and phase model; W3 is its Windows oracle. Page-initiated navigations stay page-attributed (+0 on cancel, +1 at commit); W3 issues no Host load for them, so no #1192 amendment is needed for navigation (r13: the Host never re-issues a navigation, its own attempt included; an attempt that
  cannot be attributed fails to its caller, §4.6 rule 1). The phase model is written once: the first of #1192 T-2 and W3 T-2 lands it platform-neutral (§10 B2, closed).

- **Existing owner (reuse, no duplicate):** `RoleGeneration` (`role.rs:189`) and the app-link retirement owner (KEL-75/KEL-143)
- **Exactly what this spec consumes:** Per-role generation; retirement of role-bound correlations on recovery.
- **Decision / divergence:** Eval and header round-trip correlations are keyed on it.

- **Existing owner (reuse, no duplicate):** [#1190 GH-544 codec](https://github.com/gyldlab/keld/pull/1190) (**open draft**, `115af9ac`)
- **Exactly what this spec consumes:** One Host-opaque codec (V7); V3 synchronous refusal of functions; **V4: accessor properties fail typed with getter counter 0** (accessors are never invoked); V6: "Proxy traps can run before returning"; the 4096-byte bound it claims for `executeJavaScript` results (L9–12).
- **Decision / divergence:** Reused as the only codec for its domain and decoder ownership. The 4096-byte bound is falsified as an eval-result bound (D4). **V4 is not met by the chosen transport (v)**: CDP deep serialization invokes own enumerable getters and drops symbol/non-enumerable keys (§4.7); the codec owner accepted that departure
  for eval results only (§10 B3, closed).

- **Existing owner (reuse, no duplicate):** [#1307 W1 preload facade spec](https://github.com/gyldlab/keld/pull/1307) (revised in parallel)
- **Exactly what this spec consumes:** §4.4 Source rule step 3, §4.5 lifecycle (`ContentLoading` mints/revokes; allowed `NavigationId`), §4.6 navigation policy keys (`web.navigation.allow`, `onLoss`), §4.6a loading-path requirement, blocker B6; #1307 AC-10 (the application document survives a vetoed navigation).
- **Decision / divergence:** W3 closes B6 with L1. W1's `file:` Source rule and W3 share the one parser (above); r7 added R10 (`.lnk` → the new public variant `FileUrlRefusal::ShellLink`), so W1's Source rule refuses `.lnk` sources too (B7 vi). W1 r9 (`9bc56726` L593–600) already states W3's identity: the served record's in-root components, with
  the bytes as currently present (owner Q2 in 6491936458; §10 B7 ii).

- **Existing owner (reuse, no duplicate):** [#1280 W2 window adapter spec](https://github.com/gyldlab/keld/pull/1280) (gh1188, merged as `231a212a` from head `421b0125`, W2 r19; its own text still reads `Status: draft`)
- **Exactly what this spec consumes:** Its T1: Ready without a window, D2 behind a debug test admission, D3, `create_app` skipped for facade boots, `HostInitialized` Ready; its T2: the D7 release proof and D2's product admission of schema 2 on Windows; its T3: D4, the in-loop `BrowserWindow` build from the factored controller build body (L1018,
  L1040; r19 adds one deadline per build and the first build's saved-permission reconciliation, both before the guard handlers and any navigation), and the managed-window flip; L54–55: registry windows load an empty document and file-origin `loadURL` is W3's.
- **Decision / divergence:** The compat boot model W3's A19/AC-15 (a)/AC-8 (g)(h) depend on is this **target**, not today's code (`app_session.rs:3431-3438` refuses; §10 B13). W3 owns the Windows `HostLoad` seam W2 defers to it; the facade vocabulary stays with #539/#459.

- **Existing owner (reuse, no duplicate):** [#541 GH-541 spec](https://github.com/gyldlab/keld/pull/1123) and #460/KEL-79
- **Exactly what this spec consumes:** "no new web.navigate schema" (`gh541` L252 at `57280204`); full navigation policy is #460/KEL-79 (L258); first-proof eligibility from "boot/resource containment and native navigation evidence" (L126).
- **Decision / divergence:** W3 provides that evidence for `file:` documents and nothing for other schemes (§4.8). The `will-navigate` rule in §4.6 is allowlist-first and needs no new grammar; the owner accepted rules 1–5 and the `keld migrate` writer (§10 B4, closed).

- **Existing owner (reuse, no duplicate):** [KEL-254 installed-root boot](../kel254-windows-installed-root-boot.md) (approved) and `keld_update::ActivePackageSelection` (`crates/keld-update/src/windows_baseline.rs:207-216`: retains `_roots`, `_version: Dir` **and `tree: Dir`**; exposes `tree_root() -> &Path`, `:238`)
- **Exactly what this spec consumes:** Admission of the installed root; KEL-254 AC-7/KEL-254 AC-8 access profiles; KEL-254 AC-13 Legacy refusal.
- **Decision / divergence:** W3 **lends the existing `tree: Dir` handle** through one borrowing accessor (`tree(&self) -> &Dir`); no reopen by path, no new handle (§4.3). `tree` comes from cap-std `open_dir_nofollow`, whose `dir_options()` shares `READ \| WRITE` without `DELETE` (`cap-primitives-4.0.3/src/windows/fs/dir_utils.rs:61-72`;
  `load.rs:1088`, `:1103-1105`; cap-primitives `oflags.rs:28-36` strips `FILE_SHARE_DELETE` from every directory open), so it already is the session root pin (A20).

- **Existing owner (reuse, no duplicate):** `keld-update` cap-std leaf opener `open_pinned_leaf(parent: &Dir, leaf: &str)` (`windows_baseline.rs:589-599`: `read`, `FILE_SHARE_READ`, `FollowSymlinks::No`), used directly by `locate.rs:311, 375` and `windows_baseline.rs:606` (`open_machine_file`, whose callers are `helper.rs:207`, `load.rs:481`,
  `load.rs:1075`, `crates/keld-update/src/windows_baseline/load/version_contents.rs:58`, `windows_baseline.rs:668`)
- **Exactly what this spec consumes:** The one existing no-follow leaf open beneath a retained directory handle.
- **Decision / divergence:** **Generalised**, not duplicated: it becomes the single-component case of `open_regular_beneath` (§4.3) and its callers migrate in the same PR, so "exactly one opener" is true (AC-4).

- **Existing owner (reuse, no duplicate):** cap-primitives 4.0.3 (already a workspace dependency through `keld-update` and `keld-native`): Windows `open_impl` = `manually::open` per-component walk (cap-primitives 4.0.3 `src/windows/fs/open_impl.rs` line 29); each component opened relative to the directory handle through `CreateFileAtW` →
  `NtCreateFile` with `RootDirectory = dir` (`create_file_at_w.rs:155-158, 242`), `FILE_OPEN_REPARSE_POINT` under no-follow (`:220`); `..` re-roots to an ambient `CreateFileW` (`open_unchecked.rs:60-105`) — unreachable here because the parser refuses `..`
- **Exactly what this spec consumes:** The relative no-follow open mechanism and its already-reviewed `unsafe`.
- **Decision / divergence:** Reused through the existing dependency; r1's claim that cap-std's Windows walk is "path-based" was wrong and is withdrawn. Named requirement left to a probe cell: a junction on an **intermediate** component is refused by the walk (AC-3 cell; cap-std's `is_symlink` classification of mount points UNVERIFIED).

- **Existing owner (reuse, no duplicate):** cap-fs-ext 4.0.3 `MetadataExt::nlink` (`metadata_ext.rs:30`), `DirExt::open_dir_nofollow` (`dir_ext.rs:87`)
- **Exactly what this spec consumes:** Link-count read-back; no-follow directory step.
- **Decision / divergence:** Reused for AC-17 and the component walk.

- **Existing owner (reuse, no duplicate):** `keld-native` `unsupported_reparse` (`crates/keld-native/src/fs.rs:1352-1357`: any reparse attribute that is not a symlink is refused)
- **Exactly what this spec consumes:** KEL-130's reparse-tag policy.
- **Decision / divergence:** W3 applies the same **"any reparse point at any component → refuse"** rule (symlink, mount point, cloud placeholder, dedup, WOF alike); consequence stated in §4.3. KEL-130 itself is **not** reused (app-grant policy; 8 MiB content cap below the pinned 9.9 MB bundle).

- **Existing owner (reuse, no duplicate):** `keld-core` dev-stage admission: `validate_windows_dev_stage_acl` (`app_session.rs:1485-1500`) opens the root with `FILE_FLAG_OPEN_REPARSE_POINT` + `FILE_FLAG_BACKUP_SEMANTICS` and share `READ \| WRITE` (**no `FILE_SHARE_DELETE`**, `:1495-1498`), validates the owner-private DACL, then drops the handle;
  canonical layout `<project>/.keld/dev/<32-lowerhex>` (`:1668-1678`; `crates/keld-cli/src/boot.rs:428`)
- **Exactly what this spec consumes:** The dev-stage DACL policy (KEL-96).
- **Decision / divergence:** W3 retains that validated handle as the admitted root (`Dir::from_std_file`) for the session; its share mode is the session root pin (A20), so no new handle is opened. The project path may carry `~`, spaces and non-ASCII: the root prefix is validated with `validate_fs_component` (`lib.rs:933-938`), never with the
  package grammar (§4.4).

- **Existing owner (reuse, no duplicate):** `keld-core` boot file opener `open_relative_file_windows` (`app_session.rs:1729-1789`: Win32 path walk + `OpenOptions::open`)
- **Exactly what this spec consumes:** Its callers in `validate_windows_boot_files` (`:1440-1479`).
- **Decision / divergence:** **Deleted** in T2; callers migrate to `open_regular_beneath`.

- **Existing owner (reuse, no duplicate):** `keld-guard` component grammar (`validate_windows_package_component` `:951-958`, `validate_windows_component` `:1145-1164`, `validate_portable_component`, `validate_windows_package_paths` `:975-1088`) and `validate_fs_component` (`:933-938`)
- **Exactly what this spec consumes:** The one Windows component grammar (page-controlled components) and the ordinary fs component rule (Host-admitted root).
- **Decision / divergence:** Reused unchanged.

- **Existing owner (reuse, no duplicate):** `keld-wv` Windows backend: `create` ordering (`crates/keld-wv/src/webview2/mod.rs:3560-3645`), `navigate` (`:3647-3659`), `eval` (`:3661-3674`), `NavigationStarting` observer (`:2276-2297`), `GuardInstalled` + deny-all `NewWindowRequested` (`guarded_navigation.rs:50-154`), `AppWindowEvent`
  (`engine.rs:142-143`, `#[derive(Copy)]`)
- **Exactly what this spec consumes:** Create ordering, the guard mint, the event channel, the pool-callback-posts-via-`EventLoopProxy` shape.
- **Decision / divergence:** Extended inside the same mint. New event payloads (URLs, outcomes) cannot be `Copy`: `AppWindowEvent` drops `Copy` (public API gate, §4.10).

- **Existing owner (reuse, no duplicate):** `keld-core` `app_session.rs:3653`: `NavTarget::Html(inputs.html)`
- **Exactly what this spec consumes:** The loading-path site.
- **Decision / divergence:** **Must change**: L1.

- **Existing owner (reuse, no duplicate):** KIPC frame cap `MAX_FRAME_LEN = 16 MiB` (`crates/keld-ipc/src/lib.rs:113`)
- **Exactly what this spec consumes:** Ceiling for any eval-result bound.
- **Decision / divergence:** Cited in §4.7.

- **Existing owner (reuse, no duplicate):** `@keld/electron` `WebContents` (`browser-window.ts:85-104`: only `destroyed`)
- **Exactly what this spec consumes:** The facade surface W3 extends.
- **Decision / divergence:** Extended by T3–T5 with the `webContents` facade owners #539 (Windows lanes, `executeJavaScript`) and #459 (the facade surface) (§10 Q3); #1154 is the GH-467 contextBridge/`ipcRenderer` spec, not this surface.


Microsoft documentation relied on (pins in the D1–D6 report unless a line is given from
`webview2-win32-reference@38bc5e98` folder `1-0-3650-58/`, re-read 2026-10-30):
`ICoreWebView2WebResourceResponse` stream wording (`icorewebview2webresourceresponse.md`
L61); `add_WebResourceRequested` ("by default raised for file, http, and https URI
schemes", `icorewebview2.md` L957; a deferral blocks the request, L953);
`AddWebResourceRequestedFilter` ("The wildcard filter is compared to the URI after the URI
has been normalized, any URI fragment has been removed, and non-ASCII hostnames have been
converted to punycode", L1307; `*` matches all URIs, table in `icorewebview2_22.md`);
`ICoreWebView2_22::AddWebResourceRequestedFilterWithRequestSourceKinds` ("filters have to
be added before main page navigation", `icorewebview2_22.md` L51; service/shared worker
requests are raised for **all** CoreWebView2s with a matching filter in the environment, so
such a filter should be added on only one, L63); `ExecuteScript` after `NavigationStarting`
runs in the new document (`icorewebview2.md` L1408); "CDP method calls may be processed out
of order" (L1333); CDP not Microsoft-maintained (`how-to/chromium-devtools-protocol.md`
L177); threading model (`concepts/threading-model.md` L21–23, L93); member lists of
`ICoreWebView2NavigationStartingEventArgs` (`Cancel`, `IsRedirected`, `IsUserInitiated`,
`NavigationId`, `RequestHeaders`, `Uri`; **no deferral**), `…EventArgs3::NavigationKind`
(`BACK_OR_FORWARD = 1`, `NEW_DOCUMENT = 2`, `RELOAD = 3`; `webview2-com-sys-0.38.2/src/bindings.rs:483-488, 23955`),
`ICoreWebView2ContentLoadingEventArgs` (`IsErrorPage`, `NavigationId`),
`ICoreWebView2NavigationCompletedEventArgs(2)` (`IsSuccess`, `WebErrorStatus`, `NavigationId`,
`HttpStatusCode`), `ICoreWebView2SourceChangedEventArgs` (`IsNewDocument`),
`ICoreWebView2WebResourceRequestedEventArgs(2)` (`Request`, `Response`, `ResourceContext`,
`GetDeferral`, `RequestedSourceKind`; **no `NavigationId`**), `WebResourceResponseReceived` (not registered by r10).
E9 observed on 156 that `RequestedSourceKind` is `DOCUMENT` for **every** request (it names the
filter source kind: document vs shared/service worker) and that `ResourceContext` carries the
resource type: `DOCUMENT` (1) for top-level and frame documents, `STYLESHEET` 2, `IMAGE` 3,
`SCRIPT` 6, and `XML_HTTP_REQUEST` 7 for XHR **and** `fetch()` (never `FETCH` 8 on this runtime).
E10 added: `<object>` and `<embed>` HTML arrive as `DOCUMENT` (1); the draw.io startup census is
1 × `DOCUMENT`, 3 × `STYLESHEET`, 2 × `IMAGE`, 11 × `SCRIPT`, 2 × `OTHER` (16) and no 7/8; and with
`--allow-file-access-from-files` the loads of a `file:` dedicated worker and of the page's own
out-of-root `new Worker(…)` never raised `WebResourceRequested` (source kinds `ALL` tried in
two host modes, E10 `h` and E11 `hs`). E11 added: CORS-mode loads carry `Origin: null` in the
WRR request headers (no `Sec-Fetch-*` header is visible there); a `blob:`/`data:` worker's
`importScripts` raises WRR (context 6) while its `fetch`, `import()` and nested-worker loads do
not; and a `data:` SharedWorker's `importScripts` raises WRR **only** with the worker source
kinds registered (0 events with `DOCUMENT` only).
Known runtime defect: [WebView2Feedback #5764](https://github.com/MicrosoftEdge/WebView2Feedback/issues/5764)
(open, 2026-10-16): a service worker using static routing stalls in STARTING when the
WebView has any `WebResourceRequested` filter — irrelevant under `file://` (no service
workers) and recorded for the non-`file:` policy owner.
V8 `392e4442` `src/inspector/v8-runtime-agent-impl.cc`: `innerCallFunctionOn` calls
`scope.allowCodeGenerationFromStrings()` **unconditionally** (L151); `evaluate` calls it
only when `allowUnsafeEvalBlockedByCSP` is true or absent (L400–402); `uniqueContextId`
resolution (L218–232). crdtp `protocol_core.cc` L124–128: an unknown field is not an
error. W3C CSP3 "multiple policies": every delivered policy is enforced.
