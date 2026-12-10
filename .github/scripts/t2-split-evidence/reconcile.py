"""Reconcile exact v5 split-mode evidence, not an authority or acceptance issuer."""
import argparse
from datetime import datetime, timedelta
import hashlib
import json
from pathlib import Path
import re
import sys
import subprocess
import types

HERE = Path(__file__).resolve().parent
BINDER_SHA = "6dd6ee19dfdc764e95b999d0be49f50c42b9e779b54ab13e5259daae80510a22"
binder = (HERE / "verify_bundle.py").read_bytes()
if hashlib.sha256(binder).hexdigest() != BINDER_SHA:
    raise RuntimeError("Reviewed custody binder differs")
# Execute only the exact adjacent reviewed byte buffer, not a cached module.
v = types.ModuleType("pinned_custody_binder")
v.__file__ = str(HERE / "verify_bundle.py")
exec(compile(binder, v.__file__, "exec"), v.__dict__)

STATUS = {
    "UnsignedHost": "UNSIGNED_HOST_CELLS_PASS_SIGNED_AND_MANUAL_GATES_PENDING",
    "SignedOnly": "SIGNED_HOST_CELLS_PASS_OTHER_GATES_PENDING",
}
# Exact immutable v5 Get-AllHostCells contract; checked against packet in tests.
HOST = (
    ("AC23-installed-facade", "profiles::facade_lifecycle::windows_product_facade_admission_waits_for_the_release_proof", r"KELD_GH1188_AC23 outcome=ready .*phase=idle environments=1 controllers=0 descendants_released=[1-9]\d*", True),
    ("AC18-live-family", "profiles::release_witness::family_recovery::persistent_quit_excludes_the_live_bun_family", r"KELD_T2_SIGNED_FAMILIES restart=false retained=[1-9]\d* .*", True),
    ("AC18-retired-families", "profiles::release_witness::family_recovery::persistent_quit_excludes_retired_and_replacement_bun_families", r"KELD_T2_SIGNED_FAMILIES restart=true retained=[1-9]\d* .*", True),
    ("AC27a-persistent-renderer", "profiles::release_witness::persistent_renderer_close_waits_for_non_family_release", r"KELD_T2_INSTALLED_RELEASE facade=false .*at_risk=1 hold_ms=\d+ .*after=idle", True),
    ("AC27b-ephemeral-renderer", "profiles::release_witness::ephemeral::ephemeral_renderer_close_waits_for_non_family_release", r"KELD_T2_EPHEMERAL_RELEASE facade=false .*at_risk=1 hold_ms=\d+ .*deleted=true", False),
    ("AC27c-handover", "profiles::release_witness::handover::renderer_handover_waits_for_non_family_release_before_the_second_engine", r"KELD_T2_HANDOVER_RELEASE .*at_risk=1 hold_ms=\d+ .*successor_after_release=true", True),
    ("AC27d-persistent-facade", "profiles::release_witness::persistent_zero_window_quit_waits_for_non_family_release", r"KELD_T2_INSTALLED_RELEASE facade=true .*at_risk=1 hold_ms=\d+ .*after=idle", True),
    ("AC23NC3-ephemeral-facade", "profiles::release_witness::ephemeral::ephemeral_zero_window_quit_waits_for_non_family_release", r"KELD_T2_EPHEMERAL_RELEASE facade=true .*at_risk=1 hold_ms=\d+ .*deleted=true", False),
)
HOOK = (
    ("retired-admission-switch-hook-host", "facade_ready::retired_facade_admission_switch_is_absent_from_every_host_image", "image-control"),
    ("AC22-device-refusal", "facade_ready::admitted::windows_direct_entry_boot_mode_survives_environment_deletion", "hook"),
    ("AC19-attempt-job-stage", "dev_lifecycle::shipping_windows_keld_dev_cleans_a_facade_stage_after_the_attempt_job_empties", "hook"),
)
IDENTITY = "app_session::tests::kel135_signed_package_acceptance_fixture"
BASE_FILES = {
    "run/result.json", "run/environment.json", "run/source-before.tsv", "run/source-after.tsv",
    "run/native-ownership.json", "run/85s-owner.json", "outer/result.json",
    "outer/stdout.log", "outer/stderr.log", "reservation.json",
}
ARTIFACTS = {
    "UnsignedHost": ("host-hooks", "hook-host-image", "hook-role-launcher", "held-helper"),
    "SignedOnly": ("host-hooks", "hook-host-image", "hook-role-launcher", "held-helper",
                   "core", "installer", "original-unsigned", "original-embedded", "signed-carrier"),
}
TOOLS = {"tool-git":"git.exe", "tool-cargo":"cargo.exe",
         "tool-rustc":"rustc.exe", "tool-bun":"bun.exe"}
