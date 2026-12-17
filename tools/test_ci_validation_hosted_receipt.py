"""Contract tests for the additive hosted native evidence boundary."""

import base64
import contextlib
import copy
import hashlib
import io
import json
import os
import subprocess
import tempfile
import unittest
import uuid
import xml.etree.ElementTree as ET
from pathlib import Path, PurePosixPath, PureWindowsPath
from unittest import mock

import ci_validation_hosted_receipt as hosted


class HostedFormatTests(unittest.TestCase):
    def test_original_ipc_report_replays_only_exact_receipt(self):
        import test_ci_validation_receipt as fixture

        raw = fixture.JUNIT.encode()
        _, inventory, result = hosted.outcomes.reconcile_details(json.dumps(fixture.native_inventory()).encode(), raw, 0)
        value = {"inventory": inventory, "receipt": {"outcomes": result, "artifacts": {
            "junit.xml": hashlib.sha256(raw).hexdigest()}}}
        encoded = hosted.retain_junit(raw, value)
        self.assertEqual(base64.b64decode(encoded), raw)
        with mock.patch.object(hosted, "LOG_MAX_CHUNKS", 1):
            limit = len(base64.b64encode(hosted.canonical_bytes(dict(value, junit_base64=encoded))))
            with mock.patch.object(hosted, "LOG_CHUNK_SIZE", limit):
                self.assertEqual(hosted.retain_junit(raw, value), encoded)
            with mock.patch.object(hosted, "LOG_CHUNK_SIZE", limit - 1):
                self.assertIsNone(hosted.retain_junit(raw, value))
                hosted._bounded_record(value)
        value["junit_base64"] = encoded
        hosted.replay_junit(value)
        for invalid in (None, "", "bad", encoded + "!", base64.b64encode(raw + b" ").decode()):
            with self.subTest(invalid=str(invalid)[:10]), self.assertRaises(ValueError):
                hosted.replay_junit(dict(value, junit_base64=invalid))
        for changed in (raw.replace(b"alpha", b"other"), raw.replace(b"beta", b"alpha")):
            value["receipt"]["artifacts"]["junit.xml"] = hashlib.sha256(changed).hexdigest()
            with self.assertRaises(ValueError):
                hosted.replay_junit(dict(value, junit_base64=base64.b64encode(changed).decode()))

    def test_report_retention_excludes_output_and_oversize(self):
        import test_ci_validation_receipt as fixture

        for content in (b"<system-out>output</system-out>", b"<system-err/>",
                        b"<!--comment-->", b"<?other detail?>", b" " * 262145):
            raw = fixture.JUNIT.encode().replace(b"</testsuites>", content + b"</testsuites>")
            self.assertIsNone(hosted.retain_junit(raw, {}))

    def test_unexpected_report_metadata_never_enters_log(self):
        import test_ci_validation_receipt as fixture

        for before, after in (("nextest-run", "private-value"), ("nextest-run", 'nextest-run" uuid="private'),
                              ("nextest-run", 'nextest-run" xmlns:extra="urn:private'),
                              ("0.002", "unexpected"), ("2026-12-05T00:00:00Z", "private")):
            raw = fixture.JUNIT.replace(before, after).encode()
            self.assertIsNone(hosted.retain_junit(raw, {}))

    def test_ipc_dependency_observation_is_scoped(self):
        with mock.patch("ci_validation_local_reuse.dependency_key", return_value="a"*64) as key:
            for package, platform in (("keld-host", "macos-latest"), ("keld-ipc", "windows-latest")):
                self.assertIsNone(hosted.ipc_dependencies(Path.cwd(), package, platform))
            key.assert_not_called()
            self.assertEqual(hosted.ipc_dependencies(Path.cwd(), "keld-ipc", "macos-latest"), "a"*64)
            key.assert_called_once_with(Path.cwd())


    def test_case_plan_partitions_the_existing_route_without_authorizing_reuse(self):
        record = {"packages": ["keld-host"], "platform": "macos-latest",
                  "architecture": "arm64", "candidate": {"dirty": False},
                  "origin": {}, "required_check_authority": False, "reuse": {"admissible": False}}
        active = {"binary_id": "keld-host", "test_name": "active"}
        ignored = dict(active, test_name="child", reason="ignored")
        gui = {"binary_id": "keld-host::no_flag_macos", "status": "skipped"}
        inventory = {"selected": [active], "ignored": [ignored], "filtered": [],
                     "undiscovered_suites": [gui], "discovered_count": 2}
        decide = hosted.planner.hosted_decision
        result = decide(record, "keld-host", inventory)
        self.assertEqual(result["fresh"], [active])
        self.assertEqual(result["ignored"], [ignored])
        self.assertEqual(result["deferred_suites"], [gui])
        self.assertEqual(result["reused"], [])
        self.assertFalse(result["required_check_authority"])
        for change in ({"filtered": [active]}, {"ignored": [active]}, {"discovered_count": 3},
                       {"undiscovered_suites": [gui, gui]}):
            with self.subTest(change=change), self.assertRaises(ValueError):
                decide(record, "keld-host", {**inventory, **change})
        for change in ({"platform": "windows-latest"}, {"reuse": {"admissible": True}},
                       {"candidate": {"dirty": True}}, {"packages": []}):
            with self.subTest(change=change), self.assertRaises(ValueError):
                decide({**record, **change}, "keld-host", inventory)

    def test_job_record_preflight_precedes_completion_write_and_logs(self):
        output = io.StringIO()
        with (mock.patch.object(hosted, "LOG_CHUNK_SIZE", 4),
              mock.patch.object(hosted, "LOG_MAX_CHUNKS", 3),
              mock.patch.object(hosted.native, "write_json") as write,
              contextlib.redirect_stdout(output)):
            with self.assertRaisesRegex(ValueError, "exceeds bounds"):
                hosted._publish_completed_job(Path("output"), "windows-latest", {"x": "ab"},
                                              [("sample", {"x": "a"})])
        write.assert_not_called()
        self.assertEqual(output.getvalue(), "")

    def test_job_completion_requires_both_record_flushes(self):
        class FailingOutput(io.StringIO):
            def __init__(self, failed_flush):
                super().__init__()
                self.failed_flush = failed_flush
                self.flush_count = 0

            def flush(self):
                self.flush_count += 1
                if self.flush_count == self.failed_flush:
                    raise OSError("fixture log flush failed")
                super().flush()

        for failed_flush in (1, 2):  # package, then job
            with self.subTest(failed_flush=failed_flush), tempfile.TemporaryDirectory() as directory:
                path = Path(directory)
                with (contextlib.redirect_stdout(FailingOutput(failed_flush)),
                      self.assertRaisesRegex(OSError, "fixture log flush failed")):
                    hosted._publish_completed_job(path, "windows-latest", {"x": "job"},
                                                  [("sample", {"x": "package"})])
                self.assertFalse((path / "execution.json").exists())

    def test_job_completion_refuses_existing_report_before_logs(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            report = path / "execution.json"
            report.write_bytes(b"earlier evidence")
            output = io.StringIO()
            with (contextlib.redirect_stdout(output), self.assertRaises(FileExistsError)):
                hosted._publish_completed_job(path, "windows-latest", {"x": "job"},
                                              [("sample", {"x": "package"})])
            self.assertEqual(report.read_bytes(), b"earlier evidence")
            self.assertEqual(output.getvalue(), "")

    def test_job_completion_retains_report_bytes_and_log_records(self):
        job = {"x": "job"}
        package = {"x": "package"}
        output = io.StringIO()
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            with contextlib.redirect_stdout(output):
                hosted._publish_completed_job(path, "windows-latest", job, [("sample", package)])
            expected = (json.dumps(job, sort_keys=True, indent=2, ensure_ascii=False) + "\n").encode()
            self.assertEqual((path / "execution.json").read_bytes(), expected)
        self.assertEqual(hosted.decode_records(output.getvalue()),
                         {("job", "windows-latest"): job, ("package", "sample"): package})

    def test_record_digest_matches_existing_utf8_lf_serialization(self):
        record = {"name": "café", "items": [1, {"status": "okay"}]}
        expected = (json.dumps(record, sort_keys=True, indent=2, ensure_ascii=False) + "\n").encode("utf-8")
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "ordinary.json"
            hosted.native.write_json(path, record)
            self.assertEqual(path.read_bytes(), expected)
            self.assertEqual(hosted.native.json_record_digest(record), hashlib.sha256(expected).hexdigest())

    def test_record_array_type_check_allows_empty_and_populated_lists(self):
        hosted.require_normalized_arrays({"items": [], "pending": [1]}, ("items", "pending"))
        for value in ({}, "", 0, None):
            with self.subTest(value=value), self.assertRaisesRegex(ValueError, "must be a JSON array"):
                hosted.require_normalized_arrays({"items": value}, ("items",))


class HostedReceiptTests(unittest.TestCase):
    def _logged_package_fixture(self, root, inventory, result, compiler, *,
                                package="fixture", job_os="ubuntu-latest",
                                invocation_os="linux", architecture="arm64",
                                invocation_architecture=None, native_exit_code=0, existing_route=None):
        """Write every digest afresh, including the enclosing job log record."""
        candidate = {"commit": "a" * 40, "committed_tree": "b" * 40, "dirty": False}
        route = {"schema": hosted.SCHEMA, "candidate": candidate, "packages": [package],
                 "platform": job_os, "architecture": architecture,
                 "existing_route": {"KELD_CI_PACKAGES": [package],
                                    "KELD_CI_UBUNTU_PACKAGES": [package]},
                 "origin": {}, "required_check_authority": False,
                 "reuse": {"admissible": False}}
        if existing_route is not None:
            route["existing_route"] = existing_route
        hosted.native.write_json(root / "route.json", route)
        hosted.native.write_json(root / "build-inputs.json", compiler)
        route_digest = hosted.native.digest(root / "route.json")
        config = (PureWindowsPath("C:/runner/temp") if job_os == "windows-latest"
                  else PurePosixPath("/runner/temp")) / package / "reporting.toml"
        listed, run = hosted.package_commands(package, job_os, config)
        receipt = {"schema": hosted.native.SCHEMA, "native_exit_code": native_exit_code,
                   "reuse": {"admissible": False}, "outcomes": result,
                   "invocation": {"candidate": candidate, "origin": {},
                                  "platform": {"os": invocation_os,
                                               "architecture": (architecture if
                                                                invocation_architecture is None
                                                                else invocation_architecture)},
                                  "route_sha256": route_digest,
                                  "list_command": listed, "run_command": run},
                   "artifacts": {"build-inputs.json": hosted.native.digest(root / "build-inputs.json")}}
        hosted.native.write_json(root / "receipt.json", receipt)
        value = hosted.envelope(receipt, inventory, compiler)
        row = {"package": package, "receipt_sha256": hosted.native.digest(root / "receipt.json"),
               "logged_record_sha256": hashlib.sha256(hosted.canonical_bytes(value)).hexdigest(),
               "counts": result["counts"]}
        job = dict(route, package_receipts=[row], route_sha256=route_digest)
        log = io.StringIO()
        with contextlib.redirect_stdout(log):
            hosted.emit("package", package, value)
            hosted.emit("job", job_os, job)
        # This check proves that every mutation below changes a self-consistent
        # digest-bound envelope, not merely a stale checksum.
        self.assertEqual(hosted.decode_records(log.getvalue()),
                         {("package", package): value, ("job", job_os): job})
        return log.getvalue()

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
            sandbox = Path(temporary).resolve()
            root = sandbox / "checkout"
            root.mkdir()
            # Hosted workflows keep receipts under RUNNER_TEMP, outside the checkout.
            directory = sandbox / "runner-temp" / "hosted"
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
                                   return_value={"z.rs", "a:notes.md", "a.rs"}) as enumerate_tracked, \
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
                                        "candidate": candidate, "paths": ["a.rs", "a:notes.md", "z.rs"]})
            digest = hosted.native.digest(directory / "tracked-files.json")
            self.assertEqual(checked["tracked_files_sha256"], digest)
            self.assertEqual(tracked, {"a.rs", "a:notes.md", "z.rs"})
            with self.assertRaisesRegex(ValueError, "tracked-file snapshot"):
                hosted.tracked_snapshot(directory, dict(checked, platform="windows-latest"))
            self.assertEqual(hosted.read(directory / "tools.json")["tracked_files_sha256"], digest)

            # Keep the changed path list structurally valid to reach both hash checks.
            snapshot["paths"].append("zz-late-reader.rs")
            (directory / "tracked-files.json").write_text(
                json.dumps(snapshot), encoding="utf-8")
            changed_digest = hosted.native.digest(directory / "tracked-files.json")
            route_record = hosted.read(directory / "route.json")
            tools = hosted.read(directory / "tools.json")
            for stale in ("route", "tools"):
                with self.subTest(stale=stale):
                    route_record["tracked_files_sha256"] = digest if stale == "route" else changed_digest
                    tools["tracked_files_sha256"] = digest if stale == "tools" else changed_digest
                    (directory / "tools.json").write_text(json.dumps(tools), encoding="utf-8")
                    with self.assertRaisesRegex(ValueError, "tracked-file snapshot"):
                        hosted.tracked_snapshot(directory, route_record)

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

    def test_normalized_dispositions_require_case_suites_in_census(self):
        import test_ci_validation_receipt as fixture

        _, inventory, result = hosted.outcomes.reconcile_details(
            fixture.native_inventory(), fixture.JUNIT, 0)
        hosted.check_normalized_dispositions(inventory, result)

        duplicate_suites = dict(inventory, suite_ids=["fixture", "fixture"])
        with self.assertRaisesRegex(ValueError, "suite IDs"):
            hosted.check_normalized_dispositions(duplicate_suites, result)

        # A stale census label disagrees with the ordinary case rows.
        inconsistent = dict(inventory, suite_ids=["other-suite"])
        with self.assertRaisesRegex(ValueError, "suite"):
            hosted.check_normalized_dispositions(inconsistent, result)

        # A skipped native suite can be listed without any discovered cases.
        native = fixture.native_inventory()
        native["rust-suites"]["skipped-suite"] = dict(
            native["rust-suites"]["fixture"], status="skipped", testcases={},
            **{"binary-id": "skipped-suite"})
        _, inventory, result = hosted.outcomes.reconcile_details(native, fixture.JUNIT, 0)
        hosted.check_normalized_dispositions(inventory, result)
        for suite in ("other-suite", "fixture"):
            with self.subTest(suite=suite), self.assertRaisesRegex(ValueError, "suite"):
                undiscovered = [{"binary_id": suite, "status": "skipped"}]
                hosted.check_normalized_dispositions(
                    dict(inventory, undiscovered_suites=undiscovered),
                    dict(result, undiscovered_suites=undiscovered))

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
                stderr = io.StringIO()
                with self.subTest(phase=phase), \
                     io.TextIOWrapper(io.BytesIO(), encoding="utf-8", newline="\r\n",
                                      write_through=True) as stdout, \
                     mock.patch.object(hosted.Path, "cwd", return_value=root), \
                     mock.patch.object(hosted.sys, "argv", argv), \
                     mock.patch.object(hosted, "hosted_directory",
                                       side_effect=ValueError("runner evidence directory unavailable")), \
                     contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
                    self.assertEqual(hosted.main(), 0)
                    self.assertIn("continuing native coverage", stderr.getvalue())
                    expected = ("keld-ci:" + fallback.resolve().as_posix() + "\n").encode("utf-8")
                    self.assertEqual(stdout.buffer.getvalue(), expected if phase == "prepare" else b"")

            stdout, stderr = io.StringIO(), io.StringIO()
            with mock.patch.object(hosted.Path, "cwd", return_value=root), \
                 mock.patch.object(hosted.sys, "argv", ["ci_validation_hosted_receipt.py", "finish"]), \
                 mock.patch.object(hosted, "hosted_directory",
                                   side_effect=ValueError("runner evidence directory unavailable")), \
                 contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
                self.assertEqual(hosted.main(), 1)
            self.assertEqual(stdout.getvalue(), "")
            self.assertIn("hosted native evidence:", stderr.getvalue())

    def test_successful_begin_emits_exact_shell_identity(self):
        token = "a" * 32
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary).resolve()
            directory = root / "runner"
            with (io.TextIOWrapper(io.BytesIO(), encoding="utf-8", newline="\r\n",
                                   write_through=True) as stdout,
                  mock.patch.object(hosted.Path, "cwd", return_value=root),
                  mock.patch.object(hosted.sys, "argv", ["receipt", "begin"]),
                  mock.patch("uuid.uuid4", return_value=uuid.UUID(hex=token)),
                  mock.patch.object(hosted, "hosted_directory", return_value=directory),
                  mock.patch.object(hosted, "begin") as begin,
                  contextlib.redirect_stdout(stdout)):
                self.assertEqual(hosted.main(), 0)
                begin.assert_called_once()
                self.assertEqual(stdout.buffer.getvalue(), token.encode("ascii") + b"\n")

    def test_failed_begin_cannot_read_an_existing_invocation(self):
        with tempfile.TemporaryDirectory() as temporary:
            parent = Path(temporary).resolve()
            root = parent / "checkout"
            fallback = root / ".config" / "nextest-empty-tool.toml"
            fallback.parent.mkdir(parents=True)
            fallback.write_text("", encoding="utf-8")
            runner = parent / "runner"
            runner.mkdir()
            token = "a" * 32
            # Keep both the legacy fixed directory and the colliding fresh ID.
            for name in ("keld-tia-hosted", "keld-tia-hosted-" + token):
                old = runner / name
                old.mkdir()
                (old / "route.json").write_text("old invocation", encoding="utf-8")
            inherited = "b" * 32
            env = {"RUNNER_TEMP": str(runner), "KELD_TIA_HOSTED_INVOCATION": inherited}
            output, error = io.StringIO(), io.StringIO()
            with (mock.patch.object(hosted.Path, "cwd", return_value=root),
                  mock.patch.dict(os.environ, env, clear=True),
                  mock.patch.object(hosted.sys, "argv", ["receipt", "begin"]),
                  mock.patch("uuid.uuid4", return_value=uuid.UUID(hex=token)),
                  mock.patch.object(hosted, "route", return_value={}),
                  mock.patch.object(hosted.native, "capture",
                                    return_value="cargo-nextest 0.9.149 (fixture)"),
                  contextlib.redirect_stdout(output), contextlib.redirect_stderr(error)):
                self.assertEqual(hosted.main(), 0)
            self.assertFalse((runner / ("keld-tia-hosted-" + inherited)).exists())
            self.assertEqual(output.getvalue(), "")
            self.assertIn("continuing native coverage", error.getvalue())

            # Model the shell's captured begin result: failure must replace,
            # not retain, the previously inherited invocation identity.
            env["KELD_TIA_HOSTED_INVOCATION"] = output.getvalue().strip()
            for phase, argv, status in (
                    ("prepare", ["receipt", "prepare", "sample"], 0),
                    ("complete", ["receipt", "complete", "sample"], 0),
                    ("finish", ["receipt", "finish"], 1)):
                with self.subTest(phase=phase):
                    error = io.StringIO()
                    with (io.TextIOWrapper(io.BytesIO(), encoding="utf-8", newline="\r\n",
                                           write_through=True) as output,
                          mock.patch.object(hosted.Path, "cwd", return_value=root),
                          mock.patch.dict(os.environ, env, clear=True),
                          mock.patch.object(hosted.sys, "argv", argv),
                          mock.patch.object(hosted, phase,
                                            side_effect=AssertionError("stale invocation reached")) as operation,
                          contextlib.redirect_stdout(output), contextlib.redirect_stderr(error)):
                        self.assertEqual(hosted.main(), status)
                        operation.assert_not_called()
                        expected = ("keld-ci:" + fallback.as_posix() + "\n").encode("utf-8")
                        self.assertEqual(output.buffer.getvalue(), expected if phase == "prepare" else b"")
            for old in runner.iterdir():
                self.assertEqual((old / "route.json").read_text(encoding="utf-8"), "old invocation")
                self.assertFalse((old / "execution.json").exists())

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

    def test_deeply_nested_log_is_rejected_without_traceback(self):
        raw = b'{"nested":' + b"[" * 3000 + b"0" + b"]" * 3000 + b"}"
        encoded = base64.b64encode(raw).decode("ascii")
        chunks = [encoded[i:i + hosted.LOG_CHUNK_SIZE]
                  for i in range(0, len(encoded), hosted.LOG_CHUNK_SIZE)]
        digest = hashlib.sha256(raw).hexdigest()
        lines = [f"{hosted.LOG_PREFIX} job ubuntu-latest {i}/{len(chunks)} {digest} {chunk}"
                 for i, chunk in enumerate(chunks, 1)]
        text = "\n".join(lines)
        with tempfile.TemporaryDirectory() as temporary:
            log = Path(temporary) / "job.log"
            log.write_text(text, encoding="utf-8")
            stdout, stderr = io.StringIO(), io.StringIO()
            # The Python scanner reaches the recursion limit on every
            # supported interpreter, unlike some versions of the C scanner.
            with (mock.patch.object(json.scanner, "make_scanner", json.scanner.py_make_scanner),
                  mock.patch.object(hosted.sys, "argv", ["receipt", "read-log", str(log)]),
                  contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr)):
                self.assertEqual(hosted.main(), 1)
            self.assertEqual(stdout.getvalue(), "")
            self.assertIn("hosted log evidence:", stderr.getvalue())
            self.assertIn("nesting", stderr.getvalue())
            self.assertNotIn("Traceback", stderr.getvalue())
        with (mock.patch.object(json.scanner, "make_scanner", json.scanner.py_make_scanner),
              self.assertRaisesRegex(ValueError, "nesting")):
            hosted.decode_records(text)

    def test_saved_compiler_observation_must_match_receipt_artifact(self):
        import test_ci_validation_receipt as fixture

        _, inventory, result = hosted.outcomes.reconcile_details(
            fixture.native_inventory(), fixture.JUNIT, 0)
        candidate = {"commit": "a" * 40, "committed_tree": "b" * 40, "dirty": False}
        route = {"schema": hosted.SCHEMA, "candidate": candidate, "packages": ["fixture"],
                 "platform": "ubuntu-latest", "architecture": "arm64",
                 "existing_route": {"KELD_CI_PACKAGES": ["fixture"],
                                    "KELD_CI_UBUNTU_PACKAGES": ["fixture"]},
                 "origin": {}, "required_check_authority": False,
                 "reuse": {"admissible": False}}
        compiler = {"schema": hosted.build_inputs.SCHEMA,
                    "scope": "direct-compiler-input-observation", "required_check_authority": False,
                    "reuse": {"admissible": False},
                    "suites": {"fixture": {"package": "fixture", "binary_name": "fixture",
                                          "kind": "lib", "selected_cases": 2, "ignored_cases": 1,
                                          "status": "observed", "binary_sha256": "b" * 64,
                                          "binary_bytes": 123, "direct_inputs": {
                        "status": "observed", "tracked_inputs": {"café.rs": "a" * 64},
                        "external_input_count": 0, "untracked_input_count": 0,
                        "environment_record_count": 0,
                        "unavailable_tracked_count": 1, "unavailable_tracked_paths": ["src/missing.rs"],
                    }}}}
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            # The expected artifact digest comes from the actual file writer.
            hosted.native.write_json(root / "route.json", route)
            hosted.native.write_json(root / "build-inputs.json", compiler)
            route_digest = hosted.native.digest(root / "route.json")
            listed, run = hosted.package_commands(
                "fixture", "ubuntu-latest", PurePosixPath("/runner/temp/fixture/reporting.toml"))
            receipt = {"schema": hosted.native.SCHEMA, "native_exit_code": 0,
                       "reuse": {"admissible": False}, "outcomes": result,
                       "invocation": {"candidate": candidate, "origin": {},
                                      "platform": {"os": "linux", "architecture": "arm64"},
                                      "route_sha256": route_digest,
                                      "list_command": listed, "run_command": run},
                       "artifacts": {"build-inputs.json": hosted.native.digest(root / "build-inputs.json")}}
            hosted.native.write_json(root / "receipt.json", receipt)
            receipt_digest = hosted.native.digest(root / "receipt.json")
            for fault in (None, "artifact-digest", "inconsistent-paths"):
                with self.subTest(fault=fault):
                    observed = json.loads(json.dumps(compiler))
                    direct = observed["suites"]["fixture"]["direct_inputs"]
                    if fault == "artifact-digest":
                        direct["tracked_inputs"]["café.rs"] = "b" * 64
                    if fault == "inconsistent-paths":
                        direct["unavailable_tracked_paths"] = []
                        # An honest digest cannot rescue contradictory contents.
                        inconsistent = root / "inconsistent-build-inputs.json"
                        hosted.native.write_json(inconsistent, observed)
                        receipt["artifacts"]["build-inputs.json"] = hosted.native.digest(inconsistent)
                        inconsistent_receipt = root / "inconsistent-receipt.json"
                        hosted.native.write_json(inconsistent_receipt, receipt)
                        receipt_digest = hosted.native.digest(inconsistent_receipt)
                    value = hosted.envelope(receipt, inventory, observed)
                    row = {"package": "fixture", "receipt_sha256": receipt_digest,
                           "logged_record_sha256": hashlib.sha256(hosted.canonical_bytes(value)).hexdigest(),
                           "counts": result["counts"]}
                    report = dict(route, package_receipts=[row], route_sha256=route_digest)
                    log = io.StringIO()
                    with contextlib.redirect_stdout(log):
                        hosted.emit("package", "fixture", value)
                        hosted.emit("job", "ubuntu-latest", report)
                    if fault:
                        expected = ("compiler.input artifact digest" if fault == "artifact-digest"
                                    else "inconsistent unavailable compiler input paths")
                        with self.assertRaisesRegex(ValueError, expected):
                            hosted.logged_execution(log.getvalue())
                    else:
                        decoded = hosted.logged_execution(log.getvalue())
                        self.assertEqual(decoded["packages"]["fixture"]["build_inputs"], compiler)
                        self.assertFalse(decoded["reuse"]["admissible"])
                        self.assertFalse(decoded["origin_authenticated"])

    def test_rebound_ordinary_package_contradictions_are_rejected(self):
        import test_ci_validation_receipt as fixture

        native_inventory = fixture.native_inventory()
        _, inventory, result = hosted.outcomes.reconcile_details(
            native_inventory, fixture.JUNIT, 0, allow_empty=True)
        compiler = {"schema": hosted.build_inputs.SCHEMA,
                    "scope": "direct-compiler-input-observation", "required_check_authority": False,
                    "reuse": {"admissible": False},
                    "suites": {"fixture": {"package": "fixture", "binary_name": "fixture",
                                          "kind": "lib", "selected_cases": 2, "ignored_cases": 1,
                                          "status": "unavailable", "reason": "binary missing",
                                          "direct_inputs": {"status": "unavailable",
                                                            "tracked_inputs": {}}}}}

        filtered = json.loads(json.dumps(native_inventory))
        filtered["rust-suites"]["fixture"]["testcases"]["beta"]["filter-match"] = {
            "status": "mismatch", "reason": "test filter"}
        xml = ET.fromstring(fixture.JUNIT)
        suite = xml.find("testsuite")
        suite.remove(next(row for row in suite if row.get("name") == "beta"))
        suite.set("tests", "2")
        xml.set("tests", "2")
        _, filtered_inventory, filtered_result = hosted.outcomes.reconcile_details(
            filtered, ET.tostring(xml, encoding="unicode"), 0, allow_empty=True)
        filtered_compiler = json.loads(json.dumps(compiler))
        filtered_compiler["suites"]["fixture"]["selected_cases"] = 1

        extra_skipped = json.loads(json.dumps(native_inventory))
        extra_skipped["rust-suites"]["unexpected"] = {
            "binary-id": "unexpected", "binary-name": "unexpected",
            "package-name": "fixture", "kind": "test", "status": "skipped", "testcases": {}}
        _, skipped_inventory, skipped_result = hosted.outcomes.reconcile_details(
            extra_skipped, fixture.JUNIT, 0, allow_empty=True)
        skipped_compiler = json.loads(json.dumps(compiler))
        skipped_compiler["suites"]["unexpected"] = {
            "package": "fixture", "binary_name": "unexpected", "kind": "test",
            "selected_cases": 0, "ignored_cases": 0,
            "status": "unavailable", "reason": "binary missing",
            "direct_inputs": {"status": "unavailable", "tracked_inputs": {}}}

        foreign_compiler = json.loads(json.dumps(compiler))
        foreign_compiler["suites"]["fixture"]["package"] = "other-package"
        variants = (
            ("filtered", filtered_inventory, filtered_result, filtered_compiler, "linux",
             "filtered"),
            ("foreign-package", inventory, result, foreign_compiler, "linux", "package"),
            ("unauthorized-skip", skipped_inventory, skipped_result, skipped_compiler, "linux",
             "skipped"),
            ("windows-in-ubuntu", inventory, result, compiler, "win32", "platform"),
        )
        for name, cases, outcomes, observed, invocation_os, reason in variants:
            with self.subTest(contradiction=name), tempfile.TemporaryDirectory() as tmp:
                log = self._logged_package_fixture(
                    Path(tmp), cases, outcomes, observed, invocation_os=invocation_os)
                with self.assertRaisesRegex(ValueError, reason):
                    hosted.logged_execution(log)

        with tempfile.TemporaryDirectory() as tmp:
            log = self._logged_package_fixture(Path(tmp), inventory, result, compiler)
            decoded = hosted.logged_execution(log)
            self.assertEqual(decoded["packages"]["fixture"]["receipt"]["outcomes"], result)
            self.assertFalse(decoded["reuse"]["admissible"])

    def test_rebound_normalized_records_must_match_native_producer(self):
        import test_ci_validation_receipt as fixture

        _, inventory, result = hosted.outcomes.reconcile_details(
            fixture.native_inventory(), fixture.JUNIT, 0, allow_empty=True)
        compiler = {"schema": hosted.build_inputs.SCHEMA,
                    "scope": "direct-compiler-input-observation",
                    "required_check_authority": False, "reuse": {"admissible": False},
                    "suites": {"fixture": {"package": "fixture", "binary_name": "fixture",
                                          "kind": "lib", "selected_cases": 2, "ignored_cases": 1,
                                          "status": "unavailable", "reason": "binary missing",
                                          "direct_inputs": {"status": "unavailable",
                                                            "tracked_inputs": {}}}}}
        for fault in (None, "empty-name", "wrong-reason", "receipt-boolean", "outcome-boolean",
                      "outcome-schema", "outcome-scope", "compiler-authority"):
            with self.subTest(fault=fault), tempfile.TemporaryDirectory() as tmp:
                cases, outcomes, observed = json.loads(json.dumps([inventory, result, compiler]))
                receipt_exit = 0
                if fault == "empty-name":
                    cases["selected"][0]["test_name"] = ""
                    outcomes["passed"][0]["test_name"] = ""
                elif fault == "wrong-reason":
                    cases["ignored"][0]["reason"] = "test filter"
                    outcomes["ignored"][0]["reason"] = "test filter"
                elif fault == "receipt-boolean":
                    receipt_exit = False
                elif fault == "outcome-boolean":
                    outcomes["native_exit_code"] = False
                elif fault == "outcome-schema":
                    outcomes["schema"] = "wrong"
                elif fault == "outcome-scope":
                    outcomes["scope"] = "wrong"
                elif fault == "compiler-authority":
                    observed["required_check_authority"] = True
                log = self._logged_package_fixture(
                    Path(tmp), cases, outcomes, observed, native_exit_code=receipt_exit)
                if fault is None:
                    decoded = hosted.logged_execution(log)
                    self.assertEqual(decoded["packages"]["fixture"]["receipt"]["outcomes"], result)
                    self.assertFalse(decoded["required_check_authority"])
                    self.assertFalse(decoded["reuse"]["admissible"])
                else:
                    with self.assertRaises(ValueError):
                        hosted.logged_execution(log)

    def test_mac_host_exception_and_zero_case_package_remain_valid(self):
        import test_ci_validation_receipt as fixture

        raw = fixture.native_inventory()
        raw["rust-suites"]["fixture"]["package-name"] = "keld-host"
        raw["rust-suites"]["no_flag_macos"] = {
            "binary-id": "no_flag_macos", "binary-name": "no_flag_macos",
            "package-name": "keld-host", "kind": "test", "status": "skipped", "testcases": {}}
        _, inventory, result = hosted.outcomes.reconcile_details(
            raw, fixture.JUNIT, 0, allow_empty=True)
        compiler = {"schema": hosted.build_inputs.SCHEMA,
                    "scope": "direct-compiler-input-observation", "required_check_authority": False,
                    "reuse": {"admissible": False},
                    "suites": {
                        "fixture": {"package": "keld-host", "binary_name": "fixture", "kind": "lib",
                                    "selected_cases": 2, "ignored_cases": 1,
                                    "status": "unavailable", "reason": "binary missing",
                                    "direct_inputs": {"status": "unavailable", "tracked_inputs": {}}},
                        "no_flag_macos": {"package": "keld-host", "binary_name": "no_flag_macos",
                                          "kind": "test", "selected_cases": 0, "ignored_cases": 0,
                                          "status": "unavailable", "reason": "binary missing",
                                          "direct_inputs": {"status": "unavailable",
                                                            "tracked_inputs": {}}}}}
        with tempfile.TemporaryDirectory() as tmp:
            log = self._logged_package_fixture(Path(tmp), inventory, result, compiler,
                                               package="keld-host", job_os="macos-latest",
                                               invocation_os="darwin")
            self.assertEqual(hosted.logged_execution(log)["job"]["platform"], "macos-latest")
        for changed_key, replacement in (("binary_name", "other_gui"),
                                         ("kind", "lib")):
            with self.subTest(omitted_suite=changed_key), tempfile.TemporaryDirectory() as tmp:
                inconsistent = json.loads(json.dumps(compiler))
                inconsistent["suites"]["no_flag_macos"][changed_key] = replacement
                log = self._logged_package_fixture(
                    Path(tmp), inventory, result, inconsistent, package="keld-host",
                    job_os="macos-latest", invocation_os="darwin")
                with self.assertRaisesRegex(ValueError, "skipped suite"):
                    hosted.logged_execution(log)

        # An honest package may have no selected or ignored cases. The suite
        # is still 'listed'; it is not a skipped binary.
        empty = fixture.native_inventory()
        empty["rust-suites"]["fixture"]["testcases"] = {}
        empty["test-count"] = 0
        xml = '<testsuites tests="0" skipped="0" failures="0" errors="0" />'
        _, inventory, result = hosted.outcomes.reconcile_details(empty, xml, 0, allow_empty=True)
        zero_compiler = {"schema": hosted.build_inputs.SCHEMA,
                    "scope": "direct-compiler-input-observation", "required_check_authority": False,
                    "reuse": {"admissible": False},
                         "suites": {"fixture": {"package": "fixture", "binary_name": "fixture",
                                               "kind": "lib", "selected_cases": 0,
                                               "ignored_cases": 0,
                                               "status": "unavailable", "reason": "binary missing",
                                               "direct_inputs": {"status": "unavailable",
                                                                 "tracked_inputs": {}}}}}
        with tempfile.TemporaryDirectory() as tmp:
            log = self._logged_package_fixture(Path(tmp), inventory, result, zero_compiler)
            self.assertEqual(hosted.logged_execution(log)["packages"]["fixture"]["receipt"]
                             ["outcomes"]["counts"]["passed"], 0)

    def test_rebound_suite_counts_names_and_architecture_must_match_producer(self):
        import test_ci_validation_receipt as fixture

        _, inventory, result = hosted.outcomes.reconcile_details(
            fixture.native_inventory(), fixture.JUNIT, 0, allow_empty=True)
        baseline = {"schema": hosted.build_inputs.SCHEMA,
                    "scope": "direct-compiler-input-observation", "required_check_authority": False,
                    "reuse": {"admissible": False},
                    "suites": {"fixture": {"package": "fixture", "binary_name": "fixture",
                                          "kind": "lib", "selected_cases": 2, "ignored_cases": 1,
                                          "status": "unavailable", "reason": "binary missing",
                                          "direct_inputs": {"status": "unavailable",
                                                            "tracked_inputs": {}}}}}
        for key, wrong, reason in (
            ("selected_cases", 1, "case count"),
            ("ignored_cases", True, "case count"),
            ("binary_name", "", "binary"),
            ("kind", "", "kind"),
        ):
            with self.subTest(field=key), tempfile.TemporaryDirectory() as tmp:
                compiler = json.loads(json.dumps(baseline))
                compiler["suites"]["fixture"][key] = wrong
                log = self._logged_package_fixture(Path(tmp), inventory, result, compiler)
                with self.assertRaisesRegex(ValueError, reason):
                    hosted.logged_execution(log)
        for full, ubuntu, reason in (
            (["extra", "fixture"], ["fixture"], None),
            (["extra"], ["fixture"], "package universe"),
            (["fixture", "fixture"], ["fixture"], "package handoff"),
            (["fixture", "not a package"], ["fixture"], "package handoff"),
            (["fixture"], ["fixture", "fixture"], "package handoff"),
        ):
            with self.subTest(full=full, ubuntu=ubuntu), tempfile.TemporaryDirectory() as tmp:
                log = self._logged_package_fixture(
                    Path(tmp), inventory, result, baseline,
                    existing_route={"KELD_CI_PACKAGES": full, "KELD_CI_UBUNTU_PACKAGES": ubuntu})
                if reason is None:
                    self.assertEqual(hosted.logged_execution(log)["job"]["packages"], ubuntu)
                else:
                    with self.assertRaisesRegex(ValueError, reason):
                        hosted.logged_execution(log)
        # A Windows producer's absolute reporting path is parsed portably,
        # without opening or resolving it on the reader's current OS.
        with tempfile.TemporaryDirectory() as tmp:
            log = self._logged_package_fixture(
                Path(tmp), inventory, result, baseline,
                job_os="windows-latest", invocation_os="win32")
            self.assertEqual(hosted.logged_execution(log)["job"]["platform"], "windows-latest")
        # Recorded job machine identities are captured at begin, and may not
        # be guessed from a runner name. Only internal equality is required.
        with tempfile.TemporaryDirectory() as tmp:
            log = self._logged_package_fixture(Path(tmp), inventory, result, baseline,
                                               architecture="unusual_cpu_name")
            self.assertEqual(hosted.logged_execution(log)["job"]["architecture"],
                             "unusual_cpu_name")
        with tempfile.TemporaryDirectory() as tmp:
            mismatched = self._logged_package_fixture(
                Path(tmp), inventory, result, baseline, architecture="unusual_cpu_name",
                invocation_architecture="other_cpu")
            with self.assertRaisesRegex(ValueError, "architecture"):
                hosted.logged_execution(mismatched)

    def _producer_completed(self, sandbox, *, empty=False, availability="observed", prepare_only=False):
        """Use actual Git observation and native complete with retained raw reports."""
        import test_ci_validation_receipt as fixture

        root = sandbox / "checkout"
        root.mkdir()
        self.enterContext(mock.patch.dict(os.environ))
        for key in subprocess.check_output(
                ["git", "rev-parse", "--local-env-vars"], cwd=root, text=True).splitlines():
            os.environ.pop(key, None)
        os.environ.update({"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"})
        for args in (("init", "-q", "--template="), ("config", "maintenance.auto", "false"),
                     ("config", "user.name", "fixture"),
                     ("config", "user.email", "fixture@example.invalid"),
                     ("config", "commit.gpgsign", "false")):
            subprocess.check_call(["git", *args], cwd=root)
        (root / "source.rs").write_bytes(b"source fixture")
        (root / ".gitignore").write_text("target/\n", encoding="utf-8")
        subprocess.check_call(["git", "add", "."], cwd=root)
        subprocess.check_call(["git", "commit", "-qm", "fixture"], cwd=root)
        candidate = hosted.native.candidate(root)
        environment = {"GITHUB_SHA": candidate["commit"], "KELD_CI_PACKAGES": "fixture",
                       "KELD_CI_UBUNTU_PACKAGES": "fixture"}
        directory = sandbox / "hosted"
        dest = directory / "fixture"
        dest.mkdir(parents=True)
        record = hosted.route(root, environment)
        hosted.native.write_json(directory / "tracked-files.json", {
            "schema": hosted.TRACKED_SCHEMA, "candidate": candidate, "paths": [".gitignore", "source.rs"]})
        record["tracked_files_sha256"] = hosted.native.digest(directory / "tracked-files.json")
        hosted.native.write_json(directory / "route.json", record)
        hosted.native.write_json(directory / "tools.json", {
            "tracked_files_sha256": record["tracked_files_sha256"]})
        target = root / "target"
        target.mkdir()
        binary = target / "fixture-bin"
        binary.write_bytes(b"fixture binary")
        binary.with_suffix(".d").write_text("target/fixture-bin.d: source.rs\n",
                                            encoding="utf-8")
        if availability == "binary-unavailable":
            binary.unlink()
        elif availability == "direct-unavailable":
            binary.with_suffix(".d").unlink()
        raw = fixture.native_inventory()
        raw["rust-build-meta"]["target-directory"] = str(target)
        raw["rust-suites"]["fixture"]["binary-path"] = str(binary)
        junit = fixture.JUNIT
        if empty:
            raw["rust-suites"]["fixture"]["testcases"] = {}
            raw["test-count"] = 0
            junit = '<testsuites tests="0" skipped="0" failures="0" errors="0"/>'
        hosted.native.write_json(dest / "inventory.json", raw)
        (dest / "junit.xml").write_text(junit, encoding="utf-8")
        config = dest / "reporting.toml"
        hosted.native.write_reporting_config(config, dest / "junit.xml")
        listed, run = hosted.package_commands("fixture", record["platform"], config)
        hosted.native.write_json(dest / "invocation.json", {
            "candidate": candidate, "origin": record["origin"],
            "platform": {"os": hosted.sys.platform, "architecture": record["architecture"]},
            "route_sha256": hosted.native.digest(directory / "route.json"),
            "tracked_files_sha256": record["tracked_files_sha256"],
            "list_command": listed, "run_command": run, "build_input_observation": True})
        observed = hosted.build_inputs.observe(root, (dest / "inventory.json").read_bytes())
        direct = observed["suites"]["fixture"]["direct_inputs"]
        self.assertEqual(direct["tracked_inputs"],
                         {"source.rs": hashlib.sha256(b"source fixture").hexdigest()}
                         if availability == "observed" else {})
        hosted.native.write_json(dest / "build-inputs.json", observed)
        inventory = hosted.outcomes.inventory_details((dest / "inventory.json").read_bytes())[1]
        hosted.native.write_json(dest / "decision.json", hosted.planner.hosted_decision(record, "fixture", inventory))
        hosted.native.write_json(dest / "prepared.json", {
            "artifacts": {name: hosted.native.digest(dest / name) for name in (
                "invocation.json", "inventory.json", "reporting.toml", "build-inputs.json", "decision.json")},
            "discovery_seconds": 0, "prepared_at": 0})
        if not prepare_only:
            hosted.complete(root, directory, environment, "fixture")
        return root, directory, environment

    def test_changed_dependency_graph_prevents_completion(self):
        with tempfile.TemporaryDirectory() as temporary:
            root, directory, env = self._producer_completed(Path(temporary).resolve(), prepare_only=True)
            with mock.patch.object(hosted, "ipc_dependencies", return_value="b"*64):
                with self.assertRaisesRegex(ValueError, "dependency observation changed"):
                    hosted.complete(root, directory, env, "fixture")
            self.assertFalse((directory / "fixture" / "receipt.json").exists())

    def test_missing_decision_prevents_receipt(self):
        with tempfile.TemporaryDirectory(prefix="hosted-missing-decision-") as temporary:
            root, directory, environment = self._producer_completed(Path(temporary).resolve(), prepare_only=True)
            dest = directory / "fixture"
            (dest / "decision.json").unlink()
            with self.assertRaises(FileNotFoundError) as missing:
                hosted.complete(root, directory, environment, "fixture")
            self.assertEqual(Path(missing.exception.filename), dest / "decision.json")
            self.assertFalse((dest / "receipt.json").exists())

    def test_same_count_rebound_decision_prevents_receipt(self):
        with tempfile.TemporaryDirectory(prefix="hosted-drift-") as temporary:
            root, directory, environment = self._producer_completed(Path(temporary).resolve(), prepare_only=True)
            dest = directory / "fixture"
            inventory = hosted.outcomes.inventory_details((dest / "inventory.json").read_bytes())[1]
            inventory["selected"][0]["test_name"] = "aardvark"
            decision = hosted.planner.hosted_decision(hosted.read(directory / "route.json"), "fixture", inventory)
            self.assertNotEqual(decision, hosted.read(dest / "decision.json"))
            # Rebind the artifact digest so only the inventory identity check can reject it.
            (dest / "decision.json").unlink()
            hosted.native.write_json(dest / "decision.json", decision)
            prepared = hosted.read(dest / "prepared.json")
            prepared["artifacts"]["decision.json"] = hosted.native.digest(dest / "decision.json")
            (dest / "prepared.json").unlink()
            hosted.native.write_json(dest / "prepared.json", prepared)
            with self.assertRaisesRegex(ValueError, "hosted decision differs"):
                hosted.complete(root, directory, environment, "fixture")
            self.assertFalse((dest / "receipt.json").exists())

    def _rebound_log(self, sandbox, value, job):
        """Rebind all affected hashes after a mutation to the actual producer envelope."""
        artifact = sandbox / "rebound-compiler.json"
        hosted.native.write_json(artifact, value["build_inputs"])
        receipt = value["receipt"]
        receipt["artifacts"]["build-inputs.json"] = hosted.native.digest(artifact)
        artifact.unlink()
        receipt_file = sandbox / "rebound-receipt.json"
        hosted.native.write_json(receipt_file, receipt)
        row = job["package_receipts"][0]
        row.update(receipt_sha256=hosted.native.digest(receipt_file),
                   logged_record_sha256=hashlib.sha256(hosted.canonical_bytes(value)).hexdigest(),
                   counts=receipt["outcomes"]["counts"])
        receipt_file.unlink()
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            hosted.emit("package", "fixture", value)
            hosted.emit("job", job["platform"], job)
        self.assertEqual(hosted.decode_records(output.getvalue())[("package", "fixture")], value)
        return output.getvalue()

    def test_rebound_actual_completed_producer_domain(self):
        with tempfile.TemporaryDirectory(prefix="hosted-producer-") as temporary:
            sandbox = Path(temporary).resolve()
            root, directory, environment = self._producer_completed(sandbox, empty=True)
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                hosted.finish(root, directory, environment)
            baseline = hosted.logged_execution(output.getvalue())
            self.assertEqual(baseline["packages"]["fixture"]["inventory"]["discovered_count"], 0)
            for fault in ("list", "run", "reporting", "digest", "unavailable-map",
                          "boolean-discovered", "float-discovered"):
                with self.subTest(fault=fault):
                    value, job = copy.deepcopy((baseline["packages"]["fixture"], baseline["job"]))
                    invocation = value["receipt"]["invocation"]
                    direct = value["build_inputs"]["suites"]["fixture"]["direct_inputs"]
                    if fault == "list":
                        invocation["list_command"].append("--locked")
                    elif fault == "run":
                        invocation["run_command"].append("--locked")
                    elif fault == "reporting":
                        invocation["list_command"][-3] = "keld-ci:relative/reporting.toml"
                        invocation["run_command"][-1] = "keld-ci:relative/reporting.toml"
                    elif fault == "digest":
                        direct["tracked_inputs"]["source.rs"] = "invalid"
                    elif fault == "unavailable-map":
                        direct["status"] = "unavailable"
                    elif fault == "boolean-discovered":
                        value["inventory"]["discovered_count"] = False
                    elif fault == "float-discovered":
                        value["inventory"]["discovered_count"] = 0.0
                    log = self._rebound_log(sandbox, value, job)
                    with self.assertRaises(ValueError):
                        hosted.logged_execution(log)

            # The original count-only form remains advisory, including positive maps.
            value, job = copy.deepcopy((baseline["packages"]["fixture"], baseline["job"]))
            direct = value["build_inputs"]["suites"]["fixture"]["direct_inputs"]
            del direct["unavailable_tracked_paths"]
            direct["unavailable_tracked_count"] = 1
            self.assertFalse(hosted.logged_execution(self._rebound_log(sandbox, value, job))
                             ["reuse"]["admissible"])

    def test_actual_finish_refuses_mutated_completed_producer_before_emission(self):
        with tempfile.TemporaryDirectory(prefix="hosted-producer-") as temporary:
            sandbox = Path(temporary).resolve()
            root, directory, environment = self._producer_completed(sandbox)
            dest = directory / "fixture"
            receipt_path = dest / "receipt.json"
            compiler_path = dest / "build-inputs.json"
            original_receipt = receipt_path.read_bytes()
            original_compiler = compiler_path.read_bytes()
            for fault in ("receipt-exit", "outcome-exit", "outcome-count", "list", "run",
                          "digest", "unavailable-map"):
                with self.subTest(fault=fault):
                    receipt = hosted.outcomes._inventory_json(original_receipt)
                    compiler = hosted.outcomes._inventory_json(original_compiler)
                    direct = compiler["suites"]["fixture"]["direct_inputs"]
                    if fault == "receipt-exit":
                        receipt["native_exit_code"] = False
                    elif fault == "outcome-exit":
                        receipt["outcomes"]["native_exit_code"] = False
                    elif fault == "outcome-count":
                        receipt["outcomes"]["counts"]["ignored"] = True
                    elif fault == "list":
                        receipt["invocation"]["list_command"].append("--locked")
                    elif fault == "run":
                        receipt["invocation"]["run_command"].append("--locked")
                    elif fault == "digest":
                        direct["tracked_inputs"]["source.rs"] = "invalid"
                    elif fault == "unavailable-map":
                        direct["status"] = "unavailable"
                    compiler_path.unlink()
                    hosted.native.write_json(compiler_path, compiler)
                    receipt["artifacts"]["build-inputs.json"] = hosted.native.digest(compiler_path)
                    receipt_path.unlink()
                    hosted.native.write_json(receipt_path, receipt)
                    output = io.StringIO()
                    try:
                        with contextlib.redirect_stdout(output), self.assertRaises(ValueError):
                            hosted.finish(root, directory, environment)
                        self.assertEqual(output.getvalue(), "")
                        self.assertFalse((directory / "execution.json").exists())
                    finally:
                        receipt_path.write_bytes(original_receipt)
                        compiler_path.write_bytes(original_compiler)
                        (directory / "execution.json").unlink(missing_ok=True)
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                hosted.finish(root, directory, environment)
            self.assertEqual(hosted.logged_execution(output.getvalue())["packages"]["fixture"]
                             ["receipt"]["outcomes"]["counts"]["passed"], 2)

    def test_actual_producer_unavailable_observations_remain_valid(self):
        for availability, suite_status in (("direct-unavailable", "observed"),
                                           ("binary-unavailable", "unavailable")):
            with self.subTest(availability=availability), tempfile.TemporaryDirectory() as tmp:
                root, directory, environment = self._producer_completed(
                    Path(tmp).resolve(), availability=availability)
                output = io.StringIO()
                with contextlib.redirect_stdout(output):
                    hosted.finish(root, directory, environment)
                decoded = hosted.logged_execution(output.getvalue())
                suite = decoded["packages"]["fixture"]["build_inputs"]["suites"]["fixture"]
                self.assertEqual(suite["status"], suite_status)
                self.assertEqual(suite["direct_inputs"]["status"], "unavailable")
                self.assertEqual(suite["direct_inputs"]["tracked_inputs"], {})
                self.assertFalse(decoded["required_check_authority"])
                self.assertFalse(decoded["reuse"]["admissible"])

    def test_compiler_metadata_mutations_at_finish_and_offline_read(self):
        # Each mutant changes a single field of a real completed observation.
        # Rebind all hashes so rejection must come from semantic validation.
        cases = [
            ("suite", "binary_name", "other-binary", False),
            ("suite", "kind", "test", False),
            ("suite", "status", "unavailable", True),
            ("suite", "binary_sha256", "invalid", True),
            ("compiler", "scope", "wrong", True),
        ]
        cases.extend(("direct", key, value, True)
                     for key in ("external_input_count", "untracked_input_count",
                                 "environment_record_count")
                     for value in (-1, True, 1.25, "2", None))
        # Additional producer-shape boundaries, including a nonnegative integer size.
        cases.extend(("suite", "binary_bytes", value, True)
                     for value in (-1, True, 1.25, "2", None))
        cases.append(("suite", "status", "unknown", True))
        with tempfile.TemporaryDirectory(prefix="hosted-metadata-") as temporary:
            sandbox = Path(temporary).resolve()
            root, directory, environment = self._producer_completed(sandbox)
            dest = directory / "fixture"
            receipt_path = dest / "receipt.json"
            compiler_path = dest / "build-inputs.json"
            original_receipt = receipt_path.read_bytes()
            original_compiler = compiler_path.read_bytes()
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                hosted.finish(root, directory, environment)
            baseline = hosted.logged_execution(output.getvalue())
            self.assertFalse(baseline["required_check_authority"])
            self.assertFalse(baseline["origin_authenticated"])
            self.assertFalse(baseline["reuse"]["admissible"])
            (directory / "execution.json").unlink()
            for level, field, replacement, reader_rejects in cases:
                value, job = copy.deepcopy((baseline["packages"]["fixture"], baseline["job"]))
                compiler = value["build_inputs"]
                suite = compiler["suites"]["fixture"]
                {"compiler": compiler, "suite": suite,
                 "direct": suite["direct_inputs"]}[level][field] = replacement
                log = self._rebound_log(sandbox, value, job)
                with self.subTest(boundary="reader", field=field, value=replacement):
                    if reader_rejects:
                        with self.assertRaises(ValueError):
                            hosted.logged_execution(log)
                    else:
                        # The normalized log has no raw suite metadata. A
                        # plausible ordinary name/kind cannot be authenticated here.
                        self.assertFalse(hosted.logged_execution(log)["reuse"]["admissible"])
                with self.subTest(boundary="finish", field=field, value=replacement):
                    compiler_path.unlink()
                    hosted.native.write_json(compiler_path, compiler)
                    receipt_path.unlink()
                    hosted.native.write_json(receipt_path, value["receipt"])
                    output = io.StringIO()
                    try:
                        with contextlib.redirect_stdout(output), self.assertRaises(ValueError):
                            hosted.finish(root, directory, environment)
                        self.assertEqual(output.getvalue(), "")
                        self.assertFalse((directory / "execution.json").exists())
                    finally:
                        receipt_path.write_bytes(original_receipt)
                        compiler_path.write_bytes(original_compiler)
                        (directory / "execution.json").unlink(missing_ok=True)
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                hosted.finish(root, directory, environment)
            self.assertEqual(hosted.logged_execution(output.getvalue()), baseline)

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
