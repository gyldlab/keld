"""Contract tests for the additive hosted native evidence boundary."""

import contextlib
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import ci_validation_hosted_receipt as hosted


class HostedReceiptTests(unittest.TestCase):
    def test_hosted_helper_exposes_only_full_package_receipt_phases(self):
        with mock.patch.object(hosted.sys, "argv", ["ci_validation_hosted_receipt.py", "plan-mode"]), \
             mock.patch.object(hosted.argparse.ArgumentParser, "error", side_effect=ValueError("invalid phase")):
            with self.assertRaisesRegex(ValueError, "invalid phase"):
                hosted.main()

    def test_exact_existing_command_shapes(self):
        for platform, prefix, extra in (
            ("ubuntu-latest", ["xvfb-run", "-a"], []),
            ("macos-latest", [], ["-E", "!binary(=no_flag_macos)"]),
            ("windows-latest", [], []),
        ):
            config = Path("target/ci-validation/hosted/keld-host/reporting.toml")
            listed, run = hosted.package_commands("keld-host", platform, config)
            reporting = ["--tool-config-file", "keld-ci:" + config.as_posix()]
            self.assertEqual(run, prefix + ["cargo", "nextest", "run", "-p", "keld-host",
                                            "--profile", "ci", "--no-tests=pass"] + extra + reporting)
            self.assertEqual(listed, prefix + ["cargo", "nextest", "list", "-p", "keld-host",
                                               "--profile", "ci"] + extra + reporting
                             + ["--message-format", "json"])

    def test_event_checkout_and_existing_route(self):
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40, "dirty": False}
        env = {"GITHUB_SHA": identity["commit"], "KELD_CI_PACKAGES": "one two",
               "KELD_CI_UBUNTU_PACKAGES": "two"}
        with mock.patch.object(hosted.native, "candidate", return_value=identity):
            with mock.patch.object(hosted.sys, "platform", "linux"):
                self.assertEqual(hosted.route(Path("."), env)["packages"], ["two"])
            with mock.patch.object(hosted.sys, "platform", "darwin"):
                self.assertEqual(hosted.route(Path("."), env)["packages"], ["one", "two"])
                for changed in (
                    {"GITHUB_SHA": "c" * 40},
                    {"KELD_CI_PACKAGES": "one one"},
                    {"KELD_CI_UBUNTU_PACKAGES": "three"},
                    {"KELD_CI_PACKAGES": "", "KELD_CI_UBUNTU_PACKAGES": ""},
                ):
                    with self.subTest(changed=changed), self.assertRaises(ValueError):
                        hosted.route(Path("."), env | changed)

    def test_begin_captures_one_integrity_bound_tracked_file_census(self):
        with tempfile.TemporaryDirectory(prefix="keld hosted tracked census ") as temporary:
            root = Path(temporary).resolve()
            directory = root / "target" / "hosted"
            candidate = {"commit": "a" * 40, "committed_tree": "b" * 40, "dirty": False}
            record = {"schema": hosted.SCHEMA, "candidate": candidate, "packages": ["one"],
                      "platform": "ubuntu-latest", "architecture": "arm64",
                      "existing_route": {"KELD_CI_PACKAGES": ["one"],
                                         "KELD_CI_UBUNTU_PACKAGES": ["one"]},
                      "origin": {}, "required_check_authority": False,
                      "reuse": {"admissible": False}}
            environment = {}
            with mock.patch.object(hosted, "route", side_effect=lambda *_: dict(record)), \
                 mock.patch.object(hosted.build_inputs, "tracked_names",
                                   return_value={"z.rs", "a.rs"}) as enumerate_tracked, \
                 mock.patch.object(hosted.native, "candidate", return_value=candidate) as observe_candidate, \
                 mock.patch.object(hosted.native, "capture",
                                   side_effect=["cargo-nextest 0.9.149 (fixture)",
                                                "rustc 1.99.1 (fixture)"]):
                hosted.begin(root, directory, environment)
                enumerate_tracked.assert_called_once_with(root)
                observe_candidate.assert_called_once_with(root)

            with mock.patch.object(hosted, "route", side_effect=lambda *_: dict(record)), \
                 mock.patch.object(hosted.native, "digest",
                                   side_effect=AssertionError("tracked snapshot was re-read")):
                checked, tracked = hosted.checked_route(root, directory, environment)

            snapshot = hosted.read(directory / "tracked-files.json")
            self.assertEqual(snapshot, {"schema": hosted.TRACKED_SCHEMA,
                                        "candidate": candidate, "paths": ["a.rs", "z.rs"]})
            digest = hosted.native.digest(directory / "tracked-files.json")
            self.assertEqual(checked["tracked_files_sha256"], digest)
            self.assertEqual(tracked, {"a.rs", "z.rs"})
            self.assertEqual(hosted.read(directory / "tools.json")["tracked_files_sha256"], digest)

            snapshot["paths"].append("late-reader.rs")
            (directory / "tracked-files.json").write_text(
                json.dumps(snapshot), encoding="utf-8")
            with mock.patch.object(hosted, "route", side_effect=lambda *_: dict(record)), \
                 self.assertRaisesRegex(ValueError, "tracked-file snapshot"):
                hosted.checked_route(root, directory, environment)

            snapshot["paths"] = ["../escape"]
            (directory / "tracked-files.json").write_text(json.dumps(snapshot), encoding="utf-8")
            rebound = hosted.native.digest(directory / "tracked-files.json")
            route_record = hosted.read(directory / "route.json")
            route_record["tracked_files_sha256"] = rebound
            (directory / "route.json").write_text(json.dumps(route_record), encoding="utf-8")
            tools = hosted.read(directory / "tools.json")
            tools["tracked_files_sha256"] = rebound
            (directory / "tools.json").write_text(json.dumps(tools), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "tracked-file snapshot"):
                hosted.tracked_snapshot(directory, route_record)

    def test_finish_revalidates_the_begin_time_census_against_git_index_once(self):
        record = {"packages": ["one"], "platform": "ubuntu-latest",
                  "candidate": {"commit": "a" * 40, "committed_tree": "b" * 40, "dirty": False}}
        with mock.patch.object(hosted, "checked_route", return_value=(record, {"one.rs"})), \
             mock.patch.object(hosted.build_inputs, "tracked_names",
                               return_value={"one.rs", "late-reader.rs"}) as enumerate_tracked, \
             mock.patch.object(hosted.native, "candidate") as observe_candidate:
            with self.assertRaisesRegex(ValueError, "final Git index"):
                hosted.finish(Path("."), Path("hosted"), {})
        enumerate_tracked.assert_called_once_with(Path("."))
        observe_candidate.assert_not_called()

    def test_normalized_summary_counts_match_their_rows(self):
        import test_ci_validation_receipt as fixture

        _, inventory, result = hosted.outcomes.reconcile_details(
            fixture.native_inventory(), fixture.JUNIT, 0)
        self.assertEqual(result["counts"], {"discovered": 3, "selected": 2, "passed": 2,
                                          "ignored": 1, "filtered": 0, "reported_skipped": 1})
        hosted.check_normalized_counts(inventory, result)
        for name in result["counts"]:
            with self.subTest(counter=name):
                inconsistent = dict(result, counts=dict(result["counts"]))
                inconsistent["counts"][name] += 1
                with self.assertRaisesRegex(ValueError, "normalized case counts differ"):
                    hosted.check_normalized_counts(inventory, inconsistent)

    def test_normalized_dispositions_preserve_native_groups(self):
        import test_ci_validation_receipt as fixture

        _, inventory, result = hosted.outcomes.reconcile_details(
            fixture.native_inventory(), fixture.JUNIT, 0)
        hosted.check_normalized_dispositions(inventory, result)
        self.assertEqual(result["reported_skipped"], [
            {"binary_id": "fixture", "test_name": "gamma"}])
        # Ordinary inconsistent summary fixtures, never reusable execution evidence.
        repeated = dict(result, reported_skipped=result["reported_skipped"] * 2)
        with self.assertRaisesRegex(ValueError, "normalized case identities differ"):
            hosted.check_normalized_dispositions(inventory, repeated)
        repeated_inventory = dict(inventory, ignored=inventory["ignored"] * 2)
        with self.assertRaisesRegex(ValueError, "normalized case identities differ"):
            hosted.check_normalized_dispositions(
                repeated_inventory, dict(result, ignored=repeated_inventory["ignored"]))
        overlap = dict(inventory, filtered=inventory["selected"][:1])
        with self.assertRaisesRegex(ValueError, "normalized case identities differ"):
            hosted.check_normalized_dispositions(overlap, dict(result, filtered=overlap["filtered"]))
        selected_skip = dict(result, reported_skipped=inventory["selected"][:1])
        with self.assertRaisesRegex(ValueError, "normalized case identities differ"):
            hosted.check_normalized_dispositions(inventory, selected_skip)

    def test_receipt_io_failures_are_deferred_but_finish_fails_closed(self):
        with tempfile.TemporaryDirectory(prefix="hosted receipt phases ") as temporary:
            root = Path(temporary)
            config = root / ".config" / "nextest.toml"
            fallback = root / ".config" / "nextest-empty-tool.toml"
            config.parent.mkdir()
            config.write_text("[profile.ci]\nretries = 0\n", encoding="utf-8")
            fallback.write_text("", encoding="utf-8")
            phases = (
                ("begin", ["ci_validation_hosted_receipt.py", "begin"]),
                ("prepare", ["ci_validation_hosted_receipt.py", "prepare", "sample"]),
                ("complete", ["ci_validation_hosted_receipt.py", "complete", "sample"]),
            )
            for phase, argv in phases:
                stdout, stderr = io.StringIO(), io.StringIO()
                with self.subTest(phase=phase), \
                     mock.patch.object(hosted.Path, "cwd", return_value=root), \
                     mock.patch.object(hosted.sys, "argv", argv), \
                     mock.patch.object(hosted, "hosted_directory",
                                       side_effect=ValueError("runner evidence directory unavailable")), \
                     contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
                    self.assertEqual(hosted.main(), 0)
                self.assertIn("continuing native coverage", stderr.getvalue())
                if phase == "prepare":
                    self.assertEqual(stdout.getvalue(), "keld-ci:" + fallback.resolve().as_posix() + "\n")
                else:
                    self.assertEqual(stdout.getvalue(), "")

            stdout, stderr = io.StringIO(), io.StringIO()
            with mock.patch.object(hosted.Path, "cwd", return_value=root), \
                 mock.patch.object(hosted.sys, "argv", ["ci_validation_hosted_receipt.py", "finish"]), \
                 mock.patch.object(hosted, "hosted_directory",
                                   side_effect=ValueError("runner evidence directory unavailable")), \
                 contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
                self.assertEqual(hosted.main(), 1)
            self.assertEqual(stdout.getvalue(), "")
            self.assertIn("hosted native evidence:", stderr.getvalue())

    def test_prepare_native_discovery_failure_preserves_exit_status(self):
        with tempfile.TemporaryDirectory(prefix="hosted native discovery failure ") as temporary:
            root = Path(temporary)
            directory = root / "runner-temp"
            directory.mkdir()
            stdout, stderr = io.StringIO(), io.StringIO()
            with mock.patch.object(hosted.Path, "cwd", return_value=root), \
                 mock.patch.object(hosted.sys, "argv",
                                   ["ci_validation_hosted_receipt.py", "prepare", "sample"]), \
                 mock.patch.object(hosted, "hosted_directory", return_value=directory), \
                 mock.patch.object(hosted, "prepare", return_value=37) as prepare, \
                 contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
                self.assertEqual(hosted.main(), 37)
            prepare.assert_called_once()
            self.assertEqual(stdout.getvalue(), "")
            self.assertEqual(stderr.getvalue(), "")

    def test_writer_enforces_the_same_chunk_limit_before_output(self):
        with mock.patch.object(hosted, "LOG_CHUNK_SIZE", 4, create=True), \
             mock.patch.object(hosted, "LOG_MAX_CHUNKS", 3, create=True):
            value = {"x": "a"}
            stream = io.StringIO()
            with contextlib.redirect_stdout(stream):
                hosted.emit("package", "sample", value)
            self.assertEqual(len(stream.getvalue().splitlines()), 3)
            self.assertEqual(hosted.decode_records(stream.getvalue()),
                             {("package", "sample"): value})
            overflow = io.StringIO()
            with contextlib.redirect_stdout(overflow), \
                 self.assertRaisesRegex(ValueError, "exceeds bounds"):
                hosted.emit("package", "sample", {"x": "ab"})
            self.assertEqual(overflow.getvalue(), "")

    def test_chunked_log_records_are_integrity_checked_not_reuse_evidence(self):
        value = {"sample": "x" * 9000, "reuse": {"admissible": False}}
        stream = io.StringIO()
        with contextlib.redirect_stdout(stream):
            hosted.emit("package", "sample", value)
        lines = stream.getvalue().splitlines()
        self.assertGreater(len(lines), 1)
        timestamped = "\n".join("job\ttest\t2026-12-05T00:00:00.000Z " + line for line in lines)
        self.assertEqual(hosted.decode_records(timestamped), {("package", "sample"): value})
        for altered in (
            lines[:-1],
            lines + [lines[0]],
            [lines[0][:-1] + ("A" if lines[0][-1] != "A" else "B")] + lines[1:],
        ):
            with self.assertRaises(ValueError):
                hosted.decode_records("\n".join(altered))
        with self.assertRaisesRegex(ValueError, "complete hosted job"):
            hosted.logged_execution(stream.getvalue())


if __name__ == "__main__":
    unittest.main()
