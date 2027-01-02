# Spec: Second-instance handoff

- Status: draft
- Tracker: GH-524
- Owner: @0monish (approval pending)
- Updated: 2027-01-01
- Pin: 3ed167eb6442569cc423755f486e311bee957074

## 1. Goal & non-goals

A losing instance hands its arguments, working directory and `additionalData` to the primary.
The primary emits one `second-instance` event after `ready`. All of this is untrusted data.
The first qualification is macOS.

Non-goals:

- `open-file` and Dock clicks. They exist, and
  [packaging design section 4.9](gh1404-macos-local-app-packaging/design-documents.md) owns them.
- `open-url`. No scheme registration and no caller exist.
- `releaseSingleInstanceLock()`. No caller exists in the pinned app.
- Delivery across a Host crash.

## 2. Spec refs

- [GH-453](gh453-host-single-instance-verdict.md) owns the lock and the verdict.
- [GH-446](https://github.com/gyldlab/keld/issues/446), open on 2027-01-01, owns when the Host is ready.
- FACT: the facade refuses `additionalData`: `packages/@keld/electron/src/app.ts:507-517`.
- FACT: the facade never emits `second-instance`, and a listener gets `KELD-COMPAT-013`:
  `packages/@keld/electron/src/app.ts:68-88`.
- FACT: no lifecycle event carries a handoff: `crates/keld-ipc/src/lifecycle.rs:28-48`.
- Electron v44.4.5
  [app.md](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/app.md#event-second-instance),
  retrieved 2027-01-01: "This event is guaranteed to be emitted after the `ready` event of `app`
  gets emitted."
- Caller: pinned draw.io listens for it
  ([electron.js](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js#L1726)).

## 3. Acceptance criteria

### AC-1: One event after ready

- **Given:** The primary is still starting.
- **When:** A loser calls `requestSingleInstanceLock(data)` and then `app.quit()` at once.
- **Then:** The call returns `false`. The primary emits exactly one `second-instance` after `ready`, with event, arguments, working directory and `data`.
- **Negative control:**
  - **Single fault:** Return from the lock call before the primary Host admits the record.
  - **At-risk precondition:** The loser quits immediately and admission is held.
  - **Expected RED:** No event arrives.

A second mutation, emission before `ready`, must fail the order assertion. A repeated lock
call in one loser must add no event.

### AC-3: A received path grants nothing

- **Given:** The arguments name a file that the app may not read.
- **When:** The primary app reads it.
- **Then:** `keld-guard` refuses.
- **Negative control:**
  - **Single fault:** Add a read grant for a delivered path.
  - **At-risk precondition:** No earlier grant covers the path.
  - **Expected RED:** The read succeeds.

### AC-4: An over-budget record is refused whole

- **Given:** All other admission limits pass. The record without `additionalData` fits the remaining byte budget. The whole record does not.
- **When:** A loser submits it.
- **Then:** The call returns `false`. The primary emits no event for it, partial or complete, and records a diagnostic without its content.
- **Negative control:**
  - **Single fault:** Omit `additionalData` from the byte charge.
  - **At-risk precondition:** As given above.
  - **Expected RED:** The record is admitted.

After capacity returns, a different valid record arrives once.

### AC-10: The record limit holds

- **Given:** 64 small records are pending and most of the byte budget is free.
- **When:** A loser submits one more small record.
- **Then:** The call returns `false`. The primary emits no event for it and records a diagnostic.
- **Negative control:**
  - **Single fault:** Omit the record-count check.
  - **At-risk precondition:** The 65th record fits the byte budget.
  - **Expected RED:** The primary admits the 65th record.

### AC-6: Queued records end with their generation

- **Given:** Generation G1 has a queued record with a unique value.
- **When:** G1 ends and G2 subscribes.
- **Then:** G2 receives no event with that value. The Host records the drop.
- **Negative control:**
  - **Single fault:** Keep the G1 queue for G2.
  - **At-risk precondition:** The record is still queued when G2 subscribes.
  - **Expected RED:** G2 receives the value.

### AC-8: Only a qualified loser can submit

- **Given:** A process that is not an instance of this application knows the endpoint.
- **When:** It submits a record with the right application id.
- **Then:** The primary Host refuses it before the queue.
- **Negative control:**
  - **Single fault:** Accept the claimed application id as identity.
  - **At-risk precondition:** The sender knows the endpoint and the id.
  - **Expected RED:** The record reaches the listener.

Criteria numbers come from the reviewed draft. Section 1 excludes the subjects of the gaps.

## 4. Design

### D-1: Path of a record

The lock call blocks on the existing worker-owned blocking transport until the loser's Host
has a result. That Host submits one record to the primary Host. The primary Host authenticates
the sender, admits the whole record and delivers it on the lifecycle channel.

No ingress between two Hosts exists today. B-1 owns it. This spec selects no new transport.

### D-2: Bounds

At most 64 records and 64 KiB of encoded payload are pending in one primary generation. A
record keeps its charge until delivery or drop. A refused record is not queued and not
retried. The loser sends at most one record per process, so the primary keeps no replay table.

### D-3: Trust

Arguments, directory and data never create a grant. Diagnostics do not log them.

## 5. Boundaries

- Implement in: `crates/keld-core`, `crates/keld-ipc`, `packages/@keld/api`,
  `packages/@keld/electron`.
- Must not touch: `open-file` delivery, lock release, scheme registration.

## 6. Tasks

### T-1: Record the pending conformance cell

- **Blocked by:** none

### T-2: Deliver one bounded record

- **Blocked by:** T-1, B-1, B-2, #453 T-1

One slice for every AC, with the wire change in `docs/architecture/02-ipc.md`.

### T-3: Qualify two real processes on macOS

- **Blocked by:** T-2

## 7. Test plan & evidence

Order primary start, admission, loser quit and listener registration with explicit barriers.
AC-1 and AC-8 also need two real processes, because an injected facade event proves only the
consumer.

### E-1: Source inspection

- **Run:** Read the section 2 sources at the Pin and the Electron commit.
- **n:** 1 revision of each.
- **Environment:** Source only.
- **Limits:** No handoff exists, so none ran.

## 8. Review gates triggered

Public API, wire protocol, permission model.

## 9. Perf impact

No steady-state cost. A losing start waits for one admission reply.

## 10. Open questions, blockers & unknowns

### Q-1: Are 64 records and 64 KiB the limits?

Decision (2027-01-01, delegated by @0monish): yes. They are proposed product limits, not measured capacities. Electron
allows 32 MB, so record the smaller limit as a divergence.

### B-1: No authenticated ingress between Hosts

- **Status:** open
- **Owner:** Single-instance and IPC owners.
- **Impact:** T-2 cannot send a record.
- **Check:** An approved design names the endpoint, peer identity, reply, time bound and
  behavior at primary exit.

### B-2: The readiness contract is open

- **Status:** open
- **Owner:** GH-446 owners.
- **Impact:** T-2 cannot claim the order of AC-1.
- **Check:** GH-446 records its readiness contract, and T-2 tests against it.
