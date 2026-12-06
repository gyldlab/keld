"""Compare fresh ordinary native package/target evidence.

This qualification tool never admits historical results or changes CI routing.
Retained reports are observations, not authenticated execution origins. Exact
target parity is necessary but insufficient for excluding other targets.
"""

import argparse
import json
from pathlib import Path
import subprocess
import sys

import ci_validation_execute as execution
import ci_validation_build_inputs as build_inputs
import ci_validation_plan as planner
import ci_validation_receipt as outcomes
import ci_validation_run as native


SCHEMA = "keld.ci-validation-qualification/v1"
CONTEXT_FIELDS = ("platform", "nextest", "rustc", "python", "profile", "adapter_sha256")
BUILD_PLATFORM_FIELDS = ("platforms", "target-platform", "target-platforms")


def read_json(path):
    def unique(items):
        result = {}
        for key, value in items:
            if key in result:
                raise ValueError("duplicate JSON field: " + key)
            result[key] = value
        return result
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique)


def selection(invocation):
    """Extract only the supported unfiltered ordinary package/target forms."""
    run = invocation["run_command"]
    prefix = ["xvfb-run", "-a"] if run[:2] == ["xvfb-run", "-a"] else []
    offset = len(prefix)
    header = ["cargo", "nextest", "run", "--profile", "ci", "--tool-config-file"]
    if (run[offset:offset + len(header)] != header
            or not isinstance(run[offset + len(header)], str)
            or not run[offset + len(header)].startswith("keld-ci:")):
        raise ValueError("unsupported native command")
    args = run[offset + len(header) + 1:]
    allow_empty = invocation["allow_empty"]
    if type(allow_empty) is not bool or args[-1:] != ["--no-tests=" + ("pass" if allow_empty else "fail")]:
        raise ValueError("native no-tests policy disagrees")
    args = args[:-1]
    expected_list = [*prefix, "cargo", "nextest", "list", "--profile", "ci", "--tool-config-file",
                     run[offset + len(header)], *args, "--message-format", "json"]
    if invocation["list_command"] != expected_list:
        raise ValueError("native discovery and execution selections disagree")
    preparation = invocation.get("preparation")
    if preparation is not None:
        if (preparation.get("mode") != "fresh-build-once" or prefix
                or invocation.get("build_input_observation") is not True
                or not native.build_once_selection(preparation["selection"])
                or len(args) != 4 or args[0] != "--cargo-metadata" or args[2] != "--binaries-metadata"):
            raise ValueError("unsupported fresh preparation selection")
        reporting = run[offset + 3:offset + len(header) + 1]
        expected_build = ["cargo", "nextest", "list", *reporting, *preparation["selection"],
                          "--cargo-metadata", args[1], "--list-type", "binaries-only",
                          "--message-format", "json"]
        if (preparation["build_command"] != expected_build
                or preparation["metadata_command"] !=
                ["cargo", "metadata", "--locked", "--all-features", "--format-version", "1"]):
            raise ValueError("fresh build preparation command differs")
        args = preparation["selection"]
    locked = args[:1] == ["--locked"]
    if locked:
        args = args[1:]
    if len(args) < 2 or args[0] != "-p" or not planner.IDENTIFIER.fullmatch(args[1]):
        raise ValueError("qualification requires one ordinary package")
    package, tail = args[1], args[2:]
    if not tail:
        target = {"kind": "all", "name": "*"}
    elif tail == ["--lib"]:
        target = {"kind": "lib", "name": "*"}
    elif len(tail) == 2 and tail[0] == "--test" and planner.IDENTIFIER.fullmatch(tail[1]):
        target = {"kind": "test", "name": tail[1]}
    else:
        raise ValueError("unsupported target qualification selection")
    return {"package": package, "target": target, "locked": locked,
            "xvfb": bool(prefix), "allow_empty": allow_empty}


def observation(root: Path, directory: Path):
    receipt = read_json(directory / "receipt.json")
    invocation = receipt["invocation"]
    identity = invocation["candidate"]
    if identity["dirty"] is not False:
        raise ValueError("qualification requires a clean recorded candidate")
    commit = planner._revision(root, identity["commit"])
    tree = planner._git(root, "rev-parse", commit + "^{tree}").decode().strip()
    if identity["committed_tree"] != tree:
        raise ValueError("recorded candidate tree disagrees with Git")
    scope = selection(invocation)
    verified, inventory, details = execution.completed_details(
        directory, identity, allow_empty=scope["allow_empty"])
    if receipt != verified or set(inventory) != {scope["package"]}:
        raise ValueError("package evidence differs from the invocation")
    raw = details["inventory_document"]
    context = {key: invocation[key] for key in CONTEXT_FIELDS}
    context["build_platforms"] = {key: raw["rust-build-meta"].get(key)
                                  for key in BUILD_PLATFORM_FIELDS}
    compiler_inputs = None
    if invocation.get("build_input_observation") is True:
        compiler_inputs = outcomes._inventory_json(details["build_inputs"])
        if (compiler_inputs.get("schema") != build_inputs.SCHEMA
                or set(compiler_inputs["suites"]) != set(raw["rust-suites"])
                or compiler_inputs.get("reuse", {}).get("admissible") is not False):
            raise ValueError("compiler input observations disagree with native suite membership")
        for key, row in compiler_inputs["suites"].items():
            if (row["package"], row["kind"], row["binary_name"]) != (
                    raw["rust-suites"][key]["package-name"], raw["rust-suites"][key]["kind"],
                    raw["rust-suites"][key]["binary-name"]):
                raise ValueError("compiler input suite identity disagrees")
    return {"receipt": receipt, "candidate": identity, "scope": scope, "context": context,
            "inventory": inventory[scope["package"]], "suites": raw["rust-suites"],
            "compiler_inputs": compiler_inputs}


