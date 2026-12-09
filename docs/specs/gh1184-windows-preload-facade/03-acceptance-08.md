# GH-1184 acceptance criteria group 8

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-23 through AC-25

## 3. Acceptance criteria: source rows 22 to 24

### AC-23: Isolation is never reported
- **Given:** (a) A fixture preload with the `probe` exposure. (b) Fixture F-O (§4.8) exposes a privileged API only when `process.contextIsolated` is truthy and a limited one otherwise.
- **When:** (a) The fixture preload records `process.contextIsolated` and calls `contextBridge.exposeInMainWorld('probe', { isolated: process.contextIsolated })`. (b) Run `keld migrate` over F-O.
- **Then:** (a) The first inline page script reads `window.probe.isolated === false`; the exposure succeeded (route-D divergence: in Electron, `exposeInMainWorld` throws when `contextIsolated` is false — §4.2). (b) `verdict.reachableSinks` is `["el:pub"]`: `process.contextIsolated` is constant-folded to `false`, so only the branch the application
  actually takes is counted; the report lists every preload read of `process.contextIsolated`, and an aliased or computed read is flagged under rule 2(d).
- **Negative control:**
  - **Single fault:**
    - (a) Report `true` (the former Q-3 recommendation)
    - (b) Count sinks from both branches
  - **At-risk precondition:**
    - Case (a): first-inline probe observes the preload's isolation report.
    - Case (b): F-O exercises the constant-folded branch selection.
  - **Expected RED:**
    - the probe reads `true` → RED
    - `verdict.reachableSinks` gains `el:priv` (and, with `ipcMain.on('priv')` registered, `el:priv` is granted) although the application chose the limited API → RED

