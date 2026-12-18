# GH-1184 blockers B-1 through B-8

Part of: [index](index.md)
Owns: Section 8 review prerequisites and section 10 open blockers B-1 through B-8

## 10. Open questions, blockers & unknowns: Blockers B-1 to B-8

**Blockers (must clear before `Status: approved` as far as §6 T-0 lists them; what only a later task can clear stays that task's gate).** r17: the r16 review ([#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287)) is "not a PR approval, authorization to enable grants, or merge permission" and "does not unblock T2, T3, T4 or T5"; every item
below stands as stated.


### Review prerequisites (original section 8)

- **Permission model — mandatory, independent reviewer per `.agents/coordination.md`:**
  eligibility-before-epoch rule, Source rule, navigation matcher reuse, generated grants
  (intersection + digest binding), no second evaluator, no wildcard; the **verdict/attestation
  mechanism** (§4.8 rule 3: developer-declared, manifest-trust, Host-checked ⊆ reachable
  sinks, same-digest requirement for the preload and main-code digests) is reviewed here — third-party attestations are not; the
  T-6 qualification attestation is reviewed here as qualification evidence (§6 T-6); the
  Host→renderer generation check and in-flight hold (§4.4, AC-21, AC-24); the confinement of the
  preload read to W3's opener (§4.8, AC-14); the per-call Source
  rule's use of the shared `file:` URL parser (§4.4 step 3); rule A″ adopted from W3 (§4.6);
  the one component equality; the proposed eligibility of every Host-served in-root document
  and the preload gate (§4.3, §4.5, AC-25); the classifier's any-condition default (§4.8 rule 2,
  AC-31); the final admission ticket and fence, including its Guard ordering and #541's immutable grant selector it relies on (§4.4, AC-33, §10 Q-14);
  the Host's floor-channel and consumer-disposition checks (§4.4 step 3', rule 5, AC-35, AC-36);
  `mainDigest` over every declared preload (§4.8 rule 3, AC-32); the creation-site identity, its per-file digest and the zero-grant
  rule for every unresolved site (§4.8 **Window identity**, AC-13, AC-14), and the literal-only `reachableSinks` check (§4.8, AC-13, AC-45).
- **Public API — mandatory:** `WebEngine`/`WebviewSpec`, with the lent fence handle and the
  admitted channel id, and the path that carries them to W2's `CreateWindow` (§4.10);
  `@keld/electron` facade on Windows;
  `keld migrate` keys and report, with the GH-497 amendment of §10 B-10; KEL-142 §5.1 Windows amendment; `keld-guard` URL helpers
  `url_scheme_is` (R1's code, exported) and `https_tuple_origin`, and `preload_rel` (keld-guard owner; W3 owns
  the parser, the component equality and the navigation entrypoint).
