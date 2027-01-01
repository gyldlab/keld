# GH-1185: Original questions and unknowns (1/1)

Part of: [index](index.md)
Owns: Original lines 2687–2857; Original questions and unknowns

## 10. Open questions, blockers & unknowns: Original questions and unknowns (1/1)

**Open questions:**

### Q-1: (owner)

1. **Q1 (owner):** `Share::Served` = `READ | WRITE | DELETE` (recommended) or `READ | DELETE`,
   for **leaf** opens (Host-served responses, pass-through verification) only; the root pin never
   shares `DELETE` (A20).
### Q-2: (owner)

2. **Q2 (owner):** dev stage validated by the package grammar at `keld dev` time so R8/R9
   refusals surface before serving (recommended, with a diagnostic naming the path).
### Q-3: (`webContents` facade owners #539/#459, with the conformance owners #464/#567/#537)

3. **Q3 (`webContents` facade owners #539/#459, with the conformance owners #464/#567/#537):**
   Electron error texts for a sync throw and for a replacement; and which Electron major and
   platform the facade's oracle pins — #464/#567/#537 pin v44.4.5 (#537 records on macOS
   arm64), while §0's oracle source facts are v45.1.0. #1154 (the GH-467 contextBridge spec)
   does not own this surface.
   **Answered 2026-12-31** — agent decision under 0monish's delegated authority (author of #539,
   #459, #464, #567 and #537): the facade oracle pins v44.4.5, the conformance owners' pin, on
   Windows x64 for this lane. T-1 records both error texts from v44.4.5 cells and re-checks §0's
   v45.1.0 facts.
### Q-4: (#542/KEL-142)

