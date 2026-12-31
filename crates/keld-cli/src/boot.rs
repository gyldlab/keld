//! Shared boot-byte compiler and owner-private non-release stage (KEL-96/T1a/T4).

use std::fs;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
use std::fs::{File, OpenOptions};
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
use std::io::{self, Read, Seek, SeekFrom, Write};
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
use std::path::Component;
use std::path::{Path, PathBuf};

#[cfg(any(target_os = "macos", target_os = "linux"))]
use keld_core::app_session::DevStageDir;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
use sha2::{Digest, Sha256};
#[cfg(windows)]
use windows_permissions::constants::{SeObjectType, SecurityInformation};
#[cfg(windows)]
use windows_permissions::utilities::current_process_sid;
#[cfg(windows)]
use windows_permissions::wrappers::{GetNamedSecurityInfo, GetSecurityInfo};
#[cfg(windows)]
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::{
    CreateDirectoryW, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
};

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
const PERMISSIONS_BYTES: &[u8] = b"{}\n";
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
const PERMISSIONS_FILE: &str = "keld.permissions.jsonc";
/// Hello/`keld create` embeds the canonical TypeScript transport beside the
/// entry (KEL-136). The boot compiler copies it when present so Bun can resolve
/// `./kipc-transport.ts` from the staged entry. Absence stays valid for
/// fixtures that inline a self-contained entry.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
const KIPC_TRANSPORT_REL: &str = "src/kipc-transport.ts";
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
const LOWER_HEX: &[u8; 16] = b"0123456789abcdef";

/// One completed owner-private non-release app stage.
#[derive(Debug)]
pub struct DevBootStage {
    root: PathBuf,
    host: PathBuf,
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    cleanup_dir: DevStageDir,
    #[cfg(windows)]
    launch_guards: Vec<File>,
}

impl DevBootStage {
    /// Canonical per-launch app root.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Staged no-flag host executable.
    #[must_use]
    pub fn host(&self) -> &Path {
        &self.host
    }

    /// Identity of the directory retained since stage creation, for host cleanup admission.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub(crate) fn stage_identity(&self) -> io::Result<String> {
        self.cleanup_dir.identity()
    }

    /// Remove the original staged directory, even if an ancestor pathname changed.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub(crate) fn cleanup(self) -> io::Result<()> {
        self.cleanup_dir.remove()
    }

    /// Releases the Windows namespace pins after the staged host and its
    /// independent cleanup sentinel both exist.
    #[cfg(windows)]
    pub(crate) fn release_launch_guards(&mut self) {
        self.launch_guards.clear();
    }
}

/// Failure to prove that project input belongs to the invoking OS principal.
#[derive(Debug)]
pub struct ProjectOwnershipError {
    path: PathBuf,
    detail: String,
}

impl ProjectOwnershipError {
    pub(crate) fn foreign(path: PathBuf) -> Self {
        Self {
            path,
            detail: String::from("owner does not equal the invoking OS principal"),
        }
    }

    fn inspection(path: PathBuf, source: impl std::fmt::Display) -> Self {
        Self {
            path,
            detail: format!("owner could not be verified: {source}"),
        }
    }
}

impl std::fmt::Display for ProjectOwnershipError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "KELD-CLI-049: refusing project path `{}` — {}. \
             Move the project below a directory owned by the invoking user and correct the path's ownership before running Keld.",
            self.path.display(),
            self.detail
        )
    }
}

impl std::error::Error for ProjectOwnershipError {}

/// Returns only after `path` is proven to belong to the invoking OS principal.
pub(crate) fn ensure_current_principal_owns(path: &Path) -> Result<(), ProjectOwnershipError> {
    #[cfg(unix)]
    {
        let metadata = fs::metadata(path)
            .map_err(|source| ProjectOwnershipError::inspection(path.to_owned(), source))?;
        ensure_unix_metadata_owned_by(path, &metadata, rustix::process::geteuid().as_raw())
    }
    #[cfg(windows)]
    {
        let current = current_process_sid()
            .map_err(|source| ProjectOwnershipError::inspection(path.to_owned(), source))?;
        let descriptor = GetNamedSecurityInfo(
            path.as_os_str(),
            SeObjectType::SE_FILE_OBJECT,
            SecurityInformation::Owner,
        )
        .map_err(|source| ProjectOwnershipError::inspection(path.to_owned(), source))?;
        if descriptor.owner() != Some(&current) {
            return Err(ProjectOwnershipError::foreign(path.to_owned()));
        }
        Ok(())
    }
    #[cfg(not(any(unix, windows)))]
    {
        Err(ProjectOwnershipError::inspection(
            path.to_owned(),
            "this platform has no implemented project-owner identity check",
        ))
    }
}

/// Returns only after the already-open object is proven to belong to the invoking principal.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn ensure_current_principal_owns_open_file(
    path: &Path,
    file: &File,
) -> Result<(), ProjectOwnershipError> {
    #[cfg(unix)]
    {
        let metadata = file
            .metadata()
            .map_err(|source| ProjectOwnershipError::inspection(path.to_owned(), source))?;
        ensure_unix_metadata_owned_by(path, &metadata, rustix::process::geteuid().as_raw())
    }
    #[cfg(windows)]
    {
        let current = current_process_sid()
            .map_err(|source| ProjectOwnershipError::inspection(path.to_owned(), source))?;
        let descriptor = GetSecurityInfo(
            file,
            SeObjectType::SE_FILE_OBJECT,
            SecurityInformation::Owner,
        )
        .map_err(|source| ProjectOwnershipError::inspection(path.to_owned(), source))?;
        if descriptor.owner() != Some(&current) {
            return Err(ProjectOwnershipError::foreign(path.to_owned()));
        }
        Ok(())
    }
}

#[cfg(unix)]
pub(crate) fn ensure_unix_metadata_owned_by(
    path: &Path,
    metadata: &fs::Metadata,
    invoking_uid: u32,
) -> Result<(), ProjectOwnershipError> {
    use std::os::unix::fs::MetadataExt as _;

    if metadata.uid() != invoking_uid {
        return Err(ProjectOwnershipError::foreign(path.to_owned()));
    }
    Ok(())
}

/// Refuses a file or folder of another user, in or above the project, that can
/// tell Bun which code an import loads.
///
/// Bun looks for these names in every folder above the entry: packages, a
/// `package.json` whose own name matches the import, and the `paths` of a
/// `tsconfig.json` or `jsconfig.json`. In a shared folder such as `/tmp`, another
/// user can add one. Those of the administrator are accepted. One that appears
/// after this check is not covered.
#[cfg(unix)]
fn refuse_foreign_import_sources(
    project_root: &Path,
    invoking_uid: u32,
) -> Result<(), ProjectOwnershipError> {
    use std::os::unix::fs::MetadataExt as _;

    for folder in project_root.ancestors() {
        for name in [
            "node_modules",
            "package.json",
            "tsconfig.json",
            "jsconfig.json",
        ] {
            let path = folder.join(name);
            match fs::symlink_metadata(&path) {
                Ok(metadata) if metadata.uid() == 0 => {}
                Ok(metadata) => ensure_unix_metadata_owned_by(&path, &metadata, invoking_uid)?,
                Err(source) if source.kind() == io::ErrorKind::NotFound => {}
                Err(source) => return Err(ProjectOwnershipError::inspection(path, source)),
            }
        }
    }
    Ok(())
}

/// Failure while compiling the non-release boot stage.
#[derive(Debug)]
pub enum BootCompileError {
    /// Project input did not belong to the invoking principal.
    ProjectOwnership(ProjectOwnershipError),
    /// Another staging phase failed.
    Staging {
        /// Staging operation that failed.
        phase: &'static str,
        /// Underlying failure detail.
        detail: String,
    },
}

impl BootCompileError {
    fn new(phase: &'static str, detail: impl Into<String>) -> Self {
        Self::Staging {
            phase,
            detail: detail.into(),
        }
    }
}

impl From<ProjectOwnershipError> for BootCompileError {
    fn from(value: ProjectOwnershipError) -> Self {
        Self::ProjectOwnership(value)
    }
}

impl std::fmt::Display for BootCompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ProjectOwnership(error) => error.fmt(f),
            Self::Staging { phase, detail } => write!(
                f,
                "KELD-CLI-047: boot staging failed during {phase} — {detail}. \
                 Fix the named project or installation input, or the reported staging \
                 integrity failure, then generate a fresh owner-private dev stage."
            ),
        }
    }
}

impl std::error::Error for BootCompileError {}

/// Compiles exactly the shipping Host's boot contract from already captured inputs.
///
/// The config source is consumed as inert authoring data; Guard is the only parser
/// for the exact permissions bytes. Both `keld dev` and the local macOS build
/// use these bytes, while neither compilation nor this function creates a stage,
/// authority, profile, lease, or executable.
///
/// Only `keld dev` passes `version`: a built application takes it from its bundle.
///
/// # Errors
/// Refuses malformed auth or initial-window configuration, invalid relative
/// entry/renderer paths, invalid permissions, or oversized descriptor output.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
pub fn compile_boot_descriptor_bytes(
    config_source: &str,
    name: &str,
    version: Option<&str>,
    entry: &str,
    renderer: Option<&str>,
    permissions_bytes: &[u8],
) -> Result<Vec<u8>, BootCompileError> {
    let facade = keld_core::initial_window_from_config_ts(config_source)
        .map_err(|source| BootCompileError::new("project config", source.to_string()))?;
    if facade == renderer.is_some() {
        return Err(BootCompileError::new(
            "project config",
            "renderer is required for renderer boots and forbidden with initialWindow: 'none'",
        ));
    }
    validate_relative("entry", entry)?;
    if let Some(renderer) = renderer {
        validate_relative("renderer", renderer)?;
    }
    let declared_profile = keld_guard::parse_manifest(
        std::str::from_utf8(permissions_bytes)
            .map_err(|source| BootCompileError::new("permissions profile", source.to_string()))?,
    )
    .map_err(|source| BootCompileError::new("permissions profile", source.to_string()))?
    .declared_profile();
    let schema = keld_core::app_session::boot_schema(facade, declared_profile);
    let auth_configuration =
        keld_core::auth_configuration_from_config_ts(config_source).map_err(|source| {
            BootCompileError::new("project auth configuration", source.to_string())
        })?;
    let digest = crate::template::hex(&Sha256::digest(permissions_bytes));
    let mut descriptor = serde_json::json!({
        "schema": schema,
        "name": name,
        "entry": entry,
        "renderer": renderer,
        "permissions": {
            "file": PERMISSIONS_FILE,
            "content_sha256": format!("sha256:{digest}"),
        }
    });
    if facade {
        let object = descriptor.as_object_mut().ok_or_else(|| {
            BootCompileError::new("boot descriptor", "generated root is not an object")
        })?;
        object.remove("renderer");
    }
    if let Some(version) = version {
        let object = descriptor.as_object_mut().ok_or_else(|| {
            BootCompileError::new("boot descriptor", "generated root is not an object")
        })?;
        object.insert(String::from("version"), serde_json::Value::from(version));
    }
    // Preserve the exact historical no-auth bytes; Native owns provider checks.
    if !auth_configuration.is_empty() {
        let auth = serde_json::to_value(&auth_configuration).map_err(|source| {
            BootCompileError::new("boot auth configuration", source.to_string())
        })?;
        let object = descriptor.as_object_mut().ok_or_else(|| {
            BootCompileError::new("boot descriptor", "generated root is not an object")
        })?;
        object.insert(String::from("auth"), auth);
    }
    let bytes = serde_json::to_vec(&descriptor)
        .map_err(|source| BootCompileError::new("boot descriptor", source.to_string()))?;
    if bytes.len() > 64 * 1024 {
        return Err(BootCompileError::new(
            "boot descriptor",
            "compiled boot descriptor exceeds the Host's 64 KiB limit",
        ));
    }
    Ok(bytes)
}

