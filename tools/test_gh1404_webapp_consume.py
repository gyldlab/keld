#!/usr/bin/env python3
"""Physical source/copied-member Pack-consumption fault controls, source-only.

These owned temporary files are not G1 release artifacts or legal selections.
The actual frozen-vs-W37 mismatch is separately replayed on Mac W17/W37 assets.
"""
import hashlib
import json
import os
from pathlib import Path
import tempfile
import unittest

import gh1404_webapp_consume as custody


class WebappSourceToPackConsumptionTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory(prefix="gh1404-pack-source-w33-")
        self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name).resolve()/"web"
        self.target=self.root/"js/extensions.min.js"
        self.target.parent.mkdir(parents=True)
        self.data=b"W33 TEST ONLY ORIGINAL CONTENT - NOT A VENDOR SOURCE\n"
        self.target.write_bytes(self.data)
        self.target.chmod(0o644)
        self.member={
            "relativePath":"src/main/webapp/js/extensions.min.js",
            "selection":"FROZEN_PINNED_UPSTREAM_ORIGINAL",
            "bytes":len(self.data),"mode":"0644",
            "pinnedSourceGitBlob":hashlib.sha1(b"blob "+str(len(self.data)).encode()+b"\0"+self.data).hexdigest(),
            "observedSha256":hashlib.sha256(self.data).hexdigest(),
        }
        self.receipt=Path(self.temp.name)/"pack-receipt.json"
        self.capture={
            "artifactClass":"local-adhoc",
            "capturedApplicationFiles":[{
                "kind":"file","path":"web/js/extensions.min.js","mode":0o644,
                "size":len(self.data),"sha256":hashlib.sha256(self.data).hexdigest(),
            }],
        }
        self.receipt.write_text(json.dumps(self.capture))

    def refuse(self,message,receipt=None):
        with self.assertRaisesRegex(custody.Refusal,message):
            custody.verify_member(self.root,self.member,receipt)

    def test_01_physical_frozen_source_positive(self):
        got=custody.verify_member(self.root,self.member)
        self.assertEqual(got["sha256"],hashlib.sha256(self.data).hexdigest())
        self.assertEqual(got["mode"],"0644")
        self.assertEqual(got["bytes"],len(self.data))

    def test_02_changed_source_after_receipt_refused_on_real_bytes(self):
        self.target.write_bytes(self.data+b"X")
        self.refuse("SOURCE_COPIED_SIZE_MISMATCH")

    def test_03_same_byte_replacement_with_new_inode_requires_retained_identity(self):
        before=custody.verify_member(self.root,self.member)
        original=self.target.with_name("original-pinned-source")
        self.target.rename(original)
        self.target.write_bytes(original.read_bytes())
        self.target.chmod(0o644)
        after=custody.verify_member(self.root,self.member)
        self.assertEqual(before["sha256"],after["sha256"])
        self.assertNotEqual(before["inode"],after["inode"])
        self.refuse("SOURCE_CONSUMPTION_SOURCE_INODE_CHANGED",before)

    def test_04_mode_only_mutation_refused_even_when_bytes_match(self):
        self.target.chmod(0o755)
        self.refuse("SOURCE_CONSUMPTION_MODE_OWNER_OR_KIND")

    def test_05_symlinked_leaf_refused_even_when_bytes_match(self):
        other=self.target.with_name("original-source")
        self.target.rename(other)
        self.target.symlink_to(other)
        self.refuse("SOURCE_CONSUMPTION_LEAF_UNSAFE")

    def test_06_symlinked_ancestor_refused_even_when_bytes_match(self):
        original=self.root/"js"
        renamed=self.root/"js-authenticated"
        original.rename(renamed)
        original.symlink_to(renamed,target_is_directory=True)
        self.refuse("SOURCE_CONSUMPTION_PARENT_UNSAFE")

    def test_07_hardlinked_original_refused(self):
        os.link(self.target,self.root/"foreign-alias")
        self.refuse("SOURCE_CONSUMPTION_MODE_OWNER_OR_KIND")

    def test_08_foreign_Git_object_with_identical_source_path_refused(self):
        self.member["pinnedSourceGitBlob"]="0"*40
        self.refuse("SOURCE_COPIED_ORIGINAL_GIT_BLOB_MISMATCH")

    def test_09_changed_declared_source_SHA_refused(self):
        self.member["observedSha256"]="0"*64
        self.refuse("SOURCE_COPIED_SOURCE_SHA_MISMATCH")

    def test_10_path_escape_refused_before_open(self):
        self.member["relativePath"]="src/main/webapp/../outside"
        self.refuse("SOURCE_CONSUMPTION_PATH_UNSAFE")

    def test_11_compiled_G1_member_bytes_not_just_original_Git_blob(self):
        self.member["selection"]="BUILT_G1_FROM_VERIFIED_131_SOURCE"
        self.member["pinnedSourceGitBlob"]=None
        self.assertEqual(custody.verify_member(self.root,self.member)["bytes"],len(self.data))
        self.member["observedSha256"]="0"*64
        self.refuse("SOURCE_COPIED_G1_SHA_MISMATCH")

    def test_12_real_Pack_captured_receipt_selected_positive(self):
        recorded=custody.captured_rows(self.receipt,[self.member])
        self.assertEqual(recorded["js/extensions.min.js"]["sha256"],
                         self.member["observedSha256"])

    def test_13_pack_receipt_wrong_captured_sha_refused_before_consumer(self):
        self.capture["capturedApplicationFiles"][0]["sha256"]="0"*64
        self.receipt.write_text(json.dumps(self.capture))
        with self.assertRaisesRegex(custody.Refusal,"SOURCE_PACK_RECEIPT_SELECTED_SHA_MISMATCH"):
            custody.captured_rows(self.receipt,[self.member])

    def test_15_absolute_parent_symlink_is_refused_even_with_correct_bytes(self):
        original_parent=self.root.parent/"original-parent"
        original_parent.mkdir()
        moved=original_parent/"web"
        self.root.rename(moved)
        foreign_alias=self.root.parent/"foreign-ancestor-alias"
        foreign_alias.symlink_to(original_parent,target_is_directory=True)
        with self.assertRaisesRegex(custody.Refusal,"SOURCE_CONSUMPTION_ABSOLUTE_ANCESTOR_UNSAFE"):
            custody.verify_member(foreign_alias/"web",self.member)

    def test_14_pack_receipt_mode_or_member_census_mutation_refused(self):
        self.capture["capturedApplicationFiles"][0]["mode"]=0o755
        self.receipt.write_text(json.dumps(self.capture))
        with self.assertRaisesRegex(custody.Refusal,"SOURCE_PACK_RECEIPT_MODE_OR_SIZE_MISMATCH"):
            custody.captured_rows(self.receipt,[self.member])
        self.capture["capturedApplicationFiles"][0]["mode"]=0o644
        self.capture["capturedApplicationFiles"].append({
            "kind":"file","path":"web/unlisted.js","mode":0o644,
            "size":1,"sha256":"a"*64,
        })
        self.receipt.write_text(json.dumps(self.capture))
        with self.assertRaisesRegex(custody.Refusal,"SOURCE_PACK_RECEIPT_MEMBER_CENSUS_MISMATCH"):
            custody.captured_rows(self.receipt,[self.member])

if __name__=="__main__":
    unittest.main(verbosity=2)
