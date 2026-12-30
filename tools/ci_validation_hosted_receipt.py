"""Record fresh evidence around the existing literal native CI test loop.

The workflow, not this program, runs the native test command and owns its
exit status. This helper adds discovery and reconciliation; it never selects
fewer packages, supplies a required-check verdict, or accepts old results.
Hosted log records are diagnostic evidence, not authenticated reuse inputs.
"""

import argparse
import base64
from collections import Counter
import errno
import hashlib
import json
import os
from pathlib import Path, PurePosixPath, PureWindowsPath
import platform
import re
import subprocess
import sys
import time
import uuid
import xml.etree.ElementTree as ET

import ci_inputs
import ci_validation_build_inputs as build_inputs
import ci_validation_execute as executor
import ci_validation_receipt as outcomes
import ci_validation_run as native


SCHEMA = "keld.ci-hosted-fresh-evidence/v1"
FOCUSED_SCHEMA = "keld.focused-tests/v1"
TRACKED_SCHEMA = "keld.ci-hosted-tracked-files/v1"
ORIGIN_KEYS = ("GITHUB_REPOSITORY", "GITHUB_RUN_ID", "GITHUB_RUN_ATTEMPT", "GITHUB_JOB")
LOG_PREFIX = "KELD_TIA_FRESH_EVIDENCE_V1"
LOG_CHUNK_SIZE = 4000
LOG_MAX_CHUNKS = 12000


def read(path):
    return outcomes._inventory_json(path.read_bytes())


def emit_shell_value(value):
    # Bash command substitution must receive LF, even through Windows stdout.
    sys.stdout.buffer.write((value + "\n").encode("utf-8"))
    sys.stdout.buffer.flush()


def hosted_directory(root, environment):
    # Hosted evidence must not be restored from the Cargo build cache. The
    # runner's own temporary directory is outside that cache. Local native
    # fixtures supply their own ignored, isolated temporary directory.
    temporary = Path(environment["RUNNER_TEMP"])
    if not temporary.is_absolute() or not temporary.is_dir():
        raise ValueError("hosted evidence requires an existing absolute runner temp directory")
    invocation = environment.get("KELD_TIA_HOSTED_INVOCATION", "")
    if not re.fullmatch(r"[0-9a-f]{32}", invocation):
        raise ValueError("hosted evidence requires a fresh invocation identity")
    destination = temporary.resolve() / ("keld-tia-hosted-" + invocation)
    if native.output_path(root, destination) != destination:
        raise ValueError("hosted evidence invocation directory is not canonical")
    return destination


def selected_packages(lists, native_os):
    for key in ("KELD_CI_PACKAGES", "KELD_CI_UBUNTU_PACKAGES"):
        names = lists[key]
        if (not isinstance(names, list)
                or any(not isinstance(n, str) or not executor.IDENTIFIER.fullmatch(n) for n in names)
                or len(names) != len(set(names))):
            raise ValueError("invalid existing package handoff")
    if not set(lists["KELD_CI_UBUNTU_PACKAGES"]).issubset(lists["KELD_CI_PACKAGES"]):
        raise ValueError("Ubuntu handoff differs from the existing package universe")
    names = lists["KELD_CI_UBUNTU_PACKAGES" if native_os == "ubuntu-latest" else "KELD_CI_PACKAGES"]
    if not names:
        raise ValueError("selected hosted job has no ordinary packages")
    return names


def route(root, environment):
    """Bind the existing selected package lists to this actual checkout."""
    native_os = executor.NATIVE_PLATFORMS.get(sys.platform)
    if native_os is None:
        raise ValueError("unsupported native OS")
    identity = native.candidate(root)
    if identity["dirty"] or identity["commit"] != environment["GITHUB_SHA"]:
        raise ValueError("hosted evidence requires the clean actual event checkout")
    lists = {key: environment[key].split() for key in ("KELD_CI_PACKAGES", "KELD_CI_UBUNTU_PACKAGES")}
    names = selected_packages(lists, native_os)
    return {"schema": SCHEMA, "candidate": identity, "platform": native_os,
            "architecture": platform.machine(), "existing_route": lists,
            "packages": names, "origin": {key: environment.get(key) for key in ORIGIN_KEYS},
            "required_check_authority": False, "reuse": {"admissible": False}}


def checked_route(root, directory, environment):
    record = read(directory / "route.json")
    expected = route(root, environment)
    if ({key: value for key, value in record.items() if key != "tracked_files_sha256"}
            != expected):
        raise ValueError("hosted checkout or existing package handoff changed")
    return record, tracked_snapshot(directory, record)


def tracked_snapshot(directory, record):
    """Reuse one begin-time Git index census for every package in this job."""
    path = directory / "tracked-files.json"
    snapshot_bytes = path.read_bytes()
    snapshot = outcomes._inventory_json(snapshot_bytes)
    tools = read(directory / "tools.json")
    # Hash the exact bytes parsed above. A second path read would leave a
    # read/hash race in this evidence boundary.
    digest = hashlib.sha256(snapshot_bytes).hexdigest()
    paths = snapshot.get("paths")
    windows_paths = record.get("platform") == "windows-latest"
    if (set(snapshot) != {"schema", "candidate", "paths"}
            or snapshot.get("schema") != TRACKED_SCHEMA
            or snapshot.get("candidate") != record["candidate"]
            or not isinstance(paths, list)
            or any(not isinstance(item, str) or not item for item in paths)
            or paths != sorted(set(paths))
            or any(
                "\x00" in item or any(part in ("", ".", "..") for part in item.split("/"))
                or (windows_paths and (":" in item or "\\" in item))
                for item in paths
            )
            or record.get("tracked_files_sha256") != digest
            or tools.get("tracked_files_sha256") != digest):
        raise ValueError("begin-time tracked-file snapshot is missing, stale or inconsistent")
    return set(paths)


