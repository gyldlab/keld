"""Private T3 Core-leaf receipt comparison; does not run, dispatch or authorize jobs."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
from shutil import copyfile
import subprocess
import sys
from tempfile import TemporaryDirectory

LEAF = "crates/keld-core/src/app_session/tests/handover_quit_deadline.rs"
PLATFORMS = ("ubuntu-latest", "macos-latest", "windows-latest")
ADAPTERS = ("ci_validation_run.py", "ci_validation_receipt.py", "ci_inputs.py",
            "ci_validation_plan.py", "ci_validation_build_inputs.py")
LOCK_FIELDS = {"schema", "enabled", "harness_repository", "pr", "base", "head", "preview", "tree",
               "preimage", "postimage"}
OS = dict(zip(PLATFORMS, ("linux", "darwin", "win32")))
UNITS = {("keld-core", "lib", "keld_core"), ("keld-cli", "test", "error_registry"),
         ("keld-cli", "test", "channel_table_scan")}

def require(condition, message):
    if not condition:
        raise ValueError(message)

def exact_subject(subject):
    fields = {"pr", "base", "head", "preview", "tree", "preimage", "postimage"}
    require(set(subject) == fields and type(subject["pr"]) is int and subject["pr"] > 0,
            "actual reviewed subject PR required")
    ids = fields - {"pr"}
    require(all(isinstance(subject[k], str) and re.fullmatch(r"[0-9a-f]{40}", subject[k]) for k in ids)
            and len({subject[k] for k in ("base", "head", "preview")}) == 3
            and subject["preimage"] != subject["postimage"], "valid reviewed Git object lock required")
    return subject

def reviewed_subject(lock):
    # Private independent replay may accept a separate offline owner scope file.
    require(set(lock) == LOCK_FIELDS and lock["schema"] == "keld.private-t3-advisory-lock/v1",
            "invalid reviewed subject lock")
    require(lock["enabled"] is True, "advisory lock is disabled pending independent CI approval")
    require(lock["harness_repository"] == "gyldlab/keld", "requires the reviewed KELD advisory repository")
    return exact_subject({k : lock[k] for k in ("pr", "base", "head", "preview", "tree", "preimage", "postimage")})

def check_git_root(top_level, root, decode):
    require(decode(top_level) == root, "checkout root differs from native Git root")

def checked_plan(plan):
    require(plan["mode"] == "reviewed-targets" and plan["precision"]["eligible"] is True
            and plan["router_source"] == "existing-router" and plan["result_reuse"] == "unsupported"
            and plan["changed_paths"] == [LEAF], "expected exact one-file reviewed T3 plan")
    ids = [(u["package"], u["target"]["kind"], u["target"]["name"]) for u in plan["units"]]
    require(len(ids) == len(UNITS) and set(ids) == UNITS, "expected Core and both CLI readers")
    require(all(set(u["platforms"]) == set(PLATFORMS) for u in plan["units"]),
            "all three native platforms required")
    return plan["candidate"]

def leg(packet, *parts):
    dest = packet.joinpath(*parts)
    require(dest.resolve() == dest and dest.is_dir(), "missing or linked receipt directory")
    require(not any(p.is_symlink() for p in dest.iterdir()), "linked evidence files refused")
    return dest

def snapshot(directory, parse, canonical_invocation):
    receipt, invocation = (directory / name for name in ("receipt.json", "invocation.json"))
    require(receipt.is_file() and receipt.stat().st_size < 4_000_000, "missing or oversized receipt")
    require(invocation.is_file() and invocation.stat().st_size < 4_000_000,
            "missing or oversized standalone invocation.json")
    raw, observed = receipt.read_bytes(), invocation.read_bytes()
    document = parse(raw)
    require(canonical_invocation(document["invocation"]) == observed,
            "standalone invocation differs from canonical receipt invocation")
    return document, hashlib.sha256(raw).hexdigest(), hashlib.sha256(observed).hexdigest()

def stage_leg(source, destination, *, target_archive=False):
    """Copy only the fixed advisory evidence into verifier-owned scratch."""
    destination.mkdir(parents=True)
    files = ("receipt.json", "invocation.json", "inventory.json", "junit.xml",
             "reporting.toml", "build-inputs.json")
    if target_archive:
        files += ("target-archive.tar.zst",)
    for name in files:
        file = source / name
        require(file.is_file() and not file.is_symlink(), "missing or linked advisory evidence")
        if name in ("receipt.json", "invocation.json"):
            require(file.stat().st_size < 4_000_000, "oversized advisory receipt or invocation")
        copyfile(file, destination / name)
    return destination


def matching_invocation(invocation, platform, origin, candidate, adapters):
    observed = invocation["candidate"]
    require(observed["dirty"] is False and observed["commit"] == candidate["tested_commit"]
            and observed["committed_tree"] == candidate["tested_tree"], "different tested Git candidate")
    require(invocation["platform"]["os"] == OS[platform]
            and bool(invocation["platform"]["architecture"]), "different native platform")
    require(invocation["origin"] == origin, "different reported repository/run/attempt/job")
    require(invocation["rustc"].startswith("rustc 1.99.1 (")
            and invocation["nextest"].startswith("cargo-nextest 0.9.149 ("),
            "different reviewed Rust or Nextest pin")
    require(invocation["adapter_sha256"] == adapters, "different stock adapter bytes")

def compare(root, packet, plan, origin, *, parity, target_contract, parse, adapters, canonical_invocation):
    candidate = checked_plan(plan)
    safe_packet = packet.resolve(strict=True)
    require(packet.absolute() == safe_packet, "linked evidence directory refused")
    packet = safe_packet
    require(packet != root and root not in packet.parents,
            "evidence must be outside the tested checkout")
    results = []
    with TemporaryDirectory(prefix="keld-tia-verify-") as staging:
        staged = Path(staging)
        for platform in PLATFORMS:
            full_by_package = {}
            for u in plan["units"]:
                pkg, kind, name = u["package"], u["target"]["kind"], u["target"]["name"]
                if pkg not in full_by_package:
                    full_by_package[pkg] = stage_leg(leg(packet, platform, "full", pkg),
                                                     staged / platform / "full" / pkg)
                full = full_by_package[pkg]
                narrow = stage_leg(leg(packet, platform, "targets", pkg, kind, name),
                                   staged / platform / "targets" / pkg / kind / name, target_archive=True)
                verified = [snapshot(d, parse, canonical_invocation) for d in (full, narrow)]
                for document, _, _ in verified:
                    matching_invocation(document["invocation"], platform, origin, candidate, adapters)
                report = parity(root, full, narrow)
                require(report["matched"] is True and report["required_check_authority"] is False
                        and report["reuse"] == {"admissible": False}, "invalid stock parity report")
                require(report["candidate"] == verified[0][0]["invocation"]["candidate"],
                        "stock report differs from retained candidate")
                scope = report["scope"]
                contract = target_contract(u, platform)
                cases = u.get("test_cases", {}).get(platform)
                expected = (len(set(cases) - set(contract["family_ignored_test_cases"]))
                            if cases is not None else contract["baseline"]["case_count"]
                            - len(contract["target_ignored_test_cases"]))
                required = u.get("required_test_cases", {}).get(platform, [])
                require(scope["locked"] is True and scope["package"] == pkg and scope["target"] == u["target"]
                        and scope["test_cases"] == cases and scope["required_test_cases"] == required
                        and scope["reviewed_target_inventory"] == contract,
                        "not the exact reviewed family/whole-reader scope")
                counts = report["counts"]
                require(expected > 0 and counts["target_passed"] == expected
                        and counts["target_ignored"] == len(contract["target_ignored_test_cases"]),
                        "different active/ignored case coverage")
                compiler = report.get("compiler_input_comparison")
                require(isinstance(compiler, dict), "missing direct compiler-input observations")
                results.append({"platform": platform, "unit": u["id"], "counts": counts,
                                "scope": scope, "direct_input_comparison": compiler,
                                 "full_receipt_sha256": verified[0][1], "target_receipt_sha256": verified[1][1],
                                "full_invocation_sha256": verified[0][2], "target_invocation_sha256": verified[1][2]})
    return {"schema": "keld.private-t3-advisory-pair/v1", "candidate": candidate,
            "reported_origin": origin, "origin_authenticated": False, "required_check_authority": False,
            "reuse": {"admissible": False}, "paired_case_parity": True, "pairs": results,
            "limitations": ["Receipts are candidate-controlled; provider/ref/attempt binding is separate.",
                            "Observed compiler paths are not an input completeness or reuse guarantee.",
                            "This report cannot replace ordinary required checks or authorize omission."]}

def discover(root, lock):
    lock = exact_subject(lock)
    base, tested, head = lock["base"], lock["preview"], lock["head"]

    def git_bytes(*args):
        return subprocess.check_output(["git", "--no-replace-objects", *args], cwd=root)

    def git(*args):
        return git_bytes(*args).decode("utf-8", "strict").strip()

    def preliminary_root(raw):
        end = b"\r\n" if os.name == "nt" and raw.endswith(b"\r\n") else b"\n"
        return Path(os.fsdecode(raw.removesuffix(end))).resolve(strict=True)

    top = git_bytes("rev-parse", "--show-toplevel")
    check_git_root(top, root, preliminary_root)
    require(git("rev-parse", "HEAD") == tested
            and git("rev-list", "--parents", "-n1", tested) == f"{tested} {base} {head}"
            and git("rev-list", "--parents", "-n1", head) == f"{head} {base}",
            "checkout and actual ordered PR preview parents must match")
    require(git("rev-parse", f"{tested}^{{tree}}") == git("rev-parse", f"{head}^{{tree}}") == lock["tree"],
            "unexpected reviewed preview or source tree")
    require(git("diff", "--no-ext-diff", "--no-textconv", "--no-renames", "--name-only", base, tested) == LEAF
            and git("rev-parse", f"{base}:{LEAF}") == lock["preimage"]
            and git("rev-parse", f"{tested}:{LEAF}") == lock["postimage"],
            "wrong reviewed witness or additional changes")
    require(not git("-c", "core.fsmonitor=false", "status", "--porcelain", "--untracked-files=all"),
            "require a clean isolated preview checkout before loading stock tools")
    require(not git("ls-files", "--others", "--ignored", "--exclude-per-directory=.gitignore",
                    "--", "tools"), "ignored files in stock tools refused")
    sys.path.insert(0, str(root / "tools"))
    import ci_validation_execute as stock
    import ci_validation_plan as planner
    import ci_validation_receipt as receipt
    import ci_validation_qualify as qualify
    import ci_validation_run as native
    check_git_root(top, root, native.decode_checkout_root)
    plan = planner.build_plan(root, base=base, tested=tested,
                              event="pull_request", source_head=head, require_local_coverage=True)
    adapters = {name: hashlib.sha256((root / "tools" / name).read_bytes()).hexdigest()
                for name in ADAPTERS}

    def canonical(value):
        return "".join(native.json_record_chunks(value)).encode("utf-8")

    return plan, qualify.target_parity, stock.unit_inventory_contract, receipt._inventory_json, adapters, canonical

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("root", "evidence", "lock"):
        parser.add_argument("--" + key, required=True, type=Path)
    for key in ("run-id", "attempt", "job"):
        parser.add_argument("--" + key, required=True)
    a = parser.parse_args()
    lock = reviewed_subject(json.loads(a.lock.read_text(encoding="utf-8")))
    origin = {"GITHUB_REPOSITORY": "gyldlab/keld", "GITHUB_RUN_ID": a.run_id,
              "GITHUB_RUN_ATTEMPT": a.attempt, "GITHUB_JOB": a.job}
    require(re.fullmatch(r"[1-9][0-9]*", a.run_id) and re.fullmatch(r"[1-9][0-9]*", a.attempt)
            and re.fullmatch(r"tia-advisory-[A-Za-z0-9_-]+", a.job),
            "an explicit GitHub run, attempt and separate advisory job are required")
    repo = a.root.resolve(strict=True)
    plan, parity, target_contract, parse, adapters, canonical = discover(repo, lock)
    result = compare(repo, a.evidence, plan, origin, parity=parity,
                     target_contract=target_contract, parse=parse, adapters=adapters, canonical_invocation=canonical)
    print(json.dumps(result, sort_keys=True, indent=2, allow_nan=False))

if __name__ == "__main__":
    try:
        main()
    except (KeyError, TypeError, ValueError, OSError, subprocess.CalledProcessError) as error:
        print("advisory comparison refused: " + str(error), file=sys.stderr)
        sys.exit(1)
