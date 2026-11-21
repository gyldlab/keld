#!/usr/bin/env python3
"""Independent B-3 source-only archive, lock and installed-byte observer.

This reviewer check does not select qualified Host/Bun/provider inputs, compute
the shipping graph hash, or authorize release. It requires a source-preserving
candidate lock and an actual offline-installed tree prepared outside the repo.
"""

import argparse
import base64
from hashlib import sha256, sha512
from io import BytesIO
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tarfile


MAX_ARCHIVE = 32 * 1024 * 1024
MAX_MEMBER = 8 * 1024 * 1024
MAX_MEMBERS = 1000
FIXTURE = "crates/keld-cli/tests/fixtures/gh1404-minimal-app"
SENTINELS = (
    "UNQUALIFIED_HOST_SHA256",
    "UNQUALIFIED_BUN_SHA256",
    "UNQUALIFIED_PROVIDER_API",
    "UNQUALIFIED_PROVIDER_ELECTRON",
    "UNQUALIFIED_PROVIDER_KIPC",
)


def require(condition, description):
    if not condition:
        raise ValueError(description)


def read_json(path):
    return json.loads(path.read_text("utf8"))


def git(source, *args):
    completed = subprocess.run(
        ["git", "-C", str(source), *args],
        capture_output=True, text=True, check=False,
    )
    require(completed.returncode == 0, "source Git identity or tree mismatch: " + " ".join(args))
    return completed.stdout.strip()


def immutable_selected_bytes(source, selected, relative):
    # Read the immutable selected Git blob, not an uncommitted worktree copy.
    # Both fixture files participate in the independent source/lock receipt.
    result = subprocess.run(
        ["git", "-C", str(source), "show", selected + ":" + relative],
        capture_output=True, check=False,
    )
    require(result.returncode == 0, "selected source fixture Git blob missing: " + relative)
    return result.stdout


def ensure_regular(path, label):
    require(not path.is_symlink() and path.is_file(), label + ": missing or linked file")
    require(stat.S_ISREG(path.lstat().st_mode), label + ": not a regular file")


def archive_members(data, label):
    require(0 < len(data) <= MAX_ARCHIVE, label + ": archive size outside bound")
    files = {}
    total = 0
    with tarfile.open(fileobj=BytesIO(data), mode="r:gz") as archive:
        members = archive.getmembers()
        require(0 < len(members) <= MAX_MEMBERS, label + ": archive member count outside bound")
        for member in members:
            if member.isdir() and member.name in {"package", "package/"}:
                continue
            require(member.name.startswith("package/"), label + ": archive escaped package root")
            require("\\" not in member.name and "\x00" not in member.name,
                    label + ": unsafe archive member path")
            parts = member.name.split("/")[1:]
            require(bool(parts) and all(p not in {"", ".", ".."} for p in parts),
                    label + ": unsafe archive member path")
            relative = "/".join(parts)
            require(relative not in files, label + ": duplicate archive member")
            if member.isdir():
                continue
            require(member.isfile(), label + ": non-regular archive member")
            require(0 <= member.size <= MAX_MEMBER, label + ": oversized archive member")
            require(member.mode & ~0o777 == 0, label + ": invalid archive member mode")
            opened = archive.extractfile(member)
            require(opened is not None, label + ": unreadable archive member")
            content = opened.read(MAX_MEMBER + 1)
            require(len(content) == member.size, label + ": truncated archive member")
            total += len(content)
            require(total <= MAX_ARCHIVE, label + ": excessive expanded bytes")
            files[relative] = (content, member.mode & 0o777)
    require("package.json" in files, label + ": missing package.json")
    return files


