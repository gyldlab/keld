"""Versioned Rust validation units from the existing router and input contract.

The router remains the fallback owner. This module neither infers Rust semantics
nor admits cached results. Reviewed whole-file contracts bind native targets to
exact test identities; unresolved ownership keeps the old route.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import sys

from ci_validation_receipt import (
    TARGET_INVENTORY_NEXTTEST_VERSION,
    TARGET_INVENTORY_PLATFORMS as PLATFORMS,
    TARGET_INVENTORY_PROFILE,
    TARGET_INVENTORY_SCHEMA,
)

SCHEMA = "keld.ci-validation-plan/v4"
TEST_INPUT_SCHEMA = "keld.rust-test-inputs/v5"
SHA256 = re.compile("[0-9a-f]{64}$")
IDENTIFIER = re.compile(r"[A-Za-z0-9_][A-Za-z0-9_-]*\Z")
TEST_CASE = re.compile(r"[A-Za-z0-9_]+(?:::[A-Za-z0-9_]+)*\Z")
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
    from ci_validation_run import candidate as observe_candidate, decode_checkout_root

    toplevel = decode_checkout_root(_git(root, "rev-parse", "--show-toplevel"))
    if root.resolve() != toplevel:
        raise ValueError("candidate root must be the Git checkout toplevel")
    base, tested = _revision(root, base), _revision(root, tested)
    identity = observe_candidate(root)
    if identity["commit"] != tested:
        raise ValueError("tested candidate does not match checkout HEAD")
    if identity["dirty"]:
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
    tested_tree = _git(root, "rev-parse", tested + "^{tree}").decode().strip()
    if identity["committed_tree"] != tested_tree:
        raise ValueError("tested candidate tree does not match checkout HEAD")
    return {"event": event, "base_commit": base, "source_head": source_head,
            "tested_commit": tested,
            "tested_tree": tested_tree}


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
    base_fields = {"package", "target", "platforms"}
    if (not isinstance(value, dict)
            or set(value) not in (base_fields, base_fields | {"required_test_cases"})):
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
    result = {"package": value["package"], "target": dict(target),
              "platforms": [platform for platform in PLATFORMS if platform in platforms]}
    if "required_test_cases" in value:
        required = value["required_test_cases"]
        if (not isinstance(required, dict) or not required
                or set(required) != set(result["platforms"])):
            raise ValueError("required reader test cases are outside the reader platform set")
        result["required_test_cases"] = {
            platform: _test_cases(required[platform]) for platform in result["platforms"]
        }
    return result


def _test_cases(value) -> list[str]:
    if not isinstance(value, list) or not value:
        raise ValueError("reviewed test-case ownership must be nonempty")
    if (any(not isinstance(name, str) or TEST_CASE.fullmatch(name) is None for name in value)
            or len(value) != len(set(value))):
        raise ValueError("reviewed test cases must be unique canonical Rust test identities")
    return sorted(value)


def _owner(value: dict) -> dict:
    if not isinstance(value, dict) or set(value) != {
            "package", "target", "platforms", "test_cases",
            "target_ignored_test_cases", "target_inventory"}:
        raise ValueError("invalid Rust test owner")
    target = _target({key: value[key] for key in ("package", "target", "platforms")})
    raw_test_cases = value["test_cases"]
    if (not isinstance(raw_test_cases, dict)
            or set(raw_test_cases) != set(target["platforms"])):
        raise ValueError("reviewed test-case identities must cover every owner platform")
    test_cases = {platform: _test_cases(raw_test_cases[platform])
                  for platform in target["platforms"]}
    target_ignored = value["target_ignored_test_cases"]
    if (not isinstance(target_ignored, dict)
            or set(target_ignored) != set(target["platforms"])):
        raise ValueError("complete target ignored-case inventory must cover every owner platform")
    ignored_by_platform = {}
    for platform in target["platforms"]:
        rows = target_ignored[platform]
        ignored_rows = [] if rows == [] else _test_cases(rows)
        ignored_by_platform[platform] = ignored_rows
    inventory = value["target_inventory"]
    if (not isinstance(inventory, dict)
            or set(inventory) != {"schema", "nextest_version", "profile", "platforms"}
            or inventory["schema"] != TARGET_INVENTORY_SCHEMA
            or inventory["nextest_version"] != TARGET_INVENTORY_NEXTTEST_VERSION
            or inventory["profile"] != TARGET_INVENTORY_PROFILE
            or not isinstance(inventory["platforms"], dict)
            or set(inventory["platforms"]) != set(target["platforms"])):
        raise ValueError("invalid complete native target inventory baseline")
    inventories = {}
    for platform in target["platforms"]:
        row = inventory["platforms"][platform]
        if (not isinstance(row, dict) or set(row) != {"case_count", "sha256"}
                or type(row["case_count"]) is not int or row["case_count"] <= 0
                or not isinstance(row["sha256"], str) or SHA256.fullmatch(row["sha256"]) is None):
            raise ValueError("invalid native target inventory count or digest")
        inventories[platform] = {"case_count": row["case_count"], "sha256": row["sha256"]}
    return {**target, "test_cases": test_cases,
            "ignored_test_cases": {platform: sorted(set(test_cases[platform])
                                                    & set(ignored_by_platform[platform]))
                                   for platform in target["platforms"]},
            "target_ignored_test_cases": ignored_by_platform,
            "target_inventory": {"schema": TARGET_INVENTORY_SCHEMA,
                                 "nextest_version": TARGET_INVENTORY_NEXTTEST_VERSION,
                                 "profile": TARGET_INVENTORY_PROFILE, "platforms": inventories}}


def _review(value) -> None:
    if (not isinstance(value, dict) or set(value) != {"status", "evidence"}
            or value["status"] not in ("reviewed", "unresolved")
            or not isinstance(value["evidence"], str) or not value["evidence"].strip()):
        raise ValueError("ownership review must name its status and evidence")


def _reader_target(value: dict) -> dict:
    """Bind a whole-target reader to its complete reviewed native inventory."""
    if not isinstance(value, dict) or set(value) != {
            "package", "target", "platforms", "required_test_cases",
            "target_ignored_test_cases", "target_inventory"}:
        raise ValueError("reader target must pin its required cases and complete inventory")
    normalized = _owner({
        **{key: value[key] for key in ("package", "target", "platforms",
                                      "target_ignored_test_cases", "target_inventory")},
        "test_cases": value["required_test_cases"],
    })
    if any(normalized["ignored_test_cases"].values()):
        raise ValueError("required reader test cases must be active")
    normalized["required_test_cases"] = normalized.pop("test_cases")
    del normalized["ignored_test_cases"]
    return normalized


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
                or set(family) != {"id", "paths", "guards", "guard_inventory_sha256",
                                  "dependency_packages", "owners", "ownership"}
                or not isinstance(family["id"], str) or not IDENTIFIER.fullmatch(family["id"])
                or family["id"] in ids):
            raise ValueError("invalid or duplicate Rust test-input family")
        ids.add(family["id"])
        owned = _paths(family["paths"], "family paths")
        if paths.intersection(owned):
            raise ValueError("a path has duplicate Rust test-input families")
        paths.update(owned)
        guards = _paths(family["guards"], "guard paths")
        if (not isinstance(family["guard_inventory_sha256"], str)
                or SHA256.fullmatch(family["guard_inventory_sha256"]) is None):
            raise ValueError("family guard inventory must be pinned by SHA-256")
        dependency_packages = family["dependency_packages"]
        if (not isinstance(dependency_packages, list) or not dependency_packages
                or any(not isinstance(name, str) or not IDENTIFIER.fullmatch(name)
                       for name in dependency_packages)
                or dependency_packages != sorted(set(dependency_packages))):
            raise ValueError("family dependency packages must be unique canonical package names")
        if not isinstance(family["owners"], list) or not family["owners"]:
            raise ValueError("whole-file input must name every compiled target owner")
        owners = [_owner(owner) for owner in family["owners"]]
        if not {owner["package"] for owner in owners}.issubset(dependency_packages):
            raise ValueError("family dependency closure must include every owner package")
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
            _reader_target(unit)
        _review(reader["ownership"])
    return value


def _tree(root: Path, revision: str) -> dict:
    entries = {}
    for row in _git(root, "ls-tree", "-r", "-t", "-z", revision).split(b"\0"):
        if row:
            fields, name = row.split(b"\t", 1)
            mode, kind, object_id = fields.decode().split()
            entries[name.decode("utf-8", "strict")] = (mode, kind, object_id)
    return entries


def _regular(tree: dict, path: str) -> bool:
    entry = tree.get(path)
    return bool(entry and entry[0] in ("100644", "100755") and entry[1] == "blob")


def guard_inventory_digest(tree: dict, guards: list[str],
                           excluded_paths: list[str] | None = None) -> str | None:
    """Pin file and directory guards, including future additions and prior-PR changes."""
    excluded = sorted(set(excluded_paths or []))

    def excluded_path(path: str) -> bool:
        return any(path == item or path.startswith(item + "/") for item in excluded)

    rows_by_path = {}
    for path in sorted(guards):
        entry = tree.get(path)
        if entry is None:
            rows_by_path[path] = [path, "missing"]
            continue
        mode, kind, object_id = entry
        if mode == "040000" and kind == "tree":
            rows_by_path[path] = [path, "directory"]
            for child_path, child in tree.items():
                if not child_path.startswith(path + "/") or excluded_path(child_path):
                    continue
                child_mode, child_kind, child_id = child
                if child_kind == "tree":
                    continue
                if child_mode not in ("100644", "100755") or child_kind != "blob":
                    return None
                rows_by_path[child_path] = [child_path, child_mode, child_kind, child_id]
        elif mode in ("100644", "100755") and kind == "blob":
            if not excluded_path(path):
                rows_by_path[path] = [path, mode, kind, object_id]
        else:
            return None
    rows = [rows_by_path[path] for path in sorted(rows_by_path)]
    payload = {"guards": rows, "excluded_paths": excluded}
    encoded = json.dumps(payload, ensure_ascii=True, separators=(",", ":")).encode("ascii")
    return hashlib.sha256(encoded).hexdigest()


def workspace_dependency_closure(root: Path, metadata: dict, package_name: str) -> list[str]:
    """Return checkout-local dependencies, including dev/build/target-specific edges."""
    if not isinstance(metadata, dict):
        raise ValueError("Cargo metadata is unavailable")
    members = metadata.get("workspace_members")
    packages = metadata.get("packages")
    resolve = metadata.get("resolve")
    if (not isinstance(members, list) or not members
            or not isinstance(packages, list) or not isinstance(resolve, dict)
            or not isinstance(resolve.get("nodes"), list)):
        raise ValueError("Cargo metadata has no complete workspace resolve graph")
    packages_by_id = {row.get("id"): row for row in packages if isinstance(row, dict)}
    if not set(members).issubset(packages_by_id):
        raise ValueError("Cargo metadata workspace members are missing package records")

    local_ids = set()
    for package_id, package in packages_by_id.items():
        manifest_path = package.get("manifest_path")
        if not isinstance(manifest_path, str):
            continue
        try:
            Path(manifest_path).resolve().relative_to(root.resolve())
        except ValueError:
            continue
        local_ids.add(package_id)
    roots = [package_id for package_id in local_ids
             if packages_by_id[package_id].get("name") == package_name]
    if len(roots) != 1:
        raise ValueError("Cargo metadata owner package is missing or ambiguous: " + package_name)
    nodes = {row.get("id"): row for row in resolve["nodes"] if isinstance(row, dict)}
    pending, seen = list(roots), set()
    while pending:
        package_id = pending.pop()
        if package_id in seen:
            continue
        node = nodes.get(package_id)
        if node is None or not isinstance(node.get("deps"), list):
            raise ValueError("Cargo metadata dependency node is missing: " + package_name)
        seen.add(package_id)
        for dependency in node["deps"]:
            if not isinstance(dependency, dict) or not isinstance(dependency.get("pkg"), str):
                raise ValueError("Cargo metadata contains an invalid dependency edge")
            dependency_id = dependency["pkg"]
            if dependency_id not in packages_by_id:
                raise ValueError("Cargo metadata dependency package record is missing")
            if dependency_id not in local_ids:
                dependency_package = packages_by_id[dependency_id]
                if dependency_package.get("source") is None:
                    raise ValueError("checkout-local path dependency escapes the repository")
            if dependency_id not in seen:
                pending.append(dependency_id)
    # Registry and Git packages can resolve to a checkout-local dependency.
    # Project the local packages only after walking the complete closure.
    return sorted({packages_by_id[package_id]["name"] for package_id in seen & local_ids})


def _is_within_checkout(root: Path, path: str) -> bool:
    try:
        Path(path).resolve().relative_to(root.resolve())
        return True
    except ValueError:
        return False


def workspace_package_root(root: Path, metadata: dict, package_name: str) -> str:
    """Resolve one workspace package's manifest to a canonical checkout-relative root."""
    rows = [row for row in metadata["packages"]
            if row.get("name") == package_name
            and isinstance(row.get("manifest_path"), str)]
    rows = [row for row in rows if _is_within_checkout(root, row["manifest_path"])]
    if len(rows) != 1 or not isinstance(rows[0].get("manifest_path"), str):
        raise ValueError("Cargo metadata package manifest is missing or ambiguous: " + package_name)
    manifest = Path(rows[0]["manifest_path"]).resolve()
    try:
        relative = manifest.parent.relative_to(root.resolve()).as_posix()
    except ValueError as error:
        raise ValueError("workspace package manifest escapes the checkout: " + package_name) from error
    return relative


