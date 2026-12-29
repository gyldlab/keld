# Spec: worker-owned single-link blocking host CALL transport for Bun roles
Status: approved
Linear: GH-527 (#517) · Owner: @0monish · Updated: 2026-10-08

## 1. Goal & non-goals

A Bun role's main thread cannot block today without stalling its own link. The
`@keld/kipc` client is an event-loop `Bun.connect` client on the main thread
(`packages/@keld/kipc/src/transport.ts`), so a main thread parked in a blocking wait
stops reading. On macOS the host writer then fills the 8 KiB AF_UNIX send space and
fails `KELD-IPC-006` five seconds later (#418 arm A). Electron main-process code such
as `dialog.showMessageBoxSync` needs a blocking host call that returns a real host
value with no observable Promise.

This spec adopts **Design B**, which PANEL-P1 (#418) selected (resolution comment
6035712580; evidence on `research/electron-compat-map` at `46e59078`, under
`wayfinder/electron-compat/probes/panel-p1/`). A transport Worker owns the role
generation's one authenticated link for the whole session. It drains the link into a
bounded, ordered `SharedArrayBuffer` ring and wakes the parked main thread with
`Atomics.notify`. The observable outcome: a synchronous host CALL from the Bun main
thread returns the host's real REPLY, or throws a registered typed error. Host frames
that arrive during the park are kept in issue order and delivered after wake under the
wake-time rule in §4.6. The link never stalls while the main thread is parked.

Non-goals:

- the `showMessageBoxSync` facade and its re-entrancy behaviour (F06-T7, PANEL-D22);
- renderer `sendSync` (F04-A5, F04-T15), a different atom on the webview link;
- the `@keld/api` mirror primitive itself (F02-T2, #449). This spec only defines the
  ordering hook that the mirror relies on;
- any round-trip-time threshold. No performance number is a pass criterion (§9);
- principal minting, grants and the guard. The role's principal is unchanged;
- a second link, a second principal or a second endpoint per role generation;
- Linux and Windows qualification evidence. The contract is engine-neutral, the first
  proof is macOS, and T5 owns the other two operating systems.

## 2. Spec refs

- `docs/architecture/02-ipc.md` §1 (principal identity is link metadata; one link per
  role generation; KEL-75 role-instance contract), §2 (frame kinds, `ERR` payload,
  receiver semantics, backpressure), §7 (failure and lifecycle semantics). **This spec
  changes handle ownership.** The client end of the role's link moves from the Bun main
  thread to a transport Worker. The same PR amends arch 02 (listed in §4.12).
- `docs/architecture/01-overview.md` §1 item 2 (the app-process family; each child is
  a distinct host-minted principal with its own kipc link) and §5 (budgets).
- `docs/architecture/06-runtime-and-tooling.md`: Bun speaks kipc through the one
  TypeScript transport source. The Linux strict profile binds exactly `main.ts` and
  `kipc-transport.ts`. Not amended: ownership of the TypeScript source does not move.
- `docs/specs/kel136-generated-ts-app-link-transport.md`: one TypeScript transport
  owner (`FrameReader`, `WriteQueue`, `DirectedReader`). This spec extends that owner
  and does not add a second one.
- `docs/specs/kel133-kipc-receiver-semantics.md`: one validator, one canonical corpus
  (`crates/keld-ipc/tests/fixtures/receiver-semantics-v0.tsv`) and one digest. This
  spec adds corpus rows (§4.9).
- `docs/specs/kel75-principalized-bun-child-roles.md`: role generation, `RevokeAll`
  and crash paths. Unchanged; Worker death maps onto its natural-crash row.
- `docs/specs/kel139-macos-product-spine.md` AC6: quit order (accept and attribute,
  reply, quiesce and drain, revoke and close, terminate and reap).
- Evidence: #418 (PANEL-P1 resolution), #419 (PANEL-P2 resolution, re-entrancy row
  E3), #449 (F02-T2 mirror staleness contract). Implementation: #528 (F04-T18).

## 3. Acceptance criteria (binary, each becomes a test)

The "arm-B load" is #418's load. Main issues one blocking CALL. The host then writes a
10,000-EVENT burst and 1,000 more EVENTs at 100 per second (each a 64-byte frame), and
only then the REPLY. Main is therefore parked for about 10 s. Each criterion names its
negative control: the one mutation that MUST make the test fail.

1. **Link drains during a park.** Given a role parked in `callBlocking` under arm-B
   load against the real `keld_ipc::link::write_frame` writer, when the host writes
   every frame, then no write returns `KELD-IPC-006` and every frame is accepted.
   *Negative control:* moving link draining back onto the main thread makes the
   test fail with `KELD-IPC-006` after the platform send space fills (8,192 bytes on
   macOS). This test lands failing first in #528 with its expected status asserted.
2. **Synchronous result.** Given a parked `callBlocking`, when the host REPLY arrives,
   then the call returns the decoded host bytes synchronously, the returned value is
   not a thenable, and no listener has run yet. *Negative control:* removing the
   Worker's claim and publish (no compare-and-exchange on `BLOCKING` and no
   `REPLY_READY = 1`) makes the call end with `KELD-IPC-006` at its deadline. Removing
   only `Atomics.notify` is not a control for this design: main re-checks
   `REPLY_READY` after every heartbeat-sized slice (§4.5), so the reply still returns,
   up to one `WORKER_HEARTBEAT_INTERVAL_MS` later, and no criterion times that.
3. **Ordered replay.** Given arm-B load, when main wakes, then every EVENT written
   during the park reaches its listener after wake: count equal to the written count,
   sequence strictly increasing by one, zero gaps, zero duplicates. *Negative
   control:* dropping one record in the replay path makes the count and sequence
   assertion fail.
4. **Wake-time rule (§4.6).** Given a state fact for a channel with a registered
   applier, written during the park, when `callBlocking` returns, then a synchronous
   getter backed by that applier already shows the fact. That channel's listener runs
   only after the caller's synchronous continuation has finished, in issue order. A
   main-thread timer armed before the park records zero callbacks between park and
   return. *Negative control:* dispatching listeners inside the wake drain (before
   return) makes the listener-after-resume assertion fail (#419 E3).
5. **Link close: no fabricated reply.** Given a parked call, when the host closes the
   link without writing an `ERR`, then `callBlocking` throws `KELD-IPC-022`, returns
   no value, and records that precede the close are still delivered in order.
   *Negative control:* returning a default value (or a synthetic "closed" REPLY) on
   close makes the test fail.
6. **Generation retire.** Given a parked call on a channel whose reply waiter declares
   `ERR` (lifecycle, or a guarded channel), when the host retires the role generation
   while the link is writable, then the host answers the call with an `ERR` whose
   `CallError.code` is `KELD-IPC-023`, then closes the link, and `callBlocking` throws
   `KELD-IPC-023`. Given a parked call on the echo channel, then the host writes no
   `ERR` for it (KEL-133 keeps echo REPLY-only, §4.9) and the call throws
   `KELD-IPC-022` at the close; a host-written `ERR` on the echo channel closes the
   link with `KELD-IPC-005`, so that call also throws `KELD-IPC-022`. *Negative
   control:* a host that closes without the `ERR` on the lifecycle call makes the test
   observe `KELD-IPC-022`; a Worker whose echo reply policy admits `ERR` (for example
   the host-side `primary_echo_reply_waiter` shape, REPLY and `ERR`, selected for an
   echo call) admits the echo `ERR` and returns `KELD-IPC-023`, so the echo case fails.
   Selecting `reply_waiter` for an echo call is no longer this control: since #528 T1
   it refuses the echo channel with `KELD-IPC-005` (§4.7), so that selection fails
   closed and the call throws `KELD-IPC-022`, which the echo case cannot tell apart from
   the correct behaviour. A client that maps every EOF to `KELD-IPC-023` fails
   criterion 5.
7. **Quit.** (a) Given a parked blocking `Quit`, when the host accepts it, then the
   call returns the host's real `LifecycleResponse::Quit` bytes and the link closes
   afterwards. (b) Given another call written behind the accepted `Quit`, then the
   host answers it with `KELD-IPC-024` and never runs it. With the unbounded FS drain
   (§4.9), these are the CALLs the host receives behind the accepted `Quit`. The drain
   ends on the role's EOF, so this holds however late the host runs (#528 T2). The
   deterministic proofs are keld-core router tests: one buffers the CALL before the
   `Quit` completes; the other stalls the drain past its idle backstop before the
   role ends the link, and every buffered CALL still gets `KELD-IPC-024`. (c)
   (amended by #528 T3, coordinator decision on #636) The role's `Quit` is its last
   call. It never parks the caller (PANEL-P2, #419). The link closes the moment the
   Quit REPLY settles (`quitAndCloseLink`), so a call still pending then throws
   `KELD-IPC-022`, whose outcome is unknown (§4.4, as corrected by GH-1095): the host may
   have run a call the role wrote before its `Quit`. The host's drain
   ends at that EOF, not at a backstop.
   *Negative controls:* a host that closes without writing the Quit REPLY makes (a)
   throw `KELD-IPC-022`, so a client-synthesized Quit success fails (a); a drain that
   checks its idle backstop before every read answers none of the stalled drain's
   CALLs, so it fails (b); a Quit that does not close the link leaves the host
   waiting for EOF and ends the drain at its idle backstop, so it fails (c); a Quit
   that parks (`callBlocking`) keeps a timer set after `app.quit()` from running
   before the REPLY, so it fails (c).
8. **Worker death or wedge wakes immediately.** Given a parked call with a 30 s
   deadline, in each of three arms, then `callBlocking` throws `KELD-IPC-025`, not
   `KELD-IPC-006`, and the host observes link loss and takes KEL-75's natural-crash
   path for that generation. (a) *Orderly exit:* the Worker exits through its exit
   handler (a test-only uncaught error). A test counter shows main's liveness branch
   never ran: the exit handler's `STATE` compare-and-exchange woke it. *Control:*
   removing that compare-and-exchange leaves the wake to the liveness branch, so the
   counter is 1 and the arm fails. (b) *Abrupt termination:* the Worker is spawned
   with test-only fault data that makes it call `process.exit` N ms after it writes
   the blocking CALL, so `BLOCKING` is nonzero. `self.close()` is not an arm-(b) trigger: §4.5
   classes it as an orderly exit, whose handler runs. Main parks, then observes
   `KELD-IPC-025`. A test counter MUST show the Worker's exit handler did not run, so
   the wake comes from the liveness branch; a termination path that runs the exit
   handler does not satisfy (b). Only the test-only `openWorkerLinkForTest`, under
   `KELD_KIPC_TEST_HOOKS=1`, accepts fault data; the production Worker has no such
   message or option, and a release build has no hook code path at all (#528 T3). (c) *Wedge:* a test-only hook stops the
   Worker's event loop. *Control for (b) and (c):* removing the liveness check
   (§4.5) makes the call fail with `KELD-IPC-006` at its deadline, so the code
   assertion fails (#418 risk 1).
9. **No false liveness failure.** Given arm-B load for 5 runs, then no run reports
   `KELD-IPC-025`. *Negative control:* a Worker that stops advancing its heartbeat
   during the load makes the run report `KELD-IPC-025`.
10. **Bounded ring overflow.** Given a ring at its byte bound, or at its record bound,
    with no credit lane, when one more frame arrives, then the Worker stops reading,
    closes the link, and `callBlocking` throws `KELD-IPC-026`. Every record retained
    before the overflow is delivered in order, and the host observes link loss.
    *Negative control:* replacing fail-closed with drop-oldest or drop-newest makes the
    order and count assertion fail.
11. **Second link refused.** Given an authenticated role link, when the role calls
    `WorkerLink.open` a second time in the same realm, then the call throws
    `KELD-IPC-005` before any connect. When any thread or process connects again with
    the same `KELD_APP_LINK`, the OS refuses the connect (the locator was consumed at
    authentication), and the first link keeps working. *Negative control:* keeping the
    locator live after authentication makes the second connect succeed, so the test
    fails.
12. **Correlation match and one in-flight blocking call.** Given a pending blocking
    call with correlation id `c`, a REPLY for a different live id never satisfies it.
    A REPLY for an id that is neither pending nor abandoned closes the link with
    `KELD-IPC-005`. A late REPLY for an abandoned id is discarded and never returned.
    The one reachable path to a second blocking call is a state applier that calls
    `callBlocking` during the step-1 drain (§4.6), since no other code runs on a parked
    main. That inner call throws `KELD-IPC-005` before any write, although the Worker
    has already cleared `BLOCKING` at its claim, and the reply slot, `REPLY_AT` and
    `REPLY_LEN` are unchanged. The applier then throws, so the link closes and the
    outer call throws `KELD-IPC-022` (§4.4).
    *Negative control:* matching the "next REPLY" instead of the correlation id
    makes the abandoned-id case return the wrong bytes. *Second negative control:*
    an in-flight check that reads `BLOCKING` instead of main's flag lets the inner
    call write its CALL during the drain, so the no-write assertion fails.
13. **Deadline on every call.** Given `callBlocking` without a finite positive
    deadline no greater than `MAX_BLOCKING_CALL_DEADLINE_MS`, then it throws
    `KELD-IPC-005` before any frame is written. Given a host that never replies, then
    the call throws `KELD-IPC-006` at its deadline, the link stays up, and a following
    call succeeds. *Negative control:* an infinite default deadline makes the
    invalid-deadline case fail.
14. **No fabricated reply on any wake path.** Given each wake path (close, retire,
    Quit drain, Worker death, Worker wedge, overflow, deadline), then `callBlocking`
    throws the code listed in §4.4 and never returns a value. *Negative control:* any
    one path returning a default value fails the sweep. The sweep includes a close
    caused by a malformed inbound frame (`KELD-IPC-005`), for which the parked call
    throws `KELD-IPC-022` (§4.5), and a race in which main's liveness failure and the
    Worker's close both try to end the link: exactly one code is recorded, and it never
    changes afterwards.
15. **Receiver corpus.** Given the canonical TSV with the §4.9 rows, then Rust and Bun
    both replay it and print one digest. *Negative control:* changing the TypeScript
    `replyWaiter` rule without changing the TSV fails the Bun corpus test.
16. **Registered codes.** Given the six codes in §4.4, then each has a registry
    heading with crate, message and fix lines, and each is emitted from a scanned
    tree. *Negative control:* deleting one heading fails `error_registry`.
17. **Optional credit lane (T4 only).** Given protocol version 3 with credit enabled,
    under arm-B load and a ring smaller than the burst, then the host producer
    suspends at zero credit, no write returns `KELD-IPC-006`, the parked call returns
    its REPLY, and every EVENT arrives in order after wake. A malformed `GRANT` closes
    the link with `KELD-IPC-005`. A version-2 peer and a version-3 peer fail at
    `HELLO` with `KELD-IPC-002`, with no session. *Negative control:* enabling credit
    without the version bump makes the mixed-version test reach a session, so it
    fails.
18. **Reply space cannot be taken by EVENTs.** Given a parked call and a ring whose free
    bytes are smaller than the REPLY envelope (no credit lane), and separately, with
    credit enabled (T4), every credited channel at zero credit and the uncredited share
    full, when the host writes a REPLY whose payload is exactly `replyBytes`, then
    `callBlocking` returns those bytes, no `KELD-IPC-026` occurs, and every EVENT is
    delivered in order after wake. A blocking REPLY of `replyBytes + 1` payload bytes
    throws `KELD-IPC-026`. When a test hook stalls the Worker between its claim and
    `REPLY_READY` past the deadline, and releases it as soon as main's deadline
    compare-and-exchange has failed (signalled through a test word), the call returns
    the reply, never also throws `KELD-IPC-006`, and returns before the criterion-26
    watchdog reaches its limit. *Negative control:* storing the blocking reply as a ring record
    makes the first case throw `KELD-IPC-026`.
19. **No stranded ring record.** Given an unparked role, when the Worker appends a
    second EVENT while the dispatch task for the first is running (a test listener
    waits, through a test-only hook, until `W_RECS` has passed the second EVENT) and
    the host sends nothing more, then both EVENTs reach their listeners in order. A
    test hook runs each time a dispatch task returns without requesting another task,
    and asserts `R_RECS == W_RECS` there. *Negative control:* posting a `kick` only
    when the ring goes from empty to non-empty, with no re-check before idle, makes the
    first task return with the second EVENT appended and no task requested, so the
    hook's assertion fails on that return. No step depends on timing: the listener
    hook orders the append before the task returns. Given a first EVENT whose listener
    throws, then the second EVENT's listener still runs, the idle hook still sees
    `R_RECS == W_RECS`, the link stays up, and the thrown error is reported once, as
    an uncaught error in a later task (§4.6). *Second negative control:* letting the
    throw leave the batch before the cursors advance and `KICK` is reset leaves
    `KICK = 1` with the second EVENT undelivered, so the assertions fail.
20. **Outbound path.** Given a test hook that holds the Worker's message handling until
    `BLOCKING` is nonzero, when main sends EVENT `e1`, then an asynchronous CALL `c1`,
    then a blocking CALL `c2` (so all three are queued before the Worker handles any),
    then the host reads `e1`, `c1`, `c2` in that order, and `W_BYTES` and `W_RECS`
    advance for no outbound frame. *Negative control:* a Worker that writes a queued
    blocking CALL ahead of the frames queued before it makes the host read `c2` first,
    every run, so the order assertion fails.
21. **Per-frame inbound policy.** Given a role whose `receive` table declares EVENT
    channel `e` and the `echoReceiver` CALL receiver, when the host writes a REPLY whose
    correlation id is not in the Worker's pending-CALL map, then the link closes with
    `KELD-IPC-005`, `W_RECS` does not advance for that frame, and no listener, waiter
    or applier sees it. The same holds for an EVENT on an undeclared channel and an
    EVENT with a nonzero correlation id on `e`. A REPLY for a pending id, an EVENT on
    `e` and a host-originated echo CALL (KEL-142) are each admitted. A `PING` on any
    channel is echoed with its channel and correlation id and does not advance
    `W_RECS`. A `receive` table that repeats a channel, including one named only as an
    `alsoChannel`, makes `open` throw `KELD-IPC-005`. A REPLY whose id equals
    `BLOCKING` but whose channel differs from the pending CALL's closes the link with
    `KELD-IPC-005`, `REPLY_READY` stays 0 and the call throws `KELD-IPC-022`: the Worker
    validates against the pending map before it claims. *Negative control:*
    admitting every REPLY or `ERR` with a nonzero correlation id, without the map
    lookup, appends the unsolicited REPLY to the ring, so the `W_RECS` assertion fails.
22. **Bounded abandoned set.** Given a host that never replies, when
    `MAX_ABANDONED_CALLS` calls expire, then each throws `KELD-IPC-006` and the link
    stays up. When one more call expires, that call still throws `KELD-IPC-006` (main
    decides its deadline before the Worker sees the `abandon`), then the link closes,
    every other pending call and every later call throw `KELD-IPC-027`, and the host
    observes link loss. A late REPLY for any of
    the retained abandoned ids is discarded without closing the link. *Negative
    control:* an unbounded abandoned set leaves the link up after the extra expiry, so
    the following call does not throw `KELD-IPC-027` and the test fails.
23. **GRANT window (T4).** Given credit enabled, when the Worker's first `GRANT` on a
    credited channel declares `(frames, bytes)`, and a later `GRANT` would raise the
    host's outstanding credit on that channel above either value, then the host closes
    the link with `KELD-IPC-005` and writes no further EVENT. A `GRANT` that keeps
    outstanding credit within the window is admitted. *Negative control:* a host that
    checks each `GRANT` only against the total granted so far, with no declared window,
    admits the over-grant, so the test fails.
24. **No GRANT before `HELLO` (T4).** Given a Worker test hook that writes a `GRANT`
    before its `HELLO`, then the host rejects it under `server-pre-auth-hello` with
    `KELD-IPC-005` and no session exists. Given the real Worker, then its first `GRANT`
    is written only after it has validated the host's `HELLO` reply. *Negative
    control:* adding `GRANT` to the host's pre-authentication policy lets the hooked
    Worker reach a session, so the test fails.
25. **Power-of-two ring.** Given `ringBytes` of 3 MiB, then `WorkerLink.open` throws
    `KELD-IPC-005` before the Worker spawns; given 4 MiB, it opens. Given a test hook
    that starts every byte counter at `2^32 - 64`, then records that straddle the
    counter wrap are delivered intact and in order. In the same run a blocking reply
    arrives after the wrap, so its `REPLY_AT` is past `2^32` while facts before it are
    not: every fact before the reply is applied before return, and none after it. *Negative control:* removing the
    power-of-two check makes the 3 MiB `open` succeed, so the test fails. With that
    check removed, the wrap case also reads a record at the wrong position, because
    `2^32` is not a multiple of 3 MiB.
26. **No unbounded parked wait after a claim.** Given a parked call, when a test hook
    makes the Worker claim the reply and then skip the publish while its heartbeat
    timer keeps running, and separately throw inside the claim step, then
    `callBlocking` throws `KELD-IPC-025`, `STATE` records 25 and the link closes. A
    watchdog test thread counts `HEARTBEAT` advances after main's deadline
    compare-and-exchange fails, and the call MUST throw before that count reaches
    `2 * WORKER_LIVENESS_WINDOW_MS / WORKER_HEARTBEAT_INTERVAL_MS`. *Negative
    control:* removing the post-claim bound (§4.5) leaves main parked while the
    heartbeat advances, so the watchdog reaches its limit and the test fails. In the
    throw arm, with a 30 s deadline, the call throws `KELD-IPC-025`, and test counters
    show that main's post-claim branch never ran and its deadline compare-and-exchange
    never failed (§7 asserts no duration). *Second negative control:* removing the
    Worker's own 25 record on a throw (§4.5 step 2) leaves the wake to the post-claim
    bound after the deadline, so the counter assertions fail.
27. **Asynchronous replies and host CALLs are dispatched on main (§4.6).** Given two
    pending `call()`s, `c1` on the lifecycle channel (its reply waiter admits `ERR`,
    §4.7; an `ERR` on the echo channel closes the link, criterion 6) and `c2` on the
    echo channel, and a host that writes an EVENT `e`, then a REPLY for `c2`, then an
    `ERR` for `c1`, then `e`'s listener runs before either
    Promise settles, `c2` resolves with its REPLY bytes, and `c1` rejects with the
    `ERR`'s `CallError.code`. A late REPLY for a `call()` that already rejected with
    `KELD-IPC-006` leaves that outcome unchanged and the link up. Given a call handler
    set for the echo channel and a host echo CALL written while main is parked, then
    the handler has run 0 times when `callBlocking` returns and once afterwards, and the
    host reads exactly one frame for that CALL, carrying the CALL's channel and
    correlation id and the handler's kind and payload. Given an `echoReceiver` with no
    call handler set, the same host CALL closes the link with `KELD-IPC-005`, and every
    pending call throws or rejects with `KELD-IPC-022`. *Negative control:* a dispatcher
    that settles the oldest pending Promise instead of the one `header.corr` names
    resolves `c1` with `c2`'s bytes, so the test fails. *Second negative control:*
    starting call handlers in the step-1 wake drain (§4.6) makes the handler count 1
    when `callBlocking` returns, so the parked case fails. *Third negative control:*
    answering a CALL that has no handler with an `ERR`, or discarding it, leaves the
    link up, so the `KELD-IPC-005` assertion fails.
28. **Uncredited share overflow (T4).** Given credit enabled, every credited channel
    holding unused credit, a parked call, and the uncredited share (`ringBytes / 4`
    bytes or `ringRecords / 4` records, §4.8) full of retained frames, when the host
    writes one more uncredited frame (a lifecycle EVENT or an asynchronous REPLY), then
    the Worker stops reading, records 26, and closes the link; the parked call throws
    `KELD-IPC-026`, every retained record is delivered in order, and the host observes
    link loss. *Negative control:* checking an uncredited frame against the whole
    ring's free space instead of its share admits the frame into credited space, so
    the test fails.
29. **Credit shares are never empty (T4).** Given credit enabled with 2 credited
    channels, `ringRecords = 3` makes `WorkerLink.open` throw `KELD-IPC-005` before
    the Worker spawns (the uncredited share would be 0 records), and `ringRecords = 8`
    opens with shares of 2, 3 and 3 records. Credit enabled with an empty
    `eventChannels` set (`n = 0`) also throws `KELD-IPC-005` before the Worker
    spawns. *Negative control:* removing the empty-share check makes the
    `ringRecords = 3` open succeed, and removing the `n = 0` check makes that open
    divide by zero instead of throwing 005, so the test fails.

## 4. Design

### 4.1 First-principles and reuse decision

Atomic decomposition (root `AGENTS.md`). Each atom has its own evidence. FACT marks
something a probe or the repository shows. The PANEL-P1 probe is a scratch prototype
that links the real `keld-ipc` writer and the real `@keld/kipc` framing, on macOS
arm64, Bun 1.4.2. Its results are FACT for that prototype and platform only. INFERENCE
marks a design consequence that this spec's tests must confirm.

| # | Atom | Owner and boundary | Failure mode | Observable contract | Evidence |
|---|---|---|---|---|---|
| A1 | Link handle ownership | Transport Worker in the role process; owns the socket from connect to close | main thread blocks the link reader | criterion 1 | FACT: arm B 5/5, 704,043 B written, no `KELD-IPC-006`; arm A 5/5 stalled at 8,192 B |
| A2 | Identity and authentication | Host mints the endpoint and token (KEL-75); Worker sends `HELLO` | second link or second principal | criterion 11 | FACT: arm B second connect refused `ENOENT` 5/5; arch 02 §2 consumed locator |
| A3 | Authorization | Unchanged: host binds the link to the role principal and the guard decides per CALL | none added | no new capability | FACT: no grant or guard change in this spec |
| A4 | OS containment | Worker runs inside the role's process and strict profile; no new mount | a third staged file would widen the Linux strict mount | T3 Linux test: Worker entry is the staged transport file | FACT: arch 06 binds exactly two files. INFERENCE: a self-entry Worker needs no new mount |
| A5 | Blocking wait and wake | main parks on one `Int32Array` word; Worker claims, publishes and notifies | lost wake | criterion 2 | FACT: arm B main woke once per call. The prototype's NC2 (no notify, `KELD-IPC-006` at deadline 2/2) does not carry over: its main waited out the whole remaining deadline in one `Atomics.wait` (`client/arm-b-main.ts:144` at `46e59078`), while this design waits in heartbeat slices. INFERENCE until criterion 2's claim-and-publish control passes |
| A6 | Ordered retention | one ring, written only by the Worker, freed only by main | drop, duplicate, reorder, or unbounded growth | criteria 3 and 10 | FACT: 11,000/11,000 in order 5/5; NC3 gap detected 2/2; 64 KiB ring fails closed 3/3 |
| A7 | Wake-time ordering | main-thread drain on wake | re-entrant user code while parked or before return | criterion 4 | FACT (#419 E3): Electron 44.4.5 runs no main-process JS during `showMessageBoxSync` and delivers queued work in order afterwards. INFERENCE: the two-cursor ring reproduces this |
| A8 | Lifecycle and revocation wake | host writes `ERR`, then closes; Worker publishes the close | hang or fabricated value | criteria 5 to 7 | FACT: E1 retire 5/5 typed wake; E2 real Quit reply 5/5 |
| A9 | Worker liveness | heartbeat word written by the Worker, checked by parked main | wake only at the call deadline | criteria 8 and 9 | FACT: worker death woke main only at its 3 s deadline, 2,503–2,504 ms after death, 2/2. The heartbeat is INFERENCE until criterion 8 passes |
| A10 | Deadline | caller-supplied, enforced by main | unbounded park | criterion 13 | FACT: NC2 deadline expiry 2/2 |
| A11 | Optional credit | `GRANT` from the Worker to the host producer | writer stall, or an unbounded host producer queue | criterion 17 | FACT: arm B+C 3/3 passed, with 9,976 EVENTs deferred at the host producer. The payload is INFERENCE (#418 risk 3) |
| A12 | Evidence provenance | PANEL-P1 artifact `s0-link-drain.json` at `46e59078` | prototype mistaken for product proof | #528 tests replace it | FACT: scratch prototype; per-frame allocation; counters valid only below 2^31; macOS only |

Hidden coupling promoted to explicit edges:

- A6 to A7: the ring is also the listener FIFO, so ring space is freed only when
  listeners are dispatched (§4.6);
- A8 to A6: an `ERR` written before close must reach main before the close. An
  asynchronous `ERR` and the close are in arrival order in the ring. A blocking `ERR`
  fills the reply slot before the Worker publishes the close, and main checks the slot
  before `STATE` (§4.5), so the earlier frame wins;
- A9 to A8: Worker death is also link loss at the host, so KEL-75's crash path runs.
  The heartbeat only decides how the parked caller learns of it.

Reuse:

- kept: `FrameReader`, `WriteQueue`, `DrainSignal`, `connectKipcSocket`,
  `validateReceivedHeader`, `decodeCallError` and `errorFromErrFrame` from
  `transport.ts`. `FrameReader` gains `end(err)`, which `connectKipcSocket`'s close
  handler calls: a peer close still returns the complete frames already buffered, in
  order, before reads fail, so criterion 5 does not depend on Bun draining
  microtasks between a socket's data and close callbacks (#528 T1). The KEL-133 validator, `write_call_error`, `CallError`, the consumed
  bootstrap locator, `FrameKind::Grant = 9` and KEL-75's crash and revoke paths;
- reused codes: `KELD-IPC-005` (session-contract violations) and `KELD-IPC-006` (an
  expired deadline, as in KEL-133 criterion 8);
- not reused: the prototype's `KELD-IPC-001` and `KELD-IPC-004` wake codes.
  `KELD-IPC-001` does not tell the caller that no reply was received and the call's
  host effect is unknown. `KELD-IPC-004` means a frame above `MAX_FRAME_LEN`. Each
  needs different fix guidance, so §4.4 registers new codes;
- `DirectedReader` parking (`MAX_PARKED_FRAMES = 8`) is superseded by the ring for
  Worker-owned links and removed when its last consumer migrates (T3). Two inbound
  ordering owners would be a DRY defect.

Named unmet requirement that justifies the change: the main-thread transport cannot
deliver a REPLY to a parked main thread (arm A and arm C, §4.11). Compatibility
fallback: the main-thread client path remains until T3 migrates the scaffold and
`@keld/electron`, then it is removed. No permanent fallback is required. Performance:
no claim is made (§9).

### 4.2 Ownership, process and crash facts

- One role generation has one link and one principal. The host mints both (KEL-75).
  The Worker is a thread inside the role process, not a principal. The host binds the
  accepted link to the role principal exactly as today.
- `WorkerLink.open` spawns the transport Worker before any connect. The Worker parses
  `KELD_APP_LINK`, connects, sends `HELLO` and owns the socket until close. The main
  thread never calls `connectKipcSocket` on a Worker-owned link.
- Every main-thread frame passes through the Worker: blocking calls, asynchronous
  calls, outbound EVENTs and every inbound frame. There is no side channel. The two
  directions use different paths. Outbound, main posts each frame to the Worker with
  native `MessagePort.postMessage`, in send order, using the existing owned
  cause/control port in the main-to-Worker direction. The Worker-to-main direction
  of that port still carries terminal causes; open/kick notifications retain the
  parent port. No second outbound frame queue or admission owner is introduced.
  The Worker writes each outbound frame with its one `WriteQueue`.
  The ring does not bound or order outbound frames: they keep KEL-136's per-frame
  `MAX_FRAME_LEN` bound and write order. Inbound, the Worker appends each frame to the
  ring, except the blocking reply, which goes to the reply slot (§4.3).
- The Worker entry is the staged transport file itself. No third file is staged or
  mounted. The entry branch is selected only by the marker that `WorkerLink.open`
  passes in `workerData`. "Not the main thread" is not enough: an application Worker
  that imports the transport MUST NOT start a link.
- Crash domains. Worker death leaves the role process alive but without a link. The
  transport converts it into terminal link loss: every later call throws
  `KELD-IPC-025` (or the code recorded first, §4.5), and the socket closes when the Worker dies. The host owns the crash
  decision through KEL-75's natural-crash path. No new crash owner is added.
- The Worker runs no application code. It imports only the transport module, and no
  user listener or applier runs on it.

### 4.3 Shared memory layout

One `SharedArrayBuffer` is allocated at `WorkerLink.open`. It is never resized and
there is no allocation per frame in the ring path. It holds a 64-byte control block of
`Int32` words, then the blocking-reply slot (`replyBytes`), then the ring.

```text
word  name        writer   meaning
0     SEQ         Worker   bumped + Atomics.notify on: reply slot filled, close, overflow, Worker exit
1     STATE       both     0 OPEN, else the KELD-IPC number that ended the link: 22, 25, 26
                           or 27. Set only by compareExchange(STATE, 0, code); the first wins
2     reserved    -        zero (the closing code lives in STATE, so it is set atomically)
3     W_BYTES     Worker   monotonic byte write counter (u32, modular)
4     A_BYTES     main     apply cursor: records before it have had their state fact applied
5     R_BYTES     main     dispatch cursor: records before it are dispatched; frees ring space
6     W_RECS      Worker   monotonic record counter (u32, modular)
7     R_RECS      main     records released by the dispatch cursor
8     HEARTBEAT   Worker   bumped every WORKER_HEARTBEAT_INTERVAL_MS of a parked call, and after every frame
9     BLOCKING    both     correlation id of the waiting blocking call, 0 when none; the
                           Worker claims a reply by CAS id->0, main abandons by CAS id->0
10    REPLY_READY both     Worker stores 1 after filling the reply slot; main stores 0 after copying
11    REPLY_KIND  Worker   2 REPLY or 3 ERR
12    REPLY_LEN   Worker   payload bytes in the reply slot, at most replyBytes
13    REPLY_AT    Worker   W_BYTES when the reply was claimed: the reply's place in issue order
14    KICK        both     1 while a dispatch task is posted or running, else 0 (§4.6)
15    reserved    -        zero
```

A ring record is the received 16-byte frame header followed by its payload, written
contiguously with wrap-around. Counters use modular `u32` arithmetic. `ringBytes` MUST
be a power of two, so a byte's ring position is `counter & (ringBytes - 1)` and stays
continuous when a counter wraps at 2^32. The ring byte capacity is at most 2^30, so
`(W - R) >>> 0` is never ambiguous. This removes the
prototype's 2^31 per-session limit. The Worker stores the bytes, then publishes
`W_BYTES` and `W_RECS` with `Atomics.store`. Main reads them with `Atomics.load`.

Bounds, fixed at open:

```ts
export const DEFAULT_RING_BYTES = 1 << 20;        // 1 MiB
export const DEFAULT_RING_RECORDS = 16_384;
export const DEFAULT_REPLY_BYTES = 1 << 16;       // 64 KiB blocking-reply slot
export const MAX_RING_BYTES = 1 << 30;
export const MAX_BLOCKING_CALL_DEADLINE_MS = 24 * 60 * 60 * 1000;
export const WORKER_HEARTBEAT_INTERVAL_MS = 100;
export const WORKER_LIVENESS_WINDOW_MS = 1_000;
export const MAX_ABANDONED_CALLS = 256;
```

The blocking call's REPLY or `ERR` never enters the ring. The Worker copies its
payload into the reply slot, which only that one call can use, so EVENTs, credit and
asynchronous replies can never take its space. A blocking reply whose payload is at
most `replyBytes` is therefore always delivered; a larger one is an overflow (§4.7).
`replyBytes` is an integer from 4,096 to `MAX_FRAME_LEN`. `ringBytes` is a power of
two from 65,536 to `MAX_RING_BYTES`, and `ringRecords` a positive integer. Any other
value makes `WorkerLink.open` throw `KELD-IPC-005` before the Worker spawns
(criterion 25). A frame whose envelope
is larger than the ring's byte capacity can never be retained, so it is an overflow
(§4.7), except compat EVENTs over 64 KiB, whose payload is beside the
[ring](gh545-document-sized-messages.md). Bulk stays on the bulk plane (arch 02 §3).
INFERENCE: the defaults hold #418's 704,000-byte, 11,000-record park with headroom.
The real event rate during a modal is UNKNOWN (#418 risk 2), so the defaults are open
question 1.

### 4.4 Typed errors

Reserved numbers. `KELD-IPC-018` to `KELD-IPC-021` are taken by #607 (merged; their
registry headings are on `main`), so this spec reserves `KELD-IPC-022` to
`KELD-IPC-027`. The registry rule (`docs/engineering/keld-error-codes.md`) fails a
heading that no scanned tree emits. The headings therefore land in #528 together with the code that emits them, and T1
adds `packages/@keld/kipc/src` to `SCAN_REL` in `crates/keld-cli/tests/error_registry.rs`.
That test today sees TypeScript codes only when Rust happens to emit the same string.
If #607 or another change takes these numbers first, #528 takes the next free numbers
and updates this table in the same PR.

| Code | Emitter | When | Message | Fix |
|---|---|---|---|---|
| `KELD-IPC-022` | `@keld/kipc` | the link reached EOF or an I/O error, or was closed for a `KELD-IPC-005` session-contract violation, while a call was pending, and no host `ERR` arrived for it | link closed before the host replied; no reply was received and the call's host effect is unknown | Treat the call as not answered. The role's link is gone: check the host log for the close cause, and do not retry on this link, because it cannot reconnect. |
| `KELD-IPC-023` | `keld-ipc` (host writes it with `write_call_error`) | the host retired this role generation before the call's handler finished | role generation retired before this call completed | The role instance is being replaced or stopped, and the call's host effect is unknown: its handler may have run. Do not replay it, here or from the successor generation, without an idempotency contract for that call. |
| `KELD-IPC-024` | `keld-ipc` (host writes it with `write_call_error`) | the host accepted `Quit` and its drain ended with this call still pending | session ended by an accepted Quit before this call completed | The application is quitting. Do not issue new work; finish only the shutdown path. |
| `KELD-IPC-025` | `@keld/kipc` | the transport Worker exited, or its heartbeat stopped for `WORKER_LIVENESS_WINDOW_MS`, while the role is open | transport Worker dead or unresponsive; the role's link is lost | The role has no link and cannot reconnect. Report the crash. The host restarts the role per its policy; check the role log for the Worker's last error. |
| `KELD-IPC-026` | `@keld/kipc` | a frame did not fit the ring's byte or record bound (with the credit lane, its share of them, §4.7), or a blocking REPLY or `ERR` payload was larger than `replyBytes` | parked ring or reply slot full; the link was closed rather than drop a frame | Raise `ringBytes`, `ringRecords` or `replyBytes` at `WorkerLink.open`, or reduce the host event rate toward this role. Retained events were delivered in order. (T4 adds "or enable the credit lane" to the registry heading when it lands.) |
| `KELD-IPC-027` | `@keld/kipc` | a call was pending, or was issued, after the Worker processed an `abandon` that exceeded `MAX_ABANDONED_CALLS` (the expiring call itself throws `KELD-IPC-006`) | too many unanswered calls; the link was closed rather than track another abandoned id | The host is not answering this role's calls. Check the host log for the stalled handler; raise call deadlines only if the host is slow rather than stuck. The role's link is gone and cannot reconnect. |

`KELD-IPC-023` and `KELD-IPC-024` are best effort (§4.9). The host writes
`KELD-IPC-024` for every CALL it receives behind an accepted `Quit` while the link can
carry it. A role whose `Quit` closes the link on its REPLY (#528 T3, §4.9) reads none of
those answers: its calls still pending then end as `KELD-IPC-022`, as does a call that a
§4.9 liveness backstop overtakes. The two codes do not mean the same (corrected by
GH-1095 §4.5, owner decision 2026-10-23).

- Only `KELD-IPC-024` proves non-execution. The host writes it for a CALL it read
  behind the accepted `Quit`, and it ran none of it. That is a host-side proof.
- A role-observed `KELD-IPC-022` at the close does not prove it. The call may have
  been written before the `Quit` and run by the host, and the role cannot tell which.

Callers MUST treat that `KELD-IPC-022` as outcome unknown and MUST NOT replay it.
This holds unless GH-1095's AT-B3 proves that the host runs no call written before an
accepted `Quit`.

Reused codes: `KELD-IPC-005` for a second `WorkerLink.open`, invalid open bounds or
an invalid `receive` table (§4.5), an outbound frame on channel 0, a listener or state
applier on a channel that `receive.eventChannels` does not name, a `callBlocking` from
any state applier (in the wake drain or a dispatch task, so no fact is re-applied), an
`ERR` whose payload is not a `CallError` (it closes the link), a second in-flight
blocking call, an invalid deadline, an unsolicited correlation id, a malformed `GRANT`,
an applier that throws, or a host CALL whose call handler is missing or fails (§4.6). An
applier or call handler that throws a typed `KELD-*` error closes the link with that
code as its cause instead (#528 T3: the real cause stands).
A `KELD-IPC-005` raised by an API call before any write is thrown to that caller. A
`KELD-IPC-005` that closes the link (an inbound frame the Worker rejects, a reused
correlation id, a throwing applier, a failed call handler) records `STATE = 22`, so
the parked call and every pending call throw `KELD-IPC-022`, whose detail names the
`KELD-IPC-005` cause; the cause is also written to the role log. `KELD-IPC-006` for an
expired call deadline. Only the
deadline leaves the link up, until the abandoned set is full (`KELD-IPC-027`, §4.5). A
late REPLY for a retained abandoned id is discarded.

### 4.5 Blocking call and Worker liveness

```ts
export interface WorkerLinkOptions {
  link: string;                     // KELD_APP_LINK text; parsed only in the Worker
  receive: WorkerReceiveTable;      // role-supplied inbound table (§4.7)
  ringBytes?: number;               // default DEFAULT_RING_BYTES
  ringRecords?: number;             // default DEFAULT_RING_RECORDS
  replyBytes?: number;              // default DEFAULT_REPLY_BYTES
}

/** Role-supplied inbound frames, beyond replies to its own calls; narrows, never grants. */
export interface WorkerReceiveTable {
  /** Channels on which the host may send EVENT frames (correlation id 0). */
  readonly eventChannels: readonly number[];
  /** Host-originated CALL receivers, named by KEL-133 constructor, at most one per channel. */
  readonly callReceivers: readonly WorkerCallReceiver[];
}

/** Names a KEL-133 constructor; the Worker builds the policy, never the caller. */
export type WorkerCallReceiver =
  | { readonly policy: "echoReceiver" }                        // KEL-142 host Echo CALL
  | { readonly policy: "privilegedCallReceiver"; readonly channel: number };

/** How main answers one host CALL: REPLY bytes, or an ERR's encoded CallError. */
export interface WorkerCallReply {
  readonly kind: typeof FrameKind.Reply | typeof FrameKind.Err;
  readonly payload: Uint8Array;
}

export class WorkerLink {
  /** Spawns the transport Worker, which connects and completes HELLO. At most once per realm. */
  static open(options: WorkerLinkOptions): Promise<WorkerLink>;
  /** Parks the calling thread; returns the host REPLY bytes or throws a KeldCallError. */
  callBlocking(channel: number, payload: Uint8Array, deadlineMs: number): Uint8Array;
  /** Same correlation and ring path, Promise-shaped, for non-blocking callers. */
  call(channel: number, payload: Uint8Array, deadlineMs: number): Promise<Uint8Array>;
  sendEvent(channel: number, payload: Uint8Array): void;
  /** Framework-only synchronous state applier; at most one per channel; never user code. */
  setStateApplier(channel: number, applier: (payload: Uint8Array) => void): void;
  /** Framework-only answer to host CALLs on a `receive.callReceivers` channel; at most one per channel. */
  setCallHandler(channel: number, handler: (payload: Uint8Array) => Promise<WorkerCallReply>): void;
  onEvent(channel: number, listener: (payload: Uint8Array) => void): () => void;
  /**
   * #528 T3: runs once after the link ended and every retained record was
   * delivered, with the typed failure that ended it, or the recorded code for
   * a plain close (022) or a lost Worker, full ring or abandoned cap (25 to 27).
   */
  onEnd(listener: (error: KeldCallError) => void): () => void;
  close(): void;
}

/**
 * #528 T3: the role's Quit, its last call. It never parks the caller; the link
 * closes the moment the REPLY settles (§4.9). It resolves on
 * `LifecycleResponse::Quit`, and any other REPLY rejects with `KELD-IPC-003`.
 */
export function quitAndCloseLink(link: WorkerLink, deadlineMs: number): Promise<void>;
```

`callBlocking`:

1. It validates the deadline: finite, greater than 0 and at most
   `MAX_BLOCKING_CALL_DEADLINE_MS`. Otherwise it throws `KELD-IPC-005`.
2. No blocking call may be in flight; otherwise it throws `KELD-IPC-005`. "In
   flight" is a main-only flag, never `BLOCKING`, which the Worker clears at its
   claim. Main sets the flag here and clears it only after step 4, in every outcome including a throw from the drain or the copy (a throw closes the link, so later calls throw the recorded code, never 005), so it covers the
   step-1 drain (§4.6) and the copy out of the reply slot; the slot stays owned by
   the outer call until then. Main
   allocates the correlation id (the rule is under "Pending-CALL map" below). Main
   stores the id in `BLOCKING` and posts the CALL to the Worker
   with `postMessage`, marked blocking. FACT: `postMessage` from a parked main reaches
   the Worker (#418).
   The Worker first selects and validates every REPLY or `ERR` against the
   pending-CALL map (§4.7), so a frame with an unknown id or the wrong channel closes
   the link and is never claimed. Only an admitted REPLY or `ERR` whose id equals
   `BLOCKING` is claimed, with
   `Atomics.compareExchange(ctrl, BLOCKING, id, 0)`. On success it stores `REPLY_AT =
   W_BYTES`, copies the payload into the reply slot, sets `REPLY_KIND`, `REPLY_LEN` and
   `REPLY_READY = 1`, then bumps `SEQ` and notifies. Claim, copy and publish run in one
   synchronous Worker step, and the Worker bumps `HEARTBEAT` only after it, so a
   claimed reply is either published or caught by the liveness check within
   `WORKER_LIVENESS_WINDOW_MS`. Any fault in that step (a thrown error, a skipped
   publish) makes the Worker record 25 in `STATE`. If the claim fails, the call was
   abandoned, and the frame is discarded like any late reply. The slot is
   empty whenever a claim can succeed, because main empties it before the call returns
   and only one blocking call is in flight.
3. Main loops on `Atomics.wait(ctrl, SEQ, seen, slice)`, where `slice` is the smaller
   of the remaining deadline and `WORKER_HEARTBEAT_INTERVAL_MS`. After every return it
   checks, in this order:
   - `REPLY_READY = 1`: apply facts up to `REPLY_AT` (§4.6), copy `REPLY_LEN` bytes out
     of the slot, store `REPLY_READY = 0`, then return the REPLY bytes, or throw
     `errorFromErrFrame` for an `ERR`;
   - `STATE` other than 0: throw the code it records (22, 25, 26 or 27);
   - `HEARTBEAT` unchanged for `WORKER_LIVENESS_WINDOW_MS`:
     `Atomics.compareExchange(ctrl, STATE, 0, 25)`, call `worker.terminate()` once main
     resumes, and throw the code `STATE` then holds (25, or the code the Worker
     recorded first);
   - the deadline passed: `Atomics.compareExchange(ctrl, BLOCKING, id, 0)`. On success,
     post `abandon(id)` to the Worker and throw `KELD-IPC-006`. On failure the Worker
     has already claimed the reply, so keep waiting for `REPLY_READY` under the same
     liveness check, for at most `WORKER_LIVENESS_WINDOW_MS` more. If it is still 0
     then, record 25 with `Atomics.compareExchange(ctrl, STATE, 0, 25)`, terminate the
     Worker once main resumes, and throw the code `STATE` holds. This post-claim bound
     does not depend on the heartbeat, so a parked wait never exceeds the deadline plus
     one liveness window (criterion 26). The one compare-and-exchange on `BLOCKING`
     decides between reply and deadline, so a call never returns after it has thrown.
4. In every outcome, `BLOCKING` is 0 and the reply slot is empty before the call
   returns or throws.

Link termination. Every side that ends the link does so with one
`Atomics.compareExchange(ctrl, STATE, 0, code)`, then bumps `SEQ` and notifies. A
parked main that sees `STATE` (or records 25 itself) loads `REPLY_READY` once more
before it throws: the Worker publishes a claimed reply before it records any code, so a
reply visible then arrived first and is returned (#528 T1 review). Frames main posted
before it recorded a code are still written in post order; the `close` main posts
after its own record ends the socket, and no inbound frame is retained after it. Only
the first succeeds, so the recorded code never changes and the Worker and main cannot
disagree about it. The Worker records 22 (EOF, I/O error or a link-closing
`KELD-IPC-005`), 25 (its own orderly exit, or a fault after a claim), 26 (overflow) or 27 (abandoned cap); main
records 25 (liveness failure) or 22 (a throwing applier or a failed call handler).
23 and 24 are never recorded: they arrive as host `ERR` payloads.

Pending-CALL map. The Worker is its one owner, because it writes every CALL. It adds
an entry `(corr, channel, blocking)` when it writes the CALL, and removes it when the
REPLY or `ERR` is claimed, appended or discarded. On `abandon(id)` (a blocking or
asynchronous deadline), the entry stays, marked abandoned, until its late reply
arrives and is discarded; an `abandon(id)` for an id no longer in the map is ignored.
At most `MAX_ABANDONED_CALLS` entries may be abandoned. The
abandon that would exceed that cap makes the link terminal: the Worker records 27,
ends the socket, and every other pending call and every later call throws
`KELD-IPC-027`. The call whose `abandon` crossed the cap has already thrown
`KELD-IPC-006`: the Worker is the one owner of the abandoned count, so main never
counts abandons itself. Correlation ids, the
one rule: main allocates every id, blocking or asynchronous, from one `u32` counter
that skips 0 and the ids of main's own unresolved calls. Abandoned ids are tracked only
in this map, not by main. A CALL whose id is still in the map (possible only after the `u32` counter
wraps) closes the link with `KELD-IPC-005` before it is written. An asynchronous
reply that the Worker appended before it processed `abandon(id)` is discarded by main,
which no longer waits on that id.

Worker liveness. This is the mechanism #418 risk 1 requires:

- *Orderly exit* (an uncaught error, `self.close()`, or the transport closing): the
  Worker's exit handler records 25 (or 22 when the transport closed first) through
  the `STATE` compare-and-exchange. The parked caller wakes at once. FACT (#528 T1,
  Bun 1.4.2, macOS arm64): a `node:worker_threads` Worker has no `self.close()`, so
  calling it is an uncaught error, and `process.exit` in a Worker runs that Worker's
  `process.on("exit")` listeners. The exit handler is therefore the Worker's
  `uncaughtException` and `unhandledRejection` handler; no `exit` listener is
  registered, so `process.exit` stays the abrupt arm (b) of criterion 8.
- *Abrupt death or a wedge*: the Worker bumps `HEARTBEAT` on a
  `WORKER_HEARTBEAT_INTERVAL_MS` timer and after each frame it handles. The timer runs
  from a blocking CALL until the Worker publishes its reply or handles its `abandon`,
  so an idle link has no timer (GH-1710). A parked main
  wakes at least once per heartbeat interval and throws `KELD-IPC-025` once the
  heartbeat has not moved for `WORKER_LIVENESS_WINDOW_MS`. The wake is bounded by the
  liveness window and does not depend on the call deadline.
- *Not parked*: main also listens for the Worker's `error` and `close` events. On
  either, main runs `Atomics.compareExchange(ctrl, STATE, 0, 25)`, which keeps any
  code recorded first, and the link is terminal. Pending asynchronous calls then
  settle by the §4.6 rule: retained records are delivered first, and each unresolved
  `call()` rejects with the code `STATE` holds.
- *Host side*: Worker death closes the socket. FACT: the host saw `KELD-IPC-001`
  broken pipe at once in both runs. The host handles it as role link loss (arch 02
  §7; KEL-75 natural crash). UNKNOWN: whether `terminate()` closes the socket of a
  Worker wedged in a synchronous loop (open question 2).

Rejected liveness options: waiting for the Worker `close` event (FACT: it cannot run
on a parked main; the probe woke only at its deadline), and host-only detection (the
host has no path to a parked main except the dead link).

### 4.6 Wake-time rule (mirror facts before return, listeners after resume)

No application JavaScript runs on the main thread while it is parked. Main is inside
`Atomics.wait`, and the transport Worker runs only transport code. Other application
Workers are separate threads and keep running; this rule makes no claim about them. This reproduces #419 E3: Electron 44.4.5 runs
no main-process JavaScript during `showMessageBoxSync`, then delivers queued work in
order and loses none. Issue order is the order in which the host wrote frames to the
link; the ring keeps arrival order, which is the same order on a stream.

The ring has two main-side cursors over one record sequence:

1. On wake, before `callBlocking` returns, main walks from `A_BYTES` up to
   `REPLY_AT`, the reply's place in issue order (§4.5). For each EVENT record it runs
   the channel's registered state applier, if one exists, then advances `A_BYTES`. It
   runs no listener and calls no user code. It copies the reply payload out of the
   slot. It does not apply facts that arrived after the reply: the caller sees host
   state as of the reply.
2. It requests one dispatch task (step 3). The task is an ordinary event-loop task,
   never a microtask, so it runs only after the caller's synchronous continuation. It
   walks from `R_BYTES` up to the `W_BYTES` it loaded when it started. For a record
   at or after `A_BYTES` it first runs the applier and advances `A_BYTES` past it. It
   then dispatches the record's listeners (a throwing listener is handled as below)
   and advances `R_BYTES` and `R_RECS`, which
   frees ring space. Invariant: `A_BYTES` is never behind `R_BYTES`, that is
   `((A_BYTES - R_BYTES) >>> 0) <= ((W_BYTES - R_BYTES) >>> 0)`. So the step-1 drain,
   which starts at `A_BYTES`, never re-applies a fact and never reads freed bytes.
3. One dispatcher, tracked by `KICK`. To request a task, a side sets `KICK` from 0 to
   1 with `Atomics.compareExchange`, and only the side that succeeds schedules it: the
   Worker posts one `kick` message after it publishes `W_BYTES` and `W_RECS`, and
   main schedules a `setImmediate` task. When a task has walked its batch, it stores
   `KICK = 0` and then loads `W_BYTES` again. If records remain, it requests another
   task the same way. All of these are sequentially consistent `Atomics` operations,
   so either the re-check sees a record that the Worker appended during the task, or
   the Worker's compare-and-exchange sees `KICK = 0` and posts a kick. A record is
   never left in the ring with no task requested, and each task yields to the event
   loop between batches. Parked and unparked delivery use the one dispatch cursor, so
   listener order is issue order whatever mix of the two occurs.

Dispatch by record kind. In step 2, after the applier step, the dispatch task handles
each record by its kind (criterion 27):

- EVENT: the channel's `onEvent` listeners run.
- Asynchronous REPLY or `ERR`: main looks up `header.corr` among its own unresolved
  `call()`s, the set the correlation counter skips (§4.5). A match is removed, and its
  Promise resolves with the REPLY payload or rejects with `errorFromErrFrame` for an
  `ERR`. With no match, main already rejected that call at its deadline. Main decides
  an expiry only after dispatching every record retained by then (rule below), so this
  record arrived after the decision and is discarded. The correlation id selects the Promise, never arrival order.
  A `call()` deadline is a main-thread timer. When it fires, main first runs the
  dispatch step (step 2) over the retained ring records, in issue order, exactly as
  the dispatch task would. Only if the call is still unresolved after that step, and
  `STATE` is still 0, does main remove the entry, reject with `KELD-IPC-006` and post
  `abandon(id)`, as `callBlocking` does. When `STATE` is not 0 the link has ended:
  the dispatch task that every end path requests rejects the call with the recorded
  code instead (falsifier: such a call rejects with `KELD-IPC-006`). Rationale (#528 T1, owner decision): timers cannot run while
  main is parked, and the order in which the event loop then runs an overdue timer
  and the dispatch task is unspecified (Bun 1.4.2 happened to dispatch first). A
  reply retained before the expiry decision is the call's answer whichever ran
  first. `abandon` is still sent only on an actual expiry, and listener order is
  unchanged: it is the same dispatch step, after resume. *Falsifier:* a reply
  retained before the expiry decision is reported as `KELD-IPC-006`, the
  failing-first case of `expiry_during_park_keeps_a_retained_reply` at `17a480bc`.
- Host CALL: main runs the handler that `setCallHandler` set for `header.channel` with
  the payload. When its Promise fulfils, main posts the returned kind and payload to
  the Worker. The Worker writes them with the CALL's channel and correlation id through
  its `WriteQueue`, like any outbound frame (§4.2). The record is released when the
  handler starts, so a slow handler holds no ring space. A missing handler, a rejected
  Promise, a kind other than REPLY or `ERR`, or a payload above `MAX_FRAME_LEN` makes
  the link terminal with `KELD-IPC-005`, recorded as 22 (§4.4). `setCallHandler`
  throws `KELD-IPC-005` for a channel that `receive.callReceivers` does not name, or a
  second handler on one channel. The answer rule stays with its owner: `@keld/api`
  adapts its existing module-private `resolveEchoCall` rule
  (`packages/@keld/api/src/echo-call.ts`), which already turns a missing or failing
  application handler into an `ERR` with `KELD-API-001`. In T3 it takes the payload
  instead of a `DecodedFrame`, drops its `validateReceivedHeader` call because the
  Worker has already validated the CALL (§4.7), and returns `WorkerCallReply`.
  `WorkerCallReply` replaces `EchoCallResult`, so the reply shape has one owner. The
  transport adds no error code.

No call handler starts and no `call()` Promise settles while main is parked, because
main does both only in the dispatch task. Once `STATE` is not 0 and the task has
delivered every retained record, each unresolved `call()` rejects with the code
`STATE` records.

A throwing `onEvent` listener is application code, not a transport fault, so it does
not end the link. The dispatcher catches the throw, finishes that record's other
listeners, advances `R_BYTES` and `R_RECS` past the record, and continues the batch.
After the batch's `KICK = 0` store and re-check (step 3), it rethrows the first caught
error in a new `setImmediate` task, so the error reaches the role's uncaught-error
handling and no record or `KICK` state is left behind (criterion 19).

**Scoped mirror amendment approved — 2026-10-24:** [GH-1142's exact-content
owner approval](https://github.com/gyldlab/keld/issues/1142#issuecomment-6374810328)
binds [technical proposal `ad857aa3`](https://github.com/gyldlab/keld/blob/ad857aa3e26b42ff9ffc7d22c6449d8ebe99c588/docs/specs/gh1142-mirror-fact-retention.md),
file SHA-256 `5fa690e57feafdf238ca16240b86242c9ab1ecdb76df65aab41b841f4d63fdd1`.
The following retention/source-failure correction preserves the existing ring,
terminal-cause and earlier-answer owners; production sources still need heap/alias qualification.

The ring remains the sole inbound-frame admission, issue-order and release owner
and the listener schedule. GH-531's mirror may retain exactly one successfully
decoded/applied fact per corresponding retained event until dispatch, removing its
entry before user callbacks and retaining no helper-held values at terminal
finalization after earlier-record delivery. This is an explicit physical heap-retention exception,
not a second frame queue or independent backlog. Its count follows retained records;
its bytes require source-specific shape, heap-budget and alias/lifetime proof before
production attachment. An applier is synchronous and calls no user code. Source
decode/apply failure that wins the existing first-terminal-recorder transition has
cause `KELD-IPC-005`. Earlier retained answers still settle their pending calls;
parked or still-unanswered pending callers report the existing recorded terminal
code/cause. A prior terminal cause keeps priority. GH-531 §4.d owns the
derived facts; this section keeps the two-cursor order, listener isolation and release.

### 4.7 Bounded ordered ring and overflow

- The Worker validates each inbound frame before it appends it. One `ReceivePolicy`
  cannot cover a role's inbound mix, because it carries one correlation rule and at
  most two channels (`crates/keld-ipc/src/receive.rs`). So the Worker selects one
  existing-shape policy per frame, from the frame's kind and channel and the
  pending-CALL map (§4.5), then runs the unchanged KEL-133 validator under it. This is
  the shape of keld-ipc's host-side `validate_primary_app_header`: trusted state picks
  the policy, and wire bytes never select their own.

  | Inbound kind | Selected policy | Selector | No match |
  |---|---|---|---|
  | REPLY, `ERR` | for a CALL on the echo channel, the existing `echo_reply_waiter(corr)` (REPLY only, KEL-133 row 4, `receive.rs:194-199`); for any other channel, `reply-waiter:<channel>:<corr>`: the existing private `ReceivePolicy::reply_waiter` (REPLY and `ERR`, exactly `corr`), made public; `lifecycle_reply_waiter` already uses it | the pending-CALL map entry for `header.corr`, which supplies the CALL's channel | abandoned entry: discard and remove it, no append; no entry: `KELD-IPC-005` |
  | EVENT | `event-receiver:<channel>`: `lifecycle_event_receiver` with the channel as a parameter; `lifecycle_event_receiver()` becomes its channel-3 call, so one constructor remains | `header.channel` is in `receive.eventChannels` | `KELD-IPC-005` |
  | CALL | built only from `RECEIVE_POLICIES.echoReceiver` or `privilegedCallReceiver(channel)`, as `receive.callReceivers` names it; both pin the correlation rule to nonzero | `header.channel` | `KELD-IPC-005` |
  | `PING` | `lifecycle-event-receiver`, whose `allowPing` admits `PING` on any channel and correlation id (`receive.rs:428`), as `@keld/api` `link.ts` does today | kind only | flags or payload invalid: `KELD-IPC-005` |
  | any other kind | none | - | `KELD-IPC-005` |

  An admitted `PING` is never appended to the ring and reaches no user code. The Worker
  echoes it through its `WriteQueue` with the same channel and correlation id and an
  empty payload, as `@keld/api` and the host's lifecycle and primary readers do. The
  echo cannot loop: production hosts only echo `PING` and never originate one, and
  `WorkerLink` originates none.

  Channel arguments follow #613 (`docs/specs/gh508-kipc-channel-table.md`, criterion
  10): the public Rust constructors this spec adds or exposes (`reply_waiter`,
  `event_receiver`) take `&'static ChannelEntry` and return
  `Result<ReceivePolicy, IpcError>`, like #613's `privileged_call_receiver`.
  `event_receiver` refuses an entry whose class carries no host EVENTs, with
  `KELD-IPC-005`. When #613 is approved, #528 lands after it; if #613 changes that
  type first, #528 follows it. On the TypeScript side, channel values are #613's
  generated constants, never literals. `lifecycle_reply_waiter(corr)` and
  `lifecycle_event_receiver()` keep their current public signatures; both delegate to
  the constructors above with the lifecycle channel.

  *Fallback (retired):* #613 was approved and X05-T4 (#631) moved both constructors
  to `&'static ChannelEntry`; `event_receiver` admits by
  `ReceiveClass::carries_host_events`. The text below records the interim shape #528
  T1 shipped with. *Fallback if #613 is not approved:* this spec stands on its own. `reply_waiter` and
  `event_receiver` take today's `ChannelId` and still return
  `Result<ReceivePolicy, IpcError>`, and `WorkerLink` uses the current hand-held
  channel constants: echo = 1 (`ECHO_CHANNEL`) and lifecycle = 3
  (`LIFECYCLE_CHANNEL`), both in `keld-ipc` and in `@keld/kipc` `transport.ts`, and
  fs = 2. The fs channel has no named constant today (`ChannelId(2)` appears only in
  `keld-ipc` tests), so it reaches `WorkerLink` only as the role's
  `privilegedCallReceiver(channel)` argument, and this spec adds no constant for it.
  Lifecycle is the only channel with host EVENTs today, so under the fallback
  `event_receiver` refuses every other channel with `KELD-IPC-005`. `reply_waiter`
  refuses channel 0, which carries only `HELLO`, and the echo channel, whose caller
  waiter stays KEL-133 row 4's REPLY-only `echo_reply_waiter`, both with
  `KELD-IPC-005`; a Worker that selected it for an echo call therefore fails closed
  (#528 T1). The now-public `reply_waiter` MUST carry a doc comment stating its kinds,
  its correlation rule and the KEL-133 row it serves.

  A frame with no selected policy is validated against a policy that admits no kind,
  so the validator's own first check produces the `KELD-IPC-005` and no new detail
  string exists. A rejected frame closes the link before any append, so it never
  reaches a waiter, applier or listener. The `receive` table is supplied by the role
  (its framework code), not declared by the host. It only narrows what this Worker
  admits and grants nothing. The host still enforces its own policy on every frame
  the Worker writes: its KEL-133 receivers (`validate_primary_app_header` and the
  privileged receivers) admit or close, the guard decides each CALL, and the host
  alone decides which frames it sends. A role that declares too little closes its own
  link with `KELD-IPC-005`; one that declares more gains nothing. `WorkerLink.open`
  builds each CALL policy
  from its named constructor and throws `KELD-IPC-005` when any channel appears twice
  across `eventChannels`, the built policies' `channel` and their `alsoChannel`, or
  when a channel is 0. No caller-built `ReceivePolicy` object is accepted.
- Before appending, the Worker checks both bounds of the frame's share: free bytes for
  the frame envelope, and a free record slot. With no credit lane the share is the
  whole ring. With the credit lane (§4.8), an uncredited frame's share is the reserved
  uncredited share, and a credited EVENT's share is its channel's share; a frame never
  takes space from another share (criterion 28). If either check fails, the Worker
  stops reading, records 26 in `STATE` (§4.5), and ends the socket. The frame is never dropped silently and nothing already retained is
  discarded. Main delivers the retained records in order, and the pending blocking
  call throws `KELD-IPC-026`. FACT: a 64 KiB ring failed closed 3/3, and the first
  1,024 EVENTs replayed in order.
- Asynchronous REPLY and `ERR`, lifecycle frames and EVENTs share the ring, so one
  ordered path serves every inbound frame except the blocking reply. The blocking
  reply is kept in issue order by `REPLY_AT` and takes no ring space. A blocking
  REPLY or `ERR` whose payload exceeds `replyBytes` fails closed the same way, with
  26 recorded.

### 4.8 Optional ring backpressure through `GRANT` credit (T4)

Credit is not a transport alternative. It is an optional way to keep the ring from
overflowing by pausing the host *producer* instead of failing closed. FACT: arm B+C
passed 3/3; the bound moved to the host producer, which deferred 9,976 EVENTs.

- Direction: Worker to host, `kind = GRANT (9)`, `flags = 0`, `corr = 0`, `channel` =
  the credited EVENT channel.
- Payload v0, postcard:

  ```rust
  /// Additive credit for one EVENT channel, granted by the frame consumer.
  #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
  pub struct GrantCredit {
      /// Frames the producer may additionally send on `header.channel`.
      pub frames: u32,
      /// Envelope bytes (header + payload) it may additionally send.
      pub bytes: u32,
  }
  ```

- Credited channels are fixed by the host-declared channel table at open. The Worker
  reserves `ringBytes / 4` and `ringRecords / 4` for uncredited frames (asynchronous
  REPLY and `ERR`, host CALLs, lifecycle). Credit never suspends an uncredited frame,
  so one that does not fit this share fails closed with 26 (§4.7, criterion 28). The
  blocking reply needs no share, because it uses the reply slot (§4.3). The Worker
  splits the rest equally among the credited channels. All shares use integer
  division: the uncredited share is `floor(ringBytes / 4)` bytes and
  `floor(ringRecords / 4)` records, and each of `n` credited channels gets
  `floor((ringBytes - floor(ringBytes / 4)) / n)` bytes and
  `floor((ringRecords - floor(ringRecords / 4)) / n)` records; any remainder is
  unused. With the credit lane enabled, `WorkerLink.open` throws `KELD-IPC-005` before
  computing shares when there are no credited channels (`n = 0`), and before the
  Worker spawns when any share would be 0 records or smaller than one
  `16 + 1`-byte envelope (criterion 29). The first
  `GRANT` per channel declares that channel's window: both fields MUST be nonzero, and
  the host records them as the channel's maximum outstanding credit. The Worker writes
  it only after it has validated the host's `HELLO` reply. It grants freed capacity
  back to the owning channel as `R_BYTES` advances, never above the window.
- The host producer for a credited channel sends an EVENT only when its remaining
  credit covers one frame and the envelope bytes. Otherwise it suspends, and the link
  writer never blocks on it. A suspended producer MUST coalesce or bound its own
  backlog and report its own typed failure. That host-side budget belongs to KEL-80
  ("one authoritative budget"), not to this transport.
- The host closes the link with `KELD-IPC-005` for a `GRANT` with trailing bytes,
  both fields zero, a first `GRANT` with either field zero, a later `GRANT` that would
  raise outstanding frames or bytes above the declared window, or an uncredited
  channel. A `GRANT` before the role's `HELLO` is rejected with `KELD-IPC-005` by the
  existing `server-pre-auth-hello` policy, which admits only `HELLO`.
- Version handling: today no `ReceivePolicy` admits `GRANT`, so a version-2 peer
  rejects it with `KELD-IPC-005` and tears the link down. `HELLO` carries no
  capability field. The credit lane therefore ships only with `PROTOCOL_VERSION = 3`,
  a global bump of both peers, the hello scaffold copy and the corpus, as
  `crates/keld-ipc/AGENTS.md` requires for a shared endpoint. Version 2 and version 3
  fail at the header version check (`KELD-IPC-002`) before any session exists. T1 to
  T3 stay at version 2.

### 4.9 Wire and protocol changes

- Frame layout, kinds and flags: unchanged. Version 2 holds for T1 to T3. T4 bumps to
  version 3 for `GRANT` only.
- Receiver semantics: new corpus rows in the one TSV, with one digest update:
  - `reply-waiter:<channel>:<corr>`, for the existing `reply_waiter` made public
    (§4.7). It admits `REPLY` or `ERR` on the declared channel with exactly that
    correlation id, as `lifecycle-reply-waiter` already does for channel 3. No
    duplicate policy is added. Its `@keld/kipc` mirror is `replyWaiter(channel, corr)`,
    which `lifecycleReplyWaiter` then calls. The echo waiter keeps admitting `REPLY`
    only: KEL-133's table is not amended, and the Worker selects `echo_reply_waiter`
    for echo calls;
  - `event-receiver:<channel>`, the per-channel EVENT policy that the §4.7 table
    selects, with its `@keld/kipc` mirror `eventReceiver(channel)`, which
    `RECEIVE_POLICIES.lifecycleEventReceiver` then equals for channel 3. The selection
    itself is Worker code, tested by criterion 21; the corpus
    covers only the validator under each selected policy;
  - T4 adds `host-grant-receiver` rows, including over-window and pre-`HELLO` cases.
- `ERR` payloads: no change. `CallError` carries the new codes. A payload value is
  public-API review, not a version bump (`crates/keld-ipc/AGENTS.md`).
- Host behaviour: on retire or Quit, the host app-link router answers every call still
  pending after its drain step with `write_call_error` (`KELD-IPC-023` or
  `KELD-IPC-024`), then closes. It does so only on channels whose reply waiter declares
  `ERR`. A pending echo call gets no `ERR`, keeps KEL-133's REPLY-only rule, and
  observes `KELD-IPC-022` at the close (criterion 6). A handler that finishes during the drain sends its
  real REPLY. A real reply that comes before the close always wins.
  T2 (#528) makes the pending sets concrete in the keld-core router:
  - *Retire* (a revocation of generation g). The pending calls are g's admitted FS
    call and a `Quit` still waiting in its FS drain (the generation records that
    `Quit` until its REPLY). The `ERR` writes and the FS handler's own terminal write
    are ordered by the generation lock, so a real reply written first wins. Delivery
    is best effort: each `ERR` write is bounded by `HOST_ANSWER_BUDGET` (one
    `APP_LINK_READER_POLL`) instead of the writer's `APP_LINK_IO_DEADLINE`, so a role
    that stops reading holds the generation lock for at most one budget. A write that
    fails or times out marks the link lost: no later answer is attempted, the link
    closes as before, and the role sees `KELD-IPC-022`. Failed-write retirements send
    nothing.
  - KEL-89 auth pending calls admitted before accepted Quit may already have
    entered Native work: the host attempts `generation_retired` IPC023, whose
    host effect is unknown. Delivery remains best effort: a public WorkerLink
    closes on the Quit REPLY and may observe IPC022 if the answer is not retained
    before that close. The existing generation lock orders this against any real
    reply; only still-pending calls are answered. Physical Native owners/leases
    remain until Drained. IPC024 is reserved for calls newly read by the post-Quit
    drain, which are never executed.
  - *Quit* (macOS, Linux and Windows). The FS drain stays unbounded, so every admitted
    handler finishes and sends its real reply (KEL-130 durability). After the real
    `Quit` REPLY and that drain, the reader reads on until the role ends the link:
    the role's EOF is the drain's normal end. Each CALL received on
    an `ERR`-declaring channel gets `KELD-IPC-024` and is never executed; an echo CALL
    gets no frame. A frame that has already arrived is always read and answered,
    however late the host runs. Only liveness backstops end the drain otherwise:
    `HOST_ANSWER_BUDGET` without a byte, checked only on an idle poll, for a role that
    never ends the link; `APP_LINK_IO_DEADLINE` in total, for one that never stops
    sending; and an answer write that does not finish within `HOST_ANSWER_BUDGET`, for
    one that stops reading. The host then closes the link, so KEL-139 AC6's
    `reply -> quiesce/drain -> close` order holds.
    The role side (#528 T3; coordinator decision on #636, which replaced a
    half-close-then-read-to-EOF rule): the role's `Quit` is its last call, and the
    link closes fully the moment the Quit REPLY settles, on every OS
    (`quitAndCloseLink` in the transport; `LifecycleLink.quit` and the hello
    `AppLinkSession.quit` use it). The Quit is an asynchronous call that never parks
    the caller (PANEL-P2, #419: `app.quit` returns immediately). It resolves only on
    `LifecycleResponse::Quit`; any other REPLY rejects with `KELD-IPC-003`. A call
    answered by a record delivered before the close keeps that answer. A call still
    pending at the close ends as `KELD-IPC-022`: terminal, with an unknown outcome (§4.4,
    as corrected by GH-1095). The host reads EOF at once, so its drain ends there without waiting
    on a backstop (`QuitDrainEnd::PeerClosed`), and an answer it still writes to a
    CALL the role left behind the `Quit` fails (`EPIPE`, a reset or `NotConnected`)
    and ends the drain quietly as a lost link (`AnswerLost`): no error, no link-failure
    report, and the Quit tail goes on to the guardian and the UI Quit. *Falsifier:* a
    caller or contract that needs data after the Quit REPLY, or that must tell
    `KELD-IPC-024` apart from `KELD-IPC-022`. **Status (2026-10-23): the second
    limb is met.** GH-1095 §4.5 (owner decision Q3) requires callers to tell
    `KELD-IPC-024` (the host ran none of the call) from a role-observed
    `KELD-IPC-022` (outcome unknown). The close-on-REPLY design is unchanged. Its
    cost is that a call the host answered `KELD-IPC-024` reaches the role as
    `KELD-IPC-022`, which is Unknown. Whether to revisit this is a decision for
    the owner of this spec. The rejected alternative, a write
    half-close, needed `node:net` beside `Bun.connect` (FACT, Bun 1.4.2 macOS:
    `Bun.connect`'s `shutdown(true)` and `end()` close both directions of a Unix
    socket) and would only have turned `KELD-IPC-022` into `KELD-IPC-024`. A role that
    does half-close still gets the host's FIN: keld-ipc's
    Unix `shutdown_app_link` shuts the write half before the read half, so the role
    reads EOF at that close, before the `Quit` tail asks the guardian to stop it.
    FACT (macOS): `shutdown(SHUT_RDWR)` after the peer's half-close returns
    `ENOTCONN` before reaching the write half and sends no FIN (XNU
    `soshutdownlock_final`, `bsd/kern/uipc_socket.c` at `f6217f89`), which is why
    the halves are shut separately.
    Windows runs the same drain since the W1 fix (#1073, §10).

### 4.10 Platform notes and runtime seam

- macOS: the first proof. FACT: the send space is 8,192 bytes
  (`net.local.stream.sendspace`). The arm-B evidence is macOS arm64 only.
- Linux: the strict profile mounts exactly `/code/main.ts` and
  `/code/kipc-transport.ts`. The self-entry Worker MUST load from the latter. #528 T3
  adds the proof: `crates/keld-runtime/tests/linux_strict_boundary.rs`
  `worker_link_self_entry_runs_from_the_two_staged_files` opens a `WorkerLink` under
  the strict profile with only those two files bound, reports the Worker entry at
  `/code/kipc-transport.ts`, and round-trips an echo CALL and the Quit (Linux x86_64
  CI). Its negative control fails at the Worker's self-entry rather than at main's
  import: main imports a copy of the transport from the role root, then removes the
  copy before `open`. The Worker cannot reload its entry, `open` rejects with
  `KELD-IPC-025`, and the role never authenticates. T5 still qualifies criteria 1 to 14
  and 18 to 20 on Linux.
- Windows: a Bun Worker connecting with `Bun.connect({ unix: "\\\\.\\pipe\\..." })`
  is observed on CI windows-latest at #643 (`a9e5206c`). These pass with `WorkerLink`
  over the named pipe:
  - `keld-runtime::windows_primary_generation`;
  - `windows_lpac_app_link exact_package_grant_preserves_bun_hello_and_rejects_wrong_token`;
  - the hello `bun_echo created_template_*` cases;
  - `concurrent_hello`.

  T5 still qualifies criteria 1 to 14 and 18 to 20 on Windows.
- Runtime seam: before this change, the main thread owns the socket, the reader and
  the writer. After it, the Worker owns them and main owns the correlation counter,
  the cursors and the deadline. OS grants: none added. Crash domain: §4.2. Handle
  lifetime: the socket's lifetime is the Worker's lifetime. Value, error and order
  semantics: §4.4 to §4.6. Configuration is captured once, at `WorkerLink.open`.
- Capabilities and manifest (arch 03): none.

### 4.11 Rejected alternatives

- **Arm A, socket on the main thread (current).** FACT, 5/5: the host accepted exactly
  8,192 B (128 frames), then `write_frame` returned `KELD-IPC-006` after blocking
  5,000–5,001 ms. The client saw 0 bytes during the park and no REPLY was possible.
- **Arm C, `GRANT` credit alone as the transport, socket on main.** FACT, 5/5: no
  `KELD-IPC-006`, but the producer was suspended 12,002–12,006 ms, and the REPLY
  arrived only after wake (10,007–10,021 ms). Credit cannot deliver a REPLY to a
  parked reader. It is kept only as §4.8.
- **A second link per role (for example, one owned by a Worker beside the main-thread
  link).** It mints a second principal or a second binding for one role generation.
  That breaks KEL-75's one-link-one-generation binding and arch 02 §1, and principal
  minting is architecture. FACT: Design B never needs one, and the second connect was
  refused `ENOENT` 5/5. A draft that opens a second link to avoid the stall is
  rejected at the wire-protocol review gate.
- **Inverse ownership (app main module in a Worker, transport on main).** It was a
  fallback only if arm B failed, and arm B passed. INFERENCE (#418 packet): app code
  would see `isMainThread = false` and Worker-specific process semantics, which are
  compatibility hazards for corpus dependencies.
- **Waking only at the call deadline on Worker death.** FACT: this is what the
  prototype did, and it is #418 risk 1. Rejected in §4.5.

### 4.12 Architecture 02 sentences changed in this PR

- §1: one new paragraph, "Destination Bun-side link owner (GH-527, approved spec)", after the
  KEL-75 role-instance contract. It states Worker ownership of the client end, that
  every main-thread frame passes through the Worker, that outbound frames reach the
  Worker by `postMessage` while inbound frames arrive through its bounded ordered ring
  (the blocking reply through its reply slot), that a second link is refused, and that
  Worker death is role link loss. It also notes
  that v0 consumers still own the socket on the main thread.
- §2 "Backpressure", v0 sentence: two appended sentences. GH-527 gives `GRANT` its
  first payload: optional credit that the Worker sends to the host, bounding the
  host's EVENTs to the role by free ring space. It ships only behind a
  protocol-version bump.
- §7 "App-role crash": two appended sentences. Transport Worker death is that role's
  link loss, and the parked caller wakes with `KELD-IPC-025`, not at its deadline,
  unless another code (22, 25, 26 or 27) was recorded first, in which case that
  first recorded code stands (§4.5).

### 4.13 Migration unit

- Callers: the hello scaffold `AppLinkSession` (`crates/keld-cli/templates/hello/src/kipc.ts`)
  and the `@keld/api` app-link owner `LifecycleLink` (`packages/@keld/api/src/link.ts`,
  `connect` at line 111) move to `WorkerLink` in T3. `@keld/electron/src/link.ts` only
  re-exports that owner and needs no change.
- Handlers: the host router changes only for §4.9 retire and Quit `ERR`s.
- Generated contracts: none (`keld gen` is not built). Persisted state: none.
- Temporary adapter: the main-thread `connectKipcSocket`, `FrameReader` and
  `DirectedReader` client path, owned by `@keld/kipc`. Removed in #528 T3: both
  consumers are on `WorkerLink`, `DirectedReader`, `MAX_PARKED_FRAMES` and
  `CLIENT_AWAIT_HELLO` are gone, and `FrameReader`, `WriteQueue` and
  `connectKipcSocket` remain only as the Worker's own reader, writer and connect. The
  removal check is a test (`transport.test.ts`, "the transport Worker is the only
  production connectKipcSocket caller").
- T3 additions (#528 T3; owner decisions recorded on #528):
  - `WorkerLink.onEnd(listener)` runs once, in a task after every retained record
    and pending-call rejection, with the typed failure that ended the link, or the
    recorded code for a plain close (022) or a lost Worker, full ring or abandoned
    cap (25 to 27). `LifecycleLink`'s `onLinkDead` and the hello idle wait for
    `LastWindowClosed` need it (public API).
  - `quitAndCloseLink(link, deadlineMs)` is the one owner of the Quit's request,
    reply check and close (§4.9). It is asynchronous and never parks.
  - An end that main records (`close()`, a failed applier or handler) always
    finalizes. Main takes the dispatcher itself, so a Worker wedged while holding
    `KICK` cannot leave calls or `onEnd` unsettled. After finalizing, main also
    terminates a Worker still alive `APP_LINK_IO_DEADLINE_MS` later, so it cannot keep
    the role running.
  - Release builds strip the test hooks: every hook site tests the build-time
    constant `KELD_KIPC_RELEASE`, `openWorkerLinkForTest` moves to the in-repo
    `src/test-hooks.ts`, and `src/release-build.test.ts` proves a release build
    (`KELD_KIPC_RELEASE` defined `true`, syntax minification) names no hook.
  - The transport is never bundled into an app entry. `WorkerLink.open` refuses
    with `KELD-IPC-005` in four cases, each with a test and a negative control:
    - it runs inside a transport Worker, because a bundle carrying app code would
      recurse;
    - the transport module is the process entry (`Bun.main`), whatever its name;
    - it runs from a file other than `transport.ts` or `kipc-transport.ts`;
    - its file is not stamped over its own bytes (#653, below).

    A build path (`keld build`) MUST keep that staged basename rule: no hashed chunk
    names and no `bun build --compile`. It MUST also stamp the transport file it
    stages (#653). `keld build` is not built yet (KEL-19), so no stamping code exists
    for it.
  - **Transport identity: the stamp (#653).** A transport Worker evaluates only the
    stamped canonical transport. The name checks above cannot ensure that: a bundle
    named `transport.js` that `main.js` imports passes all three, and before #653 the
    Worker's self-entry then evaluated that whole bundle, app code included.
    - **The stamp.** Line 1 of every file a transport Worker may evaluate is
      `TRANSPORT_STAMP_PREFIX` (`// @keld/kipc-transport sha256:`), followed by the
      lowercase hex SHA-256 of exactly the bytes after that line.
      - Owner: `transport.ts`. Its `stampTransport` writes the stamp, and its
        `verifyTransportStamp` checks it.
      - `bun run echo:generate` restamps the canonical file after every edit, and
        `echo:check` fails on a stale stamp.
      - `keld create` restamps the copy it writes, because it swaps in the release
        constant (`restamp_transport` in `crates/keld-cli/src/template.rs`). A Rust
        test pins that restamping the canonical file reproduces its TypeScript-made
        stamp.
    - **The check.** `WorkerLink.open` reads its own module's bytes through the
      module loader: a Bun text import of `import.meta.url`, the reader the Worker's
      self-entry uses, not the Node filesystem module, which KEL-71 keeps out of the
      scaffold. It verifies the stamp before the Worker exists, so a non-canonical
      file is refused before any transport Worker evaluates any of it. The Worker's
      self-entry is unchanged (§4.2).
    - **Why it holds.** A rename cannot forge it. A bundle cannot carry it by
      accident, because the stamp binds the stamped file's exact bytes, and a bundle's
      bytes differ even when the transport is its only module.
    - **What it does not cover.** The stamp binds bytes, not intent: a file someone
      restamps on purpose passes. The in-Worker check above still stops such a
      bundle from opening a nested link. The check reads the file, and the Worker then
      loads it again, so a same-principal swap between the two reads is not covered.
      That gains no authority.
    - *Rejected:* a structural check that the module exports only the transport
      surface. Its falsifier holds: a bundle that re-exports exactly that surface but
      also carries another module's top-level code passes, and the Worker would
      evaluate that code.
    - *Falsifier:* a `Bun.build` output, in any layout, that passes
      `verifyTransportStamp` without a deliberate restamp.
    - *Tests:*
      - In `transport-stamp.test.ts`: the canonical stamp; one changed byte and
        malformed stamps; a transpiled transport-only build refused unstamped and
        accepted restamped; and a restamped bundle stopped by the in-Worker check.
      - In `transport-stamp.test.ts`, the two reads told apart (each the other's
        negative control): a copy removed before `open` fails the stamp read with
        005 and spawns no Worker, and a copy removed by the test-only
        `beforeWorkerSpawn` hook, after the stamp check passed, fails only the
        Worker's self-entry with 025. The Linux strict pair in
        `linux_strict_boundary.rs` keeps that 025 self-entry proof under the
        strict profile.
      - In `worker-link.test.ts`:
        - **The NC.** An app bundle named `transport.js` is refused, and an
          evaluation counter shows that main's import was the bundle's only
          evaluation (1, where the pre-#653 code reached 2).
        - **A split build.** One that puts the transport in a hashed chunk is
          refused. (amended by #653)
  - `keld create` writes each app's transport with `KELD_KIPC_RELEASE` defined, so no
    created app can reach the test hooks.
- `@keld/electron`-visible behaviour changes in T3 (recorded in arch 04 and the
  compat scoreboard):
  - `app.quit()` never parks.
  - `app.whenReady()` (and `onLinkDead`) reject with the real cause code. A connect
    failure keeps its own code, a link that was up ends with the failure that ended
    it, and a plain close is `KELD-IPC-022`.
  - A failed connect, or a link that died before `Ready`, is sticky: every later
    `whenReady` and `quit` rejects with that same error, and connect is never
    retried.
- Permanent compatibility facade: none.

## 5. Boundaries

Implement in:

- `packages/@keld/kipc/src/transport.ts` and its tests (`WorkerLink`, the Worker
  self-entry, the ring, liveness, wake codes);
- `crates/keld-ipc/src/call_error.rs` (constructors for `KELD-IPC-023` and
  `KELD-IPC-024`), `crates/keld-ipc/src/receive.rs` and
  `crates/keld-ipc/tests/fixtures/receiver-semantics-v0.tsv` (§4.9 rows);
- `crates/keld-core/src/app_session.rs` and `crates/keld-core/src/lifecycle.rs` (the
  pending-call `ERR` on retire and Quit drain);
- `crates/keld-cli/tests/error_registry.rs` (`SCAN_REL`) and
  `docs/engineering/keld-error-codes.md`;
- T3: `crates/keld-cli/templates/hello/src/kipc.ts`, `packages/@keld/api/src/link.ts`
  (`LifecycleLink`, the real link owner; `@keld/electron` re-exports it), and the arch
  02, arch 06 and product-status current-state text;
- T4 only: `crates/keld-ipc/src/lib.rs` (`PROTOCOL_VERSION`), `frame.rs` and a
  `GrantCredit` codec.

Must not touch: `keld-guard`, principal minting and the KEL-75 role registry, the
workspace `Cargo.toml`, the KEL-53 attempt and lifecycle protocols, renderer
`sendSync`, the `showMessageBoxSync` facade, and the `@keld/api` mirror implementation
(F02-T2). The `@keld/api` app-link owner in `link.ts` is in scope for T3; the mirror is
not.

## 6. Tasks (each ≈ one PR; ordered; no placeholders — vertical slices only)

- [ ] T1 — #528 client: criterion-1 failing-first test, then `WorkerLink` with
  self-entry Worker, ring, two cursors, `callBlocking`, liveness, and codes
  `KELD-IPC-022`, `KELD-IPC-025`, `KELD-IPC-026` and `KELD-IPC-027` with registry
  headings and the `SCAN_REL` extension. Corpus rows. Criteria 1 to 5, 8 to 16, 18
  to 22 and 25 to 27 against
  the real `keld-ipc` writer on macOS (the credit case of 18 lands with T4).
- [ ] T2 — #528 host: `KELD-IPC-023` and `KELD-IPC-024` constructors and registry
  headings; the router answers pending calls on retire and Quit drain; host test that
  Worker death takes KEL-75's natural-crash path. Criteria 6, 7 and the host half of 8.
- [ ] T3 — migrate the hello scaffold and the `@keld/api` `LifecycleLink` (which
  `@keld/electron` re-exports) to `WorkerLink`; Linux
  strict self-entry mount proof; remove `DirectedReader` and the main-thread client
  path; update the arch 02, arch 06 and product-status current state.
- [ ] T4 — conditional: only when a consumer shows the ring bound is insufficient.
  `GrantCredit`, the version-3 bump, criteria 17, 23, 24, 28 and 29, and the credit case of 18.
- [ ] T5 — Linux and Windows qualification of criteria 1 to 14 and 18 to 20 on real
  hosts.

## 7. Test plan

| Criterion | Test |
|---|---|
| 1 | the Rust fixture host `crates/keld-ipc/tests/worker_link.rs`, which uses `keld_ipc::link::write_frame` with `APP_LINK_IO_DEADLINE` and drives the Bun role `packages/@keld/kipc/test/worker-link-role.ts`; failing first in #528. The host spawns the role because the CI Bun lane has no Rust toolchain while every cargo test runner has Bun. Cases that need no host are in `packages/@keld/kipc/src/worker-link.test.ts` |
| 2, 3, 5, 10, 12–14 | the same harness, one case per wake path; counts and sequence asserted exactly |
| 4 | the same harness with a test applier and listener recording a global step log; the expected log is `applier*, return, continuation, listener*` |
| 6, 7 | `keld-core` router tests (retire, Quit drain) plus a Bun end-to-end case |
| 8, 9 | per arm: an exit-handler error with a liveness-branch counter, a test-thread terminate, a wedge hook; five arm-B runs counting `KELD-IPC-025` |
| 11 | in-realm second `open`; second connect to the consumed locator |
| 15 | Rust `receiver_corpus.rs` and Bun `corpus.test.ts` on the one TSV |
| 16 | `cargo nextest run -p keld-cli -- error_registry` |
| 17 | T4 version-2 and version-3 mixed `HELLO` and credit runs |
| 18 | the criterion-1 harness with a small ring, a full-size reply and a claim-stall hook; the credit case in T4. A claim-first hook holds main's deadline compare-and-exchange until the Worker sets a `CLAIMED` test word, so the stall arm does not depend on the host round trip beating its 200 ms deadline; a variant with a 2 s host reply delay proves it |
| 19 | the same harness with a listener hook that holds the dispatch task until `W_RECS` advances; an idle-transition assertion hook |
| 20 | the same harness with a hook that holds Worker message handling until `BLOCKING` is nonzero, recording the host's read order and the ring counters |
| 21 | the same harness with a host that writes each listed frame; a Bun table test of the §4.7 selection |
| 22 | the same harness with a host that never replies, `MAX_ABANDONED_CALLS + 1` expiries, then late replies |
| 23, 24 | T4 Rust host tests with a scripted Worker peer for over-window and pre-`HELLO` `GRANT`s |
| 25 | a Bun `open` case for a 3 MiB ring; the 4 MiB open and a counter-start hook at `2^32 - 64` with a blocking reply after the wrap in the criterion-1 harness, because an open needs a host and a realm opens once |
| 26 | claim-then-skip-publish and claim-step-throw hooks with a heartbeat-counting watchdog thread; the same claim-first hook as criterion 18 for skip-publish, counters (post-claim, deadline and liveness branches) for the throw arm, and a 2 s host-delay variant of each |
| 27 | the criterion-1 harness with a host that answers two `call()`s out of order and writes an echo CALL during a park, recording a step log and the host's read frames |
| 28 | T4 harness with credit enabled, a small ring and a host that fills the uncredited share with lifecycle EVENTs |
| 29 | T4 Bun `open` cases with credit enabled and two credited channels, `ringRecords` 3 and 8 |

Anti-flake: no sleep is used for synchronization. The host's 100 EVENT/s pacing is load
generation only. Every assertion is a code, a count or a step log, never a duration. The
liveness test passes the code check whatever the wake latency, because a missing wake
surfaces as `KELD-IPC-006`. Unix socket paths stay under 104 bytes. Each platform-only
path is marked in T5.

T5 (#528, amended by #666): `crates/keld-ipc/tests/worker_link.rs` runs on macOS, Linux
and Windows against the platform's `BootstrapStream` (a Unix socket, or the KEL-101
named pipe), and the host closes with the production `shutdown_app_link`. The keld-core
router cases (criteria 6, 7 and the host half of 8) run on every OS on the shared
`primary_test_stream_pair`, except the Unix cases recorded in §10. A real platform
difference is a per-OS expectation that cites its OS fact, never a skip. Findings W2
and W1 are fixed (#1073): the Windows close keeps the bytes written before it, and
Windows runs the same post-Quit drain (§10 states what was measured). No case is gated
for either any more, and the write-then-close and criterion 7 cases run on Windows with
the Unix expectation. The CI `ubuntu-latest`
and `windows-latest` legs are the Linux and Windows evidence; a write-then-close case
is Windows evidence only together with its native every-CPU-busy record (§10), because
two or three green runs of it would prove nothing.

## 8. Review gates triggered

unsafe: none. **public API**: the new `@keld/kipc` exports (`WorkerLink`,
`WorkerLinkOptions`, `WorkerReceiveTable`, `WorkerCallReceiver`, `WorkerCallReply`, `setCallHandler`, `replyWaiter(channel, corr)`,
`eventReceiver(channel)`, the `replyBytes` option, the constants; from #528 T1 also
`selectInboundPolicy` with `InboundTable`, `PendingCallEntry` and `InboundAction`,
`WORKER_LINK_CONTROL`, `FrameReader.end`, and the test-only `openWorkerLinkForTest`,
`WorkerLinkTestHooks`, `WorkerBlockingFault` and `WORKER_LINK_TEST_WORDS`; from #528 T3
`WorkerLink.onEnd` and `quitAndCloseLink`, with `openWorkerLinkForTest` moved to the
in-repo `src/test-hooks.ts` and `DirectedReader`, `MAX_PARKED_FRAMES` and
`CLIENT_AWAIT_HELLO` removed; from #653 `TRANSPORT_STAMP_PREFIX`, `stampTransport` and
`verifyTransportStamp`, the test-only `WorkerLinkTestHooks.beforeWorkerSpawn`, and
`WorkerLink.open`'s refusal of an unstamped file, with keld-cli's
`TRANSPORT_STAMP_PREFIX` and `restamp_transport` (amended by #653)); `keld-ipc`'s
`ReceivePolicy::reply_waiter` made public with a doc comment, and its new
`ReceivePolicy::event_receiver`, both taking #613's `&'static ChannelEntry` (#528 T1
shipped the §4.7 fallback's `ChannelId`; X05-T4, #631, retired it) and returning
`Result<ReceivePolicy, IpcError>`,
with `lifecycle_reply_waiter` and `lifecycle_event_receiver` unchanged; and the new `CallError` codes.
permission model: none (no capability, manifest or mount change). dependency addition: none. **wire protocol**: new receiver
corpus rows, the host `ERR` on retire and Quit, the Worker as the link endpoint, and
(T4) the `GRANT` payload with the version-3 bump. Review rejects any draft that opens a
second link per role.

## 9. Perf impact

No performance number is a pass criterion, and this spec states no round-trip figure.
Budgets in architecture 01 §5 that could move: idle RSS (one extra Worker thread, a
1 MiB ring and a 64 KiB reply slot per role), cold start (Worker spawn before `HELLO`)
and the kipc small-message round trip (one extra thread hop). Bench to run: the architecture 01
§5.1 harness for those rows once it lands. Decomposition:

- census: one role, one link, arm-B load;
- work: one copy from socket chunk to ring (or to the reply slot), and one copy out
  for the reply;
- queue and copy: the ring is the only inbound-frame queue, bounded in bytes and
  records; the reply slot holds at most one reply. GH-531 permits additional physical
  heap retention of derived decoded facts until their existing record is dispatched.
  Their count/lifetime follows retained records; source-specific maximum shape,
  heap-budget and alias accounting is required before each production attachment.
  The ring's byte bound does not bound arbitrary decoded heap graphs.
- clock: none is asserted;
- statistic: none is claimed;
- artifact: `s0-link-drain.json` (#418) is prototype evidence only. Any later figure
  appears only under a registered metric id.

## 10. Open questions

Review notes (wire and public-API gate, recorded, not blocking): `setStateApplier` is
public on `WorkerLink`, so "framework-only" is a usage rule that the type does not
enforce; #449 should keep the `WorkerLink` handle out of application code. Outbound
frames are not bounded beyond `MAX_FRAME_LEN` per frame: the `postMessage` queue and
the `WriteQueue` promise chain are as unbounded as today's main-thread `WriteQueue`.

1. Confirm the default bounds (`1 MiB` ring, `16,384` records, `64 KiB` reply slot). The modal event rate
   is UNKNOWN (#418 risk 2). Recommendation: keep the defaults, and let F02-T2 or
   F06-T7 measure the real rate before any change.
2. After `KELD-IPC-025`, if `terminate()` does not close a wedged Worker's socket,
   should the transport also end the role process so the host's crash path runs?
   FACT (#528 T1, Bun 1.4.2, macOS arm64): `terminate()` of a Worker wedged in
   `Atomics.wait` closes its socket and the host observes link loss (criterion 8c);
   a busy-loop wedge behaved the same in a scratch probe that is not a committed test.
   T5 (#666): criterion 8c passes on `ubuntu-latest` and `windows-latest` too, so
   `terminate()` closes the wedged Worker's link there as well.
   Recommendation: yes. Exit the role process right after surfacing the error, since a
   role without a link cannot recover in place.
3. Confirm `MAX_ABANDONED_CALLS = 256`. Recommendation: keep it; a host that leaves
   that many calls unanswered is stuck, and criterion 22 proves the typed failure.
4. Confirm the liveness constants (100 ms heartbeat, 1 s window). Recommendation:
   keep them. Criterion 9 falsifies the window if it is too tight under load.

**T5 qualification record (#528 T5, #666).** CI's `ubuntu-latest`
and `windows-latest` legs are the real hosts.

| Criterion | Linux | Windows |
|---|---|---|
| 1–4, 8–10, 12–14, 18–20 (T1 harness) | pass | pass |
| 5 (a close without `ERR` throws 022 and keeps prior records) | pass | pass since the W2 fix (#1073), with every CPU busy (below) |
| 6 (retire answers pending calls with `KELD-IPC-023`) | pass | pass since the W2 fix (#1073): the non-reading router peer reads both 023s, and the Bun end-to-end case asserts the 023 only, with every CPU busy (below) |
| 7 (post-Quit calls get `KELD-IPC-024`, none run) | pass | pass since the W1 fix (#1073): the router case reads the Quit REPLY then the 024 and the router joins cleanly; the 7(a) Bun case's trailing CALL is drained, with every CPU busy (below) |
| 8, host half (Worker death fails the generation) | pass | pass |
| 11 (second open and second connect refused) | pass (`KELD-IPC-005`; role sees `ENOENT`) | pass (`KELD-IPC-005`; host-side open gets `ERROR_PIPE_BUSY`) |

The extra harness cases for criteria 21, 22 and 25–27 and the T3 cases also pass on
both OSes. Before the W2 fix, three cases that write and then close, and the
end-to-end criterion 6 case, rested on the role already having a read pending when the
host called `DisconnectNamedPipe`, and that inference failed under load. Native
Windows 11 runs, idle and then with one busy loop per logical CPU, gave these results
before the fix (2026-10-21, #666 low-finding follow-up) and after it (#1073):

| Case | Before: idle | Before: every CPU busy | After the W2 fix: every CPU busy |
|---|---|---|---|
| `bun_role_parked_on_fs_throws_023_when_the_host_retires` | 100/100 got the 023 | 5 of 60 got only the close (`KELD-IPC-022`) | 60 of 60 got the 023 |
| `criterion5_close_without_err_throws_022_and_keeps_prior_records` | pass | 10 of 10 lost the records (`EPIPE` on read); the role then waited for them until the kill switch | 20 of 20 pass |
| `on_end_reports_the_close_after_retained_records` | pass | 6 of 6 lost `event:1` (`EPIPE` on read) | 20 of 20 pass |
| `review_reply_published_before_the_close_wins` | pass | 1 of 6 lost the REPLY (`call-returned=false`) | 40 of 40 pass |
| `retire_answers_pending_fs_and_quit_calls_with_023_before_close` | read only the close (deterministic) | same | 20 of 20 read both 023s |

The after-fix column ran on 2026-10-28 on Windows 11 build 26300 with 16 logical CPUs.
With the old `DisconnectNamedPipe` restored as a temporary mutation, the same busy runs
failed again: criterion 5 failed 5 of 5, `onEnd` failed 5 of 5, retirement failed 5 of 5,
the REPLY case failed 1 of 10 and the end-to-end 023 case failed 2 of 15.

So W2 also lost data that a reading role should get, whenever its transport Worker
was late to read: the effect was not limited to a non-reading peer.

W1 and W2 were Windows production defects tracked by #1073; both are fixed (below).

- **Finding W1 (criterion 7, Windows) — fixed (#1073).** Windows had no post-Quit drain. After the
  Quit REPLY, its tail waited for the peer's close, and any byte was a fault ("app sent
  bytes after the terminal Quit reply", `await_windows_quit_peer_close_until`). So a
  CALL the role wrote before it ended the link fails the tail instead of getting
  `KELD-IPC-024`. Since T3 made `quit()` asynchronous, app code can write calls behind
  the Quit, so this affects real Windows apps, not only tests. Evidence before the fix:
  `quit_drain_answers_received_calls_with_024_and_runs_none` asserted the old Windows
  behaviour on `windows-latest`: the client reads the Quit REPLY but no
  `KELD-IPC-024`, the FS CALL never runs, and the router's join reports that fault as
  `KELD-CORE-037`. The
  criterion 7(a) end-to-end case
  `bun_role_blocking_quit_returns_the_real_reply_then_the_link_closes` meets W1 the
  same way: the role's echo CALL after its Quit fails the Windows tail, so its join
  also reports `KELD-CORE-037`, while the role still sees the real Quit REPLY and then
  `KELD-IPC-022`. Both cases shared one helper that asserted this on Windows (first
  observed natively on a Windows 11 host, 2026-10-21).
  - *Fix:* Windows runs `answer_calls_after_quit` and `drain_calls_after_quit`, and
    the Windows peer-close wait is deleted. `read_quit_drain_frame` is generic over
    `Read`, and the Windows stream already has the `HOST_ANSWER_BUDGET` write deadline.
    W1 needed W2, because the drain's 024 answers are also followed by the close.
  - *Check:* with the tests flipped and the host unfixed, three cases fail on Windows:
    `quit_drain_answers_received_calls_with_024_and_runs_none` reads no 024, and both
    `quit_drain_answers_are_bounded_when_the_peer_stops_reading` and
    `bun_role_blocking_quit_returns_the_real_reply_then_the_link_closes` report
    `KELD-CORE-037`. With the fix, they pass with the Unix expectation, as do
    `quit_drain_ends_quietly_when_its_answer_finds_the_role_gone` and
    `bun_role_closes_on_the_quit_reply_and_the_drain_ends_at_eof`; every CPU busy:
    20 of 20 runs of all five cases pass (Windows 11 build 26300,
    16 busy loops on 16 logical CPUs).
- **Finding W2 (criterion 6, Windows) — fixed (#1073).** The Windows host close
  (`shutdown_app_link` calling `DisconnectNamedPipe`) discarded a pipe's unread data,
  which Microsoft documents for `DisconnectNamedPipe`. So `KELD-IPC-023` answers
  written just before the close reached only a role that already had a read pending
  (CI run 37984265844: the non-reading criterion 6 case read no frame, `left: []`), and
  under load a reading role lost them too (table above).
  - *Fix:* the stream shutdown cancels its own pending I/O and retires the shared pipe
    HANDLE instead of disconnecting; each in-flight operation keeps its pin until it
    observes the cancel, so the HANDLE closes right after. If the cancel itself reports
    an error, the shutdown falls back to `DisconnectNamedPipe`, so I/O it could not
    cancel cannot keep the peer connected until that I/O's own deadline; that rare path
    discards unread bytes as before. A native probe with the
    production pipe flags (#1073, 1,380 runs, idle and every CPU busy, Rust and Bun 1.4.4
    clients) delivered every written byte with this close and none with
    `DisconnectNamedPipe` for a late reader; the peer then reads `ERROR_BROKEN_PIPE`
    (Bun: `close` without `EPIPE`). `CloseHandle` never waited (70 µs maximum). Not
    measured: data survival when the host process exits right after the close, and
    client read delays longer than about 0.6 s. The
    rejected route, a flush bounded by `HOST_ANSWER_BUDGET`, needs a thread to cancel a
    synchronous `FlushFileBuffers`. Admission-time closes of rejected or expired peers
    still disconnect, because discarding is their intent.
  - *Check:* `retire_answers_pending_fs_and_quit_calls_with_023_before_close` asserts
    the Unix expectation on Windows (deterministic: the test thread issues no read
    until the retirement has returned), the three write-then-close cases run on Windows
    again, and the end-to-end criterion 6 case asserts only the 023, each passing with
    every CPU busy (table above).
- **Unix by OS fact.** `quit_close_reaches_a_half_closed_role_before_the_guardian_stops_it`
  and `quit_drain_answers_every_buffered_call_after_a_host_stall_then_eof`: a named pipe
  has no half-close. On Windows, `quit_drain_ends_quietly_when_its_answer_finds_the_role_gone`
  covers a host stall with a buffered CALL read after the role's full close.
- **Windows case (#1073).** `retire_answers_are_bounded_when_the_peer_stops_reading` has
  a Windows case of the same name. The Unix oracle does not carry over, for two reasons.
  The standard library has no nonblocking named pipe. And an app-link deadline is per
  handle on Windows, so a getter on a clone is not an oracle (`AppLinkDeadlines`).
  The Windows case therefore works as follows:
  - It fills the host-to-role direction with pattern bytes, under a short write
    deadline, until a write cannot complete while nothing reads.
  - A test-only witness in `write_best_effort_answers` (`cfg(all(test, windows))`) reads
    the deadline on the writer itself before each answer. A duration assertion would
    break the anti-flake rule in §7.
  - It asserts that the one 023 ran under `HOST_ANSWER_BUDGET`, that retirement
    succeeds and closes the link, and that the role reads exactly the accepted pattern
    bytes (65,536, the pipe quota), then the close.

  Negative controls, each applied alone:
  - Leaving the writer's deadline in place records `APP_LINK_IO_DEADLINE`, and the
    retirement is held for about 5 s.
  - The old `DisconnectNamedPipe` close delivers 0 of the 65,536 queued bytes.
  - A fill that stops at 32,769 bytes lets the 023 fit, and the role reads its 313
    bytes after the pattern.

  Native Windows 11 build 26300 with 16 busy loops on 16 logical CPUs: 20 of 20 pass.
