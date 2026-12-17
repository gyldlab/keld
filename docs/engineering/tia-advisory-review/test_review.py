"""Offline proposal checks; no GitHub, product builds or native tests."""
from copy import deepcopy
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import t3_advisory_run as run

class LockRefusals(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(prefix="t3-advisory-fixture-")
        self.addCleanup(t.cleanup)
        self.event = Path(t.name) / "fixture-event.json"
        self.repo = "fixture-org/private-advisory-harness"
        self.event_doc = {"repository": {"full_name": self.repo, "private": True}}
        self.event.write_text(json.dumps(self.event_doc))
        self.lock = {"schema": "keld.private-t3-advisory-lock/v1", "enabled": True,
                     "harness_repository": self.repo, "pr": 1, "base": "c" * 40,
                     "head": "a" * 40, "preview": "b" * 40, "tree": "d" * 40,
                     "preimage": "e" * 40, "postimage": "f" * 40}
        self.env = {"GITHUB_REPOSITORY": self.repo, "GITHUB_ACTIONS": "true",
                    "RUNNER_ENVIRONMENT": "github-hosted", "GITHUB_EVENT_NAME": "workflow_dispatch",
                    "GITHUB_REF": "refs/heads/main", "GITHUB_JOB": "tia-advisory-core-leaf",
                    "GITHUB_RUN_ID": "1", "GITHUB_RUN_ATTEMPT": "1",
                    "GITHUB_WORKFLOW_SHA": "f" * 40, "GITHUB_EVENT_PATH": str(self.event)}

    def test_consistent_fixture_lock_only(self):
        self.assertEqual(run.lock_file(self.lock, self.env), self.lock)

    def test_published_proposal_lock_is_disabled(self):
        q=json.loads((Path(__file__).parent / "subject-lock.review.json").read_text())
        self.assertFalse(q["enabled"])
        self.assertIsNone(q["pr"])
        with self.assertRaisesRegex(ValueError, "disabled pending"):
            run.lock_file(q, self.env)

    def test_malformed_base_or_candidate_tree_refused(self):
        for key in ("base", "tree"):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, "valid reviewed Git object lock"):
                run.lock_file({**self.lock, key: "not-a-git-object"}, self.env)

    def test_unpublished_or_unpinned_preview_refused(self):
        for value in (None, "", "refs/pull/1/merge", self.lock["head"]):
            with self.subTest(value=value), self.assertRaisesRegex(ValueError, "valid reviewed Git object lock"):
                run.lock_file({**self.lock, "preview":value}, self.env)

    def provider_fixture(self):
        subject = {"full_name": "gyldlab/keld"}
        return {"number": self.lock["pr"], "base": {"sha": self.lock["base"], "ref": "main", "repo": subject},
                "head": {"sha": self.lock["head"], "repo": subject}, "merge_commit_sha": self.lock["preview"],
                "state": "open", "merged": False, "mergeable": True}

    def test_provider_exact_ref_view_accepted_without_authority(self):
        self.assertIsNone(run.verify_provider_view(self.lock,self.provider_fixture()))

    def test_provider_moved_refs_refused(self):
        for field in ("base", "head", "preview"):
            view=self.provider_fixture()
            if field=="preview":
                view["merge_commit_sha"]="0"*40
            else:
                view[field]["sha"]="0"*40
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, "provider PR moved"):
                run.verify_provider_view(self.lock,view)

    def test_provider_unknown_or_closed_merge_ref_refused(self):
        for key,value in (("mergeable",None),("state","closed"),("merged",True)):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, "provider PR moved"):
                run.verify_provider_view(self.lock,{**self.provider_fixture(),key:value})

    def test_production_repo_cannot_be_a_harness(self):
        with self.assertRaisesRegex(ValueError, "separate harness"):
            run.lock_file({**self.lock,"harness_repository":"GyldLab/KELD"},
                          {**self.env,"GITHUB_REPOSITORY":"GyldLab/KELD"})

    def test_public_harness_cannot_export_archives(self):
        self.event_doc["repository"]["private"]=False
        self.event.write_text(json.dumps(self.event_doc))
        with self.assertRaisesRegex(ValueError,"private independently reviewed"):
            run.lock_file(self.lock,self.env)

    def test_local_self_hosted_or_required_job_refused(self):
        for key,value in (("GITHUB_ACTIONS","false"),("RUNNER_ENVIRONMENT","self-hosted"),
                          ("GITHUB_JOB","check"),("GITHUB_EVENT_NAME","pull_request_target")):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, "separate reviewed stock"):
                run.lock_file(self.lock,{**self.env,key:value})

    def test_retry_override_refused(self):
        with self.assertRaisesRegex(ValueError, "ambient retry override"):
            run.lock_file(self.lock,{**self.env,"NEXTEST_RETRIES":"2"})

    def test_no_token_inside_test_work(self):
        for k in run.SECRET_ENV:
            with self.subTest(key=k), self.assertRaisesRegex(ValueError, "must not receive credentials"):
                run.lock_file(self.lock,{**self.env,k:"fixture_not_a_real_secret"})

class RetentionFixtures(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(prefix="t3-advisory-retention-")
        self.addCleanup(t.cleanup)
        self.output = Path(t.name).resolve()
        self.work = self.output / "receipt-work"
        self.legs = [("full", p) for p in ("keld-core", "keld-cli")]
        self.legs.extend(("targets", *u) for u in sorted(run.consumer.UNITS))
        for k in self.legs:
            d = self.work.joinpath(*k)
            d.mkdir(parents=True)
            for f in run.FILES:
                (d / f).write_text("FIXTURE, not evidence")
        x = self.work / "unexpected"
        x.mkdir()
        (x / "receipt.json").write_text("unrelated file")

    def retain(self):
        with patch.dict(os.environ, {"GITHUB_WORKFLOW_SHA": "f"*40}):
            return run.retain(self.output, self.work, "ubuntu-latest", {}, [])

    def test_only_expected_original_five_receipts_are_copied(self):
        out = self.retain()
        self.assertEqual(len(list(out.rglob("receipt.json"))), 5)
        self.assertEqual(len(list(out.rglob("target-archive.tar.zst"))), 3)
        self.assertFalse((out / "unexpected").exists())

    def test_missing_target_archive_refused(self):
        (self.work.joinpath(*self.legs[-1]) / "target-archive.tar.zst").unlink()
        with self.assertRaisesRegex(ValueError, "missing original retained report"):
            self.retain()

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

    def test_changed_standalone_invocation_does_not_match_receipt(self):
        value={"fixture":True}
        canonical=lambda x: (json.dumps(x, sort_keys=True, indent=2, ensure_ascii=False)+"\n").encode()
        with tempfile.TemporaryDirectory(prefix="tia-advisory-fixture-") as t:
            p=Path(t); (p / "receipt.json").write_bytes(canonical({"invocation":value}))
            (p / "invocation.json").write_bytes(canonical(value))
            run.consumer.snapshot(p, json.loads, canonical)
            (p / "invocation.json").write_bytes(canonical(value)+b" ")
            with self.assertRaisesRegex(ValueError,"standalone invocation differs"):
                run.consumer.snapshot(p, json.loads, canonical)

if __name__ == "__main__":
    unittest.main()
