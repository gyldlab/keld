"""Local Mac echo_unicode queue. One JSON comparison per stdin line, one checkout.

With --package, run every other IPC test fresh and reconcile both sets. No CI
authority, imported receipts or persistent cache. The caller owns the checkout
between requests. Each request rebuilds the route and discovers the native binary.

Use --root CHECKOUT on a clean Apple silicon Mac checkout. Send one JSON object
per line with event, base and tested (full commit IDs). For pull_request also
supply source_head and check out the merge with the ordered base and source
parents. A completed result expires after five minutes in this process.
Package requests still launch Nextest for all remaining cases.
"""
import argparse
from contextlib import redirect_stdout
from dataclasses import dataclass
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import threading
import time

import ci_validation_execute as execute
import ci_validation_plan as planner
import ci_validation_run as native

MAX_AGE = 300
BINARY = "keld-ipc::echo_unicode"
CASES = ("echo_preserves_unicode_scalars_and_exact_postcard_bytes",
         "echo_rejects_non_scalar_and_malformed_utf8")
REVIEWED_INPUTS = ("5dfc6e48ba97218c5ae21b9a3e04aac333f46d75",  # crates/keld-ipc
                   "81fec01fabad2d471cdcb4f66480792037ed5de8")  # Cargo.lock
PACKAGE = ["--locked", "-p", "keld-ipc"]
SELECTION = [*PACKAGE, "--test", "echo_unicode"]


@dataclass(frozen=True)
class Success:
    key: tuple[str, str] | None
    finished: float
    origin: str
    digest: str
    directory: Path | None = None
    identity: dict | None = None


def compatible(previous, key, now):
    return (previous is not None and key is not None and previous.key == key
            and 0 <= now - previous.finished < MAX_AGE)


def intact(previous):
    """Require the original complete outcomes even on an in-process hit."""
    try:
        if ((previous.directory / "failure.json").exists()
                or native.digest(previous.directory / "receipt.json") != previous.digest):
            return False
        receipt, _, details = execute.completed_details(
            previous.directory, previous.identity, allow_empty=False)
        return (details["receipt_sha256"] == previous.digest
                and native.digest(previous.directory / "invocation.json")
                == native.json_record_digest(receipt["invocation"]))
    except (KeyError, ValueError, TypeError, OSError):
        return False


def reviewed(suites):
    if set(suites) != {BINARY}:
        return False
    suite = suites[BINARY]
    expected = {name: {"kind": "test", "ignored": False, "filter-match": {"status": "matches"}}
                for name in CASES}
    return (suite["package-name"] == "keld-ipc" and suite["binary-name"] == "echo_unicode"
            and suite["kind"] == "test" and suite["status"] == "listed"
            and execute.same_json_values(suite["testcases"], expected))


def expected_echo(root, binary):
    source = "crates/keld-ipc/tests/echo_unicode.rs"
    return {"package": "keld-ipc", "binary_name": "echo_unicode", "kind": "test",
            "status": "observed", "selected_cases": len(CASES), "ignored_cases": 0,
            "binary_sha256": native.digest(binary), "binary_bytes": binary.stat().st_size,
            "direct_inputs": {"status": "observed", "tracked_inputs": {source: native.digest(root / source)},
                              "external_input_count": 0, "untracked_input_count": 0,
                              "environment_record_count": 0, "unavailable_tracked_count": 0,
                              "unavailable_tracked_paths": []}}


def matches_origin(raw, expected):
    """Only consume the build snapshot already checked against the native receipt."""
    if not isinstance(raw, bytes):
        return False
    try:
        row = execute.outcomes._inventory_json(raw)["suites"][BINARY]
        return native.json_record_digest(row) == expected
    except (KeyError, TypeError, ValueError):
        return False


def dependency_key(root):
    try:
        graph = native.capture(root, ["cargo", "tree", *PACKAGE, "--offline",
                                      "--target", "aarch64-apple-darwin", "--edges", "normal,build,dev",
                                      "--prefix", "depth", "--format", "{p}|{f}"])
    except (OSError, subprocess.CalledProcessError, UnicodeError):
        return None
    if not graph.startswith("0keld-ipc v") or "\n1" not in graph:
        return None
    return native.json_record_digest(graph)


