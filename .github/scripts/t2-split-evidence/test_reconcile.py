"""Test-only in-memory receipt shapes and exact existing source bytes.
No Host, signature, owner grant, or actual device receipt is generated."""
import base64
import copy
import json
from pathlib import Path
import re
import sys
import tempfile
import unittest

import reconcile as r

SOURCE = Path(sys.argv[1]).read_bytes()
PACKET_INPUT = Path(sys.argv[2])
PACKET = PACKET_INPUT.read_bytes()
if PACKET_INPUT.suffix == ".b64":
    # Inert checked-in fixture; decode the exact previously published bytes.
    PACKET = base64.b64decode(b"".join(PACKET.splitlines()), validate=True)
sys.argv = sys.argv[:1]
r.require(r.v.digest(SOURCE) == r.v.SOURCE, "Exact source inventory required")
r.require(r.v.digest(PACKET) == r.v.PACKET, "Exact v5 packet required")


def blob(obj):
    return json.dumps(obj).encode()


def fixture(mode):
    signed=mode=="SignedOnly"
    session="TEST-ONLY-"+mode
    cwd=r.win(r"D:\TEST-ONLY\.keld-work\worktrees\gh-1188-test-only")
    scratch=cwd.parent.parent/"tmp"/("signed-only" if signed else "unsigned-only")
    run=scratch/("gh1188-42feb-"+("a" if signed else "b")*32)
    native=r.win(r"D:\TEST-ONLY\LocalAppData\private")
    temp=native/("gh1188-42feb-"+("c" if signed else "d")*32)
    owner=temp/"owner-probe-test-only"
    op={"task":cwd.name,"session":session,"machine":"TEST-ONLY-NOT-A-DEVICE",
        "userSid":"S-1-5-21-1-2-3-4","desktopSession":1,"nativeTempParent":str(native)}
    reserve={"head":r.v.HEAD,"machine":op["machine"],"userSid":op["userSid"],"session":session,
             "nativeTempParent":str(native),"exclusive":True,"physicalRamani":True,"expiresUtc":"2026-12-11T00:00:00Z"}
    data={"reservation.json":blob(reserve)}
    op["reservationSha256"]=r.v.digest(data["reservation.json"])
    sysroot=r.win(r"D:\TEST-ONLY\toolchains\1.99.1-x86_64-pc-windows-msvc")
    rustc_proxy=r"D:\TEST-ONLY\cargo-bin\rustc.exe"
    rust_log="rustc 1.99.1 (TEST-ONLY)\r\nhost: x86_64-pc-windows-msvc\r\nrelease: 1.99.1\r\n"
    cargo_log="cargo 1.99.1 (TEST-ONLY)\r\n"
    bun_log="1.4.4\r\n"
    env={**{k:x for k,x in op.items() if k not in ("task","nativeTempParent")},
         "head":r.v.HEAD,"tree":r.v.TREE,"base":r.v.BASE,"sourceManifestSha256":r.v.SOURCE,
         "scriptSha256":r.v.PACKET,"cargoLockSha256":r.LOCK,"buildJobs":1,"incremental":0,
         "minFreeGiB":32,"cargoPath":r"D:\TEST-ONLY\cargo.exe","cargoSha256":"e"*64,
         "rust":rust_log,"cargo":cargo_log,"bun":bun_log,
         "rustcPath":str(sysroot/"bin"/"rustc.exe"),"rustcSha256":"b"*64,
         "bunPath":r"D:\TEST-ONLY\bun.exe","bunSha256":"c"*64,
         "os":"TEST-ONLY","osVersion":"TEST-ONLY","osBuild":"TEST-ONLY",
         "manufacturer":"TEST-ONLY","model":"TEST-ONLY model",
         "webview2Registry":[{"registry":r"HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
                              "version":"1.2.3.4"}]}
    data["run/environment.json"]=blob(env)
    data["run/source-before.tsv"]=data["run/source-after.tsv"]=SOURCE
    paths={"root":owner,"project":owner/"project","src":owner/"project/src","config":owner/"project/keld.config.ts",
           "entry":owner/"project/src/main.ts","renderer":owner/"project/index.html"}
    data["run/native-ownership.json"]=blob({"source":r.v.HEAD,"scope":"PHYSICAL_PREFLIGHT_ONLY","userSid":op["userSid"],
        "temp":str(temp),"ownerMutation":False,"rows":[{"role":k,"path":str(x),"owner":op["userSid"],"reparse":False} for k,x in paths.items()]})
    data["run/85s-owner.json"]=blob({"head":r.v.HEAD,"owner":"crates/keld-wv/src/webview2/mod.rs","productionGraceSeconds":85,"fullDeviceHold":"NOT_EXECUTED"})
    artifacts={}
    for i,name in enumerate(r.ARTIFACTS[mode]):
        parent=run/("target-default" if name in ("core","installer") else "target-hooks")
        if name=="held-helper":parent=run
        if name in ("original-unsigned","original-embedded","signed-carrier"):parent=r.win(r"D:\TEST-ONLY\custody")
        filename="windows_held_environment_descendant.exe" if name=="held-helper" else name+".exe"
        a={"path":str(parent/filename),"sha256":("%064x"%(i+1))}
        artifacts[name]=a;data["run/artifact-"+name+".json"]=blob(a)
    for tool,path,pin in (("git",r"D:\TEST-ONLY\git.exe","9"*64),
                          ("cargo",env["cargoPath"],env["cargoSha256"]),
                          ("rustc",env["rustcPath"],env["rustcSha256"]),
                          ("bun",env["bunPath"],env["bunSha256"])):
        name="tool-"+tool
        a={"path":path,"sha256":pin}
        artifacts[name]=a;data["run/artifact-"+name+".json"]=blob(a)
    carrier={"appId":"dev.keld.fixture","publisherScope":"f"*64}
    if signed:
        for name,field in (("original-unsigned","unsignedSha256"),("original-embedded","embeddedSha256"),("signed-carrier","signedSha256")):
            carrier[field]=artifacts[name]["sha256"]
        data["run/carrier-input.json"]=blob({"receiptSha256":"d"*64,"carrier":carrier,"nativeTemp":str(temp),
            "signatureStatuses":{"original":"NotSigned","embedded":"NotSigned","signed":"Valid"}})
    for name,label,scope in (("unsigned-hook-image","hook-host-image","staged debug image only"),
                             ("unsigned-held-helper","held-helper","held-child helper only")):
        data["run/"+name+".json"]=blob({"signatureStatus":"NotSigned","sha256":artifacts[label]["sha256"],"scope":scope})
    data["run/result.json"]=blob({"head":r.v.HEAD,"tree":r.v.TREE,"sourceManifestSha256":r.v.SOURCE,
        "mode":mode,"status":r.STATUS[mode],"fullPhysicalAcceptance":False,"physicalFull85s":"NOT_EXECUTED",
        "failFirstMutants":"NOT_EXECUTED","actualPidReuse":"NOT_CLAIMED","mergeEligibility":"NOT_DECIDED",
        "completedHost":r.expected_cells(mode),"artifacts":artifacts})
    lines=["EVIDENCE "+str(run)]
    n=0
    def command(label,argv,exe,pin,target,current_temp,out,timeout):
        nonlocal n
        n+=1;name=f"{n:03d}-{label}";stem="run/"+name
        lines.extend(["START "+name,"EXIT 0 "+name])
        start={"label":label,"head":r.v.HEAD,"exe":str(exe),"argv":argv,"cwd":str(cwd),
               "startUtc":"2026-12-10T00:00:00Z","timeoutMs":timeout,"executableSha256":pin}
        data[stem+"-start.json"]=blob(start)
        record={**{k:x for k,x in start.items() if k not in ("timeoutMs","executableSha256")},
                "target":str(target),"temp":str(current_temp),"elapsedMs":20,"exitCode":0,
                "stdout":str(run/(name+".stdout.log")),"stderr":str(run/(name+".stderr.log")),
                "stdoutSha256":r.v.digest(out),"stderrSha256":r.v.digest(b""),
                "executableBeforeSha256":pin,"executableAfterSha256":pin,
                "dispatchFreeKiB":1572864 if timeout==3600000 else None,
                "capture":{"started":True,"ownedProcessExitConfirmed":True,"timedOut":False,"drained":True,
                   "error":None,"pid":1,"exitCode":0,"elapsedMs":20,"timeoutMs":timeout,"lastRamKiB":1572864 if timeout==3600000 else None}}
        data[stem+".json"]=blob(record);data[stem+".stdout.log"]=out;data[stem+".stderr.log"]=b""
    def build(label,opts,selected):
        out=b"".join(blob({"reason":"compiler-artifact","target":{"name":target},"profile":{"test":flag},
                             "executable":artifacts[name]["path"]})+b"\n" for name,target,flag in selected)
        command(label,["test","--locked","--target","x86_64-pc-windows-msvc","--offline"]+opts+["--message-format=json"],
                env["cargoPath"],env["cargoSha256"],run/("target-hooks" if label=="build-host-hooks" else "target-default"),scratch,out,3600000)
    def case(label,selector,ignored,marker,artifact,installed):
        opts=[selector,"--exact"]+(["--ignored"] if ignored else [])
        exe=artifacts[artifact]
        command("list-"+label,opts+["--list","--format","terse"],exe["path"],exe["sha256"],run/"target-hooks",temp,
                (selector+": test\n").encode(),60000)
        witnesses=""
        if label=="AC19-attempt-job-stage":
            witnesses="".join("KELD_GH1188_AC19 stalled="+x+" host_pid=1 bun_pid=2 sentinel_pid=3 stage_count=0\n" for x in ("false","true"))
        if label=="signed-identity":
            witnesses="KELD_KEL135_SIGNED_IDENTITY app_id=dev.keld.fixture publisher_scope="+carrier["publisherScope"]+" profile_namespace=TEST-ONLY\n"
        if marker:
            # Test-only string for the predicate, not evidence of an executed test.
            witnesses+=marker.replace(".*","TEST-ONLY").replace("[1-9]\\d*","1").replace("\\d+","2000")+"\n"
        if installed:
            witnesses+='KELD_KEL254_INSTALLED host=TEST-ONLY app_id=dev.keld.fixture publisher_scope="'+carrier["publisherScope"]+'"\n'
        out=("test "+selector+" ... "+witnesses+"ok\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured;\n").encode()
        command(label,opts+["--nocapture","--test-threads=1"],exe["path"],exe["sha256"],run/"target-hooks",temp,out,720000)
    for label,argv,exe,pin,out in (
        ("rustc-version",["-Vv"],rustc_proxy,"a"*64,rust_log),
        ("cargo-version",["-V"],env["cargoPath"],env["cargoSha256"],cargo_log),
        ("bun-version",["--version"],env["bunPath"],env["bunSha256"],bun_log),
        ("rustc-sysroot",["--print","sysroot"],rustc_proxy,"a"*64,str(sysroot)+"\r\n")):
        command(label,argv,exe,pin,run/"target-default",scratch,out.encode(),60000)
    if signed:
        build("build-core",["-p","keld-core","--lib","--no-run"],[("core","keld_core",True)])
        build("build-installer",["-p","keld-update","--lib","--no-run"],[("installer","keld_update",True)])
    build("build-host-hooks",["-p","keld-host","--features","profile-test-hooks,kel135-profile-test-root","--test","no_flag_windows","--no-run"],
          [("host-hooks","no_flag_windows",True),("hook-host-image","keld-host",False),("hook-role-launcher","keld-role-launcher",False)])
    if not signed:
        for i,s,_ in r.HOOK:case(i,s,False,"","host-hooks",False)
    command("build-held-helper",["--edition=2024","--target","x86_64-pc-windows-msvc",
             str(cwd/"crates/keld-host/tests/fixtures/windows_held_environment_descendant.rs"),"-o",artifacts["held-helper"]["path"]],
            rustc_proxy,"a"*64,run/"target-hooks",scratch,b"",3600000)
    if signed:case("signed-identity",r.IDENTITY,True,"","core",False)
    for i,s,m,f in r.HOST:
        if f==signed:case(i,s,True,m,"host-hooks",f)
    lines.append(r.STATUS[mode]+" evidence="+str(run))
    data["outer/stdout.log"]=("\n".join(lines)+"\n").encode();data["outer/stderr.log"]=b""
    def stream(name):
        n=len(data["outer/"+name+".log"])
        return {"truncated":False,"capture_error":None,"omitted_bytes":0,"retained_bytes":n,"total_bytes":n}
    data["outer/result.json"]=blob({"schema":"keld.workspace-run/v1","source_head":r.v.HEAD,"session":session,
           "task":cwd.name,"state":"complete","exit_code":0,"runner_exit_code":0,"scratch":str(scratch),
           "stdout":stream("stdout"),"stderr":stream("stderr")})
    return op,data,carrier


