# Spec: facade boot Ready before any app window

- Status: draft
- Tracker: GH-446
- Owner: Monish Khandelwal (0monish)
- Updated: 2027-01-02
- Pin: 30e640cfe5234cd9ff434abbcce7ab09e0ff6f85

## 1. Goal & non-goals

An Electron app creates its windows after `ready`. A renderer boot does the opposite.
The Host creates one window and writes lifecycle `Ready` after the first navigation.
A facade boot removes that Host window. The app declares that it creates every window.
The Host authenticates the app, enters its UI loop with no window, and then writes `Ready`.

Main ships this behavior on macOS and Windows. This spec records the contract,
names the test that checks each rule, and lists what is still open.

Terms:

- Facade boot: a boot with `initialWindow: "none"`. Renderer boot: a boot with a Host-created window.
- Host Ready: the lifecycle `Ready` EVENT on channel 3. Public Ready: what `app` shows to the app.
- Init: the first `NewEvents(StartCause::Init)` turn of the tao UI loop.
- Generation: one supervised attempt of the Bun role. G1 is the first, G2 its successor.

Non-goals:

- The window registry, `Create`, close and adoption rules. GH-531 owns them.
- Windows native qualification. GH-1188 owns it. A Linux facade boot. GH-1125 owns it.
- Explicit profiles. KEL-78 owns them. Installed graph boots (schema 6). GH-499 owns them.
- Delivery of `open-file` and `open-url`. GH-524 owns it.
- A cold-start claim.

## 2. Spec refs

- `docs/specs/kel96-no-flag-host-boot.md`: boot descriptor, startup order, quit order.
- `docs/specs/kel139-macos-product-spine.md`: KEL-139 AC-3, KEL-139 AC-5 and "Recovery".
- `docs/specs/gh531-window-registry-close-state-machine.md`: criteria 13 to 15, 20, 30 and 46, §4.c, D6 and §5.
- `docs/specs/kel78-explicit-legacy-profile/design.md`: §4.4, schemas 3 and 4.
- `docs/specs/gh1188-windows-window-adapter.md`: Windows admission (T2).
- `docs/specs/gh532-first-proof-evidence-rules.md`: rule 4, uncited cells.
- Architecture 02 (no-flag primary), 04 §2 (`initialWindow`) and 06 §1 (macOS and Windows no-flag primary).

KEL-96, KEL-139 and architecture 02 and 06 still describe the renderer boot only (B-2).
GH-531 §4.c and its migration note call the schema 1 close path temporary. This PR corrects them (D-2).
It also scopes criterion 13 to a first generation and corrects the control of criterion 14.

Older links use the section numbers of the first draft. §4.n of that draft is D-n here.

Decision history. An agent recorded the first technical approval on 2026-10-23 under owner delegation. [R1]
It binds the older single-file text at `a04e1ed889733a64cc33c1b64535e02b4afb0902`, not this text (B-1).

## 3. Acceptance criteria

### AC-1: Schema 2 has no renderer

- **Given:** a valid schema 2 descriptor with `schema`, `name`, `entry`, `permissions` and an optional `version`.
- **When:** the Host parses it.
- **Then:** the initial window is `InitialWindow::None`.
  A `renderer` (string or null), `auth`, profile, unknown or duplicate field returns `KELD-CORE-035`.
- **Negative control:**
  - **Single fault:** let the schema 2 parser accept `renderer`.
  - **At-risk precondition:** the fixture differs from the valid descriptor only by that field.
  - **Expected RED:** the parse succeeds.

### AC-2: Schema 1 is unchanged

- **Given:** the schema 1 parse and staging fixtures, with and without `auth`.
- **When:** the fixtures run.
- **Then:** the descriptor bytes do not change, and `renderer` stays required.
- **Negative control:**
  - **Single fault:** make `renderer` optional in the schema 1 struct.
  - **At-risk precondition:** a schema 1 fixture omits `renderer`.
  - **Expected RED:** that fixture parses.

### AC-3: The project declares the facade boot

- **Given:** `keld.config.ts` with the literal `initialWindow: "none"` and no `renderer` or `auth`.
- **When:** `keld dev` stages the app on macOS or Windows.
- **Then:** the stage has a schema 2 descriptor and no renderer file.
  A config that also sets `renderer` or `auth` returns `KELD-CLI-047` and creates no stage.
