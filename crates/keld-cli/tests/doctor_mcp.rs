//! Integration tests for `keld doctor --json` and `keld mcp` (KEL-42).

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "extra test crate: expect/panic are assertion oracles"
)]

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use keld_cli::create::create_project;
use keld_cli::doctor::{
    BUN_MISSING_CODE, BUN_MISSING_FIX, PROJECT_LAYOUT_CODE, RENDERER_LOAD_CODE, run_findings,
};
use serde_json::Value;

fn keld_bin() -> &'static str {
    env!("CARGO_BIN_EXE_keld")
}

fn empty_path_dir() -> tempfile::TempDir {
    tempfile::tempdir().expect("empty PATH dir")
}

#[test]
fn doctor_json_emits_findings_array_matching_library() {
    let dir = tempfile::tempdir().expect("tempdir");
    create_project(dir.path(), "app").expect("create");
    let project = dir.path().join("app");

    let output = Command::new(keld_bin())
        .args(["doctor", "--json"])
        .current_dir(&project)
        .output()
        .expect("spawn doctor --json");

    assert!(
        output.status.code() == Some(0) || output.status.code() == Some(1),
        "doctor --json must exit 0 (all ok) or 1 (findings failed); got {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: Value = serde_json::from_str(stdout.trim()).expect("parse doctor json");
    let arr = value.as_array().expect("top-level array");
    assert_ne!(arr.len(), 0);
    for item in arr {
        assert!(item.get("label").and_then(Value::as_str).is_some());
        assert!(item.get("ok").and_then(Value::as_bool).is_some());
        assert!(item.get("detail").and_then(Value::as_str).is_some());
        if item["ok"] == Value::Bool(false) {
            let code = item
                .pointer("/error/code")
                .and_then(Value::as_str)
                .expect("failed finding needs error.code");
            assert!(code.starts_with("KELD-"), "{code}");
            assert!(
                item.pointer("/error/fix")
                    .and_then(Value::as_str)
                    .is_some_and(|f| !f.is_empty()),
                "failed finding needs error.fix: {item}"
            );
        }
    }

    let lib = run_findings(Some(project.as_path()));
    assert_eq!(arr.len(), lib.len());
    for (cli, lib_f) in arr.iter().zip(lib.iter()) {
        assert_eq!(cli["label"].as_str(), Some(lib_f.label.as_str()));
        assert_eq!(cli["ok"].as_bool(), Some(lib_f.ok));
        if lib_f.label != "project" {
            assert_eq!(cli["detail"].as_str(), Some(lib_f.detail.as_str()));
        }
        assert_eq!(
            cli.get("error").is_some(),
            lib_f.error.is_some(),
            "error presence mismatch for {}",
            lib_f.label
        );
    }
}

#[cfg(unix)]
#[test]
fn doctor_json_uses_one_bun_probe_for_output_and_exit_status() {
    use std::os::unix::fs::PermissionsExt;

    let bin = empty_path_dir();
    let probe = bin.path().join("bun");
    std::fs::write(
        &probe,
        r#"#!/bin/sh
[ "$1" = --version ] || exit 64
count=0
if [ -f probe-count ]; then
    IFS= read -r count < probe-count
fi
printf '%s\n' "$((count + 1))" > probe-count
code=$KELD_DOCTOR_PROBE_FIRST
if [ "$count" -gt 0 ]; then
    code=$((1 - code))
fi
if [ "$code" -eq 0 ]; then
    printf '1.4.4\n'
fi
exit "$code"
"#,
    )
    .expect("write Bun version probe");
    std::fs::set_permissions(&probe, std::fs::Permissions::from_mode(0o700))
        .expect("make probe executable");

    for first_exit in [0, 1] {
        let cwd = tempfile::tempdir().expect("probe cwd");
        let project = create_project(cwd.path(), "app").expect("create isolated project");
        let output = Command::new(keld_bin())
            .args(["doctor", "--json"])
            .current_dir(&project)
            .env("PATH", bin.path())
            .env("KELD_DOCTOR_PROBE_FIRST", first_exit.to_string())
            .output()
            .expect("spawn doctor");
        let value: Value = serde_json::from_slice(&output.stdout).expect("parse findings");
        let findings = value.as_array().expect("findings array");
        let bun = findings
            .iter()
            .find(|item| item["label"] == "bun")
            .expect("Bun finding");
        assert_eq!(bun["ok"].as_bool(), Some(first_exit == 0));
        assert_eq!(output.status.code(), Some(first_exit));
        assert_eq!(
            std::fs::read_to_string(project.join("probe-count")).expect("read probe count"),
            "1\n"
        );
    }
}

#[test]
fn doctor_json_bun_missing_fix_exact_with_empty_path() {
    let dir = tempfile::tempdir().expect("tempdir");
    let empty = empty_path_dir();
    let output = Command::new(keld_bin())
        .args(["doctor", "--json"])
        .current_dir(dir.path())
        .env("PATH", empty.path())
        .env("Path", empty.path())
        .output()
        .expect("spawn doctor");

    assert_eq!(output.status.code(), Some(1));
    let value: Value =
        serde_json::from_str(String::from_utf8_lossy(&output.stdout).trim()).expect("json");
    let bun = value
        .as_array()
        .expect("array")
        .iter()
        .find(|f| f.get("label") == Some(&Value::String("bun".into())))
        .expect("bun finding");
    assert_eq!(bun.get("ok"), Some(&Value::Bool(false)));
    assert_eq!(
        bun.pointer("/error/code").and_then(Value::as_str),
        Some(BUN_MISSING_CODE)
    );
    let fix = bun
        .pointer("/error/fix")
        .and_then(Value::as_str)
        .expect("fix");
    assert_eq!(fix, BUN_MISSING_FIX);
}

#[test]
fn doctor_json_project_layout_code_when_files_missing() {
    let dir = tempfile::tempdir().expect("tempdir");
    // `keld.config.ts` makes this a project root; missing `src/main.ts` must fail.
    // An empty cwd is *not* a failure (`project` is ok with "no project directory").
    std::fs::write(dir.path().join("keld.config.ts"), "export default {}\n").expect("config");
    let output = Command::new(keld_bin())
        .args(["doctor", "--json"])
        .current_dir(dir.path())
        .output()
        .expect("spawn doctor");
    assert_eq!(output.status.code(), Some(1));
    let value: Value =
        serde_json::from_str(String::from_utf8_lossy(&output.stdout).trim()).expect("json");
    let project = value
        .as_array()
        .expect("array")
        .iter()
        .find(|f| f.get("label") == Some(&Value::String("project".into())))
        .expect("project finding");
    assert_eq!(project.get("ok"), Some(&Value::Bool(false)));
    assert_eq!(
        project.pointer("/error/code").and_then(Value::as_str),
        Some(PROJECT_LAYOUT_CODE)
    );
    let fix = project
        .pointer("/error/fix")
        .and_then(Value::as_str)
        .expect("fix");
    assert!(fix.contains("keld create"), "{fix}");
}

#[test]
fn doctor_json_renderer_code_when_html_missing() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("keld.config.ts"), "export default {}\n").expect("config");
    std::fs::create_dir_all(dir.path().join("src")).expect("src");
    std::fs::write(dir.path().join("src/main.ts"), "export {}\n").expect("main");
    let output = Command::new(keld_bin())
        .args(["doctor", "--json"])
        .current_dir(dir.path())
        .output()
        .expect("spawn doctor");
    assert_eq!(output.status.code(), Some(1));
    let value: Value =
        serde_json::from_str(String::from_utf8_lossy(&output.stdout).trim()).expect("json");
    let arr = value.as_array().expect("array");
    let project = arr
        .iter()
        .find(|f| f.get("label") == Some(&Value::String("project".into())))
        .expect("project finding");
    assert_eq!(project.get("ok"), Some(&Value::Bool(true)));
    let renderer = arr
        .iter()
        .find(|f| f.get("label") == Some(&Value::String("renderer".into())))
        .expect("renderer finding");
    assert_eq!(renderer.get("ok"), Some(&Value::Bool(false)));
    assert_eq!(
        renderer.pointer("/error/code").and_then(Value::as_str),
        Some(RENDERER_LOAD_CODE)
    );
    let fix = renderer
        .pointer("/error/fix")
        .and_then(Value::as_str)
        .expect("fix");
    assert!(fix.contains("keld.config.ts"), "{fix}");
    assert!(fix.contains("relative"), "{fix}");
}

