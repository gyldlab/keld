"""Opt-in native qualification on an isolated, dependency-free Rust fixture.

Run on the real OS with the pinned Nextest installed. This is not product
acceptance, an execution omission rule, or a reusable result receipt.
"""

import contextlib
import hashlib
import io
import json
import os
from pathlib import Path
import signal
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

import ci_validation_receipt as receipt_tools
import ci_validation_run as native_runner
import ci_validation_plan as planner


WRAPPER = Path(__file__).with_name("ci_validation_run.py").resolve()
OBSERVER = Path(__file__).with_name("ci_validation_observe.py").resolve()
EXECUTOR = Path(__file__).with_name("ci_validation_execute.py").resolve()
EXPECTED = {"alpha", "beta", "gamma", "delta", "epsilon", "zeta"}
RUST_SOURCE = """
#[cfg(test)]
mod tests {
    #[test]
    fn alpha() {
        assert!(std::env::var_os("KELD_TIA_FIXTURE_FAIL").is_none());
    }
    #[test]
    fn beta() { assert_eq!(2 + 2, 4); }
    #[test]
    fn gamma() { assert_eq!(3 + 3, 6); }
    #[test]
    fn delta() { assert_eq!(4 + 4, 8); }
    #[test]
    fn epsilon() { assert_eq!(5 + 5, 10); }
    #[test]
    fn zeta() { assert_eq!(6 + 6, 12); }
    #[test]
    #[ignore]
    fn ignored() { assert_eq!(7 + 7, 14); }
}
"""


def hosted_step_script(name):
    workflow = (WRAPPER.parent.parent / ".github/workflows/ci.yml").read_text(encoding="utf-8")
    block = workflow.split(f"      - name: {name}\n", 1)[1].split("        run: |\n", 1)[1]
    lines = []
    for line in block.splitlines():
        if not line.startswith("          "):
            break
        lines.append(line[10:])
    return "\n".join(lines) + "\n"


def fixture_environment(root, local_names):
    env = dict(os.environ)
    for key in [*local_names, "KELD_TIA_FIXTURE_FAIL"]:
        env.pop(key, None)
    env.update({
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_CONFIG_NOSYSTEM": "1",
        "CARGO_TARGET_DIR": str(root / "target"),
        "CARGO_NET_OFFLINE": "true",
        "PYTHONDONTWRITEBYTECODE": "1",
    })
    return env


def write_fixture_file(root, name, content):
    path = root / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8", newline="\n")


def fixture_command(root, env, *args):
    return subprocess.run(args, cwd=root, env=env, text=True, encoding="utf-8",
                          errors="replace", stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          timeout=120)


