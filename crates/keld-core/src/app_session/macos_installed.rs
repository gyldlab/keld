//! Opaque installed macOS `LocalDevelopment` admission from this executable.
//!
//! Only the current process may establish a local bundle origin. The Apple
//! dynamic and static seals start one digest chain that proves integrity at
//! validation time (`check_application_files`); the
//! retained no-follow handles and repeated handoff checks detect substitution.
//! An ad-hoc outer signature is not a publisher identity or a durable store.

use std::ffi::OsStr;
use std::fs::{File, Metadata};
use std::io;
use std::os::fd::AsFd;
use std::os::unix::fs::{FileExt as _, MetadataExt as _};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use keld_pack::{
    MACOS_APP_RELATIVE_PATH, MACOS_BUN_RELATIVE_PATH, MACOS_HOST_EXECUTABLE,
    MAX_MACOS_METADATA_BYTES, MacosBundleMetadata, macos_bun_tree_sha256,
    validate_macos_executable_metadata,
};
use keld_wv::profile::validate_canonical_app_id;
use nix::fcntl::{OFlag, open, openat};
use nix::sys::stat::Mode;
use sha2::{Digest as _, Sha256};

use crate::macos_profile_identity::{
    MacBundleSeal, MacLocalSigningInfo, verified_current_local_bundle_signing_info,
};

use super::boot_contract::{ParsedBoot, parse_installed_boot_bytes};
use super::graph_contract::{AdmittedStageGraph, read_bound_graph_leaf_from_retained_root};
use super::launch_facts::{
    LaunchFacts, MACOS_LOCAL_LAUNCH_PRELOAD_PATH, MACOS_LOCAL_RUNTIME_ENTRY_PATH,
    macos_local_launch_bootstrap_sources, macos_local_original_entry_bootstrap_source,
};
use super::{
    AppBootSelection, BOOT_FILE, HostAppError, InitialWindow, MAX_BOOT_BYTES, PERMISSIONS_FILE,
    ValidatedInitialWindow,
};

const FIX_LOCAL_BUNDLE: &str = "Reinstall an intact locally ad-hoc signed Keld .app with the fixed Host and Bun layout; do not edit signed contents.";
const MAX_LOCAL_POLICY_BYTES: usize = 64 * 1024;
const MAX_LOCAL_RENDERER_BYTES: usize = 16 * 1024 * 1024;
const MAX_LOCAL_ICON_BYTES: usize = 16 * 1024 * 1024;
const MAX_LOCAL_BUN_BYTES: u64 = 1024 * 1024 * 1024;

fn admission_error(where_: &'static str, detail: impl std::fmt::Display) -> HostAppError {
    HostAppError::new(
        "KELD-CORE-036",
        where_,
        detail.to_string(),
        FIX_LOCAL_BUNDLE,
    )
}

/// A lexical discriminator only. It cannot mint local origin or grant authority.
///
/// A malformed bundle candidate must be refused by installed admission and may
/// never quietly fall through to the owner-private dev-stage branch.
pub(super) fn current_exe_is_local_app_candidate() -> Result<bool, HostAppError> {
    let executable =
        std::env::current_exe().map_err(|error| admission_error("current executable", error))?;
    Ok(path_is_local_app_candidate(&executable))
}

fn path_is_local_app_candidate(executable: &Path) -> bool {
    // Treat any executable inside an enclosing .app as a candidate. Even a
    // malformed local installation must not be routed to dev-stage cleanup.
    // This broad test grants no capability; the exact layout is checked below.
    // The one exception is the exact stage `keld dev` writes in a project whose
    // own path has a directory named *.app. Nothing inside a bundle qualifies.
    executable.is_absolute()
        && executable
            .ancestors()
            .skip(1)
            .any(|ancestor| ancestor.extension() == Some(OsStr::new("app")))
        && (!(executable.file_name() == Some(OsStr::new(MACOS_HOST_EXECUTABLE))
            && executable.parent().is_some_and(super::is_dev_stage_root))
            || executable.ancestors().any(|ancestor| {
                ancestor.file_name() == Some(OsStr::new("Contents"))
                    && ancestor.parent().and_then(Path::extension) == Some(OsStr::new("app"))
            }))
}

fn path_has_exact_local_host_layout(executable: &Path) -> bool {
    let Some(macos) = executable.parent() else {
        return false;
    };
    let Some(contents) = macos.parent() else {
        return false;
    };
    let Some(bundle) = contents.parent() else {
        return false;
    };
    executable.is_absolute()
        && executable.file_name() == Some(OsStr::new(MACOS_HOST_EXECUTABLE))
        && macos.file_name() == Some(OsStr::new("MacOS"))
        && contents.file_name() == Some(OsStr::new("Contents"))
        && bundle.extension() == Some(OsStr::new("app"))
}

fn verify_running_bundle_location(signing: &MacLocalSigningInfo) -> Result<(), HostAppError> {
    if !path_has_exact_local_host_layout(&signing.main_executable) {
        return Err(admission_error(
            "local application layout",
            "the signed main executable is not Contents/MacOS/keld-host in a .app",
        ));
    }
    let expected_main = signing
        .bundle_path
        .join("Contents/MacOS")
        .join(MACOS_HOST_EXECUTABLE);
    if expected_main != signing.main_executable {
        return Err(admission_error(
            "local executable identity",
            "the running main executable is outside the verified bundle",
        ));
    }
    let actual_main =
        std::env::current_exe().map_err(|error| admission_error("current executable", error))?;
    if actual_main != signing.main_executable {
        return Err(admission_error(
            "local executable identity",
            "the current executable differs from the Security.framework main executable",
        ));
    }
    Ok(())
}

