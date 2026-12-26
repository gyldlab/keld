"""Existing-package execution contracts; no required-check or reuse admission."""

import json
import hashlib
import copy
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import ci_validation_execute as execute
import test_ci_validation_receipt as fixture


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

    def test_shared_existing_hosted_command_specification(self):
        self.assertEqual(execute.existing_hosted_command("ordinary", "windows-latest"),
                         ["cargo", "nextest", "run", "-p", "ordinary", "--profile", "ci", "--no-tests=pass"])
        self.assertEqual(execute.ordinary_invocation("keld-host", "ubuntu-latest"),
                         {"selection": ["-p", "keld-host"], "xvfb": True, "omitted_binary": None})
        self.assertEqual(execute.ordinary_invocation("keld-host", "macos-latest"),
                         {"selection": ["-p", "keld-host", "-E", "!binary(=no_flag_macos)"],
                          "xvfb": False, "omitted_binary": ("keld-host", "no_flag_macos")})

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



if __name__ == "__main__":
    unittest.main()
