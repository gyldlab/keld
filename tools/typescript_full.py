"""Local developer convenience: run every TypeScript package fresh.

This is not a required check, qualification receipt, or result cache. The
existing Just and hosted CI commands remain the assurance path.
On POSIX, a stop observed before the phase completion decision signals its
owned process group and reaps the phase leader. This is not a join of every
descendant, and detached children are outside the guarantee. Windows retains
the direct-child stop pending native tree cleanup qualification.
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile
import time


PACKAGES = ("kipc", "api", "electron")
INSTALL = ("install", "--frozen-lockfile")
CHECK = ("run", "typecheck")
TEST = ("test",)


class StopRequest:
    """The main thread requests a stop; package workers observe it."""

    def __init__(self):
        self.signum = None

    def request(self, signum, _frame=None):
        if self.signum is None:
            self.signum = int(signum)


def darwin_owned_group_has_exited(child):
    """Recognize only the unreaped, exited leader in a Darwin group.

    Darwin can reject signalling a group containing only zombies. A terminal
    leader alone is not sufficient evidence: its descendants may still run.
    Use the kernel's group-membership snapshot rather than a racy per-process
    status census. Any additional member, even a zombie, or ambiguity retains
    the original refusal. The caller owns the unreaped session leader.
    """
    if sys.platform != "darwin" or child.returncode is not None:
        return False
    try:
        observed = os.waitid(os.P_PID, child.pid, os.WEXITED | os.WNOHANG | os.WNOWAIT)
        if (observed is None or observed.si_pid != child.pid
                or observed.si_code not in (os.CLD_EXITED, os.CLD_KILLED, os.CLD_DUMPED)):
            return False
        import ctypes

        libproc = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True)
        members = libproc.proc_listpgrppids
        members.argtypes = (ctypes.c_int, ctypes.c_void_p, ctypes.c_int)
        members.restype = ctypes.c_int
        # The API includes zombies. Two slots distinguish the sole leader
        # from a group with additional members or a truncated result.
        pids = (ctypes.c_int * 2)()
        ctypes.set_errno(0)
        count = members(child.pid, pids, ctypes.sizeof(pids))
        return count == 1 and pids[0] == child.pid and ctypes.get_errno() == 0
    except (OSError, ImportError, AttributeError, ValueError, OverflowError):
        return False


def stop_owned_group(child):
    """Stop only the POSIX process group created for this phase.

    Keep the leader unreaped until both signals have been sent, so its PID
    cannot be reused during the existing graceful-stop interval. The group
    may outlive its leader. No unrelated process lookup or global kill occurs.
    """
    try:
        os.killpg(child.pid, signal.SIGTERM)
    except ProcessLookupError:
        return child.wait()
    except PermissionError:
        if not darwin_owned_group_has_exited(child):
            raise
        return child.wait()
    time.sleep(3)
    try:
        os.killpg(child.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    except PermissionError:
        if not darwin_owned_group_has_exited(child):
            raise
    return child.wait()


def wait_for_owned_group(child, stop):
    """Observe POSIX leader exit without releasing its process identity."""
    while child.returncode is None:
        if stop.signum is not None:
            return stop_owned_group(child)
        observed = os.waitid(os.P_PID, child.pid, os.WEXITED | os.WNOHANG | os.WNOWAIT)
        if (observed is not None and observed.si_pid == child.pid
                and observed.si_code in (os.CLD_EXITED, os.CLD_KILLED, os.CLD_DUMPED)):
            # A stop can arrive during the exit observation. Decide whether
            # the phase is complete before reaping its leader; an observed
            # stop still owns the group and must not leave its work running.
            if stop.signum is not None:
                return stop_owned_group(child)
            return child.wait()
        time.sleep(0.1)
    return child.returncode


def wait_for_child(child, stop, *, owned_group=False):
    if owned_group:
        return wait_for_owned_group(child, stop)
    while True:
        if stop.signum is not None and child.poll() is None:
            child.terminate()
            try:
                return child.wait(timeout=3)
            except subprocess.TimeoutExpired:
                child.kill()
                return child.wait()
        try:
            return child.wait(timeout=0.1)
        except subprocess.TimeoutExpired:
            continue


def cleanup_failed_wait(child):
    """Bound cleanup to the exact child when its normal wait failed."""
    failures = []
    # Do not retry a numeric group signal after an uncertain observation.
    try:
        child.kill()
    except OSError as error:
        failures.append(f"Could not stop child after wait failure: {error}")
    try:
        child.wait(timeout=3)
    except (OSError, subprocess.TimeoutExpired) as error:
        failures.append(f"Could not reap child after wait failure: {error}")
    return failures


def run_phase(root, output, package, phase, arguments, command, stop):
    log = output / f"{package}-{phase}.log"
    argv = [*command, *arguments]
    started = time.monotonic()
    with log.open("xb") as stream:
        child = None
        try:
            if stop.signum is not None:
                exit_code = 128 + stop.signum
                stream.write(b"Stopped before command launch.\n")
            else:
                owned_group = os.name == "posix"
                with ExitStack() as process:
                    child = process.enter_context(subprocess.Popen(
                        argv, cwd=root / "packages/@keld" / package,
                        stdout=stream, stderr=subprocess.STDOUT,
                        start_new_session=owned_group,
                    ))
                    try:
                        exit_code = wait_for_child(child, stop, owned_group=owned_group)
                    except OSError:
                        # Popen owns no pipes here. Skip its unbounded wait
                        # only for this error; the owned child is cleaned below.
                        process.pop_all()
                        raise
        except OSError as error:
            failures = [f"Could not execute command: {error}"]
            if child is not None and child.returncode is None:
                failures.extend(cleanup_failed_wait(child))
            stream.write(("\n".join(failures) + "\n").encode("utf-8"))
            exit_code = 1
    return {"phase": phase, "command": argv, "exit": exit_code,
            "seconds": time.monotonic() - started, "log": log.name}


def run_full(root, output, jobs, command, stop=None):
    if jobs not in range(1, len(PACKAGES) + 1):
        raise ValueError("jobs must be between 1 and 3")
    root = root.resolve()
    for package in PACKAGES:
        if not (root / "packages/@keld" / package / "package.json").is_file():
            raise ValueError(f"package missing: {package}")
    output.mkdir(exist_ok=False)
    if stop is None:
        stop = StopRequest()
    started = time.monotonic()
    rows = {name: [] for name in PACKAGES}
    for name in PACKAGES:
        if stop.signum is not None:
            break
        rows[name].append(run_phase(root, output, name, "install", INSTALL, command, stop))
    setup_seconds = time.monotonic() - started

    def check_package(name):
        phases = rows[name]
        if phases and phases[-1]["exit"] == 0 and stop.signum is None:
            phases.append(run_phase(root, output, name, "typecheck", CHECK, command, stop))
        if phases and phases[-1]["exit"] == 0 and stop.signum is None:
            phases.append(run_phase(root, output, name, "test", TEST, command, stop))

    checks_started = time.monotonic()
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        list(pool.map(check_package, PACKAGES))
    checks_seconds = time.monotonic() - checks_started
    status = next((phase["exit"] for phases in rows.values() for phase in phases
                   if phase["exit"] != 0), 0)
    # One final observation defines completion and the retained report.
    interrupted_signal = stop.signum
    if interrupted_signal is not None:
        status = 128 + interrupted_signal
    cli_status = status if status >= 0 else 128 - status
    report = {"scope": "local-full-developer-execution", "jobs": jobs,
              "root": str(root), "setup_seconds": setup_seconds,
              "checks_seconds": checks_seconds, "wall_seconds": time.monotonic() - started,
              "packages": rows, "exit": status, "cli_exit": cli_status,
              "interrupted_signal": interrupted_signal}
    with (output / "execution.json").open("x", encoding="utf-8") as stream:
        json.dump(report, stream, indent=2)
        stream.write("\n")
    return cli_status


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jobs", type=int, choices=range(1, 4), default=1,
                        help="maximum concurrent package checks; installs stay serial")
    parser.add_argument("--output", type=Path, help="new directory for local logs")
    args = parser.parse_args(argv)
    bun = shutil.which("bun")
    if bun is None:
        parser.error("bun must be installed and available on PATH")
    output = args.output
    if output is None:
        output = Path(tempfile.mkdtemp(prefix="keld-typescript-")) / "run"
    stop = StopRequest()
    previous = {signum: signal.signal(signum, stop.request)
                for signum in (signal.SIGINT, signal.SIGTERM)}
    print(f"Local TypeScript log destination: {output.resolve()}", flush=True)
    try:
        status = run_full(Path(__file__).resolve().parents[1], output.resolve(),
                          args.jobs, (str(Path(bun).resolve()),), stop)
    except (OSError, ValueError) as error:
        parser.exit(1, f"typescript-full: {error}\n")
    finally:
        for signum, handler in previous.items():
            signal.signal(signum, handler)
    print(f"Local TypeScript logs: {output.resolve()}", flush=True)
    return status


if __name__ == "__main__":
    sys.exit(main())
