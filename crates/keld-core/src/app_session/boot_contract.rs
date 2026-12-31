//! Exact strict versioned application boot descriptors and portable input admission.
//! Host resource acquisition, package verification, and session lifecycle stay parent-owned.

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Deserializer};

use super::{AuthConfiguration, DIGEST_PREFIX, HostAppError, MAX_BOOT_BYTES, PERMISSIONS_FILE};

#[cfg(any(target_os = "macos", windows))]
mod installed_graph;
#[cfg(any(target_os = "macos", windows))]
use installed_graph::SelectedGraphBoot;
#[cfg(target_os = "macos")]
pub(super) use installed_graph::parse_installed_boot_bytes;

#[cfg(any(target_os = "macos", target_os = "linux", windows, test))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BootDocument {
    schema: u8,
    name: String,
    entry: String,
    renderer: String,
    #[serde(deserialize_with = "deserialize_object")]
    permissions: PermissionsDocument,
    /// Optional schema-v1 operator auth carrier. This is deserialized only;
    /// Native remains the sole owner of profile filtering and semantic checks.
    #[serde(
        default,
        deserialize_with = "keld_native::auth::deserialize_auth_configuration"
    )]
    auth: AuthConfiguration,
}

#[cfg(any(target_os = "macos", target_os = "linux", windows, test))]
#[derive(Clone, Copy, Deserialize)]
struct SchemaProbe {
    schema: u8,
}

#[cfg(any(target_os = "macos", target_os = "linux", windows, test))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FacadeBootDocument {
    schema: u8,
    name: String,
    entry: String,
    #[serde(deserialize_with = "deserialize_object")]
    permissions: PermissionsDocument,
}

#[cfg(any(target_os = "macos", target_os = "linux", windows, test))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PermissionsDocument {
    file: String,
    content_sha256: String,
}

#[cfg(any(target_os = "macos", target_os = "linux", windows, test))]
pub(super) struct ParsedBoot {
    pub(super) schema: u8,
    pub(super) name: String,
    pub(super) entry: PathBuf,
    pub(super) initial: InitialWindow,
    pub(super) permissions_digest: [u8; 32],
    pub(super) auth_configuration: AuthConfiguration,
    #[cfg(target_os = "macos")]
    pub(super) installed_graph: Option<SelectedGraphBoot>,
    #[cfg(windows)]
    pub(super) development_graph: Option<SelectedGraphBoot>,
}

/// Selects the exact compiled contract from window ownership and the sole manifest declaration.
///
/// Schemas 1/3 are renderer-declared without/with an explicit profile; schemas
/// 2/4 are facade boots without/with one. The descriptor carries no second
/// profile value: verified permissions remain the sole authority.
#[must_use]
pub const fn boot_schema(facade: bool, profile: Option<keld_guard::DeclaredProfile>) -> u8 {
    match (facade, profile.is_some()) {
        (false, false) => 1,
        (true, false) => 2,
        (false, true) => 3,
        (true, true) => 4,
    }
}

// Require an object without a Value round-trip that would erase duplicate keys.
// The derived DTO remains the sole field/type parser at both closed boundaries.
fn deserialize_object<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct ObjectVisitor<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for ObjectVisitor<T> {
        type Value = T;
        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("a closed boot-contract JSON object")
        }
        fn visit_map<M: serde::de::MapAccess<'de>>(self, map: M) -> Result<T, M::Error> {
            T::deserialize(serde::de::value::MapAccessDeserializer::new(map))
        }
    }
    deserializer.deserialize_map(ObjectVisitor(std::marker::PhantomData))
}

#[cfg(any(target_os = "macos", target_os = "linux", windows, test))]
pub(super) enum InitialWindow {
    Renderer(PathBuf),
    None,
}

#[cfg(any(target_os = "macos", target_os = "linux", windows, test))]
pub(super) fn parse_boot_bytes(bytes: &[u8]) -> Result<ParsedBoot, HostAppError> {
    let (text, probe) = probe_boot_bytes(bytes)?;
    #[cfg(windows)]
    if probe.schema == 8 {
        return installed_graph::parse_selected_graph_shape(text, 8);
    }
    parse_development_shape(text, probe)
}

