# Spec: optional compiled main for local macOS packages

- Status: approved
- Tracker: GH-1704
- Owner: GYLDLAB
- Updated: 2026-12-30
- Pin: 9c5bd942ec21187eb663f3dbf35ac2f568ec21ca

## 1. Goal & non-goals

Proposal: let a developer try a compiled JavaScript main with the existing local Apple Silicon package. Keep the ordinary package as the default. Select the mode at build time, never during an installed launch.

Exclude renderer changes, step 8, runtime downloads, shared system Bun, release signing, Intel, Windows and Linux package support. Do not change the grants, error recovery or process model.

## 2. Spec refs

FACT: [Runtime architecture §1](../architecture/06-runtime-and-tooling.md) defines Bun as a supervised process and keeps the stock runtime first. [Installed packaging §4](gh1404-macos-local-app-packaging/design.md) owns local package admission. [Architecture 01 §5](../architecture/01-overview.md) owns performance budgets.

FACT: `packages/@keld/api/src/app.ts:94` requires Host-selected entry loading after the real Init acknowledgement. `crates/keld-pack/src/macos/assemble.rs:499` distinguishes the external receipt from installed launch authority. Neither contract changes.

## 3. Acceptance criteria

### AC-1: Keep the ordinary package when the graph cannot be compiled

- **Given:** A supported app has a valid ordinary package and a main module loaded from a computed path.
- **When:** The developer requests compilation.
- **Then:** Build the ordinary package. Report its mode and the specific unsupported input. Its installed plugin still runs.
- **Negative control:**
  - **Single fault:** Replace a literal import in the working fixture with an equivalent computed import.
  - **At-risk precondition:** The module exists within the approved package. The ordinary fixture loads it successfully.
  - **Expected RED:** Reporting compiled success for the opaque fixture fails the mode assertion. No late launch fallback counts.

Reuse the build-selection fixture for the three D-1 modes. A trim-only invocation and unexpected compiler failure must exit nonzero. After D-3 passes, a known trim-only ineligible input must return untrimmed AOT, its actual mode, and reason. Assert both exit and selected artifact.

### AC-2: Admit the executable that will actually run

- **Given:** Two independently valid packages contain different compiled mains from the same pinned Bun compiler.
- **When:** Host and Guardian admit a launch or a restarted generation.
- **Then:** Require the sealed package mode and identity of its exact executable. Admit no other executable. Keep the ordinary package identity contract unchanged.
- **Negative control:**
  - **Single fault:** Exchange the compiled executable between the fixtures without changing the expected identity.
  - **At-risk precondition:** Both executables are valid for the same CPU. At the identity verifier, all other inputs match.
  - **Expected RED:** The verifier refuses the mismatch for its own reason. The installed package refuses to start application code.

### AC-3: Authenticate before the first user module

- **Given:** A compiled app writes an observable sentinel on evaluation of its earliest user dependency.
- **When:** Host grants the authenticated Init acknowledgement and required subscriptions finish.
- **Then:** The sentinel appears once in that generation, after the barrier. Normal cold start and supervised restart both satisfy this order.
- **Negative control:**
  - **Single fault:** Make the generated entry's import of the original static. Observe with the Init acknowledgement held at its existing boundary. Repeat with Init released and the final required subscription reply held. Reuse the held-reply probe in `packages/@keld/api/src/runtime-packed-startup.test.ts:626` against the actual compiled executable.
  - **At-risk precondition:** The child reached the selected handshake or subscription boundary. The same signed app writes the sentinel after release.
  - **Expected RED:** Any sentinel before either release fails the test. Release yields exactly one sentinel. Denial or timeout must end the attempt without evaluating user code.

### AC-4: Preserve real application behavior before admitting trim

- **Given:** The ordinary, compiled and optionally trimmed variants share the same app source, resources and supported build inputs.
- **When:** Install each variant on a real Apple Silicon Mac. Move the app after installation and use the same document.
- **Then:** Each candidate must open, edit, save, reopen, cancel quit and discard quit correctly. Require the existing refusal and descendant-cleanup cases.
- **Negative control:**
  - **Single fault:** In the control harness, replace a successful write with a no-op returning success.
  - **At-risk precondition:** Make a distinct edit. The unmodified ordinary control persists its exact bytes.
  - **Expected RED:** Reopening original bytes fails the candidate even if startup or image size improved.

### AC-5: Preserve the actual entry contract

