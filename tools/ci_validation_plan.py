"""Versioned Rust validation units from the existing router and input contract.

The router remains the fallback owner. This module neither infers Rust semantics
nor admits cached results. Reviewed whole-file contracts can select complete
native targets; unresolved ownership remains diagnostic and keeps the old route.
"""

import argparse
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import sys

SCHEMA = "keld.ci-validation-plan/v1"
TEST_INPUT_SCHEMA = "keld.rust-test-inputs/v1"
PLATFORMS = ("ubuntu-latest", "macos-latest", "windows-latest")
IDENTIFIER = re.compile(r"[A-Za-z0-9_][A-Za-z0-9_-]*\Z")
COMMIT = re.compile(r"[0-9a-f]{40}\Z")


def _git(root: Path, *args: str) -> bytes:
    return subprocess.check_output(["git", "--no-replace-objects", *args], cwd=root)


def _revision(root: Path, value: str) -> str:
    if not isinstance(value, str) or COMMIT.fullmatch(value) is None:
        raise ValueError("candidate revisions must be full commit identities")
    resolved = _git(root, "rev-parse", "--verify", value + "^{commit}").decode().strip()
    if resolved != value:
        raise ValueError("candidate revision did not resolve exactly")
    return resolved


def candidate_identity(root: Path, base: str, tested: str, event: str,
                       source_head: str | None = None) -> dict:
    """Bind discovery to a clean checkout and, for a PR, its ordered merge parents."""
    import ci_inputs

    ci_inputs.require_observable_index(root)
    toplevel = Path(_git(root, "rev-parse", "--show-toplevel").decode().strip()).resolve()
    if root.resolve() != toplevel:
        raise ValueError("candidate root must be the Git checkout toplevel")
    base, tested = _revision(root, base), _revision(root, tested)
    if _git(root, "rev-parse", "HEAD").decode().strip() != tested:
        raise ValueError("tested candidate does not match checkout HEAD")
    changed = _git(root, "diff", "--no-ext-diff", "--no-textconv", "--name-only", "-z", tested, "--")
    untracked = _git(root, "ls-files", "--others", "--exclude-standard", "-z")
    if changed or untracked:
        raise ValueError("candidate plan requires a clean tracked checkout")
    if event == "pull_request":
        source_head = _revision(root, source_head)
        parents = _git(root, "rev-list", "--parents", "-n1", tested).decode().split()
        if parents != [tested, base, source_head]:
            raise ValueError("tested PR must have exactly the ordered base and source parents")
    elif event == "push":
        if source_head not in (None, tested):
            raise ValueError("push source identity must match the tested candidate")
        source_head = tested
    else:
        raise ValueError("unsupported candidate event; use the conservative local route")
    return {"event": event, "base_commit": base, "source_head": source_head,
            "tested_commit": tested,
            "tested_tree": _git(root, "rev-parse", tested + "^{tree}").decode().strip()}


def _path(value: str) -> str:
    if (not isinstance(value, str) or not value or "\\" in value or "\0" in value
            or "\n" in value or "\r" in value or PurePosixPath(value).is_absolute()
            or any(part in ("", ".", "..") for part in value.split("/"))
            or any(token in value for token in "*?[")):
        raise ValueError("test-input contracts require exact canonical relative paths")
    return value


def _paths(values, label: str) -> list[str]:
    if not isinstance(values, list) or not values:
        raise ValueError(f"{label} must be a nonempty path list")
    result = [_path(value) for value in values]
    if len(set(result)) != len(result):
        raise ValueError(f"duplicate {label}")
    return result


def _target(value: dict) -> dict:
    if not isinstance(value, dict) or set(value) != {"package", "target", "platforms"}:
        raise ValueError("invalid Rust target obligation")
    target = value["target"]
    if (not isinstance(target, dict) or set(target) != {"kind", "name"}
            or target["kind"] not in ("lib", "test")
            or not isinstance(target["name"], str) or not IDENTIFIER.fullmatch(target["name"])
            or not isinstance(value["package"], str) or not IDENTIFIER.fullmatch(value["package"])):
        raise ValueError("invalid Cargo package/target identity")
    platforms = value["platforms"]
    if (not isinstance(platforms, list) or not platforms or len(set(platforms)) != len(platforms)
            or any(platform not in PLATFORMS for platform in platforms)):
        raise ValueError("invalid Rust target platform set")
    return {"package": value["package"], "target": dict(target),
            "platforms": [platform for platform in PLATFORMS if platform in platforms]}


def _review(value) -> None:
    if (not isinstance(value, dict) or set(value) != {"status", "evidence"}
            or value["status"] not in ("reviewed", "unresolved")
            or not isinstance(value["evidence"], str) or not value["evidence"].strip()):
        raise ValueError("ownership review must name its status and evidence")


