//! Real retained Windows graph cases with independently pinned inert fixtures.

mod admission;
#[cfg(all(windows, keld_core_native_renderer_main))]
#[path = "tests/numeric_source.rs"]
mod numeric_source;
#[cfg(windows)]
mod selected_manifest_loader;
#[cfg(all(windows, keld_core_native_renderer_main))]
pub(in crate::app_session) use numeric_source::prepared_numeric_route_source;
#[cfg(all(windows, keld_core_native_renderer_main))]
#[path = "tests/packed_request.rs"]
mod packed_request;
#[cfg(all(windows, keld_core_native_renderer_main))]
#[path = "tests/public_original_request.rs"]
mod public_original_request;
#[cfg(all(windows, keld_core_native_renderer_main))]
pub(in crate::app_session) use packed_request::{
    prepared_packed_original_request_source, prepared_public_original_request_source,
};

use super::windows_boot::bind_with_qualification;
use super::{
    AdmittedStageGraph, ApprovedGraphCaptureInput, GRAPH_FILE, SelectedRendererSource,
    WindowsDistributionQualification, make_graph_leaf_from_retained_root,
    qualified_windows_distribution, read_windows_bound_graph_from_retained_root,
    verify_provider_trees_from_retained_root, windows_graph_target,
};
use crate::app_session::{ORIGINAL_RUNTIME_ENTRY_PATH, windows_original_entry_bootstrap_source};
use sha2::{Digest as _, Sha256};
use std::fs::{self, File};
use std::path::{Path, PathBuf};

const PACKAGE: &str = concat!(
    "{\"name\":\"graph-test\",\"type\":\"module\",\"version\":\"0.0.1\",",
    "\"dependencies\":{\"electron\":\"npm:@keld/electron@0.0.1\",",
    "\"@keld/api\":\"0.0.1\",\"@keld/kipc\":\"0.0.1\"}}\n"
);
const LOCK: &str = concat!(
    "{\"name\":\"graph-test\",\"version\":\"0.0.1\",\"lockfileVersion\":3,\"packages\":{",
    "\"\":{\"name\":\"graph-test\",\"version\":\"0.0.1\",\"dependencies\":{",
    "\"electron\":\"npm:@keld/electron@0.0.1\",\"@keld/api\":\"0.0.1\",",
    "\"@keld/kipc\":\"0.0.1\"}},",
    "\"node_modules/electron\":{\"name\":\"@keld/electron\",\"version\":\"0.0.1\"},",
    "\"node_modules/@keld/api\":{\"name\":\"@keld/api\",\"version\":\"0.0.1\"},",
    "\"node_modules/@keld/kipc\":{\"name\":\"@keld/kipc\",\"version\":\"0.0.1\"}}}\n"
);
const ELECTRON_PACKAGE: &str = concat!(
    "{\"name\":\"@keld/electron\",\"version\":\"0.0.1\",\"type\":\"module\",",
    "\"exports\":{\".\":\"./dist/index.js\",\"./main\":\"./dist/index.js\",",
    "\"./renderer\":\"./dist/index.js\",\"./common\":\"./dist/index.js\",",
    "\"./utility\":\"./dist/index.js\"},",
    "\"dependencies\":{\"@keld/api\":\"0.0.1\",\"@keld/kipc\":\"0.0.1\"}}\n"
);
const MAIN: &str = "main/app.mjs";
const PRELOAD: &str = "bootstrap/app-preload.cjs";
const PRELOAD_BYTES: &[u8] = b"// Independent non-executed selected preload fixture.\n";
// Reuse one exact Guard manifest for both the original W6 path and B2 join.
#[cfg(all(windows, keld_core_native_renderer_main))]
const ORIGINAL_REQUEST_POLICY: &[u8] = br#"{"profile":"legacy","windows":{"editor":{"channels":["el:rendererReq","el:mainResp"],"web":{"csp":"original-editor-offline"}}}}"#;

fn fixture_digest(value: &str) -> [u8; 32] {
    assert_eq!(value.len(), 64, "independent fixture receipt width");
    let mut digest = [0_u8; 32];
    for (index, pair) in value.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        digest[index] = u8::from_str_radix(std::str::from_utf8(pair).expect("literal hex"), 16)
            .expect("independent literal receipt");
    }
    digest
}

