#!/usr/bin/env python3
"""Offline, failure-preserving census of captured GitHub Actions attempts.

The input manifest names immutable run/attempt/jobs REST responses by SHA-256.
The per-run timing owner remains ci_attempt_metrics.py. Workflow dependencies
come from a separately captured YAML-at-head-sha source map, so its controlling
chain is observational, not independent proof of the event-executed workflow
or the selected-lane provenance (KEL-169). No network or credentials are used.
"""

import argparse
import collections
import datetime as dt
import hashlib
import json
import math
from pathlib import Path
import re
import statistics

from ci_attempt_metrics import analyse_run


def _snapshot(root, ref):
    if not isinstance(ref, dict) or not isinstance(ref.get("file"), str):
        raise ValueError("missing snapshot file reference")
    candidate = (root / ref["file"]).resolve()
    if not candidate.is_relative_to(root.resolve()) or not candidate.is_file():
        raise ValueError("snapshot outside capture directory or missing")
    raw = candidate.read_bytes()
    if hashlib.sha256(raw).hexdigest() != ref.get("sha256"):
        raise ValueError(f"snapshot SHA-256 mismatch: {ref['file']}")
    return json.loads(raw)


def _utc(value):
    if not isinstance(value, str):
        raise ValueError("missing required timestamp")
    out = dt.datetime.fromisoformat(value.replace("Z", "+00:00"))
    if out.tzinfo is None or out.utcoffset() is None:
        raise ValueError("timestamp must carry an offset")
    return out.astimezone(dt.timezone.utc)


def _stats(values):
    if not values:
        return {"count": 0, "median_seconds": None, "p95_seconds": None}
    values = sorted(values)
    return {
        "count": len(values),
        "median_seconds": round(statistics.median(values), 3),
        "p95_seconds": round(values[math.ceil(0.95 * len(values)) - 1], 3),
        "min_seconds": min(values),
        "max_seconds": max(values),
    }


def _wilson95(successes, total):
    if not total:
        return None
    z = 1.959963984540054
    p = successes / total
    denominator = 1 + z * z / total
    center = (p + z * z / (2 * total)) / denominator
    half = z * math.sqrt(p * (1 - p) / total + z * z / (4 * total * total)) / denominator
    return [round(center - half, 5), round(center + half, 5)]


def _name_key(name, definitions):
    for definition in definitions:
        template = str(definition["name"])
        pattern = re.escape(template)
        for field in ("os", "language"):
            pattern = pattern.replace(re.escape("$" + "{{ matrix." + field + " }}"), "[^)]+")
        if re.fullmatch(pattern, name):
            return definition["key"]
    return None


def _controlling_chain(raw_jobs, definitions, run_created):
    """Find the latest-finishing prerequisite chain; parallel siblings stay separate.

    GitHub does not expose a job's effective needs edges in REST. These edges
    come from the captured workflow at the run's head SHA. If attempt records
    have inconsistent clocks (common with inherited reruns), refuse the chain.
    """
    members = collections.defaultdict(list)
    for job in raw_jobs:
        key = _name_key(job["name"], definitions)
        if key is None:
            return {"status": "unknown", "reason": f"unmapped job {job['name']}"}
        members[key].append(job)
    definitions_by_key = {value["key"]: value for value in definitions}
    if len(members["required"]) != 1:
        return {"status": "unknown", "reason": "missing or duplicate CI required"}

    def walk(job, visited):
        if job["id"] in visited:
            raise ValueError("cycle in source-derived dependency chain")
        created, started, ended = (_utc(job[key]) for key in (
            "created_at", "started_at", "completed_at"
        ))
        if not created <= started <= ended:
            raise ValueError("inconsistent critical job clock")
        key = _name_key(job["name"], definitions)
        node = definitions_by_key[key]
        required = node["needs"]
        needs = required if isinstance(required, list) else [required] if required else []
        if not needs:
            return [job]
        predecessors = []
        for dependency in needs:
            if not members.get(dependency):
                raise ValueError(f"missing prerequisite {dependency}")
            for previous in members[dependency]:
                predecessors.append((_utc(previous["completed_at"]), previous))
        critical_predecessor = max(predecessors, key=lambda pair: (
            pair[0], pair[1]["id"]
        ))[1]
        if _utc(critical_predecessor["completed_at"]) > started:
            raise ValueError("prerequisite ended after dependent job started")
        return walk(critical_predecessor, visited | {job["id"]}) + [job]

    try:
        chain = walk(members["required"][0], set())
        elapsed = (_utc(chain[-1]["completed_at"]) - _utc(run_created)).total_seconds()
        component_wall = sum((_utc(j["completed_at"]) - _utc(j["created_at"])).total_seconds()
                             for j in chain)
        return {
            "status": "source_graph_observed",
            "job_ids": [job["id"] for job in chain],
            "job_names": [job["name"] for job in chain],
            "controlling_upstream": chain[-2]["name"] if len(chain) > 1 else None,
            "elapsed_to_required_seconds": round(elapsed, 3),
            "controlling_chain_job_wall_seconds": round(component_wall, 3),
            "non_chain_gap_seconds": round(elapsed - component_wall, 3),
        }
    except (ValueError, KeyError, TypeError) as exc:
        return {"status": "unknown", "reason": str(exc)}


