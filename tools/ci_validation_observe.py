"""Measure fresh full and selected native executions. Never a required-check authority.

Only the existing package router is observed. The full workspace executes first;
this tool does not replace any existing gate, narrow a required check, or reuse
results across candidates. Unsupported inventory differences fail the experiment.
"""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import time

from ci_validation_execute import (NATIVE_PLATFORMS, completed_details, package_inventory,
                                   receipt_artifact_names, routed_packages, run_packages,
                                   reviewed_units, run_targets, verify_retained_entries)
import ci_validation_plan as planner
import ci_validation_build_inputs as build_inputs
import ci_validation_receipt as receipts
import ci_validation_run as native


SCHEMA = "keld.ci-validation-observation/v1"


def observed_owner_check(changed_paths, units, inventory, compiler):
    """Challenge proposed targets with positive dependencies from the full run.

    Direct compiler evidence can disprove a proposed ownership set. It cannot
    prove the absence of transitive, generated, or runtime-reader dependencies.
    This check belongs to the optional fresh comparison, not CI admission.
    """
    suites = inventory["rust-suites"]
    if (compiler["schema"] != build_inputs.SCHEMA
            or compiler["reuse"]["admissible"] is not False
            or set(compiler["suites"]) != set(suites)):
        raise ValueError("full compiler observation does not match native suite membership")
    expected = {(row["package"], row["target"]["kind"], row["target"]["name"])
                for row in units}
    changed = set(changed_paths)
    observed, missing, unavailable = [], [], []
    for binary, info in sorted(compiler["suites"].items()):
        suite = suites[binary]
        identity = (suite["package-name"], suite["kind"], suite["binary-name"])
        if (info["package"], info["kind"], info["binary_name"]) != identity:
            raise ValueError("full compiler observation has different suite identity")
        direct = info["direct_inputs"]
        if direct["status"] == "observed":
            build_inputs.unavailable_input_paths(direct)
        if (info["status"] != "observed" or direct["status"] != "observed"
                or direct["unavailable_tracked_count"] != 0):
            unavailable.append(binary)
        # Report known positive edges even if the overall observation is incomplete.
        matches = sorted(changed & set(direct["tracked_inputs"]))
        if matches:
            row = {"binary_id": binary, "package": identity[0], "kind": identity[1],
                   "target": identity[2], "matched_paths": matches}
            observed.append(row)
            if identity not in expected:
                missing.append(row)
    return {"scope": "positive-full-native-compiler-ownership",
            "observed_matches": observed, "missing_observed_owners": missing,
            "unavailable_suites": unavailable,
            "status": "incomplete" if missing or unavailable else "no-positive-contradiction",
            "complete_transitive_ownership": False,
            "required_check_authority": False, "reuse": {"admissible": False}}


def observe(root: Path, comparison: dict, output: Path | None, *, xvfb: bool = False,
            local_reviewed_targets: bool = False) -> int:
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
                        comparison=comparison, xvfb=xvfb,
                        record_build_inputs=local_reviewed_targets)
    if status:
        return status
    baseline, inventory, details = completed_details(full, identity, allow_empty=False)
    plan_file = full / "plan.json"
    plan_bytes = plan_file.read_bytes()
    plan_hash = hashlib.sha256(plan_bytes).hexdigest()
    if (baseline["artifacts"]["plan.json"] != plan_hash
            or baseline["invocation"]["comparison_plan"]["sha256"] != plan_hash):
        raise ValueError("full observation plan changed")
    plan = json.loads(plan_bytes)
    units = (reviewed_units(plan, platform)
             if local_reviewed_targets and plan["mode"] == "reviewed-targets" else [])
    ownership = None
    if units:
        ownership = observed_owner_check(
            plan["changed_paths"], units, details["inventory_document"],
            receipts._inventory_json(details["build_inputs"]))
        if ownership["status"] != "no-positive-contradiction":
            native.write_json(destination / "ownership-observation.json", ownership)
            raise ValueError("fresh full observation contradicts or cannot check target ownership")
        status, entries = run_targets(root, destination, identity, units, platform,
                                      xvfb_for=lambda package: xvfb, baseline=inventory,
                                      record_build_inputs=True)
    else:
        names = routed_packages(planner.conservative_plan(plan), platform)
        status, entries = run_packages(root, destination, identity, names,
                                       xvfb_for=lambda package: xvfb, baseline=inventory)
    if status:
        return status
    if native.candidate(root) != identity or native.digest(plan_file) != plan_hash:
        raise ValueError("candidate or plan changed during experiment")
    # Keep the completed comparison bound to the same evidence verified during
    # execution. Later invocations may outlive or change earlier reports.
    if native.digest(full / "receipt.json") != details["receipt_sha256"]:
        raise ValueError("retained full receipt changed")
    full_artifacts = receipt_artifact_names(baseline)
    if set(baseline["artifacts"]) != set(full_artifacts) | {"plan.json"}:
        raise ValueError("retained full receipt has unexpected artifact names")
    for name in full_artifacts:
        if native.digest(full / name) != baseline["artifacts"][name]:
            raise ValueError("retained full artifact changed: " + name)
    verify_retained_entries(destination, entries, targets=bool(units))
    report = {
        "schema": SCHEMA, "role": ("fresh-full-vs-local-reviewed-targets" if units
                                   else "fresh-full-vs-routed-packages"), "advisory_only": True,
        "candidate": identity, "platform": baseline["invocation"]["platform"],
        "plan_sha256": plan_hash, "full_receipt_sha256": details["receipt_sha256"],
        "full_seconds": baseline["seconds"],
        ("units" if units else "packages"): entries,
        "counts": {"full_passed": baseline["outcomes"]["counts"]["passed"],
                   "routed_passed": sum(row["counts"]["passed"] for row in entries),
                   "full_ignored": baseline["outcomes"]["counts"]["ignored"],
                   "routed_ignored": sum(row["counts"]["ignored"] for row in entries)},
        "experiment_seconds": time.monotonic() - started,
        "reuse": {"admissible": False, "reason": "fresh advisory comparison, not admission"},
    }
    publish_observation(destination, report, ownership)
    print(json.dumps({"advisory_only": True, "counts": report["counts"]}, sort_keys=True))
    return 0


def publish_observation(destination: Path, report: dict, ownership=None) -> None:
    if ownership is not None:
        # Publish the standalone success record after the comparison is verified.
        native.write_json(destination / "ownership-observation.json", ownership)
        report = {**report, "ownership_observation": ownership}
    native.write_json(destination / "observation.json", report)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    native.add_comparison_arguments(parser)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--xvfb", action="store_true")
    parser.add_argument("--local-reviewed-targets", action="store_true",
                        help="compare fresh reviewed local targets with the complete fresh inventory")
    args = parser.parse_args()
    comparison = native.comparison_from_options(args)
    if comparison is None:
        raise ValueError("explicit candidate comparison is required")
    return observe(Path.cwd(), comparison, args.output, xvfb=args.xvfb,
                   local_reviewed_targets=args.local_reviewed_targets)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (KeyError, TypeError, ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"ci-validation-observe: {error}; no comparison result", file=sys.stderr)
        sys.exit(1)
