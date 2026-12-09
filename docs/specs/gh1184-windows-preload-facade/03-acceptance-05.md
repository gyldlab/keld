# GH-1184 acceptance criteria group 5

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-12 through AC-14

## 3. Acceptance criteria: source rows 13 to 15

### AC-12: Popups
- **Given:** The E5 f1/f2 popup fixture.
- **When:** Exercise `window.open` with `_blank`/`target` and `opener` forms.
- **Then:** `NewWindowRequested` → `SetHandled(TRUE)` (existing `crates/keld-wv/src/webview2/guarded_navigation.rs:142-152`); no popup exists (E5 f1/f2: handled, 0 windows).
- **Negative control:**
  - **Single fault:**
    - Drop the handler
  - **At-risk precondition:**
    - The E5 f1/f2 fixture exercises the popup request handler.
  - **Expected RED:**
    - An unaccounted popup exists.

### AC-13: Generated grants
- **Given:** `keld migrate`
- **When:** sees `ipcMain.on('a')`, `ipcMain.handle('b')`, `ipcMain.once('c')`, `ipcMain.handleOnce('d')`, `ipcMain.on(dyn)` and window W's preload exposes only the fixed-channel, fully forwarding method F-B-1 (`doA: (...xs) => send('a', ...xs)`)
- **Then:** `windows.W.channels == ["el:a"]`, with `"$keldWindowChannelGrants": 1` and `windows.W.preload.digest`; `b`, `c`, `d` and `dyn` are reported ungranted, `b` and `d` as reachable only through `ipcRenderer.invoke`, which route D does not support (§4.8, r9). A fixed `doC: (...xs) => send('c', ...xs)` added to the preload yields `el:c` too:
  `send` reaches `on`/`once` registrations. The page-chosen F-B (`send(c, ...xs)`) and an attested F-P (`send('app:' + c, ...xs)`, with `ipcMain.on('app:x')` added) add **no** channel: each sink is reported UNENUMERABLE with its caller and registration locations (§4.8 **Grants**, §10 B-10.3). A flagged method on the same channel that omits
  arguments (`doA: () => send('a')`) with a matching attestation yields the same `["el:a"]`, never more. Every generated key here is T-5's target under §4.8's decision table, not a permitted output until its row reads WRITTEN; `W` names a fixture entry, and no site has a run-time binding until §10 Q-2's owners record §4.8's identity proposal
  (r17).
