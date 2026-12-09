# GH-1184 acceptance criteria group 6

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-15 through AC-19

## 3. Acceptance criteria: source rows 16 to 18

### AC-15: Classifier gate
- **Given:** `keld migrate` over fixtures F-A..F-Z (§4.8). Every single-rule fixture
- **When:** forwards all other arguments by rest/spread, so exactly one rule can flag it
- **Then:** F-B, F-B-1, F-B-2 and F-O not flagged; every other fixture flagged, and the recorded `verdict.flags` names **only** the rule its row names; F-G1 flagged although representation-only (conservative; branch and delete); F-G (the combined draw.io shape) carries three flags.
- **Negative control:**
  - **Single fault:**
    - Each mutant removes one rule: ignore every conditional on the path
    - (F-D stays flagged, because its first argument is not forwarded by identity, and F-G1 by its delete); count only page-input-dependent branches (the r12 rule)
    - , and F-A stays flagged; count only a conditional that encloses the sink
    - , and F-A and F-R stay flagged; count only statement conditionals
    - stop at the exposure's own body
    - judge each sink call alone
    - leave a sink with no exposure path out of the rule
    - ignore deferred paths
    - ignore `try`/`catch`
    - ignore loops
    - ignore selective exposure
    - accept any argument expression as forwarded by identity
    - treat a page-derived channel as pass-through
    - treat omitted or truncated arguments as pass-through (the inverted former mutant)
    - ignore constant arguments
    - ignore writes, deletes and mutating calls on page-input values
    - ignore inbound values (rule (b))
    - count only filters that read the inbound value
    - flag only non-literal `process.argv` reads
    - treat dynamic `require`/`eval` as resolvable
    - let the analyzer "prove" F-G1 representation-only by pattern
    - (conservatism falsifier); F-G stays flagged under every single mutant. Over-flag falsifier: flag every outbound sink call
    - (F-B-2 makes no outbound sink call). keep a branch the analyzer folded as a live condition
  - **At-risk precondition:**
    - Run the §4.8 F-A, F-R, F-S and F-Z fixtures.
    - Run the §4.8 F-R, F-S and F-Z fixtures.
    - Run the §4.8 F-S fixture.
    - Run the §4.8 F-Z fixture.
    - Run the §4.8 F-Z1 fixture.
    - Run the §4.8 F-Z2 fixture.
    - Run the §4.8 F-Z3 fixture.
    - Run the §4.8 F-T and F-Y fixtures.
    - Run the §4.8 F-U fixture.
    - Run the §4.8 F-V fixture.
    - Run the §4.8 F-W fixture.
    - Run the §4.8 F-D fixture.
    - Run the §4.8 F-P fixture.
    - Run the §4.8 F-C and F-J fixtures.
    - Run the §4.8 F-H fixture.
    - Run the §4.8 F-I and F-Q fixtures.
    - Run the §4.8 F-F, F-K, F-L and F-X fixtures.
    - Run the §4.8 F-X fixture.
    - Run the §4.8 F-M fixture.
    - Run the §4.8 F-E fixture.
    - Run the §4.8 F-G1 conservative-classification fixture.
    - Run the §4.8 F-B and F-B-1 unflagged controls.
    - Run the §4.8 F-O unflagged control.
  - **Expected RED:**
    - F-A, F-R, F-S and F-Z pass → → RED
    - F-R, F-S and F-Z pass → → RED
    - F-S passes → → RED
    - F-Z passes → → RED
    - F-Z1 passes → → RED
    - F-Z2 passes → → RED
    - F-Z3 passes → → RED
    - F-T and F-Y pass → → RED
    - F-U passes → → RED
    - F-V passes → → RED
    - F-W passes → → RED
    - F-D passes → → RED
    - F-P passes → → RED
    - F-C, F-J pass → → RED
    - F-H passes → → RED
    - F-I, F-Q pass → → RED
    - F-F, F-K, F-L, F-X pass → → RED
    - F-X passes → → RED
    - F-M passes → → RED
    - F-E passes → → RED
    - F-G1 passes silently → → RED
    - F-B and F-B-1 flagged → → RED
    - F-O flagged → → RED Source note: .

### AC-19: Verdict and attestation binding
- **Given:** Window W's `preload.digest` is d₁ and the recorded `verdict.flags` is non-empty; the manifest holds (i) no attestation, (ii) an attestation bound to d₂ ≠ d₁, (iii) an attestation bound to d₁; separately, each with (iii)'s matching attestation so that one fault decides, (iv) `preload.verdict` is absent, (v) `channels` lists `el:x` not
  in `verdict.reachableSinks`, (vi) `verdict.digest` is d₀ ≠ d₁ (the developer edited the preload and hand-updated `preload.digest` and the attestation without re-running `keld migrate`), and (vii) `preload.digest == verdict.digest == d₁` but the recorded flags or sinks are stale (hand-edited, or produced by an older classifier). Every verdict
  and attestation in these cases carries the same `mainDigest`; that branch is AC-32's
- **When:** The Host loads W for (i)–(vi); for (vii), a release build evaluates the recorded verdict.
- **Then:** (i), (ii), (iv), (vi): the Host loads W with `channels: []` and a typed error whose fix says re-run `keld migrate` (and, for (i)/(ii), attest digest d₁); (iii): W loads with exactly the §4.8 **Grants** intersection; (v): W's grants are rejected (`KELD-GUARD005`-class), not filtered; (vii): a release build re-runs the classifier on the
  admitted bytes, finds a different verdict and refuses to package W with a typed error.
- **Negative control:**
  - **Single fault:**
    - Accept an attestation by file path or window key instead of digest
    - . skip the ⊆-reachable-sinks check
    - . treat a missing verdict as "no flags"
    - . skip the `verdict.digest == preload.digest` check
    - . skip the release recompute
  - **At-risk precondition:**
    - Exercise manifest case (ii).
    - Exercise manifest case (v) with the matching attestation.
    - Exercise manifest case (iv) with the matching attestation.
    - Exercise manifest case (vi) with the matching attestation.
    - Exercise release-build case (vii).
  - **Expected RED:**
    - case (ii) loads → → RED
    - case (v) grants `el:x` → → RED
    - case (iv) passes the verdict-presence check, counted there (its typed re-run-`keld migrate` refusal is absent; with an empty default `reachableSinks` the ⊆ check rejects the grants instead) → → RED
    - case (vi) loads stale grants → → RED
    - case (vii) is packaged → → RED Source note: .

### AC-16: Same-document stability
- **Given:** The document has a pending granted call.
- **When:** Exercise `pushState` to `?route=2#frag`, `replaceState` to `?route=3`, a hash change (`SourceChanged` with `IsNewDocument == FALSE`, source probe v2 3/3), and cancelled provisional navigation.
- **Then:** Epoch and generation unchanged; a pending granted call completes once; a new granted call after each change is admitted (its `Source` now carries the new query/fragment).
- **Negative control:**
  - **Single fault:**
    - Rotate the epoch on `SourceChanged(IsNewDocument == FALSE)`
  - **At-risk precondition:**
    - The pending-call fixture exercises a same-document SourceChanged event.
  - **Expected RED:**
    - the pending call is refused → → RED Source note: .
