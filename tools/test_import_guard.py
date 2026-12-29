#!/usr/bin/env python3
"""Reject newly introduced wildcard imports in owner-local Rust test modules.

Only changed *source imports* are considered; untouched legacy imports are
not a retroactive build gate. This is part of the test-layout acceptance check.
"""
import argparse
import re
import subprocess
from collections import Counter, defaultdict, namedtuple
from difflib import SequenceMatcher
from pathlib import Path

# Rust visibility may prefix a use item, including pub(in path).
VISIBILITY = r"(?:pub(?:\s*\([^)]*\)\s*|\s+))?"
USE_ITEM = VISIBILITY + r"use(?=\s|::|\{)[^;]*;"
MODULE_PREFIX = VISIBILITY + r"mod\s+(?:r#)?[^\W\d]\w*[ \t]*\{[ \t]*"
IMPORT = re.compile(
    r"^[ \t]*(?P<modules>(?:" + MODULE_PREFIX + r")*)(?P<item>" + USE_ITEM + r")",
    re.M | re.S,
)
# Preserve lexeme boundaries when discarding comments and whitespace.
TOKEN = re.compile(
    r"(?:r#)?[^\W\d]\w*|\d\w*|::|->|=>|\.\.=|\.\.\.|\.\.|"
    r"<<=?|>>=?|&&|\|\||[-+*/%=!<>&|^]=|[^\s]"
)
# Compact module prefixes are not source items inside macro/attribute token trees.
DELIMITER = re.compile(
    r"macro_rules\s*!\s*(?:r#)?[^\W\d]\w*\s*(?=[({\[])|"
    r"[#!]\s*(?=[({\[])|[(){}\[\]]"
)
RAW = re.compile(r"(?:br|r)(\#*)\"")
# A char or byte-char literal ('x', '\n', '\x41', '\u{1F600}', '\'', '"'; the `b`
# prefix is an ordinary code byte). It is recognised only when its closing quote
# follows, so lifetimes and loop labels ('a, 'outer:) stay in the normal state.
CHAR = re.compile(r"'(?:\\(?:x[0-9A-Fa-f]{2}|u\{[0-9A-Fa-f_]{1,6}\}|[^xu\n])|[^'\\\n])'")


def git(repo, *args):
    return subprocess.run(["git", "-C", str(repo), *args],
                          check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE).stdout


def is_owner_test(path):
    parts = path.split("/")
    # crates/<crate>/src/<file>: crate-root tests.rs and <name>_tests.rs included.
    if len(parts) < 4 or parts[0] != "crates" or parts[2] != "src":
        return False
    name = parts[-1]
    return name.endswith(".rs") and (name == "tests.rs" or name.endswith("_tests.rs")
           or any(p == "tests" or p.endswith("_tests") for p in parts[3:-1]))