- **Negative control:**
  - **Single fault:**
    - Grant every `ipcMain` literal regardless of the preload's reachable sinks
    - (over-grant). collect only `on`/`handle` registrations
    - (under-grant; draw.io registers ten channels with `ipcMain.once`). treat a page-chosen or computed channel as reaching literals (the r15 rule)
    - (over-grant, against M07). **Window identity (r17, §4.8; W1's proposal, so these cells test the proposal and a view still binds no entry until §10 Q-2 records it):** a fixture main with `new BrowserWindow({ webPreferences: { preload: A } })` at `main.js` `10:15` and `… preload: B …` at `20:15` yields two entries, each `sites[]` holding
      its site and `main.js`'s per-file digest, and the report lists both; two sites with one preload and equal generated fields yield one entry listing both; a site whose preload reaches it through a variable built by `Object.assign` (the pinned draw.io's L748 shape) has no row and is reported UNRESOLVED / NOT WRITTEN (§4.8 item 7); a site
      whose options can override the preload is reported and its row keeps the literal preload (divergence 13). Host, pure Rust over the window registry and a stub opener: a `Create` whose `site` names a row binds it; a page-chosen `title` that main passes changes nothing, so a title equal to another window's former r16 key binds no entry
      (zero-grant check); a `site` naming no row binds none. `keld_guard::preload_rel`'s vectors run through both callers, for a site's file and a row's preload: for root `D:\Root`, `D:\Root\src\main/a.js` and `D:\Root\src\main\..\main\a.js` give `src/main/a.js`, `d:\root\src\main\a.js` gives the same on Windows, `D:\Root\src\Main\a.js` keeps
      `src/Main/a.js`, and a path that leaves the root and a relative path have none. Adoption: with survivors bound to rows A and B, a successor's `Create` whose site resolves to B adopts B's window though A's id is lower, and neither changes a bound row. Bun-upgrade gate: §4.8's pinned coordinate vectors run through the real facade capture
      on the pinned Bun, and a changed value fails the gate. A source census shows `@keld/electron` holds no key rule. Mutants: select the entry by the run-time `title` (the r16 rule)
    - fall back to another entry for a site with no row
    - fold case below the root
    - accept a site from an inline source map
    - accept a relative site path
    - drop the `site` length bound
    - strip the root as a byte prefix
    - adopt by lowest id alone
    - accept a preload tied to its site through a variable (r17r)
    - . **Sinks (r8):** with `ipcMain.on('danger')`, a preload whose only exposure is `(...xs) => ipcRenderer.sendToHost('danger', ...xs)` yields no `el:danger` and a typed incompatibility line (its run-time half, zero Bun calls when the page calls it, is AC-27's); the same for a `sendSync`-only and an `invoke`-only exposure while #1154 does
      not implement them. Mutant: count `sendToHost` as a main-IPC sink
    - . **Dispatch kinds (r9, 0monish 4425538678):** with `ipcMain.on('a')` and only `ipcMain.handle('danger')`, a preload exposing `doA` and a fixed `doDanger: (...xs) => ipcRenderer.send('danger', ...xs)` yields `["el:a"]` with no `el:danger` and a report line naming `danger` as `invoke`-only. AC-13 checks the generated manifest and report
      only; the run-time refusal (`KELD-GUARD003`) and the per-kind handler counters are AC-27's. Mutant: treat every `ipcMain` registration kind as reachable by `send`
  - **At-risk precondition:**
    - The base migration fixture has the F-B-1 exposure and the listed registrations.
    - The doC fixture adds the fixed exposure for the once registration.
    - The F-B fixture exercises the UNENUMERABLE result.
    - The proposed window identity fixture exercises two distinct site rows.
    - The proposed window identity fixture includes a site with no row.
    - The Windows path vectors include the wrong-case component.
    - The source-census fixture exercises the bundled site and inline map.
    - The path vectors include a relative path.
    - The GH-531 decode fixture exercises the site length bound.
    - The path vectors exercise root containment.
    - The adoption fixture includes survivors bound to rows A and B.
    - The source census includes the L748-shaped variable preload fixture.
    - The sinks fixture exercises the unsupported sendToHost-only exposure.
    - The dispatch-kind fixture exercises the invoke-only registration.
  - **Expected RED:**
    - `el:b` appears for W → → RED
    - `doC`'s `el:c` is missing and that `once` handler is unreachable → → RED
    - F-B's window is granted every `on`/`once` literal → → RED
    - the page-chosen title binds the other window's entry → → RED
    - that view is granted the other entry's channels → → RED
    - the wrong-case `src/Main/a.js` site binds the `src/main/a.js` row → → RED
    - a bundled fixture whose inline map names `main.js` binds `main.js`'s row although the census holds no site in the bundle → → RED
    - the fixture application's app-relative main.js at line 10, column 15 binds the row → → RED
    - a `site` over GH-531's bound reaches the Host's lookup, where the baseline refuses it at decode → → RED
    - the `d:\root` vector reads outside and has no `rel` → → RED
    - the `Create` resolving to B returns A's window → → RED
    - the L748-shaped fixture gets a row → → RED
    - `el:danger` is granted → → RED
    - `el:danger` is granted → → RED Source note: .

### AC-14: Digest binding
- **Given:** The admitted preload bytes' SHA-256 differs from `windows.W.preload.digest`
- **When:** The Host resolves the row and attempts to load the declared preload and grants; exercise the other branches listed below.
- **Then:** The Host treats W as `channels: []` and fails the window with a typed error naming the fix (`re-run keld migrate`); a matching digest loads the grants. The other branches of §4.8's comparison (r13; r17: `Create` carries no preload path, so what the application passes is never compared): a row that declares a preload loads that preload
  whatever the application passed, and a row that declares none loads none (divergence 13); a site with no row gets `channels: []`, no preload and a typed diagnostic. A row whose configured preload path leaves the admitted root, and one whose file W3's opener refuses or cannot find, are refused the same way; the fixture puts a byte-exact copy of
  the declared preload outside the root, so only the opener decides. Identity cells (r17, §4.8 **Window identity**): a `Create` whose `site` names a row whose `main.js` per-file digest no longer matches the file on disk (one line was inserted above the site, so the edited file's site now sits where another row's coordinates point) binds no entry:
  zero grants; and an application that passes another preload path at run time gets the row's preload (divergence 13).
- **Negative control:**
  - **Single fault:**
    - Ignore the digest
    - (tracker negative control (b), AC-22). treat a row preload the opener cannot find as no preload
    - . carry the application's run-time preload path in `Create` and open it instead of the row's `rel` through W3's opener (r16's raw path), with the application's options naming the outside copy
    - . skip the per-file digest check
  - **At-risk precondition:**
    - The fixture exercises the mismatching preload digest.
    - The fixture exercises the row whose declared preload the opener cannot find.
    - The fixture includes the byte-exact outside copy and checks the opener decision.
    - The identity fixture exercises the changed per-file digest.
  - **Expected RED:**
    - grants produced for another preload apply → → RED
    - the missing-file cell keeps the row's grants → → RED
    - the outside copy matches the digest and W keeps its grants → → RED
    - the drifted line selects the old row and its grants → → RED Source note: .
