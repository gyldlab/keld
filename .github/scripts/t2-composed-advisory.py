"""GH-1188 supplemental hosted composition; never an installed/device receipt.

Use a separate ordinary Git repository and a new disposable managed task.
No changes to the source repositories, refs, credentials, signing or owners.
"""
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys

# Historical common source base and the independently pinned hosted event base.
BASE = "159e99955fe2175ed19ab9ad86e0981bcad9ae22"
EVENT_BASE = "12649ada87fe5c9f1f340cee96afb7fd6cb83168"
EVENT_BASE_TREE = "ca8b7331a1870a11a0720ec00b7bc93c5253a46e"
PRODUCT = "42feb516c4e8d6e7f7ce2c091c73e51324a4121f"
PRODUCT_TREE = "b2ed31bda3253e4137a4fd0acc42d364c18ec0e8"
RECOVERY = "cce0f0b503fedb047ee66d038ef4fb641f925d2f"
RECOVERY_TREE = "da76901cc8f389a844c6c99e1f890bbd192b3a8b"
OLD_ADVISORY = "ed8621436198d22be3d0fdded8f411d9b4377c2b"
QUALIFIED_ADVISORY = "7041e3b007658b0dd4fce67074edffba0945f775"
SHARED_CI = "d8a8e88f4a1f356099b50408245fd0b144861744"
SHARED_CI_TREE = "7ec3b88aeb49d2b60315edca0eb9d7c00f1bf9dc"
SHARED_PATHS = {
    ".github/workflows/ci.yml",
    "crates/keld-compat/tests/session_web_request.rs",
    "tools/ci_windows_just_unzip.ps1",
    "tools/ci_windows_just_unzip.test.ps1",
    "tools/ci_workflow_security.ts",
    "tools/ci_workflow_security.test.ts",
}
JUST_SHA = "a4587e6e6a0f048eb4323d572f97796059e96cb65264fe10330294d38c1fe2dd"
INVENTORY = "5f5dfb3ae93645013ee58286b81385973e0d597f0d94dbf8987d39470d9f6520"
BRANCH = "agent/gh-1188-t2-hosted-advisory-20261210"
ADVISORY_PATHS = {
    ".github/workflows/t2-windows-advisory.yml",
    ".github/scripts/t2-windows-advisory.ps1",
    ".github/scripts/t2-windows-advisory.test.ps1",
    ".github/scripts/t2-composed-advisory.py",
    ".github/scripts/t2-composed-advisory.test.py",
    ".github/scripts/t2-split-evidence/reconcile.py",
    ".github/scripts/t2-split-evidence/verify_bundle.py",
    ".github/scripts/t2-split-evidence/test_reconcile.py",
    ".github/scripts/t2-split-evidence/test_verify_bundle.py",
    ".github/scripts/t2-split-evidence/README.md",
    ".github/scripts/t2-split-evidence/accept-v5.ps1.b64",
}
TASK = "gh-1188-t2c"
SESSION = "t2c"
RECOVERY_TESTS = (
    "test_recover_serializes_live_same_task_but_not_other_allocation",
    "test_recover_process_death_after_git_add_preserves_original_lock",
    "test_recover_refuses_replacement_introduced_during_git_add",
    "test_clean_refuses_registration_created_after_scratch_inventory",
    "test_same_session_start_refuses_while_cleanup_owns_session",
    "test_cleanup_refuses_while_same_session_start_is_unpublished",
    "test_cleanup_refuses_after_same_session_start_process_death",
    "test_clean_refuses_registered_descendant_without_git_marker",
    "test_recover_refuses_assume_unchanged_existing",
    "test_recover_refuses_skip_worktree_existing",
    "test_recover_refuses_hidden_edit_after_real_git_add",
    "test_finish_refuses_hidden_edit_before_release",
    "test_clean_refuses_hidden_edit_in_another_released_task",
    "test_clean_refuses_release_receipt_replaced_after_planning",
    "test_malformed_prepared_cleanup_receipt_preserves_scratch",
    "test_cleanup_refuses_new_nested_repository_before_unlink",
    "test_partial_cleanup_records_removed_entries_and_failure",
    "test_invalid_post_cleanup_receipt_is_recorded_as_failure",
    "test_recovery_rejects_alternate_object_context_before_checkout",
    "test_recovery_rejects_unsupported_filter_in_original_tree_before_checkout",
    "test_cleanup_receipt_case_alias_requires_same_directory_identity",
    "test_cleanup_receipt_case_alias_requires_same_file_identity",
)
CLOSEOUT_TESTS = (
    "test_complete_receipt_refuses_hidden_index_edit",
    "test_clean_observation_refuses_replaced_index",
    "test_clean_observation_refuses_late_hidden_edit",
    "test_clean_observation_refuses_active_filter_without_executing_it",
    "test_clean_observation_refuses_reserved_literal_filter",
    "test_clean_observation_preserves_git_text_conversion",
)
NATIVE = {
    "Windows": (["--test", "windows_primary_generation"], "windows_primary_generation",
                "families::windows_primary_family_release_covers_real_crash_generations", True),
    "Linux": (["--lib"], "keld_runtime",
              "tests::unix_requested_restart_retires_inherited_capture", False),
}


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def hash_file(path):
    return digest(path.read_bytes())


