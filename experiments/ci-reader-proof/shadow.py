#!/usr/bin/env python3
"""GH-1275 experimental Git-tree reader proof checker. NEVER a CI authority.

This module is deliberately outside tools/* and is not imported by the KELD router.
No PR author can obtain trusted review by writing a matching checksum. The only
review injection is a test fixture input; the command-line interface refuses it.
The approved tools/ci_inputs.py SHA contract remains the sole CI selector.
"""

import argparse
import copy
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import unicodedata
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
import ci_inputs  # noqa: E402 - import KELD's unchanged selector, never a second policy


SCHEMA = "keld.ci-reader-proof-shadow/v1"
PROOF_DIR = ".ci-reader-proofs"


class ProofRejected(ValueError):
    """The candidate must refuse narrowing; this is never a green CI result."""


def git(root: Path, *args: str) -> bytes:
    result = subprocess.run(["git", *args], cwd=root, capture_output=True, check=False)
    if result.returncode:
        raise ProofRejected(f"Git history/identity unavailable: {' '.join(args[:2])}")
    return result.stdout


def tree(root: Path, commit: str) -> dict[str, str]:
    """Return exact Git names and modes; Git tree bytes, not disk globs, own history."""
    entries = {}
    for raw in git(root, "ls-tree", "--full-tree", "-rz", commit).split(b"\0"):
        if not raw:
            continue
        metadata, path = raw.split(b"\t", 1)
        mode, kind, _ = metadata.decode("ascii").split()
        if kind != "blob":
            raise ProofRejected("unexpected non-blob Git tree leaf")
        entries[path.decode("utf-8", "strict")] = mode
    return entries


def index(root: Path) -> dict[str, str]:
    entries = {}
    for raw in git(root, "ls-files", "--stage", "-z").split(b"\0"):
        if not raw:
            continue
        metadata, path = raw.split(b"\t", 1)
        mode, _, stage = metadata.decode("ascii").split()
        if stage != "0":
            raise ProofRejected("unmerged index entry")
        entries[path.decode("utf-8", "strict")] = mode
    return entries


def canonical(path: str) -> str:
    if (not isinstance(path, str) or not path or "\\" in path or "\0" in path
            or any(part in ("", ".", "..") for part in path.split("/"))
            or path.startswith(".git/") or unicodedata.normalize("NFC", path) != path):
        raise ProofRejected(f"unsafe or noncanonical Git path: {path!r}")
    return path


def case_unique(paths: set[str]) -> None:
    identities = {}
    for path in paths:
        key = unicodedata.normalize("NFC", canonical(path)).casefold()
        if key in identities and identities[key] != path:
            raise ProofRejected(f"case/Unicode alias: {identities[key]} / {path}")
        identities[key] = path


def regular_file(root: Path, path: str, mode: str) -> bytes:
    if mode not in ("100644", "100755"):
        raise ProofRejected(f"indirect/nonregular Git object: {path}")
    target = root
    for component in canonical(path).split("/"):
        target = target / component
        if target.is_symlink():
            raise ProofRejected(f"indirect path: {path}")
    if not target.is_file():
        raise ProofRejected(f"missing tracked file: {path}")
    return target.read_bytes()


def digest(data: bytes) -> str:
    return hashlib.sha256(data.replace(b"\r\n", b"\n")).hexdigest()


def record_path(kind: str, path: str) -> str:
    if kind not in ("reader", "rust"):
        raise ProofRejected("unexpected proof kind")
    key = hashlib.sha256(canonical(path).encode("utf-8")).hexdigest()
    return f"{PROOF_DIR}/{kind}/{key}.json"


def strict_object(pairs):
    output = {}
    for key, value in pairs:
        if key in output:
            raise ProofRejected(f"duplicate JSON field: {key}")
        output[key] = value
    return output


def consumer_inventory(policy: dict) -> None:
    """Independently refuse removed/ambiguous output owners in experimental policy."""
    if policy.get("schema") != ci_inputs.SCHEMA:
        raise ProofRejected("invalid policy schema")
    readers = policy.get("reader_sets")
    consumers = policy.get("consumers")
    if not isinstance(readers, dict) or not isinstance(consumers, list) or not readers:
        raise ProofRejected("missing complete reader or consumer inventory")
    owned = set()
    owners = set()
    for consumer in consumers:
        if not isinstance(consumer, dict) or not isinstance(consumer.get("owner"), str):
            raise ProofRejected("invalid consumer owner")
        if consumer["owner"] in owners:
            raise ProofRejected("duplicate consumer identity")
        owners.add(consumer["owner"])
        if consumer.get("reader_set") not in readers:
            raise ProofRejected("missing reader set")
        outputs = consumer.get("outputs")
        if not isinstance(outputs, list) or not outputs:
            raise ProofRejected("missing consumer outputs")
        for output in outputs:
            if not isinstance(output, str) or output in owned:
                raise ProofRejected("duplicate or invalid consumer output")
            owned.add(output)


