# Spec: macOS native window chrome and capability options

- Status: draft
- Tracker: GH-456
- Owner: @0monish (approval pending)
- Updated: 2027-01-01
- Pin: 3ed167eb6442569cc423755f486e311bee957074

## 1. Goal & non-goals

Apply the macOS chrome and capability options that corpus apps use. Report native state, not the requested value.

Non-goals:

- Windows and Linux chrome.
- Transparent windows, TouchBar, JumpList and Thumbar.
- Vibrancy and `visualEffectState`. They keep divergence rows until qualified.

## 2. Spec refs

- `docs/architecture/05-webview-and-native.md`: native ownership and the engine boundary.
- [GH-456](https://github.com/gyldlab/keld/issues/456): the option list and its owner brief.
- #531 `docs/specs/gh531-window-registry-close-state-machine.md:1221@3ed167eb6442569cc423755f486e311bee957074`: `backgroundColor` stays unapplied until this work.
- [Electron constructor options](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/structures/base-window-options.md), v44.4.5.

Current code (FACT):

| Surface | State | Source |
|---|---|---|
| Geometry, maximize, full screen | landed: request, UI action, AppKit readback | `packages/@keld/electron/src/browser-window.ts:830`, `crates/keld-wv/src/wkwebview/managed_windows.rs:763` |
| `backgroundColor` | accepted, one diagnostic, not applied | `packages/@keld/electron/src/browser-window.ts:256` |
| Resize, minimize, close capabilities | fixed to `true` | `crates/keld-wv/src/wkwebview/managed_windows.rs:229` |
| Window level setter | no request exists | `crates/keld-ipc/src/window.rs:180` |

## 3. Acceptance criteria

### AC-1: Native hiddenInset layout
- **Given:** The constructor requests `titleBarStyle: "hiddenInset"` and a `trafficLightPosition`.
- **When:** The host builds the native window.
- **Then:** Native introspection shows full-size content, hidden title visibility and the requested close-button origin. The native titlebar is transparent. Whole-window transparency is not necessary.
- **Negative control:**
  - **Single fault:** Fill the readback from the constructor options, and remove the native style change. In a separate trial, keep the titlebar opaque.
  - **At-risk precondition:** The requested layout, button position and titlebar transparency differ from the native defaults. The second trial applies all other values.
  - **Expected RED:** Native introspection contradicts the echo, or it shows an opaque titlebar.

### AC-2: Background color before first paint
- **Given:** The constructor requests a non-default `backgroundColor`.
- **When:** The host builds the window.
- **Then:** The native window and the webview report the requested color before the first paint. This includes a paint while hidden.
- **Negative control:**
  - **Single fault:** Delay one owner until after the first paint. In the hidden trial, set it before the explicit show. In a separate trial, set only a JS mirror.
  - **At-risk precondition:** A first-paint observation exists that does not use visibility. The hidden trial keeps the window hidden through first paint.
  - **Expected RED:** One native owner does not report the color before the first paint.

### AC-3: False capability options
- **Given:** One of `closable`, `resizable`, `minimizable`, `maximizable` or `fullscreenable` is `false`.
- **When:** The host builds the window and the test exercises that capability natively.
- **Then:** Native behaviour and the reported capability show `false`.
- **Negative control:**
  - **Single fault:** Ignore one of the five options. Run one trial for each option.
  - **At-risk precondition:** The native probe attempts the action that the ignored option must block.
  - **Expected RED:** The native probe performs the action.

### AC-4: Observed window level
- **Given:** A window has the `alwaysOnTop` option and its setter.
- **When:** The app changes the level.
- **Then:** The UI owner observes the native level before the mirror reports success.
- **Negative control:**
  - **Single fault:** Update the mirror before the native action.
  - **At-risk precondition:** The setter reaches the UI owner, and the native action fails.
  - **Expected RED:** The mirror reports success without a confirmed native level.

### AC-5: Titlebar option combinations
- **Given:** The options combine `frame: false` with a titlebar option, or give an unknown `titleBarStyle`.
- **When:** The host validates and builds.
- **Then:** Native introspection matches the Q-1 decision for each combination. An unknown `titleBarStyle` builds the normal style. No partially configured window stays.
- **Negative control:**
  - **Single fault:** Apply `frame` after the titlebar option, so the last write wins.
  - **At-risk precondition:** The two options request different native styles.
  - **Expected RED:** The native style of the combined case differs from the Q-1 decision.

### AC-6: One asserted cell for each option
- **Given:** KEL-74 cells exist for each option and method in GH-456.
- **When:** The corpus runner executes.
- **Then:** Each cell has a pinned Electron v44.4.5 statement and an expected status that the runner asserts. Vibrancy and `visualEffectState` cells are divergences. The `transparent` cell is not a pass. The Windows and Linux `titleBarOverlay` and `setTitleBarOverlay` rows are `unknown` and cite F02-A6.
- **Negative control:**
  - **Single fault:** Remove the status assertion of one cell. In separate trials, mark `titleBarOverlay` pass from a macOS screenshot or a constructor echo.
  - **At-risk precondition:** The expected option list is independent of the assertions. No evidence qualifies the overlay row.
  - **Expected RED:** The coverage check reports the missing assertion, or the runner rejects the unsupported pass.

## 4. Design

First-principles and reuse decision: the GH531 window owner already owns identity, build and observation. Add no window registry and no generic native command.

### D-1: Capture once, apply on the UI thread

The facade validates and captures constructor options before create. Core forwards only the validated schema. All NSWindow and WKWebView changes occur on the UI thread. A construction failure takes the existing failed-build outcome and releases partial native resources.

### D-2: Public AppKit controls

Use public style, full-size-content, titlebar, background, level and capability controls. `trafficLightPosition` uses logical points. `frame: false` does not imply transparency. Verify each of the five capabilities separately, not through one style-mask assertion.

Options are untrusted input. Refuse invalid numbers and colors before native construction. The new window-level setter uses the existing typed window request, router and UI command owners.

Migration: add generated option fields with their backend and readback. Remove the `backgroundColor` diagnostic only after native evidence. Unsupported options keep their diagnostic.

## 5. Boundaries

- Implement in: `packages/@keld/electron` option validation, the create and window-request schemas in `keld-ipc`, `keld-core` window routing, the `keld-wv` macOS managed windows.
- Must not touch: security preference validation, application activation policy.

## 6. Tasks

### T-1: Pending conformance cells and decisions
- **Blocked by:** none

Land the KEL-74 cells with their expected statuses before native code.

### T-2: Constructor slice
- **Blocked by:** T-1

Apply titlebar, frame and color options with native readback and partial-build cleanup.

### T-3: Capability and window-level slices
- **Blocked by:** T-2

Add the capabilities and the level setter, with setter-failure and stale-window tests.

### T-4: Native and original-app fixtures
- **Blocked by:** T-3

Run native introspection and the Zettlr and draw.io window fixtures. Update only proved rows.

## 7. Test plan & evidence

| AC | Test |
|---|---|
| AC-1, AC-3 | native introspection and a real interaction, at 1x and 2x scale |
| AC-2 | each owner's readback against a first-paint observation |
| AC-4 | setter with a forced native failure |
| AC-5 | each option combination |
| AC-6 | corpus runner |

Navigation finish and show do not prove paint. The hidden arm of AC-2 needs a qualified hidden-paint witness from GH-394 and GH-535. Without it, that arm stays unqualified.

## 8. Review gates triggered

Public API, wire protocol (create schema and window requests). `unsafe` if new Objective-C calls are necessary. No new permission.

## 9. Perf impact

Constructor-time work only. Measure the effect on the first visible frame before any claim.

## 10. Open questions, blockers & unknowns

### Q-1: Option precedence and coordinates

At v44.4.5, a non-normal `titleBarStyle` makes the window frameless ([source](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/native_window.cc#L104)).
macOS then keeps the window buttons ([source](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/native_window_mac.mm#L291)).
An unknown style string reads as normal. Decision (2027-01-01, delegated by @0monish): follow Electron, give no refusal, and take `trafficLightPosition` from the window's top left.

### Q-2: skipTaskbar

At v44.4.5, macOS `SetSkipTaskbar` has an empty body ([source](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/native_window_mac.mm#L1021)). Decision (2027-01-01, delegated by @0monish): macOS accepts the option with no effect. That is parity, and it completes the GH-456 request.

### Q-3: Create-schema fields

Decision (2027-01-01, delegated by @0monish): add the create-schema fields and the level request. The public API and wire gates still need their review in the implementing PR.

### U-1: API availability

The minimum macOS version of each AppKit control is UNKNOWN. Read Apple's documentation in the implementing change.