def suite_identity(suite):
    return tuple(suite.get(key) for key in ("package-id", "package-name", "binary-name", "kind",
                                            "build-platform"))


def target_parity(root: Path, full_dir: Path, target_dir: Path):
    full, target = observation(root, full_dir), observation(root, target_dir)
    fscope, tscope = full["scope"], target["scope"]
    if fscope["target"]["kind"] != "all" or tscope["target"]["kind"] == "all":
        raise ValueError("expected full-package and specific-target observations")
    if (full["candidate"] != target["candidate"] or full["context"] != target["context"]
            or any(fscope[key] != tscope[key] for key in ("package", "locked", "xvfb"))):
        raise ValueError("fresh target and full package use different candidate or native context")
    expected = {binary for binary, suite in full["suites"].items()
                if suite["kind"] == tscope["target"]["kind"] and
                (tscope["target"]["kind"] == "lib" or suite["binary-name"] == tscope["target"]["name"])}
    if len(expected) != 1 or set(target["suites"]) != expected:
        raise ValueError("target suite membership differs from full package inventory")
    for binary in expected:
        if suite_identity(full["suites"][binary]) != suite_identity(target["suites"][binary]):
            raise ValueError("target binary identity differs")
    for group in ("selected", "ignored"):
        projected = {case for case in full["inventory"][group] if case[0] in expected}
        if projected != target["inventory"][group]:
            raise ValueError("target case identity differs: " + group)
    selected = len(target["inventory"]["selected"])
    total = len(full["inventory"]["selected"])
    if not selected:
        raise ValueError("empty target is not a positive qualification")
    result = {"schema": SCHEMA, "role": "fresh-target-parity", "matched": True,
            "candidate": full["candidate"], "scope": tscope, "suite_ids": sorted(expected),
            "counts": {"full_passed": total, "target_passed": selected,
                       "outside_target": total - selected,
                       "target_ignored": len(target["inventory"]["ignored"])},
            "seconds": {"full": full["receipt"]["seconds"], "target": target["receipt"]["seconds"]},
            "required_check_authority": False, "reuse": {"admissible": False},
            "limits": "Exact fresh target projection only; no proof of unaffected external readers, "
                      "feature equivalence or safe omission. Timing includes cache/order effects."}
    if full["compiler_inputs"] is not None and target["compiler_inputs"] is not None:
        projection = dict(full["compiler_inputs"], suites={
            key: full["compiler_inputs"]["suites"][key] for key in expected})
        result["compiler_input_comparison"] = build_inputs.compare_direct_inputs(
            projection, target["compiler_inputs"], [])
    return result


def input_comparison(root: Path, earlier: Path, later: Path):
    """Compare recorded facts from two complete observations, never admit a result."""
    a, b = observation(root, earlier), observation(root, later)
    paths = planner._git(root, "diff", "--no-renames", "--name-only", "-z",
                         a["candidate"]["commit"], b["candidate"]["commit"], "--")
    changed = sorted(name.decode("utf-8", "strict") for name in paths.split(b"\0") if name)
    differences = [field for field in ("candidate", "scope", "context", "inventory")
                   if a[field] != b[field]]
    if ({k: suite_identity(v) for k, v in a["suites"].items()} !=
            {k: suite_identity(v) for k, v in b["suites"].items()}):
        differences.append("suite-identity")
    result = {"schema": SCHEMA, "role": "fresh-input-comparison",
            "earlier": a["candidate"], "later": b["candidate"],
            "changed_tracked_paths": changed, "observed_differences": differences,
            "required_check_authority": False,
            "reuse": {"admissible": False, "decision": "fresh-required",
                      "unqualified": ["authenticated-original-execution", "complete-transitive-inputs",
                                      "effective-features-and-external-dependencies",
                                      "generated-and-environment-sensitive-inputs"]}}
    if a["compiler_inputs"] is not None and b["compiler_inputs"] is not None:
        result["compiler_input_comparison"] = build_inputs.compare_direct_inputs(
            a["compiler_inputs"], b["compiler_inputs"], changed)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("target", "inputs"))
    parser.add_argument("earlier", type=Path)
    parser.add_argument("later", type=Path)
    args = parser.parse_args()
    function = target_parity if args.mode == "target" else input_comparison
    try:
        result = function(Path.cwd().resolve(), args.earlier.resolve(), args.later.resolve())
    except (KeyError, TypeError, ValueError, OSError, IndexError, subprocess.CalledProcessError) as error:
        print(f"ci-validation-qualify: {error}; no qualification report", file=sys.stderr)
        return 1
    print(json.dumps(result, sort_keys=True, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
