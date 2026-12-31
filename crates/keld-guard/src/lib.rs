//! keld-guard — the capability engine.
//!
//! Normative spec: `docs/architecture/03-security.md`.
//!
//! The engine parses `keld.permissions.jsonc` and default-denies through
//! [`evaluate`] for dotted capabilities (`fs.read`) against path and URL
//! scopes. One matcher serves both: a `/**` prefix grant may cover hierarchy
//! below the destination it names, but it must name one, so no glob grants
//! "any host" for a multi-character scheme. The residuals that carve out of
//! that — one-letter schemes, schemeless references, percent-encoded `..` —
//! are listed in `docs/architecture/03-security.md` §2.
//! [`evaluate`] requires a [`Principal`] and denies anything other than
//! [`Principal::AppProcess`] so `app` scopes cannot be applied to a webview
//! principal. Strict-profile admission is exposed through [`admit`]. Repository
//! maturity and evidence live in `docs/engineering/product-status.tsv`.
//! A caller cannot authorize a webview or plugin by omitting identity.
//! Webview-originated media capture must
//! present a minted [`Principal::Webview`]; missing identity and
//! [`Principal::AppProcess`] are [`DenyReason::MediaPrincipalRequired`]
//! (`KELD-GUARD007`).
//!
//! [`admit`] keeps Strict fail-closed without a complete
//! OS-containment catalog, matching profile digest, and observed §4
//! primitives. [`HostFacts::observe_uncontained`] reports every primitive
//! missing. That is not an OS-containment claim.

mod admit;
#[cfg(any(windows, test))]
mod file_url;
mod jsonc;
mod manifest_profile;
mod probe;
mod renderer_channels;
mod unique_json;
#[cfg(any(windows, test))]
pub use file_url::FileUrlRefusal;
#[cfg(windows)]
pub use file_url::{
    AdmittedRootUrl, ParsedFileUrl, RootRelativeComponents, RootSpelling, file_components_equal,
    file_components_match_graph_path, file_url_root_relative,
};
pub mod verified_manifest;
mod window_csp;

/// Decode data with the existing duplicate-key-refusing JSON owner.
///
/// This parser grants no permission or package authority. Callers must apply
/// their byte bound before decoding, then validate their own closed data schema.
///
/// # Errors
/// Rejects malformed JSON, duplicate object keys at any depth and trailing input.
pub fn parse_unique_json(text: &str) -> Result<serde_json::Value, serde_json::Error> {
    unique_json::parse(text)
}
#[cfg(windows)]
mod windows_authenticode;
#[cfg(windows)]
mod windows_machine;
#[cfg(windows)]
mod windows_owner_private;

/// Manifest capability names that other crates reference by constant.
///
/// `keld-guard` owns the capability vocabulary (architecture 03 §2). Crates that
/// name a capability, such as the `keld-ipc` channel table and the `keld-native`
/// filesystem broker, reference these constants instead of repeating the string
/// (GH-508 spec criterion 15). Only names another crate references are exported;
/// this is not a capability registry.
pub mod capability {
    /// Scoped filesystem read (`app.fs.read` grants).
    pub const FS_READ: &str = "fs.read";
    /// Scoped filesystem write (`app.fs.write` grants).
    pub const FS_WRITE: &str = "fs.write";
    /// Exact declared issuer for interactive authentication (`app.auth.begin`).
    pub const AUTH_BEGIN: &str = "auth.begin";
    /// Exact declared issuer for token acquisition (`app.auth.token`).
    pub const AUTH_TOKEN: &str = "auth.token";
    /// Exact resource-less native dialog admission (`app.system` list).
    pub const DIALOG: &str = "system.dialog";
    /// Exact resource-less native menu admission (`app.system` list).
    pub const MENU: &str = "system.menu";
}

#[cfg(windows)]
pub use windows_authenticode::{
    VerifiedWindowsImage, WindowsAuthenticodeError, WindowsAuthenticodeIdentity,
    WindowsAuthenticodeImage,
};

#[cfg(windows)]
pub use windows_machine::{
    MAX_TOKEN_INFORMATION_BYTES, WindowsInitiatingImpersonationToken,
    WindowsInitiatingPrimaryToken, WindowsInitiatingToken, WindowsLogonSessionError,
    WindowsLogonSessionId, WindowsLogonTime, WindowsTokenError, bounded_token_information_buffer,
    require_windows_initiating_token_profile, require_windows_logon_session_ended,
    require_windows_machine_uac_owner_token, require_windows_non_system_token,
    require_windows_own_impersonate_privilege, require_windows_own_token_session,
    require_windows_system_token, seal_windows_machine_directory, seal_windows_machine_file,
    validate_windows_admin_machine_directory, validate_windows_admin_machine_file,
    validate_windows_install_directory, validate_windows_install_file,
    validate_windows_machine_ancestor_directory, validate_windows_machine_directory,
    validate_windows_machine_file, validate_windows_machine_volume_anchor,
    windows_acl_entries_equal, windows_initiating_logon_time, windows_install_directory_security,
    windows_install_file_security,
};

#[cfg(windows)]
pub use windows_owner_private::{
    validate_windows_owner_private_directory, validate_windows_owner_private_file,
    windows_owner_private_directory_security, windows_owner_private_file_security,
};

use std::collections::BTreeMap;
use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::jsonc::strip_jsonc_comments;

const MAX_MANIFEST_BYTES: usize = 64 * 1024;

pub use admit::{
    AdmissionError, AdmissionRequest, ArchiveId, ArtifactDigest, CURRENT_POLICY_GENERATION,
    HostFacts, HostOs, MismatchField, OS_CONTAINMENT_PROBES, ProbeLayer, ProbeOracle, ProbeRecord,
    ProbeVerdict, ProfileDigest, ProfileState, ProofArchive, ProofIdentity, RoleInstance, admit,
    admit_uncontained, expected_layer_for,
};
pub use manifest_profile::{DeclaredProfile, LEGACY_PROFILE_FORFEIT};
pub use probe::{ProbeReport, run_synthetic_probes};
pub use renderer_channels::{
    BorrowedHostWindowGrants, GuardQuery, NativeCapabilityQuery, RendererChannelPermit,
    RendererChannelQuery, evaluate_query,
};
pub use window_csp::{ResolvedWindowCsp, WindowCspProfile};

/// Canonical Windows installation-state protection profiles owned by `keld-guard`.
///
/// The profile label is persisted by the updater, but only the matching OS-backed
/// validator proves the actual descriptor. It is not proof by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowsInstallProtectionProfile {
    /// User-owned installation protected from restricted Keld roles.
    PerUserOwnerPrivate,
    /// Program Files installation writable by elevated Administrators and SYSTEM.
    MachineUac,
    /// SYSTEM-owned machine installation with ordinary users read/execute only.
    MachineSystem,
}

impl WindowsInstallProtectionProfile {
    /// Stable local-record profile identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PerUserOwnerPrivate => "windows-per-user-role-rx-v1",
            Self::MachineUac => "windows-administrators-system-users-rx-v1",
            Self::MachineSystem => "windows-system-users-rx-v1",
        }
    }
}

/// An unforgeable identity minted by the host for each peer.
///
/// Peers never self-identify; the host assigns ids at link/webview creation
/// and rotates webview principals on navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Principal {
    /// The supervised app process (developer's Bun main).
    AppProcess,
    /// A webview, identified by a host-assigned generation-tagged id.
    Webview {
        /// Host-assigned webview identifier.
        id: u32,
        /// Bumped on navigation so stale grants cannot carry over.
        generation: u32,
    },
    /// A native plugin registered at startup.
    Plugin {
        /// Registration index in load order.
        id: u16,
    },
}

impl Principal {
    /// Stable short name used in deny text (`app` / `webview` / `plugin`).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AppProcess => "app",
            Self::Webview { .. } => "webview",
            Self::Plugin { .. } => "plugin",
        }
    }
}

/// The outcome of a guard check.
#[derive(Debug, PartialEq, Eq)]
pub enum Decision<Permit = ScopePermit> {
    /// Operation may proceed under the selected query's opaque permit.
    Allow(Permit),
    /// Operation is denied; the reason is safe to surface to developers.
    Deny(DenyReason),
}

/// Opaque proof naming the manifest grant selected by [`evaluate`].
///
/// Only the guard can mint a permit. Privileged dispatch lends it to one callback;
/// callers may inspect the index while that callback runs but cannot manufacture a
/// different match for a native broker.
#[derive(Debug, PartialEq, Eq)]
pub struct ScopePermit {
    grant_index: usize,
}

impl ScopePermit {
    /// Zero-based index of the first matching grant in manifest order.
    #[must_use]
    pub const fn grant_index(&self) -> usize {
        self.grant_index
    }
}

/// Filesystem scope shape retained by the native broker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathScopeKind {
    /// One exact final leaf beneath a retained parent directory.
    Exact,
    /// A retained directory and all objects reachable beneath it.
    Subtree,
}

/// One validated filesystem scope in manifest order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathScope<'manifest> {
    grant_index: usize,
    pattern: &'manifest str,
    kind: PathScopeKind,
}

impl<'manifest> PathScope<'manifest> {
    /// Zero-based index in the capability's manifest array.
    #[must_use]
    pub const fn grant_index(&self) -> usize {
        self.grant_index
    }

    /// Exact manifest spelling, including a terminal `/**` for subtrees.
    #[must_use]
    pub const fn pattern(&self) -> &'manifest str {
        self.pattern
    }

    /// Whether this scope grants one leaf or a subtree root.
    #[must_use]
    pub const fn kind(&self) -> PathScopeKind {
        self.kind
    }
}

/// Validated filesystem scopes for one capability.
#[derive(Debug)]
pub struct PathScopes<'manifest> {
    scopes: std::vec::IntoIter<PathScope<'manifest>>,
}

impl<'manifest> Iterator for PathScopes<'manifest> {
    type Item = PathScope<'manifest>;

    fn next(&mut self) -> Option<Self::Item> {
        self.scopes.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.scopes.size_hint()
    }
}

impl ExactSizeIterator for PathScopes<'_> {}

/// Why a filesystem scope set cannot be retained safely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScopeSetError {
    /// A capability declared more entries than the broker's fixed bound.
    TooMany {
        /// Number of declared entries.
        actual: usize,
        /// Maximum admitted entries.
        maximum: usize,
    },
    /// The same literal scope appears more than once.
    Duplicate {
        /// First matching manifest index.
        first_index: usize,
        /// Later duplicate manifest index.
        duplicate_index: usize,
    },
    /// A scope is not an absolute, normalized, serviceable filesystem path.
    InvalidPath {
        /// Manifest index of the invalid scope.
        grant_index: usize,
        /// Developer-facing reason.
        detail: String,
    },
}

impl fmt::Display for ScopeSetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooMany { actual, maximum } => {
                write!(f, "{actual} scopes exceed the {maximum}-scope limit")
            }
            Self::Duplicate {
                first_index,
                duplicate_index,
            } => write!(
                f,
                "scope {duplicate_index} duplicates earlier scope {first_index}"
            ),
            Self::InvalidPath {
                grant_index,
                detail,
            } => write!(f, "scope {grant_index} is invalid: {detail}"),
        }
    }
}

impl std::error::Error for ScopeSetError {}

const MAX_PATH_SCOPES: usize = 64;

/// Why an operation was denied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DenyReason {
    /// No grant covers this capability at all.
    NotGranted {
        /// The capability that was required, e.g. `fs.read`.
        capability: String,
        /// JSON pointer of the missing grant, e.g. `/app/fs/read`.
        json_pointer: String,
        /// Resource that would be appended to the grant (path, host, …).
        requested: String,
    },
    /// A grant exists but the arguments fall outside its scope.
    OutOfScope {
        /// The capability that was checked.
        capability: String,
        /// Human-readable description of the failing scope.
        scope: String,
        /// JSON pointer of the grant to widen, e.g. `/app/fs/read`.
        json_pointer: String,
        /// Resource that fell outside the grant.
        requested: String,
    },
    /// The principal is not allowed to use this channel.
    ChannelForbidden {
        /// The kipc channel name.
        channel: String,
    },
    /// v0 evaluate implements [`Principal::AppProcess`] grants only.
    NotAppProcess {
        /// The principal that was presented (never [`Principal::AppProcess`]).
        principal: Principal,
    },
    /// Camera/microphone (and other webview-originated ops) require a minted
    /// [`Principal::Webview`]. Missing identity and [`Principal::AppProcess`]
    /// both fail closed so `/app` media grants cannot apply to the wrong view.
    MediaPrincipalRequired {
        /// The capability that was requested, e.g. `web.camera`.
        capability: String,
        /// What was presented: `None` if identity was omitted.
        presented: Option<Principal>,
    },
}

