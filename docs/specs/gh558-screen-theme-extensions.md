# Spec: Screen selection, display events and native theme extensions

- Status: draft
- Tracker: GH-558
- Owner: @0monish (approval pending)
- Updated: 2026-11-06
- Pin: 0eb3ce203187f35c5276a4237189c906a5220d5a

Related tracking: #517.
Publication: grouped future implementation pack; docs only, do not merge.

## 1. Goal & non-goals

Extend the existing GH481 desktop-facts owner with display selection/events, a current cursor query, app-local theme overrides
and qualified accessibility appearance values. The observable result is source-correct values and ordered callbacks on the
admitted primary role, with native and webview effects proved separately.

Non-goals: Do not reimplement GH481 first-snapshot/Ready logic, add a screen polling service, change OS-wide theme settings, or fold GH1356
systemPreferences into this slice. Windows/Linux coordinate conversion remains a separate qualified lane. Source discovery
authorizes this draft, not feature implementation.

## 2. Spec refs

- [Owning issue](https://github.com/gyldlab/keld/issues/558)
- [Architecture 03](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/03-security.md)
- [Architecture 05](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/05-webview-and-native.md)
- [Existing desktop proposal (#1164)](https://github.com/gyldlab/keld/blob/94023b520ba5c603a53b46bc3bbb03a7aac6ccbd/docs/specs/gh481-host-pushed-display-theme/index.md)
- [Shared recovery decision input](https://github.com/gyldlab/keld/issues/481#issuecomment-6679089486)
- [Screen contract](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/screen.md)
- [Theme contract and platform fields](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/native-theme.md)
- [Theme implementation](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/api/electron_api_native_theme.cc)
- [Separate Zettlr subscription owner GH1356 (#1422)](https://github.com/gyldlab/keld/blob/8faf9f953d78969a8af967b8a70bfbfc04e75503/docs/specs/gh1356-system-preferences-theme.md)
- [Actual Zettlr display consumer](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/windows/index.ts)
- [Actual Zettlr appearance consumer](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/appearance/index.ts)

Verified source and limits: Main 0eb3ce's app/BrowserWindow-only exports are historical. At current main `bb54f367001bf5d21de6a58f360cfa0b4afc6dd1`,
selected-S1 [screen getters](https://github.com/gyldlab/keld/blob/bb54f367001bf5d21de6a58f360cfa0b4afc6dd1/packages/@keld/electron/src/screen.ts#L19-L59) and [dark-color getter](https://github.com/gyldlab/keld/blob/bb54f367001bf5d21de6a58f360cfa0b4afc6dd1/packages/@keld/electron/src/native-theme.ts#L14-L37)
read the existing desktop mirror. The remaining geometry methods, events, theme setter and appearance properties still refuse.
Reuse that GH481 foundation; neither its draft nor source handoffs qualify GH558. The original
macOS snapshot and the later Windows recovery-policy decision are distinct. Electron's cursor result is a device-independent
pixel (DIP) point. Zettlr persists getDisplayMatching(window.getBounds()).id and owns nativeTheme changes in its appearance
provider. On macOS that provider unconditionally calls systemPreferences.subscribeNotification before registering its
nativeTheme.updated listener. GH1356 owns that separate subscription; its approval and qualification are prerequisites for
the original-consumer AC-10 only. Standalone GH558 fixtures and implementation retain their own dependency graph.

All proposed API, schema, ownership and permission changes below are future contracts.
This documentation PR changes no runtime boundary and approves none of those changes.

## 3. Acceptance criteria

### AC-1: Match the pinned display oracle

- **Given:** A current admitted macOS desktop snapshot with two displays and negative desktop offsets.
- **When:** Run getDisplayMatching and getDisplayNearestPoint on fixed non-tie rectangles/points.
- **Then:** They synchronously return the same display IDs as the pinned Electron oracle and cause zero new frames across 1,000 reads each.
- **Negative control:**
  - **Single fault:** Replace the matcher with the primary display constant.
  - **At-risk precondition:** The input is unambiguously on the secondary display.
  - **Expected RED:** The display ID assertion fails.

### AC-2: Apply display state before events

- **Given:** A real display addition, removal or one-metric change.
- **When:** The Host commits the next qualified observation.
- **Then:** One corresponding event carries the correct current or removed Display, and changedMetrics names only bounds, workArea, scaleFactor or rotation that actually changed.
- **Negative control:**
  - **Single fault:** Dispatch before applying the snapshot.
  - **At-risk precondition:** A listener immediately reads getAllDisplays/getDisplayMatching.
  - **Expected RED:** The immediate read disagrees with the new observation and fails.

### AC-3: Keep replay silent

- **Given:** An identical repeated native observation and a recovery replay.
- **When:** Each is applied.
- **Then:** Getters are initialized without replaying historical display-added/removed or updated callbacks. A new actual change still emits.
- **Negative control:**
  - **Single fault:** Treat every replay snapshot as a newly added display.
  - **At-risk precondition:** Apply the repeated observation, recovery replay and positive live change.
  - **Expected RED:** The callback census fails while the positive live change remains observable.

### AC-4: Query live cursor position in DIP

- **Given:** A supported live cursor query on macOS.
- **When:** The pointer is moved to two independently witnessed positions including the secondary display.
- **Then:** The `getCursorScreenPoint` call returns current absolute DIP coordinates synchronously.
- **Negative control:**
  - **Single fault:** Return the last desktop snapshot’s cursor or, in a separate trial, raw hardware pixels.
  - **At-risk precondition:** The pointer movement and scale make the two coordinate errors observable.
  - **Expected RED:** The movement/scale-sensitive coordinate assertion fails.

### AC-5: Witness a dark override separately

- **Given:** System/light appearance and themeSource='system'.
- **When:** Set themeSource to 'dark'.
- **Then:** The immediate shouldUseDarkColors read is true and exactly one updated callback for that qualified transition follows. Repeating an unchanged qualified transition does not invent another event.
- **Negative control:**
  - **Single fault:** Set only a Bun bool while suppressing the Host mutation.
  - **At-risk precondition:** A qualified dark transition reaches the independent native appearance check.
  - **Expected RED:** The native appearance witness fails even if the bool test passes.

### AC-6: Return native and WebView appearance to system

- **Given:** A dark app override and an independently observed system appearance that stays dark.
- **When:** Select light and then system in separate barriers.
- **Then:** The app's native UI and WKWebView prefers-color-scheme must both switch to light, then back to system dark. An unavailable engine mapping yields typed unsupported behavior before a fake pass.
- **Negative control:**
  - **Single fault:** Change only native window decoration while retaining the old webview media-query result.
  - **At-risk precondition:** The native UI and CSS witnesses run at the separate light and system barriers.
  - **Expected RED:** The independent CSS witness fails.

### AC-7: Verify supported accessibility values

- **Given:** A native appearance accessibility property supported by the claimed platform.
- **When:** Its actual value is sampled.
- **Then:** The named getter matches the independent native/reference observation. Unsupported or unavailable fields are explicitly refused, never fabricated as false.
- **Negative control:**
  - **Single fault:** Hardcode one qualifying boolean to false.
  - **At-risk precondition:** Run its existing true fixture.
  - **Expected RED:** That property fails independently of dark-mode tests.

### AC-8: Keep existing update and reply order

- **Given:** A desktop update before a parked GH527 reply and a second update after that reply.
- **When:** The caller resumes.
- **Then:** It sees only the appropriate applied epoch before user listeners dispatch; old-role requests and callbacks cannot mutate or target a successor.
- **Negative control:**
  - **Single fault:** Invoke updated inside the state applier or, in a separate trial, accept a role-bound stale completion.
  - **At-risk precondition:** Exercise the existing parked-reply ordering and retired-role cases separately.
  - **Expected RED:** The independent reentrancy or generation assertion fails.

### AC-9: Refuse invalid operations without effects

- **Given:** Invalid themeSource, malformed coordinates, missing readiness/admission or over-budget update.
- **When:** Submitted.
- **Then:** A stable typed refusal precedes native effects and retains the last valid snapshot; a subsequent valid operation succeeds.
- **Negative control:**
  - **Single fault:** Coerce an unknown theme to system or, in a separate trial, accept nonfinite geometry.
  - **At-risk precondition:** The existing theme or geometry refusal case runs.
  - **Expected RED:** The refusal/no-effect assertion fails.

### AC-10: Qualify the real Zettlr consumer separately

- **Given:** Separately approved and qualified GH1356 subscription support lets the unmodified pinned macOS Zettlr appearance provider complete its initial systemPreferences.subscribeNotification call. Appearance uses system mode. Initialize darkMode to the old shouldUseDarkColors value.
- **When:** Observe an actual Host theme transition that changes shouldUseDarkColors. Move a window between displays in a separate trial.
- **Then:** The original nativeTheme.updated listener sets darkMode to the new shouldUseDarkColors value. In the movement trial, the original window provider persists the display selection under the supported contract.
- **Negative control:**
  - **Single fault:** Remove the actual provider’s nativeTheme listener while leaving synthetic theme events.
  - **At-risk precondition:** Keep qualified GH1356 subscription support and system mode. Observe the actual Boolean transition from the recorded initial value.
  - **Expected RED:** The new Boolean is observed, but the application's darkMode stays at its initial value.

## 4. Design

### 4.1 Ownership and reuse

GH481 remains the only native display/appearance provider, Host snapshot writer and admitted GH531 mirror applier. Host
observers own OS handles; Core serializes observation, subscribe, retirement and publication. Electron owns names and callback
adapters. Extend the same typed representation instead of introducing a second mirror, channel, observer cache or parser. GH531
still owns window identity.

### 4.2 Display operations

Read matching/nearest-point from one immutable applied snapshot, through one shared geometry helper. Freeze tie, zero-area,
rounding, absent-display and invalid-input behavior from the pinned source/native oracle before approval; the broad
documentation phrase alone does not select them. Events derive from consecutive admitted Host epochs, commit values before
dispatch, preserve the removed record, and never reinterpret initial/recovery replay as physical monitor changes. Define
cross-event order and coalescing jointly with GH481 so no required removal is silently lost.

### 4.3 Cursor seam

Cursor movement is not a desktop-layout change. A stale cursor field in an occasional DesktopSnapshot cannot implement a current
query. Propose a bounded synchronous query through the existing Host/UI and GH527 request path; the owning wire/admission
reviewers must approve the exact operation, current-primary eligibility, coordinate conversion and callback custody. No guessed
wire tag, continuous pointer telemetry, new Worker or change to GH481's zero-IPC geometry getters.

### 4.4 Theme override and accessibility

Keep system observation distinct from requested override and effective result. Proposed themeSource accepts exactly
system/light/dark, starts at system, and affects this application only. Synchronous assignment commits only after an approved
Host barrier, with updated deferred out of the parked applier. Compare the complete qualified theme state, not just one dark
bool. A source change and a native change can differ; record the exact event oracle before approval. Each macOS accessibility
getter has its own native source and unsupported rule.

### 4.5 Native and engine effects

Native appearance and webview CSS are two independent acceptance atoms. Electron's Chromium behavior is a reference, not
evidence WKWebView follows the same hook. The macOS engine owner must select and demonstrate the existing supported appearance
API before activation; otherwise retain typed unsupported for the setter. Do not inject application CSS or change global
preferences to imitate a Host appearance contract.

### 4.6 Trust, lifetime and bounded work

GH481 passive-fact admission does not automatically authorize cursor queries or setters. The guard/primary-role owners must
approve the narrow added request admission. Reuse existing quotas and bounded observation storage, and include current,
in-flight and retiring references in the census. Native Host-wide facts and role-bound request completions remain distinct: the
latter are fenced before mutation. Preserve GH481's chosen recovery contract; the Windows retention-versus-resample fork stays
with its existing owners.

### 4.7 Platforms and migration

Mac first. The documented point conversion APIs are Windows/Linux members; rectangle conversions are Windows-only. Wayland has
documented cursor/conversion limits and needs its own disposition. inForcedColorsMode is Windows-only, not a made-up universal
false. Migrate native provider, canonical schema, mirror, thin facade and source-backed conformance cells together after owner
approval. Unsupported methods remain explicit until that member's OS proof passes.

## 5. Boundaries

Future implementation is limited to the existing GH481 provider/mirror and GH531/GH527 request composition, the Electron
screen/nativeTheme facade, and mapped compatibility tests. Current publication changes only this spec and handoff/PR metadata.
Do not edit active desktop/native worktrees, shared schema or architecture in this draft.

## 6. Tasks

Ordered, each independently reviewable.

### T-1: Freeze desktop and appearance oracles

- **Blocked by:** none
- [ ] Freeze the member/platform table, exact event/geometry oracles, cursor/setter admission, theme-to-WKWebView mapping and GH481
  dependency revisions; record pending cells before implementation.

### T-2: Extend the existing desktop provider and mirror

- **Blocked by:** T-1
- [ ] Extend the one desktop provider/mirror with geometry events and qualified appearance properties, including replay/parked/update
  negative controls and zero-frame read proof.

### T-3: Integrate cursor and app-local appearance

- **Blocked by:** T-2
- [ ] Integrate the jointly approved current cursor and app-local theme operations with native effects, synchronous barriers, bounded
  failure and independent CSS/native witnesses.

### T-4: Qualify macOS fixtures and original consumers

- **Blocked by:** T-3
- [ ] Run paired macOS fixtures. Run the original Zettlr appearance/window consumers only after GH1356's subscription support is
  separately approved and qualified; flip only evidenced members and leave other engines/platforms unknown.

## 7. Test plan & evidence

AC-1–AC-4 require paired physical multi-display/coordinate fixtures, with source snapshots for deterministic tie/boundary cases.
AC-5–AC-7 separately witness native appearance and WKWebView CSS; controlled fixture overrides must not change the user's global
settings. AC-8–AC-9 use explicit writer/reply/retirement barriers and a healthy follow-up. AC-10 executes the real application
consumer with the qualified GH1356 subscription precondition. Record the old and new shouldUseDarkColors values and the
original listener's update of darkMode. Observe display selection separately. A stubbed or omitted systemPreferences subscription can support
only a narrower GH558 fixture; it cannot pass AC-10 or count as original-Zettlr evidence. Do not block standalone GH558
implementation on the later product-composition receipt. Qualify theme notifications against the pinned Electron build before
making an exact unchanged-value event claim.

Every acceptance criterion has an independently observable outcome and named negative control.
Record source commit, pinned reference, exact platform/runtime and raw receipt for every claimed result.
Documentation validation covers immutable source/readback, ten sections, controls and file limits.
Runtime, native and original-app tests are planned, not executed by this drafting session.
GitHub documentation CI cannot establish platform acceptance. Local `just ci`, hooks and machine
closeout were not run: the user restricted this work to GitHub. Official upstream GitHub sources
were read within that restriction; no Context7 query or external-machine evidence is claimed.

## 8. Review gates triggered

Future public API, wire protocol and permission-model review; GH481/GH531/GH446 lifecycle alignment. Any new native FFI needs
its nearest owner's explicit unsafe allowance and independent review. No dependency addition is proposed or authorized.

Status remains draft. Implementation requires the section 10 decisions and approval of the exact contract.
Draft publication does not approve an upstream dependency or change a parked implementation schedule.

## 9. Perf impact

Preserve zero IPC for cached geometry/appearance reads. Measure native observer churn, retained snapshot/event bytes, cursor
call latency and setter UI tail separately. No performance gain is claimed; new event payload limits and aggregate pressure
disposition require the existing owners' approval.

## 10. Open questions, blockers & unknowns

Independent review must refute or fix concrete findings on the published revision. Platform gaps
remain explicit; no unexecuted acceptance test is reported as passed.

### Q-1: Geometry, events and availability

Approve exact geometry ties/invalid inputs, event order/coalescing, replay suppression and per-field native availability.

### Q-2: Cursor and setter contract

Approve cursor/setter request admission and the single schema/transport extension; no new capability or numeric allocation is
assumed.

### Q-3: Appearance and setter qualification

Select and qualify macOS native plus WKWebView appearance behavior and synchronous setter failure semantics.

### Q-4: Desktop dependencies and recovery policy

Bind the current approved GH481/GH531/GH446 composition and resolve any claimed platform's recovery-policy fork before
implementation.
