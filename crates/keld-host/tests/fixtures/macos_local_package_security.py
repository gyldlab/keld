#!/usr/bin/env python3
"""Real installed-bundle refusal controls; consumes a separately passing smoke run.

The original app and installed copy are never modified. Every mutation uses a new
owned copy. A valid signature is explicitly required for semantic controls, so a
broken seal cannot explain refusal in a validly re-signed copy. Generic rows
do not establish which admission check caused the refusal.
"""

from __future__ import annotations

import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import plistlib
import re
import shlex
import shutil
import stat
import subprocess
import sys
import time

import macos_local_package_acceptance as smoke


def exact_census(root: Path) -> list[dict[str, object]]:
    result = []
    for pid, ppid, started, command in smoke.process_rows():
        # Match executable names, not substrings such as macOS .bundle paths.
        # An explicit owned path is also a candidate even if the name is obscured.
        if not re.search(r"(?:^|/|\s)(?:keld-host|bun)(?:$|\s)", command) and str(root) + "/" not in command:
            continue
        try:
            native_pid, native_ppid, uid, sec, usec, executable = smoke.native_process_identity(pid)
            smoke.require(native_pid == pid and native_ppid == ppid,
                          "candidate changed PID/parent during census")
        except (RuntimeError, OSError):
            executable = None
        if executable is None:
            try:
                if smoke.definitely_exited(pid):
                    continue
            except OSError:
                pass  # Failed observation is not proof that the candidate exited.
            # Keep uncertainty in the census so both the cleanup check and its
            # failure report fail closed without claiming this PID is owned.
            result.append({"pid": pid, "ppid": ppid, "started": started,
                           "executable": None, "identity": "unknown"})
        elif Path(executable).is_relative_to(root):
            result.append({"pid": pid, "ppid": native_ppid, "uid": uid,
                           "started": f"{sec}.{usec:06d}", "executable": executable})
    return result


def update_plist(app: Path, change) -> None:
    leaf = app / "Contents/Info.plist"
    value = plistlib.loads(leaf.read_bytes())
    change(value)
    leaf.write_bytes(plistlib.dumps(value, fmt=plistlib.FMT_XML, sort_keys=False))


def mutate(app: Path, kind: str) -> bool:
    """Return whether a semantic mutation needs an outer signature refreshed."""
    root = app / "Contents/Resources/app"
    if kind == "modified-resource":
        with (root / "src/acceptance-resource.txt").open("ab") as file:
            file.write(b"UNSIGNED CHANGE\n")
    elif kind == "missing-entry":
        (root / "src/main.ts").unlink()
    elif kind == "missing-bun":
        (app / "Contents/Helpers/bun").unlink()
    elif kind == "modified-bun":
        with (app / "Contents/Helpers/bun").open("r+b") as file:
            file.seek(4096)
            original = file.read(1)
            smoke.require(len(original) == 1, "runtime mutation offset missing")
            file.seek(4096)
            file.write(bytes([original[0] ^ 1]))
    elif kind == "bun-not-executable":
        (app / "Contents/Helpers/bun").chmod(0o644)
    elif kind == "host-not-executable":
        (app / "Contents/MacOS/keld-host").chmod(0o644)
    elif kind == "missing-local-record":
        update_plist(app, lambda value: value.pop("KELDLocalBundle"))
        return True
    elif kind == "unknown-local-field":
        update_plist(app, lambda value: value["KELDLocalBundle"].update(extra="not-admitted"))
        return True
    elif kind == "wrong-runtime-pin":
        update_plist(app, lambda value: value["KELDLocalBundle"].update(bunTreeSha256="00" * 32))
        return True
    elif kind == "wrong-boot-pin":
        update_plist(app, lambda value: value["KELDLocalBundle"].update(bootSha256="00" * 32))
        return True
    elif kind == "resigned-extra-helper":
        extra = app / "Contents/Helpers/extra"
        extra.write_bytes(b"#!/bin/sh\n")
        extra.chmod(0o755)
        subprocess.run(["/usr/bin/codesign", "--sign", "-", str(extra)], check=True, capture_output=True)
        return True
    elif kind == "resigned-extra-resource":
        (app / "Contents/Resources/extra.txt").write_bytes(b"not in the package\n")
        return True
    elif kind == "resigned-host-in-app":
        shutil.copyfile(app / "Contents/MacOS/keld-host", root / "keld-host")
        return True
    elif kind == "invalid-app-identifier":
        update_plist(app, lambda value: value.update(CFBundleIdentifier="dev..invalid"))
        return True
    elif kind == "strict-rehashed-policy":
        policy = root / "keld.permissions.jsonc"
        policy.write_bytes(b'{"profile":"strict"}\n')
        boot = root / "keld.boot.json"
        value = json.loads(boot.read_bytes())
        value["permissions"]["content_sha256"] = "sha256:" + smoke.file_hash(policy)
        boot.write_text(json.dumps(value, separators=(",", ":")) + "\n")
        update_plist(app, lambda info: info["KELDLocalBundle"].update(bootSha256=smoke.file_hash(boot)))
        return True
    elif kind == "duplicate-local-key":
        leaf = app / "Contents/Info.plist"
        text = leaf.read_text()
        needle = "<key>schema</key><integer>2</integer>"
        smoke.require(text.count(needle) == 1, "unexpected producer XML shape")
        leaf.write_text(text.replace(needle, needle + needle))
        return True
    elif kind not in ("dev-lease-stdin-v1", "dev-lease-invalid", "unauthenticated-guardian"):
        raise RuntimeError("unknown mutation case")
    return False


