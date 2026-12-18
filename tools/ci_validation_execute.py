"""Verify fresh package reports against the commands in ci.yml."""

import hashlib
import json
from pathlib import Path
import re

import ci_validation_receipt as outcomes
import ci_validation_run as native

IDENTIFIER = re.compile(r"[A-Za-z0-9_][A-Za-z0-9_-]*\Z")
NATIVE_PLATFORMS = {"linux": "ubuntu-latest", "darwin": "macos-latest",
                    "win32": "windows-latest"}


def focused_args(package, target, reporting, cases=None):
    """Discovery and execution share the same package, target and case filters."""
    args = ["-p", package, "--profile", "ci", "--locked", "--tool-config-file", reporting]
    if target["kind"] == "lib":
        # Reviewed library targets use Cargo's default crate name. The
        # Nextest suite ID alone names only the package for a library.
        if target.get("name") != package.replace("-", "_"):
            raise ValueError("unexpected focused library name")
        args.append("--lib")
    elif target["kind"] == "test":
        args.extend(["--test", target["name"]])
    else:
        raise ValueError("unsupported focused test target")
    if cases:
        args.extend(["-E", " | ".join("test(=" + name + ")" for name in sorted(cases))])
    return args


def ordinary_invocation(package: str, platform: str) -> dict:
    """One command specification for the observer and fresh execution.

    The hosted layout describes only the existing ordinary lane, not a new
    applicability rule. The independently required GUI lane is not completed here.
    """
    if platform not in NATIVE_PLATFORMS.values() or not IDENTIFIER.fullmatch(package):
        raise ValueError("invalid ordinary invocation identity")
    selection = ["-p", package]
    omitted = None
    if platform == "macos-latest" and package == "keld-host":
        omitted = (package, "no_flag_macos")
        selection.extend(["-E", "!binary(=no_flag_macos)"])
    return {"selection": selection, "xvfb": platform == "ubuntu-latest" and package == "keld-host",
            "omitted_binary": omitted}


def existing_hosted_command(package: str, platform: str) -> list[str]:
    spec = ordinary_invocation(package, platform)
    selection = spec["selection"]
    prefix = ["xvfb-run", "-a"] if spec["xvfb"] else []
    return [*prefix, "cargo", "nextest", "run", *selection[:2],
            "--profile", "ci", "--no-tests=pass", *selection[2:]]


def package_inventory(inventory: bytes, *, omitted_binary=None) -> dict:
    """Compare binary and case identities, not just passing totals."""
    raw, inspected = outcomes.inventory_details(inventory)
    return _package_inventory(raw, inspected, omitted_binary)


def _package_inventory(raw, inspected, omitted_binary):
    """Project the validated document inside this observation."""
    suites = raw["rust-suites"]
    omitted = inspected["undiscovered_suites"]
    if inspected["filtered"]:
        raise ValueError("package observation requires unfiltered ordinary inventories")
    if omitted_binary is None:
        if omitted:
            raise ValueError("package observation requires unfiltered ordinary inventories")
    else:
        actual = [(suites[row["binary_id"]]["package-name"],
                   suites[row["binary_id"]]["binary-name"],
                   suites[row["binary_id"]]["kind"]) for row in omitted]
        if actual != [(*omitted_binary, "test")]:
            raise ValueError("ordinary split did not retain the exact existing separate test binary")
    result = {}
    for binary, suite in suites.items():
        entry = result.setdefault(suite["package-name"], {"suites": set(), "selected": set(),
                                                          "ignored": set()})
        entry["suites"].add((binary, suite["kind"], suite["binary-name"]))
    for group in ("selected", "ignored"):
        for case in inspected[group]:
            binary = case["binary_id"]
            result[suites[binary]["package-name"]][group].add((binary, case["test_name"]))
    return result


def completed_details(directory: Path, identity: dict, *, allow_empty: bool, omitted_binary=None):
    """Independently verify retained raw reports and return normalized groups."""
    return _completed_details_from_snapshot(
        directory, identity, (directory / "receipt.json").read_bytes(),
        allow_empty=allow_empty, omitted_binary=omitted_binary)


def same_json_values(left, right) -> bool:
    """Compare JSON values without conflating booleans, integers and floats."""
    return (json.dumps(left, sort_keys=True, allow_nan=False)
            == json.dumps(right, sort_keys=True, allow_nan=False))


def _completed_details_from_snapshot(directory: Path, identity: dict, receipt_bytes: bytes, *,
                                     allow_empty: bool, omitted_binary=None):
    receipt = outcomes._inventory_json(receipt_bytes)
    if (receipt["schema"] != native.SCHEMA or receipt["invocation"]["candidate"] != identity
            or type(receipt["native_exit_code"]) is not int or receipt["native_exit_code"] != 0
            or receipt["reuse"]["admissible"] is not False):
        raise ValueError("unexpected candidate or incomplete fresh invocation")
    invocation = receipt["invocation"]
    artifacts = ["inventory.json", "junit.xml", "reporting.toml"]
    if invocation.get("build_input_observation") is True:
        artifacts.append("build-inputs.json")
    # Reconcile the exact bytes whose digests are checked. Previously the
    # inventory and JUnit were each read once for hashing and again for parsing.
    snapshots = {}
    for name in artifacts:
        if name in ("inventory.json", "junit.xml", "build-inputs.json"):
            snapshots[name] = (directory / name).read_bytes()
            digest = hashlib.sha256(snapshots[name]).hexdigest()
        else:
            digest = native.digest(directory / name)
        if receipt["artifacts"][name] != digest:
            raise ValueError("fresh native report changed: " + name)
    inventory = snapshots["inventory.json"]
    raw, inspected, verified = outcomes.reconcile_details(
        inventory, snapshots["junit.xml"], 0, allow_empty=allow_empty)
    # Python equality conflates JSON booleans, integers and integral floats.
    if not same_json_values(receipt["outcomes"], verified):
        raise ValueError("receipt disagrees with its native reports")
    return receipt, _package_inventory(raw, inspected, omitted_binary), {
        "inventory": inspected, "inventory_document": raw,
        "build_inputs": snapshots.get("build-inputs.json"),
        "receipt_sha256": hashlib.sha256(receipt_bytes).hexdigest(),
    }
