"""Process-boundary tests for the receipt wrapper, not native Nextest semantics.

The temporary ``fake-bin/cargo`` and ``fake-bin/rustc`` executables are explicitly
fake tools. Each launches a separate Python process which records its arguments,
PID, parent PID and working directory, then supplies controlled native-shaped
output. No Cargo compilation, real Nextest filtering, platform behavior, or Xvfb
behavior is simulated or qualified here; the real native fixture owns those.

These executable launchers use POSIX sh. Native Windows must skip this suite
rather than accidentally finding an installed cargo.exe: .cmd discovery through
shell=False is not equivalent to POSIX executable lookup. The receipt parser
tests remain portable; a Windows launcher needs its own native qualification.
"""

import hashlib
import json
import os
from pathlib import Path
import shlex
import signal
import subprocess
import sys
import tempfile
import textwrap
import time
import unittest
from unittest.mock import patch

import ci_validation_partitions as partitions
import ci_validation_run as native_runner
import ci_validation_receipt as receipt_tools
import ci_validation_execute as execution


WRAPPER = Path(__file__).with_name("ci_validation_run.py").resolve()
MOCK_VERSION = "cargo-nextest 0.9.149 (wrapper-process-fixture 2026-12-05)"


def fixture_inventory():
    # Independently declared identities: two selected cases and one excluded
    # case. The fake executable does not implement the requested filterset.
    return {
        "rust-build-meta": {},
        "test-count": 3,
        "rust-suites": {
            "wrapper-fixture": {
                "binary-id": "wrapper-fixture", "binary-name": "wrapper-fixture",
                "package-name": "wrapper-fixture", "kind": "lib", "status": "listed",
                "testcases": {
                    "alpha": {"kind": "test", "ignored": False,
                              "filter-match": {"status": "matches"}},
                    "beta": {"kind": "test", "ignored": False,
                             "filter-match": {"status": "matches"}},
                    "excluded": {"kind": "test", "ignored": False,
                                 "filter-match": {"status": "mismatch", "reason": "expression"}},
                },
            },
        },
    }


PASSING_JUNIT = '''<?xml version="1.0" encoding="UTF-8"?>
<testsuites tests="2" failures="0" errors="0">
  <testsuite name="wrapper-fixture" tests="2" failures="0" errors="0">
    <testcase name="beta" classname="wrapper-fixture"/>
    <testcase name="alpha" classname="wrapper-fixture"/>
  </testsuite>
</testsuites>'''


FAKE_TOOL = r'''
import json
import os
from pathlib import Path
import sys
import time
import tomllib

tool, *args = sys.argv[1:]
scenario = json.loads(Path(os.environ["KELD_WRAPPER_FIXTURE_SCENARIO"]).read_text(encoding="utf-8"))
with Path(os.environ["KELD_WRAPPER_FIXTURE_CALLS"]).open("a", encoding="utf-8") as stream:
    stream.write(json.dumps({"tool": tool, "args": args, "cwd": os.getcwd(),
                             "pid": os.getpid(), "parent_pid": os.getppid()}) + "\n")
if tool == "rustc" and args == ["-Vv"]:
    print("rustc wrapper-process-fixture\nhost: fixture-host")
    sys.exit(0)
if tool != "cargo" or not args or args[0] != "nextest":
    sys.exit(97)
if args == ["nextest", "--version"]:
    print(scenario["version"])
    sys.exit(0)
config_arg = args[args.index("--tool-config-file") + 1]
if not config_arg.startswith("keld-ci:"):
    sys.exit(96)
config = Path(config_arg[len("keld-ci:"):])
report = Path(tomllib.loads(config.read_text(encoding="utf-8"))["profile"]["ci"]["junit"]["path"])
def block_if_selected(phase):
    if scenario.get("block_phase") != phase:
        return
    if scenario.get("ignore_native_term"):
        import signal
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
    ready = Path(scenario["ready_path"])
    release = Path(scenario["release_path"])
    pending = ready.with_suffix(".tmp")
    pending.write_text(str(os.getpid()), encoding="utf-8")
    pending.replace(ready)
    deadline = time.monotonic() + 20
    while not release.exists() and time.monotonic() < deadline:
        time.sleep(0.02)
    if not release.exists():
        sys.exit(93)
if scenario.get("block_failure_record") == args[1]:
    (report.parent / "failure.json").mkdir()
if args[1] == "archive":
    sys.stdout.write(scenario.get("archive_stdout", ""))
    sys.stderr.write(scenario.get("archive_stderr", ""))
    archive_exit = scenario.get("archive_exit", 0)
    if archive_exit:
        sys.exit(archive_exit)
    archive = Path(args[args.index("--archive-file") + 1])
    archive.write_bytes(b"fake archive fixture; not a native binary")
    if scenario.get("create_ignored_reader"):
        ignored_reader = Path(scenario["create_ignored_reader"])
        ignored_reader.parent.mkdir(parents=True, exist_ok=True)
        ignored_reader.write_text("late ignored reader input\n", encoding="utf-8")
    block_if_selected("archive")
    sys.exit(0)
if args[1] == "list":
    block_if_selected("list")
    sys.stdout.write(scenario["inventory"])
    sys.stdout.flush()
    sys.exit(scenario["list_exit"])
if args[1] == "run":
    if scenario.get("change_source"):
        Path(scenario["change_source"]).write_text("changed during execution\n", encoding="utf-8")
    if scenario.get("rewrite_report"):
        path = report.parent / scenario["rewrite_report"]
        with path.open("ab") as stream:
            stream.write(b"\n")
    if scenario["junit"] is not None:
        report.write_text(scenario["junit"], encoding="utf-8")
    block_if_selected("run")
    sys.stdout.write(scenario.get("run_stdout", ""))
    sys.stdout.flush()
    sys.exit(scenario["run_exit"])
sys.exit(95)
'''


def forbid_unbounded_reads(target):
    """Check the fixture file's actual read calls without blocking readinto()."""
    original_open = Path.open

    def guarded_open(path, *args, **kwargs):
        stream = original_open(path, *args, **kwargs)
        if path == target:
            original_read = stream.read

            def bounded_read(size=-1):
                if size is None or size < 0:
                    raise AssertionError(f"unbounded read of {target.name}")
                return original_read(size)

            stream.read = bounded_read
        return stream

    return patch.object(Path, "open", guarded_open)