impl DenyReason {
    /// Stable `KELD-GUARD*` code for this variant.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::NotGranted { .. } => "KELD-GUARD001",
            Self::OutOfScope { .. } => "KELD-GUARD002",
            Self::ChannelForbidden { .. } => "KELD-GUARD003",
            Self::NotAppProcess { .. } => "KELD-GUARD006",
            Self::MediaPrincipalRequired { .. } => "KELD-GUARD007",
        }
    }

    /// Snake-case kind for MCP `deny_reason.kind`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::NotGranted { .. } => "not_granted",
            Self::OutOfScope { .. } => "out_of_scope",
            Self::ChannelForbidden { .. } => "channel_forbidden",
            Self::NotAppProcess { .. } => "not_app_process",
            Self::MediaPrincipalRequired { .. } => "media_principal_required",
        }
    }

    /// Imperative `keld.permissions.jsonc` edit that would satisfy this deny.
    #[must_use]
    pub fn fix(&self) -> String {
        match self {
            Self::NotGranted {
                json_pointer,
                requested,
                ..
            } if requested.is_empty() => {
                format!("Add a grant at `{json_pointer}` in keld.permissions.jsonc.")
            }
            Self::NotGranted {
                capability,
                json_pointer,
                ..
            } if matches!(capability.as_str(), capability::DIALOG | capability::MENU) => {
                let literal = system_literal(capability);
                format!(
                    "Set `{json_pointer}` in keld.permissions.jsonc to a list that contains \"{literal}\" once and nothing except \"dialog\" and \"menu\"; any other entry denies both."
                )
            }
            Self::NotGranted {
                json_pointer,
                requested,
                ..
            } => format!("Append \"{requested}\" to `{json_pointer}` in keld.permissions.jsonc."),
            Self::OutOfScope {
                json_pointer,
                requested,
                ..
            } => format!(
                "Widen `{json_pointer}` in keld.permissions.jsonc so it includes `{requested}`."
            ),
            Self::ChannelForbidden { channel } => format!(
                "Add `{}` to this principal's channels list in keld.permissions.jsonc.",
                channel.escape_debug()
            ),
            Self::NotAppProcess { principal } => format!(
                "v0 keld-guard only evaluates AppProcess grants; `{}` principals are denied. \
                 Do not apply `/app` scopes to a webview or plugin — window-level grants are not in this slice.",
                principal.label()
            ),
            Self::MediaPrincipalRequired { capability, .. } => format!(
                "Mint the requesting webview principal before evaluating `{capability}`. \
                 Do not present AppProcess — that would apply `/app` media grants to every webview."
            ),
        }
    }
}

impl fmt::Display for DenyReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotGranted { capability, .. } => write!(
                f,
                "KELD-GUARD001: capability `{capability}` is not granted. {}",
                self.fix()
            ),
            Self::OutOfScope {
                capability, scope, ..
            } => write!(
                f,
                "KELD-GUARD002: capability `{capability}` denied by scope `{scope}`. {}",
                self.fix()
            ),
            Self::ChannelForbidden { channel } => write!(
                f,
                "KELD-GUARD003: channel `{}` is not granted to this principal. {}",
                channel.escape_debug(),
                self.fix()
            ),
            Self::NotAppProcess { principal } => write!(
                f,
                "KELD-GUARD006: v0 evaluate does not apply app grants to principal `{}`. {}",
                principal.label(),
                self.fix()
            ),
            Self::MediaPrincipalRequired {
                capability,
                presented,
            } => {
                let who = presented.map_or("none", Principal::label);
                write!(
                    f,
                    "KELD-GUARD007: `{capability}` requires a minted webview principal \
                     (presented `{who}`). {}",
                    self.fix()
                )
            }
        }
    }
}

/// Failure loading or parsing `keld.permissions.jsonc`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    /// No file at `path`.
    NotFound {
        /// Path that was tried.
        path: PathBuf,
    },
    /// The file exists but could not be read.
    Read {
        /// Path that was tried.
        path: PathBuf,
        /// `io::Error` display text.
        detail: String,
    },
    /// Comment-stripped text is not JSON.
    Parse {
        /// Path when loading from disk; `None` for [`parse_manifest`].
        path: Option<PathBuf>,
        /// `serde_json` error text.
        detail: String,
    },
    /// An auth grant contains a doubled wildcard or a C0/DEL/C1 control.
    InvalidAuthScope {
        /// Path when loading from disk; `None` for [`parse_manifest`].
        path: Option<PathBuf>,
        /// The auth capability whose grant list is malformed.
        capability: String,
    },
    /// The input exceeded the bounded permissions-manifest size.
    TooLarge {
        /// Path when loading from disk; `None` for [`parse_manifest`].
        path: Option<PathBuf>,
        /// Maximum accepted byte length.
        max_bytes: usize,
    },
    /// The retained policy bytes are not valid UTF-8.
    InvalidUtf8 {
        /// Diagnostics-only path from the validated boot selection.
        path: PathBuf,
        /// UTF-8 decoder detail.
        detail: String,
    },
    /// The retained policy bytes do not match the boot descriptor digest.
    IntegrityMismatch {
        /// Diagnostics-only path from the validated boot selection.
        path: PathBuf,
        /// Digest decoded from the validated boot descriptor.
        expected: [u8; 32],
        /// Digest computed over the exact bytes supplied to the parser.
        actual: [u8; 32],
    },
}

impl ManifestError {
    /// Stable `KELD-GUARD*` code for this manifest failure.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::NotFound { .. } | Self::Read { .. } => "KELD-GUARD004",
            Self::Parse { .. } | Self::InvalidUtf8 { .. } | Self::InvalidAuthScope { .. } => {
                "KELD-GUARD005"
            }
            Self::IntegrityMismatch { .. } => "KELD-GUARD016",
            Self::TooLarge { .. } => "KELD-GUARD017",
        }
    }
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { path } => write!(
                f,
                "KELD-GUARD004: permissions manifest not found at `{}`. \
                 Create keld.permissions.jsonc at that path.",
                path.display()
            ),
            Self::Read { path, detail } => write!(
                f,
                "KELD-GUARD004: cannot read permissions manifest at `{}` — {detail}. \
                 Check the path exists and is readable.",
                path.display()
            ),
            Self::Parse { path, detail } => match path {
                Some(p) => write!(
                    f,
                    "KELD-GUARD005: permissions manifest at `{}` is not valid JSONC — {detail}. \
                     Fix the JSON or remove duplicate object keys \
                     (comments are allowed; trailing commas are not).",
                    p.display()
                ),
                None => write!(
                    f,
                    "KELD-GUARD005: permissions manifest is not valid JSONC — {detail}. \
                     Fix the JSON or remove duplicate object keys \
                     (comments are allowed; trailing commas are not)."
                ),
            },
            Self::InvalidAuthScope { path, capability } => {
                let pointer = json_pointer_for(capability);
                write!(f, "KELD-GUARD005: permissions manifest")?;
                if let Some(path) = path {
                    write!(
                        f,
                        " at \"{}\"",
                        path.as_os_str().to_string_lossy().escape_debug()
                    )?;
                }
                write!(
                    f,
                    " contains an invalid auth issuer literal at {pointer:?}. \
                     Remove ** and control characters from this grant list; \
                     use exact declared issuer literals at {pointer:?}."
                )
            }
            Self::TooLarge { path, max_bytes } => {
                let max_kib = max_bytes / 1024;
                match path {
                    Some(path) => write!(
                        f,
                        "KELD-GUARD017: permissions manifest at `{}` exceeds the {max_kib} KiB limit. \
                         Reduce the manifest to {max_kib} KiB or less and retry.",
                        path.display()
                    ),
                    None => write!(
                        f,
                        "KELD-GUARD017: permissions manifest exceeds the {max_kib} KiB limit. \
                         Reduce the manifest to {max_kib} KiB or less and retry."
                    ),
                }
            }
            Self::InvalidUtf8 { path, detail } => write!(
                f,
                "KELD-GUARD005: permissions manifest at `{}` is not UTF-8 — {detail}. \
                 Write keld.permissions.jsonc as UTF-8 JSONC.",
                path.display()
            ),
            Self::IntegrityMismatch {
                path,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "KELD-GUARD016: permissions manifest integrity mismatch at `{}` \
                     (expected ",
                    path.display()
                )?;
                write_digest(f, expected)?;
                write!(f, ", actual ")?;
                write_digest(f, actual)?;
                write!(
                    f,
                    "). Rebuild or re-sign the boot artifact so its digest matches the exact policy bytes."
                )
            }
        }
    }
}

fn write_digest(f: &mut fmt::Formatter<'_>, digest: &[u8; 32]) -> fmt::Result {
    for byte in digest {
        write!(f, "{byte:02x}")?;
    }
    Ok(())
}

impl std::error::Error for ManifestError {}

/// Parsed `keld.permissions.jsonc`.
///
/// The optional root `profile` declares strict or legacy; it grants no capability.
/// Unrelated unknown keys stay ignored. Reserved window `web` metadata accepts
/// only the closed named CSP selector; unknown web capabilities are refused.
/// v0 evaluate reads
/// `app.<group>.<action>` string arrays as path/host scopes.
///
/// Direct Serde deserialization constructs data only; it is not the validated
/// authoring boundary. Use [`parse_manifest`] or [`load_manifest`] for bounded,
/// unique-key JSONC and reserved-location checks. Runtime admission consumes
/// [`verified_manifest::VerifiedManifest`] from the retained, digest-checked
/// loader, never an arbitrary deserialized value.
#[derive(Clone, Default, Deserialize)]
pub struct PermissionsManifest {
    #[serde(default)]
    app: Map<String, Value>,
    #[serde(default, deserialize_with = "manifest_profile::deserialize_present")]
    profile: Option<DeclaredProfile>,
    #[serde(default)]
    windows: BTreeMap<String, window_csp::WindowPolicy>,
}

impl fmt::Debug for PermissionsManifest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Preserve existing profile-free policy diagnostics, including the
        // media boundary's empty-policy observation. Show an explicit request.
        let mut output = formatter.debug_struct("PermissionsManifest");
        output.field("app", &self.app);
        if let Some(profile) = self.profile {
            output.field("profile", &profile);
        }
        if !self.windows.is_empty() {
            output.field("windows", &self.windows);
        }
        output.finish()
    }
}

impl PermissionsManifest {
    /// Returns the requested profile data, or `None` when it is absent.
    ///
    /// For a validated manifest this came from the unique root declaration.
    /// This accessor does not validate raw Serde data, perform admission, or
    /// prove OS containment.
    #[must_use]
    pub const fn declared_profile(&self) -> Option<DeclaredProfile> {
        self.profile
    }

    /// Whether this manifest declares any named window response policy.
    ///
    /// This is authoring data, not verified provenance or permission to
    /// install native window handlers. The Host still requires the qualified
    /// graph/CSP composition and one digest-verified window selection.
    #[must_use]
    pub fn declares_window_csp(&self) -> bool {
        self.windows.values().any(|window| window.web.csp.is_some())
    }
}

/// JSON pointer under `app` for a dotted capability (`fs.read` → `/app/fs/read`).
#[must_use]
pub fn json_pointer_for(capability: &str) -> String {
    if matches!(capability, capability::DIALOG | capability::MENU) {
        return "/app/system".to_owned();
    }
    if capability.is_empty() {
        return "/app".to_owned();
    }
    let mut pointer = String::from("/app");
    for segment in capability.split('.') {
        pointer.push('/');
        pointer.push_str(segment);
    }
    pointer
}

