//! Closed, inert authoring data for the first native local macOS build.

use std::collections::BTreeMap;
#[cfg(any(target_os = "macos", windows, test))]
use std::path::PathBuf;

use keld_core::{LiteralConfigValue, literal_config_from_ts};

use super::BuildError;
#[cfg(target_os = "macos")]
use keld_pack::MacosAcceptedWarning;

/// Values captured once from the application's shared authoring source.
#[derive(Debug)]
pub(crate) struct AppConfig {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) entry: String,
    pub(crate) renderer: Option<String>,
    /// Optional closed source selection for one explicitly Legacy facade.
    #[cfg(any(target_os = "macos", windows))]
    pub(crate) renderer_source: Option<RendererSourceConfig>,
}

/// Application-selected paths, never a source or native permission grant.
#[cfg(any(target_os = "macos", windows))]
#[derive(Debug)]
pub(crate) struct RendererSourceConfig {
    pub(crate) root: String,
    pub(crate) entry: String,
}

/// Data-only expected provider and original preload identities.
/// A KELD-qualified original release still needs separate source receipts.
#[cfg(any(target_os = "macos", windows))]
#[derive(Debug)]
pub(crate) struct GraphSourceConfig {
    pub(crate) package_sha256: [u8; 32],
    pub(crate) lock_sha256: [u8; 32],
    /// Canonical GH499 order: electron, @keld/api, @keld/kipc.
    pub(crate) provider_trees: [[u8; 32]; 3],
    pub(crate) preload: PreloadPin,
}

/// An exact app-relative preload path and build-selected expected digest.
#[cfg(any(target_os = "macos", windows))]
#[derive(Debug)]
pub(crate) struct PreloadPin {
    pub(crate) path: String,
    pub(crate) sha256: [u8; 32],
}

/// Input qualification pin. Strings here cannot mint publisher authority.
#[cfg(any(target_os = "macos", test))]
#[derive(Debug)]
pub(crate) struct ExecutablePin {
    pub(crate) path: PathBuf,
    pub(crate) sha256: [u8; 32],
    pub(crate) version: String,
}

/// Exact local package selection. No paths are opened during parsing.
#[cfg(any(target_os = "macos", test))]
#[derive(Debug)]
pub(crate) struct LocalBuildConfig {
    pub(crate) bundle_version: String,
    pub(crate) minimum_system_version: String,
    pub(crate) icon: Option<String>,
    pub(crate) resources: Vec<String>,
    pub(crate) host: ExecutablePin,
    pub(crate) bun: ExecutablePin,
    #[cfg(any(target_os = "macos", windows))]
    pub(crate) graph_source: Option<GraphSourceConfig>,
    /// Checked warnings of a compiled main, one exact package version each.
    #[cfg(target_os = "macos")]
    pub(crate) accepted_compiler_warnings: Vec<MacosAcceptedWarning>,
    pub(crate) out_dir: PathBuf,
}

type Fields = BTreeMap<String, LiteralConfigValue>;

fn invalid(phase: &'static str, detail: impl Into<String>) -> BuildError {
    BuildError::input(phase, detail.into())
}

fn fields(source: &str, phase: &'static str) -> Result<Fields, BuildError> {
    literal_config_from_ts(source).map_err(|error| invalid(phase, error.to_string()))
}

fn required_text(
    source: &mut Fields,
    field: &'static str,
    phase: &'static str,
) -> Result<String, BuildError> {
    match source.remove(field) {
        Some(LiteralConfigValue::Text(value)) if !value.is_empty() => Ok(value),
        _ => Err(invalid(
            phase,
            format!("required '{field}' must be a nonempty literal string"),
        )),
    }
}

fn optional_text(
    source: &mut Fields,
    field: &'static str,
    phase: &'static str,
) -> Result<Option<String>, BuildError> {
    match source.remove(field) {
        Some(LiteralConfigValue::Text(value)) if !value.is_empty() => Ok(Some(value)),
        None => Ok(None),
        _ => Err(invalid(
            phase,
            format!("optional '{field}' must be a nonempty literal string"),
        )),
    }
}

#[cfg(any(target_os = "macos", windows, test))]
fn required_string_array(
    source: &mut Fields,
    field: &'static str,
    phase: &'static str,
) -> Result<Vec<String>, BuildError> {
    match source.remove(field) {
        Some(LiteralConfigValue::Strings(values)) => Ok(values),
        _ => Err(invalid(
            phase,
            format!("required '{field}' must be an array of literal strings"),
        )),
    }
}

fn closed(source: &Fields, phase: &'static str) -> Result<(), BuildError> {
    if let Some(unknown) = source.keys().next() {
        return Err(invalid(
            phase,
            format!("unknown field '{unknown}' in closed authoring object"),
        ));
    }
    Ok(())
}

#[cfg(any(target_os = "macos", windows))]
fn optional_object(
    source: &mut Fields,
    field: &'static str,
    phase: &'static str,
) -> Result<Option<Fields>, BuildError> {
    match source.remove(field) {
        None => Ok(None),
        Some(LiteralConfigValue::Object(object)) => Ok(Some(object)),
        _ => Err(invalid(
            phase,
            format!("optional '{field}' must be a closed literal object"),
        )),
    }
}

