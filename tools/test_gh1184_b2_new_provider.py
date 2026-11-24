"""Fail-closed negative controls for the new W6 provider tuple itself."""
from __future__ import annotations

import copy
import json
import unittest

from gh1184_b2_new_provider_verify import (
    QualificationRefused, RECEIPT, SOURCE, STAGE, verify,
)


class PublicSdkNewProviderTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.receipt = json.loads(RECEIPT.read_text(encoding="utf-8-sig"))

    def check_mutant(self, mutate, expected):
        bad = copy.deepcopy(self.receipt)
        mutate(bad)
        with self.assertRaisesRegex(QualificationRefused, expected):
            verify(STAGE, bad)

    def test_exact_canonical_new_provider_fingerprints_match(self):
        matched = verify(STAGE, self.receipt)
        self.assertEqual(matched["source_commit"], SOURCE)
        self.assertEqual(len(matched["providers"]), 3)
        self.assertFalse(matched["independent_framework_grant"])
        self.assertFalse(matched["physical_native_pass"])

    def test_changed_electron_tree_pin_refused(self):
        self.check_mutant(
            lambda r: r["providers"]["electron"].update(installed_tree_fingerprint="0" * 64),
            "electron W6 selected pin mismatch",
        )

    def test_changed_approved_source_commit_refused(self):
        self.check_mutant(lambda r: r.update(source_commit="0" * 40), "wrong reviewed SDK")

    def test_changed_archive_sha_refused(self):
        self.check_mutant(
            lambda r: r["providers"]["kipc"].update(archive_sha256="0" * 64),
            "kipc archive digest mismatch",
        )

    def test_false_production_grant_refused(self):
        self.check_mutant(lambda r: r.update(independent_framework_grant=True), "unapproved framework grant")

    def test_changed_lock_hash_refused(self):
        self.check_mutant(lambda r: r.update(lock_sha256="0" * 64), "package-lock.json SHA differs")

    def test_wrong_stage_path_refused(self):
        with self.assertRaisesRegex(QualificationRefused, "unexpected new W6 stage"):
            verify(STAGE.parent, self.receipt)


if __name__ == "__main__":
    unittest.main()
