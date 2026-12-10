"""Ordinary compiler input observation and fresh preparation contracts."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

import ci_validation_build_inputs as inputs
import ci_validation_run as native


class BuildInputTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="keld build inputs ")
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        # Isolate only this disposable fixture from caller Git settings.
        self.enterContext(mock.patch.dict(os.environ))
        for name in subprocess.check_output(
                ["git", "rev-parse", "--local-env-vars"], cwd=self.root, text=True).splitlines():
            os.environ.pop(name, None)
        os.environ.update({"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"})
        for args in (("init", "-q"), ("config", "maintenance.auto", "false"),
                     ("config", "user.name", "fixture"), ("config", "user.email", "fixture@example.invalid"),
                     ("config", "commit.gpgsign", "false")):
            self.git(*args)
        (self.root / "src").mkdir()
        self.source = self.root / "src" / "source file.rs"
        self.source.write_text("ordinary fixture", encoding="utf-8")
        (self.root / ".gitignore").write_text("target/\n", encoding="utf-8")
        self.git("add", ".")
        self.git("commit", "-qm", "fixture")
        self.target = self.root / "target"
        self.target.mkdir()
        self.binary = self.target / "fixture"
        self.binary.write_bytes(b"ordinary binary fixture")
        self.dependency = self.target / "fixture.d"
        self.dependency.write_text(
            "target/fixture.d: src/source\\ file.rs target/generated.rs\n"
            "# env-dep:FIXTURE_VARIABLE=value-not-to-be-recorded\n", encoding="utf-8")

    def git(self, *args):
        subprocess.check_call(["git", *args], cwd=self.root)

    def inventory(self):
        return {"rust-build-meta": {"target-directory": str(self.target)}, "test-count": 1,
                "rust-suites": {"fixture": {
                    "binary-id": "fixture", "binary-name": "fixture", "package-name": "fixture",
                    "binary-path": str(self.binary), "kind": "lib", "status": "listed",
                    "testcases": {"ordinary": {"kind": "test", "ignored": False,
                                                "filter-match": {"status": "matches"}}}}}}

    def observe(self):
        return inputs.observe(self.root, json.dumps(self.inventory()).encode())

    def test_real_tracked_source_bytes_and_unqualified_inputs(self):
        observed = self.observe()
        suite = observed["suites"]["fixture"]
        self.assertEqual(suite["status"], "observed")
        self.assertEqual(suite["binary_sha256"], hashlib.sha256(self.binary.read_bytes()).hexdigest())
        self.assertEqual(suite["direct_inputs"]["tracked_inputs"],
                         {"src/source file.rs": hashlib.sha256(self.source.read_bytes()).hexdigest()})
        self.assertEqual(suite["direct_inputs"]["untracked_input_count"], 1)
        self.assertEqual(suite["direct_inputs"]["environment_record_count"], 1)
        self.assertNotIn("value-not-to-be-recorded", json.dumps(observed))
        self.assertFalse(observed["reuse"]["admissible"])
        self.source.write_text("different input", encoding="utf-8")
        self.binary.write_bytes(b"different fixture")
        changed = inputs.compare_direct_inputs(observed, self.observe(), ["src/source file.rs", "README.md"])
        self.assertEqual(changed["changed_binary_bytes"], ["fixture"])
        self.assertEqual(changed["changed_direct_input_observations"], ["fixture"])
        self.assertEqual(changed["observed_changed_path_matches"], {"fixture": ["src/source file.rs"]})
        self.assertEqual(changed["unmatched_changed_paths"], ["README.md"])
        self.assertTrue(changed["absence_is_not_independence"])
        self.assertFalse(changed["reuse"]["admissible"])

    def test_partial_inputs_remain_unavailable_with_known_deltas(self):
        before = self.observe()
        self.source.write_text("different input", encoding="utf-8")
        self.binary.write_bytes(b"different fixture")
        after = self.observe()
        # Exercise the reporting contract for either side of a partial observation.
        for old_count, new_count in ((1, 0), (0, 1), (1, 1)):
            with self.subTest(old_count=old_count, new_count=new_count):
                before["suites"]["fixture"]["direct_inputs"]["unavailable_tracked_count"] = old_count
                after["suites"]["fixture"]["direct_inputs"]["unavailable_tracked_count"] = new_count
                for result, count in ((before, old_count), (after, new_count)):
                    result["suites"]["fixture"]["direct_inputs"]["unavailable_tracked_paths"] = (
                        ["src/unavailable.rs"] if count else [])
                comparison = inputs.compare_direct_inputs(before, after, ["src/source file.rs"])
                self.assertEqual(comparison["unavailable_suites"], ["fixture"])
                self.assertEqual(comparison["observed_changed_path_matches"],
                                 {"fixture": ["src/source file.rs"]})
                self.assertEqual(comparison["changed_binary_bytes"], ["fixture"])
                self.assertEqual(comparison["changed_direct_input_observations"], ["fixture"])
                self.assertFalse(comparison["reuse"]["admissible"])

    def test_unreadable_tracked_input_preserves_readable_siblings(self):
        unavailable = self.root / "src" / "unavailable.rs"
        sibling = self.root / "src" / "sibling.rs"
        unavailable.write_bytes(b"ordinary unavailable source")
        sibling.write_bytes(b"ordinary readable sibling")
        self.git("add", "src")
        self.dependency.write_text(
            "target/fixture.d: src/source\\ file.rs src/unavailable.rs src/sibling.rs\n",
            encoding="utf-8")
        before = self.observe()
        digest = inputs.file_digest

        def digest_with_read_error(path):
            if path == unavailable:
                raise PermissionError("fixture input could not be read")
            return digest(path)

        with mock.patch.object(inputs, "file_digest", side_effect=digest_with_read_error):
            partial = self.observe()
        unavailable.unlink()
        self.assertEqual(self.observe(), partial)
        direct = partial["suites"]["fixture"]["direct_inputs"]
        self.assertEqual(direct["status"], "observed", direct)
        self.assertEqual(direct["unavailable_tracked_count"], 1)
        self.assertEqual(direct["unavailable_tracked_paths"], ["src/unavailable.rs"])
        self.assertEqual(before["suites"]["fixture"]["direct_inputs"]["unavailable_tracked_paths"], [])
        self.assertEqual(direct["tracked_inputs"], {
            "src/source file.rs": digest(self.source), "src/sibling.rs": digest(sibling)})
        comparison = inputs.compare_direct_inputs(before, partial, ["src/sibling.rs"])
        self.assertEqual(comparison["unavailable_suites"], ["fixture"])
        self.assertEqual(comparison["observed_changed_path_matches"], {"fixture": ["src/sibling.rs"]})
        self.assertFalse(comparison["reuse"]["admissible"])

    def test_unavailable_paths_must_be_sorted_relative_unique_and_match_count(self):
        direct = {"unavailable_tracked_count": 2, "tracked_inputs": {"src/readable.rs": "a" * 64}}
        self.assertEqual(inputs.unavailable_input_paths(direct), [])  # Legacy count-only evidence.
        self.assertEqual(inputs.unavailable_input_paths(dict(
            direct, unavailable_tracked_paths=["src/a.rs", "src/b.rs"])), ["src/a.rs", "src/b.rs"])
        for paths in (None, ["src/a.rs"], ["src/b.rs", "src/a.rs"], ["src/a.rs", "src/a.rs"],
                      ["/home/example.rs", "src/a.rs"], ["C:/example.rs", "src/a.rs"],
                      ["../example.rs", "src/a.rs"], ["src/a.rs", "src/readable.rs"]):
            with self.subTest(paths=paths), self.assertRaisesRegex(ValueError, "unavailable compiler input"):
                inputs.unavailable_input_paths(dict(direct, unavailable_tracked_paths=paths))

    def test_literal_rustc_output_path_with_spaces_is_observed(self):
        self.source.write_text("pub fn ordinary() -> u32 { 42 }\n", encoding="utf-8")
        result = subprocess.run(
            ["rustc", "--crate-name", "ordinary", "--crate-type", "lib",
             "--emit", "dep-info=" + str(self.dependency), str(self.source)],
            cwd=self.root, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        observed = self.observe()
        direct = observed["suites"]["fixture"]["direct_inputs"]
        self.assertEqual(direct["status"], "observed", direct)
        self.assertEqual(direct["tracked_inputs"], {
            "src/source file.rs": hashlib.sha256(self.source.read_bytes()).hexdigest()})
        self.assertFalse(observed["required_check_authority"])
        self.assertFalse(observed["reuse"]["admissible"])
        self.dependency.write_text(
            str(self.dependency.with_name("other file.d")) + ": src/source\\ file.rs\n",
            encoding="utf-8")
        self.assertEqual(self.observe()["suites"]["fixture"]["direct_inputs"]["status"],
                         "unavailable")

    def test_rustc_backslash_hash_path_is_unavailable_not_rebound(self):
        # A literal backslash on POSIX is a directory separator on Windows.
        # In either case compile the real path, alongside the distinct alias
        # that an incorrect Make escape decoder could select.
        source_input = self.root / "src" / "a\\#b$$.txt"
        if os.name == "nt":
            source_input.parent.mkdir()
        alias = self.root / "src" / "a#b$$.txt"
        self.assertNotEqual(source_input, alias)
        source_input.write_text("native backslash path input", encoding="utf-8")
        alias.write_text("different alias input", encoding="utf-8")
        self.source.write_text(
            'pub const VALUE: &str = include_str!("a\\\\#b$$.txt");\n',
            encoding="utf-8")
        self.git("add", "src")
        result = subprocess.run(
            ["rustc", "--crate-name", "ordinary", "--crate-type", "lib",
             "--emit", "dep-info=" + str(self.dependency), str(self.source)],
            cwd=self.root, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        direct = self.observe()["suites"]["fixture"]["direct_inputs"]
        self.assertEqual(direct["status"], "unavailable", direct)
        self.assertEqual(direct["tracked_inputs"], {})

    def test_rustc_literal_paired_dollar_path(self):
        data = self.root / "src" / "cost$$.txt"
        data.write_text("ordinary compiler input", encoding="utf-8")
        self.source.write_text('pub const VALUE: &str = include_str!("cost$$.txt");\n',
                               encoding="utf-8")
        self.git("add", "src")
        result = subprocess.run(
            ["rustc", "--crate-name", "ordinary", "--crate-type", "lib",
             "--emit", "dep-info=" + str(self.dependency), str(self.source)],
            cwd=self.root, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        direct = self.observe()["suites"]["fixture"]["direct_inputs"]
        self.assertEqual(direct["status"], "observed")
        self.assertEqual(direct["tracked_inputs"], {
            "src/cost$$.txt": hashlib.sha256(data.read_bytes()).hexdigest(),
            "src/source file.rs": hashlib.sha256(self.source.read_bytes()).hexdigest()})

    def test_ordinary_parent_component_preserves_observed_source(self):
        (self.root / "src" / "nested").mkdir()
        self.dependency.write_text("target/fixture.d: src/nested/../source\\ file.rs\n",
                                   encoding="utf-8")
        direct = self.observe()["suites"]["fixture"]["direct_inputs"]
        self.assertEqual(direct["tracked_inputs"], {
            "src/source file.rs": hashlib.sha256(self.source.read_bytes()).hexdigest()})
        self.assertEqual(direct["unavailable_tracked_count"], 0)

    @unittest.skipIf(os.name == "nt", "POSIX symlink fixture; Windows junction handling is separate")
    def test_original_prerequisite_components_are_checked(self):
        (self.root / "src" / "nested").mkdir()
        alias = self.root / "src" / "alias"
        alias.symlink_to(self.root / "src" / "nested", target_is_directory=True)
        self.assertFalse(inputs.has_link_component(self.root, "src/nested/../source file.rs"))
        self.assertTrue(inputs.has_link_component(self.root, "src/alias/../source file.rs"))
        self.dependency.write_text("target/fixture.d: src/alias/../source\\ file.rs\n",
                                   encoding="utf-8")
        direct = self.observe()["suites"]["fixture"]["direct_inputs"]
        self.assertEqual(direct["tracked_inputs"], {})
        self.assertEqual(direct["unavailable_tracked_count"], 1)

    def test_missing_or_wrong_depinfo_does_not_prove_empty_inputs(self):
        self.dependency.write_text("another.d: src/source\\ file.rs\n", encoding="utf-8")
        row = self.observe()["suites"]["fixture"]
        self.assertEqual(row["direct_inputs"]["status"], "unavailable")
        self.dependency.unlink()
        row = self.observe()["suites"]["fixture"]
        self.assertEqual(row["direct_inputs"]["status"], "unavailable")
        before = self.observe()
        self.binary.write_bytes(b"changed executable with no dependency file")
        comparison = inputs.compare_direct_inputs(before, self.observe(), [])
        self.assertEqual(comparison["changed_binary_bytes"], ["fixture"])
        self.assertEqual(comparison["unavailable_suites"], ["fixture"])

    def test_preloaded_tracked_census_avoids_reenumerating_git_index(self):
        tracked = inputs.tracked_names(self.root)
        inventory = json.dumps(self.inventory()).encode()
        with mock.patch.object(inputs, "tracked_names", side_effect=AssertionError(
                "preloaded hosted census must avoid another git ls-files")):
            observed = inputs.observe(self.root, inventory, tracked=tracked)
        self.assertEqual(observed["suites"]["fixture"]["status"], "observed")
        self.assertEqual(observed["suites"]["fixture"]["direct_inputs"]["tracked_inputs"],
                         {"src/source file.rs": inputs.file_digest(self.source)})

    def test_rustc_make_word_subset(self):
        target, paths, count = inputs.dep_info_rule(
            "target/file\\ name.d: src/a.rs src/file\\ name.rs \\\n src/dollar$$.rs\n"
            "# env-dep:VAR=ignored\n")
        self.assertEqual(target, "target/file name.d")
        self.assertEqual(paths, ["src/a.rs", "src/file name.rs", "src/dollar$$.rs"])
        self.assertEqual(count, 1)
        for value in ("", "no-rule", "file.d: ", "file.d: $(VAR)", "a b: src/a.rs",
                      "file.d: src/a.rs: src/b.rs"):
            with self.subTest(value=value), self.assertRaises(ValueError):
                inputs.dep_info_rule(value)

    def test_ambiguous_rustc_backslash_does_not_alias_another_file(self):
        with self.assertRaisesRegex(ValueError, "unsupported dependency escape"):
            inputs.dep_info_rule(r"file.d: src/a\#b$$.txt")

    def test_unsupported_build_once_selection_is_not_accepted(self):
        for selection in (["--workspace"], ["--locked", "-p", "fixture", "-E", "all()"],
                          ["--locked", "-p", "fixture", "--partition", "slice:1/2"],
                          ["--locked", "-p", "a", "-p", "b"]):
            self.assertFalse(native.build_once_selection(selection))
        self.assertTrue(native.build_once_selection(["--locked", "--workspace"]))
        self.assertTrue(native.build_once_selection(["--locked", "-p", "fixture", "--lib"]))


if __name__ == "__main__":
    unittest.main()
