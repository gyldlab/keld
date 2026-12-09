# GH-1184 test plan

Part of: [index](index.md)
Owns: Section 7 tests and anti-flake requirements

## 7. Test plan & evidence

The original table header appears in the [published draft at line 2404](https://github.com/gyldlab/keld/blob/32a2a0e7d05829c3232df3dd80f306bb82a38166/docs/specs/gh1184-windows-preload-facade.md#L2404)
and the [reflowed draft at line 2410](https://github.com/gyldlab/keld/blob/08f6fb1eb7f0d9cfdf782dc0d02c8f734badcf89/docs/specs/gh1184-windows-preload-facade.md#L2410).

`| Test | AC | Shape and anti-flake |`


### `wv2_first_inline_floor` (device, ignored-by-default, dedicated STA harness like `media_acceptance`)
- **AC:** AC-1
- **Shape and anti-flake:** First inline writes `typeof window.keld.invoke` + exposed keys to `document.title`; Host reads after `NavigationCompleted`. Mutant installs via `ExecuteScript` at DOMContentLoaded.
### `wv2_poisoned_page_no_widening` (`bind` half T-2, `send` T-3, `consumed` T-4)
- **AC:** AC-2
- **Shape and anti-flake:** Poison then call granted/ungranted/forged; forwarder + fake Bun counters; the held-post hook keeps `bound` until the poison ran, so the bridge's parse is at risk, and the recorder confirms it. Four mutants (literal-grant step removed; `wire.inbound` through the global parse; `consumed` through the global `stringify`;
  listeners through the page-reachable `Map.prototype.get`).
### `wv2_same_origin_iframe_frame2`
- **AC:** AC-3
- **Shape and anti-flake:** An in-root iframe at the entry URL receives the current nonce from the top document by `window.postMessage` and posts a v2 floor `invoke` via its own `chrome.webview`; assert 0 top-level events and 0 Echo entries; mutant registers `Frame2`.
### `wv2_eligibility_matrix`
- **AC:** AC-4
- **Shape and anti-flake:** Device: (a) the `file:` entry the Host loads; (b) a remote document and (c) an error page at an allowlisted path, both on loopback `https` (port 0), (c) from an empty-body HTTP 500 (that Chromium then commits its own error page, `IsErrorPage == TRUE`, is INFERRED; the receipt records it); (d) `about:srcdoc`;
  `bound`-post counter per document. The three mutants are decided by `wv2_epoch_mint_predicate`; on device they are defence in depth.
### `wv2_epoch_mint_predicate` (pure Rust)
- **AC:** AC-4, AC-25
- **Shape and anti-flake:** §4.5's mint predicate over stub inputs, one otherwise-qualifying input per term: `IsErrorPage == TRUE` with a status-200 record; URL text equal to the entry with no verified identity; a `NavigationId` no allowed `NavigationStarting` recorded; a W3 served record with status `404`, `403`, `413` or `503`. Baseline: no
  epoch for any; each single-term mutant mints one → RED.
### `wv2_source_rule` + `guard_file_url_source_vectors` (pure Rust; R7/R8 vectors Windows-only, W3 #1311 `1db53482` §4.4)
- **AC:** AC-5
- **Shape and anti-flake:** Device: calls from the app document and from documents the Host loaded at a mixed-case in-root spelling and under the non-ASCII root (admitted), and from the `about:srcdoc` error page and an allowlisted remote document (refused at `NoDocument`, defence in depth); each recorded `Source` string joins the vectors. Pure
  Rust (the deciding cells, each fed the current epoch): those strings, an out-of-root file URL, a UNC `file://server/share/…` URL, `about:blank`, `file://localhost/…` (Chromium likely strips `localhost`) and the controls, through `file_url_root_relative` and the https tuple check. Five mutants (serialised-origin compare, `Url::origin()` compare,
  scheme-only, case-sensitive, byte matcher).
### `wv2_epoch_rotation`
- **AC:** AC-6, AC-16
- **Shape and anti-flake:** A→B cross-origin, A→A2 by the application's `loadURL` of the entry, hash/pushState; host-replayed A envelopes after B's `ContentLoading`; mutant admits by Source + generation.
### `wv2_not_ready_refusal`
- **AC:** AC-7
- **Shape and anti-flake:** Fixture calls before epoch, each confirmed by the AC-26 recorder to precede `bound` (at-risk count above 0); assert `undefined` (T-4)/typed rejection, 0 queued, later success; mutant buffers.
### `wv2_stale_post_dropped` (T-4)
- **AC:** AC-8
- **Shape and anti-flake:** A `profile-test-hooks` hook posts an e₁-stamped event through `PostWebMessageAsString` after B commits, bypassing §4.4 rule 1; B's facade listener counter 0; mutant removes the bridge check. Correctness guard only.
### `wv2_delivery_hold_state_machine` (pure Rust; cases 14–15 Windows-only)
- **AC:** AC-24
- **Shape and anti-flake:** Feeds the fifteen event sequences into the Host→renderer delivery state machine with a stub engine that records posts, `Stop()`, `Navigate` and `Reload` calls, `onLoss` and a #540 reservation counter, and a stub clock for `NAV_TERMINAL_BOUND`; cases (14) and (15) also drive W2's real barrier (`ProfileReleaseWait`; its
  `webview2` module is Windows-only, `crates/keld-wv/src/lib.rs:104-105@457a9c3b37f71179f167bd1f8c706c461cc4c479`) and read its latched fault and binding, so they run on Windows and the other thirteen on every OS; fourteen mutants. No device, no wall-clock timing.
