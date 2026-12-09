# GH-1184 design part 5

Part of: [index](index.md)
Owns: Section 4 design: 4.4 host admission and forwarding, response rules

## 4. Design: 4.4 host admission and forwarding, response rules

Rejected: a distinct code on the refusal, with the bridge ignoring that code (a new registry code, a
second bridge branch and a CONTROL post per duplicate, and the Host would still have to tell `Live`
from `Spent`; it is §10 Q-17's option (b)); a bridge timeout on `outstanding` (a second clock, beside #540's
5,000 ms, that settles a send still running); a start number the page cannot predict (`send-result` is
page-visible, so one result reveals it, and #540 gives sequences no secrecy).

Refusal order, as the code above runs it: carriage (non-string message, UTF-16→UTF-8
conversion), wire shape (`decode_wv_link`), an unreadable `Source`, then no-document, then epoch
(`bind` has no epoch: its order is no-document, Source, duplicate), then Source, then the
disposition (`consumed`) or the sequence (step 3a), then the floor channel (`invoke`), then capture, then the fence's comparison; all precede a grant miss (#1191 §4.4 step 2). Before any effect the
Host revalidates the current document and epoch, the event's `Source`, the authenticated Bun role
and the literal grant (§10 Q-1(a)): the role and document at the fence, the grant in
`dispatch_privileged` just before the transaction.
`refuse` posts nothing ("no private result to an unauthenticated document", `:601`; for
`Refusal::UsedSequence`, an authenticated post, the reason is step 3a's: review decision 2, r17) and records
only its closed `Refusal` reason in #540's bounded diagnostics (8 fixed records, excess coalesced
or dropped, `:495`). It copies no page byte: no `Source`, `document`, `channel`, `code`, `message`
or payload enters a Host diagnostic (`:619`). A page-chosen `channel` returns only to the page,
inside `KELD-GUARD003`'s frozen text and #540's bound (`:203`). The event's `AdditionalObjects` is
never read.
Startup deadline: when `ContentLoading` qualifies a document the Host starts
the existing `KELD-WV-005` deadline; if no verified `bind` for that document is answered
with its `bound` within it, the window fails with a typed startup error (code allocated by
the error-registry owner; not `KELD-WV-012/013`) — never success, never a retry. A `bound` post
that fails or that rule 1 drops does not count as answered. The deadline ends at the Host's
successful `bound` post; no WebView2 API reports that the bridge received it (rule 4), so a
`bound` lost before the listener existed would leave a not-ready bridge with no typed failure;
§10 B-9 names the known way this can happen; its two-post budget (r17) gives a later `bind` a second post, and a
`bind` beyond the budget fails the window typed. An early
`bind` is never held or replayed (#1192 `cd30f997` §4.4, `docs/specs/gh542-native-document-dual-world-binding.md:133@6480e6d433743f3eb554d7efa4fe71b69e8509f2`: "zero queued
Bind/Invoke/Send/Consumed"), so a document whose only `bind` came early fails at this
deadline (AC-29 (d)). No new wire kind.

`window.keld.invoke(channel: u16, payload)` is admitted through steps 1–3, steps 3a and 3', the same
ticket and fence, and then exactly
as KEL-142 §4.1 admits it on macOS: only the declared Echo channel `1`, a Host check (AC-35); it is
**not** routed
through `el:` grants and no numeric channel grant grammar is introduced here. Widening it is
KEL-142/#508's decision (§10 Q-7).

Host→renderer delivery (`mainResp`, `webContents.send`) uses `PostWebMessageAsString` with
`document` = the **target document's epoch**: `mainResp` keeps its requesting document and
`webContents.send` captures its current target at send admission (#1191 AC-9, #543/#466).
Because the page reads every post through its own raw listener, the Host is the only
security control on this path (AC-21); the bridge's mismatch drop (AC-8) is a correctness
guard. The Host rule:

1. **Generation check.** Immediately before `PostWebMessageAsString`, on the STA thread, the
   Host drops the post unless the window's current qualified document still has the target
   epoch (AC-21). This includes `bound`: if the document was replaced between its `bind` and
   the post, the old `bound` is dropped and that startup route fails (AC-29 (g)); a queued post
   never reaches a new page (§10 Q-1(a)). It checks the role too (#540: "Revalidate role and
   document under the same queue owner on **every** enqueue"): an `event` or `route-state: ready`
   from a role that has retired is dropped (AC-33 (h)), and a framework terminal for the original
   document (`send-result`, `invoke-result`, `route-state: retired`) is not, the same distinction
   W3 §4.7 records for eval. The Host posts `route-state: ready` to a document at most once per role,
   and not for the role a `bound` with `ready: true` announced: both posts run on this STA, which keeps
   the last announced role beside the sequence state, and a later `ready` for that role is dropped as
   idempotent state (`:492`). So a `ready` the bridge receives always names a role it was not told of
   (§4.3, AC-38 (m)).
2. **In-flight hold.** Every top-level `NavigationStarting` — allowed **or cancelled** —
   adds its `NavigationId` to a pending set; the Host posts nothing while that set is
   non-empty (AC-24). Cancelled navigations are included because a cancelled top-level
   `about:srcdoc` still raised `ContentLoading` (E5 trigger b: `NS+Cancel > CL > NC(ok=False)`).
   A navigation leaves the set at its `ContentLoading` (the old epoch is revoked and every
   post held for it is discarded) or at its `NavigationCompleted` without a `ContentLoading`.
   **Bounded exit (proposed r7; split in r10).** (i) `ProcessFailed` of kind
   `RENDER_PROCESS_EXITED` empties the set, revokes the current epoch, discards held posts and
   FailedCloses the current document with `onLoss` (the document is gone; the control
   survives). `BROWSER_PROCESS_EXITED` does the same for every window of that browser but
   never applies `onLoss`, because the controls are closed; the session ends through W2's `AbnormalExit` (§4.5); other kinds
   (`RENDER_PROCESS_UNRESPONSIVE`, frame and utility kinds) change nothing. Window or webview
   retirement follows §4.5's Destroy row (terminal, no `onLoss`). (ii) When a navigation has
   stayed pending for `NAV_TERMINAL_BOUND` (a Host deadline on the STA event loop's
   `WaitUntil`, as `keld-wv` already uses at `crates/keld-wv/src/webview2/mod.rs:2744-2745`; no thread, no sleep;
   value set at T-2), the Host calls `Stop()`, empties the pending set, revokes the current epoch, discards held posts
   and FailedCloses the current document **without** `onLoss`: a slow navigation is not a
   loss, so it cannot use up the recoveries (§4.5). The expired `NavigationId` stays recorded:
   a late `ContentLoading` for it is processed as §4.5 (revoke; mint if eligible), and a late
   `NavigationCompleted` for it changes nothing. A post for a newer epoch handed to the engine after the
   bound while the expired navigation can still commit is outside the hold (rule 2's risk with
   the hold lifted); §10 B-7 arm H's bound variant measures it. (iii) The bound gives
   **bounded** liveness, not successor-preserving liveness: when an older navigation stays
   pending while a newer one commits (`NavigationStarting(n₁)` → `NavigationStarting(n₂)` →
   `ContentLoading(n₂)`), the newer document's posts are held until the bound and that
   document is then FailedClosed without `onLoss` (AC-24 case 12). Whether `ContentLoading(n₂)`
   may end older pending navigations (supersession) is UNKNOWN: E5's 421 event sessions hold
   **no** `NavigationStarting` raised while another top-level navigation was pending (recount
   2026-10-30 over the same 46 logs; at-risk 0, rule not exercised). A T-2 device cell starts a
   slow allowlisted remote navigation, then an in-root one, and records, with an at-risk count
   above 0, whether the older one ever raises `ContentLoading` or `NavigationCompleted(IsSuccess
   = TRUE)` after the newer one's `ContentLoading`; only that evidence may replace (iii).
   Discarded posts release their #540 reservations; renderer-side waiters in a document that is
   still live never settle (divergence 9); Bun-side state is unaffected — INFERRED; AC-24 cases
   10–13 assert the stub's #540 reservation counter returns to its initial value. The 1,064/1,064 terminal events below are evidence on one runtime, not a
   proof that a terminal event always arrives.
   **Attribution.** `SourceChanged` carries no `NavigationId`; each `SourceChanged`, of either
   `IsNewDocument` value, is attributed to the most recent still-pending navigation started
   before it. For the ordering AC-24 case 9 tests, an older navigation's completion is then not
   judged by a newer navigation's signal; whether WebView2 ever commits an older navigation
   after a newer one starts is (iii)'s open question.
   In the second case the held posts are released — once the pending set is empty, still
   subject to rule 1 — **only** if no `SourceChanged(IsNewDocument == TRUE)` attributed to
   this navigation arrived and either `IsSuccess == FALSE` (no commit: a
   cancelled or failed navigation leaves the live document and its IPC intact, as rule A″
   requires) or at least one `SourceChanged(IsNewDocument == FALSE)` attributed to it arrived
   (a same-document navigation). Every other completion without `ContentLoading` is a document
   change — revoke, FailedClosed, `onLoss`, nothing released: one to which a
   `SourceChanged(IsNewDocument == TRUE)` is attributed (for example a back/forward-cache restore,
   if WebView2 raises no `ContentLoading` for it — UNKNOWN on 156), and one with
   `IsSuccess == TRUE` and no `SourceChanged` at all (for example a same-URL restore, which
   changes no `Source`). `SourceChanged` carries no `NavigationId`, so no single signal
   decides alone: a new-document signal wins over an unrelated `pushState`
   (`IsNewDocument == FALSE`, AC-24 case 7), and the absence of any signal fails closed
   (case 8). `SourceChanged(IsNewDocument == TRUE)` preceded `ContentLoading` in every
   source-probe run (`source-v1`/`source-v2`, 3/3 each); within one navigation Microsoft
   documents that order (`ContentLoading` "follows the `NavigationStarting` and `SourceChanged`
   events and precedes the `HistoryChanged` and `NavigationCompleted` events",
   `ICoreWebView2::add_ContentLoading`).
   Liveness: all 1,064 top-level `NavigationStarting` events in E5's 46 JSON event logs
   (`route-d-probe/runs/**`, including the eight gzipped probe-2 logs; `results.json` holds no
   event list),
   270 of them cancelled, ended in a `NavigationCompleted` with the same `NavigationId` in the
   same log (recounted 2026-10-30 by matching each event list's `NavigationStarting` to a
   later `NavigationCompleted` with the same `navId`), so the pending set drains. Whether
   WebView2 raises `NavigationStarting` for a same-document navigation is UNKNOWN
   (`source-v2` did not subscribe). Failing closed has an availability cost if it does: a
   repeated navigation to the current `#fragment` changes no `Source`, raises no
   `SourceChanged` and would revoke a live document (case 8). The T-2 receipt records the
   event sequence for a fragment navigation, a repeated same-fragment navigation and a
   back/forward-cache restore; a revoked document in the repeated-fragment cell blocks T-2's
   merge until this rule is revised, and is not an accepted divergence.
   **Residual (stated):** the same-document release signal (`SourceChanged(IsNewDocument ==
   FALSE)`) can be raised by the page itself through `pushState`. It releases held posts only
   when no new-document signal is attributed to the navigation; a document change that raised
   neither `ContentLoading` nor `SourceChanged(IsNewDocument == TRUE)` was not observed (E5,
   `source-v1`/`source-v2`). The T-2 receipt adds a cell in which the page calls `pushState`
   between `NavigationStarting` and a cross-document completion and records that no held post
   reaches the new document.
   Posts are held within #540's reservations. Reason: the Host learns of a commit only through the asynchronous
   `ContentLoading` event, so a post issued in the gap could reach the next document while
   rule 1 still passes.
3. **Residual the hold cannot close.** A post handed to `PostWebMessageAsString` *before*
   `NavigationStarting` and still undelivered when the next document commits cannot be
   recalled. §10 B-7 arm H measures it; a non-zero count with the hold in place is a blocker
   for approval, not an accepted divergence.
4. **Event-record release (r12, 0monish 4428451730).** On route D the page world that receives
   an `event` reads its `delivery` and can post a byte-valid `consumed` for it with the current
   `document`; it can also predict the next key (`delivery` is a per-document, nonzero, checked
   `u32`, #1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:165-190@ffd6d16811d684305abd3c17fdbf5c868965ede1`). The provenance of a same-world acknowledgment
   cannot be proven, and page acknowledgments are never authority. Reusable credit for one
   Host→renderer `event` record, whatever its consumer disposition, needs **both** halves #540 names ("a matching consumer report
   alone cannot release an active native evaluation", `:322`; "A forged early consumed cannot
   release active native retention", `:533-534`): (a) a `consumed` for that exact key
   (document, delivery), and (b) the Host-observed native completion of that delivery's post —
   on WebView2 the `S_OK` return, on the STA thread, of its `PostWebMessageAsString` after rule
   1's final check. The native half is Host-owned. Microsoft documents no completion for that
   call: "The message is delivered asynchronously. If a navigation occurs before the message is
   posted to the page, the message is discarded" (`PostWebMessageAsJson`, which
   `PostWebMessageAsString` "behaves in exactly the same manner as"), and the pinned binding
   takes only the string (`webview2-com-sys` 0.38.2 `bindings.rs:1886-1889`). So (b) proves the
   Host's handoff, not the page's dispatch: no Host-observable signal shows that a page listener
   finished. A `consumed` that arrives before (b) is a future receipt and releases nothing
   (`:531-533`); the first exact-key `consumed` after (b) that passes rule 5 releases the record
   once; a second
   `consumed` for the same key, or one for a key never issued, releases nothing; none creates
   history. If the post fails or rule 1 drops it, the Host ends the record through #540's own
   stale/refused terminal (`:463-464`), never through a page receipt. If the document is replaced
   after (b) and before any `consumed`, no receipt can arrive, because step 2 refuses the old
   document's posts: the Host ends the record at that revocation as `route-retired`,
   `outcome-unknown` (the old page may have run it; #543 owns that `Deliver` REPLY). If the role retires
with the document live, the reader keeps processing release control (`:322`): a later exact-key
`consumed` is still handled, posts nothing, answers no `Deliver` a second time, and the charge follows
#540 §4.9 (`:535-536`; AC-40 (e)). A forged `consumed` after
   (b) can release the record only as early as a legitimate immediate `consumed` would; the next
   event may then be posted while the page's listener for this one still runs, and it waits in
   the renderer's task queue (JavaScript run-to-completion, INFERRED; whether a WebView2 nested
   event loop could dispatch it earlier is UNKNOWN, AC-30 (f2)). Host-side resources stay bounded
   by the one record (`event_records: 1`); a page can only change the pace of its own deliveries.
5. **Consumer disposition (r14, 0monish 4429800827).** The disposition is a page claim too: a raw
   `consumed` skips the bridge, so #540's limit on codes (`:616-617`) holds only if the Host
   enforces it. `keld-wv` checks the disposition before the receipt reaches the ledger.
   `consumed` and `no-listener` pass as endpoint claims (`:317-318`), and the Host infers nothing
   from them. A `refused`
   `code` must be byte-equal to a member of the **endpoint codec set**: the registry codes
   allocated for #1190's three classes (`UnsupportedValue`, `MalformedValue`, `CodecLimit`, #1190
   `115af9ac` `docs/specs/gh544-endpoint-value-codec.md:233-238@69f85cf376a8087bf028e3acafe17f243da5d5aa`). The test is membership, not a
   prefix: `KELD-COMPAT-001` to `012` exist at `457a9c3b` and are not codec codes, and #540 says
   existing evidence codes are not repurposed (`:642-644`). #1190 allocates no number at its pin,
   so T-4 blocks on that allocation (§10 Q-16).
   - **Outside the set.** #540 lets a consumer carry only those codes, "not forged WV/GUARD proof"
     (`:616-617`). `:197`'s field domain ("Existing registered KELD code") does not decide this:
     `KELD-GUARD003` is registered, and the decoder checks only the code's shape and bound. So
     the Host treats the receipt as one that names no valid release (`:531-532` lists the others;
     this reading is for the #540 owner, §8): `Refusal::ConsumerCode`, no ledger lookup, no
     release, no history, no post.
     Nothing carries the code onward, so it reaches no caller in any form. The record stays
     charged and ends as any delivery does: the first valid exact-key `consumed` releases it once
     (rule 4), or #540's 5,000 ms missing-receipt bound closes route admission and retires the
     route (`:496`) and the caller gets #540's retirement outcome (`:322`). Both are existing
     forms: no added kind or disposition, and a consumer still supplies no `Stale`, `RouteRetired`
     or certainty (`:320`). A page that withholds `consumed` already reaches that bound, so a
     forged code gives it no new effect.
   - **Inside the set.** The Host forwards `CallError { code, message }` with the **registry's**
     text for that code, not the page's `message`, which the decoder checks only against its
     bounds: a registered code carrying `KELD-GUARD003: denied` would otherwise read as a Host
     proof ("an endpoint report cannot impersonate a host certainty proof", `:197`; owners "use
     bounded registered text rather than reflect arbitrary payloads", `:203`). The bridge's
     report takes the same path, so a detail such as `MalformedValue(reason)`'s stops at the
     renderer, and the rule has no raw-only branch.
   Either way this is an endpoint diagnostic, not a Host fact (AC-34, AC-36).
