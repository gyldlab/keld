# GH-1184 design part 7

Part of: [index](index.md)
Owns: Section 4 design: 4.8 mapping and classifier, first half

## 4. Design: 4.8 mapping and classifier, first half

### 4.8 `keld migrate`: window mapping, classifier, grants

**Output contract (r15, 0monish 4431715705).** Approved GH-497 owns what `keld migrate` may write,
and this spec adds no file to that set. Default `keld migrate` only inspects and reports; a file
changes only under `--write`, with a preimage and rollback (#1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:25-26@2044f22e768cbe689d64a50020ac88a1ed3f2424`), so
"writes" and "re-run" below mean `--write`. The output set is `keld.config.ts`,
`keld.permissions.jsonc` and `package.json` (`:50-62`; architecture 04 §2 at `2044f22e`), plus one
approved reversible removal, a root `tsconfig.json` `compilerOptions.paths.electron` if present (`:73`). `keld.build.ts`,
`keld.compat.ts`, a Bun `bunfig.toml` alias and tsconfig/jsconfig Electron mappings are **not
generated** (M10, `:34`, `:73`), and nothing in this spec reads one. The map's one `windows.<w>` row is
`channels` (`:58`). `$keldWindowChannelGrants`, `windows.<w>.preload` and `windows.<w>.web` are not in
it, so T-5 cannot write them until §10 B-10 clears: every sentence below that has `keld migrate` write
one states T-5's target under that amendment, not a permitted first-proof output. **Output decisions**,
below, gives each key its row.

**Window mapping.** Each `new BrowserWindow(opts)` expression in the main process whose position
`keld migrate` can prove statically is a **site**, and each site maps to at most one `windows.<w>`
entry. `keld migrate` declares the `electron` package dependency, the sole resolver (#1172 `2044f22e`
`docs/specs/gh497-first-proof-migration-output.md:33@2044f22e768cbe689d64a50020ac88a1ed3f2424`,
  `docs/specs/gh497-first-proof-migration-output.md:60@2044f22e768cbe689d64a50020ac88a1ed3f2424`), and does not rewrite application source, so
the Host must recognise the site from what it receives at run time.

**Window identity (r17; [#1307 comment 6546139287](https://github.com/gyldlab/keld/pull/1307#issuecomment-6546139287), decision 1; W1's PROPOSAL, which the GH-541/GH-1191, GH-531 (F02-T4), GH-497, KEL-19 and W3 owners must record before T2a, §10 Q-2).**
The review rejects r16's selector: "Do **not** approve `w = "t:" + title` as an authority selector merely
because the Host computes it." A title Bun main derives from page input lets that page indirectly select
another entry's grants or navigation policy, against #541's binding "from trusted configuration" (#541
`d7d6c62f` `docs/specs/gh541-channel-grants-navigation.md:122@d7d6c62ff987b7342198790d7f595aa77fe6855a`) and W3 rule 2's "no URL, title or page
input selects it" (#1311 `17bc89fb` `docs/specs/gh1185-windows-file-origin.md:1551-1552@17bc89fb1b43c32ec401f78e23c7a7c269f5b3ad`), and an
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
   (`docs/specs/gh531-window-registry-close-state-machine.md:445-448@457a9c3b37f71179f167bd1f8c706c461cc4c479`). The field still needs a GH-531
   F02-T4 amendment: its name, a length bound (only `MAX_FRAME_LEN`, 16 MiB, bounds it at the pin,
   `crates/keld-ipc/src/lib.rs:113@457a9c3b37f71179f167bd1f8c706c461cc4c479`, while a Windows path can reach 32,767 UTF-16 units), a golden
   vector, the end of `WindowRequest`'s `Copy` (`crates/keld-ipc/src/window.rs:115-127@457a9c3b37f71179f167bd1f8c706c461cc4c479`) and the adoption
   comparison of criterion 46 (below).
3. **Host.** The Host takes the file through `keld_guard::preload_rel`'s path rule (below): the root's
   components compared with keld-guard's one component equality, the rest kept as exact bytes. A
   relative path, one outside the admitted root, and one that is not a census file holding a row (for
   example a name an inline source map produced) have no row and fail closed. The Host looks the site up
   in `windows.<w>.sites[]` (grammar and reader #541/#1191, inside #541's 64 KiB manifest,
   `docs/specs/gh541-channel-grants-navigation.md:119@d7d6c62ff987b7342198790d7f595aa77fe6855a`). Each row also carries the containing main file's **per-file** SHA-256, which the Host
   verifies at `Create` by reading that file through W3's opener. It is not `mainDigest`: that digest
   covers every input, so any edit would invalidate every row, and the Host cannot recompute it (rule 3
   below). Nor is it GH-497 M15, which is launch-wide installed-graph admission (#1172 `2044f22e`
   `docs/specs/gh497-first-proof-migration-output.md:39@2044f22e768cbe689d64a50020ac88a1ed3f2424`,
   `docs/specs/gh497-first-proof-migration-output.md:79@2044f22e768cbe689d64a50020ac88a1ed3f2424`), not a row binding. Residual: the Host
   hashes the bytes on disk, not the bytes Bun evaluated (UNKNOWN on a strict profile). For a main Bun runs
   through a linked or external source map they differ (FACT, W1 r17r probe: the site names the map's original
   file at `2:8`, and the bundle itself at `49:10` once the map is gone), so a stale bundle or map selects a row
   whose code the bundle does not hold; that is drift in main, not page input, and T-2's receipt records it.
4. **Preload.** The Host loads the **row's** configured preload through W3's opener at its `rel` and
   verifies its digest (**Collisions**, AC-14). A preload path the application computes or overrides at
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
   vector set is a **Bun-upgrade gate** (AC-13): `2:8` and `4:17` in LF, CRLF and CR files; `3:13`, `5:12`
   and `6:8` in a file with U+2028; `1:78` on a BOM file's first line; `2:23` after an `é`, `3:24` after an
   emoji (two code units), `4:24` after a CJK character, `5:23` after tabs; `11:67` in TypeScript after a
   typed prefix; and a `new` split from its callee or its arguments across lines keeps the `new` token's line and column
   (W1 r17r probe: `2:12` and `5:12`, as for `new (BrowserWindow)(…)`, a member callee and a call with no arguments). These are the convention's values. W1 r17r re-ran the vector files on Bun 1.4.4 (Windows x64)
   and observed each one, after correcting the BOM vector, which r17's generator had computed as `1:79` by
   counting the BOM. Neither run is published, and T-2's receipt republishes the probe with the observed
   values. The gate also pins the file string's form (item 2), so a Bun that reported Node's ES-module URL
   form fails the gate instead of failing every site closed unnoticed.
7. **`keld migrate`.** It proves each site's coordinates statically from the AST and executes nothing,
   under `--write` too (GH-497 M01, #1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:25@2044f22e768cbe689d64a50020ac88a1ed3f2424`,
   `docs/specs/gh497-first-proof-migration-output.md:81@2044f22e768cbe689d64a50020ac88a1ed3f2424`,
   `docs/specs/gh497-first-proof-migration-output.md:91@2044f22e768cbe689d64a50020ac88a1ed3f2424`; the reply: "Do
   not weaken M01 or treat `--write` as permission to run arbitrary config code"). A row's preload path is
   provable only under §10 B-10.2's two conditions (a syntax the analyzer proves without executing, and
   agreement with the run-time root, a T-2 receipt item). The syntax covers the path expression (B-10.2's S1
   and S2) and its tie to the site: W1 proposes only an expression written as the `webPreferences.preload`
   property of an object literal that is the site's own first argument, so a preload that reaches its site
   through a variable, a spread, `Object.assign` or a call is not provable (r17r); a bare relative literal has no run-time base
   both callers share, and Electron asks for "the absolute file path to the script" (`v44.2.0`
   `docs/api/structures/web-preferences.md`). A site whose preload path is not provable has no row and
   reads **UNRESOLVED / NOT WRITTEN**: the report gives its file, line and responsible owner, in M11's
   dropped-input shape. After a source edit `keld migrate` never guesses a re-map: a changed site set gets
   `channels: []` until it is reviewed, a rule GH-497 must record (§10 B-10). KEL-19's census holds every
   file that holds a site (§10 Q-15). How the Rust CLI reads JavaScript and TypeScript is GH-497 T-1's
   analyzer: GH-497 reuses "the current exported-root config scanner" (`:91`) and names no parser, and
   `keld-cli` has no AST crate at `457a9c3b`, so a parser, if T-1 needs one, is a dependency gate (§8).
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
T-2's receipt. A layout that moves a file relative to the root changes its `rel` and fails closed; GH-497
M17 already requires original path semantics.

**Trust, atom by atom (security decomposition).** *Identity:* a site selects a manifest row and mints
no principal; `Principal::Webview` stays Host-minted. *Authentication:* `Create` arrives on the
authenticated app link, as today, and the per-file digest ties the row to the reviewed main file.
*Authorization:* Guard decides from the row's grants. *OS containment:* untouched; the Host reads files
only through W3's opener. *Lifecycle:* the row is bound once at `Create` for the view's life, and an
adopting `Create` compares it (below). *Evidence:* AC-13 and AC-14; the coordinate vectors are the
upgrade gate. A page reaches a site only through handlers the application wrote, which is ordinary
Electron, not grant confusion; a site that serves several purposes grants their union, which any
selector that is not data has.

- **What `Create` carries.** FACT: `WindowRequest::Create` holds `width`, `height`, `x` and `y` only,
  and `WindowRequest` derives `Copy` as a whole (`crates/keld-ipc/src/window.rs:115-127@457a9c3b37f71179f167bd1f8c706c461cc4c479` at
  `457a9c3b`), so `site` is a GH-531 wire change, and a `String` in an appended variant ends `Copy` for
  the enum (§8).
- **Who needs the row in JavaScript.** Nobody: the facade sends only the site, the Host opens the
  preload and decides the row, and the collision refusal is `keld migrate`'s.
- **Which crate.** FACT: `keld-cli` depends directly on `keld-guard`, and so does `keld-core`, where the
  Host handles `Create` (`crates/keld-core/src/app_session/window_router.rs:511@457a9c3b37f71179f167bd1f8c706c461cc4c479`); `keld-guard` owns the manifest the rows
  live in. So `preload_rel` reaches both callers with no new edge.
- **Adoption.** FACT: a successor role's `Create` adopts a surviving window before it builds (GH-531
  criterion 46, `docs/specs/gh531-window-registry-close-state-machine.md:484-503@457a9c3b37f71179f167bd1f8c706c461cc4c479`), and GH-531 T-3 narrows
  that to a window "whose triaged renderer-authority options equal the request's; if none matches, it
  creates" (`:1596-1599`). DESIGN: the bound row is such an option. An adopting `Create` never binds:
  it adopts only a survivor whose bound row equals the one its site resolves to, and otherwise builds,
  so a successor's window cannot inherit another entry's grants by creation order. GH-531's owner
  confirms that reading (§8); T2a lands the comparison if GH-531 T-3 has not.

### r16: `w` from the run-time `title` (`t:`), else the preload path (`p:`)
- **Falsifier: the fact that decides it:** A title Bun main derives from page input selects another entry's grants (review decision 1)
- **Result:** Rejected
### (a) A Keld-only `keldWindow` literal in the options, with a (key, preload) pair check
- **Falsifier: the fact that decides it:** Closes the computed-key hole with no drift, but needs an application source edit, which `keld migrate` does not make, so it cannot be the default; it changes the pinned draw.io corpus; and it keeps a `webPreferences` path on `Create` (criterion 40 review)
- **Result:** Parked in §10 Q-2 as the explicit opt-in for bundled mains and applications willing to edit
### The preload digest alone
- **Falsifier: the fact that decides it:** Preload-less windows have no selector, and two windows sharing a preload cannot differ (r16's option F)
- **Result:** Rejected
### A reviewed manual mapping alone
- **Falsifier: the fact that decides it:** Not an identity mechanism: it still needs a run-time selector; a new file needs a GH-497 amendment (M10 enumerates outputs, `:34`) and a new key a B-10.1 row
- **Result:** Rejected as the mechanism; a review can still fill rows
### A function-name anchor
- **Falsifier: the fact that decides it:** `.name` is configurable, so `Object.defineProperty` rewrites it (a plain assignment throws; W1 r17r probe, Bun 1.4.4), and an inline callback's is `""`
- **Result:** Rejected
### r16's slug, a TypeScript copy of the rule, `--write` executing a key function (r16's options A, B, G)
- **Falsifier: the fact that decides it:** Many-to-one; a mirrored rule, a defect under root `AGENTS.md`; the GH-497 owner refused execution
- **Result:** Rejected (r16)
### **The creation site, with a per-file digest and the row's own preload**
- **Falsifier: the fact that decides it:** Survives every atom above; costs a `site` field, a manifest grammar and a Bun-upgrade gate
- **Result:** **Proposed**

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
cancelled (default-deny, typed diagnostic; #1191 AC-1: a missing window conveys zero incoming channel
authority). The Host never opens the raw path from `Create` (r17: `Create` carries no preload path at
all): on a strict profile Bun main has no ambient OS authority, and W3 keeps one opener for app-root input
(`open_regular_beneath`, W3 §4.3, AC-4). The Host reads the row's preload through that opener under the
admitted root at `preload_rel`'s components and compares the bytes with the row's digest. A row whose
preload path has no `rel`, and a file the opener refuses or cannot find, are refused (AC-14); a row that
declares no preload loads none, whatever the application passed; rule 3 bounds a wrong row's channel grants to those generated for the same
preload bytes; navigation, CSP and `onLoss` follow the bound row and are not digest-bound.

**Output decisions (r16, [#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045), B-10.1).** A required artifact path does
not automatically become a writable key. These are W1's proposed rows until the GH-497 owner records
them; GH-497's own rule is that a missing implementation means BLOCKED (`:48`). No route-D key reads
WRITTEN today. A row with no live reader is not written: T-5 reports it with its reason (AC-43).

### `$keldWindowChannelGrants`
- **Meaning:** Opt-in that makes `windows` permission-bearing
- **Source file:** `keld.permissions.jsonc`
- **Approved grammar; live reader:** Proposed in #1191 AC-1, not approved; no reader at `457a9c3b` (`keld-guard` ignores `windows`)
- *Source owner:* #541/#552
- **Test:** AC-13, #1191's tests
- **GH-497 disposition today:** BLOCKED: no row, and the `channels` row needs it
### `windows.<w>`, the entry name
- **Meaning:** Labels one entry; selects nothing at run time (r17)
- **Source file:** `keld.permissions.jsonc`
- **Approved grammar; live reader:** #1191 AC-1 sets no key grammar; no reader
- *Source owner:* #541/#1191 (§10 Q-2)
- **Test:** AC-13
- **GH-497 disposition today:** BLOCKED
### `windows.<w>.sites[]` (r17, proposed)
- **Meaning:** The creation sites that bind this entry, each with its main file's per-file digest
- **Source file:** `keld.permissions.jsonc`
- **Approved grammar; live reader:** None approved; proposed reader the Host's `site` lookup (§4.8 **Window identity**); none live
- *Source owner:* #541/#1191 for grammar; GH-497 for the re-map rule; KEL-19 for the census
- **Test:** AC-13, AC-14
- **GH-497 disposition today:** BLOCKED: no row, and §10 Q-2's owners have not recorded the proposal
### `windows.<w>.channels`
- **Meaning:** Exact `el:` grants
- **Source file:** `keld.permissions.jsonc`
- **Approved grammar; live reader:** GH-497's own row (`:58`), BLOCKED there; no reader
- *Source owner:* #541, #552, #542
- **Test:** M07, AC-13, AC-45
- **GH-497 disposition today:** BLOCKED, as GH-497 states
### `windows.<w>.preload.digest`
- **Meaning:** SHA-256 of the admitted preload
- **Source file:** `keld.permissions.jsonc`
- **Approved grammar; live reader:** None approved (§10 Q-2); proposed reader T-3's rule 3; none live
- *Source owner:* GH-484/GH-467 for preload semantics, #541 for schema
- **Test:** AC-14
- **GH-497 disposition today:** BLOCKED
### `windows.<w>.preload.verdict`
- **Meaning:** Recorded classifier result
- **Source file:** `keld.permissions.jsonc`
- **Approved grammar; live reader:** None approved; proposed reader T-3, recompute T-5; none live
- *Source owner:* #541; KEL-17 for the classifier
- **Test:** AC-19, AC-32
- **GH-497 disposition today:** BLOCKED
### `windows.<w>.preload.attestation`
- **Meaning:** Developer acknowledgement of flagged sites
- **Source file:** `keld.permissions.jsonc`
- **Approved grammar; live reader:** None approved; proposed reader T-3; none live
- *Source owner:* #541
- **Test:** AC-19, AC-32
- **GH-497 disposition today:** BLOCKED
### Window entry resource
- **Meaning:** The components a Host attempt may always load (§4.6 item 6, W3 rule A″)
- **Source file:** No key today
- **Approved grammar; live reader:** None. W3 r17 cited "the window's generated entry resource in W1's window mapping" (#1311 `17bc89fb` §4.6). That mapping writes none.
  W3 r18 retracts the attribution in [#1311 comment 6546560920](https://github.com/gyldlab/keld/pull/1311#issuecomment-6546560920).
  Its later draft records no compat entry source and leaves #1311 B-22 (a) open
  (`docs/specs/gh1185-windows-file-origin.md:1473-1481@0734b0c3b8ecb26690b2e26fbb96f3b6edc2e05b`).
- *Source owner:* #1192 for derivation
- **Test:** AC-25
- **GH-497 disposition today:** BLOCKED: no row, no reader, and not in W1's ask on #497
### Preload path
- **Meaning:** Where the bytes are
- **Source file:** The row's configured preload `rel` (r17); `Create` carries no path
- **Approved grammar; live reader:** Proposed reader the Host, through W3's opener; none live
- *Source owner:* GH-484/GH-467; #541 for the row field
- **Test:** AC-14
- **GH-497 disposition today:** BLOCKED: part of the `sites[]` row, which no owner has recorded
### Site list in the report
- **Meaning:** Which sites map to an entry, for review
- **Source file:** Report (GH-497 M11)
- **Approved grammar; live reader:** None needed
- *Source owner:* GH-497
- **Test:** AC-13
- **GH-497 disposition today:** NOT WRITTEN as a key; printed in the report (the run-time list is `sites[]`, above)
### `windows.<w>.reviewedChannels` (r17, proposed, §10 B-11)
- **Meaning:** Independently reviewed exact literals rule 3 would admit
- **Source file:** `keld.permissions.jsonc`, hand-authored
- **Approved grammar; live reader:** None approved; proposed reader T-3's rule 3; none live
- *Source owner:* #541, #552
- **Test:** T-6
- **GH-497 disposition today:** NOT WRITTEN by `keld migrate` (M07); BLOCKED as a key until §10 B-11 is recorded
### `windows.<w>.web.csp`
- **Meaning:** CSP profile
- **Source file:** `keld.permissions.jsonc`
- **Approved grammar; live reader:** Example in architecture 03 §2; no reader at `457a9c3b`; GH-473 plans a macOS reader; W3 calls it an existing key and specifies a Host baseline CSP, with no reader of it (#1311 `17bc89fb`), so W1 knows no Windows reader
- *Source owner:* #541, GH-473
- **Test:** None on Windows
- **GH-497 disposition today:** NOT WRITTEN on Windows until a reader exists
### `windows.<w>.web.navigation.allow`
- **Meaning:** Rule A″ allowlist
- **Source file:** `keld.permissions.jsonc`
- **Approved grammar; live reader:** W3 #1311 B-12's forms, not approved; proposed reader W3 T-4's per-view policy; none live
- *Source owner:* W3 #1185, #541
- **Test:** AC-10, W3 T-6's fixtures
- **GH-497 disposition today:** BLOCKED; W3 T-6's writer needs this row
### `windows.<w>.web.navigation.onLoss`
- **Meaning:** Document-loss recovery
- **Source file:** `keld.permissions.jsonc`
- **Approved grammar; live reader:** None approved; proposed reader T-2 (§4.5); none live
- *Source owner:* #541
- **Test:** AC-18, AC-28
- **GH-497 disposition today:** BLOCKED
### Web assets
- **Meaning:** The renderer's files on disk
- **Source file:** Not a key
- **Approved grammar; live reader:** M17's delivery owners; W1 proposes no key
- *Source owner:* Boot and package owner, GH-499; GH-473 and GH-499 to confirm
- **Test:** AC-46
- **GH-497 disposition today:** NOT WRITTEN: delivered, not configured

**Classifier.** Exposure = function reachable from `contextBridge.exposeInMainWorld` or an
assignment to `window.*`/`globalThis.*`. **Main-IPC outbound sink** (r8, 0monish 4423598922) =
a method of the active renderer facade that is implemented and dispatches to main-process
`ipcMain`: today only `ipcRenderer.send` (#1154 `IpcRendererFacade` implements `send` plus
listener operations; `invoke` and `sendSync` are #1154 non-goals). `invoke`, `sendSync` and
`postMessage` become sinks only from the #1154 revision that implements each with a
main-bound dispatch. `sendToHost` addresses the embedding `<webview>` host page, not
`ipcMain` (Electron `v44.2.0` [Electron v44.2.0 ipc-renderer source](https://github.com/electron/electron/blob/v44.2.0/lib/renderer/api/ipc-renderer.ts#L17-L19); W1 excludes `<webview>`),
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
> reachable sinks are computed (§4.2 divergence 6, AC-23), so F-O's branch is gone before the
> path rule runs.

Rejected narrower variants (recorded so they are not re-proposed without new evidence):