### `wv2_host_post_generation`
- **AC:** AC-21
- **Shape and anti-flake:** Bun handler reply gated on a test latch released after B's `ContentLoading` is processed (deterministic; no sleeps); B's first inline installs a raw `chrome.webview` `message` counter; mutant removes the Host generation check.
### `wv2_route_d_premise_matrix`
- **AC:** AC-22
- **Shape and anti-flake:** One hostile page × five single-fault builds (a)–(e), each its own process, baseline first and last; Bun-side handler-entry counter keyed by channel + argument list, page raw-listener counter; zero-effect baseline.
### `wv2_isolation_not_reported`
- **AC:** AC-23
- **Shape and anti-flake:** Fixture preload exposes `process.contextIsolated`; first inline reads it; mutant reports `true`.
### `guard_channel_literal` (#1191 tests) + `wv2_guard003_wire_parity` (T-3) + `migrate_route_d_report_advice` (T-5)
- **AC:** AC-9
- **Shape and anti-flake:** Pure Rust (#1191). T-3: an authentic route-D `el:c` miss through the forwarder; the `CallError` bytes compared with `keld-guard`'s `ChannelForbidden` rendering for `el:c`; app-link write and Bun counters 0. T-5: the generated report for a route-D window contains the regeneration line. Mutants: route-D text substituted
  into the fix → byte mismatch; report line dropped.
### `wv2_string_load_refused`
- **AC:** AC-18
- **Shape and anti-flake:** Device: load the fixture with `NavigateToString`; assert `Source == about:blank`, `bound`-post counter 0, calls refused not-ready, FailedClosed with the fixture's `onLoss: close`; mutant qualifies `about:blank`.
### `migrate_verdict_binding`
- **AC:** AC-19
- **Shape and anti-flake:** Pure Rust over manifests for cases (i)–(vi) (the Host-side checks: fixtures in T-3, generated manifests from T-5) and (vii) (the release-build recompute, T-5); five mutants.
### `wv2_identity_at_commit`
- **AC:** AC-20
- **Shape and anti-flake:** Device: `pushState`/`replaceState`/hash then granted calls, including one posted immediately after `pushState`; mutant compares the full `Source`.
### `wv2_preload_document_matrix` (device) + `guard_component_equality` (pure Rust)
- **AC:** AC-25
- **Shape and anti-flake:** Device: admitted root `D:/Keld Test/Ünï/`, allowlist `in-root:**` plus one remote scope, cells (a)–(d) loaded by the application's `loadURL`, (e)–(h) by page navigation ((e), (f) and (h) blocked until W3 #1311 Q-27), (i) under the held budget; per cell the committed `Uri`/`Source` bytes, `location.protocol`, AC-1's
  first-inline oracle and the Host's `bound`-post counter; baseline first and last. Pure Rust: the shared component equality over `index.html`/`INDEX.HTML`/`index%2Ehtml` and its single call site in W1. Five mutants (location-string gate; preload in every document; byte-exact W1 comparison; served record attached regardless of status; capacity
  refusal counted as a loss) — the fourth decided by `wv2_epoch_mint_predicate` while (f) is blocked.
