# Spec: Windows and Linux popup interception and child ownership
- Status: draft
- Tracker: GH-539
- Owner: @0monish
- Updated: 2027-01-02
- Pin: 46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef

Program reference: GH-517. Exact contract approval is pending.
Publication: documentation only. Merging this draft approves no implementation.

## 1. Goal & non-goals

Define the remaining Windows/Linux popup contract: run required application handlers, deny by default, admit an allowed child
only through the existing Host window/policy owners, and keep native child creation and release observable.

No duplicate navigation/evaluation adapter: GH1126 and GH1185 retain those contracts. No default-allow quirk, inherited
channel grant, raw engine-owned popup, process rewrite or claim that a denied popup proves handler compatibility. GH461
remains the shared popup-policy owner.

## 2. Spec refs

- [Owning issue GH-539](https://github.com/gyldlab/keld/issues/539); current public owner decisions remain authoritative.
- [Shared popup handler and policy owner](https://github.com/gyldlab/keld/issues/461#issuecomment-6026134489).
- Current explicit Windows rejection: `crates/keld-wv/src/webview2/guarded_navigation.rs:141-157`.
- Current Linux engine: `crates/keld-wv/src/webkitgtk/mod.rs`.
- Native boundary rules: `crates/keld-wv/AGENTS.md:18`.
- Linux navigation/evaluation contract (draft): `docs/specs/gh1126-linux-webcontents-navigation-eval.md:231`.
- [Windows navigation/evaluation contract](https://github.com/gyldlab/keld/blob/aa00b50ecafa7454bc950f7f8487cc28a68df186/docs/specs/gh1185-windows-file-origin.md).
- Shared Host window identity: `docs/specs/gh531-window-registry-close-state-machine.md`.
- [Electron setWindowOpenHandler and did-create-window](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/web-contents.md).
- [Electron child option inheritance](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/window-open.md).
- [Electron created-child lifetime implementation](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/lib/browser/guest-window-manager.ts).
- [WebView2 NewWindowRequested arguments](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2newwindowrequestedeventargs),
  retrieved 2027-01-02.
- WebKitGTK [`create`](https://webkitgtk.org/reference/webkit2gtk/stable/signal.WebView.create.html) and
  [`decide-policy`](https://webkitgtk.org/reference/webkit2gtk/stable/signal.WebView.decide-policy.html) signals, retrieved 2027-01-02.

Verified source baseline: Current Windows GuardInstalled construction installs a NewWindowRequested handler that sets
Handled(true) without a NewWindow; Keld's source records this as deny-all. It does not invoke a Bun application handler.
GH1126's first Linux slice explicitly excludes popup creation; GH1185 retains deny-all and excludes opener-adopted windows
from its navigation premise. An engine showing no extra window therefore does not prove the target handler or allowed-child
path.

FACT: Keld's Linux backend installs no popup handler (`crates/keld-wv/src/webkitgtk/mod.rs`).
FACT, documented and not measured: Windows deny does not give the page `null`. Microsoft says: "If set to `TRUE` and no
`NewWindow` is set for `window.open`, the opened `WindowProxy` is for a testing window object and no window loads."

The proposed contract below is future work. It changes no runtime boundary and grants no implementation or predecessor
approval.

## 3. Acceptance criteria

Each binary criterion becomes a test. Apply only one fault per negative trial.

### AC-1: Call the application handler once

- **Given:** Script window.open, target=_blank, a relevant modified click or form target=_blank on an admitted document.
- **When:** The popup request reaches the adapter.
- **Then:** The real app handler is invoked once even if the guard or handler ultimately denies.
- **Negative control:**
  - **Single fault:** Short-circuit before app invocation because the target will be denied.
  - **At-risk precondition:** Use each admitted request type with a denied result and an observable permitted handler effect.
  - **Expected RED:** The handler's independently observed allowed side effect must be missing.

### AC-2: Deny missing or invalid results

- **Given:** No handler or a null/undefined/unrecognized result.
- **When:** Classified.
- **Then:** Deny without an uncaught exception, emit the approved diagnostic and create zero native, registry or facade children.
- **Negative control:**
  - **Single fault:** Silently allow, throw a native/JS exception for undefined, or emit did-create-window despite zero registered child.
  - **At-risk precondition:** Exercise the missing handler and each invalid result separately. Apply one fault per trial.
  - **Expected RED:** The observer detects an allow, an uncaught exception or an event without a child.

### AC-3: Preserve independent guard denial

- **Given:** A handler allows a URL the guard denies.
- **When:** Native disposition is finalized.
- **Then:** Deny and observe no forbidden child/navigation/resource effect.
- **Negative control:**
  - **Single fault:** Use the app allow result alone at the native decision boundary.
  - **At-risk precondition:** Use an app allow and a guard denial for the same URL.
  - **Expected RED:** An independent disposition/effect observer must fail.

### AC-4: Apply the approved about:blank rules

- **Given:** A fully qualified about:blank allow.
- **When:** A child is created.
- **Then:** One Host-owned child uses the shared approved inherited webPreferences behavior, allowed non-web option overrides and zero inherited el: grants.
  The child has Keld's permission, navigation and popup handlers before it loads content.
- **Negative control:**
  - **Single fault:** In separate trials: apply override webPreferences to about:blank, copy the opener's channel grants, or
    omit the child's permission handler.
  - **At-risk precondition:** Use different inherited and override values. Check a denied child channel call and a denied child
    permission request separately.
  - **Expected RED:** The inheritance, grant and permission controls must independently fail.

### AC-5: Roll back incomplete child creation

- **Given:** A native child whose creation/configuration fails before ownership commits.
- **When:** Unwinding.
- **Then:** No orphan native object, Host registry entry or did-create-window event survives.
- **Negative control:**
  - **Single fault:** Publish the child identity/event before native admission succeeds or forget partial cleanup.
  - **At-risk precondition:** Fail one handoff before ownership commits in each trial. Test early publication and omitted cleanup separately.
  - **Expected RED:** A native object, registry entry or creation event survives the failure.

### AC-6: Discard a late decision for a retired opener

- **Given:** A popup decision held while its opener navigates, is destroyed or changes role generation.
- **When:** A late handler reply arrives.
- **Then:** It cannot create a child for the retired document or bind a successor's authority.
- **Negative control:**
  - **Single fault:** Correlate by URL or numeric window id only and accept the old decision after opener retirement.
  - **At-risk precondition:** Retire the original opener while the decision is pending. Test each retirement and correlation case separately.
  - **Expected RED:** The stale decision creates a child or uses successor authority.

### AC-7: Retain resources until release

- **Given:** The approved per-engine decision/pending limit.
- **When:** The limit or deadline is exceeded.
- **Then:** Refuse before new reservations and retain native resources until their completion/release is proven. Each refusal is
  explicit to the engine before release.
- **Negative control:**
  - **Single fault:** In separate trials: drop accounting on caller rejection while a native request is retained, or release the
    request without an explicit refusal.
  - **At-risk precondition:** Keep a native request live past caller rejection. Observe the reservation and window census independently.
  - **Expected RED:** The reservation count falls before release, or the engine default opens a window.

### AC-8: Verify actual popup linkage and ordering

- **Given:** A supported native allow path.
- **When:** The page observes window.open and the actual original application uses the child.
- **Then:** The declared WindowProxy/closed/opener behavior and did-create-window ordering match the approved per-engine contract.
- **Negative control:**
  - **Single fault:** Create an unrelated ordinary window and count it as a linked popup, or use only the Host window count as the full compatibility oracle.
  - **At-risk precondition:** Use a supported allow path and exercise the original caller. Test each fault separately.
  - **Expected RED:** The linkage test detects the unrelated window. A count-only report lacks the required page and child observations.

### AC-9: Qualify each case separately

- **Given:** Each native platform lane.
- **When:** Evidence is published.
- **Then:** Deny, handler side effect, guard denial, real allow, stale-decision and cleanup cases are separately qualified; absent allow feasibility stays unsupported.
- **Negative control:**
  - **Single fault:** Mark all popup cells PASS from the current deny-all engine hook.
  - **At-risk precondition:** Compare the published cases with actual evidence from that engine.
  - **Expected RED:** The claimed allow or handler pass lacks its own evidence.

### AC-10: Retire the default child with its opener

- **Given:** An already-created default-lifetime child and its native-bound opener.
- **When:** The approved opener-retirement event occurs.
- **Then:** The child is actually retired through the reviewed Host destroy/cleanup route and the relationship registration is released. This is separate from a still-pending popup decision.
- **Negative control:**
  - **Single fault:** Disable only the created-child retirement hook while keeping pending-request stale checks intact.
  - **At-risk precondition:** Create the default-lifetime child before retiring its opener. Keep the pending-request checks intact.
  - **Expected RED:** The independent native child/Host-registry census must detect the surviving orphan.

Close the child first and require the opener registration to be removed without affecting another child.

### AC-11: Keep independent child lifetime conditional

- **Given:** outlivesOpener:true.
- **When:** That option is unsupported or not explicitly admitted.
- **Then:** Refuse the option/allow path before child creation rather than silently ignoring it. Once separately approved, the child survives the qualified opener-retirement event and remains independently Host-owned until its own actual retirement.
- **Negative control:**
  - **Single fault:** Treat outlivesOpener as default false, silently accept it without an independent owner, or remove the child from accounting when the opener dies.
  - **At-risk precondition:** Test unsupported and separately approved cases independently. Apply only the relevant fault in each trial.
  - **Expected RED:** Option disposition, survival and eventual cleanup controls must fail independently.

## 4. Design

### 4.1 Policy and mechanism are different owners

GH461 owns always-invoke, return classification, guard-and-app, about:blank inheritance and no-default-allow-quirk rules.
GH460 supplies navigation authorization. GH531 plus GH1125/GH1188 own child identity, creation and close. The Windows/Linux
adapter translates actual engine callbacks into those same contracts without creating another policy parser, permission check
or child registry.

### 4.2 Intercept before any child can escape

Keep the existing Windows permission/popup installation witness before first navigation. Its future extension must preserve
fail-closed behavior on partial handler installation. Linux must qualify the actual current GTK3/Wry create/decision seam and
install it through the existing media/construction owner. Do not assume an absent handler or default return is a complete
intercepted handler path. Malformed/optional native fields must be handled without panics before an app handler is called.

Both engines have a default that allows. WebView2 opens a popup when `Handled` stays `FALSE` and no `NewWindow` is set. Set
`Handled` before a deferral or a fallible step. WebKitGTK applies `use` when a retained policy decision is released without a
choice. Call `ignore` before that release.

### 4.3 Timing feasibility is a blocking contract

The shared policy asks for an app handler before native child admission; that handler runs in Bun, while the native callback
has platform-specific return/deferral requirements. T-1 must qualify a supported bounded deferral or an owner-approved
synchronous arrangement for each engine. No blocking UI wait, undocumented nested event loop, forged early handler result or
speculative unregistered child is allowed. Documented inputs for T-1: a deferred WebView2 request already gives the opener a
`WindowProxy` for an un-navigated window. WebKitGTK `create` must return the view or `NULL` from the signal handler;
`decide-policy` can decide later. Whether `window.open` reaches `decide-policy` first is UNKNOWN. If a correct route cannot be proved, retain deny-all with an explicit unsupported
handler/allow row; do not label that as full compatibility.

### 4.4 Native child creation and linkage

After current-document checks and the final guard-and-app decision, the Host mints one child through the existing window
owner and uses the engine's required related-view/controller configuration. Application URL/features/options remain untrusted
input. A WebView2 `NewWindow` must use the opener's environment and profile and must not have navigated. about:blank uses the
shared approved inheritance rule; it does not clone channel grants. Only after native ownership
commits may did-create-window be emitted. The real page's WindowProxy and opener semantics need an independent per-engine
oracle, not an inference from a new visible window.

### 4.5 Handler effects are not popup authority

A draw.io-style handler can call openExternal then return undefined. Invoke the handler once, classify undefined as denial
with the shared diagnostic, and let the existing shell broker independently guard any side effect. A denied popup does not
roll back a handler side effect. A lost reply is outcome unknown for that handler; never automatically repeat it merely to
decide whether a child should be created.

### 4.6 Bounded decision and teardown

Bind each request to the original native view/document and role generation; page-supplied IDs cannot select the opener. Bound
callback/deferral count, captured details and timer state under one owner. On deadline or opener retirement deny when still
possible, settle the public path once, then release native request/handler registrations only at a proven native
completion/teardown. Do not free physical reservations from Promise rejection alone. An old allow response cannot create into
a replacement document.

### 4.7 Platform truth and migration

Keep Windows deny-all as the fallback until the new shared contract and native route are approved. Treat Linux native
relation/return semantics as unqualified until actual engine evidence. Do not edit GH1185's no-opener proof premise silently:
any allowed child must enter its native document/resource contract through an explicit owner amendment. The per-engine
contract states what `window.open` returns on deny, and records a difference from Electron as a divergence. Migrate the actual
handler, Host creation, facade events and per-engine conformance cells together. No shim-only supported result.

### 4.8 Already-created child and opener lifetime

The pinned Electron docs say children close with the opener by default and outlivesOpener:true opts out. The implementation
is more specific: handleWindowLifecycleEvents registers embedder.once('current-render-view-deleted', closedByEmbedder) when
the option is false; that callback calls guest.destroy(), and a guest destroyed first removes its opener listener. This
governs an existing child, not only the in-flight decision in section4.6.

Before any allow route is admitted, GH461/GH531 and the platform owner must approve the exact Host-bound relationship, native
retirement event and destroy/release mapping. Do not equate every navigation with current-render-view-deleted, infer the
mapping from a URL, or silently replace the source's destroy behavior with a vetoable close. If matching it requires an
exception to shared close-veto behavior, the exception needs that owner's explicit approval; this draft grants no force-close
bypass. Until the mapping is qualified, default-child allow remains unsupported.

outlivesOpener defaults false. True remains explicitly unsupported until separately admitted with a stable independent Host
owner and cleanup route. Its survival never copies opener grants or extends old document authority. Native
references/listeners and relation records have bounded custody and are released only after actual destruction or the approved
independence transfer. Test opener close, native view retirement/replacement and child-first destruction separately;
source-only event semantics are not a per-engine native pass.

## 5. Boundaries

Future changes are confined to shared-policy projection, the existing Windows/Linux native popup hooks and current
Host/facade child creation owners. Native navigation/eval, profile stores, grants, schema allocation and permanent Electron
facades retain their owners. No raw page-native endpoint or broadened grant is introduced.

## 6. Tasks

The tasks are ordered and independently reviewable.

### T-1: Freeze policy and qualify engine timing

- **Blocked by:** none

- [ ] Freeze the shared GH461 policy revision, per-engine callback/deferral feasibility, bounded native lifetime and child linkage and created-child/opener lifetime contract, with actual primary/native receipts and appropriate owner amendments.

### T-2: Deliver handler and denial behavior

- **Blocked by:** T-1

- [ ] Implement truthful no-handler/invalid/deny behavior plus always-invoke through the existing route; prove actual handler side effects separately from zero-child counts.

### T-3: Qualify a Host-owned child and its lifetime

- **Blocked by:** T-2

- [ ] Implement one qualified allow path as a complete Host-owned child vertical slice, including option inheritance, no copied grants, native linkage and partial-creation cleanup. Qualify default opener retirement and explicitly admit or refuse outlivesOpener before enabling any allow route.

### T-4: Verify each claimed platform

- **Blocked by:** T-3

- [ ] Run original caller and hostile native stale/limit/destroy fixtures on each claimed OS, preserving unsupported rows and navigation/evaluation owners' current proof scopes.

## 7. Test plan & evidence

AC-1 observes a harmless real guarded side effect from the original handler while child creation is denied. AC-2 and AC-3 inspect
native decision, native object counts, Host registry and events separately. AC-4 uses literal expected option values and a
real denied child channel call. AC-5 faults every native creation handoff. AC-6 forces old-response delivery after
navigation/destruction. AC-7 counts retained native objects beyond caller retirement. AC-8 observes the actual page WindowProxy
plus a linked child operation. AC-9 separates model and engine results. All native execution is unrun. AC-10 and AC-11
use an already-created child, then separately retire the opener or child and observe native/registry objects plus
relationship registrations. The pending-decision stale fixture cannot substitute for these lifetime tests; default and
outlivesOpener arms remain separately gated.

A documentation check proves no native, runtime or OS outcome.

## 8. Review gates triggered

Public API, permission/navigation and native unsafe review; wire changes only through the existing generated owner if needed.
No dependency or unsafe expansion is approved by this draft.

Draft publication is not exact-content approval. Pending predecessor approvals and native qualification remain separate
gates.

## 9. Perf impact

Bound pending native decisions and captured option/detail bytes; no unbounded queue or synchronous UI polling. A handler's
effect and native child cleanup costs are independent. No measured latency or compatibility percentage is claimed.

## 10. Open questions, blockers & unknowns

The following questions block implementation.

1. GH461/GH460 and platform owners must approve the exact shared policy and truthful unsupported behavior without a
default-allow quirk.

2. Qualify native return/deferral timing across Bun and each UI thread; if no safe route exists, leave handler/allow support
blocked.

3. Approve native child linkage/configuration and amend GH1185/GH1126 premises explicitly before allowing popup-created
documents.

4. Freeze bounds/error shapes and collect real per-engine handler, WindowProxy, no-grant, stale and cleanup receipts before
publishing support.

5. GH461/GH531 and platform owners must approve the created-child relationship, exact native opener-retirement signal and
source destroy-versus-close-veto behavior. outlivesOpener:true stays unsupported until independent child
ownership/survival/cleanup are qualified.
