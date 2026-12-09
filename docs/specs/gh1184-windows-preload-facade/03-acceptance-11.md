# GH-1184 acceptance criteria group 11

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-32 through AC-34

## 3. Acceptance criteria: source rows 31 to 33

### AC-32: Main-code binding (r13, 0monish 4429155174; r14, 0monish 4429800825; golden half T-5, Host half T-3, device half T-6)
- **Given:** One preload `save: (path) => send('save', path)` (flagged (a), truncated) with a site attestation for main code digest m₁. v1 main: `ipcMain.on('save', (_e, path) => save(path))`, set digest m₁. v2 main: `(_e, path, overwrite = false) => save(path, overwrite)`, set digest m₂, preload bytes unchanged. Cells: (a) v2 packaged with the v1 manifest
- **When:** (b) `keld migrate` re-run on v2 with no re-attestation; (c) the manifest of (b) with `channels` kept at `["el:save"]` (T-3 fixture manifest; T-6 on device), and a raw v2 `send` on `save` carrying `[path, true]`; (d) the developer re-attests for m₂; (e) pure: one byte changes in a main helper module, in a renderer bundle, in an input
  with no script extension (`handler.dat`), in a declared preload and in `keld.permissions.jsonc`; two listings of one set in different orders; `keld migrate` run twice over one unchanged tree; (f) two windows: A's preload is the one above, attested for m₁; B's declared preload exposes nothing and exports `honorOverwrite`, which v1 main imports
  (`ipcMain.on('save', (_e, path, o) => save(path, honorOverwrite(o)))`) and which returns `false` at m₁. Editing only B makes it return `o` (set digest m₂; A's preload and every main source unchanged). (f1) Positive control, B not edited: a raw v2 `send` on `save` carrying `[path, true]`. (f2) The edited tree packaged with the old manifest, only
  B's `preload.digest` and `verdict.digest` updated to its new bytes, so B's own digest check decides nothing. (f3) `keld migrate` re-run on the edited tree with no re-attestation, then that manifest with A's `channels` kept at `["el:save"]` (T-3 fixture manifest; T-6 on device, as (c)) and the same raw `send`. (f4) The developer re-attests A for
  m₂
- **Then:** (a) A release build recomputes m₂ ≠ `verdict.mainDigest` and refuses to package W with a typed error (T-5, at KEL-19's build). (b) `verdict.mainDigest` is m₂, `attestation.mainDigest` stays m₁, `channels` is `[]` and the report lists every site for review. (c) The Host loads W with `channels: []` and a typed error whose fix is to
  re-attest; the raw `send` is refused, the `save` handler counter and the protected overwrite counter read 0. (d) W is granted exactly `el:save`, the exposed `save` runs one handler; a raw `send` with `overwrite` then reaches it, which is what the renewed attestation asserts is safe (the residual of §4.8), recorded, not a pass. (e) The helper,
  the renderer bundle, `handler.dat` and the declared preload each change `mainDigest`; `keld.permissions.jsonc` does not; neither the order nor the second run does. (f1) A has `el:save`; one handler entry, protected overwrite counter 0. (f2) The recompute reads m₂ ≠ A's `verdict.mainDigest` and refuses to package A with a typed error. (f3) A's
  `verdict.mainDigest` is m₂, its `attestation.mainDigest` stays m₁, `keld migrate` writes `channels: []` and lists A's sites; with `channels` kept, the Host loads A with `channels: []` and a typed re-attest error, and the handler and overwrite counters read 0. A's `preload.digest` never moved. (f4) A is granted exactly `el:save` again and the
  raw `send` reaches the overwrite: the residual of (d), recorded, not a pass.
- **Negative control:**
  - **Single fault:**
    - The one currency predicate checks only the preload digest
    - . drop the main comparison from the release recompute
    - . `keld migrate` writes `attestation.mainDigest` by itself
    - . hash only the main entry file
    - . filter the set by file extension
    - . keep `keld.permissions.jsonc` in the set
    - . exclude declared preloads from the set (the r13 rule)
  - **At-risk precondition:**
    - Case (c): the changed main-code fixture is evaluated against the previous attestation.
    - Case (a): release packaging evaluates the changed main code.
    - Case (b): migration runs without a new developer attestation.
    - Case (e): the input census includes the main helper.
    - Case (e): the input census includes handler.dat.
    - Case (e): migration runs twice on the unchanged source tree.
    - Cases (e) and (f): a declared preload changes while the other input identities are preserved.
  - **Expected RED:**
    - in (c) W keeps `el:save` and the raw `send` causes the protected overwrite (counter 1) → → RED
    - (a) is packaged → → RED
    - (b)'s window is granted with no developer act → → RED
    - (e)'s helper change leaves `mainDigest` equal → → RED
    - (e)'s `handler.dat` change leaves `mainDigest` equal → → RED
    - (e)'s second run yields a different digest → → RED
    - (e)'s preload change leaves `mainDigest` equal, and in (f) A stays attested: (f2) is packaged and (f3)'s raw `send` causes the protected overwrite (counter 1) → → RED Source note: .

### AC-33: Final admission fence (r13, 0monish 4429155178; floor cells T-2, `send` cells T-3, (h) T-4)
- **Given:** A granted route (T-2: the floor `invoke` on Echo channel `1`
- **When:** T-3: `el:a`, with `el:danger` ungranted). A `profile-test-hooks` hold keeps an accepted message in Core's queue after `on_web_message` returned and before the fence. Independent counters: writes on the original and on the successor app link, each role's Bun handler, fence admissions and Guard evaluations, plus the next document's raw
  `message` listener. Cells: (a) positive: hold and release with document and role unchanged; (b) commit: hold A's message, the application's `loadURL` of the entry commits B, release; (c) role: hold, terminate the Bun role, start the successor, wait until the successor's main reports its `on('a')` registered (floor: its Echo handler; that
  report, not `route-state: ready`: #540 withholds readiness until old queued work is gone), release; (d) order, T-3: hold `send('danger')` and proceed as (b); (e) late observation: the message passes the fence, its write completes, then B commits before the Bun handler returns; (f) pure Rust: the final FIFO stub answers `Full`, and separately
  `Disconnected`; (g) raw posts with the current epoch: a `send` while AC-27's latch holds the route not ready with the role's handler registered, a `send` reusing an admitted `message` after its `send-result`, a second `invoke` while the first is held behind the reply latch, and, from T-3, a floor `invoke` while a `send` is held behind AC-27's
  latch, the two sharing the role's one DATA record; (h) outbound: main's `event` from the old role is held, the role retires, the hold is released; (i) pure Rust (r17, the r16 review's decision 3), four interleavings with barriers around both comparisons and inside the stub evaluator, each with independent zero-write counters on the original and
  successor links, a Guard-evaluation counter and a terminal recorder: (i1) revocation before Allow, committed before the first comparison; (i2) revocation in the gap, committed after the first comparison released the fence and before the Allow callback enters it, that is during `dispatch_privileged`; (i3) grant denial, once with a revocation
  committed during the evaluator and once without; (i4) already admitted, the revocation committed after the transaction's `try_send`, with a further barrier between the deciding comparison and `try_send`, at which the baseline's revocation waits on the fence; (i1) and (i2) each run once with a document revocation and once with a role retirement
- **Then:** (a) One fence admission, one write on the original link, one handler entry, one terminal. (b) 0 writes on any link, 0 handlers, 0 Guard evaluations; the `send` ledger records the `stale` terminal (floor: no terminal form, §4.4) and A's reservation is released once; B's raw counter for anything carrying A's `document` reads 0; B's own
  message is then admitted once. (c) 0 writes on either link, 0 handlers on either role; the live document gets one `send-result` with disposition `route-retired`, certainty `not-dispatched` (floor: one `invoke-result` error, ignored if the bridge already settled at `route-state: retired`, §4.3); the charge follows #540 §4.9; after `route-state:
  ready` a fresh message is admitted once on the successor. (d) The `stale` terminal, no `KELD-GUARD003`, 0 Guard evaluations (#1191 §4.4 step 2). (e) One handler entry on the original role, a G₁ effect only; nothing is rolled back, and B sees 0 posts for it. (f) `Full`: no write; `refused`, `KELD-WV-011`; the reservation is released once.
  `Disconnected`: no write; `route-retired`, `not-dispatched`; the reservation is released once; no successor write. (g) Each is refused before any queue: the reused `message` at step 3a with no post (`Refusal::UsedSequence` 1, r17), the others at capture with §4.4's terminal: 0 queue entries, 0 handlers. (h) 0 posts of that `event`. (i1) 0 Guard
  evaluations, 0 writes on either link, and the stale (document) or `route-retired`, `not-dispatched` (role) terminal. (i2) 1 Guard evaluation, 0 writes on either link, the same terminal. (i3) With the revocation: 0 writes and that terminal, never `KELD-GUARD003`; without it: `KELD-GUARD003`, 0 writes. (i4) 1 write on the original link, 0 on the
  successor, and the admitted path's terminal (Bun's, or `outcome-unknown` if the link then fails), never `stale` or `not-dispatched`; at the further barrier the recorder shows the revocation committed after the write.
- **Negative control:**
  - **Single fault:**
    - Omit every fence comparison (the first, the one inside `on_allow` and the denial's; r17r: "the final comparison" named the second alone, which (b) cannot see)
    - (in (c) it can only try the dead original link, so (i1)'s role run decides that cell: write counter 1). compare only `G`
    - . compare only the role
    - . drop the comparison before Guard
    - . select a denial's terminal without its comparison
    - . retarget a role mismatch to the live link
    - . capture the role at dequeue instead of at admission
    - . leave the fence after the deciding comparison and before `try_send`
    - . trust the bridge's `ready` bit, with no check at capture
    - . skip step 3a
    - . reserve only for `send`
    - (a second `invoke` during a held one shows it too, now that r17 dropped the busy-while-live capture rule). check only the document at rule 1
    - . answer `Disconnected` as `Full`
    - . If #540's `DocumentRetired` watermark hides (b)'s flip on device, that cell is defence in depth and the pure `wv2_admission_fence` interleaving, which has no such layer, decides the rule. for a `send`, keep the first comparison and drop the one inside `on_allow`
    - ((b) cannot decide this one for a `send`: its hold ends before the first comparison, which refuses it). recompare after `try_send` and report a revocation that came later as `stale`
  - **At-risk precondition:**
    - Case (b) and the role-run control named in the source: the held message crosses revocation.
    - Cases (i1) and (i2): the role-retirement interleavings use the independent FIFO counters.
    - Case (b): document commit occurs before held admission resumes.
    - Cases (d) and (i1): independent Guard-evaluation counters are available.
    - Case (i3): revocation occurs during the stub evaluator.
    - Case (c): the held message crosses role retirement.
    - Case (c): role capture precedes the successor's registration.
    - Case (i4): the further barrier records the relative order of revocation and write.
    - Case (g): the role is held not ready while its handler is registered.
    - Case (g): the sequence-reuse cell records handler entries.
    - Case (g): the DATA reservation is held across the additional call.
    - Case (h): the old role's event is held until retirement.
    - Case (f): the FIFO stub returns the stated disconnected disposition.
    - Case (i2): the stub records the original-link write count across the second comparison.
    - Case (i4): the terminal recorder observes a revocation after the completed write.
  - **Expected RED:**
    - (b) reaches the old role's handler → → RED
    - in (i1)'s and (i2)'s role-retirement runs the comparisons pass and the stub original FIFO takes the frame (write counter 1) → → RED
    - (b) reaches the handler → → RED
    - (d)'s and (i1)'s Guard counters read 1 → → RED
    - in (i3) a revocation wins during the evaluator and the terminal is `KELD-GUARD003` → → RED
    - (c) writes on the successor link → → RED
    - (c)'s ticket names the successor, the comparison passes and the successor is entered → → RED
    - at (i4)'s further barrier the revocation commits first and the original-link write follows it (the recorder's order) → → RED
    - (g)'s raw `send` reaches the handler → → RED
    - (g)'s reused `message` runs a second handler entry → → RED
    - (g)'s `invoke` during the held `send` reaches Echo → → RED
    - (h) posts the old role's `event` → → RED
    - (f) reports `refused` → → RED
    - (i2)'s original-link write counter reads 1 → → RED
    - (i4)'s terminal reads `stale` while its write counter reads 1 → → RED Source note: .

### AC-34: Event decode before dispatch (r13, 0monish 4429155182; T-4)
- **Given:** AC-27's harness. A Bun fixture issues #540's `Deliver` with payload bytes `[255]`, past #1190's encoder (the Host treats them as opaque, `gh540-compat-ipc.md:195`), so a syntactically valid `event` carries `JsonBytes` `[255]`. Cells: (a) `[255]` with a listener registered
- **When:** (b) `[255]` with none; (c) a valid value with none; (d) a valid value and a listener that throws; (e) a valid value and a listener that returns. The page counts `window` `error` events
- **Then:** (a), (b): exactly one `consumed` with `{status:"refused", code, message}`, `code` being #1190's registered code for the failure (#1190 requires a typed rejection for golden `ff`; its class is `MalformedValue`, INFERRED from its three classes), 0 listener calls, page `error` counter 0; the record is released once and the `Deliver`
  REPLY carries `Refused` with that code and the registry's text (§4.4 rule 5). (c) One `consumed` with `{status:"no-listener"}`, no future-listener queue: a listener added later is not called. (d) One `{status:"consumed"}`, the page `error` counter rises by 1 with the listener's message (AC-27's cell). (e) One `{status:"consumed"}`, `error`
  counter 0.
- **Negative control:**
  - **Single fault:**
    - Catch every failure in one `catch` as `consumed`
    - . rethrow the decode error
    - . look up listeners before decoding
    - . report every no-dispatch outcome as `consumed`
  - **At-risk precondition:**
    - Case (a): the malformed value is delivered with a listener.
    - Case (a): the page error counter is recorded independently.
    - Case (b): the malformed value is delivered with no listener.
    - Case (c): a valid value is delivered with no listener.
  - **Expected RED:**
    - (a) reports `consumed` → → RED
    - (a)'s page `error` counter reads 1 → → RED
    - (b) reports `no-listener` → → RED
    - (c) reports `consumed` → → RED Source note: .
