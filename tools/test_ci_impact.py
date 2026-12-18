"""PR range, evidence and exact native selection contracts."""
import json
import os
from pathlib import Path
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
        self.a = "crates/a/tests/first.rs"
        self.b = "crates/b/tests/second.rs"
        self.base = self.commit({self.a:"one", self.b:"two", "Cargo.lock":"shared"})
        self.first = self.commit({self.a:"first change"})
        self.second = self.commit({self.b:"second change"})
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

    def prior(self, **overrides):
        def get(url):
            if "/runs?" in url:
                return {"total_count":1, "workflow_runs":[self.run | overrides]}
            self.assertTrue(url.endswith("/git/commits/" + self.old_merge))
            return self.preview
        return impact.previous(self.root, self.event, self.repo, self.base, self.second, get)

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
