# Spec: Hidden-window presentation and qualified readiness

- Status: draft
- Tracker: GH-535
- Owner: @0monish (approval pending)
- Updated: 2027-01-01
- Pin: 3ed167eb6442569cc423755f486e311bee957074

## 1. Goal & non-goals

On macOS, create a `show: false` window hidden and emit an honestly qualified `ready-to-show`. Keep Electron's `paintWhenInitiallyHidden: false` exception.

Non-goals:

- Windows and Linux hidden painting.
- First-paint performance claims.
- Transparent-window behaviour.

## 2. Spec refs

- `docs/architecture/05-webview-and-native.md`: native ownership.
- `crates/keld-wv/AGENTS.md:18`: navigation finish and visibility are not first paint.
- [GH-535](https://github.com/gyldlab/keld/issues/535), [GH-394](https://github.com/gyldlab/keld/issues/394) (event source), [GH-533](https://github.com/gyldlab/keld/issues/533) (cells).
- [Electron `BrowserWindow`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/browser-window.md), v44.4.5, retrieved 2027-01-01: "This event will never fire if you use `paintWhenInitiallyHidden: false`". The GH-535 text has no such exception.

Current code (FACT):

- The options type and the event map have no `show`, `paintWhenInitiallyHidden` or `ready-to-show` (`packages/@keld/electron/src/types/browser-window.ts:2`).
- The managed builder selects no initial visibility (`crates/keld-wv/src/wkwebview/managed_windows.rs:222`).
- A CoreGraphics observer of visible app windows exists for tests (`crates/keld-host/tests/no_flag/macos/facade_window.rs:398`).

## 3. Acceptance criteria

### AC-1: Hidden until explicit show
- **Given:** A window has `show: false`.
- **When:** The host builds the window and it navigates.
- **Then:** The window server reports it hidden until an explicit `show()`.
- **Negative control:**
  - **Single fault:** Order the window front during construction, then hide it.
  - **At-risk precondition:** The test observes native visibility throughout construction.
  - **Expected RED:** The observer sees the window before `show()`.

### AC-2: Disabled hidden painting suppresses readiness
- **Given:** A hidden window has `paintWhenInitiallyHidden: false` and a `ready-to-show` counter from before navigation.
- **When:** The load completes, the app calls `show()`, the window navigates again and is destroyed.
- **Then:** The lifetime count is zero.
- **Negative control:**
  - **Single fault:** Emit readiness from load finish. In a separate trial, emit it only after `show()`.
  - **At-risk precondition:** The counter stays attached through every step, and each step has a completion barrier.
  - **Expected RED:** The counter sees an event.

### AC-3: Once for each window
- **Given:** Two hidden windows in one process use default hidden painting and the Q-1 source.
- **When:** Each window gets its first valid observation before it is shown.
- **Then:** Each window emits `ready-to-show` once in its lifetime.
- **Negative control:**
  - **Single fault:** In separate trials: suppress the first event, use one process-wide flag, or reset the flag on navigation.
  - **At-risk precondition:** Persistent listeners count each window. The first window then navigates and gets a fresh observation.
  - **Expected RED:** A window has no event, or more than one.

### AC-4: Native visibility after show in the listener
- **Given:** A `ready-to-show` listener calls `show()`.
- **When:** The event fires.
- **Then:** The UI owner changes native visibility, and the test observes it.
- **Negative control:**
  - **Single fault:** Update the mirror without a native show.
  - **At-risk precondition:** The event reaches the listener.
  - **Expected RED:** The mirror reports visible and the window server reports hidden.

### AC-5: No readiness from an invalid reporter
- **Given:** A reporter event is stale, duplicate or from a foreign document.
- **When:** It arrives.
- **Then:** It emits no readiness and gives no navigation authority.
- **Negative control:**
  - **Single fault:** Trust a window or generation field from the renderer.
  - **At-risk precondition:** The invalid event reaches the readiness check.
  - **Expected RED:** The event emits readiness or gives navigation authority.

### AC-6: A load-finished fallback is a recorded divergence
- **Given:** Q-1 selects the load-finished fallback.
- **When:** The corpus runner executes the readiness cell.
- **Then:** The cell is a `fail` with `intentional_divergence` that names the timing difference.
- **Negative control:**
  - **Single fault:** Record the cell as `pass` with no divergence.
  - **At-risk precondition:** The runner asserts the expected status of the cell.
  - **Expected RED:** The status assertion fails.

## 4. Design

First-principles and reuse decision: the existing UI window owner owns visibility, and its window identity owns the once flag. Add only the Q-1 source and its consumer. Add no bridge capability and no user grant.

### D-1: Readiness is not visibility

Never order a hidden window front. `show()` uses the existing UI owner, and native observation drives the mirror. `ready-to-show` is a notification. It does not show the window and does not create a navigation generation.

### D-2: Lifetime

Capture `show` and `paintWhenInitiallyHidden` at construction. The once flag survives navigation. An explicit `show()` before readiness is permitted. The host binds a reporter to its own window and document record. The existing owner removes reporter scripts and callbacks at destruction.

### D-3: Pending cells

A mapped cell that waits for this work is `fail` with `implementing_ticket: GH-535` (feature F02-T9). Its test asserts today's behaviour. Unrun coverage stays `unknown`. #532 `docs/specs/gh532-first-proof-evidence-rules.md:104@3ed167eb6442569cc423755f486e311bee957074` owns that form.

## 5. Boundaries

- Implement in: `packages/@keld/electron`, the `keld-ipc` window schema, `keld-core` window routing, the `keld-wv` macOS window owner and reporter.
- Must not touch: performance metric definitions, other engines' behaviour.

## 6. Tasks

### T-1: Choose the source and flip the cells
- **Blocked by:** B-1

Run the GH-394 hidden-paint experiment and record the source that Q-1 then selects. Correct the GH-535 text for the disabled-painting exception.

### T-2: Hidden construction and observed show and hide
- **Blocked by:** T-1

### T-3: Readiness wiring and lifetime
- **Blocked by:** T-2, Q-2

### T-4: Native and original-app fixtures
- **Blocked by:** T-3

Run window-server and Zettlr-style startup fixtures. Publish parity rows apart from paint metrics.

## 7. Test plan & evidence

| AC | Test |
|---|---|
| AC-1, AC-4 | continuous window-server observation in the macOS host suite |
| AC-2, AC-3, AC-5 | host and facade tests with source and destruction barriers. No observation sleeps. |
| AC-6 | corpus runner |

The runner also rejects a pending cell that loses its ticket or becomes `unknown`.

A hidden-paint claim needs evidence from a named device and OS version.

## 8. Review gates triggered

Public API and wire protocol (window schema). Permission model only if the reporter changes a trusted boundary.

## 9. Perf impact

A reporter script can change startup time. Measure it in a registered hidden-window workload.

## 10. Open questions, blockers & unknowns

### Q-1: Event source

[GH-394](https://github.com/gyldlab/keld/issues/394) is open. Options: a host-owned double-`requestAnimationFrame` reporter, or load finish as a divergence. Decision (2027-01-01, delegated by @0monish): run the GH-394 hidden-paint experiment first. If the reporter does not fire while hidden, take the divergence. A frame callback is not proof of a composited frame.

### Q-2: Reporter binding

Open until the Q-1 experiment ends. If the reporter wins, its lifetime and source binding need approval.

### B-1: Window cells do not exist
- **Status:** open
- **Owner:** GH-533
- **Impact:** T-1 has no readiness, show or hide cell to flip.
- **Check:** the runner asserts those cells on main.

### U-1: Flash-free hidden creation

Whether the native build path avoids a temporary visible window is UNKNOWN until AC-1 runs.
