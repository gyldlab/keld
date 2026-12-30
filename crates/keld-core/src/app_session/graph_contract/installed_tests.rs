//! Independent literal source/provider receipts exercise the retained installed
//! graph owner. No fixture JavaScript is evaluated or passed off as real draw.io.

use std::fs::{self, File, OpenOptions};
use std::io::{Seek as _, SeekFrom, Write as _};
use std::os::unix::fs::{MetadataExt as _, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use sha2::{Digest as _, Sha256};

use super::{
    AdmittedStageGraph, ApprovedGraphCaptureInput, GRAPH_FILE, SelectedRendererSource,
    collect_census_children, graph_error, make_graph_leaf_from_retained_root, on_workers,
    read_bound_graph_leaf_from_retained_root,
};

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

struct Fixture {
    _owned: tempfile::TempDir,
    root: PathBuf,
    held: File,
    selected: SelectedRendererSource,
}

impl Fixture {
    fn new() -> Self {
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
            (PRELOAD, PRELOAD_BYTES),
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
        let held = File::open(&root).expect("retained root");
        let selected = SelectedRendererSource::new(
            "client/assets",
            "nested/editor.html",
            PRELOAD,
            Sha256::digest(PRELOAD_BYTES).into(),
        )
        .expect("independent selected source data");
        Self {
            _owned: owned,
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

    fn admitted(&self) -> AdmittedStageGraph {
        let bytes = self.compile().expect("independently pinned copied fixture");
        fs::write(self.root.join(GRAPH_FILE), &bytes).expect("fixed graph leaf");
        read_bound_graph_leaf_from_retained_root(
            &self.root,
            &self.held,
            Sha256::digest(&bytes).into(),
            MAIN,
            &self.selected,
        )
        .expect("bound graph and selected source")
    }
}

#[test]
fn retained_installed_graph_compiles_and_binds_an_unrelated_nested_editor() {
    let fixture = Fixture::new();
    let first = fixture.compile().expect("qualified inputs");
    assert_eq!(
        first,
        fixture
            .compile()
            .expect("same captured graph is deterministic")
    );
    let document: serde_json::Value = serde_json::from_slice(&first).expect("graph JSON");
    assert_eq!(document["schema"], "keld.stage.graph/v1");
    assert_eq!(document["entry"], MAIN);
    assert_eq!(document.as_object().expect("object").len(), 3);
    assert!(
        document["files"]
            .as_array()
            .expect("members")
            .iter()
            .any(|row| row["path"] == "keld-launch-facts/owner.mjs")
    );
    let graph = fixture.admitted();
    graph.recheck().expect("unchanged bound graph");
    assert_eq!(
        graph
            .read_selected_preload_bytes(&fixture.root.join(PRELOAD))
            .expect("selected preload"),
        PRELOAD_BYTES
    );
    let (code_root, assets, root, entry) = graph
        .verified_selected_source()
        .expect("private selected source")
        .into_parts();
    assert_eq!(root, fixture.root);
    assert_eq!(entry, Path::new("client/assets/nested/editor.html"));
    let retained = File::from(code_root)
        .metadata()
        .expect("actual retained code root");
    let selected = fs::metadata(root.join("client/assets")).expect("selected source directory");
    assert_eq!(
        (retained.dev(), retained.ino()),
        (selected.dev(), selected.ino())
    );
    assert_eq!(assets.len(), 2);
    let selected_asset = assets
        .iter()
        .find(|asset| asset.path == Path::new("nested/editor.html"))
        .expect("selected nested resource in verified inventory");
    assert_eq!(
        selected_asset.size,
        b"<html>different editor</html>\n".len() as u64
    );
    assert_eq!(
        selected_asset.sha256,
        <[u8; 32]>::from(Sha256::digest(b"<html>different editor</html>\n"))
    );
    assert!(!fixture.root.join("app-ran").exists());
}

#[test]
fn same_uid_in_place_preload_edit_revokes_even_restored_graph_bytes() {
    let fixture = Fixture::new();
    let graph = fixture.admitted();
    let selected = fixture.root.join(PRELOAD);
    let initial = fs::metadata(&selected).expect("selected inode");
    assert_eq!(
        graph
            .read_selected_preload_bytes(&selected)
            .expect("healthy original"),
        PRELOAD_BYTES
    );
    let mut held = OpenOptions::new()
        .write(true)
        .open(&selected)
        .expect("same-UID writer");
    let mut poisoned = PRELOAD_BYTES.to_vec();
    poisoned[0] ^= 1;
    held.write_all(&poisoned)
        .expect("in-place corruption without rename");
    held.flush().expect("flush poison");
    assert_eq!(fs::read(&selected).expect("poison visible"), poisoned);
    let changed = held.metadata().expect("same selected inode after write");
    assert_eq!(
        (initial.dev(), initial.ino(), initial.len()),
        (changed.dev(), changed.ino(), changed.len())
    );
    assert!(
        graph.read_selected_preload_bytes(&selected).is_err(),
        "same-inode altered source must never reach immutable image admission"
    );
    held.seek(SeekFrom::Start(0)).expect("seek for restore");
    held.write_all(PRELOAD_BYTES)
        .expect("restore original bytes");
    held.flush().expect("flush restore");
    assert_eq!(fs::read(&selected).expect("restored source"), PRELOAD_BYTES);
    assert!(
        graph.read_selected_preload_bytes(&selected).is_err(),
        "restoring bytes must not silently restore the previous graph's metadata custody"
    );
}

/// Opening a window reads one preload. Checking every file of the application
/// belongs to admission and to each new Bun generation, not to each window.
#[test]
fn a_new_window_checks_its_own_files_and_not_the_whole_application() {
    let fixture = Fixture::new();
    let graph = fixture.admitted();
    fs::write(fixture.root.join(MAIN), b"changed after admission").expect("other member");

    assert_eq!(
        graph
            .read_selected_preload_bytes(&fixture.root.join(PRELOAD))
            .expect("this window's own file is unchanged"),
        PRELOAD_BYTES
    );
    graph
        .recheck()
        .expect_err("the next generation must refuse the changed member");
}

#[test]
fn racing_same_uid_preload_writer_never_returns_unpinned_bytes() {
    let fixture = Fixture::new();
    let graph = fixture.admitted();
    let selected = fixture.root.join(PRELOAD);
    let original_identity = fs::metadata(&selected).expect("original identity");
    let continue_writing = Arc::new(AtomicBool::new(true));
    let (ready_tx, ready_rx) = mpsc::sync_channel(1);
    let writing = Arc::clone(&continue_writing);
    let path = selected.clone();
    let writer = std::thread::spawn(move || {
        let mut held = OpenOptions::new()
            .write(true)
            .open(&path)
            .expect("same-UID open");
        let mut poison = PRELOAD_BYTES.to_vec();
        let midpoint = poison.len() / 2;
        poison[midpoint] ^= 1;
        for index in 0..4096 {
            if !writing.load(Ordering::Acquire) {
                break;
            }
            held.seek(SeekFrom::Start(0)).expect("in-place seek");
            held.write_all(if index % 2 == 0 {
                poison.as_slice()
            } else {
                PRELOAD_BYTES
            })
            .expect("same-UID in-place write");
            if index == 0 {
                ready_tx.send(()).expect("release native race reader");
            }
            #[allow(
                clippy::disallowed_methods,
                reason = "spreads the writes over the race; not synchronization"
            )]
            std::thread::sleep(Duration::from_micros(100));
        }
        held.seek(SeekFrom::Start(0)).expect("restore seek");
        held.write_all(PRELOAD_BYTES).expect("restore exact image");
        held.flush().expect("restore flush");
    });
    ready_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("writer actually changed original inode");
    let mut unauthorized = None;
    for _ in 0..48 {
        if let Ok(bytes) = graph.read_selected_preload_bytes(&selected)
            && bytes != PRELOAD_BYTES
        {
            unauthorized = Some(bytes);
            break;
        }
    }
    continue_writing.store(false, Ordering::Release);
    writer.join().expect("writer restores and releases file");
    assert!(
        unauthorized.is_none(),
        "mutating in-place bytes escaped graph authentication"
    );
    let final_identity = fs::metadata(&selected).expect("retained inode after race");
    assert_eq!(
        (
            original_identity.dev(),
            original_identity.ino(),
            original_identity.len()
        ),
        (
            final_identity.dev(),
            final_identity.ino(),
            final_identity.len()
        )
    );
    assert_eq!(
        fs::read(&selected).expect("restored original bytes"),
        PRELOAD_BYTES
    );
    assert!(
        graph.read_selected_preload_bytes(&selected).is_err(),
        "same-UID writer must irreversibly invalidate old graph custody"
    );
}

#[test]
fn retained_graph_producer_requires_each_independent_expected_receipt() {
    let fixture = Fixture::new();
    for changed in 0..5 {
        let mut expected = approved();
        match changed {
            0 => expected.expected_package_sha256[0] ^= 1,
            1 => expected.expected_lock_sha256[0] ^= 1,
            index => expected.expected_package_trees[index - 2][0] ^= 1,
        }
        assert!(
            make_graph_leaf_from_retained_root(
                &fixture.root,
                &fixture.held,
                &expected,
                &fixture.selected,
                MAIN
            )
            .is_err(),
            "receipt {changed}"
        );
    }
}

#[test]
fn retained_graph_binding_rejects_wrong_graph_main_and_selected_preload() {
    let fixture = Fixture::new();
    let bytes = fixture.compile().expect("qualified graph");
    fs::write(fixture.root.join(GRAPH_FILE), &bytes).expect("fixed leaf");
    let hash: [u8; 32] = Sha256::digest(&bytes).into();
    assert!(
        read_bound_graph_leaf_from_retained_root(
            &fixture.root,
            &fixture.held,
            [0; 32],
            MAIN,
            &fixture.selected
        )
        .is_err()
    );
    assert!(
        read_bound_graph_leaf_from_retained_root(
            &fixture.root,
            &fixture.held,
            hash,
            "main/other.mjs",
            &fixture.selected
        )
        .is_err()
    );
    let wrong_preload =
        SelectedRendererSource::new("client/assets", "nested/editor.html", PRELOAD, [0; 32])
            .expect("data only");
    assert!(
        read_bound_graph_leaf_from_retained_root(
            &fixture.root,
            &fixture.held,
            hash,
            MAIN,
            &wrong_preload
        )
        .is_err()
    );
    let wrong_entry = SelectedRendererSource::new(
        "client/assets",
        "missing.html",
        PRELOAD,
        Sha256::digest(PRELOAD_BYTES).into(),
    )
    .expect("data only");
    assert!(
        read_bound_graph_leaf_from_retained_root(
            &fixture.root,
            &fixture.held,
            hash,
            MAIN,
            &wrong_entry
        )
        .is_err()
    );
}

#[test]
fn a_finder_folder_settings_file_does_not_change_the_graph() {
    let fixture = Fixture::new();
    let graph = fixture.admitted();
    let before = fixture.compile().expect("graph without Finder files");
    fs::write(fixture.root.join(".DS_Store"), b"finder").expect("root settings");
    fs::write(fixture.root.join("client/assets/.DS_Store"), b"finder").expect("nested settings");
    graph
        .recheck()
        .expect("Finder settings are not app members");
    assert_eq!(before, fixture.compile().expect("same producer graph"));

    // Only a regular file with that exact name is ignored.
    fs::remove_file(fixture.root.join(".DS_Store")).expect("remove settings");
    symlink(fixture.root.join(MAIN), fixture.root.join(".DS_Store")).expect("alias");
    assert!(graph.recheck().is_err());
}

#[test]
fn retained_graph_refuses_unlisted_files_empty_directories_and_symlinks() {
    for mutation in [
        "file",
        "empty-dir",
        "symlink",
        "changed-resource",
        "changed-bootstrap",
    ] {
        let fixture = Fixture::new();
        let graph = fixture.admitted();
        match mutation {
            "file" => fs::write(fixture.root.join("unlisted.json"), b"{}").expect("extra file"),
            "empty-dir" => {
                fs::create_dir(fixture.root.join("unlisted-directory")).expect("empty directory");
            }
            "symlink" => symlink(fixture.root.join(MAIN), fixture.root.join("alias.mjs"))
                .expect("untrusted alias"),
            "changed-resource" => fs::write(
                fixture.root.join("client/assets/styles.css"),
                b"body{display:none}\n",
            )
            .expect("changed resource"),
            "changed-bootstrap" => fs::write(
                fixture.root.join("keld-launch-facts/owner.mjs"),
                b"// changed\n",
            )
            .expect("changed fixed owner"),
            _ => unreachable!(),
        }
        assert!(graph.recheck().is_err(), "mutation {mutation}");
    }
}

#[test]
fn retained_graph_parser_is_closed_and_does_not_normalize_duplicate_or_unsorted_rows() {
    let fixture = Fixture::new();
    let bytes = fixture.compile().expect("qualified graph");
    let document: serde_json::Value = serde_json::from_slice(&bytes).expect("graph");
    let mut unknown = document.clone();
    unknown["grant"] = serde_json::json!("all");
    let mut reordered = document.clone();
    reordered["files"].as_array_mut().expect("rows").reverse();
    let mut duplicate = document.clone();
    let row = duplicate["files"][0].clone();
    duplicate["files"]
        .as_array_mut()
        .expect("rows")
        .insert(0, row);
    let text = String::from_utf8(bytes).expect("UTF8 graph");
    for broken in [
        unknown.to_string(),
        reordered.to_string(),
        duplicate.to_string(),
        text.replacen(
            "\"schema\":",
            "\"schema\":\"keld.stage.graph/v1\",\"schema\":",
            1,
        ),
        format!("{text} {{}}"),
    ] {
        fs::write(fixture.root.join(GRAPH_FILE), broken.as_bytes())
            .expect("invalid but digest-bound graph");
        assert!(
            read_bound_graph_leaf_from_retained_root(
                &fixture.root,
                &fixture.held,
                Sha256::digest(broken.as_bytes()).into(),
                MAIN,
                &fixture.selected
            )
            .is_err()
        );
    }
}

#[test]
fn census_stops_enumerating_at_the_first_entry_over_the_remaining_budget() {
    for (available, remaining, fetched, expected_len) in [
        (0, 0, 0, Some(0)),
        (1, 0, 1, None),
        (2, 2, 2, Some(2)),
        (5, 2, 3, None),
    ] {
        let seen = std::cell::Cell::new(0);
        let input = (0..available).map(|row| {
            seen.set(seen.get() + 1);
            Ok(row)
        });
        let result = collect_census_children(input, remaining);
        assert_eq!(seen.get(), fetched);
        match expected_len {
            Some(len) => assert_eq!(result.expect("within census budget").len(), len),
            None => assert!(
                result
                    .expect_err("first excess entry must refuse the census")
                    .to_string()
                    .contains("more than 65536 filesystem entries")
            ),
        }
    }
}

#[test]
fn retained_graph_parser_requires_object_syntax_at_both_levels() {
    let fixture = Fixture::new();
    let bytes = fixture.compile().expect("qualified graph");
    let document: serde_json::Value = serde_json::from_slice(&bytes).expect("graph");
    let positional_document =
        serde_json::json!([document["schema"], document["entry"], document["files"]]);
    let mut positional_row = document.clone();
    let row = &document["files"][0];
    positional_row["files"][0] = serde_json::json!([row["path"], row["size"], row["sha256"]]);
    for broken in [positional_document, positional_row] {
        let bytes = serde_json::to_vec(&broken).expect("JSON with positional struct");
        fs::write(fixture.root.join(GRAPH_FILE), &bytes).expect("digest-bound graph");
        let error = read_bound_graph_leaf_from_retained_root(
            &fixture.root,
            &fixture.held,
            Sha256::digest(&bytes).into(),
            MAIN,
            &fixture.selected,
        )
        .map(drop)
        .expect_err("positional struct is not a JSON object");
        assert!(error.to_string().contains("closed graph JSON"), "{error}");
    }
}

#[test]
fn file_hash_reads_exact_bytes_or_one_overrun_byte() {
    let content = b"bounded regular input";
    let exact = content.len() as u64;
    let (digest, count) = super::read_hash_bounded(&content[..], exact).expect("exact digest");
    assert_eq!(digest, <[u8; 32]>::from(Sha256::digest(content)));
    assert_eq!(count, exact);

    let mut longer = std::io::Cursor::new(content);
    let allowed = exact - 2;
    let (_, overrun) = super::read_hash_bounded(&mut longer, allowed).expect("overrun count");
    assert_eq!(overrun, allowed + 1);
    assert_eq!(longer.position(), overrun);
}

#[test]
fn workers_keep_item_order_and_report_the_first_refusal() {
    let items: Vec<usize> = (0..1000).collect();
    let done = on_workers(&items, 3, || (), |(), item| Ok(item * 2)).expect("all items");
    assert_eq!(done, items.iter().map(|item| item * 2).collect::<Vec<_>>());
    let none: [usize; 0] = [];
    let done = on_workers(&none, 3, || (), |(), item| Ok(*item)).expect("no items");
    assert_eq!(done, none);
    for _ in 0..50 {
        let error = on_workers(
            &items,
            3,
            || (),
            |(), item| {
                if *item >= 400 && item % 7 == 0 {
                    return Err(graph_error("fixture", item));
                }
                Ok(())
            },
        )
        .expect_err("refused items");
        assert!(error.to_string().contains("406"), "{error}");
    }
}

#[test]
fn item_of_a_failed_worker_refuses_the_graph() {
    let helper_failed = std::sync::atomic::AtomicBool::new(false);
    // The caller works alone when the system starts no helper thread, and then
    // nothing would ever set the flag.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let error = on_workers(
        &[0, 1],
        1,
        || (),
        |(), _| {
            if std::thread::current().name() == Some("keld-graph-read") {
                helper_failed.store(true, Ordering::Release);
                panic!("fixture worker failure");
            }
            while !helper_failed.load(Ordering::Acquire) {
                assert!(
                    std::time::Instant::now() < deadline,
                    "no helper thread took an item within 10 seconds"
                );
                std::thread::yield_now();
            }
            Ok(())
        },
    )
    .expect_err("one item was never verified");
    assert!(error.to_string().contains("was not verified"), "{error}");
}