class NativeValidationFixture(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        temp = tempfile.TemporaryDirectory(prefix="keld-tia-seed-")
        cls.addClassCleanup(temp.cleanup)
        cls.seed = Path(temp.name).resolve()
        cls.local_names = subprocess.check_output(
            ["git", "rev-parse", "--local-env-vars"], cwd=cls.seed, text=True).splitlines()
        env = fixture_environment(cls.seed, cls.local_names)
        for name, content in (
            ("Cargo.toml", '[package]\nname = "tia-native-fixture"\n'
             'version = "0.1.0"\nedition = "2021"\n'),
            ("src/lib.rs", RUST_SOURCE),
            ("tests/basic.rs", "#[test]\nfn integration() { assert_eq!(8 + 8, 16); }\n"),
            (".config/nextest.toml", "[profile.ci]\nretries = 0\n"),
            (".gitignore", "target/\n"),
        ):
            write_fixture_file(cls.seed, name, content)
        for args in (
            ("cargo", "generate-lockfile", "--offline"),
            ("git", "init", "-q", "--template=", "--object-format=sha1"),
            ("git", "config", "maintenance.auto", "false"),
            ("git", "config", "user.name", "native-fixture"),
            ("git", "config", "user.email", "native-fixture@example.invalid"),
            ("git", "config", "commit.gpgsign", "false"),
            ("git", "add", "."),
            ("git", "commit", "-qm", "fixture"),
        ):
            result = fixture_command(cls.seed, env, *args)
            if result.returncode:
                raise RuntimeError(result.stdout + result.stderr)
        if (cls.seed / "target").exists():
            raise RuntimeError("native fixture seed must not contain build outputs")

    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="keld-tia-native-")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        # Copy only the pristine source and its private Git repository. Each
        # scenario still prepares and executes its own native test binaries.
        shutil.copytree(self.seed, self.root, dirs_exist_ok=True)
        self.env = fixture_environment(self.root, self.local_names)

    def write(self, name, content):
        write_fixture_file(self.root, name, content)

    def command(self, *args, extra=None, check=True):
        result = fixture_command(self.root, self.env | (extra or {}), *args)
        if check:
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        return result

    def test_fixture_copies_keep_source_index_and_target_independent(self):
        self.assertEqual(self.command("git", "rev-parse", "--show-object-format").stdout.strip(), "sha1")
        other = type(self)(self._testMethodName)
        self.addCleanup(other.doCleanups)
        other.setUp()
        original = (self.root / "tests/basic.rs").read_bytes()
        head = self.command("git", "rev-parse", "HEAD").stdout
        self.assertEqual(other.command("git", "rev-parse", "HEAD").stdout, head)
        self.assertEqual(other.command("git", "status", "--porcelain").stdout, "")
        self.assertNotEqual(self.env["CARGO_TARGET_DIR"], other.env["CARGO_TARGET_DIR"])
        self.assertFalse((self.root / "target").exists())
        self.assertFalse((other.root / "target").exists())
        self.write("tests/basic.rs", "#[test]\nfn integration() { assert_eq!(3, 3); }\n")
        self.write("target/fixture.txt", "private build output")
        self.command("git", "add", "tests/basic.rs")
        self.command("git", "commit", "-qm", "independent fixture edit")
        self.assertNotEqual(self.command("git", "rev-parse", "HEAD").stdout, head)
        self.assertEqual(other.command("git", "rev-parse", "HEAD").stdout, head)
        self.assertEqual(other.command("git", "status", "--porcelain").stdout, "")
        self.assertEqual((other.root / "tests/basic.rs").read_bytes(), original)
        self.assertEqual((self.seed / "tests/basic.rs").read_bytes(), original)
        self.assertFalse((other.root / "target").exists())
        self.assertFalse((self.seed / "target").exists())

    def guard_inventory_sha256(self, guards, excluded_paths):
        entries = {}
        tracked = subprocess.check_output(
            ["git", "ls-files", "-z"], cwd=self.root, env=self.env).split(b"\0")
        for raw in tracked:
            if not raw:
                continue
            path = raw.decode("utf-8", "strict")
            target = self.root / path
            if target.is_symlink():
                entries[path] = ("120000", "blob", "0" * 40)
            elif target.is_file():
                mode = "100755" if target.stat().st_mode & 0o111 else "100644"
                blob = self.command("git", "hash-object", "--path=" + path, path).stdout.strip()
                entries[path] = (mode, "blob", blob)
            else:
                continue
            for parent in Path(path).parents:
                parent_path = parent.as_posix()
                if parent_path != ".":
                    entries.setdefault(parent_path, ("040000", "tree", ""))
        digest = planner.guard_inventory_digest(entries, guards, excluded_paths)
        self.assertIsNotNone(digest)
        return digest

    def invoke(self, name, *selection, extra=None, check=True):
        destination = self.root / "target" / name
        result = self.command(sys.executable, "-B", str(WRAPPER), "--locked",
                              *selection, "--output", str(destination), extra=extra, check=check)
        return destination, result

    def receipt(self, destination):
        value = json.loads((destination / "receipt.json").read_text(encoding="utf-8"))
        self.assertTrue(value["outcomes"]["complete"])
        self.assertFalse(value["reuse"]["admissible"])
        self.assertEqual(value["native_exit_code"], 0)
        self.assertEqual(value["invocation"]["platform"]["os"], sys.platform)
        return value

    @staticmethod
    def passed(value):
        return {entry["test_name"] for entry in value["outcomes"]["passed"]}

    def target_inventory(self, package, target_name):
        listing = self.command("cargo", "nextest", "list", "--locked", "-p", package,
                               "--test", target_name, "--profile", "ci", "--message-format", "json")
        platform = {"linux": "ubuntu-latest", "darwin": "macos-latest",
                    "win32": "windows-latest"}[sys.platform]
        return receipt_tools.target_inventory(
            listing.stdout, package=package, target={"kind": "test", "name": target_name},
            platform=platform, nextest_version="0.9.149")

    def test_real_full_and_slice_union(self):
        destination, result = self.invoke("full-\U0001f600", "-p", "tia-native-fixture", "--lib", "--serial",
                                          extra={"PYTHONIOENCODING": "ascii:strict"})
        self.assertIn(r"full-\U0001f600", result.stdout)
        full = self.receipt(destination)
        self.assertEqual(self.passed(full), {"tests::" + name for name in EXPECTED})
        self.assertEqual(full["outcomes"]["counts"]["ignored"], 1)
        self.assertEqual(full["outcomes"]["counts"]["selected"], 6)
        union = set()
        sizes = []
        for index in range(1, 4):
            destination, _ = self.invoke(f"slice-{index}", "-p", "tia-native-fixture", "--lib",
                                         "--serial", "--partition", f"slice:{index}/3")
            receipt = self.receipt(destination)
            cases = self.passed(receipt)
            self.assertEqual(len(cases), receipt["outcomes"]["counts"]["passed"])
            self.assertFalse(union & cases)
            union |= cases
            sizes.append(len(cases))
        self.assertEqual(union, self.passed(full))
        self.assertEqual(sizes, [2, 2, 2])
        print(f"Native {sys.platform}: full 6; slices {sizes}; exact disjoint union; one ignored")

    def test_fresh_partition_batch_compiles_once_and_executes_all_cases(self):
        tool = WRAPPER.with_name("ci_validation_partitions.py")
        full_path, _ = self.invoke("batch-full", "-p", "tia-native-fixture")
        full = self.receipt(full_path)
        dest = self.root / "target" / "batch"
        import ci_validation_partitions as batch
        with patch.dict(os.environ, self.env, clear=True), patch.object(
                subprocess, "Popen", wraps=subprocess.Popen) as launches:
            self.assertEqual(batch.run(self.root, ["--locked", "-p", "tia-native-fixture"], 3, dest), 0)
        cargo = [call.args[0] for call in launches.call_args_list
                 if call.args and call.args[0][:1] == ["cargo"]]
        self.assertEqual(sum(cmd[1:2] == ["metadata"] for cmd in cargo), 1)
        self.assertEqual(sum(cmd[1:3] == ["nextest", "list"] and "binaries-only" in cmd
                             for cmd in cargo), 1)
        report = json.loads((dest / "execution.json").read_text(encoding="utf-8"))
        self.assertEqual(report["counts"], {"passed": 7, "ignored": 1})
        self.assertEqual(report["preparation"],
                         {"cargo_metadata_invocations": 1, "native_build_preparations": 1})
        self.assertEqual(report["candidate"], full["invocation"]["candidate"])
        union = set()
        for row in report["slices"]:
            path = dest / row["slice"] / "receipt.json"
            receipt = json.loads(path.read_text(encoding="utf-8"))
            self.assertEqual(hashlib.sha256(path.read_bytes()).hexdigest(), row["receipt_sha256"])
            self.assertEqual(receipt["native_exit_code"], 0)
            self.assertIn("--binaries-metadata", receipt["run_command"])
            cases = {(item["binary_id"], item["test_name"]) for item in receipt["outcomes"]["passed"]}
            self.assertFalse(union & cases)
            union |= cases
        self.assertEqual(union, {(row["binary_id"], row["test_name"]) for row in full["outcomes"]["passed"]})
        self.assertFalse(report["reuse"]["admissible"])
        failed = self.root / "target" / "batch-failure"
        result = self.command(sys.executable, "-B", str(tool), "-p", "tia-native-fixture",
                              "--slices", "3", "--output", str(failed),
                              extra={"KELD_TIA_FIXTURE_FAIL": "1"}, check=False)
        self.assertEqual(result.returncode, 100, result.stdout + result.stderr)
        self.assertFalse((failed / "execution.json").exists())
        empty = self.root / "target" / "batch-empty-slice"
        result = self.command(sys.executable, "-B", str(tool), "-p", "tia-native-fixture",
                              "--lib", "--slices", "8", "--output", str(empty), check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((empty / "execution.json").exists())
        self.assertFalse(list(empty.glob("slice-*/receipt.json")))
        invalid = self.root / "target" / "batch-invalid-target"
        result = self.command(sys.executable, "-B", str(tool), "-p", "tia-native-fixture",
                              "--test", "", "--slices", "3", "--output", str(invalid), check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(invalid.exists())

    def test_partition_rechecks_observed_candidate_before_slice_receipt(self):
        import ci_validation_partitions as batch

        reconciled = False
        original_candidate = batch.native.candidate
        original_reconcile = batch.outcomes.reconcile

        def reconcile(*args, **kwargs):
            nonlocal reconciled
            result = original_reconcile(*args, **kwargs)
            reconciled = True
            return result

        def candidate(root):
            value = original_candidate(root)
            return dict(value, dirty=True) if reconciled else value

        dest = self.root / "target" / "batch-changed-observation"
        with patch.dict(os.environ, self.env, clear=True), \
                patch.object(batch.native, "candidate", side_effect=candidate), \
                patch.object(batch.outcomes, "reconcile", side_effect=reconcile):
            with self.assertRaisesRegex(ValueError, "candidate or fresh preparation changed"):
                batch.run(self.root, ["--locked", "-p", "tia-native-fixture"], 3, dest)
        self.assertTrue(reconciled)
        self.assertFalse(list(dest.glob("slice-*/receipt.json")))
        self.assertFalse((dest / "execution.json").exists())

    def test_partition_batch_requires_final_slice_file_verification(self):
        import ci_validation_partitions as batch

        destination = self.root / "target" / "batch-final-check"
        def unavailable_report(directory, receipt_sha256, artifacts):
            self.assertEqual(directory.name, "slice-1")
            self.assertEqual(len(list(destination.glob("slice-*/receipt.json"))), 3)
            raise OSError("fixture final report read unavailable")

        with patch.dict(os.environ, self.env, clear=True), \
                patch.object(batch, "verify_retained_slice", side_effect=unavailable_report):
            with self.assertRaisesRegex(OSError, "final report read unavailable"):
                batch.run(self.root, ["--locked", "-p", "tia-native-fixture"], 3, destination)
        self.assertFalse((destination / "execution.json").exists())
        self.assertEqual(len(list(destination.glob("slice-*/receipt.json"))), 3)

    def test_real_integration_selection_and_failure(self):
        destination, _ = self.invoke("integration", "-p", "tia-native-fixture", "--test", "basic")
        self.assertEqual(self.passed(self.receipt(destination)), {"integration"})
        destination, result = self.invoke("failure", "-p", "tia-native-fixture", "--lib", "--serial",
                                          "-E", "test(=tests::alpha)",
                                          extra={"KELD_TIA_FIXTURE_FAIL": "1"}, check=False)
        self.assertEqual(result.returncode, 100, result.stdout + result.stderr)
        self.assertFalse((destination / "receipt.json").exists())
        failure = json.loads((destination / "failure.json").read_text(encoding="utf-8"))
        self.assertEqual(failure["native_exit_code"], result.returncode)
        print(f"Native {sys.platform}: integration 1; failure {result.returncode}; no success receipt")

    def assert_native_term(self, command, ready, release, output, *, forbidden, environment=None):
        transcript = ready.with_suffix(".log")
        extra = (environment or {}) | {"KELD_TIA_NATIVE_TERM_READY": str(ready),
                 "KELD_TIA_NATIVE_TERM_RELEASE": str(release),
                 "PYTHONPATH": str(WRAPPER.parent)}
        native_pid = None
        with transcript.open("wb") as stream:
            with subprocess.Popen(command, cwd=self.root, env=self.env | extra,
                                  stdout=stream, stderr=subprocess.STDOUT) as wrapper:
                try:
                    deadline = time.monotonic() + 90
                    while not ready.exists() and wrapper.poll() is None and time.monotonic() < deadline:
                        time.sleep(0.02)
                    self.assertTrue(ready.exists(),
                                    f"real Nextest did not start work: {transcript.read_text(errors='replace')}")
                    processes = self.command("ps", "-axo", "pid=,ppid=,command=").stdout.splitlines()
                    native = [int(parts[0]) for line in processes if (parts := line.split(maxsplit=2))
                              and len(parts) == 3 and parts[1] == str(wrapper.pid)
                              and "nextest" in parts[2]]
                    self.assertEqual(len(native), 1, "expected one live direct Nextest child")
                    native_pid = native[0]
                    os.kill(wrapper.pid, signal.SIGTERM)
                    self.assertEqual(wrapper.wait(timeout=15), 128 + signal.SIGTERM)
                    with self.assertRaises(ProcessLookupError):
                        os.kill(native_pid, 0)
                    for pattern in forbidden:
                        self.assertFalse(list(output.glob(pattern)), pattern)
                finally:
                    primary = sys.exc_info()[1]
                    try:
                        release.touch()
                    except OSError as error:
                        if primary is None:
                            raise
                        primary.add_note(f"Could not release fixture: {error}")
                    finally:
                        if wrapper.poll() is None:
                            wrapper.terminate()
                            try:
                                wrapper.wait(timeout=15)
                            except subprocess.TimeoutExpired:
                                wrapper.kill()
                                wrapper.wait(timeout=15)
                        if native_pid is not None:
                            deadline = time.monotonic() + 15
                            while time.monotonic() < deadline:
                                try:
                                    os.kill(native_pid, 0)
                                except ProcessLookupError:
                                    break
                                time.sleep(0.02)

    @unittest.skipUnless(sys.platform == "darwin", "real macOS Nextest direct SIGTERM")
    def test_real_nextest_direct_sigterm_reaps_child_and_normal_control(self):
        original = "    fn zeta() { assert_eq!(6 + 6, 12); }"
        self.assertEqual(RUST_SOURCE.count(original), 1)
        blocking = """    fn zeta() {
        if let Some(ready) = std::env::var_os("KELD_TIA_NATIVE_TERM_READY") {
            let release = std::env::var_os("KELD_TIA_NATIVE_TERM_RELEASE").unwrap();
            std::fs::write(ready, "native test started").unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
            while !std::path::Path::new(&release).exists() && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert!(std::path::Path::new(&release).exists(), "fixture release timed out");
        }
        assert_eq!(6 + 6, 12);
    }"""
        self.write("src/lib.rs", RUST_SOURCE.replace(original, blocking))
        self.command("git", "add", "src/lib.rs")
        self.command("git", "commit", "-qm", "native SIGTERM fixture")
        target = self.root / "target"
        target.mkdir(exist_ok=True)
        for name, command, forbidden in (
            ("ordinary", [str(WRAPPER), "--locked", "-p", "tia-native-fixture",
                          "--lib", "-E", "test(=tests::zeta)"], ["receipt.json"]),
            ("partition", [str(WRAPPER.with_name("ci_validation_partitions.py")),
                           "-p", "tia-native-fixture", "--lib", "--slices", "2", "--serial"],
             ["execution.json"]),
        ):
            with self.subTest(mode=name):
                output = target / ("term-" + name)
                self.assert_native_term(
                    [sys.executable, "-B", *command, "--output", str(output)],
                    target / (name + ".ready"), target / (name + ".release"), output,
                    forbidden=forbidden)
        normal, result = self.invoke("term-normal-control", "-p", "tia-native-fixture", "--lib",
                                     "-E", "test(=tests::zeta)")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(self.passed(self.receipt(normal)), {"tests::zeta"})
        normal_batch = target / "term-normal-batch"
        self.command(sys.executable, "-B", str(WRAPPER.with_name("ci_validation_partitions.py")),
                     "-p", "tia-native-fixture", "--lib", "--slices", "2",
                     "--output", str(normal_batch))
        self.assertEqual(json.loads((normal_batch / "execution.json").read_text())["counts"],
                         {"passed": 6, "ignored": 1})

    @unittest.skipUnless(sys.platform == "darwin", "real macOS Nextest preflight direct SIGTERM")
    def test_real_reviewed_preflight_direct_sigterm_reaps_child_and_normal_control(self):
        self.write("build.rs", """fn main() {
    println!("cargo:rerun-if-env-changed=KELD_TIA_NATIVE_TERM_READY");
    println!("cargo:rerun-if-env-changed=KELD_TIA_NATIVE_TERM_RELEASE");
    if let Some(ready) = std::env::var_os("KELD_TIA_NATIVE_TERM_READY") {
        let release = std::env::var_os("KELD_TIA_NATIVE_TERM_RELEASE").unwrap();
        std::fs::write(ready, "build started").unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
        while !std::path::Path::new(&release).exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(std::path::Path::new(&release).exists(), "fixture release timed out");
    }
}
""")
        self.command("git", "add", "build.rs")
        self.command("git", "commit", "-qm", "preflight SIGTERM fixture")
        target = self.root / "target"
        target.mkdir(exist_ok=True)
        # Invoke the actual whole-target preflight boundary without manufacturing
        # a reviewed family or executing any application tests.
        script = """from pathlib import Path
import sys
import ci_validation_execute as execute
root = Path.cwd()
destination = Path(sys.argv[1])
destination.mkdir()
unit = {"id": "fixture-reader", "package": "tia-native-fixture",
        "target": {"kind": "lib", "name": "tia_native_fixture"},
        "required_test_cases": {"macos-latest": ["tests::zeta"]}}
evidence, reason, hard = execute.preflight_reviewed_targets(
    root, destination, execute.native.candidate(root), [unit], "macos-latest")
assert reason is None and not hard and evidence[0]["selected"] == 6, (evidence, reason, hard)
"""
        output = target / "term-preflight"
        self.assert_native_term(
            [sys.executable, "-B", "-c", script, str(output)],
            target / "preflight.ready", target / "preflight.release", output,
            forbidden=["preflight/**/preflight.json"])
        normal = target / "term-preflight-normal"
        self.command(sys.executable, "-B", "-c", script, str(normal),
                     extra={"PYTHONPATH": str(WRAPPER.parent)})
        self.assertEqual(len(list(normal.glob("preflight/**/preflight.json"))), 1)

        # The hosted helper owns discovery even though the literal workflow
        # shell owns the subsequent native RUN. Direct TERM must reap discovery.
        hosted = WRAPPER.with_name("ci_validation_hosted_receipt.py")
        runner_temp = target / "hosted-term"
        runner_temp.mkdir()
        environment = {
            "RUNNER_TEMP": str(runner_temp),
            "GITHUB_SHA": self.command("git", "rev-parse", "HEAD").stdout.strip(),
            "KELD_CI_PACKAGES": "tia-native-fixture",
            "KELD_CI_UBUNTU_PACKAGES": "tia-native-fixture",
            "GITHUB_REPOSITORY": "fixture/ordinary",
            "GITHUB_RUN_ID": "1", "GITHUB_RUN_ATTEMPT": "1", "GITHUB_JOB": "check",
        }
        token = self.command(sys.executable, "-B", str(hosted), "begin",
                             extra=environment).stdout.strip()
        self.assertRegex(token, r"^[0-9a-f]{32}$")
        destination = runner_temp / ("keld-tia-hosted-" + token) / "tia-native-fixture"
        self.assert_native_term(
            [sys.executable, "-B", str(hosted), "prepare", "tia-native-fixture"],
            target / "hosted.ready", target / "hosted.release", destination,
            forbidden=["prepared.json", "receipt.json"],
            environment=environment | {"KELD_TIA_HOSTED_INVOCATION": token})
        normal_token = self.command(sys.executable, "-B", str(hosted), "begin",
                                    extra=environment).stdout.strip()
        self.assertRegex(normal_token, r"^[0-9a-f]{32}$")
        self.assertNotEqual(normal_token, token)
        self.command(sys.executable, "-B", str(hosted), "prepare", "tia-native-fixture",
                     extra=environment | {"KELD_TIA_HOSTED_INVOCATION": normal_token})
        prepared = runner_temp / ("keld-tia-hosted-" + normal_token) / "tia-native-fixture"
        self.assertTrue((prepared / "prepared.json").is_file())
        self.assertFalse((prepared / "receipt.json").exists())

    def test_real_empty_package_preserves_native_no_tests_policy(self):
        # An explicitly empty invocation is not a passing test case.
        self.write("src/lib.rs", "pub fn arithmetic() -> u32 { 2 + 2 }\n")
        self.write("tests/basic.rs", "// Empty integration target.\n")
        self.command("git", "add", "src/lib.rs", "tests/basic.rs")
        self.command("git", "commit", "-qm", "ordinary empty package")
        destination, _ = self.invoke("empty-package", "-p", "tia-native-fixture",
                                     "--allow-empty")
        receipt = self.receipt(destination)
        self.assertEqual(receipt["outcomes"]["counts"]["selected"], 0)
        self.assertEqual(receipt["outcomes"]["counts"]["passed"], 0)
        self.assertEqual(receipt["outcomes"]["counts"]["ignored"], 0)
        self.assertEqual(receipt["outcomes"]["passed"], [])
        self.assertEqual(receipt["outcomes"]["undiscovered_suites"], [])
        self.assertTrue(receipt["invocation"]["allow_empty"])
        refused, result = self.invoke("empty-package-refused", "-p", "tia-native-fixture",
                                      check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((refused / "receipt.json").exists())
        print(f"Native {sys.platform}: empty package 0 selected, 0 passed; explicit policy preserved")

    def test_fresh_build_once_preserves_full_native_case_identity_and_input_bytes(self):
        normal_path, _ = self.invoke("build-normal", "-p", "tia-native-fixture", "--record-build-inputs")
        normal = self.receipt(normal_path)
        prepared_path, _ = self.invoke("build-once", "-p", "tia-native-fixture", "--build-once")
        prepared = self.receipt(prepared_path)
        self.assertEqual(normal["outcomes"], prepared["outcomes"])
        self.assertEqual(prepared["outcomes"]["counts"]["passed"], 7)
        self.assertEqual(prepared["outcomes"]["counts"]["ignored"], 1)
        self.assertEqual(prepared["invocation"]["preparation"]["mode"], "fresh-build-once")
        self.assertIn("--list-type", prepared["invocation"]["preparation"]["build_command"])
        self.assertIn("--binaries-metadata", prepared["invocation"]["run_command"])
        for name in ("cargo-metadata.json", "binaries.json", "build-inputs.json"):
            self.assertEqual(prepared["artifacts"][name],
                             hashlib.sha256((prepared_path / name).read_bytes()).hexdigest())
        normal_inputs = json.loads((normal_path / "build-inputs.json").read_text(encoding="utf-8"))
        prepared_inputs = json.loads((prepared_path / "build-inputs.json").read_text(encoding="utf-8"))
        self.assertEqual(normal_inputs, prepared_inputs)
        observed = prepared_inputs["suites"]
        self.assertEqual(len(observed), 2)
        self.assertTrue(all(row["status"] == "observed" for row in observed.values()))
        self.assertTrue(all(row["direct_inputs"]["status"] == "observed" for row in observed.values()))
        all_paths = {path for row in observed.values() for path in row["direct_inputs"]["tracked_inputs"]}
        self.assertEqual(all_paths, {"src/lib.rs", "tests/basic.rs"})
        qualification = self.command(sys.executable, "-B", str(WRAPPER.with_name("ci_validation_qualify.py")),
                                     "inputs", str(normal_path), str(prepared_path))
        compared = json.loads(qualification.stdout)
        self.assertEqual(compared["observed_differences"], [])
        self.assertEqual(compared["compiler_input_comparison"]["changed_binary_bytes"], [])
        self.assertFalse(compared["reuse"]["admissible"])
        failed, result = self.invoke("prepared-failure", "-p", "tia-native-fixture", "--build-once",
                                     extra={"KELD_TIA_FIXTURE_FAIL": "1"}, check=False)
        self.assertEqual(result.returncode, 100, result.stderr)
        self.assertFalse((failed / "receipt.json").exists())
        print(f"Native {sys.platform}: fresh prepared build, 7 ordinary cases, one ignored; native failure 100")

    def test_fresh_compiler_input_change_maps_actual_test_binaries(self):
        before_path, _ = self.invoke("inputs-before", "-p", "tia-native-fixture", "--record-build-inputs")
        before = self.receipt(before_path)
        self.write("tests/basic.rs", "#[test]\nfn integration() { assert_eq!(9 + 9, 18); }\n")
        self.command("git", "add", "tests/basic.rs")
        self.command("git", "commit", "-qm", "ordinary fixture input change")
        after_path, _ = self.invoke("inputs-after", "-p", "tia-native-fixture", "--record-build-inputs")
        after = self.receipt(after_path)
        self.assertEqual(before["outcomes"], after["outcomes"])
        self.assertNotEqual(before["invocation"]["candidate"], after["invocation"]["candidate"])
        tool = WRAPPER.with_name("ci_validation_qualify.py")
        result = self.command(sys.executable, "-B", str(tool), "inputs", str(before_path), str(after_path))
        comparison = json.loads(result.stdout)
        observed = comparison["compiler_input_comparison"]
        self.assertEqual(comparison["changed_tracked_paths"], ["tests/basic.rs"])
        self.assertEqual(observed["observed_changed_path_matches"],
                         {"tia-native-fixture::basic": ["tests/basic.rs"]})
        self.assertIn("tia-native-fixture::basic", observed["changed_direct_input_observations"])
        self.assertEqual(observed["unavailable_suites"], [])
        self.assertFalse(comparison["reuse"]["admissible"])
        self.assertEqual(comparison["reuse"]["decision"], "fresh-required")

    def test_real_split_binary_and_slices_reconcile_full_fresh_inventory(self):
        # Independent arithmetic fixture representing two separately scheduled
        # ordinary test binaries. Every baseline case must execute again across
        # the split invocations. This does not qualify a product GUI suite.
        self.write("tests/partition_fixture.rs", "\n".join(
            f"#[test]\nfn item_{i}() {{ assert_eq!({i} + 1, {i+1}); }}" for i in range(6))
            + "\n#[test]\n#[ignore]\nfn later() { assert_eq!(1 + 1, 2); }\n")
        self.command("git", "add", "tests/partition_fixture.rs")
        self.command("git", "commit", "-qm", "ordinary split fixture")
        full_path, _ = self.invoke("split-full", "-p", "tia-native-fixture")
        full = self.receipt(full_path)
        identities = lambda rows: {(row["binary_id"], row["test_name"]) for row in rows}
        expected = identities(full["outcomes"]["passed"])
        expected_ignored = identities(full["outcomes"]["ignored"])
        self.assertEqual(len(expected), 13)
        self.assertEqual(len(expected_ignored), 2)

        ordinary_path, _ = self.invoke("split-ordinary", "-p", "tia-native-fixture",
                                       "-E", "!binary(=partition_fixture)", "--allow-empty")
        ordinary = self.receipt(ordinary_path)
        union = identities(ordinary["outcomes"]["passed"])
        ignored = identities(ordinary["outcomes"]["ignored"])
        self.assertEqual(len(union), 7)
        self.assertEqual(len(ordinary["outcomes"]["undiscovered_suites"]), 1)
        self.assertEqual(len(ignored), 1)
        sizes = []
        for shard in range(1, 4):
            path, _ = self.invoke(f"split-slice-{shard}", "-p", "tia-native-fixture",
                                  "--test", "partition_fixture", "--serial",
                                  "--partition", f"slice:{shard}/3")
            receipt = self.receipt(path)
            cases = identities(receipt["outcomes"]["passed"])
            self.assertFalse(union & cases)
            union |= cases
            ignored |= identities(receipt["outcomes"]["ignored"])
            sizes.append(len(cases))
            self.assertEqual(receipt["invocation"]["candidate"], full["invocation"]["candidate"])
        self.assertEqual(sizes, [2, 2, 2])
        self.assertEqual(union, expected)
        self.assertEqual(ignored, expected_ignored)
        self.assertEqual(ordinary["invocation"]["candidate"], full["invocation"]["candidate"])
        print(f"Native {sys.platform}: full 13 vs ordinary 7 + slices {sizes}; "
              "exact fresh union; 2 distinct ignored cases; no reuse")

    def test_fresh_comparison_cli_executes_both_ordinary_scopes(self):
        qualifier = WRAPPER.with_name("ci_validation_qualify.py")
        destination = self.root / "target" / "fresh-comparison"
        fresh = self.command(sys.executable, "-B", str(qualifier), "fresh-target",
                             "--package", "tia-native-fixture", "--test", "basic",
                             "--output", str(destination), "--retain-log-evidence")
        full = self.receipt(destination / "full")
        target = self.receipt(destination / "target")
        self.assertEqual(self.passed(full), {"tests::" + name for name in EXPECTED} | {"integration"})
        self.assertEqual(self.passed(target), {"integration"})
        self.assertEqual(full["outcomes"]["counts"]["ignored"], 1)
        self.assertEqual(full["invocation"]["candidate"], target["invocation"]["candidate"])
        self.assertEqual(full["invocation"]["candidate"]["commit"],
                         self.command("git", "rev-parse", "HEAD").stdout.strip())
        self.assertFalse(full["invocation"]["candidate"]["dirty"])
        report = json.loads((destination / "qualification.json").read_text(encoding="utf-8"))
        self.assertTrue(report["matched"])
        self.assertEqual(report["candidate"], full["invocation"]["candidate"])
        self.assertEqual(report["counts"], {"full_passed": 7, "target_passed": 1,
                                            "outside_target": 6, "target_ignored": 0})
        self.assertFalse(report["required_check_authority"])
        self.assertFalse(report["reuse"]["admissible"])
        # Exercise the public CLI with genuine freshly generated native files,
        # not just synthetic archive fixtures or reconstructed summaries.
        log = self.root / "target" / "fresh-comparison.log"
        log.write_text(fresh.stdout, encoding="utf-8")
        recovered = self.root / "target" / "recovered-comparison"
        self.command(sys.executable, "-B", str(qualifier), "recover-fresh",
                     str(log), "--package", "tia-native-fixture", "--test", "basic",
                     "--output", str(recovered))
        expected = {"qualification.json"} | {
            f"{side}/{name}" for side in ("full", "target")
            for name in ("receipt.json", "invocation.json", "inventory.json",
                         "junit.xml", "reporting.toml", "build-inputs.json")}
        self.assertEqual({path.relative_to(recovered).as_posix()
                          for path in recovered.rglob("*") if path.is_file()}, expected)
        for name in expected:
            self.assertEqual((recovered / name).read_bytes(),
                             (destination / name).read_bytes(), name)
        replay = self.command(sys.executable, "-B", str(qualifier), "target",
                              str(recovered / "full"), str(recovered / "target"))
        self.assertEqual(json.loads(replay.stdout), report)
        verified = json.loads(self.command(
            sys.executable, "-B", str(qualifier), "verify-fresh", str(recovered),
            "--commit", report["candidate"]["commit"]).stdout)
        self.assertTrue(verified["comparison_reproduced"])
        self.assertEqual(verified["candidate"], report["candidate"])
        self.assertEqual(verified["counts"], report["counts"])
        self.assertEqual(set(verified["files"]), expected)
        self.assertFalse(verified["required_check_authority"])
        self.assertFalse(verified["reuse"]["admissible"])
        for name in expected:
            self.assertEqual(verified["files"][name]["sha256"], native_runner.digest(destination / name))
        self.assertEqual(self.command("git", "status", "--porcelain").stdout, "")

    def test_fresh_comparison_cli_preserves_ordinary_full_failure(self):
        qualifier = WRAPPER.with_name("ci_validation_qualify.py")
        destination = self.root / "target" / "failed-comparison"
        # An ordinary failing arithmetic assertion in this private fixture is
        # sufficient to show that the second execution cannot replace the first.
        self.write("tests/basic.rs", "#[test]\nfn integration() { assert_eq!(8 + 8, 15); }\n")
        self.command("git", "add", "tests/basic.rs")
        self.command("git", "commit", "-qm", "ordinary failing fixture")
        result = self.command(sys.executable, "-B", str(qualifier), "fresh-target",
                              "--package", "tia-native-fixture", "--test", "basic",
                              "--output", str(destination), "--retain-log-evidence", check=False)
        failure = json.loads((destination / "full" / "failure.json").read_text(encoding="utf-8"))
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.returncode, native_runner.process_status(failure["native_exit_code"]))
        self.assertEqual(failure["phase"], "execution")
        self.assertTrue(failure["execution_started"])
        self.assertFalse((destination / "target").exists())
        self.assertFalse((destination / "qualification.json").exists())
        self.assertNotIn("KELD_TIA_FRESH_COMPARISON_V1", result.stdout)
        self.assertEqual(self.command("git", "status", "--porcelain").stdout, "")

    def test_changed_ordinary_target_matches_fresh_full_execution(self):
        # This is a measurement of an independently specified ordinary fixture.
        # Neither the old receipt nor the narrow run replaces a full run.
        old_path, _ = self.invoke("comparison-old", "--workspace")
        old = self.receipt(old_path)
        self.assertEqual(self.passed(old), {"tests::" + name for name in EXPECTED} | {"integration"})

        self.write("tests/basic.rs", "#[test]\nfn integration() { assert_eq!(9 + 9, 18); }\n")
        self.command("git", "add", "tests/basic.rs")
        self.command("git", "commit", "-qm", "change one ordinary integration test")
        changed = self.command("git", "diff", "--name-only", "HEAD^", "HEAD").stdout.splitlines()
        self.assertEqual(changed, ["tests/basic.rs"])

        full_path, _ = self.invoke("comparison-current-full", "--workspace")
        full = self.receipt(full_path)
        target_path, _ = self.invoke("comparison-current-target", "-p", "tia-native-fixture", "--test", "basic")
        target = self.receipt(target_path)
        self.assertNotEqual(old["invocation"]["candidate"], full["invocation"]["candidate"])
        self.assertEqual(full["invocation"]["candidate"], target["invocation"]["candidate"])
        self.assertFalse(full["invocation"]["candidate"]["dirty"])
        self.assertEqual(self.passed(full), {"tests::" + name for name in EXPECTED} | {"integration"})
        self.assertEqual(self.passed(target), {"integration"})
        full_ids = {(row["binary_id"], row["test_name"]) for row in full["outcomes"]["passed"]}
        target_ids = {(row["binary_id"], row["test_name"]) for row in target["outcomes"]["passed"]}
        self.assertEqual(target_ids, {identity for identity in full_ids if identity[1] == "integration"})
        self.assertEqual(len(full_ids), 7)
        self.assertEqual(len(target_ids), 1)
        self.assertEqual(full["outcomes"]["counts"]["ignored"], 1)
        # Report both actually executed scopes and phase timings, never inferred
        # runner savings or compatibility of previous results.
        print(f"Native {sys.platform}: changed ordinary target 1/7; "
              f"full and target both freshly passed; no reuse; "
              f"full seconds={json.dumps(full['seconds'], sort_keys=True)}; "
              f"target seconds={json.dumps(target['seconds'], sort_keys=True)}")

    def test_reviewed_local_target_plan_runs_exact_native_target_and_preserves_fallback(self):
        target_inventory = self.target_inventory("tia-native-fixture", "basic")
        guards = ["Cargo.toml", "src", "tests", ".config/nextest.toml"]
        guard_inventory_sha256 = self.guard_inventory_sha256(
            guards, ["tests/basic.rs", "tools/ci-inputs.json"])
        platform_name = {"linux": "ubuntu-latest", "darwin": "macos-latest",
                         "win32": "windows-latest"}[sys.platform]
        self.write("tools/ci-inputs.json", json.dumps({
            "schema": "keld.ci-inputs/v2",
            "known_inputs": ["Cargo.*", "src/*", "tests/*", "tools/*", ".config/*", ".gitignore"],
            "reader_sets": {"fixture": {"patterns": ["tools/ci_changes.sh"]}},
            "consumers": [{"owner": "ordinary fixture", "inputs": ["src/*", "tests/*"],
                           "reader_set": "fixture", "outputs": ["input_rust", "local_test"]}],
            "rust_test_inputs": {"schema": "keld.rust-test-inputs/v5", "families": [{
                "id": "independent-integration-test", "paths": ["tests/basic.rs"],
                "guards": guards,
                "dependency_packages": ["tia-native-fixture"],
                "guard_inventory_sha256": guard_inventory_sha256,
                "owners": [{"package": "tia-native-fixture", "target": {"kind": "test", "name": "basic"},
                            "platforms": [platform_name],
                            "test_cases": {platform_name: ["integration"]},
                            "target_ignored_test_cases": {platform_name: []},
                            "target_inventory": {"schema": "keld.nextest-target-inventory/v1",
                                "nextest_version": "0.9.149", "profile": "ci",
                                "platforms": {platform_name: target_inventory}}}],
                "ownership": {"status": "reviewed", "evidence": "Independent ordinary fixture target"}
            }], "reader_units": {}},
        }))
        self.write("tools/ci_changes.sh",
                   "printf '%s\\n' 'rust=true' 'gui=false' "
                   "'check_os=[\"ubuntu-latest\",\"macos-latest\",\"windows-latest\"]' "
                   "'packages=tia-native-fixture' 'ubuntu_packages=tia-native-fixture'\n")
        self.command("git", "add", "tools")
        self.command("git", "commit", "-qm", "reviewed independent ordinary fixture contract")
        base = self.command("git", "rev-parse", "HEAD").stdout.strip()
        self.write("tests/basic.rs", "#[test]\nfn integration() { assert_eq!(9 + 9, 18); }\n")
        self.command("git", "add", "tests/basic.rs")
        self.command("git", "commit", "-qm", "changed independent integration fixture")
        tested = self.command("git", "rev-parse", "HEAD").stdout.strip()
        args = ["--compare-base", base, "--compare-tested", tested, "--compare-event", "push"]
        selected = self.root / "target" / "reviewed-targets"
        self.command(sys.executable, "-B", str(EXECUTOR), *args, "--local-reviewed-targets",
                     "--output", str(selected))
        report = json.loads((selected / "execution.json").read_text(encoding="utf-8"))
        self.assertEqual(report["role"], "fresh-local-reviewed-targets")
        self.assertFalse(report["required_check_authority"])
        self.assertEqual(report["counts"], {"passed": 1, "ignored": 0})
        self.assertEqual(report["units"][0]["selection"],
                         ["--locked", "-p", "tia-native-fixture", "--test", "basic"])
        self.assertEqual(self.passed(self.receipt(selected / "targets/tia-native-fixture/test/basic")),
                         {"integration"})
        comparison = self.root / "target" / "reviewed-full-comparison"
        self.command(sys.executable, "-B", str(OBSERVER), *args, "--local-reviewed-targets",
                     "--output", str(comparison))
        result = json.loads((comparison / "observation.json").read_text(encoding="utf-8"))
        self.assertEqual(result["role"], "fresh-full-vs-local-reviewed-targets")
        self.assertEqual(result["counts"], {"full_passed": 7, "routed_passed": 1,
                                            "full_ignored": 1, "routed_ignored": 0})
        archived_target = comparison / "targets/tia-native-fixture/test/basic"
        archived_receipt = self.receipt(archived_target)
        self.assertEqual(archived_receipt["invocation"]["archive_discovery_extraction"],
                         "archive-discovery")
        compiler = json.loads((archived_target / "build-inputs.json").read_text(encoding="utf-8"))
        self.assertFalse(compiler["required_check_authority"])
        self.assertFalse(compiler["reuse"]["admissible"])
        inventory = json.loads((archived_target / "inventory.json").read_text(encoding="utf-8"))
        self.assertTrue(compiler["suites"])
        for binary_id, row in compiler["suites"].items():
            binary = Path(inventory["rust-suites"][binary_id]["binary-path"])
            self.assertTrue(binary.is_file())
            self.assertTrue(binary.resolve().is_relative_to(
                (archived_target / "archive-discovery").resolve()))
            self.assertEqual(row["status"], "observed")
            self.assertEqual(row["binary_sha256"], hashlib.sha256(binary.read_bytes()).hexdigest())
            dep = binary.with_suffix(".d") if binary.suffix.lower() == ".exe" else Path(str(binary) + ".d")
            if not dep.is_file():
                self.assertEqual(row["direct_inputs"]["status"], "unavailable")
                self.assertEqual(row["direct_inputs"]["tracked_inputs"], {})
        qualifier = WRAPPER.with_name("ci_validation_qualify.py")
        observed = json.loads(self.command(sys.executable, "-B", str(qualifier), "inputs",
                                          str(archived_target), str(archived_target)).stdout)
        self.assertFalse(observed["required_check_authority"])
        self.assertFalse(observed["reuse"]["admissible"])
        broad = self.root / "target" / "reviewed-default"
        self.command(sys.executable, "-B", str(EXECUTOR), *args, "--output", str(broad))
        fallback = json.loads((broad / "execution.json").read_text(encoding="utf-8"))
        self.assertEqual(fallback["selection_mode"], "conservative-packages")
        self.assertEqual(fallback["counts"], {"passed": 7, "ignored": 1})
        self.write("tests/basic.rs", "#[test]\nfn integration() { assert_eq!(1 + 1, 3); }\n")
        self.command("git", "add", "tests/basic.rs")
        self.command("git", "commit", "-qm", "failing independent integration fixture")
        failed_head = self.command("git", "rev-parse", "HEAD").stdout.strip()
        failed = self.root / "target" / "reviewed-target-failure"
        result = self.command(sys.executable, "-B", str(EXECUTOR), "--compare-base", base,
                              "--compare-tested", failed_head, "--compare-event", "push",
                              "--local-reviewed-targets", "--output", str(failed), check=False)
        self.assertEqual(result.returncode, 100, result.stdout + result.stderr)
        self.assertFalse((failed / "execution.json").exists())
        print(f"Native {sys.platform}: recomputed reviewed target 1/7 with exact fresh full projection; default full route retained")

    def test_reviewed_local_target_plan_retains_cross_package_reader(self):
        self.write("Cargo.toml", '[package]\nname = "tia-native-fixture"\n'
                   'version = "0.1.0"\nedition = "2021"\n'
                   '[workspace]\nmembers = ["reader"]\nresolver = "2"\n')
        self.write("reader/Cargo.toml", '[package]\nname = "ordinary-reader"\n'
                   'version = "0.1.0"\nedition = "2021"\n')
        self.write("reader/src/lib.rs", "#[test]\nfn other() { assert_eq!(2 + 2, 4); }\n")
        self.write("reader/tests/source_scan.rs",
                   '#[test]\nfn reads_source() { let source = include_str!("../../tests/basic.rs"); '
                   'assert!(source.contains("fn integration()")); }\n')
        self.command("cargo", "generate-lockfile", "--offline")
        target_inventory = self.target_inventory("tia-native-fixture", "basic")
        reader_inventory = self.target_inventory("ordinary-reader", "source_scan")
        guards = ["Cargo.toml", "src", "tests", ".config/nextest.toml"]
        guard_inventory_sha256 = self.guard_inventory_sha256(
            guards, ["tests/basic.rs", "tools/ci-inputs.json"])
        platform_name = {"linux": "ubuntu-latest", "darwin": "macos-latest",
                         "win32": "windows-latest"}[sys.platform]
        self.write("tools/ci-inputs.json", json.dumps({
            "schema": "keld.ci-inputs/v2",
            "known_inputs": ["Cargo.*", "src/*", "tests/*", "reader/*", "tools/*", ".config/*", ".gitignore"],
            "reader_sets": {"fixture": {"patterns": ["tools/ci_changes.sh", "reader/tests/source_scan.rs"]}},
            "consumers": [{"owner": "ordinary fixture reader", "inputs": ["src/*", "tests/*", "reader/*"],
                           "reader_set": "fixture", "outputs": ["input_rust", "input_registry", "local_test"]}],
            "rust_test_inputs": {"schema": "keld.rust-test-inputs/v5", "families": [{
                "id": "independent-integration-test", "paths": ["tests/basic.rs"],
                "guards": guards,
                "dependency_packages": ["tia-native-fixture"],
                "guard_inventory_sha256": guard_inventory_sha256,
                "owners": [{"package": "tia-native-fixture", "target": {"kind": "test", "name": "basic"},
                            "platforms": [platform_name],
                            "test_cases": {platform_name: ["integration"]},
                            "target_ignored_test_cases": {platform_name: []},
                            "target_inventory": {"schema": "keld.nextest-target-inventory/v1",
                                "nextest_version": "0.9.149", "profile": "ci",
                                "platforms": {platform_name: target_inventory}}}],
                "ownership": {"status": "reviewed", "evidence": "Independent ordinary fixture target"}
            }], "reader_units": {"input_registry": {
                "units": [{"package": "ordinary-reader", "target": {"kind": "test", "name": "source_scan"},
                           "platforms": [platform_name],
                           "required_test_cases": {platform_name: ["reads_source"]},
                           "target_ignored_test_cases": {platform_name: []},
                           "target_inventory": {"schema": "keld.nextest-target-inventory/v1",
                               "nextest_version": "0.9.149", "profile": "ci",
                               "platforms": {platform_name: reader_inventory}}}],
                "ownership": {"status": "reviewed", "evidence": "Fixture include_str reader"}
            }}},
        }))
        self.write("tools/ci_changes.sh",
                   "printf '%s\\n' 'rust=true' 'gui=false' "
                   "'check_os=[\"ubuntu-latest\",\"macos-latest\",\"windows-latest\"]' "
                   "'packages=tia-native-fixture ordinary-reader' "
                   "'ubuntu_packages=tia-native-fixture ordinary-reader'\n")
        self.command("git", "add", ".")
        self.command("git", "commit", "-qm", "ordinary fixture with cross-package source reader")
        base = self.command("git", "rev-parse", "HEAD").stdout.strip()
        self.write("tests/basic.rs", "#[test]\nfn integration() { assert_eq!(9 + 9, 18); }\n")
        self.command("git", "add", "tests/basic.rs")
        self.command("git", "commit", "-qm", "ordinary integration edit")
        tested = self.command("git", "rev-parse", "HEAD").stdout.strip()
        args = ["--compare-base", base, "--compare-tested", tested, "--compare-event", "push"]
        dest = self.root / "target" / "reader-comparison"
        self.command(sys.executable, "-B", str(OBSERVER), *args, "--local-reviewed-targets",
                     "--output", str(dest))
        report = json.loads((dest / "observation.json").read_text(encoding="utf-8"))
        self.assertEqual(report["counts"], {"full_passed": 9, "routed_passed": 2,
                                            "full_ignored": 1, "routed_ignored": 0},
                         report["units"])
        self.assertEqual({row["unit"] for row in report["units"]},
                         {"rust-nextest/tia-native-fixture/test/basic",
                          "rust-nextest/ordinary-reader/test/source_scan"})
        self.assertEqual(self.passed(self.receipt(dest / "targets/ordinary-reader/test/source_scan")),
                         {"reads_source"})
        owner_observation = report["ownership_observation"]
        self.assertEqual(owner_observation["status"], "no-positive-contradiction")
        self.assertFalse(owner_observation["complete_transitive_ownership"])
        self.assertEqual({row["package"] for row in owner_observation["observed_matches"]},
                         {"ordinary-reader", "tia-native-fixture"})

        # A changed ordinary fixture is compiled by another integration
        # target. A full native observation must identify the extra owner.
        # The new helper has no security-sensitive behavior.
        self.command("git", "checkout", "--detach", base)
        self.write("reader/tests/second_reader.rs",
                   '#[test]\nfn source_length() { assert!(!include_str!("../../tests/basic.rs").is_empty()); }\n')
        self.command("git", "add", "reader/tests/second_reader.rs")
        self.command("git", "commit", "-qm", "ordinary second source reader")
        comparison_base = self.command("git", "rev-parse", "HEAD").stdout.strip()
        self.write("tests/basic.rs", "#[test]\nfn integration() { assert_eq!(9 + 9, 18); }\n")
        self.command("git", "add", "tests/basic.rs")
        self.command("git", "commit", "-qm", "ordinary integration edit with additional reader")
        additional = self.command("git", "rev-parse", "HEAD").stdout.strip()
        contradiction = self.root / "target" / "reader-contradiction"
        result = self.command(sys.executable, "-B", str(OBSERVER),
                              "--compare-base", comparison_base, "--compare-tested", additional,
                              "--compare-event", "push", "--local-reviewed-targets",
                              "--output", str(contradiction), check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((contradiction / "observation.json").exists())
        self.assertFalse((contradiction / "targets").exists())
        found = json.loads((contradiction / "ownership-observation.json").read_text(encoding="utf-8"))
        self.assertEqual(found["status"], "incomplete")
        self.assertEqual([row["binary_id"] for row in found["missing_observed_owners"]],
                         ["ordinary-reader::second_reader"])
        self.command("git", "checkout", "--detach", tested)
        self.write("reader/tests/source_scan.rs",
                   '#[test]\nfn reads_source() { assert!(include_str!("../../tests/basic.rs").contains("integration")); }\n')
        self.command("git", "add", "reader/tests/source_scan.rs")
        self.command("git", "commit", "-qm", "reader changed")
        changed = self.command("git", "rev-parse", "HEAD").stdout.strip()
        fallback = self.root / "target" / "reader-fallback"
        self.command(sys.executable, "-B", str(EXECUTOR), "--compare-base", base,
                     "--compare-tested", changed, "--compare-event", "push",
                     "--local-reviewed-targets", "--output", str(fallback))
        result = json.loads((fallback / "execution.json").read_text(encoding="utf-8"))
        self.assertEqual(result["selection_mode"], "conservative-packages")
        self.assertEqual(result["counts"], {"passed": 9, "ignored": 1})
        self.assertIn("reader-source-drift", result["fallback_reasons"])
        print(f"Native {sys.platform}: fresh 9 versus 2 owner and reader cases; "
              "additional observed owner rejects comparison; reader drift retains 9")

    def test_full_workspace_receipt_records_the_actual_comparison_plan(self):
        # Real Cargo metadata and Git history. The fixture router describes
        # its one ordinary package, not any Keld production route.
        self.write("tools/ci-inputs.json", json.dumps({
            "schema": "keld.ci-inputs/v2",
            "known_inputs": ["Cargo.*", "src/*", "tests/*", "tools/*", ".config/*", ".gitignore"],
            "reader_sets": {"fixture": {"patterns": ["tools/ci_changes.sh"]}},
            "consumers": [{"owner": "ordinary fixture", "inputs": ["src/*", "tests/*"],
                           "reader_set": "fixture", "outputs": ["input_rust", "local_test"]}],
        }))
        self.write("tools/ci_changes.sh",
                   "printf '%s\\n' 'rust=true' "
                   "'check_os=[\"ubuntu-latest\",\"macos-latest\",\"windows-latest\"]' "
                   "'packages=tia-native-fixture' 'ubuntu_packages=tia-native-fixture'\n")
        self.command("git", "add", "tools")
        self.command("git", "commit", "-qm", "ordinary comparison contract")
        base = self.command("git", "rev-parse", "HEAD").stdout.strip()
        self.write("tests/basic.rs", "#[test]\nfn integration() { assert_eq!(9 + 9, 18); }\n")
        self.command("git", "add", "tests/basic.rs")
        self.command("git", "commit", "-qm", "ordinary comparison input")
        tested = self.command("git", "rev-parse", "HEAD").stdout.strip()
        options = ["--compare-base", base, "--compare-tested", tested, "--compare-event", "push"]
        destination, _ = self.invoke("plan-full", "--workspace", *options)
        receipt = self.receipt(destination)
        recorded = (destination / "plan.json").read_bytes()
        plan = json.loads(recorded)
        self.assertEqual(plan["candidate"]["base_commit"], base)
        self.assertEqual(plan["candidate"]["tested_commit"], tested)
        self.assertEqual(plan["candidate"]["tested_tree"], receipt["invocation"]["candidate"]["committed_tree"])
        self.assertEqual(plan["changed_paths"], ["tests/basic.rs"])
        self.assertEqual(plan["result_reuse"], "unsupported")
        self.assertEqual(receipt["artifacts"]["plan.json"], hashlib.sha256(recorded).hexdigest())
        self.assertEqual(receipt["invocation"]["comparison_plan"]["role"], "full-workspace-observation")
        self.assertEqual(receipt["invocation"]["comparison_plan"]["sha256"],
                         receipt["artifacts"]["plan.json"])
        self.assertEqual(self.passed(receipt), {"tests::" + name for name in EXPECTED} | {"integration"})
        for name, args, reason in (
                ("narrow", ["-p", "tia-native-fixture", "--test", "basic", *options],
                 "require full nonempty workspace execution"),
                ("wrong-head", ["--workspace", "--compare-base", base,
                                "--compare-tested", base, "--compare-event", "push"],
                 "does not match checkout HEAD"),
                ("partial-comparison", ["--workspace", "--compare-base", base],
                 "comparison requires base, tested and event")):
            rejected, result = self.invoke(name, *args, check=False)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(reason, result.stderr)
            self.assertFalse((rejected / "receipt.json").exists())
        self.write("tests/basic.rs", "#[test]\nfn integration() { assert_eq!(10 + 10, 20); }\n")
        rejected, result = self.invoke("dirty", "--workspace", *options, check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("require a clean checkout", result.stderr)
        self.assertFalse((rejected / "receipt.json").exists())
        print(f"Native {sys.platform}: plan bound to fresh full-workspace receipt; 7 cases; no reuse")

    def routed_fixture(self, *, feature_difference=False, package="ordinary-other"):
        # The fixture router selects the changed ordinary package.
        dependencies = ('[dependencies]\nordinary-other = { path = "other", features = ["extra"] }\n'
                        if feature_difference else "")
        self.write("Cargo.toml", '[package]\nname = "tia-native-fixture"\n'
                   'version = "0.1.0"\nedition = "2021"\n'
                   '[workspace]\nmembers = ["other"]\nresolver = "2"\n' + dependencies)
        self.write("other/Cargo.toml", f'[package]\nname = "{package}"\n'
                   'version = "0.1.0"\nedition = "2021"\n[features]\nextra = []\n')
        extra = ('#[cfg(feature = "extra")]\n#[test]\nfn extra_case() { assert_eq!(4 + 4, 8); }\n'
                 if feature_difference else "")
        self.write("other/src/lib.rs", "#[test]\nfn arithmetic() { assert_eq!(2 + 2, 4); }\n" + extra)
        if package == "keld-host":
            self.write("other/tests/no_flag_macos.rs", "\n".join(
                f"#[test]\nfn item_{i}() {{ assert_eq!({i} + 1, {i+1}); }}" for i in range(6)))
        self.command("cargo", "generate-lockfile", "--offline")
        self.write("tools/ci-inputs.json", json.dumps({
            "schema": "keld.ci-inputs/v2",
            "known_inputs": ["Cargo.*", "src/*", "tests/*", "other/*", "tools/*",
                             ".config/*", ".gitignore"],
            "reader_sets": {"fixture": {"patterns": ["tools/ci_changes.sh"]}},
            "consumers": [{"owner": "ordinary fixture", "inputs": ["other/*"],
                           "reader_set": "fixture", "outputs": ["input_rust", "local_test"]}],
        }))
        self.write("tools/ci_changes.sh",
                   "printf '%s\\n' 'rust=true' "
                   "'check_os=[\"ubuntu-latest\",\"macos-latest\",\"windows-latest\"]' "
                   f"'packages={package}' 'ubuntu_packages={package}' "
                   "'gui=false'\n")
        self.command("git", "add", ".")
        self.command("git", "commit", "-qm", "two independent ordinary packages")
        base = self.command("git", "rev-parse", "HEAD").stdout.strip()
        self.write("other/src/lib.rs", "#[test]\nfn arithmetic() { assert_eq!(3 + 3, 6); }\n" + extra)
        self.command("git", "add", "other/src/lib.rs")
        self.command("git", "commit", "-qm", "ordinary test edit")
        tested = self.command("git", "rev-parse", "HEAD").stdout.strip()
        return tested, ["--compare-base", base, "--compare-tested", tested, "--compare-event", "push"]

    def existing_route_environment(self, package, *, gui=False):
        return {"KELD_TIA_RUST": "true", "KELD_TIA_GUI": "true" if gui else "false",
                "KELD_TIA_CHECK_OS": '["ubuntu-latest","macos-latest","windows-latest"]',
                "KELD_TIA_PACKAGES": package, "KELD_TIA_UBUNTU_PACKAGES": package}

    def test_receipt_io_failure_keeps_native_packages_running_and_fails_finish(self):
        import ci_validation_hosted_receipt as hosted

        platform_name = {"linux": "ubuntu-latest", "darwin": "macos-latest",
                         "win32": "windows-latest"}[sys.platform]
        script = hosted_step_script("test").replace("${{ matrix.os }}", platform_name)
        for name in ("ci_validation_hosted_receipt.py", "ci_validation_execute.py",
                     "ci_validation_run.py", "ci_validation_receipt.py",
                     "ci_validation_build_inputs.py", "ci_validation_plan.py", "ci_inputs.py"):
            self.write("tools/" + name, (WRAPPER.parent / name).read_text(encoding="utf-8"))
        self.write(".config/nextest.toml",
                   '[test-groups.macos-native-dmg]\nmax-threads = 1\n'
                   '[profile.ci]\nretries = 0\n'
                   '[[profile.ci.overrides]]\nfilter = "test(first_package_marker)"\n'
                   'test-group = "macos-native-dmg"\n')
        self.write(".config/nextest-empty-tool.toml", "")
        self.write("Cargo.toml", '[package]\nname = "tia-native-fixture"\n'
                   'version = "0.1.0"\nedition = "2021"\n[workspace]\nmembers = ["later"]\n')
        self.write("src/lib.rs",
                   '#[test]\nfn first_package_marker() {\n'
                   '    let dir = std::path::PathBuf::from(std::env::var_os("KELD_TIA_MARKER_DIR").unwrap());\n'
                   '    std::fs::write(dir.join("first-package-ran"), "yes").unwrap();\n'
                   '}\n'
                   '#[test]\nfn native_failure_is_preserved() {\n'
                   '    assert!(std::env::var_os("KELD_TIA_FIXTURE_FAIL").is_none());\n'
                   '}\n')
        self.write("later/Cargo.toml", '[package]\nname = "later-fixture"\n'
                   'version = "0.1.0"\nedition = "2021"\n')
        self.write("later/src/lib.rs",
                   '#[test]\nfn later_package_marker() {\n'
                   '    let dir = std::path::PathBuf::from(std::env::var_os("KELD_TIA_MARKER_DIR").unwrap());\n'
                   '    std::fs::write(dir.join("later-package-ran"), "yes").unwrap();\n'
                   '}\n')
        self.command("cargo", "generate-lockfile", "--offline")
        self.command("git", "add", ".")
        self.command("git", "commit", "-qm", "ordinary receipt-failure coverage fixture")
        head = self.command("git", "rev-parse", "HEAD").stdout.strip()
        marker_dir = self.root / "target" / "markers"
        marker_dir.mkdir(parents=True, exist_ok=True)
        missing_runner_temp = self.root / "target" / "runner-temp-unavailable"
        self.assertFalse(missing_runner_temp.exists())
        env = {"GITHUB_SHA": head, "KELD_CI_PACKAGES": "tia-native-fixture later-fixture",
               "KELD_CI_UBUNTU_PACKAGES": "tia-native-fixture later-fixture",
               "GITHUB_REPOSITORY": "fixture/ordinary", "GITHUB_RUN_ID": "1",
               "GITHUB_RUN_ATTEMPT": "1", "GITHUB_JOB": "check",
               "GITHUB_OUTPUT": (self.root / "target" / "step-output").as_posix(),
               "RUNNER_TEMP": str(missing_runner_temp),
               "KELD_TIA_MARKER_DIR": str(marker_dir)}
        bash = shutil.which("bash", path=self.env["PATH"])
        self.assertIsNotNone(bash)
        script_path = self.root / "target" / "receipt-failure-loop.sh"
        script_path.write_text(script, encoding="utf-8", newline="\n")

        result = self.command(bash, "--noprofile", "--norc", "-eo", "pipefail",
                              str(script_path), extra=env, check=False)
        # A receipt failure alone leaves the independent steps runnable. The
        # actual final workflow gate, not the package loop, must reject it.
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertFalse(Path(env["GITHUB_OUTPUT"]).exists())
        gate = hosted_step_script("Require native receipt after independent checks")
        gate_result = self.command(bash, "-c", gate, extra={"KELD_TIA_RECEIPT_OK": ""}, check=False)
        self.assertNotEqual(gate_result.returncode, 0)
        self.assertTrue((marker_dir / "first-package-ran").is_file())
        self.assertTrue((marker_dir / "later-package-ran").is_file())
        self.assertFalse(missing_runner_temp.exists())
        with self.assertRaises(ValueError):
            hosted.logged_execution(result.stdout)

        for marker in marker_dir.iterdir():
            marker.unlink()
        native_failure = self.command(
            bash, "--noprofile", "--norc", "-eo", "pipefail", str(script_path),
            extra=env | {"KELD_TIA_FIXTURE_FAIL": "1"}, check=False)
        self.assertEqual(native_failure.returncode, 100,
                         native_failure.stdout + native_failure.stderr)
        self.assertFalse((marker_dir / "later-package-ran").exists())

    @unittest.skipIf(os.name == "nt", "POSIX fake cargo launcher for native discovery failure")
    def test_prepare_native_discovery_failure_preserves_status_and_stops_loop(self):
        import ci_validation_hosted_receipt as hosted

        platform_name = {"linux": "ubuntu-latest", "darwin": "macos-latest",
                         "win32": "windows-latest"}[sys.platform]
        script = hosted_step_script("test").replace("${{ matrix.os }}", platform_name)
        for name in ("ci_validation_hosted_receipt.py", "ci_validation_execute.py",
                     "ci_validation_run.py", "ci_validation_receipt.py",
                     "ci_validation_build_inputs.py", "ci_validation_plan.py", "ci_inputs.py"):
            self.write("tools/" + name, (WRAPPER.parent / name).read_text(encoding="utf-8"))
        self.write(".config/nextest.toml", "[profile.ci]\nretries = 0\n")
        self.write("Cargo.toml", '[package]\nname = "tia-native-fixture"\n'
                   'version = "0.1.0"\nedition = "2021"\n[workspace]\nmembers = ["later"]\n')
        self.write("src/lib.rs", "#[test]\nfn first() { assert_eq!(2 + 2, 4); }\n")
        self.write("later/Cargo.toml", '[package]\nname = "later-fixture"\n'
                   'version = "0.1.0"\nedition = "2021"\n')
        self.write("later/src/lib.rs", "#[test]\nfn later() { assert_eq!(3 + 3, 6); }\n")
        self.command("cargo", "generate-lockfile", "--offline")
        self.command("git", "add", ".")
        self.command("git", "commit", "-qm", "ordinary native discovery failure fixture")
        head = self.command("git", "rev-parse", "HEAD").stdout.strip()
        real_cargo = shutil.which("cargo", path=self.env["PATH"])
        self.assertIsNotNone(real_cargo)
        fake_bin = self.root / "target" / "fake-bin"
        fake_bin.mkdir(parents=True, exist_ok=True)
        fake_cargo = fake_bin / "cargo"
        fake_cargo.write_text(
            "#!/bin/sh\n"
            "if [ \"$1\" = \"nextest\" ] && [ \"$2\" = \"list\" ]; then\n"
            "  printf 'list\\n' >> \"$KELD_TIA_CARGO_LOG\"\n"
            "  exit 37\n"
            "fi\n"
            "if [ \"$1\" = \"nextest\" ] && [ \"$2\" = \"run\" ]; then\n"
            "  printf 'run\\n' >> \"$KELD_TIA_CARGO_LOG\"\n"
            "fi\n"
            "exec \"$KELD_TIA_REAL_CARGO\" \"$@\"\n",
            encoding="utf-8")
        fake_cargo.chmod(0o755)
        cargo_log = self.root / "target" / "cargo-calls.log"
        marker_dir = self.root / "target" / "markers"
        marker_dir.mkdir(parents=True, exist_ok=True)
        runner_temp = self.root / "target" / "runner-temp"
        runner_temp.mkdir(parents=True, exist_ok=True)
        env = {"PATH": str(fake_bin) + os.pathsep + self.env["PATH"],
               "KELD_TIA_REAL_CARGO": real_cargo, "KELD_TIA_CARGO_LOG": str(cargo_log),
               "KELD_TIA_MARKER_DIR": str(marker_dir), "GITHUB_SHA": head,
               "KELD_CI_PACKAGES": "tia-native-fixture later-fixture",
               "KELD_CI_UBUNTU_PACKAGES": "tia-native-fixture later-fixture",
               "GITHUB_REPOSITORY": "fixture/ordinary", "GITHUB_RUN_ID": "1",
               "GITHUB_RUN_ATTEMPT": "1", "GITHUB_JOB": "check",
               "GITHUB_OUTPUT": (self.root / "target" / "step-output").as_posix(),
               "RUNNER_TEMP": str(runner_temp)}
        bash = shutil.which("bash", path=self.env["PATH"])
        self.assertIsNotNone(bash)
        script_path = self.root / "target" / "native-discovery-failure-loop.sh"
        script_path.write_text(script, encoding="utf-8", newline="\n")
        result = self.command(bash, "--noprofile", "--norc", "-eo", "pipefail",
                              str(script_path), extra=env, check=False)
        self.assertEqual(result.returncode, 37, result.stdout + result.stderr)
        self.assertEqual(cargo_log.read_text(encoding="utf-8").splitlines(), ["list"])
        self.assertFalse((marker_dir / "first-package-ran").exists())
        self.assertFalse((marker_dir / "later-package-ran").exists())
        destinations = list(runner_temp.glob("keld-tia-hosted*"))
        self.assertEqual(len(destinations), 1)
        self.assertFalse((destinations[0] / "execution.json").exists())
        self.assertNotIn(hosted.LOG_PREFIX, result.stdout)

    def test_literal_hosted_receipt_loop_fresh_coverage_and_failure(self):
        import ci_validation_hosted_receipt as hosted
        import ci_validation_hosted as observer
        import ci_validation_execute as executor

        # Exercise the actual checked-in shell block, not a Python recreation
        # of the command loop. The fixture has no product/security side effects.
        platform_name = {"linux": "ubuntu-latest", "darwin": "macos-latest",
                         "win32": "windows-latest"}[sys.platform]
        script = hosted_step_script("test").replace("${{ matrix.os }}", platform_name)
        self.assertIn("cargo nextest run", script)
        for name in ("ci_validation_hosted_receipt.py", "ci_validation_execute.py",
                     "ci_validation_run.py", "ci_validation_receipt.py",
                     "ci_validation_build_inputs.py", "ci_validation_plan.py", "ci_inputs.py"):
            self.write("tools/" + name, (WRAPPER.parent / name).read_text(encoding="utf-8"))
        self.write("Cargo.toml", '[package]\nname = "tia-native-fixture"\n'
                   'version = "0.1.0"\nedition = "2021"\n[workspace]\nmembers = ["empty"]\n')
        self.write("empty/Cargo.toml", '[package]\nname = "empty-fixture"\n'
                   'version = "0.1.0"\nedition = "2021"\n[lib]\ntest = false\n')
        self.write("empty/src/lib.rs", "pub fn arithmetic() -> u32 { 2 + 2 }\n")
        self.write(".config/nextest-empty-tool.toml", "")
        self.command("cargo", "generate-lockfile", "--offline")
        self.command("git", "add", ".")
        self.command("git", "commit", "-qm", "hosted ordinary receipt fixture")
        head = self.command("git", "rev-parse", "HEAD").stdout.strip()
        env = {"GITHUB_SHA": head, "KELD_CI_PACKAGES": "tia-native-fixture empty-fixture",
               "KELD_CI_UBUNTU_PACKAGES": "tia-native-fixture empty-fixture",
               "GITHUB_REPOSITORY": "fixture/ordinary", "GITHUB_RUN_ID": "1",
               "GITHUB_RUN_ATTEMPT": "1", "GITHUB_JOB": "check",
               "GITHUB_OUTPUT": (self.root / "target" / "step-output").as_posix(),
               "RUNNER_TEMP": str(self.root / "target")}
        # Use the same fail-fast Bash invocation GitHub Actions specifies.
        bash = shutil.which("bash", path=self.env["PATH"])
        self.assertIsNotNone(bash)
        script_path = self.root / "target" / "hosted-receipt-loop.sh"
        script_path.parent.mkdir(parents=True, exist_ok=True)
        script_path.write_text(script, encoding="utf-8", newline="\n")
        result = self.command(bash, "--noprofile", "--norc", "-eo", "pipefail",
                              str(script_path), extra=env)
        recorded = Path(env["GITHUB_OUTPUT"]).read_text(encoding="utf-8").splitlines()
        self.assertEqual(recorded, ["receipt_ok=true"])
        gate = hosted_step_script("Require native receipt after independent checks")
        self.command(bash, "-c", gate, extra={"KELD_TIA_RECEIPT_OK": recorded[0].removeprefix("receipt_ok=")})
        for wrong in ("", "false", "TRUE"):
            with self.subTest(receipt_ok=wrong):
                self.assertNotEqual(self.command(bash, "-c", gate, extra={"KELD_TIA_RECEIPT_OK": wrong},
                                                 check=False).returncode, 0)
        decoded = hosted.logged_execution(result.stdout)
        self.assertEqual(decoded["job"]["candidate"]["commit"], head)
        self.assertEqual(decoded["job"]["packages"], ["tia-native-fixture", "empty-fixture"])
        self.assertFalse(decoded["origin_authenticated"])
        self.assertFalse(decoded["reuse"]["admissible"])
        self.assertEqual(decoded["packages"]["tia-native-fixture"]["receipt"]["outcomes"]["counts"]["passed"], 7)
        self.assertEqual(decoded["packages"]["empty-fixture"]["receipt"]["outcomes"]["counts"]["passed"], 0)
        package_names = ["tia-native-fixture", "empty-fixture"]
        plan = {"candidate": {"tested_commit": head,
                              "tested_tree": self.command("git", "rev-parse", "HEAD^{tree}").stdout.strip()},
                "changed_paths": ["tests/basic.rs"]}
        route = {"packages": package_names, "ubuntu_packages": package_names}
        commands = [executor.existing_hosted_command(p, platform_name) for p in package_names]
        run = {"id": 1, "run_attempt": 1, "repository": {"full_name": "fixture/ordinary"}}
        observed = observer.receipt_observation(result.stdout.splitlines(), run,
                                                plan, route, platform_name, commands)
        self.assertEqual(observed["passed"], 7)
        self.assertEqual(observed["ignored"], 1)
        self.assertTrue(any("integration" in edge["passed_cases"] and "tests/basic.rs" in edge["changed_paths"]
                            for edge in observed["observed_changed_input_edges"]))
        self.assertFalse(observed["reuse"]["admissible"])
        with self.assertRaisesRegex(ValueError, "observed run identity differs"):
            observer.receipt_observation(result.stdout.splitlines(), dict(run, run_attempt=2),
                                         plan, route, platform_name, commands)
        runner = Path(env["RUNNER_TEMP"])
        destinations = set(runner.glob("keld-tia-hosted*"))
        self.assertEqual(len(destinations), 1)
        original = next(iter(destinations))
        old_receipt = (original / "tia-native-fixture" / "receipt.json").read_bytes()
        # Model interruption after all package receipts, before the aggregate.
        (original / "execution.json").unlink()
        repeated = self.command(bash, "--noprofile", "--norc", "-eo", "pipefail",
                                str(script_path), extra=env)
        new_destinations = set(runner.glob("keld-tia-hosted*")) - destinations
        self.assertEqual(len(new_destinations), 1, "repeat must allocate its own evidence directory")
        current = next(iter(new_destinations))
        self.assertFalse((original / "execution.json").exists())
        self.assertEqual((original / "tia-native-fixture" / "receipt.json").read_bytes(), old_receipt)
        self.assertTrue((current / "execution.json").exists())
        repeated_decoded = hosted.logged_execution(repeated.stdout)
        self.assertEqual(repeated_decoded["job"]["packages"], package_names)
        self.assertEqual(repeated_decoded["packages"]["tia-native-fixture"]["receipt"]["outcomes"]["counts"]["passed"], 7)
        self.assertNotEqual((current / "tia-native-fixture" / "receipt.json").read_bytes(), old_receipt)

        destinations.update(new_destinations)
        failed = self.command(bash, "--noprofile", "--norc", "-eo", "pipefail",
                              str(script_path), extra=env | {"KELD_TIA_FIXTURE_FAIL": "1"}, check=False)
        self.assertEqual(failed.returncode, 100, failed.stdout + failed.stderr)
        failed_destinations = set(runner.glob("keld-tia-hosted*")) - destinations
        self.assertEqual(len(failed_destinations), 1)
        destination = next(iter(failed_destinations))
        self.assertFalse((destination / "execution.json").exists())
        self.assertFalse((destination / "tia-native-fixture" / "receipt.json").exists())
        self.assertFalse((destination / "empty-fixture").exists())
        self.assertNotIn(hosted.LOG_PREFIX, failed.stdout)

    def test_hosted_ordinary_executor_runs_fresh_existing_selection(self):
        tested, args = self.routed_fixture()
        destination = self.root / "target" / "hosted-execute"
        self.command(sys.executable, "-B", str(EXECUTOR), *args, "--hosted-ordinary",
                     "--output", str(destination), extra=self.existing_route_environment("ordinary-other"))
        report = json.loads((destination / "execution.json").read_text(encoding="utf-8"))
        self.assertEqual(report["role"], "fresh-existing-hosted-ordinary-route")
        self.assertEqual(report["candidate"]["commit"], tested)
        self.assertFalse(report["required_check_authority"])
        self.assertFalse(report["reuse"]["admissible"])
        receipt = self.receipt(destination / "packages" / "ordinary-other")
        self.assertEqual(self.passed(receipt), {"arithmetic"})
        self.assertNotIn("--locked", receipt["invocation"]["run_command"])
        self.assertEqual(report["packages"][0]["separate_undiscovered_suites"], [])

    @unittest.skipUnless(sys.platform == "darwin", "native macOS ordinary split contract")
    def test_hosted_macos_ordinary_executor_keeps_separate_binary_uncompleted(self):
        _, args = self.routed_fixture(package="keld-host")
        destination = self.root / "target" / "hosted-macos"
        self.command(sys.executable, "-B", str(EXECUTOR), *args, "--hosted-ordinary",
                     "--output", str(destination), extra=self.existing_route_environment("keld-host"))
        report = json.loads((destination / "execution.json").read_text(encoding="utf-8"))
        ordinary = self.receipt(destination / "packages" / "keld-host")
        self.assertEqual(self.passed(ordinary), {"arithmetic"})
        self.assertEqual(report["counts"]["passed"], 1)
        self.assertEqual(report["packages"][0]["separate_undiscovered_suites"],
                         ordinary["outcomes"]["undiscovered_suites"])
        self.assertEqual(len(ordinary["outcomes"]["undiscovered_suites"]), 1)
        self.assertFalse(report["required_check_authority"])
        full_path, _ = self.invoke("hosted-full", "-p", "keld-host")
        full = self.receipt(full_path)
        qualifier = WRAPPER.with_name("ci_validation_qualify.py")
        incomplete = self.command(sys.executable, "-B", str(qualifier), "inputs",
                                  str(destination / "packages" / "keld-host"), str(full_path), check=False)
        self.assertNotEqual(incomplete.returncode, 0)
        self.assertEqual(incomplete.stdout, "")
        self.assertIn("separate macOS GUI observation is incomplete for package comparison",
                      incomplete.stderr)
        self.assertIn("ordinary retained reports verified", incomplete.stderr)
        # Missing retained output is a report error, not a verified partial run.
        split_dir = destination / "packages" / "keld-host"
        retained = split_dir / "junit.xml"
        moved = split_dir / "junit.xml.retained"
        retained.rename(moved)
        try:
            unavailable = self.command(sys.executable, "-B", str(qualifier), "inputs",
                                       str(split_dir), str(full_path), check=False)
            self.assertNotEqual(unavailable.returncode, 0)
            self.assertEqual(unavailable.stdout, "")
            self.assertIn("junit.xml", unavailable.stderr)
            self.assertNotIn("ordinary retained reports verified", unavailable.stderr)
        finally:
            moved.rename(retained)
        ids = lambda receipt: {(row["binary_id"], row["test_name"]) for row in receipt["outcomes"]["passed"]}
        union = ids(ordinary)
        for shard in range(1, 4):
            path, _ = self.invoke(f"hosted-separate-{shard}", "-p", "keld-host",
                                  "--test", "no_flag_macos", "--serial",
                                  "--partition", f"slice:{shard}/3")
            part = self.receipt(path)
            self.assertFalse(union & ids(part))
            union |= ids(part)
        self.assertEqual(len(union), 7)
        self.assertEqual(union, ids(full))

    def test_routed_package_observation_reconciles_fresh_full_and_package_runs(self):
        tested, args = self.routed_fixture()
        destination = self.root / "target" / "observe"
        self.command(sys.executable, "-B", str(OBSERVER), *args, "--output", str(destination))
        report = json.loads((destination / "observation.json").read_text(encoding="utf-8"))
        self.assertEqual(report["role"], "fresh-full-vs-routed-packages")
        self.assertTrue(report["advisory_only"])
        self.assertFalse(report["reuse"]["admissible"])
        self.assertEqual(report["candidate"]["commit"], tested)
        self.assertEqual(report["counts"], {"full_passed": 8, "routed_passed": 1,
                                            "full_ignored": 1, "routed_ignored": 0})
        self.assertEqual([row["package"] for row in report["packages"]], ["ordinary-other"])
        self.assertEqual(self.passed(self.receipt(destination / "full")),
                         {"tests::" + name for name in EXPECTED} | {"integration", "arithmetic"})
        self.assertEqual(self.passed(self.receipt(destination / "packages" / "ordinary-other")),
                         {"arithmetic"})
        failed = self.root / "target" / "observe-failure"
        result = self.command(sys.executable, "-B", str(OBSERVER), *args, "--output", str(failed),
                              extra={"KELD_TIA_FIXTURE_FAIL": "1"}, check=False)
        self.assertEqual(result.returncode, 100, result.stdout + result.stderr)
        self.assertFalse((failed / "observation.json").exists())
        self.assertFalse((failed / "packages").exists())
        print(f"Native {sys.platform}: full 8 vs routed package 1; both freshly executed; no reuse")

    def test_routed_package_observation_rejects_feature_inventory_difference(self):
        # A normal dependency's feature changes the actual full-workspace
        # inventory. Passing package-only tests do not establish parity.
        _, args = self.routed_fixture(feature_difference=True)
        destination = self.root / "target" / "observe-feature-difference"
        result = self.command(sys.executable, "-B", str(OBSERVER), *args,
                              "--output", str(destination), check=False)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("full/package inventory mismatch", result.stderr)
        self.assertFalse((destination / "observation.json").exists())
        self.assertIn("extra_case", self.passed(self.receipt(destination / "full")))
        self.assertEqual(self.passed(self.receipt(destination / "packages" / "ordinary-other")),
                         {"arithmetic"})

    def test_fresh_package_execution_uses_existing_native_route(self):
        tested, args = self.routed_fixture()
        destination = self.root / "target" / "execute"
        self.command(sys.executable, "-B", str(EXECUTOR), *args, "--output", str(destination))
        report = json.loads((destination / "execution.json").read_text(encoding="utf-8"))
        self.assertFalse(report["required_check_authority"])
        self.assertFalse(report["reuse"]["admissible"])
        self.assertEqual(report["candidate"]["commit"], tested)
        self.assertEqual(report["counts"], {"passed": 1, "ignored": 0})
        self.assertEqual([row["package"] for row in report["packages"]], ["ordinary-other"])
        self.assertEqual(self.passed(self.receipt(destination / "packages" / "ordinary-other")),
                         {"arithmetic"})
        self.assertFalse((destination / "full").exists())
        self.assertEqual(report["plan_sha256"],
                         hashlib.sha256((destination / "plan.json").read_bytes()).hexdigest())
        self.assertEqual(report["packages"][0]["receipt_sha256"],
                         hashlib.sha256((destination / "packages" / "ordinary-other"
                                         / "receipt.json").read_bytes()).hexdigest())
        prepared = self.root / "target" / "execute-prepared"
        self.command(sys.executable, "-B", str(EXECUTOR), *args, "--build-once",
                     "--output", str(prepared))
        prepared_report = json.loads((prepared / "execution.json").read_text(encoding="utf-8"))
        self.assertEqual(prepared_report["counts"], report["counts"])
        self.assertEqual(prepared_report["packages"][0]["preparation_mode"], "fresh-build-once")
        self.assertEqual(prepared_report["packages"][0]["build_inputs_sha256"],
                         hashlib.sha256((prepared / "packages" / "ordinary-other"
                                         / "build-inputs.json").read_bytes()).hexdigest())
        self.write("other/src/lib.rs", "#[test]\nfn arithmetic() { assert_eq!(1 + 1, 3); }\n")
        self.command("git", "add", "other/src/lib.rs")
        self.command("git", "commit", "-qm", "failing ordinary fixture")
        failed_head = self.command("git", "rev-parse", "HEAD").stdout.strip()
        failed = self.root / "target" / "execute-failure"
        result = self.command(sys.executable, "-B", str(EXECUTOR),
                              "--compare-base", tested, "--compare-tested", failed_head,
                              "--compare-event", "push", "--output", str(failed), check=False)
        self.assertEqual(result.returncode, 100, result.stdout + result.stderr)
        self.assertFalse((failed / "execution.json").exists())
        self.assertFalse((failed / "packages" / "ordinary-other" / "receipt.json").exists())


class RunnerContractTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="keld-tia-runner-contract-")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve() / "source"
        self.root.mkdir()

    def archive_and_list(self, inventory, reason):
        def run(command, *, cwd, stdout=None):
            if "archive" in command:
                Path(command[command.index("--archive-file") + 1]).write_bytes(b"fixture archive")
            elif "list" in command:
                stdout.write(json.dumps(inventory).encode())
            else:
                self.fail("test process was dispatched despite " + reason)
            return subprocess.CompletedProcess(command, 0)

        return run

    def runner_inventory_fixture(self, *, ignored=False):
        return {"rust-build-meta": {}, "test-count": 1, "rust-suites": {"fixture-lib": {
            "binary-id": "fixture-lib", "binary-name": "fixture", "package-name": "fixture",
            "kind": "lib", "status": "listed", "testcases": {
                "module::case": {"kind": "test", "ignored": ignored,
                                 "filter-match": ({"status": "mismatch", "reason": "ignored"}
                                                  if ignored else {"status": "matches"})},
            }}}}

    def runner_target_contract(self, inventory, *, baseline_override=None):
        target = {"kind": "lib", "name": "fixture"}
        platform_name = {"linux": "ubuntu-latest", "darwin": "macos-latest",
                         "win32": "windows-latest"}[sys.platform]
        baseline = receipt_tools.target_inventory(
            inventory, package="fixture", target=target,
            platform=platform_name, nextest_version="0.9.149")
        if baseline_override is not None:
            baseline = baseline_override
        return {"package": "fixture", "target": target, "platform": platform_name,
                "baseline": baseline, "family_test_cases": ["module::case"],
                "family_ignored_test_cases": [], "target_ignored_test_cases": []}

    def test_runner_refuses_candidate_change_after_discovery_before_dispatch(self):
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40,
                    "dirty": False, "working_changes_sha256": "c" * 64}
        changed = dict(identity, working_changes_sha256="d" * 64)
        inventory = self.runner_inventory_fixture()
        contract = self.runner_target_contract(inventory)
        destination = self.root.parent / (self.root.name + "-candidate-drift")

        try:
            with patch.object(native_runner, "candidate", side_effect=[identity, identity, changed]), \
                    patch.object(native_runner, "capture", side_effect=[
                        "cargo-nextest 0.9.149 (fixture)", "rustc fixture"]), \
                    patch.object(native_runner, "run_native", side_effect=self.archive_and_list(inventory, "candidate drift")) as run:
                with self.assertRaisesRegex(ValueError, "changed after native discovery and before execution"):
                    native_runner.run(
                        self.root, ["--locked", "-p", "fixture", "--lib", "-E", "(test(=module::case))"],
                        output=destination, expected_identity=identity,
                        expected_target_inventory=contract)
            self.assertEqual(run.call_count, 2)
            self.assertTrue((destination / "failure.json").is_file())
        finally:
            shutil.rmtree(destination, ignore_errors=True)

    def test_runner_refuses_target_inventory_drift_before_dispatch(self):
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40,
                    "dirty": False, "working_changes_sha256": "c" * 64}
        inventory = self.runner_inventory_fixture()
        wrong = {"case_count": 2, "sha256": "f" * 64}
        contract = self.runner_target_contract(inventory, baseline_override=wrong)
        destination = self.root.parent / (self.root.name + "-inventory-drift")

        try:
            with patch.object(native_runner, "candidate", side_effect=[identity, identity, identity]), \
                    patch.object(native_runner, "capture", side_effect=[
                        "cargo-nextest 0.9.149 (fixture)", "rustc fixture"]), \
                    patch.object(native_runner, "run_native", side_effect=self.archive_and_list(inventory, "inventory drift")) as run:
                with self.assertRaises(native_runner.TargetInventoryMismatch):
                    native_runner.run(
                        self.root, ["--locked", "-p", "fixture", "--lib", "-E", "(test(=module::case))"],
                        output=destination, expected_identity=identity,
                        expected_target_inventory=contract)
            self.assertEqual(run.call_count, 2)
            failure = json.loads((destination / "failure.json").read_text(encoding="utf-8"))
            self.assertFalse(failure["execution_started"])
            self.assertEqual(failure["phase"], "target-inventory-preflight")
        finally:
            shutil.rmtree(destination, ignore_errors=True)

    def test_runner_hard_refuses_newly_ignored_family_case_before_dispatch(self):
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40,
                    "dirty": False, "working_changes_sha256": "c" * 64}
        inventory = self.runner_inventory_fixture(ignored=True)
        contract = self.runner_target_contract(self.runner_inventory_fixture())
        destination = self.root.parent / (self.root.name + "-newly-ignored")

        try:
            with patch.object(native_runner, "candidate", return_value=identity), \
                    patch.object(native_runner, "capture", side_effect=[
                        "cargo-nextest 0.9.149 (fixture)", "rustc fixture"]), \
                    patch.object(native_runner, "run_native", side_effect=self.archive_and_list(inventory, "newly ignored case")) as run:
                with self.assertRaises(native_runner.TargetInventoryRefused):
                    native_runner.run(
                        self.root, ["--locked", "-p", "fixture", "--lib", "-E", "(test(=module::case))"],
                        output=destination, expected_identity=identity,
                        expected_target_inventory=contract)
            self.assertEqual(run.call_count, 2)
        finally:
            shutil.rmtree(destination, ignore_errors=True)

    def test_channel_table_reader_contract_requires_non_vacuity_case_on_all_platforms(self):
        import ci_inputs

        root = WRAPPER.parent.parent
        contract = ci_inputs.load(root)
        reader = contract["rust_test_inputs"]["reader_units"]["input_registry"]
        unit = next(item for item in reader["units"]
                    if item["target"] == {"kind": "test", "name": "channel_table_scan"})
        required = "scanned_capability_names_are_read_from_keld_guard_exports"
        self.assertEqual(reader["ownership"]["status"], "unresolved")
        for platform in ("ubuntu-latest", "macos-latest", "windows-latest"):
            with self.subTest(platform=platform):
                self.assertIn(required, unit["required_test_cases"][platform])
                self.assertEqual(len(unit["required_test_cases"][platform]), 9)

    def test_prepare_native_discovery_failure_status_is_preserved_on_every_platform(self):
        import ci_validation_hosted_receipt as hosted

        with tempfile.TemporaryDirectory(prefix="hosted prepare native status ") as temporary:
            root = Path(temporary)
            directory = root / "runner-temp"
            directory.mkdir()
            stdout, stderr = io.StringIO(), io.StringIO()
            with patch.object(hosted.Path, "cwd", return_value=root), \
                    patch.object(hosted.sys, "argv",
                                 ["ci_validation_hosted_receipt.py", "prepare", "sample"]), \
                    patch.object(hosted, "hosted_directory", return_value=directory), \
                    patch.object(hosted, "prepare", return_value=37) as prepare, \
                    contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
                self.assertEqual(hosted.main(), 37)
            prepare.assert_called_once()
            self.assertEqual(stdout.getvalue(), "")
            self.assertEqual(stderr.getvalue(), "")

if __name__ == "__main__":
    unittest.main()
