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
The page callback validates the exact nontrivial response and writes a DOM receipt.
The selected original preload checks that shared DOM receipt after calling it.
A missing or wrong callback throws; the native consumer reports `Refused`.
Core verifies one renderer-to-Bun Preflight/Send, one Host-to-native `mainResp`,
native Consumed and EventQuiesced, the physical writer `EventReleased` receipt,
and quiescent retained DATA.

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
- The page callback writes the exact shared DOM receipt before native Consumed.
  A temporary wrong-receipt mutation returns `Refused(KELD-COMPAT-103)`.
  The physical process exits 101. Restoring the source returns the positive receipt.
- A separate Windows process selects the one `Keld` top-level HWND of the
  actual Host PID. It calls `PostMessageW(WM_CLOSE)` on that HWND.
  Tao logs `CLOSE_DISPATCHED` before it sends
  `AppWindowEvent::WindowCloseRequested`.
  The real Electron facade receives `close` and calls `preventDefault()`.
  The Host applies Veto; the exact HWND, original document and facade remain live.
  The fixture does not call `BrowserWindow.close()` for this physical test.
- A temporary negative-control mutation skips the real `PostMessageW` call.
  Tao emits no `CLOSE_DISPATCHED` fact. The Bun listener times out with
  `physical Tao CloseRequested was absent`; the native test exits 101.
  The mutation is restored before the positive run.

All original-window identity, stage-graph digests and launch process facts
come from the existing verified producers. The test mode cannot bypass
`KELD-CORE-037`, Runtime authentication, source recheck, channel grants,
or Window/native receipt admission.

## Bounded writer capacity finding

The earlier page callback sent `requestAck` immediately during `mainResp`.
The second native Send intermittently returned `Refused(KELD-IPC-005)`:
`guarded call capacity is exhausted` (physical attempt 2, `request=2`).
The immediate refusal comes from `compat_router/send.rs` on
`PrimaryWriter::try_reserve_value` `Full`.
The writer has one VALUE position (`primary_writer/queue.rs` `0..1`).
The previous response can still own that position during the second Send.

That second Send was only a test acknowledgement. The test now verifies the
original callback through the shared DOM and the actual native Consumed receipt.
It exercises the same authenticated production route without another VALUE call.
No queue limit, Guard grant or runtime admission behavior changed.

## Fixture ownership

- `crates/keld-core/src/app_session/tests/fixtures/core_original_request_page.js`
- `crates/keld-core/src/app_session/tests/fixtures/core_original_request_preload.cjs`
- `crates/keld-core/src/app_session/tests/fixtures/core_original_request_role.ts`
- `crates/keld-core/src/app_session/tests/fixtures/core_original_request_tsconfig.json`
- `crates/keld-core/src/app_session/tests/fixtures/core_original_request_wm_close.ps1`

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
$env:KELD_TEST_WINDOWS_T2_OBSERVE = '1'
cargo test -p keld-core --features native-renderer-acceptance --test native_renderer_joint_main -- --ignored --exact actual_windows_core_original_route --nocapture --test-threads=1
```

Successful physical acceptance includes
`CLOSE_DISPATCHED`, `KELD_WM_CLOSE_POSTED`,
`KELD_WM_CLOSE_RETAINED`, `KELD_CORE_REQUEST_ROUNDTRIP_OBSERVED`,
`KELD_CORE_TERMINAL_FENCE_DONE`,
`KELD_CORE_REQUEST_ROUNDTRIP_DONE`, and the actual native UI, coordinator,
router, renderer dispatcher, and Runtime owner all returning `Ok(())`.
These lines are emitted only after the runtime and native physical work
satisfy the observer's assertions.

## Recorded K8 evidence (24 November 2026)

- Original capacity RED: `SendResult request=2` returned
  `Refused(KELD-IPC-005, guarded call capacity is exhausted)`.
  The original two-send fixture failed before clean disposal.
- Callback mutation RED: the page wrote an incorrect DOM receipt.
  Native returned `Refused(KELD-COMPAT-103)`; process exit was 101.
- WM_CLOSE mutation RED: the helper omitted `PostMessageW` at runtime.
  No Tao `CLOSE_DISPATCHED` occurred. The callback was absent; exit was 101.
- Corrected physical path: actual Tao `CLOSE_DISPATCHED`, Win32 post and
  post-Veto `IsWindow` reported the same numeric HWND.
  The Host, renderer, Runtime, coordinator and native engine returned `Ok(())`.
- Eight consecutive complete physical runs returned exit 0.
  Each compared those three HWND values and required clean owner disposal.

The test uses a real Windows development graph. Installed, signed Windows
release acceptance remains a separate release criterion.