def validate_contract(contract: dict) -> dict | None:
    """Called by ci_inputs.load too; unknown fields cannot silently grant precision."""
    value = contract.get("rust_test_inputs")
    if value is None:
        return None
    if (not isinstance(value, dict) or set(value) != {"schema", "families", "reader_units"}
            or value["schema"] != TEST_INPUT_SCHEMA or not isinstance(value["families"], list)
            or not isinstance(value["reader_units"], dict)):
        raise ValueError("invalid rust_test_inputs contract")
    ids, paths = set(), set()
    for family in value["families"]:
        if (not isinstance(family, dict)
                or set(family) != {"id", "paths", "guards", "owners", "ownership"}
                or not isinstance(family["id"], str) or not IDENTIFIER.fullmatch(family["id"])
                or family["id"] in ids):
            raise ValueError("invalid or duplicate Rust test-input family")
        ids.add(family["id"])
        owned = _paths(family["paths"], "family paths")
        if paths.intersection(owned):
            raise ValueError("a path has duplicate Rust test-input families")
        paths.update(owned)
        _paths(family["guards"], "guard paths")
        if not isinstance(family["owners"], list) or not family["owners"]:
            raise ValueError("whole-file input must name every compiled target owner")
        for owner in family["owners"]:
            _target(owner)
        _review(family["ownership"])
    for output, reader in value["reader_units"].items():
        if (not isinstance(output, str)
                or (output != "input_registry" and not output.startswith("input_package_"))):
            raise ValueError("reader obligation must bind an existing Rust consumer output")
        if not isinstance(reader, dict) or set(reader) != {"units", "ownership"}:
            raise ValueError("invalid reader obligations")
        if not isinstance(reader["units"], list) or not reader["units"]:
            raise ValueError("reader output must have nonempty target obligations")
        for unit in reader["units"]:
            _target(unit)
        _review(reader["ownership"])
    return value


def _tree(root: Path, revision: str) -> dict:
    entries = {}
    for row in _git(root, "ls-tree", "-r", "-z", revision).split(b"\0"):
        if row:
            fields, name = row.split(b"\t", 1)
            mode, kind, object_id = fields.decode().split()
            entries[name.decode("utf-8", "strict")] = (mode, kind, object_id)
    return entries


def _regular(tree: dict, path: str) -> bool:
    entry = tree.get(path)
    return bool(entry and entry[0] in ("100644", "100755") and entry[1] == "blob")


def metadata_index(root: Path, metadata: dict) -> dict:
    if Path(metadata["workspace_root"]).resolve() != root.resolve():
        raise ValueError("Cargo metadata belongs to a different workspace")
    members = set(metadata["workspace_members"])
    packages = {package["name"]: package for package in metadata["packages"]
                if package["id"] in members}
    if len(packages) != len(members):
        raise ValueError("Cargo metadata is not a complete unique workspace inventory")
    return packages


def _target_available(root: Path, unit: dict, packages: dict, tree: dict) -> bool:
    package = packages.get(unit["package"])
    if package is None:
        return False
    target = unit["target"]
    matches = [item for item in package["targets"] if item["name"] == target["name"]
               and item["kind"] == [target["kind"]] and item.get("test") is True]
    if len(matches) != 1 or matches[0].get("required-features"):
        return False
    try:
        source = Path(matches[0]["src_path"]).resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        return False
    return _regular(tree, source)


def _combine(units: list[dict]) -> list[dict]:
    combined = {}
    for unit in units:
        key = (unit["package"], unit["target"]["kind"], unit["target"]["name"])
        if key not in combined:
            combined[key] = {"id": "rust-nextest/" + "/".join(key), "kind": "rust-nextest",
                             "package": key[0], "target": dict(unit["target"]),
                             "platforms": [], "reasons": [], "inputs": []}
        result = combined[key]
        for field in ("platforms", "reasons", "inputs"):
            result[field] = sorted(set(result[field]) | set(unit[field]))
    return [combined[key] for key in sorted(combined)]


