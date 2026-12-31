# Spec: macOS webContents identity and load completion

- Status: draft
- Tracker: GH-459
- Owner: @0monish (approval pending)
- Updated: 2027-01-01
- Pin: 3ed167eb6442569cc423755f486e311bee957074

## 1. Goal & non-goals

Complete the first-proof `webContents` facade: the host-minted identity, `loadURL` on `webContents`, `did-navigate`, and the
registration-safe members that draw.io calls. Do not weaken resource or navigation authority.

Non-goals: GH538 owns full navigation/failure vocabulary; GH462 owns result evaluation; GH543 owns message delivery. Policy,
preload worlds, new-window admission and session ownership remain separate.

## 2. Spec refs

- Owning issue: [GH-459](https://github.com/gyldlab/keld/issues/459).
- `docs/architecture/05-webview-and-native.md` governs native ownership and the engine boundary.
- External: [Electron `loadURL`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/web-contents.md), retrieved 2027-01-01: "the promise will resolve when the page has finished loading".

FACT: these parts exist. This spec does not change them.

| Existing behavior | Evidence |
|---|---|
| `BrowserWindow.loadURL` waits for the actual Finished fact | `packages/@keld/electron/src/browser-window.ts:785` |
| The Host sends the finish event before it sends the load reply | `crates/keld-core/src/app_session/window_router.rs:563` |
| The facade emits `did-finish-load` for the current document only | `packages/@keld/electron/src/browser-window.ts:1159` |
| A second pending load gets `KELD-CORE-050` | `crates/keld-core/src/app_session/window_registry.rs:76`, `crates/keld-core/src/app_session/window_registry.rs:1137` |
| A native load failure gets `KELD-CORE-052` | `crates/keld-core/src/app_session/window_router.rs:1821` |
| A destroy retires the pending load call | `crates/keld-core/src/app_session/window_registry/tests/original_load_context.rs:162` |
| A stale context cannot answer a successor call | `crates/keld-core/src/app_session/window_router/tests/original_load.rs:119` |
| `CreateWithPreload` and `LoadUrl` are distinct requests | `crates/keld-ipc/src/window.rs:226`, `crates/keld-ipc/src/window.rs:243` |
| `getURL`, `isDestroyed` and `destroyed` | `packages/@keld/electron/src/browser-window.ts:285`, `packages/@keld/electron/src/browser-window.ts:319` |

FACT: `webContents` has no `id`, no `loadURL`, no `did-navigate` and no zoom members (`packages/@keld/electron/src/browser-window.ts:285`).

## 3. Acceptance criteria

Run alternative negative faults independently. The numbers 4, 5 and 8 are retired: section 2 shows that behavior as existing.

### AC-1: Real webContents identity

- **Given:** two host registry windows
- **When:** their webContents.id values are read
- **Then:** they differ and each equals its own host-minted webview identity.
- **Negative control:**
  - **Single fault:** Replace host identity with a facade-local counter; assert equality against
    native readback.
  - **At-risk precondition:** Two real native identity observations differ from a local sequential
    fixture.
  - **Expected RED:** At least one exposed ID disagrees with its corresponding Host identity.

### AC-2: One load path

- **Given:** an admitted original entry and a `did-finish-load` listener
- **When:** `webContents.loadURL` is called
- **Then:** it uses the existing `BrowserWindow.loadURL` call, and the listener runs once before the Promise resolves.
- **Negative control:**
  - **Single fault:** Resolve `webContents.loadURL` on command admission.
  - **At-risk precondition:** Withhold the matching native finish until the admission is observed.
  - **Expected RED:** The Promise settles before the listener runs.

### AC-3: Document and hash identity

- **Given:** a cross-document commit followed by a hash change
- **When:** events arrive
- **Then:** only the commit emits did-navigate and the hash change preserves navigation identity.
- **Negative control:**
  - **Single fault:** Mint another generation or emit did-navigate on the hash change.
  - **At-risk precondition:** Record the committed document identity before issuing the
    same-document observation.
  - **Expected RED:** An extra did-navigate appears or the document identity changes.

### AC-6: Draw.io finish listener

- **Given:** the draw.io finish-listener fixture
- **When:** it sets zoomFactor=1 and awaits setVisualZoomLevelLimits(1,1)
- **Then:** it completes under explicitly recorded registration-safe divergences.
- **Negative control:**
  - **Single fault:** Remove the stub or falsely report nondefault zoom was applied.
  - **At-risk precondition:** Use the pinned draw.io finish listener and separate nondefault zoom
    observation.
  - **Expected RED:** The listener cannot finish or a nondefault engine change is claimed without
    evidence.

### AC-7: Registration-safe divergence

- **Given:** registered future-policy/new-window handlers
- **When:** a page calls window.open before that feature is qualified
- **Then:** registration succeeds but no window is created and no allow-all handler is installed.
- **Negative control:**
  - **Single fault:** Install an unconditional native new-window handler.
  - **At-risk precondition:** Use the original registration-safe, unqualified new-window case.
  - **Expected RED:** The independent window census records a new window.

## 4. Design

### 4.1 Identity and pending load

`webContents.id` is the existing host-minted webview identity. Bun does not receive it today: `WindowRef`
(`crates/keld-ipc/src/window.rs:27`) has only the window id and incarnation. The successful create reply carries it as one new
field. The facade mints no number. The existing registry keeps one pending
load per window. Never accept identity from a page payload.

### 4.2 Navigation authority

Use the one host-owned navigation state (GH542). A same-document change keeps the document identity only after trusted
classification. URL text similarity and renderer claims are not classification.

### 4.3 Completion

`webContents.loadURL` delegates to the existing path. `did-navigate` comes from the existing native commit fact
(`crates/keld-wv/src/engine.rs:537`). Do not add a second completion record. GH538 owns the other events.

### 4.4 Resource gate

The existing resource owner keeps file containment. `loadURL` admits only the selected original entry (`crates/keld-core/src/app_session/window_router.rs:1676`). This spec does
not widen that set and does not reopen the
[GH553 policy choice](https://github.com/gyldlab/keld/issues/553#issuecomment-6561790580).

### 4.5 Compatibility surface

Keep zoom default 1 and diagnose unapplied nondefault values. `setVisualZoomLevelLimits` is a documented no-op Promise.
`before-input-event` and later navigation handlers are registration-only. `pasteAndMatchStyle` is a typed unsupported operation.
`will-attach-webview` never emits while `webviewTag` is unsupported. The facade owns the Electron vocabulary.

## 5. Boundaries

Implement in the `@keld/electron` facade. Add a Core, `keld-ipc` or `keld-wv` change only to
deliver the webview identity in the create reply and the existing commit fact. Do not add a
`WebEngine` method and do not add a request tag.

## 6. Tasks

### T-1: Identity and load on webContents

- **Blocked by:** B-1
- [ ] Add `id` and `loadURL` over the existing owners. Run AC-1 and AC-2.

### T-2: Commit event

- **Blocked by:** T-1
- [ ] Deliver `did-navigate` from the commit fact. Run AC-3.

### T-3: Registration-safe members

- **Blocked by:** T-1
- [ ] Add the zoom members and the new-window refusal. Run AC-6 and AC-7.

### T-4: Qualify the backend

- **Blocked by:** T-2, T-3, B-2
- [ ] Run the unchanged original file navigation on macOS with resource and destroy controls. Update only proved cells.

## 7. Test plan & evidence

Use native identity readback for AC-1. Separate command admission, commit and finish for AC-2 and AC-3. A model test does not
prove navigation authority. The original-app fixture must keep source bytes unchanged.

## 8. Review gates triggered

Public API. Permission model if T-4 needs a resource policy change. Wire protocol for the identity
field in the create reply, and for the commit fact if it needs a new event field.

## 9. Perf impact

No budget moves. One pending load per window already bounds the retained work. No latency claim.

## 10. Open questions, blockers & unknowns

### B-1: Contract approval

- **Status:** open
- **Owner:** @0monish
- **Impact:** Blocks T-1 to T-4.
- **Check:** Approve this spec.

### B-2: Original load qualification

- **Status:** open
- **Owner:** @0monish with the GH553 policy owner
- **Impact:** Blocks T-4 and each compatibility claim for the original load path.
- **Check:** Record the mutation controls and the whole-app run for the adopted policy and Host package pair.