4. **Q4 (#542/KEL-142):** `eval` destination signature on macOS now with a typed "not owned"
   refusal (recommended) or native completion semantics.
### Q-5: (P4) partly answered

5. **Q5 (P4) partly answered:** E9 (with the switch, `self.origin "file://"`) and E10 `hs` (no
   switch, `self.origin "null"`) showed `'self'` admitting same-directory `file:` scripts and an
   exact `file:` host-source blocking its script;
   cross-directory in-root `'self'` (AC-25 T2 cell) and the production baseline grammar remain
   open.
### Q-6: UNKNOWN

6. **Q6 UNKNOWN:** whether `keld dev` stages pass `validate_windows_package_paths` today and
   how `keld dev` reports a reparse component (OneDrive/dedup/WOF roots).
### Q-7: (P2) UNKNOWN

7. **Q7 (P2) UNKNOWN:** `IsErrorPage` for a Host `403`, `404`, `413` or `503` top-level response; DOCUMENT WRR
   count per pending window with the different-URI iframe cell and AC-6's (c′)/(d′) mutants; 30 loads.
### Q-8: UNKNOWN

8. **Q8 UNKNOWN:** media `Range` requests under `file://` (AC-23).
### Q-9: DECIDED, values provisional (r17, §4.5)

9. **Q9 DECIDED, values provisional (r17, §4.5):** W3's own file cap, reserved budget, in-flight
   cap and worker count, independent of any package member bound (`keld-pack` admits 8 GiB − 1).
   T2's AC-31 measures the peaks and fixes the values; whether `keld-pack` should also warn at
   package time for an over-cap Host-served file stays with its owner.
### Q-10: (P3)

10. **Q10 (P3):** Electron emission for script `history.back()`/`location.reload()`;
    `NavigationKind` census; `history.length`; form `POST`.
### Q-11: UNKNOWN

11. **Q11 UNKNOWN:** CSP-flag honoring cannot be self-tested (crdtp ignores unknown fields);
    enterprise DevTools/CDP policy effects on `CallDevToolsProtocolMethod`.
### Q-12: UNKNOWN

12. **Q12 UNKNOWN:** 8.3 generation state of the qualification volumes (E9's volume had no 8.3
    names, so 8.3 alias resolution was not exercised), and a short name set without `~` (§4.4's
    table). The case-sensitive directory check is decided (r17, §4.4, AC-30); its read on a set
    flag, on inheritance, on ReFS and after a set on a pinned root stay UNKNOWN until AC-30 (E16 never read a 1).
### Q-13: (P5)

13. **Q13 (P5):** one executed Electron 44 receipt that `onHeadersReceived` fires for `file://`.
### Q-14: UNKNOWN

14. **Q14 UNKNOWN:** relative order of CDP `executionContextCreated` and WebView2
    `ContentLoading` for the same document (two clocks, §4.7 step 1); 30 loads, both orders
    recorded; the `(G, ctx)` binding tolerates either, the receipt reports the census.
### Q-15: (codec owner, with B3)

15. **Q15 (codec owner, with B3):** the decoder from CDP's deep-serialized form to the #1190
    decoded domain lives in the facade; which departures from V4/V6 are accepted for eval
    results — own enumerable getters **run** (V8 L222/L257), symbol-keyed and
    non-enumerable keys silently dropped, cycles/aliases represented, type-only kinds
    (typed arrays, `ArrayBuffer`, `Error` fields) — and which are typed refusals; the
    `maxDepth` value (default `kMaxInt`, `v8-runtime-agent-impl.cc` L301).
    Answered 2026-12-31 by §10 B3 decisions 1–5.
### Q-16: (KEL-75/KEL-143 owner)

16. **Q16 (KEL-75/KEL-143 owner):** confirm that role retirement already retires eval
    correlations keyed on `RoleGeneration` (AC-11 iii) so W3 adds no second role-axis guard;
    until confirmed AC-11 NC(4) is pre-declared "rule not exercised". KEL-143 is titled macOS
    ("macOS: preserve renderer and guarded API across Bun generation recovery", Linear,
    2026-10-30); Windows recovery exists at the pin as the harness
    `crates/keld-host/tests/no_flag/windows/recovery.rs`, so the answer must cover Windows.
### Q-17: (keld-guard, with B12)

17. **Q17 (keld-guard, with B12):** the exported component equality is `CompareStringOrdinal`
    ignore-case over NFC components; whether it diverges from NTFS's per-volume `$UpCase`
    table for any admitted spelling is INFERRED-equal and is a golden (AC-5) + device cell
    (AC-8 j: `INDEX.HTML`, `index%2Ehtml`, a Turkish dotless-i spelling, decided identically
    by W3's allow match and W1's eligibility; NC j′ byte-compares in one consumer → RED)
    rather than a claim.
### Q-18: (P6) INFERRED

18. **Q18 (P6) INFERRED:** the create-time CSP-flag probe (`<meta>` `script-src 'none'` injected
    into the initial `about:blank`, then `eval('1')` with the flag false must throw); if it works
    on the device it becomes part of AC-13 and Q11's residual shrinks to runtimes that ignore
    the meta policy on `about:blank`.
### Q-19: resolved by measurement (E10)

19. **Q19 resolved by measurement (E10):** `--allow-file-access-from-files` did **not** grant
    `http(s)` universal access, but it is a containment escape through workers (A22), so Keld
    sets no browser switch.
### Q-20: (#1187)

20. **Q20 (#1187):** whether every Keld Strict role on Windows is AppContainer/LPAC-equivalent
    for the DOS-device namespace (E9: AppContainer and LPAC `DefineDosDeviceW` →
    `ERROR_ACCESS_DENIED`; a medium-IL same-user child succeeds). If not, the per-request
    `QueryDosDeviceW` check (§4.5, q1) becomes required with a measured cost.
### Q-21: RESOLVED (E13, A22).

21. **Q21 RESOLVED (E13, A22).** Microsoft's loader reference (S1, retrieved 2026-10-30) lists the
    overriding variables `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER`, `WEBVIEW2_USER_DATA_FOLDER`,
    `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, `WEBVIEW2_CHANNEL_SEARCH_KIND`,
    `WEBVIEW2_RELEASE_CHANNELS`, and the registry keys of rule (3); the device confirms
    `USER_DATA_FOLDER` silently wins over the options and `BROWSER_EXECUTABLE_FOLDER` runs a
    copied runtime (a missing folder fails `0x80070002`, no fallback). Not overrides:
    `WEBVIEW2_WAIT_FOR_SCRIPT_DEBUGGER`, `WEBVIEW2_DEFAULT_BACKGROUND_COLOR` and, outside the
    prefix, `COREWEBVIEW2_MAX_INSTANCES`; `WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER` exposes WebViews to
    other processes together with the arguments variable (Microsoft warning). A string census of
    the loader and runtime DLLs finds further names of unknown effect (`WEBVIEW2_USE_EDGE_VIEW`,
    hosting-mode and game-bar names), so the environment refusal and launcher removal keep the
    **whole prefix** in any letter case, found by enumeration (fail closed, §4.5 r16); the policy
    rule is rule (3).
### Q-22: UNKNOWN (§4.6 rule 1, r11; widened r13)

22. **Q22 UNKNOWN (§4.6 rule 1, r11; widened r13):** (a) whether a `file:` navigation issued
    with `NavigateWithWebResourceRequest` exposes a Host-set custom header in
    `NavigationStarting`'s `RequestHeaders`, and none for a page `location.assign` to the same
    URI; (b) whether that header reaches the `WebResourceRequested` request headers of the same
    navigation's DOCUMENT request and never a frame's (§4.4 credit, B19); (c) the
    `NavigationKind`, `history.length`, generation change and later `onLoss` recovery of a header
    navigation to the committed URI used as `reload()`, compared with `Reload()` (AC-8 m); and
    whether CDP `Page.navigate` (which returns `loaderId`) raises WebView2's
    `NavigationStarting`. T2 device cells with at-risk counts; until (a) and (b) pass, rule 1 (ii)
    governs (B18, B19); until (c) passes, `reload()` of a `file:` document is refused.
### Q-23: UNKNOWN (§4.7 step 1, r11)

23. **Q23 UNKNOWN (§4.7 step 1, r11):** whether CDP always emits a main-frame document's
    `Page.frameNavigated` before that document's default `executionContextCreated`, including
    under delayed events and back/forward-cache restores. A census with an at-risk count above
    0, including old-renderer events after a cross-process navigation; if refuted, eval binding
    is withheld until a proven correlation replaces it (B17). r13 adds the **lag premise**: no
    main-frame `frameNavigated` of an earlier commit reaches the STA after a later navigation's
    `NavigationStarting` handler returned (§4.7 step 1 (b)); same census, same consequence.
### Q-24: MEASURED, not guaranteed (§4.3 ownership, r12; probe E15, note 268 §4.zzzzzzz at

24. **Q24 MEASURED, not guaranteed (§4.3 ownership, r12; probe E15, note 268 §4.zzzzzzz at
    `0monish/keld-research@c1d15a2`, run `gh1185-q24-wrr-order-2026-10-30`, sub-bundle `q24/`;
    unmerged like every run in PR #38, B9; 2026-10-30):**
    the STA order of a new document's first subresource `WebResourceRequested` against that
    document's `ContentLoading`. Microsoft documents only that `ContentLoading` "triggers before
    any content is loaded" (`ICoreWebView2::add_ContentLoading`), not the WRR order. FACT
    (WebView2 156.0.4314.50, Windows 10.0.26300.9711, one host; Host-served `file:` documents
    with classic script, stylesheet, preload and image subresources in a 1 MiB document):
    0 of 25,440 at-risk subresource WRRs were handled before their own document's
    `ContentLoading`, across link, `location.assign`, Host `Navigate`, reload, history
    (0 BFCache restores), interrupted and iframe navigations, and 0 of 12,840 more under a
    busy STA (8 ms and 50 ms stalls) and a posted-retirement control; the document's own WRR
    preceded `ContentLoading` in every navigation (the detector's positive control). The first
    subresource WRR of a fresh webview's first document followed `ContentLoading` by as little
    as 65 µs (median 116 µs, n = 32), so a retirement deferred to a later STA turn released
    14 of 14 such holds early under the old "generation at the WRR" key (rename-over
    succeeded, replacement delivered 9 times) and 0 of 21 under the next-generation key.
    AC-26 (vi) forced the adverse order: old key released 90/90 and delivered the replacement
    90/90; next-generation key held 90/90 (rename refused, error 5) and delivered the verified
    bytes 90/90. The design does not depend on the order; zero natural inversions is a sampled
    observation on one runtime, not an ordering guarantee, and fetch/XHR/module/`@import`
    subresources were not sampled. T2 repeats the census on the shipped runtime.
### Q-25: RESOLVED (#1192/#540 owner, 2026-10-30, [#1192 6530111661](https://github.com/gyldlab/keld/pull/1192#issuecomment-6530111661))

25. **Q25 RESOLVED (#1192/#540 owner, 2026-10-30, [#1192 6530111661](https://github.com/gyldlab/keld/pull/1192#issuecomment-6530111661)):**
    conditional yes. The original authenticated Bun caller may observe a G₁ result after G₂
    commits only if the result crossed the final authenticated Host→Bun transport handoff
    before G₁'s revocation and before that role retired; the STA's `Pending → Delivered` mark
    is not that handoff. §4.7 step 4 and AC-11 (v)–(viii) are revised (r14); the exact admission
    is B21. The decision approves the policy, not this spec or an implementation. r16: the
    owner's follow-up B21 decisions 1–5 are recorded at [#1311 6532409232](https://github.com/gyldlab/keld/pull/1311#issuecomment-6532409232)
    and applied in §4.7 step 4.
### Q-26: UNKNOWN (§4.6 rule 1 (ii), r13)

26. **Q26 UNKNOWN (§4.6 rule 1 (ii), r13):** causal attribution without the header. Candidates,
    not adopted: (1) a Host-created webview that has never committed a document has no principal
    that can raise a top-level `NavigationStarting` (premise INFERRED; windows adopted from
    `NewWindowRequested` have an opener and are excluded; an external file drop is a user
    navigation the premise must also exclude); (2) quiesce-then-load: the Host first commits a
    script-free `NavigateToString` document carrying a nonce and then issues its attempt from it
    (premises UNKNOWN: that `NavigationStarting.Uri` carries the `NavigateToString` content, that
    page script cannot navigate the top level to it, and that a script-free document raises no
    navigation; cost: one extra navigation and history entry per attempt). Adopting either needs
    a spec revision with device cells and an AC-8 (l)-style RED mutant. Owner: W3 implementer.
### Q-27: UNKNOWN (§4.4, r13; B19)

27. **Q27 UNKNOWN (§4.4, r13; B19):** navigation-specific credit for page-initiated `file:`
    navigations. Candidates: (1) child-frame exclusivity — credit `n` only if exactly one
    parsed-equal DOCUMENT WRR arrived between `NavigationStarting(n)` and `ContentLoading(n)` and
    no child-frame `NavigationStarting` (`add_FrameNavigationStarting`, `bindings.rs` L1824) with a
    parsed-equal URI was raised in that window (premises UNKNOWN: every child-frame document,
    `<object>`/`<embed>` included, raises it, and it reaches the STA before its own DOCUMENT WRR
    and before `ContentLoading(n)`; a top-level request that raises no WRR defeats the count);
    (2) a per-response Host nonce header on DOCUMENT responses observed by CDP
    `Network.responseReceived` for the main frame (UNKNOWN whether CDP sees WRR-substituted
    `file:` responses; the `Network` domain's cost is unmeasured, cf. B14). Check: device cells
    with at-risk counts and AC-6 (d) RED under the candidate's mutant. Owner: W3 implementer.
### Q-28: UNKNOWN (§4.5 rule (3), r13e; B20)

28. **Q28 UNKNOWN (§4.5 rule (3), r13e; B20):** what the allowed-writer rule cannot express. (a)
    That the folder checked is the folder the loader uses: how the Host learns the selected folder,
    and whether passing it as `browserExecutableFolder` binds the loader against a policy value
    (precedence UNKNOWN). (b) Strict roles that are not AppContainer/LPAC (#1187, Q20) and run
    under the launching user's SID: they fall in the same-user residual unless #1187 gives them a
    distinct SID. (c) Code the runtime loads from outside its tree (system DLLs are out of scope;
    anything else UNKNOWN). (d) The files the cost fallback leaves unchecked. (e) Whether the
    runtime's selection or update logic enumerates a parent folder or probes names that do not yet
    exist, which sets the ancestor boundary of rule (3) (r13g). Device cells with
    at-risk counts. Owner: W3 implementer with the KEL-66 and #1187 owners, before T2 merges.
### Q-29: UNKNOWN (§4.5 residual 5, r17)

29. **Q29 UNKNOWN (§4.5 residual 5, r17):** how long WebView2 keeps a response stream after
    `Complete`, and whether unread bodies keep it alive. Gate, before T2 merges: in AC-31 (vii) the
    Host's private bytes peak stays below its idle value + the budget + one file cap. If it does
    not, T2 does not merge until the reservation lasts to the stream's final release (a
    release-notifying `IStream` wrapper around the memory stream: a new COM implementation under
    the unsafe gate and B10, still no streaming) or the owner records a written bound. Owner: W3
    implementer.
### Q-30: UNKNOWN (§4.11, r17)

30. **Q30 UNKNOWN (§4.11, r17):** the Host cannot bound a CDP reply before WebView2 hands it the
    string; `maxDepth` bounds depth, not width, and B3's byte bound applies after receipt. T3
    measures a wide page value under AC-14 and reports Host private bytes; a page-reachable peak
    over the budget of §4.5 goes to the codec and #540 owners (B3). Owner: W3 implementer.
