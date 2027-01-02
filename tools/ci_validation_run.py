"""Bind fresh native reports to the checkout and propagate subprocess failures."""

from contextlib import suppress
import hashlib
import json
import os
from pathlib import Path
import signal
import stat
import subprocess
import sys
import tempfile

import ci_validation_receipt
import ci_inputs


SCHEMA = "keld.ci-validation-receipt/v1"
NEXTEST_VERSION = "0.9.149"
TRUSTED_GIT_OBSERVATION = [
    "git", "--no-replace-objects", "-c", "core.trustctime=true", "-c", "core.checkStat=default",
    "-c", "core.fsmonitor=false", "-c", "core.untrackedCache=false",
    "-c", "core.ignoreStat=false", "-c", "core.filemode=" + ("false" if os.name == "nt" else "true"),
    # Match workspace recovery's strict POSIX tracked-symlink observation.
    *(["-c", "core.symlinks=true"] if os.name == "posix" else []),
    "-c", "diff.ignoreSubmodules=none",
]


def capture(root: Path, command: list[str]) -> str:
    return subprocess.check_output(command, cwd=root, text=True, encoding="utf-8").strip()


def decode_checkout_root(top_level: bytes) -> Path:
    """Decode Git's filesystem path without changing tracked-path validation."""
    # Preserve literal POSIX carriage returns; only strip Git's record terminator.
    terminator = b"\r\n" if os.name == "nt" and top_level.endswith(b"\r\n") else b"\n"
    return Path(os.fsdecode(top_level.removesuffix(terminator))).resolve()


def candidate(root: Path) -> dict:
    """Record actual checkout identity without claiming dirty inputs are reusable."""
    top_level = subprocess.check_output(
        [*TRUSTED_GIT_OBSERVATION, "rev-parse", "--show-toplevel"],
        cwd=root)
    actual = decode_checkout_root(top_level)
    if actual != root.resolve():
        raise ValueError("execution root must be the Git checkout root")
    ci_inputs.require_observable_index(root)
    # Repository-local Git config is mutable by build scripts. Force full stat
    # validation and disable optional caches that could hide in-place writes.
    status = subprocess.check_output(
        [*TRUSTED_GIT_OBSERVATION, "status", "--porcelain", "-z", "--untracked-files=all"],
        cwd=root)
    changes = hashlib.sha256(status)
    diff_command = [*TRUSTED_GIT_OBSERVATION, "diff", "--no-ext-diff", "--no-textconv",
                    "--ignore-submodules=none", "--binary", "HEAD", "--"]
    has_tracked_diff = False
    with subprocess.Popen(diff_command, cwd=root, stdout=subprocess.PIPE) as diff:
        try:
            while chunk := diff.stdout.read(64 * 1024):
                changes.update(chunk)
                has_tracked_diff = True
        except BaseException:
            # Do not wait for a writer whose pipe we have stopped draining.
            diff.kill()
            raise
        if result := diff.wait():
            raise subprocess.CalledProcessError(result, diff_command)
    # Dirty local execution is useful, but a boolean dirty flag cannot detect
    # further edits during a run. Include nonignored untracked contents and the
    # ignored-reader membership that disables narrowing, as well as tracked
    # changes. This observation is not a hermetic source snapshot.
    untracked = subprocess.check_output(
        [*TRUSTED_GIT_OBSERVATION, "ls-files", "--others", "--exclude-per-directory=.gitignore", "-z"],
        cwd=root)
    for raw in sorted(name for name in untracked.split(b"\0") if name):
        path = root / os.fsdecode(raw)
        changes.update(len(raw).to_bytes(8, "big") + raw)
        mode = path.lstat().st_mode
        if stat.S_ISLNK(mode):
            contents = os.fsencode(os.readlink(path))
            changes.update(b"symlink\0" + hashlib.sha256(contents).digest())
        elif stat.S_ISREG(mode):
            changes.update(regular_file_fingerprint(path, mode))
        else:
            raise ValueError("untracked source is not a regular file or symlink")
    ignored_reader_inputs = sorted(ci_inputs.ignored_reader_inputs(root))
    if ignored_reader_inputs:
        changes.update(b"ignored-reader-inputs\0" + len(ignored_reader_inputs).to_bytes(8, "big"))
        for name in ignored_reader_inputs:
            raw = os.fsencode(name)
            changes.update(len(raw).to_bytes(8, "big") + raw)
    commit, tree = capture(root, [*TRUSTED_GIT_OBSERVATION, "rev-parse", "HEAD", "HEAD^{tree}"]).splitlines()
    return {
        "commit": commit,
        "committed_tree": tree,
        "dirty": bool(status or has_tracked_diff or untracked),
        "working_changes_sha256": changes.hexdigest(),
    }


def regular_file_fingerprint(path: Path, mode: int) -> bytes:
    # POSIX execute permissions can change behavior without changing the bytes.
    executable = bytes((mode & 0o111,)) if os.name == "posix" else b""
    return b"file\0" + executable + bytes.fromhex(digest(path))


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def json_record_chunks(value: dict):
    """Yield the retained sorted, indented JSON record with a final LF."""
    yield from json.JSONEncoder(sort_keys=True, indent=2, ensure_ascii=False).iterencode(value)
    yield "\n"


def json_record_digest(value: dict) -> str:
    sha = hashlib.sha256()
    for chunk in json_record_chunks(value):
        sha.update(chunk.encode("utf-8"))
    return sha.hexdigest()


