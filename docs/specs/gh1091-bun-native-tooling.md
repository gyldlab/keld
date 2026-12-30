# Spec: Stable Bun and native JavaScript tooling

Status: implementing
Linear: KEL-177 · Public: GH-1091 (user-requested combined PR) · Owner: GYLDLAB · Updated: 2026-12-28

Approved by the repository owner in this session, 2026-10-23: continue with stable
Bun 1.4.4 native formatting; track native lint until it is available in stable.

## 1. Goal & non-goals

PR #1674 proposes stable Bun 1.5.0 for active runtime pins, CI and setup guidance.
Keep native formatting and its non-writing check for contributors and generated apps.
The [1.5.0 release](https://bun.com/blog/release-notes/bun-v1.5.0) includes `bun lint`.
PR #1675, not the upgrade, proposes activating it in KELD.

Non-goals: weaken strict TypeScript checks, relabel historical receipts, change
application runtime ownership or permissions, claim faster builds, add a third-party
formatter/linter, or silently upgrade the application runtime to canary.

## 2. Spec refs

No boundary change. Architecture 06 §1 owns the supervised, pinned Bun runtime;
architecture 07 owns developer/agent tooling. Existing KEL-77 differential tests keep
their oracles. Public claims remain independently owned by CONTRIBUTING.md.

## 3. Acceptance criteria (binary, each becomes a test)

1. Every active setup-bun step, packageManager field and strict runtime assertion
   selects exactly 1.5.0; stale versions, canary, latest or prefix-lookalikes fail pin admission.
2. The existing package tests and Rust gates pass with the selected stable binary.
   The four package type checks use native Bun on the same strict TypeScript projects.
   A type error fails the check. No build output is written. Identify unrun platforms.
3. Repository JavaScript/TypeScript formatting uses native `bun fmt --no-script`;
   its check variant returns nonzero for deliberately unformatted input without
   modifying it, formatting repairs it, and a second check leaves it unchanged.
4. `keld create` emits a dependency-free package with `format` and `format:check`
   scripts running the same native commands. A real generated app passes both;
   intentionally unformatted app code fails its check before formatting fixes it.
5. Generated JavaScript/TypeScript artifacts are updated only through their owning
   generators. Formatting a generated output and regenerating must agree; an
   incompatible generator is corrected at its owner before enabling the gate.
6. CI and `just ci` execute the formatter check for affected JavaScript inputs,
   including scaffold and generator inputs. Removing the command or its required
   admission dependency makes a negative control fail.
7. No successful lint check, native lint script or shipped-lint claim exists unless
   the selected, exact upstream tool version actually supports native lint. Upstream
   support alone is not evidence that KELD runs it.

8. `bun lint --no-script` passes on the repository with zero warnings. For each rule
   family that the hook test plants (unawaited promise, `any`, `@ts-ignore`, empty
   catch, import order, import cycle, shared-type placement, member order) the staged
   violation is refused by rule name and its repair is accepted.
9. Exported types of `@keld/api` and `@keld/electron` live in `src/types/`. Public
   exports from each `index.ts` are unchanged.
10. Workspace clippy with warnings denied passes with the T3 Rust rules on the macOS,
   Windows and Linux targets. No suppression in the workspace lacks a reason.
11. The hook gives the same verdicts with and without AI-agent environment variables.

## 4. Design

Reuse the upstream Bun binary and existing `just`/CI inventory, input-fingerprint
generator, package manifests and CLI template owner. Do not add a second formatter
implementation or a formatter runtime dependency.

The `typecheck` scripts for `@keld/api`, `@keld/electron`, `@keld/electron-updater`
and `@keld/kipc` run
`bun check --no-script -p tsconfig.json` on pinned stable Bun. Keep the existing
strict project configurations, input coverage and semantic tests. Formatting,
linting and the Node compatibility tests remain separate contracts.

Repository formatting calls native Bun directly with
`"**/*.{js,jsx,mjs,cjs,ts,tsx,mts,cts}"`, including tests, tooling and nonignored
untracked sources. Root `bunfig.toml` owns formatter configuration. Its two literal
`ignorePatterns` preserve the byte-pinned draw.io `electron-preload.js` and
`electron.js` fixtures under
`crates/keld-wv/tests/fixtures/windows_preload_feasibility/source_binding/vendor/drawio/src/main/`.
The existing direct-native formatter test in `tools/ci_workflow_security.test.ts`
checks those exclusions, unchanged excluded bytes and continued selection of
neighboring vendor and authored sources. The fixture's `source_binding/source_audit.py`
separately verifies source identity when run; formatter exclusion grants no production
source authority. Existing CI tests cover all eight extensions, native ignores and
unchanged non-JS/TS files.
Bun can also read other formatters' config files. Keld uses none of them, so every
format command passes `--no-config --no-editorconfig --ignore-path=.gitignore`. Only
the root `.gitignore` and the root `bunfig.toml` patterns above can then hide a source,
and a change to either selects the checks.
Root manifests keep the existing unknown-input fallback.
Do not run an unrestricted formatter
over instruction Markdown, historical evidence, nested research or vendor files.
Use Bun defaults unless an existing project contract requires an explicit setting;
disable import sorting and other optional transforms by leaving their defaults off.
Generated files must reach the same formatting through their existing owner, never
through manual edits. Preserve intentional malformed parser fixtures as fixtures,
with a named path and regression oracle rather than a broad source exclusion.

`just fmt` normalizes Rust (including included files) before `just js-fmt`.
`just js-fmt` generates bindings, runs the native formatter, then regenerates to
restamp the final transport bytes and checks freshness. The generator formats only
owned outputs and the channel-table region, using each actual destination path
for Bun options; it preserves the manual transport body. It computes all outputs
before any write so a late computation failure leaves destinations unchanged.
Filesystem write errors are not a multi-file transaction. Read-only local/hosted
checks run explicit codegen freshness and the direct native formatter check.

### Lint (T3, GH-1167)

The repository owner asked on 2026-12-28 for one PR that covers Rust as well as
TypeScript, with ordered types, one home for shared types, and rules aimed at mistakes
agents repeat. The rules stay in the two existing owners: `[workspace.lints]` plus
`clippy.toml`, and `bunfig.toml`. No plugin, package or new script is added.

- JS/TS rule categories stay off and each rule is named, so a Bun upgrade cannot
  change the policy. Warnings fail.
- `no-restricted-syntax` rejects exported types outside `src/types/`. `transport.ts`,
  `launch-facts.ts` and `process-facts.ts` are exempt because each ships to applications
  as one checked file. Generated files are
  exempt because their generator owns them.
- `member-ordering` applies in `src/types/` except `wire.ts`, which mirrors Rust field
  order. No built-in rule checks the order of declarations within a file.
- `BrowserWindow` keeps its interface beside the class: TypeScript merges the two.
- Lint skips the two byte-pinned draw.io fixtures named above. Hash-pinned W1
  fixture page scripts get their page globals from one file-scoped override.
- `disallowed_methods` bans `std::thread::sleep`. `keld-updater-helper` has its own
  `clippy.toml` and restates the entry.
- JS/TS linting, formatting and type checking use Bun only. The hook calls
  `bun lint --staged` and `bun fmt --staged --check` directly. It is a convenience that
  `--no-verify` skips, so it does not defend against a hostile checkout; CI is the gate.
- The hosted lint step has no installed packages, so type-aware rules cannot see types
  from `@types/bun` or `node:` there. They still see KELD's own functions. Local runs
  with installed packages see both.
- Rejected after measuring on this repository: `arbitrary_source_item_ordering` (2,508
  findings, and postcard uses enum order), `let_underscore_must_use` (about 390),
  `unreachable_pub` (360), `map_err_ignore` (about 244) and `sort-keys` (1,391).

`tools/fmt_included.sh` now also covers `tools/*.rs`, which no Cargo package owns.

Generated applications expose `format` invoking `bun fmt --no-script` over the
JS/TS family glob and `format:check = bun run format --check`, forwarding the
read-only flag to that same command. This scope matches repository JS/TS formatting;
HTML/JSON/Markdown are available through direct native Bun commands. Arbitrary
admitted project-name lengths remain valid without adding a runtime formatter
subprocess to `keld create` or formatter-ignore directives. These commands run in the application
checkout with the contributor's normal tooling authority, not in the sandboxed
application process. Native commands must not recursively call identically named
package scripts. CLI/template tests execute both commands in a temporary app and
inspect exit codes, bytes and a second successful check.

New Rust types/channels, capabilities, manifest grants and wire changes: none.
Runtime seam: none. Tool processes are cold developer/CI subprocesses; existing
supervised application lifetime and host handles remain owned by their current
owners. Platform notes: prove Windows locally; require actual Linux/macOS CI for
their corresponding tests. No inference from one OS to another.

Migration unit: active Bun CI pins, strict runtime expectations, packageManager
metadata, setup docs, JS formatting recipes/CI admission, scaffold scripts and any
formatter-incompatible generated source owner. Historical evidence stays historical.
Compatibility fallback: existing semantic tests and strict type checks stay
required. An unavailable native checker fails the type-check step. There is no
false-green fallback for unavailable native lint.

## 5. Boundaries

Implement in `.github/workflows/ci.yml`, existing `tools/ci_*` owners, `justfile`,
`packages/@keld/*/package.json`, CLI template/create tests and relevant current setup
documentation. Correct a generator only if its output violates the selected formatter
contract, after loading its governing spec and nearest crate rules.

Must not touch Cargo dependency selection, unsafe production paths, permissions,
wire parsing, historical compatibility receipts or unrelated public readiness work.

## 6. Tasks (each ≈ one PR; ordered; no placeholders — vertical slices only)

The original combined request applied to 1.4.4. GH-1673 tracks the 1.5.0 upgrade.

- [ ] T1: update active stable pins and current docs; prove existing pin rejection
  controls accept only 1.5.0 and execute existing semantic gates with that binary.
- [ ] T2, approved: integrate native formatting into the repository
  and generated apps, with failure-first check/mutation tests and CI admission.
- [ ] T3, separate from the pin upgrade: PR #1675 proposes native lint under GH-1167.
  Verify the stable command before enabling it; do not install canary for lint.
  Includes the Rust rules, `src/types/` and the staged-source hook (criteria 8-11).

## 7. Test plan

AC1: existing CI-hygiene tests plus stale-pin/canary/latest/prefix negative controls.
AC2: frozen package installs, strict package typechecks/tests, `just ci`, format,
warning-denied workspace clippy and full workspace nextest; hosted OS-specific gates.
Compare native Bun with `tsc --noEmit` in the same four TypeScript projects.
Compare checked repository files. Use an invalid-type control in each included
source directory to verify both checkers refuse it. Record platform results separately.
AC3–5: real native formatter subprocesses, exact file hashes before/after check,
idempotent output and real generated app tests; regenerate using current generators.
AC6: existing CI router/hygiene suites with command-removal negative control.
AC7: the 1.4.4 failure below is historical. Verify actual native lint execution in
PR #1675, not in the pin upgrade. Tests use isolated temporary directories,
awaited subprocess exit, no sleep synchronization or external network.

AC8, AC9, AC11: `tools/hooks_test.sh`, package type checks and tests. AC10: warning-denied
clippy per target; CI runs it on each OS.

## 8. Review gates triggered

T3: `unsafe` for proof comments moved in production files, with no changed operation;
TypeScript type declarations move without a changed public export.
Dependency (Bun runtime bump); independent architecture/dependency review of exact
diff. Unsafe, public Rust/TS API, permission model and wire protocol: none.
CI/shared input owners also require independent review under existing policy.
Independently review the exact type-check and agent-instruction changes before merge.
The 2026-10-23 formatting approval does not approve this type-check amendment.

## 9. Perf impact

None claimed. Formatting adds a developer/CI check; no runtime performance change
is claimed from the language or upstream benchmark numbers.

## 10. Open questions

None for the approved formatter implementation. GH-1167 tracks native lint in KELD.
PR #1675 must verify release provenance, actual native execution and CI/app
acceptance before changing the current stable tooling contract.

Upstream evidence (retrieved 2026-10-23):
[release](https://github.com/oven-sh/bun/releases/tag/bun-v1.4.4),
[formatter release notes](https://bun.sh/blog/bun-v1.4.4),
[lint availability](https://bun.sh/docs/lint).
Local checksum-verified Windows binary: `1.4.4+38afee6c8`; `bun fmt --help` exits0,
`bun lint --help` exits1 with `error: Script not found "lint"`.
The immutable [1.4.4 lint command source](https://github.com/oven-sh/bun/blob/bun-v1.4.4/src/runtime/cli/lint_command.rs)
sets `IS_ENABLED` to `bun_core::Environment::IS_CANARY`; the command is disabled in
stable builds, rather than hidden behind a supported runtime flag.
