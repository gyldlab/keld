# GH-1185: Original verification matrix (1/1)

Part of: [index](index.md)
Owns: Original lines 2304–2330; Original verification matrix

## 7. Test plan & evidence: Original verification matrix (1/1)

### 7. Test plan

Original table columns: Test · AC · Shape and anti-flake
- **Test:** `guard_file_url_root_relative` (pure; R7/R8 goldens Windows-only)
- **AC:** AC-5
- **Shape and anti-flake:** Table rows + probe corpus; mutants: drop `:`, drop `~`, decode twice (non-discriminating, recorded), case-sensitive R7, ordinal drive letter, `Exact` for every root prefix. Adversarial fixtures permanent.

- **Test:** `guard_navigation_allow_forms` (pure, r13)
- **AC:** AC-8 (c), (d), (j′)
- **Shape and anti-flake:** The `keld-guard` navigation entrypoint over the allow forms (`none`, literal with its query constraint, `in-root:**`) and `components_equal`; single faults: every in-root target on-allowlist, query cut, query folded through the component equality, byte-exact components in one consumer → RED. Independent of B19's
  device-level cancel.

- **Test:** `wv_served_document_association` (pure state machine, r14b, r15)
- **AC:** AC-6 (b′), (c′), (d), (d′)
- **Shape and anti-flake:** Feeds `NavigationStarting(n)`, a same-URI frame DOCUMENT `200` without the nonce, then a top-level `404` or no top-level request, and asserts `PendingTopLevel(n).served == None` before any `ContentLoading`; a separately labelled arm injects `ContentLoading(n, IsErrorPage = FALSE)` and asserts `n` is not Host-served.
  Mutants: credit the first parsed-equal DOCUMENT WRR (d′) → RED in both; drop the parsed-URI conjunct, with an injected nonce-bearing DOCUMENT WRR for other components → `served` bound → RED; drop `served.status == 200`, with a nonce-bearing `404` then the injected non-error `ContentLoading(n)` (b′) → Host-served → RED; the DOCUMENT-only double
  fault (c′), labelled and not counted.

- **Test:** `update_open_regular_beneath` (Windows, native)
- **AC:** AC-4
- **Shape and anti-flake:** Fixture with leaf junction, **intermediate junction**, file symlink, directory symlink (precondition printed, never silently green), hardlink (`nlink` read-back), ADS, trailing dot; `Share::Pinned` and `Share::Served`; mutants: Win32 `CreateFileW` path open; one multi-component `open_with` (needs Developer Mode or a
  cloud placeholder, else **rule not exercised**).

- **Test:** `core_app_resource_source_api` (Windows, native)
- **AC:** AC-29
- **Shape and anti-flake:** Cells (i)–(iii) through the published `AppResourceSource` trait; the error code of every refused mutation is counted (32 vs 5); mutants (1)–(4).

- **Test:** `wv2_case_identity` (device; elevated fixture, T2)
- **AC:** AC-30
- **Shape and anti-flake:** Cells (i)–(vii) with the two independent locks; lock 2's cell builds the root in the harness beneath admission, printed; mutants (1)–(6) each in its own process; `FILE_CS_FLAG_CASE_SENSITIVE_DIR` read on every fixture directory before and after, so a fixture whose flag did not take reads rule not exercised.

- **Test:** `wv2_host_served_budget` (device, T2)
- **AC:** AC-31
- **Shape and anti-flake:** Barriers on worker completion and STA delivery, per-WRR response ledger, reservation readback plus an independent buffer accountant; `hso`, `hsa`, and the 256-hold fallback; mutants (1)–(9); peak readbacks for the E8 and E13 workloads; Q29's private-bytes cell.

- **Test:** `wv2_host_attempt_attribution` (device, T2)
- **AC:** AC-8 (l), (m), (n)
- **Shape and anti-flake:** Runs at T2's exact head through T2's entry point, scored at the STA navigation audit, with the positive commit in the same run; mutants (l′), (l″), (m′), (n′), (n″); kill bound 2 × `HOST_ATTEMPT_START_BOUND`. T4's `wv2_navigation_signals` re-runs it through `HostLoad`.

- **Test:** `update_pinned_leaf_migrated`
- **AC:** AC-4
- **Shape and anti-flake:** Existing locate/helper tests pass unchanged through the generalised opener; source test that `open_relative_file_windows` and page-controlled `OpenOptions::open` are absent.

