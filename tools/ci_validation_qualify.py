"""Compare fresh ordinary native package/target evidence.

This qualification tool never admits historical results or changes CI routing.
Retained reports are observations, not authenticated execution origins. Exact
target parity is necessary but insufficient for excluding other targets.

#### Proposed T4 production admission for KEL-313 and GH-1627

Pending independent approval. This proposal grants no authority. Limit the first decision to the two
macOS arm64 keld-ipc echo_unicode cases. Keep all other cases and live checks fresh.

1. Run a verifier from the approved protected base in a separate job. Resolve the current base, source,
   ordered preview parents, tree and workflow from provider records and Git. Invalidate on any change.
2. Require the latest successful original attempt. Reject inherited jobs even when attempt labels match.
   The provider job must start at or after the attempt start and finish at or after its own start.
   Timing is a rejection check only. Candidate logs cannot prove the origin of a result.
3. Require an isolated trusted executor to observe process exit and exact case outcomes and attest their
   digest outside the candidate process. Bind the issuer, repository, workflow revision, job, attempt,
   tested commit and tree, inventory, and original report digest. Reject missing or unverifiable bindings.
4. Recompute complete source, transitive dependency, feature, build script, generated input, native library,
   toolchain, binary, platform and runtime environment identities. Unknown inputs require fresh execution.
5. Before scheduling and at final aggregation, require the same current candidate and approved policy.
   Invalidate on supersession, failure, cancellation, changed membership or stale evidence. Preserve the
   original execution identity and reconcile the disjoint fresh and reused sets against the full inventory.
   Disabling the policy restores full execution. No candidate edit can enable the policy for itself.
"""

import argparse
import base64
from datetime import datetime, timezone
import hashlib
import io
import json
from pathlib import Path, PurePosixPath, PureWindowsPath
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
import zipfile

import ci_validation_execute as execution
import ci_validation_build_inputs as build_inputs
import ci_validation_plan as planner
import ci_validation_receipt as outcomes
import ci_validation_run as native


SCHEMA = "keld.ci-validation-qualification/v1"
CONTEXT_FIELDS = ("platform", "nextest", "rustc", "python", "profile", "adapter_sha256")
BUILD_PLATFORM_FIELDS = ("platforms", "target-platform", "target-platforms")
FRESH_LOG_PREFIX = "KELD_TIA_FRESH_COMPARISON_V1"
FRESH_LOG_CHUNK = 8192
FRESH_LOG_LIMIT = 8 * 1024 * 1024
FRESH_LOG_LINE_LIMIT = 16384  # Encoded chunk plus timestamp and record fields.
FRESH_FILES = ("qualification.json", *(
    f"{side}/{name}" for side in ("full", "target")
    for name in ("receipt.json", "invocation.json", "inventory.json", "junit.xml",
                 "reporting.toml", "build-inputs.json")))


def fresh_log_label(test_target):
    return "lib" if test_target is None else "test:" + test_target


class _JUnitMetadata:
    """Accept only the metadata produced by successful Nextest comparisons."""

    counts = {"name", "tests", "errors", "failures", "skipped"}
    attributes = {
        "testsuites": counts | {"time", "timestamp", "uuid"},
        "testsuite": counts,
        "testcase": {"name", "classname", "time", "timestamp"},
    }

    def reject(self, *_):
        raise ValueError("fresh comparison JUnit contains non-metadata content")

    comment = pi = doctype = start_ns = reject

    def start(self, tag, attrs):
        if tag not in self.attributes or not attrs.keys() <= self.attributes[tag]:
            self.reject()

    def data(self, text):
        if text.strip():
            self.reject()


def emit_fresh_evidence(directory, package, test_target):
    """Retain exact successful comparison files in ordinary hosted job logs.

    This separate transport is not a required-check receipt or authenticated
    origin. Never collect arbitrary directories, binaries, or environment data.
    The native reporting configuration excludes success and failure output.
    """
    directory = directory.resolve()
    archive = io.BytesIO()
    total = 0
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as bundle:
        for name in FRESH_FILES:
            path = directory / name
            if not path.is_file() or path.resolve() != path:
                raise ValueError("fresh comparison evidence file missing: " + name)
            with path.open("rb") as source:
                raw = source.read(FRESH_LOG_LIMIT - total + 1)
            total += len(raw)
            if total > FRESH_LOG_LIMIT:
                raise ValueError("fresh comparison evidence exceeds retention bound")
            if name.endswith("/junit.xml"):
                # Hosted logs can be public. Retain test metadata, never captured
                # test output (including unexpected XML text or attachments).
                try:
                    ET.fromstring(raw, parser=ET.XMLParser(target=_JUnitMetadata()))
                except ET.ParseError as error:
                    raise ValueError("malformed fresh comparison JUnit evidence") from error
            bundle.writestr(name, raw)
    raw = archive.getvalue()
    if len(raw) > FRESH_LOG_LIMIT:
        raise ValueError("fresh comparison archive exceeds retention bound")
    encoded = base64.b64encode(raw).decode("ascii")
    digest = hashlib.sha256(raw).hexdigest()
    count = (len(encoded) + FRESH_LOG_CHUNK - 1) // FRESH_LOG_CHUNK
    label = fresh_log_label(test_target)
    for index, start in enumerate(range(0, len(encoded), FRESH_LOG_CHUNK), 1):
        print(f"{FRESH_LOG_PREFIX} {package} {label} {index}/{count} {digest} "
              f"{encoded[start:start + FRESH_LOG_CHUNK]}", flush=True)


