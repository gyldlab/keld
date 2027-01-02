#!/usr/bin/env python3
"""Portable actual-census oracle controls, not native installed acceptance."""
import errno
import signal
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import Mock, patch

import macos_graph_package_security as graph_security
import macos_local_package_security as security


class RefusalScopeTests(unittest.TestCase):
    strict = "KELD-GUARD008: required strict primitive unavailable"
    witness = "[startup-resource-attempts listener=0 child=0 window=0]"

    def test_semantic_mutation_requires_the_exact_boundary(self):
        cases = {
            "wrong-runtime-pin": ("KELD-CORE-036: no-flag host failed during bundled Bun digest — "
                                  "the opened Bun bytes differ from the sealed bunTreeSha256."),
            "bun-not-executable": ("KELD-CORE-036: no-flag host failed during bundled Bun — "
                                   "KELD-PACK-014: Host and Bun must be regular files with exact POSIX mode 0755."),
            "invalid-app-identifier": ("KELD-CORE-036: no-flag host failed during local application id — "
                                       "the authenticated app id is not canonical."),
            "unauthenticated-guardian": ("KELD-CORE-037: supervised Bun guardian failed — "
                                         "KELD-RUNTIME-003: prepared child lifecycle failed during macOS guardian "
                                         "liveness descriptor validation — host-liveness descriptor is not a pipe."),
        }
        for kind, diagnostic in cases.items():
            with self.subTest(kind=kind):
                self.assertEqual(security.refusal_scope(kind, 1, "", diagnostic), "exact_boundary")
                for bad in ("KELD-CORE-001: example", "KELD-CORE-037: malformed arguments",
                            "KELD-CORE-001: other\n" + diagnostic,
                            diagnostic + "\n" + diagnostic,
                            diagnostic.replace(" — ", "\n")):
                    with self.subTest(diagnostic=bad), self.assertRaises(RuntimeError):
                        security.refusal_scope(kind, 1, "", bad)
                with self.assertRaises(RuntimeError):
                    security.refusal_scope(kind, -9, "", diagnostic)

    def test_unsigned_controls_retain_generic_scope(self):
        self.assertEqual(
            security.refusal_scope("modified-resource", 1, "", "KELD-CORE-001: example"),
            "generic_non_success",
        )

    def test_strict_requires_its_existing_boundary_witness(self):
        for diagnostic in ("KELD-CORE-001: example", self.strict):
            with self.subTest(diagnostic=diagnostic), self.assertRaises(RuntimeError):
                security.refusal_scope("strict-rehashed-policy", 1, "", diagnostic)
        self.assertEqual(
            security.refusal_scope("strict-rehashed-policy", 1, "", self.strict + "\n" + self.witness),
            "strict_pre_resource",
        )

    def test_generic_preserves_failure_and_no_main_checks(self):
        for status, stdout, stderr in (
            (0, "", "KELD-CORE-001: example"),
            (1, "", "untyped example"),
            (1, "ipc-echo ok: example", "KELD-CORE-001: example"),
        ):
            with self.subTest(status=status, stdout=stdout, stderr=stderr), self.assertRaises(RuntimeError):
                security.refusal_scope("modified-resource", status, stdout, stderr)


class SignedInventoryTests(unittest.TestCase):
    def test_complete_receipt_refuses_missing_extra_or_changed_payload(self):
        from hashlib import sha256
        with tempfile.TemporaryDirectory() as scratch:
            app = Path(scratch) / "Hello.app"
            app.mkdir(mode=0o755)
            app.chmod(0o755)
            leaf = app / "payload"
            leaf.write_bytes(b"original")
            leaf.chmod(0o644)
            expected = [{"path": ".", "mode": 0o755, "kind": "directory"},
                        {"path": "payload", "mode": 0o644, "kind": "file",
                         "size": 8, "sha256": sha256(b"original").hexdigest()}]
            security.smoke.require_signed_inventory(app, expected)
            for rows in (expected[:1], expected + expected[1:]):
                with self.assertRaises(RuntimeError):
                    security.smoke.require_signed_inventory(app, rows)
            for replacement in (b"modified", b"original"):
                leaf.write_bytes(replacement)
                if replacement == b"original":
                    leaf.chmod(0o600)
                with self.assertRaises(RuntimeError):
                    security.smoke.require_signed_inventory(app, expected)
            leaf.chmod(0o644)
            (app / "extra").write_bytes(b"extra")
            with self.assertRaises(RuntimeError):
                security.smoke.require_signed_inventory(app, expected)