def begin(root, directory, environment):
    record = route(root, environment)
    version = native.capture(root, ["cargo", "nextest", "--version"])
    if not version.startswith(f"cargo-nextest {native.NEXTEST_VERSION} ("):
        raise ValueError("unexpected Nextest version")
    destination = native.allocate_output(root, directory)
    tracked = sorted(build_inputs.tracked_names(root))
    if native.candidate(root) != record["candidate"]:
        raise ValueError("hosted checkout changed while capturing tracked-file census")
    native.write_json(destination / "tracked-files.json", {
        "schema": TRACKED_SCHEMA, "candidate": record["candidate"], "paths": tracked})
    tracked_digest = native.digest(destination / "tracked-files.json")
    record["tracked_files_sha256"] = tracked_digest
    native.write_json(destination / "route.json", record)
    native.write_json(destination / "tools.json", {
        "nextest": version, "rustc": native.capture(root, ["rustc", "-Vv"]),
        "python": sys.version, "tracked_files_sha256": tracked_digest,
    })


def package_commands(package, native_os, config):
    original = executor.existing_hosted_command(package, native_os)
    # Retain the literal required command, adding only the reporting defaults.
    run = [*original, "--tool-config-file", "keld-ci:" + config.as_posix()]
    listed = run.copy()
    index = listed.index("nextest") + 1
    listed[index] = "list"
    listed.remove("--no-tests=pass")
    listed.extend(["--message-format", "json"])
    return listed, run


def dependency_key(root):
    try:
        graph = native.capture(root, ["cargo", "tree", "--locked", "-p", "keld-ipc", "--offline",
                                      "--target", "aarch64-apple-darwin", "--edges", "normal,build,dev",
                                      "--prefix", "depth", "--format", "{p}|{f}"])
    except (OSError, subprocess.CalledProcessError, UnicodeError):
        return None
    if not graph.startswith("0keld-ipc v") or "\n1" not in graph:
        return None
    return native.json_record_digest(graph)


def ipc_dependencies(root, package, platform_name):
    if (package, platform_name) == ("keld-ipc", "macos-latest"):
        return dependency_key(root)
    return None


def hosted_decision(record: dict, package: str, inspected: dict) -> dict:
    """Partition a validated Nextest inventory before the hosted runner starts.

    The current hosted route supplies no authenticated prior execution. Keep
    every active case fresh. Ignored cases and separately routed GUI suites
    must never be counted as either passed or reused here.
    """
    if (package not in record["packages"] or record["platform"] not in executor.NATIVE_PLATFORMS.values()
            or record["candidate"]["dirty"] is not False
            or record["required_check_authority"] is not False
            or record["reuse"].get("admissible") is not False):
        raise ValueError("unsupported hosted decision context")
    fresh, ignored = inspected["selected"], inspected["ignored"]
    identities = {(row["binary_id"], row["test_name"]) for row in fresh + ignored}
    if (inspected["filtered"] or len(identities) != len(fresh) + len(ignored)
            or len(identities) != inspected["discovered_count"]):
        raise ValueError("hosted inventory is filtered, overlapping or incomplete")
    deferred = inspected["undiscovered_suites"]
    if deferred and (package != "keld-host" or record["platform"] != "macos-latest"
                     or len(deferred) != 1):
        raise ValueError("unexpected deferred hosted suite")
    # The adapter validates the exact omitted binary against native metadata.
    return {"schema": "keld.hosted-case-decision/v1", "candidate": record["candidate"],
            "platform": record["platform"], "architecture": record["architecture"],
            "origin": record["origin"], "package": package,
            "fresh": fresh, "fresh_reason": "no-authenticated-prior-execution",
            "reused": [], "ignored": ignored, "deferred_suites": deferred,
            "required_check_authority": False}


