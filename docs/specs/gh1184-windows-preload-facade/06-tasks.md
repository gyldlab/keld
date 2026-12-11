# GH-1184 implementation tasks

Part of: [index](index.md)
Owns: Section 6 tasks T-0 through T-6

## 6. Tasks

The [pre-split §6 checklist](https://github.com/gyldlab/keld/blob/32a2a0e7d05829c3232df3dd80f306bb82a38166/docs/specs/gh1184-windows-preload-facade.md#L2307-L2400)
records these historical task labels and owners at lines 2309, 2320, 2324, 2348, 2359, 2368 and 2379.

```text
- [ ] **T0 — this spec + architecture deviations** (owner: @amishabenramani)
- [ ] **T1 — conformance entries first** (owner: `keld-compat` owner, #464/#567)
- [ ] **T2 — loading path, policy selection, eligibility and epoch in `keld-wv`** (owner:
  Windows W1 implementer)
- [ ] **T3 — grant and forward** (owner: `keld-core`/#1191 T4 implementer)
- [ ] **T4 — Host `event` delivery and the `@keld/electron` facade on the Windows transport**
  (owners: W1 implementer, then #1154 implementer)
- [ ] **T5 — `keld migrate` mapping, classifier, grants, digest, attestation** (owner:
  `keld-cli`/KEL-17 owner; Host-side refusal in T3's forwarder owner)
- [ ] **T6 — Windows qualification receipt** (owner: @amishabenramani)
```

### T-0: this spec + architecture deviations

- **Blocked by:** B-1, B-2, B-3, B-4, B-5, B-6, B-7, B-8, B-9, B-10, B-11, Q-2, Q-14, Q-17, Q-18

For these IDs, T-0 requires only the following pre-implementation decisions and evidence: KEL-142 owner sign-off of the
  §5.1 Windows amendment (B-1); the #1184 owner's tracker amendment (B-2); the #1192 owner's answers
  (B-3); an assigned owner and named design for the trust root (B-4); approval of each consumed contract as specified in B-5;
  the recorded loading-path decision and allow forms (B-6: W3 #1185, #1192/KEL-102, #541); the
  discriminating admission probe, on E5's probe host (B-7: W1 implementer); the OCR rerun (B-8);
  the #540 wire owner's record of B-9's selected branch (ii); the GH-497 owner's record of what the reply left open in
  B-10 (it settled the execution rule and computed channels, not the form of the amendment, §10 B-10);
  the owner answers to §10 Q-2, Q-14, Q-17 and Q-18 (§10 Q-1 is RESOLVED); and the B-11 owners' recorded answer on #1307.
  **Not T-0 gates:** clearing B-9 (branch (i)'s evidence is a T-2 cell), AC-40–AC-46, W3 #1311 Q-22 and #1311 Q-27
  (B-6's device gates) and implementing the trust root (B-4). T-0 → T-1 → T-2 is the order, so a T-0 edge
  on any of them would point backwards; each stays a pre-merge gate of T-2, listed there.

**Open staging conflict for the GH-1184 and evidence owners.** The pre-split §6 calls AC-40–AC-46 pre-merge gates of T-2.
Q-17 gives the #540 owner the AC-40–AC-42 staging decision. Section 7 assigns AC-43 and AC-44 to T-5,
AC-45 to T-5 and T-6, and AC-46 to T-6. T-6 depends on T-2. The owners must reconcile the merge order.
Both the pre-merge requirement and the later evidence assignments remain open.

### T-1: conformance entries first

- **Blocked by:** T-0

Expected-fail cells and one scoreboard divergence entry per §4.2 accepted divergence (1–11, and 12 once §10 Q-18
  accepts it, and 13), plus the
  `about:srcdoc`/`document.open` limits. Blocks on T-0.

### T-2: loading path, policy selection, eligibility and epoch in `keld-wv`

- **Blocked by:** T-1, B-3, B-4, B-6, B-9, Q-2, Q-14, Q-17, Q-18, #1122 T-2, #1311 T-2, #1311 T-4, #1311 Q-22, #1311 Q-27, #1280 T-1, #1280 T-2, #1280 T-3

The dependency field lists both W3 device conditions under B-6. #1311 Q-22 applies to
Host-driven file navigation; #1311 Q-27 applies to in-root page navigation. That navigation stays cancelled at +0 until the probe passes or the #1185 owner accepts the divergence.

Owner: Windows W1 implementer. Three PRs, each with its own gates, in this order: T2a, the
  `WindowRequest::Create` `site` field, `keld_guard::preload_rel`, the Host's row lookup with its per-file digest and
  immutable binding, and the adoption comparison, with AC-13's `guard_window_site` half and AC-14's identity cells
  (GH-531 F02-T4 wire gate, public API gate). **T2a cannot merge until §10 Q-2's owners record §4.8's identity
  proposal**; until then every route-D site is UNRESOLVED with zero grants (r17, review decision 1); T2b, the final admission
  fence, its lent handle and its pure cells, unless W3 #1311 T-3 landed it first (public API gate); T2c,
  the rest. Replace `NavTarget::Html` for compat windows with the decided
  Host-identifiable URL (§4.6a); AC-1 (`window.keld.invoke` half), AC-2's `bind` half with the bridge's capture block (§4.3), AC-3–AC-6, AC-7 (floor half), AC-10–AC-12, AC-16–AC-18, AC-20, AC-21, AC-24, AC-25 (epoch, `onLoss` and pure cells), AC-26, AC-27's restart cell (its floor-`invoke` half), AC-28, AC-29 (cell (i) blocked on §10 B-9),
  AC-33's floor cells, AC-35, AC-37 (a)–(d), AC-38's
  floor and `invoke` cells; one generation source
  for media and channel principals (KEL-102 owner coordination); the `WindowRequest::Create`
  `site` field with the Host's immutable binding of the row it resolves (GH-531 owner review),
  because that row selects W3 #1311 T-4's per-view navigation policy here (W3 lands the value and its
  fail-closed default, W1 only the selection, AC-10) and T-3's grants next, with fixtures
  sending literal `site` strings until T4b's facade captures the real ones; the final admission fence for the floor
  `invoke`, unless W3 #1311 T-3 landed it first (§4.4); step 3a for `invoke`, the floor's twin of `seen` and its settlement at `route-state` and on a higher-numbered result (§4.3, §4.4); the floor channel check with the view's
  `admitted_channel` (§4.4, AC-35), with the Windows hop added to `BRIDGE_ID_CALLS`; and the Windows post path with §4.4 rules 1–3.
  The Q-5 and Q-11 probes, §4.5's empty-document sequence and Bun's `__dirname` spelling (§4.8) run in its receipt. Blocks on: W3 #1185 +
  #1192/KEL-102 recording the loading-path decision and #541 the `file:` allow forms (B-6);
  the non-entry eligibility decision (B-3); #541 approving `web.navigation` and
  `preload.digest` keys (Q-2); the Windows resource-identity oracle (B-3); the Windows trust
  root (B-4); #540's CompatV2 mode of `decode_wv_link` landed (§10 Q-1 is RESOLVED; T-2 implements its bind→bound order, AC-26, AC-29); #540's reservation ledger (#1122 §6 T3b) and the #1095 settlement with `KELD-WV-012` and `013` (#1122 §6 T-2; neither code exists at `457a9c3b`), which capture and §4.4's terminals need; W3 #1311 T-2 merged (#1311 `17bc89fb` §6: the parser, served-record
  credit, `file:` handler, rule 1's attribution and #1311 B-19's cancel) and W3 #1311 T-4 merged (rule 2's allow forms, rule 4's pre-check and the per-view policy value), W3's execution order being #1311 T-2 → #1311 T-4 → #1311 T-3 with the numbers unchanged (#1311 `17bc89fb` §6), with W3 #1311 Q-22 (a) and (b) passed on the supported runtime (W3 #1311 B-18, #1311 B-19; without them no Windows
  `file:` application ships, §10 B-6); W2
  #1280 T-1 (Ready without a window, behind its debug test admission), #1280 T-2 (the release proof and product admission
  of a schema-2 boot, W3 #1311 B-13; #1280 `421b0125` §6) and #1280 T-3 (managed windows with D8's browser
  `ProcessFailed` latch, `be9e9e56`, unchanged at `421b0125`), which AC-24 cases 14–15 and AC-28 need (§10 Q-13 (a));
  GH-531's review of the `site` field (F02-T4) and §10 Q-2's
  owner records of §4.8's identity proposal; §10 Q-14's, Q-17's and Q-18's answers; under the r16 review's staging recommendation (§10 Q-17) T-2 merges as infrastructure with no enabled route-D grant only after its own AC-33, AC-35, AC-37 and AC-38 controls pass and the owners accept the corrected matrix, and until the #540 owner records that staging, AC-40–AC-42 GREEN on the stacked
  head; §10 B-9 resolved by one of its two branches; #540's role retirement and successor-readiness transition (#1122 §4.9), which AC-27's restart cell needs; and the recorded allocation exception for the per-message parse, or an allocation-free parse (§9).
  Floor-only bridge (`window.keld.invoke`). The Host decodes every CompatV2 form, and until T-3 and
  T-4 land their arms it answers a raw `send` or `consumed` with `refuse(Refusal::NotInThisBuild)`:
  no post, because the `send-result` path is T-3's, and no effect (AC-37 (d)).

