"""Opt-in native qualification on an isolated, dependency-free Rust fixture.

Run on the real OS with the pinned Nextest installed. This is not product
acceptance, an execution omission rule, or a reusable result receipt.
"""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


WRAPPER = Path(__file__).with_name("ci_validation_run.py").resolve()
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


class NativeValidationFixture(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="keld-tia-native-")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.env = dict(os.environ)
        for key in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "KELD_TIA_FIXTURE_FAIL"):
            self.env.pop(key, None)
        self.env.update({
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_NOSYSTEM": "1",
            "CARGO_TARGET_DIR": str(self.root / "target"),
            "CARGO_NET_OFFLINE": "true",
            "PYTHONDONTWRITEBYTECODE": "1",
        })
        self.write("Cargo.toml", '[package]\nname = "tia-native-fixture"\n'
                   'version = "0.1.0"\nedition = "2021"\n')
        self.write("src/lib.rs", RUST_SOURCE)
        self.write("tests/basic.rs", "#[test]\nfn integration() { assert_eq!(8 + 8, 16); }\n")
        self.write(".config/nextest.toml", "[profile.ci]\nretries = 0\n")
        self.write(".gitignore", "target/\n")
        self.command("cargo", "generate-lockfile", "--offline")
        self.command("git", "init", "-q")
        self.command("git", "config", "maintenance.auto", "false")
        for key, value in (("user.name", "native-fixture"), ("user.email", "native-fixture@example.invalid"),
                           ("commit.gpgsign", "false")):
            self.command("git", "config", key, value)
        self.command("git", "add", ".")
        self.command("git", "commit", "-qm", "fixture")

    def write(self, name, content):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8", newline="\n")

    def command(self, *args, extra=None, check=True):
        result = subprocess.run(args, cwd=self.root, env=self.env | (extra or {}),
                                text=True, encoding="utf-8", errors="replace",
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=120)
        if check:
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        return result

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


if __name__ == "__main__":
    unittest.main()