fn approved() -> ApprovedGraphCaptureInput {
    // Frozen independent fixture receipts from GH499 before this producer and
    // serializer. Never derive expected provider hashes from an observed graph.
    ApprovedGraphCaptureInput {
        expected_package_sha256: fixture_digest(
            "36f0819d6ec665ae79fc6fd13256fed97a93c6497b05c8e5e27f51c31c163dee",
        ),
        expected_lock_sha256: fixture_digest(
            "fa43830d726d04578607c5d9566be4198718db3bbe914b73091c288617c3476b",
        ),
        expected_package_trees: [
            "7e57f5030f61b455e6c7aecfd1554bdf1334cf9c5a98024ea388bc729b95646f",
            "24cb3148684ef325d0f0488f677f7d79c01be1ae881ab72cd758da75028fcec1",
            "e8893aeac32cb4828dce4360dd0fb432b51bf4d403a3f6b3e03b787017ff7e01",
        ]
        .map(fixture_digest),
    }
}

fn retained_directory(path: &Path) -> File {
    #[cfg(target_os = "macos")]
    {
        File::open(path).expect("retained fixture directory")
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
            FILE_SHARE_WRITE,
        };
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)
            .expect("retained fixture directory")
    }
}

struct Fixture {
    owned: tempfile::TempDir,
    root: PathBuf,
    held: File,
    selected: SelectedRendererSource,
}

impl Fixture {
    fn new() -> Self {
        Self::with_preload(PRELOAD_BYTES)
    }

    fn with_preload(preload: &[u8]) -> Self {
        let owned = tempfile::tempdir().expect("private graph fixture");
        let root = owned.path().join("copied-app");
        fs::create_dir(&root).expect("owned copied app");
        for (name, bytes) in [
            (MAIN, b"// Inert app source; never execute.\n".as_slice()),
            (
                "client/assets/nested/editor.html",
                b"<html>different editor</html>\n",
            ),
            ("client/assets/styles.css", b"body { margin: 0; }\n"),
            (PRELOAD, preload),
            ("package.json", PACKAGE.as_bytes()),
            ("package-lock.json", LOCK.as_bytes()),
            (
                "node_modules/electron/package.json",
                ELECTRON_PACKAGE.as_bytes(),
            ),
            (
                "node_modules/electron/dist/index.js",
                b"export const neverEvaluate = \"FIRST_PARTY_FIXTURE_ONLY\";\n",
            ),
            (
                "node_modules/@keld/api/package.json",
                b"{\"name\":\"@keld/api\",\"version\":\"0.0.1\"}\n",
            ),
            (
                "node_modules/@keld/kipc/package.json",
                b"{\"name\":\"@keld/kipc\",\"version\":\"0.0.1\"}\n",
            ),
            (
                "keld-launch-facts/owner.mjs",
                b"// exact generated bootstrap is graph-bound\n",
            ),
        ] {
            Self::write(&root, name, bytes);
        }
        let held = retained_directory(&root);
        let selected = SelectedRendererSource::new(
            "client/assets",
            "nested/editor.html",
            PRELOAD,
            Sha256::digest(preload).into(),
        )
        .expect("independent selected source data");
        Self {
            owned,
            root,
            held,
            selected,
        }
    }

    fn write(root: &Path, name: &str, bytes: &[u8]) {
        let path = root.join(name);
        fs::create_dir_all(path.parent().expect("parent")).expect("owned fixture directories");
        fs::write(path, bytes).expect("owned fixture bytes");
    }

    fn compile(&self) -> Result<Vec<u8>, crate::app_session::HostAppError> {
        make_graph_leaf_from_retained_root(
            &self.root,
            &self.held,
            &approved(),
            &self.selected,
            MAIN,
        )
    }
}

fn qualification() -> WindowsDistributionQualification {
    WindowsDistributionQualification {
        target: windows_graph_target(),
        provider_trees: approved().expected_package_trees,
    }
}

fn fixture_with_entry() -> Fixture {
    let f = Fixture::new();
    Fixture::write(
        &f.root,
        ORIGINAL_RUNTIME_ENTRY_PATH,
        &windows_original_entry_bootstrap_source(MAIN).expect("canonical Windows source"),
    );
    f
}

fn bind(
    f: &Fixture,
    q: Option<&WindowsDistributionQualification>,
) -> Result<AdmittedStageGraph, crate::app_session::HostAppError> {
    let bytes = f.compile()?;
    fs::write(f.root.join(GRAPH_FILE), &bytes).expect("same captured leaf");
    bind_with_qualification(
        &f.root,
        &f.held,
        Sha256::digest(&bytes).into(),
        Path::new(MAIN),
        &f.selected,
        q,
    )
}