class ShadowProof:
    def __init__(self, root: Path, pinned_base: str, *, test_only_reviewed=None):
        self.root = root
        self.base = pinned_base
        # Only isolated tests may simulate an external reviewer. Production has
        # no trusted attestation source and must reject all changed-source proofs.
        self.test_only_reviewed = test_only_reviewed

    def _history(self) -> list[dict[str, str]]:
        if (len(self.base) != 40 or any(ch not in "0123456789abcdef" for ch in self.base)):
            raise ProofRejected("bad pinned Git baseline")
        if git(self.root, "rev-parse", "--is-shallow-repository").strip() != b"false":
            raise ProofRejected("shallow proof history")
        git(self.root, "cat-file", "-e", self.base + "^{commit}")
        git(self.root, "merge-base", "--is-ancestor", self.base, "HEAD")
        commits = git(self.root, "rev-list", "--reverse", "--ancestry-path",
                      self.base + "..HEAD").decode().splitlines()
        return [tree(self.root, commit) for commit in [self.base, *commits]]

    def _proofs(self, tracked: dict[str, str], history: list[dict[str, str]]):
        root = self.root / PROOF_DIR
        stored = {}
        if root.exists() or root.is_symlink():
            if root.is_symlink() or not root.is_dir():
                raise ProofRejected("indirect proof namespace")
            # Walk the actual disk, so ignored files and symlinked parent folders
            # cannot disappear behind git ls-files --exclude-standard.
            for path in root.rglob("*"):
                relative = path.relative_to(self.root).as_posix()
                if path.is_symlink():
                    raise ProofRejected(f"indirect proof file/parent: {relative}")
                if path.is_dir():
                    continue
                if relative not in tracked:
                    raise ProofRejected(f"untracked/ignored proof: {relative}")
                if tracked[relative] != "100644":
                    raise ProofRejected(f"nonregular/executable proof: {relative}")
                raw = regular_file(self.root, relative, tracked[relative])
                try:
                    value = json.loads(raw.decode("utf-8", "strict"), object_pairs_hook=strict_object)
                except (ValueError, UnicodeError) as error:
                    raise ProofRejected(f"malformed proof {relative}: {error}") from error
                if not isinstance(value, dict):
                    raise ProofRejected(f"malformed proof object: {relative}")
                kind, source, state = value.get("kind"), value.get("path"), value.get("state")
                if (not isinstance(kind, str) or not isinstance(source, str)
                        or relative != record_path(kind, source)):
                    raise ProofRejected(f"wrong proof identity: {relative}")
                required = {"schema", "base", "kind", "path", "state"}
                if kind == "reader" and state == "present":
                    required.add("sha256")
                if set(value) != required or value["schema"] != SCHEMA or value["base"] != self.base:
                    raise ProofRejected(f"stale/unknown proof fields: {relative}")
                if state not in ("present", "absent"):
                    raise ProofRejected(f"bad proof state: {relative}")
                if "sha256" in value and (not isinstance(value["sha256"], str)
                        or len(value["sha256"]) != 64
                        or any(ch not in "0123456789abcdef" for ch in value["sha256"])):
                    raise ProofRejected(f"bad proof digest: {relative}")
                stored[relative] = (value, raw)
        indexed = {path for path in tracked if path == PROOF_DIR or path.startswith(PROOF_DIR + "/")}
        if indexed != set(stored):
            raise ProofRejected("missing/indirect/invalid tracked proof")
        past = {path for snapshot in history for path in snapshot
                if path.startswith(PROOF_DIR + "/")}
        if past - stored.keys():
            raise ProofRejected("removed historical proof without retirement record")
        return stored, past

    def _require(self, proofs, kind, path, state, current_sha=None):
        name = record_path(kind, path)
        if name not in proofs:
            raise ProofRejected(f"missing {kind} {state} proof: {path}")
        proof, raw = proofs[name]
        if proof["state"] != state or (state == "present" and kind == "reader"
                                         and proof["sha256"] != current_sha):
            raise ProofRejected(f"replayed/tampered {kind} proof: {path}")
        # Test-only injection is *never* wired into CI. A checksum cannot
        # authenticate a reviewer or attest the absence of undeclared read edges.
        accepted = self.test_only_reviewed or {}
        if accepted.get(name) != hashlib.sha256(raw).hexdigest():
            raise ProofRejected(f"independent approval absent for {name}")
        return name

    def reconstruct(self) -> dict:
        history = self._history()
        baseline, current = history[0], index(self.root)
        case_unique(set().union(*[set(snapshot) for snapshot in history], set(current)))
        base_policy = json.loads(git(self.root, "show", self.base + ":tools/ci-inputs.json"),
                                 object_pairs_hook=strict_object)
        consumer_inventory(base_policy)
        policy = ci_inputs.load(self.root)
        consumer_inventory(policy)
        if policy != base_policy:
            raise ProofRejected("unreviewed complete policy/scope change")
        proofs, past_proofs = self._proofs(current, history)
        all_seen = {path for snap in history for path in snap} | set(current)
        case_unique(all_seen)
        selected_names = set()
        for reader_set in policy["reader_sets"].values():
            selected_names.update(path for path in all_seen
                                  if path != "tools/ci-inputs.json"
                                  and ci_inputs.matches(path, reader_set["patterns"]))
        rust_census = policy.get("rust_source_census")
        rust_names = ({path for path in all_seen if ci_inputs.matches(path, rust_census["patterns"])}
                      if rust_census else set())
        watched = selected_names | rust_names
        for snapshot in history:
            for path, mode in snapshot.items():
                if path in watched and mode not in ("100644", "100755"):
                    raise ProofRejected(f"historical indirect source: {path}")
                if path.startswith(PROOF_DIR + "/") and mode != "100644":
                    raise ProofRejected(f"historical indirect proof: {path}")
        extras = git(self.root, "ls-files", "--others", "--exclude-standard", "-z")
        extras += git(self.root, "ls-files", "--others", "--ignored", "--exclude-standard", "-z")
        for item in extras.split(b"\0"):
            if item and any(ci_inputs.matches(item.decode("utf-8", "strict"), group["patterns"])
                            for group in policy["reader_sets"].values()):
                raise ProofRejected(f"untracked or ignored reader: {item!r}")
            if item and rust_census and ci_inputs.matches(item.decode("utf-8", "strict"),
                                                           rust_census["patterns"]):
                raise ProofRejected(f"untracked/ignored Rust source: {item!r}")
        approved_reader_bytes = {}
        needed_records = set()
        for path in sorted(watched):
            original = baseline.get(path)
            mode = current.get(path)
            if mode:
                raw = regular_file(self.root, path, mode)
                if path in selected_names:
                    live_sha = digest(raw)
                    original_sha = (digest(git(self.root, "show", self.base + ":" + path))
                                    if original is not None else None)
                    name = record_path("reader", path)
                    if original_sha != live_sha or name in proofs or name in past_proofs:
                        needed_records.add(self._require(proofs, "reader", path, "present", live_sha))
                    approved_reader_bytes[path] = bytes.fromhex(live_sha)
                if path in rust_names:
                    name = record_path("rust", path)
                    if original is None or name in proofs or name in past_proofs:
                        needed_records.add(self._require(proofs, "rust", path, "present"))
            elif path in baseline or any(path in snap for snap in history):
                # A tracked-but-missing working-tree file is not an approved deletion.
                if path in current:
                    raise ProofRejected(f"missing tracked source: {path}")
                if path in selected_names:
                    needed_records.add(self._require(proofs, "reader", path, "absent"))
                if path in rust_names:
                    needed_records.add(self._require(proofs, "rust", path, "absent"))
        if set(proofs) != needed_records:
            raise ProofRejected(f"orphan/unexpected proof: {sorted(set(proofs) - needed_records)}")
        resolved = copy.deepcopy(policy)
        for name, reader_set in resolved["reader_sets"].items():
            names = sorted(p for p in approved_reader_bytes
                           if ci_inputs.matches(p, reader_set["patterns"]))
            if not names:
                raise ProofRejected(f"empty reviewed reader group: {name}")
            value = hashlib.sha256()
            for path in names:
                value.update(path.encode("utf-8") + b"\0")
                value.update(approved_reader_bytes[path])
            reader_set["sha256"] = value.hexdigest()
        if rust_census:
            names = sorted(p for p in rust_names if p in current)
            resolved["rust_source_census"]["membership_sha256"] = (
                ci_inputs.membership_fingerprint(names, rust_census["patterns"]))
        return resolved

    def route(self, changed, *, comparison_unknown=False, paths_only=False):
        contract = self.reconstruct()
        with mock.patch.object(ci_inputs, "load", return_value=contract):
            return ci_inputs.classify(self.root, changed, comparison_unknown=comparison_unknown,
                                      paths_only=paths_only)


def main() -> int:
    parser = argparse.ArgumentParser(description="Experimental GH-1275 shadow check; never a CI gate")
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--pinned-base", required=True,
                        help="Test anchor; NOT an authenticated baseline in production")
    parser.add_argument("--changed", action="append", default=[])
    parser.add_argument("--comparison-unknown", action="store_true")
    parser.add_argument("--paths-only", action="store_true")
    args = parser.parse_args()
    try:
        outputs = ShadowProof(args.root, args.pinned_base).route(
            args.changed, comparison_unknown=args.comparison_unknown, paths_only=args.paths_only)
    except (ProofRejected, ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"SHADOW-REFUSED: {error}", file=sys.stderr)
        return 1
    print(json.dumps({"shadow_only": True, "production_authority": False, "selection": outputs},
                     indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