def fingerprint(root, plan, suites, package=False):
    inputs = native.capture(root, ["git", "rev-parse", "HEAD:crates/keld-ipc", "HEAD:Cargo.lock"])
    if not package and set(suites) != {BINARY}:
        raise ValueError("unexpected suite in target-only request")
    echo = {BINARY: suites[BINARY]} if BINARY in suites else {}
    if not reviewed(echo) or tuple(inputs.splitlines()) != REVIEWED_INPUTS:
        return None
    binary = Path(suites[BINARY]["binary-path"])
    version = native.capture(root, ["cargo", "nextest", "--version"])
    if not version.startswith(f"cargo-nextest {native.NEXTEST_VERSION} ("):
        return None
    dependencies = dependency_key(root)
    if dependencies is None:
        return None
    # The environment digest stays in memory for the lifetime of this queue.
    environment = native.json_record_digest(dict(os.environ))
    return native.json_record_digest({
        "pid": os.getpid(), "root": str(root), "tree": plan["candidate"]["tested_tree"],
        "base": plan["candidate"]["base_commit"], "units": plan["units"],
        "platform": platform.uname()._asdict(), "os_version": platform.mac_ver()[0],
        "nextest": version, "rustc": native.capture(root, ["rustc", "-Vv"]),
        "profile": native.digest(root / ".config/nextest.toml"),
        "selection": PACKAGE if package else SELECTION, "suites": suites, "dependencies": dependencies,
        "environment": environment,
    }), native.json_record_digest(expected_echo(root, binary))


def coverage(expected, actual, hit):
    """Match identities rather than counts. Filtered Nextest retains the skipped suite."""
    if set(expected) != {"keld-ipc"} or set(actual) != set(expected):
        raise ValueError("unexpected IPC package membership")
    full, ran = expected["keld-ipc"], actual["keld-ipc"]
    reused = {(BINARY, case) for case in CASES} if hit else set()
    if (full["suites"] != ran["suites"] or full["ignored"] != ran["ignored"]
            or not reused <= full["selected"] or ran["selected"] != full["selected"] - reused):
        raise ValueError("incomplete or overlapping IPC coverage")
    return {"fresh_cases": len(ran["selected"]), "reused_cases": len(reused),
            "ignored_cases": len(full["ignored"])}


def run_queue_tests(root, command, **options):
    with redirect_stdout(sys.stderr):
        return native.run(root, command, execution_stdout=sys.stderr, **options)


