"""Offline proposal checks; no GitHub, product builds or native tests."""
from copy import deepcopy
import errno
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import t3_advisory_run as run

class RepositoryBoundaryFixtures(unittest.TestCase):
    def test_advisory_is_a_proposal_not_an_active_workflow(self):
        folder = Path(__file__).resolve().parent
        self.assertTrue((folder / "tia-advisory-core-leaf.yml.proposal").is_file())
        workflows = folder.parents[2] / ".github" / "workflows"
        self.assertTrue((workflows / "ci.yml").is_file())
        for path in workflows.iterdir():
            if path.suffix in {".yml", ".yaml"}:
                self.assertNotIn("t3_advisory_run.py", path.read_text(encoding="utf-8"), str(path))


class LocalIpcPreflightFixtures(unittest.TestCase):
    def test_linux_checks_listener_and_cleans_up(self):
        with tempfile.TemporaryDirectory() as parent, patch.dict(os.environ, TMPDIR=parent), \
                patch.object(run.socket, "socket") as make_socket:
            listener = make_socket.return_value.__enter__.return_value
            run.preflight_local_ipc("ubuntu-latest")
            make_socket.assert_called_once_with(run.socket.AF_UNIX, run.socket.SOCK_STREAM)
            endpoint = Path(listener.bind.call_args.args[0])
            self.assertEqual((endpoint.parent.parent, endpoint.name), (Path(parent), "app.sock"))
            listener.listen.assert_called_once_with(1)
            listener.setblocking.assert_called_once_with(False)
            self.assertFalse(endpoint.parent.exists())

    def test_linux_denial_stops_before_dependency_setup(self):
        with tempfile.TemporaryDirectory() as parent, patch.dict(os.environ, TMPDIR=parent), \
                patch.object(run.socket, "socket") as make_socket, \
                patch.object(run, "run_command") as command:
            listener = make_socket.return_value.__enter__.return_value
            listener.bind.side_effect = OSError(errno.EPERM, "fixture denial")
            with self.assertRaisesRegex(ValueError, r"local IPC listener \(errno 1\)"):
                run.prepare_dependencies(Path(parent), "ubuntu-latest")
            command.assert_not_called()
            self.assertEqual(list(Path(parent).iterdir()), [])

    def test_other_platform_does_not_use_linux_pathname_probe(self):
        with patch.object(run.socket, "socket") as make_socket:
            run.preflight_local_ipc("windows-latest")
            run.preflight_local_ipc("macos-latest")
            make_socket.assert_not_called()