fn probe_boot_bytes(bytes: &[u8]) -> Result<(&str, SchemaProbe), HostAppError> {
    if bytes.len() > MAX_BOOT_BYTES {
        return Err(boot_error(
            "keld.boot.json exceeds the 64 KiB limit",
            "Regenerate a bounded boot descriptor of a supported exact schema.",
        ));
    }
    let text = std::str::from_utf8(bytes).map_err(|source| {
        boot_error(
            format!("keld.boot.json is not UTF-8: {source}"),
            "Write the descriptor as strict UTF-8 JSON.",
        )
    })?;
    // Probe the version with Serde, not a JSON Value map: even a duplicate
    // schema key must fail before selecting either closed descriptor shape.
    let mut decoder = serde_json::Deserializer::from_str(text);
    let probe: SchemaProbe = deserialize_object(&mut decoder).map_err(|source| {
        boot_error(
            format!("boot descriptor schema probe was rejected: {source}"),
            "Write one schema key and a strict versioned boot descriptor.",
        )
    })?;
    decoder.end().map_err(|source| {
        boot_error(
            format!("trailing boot descriptor input: {source}"),
            "Write exactly one closed JSON boot object.",
        )
    })?;
    Ok((text, probe))
}

fn parse_development_shape(text: &str, probe: SchemaProbe) -> Result<ParsedBoot, HostAppError> {
    let (name, entry, renderer, permissions, auth_configuration) = match probe.schema {
        1 | 3 => {
            let document: BootDocument = serde_json::from_str(text).map_err(|source| {
                boot_error(
                    format!("strict renderer-boot JSON was rejected: {source}"),
                    "Remove duplicate/unknown fields and regenerate the renderer boot schema 1 or 3.",
                )
            })?;
            debug_assert_eq!(document.schema, probe.schema);
            (
                document.name,
                document.entry,
                Some(document.renderer),
                document.permissions,
                document.auth,
            )
        }
        2 | 4 => {
            let document: FacadeBootDocument = serde_json::from_str(text).map_err(|source| {
                boot_error(
                    format!("strict facade-boot JSON was rejected: {source}"),
                    "Remove renderer, auth, profile, duplicate and unknown fields from the facade descriptor.",
                )
            })?;
            debug_assert_eq!(document.schema, probe.schema);
            (
                document.name,
                document.entry,
                None,
                document.permissions,
                AuthConfiguration::default(),
            )
        }
        version => {
            return Err(boot_error(
                format!("unsupported schema {version}"),
                "Regenerate the descriptor with supported schema 1, 2, 3 or 4.",
            ));
        }
    };
    if name.is_empty() {
        return Err(boot_error(
            "name must be a non-empty string",
            "Set the reviewed project name before compiling the boot descriptor.",
        ));
    }
    let entry = validate_relative_path("entry", &entry)?;
    let initial = match renderer {
        Some(renderer) => InitialWindow::Renderer(validate_relative_path("renderer", &renderer)?),
        None => InitialWindow::None,
    };
    if permissions.file != PERMISSIONS_FILE {
        return Err(boot_error(
            format!(
                "permissions.file must be the literal {PERMISSIONS_FILE}, found {}",
                permissions.file
            ),
            "Regenerate the descriptor with the fixed permissions filename.",
        ));
    }
    let permissions_digest = decode_digest(&permissions.content_sha256)?;
    Ok(ParsedBoot {
        schema: probe.schema,
        name,
        entry,
        initial,
        permissions_digest,
        auth_configuration,
        #[cfg(target_os = "macos")]
        installed_graph: None,
        #[cfg(windows)]
        development_graph: None,
    })
}

#[cfg(any(target_os = "macos", target_os = "linux", windows, test))]
pub(super) fn boot_error(detail: impl Into<String>, fix: &'static str) -> HostAppError {
    HostAppError::new("KELD-CORE-035", "boot descriptor validation", detail, fix)
}

#[cfg(any(target_os = "macos", target_os = "linux", windows, test))]
pub(super) fn target_error(kind: &'static str, detail: impl Into<String>) -> HostAppError {
    HostAppError::new(
        "KELD-CORE-036",
        "staged target validation",
        format!("{kind}: {}", detail.into()),
        "Regenerate the owner-private stage with readable regular files and no symlinks.",
    )
}

#[cfg(any(target_os = "macos", target_os = "linux", windows, test))]
pub(super) fn validate_relative_path(
    kind: &'static str,
    value: &str,
) -> Result<PathBuf, HostAppError> {
    if value.is_empty()
        || value.contains('\\')
        || value.contains(':')
        || value
            .split('/')
            .any(|part| part.is_empty() || matches!(part, "." | ".."))
    {
        return Err(target_error(
            kind,
            "path is not a portable project-relative path",
        ));
    }
    let path = Path::new(value);
    for component in path.components() {
        if !matches!(component, Component::Normal(_)) {
            return Err(target_error(
                kind,
                "path contains a root, prefix, dot, or dot-dot",
            ));
        }
    }
    Ok(path.to_path_buf())
}

