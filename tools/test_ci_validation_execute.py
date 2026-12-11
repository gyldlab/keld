"""Existing-package execution contracts; no required-check or reuse admission."""

import json
import hashlib
import copy
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import xml.etree.ElementTree as ET

import ci_inputs
import ci_validation_execute as execute
import ci_validation_plan as planner
import test_ci_validation_receipt as fixture


def plan():
    return {
        "schema": planner.SCHEMA, "mode": "packages", "router_source": "existing-router",
        "result_reuse": "unsupported",
        "preserved_router": {"rust": "true", "check_os": '["ubuntu-latest","windows-latest"]',
                             "packages": "beta alpha", "ubuntu_packages": "alpha"},
        "units": [
            {"package": "alpha", "kind": "rust-nextest", "target": {"kind": "all", "name": "*"},
             "platforms": ["ubuntu-latest", "windows-latest"]},
            {"package": "beta", "kind": "rust-nextest", "target": {"kind": "all", "name": "*"},
             "platforms": ["windows-latest"]},
        ],
    }


def single_case_inventory(package):
    return {"rust-build-meta": {}, "test-count": 1, "rust-suites": {
        package: {"binary-id": package, "binary-name": package, "package-name": package,
                  "kind": "lib", "status": "listed", "testcases": {
                      "module::case": {"kind": "test", "ignored": False,
                                       "filter-match": {"status": "matches"}}}}}}


def reviewed_unit(package):
    target = {"kind": "lib", "name": package}
    platform = "windows-latest"
    baseline = execute.outcomes.target_inventory(
        single_case_inventory(package), package=package, target=target, platform=platform,
        nextest_version=execute.native.NEXTEST_VERSION)
    return {"id": f"rust-nextest/{package}/lib/{package}", "kind": "rust-nextest",
            "package": package, "target": target, "platforms": [platform],
            "test_cases": {platform: ["module::case"]}, "ignored_test_cases": {platform: []},
            "target_ignored_test_cases": {platform: []},
            "target_inventory": {"schema": planner.TARGET_INVENTORY_SCHEMA,
                                 "nextest_version": planner.TARGET_INVENTORY_NEXTTEST_VERSION,
                                 "profile": planner.TARGET_INVENTORY_PROFILE,
                                 "platforms": {platform: baseline}}}


def write_fixture_receipt(path, identity, package, *, archived=False):
    path.mkdir(parents=True)
    junit = (f'<testsuites tests="1" failures="0" errors="0">'
             f'<testsuite name="{package}" tests="1" failures="0" errors="0">'
             f'<testcase name="module::case" classname="{package}"/>'
             '</testsuite></testsuites>').encode()
    files = {"inventory.json": json.dumps(single_case_inventory(package)).encode(),
             "junit.xml": junit, "reporting.toml": b"fixture"}
    invocation = {"candidate": identity}
    if archived:
        files["target-archive.tar.zst"] = b"fixture archive bytes"
        invocation["target_archive"] = {"path": "target-archive.tar.zst",
                                        "sha256": hashlib.sha256(files["target-archive.tar.zst"]).hexdigest()}
    for name, raw in files.items():
        (path / name).write_bytes(raw)
    receipt = {"schema": execute.native.SCHEMA, "native_exit_code": 0,
               "invocation": invocation, "reuse": {"admissible": False}, "seconds": {},
               "artifacts": {name: hashlib.sha256(raw).hexdigest() for name, raw in files.items()},
               "outcomes": execute.outcomes.reconcile(files["inventory.json"], junit, 0)}
    execute.native.write_json(path / "invocation.json", invocation)
    execute.native.write_json(path / "receipt.json", receipt)


class JsonValueTests(unittest.TestCase):
    def test_json_numeric_types_are_not_equivalent(self):
        self.assertTrue(execute.same_json_values({"count": 2}, {"count": 2}))
        self.assertFalse(execute.same_json_values({"count": 2}, {"count": 2.0}))
        self.assertFalse(execute.same_json_values({"count": 1}, {"count": True}))

    def test_completed_details_reads_the_input_snapshot_once(self):
        raw = b'{"status":"ordinary"}'
        directory = Path("ordinary")
        receipt_path = directory / "receipt.json"
        with (patch.object(Path, "read_bytes", autospec=True, return_value=raw) as read,
              patch.object(execute, "_completed_details_from_snapshot", return_value="verified") as verify):
            self.assertEqual(execute.completed_details(directory, {}, allow_empty=True), "verified")
        read.assert_called_once_with(receipt_path)
        self.assertEqual(verify.call_args.args, (directory, {}, raw))
        self.assertTrue(verify.call_args.kwargs["allow_empty"])