- **Negative control:**
  - **Single fault:** default `renderer` to `index.html` for a facade boot.
  - **At-risk precondition:** the config declares `initialWindow: "none"`.
  - **Expected RED:** the descriptor has a `renderer` field.

### AC-4: Ready comes before any window in G1

- **Given:** a schema 2 boot whose app reports `READY` after Host Ready.
- **When:** the test reads `READY` and then counts the native windows of the Host process.
- **Then:** the app reads one `Ready`, and the count of application windows is zero.
  A count that the OS refuses is an error, not zero.
- **Negative control:**
  - **Single fault:** the Host creates one extra native window before `Ready` and keeps it through the count.
  - **At-risk precondition:** the normal Init to `Ready` path is unchanged, so the app reaches `READY`.
  - **Expected RED:** the count is one. A failure before the count does not qualify.

### AC-5: HELLO alone does not write Ready

- **Given:** a facade boot with an authenticated generation, and no Init.
- **When:** the UI loop never delivers Init.
- **Then:** the app receives no `Ready`.
- **Negative control:**
  - **Single fault:** write `Ready` when the generation installs.
  - **At-risk precondition:** HELLO completes before the UI loop runs.
  - **Expected RED:** the app reports `READY` in the stalled boot.

### AC-6: One trigger for each boot kind

- **Given:** a coordinator for each boot kind.
- **When:** the other kind's trigger arrives first, or the right trigger arrives twice.
- **Then:** each case returns `KELD-CORE-044`. A wrong first trigger writes no `Ready`.
- **Negative control:**
  - **Single fault:** remove only the boot-kind check.
  - **At-risk precondition:** no `Ready` was accepted before the wrong trigger.
  - **Expected RED:** the wrong trigger is accepted.

### AC-7: Only Init starts the app, and no timer ends it

- **Given:** the event order `Opened`, Init, then later turns, and a boot with no window.
- **When:** the loop handles the events, and more than 15 s pass after Init.
- **Then:** only Init emits `HostInitialized`, one time. The app keeps running with zero windows.
  A later `app.quit()` gets its reply, the link closes, Bun exits and the Host exits with status 0.
- **Negative control:**
  - **Single fault:** emit on the first loop event.
  - **At-risk precondition:** `Opened` arrives before Init.
  - **Expected RED:** the handler emits at `Opened`.

### AC-8: The Host creates no window for a successor

- **Given:** a facade boot after `READY` with zero windows.
- **When:** Bun is killed and G2 authenticates.
- **Then:** G2 reads one `Ready`, and the window count stays zero.
- **Negative control:**
  - **Single fault:** skip the `Ready` replay at successor install.
  - **At-risk precondition:** G2 waits for `Ready`.
  - **Expected RED:** G2 never reports `READY`.

### AC-9: Recovery makes no Electron claim

- **Given:** a cell `app.ready.recovered-generation` in the app corpus.
- **When:** the corpus rules check it.
- **Then:** the cell has no citation and stays `unknown`, because Electron has no supervised main process.
- **Negative control:**
  - **Single fault:** remove only the rule that refuses a `pass` verdict without a citation.
  - **At-risk precondition:** the cell has no citation and says `pass`.
  - **Expected RED:** the corpus check accepts the cell.

### AC-10: Renderer boots keep their rules

- **Given:** the renderer boot and recovery tests in §7.
- **When:** they run.
- **Then:** they pass with no change to their assertions.
- **Negative control:**
  - **Single fault:** delete the `Ready` replay at successor install.
  - **At-risk precondition:** a renderer boot recovers after `Ready`.
  - **Expected RED:** `successor_reader_waits_for_retired_fs_drain_before_ready_and_call` fails.

### AC-11: Linux refuses a facade boot

- **Given:** a valid schema 2 descriptor on Linux.
- **When:** the Host starts with no flag.
- **Then:** it returns `KELD-CORE-034` before an endpoint, child or window exists. The fix names `initialWindow`.
- **Negative control:**
  - **Single fault:** remove only the early check in stage validation.
  - **At-risk precondition:** the later guard in the session path still refuses.
  - **Expected RED:** the assertion on the early refusal point fails.

### AC-12: The existing ready cells stay

