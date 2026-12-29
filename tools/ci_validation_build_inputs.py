"""Observe real Rust test binaries and their direct compiler dependency files.

This is evidence of observed build inputs, not a complete transitive dependency
closure. Dynamic libraries, generated inputs, build-script effects, runtime
readers and environment values remain outside the claim. Never use absence from
this observation as authority to omit validation or reuse test results.
"""

from collections import Counter
import hashlib
import os
from pathlib import Path
import re
import subprocess
import unicodedata

import ci_validation_receipt


SCHEMA = "keld.ci-validation-build-inputs/v1"


def file_digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def make_words(text: str) -> list[str]:
    """Read the limited Make-word syntax emitted by rustc dep-info.

    Do not expand variables, evaluate Make syntax, or guess unsupported escapes.
    Windows native backslashes before ordinary path characters are separators.
    """
    words, word = [], []
    index = 0
    while index < len(text):
        char = text[index]
        index += 1
        if char == " ":
            if word:
                words.append("".join(word))
                word = []
        elif char.isspace():
            # rustc can emit literal tabs, newlines and Unicode whitespace in
            # filenames. Treating those as separators can fingerprint decoys.
            raise ValueError("unsupported dependency whitespace")
        elif char == "\\":
            if index == len(text):
                raise ValueError("dangling dependency escape")
            following = text[index]
            if following == " ":
                word.append(following)
                index += 1
            elif os.name == "nt" and following not in ("#", "$", ":", "\\", "\t"):
                word.append(char)
            else:
                raise ValueError("unsupported dependency escape")
        elif char == "$":
            if index == len(text) or text[index] != "$":
                raise ValueError("unsupported dependency variable")
            # Rustc retains paired dollar characters in literal path spellings.
            word.append("$$")
            index += 1
        elif char == "#":
            raise ValueError("unsupported dependency comment in rule")
        else:
            word.append(char)
    if word:
        words.append("".join(word))
    return words


def dep_info_rule(text: str, *, literal_target: str | None = None) -> tuple[str, list[str], int]:
    """Read the first rustc rule; never retain environment-dependency values."""
    # Only LF is a record separator. splitlines() also splits literal Unicode
    # filename characters, silently turning a real input into another path.
    lines = text.split("\n")
    first = next((index for index, line in enumerate(lines) if line.strip(" ")), None)
    if first is None:
        raise ValueError("empty compiler dependency file")
    fragments = []
    following = first
    while True:
        line = lines[following]
        following += 1
        if not line.endswith("\\"):
            fragments.append(line)
            break
        if following == len(lines):
            raise ValueError("incomplete dependency continuation")
        fragments.append(line[:-1])
    rule = " ".join(fragments)
    # A Windows drive colon is not followed by whitespace. Rustc separates
    # its first target and prerequisite list with a colon followed by space.
    matches = list(re.finditer(r"(?<!\\):(?=\s|$)", rule))
    if len(matches) != 1:
        raise ValueError("ambiguous compiler dependency rule")
    split = matches[0].start()
    raw_target = rule[:split]
    # Rustc can write a literal output path containing spaces. Recognize only
    # the already-known dependency filename, not an arbitrary multiword target.
    targets = ([raw_target] if " " in raw_target and raw_target == literal_target
               else make_words(raw_target))
    if len(targets) != 1:
        raise ValueError("dependency rule must have exactly one target")
    inputs = make_words(rule[split + 1:])
    if not inputs:
        raise ValueError("dependency rule has no observed inputs")
    # With --emit=dep-info,link rustc repeats the exact prerequisites for the
    # linked output (the .d target without its suffix). Only that second output
    # spelling is supported. A literal newline in an input name can truncate
    # the first rule and leave plausible tracked decoys, so validate every
    # subsequent output and the phony input census against the first rule.
    linked = targets[0][:-2] if targets[0].endswith(".d") else None
    linked_targets = {linked, linked + ".exe"} if linked and os.name == "nt" else {linked}
    observed_link = False
    phony = []
    for line in lines[following:]:
        if not line or line.startswith("# env-dep:"):
            continue
        if line.endswith(":"):
            words = make_words(line[:-1])
            if len(words) != 1:
                raise ValueError("ambiguous compiler dependency phony rule")
            phony.extend(words)
            continue
        matches = list(re.finditer(r"(?<!\\):(?=\s|$)", line))
        if len(matches) != 1 or observed_link or phony:
            raise ValueError("unsupported compiler dependency record")
        split = matches[0].start()
        raw_target = line[:split]
        extra_targets = ([raw_target] if raw_target in linked_targets
                         else make_words(raw_target))
        if len(extra_targets) != 1 or extra_targets[0] not in linked_targets:
            raise ValueError("unexpected compiler dependency output")
        if make_words(line[split + 1:]) != inputs:
            raise ValueError("compiler dependency output prerequisites differ")
        observed_link = True
    if observed_link and not phony:
        raise ValueError("compiler dependency phony rules missing")
    if phony and (lines[following] != "" or set(phony) != set(inputs)
                  or len(phony) != len(set(phony))):
        raise ValueError("compiler dependency phony rules differ from inputs")
    return targets[0], inputs, sum(line.startswith("# env-dep:") for line in lines)


