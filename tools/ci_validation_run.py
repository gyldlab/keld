"""Run one native Nextest selection and retain reconciled execution evidence.

Nextest still owns compilation, discovery, execution, and test configuration.
This adapter preserves its status and requires exact inventory/outcome agreement.
Receipts describe this invocation; they do not yet authorize cross-commit reuse.
"""

import argparse
from contextlib import suppress
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import signal
import stat
import subprocess
import sys
import tempfile
import time

import ci_validation_receipt
import ci_inputs


SCHEMA = "keld.ci-validation-receipt/v1"
NEXTEST_VERSION = ci_validation_receipt.TARGET_INVENTORY_NEXTTEST_VERSION
TRUSTED_GIT_OBSERVATION = [
    "git", "--no-replace-objects", "-c", "core.trustctime=true", "-c", "core.checkStat=default",
    "-c", "core.fsmonitor=false", "-c", "core.untrackedCache=false",
    "-c", "core.ignoreStat=false", "-c", "core.filemode=" + ("false" if os.name == "nt" else "true"),
    # Match workspace recovery's strict POSIX tracked-symlink observation.
    *(["-c", "core.symlinks=true"] if os.name == "posix" else []),
    "-c", "diff.ignoreSubmodules=none",
]


class TargetInventoryMismatch(ValueError):
    """A complete target inventory changed; the caller must retain package scope."""


class TargetInventoryRefused(ValueError):
    """A reviewed case disappeared, became ignored, or was newly ignored."""


def capture(root: Path, command: list[str]) -> str:
    return subprocess.check_output(command, cwd=root, text=True, encoding="utf-8").strip()


def decode_checkout_root(top_level: bytes) -> Path:
    """Decode Git's filesystem path without changing tracked-path validation."""
    # Preserve literal POSIX carriage returns; only strip Git's record terminator.
    terminator = b"\r\n" if os.name == "nt" and top_level.endswith(b"\r\n") else b"\n"
    return Path(os.fsdecode(top_level.removesuffix(terminator))).resolve()


def candidate(root: Path) -> dict:
    """Record actual checkout identity without claiming dirty inputs are reusable."""
    top_level = subprocess.check_output(
        [*TRUSTED_GIT_OBSERVATION, "rev-parse", "--show-toplevel"],
        cwd=root)
    actual = decode_checkout_root(top_level)
    if actual != root.resolve():
        raise ValueError("execution root must be the Git checkout root")
    ci_inputs.require_observable_index(root)
    # Repository-local Git config is mutable by build scripts. Force full stat
    # validation and disable optional caches that could hide in-place writes.
    status = subprocess.check_output(
        [*TRUSTED_GIT_OBSERVATION, "status", "--porcelain", "-z", "--untracked-files=all"],
        cwd=root)
    changes = hashlib.sha256(status)
    diff_command = [*TRUSTED_GIT_OBSERVATION, "diff", "--no-ext-diff", "--no-textconv",
                    "--ignore-submodules=none", "--binary", "HEAD", "--"]
    has_tracked_diff = False
    with subprocess.Popen(diff_command, cwd=root, stdout=subprocess.PIPE) as diff:
        try:
            while chunk := diff.stdout.read(64 * 1024):
                changes.update(chunk)
                has_tracked_diff = True
        except BaseException:
            # Do not wait for a writer whose pipe we have stopped draining.
            diff.kill()
            raise
        if result := diff.wait():
            raise subprocess.CalledProcessError(result, diff_command)
    # Dirty local execution is useful, but a boolean dirty flag cannot detect
    # further edits during a run. Include nonignored untracked contents and the
    # ignored-reader membership that disables narrowing, as well as tracked
    # changes. This observation is not a hermetic source snapshot.
    untracked = subprocess.check_output(
        [*TRUSTED_GIT_OBSERVATION, "ls-files", "--others", "--exclude-per-directory=.gitignore", "-z"],
        cwd=root)
    for raw in sorted(name for name in untracked.split(b"\0") if name):
        path = root / os.fsdecode(raw)
        changes.update(len(raw).to_bytes(8, "big") + raw)
        mode = path.lstat().st_mode
        if stat.S_ISLNK(mode):
            contents = os.fsencode(os.readlink(path))
            changes.update(b"symlink\0" + hashlib.sha256(contents).digest())
        elif stat.S_ISREG(mode):
            changes.update(regular_file_fingerprint(path, mode))
        else:
            raise ValueError("untracked source is not a regular file or symlink")
    ignored_reader_inputs = sorted(ci_inputs.ignored_reader_inputs(root))
    if ignored_reader_inputs:
        changes.update(b"ignored-reader-inputs\0" + len(ignored_reader_inputs).to_bytes(8, "big"))
        for name in ignored_reader_inputs:
            raw = os.fsencode(name)
            changes.update(len(raw).to_bytes(8, "big") + raw)
    commit, tree = capture(root, [*TRUSTED_GIT_OBSERVATION, "rev-parse", "HEAD", "HEAD^{tree}"]).splitlines()
    return {
        "commit": commit,
        "committed_tree": tree,
        "dirty": bool(status or has_tracked_diff or untracked),
        "working_changes_sha256": changes.hexdigest(),
    }


