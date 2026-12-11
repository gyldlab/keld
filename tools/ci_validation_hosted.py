"""Observe the actual hosted candidate and existing ordinary test commands.

The observation is written to standard output. It is not a routing output, execution
receipt, required-check verdict or reusable result. Existing native commands
remain authoritative even when the comparison is unavailable or differs.
"""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys

import ci_validation_execute as executor
import ci_validation_hosted_receipt as fresh
import ci_validation_plan as planner


SCHEMA = "keld.ci-validation-hosted-observation/v1"
ROUTE_KEYS = executor.ROUTE_KEYS
ordinary_route = executor.ordinary_route


def ordinary_commands(plan: dict, route: dict) -> dict:
    """Describe, but do not execute, the current hosted ordinary package loop."""
    # Even when a local target plan qualifies, the current hosted lane owns
    # the complete package fallback.
    plan = planner.conservative_plan(plan)
    if route["rust"] == "false":
        if plan["units"] or route["packages"] or route["ubuntu_packages"]:
            raise ValueError("non-Rust observation has unexpected package units")
        return {}
    result = {}
    for platform in route["check_os"]:
        commands = []
        for package in executor.existing_route_packages(plan, platform):
            commands.append(executor.existing_hosted_command(package, platform))
        result[platform] = commands
    if not result:
        raise ValueError("Rust route has no platform")
    return result


def compare(plan: dict, expected: dict) -> dict:
    actual_route = ordinary_route(expected)
    planned_route = ordinary_route(plan["preserved_router"])
    differences = [key for key in ROUTE_KEYS if actual_route[key] != planned_route[key]]
    report = {
        "schema": SCHEMA, "advisory_only": True, "execution_observed": False,
        "result_reuse": "unsupported", "candidate_plan": plan,
        "existing_route": actual_route, "planned_route": planned_route,
        "different_fields": differences,
        "status": "different" if differences else "matched",
    }
    if not differences:
        report["ordinary_commands"] = ordinary_commands(plan, actual_route)
    return report


def observe(root: Path, environment: dict) -> dict:
    try:
        event = environment["GITHUB_EVENT_NAME"]
        comparison = {
            "base": environment["KELD_TIA_BASE_SHA"], "tested": environment["GITHUB_SHA"],
            "event": event,
            "source_head": environment["KELD_TIA_SOURCE_SHA"] if event == "pull_request" else None,
        }
        expected = {key: environment["KELD_TIA_" + key.upper()] for key in ROUTE_KEYS}
        plan = planner.build_plan(root, **comparison)
        return compare(plan, expected)
    except (KeyError, TypeError, ValueError, OSError, RecursionError,
            subprocess.CalledProcessError) as error:
        # Missing history and unsupported candidate shapes do not supply a
        # successful observation. Do not replace the existing full fallback.
        return {
            "schema": SCHEMA, "advisory_only": True, "execution_observed": False,
            "result_reuse": "unsupported", "status": "unavailable",
            "reason": type(error).__name__ + ": " + str(error),
        }


def log_payloads(text: str) -> list[str]:
    # GitHub CLI's formatted job log can contain real ANSI or visible ^[ escapes.
    clean = re.sub(r"(?:\x1b|\^\[)\[[0-?]*[ -/]*[@-~]", "", text)
    return [line.split("\t", 2)[-1].partition(" ")[2]
            for line in clean.splitlines() if line.count("\t") >= 2]


def logged_checkout(lines: list[str]) -> str:
    revisions = [lines[i + 1].strip() for i, line in enumerate(lines[:-1])
                 if line.startswith("[command]") and line.endswith(" log -1 --format=%H")]
    if len(revisions) != 1 or not planner.COMMIT.fullmatch(revisions[0]):
        raise ValueError("missing or ambiguous logged checkout revision")
    return revisions[0]