class ExecutionTests(unittest.TestCase):
    def test_completed_details_reconciles_the_verified_report_bytes(self):
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            identity = {"commit": "ordinary-fixture"}
            files = {"inventory.json": json.dumps(fixture.native_inventory()).encode(),
                     "junit.xml": fixture.JUNIT.encode(), "reporting.toml": b"fixture"}
            for name, raw in files.items():
                (directory / name).write_bytes(raw)
            receipt = {"schema": execute.native.SCHEMA, "native_exit_code": 0,
                       "invocation": {"candidate": identity}, "reuse": {"admissible": False},
                       "artifacts": {name: hashlib.sha256(raw).hexdigest()
                                     for name, raw in files.items()},
                       "outcomes": execute.outcomes.reconcile(files["inventory.json"],
                                                              files["junit.xml"], 0)}
            execute.native.write_json(directory / "receipt.json", receipt)
            reads = {directory / name: 0 for name in ("inventory.json", "junit.xml")}
            original_open = Path.open

            def open_once(path, *args, **kwargs):
                if path in reads:
                    reads[path] += 1
                    self.assertEqual(reads[path], 1, f"report reopened: {path.name}")
                return original_open(path, *args, **kwargs)

            with patch.object(Path, "open", open_once):
                actual, projection, details = execute.completed_details(
                    directory, identity, allow_empty=False)
            self.assertEqual(set(reads.values()), {1})
            self.assertEqual(actual, receipt)
            self.assertEqual(projection["fixture"]["selected"], {("fixture", "alpha"), ("fixture", "beta")})
            self.assertEqual(details["inventory"], execute.outcomes.inspect_inventory(files["inventory.json"]))
            self.assertEqual(details["inventory_document"], fixture.native_inventory())
            self.assertIsNone(details["build_inputs"])
            self.assertEqual(details["receipt_sha256"],
                             hashlib.sha256((directory / "receipt.json").read_bytes()).hexdigest())
            self.assertEqual(execute.completed(directory, identity, allow_empty=False), (actual, projection))
            # The unchanged native reports must also agree with the stored summary.
            inconsistent = copy.deepcopy(receipt)
            inconsistent["outcomes"]["counts"]["passed"] += 1
            (directory / "receipt.json").write_text(json.dumps(inconsistent), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "receipt disagrees with its native reports"):
                execute.completed_details(directory, identity, allow_empty=False)
            (directory / "receipt.json").write_text(json.dumps(receipt), encoding="utf-8")
            (directory / "junit.xml").write_bytes(files["junit.xml"] + b"\n")
            with self.assertRaisesRegex(ValueError, "fresh native report changed"):
                execute.completed_details(directory, identity, allow_empty=False)

    def test_completed_details_accepts_only_the_exact_reviewed_fresh_case_subset(self):
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            identity = {"commit": "ordinary-fixture"}
            inventory_document = fixture.native_inventory()
            inventory_document["rust-suites"]["fixture"]["testcases"]["beta"]["filter-match"] = {
                "status": "mismatch", "reason": "test filter"}
            inventory = json.dumps(inventory_document, sort_keys=True).encode()
            junit_root = ET.fromstring(fixture.JUNIT)
            suite = junit_root.find("testsuite")
            for case in list(suite):
                if case.tag == "testcase" and case.get("name") == "beta":
                    suite.remove(case)
            junit_root.set("tests", "2")
            suite.set("tests", "2")
            junit = ET.tostring(junit_root, encoding="unicode").encode()
            reporting = b"fixture reporting configuration"
            for name, raw in (("inventory.json", inventory), ("junit.xml", junit),
                              ("reporting.toml", reporting)):
                (directory / name).write_bytes(raw)
            outcomes = execute.outcomes.reconcile(inventory, junit, 0)
            receipt = {"schema": execute.native.SCHEMA, "native_exit_code": 0,
                       "invocation": {"candidate": identity}, "reuse": {"admissible": False},
                       "artifacts": {name: hashlib.sha256(raw).hexdigest()
                                     for name, raw in (("inventory.json", inventory),
                                                       ("junit.xml", junit),
                                                       ("reporting.toml", reporting))},
                       "outcomes": outcomes}
            execute.native.write_json(directory / "receipt.json", receipt)
            receipt_actual, projection, details = execute.completed_details(
                directory, identity, allow_empty=False, expected_test_cases=["alpha", "gamma"],
                expected_ignored_test_cases=["gamma"],
                expected_target_ignored_test_cases=["gamma"])
            self.assertEqual(receipt_actual["outcomes"], outcomes)
            self.assertEqual(projection["fixture"]["selected"], {("fixture", "alpha")})
            self.assertEqual(projection["fixture"]["ignored"], {("fixture", "gamma")})
            self.assertEqual(details["inventory"]["filtered"], [
                {"binary_id": "fixture", "test_name": "beta", "reason": "test filter"}])
            with self.assertRaisesRegex(ValueError, "inventory or ignored dispositions"):
                execute.completed_details(
                    directory, identity, allow_empty=False,
                    expected_test_cases=["alpha", "beta", "gamma"],
                    expected_ignored_test_cases=["gamma"],
                    expected_target_ignored_test_cases=["gamma"])

    def test_shared_existing_hosted_command_specification(self):
        self.assertEqual(execute.existing_hosted_command("ordinary", "windows-latest"),
                         ["cargo", "nextest", "run", "-p", "ordinary", "--profile", "ci", "--no-tests=pass"])
        self.assertEqual(execute.ordinary_invocation("keld-host", "ubuntu-latest", hosted_ordinary=True),
                         {"selection": ["-p", "keld-host"], "xvfb": True, "omitted_binary": None})
        self.assertEqual(execute.ordinary_invocation("keld-host", "macos-latest", hosted_ordinary=True),
                         {"selection": ["-p", "keld-host", "-E", "!binary(=no_flag_macos)"],
                          "xvfb": False, "omitted_binary": ("keld-host", "no_flag_macos")})
        self.assertEqual(execute.ordinary_invocation("keld-host", "macos-latest", hosted_ordinary=False),
                         {"selection": ["--locked", "-p", "keld-host"], "xvfb": False, "omitted_binary": None})

    def test_only_exact_existing_separate_binary_is_undiscovered(self):
        def inventory(name, package="keld-host", kind="test"):
            return json.dumps({"rust-build-meta": {}, "test-count": 0, "rust-suites": {
                "keld-host::no_flag_macos": {
                    "binary-id": "keld-host::no_flag_macos", "binary-name": name,
                    "package-name": package, "kind": kind, "status": "skipped", "testcases": {}
                }}}).encode()
        value = inventory("no_flag_macos")
        result = execute.package_inventory(value, omitted_binary=("keld-host", "no_flag_macos"))
        self.assertEqual(result["keld-host"]["selected"], set())
        for variant in (inventory("another"), inventory("no_flag_macos", package="another"),
                        inventory("no_flag_macos", kind="lib"),
                        b'{"rust-build-meta":{},"test-count":0,"rust-suites":{}}'):
            with self.subTest(variant=variant), self.assertRaisesRegex(ValueError, "exact existing separate"):
                execute.package_inventory(variant, omitted_binary=("keld-host", "no_flag_macos"))
        with self.assertRaisesRegex(ValueError, "unfiltered ordinary inventories"):
            execute.package_inventory(value)

    def test_existing_route_order_and_platform(self):
        self.assertEqual(execute.existing_route_packages(plan(), "windows-latest"), ["beta", "alpha"])
        self.assertEqual(execute.existing_route_packages(plan(), "ubuntu-latest"), ["alpha"])
        with self.assertRaisesRegex(ValueError, "no applicable"):
            execute.existing_route_packages(plan(), "macos-latest")

    def test_incomplete_or_narrowed_plan_is_refused(self):
        value = plan()
        value["units"].pop()
        with self.assertRaisesRegex(ValueError, "disagree"):
            execute.existing_route_packages(value, "windows-latest")
        value = plan()
        value["mode"] = "reviewed-targets"
        with self.assertRaisesRegex(ValueError, "existing package route"):
            execute.existing_route_packages(value, "windows-latest")

    def test_reviewed_target_dispatch_checks_native_obligation_and_identity(self):
        value = plan()
        fallback = value["units"]
        unit = {"id": "rust-nextest/alpha/lib/alpha", "kind": "rust-nextest",
                "package": "alpha", "target": {"kind": "lib", "name": "alpha"},
                "platforms": ["ubuntu-latest", "windows-latest"],
                "test_cases": {"ubuntu-latest": ["module::case"],
                               "windows-latest": ["module::case"]},
                "ignored_test_cases": {"ubuntu-latest": [], "windows-latest": []},
                "target_ignored_test_cases": {"ubuntu-latest": [], "windows-latest": []},
                "target_inventory": {"schema": planner.TARGET_INVENTORY_SCHEMA,
                                     "nextest_version": planner.TARGET_INVENTORY_NEXTTEST_VERSION,
                                     "profile": planner.TARGET_INVENTORY_PROFILE,
                                     "platforms": {"ubuntu-latest": {"case_count": 1, "sha256": "a" * 64},
                                                   "windows-latest": {"case_count": 1, "sha256": "b" * 64}}}}
        value.update(mode="reviewed-targets", units=[unit], fallback_units=fallback,
                     precision={"eligible": True, "reasons": [], "units": [unit]})
        self.assertEqual(execute.reviewed_units(value, "windows-latest"), [unit])
        self.assertEqual(execute.reviewed_units(value, "macos-latest"), [])
        for changed in (
                dict(unit, id="wrong"),
                dict(unit, platforms=["macos-latest"]),
                dict(unit, target={"kind": "lib", "name": ""})):
            bad = dict(value, units=[changed],
                       precision={"eligible": True, "reasons": [], "units": [changed]})
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                execute.reviewed_units(bad, "windows-latest")
        for cases in ([], ["module::case", "module::case"], ["module::case | test(=other)"]):
            changed = dict(unit, test_cases={platform: cases for platform in unit["platforms"]})
            bad = dict(value, units=[changed],
                       precision={"eligible": True, "reasons": [], "units": [changed]})
            with self.subTest(cases=cases), self.assertRaises(ValueError):
                execute.reviewed_units(bad, "windows-latest")
    def test_hosted_ordinary_execution_refuses_reviewed_target_dispatch(self):
        with self.assertRaisesRegex(ValueError, "complete existing package scope"):
            execute.execute(Path("."), {}, None, hosted_ordinary=True,
                            expected_route={}, local_reviewed_targets=True)

    def test_reviewed_target_native_failure_propagates(self):
        unit = {"id": "rust-nextest/alpha/test/basic", "package": "alpha",
                "target": {"kind": "test", "name": "basic"}}
        identity = {"commit": "fixture"}
        with patch.object(execute.native, "candidate", return_value=identity), \
                patch.object(execute.native, "run", return_value=100) as run, \
                patch.object(execute, "completed_details") as completed:
            status, entries = execute.run_targets(Path("."), Path("output"), identity, [unit],
                                                  "windows-latest")
            self.assertEqual((status, entries), (100, []))
            run.assert_called_once_with(Path("."), ["--locked", "-p", "alpha", "--test", "basic"],
                                        output=Path("output/targets/alpha/test/basic"),
                                        allow_empty=False, xvfb=False, expected_identity=identity)
            completed.assert_not_called()

    def test_all_target_inventories_preflight_before_any_narrowed_test_runs(self):
        value = plan()
        fallback = value["units"]
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40, "dirty": False}

        def target_unit(package, name, case):
            target = {"kind": "lib", "name": name}
            inventory = {"rust-build-meta": {}, "test-count": 1, "rust-suites": {
                package: {"binary-id": package, "binary-name": name, "package-name": package,
                          "kind": "lib", "status": "listed", "testcases": {
                              case: {"kind": "test", "ignored": False,
                                     "filter-match": {"status": "matches"}}}}}}
            digest = execute.outcomes.target_inventory(
                inventory, package=package, target=target, platform="windows-latest",
                nextest_version=execute.native.NEXTEST_VERSION)
            return {"id": f"rust-nextest/{package}/lib/{name}", "kind": "rust-nextest",
                    "package": package, "target": target,
                    "platforms": ["windows-latest"],
                    "test_cases": {"windows-latest": [case]},
                    "ignored_test_cases": {"windows-latest": []},
                    "target_ignored_test_cases": {"windows-latest": []},
                    "target_inventory": {"schema": planner.TARGET_INVENTORY_SCHEMA,
                                         "nextest_version": planner.TARGET_INVENTORY_NEXTTEST_VERSION,
                                         "profile": planner.TARGET_INVENTORY_PROFILE,
                                         "platforms": {"windows-latest": digest}},
                    "inventory": inventory}

        first = target_unit("alpha", "alpha", "module::alpha")
        second = target_unit("beta", "beta", "module::beta")
        changed_second = target_unit("beta", "beta", "module::beta")
        changed_second["inventory"]["rust-suites"]["beta"]["testcases"]["new_case"] = {
            "kind": "test", "ignored": False, "filter-match": {"status": "matches"}}
        changed_second["inventory"]["test-count"] = 2
        units = [{key: value for key, value in first.items() if key != "inventory"},
                 {key: value for key, value in second.items() if key != "inventory"}]
        value.update(mode="reviewed-targets", units=units, fallback_units=fallback,
                     precision={"eligible": True, "reasons": [], "units": units},
                     candidate={"tested_commit": identity["commit"],
                                "tested_tree": identity["committed_tree"]})
        observations = [("alpha", 0, first["inventory"]), ("beta", 0, changed_second["inventory"])]

        def discover(command, *, cwd, stdout, stderr):
            package, status, inventory = observations.pop(0)
            self.assertEqual(command[command.index("--locked"):],
                             ["--locked", "-p", package, "--lib", "--message-format", "json"])
            return subprocess.CompletedProcess(command, status, json.dumps(inventory).encode() if inventory else b"",
                                               b"reviewed target is unavailable" if status else b"")

        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            destination = root / "evidence"
            destination.mkdir()
            package_rows = []
            for package in ("beta", "alpha"):
                path = destination / "packages" / package
                write_fixture_receipt(path, identity, package)
                package_rows.append({"package": package, "counts": {"passed": 1, "ignored": 0},
                                     "seconds": {}, "receipt_sha256": execute.native.digest(path / "receipt.json")})
            with patch.object(execute.sys, "platform", "win32"), \
                    patch.object(execute.native, "candidate", return_value=identity), \
                    patch.object(execute.planner, "build_plan", return_value=value), \
                    patch.object(execute.native, "output_path", return_value=None), \
                    patch.object(execute.native, "allocate_output", return_value=destination), \
                    patch.object(execute.native, "run_native", side_effect=discover), \
                    patch.object(execute, "run_targets") as run_targets, \
                    patch.object(execute, "run_packages", return_value=(0, package_rows)) as run_packages:
                status = execute.execute(root, {"base": "c" * 40, "tested": identity["commit"],
                                                "event": "push", "source_head": None}, None,
                                         local_reviewed_targets=True)
            self.assertEqual(status, 0)
            run_targets.assert_not_called()
            self.assertEqual(run_packages.call_args.args[3], ["beta", "alpha"])
            report = json.loads((destination / "execution.json").read_text(encoding="utf-8"))
            self.assertEqual(report["fallback_reasons"], [
                "target-inventory-changed:" + units[1]["id"]])
            self.assertEqual(len(report["preflight"]), 2)

        changed_first = copy.deepcopy(first["inventory"])
        changed_first["rust-suites"]["alpha"]["testcases"]["new_case"] = {
            "kind": "test", "ignored": False, "filter-match": {"status": "matches"}}
        changed_first["test-count"] += 1
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            destination = root / "evidence"
            destination.mkdir()
            observations = [("alpha", 0, changed_first), ("beta", 101, None)]
            with (patch.object(execute.native, "candidate", return_value=identity),
                  patch.object(execute.native, "write_reporting_config"),
                  patch.object(execute.native, "run_native", side_effect=discover) as observed):
                evidence, reason, hard = execute.preflight_reviewed_targets(
                    root, destination, identity, units, "windows-latest")
            self.assertEqual(observed.call_count, 2)
            self.assertEqual(len(evidence), 2)
            self.assertTrue(hard)
            self.assertEqual(reason, "target-inventory-discovery-unavailable:" + units[1]["id"])
            failed = units[1]
            diagnostic = (destination / "preflight" / failed["package"] /
                          failed["target"]["kind"] / failed["target"]["name"] / "discovery.stderr")
            self.assertEqual(diagnostic.read_bytes(), b"reviewed target is unavailable")

    def test_native_preflight_failure_preserves_status_without_execution(self):
        value = plan()
        fallback = value["units"]
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40, "dirty": False}
        unit = reviewed_unit("alpha")
        value.update(mode="reviewed-targets", units=[unit], fallback_units=fallback,
                     precision={"eligible": True, "reasons": [], "units": [unit]},
                     candidate={"tested_commit": identity["commit"],
                                "tested_tree": identity["committed_tree"]})
        scenarios = (
            (101, 101, False, False), (-15, 143, False, False),
            (101, 101, True, False), (0, None, True, False),
            (101, 101, True, True),
        )
        for native_code, expected, changes_checkout, block_diagnostic in scenarios:
            with (self.subTest(native_code=native_code, changes_checkout=changes_checkout,
                               block_diagnostic=block_diagnostic),
                  tempfile.TemporaryDirectory() as temporary, open(os.devnull, "r") as read_only):
                root = Path(temporary)
                destination = root / "evidence"
                destination.mkdir()
                error = b"fixture: native discovery failed"
                observed_identity = identity
                diagnostic = destination / "preflight/alpha/lib/alpha/discovery.stderr"

                def discover(*args, **kwargs):
                    nonlocal observed_identity
                    if changes_checkout:
                        observed_identity = dict(identity, dirty=True)
                    if block_diagnostic:
                        diagnostic.mkdir()
                    return subprocess.CompletedProcess([], native_code, b"", error)

                with (patch.object(execute.sys, "platform", "win32"),
                      patch.object(execute.sys, "stderr", read_only),
                      patch.object(execute.native, "candidate", side_effect=lambda _: observed_identity),
                      patch.object(execute.planner, "build_plan", return_value=value),
                      patch.object(execute.native, "output_path", return_value=None),
                      patch.object(execute.native, "allocate_output", return_value=destination),
                      patch.object(execute.native, "run_native", side_effect=discover),
                      patch.object(execute, "run_targets") as run_targets,
                      patch.object(execute, "run_packages") as run_packages):
                    if expected is None:
                        with self.assertRaisesRegex(ValueError, "candidate changed during"):
                            execute.execute(root, {}, None, local_reviewed_targets=True)
                    else:
                        self.assertEqual(execute.execute(root, {}, None, local_reviewed_targets=True),
                                         expected)
                        if block_diagnostic:
                            self.assertTrue(diagnostic.is_dir())
                        else:
                            self.assertEqual(diagnostic.read_bytes(), error)
                self.assertFalse((destination / "execution.json").exists())
                run_targets.assert_not_called()
                run_packages.assert_not_called()

    def test_cli_semantic_refusal_survives_unwritable_stderr(self):
        command = [sys.executable, str(Path(execute.__file__).resolve())]
        writable = subprocess.run(command, capture_output=True, text=True)
        self.assertEqual(writable.returncode, 1)
        self.assertIn("explicit candidate comparison is required", writable.stderr)
        with open(os.devnull, "rb") as read_only:
            blocked = subprocess.run(command, stdout=subprocess.PIPE, stderr=read_only, text=True)
        self.assertEqual(blocked.returncode, 1, blocked.stdout)
        self.assertEqual(blocked.stdout, "")

    def test_active_inventory_drift_after_preflight_restarts_full_package_route(self):
        value = plan()
        fallback = value["units"]
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40, "dirty": False}
        unit = reviewed_unit("alpha")
        value.update(mode="reviewed-targets", units=[unit], fallback_units=fallback,
                     precision={"eligible": True, "reasons": [], "units": [unit]},
                     candidate={"tested_commit": identity["commit"],
                                "tested_tree": identity["committed_tree"]})
        for error in (execute.native.TargetInventoryMismatch, execute.native.TargetInventoryRefused):
            with self.subTest(error=error.__name__), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary).resolve()
                destination = root / "evidence"
                destination.mkdir()
                calls = []

                def run(root, selection, **options):
                    calls.append(selection)
                    if "--lib" in selection:
                        # The abandoned target path need not contain a valid receipt.
                        raise error("fixture inventory drift")
                    write_fixture_receipt(options["output"], identity, selection[2])
                    return 0

                with (patch.object(execute.sys, "platform", "win32"),
                      patch.object(execute.native, "candidate", return_value=identity),
                      patch.object(execute.planner, "build_plan", return_value=value),
                      patch.object(execute.native, "output_path", return_value=None),
                      patch.object(execute.native, "allocate_output", return_value=destination),
                      patch.object(execute, "preflight_reviewed_targets", return_value=([], None, False)),
                      patch.object(execute.native, "run", side_effect=run)):
                    comparison = {"base": "c" * 40, "tested": identity["commit"], "event": "push"}
                    if error is execute.native.TargetInventoryRefused:
                        with self.assertRaisesRegex(ValueError, "inventory refused before execution"):
                            execute.execute(root, comparison, None, local_reviewed_targets=True)
                        self.assertFalse((destination / "execution.json").exists())
                        self.assertEqual(len(calls), 1)
                    else:
                        self.assertEqual(execute.execute(root, comparison, None,
                                                         local_reviewed_targets=True), 0)
                        self.assertEqual(calls[1:], [["--locked", "-p", "beta"], ["--locked", "-p", "alpha"]])
                        report = json.loads((destination / "execution.json").read_text(encoding="utf-8"))
                        self.assertEqual(report["fallback_reasons"], [
                            "target-inventory-changed-before-execution:" + unit["id"]])
                        self.assertEqual([row["package"] for row in report["packages"]], ["beta", "alpha"])
                self.assertIn("--lib", calls[0])

    def test_late_active_drift_cannot_hide_missing_reader_in_full_package_receipt(self):
        value = plan()
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40, "dirty": False}
        platform = "windows-latest"
        first, later = reviewed_unit("alpha"), reviewed_unit("beta")
        reader_case = "module::reader"
        later["test_cases"][platform].append(reader_case)
        later["required_test_cases"] = {platform: [reader_case]}
        full_inventory = single_case_inventory("beta")
        full_inventory["test-count"] += 1
        full_inventory["rust-suites"]["beta"]["testcases"][reader_case] = {
            "kind": "test", "ignored": False, "filter-match": {"status": "matches"},
        }
        later["target_inventory"]["platforms"][platform] = execute.outcomes.target_inventory(
            full_inventory, package="beta", target=later["target"], platform=platform,
            nextest_version=execute.native.NEXTEST_VERSION)
        units = [first, later]
        value.update(mode="reviewed-targets", units=units, fallback_units=value["units"],
                     precision={"eligible": True, "reasons": [], "units": units},
                     candidate={"tested_commit": identity["commit"],
                                "tested_tree": identity["committed_tree"]})
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            destination = root / "evidence"
            destination.mkdir()
            calls = []

            def run(root, selection, **options):
                calls.append(selection)
                if "--lib" in selection:
                    raise execute.native.TargetInventoryMismatch("active case set changed")
                # The ordinary full package ran its sibling successfully, but
                # no longer lists the reader that was active at plan preflight.
                write_fixture_receipt(options["output"], identity, selection[2])
                return 0

            with (patch.object(execute.sys, "platform", "win32"),
                  patch.object(execute.native, "candidate", return_value=identity),
                  patch.object(execute.planner, "build_plan", return_value=value),
                  patch.object(execute.native, "output_path", return_value=None),
                  patch.object(execute.native, "allocate_output", return_value=destination),
                  patch.object(execute, "preflight_reviewed_targets", return_value=([], None, False)),
                  patch.object(execute.native, "run", side_effect=run)):
                with self.assertRaisesRegex(ValueError, "required-reader-test-not-active:module::reader"):
                    execute.execute(root, {}, None, local_reviewed_targets=True)
            self.assertEqual(calls, [["--locked", "-p", "alpha", "--lib", "-E",
                                      "(test(=module::case))"], ["--locked", "-p", "beta"]])
            self.assertFalse((destination / "execution.json").exists())

    def test_completed_execution_rechecks_earlier_receipts_and_artifacts(self):
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40, "dirty": False}
        for targets in (False, True):
            value = plan()
            if targets:
                units = [reviewed_unit(package) for package in ("beta", "alpha")]
                value.update(mode="reviewed-targets", units=units, fallback_units=value["units"],
                             precision={"eligible": True, "reasons": [], "units": units})
            value["candidate"] = {"tested_commit": identity["commit"],
                                  "tested_tree": identity["committed_tree"]}
            artifacts = [None, "receipt.json", "junit.xml", "invocation.json"]
            if targets:
                artifacts.append("target-archive.tar.zst")
            cases = [(artifact, False) for artifact in artifacts] + [("invocation.json", True)]
            for artifact, missing in cases:
                with (self.subTest(targets=targets, artifact=artifact, missing=missing),
                      tempfile.TemporaryDirectory() as temporary):
                    root = Path(temporary).resolve()
                    destination = root / "evidence"
                    destination.mkdir()
                    outputs = []

                    def run(root, selection, **options):
                        path = options["output"]
                        write_fixture_receipt(path, identity, selection[2], archived=targets)
                        if outputs and artifact:
                            retained = outputs[0] / artifact
                            if missing:
                                retained.unlink()
                            else:
                                retained.write_bytes(b"changed after first reconciliation")
                        outputs.append(path)
                        return 0

                    with (patch.object(execute.sys, "platform", "win32"),
                          patch.object(execute.native, "candidate", return_value=identity),
                          patch.object(execute.planner, "build_plan", return_value=value),
                          patch.object(execute.native, "output_path", return_value=None),
                          patch.object(execute.native, "allocate_output", return_value=destination),
                          patch.object(execute, "preflight_reviewed_targets", return_value=([], None, False)),
                          patch.object(execute.native, "run", side_effect=run)):
                        comparison = {"base": "c" * 40, "tested": identity["commit"], "event": "push"}
                        if missing:
                            with self.assertRaisesRegex(FileNotFoundError, r"invocation\.json"):
                                execute.execute(root, comparison, None, local_reviewed_targets=targets)
                        elif artifact:
                            with self.assertRaisesRegex(ValueError, "retained.*changed"):
                                execute.execute(root, comparison, None, local_reviewed_targets=targets)
                        else:
                            self.assertEqual(execute.execute(root, comparison, None,
                                                             local_reviewed_targets=targets), 0)
                    self.assertEqual(len(outputs), 2)
                    self.assertEqual((destination / "execution.json").exists(), artifact is None)

    def test_target_build_input_census_is_shared_across_selected_units(self):
        identity = {"commit": "fixture"}
        units = [
            {"id": "rust-nextest/alpha/lib/alpha", "package": "alpha",
             "target": {"kind": "lib", "name": "alpha"}},
            {"id": "rust-nextest/beta/test/basic", "package": "beta",
             "target": {"kind": "test", "name": "basic"}},
        ]
        def details(path, identity, *, allow_empty, expected_test_cases=None,
                    expected_ignored_test_cases=None, expected_target_ignored_test_cases=None):
            package = path.parts[-3]
            target = units[0] if package == "alpha" else units[1]
            actual = {package: {
                "suites": {(package, target["target"]["kind"], target["target"]["name"])},
                "selected": {(package, "case")}, "ignored": set()}}
            receipt = {"outcomes": {"counts": {"passed": 1, "ignored": 0}},
                       "seconds": {}, "artifacts": {"build-inputs.json": "inputs"}}
            return receipt, actual, {"receipt_sha256": "receipt"}
        tracked = {"src/lib.rs", "Cargo.toml"}
        with patch.object(execute.native, "candidate", return_value=identity), \
                patch.object(execute.build_inputs, "tracked_names", return_value=tracked) as census, \
                patch.object(execute.native, "run", return_value=0) as run, \
                patch.object(execute, "completed_details", side_effect=details):
            status, entries = execute.run_targets(
                Path("."), Path("output"), identity, units, "windows-latest",
                record_build_inputs=True)
        self.assertEqual(status, 0)
        census.assert_called_once_with(Path("."))
        self.assertEqual(len(entries), 2)
        self.assertEqual([call.kwargs["tracked_paths"] for call in run.call_args_list],
                         [tracked, tracked])

    def test_reviewed_target_requires_exact_native_inventory_and_full_projection(self):
        identity = {"commit": "fixture"}
        unit = {"id": "rust-nextest/alpha/lib/alpha", "package": "alpha",
                "target": {"kind": "lib", "name": "alpha"}}
        expected = {"suites": {("alpha", "lib", "alpha")},
                    "selected": {("alpha", "ordinary")}, "ignored": set()}
        receipt = {"outcomes": {"counts": {"passed": 1, "ignored": 0}}, "seconds": {}}
        with patch.object(execute.native, "candidate", return_value=identity), \
                patch.object(execute.native, "run", return_value=0) as run, \
                patch.object(execute, "completed_details",
                             return_value=(receipt, {"alpha": expected},
                                           {"receipt_sha256": "verified"})) as completed:
            status, rows = execute.run_targets(Path("."), Path("output"), identity, [unit],
                                               "windows-latest", baseline={"alpha": expected})
            self.assertEqual(status, 0)
            self.assertEqual(rows[0]["receipt_sha256"], "verified")
            self.assertEqual(rows[0]["selection"], ["--locked", "-p", "alpha", "--lib"])
            self.assertFalse(run.call_args.kwargs["allow_empty"])
            for other in (dict(expected, suites={("alpha::other", "test", "other")}),
                          dict(expected, selected=set()),
                          dict(expected, selected={("alpha", "different")})):
                completed.return_value = (receipt, {"alpha": other}, {"receipt_sha256": "verified"})
                with self.subTest(inventory=other), self.assertRaises(ValueError):
                    execute.run_targets(Path("."), Path("output"), identity, [unit],
                                        "windows-latest", baseline={"alpha": expected})

    def test_reviewed_target_filters_exact_cases_and_reconciles_filtered_inventory(self):
        inventory = fixture.native_inventory()
        inventory["rust-suites"]["fixture"]["testcases"]["beta"]["filter-match"] = {
            "status": "mismatch", "reason": "test filter"}
        actual = execute.package_inventory(
            json.dumps(inventory).encode(), expected_test_cases=["alpha", "gamma"],
            expected_ignored_test_cases=["gamma"])
        self.assertEqual(actual["fixture"]["selected"], {("fixture", "alpha")})
        self.assertEqual(actual["fixture"]["ignored"], {("fixture", "gamma")})
        with self.assertRaisesRegex(ValueError, "inventory or ignored dispositions"):
            execute.package_inventory(
                json.dumps(inventory).encode(), expected_test_cases=["alpha", "beta", "gamma"],
                expected_ignored_test_cases=["gamma"])

        identity = {"commit": "fixture"}
        unit = {"id": "rust-nextest/alpha/lib/alpha", "package": "alpha",
                "target": {"kind": "lib", "name": "alpha"},
                "test_cases": {"windows-latest": ["module::alpha", "module::gamma"]},
                "ignored_test_cases": {"windows-latest": ["module::gamma"]}}
        unit["target_ignored_test_cases"] = {"windows-latest": ["module::gamma"]}
        inventory_document = {
            "rust-build-meta": {}, "test-count": 3,
            "rust-suites": {"alpha": {
                "binary-id": "alpha", "binary-name": "alpha", "package-name": "alpha",
                "kind": "lib", "status": "listed", "testcases": {
                    "module::alpha": {"kind": "test", "ignored": False,
                                       "filter-match": {"status": "matches"}},
                    "module::gamma": {"kind": "test", "ignored": True,
                                       "filter-match": {"status": "mismatch", "reason": "ignored"}},
                    "unowned": {"kind": "test", "ignored": False,
                                "filter-match": {"status": "mismatch", "reason": "test filter"}},
                }}}}
        unit["target_inventory"] = {"schema": execute.outcomes.TARGET_INVENTORY_SCHEMA,
                                    "nextest_version": execute.outcomes.TARGET_INVENTORY_NEXTTEST_VERSION,
                                    "profile": execute.outcomes.TARGET_INVENTORY_PROFILE,
                                    "platforms": {"windows-latest": execute.outcomes.target_inventory(
                                        inventory_document, package="alpha", target=unit["target"],
                                        platform="windows-latest", nextest_version=execute.native.NEXTEST_VERSION)}}
        observed = {"alpha": {
            "suites": {("alpha", "lib", "alpha")},
            "selected": {("alpha", "module::alpha")},
            "ignored": {("alpha", "module::gamma")},
        }}
        receipt = {"outcomes": {"counts": {"passed": 1, "ignored": 1}}, "seconds": {}}
        with patch.object(execute.native, "candidate", return_value=identity), \
                patch.object(execute.native, "run", return_value=0) as run, \
                patch.object(execute, "completed_details",
                             return_value=(receipt, observed, {"receipt_sha256": "verified",
                                                               "inventory_document": inventory_document})) as completed:
            status, rows = execute.run_targets(Path("."), Path("output"), identity, [unit],
                                               "windows-latest")
        self.assertEqual(status, 0)
        expected_selection = ["--locked", "-p", "alpha", "--lib", "-E",
                              "(test(=module::alpha) | test(=module::gamma))"]
        self.assertEqual(rows[0]["selection"], expected_selection)
        run.assert_called_once_with(Path("."), expected_selection,
                                    output=Path("output/targets/alpha/lib/alpha"),
                                    allow_empty=False, xvfb=False,
                                    expected_identity=identity,
                                    expected_target_inventory={
                                        "package": "alpha", "target": unit["target"],
                                        "platform": "windows-latest",
                                        "baseline": unit["target_inventory"]["platforms"]["windows-latest"],
                                        "family_test_cases": unit["test_cases"]["windows-latest"],
                                        "family_ignored_test_cases": unit["ignored_test_cases"]["windows-latest"],
                                        "target_ignored_test_cases": unit["target_ignored_test_cases"]["windows-latest"],
                                    })
        self.assertEqual(completed.call_args.kwargs["expected_test_cases"],
                         unit["test_cases"]["windows-latest"])
        self.assertEqual(completed.call_args.kwargs["expected_ignored_test_cases"],
                         unit["ignored_test_cases"]["windows-latest"])
        self.assertEqual(completed.call_args.kwargs["expected_target_ignored_test_cases"],
                         unit["target_ignored_test_cases"]["windows-latest"])

        with patch.object(execute.native, "candidate", return_value=identity), \
                patch.object(execute.native, "run", return_value=0) as run, \
                patch.object(execute, "completed_details", return_value=(
                    dict(receipt, artifacts={"build-inputs.json": "observed"}), observed,
                    {"receipt_sha256": "verified", "inventory_document": inventory_document})):
            status, rows = execute.run_targets(Path("."), Path("output"), identity, [unit],
                                               "windows-latest", build_once=True)
        self.assertEqual(status, 0)
        self.assertNotIn("build_once", run.call_args.kwargs)
        self.assertTrue(run.call_args.kwargs["record_build_inputs"])
        self.assertIn("expected_target_inventory", run.call_args.kwargs)
        self.assertEqual(rows[0]["preparation_mode"], "fresh-target-archive")

        late_inventory = copy.deepcopy(inventory_document)
        late_inventory["rust-suites"]["alpha"]["testcases"]["late_new_case"] = {
            "kind": "test", "ignored": False, "filter-match": {"status": "mismatch", "reason": "test filter"}}
        late_inventory["test-count"] = 4
        with patch.object(execute.native, "candidate", return_value=identity), \
                patch.object(execute.native, "run", return_value=0), \
                patch.object(execute, "completed_details",
                             return_value=(receipt, observed,
                                           {"receipt_sha256": "verified", "inventory_document": late_inventory})):
            with self.assertRaises(execute.TargetInventoryChanged):
                execute.run_targets(Path("."), Path("output"), identity, [unit], "windows-latest")

    def test_native_failure_stops_without_completion(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            identity = {"commit": "fixture"}
            with patch.object(execute.native, "candidate", return_value=identity), \
                    patch.object(execute.native, "run", return_value=100) as run, \
                    patch.object(execute, "completed_details") as completed:
                status, entries = execute.run_packages(root, root / "output", identity,
                                                       ["beta", "alpha"], xvfb_for=lambda _: False)
                self.assertEqual((status, entries), (100, []))
                run.assert_called_once_with(root, ["--locked", "-p", "beta"],
                                            output=root / "output" / "packages" / "beta",
                                            allow_empty=True, xvfb=False, expected_identity=identity)
                completed.assert_not_called()

    def test_candidate_change_refuses_execution(self):
        with patch.object(execute.native, "candidate", return_value={"commit": "other"}), \
                patch.object(execute.native, "run") as run:
            with self.assertRaisesRegex(ValueError, "candidate changed"):
                execute.run_packages(Path("."), Path("output"), {"commit": "fixture"},
                                     ["alpha"], xvfb_for=lambda _: False)
            run.assert_not_called()

    def test_explicit_preparation_preserves_native_special_lane(self):
        identity = {"commit": "fixture"}
        receipt = {"artifacts": {"build-inputs.json": "observed"},
                   "outcomes": {"counts": {}}, "seconds": {}}
        with patch.object(execute.native, "candidate", return_value=identity), \
                patch.object(execute.native, "run", return_value=0) as run, \
                patch.object(execute, "completed_details",
                             return_value=(receipt, {}, {"receipt_sha256": "verified-receipt"})), \
                patch.object(execute.native, "digest") as digest:
            code, rows = execute.run_packages(Path("."), Path("output"), identity,
                                               ["alpha", "keld-host"],
                                               xvfb_for=lambda name: name == "keld-host",
                                               build_once=True)
            self.assertEqual(code, 0)
            self.assertEqual(run.call_args_list[0].kwargs,
                             {"output": Path("output/packages/alpha"), "allow_empty": True,
                              "xvfb": False, "record_build_inputs": True, "build_once": True,
                              "expected_identity": identity})
            self.assertEqual(run.call_args_list[1].kwargs,
                             {"output": Path("output/packages/keld-host"), "allow_empty": True,
                              "xvfb": True, "record_build_inputs": True,
                              "expected_identity": identity})
            self.assertEqual([row["preparation_mode"] for row in rows],
                             ["fresh-build-once", "ordinary-native"])
            self.assertEqual([row["receipt_sha256"] for row in rows],
                             ["verified-receipt", "verified-receipt"])
            digest.assert_not_called()

    def test_hosted_ordinary_route_mismatch_refuses_before_execution(self):
        value = plan()
        value["preserved_router"]["gui"] = "true"
        value["candidate"] = {"tested_commit": "a", "tested_tree": "b"}
        identity = {"commit": "a", "committed_tree": "b", "dirty": False}
        with patch.object(execute.sys, "platform", "win32"), \
                patch.object(execute.native, "candidate", return_value=identity), \
                patch.object(execute.planner, "build_plan", return_value=value), \
                patch.object(execute.native, "allocate_output") as allocate, \
                patch.object(execute.native, "run") as run:
            expected = dict(value["preserved_router"], packages="alpha beta")
            with self.assertRaisesRegex(ValueError, "disagrees"):
                execute.execute(Path("."), {}, None, hosted_ordinary=True, expected_route=expected)
            allocate.assert_not_called()
            run.assert_not_called()


class TargetInventoryPreflightTests(unittest.TestCase):
    @staticmethod
    def fixture_inventory():
        raw = {"rust-build-meta": {}, "test-count": 4, "rust-suites": {"fixture-bin": {
            "binary-id": "fixture-bin", "package-name": "fixture", "kind": "test",
            "binary-name": "basic", "status": "listed", "testcases": {
                "alpha": {"kind": "test", "ignored": False,
                          "filter-match": {"status": "matches"}},
                "beta": {"kind": "test", "ignored": False,
                         "filter-match": {"status": "matches"}},
                "gamma": {"kind": "test", "ignored": True,
                          "filter-match": {"status": "mismatch", "reason": "ignored"}},
                "other_ignored": {"kind": "test", "ignored": True,
                                  "filter-match": {"status": "mismatch", "reason": "ignored"}},
            }}}}
        return raw

    @staticmethod
    def inventory_digest(raw):
        return execute.outcomes.target_inventory(
            raw, package="fixture", target={"kind": "test", "name": "basic"},
            platform="ubuntu-latest", nextest_version=execute.native.NEXTEST_VERSION)

    def run_preflight(self, mutate=None):
        baseline_raw = self.fixture_inventory()
        actual_raw = copy.deepcopy(baseline_raw)
        if mutate is not None:
            mutate(actual_raw)
        baseline = self.inventory_digest(baseline_raw)
        unit = {
            "id": "rust-nextest/fixture/test/basic",
            "package": "fixture",
            "target": {"kind": "test", "name": "basic"},
            "test_cases": {"ubuntu-latest": ["alpha", "gamma"]},
            "ignored_test_cases": {"ubuntu-latest": ["gamma"]},
            "target_ignored_test_cases": {"ubuntu-latest": ["gamma", "other_ignored"]},
            "target_inventory": {"schema": execute.outcomes.TARGET_INVENTORY_SCHEMA,
                                 "nextest_version": execute.outcomes.TARGET_INVENTORY_NEXTTEST_VERSION,
                                 "profile": execute.outcomes.TARGET_INVENTORY_PROFILE,
                                 "platforms": {"ubuntu-latest": baseline}},
        }
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40,
                    "dirty": False, "working_changes_sha256": "c" * 64}
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            destination = root / "evidence"
            destination.mkdir()
            with (patch.object(execute.native, "candidate", return_value=identity),
                  patch.object(execute.native, "write_reporting_config"),
                  patch.object(execute.native, "run_native", return_value=subprocess.CompletedProcess(
                      ["cargo", "nextest", "list"], 0, json.dumps(actual_raw).encode(), b""))):
                return execute.preflight_reviewed_targets(
                    root, destination, identity, [unit], "ubuntu-latest")

    def run_required_reader_preflight(self, target, required_case, siblings, ignored_case=None):
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40,
                    "dirty": False, "working_changes_sha256": "c" * 64}
        testcases = {name: {"kind": "test", "ignored": False,
                            "filter-match": {"status": "matches"}}
                     for name in [required_case, *siblings]}
        inventory = {"rust-build-meta": {}, "test-count": len(testcases),
                     "rust-suites": {target: {
                         "binary-id": target, "package-name": "keld-cli", "kind": "test",
                         "binary-name": target, "status": "listed", "testcases": testcases,
                     }}}
        unit = {
            "id": "rust-nextest/keld-cli/test/" + target,
            "package": "keld-cli",
            "target": {"kind": "test", "name": target},
            "platforms": ["ubuntu-latest"],
            "required_test_cases": {"ubuntu-latest": [required_case]},
            "inventory_test_cases": {"ubuntu-latest": [required_case]},
            "target_ignored_test_cases": {"ubuntu-latest": []},
            "target_inventory": {"schema": planner.TARGET_INVENTORY_SCHEMA,
                "nextest_version": planner.TARGET_INVENTORY_NEXTTEST_VERSION,
                "profile": planner.TARGET_INVENTORY_PROFILE,
                "platforms": {"ubuntu-latest": execute.outcomes.target_inventory(
                    inventory, package="keld-cli", target={"kind": "test", "name": target},
                    platform="ubuntu-latest", nextest_version=execute.native.NEXTEST_VERSION)}},
        }
        testcases[ignored_case or required_case] = {
            "kind": "test", "ignored": True,
            "filter-match": {"status": "mismatch", "reason": "ignored"}}
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            destination = root / "evidence"
            destination.mkdir()
            with (patch.object(execute.native, "candidate", return_value=identity),
                  patch.object(execute.native, "write_reporting_config"),
                  patch.object(execute.native, "run_native", return_value=subprocess.CompletedProcess(
                      ["cargo", "nextest", "list"], 0, json.dumps(inventory).encode(), b""))):
                return execute.preflight_reviewed_targets(
                    root, destination, identity, [unit], "ubuntu-latest")

    def test_unfiltered_inventory_digest_binds_added_and_ignored_cases(self):
        raw = self.fixture_inventory()
        original = self.inventory_digest(raw)
        added = copy.deepcopy(raw)
        added["rust-suites"]["fixture-bin"]["testcases"]["new_case"] = {
            "kind": "test", "ignored": False, "filter-match": {"status": "matches"}}
        self.assertNotEqual(original, self.inventory_digest(added))
        ignored = copy.deepcopy(raw)
        ignored["rust-suites"]["fixture-bin"]["testcases"]["alpha"]["ignored"] = True
        self.assertNotEqual(original, self.inventory_digest(ignored))

    def test_matching_inventory_allows_exact_case_execution(self):
        _, reason, hard_failure = self.run_preflight()
        self.assertIsNone(reason)
        self.assertFalse(hard_failure)

    def test_preflight_evidence_retains_full_inventory_and_family_ignored_split(self):
        raw = self.fixture_inventory()
        baseline = self.inventory_digest(raw)
        unit = {
            "id": "rust-nextest/fixture/test/basic", "package": "fixture",
            "target": {"kind": "test", "name": "basic"},
            "test_cases": {"ubuntu-latest": ["alpha", "gamma"]},
            "ignored_test_cases": {"ubuntu-latest": ["gamma"]},
            "target_ignored_test_cases": {"ubuntu-latest": ["gamma", "other_ignored"]},
            "target_inventory": {"schema": execute.outcomes.TARGET_INVENTORY_SCHEMA,
                                 "nextest_version": execute.outcomes.TARGET_INVENTORY_NEXTTEST_VERSION,
                                 "profile": execute.outcomes.TARGET_INVENTORY_PROFILE,
                                 "platforms": {"ubuntu-latest": baseline}},
        }
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40,
                    "dirty": False, "working_changes_sha256": "c" * 64}
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            destination = root / "evidence"
            destination.mkdir()
            with (patch.object(execute.native, "candidate", return_value=identity),
                  patch.object(execute.native, "write_reporting_config"),
                  patch.object(execute.native, "run_native", return_value=subprocess.CompletedProcess(
                      ["cargo", "nextest", "list"], 0, json.dumps(raw).encode(), b""))):
                evidence, reason, hard_failure = execute.preflight_reviewed_targets(
                    root, destination, identity, [unit], "ubuntu-latest")
            self.assertIsNone(reason)
            self.assertFalse(hard_failure)
            record = json.loads((destination / "preflight/fixture/test/basic/preflight.json").read_text())
            self.assertEqual(record["inventory"]["case_count"], 4)
            self.assertEqual(record["inventory"]["sha256"], baseline["sha256"])
            ignored = {row["test_name"] for row in record["inventory"]["cases"]
                       if row["disposition"] == "ignored"}
            self.assertEqual(ignored, {"gamma", "other_ignored"})
            self.assertEqual(record["family_test_cases"], ["alpha", "gamma"])
            self.assertEqual(record["family_ignored_test_cases"], ["gamma"])
            self.assertEqual(record["target_ignored_test_cases"], ["gamma", "other_ignored"])

    def test_required_error_registry_reader_case_cannot_be_ignored_with_active_siblings(self):
        required = "scanned_source_codes_match_registry"
        evidence, reason, hard_failure = self.run_required_reader_preflight(
            "error_registry", required,
            ["api_emitter_is_scanned_without_a_rust_shadow",
             "electron_emitter_is_scanned_without_a_rust_shadow"])
        self.assertEqual(evidence[0]["selected"], 2)
        self.assertEqual(reason, "required-reader-test-ignored:" + required)
        self.assertTrue(hard_failure)

    def test_whole_reader_inventory_rejects_newly_ignored_sibling(self):
        required = "scanned_source_codes_match_registry"
        sibling = "api_emitter_is_scanned_without_a_rust_shadow"
        evidence, reason, hard_failure = self.run_required_reader_preflight(
            "error_registry", required, [sibling], ignored_case=sibling)
        self.assertEqual(evidence[0]["selected"], 1)
        self.assertEqual(reason, "newly-ignored-target-test:" + sibling)
        self.assertTrue(hard_failure)

    def test_required_channel_table_reader_case_cannot_be_ignored_with_active_siblings(self):
        required = "production_rust_has_no_hand_written_channel_id_outside_the_table"
        siblings = [
            "scan_input_is_crate_sources_and_fuzz_targets_never_tests_directories",
            "named_criterion_six_controls_fail_on_real_sources",
            "live_test_only_literals_are_real_matches_and_stay_excluded",
            "scanned_capability_names_are_read_from_keld_guard_exports",
            "production_rust_has_no_capability_literal_outside_keld_guard",
            "criterion_fifteen_controls_fail_on_real_sources",
            "only_the_table_constructs_channel_entries",
            "bridge_admitted_id_is_never_a_positional_literal",
        ]
        evidence, reason, hard_failure = self.run_required_reader_preflight(
            "channel_table_scan", required, siblings)
        self.assertEqual(evidence[0]["selected"], len(siblings))
        self.assertEqual(reason, "required-reader-test-ignored:" + required)
        self.assertTrue(hard_failure)

    def test_channel_table_reader_requires_capability_export_prerequisite_on_all_platforms(self):
        root = Path(__file__).resolve().parents[1]
        contract = ci_inputs.load(root)
        reader = contract["rust_test_inputs"]["reader_units"]["input_registry"]
        unit = next(item for item in reader["units"]
                    if item["target"] == {"kind": "test", "name": "channel_table_scan"})
        required = "scanned_capability_names_are_read_from_keld_guard_exports"
        self.assertEqual(reader["ownership"]["status"], "unresolved")
        for platform in ("ubuntu-latest", "macos-latest", "windows-latest"):
            with self.subTest(platform=platform):
                self.assertIn(required, unit["required_test_cases"][platform])
                self.assertEqual(len(unit["required_test_cases"][platform]), 9)

    def test_new_active_case_changes_inventory_and_falls_back(self):
        def add(raw):
            raw["rust-suites"]["fixture-bin"]["testcases"]["new_case"] = {
                "kind": "test", "ignored": False, "filter-match": {"status": "matches"}}
            raw["test-count"] += 1
        _, reason, hard_failure = self.run_preflight(add)
        self.assertEqual(reason, "target-inventory-changed:rust-nextest/fixture/test/basic")
        self.assertFalse(hard_failure)

    def test_new_ignored_case_is_a_hard_refusal(self):
        def add(raw):
            raw["rust-suites"]["fixture-bin"]["testcases"]["new_ignored"] = {
                "kind": "test", "ignored": True,
                "filter-match": {"status": "mismatch", "reason": "ignored"}}
            raw["test-count"] += 1
        _, reason, hard_failure = self.run_preflight(add)
        self.assertEqual(reason, "newly-ignored-target-test:new_ignored")
        self.assertTrue(hard_failure)

    def test_reviewed_active_case_cannot_become_ignored(self):
        def ignore(raw):
            raw["rust-suites"]["fixture-bin"]["testcases"]["alpha"]["ignored"] = True
            raw["rust-suites"]["fixture-bin"]["testcases"]["alpha"]["filter-match"] = {
                "status": "mismatch", "reason": "ignored"}
        _, reason, hard_failure = self.run_preflight(ignore)
        self.assertEqual(reason, "reviewed-active-test-became-ignored:alpha")
        self.assertTrue(hard_failure)

    def test_missing_reviewed_case_is_a_hard_refusal(self):
        for case in ("gamma", "other_ignored"):
            def remove(raw):
                del raw["rust-suites"]["fixture-bin"]["testcases"][case]
                raw["test-count"] -= 1
            with self.subTest(case=case):
                _, reason, hard_failure = self.run_preflight(remove)
                self.assertEqual(reason, "reviewed-target-test-case-missing:" + case)
                self.assertTrue(hard_failure)

    def test_preflight_allows_fallback_for_reactivated_nonfamily_case(self):
        def activate(raw):
            case = raw["rust-suites"]["fixture-bin"]["testcases"]["other_ignored"]
            case.update(ignored=False, **{"filter-match": {"status": "matches"}})
        _, reason, hard_failure = self.run_preflight(activate)
        self.assertEqual(reason, "target-inventory-changed:rust-nextest/fixture/test/basic")
        self.assertFalse(hard_failure)

    def test_fallback_must_account_for_ignored_nonfamily_case(self):
        unit = reviewed_unit("alpha")
        unit["target_ignored_test_cases"]["windows-latest"] = ["outside_family"]
        inventory = {"suites": {("alpha", "lib", "alpha")},
                     "selected": {("alpha", "module::case")}, "ignored": set()}
        with self.assertRaisesRegex(ValueError, "reviewed-target-test-case-missing:outside_family"):
            execute.check_fallback_target(unit, "windows-latest", inventory)
        inventory["selected"].add(("alpha", "outside_family"))
        execute.check_fallback_target(unit, "windows-latest", inventory)

    def test_missing_empty_and_skipped_reviewed_targets_are_hard_refusals(self):
        def missing(raw):
            raw["rust-suites"].clear()
            raw["test-count"] = 0

        def empty(raw):
            raw["rust-suites"]["fixture-bin"]["testcases"].clear()
            raw["test-count"] = 0

        def skipped(raw):
            raw["rust-suites"]["fixture-bin"]["status"] = "skipped"
            raw["rust-suites"]["fixture-bin"]["testcases"].clear()
            raw["test-count"] = 0

        for mutate in (missing, empty, skipped):
            with self.subTest(mutate=mutate.__name__):
                _, reason, hard_failure = self.run_preflight(mutate)
                self.assertTrue(hard_failure)
                self.assertIn("reviewed-target-suite", reason)


