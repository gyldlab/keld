"""Run one native Nextest selection and retain reconciled execution evidence.

Nextest still owns compilation, discovery, execution, and test configuration.
This adapter preserves its status and requires exact inventory/outcome agreement.
Receipts describe this invocation; they do not yet authorize cross-commit reuse.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import tempfile
import time

import ci_validation_receipt
import ci_inputs


SCHEMA = "keld.ci-validation-receipt/v1"
NEXTEST_VERSION = "0.9.149"


def capture(root: Path, command: list[str]) -> str:
    return subprocess.check_output(command, cwd=root, text=True, encoding="utf-8").strip()


def candidate(root: Path) -> dict:
    """Record actual checkout identity without claiming dirty inputs are reusable."""
    actual = Path(capture(root, ["git", "rev-parse", "--show-toplevel"])).resolve()
    if actual != root.resolve():
        raise ValueError("execution root must be the Git checkout root")
    ci_inputs.require_observable_index(root)
    status = subprocess.check_output(
        ["git", "status", "--porcelain", "-z", "--untracked-files=all"], cwd=root)
    changes = hashlib.sha256(status)
    changes.update(subprocess.check_output(
        ["git", "diff", "--no-ext-diff", "--binary", "HEAD", "--"], cwd=root))
    # Dirty local execution is useful, but a boolean dirty flag cannot detect
    # further edits during a run. Include nonignored untracked contents as well
    # as tracked changes. This observation is not a hermetic source snapshot.
    untracked = subprocess.check_output(
        ["git", "ls-files", "--others", "--exclude-standard", "-z"], cwd=root)
    for raw in sorted(name for name in untracked.split(b"\0") if name):
        path = root / os.fsdecode(raw)
        changes.update(len(raw).to_bytes(8, "big") + raw)
        if path.is_symlink():
            contents = os.fsencode(os.readlink(path))
            changes.update(b"symlink\0" + hashlib.sha256(contents).digest())
        elif path.is_file():
            changes.update(b"file\0" + hashlib.sha256(path.read_bytes()).digest())
        else:
            raise ValueError("untracked source is not a regular file or symlink")
    return {
        "commit": capture(root, ["git", "rev-parse", "HEAD"]),
        "committed_tree": capture(root, ["git", "rev-parse", "HEAD^{tree}"]),
        "dirty": bool(status),
        "working_changes_sha256": changes.hexdigest(),
    }


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_json(path: Path, value: dict) -> None:
    # Each invocation owns an exclusively created directory. Never overwrite a
    # previous receipt or mistake a previous report for current completion.
    with path.open("x", encoding="utf-8", newline="\n") as stream:
        json.dump(value, stream, sort_keys=True, indent=2, ensure_ascii=False)
        stream.write("\n")


def announce_receipt(path: Path) -> None:
    # A redirected console may not represent every valid filesystem character.
    # Escape only unrepresentable characters; the receipt path itself is unchanged.
    message = f"CI validation receipt: {path}"
    if sys.stdout.encoding:
        message = message.encode(sys.stdout.encoding, errors="backslashreplace").decode(sys.stdout.encoding)
    print(message, flush=True)


def allocate_output(root: Path, requested: Path | None) -> Path:
    if requested is not None:
        destination = requested if requested.is_absolute() else root / requested
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.mkdir()
        return destination.resolve()
    parent = root / "target" / "ci-validation"
    parent.mkdir(parents=True, exist_ok=True)
    return Path(tempfile.mkdtemp(prefix="run-", dir=parent)).resolve()


def preserve_native_failure(destination: Path, phase: str, code: int) -> int:
    """A storage failure must not replace an already observed native failure."""
    try:
        write_json(destination / "failure.json", {
            "phase": phase, "native_exit_code": code,
            "execution_started": phase == "execution",
        })
    except OSError as error:
        print(f"CI-VALIDATION: cannot retain {phase} failure evidence: {error}", file=sys.stderr)
    return process_status(code)


def output_path(root: Path, requested: Path | None) -> Path | None:
    """Keep generated evidence out of the candidate's nonignored source census."""
    destination = requested if requested is not None else root / "target" / "ci-validation"
    destination = (destination if destination.is_absolute() else root / destination).resolve()
    if destination.is_relative_to(root):
        relative = destination.relative_to(root).as_posix()
        ignored = subprocess.run(["git", "check-ignore", "--no-index", "--quiet", "--", relative],
                                 cwd=root).returncode
        if ignored != 0:
            raise ValueError("output inside the checkout must be Git-ignored; use target/ci-validation or an external path")
    return destination if requested is not None else None


