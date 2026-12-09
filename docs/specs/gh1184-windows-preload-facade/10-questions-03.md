# GH-1184 questions Q-13 through Q-18

Part of: [index](index.md)
Owns: Section 10 open questions Q-13 through Q-18

## 10. Open questions, blockers & unknowns: Questions Q-13 to Q-18

### Q-13: (browser-process exit terminal; owner #1188/W2) — (a) answered by #1280 r16 D8 (`be9e9e56`), a named dependency until W2's T-3 lands (#1280 merged as `231a212a`); (b) a future option.

W1 never applies `onLoss` after `ProcessFailed(BROWSER_PROCESS_EXITED)`
    and revokes at once (§4.5). It reuses W2's `AbnormalExit` terminal instead of adding one. On
    main at `457a9c3b` only an abnormal `BrowserProcessExited` receipt latches it
    (`crates/keld-wv/src/webview2/mod.rs:2675-2676`), any fault requests exit (`:3272-3274`), and the loop returns
    the typed `LifecycleUnproven` profile failure (`:3381-3386`; `KELD-WV-009`,
    `crates/keld-wv/src/profile/error.rs:122`). Microsoft: "A single `BrowserProcessExited` event will be raised
    from the `CoreWebview2Environment` too, but the order of these events is not guaranteed."
    At #1280 `95594e88` D8 (3) the receipt latches `AbnormalExit` only for the pid bound when
    it fires, and a receipt for any other pid is foreign and dropped; its disclosed limit says
    "an abnormal exit that fires after its browser's rebind (then a foreign pid) … is not
    reported as abnormal". So if `ProcessFailed` comes first and a `CreateWindow` rebinds the
    barrier to a new browser, the old receipt is dropped and the session does not end on that
    failure. (a) Answered, as a dependency: #1280 r16 D8 (`be9e9e56`) makes `ProcessFailed(BROWSER_PROCESS_EXITED)` for the
    bound browser instance latch `AbnormalExit` at once (at the loop's next `poll`), with neutral text, and allows no
    rebind after it (AC-24 cases 14–15, AC-28 (b)); W1's T-2 blocks on W2's T-3, which lands it (§6). (b) Re-creating the controller in place (a
    new controller and document, same logical window, HWND and grants only after independent
    verification) remains a possible future option owned by #1188, not a W1 promise. Check:
    #1280 r16 at `be9e9e56` carries that D8 rule; AC-24 cases 14–15 and AC-28 (b) GREEN.

### Q-14: (renderer use of the #1311 B-21 ticket and fence; owner #1192/#540, 0monish) — accepted as the implementation target by the r16 review, pending owner recording and race proof; blocks T-2 and T-3 until both, and T-0 needs the record (§6).

*r17:* [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 3, accepts (a), one ticket type whose `work` distinguishes `Renderer` and `Eval`, and (b),
    §4.4's placement, "as the implementation target, subject to owner recording and race proof", with the order §4.4
    **Guard** now states exactly, and adds four interleavings with independent zero-write counters (AC-33 (i)). The
    alternative at the end of this item is not taken. The rest is r16's text. The #1311 B-21 decision ([#1311 comment 6532409232](https://github.com/gyldlab/keld/pull/1311#issuecomment-6532409232)) names W3's eval result only. Its
    transaction has five steps and no Guard call, because an eval result is "not a
    renderer-originated privileged `el:` dispatch" (decision 2). W1 proposes the same ticket type
    and fence for a renderer `send` and floor `invoke` (§4.4), which needs two answers. (a) May the
    ticket's `work` carry renderer work, not only an eval correlation? (b) Is §4.4's Guard placement
    acceptable? The facts for (b). Decision 1: "Never hold it across socket I/O, a callback,
    blocking Guard/Bun work, or an awaited queue slot." #1191 `4f246a75`
    `docs/specs/gh552-exact-channel-grants-guard.md:144-149@4f246a7501b87e15b569d60debabac18944bb15d`: stale identity returns its own category
    "**before** selecting an absent-grant error" (`:147`); the comparison comes before
    `dispatch_privileged` (`:148`); "Only the Allow closure can begin the original app-link write"
    (`:149`); AC-8 orders revocation against admission, with zero Bun writes when revocation wins
    first (`:54`). These texts do not conflict. Neither requires one hold from the comparison
    through the write, and that shape is the only one decision 1's sentence rules out, because
    `on_allow` is a callback and Guard would run under the fence. §4.4 meets all of them: a
    comparison before Guard with the fence released after it, then a fresh comparison under the
    fence inside `on_allow`, or after a denial. Its cost is a second short fence entry on every
    `send` and one pure Guard evaluation if a revocation lands in the gap. **Recommended: accept (a)
    and §4.4's placement.** It needs no narrower reading of decision 1, and the `send` transaction
    has the eval result's steps. Alternative to (b): hold the fence across one
    `dispatch_privileged`, for one comparison and no evaluation in that gap. That needs the owner to
    read "a callback" as excluding the fence's own `on_allow` and "blocking Guard" as excluding the
    evaluator (#1191 AC-6's warmed Allow does not allocate; that it never blocks is INFERRED, it is
    an open draft), and the STA then waits on the fence for the evaluator's length, which #1191's
    "Never block the UI/navigation owner under a lock while waiting on Bun, Writer queue, callback
    or socket I/O" (`:151`) would also have to allow. AC-33's cells hold under either answer; the
    alternative merges two of its mutants. If (a) is refused, W1 needs its own ticket type over the
    same fence. Check: the owner's record on #1307 or #540, AC-33 (i) GREEN in pure Rust, and W3's §4.7 naming the shared type.

### Q-15: (input census; owner KEL-19, with KEL-17) — OPEN; blocks T-5, not T-0.

*r17, [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287),
    decision 7:* one read-only, KEL-19-owned declaration census, using the verified project entry and packaging
    declarations and all declared preloads as data; the future build recompute and migration consume the same
    authoritative input set, and source and preload changes invalidate its digest; no `keld.build.ts` (M10), no old
    output as an input, and no hash of the entire tree with build artifacts and VCS history, so option (b) below is
    withdrawn; a preload emitted only after bundling has no valid digest at migration time and fails closed until
    packaging provides the real bytes; "Owner approval of the census schema is still required" before T-5's release
    path. *Found in r17:* KEL-19 owns `keld build` and `ext` (`crates/keld-cli/src/verb.rs:60` at `457a9c3b`) and has no
    census of application inputs (FACT: `mainDigest` and such a census appear only in this spec). GH-497 M17's delivered
    set, "Required entry-relative sibling code, preload and assets" (#1172 `2044f22e` `:41`), belongs to the boot and
    package owners, so a declarations-only census and that set could become two lists with two owners (INFERRED).
    One list is required; whether KEL-19 or the boot owner owns it is UNKNOWN, and W1 asks both. The census also holds
    every file that holds a creation site, whose per-file digest §4.8's rows carry (r17). `mainDigest`
    needs one input census that `keld migrate`'s analysis and `keld build`'s recompute both read
    (§4.8 rule 3), independently owned and approved by KEL-19, with **no new first-proof migrate
    write**. GH-497 M10 forbids generating `keld.build.ts`, printing "not generated: keld build is
    reserved (KELD-CLI-045)" (#1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:34@2044f22e768cbe689d64a50020ac88a1ed3f2424` and
    `docs/specs/gh497-first-proof-migration-output.md:73@2044f22e768cbe689d64a50020ac88a1ed3f2424`), so r14's recommendation that
    `keld migrate` write the list there is withdrawn (r15, 0monish 4431715705). At `457a9c3b`
    `keld build` is a reserved verb (`crates/keld-cli/src/verb.rs`), and neither a list schema nor a
    reader for such a file exists. Source impact: T-5 can test the digest function with a fixture list,
    but the real list, and with it every flagged window's release grants, waits on this; the Host
    half (T-3) and T-4 do not. Whichever list KEL-19 approves, it holds every declared preload and
    excludes only `keld.permissions.jsonc` (§4.8 rule 3), and that rule is not part of this
    question. *Options, each read-only and each working on a tree that holds only GH-497's three
    outputs:* (a) **Recommended:** KEL-19 defines the list in `keld build`'s own contract, from what such a tree
    already declares (the `entry` in `keld.config.ts`, `package.json`, the application's
    existing packaging declarations read as data): one owner, and a developer tree and a clean CI
    checkout agree, because a build's own output is not an input. (b) *Withdrawn in r17 (decision 7: no whole-tree
    hash):* the whole application root minus a fixed ignore list: it needs no KEL-19 field, but a previous build's output or a VCS
    directory enters the digest, so a clean checkout disagrees and the recompute refuses it. A later
    migration phase that wants `keld.build.ts` as the list needs a distinct owner-approved GH-497
    output and schema amendment, reversible-write gates and failing negative controls before it can
    be named as an input; this question does not ask for one. Also for this owner: a preload the app's bundler emits
    has no output bytes at migrate time, so `preload.digest` cannot name them until that flow is
    defined; until then such a window fails closed at AC-14. Its source files are inputs and stay in
    `mainDigest`; only the emitted file, which does not exist at migrate time, does not. A stale
    emitted file that does exist is read and hashed, and a clean checkout then disagrees: the
    exception opens no way past the digest. Source check:
    KEL-19's approved census names the list, T-5 calls it, and AC-39 is GREEN on it.

### Q-16: (endpoint codec codes; owner #1190 with the error-registry owner) — OPEN; blocks T-4, not T-0.

§4.4 rule 5 needs a closed set, and #1190 has none yet: "Existing canonical
    error-registry owner must allocate noncolliding `KELD-COMPAT-*` codes with fix text **before
    implementation**; this draft does **not** reserve a number or reuse COMPAT-001..009" (#1190
    `115af9ac` `docs/specs/gh544-endpoint-value-codec.md:235-238@115af9ac62365769ae84403c6108ee25ab575d88`). `KELD-COMPAT-010` to `012` are
    taken too at `457a9c3b` (`docs/engineering/keld-error-codes.md:859-871`). Source impact: AC-36, and
    the exact code in AC-34 and AC-37 (g), cannot run; T-0 to T-3 can. *Needed:* the numbers, and how
    Rust reads them. The codes and text live in the registry and #1190's TypeScript codec emits
    them, so `keld-wv` needs them in Rust without a second owner. *r17, [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 8:* the registry
    owner allocates three noncolliding codes with fixed text, and one **generated** Rust mapping from the canonical
    registry reaches the v2 decoder, with a drift test. r16's option (a), a mirrored constant, is withdrawn: root
    `AGENTS.md` requires one policy source. A raw `consumed` with an unregistered or non-endpoint code releases
    nothing and echoes no page text; a registered endpoint code forwards only the registry's bounded text and never
    impersonates a Host certainty proof. FACT: nothing generates Rust from `docs/engineering/keld-error-codes.md` today;
    its one reader is the KEL-35 test `crates/keld-cli/tests/error_registry.rs` (`REGISTRY_REL`, `:19` at
    `457a9c3b`), which checks that each entry is unique and complete and scans source trees for emitted codes, and no
    `build.rs` reads `docs/`. The pattern to reuse is KEL-98's `generate`/`check` drift oracle
    (`packages/@keld/kipc/scripts/echo-codegen.ts`, run by the `justfile`'s `js-fmt` and `js-fmt-check`;
    `docs/specs/kel98-echo-codegen.md`, "Freshness and compile-drift oracle"), which generates TypeScript from Rust;
    this one runs the other way, so it is a new generator whose owner is not named yet (UNKNOWN; the registry's
    CODEOWNERS entry, `@gyldlab/keld-maintainers`, is the first to ask). Its output must be excluded from the KEL-35
    emission scan, or a code that only the generated table names would count as emitted and the registry's check
    that each listed code is emitted would pass trivially; the real emitter stays #1190's TypeScript codec. *Also for
    the error-registry owner (r17, §10 B-9):* the code of §4.4's startup failure, which B-9's exhausted budget also
    raises; no registry entry covers it. T-4 and AC-36 stay blocked until the owner records the codes and the mapping.
    Source check: the registry lists the codes, and the generated mapping and its drift test are recorded on #1307. AC-36
    proves the rule at T-4 and cannot close this question, because T-4 blocks on it.

### Q-17: (response matrix; owner #540/#1095, 0monish) — OPEN; BLOCKS T-2 and T-3, and T-0 needs the answer; r17 applies the r16 review's decision 2.

*Disposition:* [#540 comment 6544878084](https://github.com/gyldlab/keld/issues/540#issuecomment-6544878084): "BLOCKED for T-2/T-3", a contract clarification
    request and "not a report of an executed KELD exploit". W1's recommended option (a), "accept step 3a as
    written", was **not** accepted: the reply says not to apply one "never reply to duplicates" rule to all
    message kinds, and asks GH540's owner to "Record an explicit response matrix by message kind and state".
    *Settled:* (1) a duplicate, stale, unknown or wrong-direction consumption receipt releases zero further
    credit, and `Released` acknowledges bounded handling, asserts nothing was freed and is not acknowledged;
    (2) one `Deliver` correlation has one terminal, the first wins, no second terminal or retry follows an
    unknown outcome, a retired link may close with no on-wire response, and physical charges stay until the
    owning work quiesces; (3) repeated listener registration is not a duplicate transport receipt; (4) no
    duplicate-reply suppression rule may land without its kind and state. The first three hold at #1122
    `d9211a96` (`docs/specs/gh540-compat-ipc.md:321-649@ffd6d16811d684305abd3c17fdbf5c868965ede1`); the fourth is the reply's own
    instruction. Prior documentation and CI checks are no end-to-end native PASS, and the draft and no-merge
    restrictions stay. Page-side suppression is split out: §10 Q-18.
    *Not decided:* a raw duplicate of a live renderer `message` or `request`. The reply speaks to
    `ReleaseConsumed`, `Deliver` and listeners and names neither form, so step 3a is neither accepted nor
    refused. Still open with it: the four readings of #1122 `d9211a96`, namely that `:603`'s "Bounded typed
    refusal" need not be a post, that `:190`'s "non-reusing" lets a refused or skipped number stay spent,
    that "one terminal per sequence" (§10 Q-1 decision) allows a `Spent` refusal after a finished number's
    terminal (moot in r17: no used number gets a refusal), and that `:165`'s exhaustion may be reached by one raw post and holds per form; and the
    consequence that a facade call lost because a raw post took its number (AC-38 (d)) sits outside Q-1 (d),
    under divergence 7.
    *r17, [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 2:* s3 is acceptable: "No second on-wire result", the live correlation kept, no second
    credit, a bounded internal diagnostic. s4 is **not** accepted as an unconditional reply: a refusal would use "the
    **same wire kind, document and number** as a possibly completed request", which nothing in CompatV2 tells apart, so s4
    now fails closed with no second reply "unless the #540 owner specifies and proves a distinct, unambiguous response rule
    that preserves the single terminal". W1 merges the two rows into s3, because with both silent they differ only in the
    diagnostic reason, and drops r15's busy-while-live capture rule, which existed only to keep a `Spent` refusal from
    colliding with a live number. The cost the review names stays a cost: "A same-realm raw page may starve its own
    facade". No honest path reaches a used number, because the bridge numbers past every result it saw; a raw post can,
    and the bridge then waits until a result for a higher number settles it as outcome-unknown, a `route-state` or the
    document's end (§4.3, divergence 7, AC-38 (f)); no success, replay or second clock hides it. The separate kinds stay
    separate (rows c3, r1–r3, d1, l1): a duplicate renderer `consumed` posts no ACK and frees no extra event credit; a live
    `ReleaseConsumed` CALL gets `Released` even for a nonmatching charge and frees nothing extra; `Deliver` has one
    canonical correlation terminal; listener registrations are not wire duplicates. AC-41: route D has one shared realm, so
    its Windows negatives are current versus other document, stale epoch, foreign frame and wrong direction, and AC-41 does
    not prove two-world isolation. Still for the #540 owner: the merged row s3, the open readings below, row s8's charge
    for a fence-proven role retirement, row d3's release at revocation against `:322`'s hold until quiescence, and §10
    B-9's two-post budget.
    *W1's proposal:* §4.4's response matrix, which is W1's until the #540 wire owner records it. It reuses
    the parser, correlation and ledger, and step 3a is its row s3 (r17), keyed by kind and state.
    *Options for row s3:* (a) **Recommended:** no post, as proposed: unchanged wire, no new code, no CONTROL
    post per duplicate, and the bridge's matcher stays one line. (b) Require a post, which decision 2 allows only if the #540 owner
    specifies and proves a distinct, unambiguous response rule that preserves the single terminal: the refusal of a live
    duplicate then needs a distinct registered code the bridge ignores, which adds a registry allocation, a
    bridge branch and a CONTROL post per duplicate. Until that owner does, r17 posts nothing for a used number. AC-38's zero-write,
    settlement and `recordBusy` observables for (b) and (c) hold under either option; their zero-post counts
    hold under (a) only.
    *Where the reply does not map onto route D:* (1) `ReleaseConsumed`, its item 1, is the Bun→Host CALL for the
    renderer→Bun ledger (`:321`), while its first test is about a delivery's `consumed`, a WebMessage form in
    the other direction. The rule that covers `consumed` is `:531-533`, inside the reply's own §4.8 link. The
    matrix keeps them apart (rows r1–r3, c1–c8). (2) "Wrong world credential" and "true recipient-world receipt" have no referent:
    route D has one realm and one page-readable nonce per document (§2, Q-1 (c)). The falsifier it cites,
    [comment 6392390082](https://github.com/gyldlab/keld/issues/540#issuecomment-6392390082), is a read-only
    request about a two-world macOS design it calls "proposed, still requiring GH540's explicit approval".
    AC-41 runs what can be meant here: another live document's valid nonce, a frame, a stale nonce and a
    wrong direction. That mapping is W1's and needs this owner's confirmation. (3) The gate names T-2 and T-3,
    but its three tests need `event` and the facade, which land in T4a and T4b (AC-40–AC-42): they cannot run
    before T-4. (4) The gate's "Q-1 scope decision" is GH-467's Q-1, not this section's Q-1, which stays RESOLVED.
    *Staging:* until this owner says otherwise, W1 reads the gate fail-closed: T-2 and T-3 do not merge until
    the matrix and §10 Q-18 are recorded and AC-40–AC-42 are GREEN, so T-2, T-3, T4a and T4b land as one stacked
    train. **Recommended instead,** and the r16 review's decision 2 now recommends it too, with its conditions: T-2 and T-3
    infrastructure with no enabled route-D grant merges only after its own AC-33, AC-35, AC-37 and AC-38 controls pass and the
    owners accept the corrected matrix; AC-40–AC-42 gate T-4 and any facade-enabled release; if the #540 owner keeps the
    stricter gate, the stacked T-2/T-3/T-4 train stands. Nothing is unblocked by a draft table, this spec's included. The
    reading is still the #540 owner's to record, and §10 Q-1's staging reading yields to it.
    Source impact: T-2 and T-3 cannot merge step 3a or claim acceptance. T-0's text, T-1 and §4.4's matrix as a
    proposal can proceed. Source owner: the #540 wire owner. *First action:* that owner records §4.4's matrix on
    #540, corrected as needed, and rules on the merged row s3, the open readings, rows s8 and d3, AC-41's mapping and the staging
    question. Source check: that record, and AC-33, AC-35, AC-36, AC-38, AC-40 and AC-41 GREEN under it.

### Q-18: (page-side call suppression; owner GH-467/GH-484, #1154/#1155, with KEL-142) — option (a) accepted by the r16 review, pending the GH-467/GH-484 security owner; blocks T-2 and T-3 under the #540 reply's gate until that owner records it, and T-0 needs the record.

*r17:* [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 5, accepts (a) "as an explicit route-D
    availability limitation, pending the GH467/GH484 security owner": Host admission cannot force a call the page never
    issues; Keld promises no delivery, no preload-world confidentiality and no genuine Host success from a page-local
    return value; AC-42 must still show no unauthorized Host effects, no Host-forged terminal, no replay, and bounded
    charge and retirement; this stays distinct from Q-17's posted raw duplicate; and it approves nothing about macOS Option
    A, route B, or B-1/KEL-142's separate Windows security amendment. The rest is r16's text. Split from Q-17 by that reply, which asks this
    owner to state "whether this deliberate page-side call suppression is an accepted availability limitation
    of the fixed four-method facade" or the first proof "requires a revised page-to-preload
    publication/delivery contract". *What:* a page-side wrapper or script can intercept a call before the
    preload receives it. The reply says this is not proof that Host authentication failed. *Why the two
    cases differ:* in AC-38 (d) the preload ran and the bridge posted, a raw post had taken the number, and the
    Host holds that post, so the loss is a sequence question (Q-17, divergence 7). Here the call never reaches
    the preload, no post exists and the Host sees nothing (AC-42, divergence 12). *Route-D facts:* page and
    preload share one realm, so no page-to-preload carrier exists to fail; the "four fixed page-callable
    methods" are GH-467's macOS Option A (#1154 `84fe903e` `docs/specs/gh467-contextbridge-ipcrenderer.md:164-756@5d73c949bb69ad788727a6f9ec2e63316cac696b`), and the
    reply's "no approved general raw-page native endpoint" is not route D's position, where a raw page reaches
    the Host through `chrome.webview.postMessage` by design and every call is authenticated there, under the
    separate amendment of B-1. *Options:* (a) **Recommended:** accept it as an availability limitation on
    route D. Divergence 12 stands, AC-42 proves zero unauthorized effects, no forged success, no replay and no
    unbounded credit, and the receipt puts deliberate suppression outside the first-proof availability claim.
    It costs one scoreboard entry and promises nothing new; a page that declines to call behaves the same on
    every engine, and the isolation route D gives up is already the proposal in B-2. (b) Require a revised
    page-to-preload contract: on WebView2 no supported API separates the worlds (§4.9), so this means route B
    behind a `debugger;` pause, which has no approved spec, plus GH-484/KEL-142 review of the carrier; a hostile
    page could still decline to call, so the limitation would narrow, not end. (c) A Host or preload watchdog
    for expected calls: rejected, because it would promise delivery of a call never issued, and a page can
    satisfy it. No option may promise delivery of a call never issued, add a privileged page-world handler or
    extend GH-467's Q-1 silently; any new carrier needs GH-484/KEL-142 review, GH-540 stays the sole
    transport and credit owner, and GH-542 and GH-552 keep native-document and exact-grant admission. Source impact: T-2 and T-3 stay blocked under the reply's gate; T4b's AC-42 can be
    written either way, and only its last receipt line depends on the answer. Source owner: GH-467/GH-484.
    *First action:* that owner records (a) or (b) on #484. Source check: the record, then AC-42 GREEN and the
    T-1 entry for divergence 12 under (a).