# Stable phase/detail predicates from the current installed admission owner.
# The unsigned cases may be refused by the signature or an earlier file check.
EXACT_BOUNDARIES = {
    "wrong-runtime-pin": ("bundled Bun digest", "the opened Bun bytes differ from the sealed bunTreeSha256"),
    "bun-not-executable": ("bundled Bun", "exact POSIX mode 0755"),
    "invalid-app-identifier": ("local application id", "authenticated app id is not canonical"),
    "unauthenticated-guardian": ("macOS guardian liveness descriptor validation", "host-liveness descriptor is not a pipe"),
    "wrong-boot-pin": ("boot descriptor", "the opened boot file differs from the sealed bootSha256"),
    "missing-local-record": ("sealed Info.plist", "local bundle record is missing or is not a dictionary"),
    "unknown-local-field": ("sealed Info.plist", "unknown local bundle field"),
    "duplicate-local-key": ("sealed Info.plist", "empty, invalid or duplicate metadata key"),
    "resigned-extra-helper": ("bundle layout", "unexpected item Contents/Helpers/extra"),
    "resigned-extra-resource": ("bundle layout", "unexpected item Contents/Resources/extra.txt"),
    "resigned-host-in-app": ("bundle layout", "unexpected item Contents/Resources/app/keld-host"),
    "dev-lease-stdin-v1": ("local bundle lease admission", "an installed local application cannot acquire a developer-stage lease"),
    "dev-lease-invalid": ("local bundle lease admission", "an installed local application cannot acquire a developer-stage lease"),
}
TYPED_DIAGNOSTIC = re.compile(r"^KELD-[A-Z][A-Z0-9-]*[0-9]{3}:")


def refusal_scope(kind: str, status: int, stdout: str, stderr: str) -> str:
    smoke.require(status > 0, f"{kind}: no ordinary nonzero refusal")
    smoke.require("KELD-CORE-" in stderr or "KELD-GUARD-" in stderr or "KELD-GUARD008:" in stderr,
                  f"{kind}: no typed refusal: {stderr[-2000:]}")
    if kind == "strict-rehashed-policy":
        smoke.require("KELD-GUARD008:" in stderr
                      and "required strict primitive" in stderr
                      and "[startup-resource-attempts listener=0 child=0 window=0]" in stderr,
                      "Strict must fail at the existing pre-resource Guard boundary")
    smoke.require("ipc-echo ok:" not in stdout + stderr, f"{kind}: application main ran")
    if kind in EXACT_BOUNDARIES:
        phase, detail = EXACT_BOUNDARIES[kind]
        lines = [line for line in stderr.splitlines() if TYPED_DIAGNOSTIC.match(line)]
        code, boundary = "KELD-CORE-036:", f"failed during {phase} — "
        if kind == "unauthenticated-guardian":
            code, boundary = "KELD-CORE-037:", f"KELD-RUNTIME-003: prepared child lifecycle {boundary}"
        smoke.require(len(lines) == 1 and lines[0].startswith(code)
                      and boundary in lines[0] and detail in lines[0],
                      f"{kind}: no unique expected terminal admission diagnostic")
        return "exact_boundary"
    return "strict_pre_resource" if kind == "strict-rehashed-policy" else "generic_non_success"


