"""Fresh native execution from the existing candidate router.

This is a native-platform execution component, not a required-check authority.
Reviewed-target and exact-case execution is a local developer path only. The
mandatory hosted ordinary lane retains its complete existing package scope.
Every invocation runs fresh native tests and never admits prior results. Special
hosted lanes and every other required check remain independently required.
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
import ci_validation_build_inputs as build_inputs
import ci_validation_receipt as outcomes
import ci_validation_run as native


SCHEMA = "keld.ci-validation-package-execution/v1"
TARGET_SCHEMA = "keld.ci-validation-target-execution/v2"
NATIVE_PLATFORMS = {"linux": "ubuntu-latest", "darwin": "macos-latest",
                    "win32": "windows-latest"}
ROUTE_KEYS = ("rust", "check_os", "packages", "ubuntu_packages", "gui")


class TargetInventoryChanged(ValueError):
    """A successful narrow run observed new active cases; rerun the full route."""


def write_diagnostic(message: str) -> None:
    """Emit terminal diagnostics without replacing the command's exit status."""
    stream = sys.stderr
    if stream is None:
        return
    try:
        try:
            descriptor = stream.fileno()
        except (AttributeError, OSError, ValueError):
            print(message, file=stream, flush=True)
        else:
            # Do not leave a buffered write that can fail again at Python exit.
            os.write(descriptor, (message + "\n").encode(
                stream.encoding or "utf-8", errors="backslashreplace"))
    except (OSError, ValueError):
        pass  # The discovery or CLI failure remains authoritative.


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


def package_inventory(inventory: bytes, *, omitted_binary=None, expected_test_cases=None,
                      expected_ignored_test_cases=None, expected_target_ignored_test_cases=None) -> dict:
    """Compare binary and case identities, not just passing totals."""
    raw, inspected = outcomes.inventory_details(inventory)
    return _package_inventory(raw, inspected, omitted_binary, expected_test_cases,
                              expected_ignored_test_cases, expected_target_ignored_test_cases)


def _package_inventory(raw, inspected, omitted_binary, expected_test_cases=None,
                       expected_ignored_test_cases=None, expected_target_ignored_test_cases=None):
    """Project the validated document inside this observation."""
    suites = raw["rust-suites"]
    omitted = inspected["undiscovered_suites"]
    expected = None if expected_test_cases is None else set(planner._test_cases(expected_test_cases))
    if expected is None and (expected_ignored_test_cases is not None
                             or expected_target_ignored_test_cases is not None):
        raise ValueError("ignored target cases require a reviewed complete case set")
    if expected_target_ignored_test_cases is not None and expected_ignored_test_cases is None:
        raise ValueError("full target ignored inventory requires family disposition review")
    if inspected["filtered"] and expected is None:
        raise ValueError("package observation requires unfiltered ordinary inventories")
    if expected is not None:
        selected = {row["test_name"] for row in inspected["selected"]}
        ignored = {row["test_name"] for row in inspected["ignored"]}
        filtered = {row["test_name"] for row in inspected["filtered"]}
        if expected_ignored_test_cases is None:
            if selected | ignored != expected or expected.intersection(filtered):
                raise ValueError("fresh target inventory differs from reviewed test-case identities")
        else:
            expected_ignored = (set() if expected_ignored_test_cases == [] else
                                set(planner._test_cases(expected_ignored_test_cases)))
            if not expected_ignored.issubset(expected):
                raise ValueError("reviewed ignored test cases are outside the owned target")
            if expected_target_ignored_test_cases is not None:
                target_ignored = (set() if expected_target_ignored_test_cases == [] else
                                  set(planner._test_cases(expected_target_ignored_test_cases)))
                if ignored - target_ignored:
                    raise ValueError("newly ignored full-target cases differ from reviewed disposition")
                if target_ignored - ignored:
                    raise TargetInventoryChanged(
                        "target-inventory-changed-after-preflight:previously-ignored-case-became-active")
            if (selected != expected - expected_ignored
                    or not expected_ignored.issubset(ignored)
                    or expected.intersection(filtered)):
                raise ValueError("fresh target inventory or ignored dispositions differ from reviewed test cases")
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


