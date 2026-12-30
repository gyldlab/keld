# Spec: Guarded clipboard promises and synchronous PNG NativeImage values

- Status: draft
- Tracker: GH-559
- Owner: @0monish (approval pending)
- Updated: 2026-11-06
- Pin: 0eb3ce203187f35c5276a4237189c906a5220d5a

Related tracking: #517.
Publication: grouped future implementation pack; docs only, do not merge.

## 1. Goal & non-goals

Implement the pinned Electron clipboard promise shapes and the synchronous PNG NativeImage subset used by draw.io. Clipboard
effects pass the existing Host guard; NativeImage conversion produces a validated local value with a pixel/dimension oracle.
Each clipboard batch is one OS commit.

Non-goals: No synchronous Electron 43 clipboard compatibility, clipboard.read/has/clear/selection, arbitrary MIME formats, file references,
raw OS formats, bookmarks, general NativeImage member family or new renderer authority. Original-app activation remains
scheduled by its existing product owner.

## 2. Spec refs

- [Owning issue](https://github.com/gyldlab/keld/issues/559)
- [Architecture 03 system literals](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/03-security.md)
- [Architecture 05 native ownership](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/05-webview-and-native.md)
- [Existing blocking transport](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/specs/gh527-worker-owned-blocking-call-transport.md)
- [Clipboard contract](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/clipboard.md)
- [ClipboardItem payload contract](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/clipboard-item.md)
- [NativeImage contract](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/native-image.md)
- [NativeImage implementation](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/common/api/electron_api_native_image.cc)
- [Actual draw.io clipboard caller](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js)

Verified source and limits: The pinned draw.io clipboardAction awaits writeText/readText and constructs one ClipboardItem containing a PNG Blob and an HTML
string. NativeImage creation and toPNG occur synchronously before clipboard.write. Electron's pinned docs explicitly return
promises for clipboard methods and accept string/Blob/promise item payloads. Its CreateFromDataURL parses the MIME and routes
PNG through an image decoder; raw acceptance of corrupt bytes is not equivalent. At the original pin, main exports neither clipboard nor nativeImage.
At current main `bb54f367001bf5d21de6a58f360cfa0b4afc6dd1`, the [clipboard and nativeImage refusal surfaces and local ClipboardItem constructor](https://github.com/gyldlab/keld/blob/bb54f367001bf5d21de6a58f360cfa0b4afc6dd1/packages/@keld/electron/src/unsupported-bindings.ts#L48-L96) are exported.
These local exports establish no OS clipboard or decoded-image behavior. The separate [component trial](https://github.com/gyldlab/keld/issues/559#issuecomment-7534267636) did not satisfy AC-7; retain that acceptance gap.

All proposed API, schema, ownership and permission changes below are future contracts.
This documentation PR changes no runtime boundary and approves none of those changes.

## 3. Acceptance criteria

### AC-1: Round-trip through the operating system

- **Given:** Separate clipboard.read and clipboard.write grants.
- **When:** Await writeText for Unicode and empty-string fixtures, then call readText.
- **Then:** Both methods return promises. Each fixture round-trips through the actual OS pasteboard.
- **Negative control:**
  - **Single fault:** Return a synchronous string from readText or, in a separate trial, read the facade's cached last write instead of the clipboard.
  - **At-risk precondition:** Check each return shape before awaiting. For the cache trial, an external writer replaces the native clipboard value.
  - **Expected RED:** The promise-shape or external-writer read assertion fails independently.

### AC-2: Keep read and write grants separate

- **Given:** A role with only clipboard.write or, in a separate trial, only clipboard.read.
- **When:** Call readText and writeText under each grant.
- **Then:** The write-only role receives a typed KELD-GUARD denial on read with zero native reads. It can still write.
  The read-only role receives the corresponding typed write refusal before native commit, with zero native commits.
- **Negative control:**
  - **Single fault:** Use one combined clipboard grant or, in a separate trial, perform the grant check after native access.
  - **At-risk precondition:** Exercise both one-grant cases and count native access and commits independently.
  - **Expected RED:** The grant-denial or native access/commit assertion fails.

### AC-3: Commit both representations together

- **Given:** One ClipboardItem with an image/png Blob and a text/html string.
- **When:** The write resolves.
- **Then:** An independent native reader sees both representations from the same complete write.
- **Negative control:**
  - **Single fault:** Commit the PNG and HTML separately.
  - **At-risk precondition:** A controlled native observer can sample between the two commits in the split-write case.
  - **Expected RED:** The observer sees a partial update and the atomicity assertion fails.

### AC-4: Leave the clipboard unchanged on batch refusal

- **Given:** A seeded clipboard and a batch with a later invalid representation, unsupported MIME, rejected payload promise or a budget violation.
- **When:** Attempt the write separately for each case.
- **Then:** No part of the batch changes the seeded clipboard.
- **Negative control:**
  - **Single fault:** Write the first valid representation before validating the rest of the batch.
  - **At-risk precondition:** Put a valid first representation before the later failure. Its value differs from the seeded contents.
  - **Expected RED:** The seeded-contents assertion fails.

### AC-5: Preserve declared ClipboardItem payloads

- **Given:** String, Blob and resolving-promise payloads for admitted MIME types.
- **When:** Use ClipboardItem.types and getType, including a missing type, then pass the items to clipboard.write.
- **Then:** Keys and payload bytes match the reference shape. getType rejects for a missing type. The payload promises resolve before Host native admission.
- **Negative control:**
  - **Single fault:** Stringify the Blob or promise instead of obtaining its bytes or, in a separate trial, drop the text/html string.
  - **At-risk precondition:** The input includes distinguishable binary and HTML bytes. The expected bytes are independent of the implementation's conversion.
  - **Expected RED:** The byte/content assertion fails.

### AC-6: Return a synchronous pixel-equivalent PNG

- **Given:** A valid PNG data URL with known dimensions, transparency and pixels.
- **When:** Call createFromDataURL and toPNG.
- **Then:** Both calls return synchronously. A separate decoder observes the reference dimensions and pixels in the output.
- **Negative control:**
  - **Single fault:** Return original encoded bytes without decoding or validating them.
  - **At-risk precondition:** Run the corrupt-PNG case in AC-7 through the same constructor path as the valid fixture.
  - **Expected RED:** AC-7 fails even if the valid round-trip passes.

### AC-7: Distinguish invalid images from capacity refusal

- **Given:** Invalid base64, unsupported MIME, truncated PNG or corrupt PNG. A separate input exceeds the approved capacity limit.
- **When:** Apply the admitted invalid-image policy and exercise the capacity limit separately.
- **Then:** An admitted invalid image reports isEmpty as true and toPNG returns a zero-length Buffer. Capacity refusal is a distinct typed error.
- **Negative control:**
  - **Single fault:** Return nonempty input bytes for invalid PNG or, in a separate trial, treat maximum-plus-one capacity refusal as an empty image.
  - **At-risk precondition:** Run both an invalid PNG within budget and a capacity-refusal case.
  - **Expected RED:** The invalid-image outcome or the typed capacity-refusal assertion fails.

### AC-8: Return independent PNG output buffers

- **Given:** Two toPNG calls on a NativeImage value and a caller mutation of the first returned Buffer. A separate NativeImage object is also present.
- **When:** Decode the second result.
- **Then:** The original value stays unchanged. Separate NativeImage objects do not alias mutable output storage.
- **Negative control:**
  - **Single fault:** Return the owned internal buffer directly.
  - **At-risk precondition:** Change a byte in the first return before reading the original value again.
  - **Expected RED:** The next output fails the original-image assertion.

### AC-9: Enforce decoded and retained limits

- **Given:** The approved encoded-size, decoded-dimension, pixel-count and aggregate-retention boundaries.
- **When:** Exercise exact-maximum and maximum-plus-one inputs.
- **Then:** Checked size arithmetic and reservations refuse excess before excess allocation or OS clipboard effects.
- **Negative control:**
  - **Single fault:** Bound only compressed bytes.
  - **At-risk precondition:** A controlled fixture fits the encoded budget but exceeds the decoded allocation limit.
  - **Expected RED:** The independent decoded-allocation census fails.

### AC-10: Separate failure settlement from native retirement

- **Given:** Role death or link failure before or after a native commit.
- **When:** The request settles.
- **Then:** Known pre-admission refusal has no effect. Post-commit uncertainty remains committed or unknown. A stale completion never targets a successor. The next valid operation can proceed after actual retirement.
- **Negative control:**
  - **Single fault:** Replay a rejected write that may have committed or, in a separate trial, release retained native work solely because the promise rejects.
  - **At-risk precondition:** Exercise the possibly committed case and the still-retiring case at their separate native barriers.
  - **Expected RED:** The duplicate-effect or resource assertion fails independently.

### AC-11: Verify the original draw.io copy-image action

- **Given:** The unmodified pinned draw.io copy-image action in an approved fixture.
- **When:** Run the action over its original IPC route.
- **Then:** The OS clipboard contains a pixel-equivalent image and corresponding HTML. The renderer's awaited result settles through the original route.
- **Negative control:**
  - **Single fault:** Replace the caller's nativeImage output with an empty buffer while keeping a success reply.
  - **At-risk precondition:** The native reader checks both image and HTML after the original action.
  - **Expected RED:** The native image/HTML pairing assertion fails.

## 4. Design

### 4.1 API and exact supported data

Expose writeText(text): Promise<void>, readText(): Promise<string>, write(items): Promise<void>, ClipboardItem,
createFromDataURL(png): NativeImage, isEmpty(): boolean and toPNG(): Buffer. The proposed first ClipboardItem MIME set is
exactly text/plain, text/html and image/png. Bind allowed item/representation counts and property validation under T-1. Reject
text/uri-list, electron/web custom formats and any other MIME before native commit; their names can confer file or raw-format
behavior and cannot be treated as inert text.

### 4.2 Host authority and atomic effect

Use the existing generated guarded-call/role dispatcher and the single keld-guard system-list owner. clipboard.read and
clipboard.write are distinct architecture literals; their presence in the architecture does not prove a current broker exists.
Validate the authenticated role and immutable policy before native access. Resolve and validate the complete item batch, reserve
its aggregate storage, and submit one native pasteboard commit on its owning thread. A read is a live native observation; no
change-count mirror substitutes for it.

### 4.3 NativeImage selected proposal

Select validated decode-and-encode as the proposed PNG contract, using the existing pinned platform image facilities under
native-owner review and GH527 for the synchronous Host round trip. Preserve a Bun-owned private value after completion; toPNG
returns an owned copy and later unsupported mutators stay typed unsupported. Do not keep a Host handle alive merely to serve a
local toPNG read. Byte identity, ancillary chunks and codec implementation are not the acceptance oracle; pixel/dimension
equivalence and invalid-image behavior are. Alpha/color-space conversion must be fixed by the reference fixture, with a declared
divergence if necessary.

### 4.4 Alternatives and compatibility

Reject blind Bun-side byte pass-through because valid PNG syntax/decoding and corrupt-image behavior remain unproved. A
separately qualified synchronous decoder could replace the proposed Host seam only through the same public/dependency review and
retained oracle. The issue's historical Promise-only Bun.Image observation is version-specific; an asynchronous facility alone
cannot supply a synchronous constructor. Never park on a promise with a second JS pump or new Worker transport. Electron 43 sync
clipboard calls receive an explicit migration diagnostic; no hidden quirk.

### 4.5 Bounds and failure independence

Freeze encoded input/output bytes, UTF-8 text, item count, representation count, decoded width/height/pixels, copy buffers,
native temporaries and per-role/global aggregate limits before approval. Existing frame maxima are transport ceilings, not safe
image-memory budgets. Perform checked multiplication and reservation before decode/allocation; unwind every reservation exactly
once. Capture caller values under the chosen reference semantics. Payload promises can reject or remain pending: bound retained
caller work and admit no native operation until resolution/validation; do not claim to bound arbitrary app-owned objects.

### 4.6 Lifecycle and effects

A queued unstarted native operation may be canceled under the existing owner contract. Once the OS commit occurs, later timeout,
response failure or role retirement does not undo it. Return the exact known/unknown outcome; no automatic replay, rollback
claim or content logging. Fence callback destination by authenticated generation and observe native completion/quiescence
independently of promise settlement. The current role's later read still requires clipboard.read.

### 4.7 Privacy and platforms

Mac first, real pasteboard access only. The issue explicitly leaves programmatic-read privacy alerts unknown; obtain an Apple
primary/API receipt and actual version-qualified fixture before fixing prompt/failure semantics. A Keld grant does not suppress
OS privacy decisions. Windows/Linux, selection clipboard and platform custom formats remain unsupported until separate
contracts. Use disposable seeded clipboard fixtures with explicit restoration in future native acceptance; do not access the
user's clipboard in this drafting session.

### 4.8 Migration

Move canonical request/result schema, guard dispatcher, native owner, API client, Electron facade and mapped conformance cells
together. Preserve draw.io's original ClipboardItem/Blob/string shape instead of adding an application-specific IPC shortcut.
GH545 payload budgets and GH527 blocking/retirement remain predecessor owners; this draft allocates no channel ID, wire tag,
decoder dependency or numeric error.

## 5. Boundaries

Future code belongs to the existing native broker/guard/Core routing and API/Electron compatibility owners. Host UI handles stay
with the qualified native thread. This publication edits only this spec plus issue/PR metadata; no native code, schema, global
settings, application files or other owners' unpublished changes.

## 6. Tasks

Ordered, each independently reviewable.

### T-1: Freeze the payload, image and privacy contracts

- **Blocked by:** none
- [ ] Approve the MIME/value table, exact invalid-image and color/alpha oracle, native decoder, privacy-read receipt, aggregate limits
and current GH527/GH545 dependency composition. Add source-backed pending conformance entries.

### T-2: Implement guarded clipboard writes and live text reads

- **Blocked by:** T-1
- [ ] Implement one guarded atomic clipboard batch and live readText with complete payload resolution, native observations and
deny/partial-write controls.

### T-3: Implement the synchronous validated NativeImage value

- **Blocked by:** T-2
- [ ] Implement the synchronous validated NativeImage value through the approved shared seam, with copy ownership, corrupt-input and
decompression-budget controls.

### T-4: Qualify macOS and the original draw.io action

- **Blocked by:** T-3
- [ ] Run actual macOS clipboard/native-image/cancellation fixtures and original draw.io copy-image. Flip only proved cells and retain
all OS/native gaps.

## 7. Test plan & evidence

- AC-1: Check promises, Unicode and empty-string round-trips, and the independent external write.
- AC-2: Run the two one-grant fixtures. Count native access and commits under each.
- AC-3: Observe both representations at the native commit seam. Use a controlled observer for the split-write negative.
- AC-4: Seed the clipboard and check it after each rejected batch.
- AC-5: Compare payload keys and native bytes to the reference. Observe payload resolution before admission.
- AC-6 and AC-7: Use PNG fixtures with transparency, ancillary chunks and malformed data. Check synchronous calls, decoded dimensions and pixels, and exact invalid/refusal outcomes against the separate decoder/oracle.
- AC-8: Mutate one returned Buffer and check the next result and independent object.
- AC-9: Use compressed-small/decoded-large fixtures and record allocation and admission effects at the configured limits.
- AC-10: Inject barriers before admission, before commit and after commit. Promise rejection alone proves no cleanup.
- AC-11: Run the real caller and renderer await. Verify the paired image and HTML with the independent native reader.

Use exact OS/runtime/source pins. Restore fixture-owned clipboard contents after the future native test.

Every acceptance criterion has an independently observable outcome and named negative control.
Record source commit, pinned reference, exact platform/runtime and raw receipt for every claimed result.
Documentation validation covers immutable source/readback, ten sections, controls and file limits.
Runtime, native and original-app tests are planned, not executed by this drafting session.
GitHub documentation CI cannot establish platform acceptance. Local `just ci`, hooks and machine
closeout were not run: the user restricted this work to GitHub. Official upstream GitHub sources
were read within that restriction; no Context7 query or external-machine evidence is claimed.

## 8. Review gates triggered

Future public API, permission model, wire protocol and native unsafe review if new sanctioned FFI is required. Decoder/library
additions trigger the dependency gate; none is silently selected by this document. Existing raw renderer clipboard access stays
denied.

Status remains draft. Implementation requires the section 10 decisions and approval of the exact contract.
Draft publication does not approve an upstream dependency or change a parked implementation schedule.

## 9. Perf impact

Measure encoded bytes, native decoded/copy peak, retained NativeImage backing, write/read latency and synchronous conversion
park duration separately. No performance improvement is claimed and frame-size constants do not waive aggregate memory limits.

## 10. Open questions, blockers & unknowns

### Q-1: Payload rules and retention budgets

Approve the precise ClipboardItem payload/validation subset and resource budgets, including unresolved/rejected promise
retention.

### Q-2: Decoder, image oracle and value ownership

Qualify the synchronous PNG decoder and reference pixel/alpha/color/invalid-input policy; bind native versus Bun value
ownership.

### Q-3: macOS clipboard-read privacy

Obtain the macOS privacy primary receipt and actual read-prompt/failure disposition.

### Q-4: Guard, schema and effect settlement

Approve current guard/channel/schema integration and committed-versus-unknown effect settlement before implementation.

Independent review must refute or fix concrete findings on the published revision. Platform gaps
remain explicit; no unexecuted acceptance test is reported as passed.