VERSION_ARGS = {"rustc-version":["-Vv"], "cargo-version":["-V"],
                "bun-version":["--version"], "rustc-sysroot":["--print","sysroot"]}
UNSIGNED_ROWS = {"unsigned-hook-image":("hook-host-image","staged debug image only"),
                 "unsigned-held-helper":("held-helper","held-child helper only")}
CARRIER_STAGES = ("original-unsigned","original-embedded","signed-carrier")
WV_REGISTRY = {r"HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
               r"HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
               r"HKCU:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"}
STEP_SUFFIXES = ("-start.json", ".json", ".stdout.log", ".stderr.log")
LOCK = "34a88b376af8a825a42252d68b91e5e4dc81a350922af836e6e7a412300dddd5"
require = v.require
parse = v.parse
win = v.windows_path


def integer(value, low=0):
    return type(value) is int and value >= low


def utc(value):
    require(type(value) is str and re.fullmatch(
        r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{1,7})?(?:Z|\+00:00)", value),
        "Expected UTC receipt time")
    return datetime.fromisoformat(value.replace("Z", "+00:00"))


def expected_cells(mode):
    signed = mode == "SignedOnly"
    rows = [{"id": i, "selector": s, "installed": flag, "kind": "host-cell"}
            for i, s, _, flag in HOST if flag == signed]
    if not signed:
        rows = [{"id": i, "installed": False, "kind": k} for i, _, k in HOOK] + rows
    return rows


def labels(mode):
    selected = [i for i, _, _, f in HOST if f == (mode == "SignedOnly")]
    if mode == "UnsignedHost":
        selected = [i for i, _, _ in HOOK] + selected
    else:
        selected = ["signed-identity"] + selected
    builds = ["build-host-hooks", "build-held-helper"]
    if mode == "SignedOnly":
        builds = ["build-core", "build-installer"] + builds
    return builds, selected


def sequence(mode):
    builds, selected = labels(mode)
    def pairs(names):
        return [x for name in names for x in ("list-"+name,name)]
    if mode == "SignedOnly":
        return list(VERSION_ARGS)+builds+pairs(selected)
    return (list(VERSION_ARGS)+["build-host-hooks"]+pairs([i for i,_,_ in HOOK])
            +["build-held-helper"]+pairs([i for i,_,_,flag in HOST if not flag]))


def inventory(mode, pins):
    require(type(pins) is dict and all(v.is_hash(x) for x in pins.values()), "Invalid transfer pins")
    expected = set(BASE_FILES)
    expected |= {"run/artifact-"+a+".json" for a in (*ARTIFACTS[mode],*TOOLS)}
    expected |= {"run/"+name+".json" for name in UNSIGNED_ROWS}
    if mode == "SignedOnly":
        expected |= {"run/carrier-input.json"}
    stems = {}
    for number,name in enumerate(sequence(mode),1):
        matches = [k for k in pins if re.fullmatch(r"run/[0-9]{3}-"+re.escape(name)+r"\.json", k)]
        require(len(matches) == 1, "Missing/duplicate command receipt: "+name)
        stem = matches[0][:-5]
        require(stem==f"run/{number:03d}-{name}","Wrong actual split command sequence: "+name)
        stems[name] = stem
        expected |= {stem+s for s in STEP_SUFFIXES}
    require(set(pins)==expected, "Missing or unexpected split transfer files")
    return stems