def completed(directory: Path, identity: dict, *, allow_empty: bool, omitted_binary=None,
              expected_test_cases=None, expected_ignored_test_cases=None,
              expected_target_ignored_test_cases=None):
    """Reconcile a freshly produced receipt against its actual native reports."""
    receipt, inventory, _ = completed_details(
        directory, identity, allow_empty=allow_empty, omitted_binary=omitted_binary,
        expected_test_cases=expected_test_cases,
        expected_ignored_test_cases=expected_ignored_test_cases,
        expected_target_ignored_test_cases=expected_target_ignored_test_cases)
    return receipt, inventory


def receipt_artifact_names(receipt: dict) -> list[str]:
    invocation = receipt["invocation"]
    artifacts = ["inventory.json", "junit.xml", "reporting.toml"]
    target_archive = invocation.get("target_archive")
    if target_archive is not None:
        if (not isinstance(target_archive, dict)
                or target_archive.get("path") != "target-archive.tar.zst"
                or not isinstance(target_archive.get("sha256"), str)
                or len(target_archive["sha256"]) != 64
                or receipt["artifacts"].get(target_archive["path"]) != target_archive["sha256"]):
            raise ValueError("native target archive receipt identity is malformed")
        artifacts.append(target_archive["path"])
    if invocation.get("build_input_observation") is True:
        artifacts.append("build-inputs.json")
    if invocation.get("preparation") is not None:
        if (invocation["preparation"].get("mode") != "fresh-build-once"
                or invocation.get("build_input_observation") is not True):
            raise ValueError("unsupported fresh preparation receipt")
        artifacts.extend(["cargo-metadata.json", "binaries.json"])
    return artifacts


def completed_details(directory: Path, identity: dict, *, allow_empty: bool, omitted_binary=None,
                      expected_test_cases=None, expected_ignored_test_cases=None,
                      expected_target_ignored_test_cases=None):
    """Independently verify retained raw reports and return normalized groups."""
    return _completed_details_from_snapshot(
        directory, identity, (directory / "receipt.json").read_bytes(),
        allow_empty=allow_empty, omitted_binary=omitted_binary,
        expected_test_cases=expected_test_cases, expected_ignored_test_cases=expected_ignored_test_cases,
        expected_target_ignored_test_cases=expected_target_ignored_test_cases)


def same_json_values(left, right) -> bool:
    """Compare JSON values without conflating booleans, integers and floats."""
    return (json.dumps(left, sort_keys=True, allow_nan=False)
            == json.dumps(right, sort_keys=True, allow_nan=False))


def _completed_details_from_snapshot(directory: Path, identity: dict, receipt_bytes: bytes, *,
                                     allow_empty: bool, omitted_binary=None, expected_test_cases=None,
                                     expected_ignored_test_cases=None,
                                     expected_target_ignored_test_cases=None):
    receipt = outcomes._inventory_json(receipt_bytes)
    if (receipt["schema"] != native.SCHEMA or receipt["invocation"]["candidate"] != identity
            or type(receipt["native_exit_code"]) is not int or receipt["native_exit_code"] != 0
            or receipt["reuse"]["admissible"] is not False):
        raise ValueError("unexpected candidate or incomplete fresh invocation")
    invocation = receipt["invocation"]
    artifacts = receipt_artifact_names(receipt)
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
    raw, inspected, verified = outcomes.reconcile_details(
        inventory, snapshots["junit.xml"], 0, allow_empty=allow_empty)
    if invocation.get("preparation") is not None:
        prepared = outcomes._inventory_json(snapshots["binaries.json"])
        native.check_prepared_inventory(prepared, raw)
    # Python equality conflates JSON booleans, integers and integral floats.
    if not same_json_values(receipt["outcomes"], verified):
        raise ValueError("receipt disagrees with its native reports")
    return receipt, _package_inventory(raw, inspected, omitted_binary, expected_test_cases,
                                        expected_ignored_test_cases,
                                        expected_target_ignored_test_cases), {
        "inventory": inspected, "inventory_document": raw,
        "build_inputs": snapshots.get("build-inputs.json"),
        "receipt_sha256": hashlib.sha256(receipt_bytes).hexdigest(),
    }


