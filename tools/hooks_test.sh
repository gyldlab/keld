#!/usr/bin/env bash
set -euo pipefail

source_root="$(git rev-parse --show-toplevel)"
# The hooks under test (and the legacy negative control) execute `just`, so the
# real executable is required; a missing one is a failure, never a skip (#650).
if ! command -v just >/dev/null 2>&1; then
  echo "HOOKS-TEST: the \`just\` executable is not installed. Install just and rerun \`just hooks-test\`; this test is local-only until CI pins a just (dependency-gate decision, not taken)." >&2
  exit 1
fi
fixture="$(mktemp -d "${TMPDIR:-/tmp}/keld-hooks-test.XXXXXX")"
trap 'rm -rf "$fixture"' EXIT

git -C "$fixture" init -q -b main
# No detached `git maintenance` child may outlive a command and race cleanup (#670).
git -C "$fixture" config maintenance.auto false

empty_hooks="$fixture/empty-hooks"
mkdir -p "$empty_hooks"
git -C "$fixture" config core.hooksPath "$empty_hooks"
git -C "$fixture" config user.email hooks-test@keld.invalid
git -C "$fixture" config user.name "Keld hooks test"
mkdir -p "$fixture/.githooks"
cp "$source_root/justfile" "$fixture/justfile"
for hook in post-checkout post-merge pre-commit; do
  cp "$source_root/.githooks/$hook" "$fixture/.githooks/$hook"
done
cp "$source_root/bunfig.toml" "$fixture/bunfig.toml"
git -C "$fixture" add justfile bunfig.toml .githooks
git -C "$fixture" commit -qm base

git -C "$fixture" switch -qc attack
printf '%s\n' \
  'research-sync:' \
  '    touch attack-marker' \
  '' \
  'competitors-sync:' \
  '    true' \
  >"$fixture/justfile"
git -C "$fixture" add justfile
git -C "$fixture" commit -qm 'attack: replace sync recipes'
git -C "$fixture" switch -q main

# Negative control: the legacy hook behavior executes the incoming attack recipe.
common_dir="$(git -C "$fixture" rev-parse --path-format=absolute --git-common-dir)"
legacy_hooks="$common_dir/legacy-hooks"
mkdir -p "$legacy_hooks"
printf '%s\n' \
  '#!/usr/bin/env bash' \
  'set -euo pipefail' \
  'root="$(git rev-parse --show-toplevel)"' \
  'cd "$root"' \
  'just research-sync' \
  >"$legacy_hooks/post-checkout"
chmod +x "$legacy_hooks/post-checkout"
git -C "$fixture" config core.hooksPath "$legacy_hooks"
git -C "$fixture" switch attack >"$fixture/legacy-checkout.out" 2>&1
if [[ ! -e "$fixture/attack-marker" ]]; then
  echo "error: legacy hook negative control did not execute the attack recipe" >&2
  exit 1
fi
git -C "$fixture" config core.hooksPath /dev/null
rm "$fixture/attack-marker"
git -C "$fixture" switch -q main

(
  cd "$fixture"
  "$source_root/tools/hooks_install.sh"
)
git -C "$fixture" switch attack >"$fixture/checkout.out" 2>&1

if [[ -e "$fixture/attack-marker" ]]; then
  echo "error: checkout executed the incoming branch's justfile" >&2
  exit 1
fi

hooks_path="$(git -C "$fixture" config --path --get core.hooksPath)"
if [[ "$hooks_path" != "$common_dir/keld-hooks" ]]; then
  echo "error: hooksPath '$hooks_path' is not the trusted Git-common-dir path '$common_dir/keld-hooks'" >&2
  exit 1
fi

if grep -Eq '^[[:space:]]*just[[:space:]]' \
  "$hooks_path/post-checkout" "$hooks_path/post-merge"; then
  echo "error: installed hooks still execute working-tree just recipes" >&2
  exit 1
fi

