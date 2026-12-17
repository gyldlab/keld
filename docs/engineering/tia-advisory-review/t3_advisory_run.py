"""Proposed isolated advisory producer. Never dispatches a workflow or modifies KELD."""
import argparse
import importlib
import hashlib
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import ssl
import tempfile
from urllib.request import Request, urlopen
import sys

import t3_advisory_compare as consumer

SUBJECT = "https://github.com/gyldlab/keld.git"
SECRET_ENV = {"GH_TOKEN", "GITHUB_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_TOKEN",
              "AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY", "AZURE_CLIENT_SECRET", "ACTIONS_RUNTIME_TOKEN"}

APPROVAL_ENV = "tia-advisory"
WORKFLOW = ".github/workflows/tia-advisory-core-leaf.yml"
REPOSITORY = "gyldlab/keld"
SUBJECT_FIELDS = {"pr", "base", "head", "preview", "tree", "preimage", "postimage"}

def public_get(path):
    # Read public metadata only. The official endpoint is TLS-authenticated.
    url = "https://api.github.com/repos/gyldlab/keld/" + path
    req = Request(url, headers={"User-Agent": "KELD-advisory-protection-readonly",
                                "Accept": "application/vnd.github+json"})
    with urlopen(req, timeout=18, context=ssl.create_default_context()) as response:
        consumer.require(response.status == 200 and response.geturl() == url,
                         "official GitHub advisory metadata unavailable")
        data = response.read(1_000_001)
    consumer.require(len(data) <= 1_000_000, "GitHub advisory metadata exceeded safe limit")
    return json.loads(data)

def dispatch_subject(event):
    raw = event["inputs"]["subject"]
    consumer.require(isinstance(raw, str) and len(raw) <= 4096, "invalid manual subject data")
    subject = json.loads(raw)
    consumer.require(isinstance(subject, dict) and set(subject) == SUBJECT_FIELDS,
                     "manual subject requires exactly seven immutable fields")
    return consumer.exact_subject(subject)

def protection(environment, run, pr_author):
    require = consumer.require
    require(environment["name"] == APPROVAL_ENV and type(environment["id"]) is int
            and environment["id"] > 0, "protected advisory environment is missing")
    rules = [r for r in environment["protection_rules"] if r["type"] == "required_reviewers"]
    require(len(rules) == 1 and rules[0].get("prevent_self_review") is True,
            "protected advisory environment must require reviewers and prevent self-approval")
    reviewers = {r["reviewer"]["id"] for r in rules[0]["reviewers"] if r["type"] == "User"}
    actors = {run["actor"]["id"], run["triggering_actor"]["id"], pr_author}
    require(all(type(x) is int and x > 0 for x in reviewers | actors) and bool(reviewers - actors),
            "no independently eligible named user reviewer is configured")
    return reviewers - actors

def agreement(subject, run, workflow, environment):
    frame = {"repository": REPOSITORY, "workflow_sha": workflow, "run_id": run["id"],
             "attempt": 1, "environment_id": environment["id"], "subject": subject}
    canonical = json.dumps(frame, sort_keys=True, separators=(",", ":"), ensure_ascii=True)
    return "KELD-TIA-APPROVE-SHA256 " + hashlib.sha256(canonical.encode("ascii")).hexdigest()

def approved_reviews(rows, environment, reviewers, comment):
    consumer.require(isinstance(rows, list) and len(rows) <= 100,
                     "approval history unavailable or ambiguous")
    scoped = [r for r in rows if any(e["id"] == environment["id"] and e["name"] == APPROVAL_ENV
                                     for e in r["environments"])]
    consumer.require(bool(scoped) and all(r["state"] == "approved" and r["user"]["id"] in reviewers
                                         and r.get("comment", "").strip() == comment for r in scoped),
                     "explicit independent environment approval of this exact subject was not proved")

