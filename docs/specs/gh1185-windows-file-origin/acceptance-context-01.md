# GH-1185: Original acceptance context and gates (1/1)

Part of: [index](index.md)
Owns: Original lines 381–438; Original acceptance context and gates

## 3. Acceptance criteria: Original acceptance context and gates (1/1)

### 3. Acceptance criteria (binary, each becomes a test)

Each row's negative control (NC) changes exactly one rule. Counters: **page nonce** = the
outside sentinel's random nonce read from the page through CDP (independent of the Host);
**WRR log** = the Host's per-request record; **opener count** / **bytes read** = calls of
the one opener (§4.3) and bytes read through it, per URL; **signal log** = the facade's
ordered event list per `NavigationId`; **page oracle** = `location.href` and the document
body's nonce read through CDP after each navigation (independent of Host records); **eval
ledger** = the Host's per-correlation ledger. "Baseline 0" means the counter reads 0 across
the whole at-risk set; a row whose at-risk set is empty says **rule not exercised** and
counts for nothing. At-risk sets are split by the rule that decides the cell, so a cell the
parser refuses (opener count 0) is never counted as an opener success and vice versa.
Windows rows are **real-device only**; CI mocks, macOS and Linux are not substitutes.
**r13 gating:** a cell that needs the Host entry exemption or a Host-served credit for a Host
attempt runs in header-proven mode only (§4.6 rule 1, B18); a cell that expects a
page-initiated `file:` navigation to commit and receive an epoch (AC-6 for a page-initiated
`n`, AC-8 (b) for a `file:` target, the "proceeds" cells of (i) and (j)) is **blocked on B19**
— until Q27 passes, rule 2 cancels it at +0 and the cell reads blocked, never pass.
AC-12's hooks 1 and 2, (e)/NC6 and NC7 run on a **page-initiated same-URL `https:`** replacement
(an allowlisted fixture origin; remote documents are evaluable, §4.7 step 2), because a Host
attempt clears the pair and the WebView2 slot at its issue-time +1 (#1192 L110) and
page-initiated `file:` navigations are cancelled under B19. AC-8's NCs (c), (d) and (j′) are
device-level **rule not exercised** until Q27 (B19's cancel decides those links first); the
same single faults run as unit tests of the `keld-guard` navigation entrypoint (§7).
**r15 reachability.** Device cells issue Host attempts through the keld-wv entry point that
`HostLoad` uses (header-proven mode); only cells marked **[TARGET, B13]** need the
application's own facade call. AC-11's replacements and AC-12 (d)'s G-changes are Host attempts
or page-initiated navigations to an allowlisted `https:` fixture origin, and AC-12's NC3 runs on
the latter; AC-26 (iv)'s page-navigation release cell targets that origin, and AC-26 (v)–(vii)'s
documents are Host attempts (on an `in-root:**` allowlist for the non-entry ones once T4's
pre-check exists, r17 below) — a
page-initiated `file:` navigation is cancelled under B19 and changes no `G`. Pass-through cells
and their NCs (AC-3, AC-24, AC-26, AC-27 (ii)) run in the STA harness in `hso` mode: under `keld
dev` (`hsa`) every byte is read through handles beneath the root, so no pass-through observable
exists there. An observable that needs W1 (an epoch, an IPC round trip, `onLoss`) counts only
where W1 (#1307, B7) is implemented, and each NC that uses one also names an observable at its
own rule's owner.
**r17 staging (execution order T2 → T4 → T3, §6).** T2's cells run before T4's facade exists.
T2 scores attribution and commit at the **STA navigation audit** (a `profile-test-hooks` read of
the raw `NavigationStarting`, `ContentLoading` and `NavigationCompleted` records of T2's
handlers), never at T4's signal log. T2's Host attempts come from the keld-wv attempt entry
point T2 lands; rule 4's pre-check arrives in T4, so a T2 non-entry attempt is a harness call
production cannot make (T2's one production attempt is the schema-1 boot `Navigate`). A T2
page-initiated `https:` navigation runs under today's observer-only `NavigationStarting`
(`crates/keld-wv/src/webview2/mod.rs:2276-2297`); rule 2's allow check is T4's. T2's CSP cells (AC-2, AC-24 NC (4),
AC-25) use a `profile-test-hooks` per-cell header policy; the production baseline is T5's. A cell
a task's head cannot run reads **not implemented at this head**, never pass. The Bun facade exists
on Windows only once W2's T3 builds a `BrowserWindow` (B13), so until then T4's signal log is read
at the Host's outgoing signal records (`profile-test-hooks`), and the facade half of T3's and T4's
cells reads blocked. Every `profile-test-hooks` hook or seam in this spec is
`cfg(all(feature = "profile-test-hooks", debug_assertions))`, the class W2 D2 and D16 use, which
release packages never enable (`crates/keld-wv/Cargo.toml` L18–20); none is a product path.
**r18r policy and entry binding (B22).** Until B22 (a) and (b) are recorded no production path binds
a view's policy or a compat window's entry, so every cell from T4 on that names an allowlist, an
allowlisted origin or a compat window's entry (AC-1 (ii), AC-2 (ii), AC-7–AC-9, AC-11, AC-12, AC-15 (a),
AC-26 (iv)–(vii)) binds them at create through the harness, as §6 T4 states, and its PASS is no
evidence of a production source; AC-8 (o)'s third view binds neither.
