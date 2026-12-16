"""Local admission regressions. Native verification runs separately on macOS."""
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import ci_validation_local_reuse as local


class Admission(unittest.TestCase):
    def test_package_coverage_requires_an_exact_disjoint_partition(self):
        echo = {(local.BINARY, case) for case in local.CASES}
        fresh = {("keld-ipc", "shutdown")}
        ignored = {("keld-ipc", "child")}
        suites = {("keld-ipc", "lib", "keld_ipc"), (local.BINARY, "test", "echo_unicode")}
        actual = {"selected": fresh, "ignored": ignored, "suites": suites}
        expected = {"keld-ipc": {**actual, "selected": fresh | echo}}
        self.assertEqual(local.coverage(expected, {"keld-ipc": actual}, True),
                         {"fresh_cases": 1, "reused_cases": 2, "ignored_cases": 1})
        for fault, change in [
            ("same-count rename", {"selected": {("keld-ipc", "renamed")}}),
            ("overlapping echo", {"selected": fresh | {(local.BINARY, local.CASES[0])}}),
            ("missing non-echo", {"selected": set()}),
            ("ignored disposition drift", {"ignored": set()}),
            ("extra suite", {"suites": suites | {("keld-ipc::extra", "test", "extra")}}),
        ]:
            with self.subTest(fault=fault):
                with self.assertRaises(ValueError):
                    local.coverage(expected, {"keld-ipc": {**actual, **change}}, True)

    def test_incomplete_or_changed_never_omits(self):
        prior = local.Success("k", 100, "origin", "digest")
        for key, previous, now in [
            ("different", prior, 101), ("k", None, 101), (None, prior, 101),
            ("k", prior, 99), ("k", prior, 100 + local.MAX_AGE),
        ]:
            with self.subTest(key=key, now=now):
                self.assertFalse(local.compatible(previous, key, now))
        self.assertTrue(local.compatible(prior, "k", 101))

    def test_failure_or_cancellation_discards_success(self):
        for error in [ValueError("incomplete"), KeyboardInterrupt()]:
            session = local.Session()
            session.last = local.Success("k", 100, "origin", "digest")
            with patch.object(local, "evaluate", side_effect=error):
                with self.assertRaises(type(error)):
                    session.request(None, None, None)
            self.assertIsNone(session.last)

    def test_exact_membership(self):
        suite = {"binary-name": "echo_unicode", "kind": "test", "package-name": "keld-ipc",
                 "status": "listed", "testcases": {
                     case: {"kind": "test", "ignored": False, "filter-match": {"status": "matches"}}
                     for case in local.CASES}}
        suites = {local.BINARY: suite}
        self.assertTrue(local.reviewed(suites))
        self.assertFalse(local.reviewed({**suites, "extra": suite}))
        suite["testcases"][local.CASES[0]]["ignored"] = True
        self.assertFalse(local.reviewed(suites))
        del suite["testcases"][local.CASES[0]]
        self.assertFalse(local.reviewed(suites))

    def test_reuse_never_removes_package_or_other_target(self):
        plan = {"mode": "packages", "candidate": {}, "router_source": "existing-router",
                "units": [{"package": "keld-ipc", "platforms": ["macos-latest"]}]}
        for origin, pending in [(None, [local.BINARY]), ("original", [])]:
            result = local.planner.local_target_plan(plan, local.BINARY, origin)
            self.assertEqual(result["pending_targets"], pending)
            self.assertFalse(result["required_check_authority"])
            self.assertEqual(len(plan["units"]), 1)
        with self.assertRaises(ValueError):
            local.planner.local_target_plan(plan, "keld-ipc::worker_link", "original")

    def test_missing_receipt(self):
        with tempfile.TemporaryDirectory() as temp:
            self.assertFalse(local.intact(local.Success("k", 100, "origin", "hash", Path(temp), {})))

    def test_no_hosted_admission(self):
        with patch.object(local.sys, "platform", "darwin"), patch.object(
            local.platform, "machine", return_value="arm64"
        ):
            for marker in ("CI", "GITHUB_ACTIONS"):
                with self.subTest(marker=marker), patch.dict(os.environ, {marker: "true"}, clear=True):
                    with self.assertRaisesRegex(ValueError, "^local macOS queue only$"):
                        local.Session().request(None, {}, None)