#[cfg(target_os = "macos")]
fn require_installed_graph_boot_inputs(
    name: &str,
    main_entry: &str,
    graph_bytes: &[u8],
) -> Result<(), BootCompileError> {
    if name.is_empty() {
        return Err(BootCompileError::new(
            "installed graph boot",
            "name is empty",
        ));
    }
    validate_relative("entry", main_entry)?;
    if graph_bytes.is_empty() || graph_bytes.len() > keld_core::app_session::MAX_GRAPH_BYTES {
        return Err(BootCompileError::new(
            "installed graph boot",
            "graph-v1 source bytes must be present and within the 8 MiB bound",
        ));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn require_installed_graph_config_shape(
    config_source: &str,
    root: &std::collections::BTreeMap<String, keld_core::LiteralConfigValue>,
) -> Result<(), BootCompileError> {
    if !keld_core::initial_window_from_config_ts(config_source)
        .map_err(|error| BootCompileError::new("installed graph config", error.to_string()))?
        || root.contains_key("renderer")
        || root.contains_key("auth")
        || root.keys().any(|key| {
            !matches!(
                key.as_str(),
                "name"
                    | "id"
                    | "version"
                    | "entry"
                    | "initialWindow"
                    | "rendererSource"
                    | "singleInstance"
                    | "applicationNameForUserAgent"
            )
        })
    {
        return Err(BootCompileError::new(
            "installed graph config",
            "original source requires initialWindow: 'none' without renderer or auth",
        ));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn require_installed_graph_renderer_source<'a>(
    root: &std::collections::BTreeMap<String, keld_core::LiteralConfigValue>,
    selected: &'a keld_core::app_session::SelectedRendererSource,
) -> Result<(&'a str, &'a str, &'a str), BootCompileError> {
    use keld_core::LiteralConfigValue;

    let Some(LiteralConfigValue::Object(declared)) = root.get("rendererSource") else {
        return Err(BootCompileError::new(
            "installed graph config",
            "missing closed rendererSource root/entry declaration",
        ));
    };
    let source_root = selected
        .root()
        .to_str()
        .ok_or_else(|| BootCompileError::new("installed graph config", "non UTF-8 source root"))?;
    let source_entry = selected
        .entry()
        .to_str()
        .ok_or_else(|| BootCompileError::new("installed graph config", "non UTF-8 source entry"))?;
    let preload_path = selected
        .preload_path()
        .to_str()
        .ok_or_else(|| BootCompileError::new("installed graph config", "non UTF-8 preload"))?;
    if declared.len() != 2
        || !matches!(declared.get("root"), Some(LiteralConfigValue::Text(path)) if path == source_root)
        || !matches!(declared.get("entry"), Some(LiteralConfigValue::Text(path)) if path == source_entry)
    {
        return Err(BootCompileError::new(
            "installed graph config",
            "selected rendererSource differs from the app's closed literal declaration",
        ));
    }
    Ok((source_root, source_entry, preload_path))
}

#[cfg(target_os = "macos")]
fn require_installed_graph_legacy_permissions(
    permissions_bytes: &[u8],
) -> Result<(), BootCompileError> {
    let manifest =
        keld_guard::parse_manifest(std::str::from_utf8(permissions_bytes).map_err(|error| {
            BootCompileError::new("installed graph permissions", error.to_string())
        })?)
        .map_err(|error| BootCompileError::new("installed graph permissions", error.to_string()))?;
    if manifest.declared_profile() != Some(keld_guard::DeclaredProfile::Legacy) {
        return Err(BootCompileError::new(
            "installed graph permissions",
            "rendererSource requires an explicit root /profile: 'legacy'; no inferred permission",
        ));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn encode_installed_graph_preload_sha256(
    selected: &keld_core::app_session::SelectedRendererSource,
) -> String {
    let preload_sha256 = selected.preload_sha256();
    preload_sha256
        .iter()
        .flat_map(|byte| {
            [
                char::from(LOWER_HEX[usize::from(byte >> 4)]),
                char::from(LOWER_HEX[usize::from(byte & 15)]),
            ]
        })
        .collect::<String>()
}

#[cfg(target_os = "macos")]
fn serialize_installed_graph_descriptor(
    descriptor: &mut serde_json::Value,
    single_instance: Option<keld_core::SingleInstanceDeclaration>,
    application_name_for_user_agent: Option<String>,
) -> Result<Vec<u8>, BootCompileError> {
    let object = descriptor.as_object_mut().ok_or_else(|| {
        BootCompileError::new("installed graph boot", "generated root is not an object")
    })?;
    if let Some(declaration) = single_instance {
        object.insert(
            String::from("singleInstance"),
            serde_json::to_value(declaration).map_err(|error| {
                BootCompileError::new("singleInstance encoding", error.to_string())
            })?,
        );
    }
    if let Some(application_name) = application_name_for_user_agent {
        object.insert(
            String::from("applicationNameForUserAgent"),
            serde_json::Value::String(application_name),
        );
    }
    let bytes = serde_json::to_vec(descriptor)
        .map_err(|error| BootCompileError::new("installed graph boot", error.to_string()))?;
    if bytes.len() > 64 * 1024 {
        return Err(BootCompileError::new(
            "installed graph boot",
            "compiled boot-6 descriptor exceeds the Host's 64 KiB bound",
        ));
    }
    Ok(bytes)
}

/// Compile the one installed macOS graph-facade boot variant from Pack's
/// already copied and GH499-admitted graph-v1 bytes. This is a pure compiler:
/// it opens no paths, publishes no stage, and cannot mint a Guard grant.
///
/// Boot schema 6 is independent of the installed *launch-facts* schema 6.
/// The existing development and renderer boot schemas 1–4 remain unchanged.
///
/// # Errors
/// Refuses non-Legacy, a renderer/auth declaration, mismatched source selector,
/// a missing graph or noncanonical main entry before producing any bytes.
#[cfg(target_os = "macos")]
pub fn compile_installed_graph_boot_descriptor_bytes(
    config_source: &str,
    name: &str,
    main_entry: &str,
    permissions_bytes: &[u8],
    graph_bytes: &[u8],
    selected: &keld_core::app_session::SelectedRendererSource,
) -> Result<Vec<u8>, BootCompileError> {
    use keld_core::LiteralConfigValue;

    require_installed_graph_boot_inputs(name, main_entry, graph_bytes)?;
    let root = keld_core::literal_config_from_ts(config_source)
        .map_err(|error| BootCompileError::new("installed graph config", error.to_string()))?;
    require_installed_graph_config_shape(config_source, &root)?;
    let Some(LiteralConfigValue::Text(app_id)) = root.get("id") else {
        return Err(BootCompileError::new(
            "installed graph config",
            "a canonical literal application id is required",
        ));
    };
    keld_core::validate_canonical_app_id(app_id)
        .map_err(|error| BootCompileError::new("installed graph app id", error.to_string()))?;
    let single_instance =
        keld_core::single_instance_from_config_ts(config_source).map_err(|error| {
            BootCompileError::new("installed graph singleInstance", error.to_string())
        })?;
    if single_instance
        .as_ref()
        .is_some_and(|declaration| declaration.id() != app_id.as_str())
    {
        return Err(BootCompileError::new(
            "installed graph singleInstance",
            "singleInstance.id must equal the canonical application id",
        ));
    }
    let application_name_for_user_agent =
        keld_core::application_name_for_user_agent_from_config_ts(config_source).map_err(
            |error| {
                BootCompileError::new(
                    "installed graph applicationNameForUserAgent",
                    error.to_string(),
                )
            },
        )?;
    if !matches!(root.get("name"), Some(LiteralConfigValue::Text(value)) if value == name)
        || match root.get("entry") {
            Some(LiteralConfigValue::Text(value)) => value != main_entry,
            None => keld_core::DEFAULT_ENTRY != main_entry,
            _ => true,
        }
    {
        return Err(BootCompileError::new(
            "installed graph config",
            "supplied main entry or name differs from the app's closed literal declaration",
        ));
    }
    let (source_root, source_entry, preload_path) =
        require_installed_graph_renderer_source(&root, selected)?;
    require_installed_graph_legacy_permissions(permissions_bytes)?;
    let permissions_sha256 = crate::template::hex(&Sha256::digest(permissions_bytes));
    let graph_sha256 = crate::template::hex(&Sha256::digest(graph_bytes));
    let preload_sha256 = encode_installed_graph_preload_sha256(selected);
    let mut descriptor = serde_json::json!({
        "schema": 6,
        "name": name,
        "entry": main_entry,
        "permissions": {
            "file": PERMISSIONS_FILE,
            "content_sha256": format!("sha256:{permissions_sha256}"),
        },
        "graph": {
            "file": keld_core::app_session::GRAPH_FILE,
            "content_sha256": format!("sha256:{graph_sha256}"),
        },
        "rendererSource": {
            "root": source_root,
            "entry": source_entry,
        },
        "preload": {
            "path": preload_path,
            "content_sha256": format!("sha256:{preload_sha256}"),
        },
    });
    serialize_installed_graph_descriptor(
        &mut descriptor,
        single_instance,
        application_name_for_user_agent
            .as_ref()
            .map(|application_name| application_name.as_str().to_owned()),
    )
}

#[cfg(all(test, target_os = "macos"))]
mod installed_graph_boot_tests {
    use super::*;
    use serde_json::{Value, json};

    const CONFIG: &str = "export default {name:'Demo',id:'dev.example.demo',version:'1.2.3',entry:'src/main.ts',initialWindow:'none',rendererSource:{root:'client/published',entry:'pages/editor.html'}} as const;";
    const GRAPH: &[u8] = b"keld.stage.graph/v1\n";
    const PERMISSIONS: &[u8] = br#"{"profile":"legacy"}"#;

    fn selected()
    -> Result<keld_core::app_session::SelectedRendererSource, Box<dyn std::error::Error>> {
        Ok(keld_core::app_session::SelectedRendererSource::new(
            "client/published",
            "pages/editor.html",
            "bootstrap/original-preload.cjs",
            [0xab; 32],
        )?)
    }

    #[test]
    fn installed_graph_boot_six_binds_known_bytes_and_has_no_other_authority_fields()
    -> Result<(), Box<dyn std::error::Error>> {
        // The two expected SHA-256 literals were calculated independently
        // from these exact byte strings, not from the implementation under test.
        let bytes = compile_installed_graph_boot_descriptor_bytes(
            CONFIG,
            "Demo",
            "src/main.ts",
            PERMISSIONS,
            GRAPH,
            &selected()?,
        )
        .expect("pure installed graph compiler");
        let actual: Value = serde_json::from_slice(&bytes).expect("strict boot JSON");
        assert_eq!(
            actual,
            json!({
                "schema": 6,
                "name": "Demo",
                "entry": "src/main.ts",
                "permissions": {
                    "file": "keld.permissions.jsonc",
                    "content_sha256": "sha256:578b29790d2ab97e8c3e5dacb92d294c2155bdab922b626c965f1c414eaf6db7"
                },
                "graph": {
                    "file": "keld.stage-graph.json",
                    "content_sha256": "sha256:19e1a4c3b0f42ca2a87ece27b0673d6d1579b9619453a0dbd7f09491292e512a"
                },
                "rendererSource": {
                    "root": "client/published",
                    "entry": "pages/editor.html"
                },
                "preload": {
                    "path": "bootstrap/original-preload.cjs",
                    "content_sha256": format!("sha256:{}", "ab".repeat(32))
                }
            })
        );
        for forbidden in ["renderer", "auth", "profile", "sourceUrl"] {
            assert!(
                actual.get(forbidden).is_none(),
                "{forbidden} leaked into boot6"
            );
        }
        // Fail if a mutation adds an alternate boot authority or drops one
        // of the exact selected source/preload binding fields.
        assert_eq!(actual.as_object().expect("closed object").len(), 7);
        Ok(())
    }

    #[test]
    fn installed_graph_boot_serializes_only_present_runtime_declarations()
    -> Result<(), Box<dyn std::error::Error>> {
        for (declarations, expected_fields) in [
            ("singleInstance:{id:'dev.example.demo'},", 8),
            ("applicationNameForUserAgent:'Example/1 Native',", 8),
            (
                "singleInstance:{id:'dev.example.demo'},applicationNameForUserAgent:'Example/1 Native',",
                9,
            ),
        ] {
            let config = CONFIG.replace(
                "rendererSource:",
                &(declarations.to_owned() + "rendererSource:"),
            );
            let bytes = compile_installed_graph_boot_descriptor_bytes(
                &config,
                "Demo",
                "src/main.ts",
                PERMISSIONS,
                GRAPH,
                &selected()?,
            )
            .expect("optional boot-6 runtime declarations");
            let actual: Value = serde_json::from_slice(&bytes).expect("strict boot JSON");
            assert_eq!(actual["schema"], 6);
            assert_eq!(
                actual.as_object().expect("closed boot").len(),
                expected_fields
            );
            if declarations.contains("singleInstance") {
                assert_eq!(actual["singleInstance"], json!({"id":"dev.example.demo"}));
            } else {
                assert!(actual.get("singleInstance").is_none());
            }
            if declarations.contains("applicationNameForUserAgent") {
                assert_eq!(actual["applicationNameForUserAgent"], "Example/1 Native");
            } else {
                assert!(actual.get("applicationNameForUserAgent").is_none());
            }
        }
        Ok(())
    }

    #[test]
    fn installed_graph_compiler_refuses_unbound_or_malformed_runtime_declarations()
    -> Result<(), Box<dyn std::error::Error>> {
        for declaration in [
            "singleInstance:{id:'dev.example.other'}",
            "singleInstance:{id:'dev.example.demo',extra:'yes'}",
            "singleInstance:{id:'dev.example.demo',id:'dev.example.demo'}",
            "singleInstance:null",
            "singleInstance:['dev.example.demo']",
            "applicationNameForUserAgent:null",
            "applicationNameForUserAgent:''",
            "applicationNameForUserAgent:' Trailing '",
            "applicationNameForUserAgent:'A',applicationNameForUserAgent:'B'",
        ] {
            let config =
                CONFIG.replace("rendererSource:", &format!("{declaration},rendererSource:"));
            assert!(
                compile_installed_graph_boot_descriptor_bytes(
                    &config,
                    "Demo",
                    "src/main.ts",
                    PERMISSIONS,
                    GRAPH,
                    &selected()?,
                )
                .is_err(),
                "accepted {config}"
            );
        }
        for config in [
            CONFIG.replace("id:'dev.example.demo',", ""),
            CONFIG.replace("dev.example.demo", "Dev.Example.Demo"),
        ] {
            assert!(
                compile_installed_graph_boot_descriptor_bytes(
                    &config,
                    "Demo",
                    "src/main.ts",
                    PERMISSIONS,
                    GRAPH,
                    &selected()?,
                )
                .is_err(),
                "accepted noncanonical or absent app identity"
            );
        }
        Ok(())
    }

    #[test]
    fn installed_graph_boot_rejects_source_policy_and_graph_single_fault_mutations()
    -> Result<(), Box<dyn std::error::Error>> {
        let wrong_source = keld_core::app_session::SelectedRendererSource::new(
            "unrelated",
            "pages/editor.html",
            "bootstrap/original-preload.cjs",
            [0xab; 32],
        )
        .expect("syntax-valid mismatched source");
        let negatives: [(
            &str,
            &[u8],
            &[u8],
            keld_core::app_session::SelectedRendererSource,
        ); 4] = [
            (CONFIG, br#"{"profile":"strict"}"#, GRAPH, selected()?),
            (CONFIG, b"{}", GRAPH, selected()?),
            (CONFIG, PERMISSIONS, &b""[..], selected()?),
            (CONFIG, PERMISSIONS, GRAPH, wrong_source),
        ];
        for (config, policy, graph, selected) in negatives {
            assert!(
                compile_installed_graph_boot_descriptor_bytes(
                    config,
                    "Demo",
                    "src/main.ts",
                    policy,
                    graph,
                    &selected,
                )
                .is_err(),
                "accepted an unqualified source, policy, or graph"
            );
        }
        for config in [
            CONFIG.replace("initialWindow:'none',", ""),
            CONFIG.replace("initialWindow:'none',", "renderer:'index.html',"),
            CONFIG.replace("initialWindow:'none',", "initialWindow:'none',auth:{},"),
            CONFIG.replace("client/published", "different/root"),
            CONFIG.replace("rendererSource:{root:", "rendererSource:null,other:{root:"),
        ] {
            assert!(
                compile_installed_graph_boot_descriptor_bytes(
                    &config,
                    "Demo",
                    "src/main.ts",
                    PERMISSIONS,
                    GRAPH,
                    &selected()?,
                )
                .is_err(),
                "accepted a changed rendererSource declaration: {config}"
            );
        }
        assert!(
            compile_installed_graph_boot_descriptor_bytes(
                CONFIG,
                "Demo",
                "src/other.ts",
                PERMISSIONS,
                GRAPH,
                &selected()?,
            )
            .is_err(),
            "caller may not compile a main entry different from the closed application input"
        );
        Ok(())
    }
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
struct StageGuard {
    #[cfg(windows)]
    root: PathBuf,
    keep: bool,
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    cleanup_dir: Option<DevStageDir>,
    #[cfg(windows)]
    launch_guards: Vec<File>,
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
impl Drop for StageGuard {
    fn drop(&mut self) {
        if !self.keep {
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            if let Some(directory) = self.cleanup_dir.take() {
                let _ = directory.remove();
            }
            #[cfg(windows)]
            {
                self.launch_guards.clear();
                let _ = fs::remove_dir_all(&self.root);
            }
        }
    }
}

/// Opens a directory only to look up names in it, so mode `0100` is enough.
#[cfg(target_os = "linux")]
const DIRECTORY_SEARCH: rustix::fs::OFlags = rustix::fs::OFlags::PATH;
/// `O_EXEC` from macOS `sys/fcntl.h`; with `O_DIRECTORY` it is `O_SEARCH`. rustix has no name for it.
#[cfg(target_os = "macos")]
const DIRECTORY_SEARCH: rustix::fs::OFlags = rustix::fs::OFlags::from_bits_retain(0x4000_0000);

/// Names the fix when a no-follow open meets a symbolic link.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn project_source_error(kind: &'static str, source: rustix::io::Errno) -> BootCompileError {
    use rustix::io::Errno;

    if matches!(source, Errno::LOOP | Errno::NOTDIR) {
        return BootCompileError::new(
            kind,
            format!(
                "path goes through a symbolic link or a non-directory ({source}); use real files and directories inside the project"
            ),
        );
    }
    BootCompileError::new(kind, source.to_string())
}

/// Opens project inputs beneath one retained root and returns the exact admitted objects.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
#[derive(Debug)]
struct ProjectSourceRoot {
    path: PathBuf,
    #[cfg(unix)]
    root: File,
    // Keep the admitted root handle open for the lifetime of this owner.
    #[cfg(windows)]
    _root_pin: File,
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
impl ProjectSourceRoot {
    fn open_with_owner_check<F>(
        path: PathBuf,
        owner_check: &mut F,
    ) -> Result<Self, BootCompileError>
    where
        F: FnMut(&Path, &File) -> Result<(), ProjectOwnershipError>,
    {
        #[cfg(unix)]
        let root = {
            use rustix::fs::{Mode, OFlags, open};

            File::from(
                open(
                    &path,
                    DIRECTORY_SEARCH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                    Mode::empty(),
                )
                .map_err(|source| BootCompileError::new("project root", source.to_string()))?,
            )
        };
        #[cfg(windows)]
        let root = {
            use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};

            let root = OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .open(&path)
                .map_err(|source| BootCompileError::new("project root", source.to_string()))?;
            let metadata = root
                .metadata()
                .map_err(|source| BootCompileError::new("project root", source.to_string()))?;
            if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(BootCompileError::new(
                    "project root",
                    "selected root is a reparse point",
                ));
            }
            root
        };
        let metadata = root
            .metadata()
            .map_err(|source| BootCompileError::new("project root", source.to_string()))?;
        if !metadata.is_dir() {
            return Err(BootCompileError::new(
                "project root",
                "selected root is not a directory",
            ));
        }
        owner_check(&path, &root)?;
        Ok(Self {
            path,
            #[cfg(unix)]
            root,
            #[cfg(windows)]
            _root_pin: root,
        })
    }

    fn open_required<F>(
        &self,
        relative: &str,
        kind: &'static str,
        owner_check: &mut F,
    ) -> Result<File, BootCompileError>
    where
        F: FnMut(&Path, &File) -> Result<(), ProjectOwnershipError>,
    {
        self.open_optional(relative, kind, owner_check)?
            .ok_or_else(|| BootCompileError::new(kind, "project source does not exist"))
    }

    fn open_optional<F>(
        &self,
        relative: &str,
        kind: &'static str,
        owner_check: &mut F,
    ) -> Result<Option<File>, BootCompileError>
    where
        F: FnMut(&Path, &File) -> Result<(), ProjectOwnershipError>,
    {
        validate_relative(kind, relative)?;
        let Some(file) = self.open_relative(relative, kind)? else {
            return Ok(None);
        };
        let metadata = file
            .metadata()
            .map_err(|source| BootCompileError::new(kind, source.to_string()))?;
        if !metadata.is_file() {
            return Err(BootCompileError::new(kind, "target is not a regular file"));
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt as _;

            if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(BootCompileError::new(kind, "target is a reparse point"));
            }
        }
        owner_check(&self.path.join(relative), &file)?;
        Ok(Some(file))
    }

    /// Selects the policy beneath the same root as the staged code, so a replaced
    /// project path cannot pair one directory's code with another's permissions.
    #[cfg(target_os = "macos")]
    fn permissions(&self) -> Result<ProjectPermissionsSource, BootCompileError> {
        let root = self.root.try_clone().map_err(|source| {
            BootCompileError::new("permissions source root", source.to_string())
        })?;
        let invoking_uid = rustix::process::geteuid().as_raw();
        ProjectPermissionsSource::open_beneath(root, &self.path, |path, metadata| {
            ensure_unix_metadata_owned_by(path, metadata, invoking_uid)
        })
    }

    #[cfg(unix)]
    fn open_relative(
        &self,
        relative: &str,
        kind: &'static str,
    ) -> Result<Option<File>, BootCompileError> {
        use rustix::fs::{Mode, OFlags, openat};

        let components = relative.split('/').collect::<Vec<_>>();
        let Some((leaf, parents)) = components.split_last() else {
            return Ok(None);
        };
        let mut opened_parent = None;
        for component in parents {
            let opened = {
                let parent = opened_parent.as_ref().unwrap_or(&self.root);
                openat(
                    parent,
                    *component,
                    DIRECTORY_SEARCH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                    Mode::empty(),
                )
            };
            match opened {
                Ok(directory) => opened_parent = Some(File::from(directory)),
                Err(source) if source == rustix::io::Errno::NOENT => return Ok(None),
                Err(source) => return Err(project_source_error(kind, source)),
            }
        }
        let parent = opened_parent.as_ref().unwrap_or(&self.root);
        match openat(
            parent,
            *leaf,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
            Mode::empty(),
        ) {
            Ok(file) => Ok(Some(File::from(file))),
            Err(source) if source == rustix::io::Errno::NOENT => Ok(None),
            Err(source) => Err(project_source_error(kind, source)),
        }
    }

    #[cfg(windows)]
    fn open_relative(
        &self,
        relative: &str,
        kind: &'static str,
    ) -> Result<Option<File>, BootCompileError> {
        use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};

        let components = relative.split('/').collect::<Vec<_>>();
        let Some((leaf, parents)) = components.split_last() else {
            return Ok(None);
        };
        let mut path = self.path.clone();
        let mut retained_parents = Vec::with_capacity(parents.len());
        // The root and every opened ancestor omit FILE_SHARE_DELETE, so their
        // names cannot be replaced while the next component is selected.
        for component in parents {
            path.push(*component);
            let directory = match OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .open(&path)
            {
                Ok(directory) => directory,
                Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(source) => return Err(BootCompileError::new(kind, source.to_string())),
            };
            let metadata = directory
                .metadata()
                .map_err(|source| BootCompileError::new(kind, source.to_string()))?;
            if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
            {
                return Err(BootCompileError::new(
                    kind,
                    "parent is not a non-reparse directory",
                ));
            }
            retained_parents.push(directory);
        }
        path.push(*leaf);
        match OpenOptions::new()
            .read(true)
            // Keep the selected leaf bound to this handle through staging.
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)
        {
            Ok(file) => Ok(Some(file)),
            Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(BootCompileError::new(kind, source.to_string())),
        }
    }
}

/// Owns the selected project directory and fixed policy leaf until capture ends.
#[cfg(target_os = "macos")]
#[derive(Debug)]
struct ProjectPermissionsSource {
    root: File,
    policy: Option<File>,
    display_path: PathBuf,
}

#[cfg(target_os = "macos")]
impl ProjectPermissionsSource {
    fn open(project_root: &Path) -> Result<Self, BootCompileError> {
        let invoking_uid = rustix::process::geteuid().as_raw();
        Self::open_with_owner_check(project_root, |path, metadata| {
            ensure_unix_metadata_owned_by(path, metadata, invoking_uid)
        })
    }

    fn open_with_owner_check<F>(
        project_root: &Path,
        mut owner_check: F,
    ) -> Result<Self, BootCompileError>
    where
        F: FnMut(&Path, &fs::Metadata) -> Result<(), ProjectOwnershipError>,
    {
        use rustix::fs::{Mode, OFlags, open};

        let root = File::from(
            open(
                project_root,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|source| {
                BootCompileError::new("permissions source root", source.to_string())
            })?,
        );
        let root_metadata = root.metadata().map_err(|source| {
            BootCompileError::new("permissions source root", source.to_string())
        })?;
        if !root_metadata.is_dir() {
            return Err(BootCompileError::new(
                "permissions source root",
                "selected root is not a directory",
            ));
        }
        owner_check(project_root, &root_metadata)?;
        Self::open_beneath(root, project_root, owner_check)
    }

    /// Selects the policy leaf beneath a root that the caller already checked.
    fn open_beneath<F>(
        root: File,
        project_root: &Path,
        mut owner_check: F,
    ) -> Result<Self, BootCompileError>
    where
        F: FnMut(&Path, &fs::Metadata) -> Result<(), ProjectOwnershipError>,
    {
        use rustix::fs::{Mode, OFlags, openat};

        let display_path = project_root.join(PERMISSIONS_FILE);
        // Open the leaf itself without following links. NONBLOCK prevents a
        // FIFO from waiting for a writer before retained-metadata validation.
        let policy = match openat(
            &root,
            PERMISSIONS_FILE,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
            Mode::empty(),
        ) {
            Ok(fd) => Some(File::from(fd)),
            Err(source) if source == rustix::io::Errno::NOENT => None,
            Err(source) => {
                return Err(BootCompileError::new(
                    "permissions source",
                    source.to_string(),
                ));
            }
        };
        if let Some(file) = &policy {
            let metadata = file.metadata().map_err(|source| {
                BootCompileError::new("permissions source", source.to_string())
            })?;
            if !metadata.is_file() {
                return Err(BootCompileError::new(
                    "permissions source",
                    "selected source is not a regular file",
                ));
            }
            owner_check(&display_path, &metadata)?;
        }
        Ok(Self {
            root,
            policy,
            display_path,
        })
    }

    fn capture(self) -> Result<Vec<u8>, BootCompileError> {
        let result = match self.policy {
            Some(file) => keld_guard::read_manifest_bytes(file, &self.display_path)
                .map_err(|source| BootCompileError::new("permissions source", source.to_string())),
            None => Ok(PERMISSIONS_BYTES.to_vec()),
        };
        // Keep the selected directory object alive through the entire read,
        // including a bounded-read failure, then release both source handles.
        drop(self.root);
        result
    }
}

/// Captures the required macOS packaging manifest from the same owner-checked,
/// no-follow retained source used by the development boot compiler.
///
/// # Errors
/// Refuses missing, nonregular, foreign-owned, unreadable, or oversized policy.
#[cfg(target_os = "macos")]
pub fn capture_required_packaging_permissions(
    project_root: &Path,
) -> Result<Vec<u8>, BootCompileError> {
    let source = ProjectPermissionsSource::open(project_root)?;
    if source.policy.is_none() {
        return Err(BootCompileError::new(
            "permissions source",
            "keld.permissions.jsonc must exist for packaging; no default policy is synthesized",
        ));
    }
    source.capture()
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux", windows)))]
mod packaging_boot_tests {
    use super::compile_boot_descriptor_bytes;
    use serde_json::{Value, json};

    // Fixture construction must fail the test when an expected valid input is
    // refused; no production error path uses this assertion-only helper.
    #[allow(
        clippy::expect_used,
        reason = "test-only helper: a failed setup must fail the test"
    )]
    fn compile(config: &str, renderer: Option<&str>, policy: &[u8]) -> Value {
        let bytes =
            compile_boot_descriptor_bytes(config, "Demo", None, "src/main.ts", renderer, policy)
                .expect("shared compiler");
        serde_json::from_slice(&bytes).expect("closed compiled descriptor")
    }

    #[test]
    fn shared_dev_and_pack_compiler_preserves_schema_one_exact_policy_digest() {
        let result = compile(
            "export default {name:'Demo',renderer:'index.html'} as const;",
            Some("index.html"),
            b"{}\n",
        );
        // SHA-256 independently checked with the shell's shasum -a 256.
        assert_eq!(
            result,
            json!({
                "schema": 1,
                "name": "Demo",
                "entry": "src/main.ts",
                "renderer": "index.html",
                "permissions": {
                    "file": "keld.permissions.jsonc",
                    "content_sha256": "sha256:ca3d163bab055381827226140568f3bef7eaac187cebd76878e0b63e9e442356"
                }
            })
        );
    }

    #[test]
    fn declared_profile_selects_guarded_schema_without_carrying_second_profile() {
        let legacy = br#"{"profile":"legacy"}"#;
        let renderer = compile(
            "export default {name:'Demo',renderer:'index.html'} as const;",
            Some("index.html"),
            legacy,
        );
        assert_eq!(renderer["schema"], 3);
        assert!(renderer.get("profile").is_none());
        let facade = compile(
            "export default {name:'Demo',initialWindow:'none'} as const;",
            None,
            legacy,
        );
        assert_eq!(facade["schema"], 4);
        assert!(facade.get("renderer").is_none());
        assert!(facade.get("auth").is_none());
        let unprofiled = compile(
            "export default {name:'Demo',initialWindow:'none'} as const;",
            None,
            b"{}",
        );
        assert_eq!(unprofiled["schema"], 2);
    }

    #[test]
    fn malformed_policy_and_mismatched_boot_shape_fail_before_any_stage() {
        for policy in [
            br#"{"profile":"legacy","profile":"strict"}"#.as_slice(),
            br#"{"profile":"unverified"}"#,
            b"\xff",
            b"",
        ] {
            assert!(
                compile_boot_descriptor_bytes(
                    "export default {name:'Demo'}",
                    "Demo",
                    None,
                    "src/main.ts",
                    Some("index.html"),
                    policy,
                )
                .is_err()
            );
        }
        for (config, renderer) in [
            ("export default {name:'Demo'}", None),
            (
                "export default {name:'Demo',initialWindow:'none'}",
                Some("index.html"),
            ),
            (
                "export default {name:'Demo',renderer:'index.html'}",
                Some("../escape.html"),
            ),
            ("export default {name:'Demo'}", Some("/absolute.html")),
        ] {
            assert!(
                compile_boot_descriptor_bytes(config, "Demo", None, "src/main.ts", renderer, b"{}")
                    .is_err()
            );
        }
    }
}

/// Compiles one fresh, non-release owner-private platform boot stage.
///
/// This is a tooling surface: it creates the bytes consumed by the exact
/// `keld_core::app_session` host API, but cannot select boot input inside the
/// host process or mint application authority.
///
/// # Errors
///
/// Returns [`BootCompileError`] for unsupported platforms, unsafe/missing
/// project inputs, random-source failure, stage I/O, or host copy mismatch.
pub fn stage_dev_boot(
    project_root: &Path,
    developer_host: &Path,
) -> Result<DevBootStage, BootCompileError> {
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        let _ = (project_root, developer_host);
        Err(BootCompileError::new(
            "platform availability",
            "the boot compiler supports macOS, Linux, and Windows; complete KEL-96/T4 for this platform",
        ))
    }
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    {
        stage_dev_boot_platform(project_root, developer_host)
    }
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn stage_dev_boot_platform(
    project_root: &Path,
    developer_host: &Path,
) -> Result<DevBootStage, BootCompileError> {
    stage_dev_boot_platform_with_owner_check(
        project_root,
        developer_host,
        ensure_current_principal_owns_open_file,
    )
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
#[allow(
    clippy::too_many_lines,
    reason = "one atomic staging transaction keeps cleanup and integrity checks contiguous"
)]
fn stage_dev_boot_platform_with_owner_check<F>(
    project_root: &Path,
    developer_host: &Path,
    mut owner_check: F,
) -> Result<DevBootStage, BootCompileError>
where
    F: FnMut(&Path, &File) -> Result<(), ProjectOwnershipError>,
{
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    use std::os::unix::fs::PermissionsExt as _;

    let project_root = project_root
        .canonicalize()
        .map_err(|source| BootCompileError::new("project root", source.to_string()))?;
    let project_sources =
        ProjectSourceRoot::open_with_owner_check(project_root.clone(), &mut owner_check)?;
    #[cfg(unix)]
    refuse_foreign_import_sources(&project_root, rustix::process::geteuid().as_raw())?;
    let mut config_source =
        project_sources.open_required("keld.config.ts", "project config", &mut owner_check)?;
    let mut config = String::new();
    config_source
        .read_to_string(&mut config)
        .map_err(|source| BootCompileError::new("project config", source.to_string()))?;
    let name = keld_core::title_from_config_ts(&config)
        .unwrap_or_else(|| keld_core::DEFAULT_HELLO_TITLE.to_owned());
    let entry = keld_core::entry_from_config_ts(&config)
        .unwrap_or_else(|| keld_core::DEFAULT_ENTRY.to_owned());
    let facade = keld_core::initial_window_from_config_ts(&config)
        .map_err(|source| BootCompileError::new("project config", source.to_string()))?;
    // Linux must refuse an unsupported declaration before staging a bootable
    // descriptor. Windows stages it: its host owns the boot admission (GH-1188 D2).
    #[cfg(target_os = "linux")]
    if facade {
        return Err(BootCompileError::new(
            "project config",
            "initialWindow: \"none\" requires macOS facade boot support; remove initialWindow for renderer boots",
        ));
    }
    let renderer = (!facade).then(|| {
        keld_core::renderer_from_config_ts(&config)
            .unwrap_or_else(|| keld_core::DEFAULT_RENDERER.to_owned())
    });
    validate_relative("entry", &entry)?;
    if let Some(renderer) = &renderer {
        validate_relative("renderer", renderer)?;
    }

    #[cfg(target_os = "macos")]
    let permissions_snapshot = project_sources.permissions()?.capture()?;
    #[cfg(target_os = "macos")]
    let permissions_bytes = permissions_snapshot.as_slice();
    // The historical fixed policy remains the output on these platforms,
    // but it must never silently erase an explicit project request.
    #[cfg(not(target_os = "macos"))]
    match keld_guard::load_manifest(&project_root.join(PERMISSIONS_FILE)) {
        Ok(manifest) if manifest.declared_profile().is_some() => {
            return Err(BootCompileError::new(
                "permissions profile",
                "explicit security profiles are qualified only for macOS primary boots; preserve the request and use a supporting target",
            ));
        }
        Ok(_) | Err(keld_guard::ManifestError::NotFound { .. }) => (),
        Err(source) => {
            return Err(BootCompileError::new(
                "permissions profile",
                source.to_string(),
            ));
        }
    };
    #[cfg(not(target_os = "macos"))]
    let permissions_bytes = PERMISSIONS_BYTES;
    let version = keld_core::version_from_config_ts(&config)
        .map_err(|source| BootCompileError::new("project version", source.to_string()))?;
    let compiled_boot = compile_boot_descriptor_bytes(
        &config,
        &name,
        version.as_deref(),
        &entry,
        renderer.as_deref(),
        permissions_bytes,
    )?;

    let mut entry_source = project_sources.open_required(&entry, "entry", &mut owner_check)?;
    let mut renderer_source = match renderer.as_deref() {
        Some(relative) => {
            Some(project_sources.open_required(relative, "renderer", &mut owner_check)?)
        }
        None => None,
    };
    let mut transport_source =
        project_sources.open_optional(KIPC_TRANSPORT_REL, "kipc transport", &mut owner_check)?;
    let (developer_host_path, mut host_source, host_source_metadata) =
        open_developer_executable(developer_host, "developer host")?;
    #[cfg(not(target_os = "linux"))]
    let _ = developer_host_path;
    #[cfg(target_os = "linux")]
    let (_, mut launcher_source, launcher_source_metadata) = open_developer_executable(
        &developer_host_path
            .parent()
            .ok_or_else(|| BootCompileError::new("developer launcher", "host has no parent"))?
            .join("keld-role-launcher"),
        "developer launcher",
    )?;

    let dev_root = project_root.join(".keld/dev");
    #[cfg(target_os = "macos")]
    fs::create_dir_all(&dev_root)
        .map_err(|source| BootCompileError::new("dev root", source.to_string()))?;
    #[cfg(target_os = "linux")]
    prepare_linux_dev_root(&project_root, &dev_root)?;
    #[cfg(windows)]
    let launch_guards = prepare_windows_launch_parents(&project_root, &dev_root)?;
    let root = create_launch_root(&dev_root)?;
    let mut guard = StageGuard {
        #[cfg(windows)]
        root: root.clone(),
        keep: false,
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        cleanup_dir: None,
        #[cfg(windows)]
        launch_guards,
    };
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        guard.cleanup_dir = Some(
            DevStageDir::open_new(&root)
                .map_err(|source| BootCompileError::new("stage handle", source.to_string()))?,
        );
    }
    #[cfg(windows)]
    {
        guard.launch_guards.push(open_windows_launch_guard(&root)?);
        verify_windows_stage_acl(&root)?;
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    let staged_host = root.join("keld-host");
    #[cfg(windows)]
    let staged_host = root.join("keld-host.exe");
    #[cfg(windows)]
    let source_digest = stage_developer_executable(
        &mut host_source,
        &host_source_metadata,
        &staged_host,
        "host",
    )?;
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    stage_developer_executable(
        &mut host_source,
        &host_source_metadata,
        &staged_host,
        "host",
    )?;
    #[cfg(target_os = "linux")]
    stage_developer_executable(
        &mut launcher_source,
        &launcher_source_metadata,
        &root.join("keld-role-launcher"),
        "launcher",
    )?;

    stage_project_file(&root, &entry, &mut entry_source, "entry")?;
    if let (Some(renderer), Some(source)) = (&renderer, renderer_source.as_mut()) {
        stage_project_file(&root, renderer, source, "renderer")?;
    }
    if let Some(source) = transport_source.as_mut() {
        stage_project_file(&root, KIPC_TRANSPORT_REL, source, "kipc transport")?;
    }
    write_new_file(
        &root.join(PERMISSIONS_FILE),
        permissions_bytes,
        0o400,
        "permissions",
    )?;
    write_new_file(
        &root.join("keld.boot.json"),
        &compiled_boot,
        0o400,
        "boot descriptor",
    )?;

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        let mode = fs::metadata(&root)
            .map_err(|source| BootCompileError::new("stage mode", source.to_string()))?
            .permissions()
            .mode()
            & 0o7777;
        if mode != 0o700 {
            return Err(BootCompileError::new(
                "stage mode",
                format!("expected 0o700, found 0o{mode:o}"),
            ));
        }
    }
    #[cfg(windows)]
    {
        verify_windows_stage_acl(&root)?;
        let locked_digest = digest_file(&staged_host, "locked staged host")?;
        if source_digest != locked_digest {
            return Err(BootCompileError::new(
                "host copy integrity",
                "locked staged host digest differs from the already-open source bytes",
            ));
        }
    }
    #[cfg(windows)]
    let launch_guards = std::mem::take(&mut guard.launch_guards);
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    let cleanup_dir = guard.cleanup_dir.take().ok_or_else(|| {
        BootCompileError::new("stage handle", "missing retained directory handle")
    })?;
    guard.keep = true;
    Ok(DevBootStage {
        root,
        host: staged_host,
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        cleanup_dir,
        #[cfg(windows)]
        launch_guards,
    })
}

