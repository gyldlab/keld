#!/usr/bin/env bash
# Agent playbook router, instruction sizes, learnings form and unsafe coverage (root AGENTS.md:
# `just agents-md`). The one copy of this check: the justfile recipe and the
# hosted change-router job both run this script (#650).
set -euo pipefail

# Self-test: a copy of this script runs against fixture trees (#650).
if [[ "${1:-}" == test ]]; then
    self="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)/$(basename "${BASH_SOURCE[0]}")"
    temp="$(mktemp -d "${TMPDIR:-/tmp}/keld-agents-md.XXXXXX")"
    trap 'chmod -R u+rwx "$temp" 2>/dev/null; rm -rf "$temp"' EXIT
    fixture() {
        rm -rf "$temp/repo"
        mkdir -p "$temp/repo/tools" "$temp/repo/.agents" "$temp/repo/crates/demo/src"
        cp "$self" "$temp/repo/tools/agents_md.sh"
        for playbook in testing.md research.md dependencies.md; do
            printf 'x\n' >"$temp/repo/.agents/$playbook"
            printf -- '- [%s](%s)\n' "$playbook" "$playbook" >>"$temp/repo/.agents/index.md"
        done
        printf 'pub fn safe() {}\n' >"$temp/repo/crates/demo/src/lib.rs"
    }
    expect() {
        local label="$1" want="$2" status=0
        "$temp/repo/tools/agents_md.sh" >"$temp/out" 2>&1 || status=$?
        if [[ "$want" == pass && "$status" -ne 0 ]] || [[ "$want" == fail && "$status" -eq 0 ]]; then
            cat "$temp/out" >&2
            echo "agents-md self-test '$label': expected $want, exit $status" >&2
            exit 1
        fi
        echo "ok: $label"
    }
    fixture
    expect "a crate without unsafe passes" pass
    printf 'unsafe fn f() {}\n' >"$temp/repo/crates/demo/src/lib.rs"
    expect "unsafe without a crate AGENTS.md fails" fail
    printf 'rules\n' >"$temp/repo/crates/demo/AGENTS.md"
    expect "unsafe with a crate AGENTS.md passes" pass
    head -c 4097 /dev/zero >"$temp/repo/crates/demo/AGENTS.md"
    expect "an oversized instruction file fails" fail
    fixture
    printf 'x\n' >"$temp/repo/.agents/orphan.md"
    expect "a playbook missing from the index fails" fail
    learnings() {
        fixture
        mkdir -p "$temp/repo/docs/agents"
        printf '# Learnings\n\nRules.\n\n## ipc\n\n%s\n' "$1" >"$temp/repo/docs/agents/learnings.md"
    }
    learnings '- 2026-08-13 [ipc/macos] A fact. (evidence: KEL-1)'
    expect "a learning under its area passes" pass
    learnings '- 2026-08-13 [wv] A fact. (evidence: KEL-1)'
    expect "a learning under another area fails" fail
    learnings '- 2026-08-13 [ipc] A fact.'
    expect "a learning without evidence fails" fail
    learnings $'- 2026-08-13 [ipc] A fact\n  on two lines. (evidence: KEL-1)'
    expect "a learning on two lines fails" fail
    learnings "- 2026-08-13 [ipc] $(printf '%0600d' 0) (evidence: KEL-1)"
    expect "a learning above 600 bytes fails" fail
    # Negative control: an unreadable crate directory is a grep error, not a
    # clean scan. A user who can still read a chmod 000 directory (root) cannot
    # provoke that error, so only this control is skipped, with a note.
    fixture
    mkdir -p "$temp/repo/crates/locked/src"
    printf 'unsafe fn hidden() {}\n' >"$temp/repo/crates/locked/src/lib.rs"
    chmod 000 "$temp/repo/crates/locked"
    if [[ -r "$temp/repo/crates/locked" ]]; then
        echo "note: skipped the unreadable-directory control: uid $(id -u) can read a chmod 000 directory, so grep cannot fail here; every other agents-md self-test ran."
    else
        expect "an unreadable crates/ directory fails instead of passing" fail
        grep -q "grep failed" "$temp/out" || { cat "$temp/out" >&2; echo "agents-md self-test: grep error was not reported" >&2; exit 1; }
    fi
    echo "agents-md self-tests ok"
    exit 0
fi

# Paths below are repository-relative.
cd "$(dirname "${BASH_SOURCE[0]}")/.."
fail=0
if [[ ! -f ".agents/index.md" ]]; then
    echo "error: .agents/index.md is missing (create the agent playbook router)"
    fail=1