def write_json(path, value):
    with path.open("x", encoding="utf-8", newline="\n") as out:
        json.dump(value, out, indent=2)
        out.write("\n")


def clean_env():
    env = dict(os.environ)
    for key in list(env):
        if key.startswith("GIT_CONFIG_") or key in {
            "GIT_DIR", "GIT_WORK_TREE", "GIT_COMMON_DIR", "GIT_INDEX_FILE",
            "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES",
            "GH_TOKEN", "GITHUB_TOKEN", "GITHUB_ENV", "GITHUB_OUTPUT",
            "GITHUB_PATH", "GITHUB_STEP_SUMMARY", "ACTIONS_RUNTIME_TOKEN",
            "ACTIONS_ID_TOKEN_REQUEST_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_URL",
        }:
            del env[key]
    env.update(GIT_NO_REPLACE_OBJECTS="1", GIT_NO_LAZY_FETCH="1",
               GIT_OPTIONAL_LOCKS="0", GIT_TERMINAL_PROMPT="0",
               GIT_REPLACE_REF_BASE="refs/replace/", CARGO_BUILD_JOBS="1",
               CARGO_INCREMENTAL="0", CARGO_PROFILE_TEST_DEBUG="0")
    return env


def command(cwd, env, argv, timeout=30, data=None):
    return subprocess.run([str(a) for a in argv], cwd=cwd, env=env,
                          input=data, capture_output=True, timeout=timeout)


def git(cwd, env, *args, data=None, timeout=30):
    result = command(cwd, env, ["git", *args], timeout, data)
    require(result.returncode == 0, f"Git {args[0]} failed: {result.stderr.decode(errors='replace')}")
    return result.stdout


def value(cwd, env, *args):
    return git(cwd, env, *args).decode().strip()


def event_head(event, env, parents):
    pr = event["pull_request"]
    require(env.get("GITHUB_ACTIONS") == "true" and env.get("GITHUB_EVENT_NAME") == "pull_request",
            "Only hosted pull_request execution")
    require(env.get("GITHUB_REPOSITORY") == "gyldlab/keld" and
            pr["head"]["repo"]["full_name"] == pr["base"]["repo"]["full_name"] == "gyldlab/keld",
            "Foreign repository")
    require(event["action"] in ("opened", "synchronize", "reopened") and pr["draft"] is True,
            "Draft event required")
    head = pr["head"]["sha"]
    require(type(head) is str and re.fullmatch("[a-f0-9]{40}", head) and head != OLD_ADVISORY,
            "Unexpected advisory head")
    require(pr["head"]["ref"] == BRANCH and pr["base"]["ref"] == "main" and pr["base"]["sha"] == EVENT_BASE,
            "Wrong branch or immutable base")
    require(type(pr["number"]) is int and pr["number"] == 1635 and
            env.get("GITHUB_REF") == "refs/pull/1635/merge" and parents == [EVENT_BASE, head],
            "Wrong PR or merge parents")
    return head


def entries(repo, env, head):
    rows = {}
    for entry in git(repo, env, "ls-tree", "-r", "-z", "--full-tree", head).split(b"\0"):
        if not entry:
            continue
        header, sep, name = entry.partition(b"\t")
        fields = header.decode().split()
        path = name.decode("utf-8")
        require(sep and len(fields) == 3 and fields[0] in ("100644", "100755")
                and fields[1] == "blob" and re.fullmatch("[a-f0-9]{40}", fields[2]),
                "Non-regular source object")
        require(not any(x in path for x in ('\\', ':', '"', '\r', '\n', '\t')) and
                all(p not in ("", ".", "..") for p in path.split("/")) and path not in rows,
                "Noncanonical or duplicate source path")
        rows[path] = (fields[0], fields[2])
    require(len({p.casefold() for p in rows}) == len(rows), "Case-colliding source paths")
    return rows


def changes(base, other):
    return {path for path in base.keys() | other.keys() if base.get(path) != other.get(path)}


def validate_shared_overlay(base, shared, advisory):
    # No arbitrary workflow changes may enter through the advisory head.
    # The six paths must be precisely the independently qualified CI repair,
    # including file modes and the test-only GH470 fixture.
    require(changes(base, shared) == SHARED_PATHS and not SHARED_PATHS & ADVISORY_PATHS,
            "Shared CI repair path scope differs")
    require(changes(shared, advisory) == ADVISORY_PATHS and not ADVISORY_PATHS & base.keys(),
            "Advisory/shared CI overlay differs")
    require(all(advisory.get(p) == shared.get(p) for p in SHARED_PATHS),
            "Shared CI repair bytes or modes differ")