#[cfg(target_os = "linux")]
fn prepare_linux_dev_root(project_root: &Path, dev_root: &Path) -> Result<(), BootCompileError> {
    prepare_linux_dev_root_for_uid(project_root, dev_root, rustix::process::geteuid().as_raw())
}

#[cfg(target_os = "linux")]
fn prepare_linux_dev_root_for_uid(
    project_root: &Path,
    dev_root: &Path,
    expected_uid: u32,
) -> Result<(), BootCompileError> {
    use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, PermissionsExt as _};

    let project_metadata = fs::metadata(project_root)
        .map_err(|source| BootCompileError::new("project root", source.to_string()))?;
    if project_metadata.uid() != expected_uid {
        return Err(ProjectOwnershipError::foreign(project_root.to_owned()).into());
    }
    for directory in [project_root.join(".keld"), dev_root.to_owned()] {
        match fs::symlink_metadata(&directory) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink()
                    || !metadata.is_dir()
                    || metadata.uid() != expected_uid
                {
                    return Err(BootCompileError::new(
                        "dev root",
                        format!(
                            "{} must be a current-project-owner non-symlink directory",
                            directory.display()
                        ),
                    ));
                }
                fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))
                    .map_err(|source| BootCompileError::new("dev root", source.to_string()))?;
            }
            Err(source) if source.kind() == io::ErrorKind::NotFound => {
                let mut builder = fs::DirBuilder::new();
                builder.mode(0o700);
                builder
                    .create(&directory)
                    .map_err(|source| BootCompileError::new("dev root", source.to_string()))?;
            }
            Err(source) => return Err(BootCompileError::new("dev root", source.to_string())),
        }
        let metadata = fs::symlink_metadata(&directory)
            .map_err(|source| BootCompileError::new("dev root", source.to_string()))?;
        let mode = metadata.permissions().mode() & 0o7777;
        if !metadata.is_dir() || metadata.uid() != expected_uid || mode != 0o700 {
            return Err(BootCompileError::new(
                "dev root",
                format!(
                    "{} failed owner-private readback; uid={} expected_uid={expected_uid} mode=0o{mode:o}",
                    directory.display(),
                    metadata.uid()
                ),
            ));
        }
    }
    Ok(())
}

