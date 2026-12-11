#!/usr/bin/env python3
"""Reconcile one ordinary Nextest inventory and execution report.

This proves coverage only within the supplied invocation's native inventory.
The caller owns matching discovery/run arguments, fresh files and native exit
capture. This module asserts neither source-input identity nor result reuse.
The reviewed format is Nextest 0.9.149: benchmark cases, setup scripts, running
ignored tests, and successful retries are deliberately outside this contract.
"""

import argparse
from collections.abc import Iterable
from contextlib import suppress
import errno
import hashlib
import json
import os
from pathlib import Path
import re
import sys
import tempfile
import xml.etree.ElementTree as ET

SCHEMA = "keld.ci-validation-outcomes/v1"
TARGET_INVENTORY_SCHEMA = "keld.nextest-target-inventory/v1"
TARGET_INVENTORY_NEXTTEST_VERSION = "0.9.149"
TARGET_INVENTORY_PROFILE = "ci"
TARGET_INVENTORY_PLATFORMS = ("ubuntu-latest", "macos-latest", "windows-latest")


def unique_json_members(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON member {key!r}")
        result[key] = value
    return result


def _constant(value):
    raise ValueError(f"non-finite JSON number {value}")


def _inventory_json(data):
    try:
        if isinstance(data, dict):
            # Also reject non-JSON numeric values supplied through the Python API.
            data = json.dumps(data, allow_nan=False)
        if isinstance(data, bytes):
            data = data.decode("utf-8", "strict")
        if not isinstance(data, str):
            raise ValueError("inventory must be native JSON text, bytes or an object")
        result = json.loads(data, object_pairs_hook=unique_json_members, parse_constant=_constant)
    except RecursionError as error:
        raise ValueError("inventory JSON nesting exceeds supported limit") from error
    if not isinstance(result, dict):
        raise ValueError("inventory root must be an object")
    return result


def _identifier(value, label):
    if (not isinstance(value, str) or not value
            or any(ord(char) < 32 or ord(char) == 127 or 0xD800 <= ord(char) <= 0xDFFF
                   for char in value)):
        raise ValueError(f"invalid {label}")
    return value


def _integer(value, label):
    if type(value) is not int or value < 0:
        raise ValueError(f"invalid {label}")
    return value


def _record(binary, name, reason=None):
    result = {"binary_id": binary, "test_name": name}
    if reason is not None:
        result["reason"] = reason
    return result


def _ids(records):
    return {(row["binary_id"], row["test_name"]) for row in records}


def inspect_inventory(data):
    """Validate raw Nextest JSON and return sorted, JSON-serializable case groups.

    Listed suites and binary-filtered, undiscovered suites are supported.
    Only ordinary non-ignored test execution can produce passed outcomes.
    Use raw text/bytes at ingestion so duplicate JSON keys remain detectable.
    """
    return inventory_details(data)[1]


def inventory_details(data):
    """Return the strictly decoded native document and its validated groups.

    A caller that needs suite metadata as well as case identities must not
    decode the same document a second time with a less strict JSON parser.
    """
    data = _inventory_json(data)
    return data, _inspect_inventory(data)


def target_inventory_record(data, *, package, target, platform, nextest_version):
    """Return the canonical full-target identities and ignored dispositions.

    `filter-match` is deliberately excluded: a filtered execution still carries
    the complete native case inventory, while its selected subset is a separate
    execution contract. Keep this record in preflight evidence so its digest is
    independently inspectable rather than retaining only aggregate counts.
    """
    raw = _inventory_json(data)
    if (not isinstance(package, str) or not package
            or not isinstance(target, dict) or set(target) != {"kind", "name"}
            or target["kind"] not in ("lib", "test")
            or not isinstance(target["name"], str) or not target["name"]
            or platform not in TARGET_INVENTORY_PLATFORMS
            or nextest_version != TARGET_INVENTORY_NEXTTEST_VERSION):
        raise ValueError("invalid reviewed target inventory identity")
    suites = raw.get("rust-suites")
    if not isinstance(suites, dict):
        raise ValueError("missing target inventory suites")
    matched = []
    cases = []
    for binary_id, suite in suites.items():
        if (not isinstance(suite, dict) or suite.get("binary-id") != binary_id
                or not isinstance(suite.get("testcases"), dict)):
            raise ValueError("malformed target inventory suite")
        if (suite.get("package-name"), suite.get("kind"), suite.get("binary-name")) != (
                package, target["kind"], target["name"]):
            continue
        if suite.get("status") != "listed":
            raise ValueError("reviewed target suite is not fully listed")
        matched.append({"binary_id": binary_id, "binary_name": suite["binary-name"],
                        "kind": suite["kind"], "package_name": suite["package-name"]})
        for test_name, case in suite["testcases"].items():
            _identifier(test_name, "target test name")
            if (not isinstance(case, dict) or case.get("kind") != "test"
                    or type(case.get("ignored")) is not bool):
                raise ValueError("malformed reviewed target test case")
            cases.append({"binary_id": binary_id, "test_name": test_name,
                          "disposition": "ignored" if case["ignored"] else "selected"})
    if len(matched) != 1 or len(suites) != 1 or not cases:
        raise ValueError("reviewed target inventory must contain exactly one nonempty suite")
    matched.sort(key=lambda row: row["binary_id"])
    cases.sort(key=lambda row: (row["binary_id"], row["test_name"]))
    record = {"schema": TARGET_INVENTORY_SCHEMA, "nextest_version": nextest_version,
              "profile": TARGET_INVENTORY_PROFILE, "platform": platform,
              "package": package, "target": dict(target), "suites": matched, "cases": cases}
    return record


def target_inventory(data, *, package, target, platform, nextest_version):
    """Return the canonical full-target case count and SHA-256 digest."""
    summary, _ = target_inventory_details(data, package=package, target=target,
                                          platform=platform, nextest_version=nextest_version)
    return summary


def target_inventory_details(data, *, package, target, platform, nextest_version):
    """Return the digest summary and full canonical evidence record."""
    record = target_inventory_record(data, package=package, target=target,
                                     platform=platform, nextest_version=nextest_version)
    encoded = json.dumps(record, sort_keys=True, separators=(",", ":"), ensure_ascii=True,
                         allow_nan=False).encode("ascii")
    return ({"case_count": len(record["cases"]),
             "sha256": hashlib.sha256(encoded).hexdigest()}, record)


def _inspect_inventory(data):
    if not isinstance(data.get("rust-build-meta"), dict):
        raise ValueError("missing or invalid rust-build-meta")
    suites = data.get("rust-suites")
    if not isinstance(suites, dict):
        raise ValueError("missing or invalid rust-suites")
    total = _integer(data.get("test-count"), "native test-count")
    result = {"selected": [], "ignored": [], "filtered": [], "suite_ids": [],
              "undiscovered_suites": []}
    observed = 0
    for binary, suite in sorted(suites.items()):
        _identifier(binary, "suite identity")
        if not isinstance(suite, dict) or suite.get("binary-id") != binary:
            raise ValueError(f"suite key and binary-id disagree: {binary!r}")
        for field in ("binary-name", "package-name", "kind"):
            _identifier(suite.get(field), f"{binary} {field}")
        cases = suite.get("testcases")
        if not isinstance(cases, dict):
            raise ValueError(f"invalid testcases for {binary!r}")
        result["suite_ids"].append(binary)
        if suite.get("status") == "skipped" and not cases:
            # Nextest omits case discovery for a binary excluded by its filter.
            # Its unknown case count is not zero discovered/passed tests.
            result["undiscovered_suites"].append({"binary_id": binary, "status": "skipped"})
            continue
        if suite.get("status") != "listed":
            raise ValueError(f"unsupported suite state for {binary!r}")
        for name, case in sorted(cases.items()):
            _identifier(name, "test name")
            if (not isinstance(case, dict) or type(case.get("ignored")) is not bool
                    or case.get("kind") != "test"):
                raise ValueError(f"unsupported test case {binary!r}/{name!r}")
            match = case.get("filter-match")
            if not isinstance(match, dict):
                raise ValueError("missing filter-match")
            if match.get("status") == "matches" and set(match) == {"status"}:
                if case["ignored"]:
                    raise ValueError("executing ignored tests is outside the ordinary receipt contract")
                result["selected"].append(_record(binary, name))
            elif match.get("status") == "mismatch" and set(match) == {"status", "reason"}:
                reason = _identifier(match["reason"], "filter mismatch reason")
                if case["ignored"]:
                    if reason != "ignored":
                        raise ValueError("unsupported run-ignored selection")
                    result["ignored"].append(_record(binary, name, reason))
                else:
                    if reason == "ignored":
                        raise ValueError("run-ignored only is outside the ordinary receipt contract")
                    result["filtered"].append(_record(binary, name, reason))
            else:
                raise ValueError(f"unsupported or ambiguous filter-match for {binary!r}/{name!r}")
            observed += 1
    if observed != total:
        raise ValueError(f"native test-count mismatch: declared {total}, discovered {observed}")
    result["discovered_count"] = observed
    return result


class _PlainXml(ET.TreeBuilder):
    def doctype(self, name, pubid, system):
        raise ValueError("JUnit document types are unsupported")


def _attributes(element, allowed):
    if set(element.attrib) - allowed:
        raise ValueError(f"unsupported {element.tag} attributes")


def _counter(element, key, default=None):
    value = element.get(key)
    if value is None and default is not None:
        return default
    if not isinstance(value, str) or re.fullmatch(r"0|[1-9][0-9]*", value, flags=re.ASCII) is None:
        raise ValueError(f"invalid or missing {element.tag} {key} counter")
    return int(value)


def _counters(element, count, skipped):
    for key, actual, default in (("tests", count, None), ("skipped", skipped, 0),
                                 ("failures", 0, None), ("errors", 0, None), ("disabled", 0, 0)):
        if _counter(element, key, default) != actual:
            raise ValueError(f"{element.tag} {key} counter mismatch")


def _structural_text(element):
    if element.text and element.text.strip():
        raise ValueError(f"unexpected text inside {element.tag}")
    if any(child.tail and child.tail.strip() for child in element):
        raise ValueError(f"unexpected child tail inside {element.tag}")


def _junit(junit_text, inventory):
    if isinstance(junit_text, bytes):
        junit_text = junit_text.decode("utf-8", "strict")
    if not isinstance(junit_text, str):
        raise ValueError("JUnit must be UTF-8 text or bytes")
    try:
        root = ET.fromstring(junit_text, parser=ET.XMLParser(target=_PlainXml()))
    except ET.ParseError as error:
        raise ValueError(f"malformed JUnit: {error}") from error
    if root.tag != "testsuites":
        raise ValueError("JUnit root must be unnamespaced testsuites")
    counters = {"tests", "skipped", "failures", "errors", "disabled"}
    _attributes(root, counters | {"name", "uuid", "timestamp", "time"})
    _structural_text(root)
    expected = _ids(inventory["selected"])
    omitted = _ids(inventory["ignored"]) | _ids(inventory["filtered"])
    known = expected | omitted
    known_suites = set(inventory["suite_ids"])
    seen, suites, passed, skipped = set(), set(), set(), set()
    for suite in root:
        if suite.tag != "testsuite":
            raise ValueError("JUnit contains a non-suite root child")
        _attributes(suite, counters | {"name", "timestamp", "time"})
        _structural_text(suite)
        binary = _identifier(suite.get("name"), "JUnit suite name")
        if binary in suites or binary not in known_suites:
            raise ValueError(f"duplicate or uninventoried JUnit suite {binary!r}")
        suites.add(binary)
        suite_count = suite_skipped = 0
        for case in suite:
            if case.tag != "testcase":
                raise ValueError("JUnit suite contains a non-testcase child")
            _attributes(case, {"name", "classname", "timestamp", "time"})
            _structural_text(case)
            name = _identifier(case.get("name"), "JUnit test name")
            if case.get("classname") != binary:
                raise ValueError("JUnit classname disagrees with suite identity")
            identity = (binary, name)
            if identity in seen or identity not in known:
                raise ValueError(f"duplicate or extra JUnit case {identity!r}")
            seen.add(identity)
            tags = [child.tag for child in case]
            if len(tags) != len(set(tags)) or set(tags) - {"skipped", "system-out", "system-err"}:
                raise ValueError(f"failed, flaky or unsupported outcome for {identity!r}")
            for child in case:
                if len(child):
                    raise ValueError("nested JUnit outcome content is unsupported")
                _attributes(child, {"message", "type"} if child.tag == "skipped" else set())
            if "skipped" in tags:
                if identity in expected:
                    raise ValueError(f"selected case was skipped: {identity!r}")
                skipped.add(identity)
                suite_skipped += 1
            else:
                if identity not in expected:
                    raise ValueError(f"unselected case was executed: {identity!r}")
                passed.add(identity)
            suite_count += 1
        _counters(suite, suite_count, suite_skipped)
    _counters(root, len(seen), len(skipped))
    if passed != expected:
        raise ValueError(f"missing selected outcomes: {sorted(expected - passed)!r}")
    return passed, skipped


def reconcile(inventory, junit_text, exit_code, allow_empty=False):
    """Return complete successful outcomes or raise ValueError.

    `inventory` is raw native JSON text/bytes or its decoded object, not the
    normalized return value of inspect_inventory. A native failure is always
    rejected, even when its report looks successful. No historical evidence is
    accepted and no compatibility/reuse claim is made.
    """
    return reconcile_details(inventory, junit_text, exit_code, allow_empty)[2]


def reconcile_details(inventory, junit_text, exit_code, allow_empty=False):
    """Validate raw reports once; return decoded inventory, groups and outcomes.

    Every call independently validates the original native reports. This is
    not a cache of a prior verification, or an acceptance path for normalized
    groups supplied by an external caller.
    """
    if type(exit_code) is not int or exit_code != 0:
        raise ValueError(f"native Nextest execution did not succeed: exit_code={exit_code!r}")
    if type(allow_empty) is not bool:
        raise ValueError("allow_empty must be a boolean")
    data, inventory = inventory_details(inventory)
    if not inventory["selected"] and not allow_empty:
        raise ValueError("no selected tests; a valid empty invocation requires explicit allow_empty")
    passed, skipped = _junit(junit_text, inventory)
    result = {
        "schema": SCHEMA, "complete": True, "scope": "one-nextest-invocation",
        "native_exit_code": exit_code,
        "counts": {
            "discovered": inventory["discovered_count"], "selected": len(inventory["selected"]),
            "passed": len(passed), "ignored": len(inventory["ignored"]),
            "filtered": len(inventory["filtered"]), "reported_skipped": len(skipped),
        },
        "passed": [_record(*identity) for identity in sorted(passed)],
        "ignored": inventory["ignored"], "filtered": inventory["filtered"],
        "undiscovered_suites": inventory["undiscovered_suites"],
        "reported_skipped": [_record(*identity) for identity in sorted(skipped)],
    }
    return data, inventory, result



def _try_exclusive_rename(source: Path, destination: Path) -> bool:
    """Return false only when the native no-replace move is unavailable."""
    linux = sys.platform.startswith("linux")
    if not linux and sys.platform != "darwin":
        return False
    try:
        import ctypes
    except ImportError:
        return False
    libc = ctypes.CDLL(None, use_errno=True)
    old, new = os.fsencode(source), os.fsencode(destination)
    # ctypes strings otherwise silently stop at an embedded NUL.
    if b"\0" in old or b"\0" in new:
        raise ValueError("embedded null byte")
    if linux:
        rename = getattr(libc, "renameat2", None)
        if rename is None:
            return False
        rename.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint]
        args = (-100, old, -100, new, 1)  # AT_FDCWD, RENAME_NOREPLACE
    else:
        rename = getattr(libc, "renamex_np", None)
        if rename is None:
            return False
        rename.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_uint]
        args = (old, new, 0x00000004)  # RENAME_EXCL
    rename.restype = ctypes.c_int
    if rename(*args) == 0:
        return True
    code = ctypes.get_errno() or errno.EIO
    # Linux also reports unsupported flags as EINVAL. The sole flag is valid
    # here and the caller supplies a freshly staged file on the same volume.
    if code in {errno.ENOSYS, errno.ENOTSUP, errno.EOPNOTSUPP} or (linux and code == errno.EINVAL):
        return False
    raise OSError(code, os.strerror(code), source, None, destination)