def compose(repo, env, advisory, evidence):
    require(not git(repo, env, "replace", "--list"), "Replacement refs refused")
    require(value(repo, env, "rev-parse", PRODUCT + "^{tree}") == PRODUCT_TREE and
            value(repo, env, "rev-parse", RECOVERY + "^{tree}") == RECOVERY_TREE, "Source tree mismatch")
    require(value(repo, env, "rev-parse", SHARED_CI + "^{tree}") == SHARED_CI_TREE and
            value(repo, env, "merge-base", BASE, SHARED_CI) == BASE,
            "Qualified shared CI identity differs")
    require(value(repo, env, "merge-base", BASE, advisory) == BASE and
            all(command(repo, env, ["git", "merge-base", "--is-ancestor", h, advisory]).returncode == 0
                for h in (OLD_ADVISORY, QUALIFIED_ADVISORY, SHARED_CI)),
            "Advisory or shared CI ancestry mismatch")
    require(value(repo, env, "rev-parse", EVENT_BASE + "^{tree}") == EVENT_BASE_TREE and
            value(repo, env, "merge-base", BASE, EVENT_BASE) == BASE and
            value(repo, env, "merge-base", EVENT_BASE, SHARED_CI) == EVENT_BASE and
            value(repo, env, "merge-base", EVENT_BASE, advisory) == EVENT_BASE,
            "Hosted event base ancestry or tree mismatch")
    base = entries(repo, env, BASE)
    event_base = entries(repo, env, EVENT_BASE)
    require(changes(base, event_base) == {".github/workflows/ci.yml"},
            "Unexpected landed base path delta")
    source = {head: entries(repo, env, head) for head in (PRODUCT, RECOVERY, advisory)}
    validate_shared_overlay(base, entries(repo, env, SHARED_CI), source[advisory])
    expected = dict(base)
    changed = set()
    for head, rows in source.items():
        require(value(repo, env, "merge-base", BASE, head) == BASE, "Input base mismatch")
        paths = changes(base, rows)
        if head == advisory:
            require(paths == ADVISORY_PATHS | SHARED_PATHS, "Advisory path scope changed")
        require(not changed & paths, "Overlapping changes refused")
        changed |= paths
        for path in paths:
            if path in rows:
                expected[path] = rows[path]
            else:
                del expected[path]
    # Read actual Git blob bytes to bind the original qualified source, even
    # for paths intentionally changed by recovery or the advisory.
    inventory = bytearray()
    ordered = sorted(source[PRODUCT].items())
    request = "".join(oid + "\n" for _, (_, oid) in ordered).encode()
    raw = git(repo, env, "cat-file", "--batch", data=request, timeout=120)
    offset = 0
    for path, (_, oid) in ordered:
        end = raw.index(b"\n", offset)
        fields = raw[offset:end].decode().split()
        require(len(fields) == 3 and fields[:2] == [oid, "blob"] and fields[2].isdigit(),
                "Missing original product blob")
        start = end + 1
        end = start + int(fields[2])
        require(raw[end:end + 1] == b"\n", "Malformed original object stream")
        inventory.extend(f"{digest(raw[start:end])}\t{path}\n".encode())
        offset = end + 1
    require(offset == len(raw), "Unexpected trailing product objects")
    require(len(source[PRODUCT]) == 1379 and digest(inventory) == INVENTORY, "Product inventory mismatch")
    (evidence / "exact-product.tsv").write_bytes(inventory)
    current = PRODUCT
    for other in (RECOVERY, advisory):
        tree = value(repo, env, "merge-tree", "--write-tree", current, other)
        require(re.fullmatch("[a-f0-9]{40}", tree), "Composition tree not unique")
        current = git(repo, env, "-c", "user.name=Private validation",
                      "-c", "user.email=validation@example.invalid", "commit-tree", tree,
                      "-p", current, "-p", other, data=b"Private supplemental composition\n").decode().strip()
    require(entries(repo, env, current) == expected, "Composition lost or changed a source blob")
    git(repo, env, "switch", "--detach", current, timeout=120)
    git(repo, env, "update-ref", "refs/remotes/origin/main", current)
    require(not git(repo, env, "status", "--porcelain"), "Dirty composition")
    for path, (_, oid) in expected.items():
        f = repo / path
        require(f.is_file() and not f.is_symlink(), f"Missing regular checkout file: {path}")
        data = f.read_bytes()
        actual = hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest()
        require(actual == oid, f"Checkout bytes changed: {path}")
    receipt = {"product": PRODUCT, "recovery": RECOVERY, "advisory": advisory,
               "composition_base": BASE, "event_base": EVENT_BASE, "event_base_tree": EVENT_BASE_TREE,
               "shared_ci": SHARED_CI, "shared_ci_tree": SHARED_CI_TREE,
               "shared_ci_paths": sorted(SHARED_PATHS),
               "head": current, "tree": value(repo, env, "rev-parse", "HEAD^{tree}"),
               "changed_paths": len(changed), "product_inventory": INVENTORY,
               "physical": False, "signing": False, "merge_authority": False}
    write_json(evidence / "composition.json", receipt)
    return receipt


