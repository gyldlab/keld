# GH-1184 design part 1

Part of: [index](index.md)
Owns: Section 4 design: 4.1–4.2 trust and ownership

## 4. Design: 4.1–4.2 trust and ownership

### 4.1 Atomic decomposition (decision input)

### A1 Script registration
- **Owner / boundary:** `keld-wv` Windows backend, before the window's first navigation (for a compat window, the application's own `loadURL`, #459; `navigate_initial` only for schema-1 boots)
- **Inputs → outputs:** bridge + wrapped preload text → one document-created script id
- **Failure mode:** Script absent from first document
- **Observable:** AC-1
- **Evidence:** FACT: registration async (Microsoft). UNKNOWN: whether awaiting completion before `Navigate` is needed on 156 (P1 N3b did not falsify) — §10 Q-5.
### A2 Realm identity
- **Owner / boundary:** WebView2; not controllable
- **Inputs → outputs:** document-created script runs in the main world of every top-level document and same-process frame
- **Failure mode:** Page poisons built-ins; bridge text in frames and in error pages
- **Observable:** AC-2, AC-3
- **Evidence:** FACT (E1/E2; E5 `p1-exec-b`: bridge ran in the `about:srcdoc` error page).
### A3 Event identity (frame)
- **Owner / boundary:** WebView2 routing
- **Inputs → outputs:** frame post → `Frame2.WebMessageReceived` only
- **Failure mode:** Host registers the frame event
- **Observable:** AC-3
- **Evidence:** FACT: frames guide; E5 trigger q: same-origin srcdoc posts via `parent` arrive with the parent's `Source`.
### A4 Document eligibility
- **Owner / boundary:** #1192 §4.4 (KEL-102 verified resource identity); W3's served record `(root, components)`
- **Inputs → outputs:** committed main-frame document + `IsErrorPage` + allowed `NavigationId` + resource identity (§4.5) → qualified / FailedClosed
- **Failure mode:** URL-text spoof; error page at an app URL; an equivalent spelling decided differently from W3 (two component equalities)
- **Observable:** AC-4, AC-25
- **Evidence:** FACT: E5 qualified by URL only (probe), so resource-identity qualification is UNTESTED on Windows; FACT: `about:srcdoc` error page committed 5/5 with `Source=about:srcdoc`.
### A5 Sender authentication (Source, per call)
- **Owner / boundary:** browser-stamped `Source` URL; `keld-guard`'s one `file:` URL parser (W3 #1185 §4.4)
- **Inputs → outputs:** parse; scheme equal to the committed document's (`https` or `file`); `https`: tuple origin equal; `file:`: empty host and the parser returns in-root components
- **Failure mode:** Opaque-origin schemes (`about:`, `data:`, `blob:`, `chrome-error:`); comparing opaque origins by serialisation (wrong: every opaque origin serialises to `"null"`) or by `Url::origin()` (wrong: `file:` origins are opaque and unique, so nothing matches); a full-URL comparison (wrong: it breaks after history changes); a second
  path matcher beside the parser; string-loaded documents
- **Observable:** AC-5, AC-18, AC-20
- **Evidence:** NOT EVIDENCE for this rule: in E5 (`https` only), 0 of 110,575 previous-document messages arrived after the next document's `ContentLoading` in all 96 trials, so its "0 mis-attribution" count had an empty at-risk set and the weaker mutant rules scored 0 too; the statistic discriminates no rule (§10 B-7). FACT (source probe, 3/3):
  `NavigateToString` → `Source = about:blank`, origin `"null"`; `file://` → full file URL, origin `file://`. FACT (source probe v2, 3/3): `Source` **follows the history URL** — after `pushState`/`replaceState`/hash change it reads `…?route=2#frag`, `…?route=3`, `…?route=3#h2`, each preceded by `SourceChanged(IsNewDocument=false)`; an entry URL's
  query appears in `Source`; a message posted immediately after `pushState` still carried the pre-push `Source`. Hence identity is decided once at commit (A4) and `Source` is a per-call scheme/origin/root check, never a full-URL equality. FACT (`url` 2.5.8, locked in `Cargo.lock`: `origin.rs` L33, doc-test `lib.rs` L859–863): a `file:` URL has an
  opaque origin and two parses of the same file URL have unequal origins, so origin comparison cannot decide `file:`. Safety of the `file:` path as identity still rests on KEL-102 verification (B-6).
