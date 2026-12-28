#!/usr/bin/env python3
"""Changed copies of one signed application with a file list must not start.

Such an application skips Apple's check of every resource, so each refusal here
must come from Keld's own chain of digests. Every row names the check that has to
refuse. The given application is never changed.

  python3 -B crates/keld-host/tests/fixtures/macos_graph_package_security.py APP
"""

from __future__ import annotations

import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tempfile
import time

import macos_local_package_security as security

STARTED = "bound primary"


def append(path: Path) -> None:
    with path.open("ab") as file:
        file.write(b" ")


def flip(path: Path) -> None:
    with path.open("r+b") as file:
        file.seek(path.stat().st_size // 2)
        byte = file.read(1)
        file.seek(-1, os.SEEK_CUR)
        file.write(bytes([byte[0] ^ 1]))


def finder(contents: Path) -> None:
    for folder in (".", "MacOS", "Helpers", "Resources", "Resources/app"):
        (contents / folder / ".DS_Store").write_bytes(b"x")
    (contents.parent / "Icon\r").write_bytes(b"")


def plist(contents: Path, change) -> None:
    path = contents / "Info.plist"
    value = plistlib.loads(path.read_bytes())
    change(value)
    path.write_bytes(plistlib.dumps(value, sort_keys=False))


# name, change, sign again, what the output must contain
CASES = [
    ("untouched", lambda c: None, False, STARTED),
    ("Finder's own files", finder, False, STARTED),
    ("Info.plist changed", lambda c: append(c / "Info.plist"), False, "local running signature"),
    ("Host byte", lambda c: flip(c / "MacOS/keld-host"), False, "HostAndMetadata"),
    ("Bun byte", lambda c: flip(c / "Helpers/bun"), False, "bunTreeSha256"),
    ("boot file", lambda c: append(c / "Resources/app/keld.boot.json"), False, "bootSha256"),
    ("permissions", lambda c: append(c / "Resources/app/keld.permissions.jsonc"), False,
     "permission identity"),
    ("file list", lambda c: append(c / "Resources/app/keld.stage-graph.json"), False, "graph digest"),
    ("application file", lambda c: append(c / "Resources/app/package.json"), False, "file size"),
    ("extra application file", lambda c: append(c / "Resources/app/x.js"), False, "unlisted"),
    ("empty folder", lambda c: (c / "Resources/app/x").mkdir(), False, "unlisted directory"),
    ("missing application file", lambda c: (c / "Resources/app/package.json").unlink(), False,
     "missing"),
    ("Host inside app", lambda c: shutil.copy(c / "MacOS/keld-host", c / "Resources/app/keld-host"),
     False, "bundle layout"),
    ("extra resource", lambda c: append(c / "Resources/x.txt"), False, "bundle layout"),
    ("extra folder", lambda c: (c / "Frameworks").mkdir(), False, "bundle layout"),
    ("Apple's list missing", lambda c: (c / "_CodeSignature/CodeResources").unlink(), False,
     "CodeResources"),
    ("extra resource, signed again", lambda c: append(c / "Resources/x.txt"), True, "bundle layout"),
    ("application file, signed again", lambda c: append(c / "Resources/app/package.json"), True,
     "file size"),
    ("Bun digest, signed again",
     lambda c: plist(c, lambda v: v["KELDLocalBundle"].update(bunTreeSha256="00" * 32)), True,
     "bunTreeSha256"),
]


def start(app: Path, home: Path, log: Path, expected: str) -> tuple[str, bool]:
    (home / "Library/Application Support").mkdir(parents=True)
    status = None
    with log.open("wb") as output:
        host = subprocess.Popen([app / "Contents/MacOS/keld-host"], cwd="/", stdin=subprocess.DEVNULL,
                                stdout=output, stderr=output,
                                env={"HOME": str(home), "PATH": "/usr/bin:/bin"})
        try:
            # The first start of a new copy can wait several seconds for macOS.
            if expected == STARTED:
                deadline = time.monotonic() + 40
                while host.poll() is None and time.monotonic() < deadline:
                    if STARTED in log.read_text(errors="replace"):
                        break
                    time.sleep(0.05)
            else:
                # A refusal must exit on its own, not leave a hung Host that
                # happened to print the expected diagnostic.
                try:
                    status = host.wait(timeout=40)
                except subprocess.TimeoutExpired:
                    pass
        finally:
            if host.poll() is None:
                host.kill()
            host.wait(timeout=5)
    for _ in range(100):
        if not security.exact_census(app):
            text = log.read_text(errors="replace")
            passed = expected in text and (
                expected == STARTED or (status is not None and status > 0 and STARTED not in text))
            if expected != STARTED and not passed:
                text += f"\nNatural Host refusal exit: {status!r} (None means timeout)"
            return text, passed
        time.sleep(0.05)
    raise RuntimeError(f"a process of {app} outlived its Host")


def main() -> int:
    source = Path(sys.argv[1]).resolve(strict=True)
    cases = list(CASES)
    if (source / "Contents/Resources/app.icns").exists():
        cases.append(("icon", lambda c: flip(c / "Resources/app.icns"), False, "iconSha256"))
    failed = 0
    with tempfile.TemporaryDirectory(prefix="keld-changed-") as root:
        for index, (name, change, sign, expected) in enumerate(cases):
            folder = Path(root).resolve() / str(index)
            app = folder / source.name
            folder.mkdir()
            subprocess.run(["/bin/cp", "-Rc", source, folder], check=True)
            change(app / "Contents")
            if sign:
                subprocess.run(["/usr/bin/codesign", "--sign", "-", "--force", "--timestamp=none", app],
                               check=True, capture_output=True)
            output, passed = start(app, folder / "home", folder / "log", expected)
            failed += not passed
            print("PASS" if passed else "FAIL", "|", name, "" if passed else f"| {output[-600:]}", flush=True)
            shutil.rmtree(folder)
    print(f"{len(cases) - failed} of {len(cases)} passed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
