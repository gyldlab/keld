# GH-1184 design part 8

Part of: [index](index.md)
Owns: Section 4 design: 4.8 mapping and classifier, second half

## 4. Design: 4.8 mapping and classifier, second half

- *Count only page-input-dependent branches (r12).* Rejected (r13, 0monish 4429155170): a gate on
  private state (`if (unlocked) send('delete-all', ...xs)`) reads no parameter, so the site would
  pass as pass-through and be granted, and a raw same-epoch `send` would reach the handler that
  the exposed function withholds (AC-31).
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
  0monish 4429155174).* Rejected: payload bytes are Host-opaque (#1190; #1122 `d9211a96` `docs/specs/gh540-compat-ipc.md:195@d9211a96516e90a3f48effff8184d31238d3d040`: "Contents
  are opaque to Rust"), so a Host check needs a second value decoder in Rust, which #540 and #1190
  forbid. It would also cover arity only: the rule (a) transforms and preload-assigned fields, and
  the main-dependent claims of rules (b) and (c), stay attested. The Bun-side form is the
  parked item below; neither replaces rule 3's binding.
- *Flag only non-literal `process.argv` reads.* Rejected: argv content comes from the main
  process's `additionalArguments` and is page-visible under route D (§4.2 divergence 3); how
  the preload indexes it has no bearing on whether it is secret.
- *Argument templates enforced by the Bun-side `ipcMain` facade* (arity, constant and
  truncation checks on decoded arguments; they check argument shape, which `keld-guard` does
  not, so they would not duplicate it): parked for T-0. They would mechanically restore the
  commonest narrowing classes, but they do not cover transforms, preload-assigned fields,
  inbound data or argv, and they need #1154/#1190/#541 sign-off and their own spec. For the
  pinned draw.io preload they would discharge only L111–114 and part of L102. **Decision
  trigger:** T-5's corpus run (#496, #587) reports flags by class; if constant, omitted or
  truncated arguments are the only flag class for at least the share of preloads the #1154
  owner sets at T-0, templates become a release blocker with their own spec.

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
| F-P | `prefixed: (c, ...xs) => send('app:' + c, ...xs)` | narrowing (channel computed from page input) | flagged (a); UNENUMERABLE, adds no sink and no grant (§10 B-10.3) |
| F-Q | `save: (m, ...xs) => { delete m.extra; send('save', m, ...xs); }` | narrowing (delete on page input) | flagged (a) |
| F-R | `deleteAll: (...xs) => { if (unlocked) send('delete-all', ...xs); }`, with `button.addEventListener('click', (e) => { if (e.isTrusted) unlocked = true; })` | narrowing (private-state branch; no page-input data flow) | flagged (a) (AC-31) |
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
| F-O | `if (process.contextIsolated) contextBridge.exposeInMainWorld('api', { priv: (...xs) => send('priv', ...xs) }); else window.api = { pub: (...xs) => send('pub', ...xs) };` | branch on isolation; constant-folded to `false` | not flagged; `reachableSinks == ["el:pub"]` (AC-23) |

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
  refuses a verdict whose `digest` differs from `preload.digest` (AC-19 case vi), and a release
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
  **Computed channels** below impossible; §10 B-11 proposes `channels(w)` ⊆ `verdict.reachableSinks` ∪ {each
  valid `reviewedChannels` item} for its owners, and until they record it the rule stays as written.
- A verdict with non-empty `flags` requires `preload.attestation` whose `digest` equals
  `preload.digest`, whose `mainDigest` equals `verdict.mainDigest` and whose `sites` cover every
  flag (AC-19, AC-32); an attestation bound to another digest of either kind is refused. `acknowledgedBy` is a developer acknowledgement and conveys no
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
  (§10 Q-15) as a read-only census: no file `keld migrate` generates defines it, and the classifier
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
  (`keld.config.ts`, `package.json`, and a root `tsconfig.json` it edits; #1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:50-62@2044f22e768cbe689d64a50020ac88a1ed3f2424`,
  `docs/specs/gh497-first-proof-migration-output.md:73@2044f22e768cbe689d64a50020ac88a1ed3f2424`) carry no digest and
  stay in if they are inputs, so `--write` computes `mainDigest` after its other writes, default
  analysis computes it read-only over the same planned bytes and labels it planned, and a second
  run over an unchanged tree reproduces it. `mainDigest` is SHA-256 over the sorted (UTF-8
  byte order) lines of root-relative `/`-separated path and file SHA-256; one function computes it.
  **Who computes it (r15).** At migration analysis, `keld migrate`'s analyzer reads the inputs and
  writes and runs nothing (M01). At release, the recompute of point (2) below runs through
  KEL-19's `keld build`. Both call that one function over KEL-19's census, so once §10 Q-15 lands a
  tree holding only GH-497's three outputs has a reproducible digest (AC-39 runs on a fixture list
  until then). It is not `keld-pack`'s package
  digest, whose input contains the manifest that would record it.
  Enforcement reuses rule 3's two existing points and owners, the Host's digest check and the
  release recompute, and adds no hashing at boot: (1) the one currency predicate, the Host's
  (T-3) and `keld migrate`'s (T-5), refuses an attestation whose `mainDigest` differs from
  `verdict.mainDigest`: `channels: []`, typed error, fix: re-attest; (2) the release recompute
  (AC-19 (vii)'s owner, T-5, called from KEL-19's `keld build`) refuses to package a window whose
  recorded `verdict.mainDigest` differs from the input set. It runs on `keld build`'s private
  staged copy of the inputs and of every declared preload, the bytes the bundler then reads, so a
  file edited after the check cannot reach the package, and a declared preload readable in only
  one of the two runs changes the digest, so the recompute refuses it. Nothing after `keld build` re-checks: signing rewrites package bytes,
  not inputs, and post-package tamper stays §10 B-4's. Mismatch invalidates the attestation and the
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
  developer's explicit re-acknowledgement (its form is T-5's) writes the new
  `attestation.mainDigest`. An unflagged window has no attestation, so re-running `keld migrate`
  renews its verdict with no review.
