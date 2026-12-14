"""Independent inventory/outcome contract cases for one Nextest invocation."""

import copy
import errno
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import xml.etree.ElementTree as ET

import ci_validation_receipt as receipt


def native_inventory():
    """Native 0.9.149 shape; the expected IDs below are specified independently."""
    return {
        "rust-build-meta": {"target-directory": "/fixture/target"},
        "test-count": 3,
        "rust-suites": {
            "fixture": {
                "binary-id": "fixture", "binary-name": "fixture", "package-name": "fixture",
                "kind": "lib", "status": "listed",
                "testcases": {
                    "alpha": {"kind": "test", "ignored": False,
                              "filter-match": {"status": "matches"}},
                    "beta": {"kind": "test", "ignored": False,
                             "filter-match": {"status": "matches"}},
                    "gamma": {"kind": "test", "ignored": True,
                              "filter-match": {"status": "mismatch", "reason": "ignored"}},
                },
            },
        },
    }


JUNIT = '''<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run" tests="3" skipped="1" failures="0" errors="0">
  <testsuite name="fixture" tests="3" skipped="1" failures="0" errors="0">
    <testcase name="gamma" classname="fixture" time="0.000"><skipped message="ignored"/></testcase>
    <testcase name="beta" classname="fixture" timestamp="2026-12-05T00:00:00Z" time="0.002"/>
    <testcase name="alpha" classname="fixture" timestamp="2026-12-05T00:00:00Z" time="0.001"/>
  </testsuite>
</testsuites>'''


def changed_xml(change):
    root = ET.fromstring(JUNIT)
    change(root)
    return ET.tostring(root, encoding="unicode")


def ids(records):
    return [(record["binary_id"], record["test_name"]) for record in records]


