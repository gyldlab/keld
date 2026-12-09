# GH-1184 acceptance criteria group 12

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-35 through AC-37

## 3. Acceptance criteria: source rows 34 to 36

### AC-35: Floor channel (r14, 0monish 4429800832; T-2)
- **Given:** T-2's actual bridge, admission path and `decode_wv_link`
- **When:** one eligible document, the role admitted and ready, the view's `admitted_channel` being Echo `1`. The page skips `window.keld.invoke` and posts byte-valid raw v2 `invoke`s with the current epoch and a fresh `request`: (a) `channel: 2`; (b) `channel: 3`, KEL-142's reserved lifecycle channel; (c) `channel: 2` while a floor `invoke` is
  held behind the reply latch. Independent counters: queue entries, reservations, fence admissions, app-link writes keyed by channel and frames received at Bun keyed by channel
- **Then:** (a), (b): one `invoke-result` error, `KELD-WV-011`, detail `renderer channel is not declared by this build`; every counter 0. (c) The same refusal; the held `invoke` keeps its reservation and its `invoke-result` is posted once after the latch. The refusal carries a higher `request`, so the bridge rejects its pending floor `invoke`
  outcome-unknown when the refusal arrives, and the late result matches nothing (§4.3, r17; divergence 7). After each cell a floor `invoke` on Echo `1` resolves with one Echo entry.
