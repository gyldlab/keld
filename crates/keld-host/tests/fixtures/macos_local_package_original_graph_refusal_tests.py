#!/usr/bin/env python3
"""Receipt-join regressions only; synthetic files are not native qualification."""
import hashlib
import json
import os
import plistlib
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch
import subprocess
import sys

import macos_local_package_acceptance as smoke
import macos_local_package_launch_facts as facts
import macos_local_package_original_graph_refusal as refusal
import macos_local_package_security as security

refusal.smoke = smoke
refusal.facts = facts
refusal.security = security


def write_json(path, value):
    path.write_text(json.dumps(value), encoding="utf-8")
    return smoke.file_hash(path)


class PositiveReceiptBinding(unittest.TestCase):
    def setUp(self):
        self.scratch = tempfile.TemporaryDirectory(prefix="gh1404-positive-join-")
        self.addCleanup(self.scratch.cleanup)
        base = Path(self.scratch.name).resolve()
        self.app = base / "fixture.app"
        root = self.app / "Contents/Resources/app"
        entry, dependency = root / "main.mjs", root / "first.mjs"
        bun, host = self.app / refusal.BUN, self.app / refusal.HOST
        for file in (entry, dependency, bun, host, self.app / refusal.POLICY):
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(b"synthetic")
        self.graph = {"files": [{"path": "main.mjs"}, {"path": "first.mjs"}]}
        graph_sha = write_json(self.app / refusal.GRAPH, self.graph)
        policy_sha = smoke.file_hash(self.app / refusal.POLICY)
        self.boot = {"entry": "main.mjs",
                     "graph": {"content_sha256": "sha256:" + graph_sha},
                     "permissions": {"content_sha256": "sha256:" + policy_sha}}
        boot_sha = write_json(self.app / refusal.BOOT, self.boot)
        self.artifact = {"signedApplicationFiles": [], "dmgSha256": "1" * 64,
                         "finalHostSha256": smoke.file_hash(host),
                         "finalBunSha256": smoke.file_hash(bun)}
        self.artifact_sha = hashlib.sha256(json.dumps(self.artifact).encode()).hexdigest()
        self.static = base / "static.json"
        self.static_record = {
            "status": "CURRENT_ORIGINAL_WITNESS_SIGNED_RELOCATED_STATIC_PASS",
            "app": str(self.app), "artifact_receipt_sha256": self.artifact_sha,
            "signed_inventory": 0, "graph_rows": 2, "dmg_sha256": "1" * 64,
            "graph_sha256": graph_sha, "boot_sha256": boot_sha, "policy_sha256": policy_sha,
            "final_host_sha256": self.artifact["finalHostSha256"],
            "bun_sha256": self.artifact["finalBunSha256"],
        }
        self.directory = base / "markers"
        self.directory.mkdir()
        self.positive = base / "positive.json"
        self.markers = ["FIRST_DEPENDENCY", "ORIGINAL_ENTRY", "READY"]
        self.proof = {
            "status": "PASS_SCOPED_NATIVE_ORIGINAL_POSITIVE_AND_A6_EFFECTS",
            "failure": None, "oracle": "PASS", "retired": True, "complete_marker": True,
            "static_receipt_sha256": write_json(self.static, self.static_record),
            "roles": [
                {"pid": 10, "ppid": 9, "uid": 1, "guardian": False, "executable": str(host)},
                {"pid": 11, "ppid": 10, "uid": 1, "guardian": True, "executable": str(host)},
                {"pid": 12, "ppid": 11, "uid": 1, "guardian": False, "executable": str(bun)},
            ],
            "positive_markers": {},
            "logs": {},
        }
        nonce = "a" * 64
        launch = {"schema": 7, "root": str(root), "resourcesRoot": str(root.parent),
                  "graphSha256": "sha256:" + graph_sha, "policySha256": "sha256:" + policy_sha}
        for index, (phase, marker) in enumerate(zip(("first", "entry", "ready"), self.markers)):
            module = dependency if phase == "first" else entry
            paths = {"module": module, "main": entry, "bunMain": entry, "argv1": entry,
                     "bun": bun, "argv0": bun, "execPath": bun, "resources": root.parent}
            row = {"marker": marker, "pid": 12, "ppid": 11, "nonce": nonce,
                   "module": str(module), "importMetaMain": phase != "first",
                   "bunMain": str(entry), "execPath": str(bun),
                   "argv": [str(bun), str(entry)], "observedAtNs": str(index),
                   "sameArgvObject": True, "launch": launch, "ready": phase == "ready",
                   "ids": {key: {"dev": str(path.stat().st_dev), "ino": str(path.stat().st_ino)}
                           for key, path in paths.items()}}
            file = self.directory / f"12-{phase}.json"
            self.proof["positive_markers"][phase] = {
                "path": str(file), "sha256": write_json(file, row), "marker": marker, "record": row}
        trace = base / "trace.jsonl"
        trace.write_text("\n".join(json.dumps({"kind": kind, "nonce": nonce, "pid": 12, "ppid": 11,
                                              **launch}) for kind in ("launch", "complete")),
                         encoding="utf-8")
        self.proof.update(trace=str(trace), trace_sha256=smoke.file_hash(trace), trace_rows=2)
        for name in ("host.stdout.log", "host.stderr.log"):
            file = base / name
            file.write_bytes(b"fixture")
            self.proof["logs"][name] = smoke.file_hash(file)
        self.logs = sorted(self.directory.iterdir())

    def verify(self):
        digest = write_json(self.positive, self.proof)
        return refusal.verify_positive_binding(
            self.app, self.artifact, self.artifact_sha, self.positive, digest, self.static,
            self.directory, self.logs, self.markers, self.boot, self.graph)[0]

    def test_matching_record(self):
        self.assertEqual(len(self.verify()), 3)

    def test_runtime_pins_use_their_own_digest(self):
        app_id = "dev.gyldlab.fixture"
        raw, tree = self.artifact["finalBunSha256"], smoke.bun_tree_hash(self.app / refusal.BUN)
        for receipt_pin, seal_pin, error in ((raw, tree, None), (tree, tree, "external pin mismatch"),
                                             (raw, raw, "wrong sealed runtime")):
            with self.subTest(receipt_pin=receipt_pin, seal_pin=seal_pin):
                (self.app / refusal.INFO).write_bytes(plistlib.dumps({
                    "CFBundleIdentifier": app_id, "CFBundleExecutable": "keld-host",
                    "KELDLocalBundle": {"schema": 2, "bunTreeSha256": seal_pin}}))
                receipt = {**self.artifact, "application": {"id": app_id}, "finalBunSha256": receipt_pin}
                if error:
                    with self.assertRaisesRegex(RuntimeError, error):
                        refusal.signed_app_id(self.app, receipt)
                else:
                    self.assertEqual(refusal.signed_app_id(self.app, receipt), app_id)

    def test_failed_positive(self):
        self.proof["status"] = "FAIL"
        with self.assertRaisesRegex(RuntimeError, "not passed"):
            self.verify()

    def test_different_artifact_even_with_valid_static_pin(self):
        self.static_record["artifact_receipt_sha256"] = "b" * 64
        self.proof["static_receipt_sha256"] = write_json(self.static, self.static_record)
        with self.assertRaisesRegex(RuntimeError, "not for this signed app"):
            self.verify()

    def test_separately_supplied_marker_logs_refused(self):
        alternate = self.positive.parent / "separate.json"
        alternate.write_bytes(self.logs[0].read_bytes())
        self.logs[0] = alternate
        with self.assertRaisesRegex(RuntimeError, "same three pinned files"):
            self.verify()

    def test_other_run_nonce_even_with_matching_marker_digest(self):
        ready = self.proof["positive_markers"]["ready"]
        ready["record"]["nonce"] = "c" * 64
        ready["sha256"] = write_json(Path(ready["path"]), ready["record"])
        with self.assertRaisesRegex(RuntimeError, "one ordered run"):
            self.verify()

    def test_changed_raw_host_log_refused(self):
        (self.positive.parent / "host.stderr.log").write_bytes(b"changed")
        with self.assertRaisesRegex(RuntimeError, "external pin mismatch"):
            self.verify()

    def test_extra_witness_names_refused_before_open(self):
        expected = {path.name for path in self.logs}
        (self.directory / "extra.json").write_bytes(b"extra")
        with patch.object(refusal.os, "open", side_effect=AssertionError("unexpected open")):
            with self.assertRaisesRegex(RuntimeError, "names differ"):
                refusal.witness_snapshot(self.directory, expected)

    def test_over_limit_witness_count_refused_before_open(self):
        for index in range(33):
            (self.directory / f"extra-{index}").touch()
        with patch.object(refusal.os, "open", side_effect=AssertionError("unexpected open")):
            with self.assertRaisesRegex(RuntimeError, "exceeds bound"):
                refusal.witness_snapshot(self.directory)

    def test_witness_path_replacement_refused_during_descriptor_capture(self):
        directory = self.directory.parent / "single-witness"
        directory.mkdir()
        path = directory / "witness"
        path.write_bytes(b"original")
        original_fstat = os.fstat
        count = 0
        def replace_after_read(fd):
            nonlocal count
            result = original_fstat(fd)
            count += 1
            if count == 2:
                replacement = directory / "replacement"
                replacement.write_bytes(b"replaced")
                replacement.replace(path)
            return result
        with patch.object(refusal.os, "fstat", side_effect=replace_after_read):
            with self.assertRaisesRegex(RuntimeError, "witness changed during capture"):
                refusal.witness_snapshot(directory)

    def test_parse_uses_pinned_bytes_not_later_path_contents(self):
        digest = write_json(self.positive, {"status": "original"})
        real = refusal.pinned_bytes
        def replace_after_read(path, expected, limit):
            data = real(path, expected, limit)
            write_json(path, {"status": "replacement"})
            return data
        with patch.object(refusal, "pinned_bytes", side_effect=replace_after_read):
            self.assertEqual(refusal.pinned_json(self.positive, digest), {"status": "original"})
        with self.assertRaisesRegex(RuntimeError, "external pin mismatch"):
            refusal.pinned_json(self.positive, digest)

    def test_cleanup_preserves_primary_failure_and_attempts_every_owner(self):
        host, watcher, witness, evidence = Mock(), Mock(), Mock(), Mock()
        host.poll.return_value = watcher.poll.return_value = None
        host.wait.side_effect = subprocess.TimeoutExpired("host", 5)
        witness.close.side_effect = OSError("vnode close failure")
        with patch.object(security, "exact_census", side_effect=[[{"pid": 42}], []]):
            refusal.cleanup_refusal(evidence, self.app, "fixture", host, watcher, witness,
                                    "original refusal")
        host.kill.assert_called_once()
        watcher.kill.assert_called_once()
        watcher.wait.assert_called_once_with(timeout=5)
        witness.close.assert_called_once()
        recorded = evidence.record.call_args.kwargs
        self.assertEqual(recorded["original_failure"], "original refusal")
        self.assertEqual(recorded["census"], [])
        self.assertEqual(len(recorded["cleanup_errors"]), 2)

    def test_cleanup_survivor_fails_even_without_primary_error(self):
        evidence, witness = Mock(), Mock()
        with patch.object(security, "exact_census", return_value=[{"pid": 42}]), \
             patch.object(refusal.time, "monotonic", side_effect=[0, 6]):
            with self.assertRaisesRegex(RuntimeError, "not proven retired"):
                refusal.cleanup_refusal(evidence, self.app, "fixture", None, None, witness, None)
        self.assertEqual(evidence.record.call_args.kwargs["census"], [{"pid": 42}])