def metadata_index(root: Path, metadata: dict) -> dict:
    if Path(metadata["workspace_root"]).resolve() != root.resolve():
        raise ValueError("Cargo metadata belongs to a different workspace")
    members = set(metadata["workspace_members"])
    packages = {package["name"]: package for package in metadata["packages"]
                if package["id"] in members}
    if len(packages) != len(members):
        raise ValueError("Cargo metadata is not a complete unique workspace inventory")
    return packages


def _target_unavailability(root: Path, unit: dict, packages: dict, tree: dict) -> str | None:
    package = packages.get(unit["package"])
    if package is None:
        return "package-missing"
    target = unit["target"]
    if (unit["package"] == "keld-host" and target["kind"] == "test"
            and target["name"] == "no_flag_macos" and "macos-latest" in unit["platforms"]):
        return "separate-macos-gui-target"
    matches = [item for item in package["targets"] if item["name"] == target["name"]
               and item["kind"] == [target["kind"]] and item.get("test") is True]
    if len(matches) != 1:
        return "cargo-target-missing-or-ambiguous"
    if matches[0].get("required-features"):
        return "required-features"
    try:
        source = Path(matches[0]["src_path"]).resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        return "target-source-outside-workspace"
    if not _regular(tree, source):
        return "target-source-missing-or-nonregular"
    return None


