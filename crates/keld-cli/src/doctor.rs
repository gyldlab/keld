//! `keld doctor` — environment checks (KEL-29 / KEL-42 `--json`).

use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path};
use std::process::Command;

use keld_core::{
    DEFAULT_ENTRY, DEFAULT_RENDERER, initial_window_from_config_ts, read_config_entry,
    read_config_renderer,
};
use keld_runtime::primary::strip_verbatim_prefix;
use schemars::JsonSchema;
use serde::Serialize;

use crate::error_object::KeldErrorObject;

/// Exact fix text when Bun is missing (spec AC4 — exact-match tested).
pub const BUN_MISSING_FIX: &str = "install Bun from https://bun.sh and ensure `bun` is on PATH";

/// Code on the bun finding when `bun` is not on PATH.
pub const BUN_MISSING_CODE: &str = "KELD-CLI-033";

/// Code on the project finding when layout files are missing.
pub const PROJECT_LAYOUT_CODE: &str = "KELD-CLI-034";

/// Code when the project renderer HTML is missing or not a project-relative path.
pub const RENDERER_LOAD_CODE: &str = "KELD-CLI-035";

/// Registry `fix` for [`RENDERER_LOAD_CODE`] (also `keld dev` `DevError::Renderer`).
pub const RENDERER_LOAD_FIX: &str = "Set `renderer` in keld.config.ts to a project-relative HTML file \
     (no `..` or absolute paths) and create it.";

const BOOT_CONFIG_CODE: &str = "KELD-CLI-047";
const BOOT_CONFIG_FIX: &str = "Use a literal exported root with initialWindow: 'none' and no renderer or auth, or remove initialWindow for renderer boots.";

/// The same Core static selector used by the boot compiler. No TS executes.
/// Missing config remains a project-layout finding rather than a new mode.
pub(crate) fn facade_mode_for_project(root: &Path) -> Result<bool, String> {
    let config = match fs::read_to_string(root.join("keld.config.ts")) {
        Ok(config) => config,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(format!(
                "{BOOT_CONFIG_CODE}: cannot read project config — {error}. {BOOT_CONFIG_FIX}"
            ));
        }
    };
    initial_window_from_config_ts(&config)
        .map_err(|error| format!("{BOOT_CONFIG_CODE}: {error} {BOOT_CONFIG_FIX}"))
}

/// One doctor check result (human-oriented CLI form).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// Short label shown in output.
    pub label: &'static str,
    /// Whether the check passed.
    pub ok: bool,
    /// Detail line (fix hint on failure).
    pub detail: String,
    /// Arch/07 §2 error when `ok` is false.
    pub error: Option<KeldErrorObject>,
}

/// Serializable finding shared by `keld doctor --json` and MCP `keld_doctor`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DoctorFinding {
    /// Short label (e.g. `bun`, `project`, `renderer`, `webview`).
    pub label: String,
    /// Whether the check passed.
    pub ok: bool,
    /// Detail line (human-readable).
    pub detail: String,
    /// Present iff `!ok` — agents read `fix` rather than parsing `detail`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<KeldErrorObject>,
}

impl From<&Check> for DoctorFinding {
    fn from(check: &Check) -> Self {
        Self {
            label: check.label.to_owned(),
            ok: check.ok,
            detail: check.detail.clone(),
            error: check.error.clone(),
        }
    }
}

/// Full `KELD-CLI-035` message used by doctor findings and `keld dev`.
#[must_use]
pub fn renderer_load_message(path: &Path, reason: &str) -> String {
    format!(
        "{RENDERER_LOAD_CODE}: cannot load renderer `{}` — {reason}. {RENDERER_LOAD_FIX}",
        path.display()
    )
}

/// Why `renderer` cannot be used as a project-relative HTML path, if it cannot.
///
/// Shared with `keld dev` so doctor and window load reject the same tokens.
#[must_use]
pub fn renderer_path_problem(renderer: &str) -> Option<&'static str> {
    let trimmed = renderer.trim();
    if trimmed.is_empty() {
        return Some("path is empty");
    }
    let path = Path::new(trimmed);
    let unsafe_path = path.is_absolute()
        || path.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        });
    if unsafe_path {
        Some("path must be relative to the project root")
    } else {
        None
    }
}

