//! KEL-35: canonical `KELD-*` registry integrity.
//!
//! The registry file is the docs stub. These tests fail when:
//! - a code is listed twice
//! - an entry is missing `crate` / `message` / `fix`
//! - scanned crates, TypeScript package sources or workspace tools emit an unlisted code
//! - the registry lists a code the scanned sources do not emit
//!
//! Why: a deleted uniqueness check, an empty `fix`, or a new `KELD-WV-008` in
//! `error.rs` without a heading must fail CI. Scanning only developer-facing source
//! trees (not the whole repo) is the v0 scraper.

#![allow(clippy::expect_used, clippy::panic)] // extra test crate: expect/panic are assertion oracles

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

const REGISTRY_REL: &str = "docs/engineering/keld-error-codes.md";

const SCAN_REL: &[&str] = &[
    "crates/keld-ipc/src",
    "crates/keld-wv/src",
    "crates/keld-cli/src",
    "crates/keld-cli/templates",
    "crates/keld-guard/src",
    "crates/keld-runtime/src",
    "crates/keld-native/src",
    "crates/keld-compat/src",
    "crates/keld-core/src",
    "crates/keld-update/src",
    "crates/keld-pack/src",
    // keld-host was absent from this list, so the shipping host binary's error
    // codes sat outside the registry contract entirely. It emits KELD-CLI-044
    // today (main.rs:17), which is registered only because keld-cli/src/flags.rs
    // emits it too and IS scanned -- the coverage was accidental. A code added
    // to keld-host and nowhere else would have shipped unregistered.
    "crates/keld-host/src",
    // The elevated updater helper binary (KEL-270 T4d S9c) emits KELD-HELPER-*.
    "crates/keld-updater-helper/src",
    // The canonical TypeScript transport (GH-527 §4.4): the WorkerLink wake
    // codes KELD-IPC-022/025/026/027 are emitted only here. Before this entry
    // a TypeScript code was registered only when Rust emitted the same string.
    "packages/@keld/kipc/src",
    // Application-layer errors must not rely on Rust fixture copies.
    "packages/@keld/api/src",
    // Public Electron facade errors must not be silently invisible just
    // because no Rust binary emits the same KELD-COMPAT identifier.
    "packages/@keld/electron/src",
    // The migrated electron-updater emits its own typed COMPAT-050 refusal.
    // Registry parity must cover the real emitter, not a Rust shadow.
    "packages/@keld/electron-updater/src",
    "tools",
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct RegistryEntry {
    code: String,
    crate_name: String,
    message: String,
    fix: String,
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/keld-cli -> workspace root")
        .to_path_buf()
}

fn registry_path() -> PathBuf {
    workspace_root().join(REGISTRY_REL)
}

/// Pulls `KELD-AREA-001` and `KELD-AREA001` tokens (3+ digits).
fn extract_keld_codes(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 5 < bytes.len() {
        if &bytes[i..i + 5] != b"KELD-" {
            i += 1;
            continue;
        }
        let mut j = i + 5;
        while j < bytes.len() && bytes[j].is_ascii_uppercase() {
            j += 1;
        }
        if j == i + 5 {
            i += 1;
            continue;
        }
        if j < bytes.len() && bytes[j] == b'-' {
            j += 1;
        }
        let digit_start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j.saturating_sub(digit_start) >= 3 {
            out.push(text[i..j].to_owned());
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

fn parse_registry(text: &str) -> Result<Vec<RegistryEntry>, String> {
    let mut entries = Vec::new();
    let mut current: Option<String> = None;
    let mut crate_name: Option<String> = None;
    let mut message: Option<String> = None;
    let mut fix: Option<String> = None;

    let flush = |current: &mut Option<String>,
                 crate_name: &mut Option<String>,
                 message: &mut Option<String>,
                 fix: &mut Option<String>,
                 entries: &mut Vec<RegistryEntry>|
     -> Result<(), String> {
        let Some(code) = current.take() else {
            return Ok(());
        };
        let crate_name = crate_name.take().unwrap_or_default();
        let message = message.take().unwrap_or_default();
        let fix = fix.take().unwrap_or_default();
        if crate_name.is_empty() {
            return Err(format!("{code}: missing `- crate:`"));
        }
        if message.is_empty() {
            return Err(format!("{code}: missing `- message:`"));
        }
        if fix.is_empty() {
            return Err(format!(
                "{code}: missing `- fix:` (arch/07 §2 requires a fix)"
            ));
        }
        entries.push(RegistryEntry {
            code,
            crate_name,
            message,
            fix,
        });
        Ok(())
    };

    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("## ") {
            let heading = rest.trim();
            if heading.starts_with("KELD-") {
                flush(
                    &mut current,
                    &mut crate_name,
                    &mut message,
                    &mut fix,
                    &mut entries,
                )?;
                let extracted = extract_keld_codes(heading);
                if extracted.len() != 1 || extracted[0] != heading {
                    return Err(format!(
                        "heading `{heading}` is not a single KELD-* code (hyphenated or compact)"
                    ));
                }
                current = Some(heading.to_owned());
                crate_name = None;
                message = None;
                fix = None;
            }
            continue;
        }
        if current.is_none() {
            continue;
        }
        if let Some(value) = trimmed.strip_prefix("- crate:") {
            crate_name = Some(value.trim().to_owned());
        } else if let Some(value) = trimmed.strip_prefix("- message:") {
            message = Some(value.trim().to_owned());
        } else if let Some(value) = trimmed.strip_prefix("- fix:") {
            fix = Some(value.trim().to_owned());
        }
    }
    flush(
        &mut current,
        &mut crate_name,
        &mut message,
        &mut fix,
        &mut entries,
    )?;

    let mut seen: HashMap<&str, usize> = HashMap::new();
    for (idx, entry) in entries.iter().enumerate() {
        if let Some(first) = seen.insert(entry.code.as_str(), idx) {
            return Err(format!(
                "duplicate code {} (first at entry {}, again at {})",
                entry.code,
                first + 1,
                idx + 1
            ));
        }
    }
    Ok(entries)
}

fn collect_source_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|e| panic!("dirent {}: {e}", dir.display()))
            .path();
        if path.is_dir() {
            collect_source_files(&path, out);
        } else if matches!(path.extension().and_then(|e| e.to_str()), Some("rs" | "ts")) {
            out.push(path);
        }
    }
}

