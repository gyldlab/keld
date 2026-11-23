//! R07: real Windows filename aliases must not bypass pre-evaluation admission.

use super::{
    Fixture, GRAPH_FILE, MAIN, approved, bind_with_qualification, fixture_with_entry, qualification,
};
use crate::app_session::{HostAppError, make_graph_leaf_from_retained_root};
use sha2::{Digest as _, Sha256};
use std::{fs, path::Path};

fn assert_refusal(error: &HostAppError, reason: &str) {
    assert_eq!(error.code(), "KELD-CORE-036", "{error}");
    assert!(error.to_string().contains(reason), "{error}");
}

// Build a self-consistent hostile document without using the producer's admission
// decision. The Host must independently reject it with its own typed reason.
fn host_result(fixture: &Fixture) -> Result<super::AdmittedStageGraph, HostAppError> {
    let bytes = super::super::make_graph_leaf_on_retained_root(&fixture.root, &fixture.held, MAIN)
        .expect("capture real fixture files without admitting them");
    Fixture::write(&fixture.root, GRAPH_FILE, &bytes);
    bind_with_qualification(
        &fixture.root,
        &fixture.held,
        Sha256::digest(&bytes).into(),
        Path::new(MAIN),
        &fixture.selected,
        Some(&qualification()),
    )
}

#[test]
fn r07_canonical_graph_remains_admissible() {
    let fixture = fixture_with_entry();
    fixture.compile().expect("valid producer positive control");
    host_result(&fixture).expect("valid Host positive control");
}

#[test]
fn r07_case_variant_nested_electron_is_refused_before_admission() {
    for (relative, name) in [
        (
            "node_modules/consumer/NODE_MODULES/electron/package.json",
            "electron",
        ),
        (
            "node_modules/consumer/node_modules/electron/PACKAGE.JSON",
            "electron",
        ),
        (
            "node_modules/consumer/node_modules/ElEcTrOn/package.json",
            "renamed-foreign",
        ),
        (
            "node_modules/consumer/NoDe_MoDuLeS/ElEcTrOn/PaCkAgE.JsOn",
            "renamed-foreign",
        ),
    ] {
        let fixture = fixture_with_entry();
        let bytes = format!(r#"{{"name":"{name}","version":"44.4.5"}}"#);
        Fixture::write(&fixture.root, relative, bytes.as_bytes());
        let error = fixture.compile().expect_err(relative);
        assert_refusal(&error, "nested foreign electron");
        let error = host_result(&fixture).expect_err(relative);
        assert_refusal(&error, "nested foreign electron");
    }
}

#[test]
fn r07_case_variant_effective_manifest_cannot_hide_imports() {
    let fixture = fixture_with_entry();
    Fixture::write(
        &fixture.root,
        "client/assets/PaCkAgE.JsOn",
        br##"{"imports":{"#private":"./replacement.mjs"}}"##,
    );
    let error = fixture
        .compile()
        .expect_err("effective manifest must be inspected");
    assert_refusal(&error, "unapproved effective package imports");
    let error = host_result(&fixture).expect_err("Host checks the same effective manifest");
    assert_refusal(&error, "unapproved effective package imports");
}

#[test]
fn r07_case_variant_resolver_configuration_is_not_skipped() {
    for (relative, bytes, reason) in [
        (
            "client/assets/TSCONFIG.JSON",
            br#"{"compilerOptions":{"paths":{"electron":["./foreign.mjs"]}}}"#.as_slice(),
            "unapproved reserved tsconfig remapping",
        ),
        (
            "client/assets/JsCoNfIg.JsOn",
            br#"{"compilerOptions":{"paths":{"electron":["./foreign.mjs"]}}}"#.as_slice(),
            "unapproved reserved tsconfig remapping",
        ),
        (
            "client/assets/BUNFIG.TOML",
            b"[alias]\n",
            "unapproved bunfig remapping",
        ),
        (
            "client/assets/.BuNfIg.ToMl",
            b"[alias]\n",
            "unapproved bunfig remapping",
        ),
    ] {
        let fixture = fixture_with_entry();
        Fixture::write(&fixture.root, relative, bytes);
        let error = fixture.compile().expect_err(relative);
        assert_refusal(&error, reason);
        let error = host_result(&fixture).expect_err(relative);
        assert_refusal(&error, reason);
    }
}

#[test]
fn r07_case_variant_lock_shadow_is_refused() {
    for (path, name) in [
        (
            "node_modules/consumer/NODE_MODULES/electron",
            "renamed-foreign",
        ),
        (
            "node_modules/consumer/node_modules/ElEcTrOn",
            "renamed-foreign",
        ),
        ("NODE_MODULES/renamed-foreign", "electron"),
    ] {
        let fixture = fixture_with_entry();
        let mut lock: serde_json::Value = serde_json::from_str(super::LOCK).expect("fixture lock");
        lock["packages"][path] = serde_json::json!({"name":name,"version":"44.4.5"});
        Fixture::write(
            &fixture.root,
            "package-lock.json",
            &serde_json::to_vec(&lock).expect("fixture lock bytes"),
        );
        let error = fixture.compile().expect_err(path);
        assert_refusal(&error, "nested foreign electron");
        let error = host_result(&fixture).expect_err(path);
        assert_refusal(&error, "nested foreign electron");
    }
}

#[test]
fn r07_ordinary_case_variant_package_preserves_exact_lock_key() {
    let fixture = fixture_with_entry();
    let root = "node_modules/consumer/NoDe_MoDuLeS/Ordinary";
    Fixture::write(
        &fixture.root,
        &format!("{root}/PaCkAgE.JsOn"),
        br#"{"name":"ordinary","version":"1.2.3"}"#,
    );
    let mut lock: serde_json::Value = serde_json::from_str(super::LOCK).expect("fixture lock");
    lock["packages"][root] = serde_json::json!({"name":"ordinary","version":"1.2.3"});
    let lock_bytes = serde_json::to_vec(&lock).expect("independent fixture lock bytes");
    Fixture::write(&fixture.root, "package-lock.json", &lock_bytes);
    let mut expected = approved();
    expected.expected_lock_sha256 = Sha256::digest(&lock_bytes).into();
    make_graph_leaf_from_retained_root(
        &fixture.root,
        &fixture.held,
        &expected,
        &fixture.selected,
        MAIN,
    )
    .expect("ordinary installed package remains admissible with its exact lock row");
    drop(host_result(&fixture).expect("Host accepts exact original path spelling"));

    let entry = lock["packages"]
        .as_object_mut()
        .expect("packages")
        .remove(root)
        .expect("exact row");
    lock["packages"][root.to_ascii_lowercase()] = entry;
    fs::write(
        fixture.root.join("package-lock.json"),
        serde_json::to_vec(&lock).expect("wrong-spelling lock"),
    )
    .expect("replace only fixture lock");
    let error = host_result(&fixture).expect_err("comparison must not rewrite lock keys");
    assert_refusal(&error, "missing installed path");
}