#[cfg(any(target_os = "macos", windows))]
fn required_digest(
    source: &mut Fields,
    field: &'static str,
    phase: &'static str,
) -> Result<[u8; 32], BuildError> {
    let encoded = required_text(source, field, phase)?;
    parse_sha256(&encoded).ok_or_else(|| {
        invalid(
            phase,
            format!("'{field}' must be exactly 64 lowercase hexadecimal characters"),
        )
    })
}

#[cfg(any(target_os = "macos", windows))]
fn validate_graph_path(path: &str, phase: &'static str) -> Result<(), BuildError> {
    // Core is the only GH499 path grammar owner; no cross-platform clone.
    keld_core::app_session::validate_graph_relative_path(path)
        .map_err(|error| invalid(phase, error.to_string()))
}

#[cfg(any(target_os = "macos", windows))]
fn parse_renderer_source(source: &mut Fields) -> Result<Option<RendererSourceConfig>, BuildError> {
    let phase = "keld.config.ts rendererSource";
    let Some(mut source) = optional_object(source, "rendererSource", phase)? else {
        return Ok(None);
    };
    let root = required_text(&mut source, "root", phase)?;
    let entry = required_text(&mut source, "entry", phase)?;
    closed(&source, phase)?;
    validate_graph_path(&root, phase)?;
    validate_graph_path(&entry, phase)?;
    Ok(Some(RendererSourceConfig { root, entry }))
}

#[cfg(any(target_os = "macos", windows))]
fn parse_graph_source(source: &mut Fields) -> Result<Option<GraphSourceConfig>, BuildError> {
    let phase = "keld.build.ts graphSource";
    let Some(mut graph) = optional_object(source, "graphSource", phase)? else {
        return Ok(None);
    };
    let package_sha256 = required_digest(&mut graph, "packageSha256", phase)?;
    let lock_sha256 = required_digest(&mut graph, "lockSha256", phase)?;
    let mut providers = optional_object(&mut graph, "providerTrees", phase)?.ok_or_else(|| {
        invalid(
            phase,
            "required 'providerTrees' must be a closed literal object",
        )
    })?;
    let provider_trees = [
        required_digest(&mut providers, "electron", phase)?,
        required_digest(&mut providers, "api", phase)?,
        required_digest(&mut providers, "kipc", phase)?,
    ];
    closed(&providers, phase)?;
    let mut preload = optional_object(&mut graph, "preload", phase)?
        .ok_or_else(|| invalid(phase, "required 'preload' must be a closed literal object"))?;
    let path = required_text(&mut preload, "path", phase)?;
    validate_graph_path(&path, phase)?;
    let sha256 = required_digest(&mut preload, "sha256", phase)?;
    closed(&preload, phase)?;
    closed(&graph, phase)?;
    Ok(Some(GraphSourceConfig {
        package_sha256,
        lock_sha256,
        provider_trees,
        preload: PreloadPin { path, sha256 },
    }))
}

/// The authoring text of one accepted warning, such as `TS100064 fflate@0.8.2`.
#[cfg(target_os = "macos")]
pub(super) fn warning_text(warning: &MacosAcceptedWarning) -> String {
    format!("{} {}@{}", warning.code, warning.package, warning.version)
}

#[cfg(target_os = "macos")]
fn parse_accepted_warnings(source: &mut Fields) -> Result<Vec<MacosAcceptedWarning>, BuildError> {
    const FIELD: &str = "acceptedCompilerWarnings";
    if !source.contains_key(FIELD) {
        return Ok(Vec::new());
    }
    let phase = "keld.build.ts";
    let mut accepted = Vec::new();
    for text in required_string_array(source, FIELD, phase)? {
        let warning = text.split_once(' ').and_then(|(code, package)| {
            let (package, version) = package.rsplit_once('@')?;
            let digits = code.strip_prefix("TS")?;
            (!digits.is_empty()
                && digits.bytes().all(|byte| byte.is_ascii_digit())
                && !package.is_empty()
                && !version.is_empty()
                && !text.chars().any(char::is_control))
            .then(|| MacosAcceptedWarning {
                code: code.to_owned(),
                package: package.to_owned(),
                version: version.to_owned(),
            })
        });
        match warning {
            Some(warning) if !accepted.contains(&warning) => accepted.push(warning),
            _ => {
                return Err(invalid(
                    phase,
                    format!(
                        "each '{FIELD}' entry must be a different 'TS<code> <package>@<exact version>'"
                    ),
                ));
            }
        }
    }
    Ok(accepted)
}

/// Reads only supported application root fields, without evaluating TypeScript.
#[cfg(any(target_os = "macos", windows, test))]
pub(crate) fn parse_app(source: &str) -> Result<AppConfig, BuildError> {
    parse_app_context(source, false)
}

