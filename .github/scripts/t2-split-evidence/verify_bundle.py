"""Read-only v5 Prepare/carrier crosscheck for genuinely authorized input bytes.

The independently obtained transfer index and all external custody decisions
remain prerequisites. This validates consistency, never signer or human
authority, Windows trust, build history, or physical acceptance.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path, PureWindowsPath
import re
import subprocess
import sys

HEAD = "42feb516c4e8d6e7f7ce2c091c73e51324a4121f"
TREE = "b2ed31bda3253e4137a4fd0acc42d364c18ec0e8"
BASE = "159e99955fe2175ed19ab9ad86e0981bcad9ae22"
SOURCE = "5f5dfb3ae93645013ee58286b81385973e0d597f0d94dbf8987d39470d9f6520"
PACKET = "db88dd687a2851f98f015dee1d7a23e45b7bf33f95bf7ec292cee1400e24f3f4"
VERIFIER = "1ef8c6ba692f45692eee84ecb7f7f26640a94573f603a45a14f7b75c9c961e10"
NAMES = (
    "prepare/result.json", "prepare/prepare-construction-inputs.json",
    "prepare/environment.json", "prepare/artifact-hook-host-image.json",
    "prepare/artifact-embedded-unsigned.json", "prepare/source-before.tsv",
    "prepare/source-after.tsv", "work-run/result.json", "work-run/stdout.log",
    "work-run/stderr.log", "carrier.json", "images/original.exe",
    "images/embedded.exe", "images/signed.exe",
)
IMAGES = NAMES[-3:]


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def is_hash(value):
    return type(value) is str and re.fullmatch("[a-f0-9]{64}", value)


def strict_pairs(pairs):
    out = {}
    for k, v in pairs:
        require(k not in out, "Duplicate JSON key")
        out[k] = v
    return out


def reject_nonfinite(value):
    raise ValueError("Nonfinite JSON number: " + value)


def finite_float(value):
    number = float(value)
    require(math.isfinite(number), "Nonfinite JSON number")
    return number


def parse(data):
    # The packet accepts a UTF-8 BOM on external JSON. Raw SHA256 is checked
    # before decoding, so accepting that encoding does not repin evidence.
    out = json.loads(data.decode("utf-8-sig"), object_pairs_hook=strict_pairs,
                     parse_constant=reject_nonfinite, parse_float=finite_float)
    require(type(out) is dict, "JSON object required")
    return out


def real_file(path):
    path = Path(path).absolute()
    require(".." not in path.parts and not any(p.is_symlink() for p in (path, *path.parents))
            and path.is_file(), "Require a regular non-symlink input")
    return path


def read_pin(path, pin, limit=32*1024**2):
    require(is_hash(pin), "Independently expected SHA256 required")
    path = real_file(path)
    with path.open("rb") as f:
        data = f.read(limit+1)
    require(len(data) <= limit and digest(data) == pin, "Pinned bytes or size differ: "+path.name)
    return data


def windows_path(value):
    require(type(value) is str and not any(ord(c) < 32 for c in value),
            "Windows path must be a string")
    path = PureWindowsPath(value)
    require(re.fullmatch(r"[A-Za-z]:", path.drive) and path.root == chr(92)
            and all(x not in (".", "..") and ":" not in x and not x.endswith((" ", "."))
                    for x in path.parts[1:]), "Noncanonical Windows path")
    return path


def validate(pins, documents, expected, stdout):
    require(set(pins) == set(NAMES) and all(is_hash(x) for x in pins.values()),
            "Incomplete or extra transfer inventory")
    require(pins["prepare/source-before.tsv"] == pins["prepare/source-after.tsv"] == SOURCE,
            "Source inventories differ from exact product")
    result = documents["prepare/result.json"]
    construction = documents["prepare/prepare-construction-inputs.json"]
    env = documents["prepare/environment.json"]
    outer = documents["work-run/result.json"]
    carrier = documents["carrier.json"]
    require(result["head"] == env["head"] == HEAD and result["tree"] == env["tree"] == TREE
            and result["sourceManifestSha256"] == env["sourceManifestSha256"] == SOURCE
            and env["base"] == BASE and env["scriptSha256"] == PACKET, "Source or packet identity differs")
    require(type(expected) is dict
            and set(expected) == {"task", "session", "machine", "userSid", "desktopSession", "reservationSha256"}
            and type(expected["task"]) is str and re.fullmatch(r"gh-1188-[a-z0-9-]+", expected["task"])
            and type(expected["session"]) is str and bool(expected["session"])
            and type(expected["machine"]) is str and bool(expected["machine"])
            and type(expected["userSid"]) is str and re.fullmatch(r"S-1-5-21(?:-[0-9]+){4}", expected["userSid"])
            and type(expected["desktopSession"]) is int and expected["desktopSession"] > 0
            and is_hash(expected["reservationSha256"]), "Independent operation identity required")
    require(outer["task"] == expected["task"]
            and all(env[k] == expected[k] for k in expected if k != "task")
            and type(env["desktopSession"]) is int
            and type(env["buildJobs"]) is int and env["buildJobs"] == 1
            and type(env["incremental"]) is int and env["incremental"] == 0
            and type(env["minFreeGiB"]) is int and 24 <= env["minFreeGiB"] <= 1024
            and env["cargoLockSha256"] == "34a88b376af8a825a42252d68b91e5e4dc81a350922af836e6e7a412300dddd5",
            "Operation identity or build controls differ")
    scratch = windows_path(outer["scratch"])
    require(len(scratch.parts) >= 4 and scratch.parts[-3:-1] == (".keld-work", "tmp"),
            "Outer scratch is outside managed temporary tree")
    lines = stdout.decode("utf-8-sig").splitlines()
    starts = [x[len("EVIDENCE "):] for x in lines if x.startswith("EVIDENCE ")]
    ends = [x[len("PREPARED_NOT_ACCEPTANCE evidence="):] for x in lines
            if x.startswith("PREPARED_NOT_ACCEPTANCE evidence=")]
    terminal_prefixes = ("PREPARED_NOT_ACCEPTANCE evidence=", "SCRIPTED_CELLS_PASS_MANUAL_GATES_PENDING evidence=",
                         "UNSIGNED_HOST_CELLS_PASS_SIGNED_AND_MANUAL_GATES_PENDING evidence=",
                         "SIGNED_HOST_CELLS_PASS_OTHER_GATES_PENDING evidence=")
    require(len(starts) == len(ends) == 1 and starts == ends and
            sum(x.startswith(terminal_prefixes) for x in lines) == 1 and
            not any(x.startswith("BLOCKED ") for x in lines),
            "Missing, duplicated or mixed Prepare run markers")
    require(lines.index("EVIDENCE " + starts[0]) < lines.index("PREPARED_NOT_ACCEPTANCE evidence=" + ends[0]),
            "Prepare run markers out of order")
    run = windows_path(starts[0])
    require(run.parent == scratch and re.fullmatch(r"gh1188-42feb-[a-f0-9]{32}", run.name),
            "Prepare run is not owned by the outer scratch")
    require(result["physicalFull85s"] == "NOT_EXECUTED"
            and result["failFirstMutants"] == "NOT_EXECUTED"
            and result["actualPidReuse"] == "NOT_CLAIMED"
            and result["mergeEligibility"] == "NOT_DECIDED", "Prepare terminal claims differ")
    require(set(result) == {"status", "head", "tree", "sourceManifestSha256", "mode",
                            "completedHost", "fullPhysicalAcceptance", "artifacts", "physicalFull85s",
                            "failFirstMutants", "actualPidReuse", "mergeEligibility"},
            "Unexpected Prepare terminal result fields")
    require(result["mode"] == "Prepare" and result["status"] == "PREPARED_NOT_ACCEPTANCE"
            and result["completedHost"] == [] and result["fullPhysicalAcceptance"] is False,
            "Expected actual preparation-only result")
    require(construction["source"] == HEAD and construction["scope"] == "PREPARATION_ONLY"
            and construction["signed"] is False
            and construction["signatureStatuses"] == {"original": "NotSigned", "embedded": "NotSigned"},
            "Preparation stage status differs")
    for field, label, name in (
        ("original","hook-host-image",IMAGES[0]), ("embedded","embedded-unsigned",IMAGES[1])
    ):
        stage = construction[field]
        require(type(stage) is dict and set(stage) == {"path","sha256"}
                and type(stage["path"]) is str and bool(stage["path"])
                and stage["sha256"] == pins[name]
                and result["artifacts"][label] == stage
                and documents["prepare/artifact-"+label+".json"] == stage, "Mixed preparation stage")
    original = windows_path(construction["original"]["path"])
    embedded = windows_path(construction["embedded"]["path"])
    require(original.is_relative_to(run / "target-hooks") and original.name == "keld-host.exe"
            and embedded == run / "embedded-UNSIGNED.exe", "Construction artifact belongs to another run")
    require(outer["schema"] == "keld.workspace-run/v1" and outer["source_head"] == HEAD
            and outer["session"] == env["session"] and type(outer["session"]) is str
            and bool(outer["session"]) and outer["state"] == "complete"
            and type(outer["exit_code"]) is int and type(outer["runner_exit_code"]) is int
            and outer["exit_code"] == outer["runner_exit_code"] == 0, "Outer managed Prepare receipt differs")
    for stream in ("stdout","stderr"):
        row = outer[stream]
        require(row["truncated"] is False and row["capture_error"] is None and
                type(row["omitted_bytes"]) is int and row["omitted_bytes"] == 0
                and type(row["retained_bytes"]) is int and type(row["total_bytes"]) is int
                and row["retained_bytes"] == row["total_bytes"]
                and row["retained_bytes"] >= 0, "Incomplete outer stream receipt")
    constants = {"schema":"keld.gh1188.acceptance-carrier/v1","head":HEAD,"tree":TREE,
                 "sourceManifestSha256":SOURCE,"features":"profile-test-hooks,kel135-profile-test-root",
                 "profile":"debug","appId":"dev.keld.fixture","signDescription":"keld.app-id/v1:dev.keld.fixture"}
    require(all(carrier.get(k)==v for k,v in constants.items()), "Carrier source or identity differs")
    values = [carrier.get(k) for k in ("unsignedSha256","embeddedSha256","signedSha256")]
    require(values == [pins[n] for n in IMAGES] and len(set(values))==3, "Carrier stage hashes differ")
    require(is_hash(carrier.get("publisherScope")) and type(carrier.get("certThumbprint")) is str
            and re.fullmatch("[a-fA-F0-9]{40}",carrier["certThumbprint"]), "Expected independent identity pins")
    return values


def check(root, index, index_pin, verifier):
    root = Path(root).absolute()
    require(root.is_dir() and ".." not in root.parts
            and not any(p.is_symlink() for p in (root,*root.parents)), "Invalid bundle directory")
    inventory = parse(read_pin(index,index_pin))
    require(set(inventory)=={"schema","files","operation"} and inventory["schema"]=="keld.v5-custody-transfer/v1",
            "Transfer inventory schema differs")
    pins = inventory["files"]
    require(type(pins) is dict and set(pins)==set(NAMES) and all(is_hash(v) for v in pins.values()),
            "Transfer inventory does not bind all required files")
    documents = {}
    streams = {}
    for name in NAMES:
        if name in IMAGES:
            # Actual structural comparator reads and hashes the same bytes.
            real_file(root/name)
            continue
        data = read_pin(root/name,pins[name])
        if name.endswith(".json"):
            documents[name]=parse(data)
        elif name.startswith("work-run/"):
            streams[name]=data
    values = validate(pins,documents,inventory["operation"],streams["work-run/stdout.log"])
    for stream in ("stdout","stderr"):
        require(len(streams["work-run/"+stream+".log"])==documents["work-run/result.json"][stream]["retained_bytes"],
                "Outer stream length differs")
    verifier=real_file(verifier)
    read_pin(verifier,VERIFIER)
    argv=[str(verifier)]
    for name,value in zip(IMAGES,values):
        argv.extend([str(real_file(root/name)),value])
    result=subprocess.run(argv,capture_output=True,timeout=90)
    require(result.returncode==0 and not result.stderr, "Structural comparator refused: "+result.stderr.decode(errors="replace"))
    receipt=parse(result.stdout)
    expected={"status":"STRUCTURAL_CHAIN_MATCH_ONLY","source_head":HEAD,
              "original_sha256":values[0],"embedded_sha256":values[1],"candidate_sha256":values[2],
              "body_equivalent_outside_ac8_fields":True,"authenticode_verified":False,
              "signer_custody_verified":False,"physical_acceptance":False}
    require(receipt==expected and all(receipt[k] is v for k,v in expected.items() if type(v) is bool),
            "Unexpected structural comparator output")
    read_pin(verifier,VERIFIER)
    return {"status":"RECEIPT_BINDING_AND_STRUCTURE_ONLY","source_head":HEAD,
            "transfer_index_sha256":index_pin,"carrier_receipt_sha256":pins["carrier.json"],
            "prepare_receipt_sha256":pins["prepare/result.json"],"comparator_sha256":VERIFIER,
            "structural_result":receipt,"external_authority_verified_by_tool":False,
            "authenticode_verified":False,"physical_acceptance":False,"merge_authority":False}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--bundle",type=Path,required=True)
    p.add_argument("--index",type=Path,required=True)
    p.add_argument("--index-sha256",required=True)
    p.add_argument("--verifier",type=Path,required=True)
    args=p.parse_args()
    try:
        print(json.dumps(check(args.bundle,args.index,args.index_sha256,args.verifier),indent=2))
    except (OSError,ValueError,KeyError,TypeError,AttributeError,RecursionError,subprocess.SubprocessError) as error:
        print("BLOCKED:",error,file=sys.stderr)
        return 2
    return 0


if __name__=="__main__":
    sys.exit(main())
