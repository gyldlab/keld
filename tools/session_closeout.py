"""Read-only closeout evidence validator; remote receipts remain human-verifiable links.

This binds an independently retained baseline to a final inventory. It cannot discover
unrecorded work, prove when a baseline was created, or authenticate remote ticket state.
Check source_head is declared metadata, not authentication of command execution.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
from urllib.parse import urlsplit


GIT_IDENTITY_ENV = ("GIT_DIR", "GIT_COMMON_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE",
                    "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES")


class Invalid(ValueError):
    """A receipt fails an observable closeout contract."""


def require(condition, message):
    if not condition:
        raise Invalid(message)


def fields(value, required, optional=()):
    require(isinstance(value, dict), "expected object")
    require(set(required) <= value.keys(), "missing fields: " + str(set(required) - value.keys()))
    require(value.keys() <= set(required) | set(optional), "unknown fields")


def meaningful(value, *, reject_marker_prefix=False):
    require(isinstance(value, str) and bool(value.strip()), "empty text")
    text = value.strip()
    require(text.lower() not in {"todo", "tbd", "none", "n/a", "placeholder", "..."},
            "placeholder text")
    require(not re.fullmatch(r"<[^>]+>", text), "placeholder text")
    if reject_marker_prefix:
        require(not re.match(r"(?:TODO|TBD|PLACEHOLDER)\b", text, re.IGNORECASE), "placeholder text")


def absolute(value):
    require(isinstance(value, str) and Path(value).is_absolute(), "path must be absolute")
    return Path(value)


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "duplicate JSON key: " + key)
        result[key] = value
    return result


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8-sig"), object_pairs_hook=unique_object)


def evidence(value, *, allow_empty=False):
    fields(value, {"path", "sha256"})
    path = absolute(value["path"])
    require(isinstance(value["sha256"], str) and
            re.fullmatch(r"[0-9a-f]{64}", value["sha256"]), "invalid evidence SHA256")
    require(path.is_file(), "evidence file missing: " + str(path))
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    require(digest.hexdigest() == value["sha256"], "evidence hash mismatch: " + str(path))
    require(allow_empty or path.stat().st_size > 0, "empty evidence file")
    return path


def evidence_list(value):
    require(isinstance(value, list) and value, "evidence list must be nonempty")
    for item in value:
        evidence(item)


def rows(value, empty=False):
    require(isinstance(value, list) and (empty or value), "inventory must be nonempty")
    ids = set()
    for row in value:
        require(isinstance(row, dict), "inventory row must be object")
        identifier = row.get("id")
        meaningful(identifier)
        require(identifier not in ids, "duplicate inventory ID: " + identifier)
        ids.add(identifier)
    return ids


def blocked(row):
    meaningful(row.get("owner"), reject_marker_prefix=True)
    meaningful(row.get("next_action"), reject_marker_prefix=True)


def registered_worktrees(common):
    result = subprocess.run(["git", "--git-dir", str(common), "worktree", "list", "--porcelain", "-z"],
                            check=True, capture_output=True, text=True, encoding="utf-8", timeout=30)
    return {os.path.normcase(os.path.abspath(entry[len("worktree "):]))
            for entry in result.stdout.split("\0") if entry.startswith("worktree ")}


def repository_context(receipt, baseline):
    """Return (proven common Git directory, checkout exists); no remote/provenance claim."""
    repo = absolute(receipt["repo"])
    has_common = "git_common_dir" in baseline
    require(has_common == ("source_ref" in baseline), "baseline requires common directory and source ref together")
    live = repo.is_dir()
    if live:
        result = subprocess.run(["git", "-C", str(repo), "rev-parse", "--path-format=absolute",
                                 "--git-common-dir", "--show-toplevel", "HEAD"],
                                check=True, capture_output=True, text=True, encoding="utf-8", timeout=30)
        lines = result.stdout.splitlines()
        require(len(lines) == 3 and Path(lines[1]).resolve() == repo.resolve(), "repository root mismatch")
        require(lines[2] == receipt["head"], "stale git HEAD")
        common = Path(lines[0]).resolve()
        if has_common:
            require(absolute(baseline["git_common_dir"]).resolve() == common, "baseline common directory mismatch")
    else:
        require(not os.path.lexists(repo) and has_common, "removed repository requires retained source metadata")
        common = absolute(baseline["git_common_dir"]).resolve()
    if has_common:
        ref = baseline["source_ref"]
        require(isinstance(ref, str) and ref.startswith("refs/heads/"), "source_ref must name a retained branch")
        subprocess.run(["git", "check-ref-format", ref], check=True, capture_output=True, text=True, encoding="utf-8", timeout=30)
        result = subprocess.run(["git", "--git-dir", str(common), "rev-parse", "--verify", ref],
                                check=True, capture_output=True, text=True, encoding="utf-8", timeout=30)
        require(result.stdout.strip() == receipt["head"], "retained source ref changed")
    if not live:
        require(any(isinstance(row, dict) and row.get("status") == "removed" and
                    absolute(row.get("path")).resolve() == repo.resolve() for row in receipt["resources"]),
                "removed repository needs exact removed resource receipt")
        require(os.path.normcase(os.path.abspath(repo)) not in registered_worktrees(common),
                "removed repository remains registered worktree")
    return common, live


def require_no_filters(attrs, paths):
    parts = attrs.split(b"\0")
    tracked = set(paths)
    require(parts[-1] == b"" and (len(parts)-1) % 3 == 0 and
            all(parts[i] in tracked and parts[i+1] != b"filter"
                for i in range(0, len(parts)-1, 3)),
            "External clean filter: cleanliness unobserved")


def checkout_dirty(repo, head, *, untracked, env=None):
    """Conservative, read-only cooperative Git observation, not an atomic lease.

    Git status alone trusts assume-unchanged and skip-worktree entries. Check
    ordinary index tags, physical index/checkout identity and stable Git
    observations before admitting clean state. Preserve Git text conversion
    semantics; unsupported external filters/submodules are not a clean proof.
    """
    repo = Path(repo)
    env = dict(os.environ if env is None else env)
    require(not any(env.get(key) for key in GIT_IDENTITY_ENV) and
            env.get("GIT_REPLACE_REF_BASE", "refs/replace/") == "refs/replace/",
            "Git identity override: cleanliness unobserved")
    env.update(GIT_OPTIONAL_LOCKS="0", GIT_NO_REPLACE_OBJECTS="1", GIT_NO_LAZY_FETCH="1")

    def git(*args, data=None):
        return subprocess.run(["git", "-C", str(repo), "-c", "core.fsmonitor=false",
                               "-c", "core.untrackedCache=false", "-c", "core.ignoreStat=false",
                               "-c", "core.checkStat=default", "-c", "core.trustctime=true", *args],
                              input=data, capture_output=True, check=True, timeout=30, env=env).stdout

    def identity(path, regular=False):
        info = path.lstat()
        require(not stat.S_ISLNK(info.st_mode) and
                not getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT and
                (stat.S_ISREG(info.st_mode) and info.st_nlink == 1 if regular else stat.S_ISDIR(info.st_mode)),
                "Checkout/index physical identity unsupported")
        return (info.st_dev, info.st_ino, info.st_size, info.st_mtime_ns) if regular else (info.st_dev, info.st_ino)

    def snapshot():
        lines = git("rev-parse", "--path-format=absolute", "--show-toplevel",
                    "--absolute-git-dir", "--git-common-dir", "--git-path", "index", "HEAD").decode("utf-8").splitlines()
        require(len(lines) == 5 and Path(lines[0]).resolve() == repo.resolve() and lines[4] == head,
                "Checkout HEAD or root changed: cleanliness unobserved")
        root, gitdir, common, index = map(Path, lines[:4])
        roots = tuple(identity(path) for path in (root, gitdir, common))
        shared = git("rev-parse", "--path-format=absolute", "--shared-index-path").strip()
        # With the split-index preference enabled, Git can report a null
        # object ID for an ordinary full index. No shared file may be required.
        null_shared = gitdir / ("sharedindex." + "0" * len(head))
        no_shared_dependency = not shared or (
            Path(os.fsdecode(shared)) == null_shared and not os.path.lexists(null_shared))
        require(index.parent.resolve() == gitdir.resolve() and index.name == "index" and
                not os.path.lexists(index.with_name("index.lock")) and no_shared_dependency,
                "Ambiguous or locked Git index: cleanliness unobserved")
        # An empty-tree repository may legitimately have no index.
        index_state = None
        if os.path.lexists(index):
            index_state = identity(index, regular=True)
            digest = hashlib.sha256()
            with index.open("rb") as stream:
                opened = os.fstat(stream.fileno())
                require((opened.st_dev, opened.st_ino) == index_state[:2], "Git index changed while opening")
                for block in iter(lambda: stream.read(1024 * 1024), b""):
                    digest.update(block)
            require(identity(index, regular=True) == index_state, "Git index changed while reading")
            index_state = (*index_state, digest.hexdigest())
        flags = git("ls-files", "-v", "-z")
        require(all(row.startswith(b"H ") for row in flags.split(b"\0") if row),
                "Nonordinary Git index flags: cleanliness unobserved; preserve the checkout")
        stages = git("ls-files", "--stage", "-z")
        paths = []
        for row in stages.split(b"\0"):
            if not row:
                continue
            header, sep, path = row.partition(b"\t")
            fields = header.split()
            require(sep and path and len(fields) == 3 and fields[0] != b"160000" and fields[2] == b"0",
                    "Submodule or unmerged index: cleanliness unobserved")
            paths.append(path)
        require(index_state is not None or not stages, "Missing populated Git index")
        # --all emits even literal filter=unset/unspecified and -filter,
        # which are indistinguishable from special values in a named query.
        # Conservatively refuse any filter attribute; unused global drivers
        # (such as Git LFS on CI images) do not execute and need not be removed.
        attrs = git("check-attr", "--all", "-z", "--stdin",
                    data=b"\0".join(paths) + (b"\0" if paths else b""))
        require_no_filters(attrs, paths)
        require(not git("replace", "--list"), "Git replacement refs: cleanliness unobserved")
        return lines, roots, index_state, flags, stages, attrs

    def status():
        return git("status", "--porcelain", "-z", "--untracked-files=" + ("all" if untracked else "no"),
                   "--ignore-submodules=none")

    first = snapshot()
    observed = status()
    require(snapshot() == first and status() == observed and snapshot() == first,
            "Checkout/index changed during clean observation; preserve it")
    return bool(observed)


def check(receipt_path, *, expected_bytes=None, planned_removals=()):
    """Validate evidence, optionally admitting exact pending cleanup removals.

    The default (including the CLI) always requires completed removals. The
    cleanup caller may preflight only paths in its validated deletion inventory.
    """
    raw = Path(receipt_path).read_bytes()
    require(expected_bytes is None or raw == expected_bytes, "Receipt changed during validation")
    receipt = json.loads(raw.decode("utf-8-sig"), object_pairs_hook=unique_object)
    pending = [(os.path.abspath(path), device, inode, directory)
               for path, device, inode, directory in planned_removals]

    def pending_removal(path):
        spelling = os.path.abspath(path)
        for planned, device, inode, directory in pending:
            alternate = spelling != planned
            if alternate and spelling.casefold() != planned.casefold():
                continue
            # A case variant must name the same inventoried entry, not a
            # distinct entry on a case-sensitive volume. For files, a single
            # link is required when accepting a variant spelling.
            for part in (path, *path.parents):
                info = part.lstat()
                if stat.S_ISLNK(info.st_mode) or getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT:
                    return False
            info = path.lstat()
            if ((info.st_dev, info.st_ino) == (device, inode) and
                    (stat.S_ISDIR(info.st_mode) and not os.path.ismount(path)
                     if directory else stat.S_ISREG(info.st_mode) and
                     (not alternate or info.st_nlink == 1))):
                return True
        return False
    fields(receipt, {"schema", "session_id", "repo", "head", "baseline", "objectives",
                     "findings", "findings_review", "resources", "checks", "outcome"},
           {"turn_id", "preserved_untracked"})
    require(receipt["schema"] == "keld.session-closeout/v1", "unsupported receipt schema")
    meaningful(receipt["session_id"])
    if "turn_id" in receipt:
        require(isinstance(receipt["turn_id"], str) and
                re.fullmatch(r"[A-Za-z0-9_-]{1,128}", receipt["turn_id"]), "invalid turn_id")
    repo = absolute(receipt["repo"])
    require(isinstance(receipt["head"], str) and
            re.fullmatch(r"[0-9a-f]{40}", receipt["head"]), "invalid git HEAD")
    baseline = read_json(evidence(receipt["baseline"]))
    fields(baseline, {"schema", "session_id", "repo", "objectives", "findings", "resources", "checks", "untracked"},
           {"git_common_dir", "source_ref"})
    require(baseline["schema"] == "keld.session-baseline/v1", "unsupported baseline schema")
    require(baseline["session_id"] == receipt["session_id"], "baseline session mismatch")
    require(absolute(baseline["repo"]).resolve() == repo.resolve(), "baseline repository mismatch")
    common, live = repository_context(receipt, baseline)
    for section in ("objectives", "findings", "resources"):
        current = rows(receipt[section], empty=section != "objectives")
        original = baseline[section]
        original_ids = rows(original, empty=section != "objectives")
        require(original_ids <= current, "dropped baseline " + section)
        current_rows = {row["id"]: row for row in receipt[section]}
        binding = "path" if section == "resources" else "summary"
        for row in original:
            fields(row, {"id", binding})
            meaningful(row[binding])
            expected = row[binding]
            actual = current_rows[row["id"]].get(binding)
            if binding == "path":
                expected = os.path.normcase(os.path.abspath(absolute(expected)))
                actual = os.path.normcase(os.path.abspath(absolute(actual)))
            require(expected == actual, "changed baseline " + section + " " + binding)

    required_checks = baseline["checks"]
    require(isinstance(required_checks, list) and required_checks, "baseline checks must be nonempty")
    for name in required_checks:
        meaningful(name)
    require(len(set(required_checks)) == len(required_checks), "duplicate baseline check")
    untracked = baseline["untracked"]
    require(isinstance(untracked, list), "baseline untracked must be a list")
    untracked_files = {}
    for item in untracked:
        fields(item, {"path", "sha256"})
        path = item["path"]
        require(isinstance(path, str) and path and not Path(path).is_absolute() and
                not re.match(r"^[A-Za-z]:|^[\\/]", path) and
                all(part not in {"", ".", ".."} for part in re.split(r"[\\/]", path)),
                "invalid baseline untracked path")
        require(isinstance(item["sha256"], str) and re.fullmatch(r"[0-9a-f]{64}", item["sha256"]),
                "invalid untracked SHA256")
        require(path not in untracked_files, "duplicate baseline untracked path")
        untracked_files[path] = item["sha256"]
    preserved = receipt.get("preserved_untracked", [])
    require(isinstance(preserved, list), "preserved_untracked must be a list")
    preserved_paths = set()
    for item in preserved:
        fields(item, {"path", "evidence"})
        path = item["path"]
        require(isinstance(path, str) and path in untracked_files, "unknown preserved untracked path")
        require(path not in preserved_paths, "duplicate preserved untracked path")
        preserved_paths.add(path)
        fields(item["evidence"], {"path", "sha256"})
        external = absolute(item["evidence"]["path"]).resolve()
        require(not external.is_relative_to(repo.resolve()), "preserved copy must be outside task checkout")
        require(item["evidence"]["sha256"] == untracked_files[path], "preserved untracked digest mismatch")
        evidence(item["evidence"], allow_empty=True)
    if not live:
        require(preserved_paths == untracked_files.keys(), "preserved untracked coverage mismatch")

    unresolved = False
    for row in receipt["objectives"]:
        fields(row, {"id", "summary", "status", "evidence"}, {"owner", "next_action"})
        meaningful(row["summary"])
        require(row["status"] in {"complete", "blocked", "deferred"}, "invalid objective status")
        evidence_list(row["evidence"])
        if row["status"] != "complete":
            blocked(row)
            unresolved = True

    evidence_list(receipt["findings_review"])
    for row in receipt["findings"]:
        fields(row, {"id", "summary", "status", "evidence"},
               {"issue", "remote_receipt", "owner", "next_action"})
        meaningful(row["summary"])
        require(row["status"] in {"tracked", "implemented", "refuted", "blocked"}, "invalid finding status")
        evidence_list(row["evidence"])
        if row["status"] in {"tracked", "implemented"}:
            blocked(row)
            issue = row.get("issue")
            require(isinstance(issue, str) and re.fullmatch(r"(?:KEL|GH)-[1-9][0-9]*", issue),
                    "tracked finding requires KEL issue or, for a GitHub tracker issue, GH issue")
            url = row.get("remote_receipt")
            require(isinstance(url, str), "tracked finding requires remote receipt URL")
            parsed = urlsplit(url)
            plain = parsed.scheme == "https" and parsed.username is None and parsed.password is None
            if issue.startswith("KEL-"):
                require(plain and parsed.hostname == "linear.app" and
                        re.search(r"/issue/" + re.escape(issue) + r"(?:/|$)", parsed.path),
                        "remote receipt must link the matching Linear issue")
            else:
                require(plain and parsed.hostname == "github.com" and parsed.port is None and
                        re.fullmatch(r"/gyldlab/keld/issues/" + issue[3:] + r"/?", parsed.path),
                        "remote receipt must link the matching GitHub issue")
        elif row["status"] == "blocked":
            blocked(row)
            unresolved = True

    registered = registered_worktrees(common)
    paths = set()
    for row in receipt["resources"]:
        fields(row, {"id", "path", "status", "reason"}, {"owner", "next_action"})
        path = absolute(row["path"])
        key = os.path.normcase(os.path.abspath(path))
        require(key not in paths, "duplicate resource path")
        paths.add(key)
        meaningful(row["reason"])
        require(row["status"] in {"removed", "retained", "blocked"}, "invalid resource status")
        if row["status"] == "removed":
            require(not os.path.lexists(path) or pending_removal(path), "removed resource still exists: " + str(path))
            require(key not in registered, "removed resource remains registered worktree: " + str(path))
        elif row["status"] == "retained":
            require(os.path.lexists(path), "retained resource missing: " + str(path))
        else:
            blocked(row)
            unresolved = True

    checks = receipt["checks"]
    require(isinstance(checks, list) and checks, "checks must be nonempty")
    names = set()
    for row in checks:
        fields(row, {"name", "status", "evidence", "source_head"}, {"owner", "next_action"})
        meaningful(row["name"])
        require(row["name"] not in names, "duplicate check name")
        names.add(row["name"])
        require(row["status"] in {"passed", "failed", "not-run"}, "invalid check status")
        require(isinstance(row["source_head"], str) and
                re.fullmatch(r"[0-9a-f]{40}", row["source_head"]), "invalid check source_head")
        if row["status"] == "passed":
            require(row["source_head"] == receipt["head"], "stale check source_head")
        evidence_list(row["evidence"])
        if row["status"] != "passed":
            blocked(row)
            unresolved = True
    require(receipt["outcome"] in {"complete", "handoff"}, "invalid outcome")
    require(set(required_checks) <= names, "dropped baseline checks")
    current_untracked = set()
    if live:
        census = subprocess.run(["git", "-C", str(repo), "ls-files", "--others", "--exclude-standard", "-z"],
                                check=True, capture_output=True, text=True, encoding="utf-8", timeout=30)
        current_untracked = set(census.stdout.rstrip("\0").split("\0")) - {""}
    new_untracked = current_untracked - untracked_files.keys()
    require(receipt["outcome"] != "complete" or not new_untracked,
            "unexplained untracked files: " + repr(sorted(new_untracked)))
    if live and receipt["outcome"] == "complete":
        require(current_untracked == untracked_files.keys(), "untracked inventory changed")
        for relative, expected in untracked_files.items():
            path = repo / relative
            for component in (path, *path.parents):
                if component == repo:
                    break
                info = component.lstat()
                require(not stat.S_ISLNK(info.st_mode) and
                        not getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT,
                        "unsupported untracked reparse/symlink; record handoff")
            require(stat.S_ISREG(path.lstat().st_mode), "unsupported untracked resource; record handoff")
            digest = hashlib.sha256()
            with path.open("rb") as source:
                for chunk in iter(lambda: source.read(1024 * 1024), b""):
                    digest.update(chunk)
            require(digest.hexdigest() == expected, "untracked file hash mismatch: " + relative)
    dirty = False
    if live:
        try:
            dirty = checkout_dirty(repo, receipt["head"], untracked=False)
        except (Invalid, OSError, subprocess.SubprocessError):
            if receipt["outcome"] == "complete":
                raise
            # Unknown cleanliness is not a clean observation. Only a
            # truthful non-completion handoff may carry this blocker; release
            # still requires complete evidence and a separate clean check.
            dirty = None
    unfinished = (any(row["status"] != "complete" for row in receipt["objectives"]) or
                  any(row["status"] != "passed" for row in checks))
    if dirty is True:
        require(receipt["outcome"] == "handoff" and unfinished,
            "dirty tracked files require handoff with unresolved objective or check")
    elif dirty is None:
        require(receipt["outcome"] == "handoff" and
                (unfinished or any(row["status"] == "blocked" for row in receipt["findings"])),
                "Unobservable tracked state requires explicit blocked handoff; verify cleanliness before completion")
    require(receipt["outcome"] != "complete" or not unresolved,
            "complete outcome contains unresolved work; record handoff")
    require(receipt["outcome"] != "handoff" or unresolved, "handoff requires explicit unresolved work")
    return receipt["outcome"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["check"])
    parser.add_argument("receipt", type=Path)
    args = parser.parse_args()
    try:
        outcome = check(args.receipt)
    except (ValueError, OSError, subprocess.SubprocessError, TypeError, KeyError) as error:
        print("closeout rejected: " + str(error), file=sys.stderr)
        return 1
    print("closeout evidence valid: " + outcome + "; remote state and inventory completeness not authenticated")
    return 0


if __name__ == "__main__":
    sys.exit(main())