def regular_file_fingerprint(path: Path, mode: int) -> bytes:
    # POSIX execute permissions can change behavior without changing the bytes.
    executable = bytes((mode & 0o111,)) if os.name == "posix" else b""
    return b"file\0" + executable + bytes.fromhex(digest(path))


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def json_record_chunks(value: dict):
    """Yield the retained sorted, indented JSON record with a final LF."""
    yield from json.JSONEncoder(sort_keys=True, indent=2, ensure_ascii=False).iterencode(value)
    yield "\n"


def json_record_digest(value: dict) -> str:
    sha = hashlib.sha256()
    for chunk in json_record_chunks(value):
        sha.update(chunk.encode("utf-8"))
    return sha.hexdigest()


def write_json(path: Path, value: dict) -> None:
    # Publish only after the complete file closes; never replace existing output.
    sibling = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", newline="\n",
                                         dir=path.parent, prefix=".ci-json-", delete=False) as stream:
            sibling = Path(stream.name)
            stream.writelines(json_record_chunks(value))
        if os.name == "nt":
            # Windows os.rename refuses an existing destination.
            os.rename(sibling, path)
        else:
            # A same-directory link publishes without replacing an existing file.
            os.link(sibling, path)
    finally:
        if sibling is not None:
            with suppress(OSError):
                sibling.unlink()


def announce_receipt(path: Path) -> None:
    # A redirected console may not represent every valid filesystem character.
    # Escape only unrepresentable characters; the receipt path itself is unchanged.
    message = f"CI validation receipt: {path}"
    if sys.stdout.encoding:
        message = message.encode(sys.stdout.encoding, errors="backslashreplace").decode(sys.stdout.encoding)
    print(message, flush=True)


def allocate_output(root: Path, requested: Path | None) -> Path:
    """Exclusively create and validate the actual evidence directory."""
    if requested is not None:
        destination = requested if requested.is_absolute() else root / requested
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.mkdir()
    else:
        parent = root / "target" / "ci-validation"
        parent.mkdir(parents=True, exist_ok=True)
        destination = Path(tempfile.mkdtemp(prefix="run-", dir=parent))
    try:
        canonical = destination.resolve()
        output_path(root.resolve(), canonical, allocated=True)
    except (OSError, ValueError):
        with suppress(OSError):
            destination.rmdir()  # Only the newly allocated, still-empty leaf.
        raise
    return canonical


def preserve_native_failure(destination: Path, phase: str, code: int) -> int:
    """A storage failure must not replace an already observed native failure."""
    try:
        write_json(destination / "failure.json", {
            "phase": phase, "native_exit_code": code,
            "execution_started": phase == "execution",
        })
    except OSError as error:
        # A buffered stderr write can fail again during interpreter shutdown,
        # replacing the native status with Python's stream-cleanup exit code.
        if sys.stderr is not None:
            message = f"CI-VALIDATION: cannot retain {phase} failure evidence: {error}"
            try:
                try:
                    descriptor = sys.stderr.fileno()
                except (AttributeError, OSError, ValueError):
                    print(message, file=sys.stderr, flush=True)
                else:
                    os.write(descriptor, (message + "\n").encode(
                        sys.stderr.encoding or "utf-8", errors="backslashreplace"))
            except (OSError, ValueError):
                pass  # The native process status remains authoritative.
    return process_status(code)


def run_native(command: list[str], *, cwd: Path, stdout=None, stderr=None) -> subprocess.CompletedProcess:
    """On POSIX, forward direct-parent SIGTERM to the active child and reap it."""
    if os.name != "posix":
        return subprocess.run(command, cwd=cwd, stdout=stdout, stderr=stderr)

    interrupted = False

    def request_stop(_signum, _frame):
        nonlocal interrupted
        interrupted = True

    previous = signal.signal(signal.SIGTERM, request_stop)
    try:
        with subprocess.Popen(command, cwd=cwd, stdout=stdout, stderr=stderr) as child:
            while True:
                if interrupted:
                    if child.poll() is None:
                        with suppress(ProcessLookupError):
                            child.terminate()
                    try:
                        child.communicate(timeout=3)
                    except subprocess.TimeoutExpired:
                        if child.poll() is None:
                            with suppress(ProcessLookupError):
                                child.kill()
                        # Descendants may retain the pipes after the owned
                        # child exits. Reap that child without an unbounded drain.
                        child.wait()
                    break
                try:
                    captured_stdout, captured_stderr = child.communicate(timeout=0.1)
                    status = child.returncode
                except subprocess.TimeoutExpired:
                    continue
                break
    finally:
        signal.signal(signal.SIGTERM, previous)
    if interrupted:
        raise SystemExit(128 + signal.SIGTERM)
    return subprocess.CompletedProcess(command, status, captured_stdout, captured_stderr)


