# Spec: Guarded clipboard promises and synchronous PNG NativeImage values

- Status: draft
- Tracker: GH-559
- Owner: @0monish (approval pending)
- Updated: 2027-01-01
- Pin: 3ed167eb6442569cc423755f486e311bee957074

## 1. Goal & non-goals

draw.io's `clipboardAction` calls `writeText`, `readText` and `write` with one PNG and one HTML representation
([caller](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js#L4278-L4298)).
It builds the PNG with synchronous `nativeImage.createFromDataURL(url).toPNG()`. This spec makes that action run
unmodified on macOS. Each `write` is one OS commit.

Existing at Pin: the `ClipboardItem` constructor (`packages/@keld/electron/src/unsupported-bindings.ts:63-78`).
`clipboard` and `nativeImage` still refuse (`packages/@keld/electron/src/unsupported-bindings.ts:49-55`, `:90`).

Non-goals:

- `ClipboardItem.types` and `getType`: no draw.io caller. They keep refusing.
- Synchronous Electron 43 clipboard methods, and `clipboard.read`, `has`, `clear` and `selection`.
- Other MIME types, file references, raw OS formats and bookmarks.
- Other `nativeImage` members. Windows and Linux.

## 2. Spec refs

- `docs/architecture/03-security.md:102` and `:128-130`: `app.system` holds only `dialog` and `menu` today.
- `docs/architecture/05-webview-and-native.md:307`: the `clipboard` native module.
- [GH-404](https://github.com/gyldlab/keld/issues/404): resource-less capabilities are `app.system` literals.
- [GH-527](gh527-worker-owned-blocking-call-transport.md): the synchronous Host call.
- [GH-545](gh545-document-sized-messages.md): document-sized payloads.
- Electron v44.4.5, retrieved 2027-01-01:
  - [clipboard.write](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/clipboard.md#L157-L165):
    "All entries supplied in a single `write()` call are committed to the system clipboard atomically."
  - [NativeImage source](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/common/api/electron_api_native_image.cc#L580-L591):
    `if (mime_type == "image/png")`, then JPEG, otherwise `return CreateEmpty(isolate);`.
- Apple, retrieved 2027-01-01,
  [NSPasteboard.AccessBehavior](https://developer.apple.com/documentation/appkit/nspasteboard/accessbehavior-swift.enum):
  "The default behavior for the General pasteboard is to ask upon programmatic access."

## 3. Acceptance criteria

### AC-1: Round-trip through the operating system

- **Given:** A role with `clipboard.read` and `clipboard.write`.
- **When:** It awaits `writeText` for a Unicode and an empty string, then `readText`.
- **Then:** Both methods return promises. Each string round-trips through the OS pasteboard.
- **Negative control:**
  - **Single fault:** `readText` returns the facade's last written value.
  - **At-risk precondition:** An external writer replaces the pasteboard value before the read.
  - **Expected RED:** The external-writer assertion fails.

### AC-2: Keep read and write grants separate

- **Given:** A role with only `clipboard.write` and, in a second trial, only `clipboard.read`.
- **When:** It calls `readText` and `writeText`.
- **Then:** Each missing grant gives a typed `KELD-GUARD` denial with zero native access.
- **Negative control:**
  - **Single fault:** One combined grant admits both operations.
  - **At-risk precondition:** The role holds one grant and calls the other operation.
  - **Expected RED:** The denial assertion fails.

### AC-3: Commit both representations together

- **Given:** One `ClipboardItem` with an `image/png` Blob and a `text/html` string.
- **When:** The write resolves.
- **Then:** A native reader sees both representations from one pasteboard change.
- **Negative control:**
  - **Single fault:** The Host commits PNG and HTML separately.
  - **At-risk precondition:** The native test counts pasteboard changes around the write.
  - **Expected RED:** The one-change assertion fails.

### AC-4: Leave the clipboard unchanged on batch refusal

- **Given:** A seeded clipboard and a batch with a valid first representation.
- **When:** A later representation is invalid, unsupported, rejected or over budget.
- **Then:** The write rejects with a typed error. The seeded contents stay unchanged.
- **Negative control:**
  - **Single fault:** The Host writes each representation before it validates the next.
  - **At-risk precondition:** The first representation differs from the seeded contents.
  - **Expected RED:** The seeded-contents assertion fails.

### AC-5: Preserve payload bytes

- **Given:** String, Blob and resolving-promise payloads for admitted MIME types.
- **When:** `clipboard.write` resolves.
- **Then:** The native bytes equal the input bytes for text. Images are pixel-equivalent.
- **Negative control:**
  - **Single fault:** The facade stringifies a Blob or a promise.
  - **At-risk precondition:** The expected bytes come from the fixture, not from the facade conversion.
  - **Expected RED:** The content assertion fails.

### AC-6: Return a synchronous pixel-equivalent PNG

- **Given:** A PNG data URL with known dimensions, transparency and pixels.
- **When:** The main process calls `createFromDataURL` and `toPNG`.
- **Then:** Both return synchronously. A separate decoder reads the same dimensions and pixels.
- **Negative control:**
  - **Single fault:** The decoder swaps the red and blue channels.
  - **At-risk precondition:** The fixture has unequal red and blue pixels.
  - **Expected RED:** The pixel assertion fails.

### AC-7: Separate invalid images from refusals

- **Given:** A truncated PNG, a JPEG data URL, another MIME type and an over-limit PNG.
- **When:** The main process constructs each image.
- **Then:** The truncated PNG and other MIME type give `isEmpty()` true and a zero-length `toPNG()`.
  The JPEG gives a typed unsupported error. The over-limit PNG gives a typed capacity error.
- **Negative control:**
  - **Single fault:** The constructor returns the input bytes for a corrupt PNG.
  - **At-risk precondition:** The truncated PNG is within budget.
  - **Expected RED:** The empty-image assertion fails.

### AC-8: Return independent PNG buffers

- **Given:** One NativeImage.
- **When:** The caller changes a byte of one `toPNG()` result, then calls `toPNG()` again.
- **Then:** The second result still decodes to the original pixels.
- **Negative control:**
  - **Single fault:** `toPNG` returns the internal buffer.
  - **At-risk precondition:** The caller changes the first result before the second call.
  - **Expected RED:** The original-pixels assertion fails.

### AC-9: Enforce decoded and retained limits

- **Given:** The approved encoded-size, text-byte, item-count, pixel-count and aggregate limits.
- **When:** Inputs are at each limit and one above it.
- **Then:** The excess input is refused before decode allocation or any pasteboard effect.
- **Negative control:**
  - **Single fault:** The Host bounds only compressed bytes.
  - **At-risk precondition:** A fixture fits the encoded limit but exceeds the decoded limit.
  - **Expected RED:** The refusal assertion fails.

Remove the text-byte check and the item-count check in two more trials. Each must fail its own refusal assertion.

### AC-10: Keep uncertain effects visible

- **Given:** Role retirement or link failure after a native commit starts.
- **When:** The request settles.
- **Then:** The outcome stays unknown or committed. Nothing replays. A successor receives no stale reply.
- **Negative control:**
  - **Single fault:** The facade retries the rejected write.
  - **At-risk precondition:** The first write can have committed.
  - **Expected RED:** The one-commit assertion fails.

### AC-11: Run the original draw.io copy-image action

- **Given:** The unmodified pinned draw.io action.
- **When:** It runs over its original IPC route.
- **Then:** The pasteboard holds the pixel-equivalent image and the HTML. The renderer's await settles.
- **Negative control:**
  - **Single fault:** The PNG output is empty while the reply reports success.
  - **At-risk precondition:** A native reader checks both representations.
  - **Expected RED:** The image assertion fails.

## 4. Design

### D-1: Surface

`writeText(text)`, `readText()` and `write(items)` return promises. `createFromDataURL(url)` returns a NativeImage
with `isEmpty()` and `toPNG()`. The admitted MIME set is `text/plain`, `text/html` and `image/png`.
Any other MIME type is refused before native access.

### D-2: Authority and effect

Add `clipboard.read` and `clipboard.write` to `keld-guard`'s `app.system` literals and amend architecture 03.
The Host checks the role and grant before native access. It validates the complete batch before one pasteboard commit.
A read observes the live pasteboard. No mirror replaces it.

### D-3: NativeImage

The Host decodes and re-encodes the PNG with macOS image facilities, through `callBlocking` (GH-527).
The request is fenced to the current role. It needs no grant, because it touches only the caller's own bytes.
The Host checks the D-4 limits before it decodes.
Bun then owns an immutable private copy. No Host handle stays alive.
The oracle is pixel equivalence, not byte identity.
Byte pass-through is rejected: it cannot show the corrupt-image result.
An asynchronous codec cannot serve a synchronous constructor.

### D-4: Bounds and lifecycle

Limits cover encoded bytes, text bytes, item count, decoded pixels and aggregate retention.
Frame limits are not image-memory budgets. Payload promises resolve before Host admission.
After an OS commit, timeout or retirement does not undo it. Payload contents are not logged.

## 5. Boundaries

- Implement in: `keld-native`, `keld-guard`, Core routing, `@keld/api`, `@keld/electron`, conformance cells.
- Must not touch: renderer clipboard access, application sources.

## 6. Tasks

### T-1: Freeze limits, oracle and privacy behavior

- **Blocked by:** none
- Record limits, the decoder and the pixel and alpha oracle. Add pending conformance cells.
- Measure the macOS read behavior for B-1 on a disposable fixture.

### T-2: Guarded clipboard writes and text reads

- **Blocked by:** T-1, B-1
- Implement D-2. Run AC-1 to AC-5, AC-10 and the text-byte and item-count arms of AC-9.

### T-3: Synchronous NativeImage

- **Blocked by:** T-2
- Implement D-3. Run AC-6 to AC-9.

### T-4: Original draw.io action

- **Blocked by:** T-3
- Run AC-11 on real macOS. Restore the fixture pasteboard.

## 7. Test plan & evidence

AC-1 to AC-5 use the real pasteboard through an independent reader. AC-6 to AC-9 use fixtures with transparency,
ancillary chunks and malformed data. AC-10 injects failure before and after commit. AC-11 runs the real caller.
No native or product test has run for this spec.

## 8. Review gates triggered

Public API, permission model and wire protocol. Unsafe review if the decoder needs new FFI. No dependency is chosen.

## 9. Perf impact

Measure decode latency, park duration and retained bytes. No performance claim.

## 10. Open questions, blockers & unknowns

### Q-1: Limits

Which encoded, pixel and aggregate limits apply? Decision (2027-01-01, delegated by @0monish): set them from T-1 measurements of draw.io exports.

### B-1: macOS read-privacy behavior

- **Status:** open
- **Owner:** GH-559 implementer.
- **Impact:** Blocks the `readText` failure contract in T-2.
- **Check:** Record what `readText` returns and shows under each access behavior on the target macOS version.

### U-1: Alert for a paste-initiated read

Apple exempts access that is "both user originated and paste related". Whether a Host read qualifies is UNKNOWN.
B-1's measurement decides it.
