"""Independent Git and native-report fixtures for qualification comparisons."""

import base64
import contextlib
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
import xml.etree.ElementTree as ET
import zipfile

import ci_validation_qualify as qualify
import ci_validation_receipt as outcomes
import ci_validation_run as native


def repository_git_environment_names(root):
    return subprocess.check_output(
        ["git", "rev-parse", "--local-env-vars"], cwd=root, text=True
    ).splitlines()


class QualificationTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="keld-tia-qualification-")
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        # Git hooks can export repository-local variables. Keep every Git
        # subprocess in this fixture, including calls by the tested code,
        # independent of the caller's repository and restore on cleanup.
        self.enterContext(mock.patch.dict(os.environ))
        for name in repository_git_environment_names(self.root):
            os.environ.pop(name, None)
        os.environ.update({
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_NOSYSTEM": "1",
        })
        self.git("init", "-q", "--object-format=sha1")
        self.git("config", "maintenance.auto", "false")
        self.git("config", "user.name", "ordinary fixture")
        self.git("config", "user.email", "fixture@example.invalid")
        self.git("config", "commit.gpgsign", "false")
        self.identity = self.commit("initial")

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root, text=True).strip()

    def commit(self, content):
        (self.root / "README.md").write_text(content, encoding="utf-8")
        self.git("add", "README.md")
        self.git("commit", "-qm", content)
        return self.current_identity()

    def test_hosted_candidate_tracks_blob_mode_and_removal(self):
        direct = {"tracked_inputs": {"README.md": hashlib.sha256(b"initial").hexdigest()}}
        packages = {"pkg": {"build_inputs": {"suites": {"lib": {"direct_inputs": direct}}}}}

        def check(same, changed):
            report = qualify.compare_hosted_candidate(
                self.root, self.identity["committed_tree"], packages, self.git("rev-parse", "HEAD"))
            self.assertEqual(report["same_tree"], same)
            self.assertEqual(report["changed_tracked_inputs"], changed)
            self.assertEqual(report["decision"], "fresh-required")

        self.git("commit", "--allow-empty", "-qm", "same tree")
        check(True, [])
        (self.root / "other").write_bytes(b"new")
        self.git("add", "other")
        self.git("commit", "-qm", "unreported input")
        check(False, [])
        self.git("update-index", "--chmod=+x", "README.md")
        self.git("commit", "-qm", "mode")
        check(False, ["README.md"])
        self.commit("different")
        check(False, ["README.md"])
        self.git("rm", "-f", "README.md")
        self.git("commit", "-qm", "removed")
        check(False, ["README.md"])

    def current_identity(self):
        return {"commit": self.git("rev-parse", "HEAD"),
                "committed_tree": self.git("rev-parse", "HEAD^{tree}"), "dirty": False}

    def bundle(self, label, *, lib=False, case="alpha", identity=None, platform="linux",
               serial=False, specs=None, target_args=None, allow_empty=False, package="fixture"):
        directory = self.root / label
        directory.mkdir()
        if specs is None:
            specs = [("fixture", "fixture", "lib", case)]
            if not lib:
                specs.append(("fixture::extra", "extra", "test", "beta"))
        if target_args is None:
            target_args = ["--lib"] if lib else []
        inventory = {"rust-build-meta": {}, "test-count": len(specs), "rust-suites": {}}
        junit = ET.Element("testsuites", tests=str(len(specs)), errors="0", failures="0")
        for binary, name, kind, test in specs:
            inventory["rust-suites"][binary] = {
                "binary-id": binary, "binary-name": name, "package-name": package,
                "package-id": "fixture-id", "kind": kind, "build-platform": "target",
                "status": "listed", "testcases": {test: {
                    "kind": "test", "ignored": False, "filter-match": {"status": "matches"}}}}
            suite = ET.SubElement(junit, "testsuite", name=binary, tests="1", errors="0", failures="0")
            ET.SubElement(suite, "testcase", name=test, classname=binary)
        (directory / "inventory.json").write_text(json.dumps(inventory), encoding="utf-8")
        (directory / "junit.xml").write_bytes(ET.tostring(junit))
        (directory / "reporting.toml").write_text("fixture", encoding="utf-8")
        args = ["--profile", "ci", "--tool-config-file", "keld-ci:" + str(directory / "reporting.toml"),
                "--locked", "-p", package, *target_args]
        invocation = {
            "candidate": identity or self.identity, "platform": {"os": platform},
            "nextest": "fixture-version", "rustc": "fixture-version", "python": "fixture-version",
            "profile": "ci", "adapter_sha256": {}, "allow_empty": allow_empty,
            "list_command": ["cargo", "nextest", "list", *args, "--message-format", "json"],
            "run_command": ["cargo", "nextest", "run", *args,
                            *(["--test-threads", "1", "--retries", "0", "--status-level", "pass"]
                              if serial else []),
                            "--no-tests=pass" if allow_empty else "--no-tests=fail"],
        }
        receipt = {"schema": native.SCHEMA, "invocation": invocation, "native_exit_code": 0,
                   "outcomes": outcomes.reconcile(inventory, ET.tostring(junit), 0,
                                                  allow_empty=allow_empty),
                   "artifacts": {name: native.digest(directory / name)
                                 for name in ("inventory.json", "junit.xml", "reporting.toml")},
                   "seconds": {}, "reuse": {"admissible": False}}
        native.write_json(directory / "receipt.json", receipt)
        return directory

    def test_specific_target_observation_matches_native_suite(self):
        for label, arguments, suite in (
                ("library", ["--lib"], ("fixture", "renamed_lib", "lib", "alpha")),
                ("test", ["--test", "extra"], ("fixture::extra", "extra", "test", "beta"))):
            with self.subTest(label=label):
                directory = self.bundle(label, specs=[suite], target_args=arguments)
                observed = qualify.observation(self.root, directory)
                self.assertEqual(observed["inventory"]["suites"], {(suite[0], suite[2], suite[1])})

    def test_explicit_zero_suite_whole_package_is_advisory(self):
        directory = self.bundle("empty", specs=[], allow_empty=True)
        observed = qualify.observation(self.root, directory)
        self.assertEqual(observed["inventory"], {"suites": set(), "selected": set(), "ignored": set()})
        self.assertEqual(observed["receipt"]["outcomes"]["counts"]["passed"], 0)
        comparison = qualify.input_comparison(self.root, directory, directory)
        self.assertFalse(comparison["required_check_authority"])
        self.assertFalse(comparison["reuse"]["admissible"])

    def test_ordinary_observation_verifies_the_same_receipt_snapshot(self):
        directory = self.bundle("same-snapshot")
        receipt_path = directory / "receipt.json"
        expected_receipt = qualify.read_json(receipt_path)
        original = Path.read_bytes
        reads = []

        def counted(path):
            if path == receipt_path:
                reads.append(path)
            return original(path)

        with mock.patch.object(Path, "read_bytes", counted):
            result = qualify.observation(self.root, directory)
        self.assertEqual(reads, [receipt_path])
        self.assertEqual(result["receipt"], expected_receipt)

    def test_bound_stock_observations_use_verified_receipt_and_standalone_bytes(self):
        full, target = self.bundle("full-bound"), self.bundle("target-bound", lib=True)
        baseline = qualify.target_parity(self.root, full, target)
        evidence = {}
        for directory in (full, target):
            receipt = directory / "receipt.json"
            # A valid noncanonical receipt distinguishes exact bytes from re-serialization.
            receipt.write_bytes(receipt.read_bytes() + b" ")
            invocation = directory / "invocation.json"
            native.write_json(invocation, qualify.read_json(receipt)["invocation"])
            evidence[directory] = {"receipt": native.digest(receipt), "invocation": native.digest(invocation)}
        original = Path.read_bytes
        reads = []

        def counted(path):
            if path.name in ("receipt.json", "invocation.json"):
                reads.append(path)
            return original(path)

        with mock.patch.object(Path, "read_bytes", counted):
            full_observed, target_observed = (qualify.observation(self.root, d, bind_invocation=True)
                                               for d in (full, target))
            compared = qualify.target_parity_observations(full_observed, target_observed)
        self.assertEqual(reads, [directory / name for directory in (full, target)
                                 for name in ("receipt.json", "invocation.json")])
        self.assertEqual(full_observed["evidence_sha256"], evidence[full])
        self.assertEqual(target_observed["evidence_sha256"], evidence[target])
        self.assertEqual(compared, baseline)
        invocation = target / "invocation.json"
        invocation.write_bytes(invocation.read_bytes() + b" ")
        with self.assertRaisesRegex(ValueError, "standalone invocation differs"):
            qualify.observation(self.root, target, bind_invocation=True)
        invocation.unlink()
        with self.assertRaises(FileNotFoundError):
            qualify.observation(self.root, target, bind_invocation=True)

    @staticmethod
    def archive_fixture(directory, receipt):
        # Fixture bytes exercise the receipt contract, not native archive creation.
        invocation = receipt["invocation"]
        old_run = invocation["run_command"]
        reporting = old_run[3:7]
        args = old_run[7:-1]
        index = args.index("-E") if "-E" in args else len(args)
        destination = directory / "target-archive.tar.zst"
        destination.write_bytes(b"ordinary local archive contract fixture")
        archive = ["--archive-file", "/recorded/" + destination.name]
        digest = native.digest(destination)
        invocation["target_archive"] = {
            "path": destination.name, "selection": args, "sha256": digest,
            "command": ["cargo", "nextest", "archive", *reporting, *args[:index], *archive],
        }
        invocation["list_command"] = ["cargo", "nextest", "list", *reporting,
                                      *archive, *args[index:], "--message-format", "json"]
        invocation["run_command"] = ["cargo", "nextest", "run", *reporting,
                                     *archive, *args[index:], "--no-tests=fail"]
        receipt["artifacts"][destination.name] = digest

    def bundle_with_case_filter(self, label, *, identity=None, filtered=False, extra_active=False,
                                archived=True):
        directory = self.root / label
        directory.mkdir()
        specs = [("fixture", "fixture", "lib", "alpha", False),
                 ("fixture", "fixture", "lib", "beta", False),
                 ("fixture", "fixture", "lib", "gamma", True),
                 ("fixture::extra", "extra", "test", "delta", False)]
        if extra_active:
            specs.insert(2, ("fixture", "fixture", "lib", "late_new", False))
        suites = {}
        junit_tests = []
        for binary, name, kind, test, ignored in specs:
            if filtered and kind == "test":
                continue
            match = {"status": "matches"}
            if filtered and test in ("beta", "late_new"):
                match = {"status": "mismatch", "reason": "test filter"}
            if ignored:
                match = {"status": "mismatch", "reason": "ignored"}
            suites.setdefault(binary, {
                "binary-id": binary, "binary-name": name, "package-name": "fixture",
                "package-id": "fixture-id", "kind": kind, "build-platform": "target",
                "status": "listed", "testcases": {}})
            suites[binary]["testcases"][test] = {
                "kind": "test", "ignored": ignored, "filter-match": match}
            if not filtered or test not in ("beta", "late_new"):
                junit_tests.append((binary, test, ignored))
        inventory = {"rust-build-meta": {}, "test-count": sum(len(s["testcases"]) for s in suites.values()),
                     "rust-suites": suites}
        root = ET.Element("testsuites", tests=str(len(junit_tests)), errors="0", failures="0",
                          skipped=str(sum(ignored for _, _, ignored in junit_tests)))
        for binary, test, ignored in junit_tests:
            suite = next((node for node in root.findall("testsuite") if node.get("name") == binary), None)
            if suite is None:
                suite = ET.SubElement(root, "testsuite", name=binary, tests="0", skipped="0",
                                      errors="0", failures="0")
            suite.set("tests", str(int(suite.get("tests", "0")) + 1))
            if ignored:
                suite.set("skipped", str(int(suite.get("skipped", "0")) + 1))
            case = ET.SubElement(suite, "testcase", name=test, classname=binary)
            if ignored:
                ET.SubElement(case, "skipped")
        inventory_raw = json.dumps(inventory, sort_keys=True).encode()
        junit_raw = ET.tostring(root)
        reporting = b"fixture"
        for name, raw in (("inventory.json", inventory_raw), ("junit.xml", junit_raw),
                          ("reporting.toml", reporting)):
            (directory / name).write_bytes(raw)
        expression = "(test(=alpha) | test(=gamma))"
        args = ["--profile", "ci", "--tool-config-file",
                "keld-ci:" + str(directory / "reporting.toml"), "--locked", "-p", "fixture"]
        if filtered:
            args += ["--lib", "-E", expression]
        invocation = {
            "candidate": identity or self.identity, "platform": {"os": "linux"},
            "nextest": "fixture-version", "rustc": "fixture-version", "python": "fixture-version",
            "profile": "ci", "adapter_sha256": {}, "allow_empty": False,
            "list_command": ["cargo", "nextest", "list", *args, "--message-format", "json"],
            "run_command": ["cargo", "nextest", "run", *args, "--no-tests=fail"],
        }
        if filtered:
            baseline_suite = {
                "binary-id": "fixture", "binary-name": "fixture", "package-name": "fixture",
                "package-id": "fixture-id", "kind": "lib", "build-platform": "target",
                "status": "listed", "testcases": {
                    "alpha": {"kind": "test", "ignored": False,
                              "filter-match": {"status": "matches"}},
                    "beta": {"kind": "test", "ignored": False,
                             "filter-match": {"status": "matches"}},
                    "gamma": {"kind": "test", "ignored": True,
                              "filter-match": {"status": "mismatch", "reason": "ignored"}},
                }}
            baseline = outcomes.target_inventory(
                {"rust-build-meta": {}, "test-count": 3, "rust-suites": {"fixture": baseline_suite}},
                package="fixture", target={"kind": "lib", "name": "fixture"},
                platform="ubuntu-latest", nextest_version="0.9.149")
            invocation["reviewed_target_inventory"] = {
                "package": "fixture", "target": {"kind": "lib", "name": "fixture"},
                "platform": "ubuntu-latest", "baseline": baseline,
                "family_test_cases": ["alpha", "gamma"],
                "family_ignored_test_cases": ["gamma"],
                "target_ignored_test_cases": ["gamma"],
            }
        receipt = {"schema": native.SCHEMA, "invocation": invocation, "native_exit_code": 0,
                   "outcomes": outcomes.reconcile(inventory_raw, junit_raw, 0),
                   "artifacts": {name: native.digest(directory / name)
                                 for name in ("inventory.json", "junit.xml", "reporting.toml")},
                   "seconds": {}, "reuse": {"admissible": False}}
        if filtered and archived:
            self.archive_fixture(directory, receipt)
        native.write_json(directory / "receipt.json", receipt)
        return directory

    def test_exact_fresh_target_projection(self):
        full = self.bundle("full")
        target = self.bundle("target", lib=True)
        result = qualify.target_parity(self.root, full, target)
        self.assertEqual(result["counts"], {"full_passed": 2, "target_passed": 1,
                                            "outside_target": 1, "target_ignored": 0})
        self.assertFalse(result["required_check_authority"])
        self.assertFalse(result["reuse"]["admissible"])
        with self.assertRaisesRegex(ValueError, "case identity"):
            qualify.target_parity(self.root, full, self.bundle("different", lib=True, case="another"))

    def test_serial_fresh_target_projection_and_context(self):
        full = self.bundle("serial-full", serial=True)
        target = self.bundle("serial-target", lib=True, serial=True)
        result = qualify.target_parity(self.root, full, target)
        self.assertEqual(result["counts"], {"full_passed": 2, "target_passed": 1,
                                            "outside_target": 1, "target_ignored": 0})
        self.assertTrue(result["scope"]["serial"])
        self.assertFalse(result["required_check_authority"])
        self.assertFalse(result["reuse"]["admissible"])
        ordinary = self.bundle("ordinary-target", lib=True)
        with self.assertRaisesRegex(ValueError, "different candidate or native context"):
            qualify.target_parity(self.root, full, ordinary)
        observed = qualify.input_comparison(self.root, target, ordinary)
        self.assertIn("scope", observed["observed_differences"])
        self.assertFalse(observed["reuse"]["admissible"])

    def test_prepared_selection_rejects_serial_but_preserves_ordinary_modes(self):
        directory = self.bundle("ordinary-selection", lib=True)
        ordinary = qualify.read_json(directory / "receipt.json")["invocation"]
        serial_flags = ["--test-threads", "1", "--retries", "0", "--status-level", "pass"]
        expected = qualify.selection(ordinary)
        self.assertEqual(expected["package"], "fixture")
        self.assertEqual(expected["target"], {"kind": "lib", "name": "*"})
        self.assertFalse(expected["serial"])
        ordinary_serial = dict(ordinary, run_command=[
            *ordinary["run_command"][:-1], *serial_flags, "--no-tests=fail"])
        self.assertEqual(qualify.selection(ordinary_serial), dict(expected, serial=True))

        # Otherwise valid fresh-build-once command shape; only scheduling differs.
        reporting = ["--profile", "ci", "--tool-config-file",
                     "keld-ci:" + str(directory / "reporting.toml")]
        metadata = ["--cargo-metadata", str(directory / "cargo-metadata.json")]
        binaries = ["--binaries-metadata", str(directory / "binaries.json")]
        prepared = dict(ordinary, build_input_observation=True, preparation={
            "mode": "fresh-build-once",
            "selection": ["--locked", "-p", "fixture", "--lib"],
            "metadata_command": ["cargo", "metadata", "--locked", "--all-features", "--format-version", "1"],
            "build_command": ["cargo", "nextest", "list", *reporting,
                              "--locked", "-p", "fixture", "--lib", *metadata,
                              "--list-type", "binaries-only", "--message-format", "json"],
        }, list_command=["cargo", "nextest", "list", *reporting, *metadata, *binaries,
                         "--message-format", "json"],
            run_command=["cargo", "nextest", "run", *reporting, *metadata, *binaries, "--no-tests=fail"])
        self.assertEqual(qualify.selection(prepared), expected)
        prepared["run_command"][-1:-1] = serial_flags
        with self.assertRaisesRegex(ValueError, "unsupported fresh preparation selection"):
            qualify.selection(prepared)

    def test_serial_archive_command_shape(self):
        # Command-shape fixture only: no claim of a completed native archive.
        directory = self.bundle("archive-shape", lib=True)
        invocation = qualify.read_json(directory / "receipt.json")["invocation"]
        reporting = invocation["run_command"][3:7]
        selection = ["--locked", "-p", "fixture", "--lib"]
        archive = "/recorded/target-archive.tar.zst"
        invocation["target_archive"] = {
            "path": "target-archive.tar.zst", "selection": selection,
            "command": ["cargo", "nextest", "archive", *reporting,
                        *selection, "--archive-file", archive],
            "sha256": "0" * 64,
        }
        invocation["list_command"] = ["cargo", "nextest", "list", *reporting,
                                      "--archive-file", archive, "--message-format", "json"]
        invocation["run_command"] = ["cargo", "nextest", "run", *reporting,
                                     "--archive-file", archive, "--test-threads", "1",
                                     "--retries", "0", "--status-level", "pass", "--no-tests=fail"]
        result = qualify.selection(invocation)
        self.assertTrue(result["serial"])
        self.assertEqual(result["package"], "fixture")
        self.assertEqual(result["target"], {"kind": "lib", "name": "*"})

    def test_archive_comparison_uses_recorded_windows_paths(self):
        directory = self.bundle("windows-archive", lib=True, platform="win32")
        receipt = qualify.read_json(directory / "receipt.json")
        self.archive_fixture(directory, receipt)
        invocation = receipt["invocation"]
        archive = r"C:\prior-run\target-archive.tar.zst"
        for command in (invocation["target_archive"]["command"], invocation["list_command"],
                        invocation["run_command"]):
            command[command.index("--archive-file") + 1] = archive
        invocation["list_command"][-2:-2] = ["--extract-to", r"C:\prior-run\archive-discovery"]
        invocation["archive_discovery_extraction"] = "archive-discovery"
        invocation["build_input_observation"] = True
        self.assertEqual(qualify.selection(invocation)["package"], "fixture")
        invocation["platform"]["os"] = "linux"
        with self.assertRaisesRegex(ValueError, "archive path is not canonical"):
            qualify.selection(invocation)

    def test_whole_owned_target_requires_exact_native_case_identity(self):
        full = self.bundle("full")
        target = self.bundle("target", lib=True)
        path = target / "receipt.json"
        receipt = qualify.read_json(path)
        inventory = qualify.read_json(target / "inventory.json")
        baseline = outcomes.target_inventory(
            inventory, package="fixture", target={"kind": "lib", "name": "fixture"},
            platform="ubuntu-latest", nextest_version=native.NEXTEST_VERSION)
        contract = {"package": "fixture", "target": {"kind": "lib", "name": "fixture"},
                    "platform": "ubuntu-latest", "baseline": baseline,
                    "family_test_cases": ["alpha"], "family_ignored_test_cases": [],
                    "target_ignored_test_cases": []}
        receipt["invocation"]["reviewed_target_inventory"] = contract
        self.archive_fixture(target, receipt)
        path.write_text(json.dumps(receipt), encoding="utf-8")
        self.assertEqual(qualify.target_parity(self.root, full, target)["counts"]["target_passed"], 1)
        contract["family_test_cases"] = ["other"]
        path.write_text(json.dumps(receipt), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "case disposition"):
            qualify.target_parity(self.root, full, target)

    def test_reviewed_target_and_required_reader_selection_require_archive(self):
        reviewed = self.bundle_with_case_filter("nonarchive-filter", filtered=True, archived=False)
        invocation = qualify.read_json(reviewed / "receipt.json")["invocation"]
        with self.assertRaisesRegex(ValueError, "requires a fresh target archive"):
            qualify.selection(invocation)

        ordinary = self.bundle("nonarchive-ordinary", lib=True)
        invocation = qualify.read_json(ordinary / "receipt.json")["invocation"]
        self.assertEqual(qualify.selection(invocation)["required_test_cases"], [])
        invocation["required_test_cases"] = ["alpha"]
        with self.assertRaisesRegex(ValueError, "requires a fresh target archive"):
            qualify.selection(invocation)

    def test_exact_fresh_test_case_projection(self):
        full = self.bundle_with_case_filter("full")
        target = self.bundle_with_case_filter("target", filtered=True)
        result = qualify.target_parity(self.root, full, target)
        self.assertEqual(result["scope"]["test_cases"], ["alpha", "gamma"])
        self.assertEqual(result["counts"], {"full_passed": 3, "target_passed": 1,
                                            "outside_target": 2, "target_ignored": 1})
        self.assertFalse(result["reuse"]["admissible"])

    def test_target_parity_rejects_new_filtered_active_case(self):
        full = self.bundle_with_case_filter("full-with-new-case", extra_active=True)
        target = self.bundle_with_case_filter("target-with-new-filtered-case", filtered=True,
                                              extra_active=True)
        with self.assertRaisesRegex(ValueError, "complete target inventory differs from reviewed baseline"):
            qualify.target_parity(self.root, full, target)

    def test_target_parity_rejects_new_active_case_only_in_full_receipt(self):
        full = self.bundle_with_case_filter("full-with-new-case", extra_active=True)
        target = self.bundle_with_case_filter("target-unchanged", filtered=True)
        observed = qualify.observation(self.root, target)
        self.assertEqual(observed["inventory"]["selected"], {("fixture", "alpha")})
        self.assertEqual(observed["inventory"]["ignored"], {("fixture", "gamma")})
        with self.assertRaisesRegex(ValueError, "complete target inventory differs between full and narrowed receipts"):
            qualify.target_parity(self.root, full, target)

    def test_native_context_or_candidate_mismatch(self):
        full = self.bundle("full")
        with self.assertRaisesRegex(ValueError, "different candidate or native context"):
            qualify.target_parity(self.root, full, self.bundle("os", lib=True, platform="win32"))
        identity = self.commit("changed")
        with self.assertRaisesRegex(ValueError, "different candidate or native context"):
            qualify.target_parity(self.root, full, self.bundle("candidate", lib=True, identity=identity))
        invalid = dict(identity, committed_tree="0" * 40)
        with self.assertRaisesRegex(ValueError, "tree disagrees"):
            qualify.observation(self.root, self.bundle("wrong-tree", identity=invalid))

    def test_non_object_preparation_is_refused_without_traceback(self):
        full = self.bundle("full")
        target = self.bundle("target", lib=True)
        path = target / "receipt.json"
        receipt = qualify.read_json(path)
        for preparation in ([], "fresh-build-once", 1, True, None):
            with self.subTest(preparation=preparation):
                receipt["invocation"]["preparation"] = preparation
                path.write_text(json.dumps(receipt), encoding="utf-8")
                result = subprocess.run(
                    [sys.executable, "-B", str(Path(qualify.__file__).resolve()),
                     "target", str(full), str(target)], cwd=self.root,
                    capture_output=True, text=True, timeout=30)
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertEqual(result.stdout, "")
                self.assertIn("no qualification report", result.stderr)
                self.assertNotIn("Traceback", result.stderr)

    def test_non_object_direct_inputs_is_refused_without_traceback(self):
        full = self.bundle("full-direct", lib=True)
        target = self.bundle("target-direct", lib=True)
        for directory in (full, target):
            receipt_path = directory / "receipt.json"
            receipt = qualify.read_json(receipt_path)
            raw = qualify.read_json(directory / "inventory.json")
            compiler = {"schema": qualify.build_inputs.SCHEMA, "reuse": {"admissible": False},
                        "suites": {key: {"package": suite["package-name"], "kind": suite["kind"],
                                         "binary_name": suite["binary-name"], "status": "unavailable",
                                         "direct_inputs": {"status": "unavailable", "tracked_inputs": {}}}
                                   for key, suite in raw["rust-suites"].items()}}
            native.write_json(directory / "build-inputs.json", compiler)
            receipt["invocation"]["build_input_observation"] = True
            receipt["artifacts"]["build-inputs.json"] = native.digest(directory / "build-inputs.json")
            receipt_path.write_text(json.dumps(receipt), encoding="utf-8")
        path = target / "build-inputs.json"
        original = qualify.read_json(path)
        receipt_path = target / "receipt.json"
        receipt = qualify.read_json(receipt_path)
        for malformed in (None, [], True, "not-an-object", original["suites"]["fixture"]["direct_inputs"]):
            with self.subTest(direct_inputs=malformed):
                original["suites"]["fixture"]["direct_inputs"] = malformed
                path.write_text(json.dumps(original), encoding="utf-8")
                receipt["artifacts"]["build-inputs.json"] = native.digest(path)
                receipt_path.write_text(json.dumps(receipt), encoding="utf-8")
                result = subprocess.run(
                    [sys.executable, "-B", str(Path(qualify.__file__).resolve()),
                     "inputs", str(full), str(target)], cwd=self.root,
                    capture_output=True, text=True, timeout=30)
                if isinstance(malformed, dict):
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertFalse(json.loads(result.stdout)["reuse"]["admissible"])
                else:
                    self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                    self.assertEqual(result.stdout, "")
                    self.assertIn("invalid compiler direct_inputs record", result.stderr)
                    self.assertNotIn("Traceback", result.stderr)

    def test_actual_report_bytes_and_commands_are_reconciled(self):
        full = self.bundle("full")
        target = self.bundle("target", lib=True)
        (target / "junit.xml").write_text("changed", encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "report changed"):
            qualify.target_parity(self.root, full, target)
        target = self.bundle("wrong-command", lib=True)
        path = target / "receipt.json"
        value = qualify.read_json(path)
        value["invocation"]["list_command"].remove("--lib")
        path.write_text(json.dumps(value), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "discovery and execution"):
            qualify.target_parity(self.root, full, target)

    def test_input_observations_never_admit_reuse_even_when_equal(self):
        first = self.bundle("first", lib=True)
        same = self.bundle("same", lib=True)
        equal = qualify.input_comparison(self.root, first, same)
        self.assertEqual(equal["observed_differences"], [])
        self.assertEqual(equal["changed_tracked_paths"], [])
        self.assertFalse(equal["reuse"]["admissible"])
        changed = self.bundle("changed", lib=True, identity=self.commit("changed"))
        result = qualify.input_comparison(self.root, first, changed)
        self.assertEqual(result["changed_tracked_paths"], ["README.md"])
        self.assertIn("candidate", result["observed_differences"])
        self.assertEqual(result["reuse"]["decision"], "fresh-required")

    def test_distinct_commit_with_identical_tree_remains_advisory(self):
        earlier = self.bundle("earlier-identical", lib=True)
        self.git("commit", "--allow-empty", "-qm", "review metadata only")
        identity = self.current_identity()
        self.assertNotEqual(identity["commit"], self.identity["commit"])
        self.assertEqual(identity["committed_tree"], self.identity["committed_tree"])
        later = self.bundle("later-identical", lib=True, identity=identity)
        comparison = qualify.input_comparison(self.root, earlier, later)
        self.assertEqual(comparison["changed_tracked_paths"], [])
        self.assertEqual(comparison["observed_differences"], ["candidate"])
        self.assertEqual(comparison["reuse"]["decision"], "fresh-required")
        self.assertFalse(comparison["required_check_authority"])

    def test_consecutive_review_fixes_compare_actual_pair_of_trees(self):
        first = self.bundle("before-review", lib=True)
        second = self.bundle("first-fix", lib=True, identity=self.commit("review fix"))
        (self.root / "notes.txt").write_text("second review fix", encoding="utf-8")
        self.git("add", "notes.txt")
        self.git("commit", "-qm", "second review fix")
        third_identity = self.current_identity()
        third = self.bundle("second-fix", lib=True, identity=third_identity)
        for earlier, later, expected in ((first, second, ["README.md"]),
                (second, third, ["notes.txt"]), (first, third, ["README.md", "notes.txt"])):
            with self.subTest(expected=expected):
                result = qualify.input_comparison(self.root, earlier, later)
                self.assertEqual(result["changed_tracked_paths"], expected)
                self.assertEqual(result["reuse"]["decision"], "fresh-required")
                self.assertFalse(result["required_check_authority"])

    def test_input_sequence_observes_each_supplied_revision_once(self):
        first = self.bundle("sequence-first", lib=True)
        second = self.bundle("sequence-second", lib=True, identity=self.commit("ordinary fix"))
        self.git("commit", "--allow-empty", "-qm", "metadata refresh")
        third = self.bundle("sequence-third", lib=True, identity=self.current_identity())
        directories = [first, second, third]
        expected = [qualify.input_comparison(self.root, a, b)
                    for a, b in zip(directories, directories[1:])]
        with mock.patch.object(qualify, "observation", wraps=qualify.observation) as observe:
            result = qualify.input_sequence(self.root, directories)
        self.assertEqual(result["role"], "fresh-input-sequence")
        self.assertEqual(result["observation_count"], 3)
        self.assertEqual(result["comparisons"], expected)
        self.assertEqual(observe.call_args_list,
                         [mock.call(self.root, directory.resolve()) for directory in directories])
        self.assertEqual(result["reuse"], {"admissible": False, "decision": "fresh-required"})
        self.assertFalse(result["required_check_authority"])

    def test_input_sequence_cli_rejects_incomplete_last_observation(self):
        first = self.bundle("sequence-cli-first", lib=True)
        second = self.bundle("sequence-cli-second", lib=True, identity=self.commit("ordinary fix"))
        third = self.bundle("sequence-cli-third", lib=True)
        cli = [sys.executable, "-B", str(Path(qualify.__file__).resolve()), "inputs"]
        args = [str(first), str(second), str(third)]
        result = subprocess.run([*cli, *args], cwd=self.root, capture_output=True,
                                text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(json.loads(result.stdout),
                         qualify.input_sequence(self.root, [first, second, third]))
        (third / "receipt.json").unlink()  # only the isolated fixture receipt
        result = subprocess.run([*cli, *args], cwd=self.root, capture_output=True,
                                text=True, timeout=30)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertEqual(result.stdout, "")
        self.assertIn("no qualification report", result.stderr)
        self.assertNotIn("Traceback", result.stderr)

    def test_input_sequence_refuses_failed_middle_observation_before_comparison(self):
        first = self.bundle("sequence-pass-first", lib=True)
        middle = self.bundle("sequence-failed-middle", lib=True, identity=self.commit("ordinary fix"))
        last = self.bundle("sequence-pass-last", lib=True, identity=self.commit("follow-up fix"))
        path = middle / "receipt.json"
        receipt = qualify.read_json(path)
        receipt["native_exit_code"] = 100
        path.write_text(json.dumps(receipt), encoding="utf-8")
        with mock.patch.object(qualify, "_compare_observations",
                               wraps=qualify._compare_observations) as compare:
            with self.assertRaisesRegex(ValueError, "incomplete fresh invocation"):
                qualify.input_sequence(self.root, [first, middle, last])
        compare.assert_not_called()

    def test_input_sequence_requires_distinct_directories_and_three_observations(self):
        first = self.bundle("sequence-unique-first", lib=True)
        second = self.bundle("sequence-unique-second", lib=True)
        with self.assertRaisesRegex(ValueError, "at least three"):
            qualify.input_sequence(self.root, [first, second])
        with self.assertRaisesRegex(ValueError, "distinct observation directories"):
            qualify.input_sequence(self.root, [first, second, first / "."])
        cli = [sys.executable, "-B", str(Path(qualify.__file__).resolve()), "target",
               str(first), str(second), str(first)]
        result = subprocess.run(cli, cwd=self.root, capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertEqual(result.stdout, "")
        self.assertIn("exactly two observations", result.stderr)

    def test_fresh_product_pair_runs_full_then_target_and_writes_comparison(self):
        with tempfile.TemporaryDirectory(prefix="keld-fresh-pair-") as temporary:
            output = Path(temporary) / "comparison"
            identity = native.candidate(self.root)
            def run_fixture(root, selection, **kwargs):
                self.assertEqual(root, self.root.resolve())
                self.assertTrue(kwargs["serial"])
                self.assertFalse(kwargs["xvfb"])
                self.assertTrue(kwargs["record_build_inputs"])
                self.assertEqual(kwargs["expected_identity"], identity)
                self.bundle(kwargs["output"], lib=(selection[-1] == "--lib"),
                            serial=True, identity=identity)
                return 0
            with mock.patch.object(native, "run", side_effect=run_fixture) as run:
                self.assertEqual(qualify.run_fresh_target(self.root, "fixture", None, output), 0)
            self.assertEqual([call.args[1] for call in run.call_args_list],
                             [["--locked", "-p", "fixture"],
                              ["--locked", "-p", "fixture", "--lib"]])
            report = qualify.read_json(output / "qualification.json")
            self.assertEqual(report["counts"], {"full_passed": 2, "target_passed": 1,
                                                "outside_target": 1, "target_ignored": 0})
            self.assertFalse(report["required_check_authority"])
            self.assertFalse(report["reuse"]["admissible"])

    def write_cli_reader_fixture(self, output, selection):
        specs = [("keld-cli::" + name, name, "test", name + "_case")
                 for name in ("error_registry", "channel_table_scan")]
        args = selection[3:]
        if args:
            specs = [row for row in specs if row[1] == args[-1]]
        directory = self.bundle(output, specs=specs, target_args=args, serial=True,
                                identity=native.candidate(self.root), package="keld-cli")
        receipt = qualify.read_json(directory / "receipt.json")
        native.write_json(directory / "invocation.json", receipt["invocation"])

    def test_fresh_cli_readers_share_one_baseline_but_never_authorize_reuse(self):
        scratch = tempfile.TemporaryDirectory(prefix="keld-fresh-readers-test-")
        self.addCleanup(scratch.cleanup)
        output = Path(scratch.name) / "comparison"

        def run_fixture(root, selection, **kwargs):
            self.assertEqual(root, self.root.resolve())
            self.assertIs(kwargs["serial"], True)
            self.assertIs(kwargs["xvfb"], False)
            self.assertIs(kwargs["record_build_inputs"], True)
            self.assertEqual(kwargs["expected_identity"], native.candidate(self.root))
            self.write_cli_reader_fixture(kwargs["output"], selection)
            return 0

        with (mock.patch.object(qualify.sys, "platform", "linux"),
              mock.patch.object(native, "run", side_effect=run_fixture) as execution):
            self.assertEqual(qualify.run_fresh_cli_readers(self.root, output), 0)
        self.assertEqual([call.args[1] for call in execution.call_args_list], [
            ["--locked", "-p", "keld-cli"],
            ["--locked", "-p", "keld-cli", "--test", "error_registry"],
            ["--locked", "-p", "keld-cli", "--test", "channel_table_scan"],
        ])
        report = qualify.read_json(output / "qualification.json")
        if os.name != "nt":
            self.assertEqual(output.stat().st_mode & 0o777, 0o700)
        self.assertEqual(set(report["comparisons"]), {"error_registry", "channel_table_scan"})
        self.assertEqual(report["evidence"]["full"]["receipt"], native.digest(output / "full" / "receipt.json"))
        self.assertFalse(report["required_check_authority"])
        self.assertFalse(report["reuse"]["admissible"])
        for name, row in report["comparisons"].items():
            self.assertEqual(row["counts"]["full_passed"], 2)
            self.assertEqual(row["counts"]["target_passed"], 1)
            self.assertEqual(row["scope"]["target"], {"kind": "test", "name": name})
            self.assertFalse(row["reuse"]["admissible"])

    def test_fresh_cli_readers_refuse_native_failure_and_changed_baseline(self):
        for mode in ("failed-target", "changed-baseline"):
            with self.subTest(mode=mode), tempfile.TemporaryDirectory() as scratch:
                output = Path(scratch) / "comparison"

                def run_fixture(root, selection, **kwargs):
                    if mode == "failed-target" and selection[-1] == "error_registry":
                        return 100
                    self.write_cli_reader_fixture(kwargs["output"], selection)
                    if mode == "changed-baseline" and selection[-1] == "channel_table_scan":
                        receipt = output / "full" / "receipt.json"
                        receipt.write_bytes(receipt.read_bytes() + b" ")
                    return 0

                with (mock.patch.object(qualify.sys, "platform", "linux"),
                      mock.patch.object(native, "run", side_effect=run_fixture) as execution):
                    if mode == "failed-target":
                        self.assertEqual(qualify.run_fresh_cli_readers(self.root, output), 100)
                        self.assertEqual(execution.call_count, 2)
                    else:
                        with self.assertRaisesRegex(ValueError, "evidence changed"):
                            qualify.run_fresh_cli_readers(self.root, output)
                self.assertFalse((output / "qualification.json").exists())

    def test_hosted_fresh_pair_log_roundtrip_preserves_files_and_reproduces_parity(self):
        with tempfile.TemporaryDirectory(prefix="keld-fresh-retention-") as temporary:
            scratch = Path(temporary)
            output = scratch / "comparison"
            identity = native.candidate(self.root)

            def run_fixture(root, selection, **kwargs):
                directory = self.bundle(kwargs["output"], lib=(selection[-1] == "--lib"),
                                        serial=True, identity=identity)
                receipt_path = directory / "receipt.json"
                receipt = qualify.read_json(receipt_path)
                inventory = qualify.read_json(directory / "inventory.json")
                compiler = {"schema": qualify.build_inputs.SCHEMA,
                            "reuse": {"admissible": False},
                            "suites": {key: {
                                "package": suite["package-name"], "kind": suite["kind"],
                                "binary_name": suite["binary-name"], "status": "unavailable",
                                "direct_inputs": {"status": "unavailable", "tracked_inputs": {}}}
                                for key, suite in inventory["rust-suites"].items()}}
                native.write_json(directory / "build-inputs.json", compiler)
                receipt["invocation"]["build_input_observation"] = True
                receipt["artifacts"]["build-inputs.json"] = native.digest(directory / "build-inputs.json")
                receipt_path.write_text(json.dumps(receipt), encoding="utf-8")
                native.write_json(directory / "invocation.json", receipt["invocation"])
                (directory / "not-evidence.txt").write_text("must not be retained", encoding="utf-8")
                return 0

            stdout = io.StringIO()
            with (mock.patch.object(native, "run", side_effect=run_fixture),
                  mock.patch.object(qualify, "FRESH_LOG_CHUNK", 64),
                  contextlib.redirect_stdout(stdout)):
                self.assertEqual(qualify.run_fresh_target(
                    self.root, "fixture", None, output, retain_log_evidence=True), 0)
                records = [line for line in stdout.getvalue().splitlines()
                           if line.startswith(qualify.FRESH_LOG_PREFIX + " ")]
                self.assertGreater(len(records), 1)
                log = scratch / "job.log"
                log.write_text("x" * 50000 + "\n" + "\n".join("2026-12-15T08:00:00Z " + line
                                         for line in stdout.getvalue().splitlines()) + "\n",
                               encoding="utf-8")
                recovered = qualify.recover_fresh_evidence(
                    self.root, log, "fixture", None, scratch / "recovered")
                self.assertEqual(
                    {path.relative_to(recovered).as_posix() for path in recovered.rglob("*")
                     if path.is_file()}, set(qualify.FRESH_FILES))
                for name in qualify.FRESH_FILES:
                    self.assertEqual((recovered / name).read_bytes(), (output / name).read_bytes(), name)
                self.assertEqual(qualify.target_parity(self.root, recovered / "full", recovered / "target"),
                                 qualify.read_json(output / "qualification.json"))
                verified = qualify.verify_retained_fresh(self.root, recovered, identity["commit"])
                self.assertTrue(verified["comparison_reproduced"])
                self.assertEqual(verified["candidate"], identity)
                self.assertEqual(set(verified["files"]), set(qualify.FRESH_FILES))
                self.assertFalse(verified["required_check_authority"])
                self.assertFalse(verified["reuse"]["admissible"])
                for name in qualify.FRESH_FILES:
                    self.assertEqual(verified["files"][name]["sha256"], native.digest(output / name))
                with self.assertRaisesRegex(ValueError, "expected tested commit"):
                    qualify.verify_retained_fresh(self.root, recovered, "0" * 40)
                with self.assertRaisesRegex(ValueError, "full Git object ID"):
                    qualify.verify_retained_fresh(self.root, recovered, identity["commit"][:12])

                for side in ("full", "target"):
                    receipt_path = recovered / side / "receipt.json"
                    copy_path = recovered / side / "invocation.json"
                    with self.subTest(side=side, field="allow_empty"):
                        invocation = qualify.read_json(copy_path)
                        self.assertIs(invocation["allow_empty"], False)
                        invocation["allow_empty"] = 0
                        try:
                            copy_path.unlink()
                            native.write_json(copy_path, invocation)
                            with self.assertRaisesRegex(ValueError, "invocation copy"):
                                qualify.verify_retained_fresh(self.root, recovered, identity["commit"])
                        finally:
                            copy_path.write_bytes((output / side / "invocation.json").read_bytes())
                    with self.subTest(side=side, field="build_input_observation"):
                        receipt = qualify.read_json(receipt_path)
                        del receipt["invocation"]["build_input_observation"]
                        report_path = recovered / "qualification.json"
                        try:
                            receipt_path.write_text(json.dumps(receipt), encoding="utf-8")
                            copy_path.unlink()
                            native.write_json(copy_path, receipt["invocation"])
                            # Keep parity consistent so only the fresh producer contract distinguishes this pair.
                            report = qualify.target_parity(self.root, recovered / "full", recovered / "target")
                            report_path.unlink()
                            native.write_json(report_path, report)
                            with self.assertRaisesRegex(ValueError, "build-input observation"):
                                qualify.verify_retained_fresh(self.root, recovered, identity["commit"])
                        finally:
                            report_path.write_bytes((output / report_path.name).read_bytes())
                            for path in (receipt_path, copy_path):
                                path.write_bytes((output / side / path.name).read_bytes())

                # Verification must compare both invocation copies and the
                # stored report, rather than merely recover the archive.
                for name, replacement, error in (
                    ("target/invocation.json", b"{}", "invocation copy"),
                    ("qualification.json", b"{}", "comparison report"),
                ):
                    with self.subTest(verification_file=name):
                        path = recovered / name
                        original = path.read_bytes()
                        try:
                            path.write_bytes(replacement)
                            with self.assertRaisesRegex(ValueError, error):
                                qualify.verify_retained_fresh(
                                    self.root, recovered, identity["commit"])
                        finally:
                            path.write_bytes(original)
                extra = recovered / "unexpected.txt"
                extra.write_bytes(b"fixture")
                try:
                    with self.assertRaisesRegex(ValueError, "unexpected retained comparison files"):
                        qualify.verify_retained_fresh(self.root, recovered, identity["commit"])
                finally:
                    extra.unlink()
                path = recovered / "target/inventory.json"
                original = path.read_bytes()
                try:
                    path.unlink()
                    with self.assertRaisesRegex(ValueError, "unexpected retained comparison files"):
                        qualify.verify_retained_fresh(self.root, recovered, identity["commit"])
                finally:
                    path.write_bytes(original)
                self.assertEqual(qualify.verify_retained_fresh(self.root, recovered, identity["commit"]),
                                 verified)
                with self.assertRaises(FileExistsError):
                    qualify.recover_fresh_evidence(self.root, log, "fixture", None, recovered)

                # Retention failure is separate from the successful native
                # comparison; keep its report and propagate the retention error.
                stderr = io.StringIO()
                failed_output = scratch / "retention-failure"
                with (mock.patch.object(qualify, "emit_fresh_evidence",
                                        side_effect=ValueError("fixture retention error")),
                      contextlib.redirect_stderr(stderr)):
                    self.assertEqual(qualify.run_fresh_target(
                        self.root, "fixture", None, failed_output,
                        retain_log_evidence=True), 1)
                self.assertTrue(qualify.read_json(failed_output / "qualification.json")["matched"])
                self.assertIn("comparison passed but log retention failed", stderr.getvalue())
                self.assertNotIn("no qualification report", stderr.getvalue())

                corrupt = records[0].split()
                corrupt[-1] = ("A" if corrupt[-1][0] != "A" else "B") + corrupt[-1][1:]
                for label, lines, error in (
                    ("missing", records[1:], "incomplete"),
                    ("duplicate", [*records, records[0]], "inconsistent"),
                    ("corrupt", [" ".join(corrupt), *records[1:]], "digest mismatch"),
                ):
                    with self.subTest(label=label):
                        damaged = scratch / (label + ".log")
                        damaged.write_text("\n".join(lines) + "\n", encoding="utf-8")
                        destination = scratch / label
                        with self.assertRaisesRegex(ValueError, error):
                            qualify.recover_fresh_evidence(self.root, damaged, "fixture", None, destination)
                        self.assertFalse(destination.exists())
                # A valid transport digest does not establish the claimed file
                # membership or association with this comparison.
                for label, changes, error in (
                    ("unexpected-member", {"extra.txt": b"unexpected"}, "archive contents"),
                    ("wrong-scope", {"qualification.json": json.dumps({
                        **qualify.read_json(output / "qualification.json"),
                        "scope": {**qualify.read_json(output / "qualification.json")["scope"],
                                  "package": "other"}}).encode()}, "archive scope"),
                ):
                    with self.subTest(label=label):
                        archive = io.BytesIO()
                        with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as bundle:
                            files = {name: (output / name).read_bytes() for name in qualify.FRESH_FILES}
                            for name, raw in {**files, **changes}.items():
                                bundle.writestr(name, raw)
                        raw = archive.getvalue()
                        encoded = base64.b64encode(raw).decode("ascii")
                        pieces = [encoded[i:i + 64] for i in range(0, len(encoded), 64)]
                        log = scratch / (label + ".log")
                        log.write_text("\n".join(
                            f"{qualify.FRESH_LOG_PREFIX} fixture lib {i}/{len(pieces)} "
                            f"{hashlib.sha256(raw).hexdigest()} {piece}"
                            for i, piece in enumerate(pieces, 1)) + "\n", encoding="utf-8")
                        destination = scratch / label
                        with self.assertRaisesRegex(ValueError, error):
                            qualify.recover_fresh_evidence(self.root, log, "fixture", None, destination)
                        self.assertFalse(destination.exists())

    def test_fresh_log_retention_accepts_only_junit_metadata(self):
        sample = (b'<?xml version="1.0" encoding="UTF-8"?>\n'
                  b'<testsuites name="nextest" tests="1" errors="0" failures="0" skipped="0" '
                  b'uuid="e4106abf-5674-412b-97da-1bac570530c7" time="0.2" timestamp="2026-12-15T08:00:00Z">'
                  b'<testsuite name="fixture" tests="1" errors="0" failures="0" skipped="0">'
                  b'<testcase name="example" classname="fixture" time="0.1" timestamp="2026-12-15T08:00:00Z"/>'
                  b'</testsuite></testsuites>')
        with tempfile.TemporaryDirectory(prefix="keld-fresh-junit-") as temporary:
            root = Path(temporary)
            for name in qualify.FRESH_FILES:
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(sample if name.endswith("/junit.xml") else b"{}")
            stdout = io.StringIO()
            with contextlib.redirect_stdout(stdout):
                qualify.emit_fresh_evidence(root, "fixture", None)
            self.assertIn(qualify.FRESH_LOG_PREFIX, stdout.getvalue())
            for xml in (b"<!-- note --><testsuites/>", b"<?note value?><testsuites/>",
                        b"<!DOCTYPE testsuites><testsuites/>", b'<testsuites extra="note"/>',
                        b'<testsuites xmlns:extra="urn:fixture"/>', b'<testsuites>note</testsuites>'):
                with self.subTest(xml=xml), contextlib.redirect_stdout(io.StringIO()) as captured:
                    (root / "target/junit.xml").write_bytes(xml)
                    with self.assertRaisesRegex(ValueError, "non-metadata content"):
                        qualify.emit_fresh_evidence(root, "fixture", None)
                    self.assertEqual(captured.getvalue(), "")

    def test_fresh_log_retention_refuses_unexpected_output_or_missing_bytes(self):
        with tempfile.TemporaryDirectory(prefix="keld-fresh-retention-") as temporary:
            root = Path(temporary)
            for name in qualify.FRESH_FILES:
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"<testsuites/>" if name.endswith("/junit.xml") else b"{}")
            stdout = io.StringIO()
            with contextlib.redirect_stdout(stdout):
                with mock.patch.object(qualify, "FRESH_LOG_LIMIT", 8):
                    with self.assertRaisesRegex(ValueError, "retention bound"):
                        qualify.emit_fresh_evidence(root, "fixture", None)
                (root / "target/junit.xml").write_bytes(
                    b"<testsuites><testsuite><system-out>synthetic output</system-out>"
                    b"</testsuite></testsuites>")
                with self.assertRaisesRegex(ValueError, "non-metadata content"):
                    qualify.emit_fresh_evidence(root, "fixture", None)
                (root / "target/junit.xml").unlink()
                with self.assertRaisesRegex(ValueError, "file missing"):
                    qualify.emit_fresh_evidence(root, "fixture", None)
            self.assertEqual(stdout.getvalue(), "")

    def test_fresh_product_cli_uses_xvfb_for_both_scopes(self):
        for platform, package, xvfb in (
            ("linux", "keld-host", True), ("linux", "fixture", False),
            ("darwin", "keld-host", False), ("win32", "keld-host", False),
        ):
            with self.subTest(platform=platform, package=package), tempfile.TemporaryDirectory() as temporary:
                output = Path(temporary) / "comparison"
                argv = ["ci-validation-qualify", "fresh-target", "--package", package,
                        "--lib", "--output", str(output)]
                report = {"candidate": native.candidate(self.root), "role": "fresh-target-parity",
                          "counts": {}, "seconds": {}}
                with (mock.patch.object(sys, "argv", argv),
                      mock.patch.object(sys, "platform", platform),
                      mock.patch.object(Path, "cwd", return_value=self.root),
                      mock.patch.object(native, "run", return_value=0) as run,
                      mock.patch.object(qualify, "target_parity", return_value=report)):
                    self.assertEqual(qualify.main(), 0)
                self.assertEqual([call.args[1] for call in run.call_args_list],
                                 [["--locked", "-p", package],
                                  ["--locked", "-p", package, "--lib"]])
                self.assertEqual([call.kwargs.get("xvfb", False) for call in run.call_args_list],
                                 [xvfb, xvfb], "both legs must use the ordinary display policy")

    def test_fresh_product_pair_preserves_native_failure_without_report(self):
        with tempfile.TemporaryDirectory(prefix="keld-fresh-failure-") as temporary:
            for label, statuses in (("full-failure", [17]), ("target-failure", [0, 23])):
                output = Path(temporary) / label
                with (self.subTest(label=label),
                      mock.patch.object(native, "run", side_effect=statuses) as run,
                      mock.patch.object(qualify, "emit_fresh_evidence") as emit):
                    self.assertEqual(qualify.run_fresh_target(
                        self.root, "fixture", "extra", output, retain_log_evidence=True),
                                     statuses[-1])
                    self.assertEqual(run.call_count, len(statuses))
                    self.assertFalse((output / "qualification.json").exists())
                    emit.assert_not_called()

    def test_fresh_product_pair_requires_new_complete_reports(self):
        with tempfile.TemporaryDirectory(prefix="keld-fresh-missing-") as temporary:
            output = Path(temporary) / "comparison"
            with mock.patch.object(native, "run", return_value=0) as run:
                with self.assertRaises(FileNotFoundError):
                    qualify.run_fresh_target(self.root, "fixture", "extra", output)
                self.assertEqual(run.call_count, 2)
                self.assertFalse((output / "qualification.json").exists())
                with self.assertRaises(FileExistsError):
                    qualify.run_fresh_target(self.root, "fixture", "extra", output)
                self.assertEqual(run.call_count, 2)

    def test_fresh_product_cli_rejects_invalid_scope_before_execution(self):
        with tempfile.TemporaryDirectory(prefix="keld-fresh-cli-") as temporary:
            output = Path(temporary) / "comparison"
            result = subprocess.run([sys.executable, "-B", str(Path(qualify.__file__).resolve()),
                                     "fresh-target", "--package", "bad name", "--test", "extra",
                                     "--output", str(output)], cwd=self.root, capture_output=True,
                                    text=True, timeout=30)
            self.assertEqual(result.returncode, 1, result.stderr)
            self.assertIn("unambiguous package and target", result.stderr)
            self.assertFalse(output.exists())

    def test_base_synchronization_observes_new_merged_content(self):
        self.git("branch", "fixture-base")
        self.git("checkout", "-qb", "fixture-pr")
        earlier = self.bundle("before-sync", lib=True, identity=self.commit("PR change"))
        self.git("checkout", "-q", "fixture-base")
        (self.root / "base-note.txt").write_text("new base content", encoding="utf-8")
        self.git("add", "base-note.txt")
        self.git("commit", "-qm", "base change")
        self.git("checkout", "-q", "fixture-pr")
        self.git("merge", "--no-ff", "-qm", "synchronize", "fixture-base")
        later_identity = self.current_identity()
        later = self.bundle("after-sync", lib=True, identity=later_identity)
        comparison = qualify.input_comparison(self.root, earlier, later)
        self.assertEqual(comparison["changed_tracked_paths"], ["base-note.txt"])
        self.assertIn("candidate", comparison["observed_differences"])
        self.assertEqual(comparison["reuse"]["decision"], "fresh-required")

    def test_stacked_pr_rebase_compares_only_new_base_content(self):
        self.git("branch", "fixture-base")
        self.git("checkout", "-qb", "fixture-lower")
        self.commit("lower PR change")
        self.git("checkout", "-qb", "fixture-upper")
        (self.root / "upper.txt").write_text("upper PR change", encoding="utf-8")
        self.git("add", "upper.txt")
        self.git("commit", "-qm", "upper PR change")
        earlier_identity = self.current_identity()
        earlier = self.bundle("before-rebase", lib=True, identity=earlier_identity)
        self.git("checkout", "-q", "fixture-base")
        self.git("merge", "--ff-only", "fixture-lower")
        (self.root / "base-note.txt").write_text("new base content", encoding="utf-8")
        self.git("add", "base-note.txt")
        self.git("commit", "-qm", "independent base change")
        self.git("checkout", "-q", "fixture-upper")
        self.git("rebase", "fixture-base")
        later_identity = self.current_identity()
        self.assertNotEqual(earlier_identity["commit"], later_identity["commit"])
        later = self.bundle("after-rebase", lib=True, identity=later_identity)
        comparison = qualify.input_comparison(self.root, earlier, later)
        self.assertEqual(comparison["changed_tracked_paths"], ["base-note.txt"])
        self.assertIn("candidate", comparison["observed_differences"])
        self.assertEqual(comparison["reuse"]["decision"], "fresh-required")
        self.assertFalse(comparison["required_check_authority"])

    def test_failed_or_incomplete_execution_is_not_a_completed_comparison(self):
        later = self.bundle("completed-comparison", lib=True)
        failed = self.bundle("failed-comparison", lib=True)
        path = failed / "receipt.json"
        value = qualify.read_json(path)
        value["native_exit_code"] = 100
        path.write_text(json.dumps(value), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "incomplete fresh invocation"):
            qualify.input_comparison(self.root, failed, later)
        # An interrupted execution can leave discovery data without a completed receipt.
        incomplete = self.root / "incomplete-comparison"
        incomplete.mkdir()
        (incomplete / "inventory.json").write_bytes((later / "inventory.json").read_bytes())
        with self.assertRaises(FileNotFoundError):
            qualify.input_comparison(self.root, incomplete, later)

    def test_inventory_and_platform_differences_are_observed_without_tree_change(self):
        earlier = self.bundle("before-drift", lib=True)
        changed_case = self.bundle("changed-case", lib=True, case="gamma")
        changed_platform = self.bundle("changed-platform", lib=True, platform="macos")
        for later, field in ((changed_case, "inventory"), (changed_platform, "context")):
            with self.subTest(field=field):
                comparison = qualify.input_comparison(self.root, earlier, later)
                self.assertEqual(comparison["changed_tracked_paths"], [])
                self.assertIn(field, comparison["observed_differences"])
                self.assertEqual(comparison["reuse"]["decision"], "fresh-required")
                self.assertFalse(comparison["required_check_authority"])

    def test_saved_compiler_comparison_requires_path_digest_map(self):
        first = self.bundle("first-map", lib=True)
        original_hash = native.digest(self.root / "README.md")
        target = self.bundle("target-map", lib=True, identity=self.commit("changed"))
        changed_hash = native.digest(self.root / "README.md")

        def attach(directory, mapping, *, status="observed", direct_status="observed"):
            receipt_path = directory / "receipt.json"
            receipt = qualify.read_json(receipt_path)
            raw = qualify.read_json(directory / "inventory.json")
            direct = {"status": direct_status, "tracked_inputs": mapping}
            if direct_status == "observed":
                direct["unavailable_tracked_count"] = 1
            compiler = {"schema": qualify.build_inputs.SCHEMA, "reuse": {"admissible": False},
                        "suites": {key: {"package": suite["package-name"], "kind": suite["kind"],
                                         "binary_name": suite["binary-name"], "status": status,
                                         "direct_inputs": direct,
                                         **({"binary_sha256": "a" * 64} if status == "observed" else {})}
                                   for key, suite in raw["rust-suites"].items()}}
            path = directory / "build-inputs.json"
            path.write_text(json.dumps(compiler), encoding="utf-8")
            receipt["invocation"]["build_input_observation"] = True
            receipt["artifacts"]["build-inputs.json"] = native.digest(path)
            receipt_path.write_text(json.dumps(receipt), encoding="utf-8")

        # Historical count-only records remain usable as partial advisory
        # evidence, but a file name alone is not an observed digest.
        # A valid opposite receipt without compiler observations must not mask a bad row.
        plain = self.bundle("plain", lib=True)
        attach(target, {"README.md": "bad digest"})
        for earlier, later in ((plain, target), (target, plain)):
            with self.assertRaisesRegex(ValueError, "invalid tracked compiler input mapping"):
                qualify.input_comparison(self.root, earlier, later)
        attach(target, {"README.md": changed_hash})
        self.assertNotIn("compiler_input_comparison", qualify.input_comparison(self.root, plain, target))
        attach(first, {"README.md": original_hash})
        for malformed in (["README.md"], "README.md", {"README.md": "not-a-hash"},
                          {"README.md": True}, {"README.md": None},
                          {"../README.md": changed_hash}, {"": changed_hash}):
            with self.subTest(mapping=malformed):
                attach(target, malformed)
                result = subprocess.run(
                    [sys.executable, "-B", str(Path(qualify.__file__).resolve()),
                     "inputs", str(first), str(target)], cwd=self.root,
                    capture_output=True, text=True, timeout=30)
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertEqual(result.stdout, "")
                self.assertIn("invalid tracked compiler input mapping", result.stderr)
                self.assertNotIn("Traceback", result.stderr)
        attach(target, {"README.md": changed_hash})
        report = qualify.input_comparison(self.root, first, target)
        comparison = report["compiler_input_comparison"]
        self.assertEqual(comparison["observed_changed_path_matches"], {"fixture": ["README.md"]})
        self.assertEqual(comparison["unavailable_suites"], ["fixture"])
        self.assertFalse(report["reuse"]["admissible"])

        # An unavailable observation cannot claim a matching digest.
        for suite_status, direct_status in (("observed", "unavailable"),
                                            ("unavailable", "observed"),
                                            ("unavailable", "unavailable")):
            with self.subTest(suite_status=suite_status, direct_status=direct_status):
                attach(target, {"README.md": changed_hash}, status=suite_status, direct_status=direct_status)
                with self.assertRaisesRegex(ValueError, "compiler input observation status or mapping differs"):
                    qualify.input_comparison(self.root, first, target)
        for suite_status in ("observed", "unavailable"):
            with self.subTest(unavailable_side=suite_status):
                attach(target, {}, status=suite_status, direct_status="unavailable")
                for a, b in ((first, target), (target, first)):
                    report = qualify.input_comparison(self.root, a, b)
                    comparison = report["compiler_input_comparison"]
                    self.assertEqual(comparison["observed_changed_path_matches"], {"fixture": ["README.md"]})
                    self.assertEqual(comparison["unavailable_suites"], ["fixture"])
                    self.assertFalse(report["reuse"]["admissible"])

    def test_non_string_saved_filter_is_refused_without_traceback(self):
        full = self.bundle("full-filter")
        target = self.bundle("target-filter", lib=True)
        path = target / "receipt.json"
        original = path.read_bytes()
        for malformed in (None, [], True, 3):
            with self.subTest(operand=malformed):
                value = json.loads(original)
                invocation = value["invocation"]
                invocation["list_command"][-2:-2] = ["-E", malformed]
                invocation["run_command"][-1:-1] = ["-E", malformed]
                path.write_text(json.dumps(value), encoding="utf-8")
                result = subprocess.run(
                    [sys.executable, "-B", str(Path(qualify.__file__).resolve()),
                     "target", str(full), str(target)], cwd=self.root,
                    capture_output=True, text=True, timeout=30)
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertEqual(result.stdout, "")
                self.assertIn("unsupported target test filter", result.stderr)
                self.assertNotIn("Traceback", result.stderr)
        path.write_bytes(original)
        self.assertFalse(qualify.target_parity(self.root, full, target)["reuse"]["admissible"])

    def test_observation_consumes_verified_native_documents(self):
        directory = self.bundle("recorded", lib=True)
        path = directory / "receipt.json"
        value = qualify.read_json(path)
        inventory = qualify.read_json(directory / "inventory.json")
        compiler = {"schema": qualify.build_inputs.SCHEMA, "reuse": {"admissible": False},
                    "suites": {key: {"package": suite["package-name"],
                                      "kind": suite["kind"], "binary_name": suite["binary-name"],
                                      "status": "unavailable",
                                      "direct_inputs": {"status": "unavailable", "tracked_inputs": {}}}
                               for key, suite in inventory["rust-suites"].items()}}
        native.write_json(directory / "build-inputs.json", compiler)
        value["invocation"]["build_input_observation"] = True
        value["artifacts"]["build-inputs.json"] = native.digest(directory / "build-inputs.json")
        path.write_text(json.dumps(value), encoding="utf-8")
        # Count opens at the Path I/O boundary, including read_text/read_bytes.
        reads = {directory / name: 0 for name in ("inventory.json", "build-inputs.json")}
        original_open = Path.open

        def count_open(artifact, *args, **kwargs):
            if artifact in reads:
                reads[artifact] += 1
            return original_open(artifact, *args, **kwargs)

        with mock.patch.object(Path, "open", count_open), \
                mock.patch.object(outcomes, "inventory_details",
                                  wraps=outcomes.inventory_details) as normalize:
            observed = qualify.observation(self.root, directory)
        self.assertEqual(reads, dict.fromkeys(reads, 1))
        normalize.assert_called_once()
        self.assertEqual(observed["suites"], inventory["rust-suites"])
        self.assertEqual(observed["compiler_inputs"], compiler)


class QualificationFixtureIsolationTests(unittest.TestCase):
    def test_temporary_repository_isolated_from_caller_and_environment_restored(self):
        with tempfile.TemporaryDirectory(prefix="keld-tia-caller-") as temporary:
            caller = Path(temporary).resolve()
            worktree = caller / "worktree"
            worktree.mkdir()
            names = repository_git_environment_names(caller)
            # Never point a negative-control fixture at the real repository.
            environment = dict(os.environ)
            for name in names:
                environment.pop(name, None)
            environment.update({
                "GIT_DIR": str(caller / "caller.git"),
                "GIT_WORK_TREE": str(worktree),
                "GIT_INDEX_FILE": str(caller / "caller.index"),
                "GIT_CONFIG_COUNT": "1",
                "GIT_CONFIG_KEY_0": "user.name",
                "GIT_CONFIG_VALUE_0": "disposable caller",
                "GIT_CONFIG_GLOBAL": os.devnull,
                "GIT_CONFIG_NOSYSTEM": "1",
                "GIT_DEFAULT_HASH": "sha256",
                "KELD_QUALIFICATION_FIXTURE_CONTROL": "preserved",
            })

            class Probe(QualificationTests):
                def runTest(self):
                    self.assertFalse(set(names).intersection(os.environ))
                    self.assertEqual(
                        os.environ["KELD_QUALIFICATION_FIXTURE_CONTROL"], "preserved")
                    self.assertTrue((self.root / ".git").is_dir())
                    self.assertEqual(os.environ["GIT_DEFAULT_HASH"], "sha256")
                    self.assertEqual(self.git("rev-parse", "--show-object-format"), "sha1")
                    self.assertRegex(self.identity["commit"], r"^[0-9a-f]{40}$")
                    self.assertRegex(self.identity["committed_tree"], r"^[0-9a-f]{40}$")
                    # Also exercise a subprocess which does not use self.git().
                    top = subprocess.check_output(
                        ["git", "rev-parse", "--show-toplevel"],
                        cwd=self.root, text=True).strip()
                    self.assertEqual(Path(top).resolve(), self.root.resolve())
                    self.assertEqual(self.git("rev-parse", "HEAD"), self.identity["commit"])

            with mock.patch.dict(os.environ, environment, clear=True):
                original = dict(os.environ)
                result = unittest.TestResult()
                Probe("runTest").run(result)
                self.assertEqual(dict(os.environ), original)
                self.assertTrue(result.wasSuccessful(), result.errors + result.failures)
            self.assertFalse((caller / "caller.git").exists())
            self.assertFalse((caller / "caller.index").exists())
            self.assertEqual(list(worktree.iterdir()), [])


class HostedJobTests(unittest.TestCase):
    def setUp(self):
        self.commit = "1" * 40
        self.tree = "2" * 40
        self.source = "3" * 40
        self.base = "4" * 40
        self.job = dict(id=17, run_id=11, run_attempt=2, head_sha=self.source,
                        status="completed", conclusion="success", name="clippy + test (macos-latest)")
        self.run = dict(id=11, run_attempt=2, event="pull_request", head_sha=self.source,
                        path=".github/workflows/ci.yml", status="completed", conclusion="success",
                        repository={"full_name": "gyldlab/keld"}, head_repository={"full_name": "gyldlab/keld"})
        self.record = dict(platform="macos-latest", candidate=dict(commit=self.commit,
                           committed_tree=self.tree, dirty=False), origin=dict(
                               GITHUB_RUN_ID="11", GITHUB_RUN_ATTEMPT="2", GITHUB_JOB="check",
                               GITHUB_REPOSITORY="gyldlab/keld"))

        self.job.update(started_at="2026-12-16T17:45:11Z", completed_at="2026-12-16T17:55:00Z")
        self.run.update(run_started_at="2026-12-16T17:45:11Z")

    def test_live_preview_requires_protected_main_and_ordered_parents(self):
        repo = dict(full_name="gyldlab/keld")
        pr = dict(number=17, state="open", base=dict(ref="main", sha=self.base, repo=repo),
                  head=dict(sha=self.source, repo=repo), merge_commit_sha=self.commit)
        main = dict(protected=True, commit=dict(sha=self.base))
        parents = f"{self.base} {self.source}".encode()

        def read(pull, branch, order):
            with (mock.patch.object(subprocess, "check_output", side_effect=[
                    json.dumps(pull).encode(), json.dumps(branch).encode()]),
                  mock.patch.object(qualify.planner, "_revision"),
                  mock.patch.object(qualify.planner, "_git", return_value=order)):
                return qualify.current_preview(Path.cwd(), 17)

        self.assertEqual(read(pr, main, parents), (self.base, self.source, self.commit))
        for case in ((pr, dict(main, protected=False), parents),
                     (pr, dict(main, commit=dict(sha=self.source)), parents),
                     (dict(pr, state="closed"), main, parents),
                     (dict(pr, head=dict(sha=self.source, repo=dict(full_name="fork/keld"))), main, parents),
                     (pr, main, f"{self.source} {self.base}".encode())):
            with self.subTest(case=case), self.assertRaises(ValueError):
                read(*case)

    def test_current_pr_rechecks_preview_and_base_checkout(self):
        root = Path(qualify.__file__).resolve().parents[1]
        identity = (self.base, self.source, self.commit)
        clean = dict(commit=self.base, dirty=False)
        report = dict(event="pull_request", source=self.source, latest_successful_attempt=True,
                      required_check_authority=False, reuse=dict(admissible=False))

        def check(last=identity, checkout=clean, result=report):
            with (mock.patch.object(qualify, "current_preview", side_effect=[identity, last]),
                  mock.patch.object(qualify.native, "candidate", return_value=checkout),
                  mock.patch.object(qualify, "verify_hosted_job", return_value=result)):
                return qualify.verify_current_pr(root, 17, 12)

        self.assertEqual(check(), dict(report, verifier_base=self.base, pull_request=17))
        for change in (dict(last=(self.base, self.source, self.tree)), dict(checkout=dict(clean, dirty=True)),
                       dict(checkout=dict(clean, commit=self.source)), dict(result=dict(report, event="push")),
                       dict(result=dict(report, source=self.tree)),
                       dict(result=dict(report, latest_successful_attempt=False))):
            with self.subTest(change=change), self.assertRaises(ValueError):
                check(**change)

    def test_provider_offsets_preserve_fractional_order(self):
        parse = qualify.provider_timestamp
        self.assertEqual(parse("2020-01-20T09:42:40.000-08:00"), parse("2020-01-20T17:42:40Z"))
        self.assertEqual(parse("2020-01-21T00:12:40.1200+06:30"), parse("2020-01-20T17:42:40.12Z"))
        self.assertLess(parse("2020-01-20T17:42:40.0000001Z"), parse("2020-01-20T09:42:40.0000002-08:00"))
        for suffix in ("", ".Z", "+24:00", "+00:60", ".001", "Zjunk"):
            with self.subTest(suffix=suffix), self.assertRaisesRegex(ValueError, "provider timing"):
                parse("2020-01-20T17:42:40" + suffix)
        self.job.update(started_at="2026-12-16T09:45:11.000-08:00")
        self.check()
        self.job.update(started_at="2026-12-16T09:45:10.9999999-08:00")
        with self.assertRaisesRegex(ValueError, "provider timing"):
            self.check()

    def test_reject_inherited_job_even_with_matching_attempt_labels(self):
        for start in ("2026-12-16T17:34:48Z", "2026-12-16T17:55:01Z", None, "bad", "2026-12-16"):
            with self.subTest(start=start), mock.patch.dict(self.job, started_at=start):
                with self.assertRaisesRegex(ValueError, "provider timing"):
                    self.check()

    def check(self):
        return qualify.check_job_binding(self.job, self.run, self.record, self.commit, self.tree,
                                         [self.base, self.source], self.base)

    def test_compiler_sources_must_match_exact_git_blobs(self):
        direct = {"status": "observed", "tracked_inputs": {"src.rs": hashlib.sha256(b"ok").hexdigest()}}
        suites = {"target": {"direct_inputs": direct}}
        packages = {"pkg": {"build_inputs": {"suites": suites}}}
        tree = {"src.rs": ("100644", "blob", "a"*40)}
        with (mock.patch.object(qualify.planner, "_tree", return_value=tree),
              mock.patch.object(qualify.planner, "_git", return_value=b"ok") as read):
            self.assertEqual(qualify.verify_tracked_sources(Path.cwd(), self.tree, packages), 1)
            read.assert_called_once_with(Path.cwd(), "cat-file", "blob", "a"*40)
            read.return_value = b"changed"
            with self.assertRaises(ValueError):
                qualify.verify_tracked_sources(Path.cwd(), self.tree, packages)
            read.return_value = b"ok"
            tree["src.rs"] = ("120000", "blob", "a"*40)
            with self.assertRaises(ValueError):
                qualify.verify_tracked_sources(Path.cwd(), self.tree, packages)
            tree.clear()
            with self.assertRaises(ValueError):
                qualify.verify_tracked_sources(Path.cwd(), self.tree, packages)

    def test_direct_input_gaps_are_per_suite(self):
        direct = dict(status="observed", tracked_inputs={"src.rs": "a"*64},
                      external_input_count=0, untracked_input_count=0,
                      unavailable_tracked_count=0, environment_record_count=0)
        suites = {"a": {"direct_inputs": direct}, "b": {"direct_inputs": direct.copy()}}
        packages = {"pkg": {"build_inputs": {"suites": suites}}}
        self.assertEqual(qualify.direct_input_gaps(packages), [])
        for key in list(direct):
            if key.endswith("_count"):
                for value in (1, None, False):
                    direct[key] = value
                    self.assertEqual(qualify.direct_input_gaps(packages),
                                     [{"package": "pkg", "suite": "a", "reasons": [key]}])
                direct[key] = 0
        direct["tracked_inputs"] = {}
        self.assertEqual(qualify.direct_input_gaps(packages)[0]["reasons"], ["missing-tracked-inputs"])

    def test_superseded_or_incomplete_attempt_is_not_current(self):
        for change in (dict(run_attempt=3), dict(status="in_progress"), dict(conclusion="failure"),
                       dict(conclusion="cancelled"), dict(head_sha=self.base), dict(id=12),
                       dict(run_attempt=2.0), dict(path="other"), dict(event="push")):
            with self.subTest(change=change):
                self.assertFalse(qualify.latest_successful_attempt(self.run, dict(self.run, **change)))

    def test_hosted_plan_isolates_suite_gaps_and_requires_execution(self):
        suites = {name: {"direct_inputs": {"tracked_inputs": {name: "a"*64}}}
                  for name in ("a", "b")}
        packages = {"pkg": {"build_inputs": {"suites": suites}}}
        comparison = dict(commit=self.commit, changed_tracked_inputs=["a"], same_tree=False)
        gaps = [dict(package="pkg", suite="b", reasons=["environment_record_count"])]
        plan = qualify.planner.hosted_evidence_plan(packages, comparison, gaps, False)
        a, b = (unit["reasons"] for unit in plan["fresh"])
        self.assertIn("tracked-input-changed", a)
        self.assertNotIn("tracked-input-changed", b)
        self.assertIn("environment_record_count", b)
        self.assertNotIn("environment_record_count", a)
        for reasons in (a, b):
            self.assertIn("stale-or-unsuccessful-attempt", reasons)
        comparison.update(same_tree=True, changed_tracked_inputs=[])
        plan = qualify.planner.hosted_evidence_plan(packages, comparison, [], True)
        self.assertEqual(len(plan["fresh"]), 2)
        self.assertEqual(plan["reused"], [])
        self.assertFalse(plan["required_check_authority"])

    def test_provider_step_requires_success_and_stable_workflow(self):
        step = dict(name="test", status="completed", conclusion="success",
                    started_at=self.job["started_at"], completed_at=self.job["completed_at"])
        blob = b"100644 blob " + b"a"*40 + b"\t.github/workflows/ci.yml\n"
        verify = qualify.provider_test_step
        for steps in ([], [step, step], [dict(step, conclusion="skipped")],
                      [dict(step, status="in_progress")], [dict(step, conclusion="failure")]):
            with self.assertRaisesRegex(ValueError, "provider test step"):
                verify(Path.cwd(), dict(steps=steps), self.base, self.commit, self.source)
        for change in (dict(started_at="2026-12-16T17:45:10Z"), dict(completed_at=None),
                       dict(completed_at="2026-12-16T17:55:01Z"),
                       dict(started_at="2026-12-16T17:54:00Z", completed_at="2026-12-16T17:53:00Z")):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "provider timing"):
                verify(Path.cwd(), dict(self.job, steps=[dict(step, **change)]), self.base, self.commit, self.source)
        with mock.patch.object(qualify.planner, "_revision"):
            for entry in (b"", blob.replace(b"100644", b"120000"), blob.replace(b"a"*40, b"b"*40)):
                with mock.patch.object(qualify.planner, "_git", side_effect=[blob, blob, entry]):
                    with self.assertRaisesRegex(ValueError, "workflow"):
                        verify(Path.cwd(), dict(self.job, steps=[step]), self.base, self.commit, self.source)
            with mock.patch.object(qualify.planner, "_git", return_value=blob):
                self.assertEqual(verify(Path.cwd(), dict(self.job, steps=[step]), self.base, self.commit, self.source),
                                 "a"*40)

    def test_provider_lookup_uses_original_attempt_and_never_grants_authority(self):
        log = b"original job log"
        self.enterContext(mock.patch.object(qualify, "provider_test_step", return_value="a"*40))
        with (mock.patch.object(qualify.planner, "_revision"),
              mock.patch.object(qualify.planner, "_git",
                                return_value=f"{self.tree} {self.base} {self.source}".encode()),
              mock.patch.object(subprocess, "check_output", side_effect=[
                  json.dumps(self.job).encode(), json.dumps(self.run).encode(), log,
                  json.dumps(self.run).encode()]) as fetch,
              mock.patch("ci_validation_hosted_receipt.logged_execution",
                         return_value={"job": dict(self.record, packages=["keld-ipc"]),
                                       "packages": {"keld-ipc": {}}}) as verify,
              mock.patch.object(qualify, "verify_tracked_sources", return_value=7) as sources):
            report = qualify.verify_hosted_job(Path.cwd(), 17, self.commit, self.base)
        self.assertEqual([call.args[0][-1] for call in fetch.call_args_list], [
            "repos/gyldlab/keld/actions/" + path for path in
            ("jobs/17", "runs/11/attempts/2", "jobs/17/logs", "runs/11")])
        self.assertTrue(report["latest_successful_attempt"])
        self.assertEqual(report["direct_input_gaps"][0]["reasons"], ["missing-suites"])
        verify.assert_called_once_with(log.decode())
        sources.assert_called_once_with(Path.cwd(), self.tree, {"keld-ipc": {}})
        self.assertEqual(report["verified_tracked_sources"], 7)
        self.assertEqual(report["log_sha256"], hashlib.sha256(log).hexdigest())
        self.assertFalse(report["origin_authenticated"])
        self.assertFalse(report["required_check_authority"])
        self.assertEqual(report["reuse"], {"admissible": False, "decision": "fresh-required"})

    def test_preview_and_push_are_distinct(self):
        self.check()
        self.run.update(event="push", head_branch="main")
        with self.assertRaises(ValueError):
            self.check()
        self.run["head_sha"] = self.job["head_sha"] = self.commit
        self.check()

    def test_successful_job_cannot_rescue_failed_or_cancelled_attempt(self):
        for conclusion in ("failure", "cancelled", "skipped", None):
            with self.subTest(conclusion=conclusion), self.assertRaises(ValueError):
                qualify.check_job_binding(self.job, dict(self.run, conclusion=conclusion), self.record,
                                          self.commit, self.tree, [self.base, self.source], self.base)

    def test_rejects_wrong_origin_or_checkout(self):
        for target, key, value in (
                (self.job, "run_attempt", 1), (self.job, "run_id", 99), (self.job, "name", "other"),
                (self.job, "status", "in_progress"), (self.run, "head_sha", self.commit),
                (self.run, "path", "other.yml"), (self.run, "event", "workflow_dispatch"),
                (self.run, "head_repository", {"full_name": "fork/keld"}),
                (self.record["origin"], "GITHUB_RUN_ATTEMPT", "1"),
                (self.record["candidate"], "dirty", True),
                (self.record["candidate"], "committed_tree", self.source)):
            with self.subTest(key=key), mock.patch.dict(target, {key: value}), self.assertRaises(ValueError):
                self.check()
        for parents in ([self.source, self.base], [self.tree, self.source], [self.base]):
            with self.subTest(parents=parents), self.assertRaises(ValueError):
                qualify.check_job_binding(self.job, self.run, self.record, self.commit, self.tree,
                                          parents, self.base)


