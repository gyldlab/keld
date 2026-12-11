# Spec: Windows Legacy visual zoom for the first XML editor window

- Status: implementing
- Tracker: GH-459
- Owner: Windows W1 integration coordinator and GH-459 WebContents owner
- Updated: 2026-11-18
- Pin: 16a9545ccc417b72b2f0508520c360f9fd5e2ced

Historical source citations below retain their original `1a8325d4` revision.
The implementing source on the current Windows integration branch uses newer owners.

## 1. Goal & non-goals

Proposal: allow the unchanged first editor window to acknowledge `setVisualZoomLevelLimits(1, 1)` only after its visual pinch limit takes effect.
The scope is the GH-1184 selected original entry under explicit Windows Legacy development.
The observable product outcome is one delivery of `args-obj` to the authenticated editor after both load signals.

Exclude general zoom ranges, browser zoom, keyboard shortcuts, OS accessibility settings, popup handling and application edits.
The [owner decision](https://github.com/gyldlab/keld/issues/459#issuecomment-6993373285) approves the exact revised Windows design. Other platforms retain their existing contracts.

## 2. Spec refs

- FACT: [GH-1184](https://github.com/gyldlab/keld/issues/1184#issuecomment-6801094337) owns the selected source, native identity and page privileges. See `docs/specs/gh1184-windows-xml-legacy-bridge.md:117@1a8325d4262ea5cab5799aa2ecdb1987b2512e71`.
- FACT: [GH-459](https://github.com/gyldlab/keld/issues/459) and [draft #1434](https://github.com/gyldlab/keld/pull/1434) describe macOS. The Windows native predicate below needs independent review.
- FACT: [architecture 05](../architecture/05-webview-and-native.md) sections 1 and 2 own the webview and renderer bridge. [Architecture 02](../architecture/02-ipc.md) owns authenticated Host transport.
- FACT: the scoped caller migration at `docs/specs/gh1404-existing-migration-reconciliation.md:61@1a8325d4262ea5cab5799aa2ecdb1987b2512e71` edits the first-window listener. This proposal retains the pinned original bytes.

## 3. Acceptance criteria

### AC-1: Apply the unit pinch policy before navigation

- **Given:** a qualified Windows runtime, a fresh controller and the selected original entry.
- **When:** the Host prepares that view before its first eligible navigation.
- **Then:** the Host sets the actual view's Settings5 pinch property to false and reads back false. A getter or setter failure terminates this load.
- **Negative control:**
  - **Single fault:** leave the property enabled in an independent WebView2 gesture harness. Both harness modes navigate normally.
  - **At-risk precondition:** a zoomable control document starts at unit scale. The same device and gesture visibly zoom this document.
  - **Expected RED:** the browser and document measurements leave unit scale under the gesture. Restore the setting and repeat on fresh navigation.

### AC-2: Confirm the selected document's actual scale

- **Given:** AC-1 passed for the same controller. The native navigation owner has a successful identified completion and a current source lease.
- **When:** the browser returns its visual viewport measurement for that completion.
- **Then:** accept only finite scale exactly one for the same live role, window incarnation, document generation and native navigation.
- **Negative control:**
  - **Single fault:** delay the genuine measurement completion across an actual successor commit.
  - **At-risk precondition:** both documents report unit scale. The previous completion still has its original identity.
  - **Expected RED:** any qualified finish for the successor from the previous sample fails the receipt count. An independent fresh sample qualifies the successor.

### AC-3: Scope the facade result

- **Given:** the private facade is delivering the specifically qualified finish. Its dispatched mirror identifies the same current document.
- **When:** the original listener calls the method with exactly two numeric arguments, both one.
- **Then:** return a fulfilled `Promise<void>` for the already applied policy. Unsupported pairs and unavailable qualification throw a typed, actionable error synchronously.
- **Negative control:**
  - **Single fault:** substitute an ordinary old-producer finish for the qualified finish.
  - **At-risk precondition:** window identity, generation, current mirror and listener arguments otherwise match.
  - **Expected RED:** a successful method return fails the old-producer control. A genuine qualified finish still succeeds.

### AC-4: Complete the unchanged first-window join

- **Given:** the pinned desktop and editor run through the normal CLI. The first window uses default application zoom.
- **When:** the renderer sends `app-load-finished` and the Host delivers the qualified finish, in either order.
- **Then:** observe each input once, then one `args-obj` delivery to the same current renderer and one invocation of its original `loadArgs`.
- **Negative control:**
  - **Single fault:** withhold the native measurement for the current load.
  - **At-risk precondition:** the unchanged renderer sent its genuine message. The actual navigation completed.
  - **Expected RED:** the native load cannot report qualified success. The application receives zero `args-obj` deliveries and a bounded load refusal.

## 4. Design

### D-1: Own effect and measurement separately

FACT: Microsoft says users cannot pinch after “the next navigation” and the property “does not change the page scale factor.”
Browser zoom and touch pinch have separate controls. [WebView2 Settings5, consulted 2026-11-18](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings5?view=webview2-1.0.4191.47)

FACT: Electron documents “Sets the maximum and minimum pinch-to-zoom level.” It returns a Promise. [Electron WebContents, consulted 2026-11-18](https://www.electronjs.org/docs/latest/api/web-contents#contentssetvisualzoomlevellimitsminimumlevel-maximumlevel)

Proposal: use the selected `OriginalView` branch at `crates/keld-wv/src/webview2/view_build.rs:395@1a8325d4262ea5cab5799aa2ecdb1987b2512e71` on the creating UI thread.
Apply and read Settings5 before original script installation and navigation. Keep the existing controller, Guard and source owner.
Leave controller `ZoomFactor` and browser zoom controls alone. The adjacent draw.io property assignment has no native zoom contract here.

Proposal: after the checked native completion at `crates/keld-wv/src/webview2/original_callbacks.rs:262@1a8325d4262ea5cab5799aa2ecdb1987b2512e71`, sample the browser's actual visual scale.
Use the pinned `ICoreWebView2::CallDevToolsProtocolMethod` on this view. Qualify one fixed Host-internal query, `Page.getLayoutMetrics` with empty parameters, reading `cssVisualViewport.scale`.
Validate the current navigation and source before issuing and when receiving the result. Browser replies contain no document identity.
Invalidate outstanding work on navigation or process loss, even if a later document returns the same measurement.
Do not publish raw metrics, attach a debugger, enable a debugging server, expose commands to the page, or evaluate JavaScript.
Read only the bounded result. Check lifetime and correlation again after any COM reentry. Never hold a registry borrow across COM.
Malformed, oversized, unavailable or late results follow the existing load's refusal and deadline. Permit at most one outstanding sample per load.

FACT: Chromium defines this field as “Scale relative to the ideal viewport” and lists browser page zoom separately.
The response has no document ID. [Chromium Page protocol, consulted 2026-11-18](https://github.com/ChromeDevTools/devtools-protocol/blob/95a78c6e647ef8d6710009e148bc172927e5f676/pdl/domains/Page.pdl)

UNKNOWN: current-document ordering on the integrated native producer requires AC-2. See B-1 for gesture evidence and remaining input limitations.
A page-provided `visualViewport.scale` is a test observation. A page can change its JavaScript environment.
Neither the DOM value nor the Settings5 getter authorizes a product acknowledgment.

### D-2: Carry one qualified finish through the existing owners

FACT: ordinary `NavigationFinished` carries only window identity and generation at `crates/keld-ipc/src/window.rs:162@1a8325d4262ea5cab5799aa2ecdb1987b2512e71`.
The shared facade checks the current finished snapshot before notifying listeners at `packages/@keld/electron/src/browser-window.ts:1158@1a8325d4262ea5cab5799aa2ecdb1987b2512e71`.
An old producer can emit this same row without performing either native check.

Use the existing window event owner. Append tag 11, `NavigationFinishedUnitPinchV1 { window, document_generation }`. Keep earlier tags and payloads byte-identical.
It serves as the ordinary navigation finish for this selected document. Emit no second event.
Its existing window and generation identify the native proof. The closed variant identifies the additional completed effect.
Older producers emit ordinary finishes, which cannot supply this proof. Older consumers reject the unknown extension.
Core can publish the qualified finish only after both native checks pass for its existing pending load.
The shared API mirror applies the finish before notifying listeners. Other windows and platforms retain ordinary finishes.

During actual qualified-finish dispatch, grant only the matching private WebContents a stack-scoped acknowledgment of that observed effect.
Bind to role, window incarnation and generation. Recheck the dispatched mirror before each acknowledgment.
Restore the previous dispatch state in a finally block. A public event emission cannot create a qualification.
An ordinary finish, deferred callback, replay or other window cannot acquire this acknowledgment.
If a public emitter reenters the same dispatch, its invocation cannot gain any additional native effect.
No role or page can change the controller setting through this method.

The method acknowledges a completed fact at the Host's qualified-finish cut.
It does not assert the receiver remains alive at some later instant during Bun execution.
Later native retirement cannot reverse that historical observation. Processed revocation must still invalidate the mirror.
A per-call blocking round trip would buy a different liveness cut and still could race after its reply.
This bounded caller requires no native mutation, additional request, blocking wait or second queue.

Proposal: the facade accepts exactly the already enforced pair. It checks the qualified dispatch and the dispatched document mirror on every call.
Reject other pairs with the existing typed unsupported-member mechanism and guidance to use the default Windows Legacy zoom.
Map unavailable qualification to a typed refusal. Keep the current diagnostic on transport loss.
Use the existing destroyed-object refusal where applicable. Never coerce a string or invoke caller conversion hooks.
The original caller ignores the Promise. A delayed rejection cannot prevent it from advancing the join.
Gate the selected load before emitting its finish and refuse unsupported calls synchronously.

## 5. Boundaries

Implementation owners: Windows Wv for the controller and measurement, Core for current load identity, KIPC for the generated event, Electron for the method.
The app, renderer channel grants, popup denial and signed installation remain outside this amendment.

## 6. Tasks

### T-1: Qualify both native observations

- **Blocked by:** none
- Run AC-1 and AC-2 on a real touch-capable Windows device. Retain input, WebView2 version, scale traces and timestamps.

### T-2: Connect the selected load and facade

- **Blocked by:** T-1
- Define the versioned finish in the existing wire owner. Run AC-2, AC-3 and AC-4 on the resulting composition.

## 7. Test plan & evidence

### E-1: Source and SDK inspection

- **Run:** inspect the selected entry, pinned desktop source, current native completion and installed WebView2 bindings.
- **n:** one package pin, one editor pin, one Windows source composition.
- **Environment:** Windows, Bun 1.4.4, webview2-com-sys 0.38.2; this document's pin.
- **Limits:** static evidence. No native gesture, runtime scale, owner approval or product receipt exists for this change.

FACT: desktop `2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e` calls the method immediately before `loadFinished()` at [desktop source line 1836](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js#L1836).
Editor `24b76c2cbd55d88e354042e8d329a2e4708972bc` sends its signal at [editor source line 899](https://github.com/jgraph/drawio/blob/24b76c2cbd55d88e354042e8d329a2e4708972bc/src/main/webapp/js/diagramly/ElectronApp.js#L899) and receives arguments at line 893.
Its `index.html:14` declares initial and maximum scale one and disables user scaling. That markup can mask a missing Host setting.

Proposal: for AC-1 first prove gesture efficacy on a zoomable control without that viewport restriction.
Use the real OS touch path, a positive zoom-in control and the same inputs on the protected control.
Then test the unchanged editor separately. Record independent `window.visualViewport.scale` and native browser scale before, during and after input.
Repeat for every supported pinch input class including touchpad where supported. Lack of an effective positive control leaves that class unqualified.
Exercise keyboard/browser zoom independently and show the policy does not disable those controls.
Test AC-2 with a stale same-URL sample, error page, nonunit scale, missing callback, destroyed view and role replacement.
Test AC-3 inside the actual load callback with a genuine extra argument, string, nonunit pair, other window, old producer and retired document.
Test detached calls after dispatch, public event emission, reentry, and a processed generation change. No additional window request may occur.
Test AC-4 with both event orders and a direct receipt from the original renderer. A paint or returned Promise proves neither delivery.

### E-2: Raw Windows touchpad qualification

- **Run:** [native T1 receipt](https://github.com/gyldlab/keld/issues/459#issuecomment-6993371523).
- **n:** three independent controllers and profiles, with pinch enabled, disabled, enabled.
- **Environment:** Windows 11 build 26300.9974, WebView2 157.0.4341.60. OS-injected raw touchpad contacts targeted the owned zoomable fixture.
- **Limits:** the native and DOM maxima were 4, 1 and 4. Browser zoom remained one. Physical touch variants and the original editor remain unqualified.

## 8. Review gates triggered

Unsafe/native COM, public API and wire protocol. Permission model review covers the fixed Host-only browser query and the existing privileged document binding.
No dependency addition proposed. A native implementation requires independently reviewed operations in the owning unsafe allowlist.

## 9. Perf impact

Unmeasured. The proposed sample adds one asynchronous browser query per selected successful navigation.
Use the existing navigation deadline. Record the navigation measurement latency before retaining this path.

## 10. Open questions, blockers & unknowns

### B-1: Controlled native gesture effect on the measured runtime

- **Status:** closed
- **Owner:** Windows native operator and GH-459 integration coordinator.
- **Impact:** E-2 clears the gesture prerequisite for implementing the selected first-window producer on this runtime.
- **Check:** verify all three native and independent DOM traces in E-2 against their confirmed settings and cleanup.

### B-2: Product navigation and original editor acceptance

- **Status:** open
- **Owner:** Windows original-navigation, WebContents and integration owners.
- **Impact:** product qualification depends on real replacement races, authenticated receiver behavior and the unchanged original join.
- **Check:** exercise AC-2 through AC-4 at the integrated head. Runtime admission checks actual native capability and effect. Other runtime versions and physical input classes need independent support evidence.
