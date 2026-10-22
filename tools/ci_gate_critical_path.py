#!/usr/bin/env python3
"""Offline, source-bound diagnosis of the first-attempt CI required bottleneck.

Run after tools/ci_attempt_metrics.py has validated complete API snapshots:

  python3 -B tools/ci_gate_critical_path.py --report attempt-metrics.json

The workflow source is read from *the report's exact head commit*, never the
currently checked-out workflow. No GitHub access, credentials, or writes occur.
This reports an observed last-finishing dependency chain. It does not predict
speedup, infer paid minutes, or turn a failed run into push-to-green evidence.
"""

import argparse
import datetime as dt
import json
import pathlib
import re
import subprocess
import sys


_JOB = re.compile(r"^  ([A-Za-z][A-Za-z0-9_-]*):\s*$")
_NAME = re.compile(r"^    name:\s*(.*?)\s*$")
_NEEDS = re.compile(r"^    needs:\s*(.*?)\s*$")
_ITEM = re.compile(r"^      - ([A-Za-z][A-Za-z0-9_-]*)\s*$")
_MATRIX_OS = "${{ matrix.os }}"


def _stamp(value):
    if not isinstance(value, str):
        raise ValueError("missing or invalid timestamp")
    try:
        parsed = dt.datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError as exc:
        raise ValueError("invalid timestamp") from exc
    if parsed.tzinfo is None or parsed.utcoffset() is None:
        raise ValueError("timestamp lacks timezone offset")
    return parsed.astimezone(dt.timezone.utc)


def _seconds(start, end):
    return round((end - start).total_seconds(), 3)


def _job_patterns(source):
    """Read the small explicit `jobs.*.{name,needs}` YAML subset, fail closed.

    Neither YAML interpolation nor aliases may decide a source graph silently.
    A workflow introducing them must receive an explicit parser review.
    """
    jobs = {}
    inside_jobs = False
    current = None
    needs_items = False
    for line in source.splitlines():
        if line == "jobs:":
            if inside_jobs:
                raise ValueError("duplicate jobs section")
            inside_jobs = True
            continue
        if not inside_jobs:
            continue
        if line and not line.startswith((" ", "#")):
            break
        match = _JOB.fullmatch(line)
        if match:
            current = match.group(1)
            if current in jobs:
                raise ValueError(f"duplicate workflow job {current}")
            jobs[current] = {"name": None, "needs": [], "has_needs": False}
            needs_items = False
            continue
        if current is None:
            continue
        match = _NAME.fullmatch(line)
        if match:
            if jobs[current]["name"] is not None:
                raise ValueError(f"duplicate job name for {current}")
            name = match.group(1)
            if (name.startswith('"') and name.endswith('"')) or (
                name.startswith("'") and name.endswith("'")
            ):
                name = name[1:-1]
            if not name or ("${{" in name.replace(_MATRIX_OS, "")):
                raise ValueError(f"unsupported job name for {current}: {name}")
            jobs[current]["name"] = name
            needs_items = False
            continue
        match = _NEEDS.fullmatch(line)
        if match:
            if jobs[current]["has_needs"]:
                raise ValueError(f"duplicate needs for {current}")
            jobs[current]["has_needs"] = True
            raw = match.group(1)
            if not raw:
                needs_items = True
            elif re.fullmatch(r"[A-Za-z][A-Za-z0-9_-]*", raw):
                jobs[current]["needs"] = [raw]
                needs_items = False
            elif raw.startswith("[") and raw.endswith("]"):
                members = [item.strip() for item in raw[1:-1].split(",")]
                if not members or not all(re.fullmatch(r"[A-Za-z][A-Za-z0-9_-]*", item)
                                          for item in members):
                    raise ValueError(f"unsupported needs for {current}")
                jobs[current]["needs"] = members
                needs_items = False
            else:
                raise ValueError(f"unsupported needs for {current}")
            continue
        if needs_items:
            match = _ITEM.fullmatch(line)
            if match:
                jobs[current]["needs"].append(match.group(1))
                continue
            if line.startswith("      - "):
                raise ValueError(f"unsupported needs list for {current}")
            if line.strip() and not line.lstrip().startswith("#"):
                needs_items = False
        # Unrelated nested steps and matrices are ignored; dependencies must
        # always be top-level job properties at exactly four spaces.
    if not jobs:
        raise ValueError("no workflow jobs found")
    for job_id, job in jobs.items():
        if job["name"] is None:
            raise ValueError(f"job {job_id} has no observable name")
        if len(job["needs"]) != len(set(job["needs"])):
            raise ValueError(f"job {job_id} has duplicate dependencies")
        if any(dep not in jobs or dep == job_id for dep in job["needs"]):
            raise ValueError(f"job {job_id} has unknown or self dependency")
        job["pattern"] = re.compile(
            "^" + re.escape(job["name"]).replace(
                re.escape(_MATRIX_OS), r"([a-z0-9-]+)"
            ) + "$"
        )
    visiting, visited = set(), set()

    def visit(node):
        if node in visiting:
            raise ValueError("cycle in workflow needs")
        if node not in visited:
            visiting.add(node)
            for dep in jobs[node]["needs"]:
                visit(dep)
            visiting.remove(node)
            visited.add(node)

    for job_id in jobs:
        visit(job_id)
    gates = [key for key, item in jobs.items() if item["name"] == "CI required"]
    if len(gates) != 1:
        raise ValueError("expected one CI required job")
    gate = gates[0]
    if set(jobs[gate]["needs"]) != set(jobs) - {gate}:
        raise ValueError("CI required does not depend on every other workflow job")
    return jobs, gate


