# GH-1184 acceptance criteria group 9

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-26 through AC-28

## 3. Acceptance criteria: source rows 25 to 27

### AC-26: One wire grammar and carriage: #540 CompatV2 over WebMessage strings (r9, 0monish 4425538690; r11, §10 Q-1(a); T-2)
- **Given:** T-2's **actual** injected bridge text (§4.3) runs in a qualified document against the **actual** `keld-wv` `decode_wv_link` in CompatV2 mode behind §4.4's admission path (top-level `WebMessageReceived`, `TryGetWebMessageAsString`, strict bounded UTF-16→UTF-8), with the KEL-142 floor (`window.keld.invoke` on Echo channel `1`). A
  recorder in the bridge logs its listener installation, every post and every inbound message in the renderer
- **When:** the Host counts decoded envelopes, `bind` receipts, `bound` posts and Echo calls. Fixture vectors (WebMessage STRING literals, ASCII byte counts, no outer JSON string wrapper at the decoder; appended to #1122 §7.1, §7): `bind`, 21 bytes, `{"v":2,"kind":"bind"}`; `bound`, 174 bytes,
  `{"v":2,"kind":"bound","document":"0123456789abcdef0123456789abcdef","limits":{"payload_bytes":4096,"channel_utf8_bytes":256,"send_records":1,"event_records":1},"ready":false}`
- **Then:** Observed in the renderer and at the Host (the order's own cells are AC-29): the listener is installed before the first post; the first post is byte-equal to the 21-byte `bind` vector; the first inbound message is the one `bound` the Host posted after decoding that `bind`, whose `document` is the current epoch (32 lowercase hex
  characters); in pure Rust the Host's `bound` encoder, given the fixture document and `ready: false`, emits the 174-byte `bound` vector byte for byte, and `decode_wv_link` decodes the `bind` vector to exactly one `Bind`. "`bound` may arrive before `bind`" is not a success oracle (§10 Q-1(b)). one floor `invoke` posts one v2 `invoke`, receives
  one `invoke-result` and resolves; the next floor `invoke` is issued only after that `invoke-result`. Separately, raw page posts carrying the current epoch — `{"v":2,"kind":"hello",…}` (r8's kind name in a v2 envelope), a v1 `invoke` on channel `1`, a v2 `send` whose `payload` is a base64url string, a v2 envelope of kind `epoch`, the `bound`
  vector carrying the current `document` (wrong direction), a v2 `send` with a duplicated `document` field, and a non-string `chrome.webview.postMessage({"v":2,"kind":"invoke",…})` object (`TryGetWebMessageAsString` fails) — are each refused, by the carriage step or by `decode_wv_link`, with a typed reason; for them the decoded-envelope,
  `bind`-receipt and Echo counters stay 0, and a floor `invoke` after each still resolves.
- **Negative control:**
  - **Single fault:**
    - Endpoint admits v1 (a LegacyV1 fallback)
    - . the decoder also accepts a base64url string payload
    - . the decoder admits an unknown kind
    - . the decoder aliases `hello` to `bind`
    - (the LegacyV1 mutant flips neither cell: both are v2 envelopes whose kinds lie outside #540's closed union, and a v1 decoder refuses unknown kinds too, `wv_link.rs:195`). run r8's v1 bridge text
    - (fails first). read `get_WebMessageAsJson` instead of `TryGetWebMessageAsString`
    - . the decoder accepts native-to-renderer kinds from the renderer
    - . the decoder lets a duplicated key overwrite the first
  - **At-risk precondition:**
    - The existing AC-26 wrong-version vector exercises decoder version selection.
    - The existing payload-type vector exercises the decoder's payload contract.
    - The existing unknown-kind vector exercises the closed union.
    - The existing hello vector exercises the bind receipt counter.
    - The actual bridge/decoder fixture exercises their version agreement.
    - The actual string-carriage fixture exercises the WebMessage extraction step.
    - The existing wrong-direction vector exercises direction validation.
    - The existing duplicate-key vector exercises key uniqueness.
  - **Expected RED:**
    - the v1 `invoke` reaches the Echo handler → → RED
    - the decoded-envelope counter counts that `send` → → RED
    - the v2 `epoch` post is counted as decoded → → RED
    - the v2 `hello` post is counted as a `bind` receipt → → RED
    - `decode_wv_link` refuses every post and the floor `invoke` never resolves → → RED
    - every string post reaches the decoder in its JSON-quoted form and is refused, so the bridge's `bind` is never answered and the floor `invoke` never resolves → → RED
    - the page-posted `bound` vector is counted as decoded → → RED
    - the duplicated-`document` `send` is counted as decoded → → RED Source note: .

### AC-27: Facade send trace, dispatch kind and role capacity (r9; r11, §10 Q-1(d); T-4)
- **Given:** T-2's bridge and admission path, T-3's forwarder and T-4's facade
- **When:** `el:a` and `el:x` granted, `el:danger` not. Bun runs #466's `ipcMain` listener registry (`on`/`once`; #1122 §5) and #547's separate invoke-handler registry (`handle`; #466 puts `handle/handleOnce/removeHandler` out of scope as F04-T14, which #547 owns), with `ipcMain.on('a')` (its listener sends one event on `a` back),
  `ipcMain.on('x')` **and** `ipcMain.handle('x')`, and only `ipcMain.handle('danger')`; each listener and handler has its own counter. The page calls exposures that use `ipcRenderer.send`; the recorder of AC-26 logs the renderer side. Fixture vectors (appended to #1122 §7.1, §7): `send`, 123 bytes,
  `{"v":2,"kind":"send","document":"0123456789abcdef0123456789abcdef","message":1,"channel":"rendererReq","payload":[0,1,255]}`; `consumed`, 120 bytes, `{"v":2,"kind":"consumed","document":"0123456789abcdef0123456789abcdef","delivery":1,"disposition":{"status":"consumed"}}`. Cross-window cell: two windows of one application on one authenticated
  Bun role, both granted `el:a`; `on('a')`'s completion for window 1's send is held behind a test latch, so its `send-result` is not yet posted. Restart cell (r12, 0monish 4428451737), in two runs, because a `send` and a floor `invoke` share the role's one DATA record, so one held would refuse the other busy (#1122 `d9211a96`
  `docs/specs/gh540-compat-ipc.md:369@ffd6d16811d684305abd3c17fdbf5c868965ede1`, `:486`): window 1 posts message 1 (`send('a')`) with `on('a')`'s completion held behind the test latch, and separately a floor `invoke` behind the reply latch, so no result is posted; the harness terminates the Bun role process (a `profile-test-hooks` process termination); the Host records the old role's
  quiescence under #540 §4.9 (old queued, active and continuation counters 0) without posting message 1's `send-result`; the supervisor's successor role becomes ready. Throwing-listener cell (r12, 0monish 4428451744): the preload registers `ipcRenderer.on('a', () => { throw Error('boom') })`, the page counts `window` `error` events, and two
  `send('a')` calls, each after the previous `send-result`, make `on('a')` send two events
- **Then:** Pure Rust: the bridge's builders emit, and `decode_wv_link` decodes to exactly one variant, the 123-byte `send` and 120-byte `consumed` vectors byte for byte. Observed in the renderer, per direction only (#1122 AC-8 promises admission order per document and direction, no cross-direction order). Outbound: `bind`, `send` (message 1,
  channel `a`), one `consumed` for delivery 1. Inbound: `bound` (answering the `bind`), then `send-result` for message 1 and `event` delivery 1 in either order. The `on('a')` listener fires once; the #540 ledger counter records the one `consumed`. A page `send('a')` made while message 1 is outstanding is a dropped call (divergence 11): it returns
  `undefined`, emits exactly one typed local `recordBusy` diagnostic, posts no v2 `send`, runs no Bun handler and consumes no credit; the next one, issued after message 1's `send-result` (`bound.limits.send_records` is 1), is posted as message 2. A `bound` with `ready: false` (the fixture holds the Bun route not ready behind a test latch when the
  document commits) makes calls refuse not-ready with no post until `route-state: ready`; `route-state: retired` makes them refuse not-ready again. `send('x')`: the `on('x')` counter is 1 and the `handle('x')` counter is 0. `send('danger')` from the exposure, and a raw v2 `send` for `danger` with the current epoch: both `KELD-GUARD003`, every
  `danger` counter 0. AC-13's r8 exposures (`sendToHost`, `sendSync`-only, `invoke`-only) produce zero Bun calls. Cross-window: while window 1's message 1 is outstanding, window 2's bridge is locally free (its `outstanding` bit is false) and posts its `send('a')`; the Host/role ledger (#540 §4.8: one DATA record per direction across the role)
  refuses that reservation: the `on('a')` counter stays 1, window 2's bridge receives that message's `send-result` with disposition `refused`, code `KELD-WV-011` (#540's busy row, #1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:603@ffd6d16811d684305abd3c17fdbf5c868965ede1`, §4.4), emits one typed local diagnostic and clears `outstanding`, and window 2's page sees no throw; after window
  1's `send-result` window 2's next `send('a')` is admitted once. Restart: the bridge receives `route-state: retired` and no `send-result` for message 1; it emits exactly one outcome-unknown diagnostic, posts nothing, replays nothing and refunds nothing (message 1's ledger charge is released by the Host at quiescence, never by the bridge); the
  floor `invoke` rejects with the typed local `routeRetired` error; a `send('a')` while retired is refused not-ready with no post; after the successor's `route-state: ready` a fresh `send('a')` is posted once as message 2 and admitted exactly once under the ledger's record (the `on('a')` counter rises by 1), and a floor `invoke` resolves.
  Throwing listener: per event the listener runs once, the page's `error` counter rises by 1 with message `boom`, and the bridge posts exactly one `consumed` for that delivery with disposition `consumed` (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:317@ffd6d16811d684305abd3c17fdbf5c868965ede1`); after both events the ledger's release counter is 2 and no event record stays charged.
  Refused send: after `send('danger')`'s `KELD-GUARD003` the bridge receives that message's `send-result` with the `refused` disposition, and the next `send('a')` is posted.
- **Negative control:**
  - **Single fault:**
    - Merge #547's invoke-handler registry into #466's listener registry, so a `send` also reaches `handle` handlers (the case #466's registry-separation negative names)
    - . the bridge skips its `outstanding` check
    - . the bridge never clears its outstanding record on `send-result`
    - . the bridge ignores `bound.ready`
    - . the bridge drops the `consumed`
    - . the Host keys the DATA ledger per document instead of per role (a per-window quota)
    - . Separately (restart), the bridge clears `outstanding` only on `send-result`
    - . Separately (throwing listener), post `consumed` only after a normal return from the emitter
    - . swallow the listener's exception
    - . the Host posts no `send-result` for a `send` it refused at the grant step
    - . the Host refuses the role-quota reservation without a `send-result`
  - **At-risk precondition:**
    - The dispatch-kind fixture has distinct listener and invoke-handler counters.
    - The message-1 completion is held while the second call is attempted.
    - The next call follows the first send-result.
    - The route is held not ready at document commit.
    - The event-delivery fixture counts the consumption receipt.
    - The two-window fixture holds the first role reservation.
    - The restart fixture holds the first result across role retirement and successor readiness.
    - The throwing-listener fixture checks receipt and release counts.
    - The throwing-listener fixture observes the page error counter.
    - The refused-send fixture checks that the following granted call can post.
    - The cross-window quota fixture checks the following call after the first result.
  - **Expected RED:**
    - the `handle('x')` counter is 1 → → RED
    - the early second `send('a')` is posted → → RED
    - message 2 is never posted → → RED
    - a post appears before `route-state: ready` → → RED
    - the ledger counter stays 0 → → RED
    - window 2's `send('a')` reaches `on('a')` while window 1's is outstanding (counter 2) → → RED
    - after the successor's `ready`, `send('a')` is a local `recordBusy` and no message-2 post appears: permanently busy while ready → → RED
    - the first delivery gets no `consumed`, the release counter stays 0 and the second event is not posted while the record stays charged → → RED
    - the page's `error` counter stays 0 → → RED
    - the next `send('a')` is a local `recordBusy` → → RED
    - window 2's next `send('a')` is a local `recordBusy` → → RED Source note: .

### AC-28: Process-failure split (r10, 0monish 4427055014; T-2)
- **Given:** A compat window holds a current epoch and one floor `invoke` reply due (T-2's floor bridge). (a) The harness terminates the window's main-frame renderer process
- **When:** (b) in a separate run it terminates the browser process (the pid W2's D16 `REBIND` line names); both mechanisms are T-2's `profile-test-hooks` fixtures. The harness records `ProcessFailedKind`, every navigation event, every engine call the Host makes per controller, the Echo handler counter and how the session ends
- **Then:** (a) `RENDER_PROCESS_EXITED`: the old epoch is revoked and 0 stale posts are issued; `onLoss: reload-entry` makes exactly one trusted load on the same surviving control (for `file:`, W3's header navigation, so only in W3's header-proven mode) and `onLoss` count is 1; a new `ContentLoading` mints a new epoch, which the new document
  receives in the `bound` answering its `bind` (AC-29 (h)); a floor `invoke` after it reaches the Echo handler once (a real reload). The runtime replaces the crashed frame's content with an error page (Microsoft, §4.5); whether that raises navigation events, and in which order against the trusted load, is UNKNOWN, so the receipt records every
  navigation event between the `ProcessFailed` and the new epoch, and a second `onLoss` for one exit is RED. (b) `BROWSER_PROCESS_EXITED`: every epoch is revoked; after the failure there are zero `Navigate`, `Reload` or other engine calls on the closed controller; the session ends exactly once with W2's `AbnormalExit` terminal (`KELD-WV-009`).
  The order of `ProcessFailed` and `BrowserProcessExited` is not guaranteed, so the receipt records which came first: `ProcessFailed` first latches the terminal at the loop's next `poll` under #1280 r16 D8 (`be9e9e56`), the receipt first latches it as on main, and the later event changes nothing. Zero Echo handler entries follow (defence in
  depth: a dead browser delivers no post).
- **Negative control:**
  - **Single fault:**
    - Apply `onLoss` after a browser exit (the r9 rule)
    - whenever `ProcessFailed` reaches W1 before the session ends; the runtime picks that order and no hook forces it, so this cell is a positive control, not the decider: AC-24 case 14 decides the rule. treat a renderer exit as a browser exit
  - **At-risk precondition:**
    - Case (b): the browser-failure fixture records engine calls; AC-24 case 14 decides the relevant ordering.
    - Case (a): the renderer-failure fixture uses the stated reload-entry recovery policy.
  - **Expected RED:**
    - a Host navigation call on the closed controller is recorded → → RED
    - (a) records no trusted load and `onLoss` count 0 → → RED Source note: (W2's latch reads the kind itself, so the session need not end).