def absolute_from(root: Path, value: str) -> Path:
    path = Path(value)
    return Path(os.path.abspath(path if path.is_absolute() else root / path))


def has_link_component(root: Path, value: str) -> bool:
    """Inspect the original prerequisite spelling before lexical normalization."""
    raw = Path(value)
    raw = raw if raw.is_absolute() else root / raw
    if not raw.is_absolute():
        return True
    current = Path(raw.anchor)
    for part in raw.parts[1:]:
        if part == "..":
            current = current.parent
            continue
        current /= part
        if current.is_symlink() or (hasattr(current, "is_junction") and current.is_junction()):
            return True
    resolved = raw.resolve(strict=True)
    if os.name == "posix" and raw.anchor == "//":
        # POSIX permits implementation-defined // semantics. Path.resolve can
        # collapse that anchor even when no component is a link. Accept the
        # single-slash spelling only with actual filesystem identity.
        ordinary = Path("/", *current.parts[1:])
        return resolved not in (current, ordinary) or not raw.samefile(ordinary)
    return resolved != current


def tracked_names(root: Path) -> set[str]:
    locations = ("GIT_DIR", "GIT_COMMON_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY")
    overrides = [name for name in locations if name in os.environ]
    if overrides:
        raise ValueError("CI validation requires the checkout's own Git location; unset "
                         + ", ".join(overrides))
    data = subprocess.check_output(["git", "ls-files", "--cached", "-z"], cwd=root)
    return {item.decode("utf-8", "strict") for item in data.split(b"\0") if item}


def unavailable_input_paths(direct: dict) -> list[str]:
    """Check additive path identities without upgrading count-only v1 evidence."""
    count = direct.get("unavailable_tracked_count")
    if type(count) is not int or count < 0:
        raise ValueError("invalid unavailable compiler input count")
    if "unavailable_tracked_paths" not in direct:
        return []  # Historical v1 receipts retain their original incomplete count.
    tracked_inputs = direct.get("tracked_inputs")
    if not isinstance(tracked_inputs, dict) or any(
            not isinstance(path, str) for path in tracked_inputs):
        raise ValueError("invalid tracked compiler input mapping")
    paths = direct["unavailable_tracked_paths"]
    if (not isinstance(paths, list) or len(paths) != count
            or any(not isinstance(path, str) or "\0" in path or "\\" in path
                   or any(part in ("", ".", "..") for part in path.split("/"))
                   for path in paths)
            or paths != sorted(set(paths))
            or set(paths) & tracked_inputs.keys()):
        raise ValueError("inconsistent unavailable compiler input paths")
    return paths