def verify_retained_entries(destination: Path, entries: list[dict], *, targets: bool = False) -> None:
    """Before aggregate completion, recheck the exact earlier verified receipt and its artifacts."""
    for entry in entries:
        package = entry["package"]
        directory = destination / "packages" / package
        if targets:
            target = entry["target"]
            directory = destination / "targets" / package / target["kind"] / target["name"]
        receipt_bytes = (directory / "receipt.json").read_bytes()
        if hashlib.sha256(receipt_bytes).hexdigest() != entry["receipt_sha256"]:
            raise ValueError("retained receipt changed: " + str(directory))
        receipt = outcomes._inventory_json(receipt_bytes)
        artifacts = receipt_artifact_names(receipt)
        if set(artifacts) != set(receipt["artifacts"]):
            raise ValueError("retained receipt has unexpected artifact names: " + str(directory))
        for name in artifacts:
            if native.digest(directory / name) != receipt["artifacts"][name]:
                raise ValueError("retained artifact changed: " + str(directory / name))
        # The runner saves and embeds the same canonical invocation record.
        invocation_path = directory / "invocation.json"
        if native.digest(invocation_path) != native.json_record_digest(receipt["invocation"]):
            raise ValueError("retained artifact changed: " + str(invocation_path))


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
                 hosted_platform=None, record_build_inputs=False, build_once=False,
                 reviewed_fallback=None):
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
        options["expected_identity"] = identity
        status = native.run(root, spec["selection"], **options)
        if status:
            return status, entries
        receipt, actual, details = completed_details(
            package_path, identity, allow_empty=True, omitted_binary=spec["omitted_binary"])
        if set(actual) - {package}:
            raise ValueError("native inventory contains an unexpected package: " + package)
        if reviewed_fallback is not None:
            platform, units = reviewed_fallback
            for unit in units:
                if unit["package"] == package:
                    check_fallback_target(unit, platform, actual.get(package, empty))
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
        unit_value = {key: row[key] for key in ("package", "target", "platforms")}
        unit = planner._target(unit_value)
        if row["kind"] != "rust-nextest":
            raise ValueError("unsupported reviewed execution unit")
        package, target = unit["package"], unit["target"]
        key = (package, target["kind"], target["name"])
        if row["id"] != "rust-nextest/" + "/".join(key) or key in seen:
            raise ValueError("duplicate or mismatched reviewed target identity")
        case_map = row.get("test_cases", {})
        whole_map = row.get("inventory_test_cases", {})
        required_cases = row.get("required_test_cases", {})
        if (not all(isinstance(value, dict) for value in (case_map, whole_map, required_cases))
                or set(case_map) & set(whole_map)
                or set(case_map) | set(whole_map) != set(unit["platforms"])
                or not set(required_cases).issubset(unit["platforms"])
                or set(row.get("ignored_test_cases", {})) != set(case_map)):
            raise ValueError("reviewed target inventory must cover every narrowed and whole-target platform")
        normalized = planner._owner({**unit_value,
            "test_cases": {**case_map, **whole_map},
            "target_ignored_test_cases": row.get("target_ignored_test_cases"),
            "target_inventory": row.get("target_inventory"),
        })
        for target_platform, cases in {**case_map, **whole_map}.items():
            if cases != normalized["test_cases"][target_platform]:
                raise ValueError("reviewed target test-case identities are not canonical")
            if (target_platform in case_map and row["ignored_test_cases"][target_platform]
                    != normalized["ignored_test_cases"][target_platform]):
                raise ValueError("reviewed family ignored cases differ from the full target disposition")
            required = required_cases.get(target_platform, [])
            if required and (required != planner._test_cases(required)
                             or not set(required).issubset(cases)
                             or set(required) & set(normalized["ignored_test_cases"][target_platform])):
                raise ValueError("required reader tests must be canonical active reviewed cases")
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


