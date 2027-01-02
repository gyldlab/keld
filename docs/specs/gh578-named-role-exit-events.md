# Spec: Named-role child-process-gone events

- Status: draft
- Tracker: GH-578
- Owner: @0monish (approval pending)
- Updated: 2027-01-02
- Pin: 46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef

Linear: GH-578 (#517)

## 1. Goal & non-goals

Emit one truthful child-process-gone event for qualified crash/kill-class named-role termination, using supervisor facts and
preserving clean exit and primary/renderer separation.

Non-goals: Bun-primary, renderer and hidden engine helper events are excluded. utilityProcess exit and recovery policy stay with
their existing owners. Implementation remains parked.

## 2. Spec refs

- [Owning issue GH-578](https://github.com/gyldlab/keld/issues/578) and its latest public owner decisions.
- [Architecture 05](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/architecture/05-webview-and-native.md): native ownership, engine boundary and capability separation.
- [Runtime architecture](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/architecture/06-runtime-and-tooling.md).
- [App event facade](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/packages/@keld/electron/src/app.ts).
- [Lifecycle owner](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-core/src/lifecycle.rs).
- [Electron child-process-gone contract](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/app.md).
- [Named-role event issue](https://github.com/gyldlab/keld/issues/578).

Verified baseline (FACT): the issue requires real terminating-signal facts and forbids primary or renderer emission. The
supervisor records an exit code for each self-termination, and it is `None` for a signal death
(`crates/keld-runtime/src/lib.rs:552`). It records no signal number. So the signal-recording gap in the issue is still open.

All proposed API, schema, ownership and permission changes below are future contracts. This documentation PR changes no runtime
boundary and approves none of those changes.

## 3. Acceptance criteria

Run alternative negative faults independently.

### AC-1: Require a terminal owner record

- **Given:** an admitted named role terminated with a recorded SIGKILL
- **When:** the owning supervisor records its terminal result
- **Then:** exactly one event names that role and the approved killed reason.
- **Negative control:**
  - **Single fault:** Infer the reason from socket closure before wait status is known.
  - **At-risk precondition:** The link closes before the terminal owner records the wait result.
  - **Expected RED:** An event publishes a cause before the owner can attribute it.

### AC-2: No event for clean exit

- **Given:** a named role exits with status zero
- **When:** observed
- **Then:** no child-process-gone is emitted and the existing utility-process exit path remains
  responsible.
- **Negative control:**
  - **Single fault:** Emit gone for every child exit.
  - **At-risk precondition:** The terminal owner observes a clean exit for the named role.
  - **Expected RED:** A child-process-gone event is emitted for the clean exit.

### AC-3: Keep unrelated owners separate

- **Given:** the Bun primary or renderer dies
- **When:** existing owners handle it
- **Then:** this facade emits no named-role Utility row.
- **Negative control:**
  - **Single fault:** Classify every supervised or engine process as a Utility role.
  - **At-risk precondition:** The terminal event belongs to the primary role or renderer, not a
    named Utility role.
  - **Expected RED:** The facade publishes a named-role Utility row.

### AC-4: Deduplicate within a lifetime

- **Given:** duplicate observation or a role-name reuse in a new generation
- **When:** records arrive
- **Then:** deduplication uses the original lifetime and does not suppress or misattribute the new
  role.
- **Negative control:**
  - **Single fault:** Deduplicate forever by role name or PID alone.
  - **At-risk precondition:** Replay a terminal observation. In separate cases, reuse the role
    name in a new generation and reuse a numeric PID across different lifetimes.
  - **Expected RED:** A duplicate event appears or the new generation's genuine event is
    suppressed.

### AC-5: Do not invent a cause

- **Given:** a signal/exit cause cannot be determined
- **When:** evidence is produced
- **Then:** a non-zero exit maps to `abnormal-exit`. A death with no recorded cause gets no fabricated crashed/killed
  detail.
- **Negative control:**
  - **Single fault:** Map every nonzero code to crashed.
  - **At-risk precondition:** The owner records nonzero termination without a qualified cause
    class.
  - **Expected RED:** The event presents an unsupported crash cause as known.

### AC-6: Classify intentional shutdown

- **Given:** intentional host shutdown
- **When:** it kills a named role
- **Then:** the explicitly approved shutdown classification applies and no event policy is
  inferred from SIGKILL alone.
- **Negative control:**
  - **Single fault:** Treat the supervisor's intentional teardown as an unexplained application
    crash.
  - **At-risk precondition:** The owner records an intentional host shutdown with a named role
    present.
  - **Expected RED:** The result classifies the teardown as an unexplained application crash.

## 4. Design

### 4.1 Existing observer only

The current supervisor owns reap. It must first record the terminating signal. Consume its stable role/lifetime facts; do not
add a second waitpid/handle observer or replace cleanup. Proposed event contains existing role identity, Utility type and a reason derived from qualified cause. Electron's details also require `exitCode`.

### 4.2 Truth before delivery

Loss of a link is not proof of a signal. Deliver only after the terminal record identifies the class. Unknown outcomes stay
unknown/unsupported and must not be converted into an apparently precise crash reason. Separate intended supervisor shutdown from
unexpected death in the approved mapping.

### 4.3 Generation and event lifetime

Use one terminal event latch attached to the actual role lifetime. Retire it with that record; reuse of a role name or PID starts
a new lifetime. The current app event owner receives only valid in-session facts. No automatic event replay into a successor app
generation.

### 4.4 Migration

Extend the existing generated lifecycle event contract only after its owner approves the shape. Keep named-role utilityProcess
exit and the primary recovery owner intact. macOS/Linux signal evidence does not qualify Windows exit-code causes.

### 4.5 Evidence and implementation admission

Use the cited immutable source and re-read live owner claims before implementation. A public issue receipt is reported evidence,
not a test run performed by this drafting session. Reuse current owners and generated contracts; approval of this draft must not
silently approve an upstream draft dependency. Keep each unavailable native or policy prerequisite visible.

## 5. Boundaries

Future changes stay in supervisor-fact projection, existing lifecycle event schema and app facade. No new signal handler, reap
loop, process grant or native recovery behavior.

## 6. Tasks

### T-1: Pin the evidence and owner decisions

- **Blocked by:** none

- [ ] Record the terminating signal in the existing terminal-record owner; approve reason mapping including intentional shutdown and Windows
limitations.


### T-2: Implement the bounded contract

- **Blocked by:** T-1

- [ ] Implement projection/deduplication through the existing generated app event route with lifetime controls.


### T-3: Qualify the documented outcomes

- **Blocked by:** T-2

- [ ] Run named-role signal, clean exit, duplicate, primary, renderer and shutdown fixtures; publish only actually observed cause
classes.

## 7. Test plan & evidence

Every AC has a distinct observable and negative mutation in section 3. Map the resulting tests and evidence rows to GH-578;
preserve pending-fail/unknown status until the actual implementing commit passes the relevant fixture.

Use real child wait/exit receipts and distinguish signal death from normal nonzero exit. Synchronize observation and role-name
reuse. A fabricated terminal enum or killed test process without its owner receipt cannot establish event truth.

Runtime, native and original-app tests are planned, not executed. A documentation-only CI run does not prove platform behavior.

## 8. Review gates triggered

Public API, wire protocol and supervisor/lifecycle owner approval.

Status remains draft. Implementation admission requires the exact owning decisions in section 10 and approval of this contract.
Merging this draft is not that approval.

## 9. Perf impact

One event and bounded latch per terminal named-role lifetime; no polling or independent process census.

No numerical product performance claim is made without a reproducible pinned workload, environment and receipt.

## 10. Open questions, blockers & unknowns

The following decisions block implementation.

1. Approve signal recording in the supervisor, who owns that change, and the exact event projection.
2. Approve intentional-shutdown and unknown-cause behavior before enabling the event.
3. Keep Windows cause qualification and parked scheduling explicit.

Independent review must refute or fix concrete findings on the published revision. Remaining platform qualification is an
acceptance gap, not evidence of a completed feature.
