"""PR range, evidence and exact native selection contracts."""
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
        self.base = self.commit({self.a:"assert_eq!(n, 1);", self.b:"assert_eq!(m, 2);", self.other:"old read", "Cargo.lock":"shared",
                                 "tools/ci-inputs.json":json.dumps(policy)})
        self.first = self.commit({self.a:"assert_eq!(n, 3);"})
        self.second = self.commit({self.b:"assert_eq!(m, 4);"})
        self.old_merge = self.git("commit-tree", self.first + "^{tree}", "-p", self.base, "-p", self.first, "-m", "preview")
        self.repo = "example/project"
        self.event = {"action":"synchronize", "before":self.first, "number":12,
                      "pull_request":{"head":{"repo":{"full_name":self.repo}, "sha":self.second},
                                      "base":{"ref":"main","sha":self.base}}}
        self.run = {"id":37, "event":"pull_request", "head_sha":self.first, "status":"completed",
                    "path":".github/workflows/ci.yml", "run_attempt":1, "conclusion":"success",
                    "display_title":f"CI PR 12 {self.old_merge}", "head_repository":{"full_name":self.repo},
                    "pull_requests":[{"number":12, "base":{"ref":"main"}}]}
        self.preview = {"sha":self.old_merge, "parents":[{"sha":self.base},{"sha":self.first}],
                        "tree":{"sha":self.git("rev-parse",self.first+"^{tree}")}}

        self.job = {"name":"CI required", "run_id":37, "run_attempt":1, "status":"completed",
                    "conclusion":"success","head_sha":self.first}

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
            return {"total_count":1, "jobs":[self.job]}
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
            self.assertEqual(self.plan(), (self.base,"a b"))
        self.assertEqual(self.plan(), (self.preview["tree"]["sha"], "b"))
        for outcome in ("failure","skipped","cancelled",None):
            with self.subTest(outcome=outcome), patch.dict(self.job, conclusion=outcome):
                self.assertEqual(self.plan(), (self.base,"a b"))
        def offline(url):
            raise TimeoutError()
        self.assertEqual(self.plan(offline), (self.base,"a b"))
        self.assertEqual(self.plan(lambda _: {}), (self.base,"a b"))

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
        self.assertEqual(self.plan(), (self.base,""))

    def test_reviewed_file_can_gain_a_reader(self):
        self.git("checkout", "-q", "--detach", self.base)
        prior = self.commit({self.a:'assert!(!include_str!("../b/tests/second.rs").is_empty());'})
        current = self.commit({self.b:"different"})
        self.assertFalse(impact.independent(self.root, self.base, prior, current))
        self.assertTrue(impact.independent(self.root, self.base, prior, prior))

    @unittest.skipUnless(os.name == "posix" and shutil.which("cargo") and shutil.which("jq"),
                         "real Cargo and Bash route requires Unix tooling")
    def test_workflow_routes_only_second_binary_and_keeps_security(self):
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
                            "PATH":str(fixture)+os.pathsep+os.environ["PATH"]}
        for status, expected, packages in (("success","b","b keld-cli"),
                                           ("cancelled","a b","a b keld-cli")):
            with self.subTest(status=status):
                self.job["conclusion"] = status
                (fixture / "jobs").write_text(json.dumps(self.provider("/jobs?")))
                output = subprocess.check_output(["bash", str(router), "github"], cwd=self.root,
                                                 text=True, env=env)
                result = dict(line.split("=",1) for line in output.splitlines())
                self.assertEqual(result["test_focus"], expected)
                self.assertEqual(result["packages"], packages)
                self.assertEqual(result["ubuntu_packages"], packages)
                self.assertEqual(result["codeql_rust"], "true")
                self.assertEqual(result["gui"], "false")

    def test_global_or_membership_change_forces_current_pr(self):
        for path in ("Cargo.lock", "crates/a/tests/new.rs", ".github/workflows/ci.yml"):
            with self.subTest(path=path):
                self.git("checkout", "-q", "--detach", self.second)
                tip = self.commit({path:"invalidates reuse"})
                self.assertFalse(impact.supported(self.root,self.base,tip))

    def test_two_successive_edits(self):
        self.assertEqual(self.git("diff","--name-only",self.base,self.second).splitlines(),[self.a,self.b])
        tree, number = self.prior()
        self.assertEqual(number, 37)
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

    def test_no_reuse_for_first_push_or_unrelated_history(self):
        for overrides in ({"action":"opened"}, {"before":"0"*40}, {"before":self.second}):
            with patch.dict(self.event, overrides):
                self.assertIsNone(self.prior())
        with patch.dict(self.event["pull_request"]["head"]["repo"], full_name="someone/else"):
            self.assertIsNone(self.prior())

    def test_only_known_test_owners_narrow(self):
        root = Path(__file__).resolve().parents[1]
        core = "crates/keld-core/src/app_session/tests/handover_quit_deadline.rs"
        mac = "crates/keld-runtime/tests/macos_host_death_guardian/witness.rs"
        self.assertEqual(impact.focus(root, [core,mac]), "core runtime")
        for extra in ["Cargo.lock", "crates/keld-core/src/lib.rs", "unknown.test.rs"]:
            self.assertEqual(impact.focus(root, [core, extra]), "")

if __name__ == "__main__":
    unittest.main()