- **Negative control:**
  - **Single fault:**
    - Omit the check
    - , whatever `window.keld.invoke` does, because the post is raw. compare with a literal `1` instead of the view's id
  - **At-risk precondition:**
    - Case (a): the declared floor-channel fixture counts app-link writes.
    - The pure-Rust fixture uses the Host-supplied admitted channel ID.
  - **Expected RED:**
    - (a)'s post is captured and admitted, and one app-link write happens where the baseline has none: on channel 2 if the forwarder stamps the page's id, on Echo `1` if it reuses `begin_echo_call`'s fixed `ECHO_CHANNEL` write (`app_session.rs:6155-6162` at `457a9c3b`) → → RED
    - in pure Rust a view created with id 7 admits channel 1 (macOS's control `admitted_channel_is_the_host_supplied_id`, `macos_bridge.rs:1061` at `457a9c3b`) → → RED Source note: .

### AC-36: Consumer disposition is Host-checked (r14, 0monish 4429800827; pure half T4a, device cells T4b)
- **Given:** AC-27's harness and a Bun fixture's `Deliver` on `a`. Delivery 1's post has returned `S_OK`, and a page-supplied `ipcRenderer.on('a')` listener, which runs inside the bridge's dispatch, posts a raw exact-key `consumed` (the predicted key, as AC-30 (f2)) with `{status:"refused", code, message}` before the bridge's own `consumed`. Cells: (a) `code:"KELD-GUARD003"`
- **When:** (b) `code:"KELD-WV-013"`; (c) `code:"KELD-COMPAT-001"`, an existing evidence code, and `code:"KELD-COMPAT-999"`, an unallocated one, each on its own delivery; (d) as (a), with a fixture bridge build that posts no `consumed` for delivery 1; (e) a registered code with `message:"KELD-GUARD003: denied"`. Counters: `Refusal::ConsumerCode`,
  ledger release, the `Deliver` REPLY's disposition, and every string the Bun caller receives
- **Then:** (a)–(c): the refusal counter rises by 1 per forged post and the release counter stays 0 until the bridge's `consumed`, which releases the record once; the one `Deliver` REPLY is `Consumed`; no string the Bun caller receives contains the forged code. (d) No release and no REPLY; at #540's 5,000 ms missing-receipt bound (stub clock in
  the pure test) route admission closes and the route retires; the caller's one rejection is #540's retirement outcome and carries no forged code; the charge follows #540 §4.9. (e) One `Deliver` REPLY `Refused` with that code and a `message` byte-equal to the registry's text; no string contains `KELD-GUARD003`; the record is released once, and
  the bridge's later `consumed` releases nothing.
- **Negative control:**
  - **Single fault:**
    - Forward any bounded code (the r13 rule)
    - . test only a `KELD-COMPAT-` prefix
    - . release on a refused receipt
    - . forward the page's `message`
  - **At-risk precondition:**
    - Cases (a) and (b): the existing consumer-disposition vectors exercise registry validation.
    - Case (c): the existing code vectors distinguish registered consumer codes.
    - Case (a): the fixture observes the release before the bridge's genuine receipt.
    - Case (e): the caller's returned text is compared with registry text.
  - **Expected RED:**
    - in (a) the `Deliver` REPLY is `Refused` with `KELD-GUARD003`, and in (b) with `KELD-WV-013` → → RED
    - (c)'s codes reach the caller → → RED
    - (a)'s release counter reads 1 before the bridge's `consumed`, which then releases nothing → → RED
    - (e)'s caller string contains `KELD-GUARD003` → → RED Source note: .

### AC-37: Raw v2 envelope fields (r14 sweep; (a)–(d) T-2, (e), (f), (i) T-3, (h)'s decoder cells T4a, (g) and (h)'s device cells T4b)
- **Given:** T-2's admission path and the real `decode_wv_link`
- **When:** T-3's forwarder; T-4's facade and #1190's decoder. Each raw post carries the current epoch and a fresh sequence and is otherwise byte-valid, so one field decides. (a) `bind` with an extra `document` key; `invoke` with, one at a time, `request` `0`, `4294967296` or `1.5`, `channel` `0`, `65536` or `"1"`, a 31-character or upper-case
  `document`, a payload element `256`, a 4,097-element payload, an extra `role` or `url` key. (b) `bind` padded with JSON whitespace to 4,097 bytes. (c) A `request` reused after its `invoke-result`; positive, T-3: `request: 1` and `message: 1` in one document. (d) T-2's floor-only build: a raw `send` on `a` and a raw `consumed`. (e) `send` with,
  one at a time, `message` `0` or `4294967296`, a 257-byte `channel`, a numeric `channel`, `"channel":"\ud800"`, a string `payload`, a 4,097-element payload, an extra `role` key. (f) `send` with `channel` `""`, and with 256 U+0000 characters. (g) With `on('a')` granted: `send` with payload `[255]` (#1190's golden `ff`), and with an argument
  vector of 17 nulls (20 encoded bytes). (h) With delivery 1's post returned and its record outstanding, from a page-supplied `ipcRenderer.on('a')` listener inside dispatch (AC-36's path; the bridge's own `consumed` comes after it): `consumed` with `delivery: 0`, `{status:"stale"}`, `{status:"route-retired","certainty":"not-dispatched"}`,
  `{status:"consumed","code":"x"}`, `{status:"refused"}`, a 65-byte `code`, a 769-byte `message`, and one padded to 4,097 bytes. (i) A `pushState` to a URL with a 5,000-byte query, then a granted `send`, with a Bun fixture recording `RendererMessage.url`; and a `send` from a document whose committed URL is over 4,096 bytes
- **Then:** After every cell a floor `invoke` still succeeds, and from T-3 so does a granted `send`, except in (i)'s over-bound document. (a), (b), (e), (h): refused by the carriage step, by `decode_wv_link` or, for the `document` spellings, by step 2, with a typed reason; ticket, reservation, release and Bun counters 0; in (h) delivery 1 stays
  charged and the bridge's genuine `consumed` then releases it once. (c) Used at step 3a: no post (`Refusal::UsedSequence` 1, r17) and no second Echo entry; the positive pair is admitted. (d) Each refused with no post (§6 T-2): 0 reservations, 0 writes. (f) `send-result`, `refused`, `KELD-GUARD003`, byte-exact and inside the field and CONTROL
  bounds (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:621-628@ffd6d16811d684305abd3c17fdbf5c868965ede1`); 0 Bun entries. (g) 0 `on('a')` listener calls; `send-result` with disposition `refused` and a code of §4.4 rule 5's set; the reservation is released once. (i) `url` is the committed URL, without the pushed query; the over-bound document's `send` is refused at capture,
  `KELD-WV-011`.
- **Negative control:**
  - **Single fault:**
    - Ignore unknown keys in the decoder
    - . accept a zero sequence
    - . cap CONTROL forms only at 65,536 bytes
    - . decode `consumed` with the terminal disposition type
    - . keep one sequence for `message` and `request`
    - . check the sequence for `send` only
    - . let T-2's build forward a decoded `send` to `admit`
    - . skip the receiving adapter's 17-argument refusal
    - . stamp `url` from the per-call `Source`
  - **At-risk precondition:**
    - Case (a): the existing extra-key vector reaches the decoder.
    - Case (a): the existing zero-sequence vector reaches the decoder.
    - Case (b): the existing oversized CONTROL vector reaches the carriage/decoder boundary.
    - Case (h): the existing disposition vector exercises the receipt decoder.
    - Case (c): the valid pair exercises independent sequence spaces.
    - Case (c): the existing reused-request vector exercises sequence checks.
    - Case (d): the floor-only build exercises unsupported decoded forms.
    - Case (g): the receiving-adapter fixture exercises its argument bound.
    - Case (i): the renderer-message fixture records the committed URL separately from the current Source.
  - **Expected RED:**
    - (a)'s `role`-bearing `invoke` is decoded → → RED
    - (a)'s `request: 0` is decoded → → RED
    - (b)'s `bind` is decoded → → RED
    - (h)'s `stale` receipt is decoded → → RED
    - (c)'s positive `message: 1` is refused → → RED
    - (c)'s reused `request` adds a second Echo entry → → RED
    - (d)'s app-link write counter reads 1 → → RED
    - (g)'s 17-null `send` reaches `on('a')` → → RED
    - (i)'s Bun fixture records the pushed query → → RED Source note: .