#[test]
fn production_boot8_refuses_even_a_self_consistent_real_graph_without_receipt() {
    let f = fixture_with_entry();
    let bytes = f.compile().expect("fixture graph");
    fs::write(f.root.join(GRAPH_FILE), &bytes).expect("same graph");
    let missing = bind_with_qualification(
        &f.root,
        &f.held,
        Sha256::digest(&bytes).into(),
        Path::new(MAIN),
        &f.selected,
        None,
    )
    .expect_err("an explicit missing qualification always refuses");
    assert!(
        missing
            .to_string()
            .contains("no independently qualified Windows target/provider"),
        "{missing}"
    );
    let qualified = qualified_windows_distribution();
    #[cfg(all(target_arch = "x86_64", target_env = "msvc"))]
    {
        let qualified = qualified.expect("the reviewed Windows target has a compiled receipt");
        assert_eq!(qualified.target(), "x86_64-pc-windows-msvc");
        assert_ne!(
            qualified.provider_trees(),
            &approved().expected_package_trees
        );
    }
    #[cfg(not(all(target_arch = "x86_64", target_env = "msvc")))]
    assert!(
        qualified.is_none(),
        "other Windows targets remain unqualified"
    );
    let error = read_windows_bound_graph_from_retained_root(
        &f.root,
        &f.held,
        Sha256::digest(&bytes).into(),
        Path::new(MAIN),
        &f.selected,
    )
    .expect_err("inert fixture providers cannot use the production receipt");
    #[cfg(all(target_arch = "x86_64", target_env = "msvc"))]
    assert!(
        error
            .to_string()
            .contains("external provider identity differs"),
        "{error}"
    );
    #[cfg(not(all(target_arch = "x86_64", target_env = "msvc")))]
    assert!(
        error
            .to_string()
            .contains("no independently qualified Windows target/provider"),
        "{error}"
    );
}

#[test]
fn target_and_provider_receipts_cannot_be_replaced_by_matching_project_data() {
    let f = fixture_with_entry();
    let mut foreign = qualification();
    foreign.target = "foreign-target";
    let error = bind(&f, Some(&foreign)).expect_err("foreign target");
    assert!(
        error.to_string().contains("foreign build target"),
        "{error}"
    );
    let mut wrong_provider = qualification();
    wrong_provider.provider_trees[1][0] ^= 1;
    let error = bind(&f, Some(&wrong_provider)).expect_err("independent provider mismatch");
    assert!(
        error
            .to_string()
            .contains("external provider identity differs"),
        "{error}"
    );
}

#[test]
fn exact_generated_entry_file_is_pinned_until_the_actual_graph_owner_drops() {
    let f = fixture_with_entry();
    let graph = bind(&f, Some(&qualification())).expect("inert internal fixture receipt");
    let path = f.root.join(ORIGINAL_RUNTIME_ENTRY_PATH);
    assert_eq!(
        graph
            .windows_runtime_entry(&f.root, Path::new(MAIN))
            .expect("same owner"),
        path
    );
    assert!(
        graph
            .windows_runtime_entry(&f.root.join("other"), Path::new(MAIN))
            .is_err()
    );
    assert!(
        graph
            .windows_runtime_entry(&f.root, Path::new("other.mjs"))
            .is_err()
    );
    assert!(
        fs::write(&path, b"replacement").is_err(),
        "actual FILE_SHARE_READ denies writes"
    );
    assert!(
        fs::remove_file(&path).is_err(),
        "actual held file denies deletion"
    );
    drop(graph);
    fs::write(&path, b"replacement").expect("last entry owner actually released");
}

#[test]
fn a_self_consistent_graph_cannot_change_or_omit_the_canonical_entry() {
    let f = fixture_with_entry();
    Fixture::write(
        &f.root,
        ORIGINAL_RUNTIME_ENTRY_PATH,
        b"// foreign self-consistent source\n",
    );
    let error = bind(&f, Some(&qualification())).expect_err("graph hash is not template authority");
    assert!(
        error
            .to_string()
            .contains("graph does not pin canonical bytes"),
        "{error}"
    );
    fs::remove_file(f.root.join(ORIGINAL_RUNTIME_ENTRY_PATH)).expect("no retained admitted owner");
    let error = bind(&f, Some(&qualification())).expect_err("entry missing");
    assert!(
        error.to_string().contains("canonical entry is absent"),
        "{error}"
    );
}