- **Given:** `app.ready.emitted-once`, `app.when-ready.is-ready-agreement` and `app.when-ready.host-ready-gate`.
- **When:** the corpora run.
- **Then:** each cell keeps its recorded verdict. These cells do not prove that no Host window exists.
- **Negative control:**
  - **Single fault:** resolve `whenReady()` with no Host Ready.
  - **At-risk precondition:** the test holds Host Ready.
  - **Expected RED:** `when_ready_does_not_resolve_before_host_ready_event` fails.

### AC-13: The governing documents describe both boots

- **Given:** the amendment in D-7 and D-9, approved by an independent reviewer.
- **When:** T-2 lands it.
- **Then:** KEL-96, KEL-139, architecture 02 and 06, and error codes 034 and 035 describe schema 2.
  The KEL-96 decision digest matches its decision table.
- **Negative control:**
  - **Single fault:** remove the D12 row after the digest was computed.
  - **At-risk precondition:** the digest covers the complete table.
  - **Expected RED:** the recomputed digest differs from the header.

### AC-14: A loop that ends before Init is a startup failure

- **Given:** a facade coordinator.
- **When:** the event channel closes before `HostInitialized`.
- **Then:** the coordinator returns `KELD-CORE-037` and writes no `Ready`.
- **Negative control:**
  - **Single fault:** treat the closed channel as a normal end.
  - **At-risk precondition:** no `HostInitialized` arrived.
  - **Expected RED:** the coordinator returns success.

### AC-15: The wait for Init has a bound

- **Given:** a facade boot whose UI thread stalls after loop entry.
- **When:** 15 s pass.
- **Then:** the Host reports `KELD-CORE-037` with "the UI loop did not deliver its first turn within 15 s".
  It writes no `Ready`, denies recovery, retires Bun and calls the terminal function one time.
- **Negative control:**
  - **Single fault:** replace the bounded wait with an unbounded receive.
  - **At-risk precondition:** Init never arrives.
  - **Expected RED:** the Host does not exit inside the test deadline.

### AC-16: The Host refuses a window call before Ready

- **Given:** a facade boot before its first `Ready`.
- **When:** the app sends `Create`.
- **Then:** an unsubscribed link gets `KELD-CORE-045`. A subscribed link gets `KELD-CORE-040`. No window is built.
- **Negative control:**
  - **Single fault:** remove only the readiness check.
  - **At-risk precondition:** the link is subscribed.
  - **Expected RED:** `Create` is admitted.

### AC-17: Ready callbacks run after the entry code

- **Given:** an entry with synchronous module evaluation, and a dependency that calls `whenReady()` early.
- **When:** HELLO and `Ready` arrive in one delivery.
- **Then:** no ready callback runs before the synchronous module graph finishes. The `ready` listener runs one time.
- **Negative control:**
  - **Single fault:** deliver `Ready` inside the read that completes HELLO.
  - **At-risk precondition:** both frames are in one delivery.
  - **Expected RED:** a callback runs before the entry ends.

### AC-18: Public Ready waits for the window replay

- **Given:** Host Ready arrived, and the window `Subscribe` reply is held.
- **When:** the test reads `isReady()`, `whenReady()` and the `ready` event.
- **Then:** all three say not ready. They agree on ready after the replay and the accepted reply.
  A refused subscription closes the link and publishes no Ready.
- **Negative control:**
  - **Single fault:** publish on Host Ready alone.
  - **At-risk precondition:** the reply is held.
  - **Expected RED:** `isReady()` is true before the reply.

### AC-19: A successor keeps the real window

- **Given:** G1 windows that survive the loss of Bun, and ids that differ from a new local counter.
- **When:** G2 subscribes and calls `new BrowserWindow()`.
- **Then:** the constructor adopts the eligible window with the lowest id and builds nothing.
  Every survivor keeps its native identity. Recovery and adoption do not replace its document.
  Later `Create` calls with no eligible survivor build new windows.
- **Negative control:**
  - **Single fault:** delete the adoption branch of `Create`.
  - **At-risk precondition:** one survivor is eligible.
  - **Expected RED:** `Create` builds a window.

### AC-20: A stalled start keeps its native owners

- **Given:** the stalled boot of AC-15.
- **When:** the terminal function runs.
- **Then:** it borrows the error and exits with a failure. The native owners stay on the blocked main thread.
  The Host does not delete the dev stage.
- **Negative control:**
  - **Single fault:** delete the stage before the exit.
  - **At-risk precondition:** the release of the native owners is not proved.
  - **Expected RED:** the stage is absent after the exit.

## 4. Design