def refusal(evidence: smoke.Evidence, app: Path, kind: str, hostile_path: Path) -> dict[str, object]:
    host = app / "Contents/MacOS/keld-host"
    app_root = app / "Contents/Resources/app"
    environment = {"HOME": str(Path.home()), "PATH": str(hostile_path) + ":/usr/bin:/bin"}
    arguments = [str(host)]
    pipe_read = pipe_write = None
    before_flags = None
    if kind.startswith("dev-lease-"):
        environment["KELD_DEV_LEASE"] = "stdin-v1" if kind.endswith("stdin-v1") else "not-a-lease"
        pipe_read, pipe_write = os.pipe()
        before_flags = fcntl.fcntl(pipe_read, fcntl.F_GETFL)
    if kind == "unauthenticated-guardian":
        entry = app_root / "src/main.ts"
        info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
        identity = entry.stat()
        arguments += [smoke.ROLE_ARG, str(app_root), "src/main.ts", str(identity.st_dev),
                      str(identity.st_ino), "0", "local-bundle-v1",
                      info["KELDLocalBundle"]["bunTreeSha256"], smoke.file_hash(app_root / "keld.boot.json"),
                      smoke.file_hash(app_root / "keld.permissions.jsonc")]
    try:
        if kind == "host-not-executable":
            try:
                child = subprocess.Popen(arguments, cwd="/", env=environment,
                                         stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                         stderr=subprocess.DEVNULL)
            except PermissionError:
                evidence.record(step=kind, outcome="OS_EXECUTE_PERMISSION_REFUSAL")
                return {"case": kind, "pass": True, "oracle_scope": "os_execute_permission",
                        "oracle": "PermissionError before execution"}
            child.kill()
            child.wait(timeout=5)
            raise RuntimeError("non-executable Host unexpectedly started")
        status, stdout, stderr = evidence.command(
            kind + "-launch", arguments, cwd=Path("/"), env=environment,
            stdin=pipe_read, timeout=15, expect_success=False)
        oracle_scope = refusal_scope(kind, status, stdout, stderr)
        if pipe_read is not None:
            actual_flags = fcntl.fcntl(pipe_read, fcntl.F_GETFL)
            smoke.require(actual_flags == before_flags,
                          "installed dev-lease refusal changed inherited pipe status flags")
            evidence.record(step=kind + "-unchanged-pipe", before=before_flags, after=actual_flags)
        observed = exact_census(app)
        smoke.require(not observed, f"{kind}: executable survived or candidate identity is unverified: {observed}")
        return {"case": kind, "pass": True, "exit_code": status, "stderr": stderr,
                "oracle_scope": oracle_scope,
                "owned_processes_after": observed}
    finally:
        for descriptor in (pipe_read, pipe_write):
            if descriptor is not None:
                os.close(descriptor)