fn parse_app_context(source: &str, development: bool) -> Result<AppConfig, BuildError> {
    let phase = "keld.config.ts";
    let mut root = fields(source, phase)?;
    let name = required_text(&mut root, "name", phase)?;
    let id = required_text(&mut root, "id", phase)?;
    keld_core::validate_canonical_app_id(&id).map_err(|error| invalid(phase, error.to_string()))?;
    if name.len() > 255 || name.chars().any(char::is_control) {
        return Err(invalid(
            phase,
            "name exceeds 255 bytes or contains control characters",
        ));
    }
    let version = if development {
        optional_text(&mut root, "version", phase)?.unwrap_or_default()
    } else {
        required_text(&mut root, "version", phase)?
    };
    if development && (version.len() > 4096 || version.contains('\0')) {
        return Err(invalid(
            phase,
            "declared version must be NUL-free and at most 4096 UTF-8 bytes",
        ));
    }
    let entry = optional_text(&mut root, "entry", phase)?
        .unwrap_or_else(|| keld_core::DEFAULT_ENTRY.to_owned());
    let renderer = optional_text(&mut root, "renderer", phase)?;
    let initial_window = optional_text(&mut root, "initialWindow", phase)?;
    #[cfg(any(target_os = "macos", windows))]
    let renderer_source = parse_renderer_source(&mut root)?;
    #[cfg(any(target_os = "macos", windows))]
    {
        let single_instance = keld_core::single_instance_from_config_ts(source)
            .map_err(|error| invalid(phase, error.to_string()))?;
        let application_name_for_user_agent =
            keld_core::application_name_for_user_agent_from_config_ts(source)
                .map_err(|error| invalid(phase, error.to_string()))?;
        if renderer_source.is_none()
            && (single_instance.is_some() || application_name_for_user_agent.is_some())
        {
            return Err(invalid(
                phase,
                "singleInstance and applicationNameForUserAgent require the installed rendererSource graph",
            ));
        }
        if single_instance
            .as_ref()
            .is_some_and(|declaration| declaration.id() != id.as_str())
        {
            return Err(invalid(
                phase,
                "singleInstance.id must equal the canonical application id",
            ));
        }
        // These optional values have one shared reader and are serialized by
        // the boot-6 compiler from this same captured authoring source.
        root.remove("singleInstance");
        root.remove("applicationNameForUserAgent");
    }
    let auth = root.remove("auth");
    if auth
        .as_ref()
        .is_some_and(|value| !matches!(value, LiteralConfigValue::Object(_)))
    {
        return Err(invalid(phase, "auth must be a literal object"));
    }
    closed(&root, phase)?;
    let facade = keld_core::initial_window_from_config_ts(source)
        .map_err(|error| invalid(phase, error.to_string()))?;
    if initial_window
        .as_deref()
        .is_some_and(|value| value != "none")
    {
        return Err(invalid(
            phase,
            "initialWindow supports only the literal 'none'",
        ));
    }
    if facade && (renderer.is_some() || auth.is_some()) {
        return Err(invalid(
            phase,
            "initialWindow: 'none' forbids renderer and auth",
        ));
    }
    #[cfg(any(target_os = "macos", windows))]
    if renderer_source.is_some() && !facade {
        return Err(invalid(
            phase,
            "rendererSource requires initialWindow: 'none' and an explicitly Legacy facade",
        ));
    }
    Ok(AppConfig {
        id,
        name,
        version,
        entry,
        renderer: (!facade)
            .then(|| renderer.unwrap_or_else(|| keld_core::DEFAULT_RENDERER.to_owned())),
        #[cfg(any(target_os = "macos", windows))]
        renderer_source,
    })
}

/// The approved Windows development preparation has the same app/source readers,
/// but its build root contains only graphSource and never selects packaging.
#[cfg(windows)]
pub(crate) fn parse_development_graph(
    app_source: &str,
    build_source: &str,
) -> Result<(AppConfig, GraphSourceConfig), BuildError> {
    let app = parse_app_context(app_source, true)?;
    if app.renderer_source.is_none() {
        return Err(invalid(
            "development graph",
            "rendererSource and graphSource are required together",
        ));
    }
    let app_root = fields(app_source, "keld.config.ts")?;
    if app_root.contains_key("singleInstance")
        || app_root.contains_key("applicationNameForUserAgent")
    {
        return Err(invalid(
            "development graph",
            "singleInstance or applicationNameForUserAgent requires the qualified Windows runtime metadata owner",
        ));
    }
    let mut root = fields(build_source, "development keld.build.ts")?;
    let graph = parse_graph_source(&mut root)?.ok_or_else(|| {
        invalid(
            "development graph",
            "graphSource is required with rendererSource",
        )
    })?;
    closed(&root, "development keld.build.ts")?;
    Ok((app, graph))
}

#[cfg(any(target_os = "macos", test))]
fn parse_executable_pin(
    source: &mut Fields,
    field: &'static str,
) -> Result<ExecutablePin, BuildError> {
    let phase = "keld.build.ts";
    let Some(LiteralConfigValue::Object(mut object)) = source.remove(field) else {
        return Err(invalid(
            phase,
            format!("'{field}' must be an object with path, sha256 and version"),
        ));
    };
    let path = required_text(&mut object, "path", phase)?;
    if path.chars().any(char::is_control) {
        return Err(invalid(
            phase,
            format!("{field}.path contains control characters"),
        ));
    }
    let hash = required_text(&mut object, "sha256", phase)?;
    let sha256 = parse_sha256(&hash).ok_or_else(|| {
        invalid(
            phase,
            format!("{field}.sha256 must be 64 lowercase hexadecimal characters"),
        )
    })?;
    let version = required_text(&mut object, "version", phase)?;
    if version.len() > 128 || version.chars().any(char::is_control) {
        return Err(invalid(
            phase,
            format!("{field}.version exceeds 128 bytes or contains control characters"),
        ));
    }
    closed(&object, phase)?;
    Ok(ExecutablePin {
        path: PathBuf::from(path),
        sha256,
        version,
    })
}