#[test]
fn retained_root_and_original_digest_are_checked_before_graph_admission() {
    let f = fixture_with_entry();
    let bytes = f.compile().expect("fixture graph");
    fs::write(f.root.join(GRAPH_FILE), &bytes).expect("same graph");
    let error = bind_with_qualification(
        &f.root,
        &f.held,
        [0; 32],
        Path::new(MAIN),
        &f.selected,
        Some(&qualification()),
    )
    .expect_err("wrong compiled digest");
    assert!(error.to_string().contains("graph hash differs"), "{error}");
    let other = Fixture::new();
    let error = bind_with_qualification(
        &other.root,
        &f.held,
        Sha256::digest(&bytes).into(),
        Path::new(MAIN),
        &f.selected,
        Some(&qualification()),
    )
    .expect_err("a foreign retained root cannot select this graph");
    assert!(
        error.to_string().contains("root was substituted"),
        "{error}"
    );
}

#[test]
fn retained_graph_rechecks_file_bytes_and_same_byte_preload_replacements() {
    use keld_runtime::primary::RoleSourceRecheck;

    let fixture = fixture_with_entry();
    let graph = bind(&fixture, Some(&qualification())).expect("retained inert source");
    RoleSourceRecheck::recheck(&graph).expect("unchanged graph before the role attempt");
    let preload = fixture.root.join(PRELOAD);
    assert_eq!(
        graph
            .read_selected_preload_bytes(&preload)
            .expect("selected bytes"),
        PRELOAD_BYTES
    );
    assert!(
        graph
            .read_selected_preload_bytes(&fixture.root.join(MAIN))
            .is_err()
    );

    fs::write(fixture.root.join(MAIN), b"// changed source").expect("change the actual fixture");
    let error = RoleSourceRecheck::recheck(&graph).expect_err("the original entry changed");
    assert!(error.to_string().contains("file size"), "{error}");
    fs::write(
        fixture.root.join(MAIN),
        b"// Inert app source; never execute.\n",
    )
    .expect("restore exact original bytes");
    graph.recheck().expect("restored source bytes");

    let previous = fixture.root.join("preload-before.cjs");
    fs::rename(&preload, &previous).expect("preserve the original file identity");
    fs::write(&preload, PRELOAD_BYTES).expect("different file with identical bytes");
    fs::remove_file(previous).expect("restore graph membership");
    let error = graph
        .read_selected_preload_bytes(&preload)
        .expect_err("different file identity");
    assert!(
        error.to_string().contains("selected file replaced"),
        "{error}"
    );
}

#[test]
fn provider_preflight_uses_independent_pinned_subtree_receipts() {
    let fixture = fixture_with_entry();
    let pins = approved().expected_package_trees;
    verify_provider_trees_from_retained_root(&fixture.root, &fixture.held, &pins)
        .expect("unchanged fixture providers");
    fs::write(
        fixture.root.join("node_modules/electron/dist/index.js"),
        b"// changed provider",
    )
    .expect("change one physical provider member");
    let error = verify_provider_trees_from_retained_root(&fixture.root, &fixture.held, &pins)
        .expect_err("provider content differs");
    assert!(
        error
            .to_string()
            .contains("external provider identity differs"),
        "{error}"
    );
}

#[test]
fn schema8_boot_files_require_retained_stage_and_compiled_provider_identity() {
    use crate::app_session::{
        BOOT_FILE, PERMISSIONS_FILE, WindowsBootMode, validate_windows_boot_files,
        validate_windows_boot_files_from,
    };

    const POLICY: &[u8] = br#"{"profile":"legacy"}"#;
    let fixture = fixture_with_entry();
    let graph = fixture.compile().expect("valid inert graph");
    Fixture::write(&fixture.root, GRAPH_FILE, &graph);
    Fixture::write(&fixture.root, PERMISSIONS_FILE, POLICY);
    let boot = serde_json::json!({
        "schema": 8,
        "name": "Editor",
        "entry": MAIN,
        "permissions":{
            "file":PERMISSIONS_FILE,
            "content_sha256":format!("sha256:{:x}", Sha256::digest(POLICY)),
        },
        "graph":{
            "file":GRAPH_FILE,
            "content_sha256":format!("sha256:{:x}", Sha256::digest(&graph)),
        },
        "rendererSource":{"root":"client/assets","entry":"nested/editor.html"},
        "preload":{"path": PRELOAD,"content_sha256":format!("sha256:{:x}", Sha256::digest(PRELOAD_BYTES))},
    });
    Fixture::write(&fixture.root, BOOT_FILE, boot.to_string().as_bytes());
    let Err(path_only) =
        validate_windows_boot_files(fixture.root.clone(), WindowsBootMode::DevStage)
    else {
        panic!("a pathname is not source custody");
    };
    assert!(
        path_only
            .to_string()
            .contains("requires a retained owner-private stage directory")
    );

    let Err(retained) = validate_windows_boot_files_from(
        fixture.root.clone(),
        WindowsBootMode::DevStage,
        Some(&fixture.held),
    ) else {
        panic!("fixture is unqualified");
    };
    let message = retained.to_string();
    assert!(
        message.contains("external provider identity differs")
            || message.contains("no independently qualified Windows target/provider"),
        "{message}"
    );
}

