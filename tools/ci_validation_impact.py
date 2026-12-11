"""Join current manifest, compiler, and literal import observations.

Only positive relationships are reported. Manifest edges include possible
features/targets and do not establish effective compilation. Bun's scanner
omits type-only imports and cannot establish arbitrary runtime reads. A
missing edge is never proof of independence. Existing CI routing is untouched.
"""

import argparse
import collections
import json
from pathlib import Path, PurePosixPath
import posixpath
import subprocess
import sys

import ci_inputs
import ci_validation_build_inputs as build_inputs
import ci_validation_hosted_receipt as hosted
import ci_validation_plan as planner
import ci_validation_run as native


SCHEMA = "keld.ci-validation-impact/v1"


def reverse_closure(seeds, edges):
    """Edges point from a consumer to an input; cycles terminate."""
    reverse = collections.defaultdict(set)
    for source, target in edges:
        reverse[target].add(source)
    found = set(seeds)
    pending = list(found)
    while pending:
        for consumer in reverse[pending.pop()] - found:
            found.add(consumer)
            pending.append(consumer)
    return sorted(found)


def cargo_graph(root, metadata):
    packages = planner.metadata_index(root, metadata)
    directories = {name: Path(value["manifest_path"]).parent.resolve()
                   for name, value in packages.items()}
    by_directory = {value: name for name, value in directories.items()}
    if len(by_directory) != len(directories):
        raise ValueError("ambiguous Cargo package directory")
    edges = []
    for consumer, package in sorted(packages.items()):
        for dependency in package["dependencies"]:
            local = dependency.get("path")
            if local and Path(local).resolve() in by_directory:
                edges.append({"consumer": consumer, "input": by_directory[Path(local).resolve()],
                              "kind": dependency["kind"] or "normal",
                              "target_condition": dependency["target"],
                              "optional": dependency["optional"],
                              "requested_features": sorted(dependency["features"]),
                              "default_features": dependency["uses_default_features"]})
    targets = []
    for name, package in sorted(packages.items()):
        for target in package["targets"]:
            source = Path(target["src_path"]).resolve().relative_to(root).as_posix()
            targets.append({"package": name, "name": target["name"], "kind": target["kind"],
                            "source": source, "test": target["test"]})
    return {name: path.relative_to(root).as_posix() for name, path in directories.items()}, edges, targets


def literal_candidates(source, specifier, tracked):
    if not specifier.startswith(("./", "../")) or "\\" in specifier:
        return []
    path = posixpath.normpath(posixpath.join(posixpath.dirname(source), specifier))
    if path == ".." or path.startswith("../") or path.startswith("/"):
        return []
    if PurePosixPath(path).suffix:
        return [path] if path in tracked else []
    candidates = [path, *(path + suffix for suffix in (".ts", ".tsx", ".js", ".jsx", ".json")),
                  *(path + "/index" + suffix for suffix in (".ts", ".tsx", ".js", ".jsx"))]
    return sorted(set(candidates) & tracked)


def filename_mentions(source, text, tracked):
    """Positive text mentions, including helpers invoked outside imports.

    A mention can occur in a comment or an ordinary string. It is not a
    resolved module or a proved runtime call.
    """
    parent = PurePosixPath(source).parent
    return sorted(path for path in tracked if path != source
                  and PurePosixPath(path).parent == parent
                  and path.endswith(".ts")
                  and any(quote + PurePosixPath(path).name + quote in text
                          for quote in ("'", '"', "`")))


def bun_graph(root, tracked):
    paths = sorted(path for path in tracked if path.startswith("packages/@keld/")
                   and path.endswith(".ts"))
    scanner = Path(__file__).with_name("ci_validation_bun_inputs.ts").resolve()
    result = json.loads(subprocess.check_output(["bun", str(scanner)], cwd=root,
                                               input=json.dumps(paths).encode()))
    pins = {json.loads((root / path).read_text(encoding="utf-8"))["packageManager"]
            for path in tracked if path.startswith("packages/@keld/")
            and len(PurePosixPath(path).parts) == 4 and path.endswith("/package.json")}
    if pins != {"bun@" + result["version"]}:
        raise ValueError("Bun scanner version differs from the package-manager pins")
    if set(result["rows"]) != set(paths):
        raise ValueError("Bun source observation membership differs")
    edges, unresolved = [], []
    for source, row in sorted(result["rows"].items()):
        if row["status"] != "observed":
            unresolved.append({"source": source, "reason": "scanner-unavailable"})
            continue
        for entry in row["imports"]:
            candidates = literal_candidates(source, entry["path"], tracked)
            if not candidates:
                unresolved.append({"source": source, "kind": entry["kind"],
                                   "specifier": entry["path"]})
            for candidate in candidates:
                edges.append({"consumer": source, "input": candidate, "kind": entry["kind"],
                              "relation": "literal-relative-candidate"})
        try:
            source_text = (root / source).read_text(encoding="utf-8")
        except (OSError, UnicodeError):
            unresolved.append({"source": source, "reason": "filename-mentions-unavailable"})
            continue
        for candidate in filename_mentions(source, source_text, paths):
            edges.append({"consumer": source, "input": candidate, "kind": "text-mention",
                          "relation": "literal-filename-mention"})
    return {"version": result["version"], "source_count": len(paths), "edges": edges,
            "unresolved": unresolved, "scope": "positive-import-observations"}