def accepted_source(accepted: Path, prior: dict[str, object]) -> tuple[Path, dict, str]:
    smoke.require(prior.get("state") == "PASS" and prior.get("evidence") == str(accepted)
                  and prior.get("installed_lifecycle_verified") is True
                  and prior.get("native_quit_accepted") is True,
                  "a separately passing installed and relocated lifecycle is required")
    root = Path(prior["installed_root"])
    app = Path(prior["installed_app"])
    built = accepted / "artifacts" / (smoke.APP_NAME + ".app")
    receipt_path = accepted / "artifacts" / "artifact-receipt.json"
    dmg = accepted / "artifacts" / (smoke.APP_NAME + ".dmg")
    smoke.require(root.is_absolute() and root.parent == Path.home() / "Applications"
                  and app == root / "relocated" / "Renamed-Installed-Hello.app"
                  and app.resolve(strict=True) == app and app.is_dir(),
                  "selected app is not the exact relocated installed copy")
    smoke.require(prior["app"] == str(built) and prior["receipt"] == str(receipt_path)
                  and prior["dmg"] == str(dmg),
                  "published paths differ from the accepted evidence")
    launches = prior.get("launches")
    smoke.require(isinstance(launches, list) and len(launches) == 2,
                  "installed and relocated launches are required")
    for row, phase, path in zip(launches, ("installed", "relocated"),
                                (root / built.name, app)):
        smoke.require(row["phase"] == phase and row["app"] == str(path)
                      and row["native_quit"]["state"] == "ACCEPTED"
                      and row["host_exit"]["exit_code"] == 0
                      and all(row.get(key) is True for key in (
                          "ready_echo_before_quit", "application_quit_reply",
                          "unsignaled_retirement", "signed_inventory_unchanged")),
                      "incomplete accepted installed lifecycle")
    smoke.require(receipt_path.is_file() and not receipt_path.is_symlink()
                  and dmg.is_file() and not dmg.is_symlink(),
                  "accepted receipt or DMG missing")
    data = receipt_path.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    smoke.require(digest == prior.get("receipt_sha256"),
                  "receipt differs from the passing lifecycle")
    receipt = json.loads(data)
    smoke.require(receipt.get("schema") == 1 and receipt.get("target") == "macos-arm64"
                  and receipt.get("artifactClass") == "local-adhoc"
                  and receipt["application"]["id"] == prior["application_id"]
                  and receipt["dmgSha256"] == smoke.file_hash(dmg),
                  "receipt identity or DMG differs from accepted installation")
    smoke.require_signed_inventory(app, receipt.get("signedApplicationFiles"))
    rows = {row["path"]: row for row in receipt["signedApplicationFiles"]}
    smoke.require(rows["Contents/MacOS/keld-host"]["sha256"] == receipt["finalHostSha256"]
                  and rows["Contents/Helpers/bun"]["sha256"] == receipt["finalBunSha256"]
                  == receipt["inputBun"]["file"]["sha256"],
                  "receipt executable pins differ from the accepted signature inventory")
    return app, receipt, digest


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--accepted-evidence", required=True)
    parser.add_argument("--evidence", required=True)
    args = parser.parse_args()
    smoke.require(sys.platform == "darwin", "actual native macOS is required")
    accepted = Path(args.accepted_evidence)
    prior = json.loads((accepted / "result.json").read_text())
    app, receipt, receipt_sha256 = accepted_source(accepted, prior)
    expected_inventory = receipt["signedApplicationFiles"]
    expected_host = receipt["finalHostSha256"]
    evidence = smoke.Evidence(Path(args.evidence))
    evidence.command("accepted-relocated-signature",
                     ["/usr/bin/codesign", "--verify", "--deep", "--strict", str(app)])
    evidence.record(step="accepted-relocated-source", app=str(app),
                    receipt_sha256=receipt_sha256, members=len(expected_inventory))
    variants = evidence.root / "owned-variants"
    variants.mkdir(mode=0o700)
    hostile_path = evidence.root / "hostile-path"
    hostile_path.mkdir(mode=0o700)
    marker = evidence.root / "UNAUTHORIZED_PATH_BUN_EXECUTED"
    replacement = hostile_path / "bun"
    replacement.write_text("#!/bin/sh\nprintf 'unexpected\\n' > " + shlex.quote(str(marker)) + "\nexit 90\n")
    replacement.chmod(0o755)
    results: list[dict[str, object]] = []
    try:
        cases = ["modified-resource", "missing-entry", "missing-bun", "modified-bun",
                 "bun-not-executable", "host-not-executable", "missing-local-record",
                 "unknown-local-field", "wrong-runtime-pin", "wrong-boot-pin",
                 "resigned-extra-helper", "resigned-extra-resource", "resigned-host-in-app", "invalid-app-identifier",
                 "strict-rehashed-policy", "duplicate-local-key", "dev-lease-stdin-v1",
                 "dev-lease-invalid", "unauthenticated-guardian"]
        for kind in cases:
            copied = variants / (kind + ".app")
            evidence.command(kind + "-copy", ["/usr/bin/ditto", str(app), str(copied)])
            owned_inode = copied.stat().st_ino
            smoke.require_signed_inventory(copied, expected_inventory)
            re_sign = mutate(copied, kind)
            if re_sign:
                evidence.command(kind + "-sign", ["/usr/bin/codesign", "--sign", "-", "--force",
                                                   "--timestamp=none", str(copied)])
            intact = kind not in ("modified-resource", "missing-entry", "missing-bun", "modified-bun")
            status, _, _ = evidence.command(kind + "-signature",
                ["/usr/bin/codesign", "--verify", "--deep", "--strict", str(copied)],
                expect_success=False)
            smoke.require((status == 0) == intact, f"{kind}: signature control did not establish intended state")
            row = refusal(evidence, copied, kind, hostile_path)
            smoke.require(not marker.exists(), f"{kind}: inherited PATH selected unauthorized Bun")
            results.append({**row, "signature_valid": intact, "outer_resigned": re_sign})
            evidence.record(step="refusal-observed", **results[-1])
            smoke.require(copied.lstat().st_ino == owned_inode and not copied.is_symlink()
                          and copied.parent == variants, "owned disposable copy identity changed")
            shutil.rmtree(copied)
        smoke.require_signed_inventory(app, expected_inventory)
        result = {"state": "PASS", "scope": ("installed Host non-success observations; exact boundaries "
                      "are recorded for supported re-signed cases, Strict and OS execution permission"),
                  "source_app": str(app), "source_host_sha256": expected_host,
                  "source_receipt_sha256": receipt_sha256,
                  "controls": results, "unrun": "authenticated denied capability, Bun/Host crash matrix, original draw.io and second Mac"}
        evidence.write_result(result)
        print(json.dumps({"state": "PASS", "controls": len(results), "evidence": str(evidence.root)}))
        return 0
    except BaseException as error:
        evidence.write_result({"state": "FAIL", "controls_completed": results,
                               "reason": f"{type(error).__name__}: {error}",
                               "remaining_census": exact_census(variants)})
        print(str(error), file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