fn require_local_executable(file: &File, kind: &'static str) -> Result<(), HostAppError> {
    let metadata = file
        .metadata()
        .map_err(|error| admission_error(kind, error))?;
    validate_macos_executable_metadata(&metadata).map_err(|error| admission_error(kind, error))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileIdentity {
    device: u64,
    inode: u64,
    mode: u32,
    size: u64,
    modified_sec: i64,
    modified_ns: i64,
    changed_sec: i64,
    changed_ns: i64,
}

impl FileIdentity {
    fn of(file: &File, kind: &'static str) -> Result<Self, HostAppError> {
        let meta = file
            .metadata()
            .map_err(|error| admission_error(kind, error))?;
        Ok(Self::from_metadata(&meta))
    }

    /// A directory's size and times change with a Finder tag or an entry that
    /// the seal, digests and graph census check for themselves.
    fn of_directory(file: &File, kind: &'static str) -> Result<Self, HostAppError> {
        Ok(Self {
            size: 0,
            modified_sec: 0,
            modified_ns: 0,
            changed_sec: 0,
            changed_ns: 0,
            ..Self::of(file, kind)?
        })
    }

    fn from_metadata(meta: &Metadata) -> Self {
        Self {
            device: meta.dev(),
            inode: meta.ino(),
            mode: meta.mode(),
            size: meta.len(),
            modified_sec: meta.mtime(),
            modified_ns: meta.mtime_nsec(),
            changed_sec: meta.ctime(),
            changed_ns: meta.ctime_nsec(),
        }
    }
}

fn open_launch_bootstrap(
    app: &File,
    original_graph_entry: Option<&Path>,
) -> Result<Vec<(File, FileIdentity)>, HostAppError> {
    // Every generated module is qualified against independently compiled
    // Host owner bytes. Only an admitted original graph owns the fourth leaf;
    // ordinary apps may independently capture that filename as user content.
    let original_entry_source = original_graph_entry
        .map(|entry| {
            macos_local_original_entry_bootstrap_source(entry.to_str().ok_or_else(|| {
                admission_error("original graph entry", "boot-selected entry is not UTF-8")
            })?)
        })
        .transpose()?;
    let mut launch_bootstrap = Vec::new();
    for (path, compiled_expected) in macos_local_launch_bootstrap_sources() {
        if path == MACOS_LOCAL_RUNTIME_ENTRY_PATH && original_entry_source.is_none() {
            continue;
        }
        let expected = if path == MACOS_LOCAL_RUNTIME_ENTRY_PATH {
            original_entry_source
                .as_deref()
                .unwrap_or(compiled_expected)
        } else {
            compiled_expected
        };
        let file = open_file(app, Path::new(path), "installed launch bootstrap")?;
        let identity = FileIdentity::of(&file, "installed launch bootstrap")?;
        let actual = read_bounded_at(&file, expected.len(), "installed launch bootstrap")?;
        if actual != expected || FileIdentity::of(&file, "installed launch bootstrap")? != identity
        {
            return Err(admission_error(
                "installed launch bootstrap",
                format!("generated owner bytes differ or changed: {path}"),
            ));
        }
        launch_bootstrap.push((file, identity));
    }
    Ok(launch_bootstrap)
}

/// Refuses any item outside `Contents/Resources/app` that the package does not
/// define. The digests from `Info.plist` prove the known files, and the graph
/// census covers `app`; without this, nothing would notice an added file.
fn check_sealed_layout(bundle: &Path, icon: bool) -> Result<(), HostAppError> {
    const KIND: &str = "bundle layout";
    let known: [(&str, &[&str]); 6] = [
        ("", &["Contents"]),
        (
            "Contents",
            &[
                "Info.plist",
                "MacOS",
                "Helpers",
                "Resources",
                "_CodeSignature",
            ],
        ),
        ("Contents/MacOS", &[MACOS_HOST_EXECUTABLE]),
        ("Contents/Helpers", &["bun"]),
        ("Contents/_CodeSignature", &["CodeResources"]),
        (
            "Contents/Resources",
            if icon { &["app", "app.icns"] } else { &["app"] },
        ),
    ];
    for (directory, members) in known {
        let entries = std::fs::read_dir(bundle.join(directory))
            .map_err(|error| admission_error(KIND, format!("{directory}: {error}")))?;
        for entry in entries {
            let entry =
                entry.map_err(|error| admission_error(KIND, format!("{directory}: {error}")))?;
            let kind = entry
                .file_type()
                .map_err(|error| admission_error(KIND, format!("{directory}: {error}")))?;
            let name = entry.file_name();
            // Finder writes `.DS_Store` into any folder a person opens, and
            // `Icon\r` into a bundle that a person gave another icon.
            let expected = members.iter().any(|member| name == *member)
                || (kind.is_file()
                    && (name == ".DS_Store" || (directory.is_empty() && name == "Icon\r")));
            if !expected || kind.is_symlink() {
                return Err(admission_error(
                    KIND,
                    format!(
                        "unexpected item {}",
                        Path::new(directory).join(name).display()
                    ),
                ));
            }
        }
    }
    // The host's checks need nothing from this list of Apple's own digests, and
    // no digest can cover it: it is written after Info.plist. It must be there.
    let resources = "Contents/_CodeSignature/CodeResources";
    if !std::fs::symlink_metadata(bundle.join(resources))
        .map_err(|error| admission_error(KIND, format!("{resources}: {error}")))?
        .is_file()
    {
        return Err(admission_error(KIND, format!("{resources} is not a file")));
    }
    // The graph leaves this name to a development stage, which keeps its Host
    // beside the application. An installed one is only in Contents/MacOS.
    match std::fs::symlink_metadata(
        bundle
            .join(MACOS_APP_RELATIVE_PATH)
            .join(MACOS_HOST_EXECUTABLE),
    ) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(admission_error(KIND, error)),
        Ok(_) => Err(admission_error(
            KIND,
            "unexpected item Contents/Resources/app/keld-host",
        )),
    }
}

fn read_sealed_local_metadata(
    contents: &File,
    resources: &File,
    signing_identifier: &str,
) -> Result<(File, MacosBundleMetadata), HostAppError> {
    let info = open_file(contents, Path::new("Info.plist"), "Info.plist")?;
    let plist_bytes = read_bounded_at(&info, MAX_MACOS_METADATA_BYTES, "Info.plist")?;
    let metadata = MacosBundleMetadata::from_plist(&plist_bytes)
        .map_err(|error| admission_error("sealed Info.plist", error))?;
    validate_canonical_app_id(&metadata.app_id)
        .map_err(|error| admission_error("local application id", error))?;
    if signing_identifier != metadata.app_id.as_str() {
        return Err(admission_error(
            "local application id",
            "sealed CFBundleIdentifier differs from the outer signing identifier",
        ));
    }
    if let Some(sealed) = metadata.icon_sha256 {
        let icon = open_file(resources, Path::new("app.icns"), "bundle icon")?;
        if hash_bounded_file(&icon, MAX_LOCAL_ICON_BYTES, "bundle icon")? != sealed {
            return Err(admission_error(
                "bundle icon",
                "the icon differs from the sealed iconSha256",
            ));
        }
    }
    Ok((info, metadata))
}

fn read_installed_local_boot_files(
    app: &File,
    metadata: &MacosBundleMetadata,
) -> Result<(File, Vec<u8>, ParsedBoot, File, File), HostAppError> {
    let boot = open_file(app, Path::new(BOOT_FILE), "boot descriptor")?;
    let boot_bytes = read_bounded_at(&boot, MAX_BOOT_BYTES, "boot descriptor")?;
    if Sha256::digest(&boot_bytes)[..] != metadata.boot_sha256 {
        return Err(admission_error(
            "boot descriptor",
            "the opened boot file differs from the sealed bootSha256",
        ));
    }
    let parsed = parse_installed_boot_bytes(&boot_bytes)?;
    if parsed.name != metadata.name {
        return Err(admission_error(
            "boot application identity",
            "the compiled boot name differs from the sealed CFBundleName",
        ));
    }
    if let Some(selected) = &parsed.installed_graph {
        // The installed reader is independently authoritative. A caller can
        // re-sign a bundle without using Pack's artifact-name validator.
        super::launch_facts::require_safe_installed_name(&metadata.name)?;
        if selected
            .single_instance
            .as_ref()
            .is_some_and(|declaration| declaration.id() != metadata.app_id)
        {
            return Err(admission_error(
                "single-instance identity",
                "declaration differs from the sealed application identifier",
            ));
        }
    }
    let policy = open_file(app, Path::new(PERMISSIONS_FILE), "permissions file")?;
    if hash_bounded_file(&policy, MAX_LOCAL_POLICY_BYTES, "permissions file")?
        != parsed.permissions_digest
    {
        return Err(admission_error(
            "permission identity",
            "the opened permissions file differs from the compiled boot digest",
        ));
    }
    let entry = open_file(app, &parsed.entry, "application entry")?;
    Ok((boot, boot_bytes, parsed, policy, entry))
}

fn verified_signing_info(seal: MacBundleSeal) -> Result<MacLocalSigningInfo, HostAppError> {
    // Apple's check reads files in small pieces past the file cache. One plain
    // pass over this small executable first keeps a start from disk fast. The
    // pass keeps nothing: a buffer the size of the file would stay charged to
    // this process and to the Guardian after it was freed.
    if let Ok(mut executable) = std::env::current_exe().and_then(std::fs::File::open) {
        let _ = std::io::copy(&mut executable, &mut std::io::sink());
    }
    verified_current_local_bundle_signing_info(seal)
        .map_err(|error| admission_error("current local code signature", error))
}