def _target_available(root: Path, unit: dict, packages: dict, tree: dict) -> bool:
    return _target_unavailability(root, unit, packages, tree) is None


class InventoryConflict(ValueError):
    """Overlapping diagnostic owners disagree about one target inventory."""


def _combine(units: list[dict]) -> list[dict]:
    combined = {}
    for unit in units:
        key = (unit["package"], unit["target"]["kind"], unit["target"]["name"])
        if key not in combined:
            combined[key] = {"id": "rust-nextest/" + "/".join(key), "kind": "rust-nextest",
                             "package": key[0], "target": dict(unit["target"]),
                             "platforms": [], "reasons": [], "inputs": [],
                             "test_cases_by_platform": {},
                             "required_test_cases_by_platform": {},
                             "inventory_cases_by_platform": {},
                             "target_ignored_test_cases": {},
                             "target_inventory": {}}
        result = combined[key]
        for field in ("reasons", "inputs"):
            result[field] = sorted(set(result[field]) | set(unit[field]))
        selected_platforms = set(result["platforms"]) | set(unit["platforms"])
        result["platforms"] = [platform for platform in PLATFORMS if platform in selected_platforms]
        unit_cases = unit.get("test_cases")
        for platform in unit["platforms"]:
            required_cases = unit.get("required_test_cases", {}).get(platform)
            if required_cases is not None:
                result["required_test_cases_by_platform"].setdefault(platform, set()).update(
                    required_cases)
            owned_cases = (unit_cases or {}).get(platform)
            if owned_cases is None:
                result["test_cases_by_platform"][platform] = None
            elif platform not in result["test_cases_by_platform"]:
                result["test_cases_by_platform"][platform] = set(owned_cases)
            elif result["test_cases_by_platform"][platform] is not None:
                result["test_cases_by_platform"][platform].update(owned_cases)
            # A whole-target reader dominates selection, not the reviewed
            # inventory or the case obligations of another owner.
            inventory_cases = set(owned_cases or []) | set(required_cases or [])
            if not inventory_cases:
                continue
            result["inventory_cases_by_platform"].setdefault(platform, set()).update(inventory_cases)
            rows = unit["target_ignored_test_cases"][platform]
            previous_ignored = result["target_ignored_test_cases"].get(platform)
            if previous_ignored is not None and previous_ignored != rows:
                raise InventoryConflict("shared target owners disagree on ignored target inventory")
            result["target_ignored_test_cases"][platform] = rows
            row = unit["target_inventory"]["platforms"][platform]
            previous = result["target_inventory"].get(platform)
            if previous is not None and previous != row:
                raise InventoryConflict("shared target owners disagree on the full inventory baseline")
            result["target_inventory"][platform] = row

    rows = []
    for key in sorted(combined):
        value = combined[key]
        narrowed = {platform: sorted(cases)
                    for platform, cases in value["test_cases_by_platform"].items()
                    if cases is not None}
        # A dedicated integration target that owns its complete inventory
        # needs no per-case filter. Native preflight still verifies identities.
        if value["target"]["kind"] == "test":
            narrowed = {platform: cases for platform, cases in narrowed.items()
                        if (len(cases) != value["target_inventory"][platform]["case_count"]
                            or not set(value["target_ignored_test_cases"][platform]).issubset(cases))}
        row = {field: item for field, item in value.items()
               if field not in ("test_cases_by_platform", "required_test_cases_by_platform",
                                "inventory_cases_by_platform", "target_ignored_test_cases",
                                "target_inventory")}
        required_cases = {platform: sorted(cases)
                          for platform, cases in value["required_test_cases_by_platform"].items()}
        if required_cases:
            row["required_test_cases"] = required_cases
        whole = {platform: sorted(cases) for platform, cases in value["inventory_cases_by_platform"].items()
                 if platform not in narrowed}
        if whole:
            row["inventory_test_cases"] = whole
        if narrowed:
            row.update({
                "test_cases": narrowed,
                "ignored_test_cases": {
                    platform: sorted(set(narrowed[platform])
                                      & set(value["target_ignored_test_cases"][platform]))
                    for platform in PLATFORMS if platform in narrowed
                },
            })
        if value["target_inventory"]:
            row.update({
                "target_ignored_test_cases": {
                    platform: value["target_ignored_test_cases"][platform]
                    for platform in PLATFORMS if platform in value["target_inventory"]
                },
                "target_inventory": {
                    "schema": TARGET_INVENTORY_SCHEMA,
                    "nextest_version": TARGET_INVENTORY_NEXTTEST_VERSION,
                    "profile": TARGET_INVENTORY_PROFILE,
                    "platforms": {
                        platform: value["target_inventory"][platform]
                        for platform in PLATFORMS if platform in value["target_inventory"]
                    },
                },
            })
        rows.append(row)
    return rows


