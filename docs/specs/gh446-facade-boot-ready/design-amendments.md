# Normative amendments and implementation interfaces
Part of: [index](index.md)
Owns: Exact amendment text, types, platform notes, runtime seam, migration and pinned evidence.

## 4. Design: amendments and implementation interfaces

### Amendment text (exact content of the delegated decision)

The platform sentences in the historical D12 text below record the original
pre-T2 decision. GH-1188 governs current Windows admission; do not apply those
sentences to reintroduce product refusal. Review any successor D12 platform
wording separately under B-1 before recomputing a normative decision digest.

**Historical KEL-96 §4.1 row, not a T-1 instruction.** For the historical record, join
these two segments with one ASCII space, without the line break:

```text
| `KEL-96-D12` | `keld.boot.json` schema 2 declares a boot whose app creates every window: closed fields `schema`, `name`, `entry` and `permissions`, and no `renderer`. Its `Ready` follows authenticated `HELLO` and the UI loop's `Init` turn; the host refuses window calls before that `Ready` and
creates no window in any generation on its own. Schema 1 is unchanged and keeps `CreateInitialWindow` before `Ready`. Schema 2 runs on macOS only; Windows and Linux refuse it with `KELD-CORE-034` before any application resource (GH-446). |
```

### KEL-96 D-12 exact decision text

**Historical wording only.** Do not copy this text into the current decision table.

`keld.boot.json` schema 2 declares a boot whose app creates every window: closed
fields `schema`, `name`, `entry` and `permissions`, and no `renderer`. Its `Ready`
follows authenticated `HELLO` and the UI loop's `Init` turn; the host refuses window
calls before that `Ready` and creates no window in any generation on its own. Schema
1 is unchanged and keeps `CreateInitialWindow` before `Ready`. Schema 2 runs on macOS
only; Windows and Linux refuse it with `KELD-CORE-034` before any application resource
(GH-446).

### Proposed successor KEL-96 §4.1 row (B-1 open)

T-1 must wait for independent B-1 approval of this row.
For AC-13 and §7, append it verbatim after D11 with one final LF.
GH-446 D-1 defines the closed descriptor. Lifecycle `Subscribe` is not a window call.

```text
| `KEL-96-D12` | Keep schema 1. In schema 2 (GH-446 D-1), only the app requests windows. After authenticated `HELLO`, the UI loop emits `HostInitialized` on `Init`. The coordinator then writes initial `Ready`. The host refuses earlier window calls. macOS admits schema 2. Windows admits verified boots from GH-1188 T2. Linux refuses schema 2 with `KELD-CORE-034` before any application resource. |
```

**KEL-96 approval metadata.** Retain the historical record below. Any T-1 decision
and metadata update must use independently approved successor text, not the historical row.

- **Header `Decision digest:`.** After B-1 approval, recompute the header digest over the
  approved exact D1–D12 decision-table bytes, using §4.1's LF/final-LF rule and §7.
  Keep the historical `decision_digest` in §2 unchanged at
  `sha256:053ad0c45ccdb76ae81c554e803275313dcdceca04ef8f021904bf99d64c45da`;
  it continues to identify the original D1–D11 decision set.
- **§2 original provenance.** Change "The eleven selections below" to "The eleven
  original selections below (D1–D11)". Preserve every existing D1–D11 approval
  field and value without rewriting its historical reviewer, head, blob or digest.
  Change "digest in the header" to "D1–D11 digest recorded below".
  Limit the header's human approval claim to D1–D11. Cite the successor row's separate B-1 review in §2.
