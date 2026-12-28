"""Native checkout, evidence and subprocess contracts."""

import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

import ci_validation_run as native_runner


WRAPPER = Path(__file__).with_name("ci_validation_run.py").resolve()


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

    def test_index_hints_cannot_hide_changed_source(self):
        tracked = self.root / ".gitignore"
        original = tracked.read_bytes()
        for flag in ("assume-unchanged", "skip-worktree"):
            with self.subTest(flag=flag):
                self.git("update-index", "--" + flag, tracked.name)
                tracked.write_bytes(original + b"/hidden/\n")
                with self.assertRaisesRegex(ValueError, "candidate index"):
                    native_runner.candidate(self.root)
                self.git("update-index", "--no-" + flag, tracked.name)
                tracked.write_bytes(original)
                self.assertFalse(native_runner.candidate(self.root)["dirty"])

    def test_only_checkout_ignored_output_outside_reader_roots_is_allowed(self):
        (self.root / ".git/info/exclude").write_text("local-output/\n", encoding="utf-8")
        with (self.root / ".gitignore").open("a", encoding="utf-8") as stream:
            stream.write("/docs/evidence/\n")
        for path, message in (("public", "must be Git-ignored"),
                              ("local-output", "checkout .gitignore"),
                              ("docs/evidence", "outside reader roots")):
            with self.subTest(path=path), self.assertRaisesRegex(ValueError, message):
                native_runner.output_path(self.root, self.root / path)
            self.assertFalse((self.root / path).exists())

    def test_reporting_path_round_trips_toml(self):
        import tomllib
        config = self.directory / "reporting.toml"
        report = self.directory / 'résultat-😀-\x7f-"-\\.xml'
        native_runner.write_reporting_config(config, report)
        parsed = tomllib.loads(config.read_text(encoding="utf-8"))
        self.assertEqual(parsed["profile"]["ci"]["junit"]["path"], str(report))

    def test_shared_allocator_refuses_child_only_ignore(self):
        output = self.root / "evidence"
        # The absent-directory hint is insufficient: the actual leaf is not ignored.
        self.assertEqual(native_runner.output_path(self.root, output), output)
        with self.assertRaisesRegex(ValueError, "must be Git-ignored"):
            native_runner.allocate_output(self.root, output)
        self.assertFalse(output.exists())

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


@unittest.skipIf(os.name == "nt", "POSIX checkout and process contracts")
class ValidationRunProcessTests(unittest.TestCase):
    def setUp(self):
        # Spaces exercise argument boundaries in executable/config/output paths.
        temporary = tempfile.TemporaryDirectory(prefix="keld wrapper process ")
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name).resolve()
        self.root = self.directory / "checkout"
        self.root.mkdir()
        self.env = dict(os.environ)
        local_names = subprocess.check_output(
            ["git", "rev-parse", "--local-env-vars"], cwd=self.root, text=True).splitlines()
        for key in local_names:
            self.env.pop(key, None)
        self.env.update({
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_NOSYSTEM": "1",
            "PYTHONDONTWRITEBYTECODE": "1",
        })
        self.git("init", "-q")
        self.git("config", "maintenance.auto", "false")
        self.git("config", "commit.gpgsign", "false")
        self.git("config", "user.name", "wrapper-process-fixture")
        self.git("config", "user.email", "wrapper-fixture@example.invalid")
        (self.root / ".gitignore").write_text("target/\n", encoding="utf-8")
        (self.root / "README.md").write_text("real Git fixture\n", encoding="utf-8")
        self.git("add", ".gitignore", "README.md")
        self.git("commit", "-qm", "fixture")

    def git(self, *arguments):
        return subprocess.check_output(
            ["git", *arguments], cwd=self.root, env=self.env, text=True, encoding="utf-8").strip()

    def test_discovery_status_survives_unwritable_artifact_and_stderr(self):
        # A buffered diagnostic failure at interpreter shutdown must not replace exit 37.
        (self.root / "failure.json").mkdir()
        script = ("from ci_validation_run import preserve_native_failure; "
                  "from pathlib import Path; "
                  "raise SystemExit(preserve_native_failure(Path.cwd(), 'discovery', 37))")
        with open(os.devnull, "rb") as read_only:
            for stderr in (subprocess.PIPE, read_only):
                result = subprocess.run([sys.executable, "-B", "-c", script], cwd=self.root,
                                        env=self.env | {"PYTHONPATH": str(WRAPPER.parent)}, stderr=stderr)
                self.assertEqual(result.returncode, 37, result.stderr)
                if stderr == subprocess.PIPE:
                    self.assertIn(b"cannot retain", result.stderr)
                self.assertFalse((self.root / "receipt.json").exists())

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



if __name__ == "__main__":
    unittest.main()
