# GH-1182 Windows original application request round-trip acceptance

## Scope

The opt-in K8 Windows native test proves an application-owned `electron.request()`
using the original document preload and the existing authenticated KELD path.
It does not replace production session ownership or extend the public API.

The selected, graph-captured original page executes
`window.electron.request({action:"actual-original-request", value:17}, ...)`.
The original preload maintains the callback by `reqId`, sends
`ipcRenderer.send("rendererReq", message)`, and waits for `mainResp`.
The actual Bun primary, launched with the existing Runtime process facts,
imports the production Electron facade, installs `ipcMain.on("rendererReq")`,
validates the original sender and frame, and issues
`event.reply("mainResp", {reqId, data:"original-main-response"})`.

The existing Host validates the principal, verified channel grant, exact
original window and navigation generation, then routes the addressed reply
to the actual WebView2 document. Its preload invokes the original callback.
The document returns `requestAck` to the same real Bun listener. The Core
native observer verifies both renderer-to-Bun Preflight/Send completions, one
Host-to-native `mainResp` event, native Consumed and EventQuiesced, the
physical writer `EventReleased` receipt, and quiescent retained DATA.

## Negative controls

- The same visible Runtime attempt with a foreign reader-stop allocation
  fails the original role's native admission witness.
- A reply addressed to the previous document generation, and one addressed to a
  different WebView, each receive the canonical Host **Stale** disposition.
  The application adapter completes the bounded receipt without surfacing
  the disposition; the native oracle proves neither request creates another
  event or retains DATA. A fulfilled Promise is not evidence of delivery.
- The malformed `event.reply` topic fails local encoding with
  `KELD-IPC-003` before Host delivery.
- A syntactically valid but ungranted topic fails against the actual Host
  manifest with a typed `KELD-` refusal and no native event.
- The callback and `requestAck` each execute once. A duplicate callback
  produces a failed assertion.
- The public Electron `BrowserWindow.close()` requests an authenticated Host close.
  The app calls `preventDefault()` for a dirty document. The Host applies Veto.
  The original native window and document remain live after the close receipt.
  This case does not post a physical Tao `WM_CLOSE` message.

All original-window identity, stage-graph digests and launch process facts
come from the existing verified producers. The test mode cannot bypass
`KELD-CORE-037`, Runtime authentication, source recheck, channel grants,
or Window/native receipt admission.

## Fixture ownership

- `crates/keld-core/src/app_session/tests/fixtures/core_original_request_page.js`
- `crates/keld-core/src/app_session/tests/fixtures/core_original_request_preload.cjs`
- `crates/keld-core/src/app_session/tests/fixtures/core_original_request_role.ts`
- `crates/keld-core/src/app_session/tests/fixtures/core_original_request_tsconfig.json`

The TypeScript path map loads the checked-in packages in this independent
acceptance checkout with Bun's existing `--no-install`; it does not add a
second transport or supply session identity. The selected `OriginalFacts`
uses actual Windows platform observation and the retained verified graph.

## Run on the real Windows host

From the isolated checkout on a Windows qualification host, using the installed
Rust/Bun/WebView2 prerequisites:

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'target'
$env:RUSTFLAGS = '--cfg keld_core_native_renderer_main'
$env:KELD_TEST_WINDOWS_CORE_REQUEST_ROUNDTRIP = '1'
cargo test -p keld-core --features native-renderer-acceptance --test native_renderer_joint_main -- --ignored --exact actual_windows_core_original_route --nocapture --test-threads=1
```

Successful physical acceptance includes
`KELD_CORE_REQUEST_ROUNDTRIP_OBSERVED`,
`KELD_CORE_TERMINAL_FENCE_DONE`,
`KELD_CORE_REQUEST_ROUNDTRIP_DONE`, and the actual native UI, coordinator,
router, renderer dispatcher, and Runtime owner all returning `Ok(())`.
These lines are emitted only after the runtime and native physical work
satisfy the observer's assertions.