class Run:
    def __init__(self, repo, env, evidence):
        self.repo, self.env, self.evidence = repo, env, evidence
        self.count = 0

    def step(self, label, argv, timeout=120, expected=0, marker=None):
        self.count += 1
        stem = self.evidence / f"{self.count:02d}-{label}"
        args = [str(a) for a in argv]
        write_json(stem.with_suffix(".start.json"), {"argv": args, "timeout": timeout})
        # Direct file streams retain partial output on timeout and do not
        # wait on descendant-owned inherited capture pipes. The outer timeout
        # stops only its direct process; it makes no child-tree cleanup claim.
        out_path = stem.with_suffix(".stdout.log")
        err_path = stem.with_suffix(".stderr.log")
        code = None
        problem = None
        with out_path.open("xb") as out_file, err_path.open("xb") as err_file:
            try:
                result = subprocess.run(args, cwd=self.repo, env=self.env, stdin=subprocess.DEVNULL,
                                        stdout=out_file, stderr=err_file, timeout=timeout)
                code = result.returncode
            except (subprocess.TimeoutExpired, OSError) as exc:
                problem = type(exc).__name__
        out, err = out_path.read_bytes(), err_path.read_bytes()
        write_json(stem.with_suffix(".result.json"), {"exit": code, "error": problem,
                    "stdout_sha256": digest(out), "stderr_sha256": digest(err),
                    "terminal_direct_exit": code is not None})
        require(code == expected and (marker is None or marker.encode() in out + err),
                f"Failed boundary {label}; preserve receipts, no retry")
        print(f"PASS {label}: exit={code}", flush=True)
        return out

    def workspace(self, label, *args, **options):
        return self.step(label, [sys.executable, "-B", "tools/workspace.py", *args], **options)

    def assert_task(self, head):
        path = self.repo / ".keld-work/worktrees" / TASK
        ref = "refs/heads/agent/" + TASK
        tree = value(self.repo, self.env, "rev-parse", head + "^{tree}")
        require(value(self.repo, self.env, "rev-parse", "HEAD") == head and
                value(self.repo, self.env, "rev-parse", "HEAD^{tree}") == tree and
                value(path, self.env, "rev-parse", "HEAD") == head and
                value(path, self.env, "rev-parse", "HEAD^{tree}") == tree and
                value(path, self.env, "symbolic-ref", "HEAD") == ref and
                value(self.repo, self.env, "rev-parse", ref) == head,
                "Managed source identity changed")
        require(os.path.samefile(value(path, self.env, "rev-parse", "--show-toplevel"), path) and
                os.path.samefile(value(path, self.env, "rev-parse", "--path-format=absolute",
                                       "--git-common-dir"), self.repo / ".git"),
                "Managed physical checkout identity changed")
        fields = git(self.repo, self.env, "worktree", "list", "--porcelain", "-z").split(b"\0")
        rows, row = [], {}
        for field in fields:
            if field:
                key, _, item = field.decode().partition(" ")
                require(key not in row, "Ambiguous worktree field")
                row[key] = item
            elif row:
                rows.append(row)
                row = {}
        if row:
            rows.append(row)
        matches = [x for x in rows if x.get("branch") == ref or
                   os.path.normcase(os.path.abspath(x.get("worktree", ""))) ==
                   os.path.normcase(str(path))]
        require(len(matches) == 1 and matches[0].get("branch") == ref and
                "locked" not in matches[0] and "prunable" not in matches[0] and
                os.path.samefile(matches[0]["worktree"], path), "Managed Git registration changed")
        require(not os.path.lexists(path / ".keld-work") and
                not git(path, self.env, "status", "--porcelain") and
                not git(self.repo, self.env, "status", "--porcelain") and
                not git(self.repo, self.env, "replace", "--list"), "Managed source changed")
        # Verify physical raw bytes against the composed source object IDs,
        # including files Git filters or index flags could otherwise conceal.
        for rel, (_, oid) in entries(self.repo, self.env, head).items():
            f = path / rel
            require(f.is_file() and not f.is_symlink(), "Managed file identity changed")
            data = f.read_bytes()
            require(hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == oid,
                    f"Managed raw source changed: {rel}")
        return hash_file(path.with_suffix(".json"))

    def managed(self, label, head, argv, timeout=180):
        pin = self.assert_task(head)
        directory = self.repo / ".keld-work/sessions" / SESSION / "evidence"
        before = set(directory.glob("run-*"))
        problem = None
        try:
            self.workspace(label, "run", TASK, "--session", SESSION, "--log-limit-mib", "32",
                           "--", *argv, timeout=timeout)
        except Exception as exc:
            problem = exc
        created = sorted(set(directory.glob("run-*")) - before)
        # Archive observed owned receipt bytes even when the child or wrapper
        # fails. An incomplete/timeout observation never qualifies as a pass.
        archive = self.evidence / label
        archive.mkdir(exist_ok=False)
        hashes = {}
        if len(created) == 1 and re.fullmatch(r"run-[0-9a-f]{32}", created[0].name):
            path = created[0]
            require(path.is_dir() and not path.is_symlink(), "Unsafe managed receipt directory")
            for name in ("result.json", "stdout.log", "stderr.log"):
                file = path / name
                if file.is_file() and not file.is_symlink():
                    data = file.read_bytes()
                    (archive / name).write_bytes(data)
                    hashes[name] = digest(data)
        write_json(self.evidence / (label + "-sha256.json"),
                   {"files": hashes, "observed_run_dirs": [p.name for p in created],
                    "wrapper_succeeded": problem is None})
        if problem is not None:
            raise problem
        require(len(created) == 1 and len(hashes) == 3, "Missing or ambiguous managed receipt")
        row = json.loads((archive / "result.json").read_text())
        require(row["schema"] == "keld.workspace-run/v1" and row["source_head"] == head and
                row["task"] == TASK and row["session"] == SESSION and row["state"] == "complete" and
                row["exit_code"] == row["runner_exit_code"] == 0 and
                not row["stdout"]["truncated"] and not row["stderr"]["truncated"], "Invalid managed result")
        for stream in ("stdout", "stderr"):
            captured = archive / (stream + ".log")
            require(captured.stat().st_size == row[stream]["retained_bytes"] == row[stream]["total_bytes"]
                    and row[stream]["omitted_bytes"] == 0 and row[stream]["capture_error"] is None,
                    "Managed stream length mismatch")
        require(self.assert_task(head) == pin, "Managed original record changed")
        return archive


