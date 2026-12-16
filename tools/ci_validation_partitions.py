"""Run every slice of one freshly prepared ordinary native package.

This local execution mode shares compilation within one invocation. It
accepts no historical build metadata or results, changes no required route,
and does not qualify separately scheduled GUI or other special lanes.
"""

import argparse
import hashlib
from pathlib import Path
import subprocess
import sys
import time

import ci_validation_build_inputs as build_inputs
import ci_validation_receipt as outcomes
import ci_validation_run as native


SCHEMA = "keld.ci-validation-fresh-partitions/v1"


def identities(rows):
    return {(row["binary_id"], row["test_name"]) for row in rows}


def validate_partition(full, part, seen):
    selected = identities(part["selected"])
    expected = identities(full["selected"])
    filtered = identities(part["filtered"])
    if (full["filtered"] or full["undiscovered_suites"]
            or part["undiscovered_suites"]
            or part["suite_ids"] != full["suite_ids"]
            or part["discovered_count"] != full["discovered_count"]
            or part["ignored"] != full["ignored"]
            or selected & filtered or selected | filtered != expected
            or not selected or selected & seen):
        raise ValueError("fresh slice does not match a disjoint nonempty full-inventory projection")
    return selected


def verify_retained_slice(directory, receipt_sha256, artifacts):
    """Recheck completed slice files against this invocation's retained hashes."""
    if native.digest(directory / "receipt.json") != receipt_sha256:
        raise ValueError("retained slice receipt changed: " + directory.name)
    for name, expected in artifacts.items():
        if native.digest(directory / name) != expected:
            raise ValueError("retained slice artifact changed: " + directory.name + "/" + name)