#[cfg(any(target_os = "macos", target_os = "linux", windows, test))]
pub(super) fn decode_digest(value: &str) -> Result<[u8; 32], HostAppError> {
    let Some(hex) = value.strip_prefix(DIGEST_PREFIX) else {
        return Err(boot_error(
            "permissions.content_sha256 must start with sha256:",
            "Regenerate the exact lowercase SHA-256 descriptor value.",
        ));
    };
    if hex.len() != 64
        || !hex
            .as_bytes()
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
    {
        return Err(boot_error(
            "permissions.content_sha256 must contain 64 lowercase hexadecimal digits",
            "Regenerate the exact lowercase SHA-256 descriptor value.",
        ));
    }
    let mut digest = [0_u8; 32];
    for (index, chunk) in hex.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let text = std::str::from_utf8(chunk).map_err(|source| {
            boot_error(
                format!("digest encoding is invalid: {source}"),
                "Regenerate the exact lowercase SHA-256 descriptor value.",
            )
        })?;
        digest[index] = u8::from_str_radix(text, 16).map_err(|source| {
            boot_error(
                format!("digest encoding is invalid: {source}"),
                "Regenerate the exact lowercase SHA-256 descriptor value.",
            )
        })?;
    }
    Ok(digest)
}

#[cfg(all(test, windows))]
#[allow(
    clippy::expect_used,
    clippy::panic,
    reason = "Literal assertions are parser-contract oracles"
)]
mod development_graph_tests {
    use super::parse_boot_bytes;

    fn document() -> serde_json::Value {
        serde_json::json!({
            "schema": 8, "name": "Editor", "entry": "main/entry.mjs",
            "permissions": {"file":"keld.permissions.jsonc", "content_sha256":format!("sha256:{}", "11".repeat(32))},
            "graph": {"file":"keld.stage-graph.json", "content_sha256":format!("sha256:{}", "22".repeat(32))},
            "rendererSource": {"root":"client/assets", "entry":"nested/editor.html"},
            "preload": {"path":"runtime/preload.cjs", "content_sha256":format!("sha256:{}", "33".repeat(32))}
        })
    }

    #[test]
    fn boot8_is_closed_pending_data_without_installed_schema_or_authority() {
        let value = document();
        let parsed =
            parse_boot_bytes(value.to_string().as_bytes()).expect("closed development graph data");
        assert_eq!(parsed.schema, 8);
        let pending = parsed.development_graph.expect("pending graph data");
        assert_eq!(pending.graph_sha256, [0x22; 32]);
        assert_eq!(pending.source.entry().to_str(), Some("nested/editor.html"));
        for key in ["graph", "rendererSource", "preload", "permissions"] {
            let mut missing = document();
            missing.as_object_mut().expect("object").remove(key);
            assert!(
                parse_boot_bytes(missing.to_string().as_bytes()).is_err(),
                "{key}"
            );
        }
        for key in ["version", "auth", "profile", "renderer", "unknown"] {
            let mut extra = document();
            extra[key] = serde_json::json!(null);
            assert!(
                parse_boot_bytes(extra.to_string().as_bytes()).is_err(),
                "{key}"
            );
        }
        let mut malformed = document();
        malformed["rendererSource"]["extra"] = serde_json::json!(true);
        assert!(parse_boot_bytes(malformed.to_string().as_bytes()).is_err());
        let mut declared_version = document();
        declared_version["version"] = serde_json::json!("1.2.3");
        let versioned = parse_boot_bytes(declared_version.to_string().as_bytes())
            .expect("declared version stays in the same selected graph metadata");
        assert_eq!(
            versioned
                .development_graph
                .expect("same pending graph")
                .version
                .as_deref(),
            Some("1.2.3"),
        );
        let mut unsupported_instance = document();
        unsupported_instance["singleInstance"] = serde_json::json!({"id":"dev.example.editor"});
        assert!(parse_boot_bytes(unsupported_instance.to_string().as_bytes()).is_err());
        let mut unsupported_user_agent = document();
        unsupported_user_agent["applicationNameForUserAgent"] = serde_json::json!("Example/1");
        assert!(parse_boot_bytes(unsupported_user_agent.to_string().as_bytes()).is_err());
        let mut null_metadata = document();
        null_metadata["singleInstance"] = serde_json::json!(null);
        assert!(parse_boot_bytes(null_metadata.to_string().as_bytes()).is_err());
        let mut invalid_digest = document();
        invalid_digest["graph"]["content_sha256"] =
            serde_json::json!(format!("sha256:{}", "AA".repeat(32)));
        assert!(parse_boot_bytes(invalid_digest.to_string().as_bytes()).is_err());
        let mut installed = document();
        installed["schema"] = serde_json::json!(6);
        assert!(parse_boot_bytes(installed.to_string().as_bytes()).is_err());
        let duplicate = value
            .to_string()
            .replacen("\"schema\":8", "\"schema\":8,\"schema\":8", 1);
        assert!(parse_boot_bytes(duplicate.as_bytes()).is_err());
    }
}
