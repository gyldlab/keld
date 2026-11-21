#!/usr/bin/env python3
"""Source-only W17 optional-hybrid draw.io resource→copied-Pack-content gate.

Never selects original extensions for public release and never signs an app.
An approved Pack owner must embed the final selected member comparison inside
Pack's captured-root/finalizer transaction before publication.
"""
from __future__ import annotations

import argparse
from contextlib import ExitStack
import hashlib
import json
import os
from pathlib import Path
import stat
import sys

ORIGINAL_COMMIT = "24b76c2cbd55d88e354042e8d329a2e4708972bc"
UPSTREAM_ROOT_TREE = "dded4c5aaecbc5a7fb87e92d9363b80a36329488"
MANIFEST_SHA256 = "2950b8a148d616fb13e0fcfca65d42a6bf9d4978b5497e3e8b4b8fb5b3bd0268"
DOMAIN_SHA256 = "0eb9c829115d0de35bb62999935aa40ee2879dca780c8a5356deb5a059866018"
FROZEN_EXTENSIONS_SHA256 = "06dd7eeae1e7b97f4106005f31fd38a8f81d92d0a532b3e12474555fa38d2846"
REGENERATED_EXTENSIONS_SHA256 = "e793c481575e82f1a14fa651fe4c8484a50e252dd1cf5762cb160cf34144a3d0"
PREFIX = "src/main/webapp/"
EXPECTED_FILES = 3339
EXPECTED_G1 = 6
MAX_RESOURCE = 64 * 1024 * 1024


class Refusal(ValueError):
    """Copied resource does not match exact source-only candidate authority."""


def require(valid: bool, description: str) -> None:
    if not valid:
        raise Refusal(description)


def validate_manifest(path: Path) -> list[dict]:
    raw = path.read_bytes()
    require(hashlib.sha256(raw).hexdigest() == MANIFEST_SHA256, "SOURCE_MANIFEST_PIN_CHANGED")
    manifest = json.loads(raw)
    require(manifest.get("status") == "OPTIONAL_HYBRID_SELECTION_ONLY_OWNER_APPROVAL_REQUIRED" and
            manifest.get("releaseQualified") is False and
            manifest.get("fullSourceToByteReproducibilityEstablished") is False,
            "SOURCE_OPTIONAL_HYBRID_RELEASE_STATUS_INVALID")
    require(manifest.get("originalPinnedCommit") == ORIGINAL_COMMIT and
            manifest.get("originalPinnedTree") == UPSTREAM_ROOT_TREE,
            "SOURCE_ORIGINAL_GIT_IDENTITY_CHANGED")
    entries = manifest.get("selectedFiles")
    require(isinstance(entries, list) and len(entries) == EXPECTED_FILES,
            "SOURCE_MEMBER_CENSUS_WRONG")
    h = hashlib.sha256(b"keld.gh1404.b2.optional-original-extensions-hybrid/v1\0")
    seen = set()
    generated = 0
    for item in entries:
        require(isinstance(item, dict) and isinstance(item.get("relativePath"), str),
                "SOURCE_ROW_MALFORMED")
        rel = item["relativePath"]
        require(rel.startswith(PREFIX) and rel not in seen and
                all(s not in ("", ".", "..") for s in rel.split("/")),
                "SOURCE_PATH_UNSAFE_OR_REPEATED")
        seen.add(rel)
        require(item.get("mode") == "0644" and
                isinstance(item.get("bytes"), int) and 0 <= item["bytes"] <= MAX_RESOURCE,
                "SOURCE_MODE_OR_SIZE_UNEXPECTED")
        if item.get("selection") == "BUILT_G1_FROM_VERIFIED_131_SOURCE":
            generated += 1
            require(item.get("pinnedSourceGitBlob") is None and
                    isinstance(item.get("observedSha256"), str) and
                    len(item["observedSha256"]) == 64, "SOURCE_G1_DIGEST_MISSING")
        else:
            require(item.get("selection") == "FROZEN_PINNED_UPSTREAM_ORIGINAL" and
                    isinstance(item.get("pinnedSourceGitBlob"), str) and
                    len(item["pinnedSourceGitBlob"]) == 40,
                    "SOURCE_ORIGINAL_GIT_BLOB_MISSING")
        h.update(json.dumps(item, sort_keys=True, separators=(",", ":")).encode() + b"\n")
    require(generated == EXPECTED_G1 and len(seen) == EXPECTED_FILES, "SOURCE_G1_SELECTION_CENSUS")
    require(h.hexdigest() == DOMAIN_SHA256 and
            manifest.get("selectedFileManifestDomainSha256") == DOMAIN_SHA256,
            "SOURCE_SELECTION_DOMAIN_MISMATCH")
    frozen = next(item for item in entries if item["relativePath"] == PREFIX + "js/extensions.min.js")
    require(frozen["selection"] == "FROZEN_PINNED_UPSTREAM_ORIGINAL" and
            frozen["bytes"] == 3909802 and
            frozen["observedSha256"] == FROZEN_EXTENSIONS_SHA256 and
            frozen["pinnedSourceGitBlob"] == "8d09ed0fd02a1e31c666c6be4b2d7723cffc8e7a",
            "SOURCE_FROZEN_EXTENSIONS_UNQUALIFIED")
    return entries


