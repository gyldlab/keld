"""Keld local workspace allocation and command execution (Python stdlib only).

Git owns checkout identity. This tool coordinates cooperative local agents; it is
not an OS sandbox and only deletes a validated released session's scratch directory.
"""
import argparse
from contextlib import contextmanager
from dataclasses import dataclass
import getpass
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import stat
import subprocess
import sys
import tempfile
import threading
import time
import uuid

import session_closeout

DIRECTORY = ".keld-work"
SCHEMA = "keld.workspace-task/v1"
MIB = 1024 * 1024
MAX_RECORD = 64 * 1024
MAX_CLEANUP_ERROR_NAME = 128
GIT_ENV = session_closeout.GIT_IDENTITY_ENV


class WorkspaceError(ValueError):
    """A refused local operation with an actionable diagnostic."""


def require(condition, message):
    if not condition:
        raise WorkspaceError(message)


def same(left, right):
    return os.path.normcase(os.path.abspath(left)) == os.path.normcase(os.path.abspath(right))


def safe_path(path):
    """Reject links/reparse ancestors before cooperative filesystem operations."""
    path = Path(os.path.abspath(path))
    for part in (path, *path.parents):
        if not os.path.lexists(part):
            continue
        info = part.lstat()
        require(not stat.S_ISLNK(info.st_mode) and
                not getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT,
                f"Link/reparse path refused: {part}. Use a real directory; preserve its target.")
    return path


def component(value, label, maximum=128):
    require(isinstance(value, str) and len(value) <= maximum and
            re.fullmatch(r"[A-Za-z0-9_-]+", value), f"Invalid {label}. Use one ASCII name component.")
    require(value.upper() not in {"CON", "PRN", "AUX", "NUL", *(f"COM{i}" for i in range(1, 10)),
                                 *(f"LPT{i}" for i in range(1, 10))},
            f"Reserved {label}: {value}. Choose a portable name.")
    return value


def task_name(value):
    component(value, "task", 64)
    require(re.fullmatch(r"(?:kel|gh)-[1-9][0-9]*-[a-z0-9]+(?:-[a-z0-9]+)*", value),
            "Invalid task. Use kel-<n>-<slug> or, for a GitHub tracker issue, gh-<n>-<slug>: positive number, lowercase-kebab slug.")
    return value


def git(cwd, *args, check=True, env=None, data=None):
    result = subprocess.run(["git", "-C", str(cwd), *args], input=data, capture_output=True, timeout=30, env=env)
    if check and result.returncode:
        raise WorkspaceError("Git " + args[0] + " failed. Inspect repository state before retrying: " +
                             result.stderr.decode("utf-8", errors="replace").strip())
    return result


def git_text(cwd, *args, env=None):
    return git(cwd, *args, env=env).stdout.decode("utf-8").strip()


def worktrees(cwd, *, env=None):
    records = []
    record = {}
    for raw in git(cwd, "worktree", "list", "--porcelain", "-z", env=env).stdout.split(b"\0"):
        if not raw:
            if record:
                records.append(record)
                record = {}
            continue
        key, _, value = raw.decode("utf-8").partition(" ")
        record[key] = value
    if record:
        records.append(record)
    return records


@dataclass(frozen=True)
class Context:
    checkout: Path
    primary: Path
    common: Path

    @property
    def root(self):
        return self.primary / DIRECTORY


def admit_workspace_paths(ctx, session=None, task=None):
    """Refuse unqualified Windows runtimes/paths before operation-side writes."""
    if os.name != "nt":
        return
    # CVE-2024-4030: these os.mkdir(0o700) backports give mkdtemp a private
    # creation-time DACL. Other implementations/prereleases are not qualified.
    release = sys.version_info
    minimum = {(3, 9): 20, (3, 10): 15, (3, 11): 10, (3, 12): 4}.get(release[:2])
    patched = release[0] == 3 and (release[1] >= 13 or (minimum is not None and release[2] >= minimum))
    require(platform.python_implementation() == "CPython" and release[3] == "final" and patched,
            "Windows managed workspace requires final CPython with private directory creation: "
            "3.9.20+, 3.10.15+, 3.11.10+, 3.12.4+, or 3.13+ within Python 3. "
            "Run this command with a supported final CPython; preserve existing sessions and evidence.")
    # Deliberately use one conservative cell even on long-path-enabled hosts.
    # MAX_PATH includes NUL; directory creation also reserves an 8.3 filename.
    # https://learn.microsoft.com/windows/win32/fileio/maximum-file-path-limitation
    directories = [ctx.root / "tmp" / "00000000"]
    records = []
    files = [ctx.root / "reference.lock"]
    if task is not None:
        target = ctx.root / "worktrees" / task_name(task)
        directories.append(target)
        records.append(target.with_suffix(".json"))
        files.append(target.with_suffix(".lock"))
    if session is not None:
        session = component(session, "session")
        root = ctx.root / "sessions" / session
        files.append(ctx.root / "worktrees" / ("session-" + session.casefold() + ".lock"))
        records.append(root / "scratch-owners" / "00000000.json")
        # clean- plus UUID is longer than run- plus UUID. Reserve its result,
        # both captured streams, and write_record's same-directory replacement.
        evidence = root / "evidence" / ("clean-" + "0" * 32)
        records.append(evidence / "result.json")
        files.extend(evidence / (stream + ".log") for stream in ("stdout", "stderr"))
    files.extend(records)
    files.extend(path.parent / "record-00000000.tmp" for path in records)
    directories.extend(path.parent for path in files)
    for paths, maximum, kind in [(directories, 247, "directory"), (files, 259, "file")]:
        for path in paths:
            absolute = os.path.abspath(path)
            units = len(absolute.encode("utf-16-le")) // 2
            require(units <= maximum,
                    f"Windows managed path exceeds the supported {kind} limit ({units} > {maximum} UTF-16 units): "
                    f"{absolute}. Use a shorter real primary checkout path; preserve the existing session identity and evidence.")


def context(cwd=None):
    require(not any(os.environ.get(key) for key in GIT_ENV),
            "Git directory overrides are set. Unset GIT_DIR/WORK_TREE/COMMON_DIR/INDEX_FILE/OBJECT_DIRECTORY/ALTERNATE_OBJECT_DIRECTORIES for workspace commands.")
    launch = safe_path(cwd or Path.cwd())
    checkout = safe_path(git_text(launch, "rev-parse", "--show-toplevel"))
    common = safe_path(git_text(checkout, "rev-parse", "--path-format=absolute", "--git-common-dir"))
    records = worktrees(checkout)
    require(records and "bare" not in records[0] and "worktree" in records[0],
            "A normal primary checkout is required. Bare repositories are unsupported.")
    primary = safe_path(records[0]["worktree"])
    require(primary.is_dir() and (primary / ".git").is_dir() and same(common, primary / ".git"),
            "Primary checkout identity is missing or uses a separate Git directory. Restore a normal primary checkout.")
    require(same(git_text(primary, "rev-parse", "--show-toplevel"), primary) and
            same(git_text(primary, "rev-parse", "--path-format=absolute", "--git-common-dir"), common),
            "Primary/common Git identity mismatch. Repair the worktree registration first.")
    result = Context(checkout, primary, common)
    safe_path(result.root)
    check_namespace(result)
    return result


