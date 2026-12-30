# Spec: Windows desktop facts through the shared mirror

- Status: draft
- Tracker: GH-1186
- Owner: 0monish (draft owner; GH-481 and GH-446 retain shared approval)
- Updated: 2026-12-30
- Pin: 1b452353588b1c151d499150c78c08bb5821413b

GH-1186 uses the #517 tracker exception.

## 1. Goal & non-goals

Qualify native Windows display identity, bounds, work area, scale and effective
application appearance for the existing desktop snapshot mirror. A selected application
must receive its first qualified snapshot before its accepted window Subscribe permits
facade Ready. Later observations and a recovered primary role must use the same shared
snapshot, writer and generation fences. Synchronous screen/theme reads must be local.
The executable fixture in this change supplies native feasibility and contract
evidence; it does not activate the production Windows facade.

This is a Windows-specific amendment proposal to the canonical GH481 contract, not a
replacement desktop specification. Shared rules below are references to the existing
owner decisions, not new authority. The [bounded S1
decision](https://github.com/gyldlab/keld/issues/481#issuecomment-6556306946) defines
the shared snapshot and pending-subscription behavior. Its [selection
follow-up](https://github.com/gyldlab/keld/issues/481#issuecomment-6557264649) approves
only a macOS development path.

Current-contract paragraphs in §1 and §4 carry one label each: FACT (an owner decision or code at a cited pin), INFERRED (this proposal's reasoning) or UNKNOWN (no check has decided it). Historical evidence (AC-1 through AC-8, E-1) is not labelled.

Two later owner decisions now bound the current Windows contract:

- FACT. **Approved Windows envelope** ([GH481
  approval](https://github.com/gyldlab/keld/issues/481#issuecomment-6800617450)):
  exactly one connected monitor, one available active target, primary bounds at origin,
  owned per-monitor-V2 UI-thread DPI evidence, text scale 1.0, high contrast off and an
  observed light application appearance. Identity stays the bounded Host-session map.
  The first sample precedes HostInitialized, and Subscribe replay stays ordered. A failed
  or unsupported sample yields the existing unavailable result, `KELD-CORE-049`.
  Post-Init refresh uses the two reviewed existing scale and theme events with
  current-reader fencing. Ready and deadlines do not change.
- FACT. **Approved caller deadline** ([GH446
  decision](https://github.com/gyldlab/keld/issues/446#issuecomment-6962777320)): one
  absolute 30-second deadline from the first admitted Subscribe. It splits into
  10 seconds to UI-loop entry, the unchanged 15-second native Init and 5 seconds for
  replay settlement. Nothing resets it.

FACT: production implementation of that envelope belongs to
[#1531](https://github.com/gyldlab/keld/issues/1531). Broader appearance, topology and
work-area notification coverage remain separate follow-up scope. The F1–F8 cells and
AC-1 through AC-8 below are historical pinned evidence from the original, broader
experiment. They used the original 5-second fixture deadline. Their receipts are kept
in history at commit `99642ad3f` and do not define the current contract.

Explicit non-goals:

- No second desktop mirror, RPC per getter, new transport channel or new Ready/security rule.
- No concurrent edit to the W2 lead's native loop, Core coordinator, Host lifecycle or release paths.
- No change to global display, DPI, text-size, theme or accessibility settings for testing.
- No claim of mixed-DPI multi-monitor layout, forced-colors conversion, live display/theme notification delivery, stable cross-reboot IDs or Electron display-ID equality.
- No main merge, auto-merge, capability enablement, renderer source carrier or managed BrowserWindow integration.

## 2. Spec refs

| Authority | Governing contract |
| --- | --- |
| [Architecture overview](../architecture/01-overview.md), [IPC](../architecture/02-ipc.md), [security](../architecture/03-security.md) | Existing process ownership, authenticated channels, default-deny admission and bounded messages. |
| [Electron compatibility](../architecture/04-electron-compat.md), [native webview](../architecture/05-webview-and-native.md) | Compatibility requires measured native behavior and one native owner. |
| [GH531 window registry](gh531-window-registry-close-state-machine.md) | One window subscription, ordered writer, current role/generation and survivor replay. |
| [GH1188 Windows adapter](gh1188-windows-window-adapter.md) | Lead-owned real Windows Init and lifecycle. This proposal does not supersede its prerequisites. |
| [GH481 S1 approval](https://github.com/gyldlab/keld/issues/481#issuecomment-6556306946) | Tag 7 complete optional desktop snapshot, bounded cache, pending Subscribe, typed unavailable, fixed deadlines. |
| [GH481 follow-up](https://github.com/gyldlab/keld/issues/481#issuecomment-6557264649) | At most one preceding desktop event on the existing Init deadline; macOS-only development selection. |
| [GH446 Ready approval](https://github.com/gyldlab/keld/issues/446#issuecomment-6371650353) | Facade Ready requires raw Ready, applied replay and accepted correlated Subscribe. |
| [GH481 Windows envelope](https://github.com/gyldlab/keld/issues/481#issuecomment-6800617450) | Approved one-monitor, one-target, light-only, text-scale-1 Windows scope and post-Init refresh by the reviewed scale/theme events. |
| [GH446 caller deadline](https://github.com/gyldlab/keld/issues/446#issuecomment-6962777320) | Approved 30-second absolute caller deadline: 10 seconds to loop entry, 15 seconds Init, 5 seconds replay. |
| [GH481 Windows proposal](https://github.com/gyldlab/keld/issues/481#issuecomment-6686490913) | Approved bounded Windows proposal, including replacement resampling (§5). |

### External citations

FACT: each external decision cited in this spec, with a verbatim quote. All were retrieved on 2026-12-30.

- [GH481 S1 approval](https://github.com/gyldlab/keld/issues/481#issuecomment-6556306946): "Checked nonzero u64 epochs never wrap."
- [GH481 follow-up](https://github.com/gyldlab/keld/issues/481#issuecomment-6557264649): "select the bounded macOS development path using the existing immutable Host launch facts and facade selection"
- [GH446 Ready approval](https://github.com/gyldlab/keld/issues/446#issuecomment-6371650353): "Ready is the first application-lifecycle EVENT; an accepted Subscribe REPLY may precede it."
- [GH481 Windows proposal](https://github.com/gyldlab/keld/issues/481#issuecomment-6686490913): "retiring A clears eligible cached desktop facts; B must acquire fresh facts."
- [GH481 Windows envelope](https://github.com/gyldlab/keld/issues/481#issuecomment-6800617450): "The scope requires exactly one connected monitor, one available active target and primary bounds at origin"
- [GH446 caller deadline](https://github.com/gyldlab/keld/issues/446#issuecomment-6962777320): "Decision: approve a 30-second absolute caller deadline, with a 10 + 15 + 5 second decomposition."
- [GH1186 catalog-key claim](https://github.com/gyldlab/keld/issues/1186#issuecomment-6646655855): "Extend exact edit ownership only to" the `KELD-CORE-049` catalog key.
- [GH1186 generated-corpus claim](https://github.com/gyldlab/keld/issues/1186#issuecomment-6646939854): "Extend the same bounded W4 expected paths only to the generated `llms-full.txt` consequence"

Inspected source bases are main `df99602ef10abd2cd6f3b5c633ba6d1cffee97bc`, immutable S1 `e09b520eaee1e4bd69bd0bde2137ec52f0fed18a`, and tested W2 PR1403 `fe9a4ab8d69823c8ead58281ab1715a811a75835`. Earlier PR1397/PR1400 applicability checks are historical. Current-head equivalence is recorded below and never implies complete integration or compilation.

S1 exists in the Mac composition and is absent from current main and PR1397. The exact
eleven shared fixture inputs are pinned by Git blob in
`tools/windows_desktop_facts/shared-pin.json:1`. They are exported
without edits for testing, not committed as a second implementation. The shared owner
must publish a portable dependency. Do not cherry-pick the 50-file S1 composition
wholesale.

## 3. Acceptance criteria

AC-1 through AC-8 correspond to historical feasibility cells F1 through F8. They record
the original broader experiment and its 5-second fixture. AC-9 through AC-14 apply
to the approved envelope in §1.
AC-9 through AC-14 correspond to production gates P1 through P6. This draft
cannot authorize those gates. A test plan is not a result. Executed counts,
failures, and hashes stay in the evidence report and PR.

### AC-1: Capture complete native facts (F1)
- **Given:** Ramani's unchanged desktop and an isolated native probe.
- **When:** Run the probe in the exact per-monitor-v2 process awareness context.
- **Then:** Return the actual DisplayConfig target set, physical monitor/work rectangles, and effective DPI.
  Report high contrast and application/system theme. Retain every native failure as unavailable.
  The probe owns no window or persistent native handle.
- **Negative control:**
  - **Single fault:** Omit the complete DisplayConfig target set from a native sample.
  - **At-risk precondition:** The owned probe captures a valid sample from the unchanged Windows desktop.
  - **Expected RED:** The complete-facts assertion rejects the incomplete sample.

### AC-2: Qualify the single-primary projection (F2)
- **Given:** One primary display at physical origin and no forced colors.
- **When:** Combine the actual WinRT text-scale observation with native DPI.
- **Then:** Return enclosing logical rectangles, positive effective scale, and the system application dark/light choice.
  The independent physical mode/SPI and exact Electron oracle agree on current geometry and theme.
- **Negative control:**
  - **Single fault:** Use physical geometry directly as logical geometry.
  - **At-risk precondition:** The independently measured scale is not one.
  - **Expected RED:** The independently observed geometry differs from the projected geometry.

### AC-3: Retain native refusals (F3)
- **Given:** An invalid monitor, invalid DPI enum, or malformed high-contrast query size.
- **When:** Call the same native wrappers as the valid probe. Also check an unaware process at non-unit DPI.
- **Then:** Each native API failure exits nonzero and emits no sample. Physical-unit validation refuses the unaware process.
  Do not fabricate an HRESULT or change global settings.
- **Negative control:**
  - **Single fault:** Convert the actual invalid-monitor failure to a default sample.
  - **At-risk precondition:** The normal monitor wrapper receives the isolated invalid monitor control.
  - **Expected RED:** The process exits successfully or emits a sample where the control requires a refusal.

### AC-4: Retain bounded Host-session display IDs (F4)
- **Given:** The deterministic control supplies distinct complete native target sets.
- **When:** Reorder or disconnect targets, recover a Bun role, and attempt a 33rd distinct lifetime identity.
- **Then:** Known retained targets map to their original nonzero u32 IDs. A different set maps differently.
  Refuse the 33rd identity without eviction or partial allocation.
  The raw live target tuple is a separate native measurement, not this synthetic proof.
- **Negative control:**
  - **Single fault:** Return one constant ID for every distinct target set.
  - **At-risk precondition:** One synthetic Host session observes two different complete target sets.
  - **Expected RED:** The distinct-target assertion observes equal IDs.

### AC-5: Apply the first snapshot before accepting Subscribe (F5)
- **Given:** A real S1 LifecycleLink/WorkerLink on a Windows named pipe with a scripted test Host.
- **When:** Send a valid Subscribe before the first sample. The native-selected test starts its sampler only after it proves the pending state.
- **Then:** Subscribe remains pending until the client applies desktop replay before the correlated Subscribed reply permits resolution.
  The scripted Host does not establish Windows Core admission.
- **Negative control:**
  - **Single fault:** Accept Subscribe before the first sample.
  - **At-risk precondition:** A valid request is pending, and the sampler has not run.
  - **Expected RED:** The pending-state or replay-before-Subscribe assertion fails.

### AC-6: Apply ordered invalidation and keep reads local (F6)
- **Given:** The exact shared source has an accepted subscription on the real client pipe.
- **When:** Deliver newer complete snapshots or invalidation, an equal epoch with equal facts, and contradictory or regressing epochs.
- **Then:** Apply valid events in order. Equal epoch and equal facts are idempotent.
  Reject contradictory or regressing epochs. Local reads add no Host CALL frames.
- **Negative control:**
  - **Single fault:** Accept an equal epoch with contradictory facts.
  - **At-risk precondition:** A source with an existing snapshot observes different facts at the same epoch.
  - **Expected RED:** The source accepts the contradictory update instead of rejecting it.

### AC-7: Replay the latest snapshot to a new primary (F7)
- **Given:** A retired client mirror and a fresh primary link with survivor/latest replay.
- **When:** Send the replay to the new primary.
- **Then:** The fresh role sees the latest desktop. The retired source refuses further application.
  The real Core stale-generation completion fence remains in AC-10 and AC-12.
- **Negative control:**
  - **Single fault:** Replay an earlier snapshot to the fresh role.
  - **At-risk precondition:** The original role applied a newer snapshot before retirement.
  - **Expected RED:** The fresh-role latest-snapshot assertion fails.

### AC-8: Keep the original 5-second fixture timeout (F8, historical)
- **Given:** The first desktop observation never completes.
- **When:** Let the original 5,000-ms Subscribe caller deadline expire.
- **Then:** The actual client rejects Subscribe and retains that rejected state through retirement.
  The test checks the 5,000-ms setting separately from elapsed time
  (`tools/windows_desktop_facts/subscribe_contract.test.ts:159-169`).
  The elapsed window is 4,900 ms inclusive to 7,000 ms exclusive.
  The test does not establish the 15-second Core watchdog.
  The approved 30-second caller deadline in §1 supersedes this fixture value.
- **Negative control:**
  - **Single fault:** Shorten the configured Subscribe caller timeout.
  - **At-risk precondition:** The fixture imports the actual shared caller timeout before sending Subscribe.
  - **Expected RED:** The configuration assertion rejects a timeout other than 5,000 ms.

### AC-9: Bind first capture to approved Windows Init (P1)
- **Given:** The #1531 owner applies the first-Init seam for the approved envelope.
- **When:** Run genuine first Tao Init for selected and unselected starts, including a selected native failure.
- **Then:** For the selected start, collect one native sample. Emit DesktopObserved before HostInitialized.
  The unselected path performs no capture. Native failure takes the shared unavailable path.
- **Negative control:**
  - **Single fault:** Run the capture for an unselected start.
  - **At-risk precondition:** The actual Windows Host has no selected desktop scope.
  - **Expected RED:** The observed native capture count is not zero.

### AC-10: Keep real Core Subscribe pending until atomic replay (P2)
- **Given:** The current authenticated primary uses the portable S1 router/coordinator composition.
- **When:** Send Subscribe before the first sample and complete the sample, or refuse it.
- **Then:** Retain at most one pending correlation and no subscriber or replay while pending.
  On completion the existing writer emits desktop, survivor windows, then correlated Subscribed in one batch.
  Refusal returns KELD-CORE-049 with zero replay.
- **Negative control:**
  - **Single fault:** Write correlated Subscribed before its desktop replay.
  - **At-risk precondition:** The authenticated primary has one pending correlation when the desktop sample completes.
  - **Expected RED:** The real Core replay sequence is incorrect.

### AC-11: Refresh without replaying Ready (P3)
- **Given:** Init is accepted under the approved envelope.
- **When:** Deliver a genuine reviewed scale or theme event to the existing router for the current reader.
- **Then:** Advance or invalidate the snapshot without republishing Ready or resetting its epoch or deadlines.
  The current S1 coordinator rejects this path until #1531 composes it.
- **Negative control:**
  - **Single fault:** Republish Ready when a later refresh arrives.
  - **At-risk precondition:** A real subsequent refresh arrives after the first Ready.
  - **Expected RED:** The Ready publication count is greater than one.

### AC-12: Preserve the watchdog and current role (P4)
- **Given:** An actual Windows Core coordinator has an Init watchdog and a role can retire.
- **When:** Deliver duplicate or late desktop observations, including an observation after retirement.
- **Then:** Do not extend the 15-second Init watchdog, reauthorize the stale role, or publish Ready.
  The integrated owner tests duplicate correlations and late native completion.
- **Negative control:**
  - **Single fault:** Rearm the Init watchdog on a duplicate desktop observation.
  - **At-risk precondition:** A duplicate arrives while the original watchdog is active.
  - **Expected RED:** The measured watchdog no longer expires at its original deadline.

### AC-13: Keep facade reads and consumers windowless (P5)
- **Given:** The production facade has recovered from a selected desktop replay.
- **When:** Read screen and theme. Deliver a desktop event to both actual window-only consumers.
- **Then:** The getters read local state without a Host CALL. Neither window-only consumer dereferences a window for a desktop event.
  Use the S1 consumer corrections and the reviewed Windows facade selection.
- **Negative control:**
  - **Single fault:** Treat the desktop event as a window event in one consumer.
  - **At-risk precondition:** The integrated consumer receives a valid desktop event with no window.
    The other consumer retains its original behavior.
  - **Expected RED:** The affected consumer fails the windowless event assertion.

### AC-14: Reacquire desktop facts for a replacement primary (P6)
- **Given:** A selected primary applied desktop facts, then retired. Core retains the Host-session epoch and display-ID history.
- **When:** A replacement primary sends Subscribe before its fresh acquisition completes, and again after it completes. Repeat with a failed acquisition and with facts equal to the retired snapshot.
- **Then:** Subscribe stays pending until the fresh sample, then replays desktop, windows, Subscribed in one batch.
  A failed acquisition gives correlated `KELD-CORE-049` with zero replay. Equal facts still advance the epoch.
- **Negative control:**
  - **Single fault:** Complete the replacement Subscribe from the retired role's cached snapshot.
  - **At-risk precondition:** The retired role's facts are still cached when the replacement subscribes.
  - **Expected RED:** The replay-before-acquisition, zero-replay or epoch-advance assertion fails.

## 4. Design

### Ownership, trust and reuse

FACT (architecture 01, S1 at the pin): the Host/UI owner obtains native facts. Core owns the admitted primary role, latest desktop epoch/snapshot, window registry and one ordered writer. Bun owns the existing S1 WindowSource view. Native IDs are references to observations, not identities for authorization. A test Host may exercise the real client but cannot prove Core's role admission.

| Option | Decision and unmet requirement |
| --- | --- |
| Reuse S1 WindowSource, codec, LifecycleLink and WorkerLink | Selected. These already define snapshot validation, local reads, ordering and retirement. Exact original bytes are required by the fixture. |
| Copy S1 into a new W4 mirror or add screen/theme getter calls | Rejected. This would introduce another state owner or change the synchronous local-read contract. |
| Import the complete Mac composition | Rejected. It would overwrite unrelated Host, Ready, renderer and lifecycle work owned by other agents. |
| Use HMONITOR, GDI name, array index or a constant singleton ID | Rejected. None proves identity across a reordered/recovered observation. |
| Truncate/hash the native identity to u32 without history | Rejected. It cannot refuse collisions with disconnected identities. A keyed hash with historical full keys has more machinery than the bounded map. |
| Use default DPI 1, zero rectangles, registry text-scale absence or default light mode on API failure | Rejected. These would manufacture facts from unavailable observations. |
| Independent per-monitor division for arbitrary mixed-DPI layouts | Deferred. Chromium's logical arrangement must be qualified before claiming multi-display parity. |

INFERRED (proposal scope: §1 non-goals and §5 boundaries): this proposal adds no production compatibility fallback and leaves existing default-deny behavior for unselected Windows unchanged. The fixture has no performance claim and stays outside the shipping process.

### Native acquisition and units

FACT (isolated fixture and [recorded evidence](https://github.com/gyldlab/keld/blob/a1ec4b68fd0ee13bcdb44895986a034a82f7bc72/tools/windows_desktop_facts/EVIDENCE.md#L9-L35); §5 boundaries): the isolated Rust executable is a standalone workspace under
`tools/windows_desktop_facts/native`. It uses the repository's existing dependency
versions without changing root manifests or lockfiles. It calls Windows APIs through
documented unsafe boundaries, checks their results and bounds topology races. The raw
record identifies the process, OS build, requested/effective DPI context, API inputs,
source identity and cleanup.

1. Select and verify the exact per-monitor-v2 DPI awareness context. No per-monitor-v1 fallback is accepted. Awareness is process-local; no global display preference changes.
2. Enumerate monitor rectangles and work areas. Match complete active DisplayConfig source/target paths, retaining clone targets and both signed/unsigned adapter LUID words. A LUID is Windows' locally unique adapter identifier; it is not a permanent hardware serial.
3. Read physical display-mode dimensions independently with EnumDisplaySettingsW and the primary work area through SystemParametersInfoW. These cross-check unit assumptions and the monitor query.
4. Read effective monitor DPI (dots per inch) and preserve its source. Device scale is DPI / 96.
5. Read actual WinRT UISettings.TextScaleFactor in Windows PowerShell 5.1. Registry absence is not substituted for this native value.
6. Read application and system theme registry results, high-contrast state and system colors. A registry failure remains unavailable. The qualified effective-dark projection uses application appearance only when forced colors are absent.

INFERRED (test-only projection design: [historical single-primary evidence](https://github.com/gyldlab/keld/blob/a1ec4b68fd0ee13bcdb44895986a034a82f7bc72/tools/windows_desktop_facts/EVIDENCE.md#L70-L89) and [GH481 approved envelope](https://github.com/gyldlab/keld/issues/481#issuecomment-6800617450)): the proposed adapter envelope admits one primary logical display whose physical origin is (0,0).
The proposed test-only projection refuses mixed-display layouts and forced colors while retaining their raw evidence.
For qualified input, effective scale is device scale × native text scale. A DIP is a
device-independent pixel. Logical rectangle edges are floor(left / scale), floor(top /
scale), ceil(right / scale), ceil(bottom / scale); width/height are differences of
those enclosing edges. The conversion is tested against the actual oracle and
negative/fractional deterministic cases.

INFERRED ([recorded fixture containment follow-up](https://github.com/gyldlab/keld/blob/a1ec4b68fd0ee13bcdb44895986a034a82f7bc72/tools/windows_desktop_facts/EVIDENCE.md#L191-L195) and §1 approved envelope): the single-primary rule requires the physical work area to remain within its monitor before identity allocation. It sits inside the approved one-monitor envelope in §1. It is not asserted as a universal Windows guarantee.

INFERRED (proposal-specific handling under the [GH481 approved Windows envelope](https://github.com/gyldlab/keld/issues/481#issuecomment-6800617450) and §1 non-goals): native failure, malformed identity, missing/contradicted appearance, nonphysical coordinates, invalid scale, impossible rectangle or unsupported projection must produce unavailable. No synthetic desktop fallback is proposed.

### Proposed Host-session display IDs

FACT ([GH481 proposal](https://github.com/gyldlab/keld/issues/481#issuecomment-6686490913)): the map key is the explicit lexicographically sorted set of serialized target tuples:

`[adapterLuid.highPart, adapterLuid.lowPart, targetId, completeTargetDevicePath.toLowerCase()]`

FACT: each high word is a signed 32-bit integer; low word and target ID are unsigned 32-bit integers. There are 1–32 unique target tuples per logical identity. The full path is retained, not truncated to fit the u32 output. Missing, duplicated or overlong native paths are refused.

FACT ([GH481 proposal](https://github.com/gyldlab/keld/issues/481#issuecomment-6686490913)): the bounded map retains at most 32 distinct identities for one Host session. After all
input/rectangle validation succeeds, a new complete identity gets the next nonzero u32.
Existing keys keep their IDs across removal, enumeration reorder and Bun-role recovery.
No eviction or reuse is permitted. The 33rd distinct identity yields unavailable
without changing the map; a later known identity can still resolve. A Host restart may
start a new map. The map stores only native-key/opaque-ID associations; Core and
WindowSource remain the only desktop snapshot owners.

FACT ([GH481 proposal](https://github.com/gyldlab/keld/issues/481#issuecomment-6686490913)), except the timeout column, which is INFERRED: no rule ties the map to the caller deadline.

| State \ Event | Seen in a qualified sample | Removal: absent from a qualified sample | Primary retirement or recovery | Caller timeout | Capacity: 33rd distinct identity | Host crash or restart |
| --- | --- | --- | --- | --- | --- | --- |
| Unknown | Gets the next nonzero u32; becomes Active | Stays Unknown | Stays Unknown | Map unchanged | Sample is unavailable; map unchanged; stays Unknown | Map ends: Retired |
| Active | Keeps its ID | Becomes Removed; ID kept | ID kept; the replacement must reacquire facts | Map unchanged; Subscribe fails at the deadline | Not applicable: a known identity still resolves | Map ends: Retired |
| Removed | Becomes Active with the same ID | Stays Removed | ID kept | Map unchanged | Not applicable: a known identity still resolves | Map ends: Retired |
| Retired | A new Host session may start a new map; old IDs do not carry over | — | — | — | — | — |

INFERRED: on a single-display machine, live ID 1 is an expected allocation result, not sufficient evidence by itself. Distinct-target and history controls must detect a constant-ID implementation. Case normalization, clone-group meaning and the 32-lifetime bound are explicit review decisions.

### Existing types, channel and ordering

Reuse the existing S1 data:

```rust
DesktopSnapshot { epoch: u64, snapshot: Option<DesktopFacts> }
```

FACT (S1 at the pin): the existing nonzero u64 epoch is checked and cannot wrap.
Snapshot absence invalidates the desktop. Retain tag 7, at most 32 active displays, unique nonzero u32 display IDs, exactly one primary, representable positive rectangles, finite positive scales and a complete event no larger than 32 KiB. Equal epoch/equal facts is idempotent; regression or equal-epoch contradiction is a protocol failure.

FACT ([GH446 deadline](https://github.com/gyldlab/keld/issues/446#issuecomment-6962777320), S1): no channel, frame version, manifest capability, OS grant, public callback or permission
rule is added. Production uses the same authenticated current-primary window
subscription and writer. The caller deadline is the approved absolute 30 seconds:
10 seconds to UI-loop entry, the unchanged 15-second native Init watchdog and 5 seconds
for replay settlement. Pending is not subscribed. Role retirement removes pending
state and must make late capture inert in Core. Correlation counters restart per
WorkerLink; correlation matching alone cannot distinguish an old completion sent to a
successor link. The fixture does not claim that Core fence.

FACT ([GH446 Ready approval](https://github.com/gyldlab/keld/issues/446#issuecomment-6371650353)): the first selected replay is one existing-writer batch: desktop snapshot, all surviving windows, then the correlated Subscribed acknowledgement. Facade Ready remains the already-approved conjunction of raw Ready, replay application and accepted Subscribe.

### Replacement primary acquisition

FACT: the [approved GH481 proposal](https://github.com/gyldlab/keld/issues/481#issuecomment-6686490913) (§5) chooses replacement resampling, separate from the ongoing scale and theme refresh:

- Retiring the current primary removes its pending and subscribed eligibility and clears the eligible cached desktop facts. The Host-session epoch and display-ID history stay.
- A replacement primary needs a fresh native acquisition after Init. Its first Subscribe cannot complete from the retired role's cached snapshot.
- A qualified replacement sample enables the same ordered desktop, windows, Subscribed replay.
- A failed or unsupported replacement acquisition gives the existing unavailable result: its Subscribe receives correlated `KELD-CORE-049` with no replay and no survivor adoption.
- The first accepted replacement observation advances the retained epoch, even when its facts equal the retired snapshot. The epoch never resets or wraps.

FACT: #1531 implements this under the same 30-second caller deadline.

### Runtime seam and post-Init gap

FACT (patch in history at `09d49aa76`): the earlier W4 patch proposed only a Host-supplied `Option<Box<dyn FnOnce() -> Option<crate::AppDesktopFacts>>>` at
the existing W2 native entry. Outer None means unselected. A selected capture returning
None means native unavailable. The capture runs once on genuine first Init. After
capture completes, it records the timestamp before sending DesktopObserved and then
HostInitialized with that recorded time. Time before capture would backdate slow work;
time after the first enqueue could make timely work late. No app-supplied environment
toggle selects it.

FACT: that patch and its helper proof no longer apply to main and were removed; they stay in history at commit `09d49aa76`.
#1531 owns the production seam and keeps this order: capture completes, the timestamp is recorded, the desktop event is enqueued before the Init event. Prerequisite definitions and callers are listed in [integration-notes.md](../../tools/windows_desktop_facts/integration-notes.md).

FACT (S1 at the pin, GH481 approval): the exact S1 router accepts updates, but its coordinator rejects DesktopObserved after
Init or a previous desktop observation. Its native producer emits only at Init.
The approved envelope settles this: later updates for the current reader come only from
the two reviewed scale and theme events, with current-reader fencing. Replacement
acquisition is the separate rule above. #1531 must separate them from the unique
pre-Init sample. Later updates must not rearm the watchdog, reset epochs or republish
Ready. This fixture does not install a notification observer or claim delivery of
global changes.

### Migration unit and platforms

INFERRED (proposed migration unit: §2 shared references and [recorded remaining dependency](https://github.com/gyldlab/keld/blob/a1ec4b68fd0ee13bcdb44895986a034a82f7bc72/tools/windows_desktop_facts/EVIDENCE.md#L173-L181)): the portable dependency comprises the existing desktop types/reexports, wire codec and
error code, router/pending state, ordered transport application, WindowSource and both
window-only consumer guards. Selection must be captured once by the Host and carried by
the canonical preload; native capture, Core requirement and facade selection must
agree. W4 does not fabricate Mac launch facts or widen selectors by OS string.

INFERRED (integration plan: §5 boundaries, §6 tasks and [#1531](https://github.com/gyldlab/keld/pull/1531)): the shared owner retains the permanent compatibility facade and removes any temporary composition patch after a reviewed integrated commit. Native probe/fixture stays test-only.

UNKNOWN (platform qualification: §5 boundaries and §7 evidence): Mac and Linux production behavior is not exercised by this PR; no production change for those platforms is proposed.

## 5. Boundaries

Implement the authorized executable proposal only in:

- `docs/specs/gh1186-windows-desktop-facts.md`.
- `docs/engineering/keld-error-codes.md` and `llms-full.txt`: no longer changed by this PR. Main now carries the approved `KELD-CORE-049` entry that the [catalog-key claim](https://github.com/gyldlab/keld/issues/1186#issuecomment-6646655855) and [generated-corpus claim](https://github.com/gyldlab/keld/issues/1186#issuecomment-6646939854) once covered.
- `tools/windows_desktop_facts/`: standalone native probe, native-to-existing-schema adapter, real-client test Host/roles, immutable shared-input manifest/export helper, the measured-results report (`EVIDENCE.md`), and the integration notes. Raw run receipts are not committed; they stay in history at commit `99642ad3f`.
- Owned session evidence under the common Git closeout directory.

Do not edit the lead's worktree or product `crates/keld-wv/src/webview2/mod.rs`, `crates/keld-core/src/app_session.rs`, Host lifecycle/main/release paths, root Cargo manifests/lockfile, shared mirror/transport, generated public contracts or BrowserWindow implementation. No product file imports the fixture. Read-only exact-source inspection and patch applicability checks are allowed.

## 6. Tasks

### T-1: Deliver the feasibility draft
- **Blocked by:** none
- Deliver the isolated native probe, shared-client tests, and failure-first controls for AC-1 through AC-8.
- Record independent native review and measured evidence. Keep the proposal draft and open.

### T-2: Publish the portable shared dependency
- **Blocked by:** T-1
- The envelope and deadline decisions in §1 settle Q-1 through Q-4 for the approved scope.
- Publish the minimal portable S1 dependency. Record the GH-481 and GH-446 approvals and the immutable source (Q-5).

### T-3: Compose and qualify the first-Init seam
- **Blocked by:** T-2
- The #1531 owner composes the reviewed first-Init seam and the Windows router, coordinator, and consumer gates (Q-6).
- Prove AC-9, AC-10, AC-12, AC-13, and AC-14 on the current approved baseline. Preserve the W2 release semantics.

### T-4: Qualify later native observations
- **Blocked by:** T-3
- The #1531 owner implements and qualifies refresh from the two reviewed scale and theme events.
- Prove AC-11 using actual observations without changing global settings.
- Qualify mixed-DPI layout and forced-colors behavior before widening the supported cases.

T-2 through T-4 are dependencies. The W4 agent cannot use this draft to implement unapproved shared semantics.

## 7. Test plan & evidence

| Criteria | Executable / method | Required control |
| --- | --- | --- |
| AC-1, AC-3 (F1/F3) | Standalone Rust probe `--mode pmv2`, `--mode unaware`, `--control invalid-monitor`, `--control failed-dpi`, `--control high-contrast-size`. | Actual invalid Windows API inputs must exit nonzero and omit sample. Wrong process units must be distinguishable. |
| AC-2 (F2) | `text_scale.ps1`, `native_adapter.ts`, a fresh independently pinned Electron oracle run. | Physical-as-logical geometry is rejected at non-unit scale; query failures never become defaults. |
| AC-4, AC-6 (F4/F6) | `native_adapter.test.ts` and original S1 `window-desktop-source.test.ts`. | Distinct identity, changed history, 33rd lifetime identity, invalid units/theme, stale/equal contradictory epoch and retired-source mutation. |
| AC-5, AC-7, AC-8 (F5/F7/F8) | `subscribe_contract.test.ts` with real S1 LifecycleLink/WorkerLink on Windows pipes. Native case gated by `W4_RUN_NATIVE=1`. | Early acceptance, missing replay, unavailable, retired-source refusal, latest-role replay, deadline, semantic source mutations. |
| AC-9 through AC-13 (P1–P5) | Exact owner-integrated Core/native/facade tests. | Authenticated early Subscribe, unselected Windows, duplicate pre-Init observations, post-expiry capture, same-correlation duplicate, windowless consumers and generation fences. Not replaced by the scripted Host. |

All synthetic records are labelled. Native receipts retain current observations; historical machine dimensions are never expected constants. Native runs are serialized through the GH1188 queue, with bounded owned processes, a private oracle profile, before/after census and cleanup release. Code and non-GUI tests may run in parallel. The fixture never kills another agent's process.

The original shared files are hash-verified before testing. Semantic mutants use isolated owned copies and must fail assertions/protocol expectations, not fail to compile or select a missing test. Original shared hashes are checked afterward. A source/readback failure is not counted as a contract falsifier.

Record exact source HEAD, tool versions, command, exit status, test count, logs, fixture/oracle hashes and cleanup. Production-wide format/Clippy/test gates are reported separately from the isolated probe. Unrun or failed gates remain visible.

### E-1: Historical W2 source-blob comparison
- **Run:** Compare the WebView2 implementation blob at the tested W2 input and the later W2 head.
- **n:** 1 implementation blob.
- **Environment:** W2 source comparison on 2026-11-05 11:36:57Z. W2 head `f7b5848556154aa1c356a214270e342369267c0e` matched the tested input
  `fe9a4ab8d69823c8ead58281ab1715a811a75835` at blob `ec493b0bc16250a19dd4cc0d8615d7870a364748`.
- **Limits:** The draft v3 helper results (removed proof, in history at `09d49aa76`) carry only for that unchanged source. No complete integration or compilation is established.
  The scope and the 30-second deadline are now approved; portable composition and production gates belong to #1531.

## 8. Review gates triggered

- **Unsafe:** direct Windows FFI in the standalone probe needs an independent API, lifetime and cleanup review. Product import of this code would require a new review of its UI-thread/observer lifetime.
- **Public API:** GH481 approved the Windows envelope in §1. Cases outside it need a new GH481 review. This PR exports no production API.
- **Permission model:** no change. Existing authenticated role/default-deny behavior is retained; the fixture cannot approve Windows activation.
- **Dependency addition:** standalone fixture manifest/lock only, reusing existing pinned versions; independent review must confirm no root dependency or shipping closure change.
- **Wire protocol:** no new schema invented; use exact S1 tag 7/049. Porting that unlanded dependency into Windows requires the shared owner gate and exact codec/conformance tests.

Independent fixture review cannot substitute for the named shared owners' approval of P1–P5.

## 9. Perf impact

None on production: this PR is unimported feasibility code and documentation. Local reads are checked by counting Host CALL frames, not by claiming an unmeasured speedup. Native probe duration is evidence about the test run only. Production sampling cadence/notification coalescing needs measurement in the integrated owner work; no refresh budget is approved here.

## 10. Open questions, blockers & unknowns

### Q-1: Display identity rules (resolved for the envelope)
The GH481 envelope approval keeps the bounded Host-session identity map for one monitor and one target.
Clone grouping and multi-target identity stay open until broader topology scope is reviewed.

### Q-2: Display projection (resolved for the envelope)
The envelope fixes text scale 1.0, high contrast off and light appearance.
Define mixed-DPI layout and forced-colors conversion before widening support.

### Q-3: Windows selector (owned by #1531)
#1531 carries one immutable Host-owned selection for native capture, pending Subscribe, and facade Ready.
Its canonical carrier must not use app-controlled environment selection.

### Q-4: Post-Init refresh (resolved for the envelope)
Refresh uses the two reviewed scale and theme events with current-reader fencing.
Ready, the watchdog, epochs, the 30-second caller deadline and role retirement stay unchanged.

### Q-5: Publish the portable S1 source
The shared owner publishes the portable S1 subset and both window-only consumer fixes at one immutable public review head.
The Mac-local object is a test dependency, not a consumable merged baseline.

### Q-6: Qualify the integration
The #1531 owner composes the first-Init seam on the current release baseline.
Run the actual Core and native tests for AC-9, AC-10, AC-12, and AC-13 in T-3.
Qualify post-Init refresh for AC-11 in T-4 after T-3.
