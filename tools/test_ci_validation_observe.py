"""Ordinary advisory observation contracts; no native or gate admission claim."""

import copy
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import ci_validation_observe as observe
import ci_validation_plan as planner
from test_ci_validation_execute import write_fixture_receipt


def unit(package, platforms):
    return {"kind": "rust-nextest", "package": package,
            "target": {"kind": "all", "name": "*"}, "platforms": platforms}


class ObservationTests(unittest.TestCase):
    def test_published_ownership_reports_agree(self):
        with tempfile.TemporaryDirectory() as directory:
            destination = Path(directory)
            report = {"advisory_only": True}
            ownership = {"status": "no-positive-contradiction"}
            observe.publish_observation(destination, report, ownership)
            standalone = json.loads((destination / "ownership-observation.json").read_bytes())
            published = json.loads((destination / "observation.json").read_bytes())
            self.assertEqual(standalone, ownership)
            self.assertEqual(published["ownership_observation"], standalone)
            self.assertEqual(report, {"advisory_only": True})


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

    def observe_retained_fixture(self, destination, unavailable=None, *, changed=False):
        identity = {"commit": "a" * 40, "committed_tree": "b" * 40, "dirty": False}
        plan = {"schema": planner.SCHEMA, "mode": "packages", "router_source": "existing-router",
                "result_reuse": "unsupported", "units": [unit("alpha", ["ubuntu-latest"])]}
        root = destination.parent / "checkout"
        root.mkdir()

        def run(_root, selection, **options):
            path = options["output"]
            write_fixture_receipt(path, identity, "alpha")
            if selection == ["--locked", "--workspace"]:
                plan_path = path / "plan.json"
                observe.native.write_json(plan_path, plan)
                receipt_path = path / "receipt.json"
                receipt = json.loads(receipt_path.read_bytes())
                plan_digest = observe.native.digest(plan_path)
                receipt["artifacts"]["plan.json"] = plan_digest
                receipt["invocation"].update(platform={"os": "linux", "architecture": "x86_64"},
                                             comparison_plan={"sha256": plan_digest})
                receipt_path.write_text(json.dumps(receipt), encoding="utf-8")
            return 0

        real_run_packages = observe.run_packages

        def run_packages(*args, **kwargs):
            status, entries = real_run_packages(*args, **kwargs)
            self.assertEqual(status, 0)
            self.assertEqual([entry["package"] for entry in entries], ["alpha"])
            if unavailable is not None:
                artifact = destination / unavailable
                if changed:
                    # Model an ordinary rewrite of a disposable report.
                    with artifact.open("ab") as stream:
                        stream.write(b"\n")
                else:
                    artifact.unlink()
            return status, entries

        with (patch.object(observe.sys, "platform", "linux"),
              patch.object(observe.native, "candidate", return_value=identity),
              patch.object(observe.native, "run", side_effect=run),
              patch.object(observe, "run_packages", side_effect=run_packages)):
            return observe.observe(root, {}, destination)

    def test_retained_evidence_publishes_advisory_report(self):
        with tempfile.TemporaryDirectory() as directory:
            destination = Path(directory).resolve() / "evidence"
            self.assertEqual(self.observe_retained_fixture(destination), 0)
            report = json.loads((destination / "observation.json").read_bytes())
            self.assertTrue(report["advisory_only"])
            self.assertEqual(report["platform"], {"os": "linux", "architecture": "x86_64"})
            self.assertFalse(report["reuse"]["admissible"])
            self.assertEqual(report["counts"]["full_passed"], 1)
            self.assertEqual(report["counts"]["routed_passed"], 1)

    def test_unavailable_retained_evidence_prevents_advisory_report(self):
        for artifact in ("full/receipt.json", "full/junit.xml",
                         "packages/alpha/receipt.json", "packages/alpha/junit.xml"):
            for changed in (False, True):
                with (self.subTest(artifact=artifact, changed=changed),
                      tempfile.TemporaryDirectory() as directory):
                    destination = Path(directory).resolve() / "evidence"
                    try:
                        self.observe_retained_fixture(destination, artifact, changed=changed)
                    except (OSError, ValueError):
                        refused = True
                    else:
                        refused = False
                    self.assertFalse((destination / "observation.json").exists())
                    self.assertTrue(refused, "observer must reject unavailable retained evidence")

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