def lifecycle(run, composed):
    head = composed["head"]
    repo, env = run.repo, run.env
    path = repo / ".keld-work/worktrees" / TASK
    record = path.with_suffix(".json")
    run.workspace("allocate", "start", "gh-1188", "t2c", "--session", SESSION, "--base", head)
    original = record.read_bytes()
    pin = digest(original)
    ref = "refs/heads/agent/" + TASK
    require(value(path, env, "rev-parse", "HEAD") == value(repo, env, "rev-parse", ref) == head and
            not git(path, env, "status", "--porcelain"), "New private task changed")
    # Only our new, clean, private checkout. No force or source-owner operation.
    run.step("controlled-removal", ["git", "worktree", "remove", str(path)])
    require(not path.exists() and record.read_bytes() == original, "Controlled removal changed identity")
    args = ["recover", TASK, "--session", SESSION, "--expected-head", head, "--record-sha256", pin]
    run.workspace("global-refusal", "check", expected=2, marker="registration/branch is missing")
    run.workspace("owner-refusal", "recover", TASK, "--session", "wrong-owner", "--expected-head", head,
                  "--record-sha256", pin, expected=2, marker="another session")
    run.workspace("digest-refusal", *args[:-1], "0" * 64, expected=2, marker="record changed")
    run.workspace("preview", *args, marker="preview-missing-checkout")
    require(not path.exists() and record.read_bytes() == original, "Preview mutated identity")
    run.workspace("restore", *args, "--apply", marker="restored-original-checkout")
    require(record.read_bytes() == original and value(path, env, "rev-parse", "HEAD") == head and
            value(repo, env, "rev-parse", ref) == head and not git(path, env, "status", "--porcelain"),
            "Restored identity changed")
    run.workspace("reconciled", "check")
    return path, pin


def exact_result(listing, stdout, selector, system):
    require(listing.splitlines().count(selector + ": test") == 1,
            "Exact native selector absent or ambiguous")
    require(len(re.findall(r"(?m)^test result: ok\. 1 passed; 0 failed; 0 ignored;", stdout)) == 1
            and len(re.findall(r"(?m)^test " + re.escape(selector) + r" \.\.\. (?:KELD_T2_PRIMARY_FAMILIES[^\r\n]*\r?\n)?ok[ \t]*$", stdout)) == 1,
            "No exact 1/1 native result")
    if system == "Windows":
        require(re.search(r"KELD_T2_PRIMARY_FAMILIES .*enrolled=true sealed=true live_echo=true", stdout),
                "Real crash-generation witness missing")


def receipt_boundary(run, composed):
    head = composed["head"]
    directory = ".github/scripts/t2-split-evidence"
    checks = (
        ("split-receipt-controls", [sys.executable, "-B", directory + "/test_reconcile.py",
          str(run.evidence / "exact-product.tsv"), directory + "/accept-v5.ps1.b64"], 38),
        ("custody-binder-controls", [sys.executable, "-B", directory + "/test_verify_bundle.py"], 14),
        ("closeout-cleanliness", [sys.executable, "-B", "tools/test_session_closeout.py", "-v",
                                  *["CloseoutTests." + name for name in CLOSEOUT_TESTS]], len(CLOSEOUT_TESTS)),
    )
    result = {}
    for name, argv, count in checks:
        evidence = run.managed(name, head, argv, timeout=180)
        log = (evidence / "stderr.log").read_text(encoding="utf-8")
        require(f"Ran {count} tests" in log and re.search(r"(?m)^OK\s*$", log),
                "Exact receipt/closeout control denominator differs: " + name)
        result[name] = count
    return {"split_receipt_controls": result["split-receipt-controls"],
            "custody_binder_controls": result["custody-binder-controls"],
            "closeout_cleanliness_controls": result["closeout-cleanliness"],
            "receipt_scope": "METADATA_AND_DISPOSABLE_GIT_ONLY"}


