#!/usr/bin/env python3
"""Portable tests of the real launch-facts oracle wiring, not native acceptance.

Run directly with Python. OS observations are controlled at the existing smoke
observer boundary; the actual driver, bounded logs and clean-exit check run.
"""
from contextlib import ExitStack
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import MagicMock, patch

import macos_local_package_acceptance as smoke
import macos_local_package_launch_facts as facts



def framed_bun_stdout(row: str) -> str:
    """Model the Host's physical stderr forwarding of these fixture markers."""
    data = (row + "\n").encode("utf-8")
    chunks = []
    while data:
        end = min(len(data), 384)
        while end < len(data) and data[end] & 0xc0 == 0x80:
            end -= 1
        chunk, data = data[:end], data[end:]
        chunks.append(("[bun stdout] " if chunks else "") + chunk.decode("utf-8"))
        if data:
            chunks.append("\n")
    return "".join(chunks)


class FramedRecordTests(unittest.TestCase):
    def test_reassembles_stdout_at_utf8_boundaries_without_consuming_next_record(self):
        # 382 bytes before a four-byte scalar: the exact Host split leaves
        # two bytes unused in fragment 1, then fills a 384-byte continuation.
        stem = facts.BEFORE_READY + '{"label":"'
        before = 'a' * (382 - len(stem))
        after = 'b' * 380
        payload = before + '🧪' + after + 'tail'
        framed = "\n".join([
            stem + before,
            "[bun stdout] 🧪" + after,
            '[bun stdout] tail"}',
            facts.READY + '{"ready":true}',
        ])
        self.assertEqual(facts.one_record(framed, facts.BEFORE_READY), {"label": payload})
        self.assertEqual(facts.one_record(framed, facts.READY), {"ready": True})

    def test_malformed_or_nonadjacent_continuation_cannot_complete_record(self):
        stem = facts.FIRST + '{"label":"'
        fragment = stem + 'a' * (384 - len(stem))
        suffix = 'tail"}'
        for framed in [
            fragment,
            fragment + '\n[bun stderr] ' + suffix,
            fragment + '\nother output\n[bun stdout] ' + suffix,
            fragment[:-20] + '\n[bun stdout] ' + suffix,
        ]:
            with self.subTest(framed=framed), self.assertRaises(json.JSONDecodeError):
                facts.one_record(framed, facts.FIRST)

    def test_duplicate_and_unframed_oversize_are_refused(self):
        line = facts.FIRST + '{}'
        with self.assertRaisesRegex(RuntimeError, "exactly one"):
            facts.one_record(line + '\n' + line, facts.FIRST)
        too_large = facts.FIRST + json.dumps({"label": "a" * 384})
        with self.assertRaisesRegex(RuntimeError, "oversized unframed"):
            facts.one_record(too_large, facts.FIRST)



class LaunchFactsFixtureInventoryTests(unittest.TestCase):
    def test_stock_non_graph_bundle_has_only_three_generated_owner_leaves(self):
        # stage_fixture uses smoke.stage_hello without rendererSource or graphSource.
        # The fourth Core runtime entry belongs only to an original-graph bundle.
        self.assertEqual(facts.BOOTSTRAP, (
            "keld-launch-facts/kipc/src/launch-facts.ts",
            "keld-launch-facts/electron/src/process-facts.ts",
            "keld-launch-facts/electron/src/installed-launch-preload.ts",
        ))
        self.assertEqual(len(facts.BOOTSTRAP) * 2, 6)


class ReadySnapshotTests(unittest.TestCase):
    def snapshot_while(self, name: str, action) -> dict:
        """Run `action` between the enumeration and the stat of `name`."""
        real, armed = Path.lstat, [True]

        def lstat(path):
            if path.name == name and armed.pop() if armed else False:
                action(path)
            return real(path)

        with patch.object(Path, "lstat", lstat):
            return smoke.ready_snapshot(self.directory)

    def setUp(self):
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)

    def test_rename_between_listing_and_stat_reports_the_published_witness(self):
        partial = self.directory / "7.json.partial"
        partial.write_text("{}")
        final = self.directory / "7.json"
        self.assertEqual(set(self.snapshot_while(partial.name, lambda p: p.rename(final))),
                         {final.name})

    def test_vanished_final_witness_is_refused(self):
        final = self.directory / "7.json"
        final.write_text("{}")
        with self.assertRaises(FileNotFoundError):
            self.snapshot_while(final.name, Path.unlink)

    def test_link_and_overfull_directory_are_refused(self):
        (self.directory / "7.json").symlink_to("/dev/null")
        with self.assertRaisesRegex(RuntimeError, "non-regular"):
            smoke.ready_snapshot(self.directory)
        for index in range(smoke.READY_WITNESS_LIMIT):
            (self.directory / f"extra-{index}").touch()
        with self.assertRaisesRegex(RuntimeError, "test bound"):
            smoke.ready_snapshot(self.directory)


    def test_ready_witness_belongs_to_current_bun_birth_through_read(self):
        role = smoke.ProcessFact(7, 1, "2.000001", "/fixture/bun", False, 1000)
        leaf = self.directory / "7.json"
        leaf.write_text(json.dumps({"nonce": "selected", "pid": role.pid, "ready": True,
                                    "echo": {"message": "keld", "count": 1}}))
        for stamp, live, valid in (
            (2_000_000_000, [True, True], False),  # Previous birth in same second.
            (2_000_001_000, [True, False], False), # Exited during observation.
            (2_000_001_000, [True, True], True),
        ):
            with self.subTest(stamp=stamp, live=live):
                os.utime(leaf, ns=(stamp, stamp))
                evidence = MagicMock()
                with patch.object(smoke, "current_exact_role", side_effect=live), \
                        patch.object(smoke.time, "monotonic", side_effect=[0, 0, smoke.PROCESS_TIMEOUT + 1]), \
                        patch.object(smoke.time, "sleep"):
                    if valid:
                        smoke.wait_ready_echo(evidence, role, self.directory, "selected", {}, "fixture")
                        evidence.record.assert_called_once()
                    else:
                        with self.assertRaises(RuntimeError):
                            smoke.wait_ready_echo(evidence, role, self.directory, "selected", {}, "fixture")
                        evidence.record.assert_not_called()