### T-3: grant and forward

- **Blocked by:** T-2, #1191 T-1, #1191 T-2, #1191 T-3, #1191 T-4, #1122 T-4, Q-12, Q-14, Q-17, Q-18

All four #1191 tasks (T1–T4) must have merged. The #540 CompatV2 mode of `decode_wv_link` must have landed
(§10 Q-1 is resolved). T-3 also requires #540's `send` slice (#1122 §6 T4, the subscribed `RendererMessage` and the
ReleaseConsumed path a `send-result` follows). The owners must answer Q-12, Q-14, Q-17 and Q-18.
T-3 follows T-2's staging under Q-17, with no route-D grant enabled.

AC-2's `send` half, AC-9, AC-14, AC-19 (i)–(vi), AC-32's Host half ((c), (f1), (f3)), AC-33's `send` cells, AC-37 (c)'s positive pair, (e), (f)
  and (i), AC-38 (m)'s `send` half: the Host-side verdict and
  attestation checks of §4.8 rule 3 land with the first grant (fixture manifests here; `keld
  migrate` output from T-5 on), as do the Host's read of the preload bytes through W3's opener at the `rel` T-2 bound,
  the `send` use of the final admission fence, step 3a for `send`, the `send-result` post and the
  committed `url` and `origin` stamp. Route-D grants stay
  off in release builds until T-5's release-build recompute (AC-19 (vii), AC-32 (a)) lands.

