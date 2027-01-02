# Spec: Full macOS navigation event vocabulary

- Status: draft
- Tracker: GH-538
- Owner: @0monish (approval pending)
- Updated: 2027-01-01
- Pin: 3ed167eb6442569cc423755f486e311bee957074

## 1. Goal & non-goals

Synthesize Electron's full navigation vocabulary from correlated engine-neutral signals while keeping one host
navigation-authority mint and one load-completion owner.

Non-goals: Navigation policy, new-window admission, other platforms and another IPC or navigation-generation system are excluded.

## 2. Spec refs

- Owning issue: [GH-538](https://github.com/gyldlab/keld/issues/538).
- `docs/architecture/05-webview-and-native.md` governs native ownership and the engine boundary.
- `crates/keld-wv/AGENTS.md:14` requires owner review and a live backend for a `WebEngine` change.
- [GH459 authority order](https://github.com/gyldlab/keld/issues/459#issuecomment-6371834142).
- External: [Electron webContents events](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/web-contents.md).
- Callers: Zettlr calls [`reload`](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/menu/menu.darwin.ts#L560)
  and [`loadFile`](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/commands/exporter/pdf-exporter.ts#L61).

FACT: these parts exist. Extend them.

| Existing behavior | Evidence |
|---|---|
| The macOS adapter observes commit, finish, provisional start and both failures | `crates/keld-wv/src/wkwebview/macos_navigation_owner.rs:256` |
| Original-load facts carry start, commit, finish, fail and revoke | `crates/keld-wv/src/engine.rs:537` |
| A native load failure rejects `loadURL` with `KELD-CORE-052` | `crates/keld-core/src/app_session/window_router.rs:1821` |
| The facade emits `did-finish-load`, `getURL` and `destroyed` | `packages/@keld/electron/src/browser-window.ts:285`, `packages/@keld/electron/src/browser-window.ts:1159` |

FACT: at the pin, the facade emits no other navigation event and has no `getTitle`, `isLoading`, `loadFile`, `reload` or `stop` on
`webContents` (`packages/@keld/electron/src/browser-window.ts:285`).

The issue assigns DOMContentLoaded and same-document reports to the app world. Those reports are information only. They give no
navigation authority.

## 3. Acceptance criteria

Run alternative negative faults independently.

### AC-1: Preserve navigation order

- **Given:** the pinned macOS top-level navigation oracle
- **When:** a document loads
- **Then:** start/provisional/commit/DOM/finish/stop events match its recorded order and frame
  scope.
- **Negative control:**
  - **Single fault:** Derive did-navigate from finish or reorder commit after DOM readiness.
  - **At-risk precondition:** Record the complete actual event order and scope from the pinned
    navigation oracle.
  - **Expected RED:** The reordering or wrong native signal disagrees with the source order.

### AC-2: Preserve same-document identity

- **Given:** pushState or hash change proven same-document
- **When:** reporting occurs
- **Then:** did-navigate-in-page is emitted while the existing host navigation identity stays
  unchanged.
- **Negative control:**
  - **Single fault:** Mint a new generation for a same-document reporter event.
  - **At-risk precondition:** Observe a same-document update after the document identity is
    already established.
  - **Expected RED:** The identity changes or the same-document event is omitted.

### AC-3: Settle matching load failure

- **Given:** a failed matching load
- **When:** the native failure arrives
- **Then:** did-fail-load carries the approved error mapping and the same loadURL Promise rejects
  once.
- **Negative control:**
  - **Single fault:** Emit an error but leave the request pending, or reject a newer unrelated
    attempt.
  - **At-risk precondition:** A matching load fails while a separate unrelated attempt has its own
    pending result.
  - **Expected RED:** The matching result stays pending, settles twice, or the unrelated result is
    rejected.

### AC-4: Ignore retired-attempt observations

- **Given:** a cancelled/stopped/superseded attempt
- **When:** its late native signals arrive
- **Then:** the current attempt's loading state, URL and Promise remain correct.
- **Negative control:**
  - **Single fault:** Use a single uncorrelated global isLoading flag.
  - **At-risk precondition:** A fresh current attempt exists when an earlier cancelled or
    superseded observation arrives.
  - **Expected RED:** State or settlement for the current attempt changes incorrectly.

### AC-5: Observe the current title

- **Given:** page-title updates
- **When:** a current qualified report arrives
- **Then:** getTitle and page-title-updated reflect it; a stale report cannot overwrite the new
  document title.
- **Negative control:**
  - **Single fault:** Accept old-document title callbacks after navigation identity changes.
  - **At-risk precondition:** A newer document and title are already observed when the old title
    callback arrives.
  - **Expected RED:** The obsolete title replaces the current document's title.

### AC-6: Preserve the current document binding

- **Given:** forged app-world DOM/same-document data
- **When:** received
- **Then:** it may be rejected but cannot rebind privileged source identity, restore revoked
  authority or choose a window.
- **Negative control:**
  - **Single fault:** Use a payload generation to authorize the sender.
  - **At-risk precondition:** Use the original source-ineligible reporting case with independently
    observed current document ownership.
  - **Expected RED:** The report changes document authority or target association.

### AC-7: Reuse the navigation owner

- **Given:** loadFile, reload and stop
- **When:** invoked
- **Then:** they reuse the existing guarded navigation/attempt owner and terminate prior pending
  work according to the approved contract.
- **Negative control:**
  - **Single fault:** Create a separate unguarded reload path or leave cancelled work retained.
  - **At-risk precondition:** The existing attempt owner has pending work when each documented
    operation runs.
  - **Expected RED:** An operation does not use the documented route or leaves prior work
    retained.

`loadFile` of a path that is not the selected original entry rejects with `KELD-CORE-051`, as today. Zettlr's PDF export loads a
temporary HTML file, so it stays unsupported until GH-553 decides that resource rule.

`reload` sends the address that `getURL` reports, without its fragment. The Host therefore admits that address of the selected
entry as well as its file URL. WebKit treats a load with a fragment as a move inside the page and never finishes it, so a fragment
stays refused. A `reload` or `loadFile` during a pending load gets `KELD-CORE-050`. Ending that load belongs to `stop` (T-3).

### AC-8: Require real backend delivery

- **Given:** a new engine hook
- **When:** it lands
- **Then:** a live macOS backend and consumer are present in the same change; unsupported engines
  remain explicit.
- **Negative control:**
  - **Single fault:** Add a default empty hook that allows tests to pass without native delivery.
  - **At-risk precondition:** Exercise the consuming path on the declared live macOS backend.
  - **Expected RED:** A qualified result is reported without the matching native observation.

## 4. Design

### 4.1 One signal model

Proposed logical signal set is provisional-start, commit, same-document, DOM-content-loaded, finish, fail and title. Carry
existing view, native-attempt and navigation identity types. Keep native error codes factual at the engine seam; the compatibility
layer maps Electron names and signatures.

### 4.2 Authority separation

Only GH542's trusted host classifier/state machine may revoke, advance or bind navigation authority. An app-world reporter
provides content observations and can be forged by application code. Validate its existing source binding and current lifetime;
never let it trigger commit or restore an old lease. No bridge-world exposure or second generation counter.

### 4.3 Shared completion state

GH459 owns each load admission and completion record. Extend the current selected-original completion owner rather than
reimplement its finish dispatch. This child extends its event and failure vocabulary, including explicit
stop/supersession dispositions. isLoading/getURL/getTitle derive from the current qualified attempt and native observation, not
optimistic command arguments. Late failure of an earlier attempt cannot reject a later Promise.

### 4.4 Frame and event semantics

Pin GH537's event-order oracle before implementing names such as did-frame-finish-load, did-frame-navigate and
did-fail-provisional-load. Main-frame and subframe behavior need distinct cells. DOM readiness is not finish; commit is not
finish; same-document reports do not imply a loadURL completion.

### 4.5 Runtime seam and migration

Use the existing UI callback/Core queue and generated contracts. Any added engine-neutral hook must have its live macOS producer
and facade consumer in the same implementing PR. Reporter registration and teardown follow the current document owner;
navigate/destroy/role retirement release state. Existing narrow GH459 consumers migrate to the extended signal owner without
duplicate dispatch.

## 5. Boundaries

Change the macOS engine adapter, the current host navigation owner and the `WebContents` facade. Do not change navigation guard
rules, add a second transport or add no-ops for other platforms.

## 6. Tasks

### T-1: Pin the oracle

- **Blocked by:** B-1, B-2
- [ ] Pin the GH537 event order and signatures and the GH542 classification contract. Record pending cells per event.

### T-5: First slice, reload and loadFile

- **Blocked by:** none
- [x] Record their pending cells first. Then add `reload` and `loadFile` over the existing guarded load owner. Run their arms of AC-7. No new event.

### T-2: Native observations

- **Blocked by:** T-1, B-3
- [ ] Extend the existing observations and completion state with the missing signals. Run AC-1, AC-3, AC-4 and AC-8. Keep one
  finish dispatch.

### T-3: Reports and commands

- **Blocked by:** T-2, T-5
- [ ] Add app-world DOM and same-document reports, title and `stop` through the existing guards. Run AC-2, AC-5, AC-6 and
  the `stop` arm of AC-7.

### T-4: Qualify the backend

- **Blocked by:** T-3
- [ ] Run native success, failure, redirect, hash, subframe, title and destroy fixtures. Update only evidenced cells.

## 7. Test plan & evidence

Use a local multi-frame corpus with native attempt IDs and barriers. Inject forged and stale reports apart from real native
callbacks. Assert event order and Promise settlement separately. Do not compare two consumers of one synthetic signal list.

## 8. Review gates triggered

Public API and `WebEngine` design review. Wire protocol for new event fields. Permission model for any guard change.

## 9. Perf impact

Keep only bounded current and pending state per view in the existing queue accounting. No first-paint or throughput claim.

## 10. Open questions, blockers & unknowns

### B-1: Contract approval

- **Status:** open
- **Owner:** @0monish
- **Impact:** Blocks T-1 to T-4. @0monish approved T-5 on 2027-01-01.
- **Check:** Approve this spec, the error mapping and the stop and supersession behavior.

Decision (2027-01-01, delegated by @0monish): the first slice is `reload` and `loadFile` (T-5), because Zettlr calls them. It has no
failure listener, so the failure events wait for T-2.

### B-2: Oracle and authority inputs

- **Status:** open
- **Owner:** GH537 and GH542 owners
- **Impact:** Blocks T-1 to T-4.
- **Check:** Supply the recorded event order, frame scope and trusted same-document classification.

### B-3: Engine hook

- **Status:** open
- **Owner:** `keld-wv` owner
- **Impact:** Blocks T-2 to T-4.
- **Check:** Approve each new hook and shared schema with its live macOS backend.