@unittest.skipUnless(os.getenv("KELD_LOCAL_ECHO_ROOT"), "requires a clean local macOS IPC candidate")
class NativeReuse(unittest.TestCase):
    def test_package_reuses_only_two_codec_cases(self):
        root = Path(os.environ["KELD_LOCAL_ECHO_ROOT"]).resolve()
        head = local.native.candidate(root)["commit"]
        parent = local.native.capture(root, ["git", "rev-parse", "HEAD^"])
        comparison = {"event": "push", "tested": head, "base": parent}
        folder = local.native.allocate_output(root, None)
        queue = local.Session(package=True)
        first = queue.request(root, comparison, folder / "full")
        second = queue.request(root, comparison, folder / "filtered")

        def identities(run):
            receipt = json.loads((folder / run / "receipt.json").read_bytes())
            self.assertEqual(receipt["native_exit_code"], 0)
            outcomes = receipt["outcomes"]
            self.assertTrue(outcomes["complete"])
            groups = []
            for key in ("passed", "ignored"):
                rows = outcomes[key]
                ids = {(row["binary_id"], row["test_name"]) for row in rows}
                self.assertEqual(len(ids), len(rows))
                groups.append(ids)
            return groups

        full, ignored = identities("full")
        fresh, current_ignored = identities("filtered")
        # Use independently named cases so broadening the filter cannot silently
        # remove another binary or a timing-sensitive shutdown test.
        echo = {
            ("keld-ipc::echo_unicode", "echo_preserves_unicode_scalars_and_exact_postcard_bytes"),
            ("keld-ipc::echo_unicode", "echo_rejects_non_scalar_and_malformed_utf8"),
        }
        self.assertEqual(full - fresh, echo)
        self.assertEqual(fresh, full - echo)
        self.assertEqual(current_ignored, ignored)
        self.assertIn(("keld-ipc", "link::tests::shutdown_app_link_unblocks_blocked_read"), fresh)
        self.assertIn(("keld-ipc", "link::tests::shutdown_app_link_exposes_eof_before_writer_drop"), fresh)
        for result, active, reused in [(first, full, 0), (second, fresh, 2)]:
            self.assertEqual(result["fresh_cases"], len(active))
            self.assertEqual(result["reused_cases"], reused)
            self.assertEqual(result["ignored_cases"], len(ignored))
            self.assertFalse(result["required_check_authority"])

    def test_only_compatible_completed_execution_can_be_omitted(self):
        root = Path(os.environ["KELD_LOCAL_ECHO_ROOT"]).resolve()
        head = local.native.candidate(root)["commit"]
        parent = local.native.capture(root, ["git", "rev-parse", "HEAD^"])
        comparison = {"event": "push", "tested": head, "base": parent}
        folder = local.native.allocate_output(root, None)
        queue = local.Session()
        with patch.object(local.native, "run", wraps=local.native.run) as launch:
            first = queue.request(root, comparison, folder / "first")
            second = queue.request(root, comparison, folder / "second")
            self.assertEqual(first["test_runs"], 1)
            self.assertEqual(second["test_runs"], 0)
            self.assertEqual(second["origin_receipt_sha256"], first["origin_receipt_sha256"])
            self.assertFalse((folder / "second").exists())
            self.assertEqual(launch.call_count, 1)
            report = folder / "first" / "junit.xml"
            original = report.read_bytes()
            try:
                report.write_bytes(original + b" ")
                third = queue.request(root, comparison, folder / "third")
                self.assertEqual(third["test_runs"], 1)
                self.assertEqual(launch.call_count, 2)
            finally:
                report.write_bytes(original)


if __name__ == "__main__":
    unittest.main()
