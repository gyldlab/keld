"""Check the runner's evidence requirements without launching native processes."""
import contextlib
import io
import json
import pathlib
import tempfile
import unittest
from unittest.mock import patch

import run as runner


class FixtureProcess:
    pid = 123
    returncode = None

    def __init__(self, output, case, options):
        self.output = output
        self.case = case
        self.options = options

    def poll(self):
        return self.returncode

    def wait(self, timeout=None):
        if self.returncode is None:
            requests = 2 if self.case == "veto" else 1
            events = (
                ["ready_window 42"]
                + ["native_request"] * self.options.get("requests", requests)
                + ["modal_service"] * self.options.get("modal", requests)
                + self.options.get("order", ["owner_released", "worker_joined", "reply_yes"])
                + self.options.get("extra", [])
            )
            (self.output / "stdout.txt").write_text("\n".join(events) + "\n")
            (self.output / "saved.txt").write_bytes(
                self.options.get("saved", b"fixture document saved\n")
            )
            self.returncode = self.options.get("exit_code", 0)
        return self.returncode

    def terminate(self):
        self.returncode = -15

    def kill(self):
        self.returncode = -9


class RunnerTests(unittest.TestCase):
    def run_case(self, case, **options):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            output = root / "result"
            for name in ("fixture.rs", "fixture.m", "sender.m", "run.py", "fixture"):
                (root / name).write_bytes(b"test-only input")
            proc = FixtureProcess(output, case, options)
            quit_count = census_count = 0

            def call(mode, pid):
                nonlocal quit_count, census_count
                self.assertEqual(pid, proc.pid)
                if mode == "census":
                    census_count += 1
                    windows = [42]
                    if census_count == 2:
                        windows = options.get("veto_census", windows)
                        if not options.get("veto_alive", True):
                            proc.returncode = 1
                    exit_code = options.get("veto_census_exit", 0) if census_count == 2 else 0
                    return {"mode": mode, "exit": exit_code, "stdout": json.dumps(windows), "stderr": ""}
                self.assertEqual(mode, "quit")
                quit_count += 1
                if case == "veto" and quit_count == 1:
                    if options.get("veto_saved", False):
                        (output / "saved.txt").write_bytes(b"early save")
                    reply = "native_reply -128"
                else:
                    reply = options.get("final_reply", "native_reply 0")
                exit_code = options.get("final_exit", 0) if case != "veto" or quit_count > 1 else 0
                return {"mode": mode, "exit": exit_code, "stdout": reply, "stderr": ""}

            def wait_line(proc_arg, file, prefix, timeout=15):
                self.assertIs(proc_arg, proc)
                if prefix == "ready_window ":
                    return "ready_window 42"
                if prefix == "veto_window ":
                    return options.get("veto_window", "veto_window 42")
                self.assertEqual(prefix, "veto_reply_returned")
                return prefix

            with (
                patch.object(runner, "root", root),
                patch.object(runner, "exe", root / "fixture"),
                patch.object(runner.subprocess, "Popen", return_value=proc),
                patch.object(runner, "call", side_effect=call),
                patch.object(runner, "wait_line", side_effect=wait_line),
                patch.object(runner.time, "sleep"),
                contextlib.redirect_stdout(io.StringIO()),
            ):
                passed = runner.run(case, output)
            result = json.loads((output / "result.json").read_text())
            self.assertEqual(passed, result["state"] == "PASS")
            return result

    def test_clean_success(self):
        result = self.run_case("clean")
        self.assertEqual(result["state"], "PASS")
        self.assertEqual(result["runner_signals"], [])

    def test_veto_success(self):
        result = self.run_case("veto")
        self.assertEqual(result["state"], "PASS")
        self.assertEqual(result["runner_signals"], [])

    def test_completion_failures(self):
        cases = (
            ({"final_reply": "native_reply -128"}, "expected native success reply"),
            ({"final_exit": 1}, "expected native success reply"),
            ({"exit_code": 1}, "fixture exit must be zero"),
            ({"requests": 2}, "unexpected native request count"),
            ({"modal": 0}, "missing or extra modal service"),
            ({"extra": ["reply_yes"]}, "expected one affirmative reply"),
            ({"order": ["worker_joined", "owner_released", "reply_yes"]}, "cleanup must precede"),
            ({"order": ["owner_released", "reply_yes"]}, "cleanup must precede"),
            ({"saved": b"wrong bytes"}, "unexpected saved document bytes"),
            ({"extra": ["cleanup_failed"]}, "fixture reported a failure event"),
        )
        for options, diagnostic in cases:
            with self.subTest(options=options):
                result = self.run_case("clean", **options)
                self.assertEqual(result["state"], "FAIL")
                self.assertIn(diagnostic, result["failure"])

    def test_veto_failures(self):
        cases = (
            ({"veto_window": "veto_window 99"}, "veto window identity changed"),
            ({"veto_census": []}, "veto did not preserve"),
            ({"veto_census_exit": 1}, "veto did not preserve"),
            ({"veto_alive": False}, "veto did not preserve"),
            ({"veto_saved": True}, "veto must preserve worker custody"),
        )
        for options, diagnostic in cases:
            with self.subTest(options=options):
                result = self.run_case("veto", **options)
                self.assertEqual(result["state"], "FAIL")
                self.assertIn(diagnostic, result["failure"])


if __name__ == "__main__":
    unittest.main()
