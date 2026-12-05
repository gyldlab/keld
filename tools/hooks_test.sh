#!/usr/bin/env bash
set -euo pipefail

source_root="$(git rev-parse --show-toplevel)"
# The hooks under test (and the legacy negative control) execute `just`, so the
# real executable is required; a missing one is a failure, never a skip (#650).
if ! command -v just >/dev/null 2>&1; then
  echo "HOOKS-TEST: the \`just\` executable is not installed. Install just and rerun \`just hooks-test\`; this test is local-only until CI pins a just (dependency-gate decision, not taken)." >&2
  exit 1
fi
if ! command -v bun >/dev/null 2>&1; then
  echo "HOOKS-TEST: Bun is required to exercise the installed pre-commit formatter; no test may be skipped." >&2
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
cp "$source_root/.githooks/post-checkout" "$fixture/.githooks/post-checkout"
cp "$source_root/.githooks/post-merge" "$fixture/.githooks/post-merge"
cp "$source_root/.githooks/pre-commit" "$fixture/.githooks/pre-commit"
git -C "$fixture" add justfile .githooks/post-checkout .githooks/post-merge .githooks/pre-commit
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

# The formatter has no reason to require Bun when the staged index contains
# no ordinary JS/TS file. Run real commits with a deliberately Bun-free PATH,
# even on machines that normally have the pinned runtime installed.
no_bun_bin="$fixture/no-bun-path"
mkdir -p "$no_bun_bin"
for executable in bash git mktemp rm; do
  ln -s "$(command -v "$executable")" "$no_bun_bin/$executable"
done
if PATH="$no_bun_bin" "$no_bun_bin/bash" -c 'command -v bun >/dev/null 2>&1'; then
  echo "error: the negative-control PATH unexpectedly exposes Bun" >&2
  exit 1
fi
printf 'Only documentation.\n' >"$fixture/docs-without-bun.md"
git -C "$fixture" add docs-without-bun.md
if ! PATH="$no_bun_bin" "$no_bun_bin/git" -C "$fixture" commit -qm 'hook: allow docs without Bun' \
  >"$fixture/allow-no-bun.out" 2>&1; then
  echo "error: installed pre-commit blocked a docs-only staged commit without Bun" >&2
  cat "$fixture/allow-no-bun.out" >&2
  exit 1
fi
printf 'const verified = { ok: true };\n' >"$fixture/needs-bun.ts"
git -C "$fixture" add needs-bun.ts
if PATH="$no_bun_bin" "$no_bun_bin/git" -C "$fixture" commit -qm 'hook: require Bun for JS' \
  >"$fixture/deny-no-bun.out" 2>&1; then
  echo "error: installed pre-commit admitted a JS source without Bun" >&2
  exit 1
fi
grep -Fq 'Bun is required for staged JavaScript/TypeScript files' "$fixture/deny-no-bun.out"
git -C "$fixture" reset -q HEAD -- needs-bun.ts

# Run actual Git commits through the installed hook, not a hand-run script.
# A no-op pre-commit mutation must fail the staged-unformatted case.
printf 'const ready = { ok: true };\n' >"$fixture/checked.ts"
git -C "$fixture" add checked.ts
git -C "$fixture" commit -qm 'hook: permit formatted staged content'
if [[ "$(git -C "$fixture" show HEAD:checked.ts)" != 'const ready = { ok: true };' ]]; then
  echo "error: a formatted staged file did not reach the commit intact" >&2
  exit 1
fi

printf 'const broken={ok:true};\n' >"$fixture/checked.ts"
git -C "$fixture" add checked.ts
if git -C "$fixture" commit -qm 'hook: must reject unformatted stage' \
  >"$fixture/deny-unformatted.out" 2>&1; then
  echo "error: installed pre-commit admitted an unformatted staged blob" >&2
  exit 1
fi
grep -Fq 'needs Bun formatting' "$fixture/deny-unformatted.out"

# A formatted working copy must not hide an unformatted staged blob.
printf 'const broken = { ok: true };\n' >"$fixture/checked.ts"
if git -C "$fixture" commit -qm 'hook: must not trust formatted worktree' \
  >"$fixture/deny-staged.out" 2>&1; then
  echo "error: installed pre-commit checked the working tree, not the staged blob" >&2
  exit 1
fi
grep -Fq 'needs Bun formatting' "$fixture/deny-staged.out"

# A dirty working copy cannot block a well-formatted staged blob. Only the
# index content is committed; different worktree bytes stay untouched.
git -C "$fixture" add checked.ts
printf 'const dirty={ok:true};\n' >"$fixture/checked.ts"
git -C "$fixture" commit -qm 'hook: accept formatted stage despite dirty worktree'
if [[ "$(git -C "$fixture" show HEAD:checked.ts)" != 'const broken = { ok: true };' ]] ||
  [[ "$(cat "$fixture/checked.ts")" != 'const dirty={ok:true};' ]]; then
  echo "error: pre-commit changed or selected the wrong source of staged bytes" >&2
  exit 1
