# GH-1184 acceptance criteria group 13

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-38 through AC-40

## 3. Acceptance criteria: source rows 37 to 39

### AC-38: Duplicate and sequence orderings (r15, 0monish 4431715702; (c), (e)'s floor half, (l)'s floor run and (m)'s `invoke` half T-2, (m)'s `send` half T-3, the rest T-4)
- **Given:** AC-27's harness (T-4) with `on('a')`'s completion held behind the test latch; in T-2, the floor `invoke` behind the reply latch. The page takes each raw post's number from the AC-26 recorder (the predicted key of AC-30 (f1)), so the at-risk order holds; the recorder confirms that a raw post's number equals the bridge's next one where a cell says so
  (at-risk count above 0). Raw posts carry the current epoch unless a cell says otherwise. Independent counters: `send-result` and `invoke-result` posts keyed by document and sequence, `Refusal::UsedSequence`, Bun writes, each handler, ledger reservations and releases, the bridge's local `recordBusy` count. AC-33 (g) is the after-completion replay, not these orders.
- **When:** Exercise the documented cases: (a) positive control: `send('a')`, its `send-result`, `send('a')`; (b) in-flight duplicate: hold message 1; a raw `send` with `message: 1` on `a`; `send('a')`; release; `send('a')`; (c) floor: hold request R; a raw `invoke` with `request: R` on Echo `1`; a raw `invoke` with `request: R` and `channel: 2`; a second
  `window.keld.invoke`; release; `window.keld.invoke`; (d) next number in flight: with M the last number the bridge used, a raw `send` with `message` M+1 on `a`, held; `send('a')`, which posts M+1; release; `send('a')`; (e) next number finished: a raw `send` with `message` M+1 on `a` and its `send-result` received, then `send('a')`; floor half: a raw `invoke` with
  the bridge's next `request` on `channel: 2` and its `invoke-result` received, then `window.keld.invoke`; (f) a large gap: a raw `send` with `message` M+100 on `a`, held; `send('a')`, which posts M+1; release; `send('a')`; (g) slot held elsewhere: two windows on one role; window 1's message held; in window 2 a raw `send` on window 2's next number; after its
  `send-result`, `send('a')` in window 2; release; `send('a')` in window 2; (h) two windows, one number: window 1's message 1 held; window 2's first `send('a')`, also message 1; release; `send('a')` in window 2; (i) navigation: A's message 1 held; the application's `loadURL` of the entry commits B; the replay hook delivers a duplicate carrying A's `document`
  after B's `ContentLoading`; B's first `send('a')`, message 1; release; `send('a')` in B; (j) wrong nonce: a raw `send` with the bridge's next number and a `document` not byte-equal to the current one; `send('a')`; (k) teardown: message 1 held; the application's `loadURL` commits B; release, so Bun's terminal arrives for a replaced document; (l)
  lost notification: AC-27's restart cell, with a test hook keeping `route-state: retired` from being enqueued (the fifth-control case of #540 `:557`; a held one would stop the successor's readiness, `:559-560`); the successor's `route-state: ready`; `send('a')`; in a separate run the same with a floor `invoke` held instead, then
  `window.keld.invoke` after the `ready`; (m) pure Rust, step 3a over a stub ledger and a stub bridge: a duplicate before and after the terminal's post, with the ledger's release before that post; a raw number refused for quota, then the bridge's post of that number with the refusal still in flight, the quota now free; a fresh number after the
  ledger's release and before the older number's terminal is posted, then a duplicate of the older number; a `ready` for the role `bound.ready` already announced, with a send pending; a send crossing a successor's `ready`, `retired` lost; the bridge's own number live while a raw higher number is refused for quota (r17r, the `send` twin of AC-35
  (c)); (n) exhaustion: a raw `send` with `message` 4294967295 on `a` and its `send-result` received; `send('a')` twice; `window.keld.invoke`; the application's `loadURL` of the entry commits B; `send('a')` in B; (o) channel domain: `ipcRenderer.send` with a 257-byte channel, and separately with `'\ud800'`; `send('a')`