def compare_installed(package_root, files, label):
    require(package_root.is_dir() and not package_root.is_symlink(),
            label + ": installed provider directory missing or linked")
    found = set()
    for directory, directories, filenames in os.walk(package_root, followlinks=False):
        base = Path(directory)
        for item in directories:
            require(not (base / item).is_symlink(), label + ": installed directory symlink")
        for item in filenames:
            path = base / item
            require(not path.is_symlink(), label + ": installed member symlink")
            relative = path.relative_to(package_root).as_posix()
            found.add(relative)
    require(found == set(files), label + ": unexpected or absent installed members: " +
            ",".join(sorted(found ^ set(files))[:12]))
    rows = []
    # Core graph_contract.rs:1922-1948 owns the canonical provider fingerprint.
    # This independent reader computes the same *candidate* data over physical
    # installed file bytes; a matching value is not an owner approval or grant.
    core_fingerprint = sha256()
    for name, (archive_bytes, expected_mode) in sorted(
        files.items(), key=lambda item: item[0].encode("utf8")
    ):
        installed = package_root / name
        ensure_regular(installed, label + " installed " + name)
        physical = installed.read_bytes()
        require(physical == archive_bytes, label + ": installed member bytes changed: " + name)
        mode = stat.S_IMODE(installed.stat().st_mode)
        require(mode == expected_mode, label + ": installed member mode changed: " + name)
        rows.append({"path": name, "sha256": sha256(physical).hexdigest(), "mode": oct(mode)})
        # Core's sorted GraphDocument row algorithm (no file-mode bytes):
        # relative UTF-8 path, decimal length and *raw* SHA-256, each NUL-terminated.
        core_fingerprint.update(name.encode("utf8") + b"\0")
        core_fingerprint.update(str(len(physical)).encode("ascii") + b"\0")
        core_fingerprint.update(sha256(physical).digest() + b"\0")
    # A reviewer-defined file/mode witness, NOT Keld's shipping provider-tree digest.
    witness = sha256(json.dumps(rows, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
    return witness, core_fingerprint.hexdigest()


def validate(source, selected, candidate, repro):
    require(re.fullmatch("[0-9a-f]{40}", selected) is not None,
            "source revision must be an exact 40-hex commit")
    git(source, "rev-parse", "--verify", selected + "^{commit}")
    git(source, "merge-base", "--is-ancestor", selected, "HEAD")
    git(source, "diff", "--quiet", selected, "HEAD", "--", "packages/@keld")
    require(not git(source, "status", "--porcelain", "--", "packages/@keld"),
            "source package files have unpublished edits")
    producer = source / "packages/@keld/kipc/scripts/package-artifacts.ts"
    ensure_regular(producer, "selected source producer")
    selected_package = source / FIXTURE / "package.json"
    selected_build = source / FIXTURE / "keld.build.ts"
    ensure_regular(selected_package, "source fixture")
    ensure_regular(selected_build, "source build")
    for relative in (FIXTURE + "/package.json", FIXTURE + "/keld.build.ts"):
        physical = source / relative
        require(
            physical.read_bytes() == immutable_selected_bytes(source, selected, relative),
            "selected source fixture changed after selected commit: " + relative,
        )
    require(all(marker in selected_build.read_text("utf8") for marker in SENTINELS),
            "source fixture no longer has the five UNQUALIFIED sentinels")
    project_package = candidate / "package.json"
    ensure_regular(project_package, "candidate source manifest")
    require(project_package.read_bytes() == selected_package.read_bytes(),
            "candidate package.json differs from selected source")
    manifest = read_json(project_package)
    lock_path = candidate / "package-lock.json"
    ensure_regular(lock_path, "candidate lock")
    lock = read_json(lock_path)
    require(lock.get("lockfileVersion") == 3 and lock.get("requires") is True,
            "candidate lock is not npm lock v3")
    require(lock.get("name") == manifest.get("name") and lock.get("version") == manifest.get("version"),
            "candidate lock identity differs from source")
    rows = lock.get("packages")
    require(isinstance(rows, dict) and isinstance(rows.get(""), dict),
            "candidate lock lacks root row")
    require(rows[""].get("dependencies") == manifest.get("dependencies"),
            "candidate lock root dependencies disagree with source alias")

    api = read_json(source / "packages/@keld/api/package.json")
    kipc = read_json(source / "packages/@keld/kipc/package.json")
    electron = read_json(source / "packages/@keld/electron/package.json")
    node_version = electron["dependencies"]["@types/node"]
    undici_row = rows.get("node_modules/undici-types", {})
    undici_version = undici_row.get("version")
    require(isinstance(undici_version, str) and re.fullmatch(r"8\.3\.\d+", undici_version),
            "candidate undici-types version outside selected type closure")
    expected = [
        ("@keld/api", "node_modules/@keld/api", f"keld-api-{api['version']}.tgz",
         api["version"],
         {"@keld/kipc": kipc["version"]}),
        ("@keld/kipc", "node_modules/@keld/kipc", f"keld-kipc-{kipc['version']}.tgz",
         kipc["version"], {}),
        ("@keld/electron", "node_modules/electron",
         f"keld-electron-{electron['version']}.tgz", electron["version"],
         {"@keld/api": api["version"], "@keld/kipc": kipc["version"],
          "@types/node": node_version}),
        ("@types/node", "node_modules/@types/node", f"types-node-{node_version}.tgz",
         node_version, {"undici-types": "~8.3.0"}),
        ("undici-types", "node_modules/undici-types",
         f"undici-types-{undici_version}.tgz", undici_version, {}),
    ]
    require(set(rows) == {"", *(location for _, location, _, _, _ in expected)},
            "candidate lock has missing or foreign package rows")
    require(manifest.get("dependencies") == {
        "@keld/api": api["version"], "@keld/kipc": kipc["version"],
        "electron": "npm:@keld/electron@" + electron["version"],
    }, "candidate source alias is not the closed first-party selector")

    receipts = []
    for name, location, filename, source_version, dependencies in expected:
        row = rows[location]
        lock_name = row.get("name", name)
        require(lock_name == name and row.get("version") == source_version,
                name + ": lock differs from selected source version")
        require(row.get("dependencies", {}) == dependencies,
                name + ": wrong installed dependency closure")
        require("hasInstallScript" not in row,
                name + ": lock contains unqualified install script metadata")
        require(row.get("resolved") == "file:vendor/" + filename,
                name + ": resolved path must select the exact local archive")
        archive = candidate / "vendor" / filename
        duplicate = repro / filename
        ensure_regular(archive, name + " archive")
        ensure_regular(duplicate, name + " reproduced archive")
        packed = archive.read_bytes()
        require(packed == duplicate.read_bytes(),
                name + ": cross-CWD archive reproducibility mismatch")
        sri = "sha512-" + base64.b64encode(sha512(packed).digest()).decode("ascii")
        require(row.get("integrity") == sri,
                name + ": lock integrity does not match actual archive")
        files = archive_members(packed, name)
        packed_manifest = json.loads(files["package.json"][0])
        require(packed_manifest.get("name") == name and
                packed_manifest.get("version") == row["version"],
                name + ": archive manifest does not match lock identity")
        require(packed_manifest.get("dependencies", {}) == dependencies,
                name + ": archive dependency closure differs from lock")
        if name.startswith("@keld/"):
            require("scripts" not in packed_manifest, name + ": package shipped lifecycle scripts")
            require(not any(
                "test-hooks" in member or ".test." in member or "/test/" in member
                for member in files
            ), name + ": release archive contains test-only source")
        if name == "@keld/kipc" and "transport.js" in files:
            transport = files["transport.js"][0]
            require(b"KELD_KIPC_TEST_HOOKS" not in transport and
                    b"openWorkerLinkForTest" not in transport,
                    "KIPC release transport retains test hooks")
        witness, candidate_core_tree = compare_installed(candidate / location, files, name)
        row_receipt = {
            "name": name, "lockRow": location, "resolved": row["resolved"],
            "archiveSha256": sha256(packed).hexdigest(), "archiveSha512Integrity": sri,
            "memberCount": len(files), "installedByteModeWitness": witness,
        }
        if name in {"@keld/electron", "@keld/api", "@keld/kipc"}:
            row_receipt["candidateCoreUnpackedTreeSha256"] = candidate_core_tree
        receipts.append(row_receipt)
    return {
        "schema": "keld.gh1404-b3-source-receipt/v1",
        "status": "UNQUALIFIED_SOURCE_ONLY",
        "selectedSourceHead": selected,
        "producerSourceSha256": sha256(producer.read_bytes()).hexdigest(),
        "selectedManifestSha256": sha256(selected_package.read_bytes()).hexdigest(),
        "candidateLockSha256": sha256(lock_path.read_bytes()).hexdigest(),
        "allFivePinsRemainUnqualified": True,
        "note": "Core-format provider digests are derived from unqualified physical input bytes; "
                "independent source-owner selection, signed Host/Pack/Guard and installed "
                "graph admission remain unproved.",
        "packages": receipts,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-root", required=True, type=Path)
    parser.add_argument("--selected-revision", required=True)
    parser.add_argument("--candidate-root", required=True, type=Path)
    parser.add_argument("--repro-dir", required=True, type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    try:
        receipt = validate(
            args.source_root.resolve(), args.selected_revision,
            args.candidate_root.resolve(), args.repro_dir.resolve(),
        )
    except (ValueError, OSError, tarfile.TarError, KeyError, TypeError, json.JSONDecodeError) as error:
        print("B3_CANDIDATE_REFUSED: " + str(error), file=sys.stderr)
        return 2
    result = json.dumps(receipt, sort_keys=True, indent=2) + "\n"
    if args.output is not None:
        args.output.write_text(result, encoding="utf8")
    print(result, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())
