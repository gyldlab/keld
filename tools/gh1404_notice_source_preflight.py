#!/usr/bin/env python3
"""Source-only GH-1404 original notice pre-sign file/mode custody.

NOT a legal opinion, Pack release admission, native signature or source selection.
The caller must supply a physical selected resource root and exact candidate
manifest. No publication, source rewrite, signing or installation occurs.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import sys

SCHEMA = "gh1404-b2-original-notice-source-preflight/v1"
HOLD = "UNQUALIFIED_SOURCE_ONLY_NOT_FOR_RELEASE"
REQUIRED_PROVIDERS = frozenset(("@keld/api", "@keld/electron", "@keld/kipc"))
MAX_NOTICE = 16 * 1024 * 1024
# Exact W24 source selection is historical engineering evidence, not approval.
SOURCE_COMMITS = {
    "originalDesktopSourceCommit": "2edf9fb97eff9bd94bdda33abfe1ee9e7f7bb55e",
    "originalWebappSourceCommit": "24b76c2cbd55d88e354042e8d329a2e4708972bc",
    "packSourceCommit": "43b5900a8c4f2726eae003f638a3f325d6a0f8cc",
}
REQUIRED_NOTICE_PATHS = frozenset({
    "LICENSE", "web/LICENSE", "web/js/libavoid-js/LICENSE",
    "web/js/libavoid-js/README.md", "web/js/libavoid-js/libavoid.min.js",
    "web/stencils/LICENSE", "web/shapes/LICENSE", "web/img/LICENSE",
    "web/templates/LICENSE", "node_modules/@types/node/LICENSE",
    "node_modules/undici-types/LICENSE", "node_modules/@keld/api/package.json",
    "node_modules/electron/package.json", "node_modules/@keld/kipc/package.json",
})
_DIR = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
_FILE = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK


class Refusal(ValueError):
    """Requested resource or source authority is not admissible."""


def require(condition: bool, message: str) -> None:
    if not condition:
        raise Refusal(message)


def source_manifest(raw: dict) -> list[dict]:
    require(isinstance(raw, dict) and raw.get("schema") == SCHEMA, "SOURCE_SCHEMA_REFUSED")
    require(raw.get("status") == HOLD, "SOURCE_RELEASE_STATUS_UNQUALIFIED_REQUIRED")
    require(set(raw) == {
        "schema", "status", "originalDesktopSourceCommit",
        "originalWebappSourceCommit", "packSourceCommit", "requiredFiles",
        "providerNoticeDecisions", "libavoidCorrespondingSource",
        "publisherLegalDecisionUrl", "sourceSelectionApprovalUrl",
    }, "SOURCE_UNEXPECTED_SELECTION_OR_APPROVAL_FIELD")
    for key, expected in SOURCE_COMMITS.items():
        require(raw.get(key) == expected, "SOURCE_COMMIT_PIN_MISMATCH:" + key)
    notices = raw.get("requiredFiles")
    require(isinstance(notices, list) and notices, "SOURCE_NOTICE_CENSUS_EMPTY")
    seen = set()
    for item in notices:
        require(isinstance(item, dict) and set(item) == {"path", "sourceClass", "sourceRelative", "sha256", "mode"},
                "SOURCE_NOTICE_ROW_INVALID")
        name = item["path"]
        require(isinstance(name, str) and name not in seen and
                all(part not in {"", ".", ".."} for part in name.split("/")) and
                not name.startswith("/"), "SOURCE_NOTICE_PATH_UNSAFE")
        seen.add(name)
        require(bool(re.fullmatch(r"[0-9a-f]{64}", str(item["sha256"]))), "SOURCE_NOTICE_SHA_MISSING:" + name)
        require(item["mode"] == "0644", "SOURCE_NOTICE_MODE_UNQUALIFIED:" + name)
    for mandatory in ("LICENSE", "web/LICENSE", "web/js/libavoid-js/LICENSE"):
        require(mandatory in seen, "SOURCE_NOTICE_MANDATORY_MISSING:" + mandatory)
    require(seen == REQUIRED_NOTICE_PATHS, "SOURCE_NOTICE_MEMBER_CENSUS_MISMATCH")
    providers = raw.get("providerNoticeDecisions")
    require(isinstance(providers, dict) and set(providers) == REQUIRED_PROVIDERS,
            "SOURCE_PROVIDER_NOTICE_CENSUS_MISMATCH")
    for name, fields in providers.items():
        require(isinstance(fields, dict) and fields == {
            "selectedLicense": None, "noticePath": None,
            "independentCodeownerUrl": None, "correspondingSourceUrl": None,
            "status": "UNQUALIFIED"}, "SOURCE_PROVIDER_LEGAL_AUTHORITY_UNQUALIFIED:" + name)
    require(raw.get("libavoidCorrespondingSource") == {
        "revision": None, "relinkMethod": None, "sourceOfferUrl": None,
        "independentLegalDecisionUrl": None, "status": "UNQUALIFIED",
    }, "SOURCE_LIBAVOID_CORRESPONDING_SOURCE_NOT_APPROVED")
    require(raw.get("publisherLegalDecisionUrl") is None and
            raw.get("sourceSelectionApprovalUrl") is None,
            "SOURCE_PUBLISHER_OR_CODEOWNER_APPROVAL_FORGED")
    return notices


def read_nofollow(root: Path, relative: str) -> tuple[bytes, int]:
    """Retain no-follow directory FDs until the file hash has been captured."""
    try:
        fd = os.open(root, _DIR)
    except OSError as exc:
        raise Refusal("SOURCE_ROOT_NOT_DIRECTORY") from exc
    try:
        parts = relative.split("/")
        for part in parts[:-1]:
            try:
                child = os.open(part, _DIR, dir_fd=fd)
            except OSError as exc:
                raise Refusal("SOURCE_NOTICE_COMPONENT_UNSAFE:" + relative) from exc
            os.close(fd)
            fd = child
        try:
            child = os.open(parts[-1], _FILE, dir_fd=fd)
        except OSError as exc:
            raise Refusal("SOURCE_NOTICE_FILE_MISSING_OR_LINKED:" + relative) from exc
        try:
            first = os.fstat(child)
            require(stat.S_ISREG(first.st_mode) and first.st_size <= MAX_NOTICE and first.st_nlink == 1,
                    "SOURCE_NOTICE_NOT_PRIVATE_REGULAR:" + relative)
            with os.fdopen(os.dup(child), "rb") as stream:
                data = stream.read(MAX_NOTICE + 1)
            after = os.fstat(child)
            identity = lambda s: (s.st_dev, s.st_ino, s.st_size, s.st_mode, s.st_mtime_ns, s.st_ctime_ns, s.st_nlink)
            require(identity(first) == identity(after) and len(data) == first.st_size,
                    "SOURCE_NOTICE_CHANGED_DURING_READ:" + relative)
            return data, stat.S_IMODE(first.st_mode)
        finally:
            os.close(child)
    finally:
        os.close(fd)


def verify(root: Path, selection: dict) -> dict:
    notices = source_manifest(selection)
    rows = []
    for row in notices:
        data, mode = read_nofollow(root, row["path"])
        require(hashlib.sha256(data).hexdigest() == row["sha256"],
                "SOURCE_NOTICE_BYTE_SHA_MISMATCH:" + row["path"])
        require(f"{mode:04o}" == row["mode"],
                "SOURCE_NOTICE_FILE_MODE_MISMATCH:" + row["path"])
        rows.append((row["path"], len(data), row["sha256"], row["mode"]))
    return {
        "sourceOnly": "PASS_PINNED_NOTICES_NO_FOLLOW",
        "noticeCount": len(rows),
        "sourceBytesVerified": sum(r[1] for r in rows),
        "releaseStatus": HOLD,
        "providerLegalAndPublisherApprovals": "MISSING",
    }


def release_admission(selection: dict) -> None:
    source_manifest(selection)
    raise Refusal("RELEASE_HOLD_OWNER_LEGAL_PROVIDER_SOURCE_NOT_APPROVED")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", required=True, type=Path)
    parser.add_argument("--manifest", type=Path, default=Path(__file__).parent /
                        "fixtures/gh1404_original_notices.UNQUALIFIED.json")
    parser.add_argument("--release", action="store_true")
    args = parser.parse_args()
    try:
        manifest = json.loads(args.manifest.read_text())
        result = verify(args.root, manifest)
        if args.release:
            release_admission(manifest)
        print(json.dumps(result, sort_keys=True))
    except (Refusal, OSError, ValueError, json.JSONDecodeError) as exc:
        print("NOTICE_PRE_SIGN_REFUSED:", exc, file=sys.stderr)
        return 3
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