def recover_fresh_evidence(root, log, package, test_target, output):
    """Recover exact bytes from one downloaded job log, without admitting them."""
    prefix = f"{FRESH_LOG_PREFIX} {package} {fresh_log_label(test_target)} "
    parts = {}
    expected = None
    max_chunks = (4 * ((FRESH_LOG_LIMIT + 2) // 3) + FRESH_LOG_CHUNK - 1) // FRESH_LOG_CHUNK
    with log.open(encoding="utf-8", errors="strict") as source:
        while line := source.readline(FRESH_LOG_LINE_LIMIT):
            if len(line) == FRESH_LOG_LINE_LIMIT and not line.endswith("\n"):
                if prefix in line:
                    raise ValueError("oversized fresh comparison log record")
                # Drain unrelated output without treating its tail as another record.
                while line and not line.endswith("\n"):
                    line = source.readline(FRESH_LOG_LINE_LIMIT)
                continue
            if prefix not in line:
                continue
            fields = line.split(prefix, 1)[1].strip().split()
            if len(fields) != 3:
                raise ValueError("malformed fresh comparison log record")
            position, digest, chunk = fields
            match = re.fullmatch(r"(\d+)/(\d+)", position)
            if (match is None or re.fullmatch(r"[0-9a-f]{64}", digest) is None
                    or not chunk or len(chunk) > FRESH_LOG_CHUNK):
                raise ValueError("malformed fresh comparison log record")
            index, count = map(int, match.groups())
            if (not 1 <= index <= count <= max_chunks or index in parts
                    or (expected is not None and expected != (count, digest))):
                raise ValueError("inconsistent fresh comparison log record")
            expected = count, digest
            parts[index] = chunk
    if expected is None or set(parts) != set(range(1, expected[0] + 1)):
        raise ValueError("incomplete fresh comparison log evidence")
    raw = base64.b64decode("".join(parts[index] for index in range(1, expected[0] + 1)),
                           validate=True)
    if len(raw) > FRESH_LOG_LIMIT or hashlib.sha256(raw).hexdigest() != expected[1]:
        raise ValueError("fresh comparison archive digest mismatch")
    with zipfile.ZipFile(io.BytesIO(raw)) as bundle:
        entries = bundle.infolist()
        if (len(entries) != len(FRESH_FILES)
                or {entry.filename for entry in entries} != set(FRESH_FILES)
                or any(entry.is_dir() or entry.compress_type != zipfile.ZIP_DEFLATED
                       or entry.flag_bits & 1 for entry in entries)
                or sum(entry.file_size for entry in entries) > FRESH_LOG_LIMIT):
            raise ValueError("unexpected fresh comparison archive contents")
        files = {name: bundle.read(name) for name in FRESH_FILES}
    report = outcomes._inventory_json(files["qualification.json"])
    target = {"kind": "lib", "name": "*"} if test_target is None else {
        "kind": "test", "name": test_target}
    if (report["role"] != "fresh-target-parity" or report["matched"] is not True
            or report["scope"]["package"] != package or report["scope"]["target"] != target
            or report["required_check_authority"] is not False
            or report["reuse"]["admissible"] is not False):
        raise ValueError("fresh comparison archive scope differs from requested observation")
    destination = native.allocate_output(root, output)
    for name, raw in files.items():
        path = destination / name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as target:
            target.write(raw)
    return destination


def read_json(path):
    return outcomes._inventory_json(path.read_bytes())


def selection(invocation):
    """Extract only the supported unfiltered ordinary package/target forms."""
    run = invocation["run_command"]
    prefix = ["xvfb-run", "-a"] if run[:2] == ["xvfb-run", "-a"] else []
    offset = len(prefix)
    header = ["cargo", "nextest", "run", "--profile", "ci", "--tool-config-file"]
    if (run[offset:offset + len(header)] != header
            or not isinstance(run[offset + len(header)], str)
            or not run[offset + len(header)].startswith("keld-ci:")):
        raise ValueError("unsupported native command")
    # Scheduling is part of the recorded run, not the discovery selection.
    serial_options = ["--test-threads", "1", "--retries", "0", "--status-level", "pass"]
    serial = run[-len(serial_options) - 1:-1] == serial_options
    scheduling = serial_options if serial else []
    allow_empty = invocation["allow_empty"]
    archive = invocation.get("target_archive")
    if archive is not None:
        if (not isinstance(archive, dict)
                or set(archive) != {"path", "selection", "command", "sha256"}
                or archive["path"] != "target-archive.tar.zst"
                or not isinstance(archive["sha256"], str)
                or re.fullmatch(r"[0-9a-f]{64}", archive["sha256"]) is None
                or not isinstance(archive["selection"], list)):
            raise ValueError("native target archive identity is malformed")
        if allow_empty is not False:
            raise ValueError("reviewed target archive must refuse empty execution")
        args = archive["selection"]
        filter_index = args.index("-E") if "-E" in args else len(args)
        if filter_index < len(args) and filter_index + 2 != len(args):
            raise ValueError("native target archive has an unsupported filter")
        build_selection = args[:filter_index]
        run_filter = args[filter_index:]
        reporting = ["--profile", "ci", "--tool-config-file", run[offset + len(header)]]
        archive_path = archive["path"]
        archive_file = archive["command"][-1] if isinstance(archive["command"], list) else None
        path_type = PureWindowsPath if invocation["platform"]["os"] == "win32" else PurePosixPath
        if (not isinstance(archive_file, str) or path_type(archive_file).name != archive_path
                or not path_type(archive_file).is_absolute()):
            raise ValueError("native target archive path is not canonical")
        expected_archive = [*prefix, "cargo", "nextest", "archive", *reporting,
                            *build_selection, "--archive-file", archive_file]
        discovery_archive_options = []
        if "archive_discovery_extraction" in invocation:
            if (invocation["archive_discovery_extraction"] != "archive-discovery"
                    or invocation.get("build_input_observation") is not True):
                raise ValueError("unsupported archive discovery extraction")
            discovery_archive_options = ["--extract-to", str(path_type(archive_file).parent / "archive-discovery")]
        expected_list = [*prefix, "cargo", "nextest", "list", *reporting,
                         "--archive-file", archive_file, *discovery_archive_options,
                         *run_filter, "--message-format", "json"]
        expected_run = [*prefix, "cargo", "nextest", "run", *reporting,
                        "--archive-file", archive_file,
                        *run_filter, *scheduling, "--no-tests=fail"]
        if (archive["command"] != expected_archive
                or invocation["list_command"] != expected_list
                or run != expected_run):
            raise ValueError("native target archive, discovery and execution commands disagree")
    else:
        args = run[offset + len(header) + 1:]
        if type(allow_empty) is not bool or args[-1:] != ["--no-tests=" + ("pass" if allow_empty else "fail")]:
            raise ValueError("native no-tests policy disagrees")
        args = args[:-1]
        if serial:
            args = args[:-len(serial_options)]
        expected_list = [*prefix, "cargo", "nextest", "list", "--profile", "ci", "--tool-config-file",
                         run[offset + len(header)], *args, "--message-format", "json"]
        if invocation["list_command"] != expected_list:
            raise ValueError("native discovery and execution selections disagree")
    if "preparation" in invocation:
        preparation = invocation["preparation"]
        if (not isinstance(preparation, dict)
                or preparation.get("mode") != "fresh-build-once" or prefix or serial
                or invocation.get("build_input_observation") is not True
                or not native.build_once_selection(preparation["selection"])
                or len(args) != 4 or args[0] != "--cargo-metadata" or args[2] != "--binaries-metadata"):
            raise ValueError("unsupported fresh preparation selection")
        reporting = run[offset + 3:offset + len(header) + 1]
        expected_build = ["cargo", "nextest", "list", *reporting, *preparation["selection"],
                          "--cargo-metadata", args[1], "--list-type", "binaries-only",
                          "--message-format", "json"]
        if (preparation["build_command"] != expected_build
                or preparation["metadata_command"] !=
                ["cargo", "metadata", "--locked", "--all-features", "--format-version", "1"]):
            raise ValueError("fresh build preparation command differs")
        args = preparation["selection"]
    locked = args[:1] == ["--locked"]
    if locked:
        args = args[1:]
    if len(args) < 2 or args[0] != "-p" or not planner.IDENTIFIER.fullmatch(args[1]):
        raise ValueError("qualification requires one ordinary package")
    package, tail = args[1], args[2:]
    if not tail:
        target = {"kind": "all", "name": "*"}
        selection_tail = []
    elif tail[:1] == ["-E"]:
        target = {"kind": "all", "name": "*"}
        selection_tail = tail
    elif tail[:1] == ["--lib"]:
        target = {"kind": "lib", "name": "*"}
        selection_tail = tail[1:]
    elif len(tail) >= 2 and tail[0] == "--test" and planner.IDENTIFIER.fullmatch(tail[1]):
        target = {"kind": "test", "name": tail[1]}
        selection_tail = tail[2:]
    else:
        raise ValueError("unsupported target qualification selection")
    test_cases = None
    omitted_binary = False
    if selection_tail:
        if len(selection_tail) != 2 or selection_tail[0] != "-E":
            raise ValueError("unsupported target test filter")
        expression = selection_tail[1]
        if not isinstance(expression, str):
            raise ValueError("unsupported target test filter")
        suffix = " & !binary(=no_flag_macos)"
        if expression.endswith(suffix):
            omitted_binary = True
            expression = expression[:-len(suffix)]
        elif expression == "!binary(=no_flag_macos)":
            omitted_binary = True
            expression = ""
        if omitted_binary and not (
                package == "keld-host" and invocation["platform"].get("os") == "darwin"):
            raise ValueError("macOS GUI binary exclusion is not owned by this target")
        if expression:
            if not expression.startswith("(") or not expression.endswith(")"):
                raise ValueError("test filter is not the reviewed exact-case form")
            inner = expression[1:-1]
            names = re.findall(r"test\(=([A-Za-z0-9_]+(?:::[A-Za-z0-9_]+)*)\)", inner)
            expected = "(" + " | ".join(f"test(={name})" for name in names) + ")"
            if not names or expected != expression:
                raise ValueError("test filter is not the reviewed exact-case form")
            test_cases = planner._test_cases(names)
    required_test_cases = invocation.get("required_test_cases", [])
    if (not isinstance(required_test_cases, list)
            or required_test_cases != sorted(set(required_test_cases))
            or any(not isinstance(name, str) or not name for name in required_test_cases)):
        raise ValueError("required reader test identities are not canonical")
    reviewed = invocation.get("reviewed_target_inventory")
    if archive is None and (reviewed is not None or required_test_cases):
        raise ValueError("reviewed target or required reader qualification requires a fresh target archive")
    if test_cases is not None and reviewed is None:
        raise ValueError("narrowed target receipt has no complete reviewed inventory contract")
    if reviewed is not None:
        fields = {"package", "target", "platform", "baseline", "family_test_cases",
                  "family_ignored_test_cases", "target_ignored_test_cases"}
        if not isinstance(reviewed, dict) or set(reviewed) != fields:
            raise ValueError("reviewed target inventory contract is malformed")
        platform_label = execution.NATIVE_PLATFORMS.get(invocation["platform"].get("os"))
        baseline = reviewed["baseline"]
        if (reviewed["package"] != package
                or reviewed["platform"] != platform_label
                or not isinstance(reviewed["target"], dict)
                or set(reviewed["target"]) != {"kind", "name"}
                or reviewed["target"]["kind"] != target["kind"]
                or (target["kind"] != "lib" and reviewed["target"]["name"] != target["name"])
                or not isinstance(baseline, dict) or set(baseline) != {"case_count", "sha256"}
                or type(baseline["case_count"]) is not int or baseline["case_count"] <= 0
                or not isinstance(baseline["sha256"], str)
                or re.fullmatch(r"[0-9a-f]{64}", baseline["sha256"]) is None):
            raise ValueError("reviewed target inventory identity or digest disagrees with invocation")
        for key in ("family_test_cases", "family_ignored_test_cases", "target_ignored_test_cases"):
            values = reviewed[key]
            if (not isinstance(values, list) or values != sorted(set(values))
                    or any(not isinstance(name, str) or not name for name in values)):
                raise ValueError("reviewed target case identities are not canonical")
        family_cases = set(reviewed["family_test_cases"])
        family_ignored = set(reviewed["family_ignored_test_cases"])
        target_ignored = set(reviewed["target_ignored_test_cases"])
        if (not family_cases
                or (test_cases is not None and family_cases != set(test_cases))
                or not set(required_test_cases).issubset(family_cases - family_ignored)
                or not family_ignored.issubset(family_cases)
                or family_ignored != family_cases & target_ignored):
            raise ValueError("reviewed target family or reader disposition disagrees with invocation")
        if (test_cases is None and not required_test_cases
                and (len(family_cases) != baseline["case_count"]
                     or not target_ignored.issubset(family_cases))):
            raise ValueError("whole-target qualification requires complete family or reviewed reader cases")
        target = reviewed["target"]
    return {"package": package, "target": target, "locked": locked,
            "xvfb": bool(prefix), "serial": serial, "allow_empty": allow_empty,
            "test_cases": test_cases, "required_test_cases": required_test_cases,
            "reviewed_target_inventory": reviewed, "omitted_binary": omitted_binary}


def _compiler_input_mapping(compiler_inputs, field):
    value = compiler_inputs.get(field)
    if not isinstance(value, dict):
        raise ValueError(f"compiler input observation {field} must be an object")
    return value


def observation(root: Path, directory: Path, *, bind_invocation: bool = False):
    receipt_bytes = (directory / "receipt.json").read_bytes()
    receipt = outcomes._inventory_json(receipt_bytes)
    invocation = receipt["invocation"]
    identity = invocation["candidate"]
    if identity["dirty"] is not False:
        raise ValueError("qualification requires a clean recorded candidate")
    commit = planner._revision(root, identity["commit"])
    tree = planner._git(root, "rev-parse", commit + "^{tree}").decode().strip()
    if identity["committed_tree"] != tree:
        raise ValueError("recorded candidate tree disagrees with Git")
    scope = selection(invocation)
    omitted = ("keld-host", "no_flag_macos") if scope["omitted_binary"] else None
    reviewed = scope["reviewed_target_inventory"]
    verified, inventory, details = execution._completed_details_from_snapshot(
        directory, identity, receipt_bytes, allow_empty=scope["allow_empty"], omitted_binary=omitted,
        expected_test_cases=scope["test_cases"],
        expected_ignored_test_cases=(reviewed["family_ignored_test_cases"]
                                     if reviewed is not None and scope["test_cases"] is not None else None),
        expected_target_ignored_test_cases=(reviewed["target_ignored_test_cases"]
                                            if reviewed is not None and scope["test_cases"] is not None else None))
    package, target = scope["package"], scope["target"]
    if set(inventory) == {package}:
        package_inventory = inventory[package]
    elif (not inventory and scope["allow_empty"] and target["kind"] == "all"
          and omitted is None and reviewed is None and scope["test_cases"] is None
          and not scope["required_test_cases"]):
        # No native suite names the package here; the validated command supplies
        # the label for this advisory, explicitly empty whole-package comparison.
        package_inventory = {"suites": set(), "selected": set(), "ignored": set()}
    else:
        raise ValueError("package evidence differs from the invocation")
    # An intact hosted-ordinary observation still lacks its separate GUI run.
    # Verify the retained reports, but do not qualify an incomplete package.
    if omitted is not None:
        raise ValueError("separate macOS GUI observation is incomplete for package comparison; "
                         "ordinary retained reports verified; use complete native package evidence")
    if reviewed is None and target["kind"] != "all":
        suites = package_inventory["suites"]
        if len(suites) != 1 or not all(
                kind == target["kind"] and (target["name"] == "*" or name == target["name"])
                for _, kind, name in suites):
            raise ValueError("native suite identity differs from specific-target invocation")
    raw = details["inventory_document"]
    inspected = details["inventory"]
    selected_names = {row["test_name"] for row in inspected["selected"]}
    ignored_names = {row["test_name"] for row in inspected["ignored"]}
    filtered_names = {row["test_name"] for row in inspected["filtered"]}
    missing_required = set(scope["required_test_cases"]) - selected_names
    if missing_required:
        raise ValueError("required reader tests are not active in native inventory: "
                         + ", ".join(sorted(missing_required)))
    if reviewed is not None:
        observed = outcomes.target_inventory(
            raw, package=reviewed["package"], target=reviewed["target"],
            platform=reviewed["platform"], nextest_version=native.NEXTEST_VERSION)
        if observed != reviewed["baseline"]:
            raise ValueError("complete target inventory differs from reviewed baseline")
        if (not (set(reviewed["family_test_cases"]) - set(reviewed["family_ignored_test_cases"])).issubset(selected_names)
                or not set(reviewed["family_ignored_test_cases"]).issubset(ignored_names)
                or ignored_names != set(reviewed["target_ignored_test_cases"])
                or set(reviewed["family_test_cases"]) & filtered_names):
            raise ValueError("reviewed family or reader case disposition differs from native inventory")
    context = {key: invocation[key] for key in CONTEXT_FIELDS}
    context["build_platforms"] = {key: raw["rust-build-meta"].get(key)
                                  for key in BUILD_PLATFORM_FIELDS}
    compiler_inputs = None
    if invocation.get("build_input_observation") is True:
        compiler_inputs = outcomes._inventory_json(details["build_inputs"])
        reuse = _compiler_input_mapping(compiler_inputs, "reuse")
        compiler_suites = _compiler_input_mapping(compiler_inputs, "suites")
        if (compiler_inputs.get("schema") != build_inputs.SCHEMA
                or set(compiler_suites) != set(raw["rust-suites"])
                or reuse.get("admissible") is not False):
            raise ValueError("compiler input observations disagree with native suite membership")
        for key, row in compiler_suites.items():
            if (row["package"], row["kind"], row["binary_name"]) != (
                    raw["rust-suites"][key]["package-name"], raw["rust-suites"][key]["kind"],
                    raw["rust-suites"][key]["binary-name"]):
                raise ValueError("compiler input suite identity disagrees")
            build_inputs.validated_direct_inputs(row)
    result = {"receipt": verified, "candidate": identity, "scope": scope, "context": context,
              "inventory": package_inventory, "suites": raw["rust-suites"],
              "inventory_document": raw, "compiler_inputs": compiler_inputs}
    if bind_invocation:
        standalone = (directory / "invocation.json").read_bytes()
        if "".join(native.json_record_chunks(verified["invocation"])).encode("utf-8") != standalone:
            raise ValueError("standalone invocation differs from canonical receipt invocation")
        result["evidence_sha256"] = {
            "receipt": details["receipt_sha256"],
            "invocation": hashlib.sha256(standalone).hexdigest(),
        }
    return result


def suite_identity(suite):
    return tuple(suite.get(key) for key in ("package-id", "package-name", "binary-name", "kind",
                                            "build-platform"))


def target_parity(root: Path, full_dir: Path, target_dir: Path):
    return target_parity_observations(observation(root, full_dir), observation(root, target_dir))


def target_parity_observations(full, target):
    """Compare the exact in-memory observations from successful stock verification."""
    fscope, tscope = full["scope"], target["scope"]
    if fscope["target"]["kind"] != "all" or tscope["target"]["kind"] == "all":
        raise ValueError("expected full-package and specific-target observations")
    if (full["candidate"] != target["candidate"] or full["context"] != target["context"]
            or any(fscope[key] != tscope[key] for key in ("package", "locked", "xvfb", "serial"))):
        raise ValueError("fresh target and full package use different candidate or native context")
    expected = {binary for binary, suite in full["suites"].items()
                if suite["kind"] == tscope["target"]["kind"] and
                (tscope["target"]["kind"] == "lib" or suite["binary-name"] == tscope["target"]["name"])}
    if len(expected) != 1 or set(target["suites"]) != expected:
        raise ValueError("target suite membership differs from full package inventory")
    for binary in expected:
        if suite_identity(full["suites"][binary]) != suite_identity(target["suites"][binary]):
            raise ValueError("target binary identity differs")
    reviewed = tscope["reviewed_target_inventory"]
    if reviewed is not None:
        full_suite = full["inventory_document"]["rust-suites"][next(iter(expected))]
        full_target_document = dict(full["inventory_document"])
        full_target_document["rust-suites"] = {next(iter(expected)): full_suite}
        full_target_document["test-count"] = len(full_suite["testcases"])
        full_target_inventory = outcomes.target_inventory(
            full_target_document, package=reviewed["package"], target=reviewed["target"],
            platform=reviewed["platform"], nextest_version=native.NEXTEST_VERSION)
        target_inventory = outcomes.target_inventory(
            target["inventory_document"], package=reviewed["package"], target=reviewed["target"],
            platform=reviewed["platform"], nextest_version=native.NEXTEST_VERSION)
        if (full_target_inventory != reviewed["baseline"]
                or target_inventory != reviewed["baseline"]
                or full_target_inventory != target_inventory):
            raise ValueError("complete target inventory differs between full and narrowed receipts")
    for group in ("selected", "ignored"):
        projected = {case for case in full["inventory"][group]
                     if case[0] in expected
                     and (group == "ignored" or tscope["test_cases"] is None
                          or case[1] in tscope["test_cases"])}
        if projected != target["inventory"][group]:
            raise ValueError("target case identity differs: " + group)
    selected = len(target["inventory"]["selected"])
    total = len(full["inventory"]["selected"])
    if not selected:
        raise ValueError("empty target is not a positive qualification")
    result = {"schema": SCHEMA, "role": "fresh-target-parity", "matched": True,
            "candidate": full["candidate"], "scope": tscope, "suite_ids": sorted(expected),
            "counts": {"full_passed": total, "target_passed": selected,
                       "outside_target": total - selected,
                       "target_ignored": len(target["inventory"]["ignored"])},
            "seconds": {"full": full["receipt"]["seconds"], "target": target["receipt"]["seconds"]},
            "required_check_authority": False, "reuse": {"admissible": False},
            "limits": "Exact fresh target projection only; no proof of unaffected external readers, "
                      "feature equivalence or safe omission. Timing includes cache/order effects."}
    if full["compiler_inputs"] is not None and target["compiler_inputs"] is not None:
        projection = dict(full["compiler_inputs"], suites={
            key: full["compiler_inputs"]["suites"][key] for key in expected})
        result["compiler_input_comparison"] = build_inputs.compare_direct_inputs(
            projection, target["compiler_inputs"], [])
    return result


def verify_retained_fresh(root: Path, directory: Path, expected_commit: str):
    """Reproduce retained ordinary evidence without claiming its origin."""
    if re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", expected_commit) is None:
        raise ValueError("expected tested commit must be a full Git object ID")
    directory = directory.resolve()

    def snapshot():
        if {path.name for path in directory.iterdir()} != {"qualification.json", "full", "target"}:
            raise ValueError("unexpected retained comparison files")
        for side in ("full", "target"):
            leg = directory / side
            if (not leg.is_dir() or leg.resolve() != leg
                    or {path.name for path in leg.iterdir()}
                    != {name.split("/", 1)[1] for name in FRESH_FILES if name.startswith(side + "/")}):
                raise ValueError("unexpected retained comparison files")
        files = {}
        remaining = FRESH_LOG_LIMIT
        for name in FRESH_FILES:
            path = directory / name
            if not path.is_file() or path.resolve() != path:
                raise ValueError("retained comparison file missing: " + name)
            with path.open("rb") as source:
                raw = source.read(remaining + 1)
            remaining -= len(raw)
            if remaining < 0:
                raise ValueError("retained comparison exceeds verification bound")
            files[name] = raw
        return files

    before = snapshot()
    for side in ("full", "target"):
        receipt = outcomes._inventory_json(before[side + "/receipt.json"])
        invocation = receipt["invocation"]
        if not isinstance(invocation, dict) or invocation.get("build_input_observation") is not True:
            raise ValueError("fresh comparison requires build-input observation: " + side)
        if "".join(native.json_record_chunks(invocation)).encode("utf-8") != before[side + "/invocation.json"]:
            raise ValueError("retained invocation copy differs from receipt: " + side)
    report = target_parity(root, directory / "full", directory / "target")
    if report["candidate"]["commit"] != expected_commit:
        raise ValueError("retained comparison differs from expected tested commit")
    if "".join(native.json_record_chunks(report)).encode("utf-8") != before["qualification.json"]:
        raise ValueError("retained comparison report differs from reproduced report")
    if snapshot() != before:
        raise ValueError("retained comparison changed during verification")
    return {
        "schema": SCHEMA, "role": "retained-fresh-verification",
        "candidate": report["candidate"], "counts": report["counts"],
        "scope": report["scope"], "comparison_reproduced": True,
        "files": {name: {"bytes": len(raw), "sha256": hashlib.sha256(raw).hexdigest()}
                  for name, raw in sorted(before.items())},
        "required_check_authority": False, "reuse": {"admissible": False},
        "limits": "Offline ordinary evidence verification only; provider execution origin, "
                  "admission and authorization must be established separately.",
    }


def input_comparison(root: Path, earlier: Path, later: Path):
    """Compare recorded facts from two complete observations, never admit a result."""
    return _compare_observations(root, observation(root, earlier), observation(root, later))


def _compare_observations(root: Path, a, b):
    paths = planner._git(root, "diff", "--no-renames", "--name-only", "-z",
                         a["candidate"]["commit"], b["candidate"]["commit"], "--")
    changed = sorted(name.decode("utf-8", "strict") for name in paths.split(b"\0") if name)
    differences = [field for field in ("candidate", "scope", "context", "inventory")
                   if a[field] != b[field]]
    if ({k: suite_identity(v) for k, v in a["suites"].items()} !=
            {k: suite_identity(v) for k, v in b["suites"].items()}):
        differences.append("suite-identity")
    result = {"schema": SCHEMA, "role": "fresh-input-comparison",
            "earlier": a["candidate"], "later": b["candidate"],
            "changed_tracked_paths": changed, "observed_differences": differences,
            "required_check_authority": False,
            "reuse": {"admissible": False, "decision": "fresh-required",
                      "unqualified": ["authenticated-original-execution", "complete-transitive-inputs",
                                      "effective-features-and-external-dependencies",
                                      "generated-and-environment-sensitive-inputs"]}}
    if a["compiler_inputs"] is not None and b["compiler_inputs"] is not None:
        result["compiler_input_comparison"] = build_inputs.compare_direct_inputs(
            a["compiler_inputs"], b["compiler_inputs"], changed)
    return result


def input_sequence(root: Path, directories):
    """Compare adjacent supplied observations, verifying each exactly once.

    The caller supplies their order. This report makes no claim about provider
    chronology, unobserved runs, or independent execution origin.
    """
    directories = [Path(directory).resolve() for directory in directories]
    if len(directories) < 3:
        raise ValueError("an input sequence requires at least three observations")
    if len(set(directories)) != len(directories):
        raise ValueError("an input sequence requires distinct observation directories")
    observations = [observation(root, directory) for directory in directories]
    comparisons = [_compare_observations(root, earlier, later)
                   for earlier, later in zip(observations, observations[1:])]
    return {"schema": SCHEMA, "role": "fresh-input-sequence",
            "observation_count": len(observations),
            "comparisons": comparisons,
            "required_check_authority": False,
            "reuse": {"admissible": False, "decision": "fresh-required"},
            "limits": "Adjacent observations in supplied order only; no claim of provider "
                      "chronology, omitted runs, authenticated origin or safe omission."}


def run_fresh_target(root: Path, package: str, test_target: str | None,
                     output: Path | None = None, *, retain_log_evidence: bool = False) -> int:
    """Execute both ordinary scopes freshly; never replace required CI work."""
    full_selection = ["--locked", "-p", package]
    target_selection = [*full_selection, *(["--lib"] if test_target is None
                                            else ["--test", test_target])]
    if not native.build_once_selection(target_selection):
        raise ValueError("fresh comparison requires one unambiguous package and target")
    root = root.resolve()
    identity = native.candidate(root)
    if identity["dirty"] is not False:
        raise ValueError("fresh product comparison requires a clean checkout")
    # Use the ordinary Linux package display policy for both fresh runs.
    xvfb = sys.platform == "linux" and execution.ordinary_invocation(
        package, "ubuntu-latest", hosted_ordinary=False)["xvfb"]
    destination = native.allocate_output(root, output)
    for name, selection in (("full", full_selection), ("target", target_selection)):
        status = native.run(root, selection, output=destination / name, xvfb=xvfb,
                            serial=True, record_build_inputs=True, expected_identity=identity)
        if status != 0:
            return status
    report = target_parity(root, destination / "full", destination / "target")
    if report["candidate"] != identity or native.candidate(root) != identity:
        raise ValueError("checkout changed during fresh product comparison")
    native.write_json(destination / "qualification.json", report)
    # Keep the detailed native documents together; emit a compact observation
    # for hosted logs without introducing a new required-check verdict.
    print(json.dumps({"role": report["role"], "candidate": report["candidate"],
                      "package": package, "target": test_target or "lib",
                      "counts": report["counts"], "seconds": report["seconds"],
                      "required_check_authority": False, "reuse": {"admissible": False}},
                     sort_keys=True), flush=True)
    native.announce_receipt(destination / "qualification.json")
    if retain_log_evidence:
        try:
            emit_fresh_evidence(destination, package, test_target)
        except (ValueError, OSError, zipfile.BadZipFile) as error:
            print(f"ci-validation-qualify: {error}; comparison passed but log retention failed",
                  file=sys.stderr)
            return 1
    return 0


def run_fresh_cli_readers(root: Path, output: Path | None = None) -> int:
    """Run one fresh Linux CLI baseline and two fresh diagnostic targets."""
    if sys.platform != "linux":
        raise ValueError("the CLI reader pair is a Linux-only diagnostic")
    root = root.resolve()
    identity = native.candidate(root)
    if identity["dirty"] is not False:
        raise ValueError("fresh CLI reader comparison requires a clean checkout")

    destination = native.allocate_output(root, output)
    destination.chmod(0o700)
    targets = ("error_registry", "channel_table_scan")
    selection = ["--locked", "-p", "keld-cli"]
    receipt_digests = {}
    for name in ("full", *targets):
        path = destination / name
        args = selection if name == "full" else [*selection, "--test", name]
        status = native.run(root, args, output=path, xvfb=False, serial=True,
                            record_build_inputs=True, expected_identity=identity)
        if status:
            return status
        receipt_digests[name] = native.digest(path / "receipt.json")

    observations = {}
    for name, digest in receipt_digests.items():
        seen = observation(root, destination / name, bind_invocation=True)
        scope = seen["scope"]
        expected = ({"kind": "all", "name": "*"} if name == "full"
                    else {"kind": "test", "name": name})
        if (seen["candidate"] != identity or seen["evidence_sha256"]["receipt"] != digest
                or scope["package"] != "keld-cli" or scope["target"] != expected
                or scope["locked"] is not True or scope["serial"] is not True
                or scope["xvfb"] is not False or scope["allow_empty"] is not False):
            raise ValueError("fresh CLI reader evidence changed or has an unexpected scope")
        observations[name] = seen

    reports = {name: target_parity_observations(observations["full"], observations[name])
               for name in targets}
    if native.candidate(root) != identity:
        raise ValueError("checkout changed during fresh CLI reader comparison")
    native.write_json(destination / "qualification.json", {
        "schema": SCHEMA, "role": "fresh-cli-reader-pair", "candidate": identity,
        "evidence": {name: seen["evidence_sha256"] for name, seen in observations.items()},
        "comparisons": reports, "required_check_authority": False,
        "reuse": {"admissible": False, "decision": "fresh-required"},
    })
    return 0


def provider_timestamp(value):
    """Compare UTC seconds and fractional digits without rounding sub-microsecond timestamps."""
    pattern = (r"([0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2})"
               r"(?:[.]([0-9]+))?(Z|[+-](?:[01][0-9]|2[0-3]):[0-5][0-9])")
    match = re.fullmatch(pattern, value) if isinstance(value, str) else None
    if not match:
        raise ValueError("invalid provider timing")
    seconds, fraction, offset = match.groups()
    try:
        instant = datetime.fromisoformat(seconds + ("+00:00" if offset == "Z" else offset))
        return instant.astimezone(timezone.utc), (fraction or "").rstrip("0")
    except (ValueError, OverflowError) as error:
        raise ValueError("invalid provider timing") from error


def verify_attempt_timing(job, run):
    """GitHub can list a previous successful job under a later partial rerun."""
    if not (provider_timestamp(run.get("run_started_at")) <= provider_timestamp(job.get("started_at"))
            <= provider_timestamp(job.get("completed_at"))):
        raise ValueError("provider timing inconsistent with execution in this attempt")


def check_job_binding(job, run, record, commit, tree, parents, base):
    """Correlate provider facts with one already reconciled ordinary observation."""
    verify_attempt_timing(job, run)
    repository = "gyldlab/keld"
    for item in (job, run):
        if item["status"] != "completed" or item["conclusion"] != "success":
            raise ValueError("both original job and workflow attempt must have succeeded")
    if (run["repository"]["full_name"] != repository or run["head_repository"]["full_name"] != repository
            or run["path"] != ".github/workflows/ci.yml"
            or run["id"] != job["run_id"] or run["run_attempt"] != job["run_attempt"]
            or run["head_sha"] != job["head_sha"]
            or job["name"] != f'clippy + test ({record["platform"]})'
            or record["origin"] != {"GITHUB_REPOSITORY": repository, "GITHUB_JOB": "check",
                                    "GITHUB_RUN_ID": str(run["id"]),
                                    "GITHUB_RUN_ATTEMPT": str(run["run_attempt"])}):
        raise ValueError("ordinary execution differs from the provider job or run attempt")
    candidate = record["candidate"]
    if (candidate["dirty"] is not False or candidate["commit"] != commit
            or candidate["committed_tree"] != tree):
        raise ValueError("ordinary execution differs from the requested Git candidate")
    if run["event"] == "pull_request":
        if parents != [base, run["head_sha"]]:
            raise ValueError("tested preview has different base or source parents")
    elif (run["event"] != "push" or run["head_branch"] != "main"
          or run["head_sha"] != commit or not parents or parents[0] != base):
        raise ValueError("expected a main push with the specified first parent")


def verify_tracked_sources(root, tree, packages):
    """Check every reported tracked input against Git, independent of checkout contents."""
    entries = planner._tree(root, tree)
    verified = {}
    for package in packages.values():
        for suite in package["build_inputs"]["suites"].values():
            for path, digest in suite["direct_inputs"]["tracked_inputs"].items():
                if not planner._regular(entries, path):
                    raise ValueError("reported compiler input is not a regular file in the tested tree")
                if path not in verified:
                    blob = planner._git(root, "cat-file", "blob", entries[path][2])
                    verified[path] = hashlib.sha256(blob).hexdigest()
                if verified[path] != digest:
                    raise ValueError("reported compiler input differs from tested Git blob")
    return len(verified)


def direct_input_gaps(packages):
    """Report missing coverage per suite. An empty list cannot prove transitive coverage."""
    gaps = []
    for name, package in sorted(packages.items()):
        suites = package.get("build_inputs", {}).get("suites", {})
        if not suites:
            gaps.append({"package": name, "reasons": ["missing-suites"]})
        for target, suite in sorted(suites.items()):
            direct = suite["direct_inputs"]
            reasons = []
            if direct.get("status") != "observed" or not direct.get("tracked_inputs"):
                reasons.append("missing-tracked-inputs")
            for key in ("external_input_count", "untracked_input_count",
                        "environment_record_count", "unavailable_tracked_count"):
                if type(direct.get(key)) is not int or direct[key] != 0:
                    reasons.append(key)
            if reasons:
                gaps.append({"package": name, "suite": target, "reasons": reasons})
    return gaps


def latest_successful_attempt(original, latest):
    """An observation only. Recheck at selection time before considering any reuse."""
    return (all(type(item.get(key)) is int and item[key] > 0
                for item in (original, latest) for key in ("id", "run_attempt"))
            and all(item.get("status") == "completed" and item.get("conclusion") == "success"
                    for item in (original, latest))
            and all(original.get(key) is not None and original[key] == latest.get(key)
                    for key in ("id", "run_attempt", "head_sha", "event", "path")))


def compare_hosted_candidate(root, tree, packages, candidate):
    """Compare source identities without treating an identical tree as execution proof."""
    planner._revision(root, candidate)
    target = planner._git(root, "rev-parse", candidate + "^{tree}").decode().strip()
    before = planner._tree(root, tree)
    after = before if tree == target else planner._tree(root, target)
    paths = {path for package in packages.values()
             for suite in package["build_inputs"]["suites"].values()
             for path in suite["direct_inputs"]["tracked_inputs"]}
    changed = sorted(path for path in paths if not planner._regular(before, path)
                     or before[path] != after.get(path))
    return {"commit": candidate, "tree": target, "same_tree": tree == target,
            "changed_tracked_inputs": changed, "decision": "fresh-required"}


def provider_test_step(root, job, base, commit, candidate):
    """Check provider step status and workflow identity, never the contents of a test log."""
    steps = [step for step in job.get("steps", []) if step.get("name") == "test"]
    if (len(steps) != 1 or steps[0].get("status") != "completed"
            or steps[0].get("conclusion") != "success"):
        raise ValueError("expected a unique successful provider test step")
    step = steps[0]
    if not (provider_timestamp(job.get("started_at")) <= provider_timestamp(step.get("started_at"))
            <= provider_timestamp(step.get("completed_at")) <= provider_timestamp(job.get("completed_at"))):
        raise ValueError("provider timing places test step outside its job")
    path = ".github/workflows/ci.yml"
    entries = []
    for revision in dict.fromkeys([base, commit, candidate or commit]):
        planner._revision(root, revision)
        entry = planner._git(root, "ls-tree", revision, "--", path)
        if not entry.startswith(b"100644 blob ") or not entry.endswith(b"\t.github/workflows/ci.yml\n"):
            raise ValueError("missing regular CI workflow")
        entries.append(entry)
    if len(set(entries)) != 1:
        raise ValueError("CI workflow differs across base, execution or candidate")
    return entries[0].split()[2].decode("ascii")


def current_preview(root, number):
    """Read current provider identities without checking out or executing PR code."""
    if type(number) is not int or number <= 0:
        raise ValueError("invalid PR number")

    def read(path):
        return outcomes._inventory_json(subprocess.check_output(
            ["gh", "api", "--hostname", "github.com", "repos/gyldlab/keld/" + path],
            cwd=root, timeout=30))

    pr = read(f"pulls/{number}")
    main = read("branches/main")
    base, source, preview = pr["base"]["sha"], pr["head"]["sha"], pr["merge_commit_sha"]
    if (pr["number"] != number or pr["state"] != "open" or pr["base"]["ref"] != "main"
            or any(pr[side]["repo"]["full_name"] != "gyldlab/keld" for side in ("head", "base"))
            or main["protected"] is not True or main["commit"]["sha"] != base):
        raise ValueError("expected an open same-repository PR against protected main")
    for revision in (base, source, preview):
        planner._revision(root, revision)
    if planner._git(root, "show", "-s", "--format=%P", preview).decode().split() != [base, source]:
        raise ValueError("preview parents changed")
    return base, source, preview


def verify_current_pr(root, number, job_id):
    """Read-only comparison from the protected checkout. Never admit reuse."""
    def snapshot():
        current = current_preview(root, number)
        checkout = native.candidate(root)
        if (checkout["dirty"] is not False or checkout["commit"] != current[0]
                or Path(__file__).resolve() != root / "tools/ci_validation_qualify.py"):
            raise ValueError("run the verifier from a clean protected main checkout")
        return current

    base, source, preview = snapshot()
    report = verify_hosted_job(root, job_id, preview, base, candidate=preview)
    if (report["event"] != "pull_request" or report["source"] != source
            or report["latest_successful_attempt"] is not True
            or snapshot() != (base, source, preview)):
        raise ValueError("stale PR or workflow attempt")
    return dict(report, pull_request=number, verifier_base=base)


def verify_hosted_job(root, job_id, commit, base, *, candidate=None):
    """Read original provider records directly. Job output is still candidate-controlled."""
    import ci_validation_hosted_receipt as hosted

    def fetch(path):
        return subprocess.check_output(
            ["gh", "api", "--hostname", "github.com", "--allow-escape-sequences",
             "repos/gyldlab/keld/actions/" + path], cwd=root, timeout=90)

    planner._revision(root, base)
    planner._revision(root, commit)
    tree, *parents = planner._git(root, "show", "-s", "--format=%T %P", commit).decode().split()
    if type(job_id) is not int or job_id <= 0:
        raise ValueError("expected a positive GitHub job ID")
    job = outcomes._inventory_json(fetch(f"jobs/{job_id}"))
    if job["id"] != job_id or any(type(job[k]) is not int or job[k] <= 0
                                  for k in ("run_id", "run_attempt")):
        raise ValueError("unexpected GitHub job identity")
    run = outcomes._inventory_json(fetch(f'runs/{job["run_id"]}/attempts/{job["run_attempt"]}'))
    verify_attempt_timing(job, run)
    workflow = provider_test_step(root, job, base, commit, candidate)
    raw = fetch(f"jobs/{job_id}/logs")
    observation = hosted.logged_execution(raw.decode("utf-8", errors="replace"))
    record = observation["job"]
    check_job_binding(job, run, record, commit, tree, parents, base)
    latest = outcomes._inventory_json(fetch(f'runs/{job["run_id"]}'))
    report = {"schema": SCHEMA, "role": "provider-job-comparison",
            "verified_workflow_blob": workflow,
            "direct_input_gaps": direct_input_gaps(observation["packages"]),
            "latest_successful_attempt": latest_successful_attempt(run, latest),
            "commit": commit, "tree": tree, "base": base, "event": run["event"],
            "source": run["head_sha"], "job_id": job_id, "run_id": run["id"],
            "attempt": run["run_attempt"], "platform": record["platform"],
            "verified_tracked_sources": verify_tracked_sources(root, tree, observation["packages"]),
            "replayed_junit_packages": [name for name, value in observation["packages"].items()
                                        if "junit_base64" in value],
            "log_sha256": hashlib.sha256(raw).hexdigest(), "packages": record["packages"],
            "origin_authenticated": False, "required_check_authority": False,
            "reuse": {"admissible": False, "decision": "fresh-required"}}
    if candidate is not None:
        report["candidate_comparison"] = compare_hosted_candidate(
            root, tree, observation["packages"], candidate)
        report["execution_plan"] = planner.hosted_evidence_plan(
            observation["packages"], report["candidate_comparison"],
            report["direct_input_gaps"], report["latest_successful_attempt"])
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest="mode", required=True)
    for mode in ("target", "inputs"):
        comparison = modes.add_parser(mode)
        comparison.add_argument("earlier", type=Path)
        comparison.add_argument("later", type=Path)
        comparison.add_argument("additional", nargs="*", type=Path,
                                help="Additional complete observations in supplied order (inputs only)")
    fresh = modes.add_parser("fresh-target", help="Execute a fresh full package and explicit target")
    fresh.add_argument("--package", required=True)
    scope = fresh.add_mutually_exclusive_group(required=True)
    scope.add_argument("--lib", action="store_true")
    scope.add_argument("--test")
    fresh.add_argument("--output", type=Path)
    fresh.add_argument("--retain-log-evidence", action="store_true",
                       help="Retain successful ordinary comparison metadata in the job log")
    readers = modes.add_parser("fresh-cli-readers", help="Privately compare two CLI readers against one fresh baseline")
    readers.add_argument("--output", type=Path)
    recover = modes.add_parser("recover-fresh", help="Recover ordinary comparison files from a downloaded job log")
    recover.add_argument("log", type=Path)
    recover.add_argument("--package", required=True)
    scope = recover.add_mutually_exclusive_group(required=True)
    scope.add_argument("--lib", action="store_true")
    scope.add_argument("--test")
    recover.add_argument("--output", type=Path, required=True)
    verify = modes.add_parser("verify-fresh", help="Reproduce and verify retained ordinary comparison files")
    verify.add_argument("directory", type=Path)
    verify.add_argument("--commit", required=True, help="Exact expected tested Git commit")
    job = modes.add_parser("verify-hosted-job", help="Compare an original GitHub job with a tested commit")
    job.add_argument("--job", type=int, required=True)
    job.add_argument("--commit", required=True)
    job.add_argument("--base", required=True)
    job.add_argument("--candidate", help="Compare tracked compiler inputs with this full Git commit")
    current = modes.add_parser("verify-current-pr", help="Compare a live preview from protected main")
    current.add_argument("--pr", type=int, required=True)
    current.add_argument("--job", type=int, required=True)
    args = parser.parse_args()
    root = Path.cwd().resolve()
    try:
        if args.mode == "fresh-target":
            return run_fresh_target(root, args.package, args.test, args.output,
                                    retain_log_evidence=args.retain_log_evidence)
        if args.mode == "fresh-cli-readers":
            return run_fresh_cli_readers(root, args.output)
        if args.mode == "recover-fresh":
            destination = recover_fresh_evidence(root, args.log, args.package, args.test, args.output)
            print(f"Recovered ordinary comparison files: {destination}", flush=True)
            return 0
        if args.mode == "verify-current-pr":
            result = verify_current_pr(root, args.pr, args.job)
        elif args.mode == "verify-hosted-job":
            result = verify_hosted_job(root, args.job, args.commit, args.base, candidate=args.candidate)
        elif args.mode == "verify-fresh":
            result = verify_retained_fresh(root, args.directory, args.commit)
        elif args.additional:
            if args.mode != "inputs":
                raise ValueError("target comparison requires exactly two observations")
            result = input_sequence(root, [args.earlier, args.later, *args.additional])
        else:
            function = target_parity if args.mode == "target" else input_comparison
            result = function(root, args.earlier.resolve(), args.later.resolve())
    except (KeyError, TypeError, ValueError, OSError, IndexError, subprocess.SubprocessError,
            zipfile.BadZipFile) as error:
        print(f"ci-validation-qualify: {error}; no qualification report", file=sys.stderr)
        return 1
    print(json.dumps(result, sort_keys=True, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
