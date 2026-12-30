# Spec: Window close across a parked or recovered app role
- Status: draft
- Tracker: GH-529
- Owner: @0monish
- Updated: 2026-12-30
- Pin: 0eb3ce203187f35c5276a4237189c906a5220d5a

Program reference: GH-517. Approval is pending.
Publication: grouped future implementation pack; docs only, do not merge.

## 1. Goal & non-goals

Keep one pending close safe while Bun is parked in a blocking call and settle it after Bun resumes. If the role is lost instead,
use the existing recovery rules to retire the request exactly once and preserve the same native window for qualified recovery.

Non-goals: Forced-close user interface, preempting an OS call and modal-sheet recovery remain separate. This contract does not
make a wedged native call finish.

## 2. Spec refs

- [Owning issue GH-529](https://github.com/gyldlab/keld/issues/529) and its latest public owner decisions.
- [Architecture 05](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/05-webview-and-native.md): native ownership, engine boundary and capability separation.
- [Window close state machine](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/specs/gh531-window-registry-close-state-machine.md).
- [Worker-owned transport](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/specs/gh527-worker-owned-blocking-call-transport.md).
- [Recovery owner](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/specs/kel143-macos-generation-filesystem-recovery.md).
- [Registry implementation](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/crates/keld-core/src/app_session/window_registry.rs).
- [Close recovery owner issue](https://github.com/gyldlab/keld/issues/529).

FACT (current-main reconciliation): The issue's old KEL-143 Backlog/no-artifact wording is stale. Reuse the approved recovery owner.
The [registry/router tests](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/crates/keld-core/src/app_session/window_router/tests/close_policy.rs#L203-L295)
exercise one coalesced new close after role loss. The [facade fixture](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/packages/@keld/electron/src/browser-window-recovery.test-role.ts#L205-L252)
covers queued fact/close order and the veto request. The [native window fixture](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/crates/keld-host/tests/no_flag/macos/facade_window.rs#L1157-L1189)
covers recovered-window retention and veto. These are source/test mappings, not a fresh native parked-close receipt.
The [registry](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/crates/keld-core/src/app_session/window_registry.rs#L1485-L1487)
already coalesces repeated pending closes. The [router](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/crates/keld-core/src/app_session/window_router.rs#L2136-L2138)
handles that merged outcome silently. GH-529 still requires the single bounded diagnostic in AC-2.
KEL-143 distinguishes caller rejection from native retirement; a wedged synchronous operation can still stall recovery.

All proposed API, schema, ownership and permission changes below are future contracts. This documentation PR changes no runtime
boundary and approves none of those changes.

## 3. Acceptance criteria

Each binary criterion becomes a test. Run alternative negative faults independently.

### AC-1: Deliver one ordered close after unpark

- **Given:** Bun is parked, with a listener for one distinguishable state fact and a close listener on the same window.
- **When:** The host queues that fact, then queues one request from the native close button while Bun is still parked.
- **Then:** The same native window stays open through delivery of the close event while the listener's decision is pending.
  After the caller finishes its synchronous continuation, the listeners observe the fact once and then the close once on that
  window. Neither listener runs earlier. The close listener vetoes. The Host returns one `ReplyApplied` for the `CloseReply`
  with the same window and close sequence. The same window returns from `ClosePending` to `Open`.
- **Negative control:**
  - **Single fault:** In separate trials, drop the queued close, dispatch it before the fact, destroy the native window
    after unpark but before close delivery, or drop the valid veto reply before the Host applies it.
  - **At-risk precondition:** The host queues both records before the blocking call returns. Observe both listeners through
    the continuation and dispatch. For the reply fault, let the close listener send its veto for the original request.
  - **Expected RED:** The original window does not stay open through close delivery, the listener order or counts differ,
    or the veto does not settle that request once and return the same window to `Open`.

### AC-2: Keep one pending request and one diagnostic

- **Given:** One unanswered close request.
- **When:** The user repeats native close.
- **Then:** The request is not duplicated and one bounded diagnostic is emitted for that pending attempt.
- **Negative control:**
  - **Single fault:** Emit a diagnostic or enqueue a new request on every repeated click.
  - **At-risk precondition:** Repeat native close at least twice while the same request stays unanswered. Exercise each fault separately.
  - **Expected RED:** The repeat creates another request or more than one diagnostic for the pending attempt.

### AC-3: Cancel pending close on recoverable role loss

- **Given:** Recoverable role loss with a pending close.
- **When:** Retirement runs.
- **Then:** That request has one terminal cancellation disposition, the same native window survives and the successor
  receives no old CloseRequested.
- **Negative control:**
  - **Single fault:** Replay the request into the new role or destroy the window on recoverable loss.
  - **At-risk precondition:** Retire the recoverable role with a pending request and observe its successor and the original native window. Exercise each fault separately.
  - **Expected RED:** The successor receives the old request or the original native window does not survive.

### AC-4: Keep old replies from settling a successor request

- **Given:** An old reply arrives after retirement.
- **When:** The new role is authenticated.
- **Then:** The old reply cannot close or veto a new request.
- **Negative control:**
  - **Single fault:** Compare only window identity and omit role/request correlation.
  - **At-risk precondition:** Observe a new pending close on the same window after the new role is authenticated. Use the earlier reply as the negative input.
  - **Expected RED:** The old reply closes or vetoes the new request.

### AC-5: Distinguish caller timeout from native retirement

- **Given:** Native work has not returned.
- **When:** The caller deadline expires.
- **Then:** Its local request terminates once but recovery does not claim native quiescence or provision a successor
  early.
- **Negative control:**
  - **Single fault:** Use local timeout as proof the old native call and handles are gone.
  - **At-risk precondition:** Observe the caller deadline while original native work is still pending.
  - **Expected RED:** Recovery treats caller timeout as proof of native quiescence, or provisions a successor before actual native retirement.

### AC-6: Release window and request on fatal termination

- **Given:** Fatal session termination rather than recoverable loss.
- **When:** Cleanup runs.
- **Then:** The existing terminal owner releases the window and request once without applying the recoverable
  keep-window rule.
- **Negative control:**
  - **Single fault:** Keep windows alive after the session has selected fatal termination.
  - **At-risk precondition:** Observe fatal cleanup with a pending request and its live native window.
  - **Expected RED:** The original window survives fatal cleanup.

## 4. Design

### 4.1 Reuse three existing owners

GH531 owns the pending close state and native window identity. GH527's worker owns the single authenticated link and ordered
backlog while the app thread is parked. KEL-143 owns retirement and successor admission. This child connects their dispositions;
it introduces no second pump, worker, registry or deadline.

### 4.2 Pending record

Retain the current close correlation together with its authenticated role generation and host window identity. Only one is pending
per window. Repeated native requests are suppressed against that record, with one diagnostic bit scoped to its lifetime. A valid
reply or selected terminal cancellation consumes the record exactly once.

### 4.3 Park and failure

Being parked is not failure and does not authorize native destruction. Keep the close in the existing bounded transport/admission
capacity; overflow must use the existing typed backpressure disposition rather than dropping or allocating unbounded memory. Do
not replay a stale request after the generation boundary.

### 4.4 Recovery seam

On recoverable loss, revoke old dispatch and terminalize the old close locally before fresh role admission. Preserve native
window/document ownership. Native call completion and actual old-broker destruction remain KEL-143 prerequisites, even if the
caller has already received rejection. The successor may receive a newly initiated user close, not the retired one.

### 4.5 Migration

Reuse the approved GH531 registry transitions and KEL-143 retirement rules. Change only a missing park-specific integration
edge in the existing owners. Consume transport/lifecycle events through their current schema owners. Keep wire bytes unchanged
unless the schema owner approves a necessary addition.

### 4.6 Evidence and implementation admission

Use the cited immutable source and re-read live owner claims before implementation. A public issue receipt is reported evidence,
not a test run performed by this drafting session. Reuse current owners and generated contracts; approval of this draft must not
silently approve an upstream draft dependency. Keep each unavailable native or policy prerequisite visible.

## 5. Boundaries

Future implementation stays in Core window_registry, existing link-worker delivery and existing recovery integration. Do not
shorten timeout policy, add force-close semantics or bypass native retirement.

This publication changes only `docs/specs/gh529-close-across-park-recovery.md` and grouped-PR/issue metadata. Shared policies,
architecture, generated schemas, code and unrelated work remain with their existing owners.

## 6. Tasks

The tasks are ordered and independently reviewable.

### T-1: Reconcile the three owning contracts

- **Blocked by:** none

- [ ] Reconcile the current GH531/GH527/KEL-143 contracts and identify any park-specific test coverage gap.

### T-2: Deliver ordered Close across park

- **Blocked by:** T-1

- [ ] Verify ordered close delivery and correlated settlement across park in the existing owners. Reuse their coalescence.
  Qualify the single bounded diagnostic in AC-2. Fix only demonstrated gaps.

### T-3: Verify the existing recovery contract at the park boundary

- **Blocked by:** T-2

- [ ] Verify that the park path uses GH531's existing settlement and stale-reply rules and KEL-143's retirement and admission
  rules. Preserve fatal-versus-recoverable controls. Fix only a demonstrated park-specific integration gap.

### T-4: Qualify real blocking-call and recovery cases

- **Blocked by:** T-3

- [ ] Run real blocking-call and recovery fixtures, recording window identity, link generation, pending outcome and actual native
retirement.

## 7. Test plan & evidence

Every AC has a distinct observable and negative mutation in section 3. Map the resulting tests and evidence rows to GH-529;
preserve pending-fail/unknown status until the actual implementing commit passes the relevant fixture.

Use explicit park/unpark/native-return barriers. A local cancellation receipt and native completion are separate assertions.
Exercise close-before-park, during-park, after-unpark and retirement races, then one new close after successor admission. Reuse
existing deadline fixtures instead of inventing timing sleeps.

For AC-1, use GH527's continuation and listener dispatch barriers. Record the one fact listener and the one close listener.
Observe the original native window from park through close-listener entry, before the listener decides. Then follow the
veto for that same close sequence through the existing Host reply path: one `ReplyApplied` and the same window back in
`Open` (GH531 Q5). The callback alone does not prove settlement. Do not count the earlier state applier's update as listener
delivery.

Documentation validation in this batch covers immutable reference/readback, all ten sections, independent controls,
source-versus-proposal wording and file limits. Runtime, native and original-app tests are planned, not executed. GitHub CI status
belongs to the exact published head; a documentation-only green run does not prove platform behavior.
The user restricted this session to GitHub. Local `just ci`, native execution, hooks and machine session closeout were not run.
Official upstream GitHub sources were used within that source restriction; no Context7 or external-machine evidence is claimed.

## 8. Review gates triggered

Lifecycle/transport owner review; wire gate only if the concrete integration changes the generated contract. No new grant or
authority is proposed.

Status remains draft. Implementation admission requires the exact owning decisions in section 10 and approval of this contract.
Draft PR publication is not that approval.

## 9. Perf impact

At most one pending record plus one diagnostic bit per registered window, within existing transport limits. Measure bounded
backlog pressure; no claim that blocked OS work becomes preemptible.

No numerical product performance claim is made without a reproducible pinned workload, environment and receipt.

## 10. Open questions, blockers & unknowns

The following questions block implementation.

1. Verify that this integration preserves the approved GH531 terminal dispositions on the GH527 transport.
2. Confirm the qualified KEL143 implementation and same-window acceptance source before enabling this integration.
3. Resolve any required schema amendment with its existing owner; do not assume a new field is necessary.

Independent review must refute or fix concrete findings on the published revision. Remaining platform qualification is an
acceptance gap, not evidence of a completed feature.
