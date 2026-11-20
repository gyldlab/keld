#!/usr/bin/env python3
"""Real macOS process-identity controls for installed crash Ready witnesses."""

from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

import macos_local_package_acceptance as smoke
import macos_local_package_crashes as crash


@unittest.skipUnless(sys.platform == "darwin", "native macOS process identity required")
class ReadyGenerationTests(unittest.TestCase):
    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory(prefix="gh1404-crash-ready-")
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name)
        self.evidence = smoke.Evidence(root / "evidence")
        self.directory = root / "ready"
        self.directory.mkdir(mode=0o700)
        pid, ppid, uid, sec, usec, executable = smoke.native_process_identity(os.getpid())
        self.role = smoke.ProcessFact(pid, ppid, f"{sec}.{usec:06d}", executable, False, uid)
        self.assertTrue(smoke.current_exact_role(self.role))
        self.nonce = "a" * 64
        self.witness = self.directory / f"{pid}.json"

    def payload(self, nonce: str | None = None) -> bytes:
        return (json.dumps({"nonce": self.nonce if nonce is None else nonce,
                            "pid": self.role.pid, "ready": True,
                            "echo": {"message": "keld", "count": 1}}) + "\n").encode()

    def observe(self, before: dict[str, tuple[int, int, int, int]]) -> None:
        crash.wait_ready(self.evidence, self.role, self.directory, self.nonce, "fixture", before)

    def test_new_generation_ready_after_prelaunch_snapshot(self) -> None:
        before = smoke.ready_snapshot(self.directory)
        self.witness.write_bytes(self.payload())
        self.observe(before)
        self.assertIn("fixture-authenticated-ready-echo",
                      (self.evidence.root / "events.jsonl").read_text())

    def test_preexisting_matching_pid_and_nonce_are_not_new_ready(self) -> None:
        self.witness.write_bytes(self.payload())
        before = smoke.ready_snapshot(self.directory)
        # Bound the negative test while using the real current process identity.
        with mock.patch.object(smoke, "PROCESS_TIMEOUT", 0.075):
            with self.assertRaisesRegex(RuntimeError, "no causal Host Ready and echo witness"):
                self.observe(before)
        self.assertFalse((self.evidence.root / "events.jsonl").exists())

    def test_new_atomic_write_for_reused_pid_replaces_old_ready(self) -> None:
        self.witness.write_bytes(self.payload())
        before = smoke.ready_snapshot(self.directory)
        staged = self.directory / "fresh.partial"
        staged.write_bytes(self.payload())
        os.replace(staged, self.witness)
        self.assertNotEqual(smoke.ready_snapshot(self.directory)[self.witness.name],
                            before[self.witness.name])
        self.observe(before)

    def test_fresh_witness_with_wrong_nonce_still_refuses(self) -> None:
        self.witness.write_bytes(self.payload())
        before = smoke.ready_snapshot(self.directory)
        staged = self.directory / "fresh.partial"
        staged.write_bytes(self.payload("b" * 64))
        os.replace(staged, self.witness)
        with self.assertRaisesRegex(RuntimeError, "stale or invalid Ready witness"):
            self.observe(before)

    def test_real_bun_writer_replaces_old_same_pid_witness(self) -> None:
        bun = os.environ.get("GH1404_TEST_BUN") or shutil.which("bun")
        if not bun:
            self.skipTest("provide verified Bun via GH1404_TEST_BUN for producer test")
        helper = Path(__file__).with_name("macos_local_package_crash_witness_reuse.ts")
        result = subprocess.run(
            [bun, str(helper), str(self.directory), self.nonce],
            capture_output=True, text=True, timeout=15, check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        receipt = json.loads(result.stdout)
        self.assertTrue(receipt["replaced"])
        self.assertNotEqual(receipt["first_inode"], receipt["second_inode"])
        expected = json.loads(self.payload())
        expected["pid"] = receipt["pid"]
        self.assertEqual(json.loads((self.directory / f'{receipt["pid"]}.json').read_text()),
                         expected)


if __name__ == "__main__":
    unittest.main()