fn emitted_codes(root: &Path) -> BTreeSet<String> {
    let mut files = Vec::new();
    for rel in SCAN_REL {
        let dir = root.join(rel);
        assert!(
            dir.is_dir(),
            "scan root missing (workspace layout changed): {}",
            dir.display()
        );
        collect_source_files(&dir, &mut files);
    }
    assert!(
        !files.is_empty(),
        "scanner found no .rs/.ts files under {SCAN_REL:?}"
    );
    let mut codes = BTreeSet::new();
    for path in files {
        let text =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        for code in extract_keld_codes(&text) {
            codes.insert(code);
        }
    }
    codes
}

#[test]
fn extract_accepts_hyphenated_and_compact_forms() {
    let text = "see KELD-CLI-020 and KELD-MCP001 then KELD-GUARD001 end";
    assert_eq!(
        extract_keld_codes(text),
        vec![
            "KELD-CLI-020".to_owned(),
            "KELD-MCP001".to_owned(),
            "KELD-GUARD001".to_owned()
        ]
    );
}

#[test]
fn extract_ignores_kel_issues_and_short_tails() {
    let text = "KEL-26 KELD-FOO KELD-CLI- KELD-X12 tracking";
    assert!(
        extract_keld_codes(text).is_empty(),
        "must not treat issue ids or incomplete tokens as codes: {:?}",
        extract_keld_codes(text)
    );
}

#[test]
fn duplicate_code_in_registry_text_is_an_error() {
    let text = "\
## KELD-IPC-001
- crate: keld-ipc
- message: a
- fix: do a

## KELD-IPC-001
- crate: keld-ipc
- message: b
- fix: do b
";
    let err = parse_registry(text).expect_err("duplicates must fail");
    assert!(err.contains("duplicate"), "{err}");
    assert!(err.contains("KELD-IPC-001"), "{err}");
}

#[test]
fn empty_fix_in_registry_text_is_an_error() {
    let text = "\
## KELD-IPC-001
- crate: keld-ipc
- message: a
";
    let err = parse_registry(text).expect_err("missing fix must fail");
    assert!(err.contains("fix"), "{err}");
}

