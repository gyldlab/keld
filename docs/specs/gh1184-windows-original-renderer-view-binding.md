# Spec: Windows original renderer view binding

- Status: draft
- Tracker: GH-1184
- Owner: @0monish, GH531 Window Registry contract authority
- Updated: 2026-12-31
- Pin: 16a9545ccc417b72b2f0508520c360f9fd5e2ced

## 1. Goal & non-goals

The proposed outcome is to bind each selected Windows original WebView to its logical Window. On a qualified implementation, the unchanged XML app receives the genuine `WebContents` sender and can reply to the exact source.

Reuse the existing document, permission, writer, ledger and ownership boundaries. Keep other Window dialects and the public Electron facade intact. Recovery of a registered route on a surviving document remains outside this proposal.
**UNKNOWN:** No recorded owner decision assigns that recovery. A GH1184 owner decision settles it. **FACT:** The [GH1404 runtime scope](https://github.com/gyldlab/keld/blob/76f891c806d419f6772a1ad44beca54b48b45660/docs/specs/gh1404-macos-local-app-packaging/04-runtime.md#L8-L12) keeps existing recovery ordering and names no such owner.

## 2. Spec refs

- **FACT:** [GH531](https://github.com/gyldlab/keld/issues/531) owns the Window pair and replay. Its approved [recovery rule](https://github.com/gyldlab/keld/blob/9a1559f3c0a5b7174144b6351d6a86985628dbb7/docs/specs/gh531-window-registry-close-state-machine.md#L291-L295) requires the full Created census first.
- **FACT:** [GH540 exact approval](https://github.com/gyldlab/keld/issues/540#issuecomment-6371793024) owns DATA and CONTROL. Sections 4.8 and 4.9 separate applied state and deferred dispatch.
- **FACT:** [GH1184 approved Windows XML scope](https://github.com/gyldlab/keld/issues/1184#issuecomment-6801094337), [GH1185](https://github.com/gyldlab/keld/issues/1185) and [GH1188](https://github.com/gyldlab/keld/issues/1188) own selected preload, native navigation and the Windows window adapter. Architecture 02 section 2 owns framing. Architecture 03 owns default-deny.
- **FACT:** The pinned main defines the logical pair at `crates/keld-ipc/src/window.rs:27`. The published Windows candidate allocates the physical view independently at #1531 `crates/keld-wv/src/webview2/view_build.rs:277@1a8325d4262ea5cab5799aa2ecdb1987b2512e71`.
- **FACT:** Window event ordinals are 0 through 10 in both the published candidate at #1531 `crates/keld-ipc/src/window.rs:95@1a8325d4262ea5cab5799aa2ecdb1987b2512e71` and main at `crates/keld-ipc/src/window.rs:93@3ab1ec545d3b5cb31877ccd3f3ee3c99345f4c1d`.
- **UNKNOWN:** The final shared base has not reconciled the qualified GH1185 finish at 11 or confirmed ordinal 12 is free (B-3).

## 3. Acceptance criteria

### AC-1: Independent identities select the genuine sender

- **Given:** Two actual selected views load the same URL at equal generations. Each physical identifier differs from its logical identifier.
- **When:** Each preload sends a granted topic. The main role replies to each original source.
- **Then:** Each handler receives its genuine `WebContents` and authentic URL. Each view receives only its own reply.
- **Negative control:**
  - **Single fault:** Select the physical view by the logical identifier.
  - **At-risk precondition:** The fixture observes distinct physical and logical identifiers independently.
  - **Expected RED:** The exact sender identity or addressed reply fails.

### AC-2: Creation and recovery preserve their ordering

- **Given:** A native Create succeeds. Two previously bound original views survive a separate role replacement. Exactly one has a permitted recovered document observation.
- **When:** Publish Create success and the authenticated successor's Subscribe replay. Repeat Subscribe.
- **Then:** Creation sends Created, binding, then its reply. Recovery sends all Created facts in creation order. Each permitted document fact follows its own view binding. All replay facts precede the reply. Repeated Subscribe adds no duplicate facts. Adopt preserves the pair.
  Retain evidence of exactly one binding per eligible survivor before the reply, including the survivor without a recovered document observation.
- **Negative control:**
  - **Single fault:** Send the first binding before the last surviving Created fact.
  - **At-risk precondition:** Two eligible survivors exist in distinct creation order.
  - **Expected RED:** The captured stream has a binding inside the Created census.

### AC-3: A held delivery cannot follow document replacement

- **Given:** A and B use one physical view. The same role stays active. Hold one admitted A delivery. B later has a fresh commit, registration and the exact grant.
- **When:** Commit B, release the held A delivery, then send a fresh B message. Test old event reply and old current-main delivery separately. Also exercise late A retirement after B commit.
- **Then:** B observes only the fresh delivery. Late A retirement preserves B. The tests keep role authority live throughout.
- **Negative control:**
  - **Single fault:** Remove final document and lease revalidation for the held delivery.
  - **At-risk precondition:** B's exact writer, role and grant can accept the same topic.
  - **Expected RED:** The final native handoff carries A's lease while B is the committed document. Observe the handoff before the preload credential check. Keep the raw B counter as a separate live oracle.

### AC-4: Binding grants no registration or topic authority

- **Given:** Created and the binding are visible. Hold qualified Committed or Registered in separate runs. The current topic is granted.
- **When:** Attempt delivery before releasing each held receipt. Then complete qualification and try again.
- **Then:** Both early attempts cause zero native effects. A qualified attempt reaches the intended view.
- **Negative control:**
  - **Single fault:** Admit final delivery from the physical pair alone.
  - **At-risk precondition:** The writer and role are live and the pair already exists.
  - **Expected RED:** The final native admission witness appears before the required receipt.

### AC-5: The codec preserves previously defined records

- **Given:** Literal controls cover zeroes, truncation, overflow, trailing bytes and a free ordinal after final-base census.
- **When:** The supported Rust and TypeScript receive entry points decode those controls. Test the earlier installed decoder separately.
- **Then:** The new codec accepts `0c 07 ac 02 05` as logical pair (7,300) and physical view 5. The earlier decoder refuses it. Previously defined records keep their bytes. The new decoder refuses a still unallocated ordinal.
- **Negative control:**
  - **Single fault:** Omit the nonzero check for one identity field. Repeat independently for all three fields.
  - **At-risk precondition:** Each payload has only that zero identity and is otherwise valid.
  - **Expected RED:** The decoder accepts a zero identity at that entry point.

### AC-6: The binding has a hard received limit

- **Given:** An overlong tag encodes ordinal 12 before the complete maximum tuple.
- **When:** Receive `8c 00 ff ff ff ff 0f ff ff ff ff ff ff ff ff ff 01 ff ff ff ff 0f` through each supported raw entry point.
- **Then:** The 22-byte record refuses before the mirror sees it. The equivalent 21-byte canonical record succeeds.
- **Negative control:**
  - **Single fault:** Remove the raw size check for detected ordinal 12.
  - **At-risk precondition:** The payload fits the general WINDOW limit and its fields are valid.
  - **Expected RED:** The decoder accepts the oversized binding.

### AC-7: WorkerLink applies observations before DATA

- **Given:** The stream holds Created, binding, qualified commit, matching DATA and a blocking-call reply. Bun main is inside the real blocking call.
- **When:** WorkerLink applies through the reply watermark while the fixture holds user dispatch.
- **Then:** The exact pair and document exist at the DATA state applier and immediately after call return. User callback count remains zero at both cuts. Deferred dispatch receives the genuine sender.
- **Negative control:**
  - **Single fault:** Move commit application into the deferred Window listener.
  - **At-risk precondition:** The real ordered stream arrives before the blocking call returns.
  - **Expected RED:** One of the state observations lacks the committed document. A later successful handler does not satisfy this check.

### AC-8: An old publisher cannot acquire successor custody

- **Given:** The actual source capture yields an old caller for an Open view. The successor can own that view. Final admission can be probed in isolation if the live publication turn excludes that overlap.
- **When:** Present the stale capture to final admission. Separately retire the original role with its genuine writer stalled and let that operation settle before successor replay.
- **Then:** Stale admission refuses. The live old write follows its own retirement. Only the successor's own replay appears on its link. The old ledger receives no new credit.
- **Negative control:**
  - **Single fault:** Reconstruct the target from the latest caller at final admission.
  - **At-risk precondition:** The probe sees an exact stale capture and a different active caller. The live run separately records old turn release.
  - **Expected RED:** The probe returns a successor target for the old capture.

### AC-9: A neighboring topic remains ungranted

- **Given:** An active view has the literal `el:mainResp` grant. A raw page observer counts that topic and the adjacent `mainRespx` literal.
- **When:** Submit well-formed outbound DATA for each literal to the same registered view.
- **Then:** The exact topic reaches the view. The neighbor returns the existing Guard denial with zero native effects. A granted follow-up succeeds.
- **Negative control:**
  - **Single fault:** Omit the exact topic check at Host-to-renderer DATA admission.
  - **At-risk precondition:** The neighboring topic passes shape, role, view, lease and capacity checks.
  - **Expected RED:** The raw page observes the neighboring topic.

### AC-10: A successor starts unregistered on a surviving view

- **Given:** An authenticated replacement takes over a view with a live original lease.
- **When:** Replay and adopt the view. Attempt both delivery directions before and after Adopt. Then qualify a fresh document.
- **Then:** Replay and Adopt preserve the pair. The successor gains no route until fresh qualified commit and registration. The fresh document can deliver.
- **Negative control:**
  - **Single fault:** Initialize successor registration from the surviving lease at replay.
  - **At-risk precondition:** The old lease, new role and exact topic grant are valid.
  - **Expected RED:** The successor is registered before fresh qualification.

### AC-11: Deferred DATA keeps its original sender

- **Given:** The real link applies DATA for A. Hold its dispatch as Bun applies later state.
- **When:** Apply A retirement and B commit. In a separate case call synchronous Destroy with another selected window still open. Then release A's dispatch.
- **Then:** Navigation keeps the same `WebContents` object. Destroy keeps the original facade available to the deferred event. Both return null `senderFrame` and keep valid old replies inert. B receives no old effect and can receive fresh granted DATA. Destroyed preserves public tombstone order.
- **Negative control:**
  - **Single fault:** Resolve the deferred sender from the live facade map in the Destroy case.
  - **At-risk precondition:** Synchronous Destroy removed the original facade before A's deferred dispatch. A different view remains live.
  - **Expected RED:** A's genuine sender disappears or changes.

### AC-12: The exact provider reaches the actual Bun generation

- **Given:** A qualified Host, CLI and packed SDK launches the real initial and successor roles. A valid earlier provider is also available.
- **When:** Test initial and successor provider mismatch. In separate cases change the provider after Host admission and before consumption.
- **Then:** Only the qualified generation can receive the binding or selected authority. An earlier source refusal counts if it identifies the mismatch and no selected bytes arrive. Other dialects preserve their existing behavior.
- **Negative control:**
  - **Single fault:** Remove one generation's effective exact-provider custody check.
  - **At-risk precondition:** The positive tuple works. The owner probe reaches the targeted check with the wrong provider while all its other admission inputs are valid.
  - **Expected RED:** That owner accepts incompatible bytes. An end-to-end zero-frame check remains independent. Exercise actual consumption after the last check with all other prerequisites observed.

### AC-13: An opening window stays outside successor replay

- **Given:** The native WindowBuilt result is held before its publication turn. Its entry remains Opening.
- **When:** Retire the old role, replay on the successor, then release the held result.
- **Then:** The replay excludes the opening window and its binding. The original candidate follows checked native teardown.
- **Negative control:**
  - **Single fault:** Include the retired build's teardown-only entry in the replay census.
  - **At-risk precondition:** Role retirement has fenced the original build. No Created transition was admitted when the successor subscribes.
  - **Expected RED:** The successor sees the uncommitted pair.

### AC-14: The frame getter keeps the original document generation

- **Given:** A and B share one live `WebContents`. The link has applied an A DATA record and holds user dispatch.
- **When:** Apply A retirement and B commit. Dispatch A. Then dispatch a separately granted B record.
- **Then:** Both events identify the same facade. A's getter returns null. B's getter returns B's authenticated frame. Application handlers still observe each exact record once.
- **Negative control:**
  - **Single fault:** Resolve `senderFrame` from the current document on the physical view.
  - **At-risk precondition:** B is current and its frame is readable before A dispatches.
  - **Expected RED:** The getter returns B's frame for retained A DATA.

### AC-15: Qualified receipts name the same lease

- **Given:** On one real view, retain a commit receipt for A and a later registration receipt for B. The role and topic grant stay live.
- **When:** Present both receipts to the readiness join in each arrival order. Then present B's matching commit and registration.
- **Then:** The mixed pair has zero admissions. B's matching receipts can admit delivery.
- **Negative control:**
  - **Single fault:** Remove the exact lease equality check at the join.
  - **At-risk precondition:** Both qualified receipts reach the join while later native fences remain independent.
  - **Expected RED:** The owner reports readiness from two distinct leases.

### AC-16: Partial publication preserves an eligible survivor

- **Given:** The Registry accepted BuildOk. An independent native witness identifies the same Open view.
- **When:** Hold the Create reply before admission. Cause recoverable role loss at each publication point in a separate run.
  1. Refuse admission of the first Created record before the primary writer accepts it. The writer makes no physical attempt.
  2. Admit the first Created record. The primary writer attempts it and reports `OutcomeUnknown`. Observe old-link bytes independently.
  3. Created has a positive receipt and the writer has not offered the binding.
  4. Created has a positive receipt. The primary writer attempts the binding and reports `OutcomeUnknown`. Observe old-link bytes independently.
  5. The binding has a positive receipt.
- Release the old publication turn before the authenticated successor subscribes.
- **Then:** The original link receives zero correlated success frames. Without a positive Created receipt, the original writer offers zero binding frames. The same WindowRef and physical view survive. The successor receives one Created and one binding for that view in its ordered replay. It receives no old reply.
- **Negative control:**
  - **Single fault:** Treat the partially published Open entry as Opening at original role retirement.
  - **At-risk precondition:** The first Created write reports `OutcomeUnknown`. The Host grants recovery. The view has no independent close or release. The successor's Subscribe succeeds.
  - **Expected RED:** The same WindowRef and view fail to appear together in successor replay.

### AC-17: Session end releases a partially published view

- **Given:** The Registry accepted BuildOk. Use all five publication points from AC-16.
- **When:** The Host accepts session end instead of recoverable role loss while the original Create reply remains unadmitted.
- **Then:** The original link receives zero correlated success frames. Without a positive Created receipt, the original writer offers zero binding frames. The Registry changes the same entry to Closing and issues one teardown command for its view. Observe the checked native release separately. The entry never enters replay.
- **Negative control:**
  - **Single fault:** Omit the Registry's per-entry teardown command for this Open window.
  - **At-risk precondition:** Observe the exact Core command boundary before terminal native cleanup can mask the omission.
  - **Expected RED:** Core issues no DestroyWindow command for that view. Later release cannot satisfy this command check.

### AC-18: An unproved reply remains with its original writer

- **Given:** The original writer has positive Created and binding receipts. It has admitted the Create reply for the same exact correlation.
- **When:** The actual writer reports an unknown reply outcome. Recover only through an authenticated successor that the existing Runtime admits.
- **Then:** Preserve the original outcome and its custody. Record any old-link bytes independently. If recovery is admitted and the view remains eligible, replay one fresh Created and binding for its same pair. Never complete or retry the old reply on the successor.
  The positive case requires evidence of successful recovery of the same eligible view, separate from evidence of the original writer outcome. An unobserved or inapplicable recovery does not satisfy it.
- **Negative control:**
  - **Single fault:** Reissue the original correlation as a successful reply when the successor subscribes.
  - **At-risk precondition:** The original writer retained the unknown outcome. The same view can replay. The successor uses a distinct correlation during the observation.
  - **Expected RED:** The successor link carries a reply for the retired original call.

### AC-19: Unproved binding cannot authorize a Create reply

- **Given:** The original writer has a positive Created receipt. The selected binding has no positive write receipt.
- **When:** Exercise the reply decision in the existing publication owner. Use an owner probe if actual write failure first retires the caller.
- **Then:** The owner never offers correlated Create success for that binding. Its writer-failure and native-custody dispositions remain independent.
- **Negative control:**
  - **Single fault:** Omit the positive binding receipt check at the reply decision.
  - **At-risk precondition:** The source and correlation are otherwise eligible. A positive binding receipt exercises the successful admission path separately.
  - **Expected RED:** The origin offers correlated success without a proved binding.

### AC-20: Replay distinguishes closes before and after role loss

- **Given:** A surviving selected view has a pending close when its old role is lost. In a separate run, the same kind of view is Open at loss and gets a native close during the recovery gap.
- **When:** The Host grants recovery and the authenticated successor subscribes.
- **Then:** In the first run, the old pending close follows the GH531 abandoned-close rule and is not delivered to the successor. In the second run, the native close remains pending and the successor receives its sequence in `Created.pending_close`. No close event writes to the retired link.
- **Negative control:**
  - **Single fault:** Apply the role-loss abandoned-close rule to the new recovery-gap close.
  - **At-risk precondition:** The gap close became pending on an otherwise replay-eligible survivor; no later close or teardown supersedes it.
  - **Expected RED:** The successor's Created fact loses the exact new pending close.

### AC-21: The mirror rejects a physical view already bound to another window

- **Given:** Feed two distinct live Created pairs through the actual WorkerLink to the canonical Window mirror.
- **When:** Bind the first pair. Send a valid binding for the second pair with the same physical view.
- **Then:** The mirror takes the existing terminal `KELD-IPC-005` path before the second association or its listener dispatch. A separate run with distinct physical views applies both bindings.
- **Negative control:**
  - **Single fault:** Remove only the mirror's check for an existing binding to another live pair.
  - **At-risk precondition:** Both pairs are live. Both records pass codec checks and reach the same mirror.
  - **Expected RED:** The mirror applies the second association without terminating the link.

**UNKNOWN:** AC-21 checks two distinct WindowRefs, not a document A-to-B rebind on one WindowRef and physical view. D-1's binding carries no document identity, so it cannot distinguish an identical repeat from a later-document offer. See B-5.

### AC-22: The normal XML app launch uses the selected binding

- **Given:** Start the unchanged pinned draw.io app through normal `keld dev` with the matched Windows tuple.
- **When:** The selected page sends `app-load-finished` and the app handles the matching window load.
- **Then:** The main listener receives the genuine `WebContents` and authenticated frame. The app's `args-obj` response reaches that exact original view and document. Observe the existing listener's `loadArgs` call in the original document independently of the Host send.
  The AC-22 receipt identifies the immutable unchanged app candidate and matched Windows tuple. It correlates evidence of the applied selected association and the expected original-document arguments within the same run.
- **Negative control:**
  - **Single fault:** Drop the app's `args-obj` delivery after its normal admission to the exact original view.
  - **At-risk precondition:** The app has sent the response. The same admitted view, document and listener stay live.
  - **Expected RED:** The original document shows no receipt of that response.

**FACT:** The pinned original draw.io desktop registers process-global `ipcMain.once('app-load-finished')` handlers in three window creation paths ([lines 1761-1762](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js#L1761-L1762),
[lines 1814-1815](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js#L1814-L1815), and
[lines 2172-2173](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js#L2172-L2173)). The source warns about cross-window event capture (retrieved 2026-12-08).

**UNKNOWN:** AC-22's one-window sequence does not establish the two-window ordering case. See B-6.

## 4. Design

### D-1: Physical association on WINDOW

The Registry owns the logical pair. The native View owns its physical identifier. Publish one selected observation to the current authenticated Runtime link.

Append `WindowEventValue::OriginalRendererViewBound { window: WindowRef, webview: u32 }` on WINDOW. Approval covers ordinal 12 while it remains free on the final shared base. A collision requires new vectors and refreshed approval. Preserve previously defined events, requests, replies, framing and HELLO.

| Element | Postcard order | Bound |
| --- | --- | --- |
| Variant | Unsigned varint 12 | Hex `0c` |
| `window.id` | Unsigned varint u32 | Nonzero |
| `window.incarnation` | Unsigned varint u64 | Nonzero |
| `webview` | Unsigned varint u32 | Nonzero |

Use `EVENT`, flags 0, WINDOW channel 5 and correlation 0. The literal for `(1,258,7)` is `0c 01 82 02 07`. The canonical maximum is `0c ff ff ff ff 0f ff ff ff ff ff ff ff ff ff 01 ff ff ff ff 0f`.

Check the 21-byte received limit for detected ordinal 12 before field decode. Count the original tag bytes. Share the existing discriminant reader. Each supported raw receive entry point must enforce the same bound. A decoded value alone cannot prove the received size. Preserve unrelated Window and COMPAT receive limits.

### D-2: Publication and replay

Use the actual WindowBuilt result and existing publication turn. Send Created and then binding. Require positive write receipts for both before admitting the correlated Create reply. Recheck the exact entry, physical view and role at final admission.

Send the whole Created census first in recovery under the existing Subscribe turn. Send each permitted document observation after its own qualified binding. Complete replay before the acknowledgment. Duplicate Subscribe remains idempotent. Only qualified Open or ClosePending entries can participate. Adopt preserves exact association.

The Registry can replay a surviving association independently of the retired caller. The current successor remains unregistered until fresh qualified commit and registration. Surviving-document route recovery waits for the owner decision in section 1.

Preserve the original writer outcome if publication fails or its receipt is unproved. Withhold later correlated success. If the reply write was attempted and its outcome is unknown, keep the exact writer's failure custody. An unknown receipt provides no proof of delivery. Never reissue the original success from replay.

This table owns the publication lifetime of one selected entry. Accepted BuildOk changes Opening to Open before publication. "Unproved" means refused, `OutcomeUnknown` or not yet receipted.

| State \ Event | Positive receipt | Unproved write | Role loss or Bun crash, recovery granted | Session end accepted | Native close | Successor Subscribe |
| --- | --- | --- | --- | --- | --- | --- |
| Opening | n/a | n/a | Late-build teardown (AC-13) | Late-build teardown (AC-13) | GH531 Opening rule | Excluded |
| Open, Created unproved | Offer binding | Phase unchanged; no binding offer | Survivor (AC-16) | Closing (AC-17) | GH531 close rule | n/a |
| Open, Created proved | Admit reply | Phase unchanged; no success (AC-19) | Survivor (AC-16) | Closing (AC-17) | GH531 close rule | n/a |
| Open, bound | Reply done | Old writer keeps reply custody (AC-18) | Survivor (AC-18) | Closing (AC-17) | GH531 close rule | n/a |
| Survivor | n/a | n/a | n/a | Closing (AC-17) | Pending; carried in `Created.pending_close` (AC-20) | Created census, then binding; unregistered (AC-2, AC-10) |
| ClosePending at loss | n/a | n/a | n/a | Closing | n/a | [Abandoned-close rule](https://github.com/gyldlab/keld/blob/9a1559f3c0a5b7174144b6351d6a86985628dbb7/docs/specs/gh531-window-registry-close-state-machine.md#L809-L810), then replay (AC-20) |
| Closing or Destroyed | n/a | n/a | n/a | n/a | n/a | Excluded |

**UNKNOWN:** Whether the primary writer reports a full queue or timeout as refusal or `OutcomeUnknown`. Both give the same row result. The [`Created.pending_close`](https://github.com/gyldlab/keld/blob/9a1559f3c0a5b7174144b6351d6a86985628dbb7/docs/specs/gh531-window-registry-close-state-machine.md#L300-L317) field is GH531's. An unproved native handoff cannot qualify for replay.

These cuts inherit GH531's [BuildOk and Opening rules](https://github.com/gyldlab/keld/blob/9a1559f3c0a5b7174144b6351d6a86985628dbb7/docs/specs/gh531-window-registry-close-state-machine.md#L769-L779).

The [Open retirement rules](https://github.com/gyldlab/keld/blob/9a1559f3c0a5b7174144b6351d6a86985628dbb7/docs/specs/gh531-window-registry-close-state-machine.md#L791-L794) own recovery and session end. The existing primary writer retains the old link and its charges.

### D-3: Mirror, applied state and deferred dispatch

Apply the binding in the canonical Window mirror. Require the exact live Created pair. Reject an unknown, destroyed, foreign or changed association through the existing invalid-fact terminal path. Use that path if a different live pair already owns the physical view. An identical repeat may be idempotent. Retain one scalar association per row.

Use the existing qualified navigation facts for document state. Route selected `DocumentRecovered` and `NavigationFinishedUnitPinchV1` through their existing owners. Recovery grants no registration. Qualified finishes complete each load once.

The canonical WorkerLink applies Created, binding and commit before matching DATA, including during a blocking main call. Resolve the stable original sender association at DATA application. Preserve enough identity to return the exact existing facade after retirement clears the live lookup.

A facade constructed after blocking Create still materializes for its exact WindowRef before accepted dispatch. Keep this within the existing bounded record lifetime.

Capture the original view and generation for `event.reply`. At ordered invalidation the live `senderFrame` getter returns null. A valid retained old reply is inert. The exact route for approved DeliverToCurrentMain is resolved at admission and rechecked before native effect.

Binding proves association only. Require genuine commit, registration, live role and exact Guard grant. Commit and registration may arrive in either order. Both must name the same opaque lease. COMPAT DATA and CONTROL bytes remain identical. ReleaseConsumed follows actual disposal, independently of native completion.

### D-4: Exact provider and compatibility

Use the existing admitted graph, distribution tuple and per-generation Runtime source recheck. Select only the compatible packed Host, CLI and SDK. Prove custody from admission to the Bun main decoder and Worker transport imports on initial and successor launch.

A physical graph receipt alone does not prove either later import. Unproved custody takes the existing refusal path before selected output.

Require an earlier installed decoder to refuse the new tag. **UNKNOWN:** Whether every earlier decoder refuses it. E-2 covers only the BOOT8 decoder. Keep other dialects unchanged. Reuse the sealed GH540 delivery layout.

**INFERRED:** Repeating the Window pair in every DATA frame or adding a second document acknowledgment would duplicate the ownership in this design. URL, focus and numeric coincidence do not provide the exact association; AC-1 tests identical URLs and equal document generations.

## 5. Boundaries

Use the existing Rust WINDOW receive owner, Core Registry and primary writer. Update the existing handwritten TypeScript adapter, Bun Window mirror and sole KIPC state applier. Use the internal Electron facade owner for the stable sender identity. Preserve the public methods, grants, dependencies, native APIs and COMPAT layout.

## 6. Tasks

### T-1: Freeze the exact codec

- **Blocked by:** B-1, B-3
- Add literal accepted and rejected vectors to the existing receive tests. Move the new suite's old ordinal-12 unknown test to a free tag. Preserve old rejection in the earlier-provider fixture. Reuse the existing handwritten TypeScript adapter.

### T-2: Join native publication and mirror application

- **Blocked by:** T-1, B-4
- Connect the real Built association, complete Created census, existing replay turn and checked admission. Apply the fact in the canonical WorkerLink before deferred dispatch. Keep selected traffic gated on provider qualification.
- Consume the existing GH1188 W2 managed-window implementation. **FACT:** Its approved T1 startup-only slice does not admit product windows.

### T-3: Qualify both provider edges

- **Blocked by:** T-1
- Build and verify the matched distribution. Prove the effective main decoder and Worker transport at startup and recovery. Close B-2 with independent source and consumption witnesses.
- Keep GH540 T6's listener/send facade and GH1185 selected navigation qualification separate from E-2's earlier-decoder refusal.

### T-4: Qualify selected delivery and retirement

- **Blocked by:** T-2, T-3, B-2, B-5, B-6
- Join approved GH540 DATA and CONTROL using the existing Guard, writer and ledger. Run AC-1 through AC-22 on one exact Windows Host, CLI and SDK tuple.
- **FACT:** GH540 T6 owns the listener/send facade. T7 owns the actual draw.io two-request witness at #1122 `docs/specs/gh540-compat-ipc.md:698-699@3d72e492916259d89b1bf4723329e602ea6e1691`. Qualify both on the selected route. Do not treat T7 as a prerequisite to implementing T-2 or T-3.

## 7. Test plan & evidence

| Task | Existing acceptance checks | Planned verification |
| --- | --- | --- |
| T-1 | AC-5, AC-6 | Rust and TypeScript receive tests and earlier-provider fixture. |
| T-2 | AC-2, AC-8, AC-13, AC-16 through AC-20 | Publication, replay and lifecycle checks in section 3. |
| T-2 | AC-7, AC-21 | Stage-local state and mirror checks. Complete the live DATA case in T-4. |
| T-3 | AC-12 | Initial and successor provider evidence in AC-12. |
| T-4 | AC-1, AC-22 | Two-view fixture and unchanged-app launch receipt, respectively. |
| T-4 | AC-3, AC-4, AC-9, AC-10, AC-11, AC-14, AC-15 | Delivery, readiness, retirement and deferred facade cases in section 3. |
| T-4 | AC-1 through AC-22 | Final acceptance on one matched tuple, including earlier-stage checks. |

Run stage checks after their existing prerequisites pass. Preserve every AC's distinct control. Stage evidence does not qualify selected traffic before the provider and owner gates pass.

### E-1: Source and wire evidence

- **Run:** Independently inspect sealed specs and pinned sources. Calculate the literal vectors and enumerate replay and deferred-dispatch schedules.
- **n:** Historical report: two independent review lenses and a separate refutation of their proposed findings.
- **Environment:** Historical report: Windows x64, local source inspection and data-only controls on 2026-11-19.
- **Limits:** These checks do not execute the proposed product behavior or prove Windows acceptance. **UNKNOWN:** Original run receipts were not independently located.

Historical sources: [original E-1](https://github.com/gyldlab/keld/blob/db2c3a1ce7dc0ce02a3d2f8bfac98ddefec78e12/docs/specs/gh1184-windows-original-renderer-view-binding.md#L254-L259) and [publication handoff](https://github.com/gyldlab/keld/issues/1184#issuecomment-7022947822).

### E-2: Reported earlier-provider decoder refusal

- **Run:** Independently recompute the three pinned provider tree digests. Decode an existing Window fact and the new literal with the earlier installed SDK module.
- **n:** Historical report: three matching provider digests, one accepted existing fact and one rejected binding.
- **Environment:** Historical report: Windows x64 and Bun 1.4.4 on 2026-11-19.
- **Limits:** The reported result covers the earlier decoder in isolation. **UNKNOWN:** Original run receipts, physical link ingress and the new provider boundary remain unverified.

**FACT:** The [historical E-2 record](https://github.com/gyldlab/keld/blob/93e3f4a72b416089ad203176f28b199e70a6d2b6/docs/specs/gh1184-windows-original-renderer-view-binding.md#L325-L340) identifies an earlier local BOOT8 distribution. [#1531](https://github.com/gyldlab/keld/pull/1531) is a code structure reference, not the measurement receipt.

| Earlier provider | Reported tree SHA-256 |
| --- | --- |
| Electron | `41fc320426d8e17de206948ec77092ce3c40b5ebf8b756095498c13649928f50` |
| API | `a0f3d878d278a19e5f45fcf7ded4e59f6be90d15673251b0c6c5d0de35381ac2` |
| KIPC | `b7f34a14bdf4aa5de79aa1b2fb897dac878324e0d745d94025306985b184f009` |

**UNKNOWN:** Historical report: the installed decoder SHA-256 is `668a9c6e284ffbda1b983dc6ff8fc2cd642e7cbde425e2eba684c544fd5e9c5c`. It accepted `06 01 82 02` and rejected `0c 01 82 02 07` with `KELD-IPC-003`.

Keep byte, writer-frame, state-applier, listener and native-effect witnesses independent. Test the correct order and the specified single-fault schedule separately. Identify a source-owner probe separately from a live link test.

Link the AC-22 receipt from the [GH1183 W0](https://github.com/gyldlab/keld/issues/1183) native receipts for the same tuple. Do not substitute the single-window case, source inspection or an older tuple's result for B-6.

## 8. Review gates triggered

Public API and wire protocol. The implementation requires independent architecture and security evidence on its exact diff. This proposal preserves the existing permission model, dependencies and unsafe surface.

## 9. Perf impact

**INFERRED:** Construction or replay adds one WINDOW payload of at most 21 bytes per selected view, plus existing frame overhead. DATA adds no payload bytes. Use the existing writer and bounded accepted record lifetime. **UNKNOWN:** Actual retention remains unmeasured.

**FACT:** The affected [architecture 01 section 5](../architecture/01-overview.md#5-target-performance-budgets-future-ci-gates) target rows are cold start to first paint (300 ms), one-window idle RSS (90 MiB), and cold dev to window (2 s). Score them only on the shipped hello app when applicable.

**FACT:** `bench/` has not landed. Plan keld-benches `PAINT-OPPORTUNITY` and `MEM-IDLE` at [`01df1d8`](https://github.com/gyldlab/keld-benches/blob/01df1d86952c67f0b6f2cbb47ba1332f564b2c10/schema/metrics.v1.json) under [budget evidence](../engineering/budget-scoreboard.md) rules. **UNKNOWN:** No registry metric scores `keld dev` cold to window.
On the same Windows device and workload, separately record Create and Subscribe latency and retained/peak memory as diagnostic observations. Record tuple, sample count and limits. Apply the existing regression rule to valid scored measurements. No measurement or waiver is claimed.

## 10. Open questions, blockers & unknowns

### B-1: Exact contract approval and write scope

- **Status:** open
- **Owner:** @0monish and the designated WINDOW contract writer.
- **Impact:** Wire, SDK and Host implementation wait for exact approved bytes and a winning claim.
- **Check:** Approve the exact draft hash against the final base. Record the shared owner on GH1184. Preserve the sealed GH531 contract and closed tracker.

### B-2: Prove provider custody through actual consumption

- **Status:** open
- **Owner:** Selected Runtime and Windows distribution owners.
- **Impact:** Keep selected emission disabled until both physical generations prove matching provider consumption.
- **Check:** Observe both loaded provider edges and actual traffic at each authenticated role. A valid old provider or a post-admission substitution cannot receive the binding or selected authority.

### B-3: Reconcile existing selected variants

- **Status:** open
- **Owner:** WINDOW contract and GH1185 navigation owners.
- **Impact:** Final codec, publication and replay depend on the reconciled selected contract.
- **Check:** Census defined ordinals on the final shared base. Preserve qualified behavior and bytes for tags 0 through 11. Verify ordinal 12 remains free before approval.

### B-4: Complete the GH1188 W2 native predecessor

- **Status:** open
- **Owner:** GH1188 W2 managed-window implementation owner.
- **Impact:** T-2 cannot prove selected native publication using only the debug-gated, startup-only W2 T1 result.
- **Check:** Verify the approved GH1188 W2 product-admission and native-window implementation on the exact selected head. **FACT:** [Merged T1 #1368](https://github.com/gyldlab/keld/pull/1368) is limited to Ready with no product window. [Continuation #1403](https://github.com/gyldlab/keld/pull/1403) retains its own review and native acceptance gates.

### B-5: Settle the same-WindowRef rebind observable

- **Status:** open
- **Owner:** GH531 Window Registry and GH1184 WINDOW contract owners.
- **Impact:** AC-21's different-pair negative does not qualify a document A-to-B rebind on the same logical and physical pair.
- **Check:** Approve a discriminating observable before adding a separate negative control. Do not infer document identity from D-1's binding fact or change D-3's idempotent-repeat allowance.

### B-6: Approve the original-app two-window observation

- **Status:** open
- **Owner:** GH1183 W0 original-app acceptance, GH1185 W3 navigation and GH540 T7 owners.
- **Impact:** AC-22's single-window receipt cannot qualify the original two-window load-event race. GH540 T6/T7 and GH1185 W3 remain independent route prerequisites.
- **Check:** Approve the two-window procedure for the unchanged pinned draw.io app. Require real Windows evidence for the originating WebContents and document on one matched Host, CLI and SDK tuple. Keep any observed cross-window capture as a failure, not acceptance.
