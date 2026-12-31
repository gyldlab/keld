# Spec: Windows native dialogs and synchronous dirty-close results

- Status: draft
- Tracker: GH-1189
- Owner: Monish Khandelwal (@0monish)
- Updated: 2026-12-31
- Pin: 0eb3ce203187f35c5276a4237189c906a5220d5a

## 1. Goal & non-goals

Extend the shared dialog owner with a Windows native adapter. The adapter returns real Open, Save, and synchronous Message results. It binds each operation to the admitted role and current parent. It suppresses late presentation and proves physical cleanup.

Approval scope: Decided 2026-12-31 by agent under the Owner's delegated authority, [GH-1189 decision record](https://github.com/gyldlab/keld/issues/1189#issuecomment-8233240934). This is not a human sign-off. It approves only the Owner's part: Q-1, the Owner part of B-1, the B-3 first-lane scope, and the B-5 operator.
Second decision round (2026-12-31, same authority; 0monish also owns #478 and #564): B-1, B-3 and B-5 are closed; see §10. B-2, B-4, B-7, U-1 and U-2 stay open for other owners or evidence and gate tasks as §6 states.

FACT: the shared dialog owner is on main through #1507 (`5e1915e2579e3be3da8a2921b25cc145e8b0561b`). The synchronous Message and asynchronous Open and Save facades call the Host; see `packages/@keld/electron/src/dialog.ts:86-163@2c3f87012d1c66c0ecc6dd1c4473785a0c71d0a2`.
FACT: Core compiles its dialog session for macOS only; see `crates/keld-core/src/app_session.rs:7-12@2c3f87012d1c66c0ecc6dd1c4473785a0c71d0a2`. This document creates no Windows implementation or acceptance result.

Non-goals:

- Replacing the shared dialog broker, WorkerLink, or window registry.
- Implementing Windows W1-W4 or taking their active source ownership.
- Adding picker-derived filesystem authority or weakening Strict.
- Reusing macOS native proof as Windows qualification.
- Adding synchronous Open/Save, arbitrary shell pickers, bookmarks, or certificate dialogs.
- Approving a merge, package, or full draw.io compatibility claim.

## 2. Spec refs

FACT: these are the inspected source boundaries.

| Owner | Source | Contract consumed |
|---|---|---|
| W2 | `docs/specs/gh1188-windows-window-adapter.md:48` | W5 owns dialogs and Windows button mapping |
| Window registry | `docs/specs/gh531-window-registry-close-state-machine.md:1` | Shared identity and close ownership |
| WorkerLink | `docs/specs/gh527-worker-owned-blocking-call-transport.md:475` | Existing bounds and abandoned-call custody |
| Windows transport | `docs/specs/gh527-worker-owned-blocking-call-transport.md:1417` | Landed terminal-byte and Quit-drain fixes |
| Shared dialog contract | #1308 `docs/specs/gh478-guarded-macos-dialog-broker.md:845@526c504dbdbcbc383649d6243cec047c7b1f39da` | Approved macOS design; #1308 is still open and this file is not on main |
| Shared wire | `crates/keld-native/src/dialog.rs:209@2c3f87012d1c66c0ecc6dd1c4473785a0c71d0a2` | Existing request/reply variants |
| Shared custody | `crates/keld-core/src/app_session/dialog_custody.rs:67@2c3f87012d1c66c0ecc6dd1c4473785a0c71d0a2` | Reservation, commit, terminal, quiescence; macOS-only |
| Shared result check | `crates/keld-native/src/dialog.rs:404@2c3f87012d1c66c0ecc6dd1c4473785a0c71d0a2` | Current selected-path rule is POSIX-specific |
| Shared Host route | `crates/keld-core/src/app_session/dialog_session/host_route.rs:65-68@2c3f87012d1c66c0ecc6dd1c4473785a0c71d0a2` | Parentless request gets typed unsupported refusal |
| Sync consumer | #1163 `docs/specs/gh564-macos-sync-message-box.md:101@0853635db8bd9348ee716e9f3b46d548d8c3b46d` | One connected WorkerLink, no second transport |
| Current Windows loop | `crates/keld-wv/src/webview2/mod.rs:3292` | Existing Tao event-loop owner |

FACT: #1073 is closed. The landed W2 spec records its fixes at `docs/specs/gh1188-windows-window-adapter.md:9`. Do not reopen that completed repair as a blanket dependency.
The new dialog path still needs its own Windows correlation tests.

FACT: the exact upstream Windows caller uses three ordered buttons.
Source: [draw.io main](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js#L858-L939), retrieved 2026-11-05.
Verbatim: `buttons = ['&Save', '&Discard Changes', 'Cancel'];`
#1183 retains the actual Windows app/artifact pin.
An app patch must appear in that artifact record.

## 3. Acceptance criteria

### AC-1: guard admission precedes native effect

- **Given:** the current role lacks the exact dialog grant but supplies otherwise valid options and parent.
- **When:** it requests each supported dialog kind.
- **Then:** the existing guard returns its typed denial and no native panel appears.
- **Negative control:**
  - **Single fault:** bypass the dialog guard for Message.
  - **At-risk precondition:** role, parent, profile, and message admission pass.
  - **Expected RED:** the independent native observer sees unauthorized UI.

### AC-2: parent identity survives queued work

- **Given:** an admitted request waits while its parent generation retires.
- **When:** the same numeric HWND becomes available again before presentation.
- **Then:** the old request cannot attach to the replacement window.
- **Negative control:**
  - **Single fault:** resolve the parent by numeric HWND alone.
  - **At-risk precondition:** the fixture proves reuse before releasing the presentation barrier.
  - **Expected RED:** UI attaches to the replacement or the stale request returns a result.

### AC-3: Open and Save return genuine selected paths

- **Given:** real file and directory fixtures contain distinct sentinel names.
- **When:** the operator selects or cancels each admitted Open/Save case.
- **Then:** exact native results reach the original caller once.
  Cancel returns empty paths. After user Cancel, observe a second native dialog open on the same live link and parent generation, select a known item, and verify that the second call receives that exact selection.
  Save creates or truncates no application file.
- **Negative control:**
  - **Single fault:** return the previous selection on user Cancel.
  - **At-risk precondition:** a successful selection precedes a separate cancellation.
  - **Expected RED:** the canceled result contains the sentinel path.

### AC-4: Windows option branches match their oracle

- **Given:** valid options exercise default file mode, directory mode, combined flags, multiple selections, and selected filters. The compatibility owner records the exact applicable first-lane cases within B-3's accepted scope before T-2.
- **When:** an applicable first-lane request reaches a real Windows picker.
- **Then:** the selected kind and path list match the pinned Windows Electron observation. Each other listed branch follows B-3's documented refusal. Record the corresponding negative-control evidence for each refused branch before qualification. The full option mapping remains an expansion requirement.
- **Negative control:**
  - **Single fault:** force file mode when both file and directory flags are present.
  - **At-risk precondition:** the combined-flags fixture attempts its expected directory selection.
  - **Expected RED:** the selection or returned kind differs from the oracle.

### AC-5: Message returns the selected synchronous index and actual checkbox state

- **Given:** the unchanged Windows dirty-close request has a live parent and authenticated connected singleton.
  Separately, admitted Message options have a nonempty `checkbox_label` and an initial `checkbox_checked` state.
- **When:** Save, Discard Changes, and Cancel are each selected in separate runs; in additional native runs the
  verification checkbox starts unchecked and is checked, or starts checked and is unchecked before dismissal.
- **Then:** the synchronous Electron caller receives primitive integers 0, 1, and 2 respectively before its next
  statement. The shared `DialogReplyV1::Message { response, checkbox_checked }` retains both the clicked button
  index and the checkbox's **actual final native state**. A Message without a checkbox reports `false` in that
  shared field. The unchanged dirty-close consumer still receives only its primitive button index.
- **Negative control:** Run cases A, B, and C separately.
  - **Single fault:** (A) use the macOS Cancel/Discard index mapping. (B) always set the shared `checkbox_checked` reply to `false`. (C) ignore `checkbox_checked` without a valid `checkbox_label`.
  - **At-risk precondition:** (A) the operator selects Windows Discard Changes. (B) the native labeled checkbox starts unchecked and the user checks it. (C) the shared validator receives that invalid option combination.
  - **Expected RED:** (A) the observed index or resulting application continuation is wrong. (B) the shared reply disagrees with the independently observed checked state. (C) a native panel appears instead of a typed pre-presentation refusal.

### AC-6: synchronous park preserves event semantics

- **Given:** the main Bun thread waits for Message while the renderer and transport remain active.
- **When:** a state fact and ordered events precede the reply.
- **Then:** the existing mirror applies the fact before return and user listeners run afterward in order.
- **Negative control:**
  - **Single fault:** dispatch a queued user listener before the blocking call returns.
  - **At-risk precondition:** the parked stream contains that listener event before the reply.
  - **Expected RED:** the independent sequence records application reentry.

### AC-7: cancellation prevents late presentation

- **Given:** an admitted request waits behind a native presentation barrier.
- **When:** caller cancellation or parent retirement wins before that barrier opens.
- **Then:** no late panel appears and the original operation reaches one terminal disposition.
  After caller cancellation with the role, link, and parent generation still live, repeat AC-8's native open-and-select check on that same link and parent generation.
  If the parent retires before presentation and the Host survives, repeat that check on the same Host using a valid replacement parent.
- **Negative control:**
  - **Single fault:** ignore the committed tombstone at final presentation admission.
  - **At-risk precondition:** caller cancellation has committed. Parent, role, link, and queued native work remain live. Every other admission predicate passes at the final tombstone check.
  - **Expected RED:** the native observer sees the abandoned panel.

### AC-8: cancellation proves physical release

- **Given:** each supported dialog is visibly open.
- **When:** timeout, parent destruction, role loss, link loss, or generation replacement wins.
- **Then:** the native panel closes within the applicable D-5 cleanup bound.
  Its callback cannot later publish a successful result.
  After cancellation with the link and parent generation still live, observe a second native dialog open for that link and parent, select a known item, and verify that the second call receives that exact selection.
  If the Host survives but the original caller link or parent is retired, verify that the next valid dialog succeeds on the same Host using a valid newly admitted replacement caller link or parent, as applicable.
- **Negative control:**
  - **Single fault:** acknowledge cancellation without issuing native dismissal.
  - **At-risk precondition:** the panel remains visible after the cancellation receipt.
  - **Expected RED:** the retained native witness crosses the cleanup bound.

### AC-9: original and Cancel correlations stay distinct

- **Given:** one live link repeatedly times out admitted dialogs and sends cleanup Cancel calls.
- **When:** 257 successive cleanup cycles complete.
- **Then:** each admitted original has one terminal frame and its abandoned reservation drains.
  After the last cycle, repeat AC-8's native open-and-select check on the same live link and parent generation.
- **Negative control:**
  - **Single fault:** omit the original terminal while retaining the Cancel reply.
  - **At-risk precondition:** native custody is quiescent and released before the wire-only omission. The same link stays healthy.
  - **Expected RED:** the retained abandoned count grows and the link reaches its existing cap.

### AC-10: modal UI does not trap cancellation dispatch

- **Given:** a dialog originates during a WebView2 event and becomes visible after that event returns.
- **When:** Core sends cancellation, parent retirement, and Quit in separate runs.
- **Then:** the owning UI path processes each command without a nested WebView2 callback or deadlock.
- **Negative control:**
  - **Single fault:** enter native modal presentation inside the WebView2 event handler.
  - **At-risk precondition:** the fixture requires a later engine callback to complete cancellation.
  - **Expected RED:** callback ordering or the bounded cleanup observer fails.

### AC-11: Windows paths use the shared result boundary

- **Given:** selected paths include spaces, Unicode, drive roots, and declared supported network paths.
- **When:** the host validates and the existing SDK decodes the result.
- **Then:** both preserve the same selected spelling or return the approved typed refusal.
  No path is silently converted into a different file identity.
- **Negative control:**
  - **Single fault:** retain the POSIX-only leading-slash test on the Windows result path.
  - **At-risk precondition:** a real drive-qualified file is selected.
  - **Expected RED:** a valid Windows selection is refused before the caller receives it.

### AC-12: dirty-close follows the actual app continuation

- **Given:** a modified document runs through the approved Windows artifact.
- **When:** Cancel, canceled Save As (select Save on an unsaved document, then cancel the native destination picker), failed Save, successful Save, and Discard are exercised separately.
- **Then:** Cancel, canceled Save As, and failed Save leave the original window generation open with its unsaved edits intact.
  Canceled Save As writes no file, and the next normal close attempt presents the dirty-close prompt again.
  On successful Save, W2 destroys that original window generation exactly once, after the matching save succeeds.
  On Discard, W2 destroys that original window generation exactly once, after required draft cleanup completes.
- **Negative control:**
  - **Single fault:** destroy the window immediately after selecting Save.
  - **At-risk precondition:** the renderer's save result is held behind a barrier.
  - **Expected RED:** native destruction occurs before that result.

## 4. Design

### D-1: independent atoms

This table is the proposed Windows amendment. Shared owners keep their existing state and policy.

| Atom | Owner and boundary | Input to output | Failure and falsifier | Explicit edge |
|---|---|---|---|---|
| Authorization | Guard/Core | Authenticated call to admitted work | Ungranted UI, AC-1 | Role/profile admission |
| Parent | W2 registry | WindowRef to live parent | Recycled HWND, AC-2 | Final UI admission |
| Native operation | Native Windows adapter | Valid options to actual outcome | Synthetic path/index, AC-3/AC-5 | Authorized work |
| Modal dispatch | W2 UI loop | Deferred work to callback progress | Trapped cleanup, AC-10 | Native operation |
| Custody | Existing DialogSession | Cancel/retire/click to one winner | Late panel or stale result, AC-7/AC-8 | Parent and native |
| Terminal delivery | Existing WorkerLink/Core | Winner to correlated frame | Abandoned leak, AC-9 | Custody |
| App continuation | Existing compat/app | Index to save or close path | Premature destroy, AC-12 | Terminal and W2 |

OS cancellation and wire settlement are different observables. A returned error does not prove the panel disappeared. No new principal, broker process, or private transport is proposed.

### D-2: reuse the current shared implementation

FACT: main has `DialogRequestV1`, `DialogReplyV1`, and `DialogCustody` (§2). Core compiles them for macOS only, so main has no Windows dialog route. Extend their existing
owners under B-1 and B-4. Do not copy their policy or state into a Windows broker.

Use the existing guarded dialog channel and generated TypeScript codec. Preserve append-only variant order. Reuse `WindowRef` and authenticated role metadata. No Bun-supplied
HWND, pointer, permission result, or role generation is accepted. The native adapter retains only the operation it owns.

FACT: the shared result validator requires a leading `/`. See `crates/keld-native/src/dialog.rs:404-410@2c3f87012d1c66c0ecc6dd1c4473785a0c71d0a2`. Extend that
single validator for the host-selected platform. Update its actual SDK consumers through their existing owner. Do not accept a caller-selected path platform or bypass validation on Windows.

The first lane uses the admitted Bun primary role. Additional role concurrency needs shared-owner acceptance. One role retains at most one active dialog reservation.
Cancellation remains admissible when that reservation is occupied.

### D-3: native APIs and callback ownership

Proposed primitives: Common Item Dialog for Open/Save and TaskDialogIndirect for Message. Keep native objects and callbacks on their owning single-threaded apartment. Use the
existing Windows host UI thread unless B-2 proves that choice cannot work. Do not transfer raw COM pointers across threads.

FACT: Microsoft's `IModalWindow::Show` takes the owner HWND. Its documentation states: "The handle of the owner window. This value can be NULL." Source:
[IModalWindow::Show](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-imodalwindow-show), retrieved 2026-11-05.

Resolve a supplied parent through W2 immediately before native presentation. Never substitute the currently focused window for a stale supplied parent. Retain the registry
generation throughout custody. The first admitted dirty-close lane requires its visible parent.

First-lane parent scope (§1 Approval scope): refuse a parentless request before native presentation with typed `KELD-NATIVE-010`. Apply the same refusal to a hidden or disabled parent.
Only the parentless refusal matches the shared Host route (§2). The hidden- and disabled-parent refusals are Windows requirements. The Windows adapter must add them. A later lane needs a spec change and the B-3 oracle. No silent parent retargeting is permitted. FACT: Microsoft says, "The parent
window should not be hidden or disabled when this function is called." Source:
[TaskDialogIndirect](https://learn.microsoft.com/en-us/windows/win32/api/commctrl/nf-commctrl-taskdialogindirect), retrieved 2026-11-05.

FACT: WebView2 does not support modal reentry inside its callbacks. Its prescribed sequence is: "schedule the appropriate work to take place after completion of the event
handler". Source: [WebView2 threading](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/threading-model), retrieved 2026-11-05.

Native entry must occur after the WebView2 callback returns. That condition alone does not prove Tao command delivery. The W2 owner must also prove cancellation while native
modal code holds the stack. Do not hold a guard, registry, or custody lock across native calls. Do not add a second message loop, sleeper poller, or per-dialog Worker.

B-2 owns the exact deferred-entry and cancellation primitive. The recommended experiment uses the existing host UI dispatcher. A dedicated apartment thread is an alternative
only after that route demonstrably fails. Such a thread would need a separate handle/callback lifetime decision.

### D-4: operation and option mapping

Preserve the existing shared option envelope and count limits. Do not grow those limits to accommodate a Windows adapter. Handle absent options and present-`undefined` through
the shared normalization owner. Reject unsupported keys before allocation.

Open consumes the existing file, directory, and multiselection variants. Use the selected filter group, not a union of every filter. Save returns a location without creating
or truncating the selected application file. Do not synthesize an extension without the accepted Windows oracle.

FACT: pinned Electron documentation treats combined file/directory selection differently on Windows. Its example states: "the directory selector will be shown". Source:
[pinned Electron dialog](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/dialog.md#L168-L179), retrieved 2026-11-05. Apply that
Windows branch without changing the macOS adapter.

Message uses the caller's ordered button array. Map native button identifiers back to the original array index. Respect `defaultId`, `cancelId`, access keys, and
`noLink:true`. For the pinned Windows caller: Save is 0, Discard Changes is 1, and Cancel is 2. Test Enter, Escape, the close button, and actual button clicks. Do not confuse native failure with button index zero.
FACT: when `noLink` is false and a button labelled Cancel becomes the native Cancel button, Escape and the close button return that button's index, not `cancelId`. Keld copies this. Source: [pinned Electron `message_box_win.cc:294-301`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/ui/message_box_win.cc#L294-L301), retrieved 2026-12-31.

Preserve the existing shared `MessageOptions.checkbox_label` / `checkbox_checked` inputs and
`DialogReplyV1::Message { response, checkbox_checked }` reply, rather than reducing the wire result to an index.
For an admitted nonempty checkbox label, set `TASKDIALOGCONFIG.pszVerificationText`, initialize its native state using
`TDF_VERIFICATION_FLAG_CHECKED` only when initially checked, and pass an output for
`TaskDialogIndirect.pfVerificationFlagChecked`; return the **final native value**, not the initial value or a constant.
When no checkbox is requested, no verification UI is shown and the shared checked field is `false`. A supplied
initial checked state without a valid label is a shared-validation error **before** any native presentation.
If a checkbox combination cannot be supported, fail with the existing typed pre-presentation refusal instead of
showing a checkbox-less panel or inventing a result. Keep the Electron synchronous facade's primitive index
semantics unchanged. Sources: [TASKDIALOGCONFIG](https://learn.microsoft.com/en-us/windows/win32/api/commctrl/ns-commctrl-taskdialogconfig)
and [TaskDialogIndirect](https://learn.microsoft.com/en-us/windows/win32/api/commctrl/nf-commctrl-taskdialogindirect), verified 2026-11-10.

FACT: the pinned API states: "Returns `Integer` - the index of the clicked button." Source: [pinned Message
API](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/dialog.md#L324-L327), retrieved 2026-11-05. The synchronous facade consumes
the already-connected WorkerLink. Before readiness, it throws the shared typed not-ready outcome synchronously. No Promise or synthetic Cancel may replace that result.

### D-5: cleanup and the commit race

Reuse the shared custody winner. Test native completion before cancellation and cancellation before completion. Only the winner can choose the original terminal result. A
later callback cannot change that result.

For an admitted queued request, commit the tombstone before releasing its presentation barrier. For a visible request, request native dismissal on its owning thread. Do not
release custody until native callbacks and physical UI are quiescent. Parent loss, role loss, and link loss enter that same cleanup owner.

FACT: `IFileDialog::Close` supports invocation while the dialog is open. Microsoft states: "An application can call this method from a callback method or function while the
dialog is open." Source: [IFileDialog::Close](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifiledialog-close), retrieved 2026-11-05. That
contract does not prove Keld can deliver the callback. B-2 and AC-10 must establish delivery.

A TaskDialog adapter retains its real callback-provided HWND until destruction. A programmatic dismissal keeps its cleanup cause. It must not become an application Cancel
click. FACT: `TDM_CLICK_BUTTON` "Simulates the action of a button click in a task dialog." Source:
[TDM_CLICK_BUTTON](https://learn.microsoft.com/en-us/windows/win32/controls/tdm-click-button), retrieved 2026-11-05. The adapter must therefore distinguish cleanup from genuine user selection.

Use the shared 600-second interaction deadline. Keep the 10-second live-link timeout cleanup requirement. Keep the 5-second Host-observed role/link retirement cleanup
requirement. FACT: #1308 records these approved design bounds at `docs/specs/gh478-guarded-macos-dialog-broker.md:853@526c504dbdbcbc383649d6243cec047c7b1f39da`.
FACT: main sets the 600-second deadline at `crates/keld-core/src/app_session/dialog_session.rs:30@2c3f87012d1c66c0ecc6dd1c4473785a0c71d0a2`. These bounds are Windows acceptance targets, not measured Windows results. For parent-only retirement (destruction or replacement of the original parent generation while the role and link remain live),
B-1 records acceptance of this Windows amendment’s 5-second cleanup budget. B-4 and current route qualification remain separate prerequisites.
Use the existing cleanup owner and clocks; do not add a timer or extend existing Host, IPC, or shutdown clocks.

A healthy link gets independent Cancel and original terminal frames. A dead link gets native cleanup without fabricated delivery. Do not retry an original dialog after an
ambiguous outcome. A cleanup failure enters the existing fatal/custody path.

### D-6: paths, grants, and migration seam

Preserve the selected Windows spelling as data. Reject embedded NUL, malformed conversion, relative paths, and over-limit results. Do not use lossy UTF-16 conversion. A raw spelling cannot bypass the shared result validator.
First-lane path scope (§1 Approval scope): accept drive-qualified absolute paths, including mapped network drives.
The shared validator refuses UNC, extended-length, device, and shell-namespace forms with its typed refusal. AC-11 covers the admitted drive-qualified paths, including mapped network drives. Other network path forms remain outside this lane.

Dialog selection mints no filesystem grant, handle, bookmark, or scope. A guarded file operation still needs its independently approved permission. Legacy does not bypass the
Host guard. The role's ambient filesystem authority remains the profile owner's separate disclosure.

The migration unit includes native callbacks, shared reply validation, SDK decoding, and the actual app continuation. Keep #564's synchronous facade and #478's asynchronous
facade under their existing owners. There is no temporary copied facade. No protocol version, second schema, or new configuration key is proposed.

## 5. Boundaries

Future implementation extends `crates/keld-native/src/dialog`. Core's existing `dialog_session` and `dialog_custody` retain shared authority. W2 owns changes to
`crates/keld-wv/src/webview2/mod.rs`. The existing API and Electron owners retain their facade/codegen files. Coordinate every shared-file edit through one designated writer.

Do not change W1 preload, W3 navigation, W4 facts, packaging, or Strict grants here. Do not assume the current native unsafe allowlist covers Win32 dialogs. A narrowly scoped native/FFI amendment precedes production calls.

## 6. Tasks

### T-1: qualify the deferred native primitive

- **Blocked by:** B-4
- Obtain the B-5 test-only approval and the committed B-4 inputs.
- Treat standalone API or message-hook results as preliminary, even with the same binary. They cannot confirm Q-1 or close B-2.
  A standalone run of the #1467 fixture under `crates/keld-wv/examples/AGENTS.md` may inform U-1 only.
- Use the actual Core/W2/native route and intended modal entry point. Bind the fixture, integration diff, binaries,
  parent generation, role and profile admission, and independent observations to the accepted commits.
- Observe WebView2 callback exit before native entry. Use Core for cancellation and retirement, not a fixture signal.
- Exercise only the native mechanism portions of AC-7, AC-8, and AC-10. Keep product dispatch disabled.
  Verify visible UI where applicable, physical quiescence and separate settlement of the original CALL.
  Verify the same-Host native follow-ups in AC-7 and AC-8. Require independent witnesses for the applicable negative controls.
- This test-only evidence may confirm Q-1 and close B-2. It does not approve the exact adapter contract. Record shared-owner approval of that contract before T-2. B-1 records its accepted decisions. B-4 retains W2 acceptance.

### T-2: deliver guarded Open/Save end to end

- **Blocked by:** T-1, B-2, B-4, and the exact adapter-contract approval required by T-1.
- Extend the shared native adapter, result validation, and actual SDK consumer.
- Run the applicable full product cases of AC-1 through AC-4 and AC-7 through AC-11 for Open/Save. Use the recorded AC-4 first-lane case list, including its refusal cases. Message cases remain for T-3.
- Preserve the macOS branch and its existing tests.

### T-3: deliver the synchronous Message consumer

- **Blocked by:** T-2
- Integrate the existing WorkerLink path and native button mapping.
- Run the applicable full Message product cases of AC-1, AC-2, and AC-5 through AC-10, including both checkbox transition directions, no-checkbox and invalid-label controls.
  Full product acceptance requires all applicable Open/Save and Message cases.
- Keep the bounded event stream and original-correlation checks.

### T-4: qualify the actual Windows dirty-close workflow

- **Blocked by:** T-3, B-7
- Run AC-12 on the approved app artifact with real W2 windows.
- Publish the exact source, engine, Host, app, and profile evidence.
- Keep product claims blocked until this task's results pass.

## 7. Test plan & evidence

| Criteria | Planned fixture and independent witness |
|---|---|
| AC-1 | Guarded requests plus native window census for every dialog kind |
| AC-2 | Registry generation fixture and observed HWND reuse. For each supported parented dialog kind, verify while visible that the native owner matches the admitted live parent window generation. |
| AC-3/AC-4 | Windows UI automation over isolated file/directory/filter sentinels |
| AC-5 | Real buttons, Enter/Escape/access keys, primitive return, native checkbox unchecked-to-checked and checked-to-unchecked, no-checkbox, invalid-label refusal; constant-false mutant must fail |
| AC-6 | Existing WorkerLink stream over 8 KiB, mirror and listener-order witnesses |
| AC-7 | Final presentation barrier released after observed tombstone; successful same-Host follow-up after queued parent retirement |
| AC-8 | Visible panel, independently timestamped retirement, physical disappearance, and successful same-Host follow-up with the surviving link and parent or a valid newly admitted replacement link or parent, as applicable |
| AC-9 | 257 real correlation cycles and healthy follow-up |
| AC-10 | WebView2 callback-depth witness plus cancellation during real modal UI |
| AC-11 | Native path fixtures through Host validation and actual SDK decoding. Reuse the GH-478 A8 check on Windows through the existing guarded filesystem evidence owner; selecting a path must not add filesystem permissions. |
| AC-12 | Pinned app save/draft protocol, canceled Save As and next close prompt, native lifetime, and saved-file bytes |

For applicable queued and visible cases, record timeout, parent retirement, role or link loss, generation replacement, and terminal Quit.
Observe callback quiescence before custody release and settlement of the original CALL separately from any Cancel acknowledgement.
On link loss, record the Host-side disposition without claiming reply delivery. Verify the next dialog only where the Host survives.

Use isolated subprocesses for lifetime and failure controls. Use observable barriers, never sleeps as synchronization. Record each dialog kind and each applicable retirement
cause separately. A screenshot, API return, or acknowledged cancel alone cannot prove cleanup. A watchdog expiry is a failed run. If HWND reuse is not observed, AC-2's reuse
cell is not run. Do not count an ordinary stale-id test as that native reuse proof. A controlled reuse hook still needs independent proof that the OS assigned the same HWND to a different live window.

### E-1: source inspection

- **Run:** GitHub GET of the cited main files, #1308 shared sources, #1189, and pinned draw.io/Electron files.
- **n:** one source inspection per cited file, with no native executions.
- **Environment:** cloud review on 2026-11-05 at the header and explicitly cited candidate commits.
- **Limits:** Mac source approval, Windows transport fixes, and source button order do not prove Windows dialog behavior.

### E-2: current platform documentation receipt

- **Run:** Context7 Windows App SDK query for dialog ownership, apartment rules, and cancellation.
- **n:** one discovery query followed by official Microsoft source confirmation.
- **Environment:** Microsoft Learn pages retrieved 2026-11-05, URLs and short quotes in D-3 through D-5.
- **Limits:** discovery returned unrelated DesktopChildSiteBridge material. Official sources confirmed the cited claims.
  No Keld callback-delivery or physical cleanup experiment ran.

## 8. Review gates triggered

- Unsafe: exact Windows COM, callback, and native dialog operations.
- Public API: path values, button indexes, actual Message checkbox input/output, option admission, and synchronous return.
- Permission model: one guard check and no selection-derived authority.
- Dependency: any additional Windows API features require the existing dependency owner.
- Wire protocol: preserve existing variants and prove unchanged framing and correlation.

All five gates remain explicit where the implementation touches their contracts. No numeric channel or error code is allocated here.

## 9. Perf impact

Use the existing transport buffers, panel capacity, and deadlines. Do not add a second ring or expand capacity to hide abandoned calls. Measure cancellation latency and
retained handles separately from user interaction time. No responsiveness or memory improvement is claimed.

## 10. Open questions, blockers & unknowns

### Q-1: modal delivery mechanism

Decided (§1 Approval scope): use the existing Windows host UI thread. Enter native modal code only after the WebView2 callback returns.
A dedicated apartment thread is not approved. It needs a spec change that records its handle and crash ownership. T-1 must still prove direct cancellation while the real dialog is active (U-1, B-2). If T-1 fails, reopen this choice.

### B-1: exact Windows amendment approval

- **Status:** closed
- **Resolution (2026-12-31):** agent decision under 0monish's delegated authority, as #478 and #564 owner. It accepts D-5's parent-only budget and the §5 Core widening. W2 acceptance is in B-4.
- **Owner:** #478/#564/W2 shared owners. The Owner part is approved (§1 Approval scope).
- **Impact:** (historical) B-1 blocked T-2 onward before its recorded acceptance. Other open gates still apply.
- **Check:** shared owners accept D-5's budget and the §5 widening.

### B-2: modal dispatch and cleanup primitive

- **Status:** open
- **Historical observation (2026-12-31):** tested on the Owner's Windows 11 PC. Tao's message hook enters the modal after the WebView2 callback returns. Cancel sends `Close(E_ABORT)` plus `WM_CLOSE`.
  Historical evidence: [#1762 `9b755a9`](https://github.com/gyldlab/keld/pull/1762#issuecomment-8235542045) did not run cases 6–7. [#1764](https://github.com/gyldlab/keld/pull/1764) records AC-10 at `1ed40a7db` plus its test fix, earlier AC-7, and AC-9 plus T-3 results on `aae184766`. W2 owner acceptance and any required current-head evidence remain pending.
  Reported receipt at tested revision: #1765 `0850ad846` (has #1762 `f333ca0b1`, #1763 `ceed7b2fb`, #1764 `dd09538a5`) passes windows_t1–t3 and idle, 23/23. #1764 `520a95ac3` adds Open cases 6–7 (deadline, pre-Show cancel), 3/3 each.
- **Owner:** W2 UI-loop owner and the #1189 Windows native implementer.
- **Impact:** T-2 and public presentation remain blocked.
- **Check:** T-1 proves the native mechanism of AC-7, AC-8 and AC-10 on the integrated route. A standalone run or a Cancel ACK cannot close B-2.

### B-3: Windows option, parent, and path oracle

- **Status:** closed
- **Resolution (2026-12-31):** agent decision under 0monish's delegated authority, as #478 compatibility owner. It accepts the first-lane refusals (D-3, D-6). The first lane maps only options that T-2 and T-3 implement; other AC-4 branches get `KELD-NATIVE-010`. More options need a spec change with pinned Electron observations.
- **Owner:** #1189 operator (B-5) with #478 compatibility owner.
- **Impact:** full option mapping and Save extension behavior remain unqualified. D-3 and D-6 decide the first-lane parent and path scope. Known gap (#1763): a path outside the selected filter group returns a typed failure, not an Electron-style reply.
- **Check:** the #478 compatibility owner records and reviews the first-lane AC-4 case list and refusals before T-2. Before expanding compatibility, commit pinned Windows Electron observations for every AC-4 branch and Save extension behavior.

### B-4: W2 and role/profile integration

- **Status:** open
- **Owner:** #1188 W2, #1187 W6 and #478/#564 shared Core dialog owners.
- **Impact:** a standalone panel cannot establish product admission, parent identity, or role teardown. T-1 cannot run.
- **Check:** FACT: #1403 (`bb54f367001bf5d21de6a58f360cfa0b4afc6dd1`) landed W2 Windows windows. No Windows dialog route exists on main.
  The Core session and DIALOG dispatch are macOS-only: `crates/keld-core/src/app_session.rs:7-12@2c3f87012d1c66c0ecc6dd1c4473785a0c71d0a2` and `crates/keld-core/src/app_session.rs:9877-9883@2c3f87012d1c66c0ecc6dd1c4473785a0c71d0a2`.
  W2 parent resolution is macOS-only: `crates/keld-core/src/app_session/window_registry.rs:895-896@2c3f87012d1c66c0ecc6dd1c4473785a0c71d0a2`. #1187 has no spec on main.
  Candidate route: #1762 (it changes `window_registry.rs` and `window_router.rs`). The W2 owner must accept it. Before integrated T-1, obtain a committed Windows dialog route accepted by the Core and W2 owners. Record each path, commit, acceptance record and test-only bridge scope. Private or uncommitted candidates do not qualify.
  Require W2 parent retention, generation and retirement. Require Core admission, custody, cancellation delivery and original CALL settlement.
  T-1 may use an owner-accepted test-only admission interface. It must preserve authenticated identity, the actual Guard and custody path, and explicit refusals.
  Record the role, profile state and refusal behavior. This does not qualify Strict or Legacy for production. These inputs do not require a W5 native pass or T-2 implementation.
  Before T-2, accept the exact-head production W2/Core/W6 interfaces and profile artifacts separately.
  Repeat integrated qualification if admission, dispatch, lifetime, Windows native source, or native build inputs change.

### B-5: native safety and operator scope

- **Status:** closed
- **Resolution (2026-12-31):** independent agent reviews approve the unsafe, public API and dependency gates of #1762 (comment 8249268941), #1763, #1764 and #1765. They are not a human sign-off; maintainer merge still applies.
- **Owner:** independent native-safety reviewer. The Owner designated the operator (§1 Approval scope).
- **Impact:** (historical) pre-approval fixture build/run restriction. Only the recorded scope applies; no production authorization is inferred.
- **Check:** Operator: the Owner's Windows 11 PC (Home 10.0.26300), with a fresh GH-1189 claim and an exclusive device slot.
  An independent review approves the exact source, manifest, Cargo features, unsafe calls, process custody and FFI plan, as `crates/keld-wv/examples/AGENTS.md` requires.

### B-6: synchronous shared facade admission

- **Status:** closed
- **Resolution (2026-12-31):** 0monish, #564 author, accepted Windows use of the facade and owns T-3 (#564 comment).
- **Owner:** #564 and the existing API/WorkerLink owners.
- **Impact:** (historical) B-6 blocked T-3 before the recorded decision. Current qualification remains separate.
- **Check:** FACT: the existing-link facade is on main: `packages/@keld/api/src/app.ts:1081-1094@2c3f87012d1c66c0ecc6dd1c4473785a0c71d0a2`.
  #564 owners accept its Windows use and designate the implementation owner before T-3.
  T-3 produces AC-5, AC-6, and AC-9 evidence afterward. Those results gate claims, not task entry.

### B-7: app artifact and continuation prerequisites

- **Status:** open
- **Owner:** #1183 artifact owner and #1184/#1185 IPC/navigation owners.
- **Impact:** T-4 cannot qualify the real save/close path from isolated dialog tests.
- **Check:** bind the approved Windows artifact and working save/draft result path before the app run.

### U-1: native cancellation during real modal execution

HISTORICAL EVIDENCE (2026-12-31): Open and Message cancellation was reported on earlier revisions. Current integrated-route acceptance remains pending under B-2 and B-4.

### U-2: application recovery after a thrown dialog failure

UNKNOWN: the pinned app recovers its private close state after every typed runtime failure. Do not synthesize Cancel or clear private app state in the Host. The app/compat
owner must qualify recovery before claiming repeated dirty-close after faults.
