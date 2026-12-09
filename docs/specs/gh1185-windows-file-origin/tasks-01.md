# GH-1185: Original staged task gates (1/1)

Part of: [index](index.md)
Owns: Original lines 2200–2303; Original staged task gates

## 6. Tasks: Original staged task gates (1/1)

### 6. Tasks (each ≈ one PR; ordered; owner; blocking dependency)

**Execution order (r17, review 4429148711): T0 → T1 → T2 → T4 → T3 → T5 → T6 → T7.** The task
numbers are kept because W1 cites them (`gh1184` `eae63da8` L932, L1303–1304, L1344). T3 waits on
T4's `did-stop-loading` producer; T4 has no dependency on B21 and needs nothing from T3 (no
AC-7–AC-9 cell dispatches an eval, and their page oracles read CDP in the harness).

The dependency fields index the original task's gates; they do not move a merge-only or cell-only gate to implementation admission. P3, P4 and P5 retain their original prose and correspond to Q-10, Q-5 and Q-13. The original execution order and external owner conditions govern.
### T-0: this spec + architecture deviations

- **Blocked by:** B-1, B-2, B-3, B-4, B-5, B-6, B-7, B-9, B-10, B-11, Q-1, Q-2, Q-3

- [ ] **T0 — this spec + architecture deviations** (owner: @amishabenramani). Blocks only on
  items completable before implementation (r16, review 4428004695), each with its owner: B1
  (@amishabenramani), B2's §5 amendment (#1192 owner; the module itself gates T2's merge), B3
  (GH-544/GH-540 owners with #539), B4 (#541/#460 navigation-policy owner), B5 (error-registry
  owner), B6 (KEL-254 owner), B7 (W1 owner), B9 (Windows operator; keld-research PR #38
  merged), B10 (instruction owner), B11 (#540 owner), Q1 and Q2 (the #1185 owner, recorded with
  B1) and Q3 (#539/#459 with #464/#567/#537). **B8 is not a T0 gate:** only T2's own AC-20
  device cells clear it, so a T0 edge on it would point backwards (T0 → T1 → T2 is the order).
  B8 stays a mandatory pre-T2-merge gate: no T2 feature is marked complete, merged or
  release-qualified while B8 is failed or unmeasured, and no pre-T0 proof or waiver route is
  named.
### T-1: conformance entries first

- **Blocked by:** T-0

- [ ] **T1 — conformance entries first** (`keld-compat` owner): root-only `file:` service,
  `~`/100-byte/reparse refusals, `will-navigate` notification-only + derived allowlist,
  `did-fail-load(-10)` for opener refusals, separate baseline CSP, `hso`/`hsoz` serving
  (classic script/stylesheet/image/font read by Chromium from the held object after verification,
  held until retirement; `keld dev` Host-serves every request;
  `.lnk` refused in every context; `file:` workers unconstructible; `file:` CSP host-sources
  unsupported; app headers applied to documents, `fetch`/XHR and CORS-mode loads only), remote `did-navigate`
  status ordering and empty `httpStatusText`, and the divergences stated elsewhere: page-initiated
  `file:` navigation cancelled until Q27 (B19), `reload()` of a `file:` document refused until
  Q22 (c), a cancelled redirect hop failing its Host attempt, one pending Host attempt per webview,
  evaluation refused after a failed
  Host attempt and possibly run in a later remote document (§4.7 step 1), the
  `MAX_PENDING_EVALS` bound, `Runtime.enable`'s console-argument serialization, the refusal of a
  case-sensitive root, ancestor or in-root directory, Host-serving of a case-variant root
  spelling, and the `413`/`503` capacity outcomes with their `did-fail-load` codes, including the
  `keld dev` over-cap refusal release does not share, the page-initiated navigation cap and the
  coalesced signals of cancelled navigations under a page's storm (§4.11). Blocks on T0.
### T-2: one opener, admitted root, loading path, containment

- **Blocked by:** T-1, B-2, B-8, B-16, B-18, B-19, B-20, Q-29, AC-20, AC-30, AC-31

- [ ] **T2 — one opener, admitted root, loading path, containment** (Windows W3 implementer):
  parser + goldens (AC-5), `open_regular_beneath` + `tree()` + `open_pinned_leaf` migration
  (AC-4), root retention and boot migration, `file:*` filter/handler and `Navigate` loading
  with the safety atoms the loading path needs (r15): §4.6 rule 1's header issuance, nonce, causal
  attribution (unproven mode refuses every Host `file:` attempt, B18), **`HOST_ATTEMPT_START_BOUND`
  and its failure terminal (r17)**, all through one keld-wv attempt entry point, the raw
  `ContentLoading` and `NavigationCompleted` handlers that deadline, the holds and §4.4 consume,
  the STA navigation audit, §4.4's nonce credit, and
  rule 2's B19 cancel of every page-initiated `file:` target, without which an uncreditable
  page-initiated `file:` document would reach W1 FailedClosed and `onLoss` (§4.4)
  (AC-1–AC-4, AC-6, AC-17–AC-19, AC-22–AC-31, and AC-8 (l)/(m)/(n), B18's checks; the [TARGET, B13]
  cells AC-1 (ii) and AC-2 (ii) read blocked until B13 and T7 re-runs them; AC-24's listener
  cells run in T5), `hso` classification, R10, session root pin,
  drive-letter admission, the extended KEL-66 test, the `WEBVIEW2_*` refusal and the `keld dev`
  launcher's `env_remove`, both over one case-insensitive `vars_os()` enumeration (AC-28 (iv′)),
  the policy refusal,
  the `Origin` classifier, the verification-handle hold and its release rules, arm (b) for
  Host-served responses with its reservation ledger and constants (§4.5), both case-identity
  locks, the §4.11 bounds T2's handlers own, the receipt validator (AC-20–AC-23 consume it) and the
  test-only header policy seam. Merge blocks on its AC-20 receipt (a, b, c), **the AC-30 and AC-31
  receipts with every mutant RED and Q29's gate (r17: Q9's limits and overflow negatives are
  mandatory T2 gates)**, and B8, B16, B18, B19, B20, the
  issue-scoped `crates/keld-wv/AGENTS.md` sanction for the registry calls and
  `crates/keld-update/AGENTS.md` update for the case-flag read, each with its unsafe gate,
  public API + permission gates, the `keld-guard` unsafe-trigger line, #1192 T1 (B2).