def output_path(root: Path, requested: Path | None, *, allocated: bool = False) -> Path | None:
    """Keep generated evidence out of the candidate's nonignored source census."""
    destination = requested if requested is not None else root / "target" / "ci-validation"
    destination = (destination if destination.is_absolute() else root / destination).resolve()
    if destination.is_relative_to(root):
        relative = destination.relative_to(root).as_posix()
        if relative.split("/", 1)[0] in ci_inputs.IGNORED_READER_ROOTS:
            raise ValueError("output must be outside reader roots; use target/ci-validation or an external path")
        # For an absent path, give Git a directory hint. After allocation,
        # observe the directory itself, not a slash-terminated lookup.
        directory_path = os.fsencode(relative if allocated else relative + "/")
        ignored = subprocess.run([*TRUSTED_GIT_OBSERVATION, "check-ignore", "--no-index",
                                  "-v", "-z", "--stdin"], cwd=root,
                                 input=directory_path + b"\0", stdout=subprocess.PIPE)
        fields = ignored.stdout.split(b"\0")
        source = Path(os.fsdecode(fields[0]))
        if (ignored.returncode != 0 or len(fields) != 5 or fields[-1] != b""
                or source.is_absolute() or source.name != ".gitignore" or ".." in source.parts
                or fields[2].startswith(b"!") or fields[3] != directory_path):
            raise ValueError("output inside the checkout must be Git-ignored by a checkout .gitignore; use target/ci-validation or an external path")
    return destination if requested is not None else None


def write_reporting_config(config: Path, junit: Path) -> None:
    # Tool configuration has lower precedence than the repository configuration.
    # A conflicting repository report setting fails native reconciliation.
    with config.open("x", encoding="utf-8", newline="\n") as stream:
        stream.write(
            '[profile.ci.junit]\npath = '
            + json.dumps(str(junit), ensure_ascii=False).replace("\x7f", "\\u007f") + '\n'
            'report-skipped = "none"\nstore-success-output = false\n'
            'store-failure-output = false\n')