/// The one `app.system` literal that grants the native dialog or menu capability.
fn system_literal(capability: &str) -> &'static str {
    if capability == capability::DIALOG {
        "dialog"
    } else {
        "menu"
    }
}

/// Parses a `keld.permissions.jsonc` document (JSON with `//` and `/* */`).
///
/// # Errors
///
/// Returns [`ManifestError::TooLarge`] when `text` exceeds 64 KiB, or
/// [`ManifestError::Parse`] when the comment-stripped text is ambiguous,
/// malformed, not a JSON object, or contains an invalid/misplaced explicit
/// security-profile declaration. Returns [`ManifestError::InvalidAuthScope`]
/// for auth issuer grants containing `**` or C0/DEL/C1 controls.
pub fn parse_manifest(text: &str) -> Result<PermissionsManifest, ManifestError> {
    ensure_manifest_size(text.len(), None)?;
    parse_manifest_at(text, None)
}

fn open_regular_manifest(path: &Path) -> io::Result<File> {
    let require_regular = |metadata: std::fs::Metadata| {
        if metadata.is_file() {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "permissions manifest must be a regular file",
            ))
        }
    };
    // Preserve path resolution and the missing-file result. Reject known
    // special inputs before open, then qualify the actual handle before read.
    require_regular(std::fs::metadata(path)?)?;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // A replacement between metadata and open must not wait for a writer.
        options.custom_flags(nix::fcntl::OFlag::O_NONBLOCK.bits());
    }
    let file = options.open(path)?;
    require_regular(file.metadata()?)?;
    Ok(file)
}

/// Reads and parses `keld.permissions.jsonc` from `path`.
///
/// # Errors
///
/// Returns [`ManifestError::NotFound`] when the file is missing,
/// [`ManifestError::Read`] on other I/O/encoding errors,
/// [`ManifestError::TooLarge`] above 64 KiB, or [`ManifestError::Parse`] when
/// the contents are ambiguous or malformed JSONC, or
/// [`ManifestError::InvalidAuthScope`] for malformed auth issuer grants.
pub fn load_manifest(path: &Path) -> Result<PermissionsManifest, ManifestError> {
    let file = open_regular_manifest(path).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            ManifestError::NotFound {
                path: path.to_path_buf(),
            }
        } else {
            ManifestError::Read {
                path: path.to_path_buf(),
                detail: e.to_string(),
            }
        }
    })?;
    let bytes = read_manifest_bytes(file, path)?;
    let text = String::from_utf8(bytes).map_err(|error| ManifestError::Read {
        path: path.to_path_buf(),
        detail: error.to_string(),
    })?;
    parse_manifest_at(&text, Some(path))
}

/// Captures permissions-manifest bytes from an already selected reader.
///
/// The caller owns source selection, identity and containment checks. `path`
/// is used only in diagnostics and is never opened. This function applies the
/// shared manifest byte ceiling and returns one owned buffer; it does not
/// decode, parse or authorize its contents.
///
/// # Errors
///
/// Returns [`ManifestError::Read`] when reading fails or
/// [`ManifestError::TooLarge`] when the shared 64 KiB ceiling is exceeded.
pub fn read_manifest_bytes<R: Read>(reader: R, path: &Path) -> Result<Vec<u8>, ManifestError> {
    let mut bytes = Vec::with_capacity(MAX_MANIFEST_BYTES + 1);
    reader
        .take((MAX_MANIFEST_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| ManifestError::Read {
            path: path.to_path_buf(),
            detail: error.to_string(),
        })?;
    ensure_manifest_size(bytes.len(), Some(path))?;
    Ok(bytes)
}

fn ensure_manifest_size(length: usize, path: Option<&Path>) -> Result<(), ManifestError> {
    if length > MAX_MANIFEST_BYTES {
        return Err(ManifestError::TooLarge {
            path: path.map(Path::to_path_buf),
            max_bytes: MAX_MANIFEST_BYTES,
        });
    }
    Ok(())
}

fn parse_manifest_at(
    text: &str,
    path: Option<&Path>,
) -> Result<PermissionsManifest, ManifestError> {
    let stripped = strip_jsonc_comments(text).map_err(|detail| ManifestError::Parse {
        path: path.map(Path::to_path_buf),
        detail: detail.to_owned(),
    })?;
    let value = unique_json::parse(&stripped).map_err(|e| ManifestError::Parse {
        path: path.map(Path::to_path_buf),
        detail: e.to_string(),
    })?;
    manifest_profile::validate_root(&value).map_err(|detail| ManifestError::Parse {
        path: path.map(Path::to_path_buf),
        detail: detail.to_owned(),
    })?;
    window_csp::validate_structure(&value).map_err(|detail| ManifestError::Parse {
        path: path.map(Path::to_path_buf),
        detail: detail.to_owned(),
    })?;
    let manifest: PermissionsManifest =
        serde_json::from_value(value).map_err(|e| ManifestError::Parse {
            path: path.map(Path::to_path_buf),
            detail: e.to_string(),
        })?;
    window_csp::validate_keys(&manifest.windows).map_err(|detail| ManifestError::Parse {
        path: path.map(Path::to_path_buf),
        detail,
    })?;
    for capability in [capability::AUTH_BEGIN, capability::AUTH_TOKEN] {
        let Some(scopes) = grant_node(&manifest, capability).and_then(Value::as_array) else {
            continue;
        };
        if scopes.iter().filter_map(Value::as_str).any(|scope| {
            scope.contains("**")
                || scope
                    .chars()
                    .any(|character| matches!(character, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}'))
        }) {
            return Err(ManifestError::InvalidAuthScope {
                path: path.map(Path::to_path_buf),
                capability: capability.to_owned(),
            });
        }
    }
    Ok(manifest)
}

/// Default-deny check of `operation` (capability id, e.g. `fs.read`) against `path`.
///
/// `principal` is required so callers cannot apply `app` scopes by omitting
/// identity. v0 implements [`Principal::AppProcess`] grants only; any other
/// principal is [`DenyReason::NotAppProcess`] (`KELD-GUARD006`) even when the
/// path is in scope for `app`. That check runs before grant lookup so an empty
/// manifest cannot collapse into "add a grant at `/app/…`".
///
/// v0 matching: exact string, or a pattern ending in `/**` (the prefix itself
/// or `prefix/` + remainder). A `..` path segment is always out of scope.
/// `$VARS` are matched literally.
///
/// Two rules keep a `/**` grant from handing over an authority. A grant that
/// names only a scheme, separators and ASCII whitespace (`"https://**"`,
/// `"https:/**"`,
/// `"https:///**"`, `"file:///**"`) matches nothing; and the prefix then matches
/// only at a literal `/`, so `"https://api.example.com/**"` keeps its origin
/// subtree while denying the longer authority `api.example.com.evil.test`.
/// A `C:/**` Windows drive glob keeps working — a single character before the
/// colon is a drive, not a scheme — but the doubled-separator spellings
/// `C://**` and `C:///**` do carry separators and are refused, so "path scopes
/// are untouched" would be too strong. This is not URL normalization, and a
/// schemeless `//host/x` is matched as a path; `docs/architecture/03-security.md`
/// §2 carries the residual list.
///
/// The `Allow` path does not allocate (`json_pointer_for` and `Vec` are deny-only).
#[must_use]
pub fn evaluate(
    manifest: &PermissionsManifest,
    principal: Principal,
    operation: &str,
    path: &str,
) -> Decision {
    if principal != Principal::AppProcess {
        return Decision::Deny(DenyReason::NotAppProcess { principal });
    }
    if matches!(operation, capability::DIALOG | capability::MENU) {
        let literal = system_literal(operation);
        let Some(items) = manifest.app.get("system").and_then(Value::as_array) else {
            return deny_not_granted(operation, path);
        };
        // The approved original menu/dialog grant is a resource-less,
        // deduplicated exact-literal list. Malformed or mixed inputs cannot
        // become wildcards or a generic native capability namespace.
        if items.is_empty() || items.len() > 2 || path != literal {
            return deny_not_granted(operation, path);
        }
        for (index, item) in items.iter().enumerate() {
            let Some(value) = item.as_str() else {
                return deny_not_granted(operation, path);
            };
            if !matches!(value, "dialog" | "menu")
                || items[..index]
                    .iter()
                    .any(|prior| prior.as_str() == Some(value))
            {
                return deny_not_granted(operation, path);
            }
        }
        return items
            .iter()
            .position(|item| item.as_str() == Some(literal))
            .map_or_else(
                || deny_not_granted(operation, path),
                |grant_index| Decision::Allow(ScopePermit { grant_index }),
            );
    }
    let Some(node) = grant_node(manifest, operation) else {
        return deny_not_granted(operation, path);
    };
    let Some(arr) = node.as_array() else {
        return deny_not_granted(operation, path);
    };
    if arr.is_empty() || arr.iter().any(|value| !value.is_string()) {
        return deny_not_granted(operation, path);
    }
    if path_has_dotdot(path) {
        return deny_out_of_scope(operation, path, arr);
    }
    let Some(grant_index) = arr.iter().position(|value| {
        value
            .as_str()
            .is_some_and(|scope| path_in_scope(path, scope))
    }) else {
        return deny_out_of_scope(operation, path, arr);
    };
    Decision::Allow(ScopePermit { grant_index })
}

/// Returns the validated filesystem scopes for `fs.read` or `fs.write`.
///
/// Missing capabilities produce an empty iterator. Duplicate, excessive,
/// malformed, relative, variable-bearing, or unsupported namespace scopes fail
/// before the native broker opens any resource.
///
/// # Errors
///
/// Returns [`ScopeSetError`] when the capability is not a filesystem operation
/// or its declared scope set is not serviceable by the retained broker.
pub fn path_scopes<'manifest>(
    manifest: &'manifest PermissionsManifest,
    operation: &str,
) -> Result<PathScopes<'manifest>, ScopeSetError> {
    if !is_filesystem_capability(operation) {
        return Err(ScopeSetError::InvalidPath {
            grant_index: 0,
            detail: format!("`{operation}` is not a filesystem capability"),
        });
    }
    let Some(node) = grant_node(manifest, operation) else {
        return Ok(PathScopes {
            scopes: Vec::new().into_iter(),
        });
    };
    let Some(values) = node.as_array() else {
        return Err(ScopeSetError::InvalidPath {
            grant_index: 0,
            detail: "capability must be an array of path strings".to_owned(),
        });
    };
    if values.len() > MAX_PATH_SCOPES {
        return Err(ScopeSetError::TooMany {
            actual: values.len(),
            maximum: MAX_PATH_SCOPES,
        });
    }

    let mut scopes = Vec::with_capacity(values.len());
    for (grant_index, value) in values.iter().enumerate() {
        let Some(pattern) = value.as_str() else {
            return Err(ScopeSetError::InvalidPath {
                grant_index,
                detail: "scope must be a string".to_owned(),
            });
        };
        if let Some(first_index) = scopes
            .iter()
            .find(|scope: &&PathScope<'_>| scope.pattern == pattern)
            .map(|scope| scope.grant_index)
        {
            return Err(ScopeSetError::Duplicate {
                first_index,
                duplicate_index: grant_index,
            });
        }
        if pattern.contains('$') {
            return Err(ScopeSetError::InvalidPath {
                grant_index,
                detail: "unexpanded `$VAR` scopes are not serviceable".to_owned(),
            });
        }
        let (path, kind) = if let Some(root) = pattern.strip_suffix("/**") {
            let root = if root.is_empty() { "/" } else { root };
            (root, PathScopeKind::Subtree)
        } else {
            (pattern, PathScopeKind::Exact)
        };
        #[cfg(windows)]
        let service_path = if kind == PathScopeKind::Subtree
            && path.len() == 2
            && path.as_bytes()[0].is_ascii_uppercase()
            && path.as_bytes()[1] == b':'
        {
            format!("{path}/")
        } else {
            path.to_owned()
        };
        #[cfg(not(windows))]
        let service_path = path;
        #[cfg(windows)]
        let validation = validate_fs_path(&service_path);
        #[cfg(not(windows))]
        let validation = validate_fs_path(service_path);
        validation.map_err(|detail| ScopeSetError::InvalidPath {
            grant_index,
            detail,
        })?;
        if kind == PathScopeKind::Exact && is_fs_root(path) {
            return Err(ScopeSetError::InvalidPath {
                grant_index,
                detail: "an exact scope must name a final file component".to_owned(),
            });
        }
        scopes.push(PathScope {
            grant_index,
            pattern,
            kind,
        });
    }
    Ok(PathScopes {
        scopes: scopes.into_iter(),
    })
}

/// Validates one normal filesystem component using the guard-owned grammar.
///
/// Native traversal uses this for components introduced by link expansion so
/// the broker cannot diverge from scope/request spelling rules.
/// On Windows, this includes Win32-forbidden punctuation/control characters,
/// reserved device names, and trailing dot/space. Tilde remains serviceable for
/// filesystem paths; the package-only prohibition belongs to
/// [`validate_windows_package_component`].
///
/// # Errors
///
/// Returns a developer-facing reason when the component is empty, special, or
/// reserved on the current platform.
pub fn validate_fs_component(component: &str) -> Result<(), String> {
    validate_portable_component(component)?;
    #[cfg(windows)]
    validate_windows_component(component)?;
    Ok(())
}

/// Validates one path component for the first Windows package cell.
///
/// This applies Windows package spelling rules on every host, so archive
/// validation is deterministic even when run on Linux or macOS. Ordinary
/// filesystem paths use [`validate_fs_component`] and retain valid tilde names.
/// This check is lexical and does not resolve short-name aliases.
///
/// # Errors
///
/// Returns a developer-facing reason when the component is not portable, is
/// not a serviceable Win32 name, or contains the package-forbidden tilde.
pub fn validate_windows_package_component(component: &str) -> Result<(), String> {
    validate_portable_component(component)?;
    validate_windows_component(component)?;
    if component.contains('~') {
        return Err("Windows package components cannot contain tilde".to_owned());
    }
    Ok(())
}

#[cfg(windows)]
fn utf16(text: &str) -> Result<Vec<u16>, String> {
    let count = text.encode_utf16().count();
    let mut encoded = Vec::new();
    encoded
        .try_reserve_exact(count)
        .map_err(|_| "cannot allocate Windows package path buffer".to_owned())?;
    encoded.extend(text.encode_utf16());
    Ok(encoded)
}

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "FFI is limited to a checked Win32 NLS call on owned buffers below"
)]
fn ensure_nfc(component: &str) -> Result<(), String> {
    use windows_sys::Win32::Globalization::{NormalizationC, NormalizeString};

    let source = utf16(component)?;
    let source_len = i32::try_from(source.len())
        .map_err(|_| "Windows package component is too long".to_owned())?;
    // This is an equality check, not a normalizing transformation. An already
    // NFC input is unchanged and fits exactly its own UTF16 length. A longer
    // normalized output is already a refusal, so no OS-sized allocation/retry
    // is needed. The source and destination capacities are both input-bounded.
    let mut normalized = Vec::new();
    normalized
        .try_reserve_exact(source.len())
        .map_err(|_| "cannot allocate Windows normalization buffer".to_owned())?;
    normalized.resize(source.len(), 0);
    // SAFETY: both owned buffers contain source_len initialized UTF16 units;
    // source_len was checked as i32. Win32 receives the exact destination bound,
    // retains neither pointer, and reports insufficient space as a failure.
    // https://learn.microsoft.com/windows/win32/api/winnls/nf-winnls-normalizestring
    let written = unsafe {
        NormalizeString(
            NormalizationC,
            source.as_ptr(),
            source_len,
            normalized.as_mut_ptr(),
            source_len,
        )
    };
    if written <= 0 || written > source_len {
        return Err("Windows NormalizationC check failed".to_owned());
    }
    let written_units = usize::try_from(written)
        .map_err(|_| "Windows normalized size is out of range".to_owned())?;
    if normalized[..written_units] != source {
        return Err("Windows package component is not in NormalizationC form".to_owned());
    }
    Ok(())
}

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "FFI is limited to a checked Win32 ordinal NLS call on owned buffers below"
)]
fn ordinal_order(left: &[u16], right: &[u16]) -> Result<std::cmp::Ordering, ()> {
    use std::cmp::Ordering;
    use windows_sys::Win32::Globalization::{
        CSTR_EQUAL, CSTR_GREATER_THAN, CSTR_LESS_THAN, CompareStringOrdinal,
    };
    let left_len = i32::try_from(left.len()).map_err(|_| ())?;
    let right_len = i32::try_from(right.len()).map_err(|_| ())?;
    // SAFETY: both pointers refer to live UTF-16 buffers for the checked
    // lengths, and TRUE requests the specified ordinal case-insensitive form.
    match unsafe { CompareStringOrdinal(left.as_ptr(), left_len, right.as_ptr(), right_len, 1) } {
        CSTR_LESS_THAN => Ok(Ordering::Less),
        CSTR_EQUAL => Ok(Ordering::Equal),
        CSTR_GREATER_THAN => Ok(Ordering::Greater),
        _ => Err(()),
    }
}

