"""Fresh native execution from the existing candidate router.

This is a native-platform execution component, not a required-check authority.
Explicit local reviewed-target execution is separate from required execution.
It neither enables hosted exclusions nor admits prior results. Special hosted
lanes and every other required check remain independently required.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

import ci_validation_plan as planner
import ci_validation_receipt as outcomes
import ci_validation_run as native


SCHEMA = "keld.ci-validation-package-execution/v1"
TARGET_SCHEMA = "keld.ci-validation-target-execution/v1"
NATIVE_PLATFORMS = {"linux": "ubuntu-latest", "darwin": "macos-latest",
                    "win32": "windows-latest"}
ROUTE_KEYS = ("rust", "check_os", "packages", "ubuntu_packages", "gui")


def ordinary_route(values: dict) -> dict:
    """Normalize only spacing, retaining the existing ordered route."""
    if values["rust"] not in ("true", "false") or values["gui"] not in ("true", "false"):
        raise ValueError("ordinary route must contain explicit Rust and GUI applicability")
    platforms = json.loads(values["check_os"])
    if (not isinstance(platforms, list) or len(platforms) != len(set(platforms))
            or any(value not in planner.PLATFORMS for value in platforms)):
        raise ValueError("invalid ordinary route platforms")
    result = {"rust": values["rust"], "gui": values["gui"], "check_os": platforms}
    for key in ("packages", "ubuntu_packages"):
        names = values[key].split()
        if len(names) != len(set(names)) or any(not planner.IDENTIFIER.fullmatch(name) for name in names):
            raise ValueError("invalid ordinary package route: " + key)
        result[key] = names
    if not set(result["ubuntu_packages"]).issubset(result["packages"]):
        raise ValueError("Ubuntu package route is not a subset")
    return result


def ordinary_invocation(package: str, platform: str, *, hosted_ordinary: bool) -> dict:
    """One command specification for the observer and fresh execution.

    The hosted layout describes only the existing ordinary lane, not a new
    applicability rule. The independently required GUI lane is not completed here.
    """
    if platform not in planner.PLATFORMS or not planner.IDENTIFIER.fullmatch(package):
        raise ValueError("invalid ordinary invocation identity")
    selection = ([] if hosted_ordinary else ["--locked"]) + ["-p", package]
    omitted = None
    if hosted_ordinary and platform == "macos-latest" and package == "keld-host":
        omitted = (package, "no_flag_macos")
        selection.extend(["-E", "!binary(=no_flag_macos)"])
    return {"selection": selection, "xvfb": platform == "ubuntu-latest" and package == "keld-host",
            "omitted_binary": omitted}


def existing_hosted_command(package: str, platform: str) -> list[str]:
    spec = ordinary_invocation(package, platform, hosted_ordinary=True)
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


def completed(directory: Path, identity: dict, *, allow_empty: bool, omitted_binary=None):
    """Reconcile a freshly produced receipt against its actual native reports."""
    receipt, inventory, _ = completed_details(
        directory, identity, allow_empty=allow_empty, omitted_binary=omitted_binary)
    return receipt, inventory


def completed_details(directory: Path, identity: dict, *, allow_empty: bool, omitted_binary=None):
    """Independently verify retained raw reports and return normalized groups."""
    receipt_bytes = (directory / "receipt.json").read_bytes()
    receipt = outcomes._inventory_json(receipt_bytes)
    if (receipt["schema"] != native.SCHEMA or receipt["invocation"]["candidate"] != identity
            or receipt["native_exit_code"] != 0 or receipt["reuse"]["admissible"] is not False):
        raise ValueError("unexpected candidate or incomplete fresh invocation")
    invocation = receipt["invocation"]
    artifacts = ["inventory.json", "junit.xml", "reporting.toml"]
    if invocation.get("build_input_observation") is True:
        artifacts.append("build-inputs.json")
    if invocation.get("preparation") is not None:
        if (invocation["preparation"].get("mode") != "fresh-build-once"
                or invocation.get("build_input_observation") is not True):
            raise ValueError("unsupported fresh preparation receipt")
        artifacts.extend(["cargo-metadata.json", "binaries.json"])
    # Reconcile the exact bytes whose digests are checked. Previously the
    # inventory and JUnit were each read once for hashing and again for parsing.
    snapshots = {}
    for name in artifacts:
        if name in ("inventory.json", "junit.xml", "binaries.json", "build-inputs.json"):
            snapshots[name] = (directory / name).read_bytes()
            digest = hashlib.sha256(snapshots[name]).hexdigest()
        else:
            digest = native.digest(directory / name)
        if receipt["artifacts"][name] != digest:
            raise ValueError("fresh native report changed: " + name)
    inventory = snapshots["inventory.json"]
    if invocation.get("preparation") is not None:
        native.check_prepared_inventory(snapshots["binaries.json"], inventory)
    raw, inspected, verified = outcomes.reconcile_details(
        inventory, snapshots["junit.xml"], 0, allow_empty=allow_empty)
    if receipt["outcomes"] != verified:
        raise ValueError("receipt disagrees with its native reports")
    return receipt, _package_inventory(raw, inspected, omitted_binary), {
        "inventory": inspected, "inventory_document": raw,
        "build_inputs": snapshots.get("build-inputs.json"),
        "receipt_sha256": hashlib.sha256(receipt_bytes).hexdigest(),
    }


def routed_packages(plan: dict, platform: str) -> list[str]:
    if (plan["schema"] != planner.SCHEMA or plan["mode"] != "packages"
            or plan["router_source"] != "existing-router" or plan["result_reuse"] != "unsupported"):
        raise ValueError("execution supports the existing package route only")
    names = []
    for unit in plan["units"]:
        package = unit["package"]
        if (unit["kind"] != "rust-nextest" or unit["target"] != {"kind": "all", "name": "*"}
                or not planner.IDENTIFIER.fullmatch(package)):
            raise ValueError("unexpected whole-package execution unit")
        if platform in unit["platforms"]:
            names.append(package)
    if len(names) != len(set(names)):
        raise ValueError("duplicate routed package")
    return sorted(names)


def existing_route_packages(plan: dict, platform: str) -> list[str]:
    """Require exact agreement with the existing router, retaining its order."""
    selected = routed_packages(plan, platform)
    router = plan["preserved_router"]
    if router["rust"] != "true" or platform not in json.loads(router["check_os"]):
        raise ValueError("no applicable ordinary package lane on this native platform")
    key = "ubuntu_packages" if platform == "ubuntu-latest" else "packages"
    expected = router[key].split()
    if not expected or sorted(expected) != selected:
        raise ValueError("ordinary package units disagree with the existing route")
    return expected


def run_packages(root, destination, identity, names, *, xvfb_for, baseline=None,
                 hosted_platform=None, record_build_inputs=False, build_once=False):
    """Run every supplied whole package fresh; propagate the first native failure."""
    entries = []
    empty = {"suites": set(), "selected": set(), "ignored": set()}
    for package in names:
        if native.candidate(root) != identity:
            raise ValueError("candidate changed between fresh invocations")
        package_path = destination / "packages" / package
        spec = (ordinary_invocation(package, hosted_platform, hosted_ordinary=True)
                if hosted_platform is not None else
                {"selection": ["--locked", "-p", package], "xvfb": xvfb_for(package),
                 "omitted_binary": None})
        options = {"output": package_path, "allow_empty": True, "xvfb": spec["xvfb"]}
        if record_build_inputs or build_once:
            options["record_build_inputs"] = True
        if build_once and hosted_platform is None and not spec["xvfb"]:
            options["build_once"] = True
        status = native.run(root, spec["selection"], **options)
        if status:
            return status, entries
        receipt, actual, details = completed_details(
            package_path, identity, allow_empty=True, omitted_binary=spec["omitted_binary"])
        if set(actual) - {package}:
            raise ValueError("native inventory contains an unexpected package: " + package)
        if baseline is not None and actual.get(package, empty) != baseline.get(package, empty):
            raise ValueError("full/package inventory mismatch: " + package)
        entries.append({"package": package, "receipt_sha256": details["receipt_sha256"],
                        "counts": receipt["outcomes"]["counts"], "seconds": receipt["seconds"]})
        if hosted_platform is not None:
            entries[-1]["separate_undiscovered_suites"] = receipt["outcomes"]["undiscovered_suites"]
        if record_build_inputs or build_once:
            entries[-1]["build_inputs_sha256"] = receipt["artifacts"]["build-inputs.json"]
            entries[-1]["preparation_mode"] = (
                "fresh-build-once" if options.get("build_once") else "ordinary-native")
    return 0, entries


def reviewed_units(plan: dict, platform: str) -> list[dict]:
    """Local developer dispatch of the freshly recomputed reviewed target plan.

    This is not a required-check authority. Whole-package execution remains
    independently required, even if the local target selection succeeds.
    """
    if (plan["schema"] != planner.SCHEMA or plan["mode"] != "reviewed-targets"
            or plan["router_source"] != "existing-router"
            or plan["result_reuse"] != "unsupported"
            or plan["precision"]["eligible"] is not True
            or plan["precision"]["reasons"] != []
            or plan["units"] != plan["precision"]["units"]):
        raise ValueError("no complete reviewed target plan")
    if platform not in planner.PLATFORMS:
        raise ValueError("unsupported native platform")
    fallback = planner.conservative_plan(plan)
    eligible = set(routed_packages(fallback, platform))
    available = {row["package"]: set(row["platforms"]) for row in fallback["units"]}
    result, seen = [], set()
    for row in plan["units"]:
        unit = planner._target({key: row[key] for key in ("package", "target", "platforms")})
        if row["kind"] != "rust-nextest":
            raise ValueError("unsupported reviewed execution unit")
        package, target = unit["package"], unit["target"]
        key = (package, target["kind"], target["name"])
        if row["id"] != "rust-nextest/" + "/".join(key) or key in seen:
            raise ValueError("duplicate or mismatched reviewed target identity")
        if not set(unit["platforms"]).issubset(available.get(package, set())):
            raise ValueError("reviewed target is outside the existing native package route")
        seen.add(key)
        if platform in unit["platforms"]:
            if package not in eligible:
                raise ValueError("reviewed target is outside the existing native package route")
            result.append(row)
    if result:
        existing_route_packages(fallback, platform)
    return result


def run_targets(root, destination, identity, units, platform, *,
                record_build_inputs=False, build_once=False, baseline=None, xvfb_for=None):
    entries = []
    for unit in units:
        if native.candidate(root) != identity:
            raise ValueError("candidate changed between fresh target invocations")
        package, target = unit["package"], unit["target"]
        path = destination / "targets" / package / target["kind"] / target["name"]
        selection = ["--locked", "-p", package]
        selection += ["--lib"] if target["kind"] == "lib" else ["--test", target["name"]]
        xvfb = (xvfb_for(package) if xvfb_for is not None
                else platform == "ubuntu-latest" and package == "keld-host")
        options = {"output": path, "allow_empty": False, "xvfb": xvfb}
        if record_build_inputs or build_once:
            options["record_build_inputs"] = True
        if build_once and not xvfb:
            options["build_once"] = True
        status = native.run(root, selection, **options)
        if status:
            return status, entries
        receipt, actual, details = completed_details(path, identity, allow_empty=False)
        if (set(actual) != {package}
                or len(actual[package]["suites"]) != 1
                or any((kind, name) != (target["kind"], target["name"])
                       for _, kind, name in actual[package]["suites"])
                or not actual[package]["selected"]):
            raise ValueError("native target inventory differs from reviewed target: " + unit["id"])
        if baseline is not None:
            full = baseline.get(package)
            if full is None:
                raise ValueError("reviewed target absent from fresh full inventory")
            suites = {row for row in full["suites"] if row[1:] == (target["kind"], target["name"])}
            binaries = {row[0] for row in suites}
            expected = {"suites": suites, **{
                group: {row for row in full[group] if row[0] in binaries}
                for group in ("selected", "ignored")}}
            if actual[package] != expected:
                raise ValueError("full/target inventory mismatch: " + unit["id"])
        entries.append({"unit": unit["id"], "package": package, "target": target,
                        "selection": selection, "receipt_sha256": details["receipt_sha256"],
                        "counts": receipt["outcomes"]["counts"], "seconds": receipt["seconds"]})
        if record_build_inputs or build_once:
            entries[-1]["build_inputs_sha256"] = receipt["artifacts"]["build-inputs.json"]
            entries[-1]["preparation_mode"] = (
                "fresh-build-once" if options.get("build_once") else "ordinary-native")
    return 0, entries


def execute(root: Path, comparison: dict, output: Path | None, *,
            hosted_ordinary: bool = False, expected_route: dict | None = None,
            record_build_inputs: bool = False, build_once: bool = False,
            local_reviewed_targets: bool = False) -> int:
    started = time.monotonic()
    root = root.resolve()
    if build_once and hosted_ordinary:
        raise ValueError("build-once is not qualified for the existing hosted ordinary layout")
    if local_reviewed_targets and hosted_ordinary:
        raise ValueError("reviewed target execution is not a hosted required-check mode")
    platform = NATIVE_PLATFORMS.get(sys.platform)
    if platform is None:
        raise ValueError("unsupported native package execution platform")
    identity = native.candidate(root)
    if identity["dirty"]:
        raise ValueError("package execution requires a clean checkout")
    plan = planner.build_plan(root, **comparison)
    if (plan["candidate"]["tested_commit"] != identity["commit"]
            or plan["candidate"]["tested_tree"] != identity["committed_tree"]
            or native.candidate(root) != identity):
        raise ValueError("package plan does not match execution candidate")
    units = (reviewed_units(plan, platform)
             if local_reviewed_targets and plan["mode"] == "reviewed-targets" else [])
    # An empty local target selection is not an execution success. Keep the
    # whole-package lane when its current route still requires work.
    names = [] if units else existing_route_packages(planner.conservative_plan(plan), platform)
    if hosted_ordinary:
        if expected_route is None or ordinary_route(expected_route) != ordinary_route(plan["preserved_router"]):
            raise ValueError("existing hosted route is unavailable or disagrees with candidate plan")
    destination = native.allocate_output(root, native.output_path(root, output))
    plan_file = destination / "plan.json"
    native.write_json(plan_file, plan)
    plan_hash = native.digest(plan_file)
    if units:
        status, entries = run_targets(root, destination, identity, units, platform,
                                      record_build_inputs=record_build_inputs, build_once=build_once)
        if status:
            return status
        if (native.candidate(root) != identity or native.digest(plan_file) != plan_hash
                or [entry["unit"] for entry in entries] != [unit["id"] for unit in units]):
            raise ValueError("candidate, plan or completed target set changed")
        report = {"schema": TARGET_SCHEMA, "role": "fresh-local-reviewed-targets",
                  "required_check_authority": False, "candidate": identity,
                  "platform": platform, "plan_sha256": plan_hash, "units": entries,
                  "counts": {"passed": sum(row["counts"]["passed"] for row in entries),
                             "ignored": sum(row["counts"]["ignored"] for row in entries)},
                  "elapsed_seconds": time.monotonic() - started,
                  "reuse": {"admissible": False, "reason": "fresh native execution only"}}
        native.write_json(destination / "execution.json", report)
        print(json.dumps({"required_check_authority": False, "counts": report["counts"]},
                         sort_keys=True))
        return 0
    status, entries = run_packages(
        root, destination, identity, names,
        xvfb_for=lambda name: platform == "ubuntu-latest" and name == "keld-host",
        hosted_platform=platform if hosted_ordinary else None,
        record_build_inputs=record_build_inputs, build_once=build_once)
    if status:
        return status
    if (native.candidate(root) != identity or native.digest(plan_file) != plan_hash
            or [entry["package"] for entry in entries] != names):
        raise ValueError("candidate, plan or completed package set changed")
    report = {
        "schema": SCHEMA, "role": ("fresh-existing-hosted-ordinary-route" if hosted_ordinary
                                   else "fresh-existing-whole-package-route"),
        "required_check_authority": False, "candidate": identity,
        "platform": platform, "plan_sha256": plan_hash, "packages": entries,
        "selection_mode": "conservative-packages",
        "precision_requested": local_reviewed_targets,
        "fallback_reasons": (plan["precision"]["reasons"]
                             or ["no-reviewed-target-on-platform"]
                             if local_reviewed_targets else ["ordinary-package-scope"]),
        "counts": {"passed": sum(row["counts"]["passed"] for row in entries),
                   "ignored": sum(row["counts"]["ignored"] for row in entries)},
        "elapsed_seconds": time.monotonic() - started,
        "reuse": {"admissible": False, "reason": "fresh native execution only"},
    }
    native.write_json(destination / "execution.json", report)
    print(json.dumps({"required_check_authority": False, "counts": report["counts"]},
                     sort_keys=True))
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    native.add_comparison_arguments(parser)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--hosted-ordinary", action="store_true",
                        help="execute the existing ordinary layout; requires matching KELD_TIA route environment")
    parser.add_argument("--record-build-inputs", action="store_true")
    parser.add_argument("--build-once", action="store_true",
                        help="opt-in fresh build preparation for supported local ordinary packages")
    parser.add_argument("--local-reviewed-targets", action="store_true",
                        help="execute reviewed local native targets; retain full package fallback")
    args = parser.parse_args()
    comparison = native.comparison_from_options(args)
    if comparison is None:
        raise ValueError("explicit candidate comparison is required")
    expected = ({key: os.environ["KELD_TIA_" + key.upper()] for key in ROUTE_KEYS}
                if args.hosted_ordinary else None)
    return execute(Path.cwd(), comparison, args.output,
                   hosted_ordinary=args.hosted_ordinary, expected_route=expected,
                   record_build_inputs=args.record_build_inputs, build_once=args.build_once,
                   local_reviewed_targets=args.local_reviewed_targets)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (KeyError, TypeError, ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"ci-validation-execute: {error}; no completed package report", file=sys.stderr)
        sys.exit(1)