cmp "$source_root/bunfig.toml" "$hooks_path/bunfig.toml"
grep -Fq 'just research-sync' "$fixture/checkout.out"
grep -Fq 'just competitors-sync' "$fixture/checkout.out"
echo "hooks checkout trust-boundary test ok"

# A commit must check the index, not the unstaged copy.
printf '%s\n' 'export function example() { for (let n = 0; n < 2; n--) {} }' >"$fixture/source.ts"
git -C "$fixture" add source.ts
git -C "$fixture" show :source.ts >"$fixture/staged-source"
printf '%s\n' 'export const example = 1;' >"$fixture/source.ts"
cp "$fixture/source.ts" "$fixture/working-source"
if git -C "$fixture" commit -qm 'bad staged source' >"$fixture/lint.out" 2>&1; then
  echo 'error: pre-commit accepted a lint error in the index' >&2
  exit 1
fi
grep -Fq for-direction "$fixture/lint.out"
printf '%s\n' 'This is not a trusted Bun config.' >"$fixture/bunfig.toml"
git -C "$fixture" show :source.ts | cmp - "$fixture/staged-source"
cmp "$fixture/source.ts" "$fixture/working-source"

git -C "$fixture" add source.ts
printf '%s\n' 'export const example=2' >"$fixture/source.ts"
cp "$fixture/source.ts" "$fixture/working-source"
git -C "$fixture" commit -qm 'valid staged source'
git -C "$fixture" show HEAD:source.ts | grep -Fxq 'export const example = 1;'
cmp "$fixture/source.ts" "$fixture/working-source"
echo 'hooks staged-only check test ok'

# Valid syntax can still fail formatting; the hook must never fix the index.
printf '%s\n' 'export const formatProbe=1' >"$fixture/format-probe.ts"
git -C "$fixture" add format-probe.ts
git -C "$fixture" show :format-probe.ts >"$fixture/staged-format"
if git -C "$fixture" commit -qm 'unformatted staged source' >"$fixture/format.out" 2>&1; then
  echo 'error: pre-commit accepted unformatted staged source' >&2
  exit 1
fi
grep -Fq format-probe.ts "$fixture/format.out"
git -C "$fixture" show :format-probe.ts | cmp - "$fixture/staged-format"
cmp "$fixture/format-probe.ts" "$fixture/staged-format"
echo 'hooks read-only format test ok'

git -C "$fixture" rm -q --cached format-probe.ts
printf '%s\n' 'export const space = 1;' >"$fixture/name with space.ts"
git -C "$fixture" add "name with space.ts"
git -C "$fixture" commit -qm 'staged source with a space'
grep -Fxq 'This is not a trusted Bun config.' "$fixture/bunfig.toml"
echo 'hooks quoted path and reviewed config test ok'

# An unstaged manifest must not change how Bun parses a staged .js file.
module_dir='module fixture'
mkdir -p "$fixture/$module_dir/inner"
printf '%s\n' '{"type":"module"}' >"$fixture/$module_dir/package.json"
printf '%s\n' 'return;' >"$fixture/$module_dir/entry.js"
git -C "$fixture" add "$module_dir"
printf '%s\n' '{}' >"$fixture/$module_dir/package.json"
if git -C "$fixture" commit -qm 'invalid staged ES module' >"$fixture/module.out" 2>&1; then
  echo 'error: pre-commit parsed a staged ES module as CommonJS' >&2
  exit 1
fi
grep -Fq 'entry.js:1:1' "$fixture/module.out"
# An empty nested manifest ends the outer module scope. Keep this return valid.
mv "$fixture/$module_dir/entry.js" "$fixture/$module_dir/inner/entry.js"
printf '%s\n' '{}' >"$fixture/$module_dir/inner/package.json"
git -C "$fixture" rm -q --cached -- "$module_dir/entry.js"
git -C "$fixture" add "$module_dir/inner"
git -C "$fixture" commit -qm 'valid staged nested CommonJS'
echo 'hooks staged module scope test ok'

