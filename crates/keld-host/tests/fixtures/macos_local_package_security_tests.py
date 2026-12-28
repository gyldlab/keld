#!/usr/bin/env python3
"""Portable actual-census oracle controls, not native installed acceptance."""
import errno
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

    def test_typed_family_alone_is_only_generic(self):
        self.assertEqual(
            security.refusal_scope("wrong-runtime-pin", 1, "", "KELD-CORE-001: example"),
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
                security.refusal_scope("wrong-runtime-pin", status, stdout, stderr)


class ExactCensusTests(unittest.TestCase):
    root = Path('/owned/Example.app')
    row = (42, 1, 'original-start', '/owned/Example.app/Contents/Helpers/bun')

    def census(self, executable, probe=None):
        with patch.object(security.smoke, 'process_rows', return_value=[self.row]), \
                patch.object(security.smoke, 'executable_of', return_value=executable), \
                patch.object(security.smoke.os, 'kill', side_effect=probe) as kill:
            result = security.exact_census(self.root)
        return result, kill

    def test_owned_exact_executable_is_retained_without_signal_probe(self):
        result, kill = self.census(str(self.root / 'Contents/Helpers/bun'))
        self.assertEqual(len(result), 1)
        self.assertEqual(result[0]['pid'], 42)
        self.assertEqual(result[0]['executable'], str(self.root / 'Contents/Helpers/bun'))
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
                patch.object(security.smoke, 'executable_of', side_effect=OSError('unreadable')), \
                patch.object(security.smoke.os, 'kill'):
            result = security.exact_census(self.root)
        self.assertEqual(result[0]['identity'], 'unknown')

    def test_non_candidate_is_ignored_without_identity_or_signal_probe(self):
        with patch.object(security.smoke, 'process_rows', return_value=[(43, 1, 'start', '/bin/sleep')]), \
                patch.object(security.smoke, 'executable_of') as executable, \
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


if __name__ == '__main__':
    unittest.main()