def run(root: Path, selection: list[str], *, output: Path | None = None,
        allow_empty: bool = False, xvfb: bool = False, serial: bool = False,
        comparison: dict | None = None) -> int:
    started = time.monotonic()
    root = root.resolve()
    identity = candidate(root)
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
    # Tool configuration has lower precedence than the repository configuration.
    # A conflicting repository report setting therefore fails reconciliation;
    # it cannot silently replace the native test profile or timeout policy.
    config.write_text(
        '[profile.ci.junit]\npath = '
        + json.dumps(str(junit_path), ensure_ascii=False).replace("\x7f", "\\u007f") + '\n'
        'report-skipped = "none"\nstore-success-output = false\n'
        'store-failure-output = false\n', encoding="utf-8", newline="\n")
    common = ["--profile", "ci", "--tool-config-file", "keld-ci:" + str(config), *selection]
    prefix = ["xvfb-run", "-a"] if xvfb else []
    list_command = [*prefix, "cargo", "nextest", "list", *common, "--message-format", "json"]
    scheduling = ["--test-threads", "1", "--retries", "0", "--status-level", "pass"] if serial else []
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
    write_json(destination / "invocation.json", invocation)
    planning_seconds = time.monotonic() - started
    listed_at = time.monotonic()
    with inventory_path.open("xb") as stream:
        listed = subprocess.run(list_command, cwd=root, stdout=stream)
    discovery_seconds = time.monotonic() - listed_at
    if listed.returncode:
        return preserve_native_failure(destination, "discovery", listed.returncode)
    inventory = inventory_path.read_bytes()
    ci_validation_receipt.inspect_inventory(inventory)
    ran_at = time.monotonic()
    executed = subprocess.run(run_command, cwd=root)
    execution_seconds = time.monotonic() - ran_at
    if executed.returncode:
        return preserve_native_failure(destination, "execution", executed.returncode)
    checked_at = time.monotonic()
    try:
        outcomes = ci_validation_receipt.reconcile(
            inventory, junit_path.read_text(encoding="utf-8"), executed.returncode,
            allow_empty=allow_empty)
        after = candidate(root)
        if after != identity:
            raise ValueError("checkout identity changed during native execution")
        if plan_hash is not None and digest(destination / "plan.json") != plan_hash:
            raise ValueError("comparison plan changed during native execution")
    except (ValueError, OSError) as error:
        write_json(destination / "failure.json", {
            "phase": "outcomes", "native_exit_code": executed.returncode,
            "execution_started": True, "reason": str(error),
        })
        print(f"CI-VALIDATION: {error}; evidence retained in {destination}", file=sys.stderr)
        return process_status(executed.returncode) if executed.returncode else 1
    verification_seconds = time.monotonic() - checked_at
    receipt = {
        "schema": SCHEMA,
        "invocation": invocation,
        "outcomes": outcomes,
        "native_exit_code": executed.returncode,
        "artifacts": {p.name: digest(p) for p in (inventory_path, junit_path, config)},
        "seconds": {"planning": planning_seconds, "discovery": discovery_seconds,
                    "execution": execution_seconds, "verification": verification_seconds},
        "reuse": {"admissible": False,
                  "reason": "input-environment-and-origin-compatibility-not-qualified"},
    }
    if plan_hash is not None:
        receipt["artifacts"]["plan.json"] = plan_hash
    write_json(destination / "receipt.json", receipt)
    announce_receipt(destination / "receipt.json")
    return 0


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
    parser.add_argument("--output", type=Path)
    add_comparison_arguments(parser)
    options = parser.parse_args()
    return run(Path.cwd(), parse_selection(options), output=options.output,
               allow_empty=options.allow_empty, xvfb=options.xvfb, serial=options.serial,
               comparison=comparison_from_options(options))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"CI-VALIDATION: {error}; refusing incomplete execution evidence", file=sys.stderr)
        sys.exit(1)
