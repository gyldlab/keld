"""Choose a proven comparison and reviewed Rust test owners for a PR."""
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


def github(url):
    # Public metadata only. No token, PR-supplied endpoint, logs or cache payload.
    return json.loads(subprocess.check_output(
        ["curl", "-q", "--fail", "--silent", "--show-error", "--max-time", "5",
         "--max-filesize", "1048576", url]))


def previous(root, event, repo, base, source, get=github):
    """Accept only the immediately preceding successful run on this PR and base."""
    before = event.get("before", "")
    pr = event["pull_request"]
    if (event["action"] != "synchronize" or not re.fullmatch(r"[a-f0-9]{40}", before)
            or before in ("0" * 40, source) or not re.fullmatch(r"[\w.-]+/[\w.-]+", repo)
            or pr["head"]["repo"]["full_name"] != repo or pr["head"]["sha"] != source
            or pr["base"]["ref"] != "main" or pr["base"]["sha"] != base):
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
            or run["pull_requests"][0]["base"]["ref"] != "main"):
        return None
    # Workflow success alone need not imply a required job ran.
    jobs = get(f"{api}/actions/runs/{run['id']}/jobs?per_page=100")
    required = [job for job in jobs["jobs"] if job["name"] == "CI required"]
    if (jobs["total_count"] != len(jobs["jobs"]) or len(required) != 1
            or required[0]["head_sha"] != before or required[0]["run_id"] != run["id"]
            or required[0]["run_attempt"] != 1 or required[0]["status"] != "completed"
            or required[0]["conclusion"] != "success"):
        return None
    # Previous merge refs are replaced on synchronize. Reproduce the tree
    # locally and compare it to the actual GitHub commit before using it.
    old = get(f"{api}/git/commits/{match[1]}")
    if old["sha"] != match[1] or [p["sha"] for p in old["parents"]] != [base, before]:
        return None
    tree = git(root, "merge-tree", "--write-tree", base, before)
    if tree != old["tree"]["sha"]:
        return None
    return tree, run["id"]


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


def independent(root, base, earlier, head):
    if not changed(root, earlier, head):
        return True
    prior_sources = [path for path in changed(root, base, earlier) if not path.endswith(".md")]
    if not prior_sources:
        return True
    if not focus(root, prior_sources):
        return False
    # Ownership applies to the reviewed code. Changing a test vector or
    # deadline in place preserves it; new expressions can add arbitrary reads.
    # Retain punctuation, identifiers, paths and line boundaries verbatim.
    def shape(revision, path):
        text = git(root, "show", f"{revision}:{path}")
        return re.sub(r"(?<![\w./])(?:0x[0-9a-fA-F_]+|[0-9][0-9_]*)(?![\w./])", "#", text)
    return all(shape(base, path) == shape(earlier, path) for path in prior_sources)


def plan(root, base, head, source, env, get=github):
    if not supported(root, base, head):
        return base, ""
    reference = base
    event_path = env.get("GITHUB_EVENT_PATH")
    if event_path and env.get("GITHUB_RUN_ATTEMPT") == "1":
        try:
            event = json.loads(Path(event_path).read_bytes())
            prior = previous(root, event, env["GITHUB_REPOSITORY"], base, source, get)
            # An earlier edit can introduce a new consumer of today's input.
            # Unreviewed executable changes remain in scope even after success.
            if prior and supported(root, base, prior[0]) and independent(root, base, prior[0], head):
                reference = prior[0]
                print(f"CI impact: using verified run {prior[1]}, tree {reference}", file=sys.stderr)
        except (OSError, ValueError, TypeError, KeyError, subprocess.CalledProcessError) as exc:
            print(f"CI impact: prior proof unavailable ({type(exc).__name__}), checking PR", file=sys.stderr)
    paths = changed(root, reference, head)
    scope = focus(root, paths)
    if scope and not focus(root, changed(root, base, head)):
        scope = ""
    if scope:
        # Only the registry and ordinary crate owners are represented below.
        edges = ci_inputs.classify(root, paths, base=reference)
        if (not edges.get("test_only_registry") or any(value and key.startswith("input_")
                and key not in {"input_rust", "input_registry"} for key, value in edges.items())):
            scope = ""
    return reference, scope


