"""Ordinary compiler input observation and fresh preparation contracts."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

import ci_impact
import ci_validation_build_inputs as inputs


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

    def test_reuse_refuses_unbound_cargo_configuration(self):
        self.dependency.write_text("target/fixture.d: src/source\\ file.rs\n", encoding="utf-8")
        spec = {"package": "fixture", "path": "src/source file.rs"}
        cargo_home = self.root / "cargo-home"
        cargo_home.mkdir()
        env = {"ImageOS": "test", "ImageVersion": "1", "RUNNER_ARCH": "fixture",
               "CARGO_HOME": str(cargo_home)}
        observed = self.observe()
        with mock.patch.object(ci_impact, "git", return_value="base source"), \
                mock.patch.object(subprocess, "check_output", side_effect=["rustc", "graph"] * 3):
            self.assertRegex(ci_impact.native_key(
                self.root, env, spec, "macos-latest", "inventory", "version", observed), r"^[0-9a-f]{64}$")
            for config in (cargo_home / "config.toml", self.root / ".cargo" / "config"):
                with self.subTest(config=config):
                    config.parent.mkdir(exist_ok=True)
                    config.write_text("[env]\n", encoding="utf-8")
                    self.assertIsNone(ci_impact.native_key(
                        self.root, env, spec, "macos-latest", "inventory", "version", observed))
                    config.unlink()

    def test_cargo_configuration_discovery_fails_closed(self):
        checkout = self.root / "checkout"
        checkout.mkdir()
        env = {"CARGO_HOME": "cargo-home"}
        self.assertTrue(ci_impact.no_cargo_config(checkout, env))
        for config in (checkout / ".cargo" / "config.toml",
                       self.root / ".cargo" / "config",
                       checkout / "cargo-home" / "config.toml"):
            with self.subTest(config=config):
                config.parent.mkdir(exist_ok=True)
                config.write_text("[env]\n", encoding="utf-8")
                self.assertFalse(ci_impact.no_cargo_config(checkout, env))
                config.unlink()
        self.assertFalse(ci_impact.no_cargo_config(checkout, {}))
        self.assertFalse(ci_impact.no_cargo_config(checkout, {"HOME": "relative"}))
        with mock.patch.object(Path, "lstat", side_effect=PermissionError):
            self.assertFalse(ci_impact.no_cargo_config(checkout, env))

    def test_windows_reuse_refuses_unbound_runtime_libraries(self):
        self.dependency.write_text("target/fixture.d: src/source\\ file.rs\n", encoding="utf-8")
        spec = {"package": "fixture", "path": "src/source file.rs"}
        image = {"ImageOS": "test", "ImageVersion": "1", "RUNNER_ARCH": "fixture",
                 "CARGO_HOME": str(self.root / "cargo-home")}
        observed = self.observe()
        with mock.patch.object(ci_impact, "git", return_value="base source"), \
                mock.patch.object(subprocess, "check_output", side_effect=["rustc", "graph"]):
            self.assertRegex(ci_impact.native_key(
                self.root, image, spec, "macos-latest", "inventory", "version", observed), r"^[0-9a-f]{64}$")
            self.assertIsNone(ci_impact.native_key(
                self.root, image, spec, "windows-latest", "inventory", "version", observed))

    def test_reuse_refuses_library_search_overrides(self):
        self.dependency.write_text("target/fixture.d: src/source\\ file.rs\n", encoding="utf-8")
        spec = {"package": "fixture", "path": "src/source file.rs"}
        image = {"ImageOS": "test", "ImageVersion": "1", "RUNNER_ARCH": "fixture",
                 "CARGO_HOME": str(self.root / "cargo-home")}
        observed = self.observe()
        overrides = (("ubuntu-latest", "LD_LIBRARY_PATH"),
                     ("macos-latest", "DYLD_LIBRARY_PATH"),
                     ("macos-latest", "DYLD_FALLBACK_LIBRARY_PATH"),
                     ("macos-latest", "DYLD_FRAMEWORK_PATH"),
                     ("macos-latest", "DYLD_IMAGE_SUFFIX"))
        with mock.patch.object(ci_impact, "git", return_value="base source"), \
                mock.patch.object(subprocess, "check_output", side_effect=["rustc", "graph"] * 10):
            for platform, name in overrides:
                with self.subTest(platform=platform, setting=name):
                    self.assertIsNone(ci_impact.native_key(
                        self.root, image | {name: "/tmp/runtime-library"}, spec, platform,
                        "inventory", "version", observed))
                    self.assertRegex(ci_impact.native_key(
                        self.root, image | {name: ""}, spec, platform,
                        "inventory", "version", observed), r"^[0-9a-f]{64}$")

    def test_reuse_refuses_injected_runtime_libraries(self):
        self.dependency.write_text("target/fixture.d: src/source\\ file.rs\n", encoding="utf-8")
        spec = {"package": "fixture", "path": "src/source file.rs"}
        image = {"ImageOS": "test", "ImageVersion": "1", "RUNNER_ARCH": "fixture",
                 "CARGO_HOME": str(self.root / "cargo-home")}
        observed = self.observe()
        with mock.patch.object(ci_impact, "git", return_value="base source"), \
                mock.patch.object(subprocess, "check_output", side_effect=["rustc", "graph"] * 4):
            self.assertRegex(ci_impact.native_key(self.root, image, spec, "macos-latest",
                                                 "inventory", "version", observed), r"^[0-9a-f]{64}$")
            for platform, name in (("macos-latest", "DYLD_INSERT_LIBRARIES"),
                                   ("ubuntu-latest", "LD_PRELOAD"),
                                   ("ubuntu-latest", "LD_AUDIT")):
                with self.subTest(platform=platform, setting=name):
                    self.assertIsNone(ci_impact.native_key(
                        self.root, image | {name: "/tmp/runtime-library"}, spec, platform,
                        "inventory", "version", observed))
                    self.assertRegex(ci_impact.native_key(
                        self.root, image | {name: ""}, spec, platform,
                        "inventory", "version", observed), r"^[0-9a-f]{64}$")

    def test_reuse_key_requires_the_same_executable_and_compile_settings(self):
        self.dependency.write_text("target/fixture.d: src/source\\ file.rs\n", encoding="utf-8")
        spec = {"package": "fixture", "path": "src/source file.rs"}
        image = {"ImageOS": "test", "ImageVersion": "1", "RUNNER_ARCH": "fixture",
                 "CARGO_HOME": str(self.root / "cargo-home")}

        def key(observed, platform="ubuntu-latest", **settings):
            # Hold the merge parents, toolchain and feature graph constant.
            with mock.patch.object(ci_impact, "git", return_value="base source"), \
                    mock.patch.object(subprocess, "check_output", side_effect=["rustc", "graph"]):
                return ci_impact.native_key(self.root, image | settings, spec, platform,
                                            "inventory", "version", observed)

        observed = self.observe()
        original = key(observed)
        self.assertRegex(original, r"^[0-9a-f]{64}$")
        self.assertEqual(key(self.observe()), original)
        self.assertEqual(key(observed, CARGO_REGISTRY_TOKEN="unrelated",
                             CARGO_REGISTRIES_EXAMPLE_TOKEN="also unrelated"), original)
        for platform, name in (("ubuntu-latest", "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER"),
                               ("macos-latest", "CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER")):
            with self.subTest(setting=name):
                self.assertIsNone(key(observed, platform, **{name: "runner"}))
                for settings in ({}, {name: ""}, {name + "_ARGS": "args"}, {"OTHER_" + name: "runner"}):
                    self.assertRegex(key(observed, platform, **settings), r"^[0-9a-f]{64}$")
        for name, value in (("CARGO_ENCODED_RUSTFLAGS", "--cfg\x1ffeature"),
                            ("CARGO_ENCODED_RUSTDOCFLAGS", "--cfg\x1fdocs"),
                            ("CARGO_BUILD_RUSTFLAGS", "--cfg feature"),
                            ("CARGO_BUILD_TARGET", "x86_64-unknown-linux-gnu"),
                            ("CARGO_BUILD_RUSTC", "other-rustc"),
                            ("CARGO_BUILD_RUSTC_WRAPPER", "wrapper"),
                            ("CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER", ""),
                            ("CARGO_BUILD_INCREMENTAL", "false"),
                            ("CARGO_INCREMENTAL", "1")):
            with self.subTest(setting=name):
                changed = key(observed, **{name: value})
                self.assertRegex(changed, r"^[0-9a-f]{64}$")
                self.assertNotEqual(changed, original)
        windows = key(observed, "windows-latest")
        self.assertIsNone(windows)
        self.assertEqual(key(observed, "windows-latest", LINK_TOKEN="unrelated"), windows)
        for name in ("LINK", "_LINK_"):
            for value in ("", "/NOLOGO"):
                with self.subTest(setting=name, value=value):
                    changed = key(observed, "windows-latest", **{name: value})
                    self.assertIsNone(changed)
        for platform, name in (("ubuntu-latest", "GLIBC_TUNABLES"),
                               ("windows-latest", "PATH"),
                               ("windows-latest", "Path"),
                               ("windows-latest", "PATHEXT"),
                               ("windows-latest", "SYSTEMROOT"),
                               ("windows-latest", "SystemRoot"),
                               ("windows-latest", "WINDIR")):
            with self.subTest(platform=platform, setting=name):
                baseline = key(observed, platform)
                first = key(observed, platform, **{name: "first"})
                second = key(observed, platform, **{name: "second"})
                if platform == "windows-latest":
                    self.assertIsNone(baseline)
                    self.assertIsNone(first)
                    self.assertIsNone(second)
                    continue
                self.assertRegex(first, r"^[0-9a-f]{64}$")
                self.assertRegex(second, r"^[0-9a-f]{64}$")
                self.assertNotEqual(baseline, first)
                self.assertNotEqual(first, second)
        binary = bytearray(self.binary.read_bytes())
        binary[-1] ^= 1
        self.binary.write_bytes(binary)
        other = self.observe()
        suite = observed["suites"]["fixture"]
        self.assertEqual(other["suites"]["fixture"]["binary_bytes"], suite["binary_bytes"])
        self.assertEqual(other["suites"]["fixture"]["direct_inputs"], suite["direct_inputs"])
        with self.subTest(change="executable bytes only"):
            changed = key(other)
            self.assertRegex(changed, r"^[0-9a-f]{64}$")
            self.assertNotEqual(changed, original)
        self.binary.unlink()
        self.assertIsNone(key(self.observe()))
        self.assertIsNone(key(None))
        self.assertIsNone(key({"schema": inputs.SCHEMA}))
        self.assertIsNone(key(observed | {"schema": "unsupported"}))
        for suites in (None, {}, {"fixture": None}, {"fixture": {}}, {"fixture": suite, "extra": suite}):
            with self.subTest(suites=suites):
                self.assertIsNone(key(observed | {"suites": suites}))
        direct = suite["direct_inputs"]
        for invalid in (None, {}, direct | {"tracked_inputs": {spec["path"]: ""}},
                        direct | {"external_input_count": False}, {"status": "unavailable", "tracked_inputs": {}}):
            with self.subTest(direct=invalid), mock.patch.dict(suite, direct_inputs=invalid):
                self.assertIsNone(key(observed))
        for invalid in (None, 0, "", "a" * 63, "b" * 65, "G" * 64):
            with self.subTest(digest=invalid), mock.patch.dict(suite, binary_sha256=invalid):
                self.assertIsNone(key(observed))
        del suite["binary_sha256"]
        self.assertIsNone(key(observed))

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

    @unittest.skipIf(os.name == "nt", "a POSIX Git-relative C: directory is not a Windows drive")
    def test_posix_drive_spelling_round_trips_unavailable_tracked_identity(self):
        directory = self.root / "C:"
        directory.mkdir()
        source = directory / "input.txt"
        source.write_text("tracked on POSIX", encoding="utf-8")
        self.git("add", "C:/input.txt")
        source.unlink()
        self.dependency.write_text(
            "target/fixture.d: src/source\\ file.rs C:/input.txt\n", encoding="utf-8")
        direct = self.observe()["suites"]["fixture"]["direct_inputs"]
        self.assertEqual(direct["status"], "observed", direct)
        self.assertEqual(direct["unavailable_tracked_paths"], ["C:/input.txt"])
        self.assertEqual(inputs.unavailable_input_paths(direct), ["C:/input.txt"])
        self.assertEqual(direct["unavailable_tracked_count"], 1)

    def test_rustc_whitespace_dependency_cannot_rebind_tracked_decoys(self):
        # rustc emits these raw bytes; neither the Make-word separators nor
        # the physical rule boundary distinguish the real name from decoys.
        (self.root / "src" / "a").write_text("wrong source decoy", encoding="utf-8")
        (self.root / "b.txt").write_text("wrong root decoy", encoding="utf-8")
        for whitespace in ("\u00a0", "\t", "\n"):
            if os.name == "nt" and whitespace != "\u00a0":
                continue  # Windows does not permit these control bytes in names.
            with self.subTest(whitespace=repr(whitespace)):
                filename = "a" + whitespace + "b.txt"
                (self.root / "src" / filename).write_text(
                    "real compiler input", encoding="utf-8")
                self.source.write_text(
                    "pub const VALUE: &str = include_str!("
                    + json.dumps(filename, ensure_ascii=False) + ");\n", encoding="utf-8")
                self.git("add", "-A")
                result = subprocess.run(
                    ["rustc", "--crate-name", "ordinary", "--crate-type", "lib",
                     "--emit", "dep-info=" + str(self.dependency), str(self.source)],
                    cwd=self.root, capture_output=True, text=True)
                self.assertEqual(result.returncode, 0, result.stderr)
                direct = self.observe()["suites"]["fixture"]["direct_inputs"]
                self.assertEqual(direct["status"], "unavailable", direct)
                self.assertEqual(direct["tracked_inputs"], {})

    def test_case_alias_needs_verified_tracked_identity(self):
        canonical = self.root / "src" / "CamelCase.txt"
        canonical.write_text("the Git-tracked source", encoding="utf-8")
        alias = self.root / "src" / "camelcase.txt"
        if not alias.exists() or not canonical.samefile(alias):
            self.skipTest("fixture needs a case-insensitive filesystem")
        self.source.write_text(
            'pub const VALUE: &str = include_str!("camelcase.txt");\n', encoding="utf-8")
        self.git("add", "src")
        result = subprocess.run(
            ["rustc", "--crate-name", "ordinary", "--crate-type", "lib",
             "--emit", "dep-info=" + str(self.dependency), str(self.source)],
            cwd=self.root, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        direct = self.observe()["suites"]["fixture"]["direct_inputs"]
        self.assertEqual(direct["status"], "observed", direct)
        self.assertEqual(direct["tracked_inputs"], {
            "src/CamelCase.txt": hashlib.sha256(canonical.read_bytes()).hexdigest(),
            "src/source file.rs": hashlib.sha256(self.source.read_bytes()).hexdigest()})
        # A matching spelling alone cannot authorize the canonical identity.
        with mock.patch.object(Path, "samefile", side_effect=OSError("identity unavailable")):
            uncertain = self.observe()["suites"]["fixture"]["direct_inputs"]
        self.assertNotIn("src/CamelCase.txt", uncertain["tracked_inputs"])
        self.assertEqual(uncertain["unavailable_tracked_paths"], ["src/CamelCase.txt"])

    def compile_absolute_inputs(self, *paths):
        self.source.write_text("\n".join(
            "pub const VALUE_" + str(index) + ": &str = include_str!("
            + json.dumps(str(path), ensure_ascii=False) + ");"
            for index, path in enumerate(paths)) + "\n", encoding="utf-8")
        result = subprocess.run(
            ["rustc", "--crate-name", "ordinary", "--crate-type", "lib",
             "--emit", "dep-info=" + str(self.dependency), str(self.source)],
            cwd=self.root, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        _, emitted, _ = inputs.dep_info_rule(self.dependency.read_text(encoding="utf-8"),
                                             literal_target=str(self.dependency))
        for path in paths:
            self.assertIn(str(path), emitted)
        return self.observe()["suites"]["fixture"]["direct_inputs"]

    def test_absolute_checkout_root_alias_needs_verified_identity(self):
        alias_root = self.root.with_name(self.root.name.swapcase())
        if not alias_root.exists() or not alias_root.samefile(self.root):
            self.skipTest("fixture needs a case-insensitive filesystem")
        data = self.root / "src" / "CamelCase.txt"
        data.write_text("tracked root and suffix alias", encoding="utf-8")
        canonical = self.root / "src" / "canonical.txt"
        canonical.write_text("ordinary tracked control", encoding="utf-8")
        self.git("add", "src")
        with tempfile.TemporaryDirectory(prefix=self.root.name + "-external-",
                                         dir=self.root.parent) as directory:
            outside = Path(directory) / "external.txt"
            outside.write_text("truly external control", encoding="utf-8")
            alias = alias_root / "src" / "camelcase.txt"
            self.assertTrue(alias.samefile(data))
            direct = self.compile_absolute_inputs(alias, canonical, outside)
            self.assertEqual(direct["status"], "observed", direct)
            self.assertEqual(direct["tracked_inputs"], {
                "src/CamelCase.txt": inputs.file_digest(data),
                "src/canonical.txt": inputs.file_digest(canonical),
                "src/source file.rs": inputs.file_digest(self.source)})
            self.assertEqual(direct["external_input_count"], 1)
            self.assertEqual(direct["untracked_input_count"], 0)
            self.assertEqual(direct["unavailable_tracked_count"], 0)
            # A failed root identity observation must not become a claimed
            # external input or a digest of the canonical checkout file.
            with mock.patch.object(Path, "samefile", side_effect=OSError("identity unavailable")):
                uncertain = self.observe()["suites"]["fixture"]["direct_inputs"]
            self.assertEqual(uncertain["status"], "unavailable", uncertain)
            self.assertEqual(uncertain["tracked_inputs"], {})

    @unittest.skipUnless(os.name == "posix", "POSIX double-slash anchor")
    def test_absolute_checkout_root_double_slash_needs_verified_identity(self):
        data = self.root / "src" / "canonical.txt"
        data.write_text("tracked absolute compiler input", encoding="utf-8")
        self.git("add", "src")
        alias = Path("/" + str(data))
        if not alias.exists() or not alias.samefile(data):
            self.skipTest("fixture needs // and / to address the same file")
        with tempfile.TemporaryDirectory(prefix=self.root.name + "-external-",
                                         dir=self.root.parent) as directory:
            outside = Path(directory) / "external.txt"
            outside.write_text("truly external control", encoding="utf-8")
            outside_alias = Path("/" + str(outside))
            self.assertTrue(outside_alias.samefile(outside))
            for spelling in (data, alias):
                with self.subTest(spelling=str(spelling)):
                    direct = self.compile_absolute_inputs(spelling, outside_alias)
                    self.assertEqual(direct["status"], "observed", direct)
                    self.assertEqual(direct["tracked_inputs"], {
                        "src/canonical.txt": inputs.file_digest(data),
                        "src/source file.rs": inputs.file_digest(self.source)})
                    self.assertEqual(direct["external_input_count"], 1)
                    self.assertEqual(direct["untracked_input_count"], 0)
                    self.assertEqual(direct["unavailable_tracked_paths"], [])
            with mock.patch.object(Path, "samefile", side_effect=OSError("identity unavailable")):
                uncertain = self.observe()["suites"]["fixture"]["direct_inputs"]
            self.assertEqual(uncertain["status"], "unavailable", uncertain)
            self.assertEqual(uncertain["tracked_inputs"], {})

    @unittest.skipUnless(os.name == "posix", "POSIX double-slash anchor and symlink")
    def test_absolute_checkout_root_double_slash_refuses_original_link(self):
        data = self.root / "src" / "canonical.txt"
        data.write_text("tracked compiler input through link", encoding="utf-8")
        self.git("add", "src")
        nested = self.root / "src" / "nested"
        nested.mkdir()
        link = self.root / "src" / "link"
        link.symlink_to(nested, target_is_directory=True)
        alias = Path("/" + str(link / ".." / data.name))
        if not alias.exists() or not alias.samefile(data):
            self.skipTest("fixture needs // and / to address the same file")
        direct = self.compile_absolute_inputs(alias)
        self.assertEqual(direct["status"], "observed", direct)
        self.assertEqual(direct["tracked_inputs"], {
            "src/source file.rs": inputs.file_digest(self.source)})
        self.assertEqual(direct["external_input_count"], 0)
        self.assertEqual(direct["untracked_input_count"], 0)
        self.assertEqual(direct["unavailable_tracked_paths"], ["src/canonical.txt"])

    def test_absolute_checkout_root_case_distinct_is_not_rebound(self):
        alias_root = self.root.with_name(self.root.name.swapcase())
        if alias_root.exists():
            self.skipTest("fixture needs distinct case spellings on a case-sensitive filesystem")
        with tempfile.TemporaryDirectory(dir=self.root.parent) as scratch:
            # A separate disposable nested checkout with a predictable root
            # name avoids creating any sibling of the test-owned directory.
            parent = Path(scratch).resolve()
            root = parent / "Checkout"
            other = parent / "CHECKOUT"
            root.mkdir()
            other.mkdir()
            self.assertFalse(root.samefile(other))
            (root / "same.txt").write_text("tracked bytes", encoding="utf-8")
            (other / "same.txt").write_text("distinct bytes", encoding="utf-8")
            source = root / "lib.rs"
            source.write_text("pub const VALUE: &str = include_str!("
                              + json.dumps(str(other / "same.txt"), ensure_ascii=False) + ");\n", encoding="utf-8")
            dependency = root / "fixture.d"
            result = subprocess.run(
                ["rustc", "--crate-name", "ordinary", "--crate-type", "lib",
                 "--emit", "dep-info=" + str(dependency), str(source)],
                cwd=root, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            _, emitted, _ = inputs.dep_info_rule(dependency.read_text(encoding="utf-8"),
                                                 literal_target=str(dependency))
            self.assertIn(str(other / "same.txt"), emitted)
            direct = inputs.direct_inputs(root, dependency, {"same.txt", "lib.rs"})
            self.assertEqual(direct["status"], "unavailable", direct)
            self.assertEqual(direct["tracked_inputs"], {})

    @unittest.skipIf(os.name == "nt", "POSIX symlink fixture; Windows junction handling is separate")
    def test_absolute_checkout_root_alias_with_link_is_refused(self):
        with tempfile.TemporaryDirectory(dir=self.root.parent) as scratch:
            parent = Path(scratch).resolve()
            root = parent / "Checkout"
            root.mkdir()
            alias = parent / "CHECKOUT"
            if alias.exists():
                # On a case-insensitive volume, hide a link behind a parent
                # component before the differently spelled checkout root.
                nested = parent / "nested"
                nested.mkdir()
                link = parent / "link"
                link.symlink_to(nested, target_is_directory=True)
                alias = link / ".." / "CHECKOUT"
            else:
                alias.symlink_to(root, target_is_directory=True)
            tracked = root / "same.txt"
            tracked.write_text("tracked bytes through link", encoding="utf-8")
            self.assertTrue((alias / "same.txt").samefile(tracked))
            source = root / "lib.rs"
            source.write_text("pub const VALUE: &str = include_str!("
                              + json.dumps(str(alias / "same.txt"), ensure_ascii=False) + ");\n", encoding="utf-8")
            dependency = root / "fixture.d"
            result = subprocess.run(
                ["rustc", "--crate-name", "ordinary", "--crate-type", "lib",
                 "--emit", "dep-info=" + str(dependency), str(source)],
                cwd=root, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            _, emitted, _ = inputs.dep_info_rule(dependency.read_text(encoding="utf-8"),
                                                 literal_target=str(dependency))
            self.assertIn(str(alias / "same.txt"), emitted)
            direct = inputs.direct_inputs(root, dependency, {"same.txt", "lib.rs"})
            self.assertNotIn("same.txt", direct["tracked_inputs"])
            if direct["status"] == "observed":
                self.assertEqual(direct["unavailable_tracked_paths"], ["same.txt"])
            else:
                self.assertEqual(direct["status"], "unavailable", direct)

    def test_unicode_normalization_alias_needs_verified_tracked_identity(self):
        canonical_name, alias_name = "\u00e9.txt", "e\u0301.txt"
        canonical = self.root / "src" / canonical_name
        alias = self.root / "src" / alias_name
        canonical.write_text("tracked Unicode input", encoding="utf-8")
        self.git("config", "core.precomposeunicode", "true")
        self.git("add", "src/" + canonical_name)
        self.assertIn("src/" + canonical_name, inputs.tracked_names(self.root))
        if not alias.exists():
            alias.write_text("distinct untracked input", encoding="utf-8")
        same = canonical.samefile(alias)
        self.source.write_text(
            'pub const VALUE: &str = include_str!("' + alias_name + '");\n', encoding="utf-8")
        result = subprocess.run(
            ["rustc", "--crate-name", "ordinary", "--crate-type", "lib",
             "--emit", "dep-info=" + str(self.dependency), str(self.source)],
            cwd=self.root, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(alias_name, self.dependency.read_text(encoding="utf-8"))
        direct = self.observe()["suites"]["fixture"]["direct_inputs"]
        identity = "src/" + canonical_name
        self.assertEqual(direct["status"], "observed", direct)
        if same:
            self.assertEqual(direct["tracked_inputs"][identity], inputs.file_digest(canonical))
            self.assertEqual(direct["unavailable_tracked_count"], 0)
        else:
            self.assertNotIn(identity, direct["tracked_inputs"])
            self.assertEqual(direct["unavailable_tracked_paths"], [identity])
        self.assertEqual(direct["untracked_input_count"], 0)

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

    def test_real_rustc_link_and_dep_info_duplicate_output_rules(self):
        self.source.write_text("fn main() {}\n", encoding="utf-8")
        result = subprocess.run(
            ["rustc", "--crate-name", "ordinary", "--emit=dep-info,link",
             str(self.source), "-o", str(self.binary)],
            cwd=self.root, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        emitted = self.dependency.read_text(encoding="utf-8")
        # Some rustc versions write absolute input paths; extract from the
        # actual first rule rather than predicting the emitted source spelling.
        self.assertIn("\n\n", emitted)
        first_line, remainder = emitted.split("\n\n", 1)
        self.assertTrue(first_line.startswith(str(self.dependency) + ": "), emitted)
        native_input = first_line.removeprefix(str(self.dependency) + ": ")
        expected_second = str(self.binary) + ": " + native_input
        self.assertIn(expected_second + "\n", remainder)
        direct = self.observe()["suites"]["fixture"]["direct_inputs"]
        self.assertEqual(direct["status"], "observed", direct)
        self.assertEqual(direct["tracked_inputs"], {
            "src/source file.rs": hashlib.sha256(self.source.read_bytes()).hexdigest()})
        self.assertFalse(self.observe()["reuse"]["admissible"])

        # The same file list is required for every emitted output rule.
        self.dependency.write_text(
            emitted.replace(expected_second, str(self.binary) + ": other.rs", 1),
            encoding="utf-8")
        self.assertEqual(
            self.observe()["suites"]["fixture"]["direct_inputs"]["status"], "unavailable")

        self.dependency.write_text(
            emitted.replace(expected_second, str(self.binary) + "-alias: " + native_input, 1),
            encoding="utf-8")
        self.assertEqual(
            self.observe()["suites"]["fixture"]["direct_inputs"]["status"], "unavailable")

        # Even matching output rules cannot excuse an incomplete phony census.
        self.dependency.write_text(
            emitted.replace("\n\n" + native_input + ":\n", "\n\nother.rs:\n", 1),
            encoding="utf-8")
        self.assertEqual(
            self.observe()["suites"]["fixture"]["direct_inputs"]["status"], "unavailable")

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


class PureBuildInputTests(unittest.TestCase):
    def test_checkout_location_overrides_are_refused_before_git(self):
        for name in ("GIT_DIR", "GIT_COMMON_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY"):
            with (self.subTest(name=name), mock.patch.dict(os.environ, {name: "fixture"}, clear=True),
                  mock.patch.object(subprocess, "check_output") as git):
                with self.assertRaisesRegex(ValueError, "unset " + name):
                    inputs.tracked_names(Path("."))
                git.assert_not_called()

    def test_checkout_census_allows_normal_git_configuration(self):
        with (mock.patch.dict(os.environ, {"GIT_CONFIG_GLOBAL": os.devnull}, clear=True),
              mock.patch.object(subprocess, "check_output", return_value=b"src/input.rs\0") as git):
            self.assertEqual(inputs.tracked_names(Path(".")), {"src/input.rs"})
        git.assert_called_once_with(["git", "ls-files", "--cached", "-z"], cwd=Path("."))

    def test_unavailable_paths_must_be_sorted_relative_unique_and_match_count(self):
        direct = {"unavailable_tracked_count": 2, "tracked_inputs": {"src/readable.rs": "a" * 64}}
        self.assertEqual(inputs.unavailable_input_paths(direct), [])  # Legacy count-only evidence.
        self.assertEqual(inputs.unavailable_input_paths(dict(
            direct, unavailable_tracked_paths=["src/a.rs", "src/b.rs"])), ["src/a.rs", "src/b.rs"])
        for paths in (None, ["src/a.rs"], ["src/b.rs", "src/a.rs"], ["src/a.rs", "src/a.rs"],
                      ["/home/example.rs", "src/a.rs"],
                      ["../example.rs", "src/a.rs"], ["src/a.rs", "src/readable.rs"]):
            with self.subTest(paths=paths), self.assertRaisesRegex(ValueError, "unavailable compiler input"):
                inputs.unavailable_input_paths(dict(direct, unavailable_tracked_paths=paths))
        # These are serialized Git-relative POSIX names, not native file opens;
        # the same receipt must be readable on Windows as on POSIX.
        self.assertEqual(inputs.unavailable_input_paths(dict(
            direct, unavailable_tracked_paths=["C:/example.rs", "src/a.rs"])),
            ["C:/example.rs", "src/a.rs"])
        with mock.patch.object(inputs.os, "name", "nt"):
            self.assertEqual(inputs.unavailable_input_paths(dict(
                direct, unavailable_tracked_paths=["C:/example.rs", "src/a.rs"])),
                ["C:/example.rs", "src/a.rs"])

    def test_multiline_dependency_rule_joins_every_continuation(self):
        names = [f"src/part_{i}.rs" for i in range(64)]
        continued = ("\\" + "\n").join(names)
        self.assertEqual(inputs.dep_info_rule("target.d: " + continued), ("target.d", names, 0))
        with self.assertRaisesRegex(ValueError, "incomplete dependency continuation"):
            inputs.dep_info_rule("target.d: " + continued + "\\")

    def test_unavailable_paths_reject_non_mapping_tracked_inputs(self):
        valid = {"unavailable_tracked_count": 1,
                 "unavailable_tracked_paths": ["src/a.rs"],
                 "tracked_inputs": {"src/readable.rs": "a" * 64}}
        self.assertEqual(inputs.unavailable_input_paths(valid), ["src/a.rs"])
        for malformed in (None, [], "src/readable.rs", 42, {"src/readable.rs": 1, 3: "bad"}):
            with self.subTest(malformed=malformed), self.assertRaisesRegex(
                    ValueError, "tracked compiler input mapping"):
                inputs.unavailable_input_paths(dict(valid, tracked_inputs=malformed))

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

if __name__ == "__main__":
    unittest.main()
