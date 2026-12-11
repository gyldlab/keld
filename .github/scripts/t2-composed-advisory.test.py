"""Portable controls for the diagnostic admission predicates only."""
import copy
import importlib.util
import os
import json
import shutil
import sys
import tempfile
from pathlib import Path
from unittest import TestCase, main

spec = importlib.util.spec_from_file_location("t2_composed_advisory",
                                                Path(__file__).with_name("t2-composed-advisory.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class Controls(TestCase):
    def setUp(self):
        self.head = "a" * 40
        self.event = {"action": "synchronize", "pull_request": {
            "number": 1635, "draft": True,
            "head": {"sha": self.head, "ref": module.BRANCH, "repo": {"full_name": "gyldlab/keld"}},
            "base": {"sha": module.EVENT_BASE, "ref": "main", "repo": {"full_name": "gyldlab/keld"}},
        }}
        self.env = {"GITHUB_ACTIONS": "true", "GITHUB_EVENT_NAME": "pull_request",
                    "GITHUB_REPOSITORY": "gyldlab/keld", "GITHUB_REF": "refs/pull/1635/merge"}
        self.parents = [module.EVENT_BASE, self.head]

    def test_exact_event(self):
        self.assertEqual(module.event_head(self.event, self.env, self.parents), self.head)

    def test_refuse_non_draft(self):
        for v in (False, "true", 1):
            e = copy.deepcopy(self.event)
            e["pull_request"]["draft"] = v
            with self.assertRaises(RuntimeError):
                module.event_head(e, self.env, self.parents)

    def test_refuse_wrong_repository_branch_base_or_pr(self):
        for side, key, value in (("head", "ref", "main"), ("base", "sha", "c"*40), ("base", "sha", module.BASE),
                                 ("head", "repo", {"full_name": "other/keld"})):
            e = copy.deepcopy(self.event)
            e["pull_request"][side][key] = value
            with self.assertRaises(RuntimeError):
                module.event_head(e, self.env, self.parents)
        e = copy.deepcopy(self.event)
        e["pull_request"]["number"] = 1389
        with self.assertRaises(RuntimeError):
            module.event_head(e, self.env, self.parents)

    def test_refuse_parent_order_old_head_or_privileged_event(self):
        with self.assertRaises(RuntimeError):
            module.event_head(self.event, self.env, self.parents[::-1])
        e = copy.deepcopy(self.event)
        e["pull_request"]["head"]["sha"] = module.OLD_ADVISORY
        with self.assertRaises(RuntimeError):
            module.event_head(e, self.env, [module.EVENT_BASE, module.OLD_ADVISORY])
        with self.assertRaises(RuntimeError):
            module.event_head(self.event, {**self.env, "GITHUB_EVENT_NAME": "pull_request_target"}, self.parents)

    def test_exact_result_and_marker(self):
        selector = module.NATIVE["Windows"][2]
        listing = selector + ": test\n"
        result = f"test {selector} ... ok\nKELD_T2_PRIMARY_FAMILIES first=1 enrolled=true sealed=true live_echo=true\n"
        result += "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out;"
        module.exact_result(listing, result, selector, "Windows")
        for bad in (result.replace("1 passed", "0 passed"), result + "\n" + result,
                    result.replace("sealed=true", "sealed=false"), result.replace(selector, "other")):
            with self.assertRaises(RuntimeError):
                module.exact_result(listing, bad, selector, "Windows")
        with self.assertRaises(RuntimeError):
            module.exact_result(listing + listing, result, selector, "Windows")

    def test_env_does_not_forward_tokens_or_git_overrides(self):
        original = dict(os.environ)
        try:
            os.environ.update(GH_TOKEN="fixture-not-a-real-token", GIT_DIR="fixture",
                              GITHUB_OUTPUT="fixture", GIT_CONFIG_COUNT="1")
            env = module.clean_env()
            for key in ("GH_TOKEN", "GIT_DIR", "GITHUB_OUTPUT", "GIT_CONFIG_COUNT"):
                self.assertNotIn(key, env)
            self.assertEqual(env["GIT_NO_REPLACE_OBJECTS"], "1")
            self.assertEqual(env["GIT_NO_LAZY_FETCH"], "1")
        finally:
            os.environ.clear()
            os.environ.update(original)

    def test_failed_managed_command_retains_inner_receipt(self):
        self.real_managed_failure(detach=False)

    def test_clean_detached_child_is_not_exact_source_success(self):
        self.real_managed_failure(detach=True)

    def real_managed_failure(self, detach):
        # Real Git and the actual workspace runner in a new disposable repo.
        # Do not simulate the receipt that is the object of this assertion.
        source = Path(__file__).resolve().parents[2]
        env = module.clean_env()
        with tempfile.TemporaryDirectory(prefix="t2-failure-") as temporary:
            root = Path(temporary).resolve()
            repo = root / "repo"
            repo.mkdir()
            (repo / "tools").mkdir()
            (repo / ".gitignore").write_text("/.keld-work/\n/target/\n")
            for name in ("workspace.py", "session_closeout.py"):
                shutil.copyfile(source / "tools" / name, repo / "tools" / name)
            module.git(repo, env, "init", "-b", "main")
            module.git(repo, env, "config", "user.name", "Private test")
            module.git(repo, env, "config", "user.email", "validation@example.invalid")
            module.git(repo, env, "config", "maintenance.auto", "false")
            module.git(repo, env, "config", "core.autocrlf", "false")
            module.git(repo, env, "add", ".gitignore", "tools")
            module.git(repo, env, "commit", "-m", "disposable")
            earlier = module.value(repo, env, "rev-parse", "HEAD")
            module.git(repo, env, "commit", "--allow-empty", "-m", "distinct clean identity")
            head = module.value(repo, env, "rev-parse", "HEAD")
            evidence = root / "evidence"
            evidence.mkdir()
            run = module.Run(repo, env, evidence)
            run.workspace("allocate", "start", "gh-1188", "t2c", "--session",
                          module.SESSION, "--base", head)
            if detach:
                with self.assertRaisesRegex(RuntimeError, "Managed source identity changed"):
                    run.managed("detached-child", head, ["git", "switch", "--detach", earlier])
                row = json.loads((evidence / "detached-child/result.json").read_text())
                self.assertEqual(row["source_head"], head)
                self.assertEqual(row["exit_code"], 0)
                task = repo / ".keld-work/worktrees" / module.TASK
                self.assertEqual(module.value(task, env, "rev-parse", "HEAD"), earlier)
                return
            with self.assertRaisesRegex(RuntimeError, "Failed boundary failed-child"):
                run.managed("failed-child", head,
                            [sys.executable, "-c",
                             "import sys;sys.stdout.buffer.write(bytes([255,0,13,10]));sys.exit(7)"])
            row = json.loads((evidence / "failed-child/result.json").read_text())
            self.assertEqual(row["source_head"], head)
            self.assertEqual(row["state"], "complete")
            self.assertEqual(row["exit_code"], 7)
            self.assertEqual(row["runner_exit_code"], 7)
            self.assertEqual((evidence / "failed-child/stdout.log").read_bytes(), b"\xff\x00\r\n")
            manifest = json.loads((evidence / "failed-child-sha256.json").read_text())
            self.assertIs(manifest["wrapper_succeeded"], False)
            self.assertEqual(manifest["files"]["stdout.log"], module.digest(b"\xff\x00\r\n"))

    def shared_fixture(self):
        base = {p: ("100644", "old") for p in module.SHARED_PATHS
                if p not in ("tools/ci_windows_just_unzip.ps1", "tools/ci_windows_just_unzip.test.ps1")}
        base["unrelated"] = ("100644", "base")
        shared = {**base, **{p: ("100644", "qualified") for p in module.SHARED_PATHS}}
        advisory = {**shared, **{p: ("100644", "advisory") for p in module.ADVISORY_PATHS}}
        return base, shared, advisory

    def test_exact_shared_overlay(self):
        base, shared, advisory = self.shared_fixture()
        module.validate_shared_overlay(base, shared, advisory)

    def test_shared_overlay_rejects_changed_shared_blob_or_mode(self):
        base, shared, advisory = self.shared_fixture()
        for path in module.SHARED_PATHS:
            for entry in (("100644", "tampered"), ("100755", "qualified")):
                with self.subTest(path=path, entry=entry), self.assertRaises(RuntimeError):
                    module.validate_shared_overlay(base, shared, {**advisory, path: entry})

    def test_shared_overlay_refuses_extra_or_missing_paths(self):
        base, shared, advisory = self.shared_fixture()
        with self.assertRaises(RuntimeError):
            module.validate_shared_overlay(base, {**shared, "unrelated": ("100644", "changed")}, advisory)
        with self.assertRaises(RuntimeError):
            module.validate_shared_overlay(base, shared, {**advisory, "unrelated": ("100644", "changed")})
        for path in module.ADVISORY_PATHS:
            with self.assertRaises(RuntimeError):
                module.validate_shared_overlay(base, shared, {p: v for p, v in advisory.items() if p != path})

    def test_zip_case_logs_preserve_partial_failure_bytes(self):
        with tempfile.TemporaryDirectory(prefix="t2-zip-logs-") as directory:
            root = Path(directory)
            inputs = root / "inputs"
            inputs.mkdir()
            fixture = inputs / ("zip-controls-" + "a" * 32)
            fixture.mkdir()
            for name, raw in (("valid", b"actual bytes\x00\xff"), ("tampered-same-size", b"refusal\r\n")):
                case = fixture / name
                case.mkdir()
                (case / "result.log").write_bytes(raw)
            evidence = root / "evidence"
            evidence.mkdir()
            observed = module.retain_zip_case_logs(inputs, evidence)
            archive = evidence / "shared-zip-case-logs"
            self.assertEqual((archive / "valid.log").read_bytes(), b"actual bytes\x00\xff")
            self.assertEqual((archive / "tampered-same-size.log").read_bytes(), b"refusal\r\n")
            self.assertEqual(observed["valid.log"], module.digest(b"actual bytes\x00\xff"))
            self.assertIs(json.loads((archive / "manifest.json").read_text())["complete"], False)

    def test_zip_case_logs_require_owned_roots(self):
        with tempfile.TemporaryDirectory(prefix="t2-zip-logs-") as directory:
            root = Path(directory)
            inputs = root / "inputs"
            inputs.mkdir()
            (inputs / "unrelated").mkdir()
            evidence = root / "evidence"
            evidence.mkdir()
            with self.assertRaisesRegex(RuntimeError, "Unexpected ZIP control evidence root"):
                module.retain_zip_case_logs(inputs, evidence)

    def test_overlay_delta_is_exact(self):
        base = {"a": ("100644", "1"), "b": ("100644", "2")}
        other = {"a": ("100755", "1"), "c": ("100644", "3")}
        self.assertEqual(module.changes(base, other), {"a", "b", "c"})


if __name__ == "__main__":
    main(verbosity=2)