class EvidenceDigestTests(unittest.TestCase):
    def test_json_writer_never_replaces_existing_output(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "ordinary.json"
            native_runner.write_json(path, {"status": "first"})
            initial = path.read_bytes()
            with self.assertRaises(FileExistsError):
                native_runner.write_json(path, {"status": "second"})
            self.assertEqual(path.read_bytes(), initial)
            self.assertEqual(list(path.parent.iterdir()), [path])

    def test_json_writer_leaves_no_completion_on_serialization_error(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "ordinary.json"
            with self.assertRaises(TypeError):
                native_runner.write_json(path, {"ordinary": object()})
            self.assertFalse(path.exists())
            self.assertEqual(list(path.parent.iterdir()), [])

    def test_untracked_regular_file_fingerprint_binds_posix_execute_bits(self):
        path = Path("ordinary.txt")
        content = bytes.fromhex("ab" * 32)
        with patch.object(native_runner, "digest", return_value=content.hex()):
            plain = native_runner.regular_file_fingerprint(path, 0o644)
            executable = native_runner.regular_file_fingerprint(path, 0o755)
            self.assertEqual(plain, native_runner.regular_file_fingerprint(path, 0o444))
        if os.name == "posix":
            self.assertEqual(plain, b"file\0\0" + content)
            self.assertEqual(executable, b"file\0" + bytes((0o111,)) + content)
        else:
            self.assertEqual(plain, b"file\0" + content)
            self.assertEqual(executable, plain)

    def test_digest_streams_artifact_and_preserves_sha256(self):
        with tempfile.TemporaryDirectory(prefix="keld-evidence-digest-") as temporary:
            artifact = Path(temporary) / "archive.bin"
            for payload in (b"", bytes(range(256)) * 4097):
                with self.subTest(size=len(payload)):
                    artifact.write_bytes(payload)
                    with forbid_unbounded_reads(artifact):
                        self.assertEqual(native_runner.digest(artifact), hashlib.sha256(payload).hexdigest())


class EvidenceAllocationTests(unittest.TestCase):
    """Exercise real Git ignore rules and filesystem allocation on every OS."""

    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="keld-evidence-allocation-")
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name).resolve()
        self.root = self.directory / "checkout"
        self.root.mkdir()
        self.enterContext(patch.dict(os.environ))
        for name in subprocess.check_output(
                ["git", "rev-parse", "--local-env-vars"], cwd=self.root, text=True).splitlines():
            os.environ.pop(name, None)
        os.environ.update({"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"})
        for args in (("init", "-q", "--object-format=sha1"),
                     ("config", "maintenance.auto", "false"),
                     ("config", "user.name", "allocation fixture"),
                     ("config", "user.email", "fixture@example.invalid"),
                     ("config", "commit.gpgsign", "false")):
            self.git(*args)
        (self.root / ".gitignore").write_text(
            "/target/\n/valid/\n/evidence/*\n!/evidence/reporting.toml\n",
            encoding="utf-8")
        self.git("add", ".gitignore")
        self.git("commit", "-qm", "allocation fixture")

    def git(self, *args):
        subprocess.run(["git", *args], cwd=self.root, check=True, capture_output=True)

    @unittest.skipUnless(os.name == "posix", "POSIX tracked symlink identity")
    def test_candidate_detects_symlink_type_hidden_by_git_config(self):
        data = self.root / "data.txt"
        data.write_bytes(b"tracked target bytes")
        link = self.root / "link"
        try:
            link.symlink_to(data.name)
        except OSError as error:
            self.skipTest("fixture filesystem cannot represent symlinks: " + str(error))
        self.git("-c", "core.symlinks=true", "add", "data.txt", "link")
        self.git("commit", "-qm", "tracked symlink")
        clean = native_runner.candidate(self.root)
        self.assertFalse(clean["dirty"])
        self.git("config", "core.symlinks", "false")
        link.unlink()
        link.write_bytes(b"data.txt")
        self.assertEqual(subprocess.check_output(["git", "status", "--porcelain"], cwd=self.root), b"")
        self.assertEqual(subprocess.check_output(
            ["git", "-c", "core.symlinks=true", "status", "--porcelain"], cwd=self.root), b" T link\n")
        dirty = native_runner.candidate(self.root)
        self.assertTrue(dirty["dirty"])
        self.assertNotEqual(dirty["working_changes_sha256"], clean["working_changes_sha256"])
        self.assertEqual(dirty["committed_tree"], clean["committed_tree"])
        self.assertEqual(subprocess.check_output(
            ["git", "config", "--get", "core.symlinks"], cwd=self.root).strip(), b"false")
        link.unlink()
        link.symlink_to(data.name)
        self.assertEqual(native_runner.candidate(self.root), clean)

    def test_shared_allocator_refuses_child_only_ignore(self):
        output = self.root / "evidence"
        # The absent-directory hint is insufficient: the actual leaf is not ignored.
        self.assertEqual(native_runner.output_path(self.root, output), output)
        with self.assertRaisesRegex(ValueError, "must be Git-ignored"):
            native_runner.allocate_output(self.root, output)
        self.assertFalse(output.exists())

    def test_partition_refuses_child_only_ignore_before_native_preparation(self):
        output = self.root / "evidence"
        calls = []
        original_run = subprocess.run

        def observe_native(command, *args, **kwargs):
            if command[0] != "cargo":
                return original_run(command, *args, **kwargs)
            calls.append(command[1:])
            if command[1:] == ["nextest", "--version"]:
                return subprocess.CompletedProcess(command, 0, stdout=MOCK_VERSION + "\n")
            # Record attempted preparation without launching Cargo or building.
            return subprocess.CompletedProcess(command, 97)

        refusal = None
        with patch.object(subprocess, "run", side_effect=observe_native), \
                patch.object(partitions.native, "run_native", side_effect=observe_native):
            try:
                partitions.run(self.root, ["--locked", "-p", "fixture"], 2, output)
            except ValueError as error:
                refusal = str(error)
        self.assertEqual(calls, [["nextest", "--version"]])
        self.assertFalse(output.exists())
        self.assertIn("must be Git-ignored", refusal or "")

    def test_shared_allocator_preserves_fresh_ignored_default_and_external_outputs(self):
        for requested in (self.root / "valid", None, self.directory / "external"):
            with self.subTest(requested=requested):
                output = native_runner.allocate_output(self.root, requested)
                if requested is None:
                    self.assertEqual(output.parent, self.root / "target" / "ci-validation")
                else:
                    self.assertEqual(output, requested)
                self.assertTrue(output.is_dir())
                self.assertEqual(list(output.iterdir()), [])
                sentinel = output / "retained"
                sentinel.write_bytes(b"existing evidence")
                with self.assertRaises(FileExistsError):
                    native_runner.allocate_output(self.root, output)
                self.assertEqual(sentinel.read_bytes(), b"existing evidence")


