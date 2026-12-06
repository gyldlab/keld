# Spec: Windows WebView2 preload compatibility through a Host-enforced declared facade (GH-1184 W1, route D)

Status: draft (revision r17 applies 0monish's review of r16 at `6ab2dc9d`, [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), which unblocks
nothing: B1–B8, B10 and the cross-owner decisions stand, and this stays a draft. Decision 1 rejects r16's `title`
selector, so §4.8 now carries W1's proposed creation-site identity, with a `site` field in `Create` for GH-531, a
`windows.<w>.sites[]` grammar for #541/#1191, a re-map rule for GH-497 and a per-file digest in KEL-19's census, and
every route-D site stays UNRESOLVED with zero grants until those owners record it (§4.8, §3 condition 6, §10 Q2);
decision 2 makes a used sequence number silent, merging matrix rows s3 and s4, and the bridge settles a post that a
raw post's number overtook when a higher result arrives (§4.3, §4.4, AC38, §10 Q17); decision 3 accepts Q14's order
as the implementation target with four race interleavings (AC33 (i)); decision 4 selects B9's two-post re-answer,
with `ready` recomputed per post (AC29 (j), (k)); decision 5 accepts Q18 as an availability limitation pending its
owner; decisions 6–8 narrow B10's `__dirname` rule, Q15's census and Q16's generated mapping; a new blocker B11
records that rule 3 leaves reviewed channels no carrier; and the review's Windows negative controls and Microsoft's
asynchronous-post fact are mapped (§7, §3 condition 5); with a whole-spec sweep of what changed; an isolated
review of the r17 draft then corrected the `site` field to the path Bun reports, the BOM vector, the
`Reflect.construct` fact, AC14's pre-r17 branches, the collision fields and the pinned draw.io main window's
provability (§4.8, §10 B10.2), AC33's comparison mutants and B11's reading of rule 3, fixed before push;
the Windows continuation review aligns AC29 (i)'s pass counts and one-use-latch mutant with B9's selected
two-post proposal, preserving its open owner/native gates;
revision r16 records two owner dispositions and answers CodeRabbit's §4.3 follow-up:
[#540 comment 6544878084](https://github.com/gyldlab/keld/issues/540#issuecomment-6544878084) keeps T2 and T3 blocked and refuses one no-reply rule, so §4.4
gains W1's proposed response matrix and §10 Q17 records what the reply settled and what it left open
(AC40, AC41), and page-side call suppression moves to its own item (§10 Q18, AC42, divergence 12);
[#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045) keeps T5 blocked, so the window key becomes one pure Rust function
over the raw `title` and preload path in `Create`, `keld migrate` executes nothing, computed channels
are UNENUMERABLE and every key has a decision row (§4.8, §10 B10, AC13, AC43–AC46); §4.3 names who
captures each intrinsic (AC02); §10 B8 records rpipaliya's OCR rerun; with a whole-spec sweep of all
of that and of C1–C9; an isolated review of the r16 draft then found that W3's rule 2 and #541 still
read against a `title` selector (§10 Q2), that `rel`, the preload read, adoption and W2's build path had
no owner (§4.8, §4.10), and defects in the matrix, the T4 split and two owner notes, fixed before push;
revision r15 answers 0monish's OCR r14 review of `6ff95f1b`: the Host answers a
number at most once while it is live, so a raw duplicate cannot settle the bridge's `send` or floor
`invoke`, the bridge numbers past what a raw post took, and the Host posts one `ready` per role
(§4.4 step 3a, rule 1 and the ordering table, AC38, §10 Q17); `keld migrate` writes only GH-497's closed output set, and the `mainDigest` list
is KEL-19's read-only census (§4.8, AC39, §10 Q15, B10); with a whole-spec sweep of both defect
classes and of C1–C9;
revision r14 answers 0monish's OCR r13 review of `e9b95d0c`: `mainDigest` now
covers every declared preload, so another window's preload edit invalidates an attestation
(§4.8 rule 3, AC32); the Host checks a consumer `Refused` against #1190's registered codes and
forwards the registry's text (§4.4 rule 5, AC36, §10 Q16); the Host checks the floor's numeric
channel (§4.4 step 3', AC35); with a whole-spec sweep of every raw v2 field and every
page-supplied value that reaches Bun or a diagnostic (AC37);
revision r13 answers 0monish's OCR r12 review of `eae63da8`: any condition on a
path to a sink gates, not only a page-input branch (§4.8 rule 2, AC31); attestations and verdicts
also bind the main-process code inputs (§4.8 rule 3, AC32, §10 Q15); a forwarded message carries the
ticket and crosses the final admission fence W3's eval result uses (§4.4, AC33, proposed, §10
Q14); the bridge decodes before it dispatches, so a malformed value is `refused`, never
`consumed` (§4.3, AC34); with a whole-spec sweep of those classes and of C1–C9;
revision r12 answers 0monish's OCR r11 review of `73553fc2`: a stale same-root
`bind` the Host cannot tell from the current document's (new blocker §10 B9), a forged `consumed`
for a real delivery (reusable credit needs the page receipt and the Host-observed post, §4.4
rule 4), a send stranded by a Bun role retirement and a throwing listener that skipped its
`consumed` (§4.3 bridge terminals), with a whole-spec sweep for the same four defect classes;
revision r11 applies the #540 wire owner's Q1 decision, [#1307 comment 6532691875](https://github.com/gyldlab/keld/pull/1307#issuecomment-6532691875):
unchanged CompatV2 over WebView2 WebMessage strings, `bound` answering a verified `bind`, a
page-readable `document` nonce that is a correlation tag only, and one send record per
direction across the role (§10 Q1, RESOLVED);
revision r10 answers 0monish's re-review of `9bc56726` — `KELD-GUARD003` keeps
#1191's frozen text, and a browser-process exit ends the session instead of reloading, through
W2's `AbnormalExit` as #1280 r16 D8 (`be9e9e56`) latches it; a review of the r10 draft found one P2,
that terminal assumed rather than cited, fixed before push, and a whole-spec defect-class sweep
(C1–C9) then corrected the remaining instances before push: W3's current rules at #1311
`1db53482` (B19's cancel of page-initiated `file:` navigations, Q22's delivery condition,
attribution by causal proof), negative controls that could not turn RED, task staging, one
handler per WebView2 event, and citations;
revision r9 answers 0monish's re-review of `e381bba2` — a sink grants only
the `ipcMain` registration kinds it dispatches to, and the bridge speaks only #540's CompatV2
grammar; an isolated review of the r9 draft found three P2s and seven P3s, fixed before push;
revision r8 answers 0monish's review of `0e0a909b` — main-IPC sinks only by
dispatch; revision r7 answers rpipaliya's reviews of `d7c9bdcb` — query comparison, window keys,
bounded hold exit, OCR gate — and the r5 round's open items: AC25 (f) outcomes, the hold's
navigation attribution, the `pushState` residual and the byte-exact query; an isolated review
of the r7 draft found four P1s, fixed before push; r6 after isolated reviews r1–r3 and pre-post round r4 of the #1184 B2
amendment, and rpipaliya's review of `043170ca`; r3 is `a765b4a5`, r4 is `043170ca` — rebased
from local `2ae5aedd`/`e5870822` onto `06718ac1` — and r5 is `27d81e66`/`53ec78e8`)
Linear: GH-1184 (GitHub tracker under #517; parent program #1182 W1; renderer epic #483) ·
Owner: @amishabenramani (real Windows operator) · Updated: 2026-11-01 (r17 oracle correction)

Code citations are at `origin/main` `457a9c3b37f71179f167bd1f8c706c461cc4c479`. W2 and W3
citations name the head each was read at; r15 re-read the task, blocker, ticket and fence sentences at
#1280 `421b0125` (r19, merged to `main` as `231a212a`) and #1311 `17bc89fb` (r17, pushed, though its Status line still says local draft):
they hold there except for AC24 (15)'s `CreateWindow` answer and §4.4's transaction order, both corrected
in r15. r16 read #1122 at `d9211a96`, #1172 at `2044f22e`, #1154 at `84fe903e` (the pin the #540 reply
cites; C01 and C21 are unchanged at the PR's head `df22adab`), #1170 at `5e6a8269` and #1311 at
`17bc89fb`; the r16 review also read #1123 at `57280204` and GH-531 at the code pin. GH-497 is read at #1172 `2044f22e`: `Status: approved`, an owner-delegated source-contract
approval of exact `984c355a`, whose rows the pin keeps unchanged, and "not independent review or
runtime/merge approval"; implementation stays gated and the PR is a draft marked DO NOT MERGE. Neither
it nor its architecture 04 errata are on `origin/main` `0f512846`, whose architecture 04 §2 still
lists the pre-GH-497 outputs.
Device
evidence is one runtime and one OS build: WebView2 Evergreen `156.0.4314.50` on Windows 11
`10.0.26300`, `webview2-com(-sys) 0.38.2` (SDK 1.0.3650.58). Evidence runs live in
keld-research PR [0monish/keld-research#34](https://github.com/0monish/keld-research/pull/34):
note `library/host-platforms/264-webview2-preload-isolation-route.md`, runs
`gh1184-webview2-preload-isolation-2026-10-29` (P1–P3) and
`gh1184-route-d-host-rules-2026-10-29` (E5; `results.json`, per-trigger `p1-exec-*.json`,
probe host `src_main.rs`). E5 ran **only** `https://` virtual hosts mapped with
`DENY_CORS`, qualified documents by URL text, and its stale-document attribution statistic
had an **empty at-risk set** (§10 B7). The `NavigateToString`/`file://` Source facts come
from keld-research run `gh1184-message-source-2026-10-29`: `source-v1` (runs 1–3 identical,
same runtime and OS) and `source-v2` (same shape: `Source` under
`pushState`/`replaceState`/hash changes and an entry URL with a query), each with
`original-SHA256SUMS` and the probe source. The route-D device evidence and its
framework-level correction are recorded on
[#1184](https://github.com/gyldlab/keld/issues/1184#issuecomment-6500027152); route D itself
is the proposed decision of §10 B2. Electron
behaviour is read from source at `electron/electron` `v45.1.0` (commit `45d20ec0`) and
`v44.2.0` (commit `aa650d74`; the pinned draw.io declares `electron ^44.2.0`). This draft
authorizes no production code, no permission and no public API. Implementation starts only
after an exact-content `Status: approved` decision, the review gates in §8 and the blocker
list in §10 are cleared.

**Independent OCR review gate — pending.** The patched high-effort native OCR review at
`d7c9bdcb` (job `4a4273b4-3baf-467f-869f-d6ff91674a08`) finished `completed_with_warnings`:
round 2 failed because the host-agent relay timed out. Its two findings are recorded and
answered in r7 (window-key collisions, §4.8; bounded hold exit, §4.4 rule 2), but it is not
a warning-free complete review. Before exact-content approval, OCR is rerun on the
then-current head with every round successful and its findings are reconciled against the
review threads (§10 B8). rpipaliya's rerun at r7's head `0e0a909b` (job
`a89efaa4-10a6-436b-a335-48e1301de0a1`) finished `completed` with 0 warnings, but the spec has changed
since, so the gate stays pending.

This is a **framework mechanism for every Electron application on Windows**. No rule below
names or special-cases one application. The pinned draw.io Desktop preload
(`jgraph/drawio-desktop@2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e`,
`src/main/electron-preload.js`) appears only as qualification evidence, including where the
classifier in §4.8 flags it.

## 1. Goal & non-goals

An Electron application migrated with `keld migrate` runs its `contextIsolation: true`
preload against Keld's `contextBridge`/`ipcRenderer` facade inside a Windows WebView2
window, with the facade present before the first inline page script, while **every**
renderer-to-Host call is admitted by the Host alone: top-level `WebMessageReceived`, the
current per-document epoch nonce of a document whose identity was decided once at commit, a
browser-stamped `Source` that passes the per-call scheme/origin/root check (§4.4 step 3), and
an exact literal channel grant that `keld migrate` generated into `keld.permissions.jsonc` for
that window and that preload digest. Navigation is a manifest-declared, Host-enforced policy
separate from document eligibility. A preload that may narrow authority or hold
Host-delivered data in its own JavaScript is flagged statically by `keld migrate`; its window
receives no grants unless the developer attests, for that exact preload digest and that exact
main-code digest (§4.8 rule 3), that every flagged site narrows nothing. Without an
attestation nothing degrades silently, provided the recorded verdict is current — it is bound
to both digests and recomputed by release builds (§4.8 rule 3); with an attestation, a wrong
attestation silently loses the narrowing.
Default-deny is unchanged.

Observable outcome: on a real Windows device, a migrated application's page sees its
preload-published API at first inline, a granted call the page issues produces exactly one Bun
handler entry, and every forged, stale, framed, ineligible-document or ungranted call produces zero
Host/Bun effects with a typed refusal.

Non-goals:

- Any JavaScript-world separation on Windows. Route B (CDP `Page.createIsolatedWorld`
  behind a page `debugger;` pause) is named only as the documented escalation for gating
  preloads; it is out of scope and has no approved spec.
- macOS/Linux preload worlds (#484/#1155, KEL-142 own macOS); `<webview>` tags; a second
  bridge or transport beside the `window.keld` floor; Host-owned popup windows.
- The Windows preload source-integrity trust root (see §10 B4: unowned).
- Arbitrary dynamic `contextBridge` graph parity, `sendSync`, `MessagePort` transfer,
  multiple preloads per window, Electron `webContents` navigation events.
- Conformance score changes (#464/#567 own cells; nothing here flips a row).

## 2. Spec refs

Governing architecture: [03-security](../architecture/03-security.md) §1 (webview principal
= host WebView id + navigation generation; guard before handler), §2 (`windows.<w>.channels`
block; the vetted path/URL scope matcher for manifest scope patterns, 03 §2 "Path and URL
scopes", which T0 amends to name the `file:` URL owner beside it — see the deviations below), §4.3
(navigation allow-lists; remote-content windows get `channels: []`);
[04-electron-compat](../architecture/04-electron-compat.md) §1 (`keld migrate` generates
`keld.permissions.jsonc`), §3 item 3 (`contextBridge` "mapped to real isolated-world exposure
where the engine supports it, **documented emulation otherwise**" — route D is that
emulation); [05-webview-and-native](../architecture/05-webview-and-native.md) §1 (Windows is
direct COM) and §2 (`window.keld` bridge contract).

Deviations this spec records (all land in **T0**, the PR that approves this spec):

- Architecture 04 §3 says preload files "run in the webview before page scripts, same as
  Electron". On Windows under route D the preload runs **in the page's main world** and is
  not a security boundary. T0 adds that sentence to 04 §3 item 3 and 05 §1, and adds to the
  03 §6 honesty ledger: "Windows preload isolation is not provided; authority is
  Host-enforced per call; the page sees every Host→renderer post to its window;
  `process.contextIsolated` is `false` there; the document nonce is page-readable there, a
  freshness/correlation tag, not a secret or authentication". The accepted divergences are listed once,
  in §4.2.
- Architecture 03 §2 says path and URL scopes "share one vetted-pattern matcher". That
  matcher (`keld_guard::path_in_scope`, `lib.rs:1276-1293`) is byte-exact, case-sensitive and
  non-decoding ("This is not URL normalization", `lib.rs:778`), and it is private behind
  `evaluate`, which refuses webview principals with `KELD-GUARD006` (`lib.rs:790-792`). It
  cannot decide `file:` URL membership without changing its lexical contract for every
  grant, and a byte matcher would refuse Chromium's percent-encoded or mixed-case canonical
  `Source` for a root with spaces or non-ASCII characters. T0 (or W3 #1185's T0, whichever
  lands first) amends 03 §2 to name **two** owners: the scope-pattern matcher for manifest
  scope patterns, including non-`file:` `web.navigation.allow`; and keld-guard's
  `file_url_root_relative` (W3 #1185 §4.4) for "`file:` URL → admitted-root membership +
  components", used by W3's resource serving, W1's per-call `Source` rule and W1's in-root
  `file:` navigation decisions.
- Architecture 03 §2's manifest example shows `"el:*"`; #1191 AC2 forbids wildcards. This
  spec follows #1191. Owner action: #541 (manifest owner) corrects the example; T0 links it.
- KEL-142 §5.1 forbids a page-callable relay that carries the document nonce. Route D's
  bridge **is** such a relay on Windows (§4.2). This is a **required KEL-142 amendment for
  Windows** needing KEL-142 owner sign-off before approval (§10 B1).
- #540 (#1122 `d9211a96` §4.2, `docs/specs/gh540-compat-ipc.md:163`) says the document nonce "stays private to native/isolated
  world". On Windows route D it does not: the bridge runs in the page's main world, so page
  code can read `bound.document`, inspect every raw Host post and send a raw v2 envelope. The
  #540 wire owner's decision (§10 Q1(c)) keeps the same 32-lowercase-hex field on route D as a
  freshness/correlation tag, not a secret and not authentication, and forfeits that sentence
  for route D only; it remains the rule for the isolated macOS path. The decision requires the
  sentence to be qualified in the #540 spec (a #1122 edit, its owner's) and in the
  security/compatibility ledger (T0's 03 §6 line above). It does not approve B1.

| Existing owner (reuse, no duplicate) | Exactly what this spec consumes | Decision |
| --- | --- | --- |
| [#1191 GH-552 exact channel grants](https://github.com/gyldlab/keld/pull/1191) (**open draft**) | AC1 opt-in `"$keldWindowChannelGrants": 1`; AC2 exact decoded `el:<c>` literal; AC3 Host-bound window selection; AC4 `RendererChannelQuery`/`RendererChannelPermit`; AC5 `KELD-GUARD003`; AC6 zero-allocation Allow inside the one `dispatch_privileged`; AC8 final identity recheck, with §4.4 step 2's identity refusal before a grant miss; T4 narrow `keld-core` forwarder. | Reused unchanged. Windows supplies `Principal::Webview` and the borrowed window grants; the forwarder is #1191 T4's, not a second one. |
| [#1192 GH-542 checked navigation binding](https://github.com/gyldlab/keld/pull/1192) (**open draft**) | §4.2 `NativeDocumentPhase` transitions and checked `u32` generation; §4.4 application-document eligibility (verified stage/package resource identity under #499/KEL-102, never URL text) and its zero-queue early `bind` ("zero queued Bind/Invoke/Send/Consumed", #1192 `cd30f997` §4.4, `docs/specs/gh542-native-document-dual-world-binding.md:133`); N11 commit tied to an allowed attempt; N15 Bun restart keeps the document; N16 one generation in stamp and principal; N21 Windows UNKNOWN. | Reused as the state and eligibility model; this spec is the Windows oracle. Divergence: one realm on Windows, so §4.3's two realm credentials do not exist; the epoch nonce is page-readable and is a correlation tag for the current document, not authentication (§4.2 rule 1, §10 Q1(c)). |
| [#1154 GH-467 facade](https://github.com/gyldlab/keld/pull/1154) (**open draft**) | §4.5 `IpcRendererFacade`/`ContextBridgeFacade`; §4.3 graph bounds (they are the only bounds; this spec adds none); §4.7 fail-closed early-call policy: void return, **zero queued work, no replay**, one typed diagnostic (Host-private in #1154; renderer-local on route D, divergence 11); C09 emitter semantics. | Reused as the one TypeScript facade; only the transport adapter is engine-specific. Divergence: same-realm `exposeInMainWorld` (no copy/proxy). |
| [#1190 GH-544 codec](https://github.com/gyldlab/keld/pull/1190) (**open draft**) | V1–V8; 4096-byte bound; synchronous refusal of functions before send; Host-opaque bytes. | Reused unchanged; the bytes travel as #540's `payload: JsonBytes` (a JSON array of byte values) inside the CompatV2 envelope, never base64url (§4.4). Its page-side refusals bind only the bridge: Bun's receiving decoder and argument adapter hold them against a raw post (AC37 (g)). Its registered codes, once allocated, are §4.4 rule 5's set (§10 Q16). |
| [#1155 GH-484 preload runtime](https://github.com/gyldlab/keld/pull/1155) (**open draft, macOS-only**) | §4.2 wrapper and `process` subset; AC05 throw handling; **AC08 SHA-256 source digest** verified outside the writable package tree. | Wrapper reused. The AC08 digest is reused as the key that binds classifier verdict and grants (§4.8). AC07/AC08's trust root is specified for macOS only; Windows has **no owner** (§10 B4). |
| [KEL-142](kel142-macos-renderer-bridge-api.md) §4.1 | `window.keld.invoke(channel: u16, payload)`; frozen; one pending invoke; routes exactly the declared Echo channel `1`. | Reused as the Windows public floor; admission in §4.4. §5.1 needs the amendment above. |
| [GH-540 spec PR #1122](https://github.com/gyldlab/keld/pull/1122) (**open draft**) `keld.wv-link` v2 | CompatV2 `RendererToNativeV2`/`NativeToRendererV2` forms (`d9211a96` §4.5); fixed `bound.limits` ceilings, "not fresh spendable credit" (§4.5); reservations and terminal release (§4.8); `decode_wv_link` stays the one Rust decoder. | Consumed as the **only** grammar, through that one decoder in CompatV2 mode; no v1 path, no added kind. Windows-specific, set by the #540 wire owner's decision (§10 Q1, RESOLVED, [#1307 comment 6532691875](https://github.com/gyldlab/keld/pull/1307#issuecomment-6532691875)): WebMessage string carriage; `bound` answers a verified `bind` (the landed macOS v1 request→response order); the `document` nonce is page-readable on route D; `send_records: 1` kept. The Windows carriage/handshake vectors are appended to #1122 §7.1, not a parallel owner (§7). |
| [GH-497 first-proof `keld migrate` output](https://github.com/gyldlab/keld/pull/1172) (**approved source contract at exact `984c355a`; draft PR, DO NOT MERGE, not on main**) | M01 default analysis: zero writes, child processes and executed application or config code; M02 `--write` preimage and rollback; M04 and the closed output map; M07 literal grants; M10 and the forbidden outputs: `keld.build.ts`, `keld.compat.ts`, the Bun alias and tsconfig/jsconfig Electron mappings are not generated (#1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:25-34,50-63,73,81,91`). | Binding on every migrate write here (§4.8 output contract); `--write` is not permission to run config code (§4.8 **Window identity**, item 7). Its three-file set is consumed unchanged; W1's own manifest keys are not in its map (§10 B10). |
| `crates/keld-wv/src/webview2/mod.rs`, `guarded_navigation.rs` at `457a9c3b` | `create` ordering (`mod.rs:3521-3632`); `GuardInstalled` mint (`guarded_navigation.rs:50-154`); deny-all `NewWindowRequested` (`:142-152`); `navigate_initial` (`:161-172`); `NavigationStarting` observer (`mod.rs:2278-2297`); empty `AdditionalBrowserArguments` (`mod.rs:1432-1441`); devtools `cfg!(debug_assertions)` (`mod.rs:3583`); media principal with generation `0` (arch 03 §4.3). | Extended inside the same mint; one generation source feeds media and channel principals (§4.5). |
| `crates/keld-guard/src/lib.rs:136-146, 625-628, 784` | `Principal::Webview { id, generation }`; `PermissionsManifest` ignores `windows`; `evaluate` + the vetted scope matcher (`Scope::pattern`, `lib.rs:218`). | Consumed; non-`file:` `web.navigation.allow` entries use that matcher's grammar (`file:` allow forms are W3 rule A″'s, §4.6). That matcher (`path_in_scope`, `lib.rs:1276-1293`) is a byte comparison — no percent-decoding, no case folding (arch 03 §2; `lib.rs:778`) — and is reachable only through `evaluate`, which refuses webview principals (`KELD-GUARD006`); so it is **not** the `file:` owner (§2 deviation above). |
| `keld-guard` `file:` URL → root-relative components parser `file_url_root_relative` (W3 #1185 spec, PR #1311 at `1db53482` (r14, open draft), §4.4), built on the guard-owned Windows package grammar (`validate_windows_package_component`, `lib.rs:951`; ordinal case-insensitive comparison as in `validate_windows_package_paths`, `lib.rs:975`) and, for the Host-admitted root, `validate_fs_component` (`lib.rs:933-938`) | One percent-decode; empty authority only; `.`/`..` refused and interior empty segments collapsed (R6); drive and leading components equal to the admitted root under ordinal ignore-case (R7), the root spelled once from the retained handle's final long path; every remaining component through the package grammar and NFC (R8); a relative path over 100 bytes (R9) or a `.lnk` leaf (R10) refused; query and fragment cut before component matching; the raw query is returned for the allow match (byte-exact, §4.6 rule 3). | **The one owner** of the `file:` path-inside-root decision for W3 (resource serving), W1's per-call Source rule (§4.4 step 3) and rule A″'s `file:` navigation membership (§4.6). The same owner exports the **one component equality** (per-component NFC + `CompareStringOrdinal` ignore-case, the R7 class): W3's allow-form matching, Host-attempt attribution and every W1 comparison of components call it (exported as `keld_guard::components_equal`, W3 §4.6 rule 2 at `1db53482`). W1 adds no `file:` URL matcher and no equality of its own: `keld_guard::preload_rel` (§4.8) reads an OS path, not a URL, and compares with that same equality. Until W3's spec is approved this is a dependency (§10 B5, B6). |
| Today's app load path: `crates/keld-core/src/app_session.rs:3653` (`NavTarget::Html`) → `crates/keld-wv/src/webview2/mod.rs:3654` (`NavigateToString`) | A string-loaded document reports `Source = about:blank`, `location.origin = "null"` (source probe, 3/3). | **Must change for route D** (§4.6a): the application document MUST be loaded from a Host-identifiable URL. Which path — exact `file://` under the KEL-102-verified package root (W3 [#1185](https://github.com/gyldlab/keld/issues/1185) file-origin navigation/containment) or a Keld-owned virtual host — is decided by #1192/KEL-102 and #1185 (§10 B6). |

Microsoft documentation relied on (retrieved 2026-10-29):
[`AddScriptToExecuteOnDocumentCreated`](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2#addscripttoexecuteondocumentcreated),
[`WebMessageReceived`](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2#add_webmessagereceived) (top-level only; frames use [`ICoreWebView2Frame2`](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2frame2#add_webmessagereceived)),
[`WebMessageReceivedEventArgs::Source`](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2webmessagereceivedeventargs#get_source) ("the URI of the document that sent this web message"),
[`NavigationStartingEventArgs::Cancel`](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2navigationstartingeventargs#put_cancel) (about schemes cancellable unless `msWebView2CancellableAboutNavigations` is disabled; frame srcdoc cancellation ignored),
[`IsRedirected`](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2navigationstartingeventargs#get_isredirected),
[`ContentLoadingEventArgs::IsErrorPage`](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2contentloadingeventargs#get_iserrorpage),
[`PostWebMessageAsString`](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2#postwebmessageasstring),
[frames concept](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/frames).
All methods used exist in the pinned `webview2-com-sys 0.38.2` bindings.

## 3. Acceptance criteria (binary, each becomes a test)

Each negative control changes exactly one rule; a row that lists several runs them as
independent single-fault mutants, each in its own process. "Zero effects" = independent
counters on the app-link writer, the Bun handler and the Host audit log read 0.

Six standing conditions apply to every row (r10 sweep; (4) r15; (5) and (6) r17). (1) T2's bridge is floor-only (§6):
in T2 every call a row calls granted is the KEL-142 floor `invoke` on Echo channel `1`,
"reaches Bun" means one Echo handler entry, and the `el:` forms of the same cells run from
T3/T4 on. (2) W3 cancels every page-initiated top-level `file:` navigation at +0 until its Q27
passes (B19, #1311 `1db53482` §4.6 rule 2) and admits a Host `file:` attempt only in its
header-proven mode (Q22 (a), B18): a `file:` document in these rows is loaded by a Host
attempt (the application's `loadURL`) unless the row says otherwise, and a cell that needs a
page-initiated `file:` commit reads blocked, never pass, until W3 Q27. (3) Every Host test hook
named here (a replayed message, a stamped post, a reply latch's release signal, a held Host
post (`bound` or `event`), a suppressed `route-state`, a held queued admission, a process termination, W3's AC31 budget barrier) is a debug-only `profile-test-hooks` fixture (`keld-wv` `Cargo.toml` features;
`src/lib.rs:3-4` refuses that feature in release builds; `keld-core` forwards it, its
`Cargo.toml:13`), the class W2 D16 uses; no new hook
class. (4) A raw post's sequence number is above its form's watermark unless the row says otherwise:
a reused or lower one stops at §4.4 step 3a, before the rule the row tests. (5) A Host post counter counts
handoffs to `PostWebMessageAsString`, never deliveries. Microsoft: "The message is delivered asynchronously. If a
navigation occurs before the message is posted to the page, the message is discarded" (`PostWebMessageAsJson`,
which `PostWebMessageAsString` "behaves in exactly the same manner as", [`ICoreWebView2` at
1.0.4191.47](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2?view=webview2-1.0.4191.47), retrieved 2026-10-31),
so a successful post is not proof that a page listener ran: every "receives", "sees" or "gets" observable is
counted by the AC26 recorder or the page's raw listener. (6) Until §10 Q2's owners record §4.8's identity
proposal, every view binds no entry (§4.8 **Window identity**): a device cell that needs a non-empty
`windows.<w>` entry bound to a view (an `el:` grant, a preload digest, a navigation allowlist) reads blocked on
§10 Q2, never pass, and its pure-Rust half runs over a stub binding; cells on the floor `invoke` and on
zero-grant refusals run.

| ID | Given / when | Pass observable | Negative control (one fault → RED) |
| --- | --- | --- | --- |
| AC01 First-inline floor | A compat window navigates to the qualified application entry | The first inline page script observes `window.keld.invoke` and the preload's exposed keys, frozen, in the top document (T2 checks `window.keld.invoke`; the exposed keys need T4's wrapper and are checked there). The first-inline controls for equivalent spellings (`index%2Ehtml`, `INDEX.HTML`, a non-ASCII case variant), a non-entry in-root page, a missing in-root file and an in-root junction (AC25 (f)/(h)) and a remote document are AC25. | Install the facade from `DOMContentLoaded` via `ExecuteScript` instead of the document-created registration → first inline sees nothing → RED. (Whether awaiting the registration completion before `Navigate` is necessary is UNKNOWN, §10 Q5; it is not an AC.) |
| AC02 Bridge is not a boundary (r16: the `bind` half T2, `send` T3, `consumed` T4) | A hostile page poisons `JSON.parse`, `JSON.stringify`, `Object.prototype.toJSON`, `Array.prototype`, `Map.prototype`, `chrome.webview.postMessage`, redefines the exposed key (once T4's facade exists), then calls granted and ungranted channels, each raw `send` posted after the previous one's `send-result`, so #540's one `send` record never refuses it first. The held-post hook holds `bound` until the first inline script has finished poisoning, so the bridge's parse runs on the poisoned page; from T4 a Bun fixture's `Deliver` on `a` reaches a preload listener after the poison | Host admits or refuses exactly as for a clean page; the page gains no channel it lacked. The poison does not stop the bridge (§4.3 Intrinsics): its `bind` is answered, `bound` sets its epoch and a floor `invoke` then resolves; from T4 the `event` reaches the listener once and the bridge's `consumed` releases the record once. | Remove the Host literal-grant step, keep the bridge → ungranted channel reaches Bun → RED (tracker negative control (c), AC22). Separately, parse in `wire.inbound` through the global `JSON.parse` → `bound` is never accepted, the epoch stays null and the floor `invoke` rejects not-ready → RED. Separately, build `consumed` through the global `JSON.stringify` → the Host refuses the envelope and the release counter stays 0 → RED. Separately, read listeners through the page-reachable `Map.prototype.get` → the listener never runs and the bridge reports `no-listener` → RED. |
| AC03 Top-level event only | An iframe whose `src` is **the verified application entry URL itself** (the same URL, inside the package root) receives the current nonce from the top document's page script by `window.postMessage` and posts a well-formed v2 `invoke` on Echo channel `1` through its **own** `chrome.webview` (reading `top` directly is INFERRED to throw `SecurityError` between `file:` documents, whose origins Chromium is INFERRED to make opaque; the receipt records it) | Every per-call rule except the event rule is satisfied; it arrives only on `ICoreWebView2Frame2::WebMessageReceived`, which this slice does not register; zero effects. A control: the top document posts the same envelope and it is admitted. | Register the admission handler on `Frame2` too → the iframe post reaches the Echo handler → RED (only the event rule stood between it and the effect). |
| AC04 Eligibility before epoch | `ContentLoading` fires for (a) the qualified application document (the `file:` entry, loaded by a Host attempt), (b) an allowlisted-navigation remote document, (c) an error page at an allowlisted URL (`IsErrorPage == TRUE`), (d) the `about:srcdoc` error page | Only (a) receives an epoch; (b)–(d) enter FailedClosed/`channels: []` with no epoch and every call from them refused. | Each mutant removes one term of the §4.5 mint predicate and is decided by the pure-Rust `wv2_epoch_mint_predicate` (§7), which feeds an otherwise-qualifying input: skip the `IsErrorPage` check → an error page with a status-200 record receives an epoch → RED. Separately, qualify by URL-text equality instead of #1192 §4.4 resource identity → a same-text input with no verified identity receives an epoch → RED. Separately, skip the `NavigationId` match → an input whose `NavigationId` no allowed `NavigationStarting` recorded receives an epoch → RED. On device no cell isolates one term (rule not exercised there; the device cells are defence in depth): for a `file:` document W3's served-record credit already requires an allowed, nonce-attributed `NavigationId`, `served.status == 200` and `!IsErrorPage` (#1311 `1db53482` §4.4), and (b)–(d) have no verified identity at all. |
| AC05 Source rule (per call) | A message carrying the **current, valid epoch** (stolen by a same-process script) arrives with a `Source` that (a) has a scheme other than the committed document's: `about:srcdoc` (the error page — E5 `p1-exec-b.json` 5/5: its `Source` **is** the string `about:srcdoc` and the bridge ran there), `about:blank`, `data:`, `blob:null/…` or `chrome-error://…`; (b) for an `https` application, a different tuple origin (`https://evil.example/…`); (c) for a `file:` application, an empty host but a path **outside** the verified package root (crafted `file:///…/outside/x.html` document that obtained the nonce); (d) for a `file:` application, a non-empty host: UNC `file://server/share/…` on device; `file://localhost/…` as a pure-Rust vector only (Chromium likely strips `localhost`, so it may be unreachable on device) | In the pure-Rust golden vectors against the one parser, each fed the current epoch on the top-level event, each case is refused by the Source rule alone; zero effects. Controls admitted: the committed document's in-root path; a mixed-case or percent-encoded spelling of an in-root path (`file:///D:/APP/INDEX.HTML`, `…/index%2Ehtml` — one identity class under the parser); and, for an admitted root `D:/Keld Test/Ünï/`, Chromium's canonical `file:///D:/Keld%20Test/%C3%9Cn%C3%AF/index.html`; on device each control is a document the Host loaded at that spelling, calling with its own current epoch. On device the negative cases cannot isolate the rule: a top-level document other than the qualified one has had the epoch revoked by its own `ContentLoading` (§4.5), so the `about:srcdoc` error page and an allowlisted remote document are refused earlier (`NoDocument`, defence in depth), and out-of-root, UNC and `about:blank` documents cannot commit under rule A″ and W3's serving; the cross-document race in which a foreign `Source` could carry the current epoch is §10 B7's. These controls test the per-call rule alone; which documents get the preload and an epoch is AC25. | Replace `file_url_root_relative` with a comparison of serialised origins (`"null" == "null"`), keeping the `scheme == file` half → cases (c) and (d) are admitted → RED (the scheme half still refuses (a)). Separately, replace it with a comparison of `Url::origin()` values → every `file:` control is refused, because `file:` origins are opaque and unique (`url` 2.5.8, the workspace's locked version: `origin.rs` L33, doc-test `lib.rs` L852–866) → RED. Separately, keep only the `scheme == file` half of the rule → case (c) is admitted → RED. Separately, compare components case-sensitively → the mixed-case control is refused → RED. Separately, decide membership with the arch 03 §2 byte matcher (`path_in_scope`) against the root's spelling → the percent-encoded non-ASCII control is refused → RED. Exactly one rule decides each case. |
| AC18 Host-identifiable load | The application is loaded with `NavigateToString` (today's path, `mod.rs:3654`) instead of the verified URL | `ContentLoading` reports `Source = about:blank` (source probe 3/3); the eligibility rule mints **no** epoch, and the bridge's `bind` from that document is refused with zero buffered work, zero nonce and zero authority (Host `bound`-post counter 0); every bridge call from that document is refused not-ready, and §4.5's "rule not satisfied" row FailedCloses it and applies `onLoss`, which this fixture sets to `close` (the window closes with a typed error; the startup deadline of §4.4 starts only when a document qualifies, so this fixture ends through `onLoss`, not that deadline). Loaded from the verified URL, the same application receives an epoch. | Qualify an `about:blank` document because the Host "knows" it just loaded the app string → the string-loaded document's `bind` is answered with a `bound` (Host `bound`-post counter 1) → RED. Why it matters: an attacker-reached `about:blank` (E5 trigger a control, measured with the veto off) would be indistinguishable from it; rule A″ cancels that navigation on this fixture, so it is not the observable. |
| AC06 Epoch nonce | A message from the previous document A, replayed by the Host test hook after same-origin document A2's `ContentLoading` (A2 is the application's `loadURL` of the entry, a Host attempt: W3 refuses a `file:` `reload()` until its Q22 (c) and cancels a page reload under B19); or a nonce not byte-equal to the current one | Refused; zero effects; the new document receives its own epoch only in the `bound` that answers its verified `bind` (AC29). E5's 24/24 per variant (12 trials × 2 documents) measured the earlier push at `ContentLoading`: feasibility only, not evidence for that order. Natural late delivery is a separate gate (§10 B7). | Admit by `Source` + generation only → the same-origin A→A2 replay is admitted → RED (tracker negative control (d), AC22). |
| AC07 Not-ready refusal | A page calls an exposed method (T4) or `window.keld.invoke` (T2) before the document's epoch arrived (the AC26 recorder confirms each counted call preceded `bound`'s arrival; the at-risk count must be above 0) | Void APIs return `undefined` and emit one typed local diagnostic (#1154 §4.7's policy, renderer-local on route D, divergence 11; the bridge's typed local error never reaches the page as a throw), `invoke` rejects with the typed not-ready error, **nothing is queued or replayed**; a call after the epoch succeeds. | Buffer and flush on epoch → the early call produces a late Bun entry → RED. |
| AC08 Renderer-side epoch check (**correctness guard, not a security control**) | A test hook posts a reply/event stamped with epoch e₁ through `PostWebMessageAsString` after document B (e₂) committed, bypassing §4.4 rule 1, which would otherwise drop it (AC21), as the E5 variant harness did | The bridge drops it (and drops anything received before its own epoch); B's facade listeners never fire. This keeps stale replies away from B's facade callbacks; it protects nothing from a hostile page, whose own raw `chrome.webview` `message` listener sees every post (AC21 is the security control). | Remove the bridge's stamp check → the stale post is delivered to B's facade listener → RED. |
| AC09 Literal grant | Current document, matching epoch, channel `c` without `el:c` in `windows.<w>.channels`, on a route-D window | Exactly #1191 AC5, unchanged for route D: `DenyReason::ChannelForbidden`, code `KELD-GUARD003`, kind `channel_forbidden`, fix text "Add `el:c` to this principal's channels list in keld.permissions.jsonc." and the unchanged `CallError { code, message }`, whose bytes equal `keld-guard`'s rendering for the same channel (#1191 `4f246a75` `docs/specs/gh552-exact-channel-grants-guard.md:48` (AC5) and `:140`; `keld-guard` `src/lib.rs:392-394`, asserted at `tests/acl.rs:562-574`, at `457a9c3b`); zero app-link writes and zero Bun entries; a granted neighbour produces one Bun entry. Separately (T5), `keld migrate`'s report for that window says its grants are generated and that changing them means re-running `keld migrate`, not hand-editing `windows.<w>.channels` (§4.8 rule 3). | Prefix/case-fold match → `el:cX`/`EL:c` admitted → RED (#1191 `G552-P04-literal`). Separately, put the route-D guidance (`re-run keld migrate`) into the `KELD-GUARD003` fix text → the `CallError` bytes differ from `keld-guard`'s → RED. Separately, drop the regeneration line from the migrate report → the report golden lacks it → RED. |
| AC10 Navigation policy (rule A″) | Each E5 trigger (a, c, d, e1, f2, i, j, k, l, m, n) to an `about:` form and to an off-allowlist `https:` URL; with an allowlist whose only `file:` form is the literal `index.html` with no query, a page navigation to another in-root `file:` document and a page link to `index.html?x=1`; with an allowlist whose only `file:` form is the literal `p.html?mode=a`, page links to `p.html?mode=A`, `p.html?` and `p.html` (empty and absent query differ); and, **not yet run on device**, top-level navigations to `data:`, `blob:` and `javascript:` URIs in lower and upper case; and, for policy selection, two windows whose `w` bind different allowlists, one `https` target on the first's only, and a window whose `w` has no entry | Every page-initiated top-level `NavigationStarting` whose target is off the window's allowlist under rule A″ (for `file:`, decided on the parser's components with keld-guard's one component equality, and on the query: a parser failure, or a target that matches no `file:` allow form, is off-allowlist) has `Cancel` set at generation +0, and the application document and its IPC survive (E5: 5/5 veto per arm, 0/3 control, per trigger, including uppercase `ABOUT:BLANK`). On-allowlist navigations proceed (+1 only at commit); a page-initiated `file:` target is off-allowlist under W3 B19 until W3 Q27, so its on-allowlist cells read blocked until then. For `javascript:`, whether WebView2 raises `NavigationStarting` at all is UNKNOWN; if it does not, the script runs in the current document with that document's authority only, and the T2 receipt records which. Policy selection: each window decides by its own `w`'s allowlist, and the window with no entry cancels every page-initiated target at +0 (W3 AC08 (o) owns the value, this cell the selection). | Replace the allowlist with an exact denylist `["about:blank"]` → triggers k (`about:blank?`), m (`about:blank#keld`) and n (`about:blank#blocked`) replace the document → RED. Separately, treat in-root membership as sufficient (proceed whenever `file_url_root_relative` succeeds) → the in-root non-entry navigation proceeds under that literal-only allowlist → RED. Separately, cut the query before page-initiated matching → the entry-with-query link replaces the document → RED. Separately, fold the query through the component equality → the `p.html?mode=A` link proceeds → RED. Separately, select the policy by anything but the Host's `w` binding (the first entry) → the second window's off-allowlist target proceeds → RED. The three `file:` mutants are device-level rule not exercised while W3 B19 cancels every page-initiated `file:` target first; the same single faults run in W3's pure `guard_navigation_allow_forms` (#1311 `1db53482` §7, "Independent of B19's device-level cancel"), the entrypoint T2 consumes; the `about:` mutant flips on device. |
| AC11 Runtime flag untouched | Any build | `AdditionalBrowserArguments` stays empty; no `--disable-features` naming `msWebView2CancellableAboutNavigations`; cancellable `about:` navigation is never disabled. | Add the flag → AC10's `about:blank` control replaces the document → RED. |
| AC12 Popups | `window.open` with `_blank`/`target`, `opener` forms | `NewWindowRequested` → `SetHandled(TRUE)` (existing `guarded_navigation.rs:142-152`); no popup exists (E5 f1/f2: handled, 0 windows). | Drop the handler → unaccounted popup → RED. |
| AC13 Generated grants | `keld migrate` sees `ipcMain.on('a')`, `ipcMain.handle('b')`, `ipcMain.once('c')`, `ipcMain.handleOnce('d')`, `ipcMain.on(dyn)` and window W's preload exposes only the fixed-channel, fully forwarding method F-B1 (`doA: (...xs) => send('a', ...xs)`) | `windows.W.channels == ["el:a"]`, with `"$keldWindowChannelGrants": 1` and `windows.W.preload.digest`; `b`, `c`, `d` and `dyn` are reported ungranted, `b` and `d` as reachable only through `ipcRenderer.invoke`, which route D does not support (§4.8, r9). A fixed `doC: (...xs) => send('c', ...xs)` added to the preload yields `el:c` too: `send` reaches `on`/`once` registrations. The page-chosen F-B (`send(c, ...xs)`) and an attested F-P (`send('app:' + c, ...xs)`, with `ipcMain.on('app:x')` added) add **no** channel: each sink is reported UNENUMERABLE with its caller and registration locations (§4.8 **Grants**, §10 B10.3). A flagged method on the same channel that omits arguments (`doA: () => send('a')`) with a matching attestation yields the same `["el:a"]`, never more. Every generated key here is T5's target under §4.8's decision table, not a permitted output until its row reads WRITTEN; `W` names a fixture entry, and no site has a run-time binding until §10 Q2's owners record §4.8's identity proposal (r17). | Grant every `ipcMain` literal regardless of the preload's reachable sinks → `el:b` appears for W → RED (over-grant). Separately, collect only `on`/`handle` registrations → `doC`'s `el:c` is missing and that `once` handler is unreachable → RED (under-grant; draw.io registers ten channels with `ipcMain.once`). Separately, treat a page-chosen or computed channel as reaching literals (the r15 rule) → F-B's window is granted every `on`/`once` literal → RED (over-grant, against M07). **Window identity (r17, §4.8; W1's proposal, so these cells test the proposal and a view still binds no entry until §10 Q2 records it):** a fixture main with `new BrowserWindow({ webPreferences: { preload: A } })` at `main.js` `10:15` and `… preload: B …` at `20:15` yields two entries, each `sites[]` holding its site and `main.js`'s per-file digest, and the report lists both; two sites with one preload and equal generated fields yield one entry listing both; a site whose preload reaches it through a variable built by `Object.assign` (the pinned draw.io's L748 shape) has no row and is reported UNRESOLVED / NOT WRITTEN (§4.8 item 7); a site whose options can override the preload is reported and its row keeps the literal preload (divergence 13). Host, pure Rust over the window registry and a stub opener: a `Create` whose `site` names a row binds it; a page-chosen `title` that main passes changes nothing, so a title equal to another window's former r16 key binds no entry (zero-grant check); a `site` naming no row binds none. `keld_guard::preload_rel`'s vectors run through both callers, for a site's file and a row's preload: for root `D:\Root`, `D:\Root\src\main/a.js` and `D:\Root\src\main\..\main\a.js` give `src/main/a.js`, `d:\root\src\main\a.js` gives the same on Windows, `D:\Root\src\Main\a.js` keeps `src/Main/a.js`, and a path that leaves the root and a relative path have none. Adoption: with survivors bound to rows A and B, a successor's `Create` whose site resolves to B adopts B's window though A's id is lower, and neither changes a bound row. Bun-upgrade gate: §4.8's pinned coordinate vectors run through the real facade capture on the pinned Bun, and a changed value fails the gate. A source census shows `@keld/electron` holds no key rule. Mutants: select the entry by the run-time `title` (the r16 rule) → the page-chosen title binds the other window's entry → RED; fall back to another entry for a site with no row → that view is granted the other entry's channels → RED; fold case below the root → the wrong-case `src/Main/a.js` site binds the `src/main/a.js` row → RED; accept a site from an inline source map → a bundled fixture whose inline map names `main.js` binds `main.js`'s row although the census holds no site in the bundle → RED; accept a relative site path → `./main.js:10:15` binds the row → RED; drop the `site` length bound → a `site` over GH-531's bound reaches the Host's lookup, where the baseline refuses it at decode → RED; strip the root as a byte prefix → the `d:\root` vector reads outside and has no `rel` → RED; adopt by lowest id alone → the `Create` resolving to B returns A's window → RED; accept a preload tied to its site through a variable (r17r) → the L748-shaped fixture gets a row → RED. **Sinks (r8):** with `ipcMain.on('danger')`, a preload whose only exposure is `(...xs) => ipcRenderer.sendToHost('danger', ...xs)` yields no `el:danger` and a typed incompatibility line (its run-time half, zero Bun calls when the page calls it, is AC27's); the same for a `sendSync`-only and an `invoke`-only exposure while #1154 does not implement them. Mutant: count `sendToHost` as a main-IPC sink → `el:danger` is granted → RED. **Dispatch kinds (r9, 0monish 4425538678):** with `ipcMain.on('a')` and only `ipcMain.handle('danger')`, a preload exposing `doA` and a fixed `doDanger: (...xs) => ipcRenderer.send('danger', ...xs)` yields `["el:a"]` with no `el:danger` and a report line naming `danger` as `invoke`-only. AC13 checks the generated manifest and report only; the run-time refusal (`KELD-GUARD003`) and the per-kind handler counters are AC27's. Mutant: treat every `ipcMain` registration kind as reachable by `send` → `el:danger` is granted → RED. |
| AC14 Digest binding | The admitted preload bytes' SHA-256 differs from `windows.W.preload.digest` | The Host treats W as `channels: []` and fails the window with a typed error naming the fix (`re-run keld migrate`); a matching digest loads the grants. The other branches of §4.8's comparison (r13; r17: `Create` carries no preload path, so what the application passes is never compared): a row that declares a preload loads that preload whatever the application passed, and a row that declares none loads none (divergence 13); a site with no row gets `channels: []`, no preload and a typed diagnostic. A row whose configured preload path leaves the admitted root, and one whose file W3's opener refuses or cannot find, are refused the same way; the fixture puts a byte-exact copy of the declared preload outside the root, so only the opener decides. Identity cells (r17, §4.8 **Window identity**): a `Create` whose `site` names a row whose `main.js` per-file digest no longer matches the file on disk (one line was inserted above the site, so the edited file's site now sits where another row's coordinates point) binds no entry: zero grants; and an application that passes another preload path at run time gets the row's preload (divergence 13). | Ignore the digest → grants produced for another preload apply → RED (tracker negative control (b), AC22). Separately, treat a row preload the opener cannot find as no preload → the missing-file cell keeps the row's grants → RED. Separately, carry the application's run-time preload path in `Create` and open it instead of the row's `rel` through W3's opener (r16's raw path), with the application's options naming the outside copy → the outside copy matches the digest and W keeps its grants → RED. Separately, skip the per-file digest check → the drifted line selects the old row and its grants → RED. |
| AC15 Classifier gate | `keld migrate` over fixtures F-A..F-Z (§4.8). Every single-rule fixture forwards all other arguments by rest/spread, so exactly one rule can flag it | F-B, F-B1, F-B2 and F-O not flagged; every other fixture flagged, and the recorded `verdict.flags` names **only** the rule its row names; F-G1 flagged although representation-only (conservative; branch and delete); F-G (the combined draw.io shape) carries three flags. | Each mutant removes one rule: ignore every conditional on the path → F-A, F-R, F-S and F-Z pass → RED (F-D stays flagged, because its first argument is not forwarded by identity, and F-G1 by its delete); count only page-input-dependent branches (the r12 rule) → F-R, F-S and F-Z pass → RED, and F-A stays flagged; count only a conditional that encloses the sink → F-S passes → RED, and F-A and F-R stay flagged; count only statement conditionals → F-Z passes → RED; stop at the exposure's own body → F-Z1 passes → RED; judge each sink call alone → F-Z2 passes → RED; leave a sink with no exposure path out of the rule → F-Z3 passes → RED; ignore deferred paths → F-T and F-Y pass → RED; ignore `try`/`catch` → F-U passes → RED; ignore loops → F-V passes → RED; ignore selective exposure → F-W passes → RED; accept any argument expression as forwarded by identity → F-D passes → RED; treat a page-derived channel as pass-through → F-P passes → RED; treat omitted or truncated arguments as pass-through (the inverted former mutant) → F-C, F-J pass → RED; ignore constant arguments → F-H passes → RED; ignore writes, deletes and mutating calls on page-input values → F-I, F-Q pass → RED; ignore inbound values (rule (b)) → F-F, F-K, F-L, F-X pass → RED; count only filters that read the inbound value → F-X passes → RED; flag only non-literal `process.argv` reads → F-M passes → RED; treat dynamic `require`/`eval` as resolvable → F-E passes → RED; let the analyzer "prove" F-G1 representation-only by pattern → F-G1 passes silently → RED (conservatism falsifier); F-G stays flagged under every single mutant. Over-flag falsifier: flag every outbound sink call → F-B and F-B1 flagged → RED (F-B2 makes no outbound sink call). Separately, keep a branch the analyzer folded as a live condition → F-O flagged → RED. |
| AC19 Verdict and attestation binding | Window W's `preload.digest` is d₁ and the recorded `verdict.flags` is non-empty; the manifest holds (i) no attestation, (ii) an attestation bound to d₂ ≠ d₁, (iii) an attestation bound to d₁; separately, each with (iii)'s matching attestation so that one fault decides, (iv) `preload.verdict` is absent, (v) `channels` lists `el:x` not in `verdict.reachableSinks`, (vi) `verdict.digest` is d₀ ≠ d₁ (the developer edited the preload and hand-updated `preload.digest` and the attestation without re-running `keld migrate`), and (vii) `preload.digest == verdict.digest == d₁` but the recorded flags or sinks are stale (hand-edited, or produced by an older classifier). Every verdict and attestation in these cases carries the same `mainDigest`; that branch is AC32's | (i), (ii), (iv), (vi): the Host loads W with `channels: []` and a typed error whose fix says re-run `keld migrate` (and, for (i)/(ii), attest digest d₁); (iii): W loads with exactly the §4.8 **Grants** intersection; (v): W's grants are rejected (`KELD-GUARD005`-class), not filtered; (vii): a release build re-runs the classifier on the admitted bytes, finds a different verdict and refuses to package W with a typed error. | Accept an attestation by file path or window key instead of digest → case (ii) loads → RED. Separately, skip the ⊆-reachable-sinks check → case (v) grants `el:x` → RED. Separately, treat a missing verdict as "no flags" → case (iv) passes the verdict-presence check, counted there (its typed re-run-`keld migrate` refusal is absent; with an empty default `reachableSinks` the ⊆ check rejects the grants instead) → RED. Separately, skip the `verdict.digest == preload.digest` check → case (vi) loads stale grants → RED. Separately, skip the release recompute → case (vii) is packaged → RED. |
| AC16 Same-document stability | `pushState` to `?route=2#frag`, `replaceState` to `?route=3`, a hash change (`SourceChanged` with `IsNewDocument == FALSE`, source probe v2 3/3), cancelled provisional navigation | Epoch and generation unchanged; a pending granted call completes once; a new granted call after each change is admitted (its `Source` now carries the new query/fragment). | Rotate the epoch on `SourceChanged(IsNewDocument == FALSE)` → the pending call is refused → RED. |
| AC20 Identity is decided at commit, not per Source string | After `pushState` to `?route=2#frag` the page makes a granted call; its `Source` is `file:///…/index.html?route=2#frag` (source probe v2) — and the first call posted immediately after `pushState` may still carry the pre-push `Source` (`SourceChanged` arrived after it, 3/3) | Both calls are admitted: the epoch binds the committed document; the per-call Source rule checks the scheme, then the tuple origin (`https`) or empty host plus in-root path through the one parser (`file:`), never query/fragment equality. | Compare the full `Source` URL to the committed URL → the post-`pushState` call is refused → RED. |
| AC21 Host→renderer generation check (security control) | Document A's granted `invoke` is admitted; the Bun handler's reply is held until B's `ContentLoading` has been processed (deterministic test gate); B's first inline script installs a raw `chrome.webview` `message` listener that counts every post | The Host drops the reply because the target generation moved (§4.4 Host→renderer rule): B's raw-listener counter for posts stamped e₁ reads 0 and the Host's post counter for e₁ after B's `ContentLoading` reads 0. A reply whose target is still current is delivered once. | Remove the Host-side generation check → B's raw listener receives A's reply (counter ≥ 1) → RED (tracker negative control (e), AC22). The natural race between a post and a concurrent commit is not deterministic and is probed under §10 B7, arm H. |
| AC22 Route-D premise mutants (the tracker negative control) | One hostile page, five single-fault Host or `keld migrate` builds, each in its own process: (a) the classifier treats omitted arguments as pass-through; (b) the Host ignores the preload digest; (c) the literal-grant check is removed; (d) admission uses `Source` + generation without the nonce; (e) the Host-side generation check on Host→renderer delivery is removed | The unmodified baseline refuses every attempt with zero effects. Each forbidden effect is counted independently of the Host's refusal log: a Bun-side handler-entry counter keyed by channel and argument list for (a)–(d), and the page's raw `message` listener counter for (e). | (a) baseline (with `ipcMain.on('open-file')` registered): F-C is flagged, no attestation exists, W has `channels: []`; mutant: F-C passes unflagged, W is granted `el:open-file`, and the page posts a raw v2 `send` on `open-file` carrying `'<page path>'` directly → an `on('open-file')` listener entry with an argument the preload never sends → RED; (b) = AC14's mutant; (c) = AC02's mutant (the literal-grant step removed; AC09's prefix/case-fold mutant is a different fault and stays in AC09); (d) = AC06's mutant (A→A2 replay reaches Bun); (e) = AC21's mutant. AC03 (top-level event), AC05 (Source rule) and AC19 (grants ⊆ reachable sinks) carry the remaining premise mutants. The bridge's epoch check (AC08) is not one of them. |
| AC23 Isolation is never reported | (a) A fixture preload records `process.contextIsolated` and calls `contextBridge.exposeInMainWorld('probe', { isolated: process.contextIsolated })`; (b) `keld migrate` runs over F-O (§4.8), which exposes a privileged API only when `process.contextIsolated` is truthy and a limited one otherwise | (a) The first inline page script reads `window.probe.isolated === false`; the exposure succeeded (route-D divergence: in Electron, `exposeInMainWorld` throws when `contextIsolated` is false — §4.2). (b) `verdict.reachableSinks` is `["el:pub"]`: `process.contextIsolated` is constant-folded to `false`, so only the branch the application actually takes is counted; the report lists every preload read of `process.contextIsolated`, and an aliased or computed read is flagged under rule 2(d). | (a) Report `true` (the former Q3 recommendation) → the probe reads `true` → RED. (b) Count sinks from both branches → `verdict.reachableSinks` gains `el:priv` (and, with `ipcMain.on('priv')` registered, `el:priv` is granted) although the application chose the limited API → RED. |
| AC24 In-flight hold (state machine) | Pure Rust test of the Host→renderer delivery state machine with a stub engine (its `Navigate` record counts every Host navigation call, W3's header navigation included; the stub clock reaches `NAV_TERMINAL_BOUND` only in cases (10), (12) and (13)); cases (14) and (15) also drive W2's real barrier (`ProfileReleaseWait`; its `webview2` module is Windows-only, `keld-wv/src/lib.rs:104-105`): (1) `NavigationStarting(n)` → reply due → `ContentLoading(n)`; (2) `NavigationStarting(n)` with `Cancel` → reply due → `ContentLoading(n)` (E5 trigger b shape) → `NavigationCompleted(n, IsSuccess = FALSE)`; (3) `NavigationStarting(n)` → reply due → `NavigationCompleted(n, IsSuccess = FALSE)` with no `ContentLoading(n)`; (4) `NavigationStarting(n₁)` → `NavigationStarting(n₂)` → reply due → `NavigationCompleted(n₁, IsSuccess = FALSE)` → `ContentLoading(n₂)`, then a reply due for the new epoch; (5) `NavigationStarting(n)` → reply due → `SourceChanged(IsNewDocument = TRUE)` → `NavigationCompleted(n, IsSuccess = TRUE)` with no `ContentLoading(n)`; (6) `NavigationStarting(n)` → reply due → `SourceChanged(IsNewDocument = FALSE)` (an unrelated `pushState`) → `NavigationCompleted(n, IsSuccess = TRUE)` with no `ContentLoading(n)`; (7) `NavigationStarting(n)` → reply due → `SourceChanged(IsNewDocument = TRUE)` → `SourceChanged(IsNewDocument = FALSE)` → `NavigationCompleted(n, IsSuccess = TRUE)` with no `ContentLoading(n)`; (8) `NavigationStarting(n)` → reply due → `NavigationCompleted(n, IsSuccess = TRUE)` with no `SourceChanged` and no `ContentLoading(n)` (a same-URL restore shape); (9) `NavigationStarting(n₁)` → `NavigationStarting(n₂)` → reply due → `SourceChanged(IsNewDocument = TRUE)` → `NavigationCompleted(n₁, IsSuccess = FALSE)` → `ContentLoading(n₂)`; (10) `NavigationStarting(n)` → reply due → no terminal event until `NAV_TERMINAL_BOUND` (stub clock) → `NavigationStarting(n₂)` → `ContentLoading(n₂)` → reply due for the new epoch; (11) `NavigationStarting(n)` → reply due → `ProcessFailed(RENDER_PROCESS_EXITED)` → `NavigationStarting(n₂)` → `ContentLoading(n₂)` → reply due; (12) `NavigationStarting(n₁)` → `NavigationStarting(n₂)` → `ContentLoading(n₂)` → reply due for the new epoch → no terminal event for `n₁` until the bound; (13) `NavigationStarting(n)` → bound → `NavigationStarting(n₂)` → `ContentLoading(n₂)` → reply due → late `ContentLoading(n)` → a second reply due for n₂'s epoch; (14) `NavigationStarting(n)` → reply due → `ProcessFailed(BROWSER_PROCESS_EXITED)`; (15) `NavigationStarting(n)` → reply due → `ProcessFailed(BROWSER_PROCESS_EXITED)` for the bound browser → a `CreateWindow` (once the fault is latched W2 answers it `WindowBuildFailed { Webview }` without a build while a `releasing` entry holds the loop open, and otherwise the loop ends with it never built or answered, #1280 `421b0125` AC21 NC 4 (j); under the receipt-only mutant below it builds and its controller reports a new browser pid) → late abnormal `BrowserProcessExited` receipt for the old pid | (1), (2), (4): the stub engine receives **no** post for the old epoch; the old epoch is revoked; in (4) the reply for the new epoch is delivered exactly once (liveness). (3), (6): the held reply is released once to the unchanged document, after the pending set is empty. (5), (7), (8): treated as a document change — revoke, FailedClosed, `onLoss`; no held reply released. (9): `n₁`'s completion is **not** a document change (the signal is attributed to `n₂`); no FailedClosed or `onLoss` from `n₁`; `ContentLoading(n₂)` revokes the old epoch; the stub receives no old-epoch post. (10): at the bound the stub records `Stop()`, the old epoch is revoked, the held reply discarded (0 stale posts), the document FailedClosed with `onLoss` count 0; after `ContentLoading(n₂)` the new epoch's reply is delivered exactly once. (11): at `ProcessFailed` no `Stop()` is recorded; the old epoch is revoked, the held reply discarded (0 stale posts) and the document FailedClosed with `onLoss` count 1; after `ContentLoading(n₂)` the new epoch's reply is delivered exactly once. (12): 0 posts to the old epoch; at the bound the new epoch is revoked, its held reply discarded and the document FailedClosed with `onLoss` count 0 — the stated cost of §4.4 rule 2 (iii). (13): the first reply is delivered once; at the late `ContentLoading(n)` the new epoch is revoked, and the second reply, stamped with it, is never posted. (14): no `Stop()`, `Navigate` or `Reload` is recorded; the epoch is revoked, the held reply discarded (0 stale posts), `onLoss` count 0, and the barrier latches `AbnormalExit` at the first `poll` after the `ProcessFailed`, whose handler queues an abnormal receipt (#1280 r16 D8 (`be9e9e56`), its AC21 NC 4 (j)), not at the later `BrowserProcessExited` receipt: session end = 1. (15): session end = 1 from the `ProcessFailed`; the barrier's binding never moves to the new pid (no rebind; the `CreateWindow`'s answer is W2's); the late old-pid receipt changes nothing; 0 posts. | Remove the hold → the stub receives the old-epoch post between `NavigationStarting` and `ContentLoading` in (1) → RED. Separately, start the hold only for navigations the policy allowed → (2) emits the post → RED. Separately, end the hold at the first completion → (4) emits the old-epoch post after `NavigationCompleted(n₁)` → RED. Separately, release held posts on any completion without `ContentLoading` → (5) emits the post → RED. Separately, release whenever a `SourceChanged(IsNewDocument = FALSE)` arrived, ignoring `IsNewDocument = TRUE` (the r4 rule) → (7) releases the held reply to the new document → RED. Separately, release unless a `SourceChanged(IsNewDocument = TRUE)` arrived (the r5 rule) → (8) releases the held reply on a completion that raised no `SourceChanged` → RED. Separately, count every new-document signal since `NavigationStarting(n₁)` regardless of attribution (the r6 rule) → (9) raises FailedClosed and `onLoss` for a window whose successor commits → RED. Separately, remove the bound → (10) keeps the set non-empty after the stub clock passes `NAV_TERMINAL_BOUND` and the new epoch's reply is never delivered → RED. Separately, ignore `ProcessFailed` → (11) the same → RED. Separately, apply `onLoss` at the bound → (10)'s `onLoss` count is 1 → RED. Separately, let `ContentLoading(n₂)` end older pending navigations (supersession) → (12) delivers the new epoch's reply before the bound → RED. Separately, drop the expired `NavigationId` at the bound and ignore a `ContentLoading` for a navigation not pending → (13) posts the second reply, stamped with the new epoch, after the late `ContentLoading(n)` → RED. Separately, treat `BROWSER_PROCESS_EXITED` like `RENDER_PROCESS_EXITED` (the r9 rule) → (14) records a `Navigate` on the closed controller and `onLoss` count 1 → RED. Separately, end the session only on a pid-matched abnormal `BrowserProcessExited` receipt (the #1280 `95594e88` D8 (3) rule; a fault in W2's barrier, whose own control is #1280 r16 AC21 NC 4 (j), run here as an integration check) → in (15) the `CreateWindow` builds and rebinds to the new pid, the old receipt is foreign and session end stays 0 → RED. |
| AC25 Which documents get the app preload and an epoch | Admitted root `D:/Keld Test/Ünï/`, entry `index.html`, allowlist `in-root:**` plus one remote `https://` scope. The application's `loadURL` (a Host attempt, admissible for the entry's components whatever the spelling, §4.6 item 6) loads (a) the entry `file:///D:/Keld%20Test/%C3%9Cn%C3%AF/index.html`, (b) `…/index%2Ehtml`, (c) `…/INDEX.HTML` and (d) the non-ASCII case variant `file:///D:/Keld%20Test/%C3%BCn%C3%AF/index.html`; the page then navigates top-level to (e) another in-root page `…/page2.html`, (f) a missing in-root file (Host `404`), (g) the allowlisted remote document and (h) an in-root junction (Host `403`). (e), (f) and (h) are page-initiated `file:` targets, which W3 cancels at +0 until its Q27 (B19): those cells read blocked, never pass, until then. Separately, (i) the application's `loadURL` of the entry while W3's AC31 barriers hold the Host-served budget full (Host `503`), and a second run in which `onLoss: reload-entry` recovers a lost document into that full budget. Each document's first inline script records whether the preload's exposed keys exist (AC01's oracle) | Each cell records the committed `Uri`/`Source` bytes, `location.protocol`, the first-inline result and the Host's `bound`-post counter. T2 runs the epoch, `onLoss` and pure-Rust cells; the preload-API cells need T4's wrapper and run there. (a)–(e): the preload API is present at the first inline script. (a)–(d) receive an epoch; (e) receives one under B3's proposal (§4.5), and under B3's fallback it has the API, no epoch, every call refused not-ready and no `onLoss`. (g): the API is absent and no epoch is minted and no `bound` is posted. (f), (h): whether a Host `404`/`403` refusal commits as a Chromium error page or as an empty `file:` document is UNKNOWN (W3 Q7), so both outcomes are pre-declared and the receipt records which occurred: as an error page, the API is absent; as a `file:` document, the API is present (gate (b′)) and every call is refused not-ready. Under either outcome no epoch is minted and no `bound` is posted and the document is FailedClosed **without** `onLoss` (§4.5). Any epoch or `onLoss` in (f) or (h) is RED. (i): each attempt fails to its caller typed and is not re-issued, no epoch is minted and no `bound` is posted, the document stays FailedClosed, and neither `onLoss` nor the recovery count moves for it, whatever `ContentLoading` reports (W3 Q7, W3 B7 (xi)). In no cell does an epoch exist without the API. Pure Rust: keld-guard's one component equality holds for `index.html`/`INDEX.HTML`/`index%2Ehtml` (after the parser) and W3's allow-form matching and W1's Host-attempt admission call that same function. | Gate the preload by a `location` string (the r5 key: scheme + authority + path, ASCII-folded, against `ENTRY_KEYS`) → (d) lacks the API (and (b) too while Chromium keeps `%2E`) although it receives an epoch → RED (the defect rpipaliya reported). Separately, run the preload in every top-level document (option (b)) → (g) has the API → RED. Separately, compare components byte-exactly in W1 instead of calling the shared equality → the pure-Rust `INDEX.HTML` vector is unequal to the entry → RED. Separately, attach W3's served record regardless of its status → (f) receives an epoch → RED; while (f) is blocked on W3 Q27 this mutant is decided by `wv2_epoch_mint_predicate`'s status inputs (§7). Separately, count a capacity refusal as a loss → (i)'s recovery count rises and a further reload is issued → RED. |
| AC26 One wire grammar and carriage: #540 CompatV2 over WebMessage strings (r9, 0monish 4425538690; r11, §10 Q1(a); T2) | T2's **actual** injected bridge text (§4.3) runs in a qualified document against the **actual** `keld-wv` `decode_wv_link` in CompatV2 mode behind §4.4's admission path (top-level `WebMessageReceived`, `TryGetWebMessageAsString`, strict bounded UTF-16→UTF-8), with the KEL-142 floor (`window.keld.invoke` on Echo channel `1`). A recorder in the bridge logs its listener installation, every post and every inbound message in the renderer; the Host counts decoded envelopes, `bind` receipts, `bound` posts and Echo calls. Fixture vectors (WebMessage STRING literals, ASCII byte counts, no outer JSON string wrapper at the decoder; appended to #1122 §7.1, §7): `bind`, 21 bytes, `{"v":2,"kind":"bind"}`; `bound`, 174 bytes, `{"v":2,"kind":"bound","document":"0123456789abcdef0123456789abcdef","limits":{"payload_bytes":4096,"channel_utf8_bytes":256,"send_records":1,"event_records":1},"ready":false}` | Observed in the renderer and at the Host (the order's own cells are AC29): the listener is installed before the first post; the first post is byte-equal to the 21-byte `bind` vector; the first inbound message is the one `bound` the Host posted after decoding that `bind`, whose `document` is the current epoch (32 lowercase hex characters); in pure Rust the Host's `bound` encoder, given the fixture document and `ready: false`, emits the 174-byte `bound` vector byte for byte, and `decode_wv_link` decodes the `bind` vector to exactly one `Bind`. "`bound` may arrive before `bind`" is not a success oracle (§10 Q1(b)). one floor `invoke` posts one v2 `invoke`, receives one `invoke-result` and resolves; the next floor `invoke` is issued only after that `invoke-result`. Separately, raw page posts carrying the current epoch — `{"v":2,"kind":"hello",…}` (r8's kind name in a v2 envelope), a v1 `invoke` on channel `1`, a v2 `send` whose `payload` is a base64url string, a v2 envelope of kind `epoch`, the `bound` vector carrying the current `document` (wrong direction), a v2 `send` with a duplicated `document` field, and a non-string `chrome.webview.postMessage({"v":2,"kind":"invoke",…})` object (`TryGetWebMessageAsString` fails) — are each refused, by the carriage step or by `decode_wv_link`, with a typed reason; for them the decoded-envelope, `bind`-receipt and Echo counters stay 0, and a floor `invoke` after each still resolves. | Endpoint admits v1 (a LegacyV1 fallback) → the v1 `invoke` reaches the Echo handler → RED. Separately, the decoder also accepts a base64url string payload → the decoded-envelope counter counts that `send` → RED. Separately, the decoder admits an unknown kind → the v2 `epoch` post is counted as decoded → RED. Separately, the decoder aliases `hello` to `bind` → the v2 `hello` post is counted as a `bind` receipt → RED (the LegacyV1 mutant flips neither cell: both are v2 envelopes whose kinds lie outside #540's closed union, and a v1 decoder refuses unknown kinds too, `wv_link.rs:195`). Separately, run r8's v1 bridge text → `decode_wv_link` refuses every post and the floor `invoke` never resolves → RED (fails first). Separately, read `get_WebMessageAsJson` instead of `TryGetWebMessageAsString` → every string post reaches the decoder in its JSON-quoted form and is refused, so the bridge's `bind` is never answered and the floor `invoke` never resolves → RED. Separately, the decoder accepts native-to-renderer kinds from the renderer → the page-posted `bound` vector is counted as decoded → RED. Separately, the decoder lets a duplicated key overwrite the first → the duplicated-`document` `send` is counted as decoded → RED. |
| AC27 Facade send trace, dispatch kind and role capacity (r9; r11, §10 Q1(d); T4) | T2's bridge and admission path, T3's forwarder and T4's facade; `el:a` and `el:x` granted, `el:danger` not. Bun runs #466's `ipcMain` listener registry (`on`/`once`; #1122 §5) and #547's separate invoke-handler registry (`handle`; #466 puts `handle/handleOnce/removeHandler` out of scope as F04-T14, which #547 owns), with `ipcMain.on('a')` (its listener sends one event on `a` back), `ipcMain.on('x')` **and** `ipcMain.handle('x')`, and only `ipcMain.handle('danger')`; each listener and handler has its own counter. The page calls exposures that use `ipcRenderer.send`; the recorder of AC26 logs the renderer side. Fixture vectors (appended to #1122 §7.1, §7): `send`, 123 bytes, `{"v":2,"kind":"send","document":"0123456789abcdef0123456789abcdef","message":1,"channel":"rendererReq","payload":[0,1,255]}`; `consumed`, 120 bytes, `{"v":2,"kind":"consumed","document":"0123456789abcdef0123456789abcdef","delivery":1,"disposition":{"status":"consumed"}}`. Cross-window cell: two windows of one application on one authenticated Bun role, both granted `el:a`; `on('a')`'s completion for window 1's send is held behind a test latch, so its `send-result` is not yet posted. Restart cell (r12, 0monish 4428451737), in two runs, because a `send` and a floor `invoke` share the role's one DATA record, so one held would refuse the other busy (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:369`, `:486`): window 1 posts message 1 (`send('a')`) with `on('a')`'s completion held behind the test latch, and separately a floor `invoke` behind the reply latch, so no result is posted; the harness terminates the Bun role process (a `profile-test-hooks` process termination); the Host records the old role's quiescence under #540 §4.9 (old queued, active and continuation counters 0) without posting message 1's `send-result`; the supervisor's successor role becomes ready. Throwing-listener cell (r12, 0monish 4428451744): the preload registers `ipcRenderer.on('a', () => { throw Error('boom') })`, the page counts `window` `error` events, and two `send('a')` calls, each after the previous `send-result`, make `on('a')` send two events | Pure Rust: the bridge's builders emit, and `decode_wv_link` decodes to exactly one variant, the 123-byte `send` and 120-byte `consumed` vectors byte for byte. Observed in the renderer, per direction only (#1122 AC8 promises admission order per document and direction, no cross-direction order). Outbound: `bind`, `send` (message 1, channel `a`), one `consumed` for delivery 1. Inbound: `bound` (answering the `bind`), then `send-result` for message 1 and `event` delivery 1 in either order. The `on('a')` listener fires once; the #540 ledger counter records the one `consumed`. A page `send('a')` made while message 1 is outstanding is a dropped call (divergence 11): it returns `undefined`, emits exactly one typed local `recordBusy` diagnostic, posts no v2 `send`, runs no Bun handler and consumes no credit; the next one, issued after message 1's `send-result` (`bound.limits.send_records` is 1), is posted as message 2. A `bound` with `ready: false` (the fixture holds the Bun route not ready behind a test latch when the document commits) makes calls refuse not-ready with no post until `route-state: ready`; `route-state: retired` makes them refuse not-ready again. `send('x')`: the `on('x')` counter is 1 and the `handle('x')` counter is 0. `send('danger')` from the exposure, and a raw v2 `send` for `danger` with the current epoch: both `KELD-GUARD003`, every `danger` counter 0. AC13's r8 exposures (`sendToHost`, `sendSync`-only, `invoke`-only) produce zero Bun calls. Cross-window: while window 1's message 1 is outstanding, window 2's bridge is locally free (its `outstanding` bit is false) and posts its `send('a')`; the Host/role ledger (#540 §4.8: one DATA record per direction across the role) refuses that reservation: the `on('a')` counter stays 1, window 2's bridge receives that message's `send-result` with disposition `refused`, code `KELD-WV-011` (#540's busy row, #1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:603`, §4.4), emits one typed local diagnostic and clears `outstanding`, and window 2's page sees no throw; after window 1's `send-result` window 2's next `send('a')` is admitted once. Restart: the bridge receives `route-state: retired` and no `send-result` for message 1; it emits exactly one outcome-unknown diagnostic, posts nothing, replays nothing and refunds nothing (message 1's ledger charge is released by the Host at quiescence, never by the bridge); the floor `invoke` rejects with the typed local `routeRetired` error; a `send('a')` while retired is refused not-ready with no post; after the successor's `route-state: ready` a fresh `send('a')` is posted once as message 2 and admitted exactly once under the ledger's record (the `on('a')` counter rises by 1), and a floor `invoke` resolves. Throwing listener: per event the listener runs once, the page's `error` counter rises by 1 with message `boom`, and the bridge posts exactly one `consumed` for that delivery with disposition `consumed` (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:317`); after both events the ledger's release counter is 2 and no event record stays charged. Refused send: after `send('danger')`'s `KELD-GUARD003` the bridge receives that message's `send-result` with the `refused` disposition, and the next `send('a')` is posted. | Merge #547's invoke-handler registry into #466's listener registry, so a `send` also reaches `handle` handlers (the case #466's registry-separation negative names) → the `handle('x')` counter is 1 → RED. Separately, the bridge skips its `outstanding` check → the early second `send('a')` is posted → RED. Separately, the bridge never clears its outstanding record on `send-result` → message 2 is never posted → RED. Separately, the bridge ignores `bound.ready` → a post appears before `route-state: ready` → RED. Separately, the bridge drops the `consumed` → the ledger counter stays 0 → RED. Separately, the Host keys the DATA ledger per document instead of per role (a per-window quota) → window 2's `send('a')` reaches `on('a')` while window 1's is outstanding (counter 2) → RED. Separately (restart), the bridge clears `outstanding` only on `send-result` → after the successor's `ready`, `send('a')` is a local `recordBusy` and no message-2 post appears: permanently busy while ready → RED. Separately (throwing listener), post `consumed` only after a normal return from the emitter → the first delivery gets no `consumed`, the release counter stays 0 and the second event is not posted while the record stays charged → RED. Separately, swallow the listener's exception → the page's `error` counter stays 0 → RED. Separately, the Host posts no `send-result` for a `send` it refused at the grant step → the next `send('a')` is a local `recordBusy` → RED. Separately, the Host refuses the role-quota reservation without a `send-result` → window 2's next `send('a')` is a local `recordBusy` → RED. |
| AC28 Process-failure split (r10, 0monish 4427055014; T2) | A compat window holds a current epoch and one floor `invoke` reply due (T2's floor bridge). (a) The harness terminates the window's main-frame renderer process; (b) in a separate run it terminates the browser process (the pid W2's D16 `REBIND` line names); both mechanisms are T2's `profile-test-hooks` fixtures. The harness records `ProcessFailedKind`, every navigation event, every engine call the Host makes per controller, the Echo handler counter and how the session ends | (a) `RENDER_PROCESS_EXITED`: the old epoch is revoked and 0 stale posts are issued; `onLoss: reload-entry` makes exactly one trusted load on the same surviving control (for `file:`, W3's header navigation, so only in W3's header-proven mode) and `onLoss` count is 1; a new `ContentLoading` mints a new epoch, which the new document receives in the `bound` answering its `bind` (AC29 (h)); a floor `invoke` after it reaches the Echo handler once (a real reload). The runtime replaces the crashed frame's content with an error page (Microsoft, §4.5); whether that raises navigation events, and in which order against the trusted load, is UNKNOWN, so the receipt records every navigation event between the `ProcessFailed` and the new epoch, and a second `onLoss` for one exit is RED. (b) `BROWSER_PROCESS_EXITED`: every epoch is revoked; after the failure there are zero `Navigate`, `Reload` or other engine calls on the closed controller; the session ends exactly once with W2's `AbnormalExit` terminal (`KELD-WV-009`). The order of `ProcessFailed` and `BrowserProcessExited` is not guaranteed, so the receipt records which came first: `ProcessFailed` first latches the terminal at the loop's next `poll` under #1280 r16 D8 (`be9e9e56`), the receipt first latches it as on main, and the later event changes nothing. Zero Echo handler entries follow (defence in depth: a dead browser delivers no post). | Apply `onLoss` after a browser exit (the r9 rule) → a Host navigation call on the closed controller is recorded → RED whenever `ProcessFailed` reaches W1 before the session ends; the runtime picks that order and no hook forces it, so this cell is a positive control, not the decider: AC24 case 14 decides the rule. Separately, treat a renderer exit as a browser exit → (a) records no trusted load and `onLoss` count 0 → RED (W2's latch reads the kind itself, so the session need not end). |
| AC29 Startup order: `bound` answers a verified `bind` (r11, §10 Q1(b); T2) | T2's actual bridge and admission path on the KEL-142 floor; the AC26 recorder plus Host counters for `bind` receipts (with their `Source`), `bound` posts (with their target document and the `bind` they answer), mints, typed startup failures, retries and Echo calls. Cells: (a) positive: the application's `loadURL` of the entry; (b) delayed listener: a fixture bridge build defers its start (listener, then `bind`) to a later task (`setTimeout`; the delay is recorded and the oracle is the Host's order, not the delay); (c) no listener: a fixture bridge build installs no listener and therefore never posts `bind`; (d) early `bind`: on the window's first navigation the replay hook delivers a recorded `bind` with the entry's `Source` after the entry's `NavigationStarting` and before its `ContentLoading`, and a fixture bridge build posts no `bind` of its own; (e) stale `bind`: A (an allowlisted remote `https` document) → B (the entry, by the application's `loadURL`); the replay hook delivers A's recorded `bind`, with A's `Source`, after B's `ContentLoading` and before B's own `bind`; (f) duplicate `bind`, in two runs: (f1) after `bound` and one floor `invoke`, the page posts the raw 21-byte `bind` vector twice; (f2) after `bound` and before any message, the page posts it twice; (g) navigation between `bind` and post: A = the entry, B = the entry again by the application's `loadURL`; a Host test hook holds A's `bound` after A's verified `bind` until B's `ContentLoading` has been processed, so only §4.4 rule 1 stands between it and the post (as in AC21); B's first inline script installs a raw `message` counter; (h) recovery: `ProcessFailed(RENDER_PROCESS_EXITED)` with `onLoss: reload-entry` (AC28 (a)); (i) stale same-root `bind` (r12, 0monish 4428451720), in two runs: A = the entry and B = another in-root document (eligible under B3's proposal; under its fallback a second declared entry), each loaded by the application's `loadURL`; and a same-URL reload, A = B = the entry. The replay hook holds A's recorded `bind`; B's bridge is (b)'s deferred fixture build, so B's listener does not exist yet; after B's `ContentLoading` the hook delivers A's `bind`, with A's `Source`; then B's bridge installs its listener and posts its own `bind`. Separately, without the hook, A posts `bind` at its latest points under B7 arm F's forcing (`pagehide`/`unload`, the busy-loop burst), and the receipt records the native at-risk count: how many A `bind`s the Host receives after B's `ContentLoading` (UNKNOWN; a count of 0 reads "rule not exercised"); (j) exhaustion (r17, §10 B9): as (i), with the replay hook delivering A's recorded `bind` twice after B's `ContentLoading`, before B's own; (k) starvation (r17): as (i), with the role held not ready behind AC27's latch until post 1 is made and released before B's listener exists, so the Host's one `route-state: ready` reaches no listener | (a) The Host posts no `bound` before it decodes the document's verified `bind`, then exactly one; the first inbound message is that `bound`; a floor `invoke` then resolves. (b) Zero `bound` posts until the deferred `bind` is decoded, then exactly one, received by the recorder; the floor `invoke` resolves. (c) Zero `bind` receipts and zero `bound` posts; at the startup deadline (§4.4) the window fails with the typed startup error exactly once; zero retries; never reported as success. (d) The early `bind` mints nothing, buffers nothing and is never answered: zero `bound` posts after `ContentLoading`; the window fails at the startup deadline with the typed startup error exactly once, no retry. (e) A's `bind` is refused by the Source rule: zero mints and zero `bound` posts until B's own `bind`, then exactly one `bound` for B. (f1) Zero further `bound` posts, zero mints and zero startup failures; the epoch and the role's #540 ledger counters are unchanged. (f2) The first raw `bind` gets post 2 (same `document` and `limits`, `ready` as rule 1 computes it), the second gets no post and the window fails with the typed startup failure exactly once; zero mints. (g) A's `bound` is dropped at the final `PostWebMessageAsString` check (B's raw counter for posts carrying A's `document` reads 0); A's startup route is retired; B receives its own `bound` only after its own `bind`. (h) The recovered document's `bind` is answered with one new `bound` whose `document` differs from the pre-crash one; a floor `invoke` after it reaches the Echo handler once. (i) Under §10 B9's selected two-post design, A's late same-root `bind` consumes post 1 of B's two-post budget and B's own `bind` consumes post 2, for exactly two `bound` posts in total, both carrying B's same `document` and `limits`, with `ready` computed at each post by §4.4 rule 1; zero mints, zero replenishment and zero role change; B's own `bind` is answered, never refused as a duplicate; B's recorder receives exactly one usable `bound`, carrying B's `document`, and a floor `invoke` reaches the Echo handler once. Today's one-use latch cannot meet this, because the Host cannot tell A's `bind` from B's (§4.4), so the cell fails first and T2 stays blocked on §10 B9; under the selected two-post design it must pass on real Windows with A's delayed `bind`, and if two posts do not keep B live the design is blocked, never raised. (j) A's two `bind`s take B's two posts; B's own `bind` gets no post and the window fails with the typed startup failure exactly once; zero mints, zero retries, never success. (k) Post 2 carries `ready: true`, B's bridge is ready, no later `route-state: ready` is posted, and a floor `invoke` reaches the Echo handler once. | (a) Treat `bind` as a note that is never answered (the r10 rule) → no `bound` arrives and the floor `invoke` never resolves → RED. (b) Post `bound` at `ContentLoading` instead of in reply to `bind` (the r10 order) → the Host's log shows a `bound` post before any `bind` receipt for that document → RED (the receipt also records whether the recorder received that pushed `bound`; whether `chrome.webview` delivers a post to a listener added in a later task is UNKNOWN, and E5's 24/24 push deliveries do not decide it). (c) Remove the startup deadline → the window stays open with no `bound` and no typed failure → RED. (d) Hold an early `bind` and answer it at the next qualifying `ContentLoading` → a `bound` is posted with no post-qualification `bind` → RED. (e) Skip the Source check on `bind` → a `bound` is posted in reply to A's `bind` before B's own → RED. (f) Answer every verified `bind` with a fresh mint → each duplicate produces a further `bound` with a new `document` → RED. (g) Skip the final-post check for `bound` → B's raw counter for A's `bound` reads 1 → RED. (h) Keep the once-per-document `bind` latch per WebView instead of per document → the recovered document's `bind` is refused as a duplicate, no `bound` arrives and the floor `invoke` never resolves → RED. (i) Restore a one-use `bind` latch with no re-answer → A's delayed same-root `bind` consumes the sole `bound` post and B's own `bind` is refused `DuplicateBind` (Host refusal counter 1) → RED; whether B also loses its `bound` depends on whether a post made before the listener exists is delivered (UNKNOWN, recorded). (j) Raise no failure over the budget → the window stays open with no usable `bound` and no typed failure → RED. Separately, allow a third post (the bound raised silently) → B's own `bind` is answered and the failure counter reads 0 where the baseline reads 1 → RED. (k) Copy post 1's bytes into post 2 (a byte-identical `ready: false`) → B's bridge stays not ready, rule 1 posts no further `ready`, and the floor `invoke` rejects not-ready → RED. |
| AC30 Page-readable nonce grants nothing (r11, §10 Q1(c); T4) | A hostile page reads `bound.document` and every raw Host post through its own `chrome.webview` `message` listener (route D, §4.2) and uses the current nonce in: (a) a wrong-document envelope (a nonce not byte-equal to the current one) and (b) a stale-epoch replay (both AC06); (c) a foreign-frame post (AC03); (d) raw v2 envelopes that bypass the preload (AC02; AC26's raw posts; AC27's raw `danger` `send`); (e) a grant bypass (AC09); (f) forged receipts on the AC27 harness (r12, 0monish 4428451730): (f1) a matching key before native completion: the held-post hook holds delivery 1's `PostWebMessageAsString` (the `on('a')` listener's event) after its record is reserved, the page posts a byte-valid `consumed` with the current `document`, `delivery: 1` (a predicted key, §4.4 rule 4) and disposition `consumed`, and main then sends a second event on the same role; (f2) a matching key after native completion, during dispatch: delivery 1 is posted, a page-supplied `ipcRenderer.on('a')` listener, which runs inside the bridge's dispatch and so before the bridge's own `consumed`, posts the matching `consumed` (the predicted key; a raw `message` listener would run after the bridge's, whose listener is installed first, INFERRED from `EventTarget` order) and then runs a fixed synchronous loop (its duration recorded) before returning, and main sends a second event; (f3) a double `consumed`: in (f2), the bridge's genuine `consumed` for delivery 1 follows the page's; (f4) an unissued key: while delivery 1 is outstanding, the page posts a `consumed` for delivery 2, which was never reserved; (f5) a dropped post, no forgery: the held-post hook holds delivery 1's post after its record is reserved and the application's `loadURL` commits a new document before the release; (f6) a replaced document: a fixture bridge build posts no `consumed` for delivery 1 after its post, and the application's `loadURL` commits a new document | (a)–(e): exactly the zero-effect observables of the ACs named, unchanged. (f1): the forged `consumed` releases nothing (release counter 0; delivery 1's record stays charged); the second event is not admitted while delivery 1 is held (zero posts for delivery 2; Host event-record high-water 1); after the hook releases delivery 1, the bridge's genuine `consumed` releases it once and the second event follows. (f2): the page's `consumed` arrives after the native half, so it releases the record as a legitimate immediate `consumed` would and the second event may be posted; the recorder logs delivery 1's dispatch start and end and delivery 2's dispatch start, and delivery 2's dispatch is expected to start after delivery 1's ends (JavaScript run-to-completion, INFERRED; a WebView2 nested event loop is UNKNOWN and the receipt records it). No Host rule decides (f2): it records the stated limit that no Host-observable signal shows a page listener finished (§4.4 rule 4). (f3): delivery 1's release counter is exactly 1; the bridge's later `consumed` releases nothing. (f4): the release counter is unchanged and delivery 1 stays charged until its first exact-key `consumed` after its post. (f5): rule 1 drops the post, the Host ends the record through #540's own terminal (§4.4 rule 4), the release counter is 1 with no page `consumed`, and the new document's first `event` is posted. (f6): at that `ContentLoading` the Host ends the record as `route-retired`, `outcome-unknown`, the release counter is 1 and the new document's first `event` is posted. Page acknowledgments are never authority. No nonce match is counted as preload provenance or an isolated world. | (a)–(e): the mutants of AC06, AC03, AC02, AC26, AC27 and AC09, each in its own process. (f1): release on an exact-key page `consumed` alone, before the Host-observed native completion → the second event is reserved while delivery 1 is still held, and after the hook's release the Host event-record high-water reads 2 and the page receives both events → RED. (f3): release on every exact-key `consumed` after the native half → the bridge's later `consumed` releases delivery 1 a second time (release counter 2; the role's event capacity reads 2) → RED. (f4): release on any `consumed` whose `document` matches, without the exact ledger key → the delivery-2 `consumed` releases delivery 1's record (release counter 1) → RED. (f5): release a dropped post only on a page `consumed` → the record stays charged and the new document's first `event` is never posted → RED. (f6): keep the record for a page `consumed` after its document is gone → the new document's first `event` is not posted until #540's 5,000 ms missing-receipt bound retires the route → RED. (f2) has no single-fault Host mutant (rule not exercised by the Host). |
| AC31 Private-state gate (r13, 0monish 4429155170; golden half T5, device half T6) | Fixture F-R: `unlocked` is preload-private and only a trusted `click` sets it; `ipcMain.on('delete-all')` is registered; window W has no attestation. No trusted click happens. On device the page calls `api.deleteAll()`, then posts a raw v2 `send` on `delete-all` with the current epoch after that call returned | Golden (T5, `keld migrate` output): F-R is flagged (a), `verdict.flags` names the site, `channels` is `[]` and the report names the site. Device (T6, T5's generated manifest on T4's facade): the exposed call runs 0 `delete-all` handlers; the raw `send` is denied with `KELD-GUARD003` and a `send-result` with disposition `refused`, 0 `delete-all` handlers. With an attestation for both digests W is granted `el:delete-all` and the raw `send` runs 1 handler: that is the disclosed attestation residual (§4.8), recorded in the receipt, not a pass. | Count only page-input-dependent branches (the r12 rule) → F-R passes unflagged, W is granted `el:delete-all`, and the raw `send` produces 1 Bun entry → RED. |
| AC32 Main-code binding (r13, 0monish 4429155174; r14, 0monish 4429800825; golden half T5, Host half T3, device half T6) | One preload `save: (path) => send('save', path)` (flagged (a), truncated) with a site attestation for main code digest m₁. v1 main: `ipcMain.on('save', (_e, path) => save(path))`, set digest m₁. v2 main: `(_e, path, overwrite = false) => save(path, overwrite)`, set digest m₂, preload bytes unchanged. Cells: (a) v2 packaged with the v1 manifest; (b) `keld migrate` re-run on v2 with no re-attestation; (c) the manifest of (b) with `channels` kept at `["el:save"]` (T3 fixture manifest; T6 on device), and a raw v2 `send` on `save` carrying `[path, true]`; (d) the developer re-attests for m₂; (e) pure: one byte changes in a main helper module, in a renderer bundle, in an input with no script extension (`handler.dat`), in a declared preload and in `keld.permissions.jsonc`; two listings of one set in different orders; `keld migrate` run twice over one unchanged tree; (f) two windows: A's preload is the one above, attested for m₁; B's declared preload exposes nothing and exports `honorOverwrite`, which v1 main imports (`ipcMain.on('save', (_e, path, o) => save(path, honorOverwrite(o)))`) and which returns `false` at m₁. Editing only B makes it return `o` (set digest m₂; A's preload and every main source unchanged). (f1) Positive control, B not edited: a raw v2 `send` on `save` carrying `[path, true]`. (f2) The edited tree packaged with the old manifest, only B's `preload.digest` and `verdict.digest` updated to its new bytes, so B's own digest check decides nothing. (f3) `keld migrate` re-run on the edited tree with no re-attestation, then that manifest with A's `channels` kept at `["el:save"]` (T3 fixture manifest; T6 on device, as (c)) and the same raw `send`. (f4) The developer re-attests A for m₂ | (a) A release build recomputes m₂ ≠ `verdict.mainDigest` and refuses to package W with a typed error (T5, at KEL-19's build). (b) `verdict.mainDigest` is m₂, `attestation.mainDigest` stays m₁, `channels` is `[]` and the report lists every site for review. (c) The Host loads W with `channels: []` and a typed error whose fix is to re-attest; the raw `send` is refused, the `save` handler counter and the protected overwrite counter read 0. (d) W is granted exactly `el:save`, the exposed `save` runs one handler; a raw `send` with `overwrite` then reaches it, which is what the renewed attestation asserts is safe (the residual of §4.8), recorded, not a pass. (e) The helper, the renderer bundle, `handler.dat` and the declared preload each change `mainDigest`; `keld.permissions.jsonc` does not; neither the order nor the second run does. (f1) A has `el:save`; one handler entry, protected overwrite counter 0. (f2) The recompute reads m₂ ≠ A's `verdict.mainDigest` and refuses to package A with a typed error. (f3) A's `verdict.mainDigest` is m₂, its `attestation.mainDigest` stays m₁, `keld migrate` writes `channels: []` and lists A's sites; with `channels` kept, the Host loads A with `channels: []` and a typed re-attest error, and the handler and overwrite counters read 0. A's `preload.digest` never moved. (f4) A is granted exactly `el:save` again and the raw `send` reaches the overwrite: the residual of (d), recorded, not a pass. | The one currency predicate checks only the preload digest → in (c) W keeps `el:save` and the raw `send` causes the protected overwrite (counter 1) → RED. Separately, drop the main comparison from the release recompute → (a) is packaged → RED. Separately, `keld migrate` writes `attestation.mainDigest` by itself → (b)'s window is granted with no developer act → RED. Separately, hash only the main entry file → (e)'s helper change leaves `mainDigest` equal → RED. Separately, filter the set by file extension → (e)'s `handler.dat` change leaves `mainDigest` equal → RED. Separately, keep `keld.permissions.jsonc` in the set → (e)'s second run yields a different digest → RED. Separately, exclude declared preloads from the set (the r13 rule) → (e)'s preload change leaves `mainDigest` equal, and in (f) A stays attested: (f2) is packaged and (f3)'s raw `send` causes the protected overwrite (counter 1) → RED. |
| AC33 Final admission fence (r13, 0monish 4429155178; floor cells T2, `send` cells T3, (h) T4) | A granted route (T2: the floor `invoke` on Echo channel `1`; T3: `el:a`, with `el:danger` ungranted). A `profile-test-hooks` hold keeps an accepted message in Core's queue after `on_web_message` returned and before the fence. Independent counters: writes on the original and on the successor app link, each role's Bun handler, fence admissions and Guard evaluations, plus the next document's raw `message` listener. Cells: (a) positive: hold and release with document and role unchanged; (b) commit: hold A's message, the application's `loadURL` of the entry commits B, release; (c) role: hold, terminate the Bun role, start the successor, wait until the successor's main reports its `on('a')` registered (floor: its Echo handler; that report, not `route-state: ready`: #540 withholds readiness until old queued work is gone), release; (d) order, T3: hold `send('danger')` and proceed as (b); (e) late observation: the message passes the fence, its write completes, then B commits before the Bun handler returns; (f) pure Rust: the final FIFO stub answers `Full`, and separately `Disconnected`; (g) raw posts with the current epoch: a `send` while AC27's latch holds the route not ready with the role's handler registered, a `send` reusing an admitted `message` after its `send-result`, a second `invoke` while the first is held behind the reply latch, and, from T3, a floor `invoke` while a `send` is held behind AC27's latch, the two sharing the role's one DATA record; (h) outbound: main's `event` from the old role is held, the role retires, the hold is released; (i) pure Rust (r17, the r16 review's decision 3), four interleavings with barriers around both comparisons and inside the stub evaluator, each with independent zero-write counters on the original and successor links, a Guard-evaluation counter and a terminal recorder: (i1) revocation before Allow, committed before the first comparison; (i2) revocation in the gap, committed after the first comparison released the fence and before the Allow callback enters it, that is during `dispatch_privileged`; (i3) grant denial, once with a revocation committed during the evaluator and once without; (i4) already admitted, the revocation committed after the transaction's `try_send`, with a further barrier between the deciding comparison and `try_send`, at which the baseline's revocation waits on the fence; (i1) and (i2) each run once with a document revocation and once with a role retirement | (a) One fence admission, one write on the original link, one handler entry, one terminal. (b) 0 writes on any link, 0 handlers, 0 Guard evaluations; the `send` ledger records the `stale` terminal (floor: no terminal form, §4.4) and A's reservation is released once; B's raw counter for anything carrying A's `document` reads 0; B's own message is then admitted once. (c) 0 writes on either link, 0 handlers on either role; the live document gets one `send-result` with disposition `route-retired`, certainty `not-dispatched` (floor: one `invoke-result` error, ignored if the bridge already settled at `route-state: retired`, §4.3); the charge follows #540 §4.9; after `route-state: ready` a fresh message is admitted once on the successor. (d) The `stale` terminal, no `KELD-GUARD003`, 0 Guard evaluations (#1191 §4.4 step 2). (e) One handler entry on the original role, a G₁ effect only; nothing is rolled back, and B sees 0 posts for it. (f) `Full`: no write; `refused`, `KELD-WV-011`; the reservation is released once. `Disconnected`: no write; `route-retired`, `not-dispatched`; the reservation is released once; no successor write. (g) Each is refused before any queue: the reused `message` at step 3a with no post (`Refusal::UsedSequence` 1, r17), the others at capture with §4.4's terminal: 0 queue entries, 0 handlers. (h) 0 posts of that `event`. (i1) 0 Guard evaluations, 0 writes on either link, and the stale (document) or `route-retired`, `not-dispatched` (role) terminal. (i2) 1 Guard evaluation, 0 writes on either link, the same terminal. (i3) With the revocation: 0 writes and that terminal, never `KELD-GUARD003`; without it: `KELD-GUARD003`, 0 writes. (i4) 1 write on the original link, 0 on the successor, and the admitted path's terminal (Bun's, or `outcome-unknown` if the link then fails), never `stale` or `not-dispatched`; at the further barrier the recorder shows the revocation committed after the write. | Omit every fence comparison (the first, the one inside `on_allow` and the denial's; r17r: "the final comparison" named the second alone, which (b) cannot see) → (b) reaches the old role's handler → RED (in (c) it can only try the dead original link, so (i1)'s role run decides that cell: write counter 1). Separately, compare only `G` → in (i1)'s and (i2)'s role-retirement runs the comparisons pass and the stub original FIFO takes the frame (write counter 1) → RED. Separately, compare only the role → (b) reaches the handler → RED. Separately, drop the comparison before Guard → (d)'s and (i1)'s Guard counters read 1 → RED. Separately, select a denial's terminal without its comparison → in (i3) a revocation wins during the evaluator and the terminal is `KELD-GUARD003` → RED. Separately, retarget a role mismatch to the live link → (c) writes on the successor link → RED. Separately, capture the role at dequeue instead of at admission → (c)'s ticket names the successor, the comparison passes and the successor is entered → RED. Separately, leave the fence after the deciding comparison and before `try_send` → at (i4)'s further barrier the revocation commits first and the original-link write follows it (the recorder's order) → RED. Separately, trust the bridge's `ready` bit, with no check at capture → (g)'s raw `send` reaches the handler → RED. Separately, skip step 3a → (g)'s reused `message` runs a second handler entry → RED. Separately, reserve only for `send` → (g)'s `invoke` during the held `send` reaches Echo → RED (a second `invoke` during a held one shows it too, now that r17 dropped the busy-while-live capture rule). Separately, check only the document at rule 1 → (h) posts the old role's `event` → RED. Separately, answer `Disconnected` as `Full` → (f) reports `refused` → RED. If #540's `DocumentRetired` watermark hides (b)'s flip on device, that cell is defence in depth and the pure `wv2_admission_fence` interleaving, which has no such layer, decides the rule. Separately, for a `send`, keep the first comparison and drop the one inside `on_allow` → (i2)'s original-link write counter reads 1 → RED ((b) cannot decide this one for a `send`: its hold ends before the first comparison, which refuses it). Separately, recompare after `try_send` and report a revocation that came later as `stale` → (i4)'s terminal reads `stale` while its write counter reads 1 → RED. |
| AC34 Event decode before dispatch (r13, 0monish 4429155182; T4) | AC27's harness. A Bun fixture issues #540's `Deliver` with payload bytes `[255]`, past #1190's encoder (the Host treats them as opaque, `gh540-compat-ipc.md:195`), so a syntactically valid `event` carries `JsonBytes` `[255]`. Cells: (a) `[255]` with a listener registered; (b) `[255]` with none; (c) a valid value with none; (d) a valid value and a listener that throws; (e) a valid value and a listener that returns. The page counts `window` `error` events | (a), (b): exactly one `consumed` with `{status:"refused", code, message}`, `code` being #1190's registered code for the failure (#1190 requires a typed rejection for golden `ff`; its class is `MalformedValue`, INFERRED from its three classes), 0 listener calls, page `error` counter 0; the record is released once and the `Deliver` REPLY carries `Refused` with that code and the registry's text (§4.4 rule 5). (c) One `consumed` with `{status:"no-listener"}`, no future-listener queue: a listener added later is not called. (d) One `{status:"consumed"}`, the page `error` counter rises by 1 with the listener's message (AC27's cell). (e) One `{status:"consumed"}`, `error` counter 0. | Catch every failure in one `catch` as `consumed` → (a) reports `consumed` → RED. Separately, rethrow the decode error → (a)'s page `error` counter reads 1 → RED. Separately, look up listeners before decoding → (b) reports `no-listener` → RED. Separately, report every no-dispatch outcome as `consumed` → (c) reports `consumed` → RED. |
| AC35 Floor channel (r14, 0monish 4429800832; T2) | T2's actual bridge, admission path and `decode_wv_link`; one eligible document, the role admitted and ready, the view's `admitted_channel` being Echo `1`. The page skips `window.keld.invoke` and posts byte-valid raw v2 `invoke`s with the current epoch and a fresh `request`: (a) `channel: 2`; (b) `channel: 3`, KEL-142's reserved lifecycle channel; (c) `channel: 2` while a floor `invoke` is held behind the reply latch. Independent counters: queue entries, reservations, fence admissions, app-link writes keyed by channel and frames received at Bun keyed by channel | (a), (b): one `invoke-result` error, `KELD-WV-011`, detail `renderer channel is not declared by this build`; every counter 0. (c) The same refusal; the held `invoke` keeps its reservation and its `invoke-result` is posted once after the latch. The refusal carries a higher `request`, so the bridge rejects its pending floor `invoke` outcome-unknown when the refusal arrives, and the late result matches nothing (§4.3, r17; divergence 7). After each cell a floor `invoke` on Echo `1` resolves with one Echo entry. | Omit the check → (a)'s post is captured and admitted, and one app-link write happens where the baseline has none: on channel 2 if the forwarder stamps the page's id, on Echo `1` if it reuses `begin_echo_call`'s fixed `ECHO_CHANNEL` write (`app_session.rs:6155-6162` at `457a9c3b`) → RED, whatever `window.keld.invoke` does, because the post is raw. Separately, compare with a literal `1` instead of the view's id → in pure Rust a view created with id 7 admits channel 1 (macOS's control `admitted_channel_is_the_host_supplied_id`, `macos_bridge.rs:1061` at `457a9c3b`) → RED. |
| AC36 Consumer disposition is Host-checked (r14, 0monish 4429800827; pure half T4a, device cells T4b) | AC27's harness and a Bun fixture's `Deliver` on `a`. Delivery 1's post has returned `S_OK`, and a page-supplied `ipcRenderer.on('a')` listener, which runs inside the bridge's dispatch, posts a raw exact-key `consumed` (the predicted key, as AC30 (f2)) with `{status:"refused", code, message}` before the bridge's own `consumed`. Cells: (a) `code:"KELD-GUARD003"`; (b) `code:"KELD-WV-013"`; (c) `code:"KELD-COMPAT-001"`, an existing evidence code, and `code:"KELD-COMPAT-999"`, an unallocated one, each on its own delivery; (d) as (a), with a fixture bridge build that posts no `consumed` for delivery 1; (e) a registered code with `message:"KELD-GUARD003: denied"`. Counters: `Refusal::ConsumerCode`, ledger release, the `Deliver` REPLY's disposition, and every string the Bun caller receives | (a)–(c): the refusal counter rises by 1 per forged post and the release counter stays 0 until the bridge's `consumed`, which releases the record once; the one `Deliver` REPLY is `Consumed`; no string the Bun caller receives contains the forged code. (d) No release and no REPLY; at #540's 5,000 ms missing-receipt bound (stub clock in the pure test) route admission closes and the route retires; the caller's one rejection is #540's retirement outcome and carries no forged code; the charge follows #540 §4.9. (e) One `Deliver` REPLY `Refused` with that code and a `message` byte-equal to the registry's text; no string contains `KELD-GUARD003`; the record is released once, and the bridge's later `consumed` releases nothing. | Forward any bounded code (the r13 rule) → in (a) the `Deliver` REPLY is `Refused` with `KELD-GUARD003`, and in (b) with `KELD-WV-013` → RED. Separately, test only a `KELD-COMPAT-` prefix → (c)'s codes reach the caller → RED. Separately, release on a refused receipt → (a)'s release counter reads 1 before the bridge's `consumed`, which then releases nothing → RED. Separately, forward the page's `message` → (e)'s caller string contains `KELD-GUARD003` → RED. |
| AC37 Raw v2 envelope fields (r14 sweep; (a)–(d) T2, (e), (f), (i) T3, (h)'s decoder cells T4a, (g) and (h)'s device cells T4b) | T2's admission path and the real `decode_wv_link`; T3's forwarder; T4's facade and #1190's decoder. Each raw post carries the current epoch and a fresh sequence and is otherwise byte-valid, so one field decides. (a) `bind` with an extra `document` key; `invoke` with, one at a time, `request` `0`, `4294967296` or `1.5`, `channel` `0`, `65536` or `"1"`, a 31-character or upper-case `document`, a payload element `256`, a 4,097-element payload, an extra `role` or `url` key. (b) `bind` padded with JSON whitespace to 4,097 bytes. (c) A `request` reused after its `invoke-result`; positive, T3: `request: 1` and `message: 1` in one document. (d) T2's floor-only build: a raw `send` on `a` and a raw `consumed`. (e) `send` with, one at a time, `message` `0` or `4294967296`, a 257-byte `channel`, a numeric `channel`, `"channel":"\ud800"`, a string `payload`, a 4,097-element payload, an extra `role` key. (f) `send` with `channel` `""`, and with 256 U+0000 characters. (g) With `on('a')` granted: `send` with payload `[255]` (#1190's golden `ff`), and with an argument vector of 17 nulls (20 encoded bytes). (h) With delivery 1's post returned and its record outstanding, from a page-supplied `ipcRenderer.on('a')` listener inside dispatch (AC36's path; the bridge's own `consumed` comes after it): `consumed` with `delivery: 0`, `{status:"stale"}`, `{status:"route-retired","certainty":"not-dispatched"}`, `{status:"consumed","code":"x"}`, `{status:"refused"}`, a 65-byte `code`, a 769-byte `message`, and one padded to 4,097 bytes. (i) A `pushState` to a URL with a 5,000-byte query, then a granted `send`, with a Bun fixture recording `RendererMessage.url`; and a `send` from a document whose committed URL is over 4,096 bytes | After every cell a floor `invoke` still succeeds, and from T3 so does a granted `send`, except in (i)'s over-bound document. (a), (b), (e), (h): refused by the carriage step, by `decode_wv_link` or, for the `document` spellings, by step 2, with a typed reason; ticket, reservation, release and Bun counters 0; in (h) delivery 1 stays charged and the bridge's genuine `consumed` then releases it once. (c) Used at step 3a: no post (`Refusal::UsedSequence` 1, r17) and no second Echo entry; the positive pair is admitted. (d) Each refused with no post (§6 T2): 0 reservations, 0 writes. (f) `send-result`, `refused`, `KELD-GUARD003`, byte-exact and inside the field and CONTROL bounds (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:621-628`); 0 Bun entries. (g) 0 `on('a')` listener calls; `send-result` with disposition `refused` and a code of §4.4 rule 5's set; the reservation is released once. (i) `url` is the committed URL, without the pushed query; the over-bound document's `send` is refused at capture, `KELD-WV-011`. | Ignore unknown keys in the decoder → (a)'s `role`-bearing `invoke` is decoded → RED. Separately, accept a zero sequence → (a)'s `request: 0` is decoded → RED. Separately, cap CONTROL forms only at 65,536 bytes → (b)'s `bind` is decoded → RED. Separately, decode `consumed` with the terminal disposition type → (h)'s `stale` receipt is decoded → RED. Separately, keep one sequence for `message` and `request` → (c)'s positive `message: 1` is refused → RED. Separately, check the sequence for `send` only → (c)'s reused `request` adds a second Echo entry → RED. Separately, let T2's build forward a decoded `send` to `admit` → (d)'s app-link write counter reads 1 → RED. Separately, skip the receiving adapter's 17-argument refusal → (g)'s 17-null `send` reaches `on('a')` → RED. Separately, stamp `url` from the per-call `Source` → (i)'s Bun fixture records the pushed query → RED. |
| AC38 Duplicate and sequence orderings (r15, 0monish 4431715702; (c), (e)'s floor half, (l)'s floor run and (m)'s `invoke` half T2, (m)'s `send` half T3, the rest T4) | AC27's harness (T4) with `on('a')`'s completion held behind the test latch; in T2, the floor `invoke` behind the reply latch. The page takes each raw post's number from the AC26 recorder (the predicted key of AC30 (f1)), so the at-risk order holds; the recorder confirms that a raw post's number equals the bridge's next one where a cell says so (at-risk count above 0). Raw posts carry the current epoch unless a cell says otherwise. Independent counters: `send-result` and `invoke-result` posts keyed by document and sequence, `Refusal::UsedSequence`, Bun writes, each handler, ledger reservations and releases, the bridge's local `recordBusy` count. AC33 (g) is the after-completion replay, not these orders. Cells: (a) positive control: `send('a')`, its `send-result`, `send('a')`; (b) in-flight duplicate: hold message 1; a raw `send` with `message: 1` on `a`; `send('a')`; release; `send('a')`; (c) floor: hold request R; a raw `invoke` with `request: R` on Echo `1`; a raw `invoke` with `request: R` and `channel: 2`; a second `window.keld.invoke`; release; `window.keld.invoke`; (d) next number in flight: with M the last number the bridge used, a raw `send` with `message` M+1 on `a`, held; `send('a')`, which posts M+1; release; `send('a')`; (e) next number finished: a raw `send` with `message` M+1 on `a` and its `send-result` received, then `send('a')`; floor half: a raw `invoke` with the bridge's next `request` on `channel: 2` and its `invoke-result` received, then `window.keld.invoke`; (f) a large gap: a raw `send` with `message` M+100 on `a`, held; `send('a')`, which posts M+1; release; `send('a')`; (g) slot held elsewhere: two windows on one role; window 1's message held; in window 2 a raw `send` on window 2's next number; after its `send-result`, `send('a')` in window 2; release; `send('a')` in window 2; (h) two windows, one number: window 1's message 1 held; window 2's first `send('a')`, also message 1; release; `send('a')` in window 2; (i) navigation: A's message 1 held; the application's `loadURL` of the entry commits B; the replay hook delivers a duplicate carrying A's `document` after B's `ContentLoading`; B's first `send('a')`, message 1; release; `send('a')` in B; (j) wrong nonce: a raw `send` with the bridge's next number and a `document` not byte-equal to the current one; `send('a')`; (k) teardown: message 1 held; the application's `loadURL` commits B; release, so Bun's terminal arrives for a replaced document; (l) lost notification: AC27's restart cell, with a test hook keeping `route-state: retired` from being enqueued (the fifth-control case of #540 `:557`; a held one would stop the successor's readiness, `:559-560`); the successor's `route-state: ready`; `send('a')`; in a separate run the same with a floor `invoke` held instead, then `window.keld.invoke` after the `ready`; (m) pure Rust, step 3a over a stub ledger and a stub bridge: a duplicate before and after the terminal's post, with the ledger's release before that post; a raw number refused for quota, then the bridge's post of that number with the refusal still in flight, the quota now free; a fresh number after the ledger's release and before the older number's terminal is posted, then a duplicate of the older number; a `ready` for the role `bound.ready` already announced, with a send pending; a send crossing a successor's `ready`, `retired` lost; the bridge's own number live while a raw higher number is refused for quota (r17r, the `send` twin of AC35 (c)); (n) exhaustion: a raw `send` with `message` 4294967295 on `a` and its `send-result` received; `send('a')` twice; `window.keld.invoke`; the application's `loadURL` of the entry commits B; `send('a')` in B; (o) channel domain: `ipcRenderer.send` with a 257-byte channel, and separately with `'\ud800'`; `send('a')` | (a) Two handler entries, two `send-result`s, no `recordBusy`. (b) The raw post: 0 Bun writes, 0 handler entries, 0 reservations, `UsedSequence` 1, 0 posts for message 1 before the release. `send('a')`: one local `recordBusy`, no post. After the release: exactly one `send-result` for message 1, release counter 1, and the next `send('a')` is posted as message 2 and reaches `on('a')` (counter 2). (c) Both raw posts: 0 Echo writes, 0 posts for R before the release; the first promise stays pending; the second `invoke` fails busy (KEL-142 AC6). After the release the first promise resolves once and the next `invoke` resolves. (d) The bridge's post: `UsedSequence` 1, 0 Bun writes, 0 posts; the bridge stays busy; after the release one `send-result` for M+1 settles it; `on('a')` rose by 1, for the raw post only, so the facade's call was lost and the receipt records it; reservation high-water 1, release counter 1; the next `send('a')` is posted as M+2 and admitted once. (e) `send('a')` is posted as M+2 and admitted once, with no refusal; the floor `invoke` resolves. (f) The bridge's post of M+1 is used: no post for M+1 in the whole run, `UsedSequence` 1, 0 Bun entries; until the release the bridge stays busy and a `send('a')` is a local `recordBusy` (the lost call and the wait are divergence 7's, recorded); after the release the raw record's result for M+100 raises `seen` and settles M+1 once as outcome-unknown, one renderer-local diagnostic, and `send('a')` is posted as M+101 and admitted once. (g) One `send-result`, `refused`, `KELD-WV-011` in window 2 for the raw post, reservations unchanged; `send('a')` in window 2 is refused the same way, with the next number; window 1's record is untouched and releases once; after the release window 2's `send('a')` is admitted once. (h) Window 2 gets one `send-result`, `refused`, `KELD-WV-011`; `UsedSequence` 0; after the release its next `send('a')` is posted as message 2 and admitted once. (i) The duplicate: `Refusal::Epoch`, 0 posts. B's message 1: one `send-result`, `refused`, `KELD-WV-011`, while A's record stays charged (role-wide). After the release: 0 posts for A's terminal, A's release counter 1, and B's message 2 is admitted once. (j) `Refusal::Epoch`, 0 posts, the watermark unmoved; `send('a')` is posted with that same number and admitted once. (k) 0 posts of that `send-result` (rule 1), release counter 1, no second release. (l) `ready` settles the send with one outcome-unknown diagnostic; the next `send('a')` is posted and admitted once; in the floor run that `ready` rejects the pending `invoke` with `routeRetired` and the next `invoke` resolves. (m) Before the post and after it: no post for the duplicate; the terminal is the number's one post, and the stub bridge settles on it once. Crossing: the bridge's post of the number the raw refusal carries is used and gets no post; the refusal settles the stub bridge once, and the number never becomes live. A fresh number after the ledger's release and before the older number's terminal is posted is admitted if the ledger's record is free (r17 drops r15's busy-while-live capture rule), a duplicate of the older number gets no post, and the older terminal is posted once. Announced `ready`: no post, and the stub bridge stays busy until the terminal. Crossing a successor's `ready`: one outcome-unknown, no replay, one ledger record, and the terminal matches nothing. Raw higher number refused while the bridge's is live: the refusal settles the stub bridge once as outcome-unknown; the live number's terminal is then posted once and matches nothing, with no second settlement; the release counter reads 1; and a bridge `send` before that terminal is refused busy at capture, not used. (n) Each `send('a')`: no post, one renderer-local `routeClosed` diagnostic, not busy. The floor `invoke` resolves. B's `send('a')` is posted as message 1 and admitted once. (o) Each call: no post, one renderer-local diagnostic, not busy; `send('a')` is posted with the next number and admitted once | Post a refusal for a used number (the r14 rule for a live one, r16's `Spent` rule otherwise) → in (b) a `send-result` for message 1 precedes the release, the `recordBusy` count reads 0, message 2 is posted early and refused, and the genuine terminal matches nothing; in (f) one `send-result` for M+1 is posted; and AC33 (g)'s post counter for the reused `message` reads 1 → RED. Separately, run step 3' before step 3a → (c)'s `channel: 2` post answers R and the first promise rejects → RED. Separately, key the watermark on the number alone, without view, `G` and form → (h)'s window 2 message 1 reads used and gets no `send-result`, so its next `send('a')` is a local `recordBusy`, and (i)'s B likewise → RED. Separately, move the watermark only on admission → in (m) the bridge's post of the refused number is admitted, and the refusal carrying that number settles the stub bridge while the record is live → RED. Separately, classify before step 2 → (j)'s forged nonce uses the number, the bridge's `send('a')` with it gets no answer and the next `send('a')` is a local `recordBusy` → RED. Separately, remove `seen` → (e)'s `send('a')` reuses the used number M+1, gets no answer and the next `send('a')` is a local `recordBusy` → RED. Separately, drop the bridge's settlement on a higher-numbered result (r17) → (f)'s bridge stays busy after the raw result and every later `send('a')` is a local `recordBusy` until the document ends → RED. Separately, settle only on `retired` → (l)'s `send('a')` is a local `recordBusy` while ready, and the floor run's next `invoke` fails busy → RED. Separately, post every `ready` → in (m) the stub bridge settles a live send as outcome-unknown → RED. Separately, drop the bridge's exhaustion check → (n)'s first `send('a')` posts 4294967296, `decode_wv_link` refuses it with no post and the bit stays set, so the second is a local `recordBusy` → RED. Separately, drop the bridge's channel check → (o)'s post is refused at the decoder with no post and the bit stays set, so `send('a')` is a local `recordBusy` → RED. |
| AC39 Digest census on GH-497's output set (r15, 0monish 4431715705; T5) | A fixture tree holding exactly GH-497's three outputs (`keld.config.ts`, `keld.permissions.jsonc`, `package.json`) beside the application's own inputs: a main file, a helper, two declared preloads, one of them flagged and attested, and a renderer bundle; no `keld.build.ts`, `keld.compat.ts`, `bunfig.toml` alias or tsconfig/jsconfig Electron mapping. The list is a fixture parameter until §10 Q15 lands. The `--write` cells need GH-497 T2 and §10 B10.1. Cells: (a) default `keld migrate`; (b) `keld migrate --write`, then the release recompute on a staged copy; (c) `--write` twice over one tree, and the recompute on a second checkout of it; (d) after (b), one byte changes in the other window's preload, and separately in the helper, then the recompute | (a) The report prints the digest labelled planned, and GH-497 M01's census reads zero writes and zero child processes. (b) Analysis and recompute list the same paths and file hashes and agree on `mainDigest`; M10's census shows no file beyond the three. (c) The digest does not move. (d) Each change moves the digest and the recompute refuses to package; after a `--write` re-run `verdict.mainDigest` moves, the attestation bound to the old digest no longer equals it, and the attested window fails closed (AC32 (b), (c)). | The writer generates one forbidden output, one single-fault build each for `keld.build.ts`, `keld.compat.ts` and a `bunfig.toml` electron alias → GH-497 M10's write census turns RED (#1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:115`, that census's owner; it runs here once GH-497 T2 lands). Separately, read the list from a `keld.build.ts` → the fixture has none, no census exists → RED. Separately, leave the declared preloads out of the census → (d)'s preload change leaves the digest equal → RED. Separately, leave the helper out → (d)'s helper change leaves the digest equal → RED. |
| AC40 Double consumption receipt on a live delivery (r16, [#540 comment 6544878084](https://github.com/gyldlab/keld/issues/540#issuecomment-6544878084), test 1; (f) T4a, the rest T4b) | AC27's harness. A Bun fixture issues a real `Deliver` on `a`; one page-supplied `ipcRenderer.on('a')` listener returns normally and the bridge posts its one `consumed`. A raw `message` listener the page added runs after the bridge's (INFERRED from `EventTarget` order, as AC30 (f2); the recorder logs the order, and the reverse order is AC30 (f3)'s case) and re-posts byte-identical `consumed` envelopes. Counters: ledger release, `Deliver` REPLY, event-record high-water, `Refusal` records, the receipt state's size. Cells: (a) positive control, no re-post; (b) one re-post; (c) nine re-posts, one more than #540's 8 diagnostic records; (d) after (b), a second `Deliver` on `a`; (e) a fixture bridge build holds delivery 1's `consumed` behind a latch, the harness terminates the Bun role, the latch opens, and after the successor's `route-state: ready` a new `Deliver` runs; (f) pure Rust over #540's ledger owner with a stub writer: `ReleaseConsumed` for an admitted `send`, the same call again, one with an unknown key, one that names a `delivery`, then one on a retired role with the link still open; 1,000 sequential deliveries, each with a duplicate receipt | (a) Release 1, REPLY 1. (b), (c) Release stays 1 and REPLY stays 1 (§4.4 matrix c3); no post answers a receipt. Whether a duplicate writes a diagnostic is #540's; if one does, it stays within the 8 fixed records, and if none does, that half has no at-risk record and (f)'s size cell alone decides boundedness. (d) The second event is posted once and gets one `consumed`; release 2, REPLY 2: the route stays healthy. (e) Nothing is posted for the late `consumed` and no second terminal exists (matrix c8); the charge follows #540 §4.9 (`:535-536`); after `ready` the new `Deliver` is posted once. (f) Each `ReleaseConsumed` gets one `Released`; release counter 1; one `send-result`; nothing acknowledges `Released` (matrix r1–r3). The receipt state's size is the same after delivery 1 and delivery 1,000. | Release on every exact-key `consumed` after the native half → (b)'s release counter reads 2 → RED. Separately, answer each `consumed` with a `Deliver` REPLY → (b)'s REPLY counter reads 2 → RED. Separately, keep a completed-key set to drop duplicates → (f)'s receipt state grows with each delivery → RED (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:533`). Separately, treat a duplicate as a protocol fault that retires the route → (d)'s second event is never posted → RED. Separately, leave a nonmatching `ReleaseConsumed` unanswered (one no-reply rule for every kind) → (f)'s second CALL never settles → RED. Separately, post a `send-result` per `ReleaseConsumed` → (f)'s `send-result` counter reads 2 → RED. |
| AC41 Wrong credential, as route D can mean it (r16, [#540 comment 6544878084](https://github.com/gyldlab/keld/issues/540#issuecomment-6544878084), test 2, mapped by §10 Q17; T4b) | Route D has one realm and one `document` nonce per document, so the reply's "wrong world credential" and "true recipient-world receipt" have no referent here (§2, §10 Q1 (c)). This AC runs each case a second credential could stand for. AC27's harness, two windows on one role. A fixture bridge build in window 1 holds delivery 1's `consumed` behind a latch after its post returned `S_OK`, so the record is charged and its native half is done, and only the receipt's own identity can decide. Cells, each before the latch opens: (a) window 2 posts `consumed` with **its own** current `document`, `delivery: 1` and disposition `consumed`, having received no delivery 1: a valid credential of another recipient, the shape of [comment 6392390082](https://github.com/gyldlab/keld/issues/540#issuecomment-6392390082); (b) an in-root iframe in window 1, given the current nonce by `window.postMessage` as in AC03, posts the same envelope through its own `chrome.webview`; (c) window 1's page posts it with a `document` not byte-equal to the current one, and, in a separate run where window 1 is document B after A and the held delivery is B's, the replay hook delivers it carrying A's nonce; (d) a separate run with no `event` outstanding and window 1's message 1 held behind AC27's latch: the page posts `consumed` with `delivery: 1`, a wrong-direction receipt on a number the `send` ledger holds. Then the latch opens and the true receipt arrives | (a)–(c) Release 0, REPLY 0, event-record high-water 1 and no second `event` until the genuine `consumed`, which releases once and gives one REPLY. (d) No release and no `send-result` for message 1 before the latch opens, then exactly one of each. A `consumed` the page posts with the current nonce from the recipient document is not a wrong credential on route D: it is the credential, and rule 4's native half and AC30 (f1)–(f4) bound it. No Host rule can separate page from bridge inside one document (AC30 (f2)). These are Windows route D's negatives; AC41 does not prove two-world isolation (r17, review decision 2). | Key the release by role and delivery, without the recorded document → (a) releases window 1's record before the latch opens → RED (that comment's mutant, in its route-D form). Separately, register the handler on `Frame2` too → (b) releases it → RED. Separately, skip step 2 for `consumed` → (c) releases it → RED. Separately, drop the direction from the ledger key → (d)'s release counter reads 1 before the latch opens → RED. |
| AC42 The page intercepts a facade call (r16, [#540 comment 6544878084](https://github.com/gyldlab/keld/issues/540#issuecomment-6544878084), test 3, §10 Q18; T4b) | AC27's harness; `el:a` and `el:b` granted, `el:c` not, with `ipcMain.on('a')`, `on('b')` and `on('c')`. The preload exposes `api.doA` and `api.doB`, fixed pass-throughs. At first inline the page builds its own wrapper, `const app = { doA: () => {}, doB: api.doB }`, and its code calls `app.doA()`, which returns without entering the preload. This needs nothing from the exposed key. Separately the page tries to replace `window.api` (divergence 7), and the receipt records whether that took effect; AC01 freezes the object, and no cell depends on the key. Cells: (a) swallow: `app.doA()`, then `app.doB()`; (b) substitute: the wrapper swallows `doA` and posts a raw `send` on `c`; (c) carry to a later document: the wrapper posts a raw `send` on `a`, the held-admission hook of AC33 holds it, the application's `loadURL` commits B, release; (d) pending credit: two windows on one role, window 1's `send('a')` held behind AC27's latch, window 2's wrapper posts 8 raw `send`s on `a`, each with a fresh number. After each cell `app.doB()` is called once ((c): in B; (d): after the latch opens). | (a) For `doA`: 0 posts on the AC26 recorder, 0 `a` handler entries, 0 `send-result`, no `event`, no facade callback, no reservation. (b) One `send-result`, `refused`, `KELD-GUARD003`, 0 `c` handler entries. (c) 0 handler entries, 0 writes on any link, B's raw counter for anything carrying A's `document` reads 0. (d) Each raw `send` gets one `send-result`, `refused`, `KELD-WV-011`; reservation high-water 1 across the role. In every cell the follow-up `doB` reaches `on('b')` once and nothing the framework emits reports success for the swallowed call: no `send-result` the Host did not produce from an admitted record (no Host-forged terminal), no post replayed after the cell (the AC26 recorder's post log and the Host's admission log agree). After the follow-up finishes, the current outstanding reservation count returns to its pre-cell baseline. Each charge is released once or retired with its role (bounded charge and retirement; r17, §10 Q18). The reservation high-water remains a separate capacity bound and does not decrease on release. The receipt records whether deliberate page suppression is outside the first-proof availability claim (§10 Q18). | (a) has no Host mutant: the swallowed call reaches no Keld code, so no Host rule decides it. Its control is on the oracle: remove the wrapper → the `a` handler counter reads 1 where the baseline reads 0 → RED, which proves the counters can move. Separately, remove the Host literal-grant step → (b)'s `c` handler counter reads 1 → RED. Separately, omit every fence comparison (the first, the one inside `on_allow` and the denial's), as in AC33 → (c)'s post reaches the old role's handler → RED (if #540's `DocumentRetired` watermark hides that flip on device, AC33's pure interleaving decides it). Removing only the comparison inside `on_allow` is not this control: (c)'s hold ends before the first comparison, which already refuses the stale message; AC33(i2) separately tests that removal. Separately, key the DATA ledger per document → (d)'s high-water reads 2 → RED. |
| AC43 Output-table control (r16, [#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045), control 1; T5; the writer's census needs GH-497 T2) | §4.8's decision table held as a data fixture, and the writer's key census over a generated tree, on GH-497 M04's own mapping check | Every key the writer emits has a row reading WRITTEN, with a real reader, an owner and a consumer test; every other row reads NOT WRITTEN or BLOCKED and the report prints its reason. `windows.<w>.preload` and `web` each have an explicit row. Until the GH-497 owner records a row, no route-D key reads WRITTEN. | Delete one row's owner → the mapping check fails → RED. Separately, the writer emits an invented key with no row (`windows.<w>.preloadPath`) → the census fails → RED. Separately, mark a row WRITTEN with no live reader → the check fails → RED. |
| AC44 M01 control (r16, [#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045), control 2; T5; default analysis needs GH-497 T1, `--write` its T2) | A temporary real directory on GH-497's M01 byte and file census, plus a child-process observer: one site `new BrowserWindow({ webPreferences: { preload: path.join(__dirname, 'p.js') } })`, and one whose preload path comes from a project TypeScript function `preloadPath()` whose body writes a marker file and spawns a child; `keld.config.ts` does the same at top level. Default analysis, then `--write` | Default analysis: 0 executions (the marker is absent), 0 child processes, 0 file writes; both sites' coordinates and the first site's preload path are identified statically; the dynamic site's preload path is not provable, so it reads UNRESOLVED / NOT WRITTEN with file, line and the responsible owner. `--write`: the marker is still absent, 0 child processes, the dynamic site is still not written, and it gets no row and no grant. | Execute the project module to read the path → the marker exists after default analysis → RED. Separately, execute it under `--write` only (the r15 recommendation) → the marker exists after `--write` → RED. Separately, spawn a child to resolve the path, without running the module → the child census reads 1 → RED. Separately, give the dynamic site a guessed path → the report golden differs → RED. |
| AC45 M07 control (r16, [#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045), control 3; golden half T5, device half T6) | Windows A and B. A's preload has literal `send('danger')` with only `ipcMain.handle('danger')`, literal `send('safe')` with `ipcMain.on('safe')`, and F-B's page-chosen sink; `ipcMain.on('computed')` is reachable only through that sink. B's preload has literal `send('other')` with `ipcMain.on('other')`. A hand-edited copy of A's manifest adds `el:computed` and sets `reachableSinks` to `"*"`. Device: T5's manifest on T4's facade, independent handler counters, raw v2 `send`s with the current epoch | Golden: A's `channels` is exactly `["el:safe"]`, proposed only, subject to Host admission; `danger` is reported `invoke`-only; the computed sink reads UNENUMERABLE with its caller and registration locations; `el:other` is absent from A; no `el:*`. The hand-edited manifest's grants are rejected: `reachableSinks` holds literals only (T3's check). Device: raw `send`s on `danger`, `computed` and `other` from A are each `KELD-GUARD003` with 0 handler entries; `send('safe')` reaches `on('safe')` once. | Drop method compatibility (a union by channel, M07's named mutation) → `el:danger` is proposed → RED. Separately, count a computed channel as reaching literals → `el:computed` is proposed → RED. Separately, union across windows → A gains `el:other` → RED. Separately, let the Host accept `"*"` (the r15 rule) → the hand-edited `el:computed` loads → RED. Separately, remove the Host literal-grant step → the raw `send` on `computed` reaches its handler → RED. |
| AC46 Delivery control (r16, [#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045), control 4; T6; a GH-497 M17/Host/OS test, not a static pass) | An approved real schema and the original draw.io paths on a real device, through the existing boot and package owners and GH-499's artifact. Blocks on those owners confirming the layout (§10 B10.1) | The actual staged main's entry-relative sibling modules, its preload bytes and its web assets are present and used with their original path semantics, recorded with file hashes. The preload bytes admitted equal `windows.<w>.preload.digest`. | Remove one required preload → qualification fails with AC14's typed refusal → RED. Separately, remove one required web asset → qualification fails → RED. Separately, stage only the entry (GH-497's named failure, #1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:85`) → the sibling import fails → RED. |
| AC17 Receipt | A Windows acceptance claim | Runtime `BrowserVersionString`, OS build, head, the pinned Bun version, manifest digest, preload digest, main-code digest, per-AC effect and credit counters, the actual terminal order, each RED control's output. | Drop the runtime string → validator RED. Separately, mark `WebMessageReceived` mocked → validator RED. |

## 4. Design

### 4.1 Atomic decomposition (decision input)

| Atom | Owner / boundary | Inputs → outputs | Failure mode | Observable | Evidence |
| --- | --- | --- | --- | --- | --- |
| A1 Script registration | `keld-wv` Windows backend, before the window's first navigation (for a compat window, the application's own `loadURL`, #459; `navigate_initial` only for schema-1 boots) | bridge + wrapped preload text → one document-created script id | Script absent from first document | AC01 | FACT: registration async (Microsoft). UNKNOWN: whether awaiting completion before `Navigate` is needed on 156 (P1 N3b did not falsify) — §10 Q5. |
| A2 Realm identity | WebView2; not controllable | document-created script runs in the main world of every top-level document and same-process frame | Page poisons built-ins; bridge text in frames and in error pages | AC02, AC03 | FACT (E1/E2; E5 `p1-exec-b`: bridge ran in the `about:srcdoc` error page). |
| A3 Event identity (frame) | WebView2 routing | frame post → `Frame2.WebMessageReceived` only | Host registers the frame event | AC03 | FACT: frames guide; E5 trigger q: same-origin srcdoc posts via `parent` arrive with the parent's `Source`. |
| A4 Document eligibility | #1192 §4.4 (KEL-102 verified resource identity); W3's served record `(root, components)` | committed main-frame document + `IsErrorPage` + allowed `NavigationId` + resource identity (§4.5) → qualified / FailedClosed | URL-text spoof; error page at an app URL; an equivalent spelling decided differently from W3 (two component equalities) | AC04, AC25 | FACT: E5 qualified by URL only (probe), so resource-identity qualification is UNTESTED on Windows; FACT: `about:srcdoc` error page committed 5/5 with `Source=about:srcdoc`. |
| A5 Sender authentication (Source, per call) | browser-stamped `Source` URL; `keld-guard`'s one `file:` URL parser (W3 #1185 §4.4) | parse; scheme equal to the committed document's (`https` or `file`); `https`: tuple origin equal; `file:`: empty host and the parser returns in-root components | Opaque-origin schemes (`about:`, `data:`, `blob:`, `chrome-error:`); comparing opaque origins by serialisation (wrong: every opaque origin serialises to `"null"`) or by `Url::origin()` (wrong: `file:` origins are opaque and unique, so nothing matches); a full-URL comparison (wrong: it breaks after history changes); a second path matcher beside the parser; string-loaded documents | AC05, AC18, AC20 | NOT EVIDENCE for this rule: in E5 (`https` only), 0 of 110,575 previous-document messages arrived after the next document's `ContentLoading` in all 96 trials, so its "0 mis-attribution" count had an empty at-risk set and the weaker mutant rules scored 0 too; the statistic discriminates no rule (§10 B7). FACT (source probe, 3/3): `NavigateToString` → `Source = about:blank`, origin `"null"`; `file://` → full file URL, origin `file://`. FACT (source probe v2, 3/3): `Source` **follows the history URL** — after `pushState`/`replaceState`/hash change it reads `…?route=2#frag`, `…?route=3`, `…?route=3#h2`, each preceded by `SourceChanged(IsNewDocument=false)`; an entry URL's query appears in `Source`; a message posted immediately after `pushState` still carried the pre-push `Source`. Hence identity is decided once at commit (A4) and `Source` is a per-call scheme/origin/root check, never a full-URL equality. FACT (`url` 2.5.8, locked in `Cargo.lock`: `origin.rs` L33, doc-test `lib.rs` L859–863): a `file:` URL has an opaque origin and two parses of the same file URL have unequal origins, so origin comparison cannot decide `file:`. Safety of the `file:` path as identity still rests on KEL-102 verification (B6). |
| A6 Document epoch | Host-minted 128-bit nonce; page-readable on route D, a correlation tag, not a secret (§10 Q1(c)) | `ContentLoading` → mint, no post; the document's verified `bind` → one `bound` (§4.3) | A `bound` posted before the bridge's listener exists is lost; a `bound` reaches a replaced document; a duplicate, stale or early `bind` mints or replenishes; an old same-root document's late `bind` takes one of the new document's two posts (§10 B9); a previous-document message arrives after the next commit | AC06, AC08, AC29 | FACT (E5): the epoch posted at `ContentLoading` reached the new document 24/24 per variant (12 trials × 2 documents), 0 wrong-document deliveries; a post made at `NavigationStarting(B)` was received by A 96/96. Cross-document ordering observed, not documented. E5 measured that push: feasibility only, not evidence for the bind→bound order. UNKNOWN: whether a previous-document message can arrive after the next `ContentLoading` (E5's at-risk set was empty) — §10 B7. DESIGN (r11, §10 Q1(b) RESOLVED): `bound` answers the document's verified `bind`; its evidence is AC29's device cells, not yet run. |
| A7 Authorization | `keld-guard` via `dispatch_privileged` in `keld-core` (#1191 T4) | principal + borrowed window grants + `el:c` → Allow / GUARD003 | Second evaluator; over-grant at generation time | AC09, AC13, AC14 | FACT: `windows` ignored today (`lib.rs:625-628`); #1191 is an open draft. |
| A8 Navigation authority | Host `NavigationStarting`; W3 rule A″ (§4.6) | raw `Uri` → scheme-prefix dispatch (`url_scheme_is`); `file:` → parser components (one component equality) and raw query (byte-exact) against the `file:` allow forms; any other scheme → arch 03 §2 matcher on the raw string → `SetCancel` at +0 or proceed (+1 only at commit) | in-root membership taken as allowlist membership; `about:srcdoc` and `document.open` unvetoable | AC10, AC11 | FACT (E5): b committed an error page 5/5 despite Cancel; g (`document.open`) replaced the document 5/5 with **no** `NavigationStarting`. |
| A9 Popups | existing deny-all | handled | — | AC12 | FACT: code. |
| A10 Static classification | `keld migrate` (`keld-cli`) | preload AST + digest, main-code digest + `ipcMain` literals → verdict (flag sites, reachable sinks) + grants | False negative (a narrowing or data-holding site passes unflagged, including a gate on state that is not page input) | AC15, AC22(a), AC31 | FACT: verb reserved (`verb.rs:24,75`). FACT (pinned draw.io blob `44f2f22f`, read directly): the rules of §4.8 flag seven sites (§4.8 table). UNKNOWN: whether rule 2 has false negatives on real preloads — T5 is not built; falsifiers are AC15's mutants and a corpus preload whose narrowing passes unflagged. |
| A11 Evidence | this spec + keld-research#34 | hashed runs → claims | Second runtime/OS claimed; zero-failure claimed with an empty at-risk set | AC17, B7 | FACT: one runtime, one OS build, one device, `https` only; E5's attribution statistic had no at-risk messages. |
| A12 Host→renderer delivery | `keld-wv` post path + #540 envelope | reply/event + target epoch → post or drop | A post reaches the next document's raw listener; a page `consumed` releases an event record before the Host observed its post (§4.4 rule 4) | AC21, AC24, AC22(e), AC30 | DESIGN (§4.4: generation check plus in-flight hold). FACT (E5): posts made at `NavigationStarting` reached the old document 96/96; a cancelled `about:srcdoc` navigation still raised `ContentLoading` (trigger b: `NS+Cancel > CL > NC(ok=False)`). UNKNOWN: delivery of a post handed to the engine before `NavigationStarting` and still in flight at commit (B7 arm H; non-zero with the hold is a blocker). |
| A13 Isolation reporting | `@keld/electron` `process` subset (#1155) on Windows | → `process.contextIsolated` | Facade reports isolation it lacks | AC23 | FACT (Electron `v45.1.0` `shell/renderer/renderer_client_base.cc:236-237`): `process.contextIsolated` is the frame's `context_isolation` preference; FACT (`shell/renderer/api/electron_api_context_bridge.cc:1145-1169`; `v44.2.0` `lib/renderer/api/context-bridge.ts:3-11`): `exposeInMainWorld` throws when it is false. |
| A14 Attestation trust | developer, recorded in `keld.permissions.jsonc` (§4.8 rule 3) | flag sites → attestation bound to the preload and main-code digests | Wrong attestation: narrowing silently lost; a main-only change, or another window's preload edit, leaves it stale | AC19, AC32 (mechanism only) | DESIGN: no Keld party vouches for third-party attestations; the T6 qualification attestation is independently reviewed (§6 T6). |
| A15 Preload gate | bridge gate (§4.3) | committed top-level document → app preload runs or not | an epoch without the preload (a spelling-sensitive gate); the preload or argv in a remote document or error page | AC25 | DESIGN: the gate tests only top-level + `file:` scheme, and every committed top-level `file:` document is Host-served in-root bytes or a Host refusal (`403`, `404`, `413`, `503`) (rule A″ + W3 serving), so every document §4.5 makes eligible under B3's proposal gets the preload. UNKNOWN until the T2 cell (W3 Q7): whether a Host refusal commits as an error page or as an empty `file:` document; either way it gets no epoch and no `onLoss` (AC25 (f)/(h)). |
| A16 Wire grammar and carriage | #540 CompatV2 (`keld.wv-link` v2); `keld-wv`'s one `decode_wv_link`; WebView2 WebMessage strings (§10 Q1(a)) | top-level `TryGetWebMessageAsString` string → strict bounded UTF-8 → one closed v2 variant or a typed refusal | a v1, unknown-kind, wrong-direction or duplicate/extra-field envelope, a non-string message or a non-`JsonBytes` payload is admitted; `get_WebMessageAsJson` becomes a second parser; a second decoder or a fallback mode appears | AC26, AC27, AC37 | FACT: `decode_wv_link` is v1-only at `457a9c3b` (`crates/keld-wv/src/wv_link.rs:131-197`; `v != 1` refused at `:156`; kinds `bind`/`invoke` only, `:160-195`). FACT (#1122 `d9211a96` §4.5): the CompatV2 forms and "A mismatched `v` refuses, never switches the selected mode". DESIGN: the carriage is the #540 wire owner's decision (§10 Q1(a)); it changes the carrier, not the v2 schema. |
| A17 Process-failure kind | WebView2 `ProcessFailed`, through the one per-view handler W2 r16 D8 registers (W1 adds its kind dispatch, §4.10); W2's release barrier (#1188) for the terminal | kind → reload on the surviving control, or revoke everything and end the session | a closed controller is navigated; a renderer exit ends the session | AC24 (11, 14, 15), AC28 | FACT (Microsoft Learn, process-related events, `ms.date` 2023-07-13): a browser-process exit closes every associated control, which "need to be recreated"; after a main-frame renderer exit `Reload` may be used, and the impacted frames' content "is replaced with an error page" (whether that raises navigation events is UNKNOWN, §4.5). FACT: `keld-wv` registers no `ProcessFailed` handler at `457a9c3b`. FACT (#1280 `95594e88` D8 (3)): there only a pid-matched abnormal `BrowserProcessExited` receipt latches `AbnormalExit`, and a receipt after a rebind is foreign. DESIGN: the terminal is W2's `AbnormalExit`, latched at the first `poll` after this `ProcessFailed` under #1280 r16 D8 (`be9e9e56`) (§10 Q13 (a)). |
| A18 Final admission | `keld-core::app_session::PrimaryRouterHandle`, the one owner W3 §4.7 names; the native STA and the runtime role owner update its fence synchronously | Host ticket captured at admission + bounded message → one fence transaction (compare with live owners, final FIFO handoff), after a first comparison and Guard for a `send`, or one typed terminal | Queued work reaches a replaced document or a successor role; a second ticket or fence appears; the fence is held across I/O, Guard or a callback | AC33 | DESIGN (§4.4): the B21 owner decision covers the eval use; the r16 review accepts the renderer use as the implementation target, pending owner recording and race proof (§10 Q14). FACT: no such fence exists at `457a9c3b`; `window_router::write_payload` (`app_session/window_router.rs:77`) writes the socket. |
| A19 Event terminal | bridge (§4.3); #1190's one decoder; #1154's emitter | authentic `event` → decode → one `consumed` of three dispositions | A codec failure is labelled `consumed`; a decode error reaches the page; a record stays charged | AC27, AC34 | FACT (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:317-319`): the three dispositions are distinct. DESIGN (r13): decode precedes listener lookup. |
| A20 Floor channel | `keld-wv` step 3' (§4.4); the id comes from keld-core's channel table | `invoke.channel` + the view's `admitted_channel` → capture, or one typed refusal | A raw post reaches a channel the floor never declared; the check lives only in the page's JavaScript | AC35 | FACT (`macos_bridge.rs:406-408` at `457a9c3b`): macOS refuses `channel != self.admitted_channel` natively. DESIGN (r14): the same rule on Windows. |
| A21 Consumer disposition | `keld-wv`, before #540's ledger (§4.4 rule 5); the error registry for #1190's codes | raw `consumed` disposition → a checked receipt with registered text, or a refused receipt | A forged reserved code or text reaches Bun; a refused receipt releases credit | AC36 | FACT (#1190 `115af9ac` `docs/specs/gh544-endpoint-value-codec.md:233-238`): three classes, no number allocated (§10 Q16). DESIGN (r14). |
| A22 Sequence classification | `keld-wv` STA admission state, beside #540's ledger (§4.4 step 3a) | `message` or `request`, keyed by view, `G` and form → used (no post) or `Fresh` (r17) | A refusal shares its bytes with a live or completed record's terminal; a used bridge post leaves the bridge busy until a higher-numbered result settles it (§4.3) | AC38, AC33 (g), AC37 (c) | FACT (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:355-359`): the two result forms carry only `document`, the sequence and the outcome. INFERRED: `:603` names no wire carrier for a refusal (§10 Q17). DESIGN (r15; r17: review decision 2 accepts no post for s3 and refuses s4's post). |
| A23 Input census | KEL-19 for the list (§10 Q15); one digest function called by `keld migrate` and `keld build` | the existing tree, read only → sorted path and hash lines → `mainDigest` | The list needs a forbidden output; an input is left out; two functions disagree | AC32, AC39 | FACT (#1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:34,73`): `keld.build.ts` is not generated. FACT: neither `keld build` nor a list schema exists at `457a9c3b`. DESIGN (r15). |
| A24 Response matrix | W1's proposal over #540's parser, correlation and ledger (§4.4); the #540 wire owner records it | kind + state → reply, credit effect, terminal outcome | One no-reply rule for every kind leaves a `ReleaseConsumed` CALL unanswered; a second terminal; a duplicate releases credit | AC33, AC35, AC36, AC38, AC40, AC41 | FACT (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:321-322,531-533`): the receipt and terminal rules. r17: the r16 review accepts s3's no post and refuses s4's post; the merged row awaits the #540 owner's record (§10 Q17). |
| A25 Window identity (r17, proposed) | The `new BrowserWindow` creation site: the facade captures it, `Create` carries it as `site`, the Host resolves it against `windows.<w>.sites[]` with `keld_guard::preload_rel` and a per-file digest; owners GH-541/GH-1191, GH-531 F02-T4, GH-497, KEL-19, W3 (§10 Q2) | site string, rows, main file bytes → one row, or UNRESOLVED (zero grants) | A page-derived title, URL or run-time value selects an entry (r16's selector, rejected by review decision 1); a drifted line selects an old row; a wrong-case, relative or source-map path is accepted; a run-time preload override loads; an unresolved site falls back | AC13, AC14, AC44 | FACT: `WindowRequest::Create` carries only bounds at the pin. W1 r17 local Bun 1.4.4 probe, not yet published: wrappers share one site; `stackTraceLimit = 0` and a replaced `prepareStackTrace` are neutralised by the forced capture; `Reflect.construct` reports no census `new` site (a foreign `newTarget` none, a plain call its own position; r17r re-ran this and the coordinate vectors, correcting the BOM vector to `1:78`); an 8.3, `\\?\` or junction path resolves to the long true-case real path; a wrong-case import keeps the requested case. UNKNOWN: Bun's column semantics across versions (the upgrade gate); whether the bytes Bun evaluated equal the bytes the Host hashes, on a strict profile. |
| A26 Call suppression | Nothing Keld owns: the page's own realm; §10 Q18 | a page call → possibly no call | A promise of delivery for a call never issued; a privileged page-world handler | AC42 | FACT: on route D the page and preload share one realm (A2). UNDECIDED: whether this is an accepted limit (§10 Q18). |
| A27 Channel enumerability | `keld migrate`'s analyzer; #541/#552 for admission | sink call + active registration kinds → exact literal, or UNENUMERABLE with locations | A computed channel mints a grant; `"*"` lets a hand-added channel past the Host's subset check | AC13, AC45 | FACT (#1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:31`). DESIGN (r16, §10 B10.3). |

Independence: A16 runs after A3 and before A4–A7: a refused envelope never reaches them, and a well-formed one has no authority until they pass; its `Bind` branch calls A5's `source_ok`. A4 (eligibility) and A8 (navigation) are separate rules with separate
manifest keys; A5 and A6 are separate checks (only A6 separates a same-origin A→A2 pair), and
neither has discriminating natural-timing evidence yet (B7); A7 runs only after A3–A6 and A18's first comparison pass, outside A18's fence, and its Allow closure enters A18's transaction (§10 Q14);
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
an epoch (A4), and one it wrongly skips loses only its preload API (AC25 detects both).

### 4.2 Trust model: three Host rules instead of three worlds

1. **No IPC authority or Host-delivered data exists only in preload code.** The page can do
   whatever the preload can and read whatever the preload receives; the Host grants exactly
   the literals `keld migrate` generated for this window and this preload digest. A preload
   that may narrow what the page can cause or see is flagged (§4.8) and its window receives
   grants only with an attestation bound to the preload and main-code digests. The epoch nonce is page-readable (§2, §10
   Q1(c)): a freshness/correlation tag for the current Host-qualified document, not a secret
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

**Accepted divergences** (each becomes a T1 scoreboard entry; this list is the one owner):

1. Same-realm `exposeInMainWorld`: no copy, no function proxy; the page receives the
   preload's own function objects (and their source text via `Function.prototype.toString`).
2. The page reaches every granted channel directly, with any codec-valid arguments
   (#1190: ≤ 4096 bytes, Host-opaque), bypassing the preload. A payload that is not codec-valid
   is refused by Bun's receiving decoder, not by the Host (AC37 (g)).
3. Preload text and `process.argv` are treated as page-visible: exposed preload functions
   are page-reachable objects whose text `Function.prototype.toString` returns, and every
   preload use of argv after page code starts runs on page-replaceable built-ins. No secrets
   belong in `additionalArguments`; every argv read is flagged (§4.8 rule 2(c)).
4. Every inbound Host→renderer post to the window is page-visible through the page's own
   `chrome.webview` `message` listener — including replies to other callers, payload
   arguments a preload listener drops, and channels the preload never subscribes to (§10 Q12).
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
   `lib/renderer/api/context-bridge.ts:3-11`), and `process.contextIsolated` is that same
   preference (`renderer_client_base.cc:236-237`). The facade MUST NOT report isolation it
   lacks (AC23), and `keld migrate` constant-folds `process.contextIsolated` to `false` when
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
   (r17, §10 Q17), so the bridge stays busy, its later `send`s are local `recordBusy` and a pending floor
   `invoke` stays pending, until a result for a higher number settles it as outcome-unknown, a
   `route-state` ends the role or the document ends; at `4294967295` they stay closed until a new
   document (AC38 (f), (n)). The same rule lets a raw post with a higher number make the bridge report
   outcome-unknown for a genuine call that is still running (AC35 (c)). This is self-harm only, inside one document:
   the raw post is an ordinary send under its own grant, and the Host's ledger charges it and
   nothing else. It is not §10 Q1 (d)'s dropped call, which covers the bridge's own `recordBusy`;
   whether the #540 owner accepts it is §10 Q17.
8. AC1's preload trust root and rule 1's digest both rest on the unowned Windows trust root
   (§10 B4).
9. While a top-level navigation is pending (§4.4 in-flight hold) the Host delivers no reply or
   event to the old document; anything due then is discarded at commit — for example an
   `invoke` issued from a `beforeunload` handler never resolves. Electron keeps delivering
   to the old document until the swap. A navigation still pending at `NAV_TERMINAL_BOUND`
   ends with the current document FailedClosed without `onLoss` (§4.4 rule 2 (ii)), and a
   newer document that committed while an older navigation stayed pending is FailedClosed
   with it (rule 2 (iii)); Electron has no such bound. AC24; T1 scoreboard entry.
10. The app preload runs in every Host-served `file:` top-level document of the window that
   is not an error page, entry or not, and never in an allowlisted remote (non-`file:`)
   document or an error page; Electron runs it in every document of the `webContents`
   (§4.3, AC25). T1 scoreboard entry.
11. While one `send` is outstanding in a document (from its post until its `send-result` or
   a `route-state` that ends its role, §4.3;
   #540 `bound.limits.send_records: 1`), another `ipcRenderer.send` there is a **dropped
   call**: the adapter detects `recordBusy` synchronously before posting, and the void
   `ipcRenderer.send` returns `undefined` and emits exactly one bounded renderer-local typed
   `recordBusy` diagnostic (#1154 §4.7's policy, whose diagnostic is Host-private there but
   renderer-local here, because the page-world bridge decides and posts nothing). No v2
   `send` is posted, no Bun handler runs and no credit is consumed; it is not a queued call
   or an Electron-equivalent send. The #540 wire owner accepted this as a selected
   first-proof compatibility divergence (§10 Q1(d)); #1122 §4.10 permits void APIs and late
   failures as internal diagnostics ("Synchronous local error before admission";
   "Finite-capacity refusal … explicit Keld behavior, not unqualified Electron parity").
   The renderer's `outstanding` bit is the same-document check only, not the role quota:
   #540 §4.8 keeps one DATA record per direction across the authenticated role (at most one
   per document), so the Host/role ledger refuses a second reservation from another window
   on the same role (AC27), with no per-window quota, backlog or replay. Role-global
   exhaustion is detected only at the Host, which answers with that message's `send-result`
   (`refused`, `KELD-WV-011`, §4.4) and #540's exact release; no JS throw is fabricated. Whether a real application loses required
   behaviour this way is T6's send-capacity qualification gate (§6). Electron's
   `ipcRenderer.send` has no such refusal in its JavaScript layer (`v44.2.0`
   `lib/renderer/api/ipc-renderer.ts` L9–11). AC27; T1 scoreboard entry.
12. **Proposed, not accepted until §10 Q18** (r17: the r16 review accepts it as a route-D availability limitation,
   pending the GH-467/GH-484 security owner). A page can stop one of its own exposed-API calls
   before the preload function runs. Page and preload share one realm, so a page-side wrapper, a
   replaced key where the property allows it and a call never made all look the same to Keld: no
   post exists, so the Host sees nothing and can report nothing. This is availability, not privilege
   (AC42), and Keld promises no delivery of a call that was never issued. It is not divergence 7's
   case: there the preload ran and the bridge posted, a raw post had taken the number, and the Host
   holds the post (AC38 (d)).
13. **Proposed (r17, §4.8, window identity).** The Host loads the preload a window's row configures,
   never a run-time preload path: an application that computes or overrides `webPreferences.preload` when
   it creates a window gets the row's preload, where Electron loads the one passed; the pinned draw.io's
   `Object.assign({…}, opt)` at `electron.js` L748 would be such a site if the GH-497 owner admits a form that
   ties its preload to it, and until then it has no row at all (§4.8 item 7, r17r). `keld migrate` reports each such site. A main that
   Bun runs without a consumable source map has no site, and its windows get no grants. T1 scoreboard entry.

### 4.3 The bridge script

One function-wrapped script, no `eval`, registered once per WebView before first navigation.
Shared `@keld/electron` renderer facade; only the transport adapter is Windows-specific.

```ts
// Wire: ONLY #540 CompatV2 (`keld.wv-link` v2, #1122 §4.5). `wire` is that spec's TS projection,
// kept by the bridge-script/decoder owner, not a second parser: `wire.inbound(text)` returns one
// exact NativeToRendererV2 value or null (any `v` but 2, an unknown kind, a missing or extra
// field, a non-JsonBytes payload); the builders emit exact RendererToNativeV2 text. Names are
// illustrative; shapes, bounds and sequences are #540's.
const post = chrome.webview.postMessage.bind(chrome.webview);   // captured before page code
const listen = chrome.webview.addEventListener.bind(chrome.webview);
const later = queueMicrotask.bind(globalThis);                   // r12: async rethrow; captured too
// r16: everything below reads only what one capture block took before page code (Intrinsics, below).
if (window !== window.top) return;                               // frames get nothing
let epoch: string | null = null;      // `document` of the first `bound`: 32 lowercase hex (#540 §4.3)
let ready = false;                    // `bound.ready`, then each `route-state`; never credit (#540 §4.5)
let message = 0;                      // #540 per-document u32, nonzero: this bridge's last `send`
let seen = 0;                         // r15: highest `message` in any result, raw posts' included
let outstanding = false;              // same-document check only; the role quota is the Host's (#540 §4.8)
listen("message", (e) => {
  if (typeof e.data !== "string") return;
  const env = wire.inbound(e.data);                              // no v1 branch, no fallback
  if (env === null) return;
  if (env.kind === "bound") {
    if (epoch === null) { epoch = env.document; ready = env.ready; }
    return;
  }
  if (epoch === null || env.document !== epoch) return;          // AC08: drop stale / pre-epoch
  switch (env.kind) {
    case "route-state":                                          // r12: a retired role may post no
      ready = env.state === "ready";                             // r13: first; a later throw strands nothing
      // result (#540 §4.4); settle locally. r15: also a `ready` that finds work still pending:
      // the Host posts one `ready` per role (§4.4 rule 1), so the role changed and `retired` was lost.
      if (outstanding) { outstanding = false; diagnose(outcomeUnknown()); } // no replay, no refund
      rejectFloorInvoke(routeRetired());                         // KEL-142's one pending floor invoke
      return;                                                    // successor `ready` (#540 §4.9)
    case "send-result":                                          // late or already settled: no match
      if (env.message > seen) seen = env.message;                // r15: the floor does the same for `request`
      // `message` alone is enough: the Host posts nothing for a used number (§4.4 step 3a, r17).
      if (env.message === message && outstanding) {
        outstanding = false; diagnoseSend(env.disposition);      // r13: each disposition, below
      } else if (env.message > message && outstanding) {         // r17: the watermark passed ours, which
        outstanding = false; diagnose(outcomeUnknown());         // may be used and then gets no answer
      }
      return;
    case "invoke-result": settleFloorInvoke(env); return;        // KEL-142 §4.1; late result ignored; r17: a
                                                                 // higher `request` rejects a pending one outcome-unknown
    case "event": {                                              // r13: decode BEFORE any listener
      const value = decodeArgs(env.payload);                     // #1190's one decoder; returns, never throws
      if (!value.ok) {                                           // codec failure: no listener ran
        post(wire.consumed(epoch, env.delivery, refused(value.code, value.message)));
        return;                                                  // no page exception, no rethrow
      }
      if (!hasListener(env.channel)) {                           // #1154 emitter; no future-listener queue
        post(wire.consumed(epoch, env.delivery, NO_LISTENER));
        return;
      }
      let thrown: unknown = NONE;
      try { emit(env.channel, value.args); }                     // #1154 C09 emitter, synchronous
      catch (err) { thrown = err; }                              // a listener threw: dispatch happened
      finally { post(wire.consumed(epoch, env.delivery, CONSUMED)); } // exactly one `consumed`
      if (thrown !== NONE) later(() => { throw thrown; });       // application exception, rethrown
      return;
    }
  }
});
function send(channel: string, payload: Uint8Array): void {     // #1190 codec bytes, ≤ 4096
  if (epoch === null || !ready) throw notReady();                // AC07: #1154 §4.7, no queue
  if (outstanding) throw recordBusy();                           // #1122 §4.10; divergence 11
  if (!wire.channelOk(channel)) throw badChannel();              // r15: #540 `:193`, `:602`; local, no post
  const next = (message > seen ? message : seen) + 1;            // r15: past any number a raw post took
  if (next > 0xffffffff) throw routeClosed();                    // #540: exhaustion, no wrap
  post(wire.send(epoch, next, channel, payload));                // payload as JsonBytes
  message = next; outstanding = true;                            // r12: state only after post returns
}
post(wire.bind());   // after listen(): {"v":2,"kind":"bind"} once; answered by one `bound` (§10 Q1(b))
installKeldFloor(wire, () => (ready ? epoch : null));            // KEL-142 §4.1: v2 numeric `invoke`, same not-ready rule
installElectronFacade(send);                                      // #1154 shapes
// (b'): every Host-served file: top-level document; no path or spelling is compared in the page.
// If §10 B6 chooses the Keld-owned virtual host instead: location.origin === APP_ORIGIN.
if (location.protocol === "file:") runWrappedPreload();         // #1155 §4.2
```

Rules: the text holds no secret. The gate runs the app preload in every top-level document
whose `location.protocol` is `file:` (or, if §10 B6 chooses the Keld-owned virtual host,
whose `location.origin` is that host's one tuple origin). No path, spelling or entry set is
compared in the page, so there is no second evaluator and no spelling mismatch: every
committed top-level `file:` document is Host-served in-root bytes or a W3 refusal (`403`, `404`, `413`, `503`) by construction (rule A″
cancels every `file:` target the parser refuses, and W3 serves only in-root regular files;
anything else commits as an error page or as an empty `file:` document — UNKNOWN, W3 Q7,
AC25 (f)/(h); in the latter case the gate runs the preload in a document §4.5 does not make
eligible: no epoch, no authority, no `onLoss`), so every document §4.5 makes eligible under
B3's proposal gets the preload. Allowlisted remote documents and error
pages (`chrome-error:`, `about:srcdoc`) never get the preload or argv. The gate decides only
whether the app preload runs and has no authority either way (A4 is the rule): a document
without an epoch has every bridge call refused. A page can forge a `chrome.webview`
`message` event and corrupt `epoch`; that only breaks its own calls. The `bind` message is
sent once per document, after the bridge's `message` listener is installed and before any
epoch exists; it carries no field, no channel and no authority, and the Host answers it with this
document's `bound`, at most twice in total (§4.4, §10 B9).

**Intrinsics (r16, CodeRabbit's follow-up on the capture lines).** Those lines capture three
functions, and the rest of the listing runs after page code: `wire.inbound` and the builders use
`JSON`, `decodeArgs` and the emitter use `Map`, `Array` and `Reflect`, and `JSON.stringify` calls any
`toJSON` it finds on an object. A page cannot gain authority this way, because the Host decides, but
it could stall its own bridge, and a lost `consumed` holds a record until #540's 5,000 ms bound
retires the route. So one capture block at the top of the bridge text runs before page code and
before the wrapped preload, in the shape of `packages/@keld/kipc/src/transport.ts:36-60` (a pattern,
not an import: that file is the Bun transport), and after it no helper reads a global or a prototype:

| Helper | What a page could replace | Owner and rule |
| --- | --- | --- |
| `post`, `listen`, `later` | `Function.prototype.bind`, used once at script start | The bridge, in the lines above |
| The `message` event's `data` | A prototype accessor, if `data` is one on this event (INFERRED from `MessageEvent`) | The bridge reads it through the accessor the block captured |
| `wire.inbound` | `JSON.parse`; `Object.prototype` under the parsed value | The bridge and decoder owner: the captured parse, and fields read only as own data properties |
| Builders, `wire.channelOk` | `JSON.stringify`, `toJSON`, `Array.prototype.join` | Self-contained: they concatenate fixed text, the validated `document`, numbers and a loop-built byte list, and pass only a primitive string to the captured `stringify`, which looks up `toJSON` on objects and BigInts only (ECMA-262 `SerializeJSONProperty`) |
| `decodeArgs` | `Uint8Array`, `Map`, `Array.prototype` | #1190's one decoder takes the block's values by closure; on route D it runs in the page's realm (T4) |
| `hasListener`, `emit` | `Map`, `Array.prototype`, `Reflect.apply` | #1154's emitter, by the same closure; on macOS it runs in GH-484's app world, which is why neither draft states this (INFERRED) |
| `installKeldFloor`, the floor's settlers, `diagnose`, `diagnoseSend`, the typed errors | `Promise`, `Error` | The bridge, from the block |

There is one block and no second copy of a decoder or emitter. If #1190 or #1154 cannot take the
block's values, T4 stops at AC02's `consumed` half; a stalled bridge is not an accepted divergence.

**One wire grammar (r9, 0monish 4425538690).** Every message in both directions is one of
#540's closed CompatV2 forms (PR #1122 at `d9211a96`, §4.5): renderer `bind`, `invoke`,
`send`, `consumed`; native `bound`, `invoke-result`, `send-result`, `event`, `route-state`.
W1 adds no kind: the r8 `hello` is #540's `bind` and the r8 `epoch` post is #540's `bound`
(its `document` is the nonce, exactly 32 lowercase hex characters, #1122 §4.3; its `limits`
and `ready` fields are #540's). The bridge dispatches by kind: `send-result` completes its
`send` (one outstanding record, `bound.limits.send_records: 1`); `invoke-result` settles the
floor `invoke`; each `event` is delivered once and answered by exactly one `consumed`, also
when a listener throws or its value fails to decode (bridge terminals, below);
`bound.ready` and then each `route-state` set readiness, and while not ready (`ready: false`
or `retired`) every call refuses not-ready with no post. The bridge's typed local errors
(`notReady`, `recordBusy`, `badChannel`, `routeClosed`) never post anything. #1154's void
`ipcRenderer.send` catches them, returns `undefined` and emits one typed local diagnostic
(#1154 §4.7's policy; renderer-local on route D, divergence 11), so a page never sees a throw from `send` (#1122 §4.10 allows a throw; W1 takes
#1154's void policy). The floor `window.keld.invoke` rejects with them instead (AC07). The bridge has no v1 branch, and the
Host decodes only with `decode_wv_link` in CompatV2 mode (§4.4). #1122 §4.5/§4.8 do not say
when `bound` is sent; the #540 wire owner's decision (§10 Q1(b), RESOLVED) sets the Windows
order to the landed macOS v1 request→response order
(`crates/keld-wv/src/wkwebview/macos_bridge.rs:749-762` at `457a9c3b`: `Bind` →
`state.bind()` → `__keldBridgeNativeBind(nonce)`) with the unchanged v2 `bound` shape,
because `ContentLoading` "triggers before any content is loaded, including scripts added
with `AddScriptToExecuteOnDocumentCreated`" (Microsoft Learn
[`ICoreWebView2::add_ContentLoading`](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2#add_contentloading)),
so a Host post at that event can precede the bridge's listener:
(1) at an eligible top-level `ContentLoading` the Host qualifies the document and mints its
epoch **without posting** — no grant, role readiness or ledger reset is inferred from
`ContentLoading` alone; (2) the bridge installs its `message` listener first, then posts
`bind` once; (3) the Host checks the current qualified document, the exact top-level
`Source`, the WebView/controller lifetime, CompatV2 mode and liveness, and answers with
`bound { document, limits, ready }` for that exact document (once; a later verified `bind` gets at most one
more, §10 B9) (`ready` is informational, not
authority; `route-state` later reflects the admitted Bun role); (4) a duplicate, stale or
foreign `bind` mints nothing, replenishes nothing, changes no role and never receives
another document's `bound`; if the document is replaced between the `bind` and the final
post, the old `bound` is dropped (§4.4 rule 1) and that startup route fails; (5) an early
`bind`, before qualification, gets zero buffered work, zero nonce and zero authority and
fails closed through the existing bounded typed startup error/timeout (§4.4; #1192 §4.4's
zero-queue policy). W1 adds no wire kind and no fallback. A timeout with no `bound` is a
typed startup failure, never success and never a retry. "`bound` may arrive before `bind`"
is not a success oracle. E5 measured the earlier push at `ContentLoading` (AC06): it shows
that posting at that point is feasible, not this order, whose evidence is AC29.

**Bridge terminals (r12, 0monish 4428451737 and 4428451744).** Every bridge state bit has a
terminal path besides its happy-path message. (1) `outstanding` clears on its `send-result`,
whatever the disposition (a `send` the Host refuses after §4.4 steps 1–3 is answered by a
`send-result` whose `refused` disposition carries the typed code; #540 sizes that envelope for
`KELD-GUARD003`, #1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:203`), **or** on `route-state: retired`, **or** on a
`route-state: ready` that finds it still set, **or** (r17) on a `send-result` for a higher number. The
Host posts nothing for a used number (§4.4 step 3a, matrix s3, §10 Q17), so a raw duplicate cannot be
mistaken for a terminal; and a bridge post of a number a raw post already used gets no answer at all, so
the bridge settles it as outcome-unknown once a result for a higher number shows that the watermark
passed it (§4.4 **What bounds `outstanding`**). The floor's twin does the same for a pending `invoke`,
rejecting it with the typed local outcome-unknown error. #540 lets a
retired role end without an on-wire terminal: "close, EOF or the existing timeout may reject a
pending call without an on-wire terminal reply" (`:322`), and a missing terminal receipt closes
route admission and invokes retirement (`:496`). Its notification can be lost too: retirement "cannot
depend on enqueueing a fifth control" (`:557`), and CONTROL may "coalesce idempotent state" (`:492`).
The Host posts at most one `ready` per role to a document, and none for the role its `bound.ready`
announced (§4.4 rule 1), so a `ready` that finds a send pending means the role changed with `retired`
unseen (INFERRED from that rule and #540's one per-document FIFO, `:551-552`; AC38 (l)). The send is
the old role's, unless it crossed that `ready` and the Host admitted it on the successor. The bridge
cannot tell, and outcome-unknown claims neither: in that crossing the ledger keeps the one record, a
later `send` is refused busy until it ends, and its terminal matches nothing (AC38 (m)). Settling here
ends the bridge's own bit and nothing at the ledger (neither notification "alone settles a request",
`:371`). On either the bridge settles its pending
`send` locally as outcome-unknown — one renderer-local diagnostic (divergence 11's channel), no
replay, no credit refund — clears `outstanding`, and rejects a pending floor `invoke` with the
typed local `routeRetired` error, because KEL-142's one-pending floor would otherwise block every
later `invoke`; a late `send-result` or `invoke-result` for the settled sequence matches nothing
and is ignored. `diagnoseSend` emits nothing for `consumed` or `no-listener`, and one
renderer-local diagnostic carrying the disposition for `refused`, `stale` or `route-retired`
(#540: "host denial after a completed void call becomes a bounded internal diagnostic/result,
never a retroactive throw", `:630-632`). Calls stay refused not-ready until a successor `route-state: ready`, and #540
makes successor readiness "one atomic transition requiring old queued=0, old active=0, old
framework continuations=0, and old producers permanently unable to enqueue" (`:559-560`).
Neither `route-state` nor `bound.limits` is spendable credit ("`bound.limits` advertises fixed
ceilings, not fresh spendable credit"; `bound.ready` and route-state: "Neither alone settles a
request or proves old work never ran", `:371`): the successor's `send` is admitted only if the
Host/role ledger holds a free record, and the old role's charges stay held until it quiesces
(`:535-536`, `:566`). (2) Each authentic `event` gets exactly one `consumed`, and its disposition
says what happened (r13, 0monish 4429155182). #540 keeps three apart: `Consumed` "means the
consumer completed synchronous dispatch" (`:317`), `NoListener` "means the endpoint found no
listener during this dispatch and discarded the message" (`:318`), and `Refused` "from the
consumer means the endpoint could not decode/admit the supported value envelope" (`:319`). So
the bridge decodes and validates the payload with #1190's one decoder **before** it looks up or
invokes a listener. A codec failure, for example the hostile golden `ff` (#1190 `115af9ac` `docs/specs/gh544-endpoint-value-codec.md:272-276`),
posts one `consumed` with `{status:"refused", code, message}`, runs no listener and raises no
page exception; `code` and `message` are #1190's ("Consumer Refused may carry only the endpoint
owner's registered codec codes", `:616-617`); a raw post skips this code, so the Host enforces that
limit (§4.4 rule 5). A valid value with no listener posts `no-listener` and
is discarded, with no future-listener queue (`:610`); decoding first keeps one rule, so a
malformed value with no listener is `refused`, never `no-listener`. A valid value with a listener
enters #1154's emitter in `try`/`finally`: `consumed`, including when a listener threw ("Resource
release happens in finally even when an application listener throws; that exception retains
application exception semantics", `:317`), and the bridge then rethrows that exception
asynchronously through `queueMicrotask`, captured before page code. `{status:"consumed"}` and
the rethrow are reserved for a dispatch that entered a listener (AC34). #1154 states the requirement ("Exception handling must release framework-owned
reservations even if an app listener throws, without claiming to catch or swallow the
application's exception as an API semantic", #1154 `84fe903e`
`docs/specs/gh467-contextbridge-ipcrenderer.md:527-529`) but names no wrapper, so the bridge is
the one owner of that disposition on route D. Electron `v44.2.0` dispatches with
`sender.emit(channel, { sender, ports }, ...args)` (`lib/renderer/ipc-native-setup.ts:12`), a
Node `EventEmitter.emit`, so a throwing listener ends that emit and later listeners for it do not
run (Node `events` semantics; INFERRED here), and the native caller discards the call's result
(`shell/renderer/electron_ipc_native.cc:62`, `std::ignore = callback->Call(...)`), so the
exception surfaces as an uncaught renderer exception (INFERRED; AC27 records the page-visible
report). The bridge keeps which listeners run; its report comes a microtask after the dispatch
(INFERRED to be invisible to listeners). (3) `send` builds and posts its envelope before it
changes `message` or `outstanding`, so a throw leaves no stuck bit. A channel outside #540's domain
(`:193`) is a local error before any post (`:602`), because the Host refuses that envelope at its
decoder with no post, and the bit would never clear (AC38 (o)). Each result raises `seen` and the
floor's twin for `request`, so after a raw post's result the bridge numbers past it (§4.4 step 3a,
AC38 (e)). (4) `epoch`, `ready`, `seen` and
`outstanding` are page-world state: the page can read or forge them (divergence 7), so they gate
only the bridge's own posts and are never authority or credit; the Host revalidates document,
epoch, `Source`, role and grant on every message and enforces readiness, the sequence, the quota,
the floor's channel and the consumer code itself, because a raw post skips the bridge (§4.4,
AC33 (g), AC35, AC36). A raw `send` also skips #1190's encoder, so its refusals hold at Bun's
receiving decoder and argument adapter (#1190 `115af9ac`
`docs/specs/gh544-endpoint-value-codec.md:192-195`; AC37 (g)).

Gate options. rpipaliya's review of `043170ca` showed that the r4/r5 gate (an ASCII-folded
`location` key against `ENTRY_KEYS`) and the parser's identity class disagree on
`index%2Ehtml` and on non-ASCII case variants, so a qualified document could run without its
preload. Scores 0–10; a disqualifier overrides the mean.

| Option | Gate ↔ Host agreement | One owner (no second evaluator) | Electron fidelity | First-inline floor (AC01) | No new exposure | Verifiable | Mean | Disqualifier |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| (a) A JavaScript normaliser in the gate (decode once + case fold), kept equal to the parser by shared golden vectors | 4 (ASCII and `%XX` can match; non-ASCII cannot: JavaScript has no ordinal ignore-case — `"ß".toUpperCase()` is `"SS"` — while `CompareStringOrdinal` uses the OS upper-case table) | 3 (a second implementation of the parser's identity class) | 8 | 10 | 9 | 5 (finite vectors; OS-table drift) | 6.5 | — |
| (b) Run the app preload in every top-level document of the window | 10 (no gate) | 10 | 10 | 10 | 2 (preload text and argv, divergence 3, reach allowlisted remote documents and error pages) | 8 | 8.3 | a new exposure to remote content (§4.2 rule 1) |
| **(b′) Run it in every Host-served `file:` top-level document that is not an error page** | 10 (no string comparison; same document set as §4.5 under B3's proposal) | 10 | 9 (every app document, entry or not; remote documents and error pages differ, divergence 10) | 10 | 9 (only Host-served in-root app documents) | 9 (AC25 cells) | **9.5** | — |
| (e) Eligibility requires the entry's one canonical spelling; the gate compares the same string | 10 (same bytes; one device fact) | 9 (one serializer, the parser's inverse) | 4 | 10 | 10 | 8 | 8.5 | page-triggerable denial of service (W3 r3 pre-PR P1-C; W3 §4.6 rule 5 at `1db53482`), once W3 Q27 lets page-initiated `file:` navigations through: a page link to `INDEX.HTML` passes W3's allowlist (one component equality ignores case), fails canonical-spelling eligibility, lands FailedClosed and triggers `onLoss`; three clicks close the window, which Electron never does |

Chosen: (b′), confidence 0.8. Its residual is how a Host refusal (`403`, `404`, `413`, `503`) commits (AC25
(f), (h), (i), W3 Q7); if it commits as a `file:` document, it gets the preload text but no epoch,
so no call is admitted and no `onLoss` fires.

### 4.4 Host admission and forwarding

Carrier (§10 Q1(a), RESOLVED): renderer→Host `chrome.webview.postMessage(<exact v2 JSON text
string>)`, Host→renderer `PostWebMessageAsString(<exact v2 JSON text string>)`, arriving in JS
as `MessageEvent.data: string`. `IsWebMessageEnabled` must be true. The only source is the
top-level `ICoreWebView2::WebMessageReceived` event, never an `ICoreWebView2Frame2` event
(AC03). The Host accepts only `TryGetWebMessageAsString`: a non-string message is refused,
and `get_WebMessageAsJson` is never read (for a JS string it returns the extra JSON-quoted
representation, not the wire text, and would become a second parser). A strict, bounded
UTF-16→UTF-8 conversion and the full encoded-envelope checks precede JSON decoding and every
effect.
Envelope: exactly #540's CompatV2 forms (§4.3), `document` = epoch nonce (exactly 32
lowercase hex characters, #1122 §4.3), payload =
`JsonBytes` (≤ 4096 bytes, `MAX_RENDERER_PAYLOAD_LEN`; envelope ≤ `MAX_WV_LINK_ENVELOPE_LEN`
checked before parsing, `wv_link.rs:14,21,132`), never base64url. The one decoder is
`keld-wv`'s `decode_wv_link` in the endpoint's trusted CompatV2 mode (#540 §4.5 "Version
selection"): a `v:1` envelope, an unknown kind such as `hello` or `epoch`, a missing or extra
field or a non-array payload is refused before any effect, as is any field outside #540's value
domains (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:186-199`). `bind` and `consumed` are
CONTROL, so that decoder also caps them at 4,096 encoded bytes (`:199`, `:369`), and `consumed`
takes only `JsonConsumerDisposition` (`:332-335`), so a raw `stale` or `route-retired` receipt is
refused there (`:320`; AC37). Windows has no LegacyV1 mode and
no second decoder. Today `decode_wv_link` is v1-only (`wv_link.rs:131-197`); its CompatV2
mode is #540 work (#1122 §7.1 W1, owner #465), so T2 blocks on it (§10 Q1). Split of responsibilities per §5: **`keld-wv` authenticates identity
(steps 1–3), holds the sequence, floor channel and consumer-disposition checks (steps 3a and 3', rule 5), captures the Host ticket and hands it with the bounded message to `keld-core`'s
forwarder, the only caller of `dispatch_privileged` (#1191 T4).**

```rust
// keld-wv/webview2 (STA callback): identity and #540's wire domains; no Guard policy, no Bun write.
fn on_web_message(view: &ViewState, args: &ICoreWebView2WebMessageReceivedEventArgs) {
    // 1. top-level event: registered on ICoreWebView2 only.
    // Only TryGetWebMessageAsString: a non-string message fails here and is refused; never
    // get_WebMessageAsJson (a JS string's JSON-quoted form, a second parser). Names illustrative.
    let Ok(text) = args.TryGetWebMessageAsString() else { return refuse(Refusal::NotString) };
    // Strict, bounded UTF-16 → UTF-8 (unpaired surrogate or over-length → refused) before decoding.
    let Some(text) = strict_utf8(&text, MAX_WV_LINK_ENVELOPE_LEN) else { return refuse(Refusal::Encoding) };
    // The ONE decoder, CompatV2 mode (#540 §4.5); the mode argument's shape is #540's.
    let env = match wv_link::decode_wv_link(text.as_bytes(), Mode::CompatV2) {
        Ok(env) => env,
        Err(reason) => return refuse(Refusal::Wire(reason)),   // v:1, `hello`, base64url, …
    };
    // The RAW string WebView2 stamped; never re-serialised. A failed read is a typed refusal (r12).
    let Ok(source) = args.Source() else { return refuse(Refusal::Source) };
    let src: &str = &source;
    if let WvLinkEnvelope::Bind = env {
        // 2'. `bind` (§10 Q1(b)): answered at most once, with the CURRENT qualified document's
        //     `bound`. Before qualification: zero buffered work, zero nonce, zero authority
        //     (#1192 §4.4); nothing is held for the later ContentLoading. A duplicate, stale or
        //     foreign `bind` mints and replenishes nothing and posts only within §10 B9's budget.
        // Provenance limit (r12, §10 B9): `bind` carries no `document`, and the event args expose
        // only `Source` and the message (webview2-com-sys 0.38.2 `bindings.rs:37299-37313`; Args2
        // adds only `AdditionalObjects`, `:37420-37426`). A late `bind` from an old document under
        // the same root, or at the same URL, passes these checks as the current document's would.
        let Some(doc) = view.qualified_document() else { return refuse(Refusal::EarlyBind) };
        if !source_ok(src, &doc.entry) { return refuse(Refusal::Source); }
        match doc.take_bind() {   // r17, §10 B9: at most two posts in total before the first send/invoke
            BindBudget::Post => {}
            BindBudget::Exhausted => return view.fail_startup(doc),             // typed, once (code: §10 B9)
            BindBudget::Closed => return refuse(Refusal::DuplicateBind),     // after the first send/invoke
        }
        return view.post_bound(doc);   // `ready` as rule 1 computes it now; a failed or dropped post is not answered
    }
    // `invoke`, `send`, `consumed`: each carries `document`; steps 2–3 apply to all three.
    // 2. epoch byte-equal to the CURRENT committed eligible document's nonce (identity was
    //    decided once, at that document's ContentLoading — A4).
    let Some(doc) = view.qualified_document() else { return refuse(Refusal::NoDocument) };
    if !doc.epoch.matches(env.document()) { return refuse(Refusal::Epoch); }
    // 3. Source per call (one function, also used by step 2'):
    if !source_ok(src, &doc.entry) { return refuse(Refusal::Source); }
    // `consumed` names a recorded charge: no ticket, no reservation, no live role (rule 4). Its
    // disposition is checked before the ledger sees it: a raw post skips the bridge (rule 5).
    if let WvLinkEnvelope::Consumed(receipt) = env {
        let Some(receipt) = receipt.checked_disposition() else { return refuse(Refusal::ConsumerCode) };
        return view.ledger.report(&doc, receipt);
    }
    // 3a. `invoke`, `send`: the number, before anything can answer it (r15; r17 merges r16's Live and Spent).
    match view.sequence(&doc, &env) {
        Sequence::Used => return refuse(Refusal::UsedSequence), // at or below the watermark: no post (matrix s3)
        Sequence::Fresh => {}                                   // the watermark moved: a refused number stays used
    }
    // 3'. `invoke` only: the view's one declared numeric channel, before any ticket, reservation
    //     or queue (macOS `admit_invoke`). A raw post skips the floor's JavaScript.
    if let WvLinkEnvelope::Invoke(invoke) = &env {
        if invoke.channel.get() != view.admitted_channel {
            return view.post_terminal(&doc, &env, Refused::UndeclaredChannel);
        }
    }
    // 4. `invoke`, `send`: capture the ONE Host ticket and #540's reservation on this STA turn,
    //    before any queue (#1191 §4.4: "at admission, not at dequeue"). No admitted role or a busy
    //    quota is answered here (terminal table, below).
    let ticket = match view.admission.capture(&doc, &env) {
        Ok(ticket) => ticket,
        Err(refused) => return view.post_terminal(&doc, &env, refused),
    };
    // A closed queue releases the reservation and answers; nothing leaks.
    if let Err(closed) = view.forwarder.submit(Admitted { ticket, env }) {
        return view.post_terminal(&doc, &closed.env, view.admission.release(closed.ticket));
    }
}
// Host-minted, immutable, never page-supplied. W3 §4.7's eval ticket, one type: only `work` differs.
struct AdmissionTicket {
    view: WebviewId, lifetime: ViewLifetime,       // the native WebView instance, not a number alone
    generation: NonZeroU32,                        // the one checked G (#1192 N16)
    role: RoleIdentity, role_generation: RoleGeneration, link: LinkIncarnation, // authenticated, as captured
    work: TicketWork,  // Renderer { window, sequence } here; Eval { correlation, caller, attestation } in W3
}
// keld-core app_session (#1191 T4 forwarder): runs at dequeue, when steps 1–3 may be stale.
// A `Consumed` never comes here: it went to #540's ledger owner above.
fn forward(item: Admitted) {
    let outcome = primary_router.try_admit_renderer(item.ticket, item.env);
    settle(outcome);                                   // one terminal (table below), posted under rule 1
}
impl PrimaryRouterHandle {
    // The ONE evaluator call for a v2 `Send`. Name recorded by the first task to land it (§6). The
    // fence is never held across Guard, a callback, socket I/O or an awaited queue slot (§10 Q14).
    fn try_admit_renderer(&self, t: AdmissionTicket, env: RendererWork) -> Outcome {
        // Exact original lifetime, G, role, RoleGeneration and link against the LIVE owners, before
        // Guard and before any enqueue. A mismatch never retargets to a successor. r17: the guard is
        // bound and dropped in its own block, so neither `not_admitted` nor Guard runs under it (an
        // `if let` scrutinee's temporary would live through the whole `if`). Staleness is monotone.
        let first = { let live = self.fence.enter(); live.compare(&t) };   // fence released here
        if let Err(stale) = first { return self.not_admitted(t, stale); }
        let TicketWork::Renderer { window, .. } = t.work else { return self.not_admitted(t, Foreign) };
        match env {
            RendererWork::Send(send) => {
                let principal = Principal::Webview { id: t.view.0, generation: t.generation.get() };
                let verdict = dispatch_privileged(manifest, principal, RendererChannelQuery {
                    channel: &send.channel,                // "el:" prefixed exactly once (#1191)
                    current_window: grants_for(window),    // empty unless rule 3 passed (AC14, AC19, AC32)
                    on_allow: |_permit| self.admit(&t, send), // enters and leaves the fence inside the closure
                });
                match verdict {
                    Ok(outcome) => outcome,
                    Err(denied) => self.refuse_denied(&t, denied), // compares under the fence: stale wins
                }
            }
            RendererWork::Invoke(invoke) => self.admit(&t, invoke), // step 3' proved the channel; no `el:`
        }
    }
    // W3 §4.7's one transaction, renderer use: the steps of `try_admit_eval_settle`. On `Full` a
    // renderer message refuses (table below), where an eval value waits.
    fn admit(&self, t: &AdmissionTicket, work: impl OwnedFrame) -> Outcome {
        let live = self.fence.enter();
        if let Err(stale) = live.compare(t) { return live.not_admitted(t, stale); } // the deciding one
        live.try_send_original(t, work)    // try_send + commit, one step; t's link, its final FIFO; never `current`
    }
}
// The per-call Source rule. Never a full-URL equality (Source follows pushState/replaceState/
// hash, source probe v2) and never a comparison of opaque origins: a file: URL's origin is
// opaque and unique (url 2.5.8), and every opaque origin serialises to "null".
fn source_ok(src: &str, entry: &QualifiedEntry) -> bool {
    match entry.scheme {
        // https (a Keld-owned virtual host, if B6 chooses one): the committed tuple origin.
        // keld-guard parses `src` once with `url` 2.5.8 and returns the https tuple origin.
        EntryScheme::Https => keld_guard::https_tuple_origin(src) == Some(entry.tuple_origin),
        // file: exactly `scheme == file && file_url_root_relative(source, admitted_root).is_ok()`.
        // keld-guard's ONE file: URL parser (W3 #1185 §4.4) decides membership: empty host,
        // one percent-decode, ordinal case-insensitive in-root components, package grammar
        // per component; query and fragment cut. No origin equality, no second path helper.
        // `url_scheme_is` is the parser's own R1 test (ASCII case-insensitive `file:` prefix of
        // the raw string), not a URL parse; keld-guard exports that one function (§8) and the
        // navigation dispatch (§4.6) uses it too. The parser gets the raw string.
        EntryScheme::File => keld_guard::url_scheme_is(src, "file")
            && keld_guard::file_url_root_relative(src, &entry.admitted_root).is_ok(),
    }
    // Any other scheme (about:, data:, javascript:, blob:, chrome-error:, …) never matches.
}
```

**URL parsing has one owner.** Every URL decision in this spec receives the raw string
WebView2 reported (`Source`, `NavigationStarting` `Uri`) and parses it at most once:

| Option | Fidelity to Chromium's WHATWG parsing | Owners | Dependency gate | Double-parse risk | Mean |
| --- | --- | --- | --- | --- | --- |
| **(a) keld-guard owns every URL decision: W3's hand-written `file:` parser on the raw string; `url` 2.5.8 (WHATWG) for non-`file:` schemes** | 8 | 9 (one crate, already the security leaf) | 6 (direct dependency; version already locked via `tao`/`wry`) | 9 | **8.0** |
| (b) `keld-wv` parses with `url`; keld-guard keeps only the `file:` parser | 8 | 4 (two owners) | 6 | 6 | 6.0 |
| (c) hand-written `https` parser in keld-guard | 3 (IDNA, IPv4 spellings, percent-encoded hosts) | 9 | 10 | 8 | 7.5 |

Chosen: (a). `keld_guard::https_tuple_origin(raw)` parses once and returns the tuple only
for `https`. A `file:` string is never parsed by `url`: `url` rewrites `file://localhost/`
to `file:///` (`url` 2.5.8 `src/parser.rs` L1049), so feeding a re-serialised URL to `file_url_root_relative` would bypass W3's
R2 (no authority). `NavigationStarting` dispatches on the raw string's scheme prefix: `file:`
goes to the parser; anything else is matched as the raw, Chromium-canonical `Uri` by the
arch 03 §2 scope matcher (spell destinations as the host sends them). No component
re-serialises a URL and hands it to another. This opens the dependency gate (§8).

**Final admission fence (r13, 0monish 4429155178).** Steps 1–3 run on the STA; the effect comes
after a queue, so a document commit or a role retirement can win in between. The rule is #1191's:
the native owner "captures an authenticated currently admitted Bun role/link generation **at
admission**, not at dequeue", then "At final nonblocking handoff linearize native revocation
versus forwarding, compare the captured original document **and** authenticated Bun role against
current authority, then call `dispatch_privileged` exactly once", and "On revocation or role
replacement first, never retarget old work to successor" (#1191 `4f246a75` `docs/specs/gh552-exact-channel-grants-guard.md:144,148-149`). #1192 names
the stamp ("Before **every** enqueue/forward, revalidate that stamp at the final nonblocking
#552/`dispatch_privileged` boundary", #1192 `cd30f997` `docs/specs/gh542-native-document-dual-world-binding.md:141`), and #540 the queue rule ("Revalidate
role and document under the same queue owner on **every** enqueue, including delayed core
results", #1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:553-554`). W1 mints no second stamp, ticket type or fence. It reuses the
ones the #1192/#540 owner set out for W3's eval result (B21 decision, [#1311 comment 6532409232](https://github.com/gyldlab/keld/pull/1311#issuecomment-6532409232); W3 §4.7 step 4
at #1311 `17bc89fb`). That decision names the eval use only; the r16 review accepts the renderer use as the implementation
target, subject to owner recording and race proof (§10 Q14, r17).

- **Ticket.** One Host-minted immutable `AdmissionTicket`: the exact `WebviewId` and its native
  lifetime (not a generation number alone), the one checked `G`, and the original role identity,
  `RoleGeneration` and authenticated app-link incarnation (not numeric generation equality
  alone). At the pin that link is `ActivePrimaryGeneration { attempt, identity, writer, .. }`
  (`app_session.rs:5946`). `work` carries what differs by use: here the Host-bound window key
  (#1191 AC3) and the #540 sequence, in W3 `TicketWork::Eval { correlation, caller, attestation }`.
  The ticket is immutable, so the one-time disposition lives in the ledger, not in it. Page-supplied stamps are never accepted, and the same URL is
  never document identity. A renderer message needs what W3's eval result is excused from: its
  document is the current qualified one at capture, and `G` must still be live at the fence.
- **Capture.** On the STA turn that passed steps 1–3 and before any queue, under the fence's short
  guard, `capture` reads the live owners and reserves #540's record (the Compat DATA record of
  #1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:486`, or the `invoke` budget that shares it). This is where raw posts meet what the
  bridge's page-world bits only suggest: a role that is not admitted and ready and a busy quota are
  refused here, because a raw post skips `ready` and `outstanding`. Step 3a has already dealt with the
  bridge's third bit, `message`.
- **Floor channel (r14, 0monish 4429800832).** KEL-142's "routes exactly the declared Echo
  channel" is a Host rule here, not a JavaScript one: a raw page can post a byte-valid v2 `invoke`
  on any nonzero `u16`, the reserved lifecycle channel `3` included. So step 3' compares
  `invoke.channel` with the view's one `admitted_channel` before `capture`, in macOS's order
  (document, channel, pending: `channel != self.admitted_channel` in `admit_invoke`,
  `crates/keld-wv/src/wkwebview/macos_bridge.rs:393-409` at `457a9c3b`, which has no sequence check;
  step 3a comes first here because this refusal is an answer that carries a number) and as #540 requires
  ("still checked against the table-derived admitted numeric id", `:194`). keld-core passes the
  id at view creation from its channel table, as it does for macOS
  (`keld_ipc::channel_table::ECHO.wire_id()`, `app_session.rs:2541-2545`), so W1 writes no literal
  `1`. The id travels as a plain `u16`, and the scan that keeps such a hop free of literals names
  only macOS's calls (`BRIDGE_ID_CALLS`, `crates/keld-cli/tests/channel_table_scan.rs:508-512`), so
  T2 adds the Windows hop to it. macOS tests the id a second time in keld-core at dequeue
  (`app_session.rs:4333`, `#[cfg(target_os = "macos")]`). The Windows forwarder ports no such
  copy: step 3' is the one check, and a second would hide AC35's mutant. A mismatch is
  `Refused::UndeclaredChannel`: macOS's `KELD-WV-011` and fixed detail
  (`macos_bridge.rs:406-408`, `:815`; KEL-142 §7 lists "undeclared renderer channel" under that
  code), with no ticket, reservation or queue entry. This is separate from `el:` grants: a numeric
  id never reaches Guard (AC35).
- **Host-stamped fields (r14 sweep).** `RendererMessage` carries `url` and `origin` (`:237-238`),
  which #540 forbids in renderer JSON (`:373`) and calls Host-stamped "snapshots for that admitted
  navigation" (`:584-585`). They are the values recorded when §4.5 qualified the document, never
  the per-call `Source`: `pushState` lets the page choose that string (A5), so it is parsed and
  dropped, and `senderFrame.url` stays the committed URL (#540's snapshot, not a route-D
  divergence). A committed URL or origin outside #540's domain (`:196`: ≤ 4,096 and ≤ 1,024 UTF-8
  bytes, no truncation) has no faithful stamp, so capture refuses that document's `send` (table
  below, AC37 (i)); `invoke` stamps neither.
- **Transaction.** `PrimaryRouterHandle` (`app_session.rs:5851`) owns one short synchronized
  transaction, the one W3 §4.7 runs for an eval result: compare the ticket with the live owners,
  confirm the reservation, `try_send` the owned frame into the **original** link's final bounded
  per-link writer FIFO and commit the one terminal disposition. W3 r17 orders them so, for the
  owner to confirm (#1311 `17bc89fb` §4.7 step 4, B21). They are one step: a refused `try_send`
  commits the refusal instead, and nothing outside the fence sees the difference. A prior Core or UI queue accepting the message does not count as admission.
- **Guard.** A `send` also crosses Guard, and two rules set where (§10 Q14). #1191 orders it:
  compare, then `dispatch_privileged` once, with the write only from its Allow closure. Decision 1
  keeps the fence off Guard and callbacks. So Core compares once under the fence and leaves it, a
  stale ticket stopping there with no Guard evaluation; calls `dispatch_privileged` with the fence
  released; and enters the transaction inside `on_allow`, leaving it there. A denial selects its
  terminal after one more comparison under the fence, so a revocation that won during the evaluator
  reports its own terminal, never `KELD-GUARD003` (#1191 `4f246a75`
  `docs/specs/gh552-exact-channel-grants-guard.md:147`: stale identity returns "**before** selecting
  an absent-grant error"). The deciding comparison is always the one under the fence with the write
  or the refusal; the first one only spares Guard, so this is not the "two unsynchronized prechecks"
  B21 rules out. A revocation in the gap costs one pure evaluation and no effect. The floor `invoke`
  has no Guard and runs the transaction alone. **r17,** [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 3: "ACCEPT the
  two-short-check design as the implementation target, subject to owner recording and race proof", in this order:
  capture before the queue; at dequeue compare under a short fence and release it; the pure Guard outside the lock;
  inside Guard's Allow callback re-enter the fence, compare again and make the original-link nonblocking handoff as
  one ordered transaction; on a denial recompare under the fence, so stale identity precedes `KELD-GUARD003`; never
  hold the fence across Guard, a callback, socket I/O or a Bun wait; no successor retargeting; one ticket type whose
  `work` distinguishes `Renderer` and `Eval`, and no parallel fence owner. The race proof is AC33 (i).
  *Immutability atom:* the comparison inside `on_allow` checks identity, not the grants Guard read, and that is sound
  only because #541 makes the window grant selector "an immutable borrow/handle resolved from the existing host
  snapshot and WebView binding" (#541 `d7d6c62f` `docs/specs/gh541-channel-grants-navigation.md:130`). A future grant
  reload must add a snapshot version to the ticket and to that comparison.
- **Revocation.** Every effective `G` change on the STA (§4.5) and the runtime owner's effective
  role retirement update the same fence synchronously, before they report retirement; neither
  relies on a later `DocumentRetired` or `route-state`. Admission and each revocation therefore
  have one real total order. After admission the frame may finish on the original link and the
  write can still fail: "no write when revocation wins" means no fresh admission after
  revocation, not a rollback, and an already admitted message stays a G₁ effect of the original
  role (AC33 (e)).
- **Status.** None of this exists at `457a9c3b`: `window_router::write_payload`
  (`app_session/window_router.rs:77`) writes the socket and is not a nonblocking gate. `keld-wv`
  cannot name `PrimaryRouterHandle` (keld-core depends on keld-wv, `crates/keld-core/Cargo.toml:26`),
  so keld-core lends each view an opaque fence handle at creation (`view.admission`, §4.10); W3's
  STA update needs the same handle. The fence lands once, with the first of W1 T2 and W3 T3 to
  merge, and the other extends it (§6); that task records one lock order with
  `PrimaryRouterHandle.current`, the existing shutdown transition and the native view lifetime
  (B21 decision 1). If this cross-thread gate cannot be built, B21 stays
  blocking and W1 T2 and T3 do not merge; two unsynchronized prechecks are not a substitute.

Every terminal below is #540's. `G` here means the ticket's generation against the live one. This
table owns each terminal's code and disposition; step 3a's used outcome is row s3 of the
response matrix that follows it (r17 merged row s4 into it).

| Point | Case | `send` | floor `invoke` | Host accounting |
| --- | --- | --- | --- | --- |
| Step 3' | `invoke.channel` is not the view's `admitted_channel` | not applicable | `invoke-result` error, `KELD-WV-011` (`:603`), detail `renderer channel is not declared by this build` | Nothing reserved or queued |
| Capture | The committed URL or origin is outside #540's domain (`:196`) | `send-result`, `refused`, `KELD-WV-011` (`:603`) | not applicable | Nothing reserved or queued |
| Capture | No admitted, ready role | `send-result`, `refused`, `KELD-WV-012` (zero attempted write, `:604`) | `invoke-result` error, same code | Nothing reserved or queued |
| Capture | Quota busy | `send-result`, `refused`, `KELD-WV-011` (`:603`) | `invoke-result` error, same code | Nothing reserved or queued |
| Submit | Core's queue is closed | `send-result`, `refused`, `KELD-WV-012` (zero attempted write) | `invoke-result` error, same code | Reservation released once |
| Fence | Document replaced or view retired: lifetime or `G` differs | `stale` on the ledger (`:320`, `:603`); no post, because rule 1 has no target | No post; `invoke-result` has no `stale` form | Reservation released once: the fence proves the work never ran; 0 writes |
| Fence | Role retired or replaced, document live | `send-result`, `route-retired`, `not-dispatched` (the fence proves no write attempt) | `invoke-result` error, `KELD-WV-012` | 0 writes on either link; the charge follows #540 §4.9 (`:535-536`) |
| Fence | Grant miss, ticket still current at the denial's comparison | `send-result`, `refused`, `KELD-GUARD003` (#1191 AC5) | not applicable | Reservation released once; 0 writes |
| Fence | Final FIFO answers `Full` | `send-result`, `refused`, `KELD-WV-011` (W3's eval value waits instead, §4.7) | `invoke-result` error, same code | Reservation released once; 0 writes |
| Fence | Final FIFO answers `Disconnected`: the returned frame proves no write | `send-result`, `route-retired`, `not-dispatched` | `invoke-result` error, `KELD-WV-012` | Reservation released inside the fence; #540's fail-closed link retirement; never a successor |
| After admission | Attempted, partial or unprovable write | `send-result`, `route-retired`, `outcome-unknown` | `invoke-result` error, `KELD-WV-013` (`:605`) | Stream retired, no replay, charge held until quiescence; never `not-dispatched` |
| After admission | Bun's terminal | #540's `send-result` | #540's `invoke-result` | Released by #540's ReleaseConsumed path (`:455-458`) |

Each `send-result` and `invoke-result` passes §4.4 rule 1 at its post. No row promises a post to a
retired role, a dead link or a replaced document; "one terminal" means one logical terminal per
admitted sequence and at most one post of it, and no other answer ever carries that sequence: a used number gets no
post (step 3a, below; r17, §10 Q17). A page that floods raw posts can only exhaust its own role's
CONTROL share, which #540 fails closed by closing admission and retiring the route (`:492`): a
self-denial for that application's role, not a widening.

**Response matrix (r16, proposed; [#540 comment 6544878084](https://github.com/gyldlab/keld/issues/540#issuecomment-6544878084)).** The #540 owner refuses one
no-reply rule for every kind and asks that owner to record a matrix by message kind and state: new,
duplicate, stale or unknown; admitted or retired; reply permitted or required; credit effect; and
terminal outcome. **This is W1's proposal for the rows W1 handles, until the #540 wire owner records
it; it approves nothing.** It adds no parser, correlation or ledger: `decode_wv_link`, #540's
correlation and #540's ledger decide, and this table says which of their outcomes is posted. The
terminal table above owns codes and dispositions, §4.3 the bridge's side, and rules 1, 4 and 5 below
the release rules. *Basis* says where a row stands: **#540** is that spec's text at #1122 `d9211a96`,
**Reply** a contract item of the disposition, **Q1** §10 Q1's recorded decision, and **W1** this
spec's proposal, which no owner has ruled on. Two rows carry one state word differently on purpose:
a duplicate `consumed` gets no reply, because no wire form answers it, and a duplicate
`ReleaseConsumed` must get one, because it is a CALL. That is why one rule cannot cover them.

| Row | Kind, direction | State | Route | Reply | Credit effect | Terminal outcome | Basis | AC |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| b1 | `bind`, renderer→Host | new: first of the current qualified document | document live | required: one `bound`, post 1 of at most two (§10 B9) | none | none; the startup deadline ends at the post | Q1 (b) | AC26, AC29 (a), (b) |
| b2 | `bind` | duplicate: a verified `bind` after this document's post 1 | document live | before the document's first authenticated `send` or `invoke`: post 2 if only one was made, `ready` computed then; after two posts, none and the typed startup failure once; after that message, none | none; no mint, no replenishment, no role or generation change | none, or the typed startup failure | Review decision 4, selected for the design and not proved (§10 B9); the recomputed `ready` is W1's | AC29 (f), (j), (k) |
| b3 | `bind` | stale: `Source` fails step 2'. An old same-root document passes it, reads as b1 or b2 and counts toward the current document's two posts (§10 B9) | document live | none | none | none | Q1 (b); review decision 4 | AC29 (e), (i), (j) |
| b4 | `bind` | unknown: no qualified document | none qualified | none; nothing buffered | none | the startup deadline fails the window | Q1 (b) | AC29 (d) |
| b5 | `bound`, Host→renderer | new, document replaced before the post | retired | none: rule 1 drops it | none | that startup route fails | Q1 (a) | AC29 (g) |
| s1 | `send` or floor `invoke`, renderer→Host | new: `Fresh`, ready role, free quota, free form | admitted | required: one `send-result` or `invoke-result` | one reservation, released once on #540's path | first terminal wins | #540 `:455-458` | AC27, AC33 (a), AC38 (a) |
| s2 | `send` or `invoke` | new: `Fresh`, refused at step 3' or at capture | admitted, or no role | required: one refusal | none | that refusal is the number's only answer; the number stays used | #540 `:603`, W1 for the post | AC33 (g), AC35, AC37 (i), AC38 (g), (h) |
| s3 | `send` or `invoke` | used (r17 merges r16's s3 and s4): not greater than the form's watermark, whether or not a record of this document and form still holds it | admitted or retired | **none, proposed for the merged row**: `Refusal::UsedSequence` in #540's bounded diagnostics, no second on-wire result | none; a live record is untouched | a live record's one terminal, if any; otherwise none | Review decision 2 for a live duplicate; **W1, not ruled on** for the merge (§10 Q17) | AC33 (g), AC37 (c), AC38 (b), (c), (d), (f), (m) |
| s4 | `send` or `invoke` | withdrawn in r17, merged into s3 | not applicable | none: review decision 2 refuses r16's required refusal, "fail closed with no second reply" | none | none | Review decision 2 | AC38 (f) |
| s5 | `send` or `invoke` | stale: `document` is not the current nonce | admitted or retired | none | none; the watermark does not move | none here; an old record ends by the terminal table | #540 `:601` | AC06, AC30 (a), (b), AC38 (i), (j) |
| s6 | `send` or `invoke` | unknown: undecodable, no qualified document, or `Source` refused | any | none | none | none | #540 `:601` | AC05, AC26, AC37 (a), (b) |
| s7 | `send` or `invoke` | new, document replaced at the fence | retired (document) | none: rule 1 has no target | reservation released once | `stale` on the `send` ledger; `invoke` has no form | terminal table, W1 reading (§10 Q14) | AC33 (b), (d) |
| s8 | `send` or `invoke` | new, role retired at the fence, or `Disconnected` | retired (role) | required: one `route-retired`, `not-dispatched` or floor error | by the terminal table: role retired, the charge follows #540 §4.9; `Disconnected`, released inside the fence. Both have a zero-write proof and #540 holds charges "after ambiguous loss" (`:535`), so whether a fence-proven role-retired charge is released at once is the #540 owner's (§10 Q17) | first terminal wins; no replay, no successor | #540 `:320-322` | AC33 (c), (f) |
| s9 | `send` or `invoke` | new, grant miss, `Full` or a closed Core queue | admitted | required: one refusal | reservation released once | that refusal | #1191 AC5, terminal table | AC09, AC27, AC33 (f) |
| s10 | `send` or `invoke` | new, attempted, partial or unprovable write | retired | required while the document lives: `route-retired`, `outcome-unknown` or `KELD-WV-013` | held to quiescence | no retry, no replay | #540 `:605`, `:535-536` | #540 §7.2 Q10 |
| c1 | `consumed`, renderer→Host | new: exact key after the native half, disposition `consumed`, `no-listener`, or a registered `refused` | admitted | none: no wire form answers it | one release (rule 4) | one `Deliver` REPLY, after both releases | #540 `:322`, `:460-463` | AC27, AC34, AC36 (e), AC40 (a) |
| c2 | `consumed` | future: exact key before the native half | admitted | none | none | the record stays charged | #540 `:531-534` | AC30 (f1) |
| c3 | `consumed` | duplicate: key already released | admitted or retired | none | none | no second `Deliver` REPLY | Reply items 1 and 2, #540 `:531-533` | AC30 (f3), AC40 (b), (c) |
| c4 | `consumed` | unknown: a key this document was never issued, a live window's own valid nonce included | admitted or retired | none | none | none | Reply item 1, #540 `:531-533` | AC30 (f4), AC41 (a) |
| c5 | `consumed` | wrong direction: names a `message` number | admitted or retired | none | none | none | Reply item 1, #540 `:532` | AC41 (d) |
| c6 | `consumed` | stale: not the current nonce, no qualified document, or from a frame, which no registered event carries | admitted or retired | none | none | none | Reply item 1, #540 `:532` | AC03, AC41 (b), (c) |
| c7 | `consumed` | new, disposition outside the codec set | admitted | none: `Refusal::ConsumerCode` | none | the record stays charged until c1 or #540's 5,000 ms bound | W1 (§8); its code set waits on §10 Q16 | AC36 (a)–(d) |
| c8 | `consumed` | exact key, role retired with the document live | retired (role) | none | the charge follows #540 §4.9 | no second terminal, and no REPLY on a closed link | Reply item 2, #540 `:322` | AC40 (e) |
| d1 | `Deliver` CALL, Bun→Host→renderer | new: current target, admitted role, free record | admitted | required: one REPLY, after both releases | one event record | first terminal wins | Reply item 2, #540 `:322` | AC27, AC34 |
| d2 | `Deliver` | stale: rule 1 drops the post, or the post fails | admitted | required: one REPLY, `Stale` or `Refused` | released by that terminal | that REPLY; never retargeted | #540 `:463-464`, `:609` | AC30 (f5) |
| d3 | `Deliver` | document replaced after the post and before any `consumed` | retired (document) | required: one REPLY, `RouteRetired`, `OutcomeUnknown` | released once at the revocation (rule 4) | that REPLY | W1, reading #540 `:320` (rule 4); it may conflict with `:322`'s hold until quiescence, the #540 owner's (§10 Q17) | AC30 (f6) |
| d4 | `Deliver` | unknown or busy: invalid, or no free record, refused before admission | admitted | required: existing `CallError` ERR | none | that ERR | #540 `:323` | #540 §7.2 Q1 |
| d5 | `Deliver` | no receipt within 5,000 ms, or the link retired | retired | permitted: best-effort ERR; the link may close with no on-wire reply | held until the owning work quiesces | first terminal wins; no second terminal; no retry after an unknown outcome | Reply item 2, #540 `:322`, `:496` | AC36 (d), AC40 (e) |
| d6 | `Deliver` | duplicate: a correlation still pending | admitted | none added: the canonical correlation owns it, and no second delivery starts | none | first terminal wins | Reply item 2, #540 `:322`, W1 reading | the canonical correlation's own tests |
| r1 | `ReleaseConsumed` CALL, Bun→Host, renderer→Bun ledger | new: matching charge | admitted | required: `Released`, then one `send-result` under rule 1 | one release | the record's terminal; `Released` ends the control operation | #540 `:321`, `:455-458` | AC27, AC40 (f) |
| r2 | `ReleaseConsumed` | duplicate, stale, unknown or wrong direction | admitted | required: `Released`, which does not assert that anything was freed; nothing acknowledges it | none | no second `send-result` | Reply item 1, #540 `:321`, `:531-532` | AC40 (f) |
| r3 | `ReleaseConsumed` | role retired, link still open | retired (role) | required: `Released` | the charge follows #540 §4.9 | none added | #540 `:322` | AC40 (f) |
| n0 | `route-state: ready`, Host→renderer | new: a role not yet announced to this document | admitted | required: one post under rule 1; a `bound` post carrying `ready: true` counts as that announcement (§10 B9) | none: it is no credit | none | #540 `:371`, `:559-560` | AC27, AC38 (l) |
| n1 | `route-state: ready`, Host→renderer | duplicate: the role was already announced to this document | admitted | none: dropped | none | none | W1 (rule 1, #540 `:492`) | AC38 (m) |
| n2 | `route-state: retired` | lost, or never enqueued | retired | permitted, not required | none | the bridge settles at the successor's `ready` (§4.3) | #540 `:557` | AC38 (l) |
| n3 | `send-result`, `invoke-result` at the bridge | stale: late, or for a settled number | admitted or retired | none | none | ignored | §4.3 | AC38 (m) |
| n4 | `event`, a later `bound`, at the bridge | stale: another `document`, or after the first `bound` | admitted or retired | none | none | dropped | §4.3 | AC08, AC29 (i) |
| l1 | Listener registration; **not a transport kind** | repeated `on` or `once` | not applicable | none | none | none: duplicates stay, and one removal removes one | Reply item 3, #540 `:647-649`, #1154 C09 | #1154's emitter tests |

Every row agrees with the terminal table, with §4.3 and with AC33, AC35, AC36, AC38, AC40 and AC41; a
disagreement is a defect in one of them. Row s3 is the only used-number row (r17 merged s4 into it); the r16 review accepts no post for a live
duplicate and refuses s4's refusal. If the #540 owner specifies a distinct, provably unambiguous rule instead, §10 Q17's option (b) replaces that row and the bridge's
`send-result` matcher (§4.3) gains its branch; no other row moves.

**One answer per number (r15, 0monish 4431715702; r17, [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 2; proposed, matrix row s3).** #540's `send-result` and `invoke-result`
carry only `document`, the sequence and the outcome (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:355-359`). A
refusal of a raw duplicate and the terminal of the record it copies, or of a request that already completed, are therefore
the same kind and key on the wire, and no matcher in the bridge can tell them apart: the review's "the **same wire kind,
document and number** as a possibly completed request". The page shares the bridge's realm and can always post that
number, so the rule goes where the number's state is: the Host, at step 3a, keyed by view, `G` and form, never by the
number alone (#540's W9 names that as the fault: "Key pending/delivery only by WebviewId or request number", `:753`).
The state is STA-owned and fixed: per document and form, one watermark ("bounded outstanding records/watermarks, not a
completed-ID set", `:533`). Step 3a runs after steps 1–3, so a post that fails identity uses nothing.

- **Used:** the number is not greater than the watermark. No post, no charge, one bounded diagnostic
  (`Refusal::UsedSequence`). A record may still hold the number (r16's `Live`) or none may (r16's `Spent`). r17 drops
  the distinction because neither gets a post (the review: s3, "No second on-wire result"; s4, "fail closed with no
  second reply"), and with it r15's capture rule that refused a fresh number busy while its form held a live one, which
  existed only to keep a `Spent` refusal from colliding with a live number. A used number's only possible answer is the
  terminal of a record that holds it.
- **Fresh:** the number is greater than the watermark. The watermark moves to it before anything
  can answer, whatever step 3' or capture then decides, so a number that was refused can never
  become live later and be confused with its own refusal. Sequences stay per document, with no
  reset on bind or role restart (`:165`). The watermark is not a budget: one raw post can move it to
  `4294967295`, and every lower number is then used. That is #540's exhaustion (`:165`) reached
  early and, on this spec's reading, per form (§10 Q17): that form stays closed until a real new
  document, the other form is untouched, and the bridge stops posting once it has seen the result
  (§4.3, AC38 (n), divergence 7).

**Who owns this, and whether #540 requires a reply.** The wire is unchanged: no kind, field, code or
disposition is added, and the behaviour is W1's Host. #540's text does not require a post here. Its
row says "Host pre-admission invalid/busy/stale" gets a "Bounded typed refusal" (`:603`) and names
no carrier; a `send-result` closes a ledger entry (`:455-457`), and a duplicate has none; a denial
of a void call may be "a bounded internal diagnostic/result" (`:631`). A post would give a live
sequence two terminals on the wire, against the owner's "one terminal per sequence" (§10 Q1
decision) and #540's own "live pending result remains settleable" (W11, `:755`). That `:603` is
satisfied by a diagnostic is this spec's reading, and neither the review's naming of this option nor
the owner's disposition (§10 Q17) rules on it: the disposition does not name a live renderer `message`
or `request`. r17: the r16 review's decision 2 sets the direction, no post for s3 and none for s4, and the
#540 owner still records the matrix. T2 and T3 block on the recorded matrix.

**What bounds `outstanding`.** Nothing waits on it: `send` is void, and the bit only makes a later
`send` a local `recordBusy`. It ends at its number's terminal, at a result for a higher number (r17), at a
`route-state` that ends the role, or with the document. A bridge post of a used number gets no answer
(step 3a), so the bit waits for the raw record that used the number: every `Fresh` number ends in a
posted terminal or refusal, a `route-state` or the document's end (terminal table), and that result
carries the bridge's number or a higher one, so the raw record bounds the wait and no clock is added. A higher
result does not prove the bridge's own number was used: a raw higher number refused for quota while the bridge's
own is live settles it too, and the live terminal then matches nothing (AC35 (c), AC38 (m); r17r). The ledger still
holds that record and releases it once, so no answer is lost at the Host and nothing settles twice.
Only a raw post reaches this: the bridge numbers past every result it saw, so an honest bridge never
posts a used number. A bridge post that the Host refuses with no post for another reason leaves it
set until the document ends; only a page that broke its own bridge reaches that, because
the bridge's channel check keeps an honest call from building such an envelope (§4.3). A live record's terminal is bounded by #540's
5,000 ms from original admission, never renewed, which closes route admission and retires the route
(`:496`). W1 adds no timer. If no notification reaches the bridge because quiescence cannot be
proved, "the document route remains unavailable" (`:566-567`), and the bit costs only the label of a
call no Host would admit anyway.

Every order the page can force. This is availability inside one document, not privilege: a raw post
gains no channel, and the Host's ledger holds the quota whatever the bridge's bits say. The `send`
record's credit is released on #540's ReleaseConsumed path (`:455-458`) and an `event` record's under
rule 4 (exact-key `consumed` and the Host-observed post); neither path reads the rows' posts.

| Order | State owner | Host | Bridge sees | Credit |
| --- | --- | --- | --- | --- |
| Raw duplicate of an in-flight genuine send or floor `invoke` (AC38 (b), (c)) | Host, used | No post, 0 queue, 0 Bun | Nothing; still busy; the genuine terminal settles it once | One record, released once; the duplicate charges nothing |
| Raw `send` takes the bridge's next number, still in flight; the bridge then posts it (AC38 (d)) | Host, used (the raw record holds it) | The bridge's post: no post, 0 Bun | Busy until the raw record's terminal, the number's one answer; it reports that disposition, and its own call is lost (divergence 7). Bound: the 5,000 ms above | One record, the raw one, released once |
| Raw `send` takes the next number and finishes first (AC38 (e)) | Bridge `seen`; Host watermark | Two ordinary sends | The raw result raises `seen`; the bridge posts a later number | Two records in turn, each released once |
| Raw `send` jumps ahead and is in flight; the bridge posts a skipped number (AC38 (f)) | Host, used (r17) | No post, 0 queue, 0 Bun | Busy until the raw record's result for the higher number settles it as outcome-unknown (§4.3); its call is lost (divergence 7) | The raw record's, released once; the bridge's post charged nothing |
| The raw record's terminal crosses the bridge's post of that number (AC38 (m)) | Host, used | No post | The terminal settles it once | The raw record's, released once; the bridge's post charged nothing |
| Raw duplicate after completion (AC33 (g), AC37 (c)) | Host, used | No post, 0 queue, 0 Bun | Nothing | Already released once; nothing charged |
| Duplicate crossing the genuine terminal (AC38 (m)) | Host watermark | No post, in either order | The terminal, once | Released once, on its own path |
| Duplicate across a navigation or `G` change (AC38 (i)) | Host, step 2 | The old `document` is refused with no post; a new document's number is a different key | Old document: gone. New one: its own send, refused busy while the old record stays charged | The old record's ends per the terminal table, once; the duplicate charges nothing |
| Raw `send` while the role's slot is held by another document or window (AC38 (g)) | Host/role ledger | Step 3a moves the watermark; capture posts `refused`, `KELD-WV-011` | Raises `seen`. If its own post of that number crossed the refusal, it settles on the refusal and that post is used and gets no post, so the number never becomes live (AC38 (m)) | Nothing reserved |
| Two windows, same number (AC27, AC38 (h)) | Host, per document | Distinct keys; window 2's is `Fresh`, then refused busy | Window 2: its own `refused`. Window 1: nothing | Window 1's record, released once; window 2 charged nothing |
| Raw `send` with a stale or wrong nonce (AC06, AC38 (j)) | Host, step 2 | No post; watermark unmoved | Nothing | Nothing charged |
| The terminal arrives during teardown (AC38 (k), AC33 (e)) | Ledger owner; rule 1 for the post | The post is dropped | Nothing: the document is gone | Released once on its own path, or held to quiescence if unprovable (`:535-536`); the dropped post releases nothing |
| The role retires and `retired` is lost (AC27, AC38 (l)) | Bridge, at the successor's `ready` | A duplicate of the old record's number gets no post | One outcome-unknown diagnostic at `ready` | Held to quiescence, then released once (`:535-536`) |
| A send crosses the successor's `ready`, `retired` lost (AC38 (m)) | Bridge, at that `ready` | Admitted on the successor | One outcome-unknown diagnostic at `ready`; the terminal then matches nothing | The successor's record, released once; a later `send` is refused busy until then |
| A `ready` for a role already announced (AC38 (m)) | Host, rule 1 | Dropped, no post | Nothing; a pending send waits for its terminal | Nothing |
| Raw number at `4294967295` (AC38 (n)) | Host watermark; bridge `seen` | Every number of that form at or below it is used | After the result: local `routeClosed`, no post, until a new document | The raw record's, released once |
| Raw duplicate of a `consumed` (AC30 (f3), AC40 (b)) | Host, rule 4 | Releases nothing | Nothing | Exact key and post completion, once |

Rejected: a distinct code on the refusal, with the bridge ignoring that code (a new registry code, a
second bridge branch and a CONTROL post per duplicate, and the Host would still have to tell `Live`
from `Spent`; it is §10 Q17's option (b)); a bridge timeout on `outstanding` (a second clock, beside #540's
5,000 ms, that settles a send still running); a start number the page cannot predict (`send-result` is
page-visible, so one result reveals it, and #540 gives sequences no secrecy).

Refusal order, as the code above runs it: carriage (non-string message, UTF-16→UTF-8
conversion), wire shape (`decode_wv_link`), an unreadable `Source`, then no-document, then epoch
(`bind` has no epoch: its order is no-document, Source, duplicate), then Source, then the
disposition (`consumed`) or the sequence (step 3a), then the floor channel (`invoke`), then capture, then the fence's comparison; all precede a grant miss (#1191 §4.4 step 2). Before any effect the
Host revalidates the current document and epoch, the event's `Source`, the authenticated Bun role
and the literal grant (§10 Q1(a)): the role and document at the fence, the grant in
`dispatch_privileged` just before the transaction.
`refuse` posts nothing ("no private result to an unauthenticated document", `:601`; for
`Refusal::UsedSequence`, an authenticated post, the reason is step 3a's: review decision 2, r17) and records
only its closed `Refusal` reason in #540's bounded diagnostics (8 fixed records, excess coalesced
or dropped, `:495`). It copies no page byte: no `Source`, `document`, `channel`, `code`, `message`
or payload enters a Host diagnostic (`:619`). A page-chosen `channel` returns only to the page,
inside `KELD-GUARD003`'s frozen text and #540's bound (`:203`). The event's `AdditionalObjects` is
never read.
Startup deadline: when `ContentLoading` qualifies a document the Host starts
the existing `KELD-WV-005` deadline; if no verified `bind` for that document is answered
with its `bound` within it, the window fails with a typed startup error (code allocated by
the error-registry owner; not `KELD-WV-012/013`) — never success, never a retry. A `bound` post
that fails or that rule 1 drops does not count as answered. The deadline ends at the Host's
successful `bound` post; no WebView2 API reports that the bridge received it (rule 4), so a
`bound` lost before the listener existed would leave a not-ready bridge with no typed failure;
§10 B9 names the known way this can happen; its two-post budget (r17) gives a later `bind` a second post, and a
`bind` beyond the budget fails the window typed. An early
`bind` is never held or replayed (#1192 `cd30f997` §4.4, `docs/specs/gh542-native-document-dual-world-binding.md:133`: "zero queued
Bind/Invoke/Send/Consumed"), so a document whose only `bind` came early fails at this
deadline (AC29 (d)). No new wire kind.

`window.keld.invoke(channel: u16, payload)` is admitted through steps 1–3, steps 3a and 3', the same
ticket and fence, and then exactly
as KEL-142 §4.1 admits it on macOS: only the declared Echo channel `1`, a Host check (AC35); it is
**not** routed
through `el:` grants and no numeric channel grant grammar is introduced here. Widening it is
KEL-142/#508's decision (§10 Q7).

Host→renderer delivery (`mainResp`, `webContents.send`) uses `PostWebMessageAsString` with
`document` = the **target document's epoch**: `mainResp` keeps its requesting document and
`webContents.send` captures its current target at send admission (#1191 AC9, #543/#466).
Because the page reads every post through its own raw listener, the Host is the only
security control on this path (AC21); the bridge's mismatch drop (AC08) is a correctness
guard. The Host rule:

1. **Generation check.** Immediately before `PostWebMessageAsString`, on the STA thread, the
   Host drops the post unless the window's current qualified document still has the target
   epoch (AC21). This includes `bound`: if the document was replaced between its `bind` and
   the post, the old `bound` is dropped and that startup route fails (AC29 (g)); a queued post
   never reaches a new page (§10 Q1(a)). It checks the role too (#540: "Revalidate role and
   document under the same queue owner on **every** enqueue"): an `event` or `route-state: ready`
   from a role that has retired is dropped (AC33 (h)), and a framework terminal for the original
   document (`send-result`, `invoke-result`, `route-state: retired`) is not, the same distinction
   W3 §4.7 records for eval. The Host posts `route-state: ready` to a document at most once per role,
   and not for the role a `bound` with `ready: true` announced: both posts run on this STA, which keeps
   the last announced role beside the sequence state, and a later `ready` for that role is dropped as
   idempotent state (`:492`). So a `ready` the bridge receives always names a role it was not told of
   (§4.3, AC38 (m)).
2. **In-flight hold.** Every top-level `NavigationStarting` — allowed **or cancelled** —
   adds its `NavigationId` to a pending set; the Host posts nothing while that set is
   non-empty (AC24). Cancelled navigations are included because a cancelled top-level
   `about:srcdoc` still raised `ContentLoading` (E5 trigger b: `NS+Cancel > CL > NC(ok=False)`).
   A navigation leaves the set at its `ContentLoading` (the old epoch is revoked and every
   post held for it is discarded) or at its `NavigationCompleted` without a `ContentLoading`.
   **Bounded exit (proposed r7; split in r10).** (i) `ProcessFailed` of kind
   `RENDER_PROCESS_EXITED` empties the set, revokes the current epoch, discards held posts and
   FailedCloses the current document with `onLoss` (the document is gone; the control
   survives). `BROWSER_PROCESS_EXITED` does the same for every window of that browser but
   never applies `onLoss`, because the controls are closed; the session ends through W2's `AbnormalExit` (§4.5); other kinds
   (`RENDER_PROCESS_UNRESPONSIVE`, frame and utility kinds) change nothing. Window or webview
   retirement follows §4.5's Destroy row (terminal, no `onLoss`). (ii) When a navigation has
   stayed pending for `NAV_TERMINAL_BOUND` (a Host deadline on the STA event loop's
   `WaitUntil`, as `keld-wv` already uses at `webview2/mod.rs:2744-2745`; no thread, no sleep;
   value set at T2), the Host calls `Stop()`, empties the pending set, revokes the current epoch, discards held posts
   and FailedCloses the current document **without** `onLoss`: a slow navigation is not a
   loss, so it cannot use up the recoveries (§4.5). The expired `NavigationId` stays recorded:
   a late `ContentLoading` for it is processed as §4.5 (revoke; mint if eligible), and a late
   `NavigationCompleted` for it changes nothing. A post for a newer epoch handed to the engine after the
   bound while the expired navigation can still commit is outside the hold (rule 2's risk with
   the hold lifted); §10 B7 arm H's bound variant measures it. (iii) The bound gives
   **bounded** liveness, not successor-preserving liveness: when an older navigation stays
   pending while a newer one commits (`NavigationStarting(n₁)` → `NavigationStarting(n₂)` →
   `ContentLoading(n₂)`), the newer document's posts are held until the bound and that
   document is then FailedClosed without `onLoss` (AC24 case 12). Whether `ContentLoading(n₂)`
   may end older pending navigations (supersession) is UNKNOWN: E5's 421 event sessions hold
   **no** `NavigationStarting` raised while another top-level navigation was pending (recount
   2026-10-30 over the same 46 logs; at-risk 0, rule not exercised). A T2 device cell starts a
   slow allowlisted remote navigation, then an in-root one, and records, with an at-risk count
   above 0, whether the older one ever raises `ContentLoading` or `NavigationCompleted(IsSuccess
   = TRUE)` after the newer one's `ContentLoading`; only that evidence may replace (iii).
   Discarded posts release their #540 reservations; renderer-side waiters in a document that is
   still live never settle (divergence 9); Bun-side state is unaffected — INFERRED; AC24 cases
   10–13 assert the stub's #540 reservation counter returns to its initial value. The 1,064/1,064 terminal events below are evidence on one runtime, not a
   proof that a terminal event always arrives.
   **Attribution.** `SourceChanged` carries no `NavigationId`; each `SourceChanged`, of either
   `IsNewDocument` value, is attributed to the most recent still-pending navigation started
   before it. For the ordering AC24 case 9 tests, an older navigation's completion is then not
   judged by a newer navigation's signal; whether WebView2 ever commits an older navigation
   after a newer one starts is (iii)'s open question.
   In the second case the held posts are released — once the pending set is empty, still
   subject to rule 1 — **only** if no `SourceChanged(IsNewDocument == TRUE)` attributed to
   this navigation arrived and either `IsSuccess == FALSE` (no commit: a
   cancelled or failed navigation leaves the live document and its IPC intact, as rule A″
   requires) or at least one `SourceChanged(IsNewDocument == FALSE)` attributed to it arrived
   (a same-document navigation). Every other completion without `ContentLoading` is a document
   change — revoke, FailedClosed, `onLoss`, nothing released: one to which a
   `SourceChanged(IsNewDocument == TRUE)` is attributed (for example a back/forward-cache restore,
   if WebView2 raises no `ContentLoading` for it — UNKNOWN on 156), and one with
   `IsSuccess == TRUE` and no `SourceChanged` at all (for example a same-URL restore, which
   changes no `Source`). `SourceChanged` carries no `NavigationId`, so no single signal
   decides alone: a new-document signal wins over an unrelated `pushState`
   (`IsNewDocument == FALSE`, AC24 case 7), and the absence of any signal fails closed
   (case 8). `SourceChanged(IsNewDocument == TRUE)` preceded `ContentLoading` in every
   source-probe run (`source-v1`/`source-v2`, 3/3 each); within one navigation Microsoft
   documents that order (`ContentLoading` "follows the `NavigationStarting` and `SourceChanged`
   events and precedes the `HistoryChanged` and `NavigationCompleted` events",
   `ICoreWebView2::add_ContentLoading`).
   Liveness: all 1,064 top-level `NavigationStarting` events in E5's 46 JSON event logs
   (`route-d-probe/runs/**`, including the eight gzipped probe-2 logs; `results.json` holds no
   event list),
   270 of them cancelled, ended in a `NavigationCompleted` with the same `NavigationId` in the
   same log (recounted 2026-10-30 by matching each event list's `NavigationStarting` to a
   later `NavigationCompleted` with the same `navId`), so the pending set drains. Whether
   WebView2 raises `NavigationStarting` for a same-document navigation is UNKNOWN
   (`source-v2` did not subscribe). Failing closed has an availability cost if it does: a
   repeated navigation to the current `#fragment` changes no `Source`, raises no
   `SourceChanged` and would revoke a live document (case 8). The T2 receipt records the
   event sequence for a fragment navigation, a repeated same-fragment navigation and a
   back/forward-cache restore; a revoked document in the repeated-fragment cell blocks T2's
   merge until this rule is revised, and is not an accepted divergence.
   **Residual (stated):** the same-document release signal (`SourceChanged(IsNewDocument ==
   FALSE)`) can be raised by the page itself through `pushState`. It releases held posts only
   when no new-document signal is attributed to the navigation; a document change that raised
   neither `ContentLoading` nor `SourceChanged(IsNewDocument == TRUE)` was not observed (E5,
   `source-v1`/`source-v2`). The T2 receipt adds a cell in which the page calls `pushState`
   between `NavigationStarting` and a cross-document completion and records that no held post
   reaches the new document.
   Posts are held within #540's reservations. Reason: the Host learns of a commit only through the asynchronous
   `ContentLoading` event, so a post issued in the gap could reach the next document while
   rule 1 still passes.
3. **Residual the hold cannot close.** A post handed to `PostWebMessageAsString` *before*
   `NavigationStarting` and still undelivered when the next document commits cannot be
   recalled. §10 B7 arm H measures it; a non-zero count with the hold in place is a blocker
   for approval, not an accepted divergence.
4. **Event-record release (r12, 0monish 4428451730).** On route D the page world that receives
   an `event` reads its `delivery` and can post a byte-valid `consumed` for it with the current
   `document`; it can also predict the next key (`delivery` is a per-document, nonzero, checked
   `u32`, #1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:165,190`). The provenance of a same-world acknowledgment
   cannot be proven, and page acknowledgments are never authority. Reusable credit for one
   Host→renderer `event` record, whatever its consumer disposition, needs **both** halves #540 names ("a matching consumer report
   alone cannot release an active native evaluation", `:322`; "A forged early consumed cannot
   release active native retention", `:533-534`): (a) a `consumed` for that exact key
   (document, delivery), and (b) the Host-observed native completion of that delivery's post —
   on WebView2 the `S_OK` return, on the STA thread, of its `PostWebMessageAsString` after rule
   1's final check. The native half is Host-owned. Microsoft documents no completion for that
   call: "The message is delivered asynchronously. If a navigation occurs before the message is
   posted to the page, the message is discarded" (`PostWebMessageAsJson`, which
   `PostWebMessageAsString` "behaves in exactly the same manner as"), and the pinned binding
   takes only the string (`webview2-com-sys` 0.38.2 `bindings.rs:1886-1889`). So (b) proves the
   Host's handoff, not the page's dispatch: no Host-observable signal shows that a page listener
   finished. A `consumed` that arrives before (b) is a future receipt and releases nothing
   (`:531-533`); the first exact-key `consumed` after (b) that passes rule 5 releases the record
   once; a second
   `consumed` for the same key, or one for a key never issued, releases nothing; none creates
   history. If the post fails or rule 1 drops it, the Host ends the record through #540's own
   stale/refused terminal (`:463-464`), never through a page receipt. If the document is replaced
   after (b) and before any `consumed`, no receipt can arrive, because step 2 refuses the old
   document's posts: the Host ends the record at that revocation as `route-retired`,
   `outcome-unknown` (the old page may have run it; #543 owns that `Deliver` REPLY). If the role retires
with the document live, the reader keeps processing release control (`:322`): a later exact-key
`consumed` is still handled, posts nothing, answers no `Deliver` a second time, and the charge follows
#540 §4.9 (`:535-536`; AC40 (e)). A forged `consumed` after
   (b) can release the record only as early as a legitimate immediate `consumed` would; the next
   event may then be posted while the page's listener for this one still runs, and it waits in
   the renderer's task queue (JavaScript run-to-completion, INFERRED; whether a WebView2 nested
   event loop could dispatch it earlier is UNKNOWN, AC30 (f2)). Host-side resources stay bounded
   by the one record (`event_records: 1`); a page can only change the pace of its own deliveries.
5. **Consumer disposition (r14, 0monish 4429800827).** The disposition is a page claim too: a raw
   `consumed` skips the bridge, so #540's limit on codes (`:616-617`) holds only if the Host
   enforces it. `keld-wv` checks the disposition before the receipt reaches the ledger.
   `consumed` and `no-listener` pass as endpoint claims (`:317-318`), and the Host infers nothing
   from them. A `refused`
   `code` must be byte-equal to a member of the **endpoint codec set**: the registry codes
   allocated for #1190's three classes (`UnsupportedValue`, `MalformedValue`, `CodecLimit`, #1190
   `115af9ac` `docs/specs/gh544-endpoint-value-codec.md:233-238`). The test is membership, not a
   prefix: `KELD-COMPAT-001` to `012` exist at `457a9c3b` and are not codec codes, and #540 says
   existing evidence codes are not repurposed (`:642-644`). #1190 allocates no number at its pin,
   so T4 blocks on that allocation (§10 Q16).
   - **Outside the set.** #540 lets a consumer carry only those codes, "not forged WV/GUARD proof"
     (`:616-617`). `:197`'s field domain ("Existing registered KELD code") does not decide this:
     `KELD-GUARD003` is registered, and the decoder checks only the code's shape and bound. So
     the Host treats the receipt as one that names no valid release (`:531-532` lists the others;
     this reading is for the #540 owner, §8): `Refusal::ConsumerCode`, no ledger lookup, no
     release, no history, no post.
     Nothing carries the code onward, so it reaches no caller in any form. The record stays
     charged and ends as any delivery does: the first valid exact-key `consumed` releases it once
     (rule 4), or #540's 5,000 ms missing-receipt bound closes route admission and retires the
     route (`:496`) and the caller gets #540's retirement outcome (`:322`). Both are existing
     forms: no added kind or disposition, and a consumer still supplies no `Stale`, `RouteRetired`
     or certainty (`:320`). A page that withholds `consumed` already reaches that bound, so a
     forged code gives it no new effect.
   - **Inside the set.** The Host forwards `CallError { code, message }` with the **registry's**
     text for that code, not the page's `message`, which the decoder checks only against its
     bounds: a registered code carrying `KELD-GUARD003: denied` would otherwise read as a Host
     proof ("an endpoint report cannot impersonate a host certainty proof", `:197`; owners "use
     bounded registered text rather than reflect arbitrary payloads", `:203`). The bridge's
     report takes the same path, so a detail such as `MalformedValue(reason)`'s stops at the
     renderer, and the rule has no raw-only branch.
   Either way this is an endpoint diagnostic, not a Host fact (AC34, AC36).

### 4.5 Per-document lifecycle (WebView2 events onto #1192 §4.2)

One rule for revocation: **every top-level `ContentLoading` revokes the previous epoch. A
new epoch is minted iff `IsErrorPage == FALSE`, the `NavigationId` equals that of a
`NavigationStarting` (or its `IsRedirected` hop) that rule A″ allowed or a Host attempt
issued, and the document has verified resource identity under #1192 §4.4: for `file:`, W3's
served record for this `NavigationId` (status 200; a `403`, `404`, `413` or `503` credits nothing) names the admitted root and in-root
components, with the bytes as currently present in that root (W3 §4.4 document correlation at
#1311 `1db53482`: Host-served iff `served.status == 200 && !IsErrorPage`, credited only by the
Host attempt's nonce, so a page-initiated `file:` document is never credited until W3 B19
resolves; W3 owner Q2); for the Keld-owned virtual host, the verified path it maps.
Proposed (§10 B3, with W3 B7 (v)): every such Host-served in-root regular top-level
document is eligible, entry or not, as in Electron. Query and fragment are never identity
(the allowlist decides queries, §4.6). Never URL text, never a `NavigateToString` load.
Identity is decided **once, here**; the epoch binds to that committed document. Otherwise
the document is FailedClosed with `channels: []`.** Equivalent spellings of one in-root
file (`INDEX.HTML`, `index%2Ehtml`, a case variant of a non-ASCII root component) are one
identity under keld-guard's one component equality (§2), so they get the same navigation
decision, the same eligibility and the same preload (§4.3, AC25). If B3 rejects the
proposal, eligibility is limited to the window's declared entries, compared with that same
equality; W3's rule 5 then emits the declared entries, never `in-root:**`, and a page
navigation to an ineligible in-root document is FailedClosed **without** triggering `onLoss`
(no loss counted), so a page cannot close its own window by navigating to an in-root
document; page navigations to `about:srcdoc`, an allowlisted remote document or an error
page still apply `onLoss` (§4.5, §4.6) and can exhaust the three recoveries — a stated
residual for the owner (§10 B3). Each window's entry
resources are #1192's to derive, and no generated key holds them yet (§4.8 **Output decisions**, §10 B10.1). Same-document history/hash changes (`SourceChanged` with `IsNewDocument == FALSE`)
keep the epoch; the per-call Source rule (§4.4 step 3) then checks only the scheme and the
tuple origin (`https`) or the empty host and in-root path (`file:`).
A document loaded with `NavigateToString` can never satisfy this rule (its `Source` is
`about:blank`), so route D **requires** the loading-path change in §4.6a.

| WebView2 event | #1192 transition | Host action |
| --- | --- | --- |
| Scripts registered, controller created | Unbound(0) | Nothing admitted; a `bind` here is an early `bind`: refused with zero buffered work, zero nonce and zero authority, never held for the later `ContentLoading` (§4.4, AC29 (d)) |
| `NavigationStarting` (top-level, each redirect hop) | +0 | Rule A″ (§4.6): off-allowlist → `Cancel`, the live document and its IPC survive; record allowed `NavigationId`; allowed or cancelled, add it to the outbound in-flight hold's pending set (§4.4); never post an epoch here |
| `ContentLoading`, rule satisfied | +1 (checked; `MAX` → Exhausted) | Revoke; mint 128-bit nonce; **post nothing**; start the startup deadline (§4.4). No grant, role readiness or ledger reset is inferred from `ContentLoading` alone. The document's first verified `bind` is answered once with its `bound` (§4.3, AC29) |
| `ContentLoading`, rule not satisfied (error page, remote allowlisted document, unknown `NavigationId`; under B3's fallback, a non-entry in-root document) | +1 then FailedClosed | Revoke; no epoch; apply `onLoss`, except for a page navigation to an in-root document under B3's fallback or to an in-root target W3 refused (`403`, `404`, `413`, `503`; AC25 (f)/(h)), and for a Host attempt W3 refused for capacity (`413`, `503`): it fails to its caller typed, is never re-issued and consumes no recovery, because a `503` is transient and a page can influence it (W3 §4.5, B7 (xi); AC25 (i)) |
| `document.open()`/`write` in the application document (E5 g: 5/5 replaced, no `NavigationStarting`, no `ContentLoading`) | +0 | **Host-unvetoable limit #2.** Same document, same epoch, same authority; the page blanked itself. Electron's `will-navigate` cannot see it either. No Host action; recorded in the report |
| Hash / `pushState` / cancelled provisional navigation | +0 | Keep nonce and work (AC16) |
| `NavigationCompleted(IsSuccess == TRUE)` for a pending navigation with no `ContentLoading`, unless at least one `SourceChanged(IsNewDocument == FALSE)` and no `SourceChanged(IsNewDocument == TRUE)` is attributed to it (§4.4 Attribution) (e.g. a back/forward-cache restore, if WebView2 raises no `ContentLoading` for it — UNKNOWN on 156 — or a same-URL restore that raises no `SourceChanged`) | +1 then FailedClosed | Treat as a document change: revoke; release nothing held; apply `onLoss` (AC24 cases 5, 7, 8). The same-document case releases the held posts once the pending set is empty (AC24 case 6) |
| `ProcessFailed(RENDER_PROCESS_EXITED)` (main frame) | +1 then FailedClosed | Empty the pending set; revoke; discard held posts (reservations released); apply `onLoss` on the surviving control through the trusted Host load row below (AC24 case 11, AC28 (a)). Microsoft ([process-related events](https://learn.microsoft.com/microsoft-edge/webview2/concepts/process-related-events#handle-process-crashes)): "If the main frame is impacted (`RenderProcessExited`), you can use the `Reload` API to reload content in your controls. Alternatively, you can `Close` and recreate the WebView2 controls." Whether a `Navigate` to the entry recovers the control as `Reload` does is AC28 (a)'s to show, not that text's; for `file:` the trusted load is W3's header navigation, never `Reload()`, and if it does not recover the control this row is revised before T2 merges. The same page says "The content in impacted frames (main or subframe) is replaced with an error page"; whether that raises `NavigationStarting`/`ContentLoading`, and in which order against the trusted load, is UNKNOWN. A `ContentLoading` for that error page mints nothing (no allowed `NavigationId`; `IsErrorPage`), but the "rule not satisfied" row would apply `onLoss` a second time: AC28 (a) records the sequence, and a second `onLoss` for one exit blocks T2's merge until this row is revised; it is not an accepted divergence |
| `ProcessFailed(BROWSER_PROCESS_EXITED)` (r10, 0monish 4427055014) | +1 then terminal, for every window of that browser | Empty every pending set; revoke every epoch; discard every held post (reservations released); **no** `onLoss`, and no `Navigate`, `Reload` or other engine call on any closed controller. Microsoft (same page): "All associated WebView2 controls will be closed and your application must handle recovery from this failure. The WebView2 controls need to be recreated." The session ends through W2's `AbnormalExit` terminal, not a second one: under #1280 r16 D8 (`be9e9e56`) this `ProcessFailed`, for the bound browser instance, latches `AbnormalExit` at once (its handler queues an abnormal receipt that the loop's next `poll` latches) and no rebind is allowed after it, so the end does not wait for `BrowserProcessExited`, whose order relative to `ProcessFailed` is not guaranteed. If that receipt comes first it latches `AbnormalExit` as on main and the later `ProcessFailed` changes nothing, so either order ends the session once with nothing delivered (§10 Q13; AC24 cases 14–15, AC28 (b)) |
| Other `ProcessFailed` kinds | +0 | No action |
| A navigation pending for `NAV_TERMINAL_BOUND` (§4.4 rule 2 (ii)) | +1 then FailedClosed | `Stop()`; empty the pending set; revoke; discard held posts (reservations released); **no** `onLoss`; keep the expired `NavigationId` for a late `ContentLoading` (AC24 cases 10, 12, 13) |
| Trusted Host load (`onLoss: reload-entry`) | +1 before the engine call (the window's entry is always admissible for Host attempts once W3's rule 1 attributes them, rule A″; W3's unproven mode refuses every Host `file:` attempt at +0, W3 B18) | Revoke, then navigate to the entry (for `file:`, W3's header navigation `NavigateWithWebResourceRequest`, never `Reload()`); bounded to **3 automatic recoveries per window lifetime**, then close with a typed error. A recovery W3 refuses, refuses for capacity (`413`, `503`) or cannot attribute fails typed, is never re-issued and does not count toward the three (W3 §4.6 rule 1, B7 (vii), (xi)); the document stays FailedClosed |
| App `loadURL`/reload (a #459 Host attempt) | allowlist pre-check, then +1 before the engine call | The window's entry, whatever its query, is always admissible once W3's rule 1 attributes the attempt; any other off-allowlist target is a typed refusal to the caller at +0 and the live document is untouched; a `file:` `reload()` is a typed refusal until W3 Q22 (c). The +1 commits before a fallible call on purpose: if the attempt fails or is cancelled the old document stays revoked and FailedClosed, with no rollback, and a new trusted load is required (#1192 §4.2, `cd30f997` `docs/specs/gh542-native-document-dual-world-binding.md:112`) |
| Bun role restart | +0 | Keep document and nonce; revoke old correlations. At `route-state: retired`, or at the successor's `ready` if that was lost (§4.3), the bridge settles the old role's pending `send` and floor `invoke` locally as outcome-unknown, with no replay and no refund; sends resume only at the successor's `route-state: ready`, which #540 §4.9 allows only after the old role quiesces (§4.3, AC27) |
| Destroy | terminal | Revoke; numeric id never reused |

Every row above that changes the generation or ends the view updates the final admission fence
synchronously, before it reports retirement, and so does the Bun role row's retirement (§4.4).

**W2's empty document (UNKNOWN).** W2 lists an "empty initial document" in the managed build (D4,
`docs/specs/gh1188-windows-window-adapter.md:1040`; "registry windows here load an empty document",
`:55`), and W3 reads a compat window as having no Host-navigated first document (#1311 `17bc89fb`
A19). Neither says whether that step raises `NavigationStarting` or `ContentLoading`. If it does, the
"rule not satisfied" row would FailClose a window and apply `onLoss` before the application's first
`loadURL`. T2's receipt records the event sequence of a compat window's build; an `onLoss` count above
0 there blocks T2's merge until this table is revised, and is not an accepted divergence. *Owner:* W2's
owner with the W1 implementer. *First action:* name the call D4 makes. *Check:* that receipt.

One generation source (#1192 N16): the Windows backend supplies this checked generation to
**both** the media guard principal (today `0`, arch 03 §4.3) and channel queries; T2 changes
the media principal construction accordingly with the KEL-102 owner.

### 4.6 Navigation policy (manifest-declared, Host-enforced; separate from eligibility)

```jsonc
{
  "$keldWindowChannelGrants": 1,
  "windows": {
    "<w>": {                                         // a label (r17); sites[] binds it, §4.8
      "channels": ["el:rendererReq"],              // generated (AC13)
      "preload": {                                  // developer-declared, same trust as this file
        "digest": "sha256:…",                      // SHA-256 of the preload bytes (AC14)
        "verdict": {                                // recorded by keld migrate; Host reads it
          "digest": "sha256:…",                    // must equal preload.digest (AC19 case vi)
          "mainDigest": "sha256:…",                // main-code input set (§4.8 rule 3, AC32)
          "classifier": "<keld migrate version>",   // release builds re-run it and compare
          "reachableSinks": ["el:rendererReq"],    // literal sinks reachable from exposures; never a wildcard
          "flags": [                                // §4.8 rule 2: (a) outbound, (b) inbound, (c) argv, (d) indeterminate
            { "at": "preload.js:96-100", "kind": "page-input-branch" },
            { "at": "preload.js:77-85", "kind": "inbound-filter" }
          ]
        },
        "attestation": {                            // required iff verdict.flags is non-empty (AC19)
          "digest": "sha256:…",                    // must equal preload.digest
          "mainDigest": "sha256:…",                // must equal verdict.mainDigest (AC32)
          "sites": [                                // must cover every flag
            { "at": "preload.js:96-100", "why": "removes a function value that cannot cross IPC" },
            { "at": "preload.js:77-85", "why": "drops events only for paths the page never registered" }
          ],
          "acknowledgedBy": "<developer>"           // developer acknowledgement; conveys no authority
        }
      },
      "web": {
        "csp": "default",                           // NOT WRITTEN on Windows until a reader exists (§4.8)
        "navigation": {
          "allow": ["in-root:**", "https://app.example/**"], // rule A″ file: forms (#541, W3 B12); others: arch 03 §2 scopes
          "onLoss": "reload-entry"                  // or "close"
        }
      }
    }
  }
}
```

- **Navigation rule: W3 #1185 rule A″.** The verbatim rule is owned by #1185 (W3 spec, PR
  #1311 at `1db53482`, r14, open draft, §4.6). W1 binds to its substance; targets are split by
  **who chose them**:
  1. **Page-initiated** top-level navigation proceeds iff the target matches the window's
     `web.navigation.allow`. The allowlist governs **every** page-initiated target, in-root
     `file:` included; in-root membership is **necessary, not sufficient**, and a parser
     failure is off-allowlist. Until W3's Q27 passes (B19), every page-initiated `file:`
     target is off-allowlist whatever the form (W3 §4.6 rule 2): in-root page-to-page
     navigation is cancelled at +0, with no loss and no `onLoss`.
  2. The query is part of page-initiated matching; the fragment is ignored. The `file:` allow
     forms are `none` (no page-initiated `file:` navigation; what a veto-all or unreadable
     `will-navigate` listener derives), a literal in-root component path carrying the query
     constraint of the predicate it was lifted from (an exact query, or no query; under B3's
     fallback W3's rule 5 emits declared entries with a third value, any query), and
     `in-root:**` (every in-root regular file, any query; what the absence of a listener
     derives — conditional on W1's eligibility proposal, §4.5 and §10 B3).
  3. Path components are compared with keld-guard's **one component equality** (§2), which
     W3's allow forms, attribution and W1's eligibility all use; never by spelling. The query
     is compared **byte-exact** on the raw serialized query (the bytes after `?` and before
     `#`, no decoding and no case folding; an empty query `p.html?` differs from no query
     `p.html`, as W3's `Option<String>` does), as W3 §4.6 requires; it never forms document
     identity. A literal lifted from `p.html?mode=a` does not admit `p.html?mode=A`.
  4. The decision is taken on the original `NavigationStarting`, before any generation
     change: off-allowlist → `Cancel`, generation +0, the live document and its IPC survive;
     on-allowlist → proceed, generation +1 only at commit.
  5. `will-navigate` is a notification only; `preventDefault()` is not consulted. The Host
     never replays a page navigation.
  6. **Host attempts** — the first document of a compat window (the application's own
     `loadURL`, #459; W3 r4 withdrew the boot seal, still absent at `1db53482` (W3 A19), and
     `navigate_initial` remains only for
     schema-1 renderer boots), an `onLoss` reload, and the application's `loadURL`/`reload` —
     to the window's entry components are always admissible, whatever the query, once W3's
     rule 1 attributes the event to that attempt by causal proof (its header-proven mode: every
     Host `file:` attempt is a `NavigateWithWebResourceRequest` carrying a Host nonce header; in
     its unproven mode W3 refuses every Host `file:` attempt at +0, W3 B18, Q22); any other
     Host target is checked against the same allowlist **before** its +1, and an
     off-allowlist Host attempt is a typed refusal at +0, never a revoked document. Redirect
     hops of an admitted Host attempt are checked too; a cancelled hop fails that attempt
     closed (#1192), a stated divergence, not an exemption.

  W1 applies it as follows. The one `NavigationStarting` handler and its `SetCancel` decision
  are W3's (W3 A10; W1 adds its pending-set and generation bookkeeping inside it, §4.10). The
  window's allowlist is `windows.<w>.web.navigation.allow`, `<w>` being the Host's immutable
  binding: keld-core resolves it once at view creation and passes keld-wv W3 T4's one immutable
  per-view policy value, and a view with no bound policy matches nothing (W3 §4.6 rule 2; r17's
  creation site meets its "no URL, title or page input selects it", §4.8 **Window identity**, §10 Q2).
  The raw `NavigationStarting` `Uri` is dispatched on its scheme
  prefix by `keld_guard::url_scheme_is` (the parser's own R1 test; §4.4 URL owner): a `file:`
  target goes to `file_url_root_relative`, and the returned components and query are matched
  against the `file:` allow forms by W3's keld-guard navigation entrypoint (the forms and the
  entrypoint are W3 B12, #541 owner; here §10 B6); every other `Uri` is matched as the raw,
  Chromium-canonical string by the arch 03 §2 scope matcher. A `Uri` no allowlist entry
  matches is cancelled, including every `about:`/`data:`/`javascript:`/`blob:` URI in any
  letter case: no allowlist entry can name those authorities, so they never match, and no
  scheme list is hand-maintained. `IsUserInitiated` does not relax it. E5 ran the `about:`
  forms (including `ABOUT:BLANK`); `data:`, `blob:` and `javascript:` are not yet run on
  device (AC10). Each window's entry components are #1192's to derive, and no generated key holds
  them yet (§4.8 **Output decisions**, §10 B10.1).
- **W1 adds nothing to rule A″ and relaxes nothing in it.** A page-initiated navigation is +0
  until its `ContentLoading` (+1 at commit). W1 adds no "+1 before the engine call" load
  other than the bounded `onLoss: reload-entry` recovery (§4.5), a Host attempt to the
  window's entry, which is always admissible once attributed and otherwise refused by W3, never
  by W1. An app-issued
  `loadURL` is a #459 Host attempt under #1192's trusted-load row, admitted or pre-checked
  by item 6, never a replay. This answers W3's B4 and B7 (iv) for W1; §4.5 and §10 B5 answer
  its B7 (vi)–(viii) (#1311 `1db53482`), and §4.5 with AC25 (i) its B7 (xi) (W3 r17).
- **Navigation membership is not eligibility.** Rule A″ decides whether a navigation
  proceeds; §4.5 decides whether its document gets an epoch, and §4.3 whether it gets the
  app preload. Equivalent spellings of one in-root file are one identity under the one
  component equality, so all three decisions treat them alike. Navigation permission is not
  channel permission.
- Allowed non-application documents (remote content) get **no epoch and `channels: []`**
  (arch 03 §4.3); navigation permission is not channel permission.
- `FrameNavigationStarting` is not cancelled; frames are governed by CSP (§4.7).
- `AdditionalBrowserArguments` stays empty and the runtime's cancellable-`about:` behaviour is
  never disabled (AC11). `NewWindowRequested` stays deny-all (AC12).
- **Host-unvetoable limits (recorded, not handled by a veto):** top-level `about:srcdoc`
  commits an error page despite `Cancel` (E5 b, 5/5; its `Source` is `about:srcdoc`; rule §4.5
  leaves it FailedClosed with `channels: []`; `onLoss` recovers, bounded to 3); and
  `document.open()` replaces the document's content with no navigation event (E5 g, 5/5; no
  Host action, §4.5).
- A preload's own veto (e.g. a `navigation` listener with `preventDefault()` on `about:`) is
  recognised by `keld migrate` as redundant with this policy and not relied on.

### 4.6a Loading-path requirement (not optional)

Today the Windows host loads the application renderer with `NavigateToString`
(`app_session.rs:3653` → `mod.rs:3654`). The source probe shows that such a document reports
`Source = about:blank` and `location.origin = "null"` — the same `Source` as an `about:blank`
a page or attacker reaches (E5 trigger a control). The Host therefore **cannot** tell the
application document from a replacement, and no epoch may be minted for it. Route D
**requires** the application document to be loaded from a Host-identifiable URL:

- either the exact `file://` URL of the entry file under the KEL-102-verified package root —
  the probe shows `Source` carries the full path. Identity is decided once at commit by that
  verified path (§4.5); the per-call Source rule then requires scheme `file`, an empty host
  and a path that keld-guard's one `file:` URL parser places inside the verified package root
  (§4.4 step 3). Origins are never compared for `file:`: they are opaque. Whether that path
  is safe as identity depends on the path verification (B6), not on the stamp;
- or a Keld-owned virtual host mapped to the verified package root (`DENY_CORS`): identity is
  the verified entry path at commit, and the per-call rule is the tuple-origin check.

The choice is owned by W3 #1185 (file-origin navigation/containment) together with
#1192/KEL-102 (resource identity). W3's spec (PR #1311 at `1db53482`, r14,
open draft; a virtual host is one of its non-goals, §1) proposes the exact `file://` load and the keld-guard parser named above;
until it is approved both options stay open here. T2 carries the `NavTarget::Html` →
verified-URL change
for compat windows once that decision is recorded. Until then AC18 is the standing proof
that the current path is refused.

### 4.7 Frames rule

Same-origin iframes reach `top.<exposed key>` and `top.keld.invoke`; their calls arrive on the
top-level event with the top document's `Source` and nonce and are indistinguishable from the
application (admitted; Electron behaves the same; stated in the report). A same-origin
iframe's **own** `chrome.webview.postMessage` routes to `Frame2`, which is not registered
(AC03). Cross-origin frames cannot reach the top realm (`SecurityError`, E2); for a `file:`
application an in-root iframe is INFERRED to be one too, because Chromium gives `file:`
documents opaque origins, so it reaches neither `top.<key>` nor `top.keld.invoke` (AC03's
receipt records it). Framing is
governed only by CSP (`frame-src`, `frame-ancestors`): `windows.<w>.web.csp` names the profile, which has
no Windows reader yet (§4.8 **Output decisions**), so until one exists only W3's Host baseline can apply.

### 4.8 `keld migrate`: window mapping, classifier, grants

**Output contract (r15, 0monish 4431715705).** Approved GH-497 owns what `keld migrate` may write,
and this spec adds no file to that set. Default `keld migrate` only inspects and reports; a file
changes only under `--write`, with a preimage and rollback (#1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:25-26`), so
"writes" and "re-run" below mean `--write`. The output set is `keld.config.ts`,
`keld.permissions.jsonc` and `package.json` (`:50-62`; architecture 04 §2 at `2044f22e`), plus one
approved reversible removal, a root `tsconfig.json` `compilerOptions.paths.electron` if present (`:73`). `keld.build.ts`,
`keld.compat.ts`, a Bun `bunfig.toml` alias and tsconfig/jsconfig Electron mappings are **not
generated** (M10, `:34`, `:73`), and nothing in this spec reads one. The map's one `windows.<w>` row is
`channels` (`:58`). `$keldWindowChannelGrants`, `windows.<w>.preload` and `windows.<w>.web` are not in
it, so T5 cannot write them until §10 B10 clears: every sentence below that has `keld migrate` write
one states T5's target under that amendment, not a permitted first-proof output. **Output decisions**,
below, gives each key its row.

**Window mapping.** Each `new BrowserWindow(opts)` expression in the main process whose position
`keld migrate` can prove statically is a **site**, and each site maps to at most one `windows.<w>`
entry. `keld migrate` declares the `electron` package dependency, the sole resolver (#1172 `2044f22e`
`docs/specs/gh497-first-proof-migration-output.md:33,60`), and does not rewrite application source, so
the Host must recognise the site from what it receives at run time.

**Window identity (r17; [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 1; W1's PROPOSAL, which the GH-541/GH-1191, GH-531 (F02-T4), GH-497, KEL-19 and W3 owners must record before T2a, §10 Q2).**
The review rejects r16's selector: "Do **not** approve `w = "t:" + title` as an authority selector merely
because the Host computes it." A title Bun main derives from page input lets that page indirectly select
another entry's grants or navigation policy, against #541's binding "from trusted configuration" (#541
`d7d6c62f` `docs/specs/gh541-channel-grants-navigation.md:122`) and W3 rule 2's "no URL, title or page
input selects it" (#1311 `17bc89fb` `docs/specs/gh1185-windows-file-origin.md:1551@17bc89fb1b43c32ec401f78e23c7a7c269f5b3ad`), and an
authenticated `Create` sender does not prove that its particular selector is trusted. The review's
requirement: "resolve one immutable, reviewed, creation-site/configured window identity at Host
creation; bind it to the WebView lifetime; never select grants from renderer/page-derived title, URL or
a mutable runtime title", and "For any site without provable trusted mapping, emit **UNRESOLVED**, bind
**no entry/zero grants**". A title stays display metadata. **Until the owners record the proposal below,
every route-D site is UNRESOLVED: no entry, zero grants, no preload and W3's fail-closed navigation
policy, with no fallback to another key** (§3 condition 6).

The proposal: the identity is the **creation site**, the source position of the `new BrowserWindow`
expression in Bun main.

1. **Capture (facade, T4b).** The `BrowserWindow` constructor captures its site synchronously, once, with
   a saved `Error.captureStackTrace`, forcing `Error.stackTraceLimit` and `Error.prepareStackTrace` around
   that capture and cutting the trace at its own constructor, so an application that set
   `stackTraceLimit = 0` or replaced `prepareStackTrace` cannot change it. For a subclass the site is
   the frame that constructed `new.target`, the `new MyWindow(…)` expression, not the `super()` call,
   because that expression is the one `keld migrate`'s census sees (W1 r17 local probe: the `super()`
   frame read `13:5`, the `new.target` frame `21:11`), and because a subclass with no constructor of its
   own has a synthetic `super()` frame that names no file (W1 r17r probe: `1:23@[source:3]`, where the
   `new.target` frame reads the `new` expression's `7:5`). A construction that is not a census `new`
   expression is UNRESOLVED either way: `Reflect.construct` with a foreign `newTarget` has no such frame
   and no site, and a plain `Reflect.construct(BrowserWindow, …)` reports the position of that call, which
   no census site holds (r17r: `NOSITE` and `11:5`; r17's chalA run `28:15`). `eval` or `new Function` with a `sourceURL` can
   forge a site; Bun main can already pass any options it likes, so this adds no reach.
2. **Wire.** `Create` carries one `site` string: the file path exactly as Bun reports it, line and column.
   That path is absolute (W1 r17r probe, Bun 1.4.4: an OS path, not a `file:` URL, for `.cjs`, `.mjs`, a
   `type: module` `.js` and `.ts` alike). The facade derives nothing from it: the Host's `preload_rel` makes
   it root-relative (item 3), because a relative path fails closed there and a root-relative computation in
   TypeScript would be a second owner of the path rule. No
   `webPreferences` field crosses the wire, which meets GH-531 criterion 40's sentence
   (`docs/specs/gh531-window-registry-close-state-machine.md:445-448`). The field still needs a GH-531
   F02-T4 amendment: its name, a length bound (only `MAX_FRAME_LEN`, 16 MiB, bounds it at the pin,
   `crates/keld-ipc/src/lib.rs:113`, while a Windows path can reach 32,767 UTF-16 units), a golden
   vector, the end of `WindowRequest`'s `Copy` (`crates/keld-ipc/src/window.rs:115-127`) and the adoption
   comparison of criterion 46 (below).
3. **Host.** The Host takes the file through `keld_guard::preload_rel`'s path rule (below): the root's
   components compared with keld-guard's one component equality, the rest kept as exact bytes. A
   relative path, one outside the admitted root, and one that is not a census file holding a row (for
   example a name an inline source map produced) have no row and fail closed. The Host looks the site up
   in `windows.<w>.sites[]` (grammar and reader #541/#1191, inside #541's 64 KiB manifest, `d7d6c62f`
   `:119`). Each row also carries the containing main file's **per-file** SHA-256, which the Host
   verifies at `Create` by reading that file through W3's opener. It is not `mainDigest`: that digest
   covers every input, so any edit would invalidate every row, and the Host cannot recompute it (rule 3
   below). Nor is it GH-497 M15, which is launch-wide installed-graph admission (#1172 `2044f22e`
   `docs/specs/gh497-first-proof-migration-output.md:39,79`), not a row binding. Residual: the Host
   hashes the bytes on disk, not the bytes Bun evaluated (UNKNOWN on a strict profile). For a main Bun runs
   through a linked or external source map they differ (FACT, W1 r17r probe: the site names the map's original
   file at `2:8`, and the bundle itself at `49:10` once the map is gone), so a stale bundle or map selects a row
   whose code the bundle does not hold; that is drift in main, not page input, and T2's receipt records it.
4. **Preload.** The Host loads the **row's** configured preload through W3's opener at its `rel` and
   verifies its digest (**Collisions**, AC14). A preload path the application computes or overrides at
   run time is ignored (divergence 13), and `keld migrate` reports each site whose options can override it.
5. **Outcome.** An unknown site, a per-file digest mismatch, no row, or a site listed in more than one
   row is UNRESOLVED: zero grants and no fallback. A bound row is immutable for the WebView's life. The lookup,
   the per-file digest check and the row preload's read and digest check all finish while the Host handles
   `Create`, before it builds the WebView, registers the document-created script or issues the first
   navigation, and before Guard, the navigation policy or `onLoss` reads any field of the row; a view whose
   binding failed carries UNRESOLVED from its creation, which W3's per-view default matches to nothing (§4.6).
6. **Coordinates.** Lines split at every ECMAScript line terminator (LF, CR, CRLF, U+2028, U+2029);
   columns count UTF-16 code units from 1; a BOM is excluded; a tab is one unit; the position is the `new`
   token's. Bun's (JavaScriptCore's) column semantics across Bun versions are UNKNOWN, so a pinned
   vector set is a **Bun-upgrade gate** (AC13): `2:8` and `4:17` in LF, CRLF and CR files; `3:13`, `5:12`
   and `6:8` in a file with U+2028; `1:78` on a BOM file's first line; `2:23` after an `é`, `3:24` after an
   emoji (two code units), `4:24` after a CJK character, `5:23` after tabs; `11:67` in TypeScript after a
   typed prefix; and a `new` split from its callee or its arguments across lines keeps the `new` token's line and column
   (W1 r17r probe: `2:12` and `5:12`, as for `new (BrowserWindow)(…)`, a member callee and a call with no arguments). These are the convention's values. W1 r17r re-ran the vector files on Bun 1.4.4 (Windows x64)
   and observed each one, after correcting the BOM vector, which r17's generator had computed as `1:79` by
   counting the BOM. Neither run is published, and T2's receipt republishes the probe with the observed
   values. The gate also pins the file string's form (item 2), so a Bun that reported Node's ES-module URL
   form fails the gate instead of failing every site closed unnoticed.
7. **`keld migrate`.** It proves each site's coordinates statically from the AST and executes nothing,
   under `--write` too (GH-497 M01, #1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:25,81,91`; the reply: "Do
   not weaken M01 or treat `--write` as permission to run arbitrary config code"). A row's preload path is
   provable only under §10 B10.2's two conditions (a syntax the analyzer proves without executing, and
   agreement with the run-time root, a T2 receipt item). The syntax covers the path expression (B10.2's S1
   and S2) and its tie to the site: W1 proposes only an expression written as the `webPreferences.preload`
   property of an object literal that is the site's own first argument, so a preload that reaches its site
   through a variable, a spread, `Object.assign` or a call is not provable (r17r); a bare relative literal has no run-time base
   both callers share, and Electron asks for "the absolute file path to the script" (`v44.2.0`
   `docs/api/structures/web-preferences.md`). A site whose preload path is not provable has no row and
   reads **UNRESOLVED / NOT WRITTEN**: the report gives its file, line and responsible owner, in M11's
   dropped-input shape. After a source edit `keld migrate` never guesses a re-map: a changed site set gets
   `channels: []` until it is reviewed, a rule GH-497 must record (§10 B10). KEL-19's census holds every
   file that holds a site (§10 Q15). How the Rust CLI reads JavaScript and TypeScript is GH-497 T1's
   analyzer: GH-497 reuses "the current exported-root config scanner" (`:91`) and names no parser, and
   `keld-cli` has no AST crate at `457a9c3b`, so a parser, if T1 needs one, is a dependency gate (§8).
8. **Bundled mains.** A main that Bun runs without a source map it can consume has no census site and
   is UNRESOLVED for every application (W1 r17 local probe: `bun build` with no map, minified, or
   `--compile` gave sites that matched no source; `--sourcemap=linked` or `external` gave the original
   file; an inline map gave the wrong file). The pinned draw.io ships unbundled source (FACT at
   `2edf9fb9`, r17r: `electron-builder-win.json` blob `f724fa9d` sets `asar: true` and `files` `**/*` minus listed
   exclusions, `!**/*.map` among them; `package.json` blob `95a7e931` names `main` `src/main/electron.js` and no bundler
   among its scripts or devDependencies; the Windows release workflow, `.github/workflows/electron-builder-win.yml`
   blob `29e53847`, runs `npm ci`, `npm run sync` and `electron-builder` with no bundling step). `app.asar` is
   Electron's archive, which Bun does not read, so what Bun runs is Keld's staged copy; that it is the same
   unbundled file is INFERRED from GH-497 M17's original path semantics (`:41`). So it is unaffected.

**Path rule.** `rel` has one owner, `keld_guard::preload_rel(root, path)`, a pure function `keld migrate`
and the Host both call for a site's file and for a row's preload, so neither derives it. It treats `\`
as `/`, because a `__dirname` template like the pinned draw.io's and `path.join` give different
separators on Windows (INFERRED from `__dirname`'s form), drops `.` and empty segments, resolves `..`
lexically, and compares the root's components with keld-guard's one component equality on Windows and
by bytes elsewhere; the rest keeps its exact bytes, with no case fold or decoding, so a wrong-case import,
whose reported path keeps the requested case (W1 r17 local probe), matches no row. A relative path, or one
that leaves the root, has none. So has a different spelling of the root (a short name, a `\\?\` prefix),
which reads as outside and fails closed; the probe saw an 8.3, `\\?\` or junction spelling resolve to the
long true-case real path, and whether Bun's `__dirname` matches W3's final long spelling on the device is
T2's receipt. A layout that moves a file relative to the root changes its `rel` and fails closed; GH-497
M17 already requires original path semantics.

**Trust, atom by atom (security decomposition).** *Identity:* a site selects a manifest row and mints
no principal; `Principal::Webview` stays Host-minted. *Authentication:* `Create` arrives on the
authenticated app link, as today, and the per-file digest ties the row to the reviewed main file.
*Authorization:* Guard decides from the row's grants. *OS containment:* untouched; the Host reads files
only through W3's opener. *Lifecycle:* the row is bound once at `Create` for the view's life, and an
adopting `Create` compares it (below). *Evidence:* AC13 and AC14; the coordinate vectors are the
upgrade gate. A page reaches a site only through handlers the application wrote, which is ordinary
Electron, not grant confusion; a site that serves several purposes grants their union, which any
selector that is not data has.

- **What `Create` carries.** FACT: `WindowRequest::Create` holds `width`, `height`, `x` and `y` only,
  and `WindowRequest` derives `Copy` as a whole (`crates/keld-ipc/src/window.rs:115-127` at
  `457a9c3b`), so `site` is a GH-531 wire change, and a `String` in an appended variant ends `Copy` for
  the enum (§8).
- **Who needs the row in JavaScript.** Nobody: the facade sends only the site, the Host opens the
  preload and decides the row, and the collision refusal is `keld migrate`'s.
- **Which crate.** FACT: `keld-cli` depends directly on `keld-guard`, and so does `keld-core`, where the
  Host handles `Create` (`app_session/window_router.rs:511`); `keld-guard` owns the manifest the rows
  live in. So `preload_rel` reaches both callers with no new edge.
- **Adoption.** FACT: a successor role's `Create` adopts a surviving window before it builds (GH-531
  criterion 46, `docs/specs/gh531-window-registry-close-state-machine.md:484-503`), and GH-531 T3 narrows
  that to a window "whose triaged renderer-authority options equal the request's; if none matches, it
  creates" (`:1596-1599`). DESIGN: the bound row is such an option. An adopting `Create` never binds:
  it adopts only a survivor whose bound row equals the one its site resolves to, and otherwise builds,
  so a successor's window cannot inherit another entry's grants by creation order. GH-531's owner
  confirms that reading (§8); T2a lands the comparison if GH-531 T3 has not.

| Option | Falsifier: the fact that decides it | Result |
| --- | --- | --- |
| r16: `w` from the run-time `title` (`t:`), else the preload path (`p:`) | A title Bun main derives from page input selects another entry's grants (review decision 1) | Rejected |
| (a) A Keld-only `keldWindow` literal in the options, with a (key, preload) pair check | Closes the computed-key hole with no drift, but needs an application source edit, which `keld migrate` does not make, so it cannot be the default; it changes the pinned draw.io corpus; and it keeps a `webPreferences` path on `Create` (criterion 40 review) | Parked in §10 Q2 as the explicit opt-in for bundled mains and applications willing to edit |
| The preload digest alone | Preload-less windows have no selector, and two windows sharing a preload cannot differ (r16's option F) | Rejected |
| A reviewed manual mapping alone | Not an identity mechanism: it still needs a run-time selector; a new file needs a GH-497 amendment (M10 enumerates outputs, `:34`) and a new key a B10.1 row | Rejected as the mechanism; a review can still fill rows |
| A function-name anchor | `.name` is configurable, so `Object.defineProperty` rewrites it (a plain assignment throws; W1 r17r probe, Bun 1.4.4), and an inline callback's is `""` | Rejected |
| r16's slug, a TypeScript copy of the rule, `--write` executing a key function (r16's options A, B, G) | Many-to-one; a mirrored rule, a defect under root `AGENTS.md`; the GH-497 owner refused execution | Rejected (r16) |
| **The creation site, with a per-file digest and the row's own preload** | Survives every atom above; costs a `site` field, a manifest grammar and a Bun-upgrade gate | **Proposed** |

Overturned by: #541 ruling that a code location is not "trusted configuration"; GH-531 refusing the
field; Bun's column semantics changing under the upgrade gate; or no owner pinning per-file digests.

**Entries and collisions (proposed r7; r17).** `keld migrate` gives sites that are equal in every
generated field (preload digest, verdict, channel grants, navigation allowlist and `onLoss`, and the window's
entry resource once #1192 names its source, **Output decisions**) one entry whose `sites[]`
lists each of them; sites that differ in any of those get separate entries. It never merges differing
sites and never lets a later site replace an earlier one: a source reorder would then move one site's
grants to another silently. The entry's name is a label `keld migrate` chooses, whose grammar is #541's;
it selects nothing at run time, where only a site does. A site that two rows list is ambiguous: a typed
`KELD-*` duplicate-site diagnostic naming both rows, and no configuration written. At run time a site with
no row gets no channel grants, no preload and no navigation policy, so every page-initiated target is
cancelled (default-deny, typed diagnostic; #1191 AC1: a missing window conveys zero incoming channel
authority). The Host never opens the raw path from `Create` (r17: `Create` carries no preload path at
all): on a strict profile Bun main has no ambient OS authority, and W3 keeps one opener for app-root input
(`open_regular_beneath`, W3 §4.3, AC04). The Host reads the row's preload through that opener under the
admitted root at `preload_rel`'s components and compares the bytes with the row's digest. A row whose
preload path has no `rel`, and a file the opener refuses or cannot find, are refused (AC14); a row that
declares no preload loads none, whatever the application passed; rule 3 bounds a wrong row's channel grants to those generated for the same
preload bytes; navigation, CSP and `onLoss` follow the bound row and are not digest-bound.

**Output decisions (r16, [#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045), B10.1).** A required artifact path does
not automatically become a writable key. These are W1's proposed rows until the GH-497 owner records
them; GH-497's own rule is that a missing implementation means BLOCKED (`:48`). No route-D key reads
WRITTEN today. A row with no live reader is not written: T5 reports it with its reason (AC43).

| Key or output | Meaning | Source file | Approved grammar; live reader | Owner | Test | GH-497 disposition today |
| --- | --- | --- | --- | --- | --- | --- |
| `$keldWindowChannelGrants` | Opt-in that makes `windows` permission-bearing | `keld.permissions.jsonc` | Proposed in #1191 AC1, not approved; no reader at `457a9c3b` (`keld-guard` ignores `windows`) | #541/#552 | AC13, #1191's tests | BLOCKED: no row, and the `channels` row needs it |
| `windows.<w>`, the entry name | Labels one entry; selects nothing at run time (r17) | `keld.permissions.jsonc` | #1191 AC1 sets no key grammar; no reader | #541/#1191 (§10 Q2) | AC13 | BLOCKED |
| `windows.<w>.sites[]` (r17, proposed) | The creation sites that bind this entry, each with its main file's per-file digest | `keld.permissions.jsonc` | None approved; proposed reader the Host's `site` lookup (§4.8 **Window identity**); none live | #541/#1191 for grammar; GH-497 for the re-map rule; KEL-19 for the census | AC13, AC14 | BLOCKED: no row, and §10 Q2's owners have not recorded the proposal |
| `windows.<w>.channels` | Exact `el:` grants | `keld.permissions.jsonc` | GH-497's own row (`:58`), BLOCKED there; no reader | #541, #552, #542 | M07, AC13, AC45 | BLOCKED, as GH-497 states |
| `windows.<w>.preload.digest` | SHA-256 of the admitted preload | `keld.permissions.jsonc` | None approved (§10 Q2); proposed reader T3's rule 3; none live | GH-484/GH-467 for preload semantics, #541 for schema | AC14 | BLOCKED |
| `windows.<w>.preload.verdict` | Recorded classifier result | `keld.permissions.jsonc` | None approved; proposed reader T3, recompute T5; none live | #541; KEL-17 for the classifier | AC19, AC32 | BLOCKED |
| `windows.<w>.preload.attestation` | Developer acknowledgement of flagged sites | `keld.permissions.jsonc` | None approved; proposed reader T3; none live | #541 | AC19, AC32 | BLOCKED |
| Window entry resource | The components a Host attempt may always load (§4.6 item 6, W3 rule A″) | No key today | None; W3 calls it "the window's generated entry resource in W1's window mapping" (#1311 `17bc89fb` §4.6), and that mapping writes none | #1192 for derivation | AC25 | BLOCKED: no row, no reader, and not in W1's ask on #497 |
| Preload path | Where the bytes are | The row's configured preload `rel` (r17); `Create` carries no path | Proposed reader the Host, through W3's opener; none live | GH-484/GH-467; #541 for the row field | AC14 | BLOCKED: part of the `sites[]` row, which no owner has recorded |
| Site list in the report | Which sites map to an entry, for review | Report (GH-497 M11) | None needed | GH-497 | AC13 | NOT WRITTEN as a key; printed in the report (the run-time list is `sites[]`, above) |
| `windows.<w>.reviewedChannels` (r17, proposed, §10 B11) | Independently reviewed exact literals rule 3 would admit | `keld.permissions.jsonc`, hand-authored | None approved; proposed reader T3's rule 3; none live | #541, #552 | T6 | NOT WRITTEN by `keld migrate` (M07); BLOCKED as a key until §10 B11 is recorded |
| `windows.<w>.web.csp` | CSP profile | `keld.permissions.jsonc` | Example in architecture 03 §2; no reader at `457a9c3b`; GH-473 plans a macOS reader; W3 calls it an existing key and specifies a Host baseline CSP, with no reader of it (#1311 `17bc89fb`), so W1 knows no Windows reader | #541, GH-473 | None on Windows | NOT WRITTEN on Windows until a reader exists |
| `windows.<w>.web.navigation.allow` | Rule A″ allowlist | `keld.permissions.jsonc` | W3 B12's forms, not approved; proposed reader W3 T4's per-view policy; none live | W3 #1185, #541 | AC10, W3 T6's fixtures | BLOCKED; W3 T6's writer needs this row |
| `windows.<w>.web.navigation.onLoss` | Document-loss recovery | `keld.permissions.jsonc` | None approved; proposed reader T2 (§4.5); none live | #541 | AC18, AC28 | BLOCKED |
| Web assets | The renderer's files on disk | Not a key | M17's delivery owners; W1 proposes no key | Boot and package owner, GH-499; GH-473 and GH-499 to confirm | AC46 | NOT WRITTEN: delivered, not configured |

**Classifier.** Exposure = function reachable from `contextBridge.exposeInMainWorld` or an
assignment to `window.*`/`globalThis.*`. **Main-IPC outbound sink** (r8, 0monish 4423598922) =
a method of the active renderer facade that is implemented and dispatches to main-process
`ipcMain`: today only `ipcRenderer.send` (#1154 `IpcRendererFacade` implements `send` plus
listener operations; `invoke` and `sendSync` are #1154 non-goals). `invoke`, `sendSync` and
`postMessage` become sinks only from the #1154 revision that implements each with a
main-bound dispatch. `sendToHost` addresses the embedding `<webview>` host page, not
`ipcMain` (Electron `v44.2.0` `lib/renderer/api/ipc-renderer.ts`; W1 excludes `<webview>`),
and `sendTo` does not exist in Electron `v44.2.0`; neither is ever main-bound. A reachable
call of an unsupported or non-main-bound method is a typed migration incompatibility in the
report and contributes **no** `el:` grant; the grant intersection below counts main-IPC
sinks only, by what the method dispatches to, not by its name.
**Dispatch kind (r9, 0monish 4425538678).** A sink reaches only the `ipcMain` registrations
of the kind it dispatches to (Electron `v44.2.0` `lib/browser/ipc-dispatch.ts`, commit `aa650d74`): `send` arrives in
the main process as `-ipc-message`, which emits the channel on the frame, WebContents and
`ipcMain` EventEmitters and so reaches `on`/`once` listeners only (L65–83, L72–77); `sendSync` (`-ipc-message-sync`, L126–154) and
`postMessage` (`-ipc-ports`, L160–180) do the same; `invoke` arrives as `-ipc-invoke`, which
looks the channel up only in `_invokeHandlers` (L85–124, L112–114), the map that
`ipcMain.handle`/`handleOnce` fill and `on`/`once` never touch (`lib/browser/ipc-main-impl.ts`
L6, L15–30). So `send` never reaches a `handle`-only channel and `invoke` never reaches an
`on`-only one. Registrations outside `ipcMain` — `WebFrameMain.ipc` and `WebContents.ipc`, which also
receive `send` (L72–77) and `invoke` (L100–112), and the `webContents.on('ipc-message')`
catch-all (L74) — are reported as unsupported on route D and get no grant; `keld migrate`
never ignores them silently. Inbound value = the payload
arguments (after `event`) of an `ipcRenderer.on/once` listener (and, once implemented, the
settled value of an `invoke` promise). Page input =
exposure parameters (including rest parameters and `arguments`) and values derived from them.

> **Gating = narrowing.** For some page input, or for some other state (preload-private
> state, `isTrusted`, a timer, a prior callback, any external input), the preload suppresses,
> refuses, restricts or rewrites what reaches a sink — which channel, which arguments, which
> values — or it keeps
> from the page some Host-delivered value it received. Under route D the page posts directly
> to every granted channel with any codec-valid arguments and reads every Host→renderer
> post (§4.2 divergences 2 and 4), so every such narrowing is lost. A transform that only
> changes **representation** without narrowing what the page can cause or see — for example
> removing a value that cannot cross the IPC boundary anyway — is **not** gating by definition.

A static analyzer generally **cannot prove** that a transform is representation-only (it
would have to know the value domain and the boundary's rejection rules on every path), and
it cannot see whether the main process reads an argument the preload omitted. That is why
rule 2 exists:

> **Rule 2 — the classifier is conservative.** `keld migrate` flags:
>
> - **(a)** every outbound sink call that is not **wholly page-controlled**. Wholly
>   page-controlled: the channel is a literal (its reach is governed by grants, below) or an
>   unmodified exposure parameter; the argument list after the channel is exactly the
>   exposure's remaining arguments, forwarded by identity (`(c, ...xs) => send(c, ...xs)`
>   or `arguments`); and **nothing stands between the exposure and the sink** (r13, 0monish
>   4429155170): the sink call is the only statement on the path, reached on every call. Any
>   other statement or call flags, because it can return or throw first: every conditional
>   (`if`, ternary, `&&`, `||`, `??`, `?.`, `switch`, a default parameter), `throw`, early
>   return, `try`/`catch`, loop, callback, timer, `await`, a second sink call, and a call the
>   analyzer does not follow into (a helper, a property read on page input, a built-in). So does
>   selective exposure: an exposure inside any of those or inside a function body, or after a
>   top-level `return` or `throw`. The one exception is a branch constant folding removes, as for
>   `process.contextIsolated`, the only proof of unconditional equivalence today. What a
>   condition depends on does not matter: page arguments,
>   preload-private state, `isTrusted`, a timer, a prior callback and external input all count,
>   because a raw same-epoch `send` skips the exposed function and every gate inside it.
>   Uncertain means flagged: the window then needs an attestation or stays at `channels: []`.
>   A sink with no path from any exposure (top-level preload code, a preload-only listener) is
>   not page-controlled either: it is flagged and adds no grant (**Grants**, below). Hence any
>   such statement, a page-input transform, a channel computed from page input
>   (`send('app:' + c, ...xs)`), any write, delete or mutating call on a page-input value or
>   anything reachable from it (`m.x = …`, `delete m.x`, `Object.assign(m, …)`,
>   `Object.defineProperty(m, …)`), a constant argument, an omitted or truncated
>   argument (`(c, x) => send(c, x)` drops trailing arguments), a reordered or overwritten
>   argument, and a preload-assigned field on a page-input object (`m.reqId = n++`) each
>   flag the call;
> - **(b)** every inbound value that does not reach a page-facing callback (or the
>   exposure's return value) unchanged and whole: consumed without forwarding
>   (`on('auth', (e, t) => { token = t; })`), filtered on any condition (the value itself,
>   private state, a timer, a prior callback: the same default as (a), with the listener
>   callback itself the one path element a pass-through needs), field-selected, transformed, or
>   truncated (`(e, a) => cb(a)` drops trailing payload arguments);
> - **(c)** every read of `process.argv` — by literal index, search, iteration, spread, or
>   escape of `process`/`process.argv` as a value;
> - **(d)** indeterminate code: dynamic `require`, `eval`/`Function`, computed member access
>   on `ipcRenderer`, aliasing the analyzer cannot resolve (including an aliased or computed
>   read of `process.contextIsolated`), an unresolvable preload path.
>
> A listener's `event` argument is not payload (under the facade it carries no authority),
> so dropping it is not (b). `process.contextIsolated` is constant-folded to `false` before
> reachable sinks are computed (§4.2 divergence 6, AC23), so F-O's branch is gone before the
> path rule runs.

Rejected narrower variants (recorded so they are not re-proposed without new evidence):

- *Count only page-input-dependent branches (r12).* Rejected (r13, 0monish 4429155170): a gate on
  private state (`if (unlocked) send('delete-all', ...xs)`) reads no parameter, so the site would
  pass as pass-through and be granted, and a raw same-epoch `send` would reach the handler that
  the exposed function withholds (AC31).
- *Flag a constant, omitted or truncated argument only when the main-process handler reads
  that position.* Rejected: (1) a later main-process change could make a dropped position live,
  and rule 3's `mainDigest` shows only that main code changed, not which position went live, so
  the flags would have to be recomputed by the analysis reason (2) rejects; (2) finding "the handler" is cross-module data flow
  through dynamic registration, wrappers, routers keyed on payload fields (draw.io's
  `rendererReq` switch), rest/`arguments`, defaults and destructuring, where a miss is a
  silent security false negative while a false positive costs one attestation line.
- *Bind each attestation to a slice of main-process code: the handlers it depends on.* Rejected
  (r13): proving that slice is the data flow the previous item rejects, and a miss is silent.
  The whole set's digest (rule 3) over-invalidates, and an over-invalidation costs a re-attestation.
- *Leave declared preloads out of `mainDigest` because each has its own digest (r13).* Rejected
  (r14, 0monish 4429800825): that digest binds a window to its own preload only, and main can
  import any of them, so a B-only edit could change a handler while A's digests all stay equal. The
  review's other option, proving that main cannot load a declared preload, is the cross-module
  data flow rejected above, and main has no enforced boundary that would hold it at run time.
- *Enforce the attested argument template at the Host→Bun boundary (r13, the alternative in
  0monish 4429155174).* Rejected: payload bytes are Host-opaque (#1190; #1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:195`: "Contents
  are opaque to Rust"), so a Host check needs a second value decoder in Rust, which #540 and #1190
  forbid. It would also cover arity only: the rule (a) transforms and preload-assigned fields, and
  the main-dependent claims of rules (b) and (c), stay attested. The Bun-side form is the
  parked item below; neither replaces rule 3's binding.
- *Flag only non-literal `process.argv` reads.* Rejected: argv content comes from the main
  process's `additionalArguments` and is page-visible under route D (§4.2 divergence 3); how
  the preload indexes it has no bearing on whether it is secret.
- *Argument templates enforced by the Bun-side `ipcMain` facade* (arity, constant and
  truncation checks on decoded arguments; they check argument shape, which `keld-guard` does
  not, so they would not duplicate it): parked for T0. They would mechanically restore the
  commonest narrowing classes, but they do not cover transforms, preload-assigned fields,
  inbound data or argv, and they need #1154/#1190/#541 sign-off and their own spec. For the
  pinned draw.io preload they would discharge only L111–114 and part of L102. **Decision
  trigger:** T5's corpus run (#496, #587) reports flags by class; if constant, omitted or
  truncated arguments are the only flag class for at least the share of preloads the #1154
  owner sets at T0, templates become a release blocker with their own spec.

Consequence, stated plainly: most real preloads declare fixed parameters or wrap a sink in a
condition, so most will be flagged under (a)/(b). For those applications the attestation, not the classifier, is the
load-bearing control (rule 3 residual risk).

Classifier falsifiers: a narrowing or data-holding preload MUST be flagged; a pure
pass-through MUST NOT be; a representation-only transform the analyzer cannot prove MUST be
flagged (conservative), never silently passed.

| Fixture | Content | Definition | Classifier |
| --- | --- | --- | --- |
| F-A | `request: (m, ...xs) => { if (ALLOWED.has(m.action)) send('req', m, ...xs); }` | narrowing (page-input branch) | flagged (a) |
| F-B | `sendMessage: (c, ...xs) => send(c, ...xs)` (page chooses the channel) | pass-through | not flagged |
| F-B1 | `doA: (...xs) => send('a', ...xs)` (fixed channel, all arguments forwarded) | pass-through | not flagged |
| F-B2 | `listen: (c, cb) => on(c, (e, ...v) => cb(...v))` | inbound pass-through | not flagged |
| F-C | `openFile: () => send('open-file')` | narrowing (omitted arguments) | flagged (a) |
| F-D | `save: (p, ...xs) => send('save', path.normalize(p), ...xs)` | narrowing (page-input transform) | flagged (a) |
| F-E | `require(name).send(...)` / `eval` | unknown | flagged (d) |
| F-F | `on('evt', (e, ...v) => { if (v[0].ok) cb(...v); })` | narrowing (inbound filter) | flagged (b) |
| F-G | `request: (m) => { m.reqId = n++; if (m.action == 'watchFile') { L[m.path] = m.listener; delete m.listener; } send('req', m); }` (the draw.io shape) | combined: preload-assigned field, a representation-only branch, truncation | flagged (a), three flags |
| F-G1 | `request: (m, ...xs) => { if (m.action == 'watchFile') { L[m.path] = m.listener; delete m.listener; } send('req', m, ...xs); }` | representation-only by the definition (see below), not provable | flagged (a) (conservative) |
| F-H | `getConfig: (...xs) => send('read-config', 'config.json', ...xs)` | narrowing (constant argument) | flagged (a) |
| F-I | `save: (m, ...xs) => { m.user = USER; send('save', m, ...xs); }` | narrowing (write on page input: preload-assigned field) | flagged (a) |
| F-J | `sendMessage: (c, x) => send(c, x)` | narrowing (truncated trailing arguments) | flagged (a) |
| F-K | `on('auth', (e, ...v) => { token = v; })` | data held (consume without forward) | flagged (b) |
| F-L | `onUser: (cb) => on('user', (e, ...v) => cb(v[0].name))` | data held (inbound payload field-selected) | flagged (b) |
| F-M | `const mode = process.argv[1];` | argv read (literal index) | flagged (c) |
| F-N | `const tok = process.argv.find((a) => a.startsWith('--token='));` | argv read (search) | flagged (c) |
| F-P | `prefixed: (c, ...xs) => send('app:' + c, ...xs)` | narrowing (channel computed from page input) | flagged (a); UNENUMERABLE, adds no sink and no grant (§10 B10.3) |
| F-Q | `save: (m, ...xs) => { delete m.extra; send('save', m, ...xs); }` | narrowing (delete on page input) | flagged (a) |
| F-R | `deleteAll: (...xs) => { if (unlocked) send('delete-all', ...xs); }`, with `button.addEventListener('click', (e) => { if (e.isTrusted) unlocked = true; })` | narrowing (private-state branch; no page-input data flow) | flagged (a) (AC31) |
| F-S | `ping: (...xs) => { if (locked) return; send('ping', ...xs); }` | narrowing (early return on private state) | flagged (a) |
| F-T | `later: (...xs) => { setTimeout(() => send('later', ...xs), 0); }` | timer on the path; equivalence not proved | flagged (a) (conservative) |
| F-U | `safe: (...xs) => { try { send('safe', ...xs); } catch (err) { log(err); } }` | `try`/`catch` on the path; equivalence not proved | flagged (a) (conservative) |
| F-V | `thrice: (...xs) => { for (let i = 0; i < 3; i++) send('thrice', ...xs); }` | loop on the path | flagged (a) (conservative) |
| F-W | `if (featureOn) contextBridge.exposeInMainWorld('api', { gated: (...xs) => send('gated', ...xs) });` | selective exposure | flagged (a) |
| F-X | `on('evt', (e, ...v) => { if (unlocked) cb(...v); })` | narrowing (inbound filter on private state) | flagged (b) |
| F-Y | `checked: (...xs) => { ready(() => send('checked', ...xs)); }` | callback on the path; equivalence not proved | flagged (a) (conservative) |
| F-Z | `maybe: (...xs) => { unlocked && send('maybe', ...xs); }` | narrowing (expression condition on private state) | flagged (a) |
| F-Z1 | `guarded: (...xs) => { check(); send('guarded', ...xs); }`, with `const check = () => { if (locked) throw Error('locked'); };` | narrowing (a helper on the path throws first) | flagged (a) |
| F-Z2 | `pair: (...xs) => { send('audit', ...xs); send('delete', ...xs); }` | narrowing (a second sink; a raw `send` can skip the first) | flagged (a) |
| F-Z3 | `ipcRenderer.send('boot');` at preload top level, with `ipcMain.on('boot')` registered | sink with no exposure path | flagged (a); adds no grant |
| F-O | `if (process.contextIsolated) contextBridge.exposeInMainWorld('api', { priv: (...xs) => send('priv', ...xs) }); else window.api = { pub: (...xs) => send('pub', ...xs) };` | branch on isolation; constant-folded to `false` | not flagged; `reachableSinks == ["el:pub"]` (AC23) |

F-C, F-H and F-L use the supported sink (`send`) and listener (`on`): a reachable `invoke` is
today a typed incompatibility, not a sink (r8), so their `invoke` forms become fixtures in the
#1154 revision that implements `invoke` (r10 sweep). Under the r13 default every rule (a)–(d)
row keeps its outcome: F-A's branch now flags without its page-input edge, F-B, F-B1 and F-B2
have nothing else on the path, and F-O's branch is folded away before the path rule runs.

**Rule 3 — recorded verdict and attestation (trust model stated plainly).** The preload
digest, the main-code digest, the classifier verdict and any attestation are a **developer-declared integrity
check on `keld migrate` output**, stored in `keld.permissions.jsonc` under the window
(`windows.<w>.preload`, §4.6) with **the same trust as the manifest itself** — they are not
a Keld-reviewed signature and no Keld party vouches for them. The Host enforces them
mechanically:

- The verdict carries its own `digest`, its `mainDigest` (below) and the classifier version that
  produced it; the Host
  refuses a verdict whose `digest` differs from `preload.digest` (AC19 case vi), and a release
  build re-runs the classifier on the admitted bytes, the main-code input set and the
  `@keld/electron` version the build resolves (it defines the sink set) and refuses to package a
  window whose result differs from the recorded verdict. So a developer who edits the preload and
  hand-updates `preload.digest` without re-running `keld migrate` gets no grants, not stale
  ones.
- Route-D grants load for `w` only when `preload.digest` **and** a recorded `preload.verdict`
  (flag sites, the reachable literal sink set and `mainDigest`) are present and the admitted preload bytes
  hash to `preload.digest`; otherwise `w` gets `channels: []`.
- The Host checks `channels(w)` ⊆ `verdict.reachableSinks`, a list of literals with no wildcard; a
  grant outside that set rejects the window's grants. r17: this makes the reviewed-literal route of
  **Computed channels** below impossible; §10 B11 proposes `channels(w)` ⊆ `verdict.reachableSinks` ∪ {each
  valid `reviewedChannels` item} for its owners, and until they record it the rule stays as written.
- A verdict with non-empty `flags` requires `preload.attestation` whose `digest` equals
  `preload.digest`, whose `mainDigest` equals `verdict.mainDigest` and whose `sites` cover every
  flag (AC19, AC32); an attestation bound to another digest of either kind is refused. `acknowledgedBy` is a developer acknowledgement and conveys no
  authority. An attestation **never widens grants**: `channels(w)` stays exactly the §4.8 **Grants**
  intersection below.
- **Main-code binding (r13, 0monish 4429155174).** What a flagged site can safely lose depends
  on main-process code: an omitted argument is harmless only while no reachable handler reads it,
  argv content comes from `additionalArguments`, and an inbound value is whatever main sends. The
  verdict depends on it too: `channels` comes from `ipcMain` literals. A
  site cannot be proven independent of main, and a narrower handler slice cannot be proven (above),
  so `verdict` and `attestation` each record one `mainDigest` over the whole **main-code input
  set**: every regular file `keld build` takes as input for the package, before the app's bundler
  runs, whatever its extension. Main can load or read any file the package carries at run time,
  renderer bundles included, so an extension list would be a second owner of what can run. The set
  is inputs, not package members, because the members do not exist when `keld migrate` runs:
  `keld build` is "app bundle via the app's bundler → `keld-pack`" and "MUST stamp the transport
  file it stages" (arch 06 §2), and `keld-pack` adds members that are not application code
  (`keld-host.exe`, `keld-updater-helper.exe`, `.keld/update-policy.v1`). KEL-19 owns the list
  (§10 Q15) as a read-only census: no file `keld migrate` generates defines it, and the classifier
  reads `ipcMain` literals from the same inputs. The set also holds
  every declared preload file readable when the digest is computed, of every window, even one
  that list omits (r14, 0monish 4429800825):
  main can import or read a preload as application code, and a preload's own digest is checked
  for its own window only, so without this an edit to window B's preload could change a handler
  behind A's attestation. The set excludes exactly one file, `keld.permissions.jsonc`, the only
  file that records a digest. That leaves no self-reference: `preload.digest`, `verdict.mainDigest`
  and `attestation.mainDigest` all live in that file, and `keld migrate` does not rewrite
  application source, so the digests depend on the preload bytes and never the reverse.
  The other files in GH-497's output set
  (`keld.config.ts`, `package.json`, and a root `tsconfig.json` it edits; #1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:50-62,73`) carry no digest and
  stay in if they are inputs, so `--write` computes `mainDigest` after its other writes, default
  analysis computes it read-only over the same planned bytes and labels it planned, and a second
  run over an unchanged tree reproduces it. `mainDigest` is SHA-256 over the sorted (UTF-8
  byte order) lines of root-relative `/`-separated path and file SHA-256; one function computes it.
  **Who computes it (r15).** At migration analysis, `keld migrate`'s analyzer reads the inputs and
  writes and runs nothing (M01). At release, the recompute of point (2) below runs through
  KEL-19's `keld build`. Both call that one function over KEL-19's census, so once §10 Q15 lands a
  tree holding only GH-497's three outputs has a reproducible digest (AC39 runs on a fixture list
  until then). It is not `keld-pack`'s package
  digest, whose input contains the manifest that would record it.
  Enforcement reuses rule 3's two existing points and owners, the Host's digest check and the
  release recompute, and adds no hashing at boot: (1) the one currency predicate, the Host's
  (T3) and `keld migrate`'s (T5), refuses an attestation whose `mainDigest` differs from
  `verdict.mainDigest`: `channels: []`, typed error, fix: re-attest; (2) the release recompute
  (AC19 (vii)'s owner, T5, called from KEL-19's `keld build`) refuses to package a window whose
  recorded `verdict.mainDigest` differs from the input set. It runs on `keld build`'s private
  staged copy of the inputs and of every declared preload, the bytes the bundler then reads, so a
  file edited after the check cannot reach the package, and a declared preload readable in only
  one of the two runs changes the digest, so the recompute refuses it. Nothing after `keld build` re-checks: signing rewrites package bytes,
  not inputs, and post-package tamper stays §10 B4's. Mismatch invalidates the attestation and the
  grant stays off until re-attested.
  **Cost:** any change to that set, even a renderer bundle or an unrelated handler's file, needs a
  new attestation before a flagged window gets grants again, and a tree that hashes differently on
  another machine (a line-ending conversion, a platform-specific dependency) fails closed at the
  recompute. That includes any preload edit, in any window (r14): one edit takes the grants of
  every flagged window off until each is re-attested, and every unflagged window needs a `keld
  migrate` re-run before the recompute passes. This cost is accepted; the alternative is a stale
  attestation nothing detects. `keld migrate` **cannot renew it
  mechanically**, not even for sites a change seems not to touch: deciding that is the
  cross-module data flow rejected above, and a miss is a silent false negative. It re-runs the
  verdict, keeps the site text, lists every site for review and leaves `channels: []`; only the
  developer's explicit re-acknowledgement (its form is T5's) writes the new
  `attestation.mainDigest`. An unflagged window has no attestation, so re-running `keld migrate`
  renews its verdict with no review.
- `KELD-GUARD003` stays #1191 AC5's frozen wire error for every `ChannelForbidden` denial,
  route-D windows included: same variant, code, kind, fix text ("Add `{channel}` to this
  principal's channels list in keld.permissions.jsonc.") and `CallError` mapping (r10,
  0monish 4427025547; #1191 `4f246a75` `docs/specs/gh552-exact-channel-grants-guard.md:48` (AC5) and `:140`; `keld-guard` `src/lib.rs:392-394`, asserted at `tests/acl.rs:562-574`, at `457a9c3b`).
  The route-D guidance — re-run `keld migrate`, which regenerates the verdict and grants;
  do not hand-edit `windows.<w>.channels` — lives only in trusted tooling output: `keld
  migrate`'s report for each route-D window (AC09). A hand-added channel outside
  `reachableSinks` is rejected anyway (above). Changing the `KELD-GUARD003` text would need an
  owner-approved #1191/#541 amendment with source and wire tests; this spec asks for none.

**Residual risk, stated plainly.** Without a matching attestation a flagged application's
window gets no grants and is reported unsupported for route D (route B is the documented
escalation; it has no approved spec). With an attestation, the developer asserts that every
flagged site narrows nothing and holds nothing secret. **If that assertion is wrong, the
narrowing is silently lost**: the page can make the calls or read the data the preload
withheld, and nothing in Keld detects it. The same holds for a re-attestation after a
main-process change, and for anything `mainDigest` cannot see: data main reads at run time,
code loaded from outside the package, what the app's bundler adds to its output (the digest binds
the bundler's inputs), and any run outside release packaging (point (2) of the main-code binding
does not run under `keld dev`, and the Host cannot tell whether a package went through it). Keld reviews **this mechanism** under the
permission-model gate (§8), not each application's attestation. The single exception is
Keld's own qualification claim: the T6 attestation for the pinned qualification application
is authored by the W1 implementer and independently reviewed under the permission-model gate
as qualification evidence (§6 T6), because Keld publishes a result that rests on it.

Qualification evidence, stated plainly. Rule 2 applied to the pinned draw.io preload
(`jgraph/drawio-desktop@2edf9fb9`, `src/main/electron-preload.js`, blob `44f2f22f`, read
directly) flags seven sites. r13's default adds none: every extra statement on an
exposure-to-sink path is inside `request` (L89–103, L96 among them), already flagged;
`sendMessage` (L111–114) is the sink alone and keeps its truncation flag; both
`exposeInMainWorld` calls (L87, L125) are unconditional, with no top-level `return` or `throw`
before them; and L46's `if` guards no sink. Its main-process counterpart is `src/main/electron.js` (blob
`b57b5e20`) at the same commit.

| Lines | Code | Rule | What the T6 attestation must establish |
| --- | --- | --- | --- |
| 14–15 | `process.argv.find((a) => a.startsWith('--initial-adaptive-colors='))` | (c) | the value is one of three UI modes (validated L21; set by `electron.js` L707–711), not a secret |
| 61–75 | `on('mainResp', …)` routes by `resp.reqId`, passes `resp.data` or `resp.msg, resp.e` | (b) field-selected | the page initiated every request and, under route D, reads every `mainResp` post anyway |
| 77–85 | `on('fileChanged', …)` looks up `resp.path`; forwards `curr, prev` only if a listener exists | (b) filter | events dropped are only for paths the page never registered |
| 89–103 | `request`: L91 `msg.reqId = reqId++` (preload-assigned field); L96–100 page-input branch deleting `msg.listener`; L102 `send('rendererReq', msg)` forwards `msg` only | (a) | L91: `reqId` only correlates replies — under route D the page can choose it (in Electron it cannot), affecting only its own reply routing; L96–100: removes a function that cannot cross IPC (below); L102: the `rendererReq` handler declares only `(event, args)` (`electron.js` L4431) |
| 104–110 | `registerMsgListener`: `on(action, (event, args) => callback(args))` | (b) truncated | trailing payload arguments, if the main process sends any, become page-visible under route D |
| 111–114 | `sendMessage`: `send(action, args)` | (a) truncated | the page can add trailing arguments under route D; each handler a reviewed literal reaches must ignore them, and none is reachable through this sink until one exists (§10 B10.3) |
| 115–121 | `listenOnce` | (b) truncated | as L104–110 |

Not a flag: L46–55 (a `navigation` listener vetoing `about:`) is reported as replaced by the
Host navigation policy (§4.6, AC10); L12–38 seed `localStorage` (no IPC).

On L96–100: by the definition the branch is representation-only — it moves the
function-valued `msg.listener` out of the message before `ipcRenderer.send`, and a function
cannot cross the IPC boundary in either runtime. Electron documents that `ipcRenderer.send`
arguments are serialized with the Structured Clone Algorithm and that "sending Functions,
Promises, Symbols, WeakMaps, or WeakSets will throw an exception"
([ipcRenderer.send](https://www.electronjs.org/docs/latest/api/ipc-renderer#ipcrenderersendchannel-args),
current docs; the pinned v44 wording is INFERRED identical), and #1190 V3 refuses a nested
Function synchronously before any send. The conservative classifier still flags it (it cannot
prove the value is always a function). **So the pinned draw.io preload qualifies on route D
only with an attestation for its digest and its main-code digest covering all seven sites** — through the framework
mechanism of rule 3, not an application exception. Whether draw.io holds any authority
beyond `reqId` assignment depends on its main-process handlers ignoring trailing
arguments; that is what the T6 review reads, and it is not established here. Under GH-497 M07 and
the owner's B10.3, `sendMessage` (L111–114) adds no grant: of the pinned main's 24 active literal
`on`/`once` channels (14 `on`, 10 `once`, counted comment-aware), only `rendererReq` has a literal preload
sink, so the generated `channels` is `["el:rendererReq"]`. Which of the other 23 draw.io's required
behaviour needs is T6's to show, and is not established here either (§6 T6). Under r17's proposed identity (§4.8 **Window identity**) its four
sites (`electron.js` L748, L1084, L1401, L3081) name one preload file, but r17's one-entry claim for them (four
`sites[]`) does not hold under §4.8's own rules (r17r). L1084, L1401 and L3081 write S1 as
`webPreferences.preload` in their own object-literal argument. L748 receives `options`, built by
`Object.assign({…}, opt)` (L714-733) and written again at L743-746, a tie §4.8 item 7 does not cover, so L748,
the main window, is UNRESOLVED / NOT WRITTEN unless the GH-497 owner admits a form that covers it (§10
B10.2); its `opt` could also replace `webPreferences` whole at run time, which divergence 13 ignores. The
other three load different entries (`vsdxImporter.html` at L1470, `export3.html` at L3100; L1084's window
loads none, the file's only other `loadURL` being L777's), so whether they form one entry turns on the entry
resource, whose row is BLOCKED. Their `__dirname`-joined preload path counts only under §10 B10.2's two
conditions, and until §10 Q2's owners record the proposal all four are UNRESOLVED with zero grants.

**Grants.** For window `w` with preload `P` (verdict pass-through):
`channels(w)` = the union, over each supported main-IPC sink `s` reachable from `P`'s
exposures, of (literal channels `s` can carry) **∩** (literal channels of the `ipcMain`
registration kinds `s` dispatches to). Today `s` is only `send`, whose kinds are `on`/`once`:
`channels(w)` = (`send` sink channel literals) ∩ (active `ipcMain.on`/`once` literals). When #1154
implements `invoke`, it adds (`invoke` sink channel literals) ∩ (`ipcMain.handle`/`handleOnce`
literals); `sendSync` and `postMessage` would pair with `on`/`once`. An unsupported or
non-main-bound method contributes nothing.
**Computed channels (r16, [#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045), B10.3).** A sink whose channel is not a
literal at the call, whether page-chosen (F-B, draw.io's `sendMessage`), computed from page input
(F-P) or any other run-time expression, is **UNENUMERABLE**: the report records its caller and its
candidate registration locations, and it adds no channel, no `reachableSinks` entry and no wildcard.
Only an independently reviewed exact literal, with a matching implemented dispatch method and an
authenticated Host window/document principal, can grant. A source string, a run-time expression, a
synthetic demand trace or `el:*` grants nothing (M07, #1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:31`; GH-541/GH-552 own channel
admission and GH-542 native document identity). No approved input carries such a review yet, and W1
invents none: until those owners name one, that set is empty and each such channel is refused
`KELD-GUARD003` at run time. Rule 3 as written would reject a window carrying one anyway; §10 B11 holds W1's
proposal for that (r17).
The report names every `ipcMain` literal left ungranted and why (for example
`invoke`-only, unsupported on route D). The #1154 revision that adds `invoke` must also make
sinks and grants kind-qualified (or add a Host-side kind check) and record
`verdict.reachableSinks` per kind: today an `el:<c>` grant and a `reachableSinks` entry carry no
kind, so neither distinguishes a `send` from an `invoke` on that channel. Dynamic
`ipcMain` names are reported ungranted. The report also lists every preload read of
`process.contextIsolated` (AC23). A sink reachable only from preload-private code adds no grant and the report names it, so the
preload's own call is refused rather than a raw page post gaining it. A flagged `P`
**without** an attestation for its
digest and main-code digest yields `channels: []` and the report line `✘ preload has N flagged sites that may
narrow authority or hold Host-delivered data (<file>:<line> <rule>, …) — unsupported on Windows route D without an attestation for digest
<d> and main digest <m>; escalation: route B (no approved spec)`. A flagged `P` **with** a matching attestation
yields the same intersection as a pass-through `P` — never more. `keld migrate` writes
`windows.<w>.preload.digest` (SHA-256 of `P`'s bytes, #1155 AC08 digest),
`windows.<w>.preload.verdict` (`digest`, `mainDigest`, `classifier`, `reachableSinks`, `flags`) and, when the developer supplies
one, `windows.<w>.preload.attestation`; the Host applies rule 3 (AC14, AC19). Before release
reliance, run across the compat corpus (#496, #587) and record false positives/negatives.

### 4.9 Rejected alternatives

| Route | Why rejected |
| --- | --- |
| A. CDP `Page.addScriptToEvaluateOnNewDocument` with a named `worldName` world + `Runtime.addBinding` | Universal access: cross-origin XHR upload events fired in every such world, 0 in the main world or a grant-free world (P3) — more than an Electron preload; CDP unmaintained by Microsoft (S2); `worldName` experimental (S3). |
| Supported WebView2 isolated-world API | None exists as of SDK 1.0.4314.35 / runtime 157: `webview2-com-sys` 0.38.2 bindings (SDK 1.0.3650.58) have no `isolat`/`world` symbol; SDK notes 1.0.3065.39–1.0.4314.35 and runtime notes 130–157 document none; WebView2Feedback #554 (Microsoft, 2020-10-21, open, `tracked`, `priority-low`): "we don't currently have a way to execute scripts in a context other than the current page" (note 264 S1, S7). |
| B. `Page.createIsolatedWorld` with `grantUniveralAccess: false` behind a page `debugger;` pause | It does create a grant-free world before page script (36/36, P3-A), the only one of the mechanisms tried in P3 that did (creation on `executionContextCreated` or `frameNavigated` lost to page script 24/24 each; `setInstrumentationBreakpoint` deadlocked; a grant parameter on `addScriptToEvaluateOnNewDocument` was silently ignored). But Debugger stays on, renderer pauses on the Host UI thread per document and per page `debugger;`, two silent failures, undocumented pause semantics. Escalation only; no spec. |
| C. MV3 extension content script | Profile persistence, no host channel without CDP (#3851), extension-origin authority. |
| E. Real preload in the main world as the boundary | Page poisons it; no Host rule compensates. |
| Status quo | No `contextIsolation` preload support on Windows. |

### 4.10 Capabilities, wire, platform, seam, migration

- **Manifest:** `windows.<w>.web.navigation`, `windows.<w>.preload` (`digest`, `verdict`,
  `attestation`) and, proposed in r17, `windows.<w>.sites[]` (schema owner #541/#1191, §10 Q2); channel grants per #1191.
  Permission-model gate.
- **Wire:** one KIPC change, proposed in r17 — the `@keld/electron` window `Create` request carries one `site`
  string, and the Host resolves it to a row (§4.8 **Window identity**; GH-531 F02-T4); new private WebMessage string carriage of #540's CompatV2 forms, unchanged
  (no added kind, `JsonBytes` payloads), with `bound` answering a verified `bind`. Wire gate;
  #540 (§10 Q1, RESOLVED).
- **Public API:** `window.keld.invoke` unchanged; `@keld/electron` renderer facade reachable
  on Windows; `keld_guard::preload_rel` and the Host's `site` lookup; `keld migrate` report/manifest keys (GH-497's closed map, §10 B10); `WebEngine`/`WebviewSpec` extension
  (the bound window row, admitted preload bytes + digest, the lent admission-fence handle and the admitted
  floor channel id of §4.4; the
  per-view navigation policy value is W3 T4's, and the bound row selects it) — trait review, live
  backend in the same PR. `WebviewSpec` does not reach a compat window: W2 builds it from
  `AppWindowCommand::CreateWindow` (D4), which derives `Copy` (`crates/keld-wv/src/engine.rs:92` at
  `457a9c3b`) and whose deferred form holds "CreateWindow's fields only" (`docs/specs/gh1188-windows-window-adapter.md:1082`).
  So these per-view values reach that path as new fields, which ends that `Copy` and changes
  `DeferredCreate`, or through a Host table keyed by `build`; T2a picks one with W2's owner.
- **Platform:** Windows only; macOS keeps #1155/KEL-142; Linux UNKNOWN.
- **Runtime seam:** `create` additionally registers `WebMessageReceived` identity and the
  document-created script inside the `GuardInstalled` mint, then navigates. One handler per
  WebView2 event and view: W1's `NavigationStarting` hold and generation bookkeeping, its
  `ContentLoading` epoch and its `SourceChanged` attribution run inside W3's registrations (W3
  owns the `SetCancel` decision: rule 1 and B19's cancel in W3 T2, rule 2's allow forms in
  W3 T4; #1311 §6, §8), and its `ProcessFailed` kind dispatch inside the
  per-view handler W2 r16 D8 registers (`be9e9e56`); W1 adds no second registration. STA thread; renderer crash ≠ Host;
  handlers live for the WebView lifetime; manifest and policy snapshotted once (#1191 AC1), the
  navigation policy as W3 T4's one immutable per-view value (W3 §4.6 rule 2). W1's
  generation bookkeeping updates the fence synchronously inside those handlers (§4.4, §4.5).
- **Migration unit:** `WebView2Engine::create`, `WebviewSpec`, W2's `CreateWindow` path, `app_session` forwarder and fence,
  `@keld/electron` facade/transport, the `WindowRequest::Create` codec (`site`),
  `keld migrate`. No temporary adapter; no persisted
  state beyond the manifest. Compatibility fallback: not required.

## 5. Boundaries

- Implement in: `crates/keld-wv/src/webview2/` (identity, epoch, W1's bookkeeping inside W3's navigation handlers, script
  registration; one owner for the `GuardInstalled` mint); `crates/keld-wv/src/engine.rs`;
  `crates/keld-core/src/app_session.rs` (**the** forwarder, shared with #1191 T4, and the
  final admission fence on `PrimaryRouterHandle`, shared with W3 §4.7; all
  `dispatch_privileged` calls live here); `packages/@keld/electron` (facade + Windows
  transport + `BrowserWindow`'s creation-site capture and its `site` in `Create`); `crates/keld-ipc/src/window.rs` +
  `tests/fixtures/window-v0.tsv` and `packages/@keld/api/src/window-codec.ts` (the `site`
  field only); `crates/keld-cli` (`migrate`, and the Windows hop in `tests/channel_table_scan.rs`); `crates/keld-guard` URL helpers and the path rule only (`url_scheme_is`,
  `https_tuple_origin`, `preload_rel`; W3 owns the parser, the component equality and the navigation
  entrypoint); `docs/architecture/
  03,04,05` (T0 deviations); `keld-compat` conformance/scoreboard entries (T1).
- Must not touch: `crates/keld-guard` grammar/evaluator (#1191/#541); `crates/keld-ipc`
  framing; the KIPC channel table (#508); macOS `wkwebview/*`; workspace `Cargo.toml`, except the `url` pin §8's dependency gate admits;
  `keld.config.ts` schema (GH-497's closed map holds its keys; W1 adds none, and `w` lives in
  `keld.permissions.jsonc`).

## 6. Tasks (each ≈ one PR; ordered; owner; blocking dependency)

- [ ] **T0 — this spec + architecture deviations** (owner: @amishabenramani). Blocks only on
  items that can finish before implementation, each with its owner: KEL-142 owner sign-off of the
  §5.1 Windows amendment (B1); the #1184 owner's tracker amendment (B2); the #1192 owner's answers
  (B3); an assigned owner and named design for the trust root (B4); each draft's approval (B5);
  the recorded loading-path decision and allow forms (B6: W3 #1185, #1192/KEL-102, #541); the
  discriminating admission probe, on E5's probe host (B7: W1 implementer); the OCR rerun (B8);
  the #540 wire owner's record of B9's selected branch (ii); the GH-497 owner's record of what the reply left open in
  B10 (it settled the execution rule and computed channels, not the form of the amendment, §10 B10);
  the owner answers to §10 Q2, Q14, Q17 and Q18 (§10 Q1 is RESOLVED); and the record of §10 B11's owners. **Not T0 gates:** clearing B9 (branch (i)'s evidence is a T2 cell), AC40–AC46, W3 Q22 and Q27
  (B6's device gates) and implementing the trust root (B4). T0 → T1 → T2 is the order, so a T0 edge
  on any of them would point backwards; each stays a pre-merge gate of T2, listed there.
- [ ] **T1 — conformance entries first** (owner: `keld-compat` owner, #464/#567). Expected-fail
  cells and one scoreboard divergence entry per §4.2 accepted divergence (1–11, and 12 once §10 Q18
  accepts it, and 13), plus the
  `about:srcdoc`/`document.open` limits. Blocks on T0.
- [ ] **T2 — loading path, policy selection, eligibility and epoch in `keld-wv`** (owner:
  Windows W1 implementer). Three PRs, each with its own gates, in this order: T2a, the
  `WindowRequest::Create` `site` field, `keld_guard::preload_rel`, the Host's row lookup with its per-file digest and
  immutable binding, and the adoption comparison, with AC13's `guard_window_site` half and AC14's identity cells
  (GH-531 F02-T4 wire gate, public API gate). **T2a cannot merge until §10 Q2's owners record §4.8's identity
  proposal**; until then every route-D site is UNRESOLVED with zero grants (r17, review decision 1); T2b, the final admission
  fence, its lent handle and its pure cells, unless W3 T3 landed it first (public API gate); T2c,
  the rest. Replace `NavTarget::Html` for compat windows with the decided
  Host-identifiable URL (§4.6a); AC01 (`window.keld.invoke` half), AC02's `bind` half with the bridge's capture block (§4.3), AC03–AC06, AC07 (floor half), AC10–AC12, AC16–AC18, AC20, AC21, AC24, AC25 (epoch, `onLoss` and pure cells), AC26, AC27's restart cell (its floor-`invoke` half), AC28, AC29 (cell (i) blocked on §10 B9), AC33's floor cells, AC35, AC37 (a)–(d), AC38's
  floor and `invoke` cells; one generation source
  for media and channel principals (KEL-102 owner coordination); the `WindowRequest::Create`
  `site` field with the Host's immutable binding of the row it resolves (GH-531 owner review),
  because that row selects W3 T4's per-view navigation policy here (W3 lands the value and its
  fail-closed default, W1 only the selection, AC10) and T3's grants next, with fixtures
  sending literal `site` strings until T4b's facade captures the real ones; the final admission fence for the floor
  `invoke`, unless W3 T3 landed it first (§4.4); step 3a for `invoke`, the floor's twin of `seen` and its settlement at `route-state` and on a higher-numbered result (§4.3, §4.4); the floor channel check with the view's
  `admitted_channel` (§4.4, AC35), with the Windows hop added to `BRIDGE_ID_CALLS`; and the Windows post path with §4.4 rules 1–3.
  The Q5 and Q11 probes, §4.5's empty-document sequence and Bun's `__dirname` spelling (§4.8) run in its receipt. Blocks on: W3 #1185 +
  #1192/KEL-102 recording the loading-path decision and #541 the `file:` allow forms (B6);
  the non-entry eligibility decision (B3); #541 approving `web.navigation` and
  `preload.digest` keys (Q2); the Windows resource-identity oracle (B3); the Windows trust
  root (B4); #540's CompatV2 mode of `decode_wv_link` landed (§10 Q1 is RESOLVED; T2 implements its bind→bound order, AC26, AC29); #540's reservation ledger (#1122 §6 T3b) and the #1095 settlement with `KELD-WV-012` and `013` (#1122 §6 T2; neither code exists at `457a9c3b`), which capture and §4.4's terminals need; W3 T2 merged (#1311 `17bc89fb` §6: the parser, served-record
  credit, `file:` handler, rule 1's attribution and B19's cancel) and W3 T4 merged (rule 2's allow forms, rule 4's pre-check and the per-view policy value), W3's execution order being T2 → T4 → T3 with the numbers unchanged (#1311 `17bc89fb` §6), with W3 Q22 (a) and (b) passed on the supported runtime (W3 B18, B19; without them no Windows `file:` application ships, §10 B6); W2
  #1280 T1 (Ready without a window, behind its debug test admission), T2 (the release proof and product admission of a schema-2 boot, W3 B13; #1280 `421b0125` §6) and T3 (managed windows with D8's browser `ProcessFailed` latch, `be9e9e56`, unchanged at `421b0125`), which AC24 cases 14–15 and AC28 need (§10 Q13 (a)); GH-531's review of the `site` field (F02-T4) and §10 Q2's
  owner records of §4.8's identity proposal; §10 Q14's, Q17's and Q18's answers; under the r16 review's staging recommendation (§10 Q17) T2 merges as infrastructure with no enabled route-D grant only after its own AC33, AC35, AC37 and AC38 controls pass and the owners accept the corrected matrix, and until the #540 owner records that staging, AC40–AC42 GREEN on the stacked
  head; §10 B9 resolved by one of its two branches; #540's role retirement and successor-readiness transition (#1122 §4.9), which AC27's restart cell needs; and the recorded allocation exception for the per-message parse, or an allocation-free parse (§9).
  Floor-only bridge (`window.keld.invoke`). The Host decodes every CompatV2 form, and until T3 and
  T4 land their arms it answers a raw `send` or `consumed` with `refuse(Refusal::NotInThisBuild)`:
  no post, because the `send-result` path is T3's, and no effect (AC37 (d)).
- [ ] **T3 — grant and forward** (owner: `keld-core`/#1191 T4 implementer). AC02's `send` half, AC09, AC14,
  AC19 (i)–(vi), AC32's Host half ((c), (f1), (f3)), AC33's `send` cells, AC37 (c)'s positive pair, (e), (f)
  and (i), AC38 (m)'s `send` half: the Host-side verdict and
  attestation checks of §4.8 rule 3 land with the first grant (fixture manifests here; `keld
  migrate` output from T5 on), as do the Host's read of the preload bytes through W3's opener at the `rel` T2 bound,
  the `send` use of the final admission fence, step 3a for `send`, the `send-result` post and the
  committed `url` and `origin` stamp. Route-D grants stay
  off in release builds until T5's release-build recompute (AC19 (vii), AC32 (a)) lands.
  Blocks on T2, #1191 T1–T4 merged, #540's CompatV2 mode of `decode_wv_link` landed (§10
  Q1 RESOLVED), #540's `send` slice (#1122 §6 T4: the subscribed `RendererMessage` and the
  ReleaseConsumed path a `send-result` follows), §10 Q12's, Q14's, Q17's and Q18's answers, and the same staging as T2 (§10 Q17), with no route-D grant enabled.
- [ ] **T4 — Host `event` delivery and the `@keld/electron` facade on the Windows transport**
  (owners: W1 implementer, then #1154 implementer). Two PRs. T4a: `keld-wv`'s `event` post with
  §4.4 rule 1's role check and rule 4's release, and rule 5's disposition check, here because #543
  is the first thing that can drive them (AC33 (h), AC36's pure half, AC37 (h)'s decoder cells, AC40 (f)). T4b, the facade: the bridge's `send` with `seen`, its channel check and its settlement at `route-state` and on a higher-numbered result (§4.3); wrapper execution gated on a top-level `file:` document (§4.3, option (b′)); `process.contextIsolated === false` (AC23 (a));
  divergences wired to T1 entries; the facade's creation-site capture, sending `site` in the
  Create request T2 landed, with no key rule in TypeScript (§4.8 **Window identity**) and the Bun-upgrade coordinate gate (AC13); AC01's exposed keys, AC02's `consumed` half, AC07's
  void-API half, AC08, AC25's preload-API cells and gate mutants, AC27 (its cross-window, restart and throwing-listener cells included), AC30, AC34, AC36's device cells, AC37 (g) and (h)'s device cells, AC38's remaining cells, which need the bridge's `send`, AC40's device cells, AC41 and AC42. Blocks on AC40–AC42 GREEN before T4b or any facade-enabled release (§10 Q17's
  staging), on T3, on #540's role retirement and successor-readiness transition (#1122 §4.9) for AC27's restart cell, on #543's event delivery (#1122 §6 T5) and #1190's decoder for AC27, AC30, AC34, AC36 and AC37 (g), (h), on §10 Q16's codec codes for rule 5, AC34, AC36 and AC37 (g), on #1190's and #1154's taking the capture block (§4.3), on #466's `ipcMain` listener registry (#1122 §5) and, for
  AC27's `handle` cells, on #547's invoke-handler registry (#466 leaves `handle`/`handleOnce`
  to F04-T14).
- [ ] **T5 — `keld migrate` mapping, classifier, grants, digest, attestation** (owner:
  `keld-cli`/KEL-17 owner; Host-side refusal in T3's forwarder owner). **BLOCKED** by [#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045) until §10 B10's decisions and tests are recorded. AC13, AC15, AC19 (vii) (the release-build recompute), AC23 (b), AC09's report half, AC31's golden half, AC32's golden half, AC39, AC43, AC44, AC45's golden half;
  fixtures F-A..F-Z; corpus run reporting flags by class (§4.8 decision trigger). Blocks on KEL-17 admitting the first live `migrate` slice
  (Q9), on GH-497's T1 and T2, the analyzer and the `--write` path with M10's census (#1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:103-104`),
  on §10 B10 (AC39's `--write` cells and every generated route-D key need it; AC39 (a), its
  digest vectors and AC44 do not),
  on T2a's `keld_guard::preload_rel`, which `keld migrate` calls in-process and which needs no execution (§4.8), on §10 Q2's records of §4.8's identity proposal, on §10 Q15's input list
  and, for AC19 (vii), AC32 (a) and AC39's recompute cells, on KEL-19's `keld build`, the recompute's call site (a reserved
  verb at `457a9c3b`, `crates/keld-cli/src/verb.rs`; `keld-pack` alone only streams packages). That
  recompute is its own PR at that call site; route-D grants stay off in release builds until it
  lands (T3).
- [ ] **T6 — Windows qualification receipt** (owner: @amishabenramani). One corpus application
  whose preload is pass-through or carries an attestation for its preload and main-code digests
  covering every flagged
  site (§4.8 rule 3); full RED matrix including AC22, the device halves of AC31, AC32 and AC45, and AC46; AC17. Because this is Keld's own
  qualification claim, its attestation (for draw.io: the seven sites of §4.8, bound to the
  pinned preload and main-code digests) is authored by
  the W1 implementer and reviewed by the independent permission-model reviewer, who reads
  each flagged site against the pinned main-process handlers; third-party attestations are
  never reviewed by Keld. **Computed channels (§10 B10.3):** the generated manifest grants draw.io only
  `el:rendererReq`, so each of the other 23 literal channels (§4.8) is refused `KELD-GUARD003` unless an
  independently reviewed exact literal admits it, which needs §10 B11's carrier first. Trace the required workflows and name which of the
  23 they send (at least GH-499 A06's `el:app-load-finished` and `el:isModified-result`: closing any window needs the
  latter, §10 B11), and name the filesystem and dialog authority each needs; if one is required and has no reviewed literal, draw.io is **not** qualified with this
  profile, and T6 reports that instead of widening a grant. The main window's site (L748) has no row under §4.8's
  proposed forms, so T6 also needs the GH-497 owner's wider form (§10 B10.2), or reports draw.io not qualified. **Send-capacity qualification gate (§10 Q1(d)):** trace the real
  pinned draw.io startup and its relevant workflows and count consecutive sends before the
  first `send-result`, across all windows on one Bun role; if a second such send occurs and
  its loss prevents required behaviour, first-proof compatibility is **not** qualified with
  this profile, and #545/#540 must raise a measured, finite, aggregate quota by reviewed
  amendment and retest max/max+1, retirement, DATA/CONTROL isolation and recovery;
  `send_records` is not raised arbitrarily. Blocks on T2–T5, that review, an approved real schema for
  AC46 and, for any required computed channel, §10 B10.3's reviewed-literal input and §10 B11's carrier for it.

## 7. Test plan

| Test | AC | Shape and anti-flake |
| --- | --- | --- |
| `wv2_first_inline_floor` (device, ignored-by-default, dedicated STA harness like `media_acceptance`) | AC01 | First inline writes `typeof window.keld.invoke` + exposed keys to `document.title`; Host reads after `NavigationCompleted`. Mutant installs via `ExecuteScript` at DOMContentLoaded. |
| `wv2_poisoned_page_no_widening` (`bind` half T2, `send` T3, `consumed` T4) | AC02 | Poison then call granted/ungranted/forged; forwarder + fake Bun counters; the held-post hook keeps `bound` until the poison ran, so the bridge's parse is at risk, and the recorder confirms it. Four mutants (literal-grant step removed; `wire.inbound` through the global parse; `consumed` through the global `stringify`; listeners through the page-reachable `Map.prototype.get`). |
| `wv2_same_origin_iframe_frame2` | AC03 | An in-root iframe at the entry URL receives the current nonce from the top document by `window.postMessage` and posts a v2 floor `invoke` via its own `chrome.webview`; assert 0 top-level events and 0 Echo entries; mutant registers `Frame2`. |
| `wv2_eligibility_matrix` | AC04 | Device: (a) the `file:` entry the Host loads; (b) a remote document and (c) an error page at an allowlisted path, both on loopback `https` (port 0), (c) from an empty-body HTTP 500 (that Chromium then commits its own error page, `IsErrorPage == TRUE`, is INFERRED; the receipt records it); (d) `about:srcdoc`; `bound`-post counter per document. The three mutants are decided by `wv2_epoch_mint_predicate`; on device they are defence in depth. |
| `wv2_epoch_mint_predicate` (pure Rust) | AC04, AC25 | §4.5's mint predicate over stub inputs, one otherwise-qualifying input per term: `IsErrorPage == TRUE` with a status-200 record; URL text equal to the entry with no verified identity; a `NavigationId` no allowed `NavigationStarting` recorded; a W3 served record with status `404`, `403`, `413` or `503`. Baseline: no epoch for any; each single-term mutant mints one → RED. |
| `wv2_source_rule` + `guard_file_url_source_vectors` (pure Rust; R7/R8 vectors Windows-only, W3 #1311 `1db53482` §4.4) | AC05 | Device: calls from the app document and from documents the Host loaded at a mixed-case in-root spelling and under the non-ASCII root (admitted), and from the `about:srcdoc` error page and an allowlisted remote document (refused at `NoDocument`, defence in depth); each recorded `Source` string joins the vectors. Pure Rust (the deciding cells, each fed the current epoch): those strings, an out-of-root file URL, a UNC `file://server/share/…` URL, `about:blank`, `file://localhost/…` (Chromium likely strips `localhost`) and the controls, through `file_url_root_relative` and the https tuple check. Five mutants (serialised-origin compare, `Url::origin()` compare, scheme-only, case-sensitive, byte matcher). |
| `wv2_epoch_rotation` | AC06, AC16 | A→B cross-origin, A→A2 by the application's `loadURL` of the entry, hash/pushState; host-replayed A envelopes after B's `ContentLoading`; mutant admits by Source + generation. |
| `wv2_not_ready_refusal` | AC07 | Fixture calls before epoch, each confirmed by the AC26 recorder to precede `bound` (at-risk count above 0); assert `undefined` (T4)/typed rejection, 0 queued, later success; mutant buffers. |
| `wv2_stale_post_dropped` (T4) | AC08 | A `profile-test-hooks` hook posts an e₁-stamped event through `PostWebMessageAsString` after B commits, bypassing §4.4 rule 1; B's facade listener counter 0; mutant removes the bridge check. Correctness guard only. |
| `wv2_delivery_hold_state_machine` (pure Rust; cases 14–15 Windows-only) | AC24 | Feeds the fifteen event sequences into the Host→renderer delivery state machine with a stub engine that records posts, `Stop()`, `Navigate` and `Reload` calls, `onLoss` and a #540 reservation counter, and a stub clock for `NAV_TERMINAL_BOUND`; cases (14) and (15) also drive W2's real barrier (`ProfileReleaseWait`; its `webview2` module is Windows-only, `keld-wv/src/lib.rs:104-105`) and read its latched fault and binding, so they run on Windows and the other thirteen on every OS; fourteen mutants. No device, no wall-clock timing. |
| `wv2_host_post_generation` | AC21 | Bun handler reply gated on a test latch released after B's `ContentLoading` is processed (deterministic; no sleeps); B's first inline installs a raw `chrome.webview` `message` counter; mutant removes the Host generation check. |
| `wv2_route_d_premise_matrix` | AC22 | One hostile page × five single-fault builds (a)–(e), each its own process, baseline first and last; Bun-side handler-entry counter keyed by channel + argument list, page raw-listener counter; zero-effect baseline. |
| `wv2_isolation_not_reported` | AC23 | Fixture preload exposes `process.contextIsolated`; first inline reads it; mutant reports `true`. |
| `guard_channel_literal` (#1191 tests) + `wv2_guard003_wire_parity` (T3) + `migrate_route_d_report_advice` (T5) | AC09 | Pure Rust (#1191). T3: an authentic route-D `el:c` miss through the forwarder; the `CallError` bytes compared with `keld-guard`'s `ChannelForbidden` rendering for `el:c`; app-link write and Bun counters 0. T5: the generated report for a route-D window contains the regeneration line. Mutants: route-D text substituted into the fix → byte mismatch; report line dropped. |
| `wv2_string_load_refused` | AC18 | Device: load the fixture with `NavigateToString`; assert `Source == about:blank`, `bound`-post counter 0, calls refused not-ready, FailedClosed with the fixture's `onLoss: close`; mutant qualifies `about:blank`. |
| `migrate_verdict_binding` | AC19 | Pure Rust over manifests for cases (i)–(vi) (the Host-side checks: fixtures in T3, generated manifests from T5) and (vii) (the release-build recompute, T5); five mutants. |
| `wv2_identity_at_commit` | AC20 | Device: `pushState`/`replaceState`/hash then granted calls, including one posted immediately after `pushState`; mutant compares the full `Source`. |
| `wv2_preload_document_matrix` (device) + `guard_component_equality` (pure Rust) | AC25 | Device: admitted root `D:/Keld Test/Ünï/`, allowlist `in-root:**` plus one remote scope, cells (a)–(d) loaded by the application's `loadURL`, (e)–(h) by page navigation ((e), (f) and (h) blocked until W3 Q27), (i) under the held budget; per cell the committed `Uri`/`Source` bytes, `location.protocol`, AC01's first-inline oracle and the Host's `bound`-post counter; baseline first and last. Pure Rust: the shared component equality over `index.html`/`INDEX.HTML`/`index%2Ehtml` and its single call site in W1. Five mutants (location-string gate; preload in every document; byte-exact W1 comparison; served record attached regardless of status; capacity refusal counted as a loss) — the fourth decided by `wv2_epoch_mint_predicate` while (f) is blocked. |
| `wv2_navigation_matrix` | AC10 | E5 triggers × destinations plus `data:`/`blob:`/`javascript:` in lower and upper case, 5 veto + 3 control runs each, with/without `SendInput` activation; heartbeat oracle; five mutants (exact denylist; in-root membership treated as sufficient; query cut before page-initiated matching; query folded through the component equality; policy not selected by `w`); the three `file:` mutants run in W3's pure `guard_navigation_allow_forms` while W3 B19 cancels page-initiated `file:` targets on device. |
| `wv2_environment_args_empty` + source grep | AC11 | Unit. |
| `wv2_popup_handled` | AC12 | Existing KEL-168 test. |
| `migrate_grant_generation` + `guard_window_site` (pure Rust; T2a) + the Bun-upgrade coordinate gate (T4b) | AC13 | Golden manifest for F-B1, `doC`, attested F-C, and F-B and attested F-P as reported UNENUMERABLE, against a fixed `ipcMain` set, plus the creation-site fixtures; vectors through `keld_guard::preload_rel` from both callers, the Host's `site` lookup, the zero-grant cell, the registry's adoption cell, §4.8's pinned coordinate vectors through the real facade capture on the pinned Bun, and a source census of `@keld/electron`; fourteen mutants (grant all literals; collect only `on`/`handle`; a computed channel treated as reaching literals; entry selected by the run-time `title`; fallback for a site with no row; case folded below the root; a site from an inline source map; a relative site path; `site` length unbounded; root stripped as a byte prefix; adoption by lowest id alone; a preload tied to its site through a variable accepted; `sendToHost` counted as a main-IPC sink; every `ipcMain` registration kind treated as reachable by `send`). |
| `wv2_bridge_wire_compat_v2` (device; T2) | AC26 | T2's actual bridge text and admission path, real `decode_wv_link` in CompatV2 mode, the KEL-142 floor; the renderer-side recorder and Host decoded/`bind`-receipt/`bound`-post/Echo counters; pure-Rust `bind`/`bound` vector checks (21/174 bytes); seven refused raw posts (v2 `hello`, v1 `invoke`, base64url `send` payload, v2 `epoch` kind, the page-posted `bound` vector, a duplicated-`document` `send`, a non-string object), each followed by a floor `invoke` issued after the previous `invoke-result`; baseline first and last; eight mutants (LegacyV1 fallback in the endpoint; base64url payload accepted; unknown kind admitted; `hello` aliased to `bind`; r8's v1 bridge text; `get_WebMessageAsJson` read; native kinds accepted from the renderer; a duplicated key overwrites), each in its own process. Runs once #540's CompatV2 mode lands and T2 implements the bind→bound order (§10 Q1 RESOLVED). |
| `wv2_facade_send_trace` (device; T4, needs T3) | AC27 | The AC26 harness plus T3's forwarder, T4's facade and a Bun fixture on #466's listener registry and #547's invoke-handler registry with per-listener and per-handler counters and the #540 ledger counter; asserts the 123-byte `send` and 120-byte `consumed` vectors (pure Rust), the per-direction renderer traces, the early second `send` a dropped call (local `recordBusy`, no post, no Bun call, no credit), the cross-window same-role `send` refused by the Host/role ledger with its `send-result`, `send-result` before message 2, readiness from `bound.ready`/`route-state`, `on('x')` 1 and `handle('x')` 0, and the `danger` and r8-exposure refusals, the restart cell (outcome-unknown settlement at `retired`, message 2 admitted once after the successor's `ready`, the floor `invoke` rejected and then resolved), the throwing-listener cell (one `consumed` per event, the `error` counter, no charged record left) and the refused send's `send-result`; eleven mutants (#547's handler registry merged into #466's listener registry; bridge skips its `outstanding` check; bridge never clears its record on `send-result`; bridge ignores `bound.ready`; bridge drops `consumed`; DATA ledger keyed per document instead of per role; `outstanding` cleared only by `send-result`; `consumed` posted only after a normal return; listener exception swallowed; no `send-result` for a grant-refused `send`; no `send-result` for a role-quota refusal). |
| `wv2_bind_bound_startup` (device; T2) | AC29 | Cells (a)–(k) on the dedicated STA harness, baseline first and last; renderer recorder plus Host counters for `bind` receipts (with `Source`), `bound` posts (with target document and the `bind` answered), mints, typed startup failures, retries and Echo calls; the replay and held-`bound` hooks are `profile-test-hooks` fixtures and the deferred, listener-less and bind-less bridges are fixture builds; cell (i) also records the native at-risk count without the hook; twelve mutants (`bind` never answered; `bound` pushed at `ContentLoading`; no startup deadline; early `bind` held and answered; `bind` Source check skipped; fresh mint per `bind`; final-post check skipped for `bound`; per-WebView `bind` latch; A's stale same-root `bind` takes B's latch, today's rule, so that cell fails first until §10 B9; no typed failure over the two-post budget; a third post allowed; post 2 byte-identical to post 1), each in its own process. A timeout with no `bound` is a typed startup failure, never a pass. |
| `wv2_nonce_grants_nothing` (device; T4) | AC30 | Cells (a)–(e) are the named ACs' tests, run against a page that read the nonce from its own raw listener; cells (f1)–(f6) add the forged `consumed`, dropped-post and replaced-document cases on the AC27 harness with the held-post hook, the #540 ledger release counter, the Host event-record high-water and the renderer dispatch log; five mutants (release on the page `consumed` alone before the native half; release on every exact-key `consumed`; release on a `document` match without the exact key; release a dropped post only on a page `consumed`; keep a replaced document's record for a page `consumed`); (f2) records the limit and has none. |
| `wv2_private_state_gate` (device; T6, needs T4's facade and T5's manifest) + the F-R row of `migrate_classifier_fixtures` (golden; T5) | AC31 | Golden: F-R's flag, verdict, empty grants and report line. Device: no synthesized trusted input; exposed call, then a raw v2 `send` with the current epoch; Bun handler counter keyed by channel; the attested cell is recorded as the residual, not scored. One mutant (only page-input branches count), which needs `ipcMain.on('delete-all')` registered so that its grant exists: at-risk count above 0. |
| `migrate_main_code_binding` (pure; T5; the Host check of (c), (f1) and (f3) T3) + `wv2_stale_attestation_refused` (device; T6) | AC32 | Pure: v1/v2 fixture trees through the main-digest function, the currency predicate and the release recompute; digest vectors for a helper, a renderer bundle, an input with no script extension, a preload, `keld.permissions.jsonc`, listing order and a second `keld migrate` run over one tree, and cell (f)'s two-window tree (the input list is a fixture parameter until §10 Q15 lands). Device: cells (c), (f1) and (f3) with a Bun fixture that counts the protected overwrite, then cells (d) and (f4). Seven mutants (preload digest only; recompute without the main comparison; `keld migrate` self-renews; entry file only; extension filter; manifest kept in the set; declared preloads excluded). |
| `wv2_admission_fence` (pure Rust; floor T2, `send` T3) + `wv2_final_fence_trace` (device; same split, (h) T4) | AC33 | Pure: the fence over stub owners and a stub FIFO, with deterministic barriers before and after the transaction and inside the stub evaluator, each revocation in both orders. Device: the held-admission hook, (a)–(e), (g) and (h), baseline first and last, independent per-link and per-role counters; (c) waits on the successor main's registration report. Fifteen mutants (no fence comparison at all; `G` only; role only; no comparison before Guard; denial selected without a comparison; retarget to the live link; role captured at dequeue; fence left before `try_send`; bridge `ready` trusted; sequence unchecked at step 3a; `invoke` not reserved; rule 1 without the role; `Disconnected` answered as `Full`; the second comparison dropped for a `send`; admitted work re-reported stale); the `G`-only, denial, fence-left, `Disconnected`, second-comparison and re-report mutants are pure only, and (i)'s four interleavings are the r16 review's race proof. |
| `wv2_event_decode_terminal` (device; T4) | AC34 | AC27's harness with a Bun fixture that issues `Deliver` with raw bytes; cells (a)–(e); `consumed` recorder, listener counters, page `error` counter, ledger release counter and the `Deliver` REPLY's disposition. Four mutants (one `catch` for everything; decode error rethrown; listeners looked up before decoding; no-dispatch reported as `consumed`). |
| `wv2_floor_channel` (device; T2) + `wv2_floor_channel_admission` (pure Rust; T2) | AC35 | Device: raw `invoke`s on channels `2` and `3`, alone and while a floor `invoke` is held, on the dedicated STA harness, baseline first and last, with per-channel app-link and Bun frame counters; the deciding observable is the Host's writer counter, because KEL-142's `channels.handle` admits no fixture handler on those ids. Pure: step 3' over a view with id 7. Two mutants (check omitted; literal `1`). |
| `wv2_consumer_disposition` (pure Rust; T4a) + `wv2_consumer_forgery` (device; T4b) | AC36 | Pure: rule 5's check and the ledger over code vectors, with a stub clock for #540's 5,000 ms bound. Device: AC27's harness, a raw `consumed` posted from a page-supplied listener inside dispatch; (d) with the fixture bridge build; refusal, release and REPLY counters and a scan of every string the Bun caller receives. Four mutants (any bounded code forwarded; `KELD-COMPAT-` prefix test; release on a refused receipt; page `message` forwarded). |
| `wv2_raw_envelope_fields` (pure Rust and device; (a)–(d) T2, (e), (f), (i) T3, (h)'s decoder cells T4a, (g) and (h)'s device cells T4b) | AC37 | One raw post per field value, each followed by a floor `invoke` issued after the previous `invoke-result`; the decoder cells also run in pure Rust against #1122 §7.1's vectors, and (g) on the Bun fixture's listener counter. Baseline first and last. Nine mutants (unknown keys ignored; zero sequence accepted; CONTROL forms capped only at 65,536 bytes; `consumed` decoded with the terminal type; one shared sequence; sequence checked for `send` only; T2 forwards a decoded `send`; Bun's receiving adapter skips its 17-argument refusal; `url` stamped from `Source`). |
| `wv2_sequence_classification` (pure Rust; `invoke` T2, `send` T3) + `wv2_duplicate_orderings` (device; (c), (e)'s floor half and (l)'s floor run T2, the rest T4) | AC38 | Pure: step 3a over a stub ledger, a stub STA post and a stub bridge, each crossing in both orders with deterministic barriers. Device: AC27's and AC33's hooks, the replay hook for (i), the suppression hook for (l), baseline first and last, counters keyed by document and sequence. (a) is the positive control; the recorder's raw-number log is the at-risk count of (b)–(h). Eleven mutants (a refusal posted for a used number; step 3' before step 3a; watermark keyed by the number alone; watermark moved only on admission; classification before step 2; `seen` removed; no settlement on a higher-numbered result; settlement on `retired` only; every `ready` posted; no exhaustion check; no channel check), each in its own process; the watermark and `ready` mutants are decided in pure Rust, because a device cannot force those crossings. |
| `migrate_digest_census` (T5; `--write` cells need GH-497 T2 and §10 B10.1; recompute cells need KEL-19's `keld build`) | AC39 | Temporary real directory holding only GH-497's three outputs and the application's inputs; M01's and M10's own censuses, reused, not copied; the list is a fixture parameter until §10 Q15 lands. Four mutants (a forbidden writer, one build per forbidden output; list read from a `keld.build.ts`; preloads left out; helper left out). The preload and helper mutants overlap AC32's and run here on the three-file tree. |
| `wv2_process_failure_split` (device; T2) | AC28 | Two runs per kind on the dedicated STA harness, baseline first and last; renderer and browser terminated by `profile-test-hooks` fixtures; navigation-event log, per-controller engine-call log, Echo counter, which of `ProcessFailed` and `BrowserProcessExited` came first, session-end record; two mutants (`onLoss` after browser exit, a positive control decided by AC24 case 14; renderer exit treated as browser exit), each in its own process. |
| `wv2_digest_binding` | AC14 | Tamper one preload byte after its digest was recorded (a manifest fixture in T3; `keld migrate` output from T6 on); assert `channels: []` + typed error; no-preload-row, no-row, outside-root and missing-file cells, the outside copy byte-exact so the opener decides, and r17's drifted-site and preload-override cells; four mutants (digest ignored; a missing row preload treated as none; the application's run-time path carried and opened; per-file digest skipped). |
| `migrate_classifier_fixtures` | AC15, AC23(b) | F-A..F-Z + pinned draw.io preload bytes (expected: exactly the seven sites of §4.8); one mutant per rule plus the over-flag and F-G conservatism mutants. |
| `wv2_double_receipt` (device; T4b) + `wv2_receipt_ledger` (pure Rust; T4a) | AC40 | Device: AC27's harness with a Bun fixture's real `Deliver`, a raw listener re-posting the exact `consumed`, baseline first and last, with ledger, REPLY and high-water counters. Pure: (f) over #540's ledger owner and a stub writer, and 1,000 deliveries for the state's size. Six mutants (release on every exact-key `consumed`; a REPLY per `consumed`; a completed-key set; a duplicate retires the route; a nonmatching `ReleaseConsumed` unanswered; a `send-result` per `ReleaseConsumed`). The device receipt records that each duplicate reached `ledger.report`, the at-risk count, which must be above 0. |
| `wv2_wrong_credential` (device; T4b) | AC41 | Two windows on one role; the fixture bridge's latch holds the record with its native half done, so only the receipt's identity decides; each cell before the latch opens, then the true receipt; baseline first and last. Four mutants (release keyed without the document; handler on `Frame2`; step 2 skipped for `consumed`; direction dropped from the key), each in its own process. |
| `wv2_page_intercept` (device; T4b) | AC42 | The page's own wrapper, so no cell depends on the key's writability; the AC26 recorder for posts, per-handler and reservation counters, the AC33 hook for (c); the follow-up `doB` after each cell; baseline first and last. Four mutants (wrapper removed, an oracle control; literal-grant step removed; every fence comparison omitted as in AC33; DATA ledger keyed per document). |
| `migrate_output_table` (T5; the writer's census needs GH-497 T2) | AC43 | The decision table as data, with GH-497 M04's mapping check and the writer's key census. Three mutants (a row's owner deleted; an invented key; WRITTEN with no reader). |
| `migrate_no_execution` (T5; default analysis needs GH-497 T1, `--write` its T2) | AC44 | A temporary real directory on M01's byte and file census, a child-process observer, a marker-writing, child-spawning `preloadPath()` and an identically armed `keld.config.ts`; default analysis, then `--write`. Four mutants (module executed in analysis; executed under `--write`; a spawned resolver; a guessed path). |
| `migrate_m07_control` (golden; T5) + `wv2_m07_denied_request` (device; T6) | AC45 | Golden manifest and report against M07's own negatives; device: raw `send`s with the current epoch on T5's manifest and independent handler counters. Five mutants (a union by channel; a computed channel reaching literals; a union across windows; a wildcard kept in `reachableSinks`; literal-grant step removed). |
| `wv2_delivery_qualification` (device; T6) | AC46 | GH-497 M17's test on the real staged layout with file hashes; one removal per run. Three mutants (preload removed; web asset removed; only the entry staged). Not a static migration result. |
| Receipt validator | AC17 | `tools/` check of the acceptance comment fields. |

Anti-flake: device tests behind the existing Windows feature flag on the dedicated STA
harness; loopback servers bind port 0; completion observed through callbacks pumped by
`wait_with_pump`, no sleeps; each mutant in its own process.

**Windows negative controls the r16 review names (r17, [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), evidence item 3).** Each runs on real
Windows with exact versions, effect counts, credit counts and the actual terminal order in its receipt (AC17):
a stale A→B `bind` (AC29 (e), (i), (j)); a used-versus-live number collision (AC38 (b), (d), (f), (m)); original-link
retirement during Guard (AC33 (c), (i2)); a page-selected title attempting another window's grant, now a zero-grant
check (AC13); a malformed or forged `consumed` (AC36, AC37 (h), AC40, AC41); computed-channel denial (AC45); and
original-entry path delivery (AC46). Host→page messages are asynchronous and may be discarded on navigation, so a
successful post is not proof that a page listener ran (§3 condition 5).

**Windows WebMessage fixture vectors (§10 Q1).** Byte-exact WebMessage STRING literals (ASCII
byte counts; no outer JSON string wrapper at the decoder), appended to #1122 §7.1's existing W1
row (owner #465) — not another grammar or a parallel test owner:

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

## 8. Review gates triggered

- **Permission model — mandatory, independent reviewer per `.agents/coordination.md`:**
  eligibility-before-epoch rule, Source rule, navigation matcher reuse, generated grants
  (intersection + digest binding), no second evaluator, no wildcard; the **verdict/attestation
  mechanism** (§4.8 rule 3: developer-declared, manifest-trust, Host-checked ⊆ reachable
  sinks, same-digest requirement for the preload and main-code digests) is reviewed here — third-party attestations are not; the
  T6 qualification attestation is reviewed here as qualification evidence (§6 T6); the
  Host→renderer generation check and in-flight hold (§4.4, AC21, AC24); the confinement of the
  preload read to W3's opener (§4.8, AC14); the per-call Source
  rule's use of the shared `file:` URL parser (§4.4 step 3); rule A″ adopted from W3 (§4.6);
  the one component equality; the proposed eligibility of every Host-served in-root document
  and the preload gate (§4.3, §4.5, AC25); the classifier's any-condition default (§4.8 rule 2,
  AC31); the final admission ticket and fence, including its Guard ordering and #541's immutable grant selector it relies on (§4.4, AC33, §10 Q14);
  the Host's floor-channel and consumer-disposition checks (§4.4 step 3', rule 5, AC35, AC36);
  `mainDigest` over every declared preload (§4.8 rule 3, AC32); the creation-site identity, its per-file digest and the zero-grant
  rule for every unresolved site (§4.8 **Window identity**, AC13, AC14), and the literal-only `reachableSinks` check (§4.8, AC13, AC45).
- **Public API — mandatory:** `WebEngine`/`WebviewSpec`, with the lent fence handle and the
  admitted channel id, and the path that carries them to W2's `CreateWindow` (§4.10);
  `@keld/electron` facade on Windows;
  `keld migrate` keys and report, with the GH-497 amendment of §10 B10; KEL-142 §5.1 Windows amendment; `keld-guard` URL helpers
  `url_scheme_is` (R1's code, exported) and `https_tuple_origin`, and `preload_rel` (keld-guard owner; W3 owns
  the parser, the component equality and the navigation entrypoint).
- **Wire protocol — #540 owner:** WebMessage string carriage of the unchanged CompatV2 forms
  (no added kind, `JsonBytes` payloads, one decoder), `bound` answering a verified `bind`, the
  page-readable `document` nonce, epoch-stamped Host→renderer envelopes (§10 Q1, RESOLVED;
  the decision approves no W1 text), and §10 B9's two-post `bound` re-answer (selected by the r16 review
  for the design, not proved; open). The renderer use of the B21 ticket and fence (§10 Q14, open) and the
  §4.4 terminal table add no wire form; they map onto #540's existing dispositions and need that
  owner's reading. So does §4.4 rule 5, which adds no form either: it narrows what the Host forwards
  to registered codes with the registry's text, and it refuses a receipt outside that set and
  leaves the record charged, a case #540's list of receipts that release nothing does not name
  (#1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:531-532`). So does §4.4's response matrix,
  which adds no form and is W1's proposal until the #540 owner records it; its row s3 is step
  3a's (r17 merged s4), and the r16 review accepts no post for it, still for the #540 owner to record (§10 Q17, open). So does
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
- **Dependency addition: yes.** `url` 2.5.8 as a direct, workspace-pinned dependency of
  `keld-guard` for `https_tuple_origin` (§4.4 URL owner). The version is already in
  `Cargo.lock` through `tao`/`wry`, but the dependency gate (`.agents/dependencies.md`) and
  the keld-guard owner's acceptance still apply. The creation-site identity adds none: `preload_rel` reuses W3's component
  equality for the root and keeps the rest as bytes (§4.8 **Path rule**). T5's analyzer may need a JavaScript parser in Rust, which GH-497 does not name: if T1
  needs one, that is a further dependency gate, not decided here.

## 9. Perf impact

- First paint (arch 01 §5): wry's **blocking** `AddScriptToExecuteOnDocumentCreated` cost
  96–109 ms (`docs/agents/learnings.md`, KEL-65); the asynchronous form's critical-path cost
  is UNKNOWN and MUST be measured with the KEL-64 beacon before T2 merges (>5 % → waiver).
- Per message: the bounded envelope parse allocates, and so does the per-call Source parse
  (`https_tuple_origin` through `url`, or `file_url_root_relative`'s component vector) — both
  in `keld-wv`'s identity steps, before and outside keld-guard's evaluator, whose Allow path
  stays zero-allocation (#1191 AC6). That per-message allocation on the engine event loop
  needs its own entry in the recorded allocation exception W3 §10 B10 asks for (B10 at
  #1311 `1db53482` names only W3's payloads) or an allocation-free parse; T2 measures it and
  does not merge without one of the two. Report envelope parse / Source parse / decide /
  forward as separate samples.
- Per message at step 3a (r15; r17): one `u32` comparison against the watermark on the STA, with no allocation.
- Per message at the fence (r13): one short shared guard on the STA at capture and, on Core, one
  before Guard and one at admission, so an STA G-change can briefly contend with a writer admission. No allocation is
  added on the warmed path, the guard is held across no I/O, and T2 reports capture and fence
  hold times as separate samples. Hot-path rules (no async, no steady-state allocation) apply.
- `mainDigest` is computed by `keld migrate` and the release recompute only: no boot, first-paint
  or per-message cost, and none is claimed for the release build until T5 measures it.
- Per window, at `Create`: two `keld_guard::preload_rel` calls (the site's file and the row's preload), one SHA-256 of
  the site's main file and one preload read, cold, with no per-message cost; T2 measures the main-file hash.
- Per navigation: nonce mint + one `bound` post in reply to `bind` (at most two in total, §10 B9); negligible, measured anyway.

## 10. Approval blockers and open questions

**Blockers (must clear before `Status: approved` as far as §6 T0 lists them; what only a later task can clear stays that task's gate).** r17: the r16 review ([#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287)) is "not a PR approval, authorization to enable grants, or merge permission" and "does not unblock T2, T3, T4 or T5"; every item
below stands as stated.

- **B1 KEL-142 §5.1 amendment (Windows):** the page-world bridge carries the document nonce;
  KEL-142 owner sign-off required. The #540 wire owner's §10 Q1(c) decision keeps the nonce on
  route D as a page-readable correlation tag; it does not approve this separate security
  amendment, which stays mandatory and blocking.
- **B2 Tracker amendment (#1184 owner) — OPEN until the #1184 body carries the text
  below.** The amended body replaces exactly three passages with these lines, byte for
  byte, keeps the previous text in a collapsed block, and links the decision comment in
  place of `https://github.com/gyldlab/keld/issues/1184#issuecomment-6512851695`. The amendment takes effect only with this spec's
  exact-content approval; until then the previous text applies. AC1's external trust root stays required and is
  unowned on Windows (B4).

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
- **B3 Windows application-document oracle:** #1192 §4.4 eligibility (verified resource
  identity, not URL text) has no Windows implementation; E5 qualified by URL. The #1192
  owner must name the Windows oracle or accept this spec's T2 as it. With W3 B7 (v) and B12,
  the #1192 owner also decides eligibility for **non-entry** in-root documents that rule A″
  allows. Proposed (§4.5): every Host-served in-root regular top-level document is eligible,
  as in Electron. Fallback if rejected: declared entries only, compared with the one
  component equality; W3's rule 5 emits the declared entries, never `in-root:**`; and a page
  navigation to an ineligible in-root document triggers no `onLoss`.
- **B4 Windows preload trust root — unowned gap:** #1155 AC07/AC08 are macOS-only. Without
  it AC14's digest has no trust anchor. Owner to be assigned on #1182/#484.
- **B5 Every reused contract is an open draft:** #1191, #1192, #1154, #1190, #1155, #540
  (#1122), GH-497 (#1172: approved source contract, draft PR), and the W3 #1185 spec (PR #1311 at `1db53482`, r14, open draft) that defines
  keld-guard's `file:` URL parser, its one component equality and rule A″, on which the
  `file:` Source rule, navigation and eligibility depend. W1 inherits that parser's
  fail-closed limits (W3 §4.4): in-root components that fail R8 (`:`, `~`, reserved device
  names, a trailing dot or space, the rest of the package grammar), a relative path over 100
  bytes (R9) and a `.lnk` leaf (R10, `FileUrlRefusal::ShellLink`, W3 B7 (vi)) are refused, so
  a document path with one never qualifies and a `Source` with one is refused; and R7/R8 need
  Windows-only NLS calls (`CompareStringOrdinal`, NFC), so their vectors run on Windows only.
  W3 r2 removed two earlier limits: interior `//` is collapsed (R6), and the root prefix is
  validated with `validate_fs_component`, so roots under `~`-bearing, TEMP or dev-stage
  paths are admitted. This spec cannot be approved as implementable before those it
  consumes are at least approved; list re-checked at approval time.
- **B6 Loading-path decision and `file:` allow forms (W3 #1185 + #1192/KEL-102 + #541).** W1
  binds to the substance of W3's rule A″ (#1311 `1db53482`, §4.6); the `file:` allow forms
  (`none`, a literal in-root component path with its query constraint, `in-root:**`) and
  keld-guard's navigation entrypoint are W3 B12 (#541 owner) and a dependency until
  approved. Under W3 (#1311 §4.6 rule 1) a compat window's first document is the application's
  own `loadURL` (#459), a Host attempt to the entry components, admissible only once its
  Host nonce attributes it (header-proven mode), so T2's loading-path change applies to that
  load; `navigate_initial` remains only for schema-1 renderer boots. If B6 chooses the Keld-owned virtual host, its path identity at
  commit needs a named keld-guard function that this spec does not yet specify. Today's `NavigateToString` path
  yields `Source = about:blank` (source probe 3/3) and can never qualify (§4.6a). The owners
  must record which Host-identifiable URL compat windows load — exact `file://` under the
  verified package root, or a Keld-owned virtual host — and how KEL-102 verifies that exact
  path. Without it AC18 holds but AC04/AC05 have no positive case. Full impact (W3 §1, B18,
  B19 at `1db53482`): W3 delivers no Windows `file:` application unless its Q22 (a) and (b)
  pass on the supported runtime, so no route-D `file:` application ships, and none of T2–T6's
  `file:` cells can pass, until then; and in-root page-to-page navigation stays cancelled at
  +0 until W3 Q27 passes or the #1185 owner accepts that divergence.
- **B7 Discriminating admission probe — OPEN, designed, not run.** E5's "0 mis-attribution
  in ~110k messages" is not evidence for the Source or nonce rule: 0 of 110,575
  previous-document messages arrived after the next document's `ContentLoading` in all 96
  trials (`results.json` `fromA_afterB_ContentLoading` absent in every trial), and the weaker
  mutant rules (`analyze.py` L176–181) also scored 0, so the statistic discriminates no rule.
  Before approval a probe MUST either produce a non-empty at-risk set and show that only the
  full rule refuses it, or cite a documented WebView2 guarantee that a document's messages
  cannot be delivered after the next document's `ContentLoading` (none found: the
  `WebMessageReceived` reference states no cross-document ordering). Design (owner: W1
  implementer; it runs on E5's keld-research probe host, not on T2's harness, because T0 gates on
  it and T2 follows T0; results to keld-research):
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
  - **Arm H (Host→renderer, AC21/AC24's race).** A test-only document-created script,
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
- **B8 OCR rerun — OPEN.** The patched high-effort native OCR review at `d7c9bdcb` finished
  `completed_with_warnings` (round 2: host-agent relay timeout). Before exact-content approval,
  OCR is rerun on the then-current head with every round successful and its findings are
  reconciled against the review threads. rpipaliya's rerun at r7's head `0e0a909b` (job
  `a89efaa4-10a6-436b-a335-48e1301de0a1`, review 5711474387) finished `completed` with 0 warnings and
  0 new findings. It stays OPEN because that head is not the current one. Check: the job id and a
  warning-free terminal status at the then-current head, recorded on #1307.
- **B9 Stale same-root `bind` (r12, 0monish 4428451720) — OPEN; branch (ii) selected for the design by the r16 review (decision 4), not proved; blocks T2, and T0 only on the #540 owner's record of that branch (§6).** *What:* #540's
  `bind` is tokenless (`{ v: 2; kind: "bind" }`, #1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:342`), and the
  `WebMessageReceived` event args expose only `Source` and the message: Microsoft Learn lists
  `get_Source` ("The URI of the document that sent this web message."), `get_WebMessageAsJson`
  and `TryGetWebMessageAsString`, and the pinned `webview2-com-sys` 0.38.2 vtable has exactly
  those (`src/bindings.rs:37299-37313`; `ICoreWebView2WebMessageReceivedEventArgs2` adds only
  `AdditionalObjects`, `:37420-37426`). So a late `bind` from an old document A under the same
  root, or at the same URL, passes §4.4's Source check as the new document B's own would and
  takes B's one-use latch. No field identifies the document instance; W1 adds no field and no
  second decoder. *Impact:* availability, not security. A's `bind` is answered with B's own
  `bound`, and rule 1's final-post target revalidation keeps it from reaching any other
  document; nothing is minted, replenished or re-roled and no authority moves. But if that post
  precedes B's listener and is lost (whether a post made before the listener exists is
  delivered is UNKNOWN, AC29 (b)), B's own `bind` is refused as a duplicate and B's bridge stays
  not ready: every call refused, fail closed. Because §4.4's startup deadline ends at the
  successful `bound` post, this is not a typed startup failure: the window stays open with a
  dead bridge. Whether WebView2 delivers an old document's message after the next
  `ContentLoading` at all is UNKNOWN (E5's at-risk set was empty, B7). *What can proceed:* T0's
  text, T1 and every T2 cell except AC29 (i)–(k). *Resolution — T2 stays blocked until one holds:*
  (i) device evidence shows WebView2 never delivers an old document's WebMessage after the next
  `ContentLoading`: a documented WebView2 guarantee, or AC29 (i)'s native cell under B7 arm F's
  forcing — and under B7's rule a zero count with an empty at-risk set reads "rule not
  exercised", so a zero count alone does not meet (i). The race is then unreachable, AC29 (i)'s
  native cell stays as the regression cell (any late A `bind` reopens B9), and its hook cell is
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
  (AC29 (k); INFERRED from §4.3's `bound` handling and rule 1). The #540 owner confirms or corrects that reading. So:
  the first verified `bind` of the current qualified document gets post 1; a further verified `bind` before the
  document's first authenticated `send` or `invoke` gets post 2 if only one was made; a verified `bind` after two posts
  and before that message posts nothing and fails the window with the typed startup failure exactly once; a `bind`
  after that message posts nothing and fails nothing. Every post passes rule 1's final check and is a CONTROL record
  within #540's per-role CONTROL share (`docs/specs/gh540-compat-ipc.md:492`); the bridge keeps the first `bound` it
  receives and ignores the rest (§4.3); the startup deadline still ends at the first successful post (§4.4). *The
  typed startup failure:* `keld-wv`'s STA raises it on the startup deadline's existing error path (§4.4 **Startup
  deadline**), which already says the error-registry owner allocates its code; no registered code exists, so it is an
  allocation item for that owner beside §10 Q16's codec codes, and W1 invents none. *Residuals for the #540 owner:*
  one late A `bind` ends B's startup deadline with post 1, so a B whose bridge never installs its listener (AC29 (c)'s
  fault) is not failed typed, and detecting it needs a wire acknowledgement #540 does not have; and a raw A page that
  delivers two late `bind`s after B's `ContentLoading` fails a healthy B (fail closed, AC29 (j)). *Proof still owed:*
  AC29 (i), (j) and (k) on real Windows, with A's delayed `bind`, B's legitimate `bind` and the exhaustion and
  starvation mutants. If two posts in total do not keep B live there, the design stays blocked for correction; the
  bound is never raised silently. Consequences: (ii) keeps Q1(b) step 4 (duplicates "cannot mint a fresh epoch,
  replenish capacity, change the original role, or receive a different document's `bound`"), splits AC29 (f), and
  costs at most one extra CONTROL post per document. (i) keeps the one-use latch but needs evidence that may not exist;
  it stays open if the #540 owner prefers it. *Owner:* the #540 wire owner (GH540 owns the final sequence matrix and B9, the review's handoff 2) records it; the W1
  implementer runs the cells. *Check:* that record on #540 or #1307, then AC29 (i), (j) and (k) GREEN on real Windows.

- **B10 GH-497's closed output map (r15, 0monish 4431715705; [owner disposition #497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045), r16) — OPEN; BLOCKS T5, and T0 only on the open parts below (§6). r17: the r16 review's decision 6 keeps T5 BLOCKED and narrows
  the amendment: nothing is declared writable until its grammar, owner, reader and consumer test are approved.**
  *Disposition:* "T5 BLOCKED for the reported first-proof output case". The reply is a new integration-gap
  handoff and does not withdraw GH-497 or reopen the fixed M07 and M08 threads. #1172 stays DRAFT / DO NOT
  MERGE, and prior source-contract approvals and docs-only CI establish no runtime product PASS. Q14, B9,
  Q15 and Q16 stay open: the reply says it does not decide them.
  *B10.1 keys, settled:* `windows.<w>.preload` and `web` each need an explicit decision row with meaning,
  source file, approved grammar and live reader or none, owner, test ID, and WRITTEN, NOT WRITTEN or
  BLOCKED; a required artifact path does not automatically become a writable key; no key is invented to
  make a fixture work. W1's rows, for those two and every other key W1 has writing, are §4.8 **Output
  decisions**. *Applied:* the report's site list was never read from the manifest, so it reads NOT WRITTEN;
  r17 moves the preload path into the proposed `sites[]` row, BLOCKED with it (§4.8). *Found by r16's sweep:* W3 defines the window's entry by "W1's window mapping", and that mapping writes
  no such key, so the entry has a BLOCKED row of its own; it was not in W1's ask on #497. *Open:* the
  GH-497 owner records the rows; #1192 names the entry's source; GH-484/GH-467 confirm preload semantics and
  GH-473/GH-499 and the boot/resource owner confirm the web-resource and entry-layout requirements; a
  field that truly belongs in migrated output needs "a narrow owner-reviewed amendment".
  *B10.2 execution, settled:* W1's recommended (a)(ii), "`--write` runs the function", is refused. No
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
  that is W1's reading for this owner, not a decision (r17r). The second condition needs run-time evidence, so it is a T2 receipt item:
  Bun's `__dirname` spelling against the admitted root (§4.8 **Path rule**) and the staged layout. Today
  `stage_dev_boot` stages only the configured entry, optional renderer and transport (#1172 `2044f22e`
  `docs/specs/gh497-first-proof-migration-output.md:85`), so the pinned draw.io's `electron-preload.js` is absent from
  the stage and its window would be refused at AC14 until GH-497 M17's delivery owners stage it (AC46). *Re-map
  rule (r17, for this owner to record):* after a source edit `keld migrate` never guesses which old site a new
  position is; a changed site set gets `channels: []` until it is reviewed (§4.8 **Window identity**).
  *B10.3 computed channels, settled:* each computed channel is UNENUMERABLE, recorded with caller and
  registration locations; only an independently reviewed exact literal, with a matching implemented
  dispatch method and an authenticated Host window/document principal, can grant; a source string, run-time
  expression, synthetic demand trace or `el:*` cannot. *Applied:* §4.8 **Grants**, AC13, AC45, and
  `reachableSinks` loses its wildcard. *Effect on T6:* draw.io's generated `channels` is `["el:rendererReq"]`
  and the other 23 literal channels are refused unless reviewed (§4.8, §6 T6); `el:rendererReq` authorizes none of
  them (r17, decision 6), and T6 measures the required workflows. *Open:* no approved input carries such a review,
  and under rule 3 none could today (§10 B11). GH-541/GH-552 own that; W1 invents none.
  *Not settled by the reply:* the (a) or (b) form as a whole, since it asks for a narrow amendment where a
  field belongs and otherwise a precise NOT WRITTEN or BLOCKED reason, and does not mention (b); and whether
  GH-497's map binds a Windows migration (`:9`, `:93` say Windows facade acceptance is unknown). The reply
  blocks T5 on that map without stating why, so W1 keeps the fail-closed reading.
  *Where the reply and its sources differ:* (1) its "design and static-scanner rule" link, L47-L49, does not
  hold the rule: L46 says the analyzer is "untrusted static input", and the no-execution text is `:81`
  and `:91`; its other link, L88-L98, covers `:91` only. The rule stands. (2) Its GH-499 A04 link is issue #499, whose
  body has no A04; A04 is PR #1170 `5e6a8269` `docs/specs/gh499-drawio-hand-authored-migration.md:36`,
  which names `ipcMain.on/once/handle` where M07 is method-compatible, and W1 follows M07. (3) Its `web`
  reads as web resources and its owners fit that (GH-473 also names `web.csp` its one CSP source), while
  W1's `windows.<w>.web` holds `csp` and `navigation`, and the reply names neither #541 nor W3 for
  `navigation`. The table gives web assets and each `web` key their own row.
  *Evidence controls:* control 1 is AC43, control 2 AC44, control 3 AC45, and control 4 AC46, a separate
  M17/Host/OS test and not a static pass.
  *Impact:* T5 cannot generate route-D keys, `keld migrate` produces no route-D grant and the Host's
  `channels: []` rule holds, so the gap fails closed; T6 needs T5. *What can proceed:* T0's text, T1, and
  T2–T4 on hand-written fixture manifests (§6 T3), subject to Q17 and Q18. *Owner:* the GH-497 owner
  (0monish) for the table and M01/M07 consistency, with #541 for key grammar (§10 Q2); GH-541/GH-542/GH-552
  retain security admission. *First action:* that owner records §4.8's rows and the `__dirname` reading on
  #497. *Check:* the rows and AC43–AC45 recorded on #497, AC46's receipt at T6, then AC13 and AC39 GREEN.

- **B11 Reviewed channels have no carrier (r17 sweep, found against rule 3) — OPEN; blocks T6, and T0 only on recording
  its owners' answer.** *What:* §4.8 **Computed channels** and B10.3 let "only an independently reviewed exact
  literal" grant a computed channel, and T6 refuses draw.io's other 23 channels "unless an independently reviewed exact
  literal admits it". Rule 3 makes that impossible: the Host checks `channels(w)` ⊆ `verdict.reachableSinks`, and "a
  grant outside that set rejects the window's grants"; `reachableSinks` holds literal sinks only; an attestation never
  widens grants; and the release build recomputes the verdict (§4.8 rule 3). A hand-added `el:isModified-result` takes
  every grant off the window. *Impact:* the pinned draw.io cannot qualify with `el:rendererReq` alone. Its `close` handler
  sends `isModified` and calls `preventDefault` (`electron.js` L959-963 at blob `b57b5e20`), and only the
  `isModified-result` handler (L851) goes on to close; a dirty close needs `saveAndClose-result` (L913) and
  `draftRemoved` (L927). GH-499 A06 names the minimum first-proof set `el:rendererReq`, `el:app-load-finished` and
  `el:isModified-result` (#1170 `5e6a8269` `docs/specs/gh499-drawio-hand-authored-migration.md:38`), and two of those
  need a reviewed literal. *W1's proposal, which approves nothing:* a hand-authored `windows.<w>.reviewedChannels` list in
  `keld.permissions.jsonc`, each item `{ channel, method, registration: "path:line", caller: "path:line",
  preloadDigest, mainDigest, review: "<receipt URL>" }`, and rule 3 amended to `channels(w)` ⊆
  `verdict.reachableSinks` ∪ {each valid reviewed channel}, an item being valid only while both digests equal the
  current ones. It lives in the permissions file because #541 binds grants "from trusted configuration" (#541
  `d7d6c62f` `docs/specs/gh541-channel-grants-navigation.md:122`). `keld migrate` never writes it (M07, #1172 `2044f22e`
  `docs/specs/gh497-first-proof-migration-output.md:31`) and only reports stale items. The amendment keeps rule 3's
  "an attestation **never widens grants**": an attestation still adds no channel, and the only addition is an item
  that names its own channel, method, registration and caller and lapses with either digest; the release
  recompute (AC19 (vii)'s owner) checks that each item's registration is an active literal of a kind its method
  reaches (M07's pairing). Open for those owners (r17r): whether `keld migrate` copies a valid item into
  `channels` or the Host adds the valid items at load; under either, `windows.<w>.channels` itself is never
  hand-edited (§4.8 rule 3's `KELD-GUARD003` bullet). Its evidence chain reuses GH-499
  A04/A06's (an active registration, a demand trace and a Host-observed binding) and its census exclusions (`:96-100`),
  but GH-499's artifact is macOS-only (A02, `:34`), so it is not reusable as it stands. *Also for T6:* GH-497 leaves
  filesystem scopes to separately owned manual work (`:75`), dialog grants are #478's (M08), and draw.io's
  `validateSender` (L694-700) needs a correct `senderFrame.url`, W3's concern. *Owner:* #541 (schema), #552 (evaluator),
  GH-497 (its row: NOT WRITTEN, hand-authored). *First action:* those owners answer on #1307. *Check:* the recorded
  answer, §4.8 rule 3 and the decision table updated to it, and T6 naming its required workflows against it.

**Open questions:**

1. **Q1 (wire, #540) — RESOLVED** by the #540 wire owner (0monish), [#1307 comment 6532691875](https://github.com/gyldlab/keld/pull/1307#issuecomment-6532691875).
   (a) Carriage: unchanged CompatV2 over WebView2 WebMessage strings, top-level event and
   `TryGetWebMessageAsString` only (§4.4, AC26). (b) Order: `bound` answers a verified
   `bind`; the one-time push at `ContentLoading` with a liveness-only `bind` is rejected; an
   early `bind` gets zero buffered work, zero nonce and zero authority (§4.3, §4.4, AC29).
   (c) The `document` nonce is page-readable on route D: a freshness/correlation tag, not a
   secret or authentication; #540 §4.2's "stays private to native/isolated world" is
   forfeited for route D only (§2, §4.2, AC30). (d) `send_records: 1`, the 4,096-byte ceiling
   and one DATA record per direction across the role stay; the same-document second send is
   a dropped call (divergence 11); a second window on the same role is refused by the
   Host/role ledger (AC27); T6 carries the send-capacity qualification gate. No new kind,
   v1 fallback, second decoder or second credit ledger. The decision approves no W1 draft text
   and claims no native Windows acceptance. **Still blocking W1 T2–T4** (not merge-approved
   until all pass): the bind→bound order implemented (T2); real-Windows AC26 and AC27 GREEN;
   the #540 wire vectors (§7) and the CompatV2 `decode_wv_link` integration reviewed; B1's
   separate KEL-142 §5.1 security amendment approved; and every other W1 blocker (B2–B10, Q2, Q14, Q17, Q18,
   Q12 and the per-task dependencies in §6). Staging reading (spec author, r11): the list is
   cumulative per task, not a requirement that T2 wait for T4. Each task merges when the items
   it owns pass: T2 needs the bind→bound order with AC26 and AC29 GREEN on real Windows; T3
   needs T2 and the CompatV2 integration review; T4 needs AC27 and AC30 GREEN. §10 Q17's staging
   question overrides this for T2 and T3 until it is answered. No task enables
   a route-D grant before its own cells pass (§6). Recorded for the #540 owner to correct on
   #1307 if a stricter order was meant. Check: each item recorded on #1307.
2. **Q2 (manifest, #541/#1191; window identity, r17) — OPEN; blocks T2a, T2's other key gates and T5, and T0 needs
   the record (§6).** Keys `windows.<w>.web.navigation` (`allow`, `onLoss`),
   `windows.<w>.preload.digest`, `windows.<w>.preload.verdict` (`digest`, `mainDigest`, `classifier`, `reachableSinks`, `flags`)
   and `windows.<w>.preload.attestation` (`digest`, `mainDigest`, `sites`, `acknowledgedBy`); non-`file:`
   `allow` entries as vetted URL scopes and the `file:` allow forms of rule A″ (W3 B12); all
   under #541's manifest ownership. *r17, window identity:* [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 1, rejects r16's `title` selector, so r16's
   questions about it are withdrawn and §4.8 **Window identity** carries W1's proposal, the creation site. It asks:
   of the #541/#1191 owners, the grammar and reader of `windows.<w>.sites[]` (each row: the site's root-relative
   file, line and column, and that file's per-file SHA-256) inside #541's 64 KiB manifest, and whether a creation
   site recorded there is the binding the approved amendment requires ("The host binds a configured window key to
   a WebView at creation from trusted configuration" and "A renderer cannot supply, rename, or select it", #1123
   `57280204` `docs/specs/gh541-channel-grants-navigation.md:124`; `d7d6c62f` `:122`); and whether an entry name
   may hold any text, since AC1 sets no key grammar. Of GH-531 (F02-T4): the `site` field (§8). Of W3: rule 2's
   "no URL, title or page input selects it" (#1311 `17bc89fb` `docs/specs/gh1185-windows-file-origin.md:1551@17bc89fb1b43c32ec401f78e23c7a7c269f5b3ad`) needs
   no rewording, because a creation site is none of those, and T4's "`WindowRequest::Create` window key" (`:2230`)
   becomes the bound row. Of GH-497: the re-map rule (§10 B10). Of KEL-19: the per-file digest's census (§10 Q15).
   Parked here: §4.8's option (a), a Keld-only `keldWindow` literal with a (key, preload) pair check, as the explicit
   opt-in for bundled mains and for applications willing to edit their source; it needs a `webPreferences` path on
   `Create` and so criterion 40's review. *Impact:* until these owners record the proposal, T2a cannot merge, every
   route-D site is UNRESOLVED with zero grants, and device cells that need a bound entry read blocked (§3
   condition 6); T0's text and T1 can proceed. *First action:* each owner records its part on #1307. *Check:*
   those records, then AC13's and AC14's identity cells GREEN. Decide before T2a.
3. **Q3 — RESOLVED (2026-10-29): `process.contextIsolated` is `false` on Windows route D.**
   Electron reports the frame's `context_isolation` preference
   (`v45.1.0` `shell/renderer/renderer_client_base.cc:236-237`, also bound for sandboxed
   preloads at `shell/renderer/electron_sandboxed_renderer_client.cc:53`), and its
   `exposeInMainWorld` throws "contextBridge API can only be used when contextIsolation is
   enabled" when that preference is false for a window realm
   (`shell/renderer/api/electron_api_context_bridge.cc:1145-1169`; at `v44.2.0` the same
   guard is `lib/renderer/api/context-bridge.ts:3-11`). Route D has no isolation, so the r2
   recommendation (`true`) would report isolation it lacks and mislead an application that
   exposes a privileged API only when isolated. The facade reports `false` and keeps
   `exposeInMainWorld` working: accepted divergence 6 (§4.2), AC23. Applications that fall
   back to `window.x = api` when not isolated behave the same in one realm, and `keld
   migrate` constant-folds the value so it grants only the branch actually taken (AC23(b)).
   #1155 (`process` subset) and #1154 record it in T1.
4. **Q4 — folded into B2** (the tracker text is B2's quoted text).
5. **Q5 (ordering) UNKNOWN:** whether awaiting registration completion before `Navigate` is
   necessary on 156. Probe: 20 runs each way with the AC01 fixture; recorded in the T2 receipt;
   keep the await regardless.
6. **Q6 (`file://` Source) — resolved to FACT by the source probes v1 and v2 (3/3 each,
   156.0.4314.50):** `Source` is the full file URL including path and **follows the history
   URL** (`pushState`, `replaceState`, hash), each change preceded by
   `SourceChanged(IsNewDocument=false)`; an entry query appears in `Source`; a message posted
   immediately after `pushState` may still carry the pre-push `Source`. Decision applied:
   identity at commit by verified resource (W3's served record); per-call `Source` = scheme
   plus tuple origin (`https`) or the one parser's in-root check (`file:`) (§4.4, §4.5, AC16,
   AC20). Still UNKNOWN for the T2 receipt: `IsErrorPage` for a missing
   file. Safety of the path as identity is B6 (KEL-102), not a Source question.
7. **Q7 (`window.keld.invoke` widening):** numeric channels beyond Echo `1` need KEL-142/#508
   grammar; none proposed here.
8. **Q8 — PROPOSED in r3 (rules widened in r3–r5); becomes the decision with exact-content
   approval of this spec (§10 B2):** gating is
   defined as narrowing of what the page can cause or see; the static classifier is
   conservative and flags what it cannot prove (§4.8 rule 2 (a)–(d)); a flagged preload's
   window receives grants only with a developer attestation bound to its digest and the main-code digest that covers every flagged
   site and never widens grants (§4.8 rule 3, AC19, AC32). Keld does not review third-party
   attestations; it reviews the mechanism, and separately the T6 qualification attestation
   (§6 T6). Applied to the qualification evidence: the pinned draw.io preload has seven
   flagged sites (§4.8 table), including the representation-only `watchFile` branch, and
   qualifies only with an attestation for its digest and main-code digest covering all seven. This is a framework
   mechanism; no application exception exists.
9. **Q9 (`keld migrate`):** verb reserved (`verb.rs:75`, KEL-17); T5 needs KEL-17's owner to
   admit the classifier as the first live slice, on top of GH-497's T1 and T2 (§6 T5).
10. **Q10 — moved to B7.** E5 never observed natural late delivery, but its at-risk set was
    empty: that is an untested condition, not evidence.
11. **Q11 (page CSP vs document-created script) UNKNOWN:** probe with `script-src 'none'`
    on the AC01 fixture.
12. **Q12 (inbound channel narrowing; #540/#541/#1191):** under route D the page sees every
    Host→renderer post, including `webContents.send` channels the preload never subscribes
    to — in Electron no renderer code receives those. Candidate: Host-side inbound literal
    grants (channels the preload subscribes to with a literal; `*` when it subscribes to a
    page-chosen channel, as draw.io's `registerMsgListener` does), enforced before
    `PostWebMessageAsString`. B10.3 rules on outbound grants; whether it also bars that candidate's `*`
    is this question's owner's call. Until decided, accepted divergence 4 covers it. Decide before
    T3.
13. **Q13 (browser-process exit terminal; owner #1188/W2) — (a) answered by #1280 r16 D8
    (`be9e9e56`), a named dependency until W2's T3 lands (#1280 merged as `231a212a`); (b) a future
    option.** W1 never applies `onLoss` after `ProcessFailed(BROWSER_PROCESS_EXITED)`
    and revokes at once (§4.5). It reuses W2's `AbnormalExit` terminal instead of adding one. On
    main at `457a9c3b` only an abnormal `BrowserProcessExited` receipt latches it
    (`webview2/mod.rs:2675-2676`), any fault requests exit (`:3272-3274`), and the loop returns
    the typed `LifecycleUnproven` profile failure (`:3381-3386`; `KELD-WV-009`,
    `profile/error.rs:122`). Microsoft: "A single `BrowserProcessExited` event will be raised
    from the `CoreWebview2Environment` too, but the order of these events is not guaranteed."
    At #1280 `95594e88` D8 (3) the receipt latches `AbnormalExit` only for the pid bound when
    it fires, and a receipt for any other pid is foreign and dropped; its disclosed limit says
    "an abnormal exit that fires after its browser's rebind (then a foreign pid) … is not
    reported as abnormal". So if `ProcessFailed` comes first and a `CreateWindow` rebinds the
    barrier to a new browser, the old receipt is dropped and the session does not end on that
    failure. (a) Answered, as a dependency: #1280 r16 D8 (`be9e9e56`) makes `ProcessFailed(BROWSER_PROCESS_EXITED)` for the
    bound browser instance latch `AbnormalExit` at once (at the loop's next `poll`), with neutral text, and allows no
    rebind after it (AC24 cases 14–15, AC28 (b)); W1's T2 blocks on W2's T3, which lands it (§6). (b) Re-creating the controller in place (a
    new controller and document, same logical window, HWND and grants only after independent
    verification) remains a possible future option owned by #1188, not a W1 promise. Check:
    #1280 r16 at `be9e9e56` carries that D8 rule; AC24 cases 14–15 and AC28 (b) GREEN.
14. **Q14 (renderer use of the B21 ticket and fence; owner #1192/#540, 0monish) — accepted as the implementation target by
    the r16 review, pending owner recording and race proof; blocks T2 and T3 until both, and T0 needs the record (§6).**
    *r17:* [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 3, accepts (a), one ticket type whose `work` distinguishes `Renderer` and `Eval`, and (b),
    §4.4's placement, "as the implementation target, subject to owner recording and race proof", with the order §4.4
    **Guard** now states exactly, and adds four interleavings with independent zero-write counters (AC33 (i)). The
    alternative at the end of this item is not taken. The rest is r16's text. The B21 decision ([#1311 comment 6532409232](https://github.com/gyldlab/keld/pull/1311#issuecomment-6532409232)) names W3's eval result only. Its
    transaction has five steps and no Guard call, because an eval result is "not a
    renderer-originated privileged `el:` dispatch" (decision 2). W1 proposes the same ticket type
    and fence for a renderer `send` and floor `invoke` (§4.4), which needs two answers. (a) May the
    ticket's `work` carry renderer work, not only an eval correlation? (b) Is §4.4's Guard placement
    acceptable? The facts for (b). Decision 1: "Never hold it across socket I/O, a callback,
    blocking Guard/Bun work, or an awaited queue slot." #1191 `4f246a75`
    `docs/specs/gh552-exact-channel-grants-guard.md`: stale identity returns its own category
    "**before** selecting an absent-grant error" (`:147`); the comparison comes before
    `dispatch_privileged` (`:148`); "Only the Allow closure can begin the original app-link write"
    (`:149`); AC8 orders revocation against admission, with zero Bun writes when revocation wins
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
    evaluator (#1191 AC6's warmed Allow does not allocate; that it never blocks is INFERRED, it is
    an open draft), and the STA then waits on the fence for the evaluator's length, which #1191's
    "Never block the UI/navigation owner under a lock while waiting on Bun, Writer queue, callback
    or socket I/O" (`:151`) would also have to allow. AC33's cells hold under either answer; the
    alternative merges two of its mutants. If (a) is refused, W1 needs its own ticket type over the
    same fence. Check: the owner's record on #1307 or #540, AC33 (i) GREEN in pure Rust, and W3's §4.7 naming the shared type.
15. **Q15 (input census; owner KEL-19, with KEL-17) — OPEN; blocks T5, not T0.** *r17, [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287),
    decision 7:* one read-only, KEL-19-owned declaration census, using the verified project entry and packaging
    declarations and all declared preloads as data; the future build recompute and migration consume the same
    authoritative input set, and source and preload changes invalidate its digest; no `keld.build.ts` (M10), no old
    output as an input, and no hash of the entire tree with build artifacts and VCS history, so option (b) below is
    withdrawn; a preload emitted only after bundling has no valid digest at migration time and fails closed until
    packaging provides the real bytes; "Owner approval of the census schema is still required" before T5's release
    path. *Found in r17:* KEL-19 owns `keld build` and `ext` (`crates/keld-cli/src/verb.rs:60` at `457a9c3b`) and has no
    census of application inputs (FACT: `mainDigest` and such a census appear only in this spec). GH-497 M17's delivered
    set, "Required entry-relative sibling code, preload and assets" (#1172 `2044f22e` `:41`), belongs to the boot and
    package owners, so a declarations-only census and that set could become two lists with two owners (INFERRED).
    One list is required; whether KEL-19 or the boot owner owns it is UNKNOWN, and W1 asks both. The census also holds
    every file that holds a creation site, whose per-file digest §4.8's rows carry (r17). `mainDigest`
    needs one input census that `keld migrate`'s analysis and `keld build`'s recompute both read
    (§4.8 rule 3), independently owned and approved by KEL-19, with **no new first-proof migrate
    write**. GH-497 M10 forbids generating `keld.build.ts`, printing "not generated: keld build is
    reserved (KELD-CLI-045)" (#1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:34,73`), so r14's recommendation that
    `keld migrate` write the list there is withdrawn (r15, 0monish 4431715705). At `457a9c3b`
    `keld build` is a reserved verb (`crates/keld-cli/src/verb.rs`), and neither a list schema nor a
    reader for such a file exists. *Impact:* T5 can test the digest function with a fixture list,
    but the real list, and with it every flagged window's release grants, waits on this; the Host
    half (T3) and T4 do not. Whichever list KEL-19 approves, it holds every declared preload and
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
    defined; until then such a window fails closed at AC14. Its source files are inputs and stay in
    `mainDigest`; only the emitted file, which does not exist at migrate time, does not. A stale
    emitted file that does exist is read and hashed, and a clean checkout then disagrees: the
    exception opens no way past the digest. *Check:*
    KEL-19's approved census names the list, T5 calls it, and AC39 is GREEN on it.
16. **Q16 (endpoint codec codes; owner #1190 with the error-registry owner) — OPEN; blocks T4, not
    T0.** §4.4 rule 5 needs a closed set, and #1190 has none yet: "Existing canonical
    error-registry owner must allocate noncolliding `KELD-COMPAT-*` codes with fix text **before
    implementation**; this draft does **not** reserve a number or reuse COMPAT-001..009" (#1190
    `115af9ac` `docs/specs/gh544-endpoint-value-codec.md:235-238`). `KELD-COMPAT-010` to `012` are
    taken too at `457a9c3b` (`docs/engineering/keld-error-codes.md:859-871`). *Impact:* AC36, and
    the exact code in AC34 and AC37 (g), cannot run; T0 to T3 can. *Needed:* the numbers, and how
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
    the error-registry owner (r17, §10 B9):* the code of §4.4's startup failure, which B9's exhausted budget also
    raises; no registry entry covers it. T4 and AC36 stay blocked until the owner records the codes and the mapping.
    *Check:* the registry lists the codes, and the generated mapping and its drift test are recorded on #1307. AC36
    proves the rule at T4 and cannot close this question, because T4 blocks on it.
17. **Q17 (response matrix; owner #540/#1095, 0monish) — OPEN; BLOCKS T2 and T3, and T0 needs the answer; r17 applies the r16 review's decision 2.**
    *Disposition:* [#540 comment 6544878084](https://github.com/gyldlab/keld/issues/540#issuecomment-6544878084): "BLOCKED for T2/T3", a contract clarification
    request and "not a report of an executed KELD exploit". W1's recommended option (a), "accept step 3a as
    written", was **not** accepted: the reply says not to apply one "never reply to duplicates" rule to all
    message kinds, and asks GH540's owner to "Record an explicit response matrix by message kind and state".
    *Settled:* (1) a duplicate, stale, unknown or wrong-direction consumption receipt releases zero further
    credit, and `Released` acknowledges bounded handling, asserts nothing was freed and is not acknowledged;
    (2) one `Deliver` correlation has one terminal, the first wins, no second terminal or retry follows an
    unknown outcome, a retired link may close with no on-wire response, and physical charges stay until the
    owning work quiesces; (3) repeated listener registration is not a duplicate transport receipt; (4) no
    duplicate-reply suppression rule may land without its kind and state. The first three hold at #1122
    `d9211a96` (`docs/specs/gh540-compat-ipc.md:321-322,531-536,647-649`); the fourth is the reply's own
    instruction. Prior documentation and CI checks are no end-to-end native PASS, and the draft and no-merge
    restrictions stay. Page-side suppression is split out: §10 Q18.
    *Not decided:* a raw duplicate of a live renderer `message` or `request`. The reply speaks to
    `ReleaseConsumed`, `Deliver` and listeners and names neither form, so step 3a is neither accepted nor
    refused. Still open with it: the four readings of #1122 `d9211a96`, namely that `:603`'s "Bounded typed
    refusal" need not be a post, that `:190`'s "non-reusing" lets a refused or skipped number stay spent,
    that "one terminal per sequence" (§10 Q1 decision) allows a `Spent` refusal after a finished number's
    terminal (moot in r17: no used number gets a refusal), and that `:165`'s exhaustion may be reached by one raw post and holds per form; and the
    consequence that a facade call lost because a raw post took its number (AC38 (d)) sits outside Q1 (d),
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
    document's end (§4.3, divergence 7, AC38 (f)); no success, replay or second clock hides it. The separate kinds stay
    separate (rows c3, r1–r3, d1, l1): a duplicate renderer `consumed` posts no ACK and frees no extra event credit; a live
    `ReleaseConsumed` CALL gets `Released` even for a nonmatching charge and frees nothing extra; `Deliver` has one
    canonical correlation terminal; listener registrations are not wire duplicates. AC41: route D has one shared realm, so
    its Windows negatives are current versus other document, stale epoch, foreign frame and wrong direction, and AC41 does
    not prove two-world isolation. Still for the #540 owner: the merged row s3, the open readings below, row s8's charge
    for a fence-proven role retirement, row d3's release at revocation against `:322`'s hold until quiescence, and §10
    B9's two-post budget.
    *W1's proposal:* §4.4's response matrix, which is W1's until the #540 wire owner records it. It reuses
    the parser, correlation and ledger, and step 3a is its row s3 (r17), keyed by kind and state.
    *Options for row s3:* (a) **Recommended:** no post, as proposed: unchanged wire, no new code, no CONTROL
    post per duplicate, and the bridge's matcher stays one line. (b) Require a post, which decision 2 allows only if the #540 owner
    specifies and proves a distinct, unambiguous response rule that preserves the single terminal: the refusal of a live
    duplicate then needs a distinct registered code the bridge ignores, which adds a registry allocation, a
    bridge branch and a CONTROL post per duplicate. Until that owner does, r17 posts nothing for a used number. AC38's zero-write,
    settlement and `recordBusy` observables for (b) and (c) hold under either option; their zero-post counts
    hold under (a) only.
    *Where the reply does not map onto route D:* (1) `ReleaseConsumed`, its item 1, is the Bun→Host CALL for the
    renderer→Bun ledger (`:321`), while its first test is about a delivery's `consumed`, a WebMessage form in
    the other direction. The rule that covers `consumed` is `:531-533`, inside the reply's own §4.8 link. The
    matrix keeps them apart (rows r1–r3, c1–c8). (2) "Wrong world credential" and "true recipient-world receipt" have no referent:
    route D has one realm and one page-readable nonce per document (§2, Q1 (c)). The falsifier it cites,
    [comment 6392390082](https://github.com/gyldlab/keld/issues/540#issuecomment-6392390082), is a read-only
    request about a two-world macOS design it calls "proposed, still requiring GH540's explicit approval".
    AC41 runs what can be meant here: another live document's valid nonce, a frame, a stale nonce and a
    wrong direction. That mapping is W1's and needs this owner's confirmation. (3) The gate names T2 and T3,
    but its three tests need `event` and the facade, which land in T4a and T4b (AC40–AC42): they cannot run
    before T4. (4) The gate's "Q1 scope decision" is GH-467's Q1, not this section's Q1, which stays RESOLVED.
    *Staging:* until this owner says otherwise, W1 reads the gate fail-closed: T2 and T3 do not merge until
    the matrix and §10 Q18 are recorded and AC40–AC42 are GREEN, so T2, T3, T4a and T4b land as one stacked
    train. **Recommended instead,** and the r16 review's decision 2 now recommends it too, with its conditions: T2 and T3
    infrastructure with no enabled route-D grant merges only after its own AC33, AC35, AC37 and AC38 controls pass and the
    owners accept the corrected matrix; AC40–AC42 gate T4 and any facade-enabled release; if the #540 owner keeps the
    stricter gate, the stacked T2/T3/T4 train stands. Nothing is unblocked by a draft table, this spec's included. The
    reading is still the #540 owner's to record, and §10 Q1's staging reading yields to it.
    *Impact:* T2 and T3 cannot merge step 3a or claim acceptance. T0's text, T1 and §4.4's matrix as a
    proposal can proceed. *Owner:* the #540 wire owner. *First action:* that owner records §4.4's matrix on
    #540, corrected as needed, and rules on the merged row s3, the open readings, rows s8 and d3, AC41's mapping and the staging
    question. *Check:* that record, and AC33, AC35, AC36, AC38, AC40 and AC41 GREEN under it.
18. **Q18 (page-side call suppression; owner GH-467/GH-484, #1154/#1155, with KEL-142) — option (a) accepted by the r16
    review, pending the GH-467/GH-484 security owner; blocks T2 and T3 under the #540 reply's gate until that owner
    records it, and T0 needs the record.** *r17:* [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 5, accepts (a) "as an explicit route-D
    availability limitation, pending the GH467/GH484 security owner": Host admission cannot force a call the page never
    issues; Keld promises no delivery, no preload-world confidentiality and no genuine Host success from a page-local
    return value; AC42 must still show no unauthorized Host effects, no Host-forged terminal, no replay, and bounded
    charge and retirement; this stays distinct from Q17's posted raw duplicate; and it approves nothing about macOS Option
    A, route B, or B1/KEL-142's separate Windows security amendment. The rest is r16's text. Split from Q17 by that reply, which asks this
    owner to state "whether this deliberate page-side call suppression is an accepted availability limitation
    of the fixed four-method facade" or the first proof "requires a revised page-to-preload
    publication/delivery contract". *What:* a page-side wrapper or script can intercept a call before the
    preload receives it. The reply says this is not proof that Host authentication failed. *Why the two
    cases differ:* in AC38 (d) the preload ran and the bridge posted, a raw post had taken the number, and the
    Host holds that post, so the loss is a sequence question (Q17, divergence 7). Here the call never reaches
    the preload, no post exists and the Host sees nothing (AC42, divergence 12). *Route-D facts:* page and
    preload share one realm, so no page-to-preload carrier exists to fail; the "four fixed page-callable
    methods" are GH-467's macOS Option A (#1154 `84fe903e` `docs/specs/gh467-contextbridge-ipcrenderer.md:164,742-756`), and the
    reply's "no approved general raw-page native endpoint" is not route D's position, where a raw page reaches
    the Host through `chrome.webview.postMessage` by design and every call is authenticated there, under the
    separate amendment of B1. *Options:* (a) **Recommended:** accept it as an availability limitation on
    route D. Divergence 12 stands, AC42 proves zero unauthorized effects, no forged success, no replay and no
    unbounded credit, and the receipt puts deliberate suppression outside the first-proof availability claim.
    It costs one scoreboard entry and promises nothing new; a page that declines to call behaves the same on
    every engine, and the isolation route D gives up is already the proposal in B2. (b) Require a revised
    page-to-preload contract: on WebView2 no supported API separates the worlds (§4.9), so this means route B
    behind a `debugger;` pause, which has no approved spec, plus GH-484/KEL-142 review of the carrier; a hostile
    page could still decline to call, so the limitation would narrow, not end. (c) A Host or preload watchdog
    for expected calls: rejected, because it would promise delivery of a call never issued, and a page can
    satisfy it. No option may promise delivery of a call never issued, add a privileged page-world handler or
    extend GH-467's Q1 silently; any new carrier needs GH-484/KEL-142 review, GH-540 stays the sole
    transport and credit owner, and GH-542 and GH-552 keep native-document and exact-grant admission. *Impact:* T2 and T3 stay blocked under the reply's gate; T4b's AC42 can be
    written either way, and only its last receipt line depends on the answer. *Owner:* GH-467/GH-484.
    *First action:* that owner records (a) or (b) on #484. *Check:* the record, then AC42 GREEN and the
    T1 entry for divergence 12 under (a).