### T-4: Host `event` delivery and the `@keld/electron` facade on the Windows transport

- **Blocked by:** T-2, T-3, Q-16, Q-17, #1122 T-5

(owners: W1 implementer, then #1154 implementer). Two PRs. T4a: `keld-wv`'s `event` post with
  §4.4 rule 1's role check and rule 4's release, and rule 5's disposition check, here because #543
  is the first thing that can drive them (AC-33 (h), AC-36's pure half, AC-37 (h)'s decoder cells, AC-40 (f)). T4b, the facade: the bridge's `send` with `seen`, its channel check and its settlement at `route-state` and on a higher-numbered result (§4.3); wrapper execution gated on a top-level `file:` document (§4.3, option (b′)); `process.contextIsolated === false` (AC-23 (a));
  divergences wired to T-1 entries; the facade's creation-site capture, sending `site` in the
  Create request T-2 landed, with no key rule in TypeScript (§4.8 **Window identity**) and the Bun-upgrade coordinate gate (AC-13); AC-1's exposed keys, AC-2's `consumed` half, AC-7's
  void-API half, AC-8, AC-25's preload-API cells and gate mutants, AC-27 (its cross-window, restart and throwing-listener cells included), AC-30, AC-34, AC-36's device cells, AC-37 (g) and (h)'s device cells, AC-38's remaining cells, which need the bridge's `send`, AC-40's device cells, AC-41 and AC-42. Blocks on AC-40–AC-42 GREEN before T4b or any facade-enabled release (§10 Q-17's
  staging), on T-3, on #540's role retirement and successor-readiness transition (#1122 §4.9) for AC-27's restart cell, on #543's event delivery (#1122 §6 T-5) and #1190's decoder for AC-27, AC-30, AC-34, AC-36 and AC-37 (g), (h), on §10 Q-16's codec codes for rule 5, AC-34, AC-36 and AC-37 (g), on #1190's and #1154's taking the capture block
  (§4.3), on #466's `ipcMain` listener registry (#1122 §5) and, for
  AC-27's `handle` cells, on #547's invoke-handler registry (#466 leaves `handle`/`handleOnce`
  to F04-T14).

### T-5: `keld migrate` mapping, classifier, grants, digest, attestation

- **Blocked by:** T-2, B-10, Q-2, Q-9, Q-15, #497 T-1, #497 T-2

The T-2 reference in this field means only T2a, not completion of T2b or T2c.
B-10 gates the `--write` cells and generated route-D keys; AC-39 (a), its digest vectors and AC-44 are exempt.
The required W1 slice is T2a's shared `keld_guard::preload_rel`. The migration tool calls it in-process without executing application code (§4.8).

Owner: `keld-cli`/KEL-17 owner; Host-side refusal in T-3's forwarder owner. **BLOCKED** by [#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045) until §10 B-10's decisions and tests are recorded. AC-13, AC-15, AC-19 (vii) (the release-build recompute), AC-23 (b), AC-9's report half, AC-31's golden half, AC-32's
golden half, AC-39, AC-43, AC-44, AC-45's golden half;
  fixtures F-A..F-Z; corpus run reporting flags by class (§4.8 decision trigger). Blocks on KEL-17 admitting the first live `migrate` slice
  (Q-9), on #497 T-1 and #497 T-2, the analyzer and the `--write` path with M10's census (#1172 `docs/specs/gh497-first-proof-migration-output.md:103-104@2044f22e768cbe689d64a50020ac88a1ed3f2424`),
  on §10 B-10 (AC-39's `--write` cells and every generated route-D key need it; AC-39 (a), its
  digest vectors and AC-44 do not),
  on §10 Q-2's records of §4.8's identity proposal, on §10 Q-15's input list
  and, for AC-19 (vii), AC-32 (a) and AC-39's recompute cells, on KEL-19's `keld build`, the recompute's call site (a reserved
  verb at `457a9c3b`, `crates/keld-cli/src/verb.rs`; `keld-pack` alone only streams packages). That
  recompute is its own PR at that call site; route-D grants stay off in release builds until it
  lands (T-3).

