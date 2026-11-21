#!/usr/bin/env python3
"""Source-only exact real-file notice preflight and failure-first denials.

The positive fixture is deliberately TEST DATA, not legal text/rights approval.
An independent real pinned W24 source input is verified separately by CLI.
"""
import copy
import hashlib
import json
import os
from pathlib import Path
import tempfile
import unittest

import gh1404_notice_source_preflight as gate

FIXTURE = Path(__file__).parent/"fixtures/gh1404_original_notices.UNQUALIFIED.json"


class NoticeSourcePreflightTest(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory(prefix="gh1404-notice-real-files-")
        self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name)/"Resources"
        self.root.mkdir()
        self.selection=copy.deepcopy(json.loads(FIXTURE.read_text()))
        names=sorted(gate.REQUIRED_NOTICE_PATHS)
        self.selection["requiredFiles"]=[]
        for index,name in enumerate(names):
            raw=f"TEST_ONLY_NO_LEGAL_TEXT_{index}\n".encode()
            self.path(name).parent.mkdir(parents=True,exist_ok=True)
            self.path(name).write_bytes(raw)
            self.path(name).chmod(0o644)
            self.selection["requiredFiles"].append({
                "path":name,
                "sourceClass":"test-only",
                "sourceRelative":"fixture/"+name,
                "sha256":hashlib.sha256(raw).hexdigest(),
                "mode":"0644",
            })

    def path(self,name):
        return self.root/name

    def refuse(self,pattern):
        with self.assertRaisesRegex(gate.Refusal,pattern):
            gate.verify(self.root,self.selection)

    def test_01_physical_file_byte_and_mode_source_positive_only(self):
        result=gate.verify(self.root,self.selection)
        self.assertEqual(result["noticeCount"],14)
        self.assertEqual(result["sourceOnly"],"PASS_PINNED_NOTICES_NO_FOLLOW")
        self.assertEqual(result["releaseStatus"],gate.HOLD)
        self.assertEqual(result["providerLegalAndPublisherApprovals"],"MISSING")

    def test_02_missing_original_GPL_input_refused(self):
        self.path("LICENSE").unlink()
        self.refuse("SOURCE_NOTICE_FILE_MISSING_OR_LINKED:LICENSE")

    def test_03_single_byte_GPL_mutation_refused(self):
        p=self.path("LICENSE")
        p.write_bytes(p.read_bytes()+b"X")
        self.refuse("SOURCE_NOTICE_BYTE_SHA_MISMATCH:LICENSE")

    def test_04_substitute_GPL_for_webapp_Apache_refused(self):
        self.path("web/LICENSE").write_bytes(self.path("LICENSE").read_bytes())
        self.refuse("SOURCE_NOTICE_BYTE_SHA_MISMATCH:web/LICENSE")

    def test_05_file_symlink_with_exact_content_refused(self):
        p=self.path("LICENSE")
        p.rename(self.path("original-GPL"))
        p.symlink_to(self.path("original-GPL"))
        self.refuse("SOURCE_NOTICE_FILE_MISSING_OR_LINKED:LICENSE")

    def test_06_intermediate_web_symlink_refused(self):
        self.path("web").rename(self.path("web-kept"))
        self.path("web").symlink_to(self.path("web-kept"),target_is_directory=True)
        self.refuse("SOURCE_NOTICE_COMPONENT_UNSAFE:web/LICENSE")

    def test_07_exec_mode_change_refused_independent_of_sha(self):
        self.path("LICENSE").chmod(0o755)
        self.refuse("SOURCE_NOTICE_FILE_MODE_MISMATCH:LICENSE")

    def test_08_hardlinked_other_member_refused(self):
        os.link(self.path("LICENSE"),self.path("foreign-GPL-alias"))
        self.refuse("SOURCE_NOTICE_NOT_PRIVATE_REGULAR:LICENSE")

    def test_09_missing_mandatory_Desktop_license_record_refused(self):
        self.selection["requiredFiles"]=[i for i in self.selection["requiredFiles"] if i["path"]!="LICENSE"]
        self.refuse("SOURCE_NOTICE_MANDATORY_MISSING:LICENSE")

    def test_10_forged_provider_license_approval_refused(self):
        self.selection["providerNoticeDecisions"]["@keld/api"]["selectedLicense"]="MIT"
        self.refuse("SOURCE_PROVIDER_LEGAL_AUTHORITY_UNQUALIFIED")

    def test_11_missing_KIPC_owner_placeholder_refused(self):
        del self.selection["providerNoticeDecisions"]["@keld/kipc"]
        self.refuse("SOURCE_PROVIDER_NOTICE_CENSUS_MISMATCH")

    def test_12_forged_publisher_owner_url_refused(self):
        self.selection["publisherLegalDecisionUrl"]="https://example.invalid/fake"
        self.refuse("SOURCE_PUBLISHER_OR_CODEOWNER_APPROVAL_FORGED")

    def test_13_unexpected_approval_field_refused(self):
        self.selection["approvedByKeldLegal"]=True
        self.refuse("SOURCE_UNEXPECTED_SELECTION_OR_APPROVAL_FIELD")

    def test_15_missing_stencil_notice_record_refused(self):
        self.selection["requiredFiles"] = [
            row for row in self.selection["requiredFiles"]
            if row["path"] != "web/stencils/LICENSE"
        ]
        self.refuse("SOURCE_NOTICE_MEMBER_CENSUS_MISMATCH")

    def test_16_changed_source_revision_refused_even_with_same_notice_bytes(self):
        self.selection["originalDesktopSourceCommit"] = "0" * 40
        self.refuse("SOURCE_COMMIT_PIN_MISMATCH:originalDesktopSourceCommit")

    def test_14_no_source_only_candidate_can_grant_release(self):
        gate.verify(self.root,self.selection)
        with self.assertRaisesRegex(gate.Refusal,"RELEASE_HOLD_OWNER_LEGAL_PROVIDER_SOURCE_NOT_APPROVED"):
            gate.release_admission(self.selection)

if __name__=="__main__":
    unittest.main(verbosity=2)