def physical(root: Path, relative: str) -> dict:
    require(relative and not relative.startswith("/") and
            all(part not in ("", ".", "..") for part in relative.split("/")),
            "SOURCE_CONSUMPTION_PATH_UNSAFE")
    with ExitStack() as keep:
        # Opening only the final root O_NOFOLLOW misses an earlier symlink in
        # an absolute pathname; anchor and retain EACH ancestor descriptor.
        flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
        absolute_root = Path(os.path.abspath(root))
        try:
            current = os.open("/", flags)
        except OSError as exc:
            raise Refusal("SOURCE_CONSUMPTION_ROOT_UNSAFE") from exc
        keep.callback(os.close, current)
        for part in absolute_root.parts[1:]:
            try:
                before = os.stat(part, dir_fd=current, follow_symlinks=False)
                require(stat.S_ISDIR(before.st_mode),
                        "SOURCE_CONSUMPTION_ABSOLUTE_ANCESTOR_UNSAFE")
                child = os.open(part, flags, dir_fd=current)
            except OSError as exc:
                raise Refusal("SOURCE_CONSUMPTION_ABSOLUTE_ANCESTOR_UNSAFE") from exc
            keep.callback(os.close, child)
            after = os.fstat(child)
            require((before.st_dev, before.st_ino, before.st_mode) ==
                    (after.st_dev, after.st_ino, after.st_mode),
                    "SOURCE_CONSUMPTION_ABSOLUTE_ANCESTOR_CHANGED")
            current = child
        for part in relative.split("/")[:-1]:
            try:
                child = os.open(part, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW,
                                dir_fd=current)
            except OSError as exc:
                raise Refusal("SOURCE_CONSUMPTION_PARENT_UNSAFE:" + relative) from exc
            keep.callback(os.close, child)
            current = child
        try:
            opened = os.open(relative.split("/")[-1],
                             os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK,
                             dir_fd=current)
        except OSError as exc:
            raise Refusal("SOURCE_CONSUMPTION_LEAF_UNSAFE:" + relative) from exc
        keep.callback(os.close, opened)
        before = os.fstat(opened)
        assert_same = lambda m: (m.st_dev,m.st_ino,m.st_mode,m.st_size,m.st_uid,
                                 m.st_nlink,m.st_mtime_ns,m.st_ctime_ns)
        require(stat.S_ISREG(before.st_mode) and stat.S_IMODE(before.st_mode) == 0o644
                and before.st_nlink == 1 and before.st_uid == os.getuid()
                and 0 <= before.st_size <= MAX_RESOURCE,
                "SOURCE_CONSUMPTION_MODE_OWNER_OR_KIND:" + relative)
        sha = hashlib.sha256()
        git_oid = hashlib.sha1(f"blob {before.st_size}\0".encode())
        read = 0
        while block := os.read(opened, 128*1024):
            sha.update(block)
            git_oid.update(block)
            read += len(block)
            require(read <= before.st_size, "SOURCE_CONSUMPTION_GROWN:" + relative)
        after = os.fstat(opened)
        require(read == before.st_size and assert_same(before) == assert_same(after),
                "SOURCE_CONSUMPTION_CHANGED_DURING_READ:" + relative)
        return {"bytes":read, "sha256":sha.hexdigest(), "gitBlob":git_oid.hexdigest(),
                "mode":"0644", "device":before.st_dev, "inode":before.st_ino}