#[cfg(windows)]
fn prepare_windows_launch_parents(
    project_root: &Path,
    dev_root: &Path,
) -> Result<Vec<File>, BootCompileError> {
    let keld_root = dev_root.parent().ok_or_else(|| {
        BootCompileError::new("launch namespace", "the dev root has no .keld parent")
    })?;
    let mut guards = vec![open_windows_launch_guard(project_root)?];
    for path in [keld_root, dev_root] {
        match create_windows_stage_root(path) {
            Ok(()) => {}
            Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {}
            Err(source) => {
                return Err(BootCompileError::new(
                    "launch namespace",
                    source.to_string(),
                ));
            }
        }
        let guard = open_windows_launch_guard(path)?;
        verify_windows_stage_acl(path)?;
        guards.push(guard);
    }
    Ok(guards)
}

#[cfg(windows)]
fn open_windows_launch_guard(path: &Path) -> Result<File, BootCompileError> {
    use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};

    let guard = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|source| BootCompileError::new("launch namespace", source.to_string()))?;
    let metadata = guard
        .metadata()
        .map_err(|source| BootCompileError::new("launch namespace", source.to_string()))?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(BootCompileError::new(
            "launch namespace",
            format!("{} is not a real directory", path.display()),
        ));
    }
    Ok(guard)
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn create_launch_root(dev_root: &Path) -> Result<PathBuf, BootCompileError> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    use std::os::unix::fs::DirBuilderExt;

    for _ in 0..8 {
        let mut nonce = [0_u8; 16];
        getrandom::fill(&mut nonce)
            .map_err(|source| BootCompileError::new("launch nonce", source.to_string()))?;
        let mut name = String::with_capacity(32);
        for byte in nonce {
            name.push(char::from(LOWER_HEX[usize::from(byte >> 4)]));
            name.push(char::from(LOWER_HEX[usize::from(byte & 0x0f)]));
        }
        let root = dev_root.join(name);
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        let created = fs::DirBuilder::new().mode(0o700).create(&root);
        #[cfg(windows)]
        let created = create_windows_stage_root(&root);
        match created {
            Ok(()) => return Ok(root),
            Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {}
            Err(source) => {
                return Err(BootCompileError::new(
                    "launch directory",
                    source.to_string(),
                ));
            }
        }
    }
    Err(BootCompileError::new(
        "launch nonce",
        "eight random launch-directory collisions",
    ))
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn validate_relative(kind: &'static str, value: &str) -> Result<(), BootCompileError> {
    if value.is_empty()
        || value.contains('\\')
        || value.contains(':')
        || value
            .split('/')
            .any(|part| part.is_empty() || matches!(part, "." | ".."))
        || Path::new(value)
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(BootCompileError::new(
            kind,
            "path is not portable and project-relative",
        ));
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn open_developer_executable(
    path: &Path,
    kind: &'static str,
) -> Result<(PathBuf, File, fs::Metadata), BootCompileError> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    use std::os::unix::fs::PermissionsExt as _;

    let path = path
        .canonicalize()
        .map_err(|source| BootCompileError::new(kind, source.to_string()))?;
    let file =
        File::open(&path).map_err(|source| BootCompileError::new(kind, source.to_string()))?;
    let metadata = file
        .metadata()
        .map_err(|source| BootCompileError::new(kind, source.to_string()))?;
    if !metadata.is_file() {
        return Err(BootCompileError::new(kind, "source must be a regular file"));
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    if metadata.permissions().mode() & 0o100 == 0 {
        return Err(BootCompileError::new(
            kind,
            "source must be owner-executable",
        ));
    }
    Ok((path, file, metadata))
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn stage_developer_executable(
    source: &mut File,
    source_metadata: &fs::Metadata,
    destination: &Path,
    kind: &'static str,
) -> Result<[u8; 32], BootCompileError> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    #[cfg(windows)]
    let _ = source_metadata;

    let source_digest = copy_executable(source, destination)?;
    let staged_digest = digest_file(destination, "staged executable")?;
    if source_digest != staged_digest {
        return Err(BootCompileError::new(
            "executable copy integrity",
            format!("staged {kind} digest differs from the already-open source bytes"),
        ));
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        let staged_metadata = fs::metadata(destination)
            .map_err(|source| BootCompileError::new("staged executable", source.to_string()))?;
        if (source_metadata.dev(), source_metadata.ino())
            == (staged_metadata.dev(), staged_metadata.ino())
        {
            return Err(BootCompileError::new(
                "executable copy integrity",
                format!("staged {kind} reuses the source inode"),
            ));
        }
        let read_execute_mode = (source_metadata.permissions().mode() & 0o555) | 0o100;
        fs::set_permissions(destination, fs::Permissions::from_mode(read_execute_mode)).map_err(
            |source| BootCompileError::new("staged executable permissions", source.to_string()),
        )?;
    }
    Ok(source_digest)
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn copy_executable(source: &mut File, destination: &Path) -> Result<[u8; 32], BootCompileError> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    use std::os::unix::fs::OpenOptionsExt;

    source
        .seek(SeekFrom::Start(0))
        .map_err(|error| BootCompileError::new("developer executable", error.to_string()))?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    options.mode(0o700);
    let mut destination = options
        .open(destination)
        .map_err(|error| BootCompileError::new("staged executable", error.to_string()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 16 * 1024];
    loop {
        let read = source
            .read(&mut buffer)
            .map_err(|error| BootCompileError::new("developer executable", error.to_string()))?;
        if read == 0 {
            break;
        }
        destination
            .write_all(&buffer[..read])
            .map_err(|error| BootCompileError::new("staged executable", error.to_string()))?;
        hasher.update(&buffer[..read]);
    }
    destination
        .sync_all()
        .map_err(|error| BootCompileError::new("staged executable", error.to_string()))?;
    Ok(hasher.finalize().into())
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn digest_file(path: &Path, kind: &'static str) -> Result<[u8; 32], BootCompileError> {
    let mut file =
        File::open(path).map_err(|error| BootCompileError::new(kind, error.to_string()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 16 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| BootCompileError::new(kind, error.to_string()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().into())
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn stage_project_file(
    root: &Path,
    relative: &str,
    source: &mut File,
    kind: &'static str,
) -> Result<(), BootCompileError> {
    let destination = root.join(relative);
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| BootCompileError::new(kind, error.to_string()))?;
    }
    source
        .seek(SeekFrom::Start(0))
        .map_err(|error| BootCompileError::new(kind, error.to_string()))?;
    let mut bytes = Vec::new();
    source
        .read_to_end(&mut bytes)
        .map_err(|error| BootCompileError::new(kind, error.to_string()))?;
    write_new_file(&destination, &bytes, 0o400, kind)
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn write_new_file(
    path: &Path,
    bytes: &[u8],
    mode: u32,
    kind: &'static str,
) -> Result<(), BootCompileError> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    use std::os::unix::fs::OpenOptionsExt;

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    options.mode(mode);
    #[cfg(windows)]
    let _ = mode;
    let mut file = options
        .open(path)
        .map_err(|error| BootCompileError::new(kind, error.to_string()))?;
    file.write_all(bytes)
        .map_err(|error| BootCompileError::new(kind, error.to_string()))?;
    file.sync_all()
        .map_err(|error| BootCompileError::new(kind, error.to_string()))
}

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "reviewed Windows-only atomic creation boundary; see SAFETY proof at CreateDirectoryW"
)]
fn create_windows_stage_root(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt as _;

    let descriptor = keld_guard::windows_owner_private_directory_security()?;
    let mut path_wide = path.as_os_str().encode_wide().collect::<Vec<_>>();
    path_wide.push(0);
    let length =
        u32::try_from(std::mem::size_of::<SECURITY_ATTRIBUTES>()).map_err(io::Error::other)?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: length,
        lpSecurityDescriptor: descriptor.as_ptr().cast(),
        bInheritHandle: 0,
    };
    // SAFETY: `path_wide` is a live NUL-terminated UTF-16 buffer;
    // `attributes` is correctly sized and points to the live self-relative
    // descriptor owned by `descriptor`. Neither allocation moves or drops
    // until CreateDirectoryW returns, and handle inheritance is disabled.
    if unsafe { CreateDirectoryW(path_wide.as_ptr(), &raw const attributes) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if let Err(error) = keld_core::app_session::validate_windows_dev_stage_acl(path) {
        let _ = fs::remove_dir(path);
        return Err(io::Error::other(error));
    }
    Ok(())
}

#[cfg(all(test, windows))]
#[allow(
    unsafe_code,
    reason = "Test-only atomic creation of a new file in disposable scratch"
)]
pub(super) fn create_owned_windows_project_fixture(root: &Path) -> io::Result<()> {
    use std::os::windows::{ffi::OsStrExt as _, io::FromRawHandle as _};
    use windows_sys::Win32::Foundation::{GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL};

    // Default object ownership can differ from TokenUser. Set the existing
    // current-user policy when creating each new object; never repair an ACL.
    create_windows_stage_root(root)?;
    create_windows_stage_root(&root.join("src"))?;
    let descriptor = keld_guard::windows_owner_private_file_security()?;
    let mut path = root
        .join("keld.config.ts")
        .as_os_str()
        .encode_wide()
        .collect::<Vec<_>>();
    path.push(0);
    let attributes = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(std::mem::size_of::<SECURITY_ATTRIBUTES>())
            .map_err(io::Error::other)?,
        lpSecurityDescriptor: descriptor.as_ptr().cast(),
        bInheritHandle: 0,
    };
    // SAFETY: The NUL-terminated path, attributes and self-relative descriptor
    // are live throughout the call. CREATE_NEW refuses a pre-existing path and
    // the caller's TempDir owns the newly created app hierarchy.
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_WRITE,
            0,
            &raw const attributes,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: A successful CreateFileW returns a new owned handle. Transfer
    // it exactly once to File, which closes it before the fixture is observed.
    let mut config = unsafe { File::from_raw_handle(handle) };
    config.write_all(b"export default {}\n")
}