def qualify_test_inputs(root: Path, changed: list[str], contract: dict, selected: dict,
                       candidate: dict, packages: dict) -> dict:
    """Return reasons and target candidates; this does not change legacy router flags."""
    import ci_inputs

    extension = validate_contract(contract)
    if extension is None:
        return {"eligible": False, "reasons": ["no-reviewed-test-input-contract"], "units": []}
    failures, units, matched = [], [], []
    by_path = {path: family for family in extension["families"] for path in family["paths"]}
    covered = [path for path in changed if path in by_path]
    if not covered:
        return {"eligible": False, "reasons": ["no-matching-test-input"], "units": []}
    if selected.get("input_all") or selected.get("input_router") or selected.get("input_ts"):
        failures.append("existing-consumer-fallback")
    # Only the Rust owner and explicit reader-unit contracts participate in
    # this target plan. Keep the existing package route when another input
    # category is active but its relationship to those units is unqualified.
    for output, active in sorted(selected.items()):
        if (active and output.startswith("input_")
                and output not in ("input_rust", "input_registry", "input_all", "input_router", "input_ts")
                and not output.startswith("input_package_")):
            failures.append("unmapped-input-output:" + output)
    if ci_inputs.changed_reader_sets(contract, changed):
        failures.append("reader-source-drift")
    uncovered = [path for path in changed if path not in by_path]
    other = ci_inputs.classify(root, uncovered, base=candidate["base_commit"])
    if any(active for key, active in other.items() if key.startswith("input_")):
        failures.append("uncovered-rust-or-shared-input")
    before, after = _tree(root, candidate["base_commit"]), _tree(root, candidate["tested_commit"])
    # The candidate must not make its own ownership review effective by editing
    # the registry in the comparison being qualified.
    authority = "tools/ci-inputs.json"
    if (not _regular(before, authority) or not _regular(after, authority)
            or before[authority] != after[authority]):
        failures.append("test-input-contract-changed-or-unavailable")
    for family_id in sorted({by_path[path]["id"] for path in covered}):
        family = next(item for item in extension["families"] if item["id"] == family_id)
        matched.append(family_id)
        affected = sorted(set(covered).intersection(family["paths"]))
        if family["ownership"]["status"] != "reviewed":
            failures.append("unresolved-owners:" + family_id)
        if any(not _regular(before, path) or not _regular(after, path) for path in affected):
            failures.append("test-input-membership-or-kind:" + family_id)
        if any(not _regular(before, path) or not _regular(after, path)
               or before[path] != after[path] for path in family["guards"]):
            failures.append("guard-changed-or-unavailable:" + family_id)
        for owner in family["owners"]:
            unit = _target(owner)
            units.append({**unit, "reasons": ["test-input:" + family_id], "inputs": affected})
    for output, active in sorted(selected.items()):
        if not active or (output != "input_registry" and not output.startswith("input_package_")):
            continue
        reader = extension["reader_units"].get(output)
        if reader is None:
            failures.append("unresolved-reader-output:" + output)
            continue
        if reader["ownership"]["status"] != "reviewed":
            failures.append("unresolved-reader-owners:" + output)
        for obligation in reader["units"]:
            units.append({**_target(obligation), "reasons": ["source-reader:" + output],
                          "inputs": sorted(changed)})
    for unit in units:
        if not _target_available(root, unit, packages, after):
            failures.append("target-unavailable:" + unit["package"] + "/" + unit["target"]["name"])
    return {"eligible": not failures, "reasons": sorted(set(failures)),
            "matched_contracts": matched, "units": _combine(units)}


def legacy_units(router: dict, packages: dict) -> list[dict]:
    """Describe the existing package plan without creating new selection policy."""
    if router.get("rust") not in ("true", "false"):
        raise ValueError("missing Rust applicability from existing router")
    if router["rust"] == "false":
        return []
    platforms = json.loads(router["check_os"])
    names, ubuntu = router["packages"].split(), router["ubuntu_packages"].split()
    if (not isinstance(platforms, list) or not platforms or len(set(platforms)) != len(platforms)
            or any(platform not in PLATFORMS for platform in platforms) or not names
            or len(set(names)) != len(names) or not set(ubuntu).issubset(names)
            or ("ubuntu-latest" in platforms and not ubuntu)
            or any(name not in packages for name in names)):
        raise ValueError("invalid package/platform fallback from existing router")
    units = []
    for name in sorted(names):
        native = [platform for platform in PLATFORMS if platform in platforms
                  and (platform != "ubuntu-latest" or name in ubuntu)]
        if native:
            units.append({"id": "rust-nextest/" + name + "/all", "kind": "rust-nextest",
                          "package": name, "target": {"kind": "all", "name": "*"},
                          "platforms": native, "reasons": ["existing-router-package-plan"],
                          "inputs": []})
    return units


def derive_router(root: Path, candidate: dict) -> dict:
    """Ask the existing router about the exact verified base-to-tested comparison."""
    environment = os.environ.copy()
    for key in ("GITHUB_OUTPUT", "GITHUB_ENV", "GITHUB_STEP_SUMMARY"):
        environment.pop(key, None)
    environment.update({
        "GIT_NO_REPLACE_OBJECTS": "1",
        "GITHUB_EVENT_NAME": candidate["event"],
        "GITHUB_SHA": candidate["tested_commit"],
        "KELD_CI_EVENT_NAME": candidate["event"],
        "KELD_CI_BASE_SHA": candidate["base_commit"],
        "KELD_CI_HEAD_SHA": candidate["tested_commit"],
        "KELD_CI_BEFORE_SHA": candidate["base_commit"],
    })
    bash = shutil.which("bash")
    if bash is None:
        raise ValueError("Bash is required for validation plan routing")
    output = subprocess.check_output([str(Path(bash).resolve()), "tools/ci_changes.sh", "github"],
                                     cwd=root, env=environment, text=True, encoding="utf-8")
    return parse_router(output)


