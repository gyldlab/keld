# Spec: macOS system appearance subscriptions for Zettlr

- Status: draft
- Tracker: GH-1356
- Owner: @0monish
- Updated: 2027-01-02
- Pin: 030ee225faf429b45af0116a212859563f3277ff

## 1. Goal & non-goals

Zettlr's AppearanceProvider must be able to register for a macOS system-theme change before creating a window, then react exactly once per observed system transition. Expose the three requested systemPreferences members to the admitted Electron main facade. The first slice supports the exact notification Zettlr consumes. The operating system's general notification center stays privileged.

## 2. Spec refs

[Tracker and dependency map](https://github.com/gyldlab/keld/issues/1356), [host observation #481](https://github.com/gyldlab/keld/issues/481), [effective appearance #558](https://github.com/gyldlab/keld/issues/558) ([screen and theme spec](gh558-screen-theme-extensions.md)),
[closed draft mirror design](https://github.com/gyldlab/keld/blob/5de312ec0c8517cbb57733baaebc63e5d9ccd343/docs/specs/gh481-host-pushed-display-theme.md).
[Compatibility policy](../architecture/04-electron-compat.md), [principal boundary](../architecture/03-security.md), existing export surface `packages/@keld/electron/src/index.ts:136`.

Upstream [Electron API][edoc] and [macOS binding][ebind] establish numeric subscription IDs, callback arguments, unsubscribe by ID and RGBA output. [Zettlr's constructor][zapp] uses the OS event and the effective-theme event for different purposes. [Its color helper][zcolor] catches failures and supplies its own fallback.

FACT: The pinned macOS binding starts with an empty sender string and uses a dictionary for user information. [Electron binding][ebind].

FACT: The same binding throws for a name that is neither a string nor null. Keep that refusal. [Electron binding][ebind].

FACT: Zettlr subscribes to `AppleInterfaceThemeChangedNotification` separately from `nativeTheme.on('updated', ...)`. [Consumer][zapp]. Sources retrieved 2026-11-06.

FACT: [Zettlr proof owner #1354](https://github.com/gyldlab/keld/issues/1354) selects v4.9.0 for application acceptance. Its Electron lock is 44.9.1. The KELD API oracle stays 44.4.5. The older demand sample e6c7fd8 remains historical.

FACT: `packages/@keld/electron/src/native-theme.ts:33` returns the effective appearance on the supported path. Its event methods and `themeSource` remain unsupported.
FACT: `packages/@keld/electron/src/index.ts:136` does not export `systemPreferences`. A named import of it fails to link.
FACT: The macOS Host now sends new desktop facts after Init (`crates/keld-core/src/app_session/window_router.rs:915`). They carry the app's effective appearance.
This partial coverage does not qualify the proposed subscriptions or resolve B-1, B-2 or Q-1.

## 3. Acceptance criteria

### AC-1: Record the reference behavior

- **Given:** Electron 44.4.5 runs a main-process fixture.
- **When:** Register the same callback object twice. Deliver a notification, remove one live ID and an unknown ID, then deliver another notification.
- **Then:** Record two distinct numeric IDs and the callback's arguments on both initial invocations. After removal, the second delivery invokes it once.
- Read accent color separately and record RGBA output for that operation.
- **Negative control:**
  - **Single fault:** Store only the first of two subscriptions in the reference fixture.
  - **At-risk precondition:** Register the same callback twice under distinct IDs.
  - **Expected RED:** The second expected registration is missing from the census.

### AC-2: Register before the first window

- **Given:** The real AppearanceProvider constructor runs on Darwin with zero windows.
- **When:** Install its subscription, then deliver the initial system-appearance seed.
- **Then:** Construction succeeds. Each registration has a distinct live integer ID. Seeding triggers zero change callbacks.
- **Negative control:**
  - **Single fault:** Emit on seed.
  - **At-risk precondition:** Register a counting callback before the first snapshot arrives.
  - **Expected RED:** The counter changes before any OS transition.

### AC-3: Separate OS transitions from app appearance

- **Given:** The app forces light. The system is light and the baseline is applied.
- **When:** Switch the OS to dark while the effective app stays light.
- **Then:** Deliver exactly one callback per supported subscriber with the exact event name.
- **Negative control:**
  - **Single fault:** Drive subscriptions from effective app appearance only.
  - **At-risk precondition:** Keep the app pinned light across the real system transition.
  - **Expected RED:** The OS transition has zero callbacks.

### AC-4: Suppress unrelated updates

- **Given:** Keep the OS appearance fixed on a live admitted generation.
- **When:** Change app themeSource, update display geometry and replay the same revision.
- **Then:** Each control fires zero OS-theme callbacks. A following genuine OS transition fires one.
- **Negative control:**
  - **Single fault:** Publish the event on every nativeTheme update.
  - **At-risk precondition:** Change only the app override while OS appearance stays fixed.
  - **Expected RED:** The observer records a spurious OS notification.

### AC-5: Revoke per subscription and generation

- **Given:** Two subscriptions and two queued old-generation deliveries exist.
- **When:** Unsubscribe one live ID and an unknown ID. Release the first event. Replace the generation, then release the second event.
- **Then:** Only the surviving registration receives the first event. Neither old registration nor the successor receives the second event.
  In a separate run, subscribe A, unsubscribe A, subscribe C, then repeat cleanup with A's ID. C retains its distinct ID and receives the next transition.
  In another run, retain A's ID and unsubscribe method, replace the generation, then subscribe C.
  Call both the retired and current methods with A's ID. C has a different ID and receives the next transition.
- **Negative control:**
  - **Single fault:** Leave a removed ID eligible during dispatch.
  - **At-risk precondition:** Schedule removal before dispatch reaches that still-referenced callback.
  - **Expected RED:** A removed registration appears in the callback log.

### AC-6: Close the supported notification set

- **Given:** The admitted facade exposes one supported system-theme name.
- **When:** Register another string and null. Drive a known unrelated notification and a genuine theme change.
- **Then:** Unsupported names are inert and explicitly divergent. No general native observer is created.
- **Negative control:**
  - **Single fault:** Forward a null name to the distributed notification center.
  - **At-risk precondition:** Hold a null registration live when the unrelated notification occurs.
  - **Expected RED:** The platform registration census shows a wildcard observer.

### AC-7: Preserve the app's accent fallback

- **Given:** The first slice has no approved RGBA host fact.
- **When:** Call getAccentColor directly and through Zettlr's original color helper.
- **Then:** The direct call raises the typed unsupported error. Zettlr supplies its own fallback.
- **Negative control:**
  - **Single fault:** Return a hardcoded Zettlr accent.
  - **At-risk precondition:** Run the direct getter before the application helper.
  - **Expected RED:** The direct error assertion fails even if the UI color looks identical.

### AC-8: Preserve a transition before seed capture

- **Given:** B-2 is closed. One supported registration exists before the initial seed arrives. The OS is light.
- **When:** Change the OS to dark after registration but before Host mirror capture. Deliver the approved baseline and transition records.
- **Then:** The subscriber receives exactly one dark-transition callback. Baseline application alone produces no callback.
- **Negative control:**
  - **Single fault:** Replace the baseline and transition records with only the latest dark snapshot.
  - **At-risk precondition:** Hold capture until the registered subscriber's light-to-dark transition has committed.
  - **Expected RED:** The callback census is zero instead of one.

## 4. Design

The input is the OS appearance transition already observed by the single Host owner. The app's effective dark mode can differ when it overrides themeSource. Compare
underlying system appearance across two valid revisions. Do not attach the subscriber directly to every `nativeTheme.updated`. Zettlr uses the system signal
specifically to escape a forced override. If #481/#558 expose only the effective value, hold delivery until the mirror owner supplies an approved distinction.

Keep one role-local table keyed by an opaque integer. Registration records a callback and a supported/inert selector. An identical callback subscribed twice gets two
entries. Subscribe/unsubscribe issue zero host calls. Use the existing facade lifecycle to retire registrations on disconnect and prevent ID collision within the
same live generation. Allocate monotonically increasing safe integer IDs. Never reuse an ID during the JavaScript runtime lifetime, including after removal or generation replacement.
Keep the numeric allocator outside the generation registry. Generation replacement must not reset the allocator.
Repeated unsubscribe of a removed ID is a no-op. It cannot remove a later registration.
Bind internal registrations and captured unsubscribe methods to their generation. A retired method cannot access the successor registry.
Keep the public handle numeric. Passing an old numeric handle to the current method is harmless because IDs never repeat.
Refuse allocation before numeric exhaustion or precision loss. Do not wrap, reuse an ID, or mutate existing registrations.
Q-1 approval must set the finite ID ceiling and typed exhaustion diagnostic.
Dispatch snapshots retain registration identity, not only the numeric ID.
Before invocation, require the table entry to be that exact registration. A replacement sharing an old numeric ID is ineligible.
Validate before allocation. Bound active entries with the facade's approved retention policy; exact budget and exhaustion diagnostic belong in
approval.

An authenticated Host seed establishes the baseline without a callback. Seed arrival does not define when registration became eligible.
Preserve OS transitions after registration, including transitions before mirror capture. AC-8 is conditional on B-2.
Do not infer a transition from the seed value alone. That inference cannot distinguish an unchanged dark system from light-to-dark.

FACT: The mirror keeps only the latest snapshot (`crates/keld-core/src/app_session/window_router.rs:181`). The [draft mirror design] says the same for Subscribe capture.
A change that commits before capture sends no earlier baseline. The current proposal therefore cannot satisfy AC-8 using that snapshot alone.
B-2 blocks delivery implementation until the mirror owners approve a bounded ordering contract.
Do not add per-registration Host calls, another observer, or unbounded replay history to bypass B-2.

After the approved baseline, a genuine OS change takes a snapshot of eligible IDs in registration order. Recheck membership before
invoking each ID. New registrations during dispatch wait for the next transition. Removing the current or a later registration is safe. Preserve the existing facade
error-reporting policy if a callback throws, so one callback cannot prevent delivery to unrelated registrations.

The supported callback carries the exact event name. Never forward a distributed userInfo dictionary or arbitrary sender. Use a fresh empty dictionary and empty
string in the other two argument positions as a documented projected payload. Do not claim full parity for listeners that inspect metadata. For null, the pinned
Electron binding supports all senders/names. Return an inert handle and record the divergence; never grant a wildcard.

Choose the canonical unsupported-member error (`KELD-COMPAT-013`, `packages/@keld/electron/src/unsupported.ts:59`) for getAccentColor until an independently approved accent fact exists. The
Zettlr source calls this inside a try/catch and owns the fallback value. Fabricating a color in KELD would hide missing support. An eventual native RGBA cell must verify byte order, alpha, and absence of a hash prefix.

No new native observer, framework-level configuration or persisted registration. The admitted main role owns handlers. The Host owns system facts, role eligibility, and the existing stream. There are no new renderer or generic notification permissions. A second Cocoa observer or separate app-link subscription for each subscriber fails the single-owner contract.

## 5. Boundaries

Implement in the canonical Electron module, the process-local subscriber registry, and conformance cells. Coordinate any missing raw OS fact with #481/#558. Other systemPreferences members remain with #482. Linux and Windows have independent platform rows. This spec does not enable posting notifications, arbitrary native names, or a new sender metadata channel.

## 6. Tasks

### T-1: Record supported and divergent cells

- **Blocked by:** none

Land missing red conformance rows and record the pinned Electron cases. Verify link-time export ownership against the [GH-565 spec](gh565-link-time-electron-bindings/index.md). Trace the current host fact from acquisition to a zero-window role.

### T-2: Implement local registration and fallback

- **Blocked by:** T-1, B-1, Q-1

Implement the bounded registry and typed accent fallback, with subscribe/unsubscribe and generation teardown as a usable vertical slice. Registering a callback must work before window construction.

### T-3: Qualify raw OS appearance delivery

- **Blocked by:** T-2, B-2

Attach one projection to the approved #481/#558 apply path. Run AC-8 and its unchanged-system control before enabling delivery. Run forced-theme and reentrancy controls and the actual Zettlr constructor on macOS. Update the compatibility record with the captured divergence.


## 7. Test plan & evidence

| Criteria | Oracle and targeted defect |
|---|---|
| 1, 2 | Count host observer creation and app-link messages before and after two subscriptions. Count callbacks at seed time. Registering a second native observer or firing on seed must fail. |
| 3, 4 | Drive OS changes and app overrides separately while the other stays fixed. A test listening to effective dark mode alone must miss the forced-light case or spuriously fire on an override. |
| 5 | A removes B and registers C during dispatch. C gets a fresh ID and waits for the next transition. Repeat cleanup with B's stale ID before the next transition. C must survive. An ID-reuse mutant must fail this assertion. Then replace the generation and deliver an old queued callback. No retired registration fires. |
| 6 | Register a distinct name and null. Inject a verified OS transition and an unrelated native notification. Assert the supported control fires and census shows zero arbitrary platform observers. |
| 7 | Run original getSystemColors with a transparent spy around the real getter. Record and rethrow its unchanged error; assert the typed diagnostic and exact helper fallback. Do not synthesize failure in the spy. A hardcoded-color mutant must fail the diagnostic assertion. |

Test dispatch identity separately with a test-only table replacement that bypasses allocation.
A numeric-membership-only mutant must wrongly invoke the replacement and fail. Production allocation must never permit that ID reuse.
Separately inject matching numeric IDs into retired and successor registries through a test-only seam.
Invoke the retired generation-bound method. The successor must remain active. A method redirected to the current registry must fail this control.
Also test production generation replacement without injection. A reset-counter mutant must fail the distinct-ID assertion in AC-5.
Keep one named supported survivor live, with an ID different from the wrapped target.
The approved active budget must permit this survivor and one additional registration.
Use a test-only seam to position the allocator at the last available ID before the Q-1 approved ceiling.
The seam changes only allocator position, never production capacity checks, allocation, refusal, or diagnostics. Exclude the seam from production builds.
Allocate and remove that final ID through normal methods. Keep active entries below the approved retention limit.
Leave the wrapped ID unused. Attempt another subscription and assert the typed exhaustion diagnostic without table mutation.
A wrapping allocator mutant must allocate instead and fail this assertion. Assert the survivor retains its exact registration identity and receives the next transition exactly once.
These are implementation acceptance controls, not evidence of executed native behavior.

For AC-8, retain the observed registration, OS-transition, capture, baseline-apply and callback order.
Also run registration without an OS change, change after capture, two opposite changes before seed, and unsubscribe before delivery.
Require zero callbacks for unchanged seed and removed registrations. Require ordered callbacks for both retained transitions, despite identical initial/final values.
For the eligibility control, register A, commit light-to-dark, then register B before capture. Baseline application sends neither a callback.
Replay sends the dark callback once to A only; a later dark-to-light change reaches both. A replay that uses only the table at delivery must fail this control.
Fence queued records on generation replacement. A successor cannot receive old registrations' events.
Use the approved overflow and deadline controls from B-2. Do not report an accepted stream after silently losing a transition.

Record macOS, app/profile, Electron executable, source revisions, registration counts, OS/effective values and callback sequence. No desktop observation has been run for this proposal.

### E-1: Zettlr and Electron source trace

- **Run:** [AppearanceProvider][zapp], [color helper][zcolor] and [native implementation][ebind]
- **n:** One unconditionally registered system name and one accent read protected by try/catch
- **Environment:** Pinned GitHub sources on 2026-11-06
- **Limits:** No OS notification, registration or executable app construction was exercised.

## 8. Review gates triggered

Public API and permission model. A change to the shared mirror wire shape requires its owner's independent protocol review. This document changes no runtime authority or dependencies.

## 9. Perf impact

No measurement. Count host observations per OS transition and messages per registration. Callback work is proportional to active supported subscribers. Verify cleanup returns the registration count to baseline.

## 10. Open questions, blockers & unknowns

### B-1: Qualify system appearance under override

- **Status:** open
- **Owner:** The #481 and #558 mirror owners
- **Impact:** An effective-theme-only mirror cannot implement the actual Zettlr callback.
- **Check:** Observe an OS change while the app forces light and identify its authenticated underlying source. Forcing light needs the GH-558 `themeSource` setter.

### B-2: Approve pre-seed transition custody

- **Status:** open
- **Owner:** The #481/#558 mirror owners and #1356 facade owner
- **Impact:** T-3 and pre-seed delivery remain blocked. Latest-state replay does not establish transition history after registration.
- **Check:** Pin an approved shared ordering contract and its finite bounds in both owning specs. T-3 then executes AC-8.

The contract must identify the baseline, registration eligibility point, and ordered transition records on the existing authenticated stream.
It must specify finite retained-record limits, overflow behavior, startup deadline, and generation retirement.
Evaluate bounded ordered bootstrap replay against the registration and capture ordering in AC-8. Reject unenforceable eligibility assumptions.
If that ordering cannot be supported, keep B-2 open. Do not claim AC-8 passes when its adverse ordering is unreachable.
Changing registration eligibility or the no-Host-call rule requires explicit public-contract approval and revised acceptance controls. This document approves no protocol change.
Record the selected contract in both owning specs before closing B-2. Test-only feasibility can proceed without enabling shipping delivery.

### Q-1: Approve the bounded subscription contract

Approve the inert-null and metadata projection divergences, numeric retention budget, exhaustion behavior, and source of the system-level fact when themeSource is overridden. The actual OS event/order and native app behavior require their own receipts.

[edoc]: https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/system-preferences.md
[ebind]: https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/api/electron_api_system_preferences_mac.mm
[zapp]: https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/appearance/index.ts#L77-L111
[zcolor]: https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/common/util/get-system-colors.ts#L23-L47

[draft mirror design]: https://github.com/gyldlab/keld/blob/5de312ec0c8517cbb57733baaebc63e5d9ccd343/docs/specs/gh481-host-pushed-display-theme.md#L363-L375
