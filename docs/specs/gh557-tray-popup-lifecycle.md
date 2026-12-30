# Spec: Generation-bound Tray and ordered popup menu lifecycle

- Status: draft
- Tracker: GH-557
- Owner: @0monish (approval pending)
- Updated: 2026-11-06
- Pin: 0eb3ce203187f35c5276a4237189c906a5220d5a

Related tracking: #517.
Publication: grouped future implementation pack; docs only, do not merge.

## 1. Goal & non-goals

Define the future macOS Tray and popup-menu slice through the existing native menu, window, guard and role owners. Native
handles have generation-bound custody; an admitted popup preserves menu-will-show, menu-will-close, item click and final
callback order.

Non-goals: Implementation stays parked until its Zettlr tranche and predecessor approvals. No application-controlled GUID/AppUserModelID,
arbitrary native selectors, global-shortcut expansion, new menu policy, general Windows/Linux parity or unsupported Tray method
family. This user-authorized document does not change the parked milestone.

## 2. Spec refs

- [Owning parked issue](https://github.com/gyldlab/keld/issues/557)
- [Architecture 03 tray literal](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/03-security.md)
- [Architecture 05 native ownership](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/05-webview-and-native.md)
- [Existing application-menu owner (#1166)](https://github.com/gyldlab/keld/blob/65a327ccfea03c6a312f5639d3515106c77333d1/docs/specs/gh480-guarded-macos-application-menu/index.md)
- [Existing click/state proposal (#1430)](https://github.com/gyldlab/keld/blob/fc861964c73389568d0cf1e5927364d457eb20d8/docs/specs/gh556-non-role-menu-click.md)
- [Pinned Menu contract](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/menu.md)
- [Pinned Tray contract](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/tray.md)
- [Native popup owner](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/api/electron_api_menu_mac.mm)
- [Native close/click/callback ordering](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/ui/cocoa/electron_menu_controller.mm)
- [Actual Zettlr Tray caller](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/tray/index.ts)
- [Badge contract](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/structures/menu-item-badge.md)
- [Badge platform availability](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/menu-item.md)
- [Actual Zettlr popup caller](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/menu/index.ts)

Verified source and limits: Electron's pinned macOS controller emits MenuWillClose before posting a deferred popup-close callback, with itemSelected running
before that deferred callback deletes the controller. Zettlr creates a Tray with a template-image path AND its app config UUID,
then sets tooltip/context menu and click activation. GH557 explicitly excludes app-selected GUIDs; that real caller conflict
blocks an unmodified Zettlr Tray compatibility claim until a recorded disposition. No native proof was run here. The same pinned
Zettlr menu provider also passes frame to popup for Writing Tools; an unsupported frame cannot be silently removed while
claiming the original popup caller passed.

Current main (`bb54f367001bf5d21de6a58f360cfa0b4afc6dd1`) already has [Menu construction and application-menu installation](https://github.com/gyldlab/keld/blob/bb54f367001bf5d21de6a58f360cfa0b4afc6dd1/packages/@keld/electron/src/menu.ts#L398-L420).
These are reusable GH480 foundations; Tray and popup/closePopup remain absent on the facade. No GH557 callback or native qualification follows from those foundations.

All proposed API, schema, ownership and permission changes below are future contracts.
This documentation PR changes no runtime boundary and approves none of those changes.

## 3. Acceptance criteria

### AC-1: Admit exactly one native Tray incarnation

- **Given:** A current authenticated role with tray authority and an admitted resource image.
- **When:** The supported Tray constructor completes.
- **Then:** One native icon and one Host-owned incarnation exist; no raw native pointer or app-selected
  authority crosses the link.
- **Negative control:**
  - **Single fault:** Construct native UI before checking the tray grant.
  - **At-risk precondition:** Run a denied Tray constructor with the native icon and handle census in place.
  - **Expected RED:** The denied-call icon/handle census fails.

### AC-2: Observe native Tray changes and genuine clicks

- **Given:** The qualified Tray subset.
- **When:** Tooltip/image/context-menu values change.
- **Then:** The same native incarnation reflects them; a genuine click reaches the captured live callback once
  with the reference-qualified event fields.
- **Negative control:**
  - **Single fault:** Update only facade state, or synthesize a JavaScript click in a separate trial.
  - **At-risk precondition:** Run the native tooltip, image or context-menu update, or the genuine-click
    witness, for the respective trial.
  - **Expected RED:** The independent native appearance or action witness fails.

### AC-3: Retire a Tray without reaching its successor

- **Given:** A live Tray.
- **When:** `destroy` or role retirement occurs.
- **Then:** Native teardown and callback quiescence complete exactly once; stale/recycled IDs cannot reach a
  successor. Dropping a JS reference alone is not the declared lifetime owner.
- **Negative control:**
  - **Single fault:** Keep the native icon after retiring only the Bun wrapper, or accept the old incarnation
    after ID reuse in a separate trial.
  - **At-risk precondition:** Observe native teardown in the wrapper-retirement trial. Exercise the recycled
    identity in the stale-incarnation trial.
  - **Expected RED:** The native census or callback assertion fails independently.

### AC-4: Preserve the selected popup callback order

- **Given:** An admitted macOS popup with one selectable normal item. Its captured transaction stays live through delivery.
- **When:** It is shown and selected.
- **Then:** The trace is menu-will-show, menu-will-close, that item's click, then the final popup callback, once
  each.
- **Negative control:**
  - **Single fault:** Emit the click before menu-will-close, or run the final callback before the click in a
    separate trial.
  - **At-risk precondition:** Show the admitted popup and select its normal item.
  - **Expected RED:** The literal ordered transcript fails.

### AC-5: Complete each unselected popup close without a click

- **Given:** The same popup with no selection. Its captured transaction stays live through delivery.
- **When:** In separate trials, the user cancels or closePopup targets the original window.
- **Then:** `will-close` and the final callback occur once with zero item click; closing again creates no
  synthetic selection.
- **Negative control:**
  - **Single fault:** Reuse the last selected item on Cancel, or settle the popup callback twice in a separate
    trial.
  - **At-risk precondition:** Cancel an admitted popup without selecting an item, with a previous selected item
    available for the Cancel trial. Check settlement separately.
  - **Expected RED:** The counters and order checks fail independently.

### AC-6: Retain the original window and menu

- **Given:** A popup bound to window A and menu incarnation M.
- **When:** Focus shifts to B or M is replaced before deferred delivery.
- **Then:** The existing admitted lifetime rules prevent retargeting to B or successor menu callbacks.
- **Negative control:**
  - **Single fault:** Resolve the current focused window or the current menu by public item ID at delivery, one
    fault per trial.
  - **At-risk precondition:** Focus moves to B or menu M is replaced before deferred delivery. The B or
    successor menu callback is distinguishable.
  - **Expected RED:** The callback observation identifies the wrong owner.

### AC-7: Retire a popup without losing effects

- **Given:** Callback reentrancy, role loss, native presentation failure or event pressure.
- **When:** The popup transaction retires. For the role-loss case, observe menu-will-close first. In separate trials, cross
  the retirement fence before the selected click starts and before the unselected close's final callback starts.
- **Then:** Existing bounded delivery/cancel rules release native custody, preserve already executed effects and
  allow a healthy later popup. The unstarted work is dropped with a terminal disposition. It does not run on the
  retired transaction or on a successor.
- **Negative control:**
  - **Single fault:** Hold a registry lock across user code, replay a possibly executed click, release the
    reservation before native teardown, or start a pending callback after its retirement fence. Inject one fault per trial.
  - **At-risk precondition:** Run the reentrant callback, the possibly executed click, the not-yet-quiescent
    native teardown, or a pre-start retirement trial for the respective fault.
  - **Expected RED:** The independent reentrancy, effect, resource or retirement-cutoff assertion fails.

### AC-8: Refuse unsupported inputs before native effects

- **Given:** Invalid coordinates, unsupported frame/option, malformed badge or an unapproved GUID.
- **When:** Construction/popup occurs.
- **Then:** Typed refusal precedes native effect; no value is silently dropped to manufacture compatibility.
- **Negative control:**
  - **Single fault:** Ignore the supplied GUID or unsupported option and return success, one fault per trial.
  - **At-risk precondition:** Submit the unapproved GUID or unsupported option from the relevant construction or
    popup case.
  - **Expected RED:** The argument-to-effect or typed-diagnostic assertion fails.

### AC-9: Keep original unsupported Zettlr callers visible

- **Given:** The original pinned Zettlr Tray call containing its UUID and popup call containing frame.
- **When:** Coverage is reported under the current unsupported contracts.
- **Then:** Both cells remain blocked/unsupported with their exact caller conflicts; edited UUID-free/frame-free
  clones cannot count as original-app acceptance.
- **Negative control:**
  - **Single fault:** Delete the conflicting argument only in the harness and mark the unmodified caller as
    passing.
  - **At-risk precondition:** The pinned original Tray or popup caller still supplies the conflicting argument.
  - **Expected RED:** The source-equality and coverage checks fail.

### AC-10: Observe the native macOS badge without altering authority

- **Given:** The approved macOS badge subset and supported OS version.
- **When:** A MenuItem badge changes while its popup uses the existing menu projection.
- **Then:** The native badge matches the admitted value without changing item callback authority.
- **Negative control:**
  - **Single fault:** Retain the badge only on the Bun object, or use badge text as an identity in a separate
    trial.
  - **At-risk precondition:** Change an admitted badge on a supported macOS version while observing native
    display and item callback identity.
  - **Expected RED:** The native-display or callback-identity assertion fails independently.

## 4. Design

### 4.1 Shared owners and incarnation

The Host native owner holds Tray handles on the UI thread; the existing role registry supplies generation. Reuse GH480 menu
projection and GH556 item/state/callback bindings. One private tray incarnation plus current role identity addresses requests;
app IDs, labels and OS handle numbers are data, not authority. Extend one canonical generated family after owner allocation; no
new event connection, callback bus, focus registry or second menu policy.

### 4.2 Tray subset and image admission

First proposed subset: constructor with an admitted image and no app-selected GUID, destroy/isDestroyed, setImage, setToolTip,
setContextMenu, genuine click, and existing popup-menu integration. An image filename does not grant filesystem access. Resolve
packaged template images through the existing resource/FS admission owner or accept a separately validated bounded image value;
retain macOS template semantics. Other Tray events/methods are explicitly unqualified until their actual demand and platform
oracle are specified.

### 4.3 Lifetime and authority

Retain native Tray custody until explicit destroy, role retirement or Host termination, a declared divergence from a
garbage-collection-driven reference lifetime. JS object collection is not authorization to resurrect or transfer a native
handle. The tray grant admits Tray effects only; attached menu and selected callback effects still need their existing
authority. Quiesce native callback sources before releasing/reusing an identity. A caller exception is not native teardown.

### 4.4 Popup transaction

Capture eligible parent WindowRef, menu installation/incarnation, callback, item command binding and coordinate inputs at
admission. Use GH480/GH556 validation/state-before-click rules and GH531 window identity. If the macOS transaction stays
live, native close first commits will-close, then the selected GH556 click, then final popup completion. Post completion so
it cannot delete native controller state before selection processing. Cancel has no selected click. Hold no internal lock
while invoking user code.

### 4.5 Deferred ordering and replacement

Bound retained popup callbacks, native controller references and deferred activations under the existing role-wide menu budget.
Preserve the original item/window through allowed delivery; after its retirement fence, drop unstarted stale work with a
terminal disposition, never redirect it to the successor. Already-running callback effects cannot be recalled or replayed.
Extend the same physical cancellation/retirement owner for lost role/window and native failures; merely returning from
closePopup does not prove native quiescence.

### 4.6 Options and badge scope

Freeze x/y paired-coordinate, positioningItem, absent/focused-window, no-window, callback and reentrancy behavior with the
reference oracle. No frame pointer, arbitrary WebFrameMain or Writing Tools capability is synthesized. Pinned badges are macOS
14+: types alerts/updates/new-items require count without content; type none (default) requires content without count. Setting
badge undefined removes it; Dock menus do not display it. Extend GH480's single validation/projection, with approved
numeric/text bounds and native observations, rather than a facade-only property. Unsupported versions/options receive a
documented refusal/divergence. Windows/Linux popup order and sourceType remain separate.

### 4.7 Original-app conflict and migration

Zettlr's app-controlled UUID conflicts with the owning issue's never-app-chosen GUID rule. Its popup also supplies frame to
access native Writing Tools. Preserve these exact caller inputs as acceptance blockers until the product/security and
webContents owners select a documented caller migration or explicit approved identity/frame contract amendment. A UUID-free or
frame-free test clone cannot establish original-app parity. Migrate facade handles, menu operations, generated schema and
conformance cells together, preserving GH556 click semantics and GH451 app.quit for the normal Quit callback.

### 4.8 Limits and cleanup

Approve active/retiring Tray counts, menu tree bytes, image decoded/encoded storage, popup records and sequence exhaustion
before activation. Inherit shared transport pressure policy; no unbounded close-callback queue. Include native resources in the
census until actual callbacks are quiescent. A healthy follow-up is required after canceled/failed/retired operations. No
existing timeout, global native state or other owner's cleanup policy changes here.

## 5. Boundaries

Future implementation stays with existing native/menu/Core/API/Electron and generated-contract owners. No runtime code or shared
contracts are changed by this publication. GH480/GH556 menu, GH531 window identity and GH451 quit decisions remain separate
dependencies; unapproved drafts are not promoted.

## 6. Tasks

Ordered, each independently reviewable.

### T-1: Freeze the Tray, popup and badge contracts

- **Blocked by:** none
- [ ] Freeze the exact Tray/popup/badge/platform table, source oracles, bounds and GUID caller-conflict disposition; add pending
conformance cells while leaving implementation parked.

### T-2: Implement the guarded Tray subset

- **Blocked by:** T-1
- [ ] Implement the guarded generation-bound Tray subset and admitted resource-image path under the existing native owner, with
deny/teardown/late-callback controls.

### T-3: Extend shared popup projection and delivery

- **Blocked by:** T-2
- [ ] Extend one shared menu projection/delivery path with popup ordering, close/cancel, replacement, approved badge and bounded
callback retirement; preserve GH556 state-before-click.

### T-4: Qualify real macOS and Zettlr fixtures

- **Blocked by:** T-3
- [ ] After the product schedule and contract gates permit it, run real macOS native controls and the exact approved Zettlr
migration/original fixture; document remaining unsupported members.

## 7. Test plan & evidence

AC-1–AC-3 need actual native icon/handle/action witnesses and independently injected stale identities. AC-4–AC-7 record literal
event order under real Cocoa menu tracking, programmatic close, replacement and role loss; a JavaScript emitter mock is
insufficient. AC-8 validates every accepted option and refusal before effects. AC-9 binds tested caller bytes to the actual source
and prevents an edited fixture from claiming original-app parity. AC-10 requires the supported OS/version badge witness. Do not
alter the user's menu bar or run native UI in this GitHub-only authoring session.

Run the ordinary live AC-4 and AC-5 trials separately from the AC-7 retirement trials. In AC-7, use the existing
retirement fence after observed menu-will-close and before the specified callback starts. Record the terminal drop,
absence of that callback on both the original and successor, and preservation of earlier effects. Observe native
custody release and a healthy follow-up separately. Do not infer native dismissal from callback delivery.

For a popup closed without selection, independently observe that the native popup appears before each close path.
Verify physical dismissal after user cancellation and after `closePopup` in separate trials. The check fails if
no dismissal is observed, even if the callback trace is correct.

Every acceptance criterion has an independently observable outcome and named negative control.
Record source commit, pinned reference, exact platform/runtime and raw receipt for every claimed result.
Documentation validation covers immutable source/readback, ten sections, controls and file limits.
Runtime, native and original-app tests are planned, not executed by this drafting session.
GitHub documentation CI cannot establish platform acceptance. Local `just ci`, hooks and machine
closeout were not run: the user restricted this work to GitHub. Official upstream GitHub sources
were read within that restriction; no Context7 query or external-machine evidence is claimed.

## 8. Review gates triggered

Future public API, permission model and wire protocol; independent native unsafe review for any newly sanctioned UI FFI. Image
decoding dependencies trigger separate review. GH557 remains parked and draft; no implementation or merge authority is supplied.

Status remains draft. Implementation requires the section 10 decisions and approval of the exact contract.
Draft publication does not approve an upstream dependency or change a parked implementation schedule.

## 9. Perf impact

Measure native image copies, active/retiring handles, callback queue bytes and menu-open/close tail independently. No
performance claim, numeric pressure limit or permanent background poll is introduced by this draft.

## 10. Open questions, blockers & unknowns

### Q-1: Approve the exact supported native contract

Approve the bounded subset and exact native option/event/badge behavior; qualify each claimed macOS version.

### Q-2: Resolve the original Zettlr caller conflicts

Resolve the observed Zettlr UUID/no-app-GUID and frame/Writing Tools caller conflicts with existing
product/security/webContents owners.

### Q-3: Approve shared limits and callback quiescence

Approve shared schema/admission/aggregate limits and native callback-quiescence handling without replacing existing owners.

### Q-4: Schedule the parked tranche and bind predecessors

Schedule the parked Zettlr implementation tranche and bind the exact approved predecessor revisions before implementation.

Independent review must refute or fix concrete findings on the published revision. Platform gaps
remain explicit; no unexecuted acceptance test is reported as passed.