/// Checks every application file: against the sealed file list when the boot
/// has one, else through Apple's seal.
fn check_application_files(
    signing: &MacLocalSigningInfo,
    metadata: &MacosBundleMetadata,
    app_path: &Path,
    app: &File,
    parsed: &ParsedBoot,
) -> Result<Option<Arc<AdmittedStageGraph>>, HostAppError> {
    check_sealed_layout(&signing.bundle_path, metadata.icon_sha256.is_some())?;
    let Some(selected) = &parsed.installed_graph else {
        if verified_signing_info(MacBundleSeal::EveryFile)? != *signing {
            return Err(admission_error(
                "local executable identity",
                "the signed bundle changed during admission",
            ));
        }
        return Ok(None);
    };
    let entry = parsed
        .entry
        .to_str()
        .ok_or_else(|| admission_error("graph entry", "entry is not UTF-8"))?;
    read_bound_graph_leaf_from_retained_root(
        app_path,
        app,
        selected.graph_sha256,
        entry,
        &selected.source,
    )
    .map(|graph| Some(Arc::new(graph)))
}

/// The live signed installation, retained across the Host's session.
///
/// None of these fields are caller-supplied. File handles outlive the boot,
/// profile, policy and Guardian decisions that depend upon their identity.
#[derive(Debug)]
pub(super) struct ValidatedMacLocalBundle {
    bundle_path: PathBuf,
    app_path: PathBuf,
    resources_path: PathBuf,
    bun_path: PathBuf,
    signing_identifier: String,
    metadata: MacosBundleMetadata,
    _bundle: File,
    _contents: File,
    _macos: File,
    _helpers: File,
    _resources: File,
    app: File,
    host: File,
    bun: File,
    info: File,
    boot: File,
    policy: File,
    entry: File,
    launch_bootstrap: Vec<(File, FileIdentity)>,
    policy_digest: [u8; 32],
    identities: [FileIdentity; 12],
    boot_bytes: Vec<u8>,
    graph: Option<Arc<AdmittedStageGraph>>,
    single_instance: Option<crate::hello::SingleInstanceDeclaration>,
    application_name_for_user_agent: Option<keld_wv::ApplicationNameForUserAgent>,
}

impl ValidatedMacLocalBundle {
    /// Re-derives local provenance from Security.framework's current process.
    ///
    /// The outer code must be ad-hoc and dynamically valid, and its executable
    /// and `Info.plist` pass Apple's strict static check in every architecture.
    /// That sealed `Info.plist` starts one chain of digests: Bun, the icon and
    /// the boot file; from the boot file the permissions and the file list; from
    /// the list every application file. An item that nothing lists refuses. A
    /// boot without a file list gets Apple's check of every file instead.
    /// Every fixed root is opened without following symlinks.
    pub(super) fn from_current_process() -> Result<Self, HostAppError> {
        if !cfg!(target_arch = "aarch64") {
            return Err(admission_error(
                "local bundle target",
                "the first local macOS artifact admits only an arm64 Host process",
            ));
        }
        let signing = verified_signing_info(MacBundleSeal::HostAndMetadata)?;
        verify_running_bundle_location(&signing)?;
        let bundle = open_absolute_directory(&signing.bundle_path)?;
        require_directory_mode(&bundle, "bundle root")?;
        let contents = open_directory(&bundle, OsStr::new("Contents"), "Contents")?;
        let macos = open_directory(&contents, OsStr::new("MacOS"), "MacOS")?;
        let helpers = open_directory(&contents, OsStr::new("Helpers"), "Helpers")?;
        let resources = open_directory(&contents, OsStr::new("Resources"), "Resources")?;
        let app = open_directory(&resources, OsStr::new("app"), "app resources")?;
        let host = open_file(&macos, Path::new(MACOS_HOST_EXECUTABLE), "Host executable")?;
        let bun = open_file(&helpers, Path::new("bun"), "bundled Bun")?;
        for (kind, file) in [("Host executable", &host), ("bundled Bun", &bun)] {
            require_local_executable(file, kind)?;
        }
        let (info, metadata) =
            read_sealed_local_metadata(&contents, &resources, &signing.signing_identifier)?;
        let (boot, boot_bytes, parsed, policy, entry) =
            read_installed_local_boot_files(&app, &metadata)?;
        let original_graph_entry = parsed
            .installed_graph
            .as_ref()
            .map(|_| parsed.entry.as_path());
        let launch_bootstrap = open_launch_bootstrap(&app, original_graph_entry)?;
        let app_path = signing.bundle_path.join(MACOS_APP_RELATIVE_PATH);
        // Bun is one large file and the application many small ones, so the two
        // reads overlap well.
        let (graph, bun_tree_sha256) = std::thread::scope(|scope| {
            let bun = std::thread::Builder::new()
                .name("keld-bun-hash".to_owned())
                .spawn_scoped(scope, || hash_bun(&bun))
                .map_err(|error| admission_error("bundled Bun", error))?;
            let files = check_application_files(&signing, &metadata, &app_path, &app, &parsed);
            let bun = bun
                .join()
                .map_err(|_| admission_error("bundled Bun", "the hash worker failed"))?;
            Ok::<_, HostAppError>((files?, bun?))
        })?;
        if bun_tree_sha256 != metadata.bun_tree_sha256 {
            return Err(admission_error(
                "bundled Bun digest",
                "the opened Bun bytes differ from the sealed bunTreeSha256",
            ));
        }
        let (single_instance, application_name_for_user_agent) =
            parsed.installed_graph.map_or((None, None), |selected| {
                (
                    selected.single_instance,
                    selected.application_name_for_user_agent,
                )
            });
        let identities = [
            FileIdentity::of_directory(&bundle, "bundle root")?,
            FileIdentity::of_directory(&contents, "Contents")?,
            FileIdentity::of_directory(&macos, "MacOS")?,
            FileIdentity::of_directory(&helpers, "Helpers")?,
            FileIdentity::of_directory(&resources, "Resources")?,
            FileIdentity::of_directory(&app, "app resources")?,
            FileIdentity::of(&host, "Host executable")?,
            FileIdentity::of(&bun, "bundled Bun")?,
            FileIdentity::of(&info, "Info.plist")?,
            FileIdentity::of(&boot, "boot descriptor")?,
            FileIdentity::of(&policy, "permissions file")?,
            FileIdentity::of(&entry, "application entry")?,
        ];
        Ok(Self {
            bundle_path: signing.bundle_path.clone(),
            app_path,
            resources_path: signing.bundle_path.join("Contents/Resources"),
            bun_path: signing.bundle_path.join(MACOS_BUN_RELATIVE_PATH),
            signing_identifier: signing.signing_identifier,
            metadata,
            _bundle: bundle,
            _contents: contents,
            _macos: macos,
            _helpers: helpers,
            _resources: resources,
            app,
            host,
            bun,
            info,
            boot,
            policy,
            entry,
            launch_bootstrap,
            policy_digest: parsed.permissions_digest,
            identities,
            boot_bytes,
            graph,
            single_instance,
            application_name_for_user_agent,
        })
    }

    pub(super) fn app_root(&self) -> &Path {
        &self.app_path
    }

    pub(super) fn resources_root(&self) -> &Path {
        &self.resources_path
    }

    pub(super) fn bun_path(&self) -> &Path {
        &self.bun_path
    }

    pub(super) fn app_name(&self) -> &str {
        &self.metadata.name
    }

    pub(super) fn app_version(&self) -> &str {
        &self.metadata.version
    }

    pub(super) fn graph(&self) -> Option<&Arc<AdmittedStageGraph>> {
        self.graph.as_ref()
    }

    pub(super) fn single_instance(&self) -> Option<&crate::hello::SingleInstanceDeclaration> {
        self.single_instance.as_ref()
    }

    pub(super) fn application_name_for_user_agent(
        &self,
    ) -> Option<&keld_wv::ApplicationNameForUserAgent> {
        self.application_name_for_user_agent.as_ref()
    }

