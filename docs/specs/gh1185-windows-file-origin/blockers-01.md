# GH-1185: Original approval and qualification blockers (1/1)

Part of: [index](index.md)
Owns: Original lines 2435–2686; Original approval and qualification blockers

## 10. Open questions, blockers & unknowns: Original approval and qualification blockers (1/1)

### 10. Approval blockers and open questions

**Blockers (who acts; first observable completion check):**

### B-1: Owner approval of C3 (g), the two-owner rule and the C4 binding

- **Status:** open
- **Owner:** @amishabenramani
- **Impact:** T-0 waits for exact-content approval of the relayed 2026-10-30 decisions listed in the check.
- **Check:** One comment on #1185 names the spec head and approves or edits each item below.

- **B1 Owner approval** (sharpened 2026-12-31). FACT: these items say "owner decision relayed
  2026-10-30, to be recorded on #1185 with B1", or depend on that record:
  1. C2 `hso` serving (§4.2 C2, §4.5 "Serving").
  2. C3 option (g), the one no-follow opener (§4.3 "Decision: (g)").
  3. C4 hardlink binding (§4.2 C4). B-6 now records the KEL-254 side.
  4. The two-owner rule: the `file:` parser and the URL-scope matcher stay separate owners.
     T-0 adds both owners to arch 03 §2 (§2).
  5. Environment option (r) and its rules (1) and (2) (§4.5, §9).
  6. Q-1 (`Share::Served`) and Q-2 (dev-stage grammar check).

  A reply of "approve 1–6" at a named head closes B-1. An edit to one item reopens only that
  item's sections.

### B-2: #1192 T1 as a platform-neutral module; Windows mapping (N21)