def logged_ordinary_step(lines: list[str]) -> dict:
    """Read successful ordinary-loop summaries, not native case receipts."""
    groups = [i for i, line in enumerate(lines) if line.startswith("##[group]Run ")]
    sections = [lines[start:end] for start, end in zip(groups, groups[1:] + [len(lines)])]
    ordinary = [section for section in sections
                if section[0] == '##[group]Run packages="$KELD_CI_PACKAGES"'
                and any('cargo nextest run -p "$package" --profile ci --no-tests=pass' in line
                        for line in section[:30])]
    if len(ordinary) != 1:
        raise ValueError("missing or ambiguous ordinary test step log")
    section = ordinary[0]
    end = section.index("##[endgroup]")
    header, output = section[:end], section[end + 1:]
    result = {}
    for key in ("packages", "ubuntu_packages"):
        prefix = "KELD_CI_" + key.upper() + ":"
        values = [line.strip()[len(prefix):].split() for line in header
                  if line.strip().startswith(prefix)]
        if len(values) != 1 or len(set(values[0])) != len(values[0]):
            raise ValueError("missing or ambiguous logged package selection")
        result[key] = values[0]
    summaries, run_ids = [], []
    summary = re.compile(r"Summary\s+\[\s*([0-9]+\.[0-9]+)s\]\s+([0-9]+) tests? run:"
                         r"\s+([0-9]+) passed,\s+([0-9]+) skipped")
    for line in output:
        line = line.strip()
        if line.startswith("Nextest run ID "):
            run_id = re.fullmatch(r"Nextest run ID ([0-9a-f-]{36}) with nextest profile: ci", line)
            if not run_id:
                raise ValueError("unsupported native run heading")
            run_ids.append(run_id[1])
        if line.startswith("Summary"):
            match = summary.fullmatch(line)
            if not match or int(match[2]) != int(match[3]):
                raise ValueError("unsupported or unsuccessful native summary")
            summaries.append({"seconds": float(match[1]), "passed": int(match[3]),
                              "skipped": int(match[4])})
    if len(run_ids) != len(summaries) or len(set(run_ids)) != len(run_ids):
        raise ValueError("native run headings and summaries disagree")
    return {**result, "native_summary_count": len(summaries),
            "reported_passed": sum(row["passed"] for row in summaries),
            "reported_skipped": sum(row["skipped"] for row in summaries),
            "reported_suite_seconds": round(sum(row["seconds"] for row in summaries), 3)}


def receipt_observation(lines, run, plan, route, platform, commands):
    """Bind normalized fresh receipt logs to the observed job and its plan.

    Repository agreement is checked against the saved run metadata, not an
    authentication of the operator-supplied archive. This does not reconstruct
    raw native XML or authorize reuse or omission.
    """
    repository = run.get("repository")
    full_name = repository.get("full_name") if isinstance(repository, dict) else None
    if (not isinstance(full_name, str)
            or not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", full_name)
            or any(part in (".", "..") for part in full_name.split("/"))):
        raise ValueError("saved workflow run has a missing or malformed repository")
    decoded = fresh.logged_execution("\n".join(lines))
    recorded = decoded["job"]
    identity = recorded["candidate"]
    origin = recorded.get("origin")
    expected_route = {"KELD_CI_PACKAGES": route["packages"],
                      "KELD_CI_UBUNTU_PACKAGES": route["ubuntu_packages"]}
    expected_packages = route["ubuntu_packages"] if platform == "ubuntu-latest" else route["packages"]
    if (recorded["platform"] != platform or identity["dirty"] is not False
            or identity["commit"] != plan["candidate"]["tested_commit"]
            or identity["committed_tree"] != plan["candidate"]["tested_tree"]
            or recorded["existing_route"] != expected_route
            or recorded["packages"] != expected_packages
            or not isinstance(origin, dict)
            or origin.get("GITHUB_REPOSITORY") != full_name
            or origin.get("GITHUB_RUN_ID") != str(run["id"])
            or origin.get("GITHUB_RUN_ATTEMPT") != str(run["run_attempt"])
            or origin.get("GITHUB_JOB") != "check"):
        raise ValueError("fresh receipt candidate, route or observed run identity differs")
    if len(commands) != len(expected_packages):
        raise ValueError("fresh receipt package count differs from ordinary commands")
    changed = set(plan["changed_paths"])
    positive_edges = []
    unresolved = []
    passed = ignored = 0
    for package, command in zip(expected_packages, commands):
        row = decoded["packages"][package]
        receipt = row["receipt"]
        actual = receipt["invocation"]["run_command"]
        if (actual[:-2] != command or actual[-2] != "--tool-config-file"
                or not actual[-1].startswith("keld-ci:")):
            raise ValueError("fresh receipt ordinary native command differs")
        result = receipt["outcomes"]
        passed += result["counts"]["passed"]
        ignored += result["counts"]["ignored"]
        for binary, info in sorted(row["build_inputs"]["suites"].items()):
            direct = info["direct_inputs"]
            matches = sorted(changed & set(direct["tracked_inputs"]))
            if matches:
                positive_edges.append({"package": package, "binary_id": binary,
                                       "changed_paths": matches,
                                       "passed_cases": [case["test_name"] for case in result["passed"]
                                                        if case["binary_id"] == binary]})
            if (info["status"] != "observed" or direct["status"] != "observed"
                    or direct["unavailable_tracked_count"] != 0):
                unresolved.append({"package": package, "binary_id": binary})
    return {"status": "normalized-fresh-receipts-matched", "packages": expected_packages,
            "passed": passed, "ignored": ignored, "observed_changed_input_edges": positive_edges,
            "unavailable_compiler_evidence": unresolved, "origin_authenticated": False,
            "required_check_authority": False, "reuse": {"admissible": False},
            "absence_is_not_independence": True}