def reviewed_dispatch(env, preflight, fetch=public_get):
    needed_job = "tia-advisory-preflight" if preflight else "tia-advisory-core-leaf"
    require = consumer.require
    require(env.get("GITHUB_REPOSITORY") == REPOSITORY and env.get("GITHUB_ACTIONS") == "true"
            and env.get("RUNNER_ENVIRONMENT") == "github-hosted"
            and env.get("GITHUB_EVENT_NAME") == "workflow_dispatch" and env.get("GITHUB_REF") == "refs/heads/main"
            and env.get("GITHUB_JOB") == needed_job
            and env.get("GITHUB_WORKFLOW_REF") == f"{REPOSITORY}/{WORKFLOW}@refs/heads/main",
            "unexpected hosted workflow identity")
    require(env.get("GITHUB_RUN_ATTEMPT") == "1"
            and re.fullmatch(r"[1-9][0-9]*", env.get("GITHUB_RUN_ID", ""))
            and re.fullmatch(r"[0-9a-f]{40}", env.get("GITHUB_WORKFLOW_SHA", "")),
            "only the first provider attempt is supported")
    require(not any(env.get(key) for key in SECRET_ENV) and not env.get("NEXTEST_RETRIES"),
            "advisory job must not receive credentials or retry overrides")
    event_path = Path(env["GITHUB_EVENT_PATH"])
    require(event_path.stat().st_size <= 1_000_000, "unexpected provider event size")
    event = json.loads(event_path.read_bytes())
    require(event["repository"]["private"] is False and event["repository"]["full_name"] == REPOSITORY,
            "unexpected provider event repository")
    subject = dispatch_subject(event)
    # The externally configured protection must already exist before matrix scheduling.
    environment = fetch("environments/" + APPROVAL_ENV)
    run_path = f'actions/runs/{env["GITHUB_RUN_ID"]}'
    run = fetch(run_path + "/attempts/1")
    require(run["id"] == int(env["GITHUB_RUN_ID"]) and run["run_attempt"] == 1
            and run["event"] == "workflow_dispatch" and run["head_branch"] == "main"
            and run["path"] == WORKFLOW and run["head_sha"] == subject["base"] == env["GITHUB_SHA"],
            "run was not dispatched on the reviewed current default-branch base")
    require(fetch("git/ref/heads/main")["object"]["sha"] == subject["base"],
            "actual main moved after dispatch")
    pr = fetch(f'pulls/{subject["pr"]}')
    verify_provider_view(subject, pr)
    reviewers = protection(environment, run, pr["user"]["id"])
    comment = agreement(subject, run, env["GITHUB_WORKFLOW_SHA"], environment)
    if not preflight:
        approved_reviews(fetch(run_path + "/approvals"), environment, reviewers, comment)
    return subject, comment
def run_command(cmd, cwd, env=None):
    subprocess.run(cmd, cwd=cwd, env=env, check=True)

def git_read(root, *args):
    return subprocess.check_output(["git", "--no-replace-objects", *args], cwd=root,
                                   text=True, encoding="utf-8").strip()

def verify_provider_view(lock, public_pr):
    """Read-only identity binding, not review, provenance or approval."""
    approved = (lock["pr"], lock["base"], lock["head"], lock["preview"])
    reported = (public_pr["number"], public_pr["base"]["sha"], public_pr["head"]["sha"],
                public_pr["merge_commit_sha"])
    consumer.require(reported == approved and public_pr["state"] == "open"
                     and public_pr["merged"] is False and public_pr["mergeable"] is True
                     and public_pr["base"]["ref"] == "main"
                     and public_pr["base"]["repo"]["full_name"] == "gyldlab/keld"
                     and public_pr["head"]["repo"]["full_name"] == "gyldlab/keld",
                     "GitHub provider PR moved, changed owner, or is unavailable for a preview")

def acquire(lock, output, env):
    output.mkdir(mode=0o700, exist_ok=False)
    root = output / "subject"
    root.mkdir()
    git_env = dict(env, GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
                   GIT_TERMINAL_PROMPT="0", GIT_NO_REPLACE_OBJECTS="1")
    git = ["git", "--no-replace-objects", "-c", "credential.helper=",
           "-c", "fetch.fsckObjects=true", "-c", "fetch.recurseSubmodules=no"]
    run_command([*git, "init", "-q"], root, git_env)
    run_command([*git, "config", "maintenance.auto", "false"], root, git_env)
    run_command([*git, "fetch", "--no-tags", "--depth=3", SUBJECT,
                 f'refs/pull/{lock["pr"]}/merge'], root, git_env)
    consumer.require(git_read(root, "rev-parse", "FETCH_HEAD") == lock["preview"],
                     "the actual provider preview moved; do not substitute another revision")
    consumer.require(git_read(root, "rev-list", "--parents", "-n1", lock["preview"])
                     == f'{lock["preview"]} {lock["base"]} {lock["head"]}'
                     and git_read(root, "rev-parse", lock["preview"] + "^{tree}") == lock["tree"]
                     and git_read(root, "rev-parse", lock["head"] + "^{tree}") == lock["tree"]
                     and git_read(root, "rev-list", "--parents", "-n1", lock["head"]) == f'{lock["head"]} {lock["base"]}',
                     "unreviewed source ancestry or preview tree")
    run_command([*git, "-c", "submodule.recurse=false", "checkout", "--quiet", "--detach",
                 lock["preview"]], root, git_env)
    return root