- **Given:** An entry guards startup with `import.meta.main`. Its earliest dependency records entry facts before importing the facade.
- **When:** Build with the option, then move and launch the package.
- **Then:** The compiled entry must still run its startup branch. Require truthful entry identity, resources, executable path and argument shape per GH-1404 §4.5. If this contract cannot hold, select the ordinary package at build time.
- **Negative control:**
  - **Single fault:** Build the same generated entry without the D-1 replacements.
  - **At-risk precondition:** The ordinary control reaches startup with `import.meta.main` true. The dependency records facts before startup.
  - **Expected RED:** A reported compiled success with a false entry flag, synthetic module path or wrong argument shape fails the paired fixture.

### AC-6: Refuse a build input that the ordinary package does not have

- **Given:** A supported application passes AC-3, and `keld.build.ts` accepts one warning.
- **When:** A parent folder of the staged graph gets a `tsconfig.json` that maps a sealed Keld import to a user file.
- **Then:** The mapping has no effect, and the sentinel of AC-3 stays behind the barrier. An accepted warning whose package version changed fails the build.
- **Negative control:**
  - **Single fault:** Let the compiler read that `tsconfig.json`.
  - **At-risk precondition:** The mapped user file writes the sentinel when it is evaluated.
  - **Expected RED:** The sentinel appears before the barrier, and the fixture fails.

### AC-7: Keep the transport its own stamped module

- **Given:** A compiled app imports the facade, and its entry writes the AC-3 sentinel.
- **When:** The app opens its link from the compiled program, after a move and with the staged sources removed.
- **Then:** The transport passes its own name and stamp checks. All importers share one transport module. The transport Worker does not evaluate the app entry, so the sentinel appears once.
- **Negative control:**
  - **Single fault:** Change one byte of the staged transport after it was stamped, then compile.
  - **At-risk precondition:** The unchanged twin opens its link and completes HELLO.
  - **Expected RED:** An opened link fails the test. The app must refuse with `KELD-IPC-005` before it connects.

## 4. Design

### D-1: Build once; do not retry admission

Proposal: keep one AOT mode with an optional trim modifier. Keep the explicit target requirement and ordinary build as the default. Reject an unsupported target or host with a nonzero exit. Reject `--trim` without `--aot`.

| Command | Build mode |
|---|---|
| `keld build --target macos-arm64` | Ordinary package |
| `keld build --target macos-arm64 --aot` | Compiled main, untrimmed |
| `keld build --target macos-arm64 --aot --trim` | Refused until D-3 passes. Then: compiled main, trimmed if qualified |

| Build or launch event | Result |
|---|---|
| Complete approved graph, supported compiler and inputs | Compile only the admitted graph with the exact pinned Bun. Seal the compiled artifact. |
| Known unsupported graph or language feature | Use the ordinary builder before signing. Identify why in the receipt and build summary. |
| Unresolved provenance, invalid input, signing failure, compiler crash or unexpected error | Fail the build. Do not suppress a defect as an eligibility fallback. |
| Installed rejection, timeout, child crash or cancel | Existing Host and Guardian rules apply. Never select a different executable. |
| Supervised restart | Re-admit the same mode and identity. Obtain fresh launch facts before the new generation evaluates user code. |

Use the existing packager and its ordinary resource roots. Preserve module-relative paths after relocation.

Preserve the truthful installed entry contract (AC-5). The builder replaces only these names, per file, with the pinned Bun parser:

- `import.meta.main`, `.url`, `.dir`, `.dirname`, `.path`, `.filename` and `.file`
- `__dirname`, `__filename` and `require.main`

The values come from the installed application root at launch, so a moved application stays correct. Never match text. Do not change the ordinary contract.

Compile only from the admitted graph, and resolve each import as the ordinary runtime does. Disable `tsconfig.json`, `bunfig.toml` and `.env` input, at build and at launch. Remove `bun-ignore` comments before compilation. Keep the run-time value of `NODE_ENV` and every side-effect import. Fail the build if a sealed Keld import resolves outside its sealed module.

Select the ordinary build, and name the file, when application code outside the sealed Keld modules has one of these:

- another use of `import.meta`, or `module.filename`, `module.id`, `module.path`, `module.paths`, `process.mainModule` or `require.resolve`
- a CommonJS entry
- `module.parent`, JSX, a Bun macro or a `@bun-cjs` file
- an import with a query, a `data:` address, or a `type` that differs from the file
- an imported file that is not JavaScript, TypeScript or a data format, such as an image
- a `fork`, a `cluster` import, or a child process started from `process.execPath`
- any compiler warning
- an import from outside the application package

