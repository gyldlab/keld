#!/usr/bin/env bash
# bunfig.toml is KELD's only JS/TS lint configuration. Bun also reads the files below
# wherever it finds them, runs the script forms as code, and lets them switch rules
# off. Refuse them in the Git index. `just js-lint-check`, hosted CI and the installed
# pre-commit hook all run this one copy.
set -euo pipefail
found="$(git ls-files --cached | grep -iE '(^|/)(eslint\.config\.|\.eslintrc|\.oxlintrc|oxlint\.config\.)[^/]*$' || true)"
# Exit 1 only means that no manifest has the field.
manifests="$(git grep --cached -lF '"eslintConfig"' -- ':(glob)**/package.json')" || [[ $? == 1 ]]
if [[ -n "$found$manifests" ]]; then
    printf 'lint-config: move these rules into bunfig.toml and delete the other configuration:\n' >&2
    printf '%s\n' "$found" "$manifests" | sed '/^$/d; s/^/  /' >&2
    exit 1
fi
