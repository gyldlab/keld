# Spec: WebContents conformance fixtures and recorded observations
- Status: draft
- Tracker: GH-537
- Owner: @0monish
- Updated: 2027-01-02
- Pin: 610f16b5f7d35429d2d050e525918cf2879da878

Program reference: GH-517. Approval is pending.
Publication: future conformance proposal; documentation only, do not merge.

## 1. Goal & non-goals

Give the next WebContents tranche independent, attributable conformance cells and fixtures.
Documented event promises, recorded event sequences and Keld authority decisions have different
oracles. The result must preserve that distinction while exposing missing and divergent behavior.

This slice owns cells and fixtures. It does not implement WebContents navigation, popup policy,
evaluation, navigation-generation replies or render-process-gone. GH459/GH538 own the facade and event vocabulary, while GH460 owns navigation policy and
GH461 owns popup policy under KEL-79. GH462 owns evaluation; GH542 and GH488 retain
separate cells.

## 2. Spec refs

- [GH537 and its Agent Brief](https://github.com/gyldlab/keld/issues/537#issuecomment-6026136530).
- [Pinned WebContents documentation](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/web-contents.md).
- [GH532 evidence rules](gh532-first-proof-evidence-rules.md).
- [GH566 corpus owner](gh566-corpus-manifest-owner.md).
- [KEL74](kel74-compat-evidence-schema.md) owns records and scoring.
- [Architecture 03](../architecture/03-security.md) and [05](../architecture/05-webview-and-native.md) govern authority and native observations.
- [GH494 packaging/comparison](gh494-two-arm-oracle-harness.md) and [GH495 recorder](gh495-lifecycle-recorder-replay.md) are draft prerequisites, not available execution evidence.
- Draft specs on main: [GH459](gh459-macos-webcontents-navigation.md), [GH538](gh538-macos-navigation-vocabulary.md), [GH462](gh462-completion-backed-evaluation.md),
  [GH488](gh488-render-process-gone.md) and [GH479](gh479-guarded-shell-broker.md). None of them is approved behavior, except the delivered GH538 T-5 slice.
- [GH538](https://github.com/gyldlab/keld/issues/538) owns the event vocabulary;
  [GH459](https://github.com/gyldlab/keld/issues/459) owns the WebContents facade;
  [GH462](https://github.com/gyldlab/keld/issues/462) owns evaluation.
- [GH460](https://github.com/gyldlab/keld/issues/460) owns guard-first navigation policy;
  [GH461](https://github.com/gyldlab/keld/issues/461) owns popup handler policy under KEL-79.
  [GH546](https://github.com/gyldlab/keld/issues/546) instead concerns concurrent IPC invoke
  credits under KEL-80 and does not own a navigation or popup decision.

FACT: Main's `webContents` has `isDestroyed`, `send`, `getURL`, `loadFile` and `reload`
(`packages/@keld/electron/src/types/browser-window.ts:40`). It emits `did-finish-load` (`packages/@keld/electron/src/browser-window.ts:1227`)
and `destroyed` (`packages/@keld/electron/src/browser-window.ts:369`). It has no `id`, `executeJavaScript` or
`setWindowOpenHandler`. A listener for another event registers without error and never runs, because the class extends
`EventEmitter` (`packages/@keld/electron/src/browser-window.ts:290`). A failed load rejects with `KELD-CORE-052`
(`crates/keld-core/src/app_session/window_router.rs:1821`) but emits no `did-fail-load`.

FACT: The window corpus already has load, reload and destroyed-read cells
(`crates/keld-compat/fixtures/window-corpus/corpus.json:241`, and lines 292 and 326). Do not duplicate them.

No production boundary change. Current source/doc inspection supplies design inputs only; no
golden, native execution, conformance record or compatibility percentage is created here.

## 3. Acceptance criteria

Each binary criterion becomes a test. Keep separate negative trials independent.

### AC-1: Pinned documented statement and status

- **Given:** a documented cell.
- **When:** Validate the recorded manifest and its mapped assertion.
- **Then:** its manifest carries the exact pinned sentence, snapshot and quote digests required by GH532; the
  mapped test asserts that statement and its declared status. A source change, fabricated quotation or
  unsupported status fails admission.
- **Negative control:**
  - **Single fault:** Corrupt one pinned quote digest.
  - **At-risk precondition:** The cell uses the exact cited sentence and its snapshot.
  - **Expected RED:** Evidence admission rejects the altered quote binding.

### AC-2: Observed-only results stay unknown

- **Given:** an observed-only cell.
- **When:** Review the committed observed result and receipt.
- **Then:** its fixture, Electron golden and receipt are committed together through GH495. Its label is
  recorded, its evidence verdict is unknown and its provenance includes the verified darwin-arm64 archive.
  Transcript agreement cannot promote it to pass.
- **Negative control:**
  - **Single fault:** Mark an uncited recorded cell as pass.
  - **At-risk precondition:** The receipt records an observed-only cell without a documented assertion.
  - **Expected RED:** The result must remain unknown.

### AC-3: Distinct navigation classes

- **Given:** navigation stimuli.
- **When:** Run the separately mapped navigation cases.
- **Then:** separate cells distinguish programmatic loadURL, page/user navigation, preventDefault veto and
  same-document navigation. Deleting or adding the wrong event makes the mapped behavioral assertion fail.
  The veto cell also loads the same destination without preventDefault. A resource refusal cannot pass that cell.
- **Negative control:**
  - **Single fault:** Conflate the in-page and top-level observations.
  - **At-risk precondition:** The fixture distinguishes same-document and top-level navigation.
  - **Expected RED:** The mapped event assertion fails.

### AC-4: Per-process navigation sequence

- **Given:** a top-level recorded load sequence.
- **When:** Compare the observed top-level load sequence.
- **Then:** comparison uses observed event names and their per-process order, with no timestamp comparison.
  Removing did-navigate fails the sequence oracle even if the other lifecycle events remain.
- **Negative control:**
  - **Single fault:** Omit did-navigate from the observed sequence.
  - **At-risk precondition:** The fixture recorded did-navigate as part of the sequence.
  - **Expected RED:** The order and membership oracle fails.

### AC-5: Popup denial has no creation event

- **Given:** popup handler denial or an unrecognized return.
- **When:** Observe the independent native and event results.
- **Then:** creation is prevented; the latter also produces its documented console-error observation. A canceled
  creation does not emit did-create-window. Tests independently observe native creation count and emitted
  events. In the same fixture, an allow control must create one native window. A Keld that creates no popups at
  all cannot pass.
- **Negative control:**
  - **Single fault:** Emit did-create-window for a canceled creation.
  - **At-risk precondition:** The fixture independently verifies that the creation was canceled.
  - **Expected RED:** The unexpected event fails the oracle.

### AC-6: Title failure and in-page payloads

- **Given:** title, load failure and in-page stimuli.
- **When:** Inspect the event payload and settlement evidence.
- **Then:** cells assert their pinned payload/settlement contracts. A test cannot substitute a successful
  promise alone for an event and its arguments.
- **Negative control:**
  - **Single fault:** Omit the load-failure event without changing settlement.
  - **At-risk precondition:** The fixture observes both the load-failure event and the completed settlement.
  - **Expected RED:** The event/payload assertion fails despite the retained settlement.

### AC-7: Denied action still runs the application hook

- **Given:** guard-denied page navigation and non-granted popup attempts with an installed hook.
- **When:** Compare the existing application hook and native-effect witnesses separately.
- **Then:** the GH460/GH461 application hook still runs exactly once, and a hook's allow cannot widen Host
  authority. A hook that requests separately authorized shell.openExternal causes exactly one observable GH479
  broker invocation; denied navigation commits zero times and the denied popup mints zero native children.
  Skipping the hook only on guard denial fails the hook-count check even while the denied-effect check remains
  green; a granted follow-up stays usable.
- **Negative control:**
  - **Single fault:** Omit the application hook only on guard denial.
  - **At-risk precondition:** The existing denied case records the hook witness independently of denied native
    effects.
  - **Expected RED:** The hook-count check fails even when the zero-effect check passes.

### AC-8: Platform-qualified evidence only

- **Given:** Windows or Linux coverage.
- **When:** Review the platform-specific result records.
- **Then:** unqualified cells remain unknown with explicit platform rows. A macOS receipt or headless stub
  cannot manufacture a pass for another native engine.
- **Negative control:**
  - **Single fault:** Substitute a macOS result for an unexecuted Windows or Linux lane.
  - **At-risk precondition:** The target engine lane is unqualified.
  - **Expected RED:** The target lane remains unknown rather than passing.

### AC-9: Recorded fixture provenance

- **Given:** a recorded cell with its committed fixture removed, renamed without rebinding, or mutated without
  an updated recording.
- **When:** Validate the committed fixture, golden and receipt bindings.
- **Then:** provenance validation fails. Independent controls and a healthy follow-up accompany each cell before
  any claimed family exit.
- **Negative control:**
  - **Single fault:** Remove the committed fixture.
  - **At-risk precondition:** The record still refers to the original fixture.
  - **Expected RED:** Provenance validation refuses the record.

## 4. Design

### 4.1 Single owners and source facts

The pinned WebContents page distinguishes user/page-initiated navigation from programmatic
loadURL and from same-document navigation. It documents in-page events for any frame, failure
events and loadURL rejection, popup handler return behavior, cancellation and title arguments.
It does not supply every total event order requested by GH537.

GH532 Rule 4 therefore governs the recorded-only rows below. A recorded ordering is useful
regression evidence while remaining unknown conformance until an approved cited contract exists.
Keep test execution status separate from the evidence verdict.

Reuse the shared GH566 corpus registration and snapshots. Do not add a second parser, duplicate
quote validator or new scorer. GH494/GH495 provide fixture format, comparator and recording;
family code supplies only stimuli and assertions. These family cells remain registered showcase
v1 cells with manifest-byte artifact digests. A GH495 differential recording is cited as supporting
provenance; its fixture-set artifact and denominator cannot substitute for this v1 corpus.
Compatibility fallback: not required for new
cells; retain existing cells and the currently adopted navigation policy.

### 4.2 Documented cell inventory

Each row may expand into several CellKeys when different observables need different oracles.
CellKeys remain the existing operation_id/oracle_id pair; do not invent report-only verdicts.

| Cell family | Fixture stimulus and independent observable | Pin location |
|---|---|---|
| Programmatic navigation | loadURL changes page without will-navigate | Event will-navigate |
| User/page navigation | An actual page action reaches the main-frame navigation hook | Event will-navigate |
| Veto | preventDefault leaves destination unloaded and prior page usable | Event will-navigate |
| Same-document navigation | Fragment/history action has no will-navigate | Event will-navigate |
| In-page event | Main and child-frame cases retain isMainFrame and URL | Event did-navigate-in-page |
| Load failure | Controlled invalid destination produces did-fail-load and rejects loadURL | did-fail-load; loadURL |
| Popup return policy | deny, allow and unrecognized return each have their own observation | setWindowOpenHandler |
| Canceled popup event | No native child and no did-create-window on canceled creation | did-create-window |
| Title | Explicit title and file-URL synthesized title preserve title/explicitSet | page-title-updated |

The shared snapshot store has no `web-contents.md` page yet; the first citing change adds it.
Citations are copied from the pinned Markdown snapshot during implementation, with exact byte
hashes and review against upstream. This table is a work inventory, not an already admitted corpus.
Do not cite mutable Chromium error tables to invent exact failure messages. Capture only the
pinned statement and stable controlled error behavior that the owning contract promises.

Use a controlled page or local test origin, not a public website whose content or network can
change. The test origin does not grant arbitrary application network authority.

### 4.3 Recorded-only inventory

| Observation | Required fixture and recorded witness | Evidence treatment |
|---|---|---|
| Top-level complete load | did-start-loading, did-start-navigation, did-navigate, dom-ready, did-frame-finish-load, did-finish-load, did-stop-loading | Exact observed sequence; unknown |
| loadURL A then B | Correlated call/resolve/reject rows for each invocation | Record actual settlement; unknown where docs are silent |
| Synchronous evaluation throw | executeJavaScript throw and exact rejection observation | Record the pin; no invented error shape |
| WebContents identity | Same view navigated through controlled documents, observed id each time | Record stability; unknown without a citation |
| window.stop | Controlled provisional load canceled by page action | Record actual arguments and order; unknown |

The pinned page does state that `did-fail-provisional-load` is "emitted when the load was cancelled
(e.g. `window.stop()` was invoked)". That emission can be a cited cell. Only its arguments and order stay recorded-only.

The list names required observations, not an asserted universal sequence. GH411 and a real
Electron run determine the admissible per-process ordering and any allowed normalization.
A synthesized Keld event sequence cannot generate its own expected golden.

All three provenance objects are required: committed input fixture, committed golden and
GH495 receipt. The receipt binds each hash and exact Electron/archive identity.
A transcript copied from an issue discussion or hand-written expected list is not a recording.

### 4.4 Keld authority cells

Use the Zettlr-style external link and a non-granted popup as two distinct cells.
Inputs include the actual guard decision, exact per-attempt application-hook call count, hook
result and requested effect. Observe the GH479 shell-broker invocation separately from the
native navigation/window effect. A broker request is not proof that an external URL opened.

First, mutate only the guard-denied path to skip the installed application hook. That must fail
the exactly-once hook witness even if no denied native effect occurred. A separate mutation
calls the hook twice and must fail the same count. Then force hook allow on a guard-denied
attempt: the denied native navigation/child must remain absent. A hook requesting a separately
authorized shell.openExternal call must produce exactly one broker invocation, including when
the guard denies navigation/popup creation. Prove a granted healthy follow-up succeeds.
Error text or inspection of a guard function is not an independent effect witness.

GH460 navigation and GH461 popup decisions are owned under KEL-79; this spec consumes only
their exact approved revisions and any governing KEL-102 permission-schema amendment. GH546's
IPC credit-window ownership is unrelated and cannot settle either policy. If either policy or
its manifest grant is not approved, the dependent cell remains blocked; no conformance green
is inferred from a proposed guard decision.

### 4.5 Platforms, failures and lifecycle

macOS arm64 is the initial actual recorder/native replay target. Windows/Linux rows remain
unknown until their own fixtures, engine identities and negative controls execute. In the GH566 manifest,
they stay outside a cell's `platforms` set until then.
BrowserWindow or WebContents wrapper existence is not proof of an engine observation.

Keep child processes and native windows bounded. Fixture teardown waits for actual close/reap
and removes its isolated data. It cannot release a retained native operation by declaring a
promise locally settled; GH462 owns that lifetime contract.

Every registered cell needs a passing mapped test on each declared platform (GH566). Until Keld
implements an observed-only behavior, that test asserts the current Keld behavior. After that, a
failed comparison fails its regression run while the KEL74 verdict remains unknown. For a documented pending implementation, GH532's expected-fail form names
its implementing ticket; a passing regression test does not make the evidence pass.
Only a reviewed behavioral implementation updates assertion, expected verdict and evidence.

Runtime seam: fixture actions cross the existing facade/native boundary; no new bridge, principal,
grant or channel is proposed. Value/error/order assertions must come from the cited owner.
Migration: additive registered cells and shared snapshots; preserve old corpus identities.

## 5. Boundaries

Future edits: keld-compat corpus fixtures/registration and family-owned mapped test targets;
shared recorder/comparator only through GH494/GH495 ownership. This draft changes one file.
Do not alter navigation policy, runtime implementations, GH542 generation cells, GH488 crash
cells, permission grants, native callback retirement, historical recordings or product scores.

## 6. Tasks

The tasks are ordered and independently reviewable.

### T-1: Reconcile exact evidence and approvals

- **Blocked by:** none

- [ ] Obtain exact spec approval and the GH494 cell format; choose nonoverlapping registered
  CellKeys with GH566. GH460/GH461 policy approvals gate T-4 only, because those tickets wait on GH537.
### T-2: Map documented navigation failure and title cases

- **Blocked by:** T-1

- [ ] Add documented navigation/failure/title cells with pinned snapshots, expected statuses
  and independent controls that expose missing behavior without changing runtime code.
### T-3: Record the observed-only fixtures

- **Blocked by:** T-2

- [ ] With the approved GH495 recorder, build and record the five observed-only fixtures on macOS arm64; bind their raw/golden
  evidence and retain unknown verdicts.
### T-4: Add existing policy and popup evidence

- **Blocked by:** T-3

- [ ] Add popup and authority cells with native effect, actual hook-call and broker-request
  witnesses, skip-hook-on-denied negative control and healthy follow-ups; consume the adopted
  GH460/GH461 guard/application policy without changing it.
### T-5: Validate and report exact platform coverage

- **Blocked by:** T-4

- [ ] Run shared admission/receipt checks, publish exact platform coverage and hand pending
  behavior to its implementing ticket. Windows/Linux remain unknown until separately qualified.

## 7. Test plan & evidence

| AC | Test and independent falsifier |
|---|---|
| 1 | Pinned snapshot/quote admission; corrupt quote, digest or expected status |
| 2 | Real recording provenance; mark an uncited recorded cell pass |
| 3 | Four distinct stimuli; emit will-navigate on loadURL, ignore veto, or conflate in-page |
| 4 | Native observed sequence; delete did-navigate or swap two per-process rows |
| 5 | Native window census plus events; allow invalid handler output or emit canceled child |
| 6 | Check title payload and load-failure event and settlement. Require the exact `did-navigate-in-page` URL and `isMainFrame` in both frame cases. Delete the load-failure event without changing settlement, or flip only the child-frame flag; each fault must fail. |
| 7 | Skip app hook only when Host guard denies: exactly-one-hook and one allowed broker request must fail independently of zero denied native effects; double-invoke and force-hook-allow mutations; healthy granted follow-up |
| 8 | Exact platform records; copy macOS result onto an unexecuted Windows/Linux lane |
| 9 | Fixture/golden/receipt hash join; remove input, mutate one byte or substitute another cell |

No native, recorder or test execution occurred here. Per-process order uses handshakes and
sequence numbers. Native failure stimuli must be deterministic and independent of internet state.

## 8. Review gates triggered

Documentation publication: none. Future conformance implementation requires human approval,
shared owner/recorder prerequisites and native platform acceptance. Any change to navigation or
permission policy belongs to its existing owner and separate public API/permission review.
No new dependency or wire change is proposed.

## 9. Perf impact

No production cost change or measurement claim. Record fixture process/window counts, cleanup
completion, output size and elapsed time during qualification. A slower oracle does not justify
dropping a required event, using a timestamp tolerance or converting unknown to pass.

## 10. Open questions, blockers & unknowns

The following questions block implementation.

- GH411 receipt and approved GH494/GH495 recorder are prerequisites for recorded cells.
- Exact recorded sequences, message details and native macOS evidence are not yet available.
- Confirm each implementing ticket before admitting cells. Authority cells also need the adopted
  navigation and popup policy revisions.
- Additional engine qualification is future work; Windows/Linux unknown is explicit.
