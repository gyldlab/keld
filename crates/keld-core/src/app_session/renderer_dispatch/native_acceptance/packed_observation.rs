//! Exact B2 packed module identities observed after the original native
//! WebView2 Source, lease and authenticated Runtime role were admitted.
//! Test-only: production never sees this inspection API.

use serde_json::Value;
use sha2::{Digest as _, Sha256};
use std::fs;
use std::path::Path;

pub(super) fn assert_packed_imports(preload: &Path, report: &Value) {
    let root = preload
        .parent()
        .and_then(Path::parent)
        .expect("retained original preload must remain inside its graph root");
    let observed = report["b2_packed_imports"]
        .as_array()
        .expect("actual Bun application must report its imported packed modules");
    let expected = [
        ("electron", root.join("node_modules/electron/dist/index.js")),
        (
            "@keld/api/internal/app",
            root.join("node_modules/@keld/api/app.js"),
        ),
        (
            "@keld/kipc",
            root.join("node_modules/@keld/kipc/transport.js"),
        ),
    ];
    assert_eq!(observed.len(), expected.len(), "no missing/extra provider");
    for (row, (specifier, expected_path)) in observed.iter().zip(expected) {
        assert_eq!(row["specifier"], specifier);
        let actual_path = row["path"]
            .as_str()
            .expect("actual imported Bun module location");
        assert_eq!(
            fs::canonicalize(actual_path).expect("actual imported module file"),
            fs::canonicalize(&expected_path).expect("same pinned graph-owned module"),
            "actual Bun module must be the graph's qualified packed provider"
        );
        let bytes = fs::read(&expected_path).expect("same packed module retained after import");
        assert_eq!(
            row["sha256"],
            format!("{:x}", Sha256::digest(bytes)),
            "resolved packed provider bytes must match the retained source graph"
        );
        // Bun reports physical Windows volume/inode. The existing graph binder
        // owns native file-handle admission; Core forbids new unsafe Win32 APIs.
        // These values are recorded, not claimed as a second native file ID check.
        assert!(
            row["dev"]
                .as_str()
                .is_some_and(|value| value.parse::<u64>().is_ok())
                && row["ino"]
                    .as_str()
                    .is_some_and(|value| { value.parse::<u64>().is_ok_and(|inode| inode != 0) }),
            "Bun must report its observed Windows volume and file index"
        );
    }
    assert_eq!(
        report["b2_packed_transport_selected"], true,
        "packed transport must execute with selected desktop snapshot facts"
    );
    println!(
        "KELD_CORE_B2_PACKED_IMPORTS_ACTUAL {}",
        report["b2_packed_imports"]
    );
    println!(
        "KELD_CORE_B2_PACKED_IMPORTS_CHECKED same_graph_provider=true packed_electron=true packed_api=true packed_main_transport=true worker_import_requires_separate_b2_witness=true immutable_bytes=true physical_file_ids_reported=true"
    );
}