- `KELD-GUARD003` stays #1191 AC-5's frozen wire error for every `ChannelForbidden` denial,
  route-D windows included: same variant, code, kind, fix text ("Add `{channel}` to this
  principal's channels list in keld.permissions.jsonc.") and `CallError` mapping (r10,
  0monish 4427025547; #1191 `4f246a75` `docs/specs/gh552-exact-channel-grants-guard.md:48@4f246a7501b87e15b569d60debabac18944bb15d` (AC-5) and `:140`; `keld-guard` `crates/keld-guard/src/lib.rs:392-394@457a9c3b37f71179f167bd1f8c706c461cc4c479`, asserted at `crates/keld-guard/tests/acl.rs:562-574@457a9c3b37f71179f167bd1f8c706c461cc4c479`, at `457a9c3b`).
  The route-D guidance — re-run `keld migrate`, which regenerates the verdict and grants;
  do not hand-edit `windows.<w>.channels` — lives only in trusted tooling output: `keld
  migrate`'s report for each route-D window (AC-9). A hand-added channel outside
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
Keld's own qualification claim: the T-6 attestation for the pinned qualification application
is authored by the W1 implementer and independently reviewed under the permission-model gate
as qualification evidence (§6 T-6), because Keld publishes a result that rests on it.

Qualification evidence, stated plainly. Rule 2 applied to the pinned draw.io preload
(`jgraph/drawio-desktop@2edf9fb9`, `src/main/electron-preload.js`, blob `44f2f22f`, read
directly) flags seven sites. r13's default adds none: every extra statement on an
exposure-to-sink path is inside `request` (L89–103, L96 among them), already flagged;
`sendMessage` (L111–114) is the sink alone and keeps its truncation flag; both
`exposeInMainWorld` calls (L87, L125) are unconditional, with no top-level `return` or `throw`
before them; and L46's `if` guards no sink. Its main-process counterpart is `src/main/electron.js` (blob
`b57b5e20`) at the same commit.

### 14–15
- **Code:** `process.argv.find((a) => a.startsWith('--initial-adaptive-colors='))`
- **Rule:** (c)
- **What the T-6 attestation must establish:** the value is one of three UI modes (validated L21; set by `electron.js` L707–711), not a secret
### 61–75
- **Code:** `on('mainResp', …)` routes by `resp.reqId`, passes `resp.data` or `resp.msg, resp.e`
- **Rule:** (b) field-selected
- **What the T-6 attestation must establish:** the page initiated every request and, under route D, reads every `mainResp` post anyway
### 77–85
- **Code:** `on('fileChanged', …)` looks up `resp.path`; forwards `curr, prev` only if a listener exists
- **Rule:** (b) filter
- **What the T-6 attestation must establish:** events dropped are only for paths the page never registered
### 89–103
- **Code:** `request`: L91 `msg.reqId = reqId++` (preload-assigned field); L96–100 page-input branch deleting `msg.listener`; L102 `send('rendererReq', msg)` forwards `msg` only
- **Rule:** (a)
- **What the T-6 attestation must establish:** L91: `reqId` only correlates replies — under route D the page can choose it (in Electron it cannot), affecting only its own reply routing; L96–100: removes a function that cannot cross IPC (below); L102: the `rendererReq` handler declares only `(event, args)` (`electron.js` L4431)
### 104–110
- **Code:** `registerMsgListener`: `on(action, (event, args) => callback(args))`
- **Rule:** (b) truncated
- **What the T-6 attestation must establish:** trailing payload arguments, if the main process sends any, become page-visible under route D
### 111–114
- **Code:** `sendMessage`: `send(action, args)`
- **Rule:** (a) truncated
- **What the T-6 attestation must establish:** the page can add trailing arguments under route D; each handler a reviewed literal reaches must ignore them, and none is reachable through this sink until one exists (§10 B-10.3)
### 115–121
- **Code:** `listenOnce`
- **Rule:** (b) truncated
- **What the T-6 attestation must establish:** as L104–110