Reuse: the lifecycle channel, `signal_ready`, the recovery arm, the one UI loop and the error registry.
There is no new wire message, loop or error code. Compatibility fallback: not required.

### D-1: Schema 2 declares the boot

`keld.config.ts` declares `initialWindow: "none"`. One resolver reads it
(`crates/keld-core/src/hello/auth_config.rs:230`). The compiler writes the schema
(`crates/keld-cli/src/boot.rs:300`, `:318`). Schema 2 is a closed document
(`crates/keld-core/src/app_session/boot_contract.rs:45`):

```json
{ "schema": 2, "name": "Example", "entry": "src/main.ts",
  "permissions": { "file": "keld.permissions.jsonc", "content_sha256": "sha256:<64 hex>" } }
```

`version` is optional. Schema 4 has the same fields and requires a declared profile (KEL-78).

Rejected:

- An optional `renderer` in schema 1. A dropped line would change who owns the window.
- A flag or environment variable. It is a second declaration channel.
- A Host that inspects the entry for `@keld/electron`. The Host does not evaluate app source.

### D-2: Renderer boots keep their order

Schema 1 and 3 write `Ready` after the first navigation. Fixtures of KEL-139 rely on that order.
The schema 1 close path in GH-531 §4.c is therefore permanent, not a temporary adapter. KEL-96 §4.5 owns it.
It goes away only when an approved spec registers that window or retires schema 1.

### D-3: Host initialized means the Init turn

The Host writes `Ready` when all of these hold:

1. The boot, the permissions and the entry are valid.
2. The generation is authenticated and installed in the router.
3. The window service exists. The router builds it before the loop starts.
4. The UI loop delivers Init (`crates/keld-wv/src/engine.rs:752`).

On macOS the loop first sends one desktop sample, then `HostInitialized`
(`crates/keld-wv/src/wkwebview/mod.rs:851`). The coordinator refuses the opposite order
(`crates/keld-core/src/app_session.rs:5734`).

FACT (tao 0.37.2, the locked version): `launched` marks the handler ready and sends Init.
`open_urls` sends `Opened` with no ready check, and `wakeup` returns before `launched`. [T1]
So an early URL cannot be the trigger, and a proxy command cannot end a stalled start.

Rejected: `Ready` at HELLO, because engine and loop failures would come after `Ready` and recovery would be armed.
Rejected: `Ready` after the first app window, because the app waits for `ready` before it creates one.

### D-4: The window service and its refusals

- `Subscribe` is legal before Ready. Every other window call is not.
- The router checks the subscription first (`KELD-CORE-045`), then readiness (`KELD-CORE-040`),
  then platform support, then the body (`crates/keld-core/src/app_session/window_router.rs:1180`).
- `signal_ready` marks the registry ready, writes `Ready` and arms recovery under one transition guard
  (`crates/keld-core/src/app_session.rs:7474`). So a `Create` that follows `Ready` is served.
- A failed `Ready` write denies recovery and ends the startup.

The Host owns this refusal. The facade check alone is not enough, because app code can send the frame itself.

### D-5: Public Ready needs two facts

The facade publishes Ready one time, when Host Ready arrived and the window replay is complete
(`packages/@keld/api/src/link.ts:264`). The Host writes every replayed `Created` before the `Subscribed` reply.
The two facts can arrive in either order. For a successor, the Host writes `Ready` before it starts the reader
(`crates/keld-core/src/app_session.rs:8989`). So Host Ready never proves that the replay is complete.
On macOS the Host holds the `Subscribe` reply until the first desktop sample.

The barrier stays in the facade link. Other `@keld/api` callers keep Host Ready as their gate.

FACT (Electron v44.4.5): Electron sets `is_ready_` and resolves the promise before it notifies the observers.
The `BrowserWindow` constructor throws before that point. The browser process also waits for the entry to load. [E1]
Keld has no signal that an entry with top-level `await` has finished. AC-17 covers synchronous entries only (U-1).

FACT: before public Ready, `BrowserWindow.getAllWindows()` returns an empty list on main
(`packages/@keld/api/src/app.ts:820`). Pinned draw.io calls it at load time, through `electron-context-menu`. [A1] [A2]
In G1 the empty list is correct. In G2 it hides a survivor until Ready.

### D-6: Failure and time

