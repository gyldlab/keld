"""Choose a proven comparison and reviewed Rust test owners for a PR."""
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

import ci_inputs


def git(root, *args):
    return subprocess.check_output(["git", "--no-replace-objects", *args], cwd=root).decode().rstrip("\n")


def github(url, token=""):
    # Use a fixed API origin, never redirect, and keep credentials out of argv.
    auth = ["--header", "@-"] if token else []
    return json.loads(subprocess.check_output(
        ["curl", "-q", "--fail", "--silent", "--show-error", "--max-time", "5",
         "--max-filesize", "1048576", *auth, url],
        input=f"Authorization: Bearer {token}\n".encode() if token else b""))


def recent(created_at):
    """A proof is usable only during the 24 hours after its original run."""
    if not isinstance(created_at, str):
        return False
    try:
        age = (datetime.now(timezone.utc) - datetime.fromisoformat(created_at)).total_seconds()
    except (ValueError, TypeError, OverflowError):
        return False
    return 0 <= age <= 86400


def previous(root, event, repo, base, source, get=github):
    """Accept only the immediately preceding successful run on this PR and base."""
    before = event.get("before", "")
    pr = event["pull_request"]
    if (event["action"] != "synchronize" or not re.fullmatch(r"[a-f0-9]{40}", before)
            or before in ("0" * 40, source) or not re.fullmatch(r"[\w.-]+/[\w.-]+", repo)
            or pr["head"]["repo"]["full_name"] != repo or pr["head"]["sha"] != source
            or not pr["base"]["ref"] or pr["base"]["repo"]["full_name"] != repo
            or pr["base"]["sha"] != base):
        return None
    # A force-push can keep the same base and tree while replacing history.
    if subprocess.run(["git", "--no-replace-objects", "merge-base", "--is-ancestor",
                       before, source], cwd=root).returncode != 0:
        return None
    api = f"https://api.github.com/repos/{repo}"
    runs = get(f"{api}/actions/workflows/ci.yml/runs?event=pull_request&head_sha={before}")
    if runs["total_count"] != 1 or len(runs["workflow_runs"]) != 1:
        return None
    run = runs["workflow_runs"][0]
    # pull_requests[].head.sha is live, so use the run's immutable head_sha.
    match = re.fullmatch(rf"CI PR {event['number']} ([a-f0-9]{{40}})", run["display_title"])
    if (not match or run["event"] != "pull_request" or run["head_sha"] != before
            or run["head_repository"]["full_name"] != repo or run["path"] != ".github/workflows/ci.yml"
            or run["status"] != "completed" or run["conclusion"] != "success"
            or run["run_attempt"] != 1 or type(run["id"]) is not int
            or len(run["pull_requests"]) != 1 or run["pull_requests"][0]["number"] != event["number"]
            or run["pull_requests"][0]["base"]["ref"] != pr["base"]["ref"]):
        return None
    # Workflow success alone need not imply a required job ran.
    jobs = get(f"{api}/actions/runs/{run['id']}/jobs?per_page=100")
    required = [job for job in jobs["jobs"] if job["name"] == "CI required"]
    if (jobs["total_count"] != len(jobs["jobs"]) or len(required) != 1
            or required[0]["head_sha"] != before or required[0]["run_id"] != run["id"]
            or required[0]["run_attempt"] != 1 or required[0]["status"] != "completed"
            or required[0]["conclusion"] != "success"):
        return None
    # Only a successful native step can record a fresh target. A green
    # aggregate or a previous reuse decision cannot issue another proof.
    if not recent(run.get("created_at")):
        return None
    proofs = {}
    for platform in ci_inputs.NATIVE_PLATFORMS.values():
        native = [job for job in jobs["jobs"] if job["name"] == f"clippy + test ({platform})"]
        if len(native) != 1:
            return None
        job = native[0]
        if (job["run_attempt"] != 1 or job["head_sha"] != before or job["run_id"] != run["id"]
                or job["status"] != "completed" or job["conclusion"] != "success"):
            return None
        steps = job.get("steps")
        if (not isinstance(steps, list) or any(not isinstance(step, dict)
                or not isinstance(step.get("name"), str) for step in steps)):
            return None
        tests = [step for step in steps if step["name"] == "test"]
        stamps = [step for step in steps if step["name"].startswith("Keld fresh")]
        if (len(tests) != 1 or tests[0].get("status") != "completed"
                or tests[0].get("conclusion") != "success" or len(stamps) != 1):
            return None
        stamp = stamps[0]
        if stamp.get("status") != "completed":
            return None
        if stamp["name"] == "Keld fresh " and stamp.get("conclusion") == "skipped":
            proofs[platform] = []
        elif (stamp.get("conclusion") == "success" and re.fullmatch(
                r"Keld fresh [0-9a-f]{64}(?: [0-9a-f]{64})?", stamp["name"])):
            proofs[platform] = stamp["name"].split()[2:]
        else:
            return None
    if not any(proofs.values()):
        return None
    # Previous merge refs are replaced on synchronize. Reproduce the tree
    # locally and compare it to the actual GitHub commit before using it.
    old = get(f"{api}/git/commits/{match[1]}")
    if old["sha"] != match[1] or [p["sha"] for p in old["parents"]] != [base, before]:
        return None
    tree = git(root, "merge-tree", "--write-tree", base, before)
    if tree != old["tree"]["sha"]:
        return None
    return {"tree": tree, "run": run["id"], "jobs": proofs, "created_at": run["created_at"]}