@unittest.skipIf(os.name == "nt", "POSIX fake executable launchers; native Windows is separately qualified")
class ValidationRunProcessTests(unittest.TestCase):
    def setUp(self):
        # Spaces exercise argument boundaries in executable/config/output paths.
        temporary = tempfile.TemporaryDirectory(prefix="keld wrapper process ")
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name).resolve()
        self.root = self.directory / "checkout"
        self.root.mkdir()
        self.bin = self.directory / "fake-bin"
        self.bin.mkdir()
        self.log = self.directory / "calls.jsonl"
        self.scenario = self.directory / "scenario.json"
        self.env = dict(os.environ)
        local_names = subprocess.check_output(
            ["git", "rev-parse", "--local-env-vars"], cwd=self.root, text=True).splitlines()
        for key in local_names:
            self.env.pop(key, None)
        self.env.update({
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_NOSYSTEM": "1",
            "KELD_WRAPPER_FIXTURE_CALLS": str(self.log),
            "KELD_WRAPPER_FIXTURE_SCENARIO": str(self.scenario),
            "PATH": str(self.bin) + os.pathsep + self.env.get("PATH", ""),
            "PYTHONDONTWRITEBYTECODE": "1",
        })
        tool = self.directory / "explicitly_fake_native_tool.py"
        tool.write_text(textwrap.dedent(FAKE_TOOL), encoding="utf-8")
        for name in ("cargo", "rustc"):
            launcher = self.bin / name
            launcher.write_text(
                "#!/bin/sh\nexec " + shlex.quote(sys.executable) + " "
                + shlex.quote(str(tool)) + " " + name + ' "$@"\n', encoding="utf-8")
            launcher.chmod(0o755)
        self.git("init", "-q")
        self.git("config", "maintenance.auto", "false")
        self.git("config", "commit.gpgsign", "false")
        self.git("config", "user.name", "wrapper-process-fixture")
        self.git("config", "user.email", "wrapper-fixture@example.invalid")
        (self.root / ".gitignore").write_text("target/\n", encoding="utf-8")
        (self.root / "README.md").write_text("real Git fixture\n", encoding="utf-8")
        self.git("add", ".gitignore", "README.md")
        self.git("commit", "-qm", "fixture")
        self.sequence = 0

    def git(self, *arguments):
        return subprocess.check_output(
            ["git", *arguments], cwd=self.root, env=self.env, text=True, encoding="utf-8").strip()

    def test_candidate_streams_tracked_binary_diff_and_preserves_hash(self):
        tracked = self.root / "tracked.bin"
        tracked.write_bytes(b"\0old")
        self.git("add", "tracked.bin")
        self.git("commit", "-qm", "tracked binary")
        # Incompressible binary forces more than one read; bytes are deterministic.
        tracked.write_bytes(b"\0" + hashlib.shake_256(b"tracked fixture").digest(256 * 1024))
        observed_reads = []
        original_popen = subprocess.Popen
        original_check_output = subprocess.check_output

        def guard_bulk_capture(command, *args, **kwargs):
            self.assertNotIn("--binary", command, "tracked diff must not be buffered")
            return original_check_output(command, *args, **kwargs)

        def guard_diff_reads(command, *args, **kwargs):
            child = original_popen(command, *args, **kwargs)
            if "--binary" in command:
                read = child.stdout.read

                def bounded_read(size):
                    self.assertGreater(size, 0)
                    self.assertLessEqual(size, 64 * 1024)
                    chunk = read(size)
                    observed_reads.append(len(chunk))
                    return chunk

                child.stdout.read = bounded_read
            return child

        with patch.dict(os.environ, self.env, clear=True):
            status = subprocess.check_output(
                [*native_runner.TRUSTED_GIT_OBSERVATION, "status", "--porcelain", "-z",
                 "--untracked-files=all"], cwd=self.root)
            diff = subprocess.check_output(
                [*native_runner.TRUSTED_GIT_OBSERVATION, "diff", "--no-ext-diff", "--no-textconv",
                 "--ignore-submodules=none", "--binary", "HEAD", "--"], cwd=self.root)
            with patch.object(subprocess, "check_output", guard_bulk_capture), \
                    patch.object(subprocess, "Popen", guard_diff_reads):
                identity = native_runner.candidate(self.root)
        self.assertEqual(sum(observed_reads), len(diff))
        self.assertGreater(len([size for size in observed_reads if size]), 1)
        self.assertTrue(identity["dirty"])
        self.assertEqual(identity["working_changes_sha256"], hashlib.sha256(status + diff).hexdigest())

    def test_candidate_rejects_partial_tracked_diff_from_failed_process(self):
        original_popen = subprocess.Popen

        def fail_diff(command, *args, **kwargs):
            if "--binary" in command:
                command = [sys.executable, "-c", "import sys; print('partial diff'); sys.exit(37)"]
            return original_popen(command, *args, **kwargs)

        with patch.dict(os.environ, self.env, clear=True), patch.object(subprocess, "Popen", fail_diff):
            with self.assertRaises(subprocess.CalledProcessError) as failure:
                native_runner.candidate(self.root)
        self.assertEqual(failure.exception.returncode, 37)

    @unittest.skipIf(os.name == "nt", "trailing spaces are a POSIX checkout-name contract")
    def test_checkout_path_retains_trailing_space(self):
        self.root = self.root.rename(self.directory / "checkout ")
        expected = self.git("rev-parse", "HEAD")
        with patch.dict(os.environ, self.env, clear=True):
            identity = native_runner.candidate(self.root)
        self.assertEqual(identity["commit"], expected)
        self.assertFalse(identity["dirty"])

    def test_candidate_streams_untracked_source_and_hashes_changed_bytes(self):
        untracked = self.root / "note.txt"
        untracked.write_bytes(b"first contents")
        with patch.dict(os.environ, self.env, clear=True), forbid_unbounded_reads(untracked):
            first = native_runner.candidate(self.root)
            untracked.write_bytes(b"other contents")
            second = native_runner.candidate(self.root)
        self.assertTrue(first["dirty"])
        self.assertNotEqual(first["working_changes_sha256"], second["working_changes_sha256"])

    def test_checkout_path_retains_literal_carriage_returns(self):
        for name in ("checkout\rpart", "checkout\r"):
            with self.subTest(name=name):
                self.root = self.root.rename(self.directory / name)
                expected = self.git("rev-parse", "HEAD")
                with patch.dict(os.environ, self.env, clear=True):
                    identity = native_runner.candidate(self.root)
                self.assertEqual(identity["commit"], expected)
                self.assertFalse(identity["dirty"])

    def test_fixture_does_not_inherit_repository_local_git_config(self):
        # A hook can export Git's inline configuration for its own repository.
        # The temporary repository must still initialize and run independently.
        fixture = ValidationRunProcessTests("test_checkout_path_retains_trailing_space")
        self.addCleanup(fixture.doCleanups)
        with patch.dict(os.environ, {
                "GIT_CONFIG_COUNT": "1", "GIT_CONFIG_KEY_0": "user.name",
                "GIT_CONFIG_VALUE_0": "caller-repo-fixture"}):
            fixture.setUp()
            self.assertEqual(fixture.git("config", "--get", "user.name"),
                             "wrapper-process-fixture")
            self.assertEqual(os.environ["GIT_CONFIG_VALUE_0"], "caller-repo-fixture")

    @unittest.skipIf(os.name == "nt", "Windows ctime semantics differ from POSIX change time")
    def test_candidate_forces_trusted_stat_checks_against_repo_local_git_config(self):
        tracked = self.root / "README.md"
        before = tracked.stat()
        self.git("config", "core.trustctime", "false")
        tracked.write_text("evil Git fixture\n", encoding="utf-8")
        os.utime(tracked, ns=(before.st_atime_ns, before.st_mtime_ns))
        after = tracked.stat()
        self.assertEqual(after.st_size, before.st_size)
        self.assertEqual(after.st_mtime_ns, before.st_mtime_ns)
        self.assertNotEqual(after.st_ctime_ns, before.st_ctime_ns)

        # Candidate identity overrides mutable repository settings and must see the bytes.
        with patch.dict(os.environ, self.env, clear=True):
            identity = native_runner.candidate(self.root)
        self.assertTrue(identity["dirty"])
        self.assertIn("core.trustctime=true", native_runner.TRUSTED_GIT_OBSERVATION)
        self.assertIn("core.fsmonitor=false", native_runner.TRUSTED_GIT_OBSERVATION)
        self.assertIn("core.filemode=" + ("false" if native_runner.os.name == "nt" else "true"),
                      native_runner.TRUSTED_GIT_OBSERVATION)

    def test_candidate_does_not_allow_git_info_exclude_to_hide_untracked_source(self):
        injected = self.root / "crates" / "injected.rs"
        injected.parent.mkdir(parents=True, exist_ok=True)
        injected.write_text("pub fn injected() {}\n", encoding="utf-8")
        info_exclude = self.root / ".git" / "info" / "exclude"
        info_exclude.write_text("crates/injected.rs\n", encoding="utf-8")
        with patch.dict(os.environ, self.env, clear=True):
            identity = native_runner.candidate(self.root)
        self.assertTrue(identity["dirty"])

    def test_candidate_identity_ignores_mutable_git_replace_refs(self):
        original_head = self.git("rev-parse", "HEAD")
        original_tree = self.git("--no-replace-objects", "rev-parse", "HEAD^{tree}")
        tracked = self.root / "README.md"
        tracked.write_text("replacement Git fixture\n", encoding="utf-8")
        self.git("add", "README.md")
        self.git("commit", "-qm", "replacement commit")
        replacement = self.git("rev-parse", "HEAD")
        self.git("checkout", "--detach", original_head)
        self.git("replace", original_head, replacement)

        with patch.dict(os.environ, self.env, clear=True):
            identity = native_runner.candidate(self.root)
        self.assertEqual(identity["commit"], original_head)
        self.assertEqual(identity["committed_tree"], original_tree)
        self.assertFalse(identity["dirty"])

    def invoke(self, arguments=None, *, scenario=None, output=None, stderr=subprocess.PIPE):
        self.sequence += 1
        output = output or self.root / "target" / f"receipt-{self.sequence}"
        data = {"version": MOCK_VERSION, "inventory": json.dumps(fixture_inventory()),
                "junit": PASSING_JUNIT, "list_exit": 0, "run_exit": 0}
        data.update(scenario or {})
        self.scenario.write_text(json.dumps(data), encoding="utf-8")
        self.log.write_text("", encoding="utf-8")
        command = [sys.executable, str(WRAPPER), *(arguments if arguments is not None else ["--workspace"]),
                   "--output", str(output)]
        with subprocess.Popen(command, cwd=self.root, env=self.env, text=True, encoding="utf-8",
                              stdout=subprocess.PIPE, stderr=stderr) as process:
            try:
                stdout, stderr = process.communicate(timeout=30)
            except subprocess.TimeoutExpired:
                process.kill()
                process.communicate()
                raise
            result = subprocess.CompletedProcess(command, process.returncode, stdout, stderr or "")
            result.wrapper_pid = process.pid
        calls = [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines()]
        # These observations come from executed children, not patched Python
        # call sites or expectations copied from the production command arrays.
        for call in calls:
            self.assertEqual(Path(call["cwd"]).resolve(), self.root)
            self.assertEqual(call["parent_pid"], result.wrapper_pid)
            self.assertNotEqual(call["pid"], os.getpid())
        return result, output, calls

    @staticmethod
    def phases(calls):
        return [call["args"][1] for call in calls if call["tool"] == "cargo"]

    def assert_no_success(self, result, output):
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertFalse((output / "receipt.json").exists())
        self.assertNotIn("CI validation receipt:", result.stdout)

    @unittest.skipUnless(os.name == "posix", "direct POSIX SIGTERM delivery")
    def test_direct_sigterm_reaps_active_native_phase_and_never_writes_receipt(self):
        for phase, ignores_term in (("list", False), ("run", False), ("run", True)):
            with self.subTest(phase=phase, ignores_term=ignores_term):
                self.sequence += 1
                output = self.root / "target" / f"term-{phase}-{self.sequence}"
                ready = self.directory / f"{phase}-{self.sequence}.ready"
                release = self.directory / f"{phase}-{self.sequence}.release"
                self.scenario.write_text(json.dumps({
                    "version": MOCK_VERSION, "inventory": json.dumps(fixture_inventory()),
                    "junit": PASSING_JUNIT, "list_exit": 0, "run_exit": 0,
                    "block_phase": phase, "ready_path": str(ready), "release_path": str(release),
                    "ignore_native_term": ignores_term,
                }), encoding="utf-8")
                self.log.write_text("", encoding="utf-8")
                command = [sys.executable, str(WRAPPER), "--workspace", "--output", str(output)]
                with subprocess.Popen(command, cwd=self.root, env=self.env,
                                      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as wrapper:
                    try:
                        deadline = time.monotonic() + 10
                        while not ready.exists() and wrapper.poll() is None and time.monotonic() < deadline:
                            time.sleep(0.02)
                        self.assertTrue(ready.exists(), "native phase never reached its ready marker")
                        native_pid = int(ready.read_text(encoding="utf-8"))
                        os.kill(wrapper.pid, signal.SIGTERM)
                        self.assertEqual(wrapper.wait(timeout=10), 128 + signal.SIGTERM)
                        with self.assertRaises(ProcessLookupError):
                            os.kill(native_pid, 0)
                        self.assertFalse((output / "receipt.json").exists())
                    finally:
                        release.touch()
                        if wrapper.poll() is None:
                            wrapper.terminate()
                            try:
                                wrapper.wait(timeout=5)
                            except subprocess.TimeoutExpired:
                                wrapper.kill()
                                wrapper.wait()

    def test_native_capture_preserves_large_stdout_stderr_and_status(self):
        script = """import hashlib, json, subprocess, sys
from pathlib import Path
from ci_validation_run import run_native
result = run_native([sys.executable, "-c", sys.argv[1], sys.argv[2]],
                    cwd=Path.cwd(), stdout=subprocess.PIPE, stderr=subprocess.PIPE)
print(json.dumps([result.returncode, hashlib.sha256(result.stdout).hexdigest(),
                  hashlib.sha256(result.stderr).hexdigest()]))
"""
        child = ("import sys; sys.stdout.buffer.write(b'a' * (2 * 1024 * 1024)); "
                 "sys.stderr.buffer.write(b'b' * (2 * 1024 * 1024)); sys.exit(int(sys.argv[1]))")
        for status in (0, 100):
            with self.subTest(status=status):
                result = subprocess.run([sys.executable, "-B", "-c", script, child, str(status)],
                                        cwd=self.root, env=self.env | {"PYTHONPATH": str(WRAPPER.parent)},
                                        capture_output=True, text=True, timeout=20)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(json.loads(result.stdout), [
                    status, hashlib.sha256(b"a" * (2 * 1024 * 1024)).hexdigest(),
                    hashlib.sha256(b"b" * (2 * 1024 * 1024)).hexdigest()])

    @unittest.skipUnless(os.name == "posix", "real POSIX inherited capture pipes")
    def test_native_cancel_reaps_direct_child_with_inherited_capture_pipes(self):
        ready, release, finished = (self.directory / name for name in
                                    ("capture.ready", "capture.release", "capture.finished"))
        script = """import subprocess, sys
from pathlib import Path
from ci_validation_run import run_native
run_native([sys.executable, "-c", *sys.argv[1:]], cwd=Path.cwd(),
           stdout=subprocess.PIPE, stderr=subprocess.PIPE)
"""
        child = """import os, signal, sys, time
from pathlib import Path
ready, release, finished = map(Path, sys.argv[1:])
signal.signal(signal.SIGTERM, signal.SIG_IGN)
grandchild = os.fork()
if grandchild:
    pending = ready.with_suffix(".tmp")
    pending.write_text(str(os.getpid()), encoding="utf-8")
    pending.replace(ready)
deadline = time.monotonic() + 30
while not release.exists() and time.monotonic() < deadline:
    time.sleep(.02)
if not grandchild:
    finished.touch()
"""
        command = [sys.executable, "-B", "-c", script, child, str(ready), str(release), str(finished)]
        with subprocess.Popen(command, cwd=self.root, env=self.env | {"PYTHONPATH": str(WRAPPER.parent)},
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as wrapper:
            try:
                deadline = time.monotonic() + 10
                while not ready.exists() and wrapper.poll() is None and time.monotonic() < deadline:
                    time.sleep(.02)
                self.assertTrue(ready.exists(), "owned child did not start")
                native_pid = int(ready.read_text())
                os.kill(wrapper.pid, signal.SIGTERM)
                self.assertEqual(wrapper.wait(timeout=10), 128 + signal.SIGTERM)
                with self.assertRaises(ProcessLookupError):
                    os.kill(native_pid, 0)
            finally:
                release.touch()
                if wrapper.poll() is None:
                    wrapper.kill()
                    wrapper.wait()
                # The child owns only its direct process, not detached or
                # inherited-pipe descendants. Release the fixture descendant.
                deadline = time.monotonic() + 10
                while ready.exists() and not finished.exists() and time.monotonic() < deadline:
                    time.sleep(.02)
        self.assertTrue(finished.exists())

    def test_archive_list_and_run_share_exact_case_filter_and_complete_inventory(self):
        inventory = fixture_inventory()
        platform = {"linux": "ubuntu-latest", "darwin": "macos-latest"}[sys.platform]
        target = {"kind": "lib", "name": "wrapper-fixture"}
        baseline = receipt_tools.target_inventory(
            inventory, package="wrapper-fixture", target=target, platform=platform,
            nextest_version=native_runner.NEXTEST_VERSION)
        contract = {"package": "wrapper-fixture", "target": target, "platform": platform,
                    "baseline": baseline, "family_test_cases": ["alpha", "beta"],
                    "family_ignored_test_cases": [], "target_ignored_test_cases": []}
        self.scenario.write_text(json.dumps({
            "version": MOCK_VERSION, "inventory": json.dumps(inventory),
            "junit": PASSING_JUNIT, "list_exit": 0, "run_exit": 0,
        }), encoding="utf-8")
        self.log.write_text("", encoding="utf-8")
        output = self.root / "target" / "reviewed-archive"
        exact_filter = ["-E", "(test(=alpha) | test(=beta))"]
        with patch.dict(os.environ, self.env, clear=True):
            identity = native_runner.candidate(self.root)
            status = native_runner.run(
                self.root, ["--locked", "-p", "wrapper-fixture", "--lib", *exact_filter],
                output=output, expected_identity=identity, expected_target_inventory=contract)
        self.assertEqual(status, 0)
        calls = [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines()]
        self.assertEqual(self.phases(calls), ["--version", "archive", "list", "run"])
        archive, listed, ran = [row["args"] for row in calls
                                if row["tool"] == "cargo" and row["args"][1] != "--version"]
        self.assertNotIn("-E", archive)
        self.assertEqual(listed[-4:-2], exact_filter)
        self.assertEqual(ran[-3:-1], exact_filter)
        for command in (archive, listed, ran):
            self.assertEqual(Path(command[command.index("--archive-file") + 1]),
                             output / "target-archive.tar.zst")
        receipt, _, _ = execution.completed_details(
            output, identity, allow_empty=False, expected_test_cases=["alpha", "beta"],
            expected_ignored_test_cases=[], expected_target_ignored_test_cases=[])
        self.assertEqual(receipt["outcomes"]["counts"]["discovered"], 3)
        self.assertEqual(receipt["outcomes"]["counts"]["passed"], 2)
        self.assertEqual(receipt["outcomes"]["counts"]["filtered"], 1)
        receipt["invocation"]["target_archive"]["sha256"] = "0" * 64
        (output / "receipt.json").write_text(json.dumps(receipt), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "archive receipt identity"):
            execution.completed_details(output, identity, allow_empty=False)

    def test_ignored_reader_created_during_archive_invalidates_target_candidate(self):
        # An ignored source reader present before planning widens the plan. A new
        # ignored reader appearing after planning must also invalidate the same
        # candidate before the reviewed target can be dispatched.
        (self.root / ".gitignore").write_text(
            "target/\ncrates/late-generated.rs\n", encoding="utf-8")
        self.git("add", ".gitignore")
        self.git("commit", "-qm", "ignore generated source reader")
        inventory = fixture_inventory()
        platform = {"linux": "ubuntu-latest", "darwin": "macos-latest"}[sys.platform]
        target = {"kind": "lib", "name": "wrapper-fixture"}
        baseline = receipt_tools.target_inventory(
            inventory, package="wrapper-fixture", target=target, platform=platform,
            nextest_version=native_runner.NEXTEST_VERSION)
        contract = {"package": "wrapper-fixture", "target": target, "platform": platform,
                    "baseline": baseline, "family_test_cases": ["alpha", "beta"],
                    "family_ignored_test_cases": [], "target_ignored_test_cases": []}
        ignored_reader = self.root / "crates" / "late-generated.rs"
        self.scenario.write_text(json.dumps({
            "version": MOCK_VERSION, "inventory": json.dumps(inventory),
            "junit": PASSING_JUNIT, "list_exit": 0, "run_exit": 0,
            "create_ignored_reader": str(ignored_reader),
        }), encoding="utf-8")
        self.log.write_text("", encoding="utf-8")
        output = self.root / "target" / "late-ignored-reader"
        with patch.dict(os.environ, self.env, clear=True):
            identity = native_runner.candidate(self.root)
            self.assertFalse(identity["dirty"])
            with self.assertRaisesRegex(ValueError, "candidate changed during target archive creation"):
                native_runner.run(
                    self.root, ["--locked", "-p", "wrapper-fixture", "--lib", "-E",
                                "(test(=alpha) | test(=beta))"],
                    output=output, expected_identity=identity, expected_target_inventory=contract)
            after = native_runner.candidate(self.root)
        self.assertFalse(after["dirty"])
        self.assertNotEqual(identity["working_changes_sha256"], after["working_changes_sha256"])
        calls = [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines()]
        self.assertEqual(self.phases(calls), ["--version", "archive"])
        self.assertTrue((output / "failure.json").is_file())
        self.assertFalse((output / "receipt.json").exists())

    def test_archive_failure_retains_native_diagnostics_and_status(self):
        driver = self.directory / "archive_failure_driver.py"
        driver.write_text(textwrap.dedent("""\
            import json
            import sys
            from pathlib import Path
            import test_ci_validation_run as fixture
            import ci_validation_run as native
            import ci_validation_receipt as receipt

            root, output = map(Path, sys.argv[1:])
            inventory = fixture.fixture_inventory()
            platform = {"linux": "ubuntu-latest", "darwin": "macos-latest"}[sys.platform]
            target = {"kind": "lib", "name": "wrapper-fixture"}
            contract = {
                "package": "wrapper-fixture", "target": target, "platform": platform,
                "baseline": receipt.target_inventory(
                    inventory, package="wrapper-fixture", target=target,
                    platform=platform, nextest_version=native.NEXTEST_VERSION),
                "family_test_cases": ["alpha", "beta"],
                "family_ignored_test_cases": [], "target_ignored_test_cases": [],
            }
            sys.exit(native.run(
                root, ["--locked", "-p", "wrapper-fixture", "--lib", "-E",
                       "(test(=alpha) | test(=beta))"], output=output,
                expected_identity=native.candidate(root), expected_target_inventory=contract))
            """), encoding="utf-8")
        self.scenario.write_text(json.dumps({
            "version": MOCK_VERSION, "inventory": json.dumps(fixture_inventory()),
            "archive_exit": 37, "archive_stdout": "compiler output marker\n",
            "archive_stderr": "compiler error marker\n",
        }), encoding="utf-8")
        self.log.write_text("", encoding="utf-8")
        output = self.root / "target" / "failed-archive"
        env = dict(self.env, PYTHONPATH=str(WRAPPER.parent))
        result = subprocess.run([sys.executable, str(driver), str(self.root), str(output)],
                                cwd=self.root, env=env, text=True, encoding="utf-8",
                                capture_output=True, timeout=30)
        self.assertEqual(result.returncode, 37, result.stderr)
        self.assertIn("compiler output marker", result.stdout)
        self.assertIn("compiler error marker", result.stderr)
        calls = [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines()]
        self.assertEqual(self.phases(calls), ["--version", "archive"])
        self.assert_no_success(result, output)
        self.assertEqual(json.loads((output / "failure.json").read_text(encoding="utf-8")), {
            "phase": "target-archive", "native_exit_code": 37, "execution_started": False})

    def test_workspace_package_target_filter_and_partition_are_identical_at_both_processes(self):
        selections = [
            ["--workspace"],
            ["-p", "wrapper-fixture", "-p", "another-fixture", "--lib", "-E",
             "test(=alpha) + test(=beta)", "--partition", "hash:1/3"],
            ["-p", "wrapper-fixture", "--test", "smoke", "--test", "cli", "--partition", "count:2/3"],
        ]
        for selection in selections:
            with self.subTest(selection=selection):
                result, output, calls = self.invoke(selection)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(self.phases(calls), ["--version", "list", "run"])
                self.assertEqual([c["args"] for c in calls if c["tool"] == "rustc"], [["-Vv"]])
                commands = [c["args"] for c in calls if c["tool"] == "cargo" and c["args"][1] != "--version"]
                common = ["--profile", "ci", "--tool-config-file", "keld-ci:" + str(output / "reporting.toml"), *selection]
                self.assertEqual(commands, [
                    ["nextest", "list", *common, "--message-format", "json"],
                    ["nextest", "run", *common, "--no-tests=fail"],
                ])
                receipt = json.loads((output / "receipt.json").read_text(encoding="utf-8"))
                self.assertEqual(receipt["invocation"]["candidate"], {
                    "commit": self.git("rev-parse", "HEAD"),
                    "committed_tree": self.git("rev-parse", "HEAD^{tree}"), "dirty": False,
                    "working_changes_sha256": hashlib.sha256(b"").hexdigest()})
                self.assertEqual(receipt["outcomes"]["passed"], [
                    {"binary_id": "wrapper-fixture", "test_name": "alpha"},
                    {"binary_id": "wrapper-fixture", "test_name": "beta"}])
                self.assertEqual(receipt["outcomes"]["counts"], {
                    "discovered": 3, "selected": 2, "passed": 2, "filtered": 1,
                    "ignored": 0, "reported_skipped": 0})
                self.assertTrue(receipt["outcomes"]["complete"])
                self.assertFalse(receipt["reuse"]["admissible"])
                for name in ("inventory.json", "junit.xml", "reporting.toml"):
                    self.assertEqual(receipt["artifacts"][name], hashlib.sha256((output / name).read_bytes()).hexdigest())

    def test_locked_serial_slice_preserves_native_arguments(self):
        arguments = ["--locked", "-p", "wrapper-fixture", "--test", "smoke",
                     "--partition", "slice:2/3", "--serial"]
        result, output, calls = self.invoke(arguments)
        self.assertEqual(result.returncode, 0, result.stderr)
        common = ["--profile", "ci", "--tool-config-file",
                  "keld-ci:" + str(output / "reporting.toml"), "--locked",
                  "-p", "wrapper-fixture", "--test", "smoke", "--partition", "slice:2/3"]
        commands = [c["args"] for c in calls if c["tool"] == "cargo" and c["args"][1] != "--version"]
        self.assertEqual(commands, [
            ["nextest", "list", *common, "--message-format", "json"],
            ["nextest", "run", *common, "--test-threads", "1", "--retries", "0",
             "--status-level", "pass", "--no-tests=fail"],
        ])

    def test_native_nonzero_is_preserved_even_with_passing_xml(self):
        result, output, calls = self.invoke(scenario={"run_exit": 37})
        self.assertEqual(result.returncode, 37, result.stderr)
        self.assertEqual(self.phases(calls), ["--version", "list", "run"])
        self.assertEqual((output / "junit.xml").read_text(encoding="utf-8"), PASSING_JUNIT)
        self.assert_no_success(result, output)
        self.assertEqual(json.loads((output / "failure.json").read_text(encoding="utf-8")), {
            "phase": "execution", "native_exit_code": 37, "execution_started": True})

    def test_discovery_nonzero_prevents_run_even_with_valid_inventory(self):
        result, output, calls = self.invoke(scenario={"list_exit": 23})
        self.assertEqual(result.returncode, 23, result.stderr)
        self.assertEqual(self.phases(calls), ["--version", "list"])
        self.assertEqual(json.loads((output / "inventory.json").read_text(encoding="utf-8")), fixture_inventory())
        self.assertFalse((output / "junit.xml").exists())
        self.assert_no_success(result, output)
        self.assertEqual(json.loads((output / "failure.json").read_text(encoding="utf-8")), {
            "phase": "discovery", "native_exit_code": 23, "execution_started": False})

    def test_invalid_duplicate_and_unexpected_inventory_prevent_run(self):
        serialized = json.dumps(fixture_inventory())
        payloads = ["{", "[]", "{}", serialized + "\nunexpected diagnostic\n",
                    serialized.replace('"test-count": 3', '"test-count": 3, "test-count": 3'),
                    serialized.replace('"ignored": false', '"ignored": false, "ignored": false', 1)]
        for payload in payloads:
            with self.subTest(payload=payload[:80]):
                result, output, calls = self.invoke(scenario={"inventory": payload})
                self.assert_no_success(result, output)
                self.assertEqual(self.phases(calls), ["--version", "list"])
                self.assertFalse((output / "junit.xml").exists())

    def test_native_failure_survives_unwritable_failure_artifact(self):
        for phase, code in (("list", 23), ("run", 37)):
            with self.subTest(phase=phase):
                result, output, calls = self.invoke(scenario={
                    phase + "_exit": code, "block_failure_record": phase})
                self.assertEqual(result.returncode, code, result.stderr)
                self.assert_no_success(result, output)
                self.assertTrue((output / "failure.json").is_dir())
                self.assertIn("cannot retain", result.stderr)
                self.assertEqual(self.phases(calls),
                                 ["--version", "list"] + (["run"] if phase == "run" else []))

    def test_native_failure_survives_unwritable_failure_artifact_and_stderr(self):
        for phase, code in (("list", 23), ("run", 37)):
            with self.subTest(phase=phase), open(os.devnull, "rb") as read_only:
                # An actual read-only file descriptor makes diagnostic writes fail.
                result, output, calls = self.invoke(scenario={
                    phase + "_exit": code, "block_failure_record": phase},
                    stderr=read_only)
                self.assertEqual(result.returncode, code, result.stdout)
                self.assert_no_success(result, output)
                self.assertTrue((output / "failure.json").is_dir())
                self.assertEqual(self.phases(calls),
                                 ["--version", "list"] + (["run"] if phase == "run" else []))

    def test_toml_path_round_trips_unicode_and_control_characters(self):
        for name in ("unicode-\U0001f600", "delete-\x7f", 'quote-"', "backslash-\\"):
            with self.subTest(name=name):
                output = self.root / "target" / name
                result, output, calls = self.invoke(output=output)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertTrue((output / "junit.xml").is_file())
                self.assertTrue((output / "receipt.json").is_file())
                self.assertEqual(self.phases(calls), ["--version", "list", "run"])

    def test_unicode_receipt_path_on_ascii_redirected_stdout(self):
        self.env["PYTHONIOENCODING"] = "ascii:strict"
        output = self.root / "target" / "unicode-\U0001f600"
        result, output, calls = self.invoke(output=output)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(r"unicode-\U0001f600", result.stdout)
        self.assertTrue((output / "receipt.json").is_file())
        self.assertEqual(self.phases(calls), ["--version", "list", "run"])

    def test_unignored_checkout_output_is_rejected_before_native_work(self):
        output = self.root / "unignored-evidence"
        result, output, calls = self.invoke(output=output)
        self.assert_no_success(result, output)
        self.assertIn("must be Git-ignored", result.stderr)
        self.assertEqual(calls, [])
        self.assertFalse(output.exists())

    def test_fresh_directory_only_checkout_ignore_allows_output(self):
        with (self.root / ".gitignore").open("a", encoding="utf-8") as stream:
            stream.write("/evidence/\n")
        self.git("add", ".gitignore")
        self.git("commit", "-qm", "directory-only evidence rule")
        output = self.root / "evidence"
        self.assertFalse(output.exists())
        result, output, calls = self.invoke(output=output)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.phases(calls), ["--version", "list", "run"])
        receipt = json.loads((output / "receipt.json").read_text(encoding="utf-8"))
        self.assertFalse(receipt["invocation"]["candidate"]["dirty"])
        self.assertEqual(receipt["outcomes"]["counts"]["passed"], 2)

    def test_ignore_for_children_does_not_allow_output_directory(self):
        with (self.root / ".gitignore").open("a", encoding="utf-8") as stream:
            stream.write("/evidence/*\n!/evidence/reporting.toml\n")
        self.git("add", ".gitignore")
        self.git("commit", "-qm", "ignore only selected evidence children")
        result, output, calls = self.invoke(output=self.root / "evidence")
        self.assert_no_success(result, output)
        self.assertIn("must be Git-ignored", result.stderr)
        self.assertEqual(self.phases(calls), ["--version"])
        self.assertFalse(output.exists())

    def test_gitignored_reader_output_is_rejected_before_native_work(self):
        output = self.root / "docs/local-evidence"
        ignore = self.root / ".gitignore"
        with ignore.open("a", encoding="utf-8") as stream:
            stream.write("\n/docs/local-evidence/\n")
        result, output, calls = self.invoke(output=output)
        self.assert_no_success(result, output)
        self.assertIn("outside reader roots", result.stderr)
        self.assertEqual(calls, [])
        self.assertFalse(output.exists())

    def test_local_ignore_is_not_checkout_owned_output_configuration(self):
        (self.root / ".git/info/exclude").write_text("local-output/\n", encoding="utf-8")
        output = self.root / "local-output" / "evidence"
        with patch.dict(os.environ, self.env, clear=True):
            with self.assertRaisesRegex(ValueError, "checkout .gitignore"):
                native_runner.output_path(self.root, output)
            self.assertEqual(native_runner.output_path(self.root, self.root / "target/evidence"),
                             self.root / "target/evidence")
        self.assertFalse(output.exists())

    def test_index_hints_cannot_hide_changed_source(self):
        for flag in ("assume-unchanged", "skip-worktree"):
            with self.subTest(flag=flag):
                self.git("update-index", "--" + flag, "README.md")
                (self.root / "README.md").write_text("uncommitted source change\n", encoding="utf-8")
                result, output, calls = self.invoke()
                self.assert_no_success(result, output)
                self.assertIn("candidate index", result.stderr)
                self.assertEqual(calls, [])
                self.git("update-index", "--no-" + flag, "README.md")

    def test_missing_report_cannot_be_replaced_by_passing_xml_on_stdout(self):
        result, output, calls = self.invoke(scenario={"junit": None, "run_stdout": PASSING_JUNIT})
        self.assert_no_success(result, output)
        self.assertEqual(self.phases(calls), ["--version", "list", "run"])
        self.assertIn(PASSING_JUNIT, result.stdout)
        failure = json.loads((output / "failure.json").read_text(encoding="utf-8"))
        self.assertEqual((failure["phase"], failure["native_exit_code"], failure["execution_started"]), ("outcomes", 0, True))

    def test_changed_native_observation_is_not_completed(self):
        for name, diagnostic in (("inventory.json", "inventory or reporting configuration changed"),
                                 ("reporting.toml", "inventory or reporting configuration changed"),
                                 ("invocation.json", "retained invocation changed")):
            with self.subTest(report=name):
                result, output, calls = self.invoke(scenario={"rewrite_report": name})
                self.assert_no_success(result, output)
                self.assertEqual(self.phases(calls), ["--version", "list", "run"])
                failure = json.loads((output / "failure.json").read_text(encoding="utf-8"))
                self.assertIn(diagnostic, failure["reason"])
                self.assertEqual(failure["native_exit_code"], 0)

    def test_unexpected_report_never_becomes_a_success_receipt(self):
        reports = ["<not-junit/>", PASSING_JUNIT + "unexpected trailing text",
                   PASSING_JUNIT.replace('name="beta"', 'name="unlisted"'),
                   PASSING_JUNIT.replace('name="beta"', 'name="alpha"')]
        for report in reports:
            with self.subTest(report=report[-100:]):
                result, output, calls = self.invoke(scenario={"junit": report})
                self.assert_no_success(result, output)
                self.assertEqual(self.phases(calls), ["--version", "list", "run"])
                failure = json.loads((output / "failure.json").read_text(encoding="utf-8"))
                self.assertEqual(failure["phase"], "outcomes")
                self.assertEqual(failure["native_exit_code"], 0)

    def test_verifier_diagnostic_survives_unwritable_failure_artifact(self):
        reason = "JUnit root must be unnamespaced testsuites"
        invalid = {"junit": "<not-junit/>"}
        control, control_output, control_calls = self.invoke(scenario=invalid)
        self.assert_no_success(control, control_output)
        self.assertEqual(self.phases(control_calls), ["--version", "list", "run"])
        self.assertIn(reason, control.stderr)
        failure = json.loads((control_output / "failure.json").read_text(encoding="utf-8"))
        self.assertEqual((failure["phase"], failure["native_exit_code"], failure["reason"]),
                         ("outcomes", 0, reason))

        result, output, calls = self.invoke(scenario={**invalid, "block_failure_record": "run"})
        self.assert_no_success(result, output)
        self.assertEqual(result.returncode, control.returncode)
        self.assertEqual(self.phases(calls), ["--version", "list", "run"])
        self.assertTrue((output / "failure.json").is_dir())
        self.assertIn(reason, result.stderr)

    def test_existing_directory_refuses_overwrite_and_cannot_reuse_stale_success(self):
        first, output, _ = self.invoke()
        self.assertEqual(first.returncode, 0, first.stderr)
        before = {p.name: p.read_bytes() for p in output.iterdir()}
        second, _, calls = self.invoke(scenario={"run_exit": 41, "junit": None}, output=output)
        self.assertNotEqual(second.returncode, 0)
        self.assertNotIn("CI validation receipt:", second.stdout)
        self.assertEqual(self.phases(calls), ["--version"])
        self.assertEqual({p.name: p.read_bytes() for p in output.iterdir()}, before)
        empty = self.root / "target" / "already-created-empty"
        empty.mkdir()
        rejected, _, calls = self.invoke(output=empty)
        self.assert_no_success(rejected, empty)
        self.assertEqual(self.phases(calls), ["--version"])
        self.assertEqual(list(empty.iterdir()), [])

    def test_invalid_partitions_fail_before_any_native_call(self):
        for partition in ("hash:0/3", "hash:4/3", "count:1/0", "count:01/3",
                          "slice:0/3", "slice:4/3", "slice:1/0", "slice:01/3",
                          "other:1/3", "hash:1/2 trailing"):
            with self.subTest(partition=partition):
                result, output, calls = self.invoke(["--workspace", "--partition", partition])
                self.assert_no_success(result, output)
                self.assertEqual(calls, [])
                self.assertFalse(output.exists())

    def test_explicit_empty_partition_fails_before_any_native_call(self):
        # Empty means an invalid supplied partition, not permission to drop a
        # requested shard and execute the full unpartitioned selection.
        result, output, calls = self.invoke(["--workspace", "--partition", ""])
        self.assert_no_success(result, output)
        self.assertEqual(calls, [])
        self.assertFalse(output.exists())

    def test_malformed_selection_fails_before_any_native_call(self):
        selections = [[], ["--workspace", "-p", "wrapper-fixture"], ["-p", ""],
                      ["-p", "bad/name"], ["-p=--workspace"], ["--workspace", "--test", "bad/name"],
                      ["--workspace", "-E", ""], ["--workspace", "-E", "   "],
                      ["--workspace", "--unexpected-option"]]
        for selection in selections:
            with self.subTest(selection=selection):
                result, output, calls = self.invoke(selection)
                self.assert_no_success(result, output)
                self.assertEqual(calls, [])
                self.assertFalse(output.exists())

    def test_further_edits_in_an_already_dirty_checkout_prevent_receipt(self):
        for name in ("README.md", "untracked.rs"):
            with self.subTest(path=name):
                path = self.root / name
                path.write_text("dirty before execution\n", encoding="utf-8")
                result, output, calls = self.invoke(scenario={"change_source": name})
                self.assert_no_success(result, output)
                self.assertEqual(self.phases(calls), ["--version", "list", "run"])
                failure = json.loads((output / "failure.json").read_text(encoding="utf-8"))
                self.assertIn("checkout identity changed", failure["reason"])
                self.assertEqual(path.read_text(encoding="utf-8"), "changed during execution\n")

    def test_valid_empty_inventory_requires_explicit_permission(self):
        empty = {"inventory": json.dumps({"rust-build-meta": {}, "rust-suites": {}, "test-count": 0}),
                 "junit": '<testsuites tests="0" failures="0" errors="0"/>'}
        rejected, output, calls = self.invoke(scenario=empty)
        self.assert_no_success(rejected, output)
        self.assertEqual(self.phases(calls), ["--version", "list", "run"])
        accepted, output, calls = self.invoke(["--workspace", "--allow-empty"], scenario=empty)
        self.assertEqual(accepted.returncode, 0, accepted.stderr)
        self.assertEqual(calls[-1]["args"][-1], "--no-tests=pass")
        receipt = json.loads((output / "receipt.json").read_text(encoding="utf-8"))
        self.assertEqual(receipt["outcomes"]["counts"]["selected"], 0)
        self.assertEqual(receipt["outcomes"]["counts"]["passed"], 0)
        self.assertTrue(receipt["invocation"]["allow_empty"])


if __name__ == "__main__":
    unittest.main()
