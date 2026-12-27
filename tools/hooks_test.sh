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
cp "$source_root/bunfig.toml" "$source_root/rustfmt.toml" "$source_root/rust-toolchain.toml" "$fixture/"
mkdir "$fixture/tools"
cp "$source_root/tools/lint_config_guard.sh" "$fixture/tools/"
git -C "$fixture" add justfile bunfig.toml rustfmt.toml rust-toolchain.toml tools .githooks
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
cmp "$source_root/rustfmt.toml" "$hooks_path/rustfmt.toml"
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
# Bun prints another layout when an AI agent runs it. Match only the words both share.
grep -F 'entry.js' "$fixture/module.out" >/dev/null
grep -F 'outside of function' "$fixture/module.out" >/dev/null
# CommonJS says so in its file name. Keep this return valid inside an ES module package.
mv "$fixture/$module_dir/entry.js" "$fixture/$module_dir/inner/entry.cjs"
git -C "$fixture" rm -q --cached -- "$module_dir/entry.js"
git -C "$fixture" add "$module_dir/inner"
git -C "$fixture" commit -qm 'valid staged nested CommonJS'
echo 'hooks staged module scope test ok'

# Each case must be refused by name, and its repaired form must be accepted.
expect_rule() { # <rule> <path> <bad source> <good source>
  mkdir -p "$fixture/${2%/*}"
  printf '%s\n' "$3" >"$fixture/$2"
  git -C "$fixture" add "$2"
  if git -C "$fixture" commit -qm "bad $1" >"$fixture/rule.out" 2>&1; then
    echo "error: pre-commit accepted a staged $1 violation" >&2
    exit 1
  fi
  grep -F "$1" "$fixture/rule.out" >/dev/null || { cat "$fixture/rule.out" >&2; exit 1; }
  printf '%s\n' "$4" >"$fixture/$2"
  git -C "$fixture" add "$2"
  git -C "$fixture" commit -qm "good $1"
}
# The callee is staged too: a type-aware rule must resolve it from the index.
mkdir -p "$fixture/lint"
printf '%s\n' 'export async function save(): Promise<void> {}' >"$fixture/lint/save.ts"
git -C "$fixture" add lint/save.ts
save='import { save } from "./save.ts";'
expect_rule no-floating-promises lint/call.ts "$save"$'\n\nsave();' "$save"$'\n\nawait save();'
expect_rule no-explicit-any lint/any.ts 'export let value: any;' 'export let value: unknown;'
expect_rule ban-ts-comment lint/ignore.ts $'// @ts-ignore\nexport const one = 1;' 'export const one = 1;'
expect_rule no-empty lint/empty.ts $'try {\n  JSON.parse("");\n} catch {}' \
  $'try {\n  JSON.parse("");\n} catch (error) {\n  console.error(error);\n}'
expect_rule sort-imports lint/sorted.ts \
  $'import { join, dirname } from "node:path";\n\nconsole.log(join, dirname);' \
  $'import { dirname, join } from "node:path";\n\nconsole.log(join, dirname);'
printf '%s\n' 'import { back } from "./cycle.ts";' '' 'export const cycle = () => back;' \
  >"$fixture/lint/cycle-back.ts"
git -C "$fixture" add lint/cycle-back.ts
expect_rule no-cycle lint/cycle.ts \
  $'import { cycle } from "./cycle-back.ts";\n\nexport const back = () => cycle;' \
  'export const back = 1;'
echo 'hooks lint policy test ok'

# Rust is checked from the index as well, and never rewritten.
printf '%s\n' 'fn main(){}' >"$fixture/main.rs"
git -C "$fixture" add main.rs
printf '%s\n' 'fn main() {}' >"$fixture/main.rs"
if git -C "$fixture" commit -qm 'unformatted staged Rust' >"$fixture/rust.out" 2>&1; then
  echo 'error: pre-commit accepted unformatted staged Rust' >&2
  exit 1
fi
grep -F 'not formatted: main.rs' "$fixture/rust.out" >/dev/null
test "$(git -C "$fixture" show :main.rs)" = 'fn main(){}'
git -C "$fixture" add main.rs
git -C "$fixture" commit -qm 'formatted staged Rust'
echo 'hooks staged Rust format test ok'