### `wv2_navigation_matrix`
- **AC:** AC-10
- **Shape and anti-flake:** E5 triggers × destinations plus `data:`/`blob:`/`javascript:` in lower and upper case, 5 veto + 3 control runs each, with/without `SendInput` activation; heartbeat oracle; five mutants (exact denylist; in-root membership treated as sufficient; query cut before page-initiated matching; query folded through the component
  equality; policy not selected by `w`); the three `file:` mutants run in W3's pure `guard_navigation_allow_forms` while W3 #1311 B-19 cancels page-initiated `file:` targets on device.
### `wv2_environment_args_empty` + source grep
- **AC:** AC-11
- **Shape and anti-flake:** Unit.
### `wv2_popup_handled`
- **AC:** AC-12
- **Shape and anti-flake:** Existing KEL-168 test.
### `migrate_grant_generation` + `guard_window_site` (pure Rust; T2a) + the Bun-upgrade coordinate gate (T4b)
- **AC:** AC-13
- **Shape and anti-flake:** Golden manifest for F-B1, `doC`, attested F-C, and F-B and attested F-P as reported UNENUMERABLE, against a fixed `ipcMain` set, plus the creation-site fixtures; vectors through `keld_guard::preload_rel` from both callers, the Host's `site` lookup, the zero-grant cell, the registry's adoption cell, §4.8's pinned
  coordinate vectors through the real facade capture on the pinned Bun, and a source census of `@keld/electron`; fourteen mutants (grant all literals; collect only `on`/`handle`; a computed channel treated as reaching literals; entry selected by the run-time `title`; fallback for a site with no row; case folded below the root; a site from an
  inline source map; a relative site path; `site` length unbounded; root stripped as a byte prefix; adoption by lowest id alone; a preload tied to its site through a variable accepted; `sendToHost` counted as a main-IPC sink; every `ipcMain` registration kind treated as reachable by `send`).
### `wv2_bridge_wire_compat_v2` (device; T-2)
- **AC:** AC-26
- **Shape and anti-flake:** T-2's actual bridge text and admission path, real `decode_wv_link` in CompatV2 mode, the KEL-142 floor; the renderer-side recorder and Host decoded/`bind`-receipt/`bound`-post/Echo counters; pure-Rust `bind`/`bound` vector checks (21/174 bytes); seven refused raw posts (v2 `hello`, v1 `invoke`, base64url `send`
  payload, v2 `epoch` kind, the page-posted `bound` vector, a duplicated-`document` `send`, a non-string object), each followed by a floor `invoke` issued after the previous `invoke-result`; baseline first and last; eight mutants (LegacyV1 fallback in the endpoint; base64url payload accepted; unknown kind admitted; `hello` aliased to `bind`; r8's
  v1 bridge text; `get_WebMessageAsJson` read; native kinds accepted from the renderer; a duplicated key overwrites), each in its own process. Runs once #540's CompatV2 mode lands and T-2 implements the bind→bound order (§10 Q-1 RESOLVED).