def evaluate(root, comparison, output, previous, package=False):
    if (sys.platform != "darwin" or platform.machine() != "arm64"
            or os.getenv("CI") or os.getenv("GITHUB_ACTIONS")):
        raise ValueError("local macOS queue only")
    if set(comparison) - {"base", "tested", "event", "source_head"}:
        raise ValueError("expected candidate comparison only")
    start = time.monotonic()
    plan = planner.conservative_plan(planner.build_plan(root, **comparison, require_local_coverage=True))
    if "keld-ipc" not in execute.existing_route_packages(plan, "macos-latest"):
        raise ValueError("IPC is outside this route")
    identity = native.candidate(root)
    if identity["dirty"] or identity["commit"] != plan["candidate"]["tested_commit"]:
        raise ValueError("checkout changed after planning")
    planned = time.monotonic()
    selection = PACKAGE if package else SELECTION
    discovery = native.run_native(
        ["cargo", "nextest", "list", "--profile", "ci", *selection, "--message-format", "json"],
        cwd=root, stdout=subprocess.PIPE)
    discovery.check_returncode()
    listed = discovery.stdout
    suites = execute.outcomes.inventory_details(listed)[0]["rust-suites"]
    expected = execute.package_inventory(listed)
    key = fingerprint(root, plan, suites, package)
    if native.candidate(root) != identity:
        raise ValueError("checkout changed during discovery")
    decided = time.monotonic()
    hit = compatible(previous, key, decided) and intact(previous)
    verified = time.monotonic()
    test_runs = 0
    while True:
        schedule = planner.local_target_plan(plan, BINARY, previous.origin if hit else None)
        hit = not schedule["pending_targets"]
        success = previous
        counts = {"fresh_cases": 0, "reused_cases": len(CASES), "ignored_cases": 0}
        if package or not hit:
            command = [*selection, "-E", "!binary(=echo_unicode)"] if hit else selection
            test_runs += 1
            code = run_queue_tests(root, command, output=output, expected_identity=identity,
                                   record_build_inputs=True)
            if code:
                raise subprocess.CalledProcessError(code, command)
            _, groups, details = execute.completed_details(
                output, identity, allow_empty=False,
                omitted_binary=("keld-ipc", "echo_unicode") if hit else None)
            actual = details["inventory_document"]["rust-suites"]
            expected_suites = suites
            if hit:
                if details["inventory"]["undiscovered_suites"] != [
                        {"binary_id": BINARY, "status": "skipped"}]:
                    raise ValueError("unexpected omitted binary")
                expected_suites = {**suites, BINARY: {**suites[BINARY], "status": "skipped", "testcases": {}}}
            if not execute.same_json_values(actual, expected_suites):
                raise ValueError("target changed during execution")
            counts = coverage(expected, groups, hit)
            if not hit:
                if key and not matches_origin(details.get("build_inputs"), key[1]):
                    # Keep the fresh result but never reuse an unverified execution.
                    success = Success(None, time.monotonic(), identity["commit"], details["receipt_sha256"])
                else:
                    success = Success(key, time.monotonic(), identity["commit"], details["receipt_sha256"],
                                      output, identity)
            schedule["current_receipt_sha256"] = details["receipt_sha256"]
        if (native.candidate(root) != identity or fingerprint(root, plan, suites, package) != key
                or (hit and not intact(previous))):
            raise ValueError("candidate or origin changed before publication")
        if not hit:
            break
        now = time.monotonic()
        if compatible(previous, key, now):
            break
        if not package or now - previous.finished < MAX_AGE:
            raise ValueError("origin changed before publication")
        # Expiry alone: retain the filtered attempt and run the whole package once.
        hit = False
        output = output.with_name(output.name + "-fresh")
    if package:
        schedule["echo_pending_targets"] = schedule.pop("pending_targets")
        schedule["result_reuse"] = "partial" if hit else "fresh"
    return {**schedule, **counts, "scope": "keld-ipc" if package else BINARY,
            "origin_commit": success.origin, "origin_receipt_sha256": success.digest,
            "test_runs": test_runs,
            "planning_seconds": planned - start, "discovery_and_check_seconds": decided - planned,
            "admission_seconds": verified - decided, "total_seconds": time.monotonic() - start}, success if success.key else None


class Session:
    def __init__(self, *, package=False):
        self.package = package
        self.last = None
        self.lock = threading.Lock()

    def request(self, root, comparison, output):
        # Only the just-completed local invocation can issue a success.
        # Clear it before attempting work so a failed/cancelled request cannot
        # resurrect an earlier result. In-flight requests serialize here.
        with self.lock:
            previous, self.last = self.last, None
            result, self.last = evaluate(root, comparison, output, previous, self.package)
            return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--package", action="store_true", help="cover all keld-ipc cases")
    args = parser.parse_args()
    root = args.root.resolve()
    folder = native.allocate_output(root, None)
    print(f"Local target evidence in {folder}", file=sys.stderr)
    session = Session(package=args.package)
    for index, line in enumerate(sys.stdin):
        result = session.request(root, json.loads(line, object_pairs_hook=execute.outcomes.unique_json_members),
                                 folder / str(index))
        native.write_json(folder / f"{index}.json", result)
        print(json.dumps(result, sort_keys=True), flush=True)


if __name__ == "__main__":
    main()