def target_digest(raw, spec, platform, version):
    """Preserve the v1 inventory pins, including every sibling and ignored case."""
    [(binary, suite)] = raw["rust-suites"].items()
    target = spec["target"]
    if (suite["package-name"], suite["kind"], suite["binary-name"]) != (
            spec["package"], target["kind"], target["name"]):
        raise ValueError("unexpected test target")
    record = {"schema": "keld.nextest-target-inventory/v1", "nextest_version": version,
              "profile": "ci", "platform": platform, "package": spec["package"], "target": target,
              "suites": [{"binary_id": binary, "binary_name": target["name"],
                          "kind": target["kind"], "package_name": spec["package"]}],
              "cases": [{"binary_id": binary, "test_name": name,
                         "disposition": "ignored" if case["ignored"] else "selected"}
                        for name, case in sorted(suite["testcases"].items())]}
    return hashlib.sha256(json.dumps(record, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def selection(raw, inventory, spec, platform, version):
    digest = target_digest(raw, spec, platform, version)
    active = {case["test_name"] for case in inventory["selected"]}
    ignored = {case["test_name"] for case in inventory["ignored"]}
    required = set(spec.get("cases", active))
    if platform == "macos-latest" and "macos_cases" in spec:
        required = set(spec["macos_cases"])
    if (not required or not required <= active or not set(spec.get("ignored", [])) <= ignored
            or inventory["filtered"] or inventory["undiscovered_suites"]):
        raise ValueError("required native test missing, filtered or unexpectedly ignored")
    # New inventory or a whole integration target: run every active case.
    if digest != spec.get("inventory", {}).get(platform) or spec.get("whole"):
        return active
    return required


def run(root, env):
    import ci_validation_build_inputs as inputs
    import ci_validation_hosted_receipt as hosted
    import ci_validation_receipt as outcomes
    import ci_validation_run as native

    record = hosted.route(root, env)
    platform = record["platform"]
    policy = ci_inputs.load(root)
    approved = targets(policy)
    owners = [approved[name] for name in env["KELD_CI_FOCUS"].split()]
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
        if "inventory" in spec and platform not in spec["inventory"]:
            continue
        target = spec["target"]
        directory = native.allocate_output(root, work / str(index))
        config = directory / "reporting.toml"
        junit = directory / "junit.xml"
        native.write_reporting_config(config, junit)
        args = ["-p", spec["package"], "--profile", "ci", "--locked",
                "--tool-config-file", "keld-ci:" + config.as_posix()]
        args.extend(["--lib"] if target["kind"] == "lib" else ["--test", target["name"]])
        listing = native.run_native(["cargo", "nextest", "list", *args, "--message-format", "json"],
                                    cwd=root, stdout=subprocess.PIPE)
        if listing.returncode:
            return native.process_status(listing.returncode)
        raw, inventory = outcomes.inventory_details(listing.stdout)
        selected = selection(raw, inventory, spec, platform, version)
        if len(selected) != len(inventory["selected"]):
            args += ["-E", " | ".join("test(=" + name + ")" for name in sorted(selected))]
            filtered = native.run_native(["cargo", "nextest", "list", *args, "--message-format", "json"],
                                         cwd=root, stdout=subprocess.PIPE)
            if filtered.returncode:
                return native.process_status(filtered.returncode)
            raw, inventory = outcomes.inventory_details(filtered.stdout)
            if ({case["test_name"] for case in inventory["selected"]} != selected
                    or target_digest(raw, spec, platform, version) != spec["inventory"][platform]):
                raise ValueError("Nextest filter does not match the reviewed inventory")
        before = inputs.observe(root, listing.stdout, tracked=tracked)
        print(f"CI impact: {spec['package']} {target['name']} {len(selected)} active tests", flush=True)
        result = native.run_native(["cargo", "nextest", "run", *args, "--no-tests=fail"], cwd=root)
        if result.returncode:
            return native.process_status(result.returncode)
        verified = outcomes.reconcile(raw, junit.read_bytes(), result.returncode)
        if (before != inputs.observe(root, listing.stdout, tracked=tracked)
                or hosted.route(root, env) != record):
            raise ValueError("test inputs or checkout changed during execution")
        reports.append({"package": spec["package"], "target": target, "command": args,
                        "inventory_sha256": target_digest(raw, spec, platform, version),
                        "junit_sha256": native.digest(junit), "inventory": inventory, "outcomes": verified})
    if not reports or set(inputs.tracked_names(root)) != tracked or hosted.route(root, env) != record:
        raise ValueError("incomplete or changed focused test run")
    report = {**record, "schema": hosted.FOCUSED_SCHEMA, "targets": reports}
    hosted.emit("job", platform, report)
    native.write_json(work / "execution.json", report)
    return 0


if __name__ == "__main__":
    if sys.argv[1:] == ["run"]:
        sys.exit(run(Path.cwd(), os.environ))
    print(*plan(Path.cwd(), *sys.argv[1:], os.environ))