fn parse_sha256(text: &str) -> Option<[u8; 32]> {
    let bytes = text.as_bytes();
    if bytes.len() != 64
        || !bytes
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
    {
        return None;
    }
    let mut digest = [0_u8; 32];
    for (index, pair) in bytes.as_chunks::<2>().0.iter().enumerate() {
        let high = (pair[0] as char).to_digit(16)?;
        let low = (pair[1] as char).to_digit(16)?;
        digest[index] = u8::try_from(high * 16 + low).ok()?;
    }
    Some(digest)
}

/// Parses the supported local target and signing without interpreting executable
/// expressions or acquiring code. Platform availability is checked by the caller.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn parse_build(source: &str) -> Result<LocalBuildConfig, BuildError> {
    let phase = "keld.build.ts";
    let mut root = fields(source, phase)?;
    if required_text(&mut root, "target", phase)? != "macos-arm64" {
        return Err(invalid(phase, "target must be exactly 'macos-arm64'"));
    }
    if required_text(&mut root, "signing", phase)? != "adhoc-local" {
        return Err(invalid(phase, "signing must be exactly 'adhoc-local'"));
    }
    let bundle_version = required_text(&mut root, "bundleVersion", phase)?;
    let minimum_system_version = required_text(&mut root, "minimumSystemVersion", phase)?;
    let icon = optional_text(&mut root, "icon", phase)?;
    let resources = required_string_array(&mut root, "resources", phase)?;
    let host = parse_executable_pin(&mut root, "host")?;
    let bun = parse_executable_pin(&mut root, "bun")?;
    #[cfg(any(target_os = "macos", windows))]
    let graph_source = parse_graph_source(&mut root)?;
    #[cfg(target_os = "macos")]
    let accepted_compiler_warnings = parse_accepted_warnings(&mut root)?;
    let out_dir = PathBuf::from(required_text(&mut root, "outDir", phase)?);
    closed(&root, phase)?;
    Ok(LocalBuildConfig {
        bundle_version,
        minimum_system_version,
        icon,
        resources,
        host,
        bun,
        #[cfg(any(target_os = "macos", windows))]
        graph_source,
        #[cfg(target_os = "macos")]
        accepted_compiler_warnings,
        out_dir,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "export default {name:'Alpha', id:'dev.example.alpha', version:'1.2.3', entry:'src/main.ts', renderer:'index.html'} as const;";
    #[cfg(any(target_os = "macos", windows))]
    const GRAPH_APP: &str = "export default {name:'Alpha', id:'dev.example.alpha', version:'1.2.3', entry:'src/main.ts', initialWindow:'none', rendererSource:{root:'client/published',entry:'pages/editor.html'}} as const;";

    fn build() -> String {
        format!(
            "export default {{target:'macos-arm64',signing:'adhoc-local',bundleVersion:'4',minimumSystemVersion:'14.0',resources:[],host:{{path:'host',sha256:'{}',version:'1'}},bun:{{path:'bun',sha256:'{}',version:'2'}},outDir:'output'}} as const;",
            "a".repeat(64),
            "0".repeat(64)
        )
    }

    #[cfg(any(target_os = "macos", windows))]
    fn graph_build() -> String {
        let source = format!(
            "graphSource:{{packageSha256:'{}',lockSha256:'{}',providerTrees:{{electron:'{}',api:'{}',kipc:'{}'}},preload:{{path:'bootstrap/app-preload.cjs',sha256:'{}'}}}},",
            "a".repeat(64),
            "b".repeat(64),
            "c".repeat(64),
            "d".repeat(64),
            "e".repeat(64),
            "f".repeat(64),
        );
        build().replace("outDir:'output'", &(source + "outDir:'output'"))
    }

    #[test]
    fn closed_app_authoring_uses_canonical_id_and_existing_renderer_defaults() {
        let app = parse_app(APP).expect("valid static app");
        assert_eq!(app.id, "dev.example.alpha");
        assert_eq!(app.name, "Alpha");
        assert_eq!(app.version, "1.2.3");
        assert_eq!(app.entry, "src/main.ts");
        assert_eq!(app.renderer.as_deref(), Some("index.html"));
        let facade = parse_app("export default {name:'Alpha',id:'dev.example.alpha',version:'1.2.3',initialWindow:'none'} as const;").expect("facade");
        assert_eq!(facade.renderer, None);
    }

    #[test]
    fn closed_app_rejects_aliases_duplicate_identity_and_dynamic_values() {
        for source in [
            APP.replace("id:'dev.example.alpha'", "app:{id:'dev.example.alpha'}"),
            APP.replace(
                "id:'dev.example.alpha'",
                "id:'dev.example.alpha',id:'dev.example.alpha'",
            ),
            APP.replace("id:'dev.example.alpha'", "id:'Dev.Example.Alpha'"),
            APP.replace("name:'Alpha'", "name: process.env.NAME"),
            APP.replace(
                "renderer:'index.html'",
                "initialWindow:'none',renderer:'index.html'",
            ),
            APP.replace("version:'1.2.3'", "version:'1.2.3',grants:'all'"),
        ] {
            assert!(parse_app(&source).is_err(), "accepted {source}");
        }
    }

    #[test]
    fn build_fields_capture_exact_digest_and_refuse_bad_modes() {
        let parsed = parse_build(&build()).expect("valid build");
        assert_eq!(parsed.host.sha256, [0xaa; 32]);
        assert_eq!(parsed.bun.sha256, [0; 32]);
        assert_eq!(parsed.host.path, PathBuf::from("host"));
        assert_eq!(parsed.host.version, "1");
        assert_eq!(parsed.bun.path, PathBuf::from("bun"));
        assert_eq!(parsed.bun.version, "2");
        assert_eq!(parsed.bundle_version, "4");
        assert_eq!(parsed.minimum_system_version, "14.0");
        assert_eq!(parsed.out_dir, PathBuf::from("output"));
        assert_eq!(parsed.icon, None);
        assert_eq!(parsed.resources.len(), 0);
        for source in [
            build().replace("adhoc-local", "developer-id"),
            build().replace("macos-arm64", "windows-x64"),
            build().replace(&"a".repeat(64), &"A".repeat(64)),
            build().replace("resources:[]", "resources:['a',42]"),
            build().replace("outDir:'output'", "outDir:'output',outDir:'another'"),
            build().replace("host:{path:", "host:{unexpected:'yes',path:"),
            build().replace("bun:{path:", "bun:{path:process.env.BUN,ignored:"),
        ] {
            assert!(parse_build(&source).is_err(), "accepted {source}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_accepted_warning_names_a_code_a_package_and_its_exact_version() {
        let with = |entries: &str| {
            build().replace(
                "outDir:",
                &format!("acceptedCompilerWarnings:[{entries}],outDir:"),
            )
        };
        let parsed = parse_build(&with("'TS100096 fflate@0.8.2','TS100064 @scope/a@1.0.0'"))
            .expect("two accepted warnings");
        assert_eq!(
            parsed
                .accepted_compiler_warnings
                .iter()
                .map(|warning| [&*warning.code, &warning.package, &warning.version])
                .collect::<Vec<_>>(),
            [
                ["TS100096", "fflate", "0.8.2"],
                ["TS100064", "@scope/a", "1.0.0"]
            ]
        );
        for refused in [
            "'fflate@0.8.2'",
            "'TS fflate@0.8.2'",
            "'TS100096 fflate'",
            "'TS100096 fflate@'",
            "'TS100096 @scope/a'",
            "'TS100096 a@1','TS100096 a@1'",
        ] {
            let error = parse_build(&with(refused)).expect_err(refused).to_string();
            assert!(error.contains("acceptedCompilerWarnings"), "{error}");
        }
    }

    #[cfg(target_os = "macos")]
    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn installed_graph_runtime_declarations_are_optional_and_app_bound() {
        for declarations in [
            "singleInstance:{id:'dev.example.alpha'},".to_owned(),
            "applicationNameForUserAgent:'Example/1 Editor',".to_owned(),
            "singleInstance:{id:'dev.example.alpha'},applicationNameForUserAgent:'Example/1',"
                .to_owned(),
            format!("applicationNameForUserAgent:'{}',", "a".repeat(256)),
        ] {
            let source = GRAPH_APP.replace("rendererSource:", &(declarations + "rendererSource:"));
            let app = parse_app(&source).expect("closed installed runtime declarations");
            assert_eq!(app.id, "dev.example.alpha");
            assert!(app.renderer_source.is_some());
        }
        assert!(
            parse_app(GRAPH_APP).is_ok(),
            "omission retains existing graph config"
        );
    }

    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn installed_graph_runtime_declarations_refuse_loss_or_identity_substitution() {
        for declaration in [
            "singleInstance:{id:'dev.example.other'}".to_owned(),
            "singleInstance:{id:'Dev.Example.Alpha'}".to_owned(),
            "singleInstance:{}".to_owned(),
            "singleInstance:{id:'dev.example.alpha',extra:'x'}".to_owned(),
            "singleInstance:{id:'dev.example.alpha',id:'dev.example.alpha'}".to_owned(),
            "singleInstance:null".to_owned(),
            "singleInstance:[]".to_owned(),
            "singleInstance:{id:process.env.APP_ID}".to_owned(),
            "applicationNameForUserAgent:''".to_owned(),
            "applicationNameForUserAgent:' Leading'".to_owned(),
            "applicationNameForUserAgent:'Trailing '".to_owned(),
            "applicationNameForUserAgent:'A\\nB'".to_owned(),
            "applicationNameForUserAgent:'é'".to_owned(),
            "applicationNameForUserAgent:null".to_owned(),
            "applicationNameForUserAgent:'A',applicationNameForUserAgent:'A'".to_owned(),
            format!("applicationNameForUserAgent:'{}'", "a".repeat(257)),
        ] {
            let source =
                GRAPH_APP.replace("rendererSource:", &format!("{declaration},rendererSource:"));
            assert!(parse_app(&source).is_err(), "accepted {source}");
        }
        for declaration in [
            "singleInstance:{id:'dev.example.alpha'},",
            "applicationNameForUserAgent:'Example/1',",
        ] {
            let renderer = APP.replace("renderer:", &(declaration.to_owned() + "renderer:"));
            assert!(
                parse_app(&renderer).is_err(),
                "non-graph renderer accepted {renderer}"
            );
            let facade = format!(
                "export default {{name:'Alpha',id:'dev.example.alpha',version:'1.2.3',initialWindow:'none',{declaration}}} as const;"
            );
            assert!(
                parse_app(&facade).is_err(),
                "non-graph facade accepted {facade}"
            );
        }
    }

    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn closed_graph_source_captures_independent_expected_data_without_app_permissions() {
        let app = parse_app(GRAPH_APP).expect("closed facade source");
        assert_eq!(app.renderer, None);
        let selected = app.renderer_source.expect("optional source selection");
        assert_eq!(selected.root, "client/published");
        assert_eq!(selected.entry, "pages/editor.html");

        let build = parse_build(&graph_build()).expect("closed build-only source pins");
        let expected = build.graph_source.expect("explicit graphSource");
        assert_eq!(expected.package_sha256, [0xaa; 32]);
        assert_eq!(expected.lock_sha256, [0xbb; 32]);
        assert_eq!(
            expected.provider_trees,
            [[0xcc; 32], [0xdd; 32], [0xee; 32]]
        );
        assert_eq!(expected.preload.path, "bootstrap/app-preload.cjs");
        assert_eq!(expected.preload.sha256, [0xff; 32]);
    }

    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn graph_source_refuses_missing_extra_duplicate_and_expression_fields() {
        for source in [
            graph_build().replace("packageSha256:", "packageHash:"),
            graph_build().replace("packageSha256:", "packageSha256:'f',packageSha256:"),
            graph_build().replace("providerTrees:{", "providerTrees:{extra:'1',"),
            graph_build().replace("providerTrees:{", "providerTrees:undefined,unused:{"),
            graph_build().replace(
                "preload:{path:",
                "preload:{path:process.env.PRELOAD,original:",
            ),
            graph_build().replace("preload:{path:", "preload:{path:null,unused:"),
            graph_build().replace("preload:{path:", "preload:{path:'x',path:"),
            graph_build().replace("preload:{path:", "preload:{algorithm:'sha256',path:"),
            graph_build().replace(&"f".repeat(64), &"F".repeat(64)),
            graph_build().replace("graphSource:{", "graphSource:{},graphSource:{"),
        ] {
            assert!(parse_build(&source).is_err(), "accepted {source}");
        }
    }

    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn renderer_source_refuses_non_facade_renderer_auth_and_unknown_fields() {
        for source in [
            GRAPH_APP.replace("initialWindow:'none',", ""),
            GRAPH_APP.replace("initialWindow:'none',", "renderer:'index.html',"),
            GRAPH_APP.replace("initialWindow:'none',", "initialWindow:'none',auth:{},"),
            GRAPH_APP.replace("rendererSource:{root:", "rendererSource:{other:'yes',root:"),
            GRAPH_APP.replace("rendererSource:{root:", "rendererSource:null,extra:{root:"),
            GRAPH_APP.replace(
                "rendererSource:{root:",
                "rendererSource:{root:'again',root:",
            ),
            GRAPH_APP.replace(
                "rendererSource:{root:",
                "rendererSource:dynamic,alias:{root:",
            ),
        ] {
            assert!(parse_app(&source).is_err(), "accepted {source}");
        }
    }

    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn renderer_source_and_preload_use_the_gh499_canonical_component_grammar() {
        for source in [
            GRAPH_APP.replace("client/published", "../client"),
            GRAPH_APP.replace("client/published", "client//published"),
            GRAPH_APP.replace("pages/editor.html", "../editor.html"),
            GRAPH_APP.replace("pages/editor.html", "/etc/passwd"),
        ] {
            assert!(parse_app(&source).is_err(), "accepted {source}");
        }
        for source in [
            graph_build().replace("bootstrap/app-preload.cjs", "bootstrap/../preload.js"),
            graph_build().replace("bootstrap/app-preload.cjs", "./preload.js"),
            graph_build().replace("bootstrap/app-preload.cjs", r"app\\other.js"),
        ] {
            assert!(parse_build(&source).is_err(), "accepted {source}");
        }
    }
}

/// Closed Windows test-only build recipe in the existing keld.build.ts file.
/// Signing credentials/authority and install actions are not project config.
#[cfg(any(windows, test))]
#[derive(Debug)]
pub(super) struct WindowsBuildConfig {
    pub(super) signing: String,
    pub(super) developer_signer: Option<WindowsDeveloperSigner>,
    pub(super) channel: String,
    pub(super) out_dir: PathBuf,
    pub(super) source_root: PathBuf,
    pub(super) source_commit: String,
    pub(super) typescript_root: PathBuf,
    pub(super) bun: WindowsToolPin,
    pub(super) tsc: WindowsToolPin,
    pub(super) modules: Vec<String>,
}
#[cfg(any(windows, test))]
#[derive(Debug)]
pub(super) struct WindowsToolPin {
    pub(super) path: PathBuf,
    pub(super) sha256: [u8; 32],
}
#[cfg(any(windows, test))]
#[derive(Debug)]
pub(super) struct WindowsDeveloperSigner {
    pub(super) certificate_thumbprint: String,
    pub(super) publisher_scope: String,
    pub(super) release_public_key: PathBuf,
    pub(super) sign_tool: WindowsToolPin,
    pub(super) git: PathBuf,
    pub(super) cargo: PathBuf,
    pub(super) rustc: PathBuf,
    pub(super) cargo_home: PathBuf,
}

#[cfg(any(windows, test))]
fn windows_developer_signer(source: &mut Fields) -> Result<WindowsDeveloperSigner, BuildError> {
    let phase = "Windows developer signer";
    let certificate_thumbprint = required_text(source, "certificateThumbprint", phase)?;
    if certificate_thumbprint.len() != 40
        || !certificate_thumbprint
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(invalid(
            phase,
            "certificateThumbprint must be exactly40hex characters",
        ));
    }
    let publisher_scope = required_text(source, "publisherScope", phase)?;
    if parse_sha256(&publisher_scope).is_none() {
        return Err(invalid(
            phase,
            "publisherScope must be exact lowercase SHA256",
        ));
    }
    let release_public_key = required_text(source, "releasePublicKey", phase)?.into();
    let sign_tool = windows_pin(source, "signTool")?;
    let git = required_text(source, "git", phase)?.into();
    let cargo = required_text(source, "cargo", phase)?.into();
    let rustc = required_text(source, "rustc", phase)?.into();
    let cargo_home = required_text(source, "cargoHome", phase)?.into();
    closed(source, phase)?;
    Ok(WindowsDeveloperSigner {
        certificate_thumbprint,
        publisher_scope,
        release_public_key,
        sign_tool,
        git,
        cargo,
        rustc,
        cargo_home,
    })
}

#[cfg(any(windows, test))]
fn windows_object(source: &mut Fields, name: &'static str) -> Result<Fields, BuildError> {
    match source.remove(name) {
        Some(LiteralConfigValue::Object(value)) => Ok(value),
        _ => Err(invalid(
            "Windows build recipe",
            format!("{name} must be a closed literal object"),
        )),
    }
}
#[cfg(any(windows, test))]
fn windows_pin(source: &mut Fields, name: &'static str) -> Result<WindowsToolPin, BuildError> {
    let mut value = windows_object(source, name)?;
    let path = required_text(&mut value, "path", "Windows build tool")?.into();
    let digest = required_text(&mut value, "sha256", "Windows build tool")?;
    let sha256 = parse_sha256(&digest)
        .ok_or_else(|| invalid("Windows build tool", "expected64lowercaseSHA256digits"))?;
    closed(&value, "Windows build tool")?;
    Ok(WindowsToolPin { path, sha256 })
}
#[cfg(any(windows, test))]
pub(super) fn parse_windows_build(source: &str) -> Result<WindowsBuildConfig, BuildError> {
    let phase = "keld.build.ts Windows test recipe";
    let mut root = fields(source, phase)?;
    if required_text(&mut root, "target", phase)? != "windows-x64" {
        return Err(invalid(phase, "target must be windows-x64"));
    }
    let signing = required_text(&mut root, "signing", phase)?;
    if !matches!(
        signing.as_str(),
        "test-local-untimestamped" | "developer-local"
    ) {
        return Err(invalid(
            phase,
            "explicit developer-local or test-local-untimestamped signing required",
        ));
    }
    let developer_signer = match root.remove("developerSigner") {
        Some(LiteralConfigValue::Object(mut value)) if signing == "developer-local" => {
            Some(windows_developer_signer(&mut value)?)
        }
        None if signing == "test-local-untimestamped" => None,
        _ => {
            return Err(invalid(
                phase,
                "developer-local requires a closed developerSigner; test mode forbids it",
            ));
        }
    };
    let channel = required_text(&mut root, "channel", phase)?;
    if !matches!(channel.as_str(), "stable" | "beta" | "nightly") {
        return Err(invalid(phase, "unsupported release channel"));
    }
    let out_dir = required_text(&mut root, "outDir", phase)?.into();
    let mut source = windows_object(&mut root, "source")?;
    let source_root = required_text(&mut source, "root", phase)?.into();
    let source_commit = required_text(&mut source, "commit", phase)?;
    if source_commit.len() != 40
        || !source_commit
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(invalid(phase, "source commit must be exact40lowercasehex"));
    }
    closed(&source, phase)?;
    let mut compiler = windows_object(&mut root, "compiler")?;
    let typescript_root = required_text(&mut compiler, "typescriptRoot", phase)?.into();
    let bun = windows_pin(&mut compiler, "bun")?;
    let tsc = windows_pin(&mut compiler, "tsc")?;
    closed(&compiler, phase)?;
    let modules = required_string_array(&mut root, "modules", phase)?;
    if modules.is_empty()
        || modules
            .iter()
            .any(|name| name.is_empty() || name.starts_with("--"))
        || modules
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != modules.len()
    {
        return Err(invalid(
            phase,
            "explicit unique nonempty module inventory required",
        ));
    }
    closed(&root, phase)?;
    Ok(WindowsBuildConfig {
        signing,
        developer_signer,
        channel,
        out_dir,
        source_root,
        source_commit,
        typescript_root,
        bun,
        tsc,
        modules,
    })
}
#[cfg(test)]
mod windows_build_tests {
    use super::*;
    fn recipe() -> String {
        format!(
            "export default {{target:'windows-x64',signing:'test-local-untimestamped',channel:'stable',outDir:'out',source:{{root:'source',commit:'{}'}},compiler:{{typescriptRoot:'typescript',bun:{{path:'bun.exe',sha256:'{}'}},tsc:{{path:'tsc.js',sha256:'{}'}}}},modules:['main.js']}} as const;",
            "1".repeat(40),
            "2".repeat(64),
            "3".repeat(64)
        )
    }
    #[test]
    fn explicit_windows_recipe_is_separate_from_mac() {
        let source = recipe();
        let value = parse_windows_build(&source).unwrap();
        assert_eq!(value.modules, ["main.js"]);
        assert_eq!(value.signing, "test-local-untimestamped");
        assert!(value.developer_signer.is_none());
        assert_eq!(value.channel, "stable");
        // Cross-platform tests MUST consume the complete Windows schema:
        // otherwise Linux/macOS Clippy -D warnings sees unused Windows fields.
        assert_eq!(value.out_dir, PathBuf::from("out"));
        assert_eq!(value.source_root, PathBuf::from("source"));
        assert_eq!(value.source_commit, "1".repeat(40));
        assert_eq!(value.typescript_root, PathBuf::from("typescript"));
        assert_eq!(value.bun.path, PathBuf::from("bun.exe"));
        assert_eq!(value.bun.sha256, [0x22; 32]);
        assert_eq!(value.tsc.path, PathBuf::from("tsc.js"));
        assert_eq!(value.tsc.sha256, [0x33; 32]);
        assert!(parse_build(&source).is_err());
    }
    #[test]
    fn developer_mode_requires_exact_user_selected_public_signer_data() {
        let signer = format!(
            "developerSigner:{{certificateThumbprint:'{}',publisherScope:'{}',releasePublicKey:'D:/dev/update.pub',signTool:{{path:'D:/signtool.exe',sha256:'{}'}},git:'D:/git.exe',cargo:'D:/cargo.exe',rustc:'D:/rustc.exe',cargoHome:'D:/cargo'}},",
            "A".repeat(40),
            "b".repeat(64),
            "c".repeat(64)
        );
        let source = recipe().replace(
            "signing:'test-local-untimestamped',",
            &format!("signing:'developer-local',{signer}"),
        );
        let parsed = parse_windows_build(&source).expect("closed developer signer");
        let dev = parsed.developer_signer.expect("developer signer");
        assert_eq!(parsed.signing, "developer-local");
        assert_eq!(dev.certificate_thumbprint, "A".repeat(40));
        assert_eq!(dev.publisher_scope, "b".repeat(64));
        assert_eq!(dev.release_public_key, PathBuf::from("D:/dev/update.pub"));
        assert_eq!(dev.sign_tool.sha256, [0xcc; 32]);
        assert_eq!(dev.git, PathBuf::from("D:/git.exe"));
        assert_eq!(dev.cargo, PathBuf::from("D:/cargo.exe"));
        assert_eq!(dev.rustc, PathBuf::from("D:/rustc.exe"));
        assert_eq!(dev.cargo_home, PathBuf::from("D:/cargo"));
        for bad in [
            source.replace(
                "certificateThumbprint:'",
                "privateKey:'secret',certificateThumbprint:'",
            ),
            source.replace(
                "certificateThumbprint:'",
                "certificateThumbprint:'F',certificateThumbprint:'",
            ),
            source.replace(&"b".repeat(64), &"G".repeat(64)),
            source.replace(
                "signing:'developer-local'",
                "signing:'test-local-untimestamped'",
            ),
        ] {
            assert!(parse_windows_build(&bad).is_err(), "accepted {bad}");
        }
        assert!(
            parse_windows_build(&recipe().replace("test-local-untimestamped", "developer-local"))
                .is_err()
        );
    }

    #[test]
    fn recipe_refuses_authority_commands_dynamic_or_production_fields() {
        for field in [
            "privateKey",
            "certificate",
            "command",
            "install",
            "catalogAuthority",
        ] {
            let source = recipe().replacen("target:", &format!("{field}:'override',target:"), 1);
            assert!(parse_windows_build(&source).is_err());
        }
        for (old, new) in [
            ("test-local-untimestamped", "production"),
            ("windows-x64", "macos-arm64"),
            ("modules:['main.js']", "modules:['main.js','main.js']"),
            ("root:'source'", "root:process.cwd()"),
            (
                "commit:'1111111111111111111111111111111111111111'",
                "commit:'HEAD'",
            ),
        ] {
            assert!(parse_windows_build(&recipe().replace(old, new)).is_err());
        }
    }
}