    /// Refuses when a path that this bundle uses no longer names the checked file.
    ///
    /// The Guardian checks its bundle while the Host does, and may wait for the
    /// Host after that. Bun runs by path, so the files must still be in place.
    fn recheck_in_place(&self) -> Result<(), HostAppError> {
        if let Some(graph) = &self.graph {
            graph.recheck_custody()?;
        }
        let contents = self.bundle_path.join("Contents");
        let entry_path = parse_installed_boot_bytes(&self.boot_bytes)?.entry;
        let [.., host, bun, info, boot, policy, entry] = &self.identities;
        for (kind, path, identity) in [
            (
                "Host executable",
                contents.join("MacOS").join(MACOS_HOST_EXECUTABLE),
                host,
            ),
            ("bundled Bun", self.bun_path.clone(), bun),
            ("Info.plist", contents.join("Info.plist"), info),
            ("boot descriptor", self.app_path.join(BOOT_FILE), boot),
            (
                "permissions file",
                self.app_path.join(PERMISSIONS_FILE),
                policy,
            ),
            ("application entry", self.app_path.join(entry_path), entry),
        ] {
            require_in_place(kind, &path, identity)?;
        }
        for ((path, _), (_, identity)) in macos_local_launch_bootstrap_sources()
            .into_iter()
            .zip(&self.launch_bootstrap)
        {
            require_in_place(
                "installed launch bootstrap",
                &self.app_path.join(path),
                identity,
            )?;
        }
        Ok(())
    }

    pub(super) fn integrity_pins(&self) -> MacLocalIntegrityPins {
        let mut boot_digest = [0_u8; 32];
        boot_digest.copy_from_slice(&Sha256::digest(&self.boot_bytes));
        MacLocalIntegrityPins {
            bun: self.metadata.bun_tree_sha256,
            boot: boot_digest,
            permissions: self.policy_digest,
        }
    }

    /// Repeats the complete admission and compares each retained identity.
    ///
    /// The Host admits its origin once, just before the session, and retains it.
    /// A Guardian derives its own origin independently and calls this before
    /// every generation after its first.
    pub(super) fn revalidate_generation(&self) -> Result<(), HostAppError> {
        if let Some(graph) = &self.graph {
            graph.recheck_custody()?;
        }
        // A complete admission: it reads every file once more.
        let next = Self::from_current_process()?;
        if self.graph.as_deref().map(AdmittedStageGraph::graph_sha256)
            != next.graph.as_deref().map(AdmittedStageGraph::graph_sha256)
        {
            return Err(admission_error(
                "local graph identity",
                "bound graph changed between generations",
            ));
        }
        if self.launch_bootstrap.len() != next.launch_bootstrap.len() {
            return Err(admission_error(
                "local generation identity",
                "installed bootstrap module set changed after admission",
            ));
        }
        for ((retained, identity), (reopened, next_identity)) in
            self.launch_bootstrap.iter().zip(&next.launch_bootstrap)
        {
            if identity != next_identity
                || FileIdentity::of(retained, "retained launch bootstrap")?
                    != FileIdentity::of(reopened, "reopened launch bootstrap")?
            {
                return Err(admission_error(
                    "local generation identity",
                    "installed bootstrap module identity changed after admission",
                ));
            }
        }
        if self.bundle_path != next.bundle_path
            || self.app_path != next.app_path
            || self.resources_path != next.resources_path
            || self.bun_path != next.bun_path
            || self.signing_identifier != next.signing_identifier
            || self.metadata != next.metadata
            || self.policy_digest != next.policy_digest
            || self.identities != next.identities
            || self.boot_bytes != next.boot_bytes
            || FileIdentity::of(&self.host, "retained Host")?
                != FileIdentity::of(&next.host, "reopened Host")?
            || FileIdentity::of(&self.bun, "retained Bun")?
                != FileIdentity::of(&next.bun, "reopened Bun")?
            || FileIdentity::of(&self.info, "retained metadata")?
                != FileIdentity::of(&next.info, "reopened metadata")?
            || FileIdentity::of(&self.boot, "retained boot")?
                != FileIdentity::of(&next.boot, "reopened boot")?
            || FileIdentity::of(&self.policy, "retained permissions")?
                != FileIdentity::of(&next.policy, "reopened permissions")?
            || FileIdentity::of(&self.entry, "retained entry")?
                != FileIdentity::of(&next.entry, "reopened entry")?
        {
            return Err(admission_error(
                "local generation identity",
                "installed bundle, boot, policy, entry or Bun identity changed after admission",
            ));
        }
        Ok(())
    }
}

/// Parent-to-Guardian bundle inputs for one authenticated private role.
///
/// These bytes come from Core's validated local bundle, not a caller path or
/// source-tree file. The Guardian independently derives all three before Bun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MacLocalIntegrityPins {
    bun: [u8; 32],
    boot: [u8; 32],
    permissions: [u8; 32],
}

impl MacLocalIntegrityPins {
    /// Decodes exactly three canonical lowercase 64-hex SHA-256 values from
    /// a private, authenticated Host-to-Guardian role invocation.
    ///
    /// This is inert expected data until the Guardian compares every value
    /// with its independently opened, sealed runtime, boot and policy facts.
    ///
    /// # Errors
    ///
    /// Refuses malformed, uppercase, non-ASCII, empty or overlong hex values.
    pub fn from_encoded(
        bun_tree_sha256: &str,
        boot_sha256: &str,
        permissions_sha256: &str,
    ) -> Result<Self, HostAppError> {
        Ok(Self {
            bun: decode_lower_hex_32(bun_tree_sha256)?,
            boot: decode_lower_hex_32(boot_sha256)?,
            permissions: decode_lower_hex_32(permissions_sha256)?,
        })
    }

    /// Canonical encoded fields for the fixed `local-bundle-v1` private role.
    #[must_use]
    pub fn to_encoded(&self) -> [String; 3] {
        [
            encode_lower_hex_32(&self.bun),
            encode_lower_hex_32(&self.boot),
            encode_lower_hex_32(&self.permissions),
        ]
    }

    /// SHA-256 of the opened runtime executable selected by the Host.
    #[must_use]
    pub const fn bun_tree_sha256(&self) -> &[u8; 32] {
        &self.bun
    }

    /// SHA-256 of the exact sealed boot descriptor selected by the Host.
    #[must_use]
    pub const fn boot_sha256(&self) -> &[u8; 32] {
        &self.boot
    }

    /// SHA-256 of the verified permission manifest selected by the Host.
    #[must_use]
    pub const fn permissions_sha256(&self) -> &[u8; 32] {
        &self.permissions
    }
}

/// One Core-admitted boot and its retained installed origin.
///
/// The app-session owner consumes these fields into its opaque macOS boot
/// origin. The origin remains alive through Guard preflight and shutdown.
pub(super) struct ValidatedMacLocalBoot {
    pub(super) schema: u8,
    pub(super) app: AppBootSelection,
    pub(super) permissions_file: File,
    pub(super) permissions_digest: [u8; 32],
}

/// Validates the sealed local origin, then reuses the existing boot and policy
/// byte parsers. No caller supplies a root or an executable.
pub(super) fn validate_current_exe_local_bundle() -> Result<ValidatedMacLocalBoot, HostAppError> {
    let origin = ValidatedMacLocalBundle::from_current_process()?;
    let parsed = parse_installed_boot_bytes(&origin.boot_bytes)?;
    let initial_window = match parsed.initial {
        InitialWindow::Renderer(renderer) => {
            let file = open_file(&origin.app, &renderer, "renderer")?;
            let html = read_bounded_at(&file, MAX_LOCAL_RENDERER_BYTES, "renderer")?;
            std::str::from_utf8(&html).map_err(|error| {
                admission_error("renderer", format!("HTML is not UTF-8: {error}"))
            })?;
            ValidatedInitialWindow::Renderer(html)
        }
        InitialWindow::None => ValidatedInitialWindow::None,
    };
    let permissions_file = origin
        .policy
        .try_clone()
        .map_err(|error| admission_error("permissions handle", error))?;
    let entry_file = origin
        .entry
        .try_clone()
        .map_err(|error| admission_error("entry handle", error))?;
    Ok(ValidatedMacLocalBoot {
        schema: parsed.schema,
        app: AppBootSelection {
            root: origin.app_path.clone(),
            name: parsed.name,
            version: parsed.version,
            entry_path: parsed.entry,
            entry_file,
            initial_window,
            auth_configuration: parsed.auth_configuration,
            waiting_guardian: None,
            mac_origin: super::MacBootOrigin::LocalDevelopment(Box::new(origin)),
        },
        permissions_file,
        permissions_digest: parsed.permissions_digest,
    })
}