/// MCP may pass a verbatim `project_root` (`\\?\C:\...`); CLI `doctor --json` from cwd
/// does not. Doctor JSON is a human/`current_dir` path (`C:\...`), not the NT
/// namespace prefix.
#[must_use]
fn display_project_path(path: &Path) -> String {
    strip_verbatim_prefix(path).display().to_string()
}

/// Runs environment checks for local development.
#[must_use]
pub fn run_checks(project_root: Option<&Path>) -> Vec<Check> {
    let mut checks = vec![check_bun(), check_project_layout(project_root)];
    if let Some(root) = project_root {
        checks.push(check_renderer(root));
        checks.push(check_security_profile(root));
    }
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    {
        checks.push(check_webview_hello());
    }
    checks
}

fn select_profile_manifest(
    path: &Path,
) -> Result<keld_guard::PermissionsManifest, keld_guard::ManifestError> {
    use keld_guard::ManifestError;
    let read_error = |error: std::io::Error| ManifestError::Read {
        path: path.to_path_buf(),
        detail: error.to_string(),
    };
    #[cfg(unix)]
    let source = {
        use rustix::fs::{Mode, OFlags, open};
        open(
            path,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK,
            Mode::empty(),
        )
        .map(fs::File::from)
        .map_err(std::io::Error::from)
    };
    #[cfg(not(unix))]
    let source = fs::File::open(path);
    let source = source.map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            ManifestError::NotFound {
                path: path.to_path_buf(),
            }
        } else {
            read_error(error)
        }
    })?;
    if !source.metadata().map_err(read_error)?.is_file() {
        return Err(ManifestError::Read {
            path: path.to_path_buf(),
            detail: "permissions manifest must be a regular file".into(),
        });
    }
    keld_guard::load_manifest_from_reader(source, path)
}

fn check_security_profile(root: &Path) -> Check {
    use keld_guard::{DeclaredProfile, ManifestError};

    let path = root.join("keld.permissions.jsonc");
    let manifest = match select_profile_manifest(&path) {
        Ok(manifest) => manifest,
        Err(ManifestError::NotFound { .. }) => keld_guard::PermissionsManifest::default(),
        Err(source) => {
            // Normalize only the displayed path, not the path read by the
            // shared loader. CLI and MCP must expose the same finding on Windows.
            let detail = source
                .to_string()
                .replace(&path.display().to_string(), &display_project_path(&path));
            return Check {
                label: "security_profile",
                ok: false,
                error: Some(KeldErrorObject::new(
                    source.code(),
                    &detail,
                    "Correct the bounded permissions JSONC; root /profile accepts only strict or legacy, with no duplicate or misplaced declarations.",
                )),
                detail,
            };
        }
    };
    let (ok, detail, error) = match manifest.declared_profile() {
        None => (
            true,
            "no profile selected; a default run would be unverified; runtime admission not performed".to_owned(),
            None,
        ),
        Some(DeclaredProfile::Legacy) => (
            true,
            format!(
                "declared legacy (configuration valid only); {}; runtime admission not performed; explicit primary launch currently targets macOS only",
                keld_guard::LEGACY_PROFILE_FORFEIT
            ),
            None,
        ),
        Some(DeclaredProfile::Strict) => {
            let detail = "requested strict; no exact artifact/profile proof was supplied; runtime admission not performed";
            (
                false,
                detail.to_owned(),
                Some(KeldErrorObject::new(
                    "KELD-GUARD011",
                    detail,
                    "Supply the existing qualified artifact/platform/profile proof through the host admission path; configuration alone cannot verify Strict.",
                )),
            )
        }
    };
    Check {
        label: "security_profile",
        ok,
        detail,
        error,
    }
}

/// Same checks as [`run_checks`], as JSON-serializable findings.
#[must_use]
pub fn run_findings(project_root: Option<&Path>) -> Vec<DoctorFinding> {
    run_checks(project_root)
        .iter()
        .map(DoctorFinding::from)
        .collect()
}

/// Serializes findings as a top-level JSON array (no wrapper object).
///
/// # Errors
///
/// Returns [`serde_json::Error`] when serialization fails (should not for these types).
pub fn findings_json(project_root: Option<&Path>) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&run_findings(project_root))
}