class InventoryTests(unittest.TestCase):
    def test_target_inventory_digest_binds_every_case_and_ignored_disposition(self):
        data = native_inventory()
        identity = {"package": "fixture", "target": {"kind": "lib", "name": "fixture"},
                    "platform": "windows-latest", "nextest_version": "0.9.149"}
        baseline = receipt.target_inventory(data, **identity)
        reordered = copy.deepcopy(data)
        reordered["rust-suites"]["fixture"]["testcases"] = dict(
            reversed(list(reordered["rust-suites"]["fixture"]["testcases"].items())))
        self.assertEqual(receipt.target_inventory(reordered, **identity), baseline)

        added = copy.deepcopy(data)
        added["rust-suites"]["fixture"]["testcases"]["new_case"] = {
            "kind": "test", "ignored": False, "filter-match": {"status": "matches"}}
        added["test-count"] = 4
        self.assertNotEqual(receipt.target_inventory(added, **identity), baseline)

        renamed = copy.deepcopy(data)
        cases = renamed["rust-suites"]["fixture"]["testcases"]
        cases["renamed_alpha"] = cases.pop("alpha")
        self.assertEqual(renamed["test-count"], data["test-count"])
        self.assertNotEqual(receipt.target_inventory(renamed, **identity), baseline)

        ignored = copy.deepcopy(data)
        ignored["rust-suites"]["fixture"]["testcases"]["alpha"]["ignored"] = True
        self.assertNotEqual(receipt.target_inventory(ignored, **identity), baseline)

        filtered = copy.deepcopy(data)
        filtered["rust-suites"]["fixture"]["testcases"]["alpha"]["filter-match"] = {
            "status": "mismatch", "reason": "test filter"}
        self.assertEqual(receipt.target_inventory(filtered, **identity), baseline)

    def test_exact_selected_and_ignored_inventory(self):
        parsed = receipt.inspect_inventory(json.dumps(native_inventory()))
        self.assertEqual(ids(parsed["selected"]), [("fixture", "alpha"), ("fixture", "beta")])
        self.assertEqual(ids(parsed["ignored"]), [("fixture", "gamma")])
        self.assertEqual(parsed["filtered"], [])
        self.assertEqual(parsed["discovered_count"], 3)

    def test_filtered_case_keeps_its_separate_reason(self):
        data = native_inventory()
        data["rust-suites"]["fixture"]["testcases"]["beta"]["filter-match"] = {
            "status": "mismatch", "reason": "partition"}
        parsed = receipt.inspect_inventory(data)
        self.assertEqual(ids(parsed["selected"]), [("fixture", "alpha")])
        self.assertEqual(parsed["filtered"], [
            {"binary_id": "fixture", "test_name": "beta", "reason": "partition"}])

    def test_inventory_rejects_malformed_or_ambiguous_json(self):
        serialized = json.dumps(native_inventory())
        cases = ["", "{", "[]", "null", "42", serialized + " {}",
                 serialized.replace('"test-count": 3', '"test-count": 3, "test-count": 3'),
                 serialized.replace('"ignored": false', '"ignored": false, "ignored": false', 1),
                 serialized.replace('"test-count": 3', '"test-count": NaN'),
                 serialized.replace('"test-count": 3', '"test-count": Infinity'), b"\xff"]
        for data in cases:
            with self.subTest(data=str(data)[:70]), self.assertRaises(ValueError):
                receipt.inspect_inventory(data)

    def test_invalid_inventory_fields_never_form_a_valid_empty_inventory(self):
        mutations = [
            lambda d: d.pop("rust-build-meta"),
            lambda d: d.__setitem__("rust-build-meta", []),
            lambda d: d.pop("rust-suites"),
            lambda d: d.__setitem__("rust-suites", []),
            lambda d: d.__setitem__("test-count", 2),
            lambda d: d.__setitem__("test-count", True),
            lambda d: d.__setitem__("test-count", 3.0),
            lambda d: d["rust-suites"]["fixture"].__setitem__("binary-id", "other"),
            lambda d: d["rust-suites"]["fixture"].__setitem__("status", "skipped"),
            lambda d: d["rust-suites"]["fixture"].__setitem__("testcases", []),
            lambda d: d["rust-suites"]["fixture"]["testcases"]["alpha"].__setitem__("ignored", "false"),
            lambda d: d["rust-suites"]["fixture"]["testcases"]["alpha"].__setitem__("kind", "benchmark"),
            lambda d: d["rust-suites"]["fixture"]["testcases"]["alpha"].__setitem__("filter-match", {}),
            lambda d: d["rust-suites"]["fixture"]["testcases"]["alpha"].__setitem__(
                "filter-match", {"status": "mismatch"}),
            lambda d: d["rust-suites"]["fixture"]["testcases"]["alpha"].__setitem__(
                "filter-match", {"status": "unknown"}),
        ]
        for mutate in mutations:
            data = native_inventory()
            mutate(data)
            with self.subTest(data=data), self.assertRaises(ValueError):
                receipt.inspect_inventory(data)

    def test_control_or_surrogate_identifier_is_rejected(self):
        for name in ("", "bad\nname", "bad\x00name", "bad\ud800name"):
            data = native_inventory()
            cases = data["rust-suites"]["fixture"]["testcases"]
            cases[name] = cases.pop("alpha")
            with self.subTest(name=repr(name)), self.assertRaises(ValueError):
                receipt.inspect_inventory(data)

    def test_binary_filtered_suite_is_explicitly_undiscovered(self):
        data = native_inventory()
        suite = data["rust-suites"]["fixture"]
        suite.update(status="skipped", testcases={})
        data["test-count"] = 0
        parsed = receipt.inspect_inventory(data)
        self.assertEqual(parsed["selected"], [])
        self.assertEqual(parsed["undiscovered_suites"], [{"binary_id": "fixture", "status": "skipped"}])
        self.assertEqual(parsed["discovered_count"], 0)
        for status in ("missing", "failed", "unknown", None):
            suite["status"] = status
            with self.subTest(status=status), self.assertRaises(ValueError):
                receipt.inspect_inventory(data)

    def test_ignored_execution_and_ambiguous_filter_mode_are_unsupported(self):
        for name, match in (("gamma", {"status": "matches"}),
                            ("alpha", {"status": "mismatch", "reason": "ignored"}),
                            ("alpha", {"status": "matches", "reason": "ignored"})):
            data = native_inventory()
            data["rust-suites"]["fixture"]["testcases"][name]["filter-match"] = match
            with self.subTest(name=name, match=match), self.assertRaises(ValueError):
                receipt.inspect_inventory(data)