@unittest.skipUnless(sys.platform == "darwin", "the shared watcher is macOS only")
class NativeObserverHandshake(unittest.TestCase):
    """The real shared watcher, compiled from this checkout, over inert shells."""
    SOURCE = Path(__file__).resolve().parents[4]

    @classmethod
    def setUpClass(cls):
        scratch = tempfile.TemporaryDirectory(prefix="gh1404-native-observer-")
        cls.addClassCleanup(scratch.cleanup)
        cls.base = Path(scratch.name).resolve()
        evidence = Mock(root=cls.base)
        evidence.command.side_effect = lambda _step, argv, timeout: subprocess.run(
            argv, check=True, timeout=timeout)
        cls.watcher = refusal.compile_existing_watcher(evidence, cls.SOURCE)

    def setUp(self):
        self.root = Path(tempfile.mkdtemp(dir=self.base))
        self.output = Path(tempfile.mkdtemp(dir=self.base)) / "native.stdout"

    def child(self, script):
        child = subprocess.Popen(["/bin/sh", "-c", "kill -STOP $$; " + script, "fixture",
                                  str(self.root)], stdin=subprocess.DEVNULL)
        self.addCleanup(lambda: (child.poll() is None and child.kill(), child.wait()))
        refusal.wait_stopped(child)
        return child

    def observe(self, child, argv, timeout=20):
        with self.output.open("xb") as out:
            watcher = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=out,
                                       stderr=subprocess.DEVNULL)
        self.addCleanup(lambda: (watcher.poll() is None and watcher.kill(), watcher.wait(),
                                 watcher.stdin.close()))
        return refusal.observe_stopped_child(child, watcher, self.output, timeout)

    def test_missing_watcher_definition_is_refused(self):
        source = self.root / "crates/keld-host/tests/no_flag/macos/support/admission.rs"
        source.parent.mkdir(parents=True)
        source.write_text("const OTHER: &str = r#\"import Darwin\"#;\n", encoding="utf-8")
        with self.assertRaisesRegex(RuntimeError, "watcher source not found"):
            refusal.compile_existing_watcher(Mock(root=self.root), self.root)

    def test_quiet_child_completes_and_keeps_its_exit_code(self):
        child = self.child("exit 7")
        census = refusal.SessionCensus([self.root])
        self.assertEqual(self.observe(child, [
            self.watcher, str(child.pid), *census.watcher_arguments(child.pid)]), (7, []))

    def test_only_a_session_directory_made_after_the_census_is_reported(self):
        child = self.child('mkdir "$1/kb-$(printf %x $$)-new"; exit 7')
        (self.root / f"kb-{child.pid:x}-old").mkdir()
        census = refusal.SessionCensus([self.root])
        self.assertEqual(len(census.watcher_arguments(child.pid)), 3)
        code, observed = self.observe(child, [
            self.watcher, str(child.pid), *census.watcher_arguments(child.pid)])
        # A sample may also catch the shell's own short-lived mkdir process.
        self.assertEqual((code, [row for row in observed if not row.startswith("CHILD ")]),
                         (7, [f"SESSION {self.root}/kb-{child.pid:x}-new"]))

    def test_an_invalid_watcher_never_resumes_the_child(self):
        for script, reason in (("echo INVALID; read x", "invalid watcher READY"),
                               ("exit 3", "watcher retired before final sample: exit 3")):
            with self.subTest(script):
                self.setUp()
                child = self.child('touch "$1/resumed"')
                with self.assertRaisesRegex(RuntimeError, reason):
                    self.observe(child, ["/bin/sh", "-c", script])
                self.assertEqual(list(self.root.iterdir()), [])

    def test_completion_must_echo_this_run_after_the_final_request(self):
        for script in ("echo READY; read x; echo DONE", "echo READY; read x; echo DONE 0123456789abcdef",
                       'echo READY; read x; echo DONE; echo "DONE ${x#F}"',
                       'echo READY; read x; echo "DONE ${x#F}"; exit 1', "echo READY; read x"):
            with self.subTest(script):
                self.setUp()
                child = self.child("exit 7")
                with self.assertRaisesRegex(RuntimeError, "did not complete this run's final sample"):
                    self.observe(child, ["/bin/sh", "-c", script])


if __name__ == "__main__":
    unittest.main()
