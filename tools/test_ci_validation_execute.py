"""Existing-package execution contracts; no required-check or reuse admission."""

from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import ci_validation_execute as execute
import ci_validation_plan as planner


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

    def test_native_failure_stops_without_completion(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            identity = {"commit": "fixture"}
            with patch.object(execute.native, "candidate", return_value=identity), \
                    patch.object(execute.native, "run", return_value=100) as run, \
                    patch.object(execute, "completed") as completed:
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


if __name__ == "__main__":
    unittest.main()
