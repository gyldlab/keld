# W4 integration proposal — owner handoff

Status: draft proposal. No Windows product activation is implied.

Current owner decisions: the [GH481 Windows envelope](https://github.com/gyldlab/keld/issues/481#issuecomment-6800617450) approves one monitor, one active target, primary bounds at origin, per-monitor-V2 DPI evidence, text scale 1.0, high contrast off and light appearance. Post-Init refresh uses the two reviewed scale and theme events with current-reader fencing. The [GH446 deadline decision](https://github.com/gyldlab/keld/issues/446#issuecomment-6962777320) sets one absolute 30-second caller deadline: 10 seconds to UI-loop entry, the unchanged 15-second Init and 5 seconds for replay. [#1531](https://github.com/gyldlab/keld/issues/1531) owns the production integration. The broader F1–F8 experiment, its 5-second fixture deadline and the pending-approval wording below are historical pinned evidence.

Owning issue: [GH1186](https://github.com/gyldlab/keld/issues/1186). Shared contract owners: [GH481](https://github.com/gyldlab/keld/issues/481), [GH446](https://github.com/gyldlab/keld/issues/446), and the existing GH531 window subscription. The GH1188/W2 lead owns application of any native-loop or Core-coordinator change.

## First-Init ordering handed to #1531

[#1531](https://github.com/gyldlab/keld/issues/1531) owns the production first-Init integration. Required order: native capture completes, then the timestamp is recorded, then the desktop event is enqueued before the Init event, which carries that timestamp. The earlier conditional patches and their helper proof no longer apply to main; they stay in history at commit `09d49aa76`.

## Replacement primary acquisition handed to #1531

The [approved GH481 proposal](https://github.com/gyldlab/keld/issues/481#issuecomment-6686490913) (§5) requires replacement resampling, separate from the ongoing scale and theme refresh. Retiring the current primary clears its eligibility and the eligible cached desktop facts; epoch and display-ID history stay. A replacement primary needs a fresh native acquisition after Init and cannot complete Subscribe from the retired cache. A failed or unsupported acquisition gives correlated `KELD-CORE-049` with no replay and no survivor adoption. The first accepted replacement observation advances the epoch even when its facts are unchanged. All of this runs under the 30-second caller deadline.

## Historical source bases

| Source | Inspected revision | Meaning |
| --- | --- | --- |
| Current main / this task worktree | `df99602ef10abd2cd6f3b5c633ba6d1cffee97bc` | No shared desktop extension is present on this base. |
| Lead PR1397 | `50dcc36afc0a10fcfe97846d244ff63342de35c0` on `agent/gh-1188-release-receipt-drain-20261104` | Source the removed native seam patch targeted; PR was open/draft when inspected. |
| Shared S1 implementation | `e09b520eaee1e4bd69bd0bde2137ec52f0fed18a` | Immutable existing implementation, inspected with `git show` on the Mac owner repository. It is not on main or PR1397. |
| Branch containing S1 | `agent/gh-502-macos-mvp-composition-20261101`, inspected head `22f845714515f337c3d51b82c04335afa7d6f827` | The inspected desktop mirror, codec, router, and canonical specification are unchanged from e09b. |
| Published GH481 draft PR1164 | `5de312ec0c8517cbb57733baaebc63e5d9ccd343` | This published specification draft is not the S1 implementation or a Windows approval. |

The complete e09b commit changes 50 files. Do not cherry-pick that entire composition into the W4 tree. The shared owner must publish or explicitly compose the portable subset onto the approved lead baseline. W4 feasibility uses immutable existing shared-source inputs; it must not create another maintained mirror.

## Required shared-owner composition, split from the native seam

The following is an exact dependency map, not authorization to edit these files from W4. A blanket macOS-to-Windows cfg replacement is unsafe because the same files also contain unrelated macOS authentication/dialog paths.

| Owner-controlled path / symbol | Required narrow delta and retained contract |
| --- | --- |
| `crates/keld-wv/src/engine.rs`: `AppDesktopRect`, `AppDesktopDisplay`, `AppDesktopFacts`, `AppWindowEvent::DesktopObserved` | Compose the existing e09b owned-data definitions. Widen only these desktop definitions from `#[cfg(target_os = "macos")]` to `#[cfg(any(target_os = "macos", windows))]` after Windows contract review. Retain S1's removal of `Copy/Eq` from the event enum. Amend AppKit-only unit/identity comments to the reviewed platform contract. Do not restore the older macOS-only HostInitialized cfg over the lead's Windows work. |
| `crates/keld-wv/src/lib.rs`: desktop reexports | Apply the same narrow desktop cfg widening. The seam's `crate::AppDesktopFacts` resolves only after this prerequisite. |
| `crates/keld-ipc/src/window.rs`, its codec fixtures, `docs/engineering/keld-error-codes.md` | Reuse S1 tag 7, the existing complete optional snapshot schema, checked u64 epoch, and typed 049 unavailable result emitted by `window_router.rs::desktop_unavailable`. No new channel, frame version, authority, or substitute error number. |
| `crates/keld-core/src/app_session/window_router.rs`: desktop fields/helpers and tests | Compose the existing `DesktopEpoch`, pending Subscribe state, qualification, completion, observation, and retirement logic; widen only their cfgs. Keep the existing current-generation/writer/window lock order. Reuse one ordered desktop → survivor windows → correlated Subscribed batch. No subscriber bit or replay while pending, no event to unadmitted/stale roles, and no replacement map/router. |
| `crates/keld-core/src/app_session.rs`: `PrimaryRouter::finish_start` and caller options | Select `WindowSession::with_desktop` only for the approved immutable Host-selected Windows path. The e09b source currently selects it under a macOS cfg; widening that branch to all Windows sessions would incorrectly change existing Windows Ready. The native callback, Core requirement, and facade selection must come from the same owner-controlled decision. Its encoding remains an approval gate. |
| `crates/keld-core/src/app_session.rs`: Init receiver/coordinator | Port the S1 one-preceding-desktop deadline exception onto the lead's current Windows coordinator, without replacing its release/lifecycle work. Require the selected desktop sample before HostInitialized, reject duplicate pre-Init observations, and preserve the approved 30-second caller deadline (10 s loop entry, 15 s Init watchdog, 5 s replay). A late receiver may inspect the authentic on-time Init timestamp after at most one preceding desktop event; no event stream may renew the deadline. Unselected Windows sessions retain the current path. |
| `packages/@keld/api/src/window-codec.ts`, `window-source.ts`; `packages/@keld/kipc/src/transport.ts` | Reuse the existing S1 decoder/mirror and ordered application point. Retain full-snapshot validation, equal-epoch consistency, increasing epochs, explicit invalidation, and retired-source refusal. Local screen/theme getters must issue no transport frames. |
| `packages/@keld/api/src/window-close-receipts.ts`, `packages/@keld/electron/src/browser-window.ts` | Compose both S1 fixes for windowless desktop events before dereferencing `fact.window`. A codec/mirror-only test cannot prove these real consumers safe. Coordinate BrowserWindow changes with the W2 lead. |
| `packages/@keld/api/src/app.ts`, canonical preload/transport producer, `screen.ts`, `native-theme.ts` | Preserve S1's single public-Ready/mirror source and refusal surface. The current `nativeFacadeBootSelected && hostLaunchFacts !== undefined` selector is approved only for macOS development, because only that Host emits the qualifying launch record. Windows activation under the approved envelope needs one immutable Host-owned selection, carried through the canonical preload by #1531. Do not synthesize macOS launch facts, read mutable app environment, or widen the selector by OS string. |

Historical W4 evidence: the unavailable control exposed the then-missing `KELD-CORE-049` catalog entry.
Under the [narrow claim](https://github.com/gyldlab/keld/issues/1186#issuecomment-6646655855), the approved
S1 entry was copied verbatim without widening its macOS scope; nine error-registry tests passed. The
historical `just llms` rebuild added seven lines to `llms-full.txt`; the index was byte-identical,
six generator tests and `llms-check` passed. Both files already exist in the main baseline
(`2c3f87012d1c66c0ecc6dd1c4473785a0c71d0a2`) and are unchanged by this PR. The actual portable Core error
producer and Windows selection remain part of the owner composition above.

### The post-Init update dependency is separate

In the exact e09b source, the router can accept later desktop observations, but the Core coordinator rejects `DesktopObserved` after Init: its branch checks `init_seen` and `desktop_seen`, and its receiver rejects an additional desktop event after the first allowance. The macOS native producer contains only the Init emission. Therefore ordered-update tests at the router/mirror boundary do not prove production native refresh delivery.

The owner proposal must distinguish two states: the single required pre-Init sample, and ordinary selected native refresh observations after Init. A reviewed post-Init path would route later genuine observations through the same router/writer without rearming Ready, resetting the epoch, or giving them a watchdog exception. The GH481 envelope approves the two reviewed scale and theme events as that source; #1531 owns its Windows application. The supplied patch implements only the first sample seam. It does not conceal this missing dependency.

## Windows identity mapping proposal

**Recommendation:** a bounded Host-session map from a complete observed native target-set identity to the existing nonzero u32 mirror ID. The GH481 envelope approval keeps this bounded map for the one-monitor scope.

The key for one logical monitor is the canonical sorted set of all clone-target tuples in its validated `nativePaths` records:

```text
[
  adapterLuid.high,
  adapterLuid.low,
  targetId,
  targetDevicePath.toLowerCase()
]
```

The adapter LUID is Windows' locally unique adapter identifier. Preserve the exact signed high word and unsigned low word as separate integers; do not round a combined 64-bit value through a JavaScript number. Retain the raw source/target tuple as evidence. Source IDs, GDI names, HMONITOR pointers, enumeration positions, dimensions, and theme values are not identity keys.

The canonical set must be nonempty, sorted by explicit lexical comparison of the serialized full tuples, and contain no ambiguous duplicate target records. Each native target path must be the complete validated nonempty path from the native API. The case-normalization and clone-group interpretation are part of the pending contract, not a claim of cross-reboot hardware identity. A changed target-set membership is a different logical identity. A missing or ambiguous native match yields unavailable.

Proposed bounds and lifetime:

1. The current feasibility adapter admits exactly one logical display. More than one display is captured as raw native evidence but yields unavailable for the shared logical projection until mixed-DPI layout is independently qualified.
2. At most 32 unique native target tuples per logical identity. Larger or malformed sets yield unavailable.
3. At most 32 distinct canonical identities for the entire Host session. IDs are allocated once as checked nonzero u32 values, starting at 1, after complete fact validation. Each distinct canonical target set maps to its own retained ID; the clone-target tuples inside one set share that ID.
4. Retain removed identities; do not evict or reuse IDs. Returning identities, reordered native records, a new primary role, and Bun recovery reuse the same map. Host restart may create a new map and different IDs.
5. The 33rd distinct identity yields an unavailable observation without partially changing the map. A later return to a retained identity can again resolve its existing ID; this does not revive a retired role or an expired Ready waiter.
6. Forced-colors/high-contrast observations currently yield unavailable for the effective-dark projection until the appearance policy is separately qualified. The native probe still records those facts.
7. Preserve the shared bounds: no zero ID, exactly one valid primary, at most 32 active displays in the shared codec, checked positive rectangles, finite positive scale, and a complete encoded event no larger than 32 KiB. The stricter one-display feasibility projection is stated separately.

A session allocation number is an opaque reference to a verified canonical native target set. It is not the index of the current enumeration, an Electron display ID, a truncated pointer, or a constant singleton display. Since the observed machine can have one display, actual live evidence may naturally show ID 1. Contract controls must prove that a different canonical target set receives a different ID and that the original set keeps its ID after reorder/removal/recovery.

### Alternative evaluated: keyed deterministic u32 hash

| Property | Host-session map | Keyed u32 hash plus full-identity collision guard |
| --- | --- | --- |
| Native input | Same complete validated tuple set | Same complete validated tuple set |
| Mapping | Retained one-to-one lookup; allocate next unused ID | Hash with one fixed Host-session key; reduce to u32 |
| Refusal | Missing/ambiguous identity or 32-entry exhaustion | Same failures, plus zero hash or collision |
| History needed | All previously allocated identities, up to 32 | All previously assigned IDs and full identities, up to 32; checking only currently connected displays is insufficient |
| Reorder/recovery | Stable within Host session | Stable only while the same key and history survive |
| Additional machinery | Checked counter and bounded map | Chosen keyed algorithm, key initialization/lifetime, truncation rule, and collision/refusal implementation |
| Authorization meaning | None | None |

Hashing does not remove the retained map: without full historical collision checks, a disconnected monitor's ID can later alias another native identity. A per-session key cannot promise stable IDs across Host restarts; persisting a key would add a new storage contract. The bounded allocation map has the same required identity evidence and less machinery. Recommend it for this bounded slice, subject to owner agreement. No identity choice may be treated as a permission or principal.

## Review and evidence required before owner application

The existing approvals are [the bounded S1 decision](https://github.com/gyldlab/keld/issues/481#issuecomment-6556306946), [its macOS selection/watchdog follow-up](https://github.com/gyldlab/keld/issues/481#issuecomment-6557264649), and [the GH446 Ready contract](https://github.com/gyldlab/keld/issues/446#issuecomment-6371650353). The later [GH481 envelope](https://github.com/gyldlab/keld/issues/481#issuecomment-6800617450) and [GH446 deadline](https://github.com/gyldlab/keld/issues/446#issuecomment-6962777320) decisions approve the bounded Windows scope; they do not approve complete global freshness.

The #1531 owner composes the portable S1 subset and this seam inside the approved envelope and deadline. Exact-source review still covers the Host selector, first-sample ordering, the 10/15/5-second deadline boundaries and the post-Init event path. Review must point to exact proposal/test bytes or the resulting commit. The nearest native-code instructions and independent review must also cover any new Windows unsafe API boundary.

Required falsifiers for integrated owner work include a valid authenticated Subscribe before any sample, unavailable with zero replay, ordered update/invalidation, latest-facts-plus-survivors recovery replay, retired role/document refusal, equal-epoch contradiction and regression, identical-correlation duplicate rejection, and stale late-native completion. Check both real window-only consumers. Check selected first-Init ordering and both deadline boundaries through the real coordinator, including a duplicate-desktop attempt to postpone expiry. Keep unselected Windows behavior as a negative control.

Native observations and synthetic identity/codec controls must be reported separately. Real global display/theme-change qualification remains a separate serialized native slot; do not change global settings just to produce evidence. No statement in this handoff authorizes W4 to modify the lead's shared files, merge main, or enable auto-merge.
The executable single-primary proposal also refuses a physical work area outside its monitor before identity allocation. This is a conservative qualification rule, not a universal MONITORINFO guarantee. It sits inside the approved one-monitor envelope.
