# Spec: Document-sized messages between a page and the app main

- Status: implementing
- Tracker: GH-545
- Owner: keld-ipc compat control and the `@keld/kipc` WorkerLink
- Updated: 2026-12-26
- Pin: f39e0fd2876ad3eba169864b300dce2df70c0dda

## 1. Goal & non-goals

An unmodified Electron editor sends whole documents through `ipcRenderer.send` and
`event.reply`. The first proof borrowed a 4,096-byte value limit from virtual ports, so
draw.io could not save past about 3.5 KB or open a 17.5 KB file. A document of up to
8 MiB now crosses in both directions, and a larger one is refused by name with the
file untouched.

Non-goals: streaming, shared memory, a larger numeric `invoke` payload (still 4,096
bytes, KEL-142), more than one document in flight per direction, Windows and Linux
renderer bridges.

## 2. Spec refs

Architecture 02 §1 and §3 (inline frames against the bulk plane); the
[WorkerLink spec](gh527-worker-owned-blocking-call-transport.md) §4.6 and §4.7. The
file API's 8 MiB content ceiling is in architecture 05.

## 3. Acceptance criteria

### AC-1: A document crosses whole, in order, beside a default ring

- **Given:** a role with the default 1 MiB ring and a state applier on the channel.
- **When:** an 8,400,896-byte compat EVENT arrives between ordinary EVENTs, and
  another arrives inside a blocking call.
- **Then:** the applier and then the listener each see exact bytes once, in wire order,
  and the ring is charged only 16 header bytes for each document.
- **Negative control:**
  - **Single fault:** let the applier read the payload from the ring.
  - **At-risk precondition:** the app attaches a state applier to this channel.
  - **Expected RED:** `detached-applied` differs and `detached-exact` is false.

### AC-2: At most one document waits beside the ring

- **Given:** a role parked in a blocking call with one undelivered document.
- **When:** the Host writes a second document.
- **Then:** the link fails closed with `KELD-IPC-026`, and the first is still delivered.
- **Negative control:**
  - **Single fault:** remove the outstanding-document check.
  - **At-risk precondition:** the first document has not been released.
  - **Expected RED:** the call does not end with `KELD-IPC-026`.

### AC-3: An oversize value is refused by name, never truncated

- **Given:** a value above the limit.
- **When:** the page sends it, or the main replies with it.
- **Then:** the sender learns the byte limit; nothing is written and the next message
  works. A page `request` with an error callback gets it there, once, after the call
  returns, because apps release their save lock only in a callback. Any other page call
  throws. The same error callback ends a request that can no longer be answered, because
  the app process ended, refused it or has no listener, and says that it may or may not
  have run. In the main, `event.reply` and `webContents.send` throw, so that the listener
  can still answer the page. The same holds for the depth and node limits, and for a
  type that Electron carries and Keld does not, such as a `Buffer`. A value that
  Electron cannot carry either is reported and not thrown, as Electron 44's own
  `WebFrameMain.send` does. A page call
  before the page is connected waits, in order and within the page's own call limit.
  FACT: Electron's preload script "will be loaded before other scripts run in the page".
  <https://github.com/electron/electron/blob/v44.4.5/docs/api/structures/web-preferences.md>,
  read on 2026-12-29.
- **Negative control:**
  - **Single fault:** remove the page-side bound.
  - **At-risk precondition:** the text is above the page limit.
  - **Expected RED:** the error callback never runs and the send does not throw.

## 4. Design

- **Facts.** Of the 155 diagrams bundled with draw.io, 46 exceed 4,096 bytes; the
  median is 2,840 bytes and the largest 3,436,350, which draw.io saves back
  uncompressed at 5.1 MB. The Host file API already bounds content at 8 MiB.