def _active_reader_outputs(selected: dict) -> list[str]:
    return sorted(output for output, active in selected.items()
                  if active and (output == "input_registry" or output.startswith("input_package_")))


def qualify_test_inputs(root: Path, changed: list[str], contract: dict, selected: dict,
                        candidate: dict, packages: dict, metadata: dict, committed) -> dict:
    """Return reasons and target candidates; this does not change legacy router flags."""
    import ci_inputs

    extension = validate_contract(contract)
    authority = "tools/ci-inputs.json"
    families = extension["families"] if extension is not None else []
    failures, units, matched = [], [], []
    by_path = {path: family for family in families for path in family["paths"]}
    covered = [path for path in changed if path in by_path]
    # A leaf can be inside another family's dependency root. Validate the
    # families being selected, leaving their own full guard checks intact.
    # Mixed and guard-only diffs still collect all guard matches.
    family_ids = {by_path[path]["id"] for path in covered}
    if len(covered) != len(changed):
        for family in families:
            if any(path != authority and path not in family["paths"]
                   and any(path == guard or path.startswith(guard + "/") for guard in family["guards"])
                   for path in changed):
                family_ids.add(family["id"])
    reader_outputs = _active_reader_outputs(selected)
    # A removed candidate family still cannot silently drop a base-reviewed obligation.
    if family_ids or authority in changed:
        before, after = committed.tree(candidate["base_commit"]), committed.tree(candidate["tested_commit"])
        changed_sources = set(changed) - {authority}
        removed_sources = {path for path in changed_sources
                           if _regular(before, path) and not _regular(after, path)}
        contract_changed = (not _regular(before, authority) or not _regular(after, authority)
                            or before[authority] != after[authority])
        base_extension = extension
        if contract_changed:
            failures.append("test-input-contract-changed-or-unavailable")
            base_extension = None
            # A registry-only repair cannot remove a source or affect a source
            # family's native obligations. With other edits, a base family not
            # present in the candidate can still carry a target obligation.
            if changed_sources and _regular(before, authority):
                try:
                    base_extension = validate_contract(committed.registry(candidate["base_commit"]))
                except ValueError:
                    if removed_sources:
                        raise
                    # Without a valid prior contract and with no potential
                    # removal, the ordinary package route remains authoritative.
        if base_extension:
            affected_families = [family for family in base_extension["families"]
                                 if changed_sources.intersection(family["paths"])]
            reviewed_targets = []
            for family in affected_families:
                if family["ownership"]["status"] != "reviewed":
                    continue
                if removed_sources.intersection(family["paths"]):
                    raise ValueError("reviewed family source was deleted or changed to a non-regular file: "
                                     + family["id"])
                reviewed_targets.extend(family["owners"])
            if changed_sources and (family_ids or affected_families):
                base_reader_outputs = reader_outputs
                if contract_changed:
                    # The candidate can remove an output or widen all routes
                    # through a registry edit. Neither changes base authority.
                    base_revision = candidate["base_commit"]
                    base_selected = ci_inputs.classify(
                        root, sorted(changed_sources), base=base_revision, revision=base_revision, _committed=committed)
                    base_reader_outputs = _active_reader_outputs(base_selected)
                for output in base_reader_outputs:
                    reader = base_extension["reader_units"].get(output)
                    if reader is not None and reader["ownership"]["status"] == "reviewed":
                        reviewed_targets.extend(reader["units"])
            for target in reviewed_targets:
                unavailable = _target_unavailability(root, target, packages, after)
                if unavailable not in (None, "required-features", "separate-macos-gui-target"):
                    raise ValueError("reviewed target disappeared from current Cargo metadata or source tree: "
                                     + target["package"] + "/" + target["target"]["name"]
                                     + " (" + unavailable + ")")
    if extension is None:
        return {"eligible": False, "reasons": ["no-reviewed-test-input-contract"], "units": []}
    if not family_ids:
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
    other = ci_inputs.classify(root, uncovered, base=candidate["base_commit"],
                               revision=candidate["tested_commit"], _committed=committed)
    if any(active for key, active in other.items() if key.startswith("input_")):
        failures.append("uncovered-rust-or-shared-input")
    for family_id in sorted(family_ids):
        family = next(item for item in extension["families"] if item["id"] == family_id)
        matched.append(family_id)
        affected = sorted(set(covered).intersection(family["paths"]))
        family_guard_changes = sorted(
            path for path in changed
            if path != authority and path not in family["paths"]
            and any(path == guard or path.startswith(guard + "/") for guard in family["guards"])
        )
        if affected and family["ownership"]["status"] != "reviewed":
            failures.append("unresolved-owners:" + family_id)
        if affected and any(not _regular(before, path) or not _regular(after, path) for path in affected):
            failures.append("test-input-membership-or-kind:" + family_id)
        exclusions = [*family["paths"], authority]
        before_guard_digest = guard_inventory_digest(before, family["guards"], exclusions)
        after_guard_digest = guard_inventory_digest(after, family["guards"], exclusions)
        if (before_guard_digest != family["guard_inventory_sha256"]
                or after_guard_digest != family["guard_inventory_sha256"]):
            failures.append("guard-inventory-changed-or-unavailable:" + family_id)
        if family_guard_changes:
            failures.append("guard-input-changed:" + family_id)
        try:
            dependency_closure = set()
            for owner in family["owners"]:
                dependency_closure.update(
                    workspace_dependency_closure(root, metadata, owner["package"]))
            if sorted(dependency_closure) != family["dependency_packages"]:
                failures.append("workspace-dependency-closure-changed:" + family_id)
            for package_name in sorted(dependency_closure):
                package_root = workspace_package_root(root, metadata, package_name)
                manifest_path = ("Cargo.toml" if package_root == "."
                                 else package_root + "/Cargo.toml")
                if not _regular(before, manifest_path) or not _regular(after, manifest_path):
                    failures.append("dependency-manifest-unavailable:" + family_id + ":" + package_name)
                if package_root == ".":
                    # Root-package fixtures must explicitly guard their manifest,
                    # source tree and sibling integration tests.
                    if not {"Cargo.toml", "src", "tests"}.issubset(family["guards"]):
                        failures.append("dependency-root-guard-missing:" + family_id + ":" + package_name)
                elif package_root not in family["guards"]:
                    failures.append("dependency-root-guard-missing:" + family_id + ":" + package_name)
        except (KeyError, TypeError, ValueError, OSError, RuntimeError):
            failures.append("workspace-dependency-closure-unavailable:" + family_id)
        if affected:
            for owner in family["owners"]:
                unit = _owner(owner)
                units.append({**unit, "reasons": ["test-input:" + family_id], "inputs": affected})
    for output in reader_outputs:
        reader = extension["reader_units"].get(output)
        if reader is None:
            failures.append("unresolved-reader-output:" + output)
            continue
        if reader["ownership"]["status"] != "reviewed":
            failures.append("unresolved-reader-owners:" + output)
        for obligation in reader["units"]:
            units.append({**_reader_target(obligation), "reasons": ["source-reader:" + output],
                          "inputs": sorted(changed)})
    for unit in units:
        if _target_unavailability(root, unit, packages, after) is not None:
            failures.append("target-unavailable:" + unit["package"] + "/" + unit["target"]["name"])
    try:
        combined = _combine(units)
    except InventoryConflict as error:
        if not failures:
            raise
        # No target selection is authorized. Conflicting diagnostic pins must
        # not prevent execution of the already-required whole-package route.
        failures.append("inventory-conflict:" + str(error))
        combined = []
    return {"eligible": not failures, "reasons": sorted(set(failures)),
            "matched_contracts": matched, "units": combined}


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