class RequiredReaderPreflightTests(unittest.TestCase):
    def test_required_reader_case_must_be_active_even_when_siblings_remain_selected(self):
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40, "dirty": False}
        unit = {
            "id": "rust-nextest/fixture/test/basic",
            "package": "fixture",
            "target": {"kind": "test", "name": "basic"},
            "platforms": ["ubuntu-latest"],
            "required_test_cases": {"ubuntu-latest": ["reader_case"]},
        }

        def inventory(reader_disposition):
            cases = {
                "sibling_case": {"kind": "test", "ignored": False,
                                 "filter-match": {"status": "matches"}},
            }
            if reader_disposition is not None:
                cases["reader_case"] = reader_disposition
            return {"rust-build-meta": {}, "test-count": len(cases),
                    "rust-suites": {"fixture": {
                        "binary-id": "fixture", "binary-name": "basic",
                        "package-name": "fixture", "kind": "test", "status": "listed",
                        "testcases": cases,
                    }}}

        scenarios = [
            ({"kind": "test", "ignored": True,
              "filter-match": {"status": "mismatch", "reason": "ignored"}},
             "required-reader-test-ignored:"),
            ({"kind": "test", "ignored": False,
              "filter-match": {"status": "mismatch", "reason": "test filter"}},
             "required-reader-test-filtered:"),
            (None, "required-reader-test-not-active:"),
        ]
        for disposition, expected_reason in scenarios:
            with self.subTest(expected_reason=expected_reason), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                destination = root / "evidence"
                destination.mkdir()
                raw = json.dumps(inventory(disposition)).encode("utf-8")
                completed = type("Completed", (), {
                    "returncode": 0, "stdout": raw, "stderr": b""})()
                with patch.object(execute.native, "candidate", return_value=identity), \
                        patch.object(execute.native, "write_reporting_config"), \
                        patch.object(execute.native, "run_native", return_value=completed):
                    evidence, reason, hard_refusal = execute.preflight_reviewed_targets(
                        root, destination, identity, [unit], "ubuntu-latest")
                self.assertTrue(evidence)
                self.assertEqual(evidence[0]["required_test_cases"], ["reader_case"])
                self.assertTrue(hard_refusal)
                self.assertTrue(reason.startswith(expected_reason), reason)


if __name__ == "__main__":
    unittest.main()