- **Test:** `wv2_file_origin_matrix` (device, ignored-by-default, STA harness as `media_acceptance`)
- **AC:** AC-1–AC-3, AC-6, AC-17–AC-19, AC-22–AC-28
- **Shape and anti-flake:** `file:*` baseline + N2; AC-6 (d)'s same-exact-URI frame race with its declared Host-queue hook (frame `200` first, top-level WRR refused or withheld), scored first by the `PendingTopLevel(n).served` audit before any `ContentLoading`, with the epoch oracle counted only on a real non-error commit; plain-outside and `https`
  cells; per-rule at-risk counters split Host-served vs pass-through per context; E9's identity oracle per kind and E11's exclusive-hold same-object oracle; the pass-through parser corpus as `<script>`, stylesheet, `<img>` and `@font-face`; naive mutants 1a–1c, unverified pass-through, drop-R10; `ResourceContext`/`Origin` census incl.
  `<object>`/`<embed>` and every CORS-mode kind; whole-root swap with and without `DELETE` on a handle-free fixture root; injected race with and without the hold and the verify → hold gap cell; hold release on cancel/failure/navigation; `subst` rebind with the test seam; CSP cells incl. cross-directory `'self'` and a hash; worker cells with the
  switch on (NC) and off; `WEBVIEW2_*` launcher removal and refusal on/off, the lowercase, mixed-case and uppercase spellings with the guard-off loader cell and mutants (3a)–(3c) (AC-28 iv′), the policy cells (B16), the retirement-release, multidoc and 256-bound cells; ETW when elevated.

- **Test:** `wv2_navigation_signals` (device)
- **AC:** AC-7–AC-9
- **Shape and anti-flake:** Loads (i)–(v); AC-8 (l) in both modes with the missing-trigger variants, (m) the header reload cell (r13) and (o) the per-view policy cell, with the #1192 generation readback for (b) and (e); page oracle; #537's recorded Electron cells for the same fixture (AC-7; blocked until they exist); mutants per row.

- **Test:** `wv2_settled_eval` (device)
- **AC:** AC-10–AC-13
- **Shape and anti-flake:** Promise/statement/reject/throw/getter/Proxy cells; gap dispatch; AC-12 (d) phase orders and the (e) same-URL cross-clock Host-queue fixture (r13); replayed G1 scored at the STA's settle-post audit (r14c); AC-10 (i) with its producer-removal NC; AC-11 (v)–(viii), blocked on B21: barriers before and after
  `try_admit_eval_settle` in both orders for the G-change and the role retirement, the injected `Full` and `Disconnected`, success and script-error suppression, forged/duplicate/wrong-role terminals, full DATA with reserved CONTROL, zero-byte/partial/after-write loss, the original caller observing a completed write after G₂, and mutants (5)–(18),
  (20), (21); AC-11 (ix) and mutant (19) as a state-machine fixture; role recovery via the existing `no_flag/windows/recovery.rs` harness; injected CDP failure and the AC-13 probe injections.

- **Test:** `facade_eval_wakeup` (TypeScript unit, `@keld/electron`, with #539)
- **AC:** AC-12 (f)
- **Shape and anti-flake:** Injects `NoDocumentContext(G, s)` replies and `context-bound`/`context-refused` events in both orders against a stub transport; mutants NC8a (`G` compared instead of `s`) and NC8b (events after the reply only) → RED.

- **Test:** `wv2_headers_received` (device)
- **AC:** AC-15, AC-16, AC-24 (listener cells)
- **Shape and anti-flake:** Listener before/after `loadURL` (ordering), absent, retired, a predecessor reply released after the `RoleGeneration` move (d″); `fetch`/XHR issued during recovery (d, d′); AC-24's dev/release listener cells; `fetch`/XHR- and module-matching listener (one round trip each) and classic script/stylesheet/image-matching
  listener (zero); SVG/XHTML `Content-Type` override; forbidden-remote-script counter.

- **Test:** `migrate_navigation_allowlist`
- **AC:** §4.6 rule 5
- **Shape and anti-flake:** Fixtures: veto-all, literal-conditional, unprovable; golden manifests; mutant lifts a page-input condition.

- **Test:** `codec_eval_domain` (owner's)
- **AC:** AC-14
- **Shape and anti-flake:** Lands with T3 (B3 closed).

- **Test:** P1 harness (`keld-benches`)
- **AC:** AC-20
- **Shape and anti-flake:** §9.

- **Test:** Receipt validator (`tools/`, lands in T2)
- **AC:** AC-20–AC-23
- **Shape and anti-flake:** Fields, at-risk per rule, "rule not exercised", UNKNOWN cells.


Anti-flake: device tests behind the Windows feature flag; callbacks pumped by
`wait_with_pump`, no sleeps; each mutant in its own process; per-run temporary root with
its own DACL; precondition status printed for symlink/8.3/ETW cells.
