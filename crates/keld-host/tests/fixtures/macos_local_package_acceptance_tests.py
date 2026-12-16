#!/usr/bin/env python3
"""Ordinary positive package verification tests; no application launch."""
import copy
import pathlib
import tempfile
import unittest

import macos_local_package_acceptance as smoke


class SignedInventoryTests(unittest.TestCase):
    def setUp(self):
        self.scratch = tempfile.TemporaryDirectory()
        self.addCleanup(self.scratch.cleanup)
        self.root = pathlib.Path(self.scratch.name) / "example.app"
        self.root.mkdir()
        self.resource = self.root / "resource.txt"
        self.resource.write_bytes(b"ordinary resource")
        self.inventory = smoke.signed_inventory(self.root)

    def test_complete_inventory_matches_independent_receipt_order(self):
        self.assertEqual(smoke.require_signed_inventory(self.root, list(reversed(self.inventory))),
                         self.inventory)
        self.assertEqual({row["path"] for row in self.inventory}, {".", "resource.txt"})

    def test_missing_or_incomplete_inventory_is_not_evidence(self):
        for expected in (None, [], self.inventory[:-1]):
            with self.subTest(expected=expected):
                with self.assertRaises(RuntimeError):
                    smoke.require_signed_inventory(self.root, expected)

    def test_inventory_digest_and_mode_are_required(self):
        for field, value in (("sha256", "0" * 64), ("mode", 0o600)):
            expected = copy.deepcopy(self.inventory)
            resource = next(row for row in expected if row["path"] == "resource.txt")
            resource[field] = value if value != resource[field] else 0o644
            with self.subTest(field=field):
                with self.assertRaisesRegex(RuntimeError, "complete signed application inventory differs"):
                    smoke.require_signed_inventory(self.root, expected)


if __name__ == "__main__":
    unittest.main()