def analyse_gate(report, workflow_source):
    """Identify the observed first-attempt terminal dependency of CI required.

    Every source dependency and recorded job must be reconciled. A missing
    result or contradictory timestamp blocks attribution instead of being
    silently excluded. Skipped/unassigned terminal jobs are preserved, but
    they cannot substantiate a runner-time bottleneck.
    """
    sha = report.get("head_sha")
    if not isinstance(sha, str) or re.fullmatch(r"[0-9a-f]{40,64}", sha) is None:
        raise ValueError("report requires exact head_sha")
    attempts = report.get("attempts")
    if not isinstance(attempts, list) or not attempts or attempts[0].get("attempt") != 1:
        raise ValueError("first attempt evidence missing")
    attempt = attempts[0]
    rows = attempt.get("jobs")
    if not isinstance(rows, list):
        raise ValueError("first attempt jobs missing")
    workflow, gate_id = _job_patterns(workflow_source)
    observed = {key: [] for key in workflow}
    observed_names = set()
    for row in rows:
        if not isinstance(row, dict) or not isinstance(row.get("name"), str):
            raise ValueError("malformed observed job")
        if row["name"] in observed_names:
            raise ValueError(f"duplicate observed job name: {row['name']}")
        observed_names.add(row["name"])
        matches = [key for key, item in workflow.items()
                   if item["pattern"].fullmatch(row["name"])]
        if len(matches) != 1:
            raise ValueError(f"job name cannot map uniquely to source: {row['name']}")
        observed[matches[0]].append(row)
    if any(not group for group in observed.values()):
        missing = [key for key, group in observed.items() if not group]
        raise ValueError(f"workflow jobs missing in snapshot: {', '.join(missing)}")
    if len(observed[gate_id]) != 1:
        raise ValueError("CI required must have exactly one observed instance")
    gate = observed[gate_id][0]
    if gate.get("time_quality") != "ordered" or gate.get("status") != "completed":
        raise ValueError("CI required has no ordered completed interval")
    started = _stamp(gate.get("started_at"))
    finished = _stamp(gate.get("completed_at"))
    if started > finished:
        raise ValueError("CI required interval is reversed")

    def latest_dependency(job_id, child_start):
        candidates = []
        for need in workflow[job_id]["needs"]:
            for row in observed[need]:
                if row.get("time_quality") != "ordered" or row.get("status") != "completed":
                    raise ValueError(f"dependency has unverified timing: {row['name']}")
                end = _stamp(row.get("completed_at"))
                if end > child_start:
                    raise ValueError(f"dependency finishes after consumer started: {row['name']}")
                candidates.append((end, need, row))
        return sorted(candidates, key=lambda entry: (entry[0], entry[2]["name"]),
                      reverse=True)

    direct = latest_dependency(gate_id, started)
    if not direct:
        raise ValueError("CI required has no measured dependencies")
    last_time, last_id, last = direct[0]
    if last.get("execution_seconds") is None or not last.get("runner_assignment_observed"):
        raise ValueError("last-finishing dependency has no proven runner execution")

    def chain(job_id, row):
        dependencies = latest_dependency(job_id, _stamp(row.get("started_at")))
        if not dependencies:
            return [row["name"]]
        _, next_id, next_row = dependencies[0]
        return chain(next_id, next_row) + [row["name"]]

    runner_up = direct[1][0] if len(direct) > 1 else None
    ranked = [{
        "name": row["name"], "conclusion": row.get("conclusion"),
        "completed_at": row["completed_at"],
        "execution_seconds": row.get("execution_seconds"),
        "queue_seconds": row.get("queued_seconds"),
        "runner_assignment_observed": row.get("runner_assignment_observed"),
    } for _, _, row in direct]
    timed_steps = sorted((step for step in last.get("steps", [])
                          if step.get("time_quality") == "ordered"
                          and isinstance(step.get("seconds"), (float, int))),
                         key=lambda step: step["seconds"], reverse=True)
    return {
        "run_id": report.get("run_id"), "head_sha": sha,
        "attempt": 1, "ci_required_conclusion": gate["conclusion"],
        "first_attempt_success": gate["conclusion"] == "success"
            and attempt.get("ci_required_success_observed") is True,
        "created_to_required_completed_seconds": _seconds(
            _stamp(report.get("run_created_at")), finished
        ),
        "source_job_count": len(workflow),
        "observed_job_count": len(rows),
        "terminal_dependency_chain": chain(last_id, last) + [gate["name"]],
        "last_finished_dependency": last["name"],
        "last_finished_dependency_at": last["completed_at"],
        "runner_up_finished_at": direct[1][2]["completed_at"] if runner_up else None,
        "last_finisher_gap_seconds": _seconds(runner_up, last_time) if runner_up else None,
        "gate_wait_after_last_dependency_seconds": _seconds(last_time, started),
        "last_finisher_top_steps": [{"name": step["name"], "seconds": step["seconds"]}
                                    for step in timed_steps[:6]],
        "direct_dependencies_by_completion": ranked,
        "limitations": [
            "Observed last finisher is a hosted-attempt bottleneck, not a predicted speedup.",
            "Gap to runner-up is a conditional ceiling if all other jobs stay unchanged.",
            "A failed CI required job is failure timing, never time-to-green.",
            "Workflow source and job timestamps cannot prove required-lane router provenance.",
            "The report starts at GitHub workflow creation, not at a developer push.",
        ],
    }