def changed(root, base, tip):
    return git(root, "diff", "--no-renames", "--name-only", "-z", base, tip, "--").split("\0")[:-1]


def targets(policy):
    # Only reviewed standalone Cargo tests have no second binary owner.
    # Run the whole integration binary, including newly discovered cases.
    owners = dict(policy.get("test_targets", {}))
    for package, names in policy.get("integration_tests", {}).items():
        for name in names:
            owners[f"{package}-{name}"] = {
                "path": f"crates/{package}/tests/{name}.rs", "package": package,
                "target": {"kind": "test", "name": name}, "whole": True}
    return owners


def focus(root, paths):
    owners = targets(ci_inputs.load(root))
    by_path = {value["path"]: name for name, value in owners.items()}
    if not paths or not all(path in by_path for path in paths):
        return ""
    names = {by_path[path] for path in paths}
    if any(not re.fullmatch("[a-z0-9_-]+", name) for name in names):
        raise ValueError("invalid test group identity")
    return " ".join(sorted(names))


def supported(root, base, tip):
    # Only existing source and prose edits may build on a previous green run.
    # Configuration, policies, new/deleted files and reader changes stay fresh.
    paths = changed(root, base, tip)
    if not paths or len(paths) > 200 or any(not re.fullmatch(
            r"(?:crates/[^/]+/(?:src|tests)/.+\.rs|packages/[^/]+/[^/]+/src/.+\.tsx?|docs/.+\.md|README\.md)",
            path) for path in paths):
        return False
    for revision in (base, tip):
        rows = git(root, "--literal-pathspecs", "ls-tree", "-z", revision, "--", *paths).split("\0")[:-1]
        if len(rows) != len(paths) or not all(row.startswith("100644 blob ") for row in rows):
            return False
    return not ci_inputs.classify(root, paths, base=base)["input_all"]


def independent(root, base, earlier):
    policy = ci_inputs.load(root)
    review = policy.get("reuse_review", {})
    commit = review.get("commit", "")
    if not re.fullmatch("[a-f0-9]{40}", commit) or not review.get("inputs"):
        return False
    # An older assessment of runtime reads cannot authorize a later base
    # with different sources. Compare only the reviewed crate closure.
    owners = targets(policy)
    paths = [owners[name]["path"] for name in policy["reusable_tests"]]
    if git(root, "--literal-pathspecs", "diff", "--name-only", commit, base, "--",
           *review["inputs"], *paths):
        return False
    prior_sources = changed(root, base, earlier)
    if not prior_sources or not set(prior_sources).issubset(paths):
        return False
    # Ownership applies to the reviewed code. Changing a test vector or
    # deadline in place preserves it; new expressions can add arbitrary reads.
    # Retain punctuation, identifiers, paths and line boundaries verbatim.
    def shape(revision, path):
        text = git(root, "show", f"{revision}:{path}")
        return re.sub(r"(?<![\w./])(?:0x[0-9a-fA-F_]+|[0-9][0-9_]*)(?![\w./])", "#", text)
    return all(shape(base, path) == shape(earlier, path) for path in prior_sources)