/// A Guardian-only proof for a local installed bundle.
///
/// This value can only be minted from the Guardian's own running executable;
/// arguments from the Host's private role channel are checked against it.
#[derive(Debug)]
pub struct MacLocalGuardianFacts {
    origin: ValidatedMacLocalBundle,
    entry_relative: PathBuf,
    entry_identity: FileIdentity,
    native_facade: bool,
    original_graph: bool,
    launch_facts: LaunchFacts,
}

/// The Guardian's own check of its enclosing application, on its own thread.
///
/// It needs nothing from the Host and gives the Host nothing: only
/// [`Self::finish`] turns it into facts, together with what the authenticated
/// Host has sent.
#[derive(Debug)]
pub struct MacLocalGuardianAdmission(
    std::thread::JoinHandle<Result<ValidatedMacLocalBundle, HostAppError>>,
);

impl MacLocalGuardianAdmission {
    /// Starts to check the current executable and its sealed application.
    ///
    /// # Errors
    /// Refuses when the operating system cannot start a thread.
    pub fn start() -> Result<Self, HostAppError> {
        std::thread::Builder::new()
            .name("keld-guardian-admission".to_owned())
            .spawn(ValidatedMacLocalBundle::from_current_process)
            .map(Self)
            .map_err(|error| admission_error("Guardian admission", error))
    }

    /// Waits for the check, refuses a file that was replaced since, then joins
    /// it with the Host's native observations.
    ///
    /// # Errors
    /// Refuses missing or altered signing, layout, boot, permissions, files or
    /// Bun, and Host facts that do not fit this bundle.
    pub fn finish(self, host_facts: Option<&str>) -> Result<MacLocalGuardianFacts, HostAppError> {
        let origin = self
            .0
            .join()
            .map_err(|_| admission_error("Guardian admission", "the check failed"))??;
        origin.recheck_in_place()?;
        match host_facts {
            Some(text) => MacLocalGuardianFacts::from_original(origin, text),
            None => MacLocalGuardianFacts::from_plain(origin),
        }
    }
}

fn decode_lower_hex_32(value: &str) -> Result<[u8; 32], HostAppError> {
    let bytes = value.as_bytes();
    if bytes.len() != 64
        || !bytes
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
    {
        return Err(admission_error(
            "private local-bundle-v1 digest",
            "expected exactly 64 lowercase hexadecimal bytes",
        ));
    }
    let mut digest = [0_u8; 32];
    for (index, pair) in bytes.as_chunks::<2>().0.iter().enumerate() {
        let high = if pair[0].is_ascii_digit() {
            pair[0] - b'0'
        } else {
            pair[0] - b'a' + 10
        };
        let low = if pair[1].is_ascii_digit() {
            pair[1] - b'0'
        } else {
            pair[1] - b'a' + 10
        };
        digest[index] = (high << 4) | low;
    }
    Ok(digest)
}

