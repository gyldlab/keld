"""Independent, read-only W6 new provider tuple verifier for *test-only* B2.

The fixed expected digests are input pins from W6's named selection receipt,
not derived from observed bytes. This does not approve any production Host.
"""
from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import sys

SOURCE = "a3f70d52a2ae7f199106f4b4a6d59513bc8abc51"
STAGE = Path(r"E:\k8-w6-pack-requalification-20261124\fresh-drawio31-a3f70d52a2ae")
ROOT = STAGE / "node_modules"
RECEIPT = Path(r"E:\k8-w6-pack-requalification-20261124\W6-NEW-A3F70D52-REQUALIFICATION-SELECTION-RECEIPT.json")
EXPECTED = {
    "electron": "7b53619f4b2ca4ded3cb0fdf83fb1da66b390e7c347596a5c446cca375100ca8",
    "api": "b978938157ce21de17a869446a0c643e819b4fdb63d04135aae9fd4a5a44a60b",
    "kipc": "eb8e17c8f7283fe3309526499d95f6997feb44b452f98ee17dd9945f2cae8bd6",
}
PROVIDERS = {
    "electron": ("electron", "keld-electron-0.0.1.tgz"),
    "api": ("@keld/api", "keld-api-0.0.1.tgz"),
    "kipc": ("@keld/kipc", "keld-kipc-0.0.1.tgz"),
}
DIGEST_FILES = {
    "package_sha256": "package.json",
    "lock_sha256": "package-lock.json",
    "keld_build_sha256": "keld.build.ts",
    "keld_config_sha256": "keld.config.ts",
}


class QualificationRefused(ValueError):
    pass


def insist(value: bool, detail: str) -> None:
    if not value:
        raise QualificationRefused(detail)


def sha(raw: bytes) -> str:
    return hashlib.sha256(raw).hexdigest()


def package_tree(directory: Path) -> tuple[str, int]:
    insist(directory.is_dir() and not directory.is_symlink(), f"unqualified provider directory: {directory}")
    entries: list[tuple[str, int, bytes]] = []
    for base, directories, files in os.walk(directory):
        directories.sort()
        files.sort()
        for child in directories:
            path = Path(base) / child
            insist(not path.is_symlink(), f"provider directory symlink: {path}")
        for child in files:
            path = Path(base) / child
            insist(path.is_file() and not path.is_symlink(), f"provider non-file/symlink: {path}")
            rel = path.relative_to(directory).as_posix()
            raw = path.read_bytes()
            entries.append((rel, len(raw), hashlib.sha256(raw).digest()))
    insist(len(entries) > 0, "empty package tree")
    h = hashlib.sha256()
    for name, size, digest in sorted(entries, key=lambda item: item[0].encode("utf-8")):
        h.update(name.encode("utf-8"))
        h.update(b"\0")
        h.update(str(size).encode("ascii"))
        h.update(b"\0")
        h.update(digest)
        h.update(b"\0")
    return h.hexdigest(), len(entries)


def verify(stage: Path, receipt: dict) -> dict:
    insist(stage.resolve() == STAGE.resolve(), "unexpected new W6 stage")
    insist(receipt.get("source_commit") == SOURCE, "wrong reviewed SDK source commit")
    insist(
        receipt.get("kind") == "W6_A3F70D52_INDEPENDENT_PACK_STAGE_GRAPH_DATA_FOR_W3_W1_REVIEW_NOT_AUTHORITY",
        "unexpected W6 record authority classification",
    )
    insist(receipt.get("independent_framework_grant") is False, "unapproved framework grant was asserted")
    insist(receipt.get("public_original_app_launched") is False, "unverified product launch claim")
    insist(receipt.get("signed_installer_built") is False, "out-of-scope installer claim")
    insist(receipt.get("original_app_source_unchanged") is True, "frozen original source changed")
    insist(Path(receipt.get("fresh_stage", "")).resolve() == stage.resolve(), "W6 receipt stage differs")
    for key, name in DIGEST_FILES.items():
        expected = receipt.get(key)
        insist(isinstance(expected, str) and len(expected) == 64, f"missing {key}")
        insist(sha((stage / name).read_bytes()) == expected, f"stage {name} SHA differs")
    graph = (stage / "keld.build.ts").read_text(encoding="utf-8")
    for name, expected in EXPECTED.items():
        insist(graph.count(expected) == 1, f"{name} fixed selected tree is missing/duplicated in stage graph")
    lock = json.loads((stage / "package-lock.json").read_text(encoding="utf-8"))
    insist(lock.get("lockfileVersion") == 3, "unexpected package lock version")
    pins = {}
    for label, (relative, archive) in PROVIDERS.items():
        observed = receipt["providers"][label]
        got, count = package_tree(stage / "node_modules" / relative)
        insist(got == EXPECTED[label], f"{label} changed from fixed selected pin")
        insist(observed["installed_tree_fingerprint"] == EXPECTED[label], f"{label} W6 selected pin mismatch")
        insist(count == observed["installed_files"], f"{label} W6 member count mismatch")
        archive_bytes = (stage / "vendor" / archive).read_bytes()
        archive_sha = sha(archive_bytes)
        archive_integrity = "sha512-" + base64.b64encode(hashlib.sha512(archive_bytes).digest()).decode("ascii")
        insist(archive_sha == observed["archive_sha256"], f"{label} archive digest mismatch")
        insist(archive_integrity == observed["archive_sha512_integrity"], f"{label} archive integrity mismatch")
        locked = lock["packages"]["node_modules/" + relative]
        insist(locked["integrity"] == archive_integrity, f"{label} locked archive integrity mismatch")
        insist(locked["resolved"] == "file:vendor/" + archive, f"{label} locked archive URL mismatch")
        pins[label] = {"tree": got, "files": count, "archive_sha256": archive_sha}
    insist(receipt["providers"]["electron"]["compiled_core_expected"] != EXPECTED["electron"],
           "new Electron must not masquerade as the old compiled production pin")
    return {"kind": "W4_INDEPENDENT_REHASH_TEST_ONLY_NOT_PRODUCTION_GRANT",
            "source_commit": SOURCE, "stage": str(stage), "providers": pins,
            "independent_framework_grant": False, "physical_native_pass": False}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--receipt", type=Path, default=RECEIPT)
    parser.add_argument("--stage", type=Path, default=STAGE)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    try:
        raw = args.receipt.read_bytes()
        insist(len(raw) <= 128_000, "W6 receipt oversized")
        observed = json.loads(raw)
        result = verify(args.stage, observed)
    except (OSError, KeyError, TypeError, ValueError) as exc:
        print(f"B2_NEW_PROVIDER_REFUSED {exc}", file=sys.stderr)
        return 1
    if args.out:
        insist(not args.out.exists(), "refuse overwrite evidence output")
        args.out.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print("B2_NEW_PROVIDER_INDEPENDENT_REHASH_MATCH_TEST_ONLY_NOT_PRODUCTION_GRANT")
    for name, item in result["providers"].items():
        print(name, item["tree"], item["files"])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