def masked_code(content, literal_spans=None):
    """Mask comments/literals, optionally recording exact literal byte spans."""
    code = []
    i = 0
    state = "normal"
    depth = 0
    end_raw = ""
    literal_start = 0
    while i < len(content):
        ch = content[i]
        if state == "normal":
            raw = RAW.match(content, i)
            if raw:
                literal_start = i
                end_raw = '"' + raw.group(1)
                code.extend(" " * len(raw.group()))
                i = raw.end()
                state = "raw"
                continue
            char = CHAR.match(content, i)
            if char:
                if literal_spans is not None:
                    literal_spans.append((i, char.end()))
                code.extend(" " * len(char.group()))
                i = char.end()
                continue
            if content.startswith("//", i):
                code.extend("  ")
                i += 2
                state = "line"
                continue
            if content.startswith("/*", i):
                code.extend("  ")
                i += 2
                depth = 1
                state = "block"
                continue
            if ch == '"':
                literal_start = i
                code.append(" ")
                state = "string"
                i += 1
                continue
            code.append(ch)
            i += 1
        elif state == "raw":
            if content.startswith(end_raw, i):
                code.extend(" " * len(end_raw))
                i += len(end_raw)
                if literal_spans is not None:
                    literal_spans.append((literal_start, i))
                state = "normal"
            else:
                code.append("\n" if ch == "\n" else " ")
                i += 1
        elif state == "string":
            if ch == "\\" and i + 1 < len(content):
                # Keep the newline of a `\`-newline line continuation so masked
                # text and source keep identical line numbers.
                code.append(" ")
                code.append("\n" if content[i + 1] == "\n" else " ")
                i += 2
            elif ch == '"':
                code.append(" ")
                i += 1
                if literal_spans is not None:
                    literal_spans.append((literal_start, i))
                state = "normal"
            else:
                code.append("\n" if ch == "\n" else " ")
                i += 1
        elif state == "line":
            if ch == "\n":
                code.append("\n")
                state = "normal"
            else:
                code.append(" ")
            i += 1
        else:
            if content.startswith("/*", i):
                depth += 1
                code.extend("  ")
                i += 2
            elif content.startswith("*/", i):
                depth -= 1
                code.extend("  ")
                i += 2
                if depth == 0:
                    state = "normal"
            else:
                code.append("\n" if ch == "\n" else " ")
                i += 1
    if state in ("raw", "string") and literal_spans is not None:
        literal_spans.append((literal_start, len(content)))
    return "".join(code)


def source_identity(masked, content, literal_spans, start, end):
    """Ignore trivia outside literals; preserve exact literal bytes inside a slice."""
    pieces = []
    cursor = start
    for left, right in literal_spans:
        if right <= start:
            continue
        if left >= end:
            break
        left, right = max(left, start), min(right, end)
        pieces.extend(TOKEN.findall(masked[cursor:left]))
        pieces.append(("literal", content[left:right]))
        cursor = right
    pieces.extend(TOKEN.findall(masked[cursor:end]))
    return tuple(pieces)


def compact_opaque_ranges(masked):
    pairs = {")": "(", "}": "{", "]": "["}
    stack = []
    start = pending = None
    for match in DELIMITER.finditer(masked):
        token = match.group()
        if token[0] not in "(){}[]":
            pending = match.end()
        elif token in "({[":
            if start is None and match.start() == pending:
                start = (len(stack), match.start())
            stack.append(token)
            pending = None
        elif stack and stack[-1] == pairs[token]:
            stack.pop()
            if start is not None and len(stack) == start[0]:
                yield start[1], match.end()
                start = None
    if start is not None:
        yield start[1], len(masked)


GlobImport = namedtuple("GlobImport", "lines offset tokens prefix")


def glob_imports(masked):
    """Record each use item independently of the layout of its enclosing modules."""
    imports = []
    opaque = iter(compact_opaque_ranges(masked))
    region = next(opaque, None)
    for match in IMPORT.finditer(masked):
        item = match.group("item")
        if "*" not in item:
            continue
        offset = match.start("item")
        while region is not None and region[1] <= offset:
            region = next(opaque, None)
        modules = match.group("modules")
        if modules and region is not None and region[0] <= offset < region[1]:
            continue
        start_line = masked.count("\n", 0, offset) + 1
        end_line = start_line + item.count("\n")
        imports.append(GlobImport(range(start_line, end_line + 1), offset,
                                  tuple(TOKEN.findall(item)), tuple(TOKEN.findall(modules))))
    return imports


def active_glob_lines(content, code_lines_only=False):
    masked = masked_code(content)
    found = set()
    for item in glob_imports(masked):
        found.update(item.lines)
    if code_lines_only:
        # A comment-only insertion inside a legacy multiline import is not
        # a new source import, even though its line lies inside the match.
        lines = masked.split("\n")
        found = {line for line in found if lines[line - 1].strip()}
    return found


def added_lines(diff):
    current = None
    selected = set()
    for line in diff.split("\n"):
        if line.startswith("@@ "):
            found = re.match(r"@@ -\d+(?:,\d+)? \+(\d+)", line)
            if not found:
                raise ValueError("unexpected Git hunk header")
            current = int(found.group(1))
        elif current is not None:
            if line.startswith("+") and not line.startswith("+++"):
                selected.add(current)
                current += 1
            elif line.startswith(" "):
                current += 1
    return selected


