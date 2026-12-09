# GH-1184 design part 3

Part of: [index](index.md)
Owns: Section 4 design: 4.4 host admission, first half

## 4. Design: 4.4 host admission, first half

### 4.4 Host admission and forwarding

Carrier (§10 Q-1(a), RESOLVED): renderer→Host `chrome.webview.postMessage(<exact v2 JSON text
string>)`, Host→renderer `PostWebMessageAsString(<exact v2 JSON text string>)`, arriving in JS
as `MessageEvent.data: string`. `IsWebMessageEnabled` must be true. The only source is the
top-level `ICoreWebView2::WebMessageReceived` event, never an `ICoreWebView2Frame2` event
(AC-3). The Host accepts only `TryGetWebMessageAsString`: a non-string message is refused,
and `get_WebMessageAsJson` is never read (for a JS string it returns the extra JSON-quoted
representation, not the wire text, and would become a second parser). A strict, bounded
UTF-16→UTF-8 conversion and the full encoded-envelope checks precede JSON decoding and every
effect.
Envelope: exactly #540's CompatV2 forms (§4.3), `document` = epoch nonce (exactly 32
lowercase hex characters, #1122 §4.3), payload =
`JsonBytes` (≤ 4096 bytes, `MAX_RENDERER_PAYLOAD_LEN`; envelope ≤ `MAX_WV_LINK_ENVELOPE_LEN`
checked before parsing, `wv_link.rs:14,21,132`), never base64url. The one decoder is
`keld-wv`'s `decode_wv_link` in the endpoint's trusted CompatV2 mode (#540 §4.5 "Version
selection"): a `v:1` envelope, an unknown kind such as `hello` or `epoch`, a missing or extra
field or a non-array payload is refused before any effect, as is any field outside #540's value
domains (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:186-199@ffd6d16811d684305abd3c17fdbf5c868965ede1`). `bind` and `consumed` are
CONTROL, so that decoder also caps them at 4,096 encoded bytes (`:199`, `:369`), and `consumed`
takes only `JsonConsumerDisposition` (`:332-335`), so a raw `stale` or `route-retired` receipt is
refused there (`:320`; AC-37). Windows has no LegacyV1 mode and
no second decoder. Today `decode_wv_link` is v1-only (`wv_link.rs:131-197`); its CompatV2
mode is #540 work (#1122 §7.1 W1, owner #465), so T-2 blocks on it (§10 Q-1). Split of responsibilities per §5: **`keld-wv` authenticates identity
(steps 1–3), holds the sequence, floor channel and consumer-disposition checks (steps 3a and 3', rule 5), captures the Host ticket and hands it with the bounded message to `keld-core`'s
forwarder, the only caller of `dispatch_privileged` (#1191 T-4).**

```rust
// keld-wv/webview2 (STA callback): identity and #540's wire domains; no Guard policy, no Bun write.
fn on_web_message(view: &ViewState, args: &ICoreWebView2WebMessageReceivedEventArgs) {
    // 1. top-level event: registered on ICoreWebView2 only.
    // Only TryGetWebMessageAsString: a non-string message fails here and is refused; never
    // get_WebMessageAsJson (a JS string's JSON-quoted form, a second parser). Names illustrative.
    let Ok(text) = args.TryGetWebMessageAsString() else { return refuse(Refusal::NotString) };
    // Strict, bounded UTF-16 → UTF-8 (unpaired surrogate or over-length → refused) before decoding.
    let Some(text) = strict_utf8(&text, MAX_WV_LINK_ENVELOPE_LEN) else { return refuse(Refusal::Encoding) };
    // The ONE decoder, CompatV2 mode (#540 §4.5); the mode argument's shape is #540's.
    let env = match wv_link::decode_wv_link(text.as_bytes(), Mode::CompatV2) {
        Ok(env) => env,
        Err(reason) => return refuse(Refusal::Wire(reason)),   // v:1, `hello`, base64url, …
    };
    // The RAW string WebView2 stamped; never re-serialised. A failed read is a typed refusal (r12).
    let Ok(source) = args.Source() else { return refuse(Refusal::Source) };
    let src: &str = &source;
    if let WvLinkEnvelope::Bind = env {
        // 2'. `bind` (§10 Q-1(b)): answered at most once, with the CURRENT qualified document's
        //     `bound`. Before qualification: zero buffered work, zero nonce, zero authority
        //     (#1192 §4.4); nothing is held for the later ContentLoading. A duplicate, stale or
        //     foreign `bind` mints and replenishes nothing and posts only within §10 B-9's budget.
        // Provenance limit (r12, §10 B-9): `bind` carries no `document`, and the event args expose
        // only `Source` and the message (webview2-com-sys 0.38.2 `bindings.rs:37299-37313`; Args2
        // adds only `AdditionalObjects`, `:37420-37426`). A late `bind` from an old document under
        // the same root, or at the same URL, passes these checks as the current document's would.
        let Some(doc) = view.qualified_document() else { return refuse(Refusal::EarlyBind) };
        if !source_ok(src, &doc.entry) { return refuse(Refusal::Source); }
        match doc.take_bind() {   // r17, §10 B-9: at most two posts in total before the first send/invoke
            BindBudget::Post => {}
            BindBudget::Exhausted => return view.fail_startup(doc),             // typed, once (code: §10 B-9)
            BindBudget::Closed => return refuse(Refusal::DuplicateBind),     // after the first send/invoke
        }
        return view.post_bound(doc);   // `ready` as rule 1 computes it now; a failed or dropped post is not answered
    }
    // `invoke`, `send`, `consumed`: each carries `document`; steps 2–3 apply to all three.
    // 2. epoch byte-equal to the CURRENT committed eligible document's nonce (identity was
    //    decided once, at that document's ContentLoading — A4).
    let Some(doc) = view.qualified_document() else { return refuse(Refusal::NoDocument) };
    if !doc.epoch.matches(env.document()) { return refuse(Refusal::Epoch); }
    // 3. Source per call (one function, also used by step 2'):
    if !source_ok(src, &doc.entry) { return refuse(Refusal::Source); }
    // `consumed` names a recorded charge: no ticket, no reservation, no live role (rule 4). Its
    // disposition is checked before the ledger sees it: a raw post skips the bridge (rule 5).
    if let WvLinkEnvelope::Consumed(receipt) = env {
        let Some(receipt) = receipt.checked_disposition() else { return refuse(Refusal::ConsumerCode) };
        return view.ledger.report(&doc, receipt);
    }
    // 3a. `invoke`, `send`: the number, before anything can answer it (r15; r17 merges r16's Live and Spent).
    match view.sequence(&doc, &env) {
        Sequence::Used => return refuse(Refusal::UsedSequence), // at or below the watermark: no post (matrix s3)
        Sequence::Fresh => {}                                   // the watermark moved: a refused number stays used
    }
    // 3'. `invoke` only: the view's one declared numeric channel, before any ticket, reservation
    //     or queue (macOS `admit_invoke`). A raw post skips the floor's JavaScript.
    if let WvLinkEnvelope::Invoke(invoke) = &env {
        if invoke.channel.get() != view.admitted_channel {
            return view.post_terminal(&doc, &env, Refused::UndeclaredChannel);
        }
    }
    // 4. `invoke`, `send`: capture the ONE Host ticket and #540's reservation on this STA turn,
    //    before any queue (#1191 §4.4: "at admission, not at dequeue"). No admitted role or a busy
    //    quota is answered here (terminal table, below).
    let ticket = match view.admission.capture(&doc, &env) {
        Ok(ticket) => ticket,
        Err(refused) => return view.post_terminal(&doc, &env, refused),
    };
    // A closed queue releases the reservation and answers; nothing leaks.
    if let Err(closed) = view.forwarder.submit(Admitted { ticket, env }) {
        return view.post_terminal(&doc, &closed.env, view.admission.release(closed.ticket));
    }
}
// Host-minted, immutable, never page-supplied. W3 §4.7's eval ticket, one type: only `work` differs.
struct AdmissionTicket {
    view: WebviewId, lifetime: ViewLifetime,       // the native WebView instance, not a number alone
    generation: NonZeroU32,                        // the one checked G (#1192 N16)
    role: RoleIdentity, role_generation: RoleGeneration, link: LinkIncarnation, // authenticated, as captured
    work: TicketWork,  // Renderer { window, sequence } here; Eval { correlation, caller, attestation } in W3
}
// keld-core app_session (#1191 T-4 forwarder): runs at dequeue, when steps 1–3 may be stale.
// A `Consumed` never comes here: it went to #540's ledger owner above.
fn forward(item: Admitted) {
    let outcome = primary_router.try_admit_renderer(item.ticket, item.env);
    settle(outcome);                                   // one terminal (table below), posted under rule 1
}
impl PrimaryRouterHandle {
    // The ONE evaluator call for a v2 `Send`. Name recorded by the first task to land it (§6). The
    // fence is never held across Guard, a callback, socket I/O or an awaited queue slot (§10 Q-14).
    fn try_admit_renderer(&self, t: AdmissionTicket, env: RendererWork) -> Outcome {
        // Exact original lifetime, G, role, RoleGeneration and link against the LIVE owners, before
        // Guard and before any enqueue. A mismatch never retargets to a successor. r17: the guard is
        // bound and dropped in its own block, so neither `not_admitted` nor Guard runs under it (an
        // `if let` scrutinee's temporary would live through the whole `if`). Staleness is monotone.
        let first = { let live = self.fence.enter(); live.compare(&t) };   // fence released here
        if let Err(stale) = first { return self.not_admitted(t, stale); }
        let TicketWork::Renderer { window, .. } = t.work else { return self.not_admitted(t, Foreign) };
        match env {
            RendererWork::Send(send) => {
                let principal = Principal::Webview { id: t.view.0, generation: t.generation.get() };
                let verdict = dispatch_privileged(manifest, principal, RendererChannelQuery {
                    channel: &send.channel,                // "el:" prefixed exactly once (#1191)
                    current_window: grants_for(window),    // empty unless rule 3 passed (AC-14, AC-19, AC-32)
                    on_allow: |_permit| self.admit(&t, send), // enters and leaves the fence inside the closure
                });
                match verdict {
                    Ok(outcome) => outcome,
                    Err(denied) => self.refuse_denied(&t, denied), // compares under the fence: stale wins
                }
            }
            RendererWork::Invoke(invoke) => self.admit(&t, invoke), // step 3' proved the channel; no `el:`
        }
    }
    // W3 §4.7's one transaction, renderer use: the steps of `try_admit_eval_settle`. On `Full` a
    // renderer message refuses (table below), where an eval value waits.
    fn admit(&self, t: &AdmissionTicket, work: impl OwnedFrame) -> Outcome {
        let live = self.fence.enter();
        if let Err(stale) = live.compare(t) { return live.not_admitted(t, stale); } // the deciding one
        live.try_send_original(t, work)    // try_send + commit, one step; t's link, its final FIFO; never `current`
    }
}
// The per-call Source rule. Never a full-URL equality (Source follows pushState/replaceState/
// hash, source probe v2) and never a comparison of opaque origins: a file: URL's origin is
// opaque and unique (url 2.5.8), and every opaque origin serialises to "null".
fn source_ok(src: &str, entry: &QualifiedEntry) -> bool {
    match entry.scheme {
        // https (a Keld-owned virtual host, if B-6 chooses one): the committed tuple origin.
        // keld-guard parses `src` once with `url` 2.5.8 and returns the https tuple origin.
        EntryScheme::Https => keld_guard::https_tuple_origin(src) == Some(entry.tuple_origin),
        // file: exactly `scheme == file && file_url_root_relative(source, admitted_root).is_ok()`.
        // keld-guard's ONE file: URL parser (W3 #1185 §4.4) decides membership: empty host,
        // one percent-decode, ordinal case-insensitive in-root components, package grammar
        // per component; query and fragment cut. No origin equality, no second path helper.
        // `url_scheme_is` is the parser's own R1 test (ASCII case-insensitive `file:` prefix of
        // the raw string), not a URL parse; keld-guard exports that one function (§8) and the
        // navigation dispatch (§4.6) uses it too. The parser gets the raw string.
        EntryScheme::File => keld_guard::url_scheme_is(src, "file")
            && keld_guard::file_url_root_relative(src, &entry.admitted_root).is_ok(),
    }
    // Any other scheme (about:, data:, javascript:, blob:, chrome-error:, …) never matches.
}
```

**URL parsing has one owner.** Every URL decision in this spec receives the raw string
WebView2 reported (`Source`, `NavigationStarting` `Uri`) and parses it at most once:

| Option | Fidelity to Chromium's WHATWG parsing | Owners | Dependency gate | Double-parse risk | Mean |
| --- | --- | --- | --- | --- | --- |
| **(a) keld-guard owns every URL decision: W3's hand-written `file:` parser on the raw string; `url` 2.5.8 (WHATWG) for non-`file:` schemes** | 8 | 9 (one crate, already the security leaf) | 6 (direct dependency; version already locked via `tao`/`wry`) | 9 | **8.0** |
| (b) `keld-wv` parses with `url`; keld-guard keeps only the `file:` parser | 8 | 4 (two owners) | 6 | 6 | 6.0 |
| (c) hand-written `https` parser in keld-guard | 3 (IDNA, IPv4 spellings, percent-encoded hosts) | 9 | 10 | 8 | 7.5 |

Chosen: (a). `keld_guard::https_tuple_origin(raw)` parses once and returns the tuple only
for `https`. A `file:` string is never parsed by `url`: `url` rewrites `file://localhost/`
to `file:///` (`url` 2.5.8 `src/parser.rs` L1049), so feeding a re-serialised URL to `file_url_root_relative` would bypass W3's
R2 (no authority). `NavigationStarting` dispatches on the raw string's scheme prefix: `file:`
goes to the parser; anything else is matched as the raw, Chromium-canonical `Uri` by the
arch 03 §2 scope matcher (spell destinations as the host sends them). No component
re-serialises a URL and hands it to another. This opens the dependency gate (§8).

**Final admission fence (r13, 0monish 4429155178).** Steps 1–3 run on the STA; the effect comes
after a queue, so a document commit or a role retirement can win in between. The rule is #1191's:
the native owner "captures an authenticated currently admitted Bun role/link generation **at
admission**, not at dequeue", then "At final nonblocking handoff linearize native revocation
versus forwarding, compare the captured original document **and** authenticated Bun role against
current authority, then call `dispatch_privileged` exactly once", and "On revocation or role
replacement first, never retarget old work to successor" (#1191 `4f246a75` `docs/specs/gh552-exact-channel-grants-guard.md:144-149@444b5ba21bb2dda5c2e4f5e34641cd8ed7faade8`). #1192 names
the stamp ("Before **every** enqueue/forward, revalidate that stamp at the final nonblocking
#552/`dispatch_privileged` boundary", #1192 `cd30f997` `docs/specs/gh542-native-document-dual-world-binding.md:141@6480e6d433743f3eb554d7efa4fe71b69e8509f2`), and #540 the queue rule ("Revalidate
role and document under the same queue owner on **every** enqueue, including delayed core
results", #1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:553-554@ffd6d16811d684305abd3c17fdbf5c868965ede1`). W1 mints no second stamp, ticket type or fence. It reuses the
ones the #1192/#540 owner set out for W3's eval result (#1311 B-21 decision, [#1311 comment 6532409232](https://github.com/gyldlab/keld/pull/1311#issuecomment-6532409232); W3 §4.7 step 4
at #1311 `17bc89fb`). That decision names the eval use only; the r16 review accepts the renderer use as the implementation
target, subject to owner recording and race proof (§10 Q-14, r17).

- **Ticket.** One Host-minted immutable `AdmissionTicket`: the exact `WebviewId` and its native
  lifetime (not a generation number alone), the one checked `G`, and the original role identity,
  `RoleGeneration` and authenticated app-link incarnation (not numeric generation equality
  alone). At the pin that link is `ActivePrimaryGeneration { attempt, identity, writer, .. }`
  (`app_session.rs:5946`). `work` carries what differs by use: here the Host-bound window key
  (#1191 AC-3) and the #540 sequence, in W3 `TicketWork::Eval { correlation, caller, attestation }`.
  The ticket is immutable, so the one-time disposition lives in the ledger, not in it. Page-supplied stamps are never accepted, and the same URL is
  never document identity. A renderer message needs what W3's eval result is excused from: its
  document is the current qualified one at capture, and `G` must still be live at the fence.
- **Capture.** On the STA turn that passed steps 1–3 and before any queue, under the fence's short
  guard, `capture` reads the live owners and reserves #540's record (the Compat DATA record of
  #1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:486@ffd6d16811d684305abd3c17fdbf5c868965ede1`, or the `invoke` budget that shares it). This is where raw posts meet what the
  bridge's page-world bits only suggest: a role that is not admitted and ready and a busy quota are
  refused here, because a raw post skips `ready` and `outstanding`. Step 3a has already dealt with the
  bridge's third bit, `message`.
- **Floor channel (r14, 0monish 4429800832).** KEL-142's "routes exactly the declared Echo
  channel" is a Host rule here, not a JavaScript one: a raw page can post a byte-valid v2 `invoke`
  on any nonzero `u16`, the reserved lifecycle channel `3` included. So step 3' compares
  `invoke.channel` with the view's one `admitted_channel` before `capture`, in macOS's order
  (document, channel, pending: `channel != self.admitted_channel` in `admit_invoke`,
  `crates/keld-wv/src/wkwebview/macos_bridge.rs:393-409` at `457a9c3b`, which has no sequence check;
  step 3a comes first here because this refusal is an answer that carries a number) and as #540 requires
  ("still checked against the table-derived admitted numeric id", `:194`). keld-core passes the
  id at view creation from its channel table, as it does for macOS
  (`keld_ipc::channel_table::ECHO.wire_id()`, `app_session.rs:2541-2545`), so W1 writes no literal
  `1`. The id travels as a plain `u16`, and the scan that keeps such a hop free of literals names
  only macOS's calls (`BRIDGE_ID_CALLS`, `crates/keld-cli/tests/channel_table_scan.rs:508-512`), so
  T-2 adds the Windows hop to it. macOS tests the id a second time in keld-core at dequeue
  (`app_session.rs:4333`, `#[cfg(target_os = "macos")]`). The Windows forwarder ports no such
  copy: step 3' is the one check, and a second would hide AC-35's mutant. A mismatch is
  `Refused::UndeclaredChannel`: macOS's `KELD-WV-011` and fixed detail
  (`macos_bridge.rs:406-408`, `:815`; KEL-142 §7 lists "undeclared renderer channel" under that
  code), with no ticket, reservation or queue entry. This is separate from `el:` grants: a numeric
  id never reaches Guard (AC-35).
- **Host-stamped fields (r14 sweep).** `RendererMessage` carries `url` and `origin` (`:237-238`),
  which #540 forbids in renderer JSON (`:373`) and calls Host-stamped "snapshots for that admitted
  navigation" (`:584-585`). They are the values recorded when §4.5 qualified the document, never
  the per-call `Source`: `pushState` lets the page choose that string (A5), so it is parsed and
  dropped, and `senderFrame.url` stays the committed URL (#540's snapshot, not a route-D
  divergence). A committed URL or origin outside #540's domain (`:196`: ≤ 4,096 and ≤ 1,024 UTF-8
  bytes, no truncation) has no faithful stamp, so capture refuses that document's `send` (table
  below, AC-37 (i)); `invoke` stamps neither.
- **Transaction.** `PrimaryRouterHandle` (`app_session.rs:5851`) owns one short synchronized
  transaction, the one W3 §4.7 runs for an eval result: compare the ticket with the live owners,
  confirm the reservation, `try_send` the owned frame into the **original** link's final bounded
  per-link writer FIFO and commit the one terminal disposition. W3 r17 orders them so, for the
  owner to confirm (#1311 `17bc89fb` §4.7 step 4, #1311 B-21). They are one step: a refused `try_send`
  commits the refusal instead, and nothing outside the fence sees the difference. A prior Core or UI queue accepting the message does not count as admission.
- **Guard.** A `send` also crosses Guard, and two rules set where (§10 Q-14). #1191 orders it:
  compare, then `dispatch_privileged` once, with the write only from its Allow closure. Decision 1
  keeps the fence off Guard and callbacks. So Core compares once under the fence and leaves it, a
  stale ticket stopping there with no Guard evaluation; calls `dispatch_privileged` with the fence
  released; and enters the transaction inside `on_allow`, leaving it there. A denial selects its
  terminal after one more comparison under the fence, so a revocation that won during the evaluator
  reports its own terminal, never `KELD-GUARD003` (#1191 `4f246a75`
  `docs/specs/gh552-exact-channel-grants-guard.md:147@444b5ba21bb2dda5c2e4f5e34641cd8ed7faade8`: stale identity returns "**before** selecting
  an absent-grant error"). The deciding comparison is always the one under the fence with the write
  or the refusal; the first one only spares Guard, so this is not the "two unsynchronized prechecks"
  #1311 B-21 rules out. A revocation in the gap costs one pure evaluation and no effect. The floor `invoke`
  has no Guard and runs the transaction alone. **r17,** [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 3: "ACCEPT the
  two-short-check design as the implementation target, subject to owner recording and race proof", in this order:
  capture before the queue; at dequeue compare under a short fence and release it; the pure Guard outside the lock;
  inside Guard's Allow callback re-enter the fence, compare again and make the original-link nonblocking handoff as
  one ordered transaction; on a denial recompare under the fence, so stale identity precedes `KELD-GUARD003`; never
  hold the fence across Guard, a callback, socket I/O or a Bun wait; no successor retargeting; one ticket type whose
  `work` distinguishes `Renderer` and `Eval`, and no parallel fence owner. The race proof is AC-33 (i).
  *Immutability atom:* the comparison inside `on_allow` checks identity, not the grants Guard read, and that is sound
  only because #541 makes the window grant selector "an immutable borrow/handle resolved from the existing host
  snapshot and WebView binding" (#541 `d7d6c62f` `docs/specs/gh541-channel-grants-navigation.md:130@72266ab2383403db3ec201d8388df66a2945862d`). A future grant
  reload must add a snapshot version to the ticket and to that comparison.
- **Revocation.** Every effective `G` change on the STA (§4.5) and the runtime owner's effective
  role retirement update the same fence synchronously, before they report retirement; neither
  relies on a later `DocumentRetired` or `route-state`. Admission and each revocation therefore
  have one real total order. After admission the frame may finish on the original link and the
  write can still fail: "no write when revocation wins" means no fresh admission after
  revocation, not a rollback, and an already admitted message stays a G₁ effect of the original
  role (AC-33 (e)).
- **Status.** None of this exists at `457a9c3b`: `window_router::write_payload`
  (`crates/keld-core/src/app_session/window_router.rs:77`) writes the socket and is not a nonblocking gate. `keld-wv`
  cannot name `PrimaryRouterHandle` (keld-core depends on keld-wv, `crates/keld-core/Cargo.toml:26`),
  so keld-core lends each view an opaque fence handle at creation (`view.admission`, §4.10); W3's
  STA update needs the same handle. The fence lands once, with the first of W1 T-2 and W3 T-3 to
  merge, and the other extends it (§6); that task records one lock order with
  `PrimaryRouterHandle.current`, the existing shutdown transition and the native view lifetime
  (#1311 B-21 decision 1). If this cross-thread gate cannot be built, #1311 B-21 stays
  blocking and W1 T-2 and T-3 do not merge; two unsynchronized prechecks are not a substitute.

Every terminal below is #540's. `G` here means the ticket's generation against the live one. This
table owns each terminal's code and disposition; step 3a's used outcome is row s3 of the
response matrix that follows it (r17 merged row s4 into it).

| Point | Case | `send` | floor `invoke` | Host accounting |
| --- | --- | --- | --- | --- |
| Step 3' | `invoke.channel` is not the view's `admitted_channel` | not applicable | `invoke-result` error, `KELD-WV-011` (`:603`), detail `renderer channel is not declared by this build` | Nothing reserved or queued |
| Capture | The committed URL or origin is outside #540's domain (`:196`) | `send-result`, `refused`, `KELD-WV-011` (`:603`) | not applicable | Nothing reserved or queued |
| Capture | No admitted, ready role | `send-result`, `refused`, `KELD-WV-012` (zero attempted write, `:604`) | `invoke-result` error, same code | Nothing reserved or queued |
| Capture | Quota busy | `send-result`, `refused`, `KELD-WV-011` (`:603`) | `invoke-result` error, same code | Nothing reserved or queued |
| Submit | Core's queue is closed | `send-result`, `refused`, `KELD-WV-012` (zero attempted write) | `invoke-result` error, same code | Reservation released once |
| Fence | Document replaced or view retired: lifetime or `G` differs | `stale` on the ledger (`:320`, `:603`); no post, because rule 1 has no target | No post; `invoke-result` has no `stale` form | Reservation released once: the fence proves the work never ran; 0 writes |
| Fence | Role retired or replaced, document live | `send-result`, `route-retired`, `not-dispatched` (the fence proves no write attempt) | `invoke-result` error, `KELD-WV-012` | 0 writes on either link; the charge follows #540 §4.9 (`:535-536`) |
| Fence | Grant miss, ticket still current at the denial's comparison | `send-result`, `refused`, `KELD-GUARD003` (#1191 AC-5) | not applicable | Reservation released once; 0 writes |
| Fence | Final FIFO answers `Full` | `send-result`, `refused`, `KELD-WV-011` (W3's eval value waits instead, §4.7) | `invoke-result` error, same code | Reservation released once; 0 writes |
| Fence | Final FIFO answers `Disconnected`: the returned frame proves no write | `send-result`, `route-retired`, `not-dispatched` | `invoke-result` error, `KELD-WV-012` | Reservation released inside the fence; #540's fail-closed link retirement; never a successor |
| After admission | Attempted, partial or unprovable write | `send-result`, `route-retired`, `outcome-unknown` | `invoke-result` error, `KELD-WV-013` (`:605`) | Stream retired, no replay, charge held until quiescence; never `not-dispatched` |
| After admission | Bun's terminal | #540's `send-result` | #540's `invoke-result` | Released by #540's ReleaseConsumed path (`:455-458`) |

Each `send-result` and `invoke-result` passes §4.4 rule 1 at its post. No row promises a post to a
retired role, a dead link or a replaced document; "one terminal" means one logical terminal per
admitted sequence and at most one post of it, and no other answer ever carries that sequence: a used number gets no
post (step 3a, below; r17, §10 Q-17). A page that floods raw posts can only exhaust its own role's
CONTROL share, which #540 fails closed by closing admission and retiring the route (`:492`): a
self-denial for that application's role, not a widening.

**Response matrix (r16, proposed; [#540 comment 6544878084](https://github.com/gyldlab/keld/issues/540#issuecomment-6544878084)).** The #540 owner refuses one
no-reply rule for every kind and asks that owner to record a matrix by message kind and state: new,
duplicate, stale or unknown; admitted or retired; reply permitted or required; credit effect; and
terminal outcome. **This is W1's proposal for the rows W1 handles, until the #540 wire owner records
it; it approves nothing.** It adds no parser, correlation or ledger: `decode_wv_link`, #540's
correlation and #540's ledger decide, and this table says which of their outcomes is posted. The
terminal table above owns codes and dispositions, §4.3 the bridge's side, and rules 1, 4 and 5 below
the release rules. *Basis* says where a row stands: **#540** is that spec's text at #1122 `d9211a96`,
**Reply** a contract item of the disposition, **Q-1** §10 Q-1's recorded decision, and **W1** this
spec's proposal, which no owner has ruled on. Two rows carry one state word differently on purpose:
a duplicate `consumed` gets no reply, because no wire form answers it, and a duplicate
`ReleaseConsumed` must get one, because it is a CALL. That is why one rule cannot cover them.

| Row | Kind, direction | State | Route | Reply | Credit effect | Terminal outcome | Basis | AC |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| b1 | `bind`, renderer→Host | new: first of the current qualified document | document live | required: one `bound`, post 1 of at most two (§10 B-9) | none | none; the startup deadline ends at the post | Q-1 (b) | AC-26, AC-29 (a), (b) |
