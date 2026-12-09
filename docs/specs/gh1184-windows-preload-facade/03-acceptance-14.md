# GH-1184 acceptance criteria group 14

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-41 through AC-43

## 3. Acceptance criteria: source rows 40 to 42

### AC-41: Wrong credential, as route D can mean it (r16, [#540 comment 6544878084](https://github.com/gyldlab/keld/issues/540#issuecomment-6544878084), test 2, mapped by §10 Q-17; T4b)
- **Given:** Route D has one realm and one `document` nonce per document, so the reply's "wrong world credential" and "true recipient-world receipt" have no referent here (§2, §10 Q-1 (c)). This AC runs each case a second credential could stand for. AC-27's harness, two windows on one role. A fixture bridge build in window 1 holds delivery 1's
  `consumed` behind a latch after its post returned `S_OK`, so the record is charged and its native half is done, and only the receipt's own identity can decide. Cells, each before the latch opens: (a) window 2 posts `consumed` with **its own** current `document`, `delivery: 1` and disposition `consumed`, having received no delivery 1: a valid
  credential of another recipient, the shape of [comment 6392390082](https://github.com/gyldlab/keld/issues/540#issuecomment-6392390082)
- **When:** (b) an in-root iframe in window 1, given the current nonce by `window.postMessage` as in AC-3, posts the same envelope through its own `chrome.webview`; (c) window 1's page posts it with a `document` not byte-equal to the current one, and, in a separate run where window 1 is document B after A and the held delivery is B's, the replay
  hook delivers it carrying A's nonce; (d) a separate run with no `event` outstanding and window 1's message 1 held behind AC-27's latch: the page posts `consumed` with `delivery: 1`, a wrong-direction receipt on a number the `send` ledger holds. Then the latch opens and the true receipt arrives
- **Then:** (a)–(c) Release 0, REPLY 0, event-record high-water 1 and no second `event` until the genuine `consumed`, which releases once and gives one REPLY. (d) No release and no `send-result` for message 1 before the latch opens, then exactly one of each. A `consumed` the page posts with the current nonce from the recipient document is not a
  wrong credential on route D: it is the credential, and rule 4's native half and AC-30 (f1)–(f4) bound it. No Host rule can separate page from bridge inside one document (AC-30 (f2)). These are Windows route D's negatives; AC-41 does not prove two-world isolation (r17, review decision 2).
- **Negative control:**
  - **Single fault:**
    - Key the release by role and delivery, without the recorded document
    - (that comment's mutant, in its route-D form). register the handler on `Frame2` too
    - . skip step 2 for `consumed`
    - . drop the direction from the ledger key
  - **At-risk precondition:**
    - Case (a): the two-window fixture holds delivery 1's genuine receipt.
    - Case (b): the frame-post fixture runs while the original delivery remains outstanding.
    - Case (c): the wrong-document and previous-document receipt cells run before the latch opens.
    - Case (d): the wrong-direction fixture has a held send and no outstanding event.
  - **Expected RED:**
    - (a) releases window 1's record before the latch opens → → RED
    - (b) releases it → → RED
    - (c) releases it → → RED
    - (d)'s release counter reads 1 before the latch opens → → RED Source note: .

### AC-42: The page intercepts a facade call (r16, [#540 comment 6544878084](https://github.com/gyldlab/keld/issues/540#issuecomment-6544878084), test 3, §10 Q-18; T4b)
- **Given:** AC-27's harness
- **When:** `el:a` and `el:b` granted, `el:c` not, with `ipcMain.on('a')`, `on('b')` and `on('c')`. The preload exposes `api.doA` and `api.doB`, fixed pass-throughs. At first inline the page builds its own wrapper, `const app = { doA: () => {}, doB: api.doB }`, and its code calls `app.doA()`, which returns without entering the preload. This needs
  nothing from the exposed key. Separately the page tries to replace `window.api` (divergence 7), and the receipt records whether that took effect; AC-1 freezes the object, and no cell depends on the key. Cells: (a) swallow: `app.doA()`, then `app.doB()`; (b) substitute: the wrapper swallows `doA` and posts a raw `send` on `c`; (c) carry to a
  later document: the wrapper posts a raw `send` on `a`, the held-admission hook of AC-33 holds it, the application's `loadURL` commits B, release; (d) pending credit: two windows on one role, window 1's `send('a')` held behind AC-27's latch, window 2's wrapper posts 8 raw `send`s on `a`, each with a fresh number. After each cell `app.doB()` is
  called once ((c): in B; (d): after the latch opens).
- **Then:** (a) For `doA`: 0 posts on the AC-26 recorder, 0 `a` handler entries, 0 `send-result`, no `event`, no facade callback, no reservation. (b) One `send-result`, `refused`, `KELD-GUARD003`, 0 `c` handler entries. (c) 0 handler entries, 0 writes on any link, B's raw counter for anything carrying A's `document` reads 0. (d) Each raw `send`
  gets one `send-result`, `refused`, `KELD-WV-011`; reservation high-water 1 across the role. In every cell the follow-up `doB` reaches `on('b')` once and nothing the framework emits reports success for the swallowed call: no `send-result` the Host did not produce from an admitted record (no Host-forged terminal), no post replayed after the cell
  (the AC-26 recorder's post log and the Host's admission log agree). After the follow-up finishes, the current outstanding reservation count returns to its pre-cell baseline. Each charge is released once or retired with its role (bounded charge and retirement; r17, §10 Q-18). The reservation high-water remains a separate capacity bound and does
  not decrease on release. The receipt records whether deliberate page suppression is outside the first-proof availability claim (§10 Q-18).
- **Negative control:**
  - **Single fault:**
    - (a) has no Host mutant: the swallowed call reaches no Keld code, so no Host rule decides it. Its control is on the oracle: remove the wrapper
    - , which proves the counters can move. remove the Host literal-grant step
    - . omit every fence comparison (the first, the one inside `on_allow` and the denial's), as in AC-33
    - (if #540's `DocumentRetired` watermark hides that flip on device, AC-33's pure interleaving decides it). Removing only the comparison inside `on_allow` is not this control: (c)'s hold ends before the first comparison, which already refuses the stale message; AC-33(i2) separately tests that removal. key the DATA ledger per document
  - **At-risk precondition:**
    - Case (a): the wrapper suppresses doA and the independent handler counter is recorded.
    - Case (b): the source's ungranted-channel fixture records the handler counter.
    - Case (c): the held-admission fixture crosses the document transition; the source names AC-33's pure fallback.
    - Case (d): the two-window fixture keeps the first reservation outstanding.
  - **Expected RED:**
    - the `a` handler counter reads 1 where the baseline reads 0 → → RED
    - (b)'s `c` handler counter reads 1 → → RED
    - (c)'s post reaches the old role's handler → → RED
    - (d)'s high-water reads 2 → → RED Source note: .

### AC-43: Output-table control (r16, [#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045), control 1; T-5; the writer's census needs GH-497 T-2)
- **Given:** §4.8's decision table held as a data fixture, and the writer's key census over a generated tree, on GH-497 M04's own mapping check
- **When:** Run GH-497 M04's mapping check over the table fixture and the writer's key census over the generated tree.
- **Then:** Every key the writer emits has a row reading WRITTEN, with a real reader, an owner and a consumer test; every other row reads NOT WRITTEN or BLOCKED and the report prints its reason. `windows.<w>.preload` and `web` each have an explicit row. Until the GH-497 owner records a row, no route-D key reads WRITTEN.
- **Negative control:**
  - **Single fault:**
    - Delete one row's owner
    - . the writer emits an invented key with no row (`windows.<w>.preloadPath`)
    - . mark a row WRITTEN with no live reader
  - **At-risk precondition:**
    - The decision-table fixture includes a row that requires an owner.
    - The writer's output census is checked against the table.
    - The table fixture checks each WRITTEN row for a live reader.
  - **Expected RED:**
    - the mapping check fails → → RED
    - the census fails → → RED
    - the check fails → → RED Source note: .