def preflight_local_ipc(platform):
    """Check a private pathname listener, not application admission or parity."""
    if platform != "ubuntu-latest":
        return
    # Use the same temporary-directory choice as Rust on Linux. Do not
    # attach to an existing socket or change permissions on the runner.
    try:
        parent = os.environ.get("TMPDIR", "/tmp")
        with tempfile.TemporaryDirectory(prefix="keld-tia-ipc-", dir=parent) as private:
            with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as listener:
                listener.bind(str(Path(private) / "app.sock"))
                listener.listen(1)
                listener.setblocking(False)
    except OSError as error:
        raise ValueError(f"Linux advisory preflight could not create a local IPC listener "
                         f"(errno {error.errno}); native test capability is unverified") from None


def prepare_dependencies(root, platform):
    preflight_local_ipc(platform)
    if platform == "ubuntu-latest":
        # The approved ephemeral runner or sysroot supplies these. Never call sudo.
        run_command(["pkg-config", "--exists", "gtk+-3.0", "webkit2gtk-4.1"], root)
    for argv, prefix in ((["rustc", "-V"], "rustc 1.99.1 ("),
                         (["cargo", "nextest", "--version"], "cargo-nextest 0.9.149 ("),
                         (["bun", "--version"], "1.4.4")):
        v = subprocess.check_output(argv, cwd=root, text=True).splitlines()[0]
        consumer.require(v.startswith(prefix) if prefix.endswith("(") else v == prefix,
                         "native tool does not match its reviewed pin")
    run_command(["cargo", "fetch", "--locked"], root)
    # Preserve the stock CI JS package-link prerequisite, within the disposable checkout only.
    for package in ("kipc", "api", "electron"):
        run_command(["bun", "install", "--frozen-lockfile"], root / "packages" / "@keld" / package)

def run_native(root, plan, scratch, platform, lock):
    # This is an explicitly proposed *advisory* entrypoint. It does not use or
    # modify the existing hosted-ordinary executor or its refusal logic.
    native = importlib.import_module("ci_validation_run")
    stock = importlib.import_module("ci_validation_execute")
    stock_qualify = importlib.import_module("ci_validation_qualify")
    identity = native.candidate(root)
    consumer.require(identity["dirty"] is False and identity["commit"] == plan["candidate"]["tested_commit"]
                     and identity["committed_tree"] == lock["tree"], "different native run input")
    full_observations, pairs = {}, []
    for package in ("keld-core", "keld-cli"):
        path = scratch / "full" / package
        status = native.run(root, ["--locked", "-p", package], output=path,
                            record_build_inputs=True, expected_identity=identity)
        consumer.require(status == 0, "fresh full-package execution failed")
        staged = consumer.stage_leg(path, scratch / "parity" / "full" / package)
        full_observations[package] = stock_qualify.observation(root, staged, bind_invocation=True)
    for u in plan["units"]:
        pkg, kind, name = u["package"], u["target"]["kind"], u["target"]["name"]
        path = scratch / "targets" / pkg / kind / name
        options = ["--locked", "-p", pkg, *(["--lib"] if kind == "lib" else ["--test", name])]
        if platform in u.get("test_cases", {}):
            cases = u["test_cases"][platform]
            options += ["-E", "(" + " | ".join(f"test(={case})" for case in cases) + ")"]
        contract = stock.unit_inventory_contract(u, platform)
        consumer.require(contract is not None, "missing stock target contract")
        status = native.run(root, options, output=path, record_build_inputs=True, expected_identity=identity,
                            expected_target_inventory=contract,
                            required_test_cases=u.get("required_test_cases", {}).get(platform, []))
        consumer.require(status == 0, "fresh exact advisory target execution failed")
        staged_target = consumer.stage_leg(path, scratch / "parity" / "targets" / pkg / kind / name,
                                           target_archive=True)
        full = full_observations[pkg]
        target = stock_qualify.observation(root, staged_target, bind_invocation=True)
        report = stock_qualify.target_parity_observations(full, target)
        pairs.append((report, consumer.bound_digests(full, target)))
    consumer.require(native.candidate(root) == identity and len(pairs) == 3,
                     "candidate changed or an explicit target pair is missing")
    return pairs