def plan(root, base, head, source, env, get=github):
    """Route all current obligations. Only a native runner may reuse a case."""
    paths = changed(root, base, head)
    scope = focus(root, paths)
    if not scope or not supported(root, base, head):
        return {}, ""
    edges = ci_inputs.classify(root, paths, base=base)
    if (not edges.get("test_only_registry") or any(value and key.startswith("input_")
            and key not in {"input_rust", "input_registry"} for key, value in edges.items())):
        return {}, ""
    event_path = env.get("GITHUB_EVENT_PATH")
    if event_path and env.get("GITHUB_RUN_ATTEMPT") == "1":
        try:
            event = json.loads(Path(event_path).read_bytes())
            prior = previous(root, event, env["GITHUB_REPOSITORY"], base, source, get)
            if (prior and supported(root, base, prior["tree"])
                    and independent(root, base, prior["tree"])):
                print(f"CI impact: checking fresh native evidence from run {prior['run']}", file=sys.stderr)
                return prior, scope
        except (OSError, ValueError, TypeError, KeyError, subprocess.CalledProcessError) as exc:
            print(f"CI impact: prior proof unavailable ({type(exc).__name__}), checking PR", file=sys.stderr)
    return {}, scope


def no_cargo_config(root, env):
    """Refuse reuse when Cargo can read configuration outside the key."""
    try:
        root = Path(root).resolve(strict=True)
        cargo_home = env.get("CARGO_HOME")
        if not cargo_home:
            home = env.get("HOME")
            if not home or not Path(home).is_absolute():
                return False
            cargo_home = str(Path(home) / ".cargo")
        cargo_home = Path(cargo_home)
        if not cargo_home.is_absolute():
            cargo_home = root / cargo_home
        directories = [parent / ".cargo" for parent in (root, *root.parents)] + [cargo_home]
        for directory in directories:
            for name in ("config", "config.toml"):
                try:
                    (directory / name).lstat()
                except FileNotFoundError:
                    continue
                return False
    except (OSError, RuntimeError, ValueError):
        return False
    return True