# Adding a first-party package must not silently omit its staged type errors.
# A failing script marker ensures that the hook calls native Bun, not package scripts.
for package in kipc api electron fourth; do
  dir="$fixture/packages/@keld/$package"
  mkdir -p "$dir/node_modules"
  printf '%s\n' '{"scripts":{"typecheck":"exit 9"}}' >"$dir/package.json"
  printf '%s\n' '{}' >"$dir/bun.lock"
  printf '%s\n' '{"compilerOptions":{"strict":true},"include":["*.ts"]}' >"$dir/tsconfig.json"
  printf '%s\n' 'export const count: number = 1;' >"$dir/index.ts"
done
dir="$fixture/packages/@keld/fourth"
type_import='import type { Count } from "keld-hook-fixture-types";'
printf '%s\n' "$type_import" '' 'export const count: Count = "wrong";' >"$dir/index.ts"
git -C "$fixture" add packages/@keld
# Keep this dependency untracked. The check must obtain it from node_modules.
types="$dir/node_modules/keld-hook-fixture-types"
mkdir -p "$types"
printf '%s\n' '{"name":"keld-hook-fixture-types","types":"index.d.ts"}' >"$types/package.json"
printf '%s\n' 'export type Count = number;' >"$types/index.d.ts"
printf '%s\n' "$type_import" '' 'export const count: Count = 1;' >"$dir/index.ts"
if git -C "$fixture" commit -qm 'new package with staged type error' >"$fixture/type.out" 2>&1; then
  echo 'error: pre-commit missed a staged type error in a new first-party package' >&2
  exit 1
fi
grep -Fq 'TS2322' "$fixture/type.out"
git -C "$fixture" add packages/@keld/fourth/index.ts
git -C "$fixture" commit -qm 'valid staged package'
echo 'hooks staged package discovery test ok'

# Do not reuse local dependencies when the staged lockfile differs.
lock=packages/@keld/kipc/bun.lock
printf '\n' >>"$fixture/$lock"
git -C "$fixture" add "$lock"
staged_lock="$(git -C "$fixture" rev-parse ":$lock")"
git -C "$fixture" restore --source=HEAD --worktree -- "$lock"
if git -C "$fixture" commit -qm 'staged lockfile differs' >"$fixture/lock.out" 2>&1; then
  echo 'error: pre-commit accepted dependencies from a different lockfile snapshot' >&2
  exit 1
fi
grep -Fq 'install kipc dependencies with the staged manifest and frozen lockfile.' "$fixture/lock.out"
test "$(git -C "$fixture" rev-parse ":$lock")" = "$staged_lock"
git -C "$fixture" show "HEAD:$lock" | cmp - "$fixture/$lock"
git -C "$fixture" restore --worktree -- "$lock"
git -C "$fixture" commit -qm 'matching staged lockfile'
echo 'hooks staged lockfile match test ok'

# Native typecheck can pass without parsing the package's own manifest.
manifest=packages/@keld/kipc/package.json
cp "$fixture/$manifest" "$fixture/core-manifest"
printf '%s\n' '{"scripts":' >"$fixture/$manifest"
git -C "$fixture" add "$manifest"
git -C "$fixture" show ":$manifest" >"$fixture/staged-manifest"
if git -C "$fixture" commit -qm 'malformed staged core package manifest' >"$fixture/manifest.out" 2>&1; then
  echo 'error: pre-commit accepted malformed staged JSON in a core package manifest' >&2
  exit 1
fi
grep -Fq 'invalid staged JSON in packages/@keld/kipc/package.json.' "$fixture/manifest.out"
git -C "$fixture" show ":$manifest" | cmp - "$fixture/staged-manifest"
cmp "$fixture/$manifest" "$fixture/staged-manifest"
cp "$fixture/core-manifest" "$fixture/$manifest"
git -C "$fixture" add "$manifest"
echo 'hooks staged core manifest test ok'