/// Compares validated NFC Windows filename components with ordinal ignore-case semantics.
///
/// This is a lexical comparison, not evidence of filesystem object identity.
///
/// # Errors
/// Refuses invalid or non-NFC components and Windows NLS failures.
#[cfg(windows)]
pub fn windows_package_components_equal(left: &str, right: &str) -> Result<bool, String> {
    for component in [left, right] {
        validate_windows_package_component(component)?;
        ensure_nfc(component)?;
    }
    let left = utf16(left)?;
    let right = utf16(right)?;
    ordinal_order(&left, &right)
        .map(|order| order == std::cmp::Ordering::Equal)
        .map_err(|()| "Windows ordinal package path comparison failed".to_owned())
}

/// Validates the namespace of a Windows v0 package archive.
///
/// Every slash-separated component must pass [`validate_windows_package_component`]
/// and already be in Windows `NormalizationC` form. Complete relative paths must
/// also be unique under Windows ordinal case-insensitive comparison.
///
/// This function is available only on Windows because these decisions are made
/// by the Windows NLS APIs, not by a portable approximation.
///
/// # Errors
///
/// Returns a refusal for an invalid path, non-NFC component, case-insensitive
/// path collision, or Windows API/allocation failure.
#[cfg(windows)]
pub fn validate_windows_package_paths(paths: &[&str]) -> Result<(), String> {
    validate_windows_namespace(paths, Some(100), false)
}

/// Validates Windows graph-path components and ordinal namespace uniqueness.
///
/// The graph owner must first enforce its own path, component-count, file-count,
/// and byte bounds. This operation does not establish filesystem identity.
///
/// # Errors
/// Refuses invalid or non-NFC components, ordinal collisions, or NLS failures.
#[cfg(windows)]
pub fn validate_windows_graph_namespace(paths: &[&str]) -> Result<(), String> {
    validate_windows_namespace(paths, None, true)
}

#[cfg(windows)]
fn validate_windows_namespace(
    paths: &[&str],
    archive_limit: Option<usize>,
    reject_prefix_aliases: bool,
) -> Result<(), String> {
    use std::cmp::Ordering;
    let mut encoded_paths = Vec::new();
    encoded_paths
        .try_reserve_exact(paths.len())
        .map_err(|_| "cannot allocate Windows package path set".to_owned())?;
    for path in paths {
        if archive_limit.is_some_and(|maximum| {
            path.is_empty() || path.len() > maximum || path.starts_with('/') || path.ends_with('/')
        }) {
            return Err("Windows package path is empty, absolute, or exceeds 100 bytes".to_owned());
        }
        for component in path.split('/') {
            validate_windows_package_component(component)?;
            ensure_nfc(component)?;
        }
        encoded_paths.push(utf16(path)?);
    }

    let mut comparison_failed = false;
    encoded_paths.sort_by(|left, right| {
        if let Ok(order) = ordinal_order(left, right) {
            order
        } else {
            comparison_failed = true;
            Ordering::Equal
        }
    });
    if comparison_failed {
        return Err("Windows ordinal package path comparison failed".to_owned());
    }
    for pair in encoded_paths.windows(2) {
        if ordinal_order(&pair[0], &pair[1])
            .map_err(|()| "Windows ordinal package path comparison failed".to_owned())?
            == Ordering::Equal
        {
            return Err("Windows package paths collide ordinally".to_owned());
        }
        if reject_prefix_aliases {
            let separator = u16::from(b'/');
            for (left, right) in pair[0]
                .split(|unit| *unit == separator)
                .zip(pair[1].split(|unit| *unit == separator))
            {
                let order = ordinal_order(left, right)
                    .map_err(|()| "Windows ordinal package path comparison failed".to_owned())?;
                if order != Ordering::Equal {
                    break;
                }
                if left != right {
                    return Err("Windows graph path components collide ordinally".to_owned());
                }
            }
        }
    }
    Ok(())
}

fn validate_portable_component(component: &str) -> Result<(), String> {
    if component.is_empty() || matches!(component, "." | "..") {
        return Err("empty, `.` and `..` components are not normal names".to_owned());
    }
    if component.contains(['\0', '/', '\\']) {
        return Err("components cannot contain NUL or a path separator".to_owned());
    }
    Ok(())
}

fn is_filesystem_capability(operation: &str) -> bool {
    matches!(operation, capability::FS_READ | capability::FS_WRITE)
}

fn is_fs_root(path: &str) -> bool {
    #[cfg(windows)]
    {
        path.len() == 3 && path.as_bytes()[1..] == *b":/"
    }
    #[cfg(not(windows))]
    {
        path == "/"
    }
}

fn validate_fs_path(path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Err("path is empty".to_owned());
    }
    if path.contains(['\0', '\\']) {
        return Err("path contains NUL or a non-portable backslash separator".to_owned());
    }
    #[cfg(windows)]
    let remainder = {
        let bytes = path.as_bytes();
        if bytes.len() < 3 || !bytes[0].is_ascii_uppercase() || bytes[1] != b':' || bytes[2] != b'/'
        {
            return Err("path must begin with an uppercase drive and `:/`".to_owned());
        }
        &path[3..]
    };
    #[cfg(not(windows))]
    let remainder = path
        .strip_prefix('/')
        .ok_or_else(|| "path must be absolute".to_owned())?;

    if remainder.is_empty() {
        return Ok(());
    }
    for component in remainder.split('/') {
        validate_fs_component(component)?;
    }
    Ok(())
}

fn validate_windows_component(component: &str) -> Result<(), String> {
    if component.contains(':') {
        return Err("alternate data streams are not serviceable".to_owned());
    }
    if component.contains(['<', '>', '"', '|', '?', '*'])
        || component
            .chars()
            .any(|character| ('\u{1}'..='\u{1f}').contains(&character))
    {
        return Err("Windows components contain forbidden characters".to_owned());
    }
    if component.ends_with(['.', ' ']) {
        return Err("Windows components cannot end with dot or space".to_owned());
    }
    let basename = component.split('.').next().unwrap_or(component);
    if is_windows_reserved_basename(basename) {
        return Err("Windows reserved device basename is not serviceable".to_owned());
    }
    Ok(())
}

fn is_windows_reserved_basename(basename: &str) -> bool {
    ["CON", "PRN", "AUX", "NUL"]
        .iter()
        .any(|reserved| basename.eq_ignore_ascii_case(reserved))
        || ["COM", "LPT"].iter().any(|prefix| {
            strip_ascii_prefix(basename, prefix).is_some_and(|suffix| {
                matches!(
                    suffix,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        })
}

fn strip_ascii_prefix<'text>(text: &'text str, prefix: &str) -> Option<&'text str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}

fn grant_node<'a>(manifest: &'a PermissionsManifest, capability: &str) -> Option<&'a Value> {
    if capability.is_empty() {
        return None;
    }
    let mut segments = capability.split('.');
    let first = segments.next()?;
    let mut node = manifest.app.get(first)?;
    for segment in segments {
        node = node.as_object()?.get(segment)?;
    }
    Some(node)
}