#[test]
fn schema8_resource_handoff_binds_the_selected_document_and_guard_receipt() {
    use keld_guard::{AdmittedRootUrl, RootRelativeComponents};

    let fixture = fixture_with_entry();
    let (graph, policy, digest) = original_graph_and_policy(&fixture);
    let source = graph
        .prepare_windows_web_source(policy)
        .expect("retained resource owner");
    assert_eq!(source.window_key(), "editor");
    assert_eq!(source.verified_manifest_sha256(), digest);

    let code_root = fixture
        .root
        .join("client/assets")
        .canonicalize()
        .expect("real code root");
    let locator = AdmittedRootUrl::from_normalized_drive_path(&code_root).expect("local drive");
    let document =
        RootRelativeComponents::from_graph_path("nested/editor.html").expect("entry path");
    let entry_uri = locator
        .url_for(&document, Some("test=%252f"))
        .expect("entry URL");
    let query = source
        .qualify_original_entry_uri(&entry_uri)
        .expect("exact selected entry");
    assert_eq!(query.as_optional_str(), Ok(Some("test=%252f")));
    let asset = RootRelativeComponents::from_graph_path("styles.css").expect("included asset path");
    let other_uri = locator.url_for(&asset, None).expect("asset URL");
    assert!(source.qualify_original_entry_uri(&other_uri).is_err());
}

fn original_graph_and_policy(
    fixture: &Fixture,
) -> (AdmittedStageGraph, keld_guard::ResolvedWindowCsp, [u8; 32]) {
    let graph = bind(fixture, Some(&qualification())).expect("admitted retained graph fixture");
    let (policy, digest) = original_fixture_policy(fixture);
    (graph, policy, digest)
}

fn original_fixture_policy(fixture: &Fixture) -> (keld_guard::ResolvedWindowCsp, [u8; 32]) {
    use keld_guard::verified_manifest::load_verified_manifest;

    const POLICY: &[u8] =
        br#"{"profile":"legacy","windows":{"editor":{"web":{"csp":"original-editor-offline"}}}}"#;
    let path = fixture.owned.path().join("verified-policy.json");
    fs::write(&path, POLICY).expect("fixture policy");
    let digest = Sha256::digest(POLICY).into();
    let manifest =
        load_verified_manifest(File::open(&path).expect("retained manifest"), path, digest)
            .expect("digest-verified manifest");
    let policy = manifest
        .resolve_unique_original_window_csp()
        .expect("unique editor policy");
    (policy, digest)
}

pub(in crate::app_session) fn prepared_pinned_launch_source(
    provider_root: &Path,
    entry: &str,
) -> (
    tempfile::TempDir,
    crate::app_session::original_webapp::PreparedOriginalSource,
    PathBuf,
    &'static Path,
) {
    use crate::app_session::original_webapp::PreparedOriginalSource;
    use std::sync::Arc;

    let mut fixture = fixture_with_entry();
    fixture.root = fixture.root.canonicalize().expect("verbatim fixture root");
    for name in ["electron", "@keld/api", "@keld/kipc"] {
        copy_provider_tree(
            &provider_root.join(name),
            &fixture.root.join("node_modules").join(name),
        )
        .expect("disposable copy of the qualified provider");
    }
    Fixture::write(&fixture.root, MAIN, entry.as_bytes());
    let mut approved = approved();
    let qualification = qualified_windows_distribution().expect("qualified Windows x64 tuple");
    approved.expected_package_trees = *qualification.provider_trees();
    let bytes = make_graph_leaf_from_retained_root(
        &fixture.root,
        &fixture.held,
        &approved,
        &fixture.selected,
        MAIN,
    )
    .expect("capture exact qualified providers and fixture source");
    Fixture::write(&fixture.root, GRAPH_FILE, &bytes);
    let graph = read_windows_bound_graph_from_retained_root(
        &fixture.root,
        &fixture.held,
        Sha256::digest(bytes).into(),
        Path::new(MAIN),
        &fixture.selected,
    )
    .expect("production graph and provider admission");
    let (policy, _) = original_fixture_policy(&fixture);
    let source =
        PreparedOriginalSource::prepare(Arc::new(graph), policy, None).expect("verified fixture");
    (fixture.owned, source, fixture.root, Path::new(MAIN))
}

