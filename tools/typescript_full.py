"""Local developer convenience: run every TypeScript package fresh.

This is not a required check, qualification receipt, or result cache. The
existing Just and hosted CI commands remain the assurance path.
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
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


def wait_for_child(child, stop):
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


def run_phase(root, output, package, phase, arguments, command, stop):
    log = output / f"{package}-{phase}.log"
    argv = [*command, *arguments]
    started = time.monotonic()
    with log.open("xb") as stream:
        try:
            if stop.signum is not None:
                exit_code = 128 + stop.signum
                stream.write(b"Stopped before command launch.\n")
            else:
                with subprocess.Popen(argv, cwd=root / "packages/@keld" / package,
                                      stdout=stream, stderr=subprocess.STDOUT) as child:
                    exit_code = wait_for_child(child, stop)
        except OSError as error:
            stream.write(f"Could not execute command: {error}\n".encode("utf-8"))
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
