//! Test-only original-window request source bound to the exact B2 packed SDK.
//! This fixture uses the existing graph admission and immutable Guard owners.

use super::*;
use crate::app_session::GuardSnapshot;
use crate::app_session::original_webapp::PreparedOriginalSource;
use keld_wv::ApplicationNameForUserAgent;
use sha2::Digest as _;
use std::sync::Arc;

const PACKED_ROLE: &str = "main/b2-original-request-role.ts";

/// Preserve the original W6 request logic verbatim and replace only the
/// imports that resolve to the independently qualified B2 package trees.
/// The resulting bytes are written BEFORE graph capture and source admission.
pub(super) fn stage_packed_original_request_role() -> String {
    let mut source = include_str!("../../tests/fixtures/core_original_request_role.ts").to_owned();
    for (from, to) in [
        (
            "../../../../../../packages/@keld/electron/src/index.ts",
            "electron",
        ),
        (
            "../../../../../../packages/@keld/kipc/src/endpoint-value-codec.ts",
            "@keld/kipc/endpoint-value-codec",
        ),
        (
            "../../../../../../packages/@keld/api/src/window-codec.ts",
            "@keld/api/internal/window-codec",
        ),
    ] {
        assert_eq!(
            source.matches(from).count(),
            1,
            "original W6 source import changed; stop rather than silently fall back"
        );
        source = source.replacen(from, to, 1);
    }
    const OBSERVATION_IMPORTS: &str = r#"import { createHash as b2Hash } from "node:crypto";
import { readFileSync as b2Read, statSync as b2Stat } from "node:fs";
import { fileURLToPath as b2FilePath } from "node:url";
import { windowsDesktopSnapshotSelected as b2TransportExecuted } from "@keld/kipc";
"#;
    source.insert_str(0, OBSERVATION_IMPORTS);
    let declaration = "const response = \"original-main-response\";";
    assert_eq!(
        source.matches(declaration).count(),
        1,
        "original W6 response declaration changed"
    );
    let material = r#"
const b2PackedImports = [
  "electron", "@keld/api/internal/app", "@keld/kipc",
].map((specifier) => {
  const path = b2FilePath(import.meta.resolve(specifier));
  const stat = b2Stat(path, { bigint: true });
  return {
    specifier,
    path,
    sha256: b2Hash("sha256").update(b2Read(path)).digest("hex"),
    dev: String(stat.dev),
    ino: String(stat.ino),
  };
});
"#;
    source = source.replacen(declaration, &format!("{declaration}\n{material}"), 1);
    let report = "          main_requests: mainRequests,";
    assert_eq!(source.matches(report).count(), 1, "W6 report shape changed");
    source = source.replacen(
        report,
        concat!(
            "          main_requests: mainRequests,\n",
            "          b2_packed_imports: b2PackedImports,\n",
            "          b2_packed_transport_selected: b2TransportExecuted,"
        ),
        1,
    );
    assert!(
        !source.contains("../../../../../../packages/@keld/"),
        "packed role retains an accidental checkout runtime import"
    );
    source
}

/// Only the test process-main can request this fixture. The production
/// DevelopmentGraph still refuses before entering run_app_direct.
///
/// This reuses the real retained source/Guard gates, the same digest-pinned
/// provider-tree copies as the prior authenticated B2 witness, and the W6
/// original request page/preload. No test-only principal or policy bypass.
type PreparedRequest = (
    tempfile::TempDir,
    Arc<PreparedOriginalSource>,
    PathBuf,
    GuardSnapshot,
    PathBuf,
);

pub(in crate::app_session) fn prepared_packed_original_request_source(
    name: ApplicationNameForUserAgent,
    provider_root: &Path,
) -> PreparedRequest {
    prepare_request_source(name, provider_root, false)
}

/// Separate opt-in public API test fixture: the *new* W6 independently
/// measured three-tree tuple is fixed in test source. Nothing updates or
/// reclassifies the existing old B2 or production distribution pins.
pub(in crate::app_session) fn prepared_public_original_request_source(
    name: ApplicationNameForUserAgent,
    provider_root: &Path,
) -> PreparedRequest {
    prepare_request_source(name, provider_root, true)
}