def direct_inputs(root: Path, dependency: Path, tracked: set[str]) -> dict:
    # A regular local .d file is expected beside the native test executable.
    # An unsupported file cannot be treated as evidence of zero dependencies.
    try:
        if dependency.is_symlink() or not dependency.is_file():
            raise ValueError("compiler dependency file missing or not regular")
        target, inputs, environment_records = dep_info_rule(
            dependency.read_text(encoding="utf-8"), literal_target=str(dependency))
        if absolute_from(root, target).resolve() != dependency.resolve():
            raise ValueError("compiler dependency target differs from native artifact")
        files = {}
        alias_candidates = None
        outside, generated, unavailable = set(), set(), set()
        root_parts = root.parts
        root_key = tuple(unicodedata.normalize("NFC", part).casefold() for part in root_parts)
        for value in inputs:
            path = absolute_from(root, value)
            prefix_parts = path.parts[:len(root_parts)]
            if prefix_parts != root_parts:
                # Path membership is lexical (and case-insensitive on Windows).
                # Check only plausible checkout prefixes, bounded by the root's
                # component count. A spelling match alone proves no identity.
                prefix_key = tuple(unicodedata.normalize("NFC", part).casefold()
                                   for part in prefix_parts)
                if os.name == "posix" and path.anchor == "//" and root.anchor == "/":
                    # Consider only the corresponding checkout prefix plausible;
                    # preserve its original spelling for the identity checks.
                    prefix_key = ("/", *prefix_key[1:])
                if prefix_key != root_key:
                    outside.add(value)
                    continue
                prefix = Path(*prefix_parts)
                if (has_link_component(root, str(prefix)) or has_link_component(root, str(root))
                        or not prefix.samefile(root)):
                    raise ValueError("unverified compiler input checkout root alias")
                # Preserve the compiler's suffix for the existing Git alias
                # lookup and check the original prerequisite for links below.
                path = root.joinpath(*path.parts[len(root_parts):])
            relative = path.relative_to(root).as_posix()
            if relative not in tracked:
                # Match only Git-census spellings. Case or normalization
                # aliases need actual filesystem identity, not just a matching key.
                if alias_candidates is None:
                    alias_candidates = {}
                    for tracked_name in tracked:
                        key = unicodedata.normalize("NFC", tracked_name).casefold()
                        alias_candidates.setdefault(key, []).append(tracked_name)
                key = unicodedata.normalize("NFC", relative).casefold()
                candidates = alias_candidates.get(key, ())
                if not candidates:
                    generated.add(relative)
                    continue
                if len(candidates) != 1:
                    raise ValueError("ambiguous Git-tracked compiler input alias")
                relative = candidates[0]
                try:
                    candidate = root / relative
                    if (has_link_component(root, value) or has_link_component(root, relative)
                            or not path.samefile(candidate)):
                        unavailable.add(relative)
                        continue
                    path = candidate
                except (OSError, ValueError):
                    unavailable.add(relative)
                    continue
            # Do not follow a generated or symlinked file outside the observed
            # checkout. Only regular tracked source bytes are fingerprinted.
            try:
                if has_link_component(root, value) or path.resolve() != path or not path.is_file():
                    unavailable.add(relative)
                    continue
                files[relative] = file_digest(path)
            except (OSError, ValueError):
                # One missing or unreadable input does not erase readable siblings.
                unavailable.add(relative)
        # A second spelling of the same checkout path can still be unverifiable.
        for relative in unavailable:
            files.pop(relative, None)
        return {"status": "observed", "tracked_inputs": dict(sorted(files.items())),
                "external_input_count": len(outside), "untracked_input_count": len(generated),
                "unavailable_tracked_count": len(unavailable),
                "unavailable_tracked_paths": sorted(unavailable),
                "environment_record_count": environment_records}
    except (OSError, UnicodeError, ValueError) as error:
        return {"status": "unavailable", "reason": str(error).splitlines()[0],
                "tracked_inputs": {}}


def observe(root: Path, inventory: bytes, *, tracked: set[str] | None = None) -> dict:
    """Capture exact test-binary bytes and direct tracked dep-info input bytes."""
    data, inspected = ci_validation_receipt.inventory_details(inventory)
    return _observe_validated(root, data, inspected, tracked=tracked)


def _observe_validated(root: Path, data: dict, inspected: dict, *,
                       tracked: set[str] | None = None) -> dict:
    """Use the strict decode from this phase; always observe current file bytes."""
    root = root.resolve()
    meta = data["rust-build-meta"]
    roots = []
    for key in ("target-directory", "build-directory"):
        value = meta.get(key)
        if isinstance(value, str) and Path(value).is_absolute():
            roots.append(Path(value).resolve())
    if tracked is None:
        tracked = tracked_names(root)
    elif not isinstance(tracked, set) or any(not isinstance(path, str) for path in tracked):
        raise ValueError("preloaded tracked paths must be a set of Git path strings")
    selected_counts = Counter(case["binary_id"] for case in inspected["selected"])
    ignored_counts = Counter(case["binary_id"] for case in inspected["ignored"])
    suites = {}
    for binary_id in inspected["suite_ids"]:
        suite = data["rust-suites"][binary_id]
        row = {"package": suite["package-name"], "kind": suite["kind"],
               "binary_name": suite["binary-name"],
               "selected_cases": selected_counts[binary_id],
               "ignored_cases": ignored_counts[binary_id]}
        value = suite.get("binary-path")
        try:
            if not isinstance(value, str) or not Path(value).is_absolute():
                raise ValueError("native binary path is missing")
            binary = Path(value)
            if (binary.is_symlink() or not binary.is_file()
                    or not any(binary.resolve().is_relative_to(directory) for directory in roots)):
                raise ValueError("native binary is outside the reported build directories or not regular")
            dep = binary.with_suffix(".d") if binary.suffix.lower() == ".exe" else Path(str(binary) + ".d")
            row.update(status="observed", binary_sha256=file_digest(binary),
                       binary_bytes=binary.stat().st_size, direct_inputs=direct_inputs(root, dep, tracked))
        except (OSError, UnicodeError, ValueError) as error:
            row.update(status="unavailable", reason=str(error).splitlines()[0],
                       direct_inputs={"status": "unavailable", "tracked_inputs": {}})
        suites[binary_id] = row
    return {"schema": SCHEMA, "scope": "direct-compiler-input-observation",
            "suites": suites, "required_check_authority": False,
            "reuse": {"admissible": False},
            "unqualified": ["transitive-library-inputs", "runtime-source-and-resource-readers",
                            "external-and-generated-input-bytes", "effective-environment-values",
                            "authenticated-origin"]}