def run(root: Path, selection: list[str], *, output: Path | None = None,
        allow_empty: bool = False, xvfb: bool = False, serial: bool = False,
        comparison: dict | None = None, record_build_inputs: bool = False,
        build_once: bool = False, tracked_paths: set[str] | None = None,
        expected_identity: dict | None = None,
        expected_target_inventory: dict | None = None,
        required_test_cases: list[str] | None = None) -> int:
    started = time.monotonic()
    root = root.resolve()
    identity = candidate(root)
    if expected_identity is not None and identity != expected_identity:
        raise ValueError("checkout identity changed before native invocation")
    if expected_target_inventory is not None:
        required_inventory_fields = {
            "package", "target", "platform", "baseline", "family_test_cases",
            "family_ignored_test_cases", "target_ignored_test_cases",
        }
        if (not isinstance(expected_target_inventory, dict)
                or set(expected_target_inventory) != required_inventory_fields
                or not isinstance(expected_target_inventory["baseline"], dict)
                or set(expected_target_inventory["baseline"]) != {"case_count", "sha256"}
                or not isinstance(expected_target_inventory["family_test_cases"], list)
                or not isinstance(expected_target_inventory["family_ignored_test_cases"], list)
                or not isinstance(expected_target_inventory["target_ignored_test_cases"], list)):
            raise ValueError("invalid pre-execution target inventory contract")
        family_cases = expected_target_inventory["family_test_cases"]
        family_ignored = expected_target_inventory["family_ignored_test_cases"]
        target_ignored = expected_target_inventory["target_ignored_test_cases"]
        baseline = expected_target_inventory["baseline"]
        if (not isinstance(expected_target_inventory["package"], str)
                or not expected_target_inventory["package"]
                or not isinstance(expected_target_inventory["target"], dict)
                or set(expected_target_inventory["target"]) != {"kind", "name"}
                or expected_target_inventory["target"]["kind"] not in ("lib", "test")
                or not isinstance(expected_target_inventory["target"]["name"], str)
                or not expected_target_inventory["target"]["name"]
                or expected_target_inventory["platform"] not in
                   ("ubuntu-latest", "macos-latest", "windows-latest")
                or type(baseline["case_count"]) is not int or baseline["case_count"] <= 0
                or not isinstance(baseline["sha256"], str)
                or re.fullmatch(r"[0-9a-f]{64}", baseline["sha256"]) is None):
            raise ValueError("invalid reviewed target inventory identity or digest")
        for values in (family_cases, family_ignored, target_ignored):
            if (values != sorted(set(values))
                    or any(not isinstance(value, str) or not value for value in values)):
                raise ValueError("reviewed target inventory identities are not canonical")
        if (not family_cases or not set(family_ignored).issubset(family_cases)
                or set(family_ignored) != set(family_cases) & set(target_ignored)):
            raise ValueError("reviewed family disposition differs from full target ignored inventory")
    if required_test_cases is not None and (
            not isinstance(required_test_cases, list)
            or any(not isinstance(name, str) or not name for name in required_test_cases)
            or required_test_cases != sorted(set(required_test_cases))):
        raise ValueError("invalid required reader test identities")
    if tracked_paths is not None:
        if (not record_build_inputs or not isinstance(tracked_paths, set)
                or any(not isinstance(path, str) or not path for path in tracked_paths)):
            raise ValueError("preloaded tracked paths require recorded build-input observation")
    if build_once:
        # This is same-invocation build preparation, never result reuse.
        # Keep the initial supported scope narrow; special lanes still use
        # their original compilation, discovery and execution commands.
        if identity["dirty"] or xvfb or serial or comparison is not None:
            raise ValueError("build-once requires a clean ordinary native invocation")
        if not build_once_selection(selection):
            raise ValueError("build-once requires locked unfiltered ordinary selection")
        record_build_inputs = True
    target_archive_mode = expected_target_inventory is not None or bool(required_test_cases)
    if target_archive_mode and (build_once or allow_empty):
        raise ValueError("reviewed target archive execution requires nonempty fresh execution without a second build-once preparation")
    output = output_path(root, output)
    observed_plan = None
    if comparison is not None:
        # A plan is diagnostic context here, never execution authority.
        if selection not in (["--workspace"], ["--locked", "--workspace"]) or allow_empty:
            raise ValueError("comparison observations require full nonempty workspace execution")
        if identity["dirty"]:
            raise ValueError("comparison observations require a clean checkout")
        observed_plan = ci_inputs.ci_validation_plan.build_plan(root, **comparison)
        planned = observed_plan["candidate"]
        if (planned["tested_commit"] != identity["commit"]
                or planned["tested_tree"] != identity["committed_tree"]
                or candidate(root) != identity):
            raise ValueError("comparison plan does not match execution candidate")
    version = capture(root, ["cargo", "nextest", "--version"])
    if not version.startswith(f"cargo-nextest {NEXTEST_VERSION} ("):
        raise ValueError(f"native reporting requires reviewed cargo-nextest {NEXTEST_VERSION}")
    if xvfb and sys.platform != "linux":
        raise ValueError("xvfb execution is supported only on Linux")
    destination = allocate_output(root, output)
    plan_hash = None
    if observed_plan is not None:
        write_json(destination / "plan.json", observed_plan)
        plan_hash = digest(destination / "plan.json")
    inventory_path = destination / "inventory.json"
    junit_path = destination / "junit.xml"
    config = destination / "reporting.toml"
    write_reporting_config(config, junit_path)
    config_hash = digest(config)
    reporting = ["--profile", "ci", "--tool-config-file", "keld-ci:" + str(config)]
    common = [*reporting, *selection]
    prefix = ["xvfb-run", "-a"] if xvfb else []
    preparation = None
    preparation_paths = ()
    if build_once:
        metadata_path = destination / "cargo-metadata.json"
        binaries_path = destination / "binaries.json"
        preparation_paths = (metadata_path, binaries_path)
        metadata_args = ["--cargo-metadata", str(metadata_path)]
        build_command = ["cargo", "nextest", "list", *common, *metadata_args,
                         "--list-type", "binaries-only", "--message-format", "json"]
        metadata_command = ["cargo", "metadata", "--locked", "--all-features", "--format-version", "1"]
        preparation = {"mode": "fresh-build-once", "selection": selection,
                       "metadata_command": metadata_command, "build_command": build_command}
        common = [*reporting, *metadata_args, "--binaries-metadata", str(binaries_path)]
    scheduling = ["--test-threads", "1", "--retries", "0", "--status-level", "pass"] if serial else []
    archive_path = None
    archive_extraction = None
    archive_command = None
    archive_selection = None
    run_filter = []
    if target_archive_mode:
        if "-E" in selection:
            filter_index = selection.index("-E")
            if filter_index + 2 != len(selection):
                raise ValueError("reviewed target archive supports one exact filter expression")
            archive_selection = selection[:filter_index]
            run_filter = selection[filter_index:]
        else:
            archive_selection = list(selection)
        if not archive_selection:
            raise ValueError("reviewed target archive requires one concrete Cargo target")
        archive_path = destination / "target-archive.tar.zst"
        archive_command = [*prefix, "cargo", "nextest", "archive", *reporting,
                           *archive_selection, "--archive-file", str(archive_path)]
        discovery_archive_options = []
        if record_build_inputs:
            # Nextest otherwise removes its temporary extraction at list exit.
            # Retain only fresh discovery bytes in this invocation's own output.
            archive_extraction = destination / "archive-discovery"
            archive_extraction.mkdir()
            discovery_archive_options = ["--extract-to", str(archive_extraction)]
        list_command = [*prefix, "cargo", "nextest", "list", *reporting,
                        "--archive-file", str(archive_path), *discovery_archive_options,
                        *run_filter, "--message-format", "json"]
        run_command = [*prefix, "cargo", "nextest", "run", *reporting,
                       "--archive-file", str(archive_path), *run_filter, *scheduling,
                       "--no-tests=fail"]
    else:
        list_command = [*prefix, "cargo", "nextest", "list", *common, "--message-format", "json"]
        run_command = [*prefix, "cargo", "nextest", "run", *common, *scheduling,
                       "--no-tests=" + ("pass" if allow_empty else "fail")]
    invocation = {
        "schema": "keld.ci-validation-invocation/v1",
        "candidate": identity,
        "platform": {"os": sys.platform, "architecture": platform.machine()},
        "nextest": version,
        "rustc": capture(root, ["rustc", "-Vv"]),
        "python": sys.version,
        "adapter_sha256": {
            path.name: digest(path) for path in (
                Path(__file__).resolve(), Path(ci_validation_receipt.__file__).resolve(),
                Path(ci_inputs.__file__).resolve(), Path(ci_inputs.ci_validation_plan.__file__).resolve())
        },
        "profile": "ci",
        "list_command": list_command,
        "run_command": run_command,
        "allow_empty": allow_empty,
        "origin": {key: os.environ.get(key) for key in (
            "GITHUB_REPOSITORY", "GITHUB_RUN_ID", "GITHUB_RUN_ATTEMPT", "GITHUB_JOB")},
    }
    if plan_hash is not None:
        invocation["comparison_plan"] = {
            "role": "full-workspace-observation", "sha256": plan_hash,
        }
    if expected_target_inventory is not None:
        invocation["reviewed_target_inventory"] = expected_target_inventory
    if required_test_cases:
        invocation["required_test_cases"] = required_test_cases
    if target_archive_mode:
        invocation["target_archive"] = {
            "path": archive_path.name, "selection": selection,
            "command": archive_command,
        }
    if archive_extraction is not None:
        invocation["archive_discovery_extraction"] = archive_extraction.name
    if record_build_inputs:
        from ci_validation_build_inputs import _observe_validated as observe_build_inputs
        invocation["build_input_observation"] = True
        invocation["adapter_sha256"]["ci_validation_build_inputs.py"] = digest(
            Path(__file__).with_name("ci_validation_build_inputs.py"))
        if tracked_paths is not None:
            tracked_record = json.dumps(
                sorted(tracked_paths), separators=(",", ":"), ensure_ascii=True).encode("ascii")
            invocation["tracked_paths_sha256"] = hashlib.sha256(tracked_record).hexdigest()
    if preparation is not None:
        invocation["preparation"] = preparation
    invocation_path = destination / "invocation.json"
    if not target_archive_mode:
        write_json(invocation_path, invocation)
    planning_seconds = time.monotonic() - started
    preparation_seconds = None
    preparation_hashes = {}
    archive_seconds = None
    archive_hash = None
    if target_archive_mode:
        archive_started = time.monotonic()
        # Keep native compiler diagnostics visible, as for the preparation commands.
        archived = run_native(archive_command, cwd=root)
        if archived.returncode:
            return preserve_native_failure(destination, "target-archive", archived.returncode)
        if candidate(root) != identity:
            write_json(destination / "failure.json", {
                "phase": "target-archive-candidate-check", "execution_started": False,
                "reason": "checkout identity changed during target archive creation",
            })
            raise ValueError("candidate changed during target archive creation")
        if not archive_path.is_file() or archive_path.is_symlink():
            raise ValueError("native target archive was not created as a regular file")
        archive_hash = digest(archive_path)
        invocation["target_archive"]["sha256"] = archive_hash
        write_json(invocation_path, invocation)
        archive_seconds = time.monotonic() - archive_started
    invocation_hash = digest(invocation_path)
    if preparation is not None:
        prepared_at = time.monotonic()
        for name, command, path in (
                ("metadata", preparation["metadata_command"], metadata_path),
                ("build", preparation["build_command"], binaries_path)):
            with path.open("xb") as stream:
                result = run_native(command, cwd=root, stdout=stream)
            if result.returncode:
                return preserve_native_failure(destination, name, result.returncode)
        preparation_seconds = time.monotonic() - prepared_at
        preparation_hashes = {path.name: digest(path) for path in preparation_paths}
        if candidate(root) != identity:
            raise ValueError("candidate changed during fresh build preparation")
    listed_at = time.monotonic()
    with inventory_path.open("xb") as stream:
        listed = run_native(list_command, cwd=root, stdout=stream)
    discovery_seconds = time.monotonic() - listed_at
    if listed.returncode:
        return preserve_native_failure(destination, "discovery", listed.returncode)
    inventory = inventory_path.read_bytes()
    raw_inventory, normalized = ci_validation_receipt.inventory_details(inventory)
    if required_test_cases:
        selected_names = {row["test_name"] for row in normalized["selected"]}
        ignored_names = {row["test_name"] for row in normalized["ignored"]}
        filtered_names = {row["test_name"] for row in normalized["filtered"]}
        missing = set(required_test_cases) - selected_names
        if missing:
            ignored = missing & ignored_names
            filtered = missing & filtered_names
            reason = ("required reader test became ignored" if ignored else
                      "required reader test was filtered" if filtered else
                      "required reader test is missing or inactive")
            write_json(destination / "failure.json", {
                "phase": "target-inventory-preflight", "execution_started": False,
                "reason": reason, "test_cases": sorted(missing),
            })
            raise TargetInventoryRefused(reason + ": " + ", ".join(sorted(missing)))
    if expected_target_inventory is not None:
        contract = expected_target_inventory
        selected_names = {row["test_name"] for row in normalized["selected"]}
        ignored_names = {row["test_name"] for row in normalized["ignored"]}
        filtered_names = {row["test_name"] for row in normalized["filtered"]}
        family_cases = set(contract["family_test_cases"])
        family_ignored = set(contract["family_ignored_test_cases"])
        target_ignored = set(contract["target_ignored_test_cases"])
        active_family = family_cases - family_ignored
        newly_ignored_family = active_family & ignored_names
        newly_ignored_target = ignored_names - target_ignored
        missing_family = family_cases - selected_names - ignored_names
        filtered_family = family_cases & filtered_names
        if newly_ignored_family or newly_ignored_target or missing_family or filtered_family:
            reason = ("reviewed active test became ignored" if newly_ignored_family else
                      "newly ignored target test" if newly_ignored_target else
                      "reviewed target test was filtered" if filtered_family else
                      "reviewed target test is missing")
            affected = (newly_ignored_family or newly_ignored_target or
                        filtered_family or missing_family)
            write_json(destination / "failure.json", {
                "phase": "target-inventory-preflight", "execution_started": False,
                "reason": reason, "test_cases": sorted(affected),
            })
            raise TargetInventoryRefused(reason + ": " + ", ".join(sorted(affected)))
        actual = ci_validation_receipt.target_inventory(
            raw_inventory, package=contract["package"], target=contract["target"],
            platform=contract["platform"], nextest_version=NEXTEST_VERSION)
        if actual != contract["baseline"]:
            write_json(destination / "failure.json", {
                "phase": "target-inventory-preflight", "execution_started": False,
                "reason": "complete target inventory changed after plan preflight",
                "expected": contract["baseline"], "actual": actual,
            })
            raise TargetInventoryMismatch("complete target inventory changed after preflight")
        if run_filter and selected_names != active_family:
            raise TargetInventoryRefused("archive discovery does not select exactly the reviewed active cases")
        if not run_filter and filtered_names:
            raise TargetInventoryRefused("whole-target archive discovery unexpectedly filtered cases")
    if preparation is not None:
        check_prepared_inventory(binaries_path.read_bytes(), inventory)
    build_inputs = None
    build_inputs_hash = None
    if record_build_inputs:
        if archive_extraction is not None:
            for suite in raw_inventory["rust-suites"].values():
                binary = suite.get("binary-path")
                if (not isinstance(binary, str) or not Path(binary).is_absolute()
                        or not Path(binary).resolve().is_relative_to(archive_extraction.resolve())):
                    raise ValueError("archive discovery binary is outside its fresh extraction")
        build_inputs = observe_build_inputs(root, raw_inventory, normalized, tracked=tracked_paths)
        write_json(destination / "build-inputs.json", build_inputs)
        build_inputs_hash = digest(destination / "build-inputs.json")
        if (build_once or archive_extraction is not None) and any(
                row["status"] != "observed" for row in build_inputs["suites"].values()):
            raise ValueError("fresh prepared binary bytes are unavailable")
        if any(digest(path) != preparation_hashes[path.name] for path in preparation_paths):
            raise ValueError("fresh preparation metadata changed before execution")
    # This check is unconditional. A changed checkout must not reach the native
    # test process merely because direct build-input observation was not enabled.
    if candidate(root) != identity:
        write_json(destination / "failure.json", {
            "phase": "pre-execution-candidate-check", "execution_started": False,
            "reason": "checkout identity changed after native discovery",
        })
        raise ValueError("checkout identity changed after native discovery and before execution")
    if archive_path is not None and digest(archive_path) != archive_hash:
        raise ValueError("native target archive changed before execution")
    ran_at = time.monotonic()
    executed = run_native(run_command, cwd=root)
    execution_seconds = time.monotonic() - ran_at
    if executed.returncode:
        return preserve_native_failure(destination, "execution", executed.returncode)
    checked_at = time.monotonic()
    try:
        junit = junit_path.read_bytes()
        raw_inventory, normalized, outcomes = ci_validation_receipt.reconcile_details(
            inventory, junit, executed.returncode, allow_empty=allow_empty)
        inventory_hash = hashlib.sha256(inventory).hexdigest()
        if digest(inventory_path) != inventory_hash or digest(config) != config_hash:
            raise ValueError("native inventory or reporting configuration changed during execution")
        if archive_path is not None and digest(archive_path) != archive_hash:
            raise ValueError("native target archive changed during execution")
        after = candidate(root)
        if after != identity:
            raise ValueError("checkout identity changed during native execution")
        if plan_hash is not None and digest(destination / "plan.json") != plan_hash:
            raise ValueError("comparison plan changed during native execution")
        if build_inputs is not None:
            if (digest(destination / "build-inputs.json") != build_inputs_hash
                    or observe_build_inputs(root, raw_inventory, normalized, tracked=tracked_paths) != build_inputs):
                raise ValueError("observed native binary or direct compiler inputs changed during execution")
        if any(digest(path) != preparation_hashes[path.name] for path in preparation_paths):
            raise ValueError("fresh preparation metadata changed during execution")
        if digest(invocation_path) != invocation_hash:
            raise ValueError("retained invocation changed during execution")
    except (ValueError, OSError) as error:
        try:
            write_json(destination / "failure.json", {
                "phase": "outcomes", "native_exit_code": executed.returncode,
                "execution_started": True, "reason": str(error),
            })
        except OSError as storage_error:
            print(f"CI-VALIDATION: {error}; cannot retain outcomes failure evidence: {storage_error}",
                  file=sys.stderr)
        else:
            print(f"CI-VALIDATION: {error}; evidence retained in {destination}", file=sys.stderr)
        return process_status(executed.returncode) if executed.returncode else 1
    verification_seconds = time.monotonic() - checked_at
    receipt = {
        "schema": SCHEMA,
        "invocation": invocation,
        "outcomes": outcomes,
        "native_exit_code": executed.returncode,
        "artifacts": {"inventory.json": inventory_hash,
                      "junit.xml": hashlib.sha256(junit).hexdigest(),
                      "reporting.toml": config_hash},
        "seconds": {"planning": planning_seconds, "discovery": discovery_seconds,
                    "execution": execution_seconds, "verification": verification_seconds},
        "reuse": {"admissible": False,
                  "reason": "input-environment-and-origin-compatibility-not-qualified"},
    }
    if plan_hash is not None:
        receipt["artifacts"]["plan.json"] = plan_hash
    if archive_hash is not None:
        receipt["artifacts"][archive_path.name] = archive_hash
        receipt["seconds"]["target_archive"] = archive_seconds
    if build_inputs is not None:
        receipt["artifacts"]["build-inputs.json"] = build_inputs_hash
    if preparation_seconds is not None:
        receipt["seconds"]["preparation"] = preparation_seconds
        receipt["artifacts"].update(preparation_hashes)
    write_json(destination / "receipt.json", receipt)
    announce_receipt(destination / "receipt.json")
    return 0