#[test]
fn mcp_unknown_subcommand_exits_2() {
    let output = Command::new(keld_bin())
        .args(["mcp", "bogus"])
        .output()
        .expect("spawn mcp bogus");
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("usage: keld mcp serve"),
        "misuse must print usage, got {stderr}"
    );
    assert!(
        stderr.contains("bogus"),
        "stderr must name the bad subcommand: {stderr}"
    );
}

#[test]
fn mcp_missing_subcommand_exits_2() {
    let output = Command::new(keld_bin())
        .arg("mcp")
        .output()
        .expect("spawn mcp");
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("usage: keld mcp serve"), "{stderr}");
}

#[test]
fn mcp_discovery_only_eof_exits_successfully() {
    let response = mcp_request("server/discover", &serde_json::json!({}));
    assert_eq!(response["id"], 2, "{response}");
    assert_eq!(response["result"]["resultType"], "complete", "{response}");
}

#[test]
fn mcp_server_discover_advertises_versions_and_identity() {
    let response = mcp_request(
        "server/discover",
        &serde_json::json!({
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {}
            }
        }),
    );

    assert_eq!(response["id"], 2);
    assert_eq!(response["result"]["resultType"], "complete");
    assert_eq!(
        response["result"]["supportedVersions"],
        serde_json::json!(["2026-07-28", "2025-11-25"])
    );
    assert_eq!(
        response["result"]["_meta"]["io.modelcontextprotocol/serverInfo"],
        serde_json::json!({
            "name": "keld",
            "version": env!("CARGO_PKG_VERSION")
        })
    );
}