#[cfg(windows)]
fn verify_windows_stage_acl(path: &Path) -> Result<(), BootCompileError> {
    keld_core::app_session::validate_windows_dev_stage_acl(path)
        .map_err(|source| BootCompileError::new("stage DACL readback", source.to_string()))
}

#[cfg(test)]
#[allow(clippy::panic, reason = "rendered diagnostics are assertion oracles")]
mod error_tests {
    use super::*;

    #[test]
    fn staging_remediation_covers_project_and_installation_inputs() {
        for (phase, expected_fix) in [
            ("project config", "project"),
            ("developer launcher", "installation"),
        ] {
            let rendered = BootCompileError::new(phase, "fixture failure").to_string();

            assert_eq!(rendered.matches("KELD-CLI-047").count(), 1, "{rendered}");
            assert!(rendered.contains(phase), "{rendered}");
            assert!(rendered.contains(expected_fix), "{rendered}");
            assert!(
                rendered.contains("fresh owner-private dev stage"),
                "{rendered}"
            );
        }
    }
}

#[cfg(all(test, unix))]
#[allow(
    clippy::expect_used,
    clippy::panic,
    reason = "unit-test fixture failures are assertion oracles"
)]
mod tests {
    #[test]
    fn explicit_profile_staging_never_discards_the_project_request() {
        for profile in ["strict", "legacy"] {
            let (_temp, project, host) = fixture();
            let source = format!(r#"{{"profile":"{profile}"}}"#);
            std::fs::write(project.join(super::PERMISSIONS_FILE), source.as_bytes())
                .expect("explicit source policy");
            let staged = super::stage_dev_boot(&project, &host);
            #[cfg(target_os = "macos")]
            {
                let stage = staged.expect("qualified renderer/profile producer");
                let descriptor: serde_json::Value = serde_json::from_slice(
                    &std::fs::read(stage.root().join("keld.boot.json")).expect("descriptor"),
                )
                .expect("compiled JSON");
                assert_eq!(
                    descriptor["schema"], 3,
                    "explicit profile must not be ignored by an old host"
                );
                assert_eq!(
                    std::fs::read(stage.root().join(super::PERMISSIONS_FILE))
                        .expect("captured policy"),
                    source.as_bytes()
                );
            }
            #[cfg(not(target_os = "macos"))]
            {
                let error = staged.expect_err("unsupported explicit-profile producer must refuse");
                assert!(error.to_string().contains("profile"), "{error}");
            }
        }
    }

    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    use sha2::{Digest, Sha256};

    use super::*;

    pub(super) fn fixture() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let temp = tempfile::tempdir().expect("temp root");
        let project = temp.path().join("project");
        fs::create_dir_all(project.join("src")).expect("project src");
        fs::write(
            project.join("keld.config.ts"),
            "export default {\n  name: \"Stage Fixture\",\n  entry: \"src/main.ts\",\n  renderer: \"index.html\",\n} as const;\n",
        )
        .expect("config");
        fs::write(project.join("src/main.ts"), "console.log('fixture');\n").expect("entry");
        fs::write(project.join("index.html"), "<p id=exact>fixture</p>\n").expect("renderer");
        let host = temp.path().join("developer-keld-host");
        fs::write(&host, b"developer-host-bytes").expect("host");
        fs::set_permissions(&host, fs::Permissions::from_mode(0o700)).expect("host mode");
        #[cfg(target_os = "linux")]
        {
            let launcher = temp.path().join("keld-role-launcher");
            fs::write(&launcher, b"developer-launcher-bytes").expect("launcher");
            fs::set_permissions(&launcher, fs::Permissions::from_mode(0o700))
                .expect("launcher mode");
        }
        (temp, project, host)
    }

