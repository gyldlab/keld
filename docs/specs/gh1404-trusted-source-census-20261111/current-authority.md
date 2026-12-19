# Current CI-authority source inventory

Part of: [index](index.md)
Owns: Exact trusted-main protected-input predicate comparison

## 7. Test plan & evidence: changed protected authority inputs

Reviewed main base: `acd4f3e5ec31245a0225459bdd293b951d0438b3`.
Published staging head: `fd48cb38e7a4cc4de77ca591f901180084a8947c`.

This result uses the unchanged `protectedPath` predicate from the
[default-branch provenance workflow](https://github.com/gyldlab/keld/blob/acd4f3e5ec31245a0225459bdd293b951d0438b3/.github/workflows/ci-provenance.yml).
Its input is the complete ordered `git diff --name-only` of 481 changed
paths from this exact main base to the exact staging head.

### Eight changed protected authority paths

| # | Changed path |
|---:|---|
| 1 | `packages/@keld/api/package.json` |
| 2 | `packages/@keld/electron-updater/fixtures/package.json` |
| 3 | `packages/@keld/electron-updater/package.json` |
| 4 | `packages/@keld/electron-updater/tsconfig.json` |
| 5 | `packages/@keld/electron/package.json` |
| 6 | `packages/@keld/kipc/package.json` |
| 7 | `packages/@keld/kipc/scripts/echo-codegen.ts` |
| 8 | `tools/test_ci_local.py` |

### Interpretation and independent requirements

The historical November census listed **16** different protected paths.
Nine of those historical paths are absent from the current changed-path
set, while the current diff adds the Electron updater TypeScript config.
The complete current protected-path count is **8**, not 16.
This narrows the protected-input review scope but does **not** reduce or
waive any review requirement for the eight changed paths.

The default-branch predicate currently refuses protected changes until a
separately reviewed trusted-base policy update exists. The reviewer must
inspect the actual immutable file contents, owner coverage, and required
authority decisions. This record cannot approve its own protected changes.

CODEOWNERS, Gitleaks, VeriSentry, public API, test coverage and full product
review remain separate from this predicate. Passing source tests or CodeQL
does not substitute for those independent decisions.

Exact source selection was checked against the unchanged main predicate
using the same 481-path Git diff, with an independent classifier producing
the identical ordered eight-path list. The historical 451-row inventory
and current 481-path inventory are unchanged.