fn deny_not_granted(operation: &str, path: &str) -> Decision {
    Decision::Deny(DenyReason::NotGranted {
        capability: operation.to_owned(),
        json_pointer: json_pointer_for(operation),
        requested: path.to_owned(),
    })
}

fn deny_out_of_scope(operation: &str, path: &str, arr: &[Value]) -> Decision {
    let scopes: Vec<&str> = arr.iter().filter_map(Value::as_str).collect();
    Decision::Deny(DenyReason::OutOfScope {
        capability: operation.to_owned(),
        scope: scopes.join(", "),
        json_pointer: json_pointer_for(operation),
        requested: path.to_owned(),
    })
}

fn path_has_dotdot(path: &str) -> bool {
    path.split(['/', '\\']).any(|segment| segment == "..")
}

/// Whether `prefix` names a scheme and separators but no destination — the
/// `https:`, `https:/`, `https://`, `https:///`, `file:///` … family.
///
/// Such a grant leaves the authority entirely to the caller, and which spelling
/// actually reaches a host cannot be recovered from the resource: `https:/host`
/// carries no `//`, so RFC 3986 §3.2 sees a path and an authority rule keyed on
/// `://` never fires, yet WHATWG URL parsing — what a browser, `fetch` and a
/// webview do — still reads `host` out of it. Refusing the *grant* closes those
/// spellings together instead of chasing that divergence per resource. The
/// separator set follows the same source: `/` and `\` are interchangeable for a
/// special scheme, and tab/LF/CR are stripped from a URL before parsing. The
/// implementation is deliberately wider than that citation — it takes any ASCII
/// whitespace — because over-refusing a grant that names nothing costs nothing.
///
/// Two shapes are deliberately **not** treated as a scheme, because reading them
/// as one would silently disarm an ordinary path grant:
///
/// - anything with a path separator before the colon. RFC 3986 §3.1 anchors a
///   scheme at the start of the reference, so `$APPDATA/cache/https:` names a
///   directory, `/srv/backup:` names one too, and `\\?\C:` names a drive behind a
///   Windows device prefix. (Separately, and predating this rule: the `/**`
///   suffix and the anchor byte are both forward-slash. A grant may contain
///   backslashes — `C:\Users/**` strips fine — but the *resource* must present
///   `/` at the grant boundary, so an all-backslash path such as the
///   `\\?\C:\Users\x` that `fs::canonicalize` returns matches only at the
///   root node, never below it. Spelling the grant with `/` does not change
///   that; it is a matcher limitation, not a remedy.)
/// - a bare `X:` — a drive root, so `C:/**` keeps covering the drive. The
///   exemption stops there: `X:/` and `X://` carry separators, so `a://**` is
///   refused like any other scheme glob. What remains is that `C:/**` and
///   `a:/**` are the same *shape*, so a one-letter scheme's `X:/**` is a path
///   glob; `docs/architecture/03-security.md` §2 records that, and the wider
///   `X://**` and every multi-letter scheme are closed.
fn names_no_destination(prefix: &str) -> bool {
    let Some(colon) = prefix.find(':') else {
        return false;
    };
    if prefix
        .bytes()
        .take(colon)
        .any(|byte| byte == b'/' || byte == b'\\')
    {
        return false;
    }
    if !prefix
        .bytes()
        .skip(colon + 1)
        .all(|byte| byte == b'/' || byte == b'\\' || byte.is_ascii_whitespace())
    {
        return false;
    }
    // A bare drive root (`C:`) still names a destination; `C:/` and `C://` do not.
    colon != 1 || prefix.len() > colon + 1
}

