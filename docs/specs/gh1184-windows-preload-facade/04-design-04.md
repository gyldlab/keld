# GH-1184 design part 4

Part of: [index](index.md)
Owns: Section 4 design: 4.4 host admission and forwarding, sequence table

## 4. Design: 4.4 host admission and forwarding, sequence table

**Response matrix (r16, proposed; [#540 comment 6544878084](https://github.com/gyldlab/keld/issues/540#issuecomment-6544878084)).** The #540 owner refuses one
no-reply rule for every kind and asks that owner to record a matrix by message kind and state: new,
duplicate, stale or unknown; admitted or retired; reply permitted or required; credit effect; and
terminal outcome. **This is W1's proposal for the rows W1 handles, until the #540 wire owner records
it; it approves nothing.** It adds no parser, correlation or ledger: `decode_wv_link`, #540's
correlation and #540's ledger decide, and this table says which of their outcomes is posted. The
[terminal table](04-design-03.md) owns codes and dispositions, [§4.3](04-design-02.md) the bridge's side,
and [rules 1, 4 and 5](04-design-05.md) the release rules. *Basis* says where a row stands: **#540** is that spec's text at #1122 `d9211a96`,
**Reply** a contract item of the disposition, **Q-1** §10 Q-1's recorded decision, and **W1** this
spec's proposal, which no owner has ruled on. Two rows carry one state word differently on purpose:
a duplicate `consumed` gets no reply, because no wire form answers it, and a duplicate
`ReleaseConsumed` must get one, because it is a CALL. That is why one rule cannot cover them.

<table>
<thead>
<tr>
  <th>Row</th><th>Kind, direction</th><th>State</th><th>Route</th><th>Reply</th><th>Credit effect</th><th>Terminal outcome</th><th>Basis</th><th>AC</th>
</tr>
</thead>
<tbody>
<tr>
  <td>b1</td><td><code>bind</code>, renderer→Host</td>
  <td>new: first of the current qualified document</td><td>document live</td>
  <td>required: one <code>bound</code>, post 1 of at most two (§10 B-9)</td>
  <td>none</td><td>none; the startup deadline ends at the post</td>
  <td>Q-1 (b)</td><td>AC-26, AC-29 (a), (b)</td>
</tr>
<tr>
  <td>b2</td><td><code>bind</code></td>
  <td>duplicate: a verified <code>bind</code> after this document's post 1</td><td>document live</td>
  <td>before the document's first authenticated <code>send</code> or <code>invoke</code>: post 2 if only one was made, <code>ready</code> computed then; after two posts, none and the typed startup failure once; after that message, none</td>
  <td>none; no mint, no replenishment, no role or generation change</td><td>none, or the typed startup failure</td>
  <td>Review decision 4, selected for the design and not proved (§10 B-9); the recomputed <code>ready</code> is W1's</td><td>AC-29 (f), (j), (k)</td>
</tr>
<tr>
  <td>b3</td><td><code>bind</code></td>
  <td>stale: <code>Source</code> fails step 2'. An old same-root document passes it, reads as b1 or b2 and counts toward the current document's two posts (§10 B-9)</td><td>document live</td>
  <td>none</td>
  <td>none</td><td>none</td>
  <td>Q-1 (b); review decision 4</td><td>AC-29 (e), (i), (j)</td>
</tr>
<tr>
  <td>b4</td><td><code>bind</code></td>
  <td>unknown: no qualified document</td><td>none qualified</td>
  <td>none; nothing buffered</td>
  <td>none</td><td>the startup deadline fails the window</td>
  <td>Q-1 (b)</td><td>AC-29 (d)</td>
</tr>
<tr>
  <td>b5</td><td><code>bound</code>, Host→renderer</td>
  <td>new, document replaced before the post</td><td>retired</td>
  <td>none: rule 1 drops it</td>
  <td>none</td><td>that startup route fails</td>
  <td>Q-1 (a)</td><td>AC-29 (g)</td>
</tr>
<tr>
  <td>s1</td><td><code>send</code> or floor <code>invoke</code>, renderer→Host</td>
  <td>new: <code>Fresh</code>, ready role, free quota, free form</td><td>admitted</td>
  <td>required: one <code>send-result</code> or <code>invoke-result</code></td>
  <td>one reservation, released once on #540's path</td><td>first terminal wins</td>
  <td>#540 <code>:455-458</code></td><td>AC-27, AC-33 (a), AC-38 (a)</td>
</tr>
<tr>
  <td>s2</td><td><code>send</code> or <code>invoke</code></td>
  <td>new: <code>Fresh</code>, refused at step 3' or at capture</td><td>admitted, or no role</td>
  <td>required: one refusal</td>
  <td>none</td><td>that refusal is the number's only answer; the number stays used</td>
  <td>#540 <code>:603</code>, W1 for the post</td><td>AC-33 (g), AC-35, AC-37 (i), AC-38 (g), (h)</td>
</tr>
<tr>
  <td>s3</td><td><code>send</code> or <code>invoke</code></td>
  <td>used (r17 merges r16's s3 and s4): not greater than the form's watermark, whether or not a record of this document and form still holds it</td><td>admitted or retired</td>
  <td><strong>none, proposed for the merged row</strong>: <code>Refusal::UsedSequence</code> in #540's bounded diagnostics, no second on-wire result</td>
  <td>none; a live record is untouched</td><td>a live record's one terminal, if any; otherwise none</td>
  <td>Review decision 2 for a live duplicate; <strong>W1, not ruled on</strong> for the merge (§10 Q-17)</td><td>AC-33 (g), AC-37 (c), AC-38 (b), (c), (d), (f), (m)</td>
</tr>
<tr>
  <td>s4</td><td><code>send</code> or <code>invoke</code></td>
  <td>withdrawn in r17, merged into s3</td><td>not applicable</td>
  <td>none: review decision 2 refuses r16's required refusal, "fail closed with no second reply"</td>
  <td>none</td><td>none</td>
  <td>Review decision 2</td><td>AC-38 (f)</td>
</tr>
<tr>
  <td>s5</td><td><code>send</code> or <code>invoke</code></td>
  <td>stale: <code>document</code> is not the current nonce</td><td>admitted or retired</td>
  <td>none</td>
  <td>none; the watermark does not move</td><td>none here; an old record ends by the terminal table</td>
  <td>#540 <code>:601</code></td><td>AC-6, AC-30 (a), (b), AC-38 (i), (j)</td>
</tr>
<tr>
  <td>s6</td><td><code>send</code> or <code>invoke</code></td>
  <td>unknown: undecodable, no qualified document, or <code>Source</code> refused</td><td>any</td>
  <td>none</td>
  <td>none</td><td>none</td>
  <td>#540 <code>:601</code></td><td>AC-5, AC-26, AC-37 (a), (b)</td>
</tr>
<tr>
  <td>s7</td><td><code>send</code> or <code>invoke</code></td>
  <td>new, document replaced at the fence</td><td>retired (document)</td>
  <td>none: rule 1 has no target</td>
  <td>reservation released once</td><td><code>stale</code> on the <code>send</code> ledger; <code>invoke</code> has no form</td>
  <td>terminal table, W1 reading (§10 Q-14)</td><td>AC-33 (b), (d)</td>
</tr>
<tr>
  <td>s8</td><td><code>send</code> or <code>invoke</code></td>
  <td>new, role retired at the fence, or <code>Disconnected</code></td><td>retired (role)</td>
  <td>required: one <code>route-retired</code>, <code>not-dispatched</code> or floor error</td>
  <td>by the terminal table: role retired, the charge follows #540 §4.9; <code>Disconnected</code>, released inside the fence. Both have a zero-write proof and #540 holds charges "after ambiguous loss" (<code>:535</code>), so whether a fence-proven role-retired charge is released at once is the #540 owner's (§10 Q-17)</td><td>first terminal wins; no replay, no successor</td>
  <td>#540 <code>:320-322</code></td><td>AC-33 (c), (f)</td>
</tr>
<tr>
  <td>s9</td><td><code>send</code> or <code>invoke</code></td>
  <td>new, grant miss, <code>Full</code> or a closed Core queue</td><td>admitted</td>
  <td>required: one refusal</td>
  <td>reservation released once</td><td>that refusal</td>
  <td>#1191 AC5, terminal table</td><td>AC-9, AC-27, AC-33 (f)</td>
</tr>
<tr>
  <td>s10</td><td><code>send</code> or <code>invoke</code></td>
  <td>new, attempted, partial or unprovable write</td><td>retired</td>
  <td>required while the document lives: <code>route-retired</code>, <code>outcome-unknown</code> or <code>KELD-WV-013</code></td>
  <td>held to quiescence</td><td>no retry, no replay</td>
  <td>#540 <code>:605</code>, <code>:535-536</code></td><td>#540 §7.2 Q10</td>
</tr>
<tr>
  <td>c1</td><td><code>consumed</code>, renderer→Host</td>
  <td>new: exact key after the native half, disposition <code>consumed</code>, <code>no-listener</code>, or a registered <code>refused</code></td><td>admitted</td>
  <td>none: no wire form answers it</td>
  <td>one release (rule 4)</td><td>one <code>Deliver</code> REPLY, after both releases</td>
  <td>#540 <code>:322</code>, <code>:460-463</code></td><td>AC-27, AC-34, AC-36 (e), AC-40 (a)</td>
</tr>
<tr>
  <td>c2</td><td><code>consumed</code></td>
  <td>future: exact key before the native half</td><td>admitted</td>
  <td>none</td>
  <td>none</td><td>the record stays charged</td>
  <td>#540 <code>:531-534</code></td><td>AC-30 (f1)</td>
</tr>
<tr>
  <td>c3</td><td><code>consumed</code></td>
  <td>duplicate: key already released</td><td>admitted or retired</td>
  <td>none</td>
  <td>none</td><td>no second <code>Deliver</code> REPLY</td>
  <td>Reply items 1 and 2, #540 <code>:531-533</code></td><td>AC-30 (f3), AC-40 (b), (c)</td>
</tr>
<tr>
  <td>c4</td><td><code>consumed</code></td>
  <td>unknown: a key this document was never issued, a live window's own valid nonce included</td><td>admitted or retired</td>
  <td>none</td>
  <td>none</td><td>none</td>
  <td>Reply item 1, #540 <code>:531-533</code></td><td>AC-30 (f4), AC-41 (a)</td>
</tr>
<tr>
  <td>c5</td><td><code>consumed</code></td>
  <td>wrong direction: names a <code>message</code> number</td><td>admitted or retired</td>
  <td>none</td>
  <td>none</td><td>none</td>
  <td>Reply item 1, #540 <code>:532</code></td><td>AC-41 (d)</td>
</tr>
<tr>
  <td>c6</td><td><code>consumed</code></td>
  <td>stale: not the current nonce, no qualified document, or from a frame, which no registered event carries</td><td>admitted or retired</td>
  <td>none</td>
  <td>none</td><td>none</td>
  <td>Reply item 1, #540 <code>:532</code></td><td>AC-3, AC-41 (b), (c)</td>
</tr>
<tr>
  <td>c7</td><td><code>consumed</code></td>
  <td>new, disposition outside the codec set</td><td>admitted</td>
  <td>none: <code>Refusal::ConsumerCode</code></td>
  <td>none</td><td>the record stays charged until c1 or #540's 5,000 ms bound</td>
  <td>W1 (§8); its code set waits on §10 Q-16</td><td>AC-36 (a)–(d)</td>
</tr>
<tr>
  <td>c8</td><td><code>consumed</code></td>
  <td>exact key, role retired with the document live</td><td>retired (role)</td>
  <td>none</td>
  <td>the charge follows #540 §4.9</td><td>no second terminal, and no REPLY on a closed link</td>
  <td>Reply item 2, #540 <code>:322</code></td><td>AC-40 (e)</td>
</tr>
<tr>
  <td>d1</td><td><code>Deliver</code> CALL, Bun→Host→renderer</td>
  <td>new: current target, admitted role, free record</td><td>admitted</td>
  <td>required: one REPLY, after both releases</td>
  <td>one event record</td><td>first terminal wins</td>
  <td>Reply item 2, #540 <code>:322</code></td><td>AC-27, AC-34</td>
</tr>
<tr>
  <td>d2</td><td><code>Deliver</code></td>
  <td>stale: rule 1 drops the post, or the post fails</td><td>admitted</td>
  <td>required: one REPLY, <code>Stale</code> or <code>Refused</code></td>
  <td>released by that terminal</td><td>that REPLY; never retargeted</td>
  <td>#540 <code>:463-464</code>, <code>:609</code></td><td>AC-30 (f5)</td>
</tr>
<tr>
  <td>d3</td><td><code>Deliver</code></td>
  <td>document replaced after the post and before any <code>consumed</code></td><td>retired (document)</td>
  <td>required: one REPLY, <code>RouteRetired</code>, <code>OutcomeUnknown</code></td>
  <td>released once at the revocation (rule 4)</td><td>that REPLY</td>
  <td>W1, reading #540 <code>:320</code> (rule 4); it may conflict with <code>:322</code>'s hold until quiescence, the #540 owner's (§10 Q-17)</td><td>AC-30 (f6)</td>
</tr>
<tr>
  <td>d4</td><td><code>Deliver</code></td>
  <td>unknown or busy: invalid, or no free record, refused before admission</td><td>admitted</td>
  <td>required: existing <code>CallError</code> ERR</td>
  <td>none</td><td>that ERR</td>
  <td>#540 <code>:323</code></td><td>#540 §7.2 Q1</td>
</tr>
<tr>
  <td>d5</td><td><code>Deliver</code></td>
  <td>no receipt within 5,000 ms, or the link retired</td><td>retired</td>
  <td>permitted: best-effort ERR; the link may close with no on-wire reply</td>
  <td>held until the owning work quiesces</td><td>first terminal wins; no second terminal; no retry after an unknown outcome</td>
  <td>Reply item 2, #540 <code>:322</code>, <code>:496</code></td><td>AC-36 (d), AC-40 (e)</td>
</tr>
<tr>
  <td>d6</td><td><code>Deliver</code></td>
  <td>duplicate: a correlation still pending</td><td>admitted</td>
  <td>none added: the canonical correlation owns it, and no second delivery starts</td>
  <td>none</td><td>first terminal wins</td>
  <td>Reply item 2, #540 <code>:322</code>, W1 reading</td><td>the canonical correlation's own tests</td>
</tr>
<tr>
  <td>r1</td><td><code>ReleaseConsumed</code> CALL, Bun→Host, renderer→Bun ledger</td>
  <td>new: matching charge</td><td>admitted</td>
  <td>required: <code>Released</code>, then one <code>send-result</code> under rule 1</td>
  <td>one release</td><td>the record's terminal; <code>Released</code> ends the control operation</td>
  <td>#540 <code>:321</code>, <code>:455-458</code></td><td>AC-27, AC-40 (f)</td>
</tr>
<tr>
  <td>r2</td><td><code>ReleaseConsumed</code></td>
  <td>duplicate, stale, unknown or wrong direction</td><td>admitted</td>
  <td>required: <code>Released</code>, which does not assert that anything was freed; nothing acknowledges it</td>
  <td>none</td><td>no second <code>send-result</code></td>
  <td>Reply item 1, #540 <code>:321</code>, <code>:531-532</code></td><td>AC-40 (f)</td>
</tr>
<tr>
  <td>r3</td><td><code>ReleaseConsumed</code></td>
  <td>role retired, link still open</td><td>retired (role)</td>
  <td>required: <code>Released</code></td>
  <td>the charge follows #540 §4.9</td><td>none added</td>
  <td>#540 <code>:322</code></td><td>AC-40 (f)</td>
</tr>
<tr>
  <td>n0</td><td><code>route-state: ready</code>, Host→renderer</td>
  <td>new: a role not yet announced to this document</td><td>admitted</td>
  <td>required: one post under rule 1; a <code>bound</code> post carrying <code>ready: true</code> counts as that announcement (§10 B-9)</td>
  <td>none: it is no credit</td><td>none</td>
  <td>#540 <code>:371</code>, <code>:559-560</code></td><td>AC-27, AC-38 (l)</td>
</tr>
<tr>
  <td>n1</td><td><code>route-state: ready</code>, Host→renderer</td>
  <td>duplicate: the role was already announced to this document</td><td>admitted</td>
  <td>none: dropped</td>
  <td>none</td><td>none</td>
  <td>W1 (rule 1, #540 <code>:492</code>)</td><td>AC-38 (m)</td>
</tr>
<tr>
  <td>n2</td><td><code>route-state: retired</code></td>
  <td>lost, or never enqueued</td><td>retired</td>
  <td>permitted, not required</td>
  <td>none</td><td>the bridge settles at the successor's <code>ready</code> (§4.3)</td>
  <td>#540 <code>:557</code></td><td>AC-38 (l)</td>
</tr>
<tr>
  <td>n3</td><td><code>send-result</code>, <code>invoke-result</code> at the bridge</td>
  <td>stale: late, or for a settled number</td><td>admitted or retired</td>
  <td>none</td>
  <td>none</td><td>ignored</td>
  <td>§4.3</td><td>AC-38 (m)</td>
</tr>
<tr>
  <td>n4</td><td><code>event</code>, a later <code>bound</code>, at the bridge</td>
  <td>stale: another <code>document</code>, or after the first <code>bound</code></td><td>admitted or retired</td>
  <td>none</td>
  <td>none</td><td>dropped</td>
  <td>§4.3</td><td>AC-8, AC-29 (i)</td>
</tr>
<tr>
  <td>l1</td><td>Listener registration; <strong>not a transport kind</strong></td>
  <td>repeated <code>on</code> or <code>once</code></td><td>not applicable</td>
  <td>none</td>
  <td>none</td><td>none: duplicates stay, and one removal removes one</td>
  <td>Reply item 3, #540 <code>:647-649</code>, #1154 C09</td><td>#1154's emitter tests</td>
</tr>
</tbody>
</table>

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