fn encode_lower_hex_32(value: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(64);
    for byte in value {
        encoded.push(char::from(HEX[usize::from(byte >> 4)]));
        encoded.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    encoded
}

impl MacLocalGuardianFacts {
    /// The facts of a bundle without a file list.
    fn from_plain(origin: ValidatedMacLocalBundle) -> Result<Self, HostAppError> {
        if origin.graph().is_some() {
            return Err(admission_error(
                "installed original handoff",
                "an original graph requires the authenticated local-bundle-v2 facts handoff",
            ));
        }
        let parsed = parse_installed_boot_bytes(&origin.boot_bytes)?;
        let native_facade = matches!(parsed.initial, InitialWindow::None);
        let entry_relative = parsed.entry;
        let entry_identity = FileIdentity::of(&origin.entry, "bundled app entry")?;
        let launch_facts = LaunchFacts::from_validated_local(&origin)?;
        Ok(Self {
            origin,
            entry_relative,
            entry_identity,
            native_facade,
            original_graph: false,
            launch_facts,
        })
    }

    /// Joins an independently admitted original graph with its Host's bounded
    /// native observations. Refuses a missing graph, ambiguous policy, forged
    /// native shape or declaration/verdict mismatch before Bun is created.
    fn from_original(origin: ValidatedMacLocalBundle, text: &str) -> Result<Self, HostAppError> {
        let parsed = parse_installed_boot_bytes(&origin.boot_bytes)?;
        let graph = origin.graph().ok_or_else(|| {
            admission_error(
                "installed original handoff",
                "local-bundle-v2 requires the sealed installed graph",
            )
        })?;
        let policy = origin
            .policy
            .try_clone()
            .map_err(|error| admission_error("Guardian permissions handle", error))?;
        let verified = keld_guard::verified_manifest::load_verified_manifest(
            policy,
            origin.app_root().join(PERMISSIONS_FILE),
            origin.policy_digest,
        )
        .map_err(HostAppError::manifest)?;
        super::profile_preflight::validate_installed_profile(parsed.schema, &verified)?;
        let selected_policy = verified
            .resolve_unique_original_window_csp()
            .map_err(HostAppError::manifest)?;
        let launch_facts = LaunchFacts::from_authenticated_installed(
            text,
            &origin,
            graph.graph_sha256(),
            &selected_policy,
            origin.single_instance().is_some(),
        )?;
        let entry_identity = FileIdentity::of(&origin.entry, "bundled app entry")?;
        Ok(Self {
            origin,
            entry_relative: parsed.entry,
            entry_identity,
            native_facade: true,
            original_graph: true,
            launch_facts,
        })
    }

    /// Exact current-process-derived resource root, never a role argument.
    #[must_use]
    pub fn app_root(&self) -> &Path {
        self.origin.app_root()
    }

    /// Exact current-process-derived Contents/Resources root.
    #[must_use]
    pub fn resources_root(&self) -> &Path {
        self.origin.resources_root()
    }

    /// Verified application entry relative to `app_root()`.
    #[must_use]
    pub fn entry_relative(&self) -> &Path {
        &self.entry_relative
    }

    /// Verified fixed bundled Bun executable, never PATH-selected.
    #[must_use]
    pub fn bun_path(&self) -> &Path {
        self.origin.bun_path()
    }

    /// One immutable parse-time record from this Guardian's admitted bundle.
    ///
    /// # Errors
    ///
    /// Refuses an encoding/size failure; never falls back to environment data.
    pub fn launch_facts_bun_argument(&self) -> Result<String, HostAppError> {
        self.launch_facts.bun_define_argument()
    }

    /// Fixed, exact-byte-checked preload below the verified application root.
    #[must_use]
    pub fn launch_facts_preload_path(&self) -> PathBuf {
        self.app_root().join(MACOS_LOCAL_LAUNCH_PRELOAD_PATH)
    }

    /// Selects the existing API runtime-Init wrapper from the admitted graph.
    ///
    /// The graph owner checks the fixed provider member through its retained
    /// root and expected digest. An original graph never falls back to an app
    /// sidecar or skips its required first post-HELLO runtime-facts exchange.
    ///
    /// # Errors
    /// Refuses inconsistent original origin or a missing/changed wrapper.
    pub fn runtime_preload_path(&self) -> Result<Option<PathBuf>, HostAppError> {
        match (self.original_graph, self.origin.graph()) {
            (true, Some(graph)) => graph.installed_runtime_preload().map(Some),
            (false, None) => Ok(None),
            _ => Err(admission_error(
                "installed runtime preload",
                "original launch mode and retained installed graph disagree",
            )),
        }
    }

    /// Fixed, Core-compiled app-root entry bootstrap. Admission compares its
    /// bytes against retained no-follow signed files; generation revalidation
    /// checks the same complete set before Guardian starts each Bun child.
    /// The original entry remains independently sealed by boot and graph.
    ///
    /// # Errors
    /// Refuses any disagreement between original launch mode and signed graph.
    pub fn runtime_entry_bootstrap_path(&self) -> Result<Option<PathBuf>, HostAppError> {
        match (self.original_graph, self.origin.graph()) {
            (true, Some(_)) => Ok(Some(self.app_root().join(MACOS_LOCAL_RUNTIME_ENTRY_PATH))),
            (false, None) => Ok(None),
            _ => Err(admission_error(
                "installed runtime entry",
                "original launch mode and retained installed graph disagree",
            )),
        }
    }

    /// Whether the sealed boot descriptor selects Host-owned native windows.
    ///
    /// The Guardian uses this value instead of a caller argument to choose the
    /// canonical preload; a disagreement with the Host role argument refuses.
    #[must_use]
    pub const fn native_facade(&self) -> bool {
        self.native_facade
    }

    /// Whether current-code admission selected the installed original graph.
    #[must_use]
    pub const fn original_graph(&self) -> bool {
        self.original_graph
    }

    /// Independently verified installed runtime, boot and permission digests.
    #[must_use]
    pub fn integrity_pins(&self) -> MacLocalIntegrityPins {
        self.origin.integrity_pins()
    }

    /// Requires the parent-selected bundle inputs to match this Guardian's
    /// independently validated local bundle.
    ///
    /// # Errors
    ///
    /// Refuses a replaced/re-signed bundle or mismatched parent-selected input.
    pub fn verify_parent_integrity(
        &self,
        parent: MacLocalIntegrityPins,
    ) -> Result<(), HostAppError> {
        if self.integrity_pins() != parent {
            return Err(admission_error(
                "Guardian parent bundle identity",
                "Host and Guardian selected different runtime, boot or permission bytes",
            ));
        }
        Ok(())
    }

    /// Refuses any Host role argument that selects a different root/entry inode.
    ///
    /// # Errors
    ///
    /// Mismatched parent/Guardian path, inode or device cannot select execution.
    pub fn verify_parent_entry(
        &self,
        supplied_root: &Path,
        supplied_entry: &Path,
        expected_device: u64,
        expected_inode: u64,
    ) -> Result<(), HostAppError> {
        if supplied_root != self.app_root()
            || supplied_entry != self.entry_relative()
            || expected_device != self.entry_identity.device
            || expected_inode != self.entry_identity.inode
        {
            return Err(admission_error(
                "Guardian parent entry",
                "the parent-requested root or entry differs from the Guardian's sealed bundle",
            ));
        }
        Ok(())
    }

    /// Refuses an altered local seal, runtime, policy or entry before new Bun.
    ///
    /// # Errors
    ///
    /// A changed on-disk identity causes a generation admission failure.
    pub fn revalidate_generation(&self) -> Result<(), HostAppError> {
        self.origin.revalidate_generation()
    }
}

fn open_absolute_directory(path: &Path) -> Result<File, HostAppError> {
    if !path.is_absolute() {
        return Err(admission_error(
            "local bundle root",
            "the signed bundle path is not absolute",
        ));
    }
    let fd = open(
        Path::new("/"),
        OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::empty(),
    )
    .map_err(|error| admission_error("local bundle ancestry", error))?;
    let mut current = File::from(fd);
    for component in path.components() {
        match component {
            Component::RootDir => {}
            Component::Normal(name) => {
                // Every ancestor is opened relative to the previously retained
                // directory, so a parent symlink never silently redirects us.
                let fd = openat(
                    current.as_fd(),
                    name,
                    OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
                    Mode::empty(),
                )
                .map_err(|error| admission_error("local bundle ancestry", error))?;
                current = File::from(fd);
            }
            _ => {
                return Err(admission_error(
                    "local bundle ancestry",
                    "the bundle path is not a lexical absolute path",
                ));
            }
        }
    }
    Ok(current)
}

fn open_directory(parent: &File, name: &OsStr, kind: &'static str) -> Result<File, HostAppError> {
    let fd = openat(
        parent.as_fd(),
        name,
        OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::empty(),
    )
    .map_err(|error| admission_error(kind, error))?;
    let directory = File::from(fd);
    require_directory_mode(&directory, kind)?;
    Ok(directory)
}

fn require_directory_mode(directory: &File, kind: &'static str) -> Result<(), HostAppError> {
    let metadata = directory
        .metadata()
        .map_err(|error| admission_error(kind, error))?;
    if !metadata.is_dir() || metadata.mode() & 0o7777 != 0o755 {
        return Err(admission_error(
            kind,
            "the signed bundle's fixed directory must be a real 0755 directory",
        ));
    }
    Ok(())
}

fn open_file(root: &File, path: &Path, kind: &'static str) -> Result<File, HostAppError> {
    super::open_relative_file(root, path, kind)
}

fn read_bounded_at(
    file: &File,
    maximum: usize,
    kind: &'static str,
) -> Result<Vec<u8>, HostAppError> {
    let before = FileIdentity::of(file, kind)?;
    let count = usize::try_from(before.size)
        .ok()
        .filter(|count| *count <= maximum)
        .ok_or_else(|| admission_error(kind, format!("file exceeds the {maximum}-byte bound")))?;
    let mut result = vec![0_u8; count];
    let mut filled = 0_usize;
    while filled < count {
        match file.read_at(&mut result[filled..], filled as u64) {
            Ok(0) => {
                return Err(admission_error(
                    kind,
                    "file shrank while its bytes were read",
                ));
            }
            Ok(read) => filled += read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(admission_error(kind, error)),
        }
    }
    if FileIdentity::of(file, kind)? != before {
        return Err(admission_error(kind, "file changed during validation"));
    }
    Ok(result)
}

fn hash_bounded_file(
    file: &File,
    maximum: usize,
    kind: &'static str,
) -> Result<[u8; 32], HostAppError> {
    let bytes = read_bounded_at(file, maximum, kind)?;
    let digest = Sha256::digest(&bytes);
    let mut output = [0_u8; 32];
    output.copy_from_slice(&digest);
    Ok(output)
}

fn require_in_place(
    kind: &'static str,
    path: &Path,
    checked: &FileIdentity,
) -> Result<(), HostAppError> {
    let current = std::fs::symlink_metadata(path)
        .map_err(|error| admission_error(kind, format!("{}: {error}", path.display())))?;
    if FileIdentity::from_metadata(&current) != *checked {
        return Err(admission_error(
            kind,
            "the file changed after the Guardian checked it",
        ));
    }
    Ok(())
}

fn hash_bun(file: &File) -> Result<[u8; 32], HostAppError> {
    const KIND: &str = "bundled Bun";
    let before = FileIdentity::of(file, KIND)?;
    if before.size == 0 || before.size > MAX_LOCAL_BUN_BYTES {
        return Err(admission_error(
            KIND,
            "the size is outside the supported bound",
        ));
    }
    let digest =
        macos_bun_tree_sha256(file, before.size).map_err(|error| admission_error(KIND, error))?;
    if FileIdentity::of(file, KIND)? != before {
        return Err(admission_error(KIND, "the file changed during hashing"));
    }
    Ok(digest)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{Seek as _, SeekFrom};
    use std::os::unix::fs::symlink;
    use std::path::Path;

    use super::{
        MacLocalIntegrityPins, hash_bounded_file, open_absolute_directory, open_launch_bootstrap,
        path_is_local_app_candidate, read_bounded_at,
    };

    #[test]
    fn graph_four_and_ordinary_three_leaves_refuse_remove_and_same_size_tamper() {
        use super::{
            MACOS_LOCAL_RUNTIME_ENTRY_PATH, macos_local_launch_bootstrap_sources,
            macos_local_original_entry_bootstrap_source,
        };

        // The Core reader's exact-byte check is independent of an outer
        // ad-hoc signature: these tests mutate fixture files directly. The
        // eight actual remove/tamper + re-sign launch cases remain in the
        // shipping macOS native driver and require a signed bundle build.
        let root = tempfile::tempdir().expect("isolated fixture root");
        let canonical = root.path().canonicalize().expect("physical root");
        let selected_entry = Path::new("src/main.mjs");
        let sources = macos_local_launch_bootstrap_sources();
        assert_eq!(sources.len(), 4, "four Core-owned source leaves");
        let directory = open_absolute_directory(&canonical).expect("physical root handle");

        for original_graph in [false, true] {
            for (relative, template) in sources {
                if !original_graph && relative == MACOS_LOCAL_RUNTIME_ENTRY_PATH {
                    continue;
                }
                let source = if original_graph && relative == MACOS_LOCAL_RUNTIME_ENTRY_PATH {
                    macos_local_original_entry_bootstrap_source("src/main.mjs")
                        .expect("sealed original literal template")
                } else {
                    template.to_vec()
                };
                let path = canonical.join(relative);
                fs::create_dir_all(path.parent().expect("source parent"))
                    .expect("create source parent");
                fs::write(path, source).expect("write original owner bytes");
            }
            // This filename is ordinary app content outside the graph route.
            // The signed owner neither stages nor opens it in that mode.
            if !original_graph {
                fs::write(
                    canonical.join(MACOS_LOCAL_RUNTIME_ENTRY_PATH),
                    b"ordinary app-owned resource, not a generated preload",
                )
                .expect("ordinary resource keeps its own filename");
            }
            let selected = original_graph.then_some(selected_entry);
            assert_eq!(
                open_launch_bootstrap(&directory, selected)
                    .expect("complete admitted bootstrap")
                    .len(),
                if original_graph { 4 } else { 3 },
                "only the graph route requires the fourth leaf"
            );

            for (relative, _) in sources {
                if !original_graph && relative == MACOS_LOCAL_RUNTIME_ENTRY_PATH {
                    continue;
                }
                let path = canonical.join(relative);
                let original = fs::read(&path).expect("retained original source bytes");
                for remove in [true, false] {
                    if remove {
                        fs::remove_file(&path).expect("remove one leaf");
                    } else {
                        // Change one comment byte while keeping the exact
                        // byte length, to falsify a size-only admission.
                        let comment_end = original
                            .windows(2)
                            .position(|window| window == b"*/")
                            .expect("owner source has an initial comment");
                        let offset = (3..comment_end)
                            .find(|&i| original[i].is_ascii_alphabetic())
                            .expect("owner comment has a mutable letter");
                        let mut mutated = original.clone();
                        mutated[offset] ^= 0x20;
                        assert_eq!(mutated.len(), original.len());
                        fs::write(&path, mutated).expect("write same-size mutation");
                    }

                    let denied = open_launch_bootstrap(&directory, selected)
                        .expect_err("every missing/altered owner must refuse");
                    assert!(
                        denied.to_string().contains("installed launch bootstrap"),
                        "Core must attribute source refusal: {relative}: {denied}"
                    );
                    fs::write(&path, &original).expect("restore only owned fixture");
                }
                assert_eq!(
                    open_launch_bootstrap(&directory, selected)
                        .expect("restored source set")
                        .len(),
                    if original_graph { 4 } else { 3 }
                );
            }

            // A path alias with the correct bytes still cannot become an
            // admitted owner file. The exact app-root member must open with
            // O_NOFOLLOW, even before comparing its compiled content.
            let bootstrap = canonical.join(MACOS_LOCAL_RUNTIME_ENTRY_PATH);
            if original_graph {
                let expected = fs::read(&bootstrap).expect("fourth generated leaf");
                let outside = tempfile::NamedTempFile::new().expect("external fixture file");
                fs::write(outside.path(), &expected).expect("matching external source");
                fs::remove_file(&bootstrap).expect("remove exact leaf before alias");
                symlink(outside.path(), &bootstrap).expect("install alias");
                assert!(
                    open_launch_bootstrap(&directory, selected).is_err(),
                    "identical bytes through a symlink cannot replace an exact owner leaf"
                );
                fs::remove_file(&bootstrap).expect("remove alias");
                fs::write(&bootstrap, expected).expect("restore exact source fixture");
            } else {
                assert_eq!(
                    fs::read(&bootstrap).expect("ordinary app-owned resource"),
                    b"ordinary app-owned resource, not a generated preload",
                    "ordinary bundle content must not be replaced by Core's inert template"
                );
            }
        }
    }

    #[test]
    fn bundle_directory_identity_ignores_metadata_but_not_replacement() {
        use super::FileIdentity;

        let root = tempfile::tempdir().expect("fixture directory");
        let path = root.path().join("bundle");
        fs::create_dir(&path).expect("bundle directory");
        let retained = fs::File::open(&path).expect("retained directory");
        let of = |file| FileIdentity::of_directory(file, "fixture").expect("identity");
        let (directory, full) = (of(&retained), FileIdentity::of(&retained, "fixture"));

        // As a Finder tag does, this changes only the directory's own record.
        fs::File::open(&path)
            .expect("same directory")
            .set_modified(std::time::UNIX_EPOCH)
            .expect("change directory metadata");
        assert_eq!(of(&retained), directory);
        assert_ne!(
            FileIdentity::of(&retained, "fixture").expect("identity"),
            full.expect("identity"),
        );

        fs::rename(&path, root.path().join("moved")).expect("move the original");
        fs::create_dir(&path).expect("replacement directory");
        let replacement = fs::File::open(&path).expect("replacement");
        assert_ne!(of(&replacement), directory);
    }

    #[test]
    fn installed_file_open_reads_regular_leaf_and_refuses_directory() {
        use nix::fcntl::{FcntlArg, OFlag, fcntl};
        use std::io::Read as _;
        use std::path::Path;

        let root = tempfile::tempdir().expect("fixture directory");
        let canonical = root.path().canonicalize().expect("physical fixture path");
        fs::write(canonical.join("regular"), b"ordinary bytes").expect("regular file");
        fs::create_dir(canonical.join("directory")).expect("ordinary subdirectory");
        let directory = open_absolute_directory(&canonical).expect("retained fixture root");

        let mut regular = super::open_file(&directory, Path::new("regular"), "fixture leaf")
            .expect("admit ordinary file");
        let flags = OFlag::from_bits_truncate(
            fcntl(&regular, FcntlArg::F_GETFL).expect("read descriptor status flags"),
        );
        assert!(flags.contains(OFlag::O_NONBLOCK));
        let mut bytes = Vec::new();
        regular.read_to_end(&mut bytes).expect("read ordinary file");
        assert_eq!(bytes, b"ordinary bytes");

        let denied = super::open_file(&directory, Path::new("directory"), "fixture leaf")
            .expect_err("directory is not an installed file");
        assert_eq!(denied.code(), "KELD-CORE-036");
        assert_eq!(denied.detail, "fixture leaf: target is not a regular file");
    }

    #[test]
    fn guardian_private_bundle_digest_fields_require_exact_canonical_hex() {
        let bun = "0123456789abcdef".repeat(4);
        let boot = "ff".repeat(32);
        let policy = "00".repeat(32);
        let pins = MacLocalIntegrityPins::from_encoded(&bun, &boot, &policy)
            .expect("exact private bundle digest fields");
        assert_eq!(&pins.bun_tree_sha256()[..4], &[0x01, 0x23, 0x45, 0x67]);
        assert_eq!(&pins.bun_tree_sha256()[28..], &[0x89, 0xab, 0xcd, 0xef]);
        assert_eq!(
            pins.to_encoded(),
            [bun.clone(), boot.clone(), policy.clone()]
        );

        for invalid in [
            String::new(),
            String::from("0"),
            String::from("00"),
            "1".repeat(63),
            "1".repeat(65),
            "G".repeat(64),
            "é".repeat(64),
            format!(" {} ", "a".repeat(62)),
        ] {
            assert!(
                MacLocalIntegrityPins::from_encoded(&invalid, &boot, &policy).is_err(),
                "malformed parent-selected digest must be rejected: {invalid:?}",
            );
        }
        assert!(MacLocalIntegrityPins::from_encoded(&bun, "FF", &policy).is_err());
        assert!(MacLocalIntegrityPins::from_encoded(&bun, &boot, "nan").is_err());
    }

    #[test]
    fn installed_candidate_requires_exact_anchored_app_shape() {
        for candidate in [
            "/Applications/App.app/Contents/MacOS/keld-host",
            "/tmp/An Example.app/Contents/MacOS/keld-host",
        ] {
            assert!(path_is_local_app_candidate(std::path::Path::new(candidate)));
        }
        for rejected in [
            "/tmp/keld-host",
            "/tmp/App/Contents/MacOS/keld-host",
            "App.app/Contents/MacOS/keld-host",
        ] {
            assert!(!path_is_local_app_candidate(std::path::Path::new(rejected)));
        }
        let nonce = "0123456789abcdef0123456789abcdef";
        assert!(!path_is_local_app_candidate(std::path::Path::new(
            &format!("/tmp/My.app/.keld/dev/{nonce}/keld-host")
        )));
        for bundled in [
            format!("/tmp/App.app/Contents/MacOS/.keld/dev/{nonce}/keld-host"),
            format!("/tmp/App.app/Contents/Resources/My.app/.keld/dev/{nonce}/keld-host"),
            format!("/tmp/App.app/.keld/dev/{nonce}/other"),
            format!("/tmp/App.app/.keld/dev/{}/keld-host", &nonce[1..]),
            format!("/tmp/App.app/dev/{nonce}/keld-host"),
            String::from("/tmp/App.app/keld-host"),
        ] {
            assert!(
                path_is_local_app_candidate(std::path::Path::new(&bundled)),
                "{bundled}"
            );
        }
        for malformed in [
            "/tmp/App.app/Contents/MacOS/other",
            "/tmp/App.app/Contents/Helpers/keld-host",
            "/tmp/App.app/Contents/MacOS/renamed",
            "/tmp/App.app/Contents/something-else",
        ] {
            assert!(path_is_local_app_candidate(std::path::Path::new(malformed)));
            assert!(!super::path_has_exact_local_host_layout(
                std::path::Path::new(malformed)
            ));
        }
    }

    #[test]
    fn metadata_reader_preserves_shared_offset_and_checks_bound() {
        let temp = tempfile::tempdir().expect("owned fixture");
        let path = temp.path().join("policy");
        fs::write(&path, b"abc").expect("write");
        let mut file = fs::File::open(&path).expect("open");
        file.seek(SeekFrom::End(0)).expect("end");
        assert_eq!(read_bounded_at(&file, 3, "fixture").expect("read"), b"abc");
        assert_eq!(file.stream_position().expect("position"), 3);
        assert!(read_bounded_at(&file, 2, "fixture").is_err());
        assert_eq!(
            hash_bounded_file(&file, 3, "fixture").expect("sha256"),
            [
                0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
                0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
                0xf2, 0x00, 0x15, 0xad,
            ],
        );
    }

    #[test]
    fn checked_file_that_is_replaced_or_edited_is_not_in_place() {
        use super::{FileIdentity, require_in_place};

        let temp = tempfile::tempdir().expect("owned fixture");
        let (path, other) = (temp.path().join("bun"), temp.path().join("other"));
        fs::write(&path, b"checked").expect("file");
        fs::write(&other, b"checked").expect("same bytes");
        let of = |path| {
            let file = fs::File::open(path).expect("open");
            FileIdentity::of(&file, "fixture").expect("identity")
        };
        let checked = of(&path);
        require_in_place("fixture", &path, &checked).expect("untouched");
        fs::rename(&other, &path).expect("replace");
        require_in_place("fixture", &path, &checked).expect_err("another file");
        let checked = of(&path);
        fs::write(&path, b"edited, longer").expect("edit in place");
        require_in_place("fixture", &path, &checked).expect_err("edited file");
        fs::remove_file(&path).expect("remove");
        require_in_place("fixture", &path, &checked).expect_err("missing file");
    }

    #[test]
    fn local_bundle_root_refuses_ancestor_symlink() {
        let temp = tempfile::tempdir().expect("owned fixture");
        let canonical = temp.path().canonicalize().expect("canonical fixture");
        let real = canonical.join("real");
        fs::create_dir(&real).expect("real directory");
        symlink(&real, canonical.join("alias")).expect("symlink");
        assert!(open_absolute_directory(&real).is_ok());
        assert!(open_absolute_directory(&canonical.join("alias")).is_err());
    }

    #[test]
    fn sealed_layout_refuses_every_item_that_the_package_does_not_define() {
        use super::check_sealed_layout;

        let temp = tempfile::tempdir().expect("owned fixture");
        let bundle = temp.path().join("My.app");
        for directory in [
            "Contents/MacOS",
            "Contents/Helpers",
            "Contents/_CodeSignature",
            "Contents/Resources/app/src",
        ] {
            fs::create_dir_all(bundle.join(directory)).expect("bundle directory");
        }
        for file in [
            "Contents/Info.plist",
            "Contents/MacOS/keld-host",
            "Contents/Helpers/bun",
            "Contents/_CodeSignature/CodeResources",
            "Contents/Resources/app/anything",
        ] {
            fs::write(bundle.join(file), b"x").expect("bundle file");
        }
        check_sealed_layout(&bundle, false).expect("the package's own layout");

        for file in [
            "extra",
            "Contents/extra",
            "Contents/MacOS/extra",
            "Contents/Helpers/extra",
            "Contents/_CodeSignature/extra",
            "Contents/Resources/extra",
            // Only a package with an icon has this one.
            "Contents/Resources/app.icns",
            // Only a development stage has its Host here.
            "Contents/Resources/app/keld-host",
        ] {
            let path = bundle.join(file);
            fs::write(&path, b"x").expect("extra file");
            let error = check_sealed_layout(&bundle, false).expect_err(file);
            assert!(error.to_string().contains(file), "{error}");
            fs::remove_file(&path).expect("remove extra file");
        }
        fs::write(bundle.join("Contents/Resources/app.icns"), b"x").expect("icon");
        check_sealed_layout(&bundle, true).expect("layout with an icon");

        let note = bundle.join("Contents/Helpers/.DS_Store");
        fs::write(&note, b"x").expect("Finder file");
        fs::write(bundle.join("Icon\r"), b"x").expect("Finder's icon");
        check_sealed_layout(&bundle, true).expect("Finder's own file");
        fs::remove_file(&note).expect("remove Finder file");
        fs::create_dir(&note).expect("directory with Finder's name");
        assert!(check_sealed_layout(&bundle, true).is_err());
        fs::remove_dir(&note).expect("remove directory");

        let resources = bundle.join("Contents/_CodeSignature/CodeResources");
        fs::remove_file(&resources).expect("remove Apple's list");
        assert!(check_sealed_layout(&bundle, true).is_err());
        fs::write(&resources, b"x").expect("restore Apple's list");
        check_sealed_layout(&bundle, true).expect("complete layout");

        let bun = bundle.join("Contents/Helpers/bun");
        fs::remove_file(&bun).expect("remove Bun");
        symlink("/bin/sh", &bun).expect("link in place of Bun");
        assert!(check_sealed_layout(&bundle, true).is_err());
    }
}