def block_scopes(masked, content, literal_spans, items):
    """Record brace provenance at line starts and at the use token itself."""
    scopes = {1: ()}
    at_item = dict.fromkeys(item.offset for item in items)
    headers = Counter()
    blocks = []
    brackets = []
    start = 0
    line = 1
    for offset, ch in enumerate(masked):
        if offset in at_item:
            at_item[offset] = tuple(blocks)
        if ch == "\n":
            line += 1
            scopes[line] = tuple(blocks)
        elif ch == "{":
            header = source_identity(masked, content, literal_spans, start, offset)
            headers[header] += 1
            blocks.append((line, header))
            start = offset + 1
        elif ch == "}":
            if blocks:
                blocks.pop()
            start = offset + 1
        elif ch == "[":
            brackets.append(len(blocks))
        elif ch == "]" and brackets:
            brackets.pop()
        elif ch == ";" and (not brackets or brackets[-1] != len(blocks)):
            # Array-type semicolons are not statement boundaries.
            start = offset + 1
    return scopes, at_item, headers


def unchanged_line_provenance(diff, old_count, new_count):
    """Map Git's unchanged before-lines to their positions after the patch."""
    mapped = {}
    old_next = new_next = 1
    for line in diff.split("\n"):
        if not line.startswith("@@ "):
            continue
        hunk = re.match(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))?", line)
        if not hunk:
            raise ValueError("unexpected Git hunk header")
        old_start, old_span, new_start, new_span = hunk.groups()
        old_start, new_start = int(old_start), int(new_start)
        old_span = int(old_span) if old_span is not None else 1
        new_span = int(new_span) if new_span is not None else 1
        until = old_start if old_span == 0 else old_start - 1
        while old_next <= until:
            mapped[old_next] = new_next
            old_next += 1
            new_next += 1
        old_next = old_start + old_span + (old_span == 0)
        new_next = new_start + new_span + (new_span == 0)
    while old_next <= old_count and new_next <= new_count:
        mapped[old_next] = new_next
        old_next += 1
        new_next += 1
    return mapped