/// Returns true when every check passed.
#[must_use]
pub fn all_ok(checks: &[Check]) -> bool {
    checks.iter().all(|c| c.ok)
}

/// Static absence of a Strict proof is not invalid configuration. Only the
/// actual host admission owns that decision; every other failed check blocks.
pub(crate) fn launch_check_ok(check: &Check) -> bool {
    check.ok
        || (check.label == "security_profile"
            && check
                .error
                .as_ref()
                .is_some_and(|error| error.code == "KELD-GUARD011"))
}

/// Returns true when every finding passed.
#[must_use]
pub fn findings_all_ok(findings: &[DoctorFinding]) -> bool {
    findings.iter().all(|f| f.ok)
}

fn check_bun() -> Check {
    match Command::new("bun").arg("--version").output() {
        Ok(out) if out.status.success() => {
            let version = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            Check {
                label: "bun",
                ok: true,
                detail: format!("found bun {version}"),
                error: None,
            }
        }
        _ => Check {
            label: "bun",
            ok: false,
            detail: BUN_MISSING_FIX.to_owned(),
            error: Some(KeldErrorObject::new(
                BUN_MISSING_CODE,
                "Bun runtime not found on PATH",
                BUN_MISSING_FIX,
            )),
        },
    }
}

fn check_project_layout(project_root: Option<&Path>) -> Check {
    let Some(root) = project_root else {
        return Check {
            label: "project",
            ok: true,
            detail: "no project directory (run inside a scaffolded app for layout checks)"
                .to_owned(),
            error: None,
        };
    };
    let has_config = root.join("keld.config.ts").is_file();
    // Match the boot compiler's entry resolver, not a hard-coded template
    // location. Real facade apps often have no src/main.ts or index.html.
    let entry = read_config_entry(root).unwrap_or_else(|| DEFAULT_ENTRY.to_owned());
    let has_main = renderer_path_problem(&entry).is_none() && root.join(&entry).is_file();
    let shown = display_project_path(root);
    if has_config && has_main {
        Check {
            label: "project",
            ok: true,
            detail: format!("keld project at {shown}"),
            error: None,
        }
    } else {
        let fix = format!("missing keld.config.ts or {entry} — run `keld create <name>` first");
        Check {
            label: "project",
            ok: false,
            detail: fix.clone(),
            error: Some(
                KeldErrorObject::new(
                    PROJECT_LAYOUT_CODE,
                    format!("project layout incomplete at {shown}"),
                    fix,
                )
                .with_cause(shown),
            ),
        }
    }
}

fn check_renderer(root: &Path) -> Check {
    match facade_mode_for_project(root) {
        Ok(true) => {
            #[cfg(not(any(target_os = "macos", windows)))]
            {
                let detail = String::from(
                    "KELD-CLI-047: initialWindow: 'none' requires macOS or Windows facade boot support. Remove initialWindow for renderer boots on this platform.",
                );
                return Check {
                    label: "renderer",
                    ok: false,
                    detail: detail.clone(),
                    error: Some(
                        KeldErrorObject::new(
                            BOOT_CONFIG_CODE,
                            "facade boot is unsupported on this platform",
                            "Remove initialWindow from keld.config.ts to use renderer boot.",
                        )
                        .with_cause(detail),
                    ),
                };
            }
            #[cfg(any(target_os = "macos", windows))]
            return Check {
                label: "renderer",
                ok: true,
                detail: String::from("facade boot: no initial renderer required"),
                error: None,
            };
        }
        Ok(false) => {}
        Err(detail) => {
            return Check {
                label: "renderer",
                ok: false,
                error: Some(
                    KeldErrorObject::new(
                        BOOT_CONFIG_CODE,
                        "invalid project boot configuration",
                        BOOT_CONFIG_FIX,
                    )
                    .with_cause(detail.clone()),
                ),
                detail,
            };
        }
    }
    let renderer = read_config_renderer(root).unwrap_or_else(|| DEFAULT_RENDERER.to_owned());
    let rel = renderer.trim();
    let reason = renderer_path_problem(&renderer).or_else(|| {
        if root.join(rel).is_file() {
            None
        } else {
            Some("file is missing")
        }
    });
    if let Some(reason) = reason {
        let path = Path::new(rel);
        Check {
            label: "renderer",
            ok: false,
            detail: renderer_load_message(path, reason),
            error: Some(
                KeldErrorObject::new(
                    RENDERER_LOAD_CODE,
                    format!("cannot load renderer `{rel}` — {reason}"),
                    RENDERER_LOAD_FIX,
                )
                .with_cause(rel.to_owned()),
            ),
        }
    } else {
        Check {
            label: "renderer",
            ok: true,
            detail: format!("renderer `{rel}` readable"),
            error: None,
        }
    }
}