/// One fixed independent B2 receipt shared by the existing authenticated
/// two-generation import witness and the new native original-window join.
fn b2_witness_provider_trees() -> [[u8; 32]; 3] {
    [
        "720d55229d9de0ad445b6f4bd1f85ca17126e0313137d2e937649a3c5c050568",
        "b978938157ce21de17a869446a0c643e819b4fdb63d04135aae9fd4a5a44a60b",
        "eb8e17c8f7283fe3309526499d95f6997feb44b452f98ee17dd9945f2cae8bd6",
    ]
    .map(fixture_digest)
}

/// Independent, fixed W6 a3f70d52 test-only provider tuple. These published
/// selected-input pins remain separate from BOTH the old B2 tuple and the
/// production Windows distribution qualification. The W4 verifier rehashes
/// the W6 canonical archives, installed trees and exact graph declarations.
#[cfg(all(windows, keld_core_native_renderer_main))]
fn b2_public_sdk_provider_trees() -> [[u8; 32]; 3] {
    [
        "7b53619f4b2ca4ded3cb0fdf83fb1da66b390e7c347596a5c446cca375100ca8",
        "b978938157ce21de17a869446a0c643e819b4fdb63d04135aae9fd4a5a44a60b",
        "eb8e17c8f7283fe3309526499d95f6997feb44b452f98ee17dd9945f2cae8bd6",
    ]
    .map(fixture_digest)
}

/// Private receipt for the independently qualified b71c8edb joined SDK. This is
/// fixture-only: it never changes the compiled distribution qualification.
pub(in crate::app_session) fn prepared_witness_launch_source(
    provider_root: &Path,
    entry: &str,
) -> (
    tempfile::TempDir,
    crate::app_session::original_webapp::PreparedOriginalSource,
    PathBuf,
    &'static Path,
) {
    use crate::app_session::original_webapp::PreparedOriginalSource;
    use std::sync::Arc;

    let mut fixture = fixture_with_entry();
    fixture.root = fixture.root.canonicalize().expect("verbatim fixture root");
    for name in ["electron", "@keld/api", "@keld/kipc"] {
        copy_provider_tree(
            &provider_root.join(name),
            &fixture.root.join("node_modules").join(name),
        )
        .expect("disposable copy of the recorded witness provider");
    }
    Fixture::write(&fixture.root, MAIN, entry.as_bytes());
    let mut expected = approved();
    expected.expected_package_trees = b2_witness_provider_trees();
    let qualification = WindowsDistributionQualification {
        target: windows_graph_target(),
        provider_trees: expected.expected_package_trees,
    };
    let bytes = make_graph_leaf_from_retained_root(
        &fixture.root,
        &fixture.held,
        &expected,
        &fixture.selected,
        MAIN,
    )
    .expect("capture exact joined witness providers");
    Fixture::write(&fixture.root, GRAPH_FILE, &bytes);
    let graph = bind_with_qualification(
        &fixture.root,
        &fixture.held,
        Sha256::digest(bytes).into(),
        Path::new(MAIN),
        &fixture.selected,
        Some(&qualification),
    )
    .expect("private witness receipt binds the selected providers");
    let (policy, _) = original_fixture_policy(&fixture);
    let source =
        PreparedOriginalSource::prepare(Arc::new(graph), policy, None).expect("verified fixture");
    (fixture.owned, source, fixture.root, Path::new(MAIN))
}

fn copy_provider_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for member in fs::read_dir(from)? {
        let member = member?;
        let destination = to.join(member.file_name());
        let kind = member.file_type()?;
        if kind.is_dir() {
            copy_provider_tree(&member.path(), &destination)?;
        } else if kind.is_file() {
            fs::copy(member.path(), destination)?;
        } else {
            return Err(std::io::Error::other("unqualified provider fixture member"));
        }
    }
    Ok(())
}

pub(in crate::app_session) fn retained_original_window_resources() -> (
    tempfile::TempDir,
    std::sync::Arc<keld_wv::resource_source::AdmittedWebAppSource>,
    std::sync::Arc<keld_wv::preload_image::AppPreloadImage>,
) {
    use std::sync::Arc;

    let fixture = fixture_with_entry();
    let (graph, policy, _) = original_graph_and_policy(&fixture);
    let source = graph
        .prepare_windows_web_source(policy)
        .expect("retained resource owner");
    let image = keld_wv::preload_image::AppPreloadBudget::default()
        .reserve_window()
        .expect("fixture preload budget")
        .from_qualified_graph(
            graph
                .read_selected_preload_bytes(&fixture.root.join(PRELOAD))
                .expect("exact selected bytes"),
            Sha256::digest(PRELOAD_BYTES).into(),
            Vec::new(),
            [("fixture".to_owned(), "1.0.0".to_owned())].into(),
        )
        .expect("fixture preload image");
    (fixture.owned, source, Arc::new(image))
}