def _job_attempt_identity(job):
    run_id = job["run_id"]
    attempt = job["run_attempt"]
    if type(run_id) is not int or run_id <= 0 or type(attempt) is not int or attempt <= 0:
        raise ValueError("invalid hosted job run or attempt identity")
    return run_id, attempt, job["head_sha"]


def observe_completed_pr(root: Path, evidence: Path) -> dict:
    """Compare a saved completed PR attempt with its actual clean merge checkout.

    The input is operator-collected GitHub API metadata and ordinary job logs.
    This report does not authenticate the archive or prove exact test identities.
    """
    run = json.loads((evidence / "run.json").read_text(encoding="utf-8"))
    pull_requests = run.get("pull_requests") if isinstance(run, dict) else None
    if (not isinstance(pull_requests, list) or len(pull_requests) != 1
            or not isinstance(pull_requests[0], dict)):
        raise ValueError("observation requires one PR metadata object")
    if (run["event"] != "pull_request" or run["status"] != "completed"
            or run["conclusion"] != "success"
            or type(run["id"]) is not int or run["id"] <= 0
            or type(run["run_attempt"]) is not int or run["run_attempt"] <= 0):
        raise ValueError("observation requires one completed successful PR attempt")
    pr = pull_requests[0]
    head = pr.get("head")
    base = pr.get("base")
    source_head = head.get("sha") if isinstance(head, dict) else None
    base_sha = base.get("sha") if isinstance(base, dict) else None
    if (not isinstance(source_head, str) or not planner.COMMIT.fullmatch(source_head)
            or not isinstance(base_sha, str) or not planner.COMMIT.fullmatch(base_sha)
            or not isinstance(run.get("head_sha"), str)
            or not planner.COMMIT.fullmatch(run["head_sha"])):
        raise ValueError("workflow run is missing exact PR source, base or tested merge identity")
    if source_head != run["head_sha"]:
        raise ValueError("run source head disagrees with PR")
    jobs = [json.loads(line) for line in (evidence / "jobs.jsonl").read_text(encoding="utf-8").splitlines()]
    ids = [job["id"] for job in jobs]
    if any(type(value) is not int or value <= 0 for value in ids) or len(ids) != len(set(ids)):
        raise ValueError("invalid or duplicate hosted job identity")
    if any(_job_attempt_identity(job) !=
           (run["id"], run["run_attempt"], run["head_sha"]) for job in jobs):
        raise ValueError("job metadata belongs to a different run, attempt or source head")

    def payloads(job):
        if job["status"] != "completed" or job["conclusion"] != "success":
            raise ValueError("observed hosted job did not succeed")
        return log_payloads((evidence / f"job-{job['id']}.log").read_text(encoding="utf-8"))

    routers = [job for job in jobs if job["name"] == "change router"]
    if len(routers) != 1:
        raise ValueError("missing or ambiguous change router job")
    lines = payloads(routers[0])
    tested = logged_checkout(lines)
    for key, value in (("KELD_CI_BASE_SHA", base_sha), ("KELD_CI_HEAD_SHA", source_head)):
        if [line.strip() for line in lines if line.strip().startswith(key + ":")] != [key + ": " + value]:
            raise ValueError("logged router comparison differs from saved PR identity")
    plan = planner.build_plan(root, base=base_sha, tested=tested, event="pull_request",
                              source_head=source_head)
    route = ordinary_route(plan["preserved_router"])
    expected = ordinary_commands(plan, route)
    observed = {}
    differences = []
    for job in jobs:
        name = re.fullmatch(r"clippy \+ test \(([^)]+)\)", job["name"])
        if not name or job["conclusion"] == "skipped":
            continue
        platform = name[1]
        if platform not in planner.PLATFORMS or platform in observed:
            raise ValueError("unknown or duplicate native job")
        if [step["conclusion"] for step in job["steps"] if step["name"] == "test"] != ["success"]:
            raise ValueError("ordinary test step did not complete successfully")
        lines = payloads(job)
        if logged_checkout(lines) != tested:
            raise ValueError("ordinary job checkout differs from router checkout")
        # Historical runs retain the old summary-only interpretation. A new
        # record must be complete and agree with the actual observed plan.
        workflow = root / ".github/workflows/ci.yml"
        expects_receipts = (workflow.is_file() and
                            "tools/ci_validation_hosted_receipt.py begin" in
                            workflow.read_text(encoding="utf-8"))
        if expects_receipts or any(line.startswith(fresh.LOG_PREFIX + " ") for line in lines):
            recorded = receipt_observation(lines, run, plan, route, platform,
                                           expected.get(platform, []))
            item = {"packages": route["packages"], "ubuntu_packages": route["ubuntu_packages"],
                    "native_summary_count": len(recorded["packages"]),
                    "reported_passed": recorded["passed"], "reported_skipped": recorded["ignored"],
                    "count_source": "normalized-receipts-ignored-not-all-skips",
                    "fresh_receipts": recorded}
        else:
            item = logged_ordinary_step(lines)
        observed[platform] = {"job_id": job["id"], **item}
        for key in ("packages", "ubuntu_packages"):
            if item[key] != route[key]:
                differences.append(platform + ":" + key)
        if item["native_summary_count"] != len(expected.get(platform, [])):
            differences.append(platform + ":summary-count")
    if set(observed) != set(expected):
        differences.append("native-platforms")
    return {"schema": SCHEMA, "role": "completed-hosted-log-observation", "advisory_only": True,
            "execution_receipt": False, "result_reuse": "unsupported",
            "status": "different" if differences else "matched",
            "run_id": run["id"], "run_attempt": run["run_attempt"],
            "candidate_plan": plan, "observed_native_jobs": observed,
            "different_fields": differences,
            "limits": "Historical summary counts or normalized fresh case receipts; "
                      "raw native reports and authenticated origin are not established by this archive."}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--evidence-dir", type=Path,
                        help="saved successful PR attempt metadata and ordinary job logs")
    options = parser.parse_args()
    root = Path.cwd().resolve()
    if options.evidence_dir is None:
        report = observe(root, dict(os.environ))
    else:
        try:
            report = observe_completed_pr(root, options.evidence_dir.resolve())
        except (KeyError, TypeError, ValueError, OSError, RecursionError, subprocess.CalledProcessError) as error:
            report = {"schema": SCHEMA, "advisory_only": True, "execution_receipt": False,
                      "result_reuse": "unsupported", "status": "unavailable",
                      "reason": type(error).__name__ + ": " + str(error)}
    print(json.dumps(report, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