#[test]
fn empty_registry_with_no_codes_parses_empty() {
    let entries = parse_registry("# title\n\n## Adding a code\n\nNot a code.\n")
        .expect("prose-only file is parseable");
    assert!(
        entries.is_empty(),
        "prose headings must not become codes: {entries:?}"
    );
}

#[test]
fn registry_file_exists_and_is_unique_with_fixes() {
    let path = registry_path();
    assert!(
        path.is_file(),
        "canonical registry missing: {} (KEL-35)",
        path.display()
    );
    let text = fs::read_to_string(&path).expect("read registry");
    let entries = parse_registry(&text).unwrap_or_else(|e| panic!("registry parse: {e}"));
    assert!(
        !entries.is_empty(),
        "{} must list at least one KELD-* code",
        path.display()
    );
    for entry in &entries {
        assert!(
            entry.fix.contains(' ') || entry.fix.len() >= 8,
            "{} fix is too thin (arch/07 §2): {:?}",
            entry.code,
            entry.fix
        );
        assert_ne!(
            entry.message, entry.fix,
            "{} message and fix must not be the same string",
            entry.code
        );
    }
}

fn assert_platform_build_recovery_advice(entries: &[RegistryEntry]) {
    // The current CLI owns verb availability. Build is no longer reserved,
    // but the Windows image-recovery guidance must not offer it as a fix.
    assert!(keld_cli::verb::ReservedVerb::parse("build").is_none());
    assert!(
        keld_cli::verb::LIVE_VERBS
            .split(", ")
            .any(|verb| verb == "build")
    );
    let mut build_limitations = BTreeSet::new();
    for entry in entries {
        if entry.fix.contains("`keld build`") {
            assert!(
                matches!(entry.code.as_str(), "KELD-UPDATE-019" | "KELD-PACK-007")
                    && entry.fix.matches("`keld build`").count() == 1
                    && entry.fix.contains(
                        "The local macOS `keld build` command does not support Windows packaging or repair."
                    ),
                "{} must state the platform limit, not offer build as a Windows remedy: {}",
                entry.code,
                entry.fix
            );
            build_limitations.insert(entry.code.as_str());
        }
    }
    assert_eq!(
        build_limitations,
        BTreeSet::from(["KELD-PACK-007", "KELD-UPDATE-019"]),
        "both Windows image-recovery entries must state the build limitation"
    );
}

/// A recovery fix must not advertise the macOS-only build command as a
/// Windows packaging or repair remedy, or imply an unimplemented bulk
/// transport is usable. Emitted Display strings have separate owning tests.
#[test]
fn recovery_registry_limits_platform_build_and_bulk_transport_advice() {
    let text = fs::read_to_string(registry_path()).expect("read registry");
    let entries = parse_registry(&text).expect("parse registry");

    assert_platform_build_recovery_advice(&entries);

    for code in ["KELD-UPDATE-019", "KELD-PACK-007", "KELD-PACK-011"] {
        let entry = entries
            .iter()
            .find(|entry| entry.code == code)
            .expect("known code");
        assert!(
            entry.fix.contains("before signing"),
            "{code}: {}",
            entry.fix
        );
        if code == "KELD-PACK-007" {
            assert!(
                entry.fix.contains(
                    "Reinstall the trusted signed package if this is an installed image."
                ),
                "{code} must give the installed-image remedy: {}",
                entry.fix
            );
            assert!(
                entry.fix.contains(
                    "For a new image, the packaging integration must use `keld-pack` to embed the expected identity into the unsigned prebuilt",
                ),
                "{code} must give the new-image remedy: {}",
                entry.fix
            );
        } else {
            assert!(
                entry.fix.contains("signed package") || entry.fix.contains("packaging integration"),
                "{code}: {}",
                entry.fix
            );
        }
    }

    let update = entries
        .iter()
        .find(|entry| entry.code == "KELD-UPDATE-019")
        .expect("updater container refusal");
    assert!(
        update.fix.contains("KELD-PACK-012")
            && update.fix.contains("volume is readable and relaunch")
            && update.fix.contains("only if the failure persists")
            && !update.fix.contains("writer reports a read-back"),
        "UPDATE-019 must preserve the nested read remedy: {}",
        update.fix
    );

    let pack = entries
        .iter()
        .find(|entry| entry.code == "KELD-PACK-011")
        .expect("invalid container or writer read-back failure");
    assert!(
        pack.fix.contains("writer reports a read-back")
            && pack
                .fix
                .contains("discard its output and report a Keld build defect")
            && !pack.fix.contains("KELD-PACK-012"),
        "PACK-011 must include the writer self-check remedy: {}",
        pack.fix
    );

    let ipc = entries
        .iter()
        .find(|entry| entry.code == "KELD-IPC-004")
        .expect("IPC oversize code");
    assert!(
        ipc.fix.contains("not available transports"),
        "no live bulk lane must be implied by the registry: {}",
        ipc.fix
    );
    let emitted = keld_ipc::IpcError::PayloadTooLarge.to_string();
    assert!(
        emitted.contains("No bulk/resource transport is implemented"),
        "{emitted}"
    );
}