def prepare(root, directory, environment, package):
    record, tracked = checked_route(root, directory, environment)
    if package not in record["packages"]:
        raise ValueError("package is not in the existing route")
    index = record["packages"].index(package)
    if any(not (directory / p / "receipt.json").is_file() for p in record["packages"][:index]):
        raise ValueError("previous selected package has no fresh receipt")
    dest = native.allocate_output(root, directory / package)
    config = dest / "reporting.toml"
    native.write_reporting_config(config, dest / "junit.xml")
    listed, run = package_commands(package, record["platform"], config)
    invocation = {"schema": "keld.ci-validation-invocation/v1", "candidate": record["candidate"],
                  "platform": {"os": sys.platform, "architecture": record["architecture"]},
                  **read(directory / "tools.json"), "profile": "ci", "allow_empty": True,
                  "list_command": listed, "run_command": run, "origin": record["origin"],
                  "route_sha256": native.digest(directory / "route.json"),
                  "build_input_observation": True, "adapter_sha256": {
                      name: native.digest(Path(__file__).with_name(name)) for name in (
                          "ci_validation_hosted_receipt.py", "ci_validation_run.py",
                          "ci_validation_receipt.py", "ci_validation_execute.py",
                          "ci_validation_build_inputs.py")}}
    dependencies = ipc_dependencies(root, package, record["platform"])
    if dependencies:
        invocation["ipc_dependency_sha256"] = dependencies
    native.write_json(dest / "invocation.json", invocation)
    started = time.monotonic()
    with (dest / "inventory.json").open("xb") as stream:
        result = native.run_native(listed, cwd=root, stdout=stream)
    elapsed = time.monotonic() - started
    if result.returncode:
        return native.preserve_native_failure(dest, "discovery", result.returncode)
    inventory = (dest / "inventory.json").read_bytes()
    spec = executor.ordinary_invocation(package, record["platform"])
    raw, inspected = outcomes.inventory_details(inventory)
    actual = executor._package_inventory(raw, inspected, spec["omitted_binary"])
    if set(actual) - {package}:
        raise ValueError("native discovery returned an unexpected package")
    native.write_json(dest / "decision.json", hosted_decision(record, package, inspected))
    native.write_json(dest / "build-inputs.json",
                      build_inputs._observe_validated(root, raw, inspected, tracked=tracked))
    checked_route(root, directory, environment)
    native.write_json(dest / "prepared.json", {
        "artifacts": {
            **{name: native.digest(dest / name) for name in (
                "invocation.json", "reporting.toml", "build-inputs.json", "decision.json")},
            "inventory.json": hashlib.sha256(inventory).hexdigest()},
        "discovery_seconds": elapsed, "prepared_at": time.monotonic()})
    # The shell passes this one quoted argument to the literal Nextest command.
    emit_shell_value("keld-ci:" + config.as_posix())
    return 0


def canonical_bytes(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=True,
                      allow_nan=False).encode("ascii")


