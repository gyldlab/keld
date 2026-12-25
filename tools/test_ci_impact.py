"""PR range, evidence and exact native selection contracts."""
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import ci_impact as impact


class IncrementalTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.enterContext(patch.dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1"))
        for key in subprocess.check_output(["git", "rev-parse", "--local-env-vars"], text=True).splitlines():
            os.environ.pop(key, None)
        self.git("init", "-q")
        self.git("config", "maintenance.auto", "false")
        self.git("config", "user.name", "impact")
        self.git("config", "user.email", "impact@example.invalid")
        (self.root / "tools").mkdir()
        self.a = "crates/a/tests/first.rs"
        self.b = "crates/b/tests/second.rs"
        policy = {"schema": "keld.ci-inputs/v2", "known_inputs": ["crates/*", "docs/*"],
                  "reader_sets": {"source":{"patterns":["crates/reader.rs"]}},
                  "consumers":[{"inputs":[], "test_inputs":["crates/*"],
                                "reader_set":"source","outputs":["input_registry","input_rust"]}],
                  "test_targets":{"a":{"path":self.a}, "b":{"path":self.b}}}
        self.other = "crates/b/tests/reader.rs"
        reviewed = self.commit({self.a:"assert_eq!(n, 1);", self.b:"assert_eq!(m, 2);",
                                "Cargo.lock":"shared", "crates/guard/src/lib.rs":"pub fn guard() {}",
                                "crates/guard/Cargo.toml":'[package]\nname="guard"\nversion="0.1.0"\n'})
        policy["reuse_review"] = {"commit": reviewed, "inputs": ["crates/guard/src", "Cargo.lock"]}
        policy["reusable_tests"] = ["a", "b"]
        self.base = self.commit({self.other:"old read",
                                 "tools/ci-inputs.json":json.dumps(policy)})
        self.first = self.commit({self.a:"assert_eq!(n, 3);"})
        self.second = self.commit({self.b:"assert_eq!(m, 4);"})
        self.old_merge = self.git("commit-tree", self.first + "^{tree}", "-p", self.base, "-p", self.first, "-m", "preview")
        self.repo = "example/project"
        self.event = {"action":"synchronize", "before":self.first, "number":12,
                      "pull_request":{"head":{"repo":{"full_name":self.repo}, "sha":self.second},
                                      "base":{"ref":"main","sha":self.base,"repo":{"full_name":self.repo}}}}
        self.run = {"created_at":datetime.now(timezone.utc).isoformat(), "id":37, "event":"pull_request", "head_sha":self.first, "status":"completed",
                    "path":".github/workflows/ci.yml", "run_attempt":1, "conclusion":"success",
                    "display_title":f"CI PR 12 {self.old_merge}", "head_repository":{"full_name":self.repo},
                    "pull_requests":[{"number":12, "base":{"ref":"main"}}]}
        self.preview = {"sha":self.old_merge, "parents":[{"sha":self.base},{"sha":self.first}],
                        "tree":{"sha":self.git("rev-parse",self.first+"^{tree}")}}

        self.job = {"name":"CI required", "run_id":37, "run_attempt":1, "status":"completed",
                    "conclusion":"success","head_sha":self.first}

        self.native_jobs = [dict(self.job, name=f"clippy + test ({platform})",
                                 steps=[{"status":"completed","conclusion":"success","name":step}
                                        for step in ("test", "Keld fresh " + "a"*64)])
                            for platform in impact.ci_inputs.NATIVE_PLATFORMS.values()]

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root, text=True).strip()

    def commit(self, files):
        for path,text in files.items():
            dest = self.root / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(text)
        self.git("add", ".")
        self.git("commit", "-qm", "change")
        return self.git("rev-parse", "HEAD")

    def provider(self, url):
        if "/runs?" in url:
            return {"total_count":1, "workflow_runs":[self.run]}
        if "/jobs?" in url:
            return {"total_count":1+len(self.native_jobs), "jobs":[self.job,*self.native_jobs]}
        self.assertTrue(url.endswith("/git/commits/" + self.old_merge))
        return self.preview

    def prior(self, **overrides):
        with patch.dict(self.run, overrides):
            return impact.previous(self.root, self.event, self.repo, self.base, self.second, self.provider)

    def plan(self, get=None):
        path = self.root / ".git" / "event.json"
        path.write_text(json.dumps(self.event))
        return impact.plan(self.root, self.base, self.second, self.second, {
            "GITHUB_EVENT_PATH":str(path), "GITHUB_RUN_ATTEMPT":"1", "GITHUB_REPOSITORY":self.repo,
            "KELD_CI_PR":"12"}, get or self.provider)

    def test_first_pr_then_second_test_and_failed_runs(self):
        with patch.dict(self.event, action="opened"):
            self.assertEqual(self.plan(), ({},"a b"))
        prior, scope = self.plan()
        self.assertEqual(scope, "a b")
        self.assertEqual(prior["tree"], self.preview["tree"]["sha"])
        self.assertEqual(prior["jobs"]["macos-latest"], ["a"*64])
        for outcome in ("failure","skipped","cancelled",None):
            with self.subTest(outcome=outcome), patch.dict(self.job, conclusion=outcome):
                self.assertEqual(self.plan(), ({},"a b"))
        def offline(url):
            raise TimeoutError()
        self.assertEqual(self.plan(offline), ({},"a b"))
        self.assertEqual(self.plan(lambda _: {}), ({},"a b"))

    def test_earlier_unreviewed_reader_prevents_focused_followup(self):
        self.git("checkout", "-q", "--detach", self.base)
        self.first = self.commit({self.other:'assert_eq!(include_str!("second.rs"), "two");'})
        self.second = self.commit({self.b:"different"})
        self.old_merge = self.git("commit-tree", self.first+"^{tree}", "-p", self.base, "-p", self.first, "-m", "old")
        self.event["before"] = self.first
        self.event["pull_request"]["head"]["sha"] = self.second
        self.job["head_sha"] = self.first
        self.run.update(head_sha=self.first,display_title=f"CI PR 12 {self.old_merge}")
        self.preview.update(sha=self.old_merge, parents=[{"sha":self.base},{"sha":self.first}],
                            tree={"sha":self.git("rev-parse",self.first+"^{tree}")})
        self.assertEqual(self.plan(), ({},""))

    def test_new_base_invalidates_previous_test_ownership(self):
        for path in (self.a, "crates/guard/src/lib.rs", "Cargo.lock"):
            with self.subTest(path=path):
                self.git("checkout", "-q", "--detach", self.base)
                drift = self.commit({path: 'include_str!("second.rs"); assert_eq!(n, 1);'})
                earlier = self.commit({self.b: "assert_eq!(m, 100);"})
                self.assertFalse(impact.independent(self.root, drift, earlier))

    def test_reviewed_file_can_gain_a_reader(self):
        self.git("checkout", "-q", "--detach", self.base)
        prior = self.commit({self.a:'assert!(!include_str!("../b/tests/second.rs").is_empty());'})
        self.assertFalse(impact.independent(self.root, self.base, prior))

    @unittest.skipUnless(os.name == "posix" and shutil.which("cargo") and shutil.which("jq"),
                         "real Cargo and Bash route requires Unix tooling")
    def test_workflow_keeps_native_discovery_and_security_on_followup(self):
        router = Path(__file__).with_name("ci_changes.sh").resolve()
        fixture = self.root / ".git"
        for package in ("a", "b", "keld-cli"):
            directory = self.root / "crates" / package
            (directory / "src").mkdir(parents=True)
            (directory / "src/lib.rs").write_text("")
            (directory / "Cargo.toml").write_text(
                f'[package]\nname = "{package}"\nversion = "0.1.0"\nedition = "2021"\n')
        (self.root / "Cargo.toml").write_text('[workspace]\nmembers = ["crates/*"]\nresolver = "2"\n')
        # Stub only provider transport. The router sees real Git trees,
        # actual event bytes, the Cargo graph and the reviewed test policy.
        curl = fixture / "curl"
        curl.write_text("""#!/bin/sh
# The lookup token arrives only via stdin, never via child argv or env.
test -z "$KELD_CI_LOOKUP_TOKEN" || exit 5
case "$*" in *fixture-credential*) exit 6 ;; esac
read -r header
test "$header" = "Authorization: Bearer fixture-credential" || exit 7
for arg in "$@"; do url="$arg"; done
case "$url" in
  */ci.yml/runs*) cat .git/runs ;;
  */37/jobs*) cat .git/jobs ;;
  */git/commits/*) cat .git/preview ;;
  *) exit 2 ;;
esac
""")
        curl.chmod(0o755)
        (fixture / "event").write_text(json.dumps(self.event))
        (fixture / "runs").write_text(json.dumps(self.provider("/runs?")))
        (fixture / "preview").write_text(json.dumps(self.preview))
        tested = self.git("commit-tree", self.second+"^{tree}", "-p", self.base,
                          "-p", self.second, "-m", "preview")
        self.git("checkout", "-q", "--detach", tested)
        env = os.environ | {"KELD_CI_EVENT_NAME":"pull_request", "KELD_CI_BASE_SHA":self.base,
                            "KELD_CI_HEAD_SHA":self.second, "KELD_CI_PR":"12", "GITHUB_SHA":tested,
                            "GITHUB_EVENT_PATH":str(fixture/"event"), "GITHUB_RUN_ATTEMPT":"1",
                            "GITHUB_REPOSITORY":self.repo, "GITHUB_OUTPUT":"",
                            "KELD_CI_LOOKUP_TOKEN":"fixture-credential",
                            "PATH":str(fixture)+os.pathsep+os.environ["PATH"]}
        for status in ("success", "cancelled"):
            with self.subTest(status=status):
                self.job["conclusion"] = status
                (fixture / "jobs").write_text(json.dumps(self.provider("/jobs?")))
                output = subprocess.check_output(["bash", str(router), "github"], cwd=self.root,
                                                 text=True, env=env)
                result = dict(line.split("=",1) for line in output.splitlines())
                self.assertEqual(result["test_focus"], "a b")
                self.assertEqual(result["packages"], "a b keld-cli")
                self.assertEqual(result["ubuntu_packages"], "a b keld-cli")
                self.assertEqual(bool(json.loads(result["test_proofs"])), status == "success")
                self.assertEqual(result["codeql_rust"], "true")
                self.assertEqual(result["gui"], "false")

    def test_global_or_membership_change_forces_current_pr(self):
        for path in ("Cargo.lock", "crates/a/tests/new.rs", ".github/workflows/ci.yml"):
            with self.subTest(path=path):
                self.git("checkout", "-q", "--detach", self.second)
                tip = self.commit({path:"invalidates reuse"})
                self.assertFalse(impact.supported(self.root,self.base,tip))

    def test_ordinary_reader_requires_active_registered_cases(self):
        policy = impact.ci_inputs.load(Path(__file__).resolve().parents[1])
        readers = policy["registry_tests"]
        selected = [{"binary_id":"keld-cli::"+spec["target"]["name"], "test_name":case}
                    for spec in readers for case in spec["cases"]]
        impact.ci_inputs.check_readers(readers, "keld-cli", "macos-latest", selected)
        for spec in readers:
            name = spec["cases"][0]
            siblings = [case for case in selected if case["test_name"] != name]
            siblings.append({"binary_id":"different", "test_name":name})
            with self.assertRaisesRegex(ValueError, "required reader"):
                impact.ci_inputs.check_readers(readers, "keld-cli", "macos-latest", siblings)

    def test_prior_aggregate_without_native_execution_is_not_evidence(self):
        for changes in ({"steps":[]}, {"conclusion":"skipped"}, {"head_sha":self.second},
                        {"run_attempt":2}, {"status":"in_progress"}):
            with self.subTest(changes=changes), patch.dict(self.native_jobs[0],changes):
                self.assertIsNone(self.prior())
        with patch.dict(self.run, created_at="2020-01-01T00:00:00Z"):
            self.assertIsNone(self.prior())
        self.native_jobs.clear()
        self.assertIsNone(self.prior())

    def test_two_successive_edits(self):
        self.assertEqual(self.git("diff","--name-only",self.base,self.second).splitlines(),[self.a,self.b])
        prior = self.prior()
        tree = prior["tree"]
        self.assertEqual(prior["run"], 37)
        self.assertEqual(self.git("diff","--name-only",tree,self.second),self.b)

    def test_refuse_failed_unrelated_incomplete_or_ambiguous_results(self):
        for changes in ({"conclusion":"cancelled"}, {"conclusion":"failure"}, {"status":"queued"},
                        {"head_sha":self.second}, {"event":"push"}, {"run_attempt":2},
                        {"head_repository":{"full_name":"other/fork"}}, {"pull_requests":[]},
                        {"display_title":f"CI PR 13 {self.old_merge}"}, {"path":"other.yml"}):
            with self.subTest(changes=changes):
                self.assertIsNone(self.prior(**changes))
        self.preview["parents"].reverse()
        self.assertIsNone(self.prior())
        self.preview["parents"].reverse()
        self.preview["tree"]["sha"] = self.git("rev-parse",self.second+"^{tree}")
        self.assertIsNone(self.prior())

    def test_same_tree_rewrite_keeps_fresh_execution(self):
        # Same base, same resulting content, only the parent chain changes.
        self.assertEqual(self.plan()[0]["run"], 37)
        tree = self.git("rev-parse", self.second + "^{tree}")
        self.second = self.git("commit-tree", tree, "-p", self.base, "-m", "squash")
        self.event["pull_request"]["head"]["sha"] = self.second
        self.assertEqual(self.plan(), ({}, "a b"))

    def test_no_reuse_for_first_push_or_unrelated_history(self):
        for overrides in ({"action":"opened"}, {"before":"0"*40}, {"before":self.second}):
            with patch.dict(self.event, overrides):
                self.assertIsNone(self.prior())
        with patch.dict(self.event["pull_request"]["head"]["repo"], full_name="someone/else"):
            self.assertIsNone(self.prior())

    def test_prior_must_match_current_base_repo_and_branch(self):
        for override in ({"ref":"other"}, {"repo":{"full_name":"other/project"}}):
            with patch.dict(self.event["pull_request"]["base"], override):
                self.assertIsNone(self.prior())

    def test_registered_base_reader_widens_but_unrelated_prose_does_not(self):
        self.git("checkout", "-q", "--detach", self.base)
        prose_base = self.commit({"docs/unrelated.md": "unrelated prose"})
        prose_head = self.commit({self.a: "assert_eq!(n, 9);"})
        self.assertEqual(impact.plan(self.root, prose_base, prose_head, prose_head, {}), ({}, "a"))

        self.git("checkout", "-q", "--detach", self.base)
        policy = json.loads((self.root / "tools/ci-inputs.json").read_text())
        policy["reader_sets"]["source"]["patterns"].append(self.other)
        policy["rust_package_inputs"] = {"keld-b": [self.a]}
        reader_base = self.commit({self.other: 'include_str!("../../a/tests/first.rs");',
                                   "tools/ci-inputs.json": json.dumps(policy)})
        head = self.commit({self.a: "assert_eq!(n, 9);"})
        edges = impact.ci_inputs.classify(self.root, [self.a], base=reader_base)
        self.assertTrue(edges["input_package_keld-b"])
        self.assertEqual(impact.plan(self.root, reader_base, head, head, {}), ({}, ""))

    @unittest.skipUnless(os.name == "posix" and shutil.which("cargo") and shutil.which("jq"),
                         "real Cargo and Bash route requires Unix tooling")
    def test_router_includes_registered_base_reader_and_its_dependents(self):
        self.git("checkout", "-q", "--detach", self.base)
        files = {"Cargo.toml": '[workspace]\nmembers=["crates/a","crates/b",'
                 '"crates/upstream","crates/keld-cli"]\nresolver="2"\n'}
        for directory, name, dependencies in (
                ("a", "keld-a", ""), ("b", "keld-b", ""),
                ("upstream", "keld-upstream", '[dependencies]\nkeld-b={path="../b"}\n'),
                ("keld-cli", "keld-cli", "")):
            files[f"crates/{directory}/Cargo.toml"] = (
                f'[package]\nname="{name}"\nversion="0.1.0"\nedition="2021"\n{dependencies}')
            files[f"crates/{directory}/src/lib.rs"] = "pub fn witness() {}\n"
        clean = self.commit(files)

        def route(base):
            head = self.commit({self.a: "assert_eq!(n, 9);"})
            tested = self.git("commit-tree", head + "^{tree}", "-p", base, "-p", head, "-m", "preview")
            self.git("checkout", "-q", "--detach", tested)
            env = os.environ | {"KELD_CI_EVENT_NAME": "pull_request", "KELD_CI_BASE_SHA": base,
                                "KELD_CI_HEAD_SHA": head, "KELD_CI_PR": "12", "GITHUB_SHA": tested,
                                "GITHUB_OUTPUT": "", "GITHUB_RUN_ATTEMPT": "1"}
            output = subprocess.check_output(["bash", str(Path(__file__).with_name("ci_changes.sh")),
                                              "github"], cwd=self.root, text=True, env=env)
            return dict(line.split("=", 1) for line in output.splitlines())

        prose = self.commit({"docs/unrelated.md": "unrelated prose"})
        narrow = route(prose)
        self.assertEqual(narrow["test_focus"], "a")
        self.assertEqual(set(narrow["packages"].split()), {"keld-a", "keld-cli"})

        self.git("checkout", "-q", "--detach", clean)
        policy = json.loads((self.root / "tools/ci-inputs.json").read_text())
        policy["reader_sets"]["source"]["patterns"].append(self.other)
        policy["rust_package_inputs"] = {"keld-b": [self.a]}
        reader = self.commit({self.other: 'include_str!("../../a/tests/first.rs");',
                              "tools/ci-inputs.json": json.dumps(policy)})
        widened = route(reader)
        self.assertNotIn("test_focus", widened)
        self.assertEqual(set(widened["packages"].split()),
                         {"keld-a", "keld-b", "keld-cli", "keld-upstream"})

    def test_platform_case_override_preserves_required_and_inventory_fallback(self):
        reader = "core::reader"
        handover = [f"core::handover::{i}" for i in range(6)]
        common = [reader, *handover]
        spec = {"cases": common, "cases_by_platform": {"macos-latest": [reader]},
                "inventory": {platform: "reviewed" for platform in
                              ("macos-latest", "ubuntu-latest", "windows-latest")}}
        inventory = {"selected": [{"test_name": name} for name in [*common, "unrelated"]],
                     "ignored": [], "filtered": [], "undiscovered_suites": []}
        with patch.object(impact, "target_digest", return_value="reviewed"):
            self.assertEqual(impact.selection({}, inventory, spec, "macos-latest", "v"), {reader})
            for platform in ("ubuntu-latest", "windows-latest"):
                self.assertEqual(impact.selection({}, inventory, spec, platform, "v"), set(common))
            inventory["selected"] = [x for x in inventory["selected"] if x["test_name"] != handover[0]]
            with self.assertRaisesRegex(ValueError, "required native test"):
                impact.selection({}, inventory, spec, "ubuntu-latest", "v")
            inventory["ignored"].append({"test_name": handover[0]})
            with self.assertRaisesRegex(ValueError, "required native test"):
                impact.selection({}, inventory, spec, "windows-latest", "v")
            inventory["selected"].append({"test_name": handover[0]})
            inventory["ignored"].clear()
        with patch.object(impact, "target_digest", return_value="drifted"):
            self.assertEqual(impact.selection({}, inventory, spec, "macos-latest", "v"),
                             set(common) | {"unrelated"})

    def test_platform_case_overrides_are_for_targets_only(self):
        policy_path = self.root / "tools/ci-inputs.json"
        policy = json.loads(policy_path.read_text())
        overrides = {"macos-latest": ["mac_case"]}
        policy["test_targets"]["a"]["cases_by_platform"] = overrides
        reader = {"package": "keld-cli", "target": {"kind": "test", "name": "reader"},
                  "cases": ["common_case"]}
        policy["registry_tests"] = [reader]
        policy_path.write_text(json.dumps(policy))
        loaded = impact.ci_inputs.load(self.root)
        self.assertEqual(loaded["test_targets"]["a"]["cases_by_platform"], overrides)
        for value in (overrides, {}):
            with self.subTest(value=value):
                reader["cases_by_platform"] = value
                policy_path.write_text(json.dumps(policy))
                with self.assertRaisesRegex(ValueError, "registry_tests.*cases_by_platform"):
                    impact.ci_inputs.load(self.root)

    def test_malformed_platform_overrides_fail_closed(self):
        policy_path = self.root / "tools/ci-inputs.json"
        original = json.loads(policy_path.read_text())
        for overrides in ([], {"not-a-platform": ["case"]}, {"macos-latest": []},
                          {"macos-latest": "case"}):
            with self.subTest(overrides=overrides):
                policy = json.loads(json.dumps(original))
                policy["test_targets"]["a"]["cases_by_platform"] = overrides
                policy_path.write_text(json.dumps(policy))
                with self.assertRaises(ValueError):
                    impact.ci_inputs.load(self.root)

    def test_only_known_test_owners_narrow(self):
        root = Path(__file__).resolve().parents[1]
        core = "crates/keld-core/src/app_session/tests/handover_quit_deadline.rs"
        mac = "crates/keld-runtime/tests/macos_host_death_guardian/witness.rs"
        echo = "crates/keld-ipc/tests/echo_unicode.rs"
        self.assertEqual(impact.focus(root, [echo, mac]), "echo runtime")
        self.assertEqual(impact.focus(root, [core]), "core")
        self.assertEqual(impact.focus(root, [core, mac]), "core runtime")
        for extra in ["Cargo.lock", "crates/keld-core/src/lib.rs", "unknown.test.rs"]:
            self.assertEqual(impact.focus(root, [mac, extra]), "")

if __name__ == "__main__":
    unittest.main()