def native_key(root, env, spec, platform, inventory, version, observation):
    """Key for reviewed, deterministic integration tests with no runtime file reads."""
    import ci_validation_build_inputs as inputs
    import ci_validation_hosted_receipt as hosted

    # Windows can resolve DLLs from the executable directory regardless of PATH.
    if platform == "windows-latest":
        return None
    # A fixed loader path does not bind the library bytes at that path.
    if any(value and (name in ("LD_PRELOAD", "LD_AUDIT", "LD_LIBRARY_PATH") or name.startswith("DYLD_"))
           for name, value in env.items()):
        return None
    # A target runner can change the child environment without changing its path.
    if any(value and re.fullmatch(r"CARGO_TARGET_.+_RUNNER", name) for name, value in env.items()):
        return None
    if not no_cargo_config(root, env):
        return None
    image = [env.get(key) or env.get(key.upper()) for key in ("ImageOS", "ImageVersion", "RUNNER_ARCH")]
    if not isinstance(observation, dict) or observation.get("schema") != inputs.SCHEMA:
        return None
    suites = observation.get("suites")
    if not isinstance(suites, dict) or len(suites) != 1:
        return None
    [suite] = suites.values()
    if not isinstance(suite, dict) or "direct_inputs" not in suite:
        return None
    try:
        hosted.check_compiler_suite(suite)
    except ValueError:
        return None
    direct = suite["direct_inputs"]
    if (suite["status"] != "observed" or direct["status"] != "observed"
            or set(direct["tracked_inputs"]) != {spec["path"]}
            or any(direct[k] for k in ("external_input_count", "untracked_input_count",
                                       "unavailable_tracked_count", "environment_record_count"))):
        return None
    if not all(image):
        return None
    parents = git(root, "show", "-s", "--format=%P", "HEAD").split()
    if len(parents) != 2:
        return None
    # The base pins every shared source, manifest, configuration and tool.
    # require a test-only PR; no edited production source may share this key.
    rustc = subprocess.check_output(["rustc", "-Vv"], cwd=root, text=True)
    graph = subprocess.check_output(
        ["cargo", "tree", "--locked", "--offline", "-p", spec["package"], "--prefix", "depth",
         "--edges", "normal,build,dev", "--format", "{p}|{f}"], cwd=root, text=True)
    # Select build and loader settings explicitly; the environment also carries credentials.
    # MSVC link.exe prepends LINK and appends _LINK_ to its command line. These
    # settings do not prove the identity of runtime libraries loaded from disk.
    flags = {key: value for key, value in env.items()
             if key.startswith(("RUST", "NEXTEST_", "CARGO_PROFILE_", "CARGO_TARGET_",
                                "CARGO_BUILD_", "CARGO_ENCODED_", "LD_", "DYLD_"))
             or key in ("CARGO_INCREMENTAL", "LINK", "_LINK_", "GLIBC_TUNABLES")
             or (platform == "windows-latest"
                 and key.upper() in ("PATH", "PATHEXT", "SYSTEMROOT", "WINDIR"))}
    key = [parents[0], spec, direct, suite["binary_sha256"], platform, image, rustc, graph,
           flags, version, inventory]
    return hashlib.sha256(json.dumps(key, sort_keys=True).encode()).hexdigest()


def target_digest(raw, spec, platform, version):
    """Preserve the v1 inventory pins, including every sibling and ignored case."""
    [(binary, suite)] = raw["rust-suites"].items()
    target = spec["target"]
    if (suite["package-name"], suite["kind"], suite["binary-name"]) != (
            spec["package"], target["kind"], target["name"]):
        raise ValueError("unexpected test target")
    from ci_validation_receipt import inventory_details, target_digest as digest
    return digest(inventory_details(raw)[1], package=spec["package"], target=target,
                  platform=platform, version=version)


def selection(raw, inventory, spec, platform, version):
    digest = target_digest(raw, spec, platform, version)
    active = {case["test_name"] for case in inventory["selected"]}
    ignored = {case["test_name"] for case in inventory["ignored"]}
    required = set(spec.get("cases", active))
    if (not required or not required <= active or not set(spec.get("ignored", [])) <= ignored
            or inventory["filtered"] or inventory["undiscovered_suites"]):
        raise ValueError("required native test missing, filtered or unexpectedly ignored")
    # New inventory or a whole integration target: run every active case.
    if digest != spec.get("inventory", {}).get(platform) or spec.get("whole"):
        return active
    return required


