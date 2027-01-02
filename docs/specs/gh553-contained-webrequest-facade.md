# Spec: Containment-qualified WebRequest registration facade

- Status: draft
- Tracker: GH-553
- Owner: Monish Khandelwal (@0monish, exact approval pending)
- Updated: 2027-01-02
- Pin: 46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef

## 1. Goal & non-goals

Expose the shared default Session and the two draw.io WebRequest registration methods.
Accept them only within the Host, package and native-policy scope that the owner adopted.
Accepted calls return undefined and retain or call no listener.
Resource containment and CSP stay with the Host. All other WebRequest methods are typed refusals.

Main already has this facade. This draft records its contract and the acceptance that is still open.
It approves no new code and no production use.

Non-goals:

- No request interception, callback emulation, listener registry or URL pattern matching.
- No policy parser, copied CSP header, new grant, provider resolver or second Session identity store.
- No broad enablement on other engines. The scoped local-test approval stays scoped.

## 2. Spec refs

- [Owning issue GH-553](https://github.com/gyldlab/keld/issues/553). Tracker of record under #517.
- `packages/@keld/electron/src/session.ts:73` holds the admission and registration code.
- `docs/architecture/03-security.md` and `docs/architecture/04-electron-compat.md`.
- `docs/specs/gh553-empty-stylesheet-policy.md` adds the second selector, `original-editor-offline-empty-style`.
- [Default Session draft](https://github.com/gyldlab/keld/blob/ffdbb828d36b40718f99d7b823830b924c120123/docs/specs/gh474-session-profile-clear.md). It is not on main.
- [Containment resource draft](https://github.com/gyldlab/keld/blob/8e8ec354f03e01b15a043d74a361e263967ef496/docs/specs/gh473-macos-resource-origin.md). It is not on main.
- [Initial D1 adoption](https://github.com/gyldlab/keld/issues/553#issuecomment-6561125416).
- [Scoped selector and pairing adoption](https://github.com/gyldlab/keld/issues/553#issuecomment-6561790580).
- [Reported native positive and local integration limit](https://github.com/gyldlab/keld/issues/553#issuecomment-6563380170).
- [Original draw.io registrations](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js).
- [Electron WebRequest oracle](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/web-request.md).
- [Electron WebRequestFilter](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/structures/web-request-filter.md).

FACT: Main exports `session` (`packages/@keld/electron/src/index.ts:147`).
FACT: `session.defaultSession` refuses before Ready (`packages/@keld/electron/src/session.ts:145`).
FACT: A registration needs the native facade boot, Ready, launch-facts schema 5 or 7 and an original resource policy.
It also reads the live Source (`packages/@keld/electron/src/session.ts:77`).
FACT: The facade does not check the selector value, so it accepts under both selectors.
FACT: The six other methods refuse and name GH-553 (`packages/@keld/electron/src/session.ts:96`).
FACT: Local model tests cover these branches (`packages/@keld/electron/src/session-web-request.recording.test.ts:56`).
They are not Host or native qualification.
FACT: The two draw.io conformance cells still expect `fail` (`crates/keld-compat/fixtures/session-corpus/corpus.json:29`).

FACT: Original draw.io registers `onHeadersReceived` without a filter and `onBeforeRequest` with a `file://*` filter.
It does both inside `app.whenReady`, before later `ipcMain` registrations.
The D1 comments adopted `original-editor-offline`, the H2 policy, a trusted Core window-key binding
and an exact copied Host and three-provider pairing.
A later comment reports a real native positive and allows local test integration.
Independent mutation and full original-app acceptance remain open. This draft ran none of them.

## 3. Acceptance criteria

Each negative control changes one named fault while a legitimate positive remains reachable.

### AC-1: One shared Session object

- **Given:** A Ready Bun realm.
- **When:** `session.defaultSession` and its `webRequest` are read more than once.
- **Then:** Each read returns the same object. A read before Ready refuses instead of selecting a fallback profile.
- **Negative control:**
  - **Single fault:** Create a new Session object per getter, or expose it before Ready.
  - **At-risk precondition:** The test reads before Ready and twice after Ready.
  - **Expected RED:** Identity differs, or the early read succeeds.

### AC-2: Original registrations advance

- **Given:** The exact qualified D1 scope.
- **When:** Original draw.io registers `onHeadersReceived(listener)` and `onBeforeRequest(filter, listener)`.
- **Then:** Both return undefined and execution reaches the next recorder statement.
- **Negative control:**
  - **Single fault:** Throw from either accepted method.
  - **At-risk precondition:** The recorder statement follows directly, with no later `ipcMain` dependency.
  - **Expected RED:** The next-statement witness does not appear.

### AC-3: Nothing retained or called

- **Given:** Accepted registrations and the resource and network probe set.
- **When:** Allowed and denied probes run.
- **Then:** Listener calls stay zero and the facade keeps no listener or filter. Host policy still decides resource effects.
- **Negative control:**
  - **Single fault:** Store or call a listener.
  - **At-risk precondition:** The listener has a reachable side effect, and a reference witness does not depend on GC timing.
  - **Expected RED:** The side effect or retained reference appears.

### AC-4: Unqualified lanes refuse

- **Given:** No qualified facade facts: no native facade boot, not Ready, wrong schema or no original resource policy.
- **When:** Either registration is attempted.
- **Then:** It throws KELD-COMPAT-013. An ended Source throws its own error, such as KELD-IPC-005. INFERRED: a Host or provider pairing failure refuses before those facts exist.
- **Negative control:**
  - **Single fault:** Remove one of the facade admission conditions.
  - **At-risk precondition:** Every other condition is satisfied, with an allowed positive beside it.
  - **Expected RED:** Registration returns on the unqualified lane.

### AC-5: Six methods refuse

- **Given:** Valid Electron-shaped inputs.
- **When:** `onBeforeSendHeaders`, `onSendHeaders`, `onResponseStarted`, `onBeforeRedirect`, `onCompleted` or `onErrorOccurred` is called.
- **Then:** Each throws the typed unsupported error that names GH-553, before any effect.
- **Negative control:**
  - **Single fault:** Silently accept `onCompleted`.
  - **At-risk precondition:** The lane is qualified, so the refusal is not caused by admission.
  - **Expected RED:** The synchronous outcome test sees a return value.

### AC-6: Strict argument shapes

- **Given:** A qualified lane.
- **When:** A registration is called with `listener` or null, with or without a filter.
- **Then:** A function or null is accepted. The filter may hold only an own `urls` string array. Other arity, listener or filter input refuses without running getters or proxies. No pattern becomes a Host grant.
- **Negative control:**
  - **Single fault:** Treat any object as a listener, or invoke a filter getter.
  - **At-risk precondition:** Admission succeeds, so validation is the only guard.
  - **Expected RED:** The malformed call returns, or the getter count moves.

### AC-7: One diagnostic per accepted call

- **Given:** A qualified lane.
- **When:** A registration with a function or with null returns.
- **Then:** Exactly one bounded message names the GH-553 method, says the listener is ignored and names the replacing Host policy. Resource probes add no message. A failing diagnostic sink propagates its error.
- **Negative control:**
  - **Single fault:** Emit a message per request, or omit the registration message.
  - **At-risk precondition:** Two registrations run and resource probes repeat.
  - **Expected RED:** The message count differs from two.

### AC-8: No cached acceptance

- **Given:** A qualified registration followed by source death, or a new boot with a changed policy or pairing.
- **When:** A new registration or resource request occurs.
- **Then:** No cached acceptance bypasses the current owner checks, and no stale listener runs.
- **Negative control:**
  - **Single fault:** Cache one lifetime-wide true value.
  - **At-risk precondition:** The Source ends after one accepted registration.
  - **Expected RED:** The second registration returns.

### AC-9: Original application acceptance

- **Given:** The exact original application and qualified native pair.
- **When:** The facade is part of the actual startup and workflow.
- **Then:** The original registrations advance, allowed local resources and WASM work, and forbidden resource effects stay absent.
- **Negative control:**
  - **Single fault:** Remove only the real native containment or CSP enforcement and keep facade acceptance.
  - **At-risk precondition:** An allowed counterweight passes, so no earlier guard hides the missing check.
  - **Expected RED:** A forbidden effect appears. A next-statement marker alone cannot pass this criterion.

## 4. Design

### D-1: Shared object, separate owners

GH-553 owns the export and the `webRequest` facade. GH-474 owns profile, partition and storage semantics.
The Session is one module-level object per Bun realm.
Do not create a second native store, select a profile from app arguments or add success-shaped stubs.
Unsupported members name their own owner.
`webContents.session` and `session.fromPartition('')` are not provided today. GH-474 owns them.

### D-2: Keep the adopted D1 contract

The scoped adoption keeps `original-editor-offline`, H2 and exact Host and provider pairing with their owners.
`docs/specs/gh553-empty-stylesheet-policy.md` separately owns the opt-in second selector.
The facade consumes the typed verified policy result. It does not repeat the parser or header.
A copied version string, file name or JavaScript boolean does not prove physical qualification.

### D-3: Two accepted methods, six refusals

Only `onHeadersReceived` and `onBeforeRequest` can be accepted in the qualified lane.
They keep and call no listener, intercept nothing and return undefined.
The other six always refuse in this tranche.
Argument validation is facade hygiene. It is not a security URL-pattern interpreter.
FACT: Electron's filter also has `excludeUrls` and `types`. This facade refuses them.

### D-4: Registration and diagnostics

Validate the full shape before accepting.
Null is Electron's unsubscribe shape. It removes no state because none is stored, and it records one diagnostic.
Do not print raw URLs, user paths, request bodies or callback text.

### D-5: Admission and enforcement

The facade consumes the existing launch facts. It does not mint or infer them.
Host, package and native policy admission happen before native response bytes, with or without a JavaScript registration.
Each later operation passes its real owner.
A no-op registration creates no lease over future policy or pairing state.

### D-6: Original caller and compatibility limit

Keep draw.io's registration order and two argument forms.
Later `ipcMain` registration and launch, open, edit, save and close stay with their product owners.
The offline H2 scope is an explicit divergence from Electron networking.
Google Fonts, remote media, other document policies, Windows and Linux do not inherit the local test acceptance.

### D-7: Retirement

No listener or filter is stored, so nothing replays across Bun generations.
A new generation loads a new module and passes admission again.
The no-op methods add no native callback, transport parser, policy table or thread.

## 5. Boundaries

The facade files are `packages/@keld/electron/src/session.ts` and `session-unsupported.ts`.
Do not change the Guard CSP catalog, Host and provider qualification or the GH-473 adapter for this facade.

## 6. Tasks

### T-1: Reconcile the contract

- **Blocked by:** none
- Reconcile the D1 scope and qualification artifacts with GH-470 and GH-474.
- Approve the accepted and refused input shapes and the null diagnostic that main implements.

### T-2: Facade and refusals

- **Blocked by:** T-1
- The two no-op methods, six refusals and unqualified-lane refusal exist on main.
- Invert the two conformance cells to the recorded divergence, and record the platform limit.

### T-3: Admission controls

- **Blocked by:** T-2
- Run admission invalidation, malformed input, Host and provider mismatch and retention controls.
- Check that each failure is reachable on its own.

### T-4: Original application

- **Blocked by:** T-3, B-2, B-4
- Compose the exact packed candidate into original draw.io. Repeat native policy controls and the full workflow.
- Report local test acceptance and production acceptance separately.

## 7. Test plan & evidence

- AC-1 and AC-2 compare identity, return and throw, and a following original-shape marker.
- AC-3 uses listener side effects and an independent reference census. A GC timeout is not a release oracle.
- AC-4 and AC-8 change one admission input or source lifetime at a time.
- AC-5 tests all six refusal cells. AC-6 and AC-7 pin malformed shapes and message counts.
- AC-9 uses actual native effects with allowed counterweights.

Report actual Host, package and provider digests, original source and OS and engine identities.
The local model tests named in section 2 are the only facade evidence cited here. This draft ran nothing.

## 8. Review gates triggered

Public API. Permission-model review applies to the consumed containment boundary and any change to it.
The facade adds no grant, unsafe code, dependency or wire change.

## 9. Perf impact

No performance gain is claimed. The facade keeps no listeners and adds bounded registration diagnostics only.

## 10. Open questions, blockers & unknowns

### B-1: Argument and divergence table

- **Status:** open
- **Owner:** GH-470 and GH-553 owners
- **Impact:** Blocks approval and the conformance cell inversion.
- **Check:** Approve the argument and disposition table and the null rule, without claiming generic interception.

### B-2: Native qualification artifacts

- **Status:** open
- **Owner:** D1 and native policy owners
- **Impact:** Blocks production acceptance.
- **Check:** Publish the exact qualified Host, provider and policy artifacts and independent mutation results. Keep the local-test-only scope.

### B-3: Session identity

- **Status:** open
- **Owner:** GH-474 owner
- **Impact:** Blocks profile identity claims and other Session accessors.
- **Check:** Confirm one Session identity and synchronous refusal before Ready, without a fallback store.

### B-4: Original application acceptance

- **Status:** open
- **Owner:** Monish Khandelwal (@0monish)
- **Impact:** Blocks AC-9 and any product claim.
- **Check:** Run the original app at the packed candidate. Other engines and scopes keep typed refusal.

### Q-1: Is the second selector inside the facade scope?

The facade accepts registration under both offline selectors. The D1 adoption named only `original-editor-offline`.
Recommendation: accept both, because both are closed offline policies, and record that choice at approval.
