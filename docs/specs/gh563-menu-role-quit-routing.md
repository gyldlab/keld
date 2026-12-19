# Spec: Menu role quit routing into the app quit owner
- Status: draft
- Tracker: GH-563
- Owner: @0monish (approval pending)
- Updated: 2026-12-11
- Pin: 0eb3ce203187f35c5276a4237189c906a5220d5a

Source baseline: `0eb3ce203187f35c5276a4237189c906a5220d5a`
Publication: grouped future implementation pack (#517). Documentation only, do not merge.

## 1. Goal & non-goals

Route native menu Quit and its Cmd+Q key equivalent into GH451's cancelable transaction. Dirty windows can veto. No adapter directly terminates the process.

Non-goals: GH451 owns before-quit/will-quit/sweep semantics. GH480 owns menu installation and other roles. Generic item click
callbacks remain GH556.

## 2. Spec refs

- [Owning issue GH-563](https://github.com/gyldlab/keld/issues/563) and its latest public owner decisions.
- [Architecture
05](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/docs/architecture/05-webview-and-native.md):
native ownership, engine boundary and capability separation.
- [Lifecycle
owner](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/crates/keld-core/src/lifecycle.rs).
- [Current
facade](https://github.com/gyldlab/keld/blob/0eb3ce203187f35c5276a4237189c906a5220d5a/packages/@keld/electron/src/app.ts).
- [Scoped native intent decision](https://github.com/gyldlab/keld/issues/563#issuecomment-6563533459).
- [Pending role-quit cell ownership](https://github.com/gyldlab/keld/issues/563#issuecomment-6386193487).
- [Menu owner
draft](https://github.com/gyldlab/keld/blob/83ded4df3c2355d69bf88d6f4202749febd40eb1/docs/specs/gh480-guarded-macos-application-menu.md).

Verified baseline: The published scoped decision allows a single QuitRequested lifecycle payload for the selected original
developer demo and D2 preflight. It explicitly excludes full will-quit, multiwindow and Dock semantics. This future pack preserves
that scope and specifies the later adapter acceptance.

All proposed API, schema, ownership and permission changes below are future contracts. This documentation PR changes no runtime
boundary and approves none of those changes.

## 3. Acceptance criteria

### AC-1: Route native menu Quit through the app coordinator

- **Given:** The current menu owner is qualified. The GH451 implementation is approved. No Quit transaction is active.
- **When:** The user selects Quit from the installed native menu.
- **Then:** The installed role adapter dispatches exactly one intent to GH451. The menu callback makes no direct native terminate call.
  `before-quit` runs once for the new transaction. Repeated intents follow AC-6.
  For a clean multiwindow attempt, observe each GH531 close and the approved GH451 completion order.
- **Negative control:** Call native terminate directly from the menu callback.
- **Single fault:** Replace the coordinator dispatch with direct native termination.
- **At-risk precondition:** A valid menu Quit activation occurs while the app can still veto.
- **Expected RED:** The route assertion fails even if the veto runs and the window and app survive.

Check the clean menu and Cmd+Q paths separately with two eligible windows. Reuse GH451 AC-2's close and receipt observations.

### AC-2: Preserve the dirty-window close veto

- **Given:** An unsaved window can veto its normal close request.
- **When:** The user selects Quit from the native menu.
- **Then:** Its close listener can veto. The vetoed request does not destroy that window or commit terminal cleanup.
  The window and app survive if no separate terminal operation has committed.
  A separately committed terminal winner retains its cause and cleanup under GH-451 and GH-523.
- **Negative control:** Destroy the window without the GH531 close handshake.
- **Single fault:** Bypass the GH531 close handshake for this menu intent.
- **At-risk precondition:** The unsaved window is alive when menu Quit enters GH451. No separate terminal operation has committed.
- **Expected RED:** The native window disappears despite the dirty-window veto.

Check a separate committed Exit in a distinct case. Attribute cleanup and process status only to the terminal winner.

### AC-3: Give Cmd+Q the same veto behavior

- **Given:** The same unsaved-window fixture has the installed native role-Quit item.
- **When:** The user presses Cmd+Q.
- **Then:** Cmd+Q activates the installed role-Quit item. Its adapter dispatches exactly one intent to GH451.
  The key callback makes no direct native terminate call. Apply the AC-2 veto and separate-winner conditions unchanged.
- **Negative control:** Let the key equivalent bypass the role adapter.
- **Single fault:** Route the Cmd+Q key callback directly to native termination.
- **At-risk precondition:** The installed menu and active dirty window admit a real key-equivalent activation. No separate terminal operation has committed.
- **Expected RED:** The route assertion fails even if the veto runs and the window and app survive.

### AC-4: Refuse stale menu activations

- **Given:** An old menu stamp, retired app link or pre-Ready owner is no longer qualified.
- **When:** That native menu activation arrives.
- **Then:** The adapter refuses it without native termination or dispatch to a successor.
- **Negative control:** Trust the old menu's captured role without checking the current installed owner.
- **Single fault:** Skip the current installed-menu stamp check.
- **At-risk precondition:** A retired menu callback remains callable after the active owner changes.
- **Expected RED:** The stale activation reaches the successor or terminates the app.

Hold the event write after initial validation. Change the installed menu before publication. Require zero intents for that activation.
Repeat with app link retirement. Require zero intents on the retired link and its successor.
Require the existing menu owner authorization acceptance, including its approved refusal outcome, before qualifying this criterion.

### AC-5: Keep full role-Quit acceptance pending without native proof

- **Given:** The available evidence covers only GH480 or scoped D2 support.
- **When:** The GH563 full role-Quit cell is evaluated.
- **Then:** It remains pending fail with GH563 as its implementing ticket.
- **Negative control:** Flip the full role-Quit verdict after a mock intent or the narrow demo alone.
- **Single fault:** Promote the cell to pass using only a synthetic role-intent result.
- **At-risk precondition:** The menu surface exists, but no native menu/key-equivalent veto run has qualified.
- **Expected RED:** The full role-Quit cell incorrectly reports pass without the required native proof.

### AC-6: Coalesce repeated native quit intents at GH451

- **Given:** A valid quit is active and a nested or repeated native menu intent arrives.
- **When:** The adapter delivers that intent to GH451.
- **Then:** GH451 coalesces it, and the adapter creates no second close sweep.
  A repeat from a concluded attempt cannot initiate a fresh Quit. The current coordinator owns the disposition.
- **Negative control:** Maintain a second quit-in-progress state machine in menu code.
- **Single fault:** Let the menu adapter start another sweep on a nested Quit.
- **At-risk precondition:** A second valid intent arrives before the first transaction ends.
- **Expected RED:** The second intent starts an extra before-quit or window close sweep.

Check a repeat associated with the active attempt that reaches the coordinator after veto. Require no fresh attempt from that repeat.
Check a distinct eligible user request after veto as a positive control. Observe exactly one fresh attempt.
Q-1 requires joint approval of the exact association and disposition before this criterion can qualify.

## 4. Design

### 4.1 Native intent adapter

Bind each activation to the installed menu stamp and the exact authenticated Main link. Check the same menu stamp and qualified
Ready owner at the existing lifecycle event write. Refuse an activation whose menu or link no longer owns publication.
Preserve the existing final menu Guard authorization required by the scoped owner decision.
The adapter owns validation and routing only. GH451 owns coalescing, exceptions, veto and all terminal decisions.
The proposed delayed-repeat rule belongs to GH451. Preserve association with the original attempt until disposition.
A repeat of a concluded attempt is not a fresh user request. Do not start another transaction from that repeat.

### 4.2 Preserve scoped wire decision

The published local decision appends unit QuitRequested as tag 2 while preserving Ready 0 and LastWindowClosed 1. That is a scoped
owner record, not proof that current main contains the payload. Before implementation, reconcile the current generated schema and
any concurrent amendments. Never independently reuse a numeric tag.
The existing unit payload alone does not establish attempt association across delayed delivery.
Q-1 must approve and qualify the necessary owner contract before enabling the broader path.
Do not infer a new allocation or introduce another menu coordinator.

### 4.3 Runtime and retirement

Native menu actions occur on the UI owner, then pass through the existing bounded writer/event path. Retired link/menu activation
is terminally refused and not transferred to a successor. No new transport, renderer CompatSource principal, generic MenuSource or
permission is needed.

### 4.4 Migration and cell ownership

Keep the recorded three-stage cell transition. Initially the menu surface is absent and the GH563 cell is pending fail.
In the GH480 implementing PR, re-record that cell with the real typed unsupported diagnostic.
Require zero window/native termination and no false before-quit. Keep pending fail and GH563 as implementing ticket.
Only GH563 may mark pass after the full native menu and Cmd+Q acceptance. Preserve the limited original-app approval.
Full GH451 behavior must be approved separately before this broader cell can pass.

### 4.5 Evidence and implementation admission

Use the cited immutable source and re-read live owner claims before implementation. A public issue receipt is reported evidence,
not a test run performed by this drafting session. Reuse current owners and generated contracts. Approval of this draft must not
silently approve an upstream draft dependency. Keep each unavailable native or policy prerequisite visible.
Before GH563 implementation lands, record the [KEL-127 owner's G2 entry reading](https://github.com/gyldlab/keld/issues/476) required by GH563.
Analysis, draft specifications and scratchpad work may proceed.

## 5. Boundaries

Future changes stay in the existing native menu producer, generated lifecycle payload/receiver and facade adapter. Do not own the
app quit state, registry close state or other menu roles.

This specification owns GH-563. The grouped draft PR contains six specifications, three engineering notes and seventeen fixture, evidence and regression-test files. No production runtime changes.
Shared policies, architecture, generated schemas, code and unrelated work remain with their existing owners.

## 6. Tasks

### T-1: Reconcile menu and lifecycle contracts

- **Blocked by:** none

- [ ] Reconcile the current menu/lifecycle schemas with the preserved scoped decision. Add pending stage-transition fixtures.
- [ ] Obtain the approved GH451 contract and exact joint owner decisions required by Q-1.
- [ ] Reconcile the existing final menu authorization obligation with its owner. Do not change the authorization mechanism.

### T-2: Connect validated menu intent to GH451

- **Blocked by:** T-1, Q-1, #451 T-2

- [ ] Require qualified GH480 menu installation and its pending-cell handoff before adapter integration.
- [ ] Wire the validated native role intent into GH451 using existing transport and retirement checks.

### T-3: Qualify native menu and key equivalent

- **Blocked by:** T-2

- [ ] Run real menu and Cmd+Q dirty-window fixtures and the existing duplicate/stale/pre-Ready controls.
- [ ] Qualify clean menu and Cmd+Q multiwindow completion under GH451 AC-2 and GH563 AC-1.
- [ ] Observe natural exit after the required callbacks and receipts.

### T-4: Update GH563 acceptance cell with native receipts

- **Blocked by:** T-3

- [ ] Update only the GH563 cell with exact source, device and receipts once all required behavior is proved.

## 7. Test plan & evidence

Every AC has a distinct observable and negative mutation in section 3. Map the resulting tests and evidence rows to GH-563.
Preserve pending-fail/unknown status until the actual implementing commit passes the relevant fixture.

A facade call or synthetic JS event does not prove AppKit menu routing. Capture actual menu/key-equivalent source, installed role adapter dispatches,
and direct native terminate calls. Observe before-quit, close/veto, native window survival and process state. Check the separate terminal winner in AC-2 and AC-3.
Check delayed repeats and distinct post-veto requests under AC-6. Keep Dock acceptance separate under GH451.

Documentation validation in this batch covers immutable reference/readback, all ten sections, independent controls,
source-versus-proposal wording and file limits. Runtime, native and original-app tests are planned, not executed. GitHub CI status
belongs to the exact published head. A documentation-only green run does not prove platform behavior.
The user restricted this session to GitHub. Local `just ci`, native execution, hooks and machine session closeout were not run.
Official upstream GitHub sources were used within that source restriction. No Context7 or external-machine evidence is claimed.

### E-1: Pinned GH480 menu source inspection

- **Run:** `git show 83ded4df3c2355d69bf88d6f4202749febd40eb1:docs/specs/gh480-guarded-macos-application-menu.md` and inspect role-Quit scope.
- **n:** 1 pinned source revision.
- **Environment:** Git repository with GH480 pin `83ded4df3c2355d69bf88d6f4202749febd40eb1`. Documentation review only.
- **Limits:** The source documents role ownership. It does not prove Cmd+Q, AppKit routing, veto or natural exit.

### E-2: Planned GH-563 native menu acceptance

- **Run:** Not executed. Run distinct AC-1 through AC-6 menu, key-equivalent, veto and retirement fixtures.
- **n:** 0 native acceptance runs.
- **Environment:** Qualified installed macOS menu, real owner and implementing commit must be recorded at execution.
- **Limits:** Scoped D2 and GH480 evidence cannot pass the full role-Quit cell.

## 8. Review gates triggered

Adapter alone introduces no new boundary. Any changed lifecycle payload invokes its existing wire/public-API gate. Full GH451
approval remains prerequisite.

Status remains draft. Implementation admission requires the exact owning decisions in section 10 and approval of this contract.
Draft PR publication is not that approval.

## 9. Perf impact

One existing lifecycle event per admitted intent. Existing bounded coalescing handles repeats. No new queue, timer or startup work
is proposed.

No numerical product performance claim is made without a reproducible pinned workload, environment and receipt.

## 10. Open questions, blockers & unknowns

### Q-1: Payload and GH451 contract

Reconcile the scoped payload with current generated contracts and the full GH451 approved target.
Jointly adopt the delayed-repeat disposition and exact attempt association with GH451 and IPC owners.
Preserve scoped legacy behavior until the broader contract qualifies.

### Q-2: Installed menu and Cmd+Q acceptance

Qualify installed menu and Cmd+Q routing on the selected macOS source/device before claiming pass.
Record the existing menu owner authorization acceptance evidence. Keep broader activation pending without that proof.

### U-1: Full role-quit acceptance remains unverified

E-2 is unrun. The original scoped decision does not establish multiwindow, Dock or terminal acceptance.

Independent review must refute or fix concrete findings on the published revision. Remaining platform qualification is an
acceptance gap, not evidence of a completed feature.
