"""Independent source-dependency controls for observed CI gate timing."""

import copy
import unittest

from ci_gate_critical_path import _job_patterns, analyse_gate


SOURCE = """jobs:
  router:
    name: change router
  windows:
    name: clippy + test (${{ matrix.os }})
    needs: router
  codeql:
    name: CodeQL (rust)
    needs: [router]
  required:
    name: CI required
    needs:
      - router
      - windows
      - codeql
"""


def row(name, start, finish, *, runner=True, conclusion="success", steps=None):
    return {
        "name": name,
        "status": "completed",
        "conclusion": conclusion,
        "time_quality": "ordered",
        "created_at": f"2026-10-22T11:00:{start:02d}Z",
        "started_at": f"2026-10-22T11:00:{start:02d}Z",
        "completed_at": f"2026-10-22T11:00:{finish:02d}Z",
        "execution_seconds": finish - start if runner else None,
        "queued_seconds": 0 if runner else None,
        "runner_assignment_observed": runner,
        "steps": steps or [],
    }


def fixture():
    return {
        "run_id": 39772282800,
        "head_sha": "a" * 40,
        "run_created_at": "2026-10-22T11:00:00Z",
        "attempts": [{
            "attempt": 1,
            "ci_required_success_observed": True,
            "jobs": [
                row("change router", 0, 10),
                row("clippy + test (macos-latest)", 10, 20),
                row("clippy + test (windows-latest)", 10, 40,
                    steps=[{"name": "test", "time_quality": "ordered", "seconds": 20},
                           {"name": "invalid", "time_quality": "missing_timestamp", "seconds": None},
                           {"name": "media", "time_quality": "ordered", "seconds": 9}]),
                row("CodeQL (rust)", 10, 35),
                row("CI required", 43, 48),
            ],
        }],
    }


class GateCriticalPathTests(unittest.TestCase):
    def test_source_bound_latest_runner_and_top_steps(self):
        result = analyse_gate(fixture(), SOURCE)
        self.assertEqual(result["created_to_required_completed_seconds"], 48)
        self.assertEqual(result["source_job_count"], 4)
        self.assertEqual(result["observed_job_count"], 5)
        self.assertEqual(result["terminal_dependency_chain"], [
            "change router", "clippy + test (windows-latest)", "CI required"
        ])
        self.assertEqual(result["runner_up_finished_at"], "2026-10-22T11:00:35Z")
        self.assertEqual(result["last_finisher_gap_seconds"], 5)
        self.assertEqual(result["gate_wait_after_last_dependency_seconds"], 3)
        self.assertEqual(result["last_finisher_top_steps"], [
            {"name": "test", "seconds": 20}, {"name": "media", "seconds": 9}
        ])
        self.assertTrue(result["first_attempt_success"])

    def test_gate_failure_never_converts_into_green(self):
        snapshot = fixture()
        snapshot["attempts"][0]["jobs"][-1]["conclusion"] = "failure"
        result = analyse_gate(snapshot, SOURCE)
        self.assertFalse(result["first_attempt_success"])
        self.assertEqual(result["ci_required_conclusion"], "failure")

    def test_latest_successful_rerun_cannot_replace_first_attempt(self):
        snapshot = fixture()
        snapshot["attempts"][0]["jobs"][-1]["conclusion"] = "failure"
        success = copy.deepcopy(snapshot["attempts"][0])
        success["attempt"] = 2
        success["ci_required_success_observed"] = True
        snapshot["attempts"].append(success)
        self.assertFalse(analyse_gate(snapshot, SOURCE)["first_attempt_success"])

    def test_missing_dependency_blocks_result(self):
        snapshot = fixture()
        snapshot["attempts"][0]["jobs"] = [
            job for job in snapshot["attempts"][0]["jobs"]
            if job["name"] != "CodeQL (rust)"
        ]
        with self.assertRaisesRegex(ValueError, "workflow jobs missing"):
            analyse_gate(snapshot, SOURCE)

    def test_unknown_or_duplicate_job_blocks_mapping(self):
        snapshot = fixture()
        snapshot["attempts"][0]["jobs"].append(row("unknown", 0, 2))
        with self.assertRaisesRegex(ValueError, "cannot map uniquely"):
            analyse_gate(snapshot, SOURCE)
        snapshot = fixture()
        snapshot["attempts"][0]["jobs"].append(copy.deepcopy(snapshot["attempts"][0]["jobs"][0]))
        with self.assertRaisesRegex(ValueError, "duplicate observed job"):
            analyse_gate(snapshot, SOURCE)

    def test_unassigned_last_finisher_cannot_be_called_runner_bottleneck(self):
        snapshot = fixture()
        last = snapshot["attempts"][0]["jobs"][2]
        last["conclusion"] = "cancelled"
        last["execution_seconds"] = None
        last["runner_assignment_observed"] = False
        with self.assertRaisesRegex(ValueError, "no proven runner execution"):
            analyse_gate(snapshot, SOURCE)

    def test_malformed_or_out_of_order_timing_blocks_attribution(self):
        snapshot = fixture()
        snapshot["attempts"][0]["jobs"][2]["time_quality"] = "inconsistent_timestamp_order"
        with self.assertRaisesRegex(ValueError, "unverified timing"):
            analyse_gate(snapshot, SOURCE)
        snapshot = fixture()
        snapshot["attempts"][0]["jobs"][2]["completed_at"] = "2026-10-22T11:00:45Z"
        with self.assertRaisesRegex(ValueError, "after consumer started"):
            analyse_gate(snapshot, SOURCE)

    def test_gate_must_depend_on_every_lane_and_dag_is_acyclic(self):
        with self.assertRaisesRegex(ValueError, "does not depend on every"):
            _job_patterns(SOURCE.replace("      - codeql\n", ""))
        with self.assertRaisesRegex(ValueError, "cycle"):
            _job_patterns(SOURCE.replace("    name: change router", "    name: change router\n    needs: required"))

    def test_invalid_needs_expressions_fail_closed(self):
        with self.assertRaisesRegex(ValueError, "unsupported needs"):
            _job_patterns(SOURCE.replace("    needs: router", "    needs: ${{ matrix.os }}"))
        with self.assertRaisesRegex(ValueError, "unknown or self dependency"):
            _job_patterns(SOURCE.replace("    needs: [router]", "    needs: [unknown]"))

    def test_no_carryover_false_execution_from_unassigned_job(self):
        snapshot = fixture()
        last = snapshot["attempts"][0]["jobs"][2]
        last["runner_assignment_observed"] = False
        with self.assertRaisesRegex(ValueError, "no proven runner execution"):
            analyse_gate(snapshot, SOURCE)

    def test_report_requires_exact_sha_and_first_attempt(self):
        snapshot = fixture()
        snapshot["head_sha"] = "main"
        with self.assertRaisesRegex(ValueError, "exact head_sha"):
            analyse_gate(snapshot, SOURCE)
        snapshot = fixture()
        snapshot["attempts"][0]["attempt"] = 2
        with self.assertRaisesRegex(ValueError, "first attempt"):
            analyse_gate(snapshot, SOURCE)


if __name__ == "__main__":
    unittest.main()