pub(in crate::app_session) fn prepared_original_window_source(
    name: keld_wv::ApplicationNameForUserAgent,
) -> (
    tempfile::TempDir,
    std::sync::Arc<crate::app_session::original_webapp::PreparedOriginalSource>,
    PathBuf,
) {
    use crate::app_session::original_webapp::PreparedOriginalSource;
    use std::sync::Arc;

    let fixture = fixture_with_entry();
    let (graph, policy, _) = original_graph_and_policy(&fixture);
    let selected = fixture.root.join(PRELOAD);
    let prepared = PreparedOriginalSource::prepare(Arc::new(graph), policy, Some(name))
        .expect("prepared verified original source");
    (fixture.owned, Arc::new(prepared), selected)
}

/// Actual public preload registration for the opt-in Windows native route case.
/// Default graph fixtures keep their original inert bytes and provider receipts.
#[cfg(all(keld_core_native_renderer_main, windows))]
pub(in crate::app_session) fn prepared_original_route_source(
    name: keld_wv::ApplicationNameForUserAgent,
    early_listener: bool,
    roundtrip: bool,
    request_roundtrip: bool,
) -> (
    tempfile::TempDir,
    std::sync::Arc<crate::app_session::original_webapp::PreparedOriginalSource>,
    PathBuf,
    crate::app_session::GuardSnapshot,
) {
    use crate::app_session::original_webapp::PreparedOriginalSource;
    use std::sync::Arc;

    let preload: &[u8] = if request_roundtrip {
        include_bytes!("../tests/fixtures/core_original_request_preload.cjs")
    } else if roundtrip {
        include_bytes!("../tests/fixtures/core_original_roundtrip_preload.cjs")
    } else if early_listener {
        include_bytes!("../tests/fixtures/core_original_early_listener_preload.cjs")
    } else {
        include_bytes!("../tests/fixtures/core_original_route_preload.cjs")
    };
    let fixture = Fixture::with_preload(preload);
    if request_roundtrip {
        Fixture::write(
            &fixture.root,
            "client/assets/nested/editor.html",
            b"<!doctype html><html><body>Original request<script src=\"request.js\"></script></body></html>\n",
        );
        Fixture::write(
            &fixture.root,
            "client/assets/nested/request.js",
            include_bytes!("../tests/fixtures/core_original_request_page.js"),
        );
    } else if roundtrip {
        Fixture::write(
            &fixture.root,
            "client/assets/nested/editor.html",
            b"<!doctype html><html><body>Original roundtrip<script src=\"roundtrip.js\"></script></body></html>\n",
        );
        Fixture::write(
            &fixture.root,
            "client/assets/nested/roundtrip.js",
            include_bytes!("../tests/fixtures/core_original_roundtrip_page.js"),
        );
    } else if early_listener {
        Fixture::write(
            &fixture.root,
            "client/assets/nested/editor.html",
            b"<!doctype html><html><body>Early original listener<script src=\"early-listener.js\"></script></body></html>\n",
        );
        Fixture::write(
            &fixture.root,
            "client/assets/nested/early-listener.js",
            include_bytes!("../tests/fixtures/core_original_early_listener_page.js"),
        );
    }
    Fixture::write(
        &fixture.root,
        ORIGINAL_RUNTIME_ENTRY_PATH,
        &windows_original_entry_bootstrap_source(MAIN).expect("canonical Windows source"),
    );
    let graph =
        bind(&fixture, Some(&qualification())).expect("admitted original route graph fixture");
    const NATIVE_POLICY: &[u8] = br#"{"profile":"legacy","windows":{"editor":{"channels":["el:nativeProbe"],"web":{"csp":"original-editor-offline"}}}}"#;
    let policy_bytes = if request_roundtrip {
        ORIGINAL_REQUEST_POLICY
    } else {
        NATIVE_POLICY
    };
    let path = fixture.owned.path().join("verified-route-policy.json");
    fs::write(&path, policy_bytes).expect("fixture-only exact channel grant");
    let verified = keld_guard::verified_manifest::load_verified_manifest(
        File::open(&path).expect("retained route manifest"),
        path,
        Sha256::digest(policy_bytes).into(),
    )
    .expect("same digest-verified route policy");
    let policy = verified
        .resolve_unique_original_window_csp()
        .expect("same original editor source policy");
    let guard = crate::app_session::GuardSnapshot::prepare(verified)
        .expect("existing immutable Guard/FS policy owner");
    let selected = fixture.root.join(PRELOAD);
    let prepared = PreparedOriginalSource::prepare(Arc::new(graph), policy, Some(name))
        .expect("real original registration source");
    (fixture.owned, Arc::new(prepared), selected, guard)
}

