# Spec: Linux MVP native window adapter and facade boot
- Status: approved
- Tracker: GH-1125
- Owner: @0monish
- Updated: 2026-10-24
- Pin: 6932c3a52c7fbe635b34c077618783f9e1abe943

Linear cross-reference: #517.

Approval: the repository owner approved the bounded design in the active user
session on 2026-10-24, conditional on independent engineering cross-checks. The
[approval record](https://github.com/gyldlab/keld/issues/1125#issuecomment-6373060597)
binds the reviewed technical baseline at PR #1133 head
`e2bc7cd6749c56b0568e3ad44d5c1f7d50b3e809`, spec SHA-256
`faa7f7da315fa067df501fb5e0a1dfb6cd7ad9d55af86e41251f6beb9b166c1c`,
Git blob `c39d6de00de05e803f9881c80a80833462a9c819`. This carrier records that
approval and corrects maintenance evidence; it claims no separate GitHub human
review or native acceptance. Implementation prerequisites remain in §6.

## 1. Goal & non-goals

Enable the existing shared BrowserWindow registry and close protocol on Linux using
the current GTK3/WebKitGTK backend. A facade boot has zero application windows at
Ready; its first constructor creates exactly one native window. Native close can be
vetoed without destroying that window, and accepted close releases the webview before
the window. This approved Linux platform extension still requires implementation
and native acceptance evidence.

Non-goals: another registry, codec, mirror, boot schema, principal, recovery policy or
UI thread; a GTK4 rewrite; Windows/macOS behavior changes; chrome (#395), hidden paint
(#394), renderer `beforeunload`, dialogs, window-bound roles, packaging, persistent
profiles (#1120), release qualification, or a complete draw.io compatibility claim.
The Linux program is #1124; #530 remains the cross-platform family owner.

## 2. Spec refs

- Architecture 01 crate ownership and §5 budgets; 02 §2/§4/§7 receive and lifetime
  contracts; 03 principal/guard boundaries; 04 conformance; 05 §1/§3 UI-thread handles
  and Core window ownership; 06 supervised Bun lifecycle.
- Approved `gh531-window-registry-close-state-machine.md`, implemented by #449/#450:
  sole identity/close owner, command/event shapes, replay and facts-before-listeners.
- [PR #657 technical head `a04e1ed8`](https://github.com/gyldlab/keld/pull/657#issuecomment-6371083658),
  full commit `a04e1ed889733a64cc33c1b64535e02b4afb0902`: gh446 and amended gh531,
  schema-2 Ready, subscription barrier, surviving-window adoption. Its approval is
  macOS-scoped; §4.9 explicitly refuses Linux schema 2. The separate approval above
  authorizes the exact Linux extension in §4.2; historical macOS approval stays scoped.
- Current main `f19c8847787aaf0e9a14e07c0af008fc5a4c2a1f` includes GH1095's
  gh531 O11 amendment: `IPC-022` after a written Create is outcome-unknown and
  must not be replayed; `IPC-024` proves nonexecution. Preserve this later contract
  when consuming #657's older approved snapshot.
- `kel96-no-flag-host-boot.md` startup/cleanup; KEL-75 role/window lifetime;
  KEL-133 receive validation; KEL-136 shared transport. #528, #540/#541 and the
  shared #449/#450 implementation remain dependencies, not code to duplicate here.
- Baseline examined: `ef491ebd67ae794e004977a6d6578cdbb7235d61`. Linux
  `webkitgtk/mod.rs::create_internal` refuses post-loop creation and
  `run_app_until_quit` removes the view on `CloseRequested`; Core's direct runner
  always creates its initial window. Neither behavior proves facade support.

## 3. Acceptance criteria

Each cell runs on Linux; native X11 and native Wayland results are recorded separately.
NC means a temporary negative-control fault that must fail that cell's own oracle.

### AC-1: Boot and first Create

1. **Boot and first Create.** Authenticated schema 2 reaches the real Init milestone
   with zero application toplevels; public readiness waits for accepted Subscribe and
   complete replay. An independent process-wide census also sees zero application
   toplevels at public Ready, before the callback constructs the first window. That
   constructor leaves exactly one native window with the exact Host-minted WindowRef.
   NCs: retain either Linux CLI refusal, retain `create_app`, signal before Init,
   skip the subscription barrier, open a window between Init and public Ready, or
   mint a facade id. Each fails its own assertion.

- **Given:** A fresh authenticated schema-2 Linux facade starts through the normal developer workflow (`keld doctor`, then `keld dev`) with `initialWindow: "none"`.
- **When:** Doctor accepts the configuration, dev stages and launches it, the host reports Init, and the app reaches public Ready after Subscribe and replay. The ready callback is fenced before its first constructor.
- **Then:** At Init and at public Ready (before the first constructor), an independent successful process-wide native census sees zero application toplevels, including hidden/untitled windows; unavailable census is not zero.
  After the constructor the total is one, with the exact Host-minted WindowRef. This is the initial boot cell, not a zero-survivor requirement for recovery.
- **Negative control:**
  - **Single fault:** Apply one of the listed boot, readiness, subscription or identity faults at a time.
  - **At-risk precondition:**
    - CLI refusal: valid facade config reaches the targeted Doctor or dev staging gate. For a staging fault, Doctor has accepted the config.
    - Downstream faults: Doctor and dev admit and launch the valid facade. Reach the affected owner's observable boundary; the fault-free control proves the census at Init and public Ready and observes the first constructor. The fault run need not complete the very milestone or ordering it violates.
  - **Expected RED:** CLI refusal faults must demonstrate refusal at the targeted admission gate. Downstream faults fail the corresponding zero-window, readiness-order, replay or window-identity assertion.

### AC-2: Create and observed state

2. **Create and observed state.** A live-loop Create yields one `WindowBuilt` and an
   OS-read snapshot, followed by ordered facts. Build failure retires its reference
   without `Created` or an orphan window. Native maximize/fullscreen/focus/resize
   changes agree with the mirror inside listeners. Wayland positions are `[0,0]`;
   X11 geometry is compared with the same window's native frame. NCs: request-derived
   state, an early fullscreen fact, stale buffered state after `WindowBuilt`, or a failed-build handle leak.

- **Given:** The Linux UI loop is live. The test can observe native operations and state.
- **When:** Create builds or fails, and native maximize, fullscreen, focus and resize state reaches listeners.
- **Then:** A successful build emits one WindowBuilt and reports OS-read state in order. A failed build leaves no Created event or orphan. Compare X11 geometry to the native frame; Wayland positions are [0,0].
  Buffer a native state transition true then false before the snapshot; Created and subsequent listeners must see false until a genuine later transition.
- **Negative control:**
  - **Single fault:** Apply one listed request-derived-state, early-fullscreen, stale-buffer replay or failed-build-handle fault.
  - **At-risk precondition:** The native window state or failed-build cleanup can be observed independently. For stale replay, witness both transitions and the false snapshot.
  - **Expected RED:** The affected state, ordering or cleanup assertion fails; replay of the buffered true observation makes the mirror regress after Created.

### AC-3: Veto

3. **Veto.** A compositor/window-manager close request reaches one `close` listener;
   `preventDefault()` leaves the same visible native window and document usable.
   Repeat while pending merges; after veto a new request has a new close sequence.
   Advancing the registry test clock never closes it. NCs: restore today's immediate
   removal, insert a timer, or admit a second pending close. A facade `close()` call
   alone cannot satisfy the native-request cell.

- **Given:** A real native close can reach the listener for a visible Linux window with a usable document.
- **When:** The native close is repeated while pending and the listener calls preventDefault(); a fresh close follows the veto.
- **Then:** One listener sees the pending close. Veto preserves the window and document. The new close has a new sequence, and the test clock cannot close the window.
- **Negative control:**
  - **Single fault:** Apply one listed immediate-removal, timer or second-pending-close fault.
  - **At-risk precondition:** The compositor or window manager, not facade close(), generates the request.
  - **Expected RED:** The affected native window, callback ordering or pending-close assertion fails.

### AC-4: Accepted close and release

4. **Accepted close and release.** Allow or Destroy produces exactly one webview
   destruction observation before one window destruction observation, then one
   `WindowReleased`. Allow's correlated `ReplyApplied` proves the exact pending close has entered
   `Closing`, not physical release. Blocking Destroy defers its correlated
   `Destroyed` reply until `WindowReleased`, registry `Destroyed`, and any
   `LastWindowClosed` under the existing live-link/session rules. No fact follows
   `Destroyed`; callbacks cannot affect a later window. NCs: reverse native
   destruction order, acknowledge Allow on enqueue instead of Closing, return
   Destroy before release/terminal facts, or retain a stale state callback.

- **Given:** A Linux native window and its webview exist.
- **When:** Allow or Destroy accepts close, and the existing owner releases the native resources.
- **Then:** In both cases observe one webview destruction before one window destruction and one release. In the Allow cell hold native release and observe correlated `ReplyApplied` after the transition to `Closing`, without requiring `Destroyed`.
  In the blocking Destroy cell observe the reply only after release, `Destroyed` and any required `LastWindowClosed`. Stale facts and callbacks cannot act.
- **Negative control:**
  - **Single fault:** Apply one listed destruction-order, early-acknowledgement or stale-callback fault.
  - **At-risk precondition:** Independent native observations and the correlated reply can be compared.
  - **Expected RED:** The affected release, reply order or stale-callback assertion fails.

### AC-5: Identity and authority

5. **Identity and authority.** Destroy A, create B, then send A's WindowRef, a forged
   incarnation, an old-role reply, and a renderer-originated window call. Each is
   refused by its existing owner and B is unchanged; schema 2 also denies native page
   `window.close()`. A native number or WebviewId cannot substitute for WindowRef.
   NCs remove incarnation, role or receive-policy checks, or restore unguarded page close; GTK alone is not IPC authority proof.

- **Given:** One native window was destroyed and a new live window exists. For page close use a schema-2 top-level document with at most one history entry and no unload veto.
- **When:** The existing owners receive the unqualified requests. The page separately invokes `window.close()` at the native protection boundary.
- **Then:** Each owner refuses, and the live window is unchanged. Page close preserves native identity, the same usable document and `window.closed === false`; no native destruction, registry close/release or Host terminal event occurs, and the Host stays live.
- **Negative control:**
  - **Single fault:** Remove one listed check or restore the unguarded Wry native page-close path.
  - **At-risk precondition:** Observe the relevant owner and live window independently. For page close verify eligibility and receipt at the protection boundary; witness WebKit's actual close signal on the unguarded path.
  - **Expected RED:** The affected authority or unchanged-window/document assertion fails; unguarded page close cannot pass by terminating the Host.

### AC-6: Mirror and transport

6. **Mirror and transport.** Existing shared window conformance runs against the Linux
   host: facts precede listeners and blocking-call return, and 1,000 synchronous reads
   produce zero additional app-link frames. NCs: dispatch-before-apply or a getter
   round trip. No Linux mirror or socket reader exists.

- **Given:** The existing shared conformance suite runs against the Linux host.
- **When:** The app receives window facts and performs 1,000 synchronous window reads.
- **Then:** Facts precede listeners and blocking-call return; the 1,000 reads produce no additional app-link frames.
- **Negative control:**
  - **Single fault:** Apply one listed dispatch-order or getter round-trip fault.
  - **At-risk precondition:** Observe the existing mirror with listeners and an independent frame counter.
  - **Expected RED:** The affected fact-order or zero-extra-frames assertion fails.

### AC-7: Failure and recovery

7. **Failure and recovery.** Pre-Ready install failure, lost event channel, missing
   Init or terminal shutdown emits no Ready and cannot arm recovery. A stalled
   Init (including a blocked UI thread) must reach the existing typed startup
   failure and bounded, UI-independent terminal observation exactly once; a
   watchdog kill or silence is not a passing observation. After Ready,
   the shared approved role-loss/adoption cells retain native identity and document,
   reject old authority, replay before Subscribe completion, and avoid a second
   allocation for an eligible survivor. NCs: early Ready, an unbounded wait for Init, reusing retired authority,
   skipping replay, or rebuilding an adopted window. Source support is not a pass.

- **Given:** The Linux host has the listed pre-Ready failures or an eligible surviving native window after Ready.
- **When:** The host fails or shuts down before Ready, or applies the approved post-Ready role-loss and adoption flow.
- **Then:** No pre-Ready failure publishes Ready or arms recovery. For stalled Init, observe the existing first-milestone typed error (`KELD-CORE-037`) and exactly-once terminal callback within the existing bounded cleanup/termination contract,
  followed by the applicable child failure exit; a harness kill switch is rescue only and fails the cell. A survivor keeps identity and document, rejects retired authority, replays before Subscribe finishes and avoids a second allocation.
- **Negative control:**
  - **Single fault:** Apply one listed early-Ready, unbounded-Init-wait, retired-authority, skipped-replay or duplicate-window fault.
  - **At-risk precondition:** The test observes the applicable failure before Ready or follows an eligible native survivor after Ready.
  - **Expected RED:** The corresponding Ready, typed/bounded terminal failure, authority, replay or allocation assertion fails.

### AC-8: Legacy and cleanup

8. **Legacy and cleanup.** Schema 1 retains navigation-before-Ready, immediate legacy
   close, GPU preparation and ordered shutdown. Empty schema 2 emits no synthetic
   last-window event. After close, failed build, Quit and fatal exit, a fresh process
   can create and close its next window; no owned Bun child remains. NCs: reuse the
   facade close arm for schema 1, skip child reap, or fabricate last-window at Init.

- **Given:** Schema 1 uses its legacy window path; schema 2 can start empty.
- **When:** Observe startup, then the listed close, failed build, Quit or fatal exit, and start a fresh process.
- **Then:** Schema 1 preserves its readiness, close, GPU and shutdown order. Empty schema 2 emits no synthetic last-window event. A fresh process can create and close a window; no owned Bun child remains.
- **Negative control:**
  - **Single fault:** Apply one listed wrong-close-arm, skipped-reap or synthetic-Init-event fault.
  - **At-risk precondition:** The legacy path or empty facade and the shutdown observable remain identifiable.
  - **Expected RED:** The corresponding legacy close, owned-child or last-window event assertion fails.

## 4. Design

### 4.1 Atomic decomposition and reuse decision

This is a lifecycle/public-contract extension. No new crash domain or principal
minter is proposed. Every atom below is a design input; native outcomes remain
**unknown** until §7 runs. Source-established facts are marked **fact**.

| Atom / owner | Boundary: input → output | Failure / independent observable |
|---|---|---|
| Registry / Core, #449/#450 | admitted requests and UI facts → identities, transitions, ordered replies | second close/identity owner; inspect owning transition and AC-5 (fact: gh531 owns it) |
| GTK adapter / keld-wv | Copy commands/native signals → handles and Copy observations | off-thread access, false state or premature drop; AC-2 through AC-4 (fact: existing UI seam) |
| Boot / Core + gh446 | validated boot, installed services, genuine Init → raw Ready | duplicate initial window or early recovery; AC-1, AC-7 and AC-8 (Linux runtime unknown) |
| Identity / Core registry | Host-minted WindowRef → exact live incarnation | native-number substitution; AC-5 with reused native number (approved owner, integration unknown) |
| Authentication / runtime + IPC | existing authenticated role link → admitted identity | stale/unbound sender; AC-5 old-role negative control (unchanged mechanism) |
| Authorization / receive policy + registry ownership | admitted principal/channel → operation or typed denial | renderer gains app authority; AC-5 denied-operation oracle (no grant change) |
| OS containment / existing runtime profile | supervised child → existing OS boundary | unsupported containment claim; existing Linux profile receipts only, no claim added here |
| Lifecycle/revocation / registry + runtime | accepted close, role loss, terminal end → tombstone/release or approved adoption | stale callback or authority survives; AC-4, AC-7 and AC-8 |
| Evidence / test owner | versioned source and raw native observations → scoped receipt | source/mock substituted for native execution; distinct §7 cells and mutation records |

Independence edges: boot depends on installed registry/services, not on a created
window; native release supplies a receipt to the registry, not the close verdict;
the registry depends on shared subscription/replay ordering, not on GTK identity;
permission proof uses the receive boundary, not successful rendering. Falsifying
fullscreen observation cannot invalidate the native close primitive silently.

Reuse the existing `AppWindowCommand`/`AppWindowEvent`, tao proxy/wake bridge,
`View`, guarded `build_initial_gtk`, Core router and approved registry/mirror. Native
handles stay in the host UI thread; Bun receives serialized values only. GTK signal
closures own Copy identifiers and a proxy, never Core state or a strong widget cycle.
No additional thread, socket, wire parser, identity counter or close timer is added.
Configuration is captured at ResolveBoot; Create values at registry admission.

The one approved additional dependency edge is Linux `gtk = 0.18.2`, already locked
transitively by tao/wry, workspace-pinned under the designated manifest owner. It
provides safe `WidgetExt` signal/state access through tao's `WindowExtUnix::gtk_window`
and wry's `WebViewExtUnix::webview`. This spec authorizes neither direct WebKit bindings
nor production unsafe. Published 0.18.2 package metadata still marks that release UNMAINTAINED;
current [RustSec RUSTSEC-2024-0415](https://rustsec.org/advisories/RUSTSEC-2024-0415.html)
was withdrawn on 2026-08-14 after upstream development resumed. The independent
dependency review supports this existing-package edge with unchanged features and
the existing GLib backport. Actual candidate manifest, cargo-deny, build and native
gates remain required; this approval adds no manifest edge or policy exception.
Registry receipt: `cargo info gtk@0.18.2 --registry crates-io` (2026-10-23) reports
MIT, Rust 1.70, and unmaintained status; Cargo.lock pins checksum
`fd56fb197bfc42bd5d2751f4f017d44ff59fbb58140c6b49f9b3b2bdab08506a`.
Use the already selected features; do not enable `unsafe-assume-initialized`.

Rejected: a GTK4 rewrite (no named requirement demands it); a second GTK application
or close handler (tao already prevents default destruction); polling requested
fullscreen state (tao `fullscreen()` caches the setter's request); another boot enum
or facade registry (existing owners suffice). No performance claim justifies a rewrite.

### 4.2 Exact approved Linux extension to shared owners

Use gh446's **same** `ParsedBoot.initial: InitialWindow` and `ReadyTrigger`:
schema 1 selects `Renderer`/`InitialNavigation`; schema 2 selects
`None`/`HostInitialized`. The closed schema-2 document, config resolver and lifecycle
Ready bytes are unchanged. Amend gh446 §4.9's Linux refusal only after the Linux
vertical slice passes; its pinned Windows refusal is historical. Preserve Windows
GH-1188's independent admission/support gates unchanged.
The shared owner, not this spec branch, applies that amendment and the corresponding
gh531 Linux unsupported-platform/implementation-boundary wording together with code.

Linux's existing runner composes the same startup owner: validate/preflight before
resources; authenticate/install services, registry and wake bridge before loop entry;
no `create_app` for schema 2. Emit the existing `HostInitialized` variant only on
`Event::NewEvents(StartCause::Init)`, once per host process, never on
Poll or an arbitrary first callback. tao's GTK activation sends Init without a window.
The common guarded Ready transition and the facade's raw-Ready plus
Subscribe/replay barrier remain gh446/#449's; no Linux readiness boolean in TypeScript.

Reuse the shared first-milestone deadline/error/terminal owner for failed or absent
Init and event-channel loss. Extend the existing binary-owned `keld-host`
pre-Init terminal callback wiring to Linux; today Linux calls `run_guarded`
without that callback. Keep the existing terminal owner and typed failure contract.
Loop return before Init is a typed startup failure,
not successful empty boot. Do not import AppKit custody objects or assume the macOS
pre-Init implementation proves GTK termination. AC-7 must prove the Linux fail-closed
path, including a blocked UI thread, before platform enablement. Recovery/adoption
cannot be omitted as a shortcut: the integrated Linux role owner must satisfy the
approved gh531/gh446 rules or schema-2 enablement remains blocked.

### 4.3 Native command and observation mapping

No new public command/event shape: implement gh531's `CreateWindow`,
`SetMaximized`, `SetFullScreen`, `DestroyWindow`, `WindowBuilt`,
`WindowBuildFailed`, `WindowCloseRequested`, state facts and `WindowReleased`.
`WebEngine` remains unchanged. A private UI event wrapper may multiplex the existing
command with GTK state observations onto the **same** tao queue:

```rust
enum LinuxUiEvent {
    Command(AppWindowCommand),
    State { build: u64, view: WebviewId, maximized: bool, full_screen: bool },
    NativeDestroyed { build: u64, view: WebviewId, webview: bool },
}
```

Extract the existing constructor's live helper to take
`&EventLoopWindowTarget<LinuxUiEvent>`; both pre-loop schema-1 creation and the
live-loop `CreateWindow` arm use it. Keep guarded initial-content construction; no
bare wry builder bypass. On success read `WindowSnapshot` from native GTK/GDK state,
incorporating or subsuming buffered observations made before that snapshot (gh531 §4.e).
After `WindowBuilt`, deliver only post-snapshot state observations in order; do not replay
older queued state. Preserve distinct lifecycle/close events. If
the native snapshot cannot be read, unwind the partial build and report the shared
`WindowBuildFailed` stage; never fill it from requested geometry. Registry build
tokens and its Opening-state rules own late success after shutdown.
Private callbacks retain that existing opaque build token with WebviewId; match both
against the live/retiring build so a failed build's late signal cannot address a
successor. This is correlation with the registry's token, not another identity minter.

Bounds are the native frame in logical units; read GDK frame extents, not tao's
construction-time outer-size cache or a resize request. On native Wayland report
`x = y = 0`; ignore requested global position, matching pinned Electron and GTK.
Do not infer backend from an environment variable; use tao's actual display backend.
There is no new wire variant or hidden “real position.” X11 and Wayland size/state
facts still come from their native observations, not a promise that the compositor
honors every requested geometry.

Tao supplies `Moved`, `Resized`, `Focused` and `CloseRequested`. A safe
`connect_window_state_event` on `gtk_window()` supplies confirmed MAXIMIZED/FULLSCREEN
bits (`new_window_state`); its callback returns `Propagation::Proceed` and posts
Copy observations through the same proxy, preserving queue order with tao events.
Read initial flags through `GdkWindow::state`. Shared registry deduplication remains
the fact owner. A setter's successful enqueue is not an observed state change.

### 4.4 Close, teardown and callbacks

Tao's GTK `delete-event` callback emits `CloseRequested` and returns
`Propagation::Stop`, preventing GTK's default destroy. For schema 2, translate that
event to `WindowCloseRequested` and retain the View. Core alone owns pending state,
close sequence, veto, allowed close, role loss and terminal transitions. Schema 1
keeps its existing immediate teardown arm as a permanent compatibility path.
For schema 2, gh531 §4.g denies page `window.close()`: wry's [GTK close handler](https://github.com/tauri-apps/wry/blob/14be44842747a62c4110bd982f61f6c1acd705c3/src/webkitgtk/mod.rs#L458-L464) destroys the webview.
WebKit 2.52.6 [marks the page closing first](https://github.com/WebKit/WebKit/blob/4fb33923db2f945803df49546f75867980365c08/Source/WebCore/page/DOMWindow.cpp#L121-L146).
Prevent that destructive transition or prove equivalent denial with intact document; ignoring a later UI notification is insufficient.

Only an admitted shared `DestroyWindow` or terminal session cleanup removes a View.
Retire its observation routing, disconnect Keld state handlers, tear down any owned
bridge, drop wry webview, then tao window. The existing field order is necessary;
native destroy observations independently verify it. Keep destruction observers alive
through their respective destruction, capturing no strong widget reference. Their
`NativeDestroyed` observations share the UI queue; a private retiring-view receipt
records which objects were observed, never close verdicts or app identity. Publish
`WindowReleased` once after both native destructions; stale queued facts are ignored
by exact live-build lookup and the registry's retired-incarnation state. Failed builds
track only objects actually constructed and emit `WindowBuildFailed` after their
release observations; they emit neither `WindowBuilt` nor `WindowReleased`. Unexpected
native destruction is a terminal session fault, not a synthetic approved close.
Terminal cleanup drains its native release observations before exiting the loop;
a failed observation delivery is a typed failure, never a fabricated release receipt.
Do not claim WebKit process exit or profile drain from widget destruction; #1120 owns
that separate resource contract. An empty native map never emits facade last-window:
the shared registry counts Opening entries and owns the lifecycle decision.

Capabilities/manifest changes: none. Wire changes: none beyond consuming the shared
approved window contract; no allocation or copied channel constants. Platform notes:
Linux GTK3/WebKitGTK 4.1 only; macOS/Windows unchanged. Migration unit: existing Core
Linux startup and UI event handlers, backend constructor/loop, shared facade callers
and conformance; no persisted state, generated codec change or temporary adapter.

### 4.5 Current-documentation receipt

- Applicability: applied: Linux close interception, Init, native state and teardown.
- Context7: used: `/tauri-apps/tao`, Linux GTK CloseRequested/delete-event/Init and
  event-loop commands; `/electron/electron`, Wayland getPosition/getBounds;
  retrieved 2026-10-23. Discovery only; pinned primary sources below decide behavior.
- Official primary: tao 0.35.3, commit `5a14e624c81b7a799728129417e9218be25f17d9`,
  [event loop](https://github.com/tauri-apps/tao/blob/5a14e624c81b7a799728129417e9218be25f17d9/src/platform_impl/linux/event_loop.rs),
  [window](https://github.com/tauri-apps/tao/blob/5a14e624c81b7a799728129417e9218be25f17d9/src/platform_impl/linux/window.rs)
  and [safe GTK access](https://github.com/tauri-apps/tao/blob/5a14e624c81b7a799728129417e9218be25f17d9/src/platform/unix.rs);
  wry 0.56.1, commit `14be44842747a62c4110bd982f61f6c1acd705c3`,
  [GTK destruction](https://github.com/tauri-apps/wry/blob/14be44842747a62c4110bd982f61f6c1acd705c3/src/webkitgtk/mod.rs).
  Source retrieval matched the local published crate files byte-for-byte.
- Supported claim: tao stops default close, GTK activation queues Init, live loop
  targets construct windows, fullscreen getter reflects requested state; wry Drop
  destroys its widget and tao Drop destroys its window. These are API facts, not
  execution or physical-drain receipts.
- Official primary: GTK/GDK 3.24 [delete-event](https://docs.gtk.org/gtk3/signal.Widget.delete-event.html),
  [state signal](https://docs.gtk.org/gtk3/signal.Widget.window-state-event.html),
  [state read](https://docs.gtk.org/gdk3/method.Window.get_state.html),
  [position limits](https://docs.gtk.org/gtk3/method.Window.get_position.html);
  [Electron 44.4.5 BrowserWindow](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/browser-window.md),
  retrieved 2026-10-23. Supported claim: native state notification and Wayland zero
  global coordinates; this platform limitation does not require a new window schema.
- Refresh: independent architecture and dependency reviews on 2026-10-24 support
  the approved source seams. RustSec's current advisory and raw frontmatter confirm
  the withdrawn maintenance advisory; selected-release metadata remains historical.
- Fallback/blocker: safe page-close denial remains unproved; AC-5 must pass before schema-2 admission. Native compositor, lifecycle/recovery and callback-quiescence acceptance are unknown.
  If no safe seam exists, retain Linux refusal; any new API/dependency/unsafe work needs separate review.
  Actual GTK-edge manifest, cargo-deny/build and native checks remain mandatory; documented APIs and design approval do not prove Keld integration.

## 5. Boundaries

Implement in: `keld-wv` Linux backend and its native fixtures; `keld-core` existing
boot/direct runner and shared coordinator; `keld-host` existing pre-Init typed
terminal callback wiring; `keld-cli` Linux dev boot staging and Doctor
renderer/config diagnosis; shared conformance owner for Linux cells.
GTK workspace pin/direct edge requires the designated Cargo writer. Existing shared
spec amendments and public status updates belong to their owners at integration.
Must not touch in this specification PR: production code, manifests/lockfiles, active
macOS specs, wire/schema generators, identity/guard policy, CI or agent instructions.

## 6. Tasks

### T-1: Record the owner approval

- **Blocked by:** none

- [x] T-1, #1125: owner approval recorded above after independent lifecycle/API and
  authority/dependency review; exact technical content hash and §10 decisions bound.

### T-2: Implement the Linux window slice

- **Blocked by:** B-1

- [ ] T-2, #1125 implementation claim: after shared #446/#449/#450 dependencies, one
  Linux boot-to-Create/state/close vertical slice, regression/conformance first,
  together with the shared-owner platform amendments. Include the existing CLI
  owners: `stage_dev_boot` must stage the qualified `initialWindow: "none"`
  declaration and `keld doctor` must accept it through the same support/config
  decision. Retain refusal until the complete Host slice is enabled; no CLI-only
  enablement or new policy owner. AC-1 must exercise normal Doctor and dev before
  public Ready and first Create. Existing renderer boot remains a control.
  No enabled half-adapter.

### T-3: Verify the Linux window slice

- **Blocked by:** T-2

- [ ] T-3, Linux proof owner under #1124: execute the pinned native X11 and Wayland
  cells and negative controls at T-2's exact head; publish scoped conformance and
  dependency/OS receipts before advancing any MVP qualification.

## 7. Test plan & evidence

AC-1 includes the normal Linux `keld doctor` and `keld dev` entry points and their
staged Host subprocess; AC-2 through AC-5, AC-7 and AC-8 use isolated real Linux host
subprocesses. Reuse the no-flag lifecycle
and KEL-132 native observation harnesses; extend their independent native census,
widget-destruction, document-continuity and child-reap oracles. AC-3 starts with the
current immediate-close failure. AC-5 uses real authenticated links, forged/retired requests
and a separate eligible native page-close fixture; AC-6 reuses shared Bun/window conformance and frame counter. Every NC
names one removed/reversed transition and retains failing output plus restored pass.

Use condition-driven acknowledgements, isolated display/resources and bounded kill
switches; no sleep synchronization. Record exact host, Bun, Electron, GTK/WebKitGTK,
display server/compositor, GPU and source head. Xvfb is hosted X11 evidence only;
native Wayland requires an actual Wayland session and its own close/state oracle.
No source model, screenshot alone, or successful build substitutes for these cells.
Run `just ci`, actual format, warning-denied workspace clippy, workspace tests and
applicable documentation gates. This new spec is outside the LLMS source allowlist;
do not hand-edit generated corpora. Native tests have not run for this approved design.

## 8. Review gates triggered

- unsafe: none; no new production unsafe authorization.
- public API: yes, Linux behavior of the existing window/Ready contract.
- permission model: independent routing review for schema-2 platform enablement;
  no grants or principal rules change.
- dependency addition: yes, direct existing GTK 0.18.2 edge and workspace pin;
  no version bump. Registry/license/MSRV/advisory evidence required before landing.
- wire protocol: independent integration review of unchanged shared vectors,
  subscription and replay order; no Linux wire extension.

## 9. Perf impact

Architecture 01 §5 startup, first-paint and retained-memory budgets may move. Ready is
not first paint. This specification claims no improvement; implementing evidence must
separate native census, work, queues/copies, clocks, statistic and attributed artifact.

## 10. Open questions, blockers & unknowns

None for the current design decisions. The owner approved extending the shared
schema-2/registry contract to Linux with the same recovery/replay rules, safe existing
GTK access and the reviewed direct GTK 0.18.2 edge, and documented Wayland zero global
coordinates with separate native qualification. T-2 remains blocked until the shared
implementation dependencies and their ownership handoffs exist. Those are code and
acceptance prerequisites, not another request for the same design approval.
No macOS approval, spec-only merge, or X11 pass supplies a Linux native pass.

### B-1: Shared implementation handoffs

- **Status:** open
- **Owner:** Shared implementation owners for #446, #449 and #450.
- **Impact:** The Linux implementation claim cannot start.
- **Check:** The shared implementations are accepted and their owners supply the documented handoffs.
