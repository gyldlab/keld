# GH-1184 acceptance criteria group 15

Part of: [index](index.md)
Owns: Section 3 acceptance criteria AC-44 through AC-46

## 3. Acceptance criteria: source rows 43 to 45

### AC-44: M01 control (r16, [#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045), control 2; T-5; default analysis needs GH-497 T-1, `--write` its T-2)
- **Given:** A temporary real directory on GH-497's M01 byte and file census, plus a child-process observer: one site `new BrowserWindow({ webPreferences: { preload: path.join(__dirname, 'p.js') } })`, and one whose preload path comes from a project TypeScript function `preloadPath()` whose body writes a marker file and spawns a child
- **When:** `keld.config.ts` does the same at top level. Default analysis, then `--write`
- **Then:** Default analysis: 0 executions (the marker is absent), 0 child processes, 0 file writes; both sites' coordinates and the first site's preload path are identified statically; the dynamic site's preload path is not provable, so it reads UNRESOLVED / NOT WRITTEN with file, line and the responsible owner. `--write`: the marker is still
  absent, 0 child processes, the dynamic site is still not written, and it gets no row and no grant.
- **Negative control:**
  - **Single fault:**
    - Execute the project module to read the path
    - . execute it under `--write` only (the r15 recommendation)
    - . spawn a child to resolve the path, without running the module
    - . give the dynamic site a guessed path
  - **At-risk precondition:**
    - The default-analysis fixture observes the project's marker and child census.
    - The --write fixture observes the same marker after migration.
    - The path-resolution fixture observes child-process creation independently of module execution.
    - The dynamic-site fixture checks the source-defined report golden.
  - **Expected RED:**
    - the marker exists after default analysis → → RED
    - the marker exists after `--write` → → RED
    - the child census reads 1 → → RED
    - the report golden differs → → RED Source note: .

### AC-45: M07 control (r16, [#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045), control 3; golden half T-5, device half T-6)
- **Given:** Windows A and B. A's preload has literal `send('danger')` with only `ipcMain.handle('danger')`, literal `send('safe')` with `ipcMain.on('safe')`, and F-B's page-chosen sink
- **When:** `ipcMain.on('computed')` is reachable only through that sink. B's preload has literal `send('other')` with `ipcMain.on('other')`. A hand-edited copy of A's manifest adds `el:computed` and sets `reachableSinks` to `"*"`. Device: T-5's manifest on T-4's facade, independent handler counters, raw v2 `send`s with the current epoch
- **Then:** Golden: A's `channels` is exactly `["el:safe"]`, proposed only, subject to Host admission; `danger` is reported `invoke`-only; the computed sink reads UNENUMERABLE with its caller and registration locations; `el:other` is absent from A; no `el:*`. The hand-edited manifest's grants are rejected: `reachableSinks` holds literals only
  (T-3's check). Device: raw `send`s on `danger`, `computed` and `other` from A are each `KELD-GUARD003` with 0 handler entries; `send('safe')` reaches `on('safe')` once.
- **Negative control:**
  - **Single fault:**
    - Drop method compatibility (a union by channel, M07's named mutation)
    - . count a computed channel as reaching literals
    - . union across windows
    - . let the Host accept `"*"` (the r15 rule)
    - . remove the Host literal-grant step
  - **At-risk precondition:**
    - The A fixture distinguishes listener and invoke-handler registrations.
    - The A fixture includes the F-B computed-channel sink.
    - The B fixture has its distinct literal sink.
    - The hand-edited manifest fixture exercises the literal-only reachableSinks contract.
    - The device fixture records independent handler counts for the ungranted channels.
  - **Expected RED:**
    - `el:danger` is proposed → → RED
    - `el:computed` is proposed → → RED
    - A gains `el:other` → → RED
    - the hand-edited `el:computed` loads → → RED
    - the raw `send` on `computed` reaches its handler → → RED Source note: .

### AC-46: Delivery control (r16, [#497 comment 6544889045](https://github.com/gyldlab/keld/issues/497#issuecomment-6544889045), control 4; T-6; a GH-497 M17/Host/OS test, not a static pass)
- **Given:** An approved real schema and the original draw.io paths on a real device, through the existing boot and package owners and GH-499's artifact. Blocks on those owners confirming the layout (§10 B-10.1)
- **When:** Run the existing GH-497 M17/Host/OS delivery qualification through the approved package and boot path.
- **Then:** The actual staged main's entry-relative sibling modules, its preload bytes and its web assets are present and used with their original path semantics, recorded with file hashes. The preload bytes admitted equal `windows.<w>.preload.digest`.
- **Negative control:**
  - **Single fault:**
    - Remove one required preload
    - . remove one required web asset
    - . stage only the entry (GH-497's named failure, #1172 `2044f22e` `docs/specs/gh497-first-proof-migration-output.md:85@53593f96c9d1aa9518758cc065ae0ab56ccb6d6c`)
  - **At-risk precondition:**
    - The staged source fixture includes a required preload checked by AC-14.
    - The staged source fixture includes a required web asset.
    - The staged main fixture uses an entry-relative sibling import.
  - **Expected RED:**
    - qualification fails with AC-14's typed refusal → → RED
    - qualification fails → → RED
    - the sibling import fails → → RED Source note: .