fi
for path in .agents/*.md; do
    playbook="${path##*/}"
    if [[ "$playbook" != index.md ]] && ! grep -Fq "($playbook)" .agents/index.md; then
        echo "error: .agents/index.md does not link $playbook (add it to the task router)"
        fail=1
    fi
done
for path in AGENTS.md .agents/*.md docs/agents/workflow.md $(find crates -name AGENTS.md); do
    [[ -f "$path" ]] || continue
    limit=8192
    if [[ "$path" == crates/* ]]; then limit=4096; fi
    size=$(($(wc -c <"$path")))
    if [[ "$size" -gt "$limit" ]]; then
        echo "error: $path is $size bytes, limit $limit (remove text; do not raise the limit)"
        fail=1
    fi
done
# A search by area returns whole lines, so each learning must be one short line in its area.
learnings=docs/agents/learnings.md
if [[ -f "$learnings" ]] && ! LC_ALL=C awk '
    /^## / { area = substr($0, 4); next }
    area == "" || /^$/ { next }
    {
        tag = $3
        gsub(/^\[|(\/[a-z]+)?\]$/, "", tag)
        problem = ""
        if ($0 !~ /^- 20[0-9][0-9]-[0-9][0-9]-[0-9][0-9] \[[a-z]+(\/[a-z]+)?\] .+ \(evidence: .+\)$/)
            problem = "use one line: - YYYY-MM-DD [area] fact. (evidence: path, issue, or command)"
        else if (tag != area) problem = "move [" tag "] under its own heading, not ## " area
        else if (length($0) > 600) problem = length($0) " bytes, limit 600 (keep one fact in each line)"
        if (problem != "") { print "error: " FILENAME ":" FNR ": " problem; bad = 1 }
    }
    END { exit bad }
' "$learnings"; then
    fail=1
fi
# A suppression may list other lints or a reason, and rustfmt may split it over lines.
matcher='(allow|expect)\(.*unsafe_code|^[[:space:]a-z_:,]*unsafe_code[[:space:]]*(,|$)|unsafe[[:space:]]*(extern|fn|impl|trait|\{)'
# String fixtures — do not plant unsafe in crates/ just to exercise the matcher.
# Arrays (not heredocs): just 1.58+ still lexes heredoc bodies as justfile syntax.
must_match=(
    '#[allow(unsafe_code)]'
    '#[allow( unsafe_code )]'
    '#[allow(unsafe_code, reason = "reviewed boundary")]'
    '#[allow(clippy::panic, unsafe_code)]'
    '#[expect(unsafe_code)]'
    '    unsafe_code,'
    '    clippy::panic, unsafe_code,'
    '#[allow(clippy::panic, reason = "f() is fine", unsafe_code)]'
    'unsafe extern "C" fn f()'
    'unsafe fn f()'
    'unsafe impl Foo {}'
    'unsafe trait Bar {}'
    'unsafe { }'
    'unsafe{'
)
for sample in "${must_match[@]}"; do
    if ! printf '%s\n' "$sample" | grep -E -q "$matcher"; then
        echo "error: agents-md matcher missed fixture: $sample"
        fail=1
    fi
done
must_not_match=(
    'fn safe() {}'
    '#[allow(dead_code)]'
    'extern "C" fn f()'
)
for sample in "${must_not_match[@]}"; do
    if printf '%s\n' "$sample" | grep -E -q "$matcher"; then
        echo "error: agents-md matcher false-positive: $sample"
        fail=1
    fi
done
# grep exits 1 when nothing matches, which is fine; 2 or more is an error
# (unreadable tree, I/O failure) and must not pass the unsafe check.
grep_status=0
files=$(grep -R -l -E "$matcher" crates --include='*.rs') || grep_status=$?
if [[ "$grep_status" -gt 1 ]]; then
    echo "error: grep failed (exit $grep_status) while scanning crates/ for unsafe; refusing to pass the unsafe-coverage check"
    exit 1
fi
crates=$(printf '%s\n' "$files" | awk -F/ '$1=="crates" && NF>=2 {print $2}' | sort -u)
for crate in $crates; do
    if [[ ! -f "crates/$crate/AGENTS.md" ]]; then
        echo "error: crates/$crate uses unsafe but has no AGENTS.md (root AGENTS.md § Rust, TypeScript, and naming)"
        fail=1
    fi
done
if [[ "$fail" -ne 0 ]]; then exit 1; fi
echo "agents-md ok"
