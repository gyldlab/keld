"""Existing-package execution contracts; no required-check or reuse admission."""

import json
import hashlib
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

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
            actual, projection, details = execute.completed_details(
                directory, identity, allow_empty=False)
            self.assertEqual(actual, receipt)
            self.assertEqual(projection["fixture"]["selected"], {("fixture", "alpha"), ("fixture", "beta")})
            self.assertEqual(details["inventory"], execute.outcomes.inspect_inventory(files["inventory.json"]))
            self.assertEqual(details["inventory_document"], fixture.native_inventory())
            self.assertIsNone(details["build_inputs"])
            self.assertEqual(details["receipt_sha256"],
                             hashlib.sha256((directory / "receipt.json").read_bytes()).hexdigest())
            self.assertEqual(execute.completed(directory, identity, allow_empty=False), (actual, projection))
            (directory / "junit.xml").write_bytes(files["junit.xml"] + b"\n")
            with self.assertRaisesRegex(ValueError, "fresh native report changed"):
                execute.completed_details(directory, identity, allow_empty=False)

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
                "platforms": ["ubuntu-latest", "windows-latest"]}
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
        with self.assertRaisesRegex(ValueError, "not a hosted"):
            execute.execute(Path("."), {}, None, hosted_ordinary=True, local_reviewed_targets=True)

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
                                        allow_empty=False, xvfb=False)
            completed.assert_not_called()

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
                                            allow_empty=True, xvfb=False)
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
                              "xvfb": False, "record_build_inputs": True, "build_once": True})
            self.assertEqual(run.call_args_list[1].kwargs,
                             {"output": Path("output/packages/keld-host"), "allow_empty": True,
                              "xvfb": True, "record_build_inputs": True})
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


if __name__ == "__main__":
    unittest.main()