- **Limits.** Value 8,388,608 bytes; frame 8,400,896 (value plus 12 KiB of selectors).
  The 16 MiB global frame maximum is unchanged. `keld-core` asserts that the bridge and
  link limits agree. The page's own call is refused above 8,323,072 bytes of text,
  above 65,535 bytes in one object key, or above 17,235,968 bytes of escaped JSON in
  one call or in all its unanswered calls together. Quotes, backslashes and newlines
  double when escaped; other control characters grow sixfold, so text made of them
  meets the last limit first. Files that an app carries as text stop earlier: a binary
  file saved as one character per byte at about 5.5 MB, because half of those characters
  need two bytes, and a file opened as base64 at about 6.29 MB. The native queue of each window holds everything its
  page accepts. That bound is per window; the session has no separate byte cap.
- **Codec.** Tag 10 carries text above 65,535 bytes with a `u32` length. Every value
  that encoded before keeps the same bytes.
- **WebKit bridge.** Named Send and addressed events carry base64. For 3.4 MB in
  JavaScriptCore that costs about 7 ms, against about 53 ms for a JSON number array.
- **Beside the ring.** The Worker transfers a compat EVENT payload above 64 KiB on the
  private port before it publishes a header-only ring record. It forgets a released
  document at the next record, so ring positions may wrap. `recordBytes` owns the
  record size and `#recordPayload` owns the read; the payload is kept through its
  applier and delivery, then dropped with the record.
- **Rejected.** A larger default ring: every role would pay for it (16 MiB measured as
  16 MiB of resident memory at once). Chunking: it needs reassembly, partial-failure
  and ordering rules that one private transfer does not.
- **Waiting replies.** The role queues deliveries for the Host's one lane. It refuses
  past 4,096 deliveries or four documents of the largest size, so a page that stops
  consuming cannot grow the app main without limit.
- **Ownership, trust and crash domains:** No boundary change. Admission, Guard checks
  and one retained message per direction are unchanged.
- **Compatibility fallback:** not required; both ends ship in one SDK.

## 5. Boundaries

- Implement in: `crates/keld-ipc`, `crates/keld-wv`, `crates/keld-core` (compat router),
  `packages/@keld/kipc`, `packages/@keld/electron`.
- Must not touch: Guard policy, numeric `invoke`, frame header, the global frame limit.

## 6. Tasks

### T-1: Limits, codec, bridge encoding and the beside-the-ring payload

- **Blocked by:** none

## 7. Test plan & evidence

AC-1 and AC-2: `document_sized_event_keeps_order_beside_a_default_ring` and
`second_unreleased_document_fails_closed_with_026` in the keld-ipc `worker_link` tests,
with `a_document_after_two_gib_of_ring_traffic_is_still_admitted` for the wrap. AC-3:
`preload-runtime.test.ts`, the codec boundary tests and the `postbind_queue_limits`
tests in keld-wv.

### E-1: Signed draw.io on macOS

- **Run:** open, edit and save bundled templates; then two windows saving together.
- **n:** three saves per file; eight simultaneous rounds.
- **Environment:** macOS arm64, this change on the pin above.
- **Limits:** one Mac, one application; no Windows or Linux renderer.

## 8. Review gates triggered

Public API (limit constants), dependency (`base64` in `keld-wv`, already locked for two
other crates), wire protocol (codec tag 10 and the compat frame limit).

## 9. Perf impact

A role that never receives a document pays nothing new. No budget bench was run.

## 10. Open questions, blockers & unknowns

### U-1: Documents above 8 MiB

How often real users exceed it is unknown. The refusal names the limit, so a report will
show it; the bulk plane is the route if it matters. One reply that carries several
documents counts them together: draw.io lists the drafts of a crashed session that way
and ignores the error, so drafts above 8 MiB in total are not offered for recovery.

### U-2: A send the app main never answers keeps its page budget

If a listener takes a call and never replies, the page keeps counting that call until the
document or the app main ends. Once such
calls total 17,235,968 bytes of escaped text, for example two 8 MiB saves, the next large
one is refused by name; small calls still work. An app that always answers, as
draw.io does, does not reach this. Separately, a reply whose object key or Error text
exceeds 65,535 bytes throws in the sender's own call without naming that number.
