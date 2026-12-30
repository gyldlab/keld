# Spec: Synchronous file dialogs and native error and trust-dialog extensions

- Status: draft
- Tracker: GH-561
- Owner: @0monish (specification coordination, approval pending)
- Updated: 2026-12-15
- Pin: 0eb3ce203187f35c5276a4237189c906a5220d5a

Publication: grouped future implementation pack; docs only, do not merge.

## 1. Goal & non-goals

Extend the existing GH478 dialog broker with synchronous open/save result shapes, directory creation controls, startup error
display and a separately authorized certificate-trust dialog. Preserve the current guard, parent identity, cancellation and
native-custody owners.

Non-goals: Do not reimplement GH478 asynchronous dialogs, GH564 message-box sync behavior or GH527 transport. No Strict user-intent path
grants, Mac App Store bookmarks, arbitrary filesystem writes, automatic certificate trust, new modal pump or
application-specific code. The first qualified platform is macOS.

## 2. Spec refs

- [Owning issue](https://github.com/gyldlab/keld/issues/561)
- [Existing broker specification](https://github.com/gyldlab/keld/blob/1063610e163cd97093084a5c1dc47b87939c04a3/docs/specs/gh478-guarded-macos-dialog-broker.md)
- [Historical scoped native owner](https://github.com/gyldlab/keld/issues/478#issuecomment-6681875758)
- [Current GH478 proposal (#1161)](https://github.com/gyldlab/keld/blob/2ba786fbbea93c722ef5355bdddc6b8465b19a3b/docs/specs/gh478-guarded-macos-dialog-broker/index.md)
- [Shared blocking transport](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/specs/gh527-worker-owned-blocking-call-transport.md)
- [Architecture 03](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/03-security.md)
- [Architecture 05](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/05-webview-and-native.md)
- [Pinned Open contract](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/dialog.md#L59)
- [Pinned Save contract](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/dialog.md#L226)
- [Pinned certificate dialog contract](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/dialog.md#L429)
- [Pinned facade argument handling](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/lib/browser/api/dialog.ts)
- [Pinned native sync-dialog binding](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/api/electron_api_dialog.cc#L72-L76)
- [Pinned macOS Save cancellation](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/ui/file_dialog_mac.mm#L447-L459)
- [Pinned macOS certificate completion](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/ui/certificate_trust_mac.mm#L70-L79)
- [Zettlr directory caller](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/windows/dialog/ask-directory.ts)
- [Zettlr save caller](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/windows/dialog/save-dialog.ts)

FACT (E-1): The pinned Electron document specifies undefined for Open Cancel and an empty string for Save Cancel. The
pinned macOS Save implementation returns an empty optional on Cancel. The JS binding returns a value only for a present path.
The certificate promise resolves in the native did-end callback. The same document says it resolves when shown.

INFERRED: The macOS Save source implies undefined on Cancel. B-1 keeps the conflicting exact value open until a runtime
oracle and owner decision. B-4 keeps the certificate completion decision open. Do not import the asynchronous Save result shape.

FACT: The scoped GH478 proposal admits openDirectory but leaves createDirectory unsupported. Zettlr's pinned async caller
uses both. The existing GH478 native work remains separately owned.

At current main `bb54f367001bf5d21de6a58f360cfa0b4afc6dd1`, [async Open/Save and sync MessageBox](https://github.com/gyldlab/keld/blob/bb54f367001bf5d21de6a58f360cfa0b4afc6dd1/packages/@keld/electron/src/dialog.ts#L81-L201)
are exposed, while sync Open/Save and ErrorBox still refuse. [Open normalization](https://github.com/gyldlab/keld/blob/bb54f367001bf5d21de6a58f360cfa0b4afc6dd1/packages/@keld/electron/src/file-dialog-options.ts#L263-L284) and [native setup](https://github.com/gyldlab/keld/blob/bb54f367001bf5d21de6a58f360cfa0b4afc6dd1/crates/keld-native/src/dialog/macos_file.rs#L350-L368)
already carry both macOS file/folder choices; createDirectory is still unsupported. Reuse these foundations; actual mixed-panel selection and synchronous/remaining-option qualification are not established by source alone.

All proposed API, schema, ownership and permission changes below are future contracts.
This documentation PR changes no runtime boundary and approves none of those changes.

## 3. Acceptance criteria

### AC-1: Synchronous Open result

- **Given:** A current caller is admitted under the legacy profile.
- **When:** Call `showOpenDialogSync` for one selected path, multiple selected paths, and native Cancel in separate runs.
- **Then:** Selection returns the chosen paths as `string[]` immediately. Native Cancel returns `undefined`.
- **Negative control:**
  - **Single fault:** Return a Promise instead of the immediate selection result.
  - **At-risk precondition:** An admitted call completes with a real selection.
  - **Expected RED:** The immediate array assertion fails without awaiting a value.

As a separate control, substitute the async `{canceled,filePaths}` object. The same assertion must fail.

### AC-2: Synchronous Save result and file preservation

- **Given:** The source-faithful macOS proposal and the separately verified pinned runtime oracle in B-1.
- **When:** Select a target with `showSaveDialogSync`. Use native Cancel in a separate run.
- **Then:** Selection returns its path immediately. Native Cancel returns `undefined` under this proposal. Selection alone does not create or truncate the target.
- **Negative control:**
  - **Single fault:** Return the unselected alternate Cancel value.
  - **At-risk precondition:** The native Save panel reports cancellation.
  - **Expected RED:** The exact-value assertion fails.

An approval choosing the documented empty-string contract must record the divergence and amend AC-2. Test an async-shaped result independently. Also test creation or truncation of the selected sentinel before an app write. The immediate shape and filesystem assertions must fail in their respective cases.

### AC-3: Native directory creation

- **Given:** A macOS request includes `openDirectory` and `createDirectory` under the shared option contract in B-2.
- **When:** Create and select a fixture directory in the actual native panel through each entry point.
- **Then:** Each async and sync result names the directory that the panel created and selected.
- **Negative control:**
  - **Single fault:** Ignore `createDirectory` in the shared option handling.
  - **At-risk precondition:** The fixture needs the native create action before it can select the new directory.
  - **Expected RED:** The test cannot observe the native create action and the resulting selected path.

As a separate control, an out-of-panel directory creation must fail the native action assertion even if the path exists.

### AC-4: Mixed macOS selection

- **Given:** A macOS panel admits both `openFile` and `openDirectory`.
- **When:** Select each kind separately and both together where multiselection is admitted.
- **Then:** Both kinds remain selectable. Result order matches the native selection.
- **Negative control:**
  - **Single fault:** Apply Windows/Linux directory precedence to the macOS panel.
  - **At-risk precondition:** Both options are enabled and the fixture selects an ordinary file.
  - **Expected RED:** The ordinary-file case cannot return the selected file.

### AC-5: Refusal before native effects

- **Given:** Separate requests represent denied authority, a wrong role, a stale or recycled parent, and unsupported Strict path return.
- **When:** Deliver each request to the Host. Submit an admitted request separately.
- **Then:** Each invalid request gets a typed refusal before panel or capability creation. The admitted request succeeds.
- **Negative control:**
  - **Single fault:** Use a stale public WindowId without its owner generation. In a separate trial, omit the final shared guard.
  - **At-risk precondition:** The stale and current parents have the same public WindowId. The separate guard trial reaches the final shared guard with a request that it must refuse.
  - **Expected RED:** The native allocation or parent-identity assertion fails.

Check the final shared guard separately. A changed admission result must not be hidden by a later failure to present the panel.

### AC-6: Native retirement and synchronous settlement

- **Given:** A synchronous call is parked in a real native panel.
- **When:** Exercise timeout, cancellation, and role retirement in independent cases.
- **Then:** GH478 panel retirement and quiescence, and GH527 settlement, all occur under their separately approved bounds. Late callbacks do not complete a successor call.
- **Negative control:**
  - **Single fault:** Settle the caller exception without retiring the panel.
  - **At-risk precondition:** The panel is visible at the cancellation barrier.
  - **Expected RED:** The native handle or healthy-follow-up assertion fails even though the caller settled.

### AC-7: Eligible startup error display

- **Given:** B-3 approves a pre-Ready route and the caller is current and eligible.
- **When:** Call `showErrorBox(title,content)` before Ready.
- **Then:** A real modal error displays both supplied values. Do not quit, fabricate Ready, or bypass startup policy.
- **Negative control:**
  - **Single fault:** Refuse solely because public Ready is false.
  - **At-risk precondition:** The caller satisfies the approved startup prerequisites before Ready.
  - **Expected RED:** The startup fixture observes no native error panel.

Test a return without native presentation independently. A separate unauthorized caller must still cause zero panels.

### AC-8: No certificate authority by default

- **Given:** The selected contract does not expressly authorize a certificate trust dialog.
- **When:** Call `showCertificateTrustDialog`, including with a general dialog grant.
- **Then:** Return a typed unsupported or denied result before UI or trust-store mutation. A general dialog grant does not authorize certificate installation.
- **Negative control:**
  - **Single fault:** Treat the request as an ordinary message dialog that returns success.
  - **At-risk precondition:** The caller has ordinary dialog authority but no certificate-specific authority.
  - **Expected RED:** The certificate-specific refusal or no-effect assertion fails.

### AC-9: Decline and certificate dialog completion

- **Given:** B-4 approves the macOS certificate-display profile and records its pinned runtime oracle.
- **When:** Present the native trust dialog and decline it.
- **Then:** The `Promise<void>` stays pending until the qualified did-end completion. No certificate becomes trusted.
- **Negative control:**
  - **Single fault:** Resolve the promise when the dialog is merely queued or shown.
  - **At-risk precondition:** The native dialog has not ended at the pre-dismissal barrier.
  - **Expected RED:** The promise is already settled at that barrier.

As a separate control, treating dismissal as consent must fail the trust-store observation. Do not use a real user trust store.

### AC-10: Original consumers share the option contract

- **Given:** Use the unmodified pinned Zettlr async directory and save helpers and separate synchronous oracle fixtures.
- **When:** Run their supported option sets with real selection and cancellation.
- **Then:** The original callers receive the correct results. Record an explicit disposition for unsupported cross-platform options.
- **Negative control:**
  - **Single fault:** Add `createDirectory` only to the sync adapter and keep the async path unchanged.
  - **At-risk precondition:** The original async directory helper requests the newly supported option.
  - **Expected RED:** The original Zettlr directory action fails.

## 4. Design

### D-1: One native operation owner

GH478 owns dialog nonce, guarded channel, role/window validation, admission capacity, UI command, original/cancel correlations
and native retirement. GH527 owns the one blocking-call transport. Add thin synchronous result adapters over the same Open/Save
operations; do not add synchronous native duplicates or route through sendSync. Returned paths remain data, not grant tokens.

### D-2: Exact shapes and options

Open success is string[] and Cancel undefined. For Save, the source-backed macOS proposal is string | undefined:
file_dialog_mac.mm returns {} on Cancel, and electron_api_dialog.cc calls args->Return only for a present path. Pinned dialog.md
instead says empty string. Preserve both references. T-1 must run the actual pinned build and bind the selected
contract/divergence before implementation approval. Never normalize the conflict silently. Preserve omission versus explicit
undefined, defaults, filters and array order through the facade oracle. Add createDirectory through the shared parser/native
property, preserving already-admitted openDirectory and combined openFile behavior. Selection is not permission to
create/truncate a save file.

### D-3: Sync return and cancellation

Use callBlocking only where GH527 is qualified; source facts apply before return, user callbacks after the parked continuation.
Timeout/abandon is not native cancellation. Consume GH478's existing Cancel-on-new-correlation/tombstone/physical-retirement
design and its separately approved bounds. Original reply, Cancel acknowledgement, native quiescence and healthy-next-call are
four distinct observables; none substitutes for another. No second UI loop, sleep synchronization or retry of possibly executed
work.

### D-4: Early showErrorBox

Electron documents availability before app Ready. Existing normal broker readiness alone cannot satisfy this. The
Core/GH446/native owners must approve one early authenticated route using captured startup policy and the same native
error-display owner. State the earliest admissible boot phase, no-window behavior, return/blocking semantics and cleanup under
startup failure before enabling it. No unauthenticated emergency channel or global guard bypass. Preserve any existing lifecycle
do-not-quit handler contract; this API reports an error, it does not decide process termination.

### D-5: Certificate trust is a separate authority

A trust dialog can offer certificate import/trust and is materially different from ordinary message display. Preserve typed
unsupported until the security/native owners approve the exact consent, certificate validation, allowed store/scope and request
admission, including whether a new capability is needed. Do not allocate a permission here or silently reuse dialog. On future
qualification, the Host invokes native UI; app-supplied certificate data never directly changes trust. Resolve only at the
source-qualified milestone and do not equate showing/closing a dialog with successful trust installation.

### D-6: OS and source distinctions

Mac first. Electron labels createDirectory as macOS; Windows/Linux mixed-file/directory behavior differs. The certificate
method's macOS implementation resolves its promise in panelDidEnd, after native dismissal; this is distinct from the docs' shown
wording. Prefer that source-faithful completion proposal and qualify it with the actual pinned oracle. Windows ignores
message/window options and needs its own receipt. showErrorBox on Linux before Ready is documented stderr-only, a separate lane.
No unsupported platform returns a successful Cancel or empty path as a placeholder.

### D-7: Migration, memory and reuse

Extend the existing generated option/request families only through their owners; retain current tag/field compatibility and
error allocation rules. Existing request/reply/path/active-operation bounds apply; new certificate bytes and option fields need
explicit aggregate caps before approval. Preserve immutable user input through presentation, capture parent/role at admission,
and release callback/handle custody exactly once. Migrate async/sync facade consumers and conformance cells with the shared
option change.

## 5. Boundaries

Future edits belong to GH478 native/Core/API/Electron owners with separate coordinated implementation claims; GH527, GH531 and
GH446 retain transport, parent and startup authority. Publication touches only this spec and issue/PR metadata. Existing
PR1306/1308 and #478 claim6681875758, private candidates and native validation remain untouched.

## 6. Tasks

### T-1: Verify references and record decisions

- **Blocked by:** none
- Record per-method results, platform options and pinned runtime observations. Reconcile the current GH478/GH527 dependencies.
- Prepare the early ErrorBox and certificate-specific decisions for the existing owners. Keep the planned tests pending until executed.

### T-2: Deliver shared Open/Save behavior

- **Blocked by:** T-1, B-1, B-2
- Add sync Open and Save over the shared broker. Add the shared `createDirectory` option.
- Preserve the existing async consumers and the separate Cancel results. Run AC-1 through AC-6.

### T-3: Deliver only approved display subsets

- **Blocked by:** T-1
- The early ErrorBox subset waits for B-3. The certificate subset waits for the separate B-4 decision.
- Use the existing native lifetime and guard owners. Preserve typed refusal for unsupported operations. Run AC-7 and AC-8.
- Run AC-9 only for the authorized profile. A decision to keep it unsupported does not qualify certificate display.

### T-4: Record native and original-consumer evidence

- **Blocked by:** T-2
- Run the macOS selection, cancellation, modal retirement and healthy follow-up fixtures for the admitted methods.
- Run the original Zettlr helpers for AC-10. Qualify a T-3 subset only after that approved implementation lands.
- Record the exact source revision and OS evidence before any conformance cell passes.

## 7. Test plan & evidence

AC-1 through AC-4 compare immediate values and real panel behavior against the pinned reference. AC-5 observes zero native effects on denied admission. AC-6 uses deterministic before and after presentation barriers, a native handle census, and a subsequent real call.

AC-7 covers the actual pre-Ready phase separately from ordinary post-Ready panels. AC-8 and AC-9 keep display, consent and trust-store effects independent. Use disposable test certificates and stores for future qualification. AC-10 exercises the original async callers and separate sync oracles.

Record the source commit, pinned reference, exact platform and runtime, and raw receipt for every claimed result. The original drafting pass used GitHub sources only. It did not run local CI, hooks, native applications, or product tests. Documentation validation cannot qualify a platform.

### E-1: Pinned source comparison only

- **Run:** Read the three native source files and the dialog API document linked in section 2.
- **n:** One pinned Electron source revision. Zero runtime runs.
- **Environment:** Immutable GitHub sources at `694f45852a0f1726cd23bfd379854de489cccb65`, read on 2026-12-15 UTC.
- **Limits:** Static source cannot settle native Cancel, dialog completion timing, or product behavior. The pinned runtime and native qualification remain open.

## 8. Review gates triggered

Future public API, permission model and wire protocol; GH478/GH527/GH446 owner alignment. Certificate authority requires
explicit security disposition. Any newly needed native FFI needs an exact nearest-owner unsafe allowance and independent review.
No dependency is introduced.

Status remains draft. Implementation requires the section 10 decisions and approval of the exact contract.
Draft publication does not approve an upstream dependency or change a parked implementation schedule.

## 9. Perf impact

Measure synchronous park duration, native operation/cancel latency, aggregate request/reply retention and actual handle
retirement. Reuse existing capacity and deadlines; neither this draft nor a typed caller timeout authorizes widening them.

## 10. Open questions, blockers & unknowns

### B-1: Save cancellation and shared transport contract

- **Status:** open
- **Owner:** GH-561 spec owner with the GH478 broker and GH527 transport owners.
- **Impact:** Blocks the synchronous product contract and implementation in T-2. Source inspection does not settle the Save Cancel value.
- **Check:** Capture the actual pinned macOS Electron Cancel result, then record the approved exact value or divergence and the current GH478/GH527 profile composition.

### B-2: Shared directory options and platform behavior

- **Status:** open
- **Owner:** GH-561 spec owner with the GH478 dialog owner and the affected backend owners.
- **Impact:** Blocks the shared option contract in T-2. The macOS proposal does not qualify Windows or Linux behavior.
- **Check:** Record reference native observations and the approved option and error matrix. Qualify the product behavior separately in T-4.

### B-3: Authenticated ErrorBox startup route

- **Status:** open
- **Owner:** Core, GH446 and the native error-display owner.
- **Impact:** Blocks enabling the early ErrorBox subset in T-3.
- **Check:** Record the approved earliest startup phase, no-window behavior, return or blocking contract, and startup-failure cleanup. Use the captured startup policy.

### B-4: Certificate consent, scope and completion

- **Status:** open
- **Owner:** The existing security and native dialog owners.
- **Impact:** Blocks enabling the certificate subset in T-3. Ordinary dialog authority does not change this.
- **Check:** Record approved consent, validation, store scope and byte limits. Test the pinned did-end milestone against the documentation's shown wording. Otherwise retain typed unsupported.

### U-1: Product platform evidence

Independent review must refute or fix concrete findings on the published revision. No platform result or contract approval follows from this draft. The tests in section 7 are planned, not executed.
