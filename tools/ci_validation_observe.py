"""Measure fresh full and routed package executions. Never a required-check authority.

Only the existing package router is observed. The full workspace executes first;
this tool does not replace any existing gate, narrow a required check, or reuse
results across candidates. Unsupported inventory differences fail the experiment.
"""

import argparse
import json
from pathlib import Path
import subprocess
import sys
import time

import ci_validation_plan as planner
import ci_validation_receipt as outcomes
import ci_validation_run as native


SCHEMA = "keld.ci-validation-observation/v1"
NATIVE_PLATFORMS = {"linux": "ubuntu-latest", "darwin": "macos-latest",
                    "win32": "windows-latest"}


def completed(directory: Path, identity: dict, *, allow_empty: bool):
    """Read this experiment's fresh output; reconcile the actual native reports."""
    receipt = json.loads((directory / "receipt.json").read_text(encoding="utf-8"))
    if (receipt["schema"] != native.SCHEMA or receipt["invocation"]["candidate"] != identity
            or receipt["native_exit_code"] != 0 or receipt["reuse"]["admissible"] is not False):
        raise ValueError("unexpected candidate or incomplete fresh invocation")
    for name in ("inventory.json", "junit.xml", "reporting.toml"):
        if receipt["artifacts"][name] != native.digest(directory / name):
            raise ValueError("fresh native report changed: " + name)
    inventory = (directory / "inventory.json").read_bytes()
    verified = outcomes.reconcile(inventory, (directory / "junit.xml").read_bytes(),
                                  0, allow_empty=allow_empty)
    if receipt["outcomes"] != verified:
        raise ValueError("receipt disagrees with its native reports")
    return receipt, package_inventory(inventory)


def package_inventory(inventory: bytes) -> dict:
    """Compare full binary and case identities, not just passing totals."""
    inspected = outcomes.inspect_inventory(inventory)
    if inspected["filtered"] or inspected["undiscovered_suites"]:
        raise ValueError("package observation requires unfiltered ordinary inventories")
    suites = json.loads(inventory)["rust-suites"]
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


def routed_packages(plan: dict, platform: str) -> list[str]:
    if (plan["schema"] != planner.SCHEMA or plan["mode"] != "packages"
            or plan["router_source"] != "existing-router" or plan["result_reuse"] != "unsupported"):
        raise ValueError("observation supports the existing package route only")
    names = []
    for unit in plan["units"]:
        package = unit["package"]
        if (unit["kind"] != "rust-nextest" or unit["target"] != {"kind": "all", "name": "*"}
                or not planner.IDENTIFIER.fullmatch(package)):
            raise ValueError("unexpected package observation unit")
        if platform in unit["platforms"]:
            names.append(package)
    if len(names) != len(set(names)):
        raise ValueError("duplicate routed package")
    return sorted(names)


def observe(root: Path, comparison: dict, output: Path | None, *, xvfb: bool = False) -> int:
    started = time.monotonic()
    root = root.resolve()
    platform = NATIVE_PLATFORMS.get(sys.platform)
    if platform is None:
        raise ValueError("unsupported native observation platform")
    identity = native.candidate(root)
    if identity["dirty"]:
        raise ValueError("package observation requires a clean checkout")
    destination = native.allocate_output(root, native.output_path(root, output))
    full = destination / "full"
    status = native.run(root, ["--locked", "--workspace"], output=full,
                        comparison=comparison, xvfb=xvfb)
    if status:
        return status
    baseline, inventory = completed(full, identity, allow_empty=False)
    plan_file = full / "plan.json"
    plan_hash = native.digest(plan_file)
    if (baseline["artifacts"]["plan.json"] != plan_hash
            or baseline["invocation"]["comparison_plan"]["sha256"] != plan_hash):
        raise ValueError("full observation plan changed")
    plan = json.loads(plan_file.read_text(encoding="utf-8"))
    names = routed_packages(plan, platform)
    entries = []
    empty = {"suites": set(), "selected": set(), "ignored": set()}
    for package in names:
        if native.candidate(root) != identity:
            raise ValueError("candidate changed between fresh invocations")
        package_path = destination / "packages" / package
        status = native.run(root, ["--locked", "-p", package], output=package_path,
                            allow_empty=True, xvfb=xvfb)
        if status:
            return status
        receipt, actual = completed(package_path, identity, allow_empty=True)
        if (set(actual) - {package}
                or actual.get(package, empty) != inventory.get(package, empty)):
            raise ValueError("full/package inventory mismatch: " + package)
        entries.append({"package": package, "receipt_sha256": native.digest(package_path / "receipt.json"),
                        "counts": receipt["outcomes"]["counts"], "seconds": receipt["seconds"]})
    if native.candidate(root) != identity or native.digest(plan_file) != plan_hash:
        raise ValueError("candidate or plan changed during experiment")
    report = {
        "schema": SCHEMA, "role": "fresh-full-vs-routed-packages", "advisory_only": True,
        "candidate": identity, "platform": baseline["invocation"]["platform"],
        "plan_sha256": plan_hash, "full_receipt_sha256": native.digest(full / "receipt.json"),
        "full_seconds": baseline["seconds"], "packages": entries,
        "counts": {"full_passed": baseline["outcomes"]["counts"]["passed"],
                   "routed_passed": sum(row["counts"]["passed"] for row in entries),
                   "full_ignored": baseline["outcomes"]["counts"]["ignored"],
                   "routed_ignored": sum(row["counts"]["ignored"] for row in entries)},
        "experiment_seconds": time.monotonic() - started,
        "reuse": {"admissible": False, "reason": "fresh advisory comparison, not admission"},
    }
    native.write_json(destination / "observation.json", report)
    print(json.dumps({"advisory_only": True, "counts": report["counts"]}, sort_keys=True))
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    native.add_comparison_arguments(parser)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--xvfb", action="store_true")
    args = parser.parse_args()
    comparison = native.comparison_from_options(args)
    if comparison is None:
        raise ValueError("explicit candidate comparison is required")
    return observe(Path.cwd(), comparison, args.output, xvfb=args.xvfb)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (KeyError, TypeError, ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"ci-validation-observe: {error}; no comparison result", file=sys.stderr)
        sys.exit(1)
