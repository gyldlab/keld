"""Metadata-only controls; no real or synthetic signed image, signer, or receipt."""
import copy
import unittest
import verify_bundle as v


class Controls(unittest.TestCase):
    def setUp(self):
        self.pins={name:"a"*64 for name in v.NAMES}
        for n in ("prepare/source-before.tsv","prepare/source-after.tsv"): self.pins[n]=v.SOURCE
        for name,pin in zip(v.IMAGES,("b"*64,"c"*64,"d"*64)):self.pins[name]=pin
        self.scratch=r"D:\TEST_ONLY\.keld-work\tmp\scratch"
        self.run=self.scratch+chr(92)+"gh1188-42feb-"+"a"*32
        self.stdout=("EVIDENCE "+self.run+"\nPREPARED_NOT_ACCEPTANCE evidence="+self.run+"\n").encode()
        self.expected={"task":"gh-1188-test-only","session":"TEST_ONLY","machine":"TEST_ONLY",
          "userSid":"S-1-5-21-1-2-3-4","desktopSession":1,"reservationSha256":"1"*64}
        a={"path":self.run+chr(92)+r"target-hooks\debug\keld-host.exe","sha256":"b"*64}
        b={"path":self.run+chr(92)+"embedded-UNSIGNED.exe","sha256":"c"*64}
        stream={"truncated":False,"capture_error":None,"omitted_bytes":0,"retained_bytes":0,"total_bytes":0}
        self.docs={
            "prepare/result.json":{"head":v.HEAD,"tree":v.TREE,"sourceManifestSha256":v.SOURCE,
              "mode":"Prepare","status":"PREPARED_NOT_ACCEPTANCE","completedHost":[],
              "fullPhysicalAcceptance":False,"physicalFull85s":"NOT_EXECUTED","failFirstMutants":"NOT_EXECUTED",
              "actualPidReuse":"NOT_CLAIMED","mergeEligibility":"NOT_DECIDED","artifacts":{"hook-host-image":a,"embedded-unsigned":b}},
            "prepare/environment.json":{"head":v.HEAD,"tree":v.TREE,"base":v.BASE,
                "sourceManifestSha256":v.SOURCE,"scriptSha256":v.PACKET,
                **{k:x for k,x in self.expected.items() if k!="task"},"buildJobs":1,"incremental":0,
                "minFreeGiB":32,"cargoLockSha256":"34a88b376af8a825a42252d68b91e5e4dc81a350922af836e6e7a412300dddd5"},
            "prepare/prepare-construction-inputs.json":{"source":v.HEAD,"scope":"PREPARATION_ONLY","signed":False,
                "signatureStatuses":{"original":"NotSigned","embedded":"NotSigned"},"original":a,"embedded":b},
            "prepare/artifact-hook-host-image.json":a,"prepare/artifact-embedded-unsigned.json":b,
            "work-run/result.json":{"schema":"keld.workspace-run/v1","source_head":v.HEAD,"session":"TEST_ONLY",
                "task":self.expected["task"],"scratch":self.scratch,
                "state":"complete","exit_code":0,"runner_exit_code":0,
                "stdout":{**stream,"retained_bytes":len(self.stdout),"total_bytes":len(self.stdout)},"stderr":stream},
            "carrier.json":{"schema":"keld.gh1188.acceptance-carrier/v1","head":v.HEAD,"tree":v.TREE,
                "sourceManifestSha256":v.SOURCE,"features":"profile-test-hooks,kel135-profile-test-root",
                "profile":"debug","appId":"dev.keld.fixture","signDescription":"keld.app-id/v1:dev.keld.fixture",
                "unsignedSha256":"b"*64,"embeddedSha256":"c"*64,"signedSha256":"d"*64,
                "publisherScope":"e"*64,"certThumbprint":"f"*40},
        }

    def validate(self,pins,docs,stdout=None):
        return v.validate(pins,docs,self.expected,self.stdout if stdout is None else stdout)

    def test_outer_task_scratch_and_environment(self):
        for name,key,value in (
            ("work-run/result.json","task","gh-1188-other-test"),
            ("work-run/result.json","scratch",r"D:\OTHER\.keld-work\tmp\scratch"),
            ("prepare/environment.json","desktopSession",0),
            ("prepare/environment.json","incremental",1),
            ("prepare/environment.json","buildJobs",99),
            ("prepare/environment.json","reservationSha256","2"*64),
            ("prepare/result.json","mergeEligibility","APPROVED"),
            ("prepare/result.json","physicalFull85s","PASS"),
        ):
            d=copy.deepcopy(self.docs);d[name][key]=value
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.validate(self.pins,d)

    def test_run_markers(self):
        for out in (b"",self.stdout*2,self.stdout.replace(b"evidence=",b"other="),
                    self.stdout.replace(b"scratch",b"mixed",1),
                    b"\n".join(reversed(self.stdout.splitlines()))):
            with self.assertRaises(ValueError):self.validate(self.pins,self.docs,out)

    def test_consistent_but_foreign_stage_path(self):
        d=copy.deepcopy(self.docs)
        a={"path":r"D:\OTHER\target-hooks\keld-host.exe","sha256":"b"*64}
        d["prepare/prepare-construction-inputs.json"]["original"]=a
        d["prepare/result.json"]["artifacts"]["hook-host-image"]=a
        d["prepare/artifact-hook-host-image.json"]=a
        with self.assertRaises(ValueError):self.validate(self.pins,d)

    def test_metadata_shape_only(self):
        self.assertEqual(self.validate(self.pins,self.docs),["b"*64,"c"*64,"d"*64])

    def test_source_manifest_and_missing_inventory(self):
        for name in ("prepare/source-before.tsv","prepare/source-after.tsv"):
            p=dict(self.pins);p[name]="0"*64
            with self.assertRaises(ValueError):self.validate(p,self.docs)
        p=dict(self.pins);del p["carrier.json"]
        with self.assertRaises(ValueError):self.validate(p,self.docs)

    def test_mixed_prepare_run(self):
        d=copy.deepcopy(self.docs)
        d["prepare/prepare-construction-inputs.json"]["original"]={"path":"DIFFERENT_TEST_RUN","sha256":"b"*64}
        with self.assertRaises(ValueError):self.validate(self.pins,d)

    def test_carrier_swapped_stage(self):
        d=copy.deepcopy(self.docs);d["carrier.json"]["unsignedSha256"]="c"*64
        with self.assertRaises(ValueError):self.validate(self.pins,d)

    def test_wrong_packet_and_outer_identity(self):
        for name,key,value in (("prepare/environment.json","scriptSha256","0"*64),
                               ("work-run/result.json","session","DIFFERENT"),
                               ("work-run/result.json","exit_code",False)):
            d=copy.deepcopy(self.docs);d[name][key]=value
            with self.assertRaises(ValueError):self.validate(self.pins,d)

    def test_preparation_is_not_acceptance(self):
        for name,key,value in (("prepare/result.json","fullPhysicalAcceptance",True),
                               ("prepare/result.json","completedHost",[{}]),
                               ("prepare/prepare-construction-inputs.json","signed",True)):
            d=copy.deepcopy(self.docs);d[name][key]=value
            with self.assertRaises(ValueError):self.validate(self.pins,d)

    def test_truncated_outer_receipt(self):
        d=copy.deepcopy(self.docs);d["work-run/result.json"]["stdout"]["truncated"]=True
        with self.assertRaises(ValueError):self.validate(self.pins,d)

    def test_finite_json_and_bom(self):
        self.assertEqual(v.parse(b"\xef\xbb\xbf" + b'{"x":1}'), {"x":1})
        for data in (b'{"x":NaN}', b'{"x":Infinity}', b'{"x":1e999}'):
            with self.assertRaises(ValueError):
                v.parse(data)

    def test_refuse_prepare_acceptance_claims(self):
        d=copy.deepcopy(self.docs)
        d["prepare/result.json"]["T3Activated"]=True
        with self.assertRaises(ValueError):
            v.validate(self.pins,d,self.expected,self.stdout)

    def test_refuse_conflicting_prepare_terminal_marker(self):
        with self.assertRaises(ValueError):
            v.validate(self.pins,self.docs,self.expected,self.stdout+
                       ("SIGNED_HOST_CELLS_PASS_OTHER_GATES_PENDING evidence="+self.run+"\n").encode())

    def test_duplicate_json_key_refusal(self):
        with self.assertRaises(ValueError):v.parse(b'{"head":"one","head":"two"}')


if __name__=="__main__":unittest.main(verbosity=2)