def write_json(path: Path, value: dict) -> None:
    ci_validation_receipt.write_text_no_replace(path, json_record_chunks(value))


def allocate_output(root: Path, requested: Path | None) -> Path:
    """Exclusively create and validate the actual evidence directory."""
    if requested is not None:
        destination = requested if requested.is_absolute() else root / requested
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.mkdir()
    else:
        parent = root / "target" / "ci-validation"
        parent.mkdir(parents=True, exist_ok=True)
        destination = Path(tempfile.mkdtemp(prefix="run-", dir=parent))
    try:
        canonical = destination.resolve()
        output_path(root.resolve(), canonical, allocated=True)
    except (OSError, ValueError):
        with suppress(OSError):
            destination.rmdir()  # Only the newly allocated, still-empty leaf.
        raise
    return canonical


def preserve_native_failure(destination: Path, phase: str, code: int) -> int:
    """A storage failure must not replace an already observed native failure."""
    try:
        write_json(destination / "failure.json", {
            "phase": phase, "native_exit_code": code,
            "execution_started": phase == "execution",
        })
    except OSError as error:
        # A buffered stderr write can fail again during interpreter shutdown,
        # replacing the native status with Python's stream-cleanup exit code.
        if sys.stderr is not None:
            message = f"CI-VALIDATION: cannot retain {phase} failure evidence: {error}"
            try:
                try:
                    descriptor = sys.stderr.fileno()
                except (AttributeError, OSError, ValueError):
                    print(message, file=sys.stderr, flush=True)
                else:
                    os.write(descriptor, (message + "\n").encode(
                        sys.stderr.encoding or "utf-8", errors="backslashreplace"))
            except (OSError, ValueError):
                pass  # The native process status remains authoritative.
    return process_status(code)


def run_native(command: list[str], *, cwd: Path, stdout=None, stderr=None) -> subprocess.CompletedProcess:
    """On POSIX, forward direct-parent SIGTERM to the active child and reap it."""
    if os.name != "posix":
        return subprocess.run(command, cwd=cwd, stdout=stdout, stderr=stderr)

    interrupted = False

    def request_stop(_signum, _frame):
        nonlocal interrupted
        interrupted = True

    previous = signal.signal(signal.SIGTERM, request_stop)
    try:
        with subprocess.Popen(command, cwd=cwd, stdout=stdout, stderr=stderr) as child:
            while True:
                if interrupted:
                    if child.poll() is None:
                        with suppress(ProcessLookupError):
                            child.terminate()
                    try:
                        child.communicate(timeout=3)
                    except subprocess.TimeoutExpired:
                        if child.poll() is None:
                            with suppress(ProcessLookupError):
                                child.kill()
                        # Descendants may retain the pipes after the owned
                        # child exits. Reap that child without an unbounded drain.
                        child.wait()
                    break
                try:
                    captured_stdout, captured_stderr = child.communicate(timeout=0.1)
                    status = child.returncode
                except subprocess.TimeoutExpired:
                    continue
                break
    finally:
        signal.signal(signal.SIGTERM, previous)
    if interrupted:
        raise SystemExit(128 + signal.SIGTERM)
    return subprocess.CompletedProcess(command, status, captured_stdout, captured_stderr)


def output_path(root: Path, requested: Path | None, *, allocated: bool = False) -> Path | None:
    """Keep generated evidence out of the candidate's nonignored source census."""
    destination = requested if requested is not None else root / "target" / "ci-validation"
    destination = (destination if destination.is_absolute() else root / destination).resolve()
    if destination.is_relative_to(root):
        relative = destination.relative_to(root).as_posix()
        if relative.split("/", 1)[0] in ci_inputs.IGNORED_READER_ROOTS:
            raise ValueError("output must be outside reader roots; use target/ci-validation or an external path")
        # For an absent path, give Git a directory hint. After allocation,
        # observe the directory itself, not a slash-terminated lookup.
        directory_path = os.fsencode(relative if allocated else relative + "/")
        ignored = subprocess.run([*TRUSTED_GIT_OBSERVATION, "check-ignore", "--no-index",
                                  "-v", "-z", "--stdin"], cwd=root,
                                 input=directory_path + b"\0", stdout=subprocess.PIPE)
        fields = ignored.stdout.split(b"\0")
        source = Path(os.fsdecode(fields[0]))
        if (ignored.returncode != 0 or len(fields) != 5 or fields[-1] != b""
                or source.is_absolute() or source.name != ".gitignore" or ".." in source.parts
                or fields[2].startswith(b"!") or fields[3] != directory_path):
            raise ValueError("output inside the checkout must be Git-ignored by a checkout .gitignore; use target/ci-validation or an external path")
    return destination if requested is not None else None


def write_reporting_config(config: Path, junit: Path) -> None:
    # Tool configuration has lower precedence than the repository configuration.
    # A conflicting repository report setting fails native reconciliation.
    with config.open("x", encoding="utf-8", newline="\n") as stream:
        stream.write(
            '[profile.ci.junit]\npath = '
            + json.dumps(str(junit), ensure_ascii=False).replace("\x7f", "\\u007f") + '\n'
            'report-skipped = "none"\nstore-success-output = false\n'
            'store-failure-output = false\n')


def process_status(code: int) -> int:
    return code if code >= 0 else 128 - code