fn path_in_scope(path: &str, pattern: &str) -> bool {
    let Some(prefix) = pattern.strip_suffix("/**") else {
        return path == pattern;
    };
    // A prefix grant covers what lies *below* the node it names, so it has to
    // name one. Stripping `/**` off a scheme-qualified pattern can leave only a
    // scheme and separators, at which point the caller picks the authority.
    if names_no_destination(prefix) {
        return false;
    }
    if path == prefix {
        return true;
    }
    // The separator is what stops a longer sibling authority (or directory)
    // riding the grant: `https://api.example.com/**` requires a `/` exactly
    // where the grant ends, so `api.example.com.evil.test` never matches.
    path.starts_with(prefix) && path.as_bytes().get(prefix.len()) == Some(&b'/')
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    struct CountingReader {
        remaining: usize,
        bytes_read: Rc<Cell<usize>>,
    }

    impl Read for CountingReader {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let count = buffer.len().min(self.remaining);
            buffer[..count].fill(b' ');
            self.remaining -= count;
            self.bytes_read.set(self.bytes_read.get() + count);
            Ok(count)
        }
    }

    #[test]
    fn bounded_reader_stops_after_limit_plus_one_byte() {
        let bytes_read = Rc::new(Cell::new(0));
        let reader = CountingReader {
            remaining: MAX_MANIFEST_BYTES * 16,
            bytes_read: Rc::clone(&bytes_read),
        };
        let path = Path::new("keld.permissions.jsonc");
        let error = read_manifest_bytes(reader, path).expect_err("oversize input must fail");
        assert!(matches!(error, ManifestError::TooLarge { .. }), "{error}");
        assert_eq!(
            bytes_read.get(),
            MAX_MANIFEST_BYTES + 1,
            "the reader must not consume the rest of an oversized source"
        );
        assert_eq!(error.code(), "KELD-GUARD017");
        assert!(error.to_string().contains("Reduce the manifest"), "{error}");
    }

    #[test]
    fn manifest_byte_capture_keeps_exact_bytes_without_parsing_or_opening_path() {
        let source = [0xff, 0x00, b'{', b'/', b'*', b'\n'];
        let captured = read_manifest_bytes(
            source.as_slice(),
            Path::new("missing-diagnostics-only/keld.permissions.jsonc"),
        )
        .expect("byte capture must not parse or open its diagnostics path");
        assert_eq!(captured, source);
    }

    #[test]
    fn manifest_byte_capture_accepts_empty_and_exact_ceiling() {
        let path = Path::new("keld.permissions.jsonc");
        assert_eq!(
            read_manifest_bytes(&[][..], path).expect("empty capture is valid before parsing"),
            Vec::<u8>::new()
        );
        let source = vec![0xff; MAX_MANIFEST_BYTES];
        assert_eq!(
            read_manifest_bytes(source.as_slice(), path).expect("exact byte ceiling"),
            source
        );
    }

    #[test]
    fn manifest_byte_capture_retains_reader_failure_detail_and_fix() {
        struct FailingReader;

        impl Read for FailingReader {
            fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("retained source read failed"))
            }
        }

        let path = Path::new("selected/keld.permissions.jsonc");
        let error = read_manifest_bytes(FailingReader, path).expect_err("failed source reader");
        assert_eq!(error.code(), "KELD-GUARD004");
        assert!(error.to_string().contains("retained source read failed"));
        assert!(
            error
                .to_string()
                .contains("Check the path exists and is readable.")
        );
        assert!(matches!(error, ManifestError::Read { path: actual, .. } if actual == path));
    }

    #[test]
    fn deny_reasons_render_actionable_text() {
        let not_granted = DenyReason::NotGranted {
            capability: "fs.read".to_owned(),
            json_pointer: "/app/fs/read".to_owned(),
            requested: "$DOCUMENTS/notes.txt".to_owned(),
        };
        let not_granted_msg = not_granted.to_string();
        assert!(
            not_granted_msg.contains("KELD-GUARD001"),
            "{not_granted_msg}"
        );
        assert!(
            not_granted_msg.contains("/app/fs/read"),
            "{not_granted_msg}"
        );
        assert!(
            not_granted_msg.contains("$DOCUMENTS/notes.txt"),
            "{not_granted_msg}"
        );
        assert_eq!(
            not_granted.fix(),
            "Append \"$DOCUMENTS/notes.txt\" to `/app/fs/read` in keld.permissions.jsonc."
        );

        let reason = DenyReason::OutOfScope {
            capability: "fs.read".to_owned(),
            scope: "$APPDATA/**".to_owned(),
            json_pointer: "/app/fs/read".to_owned(),
            requested: "$DOCUMENTS/notes.txt".to_owned(),
        };
        assert_eq!(
            reason.to_string(),
            "KELD-GUARD002: capability `fs.read` denied by scope `$APPDATA/**`. \
             Widen `/app/fs/read` in keld.permissions.jsonc so it includes `$DOCUMENTS/notes.txt`."
        );

        let channel = DenyReason::ChannelForbidden {
            channel: "fs.readScoped".to_owned(),
        };
        let channel_msg = channel.to_string();
        assert!(channel_msg.contains("KELD-GUARD003"), "{channel_msg}");
        assert!(
            channel_msg.contains("keld.permissions.jsonc"),
            "{channel_msg}"
        );

        let webview = Principal::Webview {
            id: 1,
            generation: 1,
        };
        let not_app = DenyReason::NotAppProcess { principal: webview };
        let not_app_msg = not_app.to_string();
        assert!(not_app_msg.contains("KELD-GUARD006"), "{not_app_msg}");
        assert!(not_app_msg.contains("webview"), "{not_app_msg}");
        assert!(
            !not_app.fix().contains("/app/"),
            "must not recommend applying app scopes to a webview: {}",
            not_app.fix()
        );
        assert_eq!(not_app.code(), "KELD-GUARD006");
        assert_eq!(not_app.kind(), "not_app_process");

        let media = DenyReason::MediaPrincipalRequired {
            capability: "web.camera".to_owned(),
            presented: Some(Principal::AppProcess),
        };
        let media_msg = media.to_string();
        assert!(media_msg.contains("KELD-GUARD007"), "{media_msg}");
        assert!(media_msg.contains("web.camera"), "{media_msg}");
        assert!(media_msg.contains("app"), "{media_msg}");
        assert!(
            !media.fix().contains("/app/web"),
            "must not recommend applying app media grants: {}",
            media.fix()
        );
        assert_eq!(media.code(), "KELD-GUARD007");
        assert_eq!(media.kind(), "media_principal_required");
        let missing = DenyReason::MediaPrincipalRequired {
            capability: "web.microphone".to_owned(),
            presented: None,
        };
        assert!(missing.to_string().contains("none"), "{}", missing);
    }

    fn eval_app(manifest: &PermissionsManifest, operation: &str, path: &str) -> Decision {
        evaluate(manifest, Principal::AppProcess, operation, path)
    }

    #[test]
    fn windows_package_component_rejects_forbidden_punctuation() {
        for forbidden in ['<', '>', '"', '|', '?', '*', ':'] {
            let component = format!("prefix{forbidden}suffix");
            assert!(
                validate_windows_package_component(&component).is_err(),
                "Windows package component containing {forbidden:?} must be refused"
            );
        }
    }

    #[test]
    fn windows_package_component_rejects_c0_controls() {
        for code_point in 1..=0x1f {
            let control = char::from_u32(code_point).expect("valid control code point");
            let component = format!("prefix{control}suffix");
            assert!(
                validate_windows_package_component(&component).is_err(),
                "Windows package component containing U+{code_point:04X} must be refused"
            );
        }
    }

    #[test]
    fn windows_package_component_rejects_tilde() {
        for component in ["~leading", "middle~name", "trailing~"] {
            assert!(
                validate_windows_package_component(component).is_err(),
                "Windows package component {component:?} must be refused"
            );
        }
    }

    #[test]
    fn windows_package_component_keeps_valid_neighboring_characters() {
        for component in ["plain-name", "middle space", "valid\u{007f}name"] {
            assert!(
                validate_windows_package_component(component).is_ok(),
                "Windows package component {component:?} is outside the forbidden set"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_component_comparison_uses_existing_nfc_and_ordinal_owner() {
        assert_eq!(
            windows_package_components_equal("INDEX.HTML", "index.html"),
            Ok(true)
        );
        assert_eq!(
            windows_package_components_equal("index.html", "other.html"),
            Ok(false)
        );
        assert!(windows_package_components_equal("cafe\u{0301}", "caf\u{00e9}").is_err());
        assert!(windows_package_components_equal("name.", "name").is_err());
        assert!(windows_package_components_equal("name ", "name").is_err());
        let long = "a".repeat(101);
        assert_eq!(windows_package_components_equal(&long, &long), Ok(true));
        // The existing Windows path set is the NLS owner for this non-ASCII case;
        // the device-specific NTFS outcome remains a separate native oracle.
        let dotless = windows_package_components_equal("index.html", "\u{0131}ndex.html")
            .expect("ordinal comparison");
        assert_eq!(
            dotless,
            validate_windows_package_paths(&["index.html", "\u{0131}ndex.html"]).is_err()
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_graph_namespace_uses_ordinal_without_archive_length_limit() {
        let long_path = format!("{}/file.js", "a".repeat(101));
        assert!(validate_windows_package_paths(&[&long_path]).is_err());
        assert!(validate_windows_graph_namespace(&[&long_path]).is_ok());
        assert!(validate_windows_graph_namespace(&["A/file.js", "a/FILE.JS"]).is_err());
        assert!(validate_windows_graph_namespace(&["A/x.js", "a/y.js"]).is_err());
        assert!(validate_windows_package_paths(&["A/x.js", "a/y.js"]).is_ok());
        assert!(validate_windows_graph_namespace(&["a/cafe\u{0301}"]).is_err());
        for invalid in ["", "/absolute", "trailing/"] {
            assert!(
                validate_windows_graph_namespace(&[invalid]).is_err(),
                "{invalid}"
            );
        }
        assert!(validate_windows_graph_namespace(&["a/file.js", "a/other.js"]).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn windows_package_paths_require_nfc_components() {
        for name in [
            "plain.txt",
            "caf\u{00e9}.txt",
            "\u{ac00}.txt",
            "\u{1f642}.txt",
        ] {
            assert!(validate_windows_package_paths(&[name]).is_ok(), "{name}");
        }
        assert!(validate_windows_package_paths(&["assets/caf\u{00e9}.txt"]).is_ok());
        assert!(validate_windows_package_paths(&["assets/cafe\u{0301}.txt"]).is_err());
        // U+0344 normalizes to two code units. Refuse it without growing the
        // output buffer; its two-character NFC spelling remains admissible.
        assert!(validate_windows_package_paths(&["\u{0344}.txt"]).is_err());
        assert!(validate_windows_package_paths(&["\u{0308}\u{0301}.txt"]).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn windows_package_paths_reject_ordinal_case_aliases() {
        assert!(validate_windows_package_paths(&["Readme.txt", "README.txt"]).is_err());
        assert!(validate_windows_package_paths(&["Readme.txt", "Readme2.txt"]).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn windows_package_paths_enforce_ustar_name_boundary() {
        let exact = "a".repeat(100);
        let over = "a".repeat(101);
        assert!(validate_windows_package_paths(&[&exact]).is_ok());
        assert!(validate_windows_package_paths(&[&over]).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn windows_filesystem_scope_allows_tilde_component() {
        let manifest = parse_manifest(r#"{"app":{"fs":{"read":["C:/appdata/notes~1.txt"]}}}"#)
            .expect("manifest");
        assert!(path_scopes(&manifest, "fs.read").is_ok());
    }

    #[test]
    fn webview_principals_distinguish_generations() {
        let before = Principal::Webview {
            id: 7,
            generation: 1,
        };
        let after = Principal::Webview {
            id: 7,
            generation: 2,
        };
        assert_ne!(before, after);
    }

    #[test]
    fn missing_file_is_not_found() {
        let path = std::env::temp_dir()
            .join(format!("keld-guard-missing-{}-nope", std::process::id()))
            .join("keld.permissions.jsonc");
        let err = load_manifest(&path).expect_err("missing file must fail");
        assert!(matches!(err, ManifestError::NotFound { .. }), "{err:?}");
        let msg = err.to_string();
        assert!(msg.contains("KELD-GUARD004"), "{msg}");
        assert!(msg.contains("keld.permissions.jsonc"), "{msg}");
        assert!(msg.contains(&path.display().to_string()), "{msg}");
    }

    #[test]
    fn manifest_loader_rejects_directory_during_admission() {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR"));
        let error = load_manifest(directory).expect_err("directory cannot be a manifest");
        assert!(matches!(error, ManifestError::Read { detail, .. }
                if detail == "permissions manifest must be a regular file"));
    }

    fn auth_grant_manifest_text(operation: &str, entry: &str) -> String {
        serde_json::json!({
            "app": {"auth": {operation: ["https://issuer.example/valid", entry]}}
        })
        .to_string()
    }

    /// `AC9b` rejects the doubled wildcard anywhere in either auth grant list.
    #[test]
    fn auth_grants_reject_double_star_entries_at_parse() {
        for operation in ["begin", "token"] {
            for entry in [
                "**",
                "**https://issuer.example",
                "https://**",
                "https://issuer.example/**",
                "https://issuer.example/ten**ant",
                "https://issuer.example?realm=**",
            ] {
                let text = auth_grant_manifest_text(operation, entry);
                assert!(
                    parse_manifest(&text).is_err(),
                    "app.auth.{operation} accepted malformed issuer literal {entry:?}"
                );
            }
        }
    }

    /// D13's complete C0/DEL/C1 set is independent of a future validator.
    #[test]
    fn auth_grants_reject_all_c0_del_and_c1_controls_at_parse() {
        for operation in ["begin", "token"] {
            for scalar in (0_u32..=0x1f).chain(0x7f..=0x9f) {
                let control = char::from_u32(scalar).expect("specified control scalar");
                for entry in [
                    format!("{control}https://issuer.example"),
                    format!("https://issuer.example/{control}tenant"),
                    format!("https://issuer.example{control}"),
                ] {
                    let text = auth_grant_manifest_text(operation, &entry);
                    let decoded: Value = serde_json::from_str(&text).expect("valid fixture JSON");
                    assert_eq!(
                        decoded["app"]["auth"][operation][1].as_str(),
                        Some(entry.as_str()),
                        "the fixture must preserve the actual control scalar"
                    );
                    assert!(
                        parse_manifest(&text).is_err(),
                        "app.auth.{operation} accepted U+{scalar:04X} in {entry:?}"
                    );
                }
            }
        }
    }

    /// The public file loader must use the same malformed-auth rejection.
    #[test]
    fn auth_grants_reject_malformed_entries_at_load() {
        for operation in ["begin", "token"] {
            for (row, entry) in [
                "**",
                "https://issuer.example/ten**ant",
                "\u{0}unresolved",
                "https://issuer.example/\u{1f}",
                "https://issuer.example/\u{7f}",
                "https://issuer.example/\u{80}",
                "https://issuer.example/\u{9f}",
            ]
            .into_iter()
            .enumerate()
            {
                let root = std::env::temp_dir().join(format!(
                    "keld-guard-auth-load-{}-{operation}-{row}",
                    std::process::id()
                ));
                std::fs::create_dir(&root).expect("isolated auth manifest directory");
                let path = root.join("keld.permissions.jsonc");
                std::fs::write(&path, auth_grant_manifest_text(operation, entry))
                    .expect("write auth manifest fixture");
                let result = load_manifest(&path);
                std::fs::remove_file(&path).expect("remove auth manifest fixture");
                std::fs::remove_dir(&root).expect("remove auth manifest directory");
                let error = result.expect_err("malformed auth grant must fail file loading");
                assert!(
                    !matches!(
                        error,
                        ManifestError::NotFound { .. }
                            | ManifestError::Read { .. }
                            | ManifestError::TooLarge { .. }
                    ),
                    "the fixture must reach manifest validation: {error}"
                );
                let ManifestError::InvalidAuthScope {
                    path: error_path,
                    capability,
                } = &error
                else {
                    panic!("malformed auth grant has the wrong typed error: {error}");
                };
                assert_eq!(error_path.as_deref(), Some(path.as_path()));
                assert_eq!(capability, &format!("auth.{operation}"));
                assert_eq!(error.code(), "KELD-GUARD005");
                let message = error.to_string();
                assert!(
                    message.contains(&format!("/app/auth/{operation}")),
                    "{message}"
                );
                assert!(
                    message.contains("exact declared issuer literals"),
                    "{message}"
                );
                assert!(!message.chars().any(char::is_control), "{message:?}");
            }
        }
    }

    #[test]
    fn auth_literal_grants_keep_exact_matching_and_neighbor_capabilities() {
        let issuer = "https://login.microsoftonline.com/common";
        let manifest = parse_manifest(
            r#"{"app":{
                "auth":{"begin":["https://login.microsoftonline.com/common"],
                        "token":["https://login.microsoftonline.com/common"]},
                "fs":{"read":["$APPDATA/**"]},
                "net":{"connect":["https://api.example.com/**"]},
                "matcher":{"read":["**","literal\u0000tail"]}
            }}"#,
        )
        .expect("literal auth grants and other capabilities remain valid");
        for operation in ["auth.begin", "auth.token"] {
            assert!(matches!(
                eval_app(&manifest, operation, issuer),
                Decision::Allow(_)
            ));
            for neighbor in [
                "https://login.microsoftonline.com/common/",
                "HTTPS://login.microsoftonline.com/common",
                "https://login.microsoftonline.com/other",
            ] {
                assert!(
                    matches!(eval_app(&manifest, operation, neighbor), Decision::Deny(_)),
                    "{operation} must retain exact issuer matching: {neighbor}"
                );
            }
        }
        for (operation, resource) in [
            ("fs.read", "$APPDATA/cache/file"),
            ("net.connect", "https://api.example.com/v1"),
            ("matcher.read", "literal\u{0}tail"),
        ] {
            assert!(
                matches!(eval_app(&manifest, operation, resource), Decision::Allow(_)),
                "the auth-only load rule must preserve {operation} behavior"
            );
        }
    }

    #[test]
    fn auth_sentinel_validation_is_load_only_not_a_serde_type_invariant() {
        let text = r#"{"app":{"auth":{"token":["\u0000unresolved"]}}}"#;
        let error =
            parse_manifest(text).expect_err("the public load path must reject the sentinel");
        assert!(matches!(
            error,
            ManifestError::InvalidAuthScope { path: None, ref capability }
                if capability == "auth.token"
        ));
        let direct: PermissionsManifest = serde_json::from_str(text)
            .expect("the approved public serde bypass remains expressible");
        assert!(
            matches!(
                eval_app(&direct, "auth.token", "\u{0}unresolved"),
                Decision::Allow(_)
            ),
            "AC13(d) must independently defend Allow without a resolved session"
        );
    }

    #[test]
    fn empty_manifest_denies() {
        let manifest = parse_manifest("{}").expect("empty object");
        let decision = eval_app(&manifest, "fs.read", "$DOCUMENTS/notes.txt");
        match decision {
            Decision::Deny(reason) => {
                assert_eq!(reason.kind(), "not_granted");
                assert_eq!(reason.code(), "KELD-GUARD001");
                assert!(reason.fix().contains("/app/fs/read"), "{}", reason.fix());
            }
            Decision::Allow(_) => panic!("empty manifest must default-deny"),
        }
    }

    #[test]
    fn unknown_operation_is_not_granted() {
        let manifest =
            parse_manifest(r#"{"app":{"fs":{"read":["$APPDATA/**"]}}}"#).expect("manifest");
        let decision = eval_app(&manifest, "fs.write", "$APPDATA/x");
        match decision {
            Decision::Deny(DenyReason::NotGranted { capability, .. }) => {
                assert_eq!(capability, "fs.write");
            }
            other => panic!("expected NotGranted, got {other:?}"),
        }
    }

    #[test]
    fn path_outside_scope_is_denied() {
        let manifest =
            parse_manifest(r#"{"app":{"fs":{"read":["$APPDATA/**"]}}}"#).expect("manifest");
        let decision = eval_app(&manifest, "fs.read", "$DOCUMENTS/notes.txt");
        match decision {
            Decision::Deny(DenyReason::OutOfScope {
                scope, requested, ..
            }) => {
                assert!(scope.contains("$APPDATA/**"), "{scope}");
                assert_eq!(requested, "$DOCUMENTS/notes.txt");
            }
            other => panic!("expected OutOfScope, got {other:?}"),
        }
        let swallowed = eval_app(&manifest, "fs.read", "$APPDATAevil/x");
        assert!(
            matches!(swallowed, Decision::Deny(DenyReason::OutOfScope { .. })),
            "prefix without slash must not match /**: {swallowed:?}"
        );
        let traversal = eval_app(&manifest, "fs.read", "$APPDATA/../secret");
        assert!(
            matches!(traversal, Decision::Deny(DenyReason::OutOfScope { .. })),
            ".. segment must not ride a prefix grant: {traversal:?}"
        );
    }

    /// Regression, KEL-208: a `/**` suffix is a *path* prefix wildcard, and
    /// applying it to a URL scope left the caller holding the authority. Every
    /// spelling below strips to a prefix that is a scheme followed only by
    /// separators or ASCII whitespace — `"https://**"` to `"https:/"`,
    /// `"https:/**"` to `"https:"` — so the operator named no destination at
    /// all. Whitespace counts because a URL parser strips tab/LF/CR outright;
    /// the rule takes any ASCII whitespace, which is wider than that and only
    /// ever refuses more.
    ///
    /// The spellings are not interchangeable to a *resource* parser, which is
    /// why the grant is what gets refused: `https:/evil.example.com` carries no
    /// `//`, so RFC 3986 reads a path and an authority rule keyed on `://`
    /// never fires, yet WHATWG URL parsing — a browser, `fetch`, a webview —
    /// still reads the host out of it. Refusing the grant closes every
    /// spelling at once, including ones no rule here anticipates.
    ///
    /// `origin_rooted_url_grant_still_covers_its_own_subtree` and
    /// `a_windows_drive_glob_is_a_path_not_a_scheme` are the paired allows that
    /// fail if this test were ever satisfied by denying everything.
    #[test]
    fn url_scope_glob_must_not_delegate_the_authority() {
        for (manifest_text, requested) in [
            (
                r#"{"app":{"net":{"connect":["https://**"]}}}"#,
                "https://evil.example.com",
            ),
            (
                r#"{"app":{"net":{"connect":["https://**"]}}}"#,
                "https://evil.example.com/steal?token=1",
            ),
            // No `//` in the resource: an authority rule keyed on `://` cannot
            // see this one, but a real URL parser reads `evil.example.com`.
            (
                r#"{"app":{"net":{"connect":["https:/**"]}}}"#,
                "https:/evil.example.com",
            ),
            (
                r#"{"app":{"net":{"connect":["https:/**"]}}}"#,
                "https://evil.example.com",
            ),
            // Extra separators: WHATWG ignores the surplus for a special
            // scheme and still finds a host.
            (
                r#"{"app":{"net":{"connect":["https:///**"]}}}"#,
                "https:///evil.example.com",
            ),
            (
                r#"{"app":{"net":{"connect":["https:///**"]}}}"#,
                "https:////evil.example.com",
            ),
            (
                r#"{"app":{"net":{"connect":["wss://**"]}}}"#,
                "wss://attacker.example/ws",
            ),
            (
                r#"{"app":{"net":{"connect":["file://**"]}}}"#,
                "file:///etc/shadow",
            ),
            // The empty (local) authority is still an authority the grant does
            // not name; `file:///etc/**` below is how you name one.
            (
                r#"{"app":{"net":{"connect":["file:///**"]}}}"#,
                "file:///etc/shadow",
            ),
            // `-a` is not a valid RFC 3986 scheme (§3.1 requires a leading
            // ALPHA), so a rule keyed on scheme validity would skip it. This
            // rule is keyed on the grant naming nothing, so it does not.
            (
                r#"{"app":{"net":{"connect":["-a://**"]}}}"#,
                "-a://any.host/x",
            ),
            // `a+b-c.d` *is* a valid scheme — `ALPHA *( ALPHA / DIGIT / "+" /
            // "-" / "." )` — which is why it belongs here: the exotic but legal
            // spellings must be refused just like `https`.
            (
                r#"{"app":{"net":{"connect":["a+b-c.d://**"]}}}"#,
                "a+b-c.d://any.host/x",
            ),
            // `\` is interchangeable with `/` to a URL parser for a special
            // scheme, and tab/LF/CR are stripped from a URL before parsing, so
            // those spellings name no destination either.
            (
                r#"{"app":{"net":{"connect":["https:\\/**"]}}}"#,
                "https:\\/evil.example.com",
            ),
            (
                r#"{"app":{"net":{"connect":["https:\\\\/**"]}}}"#,
                "https:\\\\/evil.example.com",
            ),
            (
                r#"{"app":{"net":{"connect":["https:\t//**"]}}}"#,
                "https:\t//evil.example.com",
            ),
            (
                r#"{"app":{"net":{"connect":["https:\n//**"]}}}"#,
                "https:\n//evil.example.com",
            ),
            // A one-letter scheme gets the drive-letter exemption only for a
            // bare `X:`. `X://` carries separators, so it is refused like any
            // other scheme glob.
            (
                r#"{"app":{"net":{"connect":["a://**"]}}}"#,
                "a://evil.example.com",
            ),
            (
                r#"{"app":{"net":{"connect":["z:///**"]}}}"#,
                "z:///evil.example.com",
            ),
        ] {
            let manifest = parse_manifest(manifest_text).expect("manifest");
            let decision = eval_app(&manifest, "net.connect", requested);
            assert!(
                matches!(decision, Decision::Deny(DenyReason::OutOfScope { .. })),
                "{manifest_text} must not authorize the unnamed authority in \
                 {requested}: {decision:?}"
            );
        }
    }

    /// A grant may still name an authority and own everything under it. This is
    /// a paired allow for `url_scope_glob_must_not_delegate_the_authority`; a
    /// matcher that refused every scheme-qualified grant would pass that test
    /// and fail this one.
    #[test]
    fn origin_rooted_url_grant_still_covers_its_own_subtree() {
        let manifest = parse_manifest(
            r#"{"app":{"net":{"connect":["https://api.myapp.com/**","file:///etc/**"]}}}"#,
        )
        .expect("manifest");
        for requested in [
            "https://api.myapp.com/v1",
            "https://api.myapp.com",
            // `file:///etc` names the empty authority *and* a path under it.
            "file:///etc/shadow",
        ] {
            assert!(
                matches!(
                    eval_app(&manifest, "net.connect", requested),
                    Decision::Allow(_)
                ),
                "a grant that names its authority still owns its subtree: {requested}"
            );
        }
        let sibling = eval_app(
            &manifest,
            "net.connect",
            "https://api.myapp.com.evil.test/v1",
        );
        assert!(
            matches!(sibling, Decision::Deny(DenyReason::OutOfScope { .. })),
            "a longer sibling authority must not ride the origin grant: {sibling:?}"
        );
    }

    /// `C:` is a valid RFC 3986 scheme *and* the usual Windows drive. Reading it
    /// as a scheme would classify `C://Users/app/x` — which Windows accepts — as
    /// a URI whose authority is `Users`, and a `C:/**` grant would stop covering
    /// it. A single character before the colon is therefore a drive letter.
    #[test]
    fn a_windows_drive_glob_is_a_path_not_a_scheme() {
        let manifest = parse_manifest(r#"{"app":{"matcher":{"read":["C:/**","d:/data/**"]}}}"#)
            .expect("manifest");
        for requested in ["C:/Users/app/x", "C://Users/app/x", "d:/data//cache/x"] {
            assert!(
                matches!(
                    eval_app(&manifest, "matcher.read", requested),
                    Decision::Allow(_)
                ),
                "a drive-letter grant keeps plain path semantics: {requested}"
            );
        }
        let outside = eval_app(&manifest, "matcher.read", "E:/other/x");
        assert!(
            matches!(outside, Decision::Deny(DenyReason::OutOfScope { .. })),
            "an ungranted drive is still out of scope: {outside:?}"
        );
    }

    /// The documented residual, pinned so it cannot drift in either direction.
    ///
    /// `C:/**` and `a:/**` are the same *shape* — one character, a colon, `/**`
    /// — so the drive-letter carve-out has to let both through, and a one-letter
    /// scheme's `X:/**` is therefore a path glob that *does* reach `a://host`.
    /// Architecture 03 §2 records it, alongside schemeless `/**` and `//**`, as
    /// a shape the guarantee does not cover.
    ///
    /// This test pins the *removal* direction: deleting the carve-out breaks
    /// every Windows drive-root grant and fails here. The *widening* direction
    /// is pinned by `url_scope_glob_must_not_delegate_the_authority` instead,
    /// because widening reopens `a://**`, which this test does not assert.
    #[test]
    fn a_one_letter_scheme_glob_is_a_path_glob_and_that_is_the_documented_residual() {
        let manifest =
            parse_manifest(r#"{"app":{"net":{"connect":["a:/**"]}}}"#).expect("manifest");
        assert!(
            matches!(
                eval_app(&manifest, "net.connect", "a://evil.example.com"),
                Decision::Allow(_)
            ),
            "a one-letter scheme is indistinguishable from a drive root, so it \n             stays a path glob — architecture 03 §2 records it as the residual"
        );
        // The moment the scheme is longer than one character the ambiguity is
        // gone, and the same shape is refused.
        let two = parse_manifest(r#"{"app":{"net":{"connect":["ab:/**"]}}}"#).expect("manifest");
        let denied = eval_app(&two, "net.connect", "ab://evil.example.com");
        assert!(
            matches!(denied, Decision::Deny(DenyReason::OutOfScope { .. })),
            "a multi-character scheme glob is closed: {denied:?}"
        );
    }

    /// A filesystem path may itself contain `://` — a cache entry named after a
    /// URL is the ordinary case — and it must keep the enclosing path grant.
    /// Denying it would be fail-closed and still wrong.
    ///
    /// The drive-rooted resources matter as much as the `$VAR` ones: once the
    /// host resolves `$APPDATA` (architecture 03 §2, destination), the resource
    /// a Windows caller presents *starts with a letter*, which is the shape a
    /// scheme check is most likely to misread.
    #[test]
    fn a_path_containing_a_scheme_separator_keeps_its_path_grant() {
        let manifest = parse_manifest(
            r#"{"app":{"matcher":{"read":["$APPDATA/**","/var/cache/**","C:/Users/me/AppData/**","cache/**"]}}}"#,
        )
        .expect("manifest");
        for requested in [
            "$APPDATA/cache/https://example.com/index.html",
            "$APPDATA/https://a",
            "/var/cache/wss://sync.example/y",
            "C:/Users/me/AppData/cache/https://example.com/index.html",
            "cache/https://example.com/index.html",
        ] {
            assert!(
                matches!(
                    eval_app(&manifest, "matcher.read", requested),
                    Decision::Allow(_)
                ),
                "an embedded `://` must not turn a path into a URI: {requested}"
            );
        }
        // The same manifest still denies a genuine scheme-qualified destination,
        // so the cases above are not passing because everything is allowed.
        let outside = eval_app(&manifest, "matcher.read", "https://example.com/index.html");
        assert!(
            matches!(outside, Decision::Deny(DenyReason::OutOfScope { .. })),
            "a real URI is still outside the path grants: {outside:?}"
        );
    }

    /// A colon that is not in scheme position must not disarm a grant. RFC 3986
    /// §3.1 anchors a scheme at the start of the reference, so a separator
    /// before the colon means there is no scheme: these name a directory or a
    /// drive. The `\\?\C:` device prefix is covered because a Windows path can
    /// legitimately carry a colon that is not a scheme; note this is the
    /// forward-slash spelling, since a backslash grant cannot glob at all.
    #[test]
    fn a_colon_outside_scheme_position_still_names_a_destination() {
        for (manifest_text, requested) in [
            (
                r#"{"app":{"matcher":{"read":["$APPDATA/cache/https:/**"]}}}"#,
                "$APPDATA/cache/https://example.com/index.html",
            ),
            (
                r#"{"app":{"matcher":{"read":["/srv/backup:/**"]}}}"#,
                "/srv/backup:/x",
            ),
            (r#"{"app":{"matcher":{"read":["/C:/**"]}}}"#, "/C:/Users/x"),
            (
                r#"{"app":{"matcher":{"read":["\\\\?\\C:/**"]}}}"#,
                "\\\\?\\C:/Users/x",
            ),
            (
                r#"{"app":{"matcher":{"read":["//?/C:/**"]}}}"#,
                "//?/C:/Users/x",
            ),
        ] {
            let manifest = parse_manifest(manifest_text).expect("manifest");
            assert!(
                matches!(
                    eval_app(&manifest, "matcher.read", requested),
                    Decision::Allow(_)
                ),
                "{manifest_text} names a destination and must still cover {requested}"
            );
        }
        // A grant whose colon *is* in scheme position stays refused, so the
        // cases above are not passing because the rule was switched off.
        let scheme =
            parse_manifest(r#"{"app":{"matcher":{"read":["https:/**"]}}}"#).expect("manifest");
        let denied = eval_app(&scheme, "matcher.read", "https:/evil.example.com");
        assert!(
            matches!(denied, Decision::Deny(DenyReason::OutOfScope { .. })),
            "a scheme-position colon is still refused: {denied:?}"
        );
    }

    #[test]
    fn allow_fails_if_deny_inverted() {
        let manifest =
            parse_manifest(r#"{"app":{"matcher":{"read":["$APPDATA/**"]}}}"#).expect("manifest");
        assert!(
            matches!(
                eval_app(&manifest, "matcher.read", "$APPDATA/notes.txt"),
                Decision::Allow(_)
            ),
            "in-scope path must allow — inverted deny/allow would fail this"
        );
        assert!(matches!(
            eval_app(&manifest, "matcher.read", "$APPDATA"),
            Decision::Allow(_)
        ));
        assert!(!matches!(
            eval_app(&manifest, "matcher.read", "$DOCUMENTS/notes.txt"),
            Decision::Allow(_)
        ));
    }

    #[test]
    fn jsonc_comments_still_parse() {
        let text = r#"
// line comment
{
  /* block comment */
  "app": {
    "matcher": { "read": ["https://example.com/**"] }
  }
}
"#;
        assert!(
            serde_json::from_str::<Value>(text).is_err(),
            "raw JSONC must not parse as JSON — otherwise this test cannot catch a missing stripper"
        );
        let manifest = parse_manifest(text).expect("jsonc with comments");
        assert!(
            matches!(
                eval_app(&manifest, "matcher.read", "https://example.com/x"),
                Decision::Allow(_)
            ),
            "https:// inside a string must survive comment stripping"
        );
    }

    /// The conformance fixture's escape-sensitive scopes must decode to the bytes their
    /// comments claim.
    ///
    /// KEL-208 shipped `"https:\\\\t//**"`, which JSONC decodes to a backslash and the
    /// letter `t` rather than a tab. The row still denied — against a tab-bearing resource
    /// it simply failed to match — so neither the decision matrix nor the load-bearing
    /// check could see it. Only the decoded bytes can, which is why they are asserted here
    /// rather than inferred from an outcome.
    #[test]
    fn fixture_scopes_decode_to_their_intended_bytes() {
        let manifest = parse_manifest(include_str!("../tests/fixtures/scopes.jsonc"))
            .expect("the checked fixture must parse");
        let expected: &[(&str, &[&str])] = &[
            ("net_tab.connect", &["https:\t//**"]),
            ("net_backslash.connect", &["https:\\/**"]),
            ("net_single_slash.connect", &["https:/**"]),
            ("net_triple_slash.connect", &["https:///**"]),
            ("net.connect", &["https://**"]),
            ("fs2.read", &["/srv/backup:/**", "\\\\?\\C:/**"]),
        ];
        for (capability, want) in expected {
            let node = grant_node(&manifest, capability)
                .unwrap_or_else(|| panic!("fixture is missing `{capability}`"));
            let got: Vec<&str> = node
                .as_array()
                .unwrap_or_else(|| panic!("`{capability}` must be an array"))
                .iter()
                .filter_map(Value::as_str)
                .collect();
            assert_eq!(
                got.len(),
                want.len(),
                "`{capability}` scope count changed: {got:?}"
            );
            for (got_scope, want_scope) in got.iter().zip(want.iter()) {
                assert_eq!(
                    got_scope.as_bytes(),
                    want_scope.as_bytes(),
                    "`{capability}` decoded to {:?} ({:02x?}), expected {:?} ({:02x?}). A JSONC string is escaped once; doubling a backslash changes the grant.",
                    got_scope,
                    got_scope.as_bytes(),
                    want_scope,
                    want_scope.as_bytes()
                );
            }
        }
    }

    #[test]
    fn json_pointer_for_dotted_capability() {
        assert_eq!(json_pointer_for("fs.read"), "/app/fs/read");
        assert_eq!(json_pointer_for(""), "/app");
    }

    #[test]
    fn non_string_scope_is_not_granted() {
        let manifest = parse_manifest(r#"{"app":{"fs":{"read":[1]}}}"#).expect("manifest");
        match eval_app(&manifest, "fs.read", "$APPDATA/x") {
            Decision::Deny(DenyReason::NotGranted { .. }) => {}
            other => panic!("non-string grant must fail closed, got {other:?}"),
        }
    }

    #[test]
    fn web_camera_and_microphone_default_deny() {
        let empty = parse_manifest("{}").expect("empty object");
        match eval_app(&empty, "web.camera", "*") {
            Decision::Deny(DenyReason::NotGranted {
                capability,
                json_pointer,
                requested,
            }) => {
                assert_eq!(capability, "web.camera");
                assert_eq!(json_pointer, "/app/web/camera");
                assert_eq!(requested, "*");
            }
            other => panic!("empty manifest must default-deny web.camera, got {other:?}"),
        }
        match eval_app(&empty, "web.microphone", "*") {
            Decision::Deny(DenyReason::NotGranted { capability, .. }) => {
                assert_eq!(capability, "web.microphone");
            }
            other => panic!("empty manifest must default-deny web.microphone, got {other:?}"),
        }

        let camera_only =
            parse_manifest(r#"{"app":{"web":{"camera":["*"]}}}"#).expect("camera grant");
        assert!(
            matches!(
                eval_app(&camera_only, "web.camera", "*"),
                Decision::Allow(_)
            ),
            "in-scope web.camera must allow — inverted deny/allow would fail this"
        );
        assert!(
            matches!(
                eval_app(&camera_only, "web.microphone", "*"),
                Decision::Deny(DenyReason::NotGranted { .. })
            ),
            "camera grant must not imply microphone"
        );
        assert!(
            matches!(
                eval_app(&camera_only, "web.camera", "https://evil.example"),
                Decision::Deny(DenyReason::OutOfScope { .. })
            ),
            "v0 media sentinel is exact `*`, not an origin glob"
        );
    }

    #[test]
    fn webview_does_not_inherit_app_grants() {
        let manifest =
            parse_manifest(r#"{"app":{"fs":{"read":["/appdata/**"]}}}"#).expect("manifest");
        assert!(
            matches!(
                eval_app(&manifest, "fs.read", "/appdata/notes.txt"),
                Decision::Allow(_)
            ),
            "control: AppProcess must still allow the in-scope path"
        );
        let webview = Principal::Webview {
            id: 7,
            generation: 1,
        };
        match evaluate(&manifest, webview, "fs.read", "/appdata/notes.txt") {
            Decision::Deny(reason @ DenyReason::NotAppProcess { principal }) => {
                assert_eq!(principal, webview);
                assert_eq!(principal.label(), "webview");
                assert_eq!(reason.code(), "KELD-GUARD006");
                assert_eq!(reason.kind(), "not_app_process");
                assert!(
                    !reason.fix().contains("/app/fs/read"),
                    "must not recommend applying app scopes: {}",
                    reason.fix()
                );
            }
            other => panic!("webview must not inherit app grants, got {other:?}"),
        }
    }

    #[test]
    fn plugin_does_not_inherit_app_grants() {
        let manifest =
            parse_manifest(r#"{"app":{"fs":{"read":["/appdata/**"]}}}"#).expect("manifest");
        let plugin = Principal::Plugin { id: 3 };
        match evaluate(&manifest, plugin, "fs.read", "/appdata/notes.txt") {
            Decision::Deny(DenyReason::NotAppProcess { principal }) => {
                assert_eq!(principal, plugin);
                assert_eq!(principal.label(), "plugin");
            }
            other => panic!("plugin must not inherit app grants, got {other:?}"),
        }
    }

    #[test]
    fn non_app_principal_is_denied_before_grant_lookup() {
        let empty = parse_manifest("{}").expect("empty object");
        match evaluate(
            &empty,
            Principal::Webview {
                id: 0,
                generation: 0,
            },
            "fs.read",
            "$APPDATA/x",
        ) {
            Decision::Deny(DenyReason::NotAppProcess { .. }) => {}
            other => panic!(
                "empty-manifest webview must be KELD-GUARD006, not NotGranted \
                 (that fix would say to add `/app` scopes): {other:?}"
            ),
        }
        match eval_app(&empty, "fs.read", "$APPDATA/x") {
            Decision::Deny(DenyReason::NotGranted { .. }) => {}
            other => panic!("AppProcess + empty manifest must stay NotGranted, got {other:?}"),
        }
    }

    #[test]
    fn filesystem_scope_iteration_preserves_order_and_shape() {
        #[cfg(not(windows))]
        let text = r#"{"app":{"fs":{"read":["/tmp/exact","/tmp/tree/**"]}}}"#;
        #[cfg(windows)]
        let text = r#"{"app":{"fs":{"read":["C:/tmp/exact","C:/tmp/tree/**"]}}}"#;
        let manifest = parse_manifest(text).expect("manifest");
        let scopes = path_scopes(&manifest, "fs.read")
            .expect("valid scopes")
            .collect::<Vec<_>>();
        assert_eq!(scopes.len(), 2);
        assert_eq!(scopes[0].grant_index(), 0);
        assert_eq!(scopes[0].kind(), PathScopeKind::Exact);
        assert_eq!(scopes[1].grant_index(), 1);
        assert_eq!(scopes[1].kind(), PathScopeKind::Subtree);
    }

    #[test]
    fn filesystem_scope_iteration_rejects_duplicate_relative_and_unexpanded_scopes() {
        #[cfg(not(windows))]
        let duplicate = r#"{"app":{"fs":{"read":["/tmp/x/**","/tmp/x/**"]}}}"#;
        #[cfg(windows)]
        let duplicate = r#"{"app":{"fs":{"read":["C:/tmp/x/**","C:/tmp/x/**"]}}}"#;
        let manifest = parse_manifest(duplicate).expect("manifest");
        assert!(matches!(
            path_scopes(&manifest, "fs.read"),
            Err(ScopeSetError::Duplicate {
                first_index: 0,
                duplicate_index: 1
            })
        ));
        for invalid in ["relative/**", "$APPDATA/**"] {
            let manifest =
                parse_manifest(&format!(r#"{{"app":{{"fs":{{"read":["{invalid}"]}}}}}}"#))
                    .expect("manifest");
            assert!(matches!(
                path_scopes(&manifest, "fs.read"),
                Err(ScopeSetError::InvalidPath { grant_index: 0, .. })
            ));
        }
    }

    #[test]
    fn filesystem_scope_iteration_enforces_sixty_four_entry_limit() {
        let scopes = (0..65)
            .map(|index| {
                #[cfg(not(windows))]
                {
                    format!("/tmp/keld-{index}/**")
                }
                #[cfg(windows)]
                {
                    format!("C:/tmp/keld-{index}/**")
                }
            })
            .collect::<Vec<_>>();
        let text = serde_json::json!({"app":{"fs":{"read":scopes}}}).to_string();
        let manifest = parse_manifest(&text).expect("manifest");
        assert!(matches!(
            path_scopes(&manifest, "fs.read"),
            Err(ScopeSetError::TooMany {
                actual: 65,
                maximum: 64
            })
        ));
    }

    #[test]
    fn generic_evaluate_preserves_literal_variable_matching_for_tooling() {
        let manifest =
            parse_manifest(r#"{"app":{"fs":{"read":["$APPDATA/**"]}}}"#).expect("manifest");
        assert!(matches!(
            eval_app(&manifest, "fs.read", "$APPDATA/file"),
            Decision::Allow(_)
        ));
    }
}