# Untracked configuration in the checkout must neither run nor weaken a rule.
mkdir -p "$fixture/plant/bin"
marker="$fixture/plant/ran"
for name in eslint.config.js .eslintrc.cjs oxlint.config.ts lint/oxlint.config.ts; do
  printf 'require("node:fs").writeFileSync(%s, "");\nmodule.exports = {};\n' "\"$marker\"" >"$fixture/$name"
done
printf '#!/bin/sh\ntouch "%s"\ncat\n' "$marker" >"$fixture/plant/bin/rustfmt"
chmod +x "$fixture/plant/bin/rustfmt"
cp "$fixture/rust-toolchain.toml" "$fixture/plant/toolchain"
printf '[toolchain]\npath = "%s"\n' "$fixture/plant" >"$fixture/rust-toolchain.toml"
printf '%s\n' 'export let planted: any;' >"$fixture/lint/planted.ts"
printf '%s\n' 'fn planted(){}' >"$fixture/planted.rs"
for bad in lint/planted.ts planted.rs; do
  git -C "$fixture" add "$bad"
  if git -C "$fixture" commit -qm 'violation beside planted configuration' >"$fixture/plant.out" 2>&1; then
    echo "error: configuration in the checkout switched a check off for $bad" >&2
    exit 1
  fi
  if [[ -e "$marker" ]]; then
    echo "error: pre-commit ran configuration from the checkout for $bad" >&2
    exit 1
  fi
  git -C "$fixture" rm -q --cached "$bad"
done
cp "$fixture/plant/toolchain" "$fixture/rust-toolchain.toml"
# A tracked one would also run in CI, so it is refused by name.
git -C "$fixture" add lint/oxlint.config.ts
if git -C "$fixture" commit -qm 'second lint configuration' >"$fixture/plant.out" 2>&1; then
  echo 'error: pre-commit accepted a second lint configuration' >&2
  exit 1
fi
grep -F 'lint-config: ' "$fixture/plant.out" >/dev/null
grep -F 'lint/oxlint.config.ts' "$fixture/plant.out" >/dev/null
if [[ -e "$marker" ]]; then
  echo 'error: pre-commit ran a staged lint configuration' >&2
  exit 1
fi
git -C "$fixture" rm -q --cached lint/oxlint.config.ts
rm "$fixture"/{eslint.config.js,.eslintrc.cjs,oxlint.config.ts,lint/oxlint.config.ts}
for link in lint/link.ts link.rs; do
  # Put the link in the index directly: Git Bash cannot always create one on disk.
  target="$(printf target | git -C "$fixture" hash-object -w --stdin)"
  git -C "$fixture" update-index --add --cacheinfo "120000,$target,$link"
  if git -C "$fixture" commit -qm 'staged link' >"$fixture/plant.out" 2>&1; then
    echo "error: pre-commit accepted the staged link $link" >&2
    exit 1
  fi
  grep -F "unsupported staged entry: $link" "$fixture/plant.out" >/dev/null
  git -C "$fixture" rm -q --cached "$link"
done
echo 'hooks checkout configuration isolation test ok'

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
# Bun's lint reads manifests before the typecheck does, so either may report it.
grep -E '(invalid staged JSON in|Cannot read config file:).*packages/@keld/kipc/package.json' \
  "$fixture/manifest.out" >/dev/null
git -C "$fixture" show ":$manifest" | cmp - "$fixture/staged-manifest"
cmp "$fixture/$manifest" "$fixture/staged-manifest"
cp "$fixture/core-manifest" "$fixture/$manifest"
git -C "$fixture" add "$manifest"
echo 'hooks staged core manifest test ok'

# A shared type belongs in src/types/, with sorted members; wire.ts keeps the Rust order.
types=packages/@keld/api/src
expect_rule no-restricted-syntax "$types/shape.ts" $'export interface Shape {\n  id: number;\n}' \
  $'interface Shape {\n  id: number;\n}\n\nexport const shape: Shape = { id: 1 };'
unsorted=$'export interface Size {\n  width: number;\n  height: number;\n}'
expect_rule member-ordering "$types/types/size.ts" "$unsorted" \
  $'export interface Size {\n  height: number;\n  width: number;\n}'
printf '%s\n' "$unsorted" >"$fixture/$types/types/wire.ts"
git -C "$fixture" add "$types/types/wire.ts"
git -C "$fixture" commit -qm 'wire type in Rust field order'
echo 'hooks shared type placement test ok'
