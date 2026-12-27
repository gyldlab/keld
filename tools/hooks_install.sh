#!/usr/bin/env bash
# Install the reviewed checkout, merge, and pre-commit hooks (`just hooks-install`).
# The one copy: the justfile recipe and tools/hooks_test.sh both run this
# script, so the hook test needs no `just` executable (#650).
set -euo pipefail
ROOT="$(git rev-parse --show-toplevel)"
COMMON_DIR="$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir)"
HOOKS_DIR="$COMMON_DIR/keld-hooks"
mkdir -p "$HOOKS_DIR"
for hook in post-merge post-checkout pre-commit; do
    cp -- "$ROOT/.githooks/$hook" "$HOOKS_DIR/$hook"
    chmod +x "$HOOKS_DIR/$hook"
done
cp -- "$ROOT/bunfig.toml" "$ROOT/rustfmt.toml" "$ROOT/rust-toolchain.toml" \
    "$ROOT/tools/lint_config_guard.sh" "$HOOKS_DIR/"
git -C "$ROOT" config core.hooksPath "$HOOKS_DIR"
echo "hooks-install: installed reviewed hooks at $HOOKS_DIR (local)."
echo "hooks-install: checkout/merge will not execute working-tree code."