def trivia_only_changed_lines(diff, before, after):
    """Find changed lines whose code tokens match an old line in that hunk.

    Matching only inside a Git replacement hunk prevents a removed legacy
    import from excusing a new identical import in a different module.
    """
    old_raw, new_raw = before.split("\n"), after.split("\n")
    old_literals, new_literals = [], []
    before_code = masked_code(before, literal_spans=old_literals)
    after_code = masked_code(after, literal_spans=new_literals)
    old_code, new_code = before_code.split("\n"), after_code.split("\n")
    old_imports, new_imports = glob_imports(before_code), glob_imports(after_code)
    old_scopes, old_at_item, old_headers = block_scopes(before_code, before, old_literals, old_imports)
    new_scopes, new_at_item, new_headers = block_scopes(after_code, after, new_literals, new_imports)
    def line_identities(masked, content, spans):
        result, offset = [], 0
        # Git hunks count LF physical lines, not Unicode text separators.
        for line in content.split("\n"):
            end = min(offset + len(line) + 1, len(content))
            result.append(source_identity(masked, content, spans, offset, end))
            offset = end
        return result
    old_identity = line_identities(before_code, before, old_literals)
    new_identity = line_identities(after_code, after, new_literals)
    retained_lines = unchanged_line_provenance(diff, len(old_code), len(new_code))
    retained_before = {new: old for old, new in retained_lines.items()}

    def imports_by_line(items):
        owners = defaultdict(list)
        for item in items:
            for n in item.lines:
                owners[n].append(item)
        return owners, {n: tuple(item.tokens for item in group) for n, group in owners.items()}

    def touched_imports(changed, owners):
        touched = defaultdict(list)
        for n in changed:
            for item in owners.get(n, ()):
                touched[item].append(n)
        return touched

    def complete_unique_items(touched, source):
        counts = Counter(item.tokens for item in touched)
        result = {}
        for item in touched:
            if counts[item.tokens] != 1:
                continue
            # Read the whole span, even when Git retained the opening line.
            # The only other tokens allowed on its lines are module wrappers.
            parts = tuple(source[n - 1] for n in item.lines)
            flat = tuple(token for part in parts for token in part)
            expected = item.prefix + item.tokens
            if flat[:len(expected)] == expected and all(t == "}" for t in flat[len(expected):]):
                result[item.tokens] = (item, parts)
        return result

    old_owners, old_glob = imports_by_line(old_imports)
    new_owners, new_glob = imports_by_line(new_imports)
    old_witnesses, new_witnesses = defaultdict(set), defaultdict(set)
    for old_line, new_line in retained_lines.items():
        if not old_code[old_line - 1].strip(" \t\r{};"):
            continue
        old_chain, new_chain = old_scopes[old_line], new_scopes[new_line]
        if len(old_chain) != len(new_chain) or any(
            old[1] != new[1] for old, new in zip(old_chain, new_chain)
        ):
            continue
        for old, new in zip(old_chain, new_chain):
            old_witnesses[old].add(new)
            new_witnesses[new].add(old)
    old_changed, new_changed = [], []
    unchanged = set()

    def same_scope(old_chain, new_chain):
        return len(old_chain) == len(new_chain) and all(
            old_header == new_header and (
                retained_lines.get(old_open) == new_open
                or (old_witnesses[(old_open, old_header)] == {(new_open, new_header)}
                    and new_witnesses[(new_open, new_header)] == {(old_open, old_header)})
                or (old_header and old_headers[old_header] == 1
                    and new_headers[new_header] == 1)
            )
            for (old_open, old_header), (new_open, new_header) in zip(
                old_chain, new_chain)
        )

    def finish_hunk():
        # If an entire replacement hunk has the same source tokens after
        # masking comments and trivia, it cannot introduce a glob import
        # provided it starts in the same enclosing scope.
        # This also covers a comment-only change on an enclosing brace line.
        old_hunk = tuple(token for n in old_changed for token in old_identity[n - 1])
        new_hunk = tuple(token for n in new_changed for token in new_identity[n - 1])
        old_items = touched_imports(old_changed, old_owners)
        new_items = touched_imports(new_changed, new_owners)
        if old_hunk == new_hunk and (
            [i.tokens for i in old_items] == [i.tokens for i in new_items]
        ) and (
            not old_hunk or same_scope(old_scopes[old_changed[0]], new_scopes[new_changed[0]])
        ):
            unchanged.update(n for n in new_changed if n in new_glob)
            old_changed.clear()
            new_changed.clear()
            return
        # A nearby edit may change the hunk without changing an import. Match
        # reflowed items before falling back to individual physical lines.
        old_complete = complete_unique_items(old_items, old_identity)
        for key, (item, parts) in complete_unique_items(new_items, new_identity).items():
            if key not in old_complete:
                continue
            previous, old_parts = old_complete[key]
            # Retained pieces must map into this same pair of items in both directions.
            if (old_parts != parts and same_scope(old_at_item[previous.offset], new_at_item[item.offset])
                    and all(retained_lines[n] in item.lines for n in previous.lines if n in retained_lines)
                    and all(retained_before[n] in previous.lines for n in item.lines if n in retained_before)):
                unchanged.update(new_items[item])
        # Only lines containing actual glob-import code can need a trivia
        # exemption. Other changed comments never influence the guard.
        old_changed[:] = [n for n in old_changed if n in old_glob and old_code[n - 1].strip()]
        new_changed[:] = [n for n in new_changed if n in new_glob and new_code[n - 1].strip()]
        # An individual line is eligible only within an unchanged complete
        # ordered import; a relocated path fragment is not trivia.
        old_tokens = [(old_glob[n], old_identity[n - 1]) for n in old_changed]
        new_tokens = [(new_glob[n], new_identity[n - 1]) for n in new_changed]
        old_by_token = defaultdict(list)
        for old_index, token in enumerate(old_tokens):
            old_by_token[token].append(old_index)
        if sum(len(old_by_token.get(token, ())) for token in new_tokens) > 4096:
            old_changed.clear()
            new_changed.clear()
            return
        candidates = []
        for new_index, new_token in enumerate(new_tokens):
            new_line = new_changed[new_index]
            for old_index in old_by_token.get(new_token, []):
                old_line = old_changed[old_index]
                if not same_scope(old_scopes[old_line], new_scopes[new_line]):
                    continue
                left, right = old_raw[old_line - 1], new_raw[new_line - 1]
                score = (2.0 if left == right
                         else SequenceMatcher(None, left, right, autojunk=False).ratio())
                candidates.append((score, -abs(old_line - new_line),
                                   old_index, new_index))
        used_old, used_new = set(), set()
        for _score, _distance, old_index, new_index in sorted(candidates, reverse=True):
            if old_index in used_old or new_index in used_new:
                continue
            used_old.add(old_index)
            used_new.add(new_index)
            old_line, new_line = old_changed[old_index], new_changed[new_index]
            if old_raw[old_line - 1] != new_raw[new_line - 1]:
                unchanged.add(new_line)
        old_changed.clear()
        new_changed.clear()

    old_line = new_line = None
    for line in diff.split("\n"):
        if line.startswith("@@ "):
            finish_hunk()
            header = re.match(r"@@ -(\d+)(?:,\d+)? \+(\d+)", line)
            if not header:
                raise ValueError("unexpected Git hunk header")
            old_line, new_line = map(int, header.groups())
        elif old_line is not None:
            if line.startswith("-") and not line.startswith("---"):
                old_changed.append(old_line)
                old_line += 1
            elif line.startswith("+") and not line.startswith("+++"):
                new_changed.append(new_line)
                new_line += 1
            elif line.startswith(" "):
                old_line += 1
                new_line += 1
    finish_hunk()
    return unchanged


