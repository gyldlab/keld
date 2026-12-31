# Spec: Host-authorized application exit and shell status

- Status: draft
- Tracker: GH-523
- Owner: @0monish (approval pending)
- Updated: 2027-01-01
- Pin: 3ed167eb6442569cc423755f486e311bee957074

## 1. Goal & non-goals

`app.exit(code)` ends the application without a veto. The Host owns the action, the invoking
shell receives `code`, and no successor Bun role starts. The first qualification is macOS.

Non-goals: `app.quit()`, updater restart, `app.relaunch` and crash-recovery policy.

## 2. Spec refs

FACT, existing at the Pin:

| Behavior | Source |
|---|---|
| The `app` facade has no `exit` member | `packages/@keld/electron/src/app.ts:506-575` |
| The lifecycle request family has `Quit`, `Subscribe` and `Init` only | `crates/keld-ipc/src/lifecycle.rs:71-89` |
| Accepted `Quit` drains filesystem calls, reserves once and ends the session | `crates/keld-core/src/app_session.rs:8270-8380` |
| The Host process ends with status 1 on failure | `crates/keld-host/src/main.rs:119-131` |
| `keld dev` turns each nonzero Host status into `KELD-CLI-048` | `crates/keld-cli/src/dev.rs:448-455` |

[KEL-96 section 4.5](kel96-no-flag-host-boot.md) owns `Quit` ordering and crash classification.

Electron v44.4.5 (retrieved 2027-01-01):