class AcceptedSourceTests(unittest.TestCase):
    def test_relocated_positive_binds_all_files_and_published_receipt(self):
        from hashlib import sha256
        import json
        with tempfile.TemporaryDirectory() as scratch:
            home = Path(scratch).resolve()
            accepted = home / "evidence"
            artifacts = accepted / "artifacts"
            artifacts.mkdir(parents=True)
            root = home / "Applications" / "fixture-install"
            app = root / "relocated" / "Renamed-Installed-Hello.app"
            host, bun = app / "Contents/MacOS/keld-host", app / "Contents/Helpers/bun"
            for leaf in (host, bun):
                leaf.parent.mkdir(parents=True)
                leaf.write_bytes(leaf.name.encode())
            resource = app / "Contents/payload"
            resource.write_bytes(b"qualified")
            built = artifacts / (security.smoke.APP_NAME + ".app")
            dmg = artifacts / (security.smoke.APP_NAME + ".dmg")
            dmg.write_bytes(b"image")
            receipt_path = artifacts / "artifact-receipt.json"
            host_sha, bun_sha = security.smoke.file_hash(host), security.smoke.file_hash(bun)
            receipt = {"schema": 1, "target": "macos-arm64", "artifactClass": "local-adhoc",
                       "application": {"id": "dev.fixture"}, "dmgSha256": security.smoke.file_hash(dmg),
                       "finalHostSha256": host_sha, "finalBunSha256": bun_sha,
                       "inputBun": {"file": {"sha256": bun_sha}},
                       "signedApplicationFiles": security.smoke.signed_inventory(app)}
            receipt_path.write_text(json.dumps(receipt))
            result = {"state": "PASS", "evidence": str(accepted), "installed_root": str(root),
                      "installed_app": str(app), "app": str(built), "receipt": str(receipt_path),
                      "dmg": str(dmg), "application_id": "dev.fixture",
                      "receipt_sha256": sha256(receipt_path.read_bytes()).hexdigest(),
                      "installed_lifecycle_verified": True, "native_quit_accepted": True,
                      "launches": [{"phase": phase, "app": str(path),
                                    "native_quit": {"state": "ACCEPTED"}, "host_exit": {"exit_code": 0},
                                    "ready_echo_before_quit": True, "application_quit_reply": True,
                                    "unsignaled_retirement": True, "signed_inventory_unchanged": True}
                                   for phase, path in (("installed", root / built.name), ("relocated", app))]}
            with patch.object(Path, "home", return_value=home):
                self.assertEqual(security.accepted_source(accepted, result)[0], app)
                with self.assertRaises(RuntimeError):
                    security.accepted_source(accepted, {**result, "installed_app": str(built)})
                resource.write_bytes(b"tampered!")
                with self.assertRaises(RuntimeError):
                    security.accepted_source(accepted, result)
                resource.write_bytes(b"qualified")
                receipt_path.write_text(json.dumps(receipt) + " ")
                with self.assertRaises(RuntimeError):
                    security.accepted_source(accepted, result)


class ExactCensusTests(unittest.TestCase):
    root = Path('/owned/Example.app')
    row = (42, 1, 'original-start', '/owned/Example.app/Contents/Helpers/bun')

    def census(self, executable, probe=None):
        with patch.object(security.smoke, 'process_rows', return_value=[self.row]), \
                patch.object(security.smoke, 'native_process_identity',
                             return_value=(42, 1, 501, 7, 100, executable),
                             side_effect=None if executable else RuntimeError("unknown native identity")), \
                patch.object(security.smoke.os, 'kill', side_effect=probe) as kill:
            result = security.exact_census(self.root)
        return result, kill

    def test_owned_exact_executable_is_retained_without_signal_probe(self):
        result, kill = self.census(str(self.root / 'Contents/Helpers/bun'))
        self.assertEqual(len(result), 1)
        self.assertEqual(result[0]['pid'], 42)
        self.assertEqual(result[0]['executable'], str(self.root / 'Contents/Helpers/bun'))
        self.assertEqual(result[0]['started'], "7.000100")
        kill.assert_not_called()

    def test_known_outside_root_is_not_claimed_owned(self):
        result, kill = self.census('/owned/Example.app-other/Contents/Helpers/bun')
        self.assertEqual(result, [])
        kill.assert_not_called()

    def test_unknown_live_identity_cannot_pass_empty_cleanup(self):
        result, kill = self.census(None)
        self.assertEqual(result[0]['identity'], 'unknown')
        self.assertIsNone(result[0]['executable'])
        with self.assertRaises(RuntimeError):
            security.smoke.require(not result, 'cleanup is unproved')
        kill.assert_called_once_with(42, 0)

    def test_only_proved_esrch_exit_can_remove_unknown_candidate(self):
        result, kill = self.census(None, ProcessLookupError(errno.ESRCH, 'exited'))
        self.assertEqual(result, [])
        kill.assert_called_once_with(42, 0)

    def test_denied_and_failed_probes_preserve_inconclusive_candidate(self):
        for error in (PermissionError(errno.EPERM, 'denied'), OSError(errno.EIO, 'failed')):
            with self.subTest(error=type(error).__name__):
                result, kill = self.census(None, error)
                self.assertEqual(result[0]['identity'], 'unknown')
                kill.assert_called_once_with(42, 0)

    def test_executable_observation_error_is_not_absence(self):
        with patch.object(security.smoke, 'process_rows', return_value=[self.row]), \
                patch.object(security.smoke, 'native_process_identity', side_effect=OSError('unreadable')), \
                patch.object(security.smoke.os, 'kill'):
            result = security.exact_census(self.root)
        self.assertEqual(result[0]['identity'], 'unknown')

    def test_candidate_reparented_during_observation_is_not_empty_cleanup(self):
        with patch.object(security.smoke, 'process_rows', return_value=[self.row]), \
                patch.object(security.smoke, 'native_process_identity',
                             return_value=(42, 2, 501, 7, 100, str(self.root / 'Contents/Helpers/bun'))), \
                patch.object(security.smoke.os, 'kill'):
            self.assertEqual(security.exact_census(self.root)[0]['identity'], 'unknown')

    def test_bundle_words_are_not_runtime_executable_names(self):
        rows = [(43, 1, 'start', '/System/Library/powerd.bundle/powerd'),
                (44, 1, 'start', '/usr/libexec/containermanagerd --bundle-container-mode=proxy')]
        with patch.object(security.smoke, 'process_rows', return_value=rows), \
                patch.object(security.smoke, 'native_process_identity', side_effect=OSError('unreadable')) as identity, \
                patch.object(security.smoke.os, 'kill') as kill:
            self.assertEqual(security.exact_census(self.root), [])
        identity.assert_not_called()
        kill.assert_not_called()

    def test_non_candidate_is_ignored_without_identity_or_signal_probe(self):
        with patch.object(security.smoke, 'process_rows', return_value=[(43, 1, 'start', '/bin/sleep')]), \
                patch.object(security.smoke, 'native_process_identity') as executable, \
                patch.object(security.smoke.os, 'kill') as kill:
            self.assertEqual(security.exact_census(self.root), [])
        executable.assert_not_called()
        kill.assert_not_called()