### AC-24: In-flight hold (state machine)
- **Given:** Pure Rust test of the Host→renderer delivery state machine with a stub engine (its `Navigate` record counts every Host navigation call, W3's header navigation included; the stub clock reaches `NAV_TERMINAL_BOUND` only in cases (10), (12) and (13)); cases (14) and (15) also drive W2's real barrier (`ProfileReleaseWait`; its `webview2` module is
  Windows-only, `crates/keld-wv/src/lib.rs:104-105`).
- **When:** Drive the documented cases: (1) `NavigationStarting(n)` → reply due → `ContentLoading(n)`; (2) `NavigationStarting(n)` with `Cancel` → reply
  due → `ContentLoading(n)` (E5 trigger b shape) → `NavigationCompleted(n, IsSuccess = FALSE)`; (3) `NavigationStarting(n)` → reply due → `NavigationCompleted(n, IsSuccess = FALSE)` with no `ContentLoading(n)`; (4) `NavigationStarting(n₁)` → `NavigationStarting(n₂)` → reply due → `NavigationCompleted(n₁, IsSuccess = FALSE)` →
  `ContentLoading(n₂)`, then a reply due for the new epoch; (5) `NavigationStarting(n)` → reply due → `SourceChanged(IsNewDocument = TRUE)` → `NavigationCompleted(n, IsSuccess = TRUE)` with no `ContentLoading(n)`; (6) `NavigationStarting(n)` → reply due → `SourceChanged(IsNewDocument = FALSE)` (an unrelated `pushState`) → `NavigationCompleted(n, IsSuccess = TRUE)`
  with no `ContentLoading(n)`; (7) `NavigationStarting(n)` → reply due → `SourceChanged(IsNewDocument = TRUE)` → `SourceChanged(IsNewDocument = FALSE)` → `NavigationCompleted(n, IsSuccess = TRUE)` with no `ContentLoading(n)`; (8) `NavigationStarting(n)` → reply due → `NavigationCompleted(n, IsSuccess = TRUE)` with no
  `SourceChanged` and no `ContentLoading(n)` (a same-URL restore shape); (9) `NavigationStarting(n₁)` → `NavigationStarting(n₂)` → reply due → `SourceChanged(IsNewDocument = TRUE)` → `NavigationCompleted(n₁, IsSuccess = FALSE)` → `ContentLoading(n₂)`; (10) `NavigationStarting(n)` → reply due → no terminal event until `NAV_TERMINAL_BOUND` (stub
  clock) → `NavigationStarting(n₂)` → `ContentLoading(n₂)` → reply due for the new epoch; (11) `NavigationStarting(n)` → reply due → `ProcessFailed(RENDER_PROCESS_EXITED)` → `NavigationStarting(n₂)` → `ContentLoading(n₂)` → reply due; (12) `NavigationStarting(n₁)` → `NavigationStarting(n₂)` → `ContentLoading(n₂)` → reply due for the new epoch →
  no terminal event for `n₁` until the bound; (13) `NavigationStarting(n)` → bound → `NavigationStarting(n₂)` → `ContentLoading(n₂)` → reply due → late `ContentLoading(n)` → a second reply due for n₂'s epoch; (14) `NavigationStarting(n)` → reply due → `ProcessFailed(BROWSER_PROCESS_EXITED)`; (15) `NavigationStarting(n)` → reply due →
  `ProcessFailed(BROWSER_PROCESS_EXITED)` for the bound browser → a `CreateWindow` (once the fault is latched W2 answers it `WindowBuildFailed { Webview }` without a build while a `releasing` entry holds the loop open, and otherwise the loop ends with it never built or answered, #1280 AC-21 NC 4 (j) at `421b0125`; under the receipt-only mutant below
  it builds and its controller reports a new browser pid) → late abnormal `BrowserProcessExited` receipt for the old pid
- **Then:** (1), (2), (4): the stub engine receives **no** post for the old epoch; the old epoch is revoked; in (4) the reply for the new epoch is delivered exactly once (liveness). (3), (6): the held reply is released once to the unchanged document, after the pending set is empty. (5), (7), (8): treated as a document change — revoke,
  FailedClosed, `onLoss`; no held reply released. (9): `n₁`'s completion is **not** a document change (the signal is attributed to `n₂`); no FailedClosed or `onLoss` from `n₁`; `ContentLoading(n₂)` revokes the old epoch; the stub receives no old-epoch post. (10): at the bound the stub records `Stop()`, the old epoch is revoked, the held reply
  discarded (0 stale posts), the document FailedClosed with `onLoss` count 0; after `ContentLoading(n₂)` the new epoch's reply is delivered exactly once. (11): at `ProcessFailed` no `Stop()` is recorded; the old epoch is revoked, the held reply discarded (0 stale posts) and the document FailedClosed with `onLoss` count 1; after
  `ContentLoading(n₂)` the new epoch's reply is delivered exactly once. (12): 0 posts to the old epoch; at the bound the new epoch is revoked, its held reply discarded and the document FailedClosed with `onLoss` count 0 — the stated cost of §4.4 rule 2 (iii). (13): the first reply is delivered once; at the late `ContentLoading(n)` the new epoch
  is revoked, and the second reply, stamped with it, is never posted. (14): no `Stop()`, `Navigate` or `Reload` is recorded; the epoch is revoked, the held reply discarded (0 stale posts), `onLoss` count 0, and the barrier latches `AbnormalExit` at the first `poll` after the `ProcessFailed`, whose handler queues an abnormal receipt (#1280 D-8 (r16, `be9e9e56`), its
  AC-21 NC 4 (j)), not at the later `BrowserProcessExited` receipt: session end = 1. (15): session end = 1 from the `ProcessFailed`; the barrier's binding never moves to the new pid (no rebind; the `CreateWindow`'s answer is W2's); the late old-pid receipt changes nothing; 0 posts.
- **Negative control:**
  - **Single fault:**
    - Remove the hold
    - Start the hold only for navigations the policy allowed
    - End the hold at the first completion
    - Release held posts on any completion without `ContentLoading`
    - Release whenever a `SourceChanged(IsNewDocument = FALSE)` arrived, ignoring `IsNewDocument = TRUE` (the r4 rule)
    - Release unless a `SourceChanged(IsNewDocument = TRUE)` arrived (the r5 rule)
    - Count every new-document signal since `NavigationStarting(n₁)` regardless of attribution (the r6 rule)
    - Remove the bound
    - Ignore `ProcessFailed`
    - Apply `onLoss` at the bound
    - Let `ContentLoading(n₂)` end older pending navigations (supersession)
    - Drop the expired `NavigationId` at the bound and ignore a `ContentLoading` for a navigation not pending
    - Treat `BROWSER_PROCESS_EXITED` like `RENDER_PROCESS_EXITED` (the r9 rule)
    - End the session only on a pid-matched abnormal `BrowserProcessExited` receipt (the #1280 D-8 (3) rule at `95594e88`; a fault in W2's barrier, whose own control is #1280 AC-21 NC 4 (j) in r16, run here as an integration check)
  - **At-risk precondition:**
    - Case (1): the reply is due after `NavigationStarting(n)` and before `ContentLoading(n)`.
    - Case (2): the pending navigation is cancelled but its terminal sequence is still pending.
    - Case (4): two navigations overlap and the first completes.
    - Case (5): completion follows a new-document SourceChanged without ContentLoading.
    - Case (7): the true and false SourceChanged events precede completion.
    - Case (8): completion has neither SourceChanged nor ContentLoading.
    - Case (9): the overlapping navigations exercise signal attribution.
    - Case (10): the stub clock reaches the terminal bound.
    - Case (11): the renderer process failure interrupts the pending navigation.
    - Case (10): the terminal-bound fixture counts onLoss separately.
    - Case (12): the successor commits before the earlier navigation terminates.
    - Case (13): a late ContentLoading follows the expiry and successor commit.
    - Case (14): browser failure drives W2's real barrier.
    - Case (15): browser failure precedes a CreateWindow and the late exit receipt.
  - **Expected RED:**
    - the stub receives the old-epoch post between `NavigationStarting` and `ContentLoading` in (1) → RED
    - (2) emits the post → RED
    - (4) emits the old-epoch post after `NavigationCompleted(n₁)` → RED
    - (5) emits the post → RED
    - (7) releases the held reply to the new document → RED
    - (8) releases the held reply on a completion that raised no `SourceChanged` → RED
    - (9) raises FailedClosed and `onLoss` for a window whose successor commits → RED
    - (10) keeps the set non-empty after the stub clock passes `NAV_TERMINAL_BOUND` and the new epoch's reply is never delivered → RED
    - (11) the same → RED
    - (10)'s `onLoss` count is 1 → RED
    - (12) delivers the new epoch's reply before the bound → RED
    - (13) posts the second reply, stamped with the new epoch, after the late `ContentLoading(n)` → RED
    - (14) records a `Navigate` on the closed controller and `onLoss` count 1 → RED
    - in (15) the `CreateWindow` builds and rebinds to the new pid, the old receipt is foreign and session end stays 0 → RED

### AC-25: Which documents get the app preload and an epoch
- **Given:** Admitted root `D:/Keld Test/Ünï/`, entry `index.html`, allowlist `in-root:**` plus one remote `https://` scope.
- **When:** The application's `loadURL` (a Host attempt, admissible for the entry's components whatever the spelling, §4.6 item 6) loads (a) the entry `file:///D:/Keld%20Test/%C3%9Cn%C3%AF/index.html`, (b) `…/index%2Ehtml`, (c)
  `…/INDEX.HTML` and (d) the non-ASCII case variant `file:///D:/Keld%20Test/%C3%BCn%C3%AF/index.html`; the page then navigates top-level to (e) another in-root page `…/page2.html`, (f) a missing in-root file (Host `404`), (g) the allowlisted remote document and (h) an in-root junction (Host `403`). (e), (f) and (h) are page-initiated `file:` targets, which W3
  cancels at +0 until its #1311 Q-27 (#1311 B-19): those cells read blocked, never pass, until then. Separately, (i) the application's `loadURL` of the entry while W3's #1311 AC-31 barriers hold the Host-served budget full (Host `503`), and a second run in which `onLoss: reload-entry` recovers a lost document into that full budget. Each document's first inline
  script records whether the preload's exposed keys exist (AC-1's oracle)