def run(root, env, output=None):
    import ci_validation_build_inputs as inputs
    import ci_validation_hosted_receipt as hosted
    import ci_validation_receipt as outcomes
    import ci_validation_run as native

    record = hosted.route(root, env)
    platform = record["platform"]
    policy = ci_inputs.load(root)
    approved = targets(policy)
    names = env["KELD_CI_FOCUS"].split()
    owners = [approved[name] for name in names]
    prior = json.loads(env.get("KELD_CI_PROOFS") or "{}")
    fresh, reused = [], []
    readers = policy["registry_tests"]
    if not owners or not readers or {row["package"] for row in owners + readers} != set(record["packages"]):
        raise ValueError("test owners disagree with selected packages")
    version = native.NEXTEST_VERSION
    if not native.capture(root, ["cargo", "nextest", "--version"]).startswith(f"cargo-nextest {version} ("):
        raise ValueError("unexpected Nextest version")
    tracked = set(inputs.tracked_names(root))
    work = native.allocate_output(root, Path(env["RUNNER_TEMP"]) / ("keld-focus-" + os.urandom(16).hex()))
    reports = []
    for index, spec in enumerate(owners + readers):
        if not ci_inputs.applies(spec, platform):
            continue
        target = spec["target"]
        directory = native.allocate_output(root, work / str(index))
        config = directory / "reporting.toml"
        junit = directory / "junit.xml"
        native.write_reporting_config(config, junit)
        reporting = "keld-ci:" + config.as_posix()
        args = hosted.executor.focused_args(spec["package"], target, reporting)
        listing = native.run_native(["cargo", "nextest", "list", *args, "--message-format", "json"],
                                    cwd=root, stdout=subprocess.PIPE)
        if listing.returncode:
            return native.process_status(listing.returncode)
        raw, inventory = outcomes.inventory_details(listing.stdout)
        selected = selection(raw, inventory, spec, platform, version)
        if len(selected) != len(inventory["selected"]):
            args = hosted.executor.focused_args(spec["package"], target, reporting, selected)
            filtered = native.run_native(["cargo", "nextest", "list", *args, "--message-format", "json"],
                                         cwd=root, stdout=subprocess.PIPE)
            if filtered.returncode:
                return native.process_status(filtered.returncode)
            raw, inventory = outcomes.inventory_details(filtered.stdout)
            if ({case["test_name"] for case in inventory["selected"]} != selected
                    or target_digest(raw, spec, platform, version) != spec["inventory"][platform]):
                raise ValueError("Nextest filter does not match the reviewed inventory")
        digest = target_digest(raw, spec, platform, version)
        before = inputs.observe(root, listing.stdout, tracked=tracked)
        key = None
        if index < len(names) and names[index] in policy.get("reusable_tests", []):
            try:
                key = native_key(root, env, spec, platform, digest, version, before)
            except (OSError, subprocess.CalledProcessError, UnicodeError) as exc:
                print(f"CI impact: context unavailable ({type(exc).__name__}), running fresh", file=sys.stderr)
        if (key and isinstance(prior, dict) and recent(prior.get("created_at"))
                and key in prior.get("jobs", {}).get(platform, [])):
            print(f"CI impact: reusing {names[index]} from run {prior['run']}", flush=True)
            reused.append({"target": names[index], "run": prior["run"], "tree": prior["tree"], "key": key})
            continue
        print(f"CI impact: {spec['package']} {target['name']} {len(selected)} active tests", flush=True)
        result = native.run_native(["cargo", "nextest", "run", *args, "--no-tests=fail"], cwd=root)
        if result.returncode:
            return native.process_status(result.returncode)
        verified = outcomes.reconcile(raw, junit.read_bytes(), result.returncode)
        if (before != inputs.observe(root, listing.stdout, tracked=tracked)
                or hosted.route(root, env) != record):
            raise ValueError("test inputs or checkout changed during execution")
        if key and no_cargo_config(root, env):
            fresh.append(key)
        reports.append({"package": spec["package"], "target": target, "command": args,
                        "inventory_sha256": digest,
                        "junit_sha256": native.digest(junit), "inventory": inventory, "outcomes": verified})
    if not reports or set(inputs.tracked_names(root)) != tracked or hosted.route(root, env) != record:
        raise ValueError("incomplete or changed focused test run")
    report = {**record, "schema": hosted.FOCUSED_SCHEMA, "targets": reports, "reused": reused}
    hosted.emit("job", platform, report)
    native.write_json(work / "execution.json", report)
    if fresh and output:
        with open(output, "a", encoding="utf-8") as stream:
            print("fresh=" + " ".join(fresh), file=stream)
    return 0


if __name__ == "__main__":
    if sys.argv[1] == "run":
        sys.exit(run(Path.cwd(), os.environ, *sys.argv[2:]))
    token = sys.stdin.read().strip()
    prior, scope = plan(Path.cwd(), *sys.argv[1:], os.environ, lambda url: github(url, token))
    print(json.dumps(prior, separators=(",", ":")), scope)
