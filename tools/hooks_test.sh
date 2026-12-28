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
mkdir "$fixture/src"
printf '[package]\nname = "fixture"\nedition = "2024"\n' >"$fixture/Cargo.toml"
printf 'pub fn fixture() {}\n' >"$fixture/src/lib.rs"
git -C "$fixture" add justfile bunfig.toml rustfmt.toml rust-toolchain.toml Cargo.toml src .githooks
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

grep -Fq 'just research-sync' "$fixture/checkout.out"
grep -Fq 'just competitors-sync' "$fixture/checkout.out"
echo "hooks checkout trust-boundary test ok"

# A commit checks the index, not the unstaged copy, and changes neither.
printf '%s\n' 'export function example() { for (let n = 0; n < 2; n--) {} }' >"$fixture/source.ts"
git -C "$fixture" add source.ts
printf '%s\n' 'export const example = 1;' >"$fixture/source.ts"
if git -C "$fixture" commit -qm 'bad staged source' >"$fixture/lint.out" 2>&1; then
  echo 'error: pre-commit accepted a lint error in the index' >&2
  exit 1
fi
grep -F for-direction "$fixture/lint.out" >/dev/null
git -C "$fixture" add source.ts
printf '%s\n' 'export const example=2' >"$fixture/source.ts"
git -C "$fixture" commit -qm 'valid staged source'
test "$(git -C "$fixture" show HEAD:source.ts)" = 'export const example = 1;'
test "$(cat "$fixture/source.ts")" = 'export const example=2'
git -C "$fixture" add source.ts
if git -C "$fixture" commit -qm 'unformatted staged source' >"$fixture/format.out" 2>&1; then
  echo 'error: pre-commit accepted unformatted staged source' >&2
  exit 1
fi
grep -F source.ts "$fixture/format.out" >/dev/null
test "$(git -C "$fixture" show :source.ts)" = 'export const example=2'
git -C "$fixture" restore --staged --worktree source.ts
echo 'hooks staged-only check test ok'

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
mkdir -p "$fixture/packages/@keld/api"
printf '%s\n' '{"compilerOptions":{"strict":true},"include":["src"]}' >"$fixture/packages/@keld/api/tsconfig.json"
git -C "$fixture" add packages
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
echo 'hooks lint policy test ok'

expect_rule 'src/lib.rs' src/lib.rs 'pub fn fixture(){}' 'pub fn fixture() {}
// formatted'
expect_rule TS2322 packages/@keld/api/src/typed.ts 'export const count: number = "wrong";' \
  'export const count: number = 1;'
echo 'hooks Rust format and type check test ok'