class GraphRefusalTests(unittest.TestCase):
    def observe(self, expected, text, status, timeout=False, census=None):
        with tempfile.TemporaryDirectory() as root:
            root = Path(root)
            app = root / 'Example [1].app'
            host = Mock()
            host.poll.return_value = None if timeout or expected == graph_security.STARTED else status
            host.wait.return_value = status
            if timeout:
                host.wait.side_effect = [subprocess.TimeoutExpired('host', 40), -9]

            def launch(*args, stdout, **kwargs):
                stdout.write(text.encode())
                stdout.flush()
                return host

            with patch.object(graph_security.subprocess, 'Popen', side_effect=launch), \
                    patch.object(security, 'exact_census', return_value=[],
                                 side_effect=census) as observed, \
                    patch.object(graph_security.time, 'sleep'):
                result = graph_security.start(app, root / 'home', root / 'log', expected)
            observed.assert_called_once_with(app)
            return result, host

    def test_negative_row_requires_natural_ordinary_nonzero_exit(self):
        for status, timeout, passed in ((7, False, True), (0, False, False),
                                        (-9, False, False), (-9, True, False)):
            with self.subTest(status=status, timeout=timeout):
                (text, actual), host = self.observe('graph digest', 'graph digest', status, timeout)
                self.assertIn('graph digest', text)
                self.assertEqual(actual, passed)
                self.assertEqual(host.kill.call_count, int(timeout))
        (text, passed), _ = self.observe('graph digest', 'graph digest\nbound primary', 7)
        self.assertFalse(passed)

    def test_positive_row_allows_controlled_kill_after_start(self):
        (text, passed), host = self.observe(graph_security.STARTED, graph_security.STARTED, -9)
        self.assertTrue(passed)
        self.assertIn(graph_security.STARTED, text)
        host.kill.assert_called_once_with()

    def test_census_error_or_surviving_unknown_role_cannot_pass(self):
        with self.assertRaisesRegex(OSError, 'unreadable census'):
            self.observe('graph digest', 'graph digest', 1, census=OSError('unreadable census'))
        with self.assertRaisesRegex(RuntimeError, 'outlived its Host'):
            self.observe('graph digest', 'graph digest', 1,
                         census=[[{'identity': 'unknown'}]] * 100)


class EmergencyCleanupTests(unittest.TestCase):
    def cleanup(self, row):
        with tempfile.TemporaryDirectory() as temp:
            executable = str(Path(temp) / "Example.app/Contents/Helpers/bun")
            witness = security.smoke.ProcessFact(420, 419, "123.000004", executable, False, 501)
            evidence = Mock(owned_roles=[witness])
            with patch.object(security.smoke, "native_process_identity",
                              return_value=row(executable)), \
                 patch.object(security.smoke, "current_birth_alive", return_value=False), \
                 patch.object(security.smoke.os, "kill") as kill:
                security.smoke.cleanup_verified_roles(evidence, Path(temp))
            return kill

    def test_child_reparented_after_its_parent_died_is_stopped(self):
        kill = self.cleanup(lambda executable: (420, 1, 501, 123, 4, executable))
        kill.assert_called_once_with(420, signal.SIGTERM)

    def test_changed_birth_owner_or_executable_is_never_signalled(self):
        for row in (lambda executable: (420, 1, 501, 123, 5, executable),
                    lambda executable: (420, 1, 502, 123, 4, executable),
                    lambda executable: (420, 1, 501, 123, 4, executable + "-replaced")):
            self.cleanup(row).assert_not_called()


if __name__ == '__main__':
    unittest.main()