Not a flag: L46–55 (a `navigation` listener vetoing `about:`) is reported as replaced by the
Host navigation policy (§4.6, AC-10); L12–38 seed `localStorage` (no IPC).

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
arguments; that is what the T-6 review reads, and it is not established here. Under GH-497 M07 and
the owner's B-10.3, `sendMessage` (L111–114) adds no grant: of the pinned main's 24 active literal
`on`/`once` channels (14 `on`, 10 `once`, counted comment-aware), only `rendererReq` has a literal preload
sink, so the generated `channels` is `["el:rendererReq"]`. Which of the other 23 draw.io's required
behaviour needs is T-6's to show, and is not established here either (§6 T-6). Under r17's proposed identity (§4.8 **Window identity**) its four
sites (`electron.js` L748, L1084, L1401, L3081) name one preload file, but r17's one-entry claim for them (four
`sites[]`) does not hold under §4.8's own rules (r17r). L1084, L1401 and L3081 write S1 as
`webPreferences.preload` in their own object-literal argument. L748 receives `options`, built by
`Object.assign({…}, opt)` (L714-733) and written again at L743-746, a tie §4.8 item 7 does not cover, so L748,
the main window, is UNRESOLVED / NOT WRITTEN unless the GH-497 owner admits a form that covers it (§10
B-10.2); its `opt` could also replace `webPreferences` whole at run time, which divergence 13 ignores. The
other three load different entries (`vsdxImporter.html` at L1470, `export3.html` at L3100; L1084's window
loads none, the file's only other `loadURL` being L777's), so whether they form one entry turns on the entry
resource, whose row is BLOCKED. Their `__dirname`-joined preload path counts only under §10 B-10.2's two
conditions, and until §10 Q-2's owners record the proposal all four are UNRESOLVED with zero grants.

**Grants.** For window `w` with preload `P` (verdict pass-through):
`channels(w)` = the union, over each supported main-IPC sink `s` reachable from `P`'s
exposures, of (literal channels `s` can carry) **∩** (literal channels of the `ipcMain`
registration kinds `s` dispatches to). Today `s` is only `send`, whose kinds are `on`/`once`:
`channels(w)` = (`send` sink channel literals) ∩ (active `ipcMain.on`/`once` literals). When #1154
implements `invoke`, it adds (`invoke` sink channel literals) ∩ (`ipcMain.handle`/`handleOnce`
literals); `sendSync` and `postMessage` would pair with `on`/`once`. An unsupported or
non-main-bound method contributes nothing.
**Computed channels (r16, [#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045), B-10.3).** A sink whose channel is not a
literal at the call, whether page-chosen (F-B, draw.io's `sendMessage`), computed from page input
(F-P) or any other run-time expression, is **UNENUMERABLE**: the report records its caller and its
candidate registration locations, and it adds no channel, no `reachableSinks` entry and no wildcard.
Only an independently reviewed exact literal, with a matching implemented dispatch method and an
authenticated Host window/document principal, can grant. A source string, a run-time expression, a
synthetic demand trace or `el:*` grants nothing (M07, #1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:31@2044f22e768cbe689d64a50020ac88a1ed3f2424`; GH-541/GH-552 own channel
admission and GH-542 native document identity). No approved input carries such a review yet, and W1
invents none: until those owners name one, that set is empty and each such channel is refused
`KELD-GUARD003` at run time. Rule 3 as written would reject a window carrying one anyway; §10 B-11 holds W1's
proposal for that (r17).
The report names every `ipcMain` literal left ungranted and why (for example
`invoke`-only, unsupported on route D). The #1154 revision that adds `invoke` must also make
sinks and grants kind-qualified (or add a Host-side kind check) and record
`verdict.reachableSinks` per kind: today an `el:<c>` grant and a `reachableSinks` entry carry no
kind, so neither distinguishes a `send` from an `invoke` on that channel. Dynamic
`ipcMain` names are reported ungranted. The report also lists every preload read of
`process.contextIsolated` (AC-23). A sink reachable only from preload-private code adds no grant and the report names it, so the
preload's own call is refused rather than a raw page post gaining it. A flagged `P`
**without** an attestation for its
digest and main-code digest yields `channels: []` and the report line `✘ preload has N flagged sites that may
narrow authority or hold Host-delivered data (<file>:<line> <rule>, …) — unsupported on Windows route D without an attestation for digest
<d> and main digest <m>; escalation: route B (no approved spec)`. A flagged `P` **with** a matching attestation
yields the same intersection as a pass-through `P` — never more. `keld migrate` writes
`windows.<w>.preload.digest` (SHA-256 of `P`'s bytes, #1155 AC-8 digest),
`windows.<w>.preload.verdict` (`digest`, `mainDigest`, `classifier`, `reachableSinks`, `flags`) and, when the developer supplies
one, `windows.<w>.preload.attestation`; the Host applies rule 3 (AC-14, AC-19). Before release
reliance, run across the compat corpus (#496, #587) and record false positives/negatives.
