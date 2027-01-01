"""Exact lane selection on snapshots of the real repository."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import ci_inputs
from test_ci_local import BUN_SUITES, tracked_snapshot


class RouteTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.enterContext(patch.dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1"))
        for key in subprocess.check_output(["git", "rev-parse", "--local-env-vars"], text=True).splitlines():
            os.environ.pop(key, None)

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root, text=True).strip()

    def commit(self, files):
        for path,text in files.items():
            dest = self.root / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(text)
        self.git("add", ".")
        self.git("commit", "-qm", "change")
        return self.git("rev-parse", "HEAD")

    @unittest.skipUnless(os.name == "posix" and shutil.which("cargo") and shutil.which("jq"),
                         "real Cargo and Bash route requires Unix tooling")
    def test_verified_rust_reader_keeps_independent_scans_scoped(self):
        repo = Path(__file__).resolve().parents[1]
        snapshot = self.root / "reader-drift"
        tracked_snapshot(repo, snapshot)
        self.root = snapshot
        base = self.git("rev-parse", "HEAD")
        # This is the exact single changed path in merged PR #687.
        reader = "crates/keld-cli/tests/bun_echo.rs"
        source = (snapshot / reader).read_text(encoding="utf-8")
        current = self.commit({reader: source + "\n// independent scan control\n"})
        tested = self.git("commit-tree", current + "^{tree}", "-p", base, "-p", current, "-m", "preview")
        self.git("checkout", "-q", "--detach", tested)
        env = os.environ | {
            "KELD_CI_EVENT_NAME": "pull_request", "KELD_CI_BASE_SHA": base,
            "KELD_CI_HEAD_SHA": current, "GITHUB_SHA": tested,
            "GITHUB_OUTPUT": "",
        }
        output = subprocess.check_output(["bash", str(snapshot / "tools/ci_changes.sh"), "github"],
                                         cwd=snapshot, text=True, env=env)
        route = dict(line.split("=", 1) for line in output.splitlines())
        for gate in ("rust", "ts", "gui", "docs", "hygiene", "codeql_rust"):
            self.assertEqual(route[gate], "true", gate)
        self.assertEqual(len(route["packages"].split()), 12)
        self.assertCountEqual(json.loads(route["check_os"]), ["ubuntu-latest", "macos-latest", "windows-latest"])
        for gate in ("codeql_javascript_typescript", "codeql_actions", "mermaid", "workspace"):
            self.assertEqual(route[gate], "false", gate)

        # A merge sync carries a base-only Markdown change without making it
        # part of the feature delta or selecting unrelated scanners.
        self.git("checkout", "-q", "--detach", base)
        readme = (snapshot / "README.md").read_text(encoding="utf-8")
        advanced = self.commit({"README.md": readme + "\nbase-only change\n"})
        self.git("checkout", "-q", "--detach", current)
        self.git("merge", "-q", "--no-edit", "--no-ff", advanced)
        synced = self.git("rev-parse", "HEAD")
        tested = self.git("commit-tree", synced + "^{tree}", "-p", advanced, "-p", synced, "-m", "preview")
        self.git("checkout", "-q", "--detach", tested)
        env.update(KELD_CI_BASE_SHA=advanced, KELD_CI_HEAD_SHA=synced, GITHUB_SHA=tested)
        output = subprocess.check_output(["bash", str(snapshot / "tools/ci_changes.sh"), "github"],
                                         cwd=snapshot, text=True, env=env)
        route = dict(line.split("=", 1) for line in output.splitlines())
        for gate in ("codeql_javascript_typescript", "codeql_actions", "mermaid", "workspace"):
            self.assertEqual(route[gate], "false", ("merge sync", gate))
        self.assertEqual(len(route["packages"].split()), 12)
        env["KELD_CI_BASE_SHA"] = base

        # Keep all native and Bun tests fresh. A second regular Rust source
        # can sort before or after the reader without affecting independent scans.
        rust_only = {
            "source before reader": {"crates/keld-cli/src/main.rs": "// main\n"},
            "source after reader": {"crates/keld-ipc/src/codec.rs": "// codec\n"},
            "two readers": {"crates/keld-cli/tests/error_registry.rs": "// registry\n"},
        }
        cases = {
            "workspace suite": {"tools/test_workspace.py": "# changed workspace tests\n"},
            "workspace tool": {"tools/workspace.py": "# changed workspace tool\n"},
            "workspace dependency": {"tools/session_closeout.py": "# changed closeout checks\n"},
            "JS input": {"packages/@keld/api/src/index.ts": "// changed JS input\n"},
            "Core fallback": {"crates/keld-core/src/app_session/tests/handover_quit_deadline.rs": "// core\n"},
            "workflow": {".github/workflows/ci.yml": "# changed workflow\n"},
            "root config": {"Cargo.lock": "# changed lock\n"},
            "unknown path": {"unknown-input.bin": "unknown\n"},
            "new crate source": {"crates/keld-cli/tests/new-reader.rs": "// new\n"},
            "Markdown": {"docs/onboarding/README.md": "```mermaid\ninvalid\n```\n"},
        }
        dependency = '\nconst _CI_READER: &str = include_str!("../../../packages/@keld/api/src/index.ts");\n'
        self.git("checkout", "-q", "--detach", base)
        current = self.commit({reader: source + dependency})
        tested = self.git("commit-tree", current + "^{tree}", "-p", base, "-p", current, "-m", "preview")
        self.git("checkout", "-q", "--detach", tested)
        env.update(KELD_CI_HEAD_SHA=current, GITHUB_SHA=tested)
        output = subprocess.check_output(["bash", str(snapshot / "tools/ci_changes.sh"), "github"],
                                         cwd=snapshot, text=True, env=env)
        route = dict(line.split("=", 1) for line in output.splitlines())
        self.assertEqual(route["ts"], "true", "changed Rust reader keeps all Bun tests fresh")
        self.assertEqual(len(route["packages"].split()), 12)
        self.assertEqual(route["codeql_javascript_typescript"], "false")
        self.assertEqual(route["codeql_actions"], "false")
        self.assertEqual(route["mermaid"], "false")
        single_reader = route
        for label, extra in (rust_only | cases).items():
            with self.subTest(label=label):
                self.git("checkout", "-q", "--detach", base)
                current = self.commit({reader: source + dependency, **extra})
                tested = self.git("commit-tree", current + "^{tree}", "-p", base, "-p", current, "-m", "preview")
                self.git("checkout", "-q", "--detach", tested)
                env.update(KELD_CI_HEAD_SHA=current, GITHUB_SHA=tested)
                output = subprocess.check_output(["bash", str(snapshot / "tools/ci_changes.sh"), "github"],
                                                 cwd=snapshot, text=True, env=env)
                route = dict(line.split("=", 1) for line in output.splitlines())
                if label in rust_only:
                    self.assertEqual(route, single_reader)
                    continue
                for gate in ("rust", "ts", "gui", "docs", "hygiene", "workspace", "codeql_rust",
                             "codeql_javascript_typescript", "codeql_actions", "mermaid"):
                    self.assertEqual(route[gate], "true", (label, gate))

        self.git("checkout", "-q", "--detach", base)
        current = self.commit({reader: source + dependency})
        push = env | {"KELD_CI_EVENT_NAME": "push", "KELD_CI_BEFORE_SHA": base, "GITHUB_SHA": current}
        output = subprocess.check_output(["bash", str(snapshot / "tools/ci_changes.sh"), "github"],
                                         cwd=snapshot, text=True, env=push)
        route = dict(line.split("=", 1) for line in output.splitlines())
        for gate in ("codeql_rust", "codeql_javascript_typescript", "codeql_actions", "mermaid", "ts", "workspace"):
            self.assertEqual(route[gate], "true", ("push", gate))

        # A direct unverified Core input and new/deleted/symlink reader paths
        # never qualify as an existing regular reader edit.
        core = "crates/keld-core/src/app_session/tests/handover_quit_deadline.rs"
        self.git("checkout", "-q", "--detach", base)
        # Without a reviewed opt-in, even a single existing regular source
        # must keep the independent checks. The policy is unchanged in the PR.
        policy = ci_inputs.load(snapshot)
        owner = next(c for c in policy["consumers"] if core in c["inputs"])
        self.assertIs(owner.pop("preserve_independent_scans"), True)
        unverified = self.commit({"tools/ci-inputs.json": json.dumps(policy)})
        current = self.commit({core: "// direct unverified Core input\n"})
        tested = self.git("commit-tree", current + "^{tree}", "-p", unverified, "-p", current, "-m", "preview")
        self.git("checkout", "-q", "--detach", tested)
        env.update(KELD_CI_BASE_SHA=unverified, KELD_CI_HEAD_SHA=current, GITHUB_SHA=tested)
        output = subprocess.check_output(["bash", str(snapshot / "tools/ci_changes.sh"), "github"],
                                         cwd=snapshot, text=True, env=env)
        route = dict(line.split("=", 1) for line in output.splitlines())
        for gate in ("codeql_rust", "codeql_javascript_typescript", "codeql_actions", "mermaid", "ts", "workspace"):
            self.assertEqual(route[gate], "true", ("direct Core", gate))
        env["KELD_CI_BASE_SHA"] = base

        for label in ("deleted", "symlink", "materialized reader", "materialized companion"):
            with self.subTest(label=label):
                self.git("checkout", "-q", "--detach", base)
                path = reader
                if label == "materialized companion":
                    (snapshot / reader).write_text(source + dependency, encoding="utf-8")
                    path = "crates/keld-cli/tests/cli_kel29.rs"
                (snapshot / path).unlink()
                if label != "deleted":
                    (snapshot / path).symlink_to("error_registry.rs")
                self.git("-c", "core.symlinks=true", "add", "-u")
                self.git("commit", "-qm", label)
                current = self.git("rev-parse", "HEAD")
                tested = self.git("commit-tree", current + "^{tree}", "-p", base, "-p", current, "-m", "preview")
                self.git("checkout", "-q", "--detach", tested)
                if label.startswith("materialized"):
                    self.assertTrue(self.git("ls-tree", base, "--", path).startswith("100644 "))
                    self.assertTrue(self.git("ls-tree", "HEAD", "--", path).startswith("120000 "))
                    self.git("config", "core.symlinks", "false")
                    (snapshot / path).unlink()
                    self.git("checkout-index", "--", path)
                    self.assertTrue((snapshot / path).is_file())
                    self.assertFalse((snapshot / path).is_symlink())
                    self.assertEqual(self.git("status", "--porcelain"), "")
                env.update(KELD_CI_HEAD_SHA=current, GITHUB_SHA=tested)
                output = subprocess.check_output(["bash", str(snapshot / "tools/ci_changes.sh"), "github"],
                                                 cwd=snapshot, text=True, env=env)
                route = dict(line.split("=", 1) for line in output.splitlines())
                for gate in ("codeql_rust", "codeql_javascript_typescript", "codeql_actions", "mermaid", "ts", "workspace"):
                    self.assertEqual(route[gate], "true", (label, gate))

        # An unbound PR preview does not authorize any omission.
        env.update(KELD_CI_HEAD_SHA=current, GITHUB_SHA="0" * 40)
        output = subprocess.check_output(["bash", str(snapshot / "tools/ci_changes.sh"), "github"],
                                         cwd=snapshot, text=True, env=env)
        route = dict(line.split("=", 1) for line in output.splitlines())
        for gate in ("codeql_rust", "codeql_javascript_typescript", "codeql_actions", "mermaid", "ts", "workspace"):
            self.assertEqual(route[gate], "true", ("unknown preview", gate))

    @unittest.skipUnless(os.name == "posix" and shutil.which("cargo") and shutil.which("jq"),
                         "real Cargo and Bash route requires Unix tooling")
    def test_verified_rust_addition_keeps_independent_scans_scoped(self):
        root = Path(__file__).resolve().parents[1]
        snapshot = self.root / "source-addition"
        tracked_snapshot(root, snapshot)
        self.root = snapshot
        base = self.git("rev-parse", "HEAD")
        added = "crates/keld-wv/tests/verified_reader_addition.rs"
        companion = "crates/keld-wv/src/profile.rs"
        reader = "crates/keld-cli/tests/bun_echo.rs"
        core = "crates/keld-core/src/app_session/tests/handover_quit_deadline.rs"
        # This new source can introduce a cross-language runtime reader. Its
        # full Rust and Bun coverage is mandatory, even though the independent
        # Python workspace suite and unchanged language/doc scans are unaffected.
        new_source = (
            '#[test]\nfn reads_external_bun_input() {\n'
            '    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))\n'
            '        .join("../../packages/@keld/api/src/index.ts");\n'
            '    assert!(!std::fs::read(path).expect("Bun input").is_empty());\n}\n'
        )
        independent = ("workspace", "mermaid", "codeql_javascript_typescript", "codeql_actions")
        broad = ("rust", "rustfmt", "ts", "docs", "hygiene", "gui", "msrv", "deny",
                 "webkitgtk", "codeql_rust")
        metadata = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=snapshot))
        workspace_members = set(metadata["workspace_members"])
        all_packages = {package["name"] for package in metadata["packages"]
                        if package["id"] in workspace_members}
        self.assertEqual(len(all_packages), 12)

        def route(current, *, event="pull_request", bad_preview=False):
            tested = self.git("commit-tree", current + "^{tree}", "-p", base,
                              "-p", current, "-m", "preview") if event == "pull_request" else current
            self.git("checkout", "-q", "--detach", tested)
            env = os.environ | {
                "KELD_CI_EVENT_NAME": event, "KELD_CI_BASE_SHA": base,
                "KELD_CI_HEAD_SHA": current, "KELD_CI_BEFORE_SHA": base,
                "GITHUB_SHA": "0" * 40 if bad_preview else tested,
                "GITHUB_OUTPUT": "",
            }
            output = subprocess.check_output(["bash", "tools/ci_changes.sh", "github"],
                                             cwd=snapshot, text=True, env=env)
            return dict(line.split("=", 1) for line in output.splitlines())

        def assert_routes(output, independent_expected, **overrides):
            for gate in broad:
                self.assertEqual(output[gate], "true", gate)
            self.assertEqual(set(output["packages"].split()), all_packages)
            self.assertEqual(set(output["ubuntu_packages"].split()), all_packages)
            self.assertCountEqual(output["ts_packages"].split(), BUN_SUITES)
            self.assertCountEqual(json.loads(output["check_os"]),
                                  ["ubuntu-latest", "macos-latest", "windows-latest"])
            for gate in independent:
                self.assertEqual(output[gate], overrides.get(gate, independent_expected), gate)

        current = self.commit({added: new_source,
                               companion: (snapshot / companion).read_text() + "\n// addition control\n"})
        self.assertEqual(self.git("ls-tree", base, "--", added), "")
        self.assertTrue(self.git("ls-tree", current, "--", added).startswith("100644 blob "))
        metadata = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=snapshot))
        owner = next(package for package in metadata["packages"] if package["name"] == "keld-wv")
        self.assertIn(("verified_reader_addition", ("test",), snapshot / added),
                      [(target["name"], tuple(target["kind"]), Path(target["src_path"]))
                       for target in owner["targets"]])
        positive = current
        assert_routes(route(current), "false")
        assert_routes(route(positive, event="push"), "true")
        assert_routes(route(positive, bad_preview=True), "true")

        # Documentation inputs belong to the existing registry consumer. They
        # are still tested with every product reader and the actual docs lanes.
        registry_doc = "docs/engineering/keld-error-codes.md"
        security_doc = "docs/architecture/03-security.md"
        corpus = "llms-full.txt"
        # The updater's error-code provenance test reads the registry directly.
        # The generated corpus alone remains a Rust documentation input.
        for document in (registry_doc, corpus, security_doc):
            with self.subTest(document=document):
                self.git("checkout", "-q", "--detach", base)
                current = self.commit({document: (snapshot / document).read_text() + "\n# reader control\n"})
                selected = route(current)
                expected = "true" if document == registry_doc else "false"
                self.assertEqual(selected["ts"], expected)
                self.assertEqual(selected["local_typescript"], expected)
                self.assertCountEqual(selected["ts_packages"].split(),
                                      BUN_SUITES if document == registry_doc else [])
                if document == registry_doc:
                    self.assertIn("packages/@keld/electron-updater", selected["ts_packages"].split())
                packages = "keld-cli keld-guard" if document == security_doc else "keld-cli"
                self.assertEqual(selected["packages"], packages)
                self.assertEqual(json.loads(selected["check_os"]), ["windows-latest"])
                self.assertEqual(selected["rust_documentation_only"], "true")
                self.assertEqual(selected["docs"], "true")
                self.assertEqual(selected["workspace"], "false")
        # The manifest example is embedded by a Guard test. An actual Guard
        # library edit still requires reverse dependents and all native OSes.
        self.git("checkout", "-q", "--detach", base)
        guard = "crates/keld-guard/src/lib.rs"
        current = self.commit({security_doc: (snapshot / security_doc).read_text() + "\n# reader control\n",
                               guard: (snapshot / guard).read_text() + "\n// source control\n"})
        mixed = route(current)
        self.assertTrue({"keld-guard", "keld-host"} <= set(mixed["packages"].split()))
        self.assertCountEqual(json.loads(mixed["check_os"]), ["ubuntu-latest", "macos-latest", "windows-latest"])
        self.assertEqual(mixed["rust_documentation_only"], "false")
        self.git("checkout", "-q", "--detach", base)
        current = self.commit({
            added: new_source,
            registry_doc: (snapshot / registry_doc).read_text() + "\n# registry documentation edit\n",
            corpus: (snapshot / corpus).read_text() + "\n# generated corpus edit\n",
        })
        assert_routes(route(current), "false")
        assert_routes(route(current, event="push"), "true")
        assert_routes(route(current, bad_preview=True), "true")

        # A generated-corpus-only companion must still reach docs and hygiene,
        # where the live llms freshness check rejects stale generated bytes.
        self.git("checkout", "-q", "--detach", base)
        current = self.commit({added: new_source,
                               corpus: (snapshot / corpus).read_text() + "\n# generated edit\n"})
        assert_routes(route(current), "false")

        self.git("checkout", "-q", "--detach", base)
        diagram = "docs/architecture/01-overview.md"
        current = self.commit({
            added: new_source,
            diagram: (snapshot / diagram).read_text() + "\n```mermaid\nflowchart TD\nA-->B\n```\n",
        })
        assert_routes(route(current), "false", mermaid="true")

        self.git("checkout", "-q", "--detach", base)
        (snapshot / registry_doc).unlink()
        (snapshot / registry_doc).symlink_to("product-status.md")
        current = self.commit({added: new_source})
        self.assertTrue(self.git("ls-tree", current, "--", registry_doc).startswith("120000 blob "))
        assert_routes(route(current), "true")
        self.git("config", "core.symlinks", "false")
        (snapshot / registry_doc).unlink()
        self.git("checkout-index", "--", registry_doc)
        self.assertTrue((snapshot / registry_doc).is_file())
        self.assertFalse((snapshot / registry_doc).is_symlink())
        self.assertEqual(self.git("status", "--porcelain"), "")
        assert_routes(route(current), "true")
        (snapshot / registry_doc).unlink()
        (snapshot / registry_doc).symlink_to("product-status.md")
        self.git("config", "core.symlinks", "true")
        self.assertEqual(self.git("status", "--porcelain"), "")

        # A formerly missing documentation input lacks the existing-file proof.
        self.git("checkout", "-q", "--detach", base)
        (snapshot / registry_doc).unlink()
        original_base = base
        base = self.commit({})
        current = self.commit({added: new_source, registry_doc: "# new registry documentation\n"})
        assert_routes(route(current), "true")
        base = original_base

        self.git("checkout", "-q", "--detach", base)
        (snapshot / registry_doc).unlink()
        (snapshot / registry_doc).symlink_to("product-status.md")
        base = self.commit({})
        self.assertTrue(self.git("ls-tree", base, "--", registry_doc).startswith("120000 blob "))
        (snapshot / registry_doc).unlink()
        current = self.commit({added: new_source, registry_doc: "# replacement of prior symlink\n"})
        assert_routes(route(current), "true")
        base = original_base

        for label, additional in {
            "reader drift": {reader: (snapshot / reader).read_text() + "\n// reader drift\n"},
            "Core with addition": {core: "// Core fallback\n"},
            "Core with documented addition": {core: "// Core fallback\n", registry_doc: "# registry\n"},
            "reader with documented addition": {reader: "// reader drift\n", registry_doc: "# registry\n"},
            "actual JS input": {"packages/@keld/api/src/index.ts": "// JS input\n"},
            "root lock": {"Cargo.lock": "# root lock\n"},
            "Mermaid renderer input": {"tools/mermaid-render-config.json": "{}\n"},
            "Markdown": {"README.md": "```mermaid\ninvalid\n```\n"},
            "unknown path": {"unknown-input.bin": "unknown\n"},
            "unknown crate": {"crates/future-crate/new.rs": "// unknown owner\n"},
        }.items():
            with self.subTest(label=label):
                self.git("checkout", "-q", "--detach", base)
                current = self.commit({added: new_source, **additional})
                assert_routes(route(current), "true")

        self.git("checkout", "-q", "--detach", base)
        current = self.commit({"crates/not-a-workspace-crate/new.rs": new_source,
                               companion: (snapshot / companion).read_text() + "\n// known owner\n"})
        assert_routes(route(current), "true")

        self.git("checkout", "-q", "--detach", base)
        (snapshot / added).write_text(new_source, encoding="utf-8")
        output = subprocess.check_output(["bash", "tools/ci_changes.sh", "local"],
                                         cwd=snapshot, text=True,
                                         env=os.environ | {"KELD_CI_BASE_REF": base, "GITHUB_OUTPUT": ""})
        assert_routes(dict(line.split("=", 1) for line in output.splitlines()), "true")
        (snapshot / added).unlink()

        self.git("checkout", "-q", "--detach", base)
        (snapshot / companion).unlink()
        current = self.commit({added: new_source})
        assert_routes(route(current), "true")

        self.git("checkout", "-q", "--detach", base)
        (snapshot / added).symlink_to("wv_link.rs")
        self.git("-c", "core.symlinks=true", "add", added)
        self.git("commit", "-qm", "added symlink")
        current = self.git("rev-parse", "HEAD")
        self.assertTrue(self.git("ls-tree", current, "--", added).startswith("120000 blob "))
        assert_routes(route(current), "true")
        self.git("config", "core.symlinks", "false")
        (snapshot / added).unlink()
        self.git("checkout-index", "--", added)
        self.assertTrue((snapshot / added).is_file())
        self.assertFalse((snapshot / added).is_symlink())
        self.assertEqual(self.git("status", "--porcelain"), "")
        assert_routes(route(current), "true")

        (snapshot / added).unlink()
        (snapshot / added).symlink_to("wv_link.rs")
        self.git("config", "core.symlinks", "true")
        self.assertEqual(self.git("status", "--porcelain"), "")
        self.git("checkout", "-q", "--detach", base)
        (snapshot / companion).unlink()
        (snapshot / companion).symlink_to("identity.rs")
        self.git("add", companion)
        self.git("commit", "-qm", "base symlink")
        base = self.git("rev-parse", "HEAD")
        self.assertTrue(self.git("ls-tree", base, "--", companion).startswith("120000 blob "))
        (snapshot / companion).unlink()
        current = self.commit({added: new_source, companion: "// replacement of prior symlink\n"})
        assert_routes(route(current), "true")

    @unittest.skipUnless(os.name == "posix" and shutil.which("cargo") and shutil.which("jq"),
                         "real local and hosted routing requires Unix tooling")
    def test_bun_source_and_generator_inputs(self):
        snapshot = self.root / "bun-inputs"
        tracked_snapshot(Path(__file__).resolve().parents[1], snapshot)
        self.root = snapshot
        base = self.git("rev-parse", "HEAD")
        docs = "crates/keld-compat/fixtures/doc-snapshots/694f45852a0f1726cd23bfd379854de489cccb65/docs/api/"
        # The generator runs in hygiene and js-fmt-check. Its Rust inputs
        # also feed Bun tests. Only the JavaScript files are formatted.
        generators = ("crates/keld-native/src/menu.rs", "crates/keld-native/src/dialog.rs",
                      "crates/keld-ipc/src/window.rs", "crates/keld-ipc/src/compat_control.rs",
                      "crates/keld-ipc/src/lifecycle.rs")
        bundle = "crates/keld-wv/src/wkwebview/macos_preload_runtime.generated.js"
        readers = (bundle, "crates/keld-pack/src/macos/compile_main.mjs", "crates/keld-wv/tests/fixtures/drawio-original-preload.json", docs + "app.md")
        unrelated = ("crates/keld-ipc/src/codec.rs", docs + "dialog.md")
        env = os.environ | {"KELD_CI_BASE_REF": base, "KELD_CI_EVENT_NAME": "pull_request",
                            "KELD_CI_BASE_SHA": base, "GITHUB_OUTPUT": "",
                            "CARGO_NET_OFFLINE": "true"}
        for path in generators + readers + unrelated:
            self.git("checkout", "-q", "--detach", base)
            current = self.commit({path: (snapshot / path).read_text(encoding="utf-8") + "\n"})
            tested = self.git("commit-tree", current + "^{tree}", "-p", base, "-p", current, "-m", "preview")
            self.git("checkout", "-q", "--detach", tested)
            env.update(KELD_CI_HEAD_SHA=current, GITHUB_SHA=tested)
            for mode in ("local", "github"):
                with self.subTest(path=path, mode=mode):
                    result = subprocess.check_output(["bash", "tools/ci_changes.sh", mode],
                                                     cwd=snapshot, text=True, env=env)
                    route = dict(line.split("=", 1) for line in result.splitlines())
                    bun = "false" if path in unrelated else "true"
                    fmt = "true" if path in generators or path.endswith((".js", ".mjs")) else "false"
                    self.assertEqual((route["ts"], route["local_typescript"], route["hygiene"],
                                      route["local_js-fmt-check"]), (bun, bun, fmt, fmt))
                    self.assertCountEqual(route["ts_packages"].split(), [] if path in unrelated else BUN_SUITES)
                    self.assertEqual(route["workspace"], "false")

        # A manifest alone is insufficient. A nested fixture that gains a
        # real test is its own suite even though its outer package also runs.
        self.git("checkout", "-q", "--detach", base)
        nested = "packages/@keld/electron/fixtures"
        self.commit({"packages/@keld/no-tests/package.json": '{"name":"@keld/no-tests"}',
                     nested + "/probe.test.ts": 'import { test } from "bun:test";\n'})
        output = subprocess.check_output(["bash", "tools/ci_changes.sh", "local"], cwd=snapshot,
                                         text=True, env=os.environ | {"KELD_CI_BASE_REF": base, "GITHUB_OUTPUT": ""})
        route = dict(line.split("=", 1) for line in output.splitlines())
        self.assertCountEqual(route["ts_packages"].split(), (*BUN_SUITES, nested))

    def test_ordinary_reader_requires_active_registered_cases(self):
        policy = ci_inputs.load(Path(__file__).resolve().parents[1])
        readers = policy["registry_tests"]
        selected = [{"binary_id":"keld-cli::"+spec["target"]["name"], "test_name":case}
                    for spec in readers for case in spec["cases"]]
        ci_inputs.check_readers(readers, "keld-cli", "macos-latest", selected)
        for spec in readers:
            name = spec["cases"][0]
            siblings = [case for case in selected if case["test_name"] != name]
            siblings.append({"binary_id":"different", "test_name":name})
            with self.assertRaisesRegex(ValueError, "required reader"):
                ci_inputs.check_readers(readers, "keld-cli", "macos-latest", siblings)


if __name__ == "__main__":
    unittest.main()