A developer may accept one warning in `keld.build.ts`. The entry names the code, the package and its exact version. An entry that matches nothing fails the build, unless another input already selected the ordinary build. The build receipt lists each accepted warning.

The child-process check reads one file at a time and is best effort. It misses a program path that goes through a function, an object, another name or another file. Such a child exits with `KELD-IPC-029`, and T-2 tests the child processes of the application. The build does not see `module` under another name either, as in `const { filename } = module`.

Do not enable runtime imports from arbitrary disk paths. A clean compiler run does not prove that the graph is complete.

### D-2: Bind the output separately from its compiler

Proposal: extend the existing signed package metadata with a versioned compiled variant. Bind the variant to the expected bytes at the installed supervised executable path and the existing boot/resource identities. Keep exact input Bun provenance and final app-specific executable identity distinct in the build receipt. The receipt never grants authority.

Reuse the existing entry barrier, one app instance, process role, permission policy, teardown and generation checks.

The generated entry reads only the Guardian's closed launch-facts argument and validates it with the existing codec. It then sets `process.argv` and `Bun.main` to the ordinary values.

The generated entry completes authenticated Init and the required subscriptions. It then loads the original with one literal dynamic import. Its static imports are sealed Keld modules only. The original need not be Bun's internal main, but it MUST observe the AC-5 values.

Keep the canonical transport a separate module with its own name, and compile it as its own entry point. Its bytes stay the stamped release build. Its existing checks run unchanged at launch. The stamp covers the embedded source; the sealed executable identity covers the compiled code.

This replaces, for the compiled variant only, the rule that the transport is a separate file on disk and is never compiled. The owners of that rule are [GH-1404 §4.5](gh1404-macos-local-app-packaging/design.md), [GH-527 §4.13](gh527-worker-owned-blocking-call-transport.md) and [architecture 06](../architecture/06-runtime-and-tooling.md).

T-2 amends them in the change that exposes `--aot`. The ordinary package keeps the separate file.

If the entry contract cannot hold, select the ordinary package at build time. Never select a loader from mutable arguments or environment.

### D-3: Leave trimming off until it earns its place

Proposal: qualify trimmed artifacts against the untrimmed compiled variant before exposing `--trim`. Use the compiler's trim report to interpret size changes, not to infer API compatibility. Require AC-1 through AC-7 and a repeatable installed benefit over the untrimmed variant.

Qualify trim per admitted application graph. If the compiler reports opaque executable code and required feature retention cannot be proved, use untrimmed AOT. Use the ordinary builder if AOT is also ineligible. Report the actual mode and reason. Unexpected build failures still fail under D-1.