def outer_binding(data, op, mode, pins):
    result=parse(data["run/result.json"]); env=parse(data["run/environment.json"])
    outer=parse(data["outer/result.json"]); reservation=parse(data["reservation.json"])
    require(type(op) is dict and set(op)=={"task","session","machine","userSid","desktopSession","reservationSha256","nativeTempParent"}
            and all(type(op[k]) is str and bool(op[k].strip()) for k in op if k!="desktopSession")
            and re.fullmatch(r"gh-1188-[a-z0-9-]+",op["task"]) and bool(op["session"])
            and bool(op["machine"]) and re.fullmatch(r"S-1-5-21(?:-[0-9]+){4}",op["userSid"])
            and integer(op["desktopSession"],1) and v.is_hash(op["reservationSha256"]),
            "Independent operation identity required")
    require(pins["reservation.json"]==op["reservationSha256"],"Reservation bytes differ")
    require(all(env[k]==op[k] for k in ("session","machine","userSid","desktopSession","reservationSha256"))
            and integer(env["desktopSession"],1) and integer(env["buildJobs"],1) and env["buildJobs"]==1
            and integer(env["incremental"]) and env["incremental"]==0
            and integer(env["minFreeGiB"],24) and env["minFreeGiB"]<=1024
            and env["head"]==result["head"]==v.HEAD and env["tree"]==result["tree"]==v.TREE
            and env["base"]==v.BASE and env["scriptSha256"]==v.PACKET
            and env["cargoLockSha256"]==LOCK
            and env["sourceManifestSha256"]==result["sourceManifestSha256"]==v.SOURCE
            and pins["run/source-before.tsv"]==pins["run/source-after.tsv"]==v.SOURCE,
            "Source/build/operation identity differs")
    require(all(type(env[k]) is str and bool(env[k].strip())
                for k in ("os", "osVersion", "osBuild", "manufacturer", "model")),
            "Missing environment identity")
    require(type(env["model"]) is str and not re.search(r"Virtual|VMware|KVM|QEMU",env["model"],re.I),
            "Virtual or invalid machine model")
    require(type(env["rust"]) is str and re.search(r"(?m)^release: 1\.99\.1\s*$",env["rust"])
            and re.search(r"(?m)^host: x86_64-pc-windows-msvc\s*$",env["rust"]),
            "Wrong Rust version or host")
    require(type(env["cargo"]) is str and re.match(r"^cargo 1\.99\.1(?:\s|$)",env["cargo"])
            and type(env["bun"]) is str and env["bun"].strip()=="1.4.4","Wrong Cargo or Bun version")
    registry=env["webview2Registry"]
    require(type(registry) is list and bool(registry)
            and all(type(x) is dict and set(x)=={"registry","version"} and x["registry"] in WV_REGISTRY
                    and type(x["version"]) is str and re.fullmatch(r"\d+\.\d+\.\d+\.\d+",x["version"])
                    and x["version"]!="0.0.0.0" for x in registry)
            and len({x["registry"] for x in registry})==len(registry),"Invalid WebView2 registry evidence")
    require(reservation["exclusive"] is True and reservation["physicalRamani"] is True
            and reservation["head"]==v.HEAD and reservation["machine"].casefold()==op["machine"].casefold()
            and reservation["userSid"]==op["userSid"] and reservation["session"]==op["session"]
            and win(reservation["nativeTempParent"])==win(op["nativeTempParent"]),
            "Reservation scope differs")
    expiry=utc(reservation["expiresUtc"])
    require(outer["schema"]=="keld.workspace-run/v1" and outer["source_head"]==v.HEAD
            and outer["session"]==op["session"] and outer["task"]==op["task"]
            and outer["state"]=="complete" and integer(outer["exit_code"]) and outer["exit_code"]==0
            and integer(outer["runner_exit_code"]) and outer["runner_exit_code"]==0,
            "Outer work-run not a successful exact operation")
    for stream in ("stdout","stderr"):
        row=outer[stream]
        require(row["truncated"] is False and row["capture_error"] is None
                and integer(row["omitted_bytes"]) and row["omitted_bytes"]==0
                and integer(row["retained_bytes"]) and integer(row["total_bytes"])
                and row["retained_bytes"]==row["total_bytes"]==len(data["outer/"+stream+".log"]),
                "Outer raw capture mismatch")
    text=data["outer/stdout.log"].decode("utf-8-sig")
    lines=text.splitlines()
    first=[x[len("EVIDENCE "):] for x in lines if x.startswith("EVIDENCE ")]
    end=[x[len(STATUS[mode]+" evidence="):] for x in lines if x.startswith(STATUS[mode]+" evidence=")]
    scratch=win(outer["scratch"])
    terminal_prefixes = tuple(x+" evidence=" for x in (*STATUS.values(),
                        "PREPARED_NOT_ACCEPTANCE", "SCRIPTED_CELLS_PASS_MANUAL_GATES_PENDING"))
    require(sum(line.startswith(terminal_prefixes) for line in lines)==1,
            "Conflicting or missing terminal status")
    require(scratch.parts[-3:-1]==(".keld-work","tmp") and len(first)==len(end)==1 and first==end
            and lines.index("EVIDENCE "+first[0])<lines.index(STATUS[mode]+" evidence="+end[0])
            and not any(x.startswith("BLOCKED ") for x in lines),"Missing, mixed or blocked run markers")
    run=win(first[0])
    require(run.parent==scratch and re.fullmatch(r"gh1188-42feb-[a-f0-9]{32}",run.name),"Wrong scratch run")
    require(set(result)=={"status","head","tree","sourceManifestSha256","mode",
            "completedHost","fullPhysicalAcceptance","artifacts","physicalFull85s",
            "failFirstMutants","actualPidReuse","mergeEligibility"}, "Unexpected terminal result fields")
    require(result["status"]==STATUS[mode] and result["mode"]==mode and result["fullPhysicalAcceptance"] is False
            and result["physicalFull85s"]=="NOT_EXECUTED" and result["failFirstMutants"]=="NOT_EXECUTED"
            and result["actualPidReuse"]=="NOT_CLAIMED" and result["mergeEligibility"]=="NOT_DECIDED",
            "Partial result claims differ")
    rows=result["completedHost"]
    expected=expected_cells(mode)
    require(type(rows) is list and len(rows)==len(expected)
            and all(type(x) is dict and type(x.get("installed")) is bool for x in rows)
            and rows==expected,
            "Exact Host/hook/control set differs")
    owner=parse(data["run/native-ownership.json"])
    temp=win(owner["temp"])
    require(owner["source"]==v.HEAD and owner["scope"]=="PHYSICAL_PREFLIGHT_ONLY"
            and owner["userSid"]==op["userSid"] and owner["ownerMutation"] is False
            and temp.parent==win(op["nativeTempParent"]) and re.fullmatch(r"gh1188-42feb-[a-f0-9]{32}",temp.name),
            "Native owner probe scope differs")
    roles={"root","project","src","config","entry","renderer"}
    rows=owner["rows"]
    require(len(rows)==6 and {x["role"] for x in rows}==roles,"Wrong owner probe denominator")
    byrole={x["role"]:win(x["path"]) for x in rows}
    require(byrole["root"].parent==temp and byrole["root"].name.startswith("owner-probe-")
            and byrole["project"]==byrole["root"]/"project" and byrole["src"]==byrole["project"]/"src"
            and byrole["config"]==byrole["project"]/"keld.config.ts"
            and byrole["entry"]==byrole["src"]/"main.ts" and byrole["renderer"]==byrole["project"]/"index.html"
            and all(x["owner"]==op["userSid"] and x["reparse"] is False for x in rows),"Owner probe identity differs")
    grace=parse(data["run/85s-owner.json"])
    require(integer(grace.get("productionGraceSeconds")) and grace=={"head":v.HEAD,"owner":"crates/keld-wv/src/webview2/mod.rs",
                    "productionGraceSeconds":85,"fullDeviceHold":"NOT_EXECUTED"},
            "85s owner or manual gate differs")
    return result,run,temp,scratch,expiry,lines