pub(in crate::app_session) fn prepared_original_launch_source() -> (
    tempfile::TempDir,
    crate::app_session::original_webapp::PreparedOriginalSource,
    PathBuf,
    &'static Path,
) {
    use crate::app_session::original_webapp::PreparedOriginalSource;
    use std::sync::Arc;
    let mut fixture = fixture_with_entry();
    fixture.root = fixture.root.canonicalize().expect("verbatim fixture root");
    let (graph, policy, _) = original_graph_and_policy(&fixture);
    let source = PreparedOriginalSource::prepare(Arc::new(graph), policy, None)
        .expect("prepare the same selected source");
    (fixture.owned, source, fixture.root, Path::new(MAIN))
}

#[test]
fn windows_provider_custody_blocks_replacement_until_graph_retirement() {
    let f = fixture_with_entry();
    let graph =
        std::sync::Arc::new(bind(&f, Some(&qualification())).expect("qualified fixture graph"));
    let successor = graph.clone();
    for relative in [
        "node_modules/electron/dist/index.js",
        "node_modules/@keld/api/package.json",
        "node_modules/@keld/kipc/package.json",
    ] {
        let path = f.root.join(relative);
        assert_ne!(
            fs::read(&path).expect("provider remains readable"),
            [] as [u8; 0]
        );
        assert!(
            fs::write(&path, b"substituted").is_err(),
            "provider write must fail: {relative}"
        );
        assert!(
            fs::remove_file(&path).is_err(),
            "provider deletion must fail: {relative}"
        );
    }
    let provider = f.root.join("node_modules/@keld/kipc");
    let moved = f.root.join("node_modules/@keld/moved");
    assert!(
        fs::rename(&provider, &moved).is_err(),
        "provider namespace must stay stable"
    );
    graph.recheck().expect("graph remains valid while retained");
    drop(graph);
    assert!(
        fs::write(
            f.root.join("node_modules/@keld/kipc/package.json"),
            b"early"
        )
        .is_err(),
        "a successor retaining the graph keeps custody"
    );
    drop(successor);
    fs::write(
        f.root.join("node_modules/@keld/kipc/package.json"),
        b"released",
    )
    .expect("last graph owner releases provider");
    fs::rename(provider, moved).expect("provider directory releases after retirement");
}

#[test]
fn windows_provider_custody_refuses_an_already_open_writer() {
    use std::os::windows::fs::OpenOptionsExt as _;
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};

    let f = fixture_with_entry();
    let writer = fs::OpenOptions::new()
        .write(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(f.root.join("node_modules/@keld/kipc/package.json"))
        .expect("open competing writer");
    assert!(
        bind(&f, Some(&qualification())).is_err(),
        "cannot admit a provider whose bytes remain writable"
    );
    drop(writer);
    bind(&f, Some(&qualification())).expect("same unchanged fixture binds after writer release");
}

#[test]
fn failed_provider_custody_releases_previously_opened_files() {
    use std::os::windows::fs::OpenOptionsExt as _;
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};

    let f = fixture_with_entry();
    let bytes = f.compile().expect("fixture graph");
    fs::write(f.root.join(GRAPH_FILE), &bytes).expect("graph leaf");
    let digest = Sha256::digest(&bytes).into();
    let parsed = super::parse_bound_graph(&bytes, digest, Path::new(MAIN)).expect("bound graph");
    let mut graph = super::bind_bound_graph(&f.root, &f.held, &bytes, digest, parsed)
        .expect("pre-custody graph");
    let writer = fs::OpenOptions::new()
        .write(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(f.root.join("node_modules/electron/package.json"))
        .expect("hold competing writer at later provider");
    assert!(graph.retain_windows_providers().is_err());
    let earlier = f.root.join("node_modules/@keld/api/package.json");
    let original = fs::read(&earlier).expect("earlier provider bytes");
    fs::write(&earlier, original).expect("failed partial acquisition released earlier provider");
    drop(writer);
    graph
        .retain_windows_providers()
        .expect("retry after conflicting writer retires");
}