class LaunchFactsExitTests(unittest.TestCase):
    def exercise(self, exit_code=0, fatal="", wait_error=None, quit_error=None):
        with TemporaryDirectory() as temporary:
            root = Path(temporary)
            for name in ("logs", "broker-allowed", "broker-denied"):
                (root / name).mkdir()
            (root / "broker-denied/sentinel.txt").write_bytes(b"GH1404_DENIED_SENTINEL\n")
            app = root / "Example.app"
            host, bun = app / "Contents/MacOS/keld-host", app / "Contents/Helpers/bun"
            roles = [smoke.ProcessFact(100, 1, "1.000001", str(host), False, 1000),
                     smoke.ProcessFact(101, 100, "1.000002", str(host), True, 1000),
                     smoke.ProcessFact(102, 101, "1.000003", str(bun), False, 1000)]
            witness = {"facts": {"early": {"path": "x" * 608}, "notes": "y" * 700}}
            output = "".join(framed_bun_stdout(row) for row in [
                facts.FIRST + json.dumps(witness["facts"]["early"]),
                facts.BEFORE_READY + json.dumps(witness["facts"]),
                facts.READY + json.dumps({"pid": 102, "ppid": 101, "ready": True,
                    "appPath": str(app / "Contents/Resources/app"),
                    "resourcesPath": str(app / "Contents/Resources"), "execPath": str(bun),
                    "argv": [str(bun), str(app / "Contents/Resources/app/src/main.ts")]}),
                facts.BROKER + json.dumps({"read": "KELD-GUARD002", "write": "KELD-GUARD002"}),
                "GH1404_QUIT_REPLY_CONFIRMED",
            ])
            order = []
            exit_status = {"exit_code": exit_code, "source": "controlled observer"}
            exit_observer = MagicMock()

            def enroll(identity):
                self.assertEqual(identity, roles[0])
                order.append("enroll")
                return exit_observer

            def wait():
                order.append("wait")
                if wait_error:
                    raise RuntimeError(wait_error)
                return exit_status

            def quit(*_):
                order.append("quit")
                if quit_error:
                    raise RuntimeError(quit_error)
                return {"state": "ACCEPTED"}

            def ready(*_):
                (root / "broker-allowed/sentinel.txt").write_bytes(b"GH1404_ALLOWED_WRITE\n")
                (root / "logs/test-app.stderr").write_text(output + fatal)
                return witness

            exit_observer.wait.side_effect = wait
            exit_observer.close.side_effect = lambda: order.append("close")
            evidence = MagicMock()
            evidence.root = root
            with ExitStack() as stack:
                window = stack.enter_context(patch.object(smoke, "WindowObserver"))
                for obj, name, kwargs in [
                    (smoke, "NativeExitStatus", {"side_effect": enroll}),
                    (smoke, "live_roles", {"return_value": roles}),
                    (smoke, "current_exact_role", {"return_value": True}),
                    (smoke, "request_native_quit", {"side_effect": quit}),
                    (smoke, "wait_roles_gone", {"side_effect": lambda *_: order.append("gone")}),
                    (smoke, "ready_snapshot", {"return_value": {}}),
                    (facts, "wait_ready", {"side_effect": ready}),
                    (facts, "verify_facts", {}),
                ]:
                    stack.enter_context(patch.object(obj, name, **kwargs))
                try:
                    result = facts.launch_facts(evidence, app, Path("/unused"), root, "test", "test")
                finally:
                    window.return_value.close.assert_called_once()
                    if quit_error:
                        self.assertEqual(order, ["enroll", "quit", "close"])
                    elif wait_error:
                        self.assertEqual(order, ["enroll", "quit", "gone", "wait", "close"])
            self.assertEqual(order, ["enroll", "quit", "gone", "wait", "close"])
            return result

    def test_success_records_exact_host_exit_after_pre_quit_registration(self):
        result = self.exercise()
        self.assertEqual(result["host_exit"]["exit_code"], 0)
        self.assertTrue(result["unsignaled_retirement"])

    def test_process_absence_does_not_hide_nonzero_or_signaled_exit(self):
        for status in (1, -9):
            with self.subTest(status=status), self.assertRaisesRegex(RuntimeError, "did not exit successfully"):
                self.exercise(exit_code=status)

    def test_success_status_does_not_hide_fatal_retirement_log(self):
        for fatal in ("KELD-CORE-037: failed native retirement", "KELD-WV-004: event loop error"):
            with self.subTest(fatal=fatal), self.assertRaisesRegex(RuntimeError, "failed native retirement"):
                self.exercise(fatal=fatal)

    def test_missing_kernel_proof_refuses_and_closes_observer(self):
        with self.assertRaisesRegex(RuntimeError, "missing kernel exit proof"):
            self.exercise(wait_error="missing kernel exit proof")

    def test_quit_failure_closes_preinstalled_observer(self):
        with self.assertRaisesRegex(RuntimeError, "Quit failed"):
            self.exercise(quit_error="Quit failed")


if __name__ == "__main__":
    unittest.main()
