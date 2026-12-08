"""Ordinary local runner regressions with real temporary subprocesses."""

import json
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import threading
import unittest
from unittest import mock

import typescript_full as runner


FIXTURE = '''
from pathlib import Path
import sys
args = sys.argv[1:]
phase = {('install', '--frozen-lockfile'): 'install',
         ('run', 'typecheck'): 'typecheck', ('test',): 'test'}[tuple(args)]
if phase == 'install':
    Path('install.attempted').touch()
if phase == 'typecheck':
    assert Path('install.done').is_file()
    assert all((Path('..') / name / 'install.attempted').is_file()
               for name in ('kipc', 'api', 'electron'))
if phase == 'test':
    assert Path('typecheck.done').is_file()
print(Path.cwd().name, phase, flush=True)
if Path(phase + '.fail').exists():
    sys.exit(17)
Path(phase + '.done').touch()
'''


class FullRunTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.fixture = self.root / "fixture.py"
        self.fixture.write_text(FIXTURE, encoding="utf-8")
        self.packages = self.root / "packages/@keld"
        for name in ("kipc", "api", "electron"):
            directory = self.packages / name
            directory.mkdir(parents=True)
            (directory / "package.json").write_text("{}", encoding="utf-8")
        self.output = self.root / "logs"

    def execute(self, jobs=3):
        status = runner.run_full(self.root, self.output, jobs,
                                 (sys.executable, str(self.fixture)))
        return status, json.loads((self.output / "execution.json").read_text(encoding="utf-8"))

    def test_all_nine_commands_execute_and_keep_logs(self):
        status, report = self.execute()
        self.assertEqual(status, 0)
        self.assertEqual(set(report["packages"]), {"kipc", "api", "electron"})
        for name, phases in report["packages"].items():
            self.assertEqual([p["phase"] for p in phases], ["install", "typecheck", "test"])
            for phase in phases:
                self.assertEqual(phase["exit"], 0)
                self.assertEqual((self.output / phase["log"]).read_text().strip(),
                                 f"{name} {phase['phase']}")

    def test_failed_typecheck_preserves_exit_and_other_packages(self):
        (self.packages / "api/typecheck.fail").touch()
        status, report = self.execute(2)
        self.assertEqual(status, 17)
        self.assertEqual(report["exit"], 17)
        self.assertEqual([p["phase"] for p in report["packages"]["api"]],
                         ["install", "typecheck"])
        self.assertFalse((self.packages / "api/test.done").exists())
        self.assertTrue((self.packages / "electron/test.done").exists())
        self.assertTrue((self.packages / "kipc/test.done").exists())

    def test_failed_install_does_not_run_dependent_commands(self):
        (self.packages / "kipc/install.fail").touch()
        status, report = self.execute(1)
        self.assertEqual(status, 17)
        self.assertEqual([p["phase"] for p in report["packages"]["kipc"]], ["install"])
        self.assertFalse((self.packages / "kipc/typecheck.done").exists())
        self.assertTrue((self.packages / "api/test.done").exists())

    def test_failed_native_test_is_not_success(self):
        (self.packages / "electron/test.fail").touch()
        status, report = self.execute()
        self.assertEqual(status, 17)
        self.assertEqual(report["packages"]["electron"][-1]["exit"], 17)

    def test_two_workers_bound_package_checks(self):
        original = runner.run_phase
        lock = threading.Lock()
        barrier = threading.Barrier(2, timeout=5)
        active = peak = starts = 0

        def observed(root, output, name, phase, arguments, command, stop):
            nonlocal active, peak, starts
            if phase == "install":
                return original(root, output, name, phase, arguments, command, stop)
            with lock:
                active += 1
                peak = max(peak, active)
                starts += 1
                first = starts <= 2
            try:
                if first:
                    barrier.wait()
                return original(root, output, name, phase, arguments, command, stop)
            finally:
                with lock:
                    active -= 1

        with mock.patch.object(runner, "run_phase", side_effect=observed):
            status, _ = self.execute(2)
        self.assertEqual(status, 0)
        self.assertEqual(starts, 6)
        self.assertEqual(peak, 2)

    def test_missing_executable_is_reported_as_failure(self):
        status = runner.run_full(self.root, self.output, 3,
                                 (str(self.root / "absent-executable"),))
        self.assertNotEqual(status, 0)
        report = json.loads((self.output / "execution.json").read_text(encoding="utf-8"))
        for phases in report["packages"].values():
            self.assertEqual(len(phases), 1)
            self.assertNotEqual(phases[0]["exit"], 0)

    def test_interruption_before_checks_stops_new_phases(self):
        stop = runner.StopRequest()
        original = runner.run_phase

        def observed(root, output, name, phase, arguments, command, request):
            result = original(root, output, name, phase, arguments, command, request)
            if name == "electron" and phase == "install":
                request.request(signal.SIGINT)
            return result

        with mock.patch.object(runner, "run_phase", side_effect=observed):
            status = runner.run_full(self.root, self.output, 3,
                                     (sys.executable, str(self.fixture)), stop)
        self.assertEqual(status, 130)
        report = json.loads((self.output / "execution.json").read_text(encoding="utf-8"))
        self.assertEqual(report["interrupted_signal"], int(signal.SIGINT))
        self.assertTrue(all(len(phases) == 1 for phases in report["packages"].values()))

    def test_completion_uses_one_stop_observation_for_exit_and_report(self):
        # Request a stop immediately after the completion snapshot. The
        # completed run and its report must describe the same decision.
        class CompletionStop:
            completed = False
            reads = 0

            @property
            def signum(self):
                if self.completed:
                    self.reads += 1
                    if self.reads > 1:
                        return int(signal.SIGINT)
                return None

        stop = CompletionStop()
        original = runner.ThreadPoolExecutor

        class CompletionPool(original):
            def __exit__(self, *args):
                result = super().__exit__(*args)
                stop.completed = True
                return result

        with mock.patch.object(runner, "ThreadPoolExecutor", CompletionPool):
            status = runner.run_full(self.root, self.output, 2,
                                     (sys.executable, str(self.fixture)), stop)
        report = json.loads((self.output / "execution.json").read_text(encoding="utf-8"))
        self.assertEqual(status, 0)
        self.assertEqual(report["exit"], status)
        self.assertEqual(report["cli_exit"], status)
        self.assertIsNone(report["interrupted_signal"])
        self.assertEqual(stop.reads, 1)
        self.assertTrue(all(len(phases) == 3 for phases in report["packages"].values()))

    def test_interrupted_child_is_reaped(self):
        stop = runner.StopRequest()
        with subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"]) as child:
            stop.request(signal.SIGTERM)
            result = runner.wait_for_child(child, stop)
            self.assertNotEqual(result, 0)
            self.assertIsNotNone(child.poll())

    def test_invalid_jobs_and_existing_output_refuse_execution(self):
        for jobs in (0, 4):
            with self.assertRaises(ValueError):
                self.execute(jobs)
        self.output.mkdir()
        with self.assertRaises(FileExistsError):
            self.execute()
        self.assertFalse((self.packages / "kipc/install.done").exists())

    def test_missing_package_refuses_instead_of_reporting_partial_success(self):
        (self.packages / "electron/package.json").unlink()
        with self.assertRaisesRegex(ValueError, "package missing: electron"):
            self.execute()
        self.assertFalse(self.output.exists())


if __name__ == "__main__":
    unittest.main()