- **Wire protocol — #540 owner:** WebMessage string carriage of the unchanged CompatV2 forms
  (no added kind, `JsonBytes` payloads, one decoder), `bound` answering a verified `bind`, the
  page-readable `document` nonce, epoch-stamped Host→renderer envelopes (§10 Q-1, RESOLVED;
  the decision approves no W1 text), and §10 B-9's two-post `bound` re-answer (selected by the r16 review
  for the design, not proved; open). The renderer use of the #1311 B-21 ticket and fence (§10 Q-14, open) and the
  §4.4 terminal table add no wire form; they map onto #540's existing dispositions and need that
  owner's reading. So does §4.4 rule 5, which adds no form either: it narrows what the Host forwards
  to registered codes with the registry's text, and it refuses a receipt outside that set and
  leaves the record charged, a case #540's list of receipts that release nothing does not name
  (#1122 `docs/specs/gh540-compat-ipc.md:531-532@d9211a96516e90a3f48effff8184d31238d3d040`). So does §4.4's response matrix,
  which adds no form and is W1's proposal until the #540 owner records it; its row s3 is step
  3a's (r17 merged s4), and the r16 review accepts no post for it, still for the #540 owner to record (§10 Q-17, open). So does
  §4.4 rule 1's one `ready` per role, which drops an idempotent notification.
- **Wire protocol — window-payload owner (GH-531, F02-T4; r17):** one `site` string in `WindowRequest::Create`
  (the absolute file path Bun reports, and the line and column of the `new BrowserWindow` expression; the
  Host derives the root-relative path), its name and length bound (only
  `MAX_FRAME_LEN` bounds it at the pin, `crates/keld-ipc/src/lib.rs:113`), its golden vectors
  (`crates/keld-ipc/src/window.rs`, `window-v0.tsv`, `@keld/api` `window-codec.ts`); no `webPreferences` field
  crosses, so criterion 40's review of one is not asked; whether the bound row counts as criterion 46's
  renderer-authority options (§4.8 **Adoption**); and that the field is cross-platform wire though only
  Windows reads it here. Discriminants are append-only and `WindowRequest` derives `Copy` as a whole, so the
  field travels in a new appended variant or a versioned vector set, and a `String` ends that `Copy`, decided
  by that owner (§4.8).
- **unsafe:** new COM calls W1 owns in `keld-wv/webview2` (`add_WebMessageReceived`,
  `PostWebMessageAsString`, `AddScriptToExecuteOnDocumentCreated`, `Stop()`); W1's code inside
  handlers that others register adds no registration (`NavigationStarting` with `SetCancel`,
  `add_ContentLoading` and `add_SourceChanged`: W3, #1311 §8; `add_ProcessFailed`: W2 r16 D8);
  local `// SAFETY:` proofs; issue-scoped update of
  `crates/keld-wv/AGENTS.md`'s Windows FFI list; independent unsafe gate on the final diff.
- **Dependency addition: yes.** `url` as a direct, workspace-pinned dependency of
  `keld-guard` for `https_tuple_origin` (§4.4 URL owner). The historical proposal and its
  evidence used 2.5.8. The current workspace pins and locks 2.5.9 (`Cargo.toml`, `Cargo.lock`).
  Revalidation against the current pin is required; the dependency gate (`.agents/dependencies.md`) and
  the keld-guard owner's acceptance still apply. The creation-site identity adds none: `preload_rel` reuses W3's component
  equality for the root and keeps the rest as bytes (§4.8 **Path rule**). T-5's analyzer may need a JavaScript parser in Rust, which GH-497 does not name: if T1
  needs one, that is a further dependency gate, not decided here.

### B-1: KEL-142 §5.1 amendment (Windows):
- **Status:** open
- **Owner:** KEL-142 owner
- **Impact:** The Windows route-D amendment remains a mandatory approval dependency.
- **Check:** The KEL-142 owner records the Windows amendment sign-off.

the page-world bridge carries the document nonce;
  KEL-142 owner sign-off required. The #540 wire owner's §10 Q-1(c) decision keeps the nonce on
  route D as a page-readable correlation tag; it does not approve this separate security
  amendment, which stays mandatory and blocking.

### B-2: Tracker amendment (#1184 owner) — OPEN until the #1184 body carries the text below.
- **Status:** open
- **Owner:** GH-1184 issue owner
- **Impact:** The tracker body does not yet carry the exact route-D amendment.
- **Check:** The GH-1184 body contains the three exact replacements, the collapsed previous text and the decision link. The amendment takes effect only on exact-content approval.

The amended body replaces exactly three passages with these lines, byte for
  byte, keeps the previous text in a collapsed block, and links the decision comment in
  place of `https://github.com/gyldlab/keld/issues/1184#issuecomment-6512851695`. The amendment takes effect only with this spec's
  exact-content approval; until then the previous text applies. AC-1's external trust root stays required and is
  unowned on Windows (B-4).

Each quoted paragraph below is one replacement. Join its soft-wrapped lines with one ASCII space.
The [pre-split tracker text](https://github.com/gyldlab/keld/blob/32a2a0e7d05829c3232df3dd80f306bb82a38166/docs/specs/gh1184-windows-preload-facade.md#L2579-L2589) preserves each payload on one source line.

  *What to build*, replacing its final sentence:

  > Native evidence showed that no supported WebView2 API separates the page and preload worlds. Under the architecture decision proposed at https://github.com/gyldlab/keld/issues/1184#issuecomment-6512851695 (effective only with #1307's exact-content approval; until then the previous text below applies), route D — the "documented emulation" of architecture 04 §3 item 3 —
  > replaces world separation with Host enforcement, and the facade MUST NOT report isolation it lacks (`process.contextIsolated` is `false`, #1307 AC23).

  *Acceptance criterion 2*, replacing it:

  > **(Proposed amendment for Windows route D; effective only with #1307's exact-content approval, until then the previous text below applies — see https://github.com/gyldlab/keld/issues/1184#issuecomment-6512851695.)** Prove the three route-D rules that replace world separation. **(i) No IPC authority or Host-delivered data exists only in preload code.** `keld migrate`'s
  > conservative classifier flags every preload whose sink calls are not wholly page-controlled (any other statement or call on a path from the exposure to the sink, whether a conditional, early return, throw, try/catch, loop, callback, timer or helper and whatever a condition depends on, and selective exposure, unless constant folding removes it; page-input transforms;
  > channels computed from page input; constant, omitted, truncated or overwritten arguments; writes, deletes or mutating calls on page input, including preload-assigned fields), every inbound listener or `invoke` reply whose payload does not reach a page-facing callback unchanged (including consume-without-forward such as `on('auth', (e, t) => { token = t })`), every
  > `process.argv` read, and indeterminate code. A flagged preload's window receives grants only with a developer attestation bound to the recorded preload digest and to the recorded digest of the main-process code inputs, covering every flagged site and never widening grants; a change to either invalidates it until the developer re-attests; Keld reviews this mechanism, not
  > each attestation, and a wrong attestation silently loses the narrowing. The Host loads grants only when the admitted preload bytes hash to the recorded digest (trust root: #1307 blocker B4), a verdict is recorded, and grants ⊆ `verdict.reachableSinks`. **(ii) The Host authenticates every call:** top-level `WebMessageReceived` only; the current epoch nonce of a document
  > whose identity was decided once at commit; a browser-stamped `Source` whose scheme is that document's (so `about:`, `data:`, `javascript:` and `blob:` are refused) and which, for `https`, has that document's tuple origin and, for `file:`, has an empty host and a percent-decoded, case-folded path inside the verified package root as decided by keld-guard's one `file:` URL
  > parser shared with W3 #1185 (never full-URL equality, never a comparison of opaque origins); and an exact literal `el:` channel grant — except `window.keld.invoke`, which routes only KEL-142's declared Echo channel `1`. The page never receives raw Host objects, and no token other than its own document epoch or an already-revoked one. **(iii) Navigation and eligibility are
  > Host policy:** top-level navigation follows W3 #1185's rule A″, whose verbatim text #1185 owns; in substance: the allowlist governs every page-initiated top-level target, in-root `file:` included, and in-root membership is necessary, not sufficient; the query is part of page-initiated matching; the decision is taken on the original `NavigationStarting`, before any
  > generation change — an off-allowlist target is cancelled at generation +0 and the live document and its IPC survive; `will-navigate` is a notification only, and the Host never replays a page navigation; Host attempts are checked against the same allowlist before their +1, and the window's entry is always admissible for them, whatever its query, once #1185's attribution rule
  > binds the navigation to the attempt. Every `about:`, `data:`, `javascript:` and `blob:` URI in any letter case is off-allowlist (whether `javascript:` raises `NavigationStarting` at all is UNKNOWN, #1307 AC10); `NewWindowRequested` is denied; the runtime's cancellable-`about:` navigation is never disabled; a document receives an epoch only at `ContentLoading` with
  > `IsErrorPage == FALSE`, an allowed `NavigationId` and verified resource identity (#1307 §4.5; never URL text, never a `NavigateToString` load). Top-level `about:srcdoc` (an error page commits despite `Cancel`; FailedClosed with bounded recovery) and `document.open()` (no navigation event; no Host action) are recorded Host-unvetoable limits.

  *Deterministic negative control*, replacing its paragraph:

  > **(Proposed amendment for Windows route D; effective only with #1307's exact-content approval, until then the previous text below applies.)** Run each of the following single-fault mutants in its own process against the same hostile page. Each mutant must produce its forbidden effect, counted independently of the Host's own refusal log, while the unmodified baseline refuses
  > every attempt with zero effects: (a) the classifier treats omitted arguments as pass-through — fixture F-C (`openFile: () => send('open-file')`) passes unflagged, the window is granted `el:open-file` (an `ipcMain.on('open-file')` listener exists), and a direct page post carrying an argument the preload never sends produces a Bun handler entry; (b) the Host ignores the
  > preload digest — grants recorded for another preload apply (a Bun handler entry on a channel the loaded preload cannot reach); (c) the literal-grant check is removed — an ungranted channel reaches a Bun handler; (d) admission uses `Source` + generation without the epoch nonce — a message from previous document A, replayed to the Host after same-origin document A2's
  > `ContentLoading`, reaches a Bun handler; (e) the Host-side generation check on Host→renderer delivery is removed — the next document's raw `chrome.webview` `message` listener receives a reply addressed to the previous document. A stale-document IPC replay (previous document → Host, after the next document's `ContentLoading`) must also be refused with no native side effect.
  > The bridge's own epoch check is a correctness guard, not a security control, and is not one of these mutants.

### B-3: Windows application-document oracle:
- **Status:** open
- **Owner:** #1192 owner, with the W1 implementer for the T-2 alternative
- **Impact:** T-2 lacks an approved Windows application-document eligibility oracle.
- **Check:** The #1192 owner records the Windows oracle or accepts T-2, including the non-entry decision.

#1192 §4.4 eligibility (verified resource
  identity, not URL text) has no Windows implementation; E5 qualified by URL. The #1192
  owner must name the Windows oracle or accept this spec's T-2 as it. With W3 #1311 B-7 (v) and #1311 B-12,
  the #1192 owner also decides eligibility for **non-entry** in-root documents that rule A″
  allows. Proposed (§4.5): every Host-served in-root regular top-level document is eligible,
  as in Electron. Fallback if rejected: declared entries only, compared with the one
  component equality; W3's rule 5 emits the declared entries, never `in-root:**`; and a page
  navigation to an ineligible in-root document triggers no `onLoss`.

### B-4: Windows preload trust root — unowned gap:
- **Status:** open
- **Owner:** #1182/#484 maintainer assigning the trust-root owner
- **Impact:** AC-14 has no trust anchor for the admitted preload digest.
- **Check:** For T-0, record an accountable owner and named Windows trust-root design on #1182/#484. T-2 requires the implemented trust root.

#1155 AC-7/AC-8 are macOS-only. Without
  it AC-14's digest has no trust anchor. Owner to be assigned on #1182/#484.

### B-5: Approval of the reused contracts
- **Status:** open
- **Owner:** Owners of #1191, #1192, #1154, #1190, #1155, #540, GH-497 and W3 #1185
- **Impact:** W1 approval as implementable requires at least approved status for every contract it consumes.
- **Check:** At W1 approval, recheck every consumed contract and the exact scope of its approval. B-10 governs the outstanding GH-497 output amendment.

#1191, #1192, #1154, #1190, #1155, #540
  (#1122), GH-497 (#1172), and the W3 #1185 spec (PR #1311 at `1db53482`, r14, open draft) that defines
  keld-guard's `file:` URL parser, its one component equality and rule A″, on which the
  `file:` Source rule, navigation and eligibility depend. W1 inherits that parser's
  fail-closed limits (W3 §4.4): in-root components that fail R8 (`:`, `~`, reserved device
  names, a trailing dot or space, the rest of the package grammar), a relative path over 100
  bytes (R9) and a `.lnk` leaf (R10, `FileUrlRefusal::ShellLink`, W3 #1311 B-7 (vi)) are refused, so
  a document path with one never qualifies and a `Source` with one is refused; and R7/R8 need
  Windows-only NLS calls (`CompareStringOrdinal`, NFC), so their vectors run on Windows only.
  W3 r2 removed two earlier limits: interior `//` is collapsed (R6), and the root prefix is
  validated with `validate_fs_component`, so roots under `~`-bearing, TEMP or dev-stage
  paths are admitted. This spec cannot be approved as implementable before those it
  consumes are at least approved; list re-checked at approval time.

For GH-497, #1172 records source approval of exact content `984c355a781dbbd22c9a126ff9e31cbe07bd45cc`.
The same record marks the PR draft / do not merge and leaves implementation, current-tip review, CI and merge gated
(#1172 `docs/specs/gh497-first-proof-migration-output.md:3-5@2044f22e768cbe689d64a50020ac88a1ed3f2424`).

### B-6: Loading-path decision and `file:` allow forms (W3 #1185 + #1192/KEL-102 + #541).
- **Status:** open
- **Owner:** W3 #1185 owner, #1192/KEL-102 owners and #541 owner
- **Impact:** No Windows file application or T-2–T-6 file qualification can pass until the loading path and file allow forms are approved.
- **Check:** At T-0 the owners record the load path, how KEL-102 verifies it, and the approved file allow forms.
  The file cells require #1311 Q-22 (a) and (b) to pass on the supported runtime. In-root page navigation stays cancelled at +0 until #1311 Q-27 passes or the #1185 owner accepts that divergence.

W1
  binds to the substance of W3's rule A″ (#1311 `1db53482`, §4.6); the `file:` allow forms
  (`none`, a literal in-root component path with its query constraint, `in-root:**`) and
  keld-guard's navigation entrypoint are W3 #1311 B-12 (#541 owner) and a dependency until
  approved. Under W3 (#1311 §4.6 rule 1) a compat window's first document is the application's
  own `loadURL` (#459), a Host attempt to the entry components, admissible only once its
  Host nonce attributes it (header-proven mode), so T-2's loading-path change applies to that
  load; `navigate_initial` remains only for schema-1 renderer boots. If B-6 chooses the Keld-owned virtual host, its path identity at
  commit needs a named keld-guard function that this spec does not yet specify. Today's `NavigateToString` path
  yields `Source = about:blank` (source probe 3/3) and can never qualify (§4.6a). The owners
  must record which Host-identifiable URL compat windows load — exact `file://` under the
  verified package root, or a Keld-owned virtual host — and how KEL-102 verifies that exact
  path. Without it AC-18 holds but AC-4/AC-5 have no positive case. Full impact (W3 §1, #1311 B-18,
  #1311 B-19 at `1db53482`): W3 delivers no Windows `file:` application unless its #1311 Q-22 (a) and (b)
  pass on the supported runtime, so no route-D `file:` application ships, and none of T-2–T-6's
  `file:` cells can pass, until then; and in-root page-to-page navigation stays cancelled at
  +0 until W3 #1311 Q-27 passes or the #1185 owner accepts that divergence.

### B-7: Discriminating admission probe — OPEN, designed, not run.
- **Status:** open
- **Owner:** W1 implementer
- **Impact:** The Source and nonce rules lack a discriminating admission result.
- **Check:** The probe produces a non-empty at-risk set and only the full rule refuses it, or cites a documented WebView2 ordering guarantee.

E5's "0 mis-attribution
  in ~110k messages" is not evidence for the Source or nonce rule: 0 of 110,575
  previous-document messages arrived after the next document's `ContentLoading` in all 96
  trials (`results.json` `fromA_afterB_ContentLoading` absent in every trial), and the weaker
  mutant rules (`analyze.py` L176–181) also scored 0, so the statistic discriminates no rule.
  Before approval a probe MUST either produce a non-empty at-risk set and show that only the
  full rule refuses it, or cite a documented WebView2 guarantee that a document's messages
  cannot be delivered after the next document's `ContentLoading` (none found: the
  `WebMessageReceived` reference states no cross-document ordering). Design (owner: W1
  implementer; it runs on E5's keld-research probe host, not on T-2's harness, because T-0 gates on
  it and T-2 follows T-0; results to keld-research):
  - **Arm F, forcing (renderer→Host).** Document A runs a busy loop of T ∈ {50, 200,
    1000} ms ending in a burst of N posts, each tagged with a page-generated per-document id
    the admission rules never read; the Host navigates top-level during the loop. Variants:
    cross-site B; same-origin A2 forced into a new renderer process (A2 served with
    `Cross-Origin-Opener-Policy: same-origin`, A without — INFERRED to force a
    browsing-context-group swap; the probe logs renderer PIDs to confirm); posts from
    `pagehide`/`unload` handlers; a back/forward-cache restore.
  - **At-risk set** = tagged A messages the Host receives after it processed the next
    document's `ContentLoading`. The arm counts only if that set is non-empty in at least
    one variant; otherwise the forcing is wrong and the outcome is "rule not exercised",
    never a pass.
  - **Discrimination.** On the at-risk set evaluate (1) the full rule, (2) `Source` +
    generation without the nonce, (3) Source origin against committed origin only. Pass:
    (1) admits 0, and in the same-origin variant (2) and (3) each admit ≥ 1.
  - **Negative control.** The same harness without forcing (no busy loop, no COOP swap):
    the at-risk set is expected empty, showing the forcing created it; and a build whose
    rule (1) is replaced by (2) must admit ≥ 1 at-risk message.
  - **Arm H (Host→renderer, AC-21/AC-24's race).** A test-only document-created script,
    registered before the bridge so it runs first in every document and does not depend on
    page code, installs a raw `chrome.webview` `message` listener that counts every post
    stamped with an epoch other than its document's. Forcing: the Host posts tagged replies
    at its maximum rate while the page navigates A→A2 and A→B, including posts handed to
    `PostWebMessageAsString` immediately before `NavigationStarting`. At-risk set = posts
    stamped with A's epoch that the Host handed to the engine inside a window W around A's
    `NavigationStarting` (W fixed by the probe before it runs and recorded in the receipt),
    as counted by the Host, **split** into a post-`NavigationStarting` subset (rule 2's
    risk) and a pre-`NavigationStarting` subset (rule 3's residual). The pre subset is forced
    separately: A runs a busy loop between the Host's post and a same-process A→A2
    navigation, so the post is still queued when A2 commits. Builds: (1) generation check
    only (hold removed) — must show ≥ 1 post-subset message received by the next document,
    or the arm reads "rule not exercised" for rule 2 and the forcing is revised; (2) full
    rule — MUST show 0 received from the post subset. For the pre subset, any message the
    next document receives is a blocker (§4.4 rule 3), not a divergence; if no variant shows
    a pre-subset message delivered late, rule 3 reads "rule not exercised", never "safe".
    **Bound variant (r7):** a navigation held past `NAV_TERMINAL_BOUND` by a stalled server, a
    newer navigation committed, the Host posting to the newer epoch at its maximum rate, then
    the stalled response released; any post the late document receives is a blocker, and an
    at-risk count of 0 reads "rule not exercised".

### B-8: OCR rerun — OPEN.
- **Status:** open
- **Owner:** W1 implementer and independent OCR reviewer
- **Impact:** Exact-content approval lacks a warning-free OCR review of the current head.
- **Check:** Record the patched OCR job ID and warning-free terminal status on #1307 for the then-current head. Every round must succeed. Reconcile the findings against the review threads.

The patched high-effort native OCR review at `d7c9bdcb` finished
  `completed_with_warnings` (round 2: host-agent relay timeout). Before exact-content approval,
  OCR is rerun on the then-current head with every round successful and its findings are
  reconciled against the review threads. rpipaliya's rerun at r7's head `0e0a909b` (job
  `a89efaa4-10a6-436b-a335-48e1301de0a1`, review 5711474387) finished `completed` with 0 warnings and
  0 new findings. It stays OPEN because that head is not the current one. Check: the job id and a
  warning-free terminal status at the then-current head, recorded on #1307.