| State \ Event | Init | Wrong or second trigger | Channel closes | 15 s pass | Bun exits |
|---|---|---|---|---|---|
| Before loop entry | n/a | 044, startup failure | 037, startup failure | n/a | startup failure, no successor |
| Loop entered, no Init | `Ready`, recovery armed | 044, startup failure | 037, startup failure | 037, terminal exit | startup failure, no successor |
| After `Ready` | n/a | 044, session ends | normal end | no effect | successor, KEL-96 rules |

- The bound is `INITIAL_MILESTONE_DEADLINE`, 15 s, shared with renderer navigation. It starts at loop entry.
  The UI thread stamps Init, so a slow coordinator does not expire a timely start.
- On expiry the coordinator thread does the cleanup that does not need the UI thread
  (`crates/keld-core/src/app_session.rs:5843`). It then calls the `fn(&HostAppError) -> !` of the binary
  (`crates/keld-host/src/main.rs:165`). The exit does not prove a clean native release.
- A persistent macOS profile is not released by that exit. The next start puts it in quarantine, and starts in the
  same OS boot then fail with `KELD-WV-009` (`crates/keld-wv/src/profile/lifecycle.rs:407`).
- After Init there is no timer. An app with zero windows is valid.

### D-7: Recovery

The Host replays `Ready` to each successor and creates no window for it. GH-531 D6 and criterion 46 own
transfer, replay and adoption. GH-531 §5 owns the document rule for schema 2. This spec adds no second rule.

Proposed KEL-139 text for "Recovery", not landed (B-2):

> In a facade boot, every surviving native window keeps its identity under GH-531 D6. GH-531 §5 owns its document rule.
> The old generation is retired, and its file work is drained, before the successor gets `Ready`.

Proposed text for KEL-139 AC-3, not landed (B-2):

> In a facade boot, Host `Ready` precedes every window of the first generation. A successor may inherit windows.

### D-8: Wire

`LifecycleEvent::Ready` keeps its bytes. A facade boot does not use the renderer-boot window count.
The registry writes `LastWindowClosed` after the last `Destroyed`. A boot that never had a window writes none.

### D-9: Platforms and the KEL-96 amendment

| Platform | Facade boot today |
|---|---|
| macOS | Admitted. Dev and installed graph boots |
| Windows | Admitted since GH-1188 T2. GH-1188 owns the proof |
| Linux | The CLI refuses with `KELD-CLI-047`. The Host refuses with `KELD-CORE-034` (`crates/keld-core/src/app_session.rs:1499`) |

Proposed KEL-96 decision row, not landed (B-2):

```text
| `KEL-96-D12` | Keep schema 1. In schema 2 (GH-446 D-1), only the app requests windows. After authenticated `HELLO`, the UI loop emits `HostInitialized` on `Init`. The coordinator then writes initial `Ready`. The host refuses earlier window calls. macOS and Windows admit schema 2. Linux refuses it with `KELD-CORE-034` before any application resource. |
```

T-2 also makes these changes:

- KEL-96 AC-1, AC-8, AC-11 and §4.4 steps 2 and 7 name both boot kinds. §4.5 points to GH-531 for the window count.
- KEL-96 §2 keeps the D1 to D11 approval record as it is. It adds a separate record for D12.
- Architecture 02 says that initial `Ready` follows Init in a facade boot. Architecture 06 §1 says the same.
- `KELD-CORE-034` names the `initialWindow` fix on Linux. `KELD-CORE-035` names every supported schema.

## 5. Boundaries

- Implement in: the tests in §7, `crates/keld-compat/fixtures/app-corpus/`, and the documents in D-9.
- Must not touch: the wire, `keld-guard`, the GH-531 registry, the frozen lifecycle corpus, workspace dependencies.

## 6. Tasks

### T-1: Close the test gaps

Add the tests that §7 marks as a gap. Prove each one with its negative control. Fix only a defect that a test shows.

- **Blocked by:** B-1

### T-2: Land the document amendments

Apply D-7 and D-9 to their documents in one PR. Recompute the KEL-96 digest over the approved table. Run AC-13.

- **Blocked by:** B-1, B-2

## 7. Test plan & evidence

