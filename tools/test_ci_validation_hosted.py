"""Report-only hosted route comparison contracts."""

import copy
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock

import ci_validation_hosted as hosted
import ci_validation_plan as planner


def fixture_plan(platforms=None, *, rust="true"):
    platforms = list(planner.PLATFORMS) if platforms is None else platforms
    packages = ["ordinary", "keld-host"] if rust == "true" else []
    route = {"rust": rust, "gui": rust, "check_os": json.dumps(platforms),
             "packages": " ".join(packages), "ubuntu_packages": " ".join(packages)}
    metadata = {package: {} for package in packages}
    return {"schema": planner.SCHEMA, "mode": "packages", "router_source": "existing-router",
            "result_reuse": "unsupported", "preserved_router": route,
            "candidate": {"tested_commit": "b" * 40, "tested_tree": "c" * 40},
            "units": planner.legacy_units(route, metadata)}


class HostedObservationTests(unittest.TestCase):
    def test_job_attempt_identity_requires_positive_literal_integers(self):
        job = {"run_id": 1, "run_attempt": 1, "head_sha": "a" * 40}
        self.assertEqual(hosted._job_attempt_identity(job), (1, 1, "a" * 40))
        for field in ("run_id", "run_attempt"):
            for value in (True, False, 1.0, 0, -1, "1", None):
                with self.subTest(field=field, value=value), self.assertRaisesRegex(
                        ValueError, "invalid hosted job run or attempt identity"):
                    hosted._job_attempt_identity(dict(job, **{field: value}))

    def test_matching_plan_preserves_order_and_native_command_shapes(self):
        plan = fixture_plan()
        report = hosted.compare(plan, plan["preserved_router"])
        self.assertEqual(report["status"], "matched")
        self.assertTrue(report["advisory_only"])
        self.assertFalse(report["execution_observed"])
        self.assertEqual(report["result_reuse"], "unsupported")
        base = ["cargo", "nextest", "run", "-p"]
        suffix = ["--profile", "ci", "--no-tests=pass"]
        expected = [base + ["ordinary"] + suffix, base + ["keld-host"] + suffix]
        self.assertEqual(report["ordinary_commands"]["windows-latest"], expected)
        self.assertEqual(report["ordinary_commands"]["ubuntu-latest"],
                         [expected[0], ["xvfb-run", "-a", *expected[1]]])
        self.assertEqual(report["ordinary_commands"]["macos-latest"],
                         [expected[0], expected[1] + ["-E", "!binary(=no_flag_macos)"]])

    def test_documentation_only_windows_and_non_rust_routes(self):
        plan = fixture_plan(["windows-latest"])
        self.assertEqual(list(hosted.compare(plan, plan["preserved_router"])["ordinary_commands"]),
                         ["windows-latest"])
        plan = fixture_plan(rust="false")
        self.assertEqual(hosted.compare(plan, plan["preserved_router"])["ordinary_commands"], {})

    def test_route_difference_does_not_emit_commands(self):
        plan = fixture_plan()
        changed = dict(plan["preserved_router"], packages="keld-host ordinary")
        report = hosted.compare(plan, changed)
        self.assertEqual(report["status"], "different")
        self.assertEqual(report["different_fields"], ["packages"])
        self.assertNotIn("ordinary_commands", report)
        self.assertFalse(report["execution_observed"])

    def test_missing_package_or_future_narrowed_plan_is_not_described_as_matching(self):
        plan = fixture_plan()
        for edit in ("missing", "narrow"):
            value = copy.deepcopy(plan)
            if edit == "missing":
                value["units"].pop()
            else:
                value["mode"] = "reviewed-targets"
            with self.subTest(edit=edit), self.assertRaises(ValueError):
                hosted.compare(value, value["preserved_router"])

    def test_reviewed_local_plan_does_not_change_hosted_package_obligations(self):
        base = fixture_plan()
        local = dict(base, mode="reviewed-targets", fallback_units=base["units"], units=[])
        self.assertEqual(hosted.compare(local, local["preserved_router"])["ordinary_commands"],
                         hosted.compare(base, base["preserved_router"])["ordinary_commands"])

    def test_actual_event_and_candidate_forwarding(self):
        plan = fixture_plan()
        env = {"GITHUB_EVENT_NAME": "pull_request", "GITHUB_SHA": "b" * 40,
               "KELD_TIA_BASE_SHA": "a" * 40, "KELD_TIA_SOURCE_SHA": "d" * 40}
        env.update({"KELD_TIA_" + key.upper(): value
                    for key, value in plan["preserved_router"].items()})
        with mock.patch.object(hosted.planner, "build_plan", return_value=plan) as build:
            result = hosted.observe(Path("."), env)
            build.assert_called_once_with(Path("."), base="a" * 40, tested="b" * 40,
                                          event="pull_request", source_head="d" * 40)
            self.assertEqual(result["status"], "matched")
        env["GITHUB_EVENT_NAME"] = "push"
        with mock.patch.object(hosted.planner, "build_plan", return_value=plan) as build:
            hosted.observe(Path("."), env)
            build.assert_called_once_with(Path("."), base="a" * 40, tested="b" * 40,
                                          event="push", source_head=None)
        with mock.patch.object(hosted.planner, "build_plan", side_effect=ValueError("missing history")):
            result = hosted.observe(Path("."), env)
            self.assertEqual(result["status"], "unavailable")
            self.assertIn("missing history", result["reason"])
            self.assertNotIn("ordinary_commands", result)

    def test_live_route_decoder_recursion_is_unavailable(self):
        plan = fixture_plan()
        env = {"GITHUB_EVENT_NAME": "pull_request", "GITHUB_SHA": "b" * 40,
               "KELD_TIA_BASE_SHA": "a" * 40, "KELD_TIA_SOURCE_SHA": "d" * 40}
        env.update({"KELD_TIA_" + key.upper(): value
                    for key, value in plan["preserved_router"].items()})
        with (mock.patch.object(hosted.planner, "build_plan", return_value=plan),
              mock.patch.object(hosted, "ordinary_route",
                                side_effect=RecursionError("decoder limit")) as route):
            result = hosted.observe(Path("."), env)
        route.assert_called_once()
        self.assertEqual(result, {
            "schema": hosted.SCHEMA, "advisory_only": True, "execution_observed": False,
            "result_reuse": "unsupported", "status": "unavailable",
            "reason": "RecursionError: decoder limit",
        })

    def test_partial_compiler_observation_keeps_positive_edges_and_reports_unavailable(self):
        plan = fixture_plan(["windows-latest"])
        path = "src/ordinary.rs"
        plan["changed_paths"] = [path]
        route = hosted.ordinary_route(plan["preserved_router"])
        commands = hosted.ordinary_commands(plan, route)["windows-latest"]
        package = "ordinary"
        # In-memory advisory-summary fixture only, not native qualification.
        rows = {}
        for name, command in zip(route["packages"], commands):
            rows[name] = {"receipt": {"invocation": {"run_command": [
                *command, "--tool-config-file", "keld-ci:fixture"]},
                "outcomes": {"counts": {"passed": 1, "ignored": 0},
                             "passed": [{"binary_id": name, "test_name": "ordinary_case"}]}},
                "build_inputs": {"suites": {name: {"status": "observed",
                    "direct_inputs": {"status": "observed", "tracked_inputs": {path: "digest"},
                                      "unavailable_tracked_count": int(name == package)}}}}}
        decoded = {"job": {"candidate": {"dirty": False, "commit": "b" * 40,
                    "committed_tree": "c" * 40}, "platform": "windows-latest",
                    "existing_route": {"KELD_CI_PACKAGES": route["packages"],
                                       "KELD_CI_UBUNTU_PACKAGES": route["ubuntu_packages"]},
                    "packages": route["packages"], "origin": {
                        "GITHUB_REPOSITORY": "fixture/ordinary", "GITHUB_RUN_ID": "10",
                        "GITHUB_RUN_ATTEMPT": "1", "GITHUB_JOB": "check"}},
                   "packages": rows}
        run = {"id": 10, "run_attempt": 1, "repository": {"full_name": "fixture/ordinary"}}
        with mock.patch.object(hosted.fresh, "logged_execution", return_value=decoded):
            report = hosted.receipt_observation([], run, plan, route, "windows-latest", commands)
            for repository in (None, "fixture/ordinary", {}, {"full_name": 1},
                               {"full_name": "fixture/ordinary/extra"},
                               {"full_name": "fixture/.."}, {"full_name": " fixture/ordinary"}):
                with self.subTest(repository=repository), self.assertRaisesRegex(
                        ValueError, "missing or malformed repository"):
                    hosted.receipt_observation([], dict(run, repository=repository),
                                               plan, route, "windows-latest", commands)
            missing_repository = {key: value for key, value in run.items() if key != "repository"}
            with self.assertRaisesRegex(ValueError, "missing or malformed repository"):
                hosted.receipt_observation([], missing_repository, plan, route,
                                           "windows-latest", commands)
            wrong_repository = dict(run, repository={"full_name": "other/ordinary"})
            with self.assertRaisesRegex(ValueError, "observed run identity differs"):
                hosted.receipt_observation([], wrong_repository, plan, route,
                                           "windows-latest", commands)
            for reported_repository in (None, {"full_name": "fixture/ordinary"}):
                decoded["job"]["origin"]["GITHUB_REPOSITORY"] = reported_repository
                with self.subTest(reported_repository=reported_repository), self.assertRaisesRegex(
                        ValueError, "observed run identity differs"):
                    hosted.receipt_observation([], run, plan, route, "windows-latest", commands)
            del decoded["job"]["origin"]["GITHUB_REPOSITORY"]
            with self.assertRaisesRegex(ValueError, "observed run identity differs"):
                hosted.receipt_observation([], run, plan, route, "windows-latest", commands)
        self.assertEqual(report["unavailable_compiler_evidence"],
                         [{"package": package, "binary_id": package}])
        self.assertEqual(len(report["observed_changed_input_edges"]), 2)
        self.assertEqual(report["passed"], 2)
        self.assertFalse(report["origin_authenticated"])
        self.assertFalse(report["required_check_authority"])
        self.assertFalse(report["reuse"]["admissible"])

    @staticmethod
    def ordinary_log():
        lines = [
            "[command]git log -1 --format=%H", "b" * 40,
            '##[group]Run packages="$KELD_CI_PACKAGES"',
            'cargo clippy -p "$package"', "##[endgroup]",
            '##[group]Run packages="$KELD_CI_PACKAGES"',
            'cargo nextest run -p "$package" --profile ci --no-tests=pass',
            "  KELD_CI_PACKAGES: ordinary keld-host",
            "  KELD_CI_UBUNTU_PACKAGES: ordinary keld-host",
            "##[endgroup]",
            "Nextest run ID 00000000-0000-0000-0000-000000000001 with nextest profile: ci",
            "^[[32;1mSummary^[[0m [   0.100s] 2 tests run: 2 passed, 1 skipped",
            "Nextest run ID 00000000-0000-0000-0000-000000000002 with nextest profile: ci",
            "Summary [   0.200s] 1 test run: 1 passed, 0 skipped",
            "##[group]Run cargo test --doc",
            "Summary [   9.000s] 50 tests run: 50 passed, 0 skipped",
        ]
        return "\n".join("job\tUNKNOWN STEP\t2026-12-05T12:00:00Z " + line for line in lines)

    def test_log_reader_limits_counts_to_ordinary_step(self):
        lines = hosted.log_payloads(self.ordinary_log())
        self.assertEqual(hosted.logged_checkout(lines), "b" * 40)
        observed = hosted.logged_ordinary_step(lines)
        self.assertEqual(observed["native_summary_count"], 2)
        self.assertEqual(observed["reported_passed"], 3)
        self.assertEqual(observed["reported_skipped"], 1)
        self.assertEqual(observed["reported_suite_seconds"], 0.3)
        with self.assertRaises(ValueError):
            hosted.logged_ordinary_step(hosted.log_payloads(
                self.ordinary_log().replace("2 passed, 1 skipped", "1 passed, 1 failed")))

    def test_malformed_pr_row_has_unavailable_advisory_report(self):
        import subprocess
        import sys

        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            run = {"id": 10, "run_attempt": 1, "event": "pull_request",
                   "status": "completed", "conclusion": "success", "head_sha": "d" * 40}
            for rows in ([None], {"0": {}}, [], ["invalid"], [{}, {}]):
                with self.subTest(rows=rows):
                    (root / "run.json").write_text(
                        json.dumps(dict(run, pull_requests=rows)), encoding="utf-8")
                    child = subprocess.run(
                        [sys.executable, "-B", str(Path(hosted.__file__).resolve()),
                         "--evidence-dir", str(root)], capture_output=True, text=True)
                    self.assertEqual(child.returncode, 0, child.stderr)
                    report = json.loads(child.stdout)
                    self.assertEqual(report["status"], "unavailable")
                    self.assertTrue(report["advisory_only"])
                    self.assertFalse(report["execution_receipt"])
                    self.assertEqual(report["result_reuse"], "unsupported")

    def test_deeply_nested_archive_returns_unavailable_without_traceback(self):
        import contextlib
        import io

        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            # Use the standard-library Python scanner to exercise the recursion
            # failure even on interpreters whose C scanner permits deeper JSON.
            nested = "[" * 3000 + "0" + "]" * 3000
            (root / "run.json").write_text(nested, encoding="utf-8")
            stdout, stderr = io.StringIO(), io.StringIO()
            with (mock.patch.object(json.scanner, "make_scanner", json.scanner.py_make_scanner),
                  mock.patch.object(json, "_default_decoder", json.JSONDecoder()),
                  mock.patch.object(hosted.sys, "argv", ["hosted", "--evidence-dir", str(root)]),
                  contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr)):
                self.assertEqual(hosted.main(), 0)
            report = json.loads(stdout.getvalue())
            self.assertEqual(report["status"], "unavailable")
            self.assertIn("RecursionError", report["reason"])
            self.assertTrue(report["advisory_only"])
            self.assertFalse(report["execution_receipt"])
            self.assertEqual(report["result_reuse"], "unsupported")
            self.assertEqual(stderr.getvalue(), "")

    def test_completed_pr_archive_comparison_and_checkout_mismatch(self):
        plan = fixture_plan(["windows-latest", "macos-latest"])
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            run = {"id": 10, "run_attempt": 1, "event": "pull_request",
                   "status": "completed", "conclusion": "success", "head_sha": "d" * 40,
                   "pull_requests": [{"base": {"sha": "a" * 40},
                                      "head": {"sha": "d" * 40}}]}
            jobs = [
                {"id": 1, "name": "change router", "status": "completed", "conclusion": "success"},
                {"id": 2, "name": "clippy + test (windows-latest)", "status": "completed",
                 "conclusion": "success", "steps": [{"name": "test", "conclusion": "success"}]},
                {"id": 3, "name": "clippy + test (macos-latest)", "status": "completed",
                 "conclusion": "success", "steps": [{"name": "test", "conclusion": "success"}]},
            ]
            for job in jobs:
                job.update(run_id=10, run_attempt=1, head_sha="d" * 40)
            (root / "run.json").write_text(json.dumps(run), encoding="utf-8")
            (root / "jobs.jsonl").write_text("\n".join(json.dumps(job) for job in jobs), encoding="utf-8")
            lines = ["[command]git log -1 --format=%H", "b" * 40,
                     "  KELD_CI_BASE_SHA: " + "a" * 40,
                     "  KELD_CI_HEAD_SHA: " + "d" * 40]
            (root / "job-1.log").write_text("\n".join(
                "job\tUNKNOWN STEP\t2026-12-05T12:00:00Z " + line for line in lines), encoding="utf-8")
            path = root / "job-2.log"
            path.write_text(self.ordinary_log(), encoding="utf-8")
            (root / "job-3.log").write_text(self.ordinary_log(), encoding="utf-8")
            with (mock.patch.object(hosted.planner, "build_plan", return_value=plan) as build,
                  mock.patch.object(hosted.planner, "_git", return_value=b"name: CI\n") as git):
                report = hosted.observe_completed_pr(root, root)
                build.assert_called_once_with(root, base="a" * 40, tested="b" * 40,
                                              event="pull_request", source_head="d" * 40)
                git.assert_called_once_with(root, "show", "b" * 40 + ":.github/workflows/ci.yml")
                self.assertEqual(set(report["observed_native_jobs"]),
                                 {"windows-latest", "macos-latest"})
                self.assertEqual(report["status"], "matched")
                self.assertFalse(report["execution_receipt"])
                self.assertEqual(report["observed_native_jobs"]["windows-latest"]["reported_passed"], 3)
                run["head_sha"] = "f" * 40
                (root / "run.json").write_text(json.dumps(run), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "source head disagrees"):
                    hosted.observe_completed_pr(root, root)
                run["head_sha"] = "d" * 40
                (root / "run.json").write_text(json.dumps(run), encoding="utf-8")
                path.write_text(self.ordinary_log().replace("ordinary keld-host", "keld-host ordinary"),
                                encoding="utf-8")
                self.assertEqual(hosted.observe_completed_pr(root, root)["status"], "different")
                path.write_text(self.ordinary_log().replace("b" * 40, "e" * 40), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "checkout differs"):
                    hosted.observe_completed_pr(root, root)
                jobs[1]["run_attempt"] = 2
                (root / "jobs.jsonl").write_text("\n".join(json.dumps(job) for job in jobs), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "different run, attempt or source head"):
                    hosted.observe_completed_pr(root, root)
                run["pull_requests"][0]["head"] = "d" * 40
                (root / "run.json").write_text(json.dumps(run), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "exact PR source"):
                    hosted.observe_completed_pr(root, root)


if __name__ == "__main__":
    unittest.main()