def native(run, composed, system):
    options, target, selector, ignored = NATIVE[system]
    head = composed["head"]
    # Run the real composed workspace contract tests in the restored task;
    # each test creates its own disposable repository/process fixture.
    controls = run.managed("recovery-interleavings", head,
                           [sys.executable, "-B", "tools/test_workspace.py", "-v",
                            *["WorkspaceTests." + name for name in RECOVERY_TESTS]], timeout=360)
    log = (controls / "stderr.log").read_text()
    require(f"Ran {len(RECOVERY_TESTS)} tests" in log and re.search(r"(?m)^OK\s*$", log),
            "Recovery interleaving denominator differs")
    crate = run.repo / ".keld-work/worktrees" / TASK / "crates/keld-runtime"
    metadata = run.managed("cargo-metadata", head, ["cargo", "metadata", "--locked", "--no-deps",
                                                  "--format-version", "1"])
    packages = [p for p in json.loads((metadata / "stdout.log").read_text(encoding="utf-8"))["packages"]
                if p["name"] == "keld-runtime" and Path(p["manifest_path"]).resolve() ==
                (crate / "Cargo.toml").resolve()]
    require(len(packages) == 1, "Exact runtime Cargo package absent")
    native_target = "x86_64-pc-windows-msvc" if system == "Windows" else "x86_64-unknown-linux-gnu"
    source = crate / ("tests/windows_primary_generation.rs" if system == "Windows" else "src/lib.rs")
    build = run.managed("native-build", head, ["cargo", "test", "--locked", "--target", native_target,
                                             "-p", "keld-runtime", *options, "--no-run",
                                             "--message-format=json"], timeout=900)
    rows = []
    for line in (build / "stdout.log").read_text().splitlines():
        if not line.startswith("{"):
            continue
        item = json.loads(line)
        if (item.get("reason") == "compiler-artifact" and item.get("package_id") == packages[0]["id"]
                and item.get("target", {}).get("name") == target
                and Path(item["target"]["src_path"]).resolve() == source.resolve()
                and item.get("profile", {}).get("test") is True and item.get("executable")):
            rows.append(item)
    require(len(rows) == 1, "Wrong or ambiguous native executable")
    executable = Path(rows[0]["executable"]).resolve(strict=True)
    require(executable.is_relative_to((Path(run.env["CARGO_TARGET_DIR"]) / native_target).resolve()),
            "Foreign native-target executable")
    pin = hash_file(executable)
    flags = [selector, "--exact"] + (["--ignored"] if ignored else [])
    listed = run.managed("native-list", head, [str(executable), *flags, "--list", "--format", "terse"])
    require((listed / "stdout.log").read_text().splitlines().count(selector + ": test") == 1,
            "Exact native selector absent")
    require(hash_file(executable) == pin, "Executable changed")
    result = run.managed("native-case", head, [str(executable), *flags, "--nocapture", "--test-threads=1"])
    stdout = (result / "stdout.log").read_text(encoding="utf-8")
    exact_result((listed / "stdout.log").read_text(encoding="utf-8"), stdout, selector, system)
    require(hash_file(executable) == pin, "Executable changed after test")
    return {"selector": selector, "binary_sha256": pin, "cargo_package_id": packages[0]["id"],
            "native_target": native_target, "recovery_interleavings": len(RECOVERY_TESTS),
            "runtime": "PASS"}


ZIP_CASES = ("valid", "tampered-same-size", "truncated", "occupied-output")


def retain_zip_case_logs(root, evidence):
    # The qualified test helper writes inner logs outside the managed stdout.
    # Preserve the known, bounded raw logs even when its wrapper fails.
    archive = evidence / "shared-zip-case-logs"
    archive.mkdir(exist_ok=False)
    roots = sorted(root.iterdir())
    hashes = {}
    if roots:
        require(len(roots) == 1 and re.fullmatch(r"zip-controls-[0-9a-f]{32}", roots[0].name)
                and roots[0].is_dir() and not roots[0].is_symlink()
                and not roots[0].is_junction(), "Unexpected ZIP control evidence root")
        for name in ZIP_CASES:
            case = roots[0] / name
            if not os.path.lexists(case):
                continue
            require(case.is_dir() and not case.is_symlink() and not case.is_junction(),
                    "Unsafe ZIP case evidence directory")
            log = case / "result.log"
            if not os.path.lexists(log):
                continue
            require(log.is_file() and not log.is_symlink(), "Unsafe ZIP case log")
            with log.open("rb") as source:
                raw = source.read(1024 * 1024 + 1)
            require(len(raw) <= 1024 * 1024, "ZIP case log exceeds evidence bound")
            filename = name + ".log"
            (archive / filename).write_bytes(raw)
            hashes[filename] = digest(raw)
    write_json(archive / "manifest.json",
               {"files": hashes, "observed_roots": [p.name for p in roots],
                "complete": set(hashes) == {name + ".log" for name in ZIP_CASES}})
    return hashes


