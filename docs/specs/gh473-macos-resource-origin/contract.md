# GH473 references and acceptance

Part of: [index](index.md)
Owns: Governing references and all 15 acceptance requirements

## 2. Spec refs

- [Architecture 05 §1](../../architecture/05-webview-and-native.md): own thin native
  bindings, current Wry scaffolding, UI-thread platform ownership.
- [Architecture 03 §§1–2](../../architecture/03-security.md): Host-minted principals,
  one verified manifest, separate application and renderer authority. The current
  `web.csp` examples are **profile selectors** (`default`, `static-only`), not a
  raw-header grammar. Current runtime parsing does not implement these examples.
- [GH415 ADR](https://github.com/gyldlab/keld/issues/415#issuecomment-6395832965)
  and [independent replay](https://github.com/gyldlab/keld/issues/415#issuecomment-6396039842):
  mechanism evidence and its explicit limitations.
- [GH499 origin adaptation](https://github.com/gyldlab/keld/issues/499#issuecomment-6395844080):
  physical code paths stay separate from the proposed application resource URL.
- [GH542 draft #1192](https://github.com/gyldlab/keld/pull/1192): one checked native
  document generation, native load-attempt correlation, committed source
  qualification, revocation and distinct world credentials. This draft consumes
  that owner's proposed contract; it does not declare it approved or implemented.
- [GH552 draft #1191](https://github.com/gyldlab/keld/pull/1191), GH541/KEL-102:
  one policy loader, Host window binding and final exact-channel Guard. Channel
  parsing is not a CSP implementation. Shared-schema approval is required.
- [GH594](https://github.com/gyldlab/keld/issues/594) owns the separately planned
  closed web-capability vocabulary. Its camera/microphone-only rule must distinguish
  CSP policy metadata from capability names in the same `web` object. The narrow
  schema decision must not pull its whole next-milestone media/clipboard program
  into this MVP.
- GH484/GH467 own preload and callable exposure; GH540 owns the canonical
  decoder/transport/credits; GH470 owns the actual Electron 44.4.5 oracle;
  GH586/GH588/KEL-78 own explicit Legacy admission. No ownership is transferred.

### Evidence that decides the mechanism

| Observation | Scope and consequence |
|---|---|
| Direct Swift WKWebView file-load variants commit the original file URL but original `dia.txt` XHR fails with status 0 and empty body | A Wry defect is not established. Replacing Wry alone is not a demonstrated remedy. The exact installed WebKit denial branch remains untraced. |
| Direct custom handler: ordinary URLResponse gives exact bytes/status 0; HTTPURLResponse(200) gives exact bytes/status 200 | Response metadata is an independently isolated discriminator. Native filesystem read permission does not itself promise HTTP success semantics. |
| Original renderer and preload naturally reach `rendererReq/isFullscreen` at an honest custom URL | Standalone caller witness only: test facade/carrier, no actual Keld Guard/Bun or main reply. Original main sender check rejects that URL. |
| Public handler registration for file/http/https throws; custom registration succeeds | No supported file-subresource response interception was established. This is a bounded tested limitation, not a universal impossibility theorem. |
| Wry 0.56.1 constructs NSHTTPURLResponse from Rust status and headers, but buffers request bodies before its public callback | Response metadata is reusable; bounded ingress is not established by this callback. Qualify the native entry gate in §4.5 before selecting the adapter. |

The existing failed `loadSimulatedRequest` main-response experiment is a real WKWebView API experiment, not a simulator. It does not intercept the unchanged
relative subresource request. No further broad loader matrix is a prerequisite; reopen that direction only with a concrete supported mechanism and a falsifier.

## 3. Acceptance criteria

### AC-1: Admitted profile (R01)

- **Given:** The profile and adaptation selection for an original launch.
- **When:** The original application is launched.
- **Then:** Explicit approved Legacy/source adaptation is required; Strict and missing admission refuse this migration before the custom entry loads
- **Negative control:**
  - **Single fault:** Apply one of the existing mutations described in Expected RED, in isolation.
  - **At-risk precondition:** The profile and adaptation selection for an original launch.
  - **Expected RED:** Delete profile/adaptation admission; a previously refused launch incorrectly proceeds

### AC-2: Original renderer resource (R02)

- **Given:** The pinned original renderer, assets, and preload.
- **When:** The original renderer requests its resource.
- **Then:** Original pinned renderer/assets/preload yield actual `dia.txt` XHR 200–299, exact 95,821 bytes/hash, and a natural original caller; no injected initiating request
- **Negative control:**
  - **Single fault:** Apply one of the two R02 controls in the [delivery test plan](delivery.md#7-test-plan--evidence), in isolation.
  - **At-risk precondition:** The pinned original renderer, assets, and preload.
  - **Expected RED:** With either mutation, the observer remains alive and records no successful original `dia.txt` XHR (HTTP 200–299 with the exact byte count and hash). Status 0 still counts as an issued XHR, not a successful response. The later `rendererReq/isFullscreen` bridge request is not the success criterion for this control.

### AC-3: Committed native identity (R03)

- **Given:** A native load and its source object.
- **When:** Native commit and sender identity are observed.
- **Then:** Native committed URL and sender URL are truthful and match the admitted custom entry; original file expectation remains separately classified as changed
- **Negative control:**
  - **Single fault:** Change only one identity condition: the file-sender claim, the authority, or the source object while the URL text stays the same.
  - **At-risk precondition:** Observe native commit and sender identity for the load under test.
  - **Expected RED:** The refusal assertion fails if any of the three identity mismatches is admitted.

With the checks intact, each mismatch is refused. The valid baseline is the matching native and sender identity in Then.

### AC-4: Retained source (R04)

- **Given:** A retained source root and the admitted source bytes.
- **When:** The resource route receives a request.
- **Then:** Retained-root reads serve only admitted source bytes; outside root, escaping symlink, malformed/encoded path, nonregular file and unauthorized method yield zero forbidden bytes
- **Negative control:**
  - **Single fault:** Apply one of the existing mutations described in Expected RED, in isolation.
  - **At-risk precondition:** A retained source root and the admitted source bytes.
  - **Expected RED:** Remove one root/walker check; an independent outside marker becomes observable

### AC-5: Receiving view and authority (R05)

- **Given:** A receiving WebView and a requested authority.
- **When:** The resource would be delivered.
- **Then:** Receiving WebView/lifetime and exact requested authority agree before any delivery, including classic script, image and no-CORS fetch
- **Negative control:**
  - **Single fault:** Apply one of the existing mutations described in Expected RED, in isolation.
  - **At-risk precondition:** A receiving WebView and a requested authority.
  - **Expected RED:** Remove only native authority matching; foreign resource bytes/effects become observable under the test's deliberately independent browser-policy control

### AC-6: Window policy independence (R06)

- **Given:** Two windows and their verified policies.
- **When:** The main response is parsed.
- **Then:** One resolved, verified window CSP reaches the main response before parsing; A/B window policies remain independent
- **Negative control:**
  - **Single fault:** Apply one of the existing mutations described in Expected RED, in isolation.
  - **At-risk precondition:** Two windows and their verified policies.
  - **Expected RED:** Alter only A's manifest policy; A's physical script effect changes and B does not. Runtime derivation from `app.net` must not affect A

### AC-7: Early policy observation (R07)

- **Given:** A document-start observer and an admitted wasm route.
- **When:** The parser and wasm route are observed.
- **Then:** CSP denies parser-inline script with an observer installed at document start; the admitted wasm route is independently exercised
- **Negative control:**
  - **Single fault:** Apply one of the existing mutations described in Expected RED, in isolation.
  - **At-risk precondition:** A document-start observer and an admitted wasm route.
  - **Expected RED:** Permit inline only in the mutation; effect changes 0→1. A late/missing notification does not excuse relaxing the effect oracle

### AC-8: Document revocation (R08)

- **Given:** An admitted response held for the current document.
- **When:** Actual document revocation wins before final delivery.
- **Then:** Held response admitted for a current document yields no bytes after actual document revocation wins final delivery
- **Negative control:**
  - **Single fault:** Apply one of the existing mutations described in Expected RED, in isolation.
  - **At-risk precondition:** An admitted response held for the current document.
  - **Expected RED:** Remove final live-document check; stale bytes become observable. A fixture counter is not actual GH542 acceptance

### AC-9: Initial load without IPC authority (R09)

- **Given:** An initial native load before document commit.
- **When:** Initial loading and an early bridge request occur.
- **Then:** Initial resource loading works before commit without minting IPC authority; early unqualified bridge requests remain refused
- **Negative control:**
  - **Single fault:** Apply one of the existing mutations described in Expected RED, in isolation.
  - **At-risk precondition:** An initial native load before document commit.
  - **Expected RED:** Treat source bytes or pending native load as a committed document; premature Host/Bun effect fails

### AC-10: Native task retirement (R10)

- **Given:** A charged request and its native task.
- **When:** Cancellation or destruction retires the task.
- **Then:** Cancellation/destruction releases request/body reservations exactly once; no response to stopped/reused native task or replacement document
- **Negative control:**
  - **Single fault:** Apply one of the existing mutations described in Expected RED, in isolation.
  - **At-risk precondition:** A charged request and its native task.
  - **Expected RED:** Retain/double-release a charged response or reuse a stopped task; bounded-state/canary oracle fails

### AC-11: Bun restart (R11)

- **Given:** A surviving native document and a Bun restart.
- **When:** Bun restarts.
- **Then:** Bun restart alone preserves the surviving native document/resource identity while old role-bound IPC remains retired
- **Negative control:**
  - **Single fault:** Apply one of the existing mutations described in Expected RED, in isolation.
  - **At-risk precondition:** A surviving native document and a Bun restart.
  - **Expected RED:** Rotate native document on Bun restart, replay an old request, or retarget its reply; preservation/revocation test fails

### AC-12: Original bridge request (R12)

- **Given:** The genuine original renderer request.
- **When:** The request reaches the canonical request path.
- **Then:** Genuine original `el:rendererReq` passes canonical decoding and final Guard, enters actual Bun once, and replies only to its live original document
- **Negative control:**
  - **Single fault:** Omit one final check at a time, as in the original R12 control.
  - **At-risk precondition:** Exercise the existing missing-grant, foreign-source, or pre-handoff revocation case for the check under test.
  - **Expected RED:** The zero-entry or zero-effect assertion fails for the affected case.

With the checks intact, each of those three cases produces zero Bun entries and effects. The valid baseline enters Bun once and replies only to its live original document.

### AC-13: Native intake (R13)

- **Given:** The actual native request entry.
- **When:** The request reaches the native entry.
- **Then:** Actual native request entry admits only GET with no body/stream and bounds URL/header conversion and aggregate request retention before Host-owned copying, stream reads or application callback admission
- **Negative control:**
  - **Single fault:** The existing one-site mutation in the [R13 negative control](#r13-negative-control).
  - **At-risk precondition:** The actual native request entry.
  - **Expected RED:** The observable in the [R13 negative control](#r13-negative-control) fails.

### AC-14: Scheme-handler registration (R14)

- **Given:** The configuration for a new WKWebView.
- **When:** The view is constructed and performs its first load.
- **Then:** Scheme-handler registration on the configuration precedes WKWebView construction, and construction precedes the first load; a real custom-resource GET succeeds through that handler
- **Negative control:**
  - **Single fault:** Apply one of the existing mutations described in Expected RED, in isolation.
  - **At-risk precondition:** The configuration for a new WKWebView.
  - **Expected RED:** Move only registration after construction while keeping it before navigation; the ordering assertion must fail and the existing view must not be credited with the later registration

### AC-15: Early response directives (R15)

- **Given:** A main document served through the selected origin.
- **When:** The candidate policy is exercised.
- **Then:** The resolved response header emits every explicit allow/deny directive in §4.6, before parsing; object, child-frame and form targets have zero forbidden delivery/effects while an admitted resource succeeds
- **Negative control:**
  - **Single fault:** The existing one-site mutation in the [R15 negative control](#r15-negative-control).
  - **At-risk precondition:** A main document served through the selected origin.
  - **Expected RED:** The observable in the [R15 negative control](#r15-negative-control) fails.

R02 is already demonstrated only in the standalone fixture. R04–R08 have partial synthetic native evidence, not a product pass. No row closes from a screenshot,
API availability, unit test, or process exit code alone. R05's request-type qualification and R12's composed product effects are still open.

### R13 negative control

Through that native entry send oversized POST/body-stream and URL/header cases; independent pre-callback copy/read/reservation counters must
remain within approved budgets, no forbidden body is read, and a subsequent valid GET succeeds. Moving the gate only into the public Wry
callback must make this test fail

### R15 negative control

Change only the corresponding directive to admit the controlled target; its independent native delivery/effect observer must change. For
forms, separately omit form-action while keeping default-src none; the test must detect the loss of the form restriction
