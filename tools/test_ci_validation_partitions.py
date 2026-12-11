"""Ordinary fresh partition coverage contracts."""

import copy
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import ci_validation_partitions as batch


def group(selected, filtered=(), ignored=("later",)):
    def rows(names):
        return [{"binary_id": "fixture", "test_name": name} for name in names]
    return {"selected": rows(selected), "filtered": rows(filtered),
            "ignored": [dict(row, reason="ignored") for row in rows(ignored)],
            "suite_ids": ["fixture"], "undiscovered_suites": [],
            "discovered_count": len(selected) + len(filtered) + len(ignored)}


class PartitionTests(unittest.TestCase):
    def test_disjoint_complete_projection(self):
        full = group(("firstCase", "b", "c"))
        seen = batch.validate_partition(full, group(("firstCase",), ("b", "c")), set())
        seen |= batch.validate_partition(full, group(("b", "c"), ("firstCase",)), seen)
        self.assertEqual(seen, {("fixture", "firstCase"), ("fixture", "b"), ("fixture", "c")})

    def test_incomplete_or_empty_slice_is_not_a_completed_projection(self):
        full = group(("a", "b", "c"))
        for part in (group((), ("a", "b", "c")),
                     group(("a",), ("b", "different")),
                     group(("a",), ("b", "c"), ("wrong-ignored",))):
            with self.subTest(part=part), self.assertRaises(ValueError):
                batch.validate_partition(full, part, set())
        with self.assertRaises(ValueError):
            batch.validate_partition(full, group(("a",), ("b", "c")), {("fixture", "a")})

    def test_binary_membership_must_remain_complete(self):
        full = group(("a", "b"))
        part = group(("a",), ("b",))
        for changed in ("suite_ids", "undiscovered_suites"):
            other = copy.deepcopy(part)
            other[changed].append("other")
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                batch.validate_partition(full, other, set())


    def test_final_slice_files_are_rechecked(self):
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary) / "slice-1"
            directory.mkdir()
            files = {"receipt.json": b"receipt", "inventory.json": b"inventory",
                     "reporting.toml": b"reporting", "junit.xml": b"report"}
            for name, raw in files.items():
                (directory / name).write_bytes(raw)
            hashes = {name: hashlib.sha256(raw).hexdigest() for name, raw in files.items()}
            receipt_sha256 = hashes.pop("receipt.json")
            batch.verify_retained_slice(directory, receipt_sha256, hashes)
            for name, raw in files.items():
                with self.subTest(name=name):
                    # Model an interrupted file write in the temporary fixture.
                    (directory / name).write_bytes(b"")
                    with self.assertRaisesRegex(ValueError, "retained slice"):
                        batch.verify_retained_slice(directory, receipt_sha256, hashes)
                    (directory / name).write_bytes(raw)
            (directory / "junit.xml").unlink()
            with self.assertRaises(OSError):
                batch.verify_retained_slice(directory, receipt_sha256, hashes)

    def test_batch_rejects_missing_or_changed_invocation_at_completion(self):
        # Exercise the batch state machine with independent native-shaped reports
        # and real retained files. Native Nextest behavior has its own fixture.
        binary = {"binary-id": "fixture", "binary-name": "fixture",
                  "binary-path": "fixture-binary", "package-id": "fixture-id",
                  "package-name": "fixture", "kind": "lib", "build-platform": "target"}
        prepared = {"rust-build-meta": {}, "rust-binaries": {"fixture": binary}}

        def inventory(selected):
            cases = {name: {"kind": "test", "ignored": False,
                            "filter-match": ({"status": "matches"} if name in selected
                                             else {"status": "mismatch", "reason": "partition"})}
                     for name in ("a", "b")}
            return {"rust-build-meta": {}, "test-count": 2,
                    "rust-suites": {"fixture": {**binary, "status": "listed", "testcases": cases}}}

        for mutation in ("unchanged", "malformed", "missing", "binary-before-run", "binary-during-run"):
            with self.subTest(mutation=mutation), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary) / "checkout"
                root.mkdir()
                dest = Path(temporary) / "batch"
                ran = []
                executable = root / "fixture-binary"
                executable.write_bytes(b"first build")
                binary["binary-path"] = str(executable)
                observed = {"suites": {"fixture": {"status": "observed",
                                                    "binary_sha256": batch.native.digest(executable)}}}

                def fake_native(command, *, cwd, stdout=None):
                    self.assertEqual(cwd, root.resolve())
                    if command[1] == "metadata":
                        stdout.write(b"{}")
                    elif "--list-type" in command:
                        stdout.write(json.dumps(prepared).encode("utf-8"))
                    elif command[2] == "list":
                        names = ("a", "b")
                        if "--partition" in command:
                            names = ("a",) if command[-3] == "slice:1/2" else ("b",)
                        stdout.write(json.dumps(inventory(names)).encode("utf-8"))
                        if names == ("b",) and mutation == "binary-before-run":
                            executable.write_bytes(b"later build")
                    else:
                        self.assertEqual(command[2], "run")
                        shard = command[command.index("--partition") + 1]
                        ran.append(shard)
                        index, name = (1, "a") if shard == "slice:1/2" else (2, "b")
                        if index == 1 and mutation == "binary-during-run":
                            executable.write_bytes(b"later build")
                        report = dest / f"slice-{index}" / "junit.xml"
                        report.write_text(
                            '<testsuites tests="1" failures="0" errors="0">'
                            '<testsuite name="fixture" tests="1" failures="0" errors="0">'
                            f'<testcase name="{name}" classname="fixture"/>'
                            '</testsuite></testsuites>', encoding="utf-8")
                        if index == 2:
                            invocation = dest / "invocation.json"
                            self.assertTrue(invocation.is_file())
                            self.assertTrue((dest / "slice-1/receipt.json").is_file())
                            if mutation == "malformed":
                                invocation.write_bytes(b"{")
                            elif mutation == "missing":
                                invocation.unlink()
                    return subprocess.CompletedProcess(command, 0)

                with patch.object(batch.native, "candidate", return_value={"dirty": False}), \
                        patch.object(batch.native, "capture",
                                     side_effect=["cargo-nextest 0.9.149 (fixture)", "rustc fixture"]), \
                        patch.object(batch.build_inputs, "_observe_validated",
                                     return_value=observed), \
                        patch.object(batch.native, "run_native", side_effect=fake_native):
                    if mutation == "unchanged":
                        self.assertEqual(batch.run(root, ["--locked", "-p", "fixture"], 2, dest), 0)
                    elif mutation.startswith("binary-"):
                        with self.assertRaisesRegex(ValueError, "prepared binary changed"):
                            batch.run(root, ["--locked", "-p", "fixture"], 2, dest)
                    else:
                        with self.assertRaises((ValueError, OSError)):
                            batch.run(root, ["--locked", "-p", "fixture"], 2, dest)
                expected_runs = {"binary-before-run": [], "binary-during-run": ["slice:1/2"]}
                self.assertEqual(ran, expected_runs.get(mutation, ["slice:1/2", "slice:2/2"]))
                self.assertEqual(len(list(dest.glob("slice-*/receipt.json"))), 0 if mutation in expected_runs else 2)
                self.assertEqual((dest / "execution.json").exists(), mutation == "unchanged")
                if mutation == "unchanged":
                    report = json.loads((dest / "execution.json").read_text(encoding="utf-8"))
                    self.assertEqual(report["invocation_sha256"],
                                     hashlib.sha256((dest / "invocation.json").read_bytes()).hexdigest())


if __name__ == "__main__":
    unittest.main()