def shared_ci_boundary(run, composed, system, temp):
    # Exercise actual shared tooling from the recovered composed task, not
    # the original product checkout or an asserted result from another PR.
    head = composed["head"]
    semantic = run.managed("shared-semantic", head,
                           ["bun", "tools/ci_workflow_security.ts", "check", "."])
    require((semantic / "stdout.log").read_text(encoding="utf-8").strip() ==
            "CI workflow security semantics ok", "Composed shared semantic result differs")
    result = {"shared_semantic": "PASS"}
    if system == "Windows":
        # Private destination only; do not overwrite the runner's Cargo bin.
        # This is the exact qualified installer and real official release ZIP.
        bin_dir = temp / "t2c-private-bin"
        bin_dir.mkdir(exist_ok=False)
        powershell = shutil.which("pwsh")
        require(powershell is not None, "Missing native PowerShell")
        installer = [powershell, "-NoProfile", "-NonInteractive", "-File",
                     "tools/ci_windows_just_unzip.ps1"]
        installed = run.managed("shared-just-install", head,
                                installer + ["-Mode", "Install", "-CargoBin", str(bin_dir)])
        exe = bin_dir / "just.exe"
        require(exe.is_file() and not exe.is_symlink() and hash_file(exe) == JUST_SHA and
                "KELD_JUST_ZIP: exact archive and executable verified" in
                (installed / "stdout.log").read_text(encoding="utf-8"),
                "Composed just install identity differs")
        checked = run.managed("shared-just-verify", head, installer + ["-Mode", "Verify",
                               "-CargoBin", str(bin_dir), "-InstalledPath", str(exe)])
        require("KELD_JUST_ZIP: installed exact just 1.58.0 (" + JUST_SHA + ")" in
                (checked / "stdout.log").read_text(encoding="utf-8") and hash_file(exe) == JUST_SHA,
                "Composed just executable verification differs")
        zip_evidence = temp / "t2c-zip-controls"
        zip_evidence.mkdir(exist_ok=False)
        try:
            controls = run.managed("shared-zip-controls", head,
                                   [powershell, "-NoProfile", "-NonInteractive", "-File",
                                    "tools/ci_windows_just_unzip.test.ps1", "-Archive",
                                    str(temp / "keld-just-zip" / "tmp"), "-EvidenceRoot", str(zip_evidence)])
        finally:
            raw_case_hashes = retain_zip_case_logs(zip_evidence, run.evidence)
        stdout = (controls / "stdout.log").read_text(encoding="utf-8").splitlines()
        require([line for line in stdout if line.startswith("PASS ")] ==
                ["PASS " + name for name in ZIP_CASES]
                and stdout.count("PINNED ZIP CONTROLS PASS") == 1 and hash_file(exe) == JUST_SHA
                and set(raw_case_hashes) == {name + ".log" for name in ZIP_CASES},
                "Composed Windows ZIP control denominator differs")
        result.update(shared_just_sha256=JUST_SHA, shared_windows_zip_controls=4,
                      shared_zip_case_log_sha256=raw_case_hashes,
                      shared_just_scope="PRIVATE_RECOVERED_TASK")
    # The GH470 fixture is standalone and uses the actual composed Bun
    # packages. Compile exact test source in recovered work-run and execute
    # all five controls without changing test deadlines or corpus semantics.
    binary = temp / ("t2c-gh470.exe" if system == "Windows" else "t2c-gh470")
    require(not binary.exists(), "GH470 output already exists")
    build = ("import os,sys,subprocess;from pathlib import Path;"
             "env=dict(os.environ,CARGO_MANIFEST_DIR=str(Path.cwd()/'crates/keld-compat'));"
             "sys.exit(subprocess.call(sys.argv[1:],env=env))")
    run.managed("shared-probe-build", head, [sys.executable, "-B", "-c", build,
                "rustc", "--edition=2024", "-D", "warnings", "--test",
                "crates/keld-compat/tests/session_web_request.rs", "-o", str(binary)])
    pin = hash_file(binary)
    listing = run.managed("shared-probe-list", head, [str(binary), "--list", "--format", "terse"])
    expected = {
        "probe_child_control", "probe_deadline_reaps_non_exiting_child_and_preserves_success_output",
        "probe_output_roots_are_distinct_at_the_same_clock_tick",
        "web_request_on_before_request_file_url_filter_default_session_refuses_typed",
        "web_request_on_headers_received_default_session_refuses_typed",
    }
    names = [line[:-6] for line in (listing / "stdout.log").read_text().splitlines()
             if line.endswith(": test")]
    require(len(names) == len(expected) and set(names) == expected and hash_file(binary) == pin,
            "Composed GH470 selector denominator differs")
    run.env.pop("GH470_CHILD_CONTROL", None)
    cases = run.managed("shared-probe-tests", head, [str(binary), "--nocapture", "--test-threads=5"])
    output = (cases / "stdout.log").read_text(encoding="utf-8")
    require(len(re.findall(r"(?m)^test result: ok\. 5 passed; 0 failed; 0 ignored;", output)) == 1
            and all(re.search(r"(?m)^test " + re.escape(name) + r" \.\.\. ok\s*$", output)
                    for name in expected) and hash_file(binary) == pin,
            "Composed GH470 tests did not pass exactly")
    result.update(shared_probe_tests=5, shared_probe_sha256=pin)
    return result


