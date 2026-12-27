# 05 — Development guide

How to work in this repo on day one: what to install, what to run, what will get your PR
sent back, and what to do when something breaks. For context, read
[`01-project-summary.md`](./01-project-summary.md) and
[`02-architecture-guide.md`](./02-architecture-guide.md) first; for what the code
actually exposes, see [`03-api-and-cli-surface.md`](./03-api-and-cli-surface.md) and
[`04-wire-formats-and-contracts.md`](./04-wire-formats-and-contracts.md).

This guide summarizes the rules; it does not replace them. The binding documents are
[`AGENTS.md`](../../AGENTS.md) at the repo root and the per-crate `AGENTS.md` files. When
this guide and those disagree, they win.

---

## 1. Prerequisites

The [quick-start](README.md#prerequisites) owns current build and runtime setup.
For the complete verification gate, also install:

| Tool | Purpose |
|---|---|
| CPython (exact version in [`.python-version`](../../.python-version)) | Standard-library development and CI verification; put this interpreter on PATH as `python` on Windows and `python3` elsewhere |
| `just` | Runs the checked-in gate recipes; 1.55.0 or later (`cargo install just --locked`) |
| Git with `--no-lazy-fetch` support (Git 2.45 or later) | Required by the workspace recovery regression suite in `work-test`, `agent-context-test`, and full `just ci`; verify with `git --no-lazy-fetch --version` |
| `cargo-nextest` | Workspace test runner (`cargo install cargo-nextest --locked`) |
| `cargo-deny` | Supply-chain checks (`cargo install cargo-deny --locked`) |
| Docker-compatible engine | Runs the digest-pinned Mermaid renderer when changed Mermaid inputs select it in `just ci`, or for `just ci-full` |

Install the exact CPython version in `.python-version` before running the full
verification gate; hosted Python jobs use the same exact version, checked by CI policy. Check `python --version`
on Windows or `python3 --version` elsewhere.

Use the pinned Rust toolchain and **Bun 1.5.0 for the full workspace gate**, matching
CI and the exact Linux strict-fixture assertion. Record the selected version/revision;
a demo observed with Bun 1.4.2 is separate evidence. The
[quick-start prerequisites](README.md#prerequisites) also explain Linux trusted-checkout
permissions. No private repository, optional checkout hook, or contributor-memory
service is needed to build or contribute.

## 2. First run

Follow [Run the current demo](README.md#run-the-current-demo), which builds the CLI
and its required sibling host, scaffolds an app, and exercises doctor, the window, and
Bun app-link output. `cargo build -p keld-cli` alone does not provide the host in a
fresh checkout. `just hello` exercises only the diagnostic backend window.

The [platform surfaces ledger](../engineering/product-status.md#platform-surfaces)
owns implemented scope. The [Windows build/window/Ctrl-C/relaunch record](https://github.com/gyldlab/keld/issues/174#issuecomment-5589117723)
covers the earlier interrupt path. Stock native Close/cleanup/relaunch is now qualified
by the [landed-source Windows recheck](https://github.com/gyldlab/keld/issues/174#issuecomment-5644295973):
two runs exited zero, all 16 captured original process identities were gone, both nonce
stages were absent at 20 seconds, and no forced cleanup was used. This is a captured
census on the recorded Windows 11 x64 device, not an exhaustive all-time child census
or strict/release-profile qualification. For Ubuntu, see the
[qualified Linux native-Close evidence](./README.md#qualified-linux-native-close-evidence);
the [Ubuntu refresh](https://github.com/gyldlab/keld/issues/175#issuecomment-5588845871)
covers separate Ctrl-C/relaunch rows, and the
[initial Ubuntu run](https://github.com/gyldlab/keld/issues/167#issuecomment-5575535917)
records a historical stock native-Close failure. Separate bounded shipping-product runs
exercise X11 through the Ubuntu host's live Mutter Xwayland server, but the canonical
product-status ledger still leaves X11/native Xorg qualification open. Fedora 43 has
bounded userland/build plus Fedora-owned X11-control evidence and Arch has
build-portability evidence only; a bare-metal non-Debian desktop and release packaging
remain unverified.
This source-built demo is not an installer or a migrated Electron application.

---

## 3. The verification gate

### 3.1 The exact local gate

[`justfile`](../../justfile) owns the sole gate inventory for `just ci`; consult its
recipes rather than copying a second list here. Run `just ci` before every push and
report its real output in the PR. If a path only exists on another OS, say so plainly
rather than claiming coverage you do not have.

### 3.2 Report fresh results, not an onboarding snapshot

Run `just ci` against the exact checkout being handed off and quote its real exit status
and summary. Mermaid rendering is selected from diagram/renderer inputs; use
`just ci-full` when deliberately validating the entire Mermaid corpus. Test totals,
durations, commit ids and dirty-tree shape change too often to embed here. A
platform-gated module compiling on this machine is not proof that its window, sandbox,
installer or updater behavior ran on the target OS.

**`cargo deny check` licenses pass on this branch** with a *per-crate* MPL exception
for `option-ext@0.2.0` (KEL-54). Do not add MPL-2.0 to the global `allow` list.

*1 — `licenses`: `option-ext` 0.2.0 is MPL-2.0, reached through wry → dirs → dirs-sys.*
Packed binaries must preserve notices and offer that crate's corresponding source
([`docs/engineering/third-party-licenses.md`](../engineering/third-party-licenses.md)).
The exception is pinned in [`deny.toml`](../../deny.toml):

```
exceptions = [
  { crate = "option-ext@0.2.0", allow = ["MPL-2.0"] },
]
```

*2 — `advisories`: a yanked crate in the lockfile may still fail independently,*
reached through `postcard` → `heapless` → `spin`. That gate tracks live RustSec data
and is unrelated to the MPL pin. Resolving a yanked crate is a dependency review gate,
not a drive-by lockfile bump.

`bans` and `sources` pass. `deny.toml`'s `[graph] targets` includes Darwin triples, so
CI's Ubuntu `deny` job evaluates the same macOS dependency set.

### 3.3 Discovering and running `just` commands

[`just`](https://github.com/casey/just) is KELD's canonical command runner, executing
recipes defined in the root [`justfile`](../../justfile). It requires minimum version
**1.55.0** (`cargo install just --locked`).

#### 3.3.1 Minimal first-run discovery workflow

Newcomers can inspect and discover available recipes safely without executing unintended
actions:

```bash
just --version       # verify minimum version (1.55.0+)
just --list          # discover all public recipes with descriptions
just --show ci       # inspect the CI entrypoint without executing it
just fmt-check       # fast, non-mutating formatting check
```

The `ci` recipe delegates to `tools/ci_local.py`. `just --show ci` displays
that entrypoint, not the full gate dependency list. To inspect the actual
gates and their dependencies, read `ci-inventory`, `ci-policy`, and the
referenced recipes in the root [`justfile`](../../justfile).

When optional tools are missing, specific fallbacks apply to individual components
(e.g., `cargo test --workspace` can run a partial workspace test suite when
`cargo-nextest` is unavailable; headless Linux needs `xvfb-run -a cargo test --workspace`
for GTK/WebKit host tests),
but raw Cargo commands cannot replace the complete pinned `just ci` gate (which runs
independent policy gates, TypeScript compilation, formatting, clippy, docs, and dependency
verification). Similarly, Mermaid diagram rendering in `just ci-full` and
`just mermaid-render-check` strictly requires a Docker-compatible engine; raw Cargo commands
cannot render SVG diagrams. State unavailable tools and skipped gates honestly rather
than claiming a full gate pass.

#### 3.3.2 Task-oriented command guide

Recipes are grouped by developer task and lifecycle stage:

- **Diagnostic backend vs. product demo:**
  - `just hello`: opens the diagnostic backend window (Phase 1 slice) to verify native
    host webview initialization.
  - *Note:* `just hello` is **not** the application demo. To experience the real app session,
    follow [Run the current demo](README.md#run-the-current-demo) using
    `keld create → doctor → dev`.
- **Fast edit loop (rapid local feedback):**
  - `just fmt-check`: verifies Rust and JS/TS formatting and generated freshness without touching files (fast check).
  - `just fmt`: normalizes Rust, then generates, formats JS/TS and restamps transport (**modifies source files**).
  - `just clippy`: runs workspace lints with warnings treated as errors (`-D warnings`).
  - Scoped tests: `cargo nextest run -p <crate> -- <filter>` runs focused tests without
    the full suite overhead.
- **Pre-PR verification gates:**
  - `just ci`: standard local pre-PR gate. Runs independent policy gates in parallel,
    followed by TypeScript compilation, formatting checks, clippy, workspace tests,
    documentation builds, and supply-chain checks. On Windows, execute within Git Bash
    for shell-based recipe compatibility.
  - `just ci-full`: full assurance mode. Runs `just ci` with full-corpus Mermaid validation
    and digest-pinned container rendering (requires a Docker-compatible engine).
- **Docs, architecture, and generated sources:**
  - `just llms` (**tracked file-mutating** generator) · `just llms-check` · `just llms-test`:
    maintains the agent-readable `llms.txt` and `llms-full.txt` corpus.
  - `just product-status` (**tracked file-mutating** generator) · `just product-status-check` ·
    `just product-status-test`: renders the Markdown view from the canonical TSV ledger.
  - `just doc-placeholders-check` · `just doc-placeholders-test`: enforces that no template
    placeholders reach checked-in prose.
  - `just spec-structure` · `just spec-structure-test`: enforces the spec standard in
    [`.agents/specs.md`](../../.agents/specs.md): size caps, layout, stable IDs, links and
    the landed-file ratchet.
  - `just mermaid-check` · `just mermaid-test` · `just mermaid-render-check`: validates
    Mermaid diagrams and renders SVG assets via container.
- **Managed worktrees & session helpers:**
  - `just work-start <tracker-id> <slug> [--session <id>]`: allocates an isolated task
    worktree under `.keld-work/worktrees/<task-name>` (e.g.,
    `just work-start kel-245 workspace --session manual-session-1`).
  - `just work-status [--sizes]`: inspects active worktrees, task allocations, and session
    evidence without modifying state (`--sizes` reports disk usage).
  - `just work-recover <task-name> --session <id> --expected-head <commit> --record-sha256 <digest> [--apply]`:
    previews or explicitly restores an absent original active checkout after owner reconciliation;
    preserves the original record and existing branch.
  - `just work-run <task-name> --session <id> -- <command>`: executes a command inside the
    designated task worktree (e.g.,
    `just work-run kel-245-workspace --session manual-session-1 -- just ci`).
  - `just work-finish <task-name> --session <id> --receipt <receipt-path>`: checks and
    concludes an active task record with a closeout receipt.
  - `just work-clean <task-name> --session <id> [--apply --receipt <receipt-path>]`:
    dry-run inspection of scratch by default. With `--apply` and a matching receipt, deletes
    **only admitted, released-session scratch** under `.keld-work/tmp/` (primary session scratch)
    and, when present, the legacy path `.keld-work/sessions/<session>/scratch`. It **preserves**
    the Git worktree, branch, caches, and evidence; it does *not* retire or remove the Git worktree.
- **Optional maintainer-only / network workflows:**
  - `just research-sync` · `just hooks-install`: maintainer research synchronization and
    checkout hook installation. These recipes are **strictly optional** and not required
    for public external contributions.

#### 3.3.3 Command properties & safety reference

| Recipe | Primary fallback | Filesystem impact | Cost | Notes |
|---|---|---|---|---|
| `just hello` | `cargo run -p keld-host --bin keld-host -- --hello` | Writes `target/` artifacts | Moderate | Diagnostic window only; not the app-session demo |
| `just fmt-check` | `just js-fmt-check`, then `cargo fmt --all --check`, `tools/fmt_included.sh test` and `--check` | None (read-only) | Fast | Fails on unformatted code |
| `just fmt` | `cargo fmt --all`, `tools/fmt_included.sh`, then `just js-fmt` | **Modifies source files** | Fast | Normalizes Rust before generation, native JS/TS formatting and final restamping |
| `just clippy` | `cargo clippy --workspace --all-targets -- -D warnings` | Writes `target/` artifacts | Moderate | Warnings treated as errors |
| `just test` | `cargo nextest run --workspace --profile ci` (Linux: `xvfb-run -a`; partial fallback: `cargo test --workspace`, on headless Linux `xvfb-run -a cargo test --workspace`) | Writes `target/` artifacts | Heavy | Nextest enforces zero retries; Linux host suite requires virtual display (`xvfb-run -a`); raw `cargo test` is partial fallback |
| `just doc` | `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` | Writes `target/doc/` | Moderate | Builds rustdoc without dependencies |
| `just deny` | `cargo deny check` and helper bans check | None | Fast | Workspace check plus `crates/keld-updater-helper/deny.toml check bans`; requires `cargo-deny` |
| `just ci` | None (runs full declared gate inventory) | Writes `target/` artifacts | Heavy | Sole gate inventory defined in `justfile`; use Git Bash on Windows |
| `just ci-full` | `just ci` + container Mermaid render | Writes `target/` + assets | Heavy | Requires Docker-compatible engine |
| `just llms` | `rustc ... tools/llms_docs.rs` | **Modifies tracked files** | Fast | Regenerates `llms.txt` and `llms-full.txt` from sources |
| `just product-status` | `rustc ... tools/product_status.rs` | **Modifies tracked files** | Fast | Regenerates Markdown view from canonical TSV ledger |
| `just work-clean` | `tools/workspace.py clean "$@"` | **Deletes scratch only with `--apply`** | Fast | Dry run by default; `--apply` removes session scratch, preserving worktree/branch |
| `just work-recover` | `python3 -B tools/workspace.py recover "$@"` (Unix); `python -B tools/workspace.py recover "$@"` (Windows) | **Restores the original missing checkout only with `--apply`** | Checkout-dependent | Explicit original owner/session, record hash and existing branch tip; no retirement or ref changes |

`just ci` is the local mirror of routed CI, minus the three-OS matrix and the manual Mermaid
visual-inspection/report step. Its independent policy gates run in parallel. TypeScript
then runs, followed by the Rust gates one at a time, so load-sensitive tests do not share
the parallel policy load. Use `just ci-full` for an explicit whole-corpus Mermaid check. If it is green and you only touched
cross-platform code, CI usually agrees.

#### 3.3.4 Raw command reference

If you develop without `just`, use an executable raw alternative only where one is
listed. **No maintained raw equivalent** means the full recipe is not available as a
supported standalone command; use `just` rather than treating a partial command as
a passing gate. Multi-step recipes (such as `just deny`) and Linux display
wrappers require every listed step. The `just ci` row below is a canonical
policy statement, **not** an executable raw substitute:

| `just` target | Raw alternative or availability |
|---|---|
| `just hello` | `cargo run -p keld-host --bin keld-host -- --hello` |
| `just fmt` | `cargo fmt --all`, `tools/fmt_included.sh`, then `just js-fmt` |
| `just fmt-check` | `just js-fmt-check`, then `cargo fmt --all --check`, `tools/fmt_included.sh test` and `tools/fmt_included.sh --check` |
| `just clippy` | `cargo clippy --workspace --all-targets -- -D warnings` |
| `just test` | `cargo nextest run --workspace --profile ci` (Linux requires virtual display: `xvfb-run -a cargo nextest run --workspace --profile ci`) |
| `just doc` | `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` |
| `just deny` | `cargo deny check && cargo deny --manifest-path crates/keld-updater-helper/Cargo.toml --all-features --config crates/keld-updater-helper/deny.toml check bans` |
| `just mermaid-test` / `just mermaid-check` / `just mermaid-render-check` | **No maintained raw equivalent** — use the `just` recipes; rendering also requires a Docker-compatible engine. |
| `just llms-test` / `just llms-check` | **No maintained raw equivalent** — use the `just` recipes for generated-corpus tests and freshness. |
| `just ci` | Full local gate; the `justfile` `ci` recipe and the gate groups it names are the sole source of its inventory and order. |
| `just ci-full` | **No maintained raw equivalent** — use `just ci-full` for the full-corpus Mermaid check and pinned rendering. |

---

## 4. Running tests

```bash
cargo nextest run --workspace --profile ci     # the gate; no retries, a flake fails here
cargo nextest run -p keld-ipc                  # one crate
cargo nextest run -p keld-ipc -- frame         # one crate, substring filter
cargo test --workspace                         # partial fallback; on headless Linux use xvfb-run -a cargo test --workspace
```

The `ci` profile declares no retries, so a test that fails once fails the gate. That is
a property of the profile, not of the command: `--retries N` and `NEXTEST_RETRIES=N`
still override it, and neither belongs in a verification run (KEL-112).

`cargo nextest run -p keld-ipc -- frame` applies a substring filter. Quote its fresh
summary when using it; the selected test/binary/skipped totals are not a documentation
contract.

Where the tests live:

| Test | File |
|---|---|
| kipc echo over a real app-link transport (UDS / Windows named pipe) | [`crates/keld-ipc/tests/echo_link.rs`](../../crates/keld-ipc/tests/echo_link.rs) |
| Bun main process performing an IPC echo end to end | [`crates/keld-cli/tests/bun_echo.rs`](../../crates/keld-cli/tests/bun_echo.rs) |
| Frame header encode/decode, bad magic, unknown kind | `crates/keld-ipc/src/frame.rs` (colocated `mod tests`) |
| Echo payload round-trip | `crates/keld-ipc/src/echo.rs` |
| Project-name validation, template file writing | `crates/keld-cli/src/create.rs` |
| `WebviewSpec` default, `NavTarget` variants, `WvError` messages carry code + fix | `crates/keld-wv/src/{engine,error}.rs` |
| GPU-stack preparation exact-self re-execs with safe-mode; no live env mutation or export instruction | `crates/keld-wv/src/webkitgtk/mod.rs` `prepare_gpu_safe_mode_process` |

Two things to expect:

- **Test counts differ per platform.** `crates/keld-wv/src/hello/mod.rs` gates its test
  on `#[cfg(all(test, not(target_os = "macos")))]`, and the `wkwebview` module only
  compiles on macOS. Never compare raw totals across target OSes as if they were the
  same executed surface.
- **`bun_echo` needs Bun on `PATH`.** It calls `.expect("spawn bun")`, so a missing Bun
  is a test *failure*, not a skip.

Nextest does not execute doctests. If you add a runnable ```` ```rust ```` example to a
doc comment, run `cargo test --workspace --doc` explicitly and report its fresh result;
do not infer doctest coverage from nextest.

Anti-flake rules from `AGENTS.md` that the existing tests already follow, and yours must
too: no sleep-based synchronization (the echo tests wait on an `mpsc` ready signal), port
`0` for ephemeral ports, `tempfile::tempdir()` for filesystem work, tests colocated with
the code they cover, and a comment explaining *why* a non-obvious assertion exists.

---

## 5. What CI runs on your PR

[`.github/workflows/ci.yml`](../../.github/workflows/ci.yml) is the current source for
job count and trigger details. Its stable responsibilities are:

| Job | Runner(s) | What it does |
|---|---|---|
| `rustfmt` | ubuntu | `cargo fmt --all --check`, then `tools/fmt_included.sh test` and `--check` for `include!`d and macro-body `#[path]` files `cargo fmt` never visits |
| `clippy + test` | ubuntu **and** macos **and** windows, `fail-fast: false` | `cargo clippy --workspace --all-targets -- -D warnings`, then `cargo nextest run --workspace --profile ci`; plus `cargo doc --workspace --no-deps` with `RUSTDOCFLAGS: -D warnings` on ubuntu only |
| MSRV within `clippy + test` | ubuntu and macos | reads `rust_version` from `cargo metadata` and checks all targets of each selected package on that toolchain. macOS needs no apt step; Ubuntu reuses the existing dependency setup |
| `cargo-deny` | ubuntu | licenses / advisories / bans / sources per `deny.toml`, from the checksum-pinned cargo-deny 0.20.2 release binary (no Docker image) |
| `gitleaks` | ubuntu | checksum-pinned OSS CLI 8.30.1 (`gitleaks detect`), not the org-licensed GitHub Action |
| `CODEOWNERS + docs contracts` / `Mermaid` | ubuntu | hygiene validates workflow and renderer contracts; generated llms/audit checks use the docs route; the separate Mermaid job tests/renders all diagrams only when the Mermaid router selects it |

`fail-fast: false` on the matrix is deliberate: one platform failing must not hide the
other two, because `keld-wv` and `keld-native` diverge per platform by design. Actions
are SHA-pinned (`dtolnay/rust-toolchain`, `Swatinem/rust-cache`, `taiki-e/install-action`);
the gitleaks and cargo-deny CLIs are release downloads pinned by SHA-256. The toolchain
action requires `with: toolchain: 1.99.1`; it does not auto-read `rust-toolchain.toml`
(that file is for local rustup). CI does not use an unpinned `cargo` on a random runner
image.

---

## 6. Conventions that will get a PR rejected

Read [`AGENTS.md`](../../AGENTS.md) in full, then use [`.agents/index.md`](../../.agents/index.md)
to load only the task-matched playbooks. The greatest hits,
with the rationale, so you do not learn them from a review comment:

- **No `unwrap`, `expect`, `panic!` in library code.** Return typed errors with the
  repository's hand-written `Display` + stable-code contract. `expect` is allowed in
  tests and at the top level of `keld-cli`, and every sanctioned use states the invariant
  it relies on. `clippy.toml` makes the restriction lints test-aware; a site-local
  `#[allow]` needs a comment saying why.
- **`clippy::pedantic` and `missing_docs` are on workspace-wide** ([`Cargo.toml`](../../Cargo.toml)
  `[workspace.lints]`), and CI denies warnings. Do not re-enable pedantic per crate; do
  not add a bare `#[allow]` without an inline justification.
- **Every public item is documented.** `cargo doc` runs with `-D warnings`, so a missing
  doc comment is a build failure, not a nag.
- **Production `unsafe` lives only in sanctioned path owners**: `keld-wv` platform
  backends, `keld-runtime` Windows modules, and reviewed
  `keld-ipc::windows_named_pipe` today; future `keld-ipc` shm is reserved.
  `unsafe_code = "deny"` workspace-wide, opted out with a module-scope
  `#[allow(unsafe_code)]`, `#![deny(unsafe_op_in_unsafe_fn)]`, and a `// SAFETY:` proof
  citing the platform contract. A new production path requires an issue-scoped
  root/nested owner update and independent `unsafe` gate evidence on the exact final
  diff; tests follow the nearest owner.
- **No async runtime in hot paths.** kipc, the event loop, and the guard are
  callback/state-machine code with no steady-state allocation. Async is permitted only in
  cold tooling (CLI, packager, updater fetches).
- **std-first, minimal dependencies.** `keld-ipc` has two (`postcard`, `serde`);
  `keld-wv` has two, macOS-only. Every addition is a review gate: name it, say what it
  does, say what you evaluated instead, and expect to justify it.
- **No `todo!()`, `unimplemented!()`, or placeholder code on `main`.** Ship vertical
  slices. A documented gap (see the deviation list at the top of
  `crates/keld-wv/src/engine.rs`) is how this repo says "not yet" — not a stub function.
- **Errors state the fix.** `KELD-<AREA>-<NNN>` code, what failed, and the imperative
  next step. `keld-guard`'s `DenyReason` is the floor. In `keld-wv` this is enforced by a
  test that asserts the code *and* the fix hint appear in the message.
- **New behavior needs tests.** Bug fixes need the regression test written first.
  Electron-compat work needs the conformance entry first.
- **Names are fixed.** Crates `keld-*`, libs `keld_*`, npm `@keld/*`, protocol `KI*`. The
  only permitted config filenames are `keld.config.ts`, `keld.permissions.jsonc`,
  `keld.build.ts`, `keld.compat.ts`. A fifth one requires a spec change.
- **Some files are single-writer** (per [`docs/agents/workflow.md`](../agents/workflow.md)):
  workspace `Cargo.toml`, `rust-toolchain.toml`, kipc wire-protocol files, the manifest
  schema, CI workflows, and root `AGENTS.md`. Coordinate before editing them.

Before you touch a crate, read that crate's own `AGENTS.md` — they are 6–8 lines each and
they carry invariants the root file does not:

- [`crates/keld-ipc/AGENTS.md`](../../crates/keld-ipc/AGENTS.md) — wire is a versioned
  protocol; test constants as facts; no async, no steady-state alloc; fuzz the decode
  paths.
- [`crates/keld-wv/AGENTS.md`](../../crates/keld-wv/AGENTS.md) — all engine/window
  mutations on the UI thread; platform quirks must cite OS version + source, or they get
  reverted; Linux must probe the GPU stack rather than telling users to export env vars.
- [`crates/keld-guard/AGENTS.md`](../../crates/keld-guard/AGENTS.md) — default-deny is
  absolute; deny text is API; bypass fixtures are permanent.
- [`crates/keld-compat/AGENTS.md`](../../crates/keld-compat/AGENTS.md) — Electron's
  documented behavior is the oracle; conformance entry before implementation.

---

## 7. The five review gates

Some changes cannot be merged on green CI alone; they need a human to sign off. From
`AGENTS.md` § Security, performance, and review gates:

1. **`unsafe`** — new or changed
2. **Public API** — new or changed
3. **Permission model**
4. **Dependency addition**
5. **Wire protocol** — kipc frames, manifest schema, update feed

Every PR carries a `## Review gates` section listing which of these it triggers. If none
apply, you write **"none"** — the section is never omitted, because "no gates listed"
and "author did not think about gates" must not look identical to a reviewer. CODEOWNERS
is intended to enforce human approval on `keld-guard`, the `keld-ipc` protocol files, and
the workspace manifests (`docs/agents/workflow.md`). `.github/CODEOWNERS` is tracked
(KEL-39) and requests review on those paths.

---

## 8. Commits and pull requests

**Conventional Commits**, with the scope naming this repo actually uses:

```
feat(ipc): add credit-window backpressure to the app-link reader
fix(wv/macos): release the webview before closing its host window
docs(research): fold the IPC survey into 10-ipc-state-of-the-art
```

**PR body sections**, in this order:

```markdown
## Summary
## Spec refs
## Review gates
## Tests
## Platforms
## Perf impact
```

- **Spec refs** — architecture/spec paths and sections, or `No boundary change`.
  Code/spec mismatch is a bug in one of them; fix both in the same PR or state why not.
- **Review gates** — the five above, or `none`.
- **Tests** — paste real command output.
- **Platforms** — which OSes you actually exercised. "macOS only, Windows path untested"
  is an acceptable answer; silence is not.
- **Perf impact** — which budgets in [`docs/architecture/01-overview.md`](../architecture/01-overview.md)
  §5 could move, or `none`. A regression over 5% needs a written waiver.

**Rebase onto `origin/main` before opening the PR** — linear history; `--force-with-lease`
the feature branch only, never `main` (`.agents/review.md` § Branch and commit contract). Small PRs, one
concern each. No secrets, no `.env*` edits; destructive git operations need human
approval.

---

## 9. The maintainer and assigned-agent workflow loop

External contributors follow [CONTRIBUTING.md](../../CONTRIBUTING.md) through public
GitHub issues and forks. Maintainers handle private planning links and coordination.
For maintainers and assigned agents, [`docs/agents/workflow.md`](../agents/workflow.md)
is the process of record. Condensed:

1. **Read before writing** — the issue, the governing spec section in
   `docs/architecture/`, the target crate's `AGENTS.md`, and
   only the relevant-area entries in [`docs/agents/learnings.md`](../agents/learnings.md).
   Then grep the codebase; a surprising amount already exists.
2. **Spec gate** — bigger than a bug fix and no approved spec? Write one from
   [`docs/agents/spec-template.md`](../agents/spec-template.md) into
   `docs/specs/<id>-<slug>.md` under [`.agents/specs.md`](../../.agents/specs.md) and stop for human approval. Implementation starts only
   at `Status: approved`. Existing specs in `docs/specs/` are examples of the required
   shape, not implicit approval for a new implementation. Bug fixes skip the spec but
   not the regression test.
3. **Isolate** — one concern per branch; work in a git worktree sibling
   (`../keld-<issue>`) on `agent/kel-<n>-<slug>` (or `agent/gh-<n>-<slug>` for a GitHub tracker issue) from `origin/main`
   (`.agents/review.md` § Branch and commit contract). Never two people building in one
   tree at once.
4. **Write the test first**, then implement. Vertical slices, no placeholders.
5. **Run the gate** (§3) and paste the real output.
6. **Self-review the whole diff** before pushing: boundary violations, missed review
   gates, spec drift, dead code, drive-by refactors.
7. **Open the PR** per §8, and append any learnings (§10) in the same PR.

If a task seems to require breaking a rule in any `AGENTS.md`, stop and escalate — the
rule change is the PR, not the violation. A failing test you did not write is signal:
investigate or report it, never delete, skip, or loosen it.

---

## 10. The self-improvement rule (mandatory)

If you hit a non-obvious gotcha that cost you more than ten minutes, you append **one
line** to [`docs/agents/learnings.md`](../agents/learnings.md) **in the same PR**:

```
- YYYY-MM-DD [area] fact. (evidence: path, issue, or command)
```

`[area]` is a crate short name (`ipc`, `wv`, `guard`, `native`, `runtime`, `update`,
`pack`, `compat`, `core`, `cli`), or `ts`, `build`, `ci`, `process`. Grep the file first
so you do not duplicate an entry, and keep it to facts — opinions do not belong there.
A real entry from the log, which would have saved someone an afternoon:

```
- 2026-08-08 [wv] wry compiles open_devtools/close_devtools only under cfg(any(debug_assertions, feature="devtools")) — keld-wv pins the `devtools` feature or release builds fail. (evidence: competitors/wry/src/lib.rs `pub fn open_devtools`, crates/keld-wv/Cargo.toml)
```

The file is read at the start of every task, so it is kept short; maintainers compact it
into `AGENTS.md` or the specs once entries prove stable. If you find a rule in there that
is now wrong, fixing it *is* the task.

---

## 11. Where the real conventions live

Do not learn the rules from this page alone. Canonical sources, in the order you should
reach for them:

| Question | Document |
|---|---|
| What are the engineering rules? | [`AGENTS.md`](../../AGENTS.md) (root) |
| What are this crate's invariants? | `crates/<crate>/AGENTS.md` (ipc, wv, guard, compat) |
| How does the process work? | [`docs/agents/workflow.md`](../agents/workflow.md) |
| How do I write a spec? | [`docs/agents/spec-template.md`](../agents/spec-template.md) |
| What has already bitten someone? | [`docs/agents/learnings.md`](../agents/learnings.md) |
| What is the system supposed to be? | [`docs/architecture/01..07-*.md`](../architecture/) |
| Why did we choose this? | [`docs/engineering/decisions.md`](../engineering/decisions.md) (engineering narrative, not RFC 2119). [`AGENTS.md`](../../AGENTS.md) still binds. Canonical categorized `docs/research/library/` is exploratory evidence, not required reading. |
| What is Current versus Target? | Generated [`product-status.md`](../engineering/product-status.md); the tracker issue (Linear, or GitHub under #517) owns live scheduling |
| Which of these actually binds me? | [`06-documentation-map.md`](./06-documentation-map.md) |

There is no `.claude/project-calibration.json` and no `project-conventions` skill in this
repo — if something points you at one, it is describing a different project.

> **Tracked versus local-only.** Keld tracks its architecture, onboarding, agent, and
> engineering docs plus generated `llms.txt` and `llms-full.txt`. `docs/research/` is
> tracked by its separate nested `0monish/keld-research` checkout and ignored by the
> Keld monorepo. The generated corpus deliberately excludes research and every
> unlisted source. Local-only material cannot be repository-status evidence.
> `.github/` is tracked (KEL-39).

---

## 12. Troubleshooting

**The macOS window does not open.**
Check, in order: (1) the command is running in the intended macOS desktop session;
(2) you have a real window server (not a bare SSH session) — window-creation failure
surfaces as `KELD-WV-002` with that hint; (3) the window opened behind your terminal —
the binary is not a `.app` bundle, so check Mission Control / cmd-tab before concluding
it failed. `just hello` and `keld hello` both block until the window closes; that is
expected, not a hang. tao's event loop requires the process main thread, so do not try to
drive it from a spawned thread.

**`bun: command not found` / `doctor` reports `[FAIL] bun`.**
Install Bun from https://bun.sh and make sure it is on `PATH` — that is the exact fix
text `doctor` prints. Without it, `keld dev` aborts at the check phase with
`KELD-CLI-032`, and `cargo nextest run --workspace` fails in `bun_echo`.

**`error: no such command: nextest`.**
`cargo install cargo-nextest --locked`. In a pinch, `cargo test --workspace` covers the
same tests (plus doctests, which nextest does not run), but the `--profile ci` retry
behavior and the CI-identical output are only available through nextest.

**`error: no such command: deny`.**
`cargo install cargo-deny --locked`. It is only needed for `just ci` and `just deny`; the
core Rust subset in §3.1 does not use it. See §3.2 for the license failure that is
already present.

**`command not found: just`.**
`cargo install just`, or use the raw command table in §3.3 — nothing in the repo depends
on `just` being installed.

**``unknown setting `minimum-version` `` or `justfile requires just 1.55.0 or later`.**
Upgrade with `cargo install just --locked`. The `justfile` declares `set minimum-version`,
which just added in 1.55.0; the `ci` gate groups use `[parallel]` (just 1.42.0+).

**`keld dev` says `KELD-CLI-032: environment checks failed`.**
Read the check list it prints; it fails before spawning anything. The usual cause is
running outside a scaffolded project, or in a directory that has `keld.config.ts` but not
`src/main.ts`.

**`KELD-CLI-010: KELD_APP_LINK is unset`.**
You ran `bun run src/main.ts` (or `bun start`) directly. The template main process
requires the link that `keld dev` injects; start it through the CLI.

**A stale `kb-*/app.sock` in the temporary directory.**
Successful authentication consumes and removes the locator before `EchoServer::join()`
returns. `shutdown()` and `Drop` close an outstanding listener and remove its owner-only
session directory. An abrupt process death can leave that unique directory behind; a new
server binds a different directory and never reuses or unlinks the stale path. Confirm the
owning process is gone before removing stale files manually
([`crates/keld-core/src/echo_link.rs`](../../crates/keld-core/src/echo_link.rs)).

**Clippy fails on code you did not touch.**
Much of this tree is uncommitted work in progress (§3.2). Confirm against a clean
checkout of `main` before assuming your change caused it — and if it did not, say so in
the PR rather than fixing it silently in an unrelated diff.


## Optional maintainer checkout setup

### Local agent workspace

Keld keeps new task worktrees and command scratch below the primary checkout's
gitignored `.keld-work/`. Git remains the worktree authority and the tracker issue (Linear, or
GitHub under #517) the issue/claim authority. Commands resolve the same primary directory when invoked inside a linked
checkout; this is cooperative file management, not an OS sandbox.

From a reviewed checkout, after claiming the issue:

```text
just work-start kel-245 workspace --session manual-session-1
just work-status
just work-run kel-245-workspace --session manual-session-1 -- just ci
just work-status --sizes
just work-finish kel-245-workspace --session manual-session-1 --receipt /absolute/closeout.json
just work-clean kel-245-workspace --session manual-session-1
just work-clean kel-245-workspace --session manual-session-1 --apply --receipt /absolute/cleanup-closeout.json
just work-check
just work-test
```

Use the native client's session ID when available. Manual callers may omit `--session`
on start to generate one; retain the returned ID for subsequent runs. Start defaults to
local `origin/main`, resolves a commit before writes, and accepts an explicit `--base`.
Fetch explicitly when the local remote-tracking ref needs updating. Existing task paths,
branches and another session's ownership are never overwritten. Repeating the same
start returns that session's valid task. These records do not replace the tracker claim.

The returned task path is `.keld-work/worktrees/kel-245-workspace`. Run evidence lives in
`.keld-work/sessions/manual-session-1/evidence/run-ID/`. Scratch uses a private
`.keld-work/tmp/<short-token>/` directory; the session retains its run and filesystem
identity in `scratch-owners/`. This keeps long session names out of Unix socket paths.
On Windows, task/session metadata is admitted before allocation only when its generated
absolute directory/file paths fit the conservative 247/259 UTF-16-unit support cell,
including atomic replacement names. A refusal identifies the path: use a shorter real
primary checkout, preserving the session identity and evidence. This applies even on
hosts configured for longer paths; arbitrary child paths have their own limits.
Workspace mutation on Windows separately admits only patched final CPython runtimes
(3.9.20+, 3.10.15+, 3.11.10+, 3.12.4+ or 3.13+ within Python 3) so `mkdtemp` creates
private scratch even below a shared parent. This existing safety floor is not the
development-toolchain pin. Unsupported runtimes refuse before writes; use the
pinned final CPython and retain existing session data.
Very long primary checkout paths can still exceed native socket limits; use a shorter
real primary path for those suites. Each run streams output and retains at most 4 MiB per stdout/stderr
tail by default; `--log-limit-mib` accepts 1–64 per stream before the `--` separator.
`result.json` records exit status and omitted bytes, never an environment or raw argv
dump. Truncated output is not complete evidence. Internal capture/spawn failures return
nonzero; an inherited pipe that stays open after child exit is recorded as incomplete.

Only the child process receives the scoped `TMPDIR`, `TEMP` and `TMP`. Per-checkout
Cargo `target/` and package `node_modules/` keep their established locations. Reference
checkouts remain at primary `docs/research/` and `competitors/`: linked-checkout sync/push
is refused; update from the primary only after reconciling active reference consumers.
With active tasks, set `KELD_WORK_SESSION` to their owning session ID in the invoking
shell. Admission requires all active tasks to belong to that account/session and no
task command to be running; another active session blocks the update. Public helper
recipes hold a shared reference guard through completion, excluding new task commands.
This coordinates these tools; it is not an OS lock on external reference editors.
No command automatically clones references on task creation.

This slice provides start/status/run/check/test, explicit missing-checkout recovery,
release and scratch-only cleanup. Full worktree retirement, import commands and new-session native hook paths
are still implementation work in KEL-245;
existing closeout hooks and legacy evidence locations remain valid. Status lists
unmanaged legacy worktrees; it neither adopts nor deletes them. New allocation checks
the Git registration and pinned checkout before publishing the active record, then
reads the persisted record through the ordinary validator before reporting success.
A failed/interrupted allocation may leave a tree, record or operation lock for explicit
inspection, never automatic takeover or deletion. Keep evidence and source while
completing the remaining cleanup integration.

For an absent original active checkout, reconcile the tracker claim, owning session,
existing branch tip, retained evidence, free space and any live consumers before invoking
`work-recover`. Supply the exact recorded task name, original session ID, reviewed
40-character branch commit and SHA-256 of the unchanged original task JSON. Recovery
requires Git with `--no-lazy-fetch` support (documented in Git 2.45 and later); an
older Git refuses before an operation lock or checkout is created. Without
`--apply`, the command reports the eligible original path and logical tracked bytes;
that estimate does not guarantee available capacity. With `--apply`, the same admission
is rechecked under the normal operation lock and Git restores the existing branch at its
original path, with no force, pruning, new branch or metadata rewrite. An existing clean
matching checkout returns a no-op. A dirty, occupied, differently registered, locked,
released or otherwise unreconciled task refuses. Recovery refuses allocation when
conditional Git configuration prevents a complete prospective checkout observation.
Recovery refuses Git replacement refs
and nondefault replacement-ref namespaces; Git operations use original objects without
lazy fetching. An incomplete Git operation is retained
for inspection rather than automatically deleted or retried. This is not session transfer
or retirement, and the cooperative session ID alone is not proof of authorization. Run
ordinary `work-check` after the owner has reconciled every missing registration. A
registration refusal names the affected task; use that task's original record for
owner reconciliation. An individual successful recovery does not establish global
workspace integrity.

`work-finish` requires an owned task, a clean checkout with no content missing from
local `origin/main`, and a complete closeout receipt for the same checkout/session. It
only releases the local task record. `work-clean` previews the exact released session's
recorded scratch directories and legacy session scratch by default; `--apply` requires a prepared current-turn receipt,
revalidates it then removes scratch only and validates the receipt after the mutation. It
retains evidence, the Git worktree and branch, all caches, all legacy folders and any
unsupported/link/reparse/mount/nested-Git target. Scratch must not overlap another
Git-registered worktree, even when its checkout marker is missing. Unresolvable
registrations refuse cleanup. Registration checks are repeated before deletion;
they coordinate cooperative operations, not arbitrary concurrent Git writers.
Task start and cleanup take an exclusive session operation lock before their
task lock. Potential case-alias spellings share this lock without merging
their ownership. Cleanup refuses ambiguous or physically aliased session roots;
physically distinct case-sensitive roots remain separate. A lost lock is retained
for explicit owner reconciliation, not timed out or removed automatically.
Pre-mutation admission failures perform no deletion. Cleanup reserves record capacity
for the complete planned removal inventory and terminal result before mutation.
A post-mutation receipt failure is recorded as failed cleanup with exact
removed paths and requires handoff; it is never reported as success. Full worktree
retirement, evidence archival and legacy import remain explicit
later KEL-245 work, not hidden behavior in this command.

External contributors do not need this setup. Maintainers with access to the separate
research repository can run `just research-sync` after reviewing the checked-out
revision, and `just competitors-sync` for the pinned local competitor trees.
`just research-push` applies only to the nested research repository; never stage that
repository from the Keld root.

After reviewing their bytes, run `just hooks-install` to copy the hooks into the
clone's Git common directory. Git does not enable them on clone. Rerun installation
only when intending to trust updated hook bytes. Checkout and merge hooks only print
sync instructions. They do not run code from the checked-out branch.

The installed hook uses the reviewed copies of its configuration, not your worktree
copies. It checks the staged version of a file and never stages or
changes it. Staged Rust must match rustfmt. Staged JS/TS must pass lint and format.
Changes to a TypeScript package or its shared inputs also run native type checks for
the three core packages and for other first-party packages with a `typecheck` script.
Use the pinned Bun and install package dependencies with the staged manifest and
frozen lockfile before committing package changes. The hook does not install
dependencies or replace CI, and it does not run clippy.
Run `just js-lint-check` for a full local lint pass. Both local CI modes run it
as a separate gate; `just js-fmt-check` remains format and codegen only.

### Lint policy

`Cargo.toml` (`[workspace.lints]`) and `clippy.toml` own the Rust rules. `bunfig.toml`
owns the JS/TS rules, and `tools/lint_config_guard.sh` refuses any other JS/TS lint
configuration. A finding fails CI. Fix the cause; a suppression needs a reason
in the code, and Rust refuses one without it.

| You write | Do this |
|---|---|
| `#[allow(...)]` | Add `reason = "..."` inside the attribute. |
| `unsafe { ... }` | Put its `// SAFETY:` proof directly above that statement. |
| `std::thread::sleep` | Wait on the channel, condvar or handle with a deadline. A bounded poll needs an `#[allow]` that says what it polls. |
| `value.clone()` on an `Arc` or `Rc` | Write `Arc::clone(&value)`. |
| An exported `interface` or `type` | Declare it in the package's `src/types/`, with members in alphabetical order. |
| A type that mirrors a Rust wire type | Put it in `src/types/wire.ts` and keep the Rust field order. |
| A promise you do not wait for | `await` it, or write `void` when that is intended. |
| `any`, `@ts-ignore`, an empty `catch` | Use `unknown` and narrow it; fix the type; handle or report the error. |

`bun lint --no-script --fix` sorts imported names. Rust sorts `use` items in `cargo fmt`.
Do not sort Rust enum variants or struct fields to tidy them: for kipc payloads the
declaration order is the wire format.

### Agent session hooks

The [session workflow](../agents/workflow.md#session-continuity-and-closeout) owns
completion policy. `tools/session_closeout.py` is the shared evidence validator;
`tools/session_closeout_hook.py` translates native lifecycle events. AGENTS.md and
Agent Skills are portable instruction/skill formats, not a common lifecycle-hook
contract. Cursor's optional Claude-hook compatibility does not establish equivalent
Codex/Claude/Cursor identity, loading or stopping behavior.

Generate registration with the Python interpreter from the prerequisites, from this
reviewed checkout:

```text
python -B tools/session_closeout_hook.py --print-config --harness claude
python -B tools/session_closeout_hook.py --print-config --harness cursor
```

Use `python3` instead of `python` on macOS/Linux. The generator selects the running
OS; `--platform windows` or `--platform posix` selects another target explicitly.
It prints JSON without changing settings. Save UTF-8 output and merge its `hooks`
entries into the project configuration below, preserving existing settings/hooks.
Review commands before enabling them. Do not install these project handlers globally.

| Client | Project registration | Native identity | Completion behavior |
|---|---|---|---|
| Codex | tracked `.codex/hooks.json` | session_id / turn_id | block once; repeated failure terminates with explicit handoff |
| Claude Code >=2.1.196 | `.claude/settings.local.json` | session_id / prompt_id | block once; repeated failure terminates with explicit handoff |
| Cursor | `.cursor/hooks.json` | conversation_id / generation_id | bounded repair follow-up; no terminal admission guarantee |

Claude/Cursor registration is generated locally for the OS. Their documented schemas
have no Codex `commandWindows` override. Keep machine-specific registration out of
commits; regenerate when changing OS or reviewed source. Codex's checked-in registration
contains both native command variants. No additional Python packages are required.
All registrations pin exact validator/adapter source hashes: changed bytes require
review and regeneration, followed by the client's normal trust/loading check.

Claude uses exact argument execution; Cursor uses its native command string. Cursor
receives a session-start pointer and refreshes a small `current.json` before each prompt
under the Git common directory's session namespace. It contains IDs and receipt
instructions, never prompts or transcripts, and does not activate a task by itself.
Codex and Claude prompt hooks additionally emit the verified primary
`.keld-work/sessions/<session-id>/` pointer without creating it. The hash-bound hook
registration includes the workspace resolver, so a changed resolver refuses until the
tracked Codex configuration is regenerated and reviewed. Historical closeout baselines
and receipts remain under the Git common directory in this slice.
The adapter rejects ambiguous/foreign workspace roots. The validator remains read-only.
The adapter requests repair only when the native `loop_count` is zero and configures
`loop_limit: 1`. Interactive CLI 2026.09.08-6caf4ff on Windows/Linux reset the count on
later user generations, so this is not a conversation-wide repair budget. Its automatic
follow-up did not emit another registered prompt/stop event in these tests; completion
after that follow-up is unverified. Aborted/error payloads request no repair; if an
exhausted stop reaches the adapter, its diagnostics require a handoff.

Use the native Cursor registration without also importing these Claude hooks through
Cursor's optional third-party configuration compatibility. Such duplicate loading is
not qualified. Check the actual loaded hook list rather than assuming configuration
priority suppresses duplicate execution.

Verify Codex/Claude with `/hooks`; verify Cursor with Customize Hooks and its Hooks
output channel. A configuration file or passing subprocess test proves neither trust
nor native activation. After upgrades, exercise a factual inactive turn, an activated
missing receipt, a valid receipt and a second fresh prompt. Follow-up tests must be
bounded and must not allow a stale receipt to establish completion.

KEL-216 records the adapter baseline; KEL-217 records native qualification. Interactive
Cursor CLI 2026.09.08-6caf4ff on Windows/Linux exercised inactive, missing, valid and
stale-generation receipts. Windows required leading UTF-8 transport BOM handling.
Headless `--print` runs observed only `sessionStart`, so completion is not qualified
there. Cursor desktop hook loading/third-party duplication and native macOS clients
remain unverified. CLI evidence does not establish desktop support.
Unsupported versions or unexercised clients use the manual `just session-closeout`
workflow and must not be described as automatically enforced.

Primary references (checked 2026-09-10): [Codex hooks](https://learn.chatgpt.com/docs/hooks),
[Claude hooks](https://code.claude.com/docs/en/hooks), [Cursor hooks](https://cursor.com/docs/hooks),
[Cursor third-party compatibility](https://cursor.com/docs/reference/third-party-hooks),
[AGENTS.md](https://agents.md/) and [Agent Skills](https://agentskills.io/specification).
