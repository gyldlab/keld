"""Failure-first controls for captured CI census and dependency clocks."""

import datetime as dt
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from ci_attempt_cohort import _controlling_chain, _snapshot, _wilson95, analyse_census


START = dt.datetime(2026, 10, 20, tzinfo=dt.timezone.utc)


def timestamp(seconds):
    return (START + dt.timedelta(seconds=seconds)).isoformat().replace("+00:00", "Z")


def job(jid, name, created, started, finished, conclusion="success"):
    return {
        "id": jid, "name": name, "created_at": timestamp(created),
        "started_at": timestamp(started), "completed_at": timestamp(finished),
        "status": "completed", "conclusion": conclusion,
    }


GRAPH = [
    {"key": "changes", "name": "change router", "needs": []},
    {"key": "check", "name": "clippy + test ($" + "{{ matrix.os }})", "needs": "changes"},
    {"key": "required", "name": "CI required", "needs": ["changes", "check"]},
]


class CohortTests(unittest.TestCase):
    def test_source_graph_uses_last_dependency_without_summing_parallel_lanes(self):
        jobs = [
            job(1, "change router", 0, 1, 20),
            job(2, "clippy + test (windows-latest)", 20, 22, 100),
            job(3, "clippy + test (macos-latest)", 20, 25, 180),
            job(4, "CI required", 180, 181, 190),
        ]
        path = _controlling_chain(jobs, GRAPH, timestamp(0))
        self.assertEqual(path["status"], "source_graph_observed")
        self.assertEqual(path["job_ids"], [1, 3, 4])
        self.assertEqual(path["controlling_upstream"], "clippy + test (macos-latest)")
        self.assertEqual(path["elapsed_to_required_seconds"], 190)
        self.assertEqual(path["controlling_chain_job_wall_seconds"], 190)
        self.assertLess(path["controlling_chain_job_wall_seconds"], 20 + 80 + 160 + 10)

    def test_timestamp_inconsistent_rerun_never_gets_an_analysed_path(self):
        old = job(3, "clippy + test (macos-latest)", 500, 25, 180)
        rows = [job(1, "change router", 0, 1, 20), old,
                job(4, "CI required", 500, 501, 520)]
        result = _controlling_chain(rows, GRAPH, timestamp(0))
        self.assertEqual(result["status"], "unknown")
        self.assertIn("inconsistent", result["reason"])

    def test_missing_job_or_workflow_dependency_is_not_hidden(self):
        rows = [job(1, "change router", 0, 1, 20), job(4, "CI required", 30, 31, 32)]
        result = _controlling_chain(rows, GRAPH, timestamp(0))
        self.assertEqual(result["status"], "unknown")
        self.assertIn("missing prerequisite check", result["reason"])

    def test_sha_guard_refuses_tampered_or_traversal_snapshot(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            file = root / "a.json"
            data = b'{"id":7}'
            file.write_bytes(data)
            ref = {"file": "a.json", "sha256": hashlib.sha256(data).hexdigest()}
            self.assertEqual(_snapshot(root, ref), {"id": 7})
            file.write_text('{"id":8}', encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "SHA-256 mismatch"):
                _snapshot(root, ref)
            with self.assertRaisesRegex(ValueError, "outside"):
                _snapshot(root, {"file": "../escape.json", "sha256": "0" * 64})

    def test_observed_required_green_remains_unverified_in_census(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            sha = "a" * 40
            run = {
                "id": 10, "run_attempt": 1, "head_sha": sha, "event": "pull_request",
                "html_url": "https://github.com/gyldlab/keld/actions/runs/10",
                "status": "completed", "conclusion": "success",
                "created_at": timestamp(0), "updated_at": timestamp(100),
            }
            skipped = job(11, "clippy + test (windows-latest)", 0, 0, 0, "skipped")
            skipped.update({"run_id": 10, "head_sha": sha, "run_attempt": 1,
                            "runner_name": None, "runner_id": None, "steps": []})
            required = job(12, "CI required", 20, 21, 22)
            required.update({"run_id": 10, "head_sha": sha, "run_attempt": 1,
                             "runner_name": "GitHub Actions 9", "runner_id": 9, "steps": []})

            def store(name, obj):
                content = json.dumps(obj).encode()
                (root / name).write_bytes(content)
                return {"file": name, "sha256": hashlib.sha256(content).hexdigest()}

            manifest = {
                "schema": "keld.ci-attempt-census/v1",
                "method": "controlled one-run negative fixture",
                "sample_count": 1, "observed_attempt_count": 1,
                "population_count": 1, "records": [{
                    "run_id": 10, "head_sha": sha, "run": store("run.json", run),
                    "attempts": [{"number": 1, "meta": store("attempt1.json", run),
                                  "jobs": [store("jobs1.json", {
                                      "total_count": 2, "jobs": [skipped, required],
                                  })]}],
                }],
            }
            (root / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
            source = root / "source.json"
            source.write_text(json.dumps({"runs": [{
                "run_id": 10, "run_sha": sha, "jobs": [
                    {"key": "check", "name": "clippy + test ($" + "{{ matrix.os }})",
                     "needs": []},
                    {"key": "required", "name": "CI required", "needs": ["check"]},
                ],
            }]}), encoding="utf-8")
            report = analyse_census(root, source)
            self.assertEqual(report["outcomes"]["first_required_success"], 1)
            self.assertEqual(report["runs"][0]["first_trustworthy_green_status"], "unverified")
            self.assertFalse(report["independent_selected_lane_provenance_verified"])

    def test_wilson_interval_is_bounded_and_not_a_rare_failure_proof(self):
        lower, upper = _wilson95(21, 50)
        self.assertLess(lower, 0.42)
        self.assertGreater(upper, 0.42)
        self.assertLessEqual(upper, 1)


if __name__ == "__main__":
    unittest.main()
