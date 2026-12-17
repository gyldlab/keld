"""Proposed isolated advisory producer. Never dispatches a workflow or modifies KELD."""
import argparse
import importlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import ssl
from urllib.request import Request, urlopen
import sys

import t3_advisory_compare as consumer

SUBJECT = "https://github.com/gyldlab/keld.git"
SECRET_ENV = {"GH_TOKEN", "GITHUB_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_TOKEN",
              "AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY", "AZURE_CLIENT_SECRET", "ACTIONS_RUNTIME_TOKEN"}
FILES = {"invocation.json", "inventory.json", "junit.xml", "reporting.toml",
         "receipt.json", "build-inputs.json", "target-archive.tar.zst"}

def lock_file(lock, env):
    verify = consumer.require
    consumer.reviewed_subject(lock)
    repo = lock["harness_repository"]
    verify(env.get("GITHUB_REPOSITORY") == repo, "requires the independently approved separate harness repository")
    verify(env.get("GITHUB_ACTIONS") == "true" and env.get("RUNNER_ENVIRONMENT") == "github-hosted"
           and env.get("GITHUB_EVENT_NAME") == "workflow_dispatch" and env.get("GITHUB_REF") == "refs/heads/main"
           and env.get("GITHUB_JOB") == "tia-advisory-core-leaf",
           "requires the separate reviewed stock GitHub-hosted advisory job")
    verify(all(re.fullmatch(r"[1-9][0-9]*", env.get(key, ""))
               for key in ("GITHUB_RUN_ID", "GITHUB_RUN_ATTEMPT"))
           and re.fullmatch(r"[0-9a-f]{40}", env.get("GITHUB_WORKFLOW_SHA", "")),
           "requires concrete provider run and workflow identity")
    verify(not any(env.get(key) for key in SECRET_ENV), "advisory producer must not receive credentials")
    verify(not env.get("NEXTEST_RETRIES"), "ambient retry override refused")
    event_path = env.get("GITHUB_EVENT_PATH")
    verify(bool(event_path), "missing provider identity document")
    event = json.loads(Path(event_path).read_text(encoding="utf-8"))
    verify(event["repository"]["private"] is True and event["repository"]["full_name"] == repo,
           "private independently reviewed harness is required for original archives")
    return lock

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

def read_provider_view(lock):
    # Public subject; TLS authenticates the official GitHub endpoint. No PAT.
    url = f'https://api.github.com/repos/gyldlab/keld/pulls/{lock["pr"]}'
    req = Request(url, headers={"User-Agent": "KELD-private-advisory-readonly",
                                "Accept": "application/vnd.github+json"})
    bound = 1_000_000
    with urlopen(req, timeout=25, context=ssl.create_default_context()) as response:
        consumer.require(response.status == 200 and response.geturl() == url,
                         "expected the official GitHub subject response")
        contents = response.read(bound + 1)
    consumer.require(len(contents) <= bound, "GitHub subject response exceeded limit")
    return json.loads(contents)

def acquire(lock, output, env):
    output.mkdir(mode=0o700, exist_ok=False)
    root = output / "subject"
    root.mkdir()
    git_env = dict(env, GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
                   GIT_TERMINAL_PROMPT="0", GIT_NO_REPLACE_OBJECTS="1")
    git = ["git", "--no-replace-objects", "-c", "credential.helper=",
           "-c", "fetch.fsckObjects=true", "-c", "fetch.recurseSubmodules=no"]
    run_command([*git, "init", "-q"], root, git_env)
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

def prepare_dependencies(root, platform):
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
    full_dirs, pairs = {}, []
    for package in ("keld-core", "keld-cli"):
        path = scratch / "full" / package
        status = native.run(root, ["--locked", "-p", package], output=path,
                            record_build_inputs=True, expected_identity=identity)
        consumer.require(status == 0, "fresh full-package execution failed")
        full_dirs[package] = path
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
        pairs.append(stock_qualify.target_parity(root, full_dirs[pkg], path))
    consumer.require(native.candidate(root) == identity and len(pairs) == 3,
                     "candidate changed or an explicit target pair is missing")
    return pairs

def retain(out, scratch, platform, plan, pairs):
    published = out / "collection" / platform
    published.mkdir(parents=True)
    # Allowlisted original evidence, not logs, env dumps, caches, or the full build directory.
    legs = [("full", p) for p in ("keld-core", "keld-cli")]
    legs.extend(("targets", *u) for u in sorted(consumer.UNITS))
    for parts in legs:
        src = consumer.leg(scratch, *parts)
        dest = published.joinpath(*parts)
        dest.mkdir(parents=True)
        names = FILES if parts[0] == "targets" else FILES - {"target-archive.tar.zst"}
        for name in sorted(names):
            f = src / name
            consumer.require(f.resolve() == f and f.is_file(), "missing original retained report")
            shutil.copyfile(f, dest / name)
    report = {"plan": plan, "pairs": pairs, "reported_workflow_sha": os.environ["GITHUB_WORKFLOW_SHA"],
              "origin_authenticated": False, "required_check_authority": False, "reuse": {"admissible": False}}
    (published / "advisory.json").write_text(json.dumps(report, sort_keys=True, indent=2) + "\n",
                                             encoding="utf-8")
    return published

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lock", type=Path, required=True)
    parser.add_argument("--check-lock", action="store_true")
    parser.add_argument("--platform", choices=consumer.PLATFORMS)
    a = parser.parse_args()
    env = os.environ.copy()
    lock = lock_file(json.loads(a.lock.read_text(encoding="utf-8")), env)
    if a.check_lock:
        return
    platform = a.platform
    consumer.require(platform is not None and consumer.OS[platform] == sys.platform,
                     "matrix does not match the native platform")
    verify_provider_view(lock, read_provider_view(lock))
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
    print(retain(output, scratch, platform, plan, pairs))

if __name__ == "__main__":
    try:
        main()
    except (KeyError, TypeError, ValueError, OSError, subprocess.CalledProcessError) as exc:
        print(f"advisory producer refused: {exc}", file=sys.stderr)
        sys.exit(1)