### T-6: Windows qualification receipt

- **Blocked by:** T-2, T-3, T-4, T-5, B-10, B-11

The B-10 and B-11 references in the field are conditional qualification gates, not prerequisites to
record a non-qualification receipt. B-10 and B-11 gate qualification for a required computed channel. B-10.2 also determines whether draw.io's main window can qualify.
T-6 records a non-qualification when the required form or reviewed literal is missing.

One corpus application whose preload is pass-through or carries an attestation for its preload and main-code digests
  covering every flagged
  site (§4.8 rule 3); full RED matrix including AC-22, the device halves of AC-31, AC-32 and AC-45, and AC-46; AC-17. Because this is Keld's own
  qualification claim, its attestation (for draw.io: the seven sites of §4.8, bound to the
  pinned preload and main-code digests) is authored by
  the W1 implementer and reviewed by the independent permission-model reviewer, who reads
  each flagged site against the pinned main-process handlers; third-party attestations are
  never reviewed by Keld. **Computed channels (§10 B-10.3):** the generated manifest grants draw.io only
  `el:rendererReq`, so each of the other 23 literal channels (§4.8) is refused `KELD-GUARD003` unless an
  independently reviewed exact literal admits it, which needs §10 B-11's carrier first. Trace the required workflows and name which of the
  23 they send (at least GH-499 A06's `el:app-load-finished` and `el:isModified-result`: closing any window needs the
  latter, §10 B-11), and name the filesystem and dialog authority each needs; if one is required and has no reviewed literal, draw.io is **not** qualified with this
  profile, and T-6 reports that instead of widening a grant. The main window's site (L748) has no row under §4.8's
  proposed forms, so T-6 also needs the GH-497 owner's wider form (§10 B-10.2), or reports draw.io not qualified. **Send-capacity qualification gate (§10 Q-1(d)):** trace the real
  pinned draw.io startup and its relevant workflows and count consecutive sends before the
  first `send-result`, across all windows on one Bun role; if a second such send occurs and
  its loss prevents required behaviour, first-proof compatibility is **not** qualified with
  this profile, and #545/#540 must raise a measured, finite, aggregate quota by reviewed
  amendment and retest max/max+1, retirement, DATA/CONTROL isolation and recovery;
  `send_records` is not raised arbitrarily. Blocks on T-2–T-5, that review, an approved real schema for
  AC-46 and, for any required computed channel, §10 B-10.3's reviewed-literal input and §10 B-11's carrier for it.