| AC | Test on main | Gap |
|---|---|---|
| AC-1, AC-2 | `boot_schema_and_preflight.rs`: `schema_two_strictly_rejects_…`, `schema_one_still_requires_renderer` | none |
| AC-3 | `boot.rs`: `facade_stage_has_closed_schema_two_…`, `facade_stage_refuses_conflicting_renderer_…` | none |
| AC-4 | macOS `facade_ready.rs`: `shipping_schema_two_host_emits_ready_…`; Windows `facade_ready.rs` | no recorded run of the extra-window control |
| AC-5, AC-15, AC-20 | macOS `facade_ready.rs`: `shipping_schema_two_stalled_init_…` (debug build with `profile-test-hooks`) | none |
| AC-6 | `app_session/tests.rs`: `facade_and_renderer_ready_milestones_cannot_cross_or_repeat` | none |
| AC-7 | `app_session/tests.rs`: `facade_init_deadline_…`; the 16 s wait in macOS `facade_ready.rs` | the unit test of the Init filter builds on Windows only |
| AC-8 | `facade_profile_recovery.rs`: `schema_four_legacy_recovery_…` | schema 4 only. Schema 2 uses the same path |
| AC-9 | corpus rules `uncited_cells_are_unknown`, `records_v1_agree_with_their_cell_and_platforms` | the cell does not exist |
| AC-10 | `successor_reader_…`, `recovered_generation_orders_…`, `retired_generation_eof_…`, `pre_ready_bun_crash_…` | none |
| AC-11 | `boot.rs`: `unsupported_facade_target_refuses_…` (CLI, Linux) | no Host test |
| AC-12 | `app-surface.test.ts`, `electron_lifecycle.rs` | none |
| AC-13 | none | T-2 |
| AC-14 | none | no test |
| AC-16 | `window_router/tests.rs`: `window_router_subscription_precedes_ready_…` | none |
| AC-17 | `ready-publication.test.ts` | no early call from a dependency |
| AC-18 | `link-subscription-reply.test.ts` (refusal); macOS `electron_facade_ready_and_when_ready_agree_…` | no test holds the reply |
| AC-19 | `window_registry/tests.rs`: `adoption_uses_lowest_host_id_…`; macOS `recovered_native_window_survives_…` | no document check for schema 2 |

Native counts need the macOS Screen Recording permission. Without it the test fails. It does not report zero.
The macOS count covers windows at layer 0. It does not see a window that lived and closed between two counts.
This revision ran no test. No `E-n` exists.

## 8. Review gates triggered

This PR triggers none. It changes documents only. T-2 changes a public descriptor contract and needs that review.

## 9. Perf impact

None for renderer boots. A facade boot moves the first paint behind app code and one `Create` round trip.
Measure it against architecture 01 §5. This spec makes no claim.

## 10. Open questions, blockers & unknowns

### Q-1: Which navigation may change a surviving document?

GH-531 §5 says that the document stays until the recovered app navigates it. A page can also navigate itself.
A later [draft direction][R2] says that recovery and adoption do not replace the document, and that normal navigation rules stay.
Recommendation: amend GH-531 §5 to the draft direction in T-2. The GH-531 owner decides. Until then GH-531 §5 applies.

### B-1: Independent approval of this text

- **Status:** open
- **Owner:** GH-446 owner (0monish) and a reviewer who did not write it
- **Impact:** The spec stays `draft`, and T-1 and T-2 wait. The approval of 2026-10-23 covers older text only.
- **Check:** a review on the PR names the exact commit and approves this file.

### B-2: The governing documents are behind the code

- **Status:** open
- **Owner:** KEL-96, KEL-139 and architecture owners
- **Impact:** KEL-96 still allows schema 1 only, and architecture 02 still ties `Ready` to navigation. T-2 waits.
- **Check:** a named independent reviewer approves the D12 row and the D-7 texts.

### U-1: Entries with top-level await

UNKNOWN: whether any module that pinned draw.io loads before `ready` uses top-level `await`.
Check: list the modules in the admitted graph, then run the entry and record module end and `ready`.

### U-2: Time to Init on macOS

UNKNOWN: the distribution of the time from loop entry to Init. The 15 s bound comes from Windows navigation data.
Check: record that time in the AC-4 run on a physical Mac.

[A1]: https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js#L170
[A2]: https://github.com/sindresorhus/electron-context-menu/blob/v5.1.0/index.js#L495
[E1]: https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/browser.cc#L239
[R1]: https://github.com/gyldlab/keld/pull/657#issuecomment-6371083658
[R2]: https://github.com/gyldlab/keld/issues/446#issuecomment-7706154999
[T1]: https://github.com/tauri-apps/tao/blob/tao-v0.37.2/src/platform_impl/macos/app_state.rs#L283