def command_receipt(data, stem, label, run, scratch, expiry, lines, expected_timeout):
    record=parse(data[stem+".json"]); start=parse(data[stem+"-start.json"])
    out=data[stem+".stdout.log"]; err=data[stem+".stderr.log"]
    cap=record["capture"]; name=stem.split("/")[-1]
    require(record["label"]==start["label"]==label and record["head"]==start["head"]==v.HEAD
            and all(record[k]==start[k] for k in ("exe","argv","cwd","startUtc"))
            and record["executableBeforeSha256"]==record["executableAfterSha256"]==start["executableSha256"]
            and v.is_hash(start["executableSha256"]) and integer(start["timeoutMs"]) and integer(cap["timeoutMs"])
            and start["timeoutMs"]==cap["timeoutMs"]==expected_timeout,
            "Command start/result identity differs: "+label)
    require(win(record["stdout"])==run/(name+".stdout.log") and win(record["stderr"])==run/(name+".stderr.log")
            and record["stdoutSha256"]==v.digest(out) and record["stderrSha256"]==v.digest(err),
            "Raw command evidence differs: "+label)
    require(cap["started"] is True and cap["ownedProcessExitConfirmed"] is True and cap["timedOut"] is False
            and cap["drained"] is True and cap["error"] is None and integer(cap["pid"],1)
            and integer(cap["exitCode"]) and cap["exitCode"]==0 and integer(record["exitCode"]) and record["exitCode"]==0
            and integer(cap["elapsedMs"]) and integer(record["elapsedMs"])
            and cap["elapsedMs"]<=expected_timeout+15000 and record["elapsedMs"]<=expected_timeout+15000
            and expiry>=utc(start["startUtc"])+timedelta(milliseconds=expected_timeout+15000),
            "Failed, timed out or unreserved command: "+label)
    require(lines.count("START "+name)==lines.count("EXIT 0 "+name)==1
            and lines.index("START "+name)<lines.index("EXIT 0 "+name),"Missing exact outer command markers: "+label)
    require(b"KELD_KEL254_INSTALL_CLEANUP_FAILED" not in out+err,"Cleanup failure retained")
    return record,out.decode("utf-8-sig")