def violations(repo, base, head):
    # Three-dot ranges compare from the merge base, so base-branch changes made
    # after the fork are never attributed to the head as added lines.
    git(repo, "rev-parse", "--verify", base + "^{commit}")
    git(repo, "rev-parse", "--verify", head + "^{commit}")
    merge_base = git(repo, "merge-base", base, head).decode("ascii").strip()
    paths = git(repo, "diff", "--no-renames", "--name-status", "-z",
                "--diff-filter=AM", f"{base}...{head}", "--", "crates").decode("utf-8").split("\0")
    results = []
    for status, path in zip(paths[::2], paths[1::2]):
        if not is_owner_test(path):
            continue
        content = git(repo, "show", head + ":" + path).decode("utf-8")
        diff = git(repo, "diff", "--no-ext-diff", "--no-textconv", "--no-color", "--no-renames", "-U0",
                   "--inter-hunk-context=0",
                   f"{base}...{head}", "--", path).decode("utf-8")
        prior = git(repo, "show", merge_base + ":" + path).decode("utf-8") if status == "M" else ""
        masked = masked_code(content)
        changed = added_lines(diff) - trivia_only_changed_lines(diff, prior, content)
        # Git hunks and the import scanner count only LF line breaks.
        code_lines = masked.split("\n")
        for item in glob_imports(masked):
            for line in item.lines:
                if line not in changed:
                    continue
                if code_lines[line - 1].strip():
                    results.append((path, line))
    return results


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", type=Path, default=Path("."))
    parser.add_argument("--base", required=True)
    parser.add_argument("--head", required=True)
    args = parser.parse_args()
    try:
        findings = violations(args.repo, args.base, args.head)
    except (subprocess.CalledProcessError, UnicodeError, ValueError) as exc:
        print(f"test-imports: comparison unavailable: {exc}")
        return 2
    for path, line in findings:
        print(f"{path}:{line}: newly added use super::*; import; list explicit names")
    if findings:
        return 1
    print("test-imports: no newly introduced owner-local Rust test glob imports")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