    #[test]
    fn retained_project_sources_stage_the_admitted_objects_after_path_replacement() {
        let (temp, project, _source_host) = fixture();
        fs::write(
            project.join(KIPC_TRANSPORT_REL),
            b"export const selectedTransport = true;\n",
        )
        .expect("transport source");
        let canonical_project = project.canonicalize().expect("canonical project");
        let mut owner_check = ensure_current_principal_owns_open_file;
        let sources = ProjectSourceRoot::open_with_owner_check(canonical_project, &mut owner_check)
            .expect("retained project root");
        let mut config = sources
            .open_required("keld.config.ts", "project config", &mut owner_check)
            .expect("retained config");
        let mut entry = sources
            .open_required("src/main.ts", "entry", &mut owner_check)
            .expect("retained entry");
        let mut renderer = sources
            .open_required("index.html", "renderer", &mut owner_check)
            .expect("retained renderer");
        let mut transport = sources
            .open_optional(KIPC_TRANSPORT_REL, "kipc transport", &mut owner_check)
            .expect("transport selection")
            .expect("present transport");

        for (selected, retired, replacement) in [
            (
                project.join("keld.config.ts"),
                project.join("retired-config.ts"),
                b"export default { entry: \"replacement.ts\" };\n".as_slice(),
            ),
            (
                project.join("src/main.ts"),
                project.join("src/retired-main.ts"),
                b"console.log('replacement entry');\n".as_slice(),
            ),
            (
                project.join("index.html"),
                project.join("retired-index.html"),
                b"<p>replacement renderer</p>\n".as_slice(),
            ),
            (
                project.join(KIPC_TRANSPORT_REL),
                project.join("src/retired-kipc-transport.ts"),
                b"export const replacementTransport = true;\n".as_slice(),
            ),
        ] {
            fs::rename(&selected, retired).expect("retire admitted pathname");
            fs::write(selected, replacement).expect("write pathname replacement");
        }

        let mut selected_config = String::new();
        config
            .read_to_string(&mut selected_config)
            .expect("read retained config");
        assert!(
            selected_config.contains("Stage Fixture"),
            "{selected_config}"
        );
        assert!(
            !selected_config.contains("replacement.ts"),
            "{selected_config}"
        );

        let stage = temp.path().join("retained-source-stage");
        fs::create_dir(&stage).expect("capture stage");
        stage_project_file(&stage, "src/main.ts", &mut entry, "entry").expect("stage entry");
        stage_project_file(&stage, "index.html", &mut renderer, "renderer")
            .expect("stage renderer");
        stage_project_file(&stage, KIPC_TRANSPORT_REL, &mut transport, "kipc transport")
            .expect("stage transport");
        assert_eq!(
            fs::read(stage.join("src/main.ts")).expect("staged entry"),
            b"console.log('fixture');\n"
        );
        assert_eq!(
            fs::read(stage.join("index.html")).expect("staged renderer"),
            b"<p id=exact>fixture</p>\n"
        );
        assert_eq!(
            fs::read(stage.join(KIPC_TRANSPORT_REL)).expect("staged transport"),
            b"export const selectedTransport = true;\n"
        );
    }

    #[test]
    fn project_source_open_refuses_symlinked_parent_and_leaf() {
        let (temp, project, _source_host) = fixture();
        let outside = temp.path().join("outside-source");
        fs::create_dir(&outside).expect("outside directory");
        fs::write(outside.join("main.ts"), b"outside parent bytes\n").expect("outside entry");
        symlink(&outside, project.join("linked-parent")).expect("linked parent");
        symlink(outside.join("main.ts"), project.join("linked-entry.ts")).expect("linked leaf");
        let canonical_project = project.canonicalize().expect("canonical project");
        let mut owner_check = ensure_current_principal_owns_open_file;
        let sources = ProjectSourceRoot::open_with_owner_check(canonical_project, &mut owner_check)
            .expect("retained project root");

        for relative in ["linked-parent/main.ts", "linked-entry.ts"] {
            let error = sources
                .open_required(relative, "entry", &mut owner_check)
                .expect_err("no-follow selection must reject links");
            assert!(error.to_string().contains("KELD-CLI-047"), "{error}");
            assert!(error.to_string().contains("symbolic link"), "{error}");
        }
    }

