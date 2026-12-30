# Spec: Hidden-window presentation and qualified readiness

- Status: draft
- Tracker: GH-535
- Owner: @0monish (approval pending)
- Updated: 2026-12-30
- Pin: 0eb3ce203187f35c5276a4237189c906a5220d5a

Related tracking: #517.
Publication: grouped future implementation pack; docs only, do not merge.

## 1. Goal & non-goals

Support macOS hidden creation and an honestly qualified ready-to-show event while preserving Electron's
paintWhenInitiallyHidden:false exception and native visibility truth.

Non-goals: Windows/Linux hidden painting, performance first-paint claims and unqualified transparent-window behavior are separate.

## 2. Spec refs

- [Owning issue GH-535](https://github.com/gyldlab/keld/issues/535) and its latest public owner decisions.
- [Architecture 05](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/05-webview-and-native.md): native ownership, engine boundary and capability separation.
- [Window facade](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/packages/@keld/electron/src/browser-window.ts).
- [Managed native windows](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/crates/keld-wv/src/wkwebview/managed_windows.rs).
- [Engine rules](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/crates/keld-wv/AGENTS.md).
- [Electron ready-to-show contract](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/browser-window.md).
- [Hidden paint decision owner](https://github.com/gyldlab/keld/issues/394).
- [GH533 conformance cell owner](https://github.com/gyldlab/keld/issues/533#issuecomment-6026125554).
- [Implementation owner](https://github.com/gyldlab/keld/issues/535).

FACT: Pinned Electron docs say ready-to-show never fires when paintWhenInitiallyHidden is false. The older issue's unconditional criterion
needs this exception. Keld's engine rules distinguish navigation-finished from first paint.
FACT (current-main reconciliation): [Public BrowserWindow options/events](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/packages/@keld/electron/src/types/browser-window.ts#L1-L24)
do not declare show, paintWhenInitiallyHidden or ready-to-show. The [native constructor](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/crates/keld-wv/src/wkwebview/managed_windows.rs#L220-L231)
does not select initial visibility. The [native window test](https://github.com/gyldlab/keld/blob/7fd8c65ec2fe389db0bb9b4d4a7679d088ac6060/crates/keld-host/tests/no_flag/macos/facade_window.rs#L633-L675)
observes visible construction, not absence throughout construction. GH-394 and GH-533 remain open.
Neither load completion nor requested visibility establishes compositing.

All proposed API, schema, ownership and permission changes below are future contracts. This documentation PR changes no runtime
boundary and approves none of those changes.

## 3. Acceptance criteria

### AC-1: Hidden creation before explicit show

- **Given:** The window is configured with show:false.
- **When:** The native window is built and navigates.
- **Then:** The window server observes it as hidden until an explicit show.
- **Negative control:**
  - **Single fault:** Order the window front during construction and then hide it afterward.
  - **At-risk precondition:** The test can observe native visibility throughout hidden construction.
  - **Expected RED:** The check fails if the window is visible before the explicit show.

### AC-2: Disabled hidden painting suppresses readiness

- **Given:** The window starts hidden with paintWhenInitiallyHidden:false. Attach a counting listener before navigation.
- **When:** Finish the hidden load. Explicitly show the same window, process the later source and navigation checkpoints, and
  then destroy the window.
- **Then:** The lifetime ready-to-show count is zero, including after explicit show and later navigation.
- **Negative control:**
  - **Single fault:** Emit readiness unconditionally from load-finished. In a separate trial, emit it only after explicit show.
  - **At-risk precondition:** A persistent listener observes the same window from before load through destruction. The fixture
    observes the relevant checkpoints rather than ending at load-finished.
  - **Expected RED:** The listener sees any ready-to-show event.

### AC-3: First qualified readiness and no duplicate

- **Given:** Two hidden windows in the same process, with the approved readiness source and default hidden painting.
- **When:** Each window receives its first valid readiness observation before it is shown.
- **Then:** Each window emits ready-to-show once and does not emit it again in its lifetime.
- **Negative control:**
  - **Single fault:** In separate trials, suppress the first event, use one process-wide once flag, or reset the flag on navigation.
  - **At-risk precondition:** Persistent listeners count each window's events. Drive each first valid observation, then navigate
    the first window and drive a fresh valid observation for its current document.
  - **Expected RED:** The check fails if either window misses its first event or emits more than one event.

### AC-4: Native visibility after listener show

- **Given:** A Zettlr-style listener that calls show from ready-to-show.
- **When:** The qualified event fires.
- **Then:** Native visibility changes through the existing UI owner and is observed, not assumed.
- **Negative control:**
  - **Single fault:** Update the mirror immediately without applying native show.
  - **At-risk precondition:** The qualified event reaches the listener, which calls show.
  - **Expected RED:** The check fails if the mirror reports visibility but the native window remains hidden.

### AC-5: Invalid reporter cannot emit readiness

- **Given:** A stale, duplicate or foreign-document reporter event.
- **When:** It arrives.
- **Then:** It cannot emit readiness for a new window/document or mint navigation authority.
- **Negative control:**
  - **Single fault:** Accept a renderer-supplied window or generation field as authoritative.
  - **At-risk precondition:** The existing invalid-event case reaches the readiness check.
  - **Expected RED:** The check fails if the event emits readiness for a new window/document or mints navigation authority.

### AC-6: Record fallback timing divergence

- **Given:** A selected load-finished fallback.
- **When:** Evidence is published.
- **Then:** The cell explicitly records its timing divergence and does not claim first composited frame parity.
- **Negative control:**
  - **Single fault:** Label a load-finished or double-rAF proxy as measured composited paint.
  - **At-risk precondition:** The evidence row claims timing for a load-finished or double-rAF proxy.
  - **Expected RED:** The evidence check fails if that proxy is labeled measured composited paint.

## 4. Design

### 4.1 Separate readiness from visibility

Hidden construction must avoid ordering the native window front at any intermediate stage. show() delegates to the existing UI
window owner. Native observation drives the mirror. ready-to-show is one readiness notification, not a command to show and not a
navigation-generation mint.

### 4.2 Qualified source gate

GH394 selects the supported mechanism: a constrained reporter or a documented navigation-finished divergence. A double
requestAnimationFrame callback demonstrates rendering opportunities, not a composited frame or physical display. Do not claim
parity or implement an unconditional fake event while that choice remains unqualified.

### 4.3 Conditional lifetime

Capture show and paintWhenInitiallyHidden at construction. The once flag belongs to the host-owned window identity and survives
navigation. It is not a process-global or JS-object-local counter. paintWhenInitiallyHidden:false disables the readiness event.
Caller-initiated show before readiness must not be prohibited; the event need not precede an explicit early show.

### 4.4 Trust and cleanup

A reporter is bound by the existing host-created source/window/document record; payload fields cannot self-authorize. Validate
current lifetime before dispatch. Remove callbacks/scripts with their existing owner on destruction; stale events are harmless. No
bridge capability or user-grant policy is widened to manufacture the event.

### 4.5 Migration and evidence

Add only the chosen source and its consumer together. Use GH533's existing readiness and show/hide cells. The runner checks their
expected statuses. A cited, mapped cell pending this implementation keeps expected `fail` with `implementing_ticket: GH-535`
(feature F02-T9).
Its mapped test asserts today's behavior and passes. Use `unknown` for uncited, observed-only or unrun coverage without a mapped
pending expectation. Record a qualified load-finished fallback as a timing divergence, not first-paint parity.

Record the correction to the older unconditional issue text in the implementing handoff. Do not rewrite historical observations.

### 4.6 Evidence and implementation admission

Use the cited immutable source and re-read live owner claims before implementation. A public issue receipt is reported evidence,
not a test run performed by this drafting session. Reuse current owners and generated contracts; approval of this draft must not
silently approve an upstream draft dependency. Keep each unavailable native or policy prerequisite visible.

## 5. Boundaries

Future implementation spans BrowserWindow capture, existing native visibility owner and the qualified readiness reporter. Do not
alter performance metric definitions or claim other engines share macOS hidden-paint behavior.

This publication changes only `docs/specs/gh535-hidden-window-readiness.md` and grouped-PR/issue metadata. Shared policies,
architecture, generated schemas, code and unrelated work remain with their existing owners.

## 6. Tasks

Ordered, each independently reviewable.

### T-1: Resolve and qualify the readiness source

- **Blocked by:** none
- [ ] Resolve GH394 with exact source/OS qualification and approve the conditional readiness contract. Confirm GH533 supplies
  the readiness and show/hide cells and their runner assertions before their implementation tasks start.

### T-2: Hidden native construction and observed visibility

- **Blocked by:** T-1
- [ ] Implement hidden native construction and observed show/hide through the existing window owner, with a no-flash negative
  control.

### T-3: Readiness wiring and lifetime

- **Blocked by:** T-2
- [ ] Wire the approved readiness source, once-per-window lifetime and false-option exception with stale-source tests.

### T-4: Native and original-app fixtures

- **Blocked by:** T-3
- [ ] Run native window-server and original Zettlr-style startup fixtures; publish parity/divergence rows separately from paint
  metrics.

## 7. Test plan & evidence

Every AC has a distinct observable and negative mutation in section 3. Map the resulting tests and evidence rows to GH-535;
preserve pending-fail/unknown status until the actual implementing commit passes the relevant fixture.

Observe native visibility continuously across construction, not just after a test pause. Use explicit source callbacks and
destruction barriers; cover early explicit show, repeated navigation and false-option suppression. Device/OS-qualified evidence is
mandatory for a hidden-paint claim.

For AC-3, attach a persistent counting listener to each of two hidden windows in the same process. Keep both windows hidden.
Drive the qualified source for the first window and verify counts of one and zero. Drive it for the second window and verify
one event for each window. Navigate the first window and drive a fresh valid observation for its current document. Verify both
counts remain one after that observation is processed.

For AC-2, keep the counting listener attached through load, explicit show, processed later checkpoints and destruction. Compare
with AC-3's enabled control. Use completion barriers, not a fixed observation sleep.

Check the GH533 cells through the existing runner. In separate trials, remove the pending cell's implementing key or relabel a
cited, mapped pending cell as unknown. Each trial fails the status or owner check.

Documentation validation in this batch covers immutable reference/readback, all ten sections, independent controls,
source-versus-proposal wording and file limits. Runtime, native and original-app tests are planned, not executed. GitHub CI status
belongs to the exact published head; a documentation-only green run does not prove platform behavior.
The user restricted this session to GitHub. Local `just ci`, native execution, hooks and machine session closeout were not run.
Official upstream GitHub sources were used within that source restriction; no Context7 or external-machine evidence is claimed.

## 8. Review gates triggered

Public API and GH394 source decision; permission/wire review only for a concrete changed reporter boundary. No implicit approval
to add a trusted bridge capability.

Status remains draft. Implementation admission requires the exact owning decisions in section 10 and approval of this contract.
Draft PR publication is not that approval.

## 9. Perf impact

Any injected reporter may affect startup. Measure it in a separately registered hidden-window workload; keep navigation completion
and compositor/paint claims distinct.

No numerical product performance claim is made without a reproducible pinned workload, environment and receipt.

## 10. Open questions, blockers & unknowns

Independent review must refute or fix concrete findings on the published revision. Remaining platform qualification is an
acceptance gap, not evidence of a completed feature.

### Q-1: Readiness source and divergence wording

Select and qualify the GH394 source and its exact divergence wording.

### Q-2: Callback lifetime and source binding

Approve callback lifetime and authenticated source binding for that mechanism.

### Q-3: Native hidden-creation evidence

Confirm native hidden creation causes no temporary visible window before assigning a supported row.
