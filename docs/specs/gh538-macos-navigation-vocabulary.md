# Spec: Full macOS navigation event vocabulary

- Status: draft
- Tracker: GH-538
- Owner: @0monish (approval pending)
- Updated: 2026-11-06
- Pin: 0eb3ce203187f35c5276a4237189c906a5220d5a

Linear: GH-538 (#517)
Publication: grouped future implementation pack; docs only, do not merge.

## 1. Goal & non-goals

Synthesize Electron's full navigation vocabulary from correlated engine-neutral signals while keeping one host
navigation-authority mint and one load-completion owner.

Non-goals: Navigation policy, new-window admission, other platforms and another IPC or navigation-generation system are excluded.

## 2. Spec refs

- [Owning issue GH-538](https://github.com/gyldlab/keld/issues/538) and its latest public owner decisions.
- [Architecture 05](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/05-webview-and-native.md): native ownership, engine boundary and capability separation.
- [Engine and native events](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/crates/keld-wv/src/engine.rs).
- [macOS navigation adapter](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/crates/keld-wv/src/wkwebview/mod.rs).
- [Engine method rules](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/crates/keld-wv/AGENTS.md).
- [Electron webContents events](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/web-contents.md).
- [Navigation owner issue](https://github.com/gyldlab/keld/issues/538).
- [Authority ordering correction](https://github.com/gyldlab/keld/issues/459#issuecomment-6371834142).

Verified baseline at `7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060`: selected-original navigation already has correlated native facts
and [facade finish dispatch](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/packages/@keld/electron/src/browser-window.ts#L1159-L1177),
plus current getURL/destroyed behavior. These are not the complete GH538 event vocabulary or GH537 qualification. The issue
assigns DOMContentLoaded and same-document reporting to the app world; those reports are informational and
cannot establish trusted navigation authority.

All proposed API, schema, ownership and permission changes below are future contracts. This documentation PR changes no runtime
boundary and approves none of those changes.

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

### 4.6 Evidence and implementation admission

Use the cited immutable source and re-read live owner claims before implementation. A public issue receipt is reported evidence,
not a test run performed by this drafting session. Reuse current owners and generated contracts; approval of this draft must not
silently approve an upstream draft dependency. Keep each unavailable native or policy prerequisite visible.

## 5. Boundaries

Future implementation stays in the macOS engine adapter, current host navigation owner and compatibility WebContents facade. Do
not change navigation guard semantics, invent a second transport or enable unsupported platform no-ops.

This publication changes only `docs/specs/gh538-macos-navigation-vocabulary.md` and grouped-PR/issue metadata. Shared policies,
architecture, generated schemas, code and unrelated work remain with their existing owners.

## 6. Tasks

### T-1: Pin the evidence and owner decisions

- **Blocked by:** none

- [ ] Pin GH537 oracle signatures/order and GH542 trusted classification contract; record per-event pending cells.


### T-2: Implement the first bounded slice

- **Blocked by:** T-1

- [ ] Extend existing correlated native observations and shared completion/state consumption for the missing signals, with
old-attempt negative controls. Preserve the existing selected finish path without duplicate dispatch.


### T-3: Complete the specified behaviors

- **Blocked by:** T-2

- [ ] Add constrained app-world DOM/same-document reporting and loadFile/reload/stop facade routing through existing guards.


### T-4: Qualify actual backend behavior

- **Blocked by:** T-3

- [ ] Run real native success/failure/redirect/hash/subframe/title/destruction fixtures and update only evidenced vocabulary
cells.

## 7. Test plan & evidence

Every AC has a distinct observable and negative mutation in section 3. Map the resulting tests and evidence rows to GH-538;
preserve pending-fail/unknown status until the actual implementing commit passes the relevant fixture.

Use a controlled multi-frame local corpus with explicit native attempt IDs and barriers. Inject forged/stale reporter messages
separately from genuine native commit callbacks. Assert event ordering and Promise settlement independently; do not compare two
implementations driven by the same synthetic signal list alone.

Documentation validation in this batch covers immutable reference/readback, all ten sections, independent controls,
source-versus-proposal wording and file limits. Runtime, native and original-app tests are planned, not executed. GitHub CI status
belongs to the exact published head; a documentation-only green run does not prove platform behavior.
The user restricted this session to GitHub. Local `just ci`, native execution, hooks and machine session closeout were not run.
Official upstream GitHub sources were used within that source restriction; no Context7 or external-machine evidence is claimed.

## 8. Review gates triggered

Public API and WebEngine design review; wire and permission owners review any actual boundary amendment. GH537/GH542 qualification
remains prerequisite.

Status remains draft. Implementation admission requires the exact owning decisions in section 10 and approval of this contract.
Draft PR publication is not that approval.

## 9. Perf impact

Retain only bounded per-view current/pending attempt state and existing queue accounting. Measure callback churn under repeated
navigation; no first-paint or throughput claim.

No numerical product performance claim is made without a reproducible pinned workload, environment and receipt.

## 10. Open questions, blockers & unknowns

The following decisions block implementation.

1. Approve complete GH537 order/error/frame mappings and stop/supersession behavior.
2. Qualify trusted native classification and app-world reporter provenance/lifetime.
3. Approve any new live-engine hook and shared schema with current owners; other engines remain unknown.

Independent review must refute or fix concrete findings on the published revision. Remaining platform qualification is an
acceptance gap, not evidence of a completed feature.
