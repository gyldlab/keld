# Verification and performance
Part of: [index](index.md)
Owns: Test mapping, regression situations, platform acceptance and performance impact.

## 7. Test plan & evidence

### Test mapping

- **AC-1, AC-2:** Reuse `approved_schema_two_facade_boot_accepts_no_renderer`,
  `facade_stage_host_preflight_requires_no_renderer_file`,
  `schema_two_strictly_rejects_renderer_auth_profile_unknown_and_duplicate_fields`
  and `schema_one_still_requires_renderer` (keld-core). Test non-null and null
  renderer values independently. Each must return `KELD-CORE-035`. Retain the
  valid no-renderer control. Anti-flake: pure parse and private temp stage.
- **AC-3:** `initial_window_none_stages_schema_two_without_renderer`, `initial_window_none_with_renderer_is_a_staging_error`; unit (keld-cli);
  `stage_is_random_owner_private_new_inode_and_byte_consistent` unchanged Anti-flake: temp dirs
- **AC-4, AC-7:** `schema_two_ready_precedes_every_window_and_quit_is_ordered`; real macOS no-flag integration with the dedicated process-wide application-window
  observer and its hidden/untitled/different-title controls. `init_arm_alone_emits_host_initialized` (including pre-Init Opened) and
  `init_disarms_the_milestone_deadline`; keld-wv unit Anti-flake: native observation fenced at READY; unavailable is not zero; past Instant and
  constructed events; allocation-history control for any never-allocated claim
- **AC-5:** `schema_two_ready_waits_for_host_initialized`; keld-core router unit.
  Anti-flake: echo-fence ordering, bounded by frames, not time.
- **AC-6:** Reuse `facade_and_renderer_ready_milestones_cannot_cross_or_repeat`
  and the router observation. Use separate fresh fixtures for foreign-first and
  duplicate-valid triggers, in both boot kinds. Check the existing
  `KELD-CORE-044`, the acceptance state, Ready count and recovery admission.
  Mutate the boot-kind and once-only checks independently. Anti-flake: no timing.
- **AC-8:** `schema_two_successor_reads_ready_once_and_host_creates_no_window`; macOS recovery integration Anti-flake: existing recovery support; fence after
  `READY`
- **AC-9:** Reuse the GH-532 rule 4 oracles `uncited_cells_are_unknown` and
  `records_v1_agree_with_their_cell_and_platforms` in keld-compat's corpus registry.
  Exercise the uncited `app.ready.recovered-generation` cell: reject a pass verdict
  and, separately, a pass record for an otherwise valid unknown manifest.
  The unknown/unknown control passes. No today-test proves supervised recovery.
  Anti-flake: deterministic manifest and record validation.
- **Separate late-listener regression:** `app.ready.api-first-late-listener`
  in `app-surface.test.ts` checks `lateListener=0` after Host Ready.
  Replaying cached Ready must fail that test, not the AC-9 evidence check.
  Anti-flake: observer child process and explicit listener-order markers.
  Adoption remains AC-19 / GH-531 criterion 46.
