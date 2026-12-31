# Spec: Window close while the app role is parked

- Status: draft
- Tracker: GH-529
- Owner: @0monish (approval pending)
- Updated: 2027-01-01
- Pin: 3ed167eb6442569cc423755f486e311bee957074

## 1. Goal & non-goals

A close that arrives while Bun is parked in a blocking call reaches the listener after the call, and its answer settles the window. A repeated native close gives one diagnostic.

Non-goals:

- A forced-close user interface.
- Preempting an OS call, and modal-sheet recovery.
- Close across role loss. #531 owns it, see §2.

## 2. Spec refs

- `docs/architecture/05-webview-and-native.md`: native ownership.
- [GH-529](https://github.com/gyldlab/keld/issues/529) and its owner brief.
- #527 `docs/specs/gh527-worker-owned-blocking-call-transport.md:727@3ed167eb6442569cc423755f486e311bee957074`: facts apply before the call returns, listeners run after.
- #531 `docs/specs/gh531-window-registry-close-state-machine.md:39@3ed167eb6442569cc423755f486e311bee957074`: GH-529 keeps only the parked-close part.

These GH-529 outcomes are landed contracts. This spec adds no rule for them.

| Outcome | Owner | Existing test |
|---|---|---|
| A repeated close merges, no second `CloseRequested` | #531 `docs/specs/gh531-window-registry-close-state-machine.md:316@3ed167eb6442569cc423755f486e311bee957074` | `crates/keld-core/src/app_session/window_router/tests/close_policy.rs:290` |
| Role loss abandons the pending close and keeps the window | #531 `docs/specs/gh531-window-registry-close-state-machine.md:1023@3ed167eb6442569cc423755f486e311bee957074` | same |
| The successor gets no old request, and an old reply has no effect | #531 `docs/specs/gh531-window-registry-close-state-machine.md:350@3ed167eb6442569cc423755f486e311bee957074` | same |
| Session end abandons the close and closes the window | #531 `docs/specs/gh531-window-registry-close-state-machine.md:1024@3ed167eb6442569cc423755f486e311bee957074` | not rechecked here |

A close that arrives during the recovery gap is a new request. #531 replays it to the successor as `pending_close`.

The facade order of a queued fact and close has a fake-host test (`packages/@keld/electron/src/browser-window-recovery.test-role.ts:205`). No test parks a real role across a native close. A merged native close is silent today (`crates/keld-core/src/app_session/window_router.rs:2135`).

## 3. Acceptance criteria

### AC-1: One ordered close after unpark
- **Given:** Bun is parked. The window has a listener for one state fact and a `close` listener that vetoes.
- **When:** The host queues the fact, then one native close.
- **Then:** The window stays open while the call is parked and while the listener runs. Neither listener runs before the call returns and its continuation completes. Then the fact listener runs once, before `close` runs once. The host answers the `CloseReply` for that `close_seq` with `ReplyApplied`. The same window returns to `Open`.
- **Negative control:**
  - **Single fault:** In separate trials: drop the queued close, dispatch it before the fact, destroy the native window before delivery, or drop the veto reply before the host applies it.
  - **At-risk precondition:** Both records are queued before the blocking call returns.
  - **Expected RED:** The window does not stay open, the listener order or counts differ, or the veto does not settle that request.

### AC-2: One diagnostic for a repeated native close
- **Given:** One close request has no answer.
- **When:** The user closes the window natively two more times.
- **Then:** The host emits exactly one diagnostic for that `close_seq`.
- **Negative control:**
  - **Single fault:** In separate trials, emit no diagnostic, or emit one for each repeat.
  - **At-risk precondition:** The same request stays unanswered across both repeats.
  - **Expected RED:** The diagnostic count for that `close_seq` is not one.

## 4. Design

First-principles and reuse decision: #531 owns the pending record and its outcomes. #527 owns the link and the ordered backlog while the app thread is parked. Add no pump, registry, queue or deadline.

The only new state is one diagnostic flag in the existing pending record. The flag ends with that record. No wire byte changes.

## 5. Boundaries

- Implement in: `crates/keld-core/src/app_session` window registry and router, the macOS host test suite.
- Must not touch: close timeouts, retirement rules, the window wire schema.

## 6. Tasks

### T-2: Parked close and the repeat diagnostic
- **Blocked by:** none

Add the diagnostic of AC-2 with its registry test. Fix only demonstrated gaps.

### T-4: Real parked-close fixture
- **Blocked by:** T-2, U-1

Run AC-1 with a real host, a real blocking call and a native close.

## 7. Test plan & evidence

| AC | Test |
|---|---|
| AC-1 | macOS host fixture with park, unpark and listener-entry barriers. No sleeps. |
| AC-2 | registry or router test that counts diagnostics for each `close_seq` |

For AC-1, observe the native window from park through listener entry. The callback alone does not prove settlement. The earlier state update is not listener delivery.

## 8. Review gates triggered

None. A wire change is outside this spec.

## 9. Perf impact

None. One flag for each pending record.

## 10. Open questions, blockers & unknowns

### U-1: A blocking call that leaves the close button usable

The parented sync message box is a window sheet (`crates/keld-native/src/dialog/macos_message.rs:251`). Whether a native close can reach a window while the role is parked on a sheet is UNKNOWN. T-4 decides it: use a second window as the dialog parent, or an unparented blocking call.
