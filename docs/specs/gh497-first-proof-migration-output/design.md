# GH-497 design and ownership

Part of: [index](index.md)
Owns: Output ownership, trust, and launch boundaries.

## 4. Design

**Atomic owners and trust.** The analyzer is untrusted static input: neither application source nor a renderer can mint Host authority. The CLI is the proposed report/write coordinator only. Root Keld config, permissions guard, package resolver, Host role-spawn, profile admission and product evidence remain
their listed owners. Scanning source is not an OS receipt. Filesystem changes require explicit `--write` , an immutable preimage manifest, conflict detection before edits, bounded atomic writes, a complete per-file diff and a reversible rollback plan; a partial write must be reported as failure, never
success.

**Normative output mapping (planned, not automatically valid on current main).** Each record names one existing or future parser/admission owner and the earliest relevant consumer/negative-test identifier. A missing implementation means **BLOCKED**, not permission to make up a key.

- `keld.config.ts` root `name`
  - **Sole owner and reader:** existing `keld-core::hello` reader
  - **Consumer test/gate:** M04 + GH-499 A09, hello config tests
  - **First-proof status:** Existing root syntax; use actual compiler
- `keld.config.ts` root `entry`
  - **Sole owner and reader:** existing hello-config / CLI boot compiler
  - **Consumer test/gate:** M04 + GH-499 A09, boot-stage entry test
  - **First-proof status:** Existing relative path; no `defineConfig({app:{...}})` sketch
- `keld.config.ts` root `id` and `version`
  - **Sole owner and reader:** `keld build` application config reader
  - **Consumer test/gate:** M04, build config tests
  - **First-proof status:** `keld build` requires both. **NOT WRITTEN**; the report tells the author to add them
- `keld.config.ts` root `initialWindow: "none"` for Electron facade boots
  - **Sole owner and reader:** #446/F01-T2, schema-2 CLI compiler and Core/Host facade admission
  - **Consumer test/gate:** M04 + GH-446 facade no-renderer boot test; GH-499 A09
  - **First-proof status:** The boot schema is 2 without a profile, 4 with one and 6 for an installed graph; this source check is not a draw.io/native acceptance rerun
- `keld.config.ts` single-instance **declaration**
  - **Sole owner and reader:** #453/F01-T5, Host lock owner
  - **Consumer test/gate:** M04 + GH-499 A09, native lock verdict
  - **First-proof status:** `keld build` accepts a literal `singleInstance` record only together with `rendererSource`; its `id` must equal the application `id`
- `keld.config.ts` role environment, exactly `DRAWIO_DISABLE_UPDATE=true`
  - **Sole owner and reader:** #452/F01-T4 under KEL-75 amendment
  - **Consumer test/gate:** M06 + GH-499 A08, rejected loader/env test
  - **First-proof status:** **BLOCKED until #452 approves/implements key**; no `KELD_*`