def _publish_closed_file(staged: Path, path: Path) -> None:
    if os.name == "nt":
        # Windows os.rename already refuses an existing destination.
        os.rename(staged, path)
    elif not _try_exclusive_rename(staged, path):
        # Older kernels and other POSIX filesystems can still publish with
        # a hard link. If the volume supports neither, propagate failure.
        os.link(staged, path)


def write_text_no_replace(path: Path, chunks: Iterable[str]) -> None:
    """Publish a closed UTF-8 record without replacing earlier evidence."""
    sibling = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", newline="\n",
                                         dir=path.parent, prefix=".ci-json-", delete=False) as stream:
            sibling = Path(stream.name)
            stream.writelines(chunks)
        _publish_closed_file(sibling, path)
    finally:
        if sibling is not None:
            with suppress(OSError):
                sibling.unlink()


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    verify = commands.add_parser("verify", help="verify one native inventory and result")
    verify.add_argument("--inventory", type=Path, required=True)
    verify.add_argument("--junit", type=Path, required=True)
    verify.add_argument("--exit-code", type=int, required=True)
    verify.add_argument("--output", type=Path, required=True)
    verify.add_argument("--allow-empty", action="store_true")
    args = parser.parse_args(argv)
    try:
        result = reconcile(args.inventory.read_bytes(), args.junit.read_bytes(), args.exit_code, args.allow_empty)
        # Retain the standalone command's exclusive create mode and umask;
        # expose the final path only after the staged report has closed.
        with tempfile.TemporaryDirectory(prefix=".ci-json-", dir=args.output.parent) as temporary:
            staged = Path(temporary) / "outcome.json"
            with staged.open("x", encoding="utf-8", newline="\n") as output:
                output.write(json.dumps(result, indent=2, sort_keys=True) + "\n")
            _publish_closed_file(staged, args.output)
        print(json.dumps({"schema": SCHEMA, "counts": result["counts"]}, sort_keys=True))
        return 0
    except (OSError, ValueError, TypeError, UnicodeError) as error:
        print(f"ci-validation-receipt: {error}; refusing incomplete success evidence", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