def build_once_selection(selection: list[str]) -> bool:
    if selection == ["--locked", "--workspace"]:
        return True
    if len(selection) < 3 or selection[:2] != ["--locked", "-p"]:
        return False
    if not re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_-]*", selection[2]):
        return False
    tail = selection[3:]
    return tail in ([], ["--lib"]) or (
        len(tail) == 2 and tail[0] == "--test"
        and re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_-]*", tail[1]) is not None)


def check_prepared_inventory(binaries: bytes, inventory: bytes) -> None:
    """Require the exact freshly compiled binary membership and native context."""
    prepared = json.loads(binaries)
    listed = json.loads(inventory)
    fields = ("binary-id", "binary-name", "binary-path", "package-id", "kind", "build-platform")
    expected = prepared["rust-binaries"]
    actual = listed["rust-suites"]
    if (prepared["rust-build-meta"] != listed["rust-build-meta"] or set(expected) != set(actual)
            or any(tuple(expected[key][field] for field in fields) !=
                   tuple(actual[key][field] for field in fields) for key in expected)):
        raise ValueError("freshly prepared binaries disagree with native inventory")


def process_status(code: int) -> int:
    return code if code >= 0 else 128 - code


def parse_selection(options) -> list[str]:
    selected = ["--locked"] if options.locked else []
    if options.workspace:
        selected.append("--workspace")
    for name in options.package or []:
        if not re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_-]*", name):
            raise ValueError("package names must be unambiguous Cargo names")
        selected.extend(["-p", name])
    if options.lib:
        selected.append("--lib")
    for name in options.test or []:
        if not re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_-]*", name):
            raise ValueError("test targets must be unambiguous Cargo target names")
        selected.extend(["--test", name])
    if options.filterset is not None:
        if not options.filterset.strip():
            raise ValueError("filterset cannot be empty")
        selected.extend(["-E", options.filterset])
    if options.partition is not None:
        match = re.fullmatch(r"(hash|count|slice):([1-9][0-9]*)/([1-9][0-9]*)", options.partition)
        if not match or int(match[2]) > int(match[3]):
            raise ValueError("partition must identify an existing hash/count/slice partition")
        selected.extend(["--partition", options.partition])
    return selected