- **Then:** Each cell records the committed `Uri`/`Source` bytes, `location.protocol`, the first-inline result and the Host's `bound`-post counter. T-2 runs the epoch, `onLoss` and pure-Rust cells; the preload-API cells need T-4's wrapper and run there. (a)–(e): the preload API is present at the first inline script. (a)–(d) receive an epoch; (e)
  receives one under B-3's proposal (§4.5), and under B-3's fallback it has the API, no epoch, every call refused not-ready and no `onLoss`. (g): the API is absent and no epoch is minted and no `bound` is posted. (f), (h): whether a Host `404`/`403` refusal commits as a Chromium error page or as an empty `file:` document is UNKNOWN (W3 #1311 Q-7), so both outcomes
  are pre-declared and the receipt records which occurred: as an error page, the API is absent; as a `file:` document, the API is present (gate (b′)) and every call is refused not-ready. Under either outcome no epoch is minted and no `bound` is posted and the document is FailedClosed **without** `onLoss` (§4.5). Any epoch or
  `onLoss` in (f) or (h) is RED. (i): each attempt fails to its caller typed and is not re-issued, no epoch is minted and no `bound` is posted, the document stays FailedClosed, and neither `onLoss` nor the recovery count moves for it, whatever `ContentLoading` reports (W3 #1311 Q-7, W3 #1311 B-7 (xi)). In no cell does an epoch exist without the API. Pure
  Rust: keld-guard's one component equality holds for `index.html`/`INDEX.HTML`/`index%2Ehtml` (after the parser) and W3's allow-form matching and W1's Host-attempt admission call that same function.
- **Negative control:**
  - **Single fault:**
    - Gate the preload by a `location` string (the r5 key: scheme + authority + path, ASCII-folded, against `ENTRY_KEYS`)
    - Run the preload in every top-level document (option (b))
    - Compare components byte-exactly in W1 instead of calling the shared equality
    - Attach W3's served record regardless of its status
    - Count a capacity refusal as a loss
  - **At-risk precondition:**
    - The entry-spelling fixture exercises the non-ASCII and percent-encoded controls.
    - Case (g): the allowlisted remote document records its first-inline API state.
    - The pure-Rust component equality fixture includes the case variant.
    - Case (f): the refused-resource status is evaluated by the pure predicate while the device cell is blocked.
    - Case (i): the full serving-budget fixture records recovery and onLoss separately.
  - **Expected RED:**
    - (d) lacks the API (and (b) too while Chromium keeps `%2E`) although it receives an epoch → RED (the defect rpipaliya reported).
    - (g) has the API → RED
    - the pure-Rust `INDEX.HTML` vector is unequal to the entry → RED
    - (f) receives an epoch → RED. While (f) is blocked on W3 #1311 Q-27 this mutant is decided by `wv2_epoch_mint_predicate`'s status inputs (§7).
    - (i)'s recovery count rises and a further reload is issued → RED
