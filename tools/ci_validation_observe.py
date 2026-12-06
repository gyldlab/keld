"""Measure fresh full and routed package executions. Never a required-check authority.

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
                                   routed_packages, run_packages, reviewed_units, run_targets)
import ci_validation_plan as planner
import ci_validation_run as native


SCHEMA = "keld.ci-validation-observation/v1"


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
                        comparison=comparison, xvfb=xvfb)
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
    if units:
        status, entries = run_targets(root, destination, identity, units, platform,
                                      xvfb_for=lambda package: xvfb, baseline=inventory)
    else:
        names = routed_packages(planner.conservative_plan(plan), platform)
        status, entries = run_packages(root, destination, identity, names,
                                       xvfb_for=lambda package: xvfb, baseline=inventory)
    if status:
        return status
    if native.candidate(root) != identity or native.digest(plan_file) != plan_hash:
        raise ValueError("candidate or plan changed during experiment")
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
    native.write_json(destination / "observation.json", report)
    print(json.dumps({"advisory_only": True, "counts": report["counts"]}, sort_keys=True))
    return 0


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