### T-3: settled eval

- **Blocked by:** T-4, B-2, B-3, B-5, B-14, B-17, B-21, AC-11

- [ ] **T3 — settled eval** (same, with #539 for the facade's `executeJavaScript`, its load wait
  and the `(G, s)` wake-up): `WebEngine::eval` destination form, self-test, context
  tracking, the one `Pending → Retired | Settled` machine, per-correlation object groups, role correlation (AC-10–AC-13); AC-14 after B3. The final admission
  fence lands once, with the first of W1 T2b (`6ab2dc9d` §6) or this task to merge, and the other
  extends it (W1 §4.4); W1 landing it clears no B21 item for the eval use. The Bun facade half of AC-10 (i) and AC-12 reads
  blocked until B13 and T7 re-runs it. Blocks
  on **T4 (r17: the native `did-stop-loading` producer and `isLoadingMainFrame()` of AC-10 (i), and
  rule 2's allowlisted `https:` replacements of AC-11 and AC-12)**, B2, B3, B5, B14 (`Runtime.enable` from create: a written waiver or a design change before
  T3), B17, B21 (owner decisions recorded r16; still blocking: `try_admit_eval_settle`
  implemented and reviewed, the wire/error-owner integration, real-Windows AC-11 (v)–(viii)
  receipts, the owner's confirmation of the (iv)/(v) order — T3 is DO NOT MERGE until all four), the control kinds and the eval record kind
  (wire gate), a #540/#539 transport integration review, an exact-head security review and
  native AC-11 (i), (ii) and (v)–(viii) negative-control receipts (r14, Q25, r16).
### T-4: navigation signals and `will-navigate`

- **Blocked by:** T-2, B-4, B-12, B-18, Q-10, B-11

- [ ] **T4 — navigation signals and `will-navigate`** (same, with #539): §4.6 mapping,
  error-code table, rule 2's allow forms beyond B19's cancel, rule 4's pre-check and entry
  exemption for the application's Host attempts with the Host side of `HostLoad`, the per-view
  policy rule 2 reads (AC-8 (o)), and the notification (AC-7–AC-9, and AC-8 (l)/(m)/(n) re-run through `HostLoad`; rule 1, its deadline and B19's cancel
  landed in T2). Blocks on T2, B4, B12, B18, P3 and the navigation-signal and `HostLoad` control
  kinds with the §4.11 signal FIFO (wire gate, B11);
  AC-8 (g)/(h) and the Bun facade half of AC-7–AC-9 read blocked until B13, and AC-7–AC-9's Electron
  differential reads blocked until #537's recorded cells exist (#494/#495); T7 re-runs both. T4 lands
  the policy value and its fail-closed default; the window key that selects it in any view
  is the open key/creation contract of B22 (b), which its owners record before W1's T2a
  ([#1307 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287) decision 1), and W1's T2 blocks on this task (W1 `6ab2dc9d` §6), so T4's
  cells pass the policy and the entry at create in the harness (§3 r18r), and until B22 (a) and (b)
  and #541's key land a production view has no bound policy and a production compat view no
  entry.
### T-5: app headers, baseline CSP, registration ordering

- **Blocked by:** T-4, Q-5, Q-13, B-11, B-13

- [ ] **T5 — app headers, baseline CSP, registration ordering** (same, with #539):
  round trip, facade matcher, FIFO ordering (AC-15, AC-16, and AC-24's listener cells). Blocks on T4
  (`HostLoad`, the ordered `loadURL` record), P4, P5, B11 and B13 (a listener exists only in a compat boot; schema-1 refuses the registration
  typed, §4.5).
### T-6: `keld migrate` allowlist derivation

- **Blocked by:** B-4, B-12, B-22

- [ ] **T6 — `keld migrate` allowlist derivation** (`keld-cli`/KEL-17 owner): §4.6 rule 5,
  fixtures (veto-all, literal-conditional, unprovable), corpus run. Blocks on KEL-17 admitting
  the slice (W1 Q9), B4 (the policy owner accepts the writer), B12 (the `file:` allow forms
  it writes) and B22 (c) (a GH-497 output row for `windows.<w>.web.navigation.allow`, r18).
### T-7: Windows qualification receipt

- **Blocked by:** T-2, T-3, T-4, T-5, T-6, B-9, B-13, B-22, B-7

- [ ] **T7 — Windows qualification receipt** (@amishabenramani): full RED matrix on a real
  device incl. elevated ETW, directory-symlink and intermediate-junction cells, AC-23 cells,
  pinned-app migration/evaluation demand slices, AC-21. Blocks on T2–T6, B9 (every cited run
  published), B13 and B22 (a), (b) for the [TARGET] cells and the pinned-app slices (a compat
  boot), W1 (#1307,
  B7) for the epoch, IPC and preload observables (AC-20's preload re-run), and #537's recorded
  cells for the Electron differential; cells still blocked on B19/Q27 read blocked, never pass.
  Full application acceptance stays W0.
