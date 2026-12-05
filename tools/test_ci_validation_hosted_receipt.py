"""Contract tests for the additive hosted native evidence boundary."""

import contextlib
import io
import unittest
from pathlib import Path
from unittest import mock

import ci_validation_hosted_receipt as hosted


class HostedReceiptTests(unittest.TestCase):
    def test_exact_existing_command_shapes(self):
        for platform, prefix, extra in (
            ("ubuntu-latest", ["xvfb-run", "-a"], []),
            ("macos-latest", [], ["-E", "!binary(=no_flag_macos)"]),
            ("windows-latest", [], []),
        ):
            config = Path("target/ci-validation/hosted/keld-host/reporting.toml")
            listed, run = hosted.package_commands("keld-host", platform, config)
            reporting = ["--tool-config-file", "keld-ci:" + config.as_posix()]
            self.assertEqual(run, prefix + ["cargo", "nextest", "run", "-p", "keld-host",
                                            "--profile", "ci", "--no-tests=pass"] + extra + reporting)
            self.assertEqual(listed, prefix + ["cargo", "nextest", "list", "-p", "keld-host",
                                               "--profile", "ci"] + extra + reporting
                             + ["--message-format", "json"])

    def test_event_checkout_and_existing_route(self):
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40, "dirty": False}
        env = {"GITHUB_SHA": identity["commit"], "KELD_CI_PACKAGES": "one two",
               "KELD_CI_UBUNTU_PACKAGES": "two"}
        with mock.patch.object(hosted.native, "candidate", return_value=identity):
            with mock.patch.object(hosted.sys, "platform", "linux"):
                self.assertEqual(hosted.route(Path("."), env)["packages"], ["two"])
            with mock.patch.object(hosted.sys, "platform", "darwin"):
                self.assertEqual(hosted.route(Path("."), env)["packages"], ["one", "two"])
                for changed in (
                    {"GITHUB_SHA": "c" * 40},
                    {"KELD_CI_PACKAGES": "one one"},
                    {"KELD_CI_UBUNTU_PACKAGES": "three"},
                    {"KELD_CI_PACKAGES": "", "KELD_CI_UBUNTU_PACKAGES": ""},
                ):
                    with self.subTest(changed=changed), self.assertRaises(ValueError):
                        hosted.route(Path("."), env | changed)

    def test_chunked_log_records_are_integrity_checked_not_reuse_evidence(self):
        value = {"sample": "x" * 9000, "reuse": {"admissible": False}}
        stream = io.StringIO()
        with contextlib.redirect_stdout(stream):
            hosted.emit("package", "sample", value)
        lines = stream.getvalue().splitlines()
        self.assertGreater(len(lines), 1)
        timestamped = "\n".join("job\ttest\t2026-12-05T00:00:00.000Z " + line for line in lines)
        self.assertEqual(hosted.decode_records(timestamped), {("package", "sample"): value})
        for altered in (
            lines[:-1],
            lines + [lines[0]],
            [lines[0][:-1] + ("A" if lines[0][-1] != "A" else "B")] + lines[1:],
        ):
            with self.assertRaises(ValueError):
                hosted.decode_records("\n".join(altered))
        with self.assertRaisesRegex(ValueError, "complete hosted job"):
            hosted.logged_execution(stream.getvalue())


if __name__ == "__main__":
    unittest.main()
