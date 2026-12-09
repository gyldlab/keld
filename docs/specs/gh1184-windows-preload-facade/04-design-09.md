# GH-1184 design part 9

Part of: [index](index.md)
Owns: Section 4 design: 4.9–4.10 alternatives and platform seams

## 4. Design: 4.9–4.10 alternatives and platform seams

### 4.9 Rejected alternatives

### A. CDP `Page.addScriptToEvaluateOnNewDocument` with a named `worldName` world + `Runtime.addBinding`
- **Why rejected:** Universal access: cross-origin XHR upload events fired in every such world, 0 in the main world or a grant-free world (P3) — more than an Electron preload; CDP unmaintained by Microsoft (S2); `worldName` experimental (S3).
### Supported WebView2 isolated-world API
- **Why rejected:** None exists as of SDK 1.0.4314.35 / runtime 157: `webview2-com-sys` 0.38.2 bindings (SDK 1.0.3650.58) have no `isolat`/`world` symbol; SDK notes 1.0.3065.39–1.0.4314.35 and runtime notes 130–157 document none; WebView2Feedback #554 (Microsoft, 2020-10-21, open, `tracked`, `priority-low`): "we don't currently have a way to
  execute scripts in a context other than the current page" (note 264 S1, S7).
### B. `Page.createIsolatedWorld` with `grantUniveralAccess: false` behind a page `debugger;` pause
- **Why rejected:** It does create a grant-free world before page script (36/36, P3-A), the only one of the mechanisms tried in P3 that did (creation on `executionContextCreated` or `frameNavigated` lost to page script 24/24 each; `setInstrumentationBreakpoint` deadlocked; a grant parameter on `addScriptToEvaluateOnNewDocument` was silently
  ignored). But Debugger stays on, renderer pauses on the Host UI thread per document and per page `debugger;`, two silent failures, undocumented pause semantics. Escalation only; no spec.
### C. MV3 extension content script
- **Why rejected:** Profile persistence, no host channel without CDP (#3851), extension-origin authority.
### E. Real preload in the main world as the boundary
- **Why rejected:** Page poisons it; no Host rule compensates.
### Status quo
- **Why rejected:** No `contextIsolation` preload support on Windows.

### 4.10 Capabilities, wire, platform, seam, migration

- **Manifest:** `windows.<w>.web.navigation`, `windows.<w>.preload` (`digest`, `verdict`,
  `attestation`) and, proposed in r17, `windows.<w>.sites[]` (schema owner #541/#1191, §10 Q-2); channel grants per #1191.
  Permission-model gate.
- **Wire:** one KIPC change, proposed in r17 — the `@keld/electron` window `Create` request carries one `site`
  string, and the Host resolves it to a row (§4.8 **Window identity**; GH-531 F02-T-4); new private WebMessage string carriage of #540's CompatV2 forms, unchanged
  (no added kind, `JsonBytes` payloads), with `bound` answering a verified `bind`. Wire gate;
  #540 (§10 Q-1, RESOLVED).
- **Public API:** `window.keld.invoke` unchanged; `@keld/electron` renderer facade reachable
  on Windows; `keld_guard::preload_rel` and the Host's `site` lookup; `keld migrate` report/manifest keys (GH-497's closed map, §10 B-10); `WebEngine`/`WebviewSpec` extension
  (the bound window row, admitted preload bytes + digest, the lent admission-fence handle and the admitted
  floor channel id of §4.4; the
  per-view navigation policy value is W3 T-4's, and the bound row selects it) — trait review, live
  backend in the same PR. `WebviewSpec` does not reach a compat window: W2 builds it from
  `AppWindowCommand::CreateWindow` (D4), which derives `Copy` (`crates/keld-wv/src/engine.rs:92` at
  `457a9c3b`) and whose deferred form holds "CreateWindow's fields only" (`docs/specs/gh1188-windows-window-adapter.md:1082`).
  So these per-view values reach that path as new fields, which ends that `Copy` and changes
  `DeferredCreate`, or through a Host table keyed by `build`; T2a picks one with W2's owner.
- **Platform:** Windows only; macOS keeps #1155/KEL-142; Linux UNKNOWN.
- **Runtime seam:** `create` additionally registers `WebMessageReceived` identity and the
  document-created script inside the `GuardInstalled` mint, then navigates. One handler per
  WebView2 event and view: W1's `NavigationStarting` hold and generation bookkeeping, its
  `ContentLoading` epoch and its `SourceChanged` attribution run inside W3's registrations (W3
  owns the `SetCancel` decision: rule 1 and #1311 B-19's cancel in W3 T-2, rule 2's allow forms in
  W3 T-4; #1311 §6, §8), and its `ProcessFailed` kind dispatch inside the
  per-view handler W2 r16 D8 registers (`be9e9e56`); W1 adds no second registration. STA thread; renderer crash ≠ Host;
  handlers live for the WebView lifetime; manifest and policy snapshotted once (#1191 AC-1), the
  navigation policy as W3 T-4's one immutable per-view value (W3 §4.6 rule 2). W1's
  generation bookkeeping updates the fence synchronously inside those handlers (§4.4, §4.5).
- **Migration unit:** `WebView2Engine::create`, `WebviewSpec`, W2's `CreateWindow` path, `app_session` forwarder and fence,
  `@keld/electron` facade/transport, the `WindowRequest::Create` codec (`site`),
  `keld migrate`. No temporary adapter; no persisted
  state beyond the manifest. Compatibility fallback: not required.
