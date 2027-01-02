# GH-1184 blockers B-9 through B-11

Part of: [index](index.md)
Owns: Section 10 open blockers B-9 through B-11

## 10. Open questions, blockers & unknowns: Blockers B-9 to B-11

### B-9: Stale same-root `bind` (r12, 0monish 4428451720) — OPEN; branch (ii) selected for the design by the r16 review (decision 4), not proved; blocks T-2, and T-0 only on the #540 owner's record of that branch (§6).
- **Status:** open
- **Owner:** #540 wire owner; W1 implementer runs the Windows cells
- **Impact:** T-2 can leave a healthy document silently not ready after a stale bind or exhausted re-answer budget.
- **Check:** T-0 requires the #540 owner's record of the selected branch on #540 or #1307.
  At T-2, branch (ii) requires wire-owner approval and AC-29 (i), (j) and (k) GREEN on real Windows.
  If the owner chooses branch (i), its ordering guarantee or discriminating native evidence and regression requirements below apply.

*What:* #540's
  `bind` is tokenless (`{ v: 2; kind: "bind" }`, #1122 `docs/specs/gh540-compat-ipc.md:342@d9211a96516e90a3f48effff8184d31238d3d040`), and the
  `WebMessageReceived` event args expose only `Source` and the message: Microsoft Learn lists
  `get_Source` ("The URI of the document that sent this web message."), `get_WebMessageAsJson`
  and `TryGetWebMessageAsString`, and the pinned `webview2-com-sys` 0.38.2 vtable has exactly
  those fields at lines 37299–37313. `ICoreWebView2WebMessageReceivedEventArgs2` adds only
  `AdditionalObjects` at lines 37420–37426 of the same [webview2-com-sys 0.38.2 generated bindings](https://docs.rs/crate/webview2-com-sys/0.38.2/source/src/bindings.rs). So a late `bind` from an old document A under the same
  root, or at the same URL, passes §4.4's Source check as the new document B's own would and
  takes B's one-use latch. No field identifies the document instance; W1 adds no field and no
  second decoder. Source impact: availability, not security. A's `bind` is answered with B's own
  `bound`, and rule 1's final-post target revalidation keeps it from reaching any other
  document; nothing is minted, replenished or re-roled and no authority moves. But if that post
  precedes B's listener and is lost (whether a post made before the listener exists is
  delivered is UNKNOWN, AC-29 (b)), B's own `bind` is refused as a duplicate and B's bridge stays
  not ready: every call refused, fail closed. Because §4.4's startup deadline ends at the
  successful `bound` post, this is not a typed startup failure: the window stays open with a
  dead bridge. Whether WebView2 delivers an old document's message after the next
  `ContentLoading` at all is UNKNOWN (E5's at-risk set was empty, B-7). *What can proceed:* T-0's
  text, T-1 and every T-2 cell except AC-29 (i)–(k). *Resolution — T-2 stays blocked until one holds:*
  (i) device evidence shows WebView2 never delivers an old document's WebMessage after the next
  `ContentLoading`: a documented WebView2 guarantee, or AC-29 (i)'s native cell under B-7 arm F's
  forcing — and under B-7's rule a zero count with an empty at-risk set reads "rule not
  exercised", so a zero count alone does not meet (i). The race is then unreachable, AC-29 (i)'s
  native cell stays as the regression cell (any late A `bind` reopens B-9), and its hook cell is
  recorded as a demonstration of the known fault, not a pass. Or (ii) the #540 wire owner
  approves a bounded idempotent re-answer. **Selected (r17):** [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 4, selects (ii) for the design and does not
  claim it proved: "Allow at most **two identical `bound` posts per qualified document in total** (initial post plus
  one re-answer) until its first authenticated `send`/`invoke`. Keep the same nonce/limits and original role. Never
  remint, replenish credit, replay data, or change the native generation. Additional binds do not post. A missing
  legitimate receiver must reach a **typed startup failure**, not silent success." W1 applies it with one correction
  the word "identical" does not cover: `ready` is the readiness rule 1 computes at each post, and a post carrying
  `ready: true` counts as the role's announcement (rule 1). A byte-identical second post can strand B: if post 1
  answered A's late `bind` with `ready: false` while B had no listener, and the role became ready before B's listener
  existed, rule 1's one `route-state: ready` was lost too, and a copy of post 1 leaves B not ready with no failure
  (AC-29 (k); INFERRED from §4.3's `bound` handling and rule 1). The #540 owner confirms or corrects that reading. So:
  the first verified `bind` of the current qualified document gets post 1; a further verified `bind` before the
  document's first authenticated `send` or `invoke` gets post 2 if only one was made; a verified `bind` after two posts
  and before that message posts nothing and fails the window with the typed startup failure exactly once; a `bind`
  after that message posts nothing and fails nothing. Every post passes rule 1's final check and is a CONTROL record
  within #540's per-role CONTROL share (#1122 `docs/specs/gh540-compat-ipc.md:492@d9211a96516e90a3f48effff8184d31238d3d040`); the bridge keeps the first `bound` it
  receives and ignores the rest (§4.3); the startup deadline still ends at the first successful post (§4.4). *The
  typed startup failure:* `keld-wv`'s STA raises it on the startup deadline's existing error path (§4.4 **Startup
  deadline**), which already says the error-registry owner allocates its code; no registered code exists, so it is an
  allocation item for that owner beside §10 Q-16's codec codes, and W1 invents none. *Residuals for the #540 owner:*
  one late A `bind` ends B's startup deadline with post 1, so a B whose bridge never installs its listener (AC-29 (c)'s
  fault) is not failed typed, and detecting it needs a wire acknowledgement #540 does not have; and a raw A page that
  delivers two late `bind`s after B's `ContentLoading` fails a healthy B (fail closed, AC-29 (j)). *Proof still owed:*
  AC-29 (i), (j) and (k) on real Windows, with A's delayed `bind`, B's legitimate `bind` and the exhaustion and
  starvation mutants. If two posts in total do not keep B live there, the design stays blocked for correction; the
  bound is never raised silently. Consequences: (ii) keeps Q-1(b) step 4 (duplicates "cannot mint a fresh epoch,
  replenish capacity, change the original role, or receive a different document's `bound`"), splits AC-29 (f), and
  costs at most one extra CONTROL post per document. (i) keeps the one-use latch but needs evidence that may not exist;
  it stays open if the #540 owner prefers it. Source owner: the #540 wire owner (GH540 owns the final sequence matrix and B-9, the review's handoff 2) records it; the W1
  implementer runs the cells. Source check: that record on #540 or #1307, then AC-29 (i), (j) and (k) GREEN on real Windows.

### B-10: GH-497's closed output map (r15, 0monish 4431715705; [owner disposition #497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045), r16) — OPEN; BLOCKS T-5, and T-0 only on the open parts below (§6). r17: the r16 review's decision 6 keeps T-5 BLOCKED and narrows the amendment: nothing is declared writable
until its grammar, owner, reader and consumer test are approved.

- **Status:** open
- **Owner:** GH-497 owner, with #541 for key grammar
- **Impact:** T-5 cannot produce route-D keys and T-6 remains blocked by the output-map and channel decisions.
- **Check:** At T-0 the GH-497 owner records the open decisions, including §4.8's rows and the `__dirname` reading, on #497.
  T-2 supplies the runtime evidence for Bun's `__dirname` spelling against the admitted root and staged layout.
  Record the rows and AC-43–AC-45 on #497. AC-43, AC-44 and the golden half of AC-45 belong to T-5.
  The device half of AC-45 and the AC-46 delivery receipt belong to T-6. After the AC-46 receipt, AC-13 and AC-39 must be GREEN.

**Open staging question for GH-497 and GH-1184.** The pre-split §6 blocks T-5 on B-10's decisions and tests.
Its §10 places the final check after a T-6 receipt, and T-6 requires T-5.
The owners must identify which results release the blocked T-5 work. The full B-10 check still applies.

*Disposition:* "T5 BLOCKED for the reported first-proof output case". The reply is a new integration-gap
  handoff and does not withdraw GH-497 or reopen the fixed M07 and M08 threads. #1172 stays DRAFT / DO NOT
  MERGE, and prior source-contract approvals and docs-only CI establish no runtime product PASS. Q-14, B-9,
  Q-15 and Q-16 stay open: the reply says it does not decide them.
  *B-10.1 keys, settled:* `windows.<w>.preload` and `web` each need an explicit decision row with meaning,
  source file, approved grammar and live reader or none, owner, test ID, and WRITTEN, NOT WRITTEN or
  BLOCKED; a required artifact path does not automatically become a writable key; no key is invented to
  make a fixture work. W1's rows, for those two and every other key W1 has writing, are §4.8 **Output
  decisions**. *Applied:* the report's site list was never read from the manifest, so it reads NOT WRITTEN;
  r17 moves the preload path into the proposed `sites[]` row, BLOCKED with it (§4.8). *Found by r16's sweep:* W3 r17 cited "W1's window mapping" for the entry, and that mapping writes
  no such key, so the entry has a BLOCKED row of its own. It was not in W1's ask on #497.
  W3 r18 retracts that attribution in [#1311 comment 6546560920](https://github.com/gyldlab/keld/pull/1311#issuecomment-6546560920).
  The later draft leaves #1311 B-22 (a) open; #1192 is proposed for derivation, not decided
  (`docs/specs/gh1185-windows-file-origin.md:1473-1481@0734b0c3b8ecb26690b2e26fbb96f3b6edc2e05b`). *Open:* the
  GH-497 owner records the rows; #1192 names the entry's source; GH-484/GH-467 confirm preload semantics and
  GH-473/GH-499 and the boot/resource owner confirm the web-resource and entry-layout requirements; a
  field that truly belongs in migrated output needs "a narrow owner-reviewed amendment".
  *B-10.2 execution, settled:* W1's recommended (a)(ii), "`--write` runs the function", is refused. No
  TypeScript window-key function runs and no resolver spawns in default analysis; only statically
  provable literal identity is extracted; anything else is UNRESOLVED / NOT WRITTEN with file, line and
  owner; `--write` is not permission to run config code. The reply's phrasing imagines a project function,
  and W1's function was Keld's own module; W1 does not use that difference, because the control requires a
  literal static key to be identified in default analysis. *Applied:* §4.8 (r17: the creation-site
  proposal, whose coordinates are always static). *r17, [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 6:* a literal joined to the module's
  own `__dirname` "may be treated as *statically provable only when* the analyzer proves that exact supported syntax
  without executing code and the staged path agrees with the same runtime root"; otherwise UNRESOLVED / NOT WRITTEN.
  r16's "**Recommended: yes**" without that agreement is withdrawn. GH-497 defines no syntax set: its only scanner is
  the exported-root config scanner (`:91`) and its analyzer is a non-goal there (`:11`). So W1 proposes one, for the
  GH-497 owner and X02-T8: S1, a template literal whose one substitution is an unshadowed `__dirname`, followed
  by a literal `/<lit>` tail with no escape; S2, `path.join(__dirname, '<lit>', …)` with `path` bound by an unshadowed
  `require('path')`, `require('node:path')` or import. Excluded: `path.resolve`, `require.resolve`, `__filename`,
  `app.getAppPath()`, `process.cwd()` and a bundled main. The pinned draw.io uses S1 (`electron.js` L722, L1087,
  L1404, L3083 at blob `b57b5e20`). L722's S1 reaches its site, L748, only through `Object.assign` and a variable, which W1's proposed
  tie does not cover (§4.8 item 7), so L748, the main window, stays UNRESOLVED unless this owner admits a wider form;
  that is W1's reading for this owner, not a decision (r17r). The second condition needs run-time evidence, so it is a T-2 receipt item:
  Bun's `__dirname` spelling against the admitted root (§4.8 **Path rule**) and the staged layout. Today
  `stage_dev_boot` stages only the configured entry, optional renderer and transport (#1172
  `docs/specs/gh497-first-proof-migration-output.md:85@2044f22e768cbe689d64a50020ac88a1ed3f2424`), so the pinned draw.io's `electron-preload.js` is absent from
  the stage and its window would be refused at AC-14 until GH-497 M17's delivery owners stage it (AC-46). *Re-map
  rule (r17, for this owner to record):* after a source edit `keld migrate` never guesses which old site a new
  position is; a changed site set gets `channels: []` until it is reviewed (§4.8 **Window identity**).
  *B-10.3 computed channels, settled:* each computed channel is UNENUMERABLE, recorded with caller and
  registration locations; only an independently reviewed exact literal, with a matching implemented
  dispatch method and an authenticated Host window/document principal, can grant; a source string, run-time
  expression, synthetic demand trace or `el:*` cannot. *Applied:* §4.8 **Grants**, AC-13, AC-45, and
  `reachableSinks` loses its wildcard. *Effect on T-6:* draw.io's generated `channels` is `["el:rendererReq"]`
  and the other 23 literal channels are refused unless reviewed (§4.8, §6 T-6); `el:rendererReq` authorizes none of
  them (r17, decision 6), and T-6 measures the required workflows. *Open:* no approved input carries such a review,
  and under rule 3 none could today (§10 B-11). GH-541/GH-552 own that; W1 invents none.
  *Not settled by the reply:* the (a) or (b) form as a whole, since it asks for a narrow amendment where a
  field belongs and otherwise a precise NOT WRITTEN or BLOCKED reason, and does not mention (b); and whether
  GH-497's map binds a Windows migration (`:9`, `:93` say Windows facade acceptance is unknown). The reply
  blocks T-5 on that map without stating why, so W1 keeps the fail-closed reading.
  *Where the reply and its sources differ:* (1) its "design and static-scanner rule" link, L47-L49, does not
  hold the rule: L46 says the analyzer is "untrusted static input", and the no-execution text is `:81`
  and `:91`; its other link, L88-L98, covers `:91` only. The rule stands. (2) Its GH-499 A04 link is issue #499, whose
  body has no A04; A04 is PR #1170 `docs/specs/gh499-drawio-hand-authored-migration.md:36@5e6a8269056668b8408bad83ce925ccae217cb71`,
  which names `ipcMain.on/once/handle` where M07 is method-compatible, and W1 follows M07. (3) Its `web`
  reads as web resources and its owners fit that (GH-473 also names `web.csp` its one CSP source), while
  W1's `windows.<w>.web` holds `csp` and `navigation`, and the reply names neither #541 nor W3 for
  `navigation`. The table gives web assets and each `web` key their own row.
  *Evidence controls:* control 1 is AC-43, control 2 AC-44, control 3 AC-45, and control 4 AC-46, a separate
  M17/Host/OS test and not a static pass.
  Source impact: T-5 cannot generate route-D keys, `keld migrate` produces no route-D grant and the Host's
  `channels: []` rule holds, so the gap fails closed; T-6 needs T-5. *What can proceed:* T-0's text, T-1, and
  T-2–T-4 on hand-written fixture manifests (§6 T-3), subject to Q-17 and Q-18. Source owner: the GH-497 owner
  (0monish) for the table and M01/M07 consistency, with #541 for key grammar (§10 Q-2); GH-541/GH-542/GH-552
  retain security admission. *First action:* that owner records §4.8's rows and the `__dirname` reading on
  #497. Source check: the rows and AC-43–AC-45 recorded on #497, AC-46's receipt at T-6, then AC-13 and AC-39 GREEN.

### B-11: Reviewed channels have no carrier (r17 sweep, found against rule 3) — OPEN; blocks T-6, and T-0 only on recording its owners' answer.
- **Status:** open
- **Owner:** #541 schema owner, #552 evaluator owner and GH-497 owner
- **Impact:** The current rule-3 contract has no carrier for reviewed computed channels, so draw.io cannot qualify.
- **Check:** At T-0 the owners record their answer on #1307. Update §4.8 rule 3 and the decision table to match it. At T-6 name the required workflows against that answer.

*What:* §4.8 **Computed channels** and B-10.3 let "only an independently reviewed exact
  literal" grant a computed channel, and T-6 refuses draw.io's other 23 channels "unless an independently reviewed exact
  literal admits it". Rule 3 makes that impossible: the Host checks `channels(w)` ⊆ `verdict.reachableSinks`, and "a
  grant outside that set rejects the window's grants"; `reachableSinks` holds literal sinks only; an attestation never
  widens grants; and the release build recomputes the verdict (§4.8 rule 3). A hand-added `el:isModified-result` takes
  every grant off the window. Source impact: the pinned draw.io cannot qualify with `el:rendererReq` alone. Its `close` handler
  sends `isModified` and calls `preventDefault` (`electron.js` L959-963 at blob `b57b5e20`), and only the
  `isModified-result` handler (L851) goes on to close; a dirty close needs `saveAndClose-result` (L913) and
  `draftRemoved` (L927). GH-499 A06 names the minimum first-proof set `el:rendererReq`, `el:app-load-finished` and
  `el:isModified-result` (#1170 `docs/specs/gh499-drawio-hand-authored-migration.md:38@5e6a8269056668b8408bad83ce925ccae217cb71`), and two of those
  need a reviewed literal. *W1's proposal, which approves nothing:* a hand-authored `windows.<w>.reviewedChannels` list in
  `keld.permissions.jsonc`, each item `{ channel, method, registration: "path:line", caller: "path:line",
  preloadDigest, mainDigest, review: "<receipt URL>" }`, and rule 3 amended to `channels(w)` ⊆
  `verdict.reachableSinks` ∪ {each valid reviewed channel}, an item being valid only while both digests equal the
  current ones. It lives in the permissions file because #541 binds grants "from trusted configuration" (#541
  `docs/specs/gh541-channel-grants-navigation.md:122@d7d6c62ff987b7342198790d7f595aa77fe6855a`). `keld migrate` never writes it (M07, #1172
  `docs/specs/gh497-first-proof-migration-output.md:31@2044f22e768cbe689d64a50020ac88a1ed3f2424`) and only reports stale items. The amendment keeps rule 3's
  "an attestation **never widens grants**": an attestation still adds no channel, and the only addition is an item
  that names its own channel, method, registration and caller and lapses with either digest; the release
  recompute (AC-19 (vii)'s owner) checks that each item's registration is an active literal of a kind its method
  reaches (M07's pairing). Open for those owners (r17r): whether `keld migrate` copies a valid item into
  `channels` or the Host adds the valid items at load; under either, `windows.<w>.channels` itself is never
  hand-edited (§4.8 rule 3's `KELD-GUARD003` bullet). Its evidence chain reuses GH-499
  A04/A06's (an active registration, a demand trace and a Host-observed binding) and its census exclusions (`:96-100`),
  but GH-499's artifact is macOS-only (A02, `:34`), so it is not reusable as it stands. *Also for T-6:* GH-497 leaves
  filesystem scopes to separately owned manual work (`:75`), dialog grants are #478's (M08), and draw.io's
  `validateSender` (L694-700) needs a correct `senderFrame.url`, W3's concern. Source owner: #541 (schema), #552 (evaluator),
  GH-497 (its row: NOT WRITTEN, hand-authored). *First action:* those owners answer on #1307. Source check: the recorded
  answer, §4.8 rule 3 and the decision table updated to it, and T-6 naming its required workflows against it.
