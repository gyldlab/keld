"""Ordinary fresh partition coverage contracts."""

import copy
import unittest

import ci_validation_partitions as batch


def group(selected, filtered=(), ignored=("later",)):
    def rows(names):
        return [{"binary_id": "fixture", "test_name": name} for name in names]
    return {"selected": rows(selected), "filtered": rows(filtered),
            "ignored": [dict(row, reason="ignored") for row in rows(ignored)],
            "suite_ids": ["fixture"], "undiscovered_suites": [],
            "discovered_count": len(selected) + len(filtered) + len(ignored)}


class PartitionTests(unittest.TestCase):
    def test_disjoint_complete_projection(self):
        full = group(("a", "b", "c"))
        seen = batch.validate_partition(full, group(("a",), ("b", "c")), set())
        seen |= batch.validate_partition(full, group(("b", "c"), ("a",)), seen)
        self.assertEqual(seen, batch.identities(full["selected"]))

    def test_incomplete_or_empty_slice_is_not_a_completed_projection(self):
        full = group(("a", "b", "c"))
        for part in (group((), ("a", "b", "c")),
                     group(("a",), ("b", "different")),
                     group(("a",), ("b", "c"), ("wrong-ignored",))):
            with self.subTest(part=part), self.assertRaises(ValueError):
                batch.validate_partition(full, part, set())
        with self.assertRaises(ValueError):
            batch.validate_partition(full, group(("a",), ("b", "c")), {("fixture", "a")})

    def test_binary_membership_must_remain_complete(self):
        full = group(("a", "b"))
        part = group(("a",), ("b",))
        for changed in ("suite_ids", "undiscovered_suites"):
            other = copy.deepcopy(part)
            other[changed].append("other")
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                batch.validate_partition(full, other, set())


if __name__ == "__main__":
    unittest.main()
