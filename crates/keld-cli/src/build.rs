//! Native local macOS packaging command (GH-1404).
//!
//! This is cold-tool orchestration. Core owns literal extraction, Guard owns
//! permissions, the existing boot compiler owns the sealed descriptor, and
//! Pack owns resource capture, code signing, image verification and publication.

#[cfg(any(target_os = "macos", test))]
mod config;

use std::fmt;

#[cfg(target_os = "macos")]
use std::env;
#[cfg(target_os = "macos")]
use std::fs::File;
#[cfg(target_os = "macos")]
use std::io::Read;
#[cfg(target_os = "macos")]
use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
use keld_pack::{
    MacosBundleMetadata, MacosCompileRequest, MacosExecutableInput, MacosGeneratedFile,
    MacosGraphCompiled, MacosMain, MacosMainRequest, MacosPackageInput, ProducedMacosLocal,
    produce_macos_local_with_graph,
};

#[cfg(target_os = "macos")]
use crate::boot::{
    self, compile_boot_descriptor_bytes, compile_installed_graph_boot_descriptor_bytes,
};

/// Typed local build failure. No developer-stage fallback follows a refusal.
#[derive(Debug)]
pub struct BuildError {
    phase: &'static str,
    detail: String,
    usage: bool,
}

impl BuildError {
    #[cfg(any(target_os = "macos", test))]
    fn input(phase: &'static str, detail: impl fmt::Display) -> Self {
        Self {
            phase,
            detail: detail.to_string(),
            usage: false,
        }
    }

    fn invocation(detail: impl fmt::Display) -> Self {
        Self {
            phase: "invocation",
            detail: detail.to_string(),
            usage: true,
        }
    }

    /// Exit 2 for a malformed command, 1 for failed input admission or building.
    #[must_use]
    pub const fn exit_code(&self) -> i32 {
        if self.usage { 2 } else { 1 }
    }
}

impl fmt::Display for BuildError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "KELD-CLI-052: local macOS build refused during {}: {}. \
             Use `keld build --target macos-arm64` with closed literal authoring \
             files, independently pinned binaries and a new output directory.",
            self.phase, self.detail
        )
    }
}

impl std::error::Error for BuildError {}

#[cfg(any(target_os = "macos", test))]
fn require_local_legacy_profile(
    manifest: &keld_guard::PermissionsManifest,
) -> Result<(), BuildError> {
    match manifest.declared_profile() {
        Some(keld_guard::DeclaredProfile::Legacy) => Ok(()),
        Some(keld_guard::DeclaredProfile::Strict) => Err(BuildError::input(
            "security profile",
            "local macOS packaging does not qualify Strict containment; explicitly select Legacy only if accepting ambient Bun/OS authority",
        )),
        None => Err(BuildError::input(
            "security profile",
            "the first local macOS installed cell requires an explicit root /profile: \"legacy\" in keld.permissions.jsonc; Legacy forfeits the zero-ambient-authority claim and must be consciously selected",
        )),
    }
}

/// The application source and its complete build-only graph expectations must
/// appear together. Missing information never silently selects an ordinary
/// renderer or an unqualified native facade.
#[cfg(target_os = "macos")]
fn require_graph_pairing(
    app: &config::AppConfig,
    build: &config::LocalBuildConfig,
) -> Result<(), BuildError> {
    match (app.renderer_source.as_ref(), build.graph_source.as_ref()) {
        (None, None) | (Some(_), Some(_)) => Ok(()),
        _ => Err(BuildError::input(
            "graph source selection",
            "rendererSource in keld.config.ts and graphSource in keld.build.ts must be provided together",
        )),
    }
}

/// Returns whether the build asks for a compiled main (GH-1704 D-1).
fn parse_args(args: &[String]) -> Result<bool, BuildError> {
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    if has("--trim") {
        return Err(BuildError::invocation(if has("--aot") {
            "--trim is not available yet; use --aot without it"
        } else {
            "--trim changes only a compiled main, so it needs --aot, and it is not available yet"
        }));
    }
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let (target, aot) = match args.as_slice() {
        [target @ .., "--aot"] | ["--aot", target @ ..] => (target, true),
        target => (target, false),
    };
    match target {
        ["--target", "macos-arm64"] | ["--target=macos-arm64"] => Ok(aot),
        _ => Err(BuildError::invocation(
            "the initial build supports only --target macos-arm64, with an optional --aot",
        )),
    }
}

