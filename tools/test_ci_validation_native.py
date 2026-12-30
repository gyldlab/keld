"""Exercise the hosted workflow on an isolated, dependency-free Rust fixture.

Run on the real OS with the pinned Nextest installed. This is not product
acceptance, an execution omission rule, or a reusable result receipt.
"""

import contextlib
import copy
from datetime import datetime, timezone
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


WRAPPER = Path(__file__).with_name("ci_validation_run.py").resolve()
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

    def copy_receipt_tools(self):
        for name in ("ci_validation_hosted_receipt.py", "ci_validation_execute.py",
                     "ci_validation_run.py", "ci_validation_receipt.py",
                     "ci_validation_build_inputs.py", "ci_inputs.py", "ci_impact.py", "ci-inputs.json"):
            self.write("tools/" + name, (WRAPPER.parent / name).read_text(encoding="utf-8"))

    def test_receipt_gate_requires_selected_ubuntu_formatter(self):
        bash = shutil.which("bash")
        self.assertIsNotNone(bash)
        gate = hosted_step_script("Require native receipt after independent checks")
        cases = [
            ("ubuntu-latest", "true", "success", True),
            ("ubuntu-latest", "true", "skipped", False),
            ("ubuntu-latest", "true", "failure", False),
            ("ubuntu-latest", "true", "", False),
            ("ubuntu-latest", "false", "skipped", True),
            ("windows-latest", "true", "skipped", True),
            ("macos-latest", "true", "skipped", True),
        ]
        for os_name, required, outcome, expected in cases:
            with self.subTest(os=os_name, required=required, outcome=outcome):
                env = {"KELD_TIA_RECEIPT_OK": "true", "KELD_MATRIX_OS": os_name,
                       "KELD_RUSTFMT_REQUIRED": required, "KELD_UBUNTU_RUSTFMT": outcome}
                result = self.command(bash, "-c", gate, extra=env, check=False)
                self.assertEqual(result.returncode == 0, expected)

    def test_receipt_io_failure_keeps_native_packages_running_and_fails_finish(self):
        import ci_validation_hosted_receipt as hosted

        platform_name = {"linux": "ubuntu-latest", "darwin": "macos-latest",
                         "win32": "windows-latest"}[sys.platform]
        script = hosted_step_script("test").replace("${{ matrix.os }}", platform_name)
        self.copy_receipt_tools()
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
        self.copy_receipt_tools()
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

    def test_focused_workflow_retains_real_discovery_and_rejects_failure(self):
        import ci_validation_hosted_receipt as hosted

        self.copy_receipt_tools()
        platform = hosted.executor.NATIVE_PLATFORMS[sys.platform]
        package = "tia-native-fixture"
        owner = {"package": package, "target": {"kind": "lib", "name": "tia_native_fixture"},
                 "cases": ["tests::alpha"], "inventory": {platform: "0"*64}}
        reader = {"package": package, "target": {"kind": "test", "name": "basic"},
                  "cases": ["integration"], "whole": True}
        self.write("tools/ci-inputs.json", json.dumps({
            "schema": "keld.ci-inputs/v2", "consumers": [], "reader_sets": {},
            "test_targets": {"fixture": owner}, "registry_tests": [reader]}))
        self.command("git", "add", ".")
        self.command("git", "commit", "-qm", "focused execution")
        directory = self.root / "target"
        directory.mkdir()
        script = hosted_step_script("test").replace("${{ matrix.os }}", platform)
        command = [shutil.which("bash"), "--noprofile", "--norc", "-eo", "pipefail", "-c", script]
        env = {"KELD_CI_FOCUS": "fixture", "KELD_CI_PACKAGES": package,
               "KELD_CI_UBUNTU_PACKAGES": package, "RUNNER_TEMP": str(directory),
               "GITHUB_SHA": self.command("git", "rev-parse", "HEAD").stdout.strip(),
               "GITHUB_OUTPUT": str(directory / "outputs")}
        result = self.command(*command, extra=env)
        decoded = hosted.logged_execution(result.stdout)
        self.assertFalse(decoded["origin_authenticated"])
        self.assertFalse(decoded["reuse"]["admissible"])
        report = decoded["job"]
        self.assertEqual(report["schema"], "keld.focused-tests/v1")
        # An unknown full inventory widens to all active cases. The reader
        # is a separate binary and must also have a real passing outcome.
        self.assertEqual([t["outcomes"]["counts"]["passed"] for t in report["targets"]], [6, 1])
        for fault in ("duplicate", "lib_name", "missing_name", "exit", "scope", "command", "digest", "identities"):
            with self.subTest(fault=fault):
                changed = copy.deepcopy(report)
                row = changed["targets"][0]
                if fault == "duplicate":
                    changed["targets"].append(dict(row, target={"kind":"test", "name":"never_ran"}))
                elif fault == "lib_name":
                    row["target"]["name"] = "never_ran"
                elif fault == "missing_name":
                    del row["target"]["name"]
                elif fault == "exit":
                    row["outcomes"]["native_exit_code"] = False
                elif fault == "scope":
                    row["outcomes"]["scope"] = "workspace"
                elif fault == "identities":
                    for group in ("inventory", "outcomes"):
                        row[group]["ignored"][0]["test_name"] = "different"
                elif fault == "command":
                    del row["command"]
                else:
                    row["junit_sha256"] = "invalid"
                output = io.StringIO()
                with contextlib.redirect_stdout(output):
                    hosted.emit("job", platform, changed)
                with self.assertRaises(ValueError):
                    hosted.logged_execution(output.getvalue())
        self.assertEqual(Path(env["GITHUB_OUTPUT"]).read_text().splitlines(), ["receipt_ok=true"])
        Path(env["GITHUB_OUTPUT"]).unlink()
        failed = self.command(*command, extra=env | {"KELD_TIA_FIXTURE_FAIL": "1"}, check=False)
        self.assertEqual(failed.returncode, 100, failed.stderr)
        self.assertNotIn(hosted.LOG_PREFIX, failed.stdout)
        self.assertFalse(Path(env["GITHUB_OUTPUT"]).exists())

        # An invalid OS in a pin must never skip a failing owner.
        policy = json.loads((self.root / "tools/ci-inputs.json").read_text())
        owner = policy["test_targets"]["fixture"]
        for inventory, status in (({}, 100), ({"macos-latset": "0"*64}, 1)):
            owner["inventory"] = inventory
            self.write("tools/ci-inputs.json", json.dumps(policy))
            self.command("git", "commit", "-qam", "exercise invalid or missing pin")
            env["GITHUB_SHA"] = self.command("git", "rev-parse", "HEAD").stdout.strip()
            failed = self.command(*command, extra=env | {"KELD_TIA_FIXTURE_FAIL": "1"}, check=False)
            self.assertEqual(failed.returncode, status, failed.stderr)
            self.assertFalse(Path(env["GITHUB_OUTPUT"]).exists())

    def test_direct_fresh_proof_is_not_forwarded_and_context_changes_rerun(self):
        import ci_validation_hosted_receipt as hosted

        self.copy_receipt_tools()
        platform = hosted.executor.NATIVE_PLATFORMS[sys.platform]
        package = "tia-native-fixture"
        policy = {"schema": "keld.ci-inputs/v2", "consumers": [], "reader_sets": {},
                  "test_targets": {package+"-basic": {"path":"tests/basic.rs","package":package,
                                  "target":{"kind":"test","name":"basic"}, "whole":True}},
                  "reusable_tests": [package+"-basic"],
                  "registry_tests": [{"package":package, "target":{"kind":"lib","name":"tia_native_fixture"},
                                      "cases":["tests::alpha"], "whole":True}]}
        self.write("tests/basic.rs", """#[test]
fn integration() {
    if let Some(path) = std::env::var_os("KELD_TIA_WRITE_CONFIG") {
        std::fs::write(path, "[env]\\n").unwrap();
    }
}
""")
        self.write("tools/ci-inputs.json", json.dumps(policy))
        self.command("git", "add", ".")
        self.command("git", "commit", "-qm", "workflow base")
        base = self.command("git", "rev-parse", "HEAD").stdout.strip()
        self.command("git", "commit", "--allow-empty", "-qm", "fixture")
        merge = self.command("git", "commit-tree", "HEAD^{tree}", "-p",base,"-p","HEAD","-m","preview").stdout.strip()
        self.command("git", "checkout", "-q", "--detach", merge)
        directory = self.root / "target"
        directory.mkdir()
        out = directory / "outputs"
        script = hosted_step_script("test").replace("${{ matrix.os }}", platform)
        command = [shutil.which("bash"), "--noprofile", "--norc", "-eo", "pipefail", "-c", script]
        env = {"KELD_CI_FOCUS": package+"-basic", "KELD_CI_PACKAGES":package,
               "KELD_CI_UBUNTU_PACKAGES":package, "RUNNER_TEMP":str(directory), "GITHUB_SHA":merge,
               "GITHUB_OUTPUT":str(out), "ImageOS":"test", "ImageVersion":"1", "RUNNER_ARCH":"fixture"}
        if sys.platform == "linux":
            # Exercise clean-context reuse even when setup-python sets this globally.
            env["LD_LIBRARY_PATH"] = ""
        first = self.command(*command, extra=env)
        self.assertIn("CI impact: tia-native-fixture basic", first.stdout)
        lines = dict(line.split("=",1) for line in out.read_text().splitlines())
        if sys.platform == "win32":
            self.assertNotIn("fresh", lines)
            proof = "0" * 64
        else:
            proof = lines["fresh"]
            self.assertRegex(proof, "^[0-9a-f]{64}$")
        prior = {"run":37, "tree":base, "created_at":datetime.now(timezone.utc).isoformat(),
                 "jobs":{platform:[proof]}}
        env["KELD_CI_PROOFS"] = json.dumps(prior)
        out.unlink()
        second = self.command(*command, extra=env)
        if sys.platform == "win32":
            self.assertIn("CI impact: tia-native-fixture basic", second.stdout)
            self.assertNotIn("reusing tia-native-fixture-basic", second.stdout)
        else:
            self.assertIn("reusing tia-native-fixture-basic from run 37", second.stdout)
            self.assertNotIn("CI impact: tia-native-fixture basic", second.stdout)
        self.assertIn("CI impact: tia-native-fixture tia_native_fixture", second.stdout)
        self.assertEqual(out.read_text().splitlines(), ["receipt_ok=true"])
        out.unlink()
        cargo_home = directory / "cargo-home"
        cargo_home.mkdir()
        (cargo_home / "config.toml").write_text("[env]\n", encoding="utf-8")
        configured = self.command(*command, extra=env | {"CARGO_HOME": str(cargo_home)})
        self.assertIn("CI impact: tia-native-fixture basic", configured.stdout)
        self.assertNotIn("reusing tia-native-fixture-basic", configured.stdout)
        self.assertEqual(out.read_text().splitlines(), ["receipt_ok=true"])
        out.unlink()
        config = cargo_home / "config.toml"
        config.unlink()
        created = self.command(*command, extra=env | {"CARGO_HOME": str(cargo_home),
                               "KELD_CI_PROOFS": "{}", "KELD_TIA_WRITE_CONFIG": str(config)})
        self.assertIn("CI impact: tia-native-fixture basic", created.stdout)
        self.assertTrue(config.is_file())
        self.assertEqual(out.read_text().splitlines(), ["receipt_ok=true"])
        out.unlink()
        if sys.platform != "win32":
            for bad in (None, "invalid", "2000-01-01T00:00:00Z", "2999-01-01T00:00:00Z", "missing"):
                candidate = dict(prior, created_at=bad)
                if bad == "missing":
                    del candidate["created_at"]
                stale = self.command(*command, extra=env | {"KELD_CI_PROOFS": json.dumps(candidate)})
                self.assertIn("CI impact: tia-native-fixture basic", stale.stdout)
                self.assertNotIn("reusing tia-native-fixture-basic", stale.stdout)
                out.unlink()
        loader_dir = directory / "loader-path"
        loader_dir.mkdir()
        loader_name = {"linux": "LD_LIBRARY_PATH", "darwin": "DYLD_LIBRARY_PATH",
                       "win32": "PATH"}[sys.platform]
        loader_value = os.pathsep.join(filter(None, (self.env.get(loader_name, ""), str(loader_dir))))
        if sys.platform == "win32":
            changed_loader = self.command(*command, extra=env | {loader_name: loader_value})
        else:
            # macOS system Bash removes DYLD_* at startup; export it after Bash starts.
            loader_script = f'export {loader_name}="$KELD_TIA_LOADER_VALUE"\n' + script
            loader_command = [shutil.which("bash"), "--noprofile", "--norc", "-eo", "pipefail", "-c", loader_script]
            changed_loader = self.command(*loader_command, extra=env | {"KELD_TIA_LOADER_VALUE": loader_value})
        self.assertIn("CI impact: tia-native-fixture basic", changed_loader.stdout)
        self.assertNotIn("reusing tia-native-fixture-basic", changed_loader.stdout)
        loader_lines = dict(line.split("=", 1) for line in out.read_text().splitlines())
        self.assertEqual(loader_lines["receipt_ok"], "true")
        self.assertNotIn("fresh", loader_lines)
        out.unlink()
        changed = self.command(*command, extra=env | {"ImageVersion":"2"})
        self.assertIn("CI impact: tia-native-fixture basic", changed.stdout)
        self.assertNotIn(proof, out.read_text())
        out.unlink()

        # Feed an otherwise matching prior proof to the raw-bytes policy identity.
        # The current policy must run this clock-bound target even when focused.
        self.command("git", "checkout", "-q", "--detach", merge + "^2")
        policy["test_targets"] = {"keld-ipc-raw_bytes": policy["test_targets"][package+"-basic"]}
        policy["reusable_tests"] = json.loads((WRAPPER.parent / "ci-inputs.json").read_text())["reusable_tests"]
        self.write("tools/ci-inputs.json", json.dumps(policy))
        self.command("git", "commit", "-qam", "use current raw-bytes policy")
        raw_merge = self.command("git", "commit-tree", "HEAD^{tree}", "-p", base, "-p", "HEAD",
                                 "-m", "raw preview").stdout.strip()
        self.command("git", "checkout", "-q", "--detach", raw_merge)
        raw_env = env | {"KELD_CI_FOCUS": "keld-ipc-raw_bytes", "GITHUB_SHA": raw_merge}
        raw = self.command(*command, extra=raw_env)
        self.assertIn("CI impact: tia-native-fixture basic", raw.stdout)
        self.assertNotIn("reusing keld-ipc-raw_bytes", raw.stdout)
        self.assertEqual(out.read_text().splitlines(), ["receipt_ok=true"])

    def test_literal_hosted_receipt_loop_fresh_coverage_and_failure(self):
        import ci_validation_hosted_receipt as hosted

        # Exercise the actual checked-in shell block, not a Python recreation
        # of the command loop. The fixture has no product/security side effects.
        platform_name = {"linux": "ubuntu-latest", "darwin": "macos-latest",
                         "win32": "windows-latest"}[sys.platform]
        script = hosted_step_script("test").replace("${{ matrix.os }}", platform_name)
        self.assertIn("cargo nextest run", script)
        self.copy_receipt_tools()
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
