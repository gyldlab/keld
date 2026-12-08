"""Ordinary advisory observation contracts; no native or gate admission claim."""

import json
import copy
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

    def test_fresh_full_positive_owner_check_retains_external_reader(self):
        path = "tests/arithmetic.rs"
        inventory = {"rust-suites": {
            "ordinary::arithmetic": {"package-name": "ordinary", "kind": "test",
                                      "binary-name": "arithmetic"},
            "reader::source": {"package-name": "reader", "kind": "test",
                               "binary-name": "source"}}}
        compiler = {"schema": observe.build_inputs.SCHEMA,
                    "reuse": {"admissible": False}, "suites": {
                        key: {"status": "observed", "package": row["package-name"],
                              "kind": row["kind"], "binary_name": row["binary-name"],
                              "direct_inputs": {"status": "observed",
                                                "tracked_inputs": {path: "digest"},
                                                "unavailable_tracked_count": 0}}
                        for key, row in inventory["rust-suites"].items()}}
        units = [{"package": row["package-name"],
                  "target": {"kind": row["kind"], "name": row["binary-name"]}}
                 for row in inventory["rust-suites"].values()]
        complete = observe.observed_owner_check([path], units, inventory, compiler)
        self.assertEqual(complete["status"], "no-positive-contradiction")
        self.assertFalse(complete["complete_transitive_ownership"])
        self.assertFalse(complete["required_check_authority"])
        self.assertEqual(len(complete["observed_matches"]), 2)
        missing = observe.observed_owner_check([path], units[:1], inventory, compiler)
        self.assertEqual(missing["status"], "incomplete")
        self.assertEqual([row["binary_id"] for row in missing["missing_observed_owners"]],
                         ["reader::source"])
        unavailable = copy.deepcopy(compiler)
        unavailable["suites"]["reader::source"]["direct_inputs"]["status"] = "unavailable"
        report = observe.observed_owner_check([path], units, inventory, unavailable)
        self.assertEqual(report["status"], "incomplete")
        self.assertEqual(report["unavailable_suites"], ["reader::source"])
        del unavailable["suites"]["reader::source"]
        with self.assertRaisesRegex(ValueError, "suite membership"):
            observe.observed_owner_check([path], units, inventory, unavailable)
        partial = copy.deepcopy(compiler)
        partial["suites"]["reader::source"]["direct_inputs"]["unavailable_tracked_count"] = 1
        self.assertEqual(observe.observed_owner_check([path], units, inventory, partial)
                         ["unavailable_suites"], ["reader::source"])
        partial_missing = observe.observed_owner_check([path], units[:1], inventory, partial)
        self.assertEqual(partial_missing["status"], "incomplete")
        self.assertEqual(partial_missing["unavailable_suites"], ["reader::source"])
        self.assertEqual([row["binary_id"] for row in partial_missing["missing_observed_owners"]],
                         ["reader::source"])
        self.assertFalse(partial_missing["complete_transitive_ownership"])
        self.assertFalse(partial_missing["required_check_authority"])
        self.assertFalse(partial_missing["reuse"]["admissible"])
        wrong_identity = copy.deepcopy(compiler)
        wrong_identity["suites"]["reader::source"]["binary_name"] = "different"
        with self.assertRaisesRegex(ValueError, "different suite identity"):
            observe.observed_owner_check([path], units, inventory, wrong_identity)


if __name__ == "__main__":
    unittest.main()