class PureQualificationTests(unittest.TestCase):
    def test_recovery_bounds_reads_and_drains_long_unrelated_lines(self):
        class MeasuredLog(io.StringIO):
            def readline(self, size=-1):
                if not 0 < size <= 16384:
                    raise AssertionError("expected bounded log reads")
                return super().readline(size)

        log = mock.Mock()
        log.open.return_value = MeasuredLog("x" * 50000 + "\n")
        with self.assertRaisesRegex(ValueError, "incomplete fresh comparison"):
            qualify.recover_fresh_evidence(None, log, "fixture", None, None)

    def test_compiler_input_fields_require_objects(self):
        for field, valid in (("reuse", {"admissible": False}), ("suites", {"ordinary": {}})):
            self.assertEqual(qualify._compiler_input_mapping({field: valid}, field), valid)
            invalid = [{}] + [{field: value} for value in (None, False, 1, "not an object", [])]
            for record in invalid:
                with self.subTest(field=field, record=record), self.assertRaisesRegex(
                        ValueError, f"{field} must be an object"):
                    qualify._compiler_input_mapping(record, field)

    def test_macos_gui_binary_exclusion_uses_native_darwin_platform_identity(self):
        config = "keld-ci:/tmp/reporting.toml"
        run = ["cargo", "nextest", "run", "--profile", "ci", "--tool-config-file", config,
               "-p", "keld-host", "-E", "!binary(=no_flag_macos)", "--no-tests=fail"]
        invocation = {"run_command": run, "list_command": [
            "cargo", "nextest", "list", "--profile", "ci", "--tool-config-file", config,
            "-p", "keld-host", "-E", "!binary(=no_flag_macos)", "--message-format", "json"],
            "allow_empty": False, "platform": {"os": "darwin"}}
        self.assertTrue(qualify.selection(invocation)["omitted_binary"])
        invocation["platform"] = {"os": "linux"}
        with self.assertRaisesRegex(ValueError, "macOS GUI binary exclusion"):
            qualify.selection(invocation)

if __name__ == "__main__":
    unittest.main()
