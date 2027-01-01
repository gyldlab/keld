"""Ordinary local runner regressions with real temporary subprocesses."""

import json
import os
from pathlib import Path
import select
import signal
import subprocess
import sys
import tempfile
import threading
import time
from types import SimpleNamespace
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


class WaitErrorTests(unittest.TestCase):
    def run_failed_wait(self, child):
        with (
            mock.patch.object(Path, "open") as open_log,
            mock.patch.object(runner.subprocess, "Popen", return_value=child),
            mock.patch.object(runner, "wait_for_child", side_effect=OSError("phase wait failed")),
            mock.patch.object(runner.os, "killpg", create=True) as kill_group,
        ):
            row = runner.run_phase(Path("root"), Path("logs"), "kipc", "test",
                                   runner.TEST, ("bun",), runner.StopRequest())
        self.assertEqual(row["exit"], 1)
        kill_group.assert_not_called()
        self.assertEqual([call[0] for call in child.mock_calls], ["__enter__", "kill", "wait"])
        child.kill.assert_called_once_with()
        child.wait.assert_called_once_with(timeout=3)
        return open_log.return_value.__enter__.return_value.write.call_args.args[0]

    def test_wait_error_reaps_only_the_owned_child_with_a_timeout(self):
        child = mock.MagicMock(returncode=None)
        child.__enter__.return_value = child
        log = self.run_failed_wait(child)
        self.assertEqual(log, b"Could not execute command: phase wait failed\n")

    def test_wait_error_stays_primary_when_child_cleanup_fails(self):
        child = mock.MagicMock(returncode=None)
        child.__enter__.return_value = child
        child.kill.side_effect = OSError("stop failed")
        child.wait.side_effect = subprocess.TimeoutExpired("bun", 3)
        log = self.run_failed_wait(child)
        self.assertEqual(log.splitlines()[0], b"Could not execute command: phase wait failed")
        self.assertIn(b"Could not stop child after wait failure: stop failed", log)
        self.assertIn(b"Could not reap child after wait failure:", log)


    def test_other_wait_errors_keep_normal_popen_context_cleanup(self):
        child = mock.MagicMock()
        child.__enter__.return_value = child
        error = RuntimeError("unexpected wait failure")
        with (
            mock.patch.object(Path, "open"),
            mock.patch.object(runner.subprocess, "Popen", return_value=child),
            mock.patch.object(runner, "wait_for_child", side_effect=error),
            self.assertRaises(RuntimeError) as caught,
        ):
            runner.run_phase(Path("root"), Path("logs"), "kipc", "test",
                             runner.TEST, ("bun",), runner.StopRequest())
        self.assertIs(caught.exception, error)
        child.__exit__.assert_called_once()
        self.assertEqual(child.__exit__.call_args.args[-3:-1], (RuntimeError, error))
        child.kill.assert_not_called()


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

    def descendant_probe(self, package, stem):
        """A private POSIX FIFO is held open for the lifetime of the fixture child."""
        fifo = package / (stem + ".pipe")
        ready = package / (stem + ".ready")
        release = package / (stem + ".release")
        expired = package / (stem + ".expired")
        os.mkfifo(fifo, 0o600)
        reader = os.open(fifo, os.O_RDONLY | os.O_NONBLOCK)
        self.addCleanup(os.close, reader)
        descendant = f"""from pathlib import Path
import signal, time
signal.signal(signal.SIGTERM, signal.SIG_IGN)
with open({fifo.name!r}, "wb", buffering=0):
    Path({ready.name!r}).touch()
    end = time.monotonic() + 60
    while not Path({release.name!r}).exists():
        if time.monotonic() >= end:
            Path({expired.name!r}).touch()
            break
        time.sleep(0.02)
"""
        return descendant, ready, release, expired, reader

    def assert_descendant_exited(self, reader, expired):
        # EOF before releasing the child proves that its writer closed.
        # Natural fixture expiry is explicitly not successful cleanup.
        readable, _, _ = select.select([reader], [], [], 2)
        self.assertEqual(readable, [reader], "ordinary descendant still owns its pipe")
        self.assertEqual(os.read(reader, 1), b"")
        self.assertFalse(expired.exists(), "descendant expired instead of being stopped")

    @unittest.skipUnless(os.name == "posix", "POSIX owned process-group cancellation")
    def test_interruption_stops_owned_package_descendant(self):
        package = self.packages / "kipc"
        descendant, ready, release, expired, reader = self.descendant_probe(package, "descendant")
        replacement = ("if phase == 'test' and Path.cwd().name == 'kipc':\n"
                       "    import subprocess, time\n"
                       f"    subprocess.Popen([sys.executable, '-c', {descendant!r}])\n"
                       "    time.sleep(20)\n"
                       "print(Path.cwd().name, phase, flush=True)")
        line = "print(Path.cwd().name, phase, flush=True)"
        self.assertEqual(FIXTURE.count(line), 1)
        self.fixture.write_text(FIXTURE.replace(line, replacement), encoding="utf-8")
        stop = runner.StopRequest()

        def interrupt():
            end = time.monotonic() + 8
            while not ready.exists() and time.monotonic() < end:
                time.sleep(0.02)
            stop.request(signal.SIGTERM)

        controller = threading.Thread(target=interrupt)
        controller.start()
        try:
            status = runner.run_full(self.root, self.output, 1,
                                     (sys.executable, str(self.fixture)), stop)
            self.assertTrue(ready.exists(), "descendant did not reach the ordinary ready marker")
            self.assertEqual(status, 143)
            report = json.loads((self.output / "execution.json").read_text(encoding="utf-8"))
            self.assertEqual(report["interrupted_signal"], int(signal.SIGTERM))
            self.assertEqual(report["cli_exit"], 143)
            self.assert_descendant_exited(reader, expired)
        finally:
            release.touch()
            controller.join(timeout=9)
            # Let an ordinary surviving fixture exit before closing its reader.
            select.select([reader], [], [], 2)
        self.assertFalse(controller.is_alive())

    @unittest.skipUnless(os.name == "posix", "POSIX owned process-group cancellation")
    def test_interruption_observed_at_leader_exit_stops_remaining_group(self):
        package = self.packages / "kipc"
        descendant, ready, release, expired, reader = self.descendant_probe(
            package, "exit-descendant")
        leader = ("from pathlib import Path\nimport subprocess, sys, time\n"
                  f"subprocess.Popen([sys.executable, '-c', {descendant!r}])\n"
                  "end = time.monotonic() + 8\n"
                  "while not Path('exit-descendant.ready').exists() and time.monotonic() < end:\n"
                  "    time.sleep(0.02)\n")
        stop = runner.StopRequest()
        try:
            with subprocess.Popen([sys.executable, "-c", leader], cwd=package,
                                  start_new_session=True) as child:
                native_wait = child.wait
                native_waitid = os.waitid

                def timed_wait(*args, **kwargs):
                    result = native_wait(*args, **kwargs)
                    if kwargs.get("timeout") == 0.1:
                        stop.request(signal.SIGTERM)
                    return result

                def observe_exit(*args, **kwargs):
                    result = native_waitid(*args, **kwargs)
                    if result is not None and result.si_pid == child.pid:
                        stop.request(signal.SIGTERM)
                    return result

                # Request the stop at the real leader-exit observation. The old
                # timed wait has already reaped it; the new observation has not.
                with mock.patch.object(child, "wait", side_effect=timed_wait), \
                        mock.patch.object(os, "waitid", side_effect=observe_exit):
                    runner.wait_for_child(child, stop, owned_group=True)
                self.assertTrue(ready.exists())
                self.assertEqual(stop.signum, int(signal.SIGTERM))
                self.assertIsNotNone(child.returncode)
                self.assert_descendant_exited(reader, expired)
        finally:
            release.touch()
            select.select([reader], [], [], 2)

    @unittest.skipUnless(os.name == "posix", "POSIX owned process-group cancellation")
    def test_owned_group_wait_reaps_only_terminal_status(self):
        for nonterminal in (os.CLD_STOPPED, os.CLD_TRAPPED, os.CLD_CONTINUED):
            for terminal in (os.CLD_EXITED, os.CLD_KILLED, os.CLD_DUMPED):
                with self.subTest(nonterminal=nonterminal, terminal=terminal):
                    child = mock.Mock(pid=12345, returncode=None)
                    child.wait.return_value = 17
                    statuses = [SimpleNamespace(si_pid=child.pid, si_code=nonterminal),
                                SimpleNamespace(si_pid=child.pid, si_code=terminal)]
                    with mock.patch.object(os, "waitid", side_effect=statuses) as observe, \
                            mock.patch.object(runner.time, "sleep") as pause:
                        self.assertEqual(runner.wait_for_owned_group(child, runner.StopRequest()), 17)
                    self.assertEqual(observe.call_count, 2)
                    pause.assert_called_once_with(0.1)
                    child.wait.assert_called_once_with()

    @unittest.skipUnless(os.name == "posix", "POSIX stopped owned process-group cancellation")
    def test_stopped_owned_child_remains_cancellable(self):
        stop = runner.StopRequest()
        with subprocess.Popen([sys.executable, "-c",
                               "import os, signal; os.kill(os.getpid(), signal.SIGSTOP)"],
                              start_new_session=True) as child:
            pool = runner.ThreadPoolExecutor(max_workers=1)
            try:
                deadline = time.monotonic() + 5
                while time.monotonic() < deadline:
                    status = os.waitid(os.P_PID, child.pid, os.WSTOPPED | os.WNOHANG | os.WNOWAIT)
                    if status is not None and status.si_code == os.CLD_STOPPED:
                        break
                    time.sleep(0.02)
                else:
                    self.fail("owned fixture did not stop")

                # Request cancellation after the worker either continues polling
                # or incorrectly enters the blocking wait on the stopped child.
                progressed = threading.Event()
                actual_wait, actual_sleep = child.wait, time.sleep

                def observe_wait(*args, **kwargs):
                    progressed.set()
                    return actual_wait(*args, **kwargs)

                def observe_sleep(seconds):
                    if seconds == 0.1:
                        progressed.set()
                    actual_sleep(seconds)

                with mock.patch.object(child, "wait", side_effect=observe_wait), \
                        mock.patch.object(runner.time, "sleep", side_effect=observe_sleep):
                    result = pool.submit(runner.wait_for_owned_group, child, stop)
                    self.assertTrue(progressed.wait(5), "worker did not observe stopped child")
                    stop.request(signal.SIGTERM)
                    self.assertLess(result.result(timeout=10), 0)
                self.assertIsNotNone(child.returncode)
            finally:
                # A failing regression may be blocked in wait. Terminate only
                # this unreaped, test-owned group before joining the worker.
                if child.returncode is None:
                    try:
                        os.killpg(child.pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
                pool.shutdown(wait=True)

    @unittest.skipUnless(sys.platform == "darwin", "Darwin zombie-group semantics")
    def test_darwin_zombie_only_group_can_be_reaped(self):
        with subprocess.Popen([sys.executable, "-c", "pass"],
                              start_new_session=True) as child:
            observed = os.waitid(os.P_PID, child.pid, os.WEXITED | os.WNOWAIT)
            self.assertEqual(observed.si_code, os.CLD_EXITED)
            self.assertTrue(runner.darwin_owned_group_has_exited(child))
            self.assertIsNone(child.returncode)
            self.assertEqual(runner.stop_owned_group(child), 0)

    @unittest.skipUnless(sys.platform == "darwin", "Darwin zombie-group semantics")
    def test_darwin_ambiguous_group_membership_preserves_refusal(self):
        import ctypes

        child = mock.Mock(pid=12345, returncode=None)
        terminal = SimpleNamespace(si_pid=child.pid, si_code=os.CLD_EXITED)
        failure = PermissionError("group signal refused")
        with mock.patch.object(os, "waitid", return_value=terminal), \
                mock.patch.object(os, "killpg", side_effect=failure), \
                mock.patch.object(ctypes, "CDLL") as load:
            members = load.return_value.proc_listpgrppids
            for count, pid, error in ((0, 0, 0), (1, 12346, 0),
                                      (2, child.pid, 0), (1, child.pid, 1)):
                with self.subTest(count=count, pid=pid, error=error):
                    def scan(_group, pids, _size):
                        pids[0] = pid
                        ctypes.set_errno(error)
                        return count

                    members.side_effect = scan
                    with self.assertRaisesRegex(PermissionError, "group signal refused"):
                        runner.stop_owned_group(child)
            load.side_effect = OSError("libproc unavailable")
            with self.assertRaisesRegex(PermissionError, "group signal refused"):
                runner.stop_owned_group(child)
        child.wait.assert_not_called()

    @unittest.skipUnless(sys.platform == "darwin", "Darwin zombie-group semantics")
    def test_darwin_terminal_leader_with_live_descendant_is_not_empty(self):
        package = self.packages / "kipc"
        descendant, ready, release, expired, reader = self.descendant_probe(
            package, "darwin-live-descendant")
        leader = ("from pathlib import Path\nimport subprocess, sys, time\n"
                  f"subprocess.Popen([sys.executable, '-c', {descendant!r}])\n"
                  "end = time.monotonic() + 8\n"
                  "while not Path('darwin-live-descendant.ready').exists() and time.monotonic() < end:\n"
                  "    time.sleep(0.02)\n")
        try:
            with subprocess.Popen([sys.executable, "-c", leader], cwd=package,
                                  start_new_session=True) as child:
                observed = os.waitid(os.P_PID, child.pid, os.WEXITED | os.WNOWAIT)
                self.assertEqual(observed.si_code, os.CLD_EXITED)
                self.assertTrue(ready.exists())
                self.assertFalse(runner.darwin_owned_group_has_exited(child))
                failure = PermissionError("live group signal refused")
                with mock.patch.object(os, "killpg", side_effect=failure):
                    with self.assertRaisesRegex(PermissionError, "live group signal refused"):
                        runner.stop_owned_group(child)
                self.assertIsNone(child.returncode)
                self.assertEqual(runner.stop_owned_group(child), 0)
                self.assert_descendant_exited(reader, expired)
        finally:
            release.touch()
            select.select([reader], [], [], 2)

    @unittest.skipUnless(os.name == "posix", "POSIX owned process-group cancellation")
    def test_owned_group_signal_refusal_remains_an_explicit_error(self):
        # A failed group signal is not proof that the group is empty. The
        # ordinary phase error path must retain it, not suppress EPERM.
        child = mock.Mock(pid=12345)
        failure = PermissionError("group signal refused")
        with mock.patch.object(os, "killpg", side_effect=[None, failure]) as send, \
                mock.patch.object(runner.time, "sleep"):
            with self.assertRaisesRegex(PermissionError, "group signal refused"):
                runner.stop_owned_group(child)
        self.assertEqual(send.call_args_list, [mock.call(child.pid, signal.SIGTERM),
                                               mock.call(child.pid, signal.SIGKILL)])
        child.wait.assert_not_called()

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
