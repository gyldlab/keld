//! Native CLI refusal controls for the first GH-1404 local packaging cell.

#![cfg(target_os = "macos")]
#![allow(clippy::expect_used)] // Integration fixture setup failures must fail the test.

#[cfg(target_arch = "aarch64")]
use std::fs;
#[cfg(target_arch = "aarch64")]
use std::path::Path;
use std::process::Command;
#[cfg(target_arch = "aarch64")]
use std::process::Output;

#[cfg(target_arch = "aarch64")]
fn build_source() -> String {
    format!(
        "export default {{target:'macos-arm64',signing:'adhoc-local',bundleVersion:'2',minimumSystemVersion:'14.0',resources:[],host:{{path:'host',sha256:'{}',version:'1'}},bun:{{path:'bun',sha256:'{}',version:'2'}},outDir:'output'}} as const;",
        "a".repeat(64),
        "b".repeat(64)
    )
}

#[cfg(target_arch = "aarch64")]
fn write_inputs(root: &Path) {
    fs::write(
        root.join("keld.config.ts"),
        "export default {name:'Demo',id:'dev.example.demo',version:'1.2.3',renderer:'index.html'} as const;",
    )
    .expect("write app authoring");
    fs::write(root.join("keld.build.ts"), build_source()).expect("write build authoring");
    fs::write(
        root.join("keld.permissions.jsonc"),
        r#"{"profile":"legacy"}"#,
    )
    .expect("write permission authoring");
}

#[cfg(target_arch = "aarch64")]
fn renderer_source_app() -> &'static str {
    "export default {name:'Demo',id:'dev.example.demo',version:'1.2.3',entry:'src/main.ts',initialWindow:'none',rendererSource:{root:'client/views',entry:'editor/main.html'}} as const;"
}

#[cfg(target_arch = "aarch64")]
fn graph_source_build() -> String {
    let declaration = format!(
        "graphSource:{{packageSha256:'{}',lockSha256:'{}',providerTrees:{{electron:'{}',api:'{}',kipc:'{}'}},preload:{{path:'startup/verified-preload.js',sha256:'{}'}}}},",
        "a".repeat(64),
        "b".repeat(64),
        "c".repeat(64),
        "d".repeat(64),
        "e".repeat(64),
        "f".repeat(64),
    );
    build_source().replace("outDir:'output'", &(declaration + "outDir:'output'"))
}

#[cfg(target_arch = "aarch64")]
fn build(root: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_keld"))
        .args(["build", "--target", "macos-arm64"])
        .current_dir(root)
        .output()
        .expect("run native CLI")
}

#[test]
fn nonapproved_command_targets_refuse_before_authoring_or_output() {
    let root = tempfile::tempdir().expect("isolated target refusal project");
    for target in ["macos-x64", "macos-universal"] {
        let result = Command::new(env!("CARGO_BIN_EXE_keld"))
            .args(["build", "--target", target])
            .current_dir(root.path())
            .output()
            .expect("native build CLI");
        assert_eq!(result.status.code(), Some(2));
        assert!(
            String::from_utf8_lossy(&result.stderr)
                .contains("unsupported macOS architecture target")
        );
        assert!(!root.path().join("output").exists());
        assert!(!root.path().join(".keld/dev").exists());
    }
}

#[cfg(target_arch = "aarch64")]
#[test]
fn nonapproved_authoring_targets_refuse_before_output() {
    for target in ["macos-x64", "macos-universal"] {
        let root = tempfile::tempdir().expect("isolated target refusal project");
        write_inputs(root.path());
        fs::write(
            root.path().join("keld.build.ts"),
            build_source().replace("macos-arm64", target),
        )
        .expect("write nonapproved target");
        refused_without_output(root.path(), "target must be exactly macos-arm64");
    }
}

