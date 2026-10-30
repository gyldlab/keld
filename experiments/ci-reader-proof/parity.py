#!/usr/bin/env python3
"""Read-only GH-1275 shadow parity against the real legacy Python/shell router.

Run on an unchanged checkout: python3 -B experiments/ci-reader-proof/parity.py
This experiment cannot verify hosted CI or reviewer provenance.
"""

import argparse
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile
from unittest import mock

from shadow import ProofRejected, ShadowProof, ci_inputs, git


SHELL_CASES = [
    ["README.md"],
    ["docs/architecture/03-security.md"],
    ["docs/engineering/keld-error-codes.md"],
    ["crates/keld-ipc/src/frame.rs"],
    ["crates/keld-compat/tests/electron_lifecycle.rs"],
    ["crates/keld-native/src/fs.rs"],
    ["packages/@keld/electron/src/index.ts"],
    [".gitleaksignore"],
    ["Cargo.lock"],
    ["tools/ci_changes.sh"],
    ["unknown-new-file/ci-check-this.ext"],
    ["docs/architecture/03-security.md", "packages/@keld/electron/src/index.ts"],
]


def python_parity(root: Path, bound: dict):
    changes = [item[:] for item in SHELL_CASES]
    history = git(root, "rev-list", "--no-merges", "--max-count=170", "HEAD").decode().splitlines()
    for commit in history:
        blob = git(root, "diff-tree", "--no-commit-id", "--name-only", "-r", "-z", commit)
        changes.append([part.decode("utf-8", "strict") for part in blob.split(b"\0") if part])
    differences = []
    for i, paths in enumerate(changes):
        expected = ci_inputs.classify(root, paths, paths_only=True)
        with mock.patch.object(ci_inputs, "load", return_value=bound):
            actual = ci_inputs.classify(root, paths, paths_only=True)
        if expected != actual:
            differences.append({"case": i, "paths": paths,
                                "keys": sorted(k for k in set(expected) | set(actual)
                                               if expected.get(k) != actual.get(k))})
    # Full-mode and comparison-unavailable controls exercise the separate Git
    # certainty input used for real worktrees, PRs and pushes.
    for paths in SHELL_CASES:
        for unknown in (False, True):
            expected = ci_inputs.classify(root, paths, comparison_unknown=unknown)
            with mock.patch.object(ci_inputs, "load", return_value=bound):
                actual = ci_inputs.classify(root, paths, comparison_unknown=unknown)
            if expected != actual:
                differences.append({"full_mode": True, "unknown": unknown, "paths": paths})
    return {"paths_only_vectors": len(changes), "full_mode_vectors": 2 * len(SHELL_CASES),
            "mismatches": differences}


def shell_parity(root: Path, baseline: str):
    """Run the actual ci_changes.sh with and without a temporary Python CLI shim."""
    with tempfile.TemporaryDirectory(prefix="keld-ci-shadow-shell-") as directory:
        temp = Path(directory)
        wrapper = temp / "python3"
        bridge = Path(__file__).with_name("ci_bridge.py").resolve()
        # A local test shim is never checked in or activated from any workflow.
        wrapper.write_text("#!/bin/bash\nset -euo pipefail\n"
                           "if [[ \"${1:-}\" == '-B' && \"${2:-}\" == */tools/ci_inputs.py ]]; then\n"
                           "  shift 2\n"
                           f"  exec {shlex.quote(sys.executable)} -B {shlex.quote(str(bridge))} \"$@\"\n"
                           "fi\n"
                           f"exec {shlex.quote(sys.executable)} \"$@\"\n")
        wrapper.chmod(0o755)
        base_env = os.environ.copy()
        base_env["PYTHONDONTWRITEBYTECODE"] = "1"
        shadow_env = base_env.copy()
        shadow_env["PATH"] = str(temp) + os.pathsep + base_env["PATH"]
        shadow_env["GH1275_TEST_BASELINE"] = baseline
        differences = []
        for paths in SHELL_CASES:
            stdin = ("\0".join(paths) + "\0").encode("utf-8")
            command = ["bash", "tools/ci_changes.sh", "classify"]
            legacy = subprocess.run(command, input=stdin, cwd=root, env=base_env, capture_output=True)
            candidate = subprocess.run(command, input=stdin, cwd=root, env=shadow_env, capture_output=True)
            if legacy.returncode != candidate.returncode or legacy.stdout != candidate.stdout:
                differences.append({"paths": paths, "legacy_exit": legacy.returncode,
                                    "shadow_exit": candidate.returncode,
                                    "legacy_stdout": legacy.stdout.decode(errors="replace")[:500],
                                    "shadow_stdout": candidate.stdout.decode(errors="replace")[:500],
                                    "shadow_stderr": candidate.stderr.decode(errors="replace")[:500]})
        return {"actual_shell_cargo_metadata_vectors": len(SHELL_CASES), "mismatches": differences}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument("--pinned-base", help="Externally anchored test identity, NOT an admission receipt")
    options = parser.parse_args()
    root = options.root.resolve()
    baseline = options.pinned_base or git(root, "rev-parse", "HEAD").decode().strip()
    # Current HEAD fallback is a testing convenience, not a trusted production anchor.
    bound = ShadowProof(root, baseline).reconstruct()
    original = ci_inputs.load(root)
    if bound != original:
        raise ProofRejected("current source is not the authoritative valid legacy baseline")
    python = python_parity(root, bound)
    shell = shell_parity(root, baseline)
    result = {"root_head": git(root, "rev-parse", "HEAD").decode().strip(),
              "baseline": baseline, "test_only": True, "python": python, "shell": shell}
    print(json.dumps(result, indent=2))
    return int(bool(python["mismatches"] or shell["mismatches"]))


if __name__ == "__main__":
    raise SystemExit(main())