def validate_run(mode, op, pins, data, carrier, carrier_pin):
    stems=inventory(mode,pins)
    require(set(data)==set(pins) and all(v.digest(data[k])==pins[k] for k in pins),
            "Transferred raw file hash mismatch")
    result,run,temp,scratch,expiry,lines=outer_binding(data,op,mode,pins)
    artifacts=result["artifacts"]
    require(set(artifacts)==set(ARTIFACTS[mode])|set(TOOLS),"Exact split artifact set differs")
    for label in (*ARTIFACTS[mode],*TOOLS):
        a=artifacts[label]
        require(a==parse(data["run/artifact-"+label+".json"]) and set(a)=={"path","sha256"}
                and v.is_hash(a["sha256"]),"Artifact receipt differs: "+label)
        path=win(a["path"])
        if label in TOOLS:
            require(path.name.casefold()==TOOLS[label],"Tool executable name differs: "+label)
        elif label not in CARRIER_STAGES:
            require(path.is_relative_to(run),"Artifact outside run")
    signed=mode=="SignedOnly"
    if signed:
        ci=parse(data["run/carrier-input.json"])
        require(ci["receiptSha256"]==carrier_pin and ci["carrier"]==carrier and win(ci["nativeTemp"])==temp
                and ci["signatureStatuses"]=={"original":"NotSigned","embedded":"NotSigned","signed":"Valid"},
                "Signed carrier admission record differs")
        for label,field in (("original-unsigned","unsignedSha256"),("original-embedded","embeddedSha256"),("signed-carrier","signedSha256")):
            require(artifacts[label]["sha256"]==carrier[field],"Carrier artifact pin differs")
        paths=[win(artifacts[label]["path"]) for label in CARRIER_STAGES]
        require(len(set(paths))==3 and all(p.suffix.casefold()==".exe" for p in paths),
                "Distinct carrier executable paths required")
    for name,(label,scope) in UNSIGNED_ROWS.items():
        row=parse(data["run/"+name+".json"])
        require(row=={"signatureStatus":"NotSigned","sha256":artifacts[label]["sha256"],"scope":scope},
                "Unsigned test image status differs: "+name)
    # Bind exact Cargo-discovered executable paths to this run's build output.
    commands={}
    builds,selected=labels(mode)
    order=sequence(mode)
    for label in order:
        commands[label]=command_receipt(data,stems[label],label,run,scratch,expiry,lines,
                                         3600000 if label in builds else 60000 if label in VERSION_ARGS or label.startswith("list-") else 720000)
    times=[utc(commands[label][0]["startUtc"]) for label in order]
    require(times==sorted(times), "Command start timestamps descend")
    cwd=win(commands["build-host-hooks"][0]["cwd"])
    require(cwd.name==op["task"] and cwd.parent.name=="worktrees" and cwd.parent.parent.name==".keld-work"
            and cwd.parent.parent==scratch.parent.parent, "Build checkout not exact managed task")
    require(all(win(rec["cwd"])==cwd for rec,_ in commands.values()),"Command cwd differs")
    expected_events=[marker+stems[label].split("/")[-1] for label in order
                     for marker in ("START ","EXIT 0 ")]
    require([x for x in lines if x.startswith(("START ","EXIT "))]==expected_events,
            "Wrong actual split command ordering")
    events=[lines.index(event) for event in expected_events]
    require(lines.index("EVIDENCE "+str(run))<events[0]
            and events[-1]<lines.index(STATUS[mode]+" evidence="+str(run)), "Commands cross the run boundary")
    env=parse(data["run/environment.json"])
    for label,argv in VERSION_ARGS.items():
        rec,_=commands[label]
        require(rec["argv"]==argv and win(rec["target"])==run/"target-default" and win(rec["temp"])==scratch,
                "Version command argv/target/temp differs: "+label)
    rustc,rust_log=commands["rustc-version"]
    cargo,cargo_log=commands["cargo-version"]
    bun,bun_log=commands["bun-version"]
    sysroot,sysroot_log=commands["rustc-sysroot"]
    # The rustc command can be a rustup proxy; the packet pins the actual
    # compiler under the reported sysroot separately. Do not conflate them.
    require(win(rustc["exe"]).name.casefold()=="rustc.exe"
            and win(sysroot["exe"])==win(rustc["exe"])
            and sysroot["executableBeforeSha256"]==rustc["executableBeforeSha256"]
            and win(env["rustcPath"])==win(sysroot_log.strip())/"bin"/"rustc.exe",
            "Rust compiler proxy/sysroot differs")
    for tool in ("rustc","cargo","bun"):
        a=artifacts["tool-"+tool]
        require(win(a["path"])==win(env[tool+"Path"]) and a["sha256"]==env[tool+"Sha256"],
                "Environment tool pin differs: "+tool)
    for tool,rec in (("cargo",cargo),("bun",bun)):
        a=artifacts["tool-"+tool]
        require(win(rec["exe"])==win(a["path"]) and rec["executableBeforeSha256"]==a["sha256"],
                "Version executable pin differs: "+tool)
    require((rust_log,cargo_log,bun_log)==(env["rust"],env["cargo"],env["bun"]),
            "Raw version logs differ from environment")
    build_args={
        "build-host-hooks":["-p","keld-host","--features","profile-test-hooks,kel135-profile-test-root","--test","no_flag_windows","--no-run"],
        "build-core":["-p","keld-core","--lib","--no-run"],
        "build-installer":["-p","keld-update","--lib","--no-run"],
    }
    for label in builds:
        rec,_=commands[label]
        require(integer(rec["dispatchFreeKiB"],1572864) and integer(rec["capture"]["lastRamKiB"],1572864)
                and win(rec["temp"])==scratch,"Build dispatch admission differs")
        if label in build_args:
            prefix=["test","--locked","--target","x86_64-pc-windows-msvc"]
            tail=build_args[label]+["--message-format=json"]
            require(rec["argv"] in (prefix+tail,prefix+["--offline"]+tail)
                    and win(rec["exe"])==win(env["cargoPath"])
                    and rec["executableBeforeSha256"]==env["cargoSha256"]
                    and win(rec["target"])==run/("target-hooks" if label=="build-host-hooks" else "target-default"),
                    "Cargo package/features/tool/target differs: "+label)
    for build,artifact,target,is_test in [
        ("build-host-hooks","host-hooks","no_flag_windows",True),
        ("build-host-hooks","hook-host-image","keld-host",False),
        ("build-host-hooks","hook-role-launcher","keld-role-launcher",False),
    ]+([("build-core","core","keld_core",True),("build-installer","installer","keld_update",True)] if signed else []):
        rec,log=commands[build]
        matches=[x for line in log.splitlines() if line.startswith("{")
                 for x in (parse(line.encode()),) if x.get("reason")=="compiler-artifact"
                 and x.get("target",{}).get("name")==target and x.get("profile",{}).get("test") is is_test and x.get("executable")]
        require({win(x["executable"]) for x in matches}=={win(artifacts[artifact]["path"])},
                "Cargo selected executable differs: "+artifact)
        require(win(artifacts[artifact]["path"]).is_relative_to(win(rec["target"])), "Cargo target path differs")
    build,log=commands["build-held-helper"]
    require(win(build["exe"])==win(rustc["exe"])
            and build["executableBeforeSha256"]==rustc["executableBeforeSha256"],
            "Held-helper compiler differs from version probe")
    require(win(build["target"])==run/"target-hooks"
            and win(artifacts["held-helper"]["path"])==run/"windows_held_environment_descendant.exe",
            "Held-helper target/output differs")
    require(build["argv"]==["--edition=2024","--target","x86_64-pc-windows-msvc",
                            str(cwd/"crates/keld-host/tests/fixtures/windows_held_environment_descendant.rs"),"-o",
                            str(win(artifacts["held-helper"]["path"]))],"Held-helper build differs")
    # Check exact test/list argv and actual complete raw stream contents.
    selectors={i:(s,True,m,"host-hooks",f) for i,s,m,f in HOST if f==signed}
    if signed:
        selectors["signed-identity"]=(IDENTITY,True,"","core",False)
    else:
        selectors.update({i:(s,False,"","host-hooks",False) for i,s,_ in HOOK})
    for label,(selector,ignored,marker,artifact,installed) in selectors.items():
        opts=[selector,"--exact"]+(["--ignored"] if ignored else [])
        listing,list_log=commands["list-"+label]; test,log=commands[label]
        for rec,argv in ((listing,opts+["--list","--format","terse"]),(test,opts+["--nocapture","--test-threads=1"])):
            require(rec["argv"]==argv and win(rec["exe"])==win(artifacts[artifact]["path"])
                    and rec["executableBeforeSha256"]==artifacts[artifact]["sha256"]
                    and win(rec["temp"])==temp and win(rec["target"])==run/"target-hooks",
                    "Selector, binary or temp differs: "+label)
        prefix="test "+selector+" ... "
        test_lines=log.splitlines()
        starts=[i for i,line in enumerate(test_lines) if re.match(r"^test .+ \.\.\. ",line)]
        summaries=[i for i,line in enumerate(test_lines) if line.startswith("test result:")]
        listed=[line for line in list_log.splitlines() if line.endswith((": test", ": benchmark"))]
        require(listed==[selector+": test"] and len(starts)==len(summaries)==1
                and test_lines[starts[0]].startswith(prefix) and starts[0]<summaries[0]
                and re.match(r"^test result: ok\. 1 passed; 0 failed; 0 ignored;",test_lines[summaries[0]]),
                "Missing or contradictory exact 1/1 selector: "+label)
        block=[line.strip() for line in test_lines[starts[0]:summaries[0]] if line.strip()]
        require(block[-1] in ("ok",prefix+"ok") and
                block[0][len(prefix):] not in ("FAILED","ignored") and
                not any(line in ("FAILED","ignored") for line in block[1:]),
                "Contradictory selector terminal result: "+label)
        if marker:
            require(len(re.findall(marker,log))==1,"Missing/ambiguous required marker: "+label)
        if "hold_ms" in marker:
            holds=re.findall(r"at_risk=1 hold_ms=(\d+)",log)
            require(len(holds)==1 and int(holds[0])>=2000,"Missing required 2s hold")
        if installed:
            found=re.findall(r'KELD_KEL254_INSTALLED host=(.*?) app_id=(\S+) publisher_scope="([0-9a-f]{64})"',log)
            require(len(found)==1 and found[0][1:]==(carrier["appId"],carrier["publisherScope"]),
                    "Installed identity differs: "+label)
        if label=="signed-identity":
            found=re.findall(r"KELD_KEL135_SIGNED_IDENTITY app_id=(\S+) publisher_scope=([0-9a-f]{64}) profile_namespace=(\S+)",log)
            require(len(found)==1 and found[0][:2]==(carrier["appId"],carrier["publisherScope"]),"Signed identity differs")
        if label=="AC19-attempt-job-stage":
            for stalled in ("false","true"):
                require(len(re.findall("KELD_GH1188_AC19 stalled="+stalled+r" host_pid=[1-9]\d* bun_pid=[1-9]\d* sentinel_pid=[1-9]\d* stage_count=0",log))==1,
                        "Missing exact AC19 cleanup row")
        require(int(stems["list-"+label].split("/")[-1].split("-",1)[0])<int(stems[label].split("/")[-1].split("-",1)[0]),
                "List must precede test")
    return {"mode":mode,"run":str(run),"scratch":str(scratch),"nativeTemp":str(temp),
            "outer_sha256":pins["outer/result.json"],"result_sha256":pins["run/result.json"],
            "host_cells":[r["id"] for r in expected_cells(mode) if r["kind"]=="host-cell"],
            "hook_cells":[r["id"] for r in expected_cells(mode) if r["kind"]=="hook"],
            "image_controls":[r["id"] for r in expected_cells(mode) if r["kind"]=="image-control"]}