### A6 Document epoch
- **Owner / boundary:** Host-minted 128-bit nonce; page-readable on route D, a correlation tag, not a secret (§10 Q-1(c))
- **Inputs → outputs:** `ContentLoading` → mint, no post; the document's verified `bind` → one `bound` (§4.3)
- **Failure mode:** A `bound` posted before the bridge's listener exists is lost; a `bound` reaches a replaced document; a duplicate, stale or early `bind` mints or replenishes; an old same-root document's late `bind` takes one of the new document's two posts (§10 B-9); a previous-document message arrives after the next commit
- **Observable:** AC-6, AC-8, AC-29
- **Evidence:** FACT (E5): the epoch posted at `ContentLoading` reached the new document 24/24 per variant (12 trials × 2 documents), 0 wrong-document deliveries; a post made at `NavigationStarting(B)` was received by A 96/96. Cross-document ordering observed, not documented. E5 measured that push: feasibility only, not evidence for the
  bind→bound order. UNKNOWN: whether a previous-document message can arrive after the next `ContentLoading` (E5's at-risk set was empty) — §10 B-7. DESIGN (r11, §10 Q-1(b) RESOLVED): `bound` answers the document's verified `bind`; its evidence is AC-29's device cells, not yet run.
### A7 Authorization
- **Owner / boundary:** `keld-guard` via `dispatch_privileged` in `keld-core` (#1191 T-4)
- **Inputs → outputs:** principal + borrowed window grants + `el:c` → Allow / GUARD003
- **Failure mode:** Second evaluator; over-grant at generation time
- **Observable:** AC-9, AC-13, AC-14
- **Evidence:** FACT: `windows` ignored today (`lib.rs:625-628`); #1191 is an open draft.
### A8 Navigation authority
- **Owner / boundary:** Host `NavigationStarting`; W3 rule A″ (§4.6)
- **Inputs → outputs:** raw `Uri` → scheme-prefix dispatch (`url_scheme_is`); `file:` → parser components (one component equality) and raw query (byte-exact) against the `file:` allow forms; any other scheme → arch 03 §2 matcher on the raw string → `SetCancel` at +0 or proceed (+1 only at commit)
- **Failure mode:** in-root membership taken as allowlist membership; `about:srcdoc` and `document.open` unvetoable
- **Observable:** AC-10, AC-11
- **Evidence:** FACT (E5): b committed an error page 5/5 despite Cancel; g (`document.open`) replaced the document 5/5 with **no** `NavigationStarting`.
### A9 Popups
- **Owner / boundary:** existing deny-all
- **Inputs → outputs:** handled
- **Failure mode:** —
- **Observable:** AC-12
- **Evidence:** FACT: code.
### A10 Static classification
- **Owner / boundary:** `keld migrate` (`keld-cli`)
- **Inputs → outputs:** preload AST + digest, main-code digest + `ipcMain` literals → verdict (flag sites, reachable sinks) + grants
- **Failure mode:** False negative (a narrowing or data-holding site passes unflagged, including a gate on state that is not page input)
- **Observable:** AC-15, AC-22(a), AC-31
- **Evidence:** FACT: verb reserved (`verb.rs:24,75`). FACT (pinned draw.io blob `44f2f22f`, read directly): the rules of §4.8 flag seven sites (§4.8 table). UNKNOWN: whether rule 2 has false negatives on real preloads — T-5 is not built; falsifiers are AC-15's mutants and a corpus preload whose narrowing passes unflagged.
### A11 Evidence
- **Owner / boundary:** this spec + keld-research#34
- **Inputs → outputs:** hashed runs → claims
- **Failure mode:** Second runtime/OS claimed; zero-failure claimed with an empty at-risk set
- **Observable:** AC-17, B-7
- **Evidence:** FACT: one runtime, one OS build, one device, `https` only; E5's attribution statistic had no at-risk messages.
### A12 Host→renderer delivery
- **Owner / boundary:** `keld-wv` post path + #540 envelope
- **Inputs → outputs:** reply/event + target epoch → post or drop
- **Failure mode:** A post reaches the next document's raw listener; a page `consumed` releases an event record before the Host observed its post (§4.4 rule 4)
- **Observable:** AC-21, AC-24, AC-22(e), AC-30
- **Evidence:** DESIGN (§4.4: generation check plus in-flight hold). FACT (E5): posts made at `NavigationStarting` reached the old document 96/96; a cancelled `about:srcdoc` navigation still raised `ContentLoading` (trigger b: `NS+Cancel > CL > NC(ok=False)`). UNKNOWN: delivery of a post handed to the engine before `NavigationStarting` and still
  in flight at commit (B-7 arm H; non-zero with the hold is a blocker).
### A13 Isolation reporting
- **Owner / boundary:** `@keld/electron` `process` subset (#1155) on Windows
- **Inputs → outputs:** → `process.contextIsolated`
- **Failure mode:** Facade reports isolation it lacks
- **Observable:** AC-23
- **Evidence:** FACT (Electron `v45.1.0` [Electron v45.1.0 renderer client source](https://github.com/electron/electron/blob/v45.1.0/shell/renderer/renderer_client_base.cc#L236-L237)): `process.contextIsolated` is the frame's `context_isolation` preference; FACT ([Electron v45.1.0 context bridge
  source](https://github.com/electron/electron/blob/v45.1.0/shell/renderer/api/electron_api_context_bridge.cc#L1145-L1169); `v44.2.0` [Electron v44.2.0 context-bridge source](https://github.com/electron/electron/blob/v44.2.0/lib/renderer/api/context-bridge.ts#L3-L11)): `exposeInMainWorld` throws when it is false.
### A14 Attestation trust
- **Owner / boundary:** developer, recorded in `keld.permissions.jsonc` (§4.8 rule 3)
- **Inputs → outputs:** flag sites → attestation bound to the preload and main-code digests
- **Failure mode:** Wrong attestation: narrowing silently lost; a main-only change, or another window's preload edit, leaves it stale
- **Observable:** AC-19, AC-32 (mechanism only)
- **Evidence:** DESIGN: no Keld party vouches for third-party attestations; the T-6 qualification attestation is independently reviewed (§6 T-6).
### A15 Preload gate
- **Owner / boundary:** bridge gate (§4.3)
- **Inputs → outputs:** committed top-level document → app preload runs or not
- **Failure mode:** an epoch without the preload (a spelling-sensitive gate); the preload or argv in a remote document or error page
- **Observable:** AC-25
- **Evidence:** DESIGN: the gate tests only top-level + `file:` scheme, and every committed top-level `file:` document is Host-served in-root bytes or a Host refusal (`403`, `404`, `413`, `503`) (rule A″ + W3 serving), so every document §4.5 makes eligible under B-3's proposal gets the preload. UNKNOWN until the T-2 cell (W3 Q-7): whether a Host
  refusal commits as an error page or as an empty `file:` document; either way it gets no epoch and no `onLoss` (AC-25 (f)/(h)).
### A16 Wire grammar and carriage
- **Owner / boundary:** #540 CompatV2 (`keld.wv-link` v2); `keld-wv`'s one `decode_wv_link`; WebView2 WebMessage strings (§10 Q-1(a))
- **Inputs → outputs:** top-level `TryGetWebMessageAsString` string → strict bounded UTF-8 → one closed v2 variant or a typed refusal
- **Failure mode:** a v1, unknown-kind, wrong-direction or duplicate/extra-field envelope, a non-string message or a non-`JsonBytes` payload is admitted; `get_WebMessageAsJson` becomes a second parser; a second decoder or a fallback mode appears
- **Observable:** AC-26, AC-27, AC-37
- **Evidence:** FACT: `decode_wv_link` is v1-only at `457a9c3b` (`crates/keld-wv/src/wv_link.rs:131-197@457a9c3b37f71179f167bd1f8c706c461cc4c479`; `v != 1` refused at `:156`; kinds `bind`/`invoke` only, `:160-195`). FACT (#1122 `d9211a96` §4.5): the CompatV2 forms and "A mismatched `v` refuses, never switches the selected mode". DESIGN: the carriage is the #540 wire owner's decision
  (§10 Q-1(a)); it changes the carrier, not the v2 schema.
### A17 Process-failure kind
- **Owner / boundary:** WebView2 `ProcessFailed`, through the one per-view handler W2 r16 D8 registers (W1 adds its kind dispatch, §4.10); W2's release barrier (#1188) for the terminal
- **Inputs → outputs:** kind → reload on the surviving control, or revoke everything and end the session
- **Failure mode:** a closed controller is navigated; a renderer exit ends the session
- **Observable:** AC-24 (11, 14, 15), AC-28
- **Evidence:** FACT (Microsoft Learn, process-related events, `ms.date` 2023-07-13): a browser-process exit closes every associated control, which "need to be recreated"; after a main-frame renderer exit `Reload` may be used, and the impacted frames' content "is replaced with an error page" (whether that raises navigation events is UNKNOWN,
  §4.5). FACT: `keld-wv` registers no `ProcessFailed` handler at `457a9c3b`. FACT (#1280 `95594e88` D8 (3)): there only a pid-matched abnormal `BrowserProcessExited` receipt latches `AbnormalExit`, and a receipt after a rebind is foreign. DESIGN: the terminal is W2's `AbnormalExit`, latched at the first `poll` after this `ProcessFailed` under
  #1280 r16 D8 (`be9e9e56`) (§10 Q-13 (a)).
### A18 Final admission
- **Owner / boundary:** `keld-core::app_session::PrimaryRouterHandle`, the one owner W3 §4.7 names; the native STA and the runtime role owner update its fence synchronously
- **Inputs → outputs:** Host ticket captured at admission + bounded message → one fence transaction (compare with live owners, final FIFO handoff), after a first comparison and Guard for a `send`, or one typed terminal
- **Failure mode:** Queued work reaches a replaced document or a successor role; a second ticket or fence appears; the fence is held across I/O, Guard or a callback
- **Observable:** AC-33
- **Evidence:** DESIGN (§4.4): the #1311 B-21 owner decision covers the eval use; the r16 review accepts the renderer use as the implementation target, pending owner recording and race proof (§10 Q-14). FACT: no such fence exists at `457a9c3b`; `window_router::write_payload` (`crates/keld-core/src/app_session/window_router.rs:77@457a9c3b37f71179f167bd1f8c706c461cc4c479`) writes the socket.
### A19 Event terminal
- **Owner / boundary:** bridge (§4.3); #1190's one decoder; #1154's emitter
- **Inputs → outputs:** authentic `event` → decode → one `consumed` of three dispositions
- **Failure mode:** A codec failure is labelled `consumed`; a decode error reaches the page; a record stays charged
- **Observable:** AC-27, AC-34
- **Evidence:** FACT (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:317-319@d9211a96516e90a3f48effff8184d31238d3d040`): the three dispositions are distinct. DESIGN (r13): decode precedes listener lookup.
### A20 Floor channel
- **Owner / boundary:** `keld-wv` step 3' (§4.4); the id comes from keld-core's channel table
- **Inputs → outputs:** `invoke.channel` + the view's `admitted_channel` → capture, or one typed refusal
- **Failure mode:** A raw post reaches a channel the floor never declared; the check lives only in the page's JavaScript
- **Observable:** AC-35
- **Evidence:** FACT (`macos_bridge.rs:406-408` at `457a9c3b`): macOS refuses `channel != self.admitted_channel` natively. DESIGN (r14): the same rule on Windows.
### A21 Consumer disposition
- **Owner / boundary:** `keld-wv`, before #540's ledger (§4.4 rule 5); the error registry for #1190's codes
- **Inputs → outputs:** raw `consumed` disposition → a checked receipt with registered text, or a refused receipt
- **Failure mode:** A forged reserved code or text reaches Bun; a refused receipt releases credit
- **Observable:** AC-36
- **Evidence:** FACT (#1190 `115af9ac` `docs/specs/gh544-endpoint-value-codec.md:233-238@115af9ac62365769ae84403c6108ee25ab575d88`): three classes, no number allocated (§10 Q-16). DESIGN (r14).
### A22 Sequence classification
- **Owner / boundary:** `keld-wv` STA admission state, beside #540's ledger (§4.4 step 3a)
- **Inputs → outputs:** `message` or `request`, keyed by view, `G` and form → used (no post) or `Fresh` (r17)
- **Failure mode:** A refusal shares its bytes with a live or completed record's terminal; a used bridge post leaves the bridge busy until a higher-numbered result settles it (§4.3)
- **Observable:** AC-38, AC-33 (g), AC-37 (c)
- **Evidence:** FACT (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:355-359@d9211a96516e90a3f48effff8184d31238d3d040`): the two result forms carry only `document`, the sequence and the outcome. INFERRED: `:603` names no wire carrier for a refusal (§10 Q-17). DESIGN (r15; r17: review decision 2 accepts no post for s3 and refuses s4's post).
### A23 Input census
- **Owner / boundary:** KEL-19 for the list (§10 Q-15); one digest function called by `keld migrate` and `keld build`
- **Inputs → outputs:** the existing tree, read only → sorted path and hash lines → `mainDigest`
- **Failure mode:** The list needs a forbidden output; an input is left out; two functions disagree
- **Observable:** AC-32, AC-39
- **Evidence:** FACT (#1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:34@2044f22e768cbe689d64a50020ac88a1ed3f2424`,
  `docs/specs/gh497-first-proof-migration-output.md:73@2044f22e768cbe689d64a50020ac88a1ed3f2424`): `keld.build.ts` is not generated. FACT: neither `keld build` nor a list schema exists at `457a9c3b`. DESIGN (r15).
### A24 Response matrix
- **Owner / boundary:** W1's proposal over #540's parser, correlation and ledger (§4.4); the #540 wire owner records it
- **Inputs → outputs:** kind + state → reply, credit effect, terminal outcome
- **Failure mode:** One no-reply rule for every kind leaves a `ReleaseConsumed` CALL unanswered; a second terminal; a duplicate releases credit
- **Observable:** AC-33, AC-35, AC-36, AC-38, AC-40, AC-41
- **Evidence:** FACT (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:321-322@d9211a96516e90a3f48effff8184d31238d3d040`,
  `docs/specs/gh540-compat-ipc.md:531-533@d9211a96516e90a3f48effff8184d31238d3d040`): the receipt and terminal rules. r17: the r16 review accepts s3's no post and refuses s4's post; the merged row awaits the #540 owner's record (§10 Q-17).
### A25 Window identity (r17, proposed)
- **Owner / boundary:** The `new BrowserWindow` creation site: the facade captures it, `Create` carries it as `site`, the Host resolves it against `windows.<w>.sites[]` with `keld_guard::preload_rel` and a per-file digest; owners GH-541/GH-1191, GH-531 F02-T4, GH-497, KEL-19, W3 (§10 Q-2)
- **Inputs → outputs:** site string, rows, main file bytes → one row, or UNRESOLVED (zero grants)
- **Failure mode:** A page-derived title, URL or run-time value selects an entry (r16's selector, rejected by review decision 1); a drifted line selects an old row; a wrong-case, relative or source-map path is accepted; a run-time preload override loads; an unresolved site falls back
- **Observable:** AC-13, AC-14, AC-44
- **Evidence:** FACT: `WindowRequest::Create` carries only bounds at the pin. W1 r17 local Bun 1.4.4 probe, not yet published: wrappers share one site; `stackTraceLimit = 0` and a replaced `prepareStackTrace` are neutralised by the forced capture; `Reflect.construct` reports no census `new` site (a foreign `newTarget` none, a plain call its own
  position; r17r re-ran this and the coordinate vectors, correcting the BOM vector to `1:78`); an 8.3, `\\?\` or junction path resolves to the long true-case real path; a wrong-case import keeps the requested case. UNKNOWN: Bun's column semantics across versions (the upgrade gate); whether the bytes Bun evaluated equal the bytes the Host hashes,
  on a strict profile.
### A26 Call suppression
- **Owner / boundary:** Nothing Keld owns: the page's own realm; §10 Q-18
- **Inputs → outputs:** a page call → possibly no call
- **Failure mode:** A promise of delivery for a call never issued; a privileged page-world handler
- **Observable:** AC-42
- **Evidence:** FACT: on route D the page and preload share one realm (A2). UNDECIDED: whether this is an accepted limit (§10 Q-18).
### A27 Channel enumerability
- **Owner / boundary:** `keld migrate`'s analyzer; #541/#552 for admission
- **Inputs → outputs:** sink call + active registration kinds → exact literal, or UNENUMERABLE with locations
- **Failure mode:** A computed channel mints a grant; `"*"` lets a hand-added channel past the Host's subset check
- **Observable:** AC-13, AC-45
- **Evidence:** FACT (#1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:31@2044f22e768cbe689d64a50020ac88a1ed3f2424`). DESIGN (r16, §10 B-10.3).

Independence: A16 runs after A3 and before A4–A7: a refused envelope never reaches them, and a well-formed one has no authority until they pass; its `Bind` branch calls A5's `source_ok`. A4 (eligibility) and A8 (navigation) are separate rules with separate
manifest keys; A5 and A6 are separate checks (only A6 separates a same-origin A→A2 pair), and
neither has discriminating natural-timing evidence yet (B-7); A7 runs only after A3–A6 and A18's first comparison pass, outside A18's fence, and its Allow closure enters A18's transaction (§10 Q-14);
A10 decides the verdict, A14 only covers flagged sites and never widens A7's grants; A12 is
independent of A6 (a renderer-side epoch check cannot stop the page's raw listener). A20 runs
after A6 and before A18's capture, and has no edge to A7: a numeric id never reaches Guard. A22
runs after A6 and before A20, because A20's refusal is an answer that carries a number, and it
moves the watermark before A18's capture (§4.4 step 3a; r17 removed its live slot). A21
runs after A6 on `consumed` only and feeds A12's ledger. A23 feeds A10 and A14 and has no edge to
the Host's run-time rules, which compare recorded digests only. A24 reads A12, A18, A21 and A22 and
changes none of them: it says which of their outcomes is posted. A25 feeds A7's window selection and
W3's per-view policy, and W3's opener reads the preload at its `rel`; it has no edge to A10's verdict. A26 has no edge to any Host rule: a call that
is never issued meets none. A27 feeds A7's grants, and A25 never reads it. A15
has no authority: a document the gate wrongly selects still has every call refused without
an epoch (A4), and one it wrongly skips loses only its preload API (AC-25 detects both).

### 4.2 Trust model: three Host rules instead of three worlds

1. **No IPC authority or Host-delivered data exists only in preload code.** The page can do
   whatever the preload can and read whatever the preload receives; the Host grants exactly
   the literals `keld migrate` generated for this window and this preload digest. A preload
   that may narrow what the page can cause or see is flagged (§4.8) and its window receives
   grants only with an attestation bound to the preload and main-code digests. The epoch nonce is page-readable (§2, §10
   Q-1(c)): a freshness/correlation tag for the current Host-qualified document, not a secret
   and not authentication; it conveys no authority. Authority comes only from the actual
   top-level event source, the current native epoch, the parsed `Source`, the Webview
   principal, the Host-owned literal `el:` grants, source/digest eligibility and the
   authenticated Bun role. A matching nonce never proves preload provenance or an isolated
   world.
2. **The Host decides by event source, document and epoch, not by the JavaScript world.**
   Admission = top-level event ∧ current nonce of the document qualified at commit ∧
   per-call `Source` scheme/origin/root check (§4.4 step 3; never full-URL equality, never
   a comparison of opaque origins) ∧ literal
   `el:` grant. Exception: `window.keld.invoke` routes only KEL-142's declared Echo channel
   `1` after the same identity steps (§4.4); it is not an `el:` grant.
3. **Navigation and eligibility are Host policy** (§4.5, §4.6), not preload behaviour.

Electron uses two separate boundaries: IPC sender validation by frame/origin (security
checklist item 17) **and** context isolation between page and preload ("helps prevent the
website from accessing Electron internals or the powerful APIs your preload script has
access to", `docs/tutorial/context-isolation.md` at `v45.1.0`). Route D keeps the first and
gives up the second; it is equivalent to Electron only where rule 1 holds for every preload
capability, and that is what the classifier and attestation decide.

**Accepted divergences** (each becomes a T-1 scoreboard entry; this list is the one owner):

1. Same-realm `exposeInMainWorld`: no copy, no function proxy; the page receives the
   preload's own function objects (and their source text via `Function.prototype.toString`).
2. The page reaches every granted channel directly, with any codec-valid arguments
   (#1190: ≤ 4096 bytes, Host-opaque), bypassing the preload. A payload that is not codec-valid
   is refused by Bun's receiving decoder, not by the Host (AC-37 (g)).
3. Preload text and `process.argv` are treated as page-visible: exposed preload functions
   are page-reachable objects whose text `Function.prototype.toString` returns, and every
   preload use of argv after page code starts runs on page-replaceable built-ins. No secrets
   belong in `additionalArguments`; every argv read is flagged (§4.8 rule 2(c)).
4. Every inbound Host→renderer post to the window is page-visible through the page's own
   `chrome.webview` `message` listener — including replies to other callers, payload
   arguments a preload listener drops, and channels the preload never subscribes to (§10 Q-12).
   The page can also post a `consumed` for any delivery it sees or predicts; that releases no
   credit before the Host's own half of the release (§4.4 rule 4): page acknowledgments are
   never authority, and a `refused` report reaches Bun only with a registered code and the
   registry's text (§4.4 rule 5).
5. Same-origin iframes reach `top.<key>` and `top.keld.invoke` and are indistinguishable
   from the application (§4.7).
6. `process.contextIsolated` is `false` while `contextBridge.exposeInMainWorld` keeps
   working. Electron couples the two: `exposeInMainWorld` throws "contextBridge API can only
   be used when contextIsolation is enabled" unless the frame's `context_isolation`
   preference is set (`v45.1.0` `electron_api_context_bridge.cc:1145-1169`; `v44.2.0`
   [Electron v44.2.0 context-bridge source](https://github.com/electron/electron/blob/v44.2.0/lib/renderer/api/context-bridge.ts#L3-L11)), and `process.contextIsolated` is that same
   preference (`renderer_client_base.cc:236-237`). The facade MUST NOT report isolation it
   lacks (AC-23), and `keld migrate` constant-folds `process.contextIsolated` to `false` when
   it computes reachable sinks, so the branch the application actually takes is the one
   granted. Breakages, reported by `keld migrate` as blocking findings rather than
   discovered at run time: a preload that asserts isolation (`if (!process.contextIsolated)
   throw …`) throws; a non-isolated branch that relies on `nodeIntegration` (`require` of
   Node modules in the page) does not work, because Keld provides none.
7. A page can replace its own exposed key, or forge a `message` event that sets the
   bridge's `epoch` before the real one arrives, clears `outstanding` or raises `seen` (§4.3), or
   take the bridge's next number with a raw `send`, so that the bridge's own send is a duplicate and
   never reaches Bun (§4.4 step 3a), with no diagnostic if the raw record ends `consumed`. A raw
   number far ahead uses every number below it: a bridge post of a used number gets no answer at all
   (r17, §10 Q-17), so the bridge stays busy, its later `send`s are local `recordBusy` and a pending floor
   `invoke` stays pending, until a result for a higher number settles it as outcome-unknown, a
   `route-state` ends the role or the document ends; at `4294967295` they stay closed until a new
   document (AC-38 (f), (n)). The same rule lets a raw post with a higher number make the bridge report
   outcome-unknown for a genuine call that is still running (AC-35 (c)). This is self-harm only, inside one document:
   the raw post is an ordinary send under its own grant, and the Host's ledger charges it and
   nothing else. It is not §10 Q-1 (d)'s dropped call, which covers the bridge's own `recordBusy`;
   whether the #540 owner accepts it is §10 Q-17.
8. AC-1's preload trust root and rule 1's digest both rest on the unowned Windows trust root
   (§10 B-4).
9. While a top-level navigation is pending (§4.4 in-flight hold) the Host delivers no reply or
   event to the old document; anything due then is discarded at commit — for example an
   `invoke` issued from a `beforeunload` handler never resolves. Electron keeps delivering
   to the old document until the swap. A navigation still pending at `NAV_TERMINAL_BOUND`
   ends with the current document FailedClosed without `onLoss` (§4.4 rule 2 (ii)), and a
   newer document that committed while an older navigation stayed pending is FailedClosed
   with it (rule 2 (iii)); Electron has no such bound. AC-24; T-1 scoreboard entry.
10. The app preload runs in every Host-served `file:` top-level document of the window that
   is not an error page, entry or not, and never in an allowlisted remote (non-`file:`)
   document or an error page; Electron runs it in every document of the `webContents`
   (§4.3, AC-25). T-1 scoreboard entry.
11. While one `send` is outstanding in a document (from its post until its `send-result` or
   a `route-state` that ends its role, §4.3;
   #540 `bound.limits.send_records: 1`), another `ipcRenderer.send` there is a **dropped
   call**: the adapter detects `recordBusy` synchronously before posting, and the void
   `ipcRenderer.send` returns `undefined` and emits exactly one bounded renderer-local typed
   `recordBusy` diagnostic (#1154 §4.7's policy, whose diagnostic is Host-private there but
   renderer-local here, because the page-world bridge decides and posts nothing). No v2
   `send` is posted, no Bun handler runs and no credit is consumed; it is not a queued call
   or an Electron-equivalent send. The #540 wire owner accepted this as a selected
   first-proof compatibility divergence (§10 Q-1(d)); #1122 §4.10 permits void APIs and late
   failures as internal diagnostics ("Synchronous local error before admission";
   "Finite-capacity refusal … explicit Keld behavior, not unqualified Electron parity").
   The renderer's `outstanding` bit is the same-document check only, not the role quota:
   #540 §4.8 keeps one DATA record per direction across the authenticated role (at most one
   per document), so the Host/role ledger refuses a second reservation from another window
   on the same role (AC-27), with no per-window quota, backlog or replay. Role-global
   exhaustion is detected only at the Host, which answers with that message's `send-result`
   (`refused`, `KELD-WV-011`, §4.4) and #540's exact release; no JS throw is fabricated. Whether a real application loses required
   behaviour this way is T-6's send-capacity qualification gate (§6). Electron's
   `ipcRenderer.send` has no such refusal in its JavaScript layer (`v44.2.0`
   [Electron v44.2.0 ipc-renderer source](https://github.com/electron/electron/blob/v44.2.0/lib/renderer/api/ipc-renderer.ts#L9-L11) L9–11). AC-27; T-1 scoreboard entry.
12. **Proposed, not accepted until §10 Q-18** (r17: the r16 review accepts it as a route-D availability limitation,
   pending the GH-467/GH-484 security owner). A page can stop one of its own exposed-API calls
   before the preload function runs. Page and preload share one realm, so a page-side wrapper, a
   replaced key where the property allows it and a call never made all look the same to Keld: no
   post exists, so the Host sees nothing and can report nothing. This is availability, not privilege
   (AC-42), and Keld promises no delivery of a call that was never issued. It is not divergence 7's
   case: there the preload ran and the bridge posted, a raw post had taken the number, and the Host
   holds the post (AC-38 (d)).
13. **Proposed (r17, §4.8, window identity).** The Host loads the preload a window's row configures,
   never a run-time preload path: an application that computes or overrides `webPreferences.preload` when
   it creates a window gets the row's preload, where Electron loads the one passed; the pinned draw.io's
   `Object.assign({…}, opt)` at `electron.js` L748 would be such a site if the GH-497 owner admits a form that
   ties its preload to it, and until then it has no row at all (§4.8 item 7, r17r). `keld migrate` reports each such site. A main that
   Bun runs without a consumable source map has no site, and its windows get no grants. T-1 scoreboard entry.
