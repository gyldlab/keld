# Spec: complete build-config disposition without executable evaluation

- Status: draft
- Tracker: GH-492
- Owner: @0monish (approval pending)
- Updated: 2027-01-02
- Pin: 46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef

Related tracking: #517.
Publication: future implementation draft; documentation only. A merge approves no code.

## 1. Goal & non-goals

Define the future translator that inventories every input field of an Electron build configuration and produces an auditable
disposition against an approved Keld build schema. A disposition means mapped, explicit divergence (▲), or unsupported/manual
(✘). Completeness is measurable even when the destination schema or target is unavailable. The user's November 6 specification
expansion authorizes this draft; GH-492 remains parked for implementation.

Non-goals: changing or extending `keld build`; approving the destination schema; executing build hooks, signing or publishing an app; a
sandbox for JavaScript evaluation; interpreting executable configuration by default; reproducing Electron's ASAR archive or V8
fuses; changing the first migration proof's output; the update bridge in GH-583.

## 2. Spec refs

- [GH-492 tracker and predecessor decisions](https://github.com/gyldlab/keld/issues/492)
- [Build/runtime architecture and build boundary](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/architecture/06-runtime-and-tooling.md)
- [Compatibility/configuration ownership](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/architecture/04-electron-compat.md)
- [Canonical ExpectedAppIdentity](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-pack/src/expected_identity.rs)
- [Live and reserved CLI verbs](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/crates/keld-cli/src/verb.rs)
- [KEL-254 installed Windows root binding](https://github.com/gyldlab/keld/blob/46b303f5fe0b64a90fc1c54c2e0c9817a331b4ef/docs/specs/kel254-windows-installed-root-boot.md)
- Local macOS build schema: `docs/specs/gh1404-macos-local-app-packaging/design.md:68-91`
- [draw.io Windows x64 config](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/electron-builder-win.json)
- [draw.io Windows arm64 config](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/electron-builder-win-arm64.json)
- [draw.io Linux/macOS config](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/electron-builder-linux-mac.json)
- [draw.io AppX config](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/electron-builder-appx.json)
- [draw.io Snap config](https://github.com/jgraph/drawio-desktop/blob/2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e/electron-builder-snap.json)
- [Electron44.4.5 nine FuseV1Options](https://github.com/electron/electron/blob/694f45852a0f1726cd23bfd379854de489cccb65/docs/tutorial/fuses.md)

Verified source and limits: All five pinned draw.io JSON files were read. They contain custom hooks, publisher-name arrays, nested file associations,
platform metadata, Linux targets, an arm64 portable target, an x64 MSI target, per-machine NSIS and user-selectable installation roots. `keld build` is live for `macos-arm64` only (`crates/keld-cli/src/verb.rs:4`, `README.md:240-259`). It reads a closed `keld.build.ts`
with the literal fields `target`, `signing`, `bundleVersion`, `minimumSystemVersion`, `icon`, `resources`, `host`, `bun` and `outDir`.
That schema serves one local macOS target. It is not an approved general destination for this translation, and its own
non-goals exclude arbitrary Electron build-config translation.
The architecture sketch is not a parser. The
nine upstream fuse names below come from the pinned Electron tutorial. No configuration was evaluated and no app hook ran.

All proposed API, schema, ownership and permission changes below are future contracts.
This documentation PR changes no runtime boundary and approves none of those changes.

## 3. Acceptance criteria

Where a negative control lists alternatives, run one fault per trial.

### AC-1: Emit config only against an approved schema

- **Given:** A translation run and a named destination schema.
- **When:** The translator prepares build-config output.
- **Then:** The implementation cites the exact approved build-schema revision and admitted target cells. Without it, only
  an inventory/report is allowed; no guessed executable config is emitted. The existing scoped local macOS build is
  unchanged.
- **Negative control:**
  - **Single fault:** Use the `macos-arm64` `keld.build.ts` schema to emit a Windows target.
  - **At-risk precondition:** The input requests a target that the schema does not admit.
  - **Expected RED:** Admission emits a Windows config.

### AC-2: Account for every input field

- **Given:** The five pinned draw.io configs.
- **When:** The report is produced.
- **Then:** Each of the five pinned configs has a report whose input field-instance count equals mapped plus ▲ plus ✘
  counts. Every object member, nested member and array-element path is accounted for exactly once; container rows name
  their children. Unknown fields are retained as ✘ with their source location.
- **Negative control:**
  - **Single fault:** Insert an unknown nested field and delete its report row.
  - **At-risk precondition:** An independent tree walker enumerates the same input.
  - **Expected RED:** The walker finds no row for one path.

### AC-3: Parse static data only

- **Given:** A JSON or YAML config.
- **When:** The translator parses it.
- **Then:** JSON and YAML use a closed static-data parser with duplicate-key rejection, bounded size/depth and explicit
  handling of YAML aliases/tags. Unsupported syntax produces a located error and no output config. Deterministic output
  ordering preserves meaningful array/glob order.
- **Negative control:**
  - **Single fault:** Add a duplicate `appId`, an executable YAML tag, an over-bound alias expansion or reordered
    exclusion globs.
  - **At-risk precondition:** The mutated file reaches the parser.
  - **Expected RED:** An output config appears, or the meaning changes without a report.

### AC-4: Keep one identity and tree owner

- **Given:** A config with `appId`, files and ASAR settings.
- **When:** The translator maps them.
- **Then:** The report routes `appId` through Pack's canonical ExpectedAppIdentity owner. Files/globs and ASAR/unpack
  settings receive plain-tree dispositions with exclusions and resources preserved; a signing container or ignored unpack
  hint never becomes a second trust/parser path.
- **Negative control:**
  - **Single fault:** Emit a different app ID in generated metadata, or package an excluded file.
  - **At-risk precondition:** Expected identity and input tree are known independently.
  - **Expected RED:** The identity or tree comparison does not detect the difference.

### AC-5: Give every target its own row

- **Given:** A config that requests several targets and installer modes.
- **When:** Targets are admitted.
- **Then:** Every requested target/architecture and installer mode has its own row. `nsis.perMachine` and
  `allowToChangeInstallationDirectory` require approved installation authority and KEL-254 root binding. Portable, MSI,
  AppX, Snap and unsupported architecture rows cannot be silently mapped to a direct-updater target.
- **Negative control:**
  - **Single fault:** Label the draw.io arm64 portable target as Windows x64 `PerUserDirect`.
  - **At-risk precondition:** Target admission reads the row.
  - **Expected RED:** The row is admitted.

### AC-6: Execute no hook

- **Given:** A config with custom hooks or sign scripts.
- **When:** The default translation runs.
- **Then:** All custom JavaScript hooks, custom sign functions and Forge hooks are ✘ manual with exact source paths. The
  translator invokes no application hook, including beforePack, afterPack, afterSign and msiProjectCreated.
- **Negative control:**
  - **Single fault:** Let the translator call one hook that writes a sentinel outside the report directory.
  - **At-risk precondition:** The hook path is readable by the translator.
  - **Expected RED:** The sentinel exists after translation.

### AC-7: Refuse executable config by default

- **Given:** A JavaScript or TypeScript config.
- **When:** Translation runs without an explicit evaluation flag.
- **Then:** Executable Forge/JS/TS configuration is rejected by the default path with an exported-JSON alternative. Any
  separately approved developer-run evaluator requires an explicit invocation and warning before evaluation, records
  resulting data provenance, and makes no sandbox claim. The translator invokes no lifecycle hook. Evaluation has no
  containment, so the config's own module code can run hook code; the warning and the report say so.
- **Negative control:**
  - **Single fault:** Let the default path import the config.
  - **At-risk precondition:** The config has an import-time side effect.
  - **Expected RED:** A marker file or child process appears.

### AC-8: Report exactly nine fuses

- **Given:** The pinned fuse reference set.
- **When:** The fuse report is produced.
- **Then:** The fuse report contains exactly the nine pinned FuseV1Options in section4.3, one row each, with an
  explanation of the Keld analogue or absence. Configuration-specific fuse values may be unknown when hidden in an
  unexecuted hook; unknown is not disabled.
- **Negative control:**
  - **Single fault:** Delete `WasmTrapHandlers`, duplicate `RunAsNode` or infer false from an unread hook.
  - **At-risk precondition:** The checker holds the reference set independently.
  - **Expected RED:** The exact-set or evidence check passes.

### AC-9: Claim no signing or distribution result

- **Given:** A config with signing and publication fields.
- **When:** The translator reports them.
- **Then:** Signing/notarization, entitlements, publication, associations, metadata, installer flags and target tool
  settings are individually mapped or explicitly manual. No translator output claims valid signing, notarization,
  distribution compatibility or update reachability from configuration alone.
- **Negative control:**
  - **Single fault:** Record a local ad-hoc bundle as Developer ID distribution evidence.
  - **At-risk precondition:** The config requests signing or notarization.
  - **Expected RED:** The report shows the row as mapped and successful.

### AC-10: Keep the manifest deterministic

- **Given:** Recorded input digests and an existing output config.
- **When:** Translation runs again.
- **Then:** A deterministic manifest records input commit/digest, parser version, approved schema pin, field dispositions
  and unresolved prerequisites. Re-running on identical inputs yields identical semantic report/config, and any blocked
  field keeps the whole generated build proposal non-executable until explicitly resolved.
- **Negative control:**
  - **Single fault:** Change one input after its digest is recorded, or overwrite an existing config without the replace
    workflow.
  - **At-risk precondition:** The earlier output and digest exist.
  - **Expected RED:** The run accepts the input or replaces the file.

## 4. Design

### 4.1 Data and authority boundary

The input is source data; the output is a proposed configuration plus a disposition manifest. The translator owns only
interpretation/reporting, never build, signing or installer authority. Reuse the migration inventory/parser and diagnostics when
their approved contracts admit these formats. Pack remains the only canonical ExpectedAppIdentity serialization owner. The
approved packaging schema owns destination field names, target admission and artifact semantics. Do not create another config
schema inside this ticket.

Default processing: identify file and parser → parse bounded static data → enumerate source field instances independently →
compute dispositions against the pinned approved schema → compare exact coverage → write separate reviewable outputs. Missing
schema may produce an inventory only; it cannot cause guessed target fields.

### 4.2 Required source-field decisions

| Source family | Required disposition |
| --- | --- |
| appId | Canonical Pack identity; mismatch is a blocker. |
| files, asar, asar.unpack / unpack variants | Plain admitted tree; preserve excludes; explain dropping ASAR. |
| targets and architecture | One admitted or blocked row per target/architecture, including portable. |
| nsis.perMachine | Installation mode and updater authority selected by their owner. |
| allowToChangeInstallationDirectory | Installer selection bound to KEL-254 launch identity. |
| signing, notarize, entitlements | Declarative mapping only when schema admits it; scripts remain manual. |
| publish / channel | Build publication intent only; no runtime Host feed authority. |
| fileAssociations / extendInfo | Preserve nested platform meaning or list the exact unsupported member. |
| custom hooks / custom sign | Manual; record filename without importing or executing it. |
| unknown keys / unadmitted targets | Explicit ✘ with source path, reason and owning next decision. |

A report row has source file, JSON-pointer-like instance path, source location, source value category, disposition, target
schema path if mapped, rationale and blocking owner/reference. Containers and leaf instances use distinct row kinds so a summary
row cannot hide unknown descendants. Arrays preserve index and order; exclusions are not sorted as if commutative. A report may
display redacted sensitive values, but the field path and disposition remain visible.

### 4.3 Nine-fuse baseline

| FuseV1Options member | Proposed disposition basis |
| --- | --- |
| RunAsNode | ▲ Electron flag does not configure Bun's Host-owned launch. |
| EnableCookieEncryption | ▲ No fuse mapping; storage/session owner must state equivalent limits. |
| EnableNodeOptionsEnvironmentVariable | ▲ Existing owned role environment, not an Electron binary switch. |
| EnableNodeCliInspectArguments | ▲ Host launch/debug policy; no automatic debugger capability. |
| EnableEmbeddedAsarIntegrityValidation | ▲ Keld package integrity is a separate signed-tree contract. |
| OnlyLoadAppFromAsar | ▲ No ASAR loader; admitted plain-tree boot is separately verified. |
| LoadBrowserProcessSpecificV8Snapshot | ✘ Manual/unsupported V8-specific artifact. |
| GrantFileProtocolExtraPrivileges | ✘ No automatic file-origin privilege grant. |
| WasmTrapHandlers | ▲ Engine-specific behavior; no equivalent fuse asserted. |

These are proposed migration explanations, not claims of equivalent runtime protection. Record both the full reference set and
the requested value where statically known. draw.io's afterPack points to a fuse script; this translator must not execute it to
fill an unknown value. Changes to the upstream pinned reference set require a reviewed report revision.

### 4.4 Executable config and transactional output

Recommend exported JSON for Forge. A future developer-run evaluation is an ordinary execution of trusted project code with the
developer's authority; it is a separately approved CLI mode, not an automatic fallback and not containment. The warning precedes
evaluation and the report records it. The translator does not invoke hook function bodies. Module evaluation can still call them. Dynamic values that cannot be
represented in exported JSON stay manual.

Outputs are staged in an owned destination and published together after exact coverage succeeds. Invalid input, schema mismatch
or write failure preserves any pre-existing config. Report-only output must clearly distinguish blocked generation from
successful build-config emission. Never change `keld build` behaviour as a side effect.

## 5. Boundaries

Files initially allowed: future translator/report modules under the migration/tooling owner, their focused fixtures and these
docs. Proposed public config/output shapes, error-code allocation and CLI flags need the packaging/tooling owners' exact
approval. Do not edit the local packaging code or spec, KEL-254, runtime policy, update manifests, signing helpers, global schema/CI or existing migration
output without coordinated ownership. Parsing file size, nesting, aliases, glob expansion, report rows and total output bytes
require numeric caps before implementation; protocol frame limits do not supply parser budgets.

## 6. Tasks

### T-1: Pin the schema and fixtures

- **Blocked by:** none

Pin the approved destination schema and exact five-config/fuse fixtures; independently enumerate source field paths and record
all target blockers. Resolve parser/size/output limits before code.

### T-2: Add static parsing and the coverage report

- **Blocked by:** T-1, Q-2

Implement bounded static parsing and the exact-coverage report in the existing tooling seam. Add hook/executable-config sentinel
controls and deterministic outputs; leave `keld build` behaviour unchanged.

### T-3: Add approved mappings

- **Blocked by:** T-2, Q-1, Q-3

Add approved mappings for canonical identity, tree/resources, target/install mode and platform metadata. Report every
unsupported/custom field; independently compare emitted tree and identity against the source.

### T-4: Review reports and publish receipts

- **Blocked by:** T-3, Q-4, Q-5

Review the five complete reports and all nine fuse rows, exercise malformed-input/write-failure/overwrite controls, and publish
exact receipts. Keep distribution, native install and build-schema approval gates separate.

## 7. Test plan & evidence

The independent oracle for completeness is a second simple source-tree enumerator, not the translator's own disposition list.
Golden fixtures cover all five immutable draw.io files and a minimal Forge-exported JSON object. Add nested-unknown,
duplicate-key, escaping/location, alias-budget, glob-order and hook-side-effect mutations. The original config corpus is read as
source; no hooks or signing tools execute. For future native packaging, each admitted mapping also requires the packaging
owner's artifact/installed-launch tests. This batch provides the specification, not those receipts.

Every acceptance criterion has an independently observable outcome and named negative control.
Record source commit, pinned reference, exact platform/runtime and raw receipt for every claimed result.
AC-n is tested by the fixture or mutation named in its negative control. None of these tests has run.

## 8. Review gates triggered

Public API/configuration and tooling review apply when output schema, CLI or report shape changes. Security review applies to
executable-config evaluation, identity/resource mapping and target/install-mode claims. Dependency/unsafe review is conditional
on implementation choices and is not pre-approved. The local macOS packaging spec and first-proof migration work remain separately owned. The parked implementation remains blocked by an approved build schema and the section 10 choices.

Status remains draft. Implementation requires the section 10 decisions and approval of the exact contract.
Draft publication does not approve an upstream dependency or change a parked implementation schedule.

## 9. Perf impact

Static inventory cost should scale with input bytes and enumerated field count. No runtime app-startup effect is intended. Bound
YAML expansion, glob enumeration and output size; keep hooks and full builds out of translation. Measure representative config
size, parse/report time and peak memory after implementation before setting numeric budgets. No benchmark was run.

## 10. Open questions, blockers & unknowns

### Q-1: Destination schema

Packaging owner: approve the exact destination schema, its relation to the local macOS `keld.build.ts` schema, and a versioned
field-admission mechanism. No general schema is approved by this document.

### Q-2: Parser and budgets

Tooling owner: select static JSON/YAML parser, duplicate-key/alias policy, numeric budgets, output transaction and overwrite
workflow. Reuse existing tools where their contract fits.

### Q-3: Installation targets and modes

Installation owners: settle each target, perMachine mode, portable/MSI/AppX/Snap behavior and user-chosen root mapping; do
not infer admission from a source target name.

### Q-4: Developer-run evaluator

Tooling/security owners: decide whether the explicit developer-run executable-config mode is needed at all. Exported JSON
remains the recommended path; approve warning and provenance before any evaluator.

### Q-5: Fuse dispositions

Compatibility owner: accept the nine fuse dispositions and explicit runtime-divergence wording. Source-level settings are not
proof of equivalent protections.

Platform gaps remain explicit. No unexecuted acceptance test is reported as passed.