    #[test]
    fn project_source_open_traverses_search_only_directories() {
        let (_temp, project, _source_host) = fixture();
        let source_dir = project.join("src");
        fs::set_permissions(&source_dir, fs::Permissions::from_mode(0o100))
            .expect("search-only source directory");
        let mut owner_check = ensure_current_principal_owns_open_file;
        let opened = ProjectSourceRoot::open_with_owner_check(
            project.canonicalize().expect("canonical project"),
            &mut owner_check,
        )
        .and_then(|sources| sources.open_required("src/main.ts", "entry", &mut owner_check));
        fs::set_permissions(&source_dir, fs::Permissions::from_mode(0o700))
            .expect("restore fixture directory");

        let mut bytes = Vec::new();
        opened
            .expect("search permission is enough to reach a known file")
            .read_to_end(&mut bytes)
            .expect("read entry");
        assert_eq!(bytes, b"console.log('fixture');\n");
    }

    #[test]
    fn stage_is_random_owner_private_new_inode_and_byte_consistent() {
        let (_temp, project, source_host) = fixture();
        let staged = stage_dev_boot(&project, &source_host).expect("stage boot fixture");
        let nonce = staged.root().file_name().expect("nonce").to_string_lossy();
        assert_eq!(nonce.len(), 32);
        assert!(
            nonce
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        );
        assert_eq!(
            fs::metadata(staged.root())
                .expect("root metadata")
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        #[cfg(target_os = "linux")]
        for directory in [project.join(".keld"), project.join(".keld/dev")] {
            assert_eq!(
                fs::metadata(directory)
                    .expect("private Linux stage parent")
                    .permissions()
                    .mode()
                    & 0o7777,
                0o700
            );
        }
        assert_eq!(
            fs::read(staged.root().join("keld.permissions.jsonc")).expect("permissions"),
            b"{}\n"
        );
        assert_eq!(
            fs::read(staged.root().join("src/main.ts")).expect("entry"),
            b"console.log('fixture');\n"
        );
        assert_eq!(
            fs::read(staged.root().join("index.html")).expect("renderer"),
            b"<p id=exact>fixture</p>\n"
        );
        assert!(
            !staged.root().join("src/kipc-transport.ts").exists(),
            "absent kipc sidecar must not be invented"
        );

        let source_metadata = fs::metadata(&source_host).expect("source metadata");
        let staged_metadata = fs::metadata(staged.host()).expect("staged metadata");
        assert_ne!(
            (source_metadata.dev(), source_metadata.ino()),
            (staged_metadata.dev(), staged_metadata.ino()),
            "hard links are forbidden"
        );
        assert_eq!(
            fs::read(&source_host).expect("source"),
            fs::read(staged.host()).expect("staged")
        );
        assert_ne!(staged_metadata.permissions().mode() & 0o100, 0);
        assert_eq!(staged_metadata.permissions().mode() & 0o222, 0);
        #[cfg(target_os = "linux")]
        {
            let source_launcher = source_host
                .parent()
                .expect("source parent")
                .join("keld-role-launcher");
            let staged_launcher = staged.root().join("keld-role-launcher");
            assert_eq!(
                fs::read(&staged_launcher).expect("staged launcher"),
                b"developer-launcher-bytes"
            );
            let source_metadata = fs::metadata(source_launcher).expect("source launcher metadata");
            let staged_metadata = fs::metadata(staged_launcher).expect("staged launcher metadata");
            assert_ne!(
                (source_metadata.dev(), source_metadata.ino()),
                (staged_metadata.dev(), staged_metadata.ino())
            );
            assert_ne!(staged_metadata.permissions().mode() & 0o100, 0);
            assert_eq!(staged_metadata.permissions().mode() & 0o222, 0);
        }
    }

    #[test]
    fn a_dev_stage_carries_only_the_config_version() {
        let (_temp, project, source_host) = fixture();
        fs::write(project.join("package.json"), r#"{"version":"9.9.9"}"#).expect("decoy");
        for (config, expected) in [
            (r#"version: "1.2.3", "#, serde_json::json!("1.2.3")),
            ("", serde_json::Value::Null),
        ] {
            fs::write(
                project.join("keld.config.ts"),
                format!(
                    r#"export default {{ {config}name: "App", entry: "src/main.ts", renderer: "index.html" }} as const;"#
                ),
            )
            .expect("config");
            let staged = stage_dev_boot(&project, &source_host).expect("stage");
            let descriptor: serde_json::Value = serde_json::from_slice(
                &fs::read(staged.root().join("keld.boot.json")).expect("boot descriptor"),
            )
            .expect("parse descriptor");
            assert_eq!(descriptor["version"], expected);
        }
    }

    #[test]
    fn renderer_declared_stage_preserves_schema_one_descriptor_bytes() {
        let (_temp, project, source_host) = fixture();
        let staged = stage_dev_boot(&project, &source_host).expect("stage renderer boot");
        let descriptor: serde_json::Value = serde_json::from_slice(
            &fs::read(staged.root().join("keld.boot.json")).expect("boot descriptor"),
        )
        .expect("parse descriptor");
        assert_eq!(descriptor["schema"], 1);
        assert_eq!(descriptor["name"], "Stage Fixture");
        assert_eq!(descriptor["entry"], "src/main.ts");
        assert_eq!(descriptor["renderer"], "index.html");
        assert!(
            descriptor.get("auth").is_none(),
            "empty auth preserves legacy shape"
        );
        assert_eq!(descriptor["permissions"]["file"], "keld.permissions.jsonc");
        let digest = crate::template::hex(&Sha256::digest(b"{}\n"));
        assert_eq!(
            descriptor["permissions"]["content_sha256"],
            format!("sha256:{digest}")
        );
        // Contract regression: the shipping renderer-declared descriptor is
        // byte-identical, including the existing JSON map key order.
        let expected = serde_json::to_vec(&serde_json::json!({
            "schema": 1,
            "name": "Stage Fixture",
            "entry": "src/main.ts",
            "renderer": "index.html",
            "permissions": {
                "file": "keld.permissions.jsonc",
                "content_sha256": format!("sha256:{digest}"),
            }
        }))
        .expect("expected schema-one bytes");
        assert_eq!(
            fs::read(staged.root().join("keld.boot.json")).expect("schema-one bytes"),
            expected,
            "a facade-only change must preserve the existing schema-one bytes"
        );
    }

    #[test]
    fn stage_dev_boot_roundtrips_auth_into_schema_one_descriptor() {
        let (_temp, project, source_host) = fixture();
        fs::write(
            project.join("keld.config.ts"),
            r#"export default {
  name: "Stage Fixture",
  entry: "src/main.ts",
  renderer: "index.html",
  auth: { "entra-common": { clientId: "public-client", fixedRedirect: "http://localhost:53161/callback" } },
} as const;
"#,
        )
        .expect("auth config");
        let staged = stage_dev_boot(&project, &source_host).expect("stage auth config");
        let descriptor: serde_json::Value = serde_json::from_slice(
            &fs::read(staged.root().join("keld.boot.json")).expect("boot descriptor"),
        )
        .expect("parse descriptor");
        let expected_auth: serde_json::Value = serde_json::from_str(
            r#"{"entra-common":{"clientId":"public-client","fixedRedirect":"http://localhost:53161/callback"}}"#,
        )
        .expect("independent auth JSON literal");
        assert_eq!(descriptor["schema"], 1);
        assert_eq!(descriptor.get("auth"), Some(&expected_auth));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn explicit_facade_profile_stage_selects_schema_four_without_renderer() {
        for profile in ["legacy", "strict"] {
            let (_temp, project, source_host) = fixture();
            fs::write(
                project.join("keld.config.ts"),
                "export default { name: 'Stage Fixture', entry: 'src/main.ts', initialWindow: 'none' } as const;",
            )
            .expect("facade config");
            fs::remove_file(project.join("index.html")).expect("no renderer source");
            let permissions = format!("{{\"profile\":\"{profile}\"}}\n");
            fs::write(project.join(PERMISSIONS_FILE), &permissions).expect("explicit profile");
            let stage = stage_dev_boot(&project, &source_host).expect("stage explicit facade");
            let descriptor: serde_json::Value = serde_json::from_slice(
                &fs::read(stage.root().join("keld.boot.json")).expect("descriptor bytes"),
            )
            .expect("descriptor JSON");
            assert_eq!(
                descriptor["schema"], 4,
                "profile must not silently downgrade"
            );
            assert_eq!(descriptor.as_object().expect("closed object").len(), 4);
            assert!(descriptor.get("renderer").is_none());
            assert!(descriptor.get("auth").is_none());
            assert!(!stage.root().join("index.html").exists());
            assert_eq!(
                fs::read(stage.root().join(PERMISSIONS_FILE)).expect("same staged bytes"),
                permissions.as_bytes()
            );
            assert_eq!(
                descriptor["permissions"]["content_sha256"],
                format!(
                    "sha256:{}",
                    crate::template::hex(&Sha256::digest(permissions.as_bytes()))
                )
            );
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn facade_stage_has_closed_schema_two_and_no_renderer_file() {
        let (_temp, project, source_host) = fixture();
        fs::write(
            project.join("keld.config.ts"),
            "export default {\n  name: \"Stage Fixture\",\n  entry: \"src/main.ts\",\n  initialWindow: \"none\",\n} as const;\n",
        )
        .expect("facade config");
        fs::remove_file(project.join("index.html")).expect("no renderer source");
        let stage = stage_dev_boot(&project, &source_host).expect("stage facade descriptor");
        let descriptor: serde_json::Value = serde_json::from_slice(
            &fs::read(stage.root().join("keld.boot.json")).expect("descriptor bytes"),
        )
        .expect("descriptor JSON");
        assert_eq!(descriptor["schema"], 2);
        assert_eq!(descriptor["name"], "Stage Fixture");
        assert_eq!(descriptor["entry"], "src/main.ts");
        assert_eq!(descriptor["permissions"]["file"], "keld.permissions.jsonc");
        assert_eq!(descriptor.as_object().expect("closed object").len(), 4);
        assert!(descriptor.get("renderer").is_none());
        assert!(descriptor.get("auth").is_none());
        assert!(!stage.root().join("index.html").exists());
        assert_eq!(
            fs::read(stage.root().join("src/main.ts")).expect("real staged entry"),
            b"console.log('fixture');\n"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn parenthesized_facade_stage_still_emits_schema_two_without_renderer() {
        let (_temp, project, source_host) = fixture();
        fs::write(
            project.join("keld.config.ts"),
            "export default ({ name: 'Stage Fixture', entry: 'src/main.ts', initialWindow: 'none' }) as const;",
        )
        .expect("parenthesized facade config");
        fs::remove_file(project.join("index.html")).expect("no renderer source");
        let stage = stage_dev_boot(&project, &source_host).expect("facade stage");
        let descriptor: serde_json::Value = serde_json::from_slice(
            &fs::read(stage.root().join("keld.boot.json")).expect("boot descriptor"),
        )
        .expect("JSON descriptor");
        assert_eq!(descriptor["schema"], 2);
        assert!(descriptor.get("renderer").is_none());
        assert_eq!(descriptor.as_object().expect("object").len(), 4);
        assert!(!stage.root().join("index.html").exists());
    }

    #[test]
    fn facade_stage_refuses_conflicting_renderer_before_creating_stage() {
        let (_temp, project, source_host) = fixture();
        fs::write(
            project.join("keld.config.ts"),
            "export default { initialWindow: \"none\", renderer: \"index.html\" } as const;",
        )
        .expect("conflicting config");
        let error = stage_dev_boot(&project, &source_host)
            .expect_err("schema two with a renderer declaration must refuse");
        assert!(error.to_string().starts_with("KELD-CLI-047"), "{error}");
        assert!(error.to_string().contains("initialWindow"), "{error}");
        assert!(error.to_string().contains("renderer"), "{error}");
        assert!(!project.join(".keld/dev").exists());
    }

    #[test]
    fn ambiguous_facade_root_refuses_before_staging_on_every_platform() {
        let (_temp, project, source_host) = fixture();
        for source in [
            "export default { ['initial' + 'Window']: 'none' } as const;",
            "export default { ...{ initialWindow: 'none' } } as const;",
            "export default { initialWindow: 'none', ...{ renderer: 'index.html' } } as const;",
            "export default { initialWindow: 'none', [dynamicKey]: 'renderer' } as const;",
        ] {
            fs::write(project.join("keld.config.ts"), source).expect("ambiguous config");
            let error = stage_dev_boot(&project, &source_host)
                .expect_err("ambiguous root must refuse before staging");
            assert!(error.to_string().starts_with("KELD-CLI-047"), "{error}");
            assert!(error.to_string().contains("initialWindow"), "{error}");
            assert!(!project.join(".keld/dev").exists(), "{source}");
        }
    }

    #[test]
    fn hidden_reserved_root_keys_fail_before_stage_allocation() {
        let (_temp, project, source_host) = fixture();
        for source in [
            "export default { initialWindow: 'none', async renderer() {} } as const;",
            "export default { initialWindow: 'none', *auth() {} } as const;",
            r"export default { initialWindow: 'none', 'ren\x64erer': 'index.html' } as const;",
            r"export default { initia\u006cWindow: 'none' } as const;",
        ] {
            fs::write(project.join("keld.config.ts"), source).expect("config");
            let error = stage_dev_boot(&project, &source_host)
                .expect_err("ambiguous root requires refusal before staging");
            assert!(error.to_string().starts_with("KELD-CLI-047"), "{error}");
            assert!(!project.join(".keld/dev").exists(), "{source}");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unsupported_facade_target_refuses_before_stage_allocation() {
        let (_temp, project, source_host) = fixture();
        fs::write(
            project.join("keld.config.ts"),
            "export default { initialWindow: 'none' } as const;",
        )
        .expect("facade config");
        let error = stage_dev_boot(&project, &source_host)
            .expect_err("Linux facade runtime is not implemented");
        assert!(error.to_string().starts_with("KELD-CLI-047"), "{error}");
        assert!(error.to_string().contains("macOS"), "{error}");
        assert!(!project.join(".keld/dev").exists());
    }

    #[test]
    fn stage_dev_boot_carries_missing_client_without_pre_allow_refusal() {
        let (_temp, project, source_host) = fixture();
        fs::write(
            project.join("keld.config.ts"),
            r#"export default {
  name: "Stage Fixture",
  entry: "src/main.ts",
  renderer: "index.html",
  auth: { "entra-common": {} },
} as const;
"#,
        )
        .expect("incomplete auth config");
        let staged = stage_dev_boot(&project, &source_host)
            .expect("missing clientId is carried, not rejected by the producer");
        let descriptor: serde_json::Value = serde_json::from_slice(
            &fs::read(staged.root().join("keld.boot.json")).expect("boot descriptor"),
        )
        .expect("parse descriptor");
        let expected_auth: serde_json::Value = serde_json::from_str(r#"{"entra-common":{}}"#)
            .expect("independent missing-client JSON literal");
        assert_eq!(descriptor["schema"], 1);
        assert_eq!(descriptor.get("auth"), Some(&expected_auth));
    }

    #[test]
    fn stage_copies_runtime_transport_but_not_source_time_echo_types() {
        let (_temp, project, source_host) = fixture();
        let bytes = b"export const KEL136 = 1;\n";
        fs::write(project.join("src/kipc-transport.ts"), bytes).expect("sidecar");
        fs::write(
            project.join("src/echo.generated.ts"),
            b"export interface EchoRequest {}\n",
        )
        .expect("source-time generated types");
        let staged = stage_dev_boot(&project, &source_host).expect("stage with sidecar");
        assert_eq!(
            fs::read(staged.root().join("src/kipc-transport.ts")).expect("staged sidecar"),
            bytes
        );
        assert!(
            !staged.root().join("src/echo.generated.ts").exists(),
            "type-only generated declarations must not expand the private runtime stage"
        );
    }

    #[test]
    fn staging_twice_uses_distinct_launch_roots() {
        let (_temp, project, source_host) = fixture();
        let first = stage_dev_boot(&project, &source_host).expect("first");
        let second = stage_dev_boot(&project, &source_host).expect("second");
        assert_ne!(first.root(), second.root());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_project_policy_does_not_change_historical_staged_policy() {
        let (_temp, project, source_host) = fixture();
        let project_policy = br#"{"app":{"fs":{"read":["/tmp/keld-policy/**"]}}}"#;
        fs::write(project.join(PERMISSIONS_FILE), project_policy)
            .expect("valid unselected Linux project policy");
        let stage = stage_dev_boot(&project, &source_host).expect("unchanged Linux stage");
        assert_eq!(
            fs::read(stage.root().join(PERMISSIONS_FILE)).expect("fixed Linux policy"),
            b"{}\n"
        );
        assert_ne!(project_policy.as_slice(), b"{}\n");
    }

    #[test]
    fn stage_dev_boot_refuses_a_foreign_owned_project_root() {
        let (_temp, project, source_host) = fixture();
        let error = stage_dev_boot_platform_with_owner_check(&project, &source_host, |_, _| {
            Err(ProjectOwnershipError::foreign(project.clone()))
        })
        .expect_err("foreign-owned project input must fail before staging");

        assert!(error.to_string().contains("KELD-CLI-049"), "{error}");
        assert!(
            !project.join(".keld").exists(),
            "ownership refusal must precede every staging side effect"
        );
    }

    #[test]
    fn stage_dev_boot_refuses_a_foreign_owned_entry_before_staging() {
        let (_temp, project, source_host) = fixture();
        let entry = project
            .join("src/main.ts")
            .canonicalize()
            .expect("canonical entry fixture");
        let error =
            stage_dev_boot_platform_with_owner_check(&project, &source_host, |candidate, file| {
                if candidate == entry {
                    assert!(
                        file.metadata().expect("opened entry metadata").is_file(),
                        "owner admission receives the exact opened leaf"
                    );
                    Err(ProjectOwnershipError::foreign(candidate.to_owned()))
                } else {
                    Ok(())
                }
            })
            .expect_err("foreign-owned executable project bytes must not be staged");

        assert!(error.to_string().contains("KELD-CLI-049"), "{error}");
        assert!(error.to_string().contains("src/main.ts"), "{error}");
        assert!(
            !project.join(".keld").exists(),
            "entry ownership refusal must precede every staging side effect"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn missing_role_launcher_fails_before_creating_a_stage() {
        let (_temp, project, source_host) = fixture();
        fs::remove_file(
            source_host
                .parent()
                .expect("source parent")
                .join("keld-role-launcher"),
        )
        .expect("remove launcher negative control");
        let error = stage_dev_boot(&project, &source_host)
            .expect_err("Linux stage without the strict launcher must fail");
        assert!(error.to_string().contains("developer launcher"), "{error}");
        assert!(!project.join(".keld/dev").exists());
    }

    #[cfg(unix)]
    #[test]
    fn an_import_source_of_another_user_above_the_project_is_refused() {
        let (temp, project, _source_host) = fixture();
        let project = project.canonicalize().expect("canonical project");
        let actual_uid = fs::metadata(&project).expect("project metadata").uid();
        let foreign_uid = actual_uid.checked_add(1).unwrap_or_else(|| actual_uid - 1);
        refuse_foreign_import_sources(&project, foreign_uid)
            .expect("no import source above the project");

        let shared = temp.path().canonicalize().expect("shared folder");
        for name in [
            "node_modules",
            "package.json",
            "tsconfig.json",
            "jsconfig.json",
        ] {
            let path = shared.join(name);
            fs::write(&path, "{}").expect("import source above the project");
            refuse_foreign_import_sources(&project, actual_uid).expect("same user");
            let error = refuse_foreign_import_sources(&project, foreign_uid)
                .expect_err("another user")
                .to_string();
            assert!(error.contains("KELD-CLI-049"), "{error}");
            assert!(error.contains(&path.display().to_string()), "{error}");
            fs::remove_file(&path).expect("next name");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn prepare_linux_dev_root_rejects_foreign_project_before_permissions_change() {
        let (_temp, project, _source_host) = fixture();
        fs::set_permissions(&project, fs::Permissions::from_mode(0o755))
            .expect("project fixture mode");
        let actual_uid = fs::metadata(&project).expect("project metadata").uid();
        let foreign_uid = actual_uid.checked_add(1).unwrap_or_else(|| actual_uid - 1);

        let error =
            prepare_linux_dev_root_for_uid(&project, &project.join(".keld/dev"), foreign_uid)
                .expect_err("project ownership must be anchored to the invoking euid");

        assert!(error.to_string().contains("KELD-CLI-049"), "{error}");
        assert_eq!(
            fs::metadata(&project)
                .expect("project metadata after refusal")
                .permissions()
                .mode()
                & 0o7777,
            0o755,
            "ownership mismatch must fail before any permission mutation"
        );
        assert!(!project.join(".keld").exists());
    }

    #[test]
    fn failed_stage_removes_partial_launch_directory() {
        let (_temp, project, source_host) = fixture();
        fs::write(project.join("keld.permissions.jsonc"), b"{}\n").expect("colliding entry source");
        fs::write(
            project.join("keld.config.ts"),
            "export default {\n  name: \"Stage Fixture\",\n  entry: \"keld.permissions.jsonc\",\n  renderer: \"index.html\",\n} as const;\n",
        )
        .expect("collision config");
        let error = stage_dev_boot(&project, &source_host)
            .expect_err("fixed permissions destination collision must fail");
        assert!(
            matches!(
                error,
                BootCompileError::Staging {
                    phase: "permissions",
                    ..
                }
            ),
            "collision must fail at the post-root permissions write: {error}"
        );
        let dev_root = project.join(".keld/dev");
        let children = fs::read_dir(&dev_root)
            .expect("collision must occur after the stage parent was created")
            .count();
        assert_eq!(
            children, 0,
            "post-root failure leaked a partial launch stage"
        );
    }
}

#[cfg(all(test, target_os = "macos"))]
#[allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test fixture failures are assertion oracles, as in the sibling unit-test module"
)]
mod permissions_tests;

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod retained_cleanup_tests {
    use super::DevBootStage;
    use std::fs;
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    #[test]
    fn cli_retained_stage_cleanup_does_not_follow_replaced_ancestor() {
        let temp = tempfile::tempdir().expect("private stage fixture");
        let relative = ".keld/dev/0123456789abcdef0123456789abcdef";
        let project = temp.path().join("project");
        let stage_root = project.join(relative);
        fs::create_dir_all(&stage_root).expect("original stage");
        fs::set_permissions(&stage_root, fs::Permissions::from_mode(0o700)).expect("private stage");
        fs::write(stage_root.join("original"), b"original").expect("original data");
        let directory = super::DevStageDir::open(&stage_root).expect("retain stage handle");
        let stage = DevBootStage {
            root: stage_root.clone(),
            host: stage_root.join("keld-host"),
            cleanup_dir: directory,
        };
        let original_identity = stage.stage_identity().expect("retained inode");

        let victim = temp.path().join("victim");
        let victim_root = victim.join(relative);
        fs::create_dir_all(&victim_root).expect("replacement stage");
        fs::write(victim_root.join("keep"), b"victim").expect("victim data");
        let moved = temp.path().join("moved");
        fs::rename(&project, &moved).expect("move original ancestor");
        symlink(&victim, &project).expect("redirect old pathname");

        assert_eq!(
            stage.stage_identity().expect("retained inode after rename"),
            original_identity
        );
        stage.cleanup().expect("remove only original stage");
        assert!(!moved.join(relative).exists(), "original stage was removed");
        assert_eq!(
            fs::read(victim_root.join("keep")).expect("victim survives"),
            b"victim"
        );
    }
}