#[test]
fn mcp_legacy_initialize_negotiates_only_handshake_versions() {
    // MCP 2026-07-28 replaced initialize with per-request metadata.  A client
    // that still sends initialize must negotiate 2025-11-25, not claim to
    // have negotiated a stateless version by using a legacy handshake.
    for requested in ["2025-11-25", "2026-07-28"] {
        let response =
            mcp_request_with_lifecycle("tools/list", &serde_json::json!({}), Some(requested));
        assert_eq!(response["id"], 2);
        // Session-mode results use the legacy tools/list grammar.  Modern
        // stateless results add resultType and cache controls instead.
        assert!(response["result"].is_object(), "{requested}: {response}");
        assert_eq!(response["result"]["resultType"], Value::Null, "{response}");
        assert_eq!(response["result"]["ttlMs"], Value::Null);
        assert_eq!(response["result"]["cacheScope"], Value::Null);
        let tools = response["result"]["tools"]
            .as_array()
            .expect("legacy tool list");
        assert_eq!(tools.len(), 3);
        assert_eq!(tools[0]["name"], "keld_doctor");
        assert_eq!(tools[1]["name"], "keld_docs_search");
        assert_eq!(tools[2]["name"], "keld_permissions_explain");
    }
}

#[test]
fn mcp_modern_2026_request_without_required_meta_is_rejected() {
    // A modern request missing required version/capabilities must not inherit
    // authenticated session privileges from a made-up default.
    let response = mcp_request("tools/list", &serde_json::json!({"_meta": {}}));
    assert_eq!(response["id"], 2, "{response}");
    assert_eq!(response["error"]["code"], -32602, "{response}");
    assert!(response["result"].is_null(), "no tools on invalid metadata");
}

#[test]
fn mcp_tools_list_matches_reviewed_snapshot() {
    let response = mcp_request("tools/list", &serde_json::json!({}));
    assert_eq!(response["id"], 2);
    assert_eq!(response["result"]["resultType"], "complete");
    assert_eq!(response["result"]["ttlMs"], 0);
    assert_eq!(response["result"]["cacheScope"], "public");

    let tools = response["result"]["tools"].as_array().expect("tools array");
    let names: Vec<&str> = tools
        .iter()
        .map(|t| t["name"].as_str().expect("name"))
        .collect();
    assert_eq!(
        names,
        [
            "keld_doctor",
            "keld_docs_search",
            "keld_permissions_explain"
        ]
    );

    // Canonicalize object-key order through serde_json before the byte comparison;
    // the wire and checked-in JSON may preserve different insertion orders.
    let snapshot: Value =
        serde_json::from_str(include_str!("snapshots/tools_list.json")).expect("parse snapshot");
    let actual = serde_json::to_string_pretty(&response["result"]).expect("serialize response");
    let expected = serde_json::to_string_pretty(&snapshot).expect("serialize snapshot");
    assert_eq!(
        actual, expected,
        "tools/list changed; review the public tool schemas and update the snapshot intentionally"
    );
}