- [app.md](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/app.md#appexitexitcode):
  "All windows will be closed immediately without asking the user, and the `before-quit`
  and `will-quit` events will not be emitted."
- [browser.cc](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/browser.cc):
  before the message loop is ready, `ExitWithCode` calls `exit(code)`. Later it destroys the
  windows without asking: "Unlike Quit(), we do not ask to close window".

Caller: pinned draw.io calls `app.exit(1)` on failure paths
([electron.js](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js#L1324)).

## 3. Acceptance criteria

### AC-1: A ready-app exit is terminal and has no veto

- **Given:** A ready app has live windows and a `close` listener that refuses.
- **When:** The app calls `app.exit(7)`.
- **Then:** No `before-quit`, `will-quit`, `window-all-closed` or cancelable `close` event fires. The Host destroys the windows. `quit` fires with an Event and `7` while the link lives. The Host ends with status 7 and starts no successor role.
- **Negative control:**
  - **Single fault:** Implement `app.exit` with Bun `process.exit`.
  - **At-risk precondition:** The supervisor treats an unrequested child exit as a failure.
  - **Expected RED:** A recovery generation or `KELD-RUNTIME-012` appears.

A facade that emits `close` and ignores the refusal must also fail.

Link loss after the Host accepts the exit keeps status 7. It needs no `quit` receipt.

### AC-2: The parent shell receives the code

- **Given:** A parent process runs the app under `keld dev`.
- **When:** The app calls `app.exit(7)`.
- **Then:** The parent sees status 7.
- **Negative control:**
  - **Single fault:** Keep the current mapping of nonzero Host status to the CLI failure.
  - **At-risk precondition:** The Host ends with status 7.
  - **Expected RED:** The parent sees status 1.

### AC-3: An exit before Ready works

- **Given:** The Host has not sent `Ready`.
- **When:** The app calls `app.exit(7)`.
- **Then:** The app ends with status 7. No `quit` or `ready` event fires.
- **Negative control:**
  - **Single fault:** Apply the pre-Ready refusal of `app.quit()` to `app.exit`.
  - **At-risk precondition:** The call runs before `Ready`.
  - **Expected RED:** The process stays alive.

### AC-4: A retired role cannot exit the Host

- **Given:** A role generation has been replaced.
- **When:** Its exit request arrives.
- **Then:** The Host commits nothing.
- **Negative control:**
  - **Single fault:** Remove the current-generation check.
  - **At-risk precondition:** The successor generation runs.
  - **Expected RED:** The application ends.

### AC-5: Role death cannot restart a committed exit

- **Given:** The Host has committed an exit.
- **When:** The role dies before cleanup ends.
- **Then:** The supervisor starts no new generation and the status stays unchanged.
- **Negative control:**
  - **Single fault:** Classify this death as a crash.
  - **At-risk precondition:** The role dies during cleanup.
  - **Expected RED:** A recovery generation starts.

### AC-6: An invalid code has no effect

- **Given:** A running app.
- **When:** It calls `app.exit(NaN)`.
- **Then:** The call throws a typed error that states the accepted range. Windows stay open.
- **Negative control:**
  - **Single fault:** Coerce `NaN` into an accepted code.
  - **At-risk precondition:** The app is otherwise able to exit.
  - **Expected RED:** Teardown starts.

Check fractional and out-of-range values as separate cases.

### AC-7: The first terminal request wins

- **Given:** A `before-quit` listener is running for `app.quit()`.
- **When:** It calls `app.exit(7)`.
- **Then:** The app ends with status 7. No close request and no `will-quit` follow.
- **Negative control:**
  - **Single fault:** Let the active quit attempt continue after the exit call.
  - **At-risk precondition:** A window with a refusing `close` listener is open.
  - **Expected RED:** The window receives a `close` request.

If the Host has already committed `Quit`, a later exit does not change the status.

Exit needs no filesystem criterion of its own. It uses the drain of `Quit`.

## 4. Design

### D-1: One terminal path

`app.exit` sends one request on the existing lifecycle family. The Host handles it in the
same owner as `Quit`, with the same generation check, drain and single reservation. The only
difference is the recorded status. The facade stops its own quit attempt before it sends.
The facade emits `quit` after the Host reply, as `app.quit()` does.

### D-2: Status propagation

The Host process ends with the recorded status after cleanup. A Host failure still ends with
its failure status. `keld dev` passes the Host status to its own caller.

The signature is `exit(exitCode: number = 0): void`. Early exit needs no window census, so
it is legal before `Ready`.

No new permission, process or supervisor. Bun states intent, and the Host owns teardown.

## 5. Boundaries

- Implement in: `packages/@keld/electron`, `packages/@keld/api`, `crates/keld-ipc`,
  `crates/keld-core`, `crates/keld-host`, `crates/keld-cli`.
- Must not touch: crash-retry budgets and updater behavior.

## 6. Tasks

### T-1: Record the pending conformance cell

- **Blocked by:** none

### T-2: Implement exit from facade to shell status

- **Blocked by:** T-1, B-1

One slice for AC-1 to AC-7, with `docs/architecture/02-ipc.md` updated for the new request.

### T-3: Qualify on a real macOS process

- **Blocked by:** T-2

Run AC-1, AC-2 and AC-3 under a parent that records the status and the role generations.

## 7. Test plan & evidence

Each AC has its own test with the listed fault. AC-2 needs a real parent process. Order
events with process output, not sleeps. A normal crash still recovers, as a positive control.

### E-1: Source inspection

- **Run:** Read the section 2 sources at the Pin and the Electron commit.
- **n:** 1 revision of each.
- **Environment:** Source only.
- **Limits:** No exit ran.

## 8. Review gates triggered

Public API, wire protocol. The [GH-523 issue](https://github.com/gyldlab/keld/issues/523) also
requires an independent architecture review, because this changes crash ownership.

## 9. Perf impact

none

## 10. Open questions, blockers & unknowns

### Q-1: Which codes does `app.exit` accept?

Decision (2027-01-01, delegated by @0monish): a signed 32-bit integer, passed unchanged to the OS. POSIX shells show the
low 8 bits. Reject other values. Coercion would hide an application error.
The conformance cell records this strict check as a Keld rule and pins what Electron does with `NaN`.

### B-1: Lifecycle amendment and wire allocation

- **Status:** open
- **Owner:** KEL-96 lifecycle and IPC owners.
- **Impact:** T-2 cannot add an exit request or change how `keld dev` reports status.
- **Check:** An approved amendment names the request and the status rule.