class ApprovalFixtures(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(prefix="tia-advisory-approval-fixture-")
        self.addCleanup(t.cleanup)
        self.event = Path(t.name) / "dispatch-fixture.json"
        self.subject = {"pr": 12, "base": "a"*40, "head": "b"*40, "preview": "c"*40,
                        "tree": "d"*40, "preimage": "e"*40, "postimage": "f"*40}
        repo = {"full_name": "gyldlab/keld", "private": False}
        self.event.write_text(json.dumps({"repository":repo, "inputs":{"subject":json.dumps(self.subject)}}))
        self.env = {"GITHUB_REPOSITORY":"gyldlab/keld","GITHUB_ACTIONS":"true","RUNNER_ENVIRONMENT":"github-hosted",
                    "GITHUB_EVENT_NAME":"workflow_dispatch","GITHUB_REF":"refs/heads/main","GITHUB_JOB":"tia-advisory-core-leaf",
                    "GITHUB_RUN_ID":"7","GITHUB_RUN_ATTEMPT":"1","GITHUB_SHA":self.subject["base"],
                    "GITHUB_WORKFLOW_SHA":"a"*40, "GITHUB_EVENT_PATH":str(self.event),
                    "GITHUB_WORKFLOW_REF":"gyldlab/keld/.github/workflows/tia-advisory-core-leaf.yml@refs/heads/main"}
        self.workflow_run = {"id":7,"run_attempt":1,"event":"workflow_dispatch","head_branch":"main",
                             "head_sha":self.subject["base"],"path":run.WORKFLOW,
                             "actor":{"id":1},"triggering_actor":{"id":1}}
        self.rule = {"type":"required_reviewers", "prevent_self_review":True,
                     "reviewers":[{"type":"User","reviewer":{"id":4}},{"type":"User","reviewer":{"id":1}}]}
        self.environment = {"name":"tia-advisory","id":17,"protection_rules":[self.rule]}
        self.public_pr = {"number":12, "base":{"sha":self.subject["base"],"ref":"main","repo":repo},
                          "head":{"sha":self.subject["head"],"repo":repo},
                          "merge_commit_sha":self.subject["preview"],"user":{"id":2},
                          "state":"open","merged":False,"mergeable":True}
        self.comment = run.agreement(self.subject,self.workflow_run,"a"*40,self.environment)
        self.responses = {"environments/tia-advisory":self.environment,
            "actions/runs/7/attempts/1":self.workflow_run,
            "git/ref/heads/main":{"object":{"sha":self.subject["base"]}},
            "pulls/12":self.public_pr,
            "actions/runs/7/approvals":[{"state":"approved","user":{"id":4},"comment":self.comment,
                                        "environments":[{"id":17,"name":"tia-advisory"}]}]}

    def check(self, preflight=False):
        env = {**self.env, "GITHUB_JOB":"tia-advisory-preflight"} if preflight else self.env
        return run.reviewed_dispatch(env, preflight, fetch=self.responses.__getitem__)

    def test_first_attempt_exact_subject_and_review_pass(self):
        self.assertEqual(self.check(),(self.subject,self.comment))

    def test_preflight_needs_protection_but_not_approval_yet(self):
        del self.responses["actions/runs/7/approvals"]
        self.assertEqual(self.check(preflight=True),(self.subject,self.comment))

    def test_env_missing_blocks_preflight(self):
        del self.responses["environments/tia-advisory"]
        with self.assertRaises(KeyError):
            self.check(preflight=True)

    def test_unprotected_or_self_review_env_refused(self):
        self.rule["prevent_self_review"] = False
        with self.assertRaisesRegex(ValueError,"prevent self-approval"):
            self.check()

    def test_wrong_or_missing_approval_different_subject_refused(self):
        rows=self.responses["actions/runs/7/approvals"]
        rows[0]["comment"]="KELD-TIA-APPROVE-SHA256 " + "0"*64
        with self.assertRaisesRegex(ValueError,"was not proved"):
            self.check()
        rows.clear()
        with self.assertRaisesRegex(ValueError,"was not proved"):
            self.check()

    def test_requester_or_PR_author_cannot_approve(self):
        rows=self.responses["actions/runs/7/approvals"]
        for id in (1,2):
            rows[0]["user"]["id"]=id
            self.rule["reviewers"].append({"type":"User","reviewer":{"id":id}})
            with self.subTest(id=id),self.assertRaisesRegex(ValueError,"was not proved"):
                self.check()

    def test_unknown_or_different_environment_approval_refused(self):
        self.responses["actions/runs/7/approvals"][0]["environments"][0]["id"]=18
        with self.assertRaisesRegex(ValueError,"was not proved"):
            self.check()

    def test_rerun_or_moved_main_refused(self):
        self.env["GITHUB_RUN_ATTEMPT"]="2"
        with self.assertRaisesRegex(ValueError,"first provider attempt"):
            self.check()
        self.env["GITHUB_RUN_ATTEMPT"]="1"
        self.responses["git/ref/heads/main"]["object"]["sha"]="9"*40
        with self.assertRaisesRegex(ValueError,"main moved"):
            self.check()

    def test_moved_pr_preview_refused_even_with_matching_approval(self):
        self.public_pr["merge_commit_sha"]="9"*40
        with self.assertRaisesRegex(ValueError,"provider PR moved"):
            self.check()

class PublicSummaryFixtures(unittest.TestCase):
    def summary(self):
        pairs=[{"package":pkg,"kind":kind,"target":target,"target_passed":1,"target_ignored":0,
                 "full_receipt_sha256":"0"*64,"target_receipt_sha256":"1"*64,
                "full_invocation_sha256":"2"*64,"target_invocation_sha256":"3"*64}
               for pkg,kind,target in sorted(run.consumer.UNITS)]
        return {"schema":"keld.t3-public-advisory-summary/v1","platform":"ubuntu-latest","pairs":pairs,
                "candidate":{k:"a"*40 for k in ("base_commit","source_head","tested_commit","tested_tree")},
                "origin_authenticated":False,"required_check_authority":False,
                "reuse":{"admissible":False},"independent_replay_available":False}

    def test_only_fixed_counts_digests_and_ids_are_emitted(self):
        e=run.bounded_summary(self.summary())
        self.assertNotIn("compiler",e)
        self.assertNotIn("env",e)
        self.assertLess(len(e),4096)
        self.assertFalse(json.loads(e)["independent_replay_available"])

    def test_reject_freeform_and_unknown_targets(self):
        for k,v in (("native_compiler_env","do not emit"),("target","arbitrary test"),
                    ("target_passed",True),("full_receipt_sha256","raw bytes")):
            with self.subTest(k=k), self.assertRaises(ValueError):
                q=self.summary()
                q["pairs"][0][k]=v
                run.bounded_summary(q)

    def test_no_partial_or_authorizing_summary(self):
        q=self.summary()
        q["pairs"].pop()
        with self.assertRaisesRegex(ValueError,"incomplete advisory"):
            run.bounded_summary(q)
        q=self.summary()
        q["required_check_authority"]=True
        with self.assertRaisesRegex(ValueError,"cannot grant authority"):
            run.bounded_summary(q)

class ComparatorBoundaryFixtures(unittest.TestCase):
    def test_stock_adapter_shape_is_exactly_five_entries(self):
        self.assertEqual(set(run.consumer.ADAPTERS), {"ci_validation_run.py", "ci_validation_receipt.py",
                         "ci_inputs.py", "ci_validation_plan.py", "ci_validation_build_inputs.py"})
        adapter = {k: "0"*64 for k in run.consumer.ADAPTERS}
        base = {"commit":"a"*40, "committed_tree":"b"*40, "dirty":False}
        meta = {"candidate":base, "platform":{"os":"linux","architecture":"fixture"}, "origin":{},
                "rustc":"rustc 1.99.1 (fixture)", "nextest":"cargo-nextest 0.9.149 (fixture)",
                "adapter_sha256":dict(adapter)}
        identity = {"tested_commit":base["commit"], "tested_tree":base["committed_tree"]}
        run.consumer.matching_invocation(meta, "ubuntu-latest", {}, identity, adapter)
        meta["adapter_sha256"]["not_stock.py"] = "9"*64
        with self.assertRaisesRegex(ValueError, "different stock adapter"):
            run.consumer.matching_invocation(meta, "ubuntu-latest", {}, identity, adapter)

    def test_staged_receipt_and_native_reports_are_independent_copies(self):
        with tempfile.TemporaryDirectory(prefix="tia-advisory-fixture-") as t:
            root = Path(t)
            source = root / "original"
            source.mkdir()
            payloads = {
                "receipt.json": b'{"invocation":{"fixture":true}}',
                "invocation.json": b'{"fixture":true}',
                "inventory.json": b"inventory",
                "junit.xml": b"junit",
                "reporting.toml": b"reporting",
                "build-inputs.json": b"build inputs",
            }
            for name, data in payloads.items():
                (source / name).write_bytes(data)
            (source / "diagnostic.log").write_bytes(b"not evidence")
            staged = run.consumer.stage_leg(source, root / "private" / "full")
            self.assertEqual({p.name: p.read_bytes() for p in staged.iterdir()}, payloads)
            self.assertNotEqual((source / "receipt.json").stat().st_ino,
                                (staged / "receipt.json").stat().st_ino)

    def test_target_stage_includes_archive_but_full_stage_does_not(self):
        with tempfile.TemporaryDirectory(prefix="tia-advisory-fixture-") as t:
            root = Path(t)
            source = root / "original"
            source.mkdir()
            for name in ("receipt.json", "invocation.json", "inventory.json", "junit.xml",
                         "reporting.toml", "build-inputs.json"):
                (source / name).write_bytes(b"fixture")
            archive = "target-archive.tar.zst"
            with self.assertRaisesRegex(ValueError, "missing or linked advisory evidence"):
                run.consumer.stage_leg(source, root / "incomplete", target_archive=True)
            (source / archive).write_bytes(b"private archive fixture")
            full = run.consumer.stage_leg(source, root / "full")
            target = run.consumer.stage_leg(source, root / "target", target_archive=True)
            self.assertFalse((full / archive).exists())
            self.assertEqual((target / archive).read_bytes(), (source / archive).read_bytes())

    def test_public_pair_uses_each_stock_observation_digest(self):
        full = {"evidence_sha256": {"receipt": "a"*64, "invocation": "b"*64}}
        target = {"evidence_sha256": {"receipt": "c"*64, "invocation": "d"*64}}
        self.assertEqual(run.consumer.bound_digests(full, target), {
            "full_receipt_sha256": "a"*64, "full_invocation_sha256": "b"*64,
            "target_receipt_sha256": "c"*64, "target_invocation_sha256": "d"*64,
        })

if __name__ == "__main__":
    unittest.main()