def bounded_summary(document):
    """Schema allowlist; never serialize candidate text, native logs or raw evidence."""
    require = consumer.require
    require(set(document) == {"schema", "candidate", "platform", "pairs", "origin_authenticated",
                              "required_check_authority", "reuse", "independent_replay_available"}
            and document["schema"] == "keld.t3-public-advisory-summary/v1",
            "invalid public summary")
    ids = document["candidate"]
    require(set(ids) == {"base_commit", "source_head", "tested_commit", "tested_tree"}
            and all(re.fullmatch(r"[0-9a-f]{40}", x) for x in ids.values())
            and document["platform"] in consumer.PLATFORMS, "invalid public subject metadata")
    require(document["origin_authenticated"] is False and document["required_check_authority"] is False
            and document["independent_replay_available"] is False
            and document["reuse"] == {"admissible": False}, "advisory summary cannot grant authority")
    seen = set()
    for item in document["pairs"]:
        require(set(item) == {"package", "kind", "target", "target_passed", "target_ignored",
                               "full_receipt_sha256", "full_invocation_sha256", "target_receipt_sha256",
                              "target_invocation_sha256"}, "unknown public field")
        identity = (item["package"], item["kind"], item["target"])
        require(identity in consumer.UNITS and identity not in seen, "unexpected advisory target")
        seen.add(identity)
        require(type(item["target_passed"]) is int and 0 < item["target_passed"] <= 1000
                and type(item["target_ignored"]) is int and 0 <= item["target_ignored"] <= 1000
                and all(re.fullmatch(r"[0-9a-f]{64}", item[k])
                        for k in ("full_receipt_sha256", "full_invocation_sha256", "target_receipt_sha256",
                                  "target_invocation_sha256")),
                "invalid bounded outcome or digest")
    require(seen == consumer.UNITS, "refuse an incomplete advisory result")
    encoded = json.dumps(document, sort_keys=True, separators=(",", ":"), ensure_ascii=True, allow_nan=False)
    require(len(encoded) <= 4096, "public advisory summary too large")
    return encoded

def retain(out, platform, plan, pairs):
    # No artifact uploader. Preserve raw evidence only on the ephemeral runner.
    require = consumer.require
    ids = {k: plan["candidate"][k] for k in ("base_commit", "source_head", "tested_commit", "tested_tree")}
    output = {"schema": "keld.t3-public-advisory-summary/v1", "candidate": ids, "platform": platform,
              "pairs": [], "origin_authenticated": False, "required_check_authority": False,
              "reuse": {"admissible": False}, "independent_replay_available": False}
    require(len(pairs) == len(plan["units"]) == 3, "missing native pair")
    for u, (pair, digests) in zip(plan["units"], pairs):
        pkg, kind, name = u["package"], u["target"]["kind"], u["target"]["name"]
        require(pair["matched"] is True and pair["candidate"]["commit"] == ids["tested_commit"]
                and pair["candidate"]["committed_tree"] == ids["tested_tree"], "unbound native comparison")
        counts = pair["counts"]
        output["pairs"].append({"package": pkg, "kind": kind, "target": name, **digests,
                                "target_passed": counts["target_passed"], "target_ignored": counts["target_ignored"]})
    (out / "summary.json").write_text(bounded_summary(output) + "\n", encoding="utf-8")

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--preflight", action="store_true")
    mode.add_argument("--check-approval", action="store_true")
    mode.add_argument("--platform", choices=consumer.PLATFORMS)
    mode.add_argument("--print-summary", type=Path)
    a = parser.parse_args()
    if a.print_summary is not None:
        consumer.require(a.print_summary.is_file() and a.print_summary.stat().st_size <= 4097,
                         "absent or oversized public summary")
        print("KELD_T3_ADVISORY_SUMMARY_V1 " + bounded_summary(
            json.loads(a.print_summary.read_text(encoding="utf-8"))))
        return
    env = os.environ.copy()
    lock, comment = reviewed_dispatch(env, a.preflight)
    if a.preflight:
        print("KELD_TIA_PUBLIC_SUBJECT", json.dumps(lock, sort_keys=True, separators=(",", ":")))
        print("Independent reviewer: verify public subject and record this exact environment review comment:")
        print(comment)
        return
    if a.check_approval:
        return
    platform = a.platform
    consumer.require(consumer.OS[platform] == sys.platform, "matrix does not match the native platform")
    runner = Path(env["RUNNER_TEMP"]).resolve(strict=True)
    output = runner / "keld-t3-advisory"
    root = acquire(lock, output, env).resolve(strict=True)
    consumer.require(git_read(root, "diff", "--no-ext-diff", "--no-textconv", "--no-renames",
                              "--name-only", lock["base"], lock["preview"]) == consumer.LEAF
                     and git_read(root, "rev-parse", f'{lock["base"]}:{consumer.LEAF}') == lock["preimage"]
                     and git_read(root, "rev-parse", f'{lock["preview"]}:{consumer.LEAF}') == lock["postimage"],
                     "unexpected files in reviewed candidate")
    os.environ["CARGO_TARGET_DIR"] = str(output / "native-target")
    prepare_dependencies(root, platform)
    plan, *_ = consumer.discover(root, lock)
    consumer.checked_plan(plan)
    scratch = output / "receipt-work"
    scratch.mkdir()
    pairs = run_native(root, plan, scratch, platform, lock)
    retain(output, platform, plan, pairs)

if __name__ == "__main__":
    try:
        main()
    except (KeyError, TypeError, ValueError, OSError, subprocess.CalledProcessError) as exc:
        print(f"advisory producer refused: {exc}", file=sys.stderr)
        sys.exit(1)
