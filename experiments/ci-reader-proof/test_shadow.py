#!/usr/bin/env python3
"""Deterministic, real-Git negative controls for the unapproved GH-1275 sketch.

Run: python3 -B -m unittest discover -s experiments/ci-reader-proof -p 'test_*.py' -v
This is an independently runnable research suite, NOT a CI router admission gate.
"""

import copy
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from shadow import ProofRejected, SCHEMA, ShadowProof, case_unique, digest, record_path
import ci_inputs  # added to sys.path by shadow


def git(root: Path, *args: str, check=True) -> str:
    p = subprocess.run(["git", *args], cwd=root, text=True, capture_output=True, check=False)
    if check and p.returncode:
        raise AssertionError(f"git {args} failed {p.returncode}: {p.stderr}")
    return p.stdout if check else p


class GitFixture(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="keld-gh1275-shadow-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        git(self.root, "init", "-q")
        git(self.root, "config", "maintenance.auto", "false")
        git(self.root, "config", "user.name", "ci-shadow-fixture")
        git(self.root, "config", "user.email", "ci-shadow-fixture@example.invalid")
        git(self.root, "config", "core.autocrlf", "false")
        self.write("readers/check.py", "from pathlib import Path\nPath('docs/input.md').read_text()\n")
        self.write("readers/other.py", "print('other reader')\n")
        self.write("crates/sample/src/lib.rs", "pub fn sample() {}\n")
        self.write("docs/input.md", "input\n")
        self.write("README.md", "unrelated\n")
        self.write("tools/ci-inputs.json", "{}")
        git(self.root, "add", "-A")
        self.policy = {
            "schema": ci_inputs.SCHEMA,
            "known_inputs": ["readers/*", "docs/*", "README.md", "crates/*", "tools/ci-inputs.json"],
            "reader_sets": {"fixture": {"patterns": ["readers/*.py"],
                "sha256": ci_inputs.fingerprint(self.root, ci_inputs.files(self.root), ["readers/*.py"])}},
            "rust_source_census": {"patterns": ["crates/**/*.rs"],
                "membership_sha256": ci_inputs.membership_fingerprint(
                    ci_inputs.files(self.root), ["crates/**/*.rs"])},
            "consumers": [{"owner": "fixture", "outputs": ["local_probe"],
                           "inputs": ["docs/*"], "reader_set": "fixture"}],
        }
        self.save_policy()
        self.commit("approved fixture baseline")
        self.base = git(self.root, "rev-parse", "HEAD").strip()
        self.simulated_review = {}

    def write(self, relative, content):
        target = self.root / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content, encoding="utf-8")

    def save_policy(self):
        self.write("tools/ci-inputs.json", json.dumps(self.policy, sort_keys=True) + "\n")

    def commit(self, description):
        git(self.root, "add", "-A")
        git(self.root, "commit", "-qm", description)

    def shadow(self, *, simulate=False):
        return ShadowProof(self.root, self.base,
                           test_only_reviewed=self.simulated_review if simulate else None)

    def proof(self, kind, path, state="present", *, tracked=True, extra=None, raw=None):
        relative = record_path(kind, path)
        obj = {"schema": SCHEMA, "base": self.base, "kind": kind, "path": path, "state": state}
        if kind == "reader" and state == "present":
            obj["sha256"] = digest((self.root / path).read_bytes())
        if extra:
            obj.update(extra)
        contents = raw if raw is not None else json.dumps(obj, sort_keys=True) + "\n"
        self.write(relative, contents)
        if tracked:
            git(self.root, "add", relative)
        self.simulated_review[relative] = hashlib.sha256(contents.encode()).hexdigest()
        return relative

    def assert_refused(self, message, *, simulate=False):
        with self.assertRaisesRegex(ProofRejected, message):
            self.shadow(simulate=simulate).reconstruct()

    def test_clean_legacy_parity_including_full_flags_and_comparison_modes(self):
        candidate = self.shadow().reconstruct()
        original = ci_inputs.load(self.root)
        self.assertEqual(candidate, original)
        for paths in ([], ["README.md"], ["docs/input.md"], ["readers/check.py"],
                      ["crates/sample/src/lib.rs"], ["tools/ci-inputs.json"],
                      ["mystery/file.txt"], ["README.md", "docs/input.md"]):
            for paths_only, unknown in ((True, False), (False, False), (False, True)):
                with self.subTest(paths=paths, paths_only=paths_only, unknown=unknown):
                    expected = ci_inputs.classify(self.root, paths, paths_only=paths_only,
                                                  comparison_unknown=unknown)
                    self.assertEqual(expected, self.shadow().route(
                        paths, paths_only=paths_only, comparison_unknown=unknown))

    def test_earlier_commit_reader_widening_does_not_lose_protection(self):
        self.write("readers/check.py", "from pathlib import Path\nPath('README.md').read_text()\n")
        self.commit("unreviewed extra read")
        earlier = git(self.root, "rev-parse", "HEAD").strip()
        self.write("README.md", "later otherwise unrelated edit\n")
        self.commit("later input edit")
        self.assertEqual(git(self.root, "diff", "--name-only", earlier, "HEAD").strip(), "README.md")
        self.assertTrue(ci_inputs.classify(self.root, ["README.md"], paths_only=True)["local_probe"])
        self.assert_refused("missing reader present proof")
        # Empty comparison is still unsafe once the previously approved reader changed.
        with self.assertRaises(ProofRejected):
            self.shadow().route([], paths_only=True)

    def test_new_untracked_reader_rejected_before_matching_proof(self):
        self.write("readers/new.py", "print('new untracked reader')\n")
        self.assert_refused("untracked or ignored reader")
        self.commit("add reader without proof")
        self.assert_refused("missing reader present proof")
        self.proof("reader", "readers/new.py")
        self.assert_refused("independent approval absent")
        self.assertIsInstance(self.shadow(simulate=True).reconstruct(), dict)

    def test_deleted_baseline_reader_requires_approved_tombstone(self):
        git(self.root, "rm", "readers/check.py")
        self.commit("remove baseline reader")
        self.assert_refused("missing reader absent proof")
        self.proof("reader", "readers/check.py", "absent")
        self.assert_refused("independent approval absent")
        candidate = self.shadow(simulate=True).reconstruct()
        self.assertNotEqual(candidate["reader_sets"]["fixture"]["sha256"],
                            self.policy["reader_sets"]["fixture"]["sha256"])

    def test_post_base_add_then_delete_requires_durable_retirement_proof(self):
        self.write("readers/new.py", "print('new')\n")
        self.proof("reader", "readers/new.py")
        self.commit("admit new reader in simulated review")
        self.assertIsInstance(self.shadow(simulate=True).reconstruct(), dict)
        git(self.root, "rm", "readers/new.py")
        git(self.root, "rm", record_path("reader", "readers/new.py"))
        self.commit("forget previously admitted reader and its proof")
        self.assert_refused("removed historical proof")
        self.proof("reader", "readers/new.py", "absent")
        self.commit("retain retirement tombstone")
        self.assertIsInstance(self.shadow(simulate=True).reconstruct(), dict)
        git(self.root, "rm", record_path("reader", "readers/new.py"))
        self.commit("delete last retirement trace")
        self.assert_refused("removed historical proof")

    def test_rust_tracked_addition_requires_membership_evidence(self):
        self.write("crates/sample/src/new.rs", "pub fn new() {}\n")
        self.assert_refused("untracked/ignored Rust source")
        self.commit("new Rust source without membership approval")
        self.assert_refused("missing rust present proof")
        self.proof("rust", "crates/sample/src/new.rs")
        self.assert_refused("independent approval absent")
        candidate = self.shadow(simulate=True).reconstruct()
        self.assertNotEqual(candidate["rust_source_census"]["membership_sha256"],
                            self.policy["rust_source_census"]["membership_sha256"])

    def test_rust_deleted_and_tracked_missing_are_different(self):
        (self.root / "crates/sample/src/lib.rs").unlink()
        self.assert_refused("missing tracked file|missing tracked source")
        git(self.root, "rm", "crates/sample/src/lib.rs")
        self.commit("remove Rust source")
        self.assert_refused("missing rust absent proof")
        self.proof("rust", "crates/sample/src/lib.rs", "absent")
        self.assertIsInstance(self.shadow(simulate=True).reconstruct(), dict)

    def test_rust_symlink_substitution_rejected_in_worktree(self):
        target = self.root / "crates/sample/src/lib.rs"
        target.unlink()
        target.symlink_to(self.root / "README.md")
        self.assert_refused("indirect path")

    def test_historical_symlink_reader_cannot_be_laundered_by_new_proof(self):
        path = self.root / "readers/check.py"
        path.unlink()
        path.symlink_to("../README.md")
        self.commit("unreviewed symlink reader source")
        self.base = git(self.root, "rev-parse", "HEAD").strip()
        path.unlink()
        path.write_text("print('recreated as regular')\n")
        self.proof("reader", "readers/check.py")
        self.commit("replace symlink with source and matching local proof")
        self.assert_refused("historical indirect source", simulate=True)

    def test_ignored_reader_path_cannot_disappear_from_proof(self):
        self.write(".gitignore", "readers/ignored.py\n")
        self.commit("ignore reader path")
        self.write("readers/ignored.py", "print('ignored')\n")
        self.assert_refused("untracked or ignored reader")

    def test_untracked_and_ignored_proof_files_rejected(self):
        self.write("readers/check.py", "print('changed')\n")
        self.proof("reader", "readers/check.py", tracked=False)
        self.assert_refused("untracked/ignored proof")
        shutil.rmtree(self.root / ".ci-reader-proofs")
        self.write(".gitignore", ".ci-reader-proofs/\n")
        self.commit("ignore proof subtree")
        self.proof("reader", "readers/check.py", tracked=False)
        self.assert_refused("untracked/ignored proof")

    def test_indirect_proof_file_and_parent_are_refused(self):
        self.write("readers/check.py", "print('changed')\n")
        relative = self.proof("reader", "readers/check.py")
        proof_path = self.root / relative
        actual = self.root / "proof-data.txt"
        shutil.copy2(proof_path, actual)
        proof_path.unlink()
        proof_path.symlink_to(actual)
        self.assert_refused("indirect proof file/parent")
        proof_path.unlink()
        parent = proof_path.parent
        parent.rmdir()
        parent.symlink_to(self.root / "readers", target_is_directory=True)
        self.assert_refused("indirect proof file/parent")

    def test_duplicate_unknown_and_malformed_proof_fields_rejected(self):
        self.write("readers/check.py", "print('changed')\n")
        relative = self.proof("reader", "readers/check.py")
        valid = (self.root / relative).read_text()
        for body, error in (("{\"kind\":\"reader\",\"kind\":\"reader\"}", "duplicate JSON"),
                            ("[1,2]", "malformed proof object"),
                            ("{broken", "malformed proof"),
                            (valid[:-2] + ', "surprise": true}', "stale/unknown proof fields")):
            with self.subTest(body=body[:30]):
                self.write(relative, body)
                git(self.root, "add", relative)
                self.assert_refused(error)
        self.write(relative, valid)

    def test_replayed_wrong_path_baseline_digest_and_unexpected_tombstone(self):
        self.write("readers/check.py", "print('changed')\n")
        relative = self.proof("reader", "readers/check.py")
        for field, value, failure in (
            ("path", "readers/other.py", "wrong proof identity"),
            ("base", "f" * 40, "stale/unknown proof fields"),
            ("sha256", "0" * 64, "replayed/tampered reader proof"),
            ("state", "absent", "stale/unknown proof fields"),
        ):
            with self.subTest(field=field):
                data = json.loads((self.root / relative).read_text())
                data[field] = value
                self.write(relative, json.dumps(data))
                git(self.root, "add", relative)
                self.assert_refused(failure, simulate=True)
                self.proof("reader", "readers/check.py")
        orphan = self.proof("reader", "readers/ghost.py", "absent")
        self.assert_refused("orphan/unexpected proof", simulate=True)
        git(self.root, "rm", "-f", orphan)

    def test_tracked_proof_must_not_be_executable(self):
        self.write("readers/check.py", "print('changed')\n")
        relative = self.proof("reader", "readers/check.py")
        path = self.root / relative
        path.chmod(0o755)
        git(self.root, "add", relative)
        self.assert_refused("nonregular/executable proof")

    def test_reader_symlink_substitution_is_not_a_regular_source(self):
        path = self.root / "readers/check.py"
        path.unlink()
        path.symlink_to(self.root / "README.md")
        self.assert_refused("indirect path")

    def test_policy_changes_cannot_remove_any_consumer_or_edge(self):
        variants = (
            lambda p: p["consumers"].clear(),
            lambda p: p["consumers"][0]["inputs"].clear(),
            lambda p: p["known_inputs"].remove("README.md"),
            lambda p: p["reader_sets"].clear(),
            lambda p: p["consumers"][0]["outputs"].append("local_omitted"),
            lambda p: p.setdefault("rust_package_inputs", {}).update({"keld-sample": []}),
            lambda p: p["consumers"][0].update({"documentation_inputs": ["README.md"]}),
        )
        baseline = copy.deepcopy(self.policy)
        for mutate in variants:
            self.policy = copy.deepcopy(baseline)
            mutate(self.policy)
            self.save_policy()
            self.assert_refused("policy/scope|missing complete reader|missing reader set")
        self.policy = baseline
        self.save_policy()

    def test_duplicate_or_renamed_output_cannot_shadow_original(self):
        self.policy["consumers"].append({"owner": "new", "outputs": ["local_probe"],
                                          "inputs": ["README.md"], "reader_set": "fixture"})
        self.save_policy()
        self.assert_refused("duplicate or invalid consumer output")

    def test_unknown_baseline_repin_non_ancestor_and_unicode_alias_refuse(self):
        with self.assertRaisesRegex(ProofRejected, "Git history/identity unavailable"):
            ShadowProof(self.root, "0" * 40).reconstruct()
        with self.assertRaisesRegex(ProofRejected, "bad pinned Git baseline"):
            ShadowProof(self.root, "HEAD").reconstruct()
        with self.assertRaisesRegex(ProofRejected, "case/Unicode alias"):
            case_unique({"readers/OTHER.py", "readers/other.py"})
        with self.assertRaisesRegex(ProofRejected, "noncanonical"):
            case_unique({"readers/cafe\u0301.py"})
        self.write("README.md", "second fixture commit\n")
        self.commit("second fixture commit")
        current = git(self.root, "rev-parse", "HEAD").strip()
        git(self.root, "checkout", "-q", self.base)
        with self.assertRaisesRegex(ProofRejected, "Git history/identity unavailable"):
            ShadowProof(self.root, current).reconstruct()

    def test_untrusted_baseline_repin_attack_proves_external_anchor_is_required(self):
        self.write("readers/check.py", "from pathlib import Path\nPath('README.md').read_text()\n")
        self.commit("unreviewed reader change")
        untrusted_repin = git(self.root, "rev-parse", "HEAD").strip()
        self.assert_refused("missing reader present proof")
        # Test-only acceptance of a caller-chosen *new baseline* would discard
        # historical stale-reader evidence and omit the now-relevant README edge.
        # This is an explicit production blocker, not a passing trust protocol.
        self.assertFalse(ShadowProof(self.root, untrusted_repin)
                         .route(["README.md"], paths_only=True)["local_probe"])

    def test_shallow_history_rejected_even_when_current_sources_match(self):
        self.write("README.md", "commit beyond original baseline\n")
        self.commit("commit beyond original baseline")
        with tempfile.TemporaryDirectory(prefix="keld-ci-shadow-shallow-") as output:
            git(self.root, "clone", "-q", "--depth=1", self.root.as_uri(), output)
            with self.assertRaisesRegex(ProofRejected, "shallow proof history"):
                ShadowProof(Path(output), self.base).reconstruct()

    def test_matching_self_issued_proof_cannot_claim_independent_review(self):
        self.write("readers/check.py", "from pathlib import Path\nPath('README.md').read_text()\n")
        self.proof("reader", "readers/check.py")
        self.assert_refused("independent approval absent")
        # This simulated approval demonstrates the semantic limit: a record
        # written by the PR author can match bytes while an undeclared edge
        # remains absent from the approved policy. No production API may accept it.
        self.assertFalse(self.shadow(simulate=True).route(["README.md"], paths_only=True)["local_probe"])

    def test_two_independent_reader_proofs_merge_but_shared_sha_conflicts(self):
        def scenario(proofs):
            with tempfile.TemporaryDirectory(prefix="keld-ci-proof-merge-") as td:
                clone = Path(td) / "git"
                git(self.root, "clone", "-q", str(self.root), str(clone))
                git(clone, "config", "user.name", "shadow-merge-test")
                git(clone, "config", "user.email", "merge@example.invalid")
                for branch, name in (("branch-one", "check"), ("branch-two", "other")):
                    git(clone, "checkout", "-qb", branch, self.base)
                    source = clone / f"readers/{name}.py"
                    source.write_text(f"print('{branch} edit')\n")
                    if proofs:
                        relative = record_path("reader", f"readers/{name}.py")
                        target = clone / relative
                        target.parent.mkdir(parents=True, exist_ok=True)
                        obj = {"schema": SCHEMA, "base": self.base, "kind": "reader",
                               "path": f"readers/{name}.py", "state": "present",
                               "sha256": digest(source.read_bytes())}
                        target.write_text(json.dumps(obj, sort_keys=True) + "\n")
                    else:
                        policy = json.loads((clone / "tools/ci-inputs.json").read_text())
                        policy["reader_sets"]["fixture"]["sha256"] = ci_inputs.fingerprint(
                            clone, ci_inputs.files(clone), ["readers/*.py"])
                        (clone / "tools/ci-inputs.json").write_text(json.dumps(policy, sort_keys=True) + "\n")
                    git(clone, "add", "-A")
                    git(clone, "commit", "-qm", branch)
                    git(clone, "checkout", "-q", self.base)
                git(clone, "checkout", "-q", "branch-two")
                merge = git(clone, "merge", "--no-edit", "branch-one", check=False)
                if proofs:
                    self.assertEqual(merge.returncode, 0, merge.stderr)
                    present = git(clone, "ls-files").splitlines()
                    for name in ("check", "other"):
                        self.assertIn(record_path("reader", f"readers/{name}.py"), present)
                else:
                    self.assertNotEqual(merge.returncode, 0)
                    self.assertEqual(git(clone, "diff", "--name-only", "--diff-filter=U").strip(),
                                     "tools/ci-inputs.json")
        scenario(False)
        scenario(True)


if __name__ == "__main__":
    unittest.main()
