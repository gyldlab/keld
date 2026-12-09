# GH-1184 design part 2

Part of: [index](index.md)
Owns: Section 4 design: 4.3 bridge script

## 4. Design: 4.3 bridge script

### 4.3 The bridge script

One function-wrapped script, no `eval`, registered once per WebView before first navigation.
Shared `@keld/electron` renderer facade; only the transport adapter is Windows-specific.

```ts
// Wire: ONLY #540 CompatV2 (`keld.wv-link` v2, #1122 §4.5). `wire` is that spec's TS projection,
// kept by the bridge-script/decoder owner, not a second parser: `wire.inbound(text)` returns one
// exact NativeToRendererV2 value or null (any `v` but 2, an unknown kind, a missing or extra
// field, a non-JsonBytes payload); the builders emit exact RendererToNativeV2 text. Names are
// illustrative; shapes, bounds and sequences are #540's.
const post = chrome.webview.postMessage.bind(chrome.webview);   // captured before page code
const listen = chrome.webview.addEventListener.bind(chrome.webview);
const later = queueMicrotask.bind(globalThis);                   // r12: async rethrow; captured too
// r16: everything below reads only what one capture block took before page code (Intrinsics, below).
if (window !== window.top) return;                               // frames get nothing
let epoch: string | null = null;      // `document` of the first `bound`: 32 lowercase hex (#540 §4.3)
let ready = false;                    // `bound.ready`, then each `route-state`; never credit (#540 §4.5)
let message = 0;                      // #540 per-document u32, nonzero: this bridge's last `send`
let seen = 0;                         // r15: highest `message` in any result, raw posts' included
let outstanding = false;              // same-document check only; the role quota is the Host's (#540 §4.8)
listen("message", (e) => {
  if (typeof e.data !== "string") return;
  const env = wire.inbound(e.data);                              // no v1 branch, no fallback
  if (env === null) return;
  if (env.kind === "bound") {
    if (epoch === null) { epoch = env.document; ready = env.ready; }
    return;
  }
  if (epoch === null || env.document !== epoch) return;          // AC-8: drop stale / pre-epoch
  switch (env.kind) {
    case "route-state":                                          // r12: a retired role may post no
      ready = env.state === "ready";                             // r13: first; a later throw strands nothing
      // result (#540 §4.4); settle locally. r15: also a `ready` that finds work still pending:
      // the Host posts one `ready` per role (§4.4 rule 1), so the role changed and `retired` was lost.
      if (outstanding) { outstanding = false; diagnose(outcomeUnknown()); } // no replay, no refund
      rejectFloorInvoke(routeRetired());                         // KEL-142's one pending floor invoke
      return;                                                    // successor `ready` (#540 §4.9)
    case "send-result":                                          // late or already settled: no match
      if (env.message > seen) seen = env.message;                // r15: the floor does the same for `request`
      // `message` alone is enough: the Host posts nothing for a used number (§4.4 step 3a, r17).
      if (env.message === message && outstanding) {
        outstanding = false; diagnoseSend(env.disposition);      // r13: each disposition, below
      } else if (env.message > message && outstanding) {         // r17: the watermark passed ours, which
        outstanding = false; diagnose(outcomeUnknown());         // may be used and then gets no answer
      }
      return;
    case "invoke-result": settleFloorInvoke(env); return;        // KEL-142 §4.1; late result ignored; r17: a
                                                                 // higher `request` rejects a pending one outcome-unknown
    case "event": {                                              // r13: decode BEFORE any listener
      const value = decodeArgs(env.payload);                     // #1190's one decoder; returns, never throws
      if (!value.ok) {                                           // codec failure: no listener ran
        post(wire.consumed(epoch, env.delivery, refused(value.code, value.message)));
        return;                                                  // no page exception, no rethrow
      }
      if (!hasListener(env.channel)) {                           // #1154 emitter; no future-listener queue
        post(wire.consumed(epoch, env.delivery, NO_LISTENER));
        return;
      }
      let thrown: unknown = NONE;
      try { emit(env.channel, value.args); }                     // #1154 C09 emitter, synchronous
      catch (err) { thrown = err; }                              // a listener threw: dispatch happened
      finally { post(wire.consumed(epoch, env.delivery, CONSUMED)); } // exactly one `consumed`
      if (thrown !== NONE) later(() => { throw thrown; });       // application exception, rethrown
      return;
    }
  }
});
function send(channel: string, payload: Uint8Array): void {     // #1190 codec bytes, ≤ 4096
  if (epoch === null || !ready) throw notReady();                // AC-7: #1154 §4.7, no queue
  if (outstanding) throw recordBusy();                           // #1122 §4.10; divergence 11
  if (!wire.channelOk(channel)) throw badChannel();              // r15: #540 `:193`, `:602`; local, no post
  const next = (message > seen ? message : seen) + 1;            // r15: past any number a raw post took
  if (next > 0xffffffff) throw routeClosed();                    // #540: exhaustion, no wrap
  post(wire.send(epoch, next, channel, payload));                // payload as JsonBytes
  message = next; outstanding = true;                            // r12: state only after post returns
}
post(wire.bind());   // after listen(): {"v":2,"kind":"bind"} once; answered by one `bound` (§10 Q-1(b))
installKeldFloor(wire, () => (ready ? epoch : null));            // KEL-142 §4.1: v2 numeric `invoke`, same not-ready rule
installElectronFacade(send);                                      // #1154 shapes
// (b'): every Host-served file: top-level document; no path or spelling is compared in the page.
// If §10 B-6 chooses the Keld-owned virtual host instead: location.origin === APP_ORIGIN.
if (location.protocol === "file:") runWrappedPreload();         // #1155 §4.2
```