def receipt_edges(identity, logs, tracked):
    edges, unavailable = [], []
    platforms = set()
    for log in logs:
        evidence = hosted.logged_execution(log.read_text(encoding="utf-8"))
        if evidence["job"]["candidate"] != identity:
            raise ValueError("native evidence belongs to another candidate")
        platform = evidence["job"]["platform"]
        if platform in platforms:
            raise ValueError("duplicate native platform observation")
        platforms.add(platform)
        for package, value in sorted(evidence["packages"].items()):
            result = value["receipt"]["outcomes"]
            for binary, info in sorted(value["build_inputs"]["suites"].items()):
                direct = info["direct_inputs"]
                unit = {"platform": platform, "package": package, "binary_id": binary}
                if info["status"] != "observed" or direct["status"] != "observed":
                    unavailable.append(unit)
                    continue
                if direct["unavailable_tracked_count"] != 0:
                    unavailable.append(unit)
                unavailable_paths = build_inputs.unavailable_input_paths(direct)
                if not set(direct["tracked_inputs"]).union(unavailable_paths).issubset(tracked):
                    raise ValueError("recorded compiler inputs do not belong to the candidate tree")
                edges.append({**unit, "inputs": sorted(direct["tracked_inputs"]),
                              "passed_cases": [row["test_name"] for row in result["passed"]
                                               if row["binary_id"] == binary]})
    return edges, unavailable


def explain(paths, directories, cargo_edges, targets, bun, observed, contract):
    changed = set(paths)
    # Cargo metadata represents the checkout-root package as ".". Attribute
    # each path to its deepest containing member, not every package ancestor.
    members = sorted(((PurePosixPath(directory), name) for name, directory in directories.items()),
                     key=lambda member: len(member[0].parts), reverse=True)
    owners = set()
    for path in changed:
        for directory, name in members:
            if PurePosixPath(path).is_relative_to(directory):
                owners.add(name)
                break
    consumers = reverse_closure(owners, [(e["consumer"], e["input"]) for e in cargo_edges])
    ts = reverse_closure(changed, [(e["consumer"], e["input"]) for e in bun["edges"]])
    readers = []
    for consumer in contract["consumers"]:
        reader_patterns = contract["reader_sets"][consumer["reader_set"]]["patterns"]
        hits = sorted(path for path in changed if ci_inputs.matches(
            path, consumer["inputs"] + consumer.get("documentation_inputs", []) + reader_patterns))
        if hits:
            readers.append({"owner": consumer["owner"], "paths": hits, "outputs": consumer["outputs"]})
    package_inputs = contract.get("rust_package_inputs", {})
    package_documentation = contract.get("rust_package_documentation_inputs", {})
    package_readers = []
    for package in sorted(set(package_inputs) | set(package_documentation)):
        inputs = package_inputs.get(package, [])
        documentation = package_documentation.get(package, [])
        hits = sorted(path for path in changed if ci_inputs.matches(path, inputs + documentation))
        if hits:
            package_readers.append({
                "package": package, "paths": hits,
                "documentation_only": ci_inputs.documentation_only(hits, inputs, documentation),
            })
    return {
        "paths": sorted(changed), "direct_package_owners": sorted(owners),
        "possible_cargo_consumers": consumers,
        "changed_target_entrypoints": [row for row in targets if row["source"] in changed],
        "possible_bun_source_consumers": sorted(set(ts) - changed),
        "possible_bun_test_files": [path for path in ts
                                    if path.startswith("packages/@keld/")
                                    and path.endswith((".test.ts", ".spec.ts"))],
        "declared_reader_matches": readers,
        "declared_package_reader_matches": package_readers,
        "observed_native_input_matches": [
            {**edge, "matched_paths": sorted(changed & set(edge["inputs"]))}
            for edge in observed if changed.intersection(edge["inputs"])],
        "absence_is_not_independence": True,
    }


def report(root, scenarios, logs):
    identity = native.candidate(root)
    if identity["dirty"]:
        raise ValueError("impact report requires a clean checkout")
    tracked = ci_inputs.tree_paths(root, identity["commit"])
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--offline", "--no-deps", "--format-version", "1"],
        cwd=root))
    directories, edges, targets = cargo_graph(root, metadata)
    bun = bun_graph(root, tracked)
    observed, unavailable = receipt_edges(identity, logs, tracked)
    contract = ci_inputs.load(root)
    rows = []
    for name, paths in scenarios.items():
        normalized = [planner._path(path) for path in paths]
        rows.append({"scenario": name, **explain(normalized, directories, edges, targets,
                                                 bun, observed, contract)})
    if native.candidate(root) != identity:
        raise ValueError("candidate changed during impact observation")
    return {"schema": SCHEMA, "candidate": identity, "cargo_edges": edges,
            "cargo_targets": targets, "bun": bun, "native_observations": observed,
            "unavailable_native_observations": unavailable,
            "scenarios": rows, "required_check_authority": False,
            "observer_sha256": {path.name: native.digest(path) for path in (
                Path(__file__), Path(__file__).with_name("ci_validation_bun_inputs.ts"))},
            "reuse": {"admissible": False}, "scope": "current-source-path-scenarios",
            "unqualified": ["function-level-flow", "effective-features", "type-only-imports",
                            "dynamic-inputs", "runtime-resource-readers", "complete-transitive-closure"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scenarios", type=Path, required=True,
                        help="JSON object mapping labels to changed path lists")
    parser.add_argument("--receipt-log", type=Path, action="append", default=[])
    args = parser.parse_args()
    try:
        scenarios = json.loads(args.scenarios.read_text(encoding="utf-8"))
        if not isinstance(scenarios, dict) or any(not isinstance(paths, list)
                                                  for paths in scenarios.values()):
            raise ValueError("scenarios must map labels to path lists")
        print(json.dumps(report(Path.cwd().resolve(), scenarios, args.receipt_log), sort_keys=True))
    except (KeyError, TypeError, ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"ci-validation-impact: {error}; no impact report", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