def _workflow_at_commit(repository, sha):
    if re.fullmatch(r"[0-9a-f]{40,64}", sha) is None:
        raise ValueError("invalid source commit SHA")
    result = subprocess.run(
        ["git", "-C", str(repository), "show", f"{sha}:.github/workflows/ci.yml"],
        capture_output=True, text=True, check=False,
    )
    if result.returncode != 0:
        raise ValueError(f"exact workflow source unavailable for {sha}")
    return result.stdout


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=pathlib.Path, required=True,
                        help="validated JSON from tools/ci_attempt_metrics.py")
    parser.add_argument("--repository", type=pathlib.Path, default=pathlib.Path("."),
                        help="local repository containing the report's head SHA")
    parser.add_argument("--output", type=pathlib.Path,
                        help="optional JSON output file (stdout otherwise)")
    args = parser.parse_args(argv)
    try:
        report = json.loads(args.report.read_text(encoding="utf-8"))
        source = _workflow_at_commit(args.repository, report.get("head_sha"))
        result = analyse_gate(report, source)
        serialized = json.dumps(result, sort_keys=True, indent=2) + "\n"
        if args.output:
            args.output.write_text(serialized, encoding="utf-8")
        else:
            sys.stdout.write(serialized)
    except (OSError, ValueError, TypeError) as exc:
        parser.error(str(exc))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