class Controls(unittest.TestCase):
    def validate(self,mode,op,data,carrier,pins=None):
        return r.validate_run(mode,op,pins or {k:r.v.digest(x) for k,x in data.items()},data,carrier,"d"*64)

    def change(self,data,name,key,value):
        x=r.parse(data[name]);x[key]=value;data[name]=blob(x)

    def stem(self,data,label):
        return next(k[:-5] for k in data if re.fullmatch(r"run/[0-9]{3}-"+re.escape(label)+r"\.json",k))

    def test_exact_packet_selectors(self):
        p=PACKET.decode()
        rows=re.findall(r"@\{id='([^']+)'; selector='([^']+)'; marker='([^']+)'; installed=\$(true|false)\}",p)
        self.assertEqual(tuple((i,s,m,f=="true") for i,s,m,f in rows),r.HOST)
        for i,s,_ in r.HOOK:self.assertIn("'"+i+"' '"+s+"' $false",p)
        self.assertIn("'signed-identity' '"+r.IDENTITY+"' $true",p)

    def test_both_split_shapes_never_full_acceptance(self):
        results={};index={"runs":{}}
        for mode in r.STATUS:
            op,d,c=fixture(mode)
            results[mode]=self.validate(mode,op,d,c)
            index["runs"][mode]={"operation":op}
        result=r.combine(index,results)
        self.assertFalse(result["fullPhysicalAcceptance"])
        self.assertFalse(result["T3Activated"])
        self.assertFalse(result["external_authority_verified_by_tool"])
        self.assertEqual(len(result["remaining"]),5)

    def test_missing_or_duplicate_inventory(self):
        m="UnsignedHost";op,d,c=fixture(m)
        for key in ("run/result.json",self.stem(d,"AC22-device-refusal")+".stderr.log"):
            x=dict(d);del x[key]
            with self.assertRaises(ValueError):self.validate(m,op,x,c)
        x=dict(d);x["run/999-AC22-device-refusal.json"]=b"{}"
        with self.assertRaises(ValueError):self.validate(m,op,x,c)

    def test_pinned_raw_tampering(self):
        m="UnsignedHost";op,d,c=fixture(m);pins={k:r.v.digest(x) for k,x in d.items()}
        d[self.stem(d,"AC22-device-refusal")+".stdout.log"]+=b"tamper"
        with self.assertRaisesRegex(ValueError,"raw file hash"):self.validate(m,op,d,c,pins)

    def test_repin_outer_mismatch(self):
        m="UnsignedHost";op,d,c=fixture(m)
        d[self.stem(d,"AC22-device-refusal")+".stdout.log"]+=b"tamper"
        with self.assertRaisesRegex(ValueError,"Raw command evidence"):self.validate(m,op,d,c)

    def test_duplicate_or_wrong_cell_and_manual_claim(self):
        for key,value in (("fullPhysicalAcceptance",True),("physicalFull85s","PASS"),("mergeEligibility","APPROVED")):
            m="UnsignedHost";op,d,c=fixture(m);self.change(d,"run/result.json",key,value)
            with self.assertRaises(ValueError):self.validate(m,op,d,c)
        m="UnsignedHost";op,d,c=fixture(m);rows=r.expected_cells(m);rows[-1]=rows[0]
        self.change(d,"run/result.json","completedHost",rows)
        with self.assertRaises(ValueError):self.validate(m,op,d,c)

    def test_failed_capture_wrong_executable_or_timeout(self):
        for key,value in (("exitCode",7),("executableAfterSha256","0"*64)):
            m="SignedOnly";op,d,c=fixture(m);self.change(d,self.stem(d,"signed-identity")+".json",key,value)
            with self.assertRaises(ValueError):self.validate(m,op,d,c)
        m="UnsignedHost";op,d,c=fixture(m);name=self.stem(d,"AC22-device-refusal")+".json";x=r.parse(d[name]);x["capture"]["timedOut"]=True;d[name]=blob(x)
        with self.assertRaises(ValueError):self.validate(m,op,d,c)

    def test_wrong_selector_argv_even_with_matching_start(self):
        m="UnsignedHost";op,d,c=fixture(m);stem=self.stem(d,"AC22-device-refusal")
        for name in (stem+".json",stem+"-start.json"):
            self.change(d,name,"argv",["wrong","--exact","--nocapture","--test-threads=1"])
        with self.assertRaisesRegex(ValueError,"Selector"):self.validate(m,op,d,c)

    def test_bad_reservation_window(self):
        m="UnsignedHost";op,d,c=fixture(m);self.change(d,"reservation.json","expiresUtc","2026-12-10T00:00:01Z")
        op["reservationSha256"]=r.v.digest(d["reservation.json"])
        self.change(d,"run/environment.json","reservationSha256",op["reservationSha256"])
        with self.assertRaisesRegex(ValueError,"unreserved"):self.validate(m,op,d,c)

    def test_carrier_stage_mismatch(self):
        m="SignedOnly";op,d,c=fixture(m);c=dict(c);c["signedSha256"]="0"*64
        with self.assertRaises(ValueError):self.validate(m,op,d,c)

    def test_replayed_or_different_machine_split(self):
        results={};index={"runs":{}}
        for m in r.STATUS:
            op,d,c=fixture(m);results[m]=self.validate(m,op,d,c);index["runs"][m]={"operation":op}
        x=copy.deepcopy(results);x["SignedOnly"]["scratch"]=x["UnsignedHost"]["scratch"]
        with self.assertRaisesRegex(ValueError,"Replayed"):r.combine(index,x)
        index["runs"]["SignedOnly"]["operation"]["machine"]="DIFFERENT-TEST-ONLY"
        with self.assertRaisesRegex(ValueError,"Different"):r.combine(index,results)

    def test_owner_probe_reparse_refusal(self):
        m="UnsignedHost";op,d,c=fixture(m);x=r.parse(d["run/native-ownership.json"]);x["rows"][0]["reparse"]=True
        d["run/native-ownership.json"]=blob(x)
        with self.assertRaisesRegex(ValueError,"Owner probe"):self.validate(m,op,d,c)

    def test_cargo_wrong_features_and_cleanup_log(self):
        m="UnsignedHost";op,d,c=fixture(m);stem=self.stem(d,"build-host-hooks")
        for name in (stem+".json",stem+"-start.json"):
            x=r.parse(d[name]);x["argv"]=[a.replace("profile-test-hooks,kel135-profile-test-root","wrong") for a in x["argv"]];d[name]=blob(x)
        with self.assertRaisesRegex(ValueError,"Cargo package"):self.validate(m,op,d,c)
        m="UnsignedHost";op,d,c=fixture(m);stem=self.stem(d,"AC22-device-refusal")
        d[stem+".stderr.log"]=b"KELD_KEL254_INSTALL_CLEANUP_FAILED"
        self.change(d,stem+".json","stderrSha256",r.v.digest(d[stem+".stderr.log"]))
        with self.assertRaisesRegex(ValueError,"Cleanup failure"):self.validate(m,op,d,c)

    def test_signed_mode_requires_both_unsigned_stage_receipts(self):
        for name in ("unsigned-hook-image","unsigned-held-helper"):
            m="SignedOnly";op,d,c=fixture(m)
            d.pop("run/"+name+".json",None)
            with self.assertRaisesRegex(ValueError,"transfer files"):self.validate(m,op,d,c)

    def test_held_helper_compiler_must_match_version_probe(self):
        m="UnsignedHost";op,d,c=fixture(m);stem=self.stem(d,"build-held-helper")
        for name in (stem+".json",stem+"-start.json"):
            self.change(d,name,"exe",r"D:\TEST-ONLY\other\rustc.exe")
        with self.assertRaisesRegex(ValueError,"Held-helper compiler"):self.validate(m,op,d,c)

    def test_completed_cells_must_be_in_packet_order(self):
        m="UnsignedHost";op,d,c=fixture(m)
        rows=r.parse(d["run/result.json"])["completedHost"]
        self.change(d,"run/result.json","completedHost",list(reversed(rows)))
        with self.assertRaisesRegex(ValueError,"Host/hook/control"):self.validate(m,op,d,c)

    def test_refuse_virtual_model(self):
        m="UnsignedHost";op,d,c=fixture(m)
        self.change(d,"run/environment.json","model","VMware Virtual Platform")
        with self.assertRaisesRegex(ValueError,"machine model"):self.validate(m,op,d,c)

    def test_refuse_wrong_rust_release(self):
        m="UnsignedHost";op,d,c=fixture(m)
        self.change(d,"run/environment.json","rust","release: 1.0.0\nhost: x86_64-pc-windows-msvc\n")
        with self.assertRaisesRegex(ValueError,"Rust version"):self.validate(m,op,d,c)

    def test_carrier_stage_paths_must_be_distinct(self):
        m="SignedOnly";op,d,c=fixture(m)
        k="run/result.json";result=r.parse(d[k])
        a=result["artifacts"]["signed-carrier"]
        a["path"]=result["artifacts"]["original-unsigned"]["path"].upper()
        d["run/artifact-signed-carrier.json"]=blob(a);d[k]=blob(result)
        with self.assertRaisesRegex(ValueError,"Distinct carrier"):self.validate(m,op,d,c)

    def test_version_receipts_are_mandatory(self):
        m="UnsignedHost";op,d,c=fixture(m)
        for k in list(d):
            if re.match(r"run/\d{3}-rustc-version(?:-start\.json|\.json|\.stdout\.log|\.stderr\.log)$",k):
                del d[k]
        with self.assertRaisesRegex(ValueError,"command receipt: rustc-version"):self.validate(m,op,d,c)

    def test_command_numbers_start_at_one(self):
        m="UnsignedHost";op,d,c=fixture(m)
        first=next(k[:-5] for k in d if re.fullmatch(r"run/001-.+\.json",k) and not k.endswith("-start.json"))
        renamed=first.replace("run/001-","run/000-")
        for suffix in ("-start.json",".json",".stdout.log",".stderr.log"):
            d[renamed+suffix]=d.pop(first+suffix)
        rec=r.parse(d[renamed+".json"])
        for stream in ("stdout","stderr"):
            rec[stream]=rec[stream].replace("001-","000-")
        d[renamed+".json"]=blob(rec)
        d["outer/stdout.log"]=d["outer/stdout.log"].replace(first[4:].encode(),renamed[4:].encode())
        with self.assertRaisesRegex(ValueError,"command sequence"):self.validate(m,op,d,c)

    def test_signed_unsigned_stage_state_and_scope_must_match(self):
        for name in ("unsigned-hook-image","unsigned-held-helper"):
            for field,value in (("signatureStatus","Valid"),("scope","wrong scope"),("sha256","0"*64)):
                with self.subTest(name=name,field=field):
                    m="SignedOnly";op,d,c=fixture(m)
                    self.change(d,"run/"+name+".json",field,value)
                    with self.assertRaisesRegex(ValueError,"Unsigned test image status"):self.validate(m,op,d,c)

    def test_held_helper_compiler_pin_must_match_version_probe(self):
        m="UnsignedHost";op,d,c=fixture(m);stem=self.stem(d,"build-held-helper")
        self.change(d,stem+"-start.json","executableSha256","f"*64)
        for key in ("executableBeforeSha256","executableAfterSha256"):
            self.change(d,stem+".json",key,"f"*64)
        with self.assertRaisesRegex(ValueError,"Held-helper compiler"):self.validate(m,op,d,c)

    def test_version_raw_log_must_match_environment(self):
        for label,raw in (("rustc-version",b"release: 1.0.0\n"),("cargo-version",b"cargo 1.0.0\n"),
                          ("bun-version",b"1.0.0\n")):
            with self.subTest(label=label):
                m="UnsignedHost";op,d,c=fixture(m);stem=self.stem(d,label)
                d[stem+".stdout.log"]=raw
                self.change(d,stem+".json","stdoutSha256",r.v.digest(raw))
                with self.assertRaisesRegex(ValueError,"Raw version logs"):self.validate(m,op,d,c)

    def test_version_probe_argv_and_sysroot(self):
        m="UnsignedHost";op,d,c=fixture(m);stem=self.stem(d,"rustc-version")
        for suffix in ("-start.json",".json"):
            self.change(d,stem+suffix,"argv",["--help"])
        with self.assertRaisesRegex(ValueError,"Version command argv"):self.validate(m,op,d,c)
        op,d,c=fixture(m);stem=self.stem(d,"rustc-sysroot")
        raw=b"D:\\TEST-ONLY\\different-toolchain\r\n"
        d[stem+".stdout.log"]=raw
        self.change(d,stem+".json","stdoutSha256",r.v.digest(raw))
        with self.assertRaisesRegex(ValueError,"Rust compiler proxy/sysroot"):self.validate(m,op,d,c)

    def test_real_rustc_artifact_pin_must_match_environment(self):
        m="SignedOnly";op,d,c=fixture(m)
        self.change(d,"run/environment.json","rustcSha256","f"*64)
        with self.assertRaisesRegex(ValueError,"Environment tool pin differs: rustc"):self.validate(m,op,d,c)

    def test_invalid_webview2_registry(self):
        for value in ([],[{"registry":r"HKLM:\TEST-ONLY","version":"1.2.3.4"}]):
            m="UnsignedHost";op,d,c=fixture(m)
            self.change(d,"run/environment.json","webview2Registry",value)
            with self.assertRaisesRegex(ValueError,"WebView2 registry"):self.validate(m,op,d,c)

    def test_refuse_conflicting_terminal_status(self):
        m="UnsignedHost";op,d,c=fixture(m)
        key="outer/stdout.log"
        end=r.parse(d["outer/result.json"])
        run=d[key].decode().splitlines()[0].removeprefix("EVIDENCE ")
        d[key]+=(r.STATUS["SignedOnly"]+" evidence="+run+"\n").encode()
        end["stdout"]["retained_bytes"]=end["stdout"]["total_bytes"]=len(d[key])
        d["outer/result.json"]=blob(end)
        with self.assertRaises(ValueError):self.validate(m,op,d,c)

    def test_refuse_failed_case_with_success_summary(self):
        m="UnsignedHost";op,d,c=fixture(m)
        stem=self.stem(d,"retired-admission-switch-hook-host")
        raw=d[stem+".stdout.log"].replace(b" ... ok",b" ... FAILED",1)
        self.assertNotEqual(raw,d[stem+".stdout.log"])
        d[stem+".stdout.log"]=raw
        self.change(d,stem+".json","stdoutSha256",r.v.digest(raw))
        with self.assertRaises(ValueError):self.validate(m,op,d,c)

    def test_refuse_second_failed_summary(self):
        m="UnsignedHost";op,d,c=fixture(m)
        stem=self.stem(d,"retired-admission-switch-hook-host")
        d[stem+".stdout.log"]+=b"\ntest result: FAILED. 0 passed; 1 failed; 0 ignored;\n"
        self.change(d,stem+".json","stdoutSha256",r.v.digest(d[stem+".stdout.log"]))
        with self.assertRaises(ValueError):self.validate(m,op,d,c)

    def test_refuse_unexpected_test_start(self):
        m="UnsignedHost";op,d,c=fixture(m)
        stem=self.stem(d,"retired-admission-switch-hook-host")
        d[stem+".stdout.log"]+=b"\ntest unrelated ... FAILED\n"
        self.change(d,stem+".json","stdoutSha256",r.v.digest(d[stem+".stdout.log"]))
        with self.assertRaises(ValueError):self.validate(m,op,d,c)

    def test_refuse_extra_listed_selector(self):
        m="UnsignedHost";op,d,c=fixture(m)
        stem=self.stem(d,"list-retired-admission-switch-hook-host")
        d[stem+".stdout.log"]+=b"unrelated: test\n"
        self.change(d,stem+".json","stdoutSha256",r.v.digest(d[stem+".stdout.log"]))
        with self.assertRaises(ValueError):self.validate(m,op,d,c)

    def test_refuse_wrong_numeric_types(self):
        for which in ("grace","timeout","outer-omitted","outer-total"):
            with self.subTest(which=which):
                m="UnsignedHost";op,d,c=fixture(m)
                if which=="grace":
                    self.change(d,"run/85s-owner.json","productionGraceSeconds",85.0)
                elif which=="timeout":
                    stem=self.stem(d,"rustc-version")
                    self.change(d,stem+"-start.json","timeoutMs",60000.0)
                    row=r.parse(d[stem+".json"]);row["capture"]["timeoutMs"]=60000.0
                    d[stem+".json"]=blob(row)
                else:
                    row=r.parse(d["outer/result.json"])
                    if which=="outer-omitted":row["stdout"]["omitted_bytes"]=False
                    else:row["stdout"]["total_bytes"]=float(row["stdout"]["total_bytes"])
                    d["outer/result.json"]=blob(row)
                with self.assertRaises(ValueError):self.validate(m,op,d,c)

    def test_refuse_unexpected_acceptance_claim(self):
        m="SignedOnly";op,d,c=fixture(m)
        self.change(d,"run/result.json","T3Activated",True)
        with self.assertRaises(ValueError):self.validate(m,op,d,c)

    def test_refuse_nonfinite_json(self):
        for raw in (b'{"osBuild":NaN}',b'{"x":Infinity}',b'{"x":1e999}'):
            with self.assertRaises(ValueError):r.parse(raw)

    def test_refuse_malformed_completed_row(self):
        m="UnsignedHost";op,d,c=fixture(m)
        rows=r.expected_cells(m);rows[0]=None
        self.change(d,"run/result.json","completedHost",rows)
        with self.assertRaises(ValueError):self.validate(m,op,d,c)

    def test_refuse_backwards_command_start(self):
        m="UnsignedHost";op,d,c=fixture(m)
        stem=self.stem(d,"cargo-version")
        for suffix in (".json","-start.json"):
            self.change(d,stem+suffix,"startUtc","2026-12-09T23:59:59Z")
        with self.assertRaises(ValueError):self.validate(m,op,d,c)

    def test_outer_extra_command_marker_refused(self):
        m="UnsignedHost";op,d,c=fixture(m)
        k="outer/stdout.log"
        d[k]=d[k].replace(b"START 001-rustc-version\n",b"START 999-unexpected\nSTART 001-rustc-version\n")
        outer=r.parse(d["outer/result.json"])
        outer["stdout"]["retained_bytes"]=outer["stdout"]["total_bytes"]=len(d[k])
        d["outer/result.json"]=blob(outer)
        with self.assertRaisesRegex(ValueError,"command ordering"):self.validate(m,op,d,c)


if __name__=="__main__":unittest.main(verbosity=2)