#[test]
fn scanned_source_codes_match_registry() {
    let root = workspace_root();
    let text = fs::read_to_string(registry_path()).expect("read registry");
    let entries = parse_registry(&text).unwrap_or_else(|e| panic!("registry parse: {e}"));
    let registered: BTreeSet<String> = entries.iter().map(|e| e.code.clone()).collect();
    let emitted = emitted_codes(&root);

    let missing: Vec<&String> = emitted.difference(&registered).collect();
    assert!(
        missing.is_empty(),
        "codes emitted in scanned crates/tools but missing from {REGISTRY_REL}: {missing:?}"
    );

    let extra: Vec<&String> = registered.difference(&emitted).collect();
    assert!(
        extra.is_empty(),
        "codes in {REGISTRY_REL} not emitted in scanned crates/tools (remove or emit them): {extra:?}"
    );
}

#[test]
fn api_emitter_is_scanned_without_a_rust_shadow() {
    let root = tempfile::tempdir().expect("isolated registry source roots");
    for rel in SCAN_REL {
        fs::create_dir_all(root.path().join(rel)).expect("create scanner root");
    }
    // An empty Rust file keeps the scanner non-empty without supplying an
    // accidental copy of an application-layer code.
    fs::write(root.path().join("crates/keld-core/src/lib.rs"), "")
        .expect("write empty Rust source");
    let api = root.path().join("packages/@keld/api/src");
    fs::create_dir_all(&api).expect("create application source root");
    fs::copy(
        workspace_root().join("packages/@keld/api/src/channels.ts"),
        api.join("channels.ts"),
    )
    .expect("copy actual production API emitter");
    assert!(
        emitted_codes(root.path()).contains("KELD-API-001"),
        "the production application emitter must be covered without a Rust copy"
    );
}

#[test]
fn electron_emitter_is_scanned_without_a_rust_shadow() {
    let root = tempfile::tempdir().expect("isolated registry source roots");
    for rel in SCAN_REL {
        fs::create_dir_all(root.path().join(rel)).expect("create scanner root");
    }
    // Neither the Rust crates nor the other packages contain these errors.
    fs::write(root.path().join("crates/keld-core/src/lib.rs"), "")
        .expect("write empty Rust source");
    let electron = root.path().join("packages/@keld/electron/src");
    fs::copy(
        workspace_root().join("packages/@keld/electron/src/browser-window.ts"),
        electron.join("browser-window.ts"),
    )
    .expect("copy real Electron facade emitter");
    let emitted = emitted_codes(root.path());
    for code in ["KELD-COMPAT-010", "KELD-COMPAT-011"] {
        assert!(
            emitted.contains(code),
            "{code} must be covered without Rust shadows or test-only copies"
        );
    }
}

#[test]
fn electron_updater_emitter_is_scanned_without_a_rust_shadow() {
    let root = tempfile::tempdir().expect("isolated registry source roots");
    for rel in SCAN_REL {
        fs::create_dir_all(root.path().join(rel)).expect("create scanner root");
    }
    fs::write(root.path().join("crates/keld-core/src/lib.rs"), "")
        .expect("empty Rust test control");
    let updater = root.path().join("packages/@keld/electron-updater/src");
    fs::copy(
        workspace_root().join("packages/@keld/electron-updater/src/error.ts"),
        updater.join("error.ts"),
    )
    .expect("copy actual updater error emitter");
    assert!(
        emitted_codes(root.path()).contains("KELD-COMPAT-050"),
        "the migrated updater's real typed refusal must be registered without Rust shadows"
    );
}