def _record_chunks(raw):
    encoded_size = 4 * ((len(raw) + 2) // 3)
    return (encoded_size + LOG_CHUNK_SIZE - 1) // LOG_CHUNK_SIZE


def _bounded_record(value):
    raw = canonical_bytes(value)
    total = _record_chunks(raw)
    if total > LOG_MAX_CHUNKS:
        raise ValueError("hosted evidence log record exceeds bounds")
    return raw, total


def _emit_record(kind, package, raw, total):
    digest = hashlib.sha256(raw).hexdigest()
    encoded = base64.b64encode(raw).decode("ascii")
    for index, start in enumerate(range(0, len(encoded), LOG_CHUNK_SIZE), 1):
        chunk = encoded[start:start + LOG_CHUNK_SIZE]
        print(f"{LOG_PREFIX} {kind} {package} {index}/{total} {digest} {chunk}", flush=True)


def emit(kind, package, value):
    """Retain a bounded machine-readable record in ordinary hosted logs."""
    _emit_record(kind, package, *_bounded_record(value))


def envelope(receipt, inventory, build_inputs):
    return {"receipt": receipt, "build_inputs": build_inputs,
            "inventory": inventory}


def complete(root, directory, environment, package):
    # This is called only after the literal native command exits zero.
    record, tracked = checked_route(root, directory, environment)
    if package not in record["packages"]:
        raise ValueError("package is not in the existing route")
    dest = directory / package
    prepared = read(dest / "prepared.json")
    snapshots = {}
    for name in ("invocation.json", "inventory.json", "reporting.toml", "build-inputs.json", "decision.json"):
        snapshots[name] = (dest / name).read_bytes()
        if hashlib.sha256(snapshots[name]).hexdigest() != prepared["artifacts"][name]:
            raise ValueError("prepared evidence changed during native execution")
    invocation = outcomes._inventory_json(snapshots["invocation.json"])
    if invocation["route_sha256"] != native.digest(directory / "route.json"):
        raise ValueError("package receipt route differs")
    listed, run = package_commands(package, record["platform"], dest / "reporting.toml")
    if (invocation["candidate"] != record["candidate"] or invocation["list_command"] != listed
            or invocation["run_command"] != run):
        raise ValueError("package receipt command or candidate differs")
    inventory = snapshots["inventory.json"]
    before = outcomes._inventory_json(snapshots["build-inputs.json"])
    junit = (dest / "junit.xml").read_bytes()
    raw, normalized, verified = outcomes.reconcile_details(inventory, junit, 0, allow_empty=True)
    spec = executor.ordinary_invocation(package, record["platform"])
    if set(executor._package_inventory(raw, normalized, spec["omitted_binary"])) - {package}:
        raise ValueError("native outcomes returned an unexpected package")
    # The decision and its recorded digest are mutable during the native run.
    # Recompute from the reconciled inventory, then require actual case identities.
    decision = hosted_decision(record, package, normalized)
    if (native.json_record_digest(decision) != prepared["artifacts"]["decision.json"]
            or decision["fresh"] != verified["passed"]
            or decision["ignored"] != verified["ignored"]
            or decision["deferred_suites"] != verified["undiscovered_suites"]):
        raise ValueError("hosted decision differs from current inventory or outcomes")
    if invocation.get("ipc_dependency_sha256") != ipc_dependencies(root, package, record["platform"]):
        raise ValueError("IPC dependency observation changed during native execution")
    after = build_inputs._observe_validated(root, raw, normalized, tracked=tracked)
    if before != after:
        raise ValueError("observed binary/input bytes changed during native execution")
    checked_route(root, directory, environment)
    receipt = {"schema": native.SCHEMA, "invocation": invocation, "outcomes": verified,
               "native_exit_code": 0, "artifacts": {
                   name: hashlib.sha256(raw).hexdigest() for name, raw in (
                       ("inventory.json", inventory), ("junit.xml", junit),
                       ("reporting.toml", snapshots["reporting.toml"]),
                       ("build-inputs.json", snapshots["build-inputs.json"]))},
               "seconds": {"discovery": prepared["discovery_seconds"],
                           "post_discovery_wall": time.monotonic() - prepared["prepared_at"]},
               "reuse": {"admissible": False, "reason": "observed hosted origin is not authenticated"}}
    native.write_json(dest / "receipt.json", receipt)


def retain_junit(raw, value):
    """Keep bounded native XML only when no captured output or annotations are present."""
    if (len(raw) > 262144 or b"\x00" in raw or b"<!" in raw or b"<?" in raw.removeprefix(
            b'<?xml version="1.0" encoding="UTF-8"?>') or b"<system-" in raw or b"xmlns" in raw
            or re.search(rb'<skipped(?! message="ignored"/>)', raw)):
        return None
    try:
        document = ET.fromstring(raw.decode("utf-8"), parser=ET.XMLParser(target=outcomes._PlainXml()))
    except (ET.ParseError, ValueError):
        return None
    if document.get("name") != "nextest-run":
        return None
    formats = {
        "uuid": r"[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}",
        "time": r"[0-9]{1,8}(?:[.][0-9]{1,9})?",
        "timestamp": r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(?:[.][0-9]{1,9})?(?:Z|[+-][0-9]{2}:[0-9]{2})",
    }
    for element in document.iter():
        if any(key in element.attrib and not re.fullmatch(pattern, element.attrib[key])
               for key, pattern in formats.items()):
            return None
    receipt = value["receipt"]
    if hashlib.sha256(raw).hexdigest() != receipt["artifacts"]["junit.xml"]:
        raise ValueError("original JUnit digest differs from receipt")
    passed, skipped = outcomes._junit(raw, value["inventory"])
    for ids, name in ((passed, "passed"), (skipped, "reported_skipped")):
        if [outcomes._record(*item) for item in sorted(ids)] != receipt["outcomes"][name]:
            raise ValueError("original JUnit dispositions differ from receipt")
    encoded = base64.b64encode(raw).decode("ascii")
    # Optional XML must fit the complete package. The mandatory record still
    # goes through _bounded_record even when we omit the report.
    if _record_chunks(canonical_bytes(dict(value, junit_base64=encoded))) > LOG_MAX_CHUNKS:
        return None
    return encoded


def replay_junit(value):
    encoded = value["junit_base64"]
    if not isinstance(encoded, str) or len(encoded) > 349528:
        raise ValueError("invalid retained JUnit encoding")
    if retain_junit(base64.b64decode(encoded, validate=True), value) != encoded:
        raise ValueError("unsupported retained JUnit content")


def finish(root, directory, environment):
    record, tracked = checked_route(root, directory, environment)
    # Test code ran after the census was captured and can access RUNNER_TEMP.
    # Revalidate once per job (not once per package) before publishing the
    # aggregate receipt, so a replaced but self-consistent census cannot pass.
    if set(build_inputs.tracked_names(root)) != tracked:
        raise ValueError("begin-time tracked-file census differs from the final Git index")
    if native.candidate(root) != record["candidate"]:
        raise ValueError("hosted checkout changed while revalidating tracked-file census")
    route_path = directory / "route.json"
    route_sha256 = native.digest(route_path)
    if native.json_record_digest(record) != route_sha256:
        raise ValueError("hosted route record digest differs")
    rows = []
    package_records = []
    readers = ci_inputs.load(Path(__file__).resolve().parents[1])["registry_tests"]
    for package in record["packages"]:
        dest = directory / package
        spec = executor.ordinary_invocation(package, record["platform"])
        receipt, inventory, details = executor.completed_details(
            dest, record["candidate"], allow_empty=True, omitted_binary=spec["omitted_binary"])
        if set(inventory) - {package}:
            raise ValueError("receipt differs from the existing package handoff")
        ci_inputs.check_readers(readers, package, record["platform"], receipt["outcomes"]["passed"])
        compiler = outcomes._inventory_json(details["build_inputs"])
        if native.json_record_digest(receipt) != details["receipt_sha256"]:
            raise ValueError("hosted package receipt digest differs")
        if native.json_record_digest(compiler) != receipt["artifacts"]["build-inputs.json"]:
            raise ValueError("hosted compiler-input artifact digest differs")
        package_value = envelope(receipt, details["inventory"], compiler)
        if (package, record["platform"]) == ("keld-ipc", "macos-latest"):
            raw = (dest / "junit.xml").read_bytes()
            encoded = retain_junit(raw, package_value)
            if encoded:
                package_value["junit_base64"] = encoded
        check_package_observation(package, record, route_sha256,
                                  package_value, config=dest / "reporting.toml",
                                  inventory_document=details["inventory_document"])
        logged_digest = hashlib.sha256(_bounded_record(package_value)[0]).hexdigest()
        package_records.append((package, package_value))
        rows.append({"package": package, "receipt_sha256": details["receipt_sha256"],
                     "logged_record_sha256": logged_digest,
                     "counts": receipt["outcomes"]["counts"]})
    final_record, _ = checked_route(root, directory, environment)
    if final_record != record or native.digest(route_path) != route_sha256:
        raise ValueError("hosted route record changed during final verification")
    report = {**record, "package_receipts": rows, "route_sha256": route_sha256}
    _publish_completed_job(directory, record["platform"], report, package_records)


def _publish_completed_job(directory, platform, report, package_records):
    # Packages already passed serialization and size checks; check the job too.
    raw, total = _bounded_record(report)
    path = directory / "execution.json"
    # Refuse a known existing report before repeating any log records. The
    # final no-replace write still handles a competing publication.
    if os.path.lexists(path):
        raise FileExistsError(errno.EEXIST, os.strerror(errno.EEXIST), path)
    for package, value in package_records:
        emit("package", package, value)
    _emit_record("job", platform, raw, total)
    # Each log chunk is flushed by _emit_record. Keep the completion marker
    # absent if any package or job log write fails.
    native.write_json(path, report)


def decode_records(text):
    """Read exported ordinary job logs. No log record can authorize reuse."""
    groups = {}
    pattern = re.compile(
        rf"{LOG_PREFIX} (package|job) ([A-Za-z0-9_][A-Za-z0-9_-]*) "
        r"([1-9][0-9]*)/([1-9][0-9]*) ([0-9a-f]{64}) ([A-Za-z0-9+/=]+)$")
    for line in text.splitlines():
        # Match only an actual output record, not a shell command or JSON
        # string containing the marker. GitHub prefixes output with timestamps.
        match = re.fullmatch(r"(?:[^\t]*\t[^\t]*\t)?(?:\d{4}-\d\d-\d\dT\S+ )?(.*)", line)
        payload = match[1]
        if not payload.startswith(LOG_PREFIX + " "):
            continue
        entry = pattern.fullmatch(payload)
        if entry is None:
            raise ValueError("malformed hosted evidence log record")
        kind, name, index, total, digest, data = entry.groups()
        index, total = int(index), int(total)
        if total > LOG_MAX_CHUNKS or index > total or len(data) > LOG_CHUNK_SIZE:
            raise ValueError("hosted evidence log record exceeds bounds")
        key = (kind, name)
        previous = groups.setdefault(key, {"total": total, "digest": digest, "chunks": {}})
        if previous["total"] != total or previous["digest"] != digest or index in previous["chunks"]:
            raise ValueError("duplicate or inconsistent hosted evidence record")
        previous["chunks"][index] = data
    result = {}
    for key, group in groups.items():
        if len(group["chunks"]) != group["total"]:
            raise ValueError("incomplete hosted evidence record")
        encoded = "".join(group["chunks"][i] for i in range(1, group["total"] + 1))
        raw = base64.b64decode(encoded, validate=True)
        if hashlib.sha256(raw).hexdigest() != group["digest"]:
            raise ValueError("hosted evidence record digest differs")
        try:
            result[key] = outcomes._inventory_json(raw)
            if canonical_bytes(result[key]) != raw:
                raise ValueError("hosted evidence record is not canonical")
        except RecursionError as error:
            raise ValueError("hosted evidence JSON nesting exceeds supported limit") from error
    return result


def check_normalized_counts(inventory, result):
    """Check that advisory summary counts agree with their normalized rows."""
    counts = result["counts"]
    discovered = sum(len(inventory[key]) for key in ("selected", "ignored", "filtered"))
    expected = {"discovered": discovered, "selected": len(inventory["selected"]),
                "passed": len(result["passed"]), "ignored": len(inventory["ignored"]),
                "filtered": len(inventory["filtered"]),
                "reported_skipped": len(result["reported_skipped"])}
    if (type(inventory["discovered_count"]) is not int
            or inventory["discovered_count"] != discovered or counts != expected
            or any(type(value) is not int for value in counts.values())):
        raise ValueError("hosted normalized case counts differ")


def require_normalized_arrays(record, groups):
    for group in groups:
        if not isinstance(record[group], list):
            raise ValueError(f"hosted normalized {group} must be a JSON array")


def check_normalized_dispositions(inventory, result):
    """Verify the normalized advisory case groups and return the unique suite census."""
    require_normalized_arrays(inventory, ("selected", "ignored", "filtered", "undiscovered_suites"))
    require_normalized_arrays(result, ("passed", "ignored", "filtered", "reported_skipped",
                                       "undiscovered_suites"))

    def unique_ids(rows):
        identities = {(outcomes._identifier(entry["binary_id"], "hosted suite identity"),
                       outcomes._identifier(entry["test_name"], "hosted test name"))
                      for entry in rows}
        if len(identities) != len(rows):
            raise ValueError("hosted normalized case identities differ")
        return identities

    selected = unique_ids(inventory["selected"])
    ignored = unique_ids(inventory["ignored"])
    if any(row.get("reason") != "ignored" for row in inventory["ignored"]):
        raise ValueError("hosted normalized ignored reason differs")
    filtered = unique_ids(inventory["filtered"])
    passed = unique_ids(result["passed"])
    skipped = unique_ids(result["reported_skipped"])
    suite_ids = inventory["suite_ids"]
    if (not isinstance(suite_ids, list) or any(not isinstance(name, str) or not name for name in suite_ids)
            or len(suite_ids) != len(set(suite_ids))):
        raise ValueError("hosted normalized suite IDs must be unique strings")
    suites = set(suite_ids)
    case_suites = {binary for rows in (selected, ignored, filtered)
                   for binary, _ in rows}
    undiscovered_rows = inventory["undiscovered_suites"]
    undiscovered = {row["binary_id"] for row in undiscovered_rows}
    if (not case_suites.issubset(suites) or not undiscovered.issubset(suites)
            or case_suites & undiscovered or len(undiscovered) != len(undiscovered_rows)
            or any(row["status"] != "skipped" for row in undiscovered_rows)):
        raise ValueError("hosted normalized suite membership differs")
    if (selected & ignored or selected & filtered or ignored & filtered
            or passed != selected or not skipped.issubset(ignored | filtered)
            or result["ignored"] != inventory["ignored"]
            or result["filtered"] != inventory["filtered"]
            or result["undiscovered_suites"] != inventory["undiscovered_suites"]):
        raise ValueError("hosted normalized case identities differ")
    check_normalized_counts(inventory, result)
    return suites


def check_ordinary_package(package, job, invocation, inventory, compiler_suites, suite_ids,
                           inventory_document=None):
    """Retain the producer's whole-package selection and suite obligations."""
    recorded_platform = invocation.get("platform")
    if (not isinstance(recorded_platform, dict)
            or not isinstance(recorded_platform.get("os"), str)
            or executor.NATIVE_PLATFORMS.get(recorded_platform["os"]) != job["platform"]):
        raise ValueError("hosted invocation platform differs from ordinary job")
    architecture = outcomes._identifier(job.get("architecture"), "hosted job architecture")
    if recorded_platform.get("architecture") != architecture:
        raise ValueError("hosted invocation architecture differs from ordinary job")
    if inventory["filtered"]:
        raise ValueError("hosted ordinary package has filtered cases")
    if not isinstance(compiler_suites, dict) or set(compiler_suites) != suite_ids:
        raise ValueError("hosted compiler suites differ from normalized suite census")

    selected = Counter(row["binary_id"] for row in inventory["selected"])
    ignored = Counter(row["binary_id"] for row in inventory["ignored"])
    for binary_id, suite in compiler_suites.items():
        if suite["package"] != package:
            raise ValueError("hosted ordinary suite package differs from selected package")
        outcomes._identifier(suite.get("binary_name"), "hosted suite binary name")
        outcomes._identifier(suite.get("kind"), "hosted suite kind")
        # Only finish retains the raw Nextest suite metadata. Offline logs
        # contain normalized case identities, not independently verifiable names/kinds.
        if inventory_document is not None:
            raw_suite = inventory_document["rust-suites"][binary_id]
            if (suite["package"], suite["binary_name"], suite["kind"]) != (
                    raw_suite["package-name"], raw_suite["binary-name"], raw_suite["kind"]):
                raise ValueError("hosted compiler suite identity differs from raw inventory")
        if (type(suite.get("selected_cases")) is not int
                or type(suite.get("ignored_cases")) is not int
                or suite["selected_cases"] != selected[binary_id]
                or suite["ignored_cases"] != ignored[binary_id]):
            raise ValueError("hosted ordinary suite case counts differ")

    # Ordinary hosted discovery permits only the existing macOS keld-host
    # split, where Nextest reports no cases for the separately run GUI binary.
    omitted = executor.ordinary_invocation(
        package, job["platform"])["omitted_binary"]
    expected_skipped = [] if omitted is None else [(*omitted, "test")]
    actual_skipped = [
        (compiler_suites[row["binary_id"]]["package"],
         compiler_suites[row["binary_id"]]["binary_name"],
         compiler_suites[row["binary_id"]]["kind"])
        for row in inventory["undiscovered_suites"]
    ]
    if actual_skipped != expected_skipped:
        raise ValueError("hosted ordinary skipped suite differs from existing selection")


def check_package_commands(package, platform_name, invocation, config=None):
    """Reconstruct the exact ordinary vectors using only a recorded path string."""
    run = invocation.get("run_command")
    if (not isinstance(run, list) or not run or not isinstance(run[-1], str)
            or not run[-1].startswith("keld-ci:")):
        raise ValueError("hosted ordinary reporting argument differs")
    path = outcomes._identifier(run[-1].removeprefix("keld-ci:"), "hosted reporting path")
    path_type = PureWindowsPath if platform_name == "windows-latest" else PurePosixPath
    recorded = path_type(path)
    # Read logs on any OS without resolving or opening the producer's path.
    if (not recorded.is_absolute() or recorded.as_posix() != path
            or ".." in recorded.parts or recorded.name != "reporting.toml"
            or recorded.parent.name != package
            or (config is not None and config.as_posix() != path)):
        raise ValueError("hosted ordinary reporting path differs")
    listed, expected_run = package_commands(package, platform_name, recorded)
    if invocation.get("list_command") != listed or run != expected_run:
        raise ValueError("hosted ordinary command vectors differ")


def check_direct_inputs(direct):
    """Accept the producer's observed mapping or its unavailable empty mapping."""
    if not isinstance(direct, dict):
        raise ValueError("hosted direct compiler input status or mapping differs")
    tracked = direct.get("tracked_inputs")
    status = direct.get("status")
    if (not isinstance(tracked, dict)
            or any(not isinstance(path, str) or not path
                   or not isinstance(digest, str) or not re.fullmatch(r"[0-9a-f]{64}", digest)
                   for path, digest in tracked.items())
            or status not in ("observed", "unavailable")
            or (status == "unavailable" and tracked)):
        raise ValueError("hosted direct compiler input status or mapping differs")
    diagnostic_counts = ("external_input_count", "untracked_input_count", "environment_record_count")
    if status == "observed":
        for key in diagnostic_counts:
            outcomes._integer(direct.get(key), "hosted " + key)
        build_inputs.unavailable_input_paths(direct)
    elif any(key in direct for key in (*diagnostic_counts, "unavailable_tracked_count",
                                       "unavailable_tracked_paths")):
        raise ValueError("unavailable hosted direct compiler input has observation counts")


def check_compiler_suite(suite):
    direct = suite["direct_inputs"]
    check_direct_inputs(direct)
    status = suite.get("status")
    if status == "observed":
        digest = suite.get("binary_sha256")
        if not isinstance(digest, str) or not re.fullmatch(r"[0-9a-f]{64}", digest):
            raise ValueError("invalid hosted observed binary digest")
        outcomes._integer(suite.get("binary_bytes"), "hosted observed binary size")
    elif (status != "unavailable" or direct["status"] != "unavailable"
          or "binary_sha256" in suite or "binary_bytes" in suite):
        raise ValueError("hosted compiler suite observation status differs")


def check_package_observation(package, job, route_sha256, value, *, config=None,
                              inventory_document=None):
    """Apply the same producer-domain constraints at publication and offline read."""
    receipt, inventory = value["receipt"], value["inventory"]
    invocation, result = receipt["invocation"], receipt["outcomes"]
    compiler = value["build_inputs"]
    if (receipt["schema"] != native.SCHEMA
            or receipt["reuse"]["admissible"] is not False
            or type(receipt["native_exit_code"]) is not int or receipt["native_exit_code"] != 0
            or type(result["native_exit_code"]) is not int or result["native_exit_code"] != 0
            or result["schema"] != outcomes.SCHEMA or result["scope"] != "one-nextest-invocation"
            or result["complete"] is not True
            or invocation["candidate"] != job["candidate"]
            or invocation["origin"] != job["origin"]
            or invocation.get("tracked_files_sha256") != job.get("tracked_files_sha256")
            or compiler["schema"] != build_inputs.SCHEMA
            or compiler.get("scope") != "direct-compiler-input-observation"
            or compiler.get("required_check_authority") is not False
            or compiler["reuse"] != {"admissible": False}
            or invocation["route_sha256"] != route_sha256):
        raise ValueError("hosted package receipt differs from completed job record")
    if "ipc_dependency_sha256" in invocation:
        digest = invocation["ipc_dependency_sha256"]
        if ((package, job["platform"]) != ("keld-ipc", "macos-latest")
                or not isinstance(digest, str) or not re.fullmatch("[0-9a-f]{64}", digest)):
            raise ValueError("invalid IPC dependency observation")
    check_package_commands(package, job["platform"], invocation, config)
    check_ordinary_package(package, job, invocation, inventory, compiler["suites"],
                           check_normalized_dispositions(inventory, result), inventory_document)
    for suite in compiler["suites"].values():
        check_compiler_suite(suite)


def logged_execution(text):
    records = decode_records(text)
    jobs = [(key, value) for key, value in records.items() if key[0] == "job"]
    if len(jobs) != 1:
        raise ValueError("missing or ambiguous complete hosted job record")
    (_, platform_name), job = jobs[0]
    if (job["schema"] not in (SCHEMA, FOCUSED_SCHEMA) or job["platform"] != platform_name
            or job["reuse"] != {"admissible": False}
            or job["required_check_authority"] is not False):
        raise ValueError("unsupported hosted job observation")
    names = job["packages"]
    if platform_name not in executor.NATIVE_PLATFORMS.values():
        raise ValueError("unsupported recorded native platform")
    selected = selected_packages(job["existing_route"], platform_name)
    if job["schema"] == FOCUSED_SCHEMA:
        # Test-only owners can have no cases on this OS. Do not present
        # focused evidence as completed packages or authorize reuse from logs.
        targets = job["targets"]
        if (names != selected or len(records) != 1 or not isinstance(targets, list) or not targets):
            raise ValueError("invalid focused job")
        seen = set()
        for row in targets:
            package, target, result = row["package"], row["target"], row["outcomes"]
            suite = package if target["kind"] == "lib" else package + "::" + target["name"]
            if (suite in seen or package not in names or result["complete"] is not True
                    or result["schema"] != outcomes.SCHEMA or not result["passed"]
                    or result["scope"] != "one-nextest-invocation"
                    or type(result["native_exit_code"]) is not int or result["native_exit_code"] != 0
                    or result["undiscovered_suites"]
                    or check_normalized_dispositions(row["inventory"], result) != {suite}
                    or any(not isinstance(row.get(key), str) or not re.fullmatch("[0-9a-f]{64}", row[key])
                           for key in ("inventory_sha256", "junit_sha256"))):
                raise ValueError("invalid focused target")
            expected = outcomes.target_digest(row["inventory"], package=package, target=target,
                                              platform=platform_name, version=native.NEXTEST_VERSION)
            if expected != row["inventory_sha256"]:
                raise ValueError("focused inventory digest differs")
            args = row.get("command")
            cases = [case["test_name"] for case in result["passed"]] if result["filtered"] else None
            if (not isinstance(args, list) or len(args) < 8 or not isinstance(args[6], str)
                    or not args[6].startswith("keld-ci:") or not args[6].endswith("/reporting.toml")
                    or args != executor.focused_args(package, target, args[6], cases)):
                raise ValueError("invalid focused command")
            seen.add(suite)
        return {"schema": FOCUSED_SCHEMA, "job": job, "origin_authenticated": False,
                "required_check_authority": False, "reuse": {"admissible": False}}
    if (names != selected
            or [row["package"] for row in job["package_receipts"]] != names
            or set(records) != {("job", platform_name)} | {("package", name) for name in names}):
        raise ValueError("hosted package record set differs from the completed job")
    route_record = {key: value for key, value in job.items()
                    if key not in ("package_receipts", "route_sha256")}
    if native.json_record_digest(route_record) != job["route_sha256"]:
        raise ValueError("hosted route record digest differs")
    packages = {}
    for row in job["package_receipts"]:
        name = row["package"]
        value = records[("package", name)]
        receipt = value["receipt"]
        compiler = value["build_inputs"]
        # The envelope digest alone does not bind the compiler observation to
        # the receipt. Reconstruct the bytes written by native.write_json.
        if native.json_record_digest(compiler) != receipt["artifacts"]["build-inputs.json"]:
            raise ValueError("hosted compiler-input artifact digest differs")
        if (hashlib.sha256(canonical_bytes(value)).hexdigest() != row["logged_record_sha256"]
                or native.json_record_digest(receipt) != row["receipt_sha256"]
                or canonical_bytes(receipt["outcomes"]["counts"]) != canonical_bytes(row["counts"])):
            raise ValueError("hosted package receipt differs from completed job record")
        # Historical observations may lack XML. Replay any retained report
        # without granting the candidate authority over production reuse.
        check_package_observation(name, job, job["route_sha256"], value)
        if "junit_base64" in value:
            if (name, platform_name) != ("keld-ipc", "macos-latest"):
                raise ValueError("unexpected retained JUnit scope")
            replay_junit(value)
        packages[name] = value
    return {"schema": SCHEMA, "job": job, "packages": packages,
            "origin_authenticated": False, "required_check_authority": False,
            "reuse": {"admissible": False}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=("begin", "prepare", "complete", "finish", "read-log"))
    parser.add_argument("package", nargs="?")
    args = parser.parse_args()
    if args.phase == "read-log":
        if args.package is None:
            parser.error("read-log requires an exported native job log")
        try:
            print(json.dumps(logged_execution(Path(args.package).read_text(encoding="utf-8")), indent=2))
            return 0
        except (KeyError, TypeError, ValueError, OSError, RecursionError) as error:
            print(f"hosted log evidence: {error}", file=sys.stderr)
            return 1
    if (args.package is None) != (args.phase in ("begin", "finish")):
        parser.error("package is required only for prepare/complete")
    root = Path.cwd().resolve()
    environment = dict(os.environ)
    errors = (KeyError, TypeError, ValueError, OSError, subprocess.CalledProcessError)
    try:
        if args.phase == "begin":
            # Never honor an inherited identity when starting a new loop.
            environment["KELD_TIA_HOSTED_INVOCATION"] = uuid.uuid4().hex
        directory = hosted_directory(root, environment)
        directory_error = None
    except errors as error:
        directory = None
        directory_error = error

    if args.phase in ("begin", "prepare", "complete"):
        try:
            if directory is None:
                raise directory_error
            if args.phase == "begin":
                begin(root, directory, environment)
                # Only publish the identity after exclusive allocation and
                # complete initialization. A failed begin returns no identity.
                emit_shell_value(environment["KELD_TIA_HOSTED_INVOCATION"])
            elif args.phase == "prepare":
                # Native discovery failure is not a receipt-I/O failure. Preserve
                # its exit code so the literal shell loop stops before test run.
                status = prepare(root, directory, environment, args.package)
                if status:
                    return status
            else:
                complete(root, directory, environment, args.package)
            return 0
        except errors as error:
            print(f"hosted native evidence incomplete ({args.phase}); continuing native coverage: {error}",
                  file=sys.stderr)
            if args.phase == "prepare":
                # Keep the reviewed native command unchanged. This empty tool config
                # adds no overrides; Nextest still loads the ordinary project config.
                fallback = root / ".config" / "nextest-empty-tool.toml"
                if not fallback.is_file():
                    print("hosted native evidence fallback tool config is unavailable", file=sys.stderr)
                    return 1
                emit_shell_value("keld-ci:" + fallback.as_posix())
            return 0

    try:
        if directory is None:
            raise directory_error
        finish(root, directory, environment)
        return 0
    except errors as error:
        print(f"hosted native evidence: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