### `wv2_facade_send_trace` (device; T-4, needs T-3)
- **AC:** AC-27
- **Shape and anti-flake:** The AC-26 harness plus T-3's forwarder, T-4's facade and a Bun fixture on #466's listener registry and #547's invoke-handler registry with per-listener and per-handler counters and the #540 ledger counter; asserts the 123-byte `send` and 120-byte `consumed` vectors (pure Rust), the per-direction renderer traces, the
  early second `send` a dropped call (local `recordBusy`, no post, no Bun call, no credit), the cross-window same-role `send` refused by the Host/role ledger with its `send-result`, `send-result` before message 2, readiness from `bound.ready`/`route-state`, `on('x')` 1 and `handle('x')` 0, and the `danger` and r8-exposure refusals, the restart
  cell (outcome-unknown settlement at `retired`, message 2 admitted once after the successor's `ready`, the floor `invoke` rejected and then resolved), the throwing-listener cell (one `consumed` per event, the `error` counter, no charged record left) and the refused send's `send-result`; eleven mutants (#547's handler registry merged into #466's
  listener registry; bridge skips its `outstanding` check; bridge never clears its record on `send-result`; bridge ignores `bound.ready`; bridge drops `consumed`; DATA ledger keyed per document instead of per role; `outstanding` cleared only by `send-result`; `consumed` posted only after a normal return; listener exception swallowed; no
  `send-result` for a grant-refused `send`; no `send-result` for a role-quota refusal).
### `wv2_bind_bound_startup` (device; T-2)
- **AC:** AC-29
- **Shape and anti-flake:** Cells (a)–(k) on the dedicated STA harness, baseline first and last; renderer recorder plus Host counters for `bind` receipts (with `Source`), `bound` posts (with target document and the `bind` answered), mints, typed startup failures, retries and Echo calls; the replay and held-`bound` hooks are `profile-test-hooks`
  fixtures and the deferred, listener-less and bind-less bridges are fixture builds; cell (i) also records the native at-risk count without the hook; twelve mutants (`bind` never answered; `bound` pushed at `ContentLoading`; no startup deadline; early `bind` held and answered; `bind` Source check skipped; fresh mint per `bind`; final-post check
  skipped for `bound`; per-WebView `bind` latch; A's stale same-root `bind` takes B's latch, today's rule, so that cell fails first until §10 B-9; no typed failure over the two-post budget; a third post allowed; post 2 byte-identical to post 1), each in its own process. A timeout with no `bound` is a typed startup failure, never a pass.
### `wv2_nonce_grants_nothing` (device; T-4)
- **AC:** AC-30
- **Shape and anti-flake:** Cells (a)–(e) are the named ACs' tests, run against a page that read the nonce from its own raw listener; cells (f1)–(f6) add the forged `consumed`, dropped-post and replaced-document cases on the AC-27 harness with the held-post hook, the #540 ledger release counter, the Host event-record high-water and the renderer
  dispatch log; five mutants (release on the page `consumed` alone before the native half; release on every exact-key `consumed`; release on a `document` match without the exact key; release a dropped post only on a page `consumed`; keep a replaced document's record for a page `consumed`); (f2) records the limit and has none.
### `wv2_private_state_gate` (device; T-6, needs T-4's facade and T-5's manifest) + the F-R row of `migrate_classifier_fixtures` (golden; T-5)
- **AC:** AC-31
- **Shape and anti-flake:** Golden: F-R's flag, verdict, empty grants and report line. Device: no synthesized trusted input; exposed call, then a raw v2 `send` with the current epoch; Bun handler counter keyed by channel; the attested cell is recorded as the residual, not scored. One mutant (only page-input branches count), which needs
  `ipcMain.on('delete-all')` registered so that its grant exists: at-risk count above 0.
### `migrate_main_code_binding` (pure; T-5; the Host check of (c), (f1) and (f3) T-3) + `wv2_stale_attestation_refused` (device; T-6)
- **AC:** AC-32
- **Shape and anti-flake:** Pure: v1/v2 fixture trees through the main-digest function, the currency predicate and the release recompute; digest vectors for a helper, a renderer bundle, an input with no script extension, a preload, `keld.permissions.jsonc`, listing order and a second `keld migrate` run over one tree, and cell (f)'s two-window
  tree (the input list is a fixture parameter until §10 Q-15 lands). Device: cells (c), (f1) and (f3) with a Bun fixture that counts the protected overwrite, then cells (d) and (f4). Seven mutants (preload digest only; recompute without the main comparison; `keld migrate` self-renews; entry file only; extension filter; manifest kept in the set;
  declared preloads excluded).
### `wv2_admission_fence` (pure Rust; floor T-2, `send` T-3) + `wv2_final_fence_trace` (device; same split, (h) T-4)
- **AC:** AC-33
- **Shape and anti-flake:** Pure: the fence over stub owners and a stub FIFO, with deterministic barriers before and after the transaction and inside the stub evaluator, each revocation in both orders. Device: the held-admission hook, (a)–(e), (g) and (h), baseline first and last, independent per-link and per-role counters; (c) waits on the
  successor main's registration report. Fifteen mutants (no fence comparison at all; `G` only; role only; no comparison before Guard; denial selected without a comparison; retarget to the live link; role captured at dequeue; fence left before `try_send`; bridge `ready` trusted; sequence unchecked at step 3a; `invoke` not reserved; rule 1 without
  the role; `Disconnected` answered as `Full`; the second comparison dropped for a `send`; admitted work re-reported stale); the `G`-only, denial, fence-left, `Disconnected`, second-comparison and re-report mutants are pure only, and (i)'s four interleavings are the r16 review's race proof.
### `wv2_event_decode_terminal` (device; T-4)
- **AC:** AC-34
- **Shape and anti-flake:** AC-27's harness with a Bun fixture that issues `Deliver` with raw bytes; cells (a)–(e); `consumed` recorder, listener counters, page `error` counter, ledger release counter and the `Deliver` REPLY's disposition. Four mutants (one `catch` for everything; decode error rethrown; listeners looked up before decoding; no-dispatch reported as `consumed`).
### `wv2_floor_channel` (device; T-2) + `wv2_floor_channel_admission` (pure Rust; T-2)
- **AC:** AC-35
- **Shape and anti-flake:** Device: raw `invoke`s on channels `2` and `3`, alone and while a floor `invoke` is held, on the dedicated STA harness, baseline first and last, with per-channel app-link and Bun frame counters; the deciding observable is the Host's writer counter, because KEL-142's `channels.handle` admits no fixture handler on those
  ids. Pure: step 3' over a view with id 7. Two mutants (check omitted; literal `1`).
### `wv2_consumer_disposition` (pure Rust; T4a) + `wv2_consumer_forgery` (device; T4b)
- **AC:** AC-36
- **Shape and anti-flake:** Pure: rule 5's check and the ledger over code vectors, with a stub clock for #540's 5,000 ms bound. Device: AC-27's harness, a raw `consumed` posted from a page-supplied listener inside dispatch; (d) with the fixture bridge build; refusal, release and REPLY counters and a scan of every string the Bun caller receives.
  Four mutants (any bounded code forwarded; `KELD-COMPAT-` prefix test; release on a refused receipt; page `message` forwarded).
### `wv2_raw_envelope_fields` (pure Rust and device; (a)–(d) T-2, (e), (f), (i) T-3, (h)'s decoder cells T4a, (g) and (h)'s device cells T4b)
- **AC:** AC-37
- **Shape and anti-flake:** One raw post per field value, each followed by a floor `invoke` issued after the previous `invoke-result`; the decoder cells also run in pure Rust against #1122 §7.1's vectors, and (g) on the Bun fixture's listener counter. Baseline first and last. Nine mutants (unknown keys ignored; zero sequence accepted; CONTROL
  forms capped only at 65,536 bytes; `consumed` decoded with the terminal type; one shared sequence; sequence checked for `send` only; T-2 forwards a decoded `send`; Bun's receiving adapter skips its 17-argument refusal; `url` stamped from `Source`).
### `wv2_sequence_classification` (pure Rust; `invoke` T-2, `send` T-3) + `wv2_duplicate_orderings` (device; (c), (e)'s floor half and (l)'s floor run T-2, the rest T-4)
- **AC:** AC-38
- **Shape and anti-flake:** Pure: step 3a over a stub ledger, a stub STA post and a stub bridge, each crossing in both orders with deterministic barriers. Device: AC-27's and AC-33's hooks, the replay hook for (i), the suppression hook for (l), baseline first and last, counters keyed by document and sequence. (a) is the positive control; the
  recorder's raw-number log is the at-risk count of (b)–(h). Eleven mutants (a refusal posted for a used number; step 3' before step 3a; watermark keyed by the number alone; watermark moved only on admission; classification before step 2; `seen` removed; no settlement on a higher-numbered result; settlement on `retired` only; every `ready`
  posted; no exhaustion check; no channel check), each in its own process; the watermark and `ready` mutants are decided in pure Rust, because a device cannot force those crossings.
### `migrate_digest_census` (T-5; `--write` cells need GH-497 T-2 and §10 B-10.1; recompute cells need KEL-19's `keld build`)
- **AC:** AC-39
- **Shape and anti-flake:** Temporary real directory holding only GH-497's three outputs and the application's inputs; M01's and M10's own censuses, reused, not copied; the list is a fixture parameter until §10 Q-15 lands. Four mutants (a forbidden writer, one build per forbidden output; list read from a `keld.build.ts`; preloads left out; helper
  left out). The preload and helper mutants overlap AC-32's and run here on the three-file tree.
### `wv2_process_failure_split` (device; T-2)
- **AC:** AC-28
- **Shape and anti-flake:** Two runs per kind on the dedicated STA harness, baseline first and last; renderer and browser terminated by `profile-test-hooks` fixtures; navigation-event log, per-controller engine-call log, Echo counter, which of `ProcessFailed` and `BrowserProcessExited` came first, session-end record; two mutants (`onLoss` after
  browser exit, a positive control decided by AC-24 case 14; renderer exit treated as browser exit), each in its own process.
### `wv2_digest_binding`
- **AC:** AC-14
- **Shape and anti-flake:** Tamper one preload byte after its digest was recorded (a manifest fixture in T-3; `keld migrate` output from T-6 on); assert `channels: []` + typed error; no-preload-row, no-row, outside-root and missing-file cells, the outside copy byte-exact so the opener decides, and r17's drifted-site and preload-override cells;
  four mutants (digest ignored; a missing row preload treated as none; the application's run-time path carried and opened; per-file digest skipped).
### `migrate_classifier_fixtures`
- **AC:** AC-15, AC-23(b)
- **Shape and anti-flake:** F-A..F-Z + pinned draw.io preload bytes (expected: exactly the seven sites of §4.8); one mutant per rule plus the over-flag and F-G conservatism mutants.
### `wv2_double_receipt` (device; T4b) + `wv2_receipt_ledger` (pure Rust; T4a)
- **AC:** AC-40
- **Shape and anti-flake:** Device: AC-27's harness with a Bun fixture's real `Deliver`, a raw listener re-posting the exact `consumed`, baseline first and last, with ledger, REPLY and high-water counters. Pure: (f) over #540's ledger owner and a stub writer, and 1,000 deliveries for the state's size. Six mutants (release on every exact-key
  `consumed`; a REPLY per `consumed`; a completed-key set; a duplicate retires the route; a nonmatching `ReleaseConsumed` unanswered; a `send-result` per `ReleaseConsumed`). The device receipt records that each duplicate reached `ledger.report`, the at-risk count, which must be above 0.
### `wv2_wrong_credential` (device; T4b)
- **AC:** AC-41
- **Shape and anti-flake:** Two windows on one role; the fixture bridge's latch holds the record with its native half done, so only the receipt's identity decides; each cell before the latch opens, then the true receipt; baseline first and last. Four mutants (release keyed without the document; handler on `Frame2`; step 2 skipped for `consumed`;
  direction dropped from the key), each in its own process.
### `wv2_page_intercept` (device; T4b)
- **AC:** AC-42
- **Shape and anti-flake:** The page's own wrapper, so no cell depends on the key's writability; the AC-26 recorder for posts, per-handler and reservation counters, the AC-33 hook for (c); the follow-up `doB` after each cell; baseline first and last. Four mutants (wrapper removed, an oracle control; literal-grant step removed; every fence
  comparison omitted as in AC-33; DATA ledger keyed per document).
### `migrate_output_table` (T-5; the writer's census needs GH-497 T-2)
- **AC:** AC-43
- **Shape and anti-flake:** The decision table as data, with GH-497 M04's mapping check and the writer's key census. Three mutants (a row's owner deleted; an invented key; WRITTEN with no reader).
### `migrate_no_execution` (T-5; default analysis needs GH-497 T-1, `--write` its T-2)
- **AC:** AC-44
- **Shape and anti-flake:** A temporary real directory on M01's byte and file census, a child-process observer, a marker-writing, child-spawning `preloadPath()` and an identically armed `keld.config.ts`; default analysis, then `--write`. Four mutants (module executed in analysis; executed under `--write`; a spawned resolver; a guessed path).
### `migrate_m07_control` (golden; T-5) + `wv2_m07_denied_request` (device; T-6)
- **AC:** AC-45
- **Shape and anti-flake:** Golden manifest and report against M07's own negatives; device: raw `send`s with the current epoch on T-5's manifest and independent handler counters. Five mutants (a union by channel; a computed channel reaching literals; a union across windows; a wildcard kept in `reachableSinks`; literal-grant step removed).
### `wv2_delivery_qualification` (device; T-6)
- **AC:** AC-46
- **Shape and anti-flake:** GH-497 M17's test on the real staged layout with file hashes; one removal per run. Three mutants (preload removed; web asset removed; only the entry staged). Not a static migration result.

The historical T-0 text makes AC-40–AC-46 pre-merge gates for T-2. The same draft assigns AC-46 to T-6, which depends on T-2.
The GH-1184 owner must reconcile that order before using this receipt to clear a merge gate.
[Historical T-0 prerequisites](https://github.com/gyldlab/keld/blob/32a2a0e7d05829c3232df3dd80f306bb82a38166/docs/specs/gh1184-windows-preload-facade.md#L2317-L2319) · [T-6 dependencies](https://github.com/gyldlab/keld/blob/32a2a0e7d05829c3232df3dd80f306bb82a38166/docs/specs/gh1184-windows-preload-facade.md#L2399-L2400)

### Receipt validator
- **AC:** AC-17
- **Shape and anti-flake:** `tools/` check of the acceptance comment fields.

Anti-flake: device tests behind the existing Windows feature flag on the dedicated STA
harness; loopback servers bind port 0; completion observed through callbacks pumped by
`wait_with_pump`, no sleeps; each mutant in its own process.

**Windows negative controls the r16 review names (r17, [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), evidence item 3).** Each runs on real
Windows with exact versions, effect counts, credit counts and the actual terminal order in its receipt (AC-17):
a stale A→B `bind` (AC-29 (e), (i), (j)); a used-versus-live number collision (AC-38 (b), (d), (f), (m)); original-link
retirement during Guard (AC-33 (c), (i2)); a page-selected title attempting another window's grant, now a zero-grant
check (AC-13); a malformed or forged `consumed` (AC-36, AC-37 (h), AC-40, AC-41); computed-channel denial (AC-45); and
original-entry path delivery (AC-46). Host→page messages are asynchronous and may be discarded on navigation, so a
successful post is not proof that a page listener ran (§3 condition 5).

**Windows WebMessage fixture vectors (§10 Q-1).** Byte-exact WebMessage STRING literals (ASCII
byte counts, no outer JSON string wrapper at the decoder). The existing W1 fixture owner [GH-465](https://github.com/gyldlab/keld/issues/465), as assigned by the historical §7, must append these vectors
to the existing W1 row in #1122 §7.1. That row specifies the generic v2 fixtures. The pinned
spec leaves Windows native delivery open (`docs/specs/gh540-compat-ipc.md:668-670@d9211a96516e90a3f48effff8184d31238d3d040`).
The owner already gives the same `bind` and `send` bytes elsewhere and a different `consumed` disposition
(`docs/specs/gh540-compat-ipc.md:429-447@d9211a96516e90a3f48effff8184d31238d3d040`).
The four literals below use GH-540's grammar and #465's test. They do not establish owner incorporation or a native result.

- `bind`, 21 bytes: `{"v":2,"kind":"bind"}`
- `bound`, 174 bytes: `{"v":2,"kind":"bound","document":"0123456789abcdef0123456789abcdef","limits":{"payload_bytes":4096,"channel_utf8_bytes":256,"send_records":1,"event_records":1},"ready":false}`
- `send`, 123 bytes: `{"v":2,"kind":"send","document":"0123456789abcdef0123456789abcdef","message":1,"channel":"rendererReq","payload":[0,1,255]}`
- `consumed`, 120 bytes: `{"v":2,"kind":"consumed","document":"0123456789abcdef0123456789abcdef","delivery":1,"disposition":{"status":"consumed"}}`

The remaining unchanged forms (`invoke`, `invoke-result`, `send-result`, `event`,
`route-state`), malformed, duplicate and unknown fields and version-fallback mutants run through
the actual v2 decoder there, with one final live-document check on native outgoing posts, one
terminal per sequence, true Host/Bun credit release and a healthy follow-up. Each receipt records
the Windows runtime version, OS build, the W1 and decoder exact heads, independent
message/effect/credit counters, the failing mutants and the native control's actual event order.

### E-6: Historical Windows UI-thread wait during wry bridge injection

- **Run:** The KEL-65 [upstream timing report](https://github.com/tauri-apps/wry/issues/1813) timed the steps of `new_in_hwnd`. It reports 96–109 ms in `attach_ipc_handler`. Keld records the attribution at `docs/agents/learnings.md:57@457a9c3b37f71179f167bd1f8c706c461cc4c479`.
- **n:** The report gives the range across samples and omits the sample count.
- **Environment:** Windows 11 build 10.0.26200, WebView2 Evergreen 151.0.4129.86, wry 0.56.1, release build, warm user-data folder. The report does not identify the instrumentation commit.
- **Limits:** The range measures the synchronous UI-thread wait. The separate first-paint comparison found that wait overlapped renderer startup (`docs/engineering/budget-scoreboard.md:772-786@457a9c3b37f71179f167bd1f8c706c461cc4c479`). The asynchronous route-D first-paint cost remains unknown.