def main():
    temp = Path(os.environ["RUNNER_TEMP"]).resolve(strict=True)
    evidence = temp / "keld-t2-composed-evidence"
    evidence.mkdir(exist_ok=False)
    identity = {"run_id": os.environ.get("GITHUB_RUN_ID"), "run_attempt": os.environ.get("GITHUB_RUN_ATTEMPT"),
                "merge_sha": os.environ.get("GITHUB_SHA"), "base": BASE,
                "event_base": EVENT_BASE, "event_base_tree": EVENT_BASE_TREE,
                "product": PRODUCT, "recovery": RECOVERY, "shared_ci": SHARED_CI,
                "physical": False, "signing": False}
    try:
        env = clean_env()
        system = platform.system()
        require(all(isinstance(identity[k], str) and re.fullmatch(r"[1-9][0-9]*", identity[k])
                    for k in ("run_id", "run_attempt")), "Missing hosted run identity")
        require(system in NATIVE and os.environ.get("RUNNER_OS") == system and platform.machine().lower() in ("amd64", "x86_64"),
                "Native hosted x64 runner required")
        source = Path(os.environ["GITHUB_WORKSPACE"]).resolve(strict=True) / "advisory"
        event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
        require(value(source, env, "rev-parse", "HEAD") == os.environ["GITHUB_SHA"], "Wrong merge checkout")
        advisory = event_head(event, os.environ, value(source, env, "show", "-s", "--format=%P", "HEAD").split())
        require(value(source, env, "rev-parse", "HEAD^{tree}") ==
                value(source, env, "rev-parse", advisory + "^{tree}"), "Unexpected event merge tree")
        identity["advisory"] = advisory
        identity["runner"] = system
        write_json(evidence / "admission.json", identity)
        repo = temp / "t2c"
        require(not repo.exists(), "Private repository already exists")
        git(source, env, "clone", "--no-hardlinks", "--local", "--no-checkout", str(source), str(repo), timeout=180)
        git(repo, env, "remote", "remove", "origin")
        require(not (repo / ".git/objects/info/alternates").exists(), "Shared object store refused")
        git(repo, env, "config", "core.autocrlf", "false")
        git(repo, env, "config", "maintenance.auto", "false")
        composed = compose(repo, env, advisory, evidence)
        run = Run(repo, env, evidence)
        toolchain = run.step("rustc", ["rustc", "-Vv"]).decode().splitlines()
        expected_host = "x86_64-pc-windows-msvc" if system == "Windows" else "x86_64-unknown-linux-gnu"
        require("release: 1.99.1" in toolchain and "host: " + expected_host in toolchain,
                "Wrong native Rust toolchain")
        require(run.step("bun", ["bun", "--version"]).decode().strip() == "1.4.4", "Wrong Bun version")
        env["CARGO_TARGET_DIR"] = str(temp / "t2c-target")
        require(not Path(env["CARGO_TARGET_DIR"]).exists(), "Existing Cargo target")
        path, record_pin = lifecycle(run, composed)
        controls = run.managed("advisory-controls", composed["head"],
                               [sys.executable, "-B", ".github/scripts/t2-composed-advisory.test.py"])
        require("Ran 14 tests" in (controls / "stderr.log").read_text(encoding="utf-8") and
                re.search(r"(?m)^OK\s*$", (controls / "stderr.log").read_text(encoding="utf-8")),
                "Advisory control denominator differs")
        result = receipt_boundary(run, composed)
        result.update(shared_ci_boundary(run, composed, system, temp))
        result.update(native(run, composed, system))
        require(run.assert_task(composed["head"]) == record_pin, "Final private source or record changed")
        run.workspace("final-integrity", "check")
        require(not git(repo, env, "remote"), "Private repository has a remote")
        write_json(evidence / "result.json", {**identity, **composed, **result,
                                              "record_sha256": record_pin, "scope": "HOSTED_COMPOSED_ONLY"})
    except Exception as exc:
        write_json(evidence / "blocked.json", {**identity, "status": "BLOCKED", "reason": str(exc)})
        raise


if __name__ == "__main__":
    main()