- **§2 D12 decision record.** Immediately after the original D1–D11 provenance
  record, append this exact record. Do not describe it as a human approval:

  > **Amendment GH-446 (D12) — owner-delegated decision record.**
  >
  > - `decision_id`: `KEL-96-D12`
  > - `decision_authority`: repository-owner explicit delegation in the active
  >   2026-10-23 session; [authority claim](https://github.com/gyldlab/keld/issues/446#issuecomment-6370495240)
  > - `decision_actor`: ChatGPT acting under that delegation; this does not claim
  >   that the human personally inspected or approved the revised bytes
  > - `publisher_identity`: `github:0monish#155816356`
  > - `approval_source_id`: `github-issue-comment:6371083658`
  > - `approval_source_url`:
  >   `https://github.com/gyldlab/keld/pull/657#issuecomment-6371083658`
  > - `approved_candidate_base`:
  >   `3503a8aa383427dcf50ccbf6653c4298e7fb8aad`
  > - `approved_candidate_head`:
  >   `a04e1ed889733a64cc33c1b64535e02b4afb0902`
  > - `approved_candidate_spec_blob`:
  >   `2f53f2a3cf558c099c66ee886c935084f4e31440`
  > - `approved_candidate_spec_sha256`:
  >   `8f52e5b54348d14a0bf1276a0336e77bc043558d85e0851cfc7e6e70d8fda7b7`
  > - `approved_candidate_gh531_blob`:
  >   `7b0fdeaf98c847387ea47ffdef9158f64868685b`
  > - `approved_candidate_gh531_sha256`:
  >   `9c8adcbb9a702729480533dda3db2934d731400b1d8e721d116e81d78940ba5a`
  > - `content_binding_digest`:
  >   `3ebcbad966250005c6a8d4059405a8e519b02d93334fe9cbe817704ed434d4e5`
  > - `independent_reviewers`: `/root/ready_architecture_review`
  >   (lifecycle/API) and `/root/ready_security_review` (authority/custody/wire order)
  > - `independent_refuter`: `/root/ready_event_refuter` for R1–R3; root review
  >   independently rechecked R3
  > - `original_d1_d11_decision_digest`:
  >   `sha256:053ad0c45ccdb76ae81c554e803275313dcdceca04ef8f021904bf99d64c45da`
  >
  > The approval source is a delegated specification-decision record, not a GitHub
  > APPROVED review by a human. It binds the historical technical candidate only.
- **Separate final split-head review.** PR #657 MUST record a separate review of
  the final split content. That record MUST bind the final split commit and base,
  reviewer identity, review ID/source URL, review state, submission time, and the
  blob IDs for the index, every part and amended GH-531 (§10). The historical D12
  decision record above MUST NOT be treated as approval of the split content.
- **Separate implementation review.** The T-1 implementation PR MUST record its
  own exact-diff review: PR URL, reviewer identity, review ID/source URL, review
  state, submission time, exact reviewed commit, base, and changed-file blob IDs.
  Neither the D12 decision record nor the #657 split-head review substitutes for
  this implementation review. Do not use placeholders or infer a review that was
  not actually submitted.

- **§7 "Decision completeness".** Replace the D1–D11-only rule with a rule that
  requires exactly one `KEL-96-D1` through `KEL-96-D12`; it MUST reject
  `Status: approved` unless D1–D11 retain their original approver/source/head/blob
  metadata and D12 contains the complete delegated decision/source/base/head/blob/
  hash/content-binding record above. The final split-head review and T-1
  implementation review are separate required evidence and cannot be substituted
  for the D12 decision record.
  Reject the historical row even if its recomputed digest matches the header.
- **§10.** Change "The eleven architecture decisions are frozen" to "The twelve
  architecture decisions (D1–D11, and D12 added by GH-446) are frozen".

**KEL-96 AC-1.** Replace with:

> A valid `keld.boot.json` is a bounded, strict document of schema 1 or schema 2.
> Schema 1 requires `schema`, `name`, `entry`, `renderer`, and `permissions`, and keeps
> its already-approved optional `auth` configuration and validation unchanged.
> Schema 2's exact closed fields are `schema`, `name`, `entry`, and `permissions`.
> `permissions` contains only `file` and `content_sha256`. Duplicate or unknown
> fields, an unknown schema, non-UTF-8 input, or input over 64 KiB is rejected.

**KEL-96 AC-8.** Append:

> This criterion is for schema 1. Given a valid schema-2 descriptor on macOS, launching
> `keld-host` with no diagnostic flag starts the Bun `entry` and runs the event loop with
> no native window until the app creates one (GH-446).

**KEL-96 AC-11.** Replace with:

> Startup follows §4.4's state machine. Lifecycle `Ready` is emitted only after
> authenticated `HELLO` and, for schema 1, initial-window registration/navigation
> readiness, or, for schema 2, the UI loop's `Init` turn; it is never implied by
> connection or handshake.

**KEL-96 §4.4 step 2.** Read "canonicalize/open `entry` and, for schema 1, `renderer`".

**KEL-96 §4.4 step 7.** Replace with:

> 7. `CreateInitialWindow` (schema 1): create/register the window and finish its
>    initial renderer navigation on the UI thread. `StartLoop` (schema 2): install every
>    host component that serves the app's window calls, enter the UI event loop with no
>    window, and wait, bounded by the initial milestone deadline, for its `Init` turn on
>    the UI thread. Window calls are refused until step 8.

**KEL-96 §4.5.** Append:

> For schema-2 boots the host creates no window, so step 1 is not this coordinator's:
> window counting belongs to the GH-531 registry, and the legacy
> `AppWindowEvent::LastWindowClosed` UI milestone is unused. The registry still causes
> the host to write `LifecycleEvent::LastWindowClosed` after the final `Destroyed`
> under GH-531 criterion 32 and GH-531 T-11, preserving `window-all-closed` and default Quit.
> An initially empty facade boot does not synthesize that event. Steps 2–5 apply unchanged.

**KEL-139 "Recovery".** Append:

> Renderer-declared schema-1 recovery continues to preserve both native-window identity
> and document state. In a schema-2 facade boot (GH-446), each surviving native window
> retains its identity under GH-531 D-6. Recovery and adoption do not replace its
> document; otherwise-authorized page or app navigation follows existing policy.
> Old-generation authority retirement and filesystem-broker quiescence still precede
> successor Ready and privileged work. The host owns native allocation and lifetime; the application
> requests creation and navigation. Registry `Create` adoption (#449) prevents an
> extra allocation when an eligible survivor exists, without restricting legitimate
> later creates. This is the proposed successor wording under the current GH-446
> delegation. It does not amend or extend historical approval.

Falsifiers: any survivor loses native identity; recovery, replay or adoption replaces
its document; a `Create` allocates while an eligible survivor exists; or
schema-1 continuity changes. A legitimate extra application `Create` after eligibility
is exhausted is not a failure of this contract.

**KEL-139 AC-3.** Append:

> The same authenticated-generation `Ready` gate holds in schema 2. In its initial
> generation, host Ready precedes every application-created window. A successor may
> inherit surviving windows; it receives Ready after fresh authentication and the
> existing retirement/quiescence gates, and the facade becomes publicly ready only
> after accepted window subscription and complete replay (#449).

**Architecture 02, no-flag primary paragraph.** Replace "Initial `Ready` follows native
renderer navigation;" with:

> Initial `Ready` follows native renderer navigation in a schema-1 boot and the UI
> loop's `Init` turn in a schema-2 boot, which has no host-created window (GH-446);

**Architecture 06 §1, macOS no-flag primary.** Append:

> Schema 2 creates no native window on startup (GH-446). The UI loop emits
> `HostInitialized` on `Init`; on receipt the coordinator writes `Ready`.
> A successor receives `Ready` after fresh HELLO.

**`docs/engineering/keld-error-codes.md`.**

- `KELD-CORE-034`: on Linux, remove `initialWindow` from `keld.config.ts` to switch to
  renderer mode, and provide `index.html` or configure an existing renderer file.
- `KELD-CORE-035`: the message reads "The private schema-1 or schema-2 boot descriptor
  is invalid", and the fix reads "Remove duplicate or unknown fields and regenerate a
  bounded strict `keld.boot.json` of schema 1 or schema 2."
- Reuse the existing `KELD-CORE-044` entry in keld-core at the Pin. It covers a
  foreign or repeated Ready milestone as a terminal contract failure.
  Do not allocate a new registry entry.

### Types, platform notes, runtime seam and migration

Types (sketch):

```rust
// keld-core, private
enum InitialWindow { Renderer(PathBuf), None } // from schema 1 or schema 2
// Extend the existing ParsedBoot with `initial`; retain its other current fields,
// including the approved schema-1 auth configuration. This is not a replacement struct.
enum ReadyTrigger { InitialNavigation, HostInitialized } // chosen from InitialWindow
fn coordinate_window_events(
    events: &Receiver<AppWindowEvent>,
    router: &PrimaryRouterHandle,
    commands: &Sender<AppWindowCommand>,
    trigger: ReadyTrigger,
    first_milestone_deadline: Instant,
    pre_init_terminal: fn(&HostAppError) -> !,
) -> Result<(), HostAppError>;

// keld-core, public: the ordinary result preserves retained main-thread custody.
// The binary-owned callback is only for an unrecoverable pre-Init stall.
pub fn run_guarded(
    boot: ValidatedBootSelection,
    pre_init_terminal: fn(&HostAppError) -> !,
) -> Result<(), HostRunFailure>;

// keld-wv, public
pub enum AppWindowEvent {
    NavigationReady,
    LastWindowClosed,
    /// The UI loop delivered its `Init` turn on a backend that created no initial
    /// window (macOS: tao `StartCause::Init`, from `applicationDidFinishLaunching:`).
    /// Emitted at most once per process, never for a pre-`Init` event.
    HostInitialized,
}
impl WkWebViewEngine {
    /// Runs the same main-owner-aware loop with no initial window (GH-446).
    /// `service` and the custody output retain their current contracts.
    pub fn run_app_until_quit_without_window<F>(
        &mut self,
        commands: Receiver<AppWindowCommand>,
        events: Sender<AppWindowEvent>,
        service: &mut F,
        retains_main_custody: &mut bool,
    ) -> Result<(), WvError>
    where
        F: FnMut(
            MainThreadMarker,
            &mut dyn FnMut() -> Option<Retained<NSWindow>>,
            bool,
        ) -> Result<(bool, Option<Instant>), WvError>;
}
```

`run_app_until_quit_with_main_owner` and the new method share one private loop body,
parameterized by the startup milestone: initial navigation with its deadline, or
`Init`. Existing schema-1 wrappers keep their behavior. The new path does not replace
the presentation service with a no-op, move a `!Send` owner or bypass its custody
output. Its initial anchor is absent, not a fabricated native view. Under schema 2,
`run_app` skips the renderer read, the renderer dispatch thread and
`create_app_with_renderer_bridge`. Bridges for app-created windows are F02's.

- **Capabilities and manifest:** none. `keld.permissions.jsonc` and its digest rule are unchanged.
- **Wire:** no change to Ready (D-8). The #449 adoption and subscription-order
  amendments in GH-531 have their own explicit wire review gate.
- **Platforms:** Linux refuses schema 2. Windows admits the verified schema-2 boot from GH-1188 T2; this specification does not qualify Windows recovery (D-9).
- **Runtime seam:** the execution owner is unchanged: keld-core owns startup, keld-wv
  owns the UI loop, and keld-host owns process exit. There are no new OS grants. The
  crash domain is unchanged; only the recovery-arm moment moves, and only for
  schema 2 (D-3).
  - **Callback lifetime:** the backend emits `HostInitialized` from inside the loop
    closure's `Init` arm, through the existing `events` sender. The terminal function
    is a `fn` pointer with no captured state.
  - **Configuration** is captured once at `ResolveBoot`.
- **Migration unit:**
  - **Callers:** `run_app` (macOS), `parse_boot_bytes`, and `keld-host` `main` (the `run_guarded` terminal argument).
  - **Handlers:** `coordinate_window_events`.
  - **Config resolvers:** keld-cli `boot.rs`, `doctor.rs` and `dev.rs` consume the one
    resolver.
  - **Persisted state:** none.
  - **Temporary adapter:** none. The GH-531 legacy teardown arm is the permanent
    schema-1 close path (D-2).
  - **Compat facade:** #446 changes only host timing and adds its tests. #449 composes
    the public readiness barrier in AC-18 over the existing link/mirror; it does not
    replace the shared native API Ready policy. Entry qualification is AC-17, not an
    assumed consequence of an earlier host event.

### Pinned evidence and Electron v44.4.5 comparison

#### Historical source baseline at original approval base `3503a8aa`

The approved technical content was based on [Keld main at
`3503a8aa`](https://github.com/gyldlab/keld/tree/3503a8aa383427dcf50ccbf6653c4298e7fb8aad).
The table records that historical source state only. It does not describe the
current Pin of this split, `ec29b7ce`.

| Evidence | Observed behavior at the historical base / implication |
|---|---|
| `app_session/boot_contract.rs`, `parse_boot_bytes` | Only schema 1 is accepted; `renderer` is required. Schema 2 is an actual missing capability, not a compiler flag that already exists |
| `app_session.rs`, macOS `run_app` and `coordinate_window_events`; `wkwebview/mod.rs`, navigation callback | The host authenticates the role, installs services, then unconditionally creates the initial renderer window. NavigationReady triggers initial Ready. HELLO alone does not emit it |
| `app_session.rs`, `signal_ready` and successor installation | Recovery is armed only after the successful initial write; successor install retires old authority/awaits filesystem quiescence, replays Ready, then starts the new reader. A second call to signal_ready is not automatically ignored |
| `packages/@keld/api/src/app.ts`, `link.ts`; `packages/@keld/kipc/src/transport.ts` | Lazy lifecycle link, raw host-ready state and later-task transport delivery; coalesced-delivery and entry-order assertions still need independent runtime tests |
| `packages/@keld/electron/src/app.ts` and `index.ts` | The facade currently observes the native API Ready gate; BrowserWindow is not exported. An earlier host event alone does not implement the constructor |
| macOS `NativeWindowObserver` and `native_window_probe.swift` | Existing positive observation filters by title/layer. A zero-length result does not prove process-wide absence |
| `app_session.rs`, `HostRunFailure`; `keld-host/src/main.rs` | That base retained unresolved native custody, reported by borrow and conditionally skipped dev-stage removal. T-1 must preserve this contract |

#### Historical source reconciliation at Pin ec29b7ce

The following source owners already exist at the historical index Pin. These are
source-presence facts, not test receipts or native acceptance. At that Pin,
Windows admission was debug-test only; product admission came with GH-1188 T2.
T-1 reuses these owners and fixes only a gap that a current-Pin test proves.

| Evidence at the historical Pin | Pinned source behavior and T-1 boundary |
|---|---|
| `crates/keld-core/src/app_session/boot_contract.rs:37-139@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` | The closed schema-2 document parses to `InitialWindow::None`; schema 1 retains its renderer and optional auth path. Do not add another parser. |
| `crates/keld-cli/src/boot.rs:380-410@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` | The CLI stages schema 2 without a renderer on macOS and Windows. Linux rejects the declaration before it creates a bootable stage. |
| `crates/keld-core/src/app_session.rs:1345-1383@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` and `crates/keld-core/src/app_session.rs:1473-1507@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` | Linux and Windows product hosts refuse schema 2 with `KELD-CORE-034`. Windows has a debug-only test admission; it is compiled out of product builds. |
| `crates/keld-core/src/app_session.rs:2389-2518@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` | The macOS path selects `HostInitialized`; its coordinator owns the first-Init deadline and terminal call. |
| `crates/keld-core/src/app_session.rs:4670-4881@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` | The coordinator checks the selected trigger and deadline, then invokes the borrowed terminal on expiry. |
| `crates/keld-wv/src/wkwebview/mod.rs:411-445@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` | The UI loop emits the genuine Init event. |
| `crates/keld-host/src/main.rs:146-170@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` | The no-flag binary supplies the borrowed, diverging pre-Init terminal callback. T-1 must preserve it and the retained main-thread custody contract. |
| `crates/keld-host/tests/no_flag/macos/facade_ready.rs:19-134@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` and `crates/keld-host/tests/no_flag/windows/facade_ready.rs:54-122@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` | Native macOS Ready/zero-window and Windows product-refusal tests exist. Their presence does not prove they ran on this review head or replace real-device receipts. |
| `packages/@keld/api/src/link.ts:172-184@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` and `packages/@keld/api/src/link.ts:227-251@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` | The private window source publishes public Ready only after raw Host Ready and accepted Subscribe/replay. #449 owns its constructor and native acceptance gates. |
| `packages/@keld/electron/src/index.ts:13-40@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` and `packages/@keld/electron/src/browser-window.ts:254-410@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` | The facade exports `BrowserWindow` and its Host-backed implementation. #449 still owns the acceptance of subscription, replay, identity, adoption and first-window behavior. |
| `crates/keld-host/tests/no_flag/macos/facade_ready.rs:19-37@ec29b7ce2b155a8c98f96036cbb9c54488b5c302` | The process-wide native-window census is distinct from the older title-filtered positive observer. A missing capture permission is not interpreted as zero windows. |

The source paths above do not prove that tests ran. The review of this specification
does not claim native acceptance.

The requested oracle is [Electron v44.4.5, commit
`694f4585`](https://github.com/electron/electron/tree/694f45852a0f1726cd23bfd379854de489cccb65):

**Electron v44.4.5 behavior comparison**

- **Main-code loading before initialization completes:** [`lib/browser/init.ts`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/lib/browser/init.ts), `appCodeLoaded`;
  [`electron_browser_main_parts.cc`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/electron_browser_main_parts.cc), `JoinAppCode`; [`esm-spec.ts`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/spec/esm-spec.ts), awaited initialization cases
  CJS and awaited native ESM are distinct checks. A synchronous top-level fixture cannot qualify awaited ESM
- **isReady state, readiness promise and ready observers:** [`browser.cc`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/browser.cc),
  `DidFinishLaunching`;
  [`promise.h`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/common/gin_helper/promise.h) One
  initialized state; late whenReady works. Do not assert that every ready listener precedes every promise continuation
- **No constructor before initialization:** [`electron_api_browser_window.cc`](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/shell/browser/api/electron_api_browser_window.cc), constructor guard Host enforcement plus a facade-visible refusal; window initialization is not the prerequisite for
  application Ready
- **Supervised main-role replacement:** No corresponding Electron main-process recovery contract is supplied by these sources Keld recovery is its own contract; keep its corpus cell
  unknown rather than report an Electron PASS

The inspected target is [draw.io desktop `31.7.0`, commit
`2edf9fb9`](https://github.com/jgraph/drawio-desktop/tree/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e).
Its [`package.json`](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/package.json)
declares native ESM and `src/main/electron.js`. The
[`entry`](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/src/main/electron.js)
registers `whenReady`, then its normal startup path calls the window-creation
function, which constructs BrowserWindow and navigates it. Its local window registry
is initialized afresh in a new main process. These are the target-derived reasons for
testing imported-module evaluation, public readiness, native first creation and
host-backed survivor adoption separately.

The target's [`package-lock.json`](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/package-lock.json)
resolves Electron **44.5.1**, while package.json requests `^44.2.0`. **44.4.5 is the
explicit comparison oracle for this task, not the target lockfile's runtime.** A
shipping compatibility receipt must name which executable actually ran. The admitted
target dependency graph and its evaluation timing remain AC-17's qualification work;
this source inventory alone is not a draw.io launch PASS.

The bounded graph inspection found no top-level await in the entry and its nine
relative main modules; the full transitive closure and integrity-pinned package bytes
remain unqualified. AC-17's imported dependency that calls `whenReady()` early is an
adversarial case, not a claim that an inspected draw.io dependency makes that call.
One concrete target requirement is pre-Ready enumeration: the entry calls
`contextMenu(...)` before its Ready registration, and the locked
[`electron-context-menu` 5.1.0 entry](https://github.com/sindresorhus/electron-context-menu/blob/v5.1.0/index.js)
calls `BrowserWindow.getAllWindows()` and registers `browser-window-created`.
At the current Pin, `getAllWindows()` reads a snapshot gated on public Ready.
#449 must make already-applied facts from the current generation readable
synchronously, even before the correlated `Subscribed` reply. The getter adds
no reader, Host call, or wait; it materializes wrappers lazily and reuses them
for existing identities. Replay applies facts, not wrappers. Exclude retired
or failed generations. Only the replay barrier guarantees a complete mirror.

**Fixture:** Apply survivor A; hold survivor B, `Subscribed`, and Host Ready.
The getter returns only A with no outgoing frame, and Ready/Create stay
blocked. Deliver B and the correlated accepted reply: the getter returns A
and B with the same A wrapper. Public Ready/Create stay blocked until Host
Ready. The current Ready-gated getter fails the first read.
The constructor guard and host pre-Ready call refusal remain unchanged. This
publisher-tag source check is not a full npm-tarball byte or target-runtime receipt.