#[test]
fn mcp_doctor_matches_cli_json_over_stdio() {
    let dir = tempfile::tempdir().expect("tempdir");
    create_project(dir.path(), "app").expect("create");
    // macOS aliases `/var` to `/private/var`; use one canonical spelling so the
    // subprocess cwd and explicit MCP argument produce byte-identical findings.
    let project = std::fs::canonicalize(dir.path().join("app")).expect("canonical project");

    let cli = Command::new(keld_bin())
        .args(["doctor", "--json"])
        .current_dir(&project)
        .output()
        .expect("spawn doctor --json");
    assert!(
        matches!(cli.status.code(), Some(0 | 1)),
        "doctor must return findings, stderr={}",
        String::from_utf8_lossy(&cli.stderr)
    );
    let cli_findings: Value =
        serde_json::from_slice(&cli.stdout).expect("parse doctor --json output");

    let response = mcp_tools_call(&serde_json::json!({
        "name": "keld_doctor",
        "arguments": { "project_root": project }
    }));
    let result = &response["result"];
    assert_eq!(result["resultType"], "complete");
    assert_eq!(result["structuredContent"], cli_findings);

    let findings = result["structuredContent"]
        .as_array()
        .expect("findings array");
    assert_ne!(findings.len(), 0);
    for finding in findings {
        assert!(finding["label"].is_string(), "{finding}");
        assert!(finding["ok"].is_boolean(), "{finding}");
        assert!(finding["detail"].is_string(), "{finding}");
    }
}