def check_namespace(ctx):
    require(same(ctx.checkout, ctx.primary) or not os.path.lexists(ctx.checkout / DIRECTORY),
            "Linked checkout has a nested .keld-work. Preserve it and reconcile into the primary workspace.")


def check_index(ctx, *, env=None):
    check_namespace(ctx)
    for checkout in {ctx.primary, ctx.checkout}:
        tracked = git(checkout, "ls-files", "-z", "--", DIRECTORY, env=env).stdout
        require(not tracked, "Managed workspace content is tracked. Unstage/untrack .keld-work without deleting local data.")
    ignored = git(ctx.primary, "check-ignore", "--quiet", "--no-index", "--", DIRECTORY + "/probe", check=False, env=env)
    require(ignored.returncode == 0, "Primary .keld-work is not ignored. Add /.keld-work/ to the primary ignore rules before allocation.")


def mkdir(path):
    safe_path(path)
    path.mkdir(parents=True, exist_ok=True)
    safe_path(path)


def read_record(path):
    safe_path(path)
    info = path.stat()
    require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and info.st_size <= MAX_RECORD,
            f"Invalid or oversized workspace record: {path}. Preserve it for inspection.")
    def pairs(items):
        obj = {}
        for key, value in items:
            require(key not in obj, "Duplicate workspace record key. Restore the original record.")
            obj[key] = value
        return obj
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=pairs)