def verify_member(web_root: Path, selected: dict, prior_source_identity: dict | None = None) -> dict:
    require(selected["relativePath"].startswith(PREFIX), "SOURCE_MEMBER_NOT_WEBAPP")
    rel = selected["relativePath"][len(PREFIX):]
    observed = physical(web_root, rel)
    require(observed["bytes"] == selected["bytes"], "SOURCE_COPIED_SIZE_MISMATCH:" + rel)
    require(observed["mode"] == selected["mode"], "SOURCE_COPIED_MODE_MISMATCH:" + rel)
    if selected["selection"] == "FROZEN_PINNED_UPSTREAM_ORIGINAL":
        require(observed["gitBlob"] == selected["pinnedSourceGitBlob"],
                "SOURCE_COPIED_ORIGINAL_GIT_BLOB_MISMATCH:" + rel)
    else:
        require(observed["sha256"] == selected["observedSha256"],
                "SOURCE_COPIED_G1_SHA_MISMATCH:" + rel)
    if selected["observedSha256"] is not None:
        require(observed["sha256"] == selected["observedSha256"],
                "SOURCE_COPIED_SOURCE_SHA_MISMATCH:" + rel)
    if prior_source_identity is not None:
        require((observed["device"],observed["inode"]) ==
                (prior_source_identity["device"],prior_source_identity["inode"]),
                "SOURCE_CONSUMPTION_SOURCE_INODE_CHANGED:" + rel)
    return observed


def captured_rows(receipt_path: Path, selected: list[dict]) -> dict[str, dict]:
    """Compare Pack's own captured member map to a separately pinned selection."""
    candidate = json.loads(receipt_path.read_bytes())
    require(candidate.get("artifactClass") == "local-adhoc", "SOURCE_PACK_RECEIPT_CLASS_UNQUALIFIED")
    raw = candidate.get("capturedApplicationFiles")
    require(isinstance(raw, list), "SOURCE_PACK_RECEIPT_MEMBER_MAP_MISSING")
    included = [item for item in raw if item.get("kind") == "file" and
                item.get("path", "").startswith("web/")]
    copied = {item["path"][4:]: item for item in included}
    desired = {item["relativePath"][len(PREFIX):] for item in selected}
    require(len(copied) == len(included) and set(copied) == desired,
            "SOURCE_PACK_RECEIPT_MEMBER_CENSUS_MISMATCH")
    for selected_item in selected:
        relative = selected_item["relativePath"][len(PREFIX):]
        record = copied[relative]
        require(record.get("mode") == 0o644 and
                record.get("size") == selected_item["bytes"],
                "SOURCE_PACK_RECEIPT_MODE_OR_SIZE_MISMATCH:" + relative)
        expected_sha = selected_item.get("observedSha256")
        if expected_sha is not None:
            require(record.get("sha256") == expected_sha,
                    "SOURCE_PACK_RECEIPT_SELECTED_SHA_MISMATCH:" + relative)
    return copied


def verify_copied_webapp(web_root: Path, manifest: Path,
                         pack_receipt: Path | None = None) -> dict:
    selected = validate_manifest(manifest)
    copied = captured_rows(pack_receipt, selected) if pack_receipt else None
    count=0
    bytes_count=0
    for item in selected:
        observed=verify_member(web_root,item)
        relative=item["relativePath"][len(PREFIX):]
        if copied is not None:
            record=copied[relative]
            require(record["sha256"] == observed["sha256"],
                    "SOURCE_PACK_CAPTURE_VS_CONSUMPTION_MISMATCH:" + relative)
        bytes_count += observed["bytes"]
        count += 1
    return {"status":"SOURCE_ONLY_SELECTED_COPIED_MEMBERS_MATCH",
            "files":count,"bytes":bytes_count,"releaseQualified":False,
            "packCapturedMembersCompared":count if copied is not None else 0}


def main() -> int:
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest",required=True,type=Path)
    parser.add_argument("--web-root",required=True,type=Path)
    parser.add_argument("--pack-receipt",type=Path)
    args=parser.parse_args()
    try:
        print(json.dumps(verify_copied_webapp(args.web_root,args.manifest,args.pack_receipt),sort_keys=True))
        return 0
    except (Refusal, OSError, ValueError, KeyError, StopIteration) as exc:
        print("SOURCE_TO_PACK_CONSUMPTION_REFUSED:",exc,file=sys.stderr)
        return 2


if __name__=="__main__":
    raise SystemExit(main())