#[test]
fn doctor_profile_text_exit_json_and_mcp_agree_for_actual_cli_processes() {
    let dir = tempfile::tempdir().expect("owned project root");
    create_project(dir.path(), "app").expect("stock scaffold");
    let project = std::fs::canonicalize(dir.path().join("app")).expect("canonical project");
    let policy = project.join("keld.permissions.jsonc");

    for (case, source, ok, code, detail_fragment) in [
        ("absent", None, true, None, "no profile selected"),
        (
            "legacy",
            Some(r#"{"profile":"legacy"}"#),
            true,
            None,
            "legacy — zero-authority claim forfeited",
        ),
        (
            "strict",
            Some(r#"{"profile":"strict"}"#),
            false,
            Some("KELD-GUARD011"),
            "requested strict",
        ),
        (
            "invalid",
            Some(r#"{"profile":null}"#),
            false,
            Some("KELD-GUARD005"),
            "KELD-GUARD005",
        ),
    ] {
        match source {
            Some(bytes) => std::fs::write(&policy, bytes).expect("test-owned manifest"),
            None => assert!(!policy.exists(), "stock scaffold has no profile manifest"),
        }

        let human = Command::new(keld_bin())
            .arg("doctor")
            .current_dir(&project)
            .output()
            .expect("spawn real text doctor");
        let json = Command::new(keld_bin())
            .args(["doctor", "--json"])
            .current_dir(&project)
            .output()
            .expect("spawn real JSON doctor");
        let findings: Value =
            serde_json::from_slice(&json.stdout).expect("CLI returned JSON findings");
        let array = findings
            .as_array()
            .expect("doctor JSON must remain an array");
        let profile = array
            .iter()
            .find(|finding| finding["label"] == "security_profile")
            .expect("real CLI must include profile finding");
        assert_eq!(profile["ok"].as_bool(), Some(ok), "{case}: {profile}");
        let detail = profile["detail"].as_str().expect("string detail");
        assert!(detail.contains(detail_fragment), "{case}: {detail}");
        assert_eq!(
            profile.pointer("/error/code").and_then(Value::as_str),
            code,
            "{case}: {profile}"
        );
        if case != "invalid" {
            assert!(detail.contains("runtime admission not performed"), "{case}");
        }
        let mark = if ok { "ok" } else { "FAIL" };
        let expected_line = format!("[{mark}] security_profile — {detail}");
        let human_text = std::str::from_utf8(&human.stdout).expect("text doctor UTF-8");
        assert!(
            human_text
                .lines()
                .any(|line| line == expected_line.as_str()),
            "{case}: {human_text}"
        );
        let exit = i32::from(
            !array
                .iter()
                .all(|finding| finding["ok"].as_bool() == Some(true)),
        );
        assert_eq!(human.status.code(), Some(exit), "{case}: {human_text}");
        assert_eq!(json.status.code(), Some(exit), "{case}: {findings}");

        let response = mcp_tools_call(&serde_json::json!({
            "name": "keld_doctor",
            "arguments": { "project_root": project.clone() }
        }));
        assert_eq!(response["result"]["resultType"], "complete", "{case}");
        assert_eq!(response["result"]["structuredContent"], findings, "{case}");
    }
}

#[test]
fn mcp_docs_search_returns_real_security_chunk_over_stdio() {
    let response = mcp_tools_call(&serde_json::json!({
        "name": "keld_docs_search",
        "arguments": {
            "query": "capability manifest",
            "max_results": 5
        }
    }));

    let result = &response["result"];
    assert_eq!(result["resultType"], "complete");
    let structured = &result["structuredContent"];
    let results = structured["results"].as_array().expect("results array");
    assert!(!results.is_empty(), "{structured}");
    assert!(results.len() <= 5, "{structured}");
    assert!(
        results
            .iter()
            .any(|chunk| chunk["source_path"] == "docs/architecture/03-security.md"),
        "wire response must contain a real security-doc chunk: {structured}"
    );
}

#[test]
fn mcp_permissions_explain_deny_patch_over_stdio() {
    let dir = tempfile::tempdir().expect("tempdir");
    let manifest = dir.path().join("keld.permissions.jsonc");
    std::fs::write(&manifest, r#"{"app":{"fs":{"write":["$APPDATA/**"]}}}"#).expect("write");
    let before = std::fs::read(&manifest).expect("hash before");

    let resp = mcp_tools_call(&serde_json::json!({
        "name": "keld_permissions_explain",
        "arguments": {
            "manifest_path": manifest.to_string_lossy(),
            "operation": {
                "principal": "app",
                "capability": "fs.read",
                "args": { "path": "$DOCUMENTS/notes.txt" }
            }
        }
    }));

    assert_eq!(resp["id"], 2);
    let result = &resp["result"];
    assert_ne!(result.get("isError"), Some(&Value::Bool(true)), "{result}");
    let structured = &result["structuredContent"];
    assert_eq!(structured["decision"], "deny");
    assert_eq!(structured["deny_reason"]["kind"], "not_granted");
    assert_eq!(
        structured["error"]["fix"],
        "Append \"$DOCUMENTS/notes.txt\" to `/app/fs/read` in keld.permissions.jsonc."
    );
    assert_eq!(structured["patch"]["json_pointer"], "/app/fs/read");
    let after = std::fs::read(&manifest).expect("hash after");
    assert_eq!(before, after, "tool must not write the manifest");
}

#[test]
fn mcp_permissions_explain_missing_manifest_is_error_mcp010() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing = dir.path().join("absent").join("keld.permissions.jsonc");

    let resp = mcp_tools_call(&serde_json::json!({
        "name": "keld_permissions_explain",
        "arguments": {
            "manifest_path": missing.to_string_lossy(),
            "operation": {
                "principal": "app",
                "capability": "fs.read",
                "args": { "path": "$DOCUMENTS/notes.txt" }
            }
        }
    }));

    assert_eq!(resp["id"], 2);
    let result = &resp["result"];
    assert_eq!(result.get("isError"), Some(&Value::Bool(true)), "{result}");
    let structured = &result["structuredContent"];
    assert_eq!(structured["code"], "KELD-MCP010");
    let fix = structured["fix"].as_str().expect("fix");
    assert!(
        fix.contains("keld.permissions.jsonc"),
        "fix must name expected file: {fix}"
    );
    assert!(
        fix.contains(&missing.display().to_string()) || fix.contains("absent"),
        "fix must name the tried path: {fix}"
    );
}

#[test]
fn mcp_permissions_explain_channel_is_error_mcp014_not_allow() {
    let dir = tempfile::tempdir().expect("tempdir");
    let manifest = dir.path().join("keld.permissions.jsonc");
    std::fs::write(&manifest, r#"{"app":{"fs":{"read":["$APPDATA/**"]}}}"#).expect("write");
    let before = std::fs::read(&manifest).expect("hash before");

    let resp = mcp_tools_call(&serde_json::json!({
        "name": "keld_permissions_explain",
        "arguments": {
            "manifest_path": manifest.to_string_lossy(),
            "operation": {
                "principal": "app",
                "capability": "fs.read",
                "args": { "path": "$APPDATA/notes.txt" },
                "channel": "echo"
            }
        }
    }));

    assert_eq!(resp["id"], 2);
    let result = &resp["result"];
    assert_eq!(result.get("isError"), Some(&Value::Bool(true)), "{result}");
    let structured = &result["structuredContent"];
    assert_eq!(structured["code"], "KELD-MCP014");
    assert_ne!(
        structured.get("decision"),
        Some(&Value::String("allow".into()))
    );
    let fix = structured["fix"].as_str().expect("fix");
    assert!(fix.contains("omit `channel`"), "{fix}");
    let after = std::fs::read(&manifest).expect("hash after");
    assert_eq!(before, after, "tool must not write the manifest");
}

#[test]
fn keld_cli_dependency_tree_has_no_http_transport_crates() {
    let output = Command::new(env!("CARGO"))
        .args([
            "tree",
            "-p",
            "keld-cli",
            "--prefix",
            "none",
            "--format",
            "{p}",
            "--edges",
            "normal,build",
        ])
        .output()
        .expect("cargo tree");
    assert!(
        output.status.success(),
        "cargo tree failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let tree = String::from_utf8_lossy(&output.stdout);
    for banned in ["hyper", "axum", "reqwest"] {
        let present = tree.lines().any(|line| {
            line.split_whitespace()
                .next()
                .is_some_and(|name| name == banned)
        });
        assert!(
            !present,
            "keld-cli must not depend on HTTP crate `{banned}`:\n{tree}"
        );
    }
}

/// Kill switch for a missing MCP newline (not sleep-sync). A hung `mcp serve`
/// must fail the test instead of blocking the runner forever.
const MCP_LINE_TIMEOUT: Duration = Duration::from_secs(10);

/// Reads the next non-empty stdout line as JSON.
///
/// Awaits a complete newline-delimited frame from the reader thread. Times out
/// and kills `child` if MCP never emits a newline.
fn read_json_line(rx: &mpsc::Receiver<std::io::Result<String>>, child: &mut Child) -> Value {
    let line = match rx.recv_timeout(MCP_LINE_TIMEOUT) {
        Ok(Ok(line)) => line,
        Ok(Err(e)) => {
            let _ = child.kill();
            let _ = child.wait();
            panic!("mcp serve stdout read failed: {e}");
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "mcp serve did not emit a JSON-RPC line within {MCP_LINE_TIMEOUT:?}; killed child"
            );
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            let _ = child.kill();
            let _ = child.wait();
            panic!("mcp serve stdout closed before a JSON-RPC line");
        }
    };
    assert!(
        !line.trim().is_empty(),
        "expected JSON-RPC response line from mcp serve"
    );
    serde_json::from_str(line.trim()).unwrap_or_else(|e| {
        panic!("invalid JSON from mcp serve: {e}; line={line:?}");
    })
}

/// Initialize a stdio MCP session and `tools/call` once.
fn mcp_tools_call(params: &Value) -> Value {
    mcp_request("tools/call", params)
}

/// Send one stateless 2026-07-28 stdio request with required per-request
/// metadata; legacy initialize is a separate, explicitly tested path.
///
/// Awaits complete newline-delimited JSON-RPC frames (no sleep).
fn mcp_request(method: &str, params: &Value) -> Value {
    mcp_request_with_lifecycle(method, params, None)
}

/// The optional legacy path must never agree to a stateless 2026 protocol
/// through initialize; modern callers always provide a complete request meta.
fn mcp_request_with_lifecycle(
    method: &str,
    params: &Value,
    legacy_initialize: Option<&str>,
) -> Value {
    // Drive newline-delimited JSON-RPC over stdio — await complete response lines,
    // never sleep (AGENTS.md anti-flake).
    let mut child = Command::new(keld_bin())
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mcp serve");

    let mut stdin = child.stdin.take().expect("stdin");
    let stdout = child.stdout.take().expect("stdout");
    let mut stderr = child.stderr.take().expect("stderr");
    let stderr_drain = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf);
        buf
    });
    let (line_tx, line_rx) = mpsc::channel();
    thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) if line.trim().is_empty() => {}
                Ok(_) => {
                    if line_tx.send(Ok(line)).is_err() {
                        break;
                    }
                }
                Err(e) => {
                    let _ = line_tx.send(Err(e));
                    break;
                }
            }
        }
    });

    if let Some(version) = legacy_initialize {
        assert_legacy_initialize(&mut stdin, &line_rx, &mut child, version);
    }

    let mut request_params = params.clone();
    if legacy_initialize.is_none() {
        let object = request_params
            .as_object_mut()
            .expect("modern MCP params must be a JSON object");
        object.entry("_meta").or_insert_with(|| {
            serde_json::json!({
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientInfo": {
                    "name": "keld-test", "version": "0.0.1"
                },
                "io.modelcontextprotocol/clientCapabilities": {}
            })
        });
    }
    let call = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": method,
        "params": request_params
    });
    writeln!(stdin, "{call}").expect("write call");
    stdin.flush().expect("flush");
    let resp = read_json_line(&line_rx, &mut child);
    if legacy_initialize.is_none() && resp["error"].is_object() {
        assert_modern_bootstrap_completes(&mut stdin, &line_rx, &mut child);
    }

    drop(stdin);
    let status = child.wait().expect("wait for mcp serve");
    let stderr_buf = stderr_drain.join().unwrap_or_default();
    assert!(
        status.success(),
        "mcp serve exited {status}; stderr={}",
        String::from_utf8_lossy(&stderr_buf)
    );
    resp
}