def write_record(path, value, *, exclusive=False):
    mkdir(path.parent)
    safe_path(path)
    if exclusive:
        with path.open("x", encoding="utf-8") as stream:
            json.dump(value, stream, indent=2)
            stream.flush()
            os.fsync(stream.fileno())
        return
    if path.exists():
        read_record(path)
    fd, temp = tempfile.mkstemp(prefix="record-", suffix=".tmp", dir=path.parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as stream:
            json.dump(value, stream, indent=2)
            stream.flush()
            os.fsync(stream.fileno())
        safe_path(path)
        os.replace(temp, path)
    finally:
        if os.path.lexists(temp):
            os.unlink(temp)


def allocate_scratch(ctx, session, run_id):
    """Allocate private, short physical scratch; retain its session ownership."""
    session = component(session, "session")
    admit_workspace_paths(ctx, session)
    parent = safe_path(ctx.root / "tmp")
    mkdir(parent)
    # mkdtemp supplies exclusive creation and owner-only mode. Full session and
    # run names belong in metadata, not every inherited Unix socket pathname.
    scratch = safe_path(tempfile.mkdtemp(prefix="", dir=parent))
    info = scratch.stat()
    record = dict(schema="keld.workspace-scratch/v1", session=session,
                  token=scratch.name, run=run_id, device=info.st_dev, inode=info.st_ino)
    write_record(ctx.root / "sessions" / session / "scratch-owners" / (scratch.name + ".json"),
                 record, exclusive=True)
    return scratch


def session_scratch(ctx, session):
    """Resolve only this session's recorded identities plus its legacy scratch."""
    session = component(session, "session")
    root = safe_path(ctx.root / "sessions" / session)
    targets = []
    legacy = safe_path(root / "scratch")
    if legacy.exists():
        targets.append(legacy)
    owners = safe_path(root / "scratch-owners")
    if owners.exists():
        for file in sorted(owners.iterdir()):
            value = read_record(file)
            require(set(value) == {"schema", "session", "token", "run", "device", "inode"} and
                    value["schema"] == "keld.workspace-scratch/v1" and value["session"] == session and
                    isinstance(value["token"], str) and re.fullmatch(r"[a-z0-9_]{8}", value["token"]) and
                    file.name == value["token"] + ".json" and
                    isinstance(value["run"], str) and
                    re.fullmatch(r"(?:run|reference)-[0-9a-f]{32}", value["run"]) and
                    type(value["device"]) is int and type(value["inode"]) is int,
                    f"Invalid scratch ownership record: {file}. Preserve it for inspection.")
            target = safe_path(ctx.root / "tmp" / value["token"])
            if not target.exists():
                # Previously removed targets remain recorded; never adopt an
                # unregistered directory or infer a replacement's ownership.
                continue
            info = target.stat()
            require(stat.S_ISDIR(info.st_mode) and
                    (info.st_dev, info.st_ino) == (value["device"], value["inode"]),
                    f"Scratch identity changed: {target}. Preserve the replacement for inspection.")
            targets.append(target)
    return targets


def owner():
    return getpass.getuser() + "@" + platform.node()


@contextmanager
def operation_lock(path):
    mkdir(path.parent)
    safe_path(path)
    try:
        stream = path.open("x", encoding="utf-8")
    except FileExistsError as error:
        raise WorkspaceError(f"Task operation lock exists: {path}. Wait for its owner; do not remove an unverified stale lock.") from error
    identity = path.stat()
    try:
        stream.write(str(os.getpid()))
        stream.flush()
        yield
    finally:
        stream.close()
        safe_path(path)
        current = path.stat()
        require((identity.st_dev, identity.st_ino) == (current.st_dev, current.st_ino),
                "Task lock identity changed. Preserve it and inspect concurrent writers.")
        path.unlink()


@contextmanager
def task_lock(ctx, name):
    path = ctx.root / "worktrees" / (task_name(name) + ".lock")
    with operation_lock(path):
        reference = safe_path(ctx.root / "reference.lock")
        require(not os.path.lexists(reference), "Reference operation is active. Wait for its owner before starting or running a task.")
        yield


@contextmanager
def session_lock(ctx, session):
    """Serialize admission of new session work with cleanup of its scratch."""
    # Keep this lock in the existing reference-operation lock census. The
    # prefix cannot collide with a task name (kel-/gh-). Do not create a
    # sessions directory merely to start a task.
    # Case variants may share a scratch root even when the lock directory has
    # different filesystem case rules. Serialize only this spelling group;
    # ownership records and physically distinct session roots stay separate.
    path = ctx.root / "worktrees" / ("session-" + component(session, "session").casefold() + ".lock")
    with operation_lock(path):
        yield


def task_record(ctx, name):
    """Read the original metadata; this alone never validates a checkout."""
    name = task_name(name)
    record = read_record(ctx.root / "worktrees" / (name + ".json"))
    fields = {"schema", "task", "issue", "branch", "base", "path", "common_dir", "owner", "sessions", "state"}
    released_fields = fields | {"receipt"}
    require(isinstance(record, dict) and set(record) in {frozenset(fields), frozenset(released_fields)} and record["schema"] == SCHEMA,
            "Unknown task record schema. Preserve it and use the matching tool version.")
    require(record["task"] == name and record["path"] == "worktrees/" + name and
            record["issue"] == "-".join(name.split("-")[:2]).upper() and
            record["branch"] == "agent/" + name and same(record["common_dir"], ctx.common) and
            isinstance(record["base"], str) and re.fullmatch(r"[0-9a-f]{40}", record["base"]) and
            record["state"] in {"active", "released"} and isinstance(record["sessions"], list) and record["sessions"],
            "Task identity mismatch. Restore its original ownership record; do not adopt foreign work.")
    require(record["state"] != "released" or
            (set(record) == released_fields and isinstance(record["receipt"], str) and Path(record["receipt"]).is_absolute()),
            "Released task has no valid closeout receipt. Preserve it and reconcile the release record.")
    for identifier in record["sessions"]:
        component(identifier, "session")
    return record, safe_path(ctx.root / record["path"])


def require_task_owner(record, session, *, active=True):
    component(session, "session")
    require((not active or record["state"] == "active") and record["owner"] == owner() and session in record["sessions"],
            "Task belongs to another session or is released. Use the owning session; reconcile the tracker claim before transfer.")


def validate_task_checkout(ctx, name, record, path, *, env=None):
    """Validate the existing Git checkout before or after record publication."""
    matches = [item for item in worktrees(ctx.primary, env=env) if same(item.get("worktree", ""), path)]
    require(len(matches) == 1 and matches[0].get("branch") == "refs/heads/" + record["branch"] and
            "locked" not in matches[0] and "prunable" not in matches[0],
            f"Task worktree registration/branch is missing, locked or changed for {name}. "
            "Preserve its original record and reconcile its owning session before continuing.")
    require(path.is_dir() and same(git_text(path, "rev-parse", "--show-toplevel", env=env), path) and
            same(git_text(path, "rev-parse", "--path-format=absolute", "--git-common-dir", env=env), ctx.common),
            "Task checkout resolves to a foreign repository. Preserve it and inspect registration.")
    check_index(Context(path, ctx.primary, ctx.common), env=env)


def load_task(ctx, name, session=None, *, active=True, env=None):
    record, path = task_record(ctx, name)
    validate_task_checkout(ctx, name, record, path, env=env)
    if session is not None:
        require_task_owner(record, session, active=active)
    return record, path


def recovery_symlink_options(path, env, has_symlinks):
    # POSIX recovery requires the tracked type, regardless of the user's Git
    # preference. On Windows retain native checkout support; if Git cannot
    # represent symlinks there, refuse instead of accepting regular substitutes.
    if os.name != "nt":
        return ("-c", "core.symlinks=true")
    if has_symlinks:
        setting = git(path, "config", "--type=bool", "--default", "true", "--get", "core.symlinks", check=False, env=env)
        require(setting.returncode == 0 and setting.stdout.strip() == b"true",
                "Recovery cannot preserve tracked symlinks with this Windows Git configuration. "
                "Preserve the original task and reconcile symlink support with its owner.")
    return ()


def recovery_checkout_clean(path, env):
    # -v marks assume-unchanged with lowercase tags; S marks skip-worktree.
    # Refuse an unverifiable index without refreshing or changing it.
    entries = git(path, "ls-files", "-v", "--stage", "-z", env=env).stdout.split(b"\0")
    tags = (entry[:1] for entry in entries)
    require(not any(tag == b"S" or tag.islower() for tag in tags),
            "Cannot verify checkout cleanliness: its index uses assume-unchanged or skip-worktree. "
            "Preserve it and reconcile its index with the owning session.")
    # Compare the real index with HEAD, then read the working files through a
    # private index with no cached stat data. Never refresh the owner's index.
    staged = git(path, "diff-index", "--cached", "--quiet", "--no-ext-diff", "HEAD", "--", check=False, env=env)
    require(staged.returncode in (0, 1), "Cannot verify the staged checkout. Preserve it for manual inspection.")
    if staged.returncode == 1:
        return False
    options = ("-c", "core.trustctime=true", "-c", "core.checkStat=default",
               "-c", "core.fsmonitor=false", "-c", "core.untrackedCache=false", "-c", "core.ignoreStat=false",
               "-c", "core.filemode=" + ("false" if os.name == "nt" else "true"),
               "-c", "core.splitIndex=false", "-c", "core.sparseCheckout=false", "-c", "core.hooksPath=" + os.devnull,
               *recovery_symlink_options(path, env, any(entry[2:].startswith(b"120000 ") for entry in entries)))
    with tempfile.TemporaryDirectory(prefix="keld-recovery-index-") as private:
        observed = dict(env, GIT_INDEX_FILE=str(Path(private) / "index"), GIT_OPTIONAL_LOCKS="0")
        git(path, *options, "read-tree", "HEAD", env=observed)
        if git(path, *options, "status", "--porcelain", "-z", "--untracked-files=normal",
               "--ignore-submodules=none", env=observed).stdout:
            return False
    for entry in entries:
        if not entry[2:].startswith(b"160000 "):
            continue
        _, name = entry.split(b"\t", 1)
        child = safe_path(path / os.fsdecode(name))
        if not os.path.lexists(child / ".git"):
            # Git leaves uninitialized submodules empty. Do not call a nonempty
            # directory a clean child without an index that can be checked.
            if child.exists() and (not child.is_dir() or any(child.iterdir())):
                return False
            continue
        safe_path(child / ".git")
        actual_root = os.fsdecode(git(child, "rev-parse", "--show-toplevel", env=env).stdout.rstrip(b"\r\n"))
        if not same(actual_root, child) or not recovery_checkout_clean(child, env):
            return False
    return True


def recover(ctx, name, session, expected_head, record_sha256, apply=False):
    """Restore an absent original checkout without changing its record or branch.

    This is an explicit cooperative owner operation, not a release or takeover.
    A partial Git operation is retained for inspection; never prune or force-add.
    """
    name = task_name(name)
    session = component(session, "session")
    require(re.fullmatch(r"[0-9a-f]{40}", expected_head), "Recovery requires the exact expected branch commit.")
    require(re.fullmatch(r"[0-9a-f]{64}", record_sha256), "Recovery requires the exact original record SHA-256.")
    admit_workspace_paths(ctx, session, name)
    require(os.environ.get("GIT_REPLACE_REF_BASE", "refs/replace/") == "refs/replace/",
            "Git replacement refs namespace override is unsupported for recovery. Preserve refs and reconcile the object view first.")
    env = dict(os.environ, GIT_NO_LAZY_FETCH="1", GIT_OPTIONAL_LOCKS="0",
               GIT_NO_REPLACE_OBJECTS="1", GIT_REPLACE_REF_BASE="refs/replace/")
    check_index(ctx, env=env)
    metadata = ctx.root / "worktrees" / (name + ".json")
    # Older Git versions can silently ignore an unknown environment variable.
    # Require the documented capability before claiming a local-only preview.
    local_objects = git(ctx.primary, "--no-lazy-fetch", "--version", check=False, env=env)
    require(local_objects.returncode == 0,
            "Recovery requires Git with --no-lazy-fetch support (2.45 or later). Upgrade Git before recovering a checkout.")

    def require_original_objects():
        # Git replacement refs can substitute another tree while retaining the
        # reviewed commit SHA. Never change that repository's refs for recovery.
        require(not git(ctx.primary, "replace", "--list", env=env).stdout,
                "Git replacement refs make the original checkout ambiguous. Preserve them and reconcile the object view before recovery.")

    def observe_recovered(record, path, ref, *, existing):
        original_identity = path.stat()
        try:
            require_clean(path, expected_head, env=env)
            require(recovery_checkout_clean(path, env),
                    "Recovery checkout cleanliness could not be independently confirmed. Preserve it for inspection.")
        except WorkspaceError as error:
            phase = "Existing checkout is changed or dirty" if existing else "Recovery is incomplete"
            raise WorkspaceError(f"{phase}. Cannot verify checkout cleanliness: {error}") from error
        restored, actual = load_task(ctx, name, session, env=env)
        require(restored == record and same(actual, path) and
                os.path.samestat(original_identity, actual.stat()) and
                hashlib.sha256(metadata.read_bytes()).hexdigest() == record_sha256 and
                git_text(path, "rev-parse", "HEAD", env=env) == expected_head and
                git_text(ctx.primary, "rev-parse", ref, env=env) == expected_head,
                "Recovery checkout or identity changed. Preserve the checkout, record and branch for inspection.")

    def plan():
        require_original_objects()
        record, path = task_record(ctx, name)
        require_task_owner(record, session)
        require(hashlib.sha256(metadata.read_bytes()).hexdigest() == record_sha256,
                "Task record changed since review. Preserve it and reconcile the current manifest.")
        ref = "refs/heads/" + record["branch"]
        tip = git(ctx.primary, "rev-parse", "--verify", "--end-of-options", ref + "^{commit}", env=env).stdout.decode("ascii").strip()
        require(tip == expected_head, "Task branch changed since review. Preserve its current tip and reconcile.")
        registrations = worktrees(ctx.primary, env=env)
        if os.path.lexists(path):
            restored, actual = load_task(ctx, name, session, env=env)
            require(restored == record and same(actual, path), "Existing checkout identity changed. Preserve it.")
            observe_recovered(record, path, ref, existing=True)
            return record, path, "already-registered", 0, ()
        require(not any(same(item.get("worktree", ""), path) or item.get("branch") == ref for item in registrations),
                "Git still registers the path or branch. Preserve that registration and reconcile it explicitly.")
        # A new linked checkout must not start with an unsupported index format.
        # Be conservative if configuration layers disagree; the post-creation
        # cleanliness observation still checks the actual index.
        # The current checkout cannot establish the configuration that a
        # not-yet-created checkout would obtain through conditional includes.
        # Do not allocate a checkout on an incomplete configuration observation.
        conditional = git(ctx.primary, "config", "--includes", "--name-only",
                          "--get-regexp", r"^includeif\..*\.path$", check=False, env=env)
        require(conditional.returncode == 1 and not conditional.stdout and not conditional.stderr,
                "Recovery cannot establish prospective checkout configuration with conditional includes. "
                "Preserve the original task and reconcile Git settings with its owner.")
        split_index = git(ctx.primary, "config", "--type=bool", "--get-all", "core.splitIndex",
                          check=False, env=env)
        require((split_index.returncode == 1 and not split_index.stdout and not split_index.stderr) or
                (split_index.returncode == 0 and split_index.stdout.splitlines() and
                 all(value == b"false" for value in split_index.stdout.splitlines())),
                "Recovery cannot create a checkout with an unsupported split index configuration. "
                "Preserve the original task and reconcile Git settings with its owner.")
        # Resolve the full existing tree locally before starting a checkout. A missing
        # object or unsupported entry is a refusal, not permission to rewrite refs.
        entries = git(ctx.primary, "ls-tree", "-r", "-l", "-z", expected_head, env=env).stdout.split(b"\0")
        total = 0
        paths = []
        has_symlinks = False
        for entry in entries:
            if not entry:
                continue
            header, sep, relpath = entry.partition(b"\t")
            fields = header.split()
            require(sep and len(fields) == 4 and fields[1] == b"blob" and fields[3].isdigit(),
                    "Original tree has an unavailable object or unsupported entry. Restore the original objects separately.")
            require(relpath != DIRECTORY.encode() and not relpath.startswith((DIRECTORY + "/").encode()),
                    "Original tree contains tracked managed workspace content. Preserve it for reconciliation.")
            total += int(fields[3])
            paths.append(relpath)
            has_symlinks |= fields[0] == b"120000"
        attrs = git(ctx.primary, "check-attr", "--source", expected_head, "--all", "-z", "--stdin",
                    data=b"\0".join(paths) + (b"\0" if paths else b""), env=env).stdout
        session_closeout.require_no_filters(attrs, paths)
        return record, path, "preview-missing-checkout", total, recovery_symlink_options(ctx.primary, env, has_symlinks)

    def result(record, path, state, total):
        return dict(task=name, branch=record["branch"], path=str(path), head=expected_head,
                    record_sha256=record_sha256, status=state, tracked_bytes=total)

    if not apply:
        require(not os.path.lexists(safe_path(metadata.with_suffix(".lock"))) and
                not os.path.lexists(safe_path(ctx.root / "reference.lock")),
                "Workspace operation is active. Wait for its owner before recovery.")
        record, path, state, total, _ = plan()
        require_original_objects()
        return result(record, path, state, total)
    with task_lock(ctx, name):
        record, path, state, total, symlink_options = plan()
        if state == "already-registered":
            require_original_objects()
            return result(record, path, state, total)
        # Use the existing branch, never create or move a ref. Git refuses existing
        # registrations; failed/partial additions must be inspected, not rolled back.
        git(ctx.primary, *symlink_options, "worktree", "add", "--no-guess-remote", str(path), record["branch"], env=env)
        observe_recovered(record, path, "refs/heads/" + record["branch"], existing=False)
        require_original_objects()
        return result(record, path, "restored-original-checkout", total)


def start(ctx, issue, slug, session, base):
    require(re.fullmatch(r"(?:kel|gh)-[1-9][0-9]*", issue),
            "Invalid issue. Use kel-<positive number>, or gh-<positive number> for a GitHub tracker issue.")
    name = task_name(issue + "-" + slug)
    session = component(session, "session")
    require(base and not base.startswith("-"), "Invalid base. Fetch origin main or pass a commit/ref with --base.")
    admit_workspace_paths(ctx, session, name)
    check_index(ctx)
    target = ctx.root / "worktrees" / name
    metadata = target.with_suffix(".json")
    if metadata.exists():
        with session_lock(ctx, session), task_lock(ctx, name):
            record, path = load_task(ctx, name, session)
            return dict(record, path=str(path))
    resolved = git(ctx.primary, "rev-parse", "--verify", "--end-of-options", base + "^{commit}", check=False)
    require(resolved.returncode == 0, "Base is unavailable. Run git fetch origin main or choose an existing --base before allocation.")
    sha = resolved.stdout.decode("ascii").strip()
    require(not os.path.lexists(target), f"Unmanaged destination already exists: {target}. Preserve it; choose a different task slug.")
    branch = "agent/" + name
    exists = git(ctx.primary, "show-ref", "--verify", "--quiet", "refs/heads/" + branch, check=False)
    require(exists.returncode == 1, "Task branch already exists or Git cannot inspect it. Reconcile the existing branch before starting.")
    with session_lock(ctx, session), task_lock(ctx, name):
        require(not os.path.lexists(target) and not os.path.lexists(metadata), "Task was allocated concurrently. Re-read status.")
        git(ctx.primary, "-c", "branch.autoSetupMerge=false", "worktree", "add", "-b", branch, str(target), sha)
        record = dict(schema=SCHEMA, task=name, issue=issue.upper(), branch=branch, base=sha,
                      path="worktrees/" + name, common_dir=str(ctx.common), owner=owner(), sessions=[session], state="active")
        # A successful Git exit alone is not a completed allocation. Check the
        # actual checkout before publishing a new active record, then read the
        # persisted record through the ordinary validator before returning it.
        # Preserve all Git state and any already-published record on failure.
        path = safe_path(target)
        validate_task_checkout(ctx, name, record, path)
        require(git_text(path, "rev-parse", "HEAD") == sha,
                f"New checkout tip changed during allocation for {name}. Preserve it and reconcile its owner.")
        write_record(metadata, record, exclusive=True)
        saved, actual = load_task(ctx, name, session)
        require(saved == record and same(actual, path) and git_text(actual, "rev-parse", "HEAD") == sha,
                f"Published allocation changed for {name}. Preserve the checkout and original record for reconciliation.")
    return dict(saved, path=str(actual))


def logical_bytes(root):
    total = 0
    pending = [safe_path(root)]
    while pending:
        directory = pending.pop()
        safe_path(directory)
        with os.scandir(directory) as entries:
            for entry in entries:
                info = entry.stat(follow_symlinks=False)
                if stat.S_ISLNK(info.st_mode) or getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT:
                    continue
                if stat.S_ISDIR(info.st_mode):
                    require(not os.path.ismount(entry.path), "Nested mount refused during size census. Inspect it separately.")
                    pending.append(Path(entry.path))
                else:
                    total += info.st_size
    return total


def status(ctx, sizes=False):
    tasks = []
    directory = safe_path(ctx.root / "worktrees")
    if directory.exists():
        for file in sorted(directory.glob("*.json")):
            record, path = load_task(ctx, file.stem)
            retained = "active task; cleanup is a separate step" if record["state"] == "active" else "released task; only scratch is cleanup-eligible"
            row = dict(task=record["task"], path=str(path), state=record["state"], sessions=record["sessions"],
                       dirty=bool(git(path, "status", "--porcelain", "-z").stdout), retained=retained)
            if sizes:
                row["bytes"] = logical_bytes(path)
            tasks.append(row)
    known = {os.path.normcase(row["path"]) for row in tasks}
    legacy = [item["worktree"] for item in worktrees(ctx.primary) if "worktree" in item and
              not same(item["worktree"], ctx.primary) and os.path.normcase(str(Path(item["worktree"]))) not in known]
    result = dict(root=str(ctx.root), tasks=tasks, unmanaged_worktrees=legacy)
    if sizes:
        result["retained_evidence_bytes"] = 0
        result["scratch_bytes"] = 0
        shallow = safe_path(ctx.root / "tmp")
        if shallow.exists():
            result["scratch_bytes"] += logical_bytes(shallow)
        session_root = safe_path(ctx.root / "sessions")
        if session_root.exists():
            for directory in session_root.iterdir():
                safe_path(directory)
                for category, key in [("evidence", "retained_evidence_bytes"), ("scratch", "scratch_bytes")]:
                    path = directory / category
                    if path.exists():
                        result[key] += logical_bytes(path)
    return result


class Capture:
    """Bound memory and retained bytes independently of streamed volume."""
    def __init__(self, limit):
        self.limit = limit
        self.total = 0
        self.tail = bytearray()
        self.lock = threading.Lock()
        self.stop = threading.Event()
        self.error = None

    def read(self, pipe, console):
        try:
            while not self.stop.is_set():
                block = os.read(pipe.fileno(), 65536)
                if not block:
                    break
                with self.lock:
                    if self.stop.is_set():
                        break
                    self.total += len(block)
                    self.tail.extend(block)
                    if len(self.tail) > self.limit:
                        del self.tail[:-self.limit]
                console.buffer.write(block)
                console.buffer.flush()
        except (OSError, ValueError) as error:
            self.error = type(error).__name__
        finally:
            pipe.close()

    def finish(self, destination):
        self.stop.set()
        with self.lock:
            with destination.open("xb") as stream:
                stream.write(self.tail)
            return dict(total_bytes=self.total, retained_bytes=len(self.tail), omitted_bytes=self.total - len(self.tail),
                        truncated=self.total > len(self.tail), capture_error=self.error)


def run(ctx, name, session, argv, limit_mib):
    require(argv, "No command supplied. Use work-run <task> --session <id> -- <command> [args].")
    require(type(limit_mib) is int and 1 <= limit_mib <= 64, "Log limit must be an integer from 1 to 64 MiB per stream.")
    admit_workspace_paths(ctx, session, name)
    check_index(ctx)
    with task_lock(ctx, name):
        record, checkout = load_task(ctx, name, session)
        session_root = safe_path(ctx.root / "sessions" / component(session, "session"))
        identifier = "run-" + uuid.uuid4().hex
        scratch = allocate_scratch(ctx, session, identifier)
        evidence = session_root / "evidence" / identifier
        mkdir(evidence)
        result_file = evidence / "result.json"
        value = dict(schema="keld.workspace-run/v1", task=name, session=session, state="running",
                     source_head=git_text(checkout, "rev-parse", "HEAD"), exit_code=None, runner_exit_code=None,
                     scratch=str(scratch), log_limit_bytes=limit_mib * MIB)
        write_record(result_file, value, exclusive=True)
        child_env = dict(os.environ, TMPDIR=scratch.as_posix(), TEMP=str(scratch), TMP=str(scratch),
                         KELD_WORK_SESSION=session)
        captures = [Capture(limit_mib * MIB), Capture(limit_mib * MIB)]
        started = time.monotonic()
        try:
            proc = subprocess.Popen(argv, cwd=checkout, env=child_env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        except OSError as error:
            value.update(state="spawn-failed", runner_exit_code=125, error_type=type(error).__name__)
            write_record(result_file, value)
            print(f"WORKSPACE: Command could not start. Check the executable; evidence: {evidence}", file=sys.stderr)
            return 125
        threads = [threading.Thread(target=capture.read, args=(pipe, console), daemon=True)
                   for capture, pipe, console in zip(captures, [proc.stdout, proc.stderr], [sys.stdout, sys.stderr])]
        for thread in threads:
            thread.start()
        interrupted = False
        try:
            code = proc.wait()
        except KeyboardInterrupt:
            interrupted = True
            proc.terminate()
            try:
                code = proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                code = proc.wait()
        deadline = time.monotonic() + 2
        for thread in threads:
            thread.join(timeout=max(0, deadline - time.monotonic()))
        complete = not any(thread.is_alive() for thread in threads) and not any(capture.error for capture in captures)
        streams = {key: capture.finish(evidence / (key + ".log")) for key, capture in zip(["stdout", "stderr"], captures)}
        exit_code = code if code >= 0 else 128 - code
        runner_code = 130 if interrupted else exit_code if complete or exit_code else 125
        value.update(state="interrupted" if interrupted else "complete" if complete else "capture-incomplete",
                     exit_code=code, runner_exit_code=runner_code, elapsed_seconds=time.monotonic() - started, **streams)
        write_record(result_file, value)
        print("WORKSPACE evidence: " + str(evidence), file=sys.stderr)
        return runner_code


def require_clean(checkout, head=None, *, env=None):
    try:
        dirty = session_closeout.checkout_dirty(checkout, head or git_text(checkout, "rev-parse", "HEAD", env=env),
                                               untracked=True, env=env)
    except session_closeout.Invalid as error:
        raise WorkspaceError(str(error)) from error
    require(not dirty, "Task checkout is dirty or has untracked files. Preserve and reconcile it before release or cleanup.")


def clean_checkout(checkout):
    require_clean(checkout)
    merged = git(checkout, "diff", "--quiet", "origin/main", "HEAD", check=False)
    require(merged.returncode == 0,
            "Task has content not present in origin/main. Preserve its branch and merged PR evidence before release.")


def finish(ctx, name, session, receipt):
    admit_workspace_paths(ctx, session, name)
    check_index(ctx)
    with task_lock(ctx, name):
        record, checkout = load_task(ctx, name, session)
        clean_checkout(checkout)
        receipt_path = Path(receipt)
        receipt_raw = receipt_path.read_bytes()
        value = json.loads(receipt_raw.decode("utf-8-sig"), object_pairs_hook=session_closeout.unique_object)
        require(session_closeout.check(receipt_path, expected_bytes=receipt_raw) == "complete" and receipt_path.read_bytes() == receipt_raw,
                "Closeout receipt is not complete or changed. Repair the receipt before release.")
        require(same(value["repo"], checkout) and value["session_id"] == session,
                "Closeout receipt belongs to another task or session. Preserve it and use the owning receipt.")
        require_clean(checkout, value["head"])
        require(receipt_path.read_bytes() == receipt_raw,
                "Receipt changed before release. Preserve the task.")
        record.update(state="released", receipt=str(Path(receipt).resolve()))
        write_record(ctx.root / "worktrees" / (task_name(name) + ".json"), record)
        return dict(task=name, session=session, state="released", receipt=str(Path(receipt).resolve()))


def safe_disposable_tree(root):
    root = safe_path(root)
    if not root.exists():
        return []
    nodes = []
    pending = [root]
    while pending:
        path = pending.pop()
        info = path.lstat()
        require(stat.S_ISDIR(info.st_mode) and not stat.S_ISLNK(info.st_mode) and
                not getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT,
                f"Disposable cleanup target is not a real directory: {path}. Preserve it for inspection.")
        require(not os.path.ismount(path),
                f"Nested mount refused during cleanup: {path}. Preserve it for inspection.")
        require(not (path / ".git").exists(),
                f"Nested Git repository refused during cleanup: {path}. Preserve it for inspection.")
        nodes.append((path, info.st_dev, info.st_ino, True))
        with os.scandir(path) as entries:
            for entry in entries:
                child = Path(entry.path)
                child_info = child.lstat()
                require(not stat.S_ISLNK(child_info.st_mode) and
                        not getattr(child_info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT,
                        f"Link/reparse entry refused during cleanup: {child}. Preserve it for inspection.")
                if stat.S_ISDIR(child_info.st_mode):
                    pending.append(child)
                else:
                    require(stat.S_ISREG(child_info.st_mode),
                            f"Unsupported disposable entry: {child}. Preserve it for inspection.")
                    nodes.append((child, child_info.st_dev, child_info.st_ino, False))
    return nodes


def remove_disposable_tree(nodes, recorded):
    directories = {path: (device, inode) for path, device, inode, directory in nodes if directory}

    def verify(path, device, inode, directory):
        safe_path(path)
        info = path.lstat()
        require((info.st_dev, info.st_ino) == (device, inode) and
                (stat.S_ISDIR(info.st_mode) if directory else stat.S_ISREG(info.st_mode)),
                f"Disposable cleanup target changed: {path}. Stop and inspect it; no further deletion was attempted.")
        if directory:
            require(not os.path.ismount(path) and not os.path.lexists(path / ".git"),
                    f"Mount or nested Git repository refused during cleanup: {path}. Preserve it for inspection.")

    # Refuse any observed substitution or new entry before the first unlink.
    roots = [path for path in directories if path.parent not in directories]
    if roots:
        require(set(nodes) == {node for root in roots for node in safe_disposable_tree(root)},
                "Disposable cleanup inventory changed. Preserve scratch for inspection.")
    for node in nodes:
        verify(*node)
    for path, device, inode, directory in sorted(nodes, key=lambda item: len(item[0].parts), reverse=True):
        # The initial inventory is not an atomic lease. Recheck known parent
        # identities immediately before each destructive cooperative operation.
        for parent in path.parents:
            if parent in directories:
                verify(parent, *directories[parent], True)
        verify(path, device, inode, directory)
        if directory:
            path.rmdir()
        else:
            path.unlink()
        recorded(path)


def require_cleanup_record_capacity(result, removed):
    # Use the same JSON representation and native newline convention as
    # write_record. Reserve space for every planned removal and the largest
    # supported terminal state, including bounded failure metadata.
    largest = dict(result, state="complete", removed=[str(path) for path in removed],
                   error_type="x" * MAX_CLEANUP_ERROR_NAME)
    size = len(json.dumps(largest, indent=2).replace("\n", os.linesep).encode("utf-8"))
    require(size <= MAX_RECORD,
            "Cleanup result cannot fit the supported record capacity. Preserve scratch; split the work into supported operations.")


def cleanup_error_name(error):
    name = type(error).__name__
    if len(json.dumps(name)) - 2 <= MAX_CLEANUP_ERROR_NAME:
        return name
    # Preserve the actual exception when raising it to the caller. The
    # journal can always retain the handled failure category within its bound.
    return next(kind.__name__ for kind in (WorkspaceError, session_closeout.Invalid,
                                          OSError, subprocess.SubprocessError)
                if isinstance(error, kind))


def receipt_retained_paths(value):
    """Collect hashed proof and resources whose continued existence a receipt promises."""
    if isinstance(value, dict):
        if (set(value) == {"path", "sha256"} or value.get("status") == "retained") and isinstance(value.get("path"), str):
            yield Path(value["path"])
        for nested in value.values():
            yield from receipt_retained_paths(nested)
    elif isinstance(value, list):
        for nested in value:
            yield from receipt_retained_paths(nested)


def refuse_registered_scratch_overlap(ctx, targets):
    """Protect Git-registered roots even if their checkout markers are missing."""
    if not targets:
        return
    registrations = worktrees(ctx.primary)
    require(registrations and "bare" not in registrations[0] and
            "worktree" in registrations[0] and same(registrations[0]["worktree"], ctx.primary),
            "Primary worktree registration changed. Preserve scratch and reconcile Git metadata.")

    def ancestry(path):
        path = Path(path)
        require(path.is_absolute(), "Unknown Git worktree path. Preserve scratch and reconcile Git metadata.")
        try:
            physical = path.resolve(strict=True)
            require(physical.is_dir(), f"Worktree or scratch directory unavailable: {path}. Preserve scratch.")
            # Use directory identities, not spelling, to cover aliases and
            # case-insensitive filesystems without following a deletion target.
            identities = []
            for ancestor in (physical, *physical.parents):
                info = ancestor.stat()
                identities.append((info.st_dev, info.st_ino))
            return identities
        except (OSError, RuntimeError) as error:
            raise WorkspaceError(f"Cannot resolve worktree or scratch directory: {path}. Preserve scratch and reconcile Git metadata.") from error

    primary = ancestry(ctx.primary)[0]
    scratch = [(target, ancestry(target)) for target in targets]
    for _, ancestors in scratch:
        require(primary in ancestors[1:],
                "Scratch is not strictly inside the primary workspace. Preserve it and reconcile its ownership.")
    # The first (primary) registration is the intentional containing root.
    # Every other registered root must be physically disjoint from scratch.
    for registration in registrations[1:]:
        require("worktree" in registration, "Unknown Git worktree registration. Preserve scratch and reconcile Git metadata.")
        root = Path(registration["worktree"])
        ancestors = ancestry(root)
        for target, target_ancestors in scratch:
            require(ancestors[0] not in target_ancestors and target_ancestors[0] not in ancestors,
                    f"Git registered worktree overlaps scratch: {root} and {target}. Preserve both for inspection.")


def clean(ctx, name, session, apply, receipt=None):
    admit_workspace_paths(ctx, session, name)
    check_index(ctx)
    with session_lock(ctx, session), task_lock(ctx, name):
        record, checkout = load_task(ctx, name, session, active=False)
        require(record["state"] == "released", "Task is active. Finish it with a complete closeout receipt before cleanup.")
        directory = safe_path(ctx.root / "worktrees")
        releases = []
        session_root = safe_path(ctx.root / "sessions" / session)
        missing_variant_root = False
        if directory.exists():
            for file in directory.glob("*.json"):
                other, other_checkout = load_task(ctx, file.stem)
                for identifier in other["sessions"]:
                    if identifier != session and identifier.casefold() == session.casefold():
                        alias = safe_path(ctx.root / "sessions" / identifier)
                        try:
                            root_info = session_root.stat()
                        except FileNotFoundError as error:
                            # A distinct absent root has no scratch to preview.
                            # Apply still requires a verified physical identity.
                            if not apply and not os.path.lexists(session_root):
                                missing_variant_root = True
                                continue
                            raise WorkspaceError("Session scratch identity is unavailable for a case-variant session. Preserve scratch and reconcile session identities.") from error
                        require(stat.S_ISDIR(root_info.st_mode),
                                "Session scratch root is not a directory. Preserve scratch and reconcile session identities.")
                        try:
                            alias_info = alias.stat()
                        except FileNotFoundError:
                            # An existing root and absent alternate spelling
                            # are distinct on this filesystem.
                            continue
                        require(stat.S_ISDIR(alias_info.st_mode) and not os.path.samestat(root_info, alias_info),
                                "Session scratch path aliases another recorded session. Preserve scratch and reconcile session identities.")
                if session not in other["sessions"]:
                    continue
                require(other["state"] != "active",
                        "Another active task owns this session scratch. Finish or use a distinct session before cleanup.")
                releases.append((other, other_checkout))
        clean_checkout(checkout)
        targets = session_scratch(ctx, session)
        require(not missing_variant_root or (not os.path.lexists(session_root) and not targets),
                "Session scratch identity changed during preview. Preserve scratch and retry inspection.")
        receipts = []
        receipt_pins = {}

        def read_cleanup_receipt(path):
            raw = path.read_bytes()
            require(path not in receipt_pins or receipt_pins[path] == raw,
                    "Receipt changed during cleanup planning. Preserve scratch.")
            receipt_pins[path] = raw
            return json.loads(raw.decode("utf-8-sig"), object_pairs_hook=session_closeout.unique_object)

        def check_receipt_references():
            for receipt_path, receipt_value in receipts:
                require(receipt_path.read_bytes() == receipt_pins[receipt_path],
                        "Receipt changed during cleanup. Preserve scratch.")
                for evidence in [receipt_path, *receipt_retained_paths(receipt_value)]:
                    require(not any(evidence.resolve().is_relative_to(target.resolve()) for target in targets),
                            f"Scratch is referenced by closeout evidence: {evidence}. Preserve it and archive/rewrite the evidence first.")

        for released, released_checkout in releases:
            receipt_path = Path(released["receipt"])
            release_receipt = read_cleanup_receipt(receipt_path)
            require_clean(released_checkout, release_receipt["head"])
            require(same(release_receipt["repo"], released_checkout) and
                    release_receipt["session_id"] == session and
                    session_closeout.check(receipt_path, expected_bytes=receipt_pins[receipt_path]) == "complete",
                    "Released task closeout receipt no longer validates for this session. Preserve scratch and repair its evidence first.")
            receipts.append((receipt_path, release_receipt))
        if apply:
            require(receipt is not None, "Cleanup apply requires a prepared current-turn --receipt; preview is read-only.")
            cleanup_receipt_path = Path(receipt)
            receipt_value = read_cleanup_receipt(cleanup_receipt_path)
            require(same(receipt_value.get("repo", ""), checkout) and receipt_value.get("session_id") == session,
                    "Cleanup receipt belongs to another task or session. Preserve scratch and use the owning receipt.")
            # A prepared receipt can name future removals, but its own artifacts must survive them.
            receipts.append((cleanup_receipt_path, receipt_value))
        check_receipt_references()
        refuse_registered_scratch_overlap(ctx, targets)
        nodes = [node for target in targets for node in safe_disposable_tree(target)]
        byte_count = sum(path.stat().st_size for path, _, _, directory in nodes if not directory)
        plan = dict(task=name, session=session, applied=apply, targets=[str(target) for target in targets],
                    scratch_bytes=byte_count, retained_evidence=str(ctx.root / "sessions" / session / "evidence"),
                    retained_worktree=str(checkout), reason="released task scratch only; evidence, source branch and worktree are retained")
        if apply:
            def preflight_cleanup():
                require(session_closeout.check(cleanup_receipt_path,
                            expected_bytes=receipt_pins[cleanup_receipt_path],
                            planned_removals=nodes) == "complete" and
                        cleanup_receipt_path.read_bytes() == receipt_pins[cleanup_receipt_path],
                        "Cleanup receipt is incomplete or changed before deletion. Preserve scratch.")
                check_receipt_references()

            preflight_cleanup()
            result = dict(schema="keld.workspace-clean/v1", state="running", removed=[], **plan)
            require_cleanup_record_capacity(result, (node[0] for node in nodes))
            evidence = safe_path(ctx.root / "sessions" / session / "evidence" / ("clean-" + uuid.uuid4().hex))
            mkdir(evidence)
            result_file = evidence / "result.json"
            write_record(result_file, result, exclusive=True)
            def recorded(path):
                result["removed"].append(str(path))
                write_record(result_file, result)
            try:
                for released, released_checkout in releases:
                    current, actual = load_task(ctx, released["task"], active=False)
                    require(current == released and same(actual, released_checkout),
                            "Released task identity changed. Preserve scratch.")
                    release_receipt = read_cleanup_receipt(Path(released["receipt"]))
                    require_clean(released_checkout, release_receipt["head"])
                    require(session_closeout.check(Path(released["receipt"]),
                                expected_bytes=receipt_pins[Path(released["receipt"])]) == "complete",
                            "Released task evidence changed. Preserve scratch.")
                preflight_cleanup()
                refuse_registered_scratch_overlap(ctx, targets)
                remove_disposable_tree(nodes, recorded)
                require(cleanup_receipt_path.read_bytes() == receipt_pins[cleanup_receipt_path] and
                        session_closeout.check(cleanup_receipt_path, expected_bytes=receipt_pins[cleanup_receipt_path]) == "complete" and
                        cleanup_receipt_path.read_bytes() == receipt_pins[cleanup_receipt_path],
                        "Cleanup receipt is not complete after deletion. Record an explicit handoff; scratch removal is not a successful cleanup.")
            except (WorkspaceError, session_closeout.Invalid, OSError, subprocess.SubprocessError) as error:
                result.update(state="failed", error_type=cleanup_error_name(error))
                write_record(result_file, result)
                raise
            result["state"] = "complete"
            write_record(result_file, result)
        return plan


def main(argv=None):
    args = list(sys.argv[1:] if argv is None else argv)
    child = []
    if args and args[0] in {"run", "reference-run"} and "--" in args:
        split = args.index("--")
        args, child = args[:split], args[split + 1:]
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="operation", required=True)
    commands.add_parser("root")
    commands.add_parser("check")
    commands.add_parser("reference-root")
    commands.add_parser("reference-run")
    finish_parser = commands.add_parser("finish")
    finish_parser.add_argument("task")
    finish_parser.add_argument("--session", default=os.environ.get("KELD_WORK_SESSION"), required=not os.environ.get("KELD_WORK_SESSION"))
    finish_parser.add_argument("--receipt", required=True)
    clean_parser = commands.add_parser("clean")
    clean_parser.add_argument("task")
    clean_parser.add_argument("--session", default=os.environ.get("KELD_WORK_SESSION"), required=not os.environ.get("KELD_WORK_SESSION"))
    clean_parser.add_argument("--apply", action="store_true")
    clean_parser.add_argument("--receipt")
    recover_parser = commands.add_parser("recover")
    recover_parser.add_argument("task")
    recover_parser.add_argument("--session", required=True)
    recover_parser.add_argument("--expected-head", required=True)
    recover_parser.add_argument("--record-sha256", required=True)
    recover_parser.add_argument("--apply", action="store_true")
    status_parser = commands.add_parser("status")
    status_parser.add_argument("--sizes", action="store_true")
    start_parser = commands.add_parser("start")
    start_parser.add_argument("issue")
    start_parser.add_argument("slug")
    start_parser.add_argument("--base", default="origin/main")
    start_parser.add_argument("--session", default=os.environ.get("KELD_WORK_SESSION"))
    run_parser = commands.add_parser("run")
    run_parser.add_argument("task")
    run_parser.add_argument("--session", default=os.environ.get("KELD_WORK_SESSION"), required=not os.environ.get("KELD_WORK_SESSION"))
    run_parser.add_argument("--log-limit-mib", type=int, default=4)
    options = parser.parse_args(args)
    try:
        ctx = context()
        if options.operation == "root":
            print(ctx.root)
        elif options.operation == "start":
            print(json.dumps(start(ctx, options.issue, options.slug, options.session or "manual-" + uuid.uuid4().hex, options.base), indent=2))
        elif options.operation == "run":
            return run(ctx, options.task, options.session, child, options.log_limit_mib)
        elif options.operation == "finish":
            print(json.dumps(finish(ctx, options.task, options.session, options.receipt), indent=2))
        elif options.operation == "clean":
            print(json.dumps(clean(ctx, options.task, options.session, options.apply, options.receipt), indent=2))
        elif options.operation == "recover":
            print(json.dumps(recover(ctx, options.task, options.session, options.expected_head,
                                     options.record_sha256, options.apply), indent=2))
        elif options.operation == "reference-root":
            reference_admission(ctx)
            print(ctx.primary.as_posix())
        elif options.operation == "reference-run":
            require(child, "No reference command supplied. Use the public research/competitors recipes.")
            reference_admission(ctx)
            check_index(ctx)
            session = component(os.environ.get("KELD_WORK_SESSION") or "manual-" + uuid.uuid4().hex, "session")
            admit_workspace_paths(ctx, session)
            with operation_lock(ctx.root / "reference.lock"):
                reference_admission(ctx)
                scratch = allocate_scratch(ctx, session, "reference-" + uuid.uuid4().hex)
                env = dict(os.environ, TMPDIR=scratch.as_posix(), TEMP=str(scratch), TMP=str(scratch), KELD_WORK_SESSION=session)
                print("WORKSPACE reference inputs: " + git_text(ctx.checkout, "rev-parse", "HEAD"), file=sys.stderr)
                return subprocess.call(child, cwd=ctx.primary, env=env)
        else:
            check_index(ctx)
            value = status(ctx, getattr(options, "sizes", False))
            print(json.dumps(value, indent=2))
        return 0
    except (WorkspaceError, OSError, ValueError, TypeError, KeyError, subprocess.SubprocessError) as error:
        print("WORKSPACE: " + str(error), file=sys.stderr)
        return 2


def reference_admission(ctx):
    require(same(ctx.primary, ctx.checkout), f"Reference sync from a linked tree is refused. Use the primary checkout {ctx.primary} after reconciling active reference consumers.")
    directory = ctx.root / "worktrees"
    require(not directory.exists() or not any(directory.glob("*.lock")), "Workspace operations are active. Wait for their owners before reference sync.")
    for record in status(ctx)["tasks"]:
        if record["state"] == "active":
            session = os.environ.get("KELD_WORK_SESSION")
            require(session, "Managed tasks are active. Set KELD_WORK_SESSION to their owning session after reconciling reference consumers; other active sessions must finish first.")
            load_task(ctx, record["task"], session)


if __name__ == "__main__":
    sys.exit(main())