/// Builds the only implemented local cell using the invocation directory.
///
/// `--aot` compiles the main process if its modules allow it. If not, the build
/// makes the ordinary package and prints each reason.
///
/// The command validates its target and native platform before any file write.
/// Successful output is published only by Pack after its signature/DMG checks.
///
/// # Errors
/// Refuses missing or dynamic authoring, unsupported platform/target/signing,
/// missing input pins, invalid permissions and native tool failures. Independent
/// source/runtime qualification remains the caller's separate evidence obligation.
pub fn run_build(args: &[String]) -> Result<(), BuildError> {
    let aot = parse_args(args)?;
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return Err(BuildError::invocation(
            "macos-arm64 requires native Apple Silicon macOS; no cross-host signing",
        ));
    }
    #[cfg(target_os = "macos")]
    {
        let root = env::current_dir()
            .and_then(|path| path.canonicalize())
            .map_err(|error| BuildError::input("project directory", error))?;
        let built = build_macos(root, aot)?;
        print!(
            "{}{}",
            successful_local_build_report(&built.app, &built.dmg, &built.receipt),
            main_report(&built.main)
        );
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = aot;
        Err(BuildError::invocation(
            "macos-arm64 packaging is available only on macOS",
        ))
    }
}

#[cfg(target_os = "macos")]
fn read_authoring(root: &Path, name: &'static str) -> Result<String, BuildError> {
    use rustix::fs::{Mode, OFlags, open, openat};

    // The opened directory and source file are held throughout the bounded read.
    // Do not follow a swapped symlink or accept a FIFO/device as configuration.
    let directory: File = open(
        root,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|error| BuildError::input(name, error))?
    .into();
    let source: File = openat(
        &directory,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(|error| BuildError::input(name, error))?
    .into();
    let metadata = source
        .metadata()
        .map_err(|error| BuildError::input(name, error))?;
    if !metadata.is_file() {
        return Err(BuildError::input(
            name,
            "authoring input must be a regular file",
        ));
    }
    boot::ensure_unix_metadata_owned_by(
        &root.join(name),
        &metadata,
        rustix::process::geteuid().as_raw(),
    )
    .map_err(|error| BuildError::input(name, error))?;
    let mut bytes = Vec::new();
    source
        .take(64 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| BuildError::input(name, error))?;
    if bytes.len() > 64 * 1024 {
        return Err(BuildError::input(name, "authoring file exceeds 64 KiB"));
    }
    String::from_utf8(bytes).map_err(|error| BuildError::input(name, error))
}

#[cfg(target_os = "macos")]
fn select_installed_graph_capture(
    app: &config::AppConfig,
    build: &config::LocalBuildConfig,
) -> Result<
    Option<(
        keld_core::app_session::SelectedRendererSource,
        keld_core::app_session::ApprovedGraphCaptureInput,
    )>,
    BuildError,
> {
    match (app.renderer_source.as_ref(), build.graph_source.as_ref()) {
        (Some(renderer), Some(graph)) => {
            let selected = keld_core::app_session::SelectedRendererSource::new(
                &renderer.root,
                &renderer.entry,
                &graph.preload.path,
                graph.preload.sha256,
            )
            .map_err(|error| BuildError::input("selected renderer source", error))?;
            let expected = keld_core::app_session::ApprovedGraphCaptureInput {
                expected_package_sha256: graph.package_sha256,
                expected_lock_sha256: graph.lock_sha256,
                expected_package_trees: graph.provider_trees,
            };
            Ok(Some((selected, expected)))
        }
        (None, None) => Ok(None),
        _ => Err(BuildError::input(
            "graph source selection",
            "rendererSource/graphSource pairing changed during closed input capture",
        )),
    }
}

#[cfg(target_os = "macos")]
fn compile_local_boot_bytes(
    graph_selected: bool,
    app_source: &str,
    app: &config::AppConfig,
    permissions: &[u8],
) -> Result<Vec<u8>, BuildError> {
    // Installed graph boot is compiled only from the *copied* graph inventory
    // inside Pack's retained, unsigned candidate. Ordinary 1–4 stay byte-exact.
    if graph_selected {
        Ok(Vec::new())
    } else {
        compile_boot_descriptor_bytes(
            app_source,
            &app.name,
            None,
            &app.entry,
            app.renderer.as_deref(),
            permissions,
        )
        .map_err(|error| BuildError::input("boot compiler", error))
    }
}

// Format successful Pack output without asserting unobserved runtime admission.
// The caller emits this report only after native packaging succeeds.
#[cfg(any(target_os = "macos", test))]
fn successful_local_build_report(
    app: &std::path::Path,
    dmg: &std::path::Path,
    receipt: &std::path::Path,
) -> String {
    format!(
        "Requested security profile: legacy\n{}\nBuilt app: {}\nBuilt DMG: {}\nBuild receipt: {}\n",
        keld_guard::LEGACY_PROFILE_FORFEIT,
        app.display(),
        dmg.display(),
        receipt.display()
    )
}

/// The mode of the main process, with each reason or accepted warning.
#[cfg(target_os = "macos")]
fn main_report(main: &MacosMain) -> String {
    let (mode, details): (_, Vec<_>) = match main {
        MacosMain::Ordinary { reasons } if reasons.is_empty() => ("ordinary", Vec::new()),
        MacosMain::Ordinary { reasons } => {
            ("ordinary, because it cannot be compiled:", reasons.clone())
        }
        MacosMain::Compiled { accepted_warnings } => (
            "compiled",
            accepted_warnings
                .iter()
                .map(|warning| format!("accepted warning: {}", config::warning_text(warning)))
                .collect(),
        ),
    };
    let mut report = format!("Main process: {mode}\n");
    for detail in details {
        report.push_str("  ");
        // A dependency chooses its package name, so it must not write lines of its own.
        report.push_str(&detail.replace(char::is_control, " "));
        report.push('\n');
    }
    report
}

#[cfg(target_os = "macos")]
fn installed_generated_sources(
    original_relative: &str,
    original_graph: bool,
) -> Result<Vec<MacosGeneratedFile>, BuildError> {
    keld_core::app_session::macos_local_launch_bootstrap_sources()
        .into_iter()
        // Ordinary applications may use this app-root filename themselves.
        // Only the sealed original-graph route owns the generated fourth leaf.
        .filter(|(path, _)| {
            original_graph || *path != keld_core::app_session::MACOS_LOCAL_RUNTIME_ENTRY_PATH
        })
        .map(|(path, bytes)| {
            let bytes = if original_graph
                && path == keld_core::app_session::MACOS_LOCAL_RUNTIME_ENTRY_PATH
            {
                // The same original entry is compiled into boot, generated
                // here before Pack's census, and checked by installed Core.
                keld_core::app_session::macos_local_original_entry_bootstrap_source(
                    original_relative,
                )
                .map_err(|error| BuildError::input("installed original entry", error))?
            } else {
                bytes.to_vec()
            };
            Ok(MacosGeneratedFile {
                path: path.to_owned(),
                bytes,
            })
        })
        .collect()
}

#[cfg(target_os = "macos")]
fn build_macos(root: PathBuf, aot: bool) -> Result<ProducedMacosLocal, BuildError> {
    boot::ensure_current_principal_owns(&root)
        .map_err(|error| BuildError::input("project directory", error))?;

    let app_source = read_authoring(&root, "keld.config.ts")?;
    let build_source = read_authoring(&root, "keld.build.ts")?;
    let app = config::parse_app(&app_source)?;
    let build = config::parse_build(&build_source)?;
    require_graph_pairing(&app, &build)?;
    let permissions = boot::capture_required_packaging_permissions(&root)
        .map_err(|error| BuildError::input("keld.permissions.jsonc", error))?;
    let manifest = keld_guard::parse_manifest(
        std::str::from_utf8(&permissions)
            .map_err(|error| BuildError::input("keld.permissions.jsonc", error))?,
    )
    .map_err(|error| BuildError::input("keld.permissions.jsonc", error))?;
    require_local_legacy_profile(&manifest)?;

    let graph_capture = select_installed_graph_capture(&app, &build)?;
    let boot = compile_local_boot_bytes(graph_capture.is_some(), &app_source, &app, &permissions)?;
    let metadata = MacosBundleMetadata {
        app_id: app.id,
        name: app.name,
        version: app.version,
        bundle_version: build.bundle_version,
        minimum_system_version: build.minimum_system_version,
        // Pack takes these from the main and the files it seals.
        compiled_main: false,
        bun_tree_sha256: [0; 32],
        boot_sha256: [0; 32],
        icon_sha256: None,
    };
    metadata
        .validate()
        .map_err(|error| BuildError::input("Apple bundle metadata", error))?;
    let generated = installed_generated_sources(&app.entry, graph_capture.is_some())?;
    // Both modes read one `keld.build.ts`; an ordinary main ignores the accepted warnings.
    let main = if aot {
        MacosMainRequest::Compiled(MacosCompileRequest {
            launch_preload: keld_core::app_session::MACOS_LOCAL_LAUNCH_PRELOAD_PATH.to_owned(),
            accepted_warnings: build.accepted_compiler_warnings,
        })
    } else {
        MacosMainRequest::Ordinary
    };
    let package = MacosPackageInput {
        project_root: root,
        metadata,
        host: MacosExecutableInput {
            path: build.host.path,
            sha256: build.host.sha256,
            version: build.host.version,
        },
        bun: MacosExecutableInput {
            path: build.bun.path,
            sha256: build.bun.sha256,
            version: build.bun.version,
        },
        main,
        entry: app.entry,
        renderer: app.renderer,
        resources: build.resources,
        icon: build.icon,
        boot,
        permissions,
        generated,
        out_dir: build.out_dir,
    };
    if let Some((selected, expected)) = graph_capture {
        // Pack is the sole copier and exposes its already-copied app-root
        // handle plus verified member receipt to exactly one finalizer.
        // There is no second source-tree capture, dev lease or release grant.
        produce_macos_local_with_graph(&package, |copied_root, root_fd, _copied_members| {
            let graph = keld_core::app_session::make_graph_leaf_from_retained_root(
                copied_root,
                root_fd,
                &expected,
                &selected,
                &package.entry,
            )
            .map_err(|error| BuildError::input("copied graph admission", error))?;
            let boot = compile_installed_graph_boot_descriptor_bytes(
                &app_source,
                &package.metadata.name,
                &package.entry,
                &package.permissions,
                &graph,
                &selected,
            )
            .map_err(|error| BuildError::input("installed boot-6 compiler", error))?;
            Ok::<MacosGraphCompiled, BuildError>(MacosGraphCompiled { graph, boot })
        })
        .map_err(|error| BuildError::input("macOS graph assembly", error))
    } else {
        keld_pack::produce_macos_local(&package)
            .map_err(|error| BuildError::input("macOS assembly", error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn pack_stages_one_exact_original_entry_source_before_graph_capture() {
        let original = installed_generated_sources("src/main.mjs", true)
            .expect("Host-selected original entry is canonical");
        let ordinary = installed_generated_sources("src/main.mjs", false)
            .expect("plain installed application retains only three generated owners");
        assert_eq!(original.len(), 4);
        assert_eq!(ordinary.len(), 3);

        let selected = keld_core::app_session::MACOS_LOCAL_RUNTIME_ENTRY_PATH;
        for index in 0..3 {
            assert_eq!(original[index].path, ordinary[index].path);
            assert_eq!(original[index].bytes, ordinary[index].bytes);
        }
        assert_eq!(original[3].path, selected);
        assert!(ordinary.iter().all(|source| source.path != selected));
        // The producer boundary must stage the complete Core-owned byte image.
        // Do not couple Pack's receipt check to JavaScript implementation names.
        assert_eq!(
            original[3].bytes,
            keld_core::app_session::macos_local_original_entry_bootstrap_source("src/main.mjs")
                .expect("Core renders the selected original"),
            "Pack must stage the exact original bootstrap that installed Core admits"
        );
        let space = installed_generated_sources("src/with space.mjs", true)
            .expect("a graph-approved entry with a space is buildable");
        assert_eq!(
            space[3].bytes,
            keld_core::app_session::macos_local_original_entry_bootstrap_source(
                "src/with space.mjs"
            )
            .expect("Core renders the space-containing original"),
            "Pack must preserve Core's complete rendering of a literal path with a space"
        );
        for valid in ["src/main#fragment.mjs", "src/main%25.mjs"] {
            assert!(
                installed_generated_sources(valid, true).is_ok(),
                "a valid graph filename is a filesystem member, not an import URL: {valid}"
            );
        }
        for invalid in [
            "src/../other.mjs",
            "src/./main.mjs",
            "src\\main.mjs",
            "src/main?query.mjs",
            "src/folder?name/main.mjs",
        ] {
            assert!(
                installed_generated_sources(invalid, true).is_err(),
                "producer must preserve the graph path refusal: {invalid}"
            );
        }
    }

    #[test]
    fn local_package_requires_explicit_legacy_policy_at_guard_boundary() {
        for (source, expect) in [
            ("{}", Some("explicit root /profile")),
            (r#"{"profile":"strict"}"#, Some("Strict containment")),
            (r#"{"profile":"legacy"}"#, None),
        ] {
            let parsed = keld_guard::parse_manifest(source).expect("valid policy data");
            match expect {
                Some(fragment) => {
                    let error = require_local_legacy_profile(&parsed)
                        .expect_err("unqualified local profile");
                    assert!(error.to_string().contains(fragment), "{error}");
                }
                None => require_local_legacy_profile(&parsed).expect("conscious Legacy"),
            }
        }
    }

    #[test]
    fn successful_local_build_discloses_the_requested_legacy_profile_and_forfeiture() {
        let report = successful_local_build_report(
            std::path::Path::new("Example.app"),
            std::path::Path::new("Example.dmg"),
            std::path::Path::new("build-receipt.json"),
        );
        assert_eq!(
            report,
            format!(
                "Requested security profile: legacy\n{}\nBuilt app: Example.app\nBuilt DMG: Example.dmg\nBuild receipt: build-receipt.json\n",
                keld_guard::LEGACY_PROFILE_FORFEIT
            )
        );
        assert!(!report.contains("strict verified"));
        assert!(!report.contains("effective profile"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_summary_names_the_mode_and_every_exception() {
        let ordinary = |reasons: &[&str]| {
            main_report(&MacosMain::Ordinary {
                reasons: reasons.iter().map(|reason| (*reason).to_owned()).collect(),
            })
        };
        assert_eq!(ordinary(&[]), "Main process: ordinary\n");
        assert_eq!(
            ordinary(&["src/a.mjs: TS100064", "src/b.cjs: \nMain process: compiled"]),
            "Main process: ordinary, because it cannot be compiled:\n  src/a.mjs: TS100064\n  src/b.cjs:  Main process: compiled\n"
        );
        assert_eq!(
            main_report(&MacosMain::Compiled {
                accepted_warnings: vec![keld_pack::MacosAcceptedWarning {
                    code: "TS100096".into(),
                    package: "fflate".into(),
                    version: "0.8.2".into(),
                }],
            }),
            "Main process: compiled\n  accepted warning: TS100096 fflate@0.8.2\n"
        );
    }

    #[test]
    fn only_one_concrete_mac_target_is_accepted() {
        let parse = |args: &str| {
            let args: Vec<_> = args.split_whitespace().map(str::to_owned).collect();
            parse_args(&args)
        };
        for (args, aot) in [
            ("--target macos-arm64", false),
            ("--target=macos-arm64", false),
            ("--target macos-arm64 --aot", true),
            ("--aot --target=macos-arm64", true),
        ] {
            assert_eq!(parse(args).expect(args), aot, "{args}");
        }
        for (args, expected) in [
            ("--target=macos-arm64 --aot --trim", "use --aot without it"),
            ("--target=macos-arm64 --trim", "it needs --aot"),
        ] {
            let error = parse(args).expect_err(args);
            assert_eq!(error.exit_code(), 2);
            assert!(error.to_string().contains(expected), "{error}");
        }
        for args in [
            vec![],
            vec!["macos-arm64".into()],
            vec!["--target".into(), "macos-x64".into()],
            vec!["--target".into(), "windows-x64".into()],
            vec!["--target".into(), "macos-arm64".into(), "--sign".into()],
            vec!["--sign".into(), "adhoc-local".into()],
            vec!["--aot".into()],
            vec!["--target".into(), "windows-x64".into(), "--aot".into()],
            vec![
                "--aot".into(),
                "--target=macos-arm64".into(),
                "--aot".into(),
            ],
        ] {
            let err = parse_args(&args).expect_err("unsupported invocation");
            assert_eq!(err.exit_code(), 2);
            assert!(err.to_string().contains("KELD-CLI-052"));
        }
    }

    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    #[test]
    fn unsupported_host_refuses_before_reading_cwd_or_writing_output() {
        let error =
            run_build(&["--target".into(), "macos-arm64".into()]).expect_err("foreign platform");
        assert_eq!(error.exit_code(), 2);
        assert!(error.to_string().contains("Apple Silicon"));
    }
}
