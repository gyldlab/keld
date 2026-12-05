"""Opt-in native qualification on an isolated, dependency-free Rust fixture.

Run on the real OS with the pinned Nextest installed. This is not product
acceptance, an execution omission rule, or a reusable result receipt.
"""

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


if __name__ == "__main__":
    unittest.main()