- Proposed `windows.<w>.preload` (Electron window's `webPreferences.preload` source path; **not** a Keld config key)
  - **Sole owner and reader:** Pinned `jgraph/drawio-desktop@2edf9fb` `src/main/electron.js` references unchanged `src/main/electron-preload.js` (GH-499 A01/A02); **no `keld.config.ts` `windows.<w>.preload` grammar**. `keld.build.ts` `graphSource.preload` is the live reader for an installed
    original app; its author writes the path and digest. #484 owns macOS app-world preload injection/containment, #467 owns
    `contextBridge` /`ipcRenderer`, and existing CLI boot/package owner handles delivery
  - **Consumer test/gate:** M04/M17 + GH-499 A01/A02/A09/A13; #484 document-start/contained-path and #467 round-trip tests
  - **First-proof status:** **NOT WRITTEN** by #497; the report names the source path for the author. Qualification stays at M17; never generate a guessed window/preload key
- Proposed `web` (the original webapp resource tree; **not** a Keld config key)
  - **Sole owner and reader:** Pinned `jgraph/drawio-desktop@2edf9fb` `drawio` gitlink `24b76c2cbd55d88e354042e8d329a2e4708972bc` and `src/main/electron.js` webapp-path references (GH-499 A01/A02/A13); **no root `keld.config.ts` `web` grammar**. `keld.config.ts` `rendererSource` (`root`, `entry`) is the live reader for an installed original app; its author writes it. #499 owns the pinned tree,
    #473/#471 own real resource-entry semantics, and the existing CLI boot/package owner stages the files
  - **Consumer test/gate:** M04/M17 + GH-499 A01/A02/A13 and #473 real resource-entry/asset tests; a missing or wrong webapp gitlink fails A01
  - **First-proof status:** **NOT WRITTEN** by #497; the report names the source directory for the author. Qualification stays at M17; never invent a `web` config reader
- `keld.permissions.jsonc` root `profile: "legacy"`
  - **Sole owner and reader:** #586/X03-T5 spec; #588/X03-T7 live admission; parent KEL-78
  - **Consumer test/gate:** M03/M05 + GH-499 A03, host profile receipt
  - **First-proof status:** Selected root `/profile`; consent and runtime admission separate
- `keld.permissions.jsonc` `windows.<w>.channels` literal `el:<channel>`
  - **Sole owner and reader:** #541/F04-T7 spec; #552 guard evaluator; #542 navigation principal
  - **Consumer test/gate:** M07 + GH-499 A04/A06, deny-before-Bun
  - **First-proof status:** `keld-guard` parses and evaluates exact `el:` literals; installed evidence is a separate gate
- `keld.permissions.jsonc` exact `app.system` dialog/menu
  - **Sole owner and reader:** #478/F06-D3 + guard manifest owner
  - **Consumer test/gate:** M08 + GH-499 A07, denied unauthorized system operation
  - **First-proof status:** `keld-guard` accepts the exact `dialog` and `menu` literals; no guessed token
- `package.json` dependency key `electron` → `@keld/electron`
  - **Sole owner and reader:** #499/X02-T3 app declaration consumes #497's output contract; #502 owns target package exports
  - **Consumer test/gate:** M09 + GH-499 A10, then M15/M16/M18 before evaluation
  - **First-proof status:** Declaration only; installed artifact, effective resolution and launch admission remain separate gates
- `package.json` `electron-updater` → reviewed adapter
  - **Sole owner and reader:** #491/F09-T1
  - **Consumer test/gate:** M09 + GH-499 A10, import-time inert adapter
  - **First-proof status:** The application graph check accepts only the `@keld/electron-updater` adapter
- `package.json` dev/build scripts
  - **Sole owner and reader:** #497 migrate output; live CLI verb owner for allowed replacements
  - **Consumer test/gate:** M09 + GH-499 A11, no `electron .`/builder binary
  - **First-proof status:** `keld build` makes a local macOS arm64 app and disk image only; report other targets as not replaced
- Report summary, reversibility, dropped inputs
  - **Sole owner and reader:** #497/X02-T1 contract; future X02-T8 writer
  - **Consumer test/gate:** M01/M02/M10–M14
  - **First-proof status:** Proposed static report only; no installed/launch or corpus claim by default

**B10 source-field disposition.** These two reported fields are input/delivery facts, not new migration-owned output keys. In particular, `keld.permissions.jsonc` `windows.<w>.web.csp` is a live, closed **security policy** (architecture 03), not an asset-root field;
it cannot stand in for the source `web` directory. Neither proposed Keld config key has a reader; `graphSource.preload` and `rendererSource` carry these facts. GH-499 must report both as **NOT WRITTEN** with source path, owner, the field that carries it, test and delivery state rather than silently omit them. The existing approved M07/M08
and their distinct admission owners are unchanged. This amendment specifies only the GH497 static report/write decisions. M17 delivery, implementation and real Host/OS qualification remain separately owned gates, not prerequisites for review of this docs-only contract delta.

The following are **qualification prerequisites, not additional migrate-written keys or a new receipt schema**:

- Actual installed package/lock/files and effective configuration
  - **Owner and consuming boundary:** #499 artifact producer, using the approved SDK producer and upstream resolution; existing launch path consumes its admission
  - **Consumer test/gate:** M15/M16 + GH-499 A01/A10 and GH-502 R07
- Refusal before evaluation and disabled runtime auto-install
  - **Owner and consuming boundary:** #593 under KEL-75 / existing Host role-spawn owner; consumes the graph admission without duplicating its producer
  - **Consumer test/gate:** M15/M18 + GH-499 A15; ordinary, declared-env and restart cases
- Actual entry-relative layout and canonical transport delivery
  - **Owner and consuming boundary:** Existing `keld-cli::boot` dev-stage/package owners; #499 supplies the complete application artifact
  - **Consumer test/gate:** M17 + GH-499 A01/A09/A13 and the canonical SDK transport/Source qualification

**Forbidden or removed outputs, each printed verbatim with a reason:** `keld.build.ts` — `not generated: the application author writes it` ; `keld.compat.ts` — `not generated: no schema or live reader` ; Bun `bunfig.toml` electron alias — `not generated: package dependency is the sole #502 resolver` ;
tsconfig/jsconfig Electron mappings — `not generated: second resolver forbidden` . The existing root `tsconfig.json` `compilerOptions.paths.electron` removal retains `removed if present: second resolver forbidden` , with its previous value and explicitly approved reversible diff. This does not expand the
writable set to inherited, shared, third-party or other unowned mappings: diagnose their effective conflict with its source/owner and refuse qualification until that owner resolves it. No generated overriding config may hide the conflict. No `fs` grant from a dialog selection; no update-feed network grant
from `autoUpdater` . `disableBlinkFeatures` , Chromium switches and `setFeedURL` values appear under dropped inputs with their owner-specific reason.

**Filesystem output boundary.** The first-proof migrator does not generate or edit `app.fs.read` /`app.fs.write` scopes. Legacy remains authenticated and guarded; selecting it does not disable scoped Guard filesystem enforcement. Pre-existing, separately approved scopes retain their exact semantics: migration
neither removes nor widens them. New filesystem grants or edits are out of scope and deferred to separate manual work by the application/fixture manifest owner, under architecture 03 and the existing `keld-guard` manifest/`evaluate` owner, consumed by `keld-native::fs::FsBroker` (KEL-130) through
`keld_ipc::guard_dispatch::dispatch_privileged` . Thus open/save remains blocked when a required read/write scope is absent or a chosen path is outside its approved scope. Report that separately owned work; neither a dialog nor Legacy authorizes inferred current/future picker paths, wildcard scopes or
additional migrate-written keys.

**Installed graph and pre-evaluation ownership.** Standard package installation supplies the `electron` alias. GH-502 maps `electron` , `electron/main` , `electron/renderer` , `electron/common` and `electron/utility` to one synchronous physical entry; it owns exports/singleton behavior, not admission of an
app that may never load that entry. GH-499's first-proof artifact binds the actual approved producer, lock and installed files, the real app/dependency importer locations and the runtime resolution conditions. A root manifest name, one root resolution or package-local duplicate guard cannot establish this
evidence. Missing/foreign/root-substituted/dependency-local targets must be refused without importing a candidate to identify it; inspect real npm Electron only as data. Controlled execution-sensitivity negatives use an authored sentinel, not genuine Electron evaluation.

The existing CLI staging/package and Host spawn path consumes that admission **before evaluating application or dependency code**. It must preserve the admitted resolution inputs into the actual launch and each new generation; changed files, configuration, import ancestry or spawn conditions invalidate prior
admission. The launch owner must refuse until the graph's owner supplies valid evidence for those inputs. This is a required contract edge, not a new loader, validator algorithm, config field or admission authority. GH-593 separately supplies no-runtime-auto-install through its approved KEL-75 spawn contract.
Its older planning note that an installed root alias makes the guard unnecessary for the first proof cannot waive GH-502 R07 or M15/M18. The native no-install flag alone neither validates an already installed target nor supplies the required Keld diagnostic.

M01 remains unchanged: default migration analysis executes no app/config code, child resolver or installation. Installed-artifact verification belongs to the separately owned qualification step. A successful reversible declaration edit with a stale lock/install reports that limited result and the blocked
qualification; it never reports a launchable graph.

**B10 static window identity (M01).** Report a `windows.<w>` key only when the complete source input gives a unique, statically proven **literal** window identity. A TypeScript function, computed property, call-derived name or dynamic `BrowserWindow` identity is **UNRESOLVED / NOT WRITTEN** with its actual
source **file:line** and #499 fixture/schema owner. Do not evaluate the function, spawn a resolver, read a runtime value, guess `main` , or treat `--write` as consent to execute application/config code. A literal source name is still not a Host-minted window/document principal; #542/#541/#552 must separately
bind live identity before any permission is admitted.

**B10 computed channels (M07).** For each computed caller channel or main-side registration, report **UNENUMERABLE** with both the caller and registration **file:line** locations (or explicitly say that no registration was statically found). Emit **zero** `el:` proposals from those expressions, including a
wildcard or global union. A future exact literal mapping must be independently reviewed, intersect a supported *main-bound* caller method with an active method-compatible literal registration (`send` to `on` /`once`; `invoke` to `handle` /`handleOnce` only where supported), then pass the existing #541/#552
and #542 Host window/document admission. Neither a synthetic trace nor a function-produced string can create authority. The approved M07 mapping itself is unchanged.

**Effective configuration.** Qualification covers the actual lookup from every relevant importer for all five reserved names. Relevant tsconfig and jsconfig discovery, inherited `extends` , exact and wildcard mappings (including `electron/*` and any broader pattern that redirects a reserved name) are inputs
even when no literal root `paths.electron` remains. Upstream resolution and approved artifact conditions remain the mechanism; do not add another resolver or execute config to emulate it. Report/refuse an effective mapping that bypasses the admitted package/exports. Other application mappings do not become
migration-owned or forbidden merely because a tsconfig/jsconfig exists.

**Actual delivery and canonical transport.** Current `stage_dev_boot` places a nonce stage under the project at `.keld/dev/<nonce>` and stages the configured entry, optional renderer and optional `src/kipc-transport.ts` . The nested location can still resolve packages upward; absence of a copied
`node_modules` directory is not proof of failed resolution. Conversely, copying only the entry does not deliver its relative siblings or assets. The pinned draw.io `src/main/electron.js` imports siblings such as `args.js` and `window-bounds.js` and derives `electron-preload.js` and webapp paths from its own
location. The existing CLI boot/package owner and #499 consumer must qualify that actual layout and admitted upward graph, preserving entry/resource semantics rather than adding arbitrary absolute-import rewrites or a second launcher.

The existing canonical SDK/KIPC transport owner also remains unchanged. Its legitimate preload must capture before app code, and the actual installed SDK import must use the qualified canonical transport instance. Equal source bytes, a filename or a stamp do not establish module-instance identity or transfer
Source retention/capture evidence. Do not inline, copy or replace KIPC to hide missing delivery. These are implementation/product prerequisites; neither the authored mechanism probes nor approval of this document passes them.

**Report contracts (future, not live).** A human report starts `Keld migrate static analysis — <project>` , then an explicit `static estimate, not a compatibility score` label, four count rows `✔` , `▲` , `✘` , `unclassified` , granted and denied proposals, security profile/forfeiture, omitted files/reasons,
dropped inputs and planned diff/rollback receipt. On read-only analysis, `planned` must not say `written` . A JSON result wraps the same estimate and *actual* `DoctorFinding {label,ok,detail,error?}` values; every error uses the existing `KeldErrorObject {code,message,cause?,fix,docs}` shape. Do not invent a
stable CLI error code without its error-registry owner or turn a hypothetical output into a live result. Only an independently committed KEL-74 corpus can add its separate qualified product-claim line.

**Existing abstractions and alternatives.** Reuse the current exported-root config scanner and guard manifest parser; do not execute arbitrary `keld.config.ts` . A second `electron` resolver through a Bun alias, TS paths, plugin or duplicated CommonJS entry conflicts with #502; use package-manager dependency
resolution. Rejected: app-env authority, wildcard/`el:*` grants, automatic FS scope from a dialog, unsupported percentage claims and a generated `keld.build.ts`. No new Rust wire, FFI, principal, dependency or privileged channel in this spec.

**Platform/lifecycle.** The report grammar is platform-neutral; the initial draw.io artifact is macOS-only under explicit Legacy, and it forfeits Keld's strict zero-ambient-authority claim. #446's facade selection requires `initialWindow: "none"` and no `renderer` key. At the pinned
`main`, the CLI emits schema 2, 4 or 6 as the mapping above says, and Core maps `ValidatedInitialWindow::None` to `HostInitialized` on the macOS facade path. The current Electron package also exports a `BrowserWindow` subset. Those are source facts, not a native acceptance rerun or proof that the original
draw.io graph is delivered. The ordinary non-facade example in architecture 04 remains schema 1. Linux/Windows facade acceptance is unknown. The proposed CLI owns atomic file writes and rollback artifacts only; Host still owns spawned role facts, root permission verification, authenticated window/document
generations and application lifecycle. Package identity, JavaScript globals and a static report mint no authority. No process, handle, crash or principal ownership changes; no performance rewrite is selected.

## 5. Boundaries

- **This PR only:** the files in this GH-497 specification directory and the listed normative errata in `docs/architecture/03-security.md`, `04-electron-compat.md`, `06-runtime-and-tooling.md`, `07-agent-experience.md`; generated docs only if the actual generator requires them.
- **Do not touch:** production CLI/Host, `keld-guard`, `keld-core`, `@keld/electron`, draw.io app source, #449 `app_session.rs`, #446 branch, #499 hand-authored spec, shared CI/wire/agent policies or permission defaults. No actual artifact or product claim.