/// Informational only — the hello window backend is live on this OS
/// (macOS `WKWebView`, Windows `WebView2`, Linux `WebKitGTK`), so `keld dev`
/// can open a window. Never fails: a missing runtime (e.g. `WebView2`
/// Evergreen, or GTK's own init failure with no display server on Linux)
/// surfaces as its own error from `keld dev` itself, not from doctor.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
fn check_webview_hello() -> Check {
    #[cfg(target_os = "macos")]
    let detail = "macOS WKWebView hello window available via `keld dev`";
    #[cfg(target_os = "windows")]
    let detail = "Windows WebView2 hello window available via `keld dev`";
    #[cfg(target_os = "linux")]
    let detail = "Linux WebKitGTK hello window available via `keld dev`";
    Check {
        label: "webview",
        ok: true,
        detail: detail.to_owned(),
        error: None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn launch_defers_only_the_static_profile_proof_finding() {
        let check = |label, code| Check {
            label,
            ok: false,
            detail: "not an admission receipt".to_owned(),
            error: Some(KeldErrorObject::new(
                code,
                "not observed",
                "run the owning check",
            )),
        };
        assert!(launch_check_ok(&check("security_profile", "KELD-GUARD011")));
        assert!(!launch_check_ok(&check(
            "security_profile",
            "KELD-GUARD005"
        )));
        assert!(!launch_check_ok(&check(
            "security_profile",
            "KELD-GUARD008"
        )));
        assert!(!launch_check_ok(&check("renderer", "KELD-GUARD011")));
        assert!(!all_ok(&[check("security_profile", "KELD-GUARD011")]));
    }

    use super::*;
    use std::fs;

    #[test]
    fn profile_check_preserves_missing_policy_and_refuses_nonregular_input() {
        let root = tempfile::tempdir().expect("project root");
        let path = root.path().join("keld.permissions.jsonc");
        assert!(check_security_profile(root.path()).ok);
        fs::create_dir(&path).expect("not a permissions file");
        assert!(matches!(
            select_profile_manifest(&path),
            Err(keld_guard::ManifestError::Read { .. })
        ));
        fs::remove_dir(&path).expect("remove the directory");
        fs::write(&path, r#"{"profile":"legacy"}"#).expect("write valid regular policy");
        assert!(check_security_profile(root.path()).ok);
    }

    fn project_check(root: Option<&Path>) -> Check {
        run_checks(root)
            .into_iter()
            .find(|c| c.label == "project")
            .expect("project check is always present")
    }

    fn renderer_check(root: &Path) -> Check {
        run_checks(Some(root))
            .into_iter()
            .find(|c| c.label == "renderer")
            .expect("renderer check runs when a project root is passed")
    }

    /// KEL-29/KEL-30: `keld dev` opens a real Windows window via `WebView2`
    /// (KEL-27, direct COM since KEL-65) — doctor must say so, not stay
    /// silent as if webview were still macOS-only.
    #[cfg(target_os = "windows")]
    #[test]
    fn windows_webview_check_is_ok_and_present() {
        let check = run_checks(None)
            .into_iter()
            .find(|c| c.label == "webview")
            .expect("windows must report a webview check");
        assert!(check.ok, "{check:?}");
        assert!(check.detail.contains("WebView2"), "{}", check.detail);
        assert!(check.error.is_none());
    }

    /// KEL-28: `keld dev` has a live Linux `WebKitGTK` backend now — doctor
    /// must say so, not stay silent as if webview were macOS/Windows-only.
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_webview_check_is_ok_and_present() {
        let check = run_checks(None)
            .into_iter()
            .find(|c| c.label == "webview")
            .expect("linux must report a webview check");
        assert!(check.ok, "{check:?}");
        assert!(check.detail.contains("WebKitGTK"), "{}", check.detail);
        assert!(check.error.is_none());
    }

    #[test]
    fn outside_project_layout_is_ok() {
        let check = project_check(None);
        assert!(check.ok, "{check:?}");
        assert!(
            check.detail.contains("no project directory"),
            "{}",
            check.detail
        );
        assert!(check.error.is_none());
        assert!(
            run_checks(None).iter().all(|c| c.label != "renderer"),
            "no project root must not emit a renderer finding"
        );
    }

    #[test]
    fn layout_ok_when_config_and_main_exist() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(dir.path().join("keld.config.ts"), "export default {}\n").expect("config");
        fs::create_dir_all(dir.path().join("src")).expect("src");
        fs::write(dir.path().join("src/main.ts"), "export {}\n").expect("main");
        fs::write(dir.path().join("index.html"), "<!DOCTYPE html><p>ok</p>\n").expect("html");
        let check = project_check(Some(dir.path()));
        assert!(check.ok, "{check:?}");
        assert!(
            check.detail.contains(&dir.path().display().to_string()),
            "{}",
            check.detail
        );
        let renderer = renderer_check(dir.path());
        assert!(renderer.ok, "{renderer:?}");
        assert!(
            renderer.detail.contains("index.html"),
            "{}",
            renderer.detail
        );
        let checks = run_checks(Some(dir.path()));
        let bun = checks.iter().find(|c| c.label == "bun").expect("bun check");
        if bun.ok {
            assert!(
                all_ok(&checks),
                "project+renderer+bun ok must make all_ok true"
            );
        } else {
            assert!(!all_ok(&checks), "missing bun must make all_ok false");
        }
    }

    #[test]
    fn layout_fails_when_config_missing() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::create_dir_all(dir.path().join("src")).expect("src");
        fs::write(dir.path().join("src/main.ts"), "export {}\n").expect("main");
        let checks = run_checks(Some(dir.path()));
        let project = checks
            .iter()
            .find(|c| c.label == "project")
            .expect("project check");
        assert!(!project.ok, "missing keld.config.ts must fail: {project:?}");
        assert!(
            project.detail.contains("keld.config.ts"),
            "{}",
            project.detail
        );
        assert!(!all_ok(&checks), "all_ok must be false when project fails");
        let err = project.error.as_ref().expect("§2 error");
        assert_eq!(err.code, PROJECT_LAYOUT_CODE);
        assert!(err.fix.contains("keld create"), "{}", err.fix);
    }

    #[test]
    fn layout_fails_when_main_missing() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(dir.path().join("keld.config.ts"), "export default {}\n").expect("config");
        let checks = run_checks(Some(dir.path()));
        let project = checks
            .iter()
            .find(|c| c.label == "project")
            .expect("project check");
        assert!(!project.ok, "missing src/main.ts must fail: {project:?}");
        assert!(project.detail.contains("src/main.ts"), "{}", project.detail);
        assert!(!all_ok(&checks), "all_ok must be false when project fails");
        let err = project.error.as_ref().expect("§2 error");
        assert_eq!(err.code, PROJECT_LAYOUT_CODE);
    }

    #[test]
    fn renderer_fails_when_index_html_missing() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(dir.path().join("keld.config.ts"), "export default {}\n").expect("config");
        fs::create_dir_all(dir.path().join("src")).expect("src");
        fs::write(dir.path().join("src/main.ts"), "export {}\n").expect("main");
        let project = project_check(Some(dir.path()));
        assert!(project.ok, "config+main is still a project: {project:?}");
        let renderer = renderer_check(dir.path());
        assert!(!renderer.ok, "missing index.html must fail: {renderer:?}");
        let msg = renderer.detail.clone();
        assert!(msg.contains(RENDERER_LOAD_CODE), "{msg}");
        assert!(msg.contains("index.html"), "{msg}");
        assert!(msg.contains("missing"), "{msg}");
        assert!(msg.contains("keld.config.ts"), "{msg}");
        let err = renderer.error.as_ref().expect("§2 error");
        assert_eq!(err.code, RENDERER_LOAD_CODE);
        assert_eq!(err.fix, RENDERER_LOAD_FIX);
        let checks = run_checks(Some(dir.path()));
        assert!(
            !all_ok(&checks),
            "missing renderer must make all_ok false even when project is ok"
        );
    }

    #[test]
    fn facade_root_does_not_require_renderer_and_invalid_root_fails_preflight() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::create_dir_all(dir.path().join("src")).expect("src");
        fs::write(dir.path().join("src/main.ts"), "export {};\n").expect("main");
        fs::write(
            dir.path().join("keld.config.ts"),
            "export default { initialWindow: 'none', entry: 'src/main.ts' } as const;",
        )
        .expect("facade config");
        let facade = renderer_check(dir.path());
        #[cfg(any(target_os = "macos", windows))]
        {
            assert!(
                facade.ok,
                "valid facade with no index.html must pass: {facade:?}"
            );
            assert!(facade.detail.contains("no initial renderer"), "{facade:?}");
            let renderer = run_findings(Some(dir.path()))
                .into_iter()
                .find(|finding| finding.label == "renderer")
                .expect("serialized renderer finding");
            assert!(renderer.ok, "{renderer:?}");
            assert!(renderer.error.is_none());
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            assert!(
                !facade.ok,
                "unsupported facade target must fail: {facade:?}"
            );
            assert!(facade.detail.contains("macOS"), "{facade:?}");
            assert_eq!(
                facade.error.as_ref().map(|error| error.code.as_str()),
                Some(BOOT_CONFIG_CODE)
            );
        }
        fs::write(
            dir.path().join("keld.config.ts"),
            "export default { initialWindow: 'none', ...{ renderer: 'index.html' } } as const;",
        )
        .expect("ambiguous config");
        let ambiguous = renderer_check(dir.path());
        assert!(
            !ambiguous.ok,
            "ambiguous facade root must fail doctor: {ambiguous:?}"
        );
        assert!(ambiguous.detail.contains("initialWindow"), "{ambiguous:?}");
        assert_eq!(
            ambiguous.error.as_ref().map(|error| error.code.as_str()),
            Some(BOOT_CONFIG_CODE)
        );
        assert!(!ambiguous.detail.contains("file is missing"));
    }

    #[test]
    fn facade_custom_entry_passes_layout_without_template_main_or_renderer() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(
            dir.path().join("keld.config.ts"),
            "export default {\n  initialWindow: 'none',\n  entry: \"app/main.ts\",\n} as const;",
        )
        .expect("facade config");
        fs::create_dir_all(dir.path().join("app")).expect("app");
        fs::write(dir.path().join("app/main.ts"), "export {};\n").expect("entry");
        assert!(!dir.path().join("src/main.ts").exists());
        assert!(!dir.path().join("index.html").exists());
        let project = project_check(Some(dir.path()));
        assert!(project.ok, "{project:?}");
        let renderer = renderer_check(dir.path());
        #[cfg(any(target_os = "macos", windows))]
        assert!(renderer.ok, "{renderer:?}");
        #[cfg(not(any(target_os = "macos", windows)))]
        assert!(
            !renderer.ok,
            "facade unsupported on this platform: {renderer:?}"
        );
    }

    #[test]
    fn renderer_follows_config_path_and_rejects_traversal() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(
            dir.path().join("keld.config.ts"),
            "export default {\n  renderer: \"ui/app.html\",\n} as const;\n",
        )
        .expect("config");
        fs::create_dir_all(dir.path().join("src")).expect("src");
        fs::write(dir.path().join("src/main.ts"), "export {}\n").expect("main");
        let missing = renderer_check(dir.path());
        assert!(!missing.ok, "{missing:?}");
        assert!(missing.detail.contains("ui/app.html"), "{}", missing.detail);
        assert!(
            missing.detail.contains(RENDERER_LOAD_CODE),
            "{}",
            missing.detail
        );

        fs::create_dir_all(dir.path().join("ui")).expect("ui");
        fs::write(dir.path().join("ui/app.html"), "<!DOCTYPE html><p>ok</p>\n").expect("html");
        let ok = renderer_check(dir.path());
        assert!(ok.ok, "{ok:?}");
        assert!(ok.detail.contains("ui/app.html"), "{}", ok.detail);

        fs::write(
            dir.path().join("keld.config.ts"),
            "export default {\n  renderer: \"../outside.html\",\n} as const;\n",
        )
        .expect("rewrite config");
        let traversal = renderer_check(dir.path());
        assert!(!traversal.ok, "{traversal:?}");
        assert!(
            traversal.detail.contains("relative"),
            "{}",
            traversal.detail
        );
        assert!(
            traversal.detail.contains("../outside.html"),
            "{}",
            traversal.detail
        );
        assert_eq!(
            traversal.error.as_ref().map(|e| e.code.as_str()),
            Some(RENDERER_LOAD_CODE)
        );
    }

    /// The prefix rules themselves are tested beside their owner, keld-runtime
    /// `strip_verbatim_prefix`; this cell pins doctor's display of a verbatim root.
    #[test]
    fn display_project_path_drops_the_verbatim_prefix() {
        assert_eq!(
            display_project_path(Path::new(r"\\?\C:\Users\runneradmin\app")),
            r"C:\Users\runneradmin\app"
        );
    }

    #[test]
    #[cfg(windows)]
    fn windows_facade_doctor_accepts_no_renderer_after_t2_release_integration() {
        let dir = tempfile::tempdir().expect("doctor fixture");
        fs::write(
            dir.path().join("keld.config.ts"),
            "export default { initialWindow: 'none', entry: 'main.ts' } as const;\n",
        )
        .expect("facade config");
        fs::write(dir.path().join("main.ts"), "export {};\n").expect("entry");
        assert!(!dir.path().join("index.html").exists());
        let result = renderer_check(dir.path());
        assert!(
            result.ok,
            "T2 Windows facade must not require a renderer: {result:?}"
        );
        assert!(result.error.is_none());
    }

    #[test]
    fn bun_missing_fix_is_exact() {
        assert_eq!(
            BUN_MISSING_FIX,
            "install Bun from https://bun.sh and ensure `bun` is on PATH"
        );
        let err = KeldErrorObject::new(
            BUN_MISSING_CODE,
            "Bun runtime not found on PATH",
            BUN_MISSING_FIX,
        );
        assert_eq!(err.fix, BUN_MISSING_FIX);
        assert_eq!(err.code, "KELD-CLI-033");
    }

    #[test]
    fn findings_json_is_array_with_required_fields() {
        let json = findings_json(None).expect("serialize");
        let value: serde_json::Value = serde_json::from_str(&json).expect("parse");
        assert!(value.is_array(), "doctor JSON must be a top-level array");
        let arr = value.as_array().expect("array");
        assert_ne!(arr.len(), 0);
        for item in arr {
            assert!(
                item.get("label")
                    .and_then(serde_json::Value::as_str)
                    .is_some()
            );
            assert!(
                item.get("ok")
                    .and_then(serde_json::Value::as_bool)
                    .is_some()
            );
            assert!(
                item.get("detail")
                    .and_then(serde_json::Value::as_str)
                    .is_some()
            );
            if item["ok"] == serde_json::Value::Bool(false) {
                assert!(
                    item.get("error").and_then(|e| e.get("code")).is_some(),
                    "failed finding must embed §2 error.code: {item}"
                );
                assert!(
                    item.pointer("/error/fix")
                        .and_then(serde_json::Value::as_str)
                        .is_some(),
                    "failed finding must embed §2 error.fix: {item}"
                );
            }
        }
    }

    #[test]
    fn failed_finding_always_has_error_ok_finding_does_not() {
        let dir = tempfile::tempdir().expect("tempdir");
        let findings = run_findings(Some(dir.path()));
        for f in &findings {
            if f.ok {
                assert!(f.error.is_none(), "ok finding must not carry error: {f:?}");
            } else {
                let err = f.error.as_ref().expect("failed finding needs §2 error");
                assert!(err.code.starts_with("KELD-"), "{}", err.code);
                assert_ne!(err.fix.len(), 0);
            }
        }
        let project = findings
            .iter()
            .find(|f| f.label == "project")
            .expect("project finding");
        assert!(!project.ok);
        assert_eq!(
            project.error.as_ref().map(|e| e.code.as_str()),
            Some(PROJECT_LAYOUT_CODE)
        );
    }
}