fn assert_legacy_initialize(
    stdin: &mut impl Write,
    lines: &mpsc::Receiver<std::io::Result<String>>,
    child: &mut Child,
    requested_version: &str,
) {
    // A legacy request must never agree to a stateless 2026 version.
    let init = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": requested_version,
            "capabilities": {},
            "clientInfo": { "name": "keld-test", "version": "0.0.1" }
        }
    });
    writeln!(stdin, "{init}").expect("write legacy init");
    stdin.flush().expect("flush legacy init");
    let init_resp = read_json_line(lines, child);
    assert_eq!(init_resp["id"], 1, "{init_resp}");
    assert_eq!(
        init_resp["result"]["protocolVersion"], "2025-11-25",
        "no modern protocol can be negotiated by a legacy initialize: {init_resp}"
    );
    assert_eq!(init_resp["result"]["serverInfo"]["name"], "keld");
    assert_eq!(
        init_resp["result"]["serverInfo"]["version"],
        env!("CARGO_PKG_VERSION")
    );
    writeln!(
        stdin,
        "{}",
        serde_json::json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        })
    )
    .expect("write legacy initialized");
}

fn assert_modern_bootstrap_completes(
    stdin: &mut impl Write,
    lines: &mpsc::Receiver<std::io::Result<String>>,
    child: &mut Child,
) {
    // Discovery and rejected bootstrap requests leave the transport open.
    // A valid first non-discover request must then establish modern lifecycle
    // before EOF, without treating a failed initialization as success.
    let valid = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/list",
        "params": {
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {},
                "io.modelcontextprotocol/clientInfo": {
                    "name": "keld-test", "version": "0.0.1"
                }
            }
        }
    });
    writeln!(stdin, "{valid}").expect("write post-bootstrap modern request");
    stdin.flush().expect("flush post-bootstrap request");
    let accepted = read_json_line(lines, child);
    assert_eq!(accepted["id"], 3, "{accepted}");
    assert_eq!(accepted["result"]["resultType"], "complete", "{accepted}");
    assert_eq!(
        accepted["result"]["tools"].as_array().map(Vec::len),
        Some(3),
        "{accepted}"
    );
}