def combine(index, results):
    require(set(results)==set(STATUS),"Both distinct split modes required")
    a,b=(results[m] for m in ("UnsignedHost","SignedOnly"))
    x,y=(index["runs"][m]["operation"] for m in ("UnsignedHost","SignedOnly"))
    require(x["machine"].casefold()==y["machine"].casefold() and x["userSid"]==y["userSid"],
            "Different physical account/device metadata")
    for field in ("run","scratch","nativeTemp","outer_sha256","result_sha256"):
        require(a[field].casefold()!=b[field].casefold(),"Replayed split receipt: "+field)
    require(len(a["host_cells"]+b["host_cells"])==8 and len(set(a["host_cells"]+b["host_cells"]))==8
            and len(a["hook_cells"]+b["hook_cells"])==2 and len(a["image_controls"]+b["image_controls"])==1,
            "Split denominator differs")
    return {"status":"SPLIT_SCRIPTED_CELLS_RECONCILED_MANUAL_GATES_PENDING",
            "source_head":v.HEAD,"runs":results,"external_authority_verified_by_tool":False,
            "authenticode_verified_by_tool":False,"fullPhysicalAcceptance":False,
            "merge_authority":False,"T3Activated":False,
            "remaining":["independently authenticated device, owner, reservation and custody decisions",
                         "native Windows trust and original build/signing provenance",
                         "full-mode-only runtime, WV2, default product and deadline tests or separately admitted exact receipts",
                         "applicable full 85s, manual/fault/mutant/negative evidence and actual PID-reuse disposition",
                         "protected approvals and instruction-tool disposition"]}


