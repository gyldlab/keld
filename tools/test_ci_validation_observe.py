"""Ordinary advisory observation contracts; no native or gate admission claim."""

import json
import unittest

import ci_validation_observe as observe
import ci_validation_plan as planner


def unit(package, platforms):
    return {"kind": "rust-nextest", "package": package,
            "target": {"kind": "all", "name": "*"}, "platforms": platforms}


class ObservationTests(unittest.TestCase):
    def test_package_plan_selects_existing_platform_units(self):
        plan = {"schema": planner.SCHEMA, "mode": "packages", "router_source": "existing-router",
                "result_reuse": "unsupported", "units": [
                    unit("alpha", ["ubuntu-latest", "macos-latest"]),
                    unit("beta", ["windows-latest"]),
                    unit("gamma", ["ubuntu-latest", "windows-latest"])]}
        self.assertEqual(observe.routed_packages(plan, "ubuntu-latest"), ["alpha", "gamma"])
        self.assertEqual(observe.routed_packages(plan, "macos-latest"), ["alpha"])
        self.assertEqual(observe.routed_packages(plan, "windows-latest"), ["beta", "gamma"])
        with self.assertRaisesRegex(ValueError, "existing package route"):
            observe.routed_packages(dict(plan, mode="reviewed-targets"), "ubuntu-latest")
        with self.assertRaisesRegex(ValueError, "duplicate"):
            observe.routed_packages(dict(plan, units=plan["units"] + [plan["units"][0]]),
                                    "ubuntu-latest")

    @staticmethod
    def inventory(case_name="arithmetic", *, filtered=False):
        return json.dumps({"rust-build-meta": {}, "test-count": 2, "rust-suites": {
            "ordinary": {"binary-id": "ordinary", "binary-name": "ordinary",
                         "package-name": "ordinary", "kind": "lib", "status": "listed",
                         "testcases": {
                             case_name: {"kind": "test", "ignored": False, "filter-match":
                                         {"status": "mismatch", "reason": "expression"} if filtered
                                         else {"status": "matches"}},
                             "later": {"kind": "test", "ignored": True,
                                       "filter-match": {"status": "mismatch", "reason": "ignored"}}}}
        }}).encode()

    def test_exact_inventory_identities_and_ignored_cases(self):
        self.assertEqual(observe.package_inventory(self.inventory()), {
            "ordinary": {"suites": {("ordinary", "lib", "ordinary")},
                         "selected": {("ordinary", "arithmetic")},
                         "ignored": {("ordinary", "later")}}})
        self.assertNotEqual(observe.package_inventory(self.inventory("another")),
                            observe.package_inventory(self.inventory()))

    def test_filtered_inventory_has_no_package_comparison(self):
        with self.assertRaisesRegex(ValueError, "unfiltered ordinary inventories"):
            observe.package_inventory(self.inventory(filtered=True))


if __name__ == "__main__":
    unittest.main()