fi
# Legitimate tracked symlinks with a source-language suffix have link target
# text in the index, not JavaScript/TypeScript. Their bytes must stay unchanged
# and a staged source formatter must skip the symlink itself. A glob-looking
# pathname also checks that stage-mode lookup uses a literal pathspec.
ln -s 'target-which-is-not-typescript' "$fixture/[generated].ts"
git -C "$fixture" add -- '[generated].ts'
git -C "$fixture" commit -qm 'hook: allow tracked source-suffix symlink'
if [[ "$(git -C "$fixture" ls-tree HEAD -- '[generated].ts' | cut -d' ' -f1)" != '120000' ]] ||
  [[ "$(git -C "$fixture" show 'HEAD:[generated].ts')" != 'target-which-is-not-typescript' ]]; then
  echo "error: staged symbolic source path was changed or not committed" >&2
  exit 1
fi

# A leading stage-like name must select its own blob, not stage zero of
# checked.ts (which is formatted in the index).
printf 'const stageLike={ok:true};\n' >"$fixture/0:checked.ts"
git -C "$fixture" add -- ':(literal)0:checked.ts'
if git -C "$fixture" commit -qm 'hook: refuse unformatted stage-like path' \
  >"$fixture/deny-stage-like.out" 2>&1; then
  echo "error: staged path was interpreted as index-stage syntax" >&2
  exit 1
fi
grep -Fq 'needs Bun formatting' "$fixture/deny-stage-like.out"
printf 'const stageLike = { ok: true };\n' >"$fixture/0:checked.ts"
git -C "$fixture" add -- ':(literal)0:checked.ts'
git -C "$fixture" commit -qm 'hook: accept formatted stage-like path'
[[ "$(git -C "$fixture" show 'HEAD:0:checked.ts')" == 'const stageLike = { ok: true };' ]]

# A symlink-to-regular transition is a T diff; the new ordinary blob
# must receive exactly the same formatting check as an added source file.
rm -- "$fixture/[generated].ts"
printf 'const replaced={ok:true};\n' >"$fixture/[generated].ts"
git -C "$fixture" add -- ':(literal)[generated].ts'
[[ "$(git -C "$fixture" diff --cached --name-status -- ':(literal)[generated].ts' | cut -f1)" == T ]]
if git -C "$fixture" commit -qm 'hook: refuse unformatted type change' \
  >"$fixture/deny-type-change.out" 2>&1; then
  echo "error: installed hook skipped an unformatted regular type change" >&2
  exit 1
fi
grep -Fq 'needs Bun formatting' "$fixture/deny-type-change.out"
printf 'const replaced = { ok: true };\n' >"$fixture/[generated].ts"
git -C "$fixture" add -- ':(literal)[generated].ts'
git -C "$fixture" commit -qm 'hook: accept formatted type change'
[[ "$(git -C "$fixture" show 'HEAD:[generated].ts')" == 'const replaced = { ok: true };' ]]

# An executable formatter config in the untrusted worktree must never run,
# nor can its overrides permit incorrect staged formatting.
printf '%s\n' \
  'import { writeFileSync } from "node:fs";' \
  'writeFileSync(new URL("./formatter-config-executed", import.meta.url), "executed");' \
  'export default { semi: false, singleQuote: true };' \
  >"$fixture/prettier.config.mjs"
printf 'const safe = { ok: true };\n' >"$fixture/config-isolated.ts"
git -C "$fixture" add -- config-isolated.ts
git -C "$fixture" commit -qm 'hook: formatter is isolated from executable config'
[[ ! -e "$fixture/formatter-config-executed" ]]
printf 'const unsafe={ok:true}\n' >"$fixture/config-isolated.ts"
git -C "$fixture" add -- config-isolated.ts
if git -C "$fixture" commit -qm 'hook: refuse unformatted stage despite hostile config' \
  >"$fixture/deny-config-override.out" 2>&1; then
  echo "error: worktree formatter config overrode the staged check" >&2
  exit 1
fi
grep -Fq 'needs Bun formatting' "$fixture/deny-config-override.out"
[[ ! -e "$fixture/formatter-config-executed" ]]

# Producer failures must not masquerade as an empty or complete staged list.
# Exercise the installed hook directly with an isolated Git command shim.
git -C "$fixture" reset -q HEAD -- config-isolated.ts
shim="$fixture/git-enumeration-test"
mkdir -p "$shim"
export KELD_TEST_REAL_GIT="$(command -v git)"
cat >"$shim/git" <<'EOF'
#!/usr/bin/env bash
if [[ "$1" == diff && "$2" == --cached ]]; then
  case "${KELD_TEST_ENUMERATION_MODE:-}" in
    fail-empty) exit 73 ;;
    fail-partial) printf 'checked.ts\0'; exit 73 ;;
  esac
fi
exec "$KELD_TEST_REAL_GIT" "$@"
EOF
chmod +x "$shim/git"
for enumeration in fail-empty fail-partial; do
  if (cd "$fixture" && PATH="$shim:$PATH" KELD_TEST_ENUMERATION_MODE="$enumeration" "$hooks_path/pre-commit") >"$fixture/enumeration.out" 2>&1; then
    echo "error: installed hook accepted a failed staged-file census" >&2
    exit 1
  fi
  grep -Fq 'cannot enumerate staged files' "$fixture/enumeration.out"
done
# A genuine successful empty index census is still allowed.
(cd "$fixture" && "$hooks_path/pre-commit")

echo "hooks checkout and installed staged pre-commit trust-boundary tests ok"
