# GH-1184 design part 4

Part of: [index](index.md)
Owns: Section 4 design: 4.4 host admission and forwarding, sequence table

## 4. Design: 4.4 host admission and forwarding, sequence table

### b3
- **`bind`:** `bind`
- **duplicate: a verified `bind` after this document's post 1:** stale: `Source` fails step 2'. An old same-root document passes it, reads as b1 or b2 and counts toward the current document's two posts (§10 B-9)
- **document live:** document live
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** none
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Q-1 (b); review decision 4
- **AC-29 (f), (j), (k):** AC-29 (e), (i), (j)
### b4
- **`bind`:** `bind`
- **duplicate: a verified `bind` after this document's post 1:** unknown: no qualified document
- **document live:** none qualified
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none; nothing buffered
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** the startup deadline fails the window
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Q-1 (b)
- **AC-29 (f), (j), (k):** AC-29 (d)
### b5
- **`bind`:** `bound`, Host→renderer
- **duplicate: a verified `bind` after this document's post 1:** new, document replaced before the post
- **document live:** retired
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none: rule 1 drops it
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** that startup route fails
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Q-1 (a)
- **AC-29 (f), (j), (k):** AC-29 (g)
### s1
- **`bind`:** `send` or floor `invoke`, renderer→Host
- **duplicate: a verified `bind` after this document's post 1:** new: `Fresh`, ready role, free quota, free form
- **document live:** admitted
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** required: one `send-result` or `invoke-result`
- **none; no mint, no replenishment, no role or generation change:** one reservation, released once on #540's path
- **none, or the typed startup failure:** first terminal wins
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #540 `:455-458`
- **AC-29 (f), (j), (k):** AC-27, AC-33 (a), AC-38 (a)
### s2
- **`bind`:** `send` or `invoke`
- **duplicate: a verified `bind` after this document's post 1:** new: `Fresh`, refused at step 3' or at capture
- **document live:** admitted, or no role
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** required: one refusal
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** that refusal is the number's only answer; the number stays used
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #540 `:603`, W1 for the post
- **AC-29 (f), (j), (k):** AC-33 (g), AC-35, AC-37 (i), AC-38 (g), (h)
### s3
- **`bind`:** `send` or `invoke`
- **duplicate: a verified `bind` after this document's post 1:** used (r17 merges r16's s3 and s4): not greater than the form's watermark, whether or not a record of this document and form still holds it
- **document live:** admitted or retired
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** **none, proposed for the merged row**: `Refusal::UsedSequence` in #540's bounded diagnostics, no second on-wire result
- **none; no mint, no replenishment, no role or generation change:** none; a live record is untouched
- **none, or the typed startup failure:** a live record's one terminal, if any; otherwise none
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Review decision 2 for a live duplicate; **W1, not ruled on** for the merge (§10 Q-17)
- **AC-29 (f), (j), (k):** AC-33 (g), AC-37 (c), AC-38 (b), (c), (d), (f), (m)
### s4
- **`bind`:** `send` or `invoke`
- **duplicate: a verified `bind` after this document's post 1:** withdrawn in r17, merged into s3
- **document live:** not applicable
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none: review decision 2 refuses r16's required refusal, "fail closed with no second reply"
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** none
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Review decision 2
- **AC-29 (f), (j), (k):** AC-38 (f)
### s5
- **`bind`:** `send` or `invoke`
- **duplicate: a verified `bind` after this document's post 1:** stale: `document` is not the current nonce
- **document live:** admitted or retired
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none
- **none; no mint, no replenishment, no role or generation change:** none; the watermark does not move
- **none, or the typed startup failure:** none here; an old record ends by the terminal table
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #540 `:601`
- **AC-29 (f), (j), (k):** AC-6, AC-30 (a), (b), AC-38 (i), (j)
### s6
- **`bind`:** `send` or `invoke`
- **duplicate: a verified `bind` after this document's post 1:** unknown: undecodable, no qualified document, or `Source` refused
- **document live:** any
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** none
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #540 `:601`
- **AC-29 (f), (j), (k):** AC-5, AC-26, AC-37 (a), (b)
### s7
- **`bind`:** `send` or `invoke`
- **duplicate: a verified `bind` after this document's post 1:** new, document replaced at the fence
- **document live:** retired (document)
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none: rule 1 has no target
- **none; no mint, no replenishment, no role or generation change:** reservation released once
- **none, or the typed startup failure:** `stale` on the `send` ledger; `invoke` has no form
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** terminal table, W1 reading (§10 Q-14)
- **AC-29 (f), (j), (k):** AC-33 (b), (d)
### s8
- **`bind`:** `send` or `invoke`
- **duplicate: a verified `bind` after this document's post 1:** new, role retired at the fence, or `Disconnected`
- **document live:** retired (role)
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** required: one `route-retired`, `not-dispatched` or floor error
- **none; no mint, no replenishment, no role or generation change:** by the terminal table: role retired, the charge follows #540 §4.9; `Disconnected`, released inside the fence. Both have a zero-write proof and #540 holds charges "after ambiguous loss" (`:535`), so whether a fence-proven role-retired charge is released at once is the #540 owner's (§10 Q-17)
- **none, or the typed startup failure:** first terminal wins; no replay, no successor
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #540 `:320-322`
- **AC-29 (f), (j), (k):** AC-33 (c), (f)
### s9
- **`bind`:** `send` or `invoke`
- **duplicate: a verified `bind` after this document's post 1:** new, grant miss, `Full` or a closed Core queue
- **document live:** admitted
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** required: one refusal
- **none; no mint, no replenishment, no role or generation change:** reservation released once
- **none, or the typed startup failure:** that refusal
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #1191 AC-5, terminal table
- **AC-29 (f), (j), (k):** AC-9, AC-27, AC-33 (f)
### s10
- **`bind`:** `send` or `invoke`
- **duplicate: a verified `bind` after this document's post 1:** new, attempted, partial or unprovable write
- **document live:** retired
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** required while the document lives: `route-retired`, `outcome-unknown` or `KELD-WV-013`
- **none; no mint, no replenishment, no role or generation change:** held to quiescence
- **none, or the typed startup failure:** no retry, no replay
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #540 `:605`, `:535-536`
- **AC-29 (f), (j), (k):** #540 §7.2 Q-10
### c1
- **`bind`:** `consumed`, renderer→Host
- **duplicate: a verified `bind` after this document's post 1:** new: exact key after the native half, disposition `consumed`, `no-listener`, or a registered `refused`
- **document live:** admitted
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none: no wire form answers it
- **none; no mint, no replenishment, no role or generation change:** one release (rule 4)
- **none, or the typed startup failure:** one `Deliver` REPLY, after both releases
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #540 `:322`, `:460-463`
- **AC-29 (f), (j), (k):** AC-27, AC-34, AC-36 (e), AC-40 (a)
### c2
- **`bind`:** `consumed`
- **duplicate: a verified `bind` after this document's post 1:** future: exact key before the native half
- **document live:** admitted
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** the record stays charged
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #540 `:531-534`
- **AC-29 (f), (j), (k):** AC-30 (f1)
### c3
- **`bind`:** `consumed`
- **duplicate: a verified `bind` after this document's post 1:** duplicate: key already released
- **document live:** admitted or retired
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** no second `Deliver` REPLY
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Reply items 1 and 2, #540 `:531-533`
- **AC-29 (f), (j), (k):** AC-30 (f3), AC-40 (b), (c)
### c4
- **`bind`:** `consumed`
- **duplicate: a verified `bind` after this document's post 1:** unknown: a key this document was never issued, a live window's own valid nonce included
- **document live:** admitted or retired
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** none
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Reply item 1, #540 `:531-533`
- **AC-29 (f), (j), (k):** AC-30 (f4), AC-41 (a)
### c5
- **`bind`:** `consumed`
- **duplicate: a verified `bind` after this document's post 1:** wrong direction: names a `message` number
- **document live:** admitted or retired
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** none
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Reply item 1, #540 `:532`
- **AC-29 (f), (j), (k):** AC-41 (d)
### c6
- **`bind`:** `consumed`
- **duplicate: a verified `bind` after this document's post 1:** stale: not the current nonce, no qualified document, or from a frame, which no registered event carries
- **document live:** admitted or retired
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** none
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Reply item 1, #540 `:532`
- **AC-29 (f), (j), (k):** AC-3, AC-41 (b), (c)
### c7
- **`bind`:** `consumed`
- **duplicate: a verified `bind` after this document's post 1:** new, disposition outside the codec set
- **document live:** admitted
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none: `Refusal::ConsumerCode`
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** the record stays charged until c1 or #540's 5,000 ms bound
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** W1 (§8); its code set waits on §10 Q-16
- **AC-29 (f), (j), (k):** AC-36 (a)–(d)
### c8
- **`bind`:** `consumed`
- **duplicate: a verified `bind` after this document's post 1:** exact key, role retired with the document live
- **document live:** retired (role)
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none
- **none; no mint, no replenishment, no role or generation change:** the charge follows #540 §4.9
- **none, or the typed startup failure:** no second terminal, and no REPLY on a closed link
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Reply item 2, #540 `:322`
- **AC-29 (f), (j), (k):** AC-40 (e)
### d1
- **`bind`:** `Deliver` CALL, Bun→Host→renderer
- **duplicate: a verified `bind` after this document's post 1:** new: current target, admitted role, free record
- **document live:** admitted
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** required: one REPLY, after both releases
- **none; no mint, no replenishment, no role or generation change:** one event record
- **none, or the typed startup failure:** first terminal wins
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Reply item 2, #540 `:322`
- **AC-29 (f), (j), (k):** AC-27, AC-34
### d2
- **`bind`:** `Deliver`
- **duplicate: a verified `bind` after this document's post 1:** stale: rule 1 drops the post, or the post fails
- **document live:** admitted
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** required: one REPLY, `Stale` or `Refused`
- **none; no mint, no replenishment, no role or generation change:** released by that terminal
- **none, or the typed startup failure:** that REPLY; never retargeted
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #540 `:463-464`, `:609`
- **AC-29 (f), (j), (k):** AC-30 (f5)
### d3
- **`bind`:** `Deliver`
- **duplicate: a verified `bind` after this document's post 1:** document replaced after the post and before any `consumed`
- **document live:** retired (document)
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** required: one REPLY, `RouteRetired`, `OutcomeUnknown`
- **none; no mint, no replenishment, no role or generation change:** released once at the revocation (rule 4)
- **none, or the typed startup failure:** that REPLY
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** W1, reading #540 `:320` (rule 4); it may conflict with `:322`'s hold until quiescence, the #540 owner's (§10 Q-17)
- **AC-29 (f), (j), (k):** AC-30 (f6)
### d4
- **`bind`:** `Deliver`
- **duplicate: a verified `bind` after this document's post 1:** unknown or busy: invalid, or no free record, refused before admission
- **document live:** admitted
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** required: existing `CallError` ERR
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** that ERR
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #540 `:323`
- **AC-29 (f), (j), (k):** #540 §7.2 Q-1
### d5
- **`bind`:** `Deliver`
- **duplicate: a verified `bind` after this document's post 1:** no receipt within 5,000 ms, or the link retired
- **document live:** retired
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** permitted: best-effort ERR; the link may close with no on-wire reply
- **none; no mint, no replenishment, no role or generation change:** held until the owning work quiesces
- **none, or the typed startup failure:** first terminal wins; no second terminal; no retry after an unknown outcome
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Reply item 2, #540 `:322`, `:496`
- **AC-29 (f), (j), (k):** AC-36 (d), AC-40 (e)
### d6
- **`bind`:** `Deliver`
- **duplicate: a verified `bind` after this document's post 1:** duplicate: a correlation still pending
- **document live:** admitted
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none added: the canonical correlation owns it, and no second delivery starts
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** first terminal wins
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Reply item 2, #540 `:322`, W1 reading
- **AC-29 (f), (j), (k):** the canonical correlation's own tests
### r1
- **`bind`:** `ReleaseConsumed` CALL, Bun→Host, renderer→Bun ledger
- **duplicate: a verified `bind` after this document's post 1:** new: matching charge
- **document live:** admitted
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** required: `Released`, then one `send-result` under rule 1
- **none; no mint, no replenishment, no role or generation change:** one release
- **none, or the typed startup failure:** the record's terminal; `Released` ends the control operation
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #540 `:321`, `:455-458`
- **AC-29 (f), (j), (k):** AC-27, AC-40 (f)
### r2
- **`bind`:** `ReleaseConsumed`
- **duplicate: a verified `bind` after this document's post 1:** duplicate, stale, unknown or wrong direction
- **document live:** admitted
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** required: `Released`, which does not assert that anything was freed; nothing acknowledges it
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** no second `send-result`
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Reply item 1, #540 `:321`, `:531-532`
- **AC-29 (f), (j), (k):** AC-40 (f)
### r3
- **`bind`:** `ReleaseConsumed`
- **duplicate: a verified `bind` after this document's post 1:** role retired, link still open
- **document live:** retired (role)
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** required: `Released`
- **none; no mint, no replenishment, no role or generation change:** the charge follows #540 §4.9
- **none, or the typed startup failure:** none added
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #540 `:322`
- **AC-29 (f), (j), (k):** AC-40 (f)
### n0
- **`bind`:** `route-state: ready`, Host→renderer
- **duplicate: a verified `bind` after this document's post 1:** new: a role not yet announced to this document
- **document live:** admitted
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** required: one post under rule 1; a `bound` post carrying `ready: true` counts as that announcement (§10 B-9)
- **none; no mint, no replenishment, no role or generation change:** none: it is no credit
- **none, or the typed startup failure:** none
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #540 `:371`, `:559-560`
- **AC-29 (f), (j), (k):** AC-27, AC-38 (l)
### n1
- **`bind`:** `route-state: ready`, Host→renderer
- **duplicate: a verified `bind` after this document's post 1:** duplicate: the role was already announced to this document
- **document live:** admitted
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none: dropped
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** none
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** W1 (rule 1, #540 `:492`)
- **AC-29 (f), (j), (k):** AC-38 (m)
### n2
- **`bind`:** `route-state: retired`
- **duplicate: a verified `bind` after this document's post 1:** lost, or never enqueued
- **document live:** retired
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** permitted, not required
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** the bridge settles at the successor's `ready` (§4.3)
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** #540 `:557`
- **AC-29 (f), (j), (k):** AC-38 (l)
### n3
- **`bind`:** `send-result`, `invoke-result` at the bridge
- **duplicate: a verified `bind` after this document's post 1:** stale: late, or for a settled number
- **document live:** admitted or retired
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** ignored
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** §4.3
- **AC-29 (f), (j), (k):** AC-38 (m)
### n4
- **`bind`:** `event`, a later `bound`, at the bridge
- **duplicate: a verified `bind` after this document's post 1:** stale: another `document`, or after the first `bound`
- **document live:** admitted or retired
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** dropped
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** §4.3
- **AC-29 (f), (j), (k):** AC-8, AC-29 (i)
### l1
- **`bind`:** Listener registration; **not a transport kind**
- **duplicate: a verified `bind` after this document's post 1:** repeated `on` or `once`
- **document live:** not applicable
- **before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none:** none
- **none; no mint, no replenishment, no role or generation change:** none
- **none, or the typed startup failure:** none: duplicates stay, and one removal removes one
- **Review decision 4, selected for the design and not proved (§10 B-9); the recomputed `ready` is W1's:** Reply item 3, #540 `:647-649`, #1154 C09
- **AC-29 (f), (j), (k):** #1154's emitter tests

Every row agrees with the terminal table, with §4.3 and with AC-33, AC-35, AC-36, AC-38, AC-40 and AC-41; a
disagreement is a defect in one of them. Row s3 is the only used-number row (r17 merged s4 into it); the r16 review accepts no post for a live
duplicate and refuses s4's refusal. If the #540 owner specifies a distinct, provably unambiguous rule instead, §10 Q-17's option (b) replaces that row and the bridge's
`send-result` matcher (§4.3) gains its branch; no other row moves.

**One answer per number (r15, 0monish 4431715702; r17, [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 2; proposed, matrix row s3).** #540's `send-result` and `invoke-result`
carry only `document`, the sequence and the outcome (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:355-359@ffd6d16811d684305abd3c17fdbf5c868965ede1`). A
refusal of a raw duplicate and the terminal of the record it copies, or of a request that already completed, are therefore
the same kind and key on the wire, and no matcher in the bridge can tell them apart: the review's "the **same wire kind,
document and number** as a possibly completed request". The page shares the bridge's realm and can always post that
number, so the rule goes where the number's state is: the Host, at step 3a, keyed by view, `G` and form, never by the
number alone (#540's W9 names that as the fault: "Key pending/delivery only by WebviewId or request number", `:753`).
The state is STA-owned and fixed: per document and form, one watermark ("bounded outstanding records/watermarks, not a
completed-ID set", `:533`). Step 3a runs after steps 1–3, so a post that fails identity uses nothing.

- **Used:** the number is not greater than the watermark. No post, no charge, one bounded diagnostic
  (`Refusal::UsedSequence`). A record may still hold the number (r16's `Live`) or none may (r16's `Spent`). r17 drops
  the distinction because neither gets a post (the review: s3, "No second on-wire result"; s4, "fail closed with no
  second reply"), and with it r15's capture rule that refused a fresh number busy while its form held a live one, which
  existed only to keep a `Spent` refusal from colliding with a live number. A used number's only possible answer is the
  terminal of a record that holds it.
- **Fresh:** the number is greater than the watermark. The watermark moves to it before anything
  can answer, whatever step 3' or capture then decides, so a number that was refused can never
  become live later and be confused with its own refusal. Sequences stay per document, with no
  reset on bind or role restart (`:165`). The watermark is not a budget: one raw post can move it to
  `4294967295`, and every lower number is then used. That is #540's exhaustion (`:165`) reached
  early and, on this spec's reading, per form (§10 Q-17): that form stays closed until a real new
  document, the other form is untouched, and the bridge stops posting once it has seen the result
  (§4.3, AC-38 (n), divergence 7).

**Who owns this, and whether #540 requires a reply.** The wire is unchanged: no kind, field, code or
disposition is added, and the behaviour is W1's Host. #540's text does not require a post here. Its
row says "Host pre-admission invalid/busy/stale" gets a "Bounded typed refusal" (`:603`) and names
no carrier; a `send-result` closes a ledger entry (`:455-457`), and a duplicate has none; a denial
of a void call may be "a bounded internal diagnostic/result" (`:631`). A post would give a live
sequence two terminals on the wire, against the owner's "one terminal per sequence" (§10 Q-1
decision) and #540's own "live pending result remains settleable" (W11, `:755`). That `:603` is
satisfied by a diagnostic is this spec's reading, and neither the review's naming of this option nor
the owner's disposition (§10 Q-17) rules on it: the disposition does not name a live renderer `message`
or `request`. r17: the r16 review's decision 2 sets the direction, no post for s3 and none for s4, and the
#540 owner still records the matrix. T-2 and T-3 block on the recorded matrix.

**What bounds `outstanding`.** Nothing waits on it: `send` is void, and the bit only makes a later
`send` a local `recordBusy`. It ends at its number's terminal, at a result for a higher number (r17), at a
`route-state` that ends the role, or with the document. A bridge post of a used number gets no answer
(step 3a), so the bit waits for the raw record that used the number: every `Fresh` number ends in a
posted terminal or refusal, a `route-state` or the document's end (terminal table), and that result
carries the bridge's number or a higher one, so the raw record bounds the wait and no clock is added. A higher
result does not prove the bridge's own number was used: a raw higher number refused for quota while the bridge's
own is live settles it too, and the live terminal then matches nothing (AC-35 (c), AC-38 (m); r17r). The ledger still
holds that record and releases it once, so no answer is lost at the Host and nothing settles twice.
Only a raw post reaches this: the bridge numbers past every result it saw, so an honest bridge never
posts a used number. A bridge post that the Host refuses with no post for another reason leaves it
set until the document ends; only a page that broke its own bridge reaches that, because
the bridge's channel check keeps an honest call from building such an envelope (§4.3). A live record's terminal is bounded by #540's
5,000 ms from original admission, never renewed, which closes route admission and retires the route
(`:496`). W1 adds no timer. If no notification reaches the bridge because quiescence cannot be
proved, "the document route remains unavailable" (`:566-567`), and the bit costs only the label of a
call no Host would admit anyway.

Every order the page can force. This is availability inside one document, not privilege: a raw post
gains no channel, and the Host's ledger holds the quota whatever the bridge's bits say. The `send`
record's credit is released on #540's ReleaseConsumed path (`:455-458`) and an `event` record's under
rule 4 (exact-key `consumed` and the Host-observed post); neither path reads the rows' posts.

| Order | State owner | Host | Bridge sees | Credit |
| --- | --- | --- | --- | --- |
| Raw duplicate of an in-flight genuine send or floor `invoke` (AC-38 (b), (c)) | Host, used | No post, 0 queue, 0 Bun | Nothing; still busy; the genuine terminal settles it once | One record, released once; the duplicate charges nothing |
| Raw `send` takes the bridge's next number, still in flight; the bridge then posts it (AC-38 (d)) | Host, used (the raw record holds it) | The bridge's post: no post, 0 Bun | Busy until the raw record's terminal, the number's one answer; it reports that disposition, and its own call is lost (divergence 7). Bound: the 5,000 ms above | One record, the raw one, released once |
| Raw `send` takes the next number and finishes first (AC-38 (e)) | Bridge `seen`; Host watermark | Two ordinary sends | The raw result raises `seen`; the bridge posts a later number | Two records in turn, each released once |
| Raw `send` jumps ahead and is in flight; the bridge posts a skipped number (AC-38 (f)) | Host, used (r17) | No post, 0 queue, 0 Bun | Busy until the raw record's result for the higher number settles it as outcome-unknown (§4.3); its call is lost (divergence 7) | The raw record's, released once; the bridge's post charged nothing |
| The raw record's terminal crosses the bridge's post of that number (AC-38 (m)) | Host, used | No post | The terminal settles it once | The raw record's, released once; the bridge's post charged nothing |
| Raw duplicate after completion (AC-33 (g), AC-37 (c)) | Host, used | No post, 0 queue, 0 Bun | Nothing | Already released once; nothing charged |
| Duplicate crossing the genuine terminal (AC-38 (m)) | Host watermark | No post, in either order | The terminal, once | Released once, on its own path |
| Duplicate across a navigation or `G` change (AC-38 (i)) | Host, step 2 | The old `document` is refused with no post; a new document's number is a different key | Old document: gone. New one: its own send, refused busy while the old record stays charged | The old record's ends per the terminal table, once; the duplicate charges nothing |
| Raw `send` while the role's slot is held by another document or window (AC-38 (g)) | Host/role ledger | Step 3a moves the watermark; capture posts `refused`, `KELD-WV-011` | Raises `seen`. If its own post of that number crossed the refusal, it settles on the refusal and that post is used and gets no post, so the number never becomes live (AC-38 (m)) | Nothing reserved |
| Two windows, same number (AC-27, AC-38 (h)) | Host, per document | Distinct keys; window 2's is `Fresh`, then refused busy | Window 2: its own `refused`. Window 1: nothing | Window 1's record, released once; window 2 charged nothing |
| Raw `send` with a stale or wrong nonce (AC-6, AC-38 (j)) | Host, step 2 | No post; watermark unmoved | Nothing | Nothing charged |
| The terminal arrives during teardown (AC-38 (k), AC-33 (e)) | Ledger owner; rule 1 for the post | The post is dropped | Nothing: the document is gone | Released once on its own path, or held to quiescence if unprovable (`:535-536`); the dropped post releases nothing |
| The role retires and `retired` is lost (AC-27, AC-38 (l)) | Bridge, at the successor's `ready` | A duplicate of the old record's number gets no post | One outcome-unknown diagnostic at `ready` | Held to quiescence, then released once (`:535-536`) |
| A send crosses the successor's `ready`, `retired` lost (AC-38 (m)) | Bridge, at that `ready` | Admitted on the successor | One outcome-unknown diagnostic at `ready`; the terminal then matches nothing | The successor's record, released once; a later `send` is refused busy until then |
| A `ready` for a role already announced (AC-38 (m)) | Host, rule 1 | Dropped, no post | Nothing; a pending send waits for its terminal | Nothing |
| Raw number at `4294967295` (AC-38 (n)) | Host watermark; bridge `seen` | Every number of that form at or below it is used | After the result: local `routeClosed`, no post, until a new document | The raw record's, released once |
| Raw duplicate of a `consumed` (AC-30 (f3), AC-40 (b)) | Host, rule 4 | Releases nothing | Nothing | Exact key and post completion, once |
