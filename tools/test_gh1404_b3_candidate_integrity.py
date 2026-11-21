"""Mutation controls for a source-only B-3 archive/installed-lock receipt."""

import base64
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest


SOURCE = Path(__file__).resolve().parents[1]
VERIFIER = SOURCE / "tools/gh1404_b3_candidate_integrity.py"
SELECTED = "46b47a8596e49640e789d40bb6ce38544b20692a"


def packed(name, version, dependencies, extras=None):
    files = {
        "package.json": (json.dumps({
            "name": name, "version": version, "dependencies": dependencies,
        }) + "\n").encode(),
        "entry.js": b"export const provenance = 'candidate';\n",
    }
    files.update(extras or {})
    output = io.BytesIO()
    with tarfile.open(fileobj=output, mode="w:gz") as archive:
        for path, data in sorted(files.items()):
            info = tarfile.TarInfo("package/" + path)
            info.size = len(data)
            info.mode = 0o644
            archive.addfile(info, io.BytesIO(data))
    return output.getvalue(), files


class CandidateIntegrityTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="gh1404-b3-integrity-")
        self.addCleanup(self.temp.cleanup)
        root = Path(self.temp.name)
        self.project = root / "project"
        self.repro = root / "second"
        self.project.mkdir()
        self.repro.mkdir()
        self.source = SOURCE
        (self.project / "vendor").mkdir()
        source_manifest = SOURCE / "crates/keld-cli/tests/fixtures/gh1404-minimal-app/package.json"
        shutil.copyfile(source_manifest, self.project / "package.json")
        self.manifest = json.loads(source_manifest.read_text())
        version = {
            n: json.loads((SOURCE / "packages/@keld" / n / "package.json").read_text())["version"]
            for n in ("api", "kipc", "electron")
        }
        node = json.loads((SOURCE / "packages/@keld/electron/package.json").read_text())[
            "dependencies"
        ]["@types/node"]
        self.specs = [
            ("api", "node_modules/@keld/api", "@keld/api", version["api"],
             {"@keld/kipc": version["kipc"]}),
            ("kipc", "node_modules/@keld/kipc", "@keld/kipc", version["kipc"], {}),
            ("electron", "node_modules/electron", "@keld/electron", version["electron"],
             {"@keld/api": version["api"], "@keld/kipc": version["kipc"], "@types/node": node}),
            ("types-node", "node_modules/@types/node", "@types/node", node,
             {"undici-types": "~8.3.0"}),
            ("undici-types", "node_modules/undici-types", "undici-types", "8.3.0", {}),
        ]
        self.lock = {
            "name": self.manifest["name"],
            "version": self.manifest["version"],
            "lockfileVersion": 3,
            "requires": True,
            "packages": {"": {
                "name": self.manifest["name"], "version": self.manifest["version"],
                "dependencies": self.manifest["dependencies"],
            }},
        }
        for spec in self.specs:
            self._replace_package(spec)
        self._write_lock()

    def _replace_package(self, spec, extras=None):
        short, location, name, version, deps = spec
        prefix = "keld-" + short if short in {"api", "kipc", "electron"} else short
        filename = f"{prefix}-{version}.tgz"
        archive, entries = packed(name, version, deps, extras)
        (self.project / "vendor" / filename).write_bytes(archive)
        (self.repro / filename).write_bytes(archive)
        installed = self.project / location
        for relative, payload in entries.items():
            path = installed / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(payload)
            path.chmod(0o644)
        self.lock["packages"][location] = {
            "name": name,
            "version": version,
            "resolved": "file:vendor/" + filename,
            "integrity": "sha512-" + base64.b64encode(hashlib.sha512(archive).digest()).decode(),
            **({"dependencies": deps} if deps else {}),
        }

    def _write_lock(self):
        (self.project / "package-lock.json").write_text(json.dumps(self.lock, indent=2) + "\n")

    def check(self, expected_ok, message=""):
        result = subprocess.run(
            [sys.executable, str(VERIFIER), "--source-root", str(self.source),
             "--selected-revision", SELECTED, "--candidate-root", str(self.project),
             "--repro-dir", str(self.repro)],
            check=False, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        )
        self.assertEqual(result.returncode == 0, expected_ok, result.stderr + result.stdout)
        if message:
            self.assertIn(message, result.stderr + result.stdout)
        return result

    def isolated_selected_source(self):
        # A separate Git repository with shared read-only object storage avoids
        # registering or mutating another worker's Git worktree/index.
        checkout = Path(self.temp.name) / "immutable-source-fixture"
        commands = [
            ["git", "clone", "--shared", "--no-checkout", str(SOURCE), str(checkout)],
            ["git", "-C", str(checkout), "sparse-checkout", "init", "--cone"],
            [
                "git", "-C", str(checkout), "sparse-checkout", "set",
                "packages/@keld", "crates/keld-cli/tests/fixtures/gh1404-minimal-app",
            ],
            ["git", "-C", str(checkout), "checkout", "--detach", SELECTED],
        ]
        for command in commands:
            result = subprocess.run(command, capture_output=True, text=True, check=False)
            self.assertEqual(result.returncode, 0, result.stderr)
        self.source = checkout

    def test_refuses_uncommitted_post_selected_build_fixture(self):
        self.isolated_selected_source()
        changed = self.source / "crates/keld-cli/tests/fixtures/gh1404-minimal-app/keld.build.ts"
        with changed.open("a", encoding="utf8") as writer:
            writer.write("\n// independently unapproved source modification\n")
        self.check(False, "selected source fixture")

    def test_refuses_matching_modified_source_and_candidate_package(self):
        self.isolated_selected_source()
        selected = self.source / "crates/keld-cli/tests/fixtures/gh1404-minimal-app/package.json"
        content = json.loads(selected.read_text("utf8"))
        content["reviewerUnapprovedField"] = "foreign"
        modified = json.dumps(content, indent=2) + "\n"
        selected.write_text(modified, encoding="utf8")
        (self.project / "package.json").write_text(modified, encoding="utf8")
        self.check(False, "selected source fixture")

    def test_healthy_sealed_candidate(self):
        result = self.check(True)
        self.assertIn("UNQUALIFIED_SOURCE_ONLY", result.stdout)

    def test_core_provider_fingerprint_matches_pinned_two_file_vector(self):
        # Reference vector from the Core graph contract: SHA256 of each
        # sorted relative path + NUL + decimal size + NUL + raw SHA256 + NUL.
        # The two-file test KIPC fixture has no archive-local metadata noise.
        actual = json.loads(self.check(True).stdout)
        kipc = next(p for p in actual["packages"] if p["name"] == "@keld/kipc")
        self.assertEqual(
            kipc["candidateCoreUnpackedTreeSha256"],
            "3bff413379d590bd7a7267613a6a19d8d1ea3d87f4313bfe4c506e9a1fdad2b2",
        )
        self.assertEqual(actual["status"], "UNQUALIFIED_SOURCE_ONLY")

    def test_self_consistent_unapproved_archive_changes_candidate_core_fingerprint(self):
        baseline = json.loads(self.check(True).stdout)
        baseline_kipc = next(p for p in baseline["packages"] if p["name"] == "@keld/kipc")
        spec = next(row for row in self.specs if row[0] == "kipc")
        self._replace_package(
            spec,
            {"entry.js": b"export const provenance = 'unqualified variant';\n"},
        )
        self._write_lock()
        changed = json.loads(self.check(True).stdout)
        changed_kipc = next(p for p in changed["packages"] if p["name"] == "@keld/kipc")
        self.assertNotEqual(
            baseline_kipc["candidateCoreUnpackedTreeSha256"],
            changed_kipc["candidateCoreUnpackedTreeSha256"],
        )
        self.assertEqual(changed["status"], "UNQUALIFIED_SOURCE_ONLY")

    def test_rejects_changed_installed_file(self):
        (self.project / "node_modules/@keld/api/entry.js").write_text("modified\n")
        self.check(False, "installed")

    def test_rejects_changed_archive_despite_matching_repro(self):
        path = self.project / "vendor/keld-api-0.0.1.tgz"
        path.write_bytes(path.read_bytes() + b"X")
        shutil.copyfile(path, self.repro / path.name)
        self.check(False, "integrity")

    def test_rejects_changed_integrity_with_matching_files(self):
        row = self.lock["packages"]["node_modules/electron"]
        row["integrity"] = "sha512-" + base64.b64encode(b"\x00" * 64).decode()
        self._write_lock()
        self.check(False, "integrity")

    def test_rejects_lock_claim_of_install_script(self):
        self.lock["packages"]["node_modules/@keld/api"]["hasInstallScript"] = True
        self._write_lock()
        self.check(False, "install script")

    def test_rejects_source_version_substitution_despite_consistent_archive_and_lock(self):
        spec = next(row for row in self.specs if row[0] == "api")
        _, location, name, version, dependencies = spec
        self.assertEqual(version, self.manifest["dependencies"]["@keld/api"])
        other_version = next(row[3] for row in self.specs if row[0] == "types-node")
        archive, entries = packed(name, other_version, dependencies)
        filename = f"keld-api-{version}.tgz"
        (self.project / "vendor" / filename).write_bytes(archive)
        (self.repro / filename).write_bytes(archive)
        for relative, payload in entries.items():
            (self.project / location / relative).write_bytes(payload)
        self.lock["packages"][location]["version"] = other_version
        self.lock["packages"][location]["integrity"] = (
            "sha512-" + base64.b64encode(hashlib.sha512(archive).digest()).decode()
        )
        self._write_lock()
        self.check(False, "source version")

    def test_rejects_mode_substitution(self):
        (self.project / "node_modules/@keld/kipc/entry.js").chmod(0o600)
        self.check(False, "mode")

    def test_rejects_extra_installed_provider_member(self):
        (self.project / "node_modules/@keld/kipc/foreign.js").write_text("foreign\n")
        self.check(False, "unexpected")

    def test_rejects_test_hook_even_when_every_digest_agrees(self):
        spec = next(row for row in self.specs if row[0] == "kipc")
        self._replace_package(spec, {"src/test-hooks.ts": b"export const hook = 1;\n"})
        self._write_lock()
        self.check(False, "test")

    def test_rejects_backslash_archive_member_even_when_installed_matches(self):
        spec = next(row for row in self.specs if row[0] == "api")
        self._replace_package(spec, {"..\\escape.js": b"export const escape = 1;\n"})
        self._write_lock()
        self.check(False, "unsafe archive")

    def test_rejects_cross_cwd_archive_difference(self):
        path = self.repro / "keld-electron-0.0.1.tgz"
        path.write_bytes(path.read_bytes() + b"X")
        self.check(False, "reproduc")

    def test_rejects_alias_redirection(self):
        manifest = json.loads((self.project / "package.json").read_text())
        manifest["dependencies"]["electron"] = "electron@0.0.1"
        (self.project / "package.json").write_text(json.dumps(manifest))
        self.lock["packages"][""]["dependencies"] = manifest["dependencies"]
        self._write_lock()
        self.check(False, "source")


if __name__ == "__main__":
    unittest.main()
