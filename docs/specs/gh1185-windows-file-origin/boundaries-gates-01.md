# GH-1185: Detailed original review gates (1/1)

Part of: [index](index.md)
Owns: Original lines 2331–2384; Detailed original review gates

## 5. Boundaries: Detailed original review gates (1/1)

### 8. Review gates triggered

- **unsafe — mandatory:** no new FFI function in (1) and (3). (1) `keld-guard`: the two NLS calls move
  from locals of `validate_windows_package_paths` into shared private helpers used by the
  parser; `crates/keld-guard/AGENTS.md` KEL-53 T3 trigger line gains `file_url_root_relative`;
  same bounds and SAFETY proofs. (2) `keld-wv/webview2`: new COM registrations
  (`AddWebResourceRequestedFilterWithRequestSourceKinds`, `add_WebResourceRequested`,
  `GetDeferral`/`Complete`, `CreateWebResourceResponse`, stream creation,
  `add_ContentLoading`, `add_DOMContentLoaded`, `add_SourceChanged`, `add_HistoryChanged`,
  `CallDevToolsProtocolMethod`,
  `GetDevToolsProtocolEventReceiver`, `NavigationKind`, and for rule 1's header proof
  `CreateWebResourceRequest`, `NavigateWithWebResourceRequest` and the `RequestHeaders` reads) with local proofs and an issue-scoped
  `crates/keld-wv/AGENTS.md` update; independent unsafe gate on the final diff. One handler per
  event and view: rule 1 and B19's cancel extend the existing `NavigationStarting` registration
  (`crates/keld-wv/src/webview2/mod.rs:2297` at `457a9c3b`), and W1 (#1307 §4.5) runs its `NavigationStarting`
  hold, `ContentLoading` epoch and `SourceChanged` attribution inside W3's registrations and
  adds none. The opener
  adds **no** unsafe, and the browser-argument defence adds none (r16: `std::env::vars_os` and
  `Command::env_remove` are safe; r8's `remove_var` scrub is withdrawn); the loader-policy check
  adds `RegOpenKeyExW`/`RegEnumValueW`/`RegCloseKey`, the two AUMID reads and `CoTaskMemFree` (A22 rule (3), B16). r10 registers no
  `WebResourceResponseReceived` handler for holds. (3) `keld-update/src/windows_fs.rs` (r17): one
  new `unsafe` read, `GetFileInformationByHandleEx(FileCaseSensitiveInfo)` into a
  `FILE_CASE_SENSITIVE_INFO`, a new class on a function already bound there, with a local proof
  and an issue-scoped `crates/keld-update/AGENTS.md` update. The runtime allowed-writer walk (r13e) reuses
  `keld-guard`'s `windows-permissions` reader and the C3 walk; any new `unsafe` it needs is decided
  by this gate at T2.
- **public API — mandatory:** `keld-guard` parser, the runtime allowed-writer entrypoint (§4.5
  rule (3), r13e) **and a navigation entrypoint that
  evaluates `web.navigation.allow` for a `Principal::Webview` outside `evaluate`** (today
  `path_in_scope` is private behind `evaluate`, which refuses webview principals; the
  `file:` allow forms of B12 are matched on parser components by this entrypoint, never by
  `path_in_scope`) and `ParsedFileUrl`/`RootSpelling`; `keld-update` opener/accessor and
  `directory_case`/`DirCase`;
  `WebEngine::eval`, `WebviewSpec.app_resources`, `AppResourceSource` (with `OpenIntent`,
  `ResourceChain`), `AppWindowEvent`
  (drops `Copy`)/`AppWindowCommand` variants; `@keld/electron` events, `executeJavaScript`,
  `onHeadersReceived`; `keld migrate` output key.
- **permission model — mandatory, independent reviewer:** two name owners; refusal table; `hso` classification and verify-then-pass-through with its
  stated residuals; the `Origin` classifier; the verification-handle hold; R10; the two
  case-identity locks; the Host-served memory budget and its `413`/`503` outcomes; session root
  pin; drive-letter admission; Keld-owned browser arguments (launcher removal, refusal, policy refusal);
  the hold's retirement-only release, the 256 bound, `keld dev` Host-serving everything and the
  document-lifetime pinning residual;
  allowlist-first cancel with +0; Host attribution only by causal proof (no URI/order exemption,
  B18); served-document identity credited only by navigation-specific proof (B19);
  the runtime allowed-writer rule for every loader-selected runtime (B20, Q28); hardlink read-back; separate
  baseline CSP; fail-closed headers; eval context + generation gates and the eval ticket's
  admission (B21); allowlist derivation.
- **dependency addition:** none (two features, `Win32_System_Registry` and `Win32_Storage_Packaging_Appx`, on `keld-wv`'s existing `windows` 0.61; lockfile unchanged).
- **wire protocol — #539/#540 owner:** control-plane kinds; the headers round-trip record and the
  navigation-signal FIFO (B11);
  the eval record kind and the eval-settle outcome vocabulary, which does not repurpose #540's
  `TerminalDisposition::RouteRetired` (B21).