def check(root,index_path,index_pin,custody_root,custody_index,verifier):
    index=parse(v.read_pin(index_path,index_pin))
    require(set(index)=={"schema","runs","custodyIndexSha256"}
            and index["schema"]=="keld.gh1188.split-evidence/v1"
            and set(index["runs"])==set(STATUS) and v.is_hash(index["custodyIndexSha256"]),
            "Invalid split index")
    # Reexecute the existing read-only exact-byte comparator against actual
    # independently pinned custody inputs. Do not trust an asserted PASS JSON.
    custody=v.check(custody_root,custody_index,index["custodyIndexSha256"],verifier)
    carrier_pin=custody["carrier_receipt_sha256"]
    carrier=parse(v.read_pin(Path(custody_root)/"carrier.json",carrier_pin))
    results={}
    for mode in STATUS:
        entry=index["runs"][mode]
        require(set(entry)=={"operation","files"},"Unexpected operation fields")
        pins=entry["files"]; inventory(mode,pins)
        folder=Path(root)/mode
        require(not (folder/"run/blocked.json").exists(),"Blocked run evidence present")
        data={}; total=0
        for name,pin in pins.items():
            raw=v.read_pin(folder/name,pin)
            total+=len(raw)
            require(total<=256*1024**2,"Transfer subset exceeds companion memory bound")
            data[name]=raw
        results[mode]=validate_run(mode,entry["operation"],pins,data,carrier,carrier_pin)
    result=combine(index,results)
    result["split_index_sha256"]=index_pin
    result["custody_structure"]=custody
    return result


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for key in ("bundle","index","custody-bundle","custody-index","verifier"):
        p.add_argument("--"+key,type=Path,required=True)
    p.add_argument("--index-sha256",required=True)
    a=p.parse_args()
    try:
        print(json.dumps(check(a.bundle,a.index,a.index_sha256,a.custody_bundle,a.custody_index,a.verifier),indent=2))
    except (OSError,ValueError,KeyError,TypeError,RuntimeError,AttributeError,subprocess.SubprocessError) as e:
        print("BLOCKED:",e,file=sys.stderr);return 2
    return 0


if __name__=="__main__":
    sys.exit(main())
