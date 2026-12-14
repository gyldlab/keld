#!/usr/bin/env python3
"""Exercise the macOS Nextest shard inventory CLI with JSON fixtures."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


CHECKER = Path(__file__).with_name("ci_macos_shard_inventory.py")


def case(*, ignored=False, matches=True):
    return {
        "ignored": ignored,
        "filter-match": {"status": "matches" if matches else "mismatch"},
    }


class ShardInventoryTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.write("full", ["alpha", "beta", "gamma"])
        self.write("1", ["alpha"])
        self.write("2", ["beta"])
        self.write("3", ["gamma"])

    def write(self, name, selected, *, extra=None, status="listed"):
        testcases = {test: case() for test in selected}
        testcases.update(extra or {})
        suite = {"status": status, "testcases": testcases}
        inventory = {"rust-suites": {"keld-host::no_flag_macos": suite}}
        (self.root / f"{name}.json").write_text(json.dumps(inventory), encoding="utf-8")

    def run_checker(self, shard=2, *, output=None):
        args = [sys.executable, str(CHECKER), str(self.root), str(shard)]
        if output is not None:
            args.append(str(output))
        return subprocess.run(
            args,
            capture_output=True,
            text=True,
            check=False,
        )

    def assert_refused(self, reason):
        result = self.run_checker()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(reason, result.stderr)
        self.assertNotIn("MACOS_SHARD_PARITY", result.stdout)

    def test_exact_partition_reports_each_slice(self):
        reports = [self.run_checker(shard) for shard in (1, 2, 3)]
        headers = []
        for result, expected in zip(reports, ("alpha", "beta", "gamma"), strict=True):
            self.assertEqual(result.returncode, 0, result.stderr)
            header, receipt = result.stdout.splitlines()
            self.assertRegex(
                header, r"^MACOS_SHARD_PARITY full=3 sizes=\[1, 1, 1\] manifest_sha256=[0-9a-f]{64}$"
            )
            self.assertEqual(receipt, f"MACOS_SHARD_SELECTED {expected}")
            headers.append(header)
        self.assertEqual(len(set(headers)), 1)

    def test_digest_changes_when_valid_shard_membership_changes(self):
        before = self.run_checker()
        self.assertEqual(before.returncode, 0, before.stderr)

        self.write("1", ["beta"])
        self.write("2", ["alpha"])
        after = self.run_checker()
        self.assertEqual(after.returncode, 0, after.stderr)

        before_digest = before.stdout.splitlines()[0].split("manifest_sha256=", 1)[1]
        after_digest = after.stdout.splitlines()[0].split("manifest_sha256=", 1)[1]
        self.assertNotEqual(before_digest, after_digest)

    def test_actions_outputs_are_unique_per_shard_and_match_the_report(self):
        for shard in (1, 2, 3):
            output = self.root / f"github-output-{shard}"
            result = self.run_checker(shard, output=output)
            self.assertEqual(result.returncode, 0, result.stderr)
            digest = result.stdout.splitlines()[0].rsplit("manifest_sha256=", 1)[1]
            self.assertEqual(output.read_text(encoding="utf-8"), f"inventory_{shard}={digest}\n")

    def test_invalid_inventory_does_not_emit_an_actions_output(self):
        output = self.root / "github-output"
        self.write("2", [])
        result = self.run_checker(output=output)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(output.exists())

    def test_overlapping_slices_refused_even_if_union_is_exact(self):
        self.write("2", ["alpha", "beta"])
        self.assert_refused("slice 2 is empty or overlaps another slice")

    def test_missing_case_refused_with_all_slices_nonempty(self):
        self.write("full", ["alpha", "beta", "gamma", "missing"])
        self.assert_refused("coverage mismatch: missing ['missing'], extra []")

    def test_extra_case_refused(self):
        self.write("3", ["gamma", "extra"])
        self.assert_refused("coverage mismatch: missing [], extra ['extra']")

    def test_empty_slice_refused(self):
        self.write("2", [])
        self.assert_refused("slice 2 is empty or overlaps another slice")

    def test_ignored_and_filtered_cases_not_counted_in_baseline_or_slice(self):
        self.write("full", ["alpha", "beta", "gamma"], extra={"baseline_only": case(ignored=True)})
        self.write("2", ["beta"], extra={"filtered": case(matches=False), "ignored": case(ignored=True)})
        result = self.run_checker()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines()[1:], ["MACOS_SHARD_SELECTED beta"])

    def test_empty_baseline_refused(self):
        self.write("full", [], extra={"filtered": case(matches=False)})
        self.assert_refused("baseline is empty")

    def test_unlisted_suite_refused(self):
        self.write("1", ["alpha"], status="skipped")
        self.assert_refused("1.json: GUI binary not listed")


if __name__ == "__main__":
    unittest.main()