fn prepare_request_source(
    name: ApplicationNameForUserAgent,
    provider_root: &Path,
    public_sdk: bool,
) -> PreparedRequest {
    if public_sdk {
        let selected = Path::new(
            r"E:\k8-w6-pack-requalification-20261124\fresh-drawio31-a3f70d52a2ae\node_modules",
        );
        assert_eq!(
            provider_root
                .canonicalize()
                .expect("real public SDK provider root"),
            selected
                .canonicalize()
                .expect("W6 selected new provider root"),
            "public SDK fixture must use exactly the independent W6 selected stage"
        );
    }
    let preload = include_bytes!("../../tests/fixtures/core_original_request_preload.cjs");
    let mut fixture = Fixture::with_preload(preload);
    fixture.root = fixture.root.canonicalize().expect("real staged root");
    for member in ["electron", "@keld/api", "@keld/kipc"] {
        copy_provider_tree(
            &provider_root.join(member),
            &fixture.root.join("node_modules").join(member),
        )
        .expect("copy exact selected packed provider trees without changing pinned hashes");
    }
    Fixture::write(
        &fixture.root,
        "client/assets/nested/editor.html",
        b"<!doctype html><html><body>Original packed request<script src=\"request.js\"></script></body></html>\n",
    );
    Fixture::write(
        &fixture.root,
        "client/assets/nested/request.js",
        include_bytes!("../../tests/fixtures/core_original_request_page.js"),
    );
    let source = stage_packed_original_request_role();
    let role = if public_sdk {
        super::public_original_request::stage_public_request_role(&source)
    } else {
        source
    };
    Fixture::write(&fixture.root, PACKED_ROLE, role.as_bytes());
    Fixture::write(
        &fixture.root,
        ORIGINAL_RUNTIME_ENTRY_PATH,
        &windows_original_entry_bootstrap_source(MAIN).expect("unchanged original entry"),
    );

    let mut expected = approved();
    expected.expected_package_trees = if public_sdk {
        b2_public_sdk_provider_trees()
    } else {
        b2_witness_provider_trees()
    };
    let qualification = WindowsDistributionQualification {
        target: windows_graph_target(),
        provider_trees: expected.expected_package_trees,
    };
    let captured = make_graph_leaf_from_retained_root(
        &fixture.root,
        &fixture.held,
        &expected,
        &fixture.selected,
        MAIN,
    )
    .expect("pinned graph producer must accept the actual packed source and preload");
    Fixture::write(&fixture.root, GRAPH_FILE, &captured);
    let graph = bind_with_qualification(
        &fixture.root,
        &fixture.held,
        Sha256::digest(&captured).into(),
        Path::new(MAIN),
        &fixture.selected,
        Some(&qualification),
    )
    .expect("existing graph verifier must match the pre-approved B2 tree digests");

    let policy_path = fixture
        .owned
        .path()
        .join("verified-packed-request-policy.json");
    fs::write(&policy_path, ORIGINAL_REQUEST_POLICY).expect("independent request policy");
    let verified = keld_guard::verified_manifest::load_verified_manifest(
        File::open(&policy_path).expect("retained actual manifest"),
        policy_path,
        Sha256::digest(ORIGINAL_REQUEST_POLICY).into(),
    )
    .expect("existing immutable Guard manifest digest");
    let csp = verified
        .resolve_unique_original_window_csp()
        .expect("same selected editor policy");
    let guard = GuardSnapshot::prepare(verified).expect("existing Guard policy");
    let prepared = PreparedOriginalSource::prepare(Arc::new(graph), csp, Some(name))
        .expect("actual retained original source");
    let selected = fixture.root.join(PRELOAD);
    let packed_role = fixture.root.join(PACKED_ROLE);
    (
        fixture.owned,
        Arc::new(prepared),
        selected,
        guard,
        packed_role,
    )
}

#[test]
fn packed_role_replaces_only_the_three_source_imports() {
    let role = stage_packed_original_request_role();
    assert!(role.contains("from \"electron\""));
    assert!(role.contains("from \"@keld/api/internal/app\""));
    assert!(role.contains("from \"@keld/kipc/endpoint-value-codec\""));
    assert!(role.contains("from \"@keld/api/internal/window-codec\""));
    assert!(role.contains("from \"@keld/kipc\""));
    assert!(role.contains("ROUTE_REQUEST_NEGATIVES"));
    assert!(role.contains("b2_packed_imports"));
}