def run(root: Path, selection: list[str], slices: int, output: Path | None,
        *, serial: bool = False) -> int:
    started = time.monotonic()
    root = root.resolve()
    if (not native.build_once_selection(selection) or selection == ["--locked", "--workspace"]
            or not 2 <= slices <= 16):
        raise ValueError("fresh partition batch requires one locked ordinary package/target and 2 to 16 slices")
    identity = native.candidate(root)
    if identity["dirty"]:
        raise ValueError("fresh partition batch requires a clean checkout")
    version = native.capture(root, ["cargo", "nextest", "--version"])
    if not version.startswith(f"cargo-nextest {native.NEXTEST_VERSION} ("):
        raise ValueError("unexpected Nextest version")
    dest = native.allocate_output(root, native.output_path(root, output))
    metadata = dest / "cargo-metadata.json"
    binaries = dest / "binaries.json"
    metadata_args = ["--cargo-metadata", str(metadata)]
    common = ["cargo", "nextest"]
    preparation = [
        (["cargo", "metadata", "--locked", "--all-features", "--format-version", "1"], metadata),
        ([*common, "list", "--profile", "ci", *selection, *metadata_args,
          "--list-type", "binaries-only", "--message-format", "json"], binaries),
    ]
    prepared_at = time.monotonic()
    preparation_hashes = {}
    for command, path in preparation:
        with path.open("xb") as stream:
            result = native.run_native(command, cwd=root, stdout=stream)
        if result.returncode:
            return native.preserve_native_failure(dest, path.stem, result.returncode)
        if path == metadata:
            preparation_hashes[metadata.name] = native.digest(metadata)
    if native.digest(metadata) != preparation_hashes[metadata.name]:
        raise ValueError("fresh Cargo metadata changed during binary preparation")
    prepared_bytes = binaries.read_bytes()
    preparation_hashes[binaries.name] = hashlib.sha256(prepared_bytes).hexdigest()
    prepared = outcomes._inventory_json(prepared_bytes)
    preparation_seconds = time.monotonic() - prepared_at
    prepared_args = ["--profile", "ci", *metadata_args, "--binaries-metadata", str(binaries)]

    def unchanged():
        if native.candidate(root) != identity or any(
                native.digest(path) != preparation_hashes[path.name] for _, path in preparation):
            raise ValueError("candidate or fresh preparation changed during partition batch")

    def list_cases(arguments, path):
        command = [*common, "list", *arguments, "--message-format", "json"]
        with path.open("xb") as stream:
            result = native.run_native(command, cwd=root, stdout=stream)
        if result.returncode:
            return result.returncode, command, None
        raw = path.read_bytes()
        listed, normalized = outcomes.inventory_details(raw)
        native.check_prepared_inventory(prepared, listed)
        return 0, command, (raw, listed, normalized)

    unchanged()
    full_path = dest / "full-inventory.json"
    status, full_command, full_snapshot = list_cases(prepared_args, full_path)
    if status:
        return native.preserve_native_failure(dest, "full-discovery", status)
    full_bytes, document, full = full_snapshot
    if full["filtered"] or full["undiscovered_suites"] or not full["selected"]:
        raise ValueError("fresh partition batch requires a complete nonempty ordinary inventory")
    observed = build_inputs._observe_validated(root, document, full)
    if any(row["status"] != "observed" for row in observed["suites"].values()):
        raise ValueError("fresh prepared binary bytes unavailable")
    binaries_to_check = {Path(document["rust-suites"][key]["binary-path"]): row["binary_sha256"]
                         for key, row in observed["suites"].items()}

    def verify_prepared_binaries():
        if any(path.is_symlink() or not path.is_file() or native.digest(path) != expected
               for path, expected in binaries_to_check.items()):
            raise ValueError("prepared binary changed during partition batch")

    native.write_json(dest / "build-inputs.json", observed)
    inventory_hash = hashlib.sha256(full_bytes).hexdigest()
    build_inputs_hash = native.digest(dest / "build-inputs.json")
    seen, work = set(), []
    discovery_at = time.monotonic()
    # Discover and reconcile all partitions before executing any of them.
    for index in range(1, slices + 1):
        directory = dest / f"slice-{index}"
        directory.mkdir()
        config = directory / "reporting.toml"
        native.write_reporting_config(config, directory / "junit.xml")
        config_hash = native.digest(config)
        options = [*prepared_args, "--tool-config-file", "keld-ci:" + str(config),
                   "--partition", f"slice:{index}/{slices}"]
        inventory = directory / "inventory.json"
        status, command, snapshot = list_cases(options, inventory)
        if status:
            return native.preserve_native_failure(directory, "discovery", status)
        raw, _, part = snapshot
        seen.update(validate_partition(full, part, seen))
        if native.digest(config) != config_hash:
            raise ValueError("slice configuration changed during discovery")
        work.append((directory, options, command, raw, config_hash))
    if seen != identities(full["selected"]):
        raise ValueError("fresh partitions do not cover the complete ordinary inventory")
    discovery_seconds = time.monotonic() - discovery_at
    invocation_path = dest / "invocation.json"
    native.write_json(invocation_path, {
        "candidate": identity, "selection": selection, "slices": slices,
        "nextest": version, "rustc": native.capture(root, ["rustc", "-Vv"]),
        "preparation_commands": [command for command, _ in preparation],
        "full_discovery_command": full_command, "preparation_sha256": preparation_hashes,
        "full_inventory_sha256": inventory_hash, "build_inputs_sha256": build_inputs_hash,
    })
    invocation_hash = native.digest(invocation_path)
    rows = []
    retained = []
    for directory, options, listed, raw, config_hash in work:
        unchanged()
        scheduling = ["--test-threads", "1", "--retries", "0", "--status-level", "pass"] if serial else []
        command = [*common, "run", *options, *scheduling, "--no-tests=fail"]
        verify_prepared_binaries()
        if native.digest(directory / "reporting.toml") != config_hash:
            raise ValueError("slice reporting configuration changed before execution")
        ran_at = time.monotonic()
        result = native.run_native(command, cwd=root)
        seconds = time.monotonic() - ran_at
        if result.returncode:
            return native.preserve_native_failure(directory, "execution", result.returncode)
        junit = (directory / "junit.xml").read_bytes()
        verified = outcomes.reconcile(raw, junit, result.returncode)
        digest = hashlib.sha256(raw).hexdigest()
        if (native.digest(directory / "inventory.json") != digest
                or native.digest(directory / "reporting.toml") != config_hash):
            raise ValueError("retained slice inventory or configuration changed")
        unchanged()
        artifacts = {"inventory.json": digest, "reporting.toml": config_hash,
                     "junit.xml": hashlib.sha256(junit).hexdigest()}
        verify_prepared_binaries()
        native.write_json(directory / "receipt.json", {
            "schema": "keld.ci-validation-fresh-partition-slice/v1",
            "candidate": identity, "list_command": listed, "run_command": command,
            "outcomes": verified, "native_exit_code": result.returncode,
            "artifacts": artifacts,
            "seconds": seconds, "reuse": {"admissible": False},
        })
        receipt_sha256 = native.digest(directory / "receipt.json")
        retained.append((directory, receipt_sha256, artifacts))
        rows.append({"slice": directory.name, "passed": verified["counts"]["passed"],
                     "receipt_sha256": receipt_sha256, "seconds": seconds})
    unchanged()
    if (native.digest(full_path) != inventory_hash
            or native.digest(dest / "build-inputs.json") != build_inputs_hash
            or build_inputs._observe_validated(root, document, full) != observed):
        raise ValueError("observed full inventory, binary or direct input bytes changed")
    for directory, receipt_sha256, artifacts in retained:
        verify_retained_slice(directory, receipt_sha256, artifacts)
    if native.digest(invocation_path) != invocation_hash:
        raise ValueError("retained batch invocation changed")
    native.write_json(dest / "execution.json", {
        "schema": SCHEMA, "candidate": identity, "selection": selection,
        "scope": "one-local-fresh-batch", "invocation_sha256": invocation_hash,
        "required_check_authority": False, "reuse": {"admissible": False},
        "counts": {"passed": sum(row["passed"] for row in rows), "ignored": len(full["ignored"])},
        "preparation": {"cargo_metadata_invocations": 1, "native_build_preparations": 1},
        "slices": rows, "seconds": {"preparation": preparation_seconds, "slice_discovery": discovery_seconds,
                                   "total": time.monotonic() - started},
    })
    native.announce_receipt(dest / "execution.json")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("-p", "--package", required=True)
    target = parser.add_mutually_exclusive_group()
    target.add_argument("--lib", action="store_true")
    target.add_argument("--test")
    parser.add_argument("--slices", type=int, required=True)
    parser.add_argument("--serial", action="store_true")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    selection = ["--locked", "-p", args.package]
    if args.lib:
        selection.append("--lib")
    elif args.test is not None:
        selection.extend(["--test", args.test])
    return run(Path.cwd(), selection, args.slices, args.output, serial=args.serial)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (KeyError, TypeError, ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"ci-validation-partitions: {error}; no completed batch", file=sys.stderr)
        sys.exit(1)