def derive_router(root: Path, candidate: dict, *, comparison_head: str | None = None) -> dict:
    """Ask the existing router for the source route or a local coverage comparison."""
    environment = os.environ.copy()
    for key in ("GITHUB_OUTPUT", "GITHUB_ENV", "GITHUB_STEP_SUMMARY"):
        environment.pop(key, None)
    environment.update({
        "GIT_NO_REPLACE_OBJECTS": "1",
        "GITHUB_EVENT_NAME": candidate["event"],
        "GITHUB_SHA": candidate["tested_commit"],
        "KELD_CI_EVENT_NAME": candidate["event"],
        "KELD_CI_BASE_SHA": candidate["base_commit"],
        # The router's PR comparison is base -> source branch. GITHUB_SHA
        # remains the tested merge commit used by candidate_identity().
        "KELD_CI_HEAD_SHA": comparison_head or candidate["source_head"],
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
               _router: dict | None = None, require_local_coverage: bool = False) -> dict:
    """Build a candidate-bound plan; underscored arguments are internal fixture seams."""
    import ci_inputs

    from ci_validation_run import candidate as observe_candidate
    observed_before = observe_candidate(root)
    candidate = candidate_identity(root, base, tested, event, source_head)
    metadata = _metadata
    if metadata is None:
        try:
            metadata = json.loads(subprocess.check_output(
                ["cargo", "metadata", "--locked", "--offline", "--all-features", "--format-version", "1"],
                cwd=root))
        except subprocess.CalledProcessError:
            # The complete resolve graph is required only for precision. Retain
            # the existing package route if the local graph is unavailable.
            metadata = json.loads(subprocess.check_output(
                ["cargo", "metadata", "--locked", "--offline", "--no-deps", "--format-version", "1"],
                cwd=root))
    packages = metadata_index(root, metadata)
    changed = sorted(set(path.decode("utf-8", "strict") for path in _git(
        root, "diff", "--no-ext-diff", "--no-textconv", "--no-renames", "--name-only", "-z",
        base, tested, "--").split(b"\0") if path))
    registry_revision = candidate["tested_commit"]
    committed = ci_inputs.CommittedInputs(root)
    contract = committed.registry(registry_revision)
    selected = ci_inputs.classify(root, changed, base=base, revision=registry_revision, _committed=committed)
    precision = qualify_test_inputs(root, changed, contract, selected, candidate, packages, metadata, committed)
    router = derive_router(root, candidate) if _router is None else dict(_router)
    _require_consistent_fallback(router, selected, precision, packages, contract)
    fallback = legacy_units(router, packages)
    if (require_local_coverage and event == "pull_request"
            and _git(root, "rev-parse", candidate["source_head"] + "^{tree}").decode().strip()
            != candidate["tested_tree"]):
        # PR parity routes the source head. A manually resolved/edited merge
        # may introduce additional obligations in the tested tree. Ask the
        # same router about that tree, preserving the original PR route.
        tested_route = derive_router(root, candidate, comparison_head=candidate["tested_commit"])
        required = {(unit["package"], platform) for unit in legacy_units(tested_route, packages)
                    for platform in unit["platforms"]}
        available = {(unit["package"], platform) for unit in fallback for platform in unit["platforms"]}
        missing = sorted(required - available)
        if missing:
            raise ValueError("local package route omits tested merge obligations: " +
                             ", ".join(package + "/" + platform for package, platform in missing))
    if (candidate_identity(root, base, tested, event, source_head) != candidate
            or observe_candidate(root) != observed_before):
        raise ValueError("candidate changed during validation-plan discovery")
    return {"schema": SCHEMA, "candidate": candidate, "changed_paths": changed,
            "scope": "rust-nextest-targets", "mode": "reviewed-targets" if precision["eligible"] else "packages",
            "units": precision["units"] if precision["eligible"] else fallback,
            **({"fallback_units": fallback} if precision["eligible"] else {}),
            "precision": precision,
            "router_source": "existing-router" if _router is None else "internal-fixture",
            "preserved_router": dict(sorted(router.items())),
            "result_reuse": "unsupported"}


def hosted_evidence_plan(packages, comparison, gaps, latest_success):
    """Explain fresh execution per suite. Provider logs cannot authorize omission."""
    changed = set(comparison["changed_tracked_inputs"])
    missing = {(row["package"], row.get("suite")): row["reasons"] for row in gaps}
    units = []
    for package, metadata in sorted(packages.items()):
        suites = metadata["build_inputs"]["suites"]
        for name in sorted(suites) or [None]:
            reasons = list(missing.get((package, name), []))
            if latest_success is not True:
                reasons.append("stale-or-unsuccessful-attempt")
            if name is not None:
                tracked = suites[name]["direct_inputs"]["tracked_inputs"]
                if changed.intersection(tracked):
                    reasons.append("tracked-input-changed")
            if not comparison["same_tree"]:
                reasons.append("different-candidate-tree")
            reasons.extend(["unverified-transitive-inputs", "unauthenticated-test-output"])
            units.append({"package": package, "suite": name, "reasons": reasons})
    return {"candidate": comparison["commit"], "fresh": units, "reused": [],
            "required_check_authority": False}


def hosted_decision(record: dict, package: str, inspected: dict) -> dict:
    """Partition a validated Nextest inventory before the hosted runner starts.

    The current hosted route supplies no authenticated prior execution. Keep
    every active case fresh. Ignored cases and separately routed GUI suites
    must never be counted as either passed or reused here.
    """
    if (package not in record["packages"] or record["platform"] not in PLATFORMS
            or record["candidate"]["dirty"] is not False
            or record["required_check_authority"] is not False
            or record["reuse"].get("admissible") is not False):
        raise ValueError("unsupported hosted decision context")
    fresh, ignored = inspected["selected"], inspected["ignored"]
    identities = {(row["binary_id"], row["test_name"]) for row in fresh + ignored}
    if (inspected["filtered"] or len(identities) != len(fresh) + len(ignored)
            or len(identities) != inspected["discovered_count"]):
        raise ValueError("hosted inventory is filtered, overlapping or incomplete")
    deferred = inspected["undiscovered_suites"]
    if deferred and (package != "keld-host" or record["platform"] != "macos-latest"
                     or len(deferred) != 1):
        raise ValueError("unexpected deferred hosted suite")
    # The adapter validates the exact omitted binary against native metadata.
    return {"schema": "keld.hosted-case-decision/v1", "candidate": record["candidate"],
            "platform": record["platform"], "architecture": record["architecture"],
            "origin": record["origin"], "package": package,
            "fresh": fresh, "fresh_reason": "no-authenticated-prior-execution",
            "reused": [], "ignored": ignored, "deferred_suites": deferred,
            "required_check_authority": False}


def local_target_plan(plan: dict, target: str, completed_origin: str | None) -> dict:
    """Schedule just the local codec request. Never rewrite a package or hosted plan."""
    if (target != "keld-ipc::echo_unicode" or plan["router_source"] != "existing-router"
            or plan["mode"] != "packages" or not any(
                unit["package"] == "keld-ipc" and "macos-latest" in unit["platforms"]
                for unit in plan["units"])):
        raise ValueError("unsupported local reuse request")
    return {"candidate": plan["candidate"], "target": target, "required_check_authority": False,
            "result_reuse": "reused" if completed_origin is not None else "fresh",
            "pending_targets": [] if completed_origin is not None else [target]}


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