def analyse_census(root, source_map):
    root = Path(root).resolve()
    manifest_bytes = (root / "manifest.json").read_bytes()
    manifest = json.loads(manifest_bytes)
    if manifest.get("schema") != "keld.ci-attempt-census/v1":
        raise ValueError("unsupported capture manifest schema")
    if manifest.get("sample_count") != len(manifest.get("records", [])):
        raise ValueError("incomplete run census manifest")
    if len({item["run_id"] for item in manifest["records"]}) != len(manifest["records"]):
        raise ValueError("duplicated workflow run in census")
    sources = json.loads(Path(source_map).read_text(encoding="utf-8"))
    source_by_id = {item["run_id"]: item for item in sources["runs"]}
    if len(source_by_id) != len(sources["runs"]):
        raise ValueError("duplicate workflow source")

    outcomes = collections.Counter()
    seconds = collections.defaultdict(list)
    controlling = collections.Counter()
    attempts = 0
    observed_runner_seconds = 0
    details = []
    for entry in manifest["records"]:
        run = _snapshot(root, entry["run"])
        if entry["run_id"] != run["id"] or entry["head_sha"] != run["head_sha"]:
            raise ValueError("run census and raw run identity mismatch")
        pages = {}
        for attempt in entry["attempts"]:
            number = attempt["number"]
            _snapshot(root, attempt["meta"])
            pages[number] = [_snapshot(root, page) for page in attempt["jobs"]]
        report = analyse_run(run, pages)
        if report["attempt_count"] != len(entry["attempts"]):
            raise ValueError("incomplete attempt census")
        attempts += report["attempt_count"]
        first = report["first_attempt_ci_required_success_observed"]
        outcomes["first_required_success" if first is True else
                 "first_required_failure" if first is False else
                 "first_required_unknown"] += 1
        outcomes["final_" + str(run.get("conclusion"))] += 1
        if report["attempt_count"] > 1:
            outcomes["rerun_workflows"] += 1
        if first is False and run.get("conclusion") == "success":
            outcomes["first_failed_final_green"] += 1
        if report["latest_time_to_ci_required_seconds"] is not None:
            seconds["created_to_final_required_green"].append(
                report["latest_time_to_ci_required_seconds"]
            )

        source = source_by_id.get(entry["run_id"])
        source_jobs = source.get("jobs") if source else None
        if source and source.get("run_sha") != run["head_sha"]:
            raise ValueError("workflow source revision mismatch")
        graph = []
        for summary in report["attempts"]:
            number = summary["attempt"]
            raw_jobs = [job for page in pages[number] for job in page["jobs"]]
            chain = (_controlling_chain(raw_jobs, source_jobs, run["created_at"])
                     if source_jobs else {"status": "unknown", "reason": "workflow source missing"})
            graph.append(chain)
            outcomes["source_dependency_chain_" + (
                "observed" if chain["status"] == "source_graph_observed" else "unknown"
            )] += 1
            if chain["status"] == "source_graph_observed":
                controlling[chain["controlling_upstream"]] += 1
            outcomes["job_records"] += summary["job_count"]
            outcomes["timing_anomalies"] += summary["timing_anomalies"]
            outcomes["step_timing_anomalies"] += summary["step_timing_anomalies"]
            outcomes["unassigned_cancelled"] += summary["unassigned_cancelled_job_count"]
            outcomes["skipped"] += summary["skipped_job_count"]
            outcomes["timed_jobs"] += summary["timed_job_count"]
            observed_runner_seconds += summary["observed_runner_seconds"]
            for job in summary["jobs"]:
                platform = next((label.split("-")[0].lower() for label in (job["labels"] or [])
                                 if isinstance(label, str) and
                                 label.split("-")[0].lower() in {"macos", "windows", "ubuntu"}),
                                "unknown")
                for metric in ("queued_seconds", "execution_seconds"):
                    if job[metric] is not None:
                        seconds[platform + "_" + metric].append(job[metric])
        details.append({
            "run_id": run["id"], "sha": run["head_sha"], "url": run["html_url"],
            "event": run["event"], "created_at": run["created_at"],
            "attempt_count": report["attempt_count"],
            "first_required_success_observed": first,
            "first_trustworthy_green_status": report["first_attempt_trustworthy_green_status"],
            "final_conclusion": run.get("conclusion"),
            "created_to_final_required_green_seconds":
                report["latest_time_to_ci_required_seconds"],
            "source_graph": graph,
        })
    if attempts != manifest.get("observed_attempt_count"):
        raise ValueError("attempt_count disagrees with manifest")
    return {
        "schema": "keld.ci-attempt-cohort-report/v1",
        "capture_manifest_sha256": hashlib.sha256(manifest_bytes).hexdigest(),
        "sample_design": manifest["method"],
        "population_workflows": manifest["population_count"],
        "sampled_workflows": len(details),
        "sampled_attempts": attempts,
        "observed_first_required_success_wilson_95":
            _wilson95(outcomes["first_required_success"], len(details)),
        "outcomes": dict(sorted(outcomes.items())),
        "timings": {key: _stats(vals) for key, vals in sorted(seconds.items())},
        "observed_assigned_runner_minutes": round(observed_runner_seconds / 60, 3),
        "billed_runner_minutes": None,
        "controlling_dependency_names": dict(controlling.most_common()),
        "independent_selected_lane_provenance_verified": False,
        "limitations": [
            "The sampled runs are completed historical Oct 19–22 CI runs; this is not current-head performance.",
            "The Wilson interval describes the 50-run discovery sample; runs on related experimental branches "
            "can be correlated, so it is not a proven repository-wide or rare-event success interval.",
            "No workflow attempt is labeled independently trustworthy green (KEL-169 unresolved).",
            "The dependency chain uses YAML at run.head_sha; a PR event can execute workflow definitions from its base.",
            "Rerun carry-over timestamps can make a dependency chain unobservable.",
            "Observed assigned runner execution is not billed runner-minutes.",
            "Steps named test often combine compilation and execution; they cannot be split from step metadata.",
            "Runner image version is observable in job setup logs, not the jobs REST API; separate image probes "
            "sample one assigned job per OS and run rather than proving every job image.",
            "Created-to-required-green is measured, not developer push-to-green.",
        ],
        "runs": details,
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--capture-root", required=True, type=Path)
    parser.add_argument("--workflow-sources", required=True, type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args(argv)
    result = analyse_census(args.capture_root, args.workflow_sources)
    encoded = json.dumps(result, indent=2, sort_keys=True) + "\n"
    if args.output:
        args.output.write_text(encoded, encoding="utf-8")
    else:
        print(encoded, end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