def _require_consistent_fallback(router: dict, selected: dict, precision: dict,
                                 packages: dict, contract: dict) -> None:
    # This also constrains the internal fixture seam. Production always invokes
    # the real router; these assertions do not attempt to duplicate its closure.
    needs_rust = any(active and (key in ("input_rust", "input_all", "input_router", "input_registry")
                                or key.startswith("input_package_"))
                     for key, active in selected.items())
    if needs_rust and router.get("rust") != "true":
        raise ValueError("existing router disagrees with current Rust input obligations")
    routed = set(router.get("packages", "").split())
    # Unqualified compiled-owner candidates are diagnostics, not obligations.
    # Their old package names must not invalidate the actual current fallback.
    required = {unit["package"] for unit in precision["units"]} if precision["eligible"] else set()
    extension = validate_contract(contract)
    if extension is not None:
        for output, reader in extension["reader_units"].items():
            if selected.get(output) and reader["ownership"]["status"] == "reviewed":
                required.update(unit["package"] for unit in reader["units"]
                                if unit["package"] in packages)
    required.update(key.removeprefix("input_package_") for key, active in selected.items()
                    if active and key.startswith("input_package_"))
    if selected.get("input_all") or selected.get("input_router"):
        required.update(packages)
    if not required.issubset(routed):
        raise ValueError("existing router omits known current package obligations")


def build_plan(root: Path, *, base: str, tested: str, event: str,
               source_head: str | None = None, _metadata: dict | None = None,
               _router: dict | None = None) -> dict:
    """Build a candidate-bound plan; underscored arguments are internal fixture seams."""
    import ci_inputs

    candidate = candidate_identity(root, base, tested, event, source_head)
    metadata = _metadata
    if metadata is None:
        metadata = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--locked", "--offline", "--no-deps", "--format-version", "1"],
            cwd=root))
    packages = metadata_index(root, metadata)
    changed = sorted(set(path.decode("utf-8", "strict") for path in _git(
        root, "diff", "--no-ext-diff", "--no-textconv", "--no-renames", "--name-only", "-z",
        base, tested, "--").split(b"\0") if path))
    contract = ci_inputs.load(root)
    selected = ci_inputs.classify(root, changed, base=base)
    precision = qualify_test_inputs(root, changed, contract, selected, candidate, packages)
    router = derive_router(root, candidate) if _router is None else dict(_router)
    _require_consistent_fallback(router, selected, precision, packages, contract)
    fallback = legacy_units(router, packages)
    if candidate_identity(root, base, tested, event, source_head) != candidate:
        raise ValueError("candidate changed during validation-plan discovery")
    return {"schema": SCHEMA, "candidate": candidate, "changed_paths": changed,
            "scope": "rust-nextest-targets", "mode": "reviewed-targets" if precision["eligible"] else "packages",
            "units": precision["units"] if precision["eligible"] else fallback,
            **({"fallback_units": fallback} if precision["eligible"] else {}),
            "precision": precision,
            "router_source": "existing-router" if _router is None else "internal-fixture",
            "preserved_router": dict(sorted(router.items())),
            "result_reuse": "unsupported"}


def conservative_plan(plan: dict) -> dict:
    """Retain the existing whole-package obligations for non-precision consumers."""
    if plan["mode"] == "packages":
        return plan
    if plan["mode"] != "reviewed-targets" or not isinstance(plan.get("fallback_units"), list):
        raise ValueError("missing conservative package obligations")
    return {**plan, "mode": "packages", "units": plan["fallback_units"]}


def parse_router(text: str) -> dict:
    result = {}
    for line in text.splitlines():
        key, sep, value = line.partition("=")
        if not sep or not key or key in result:
            raise ValueError("malformed or duplicate existing router output")
        result[key] = value
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--base", required=True)
    parser.add_argument("--tested", required=True)
    parser.add_argument("--event", choices=("pull_request", "push"), required=True)
    parser.add_argument("--source-head")
    args = parser.parse_args()
    plan = build_plan(args.root.resolve(), base=args.base, tested=args.tested,
                      event=args.event, source_head=args.source_head)
    print(json.dumps(plan, sort_keys=True, separators=(",", ":")))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (KeyError, TypeError, ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"ci validation plan: {error}; refusing incomplete plan", file=sys.stderr)
        sys.exit(1)