- **AC-10:** the named existing tests; `lifecycle_corpus_rust_oracles_execute` Anti-flake: unchanged
- **AC-11:** `schema_two_descriptor_is_refused_before_any_application_resource` in Linux no-flag CI; verify no endpoint, child or window. The planned control must distinguish rejection at early validation from the later refusal guard. GH-1188 defines separate Windows product admission criteria.
- **AC-12:** `app.ready.emitted-once` and `app.when-ready.is-ready-agreement` (`electron-app-v1`, #656) and `app.when-ready.host-ready-gate` run unchanged;
  "before any window" is AC-4's keld-host test Anti-flake: unchanged cells
- **AC-13:** review T-1 against the B-1-approved §4.10 text. Recompute the KEL-96 header over those exact decision bytes with
  `awk '/KEL96_DECISIONS_V1_START/{f=1;next}/KEL96_DECISIONS_V1_END/{f=0}f' docs/specs/kel96-no-flag-host-boot.md | shasum -a 256`;
  preserve the separately recorded original D1–D11 approval digest. Anti-flake:
  deterministic exact bytes; removing D12 or one required amendment must fail.
- **AC-14:** `closed_event_channel_before_host_initialized_is_startup_failure`; keld-core router unit Anti-flake: echo fence; dropped sender, no timing
- **AC-15:** `init_wait_expiry_is_typed_startup_failure`; bounded terminal-callback observation plus AC-20 child fixture Anti-flake: past deadline; typed
  error received once; no ordinary-return marker
- **AC-16:** `create_before_ready_is_refused_with_040` in F02-T2 (#449) Anti-flake: registry unit, no GUI
- **AC-17:** synchronous CJS, synchronous native ESM, early dependency lifecycle call, coalesced HELLO/Ready and delayed-listener fixtures; a separate
  awaited-ESM comparison probe Anti-flake: explicit evaluation and delivery markers, controlled fences; no generic ESM PASS from a CJS test
- **AC-18:** `public_ready_waits_for_subscribed_replay` in #449, both Ready/Subscribe arrival orders, empty/nonempty replay and refusal Anti-flake:
  hold/release the correlated reply and inspect all three public observables
- **AC-19:** GH-531 criterion 46 and `host_identity_does_not_alias_facade_counter`; #449.
  On macOS, compare both KEL-139 document nonces before role loss, after replay and
  after one adoption, with ordinary navigation absent. Run each continuity control
  and the separate navigation control. Anti-flake: independent host ids, native
  identity and document observations, exact allocation receipts, two legitimate creates.
- **AC-20:** `pre_init_failure_preserves_main_custody_and_stage`; child-process terminal test plus existing retained-custody regressions Anti-flake: typed
  error/exit receipt, explicit release markers; no successful-drain inference from death

**Historical-pin source reconciliation.** The original first-RED statement belongs to
historical approval base `3503a8aa`; it is not a valid RED at source Pin `ec29b7ce`.
At that Pin the parser, CLI stage producer, `HostInitialized` coordinator, first-Init
deadline and terminal callback exist. Linux refuses during staging. Windows then
refused product boots with `KELD-CORE-034` outside debug-only test admission; this
is historical, superseded by GH-1188 T2 (#1389). Reuse the existing owners; do not
expect a valid schema-2 parse to fail. Source presence is not native acceptance.

**Failure-first receipts for remaining gaps.** For each remaining AC atom, retain the
exact source head, command, intended failing assertion, observed RED, GREEN and
one-at-a-time mutation result. A stub-host PASS cannot substitute for AC-4's real
macOS native observation. Each control must exercise its own causal fault; one broad
reverted implementation is not evidence that all controls work.

| Regression/recovery situation | Required preserved behavior | Owner/test boundary |
|---|---|---|
| Schema-1 boot, including existing auth | Same strict descriptor, host-created renderer window and navigation-triggered Ready | AC-2/10; existing KEL-96/KEL-139 fixtures |
| Bad, missing or stale HELLO | No Ready or privileged service admission; existing one-attempt startup result | Existing authenticated-link negatives plus AC-5 |
| Bun dies before first successful Ready | Startup failure, no successor provisioning | Existing pre-ready crash test; AC-14/15 |
| Init never arrives or a wrong trigger arrives | Typed failure, no Ready/recovery; existing custody retained | AC-6/15/20 |
| Bun dies after facade Ready with zero windows | Fresh authenticated successor, one replayed Ready, no automatic window | AC-8 |
| Bun dies with surviving facade windows | Retain all native identities; recovery/replay/adoption do not replace documents; existing navigation policy; transfer/replay once; eligible Create adopts | GH-531 D-6/c30/c46, AC-18/19; ClosePending remains #450 |
| Retired generation still has filesystem work | Quiescence and authority retirement precede successor Ready and privileged work | Unchanged G2 filesystem-drain test; AC-10 |
| Delayed old-generation EOF or stale window reference | Cannot fail/replace successor or operate its windows | AC-10 and GH-531 generation/admission tests |
| Quit with zero windows / renderer close | Existing correlated reply, revoke, child reap, UI-exit ordering; schema-1 LastWindowClosed unchanged | AC-7/10; no unrelated shutdown change |
| Windowless session after Init | No first-window timer and no synthetic last-window event | AC-7 and D-8 |

Required GH-446 OS acceptance: macOS on a physical Mac and Linux AC-11 in CI.
GH-1188 owns Windows admission evidence. This revision runs no native acceptance;
every unrun lane stays unrun until an actual receipt is attached.

## 9. Perf impact

- **Renderer boots:** none.
- **Schema-2 boots:** the host removes navigation from its Ready prerequisites; the
  first requested window follows the qualified app/facade path and a Create round trip.
  Module evaluation and host startup overlap, so source order alone does not quantify
  either latency delta.
  The architecture 01 §5 "cold start → first paint" row can move for facade boots; it
  is measured under X05-T1's registered metric. This spec makes no performance claim.
- **Other consumers:** INFERENCE: KEL-270's Windows updater health gate requires
  the app to reach application `Ready`. GH-1188 T2 makes the verified schema-2 boot
  available on Windows; this specification does not qualify the updater health gate.