FACT: [Bun compiler documentation](https://bun.com/docs/compiler/size#using-a-removed-feature), retrieved 2026-12-30: “The compiler doesn't read that string”. A feature used only inside generated code can be removed. Reuse one conditional generated-code fixture that succeeds untrimmed; a falsely admitted trimmed artifact must fail selection or execution. Do not add a general feature analyzer.

## 5. Boundaries

The build option belongs to `keld-cli`. Packaging and receipts belong to `keld-pack`. Admission stays with the existing installed Host and Guardian. Reuse the SDK entry barrier. No public IPC, new signal, principal, permission or renderer work.

## 6. Tasks

### T-1: Qualify build selection and admission without exposing the option

- **Blocked by:** none

Implement AC-1, AC-2 and AC-6 with existing fixtures. Keep the user-facing build path unchanged until T-2.

### T-2: Qualify installed behavior before exposing the option

- **Blocked by:** T-1

Prove AC-3 through AC-7 on the named Mac target.

For AC-6, reuse its T-1 fixture: the installed program must be the admitted output, keep the normal barrier despite the mapped `tsconfig.json`, and pass the exact-version warning control.

Qualify untrimmed compilation first. Record trim separately. Expose `--aot` only after the untrimmed candidate meets the acceptance criteria. Expose `--trim` only after D-3 passes.

Require untrimmed AOT to improve a named installed size, startup, or memory metric beyond observed run variation. Otherwise retain the ordinary build and keep AOT unexposed. If only trim fails qualification, keep qualified untrimmed AOT.

## 7. Test plan & evidence

### E-1: Existing product trial, not release qualification

- **Run:** The [step 7 trial and measurements](https://github.com/gyldlab/keld/issues/1704) compare ordinary and compiled draw.io packages.
- **n:** Two draw.io versions and one small application. The trial reports 13 changed-file refusal cases.
- **Environment:** Apple Silicon macOS; draw.io 31.7.0 and 33.0.9.
- **Limits:** FACT: the author reports 80.2 to 54.0 MB for the 33.0.9 disk image. The [test-only generator](https://github.com/gyldlab/keld/issues/1704#issuecomment-8131407590) is not the shipping builder. These figures do not isolate trim.

### E-2: First-party nonshipping tool pilot

- **Run:** Compare the source, `bun compile` and `bun compile --trim --explain=trim` for `tools/ci_provenance_codegen.ts:1`. Run from the repository root with no arguments.
- **n:** 31 shuffled warm launches per variant after one warm-up. One clean and one deliberately stale input per variant. Two paired source/AOT assertions.
- **Environment:** Linux x86_64, Bun 1.5.0+9749a871a, spec pin. The stale input adds one line inside the generated census block on a disposable copy.
- **Limits:** FACT: full/trimmed ELF sizes were 72,154,640/39,712,848 bytes. Median source/full/trim launches were 9.30/5.31/5.47 ms. All three rejected the stale output. This is not a macOS package or CI benchmark.
- **Disposition:** Keep this tool interpreted. About four milliseconds saved per warm invocation does not justify distributing a 40 MB executable.

### E-3: Successful compilation does not prove import parity

- **Run:** Keep `plugin.mjs` beside an entry. Compare a literal import and `await import(process.argv[2])` with the same module path argument.
- **n:** Two fixtures, interpreted and compiled. Also compare ordinary bundling with `--target=bun --reject-unresolved`.
- **Environment:** Same Bun revision and Linux architecture as E-2.
- **Limits:** FACT: the opaque entry worked interpreted. AOT built with warning TS100064 but could not load the module. Ordinary strict bundling rejected the opaque input and accepted the literal twin. Passing `--reject-unresolved` directly to AOT failed with TS100050. This pair does not prove general eligibility.

### E-4: Literal deferred imports can change entry identity

- **Run:** Run `identity.mjs` directly. Compile a loader containing `await Promise.resolve(); await import("./identity.mjs");`. The entry reports `import.meta.main`, URL and argv. A conditional startup marker runs only when main is true.
- **n:** One paired direct and compiled launch.
- **Environment:** Same Bun revision and Linux architecture as E-2.
- **Limits:** FACT: the direct entry printed the marker and reported its real file URL and arguments. The compiled import reported main=false, a `/$bunfs/root/` URL and `["bun","/$bunfs/root/identity-loader.mjs"]`. This is a compiler fixture, not installed macOS proof. The compiled candidate must prove AC-5 or use the ordinary builder.

### E-5: Compiled entry and relocation feasibility

- **Run:** Compare ordinary Bun with AOT preload, embedded preload arguments, the inspector variant, in-place compilation, and the combination. Move the executable or source directory before the second launch; report entry identity, arguments, inode and resource access.
- **n:** One controlled ordinary fixture and the listed compiler variants, with a simulated delayed preload and earliest dependency marker.
- **Environment:** Linux x86_64, Bun 1.5.0+9749a871a.
- **Limits:** FACT: ordinary control preserved physical entry and resources after relocation. Standard AOT rejected preload flags. Inspector allowed the preload but used virtual entry paths and zero synthetic inode. In-place plus inspector used the original build path after relocation and failed resource access. These are compiler controls, not the actual native Keld barrier or
  macOS acceptance.
- **Disposition:** No public Bun mode alone meets both AC-3 and AC-5. E-7 tests a generated entry with the D-1 replacements.

### E-6: Trim late-use negative control

- **Run:** Compile a fixture that evaluates a runtime-supplied string only when a later branch is selected. Compare untrimmed and trimmed outputs and the pinned trim report.
- **n:** Two executable variants, early branch and runtime-supplied `Bun.color` call. Six positive/negative report-classifier cases.
- **Environment:** Same Bun revision and Linux architecture as E-5.
- **Limits:** FACT: both variants built and their early branch passed. The untrimmed late branch returned the expected color; the trimmed branch exited with ERR_FEATURE_REMOVED. Sizes were 76,586,064/34,875,472 bytes. A compiler report named opaque code; this is not installed macOS or product-size evidence.

### E-7: Startup of a generated entry on the real macOS Host

- **Run:** Compile the installed small application and draw.io 31.7.0 and 33.0.9 with a test generator. It implements a part of D-1 and D-2: the name replacements and the generated entry. Put the result in place of the bundled Bun file, reseal and start each one. Host and Guardian are unchanged at `093c80e21423c6d410303c5c59aff888b8f1651b`.
- **n:** One functional run per case, on the ordinary and the compiled form.
- **Environment:** Apple M4, macOS 26.7.3, Bun 1.5.0+9749a871a.
- **Limits:** FACT: all three applications drew their page. In the small application, the main flag, an existing entry path, a nonzero inode, two arguments and the file name of `execPath` equalled the ordinary form. After `SIGKILL` of the main process, each form came back once with a new process, and its dependency ran before its entry. The compiled program of another
  application was refused: "the opened Bun bytes differ from the sealed bunTreeSha256". Not run: a moved application, a comparison of `Bun.main`, the held-acknowledgement control of AC-3, native addons, dialogs, export and the document cycle of AC-4.

### E-8: What a compiled program cannot load

- **Run:** One entry with an eval Worker, a file Worker, `createRequire`, an import from a computed path and `new Function`, run ordinary and compiled.
- **n:** Six cases, both forms.
- **Environment:** Same as E-7.
- **Limits:** FACT: the ordinary form passed all six. Compiled, the eval Worker and `new Function` passed. The other four failed, and the compiler named the file and line of each one. This is not general: `fork` of a run-time path fails without a message. draw.io has two such messages. One is Keld's own transport. The other is `createRequire('/')` in `fflate`, which needs the
  acceptance in D-1.

### E-9: Benefit of the trial on the installed applications

- **Run:** Compare the E-7 applications in ordinary and compiled form: installed bytes, ULMO disk image, total physical footprint 90 s after an ordinary launch, and time to the first content.
- **n:** Three memory runs and eight alternating starts per form, fresh profile for each memory run.
- **Environment:** Same as E-7. Other programs were running.
- **Limits:** FACT for this hand-built trial, not for output of `keld build`. The start ranges overlap. Draw.io still uses more memory than its Electron original. By source search, neither draw.io version starts a child from `process.execPath`.

| Median, ordinary to compiled | Small app | draw.io 31.7.0 | draw.io 33.0.9 |
|---|---|---|---|
| Installed MB | 143 to 68 | 248 to 184 | 238 to 171 |
| Disk image MB | 51 to 22 | 90 to 64 | 80 to 54 |
| Footprint MiB | 81 to 71 | 323 to 291 | 346 to 330 |
| First content ms, cached | 451 to 398 | 785 to 627 | 1362 to 1336 |

### E-10: Transport checks inside a compiled program

- **Run:** One entry imports the stamped release transport directly, through a second module and with a dynamic import, then opens a link to a test listener. Run it ordinary and compiled. For the compiled form, move the program and take the sources away. Repeat both forms with one line added after the stamp.
- **n:** One run per case: two forms, unchanged and edited, and one compiled form without the separate entry point.
- **Environment:** Same as E-7, without the Host.
- **Limits:** FACT: both unchanged forms shared one transport module, completed HELLO and evaluated the entry once. Both edited forms refused with `KELD-IPC-005` and made no connection. The form without the separate entry point also opened its link, so this run does not show that the entry point is necessary. It is not installed acceptance.

### E-11: Installed acceptance of the shipping option

- **Run:** `compiled_main` in `crates/keld-host/tests/no_flag/macos/compiled_main.rs` runs `keld build --aot` output with the shipping Host. The compiled case in `packages/@keld/api/src/runtime-packed-startup.test.ts` holds each Host reply against the output of the shipping generator. `compile_tests.rs` in `keld-pack` has the compiler controls.
- **n:** One run per case. AC-1: 2 builds. AC-2: 2 programs, exchanged before a restart and before a launch. AC-3: Init and the final subscription held, denied and timed out. AC-4: 4 ends of a generation or a session, 17 changed packages. AC-5: 2 forms, moved. AC-6: 1 mapping, 2 versions. AC-7: 1 moved program without its other sources, 1 edited transport.
- **Environment:** Apple M4, macOS 26.7.3, Bun 1.5.0+9749a871a, debug Host, a small windowless application.
- **Limits:** FACT: all cases passed, and each control of AC-1 to AC-3 and AC-5 to AC-7 failed for its own reason. The held replies use a test listener, not the Host. E-12 has the document cycle of AC-4. Not run: a second Mac.

### E-12: Draw.io document cycle

- **Run:** Package draw.io with the shipping generator and Host, ordinary and compiled. In a real window, open a document through the native panel, change its label, save, cancel a quit, discard a quit, start again and reopen. Read the saved file after each step. Run the compiled application from another folder with a space and a non-ASCII letter in its path.
- **n:** One complete run per form for draw.io 31.7.0 and 33.0.9.
- **Environment:** Same as E-11, release Host. The packages come from the trial packer, not from `keld build`.
- **Limits:** FACT: every step passed in all four applications, and both forms saved identical bytes. All processes ended after each quit. A run with an unchanged label failed the file check. After an edit and an immediate discard, 33.0.9 kept its own draft file in both forms. Not run: export, the original Electron application, the no-op write that AC-4 names.

### E-13: Size, start and memory of the shipping form

- **Run:** Package draw.io as in E-12, with the generator at `8df12b02`. Start both forms in turns from a warm cache. For memory, start one application at a time in the background and read the footprint after 90 s.
- **n:** 12 starts per form. Memory: 2 or 3 runs per form. One build per size.
- **Environment:** Same as E-12. Other programs were running. [Raw data](https://github.com/gyldlab/keld/issues/1632#issuecomment-8218394553).
- **Limits:** FACT: 31.7.0 showed content sooner in all 12 pairs, 33.0.9 in 7 of 12, so a start gain for 33.0.9 is not proven. The Bun process used 20 to 24 MiB less in every run. Totals of 33.0.9 vary by 40 MiB with the state of its page. Not measured: the compiled form against Electron in one session.

| Median, ordinary to compiled | draw.io 31.7.0 | draw.io 33.0.9 |
|---|---|---|
| Installed bytes | 247,994,449 to 183,855,848 (25.9% less) | 237,987,988 to 170,713,931 (28.3% less) |
| Disk image bytes | 89,778,175 to 64,437,560 (28.2% less) | 80,258,115 to 54,014,097 (32.7% less) |
| Official Electron arm64 disk image | 158,751,286 (compiled: 59.4% less) | 155,134,111 (compiled: 65.2% less) |
| Window, ms | 666 to 571 | 654 to 589 |
| First content, ms | 796 to 692 | 1372 to 1282 |
| Bun process, MiB | 40 to 17 | 36 to 16 |

## 8. Review gates triggered

Public API: one proposed AOT build mode, an optional trim modifier and the accepted-warning entry in `keld.build.ts`. Permission model: review admission and pre-entry ordering. Private launch protocol: review any closed variant encoding before implementation. No new dependency or unsafe operation proposed.

## 9. Perf impact

E-9 measures the trial and E-13 the shipping design. For trim, alternate ordinary, compiled and trimmed builds using identical input, architecture and signing conditions. Separate first launch from warm starts. Report median and spread, DMG and installed bytes, and total process footprint. No claim from E-2 transfers to the app.

## 10. Open questions, blockers & unknowns

### B-1: Exact specification approval

- **Status:** closed
- **Owner:** GYLDLAB maintainer
- **Impact:** It covers the text at `e936ce5d`. B-3 covers the later changes.
- **Check:** [Six-lane review and owner approval of e936ce5d](https://github.com/gyldlab/keld/pull/1740#issuecomment-8200353179).

### B-2: Compiler entry eligibility

- **Status:** closed
- **Owner:** GYLDLAB runtime and packaging owners
- **Impact:** A compiled main starts with a generated entry. Relocation and full entry identity remain with AC-5. AC-3, AC-6 and AC-7 also gate exposure.
- **Check:** E-7, E-8 and E-10 on the pinned macOS arm64 compiler.

### B-3: Approval of the generated entry

- **Status:** closed
- **Owner:** GYLDLAB maintainer
- **Impact:** It covers the text at `f3a72238`, which changed D-1 and D-2 and added AC-6 and AC-7 after B-1. B-4 covers the later changes.
- **Check:** [Owner approval of f3a72238](https://github.com/gyldlab/keld/pull/1740#issuecomment-8213332382).

### B-4: Approval of the shipping option

- **Status:** closed
- **Owner:** GYLDLAB maintainer
- **Impact:** It covers the text at `ab4c2d53`: the ordinary-build list, the unused-warning rule and the child-process limit in D-1, the refused `--trim`, and the transport exception.
- **Check:** [Owner approval of ab4c2d53](https://github.com/gyldlab/keld/pull/1751#issuecomment-8216720944).