#[cfg(target_arch = "aarch64")]
fn refused_without_output(root: &Path, expected: &str) {
    let result = build(root);
    assert_eq!(
        result.status.code(),
        Some(1),
        "expected failed input admission: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains(expected), "{stderr}");
    assert!(
        !root.join("output").exists(),
        "build published an invalid artifact"
    );
    assert!(
        !root.join(".keld/dev").exists(),
        "release refusal must not create a development stage or lease"
    );
}

#[cfg(target_arch = "aarch64")]
#[test]
fn missing_or_nonliteral_config_refuses_before_output_and_dev_staging() {
    let missing = tempfile::tempdir().expect("tempdir");
    write_inputs(missing.path());
    fs::remove_file(missing.path().join("keld.config.ts")).expect("remove required source");
    refused_without_output(missing.path(), "keld.config.ts");

    let dynamic = tempfile::tempdir().expect("tempdir");
    write_inputs(dynamic.path());
    fs::write(
        dynamic.path().join("keld.build.ts"),
        build_source().replace("outDir:'output'", "outDir: process.env.OUT"),
    )
    .expect("write malicious authoring");
    refused_without_output(dynamic.path(), "KELD-CORE-035");
}

#[cfg(target_arch = "aarch64")]
#[test]
fn invalid_canonical_app_id_and_explicit_strict_refuse_before_pack() {
    let id = tempfile::tempdir().expect("tempdir");
    write_inputs(id.path());
    fs::write(
        id.path().join("keld.config.ts"),
        "export default {name:'Demo',id:'Dev.Example.Demo',version:'1.2.3'} as const;",
    )
    .expect("write invalid ID");
    refused_without_output(id.path(), "KELD-WV-009");

    let strict = tempfile::tempdir().expect("tempdir");
    write_inputs(strict.path());
    fs::write(
        strict.path().join("keld.permissions.jsonc"),
        r#"{"profile":"strict"}"#,
    )
    .expect("write strict profile");
    refused_without_output(strict.path(), "Strict containment");
}

#[cfg(target_arch = "aarch64")]
#[test]
fn absent_profile_refuses_and_does_not_default_to_legacy_or_stage_dev() {
    let missing = tempfile::tempdir().expect("tempdir");
    write_inputs(missing.path());
    fs::write(missing.path().join("keld.permissions.jsonc"), "{}")
        .expect("write valid policy with no profile declaration");
    refused_without_output(missing.path(), "explicit root /profile");
}

#[cfg(target_arch = "aarch64")]
#[test]
fn missing_policy_and_unsupported_signing_refuse_without_mutation() {
    let missing = tempfile::tempdir().expect("tempdir");
    write_inputs(missing.path());
    fs::remove_file(missing.path().join("keld.permissions.jsonc")).expect("remove required policy");
    refused_without_output(missing.path(), "no default policy is synthesized");

    let signing = tempfile::tempdir().expect("tempdir");
    write_inputs(signing.path());
    fs::write(
        signing.path().join("keld.build.ts"),
        build_source().replace("adhoc-local", "developer-id"),
    )
    .expect("write unsupported signing");
    refused_without_output(signing.path(), "adhoc-local");
}

#[cfg(target_arch = "aarch64")]
#[test]
fn graph_source_must_be_paired_before_pack_writes_an_artifact() {
    let app_only = tempfile::tempdir().expect("isolated source-only project");
    write_inputs(app_only.path());
    fs::write(
        app_only.path().join("keld.config.ts"),
        renderer_source_app(),
    )
    .expect("write source-only app");
    refused_without_output(app_only.path(), "must be provided together");

    let build_only = tempfile::tempdir().expect("isolated build-only project");
    write_inputs(build_only.path());
    fs::write(
        build_only.path().join("keld.build.ts"),
        graph_source_build(),
    )
    .expect("write build-only graph expectations");
    refused_without_output(build_only.path(), "must be provided together");
}

#[cfg(target_arch = "aarch64")]
#[test]
fn original_graph_config_rejects_noncanonical_source_before_any_packaging() {
    let source = tempfile::tempdir().expect("isolated noncanonical source");
    write_inputs(source.path());
    fs::write(
        source.path().join("keld.config.ts"),
        renderer_source_app().replace("editor/main.html", "../hidden.html"),
    )
    .expect("write invalid original source");
    fs::write(source.path().join("keld.build.ts"), graph_source_build())
        .expect("write complete expected data");
    refused_without_output(source.path(), "keld.config.ts rendererSource");
}

#[cfg(target_arch = "aarch64")]
#[test]
fn selected_static_qualification_refuses_before_permissions_or_output() {
    for selected in [false, true] {
        let fixture = tempfile::tempdir().expect("isolated graph project");
        let root = fixture.path();
        write_inputs(root);
        fs::write(root.join("keld.config.ts"), renderer_source_app()).expect("write graph app");
        let ordinary = graph_source_build();
        let source = if selected {
            ordinary.replace(
                "graphSource:{",
                "graphSource:{qualification:'menu-only-static-v1',",
            )
        } else {
            ordinary
        };
        fs::write(root.join("keld.build.ts"), source).expect("write graph build");
        // The missing policy is an independent observable of the next ordinary boundary.
        fs::remove_file(root.join("keld.permissions.jsonc")).expect("remove policy");
        let expected = if selected {
            "menu-only-static-v1 qualification is not enabled for normal builds"
        } else {
            "no default policy is synthesized"
        };
        refused_without_output(root, expected);
        let mut entries = fs::read_dir(root)
            .expect("read fixture after refusal")
            .map(|entry| entry.expect("fixture entry").file_name())
            .collect::<Vec<_>>();
        entries.sort();
        assert_eq!(
            entries,
            ["keld.build.ts", "keld.config.ts"].map(std::ffi::OsString::from)
        );
    }
}

#[cfg(not(target_arch = "aarch64"))]
#[test]
fn unsupported_native_host_refuses_arm64_before_authoring() {
    let root = tempfile::tempdir().expect("isolated unsupported host project");
    let result = Command::new(env!("CARGO_BIN_EXE_keld"))
        .args(["build", "--target", "macos-arm64"])
        .current_dir(root.path())
        .output()
        .expect("native build CLI");
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("native macOS tooling on arm64"));
    assert!(!root.path().join("output").exists());
    assert!(!root.path().join(".keld/dev").exists());
}

#[cfg(target_arch = "aarch64")]
#[test]
fn permission_authoring_cannot_select_build_only_qualification() {
    let fixture = tempfile::tempdir().expect("isolated permission-authoring project");
    write_inputs(fixture.path());
    fs::write(
        fixture.path().join("keld.permissions.jsonc"),
        r#"{"profile":"legacy","qualification":"menu-only-static-v1"}"#,
    )
    .expect("write reserved build-only field");
    refused_without_output(fixture.path(), "graphSource.qualification");
}