- **Status:** closed
- **Owner:** @0monish (#1192 owner)
- **Impact:** None for T-0. T-2 lands the checked phase model if #1192 T-2 has not landed it.
- **Check:** Closed 2026-12-31 by the decision below. Its follow-up edit to #1192 does not gate W3.

- **B2 decision** — agent decision under 0monish's delegated authority, as the #1192 owner
  (#1192 `docs/specs/gh542-native-document-dual-world-binding/index.md:5@e0dd5ea6e2e8dd6dbdd8e5c6e696ab5a697f6593`:
  "Owner: 0monish / GYLDLAB").
  - FACT: #1192 at that head puts its mint in the macOS bridge
    (#1192 `docs/specs/gh542-native-document-dual-world-binding/delivery.md:14@e0dd5ea6e2e8dd6dbdd8e5c6e696ab5a697f6593`).
    It defers Windows "to their existing owners"
    (#1192 `docs/specs/gh542-native-document-dual-world-binding/delivery.md:78@e0dd5ea6e2e8dd6dbdd8e5c6e696ab5a697f6593`).
  - Decision 1: W3 is the Windows oracle for #1192's phase model. W3 §4.7 step 1 owns the
    WebView2 G-change set.
  - Decision 2: the checked phase model is written once. The first of #1192 T-2 and W3 T-2 to
    merge lands it platform-neutral in `keld-wv`. The other task reuses it.
  - Decision 3: #1192's §5 needs no amendment before W3 T-0. The #1192 owner edits §5 to name
    W3 when #1192 next changes.
  - Input 4 (W3's input only, not a #1307 decision): W1 #1307 B-3 asks for the Windows oracle
    and non-entry eligibility. W3 proposes its served-document identity, qualified by W1 T-2,
    as the oracle. W3 supports W1's proposal that every Host-served in-root regular top-level
    document is eligible. The #1307 owner must accept both in #1307 B-3
    (#1307 `docs/specs/gh1184-windows-preload-facade/10-blockers-01.md:135@baa618d3a93662b0fb3127dadd2546f10389b2db`).
    Rule 2 still cancels page-initiated `file:` targets until B-19 resolves.
### B-3: Eval-result domain, bound and transport

- **Status:** closed
- **Owner:** @0monish (#540 owner and #544 codec owner, #1190 author)
- **Impact:** None for T-0. AC-14 runs against the landed codec limits in T-3.
- **Check:** Closed 2026-12-31 by the decision below and the codec on main.

- **B3 decision** — agent decision under 0monish's delegated authority. 0monish owns #540
  ([6532409232](https://github.com/gyldlab/keld/pull/1311#issuecomment-6532409232)) and
  authored the #544 codec spec #1190.
  - FACT: #540 fixes the eval-result domain
    (#540 `docs/specs/gh540-compat-ipc.md:636-643@ffd6d16811d684305abd3c17fdbf5c868965ede1`).
  - FACT: the #544 codec is on main. Its limits are 8,388,608 bytes, depth 16 and 256 nodes
    (`packages/@keld/kipc/src/endpoint-value-codec.ts:31-33@9ad098959dd9c3c22a873b9de3b0af2e51772305`). It refuses a cycle or shared identity (`packages/@keld/kipc/src/endpoint-value-codec.ts:474@9ad098959dd9c3c22a873b9de3b0af2e51772305`) and an enumerable
    accessor (`packages/@keld/kipc/src/endpoint-value-codec.ts:646@9ad098959dd9c3c22a873b9de3b0af2e51772305`). It carries `Error` name, message and stack (`packages/@keld/kipc/src/endpoint-value-codec.ts:480@9ad098959dd9c3c22a873b9de3b0af2e51772305`).
  - Decision 1: W3 adds no codec and no second bound. The facade decodes transport (v), a
    Host-opaque DATA value, into that codec's domain.
  - Decision 2: the byte bound is `ENDPOINT_VALUE_LIMIT`, not `MAX_FRAME_LEN`. T-3 passes a
    `maxDepth` that keeps decoded depth at 16 or less. Over a limit gives `CodecLimit`.
  - Decision 3: a cycle or an alias in the CDP form gives `MalformedValue`. Typed arrays and
    `ArrayBuffer` give `UnsupportedValue`.
  - Decision 4: for eval results only, CDP runs own enumerable getters in the page and drops
    symbol and non-enumerable keys. This is a stated departure from the codec's accessor
    refusal. INFERRED: the getter runs as page code in its own realm, with no Host authority.
  - Decision 5: CDP gives an `Error` value as its type only (§4.7, INFERRED from V8 source). An
    `Error` inside an eval result gives `UnsupportedValue` in v0. A throw or rejection still
    uses `exceptionDetails`.
### B-4: Allowlist-first `will-navigate` and the `keld migrate` derivation

- **Status:** closed
- **Owner:** @0monish (navigation-policy owner: #541 assignee, #460 and GH-497 planning owner)
- **Impact:** None. The writer's output row stays blocked by B-22 (c).
- **Check:** Closed 2026-12-31 by the decision below.

- **B4 decision** — agent decision under 0monish's delegated authority.
  - Decision 1: §4.6 rules 1–5 are accepted for Windows WebView2.
  - Decision 2: the one key is `windows.<w>.web.navigation.allow`. FACT: no navigation key
    exists on main (`git grep "web.navigat"` at `9ad098959dd9c3c22a873b9de3b0af2e51772305`
    finds none). #460's planning name `web.navigate` is not used.
  - Decision 3: #460 plans "guard ∧ app" with a hook that "can only deny". On Windows the hook
    is a notification (rule 3). Rule 5 carries an app's deny into the allowlist as `none`.
    This is a recorded divergence. INFERRED: a Bun listener cannot answer `NavigationStarting`
    synchronously.
  - Decision 4: rule 5's writer is accepted. Its GH-497 output row stays B-22 (c).
  - Rule 2 matches #1307
    [6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287) decision 1.
    No page-derived input selects `<w>`.
### B-5: Error-registry codes

- **Status:** closed
- **Owner:** Error-registry owner (`docs/engineering/keld-error-codes.md`)
- **Impact:** None for T-0. Each task registers the codes that it emits.
- **Check:** Closed 2026-12-31 from the registry rules below.

- **B5 evidence** — FACT: the registry fails a heading that no source emits
  (`docs/engineering/keld-error-codes.md:18@9ad098959dd9c3c22a873b9de3b0af2e51772305`).
  A new code takes "the next free number in that area"
  (`docs/engineering/keld-error-codes.md:26@9ad098959dd9c3c22a873b9de3b0af2e51772305`).
  So T-0 cannot reserve codes. The task that first emits each code registers it in the same
  PR. T-2 registers the capability refusal, the case-identity refusal, the Host-attempt start
  failure, the `PendingTopLevel` cancel and the capacity diagnostics. T-3 registers
  `DocumentReplaced`, `NoDocumentContext` and the link-loss caller code of AC-11 (vii).
### B-6: KEL-254 AC-7/KEL-254 AC-8 extension

- **Status:** closed
- **Owner:** @0monish (KEL-254 owner, GYLDLAB)
- **Impact:** None for T-0 approval. T-0 still writes the accepted text into KEL-254 §3.
- **Check:** Closed 2026-12-31 by the decision below.

- **B6 decision** — agent decision under 0monish's delegated authority, as the KEL-254 owner
  (`docs/specs/kel254-windows-installed-root-boot.md:3@9ad098959dd9c3c22a873b9de3b0af2e51772305`:
  "Owner: GYLDLAB"). The extension of §2 is accepted. Each in-root file with link count above 1
  gets a per-file DACL read-back. It also gets a write-denial control per admitted role token.
  Legacy prints its forfeiture and claims nothing (AC-17). T-0 adds this text to KEL-254 §3.
### B-7: W1 alignment

- **Status:** open
- **Owner:** @amishabenramani (W1 #1307 owner)
- **Impact:** T-0 and T-7 wait for W1 to restate items (v), (ix) and (xii) at a new head.
- **Check:** At a new #1307 head, the W1 owner accepts or rejects B-2 input 4, updates the Q2 quote, and decides (ix).

- **B7 W1 alignment** — W1 owner (published head `9bc56726`, re-read for r15; at `043170ca`
  items (ii)–(iv) were open; re-read 2026-12-31 at #1307 `baa618d3`): (i) the Source rule matches (`gh1184` L467–468); (ii) **met**:
  the identity text (L593–600) states W3's identity — the served record's in-root components,
  bytes as currently present (owner Q2); (iii) **met**: the parser row (L139) describes §4.4's
  parser (R6 collapse, `validate_fs_component` root); (iv) **met**: W1 restates the A″ rule
  (§4.6, L687–716; its B6 binds to it, L1260–1263), adopts the exported component equality
  for eligibility and runs the app preload in every Host-served `file:` top-level non-error
  document (L281, L392); (v) eligibility
  for **non-entry in-root documents** (allowed by `in-root:**` or a literal) is **proposed by
  B-2 input 4** (every Host-served in-root regular top-level document is eligible); the #1307
  owner must accept it in #1307 B-3, and until then rule 5 keeps its declared-entry fallback — entry-only eligibility would send every in-root page navigation to
  FailedClosed and `onLoss` (W1 caps reload-entry at 3 then closes the window), which makes
  multi-page `file://` applications unusable; (vi) W1's Source rule inherits R10 (`.lnk` → the
  new public `FileUrlRefusal::ShellLink`), so a `.lnk` source is refused there too; (vii) r13's
  attribution leaves no ambiguous page document for W1 to handle (no page event ever receives
  the Host exemption); a Host attempt that cannot be attributed fails typed and never counts
  toward W1's recovery cap; (viii) r13's crediting: a page-initiated `file:` document is never
  credited Host-served until B19 resolves, and W3 cancels such navigations rather than handing
  W1 an ineligible commit; (ix) W1 r9's lifecycle table maps three more WebView2 events onto a
  #1192 +1 — `ProcessFailed`, `NavigationCompleted` with no `ContentLoading`, and the
  navigation bound (L631–633) — which #1192's table at `cd30f997` does not list (L104–118);
  B-2 makes W3 §4.7 step 1 the owner of the Windows G-change set, so the W1 and W3 owner adds
  or rejects them there; until then a value-bearing record whose ticket carries a superseded `G`
  is suppressed at the writer (fail-closed); (x) r17: `file_url_root_relative` returns
  `ParsedFileUrl`; W1's `.is_ok()` call (`gh1184` `eae63da8` L627) is unaffected, `root_spelling`
  is W3's alone, and W1's citations of W3's T2, T3 and T4 keep their numbers; (xi) r17, met by W1 `e9b95d0c`: W1's
  recovery and `ContentLoading` rows name `413`/`503`, and a capacity `413`/`503` on a top-level
  document MUST NOT consume one of the three recoveries (§4.5), or a page could spend them by
  filling the Host-wide budget; (xii) r18, W1 `6ab2dc9d`: W1's output table marks the window
  entry BLOCKED and quotes r17's "generated entry resource in W1's window mapping" (L1746), and
  its §10 Q2 asks W3 to narrow rule 2 (L2679–2687); r18 drops that citation (B22 (a)) and keeps
  rule 2 (B22 (b)), so W1's quote and Q2 need the W1 owner's update — at `baa618d3` W1 Q2 still
  cites the r17 flat file (`10-questions-01.md` L49); every reused
  contract is still an open draft
  (re-checked at approval).
### B-8: P1 report — reopened (E14)

- **Status:** open
- **Owner:** @amishabenramani
- **Impact:** T2 cannot merge or release while the selected performance result fails or is unmeasured.
- **Check:** AC-20 receipt with the named measurements and disposition.

- **B8 P1 report — reopened (E14)** — @amishabenramani, before T2 merges (r16: not a T0 gate;
  no T2 feature is complete, merged or release-qualified while B8 is failed or unmeasured).
  E8–E10 resolved it
  for `hs`; E14 failed AC-20 (a)–(c) for the chosen design, and `hso` vs `hsm` reversed from
  E12's −2.0 %/−2.8 % to +6.78 % [+3.13, +10.10] with STA occupancy 82.1 vs 76.6 ms per load —
  possibly real Host work (the `Origin` classifier is a candidate), not only session drift.
  (1) Attribute `hso` − `hsm` per request on the STA; (2) re-run AC-20 with the A/A arm;
  (3) if any bound still fails, a written waiver (arch 01 §5) or a design change. Arm (f) and
  the restrictive-CSP effect also remain. Check: AC-20 receipt.
### B-9: Probe evidence published

- **Status:** open
- **Owner:** @amishabenramani (author) and @0monish (repository owner) of 0monish/keld-research#38
- **Impact:** T-0 waits until every cited run resolves to a public default-branch path.
- **Check:** 0monish/keld-research#38 (head `816794e1`, open on 2026-12-31) is merged. Each cited run path then resolves.

- **B9 Probe evidence published** — keld-research note 268 (PR
  0monish/keld-research#38, open and unmerged, head `816794e1`; runs `gh1185-w3-file-origin-probe-2026-10-28`,
  `gh1185-capstd-junction-2026-10-30`, `gh1185-p1-serving-cost-2026-10-30`,
  `gh1185-p2-diff-hybrid-2026-10-30`, `gh1185-p2-hs-2026-10-30`, `gh1185-p2-cells-2026-10-30`,
  `gh1185-p2-hold-2026-10-30`, `gh1185-p2-vite-q21-2026-10-30`, `gh1185-p2-hsoz-2026-10-30`, and E15's
  `gh1185-q24-wrr-order-2026-10-30` published at `c1d15a2`, and E16's
  `gh1185-r17-case-flag-probe-2026-10-31` published at `816794e1`). A merge is a publication, so
  an agent does not do it. FACT: `gh pr view 38 --repo 0monish/keld-research` reads OPEN on 2026-12-31.
### B-10: `keld-wv` threading instruction

- **Status:** closed
- **Owner:** Instruction owner via .agents/instructions.md
- **Impact:** None for T-0. T-2 still lands its issue-scoped `unsafe` sanction (§6 T2).
- **Check:** Closed 2026-12-31 from the current instruction text below.

- **B10 evidence** — B10 existed because the pin's text said "platform handles MUST NOT be
  touched on I/O/pool threads" (`crates/keld-wv/AGENTS.md:6@457a9c3b37f71179f167bd1f8c706c461cc4c479`).
  - FACT: main removed that sentence. It now says "no AppKit/WebKit handles on I/O/pool threads"
    (`crates/keld-wv/AGENTS.md:14@9ad098959dd9c3c22a873b9de3b0af2e51772305`). Its pool rule covers the exit-wake callback
    (`crates/keld-wv/AGENTS.md:6@9ad098959dd9c3c22a873b9de3b0af2e51772305`).
  - INFERRED: a worker that reads a Win32 file handle and posts the bytes to the STA breaks
    neither rule. Every COM handle stays on the STA (§4.5).
  - FACT: root `AGENTS.md` "no steady-state allocation" on hot paths is a default rule, not a
    MUST. A default rule needs a stated reason. §4.5 and §4.11 state the reason and the bounds.
### B-11: Headers round trip and eval capacity

- **Status:** closed
- **Owner:** @0monish (#540 owner, author of #540)
- **Impact:** None for T-0. T-3, T-4 and T-5 test the bounds below.
- **Check:** Closed 2026-12-31 by the decision below.

- **B11 decision** — agent decision under 0monish's delegated authority, as the #540 owner.
  - FACT: #540 gives each role "4 records" of CONTROL, with "coalesce idempotent state" and
    "exhaust → close admission/retire"
    (#540 `docs/specs/gh540-compat-ipc.md:492@ffd6d16811d684305abd3c17fdbf5c868965ede1`).
  - Decision 1: one G-change sends one coalesced CONTROL terminal per window. It names the
    retired `G`. The facade rejects each `Pending` correlation of that `G` with `DocumentReplaced`.
  - Decision 2: `MAX_PENDING_EVALS` is 16 per window, provisional, with a typed refusal above it.
    T-3 measures it. Application evals do not share the bridge's "1 active evaluation" bound (L493).
  - Decision 3: the §4.11 navigation-signal FIFO of 64 per window, with its coalescing, is accepted.
  - Decision 4: the headers round trip uses its own bounded record outside the four CONTROL
    records. `MAX_HOST_SERVED_IN_FLIGHT` caps it. Overflow holds on the STA FIFO and never answers `403`.
### B-12: `file:` allow forms

- **Status:** closed
- **Owner:** @0monish (#541 assignee)
- **Impact:** None. The `keld-guard` public API gate of §8 still applies to the entrypoint.
- **Check:** Closed 2026-12-31 by the decision below. #541 copies it when #541 next changes.

- **B12 decision** — agent decision under 0monish's delegated authority, as the #541 assignee.
  The three forms are accepted: `none`, an in-root component literal with an exact, none or any
  query constraint, and `in-root:**`. The new `keld-guard` navigation entrypoint matches them on
  parser components, never through `path_in_scope`. `keld migrate` writes them by union merge and
  keeps developer entries. Non-entry eligibility is W1's decision (B-2 input 4).
### B-13: W2 schema-2 Windows boot and window build (TARGET dependency)

- **Status:** open
- **Owner:** @amishabenramani (W2 owner, GH-1188 author)
- **Impact:** Compat-window cells and selected facade paths remain blocked; T5 cannot merge.
- **Check:** W2 T1–T3 merge. The W2 owner picks one §4.7 "In-loop builds" option on #1185.

- **B13 W2 schema-2 Windows boot and window build (TARGET dependency)** — W2 owner (gh1188
  at `231a212a`, merged from #1280 head `421b0125`, r19: its T1 Ready without a window behind a debug test admission, its T2 the D7
  release proof and D2's product admission, its T3 the in-loop `BrowserWindow` build D4 and the
  derived managed-window flip):
  `validate_windows_boot_files` admits `InitialWindow::None`, `create_app` is skipped
  for facade boots, `HostInitialized` Ready on Windows, windows built in the factored
  controller build. Today `app_session.rs:3431-3438` returns `KELD-CORE-034` and #1286 pins
  it; the spec's merge landed none of W2's tasks (FACT at `231a212a`: the same refusal text is at
  `app_session.rs:1345` and `:3435`). Until W2's T1, T2 and T3 land: AC-1 (ii), AC-2 (ii), AC-8 (g)/(h), every listener case of
  AC-15, AC-24's listener cells, the Bun facade half of AC-7–AC-13 (§3) and the pinned-app slices of
  T7 are **blocked**, T5 cannot merge,
  the Windows `loadURL(file:)` Host seam (`HostLoad`, W3-owned; facade vocabulary #539/#459)
  has no caller, and the schema-1 path is the only live one. Check: W2 T1–T3 merged; a
  compat boot on Windows reaches `ready` with zero windows and then builds a `BrowserWindow`.
  (r18r) Also for the W2 owner with W3's: where the per-view self-test's CDP waits sit in an
  in-loop build, which W2 r19's D4 does not list among its in-closure pumps (§4.7 **In-loop
  builds**, options and recommendation there). Impact: AC-13's in-loop cell reads blocked. Check:
  the W2 owner's choice recorded on #1188 or #1311, and a W3 revision citing it.
### B-14: `Runtime.enable` cost (E1, A12)

- **Status:** open
- **Owner:** @amishabenramani with #539 and GH-544 eval owners
- **Impact:** T3 waits on disposition of Runtime.enable cost.
- **Check:** Written waiver or design change with E8-style re-run; decision on #1185.

- **B14 `Runtime.enable` cost (E1, A12)** — @amishabenramani with the eval owners (#539,
  GH-544): E8 measured `Runtime.enable` from create as an additive, serving-independent
  +164 to +178 ms (`ge` vs `e` +39.9 % [+34.9, +43.8]); per-script segments vs `e`
  (`results-ge.json` `segmentsVsE.ge`): `app.min.js` +80.4 ms, `extensions.min.js` +98.9 ms,
  `stencils.min.js` −0.4 ms; §4.7 step 1 keeps it on from create for context binding. Before T3: a written
  waiver (architecture 01 §5) or a design change (for example enabling it lazily, which
  reopens A12/AC-12) with an E8-style re-run. Check: the decision recorded on #1185.
### B-15: `blob:`/`data:` workers under `file://`

- **Status:** closed
- **Owner:** UNKNOWN
- **Impact:** The measured worker outcome requires all source kinds to be registered and Keld-owned browser arguments.
- **Check:** E11 measured AC-28(i) in the stated probe; original text records the decision.

- **B15 `blob:`/`data:` workers under `file://`** — **resolved by measurement (E11)**: without the
  switch no worker kind delivered an out-of-root byte (AC-28 i); with it every kind escaped with
  zero WRR events. Consequences taken: the worker source kinds are registered (§4.5) and
  browser arguments are Keld-owned (A22).
### B-16: Loader policies (rule (3), A22)

- **Status:** open
- **Owner:** Windows operator
- **Impact:** T2 cannot merge until the loader policy and runtime writer controls qualify.
- **Check:** Receipt with B16 (i), (ii) and the named negative controls.

- **B16 Loader policies (rule (3), A22)** — Windows operator, before T2 merges. (i) HKCU cells
  (written from an elevated token of the same user — a UAC action; the Host under test runs
  non-elevated): each key of rule (3) with value name = the probe's executable file name,
  separately `*`, and separately the process's AUMID — including an explicit AUMID that ends in
  `.exe` (`Vendor.App.exe`, distinct from the executable's name, set through a test-only seam
  because production Keld sets none), whose matching `AdditionalBrowserArguments` value carrying
  `--allow-file-access-from-files` must be refused before environment creation, under HKCU and
  separately under HKLM (mutant: classify names by the `.exe` suffix → it is ignored and
  worker cells escape → RED); a `UserDataFolder`
  value named `*` is pre-declared as not applied by the loader (S1); `AdditionalBrowserArguments` carries `--allow-file-access-from-files`. Check
  without Keld's check that the value reaches the runtime (worker cells escape; the
  `UserDataFolder` value is the folder used) and with it that every cell is refused typed.
  (ii) HKLM cells (elevated operator, a user UAC action): `AdditionalBrowserArguments` and
  `UserDataFolder` refused; `BrowserExecutableFolder` under the allowed-writer rule (r13e), cells: (1) an HKLM-selected runtime copy
  whose folder is administrator-only but where one file (separately: a loaded DLL) grants
  `Users` write → refused typed; (2) a file granting another standard user's SID write →
  refused; (3) a per-machine default runtime given an `ALL APPLICATION PACKAGES` write ACE on
  one file → refused; (4) positive control: the stock per-machine runtime → admitted and the
  diagnostics name it; (5) a per-user default runtime writable only by the launching user →
  admitted (the stated same-user residual); (6) the version folder's parent inside the product
  layout grants `Users` `FILE_ADD_SUBDIRECTORY` → refused (mutant: the KEL-254 ancestor exception
  applied inside the boundary → admitted → RED); a value named
  after another executable is ignored. NC: drop
  the check → the HKCU switch cell delivers OUT nonces; NC (r13): honour runtime selection under
  HKCU → the HKCU `BrowserExecutableFolder` cell launches a user-chosen runtime → RED; NC (r13e):
  check only the runtime folder's DACL (r12's rule) → cell (1) launches → RED. Check: receipt with (i), (ii) and the NC.
  The production `unsafe` sanction in `crates/keld-wv/AGENTS.md` lands with T2. If the
  enumeration cannot see a value the loader applies, W3 does not ship until a mitigation is
  designed.
### B-17: Eval context correlation (Q23)

- **Status:** open
- **Owner:** W3 implementer
- **Impact:** T3 cannot merge and Windows eval stays a typed refusal unless the correlation is proved.
- **Check:** Native census receipt with at-risk count above zero and AC-12(e) RED under NC6.

- **B17 Eval context correlation (Q23)** — W3 implementer, before T3 merges: a CDP census (a
  `profile-test-hooks` probe in the STA harness, needing no T3 code, so it may run at T2's or T4's
  head) with an at-risk count above 0 shows that a default main-frame context created after
  `frameNavigated(L)` in the CDP stream belongs to `L`, including after a cross-process
  navigation, and (r13) the lag premise of §4.7 step 1 (no main-frame `frameNavigated` of an
  earlier commit reaches the STA after a later navigation's `NavigationStarting` handler
  returned), with AC-12 (e) RED under NC6. If either is refuted or unmeasured,
  `executeJavaScript` is a typed capability refusal on Windows until a correlation the device
  proves replaces §4.7 step 1. Check: census receipt.
### B-18: Host attribution proof (Q22 (a), (c); §4.6 rule 1)

- **Status:** open
- **Owner:** W3 implementer with @amishabenramani
- **Impact:** T2 and any Host file load require attribution proof; reload remains refused if only Q22(c) fails.
- **Check:** Q22 receipt naming runtime and head, including the AC-8 negative controls.

- **B18 Host attribution proof (Q22 (a), (c); §4.6 rule 1)** — W3 implementer with
  @amishabenramani (Windows operator), before T2 merges (its loading path issues the first Host
  `file:` attempt) and before any Host `file:` load ships on Windows: Q22's cells pass on the supported runtime with at-risk counts above 0, AC-8 (l)
  turns RED under (l′)/(l″), (m) under (m′) and (n) under (n′)/(n″), and the result is pinned per runtime version.
  Impact if (a) is refuted: unproven mode refuses **every** Host `file:` attempt under every
  allowlist — the schema-1 boot `Navigate`, compat `loadURL` and `onLoss` alike (rule 1 (ii)) —
  so W3 delivers no Windows `file:` application (§1) and the design returns to the owner (Q26).
  If only (c) fails, `reload()` of a `file:` document stays a typed refusal. Check: Q22 receipt
  naming the runtime and head.
### B-19: Top-level served-document credit (§4.4; Q22 (b), Q27)

- **Status:** open
- **Owner:** W3 implementer
- **Impact:** T2 and file document credit depend on nonce proof; page file navigation stays cancelled pending the stated Q27 or owner decision.
- **Check:** AC-6(d) receipt plus Q27 receipt or recorded cancellation-divergence decision.

- **B19 Top-level served-document credit (§4.4; Q22 (b), Q27)** — W3 implementer, before T2
  merges: Host attempts are credited by the nonce on their DOCUMENT WRR request (Q22 (b)) with
  AC-6 (d) RED under (d′); page-initiated `file:` navigations stay cancelled at +0 (§4.6 rule 2)
  until a Q27 mechanism passes its cells. Impact: multi-page `file:` applications whose pages
  link to each other (`in-root:**` or literal forms) do not navigate on Windows (the click is
  cancelled, no loss, no `onLoss`). If Q22 (b) is refuted, no `file:` document can be credited
  on the supported runtime and W3 is not approvable. Check: AC-6 (d) receipt; a Q27 receipt or
  an owner decision on #1185 accepting the cancellation divergence.
### B-20: Runtime allowed-writer rule (§4.5 rule (3), residual 4; Q28)

- **Status:** open
- **Owner:** W3 implementer with @amishabenramani
- **Impact:** T2 merge waits for the allowed-writer controls and cost disposition.
- **Check:** B16(ii) receipt, T2 cost record and Q28 receipt.

- **B20 Runtime allowed-writer rule (§4.5 rule (3), residual 4; Q28)** — W3 implementer, before T2
  merges: B16 (ii) cells (1)–(5) pass with the folder-only mutant RED; T2 measures a real runtime
  tree's object count and the check's cold-launch cost against architecture 01 §5's 5 % rule, and
  if it is over budget records the weaker executable-and-loaded-DLL fallback as a stated
  divergence; @amishabenramani accepts the same-user residual (already (q0)). Impact: a runtime
  whose tree grants write to anyone beyond admin-class principals and the launching user is
  refused typed, so a machine misconfiguration surfaces as a launch refusal naming the object and
  the SID. Check: B16 (ii) receipt, the T2 cost record and Q28's receipt.
### B-21: Eval delivery handoff (§4.7 step 4; Q25 resolved) — owner decisions RECORDED, still

- **Status:** open
- **Owner:** W3 implementer (T-3), with the #539/#540 wire review
- **Impact:** T3 stays DO NOT MERGE until the implementation, its review and the native receipts exist.
- **Check:** The T-3 PR names `try_admit_eval_settle`, passes the wire review and attaches AC-11 (v)–(viii) receipts.

- **B21 Eval delivery handoff (§4.7 step 4; Q25 resolved) — owner decisions RECORDED, still
  blocking for implementation** — #540/#539 owners and the #1192 owner with the W3 implementer,
  before T3 merges. The #1192/#540 owner's five design decisions are recorded at
  [#1311 6532409232](https://github.com/gyldlab/keld/pull/1311#issuecomment-6532409232) and applied in §4.7 step 4 (r16): (1) the admission
  owner is `keld-core::app_session::PrimaryRouterHandle` with a **new** nonblocking
  `try_admit_eval_settle`, one synchronized transaction over steps (i)–(v) with a `try_send`
  into the final bounded per-link FIFO, whose fence the STA's G-change and the role retirement
  update synchronously and which is never held across I/O; (2) one Host-minted immutable eval
  ticket replaces the four-field stamp subset; (3) original provenance on every record, the
  current `G` on value-bearing records including script-derived errors, framework terminals
  bound to the original ledger entry with first-terminal-wins, one bounded correlation ledger,
  and the eval record kind recorded by the wire owner; (4) route-retired `NotDispatched` only
  with proof of no attempted write, `OutcomeUnknown` with link poisoning and no replay or refund
  otherwise, no repurposed `TerminalDisposition::RouteRetired` and no WV-013 promised on a
  broken socket; (5) the admitted-and-written versus admitted-but-in-flight distinction. No
  further owner choice is needed on these points. **Owner confirmation requested (r17, review
  4429148703):** decision 1 orders "(iv) commits the correlation's one terminal disposition" then
  "(v) successfully `try_send`s", and also says "Any failure before (v) is **not admitted**", which
  leaves a failure *at* (v) with a committed terminal and no frame. W3 swaps the two inside the
  same fence: `try_send`, then commit iff it succeeded. Meaning kept: same owner, same
  transaction, same linearization point, one terminal, and a failed enqueue is still not
  admitted; `Full` and `Disconnected` follow §4.7 step 4. **Confirmed 2026-12-31** — agent decision under 0monish's delegated authority, as the
  #1192/#540 owner: `try_send` first, then commit the terminal only if it succeeded. **Still blocking:** the admission
  implemented and reviewed (if the synchronized cross-thread gate cannot be implemented, B21
  stays blocking), the #539/#540 wire and error-owner integration, and real-Windows AC-11
  (v)–(viii) receipts with mutants (5)–(18), (20) and (21) RED, and that confirmation (asked again at
  [#1311 6536240037](https://github.com/gyldlab/keld/pull/1311#issuecomment-6536240037); confirmed 2026-12-31 above). Impact: until then AC-11 (v)–(viii) cannot run,
  T3 is DO NOT MERGE and `executeJavaScript` does not ship on Windows. Check: the T3 PR names
  the entry point, passes the integration review, and attaches the AC-11 (v)–(viii) receipts.
### B-22: Window entry, window key and the allowlist's output row (r18; OPEN)

- **Status:** open
- **Owner:** @0monish (#1192, #541, #1191, #531 and #497 owner), with @amishabenramani for W3 in (b)
- **Check:** #497 adds the output row. #1192 states the compat entry rule. #541 or #1191 records the window-key contract.

- **B22 Window entry, window key and the allowlist's output row (r18; OPEN)** — three owner items
  that W3 cannot settle alone. They stay open on 2026-12-31: 0monish's #1307 decision 6 requires
  an approved grammar, owner, reader and consumer test first, and an agent decision cannot supply
  them. FACT for (a): the schema-1 descriptor carries `renderer`
  (`crates/keld-cli/src/boot.rs:214@9ad098959dd9c3c22a873b9de3b0af2e51772305`).
  (a) **Entry source** — proposed owner #1192 (W1 `6ab2dc9d` L1746 names it "for derivation"; #1192
  at `cd30f997` states no entry rule, and its L137 admits a document against "the verified
  stage/package app-resource identity and approved source closure from #499/KEL-102", r18r), with the
  boot owner: which entry
  components bind to a compat window, and whether the schema-1 descriptor's `renderer` path is
  the schema-1 entry (§4.6 rule A″). r17 cited W1's window mapping, which writes no entry
  (W1 `6ab2dc9d` L1746, BLOCKED; [#497 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045) B10.1; [#1307 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287) decision 6: do not
  declare "the window entry writable until their real grammar, owner, reader and consumer test
  are approved").
  (b) **Window-key contract** — GH541/GH1191, GH531 and W3 owners ([#1307 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287) decision 1):
  the immutable creation-site identity that selects `windows.<w>` at view creation, for every view,
  schema-1 included (r18r). Rule 2's
  "no URL, title or page input selects it" stands; the title selector W1 r16 proposed is not
  adopted.
  (c) **Output row** — GH-497 owner: `keld migrate`'s write of `windows.<w>.web.navigation.allow`
  needs a GH-497 row with grammar (B12), owner, live reader (T4's per-view value) and consumer
  test; GH-497's map has none (`gh497` L48, L52–63 at `2044f22e`), so the writer is BLOCKED.
  Impact: until (a) and (b), a production compat view has no entry and no bound policy, so every
  Host `file:` attempt in it is a typed refusal at +0 and no Windows compat `file:` application
  ships (§1). A schema-1 renderer boot (r18r): until (b), its view has no bound policy either, so
  from T4 every page-initiated navigation in it, `https:` included, is cancelled at +0; its boot
  `Navigate` and `onLoss` reload-entry keep the entry exemption only if (a) confirms the `renderer`
  path, and are refused at +0 otherwise. Until (c), T6 cannot merge its writer. T0–T5 do not wait
  on B22: their cells bind the policy and the entry at create in the harness (§3 r18r, §6 T4), as
  AC-1 (ii) and AC-8 (h) do, and a PASS there is no evidence of a production source. First action:
  the W3 owner asks on #1192 for (a), on #1307 under decision 1 for (b) and on #497 for (c), each
  citing this item. Check: the
  owners' records on #1192, #1307/#1191 and #497, and a W3 revision citing them.
