# Spec: Theme override, theme updates and display matching

- Status: draft
- Tracker: GH-558
- Owner: @0monish (approval pending)
- Updated: 2027-01-01
- Pin: 3ed167eb6442569cc423755f486e311bee957074

## 1. Goal & non-goals

Zettlr's appearance provider writes `nativeTheme.themeSource` and listens for `updated`
([caller](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/appearance/index.ts#L86-L190)).
Its window code calls `screen.getDisplayMatching`
([caller](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/windows/index.ts#L563))
and reads `nativeTheme.prefersReducedTransparency`
([caller](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/windows/set-window-chrome.ts#L33-L47)).
This spec serves those members on macOS.

Existing at Pin, owned by GH-481:

- `nativeTheme.shouldUseDarkColors` (`packages/@keld/electron/src/native-theme.ts:33-37`).
- `screen.getAllDisplays` and `getPrimaryDisplay` (`packages/@keld/electron/src/screen.ts:39-50`).
- One native sample at the first Init (`crates/keld-wv/src/wkwebview/mod.rs:858-866`).

Non-goals:

- Display events, `getCursorScreenPoint`, `getDisplayNearestPoint` and DIP conversions: no caller in Zettlr or draw.io.
- Other `nativeTheme` accessibility properties: no caller. They keep refusing.
- The stale-sample fix, which GH-481 owns (B-1). `systemPreferences`, which GH-1356 owns.
- Windows and Linux. OS-wide theme changes.

## 2. Spec refs

- `docs/architecture/05-webview-and-native.md`: native module ownership.
- [GH-481 stale-sample report](https://github.com/gyldlab/keld/issues/481).
- [GH-527](gh527-worker-owned-blocking-call-transport.md): the synchronous Host call.
- [GH-1356](https://github.com/gyldlab/keld/issues/1356): Zettlr's theme subscription.
- Electron v44.4.5, retrieved 2027-01-01:
  - [themeSource](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/native-theme.md#nativethemethemesource):
    "The `updated` event will be emitted".
  - [updated source](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/api/electron_api_native_theme.cc#L54-L58):
    the event is posted as a UI task.
  - [getDisplayMatching](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/screen.md#screengetdisplaymatchingrect):
    "The display that most closely intersects the provided bounds."

## 3. Acceptance criteria

### AC-1: Match a display without a Host call

- **Given:** An applied snapshot with two displays and negative offsets.
- **When:** The main process calls `getDisplayMatching` on a non-tie rectangle on the secondary display.
- **Then:** The result has the display ID that pinned Electron returns. No Host request is sent.
- **Negative control:**
  - **Single fault:** The matcher returns the primary display.
  - **At-risk precondition:** The rectangle is only on the secondary display.
  - **Expected RED:** The display ID assertion fails.

### AC-2: Apply a theme override synchronously

- **Given:** `themeSource` is `system` and the OS appearance is light.
- **When:** The main process sets `themeSource` to `dark`, then sets it again.
- **Then:** `themeSource` reads `dark` and `shouldUseDarkColors` reads true at once.
  `updated` fires once, after the assignment returns.
- **Negative control:**
  - **Single fault:** A repeated unchanged assignment emits `updated`.
  - **At-risk precondition:** A listener counts events across both assignments.
  - **Expected RED:** The count assertion fails.

### AC-3: Change native UI and page appearance

- **Given:** A qualified macOS mapping (U-1) and a dark OS appearance.
- **When:** The app selects `light`, then `system`.
- **Then:** Native UI and `prefers-color-scheme` in the page both turn light, then dark.
- **Negative control:**
  - **Single fault:** Only the window decoration changes.
  - **At-risk precondition:** A page script reads the media query at each step.
  - **Expected RED:** The media-query assertion fails.

### AC-4: Report an OS appearance change

- **Given:** `themeSource` is `system`, a registered `updated` listener, and B-1 closed.
- **When:** The OS appearance changes.
- **Then:** `updated` fires once. The listener reads the new `shouldUseDarkColors`.
- **Negative control:**
  - **Single fault:** The event fires before the new value is applied.
  - **At-risk precondition:** The listener reads the value immediately.
  - **Expected RED:** The value assertion fails.

### AC-5: Refuse an invalid theme without effects

- **Given:** A current theme.
- **When:** The app assigns a value outside `system`, `light` and `dark`.
- **Then:** A typed error states the three values. The theme stays unchanged.
- **Negative control:**
  - **Single fault:** The facade coerces the value to `system`.
  - **At-risk precondition:** The current `themeSource` is `dark`.
  - **Expected RED:** The unchanged-value assertion fails.

### AC-6: Report reduced transparency

- **Given:** A test source that supplies the macOS reduced-transparency value as true.
- **When:** The main process reads `nativeTheme.prefersReducedTransparency`.
- **Then:** It reads true. Without an admitted snapshot it refuses with a typed error.
- **Negative control:**
  - **Single fault:** The getter returns a constant false.
  - **At-risk precondition:** The source value is true.
  - **Expected RED:** The value assertion fails.

### AC-7: Run the original Zettlr consumers

- **Given:** Qualified GH-1356 subscription support, B-1 closed and Zettlr in system mode.
- **When:** The OS appearance changes. In a second trial, a window moves to another display.
- **Then:** The provider stores the new `darkMode`. The window provider stores the new display ID.
- **Negative control:**
  - **Single fault:** The harness removes the provider's `updated` listener.
  - **At-risk precondition:** `darkMode` starts at the old value.
  - **Expected RED:** `darkMode` keeps the old value.

In the second trial, the single fault makes `getDisplayMatching` return the primary display. Expected RED: the stored
display ID is the old one.

## 4. Design

### D-1: Reuse the GH-481 snapshot

The Host snapshot and the `@keld/api` mirror stay the only state owners.
`getDisplayMatching` is a pure function over the applied displays.
Reduced transparency is one more snapshot field. Add no second mirror or channel.

### D-2: Theme override

`themeSource` starts at `system` and affects this app only. The setter calls the Host through `callBlocking` (GH-527).
The assignment returns after the Host applies it. `updated` is delivered after the assignment returns.
An equal effective state emits no event.
`on`, `once`, `off`, `addListener`, `removeListener` and `removeAllListeners` serve only `updated`.

### D-3: Native and page effect

Native UI and page appearance are two separate observations. Until U-1 passes, the setter stays typed unsupported.
Do not inject CSS and do not change OS preferences.

### D-4: Admission

The setter is a new role-bound request. It is fenced to the current role before any effect.

## 5. Boundaries

- Implement in: the GH-481 provider and mirror, Core routing, `@keld/api`, `@keld/electron`, conformance cells.
- Must not touch: OS settings, application sources, `systemPreferences`.

## 6. Tasks

### T-1: Display matching and reduced transparency

- **Blocked by:** none
- Add conformance cells. Run AC-1 and AC-6.

### T-2: Theme override

- **Blocked by:** T-1, B-1
- Qualify U-1, then implement D-2 to D-4. Run AC-2, AC-3 and AC-5.

### T-3: Theme updates and Zettlr

- **Blocked by:** T-2, B-1, B-2
- Run AC-4 and AC-7.

## 7. Test plan & evidence

AC-1 compares fixed rectangles with a pinned Electron run. AC-3 observes native UI and the media query separately.
AC-6 injects the source value and does not change user settings. No native or product test has run for this spec.

## 8. Review gates triggered

Public API, permission model and wire protocol. Unsafe review for new AppKit FFI. No dependency.

## 9. Perf impact

Cached reads stay free of IPC. Measure the setter park duration.

## 10. Open questions, blockers & unknowns

### Q-1: Does the theme setter need a new `app.system` literal?

Decision (2027-01-01, delegated by @0monish): no. It changes only this app's appearance. It reaches only the role that GH-481 admits to the mirror.
The permission review of the implementing PR confirms this.

### B-1: The desktop sample never refreshes

- **Status:** closed
- **Owner:** GH-481.
- **Impact:** None now. Before the fix, OS theme and display changes never reached the app.
- **Check:** `a_desktop_change_after_init_reaches_the_app` passes. It covers the Host routing. The AppKit observer had a manual macOS trial only.

### B-2: Zettlr theme subscription

- **Status:** open
- **Owner:** GH-1356.
- **Impact:** Blocks AC-7 only. Zettlr calls `subscribeNotification` before it registers `updated`.
- **Check:** The unmodified provider constructor completes on macOS.

### U-1: WKWebView appearance mapping

Whether the macOS app appearance drives `prefers-color-scheme` in Keld's WKWebView is UNKNOWN.
A native page test decides it.

### U-2: Display tie rules

Tie and zero-area results of `getDisplayMatching` are UNKNOWN. A pinned Electron run decides them.
