# GH-497 references and acceptance

Part of: [index](index.md)
Owns: Governing references and the 18 first-proof criteria.

## 2. Spec refs

- [Architecture 04](../../architecture/04-electron-compat.md) §§1–4,6 and [06](../../architecture/06-runtime-and-tooling.md) §2 own developer UX and reserved-verb distinction; [07](../../architecture/07-agent-experience.md) §§2,4 owns the live error/finding shapes.
- [Architecture 03](../../architecture/03-security.md) §3, [KEL-78/#586/#588](https://github.com/gyldlab/keld/issues/588) own explicit root `keld.permissions.jsonc.profile`, admission and its exact security-forfeit text; no implicit Legacy.
- [GH #541](https://github.com/gyldlab/keld/issues/541), #552/#542 own **exact per-window** `el:<channel>` permission parsing, evaluation and navigation generation. [GH #499](https://github.com/gyldlab/keld/pull/1170) owns the pinned draw.io artifact, not a generic analyzer.
- #452 owns role-env/session facts under KEL-75; #453 owns the single-instance declaration; #502 owns the installed package's single ESM/CJS entry and exports map; #499 supplies the migrated installed-artifact/graph evidence. [GH #593](https://github.com/gyldlab/keld/issues/593) owns the
  no-runtime-auto-install spawn contract and its launch-side prerequisite under KEL-75. The existing CLI boot/package and Host spawn owners must consume graph admission before evaluation; this spec does not assign graph inspection to the package entry. #491 owns the `electron-updater` adapter; #478 owns
  host-dialog grants. #587/#500/#589 own test corpus, authentic receipts and scoring.
- Existing consumers: `crates/keld-core/src/hello.rs` reads root `name` and `entry` ; `crates/keld-cli/src/doctor.rs::DoctorFinding` serializes `label,ok,detail,error?` , with `KeldErrorObject {code,message,cause?,fix,docs}` . `keld_permissions_explain` currently evaluates the live manifest without a
  recorder; channel explanation is not yet supported.

## 3. Acceptance criteria

### AC-1: Read-only analysis (M01)

- **Given:** No `--write` / analyze an existing project.
- **When:** Analyze without write opt-in.
- **Then:** Zero filesystem mutations, child processes or package installations; adding a write before opt-in fails
- **Negative control:**
  - **Single fault:** Add one filesystem write before opt-in.
  - **At-risk precondition:** An existing project is analyzed without write opt-in.
  - **Expected RED:** The before/after file census detects the write.

### AC-2: Reversible writes (M02)

- **Given:** `--write` with a diff.
- **When:** Apply the approved diff.
- **Then:** An immutable preimage, planned file list and reversible before/after file hashes; one unlisted file or irrevertible write fails
- **Negative control:**
  - **Single fault:** Write one file outside the planned list.
  - **At-risk precondition:** There is an approved diff and a real writable project.
  - **Expected RED:** The write receipt or file census detects the unlisted edit.

### AC-3: Separate Legacy consent (M03)

- **Given:** `--write` requests `profile: "legacy"`.
- **When:** Request Legacy in a write operation.
- **Then:** Separate affirmative security-forfeit consent, not implied by `--write`, Electron sandbox flags, or env; removing separate consent fails
- **Negative control:**
  - **Single fault:** Remove the separate Legacy consent check.
  - **At-risk precondition:** The user opts in to writes but has not consented to Legacy.
  - **Expected RED:** The write wrongly selects Legacy.

### AC-4: Named output owners (M04)

- **Given:** A proposed writable key is reported.
- **When:** Report the proposed writable key.
- **Then:** Its file, grammar, exact owner and consuming test ID are mapped in §4; deleting owner or using a guessed unimplemented key fails
- **Negative control:**
  - **Single fault:** Remove the owner from one proposed key.
  - **At-risk precondition:** A proposed writable key reaches the report.
  - **Expected RED:** The report contains an ownerless writable key.

### AC-5: Single root profile (M05)

- **Given:** Profile declaration is produced.
- **When:** Produce the profile declaration.
- **Then:** Only unique root `keld.permissions.jsonc.profile` strict/legacy from #586/#588; moving it to config, duplicating/nulling it fails
- **Negative control:**
  - **Single fault:** Move the profile into the config file.
  - **At-risk precondition:** The selected profile reaches serialization.
  - **Expected RED:** The profile is not at the required permissions root.

### AC-6: Exact role environment (M06)

- **Given:** Declared role environment is proposed.
- **When:** Propose the declared role environment.
- **Then:** #452-approved exact field only; `KELD_`-prefixed names, loader variables or environment authority fail
- **Negative control:**
  - **Single fault:** Emit KELD_APP_LINK as a role environment key.
  - **At-risk precondition:** The role-environment input reaches validation.
  - **Expected RED:** The forbidden key appears in the proposal.

### AC-7: Method-compatible channel grants (M07)

- **Given:** Channel grants are proposed.
- **When:** Build the literal grant proposal.
- **Then:** Each literal `el:<channel>` requires an observed, implemented main-bound operation intersecting a **method-compatible active** main-side literal registration: `send` → `on` /`once`; `invoke` → `handle` /`handleOnce` only if the invoking facade supports `invoke` . An unsupported or non-main-bound
  call contributes no grant. The literal is then additionally bound to a Host-owned window/document identity for actual authority. `el:*` , comment-only, computed, renderer-derived or unioned channels fail
- **Negative control:**
  - **Single fault:** Treat an active handle registration as compatible with send.
  - **At-risk precondition:** The source contains send and only an active handle for the same literal.
  - **Expected RED:** The method mismatch incorrectly creates a grant.

### AC-8: No inferred filesystem grants (M08)

- **Given:** System grants are proposed.
- **When:** Build the system grant proposal.
- **Then:** Only actual approved `app.system` dialog/menu literals; the first-proof migrator does not generate or edit filesystem scopes. Dialog use or Legacy selection never infers filesystem grants, `$VAR` expansion, hostless globs or updater network grants; one wildcard or guessed grant fails. Existing
  separately approved scopes remain governed by the filesystem boundary in §4
- **Negative control:**
  - **Single fault:** Infer a filesystem scope from a dialog call.
  - **At-risk precondition:** The source uses a dialog but has no independently approved filesystem scope.
  - **Expected RED:** The proposal adds a filesystem scope.

### AC-9: Single Electron resolution (M09)

- **Given:** Package dependencies/scripts are proposed.
- **When:** Produce the dependency and script proposal.
- **Then:** One `electron` dependency declares the approved #502 package alias, `electron-updater` declares #491's adapter, and Electron-binary/builder scripts are removed/replaced. Declaration success does not establish installed-graph or launch admission; a second resolver, surviving binary script or stale
  lock/install reported as qualified fails
- **Negative control:**
  - **Single fault:** Leave an Electron binary launch script in the proposed result.
  - **At-risk precondition:** The input contains an Electron binary launch script.
  - **Expected RED:** The old binary script survives the proposal.

### AC-10: No generated overrides (M10)

- **Given:** Migration outputs are enumerated.
- **When:** Enumerate permitted migration outputs.
- **Then:** `keld.build.ts`, `keld.compat.ts`, Bun alias and tsconfig/jsconfig Electron resolver mappings are not generated, each with a printed reason. Only already-owned, explicitly approved reversible removals are allowed; generating an override or editing an unowned inherited configuration fails
- **Negative control:**
  - **Single fault:** Generate an Electron resolver override.
  - **At-risk precondition:** The proposal includes Electron resolution.
  - **Expected RED:** The output includes a forbidden override.

### AC-11: Honest static report (M11)

- **Given:** Static report is printed as text/JSON.
- **When:** Render the same static result as text and JSON.
- **Then:** ✔/▲/✘/unclassified counts and every dropped input with reason, owner and next action; `compat score: 91%`, `expected to run` or unqualified percentage fails
- **Negative control:**
  - **Single fault:** Report an unqualified compatibility percentage.
  - **At-risk precondition:** The result reaches the report renderer.
  - **Expected RED:** The report presents a compatibility score.

### AC-12: Only committed product claims (M12)

- **Given:** Product claim is requested.
- **When:** Evaluate whether the requested product claim can be printed.
- **Then:** KEL-74 claim line only for a documented **committed** corpus ID with complete current manifest/evidence; synthetic/source-only green or unknown installation fails
- **Negative control:**
  - **Single fault:** Accept a synthetic-only result as product evidence.
  - **At-risk precondition:** The input has synthetic evidence but no qualifying committed corpus.
  - **Expected RED:** The product claim is emitted without qualifying evidence.

### AC-13: Explain discarded inputs (M13)

- **Given:** Existing source inputs are ignored.
- **When:** Report inputs that the migrator does not carry forward.
- **Then:** `disableBlinkFeatures`, unsupported Chromium command-line switches and updater `setFeedURL` values are reported with reason, not silently re-created as grants; hiding one dropped input fails
- **Negative control:**
  - **Single fault:** Hide one ignored setFeedURL value.
  - **At-risk precondition:** The scanner observes an unsupported setFeedURL input.
  - **Expected RED:** The report omits a discarded input.

### AC-14: Existing finding shape (M14)

- **Given:** Report error is serialized.
- **When:** Serialize the rejected result.
- **Then:** Reuse actual `DoctorFinding` and nested `KeldErrorObject` field shapes and appropriate existing error registry owner; inventing success for rejected inputs or a fake live CLI result fails
- **Negative control:**
  - **Single fault:** Serialize a known rejection as success.
  - **At-risk precondition:** A rejected input reaches the serializer.
  - **Expected RED:** The serialized finding misreports the rejection.

### AC-15: Admit the installed graph before evaluation (M15)

- **Given:** A migrated installed graph is submitted for launch.
- **When:** Attempt launch through the actual staging and Host path.
- **Then:** #499 supplies the approved producer/lock/file identities and actual importer-specific resolution; the existing staging/Host launch path consumes admission before application or dependency evaluation, bound to the actual delivered graph on every generation. Missing alias, root substitution, nested
  shadowing or changed inputs must produce the owning typed Keld diagnostic before any app/foreign sentinel; import-to-check or reuse of stale admission fails
- **Negative control:**
  - **Single fault:** Reuse an admission result after a bound input changes.
  - **At-risk precondition:** An admitted installed graph changes before another generation.
  - **Expected RED:** The app or foreign sentinel runs instead of a typed refusal.

### AC-16: Exact effective configuration (M16)

- **Given:** Effective runtime configuration can affect a reserved Electron specifier.
- **When:** Resolve all reserved names from the actual importer.
- **Then:** All five names resolve through the admitted package/exports under the actual importer and runtime conditions, including relevant ancestor tsconfig/jsconfig, inherited `extends` and wildcard mappings. Removing only literal root `paths.electron` , inspecting only the nonce directory, or allowing a
  redirect of one subpath fails
- **Negative control:**
  - **Single fault:** Allow one reserved subpath to redirect.
  - **At-risk precondition:** The effective inherited configuration redirects a reserved subpath.
  - **Expected RED:** The redirected path is admitted.

### AC-17: Real layout and transport identity (M17)

- **Given:** The real entry is delivered into a launch layout.
- **When:** Check the delivered layout and actual transport instance.
- **Then:** Required entry-relative sibling code, preload and assets are present with the original path semantics; upward dependencies are intentionally admitted; the actual SDK import and canonical transport preload use the qualified transport instance/capture. A missing sibling/asset or second transport
  instance fails; equal bytes or a transport stamp alone cannot pass
- **Negative control:**
  - **Single fault:** Remove one required sibling or asset.
  - **At-risk precondition:** The original entry needs that sibling or asset.
  - **Expected RED:** The incomplete layout is treated as qualified.

### AC-18: Disable auto-install on every generation (M18)

- **Given:** The Host launches or restarts a Bun role, including one with an approved declared environment key.
- **When:** Launch or restart the owned Bun role.
- **Then:** #593's approved spawn contract disables runtime auto-install on every owned generation, with no install-cache fallback and an actionable typed failure. Removing the guard for either an ordinary or declared-env launch fails; a no-auto-install pass cannot substitute for M15 admission
- **Negative control:**
  - **Single fault:** Remove the no-auto-install guard from the declared-environment launch.
  - **At-risk precondition:** A role with an approved declared environment starts with the disposable install-cache sentinel.
  - **Expected RED:** The declared-environment launch can use the install-cache fallback.