def add_comparison_arguments(parser) -> None:
    parser.add_argument("--compare-base")
    parser.add_argument("--compare-tested")
    parser.add_argument("--compare-event", choices=("pull_request", "push"))
    parser.add_argument("--compare-source-head")


def comparison_from_options(options) -> dict | None:
    if not any(value is not None for value in (options.compare_base, options.compare_tested,
                                               options.compare_event, options.compare_source_head)):
        return None
    if not all((options.compare_base, options.compare_tested, options.compare_event)):
        raise ValueError("comparison requires base, tested and event")
    return {"base": options.compare_base, "tested": options.compare_tested,
            "event": options.compare_event, "source_head": options.compare_source_head}


def comparison_arguments(comparison: dict) -> list[str]:
    args = ["--compare-base", comparison["base"],
            "--compare-tested", comparison["tested"],
            "--compare-event", comparison["event"]]
    if comparison["source_head"] is not None:
        args.extend(["--compare-source-head", comparison["source_head"]])
    return args


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    scope = parser.add_mutually_exclusive_group(required=True)
    scope.add_argument("--workspace", action="store_true")
    scope.add_argument("-p", "--package", action="append")
    parser.add_argument("--lib", action="store_true")
    parser.add_argument("--test", action="append")
    parser.add_argument("-E", "--filterset")
    parser.add_argument("--partition")
    parser.add_argument("--locked", action="store_true",
                        help="require an up-to-date Cargo.lock for discovery and execution")
    parser.add_argument("--serial", action="store_true",
                        help="run one test at a time, no retries, with pass status output")
    parser.add_argument("--allow-empty", action="store_true")
    parser.add_argument("--xvfb", action="store_true")
    parser.add_argument("--record-build-inputs", action="store_true",
                        help="retain direct compiler inputs and test-binary bytes")
    parser.add_argument("--build-once", action="store_true",
                        help="compile once in this invocation, then discover and execute fresh cases")
    parser.add_argument("--output", type=Path)
    add_comparison_arguments(parser)
    options = parser.parse_args()
    return run(Path.cwd(), parse_selection(options), output=options.output,
               allow_empty=options.allow_empty, xvfb=options.xvfb, serial=options.serial,
               comparison=comparison_from_options(options),
               record_build_inputs=options.record_build_inputs, build_once=options.build_once)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"CI-VALIDATION: {error}; refusing incomplete execution evidence", file=sys.stderr)
        sys.exit(1)