class ReconciliationTests(unittest.TestCase):
    def test_details_share_strictly_validated_inventory_without_changing_outcomes(self):
        raw = json.dumps(native_inventory()).encode()
        document, groups, result = receipt.reconcile_details(raw, JUNIT, 0)
        self.assertEqual(document, native_inventory())
        self.assertEqual(groups, receipt.inspect_inventory(raw))
        self.assertEqual(result, receipt.reconcile(raw, JUNIT, 0))
        for code in (1, 100, True):
            with self.subTest(code=code), self.assertRaises(ValueError):
                receipt.reconcile_details(raw, JUNIT, code)
        ambiguous = raw.replace(b'"test-count": 3', b'"test-count": 3, "test-count": 3')
        with self.assertRaises(ValueError):
            receipt.reconcile_details(ambiguous, JUNIT, 0)

    def test_large_case_sets_keep_binary_and_case_identity_separate(self):
        data = native_inventory()
        data["rust-suites"] = {}
        count = 2048
        doc = ET.Element("testsuites", tests=str(count), failures="0", errors="0")
        for binary in ("one", "two"):
            cases = {f"ordinary_{index}": {"kind": "test", "ignored": False,
                                           "filter-match": {"status": "matches"}}
                     for index in range(count // 2)}
            data["rust-suites"][binary] = {
                "binary-id": binary, "binary-name": binary, "package-name": "fixture",
                "kind": "test", "status": "listed", "testcases": cases}
            suite = ET.SubElement(doc, "testsuite", name=binary, tests=str(len(cases)),
                                  failures="0", errors="0")
            for name in cases:
                ET.SubElement(suite, "testcase", name=name, classname=binary)
        data["test-count"] = count
        verified = receipt.reconcile(data, ET.tostring(doc), 0)
        expected = {(binary, f"ordinary_{index}") for binary in ("one", "two")
                    for index in range(count // 2)}
        self.assertEqual(set(ids(verified["passed"])), expected)
        self.assertEqual(verified["counts"]["passed"], count)
        # A different case of the same length/count must not become a pass.
        doc[-1][-1].set("name", "ordinary_extra")
        with self.assertRaises(ValueError):
            receipt.reconcile(data, ET.tostring(doc), 0)

    def test_complete_success_is_sorted_and_not_a_reuse_assertion(self):
        result = receipt.reconcile(native_inventory(), JUNIT, 0)
        self.assertEqual(result["schema"], "keld.ci-validation-outcomes/v1")
        self.assertTrue(result["complete"])
        self.assertEqual(result["native_exit_code"], 0)
        self.assertEqual(ids(result["passed"]), [("fixture", "alpha"), ("fixture", "beta")])
        self.assertEqual(ids(result["ignored"]), [("fixture", "gamma")])
        self.assertEqual(result["counts"], {
            "discovered": 3, "selected": 2, "passed": 2, "ignored": 1,
            "filtered": 0, "reported_skipped": 1})
        self.assertNotIn("reusable", result)
        json.dumps(result)

    def test_native_failure_cannot_be_overridden_by_a_green_report(self):
        for code in (1, 4, 100, -9, True, "0", None):
            with self.subTest(code=code), self.assertRaises(ValueError):
                receipt.reconcile(native_inventory(), JUNIT, code)

    def test_default_junit_can_omit_ignored_and_filtered_rows(self):
        def omit(root):
            suite = root.find("testsuite")
            suite.remove(suite.find("testcase"))
            for element in (root, suite):
                element.set("tests", "2")
                element.attrib.pop("skipped")
        result = receipt.reconcile(native_inventory(), changed_xml(omit), 0)
        self.assertEqual(ids(result["ignored"]), [("fixture", "gamma")])
        self.assertEqual(result["counts"]["reported_skipped"], 0)

    def test_filtered_case_is_never_counted_as_passed(self):
        data = native_inventory()
        data["rust-suites"]["fixture"]["testcases"]["beta"]["filter-match"] = {
            "status": "mismatch", "reason": "expression"}
        def skip_beta(root):
            suite = root.find("testsuite")
            ET.SubElement(suite.findall("testcase")[1], "skipped")
            root.set("skipped", "2")
            suite.set("skipped", "2")
        result = receipt.reconcile(data, changed_xml(skip_beta), 0)
        self.assertEqual(ids(result["passed"]), [("fixture", "alpha")])
        self.assertEqual(ids(result["filtered"]), [("fixture", "beta")])
        with self.assertRaises(ValueError):
            receipt.reconcile(data, JUNIT, 0)

    def test_missing_duplicate_extra_and_wrong_binary_fail_with_matching_counts(self):
        def missing(root):
            suite = root.find("testsuite")
            suite.remove(suite.findall("testcase")[2])
            root.set("tests", "2")
            suite.set("tests", "2")
        mutations = [missing,
                     lambda r: r.find("testsuite").findall("testcase")[2].set("name", "beta"),
                     lambda r: r.find("testsuite").findall("testcase")[2].set("name", "extra"),
                     lambda r: r.find("testsuite").findall("testcase")[2].set("classname", "other")]
        for mutate in mutations:
            with self.subTest(mutate=mutate), self.assertRaises(ValueError):
                receipt.reconcile(native_inventory(), changed_xml(mutate), 0)

    def test_selected_skip_failure_error_and_flaky_rows_fail(self):
        for tag in ("skipped", "failure", "error", "flakyFailure", "flakyError", "rerunFailure", "rerunError"):
            def add(root):
                ET.SubElement(root.find("testsuite").findall("testcase")[2], tag)
            with self.subTest(tag=tag), self.assertRaises(ValueError):
                receipt.reconcile(native_inventory(), changed_xml(add), 0)

    def test_counter_mismatches_or_noncanonical_values_fail(self):
        for node in ("root", "suite"):
            for field in ("tests", "skipped", "errors", "failures", "disabled"):
                for value in ("999", "-1", "1.0", "true", "", "01", "+0"):
                    def mutate(root):
                        (root if node == "root" else root.find("testsuite")).set(field, value)
                    with self.subTest(node=node, field=field, value=value), self.assertRaises(ValueError):
                        receipt.reconcile(native_inventory(), changed_xml(mutate), 0)

    def test_required_counters_cannot_be_omitted(self):
        for node in ("root", "suite"):
            for field in ("tests", "failures", "errors"):
                def mutate(root):
                    (root if node == "root" else root.find("testsuite")).attrib.pop(field)
                with self.subTest(node=node, field=field), self.assertRaises(ValueError):
                    receipt.reconcile(native_inventory(), changed_xml(mutate), 0)

    def test_xml_structure_cannot_hide_a_different_result(self):
        cases = ["", "<testsuites>", JUNIT + JUNIT,
                 JUNIT.replace('<testsuites ', '<testsuites xmlns="urn:other" ', 1),
                 JUNIT.replace('name="alpha"', 'name="alpha" name="beta"'),
                 JUNIT.replace('<testcase name="alpha"', '<testcase status="failed" name="alpha"'),
                 JUNIT.replace('</testsuite>', '<unknown/></testsuite>'),
                 '<!DOCTYPE testsuites [<!ENTITY name "alpha">]>' + JUNIT.split('?>', 1)[1],
                 JUNIT.replace('</testsuite>', '<testsuite name="nested"/></testsuite>')]
        for text in cases:
            with self.subTest(text=text[:80]), self.assertRaises(ValueError):
                receipt.reconcile(native_inventory(), text, 0)

    def test_test_output_is_text_not_execution_status(self):
        def output(root):
            ET.SubElement(root.find("testsuite").findall("testcase")[2], "system-out").text = (
                "literal <failure> and <skipped> in successful output")
        result = receipt.reconcile(native_inventory(), changed_xml(output), 0)
        self.assertEqual(result["counts"]["passed"], 2)

    def test_duplicate_or_uninventoried_empty_suite_is_rejected(self):
        for name in ("fixture", "unknown"):
            def extra(root):
                ET.SubElement(root, "testsuite", name=name, tests="0", failures="0", errors="0")
            with self.subTest(name=name), self.assertRaises(ValueError):
                receipt.reconcile(native_inventory(), changed_xml(extra), 0)

    def test_same_name_in_distinct_binaries_is_not_a_duplicate(self):
        data = native_inventory()
        second = copy.deepcopy(data["rust-suites"]["fixture"])
        second["binary-id"] = "fixture::integration"
        second["testcases"] = {"alpha": second["testcases"]["alpha"]}
        data["rust-suites"]["fixture::integration"] = second
        data["test-count"] = 4
        def add(root):
            root.set("tests", "4")
            suite = ET.SubElement(root, "testsuite", name="fixture::integration", tests="1", failures="0", errors="0")
            ET.SubElement(suite, "testcase", name="alpha", classname="fixture::integration")
        self.assertEqual(ids(receipt.reconcile(data, changed_xml(add), 0)["passed"]), [
            ("fixture", "alpha"), ("fixture", "beta"), ("fixture::integration", "alpha")])

    def test_zero_cases_requires_valid_inventory_and_explicit_permission(self):
        data = {"rust-build-meta": {}, "rust-suites": {}, "test-count": 0}
        xml = '<testsuites tests="0" failures="0" errors="0"/>'
        with self.assertRaises(ValueError):
            receipt.reconcile(data, xml, 0)
        result = receipt.reconcile(data, xml, 0, allow_empty=True)
        self.assertEqual(result["counts"]["selected"], 0)
        self.assertTrue(result["complete"])
        for invalid in ({}, {"rust-suites": {}}, {**data, "test-count": True}):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                receipt.reconcile(invalid, xml, 0, allow_empty=True)
        with self.assertRaises(ValueError):
            receipt.reconcile(data, xml, 0, allow_empty="true")


class CommandTests(unittest.TestCase):
    def invoke(self, root, code=0, inventory=None, junit=JUNIT):
        (root / "inventory.json").write_text(json.dumps(native_inventory() if inventory is None else inventory))
        (root / "junit.xml").write_text(junit)
        return subprocess.run([
            sys.executable, str(Path(receipt.__file__).resolve()), "verify",
            "--inventory", str(root / "inventory.json"), "--junit", str(root / "junit.xml"),
            "--exit-code", str(code), "--output", str(root / "outcome.json"),
        ], capture_output=True, text=True)

    def test_real_cli_emits_complete_json_only_after_verification(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            result = self.invoke(root)
            self.assertEqual(result.returncode, 0, result.stderr)
            output = root / "outcome.json"
            data = output.read_bytes()
            outcome = json.loads(data)
            self.assertEqual(ids(outcome["passed"]), [("fixture", "alpha"), ("fixture", "beta")])
            self.assertEqual(data, (json.dumps(outcome, indent=2, sort_keys=True) + "\n").encode("utf-8"))
            with (root / "mode-reference.json").open("x", encoding="utf-8") as reference:
                reference_mode = stat.S_IMODE(os.fstat(reference.fileno()).st_mode)
            self.assertEqual(stat.S_IMODE(output.stat().st_mode), reference_mode)
            self.assertEqual(list(root.glob(".ci-json-*")), [])

    def test_real_cli_failure_emits_no_success_file(self):
        for code, xml in ((7, JUNIT), (0, "<invalid>")):
            with tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                result = self.invoke(root, code=code, junit=xml)
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse((root / "outcome.json").exists())
                self.assertIn("ci-validation-receipt:", result.stderr)

    def test_nested_saved_json_refuses_without_traceback(self):
        # Python runtimes differ in the native decoder's nesting limit. Use
        # the actual standard-library fallback scanner for this negative
        # control, rather than mocking a thrown exception.
        fallback = ("import json.scanner, runpy, sys; "
                    "json.scanner.make_scanner = json.scanner.py_make_scanner; "
                    "sys.argv = sys.argv[1:]; runpy.run_path(sys.argv[0], run_name='__main__')")
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            inventory = root / "inventory.json"
            junit = root / "junit.xml"
            output = root / "outcome.json"
            junit.write_text(JUNIT, encoding="utf-8")
            command = [sys.executable, "-B", "-c", fallback, str(Path(receipt.__file__).resolve()),
                       "verify", "--inventory", str(inventory), "--junit", str(junit),
                       "--exit-code", "0", "--output", str(output)]
            depth = 2 * sys.getrecursionlimit()
            inventory.write_text('{"nested":' * depth + "0" + "}" * depth, encoding="utf-8")
            result = subprocess.run(command, capture_output=True, text=True, timeout=30)
            self.assertEqual(result.returncode, 1)
            self.assertIn("JSON nesting exceeds supported limit", result.stderr)
            self.assertIn("refusing incomplete success evidence", result.stderr)
            self.assertNotIn("Traceback", result.stderr)
            self.assertEqual(result.stdout, "")
            self.assertFalse(output.exists())
            inventory.write_text(json.dumps(native_inventory()), encoding="utf-8")
            result = subprocess.run(command, capture_output=True, text=True, timeout=30)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertTrue(json.loads(output.read_text(encoding="utf-8"))["complete"])

    def test_cli_rejects_existing_output_and_missing_input(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            output = root / "outcome.json"
            output.write_text("owned earlier evidence\n")
            result = self.invoke(root)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(output.read_text(), "owned earlier evidence\n")
            self.assertEqual(list(root.glob(".ci-json-*")), [])
            missing = subprocess.run([
                sys.executable, str(Path(receipt.__file__).resolve()), "verify",
                "--inventory", str(root / "absent.json"), "--junit", str(root / "junit.xml"),
                "--exit-code", "0", "--output", str(root / "new.json"),
            ], capture_output=True, text=True)
            self.assertNotEqual(missing.returncode, 0)
            self.assertFalse((root / "new.json").exists())



class OrdinaryPublicationTests(unittest.TestCase):
    def test_publishes_exact_complete_text_without_replacement(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "report-ä.json"
            receipt.write_text_no_replace(path, iter(("first ", "ä\n")))
            original = "first ä\n".encode("utf-8")
            self.assertEqual(path.read_bytes(), original)
            with self.assertRaises(FileExistsError):
                receipt.write_text_no_replace(path, iter(("second\n",)))
            self.assertEqual(path.read_bytes(), original)
            self.assertEqual(list(path.parent.iterdir()), [path])

    def test_stream_failure_leaves_no_final_or_temporary_file(self):
        def chunks():
            yield "partial "
            raise OSError(errno.EIO, "interrupted write")

        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "report.json"
            with self.assertRaisesRegex(OSError, "interrupted write"):
                receipt.write_text_no_replace(path, chunks())
            self.assertEqual(list(path.parent.iterdir()), [])

    @unittest.skipUnless(os.name == "posix", "POSIX publication backend")
    def test_unavailable_native_move_uses_only_complete_hard_link(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "report.json"
            original_link = os.link

            def publish(temporary, destination):
                self.assertEqual(temporary.parent, path.parent)
                self.assertEqual(temporary.read_bytes(), b"complete\n")
                self.assertFalse(destination.exists())
                original_link(temporary, destination)

            with (patch.object(receipt, "_try_exclusive_rename", return_value=False) as rename,
                  patch.object(receipt.os, "link", side_effect=publish) as link):
                receipt.write_text_no_replace(path, iter(("complete", "\n")))
            rename.assert_called_once()
            link.assert_called_once()
            self.assertEqual(path.read_bytes(), b"complete\n")
            self.assertEqual(list(path.parent.iterdir()), [path])

    @unittest.skipUnless(os.name == "posix", "POSIX publication backend")
    def test_native_error_does_not_try_hard_link(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "report.json"
            error = OSError(errno.EIO, "ordinary publication error")
            with (patch.object(receipt, "_try_exclusive_rename", side_effect=error),
                  patch.object(receipt.os, "link") as link):
                with self.assertRaises(OSError) as raised:
                    receipt.write_text_no_replace(path, iter(("complete\n",)))
            self.assertIs(raised.exception, error)
            link.assert_not_called()
            self.assertEqual(list(path.parent.iterdir()), [])

    @unittest.skipUnless(os.name == "posix", "POSIX publication backend")
    def test_volume_without_either_primitive_refuses_final_output(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "report.json"
            error = OSError(errno.ENOTSUP, "no hard-link support")
            with (patch.object(receipt, "_try_exclusive_rename", return_value=False),
                  patch.object(receipt.os, "link", side_effect=error)):
                with self.assertRaises(OSError) as raised:
                    receipt.write_text_no_replace(path, iter(("complete\n",)))
            self.assertIs(raised.exception, error)
            self.assertEqual(list(path.parent.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
