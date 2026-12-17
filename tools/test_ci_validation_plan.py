"""Real-Git controls for candidate binding and reviewed target selection.

The fixture's explicit module and reader owners supply the expected target set.
Cargo JSON is a controlled external dependency, as in ci_changes_test.sh; these
tests do not claim native execution or establish Keld's ownership review.
"""

import copy
import errno
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

import ci_validation_plan as plan


LEAF = "crates/owner/src/tests/leaf.rs"
GUARD = "crates/owner/src/lib.rs"
GUARD_DIR = "crates/owner"
READER = "crates/reader/tests/source_scan.rs"


class PlanTests(unittest.TestCase):
    fixture_seed = None

    @staticmethod
    def fixture_environment():
        clean = {name: value for name, value in os.environ.items()
                 if not name.upper().startswith("GIT_")}
        clean.update({"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"})
        return clean

    @classmethod
    def setUpClass(cls):
        temporary = tempfile.TemporaryDirectory(prefix="keld-plan-seed-")
        cls.addClassCleanup(temporary.cleanup)
        seed = cls()
        seed.root = Path(temporary.name).resolve()
        with mock.patch.dict(os.environ, cls.fixture_environment(), clear=True):
            seed.prepare_repository()
        cls.fixture_seed = seed
        cls.addClassCleanup(setattr, cls, "fixture_seed", None)

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="keld-plan-test-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name).resolve()
        # Isolate all Git subprocesses, including those in the planner,
        # from calling hooks, configuration and repository-local variables.
        environment = mock.patch.dict(os.environ, self.fixture_environment(), clear=True)
        environment.start()
        self.addCleanup(environment.stop)
        seed = self.fixture_seed
        if seed is None:
            # Direct TestCase.run() callers still exercise real initialization.
            self.prepare_repository()
        else:
            shutil.copytree(seed.root, self.root, dirs_exist_ok=True)
            self.contract = copy.deepcopy(seed.contract)
            self.base = seed.base
        self.metadata = {"workspace_root": str(self.root), "workspace_members": [],
                         "packages": [], "resolve": {"nodes": []}}
        for name, kind, target, source in [
            ("keld-owner", "lib", "keld_owner", GUARD),
            ("keld-reader", "test", "source_scan", READER),
            ("keld-consumer", "lib", "keld_consumer", "crates/consumer/src/lib.rs"),
        ]:
            self.metadata["workspace_members"].append(name)
            self.metadata["packages"].append({"name": name, "id": name,
                "manifest_path": str(self.root / "crates" / name.removeprefix("keld-") / "Cargo.toml"),
                "targets": [{"name": target, "kind": [kind], "src_path": str(self.root / source), "test": True}]})
            self.metadata["resolve"]["nodes"].append({"id": name, "deps": []})
        self.router = {"rust": "true", "check_os": json.dumps(list(plan.PLATFORMS)),
                       "packages": "keld-consumer keld-owner keld-reader",
                       "ubuntu_packages": "keld-consumer keld-owner keld-reader",
                       "gui": "true", "msrv": "true", "codeql_rust": "true",
                       "local_contract": "v1", "local_default": "true"}

    def prepare_repository(self):
        self.git("init", "-q", "--object-format=sha1")
        self.git("config", "maintenance.auto", "false")
        self.git("config", "commit.gpgsign", "false")
        self.git("config", "user.name", "CI plan fixture")
        self.git("config", "user.email", "ci-plan@example.invalid")
        sources = {
            "README.md": "Fixture prose.\n",
            "Cargo.toml": "[workspace]\nmembers = []\n",
            "crates/owner/Cargo.toml": '[package]\nname = "keld-owner"\nversion = "0.1.0"\n',
            "crates/reader/Cargo.toml": '[package]\nname = "keld-reader"\nversion = "0.1.0"\n',
            "crates/consumer/Cargo.toml": '[package]\nname = "keld-consumer"\nversion = "0.1.0"\n',
            GUARD: "#[cfg(all(test, windows))]\nmod tests { mod leaf; }\n",
            LEAF: "#[test]\nfn owned_case() { assert_eq!(2 + 2, 4); }\n",
            READER: "#[test]\nfn source_scan() { /* reads owner source bytes */ }\n",
            "crates/consumer/src/lib.rs": "pub fn unrelated_consumer() {}\n",
        }
        for path, text in sources.items():
            self.write(path, text)
        guard_tree = {
            GUARD_DIR: ("040000", "tree", ""),
            "crates/owner/Cargo.toml": (
                "100644", "blob", self.git("hash-object", "crates/owner/Cargo.toml")),
            GUARD: ("100644", "blob", self.git("hash-object", GUARD)),
            LEAF: ("100644", "blob", self.git("hash-object", LEAF)),
        }
        guard_inventory_sha256 = plan.guard_inventory_digest(
            guard_tree, [GUARD_DIR, ".cargo"], [LEAF, "tools/ci-inputs.json"])
        self.contract = {
            "schema": "keld.ci-inputs/v2",
            "known_inputs": ["README.md", "Cargo.toml", "crates/*", "tools/*"],
            "reader_sets": {"rust-readers": {"patterns": [READER]}},
            "rust_source_census": {"patterns": ["crates/*"]},
            "consumers": [{"owner": "Fixture raw-source reader", "reader_set": "rust-readers",
                           "inputs": ["crates/*", "Cargo.toml"],
                           "outputs": ["input_rust", "input_registry", "local_test"]}],
            "rust_test_inputs": {
                "schema": plan.TEST_INPUT_SCHEMA,
                "families": [{"id": "owned-test-module", "paths": [LEAF],
                              "guards": [GUARD_DIR, ".cargo"],
                              "guard_inventory_sha256": guard_inventory_sha256,
                              "dependency_packages": ["keld-owner"],
                              "owners": [{**self.unit("keld-owner", "lib", "keld_owner",
                                                     ["windows-latest"]),
                                          "test_cases": {"windows-latest": ["tests::leaf::owned_case"]},
                                          "target_ignored_test_cases": {"windows-latest": []},
                                          "target_inventory": {
                                              "schema": plan.TARGET_INVENTORY_SCHEMA,
                                              "nextest_version": plan.TARGET_INVENTORY_NEXTTEST_VERSION,
                                              "profile": plan.TARGET_INVENTORY_PROFILE,
                                              "platforms": {"windows-latest": {
                                                  "case_count": 1, "sha256": "a" * 64}}}}],
                              "ownership": {"status": "reviewed", "evidence": "Fixture's explicit module owner"}}],
                "reader_units": {"input_registry": {
                    "units": [{**self.unit("keld-reader", "test", "source_scan", list(plan.PLATFORMS)),
                               "required_test_cases": {
                                   platform: ["source_scan"] for platform in plan.PLATFORMS},
                               "target_ignored_test_cases": {platform: [] for platform in plan.PLATFORMS},
                               "target_inventory": {"schema": plan.TARGET_INVENTORY_SCHEMA,
                                   "nextest_version": plan.TARGET_INVENTORY_NEXTTEST_VERSION,
                                   "profile": plan.TARGET_INVENTORY_PROFILE,
                                   "platforms": {platform: {"case_count": 1, "sha256": "b" * 64}
                                                 for platform in plan.PLATFORMS}}}],
                    "ownership": {"status": "reviewed", "evidence": "Fixture's only raw reader"}}},
            },
        }
        self.write_contract()
        self.base = self.commit("base")

    def test_fixture_copies_keep_git_and_contract_state_independent(self):
        other = type(self)(self._testMethodName)
        self.addCleanup(other.doCleanups)
        other.setUp()
        self.assertEqual(self.git("status", "--porcelain"), "")
        self.assertEqual(other.git("status", "--porcelain"), "")
        self.assertEqual(self.base, other.base)
        self.assertNotEqual(self.metadata["workspace_root"], other.metadata["workspace_root"])
        original = copy.deepcopy(other.contract)
        self.contract["known_inputs"].append("independent.txt")
        self.write_contract()
        self.write("README.md", "Independent fixture edit.\n")
        self.assertNotEqual(self.commit("private edit"), self.base)
        self.assertEqual(other.git("rev-parse", "HEAD"), other.base)
        self.assertEqual(other.git("status", "--porcelain"), "")
        self.assertEqual(other.contract, original)
        self.assertEqual(self.fixture_seed.contract, original)
        self.assertEqual(self.fixture_seed.git("rev-parse", "HEAD"), other.base)

    @staticmethod
    def unit(package, kind, name, platforms):
        return {"package": package, "target": {"kind": kind, "name": name}, "platforms": platforms}

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root, stderr=subprocess.PIPE).decode().strip()

    def write(self, path, text):
        target = self.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text, encoding="utf-8")

    def write_contract(self):
        self.write("tools/ci-inputs.json", json.dumps(self.contract, sort_keys=True) + "\n")

    def commit(self, message):
        self.git("add", "-A")
        self.git("commit", "-qm", message)
        return self.git("rev-parse", "HEAD")

    def contract_base(self):
        self.write_contract()
        self.base = self.commit("reviewed fixture contract")

    def edit_leaf(self):
        self.write(LEAF, "#[test]\nfn owned_case() { assert_eq!(3 + 3, 6); }\n")
        return self.commit("changed test input")

    def build(self, tested=None, **kwargs):
        return plan.build_plan(self.root, _router=self.router, base=self.base,
                               tested=tested or self.git("rev-parse", "HEAD"), event="push",
                               _metadata=self.metadata, **kwargs)

    def reasons(self, result):
        return " ".join(result["precision"]["reasons"])

    def test_whole_file_selects_owner_and_raw_reader_without_reverse_consumer(self):
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "reviewed-targets")
        actual = {(u["package"], u["target"]["kind"], u["target"]["name"]): set(u["platforms"])
                  for u in result["units"]}
        self.assertEqual(actual, {
            ("keld-owner", "lib", "keld_owner"): {"windows-latest"},
            ("keld-reader", "test", "source_scan"): set(plan.PLATFORMS),
        })
        owner = next(unit for unit in result["units"] if unit["package"] == "keld-owner")
        self.assertEqual(owner["test_cases"], {"windows-latest": ["tests::leaf::owned_case"]})
        reader = next(unit for unit in result["units"] if unit["package"] == "keld-reader")
        self.assertEqual(reader["required_test_cases"], {
            platform: ["source_scan"] for platform in plan.PLATFORMS})
        self.assertEqual(owner["ignored_test_cases"], {"windows-latest": []})
        self.assertEqual(owner["target_inventory"]["platforms"]["windows-latest"]["case_count"], 1)
        self.assertEqual(result["preserved_router"], self.router)
        self.assertEqual(result["result_reuse"], "unsupported")
        fallback = plan.conservative_plan(result)
        self.assertEqual(fallback["mode"], "packages")
        self.assertEqual({u["package"] for u in fallback["units"]},
                         {"keld-consumer", "keld-owner", "keld-reader"})

    def test_committed_registry_loader_reads_exact_revision(self):
        import ci_inputs

        original = copy.deepcopy(self.contract)
        self.contract["rust_test_inputs"]["families"][0]["ownership"]["evidence"] = "Updated review description"
        self.write_contract()
        latest = self.commit("ordinary registry description update")
        self.assertEqual(ci_inputs.load(self.root, revision=self.base), original)
        self.assertEqual(ci_inputs.load(self.root, revision=latest), self.contract)
        self.assertEqual(ci_inputs.load(self.root), self.contract)

    def test_planner_classifications_use_the_tested_registry_revision(self):
        import ci_inputs

        tested = self.edit_leaf()
        with (mock.patch.object(ci_inputs, "load", wraps=ci_inputs.load) as load,
              mock.patch.object(plan, "_tree", wraps=plan._tree) as tree):
            result = self.build(tested)
        self.assertEqual(result["candidate"]["tested_commit"], tested)
        self.assertEqual(result["result_reuse"], "unsupported")
        self.assertEqual([call.kwargs["revision"] for call in load.call_args_list], [tested])
        self.assertCountEqual([call.args[1] for call in tree.call_args_list], [self.base, tested])

    def test_changed_ownership_contract_cannot_supply_new_precision(self):
        self.edit_leaf()
        self.contract["rust_test_inputs"]["families"][0]["ownership"]["evidence"] = "Edited review text"
        self.write_contract()
        result = self.build(self.commit("changed ownership contract"))
        self.assertEqual(result["mode"], "packages")
        self.assertIn("test-input-contract-changed-or-unavailable", self.reasons(result))

    def test_unrelated_document_preserves_non_rust_router_obligations(self):
        self.edit_leaf()
        self.write("README.md", "Additional unrelated prose.\n")
        self.router["docs"] = "true"
        result = self.build(self.commit("docs"))
        self.assertEqual(result["mode"], "reviewed-targets")
        self.assertEqual(result["preserved_router"]["docs"], "true")

    def assert_unqualified_input_category_keeps_package_fallback(self, output):
        # An additional input category is not part of the reviewed Rust
        # target contract, even if the changed path has a reviewed owner.
        self.contract["consumers"].append({
            "owner": "Additional input consumer",
            "reader_set": "rust-readers",
            "inputs": [LEAF],
            "outputs": [output],
        })
        self.contract_base()
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertIn("unmapped-input-output:" + output, self.reasons(result))
        self.assertEqual(result["preserved_router"], self.router)

    def test_mermaid_input_on_owned_path_keeps_package_fallback(self):
        self.assert_unqualified_input_category_keeps_package_fallback("input_mermaid")

    def test_hygiene_input_on_owned_path_keeps_package_fallback(self):
        self.assert_unqualified_input_category_keeps_package_fallback("input_hygiene")

    def test_uncovered_reader_only_input_keeps_package_fallback(self):
        self.contract["consumers"].append({
            "owner": "Additional registry reader",
            "reader_set": "rust-readers",
            "inputs": ["README.md"],
            "outputs": ["input_registry"],
        })
        self.contract_base()
        self.edit_leaf()
        self.write("README.md", "Changed reader input.\n")
        result = self.build(self.commit("uncovered registry input"))
        self.assertEqual(result["mode"], "packages")
        self.assertIn("uncovered-rust-or-shared-input", self.reasons(result))
        self.assertEqual(result["preserved_router"], self.router)

    def test_mixed_production_input_keeps_package_fallback(self):
        self.edit_leaf()
        self.write("crates/consumer/src/lib.rs", "pub fn changed_production() {}\n")
        result = self.build(self.commit("production change"))
        self.assertEqual(result["mode"], "packages")
        self.assertIn("uncovered-rust-or-shared-input", self.reasons(result))
        self.assertEqual({u["package"] for u in result["units"]},
                         {"keld-consumer", "keld-owner", "keld-reader"})

    def test_mixed_file_has_no_filename_based_exemption(self):
        self.write(GUARD, "pub fn production() {}\n#[cfg(test)] mod tests { mod leaf; }\n")
        result = self.build(self.commit("mixed file"))
        self.assertEqual(result["mode"], "packages")
        self.assertIn("guard-inventory-changed-or-unavailable:owned-test-module",
                      self.reasons(result))

    def test_removed_test_guard_prevents_narrowing(self):
        self.edit_leaf()
        self.write(GUARD, "mod tests { mod leaf; }\n")
        result = self.build(self.commit("remove cfg"))
        self.assertEqual(result["mode"], "packages")
        self.assertIn("guard-input-changed:owned-test-module", self.reasons(result))

    def test_shared_guard_checks_only_the_selected_family_for_a_leaf_only_edit(self):
        sibling = "crates/owner/src/tests/sibling.rs"
        self.write(sibling, "#[test] fn sibling() {}\n")
        tree = plan._tree(self.root, self.commit("second test module"))
        families = self.contract["rust_test_inputs"]["families"]
        second = copy.deepcopy(families[0])
        second.update(id="sibling-module", paths=[sibling])
        second["owners"][0]["test_cases"]["windows-latest"] = ["tests::sibling::sibling"]
        families.append(second)
        for family in families:
            family["guard_inventory_sha256"] = plan.guard_inventory_digest(
                tree, family["guards"], [*family["paths"], "tools/ci-inputs.json"])
        self.contract_base()
        leaf = self.edit_leaf()
        result = self.build(leaf)
        self.assertEqual(result["mode"], "reviewed-targets", self.reasons(result))
        self.assertEqual({unit["package"] for unit in result["units"]}, {"keld-owner", "keld-reader"})
        self.assertEqual(result["precision"]["matched_contracts"], ["owned-test-module"])
        owners = [unit for unit in result["units"] if unit["package"] == "keld-owner"]
        self.assertEqual(len(owners), 1)
        self.assertEqual(owners[0]["test_cases"], {"windows-latest": ["tests::leaf::owned_case"]})

        # A later edit of the sibling still sees the earlier leaf drift.
        original_base = self.base
        self.base = leaf
        self.write(sibling, "#[test] fn sibling() { assert_eq!(1 + 1, 2); }\n")
        result = self.build(self.commit("edit sibling with stale guard"))
        self.assertEqual(result["mode"], "packages")
        self.assertIn("guard-inventory-changed-or-unavailable:sibling-module", self.reasons(result))

        # Editing both together cannot exempt one family from the other's pin.
        self.base = original_base
        combined = self.build()
        self.assertEqual(combined["mode"], "packages")
        for name in ("owned-test-module", "sibling-module"):
            self.assertIn("guard-input-changed:" + name, self.reasons(combined))

    def test_refreshed_guard_only_narrows_a_later_leaf_edit(self):
        self.write(GUARD, "#[cfg(all(test, windows))]\nmod tests { mod leaf; }\npub fn new_caller() {}\n")
        stale = self.commit("change a guarded input")
        family = self.contract["rust_test_inputs"]["families"][0]
        family["guard_inventory_sha256"] = plan.guard_inventory_digest(
            plan._tree(self.root, stale), family["guards"], [*family["paths"], "tools/ci-inputs.json"])
        self.write_contract()
        refreshed = self.commit("review the new guard inventory")
        self.base = stale
        self.assertEqual(self.build(refreshed)["mode"], "packages")
        leaf = self.edit_leaf()
        mixed = self.build(leaf)
        self.assertEqual(mixed["mode"], "packages")
        self.assertIn("test-input-contract-changed-or-unavailable", self.reasons(mixed))

        self.base = refreshed
        result = self.build(leaf)
        self.assertEqual(result["mode"], "reviewed-targets", self.reasons(result))
        self.assertCountEqual([unit["target"]["name"] for unit in result["units"]],
                              ["keld_owner", "source_scan"])
        self.assertEqual(result["result_reuse"], "unsupported")

    def test_guard_only_change_invalidates_the_family_without_a_family_path_change(self):
        self.write(GUARD, "#[cfg(all(test, windows))]\nmod tests { mod leaf; }\npub fn new_caller() {}\n")
        result = self.build(self.commit("guard-only change"))
        self.assertEqual(result["mode"], "packages")
        self.assertIn("guard-input-changed:owned-test-module", self.reasons(result))
        self.assertIn("guard-inventory-changed-or-unavailable:owned-test-module", self.reasons(result))

    def test_new_workspace_dependency_changes_the_pinned_closure_and_requires_its_root_guard(self):
        self.write("crates/extra/Cargo.toml",
                   '[package]\nname = "keld-extra"\nversion = "0.1.0"\n')
        self.metadata["workspace_members"].append("keld-extra")
        self.metadata["packages"].append({
            "name": "keld-extra", "id": "keld-extra",
            "manifest_path": str(self.root / "crates/extra/Cargo.toml"),
            "targets": [],
        })
        self.metadata["resolve"]["nodes"].append({"id": "keld-extra", "deps": []})
        owner_node = next(row for row in self.metadata["resolve"]["nodes"]
                          if row["id"] == "keld-owner")
        owner_node["deps"].append({"pkg": "keld-extra"})
        for key in ("packages", "ubuntu_packages"):
            self.router[key] += " keld-extra"
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertIn("workspace-dependency-closure-changed:owned-test-module", self.reasons(result))
        self.assertIn("dependency-root-guard-missing:owned-test-module:keld-extra", self.reasons(result))

    def test_registry_dependency_does_not_hide_a_local_dependency(self):
        self.write("crates/extra/Cargo.toml",
                   '[package]\nname = "keld-extra"\nversion = "0.1.0"\n')
        registry_id = "registry-dependency"
        self.metadata["packages"].extend([
            {"name": "registry-dependency", "id": registry_id,
             "manifest_path": str(self.root.parent / "registry-dependency/Cargo.toml"),
             "source": "registry+https://example.invalid/index"},
            {"name": "keld-extra", "id": "keld-extra",
             "manifest_path": str(self.root / "crates/extra/Cargo.toml"), "source": None},
        ])
        self.metadata["resolve"]["nodes"].extend([
            {"id": registry_id, "deps": [{"pkg": "keld-extra"}]},
            {"id": "keld-extra", "deps": []},
        ])
        owner_node = next(row for row in self.metadata["resolve"]["nodes"]
                          if row["id"] == "keld-owner")
        owner_node["deps"].append({"pkg": registry_id})
        self.assertEqual(plan.workspace_dependency_closure(self.root, self.metadata, "keld-owner"),
                         ["keld-extra", "keld-owner"])
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertIn("workspace-dependency-closure-changed:owned-test-module", self.reasons(result))

    def test_checkout_external_path_dependency_fails_closed(self):
        external_id = "path+file:///tmp/keld-external#keld-external@0.1.0"
        self.metadata["packages"].append({
            "name": "keld-external", "id": external_id,
            "manifest_path": "/tmp/keld-external/Cargo.toml", "source": None,
            "targets": [],
        })
        self.metadata["resolve"]["nodes"].append({"id": external_id, "deps": []})
        owner_node = next(row for row in self.metadata["resolve"]["nodes"]
                          if row["id"] == "keld-owner")
        owner_node["deps"].append({"pkg": external_id})
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertIn("workspace-dependency-closure-unavailable:owned-test-module", self.reasons(result))

    def test_guard_change_merged_before_family_change_still_requires_re_review(self):
        self.write(GUARD, "#[cfg(all(test, windows))]\nmod tests { mod leaf; }\npub fn merged_caller() {}\n")
        self.base = self.commit("previously merged guard change")
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertIn("guard-inventory-changed-or-unavailable:owned-test-module", self.reasons(result))

    def test_new_guard_descendant_merged_before_family_change_still_requires_re_review(self):
        self.write("crates/owner/src/new_reader.rs", "pub fn new_reader() {}\n")
        self.base = self.commit("previously merged new caller-capable source")
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertIn("guard-inventory-changed-or-unavailable:owned-test-module", self.reasons(result))

    def test_previously_missing_guard_root_creation_invalidates_later_family_change(self):
        self.write(".cargo/config.toml", "[build]\njobs = 1\n")
        self.base = self.commit("previously merged Cargo config root")
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertIn("guard-inventory-changed-or-unavailable:owned-test-module", self.reasons(result))

    def test_unknown_additional_consumer_keeps_fallback(self):
        self.contract["rust_package_inputs"] = {"keld-consumer": [LEAF]}
        self.contract_base()
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertIn("unresolved-reader-output:input_package_keld-consumer", self.reasons(result))

    def test_reader_source_drift_prevents_narrowing(self):
        self.edit_leaf()
        self.write(READER, "#[test]\nfn new_reader_semantics() {}\n")
        result = self.build(self.commit("reader changed"))
        self.assertEqual(result["mode"], "packages")
        self.assertIn("reader-source-drift", self.reasons(result))

    def test_raw_reader_cannot_disappear_from_the_plan(self):
        self.contract["rust_test_inputs"]["reader_units"] = {}
        self.contract_base()
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertIn("unresolved-reader-output:input_registry", self.reasons(result))

    def test_ignored_reader_input_prevents_narrowing(self):
        self.write(".gitignore", "crates/owner/src/generated.rs\n")
        self.base = self.commit("ignored reader-input fixture")
        head = self.edit_leaf()
        self.write("crates/owner/src/generated.rs", "untracked generated reader input\n")
        result = self.build(head)
        self.assertEqual(result["mode"], "packages")
        self.assertIn("existing-consumer-fallback", self.reasons(result))

    def test_new_file_never_inherits_review_from_its_path(self):
        (self.root / LEAF).unlink()
        self.base = self.commit("base without leaf")
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertIn("test-input-membership-or-kind", self.reasons(result))

    def test_deleted_reviewed_family_file_is_a_hard_refusal(self):
        (self.root / LEAF).unlink()
        with self.assertRaisesRegex(ValueError, "reviewed family source was deleted"):
            self.build(self.commit("delete leaf"))

    def test_candidate_ownership_edits_cannot_change_deletion_disposition(self):
        family = self.contract["rust_test_inputs"]["families"][0]
        family["ownership"]["status"] = "unresolved"
        self.contract_base()
        (self.root / LEAF).unlink()
        family["ownership"]["status"] = "reviewed"
        self.write_contract()
        result = self.build(self.commit("candidate reviews and deletes unresolved source"))
        self.assertEqual(result["mode"], "packages")
        self.assertIn("test-input-contract-changed-or-unavailable", self.reasons(result))

    def test_candidate_ownership_downgrade_cannot_hide_base_reviewed_deletion(self):
        family = self.contract["rust_test_inputs"]["families"][0]
        family["ownership"]["status"] = "unresolved"
        self.write_contract()
        (self.root / LEAF).unlink()
        with self.assertRaisesRegex(ValueError, "reviewed family source was deleted"):
            self.build(self.commit("candidate downgrades and deletes reviewed source"))

    def test_removed_candidate_family_cannot_hide_base_reviewed_deletion(self):
        del self.contract["rust_test_inputs"]
        self.write_contract()
        (self.root / LEAF).unlink()
        with self.assertRaisesRegex(ValueError, "reviewed family source was deleted"):
            self.build(self.commit("candidate removes registry extension and reviewed source"))

    def test_symlinked_reviewed_family_file_is_a_hard_refusal(self):
        (self.root / LEAF).unlink()
        try:
            (self.root / LEAF).symlink_to("../lib.rs")
        except OSError as error:
            self.skipTest("native symlink creation unavailable: " + str(error))
        with self.assertRaisesRegex(ValueError, "reviewed family source was deleted"):
            self.build(self.commit("symlink leaf"))

    def test_unresolved_family_ownership_is_diagnostic_only(self):
        self.contract["rust_test_inputs"]["families"][0]["ownership"]["status"] = "unresolved"
        self.contract_base()
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertTrue(result["precision"]["units"])
        self.assertIn("unresolved-owners:owned-test-module", self.reasons(result))

    def test_unresolved_reader_ownership_is_diagnostic_only(self):
        self.contract["rust_test_inputs"]["reader_units"]["input_registry"]["ownership"]["status"] = "unresolved"
        self.contract_base()
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertIn("unresolved-reader-owners:input_registry", self.reasons(result))

    def test_overlapping_unresolved_inventory_conflict_keeps_package_fallback(self):
        family = self.contract["rust_test_inputs"]["families"][0]
        reader = self.contract["rust_test_inputs"]["reader_units"]["input_registry"]
        owner = family["owners"][0]
        reader["units"] = [{**self.unit("keld-owner", "lib", "keld_owner", ["windows-latest"]),
                            "required_test_cases": {"windows-latest": ["reader_case"]},
                            "target_ignored_test_cases": {"windows-latest": []},
                            "target_inventory": copy.deepcopy(owner["target_inventory"])}]
        reader["units"][0]["target_inventory"]["platforms"]["windows-latest"]["sha256"] = "b" * 64
        for unresolved in ("reader", "family", None):
            with self.subTest(unresolved=unresolved):
                family["ownership"]["status"] = "unresolved" if unresolved == "family" else "reviewed"
                reader["ownership"]["status"] = "unresolved" if unresolved == "reader" else "reviewed"
                self.write(LEAF, "#[test]\nfn owned_case() { assert_eq!(2 + 2, 4); }\n")
                self.contract_base()
                tested = self.edit_leaf()
                if unresolved is None:
                    with self.assertRaisesRegex(ValueError, "disagree on the full inventory baseline"):
                        self.build(tested)
                else:
                    result = self.build(tested)
                    self.assertEqual(result["mode"], "packages")
                    self.assertIn("inventory-conflict", self.reasons(result))
                    self.assertEqual({unit["package"] for unit in result["units"]},
                                     {"keld-consumer", "keld-owner", "keld-reader"})

    def test_target_must_exist_in_current_metadata(self):
        self.metadata["packages"][0]["targets"] = []
        with self.assertRaisesRegex(ValueError, "reviewed target disappeared from current Cargo metadata"):
            self.build(self.edit_leaf())

    def test_reviewed_reader_target_must_exist_in_current_metadata(self):
        self.metadata["packages"][1]["targets"] = []
        with self.assertRaisesRegex(ValueError, "reviewed target disappeared.*keld-reader/source_scan"):
            self.build(self.edit_leaf())


    def test_registry_only_repair_does_not_load_malformed_base(self):
        import ci_inputs

        self.write("tools/ci-inputs.json", "{\n")
        self.base = self.commit("malformed base registry")
        self.write_contract()
        tested = self.commit("registry-only repair")
        with mock.patch.object(ci_inputs, "load", wraps=ci_inputs.load) as load:
            result = self.build(tested)
        self.assertEqual(result["mode"], "packages")
        self.assertEqual(result["preserved_router"], self.router)
        self.assertTrue(all(call.kwargs.get("revision") == tested for call in load.call_args_list))

    def test_invalid_base_registry_with_potential_source_removal_refuses(self):
        self.write("tools/ci-inputs.json", "{\n")
        self.base = self.commit("malformed base registry")
        self.write_contract()
        (self.root / LEAF).unlink()
        with self.assertRaises(ValueError):
            self.build(self.commit("registry repair with source removal"))

    def test_new_reviewed_target_status_cannot_refuse_current_fallback(self):
        family = self.contract["rust_test_inputs"]["families"][0]
        reader = self.contract["rust_test_inputs"]["reader_units"]["input_registry"]
        family["ownership"]["status"] = reader["ownership"]["status"] = "unresolved"
        self.contract_base()
        family["ownership"]["status"] = reader["ownership"]["status"] = "reviewed"
        self.metadata["packages"][0]["targets"] = []
        self.metadata["packages"][1]["targets"] = []
        self.write_contract()
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertEqual(result["preserved_router"], self.router)
        self.assertIn("target-unavailable:keld-owner/keld_owner", self.reasons(result))
        self.assertIn("target-unavailable:keld-reader/source_scan", self.reasons(result))

    def test_new_targets_do_not_inherit_review_from_family_or_reader_id(self):
        family = self.contract["rust_test_inputs"]["families"][0]
        reader = self.contract["rust_test_inputs"]["reader_units"]["input_registry"]
        family["owners"][0]["target"]["name"] = "future_owner"
        reader["units"][0]["target"]["name"] = "future_reader"
        self.write_contract()
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertIn("target-unavailable:keld-owner/future_owner", self.reasons(result))
        self.assertIn("target-unavailable:keld-reader/future_reader", self.reasons(result))

    def test_candidate_retarget_cannot_hide_reviewed_base_owner_disappearance(self):
        family = self.contract["rust_test_inputs"]["families"][0]
        family["owners"][0]["target"]["name"] = "future_owner"
        self.metadata["packages"][0]["targets"][0]["name"] = "future_owner"
        self.write_contract()
        with self.assertRaisesRegex(ValueError, "reviewed target disappeared.*keld-owner/keld_owner"):
            self.build(self.edit_leaf())

    def test_candidate_removal_cannot_hide_reviewed_base_reader_disappearance(self):
        del self.contract["rust_test_inputs"]["reader_units"]["input_registry"]
        self.contract["consumers"][0]["outputs"].remove("input_registry")
        self.metadata["packages"][1]["targets"] = []
        self.write_contract()
        with self.assertRaisesRegex(ValueError, "reviewed target disappeared.*keld-reader/source_scan"):
            self.build(self.edit_leaf())

    def test_registry_edit_does_not_activate_unrelated_base_reader_refusal(self):
        self.contract["consumers"][0]["inputs"] = ["README.md"]
        self.contract_base()
        self.contract["rust_test_inputs"]["reader_units"]["input_registry"]["ownership"]["evidence"] = (
            "Revised reader review description")
        self.metadata["packages"][1]["targets"] = []
        self.write_contract()
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertEqual(result["preserved_router"], self.router)
        self.assertIn("target-unavailable:keld-reader/source_scan", self.reasons(result))

    def test_unqualified_required_feature_does_not_narrow(self):
        self.metadata["packages"][0]["targets"][0]["required-features"] = ["special-acceptance"]
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertIn("target-unavailable", self.reasons(result))

    def test_wrong_workspace_metadata_is_rejected(self):
        self.metadata["workspace_root"] = str(self.root.parent)
        with self.assertRaisesRegex(ValueError, "different workspace"):
            self.build(self.edit_leaf())

    def test_partial_workspace_metadata_is_rejected(self):
        self.metadata["packages"].pop()
        with self.assertRaisesRegex(ValueError, "complete unique workspace"):
            self.build(self.edit_leaf())

    def test_candidate_mismatch_is_rejected_before_discovery(self):
        self.edit_leaf()
        with self.assertRaisesRegex(ValueError, "does not match checkout"):
            self.build(self.base)

    def test_candidate_root_must_be_git_toplevel(self):
        head = self.edit_leaf()
        with self.assertRaisesRegex(ValueError, "Git checkout toplevel"):
            plan.candidate_identity(self.root / "crates/owner", self.base, head, "push")

    def test_late_checkout_change_during_router_execution_is_rejected(self):
        head = self.edit_leaf()

        def mutate_checkout(root, candidate):
            self.assertEqual(candidate["tested_commit"], head)
            self.write("README.md", "Changed while discovery was executing.\n")
            self.commit("late checkout change")
            return dict(self.router)

        with mock.patch("ci_validation_plan.derive_router", side_effect=mutate_checkout):
            with self.assertRaisesRegex(ValueError, "does not match checkout"):
                plan.build_plan(self.root, base=self.base, tested=head, event="push",
                                _metadata=self.metadata)

    @unittest.skipIf(os.name == "nt", "Windows cannot preserve a trailing path space")
    def test_candidate_root_preserves_a_trailing_space(self):
        head = self.edit_leaf()
        self.root.rename(self.root.with_name(self.root.name + " "))
        renamed = self.root.with_name(self.root.name + " ")
        try:
            self.assertEqual(plan.candidate_identity(renamed, self.base, head, "push")["tested_commit"],
                             head)
        finally:
            renamed.rename(self.root)

    @unittest.skipIf(os.name == "nt", "non-UTF-8 byte names are POSIX filesystem paths")
    def test_candidate_root_preserves_non_utf8_parent_bytes(self):
        import ci_validation_run as native

        head = self.edit_leaf()
        with tempfile.TemporaryDirectory(prefix="keld-plan-parent-") as temporary:
            parent = Path(temporary).resolve() / os.fsdecode(b"parent-\xff")
            try:
                parent.mkdir()
            except OSError as error:
                if error.errno in (errno.EILSEQ, errno.EINVAL):
                    self.skipTest("filesystem cannot represent non-UTF-8 path bytes")
                raise
            # Clone the real fixture with ASCII tracked paths into the
            # differently encoded parent. Do not use Cargo path serialization.
            checkout = parent / "checkout"
            subprocess.check_call(["git", "clone", "-q", "--local", str(self.root), str(checkout)])
            self.assertFalse(native.candidate(checkout)["dirty"])
            self.assertEqual(plan.candidate_identity(checkout, self.base, head, "push")["tested_commit"],
                             head)
            with self.assertRaisesRegex(ValueError, "Git checkout toplevel"):
                plan.candidate_identity(checkout / "crates/owner", self.base, head, "push")

    def test_ignored_reader_change_during_planning_invalidates_plan(self):
        self.write(".gitignore", "/docs/generated-local/\n")
        self.commit("ignore an ordinary generated documentation path")
        head = self.edit_leaf()

        def generate_ignored_document(root, candidate):
            self.write("docs/generated-local/generated.txt", "new documentation\n")
            return dict(self.router)

        with mock.patch("ci_validation_plan.derive_router", side_effect=generate_ignored_document):
            with self.assertRaisesRegex(ValueError, "candidate changed during validation-plan"):
                plan.build_plan(self.root, base=self.base, tested=head, event="push",
                                _metadata=self.metadata)

    def test_ignored_crate_reader_membership_during_planning_invalidates_plan(self):
        self.write(".gitignore", "/crates/generated-local.rs\n")
        self.commit("ignore a generated Rust source under the reader root")
        head = self.edit_leaf()

        def generate_ignored_source(root, candidate):
            self.write("crates/generated-local.rs", "// generated reader input\n")
            return dict(self.router)

        with mock.patch("ci_validation_plan.derive_router", side_effect=generate_ignored_source):
            with self.assertRaisesRegex(ValueError, "candidate changed during validation-plan"):
                plan.build_plan(self.root, base=self.base, tested=head, event="push",
                                _metadata=self.metadata)

    def test_dirty_candidate_is_rejected(self):
        head = self.edit_leaf()
        self.write(LEAF, "uncommitted bytes\n")
        with self.assertRaisesRegex(ValueError, "clean tracked checkout"):
            self.build(head)

    def test_untracked_candidate_is_rejected(self):
        head = self.edit_leaf()
        self.write("local-input.txt", "untracked\n")
        with self.assertRaisesRegex(ValueError, "clean tracked checkout"):
            self.build(head)

    def test_pr_requires_exact_ordered_merge_identity(self):
        source = self.edit_leaf()
        tree = self.git("rev-parse", source + "^{tree}")
        merge = subprocess.check_output(["git", "commit-tree", tree, "-p", self.base, "-p", source],
                                        input=b"fixture merge\n", cwd=self.root).decode().strip()
        self.git("checkout", "-q", "--detach", merge)
        result = plan.build_plan(self.root, _router=self.router, base=self.base, tested=merge,
                                 event="pull_request", source_head=source, _metadata=self.metadata)
        self.assertEqual(result["mode"], "reviewed-targets")
        self.assertEqual(result["candidate"]["tested_tree"], tree)
        with self.assertRaisesRegex(ValueError, "ordered base and source parents"):
            plan.build_plan(self.root, _router=self.router, base=source, tested=merge,
                            event="pull_request", source_head=self.base, _metadata=self.metadata)

    def test_local_pr_execution_refuses_missing_merge_only_package(self):
        # The source branch changes the owner; the tested merge also changes
        # unrelated production source. Both parents and the checkout are exact.
        source = self.edit_leaf()
        self.write("crates/consumer/src/lib.rs", "pub fn merge_resolution() {}\n")
        self.git("add", "-A")
        tree = self.git("write-tree")
        merge = subprocess.check_output(["git", "commit-tree", tree, "-p", self.base, "-p", source],
                                        input=b"edited fixture merge\n", cwd=self.root).decode().strip()
        self.git("checkout", "-q", "--detach", merge)
        source_route = dict(self.router, packages="keld-owner keld-reader",
                            ubuntu_packages="keld-owner keld-reader")
        tested_route = dict(self.router)
        args = dict(base=self.base, tested=merge, event="pull_request", source_head=source,
                    _metadata=self.metadata)

        def route(root, candidate, *, comparison_head=None):
            revision = comparison_head or candidate["source_head"]
            changes = self.git("diff", "--name-only", candidate["base_commit"], revision).splitlines()
            return tested_route if "crates/consumer/src/lib.rs" in changes else source_route

        with mock.patch.object(plan, "derive_router", side_effect=route):
            parity = plan.build_plan(self.root, **args)
            self.assertEqual(parity["preserved_router"], source_route)
            self.assertEqual(parity["mode"], "packages")
            import ci_validation_execute as executor

            build = plan.build_plan
            comparison = {key: value for key, value in args.items() if key != "_metadata"}
            with (mock.patch.object(plan, "build_plan", side_effect=lambda root, **kwargs:
                                    build(root, _metadata=self.metadata, **kwargs)),
                  mock.patch.object(executor.native, "output_path", return_value=None),
                  mock.patch.object(executor.native, "allocate_output",
                                    side_effect=AssertionError("incomplete route reached dispatch")) as allocate):
                with self.assertRaisesRegex(ValueError, "local.*omits.*keld-consumer"):
                    executor.execute(self.root, comparison, None)
                allocate.assert_not_called()
            source_route.update(tested_route)
            complete = plan.build_plan(self.root, **args, require_local_coverage=True)
            self.assertEqual({unit["package"] for unit in complete["units"]},
                             {"keld-owner", "keld-reader", "keld-consumer"})

    def test_precision_cannot_override_router_no_rust(self):
        self.router["rust"] = "false"
        with self.assertRaisesRegex(ValueError, "disagrees"):
            self.build(self.edit_leaf())

    def test_index_hints_cannot_hide_changed_guard(self):
        head = self.edit_leaf()
        for flag in ("assume-unchanged", "skip-worktree"):
            with self.subTest(flag=flag):
                self.git("update-index", "--" + flag, GUARD)
                self.write(GUARD, "pub fn changed_guard() {}\n")
                with self.assertRaisesRegex(ValueError, "candidate index"):
                    self.build(head)
                self.git("update-index", "--no-" + flag, GUARD)
                self.git("checkout", "--", GUARD)

    def test_unavailable_diagnostic_owner_keeps_current_fallback(self):
        family = self.contract["rust_test_inputs"]["families"][0]
        family["owners"][0]["package"] = "keld-retired"
        family["dependency_packages"] = ["keld-retired"]
        family["ownership"]["status"] = "unresolved"
        self.contract_base()
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertIn("target-unavailable:keld-retired", self.reasons(result))
        self.assertEqual({unit["package"] for unit in result["units"]},
                         {"keld-owner", "keld-reader", "keld-consumer"})

    def test_unresolved_existing_diagnostic_owner_cannot_expand_fallback(self):
        path = "crates/unused/src/lib.rs"
        self.write(path, "pub fn unrelated() {}\n")
        self.metadata["workspace_members"].append("keld-unused")
        self.metadata["packages"].append({"name": "keld-unused", "id": "keld-unused",
            "targets": [{"name": "keld_unused", "kind": ["lib"],
                         "src_path": str(self.root / path), "test": True}]})
        family = self.contract["rust_test_inputs"]["families"][0]
        family["owners"][0].update(package="keld-unused", target={"kind": "lib", "name": "keld_unused"})
        family["dependency_packages"] = ["keld-unused"]
        family["ownership"]["status"] = "unresolved"
        self.contract_base()
        result = self.build(self.edit_leaf())
        self.assertEqual(result["mode"], "packages")
        self.assertNotIn("keld-unused", {unit["package"] for unit in result["units"]})
        self.assertIn("unresolved-owners", self.reasons(result))

    def test_unresolved_precision_still_rejects_stale_empty_router(self):
        self.contract["rust_test_inputs"]["families"][0]["ownership"]["status"] = "unresolved"
        self.contract_base()
        self.router.update(rust="false", packages="", ubuntu_packages="")
        with self.assertRaisesRegex(ValueError, "current Rust input obligations"):
            self.build(self.edit_leaf())

    def test_unregistered_rust_change_rejects_stale_empty_router(self):
        self.write("crates/consumer/src/lib.rs", "pub fn changed_production() {}\n")
        head = self.commit("unregistered production input")
        self.router.update(rust="false", packages="", ubuntu_packages="")
        with self.assertRaisesRegex(ValueError, "current Rust input obligations"):
            self.build(head)

    def test_unresolved_precision_rejects_irrelevant_nonempty_router(self):
        self.contract["rust_test_inputs"]["families"][0]["ownership"]["status"] = "unresolved"
        self.contract_base()
        self.router.update(packages="keld-consumer", ubuntu_packages="keld-consumer")
        with self.assertRaisesRegex(ValueError, "omits known current package obligations"):
            self.build(self.edit_leaf())

    def test_router_child_receives_exact_candidate_and_cannot_publish_outputs(self):
        candidate = {"event": "pull_request", "base_commit": "a" * 40,
                     "source_head": "b" * 40, "tested_commit": "c" * 40}
        hostile = {"KELD_CI_EVENT_NAME": "push", "KELD_CI_BASE_SHA": "stale-base",
                   "KELD_CI_HEAD_SHA": "stale-head", "KELD_CI_BEFORE_SHA": "stale-before",
                   "GITHUB_EVENT_NAME": "workflow_dispatch", "GITHUB_SHA": "stale-checkout",
                   "GITHUB_OUTPUT": "unexpected-output", "GITHUB_ENV": "unexpected-env",
                   "GITHUB_STEP_SUMMARY": "unexpected-summary"}
        bash = str(self.root / "toolchain" / "bash")
        with mock.patch("shutil.which", return_value=bash), mock.patch.dict(os.environ, hostile), mock.patch(
                "ci_validation_plan.subprocess.check_output", return_value="rust=false\n") as child:
            self.assertEqual(plan.derive_router(self.root, candidate), {"rust": "false"})
        self.assertEqual(child.call_args.args[0], [bash, "tools/ci_changes.sh", "github"])
        environment = child.call_args.kwargs["env"]
        self.assertEqual(environment["KELD_CI_EVENT_NAME"], "pull_request")
        self.assertEqual(environment["KELD_CI_BASE_SHA"], "a" * 40)
        self.assertEqual(environment["KELD_CI_HEAD_SHA"], "b" * 40)
        self.assertEqual(environment["KELD_CI_BEFORE_SHA"], "a" * 40)
        self.assertEqual(environment["GITHUB_SHA"], "c" * 40)
        self.assertEqual(environment["GITHUB_EVENT_NAME"], "pull_request")
        self.assertEqual(environment["GIT_NO_REPLACE_OBJECTS"], "1")
        self.assertFalse({"GITHUB_OUTPUT", "GITHUB_ENV", "GITHUB_STEP_SUMMARY"}.intersection(environment))

    def test_router_requires_discoverable_bash(self):
        candidate = {"event": "push", "base_commit": "a" * 40,
                     "source_head": "b" * 40, "tested_commit": "b" * 40}
        with mock.patch("shutil.which", return_value=None), mock.patch(
                "ci_validation_plan.subprocess.check_output") as child:
            with self.assertRaisesRegex(ValueError, "Bash is required"):
                plan.derive_router(self.root, candidate)
            child.assert_not_called()

    def test_cli_has_no_router_file_authority(self):
        tool = Path(plan.__file__).resolve()
        result = subprocess.run([sys.executable, "-B", str(tool), "--root", str(self.root),
                                 "--base", self.base, "--tested", self.base, "--event", "push",
                                 "--router-file", "stale-router-output"], capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "")
        self.assertIn("unrecognized arguments: --router-file", result.stderr)

    @unittest.skipUnless(os.name == "posix" and shutil.which("bash") and shutil.which("jq"),
                         "controlled Cargo executable fixture requires POSIX Bash and jq")
    def test_real_child_cli_derives_existing_router_for_current_changed_tree(self):
        import ci_inputs

        source = Path(plan.__file__).resolve().parent
        router_source = source / "ci_changes.sh"
        if not router_source.is_file():
            router_source = source / "_reference/ci_changes.sh"
        self.assertTrue(router_source.is_file(), "fixture must use the actual existing router")
        for original, name in ((router_source, "ci_changes.sh"),
                               (Path(ci_inputs.__file__), "ci_inputs.py"),
                               (Path(plan.__file__), "ci_validation_plan.py"),
                               (source / "ci_validation_run.py", "ci_validation_run.py"),
                               (source / "ci_validation_receipt.py", "ci_validation_receipt.py")):
            shutil.copyfile(original, self.root / "tools" / name)
        # This minimal workspace has no production CLI registry package, so the
        # real router conservatively selects every lane. Supply its required
        # Bun inventory too; the fixture only discovers it and executes no suite.
        self.write("packages/fixture/package.json", '{"name":"ci-plan-fixture"}\n')
        self.write("packages/fixture/fixture.test.ts", 'test("fixture", () => {});\n')
        self.contract["rust_test_inputs"]["families"][0]["ownership"]["status"] = "unresolved"
        self.contract_base()
        head = self.edit_leaf()
        with tempfile.TemporaryDirectory(prefix="keld-plan-child-") as raw:
            helper = Path(raw)
            metadata = copy.deepcopy(self.metadata)
            for package in metadata["packages"]:
                source_path = Path(package["targets"][0]["src_path"])
                package["manifest_path"] = str(source_path.parent.parent / "Cargo.toml")
                package["dependencies"] = []
            metadata_file = helper / "metadata.json"
            metadata_file.write_text(json.dumps(metadata), encoding="utf-8")
            cargo = helper / "cargo"
            python_with_spaces = helper / "python with spaces"
            python_with_spaces.symlink_to(Path(sys.executable).resolve())
            cargo_source = ("import os,sys\nfrom pathlib import Path\n"
                            "assert sys.argv[1] == 'metadata'\n"
                            "print(Path(os.environ['KELD_TEST_CARGO_METADATA']).read_text())\n")
            cargo.write_text("#!/bin/sh\nexec " + shlex.quote(str(python_with_spaces)) +
                             " -c " + shlex.quote(cargo_source) + ' "$@"\n',
                             encoding="utf-8")
            cargo.chmod(0o755)
            unexpected_output = helper / "github-output"
            environment = os.environ.copy()
            environment.update({"PATH": str(helper) + os.pathsep + environment["PATH"],
                                "KELD_TEST_CARGO_METADATA": str(metadata_file),
                                "GITHUB_OUTPUT": str(unexpected_output),
                                "KELD_CI_EVENT_NAME": "push", "KELD_CI_BEFORE_SHA": head,
                                "KELD_CI_BASE_SHA": head, "KELD_CI_HEAD_SHA": head,
                                "GITHUB_SHA": head})
            result = subprocess.run([sys.executable, "-B", str(self.root / "tools/ci_validation_plan.py"),
                                     "--root", str(self.root), "--base", self.base,
                                     "--tested", head, "--event", "push"], env=environment,
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            actual = json.loads(result.stdout)
            self.assertEqual(actual["router_source"], "existing-router")
            self.assertEqual(actual["candidate"]["base_commit"], self.base)
            self.assertEqual(actual["changed_paths"], [LEAF])
            self.assertEqual(actual["preserved_router"]["rust"], "true")
            self.assertEqual(actual["mode"], "packages")
            self.assertTrue(actual["units"])
            self.assertFalse(unexpected_output.exists(), "child router must not publish workflow outputs")

    @unittest.skipUnless(os.name == "posix" and all(shutil.which(tool) for tool in ("bash", "jq", "cargo")),
                         "real router fixture requires POSIX Bash, jq and Cargo")
    def test_static_base_replacement_preserves_ordinary_package_route(self):
        # Use real Cargo metadata and the actual router, with no precision
        # contract or registry readers to obscure the ordinary package route.
        import ci_inputs

        source = Path(plan.__file__).resolve().parent
        router_source = source / "ci_changes.sh"
        if not router_source.is_file():
            router_source = source / "_reference/ci_changes.sh"
        for original, name in ((router_source, "ci_changes.sh"),
                               (Path(ci_inputs.__file__), "ci_inputs.py"),
                               (Path(plan.__file__), "ci_validation_plan.py"),
                               (source / "ci_validation_run.py", "ci_validation_run.py"),
                               (source / "ci_validation_receipt.py", "ci_validation_receipt.py")):
            shutil.copyfile(original, self.root / "tools" / name)
        self.contract.pop("rust_test_inputs")
        self.contract["consumers"][0]["outputs"] = ["input_rust", "local_test"]
        self.write("Cargo.toml", '[workspace]\nmembers = ["crates/owner", "crates/reader", "crates/consumer"]\n'
                   'resolver = "2"\n')
        for name in ("owner", "reader", "consumer"):
            self.write(f"crates/{name}/Cargo.toml", f'[package]\nname = "keld-{name}"\n'
                       'version = "0.1.0"\nedition = "2021"\n')
        self.write("crates/reader/src/lib.rs", "pub fn reader() {}\n")
        self.write(".gitignore", "/target/\n")
        self.write("packages/fixture/package.json", '{"name":"ci-plan-fixture"}\n')
        self.write("packages/fixture/fixture.test.ts", 'test("fixture", () => {});\n')
        subprocess.check_call(["cargo", "generate-lockfile", "--offline"], cwd=self.root)
        self.contract_base()
        (self.root / LEAF).unlink()
        replacement = self.commit("replacement tree omits existing source")
        self.git("checkout", "--detach", self.base)
        head = self.edit_leaf()

        def ordinary(tested):
            return plan.build_plan(self.root, base=self.base, tested=tested, event="push")

        normal = ordinary(head)
        self.assertEqual(normal["router_source"], "existing-router")
        self.assertEqual(normal["mode"], "packages")
        self.assertEqual(normal["changed_paths"], [LEAF])
        self.assertEqual({unit["package"] for unit in normal["units"]}, {"keld-owner"})
        self.git("replace", self.base, replacement)
        self.assertNotIn(LEAF, self.git("ls-tree", "-r", "--name-only", self.base).splitlines())
        self.assertIn(LEAF, self.git("--no-replace-objects", "ls-tree", "-r", "--name-only",
                                     self.base).splitlines())
        self.assertEqual(ordinary(head), normal)

        # An actual membership addition must still select the whole workspace.
        self.write("crates/owner/src/new.rs", "pub fn added() {}\n")
        added = ordinary(self.commit("genuine new Rust source"))
        self.assertEqual(added["mode"], "packages")
        self.assertEqual({unit["package"] for unit in added["units"]},
                         {"keld-owner", "keld-reader", "keld-consumer"})

    def test_duplicate_family_and_wildcard_contracts_are_rejected(self):
        bad = copy.deepcopy(self.contract)
        bad["rust_test_inputs"]["families"].append(copy.deepcopy(bad["rust_test_inputs"]["families"][0]))
        with self.assertRaisesRegex(ValueError, "duplicate"):
            plan.validate_contract(bad)
        bad = copy.deepcopy(self.contract)
        bad["rust_test_inputs"]["families"][0]["paths"] = ["crates/*/tests/*"]
        with self.assertRaisesRegex(ValueError, "exact canonical"):
            plan.validate_contract(bad)

    def test_test_case_contract_rejects_ambiguous_or_duplicate_identities(self):
        for cases in ([], ["tests::leaf::owned_case", "tests::leaf::owned_case"],
                      ["tests::leaf::owned_case | test(=other)"], ["../outside"]):
            bad = copy.deepcopy(self.contract)
            bad["rust_test_inputs"]["families"][0]["owners"][0]["test_cases"] = {
                "windows-latest": cases}
            with self.subTest(cases=cases), self.assertRaisesRegex(ValueError, "test-case|test case"):
                plan.validate_contract(bad)

    def test_test_case_contract_pins_platform_ignored_disposition_and_full_target_inventory(self):
        bad = copy.deepcopy(self.contract)
        bad["rust_test_inputs"]["families"][0]["owners"][0]["target_inventory"]["platforms"][
            "windows-latest"]["sha256"] = "not-a-digest"
        with self.assertRaisesRegex(ValueError, "inventory count or digest"):
            plan.validate_contract(bad)
        bad = copy.deepcopy(self.contract)
        bad["rust_test_inputs"]["families"][0]["owners"][0]["target_ignored_test_cases"] = {
            "windows-latest": ["not a Rust test identity"]}
        with self.assertRaisesRegex(ValueError, "canonical Rust test identities"):
            plan.validate_contract(bad)
        bad = copy.deepcopy(self.contract)
        bad["rust_test_inputs"]["families"][0]["guard_inventory_sha256"] = "not-a-digest"
        with self.assertRaisesRegex(ValueError, "guard inventory"):
            plan.validate_contract(bad)

    def test_reviewed_reader_requires_full_inventory_and_active_required_cases(self):
        unit = copy.deepcopy(self.contract["rust_test_inputs"]["reader_units"]["input_registry"]["units"][0])
        self.assertEqual(plan._reader_target(unit)["required_test_cases"], unit["required_test_cases"])
        missing = copy.deepcopy(unit)
        del missing["target_inventory"]
        with self.assertRaisesRegex(ValueError, "complete inventory"):
            plan._reader_target(missing)
        ignored = copy.deepcopy(unit)
        ignored["target_ignored_test_cases"]["windows-latest"] = ["source_scan"]
        with self.assertRaisesRegex(ValueError, "must be active"):
            plan._reader_target(ignored)

    def test_plan_is_deterministic_and_does_not_mutate_router(self):
        head = self.edit_leaf()
        before = copy.deepcopy(self.router)
        first, second = self.build(head), self.build(head)
        self.assertEqual(json.dumps(first, sort_keys=True), json.dumps(second, sort_keys=True))
        self.assertEqual(self.router, before)


class GitFixtureIsolationTests(unittest.TestCase):
    def test_global_hook_and_local_environment_do_not_leak_into_planner_fixture(self):
        with tempfile.TemporaryDirectory(prefix="keld-plan-caller-") as directory:
            caller = Path(directory)
            hooks = caller / "hooks"
            hooks.mkdir()
            hook = hooks / "pre-commit"
            hook.write_bytes(b"#!/bin/sh\necho caller-hook-ran >&2\nexit 73\n")
            hook.chmod(0o755)
            config = caller / "global.gitconfig"
            subprocess.check_call(["git", "config", "--file", str(config), "core.hooksPath",
                                   str(hooks)], cwd=caller)
            for local_overrides in ({}, {"GIT_INDEX_FILE": str(caller / "unused.index"),
                                         "GIT_CONFIG_COUNT": "1", "GIT_CONFIG_KEY_0": "core.hooksPath",
                                         "GIT_CONFIG_VALUE_0": str(hooks)}):
                with self.subTest(local_overrides=local_overrides), mock.patch.dict(os.environ, {
                        "GIT_CONFIG_GLOBAL": str(config), **local_overrides}):
                    result = unittest.TestResult()
                    name = "test_whole_file_selects_owner_and_raw_reader_without_reverse_consumer"
                    fixture = PlanTests(name)
                    fixture.fixture_seed = None
                    fixture.run(result)
                    self.assertTrue(result.wasSuccessful(), result.errors + result.failures)
                    self.assertEqual(result.testsRun, 1)


class PurePlanTests(unittest.TestCase):
    def test_current_error_registry_contract_lists_all_direct_source_readers(self):
        root = Path(__file__).resolve().parents[1]
        document = json.loads((root / "tools/ci-inputs.json").read_text(encoding="utf-8"))
        contract = plan.validate_contract(document)
        reader = contract["reader_units"]["input_registry"]
        error_registry = next(unit for unit in reader["units"]
                              if unit["target"] == {"kind": "test", "name": "error_registry"})
        expected = [
            "api_emitter_is_scanned_without_a_rust_shadow",
            "electron_emitter_is_scanned_without_a_rust_shadow",
            "scanned_source_codes_match_registry",
        ]
        self.assertEqual(reader["ownership"]["status"], "reviewed")
        self.assertEqual({family["id"]: family["ownership"]["status"]
                          for family in contract["families"]}, {
            "core-handover-quit-deadline": "reviewed",
            "update-lpac-test-helper": "reviewed",
            "runtime-macos-witness": "reviewed",
        })
        self.assertEqual(error_registry["required_test_cases"], {
            platform: expected for platform in plan.PLATFORMS
        })

    def test_fixed_guard_inventory_has_stable_serialization(self):
        tree = {"src": ("040000", "tree", "0" * 40),
                "src/a": ("100644", "blob", "1" * 40),
                "src/scratch": ("100644", "blob", "2" * 40)}
        self.assertEqual(plan.guard_inventory_digest(tree, ["src"], ["src/scratch"]),
                         "9061f32ff32a6e6ec92a441d494fdde957997a4629d17f9ea9abc1c978b8b935")

    def test_macos_gui_acceptance_binary_cannot_become_a_narrowed_target(self):
        root = Path(".").resolve()
        source = "crates/keld-host/tests/no_flag_macos.rs"
        unit = {"package": "keld-host", "target": {"kind": "test", "name": "no_flag_macos"},
                "platforms": ["macos-latest"]}
        packages = {"keld-host": {"targets": [{"name": "no_flag_macos", "kind": ["test"],
                                                 "test": True, "required-features": [],
                                                 "src_path": str(root / source)}]}}
        tree = {source: ("100644", "blob", "a" * 40)}
        self.assertFalse(plan._target_available(root, unit, packages, tree))

    def test_shared_target_unions_reviewed_cases_but_unmapped_owner_keeps_whole_target(self):
        base = {"package": "keld-owner", "target": {"kind": "lib", "name": "keld_owner"},
                "platforms": ["windows-latest"], "reasons": ["family"], "inputs": ["one.rs"],
                "target_ignored_test_cases": {"windows-latest": []},
                "target_inventory": {"schema": plan.TARGET_INVENTORY_SCHEMA,
                                     "nextest_version": plan.TARGET_INVENTORY_NEXTTEST_VERSION,
                                     "profile": plan.TARGET_INVENTORY_PROFILE,
                                     "platforms": {"windows-latest": {
                                         "case_count": 2, "sha256": "b" * 64}}}}
        combined = plan._combine([
            {**base, "test_cases": {"windows-latest": ["tests::leaf::first"]}},
            {**base, "test_cases": {"windows-latest": ["tests::leaf::second"]}},
        ])
        self.assertEqual(combined[0]["test_cases"],
                         {"windows-latest": ["tests::leaf::first", "tests::leaf::second"]})
        self.assertEqual(combined[0]["ignored_test_cases"], {"windows-latest": []})
        self.assertEqual(combined[0]["target_ignored_test_cases"], {"windows-latest": []})
        self.assertEqual(combined[0]["target_inventory"]["platforms"]["windows-latest"]["case_count"], 2)
        whole = plan._combine([
            {**base, "test_cases": {"windows-latest": ["tests::leaf::first"]}},
            {**base, "reasons": ["reader"], "inputs": ["reader.rs"]},
        ])
        self.assertNotIn("test_cases", whole[0])

    def test_shared_target_keeps_platform_specific_cases_and_whole_target_fallback(self):
        base = {"package": "keld-owner", "target": {"kind": "lib", "name": "keld_owner"},
                "platforms": ["ubuntu-latest", "macos-latest", "windows-latest"],
                "reasons": ["family"], "inputs": ["one.rs"],
                "target_ignored_test_cases": {platform: [] for platform in plan.PLATFORMS},
                "target_inventory": {"schema": plan.TARGET_INVENTORY_SCHEMA,
                                     "nextest_version": plan.TARGET_INVENTORY_NEXTTEST_VERSION,
                                     "profile": plan.TARGET_INVENTORY_PROFILE,
                                     "platforms": {platform: {"case_count": 2, "sha256": "c" * 64}
                                                   for platform in plan.PLATFORMS}}}
        narrowed = {**base, "test_cases": {
            "ubuntu-latest": ["tests::handover"],
            "macos-latest": ["tests::reader"],
            "windows-latest": ["tests::handover"],
        }}
        whole_macos = {**base, "platforms": ["macos-latest"],
                       "reasons": ["whole-reader"], "inputs": ["reader.rs"]}
        combined = plan._combine([narrowed, whole_macos])[0]
        self.assertEqual(combined["platforms"], list(plan.PLATFORMS))
        self.assertEqual(combined["test_cases"], {
            "ubuntu-latest": ["tests::handover"],
            "windows-latest": ["tests::handover"],
        })
        self.assertEqual(set(combined["target_inventory"]["platforms"]),
                         set(plan.PLATFORMS))
        self.assertEqual(combined["inventory_test_cases"], {"macos-latest": ["tests::reader"]})

    def test_complete_integration_target_uses_native_target_selection(self):
        base = {"package": "keld-owner", "target": {"kind": "test", "name": "integration"},
                "platforms": ["macos-latest", "windows-latest"],
                "reasons": ["family"], "inputs": ["integration.rs"],
                "test_cases": {"macos-latest": ["first", "ignored"],
                               "windows-latest": ["first"]},
                "target_ignored_test_cases": {"macos-latest": ["ignored"],
                                              "windows-latest": []},
                "target_inventory": {"schema": plan.TARGET_INVENTORY_SCHEMA,
                                     "nextest_version": plan.TARGET_INVENTORY_NEXTTEST_VERSION,
                                     "profile": plan.TARGET_INVENTORY_PROFILE,
                                     "platforms": {platform: {"case_count": 2, "sha256": "c" * 64}
                                                   for platform in ("macos-latest", "windows-latest")}}}
        combined = plan._combine([base])[0]
        self.assertEqual(combined["inventory_test_cases"], {"macos-latest": ["first", "ignored"]})
        self.assertEqual(combined["test_cases"], {"windows-latest": ["first"]})
        self.assertEqual(combined["target_ignored_test_cases"], base["target_ignored_test_cases"])
        self.assertEqual(combined["target_inventory"], base["target_inventory"])

    def test_required_reader_obligation_keeps_shared_target_whole(self):
        base = {"package": "keld-owner", "target": {"kind": "lib", "name": "keld_owner"},
                "platforms": ["ubuntu-latest", "windows-latest"],
                "reasons": ["family"], "inputs": ["one.rs"],
                "target_ignored_test_cases": {"ubuntu-latest": [], "windows-latest": []},
                "target_inventory": {"schema": plan.TARGET_INVENTORY_SCHEMA,
                                     "nextest_version": plan.TARGET_INVENTORY_NEXTTEST_VERSION,
                                     "profile": plan.TARGET_INVENTORY_PROFILE,
                                     "platforms": {platform: {"case_count": 3, "sha256": "d" * 64}
                                                   for platform in ("ubuntu-latest", "windows-latest")}}}
        family = {**base, "test_cases": {
            "ubuntu-latest": ["tests::owned"],
            "windows-latest": ["tests::owned"],
        }}
        reader = {**base, "required_test_cases": {
            "ubuntu-latest": ["tests::reader"],
            "windows-latest": ["tests::reader"],
        }}
        combined = plan._combine([family, reader])[0]
        self.assertNotIn("test_cases", combined)
        self.assertEqual(combined["required_test_cases"], {
            "ubuntu-latest": ["tests::reader"],
            "windows-latest": ["tests::reader"],
        })
        self.assertEqual(combined["inventory_test_cases"], {
            "ubuntu-latest": ["tests::owned", "tests::reader"],
            "windows-latest": ["tests::owned", "tests::reader"],
        })

    def test_duplicate_router_output_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "duplicate"):
            plan.parse_router("rust=true\nrust=false\n")

if __name__ == "__main__":
    unittest.main()