- **Then:** (a) Two handler entries, two `send-result`s, no `recordBusy`. (b) The raw post: 0 Bun writes, 0 handler entries, 0 reservations, `UsedSequence` 1, 0 posts for message 1 before the release. `send('a')`: one local `recordBusy`, no post. After the release: exactly one `send-result` for message 1, release counter 1, and the next
  `send('a')` is posted as message 2 and reaches `on('a')` (counter 2). (c) Both raw posts: 0 Echo writes, 0 posts for R before the release; the first promise stays pending; the second `invoke` fails busy (KEL-142 AC-6). After the release the first promise resolves once and the next `invoke` resolves. (d) The bridge's post: `UsedSequence` 1, 0
  Bun writes, 0 posts; the bridge stays busy; after the release one `send-result` for M+1 settles it; `on('a')` rose by 1, for the raw post only, so the facade's call was lost and the receipt records it; reservation high-water 1, release counter 1; the next `send('a')` is posted as M+2 and admitted once. (e) `send('a')` is posted as M+2 and
  admitted once, with no refusal; the floor `invoke` resolves. (f) The bridge's post of M+1 is used: no post for M+1 in the whole run, `UsedSequence` 1, 0 Bun entries; until the release the bridge stays busy and a `send('a')` is a local `recordBusy` (the lost call and the wait are divergence 7's, recorded); after the release the raw record's
  result for M+100 raises `seen` and settles M+1 once as outcome-unknown, one renderer-local diagnostic, and `send('a')` is posted as M+101 and admitted once. (g) One `send-result`, `refused`, `KELD-WV-011` in window 2 for the raw post, reservations unchanged; `send('a')` in window 2 is refused the same way, with the next number; window 1's
  record is untouched and releases once; after the release window 2's `send('a')` is admitted once. (h) Window 2 gets one `send-result`, `refused`, `KELD-WV-011`; `UsedSequence` 0; after the release its next `send('a')` is posted as message 2 and admitted once. (i) The duplicate: `Refusal::Epoch`, 0 posts. B's message 1: one `send-result`,
  `refused`, `KELD-WV-011`, while A's record stays charged (role-wide). After the release: 0 posts for A's terminal, A's release counter 1, and B's message 2 is admitted once. (j) `Refusal::Epoch`, 0 posts, the watermark unmoved; `send('a')` is posted with that same number and admitted once. (k) 0 posts of that `send-result` (rule 1), release
  counter 1, no second release. (l) `ready` settles the send with one outcome-unknown diagnostic; the next `send('a')` is posted and admitted once; in the floor run that `ready` rejects the pending `invoke` with `routeRetired` and the next `invoke` resolves. (m) Before the post and after it: no post for the duplicate; the terminal is the number's
  one post, and the stub bridge settles on it once. Crossing: the bridge's post of the number the raw refusal carries is used and gets no post; the refusal settles the stub bridge once, and the number never becomes live. A fresh number after the ledger's release and before the older number's terminal is posted is admitted if the ledger's record
  is free (r17 drops r15's busy-while-live capture rule), a duplicate of the older number gets no post, and the older terminal is posted once. Announced `ready`: no post, and the stub bridge stays busy until the terminal. Crossing a successor's `ready`: one outcome-unknown, no replay, one ledger record, and the terminal matches nothing. Raw
  higher number refused while the bridge's is live: the refusal settles the stub bridge once as outcome-unknown; the live number's terminal is then posted once and matches nothing, with no second settlement; the release counter reads 1; and a bridge `send` before that terminal is refused busy at capture, not used. (n) Each `send('a')`: no post,
  one renderer-local `routeClosed` diagnostic, not busy. The floor `invoke` resolves. B's `send('a')` is posted as message 1 and admitted once. (o) Each call: no post, one renderer-local diagnostic, not busy; `send('a')` is posted with the next number and admitted once
- **Negative control:**
  - **Single fault:**
    - Post a refusal for a used number (the r14 rule for a live one, r16's `Spent` rule otherwise)
    - Run step 3' before step 3a
    - Key the watermark on the number alone, without view, `G` and form
    - Move the watermark only on admission
    - Classify before step 2
    - Remove `seen`
    - Drop the bridge's settlement on a higher-numbered result (r17)
    - Settle only on `retired`
    - Post every `ready`
    - Drop the bridge's exhaustion check
    - Drop the bridge's channel check
  - **At-risk precondition:**
    - Cases (b) and (f) exercise the in-flight duplicate and the large gap. AC-33 (g) exercises the after-completion replay.
    - Case (c) holds the floor request.
    - Cases (h) and (i) exercise the same number across windows and across navigation.
    - Case (m) uses the stub ledger and bridge with a quota refusal still in flight.
    - Case (j) uses the wrong nonce.
    - Case (e) uses the next number after completion.
    - Case (f) exercises the large gap.
    - Case (l) loses the notification.
    - Case (m) has a pending send when the stub bridge receives the already announced readiness.
    - Case (n) exercises exhaustion.
    - Case (o) exercises the channel domain.
  - **Expected RED:**
    - in (b) a `send-result` for message 1 precedes the release, the `recordBusy` count reads 0, message 2 is posted early and refused, and the genuine terminal matches nothing; in (f) one `send-result` for M+1 is posted; and AC-33 (g)'s post counter for the reused `message` reads 1 → RED
    - (c)'s `channel: 2` post answers R and the first promise rejects → RED
    - (h)'s window 2 message 1 reads used and gets no `send-result`, so its next `send('a')` is a local `recordBusy`, and (i)'s B likewise → RED
    - in (m) the bridge's post of the refused number is admitted, and the refusal carrying that number settles the stub bridge while the record is live → RED
    - (j)'s forged nonce uses the number, the bridge's `send('a')` with it gets no answer and the next `send('a')` is a local `recordBusy` → RED
    - (e)'s `send('a')` reuses the used number M+1, gets no answer and the next `send('a')` is a local `recordBusy` → RED
    - (f)'s bridge stays busy after the raw result and every later `send('a')` is a local `recordBusy` until the document ends → RED
    - (l)'s `send('a')` is a local `recordBusy` while ready, and the floor run's next `invoke` fails busy → RED
    - in (m) the stub bridge settles a live send as outcome-unknown → RED
    - (n)'s first `send('a')` posts 4294967296, `decode_wv_link` refuses it with no post and the bit stays set, so the second is a local `recordBusy` → RED
    - (o)'s post is refused at the decoder with no post and the bit stays set, so `send('a')` is a local `recordBusy` → RED

### AC-39: Digest census on GH-497's output set (r15, 0monish 4431715705; T-5)
- **Given:** A fixture tree holding exactly GH-497's three outputs (`keld.config.ts`, `keld.permissions.jsonc`, `package.json`) beside the application's own inputs: a main file, a helper, two declared preloads, one of them flagged and attested, and a renderer bundle; no `keld.build.ts`, `keld.compat.ts`, `bunfig.toml` alias or tsconfig/jsconfig
  Electron mapping. The list is a fixture parameter until §10 Q-15 lands. The `--write` cells need GH-497 T-2 and §10 B-10.1.
- **When:** Run the migration and release-recompute cases: (a) default `keld migrate`; (b) `keld migrate --write`, then the release recompute on a staged copy; (c) `--write` twice over one tree, and the recompute on a second checkout of it; (d) after (b), one byte changes
  in the other window's preload, and separately in the helper, then the recompute.
- **Then:** (a) The report prints the digest labelled planned, and GH-497 M01's census reads zero writes and zero child processes. (b) Analysis and recompute list the same paths and file hashes and agree on `mainDigest`; M10's census shows no file beyond the three. (c) The digest does not move. (d) Each change moves the digest and the recompute
  refuses to package; after a `--write` re-run `verdict.mainDigest` moves, the attestation bound to the old digest no longer equals it, and the attested window fails closed (AC-32 (b), (c)).
- **Negative control:**
  - **Single fault:**
    - The writer generates one forbidden output, one single-fault build each for `keld.build.ts`, `keld.compat.ts` and a `bunfig.toml` electron alias
    - Read the list from a `keld.build.ts`
    - Leave the declared preloads out of the census
    - Leave the helper out
  - **At-risk precondition:**
    - GH-497 M10's write census observes the generated tree.
    - The fixture has no keld.build.ts; the input-census check still runs.
    - Case (d): the declared preload changes by one byte.
    - Case (d): the helper changes by one byte.
  - **Expected RED:**
    - GH-497 M10's write census turns RED (#1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:115@2044f22e768cbe689d64a50020ac88a1ed3f2424`, that census's owner; it runs here once GH-497 T-2 lands).
    - the fixture has none, no census exists → RED
    - (d)'s preload change leaves the digest equal → RED
    - (d)'s helper change leaves the digest equal → RED

### AC-40: Double consumption receipt on a live delivery (r16, [#540 comment 6544878084](https://github.com/gyldlab/keld/issues/540#issuecomment-6544878084), test 1; (f) T4a, the rest T4b)
- **Given:** AC-27's harness. A Bun fixture issues a real `Deliver` on `a`; one page-supplied `ipcRenderer.on('a')` listener returns normally and the bridge posts its one `consumed`. A raw `message` listener the page added runs after the bridge's (INFERRED from `EventTarget` order, as AC-30 (f2); the recorder logs the order, and the reverse order is AC-30 (f3)'s
  case) and re-posts byte-identical `consumed` envelopes in the re-post cases below. Counters: ledger release, `Deliver` REPLY, event-record high-water, `Refusal` records, the receipt state's size.
- **When:** Exercise the documented cases: (a) positive control, no re-post; (b) one re-post; (c) nine re-posts, one more than #540's 8 diagnostic records; (d) after (b), a second `Deliver` on `a`; (e) a fixture bridge build holds delivery 1's `consumed`
  behind a latch, the harness terminates the Bun role, the latch opens, and after the successor's `route-state: ready` a new `Deliver` runs; (f) pure Rust over #540's ledger owner with a stub writer: `ReleaseConsumed` for an admitted `send`, the same call again, one with an unknown key, one that names a `delivery`, then one on a retired role with
  the link still open; 1,000 sequential deliveries, each with a duplicate receipt
- **Then:** (a) Release 1, REPLY 1. (b), (c) Release stays 1 and REPLY stays 1 (§4.4 matrix c3); no post answers a receipt. Whether a duplicate writes a diagnostic is #540's; if one does, it stays within the 8 fixed records, and if none does, that half has no at-risk record and (f)'s size cell alone decides boundedness. (d) The second event is
  posted once and gets one `consumed`; release 2, REPLY 2: the route stays healthy. (e) Nothing is posted for the late `consumed` and no second terminal exists (matrix c8); the charge follows #540 §4.9 (`:535-536`); after `ready` the new `Deliver` is posted once. (f) Each `ReleaseConsumed` gets one `Released`; release counter 1; one
  `send-result`; nothing acknowledges `Released` (matrix r1–r3). The receipt state's size is the same after delivery 1 and delivery 1,000.
- **Negative control:**
  - **Single fault:**
    - Release on every exact-key `consumed` after the native half
    - Answer each `consumed` with a `Deliver` REPLY
    - Keep a completed-key set to drop duplicates
    - Treat a duplicate as a protocol fault that retires the route
    - Leave a nonmatching `ReleaseConsumed` unanswered (one no-reply rule for every kind)
    - Post a `send-result` per `ReleaseConsumed`
  - **At-risk precondition:**
    - Case (b): one duplicate receipt follows the original receipt.
    - Case (b): the Deliver REPLY counter is independent of release.
    - Case (f): the stub-writer fixture compares receipt-state size over the stated delivery count.
    - Case (d): a second delivery follows the duplicate-receipt cell.
    - Case (f): the pure ledger fixture observes settlement of each ReleaseConsumed.
    - Case (f): the pure ledger fixture counts send-result separately from Released.
  - **Expected RED:**
    - (b)'s release counter reads 2 → RED
    - (b)'s REPLY counter reads 2 → RED
    - (f)'s receipt state grows with each delivery → RED (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:533@ffd6d16811d684305abd3c17fdbf5c868965ede1`).
    - (d)'s second event is never posted → RED
    - (f)'s second CALL never settles → RED
    - (f)'s `send-result` counter reads 2 → RED