def unit_inventory_contract(unit, platform):
    cases = unit.get("test_cases", {}).get(platform)
    if cases is None:
        cases = unit.get("inventory_test_cases", {}).get(platform)
    if cases is None:
        return None
    baseline = unit["target_inventory"]["platforms"].get(platform)
    if baseline is None:
        raise ValueError("reviewed target has no native inventory baseline: " + unit["id"])
    ignored = unit["target_ignored_test_cases"][platform]
    return {"package": unit["package"], "target": unit["target"], "platform": platform,
            "baseline": baseline, "family_test_cases": cases,
            "family_ignored_test_cases": sorted(set(cases) & set(ignored)),
            "target_ignored_test_cases": ignored}


def reviewed_case_refusal(contract, required, selected, ignored, filtered):
    missing = required - selected
    if missing:
        reason = ("required-reader-test-ignored:" if missing & ignored else
                  "required-reader-test-filtered:" if missing & filtered else
                  "required-reader-test-not-active:")
        return reason + ",".join(sorted(missing))
    if contract is not None:
        expected = set(contract["family_test_cases"])
        active = expected - set(contract["family_ignored_test_cases"])
        target_ignored = set(contract["target_ignored_test_cases"])
        for reason, cases in (
            ("reviewed-active-test-became-ignored:", active & ignored),
            ("newly-ignored-target-test:", ignored - target_ignored),
            ("reviewed-target-test-case-missing:", (expected | target_ignored) - selected - ignored),
        ):
            if cases:
                return reason + ",".join(sorted(cases))
    return None


def check_fallback_target(unit, platform, inventory):
    """Admit no full-package report that lost a reviewed target's obligations."""
    target = unit["target"]
    matches = {binary for binary, kind, name in inventory["suites"]
               if (kind, name) == (target["kind"], target["name"])}
    if len(matches) != 1:
        raise ValueError("reviewed target missing or ambiguous in full-package fallback: " + unit["id"])
    selected = {name for binary, name in inventory["selected"] if binary in matches}
    ignored = {name for binary, name in inventory["ignored"] if binary in matches}
    # completed_details already refuses filtered whole-package inventories.
    reason = reviewed_case_refusal(
        unit_inventory_contract(unit, platform),
        set(unit.get("required_test_cases", {}).get(platform, [])), selected, ignored, set())
    if reason:
        raise ValueError("reviewed target inventory refused in full-package fallback: " +
                         unit["id"] + ": " + reason)


