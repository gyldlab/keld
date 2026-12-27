#!/usr/bin/env python3
"""GH-1404 / #1510: signed original-graph fourth-leaf refusal controls only.

Run on the interactive arm64 Mac, AFTER independently qualifying a signed
positive of this exact artifact and its durable first-dependency/entry/Ready
witness. This runner never builds the product or modifies the positive app.
It consumes the existing signed artifact receipt and copies the app twice.
It reuses the shipping acceptance census, evidence, and the repository's
prearmed native absence watcher (all windows, direct children, sessions).
No native acceptance is implied by preparing this driver.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import plistlib
import re
import secrets
import select
import signal
import stat
import subprocess
import sys
import time

LEAF = "Contents/Resources/app/keld-installed-runtime-entry.mjs"
BOOT = "Contents/Resources/app/keld.boot.json"
GRAPH = "Contents/Resources/app/keld.stage-graph.json"
INFO = "Contents/Info.plist"
HOST = "Contents/MacOS/keld-host"
BUN = "Contents/Helpers/bun"
POLICY = "Contents/Resources/app/keld.permissions.jsonc"
SEAL = "Contents/_CodeSignature/CodeResources"
LEDGER = "[startup-resource-attempts listener=0 child=0 window=0]"
# Pack records both captured and signed inventories, unlike a process log.
# Bound that independently; genuine signed inventories exceed the 2 MiB log cap.
ARTIFACT_RECEIPT_LIMIT = 64 * 1024 * 1024

def require(ok, message):
    if not ok:
        raise RuntimeError(message)

def exact_path(raw):
    path = Path(raw).expanduser()
    require(path.is_absolute() and path.resolve(strict=True) == path,
            f"absolute canonical existing path required: {path}")
    return path

def pin(path, digest):
    require(smoke.HEX_256.fullmatch(digest) is not None, "invalid external SHA256")
    require(path.is_file() and not path.is_symlink() and smoke.file_hash(path) == digest,
            f"external pin mismatch: {path}")

def pinned_bytes(path, digest, limit):
    """Read a bounded ordinary file once; parse only the authenticated bytes."""
    require(smoke.HEX_256.fullmatch(digest) is not None, "invalid external SHA256")
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as file:
        meta = os.fstat(file.fileno())
        require(stat.S_ISREG(meta.st_mode) and meta.st_size <= limit,
                f"external pin mismatch: {path}")
        data = file.read(limit + 1)
    require(len(data) <= limit and hashlib.sha256(data).hexdigest() == digest,
            f"external pin mismatch: {path}")
    return data

def pinned_json(path, digest, limit=None):
    return json.loads(pinned_bytes(path, digest, facts.LOG_LIMIT if limit is None else limit))

def inventory(app):
    rows = crashes.inventory(app)
    return {row["path"]: row for row in rows}

def only_changes(before, after, allowed):
    changed = {key for key in before.keys() | after.keys()
               if before.get(key) != after.get(key)}
    require(changed <= set(allowed), f"unexpected bundle changes: {sorted(changed - set(allowed))}")
    return changed

def witness_snapshot(directory, expected_names=None):
    # Bound enumeration before opening anything, even on the error path.
    paths = []
    for path in directory.iterdir():
        require(len(paths) < 32, "witness directory exceeds bound")
        paths.append(path)
    if expected_names is not None:
        require({path.name for path in paths} == set(expected_names),
                "witness directory names differ from calibrated receipt")
    rows = {}
    for path in paths:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC | os.O_NONBLOCK)
        with os.fdopen(fd, "rb") as file:
            before = os.fstat(file.fileno())
            require(stat.S_ISREG(before.st_mode), f"non-regular witness: {path}")
            require(before.st_size <= facts.LOG_LIMIT, f"oversized witness: {path}")
            data = file.read(facts.LOG_LIMIT + 1)
            after = os.fstat(file.fileno())
            named = path.lstat()
        identity = lambda meta: (meta.st_dev, meta.st_ino, meta.st_size,
                                 meta.st_mtime_ns, meta.st_ctime_ns)
        require(identity(before) == identity(after) == identity(named)
                and stat.S_ISREG(named.st_mode)
                and len(data) == before.st_size <= facts.LOG_LIMIT,
                f"witness changed during capture: {path}")
        rows[path.name] = (*identity(before), hashlib.sha256(data).hexdigest())
    return rows

def verify_positive_binding(app, artifact, artifact_sha256, positive, positive_sha256, static_receipt,
                            directory, positive_logs, markers, boot, graph):
    """Join the independently pinned positive run to this exact signed app."""
    proof = pinned_json(positive, positive_sha256)
    require(proof["status"] == "PASS_SCOPED_NATIVE_ORIGINAL_POSITIVE_AND_A6_EFFECTS"
            and proof["failure"] is None and proof["oracle"] == "PASS"
            and proof["retired"] is True and proof["complete_marker"] is True,
            "positive run has not passed and retired")
    static = pinned_json(static_receipt, proof["static_receipt_sha256"])
    require(static["status"] == "CURRENT_ORIGINAL_WITNESS_SIGNED_RELOCATED_STATIC_PASS"
            and static["app"] == str(app)
            and static["artifact_receipt_sha256"] == artifact_sha256
            and static["signed_inventory"] == len(artifact["signedApplicationFiles"])
            and static["graph_rows"] == len(graph["files"])
            and static["dmg_sha256"] == artifact["dmgSha256"]
            and static["final_host_sha256"] == artifact["finalHostSha256"]
            and static["bun_sha256"] == artifact["finalBunSha256"],
            "positive static receipt is not for this signed app/artifact")
    for key, relative in (("graph_sha256", GRAPH), ("boot_sha256", BOOT),
                          ("policy_sha256", POLICY), ("final_host_sha256", HOST),
                          ("bun_sha256", BUN)):
        pin(app / relative, static[key])
    roles = proof["roles"]
    require(isinstance(roles, list) and len(roles) == 3
            and len({row["pid"] for row in roles}) == 3,
            "positive process ownership is not a unique three-role chain")
    host, guardian, bun = roles
    require(host["guardian"] is False and guardian["guardian"] is True
            and bun["guardian"] is False
            and host["executable"] == guardian["executable"] == str(app / HOST)
            and bun["executable"] == str(app / BUN)
            and guardian["ppid"] == host["pid"] and bun["ppid"] == guardian["pid"]
            and host["uid"] == guardian["uid"] == bun["uid"],
            "positive roles do not bind this bundle's Host/Guardian/Bun")
    root = app / "Contents/Resources/app"
    entry = exact_path(str(root / boot["entry"]))
    require(entry.is_relative_to(root), "positive entry escapes signed graph")
    graph_paths = {row["path"] for row in graph["files"]}
    records = proof["positive_markers"]
    phases = ("first", "entry", "ready")
    require(set(records) == set(phases), "positive marker receipt is incomplete")
    names = {f'{bun["pid"]}-{phase}.json' for phase in phases}
    snapshot = witness_snapshot(directory, names)
    require(set(snapshot) == names and len(positive_logs) == len(phases)
            and set(positive_logs) == {directory / name for name in names},
            "positive logs and dedicated witnesses must be the same three pinned files")
    observed = []
    # The Python that ships with macOS is 3.9, whose zip has no `strict`.
    require(len(markers) == len(phases), "positive marker count differs")
    for phase, marker in zip(phases, markers):
        row = records[phase]
        path = directory / f'{bun["pid"]}-{phase}.json'
        require(exact_path(row["path"]) == path and row["marker"] == marker,
                "positive marker receipt points to another run")
        require(snapshot[path.name][-1] == row["sha256"],
                "positive witness changed before calibration")
        actual = pinned_json(path, row["sha256"])
        require(actual == row["record"] and actual["marker"] == marker
                and actual["pid"] == bun["pid"] and actual["ppid"] == guardian["pid"]
                and smoke.HEX_256.fullmatch(actual["nonce"]) is not None,
                "positive marker bytes or run identity mismatch")
        require(actual["importMetaMain"] is (phase != "first")
                and actual["bunMain"] == str(entry)
                and actual["execPath"] == str(app / BUN)
                and actual["argv"] == [str(app / BUN), str(entry)],
                "positive marker lacks exact original main and argv proof")
        module = exact_path(actual["module"])
        require(module.is_relative_to(root)
                and str(module.relative_to(root)) in graph_paths
                and (module != entry if phase == "first" else module == entry),
                "positive marker module is not the sealed dependency/entry")
        for key, physical in (("module", module), ("main", entry), ("bunMain", entry),
                              ("argv1", entry), ("bun", app / BUN), ("argv0", app / BUN),
                              ("execPath", app / BUN), ("resources", root.parent)):
            meta = physical.stat()
            require(actual["ids"][key] == {"dev": str(meta.st_dev), "ino": str(meta.st_ino)},
                    f"positive physical identity changed: {phase}/{key}")
        if phase != "first":
            launch = actual["launch"]
            require(actual["sameArgvObject"] is True and launch["schema"] == 7
                    and launch["root"] == str(root)
                    and launch["resourcesRoot"] == str(root.parent)
                    and launch["graphSha256"] == boot["graph"]["content_sha256"]
                    and launch["policySha256"] == boot["permissions"]["content_sha256"],
                    "positive entry/Ready is not bound to this sealed graph and policy")
        if phase == "ready":
            require(actual["ready"] is True, "positive Ready marker is absent")
        observed.append(actual)
    nonce = observed[0]["nonce"]
    require(all(row["nonce"] == nonce for row in observed)
            and [int(row["observedAtNs"]) for row in observed]
                == sorted(int(row["observedAtNs"]) for row in observed),
            "positive markers do not belong to one ordered run")
    trace = exact_path(proof["trace"])
    trace_rows = [json.loads(line) for line in
                  pinned_bytes(trace, proof["trace_sha256"], facts.LOG_LIMIT).splitlines()]
    require(len(trace_rows) == proof["trace_rows"] and len(trace_rows) > 1
            and trace_rows[0]["kind"] == "launch" and trace_rows[-1]["kind"] == "complete"
            and all(row["nonce"] == nonce and row["pid"] == bun["pid"]
                    and row["ppid"] == guardian["pid"] for row in trace_rows)
            and trace_rows[0]["graphSha256"] == boot["graph"]["content_sha256"]
            and trace_rows[0]["policySha256"] == boot["permissions"]["content_sha256"],
            "positive trace is not the same completed original run")
    logs = proof["logs"]
    require({"host.stdout.log", "host.stderr.log"} <= set(logs),
            "positive Host log pins are absent")
    for name, digest in logs.items():
        require(Path(name).name == name and name not in (".", ".."),
                "positive log must be a direct receipt sibling")
        pin(exact_path(str(positive.parent / name)), digest)
    require(witness_snapshot(directory, snapshot) == snapshot,
            "positive witness changed during calibration")
    return snapshot, proof["static_receipt_sha256"]

class WitnessObserver:
    """Retain directory and old-file vnode notifications before the Host runs."""
    def __init__(self, directory, expected):
        self.directory = directory
        self.before = witness_snapshot(directory, expected)
        require(self.before == expected, "calibrated positive witness changed before arm")
        self.queue = select.kqueue()
        self.fds = []
        try:
            flags = (select.KQ_NOTE_WRITE | select.KQ_NOTE_DELETE | select.KQ_NOTE_RENAME
                     | select.KQ_NOTE_ATTRIB | select.KQ_NOTE_EXTEND | select.KQ_NOTE_REVOKE)
            changes = []
            for path in [directory, *(directory / name for name in self.before)]:
                fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC | os.O_NONBLOCK)
                self.fds.append(fd)
                if path != directory:
                    meta = os.fstat(fd)
                    require(stat.S_ISREG(meta.st_mode) and
                            (meta.st_dev, meta.st_ino, meta.st_size, meta.st_mtime_ns,
                             meta.st_ctime_ns) == self.before[path.name][:-1],
                            f"witness watch identity changed: {path}")
                changes.append(select.kevent(fd, filter=select.KQ_FILTER_VNODE,
                    flags=select.KQ_EV_ADD | select.KQ_EV_CLEAR, fflags=flags))
            require(not self.queue.control(changes, 0, 0), "witness watch registration failed")
            require(witness_snapshot(directory, self.before) == self.before, "witness changed during arm")
        except BaseException:
            self.close()
            raise

    def assert_quiet(self):
        events = self.queue.control(None, len(self.fds), 0)
        require(not events, f"entry/Ready witness vnode activity: {events}")
        require(witness_snapshot(self.directory, self.before) == self.before, "entry/Ready witness changed")

    def close(self):
        errors = []
        for close in (self.queue.close, *(lambda fd=fd: os.close(fd) for fd in self.fds)):
            try:
                close()
            except OSError as error:
                errors.append(str(error))
        self.fds.clear()
        if errors:
            raise RuntimeError("vnode cleanup: " + "; ".join(errors))

def cleanup_refusal(evidence, app, case, child, watcher, witness, original_failure):
    """Attempt every owned cleanup independently; never mask the primary failure."""
    errors = []
    for name, process in (("host", child), ("watcher", watcher)):
        if process is not None:
            try:
                if process.poll() is None:
                    process.kill()
                process.wait(timeout=5)
            except BaseException as error:
                errors.append(f"{name}: {type(error).__name__}: {error}")
    try:
        witness.close()
    except BaseException as error:
        errors.append(f"vnode observer: {type(error).__name__}: {error}")
    deadline = time.monotonic() + 5
    census = None
    while True:
        try:
            census = security.exact_census(app)
            if not census:
                break
        except BaseException as error:
            census = {"error": f"{type(error).__name__}: {error}"}
        if time.monotonic() >= deadline:
            errors.append("owned/unknown roles not proven retired before cleanup deadline")
            break
        time.sleep(0.05)
    try:
        evidence.record(step=case + "-cleanup", census=census, cleanup_errors=errors,
                        original_failure=original_failure)
    except BaseException as error:
        errors.append(f"cleanup evidence: {type(error).__name__}: {error}")
    if errors and original_failure is None:
        raise RuntimeError("; ".join(errors))

def compile_existing_watcher(evidence, source):
    # Single owner: extract the exact existing Swift watcher, do not fork its
    # implementation or change stock three-leaf launch-facts acceptance.
    owner = source / "crates/keld-host/tests/no_flag/macos/support/admission.rs"
    text = owner.read_text(encoding="utf-8")
    match = re.search(r'^const NATIVE_ABSENCE_SOURCE: &str = r#"(.*?)"#;$', text, re.S | re.M)
    require(match is not None, "existing native absence watcher source not found")
    swift = evidence.root / "native-absence.swift"
    swift.write_text(match.group(1), encoding="utf-8")
    executable = evidence.root / "native-absence"
    evidence.command("compile-existing-native-absence", [
        "/usr/bin/xcrun", "swiftc", "-O", str(swift), "-o", str(executable)], timeout=120)
    evidence.record(step="native-absence-owner", owner=str(owner),
                    owner_sha256=smoke.file_hash(owner), source_sha256=smoke.file_hash(swift),
                    executable_sha256=smoke.file_hash(executable))
    return executable

def wait_stopped(child):
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        require(child.poll() is None, "suspended wrapper exited before observation")
        state = subprocess.run(["/bin/ps", "-o", "state=", "-p", str(child.pid)],
                               capture_output=True, text=True, timeout=3)
        if state.returncode == 0 and state.stdout.strip().startswith("T"):
            return smoke.native_process_birth(child.pid)
    raise RuntimeError("wrapper did not stop before exec")

class SessionCensus:
    """The `kb-*` session directories that existed before the Host's process.

    Python twin of the Rust `SessionDirCensus`: a directory with the Host's PID
    prefix is evidence of a started session unless it is one of these objects.
    """
    def __init__(self, roots):
        self.roots = [str(root) for root in roots]
        paths = []
        for index, root in enumerate(self.roots):
            try:
                names = os.listdir(root)
            except FileNotFoundError:
                require(index > 0, f"session root is absent: {root}")
                continue
            # An unlisted name is no exemption, so the watcher reports it.
            paths += [f"{root}/{name}" for name in names
                      if name.startswith("kb-") and name.isprintable()]
        # stat(1) prints whole nanoseconds; Python rounds a birth time.
        listed = "" if not paths else subprocess.run(
            ["/usr/bin/stat", "-f", "%HT|%d %i %Fc %FB|%N", *paths], capture_output=True,
            text=True, errors="surrogateescape", timeout=10).stdout
        self.existing = set()
        for line in listed.splitlines():
            kind, key, path = line.split("|", 2)
            if kind == "Directory":
                numbers = " ".join(str(int(part)) for part in re.split("[ .]", key))
                self.existing.add(f"{numbers} {path.rsplit('/', 1)[1]}")

    def watcher_arguments(self, pid):
        """Roots, then the prelaunch objects named for this reused PID."""
        baseline = sorted(key for key in self.existing
                          if key.split(" ", 6)[6].startswith(f"kb-{pid:x}-"))
        return [str(len(self.roots)), *self.roots, *baseline]

def session_roots():
    # The Host receives no TMPDIR, so its first root is the per-user one.
    user = os.confstr(65537)  # _CS_DARWIN_USER_TEMP_DIR
    require(bool(user), "per-user temporary directory is unavailable")
    return [user, "/tmp", "/var/tmp"]

def observe_stopped_child(child, watcher, watcher_output, timeout):
    """Python twin of the Rust `observe_owned_stopped_child`.

    The child resumes only after the watcher's READY. It is not reaped, so its
    PID cannot be reused, until the watcher acknowledges the final sample by
    echoing this run's token. Returns the child's exit code and what was seen.
    """
    deadline = time.monotonic() + timeout

    def tick(waiting_for):
        code = watcher.poll()
        require(code is None, f"watcher retired before final sample: exit {code}")
        require(time.monotonic() < deadline, f"deadline passed: {waiting_for}")

    exits = select.kqueue()
    try:
        exits.control([select.kevent(child.pid, filter=select.KQ_FILTER_PROC,
            flags=select.KQ_EV_ADD, fflags=select.KQ_NOTE_EXIT)], 0, 0)
        while (seen := watcher_output.read_bytes()) != b"READY\n":
            require(b"READY\n".startswith(seen), f"invalid watcher READY: {seen!r}")
            tick("watcher READY")
            require(not exits.control(None, 1, 0.01), "child exited before READY")
        # The kernel queue reports the exit without reaping: never poll() here.
        child.send_signal(signal.SIGCONT)
        while not exits.control(None, 1, 0.05):
            tick("owned child exit")
        tick("final sample request")
        token = secrets.token_hex(8)
        watcher.stdin.write(f"F{token}\n".encode())
        watcher.stdin.close()
        code = watcher.wait(timeout=max(deadline - time.monotonic(), 0.001))
    finally:
        exits.close()
    lines = watcher_output.read_text(encoding="utf-8").split("\n")
    require(code == 0 and lines[0] == "READY" and lines[-2:] == [f"DONE {token}", ""]
            and not any(line == "DONE" or line.startswith("DONE ") for line in lines[1:-2]),
            f"watcher did not complete this run's final sample: exit {code}, {lines!r}")
    return child.wait(timeout=5), lines[1:-2]

def observe_refusal(evidence, app, case, watcher_exe, directory, markers, hostile_path,
                    positive_snapshot):
    require(not security.exact_census(app), "candidate already has live or unknown processes")
    paths = [evidence.root / "logs" / f"{case}-{name}"
             for name in ("host.stdout", "host.stderr", "native.stdout", "native.stderr")]
    # A broken admission check must not fall into the user's real app data.
    home = evidence.root / (case + "-private-home")
    (home / "Library/Application Support").mkdir(mode=0o700, parents=True)
    home.chmod(0o700)
    env = {"HOME": str(home), "CFFIXED_USER_HOME": str(home),
           "PATH": str(hostile_path) + ":/usr/bin:/bin", "LC_ALL": "C"}
    witness = WitnessObserver(directory, positive_snapshot)
    child = watcher = None
    original_failure = None
    try:
        require(witness.before == positive_snapshot, "calibrated positive witness changed before refusal")
        with paths[0].open("xb") as out, paths[1].open("xb") as err, \
             paths[2].open("xb") as native_out, paths[3].open("xb") as native_err:
            # Same existing boot_admission.rs stop/exec pattern. The watcher
            # samples the stopped PID before this runner resumes it. exec keeps
            # PID/birth; no Keld flag or private environment is supplied.
            census = SessionCensus(session_roots())
            wrapper = ["/bin/sh", "-c", 'kill -STOP $$; exec "$1"',
                       "gh1404-fourth-leaf", str(app / HOST)]
            child = subprocess.Popen(wrapper, cwd="/", env=env, stdin=subprocess.DEVNULL,
                                     stdout=out, stderr=err, close_fds=True)
            birth = wait_stopped(child)
            evidence.record(step=case + "-stopped-before-exec", pid=child.pid,
                            birth=birth, host_argv=[str(app / HOST)], env=env)
            require(smoke.native_process_birth(child.pid) == birth, "stopped PID birth changed")
            watcher = subprocess.Popen(
                [str(watcher_exe), str(child.pid), *census.watcher_arguments(child.pid)],
                stdin=subprocess.PIPE, stdout=native_out, stderr=native_err, close_fds=True)
            code, observed = observe_stopped_child(child, watcher, paths[2], timeout=45)
        stdout, stderr, _, native_stderr = [
            facts.bounded_logs((path,)) for path in paths]
        evidence.record(step=case + "-no-flag-refusal", pid=child.pid, birth=birth,
                        host_exit=code, observer_exit=watcher.returncode, observed=observed,
                        logs={path.name: smoke.file_hash(path) for path in paths})
        require(code > 0, "Host did not return an ordinary nonzero refusal")
        security.refusal_scope(case, code, stdout, stderr)
        require("KELD-CORE-036:" in stderr and LEDGER in stderr,
                "wrong typed code or nonempty startup-resource attempts")
        if case.endswith("remove"):
            # open_relative_file -> target_error: shared target-validation
            # phase, bootstrap kind and ENOENT; the exact single deletion
            # below identifies the leaf even when the OS error omits its path.
            require("staged target validation" in stderr and "installed launch bootstrap:" in stderr
                    and "installed launch bootstrap: ENOENT: No such file or directory." in stderr,
                    "missing leaf did not reach bootstrap open")
        else:
            require("installed launch bootstrap" in stderr and
                    "generated owner bytes differ or changed: keld-installed-runtime-entry.mjs" in stderr,
                    "tamper did not reach exact compiled-owner byte comparison")
        require(not observed and not native_stderr,
                f"native observer failed or saw a resource: {observed!r} {native_stderr!r}")
        require(not any(marker in stdout + stderr for marker in markers),
                "positive dependency/entry/Ready marker appeared in refusal logs")
        witness.assert_quiet()
        remaining = security.exact_census(app)
        require(not remaining, f"owned or unknown process survived: {remaining}")
        return {"case": case, "exit_code": code, "stderr": stderr,
                "native_observation": observed, "startup_resource_attempts": [0, 0, 0],
                "witness_unchanged": True, "owned_processes_after": remaining,
                "observer_scope": "prearmed sampled all-window/direct-child/session census plus vnode and Host ledger"}
    except BaseException as error:
        original_failure = f"{type(error).__name__}: {error}"
        try:
            census = security.exact_census(app)
        except BaseException as census_error:
            census = {"error": str(census_error)}
        try:
            evidence.record(step=case + "-failure-before-cleanup", reason=str(error), census=census)
        except BaseException:
            # A failed evidence sink must not replace the original refusal.
            pass
        raise
    finally:
        cleanup_refusal(evidence, app, case, child, watcher, witness, original_failure)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("source-root", "app", "receipt", "receipt-sha256", "positive-receipt",
                 "positive-receipt-sha256", "positive-static-receipt",
                 "witness-directory", "evidence", "install-root"):
        parser.add_argument("--" + name, required=True)
    parser.add_argument("--positive-log", action="append", required=True,
                        help="one of the three exact marker files pinned by the positive receipt")
    parser.add_argument("--first-marker", required=True)
    parser.add_argument("--entry-marker", required=True)
    parser.add_argument("--ready-marker", required=True)
    args = parser.parse_args()
    require(sys.platform == "darwin" and platform.machine() == "arm64", "arm64 macOS required")
    source, app, receipt, positive, directory = map(exact_path, [
        args.source_root, args.app, args.receipt, args.positive_receipt, args.witness_directory])
    positive_static = exact_path(args.positive_static_receipt)
    sys.path.insert(0, str(source / "crates/keld-host/tests/fixtures"))
    global smoke, security, facts, crashes
    import macos_local_package_acceptance as smoke
    import macos_local_package_security as security
    import macos_local_package_launch_facts as facts
    import macos_local_package_crashes as crashes
    require(app.is_dir() and app.suffix == ".app", "signed original-graph app required")
    require(directory.is_dir() and directory != app and app not in directory.parents,
            "real dedicated witness directory outside signed app required")
    install, output = map(lambda value: Path(value).expanduser(), [args.install_root, args.evidence])
    applications = Path.home() / "Applications"
    require(install.is_absolute() and install.parent == applications
            and applications.resolve(strict=True) == applications, "new immediate ~/Applications child required")
    require(output.is_absolute() and output.parent.resolve(strict=True) == output.parent,
            "canonical existing evidence parent required")
    require(not install.exists() and not output.exists() and install != output
            and install not in output.parents and output not in install.parents,
            "output roots must be new and disjoint")
    require(all(root != protected and root not in protected.parents and protected not in root.parents
                for root in (install, output) for protected in (app, directory, source)),
            "output roots must not overlap source, signed app or witness directory")
    evidence = smoke.Evidence(output)
    result = {"state": "INCOMPLETE", "controls": [],
              "scope": "signed original-graph fourth-leaf refusals only"}
    try:
        record = pinned_json(receipt, args.receipt_sha256, ARTIFACT_RECEIPT_LIMIT)
        require(record["schema"] == 1 and record["artifactClass"] == "local-adhoc", "wrong artifact class")
        baseline = inventory(app)
        signed = {row["path"]: row for row in record["signedApplicationFiles"]}
        require(len(signed) == len(record["signedApplicationFiles"]) and signed == baseline,
                "signed app inventory differs from independently pinned receipt")
        pin(app / HOST, record["finalHostSha256"])
        pin(app / BUN, record["finalBunSha256"])
        info = plistlib.loads((app / INFO).read_bytes())
        require(info["CFBundleExecutable"] == "keld-host" and
                info["KELDLocalBundle"]["bunSha256"] == record["finalBunSha256"], "wrong sealed runtime")
        app_id = info["CFBundleIdentifier"]
        require(record["application"]["id"] == app_id, "signed application ID differs from receipt")
        boot = json.loads((app / BOOT).read_bytes())
        require(boot["schema"] == 6 and boot["graph"]["file"] == "keld.stage-graph.json"
                and boot["graph"]["content_sha256"] == "sha256:" + smoke.file_hash(app / GRAPH)
                and boot["permissions"]["content_sha256"] == "sha256:" + smoke.file_hash(app / POLICY),
                "original graph/policy pins not intact")
        graph = json.loads((app / GRAPH).read_bytes())
        rows = [row for row in graph["files"] if row["path"] == Path(LEAF).name]
        require(len(rows) <= 1, "duplicate fourth leaf in graph")
        if rows:
            require(rows[0]["size"] == baseline[LEAF]["size"] and
                    rows[0]["sha256"] == "sha256:" + baseline[LEAF]["sha256"],
                    "fourth leaf graph row differs from signed bytes")
        require(baseline[LEAF]["kind"] == "file", "graph fourth leaf not a regular file")
        markers = [args.first_marker, args.entry_marker, args.ready_marker]
        require(all(markers) and len(set(markers)) == 3, "three distinct calibrated markers required")
        positive_logs = [exact_path(path) for path in args.positive_log]
        positive_snapshot, static_digest = verify_positive_binding(
            app, record, args.receipt_sha256, positive, args.positive_receipt_sha256, positive_static,
            directory, positive_logs, markers, boot, graph)
        evidence.record(step="exact-positive-inputs", app=str(app), artifact_receipt_sha256=args.receipt_sha256,
                        positive_receipt_sha256=args.positive_receipt_sha256,
                        positive_static_receipt_sha256=static_digest,
                        positive_logs={str(path): smoke.file_hash(path) for path in positive_logs},
                        graph_leaf_rows=rows, boot_sha256=smoke.file_hash(app / BOOT),
                        graph_sha256=smoke.file_hash(app / GRAPH), info_sha256=smoke.file_hash(app / INFO),
                        original_leaf_sha256=baseline[LEAF]["sha256"], markers=markers)
        evidence.command("positive-strict-signature", ["/usr/bin/codesign", "--verify",
                         "--deep", "--strict", "--verbose=2", str(app)], timeout=60)
        require(not security.exact_census(app), "positive app not retired before controls")
        watcher_exe = compile_existing_watcher(evidence, source)
        smoke.new_dir(install)
        hostile_path = evidence.root / "empty-path"
        hostile_path.mkdir(mode=0o700)
        for mutation in ("remove", "tamper"):
            case = "graph-fourth-" + mutation
            copy = install / (case + ".app")
            evidence.command(case + "-copy", ["/usr/bin/ditto", str(app), str(copy)], timeout=120)
            require(inventory(copy) == baseline, "ditto copy differs before mutation")
            leaf = copy / LEAF
            before = leaf.read_bytes()
            if mutation == "remove":
                leaf.unlink()
            else:
                end = before.find(b"*/", 3)
                require(before.startswith(b"/**") and end > 3, "leading generated comment missing")
                offset = next((i for i in range(3, end)
                               if 65 <= before[i] <= 90 or 97 <= before[i] <= 122), None)
                require(offset is not None, "no alphabetic comment byte to mutate")
                after = before[:offset] + bytes([before[offset] ^ 0x20]) + before[offset + 1:]
                require(len(after) == len(before) and after != before, "tamper must be same-size")
                leaf.write_bytes(after)
            mutated = inventory(copy)
            require(only_changes(baseline, mutated, [LEAF]) == {LEAF}, "mutation not isolated")
            # Outer only: no --deep during signing. Nested Bun is unchanged.
            evidence.command(case + "-outer-resign", ["/usr/bin/codesign", "--sign", "-", "--force",
                             "--timestamp=none", "--identifier", app_id, str(copy)], timeout=60)
            evidence.command(case + "-strict-signature", ["/usr/bin/codesign", "--verify",
                             "--deep", "--strict", "--verbose=2", str(copy)], timeout=60)
            signed_mutation = inventory(copy)
            # codesign can rewrite the main executable's signature and resource seal.
            only_changes(mutated, signed_mutation, [HOST, SEAL])
            require(signed_mutation.get(LEAF) == mutated.get(LEAF), "resigning changed mutation")
            for relative in (BOOT, GRAPH, INFO, BUN, POLICY):
                require(signed_mutation[relative] == baseline[relative], f"pin changed: {relative}")
            row = observe_refusal(evidence, copy, case, watcher_exe, directory, markers,
                                  hostile_path, positive_snapshot)
            row.update(original_sha256=baseline[LEAF]["sha256"],
                       mutated_leaf=signed_mutation.get(LEAF), outer_signature_valid=True,
                       unchanged_pins={relative: baseline[relative]["sha256"]
                                       for relative in (BOOT, GRAPH, INFO, BUN, POLICY)})
            require(inventory(copy) == signed_mutation, "refusal changed the signed mutation")
            result["controls"].append(row)
            evidence.record(step="fourth-leaf-refusal", **row)
            evidence.write_result(result)
        require(inventory(app) == baseline, "positive source app changed")
        require(witness_snapshot(directory, positive_snapshot) == positive_snapshot, "calibrated positive witness changed")
        result["state"] = "PASS"
        evidence.write_result(result)
        print(json.dumps(result, indent=2))
        return 0
    except BaseException as error:
        result.update(state="FAIL", reason=f"{type(error).__name__}: {error}")
        evidence.write_result(result)
        print(json.dumps(result, indent=2), file=sys.stderr)
        return 1

if __name__ == "__main__":
    sys.exit(main())
