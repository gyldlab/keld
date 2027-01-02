# Spec: Zettlr's directory and save options, and showErrorBox

- Status: draft
- Tracker: GH-561
- Owner: @0monish (specification coordination, approval pending)
- Updated: 2027-01-01
- Pin: 3ed167eb6442569cc423755f486e311bee957074

## 1. Goal & non-goals

Zettlr's [directory helper](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/windows/dialog/ask-directory.ts#L34-L43)
passes `title`, `buttonLabel`, `message`, `openDirectory` and `createDirectory`.
Its [save helper](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/service-providers/windows/dialog/save-dialog.ts#L57-L63)
passes `title`, `createDirectory` and `showOverwriteConfirmation`. Zettlr also calls
[`showErrorBox`](https://github.com/Zettlr/Zettlr/blob/04128af42b58f7fea3f39f7b1efd597f5021f48a/source/app/app-service-container.ts#L286-L309).
This spec serves those calls on macOS.

Existing at Pin:

- Open refuses `title`, `buttonLabel`, `message` and `createDirectory`
  (`packages/@keld/electron/src/file-dialog-options.ts:22-27`, `:260-285`).
- Save refuses `title` and `properties` (`packages/@keld/electron/src/file-dialog-options.ts:28-32`).
- `showErrorBox` refuses (`packages/@keld/electron/src/dialog.ts:189-196`).
- Mixed file and directory selection exists (`crates/keld-native/src/dialog/macos_file.rs:315-316`).

Non-goals:

- `showOpenDialogSync`, `showSaveDialogSync` and `showCertificateTrustDialog`: no caller in Zettlr or draw.io.
  They keep refusing.
- `showErrorBox` before Ready: Zettlr's calls run after `whenReady`.
- New filesystem authority, Strict path grants, Windows and Linux.

## 2. Spec refs

- `docs/architecture/05-webview-and-native.md:305`: the dialog module adds no filesystem scope.
- [GH-478](https://github.com/gyldlab/keld/issues/478): the landed async broker.
- [GH-564](gh564-macos-sync-message-box/index.md): the synchronous message box.
- Electron v44.4.5, retrieved 2027-01-01:
  - [macOS properties](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/ui/file_dialog_mac.mm#L233-L255):
    `[dialog setCanCreateDirectories:YES];`.
  - [text options](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/ui/file_dialog_mac.mm#L178-L186):
    `[dialog setPrompt:base::SysUTF8ToNSString(settings.button_label)];`.
  - [showErrorBox](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/dialog.md#L399-L409):
    "Displays a modal dialog that shows an error message."
  - [showOverwriteConfirmation](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/dialog.md#L263):
    a Linux property.

## 3. Acceptance criteria

### AC-1: Open and create a directory

- **Given:** Zettlr's exact directory options, with `buttonLabel` and `message` undefined or set.
- **When:** The user creates a directory in the panel and selects it.
- **Then:** The call resolves with that path. Set text appears in the panel fields.
- **Negative control:**
  - **Single fault:** The Host ignores `createDirectory`.
  - **At-risk precondition:** The panel is an Open panel.
  - **Expected RED:** The native create-directory control is absent.

### AC-2: Accept Zettlr's save options

- **Given:** Zettlr's exact save options.
- **When:** The user selects a new target.
- **Then:** The call resolves with that path. The panel offers directory creation. No file is created.
- **Negative control:**
  - **Single fault:** The facade still refuses `properties`.
  - **At-risk precondition:** The call passes both listed properties.
  - **Expected RED:** The call rejects.

### AC-3: Refuse other options before a panel

- **Given:** An unlisted property, a non-string text option or text over 4096 bytes.
- **When:** The app calls either dialog.
- **Then:** A `KELD-COMPAT-010` error names the fix. No panel opens.
- **Negative control:**
  - **Single fault:** The facade drops the unknown property silently.
  - **At-risk precondition:** The other options are valid.
  - **Expected RED:** A panel opens.

### AC-4: Show a synchronous error box

- **Given:** A ready app with the `dialog` grant.
- **When:** It calls `showErrorBox(title, content)`.
- **Then:** A real modal shows both strings. The call returns `undefined` only after dismissal.
- **Negative control:**
  - **Single fault:** The facade returns without the blocking call.
  - **At-risk precondition:** The panel is still open.
  - **Expected RED:** The not-yet-returned assertion fails.

### AC-5: Refuse an error box without authority

- **Given:** An app without the `dialog` grant.
- **When:** It calls `showErrorBox`.
- **Then:** A typed denial occurs and no panel opens.
- **Negative control:**
  - **Single fault:** The error box uses a route without the guard.
  - **At-risk precondition:** The arguments are valid.
  - **Expected RED:** A panel opens.

### AC-6: Run the original Zettlr helpers

- **Given:** The unmodified pinned directory and save helpers.
- **When:** Each runs with selection and with Cancel.
- **Then:** Each returns Zettlr's result for that outcome.
- **Negative control:**
  - **Single fault:** The facade refuses `title`.
  - **At-risk precondition:** Both helpers pass `title`.
  - **Expected RED:** Both helpers reject.

## 4. Design

### D-1: Reuse the message box for showErrorBox

`showErrorBox(title, content)` calls the existing
`showMessageBoxSync({type: "error", message: title, detail: content})` path and discards the index.
It adds no wire shape or channel. It does need one native addition: an error box has no window, and the Host
refuses each parentless dialog today with `KELD-NATIVE-010`
(`crates/keld-core/src/app_session/dialog_session/host_route.rs:65-68`). B-1 owns that. The call inherits that path's limits and deadline:

- 16 KiB per string (`packages/@keld/electron/src/dialog-options.ts:13`). Longer text gives a typed refusal.
- 600 seconds (`packages/@keld/api/src/link.ts:108`). After that the call throws.

### D-2: Extend the file dialog options

Add `title`, `buttonLabel` and `message` to Open and Save, bounded at 4096 bytes. An undefined value means omitted.
Add `createDirectory` to Open. It sets `canCreateDirectories` to true.
Save accepts `createDirectory` and `showOverwriteConfirmation`. Neither changes the macOS panel (E-1).
Selection stays data, not authority.

## 5. Boundaries

- Implement in: `@keld/electron`, `@keld/api` dialog codec, `keld-core` dialog route, `keld-native` dialog, conformance cells.
- Must not touch: guard policy, blocking transport, application sources.

## 6. Tasks

### T-1: showErrorBox

- **Blocked by:** B-1
- Add the conformance cell, then D-1. Run AC-4 and AC-5.

### T-2: File dialog options

- **Blocked by:** none
- Add the cells, then D-2. Run AC-1 to AC-3 and AC-6.

## 7. Test plan & evidence

AC-1, AC-2, AC-4 and AC-6 use real panels on macOS. AC-3 and AC-5 observe zero panels.
No product test has run for this spec.

### E-1: Default directory-creation setting

- **Run:** `swift -e 'import AppKit; _ = NSApplication.shared; print(NSOpenPanel().canCreateDirectories, NSSavePanel().canCreateDirectories)'`
- **n:** 1 run. Output: `false true`.
- **Environment:** macOS 26.7.3.
- **Limits:** Reads defaults only. It shows no panel and proves nothing about other macOS versions.

## 8. Review gates triggered

Public API and wire protocol.

## 9. Perf impact

None. Dialog calls are cold paths.

## 10. Open questions, blockers & unknowns

### Q-1: Do the three text options belong to GH-561?

Decision (2027-01-01, delegated by @0monish): yes. Zettlr's helpers fail without them, and no open issue owns them.

### B-1: No parentless dialog

- **Status:** open
- **Owner:** GH-561, with the GH-564 owner.
- **Impact:** Blocks T-1. A file dialog without a parent window also stays refused; T-2 needs a parent.
- **Check:** An approved design shows a parentless modal and keeps the UI thread responsive. AC-4 then runs.

### U-1: Text visibility

Which text fields current macOS displays is UNKNOWN. The AC-1 native run decides it.