def validated_direct_inputs(row):
    """Validate a suite independently, even when another receipt has no compiler observations."""
    direct = row.get("direct_inputs")
    if not isinstance(direct, dict):
        raise ValueError("invalid compiler direct_inputs record")
    tracked = direct.get("tracked_inputs")
    # Count-only historical records still require actual digests.
    if not isinstance(tracked, dict) or any(
            not isinstance(path, str) or "\0" in path
            or any(part in ("", ".", "..") for part in path.split("/"))
            or not isinstance(digest, str) or re.fullmatch(r"[0-9a-f]{64}", digest) is None
            for path, digest in tracked.items()):
        raise ValueError("invalid tracked compiler input mapping")
    suite_status, direct_status = row.get("status"), direct.get("status")
    if (suite_status not in ("observed", "unavailable")
            or direct_status not in ("observed", "unavailable")
            or (suite_status == "unavailable" and direct_status != "unavailable")
            or (direct_status == "unavailable" and tracked)):
        raise ValueError("compiler input observation status or mapping differs")
    if direct_status == "observed" or "unavailable_tracked_paths" in direct:
        unavailable_input_paths(direct)
    return tracked


def compare_direct_inputs(earlier: dict, later: dict, changed_paths: list[str]) -> dict:
    if earlier.get("schema") != SCHEMA or later.get("schema") != SCHEMA:
        raise ValueError("unsupported compiler input observation")
    changed = set(changed_paths)
    old, new = earlier["suites"], later["suites"]
    matching_paths = {}
    changed_binaries, changed_inputs, unavailable = [], [], []
    for key in sorted(set(old) | set(new)):
        a, b = old.get(key), new.get(key)
        inputs = set()
        for row in (a, b):
            if row is None:
                continue
            tracked = validated_direct_inputs(row)
            if row["direct_inputs"]["status"] == "observed":
                inputs.update(tracked)
        if changed & inputs:
            matching_paths[key] = sorted(changed & inputs)
        if a is None or b is None or a["status"] != "observed" or b["status"] != "observed":
            unavailable.append(key)
            continue
        if a["binary_sha256"] != b["binary_sha256"]:
            changed_binaries.append(key)
        if a["direct_inputs"]["status"] != "observed" or b["direct_inputs"]["status"] != "observed":
            unavailable.append(key)
            continue
        old_direct, new_direct = a["direct_inputs"], b["direct_inputs"]
        old_paths = unavailable_input_paths(old_direct)
        new_paths = unavailable_input_paths(new_direct)
        if old_direct["unavailable_tracked_count"] or new_direct["unavailable_tracked_count"]:
            unavailable.append(key)
        path_key = "unavailable_tracked_paths"
        if ({k: v for k, v in old_direct.items() if k != path_key}
                != {k: v for k, v in new_direct.items() if k != path_key}
                or (path_key in old_direct and path_key in new_direct and old_paths != new_paths)):
            changed_inputs.append(key)
    return {"observed_changed_path_matches": matching_paths,
            "changed_binary_bytes": changed_binaries, "changed_direct_input_observations": changed_inputs,
            "unavailable_suites": unavailable,
            "unmatched_changed_paths": sorted(changed - {p for paths in matching_paths.values() for p in paths}),
            "reuse": {"admissible": False}, "absence_is_not_independence": True}