def preflight_reviewed_targets(root: Path, destination: Path, identity: dict,
                               units: list[dict], platform: str, *,
                               hosted_platform: str | None = None) -> tuple[list[dict], str | None, bool]:
    """Discover complete targets before exact-case execution can narrow them.

    A changed inventory falls back to the existing package route. A reviewed
    active case becoming ignored, a newly ignored case, or a missing reviewed
    case is a hard refusal rather than a successful fallback.
    """
    evidence = []
    fallback_reason = None
    for unit in units:
        package, target = unit["package"], unit["target"]
        narrowed = platform in unit.get("test_cases", {})
        contract = unit_inventory_contract(unit, platform)
        expected = contract["baseline"] if contract else None
        expected_ignored = set(contract["target_ignored_test_cases"]) if contract else set()
        expected_cases = set(contract["family_test_cases"]) if contract else set()
        family_ignored = set(contract["family_ignored_test_cases"]) if contract else set()
        required_cases = set(unit.get("required_test_cases", {}).get(platform, []))
        if narrowed and set(unit["ignored_test_cases"][platform]) != family_ignored:
            return evidence, "family-ignored-case-inventory-mismatch:" + unit["id"], True

        path = destination / "preflight" / package / target["kind"] / target["name"]
        path.parent.mkdir(parents=True, exist_ok=True)
        path.mkdir()
        reporting = path / "reporting.toml"
        native.write_reporting_config(reporting, path / "junit.xml")
        selection = _target_selection(unit, hosted_platform=hosted_platform)
        command = ["cargo", "nextest", "list", "--profile", "ci",
                   "--tool-config-file", "keld-ci:" + reporting.as_posix(),
                   *selection, "--message-format", "json"]
        if native.candidate(root) != identity:
            raise ValueError("candidate changed before reviewed target inventory discovery")
        result = native.run_native(command, cwd=root, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if result.returncode:
            try:
                (path / "discovery.stderr").write_bytes(result.stderr)
            except OSError as error:
                write_diagnostic(f"cannot retain target discovery diagnostic: {error}")
                write_diagnostic(result.stderr.decode("utf-8", errors="replace"))
            evidence.append({"unit": unit["id"], "status": "unavailable",
                             "exit_code": result.returncode,
                             "stderr_sha256": hashlib.sha256(result.stderr).hexdigest()})
            return evidence, "target-inventory-discovery-unavailable:" + unit["id"], True
        if native.candidate(root) != identity:
            raise ValueError("candidate changed during reviewed target inventory discovery")

        try:
            raw, inspected = outcomes.inventory_details(result.stdout)
            suites = raw.get("rust-suites")
            if not isinstance(suites, dict) or len(suites) != 1:
                return evidence, "reviewed-target-suite-missing:" + unit["id"], True
            suite = next(iter(suites.values()))
            if ((suite.get("package-name"), suite.get("kind"), suite.get("binary-name")) !=
                    (package, target["kind"], target["name"])):
                return evidence, "reviewed-target-suite-identity-mismatch:" + unit["id"], True
            if suite.get("status") != "listed" or not suite.get("testcases"):
                return evidence, "reviewed-target-suite-empty-or-skipped:" + unit["id"], True
            actual, inventory_record = outcomes.target_inventory_details(
                raw, package=package, target=target,
                platform=platform, nextest_version=native.NEXTEST_VERSION)
        except (AttributeError, KeyError, TypeError, ValueError) as error:
            evidence.append({"unit": unit["id"], "status": "unavailable",
                             "reason": type(error).__name__ + ": " + str(error)})
            return evidence, "target-inventory-unavailable:" + unit["id"], True
        actual_digest, case_count = actual["sha256"], actual["case_count"]
        actual_selected = {row["test_name"] for row in inspected["selected"]}
        actual_ignored = {row["test_name"] for row in inspected["ignored"]}
        actual_filtered = {row["test_name"] for row in inspected["filtered"]}
        refusal = reviewed_case_refusal(
            contract, required_cases, actual_selected, actual_ignored, actual_filtered)
        if not contract:
            row = {"unit": unit["id"], "status": "whole-target-discovered",
                   "actual_sha256": actual_digest, "actual_case_count": case_count,
                   "selected": len(actual_selected), "ignored": len(actual_ignored),
                   "filtered": len(actual_filtered),
                   "required_test_cases": sorted(required_cases)}
            native.write_json(path / "preflight.json", {"inventory": {**inventory_record, **actual}, **row})
            evidence.append(row)
            if refusal:
                return evidence, refusal, True
            if actual_filtered or inspected["undiscovered_suites"] or not actual_selected:
                return evidence, "whole-reader-target-discovery-incomplete:" + unit["id"], True
            continue
        row = {
            "unit": unit["id"], "status": "matched" if
                actual_digest == expected["sha256"] and case_count == expected["case_count"] else "different",
            "expected_sha256": expected["sha256"], "actual_sha256": actual_digest,
            "expected_case_count": expected["case_count"], "actual_case_count": case_count,
            "selected": len(actual_selected), "ignored": len(actual_ignored),
            "filtered": len(actual_filtered),
            "family_test_cases": sorted(expected_cases),
            "family_ignored_test_cases": sorted(family_ignored),
            "target_ignored_test_cases": sorted(expected_ignored),
        }
        if required_cases:
            row["required_test_cases"] = sorted(required_cases)
        native.write_json(path / "preflight.json", {"inventory": {**inventory_record, **actual}, **row})
        evidence.append(row)
        if refusal:
            return evidence, refusal, True
        if actual_filtered or inspected["undiscovered_suites"]:
            return evidence, "unfiltered-target-discovery-incomplete:" + unit["id"], True
        if (expected_ignored - actual_ignored
                or actual_digest != expected["sha256"]
                or case_count != expected["case_count"]):
            # Do not hide a later missing or ignored obligation merely because
            # an earlier target already requires conservative package scope.
            fallback_reason = fallback_reason or "target-inventory-changed:" + unit["id"]
    return evidence, fallback_reason, False


def _target_selection(unit: dict, *, hosted_platform=None) -> list[str]:
    package, target = unit["package"], unit["target"]
    selection = ([] if hosted_platform is not None else ["--locked"]) + ["-p", package]
    selection += ["--lib"] if target["kind"] == "lib" else ["--test", target["name"]]
    return selection


def run_targets(root, destination, identity, units, platform, *,
                record_build_inputs=False, build_once=False, baseline=None, xvfb_for=None,
                hosted_platform=None):
    entries = []
    tracked_paths = None
    if record_build_inputs:
        tracked_paths = build_inputs.tracked_names(root)
        if native.candidate(root) != identity:
            raise ValueError("candidate changed while capturing target compiler inputs")
    for unit in units:
        if native.candidate(root) != identity:
            raise ValueError("candidate changed between fresh target invocations")
        package, target = unit["package"], unit["target"]
        path = destination / "targets" / package / target["kind"] / target["name"]
        selection = _target_selection(unit, hosted_platform=hosted_platform)
        filters = []
        test_cases = unit.get("test_cases", {}).get(platform)
        ignored_test_cases = unit.get("ignored_test_cases", {}).get(platform)
        required_test_cases = unit.get("required_test_cases", {}).get(platform, [])
        if test_cases is not None:
            test_cases = planner._test_cases(test_cases)
            filters.append("(" + " | ".join(f"test(={name})" for name in test_cases) + ")")
        if hosted_platform == "macos-latest" and package == "keld-host":
            filters.append("!binary(=no_flag_macos)")
        if filters:
            selection += ["-E", " & ".join(filters)]
        xvfb = (xvfb_for(package) if xvfb_for is not None
                else platform == "ubuntu-latest" and package == "keld-host")
        options = {"output": path, "allow_empty": False, "xvfb": xvfb}
        options["expected_identity"] = identity
        if required_test_cases:
            options["required_test_cases"] = required_test_cases
        contract = unit_inventory_contract(unit, platform)
        if contract is not None:
            options["expected_target_inventory"] = contract
        if record_build_inputs or build_once:
            options["record_build_inputs"] = True
        if tracked_paths is not None:
            options["tracked_paths"] = tracked_paths
        archive_preparation = contract is not None or bool(required_test_cases)
        if build_once and not xvfb and not archive_preparation:
            options["build_once"] = True
        try:
            status = native.run(root, selection, **options)
        except native.TargetInventoryMismatch as error:
            raise TargetInventoryChanged("target-inventory-changed-before-execution:" + unit["id"]) from error
        except native.TargetInventoryRefused as error:
            raise ValueError("reviewed target inventory refused before execution: " + unit["id"] + ": " + str(error)) from error
        if status:
            return status, entries
        receipt, actual, details = completed_details(
            path, identity, allow_empty=False, expected_test_cases=test_cases,
            expected_ignored_test_cases=ignored_test_cases,
            expected_target_ignored_test_cases=(
                unit["target_ignored_test_cases"][platform] if test_cases is not None else None))
        if (set(actual) != {package}
                or len(actual[package]["suites"]) != 1
                or any((kind, name) != (target["kind"], target["name"])
                       for _, kind, name in actual[package]["suites"])
                or not actual[package]["selected"]):
            raise ValueError("native target inventory differs from reviewed target: " + unit["id"])
        observed_names = {name for _, name in actual[package]["selected"]}
        if not set(required_test_cases).issubset(observed_names):
            raise ValueError("required reader tests were not selected in fresh execution: " + unit["id"])
        if contract is not None:
            observed_inventory = outcomes.target_inventory(
                details["inventory_document"], package=package, target=target,
                platform=platform, nextest_version=native.NEXTEST_VERSION)
            observed_ignored = {name for _, name in actual[package]["ignored"]}
            if observed_ignored - set(contract["target_ignored_test_cases"]):
                raise ValueError("newly ignored full-target cases differ from reviewed disposition")
            if observed_inventory != contract["baseline"]:
                raise TargetInventoryChanged("target-inventory-changed-after-preflight:" + unit["id"])
        if baseline is not None:
            full = baseline.get(package)
            if full is None:
                raise ValueError("reviewed target absent from fresh full inventory")
            suites = {row for row in full["suites"] if row[1:] == (target["kind"], target["name"])}
            binaries = {row[0] for row in suites}
            expected = {"suites": suites, **{
                group: {row for row in full[group] if row[0] in binaries
                        and (group == "ignored" or test_cases is None or row[1] in test_cases)}
                for group in ("selected", "ignored")}}
            if actual[package] != expected:
                raise ValueError("full/target inventory mismatch: " + unit["id"])
        entries.append({"unit": unit["id"], "package": package, "target": target,
                        "selection": selection, "receipt_sha256": details["receipt_sha256"],
                        "counts": receipt["outcomes"]["counts"], "seconds": receipt["seconds"]})
        if test_cases is not None:
            entries[-1]["test_cases"] = test_cases
            entries[-1]["ignored_test_cases"] = sorted(ignored_test_cases)
        if required_test_cases:
            entries[-1]["required_test_cases"] = required_test_cases
        if record_build_inputs or build_once:
            entries[-1]["build_inputs_sha256"] = receipt["artifacts"]["build-inputs.json"]
            entries[-1]["preparation_mode"] = (
                "fresh-target-archive" if archive_preparation else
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
    if hosted_ordinary and local_reviewed_targets:
        raise ValueError("hosted ordinary execution must retain the complete existing package scope")
    platform = NATIVE_PLATFORMS.get(sys.platform)
    if platform is None:
        raise ValueError("unsupported native package execution platform")
    identity = native.candidate(root)
    if identity["dirty"]:
        raise ValueError("package execution requires a clean checkout")
    plan = planner.build_plan(root, **comparison, require_local_coverage=not hosted_ordinary)
    if (plan["candidate"]["tested_commit"] != identity["commit"]
            or plan["candidate"]["tested_tree"] != identity["committed_tree"]
            or native.candidate(root) != identity):
        raise ValueError("package plan does not match execution candidate")
    units = (reviewed_units(plan, platform)
             if local_reviewed_targets and plan["mode"] == "reviewed-targets" else [])
    if hosted_ordinary:
        if expected_route is None or ordinary_route(expected_route) != ordinary_route(plan["preserved_router"]):
            raise ValueError("existing hosted route is unavailable or disagrees with candidate plan")
    destination = native.allocate_output(root, native.output_path(root, output))
    target_preflight = []
    target_fallback_reason = None
    reviewed_fallback = None
    if units and local_reviewed_targets:
        target_preflight, target_fallback_reason, hard_failure = preflight_reviewed_targets(
            root, destination, identity, units, platform,
            hosted_platform=platform if hosted_ordinary else None)
        if hard_failure:
            message = "reviewed target inventory refused: " + str(target_fallback_reason)
            # The terminal discovery record carries an exit status only when
            # Nextest itself failed. Semantic refusals still use the CLI error.
            exit_code = target_preflight[-1].get("exit_code") if target_preflight else None
            if exit_code:
                write_diagnostic(f"ci-validation-execute: {message}; no completed package report")
                return native.process_status(exit_code)
            raise ValueError(message)
        if target_fallback_reason:
            # No target has executed yet. Preserve the original router's full
            # package obligations when the reviewed inventory is stale or unknown.
            reviewed_fallback = (platform, units)
            units = []
    # An empty local target selection is not an execution success. Keep the
    # whole-package lane when discovery, identity or disposition cannot be proved.
    names = [] if units else existing_route_packages(planner.conservative_plan(plan), platform)
    plan_file = destination / "plan.json"
    native.write_json(plan_file, plan)
    plan_hash = native.digest(plan_file)
    if units:
        try:
            status, entries = run_targets(root, destination, identity, units, platform,
                                          record_build_inputs=record_build_inputs, build_once=build_once,
                                          xvfb_for=lambda package: platform == "ubuntu-latest" and package == "keld-host",
                                          hosted_platform=platform if hosted_ordinary else None)
        except TargetInventoryChanged as error:
            # A new active case appeared after preflight but before the narrowed
            # execution receipt. Keep every obligation, including later units
            # that never reached target execution, in the fresh package evidence.
            target_fallback_reason = str(error)
            reviewed_fallback = (platform, units)
            units = []
            names = existing_route_packages(planner.conservative_plan(plan), platform)
        else:
            if status:
                return status
            if (native.candidate(root) != identity or native.digest(plan_file) != plan_hash
                    or [entry["unit"] for entry in entries] != [unit["id"] for unit in units]):
                raise ValueError("candidate, plan or completed target set changed")
            verify_retained_entries(destination, entries, targets=True)
            report = {"schema": TARGET_SCHEMA,
                      "role": "fresh-hosted-reviewed-targets" if hosted_ordinary else "fresh-local-reviewed-targets",
                      "required_check_authority": False, "candidate": identity,
                      "platform": platform, "plan_sha256": plan_hash,
                      "preflight": target_preflight, "units": entries,
                      "origin": {key: os.environ.get(key) for key in (
                          "GITHUB_REPOSITORY", "GITHUB_RUN_ID", "GITHUB_RUN_ATTEMPT", "GITHUB_JOB")},
                      "counts": {"passed": sum(row["counts"]["passed"] for row in entries),
                                 "ignored": sum(row["counts"]["ignored"] for row in entries)},
                      "elapsed_seconds": time.monotonic() - started,
                      "reuse": {"admissible": False, "reason": "fresh native execution only"}}
            native.write_json(destination / "execution.json", report)
            print(json.dumps({"required_check_authority": False, "role": report["role"],
                              "units": [row["unit"] for row in entries], "counts": report["counts"],
                              "plan_sha256": plan_hash},
                             sort_keys=True))
            return 0
    status, entries = run_packages(
        root, destination, identity, names,
        xvfb_for=lambda name: platform == "ubuntu-latest" and name == "keld-host",
        hosted_platform=platform if hosted_ordinary else None,
        record_build_inputs=record_build_inputs, build_once=build_once,
        reviewed_fallback=reviewed_fallback)
    if status:
        return status
    if (native.candidate(root) != identity or native.digest(plan_file) != plan_hash
            or [entry["package"] for entry in entries] != names):
        raise ValueError("candidate, plan or completed package set changed")
    verify_retained_entries(destination, entries)
    report = {
        "schema": SCHEMA, "role": ("fresh-existing-hosted-ordinary-route" if hosted_ordinary
                                   else "fresh-existing-whole-package-route"),
        "required_check_authority": False, "candidate": identity,
        "platform": platform, "plan_sha256": plan_hash, "packages": entries,
        "selection_mode": "conservative-packages",
        "precision_requested": local_reviewed_targets,
        "fallback_reasons": ([target_fallback_reason] if target_fallback_reason else
                             (plan["precision"]["reasons"]
                              or ["no-reviewed-target-on-platform"]
                              if local_reviewed_targets else ["ordinary-package-scope"])),
        "preflight": target_preflight,
        "counts": {"passed": sum(row["counts"]["passed"] for row in entries),
                   "ignored": sum(row["counts"]["ignored"] for row in entries)},
        "elapsed_seconds": time.monotonic() - started,
        "reuse": {"admissible": False, "reason": "fresh native execution only"},
    }
    report["planned_mode"] = plan["mode"] if plan is not None else "packages"
    report["execution_mode"] = "reviewed-targets" if units else "packages"
    report["mode"] = report["execution_mode"]
    if target_preflight:
        report["target_preflight"] = target_preflight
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
        write_diagnostic(f"ci-validation-execute: {error}; no completed package report")
        sys.exit(1)
