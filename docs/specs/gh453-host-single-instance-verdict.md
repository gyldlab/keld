# Spec: Host-owned single-instance verdict

- Status: draft
- Tracker: GH-453
- Owner: @0monish (approval pending)
- Updated: 2027-01-01
- Pin: 3ed167eb6442569cc423755f486e311bee957074

## 1. Goal & non-goals

An installed macOS app reads its single-instance verdict synchronously from a Host-held lock.
This spec records what exists and owns the rest: `hasSingleInstanceLock()`, the conformance
cells and the two-process qualification.

Non-goals:

- `second-instance` and `additionalData` delivery. GH-524 owns them.
- `releaseSingleInstanceLock()`. It stays absent.
- A lock under `keld dev`, or on Windows or Linux.
- Protection from a hostile process of the same user.

## 2. Spec refs

FACT, existing at the Pin:

| Behavior | Source |
|---|---|
| The declaration requires the installed renderer graph and the canonical application id | `crates/keld-cli/src/build/config.rs:300-315` |
| The Host takes the lock before Bun and keeps it across generations. `keld dev` takes none | `crates/keld-core/src/app_session.rs:2802-2833` |
| Owner, mode, link-count and identity checks, then `File::try_lock` | `crates/keld-core/src/app_session/single_instance.rs:59-249` |
| Contention, reacquisition, symlink, mode and link-count tests | `crates/keld-core/src/app_session/single_instance/tests.rs:35-240` |
| `requestSingleInstanceLock()` returns the captured verdict and refuses `additionalData` | `packages/@keld/electron/src/app.ts:507-517` |
| A missing verdict or declaration throws `KELD-COMPAT-040` | `packages/@keld/electron/src/app-session-facts.ts:231-252` |

Electron contract (retrieved 2027-01-01):
[app.md](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/app.md#apphassingleinstancelock),
"This method returns whether or not this instance of your app is currently
holding the single instance lock."

## 3. Acceptance criteria

### AC-1: A winner reads true from both methods

- **Given:** A declared app is the only contender for its lock.
- **When:** It calls `requestSingleInstanceLock()` and `hasSingleInstanceLock()`, before or after `ready`.
- **Then:** Both return `true` synchronously.
- **Negative control:**
  - **Single fault:** Make `hasSingleInstanceLock()` return `false`.
  - **At-risk precondition:** The Host acquired the lock.
  - **Expected RED:** The two methods disagree.

### AC-2: A loser still runs its Bun role

- **Given:** A first process holds the lock of the same application.
- **When:** A second process starts.
- **Then:** Its app code runs, reads `false` and can end through `app.quit()`.
- **Negative control:**
  - **Single fault:** Stop the losing Host before it starts Bun.
  - **At-risk precondition:** The first process is alive.
  - **Expected RED:** The second process produces no app output.

### AC-7: The pre-spawn divergence is recorded

- **Given:** A declared app delays its first lock call.
- **When:** A second process contends before that call.
- **Then:** The second process loses. The conformance cell names this divergence from Electron's call-time lock, and the early holder answer of section 4.
- **Negative control:**
  - **Single fault:** Acquire the lock when the method is called.
  - **At-risk precondition:** The first app has not called the method.
  - **Expected RED:** The second process wins.

### AC-8: A loser reads false from both methods

- **Given:** A first process holds the lock.
- **When:** The second process calls both methods.
- **Then:** Both return `false`.
- **Negative control:**
  - **Single fault:** Make `hasSingleInstanceLock()` return `true`.
  - **At-risk precondition:** The first process is alive.
  - **Expected RED:** The loser reports itself as holder.

Criteria numbers come from the reviewed draft. Section 2 lists the landed owners of the gaps.

## 4. Design

No boundary change. `hasSingleInstanceLock()` reads the same captured fact as
`requestSingleInstanceLock()`. It adds no call, wire byte or state. With no release method,
the initial verdict stays correct for the process lifetime.

Before the first `requestSingleInstanceLock()` call, a winner reads `true` from
`hasSingleInstanceLock()`. Electron reads `false` there, because it has no lock yet. This follows
from the pre-spawn lock, so the AC-7 cell records both.

The lock proves cooperative election. It does not prove that only one app process is alive.

## 5. Boundaries

- Implement in: `packages/@keld/electron`, `crates/keld-compat/fixtures/app-corpus`.
- Must not touch: lock paths, profile leases, permissions.

## 6. Tasks

### T-1: Add the holder query and invert the two cells

- **Blocked by:** none

Add `app.hasSingleInstanceLock()` (AC-1, AC-8). Invert
`app.request-single-instance-lock.primary-verdict` and `app.has-single-instance-lock.holder`
in the same PR. Record the AC-7 divergence.

### T-2: Qualify two real processes on macOS

- **Blocked by:** T-1

Run AC-1, AC-2, AC-7 and AC-8 with two processes of one `keld build` app. Order them by
process output, not by sleeps.
Check that the app receives its launch arguments before you claim its `--version` or export path.

## 7. Test plan & evidence

AC-1 and AC-8 extend `packages/@keld/electron/src/single-instance-facts.test.ts`. A mocked
boolean does not prove election, so AC-2, AC-7 and AC-8 also need T-2.

### E-1: Source inspection

- **Run:** Read the section 2 sources at the Pin.
- **n:** 1 revision.
- **Environment:** Source tree only.
- **Limits:** No test and no app process ran.

## 8. Review gates triggered

Public API (`app.hasSingleInstanceLock`).

## 9. Perf impact

none

## 10. Open questions, blockers & unknowns

### Q-1: Must lock admission also evaluate ACLs?

FACT: admission checks owner and mode bits, not ACLs. Decision (2027-01-01, delegated by @0monish): no. The lock is
cooperative, and no ACL failure is shown. Add the check with the first such failure.

### U-1: Two real installed processes

UNKNOWN: whether AC-2 holds for a signed app started twice. T-2 decides it.
