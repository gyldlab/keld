# Spec: Developer-tools facade with truthful native state

- Status: draft
- Tracker: GH-536
- Owner: @0monish (approval pending)
- Updated: 2027-01-01
- Pin: 3ed167eb6442569cc423755f486e311bee957074

## 1. Goal & non-goals

Map supported developer-tools members through the existing engine seam in development mode while preserving release denial and
refusing to report an inspector as open without an actual observation.

Non-goals: A new web.devtools release grant, private API use in release, printing and Windows/Linux qualification are separate.
Inspectability alone is not inspector-window state.

## 2. Spec refs

- Owning issue: [GH-536](https://github.com/gyldlab/keld/issues/536). Policy decision: [GH-397](https://github.com/gyldlab/keld/issues/397).
- `docs/architecture/05-webview-and-native.md` governs native ownership and the engine boundary.
- External: [Electron devtools members](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/web-contents.md), retrieved 2027-01-01: "Emitted when DevTools is opened."
- Callers: draw.io calls [`openDevTools`](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js#L1027-L1032).
  Zettlr calls [`toggleDevTools`](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/menu/menu.darwin.ts#L568)
  and [`inspectElement`](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/windows/index.ts#L196).

FACT: `WebEngine::devtools` takes `Open` or `Close` and returns no state (`crates/keld-wv/src/engine.rs:111`, `crates/keld-wv/src/engine.rs:888`, `crates/keld-wv/src/wkwebview/mod.rs:1518`). The facade has no
devtools member.

FACT: `keld-wv` enables the wry `devtools` feature, so release builds compile the open and close calls (`crates/keld-wv/Cargo.toml:80`).
Only debug builds make the guarded view inspectable (`crates/keld-wv/src/media.rs:346`).

FACT: in wry 0.56.1, the macOS open, close and `is_devtools_open` calls use the private `_inspector` selector
([source](https://docs.rs/crate/wry/0.56.1/source/src/wkwebview/mod.rs), retrieved 2027-01-01).

## 3. Acceptance criteria

Run alternative negative faults independently.

### AC-1: Observe inspector opening

- **Given:** a qualified keld dev window with its inspector closed
- **When:** openDevTools is called
- **Then:** the actual inspector opens and isDevToolsOpened becomes true only from the approved
  native observation. One corresponding `devtools-opened` event is emitted for that native opening.
- **Negative control:**
  - **Single fault:** Set the mirror true immediately after the Open command returns.
  - **At-risk precondition:** The Open command returns before the observer can confirm native
    visibility.
  - **Expected RED:** The facade reports true without a corresponding open observation.

### AC-2: Observe native inspector closure

- **Given:** a qualified development window with an actually opened inspector, reset to open for each case
- **When:** the user closes it, `closeDevTools` is called, or `toggleDevTools` is called while open
- **Then:** each action closes the actual inspector; the mirror becomes false only from the corresponding native observation,
  and exactly one `devtools-closed` event is emitted.
- **Negative control:**
  - **Single fault:** Track only facade closeDevTools calls and ignore native user closure.
  - **At-risk precondition:** The inspector is open. Close it through the native user control
    rather than the facade.
  - **Expected RED:** The mirror remains true or omits the native closed event.

### AC-3: Preserve release refusal

- **Given:** a release build without an approved grant
- **When:** any open/toggle/inspect path is called
- **Then:** it performs no inspector-opening action, emits the documented diagnostic and reports
  false.
- **Negative control:**
  - **Single fault:** Allow inspectElement or toggle to bypass the release check.
  - **At-risk precondition:** Exercise each documented entry point in a release fixture with no
    approved grant.
  - **Expected RED:** The native observer detects an inspector-opening action.

### AC-7: Keep the private selector out of release

- **Given:** the release Host binary
- **When:** a test searches it for the private inspector selector
- **Then:** it finds no match. The same search finds the selector in the development binary.
- **Negative control:**
  - **Single fault:** Build the release Host with the wry `devtools` feature.
  - **At-risk precondition:** The development search finds the selector.
  - **Expected RED:** The release search finds the selector.

### AC-4: Refuse stale views

- **Given:** a destroyed or stale view
- **When:** a command or callback arrives
- **Then:** it has the existing typed lifetime failure and cannot affect a new view.
- **Negative control:**
  - **Single fault:** Rebind by a recycled numeric ID alone.
  - **At-risk precondition:** Retire the original view while keeping the observed replacement
    identity distinct.
  - **Expected RED:** The old command or callback affects the replacement or lacks the existing
    typed failure.

### AC-5: Separate inspectability from visibility

- **Given:** isInspectable is available but no open/close observation exists
- **When:** the backend qualifies support
- **Then:** it reports only inspectability and does not claim opened events or true open state.
- **Negative control:**
  - **Single fault:** Treat isInspectable=true as evidence a window opened.
  - **At-risk precondition:** The backend exposes inspectability, but an independent open or close
    observation is absent.
  - **Expected RED:** The facade reports true open state or a corresponding native event without
    evidence.

### AC-6: Qualify coordinate inspection

- **Given:** `inspectElement` coordinates in a development build
- **When:** the backend has qualified the operation
- **Then:** it inspects the approved coordinate space. An unqualified operation or invalid coordinates give a typed unsupported
  outcome with no native effect. A release build follows AC-3.
- **Negative control:**
  - **Single fault:** Silently map `inspectElement` to a default open, or accept invalid coordinates.
  - **At-risk precondition:** Run the coordinate fixture and the invalid control separately.
  - **Expected RED:** The inspector receives the wrong location, or an unsupported call has a native effect.

## 4. Design

### 4.1 Action versus observation

Reuse DevtoolsAction Open/Close and the existing UI-owned view. Extend only the necessary observation seam with a live backend
after design review. isDevToolsOpened is a mirror of actual native state; an accepted command is not that state. toggle uses the
same current observed state and one serialized owner.

### 4.2 Policy capture

The host captures dev/release mode and approved policy at boot; request arguments or mutable environment cannot enable release
tools. All facade paths share that admission. A future web.devtools key belongs to the permission/manifest owner and is blocked
here; the docs do not create a grant by naming it.

### 4.3 Availability and honest fallback

GH397 must qualify the source/OS method for open, close, inspect and state observation. Public isInspectable availability is not
proof of programmatic opening or an opened callback. If an operation cannot be observed or supported, keep the exact API
divergent/unsupported with a diagnostic instead of fabricating success.

### 4.4 Lifetime and migration

Native callbacks stay on the UI owner and pass existing host identity to the facade. Destruction unregisters them and retires
mirror state. Add action, observable and consumer in the same slice; no standalone state flag or second inspector manager. Release
paths retain current denial while development support is qualified.

## 5. Boundaries

Change the `WebContents` facade and the existing native devtools owner. Add no private native call to a release path. Grant no
`web.devtools` key and do not change other debug facilities.

## 6. Tasks

### T-1: Observation matrix

- **Blocked by:** B-1, B-2
- [ ] Record open, close, inspect and state observation per member for the pinned macOS and wry versions.

### T-2: Open and close

- **Blocked by:** T-1
- [ ] Implement development admission and real open and close observations. Remove the wry `devtools` feature from release
  builds. Run AC-1 to AC-5 and AC-7.

### T-3: Toggle and inspect

- **Blocked by:** T-2
- [ ] Implement toggle and inspect only where qualified. Run the toggle arm of AC-2 and AC-6.

### T-4: Qualify the backend

- **Blocked by:** T-3
- [ ] Run development and release binaries against real inspector visibility. Update supported rows one by one.

## 7. Test plan & evidence

Observe the actual inspector and the user close action. A command counter does not prove open state. Exercise every entry point in
a release binary.

For AC-1, subscribe before the call. For AC-2, reopen and observe the inspector before each close route. Test user close, facade
close and toggle separately. Each route needs a false mirror and exactly one `devtools-closed` event.

## 8. Review gates triggered

Public API and `WebEngine` design review. Permission model for any release key. Unsafe review for any new native operation.

## 9. Perf impact

Release builds do no new work. Development builds keep callbacks only for live views. No performance claim.

## 10. Open questions, blockers & unknowns

### B-1: Contract approval

- **Status:** open
- **Owner:** @0monish
- **Impact:** Blocks T-1 to T-4. A release grant stays refused until the permission owner approves its exact meaning.
- **Check:** Approve this spec, the coordinate space and the unsupported diagnostic.

### B-2: Observation method

- **Status:** open
- **Owner:** GH-397 decision owner
- **Impact:** Blocks T-1 to T-4. An unobservable member stays unsupported.
- **Check:** Name the open and close observation. Decision (2027-01-01, delegated by @0monish): a private selector is allowed in development builds only. Release builds compile it out.
