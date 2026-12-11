"""Positive-only dependency graph contracts."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest import mock

import ci_validation_impact as impact


class ImpactTests(unittest.TestCase):
    def test_reverse_closure_preserves_transitive_and_cyclic_consumers(self):
        edges = [("a", "b"), ("b", "c"), ("c", "a"), ("d", "a"), ("unrelated", "e")]
        self.assertEqual(impact.reverse_closure(["c"], edges), ["a", "b", "c", "d"])

    def test_relative_import_candidates_are_not_resolution_claims(self):
        tracked = {"packages/x/a.ts", "packages/x/a.js", "packages/x/a/index.ts",
                   "packages/y/b.ts", "packages/x/types.ts"}
        source = "packages/x/main.ts"
        self.assertEqual(impact.literal_candidates(source, "./a.ts", tracked), ["packages/x/a.ts"])
        self.assertEqual(impact.literal_candidates(source, "./a", tracked),
                         ["packages/x/a.js", "packages/x/a.ts", "packages/x/a/index.ts"])
        self.assertEqual(impact.literal_candidates(source, "../y/b.ts", tracked), ["packages/y/b.ts"])
        self.assertEqual(impact.literal_candidates(source, "@keld/api", tracked), [])
        self.assertEqual(impact.literal_candidates(source, "../../../outside.ts", tracked), [])

    def test_process_helper_filename_is_positive_text_evidence(self):
        tracked = {"packages/x/main.test.ts", "packages/x/role.ts", "packages/y/role.ts"}
        self.assertEqual(impact.filename_mentions("packages/x/main.test.ts",
                         'await runRole("role.ts");', tracked), ["packages/x/role.ts"])

    def test_bun_scanner_must_match_the_manifest_pin(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            manifest = "packages/@keld/a/package.json"
            path = root / manifest
            path.parent.mkdir(parents=True)
            path.write_text('{"packageManager":"bun@1.4.4"}', encoding="utf-8")
            with mock.patch.object(impact.subprocess, "check_output",
                                   return_value=json.dumps({"version": "1.4.4", "rows": {}}).encode()):
                self.assertEqual(impact.bun_graph(root, {manifest})["version"], "1.4.4")
            with mock.patch.object(impact.subprocess, "check_output",
                                   return_value=json.dumps({"version": "1.4.3", "rows": {}}).encode()):
                with self.assertRaisesRegex(ValueError, "differs from the package-manager pins"):
                    impact.bun_graph(root, {manifest})

    def test_report_passes_committed_files_not_ts_directories_to_scanner(self):
        clean = {name: value for name, value in os.environ.items()
                 if not name.upper().startswith("GIT_")}
        clean.update({"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"})
        environment = mock.patch.dict(os.environ, clean, clear=True)
        environment.start()
        self.addCleanup(environment.stop)
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary).resolve()
            src = root / "packages/@keld/demo"
            (src / "fixtures.ts").mkdir(parents=True)
            (src / "fixtures.ts/README.md").write_text("fixture", encoding="utf-8")
            (src / "entry.ts").write_text("export {};", encoding="utf-8")
            subprocess.run(["git", "init", "-q", "--template="], cwd=root, check=True)
            subprocess.run(["git", "config", "maintenance.auto", "false"], cwd=root, check=True)
            subprocess.run(["git", "add", "."], cwd=root, check=True)
            subprocess.run(["git", "-c", "user.name=fixture", "-c", "user.email=fixture@invalid",
                            "-c", "commit.gpgSign=false", "commit", "-qm", "fixture"], cwd=root, check=True)
            check_output = subprocess.check_output

            def observe(argv, **kwargs):
                if argv[:2] == ["cargo", "metadata"]:
                    return json.dumps({"workspace_root": str(root), "workspace_members": [],
                                       "packages": []}).encode()
                return check_output(argv, **kwargs)

            with mock.patch.object(subprocess, "check_output", side_effect=observe), \
                    mock.patch.object(impact, "bun_graph", return_value={}) as scan, \
                    mock.patch.object(impact.ci_inputs, "load", return_value={}):
                impact.report(root, {}, [])
            self.assertEqual(scan.call_args.args[1],
                             {"packages/@keld/demo/fixtures.ts/README.md", "packages/@keld/demo/entry.ts"})

    def test_missing_mention_read_keeps_imports_and_other_sources(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            base = "packages/@keld/demo/"
            unreadable, helper = base + "main.ts", base + "helper.ts"
            manifest = base + "package.json"
            (root / base).mkdir(parents=True)
            (root / manifest).write_text('{"packageManager":"bun@1.4.4"}', encoding="utf-8")
            (root / helper).write_text('startRole("main.ts")', encoding="utf-8")
            rows = {unreadable: {"status": "observed",
                                 "imports": [{"path": "./helper.ts", "kind": "import-statement"}]},
                    helper: {"status": "observed", "imports": []}}
            with mock.patch.object(subprocess, "check_output", return_value=json.dumps(
                    {"version": "1.4.4", "rows": rows}).encode()):
                graph = impact.bun_graph(root, {manifest, unreadable, helper})
            self.assertEqual(graph["unresolved"],
                             [{"source": unreadable, "reason": "filename-mentions-unavailable"}])
            self.assertIn({"consumer": unreadable, "input": helper, "kind": "import-statement",
                           "relation": "literal-relative-candidate"}, graph["edges"])
            self.assertIn({"consumer": helper, "input": unreadable, "kind": "text-mention",
                           "relation": "literal-filename-mention"}, graph["edges"])

    @unittest.skipUnless(shutil.which("bun"), "real Bun scanner requires Bun")
    def test_bun_scanner_contains_files_at_filesystem_root(self):
        scanner = Path(impact.__file__).with_name("ci_validation_bun_inputs.ts").resolve()
        with tempfile.TemporaryDirectory(prefix="keld-bun-containment-") as temporary:
            sandbox = Path(temporary).resolve()
            checkout = sandbox / "checkout"
            checkout.mkdir()
            source = checkout / "source.ts"
            source.write_text('import "./dependency";\n', encoding="utf-8")
            outside = sandbox / "checkout-outside.ts"
            outside.write_text("export const outside = 1;\n", encoding="utf-8")
            filesystem_root = Path(source.anchor)
            for root, name in ((checkout, source.name),
                               (filesystem_root, source.relative_to(filesystem_root).as_posix())):
                with self.subTest(root=root):
                    result = subprocess.run(
                        ["bun", str(scanner)], cwd=root, input=json.dumps([name]),
                        capture_output=True, text=True, timeout=30)
                    self.assertEqual(result.returncode, 0, result.stderr)
                    row = json.loads(result.stdout)["rows"][name]
                    self.assertEqual(row["status"], "observed")
                    self.assertIn({"path": "./dependency", "kind": "import-statement"}, row["imports"])
            for name in ("../" + outside.name, "."):
                with self.subTest(outside=name):
                    result = subprocess.run(
                        ["bun", str(scanner)], cwd=checkout, input=json.dumps([name]),
                        capture_output=True, text=True, timeout=30)
                    self.assertNotEqual(result.returncode, 0, result.stdout)
                    self.assertIn("source is outside checkout", result.stderr)
                    self.assertEqual(result.stdout, "")

    def test_native_observations_require_same_candidate_and_distinct_platform(self):
        identity = {"commit": "fixture"}
        evidence = {"job": {"candidate": identity, "platform": "macos-latest"},
                    "packages": {"a": {"receipt": {"outcomes": {"passed": [
                        {"binary_id": "a", "test_name": "ordinary"},
                        {"binary_id": "c", "test_name": "partial"}]}},
                        "build_inputs": {"suites": {
                            "a": {"status": "observed", "direct_inputs": {
                                "status": "observed", "tracked_inputs": {"src/lib.rs": "hash"},
                                "unavailable_tracked_count": 0}},
                            "b": {"status": "observed", "direct_inputs": {"status": "unavailable"}},
                            "c": {"status": "observed", "direct_inputs": {
                                "status": "observed", "tracked_inputs": {"src/lib.rs": "hash"},
                                "unavailable_tracked_count": 1}}
                        }}}}}
        log = mock.Mock()
        with mock.patch.object(impact.hosted, "logged_execution", return_value=evidence):
            observed, unavailable = impact.receipt_edges(identity, [log], {"src/lib.rs"})
            self.assertEqual([(row["binary_id"], row["inputs"], row["passed_cases"])
                              for row in observed],
                             [("a", ["src/lib.rs"], ["ordinary"]),
                              ("c", ["src/lib.rs"], ["partial"])])
            self.assertEqual([row["binary_id"] for row in unavailable], ["b", "c"])
            with self.assertRaisesRegex(ValueError, "duplicate native platform"):
                impact.receipt_edges(identity, [log, log], {"src/lib.rs"})
            with self.assertRaisesRegex(ValueError, "another candidate"):
                impact.receipt_edges({"commit": "other"}, [log], {"src/lib.rs"})
            with self.assertRaisesRegex(ValueError, "candidate tree"):
                impact.receipt_edges(identity, [log], set())

    def test_join_positive_readers_imports_and_native_identities(self):
        paths = ["crates/a/src/lib.rs", "packages/@keld/api/helper.ts"]
        dirs = {"a": "crates/a", "b": "crates/b", "c": "crates/c"}
        edges = [{"consumer": "b", "input": "a"}, {"consumer": "c", "input": "b"}]
        targets = [{"package": "a", "source": paths[0]}]
        bun = {"edges": [{"consumer": "packages/@keld/api/a.ts", "input": paths[1]},
                         {"consumer": "packages/@keld/api/a.test.ts", "input": "packages/@keld/api/a.ts"}]}
        native = [{"platform": "macos-latest", "package": "a", "binary_id": "a",
                   "inputs": [paths[0]], "passed_cases": ["ordinary"]}]
        contract = {"consumers": [{"owner": "registered source reader", "inputs": ["crates/*"],
                                    "outputs": ["input_rust"], "reader_set": "a"}],
                    "reader_sets": {"a": {"patterns": ["tools/*"]}}}
        report = impact.explain(paths, dirs, edges, targets, bun, native, contract)
        self.assertEqual(report["possible_cargo_consumers"], ["a", "b", "c"])
        self.assertEqual(report["possible_bun_test_files"], ["packages/@keld/api/a.test.ts"])
        self.assertEqual(report["observed_native_input_matches"][0]["passed_cases"], ["ordinary"])
        self.assertEqual(report["declared_reader_matches"][0]["paths"], [paths[0]])
        self.assertTrue(report["absence_is_not_independence"])

    @unittest.skipUnless(shutil.which("cargo"), "real Cargo metadata requires Cargo")
    def test_root_package_and_deepest_nested_member_own_changes(self):
        with tempfile.TemporaryDirectory(prefix="keld-root-package-") as temporary:
            root = Path(temporary).resolve()
            for directory, name, extra in (
                (root, "root-fixture",
                 '[workspace]\nmembers = ["nested", "nested/leaf"]\n'
                 '[dependencies]\nnested-fixture = {path = "nested"}\n'),
                (root / "nested", "nested-fixture",
                 '[dependencies]\nleaf-fixture = {path = "leaf"}\n'),
                (root / "nested/leaf", "leaf-fixture", ""),
            ):
                (directory / "src").mkdir(parents=True)
                (directory / "src/lib.rs").write_text("pub fn fixture() {}\n", encoding="utf-8")
                (directory / "Cargo.toml").write_text(
                    f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n' + extra,
                    encoding="utf-8")
            metadata = json.loads(subprocess.check_output(
                ["cargo", "metadata", "--offline", "--no-deps", "--format-version", "1"],
                cwd=root))
            directories, edges, targets = impact.cargo_graph(root, metadata)
            self.assertEqual(directories, {"root-fixture": ".", "nested-fixture": "nested",
                                          "leaf-fixture": "nested/leaf"})
            contract = {"consumers": [], "reader_sets": {}}
            for paths, owners, consumers in (
                (["src/lib.rs"], ["root-fixture"], ["root-fixture"]),
                (["nested/src/lib.rs"], ["nested-fixture"], ["nested-fixture", "root-fixture"]),
                (["nested/leaf/src/lib.rs"], ["leaf-fixture"],
                 ["leaf-fixture", "nested-fixture", "root-fixture"]),
                (["nested-other/src/lib.rs"], ["root-fixture"], ["root-fixture"]),
                (["src/lib.rs", "nested/leaf/src/lib.rs"], ["leaf-fixture", "root-fixture"],
                 ["leaf-fixture", "nested-fixture", "root-fixture"]),
            ):
                with self.subTest(paths=paths):
                    report = impact.explain(paths, directories, edges, targets, {"edges": []}, [], contract)
                    self.assertEqual(report["direct_package_owners"], owners)
                    self.assertEqual(report["possible_cargo_consumers"], consumers)
            without_root = {name: directory for name, directory in directories.items()
                            if name != "root-fixture"}
            report = impact.explain(["nested-other/src/lib.rs"], without_root, edges, targets,
                                    {"edges": []}, [], contract)
            self.assertEqual(report["direct_package_owners"], [])

    def test_declared_package_readers_preserve_source_and_documentation_relations(self):
        contract = impact.ci_inputs.load(Path(__file__).resolve().parent.parent)
        transport = "packages/@keld/kipc/src/transport.ts"
        document = "docs/specs/kel53-full-package-activation.md"
        unrelated = "unrelated.txt"
        report = impact.explain([transport, document, unrelated], {}, [], [], {"edges": []}, [], contract)
        self.assertEqual(report["declared_package_reader_matches"], [
            {"package": "keld-compat", "paths": [transport], "documentation_only": False},
            {"package": "keld-host", "paths": [transport], "documentation_only": False},
            {"package": "keld-runtime", "paths": [transport], "documentation_only": False},
            {"package": "keld-update", "paths": [document], "documentation_only": True},
        ])
        self.assertTrue(report["absence_is_not_independence"])
        control = impact.explain([unrelated], {}, [], [], {"edges": []}, [], contract)
        self.assertEqual(control["declared_package_reader_matches"], [])


if __name__ == "__main__":
    unittest.main()