Rules: the text holds no secret. The gate runs the app preload in every top-level document
whose `location.protocol` is `file:` (or, if §10 B-6 chooses the Keld-owned virtual host,
whose `location.origin` is that host's one tuple origin). No path, spelling or entry set is
compared in the page, so there is no second evaluator and no spelling mismatch: every
committed top-level `file:` document is Host-served in-root bytes or a W3 refusal (`403`, `404`, `413`, `503`) by construction (rule A″
cancels every `file:` target the parser refuses, and W3 serves only in-root regular files;
anything else commits as an error page or as an empty `file:` document — UNKNOWN, W3 Q-7,
AC-25 (f)/(h); in the latter case the gate runs the preload in a document §4.5 does not make
eligible: no epoch, no authority, no `onLoss`), so every document §4.5 makes eligible under
B-3's proposal gets the preload. Allowlisted remote documents and error
pages (`chrome-error:`, `about:srcdoc`) never get the preload or argv. The gate decides only
whether the app preload runs and has no authority either way (A4 is the rule): a document
without an epoch has every bridge call refused. A page can forge a `chrome.webview`
`message` event and corrupt `epoch`; that only breaks its own calls. The `bind` message is
sent once per document, after the bridge's `message` listener is installed and before any
epoch exists; it carries no field, no channel and no authority, and the Host answers it with this
document's `bound`, at most twice in total (§4.4, §10 B-9).

**Intrinsics (r16, CodeRabbit's follow-up on the capture lines).** Those lines capture three
functions, and the rest of the listing runs after page code: `wire.inbound` and the builders use
`JSON`, `decodeArgs` and the emitter use `Map`, `Array` and `Reflect`, and `JSON.stringify` calls any
`toJSON` it finds on an object. A page cannot gain authority this way, because the Host decides, but
it could stall its own bridge, and a lost `consumed` holds a record until #540's 5,000 ms bound
retires the route. So one capture block at the top of the bridge text runs before page code and
before the wrapped preload, in the shape of `packages/@keld/kipc/src/transport.ts:36-60` (a pattern,
not an import: that file is the Bun transport), and after it no helper reads a global or a prototype:

| Helper | What a page could replace | Owner and rule |
| --- | --- | --- |
| `post`, `listen`, `later` | `Function.prototype.bind`, used once at script start | The bridge, in the lines above |
| The `message` event's `data` | A prototype accessor, if `data` is one on this event (INFERRED from `MessageEvent`) | The bridge reads it through the accessor the block captured |
| `wire.inbound` | `JSON.parse`; `Object.prototype` under the parsed value | The bridge and decoder owner: the captured parse, and fields read only as own data properties |
| Builders, `wire.channelOk` | `JSON.stringify`, `toJSON`, `Array.prototype.join` | Self-contained: they concatenate fixed text, the validated `document`, numbers and a loop-built byte list, and pass only a primitive string to the captured `stringify`, which looks up `toJSON` on objects and BigInts only (ECMA-262 `SerializeJSONProperty`) |
| `decodeArgs` | `Uint8Array`, `Map`, `Array.prototype` | #1190's one decoder takes the block's values by closure; on route D it runs in the page's realm (T-4) |
| `hasListener`, `emit` | `Map`, `Array.prototype`, `Reflect.apply` | #1154's emitter, by the same closure; on macOS it runs in GH-484's app world, which is why neither draft states this (INFERRED) |
| `installKeldFloor`, the floor's settlers, `diagnose`, `diagnoseSend`, the typed errors | `Promise`, `Error` | The bridge, from the block |

There is one block and no second copy of a decoder or emitter. If #1190 or #1154 cannot take the
block's values, T-4 stops at AC-2's `consumed` half; a stalled bridge is not an accepted divergence.

**One wire grammar (r9, 0monish 4425538690).** Every message in both directions is one of
#540's closed CompatV2 forms (PR #1122 at `d9211a96`, §4.5): renderer `bind`, `invoke`,
`send`, `consumed`; native `bound`, `invoke-result`, `send-result`, `event`, `route-state`.
W1 adds no kind: the r8 `hello` is #540's `bind` and the r8 `epoch` post is #540's `bound`
(its `document` is the nonce, exactly 32 lowercase hex characters, #1122 §4.3; its `limits`
and `ready` fields are #540's). The bridge dispatches by kind: `send-result` completes its
`send` (one outstanding record, `bound.limits.send_records: 1`); `invoke-result` settles the
floor `invoke`; each `event` is delivered once and answered by exactly one `consumed`, also
when a listener throws or its value fails to decode (bridge terminals, below);
`bound.ready` and then each `route-state` set readiness, and while not ready (`ready: false`
or `retired`) every call refuses not-ready with no post. The bridge's typed local errors
(`notReady`, `recordBusy`, `badChannel`, `routeClosed`) never post anything. #1154's void
`ipcRenderer.send` catches them, returns `undefined` and emits one typed local diagnostic
(#1154 §4.7's policy; renderer-local on route D, divergence 11), so a page never sees a throw from `send` (#1122 §4.10 allows a throw; W1 takes
#1154's void policy). The floor `window.keld.invoke` rejects with them instead (AC-7). The bridge has no v1 branch, and the
Host decodes only with `decode_wv_link` in CompatV2 mode (§4.4). #1122 §4.5/§4.8 do not say
when `bound` is sent; the #540 wire owner's decision (§10 Q-1(b), RESOLVED) sets the Windows
order to the landed macOS v1 request→response order
(`crates/keld-wv/src/wkwebview/macos_bridge.rs:749-762` at `457a9c3b`: `Bind` →
`state.bind()` → `__keldBridgeNativeBind(nonce)`) with the unchanged v2 `bound` shape,
because `ContentLoading` "triggers before any content is loaded, including scripts added
with `AddScriptToExecuteOnDocumentCreated`" (Microsoft Learn
[`ICoreWebView2::add_ContentLoading`](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2#add_contentloading)),
so a Host post at that event can precede the bridge's listener:
(1) at an eligible top-level `ContentLoading` the Host qualifies the document and mints its
epoch **without posting** — no grant, role readiness or ledger reset is inferred from
`ContentLoading` alone; (2) the bridge installs its `message` listener first, then posts
`bind` once; (3) the Host checks the current qualified document, the exact top-level
`Source`, the WebView/controller lifetime, CompatV2 mode and liveness, and answers with
`bound { document, limits, ready }` for that exact document (once; a later verified `bind` gets at most one
more, §10 B-9) (`ready` is informational, not
authority; `route-state` later reflects the admitted Bun role); (4) a duplicate, stale or
foreign `bind` mints nothing, replenishes nothing, changes no role and never receives
another document's `bound`; if the document is replaced between the `bind` and the final
post, the old `bound` is dropped (§4.4 rule 1) and that startup route fails; (5) an early
`bind`, before qualification, gets zero buffered work, zero nonce and zero authority and
fails closed through the existing bounded typed startup error/timeout (§4.4; #1192 §4.4's
zero-queue policy). W1 adds no wire kind and no fallback. A timeout with no `bound` is a
typed startup failure, never success and never a retry. "`bound` may arrive before `bind`"
is not a success oracle. E5 measured the earlier push at `ContentLoading` (AC-6): it shows
that posting at that point is feasible, not this order, whose evidence is AC-29.

**Bridge terminals (r12, 0monish 4428451737 and 4428451744).** Every bridge state bit has a
terminal path besides its happy-path message. (1) `outstanding` clears on its `send-result`,
whatever the disposition (a `send` the Host refuses after §4.4 steps 1–3 is answered by a
`send-result` whose `refused` disposition carries the typed code; #540 sizes that envelope for
`KELD-GUARD003`, #1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:203@ffd6d16811d684305abd3c17fdbf5c868965ede1`), **or** on `route-state: retired`, **or** on a
`route-state: ready` that finds it still set, **or** (r17) on a `send-result` for a higher number. The
Host posts nothing for a used number (§4.4 step 3a, matrix s3, §10 Q-17), so a raw duplicate cannot be
mistaken for a terminal; and a bridge post of a number a raw post already used gets no answer at all, so
the bridge settles it as outcome-unknown once a result for a higher number shows that the watermark
passed it (§4.4 **What bounds `outstanding`**). The floor's twin does the same for a pending `invoke`,
rejecting it with the typed local outcome-unknown error. #540 lets a
retired role end without an on-wire terminal: "close, EOF or the existing timeout may reject a
pending call without an on-wire terminal reply" (`:322`), and a missing terminal receipt closes
route admission and invokes retirement (`:496`). Its notification can be lost too: retirement "cannot
depend on enqueueing a fifth control" (`:557`), and CONTROL may "coalesce idempotent state" (`:492`).
The Host posts at most one `ready` per role to a document, and none for the role its `bound.ready`
announced (§4.4 rule 1), so a `ready` that finds a send pending means the role changed with `retired`
unseen (INFERRED from that rule and #540's one per-document FIFO, `:551-552`; AC-38 (l)). The send is
the old role's, unless it crossed that `ready` and the Host admitted it on the successor. The bridge
cannot tell, and outcome-unknown claims neither: in that crossing the ledger keeps the one record, a
later `send` is refused busy until it ends, and its terminal matches nothing (AC-38 (m)). Settling here
ends the bridge's own bit and nothing at the ledger (neither notification "alone settles a request",
`:371`). On either the bridge settles its pending
`send` locally as outcome-unknown — one renderer-local diagnostic (divergence 11's channel), no
replay, no credit refund — clears `outstanding`, and rejects a pending floor `invoke` with the
typed local `routeRetired` error, because KEL-142's one-pending floor would otherwise block every
later `invoke`; a late `send-result` or `invoke-result` for the settled sequence matches nothing
and is ignored. `diagnoseSend` emits nothing for `consumed` or `no-listener`, and one
renderer-local diagnostic carrying the disposition for `refused`, `stale` or `route-retired`
(#540: "host denial after a completed void call becomes a bounded internal diagnostic/result,
never a retroactive throw", `:630-632`). Calls stay refused not-ready until a successor `route-state: ready`, and #540
makes successor readiness "one atomic transition requiring old queued=0, old active=0, old
framework continuations=0, and old producers permanently unable to enqueue" (`:559-560`).
Neither `route-state` nor `bound.limits` is spendable credit ("`bound.limits` advertises fixed
ceilings, not fresh spendable credit"; `bound.ready` and route-state: "Neither alone settles a
request or proves old work never ran", `:371`): the successor's `send` is admitted only if the
Host/role ledger holds a free record, and the old role's charges stay held until it quiesces
(`:535-536`, `:566`). (2) Each authentic `event` gets exactly one `consumed`, and its disposition
says what happened (r13, 0monish 4429155182). #540 keeps three apart: `Consumed` "means the
consumer completed synchronous dispatch" (`:317`), `NoListener` "means the endpoint found no
listener during this dispatch and discarded the message" (`:318`), and `Refused` "from the
consumer means the endpoint could not decode/admit the supported value envelope" (`:319`). So
the bridge decodes and validates the payload with #1190's one decoder **before** it looks up or
invokes a listener. A codec failure, for example the hostile golden `ff` (#1190 `115af9ac` `docs/specs/gh544-endpoint-value-codec.md:272-276@115af9ac62365769ae84403c6108ee25ab575d88`),
posts one `consumed` with `{status:"refused", code, message}`, runs no listener and raises no
page exception; `code` and `message` are #1190's ("Consumer Refused may carry only the endpoint
owner's registered codec codes", `:616-617`); a raw post skips this code, so the Host enforces that
limit (§4.4 rule 5). A valid value with no listener posts `no-listener` and
is discarded, with no future-listener queue (`:610`); decoding first keeps one rule, so a
malformed value with no listener is `refused`, never `no-listener`. A valid value with a listener
enters #1154's emitter in `try`/`finally`: `consumed`, including when a listener threw ("Resource
release happens in finally even when an application listener throws; that exception retains
application exception semantics", `:317`), and the bridge then rethrows that exception
asynchronously through `queueMicrotask`, captured before page code. `{status:"consumed"}` and
the rethrow are reserved for a dispatch that entered a listener (AC-34). #1154 states the requirement ("Exception handling must release framework-owned
reservations even if an app listener throws, without claiming to catch or swallow the
application's exception as an API semantic", #1154 `84fe903e`
`docs/specs/gh467-contextbridge-ipcrenderer.md:527-529@5d73c949bb69ad788727a6f9ec2e63316cac696b`) but names no wrapper, so the bridge is
the one owner of that disposition on route D. Electron `v44.2.0` dispatches with
`sender.emit(channel, { sender, ports }, ...args)` ([Electron v44.2.0 ipc-native setup](https://github.com/electron/electron/blob/v44.2.0/lib/renderer/ipc-native-setup.ts#L12)), a
Node `EventEmitter.emit`, so a throwing listener ends that emit and later listeners for it do not
run (Node `events` semantics; INFERRED here), and the native caller discards the call's result
([Electron v44.2.0 native IPC source](https://github.com/electron/electron/blob/v44.2.0/shell/renderer/electron_ipc_native.cc#L62), `std::ignore = callback->Call(...)`), so the
exception surfaces as an uncaught renderer exception (INFERRED; AC-27 records the page-visible
report). The bridge keeps which listeners run; its report comes a microtask after the dispatch
(INFERRED to be invisible to listeners). (3) `send` builds and posts its envelope before it
changes `message` or `outstanding`, so a throw leaves no stuck bit. A channel outside #540's domain
(`:193`) is a local error before any post (`:602`), because the Host refuses that envelope at its
decoder with no post, and the bit would never clear (AC-38 (o)). Each result raises `seen` and the
floor's twin for `request`, so after a raw post's result the bridge numbers past it (§4.4 step 3a,
AC-38 (e)). (4) `epoch`, `ready`, `seen` and
`outstanding` are page-world state: the page can read or forge them (divergence 7), so they gate
only the bridge's own posts and are never authority or credit; the Host revalidates document,
epoch, `Source`, role and grant on every message and enforces readiness, the sequence, the quota,
the floor's channel and the consumer code itself, because a raw post skips the bridge (§4.4,
AC-33 (g), AC-35, AC-36). A raw `send` also skips #1190's encoder, so its refusals hold at Bun's
receiving decoder and argument adapter (#1190 `115af9ac`
`docs/specs/gh544-endpoint-value-codec.md:192-195@115af9ac62365769ae84403c6108ee25ab575d88`; AC-37 (g)).

Gate options. rpipaliya's review of `043170ca` showed that the r4/r5 gate (an ASCII-folded
`location` key against `ENTRY_KEYS`) and the parser's identity class disagree on
`index%2Ehtml` and on non-ASCII case variants, so a qualified document could run without its
preload. Scores 0–10; a disqualifier overrides the mean.

### (a) A JavaScript normaliser in the gate (decode once + case fold), kept equal to the parser by shared golden vectors
- **Gate ↔ Host agreement:** 4 (ASCII and `%XX` can match; non-ASCII cannot: JavaScript has no ordinal ignore-case — `"ß".toUpperCase()` is `"SS"` — while `CompareStringOrdinal` uses the OS upper-case table)
- **One owner (no second evaluator):** 3 (a second implementation of the parser's identity class)
- **Electron fidelity:** 8
- **First-inline floor (AC-1):** 10
- **No new exposure:** 9
- **Verifiable:** 5 (finite vectors; OS-table drift)
- **Mean:** 6.5
- **Disqualifier:** —
### (b) Run the app preload in every top-level document of the window
- **Gate ↔ Host agreement:** 10 (no gate)
- **One owner (no second evaluator):** 10
- **Electron fidelity:** 10
- **First-inline floor (AC-1):** 10
- **No new exposure:** 2 (preload text and argv, divergence 3, reach allowlisted remote documents and error pages)
- **Verifiable:** 8
- **Mean:** 8.3
- **Disqualifier:** a new exposure to remote content (§4.2 rule 1)
### **(b′) Run it in every Host-served `file:` top-level document that is not an error page**
- **Gate ↔ Host agreement:** 10 (no string comparison; same document set as §4.5 under B-3's proposal)
- **One owner (no second evaluator):** 10
- **Electron fidelity:** 9 (every app document, entry or not; remote documents and error pages differ, divergence 10)
- **First-inline floor (AC-1):** 10
- **No new exposure:** 9 (only Host-served in-root app documents)
- **Verifiable:** 9 (AC-25 cells)
- **Mean:** **9.5**
- **Disqualifier:** —
### (e) Eligibility requires the entry's one canonical spelling; the gate compares the same string
- **Gate ↔ Host agreement:** 10 (same bytes; one device fact)
- **One owner (no second evaluator):** 9 (one serializer, the parser's inverse)
- **Electron fidelity:** 4
- **First-inline floor (AC-1):** 10
- **No new exposure:** 10
- **Verifiable:** 8
- **Mean:** 8.5
- **Disqualifier:** page-triggerable denial of service (W3 r3 pre-PR P1-C; W3 §4.6 rule 5 at `1db53482`), once W3 #1311 Q-27 lets page-initiated `file:` navigations through: a page link to `INDEX.HTML` passes W3's allowlist (one component equality ignores case), fails canonical-spelling eligibility, lands FailedClosed and triggers `onLoss`; three
  clicks close the window, which Electron never does

Chosen: (b′), confidence 0.8. Its residual is how a Host refusal (`403`, `404`, `413`, `503`) commits (AC-25
(f), (h), (i), W3 Q-7); if it commits as a `file:` document, it gets the preload text but no epoch,
so no call is admitted and no `onLoss` fires.
