//! One owned native packaging transaction. Tool arguments never pass through a shell.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustix::fs::{Dir, Mode, OFlags, RenameFlags, openat, renameat_with};
use sha2::Digest as _;

use crate::{
    MACOS_APP_RELATIVE_PATH, MACOS_BUN_RELATIVE_PATH, MACOS_HOST_EXECUTABLE, MACOS_LOCAL_TARGET,
    macos_bun_tree_sha256,
};

use super::capture::{
    Capture, FileReceipt, Identity, MAX_BUNDLE_COMPONENTS, copy_executable, create_0755_directory,
    digest_file, digest_retained_file, enforce_0755_directory, executable_mode, hex, open_absolute,
    write_new,
};
use super::compile::{Compilation, Staged, compile_main};
use super::tool_output::{ToolOutput, command, plist_json, run, run_with_timeout};
use super::{
    MacosGraphCompiled, MacosMain, MacosMainRequest, MacosPackError, MacosPackageInput,
    ProducedMacosLocal,
};

type NoGraphCompiler =
    fn(&Path, &File, &[FileReceipt]) -> Result<MacosGraphCompiled, MacosPackError>;

struct AppAssembly {
    input_host: FileReceipt,
    input_bun: FileReceipt,
    main: MacosMain,
    supervised_sha256: [u8; 32],
    captured: Vec<FileReceipt>,
    signed: Vec<FileReceipt>,
    tools: BTreeMap<&'static str, ToolOutput>,
}

pub(super) fn produce(input: &MacosPackageInput) -> Result<ProducedMacosLocal, MacosPackError> {
    produce_transaction(input, None::<NoGraphCompiler>)
}

pub(super) fn produce_with_graph<E, F>(
    input: &MacosPackageInput,
    finalize: F,
) -> Result<ProducedMacosLocal, MacosPackError>
where
    E: std::fmt::Display,
    F: FnOnce(&Path, &File, &[FileReceipt]) -> Result<MacosGraphCompiled, E>,
{
    produce_transaction(
        input,
        Some(move |path: &Path, root: &File, members: &[FileReceipt]| {
            finalize(path, root, members)
                .map_err(|error| MacosPackError::new("graph compilation", error))
        }),
    )
}

fn produce_transaction<F>(
    input: &MacosPackageInput,
    finalize: Option<F>,
) -> Result<ProducedMacosLocal, MacosPackError>
where
    F: FnOnce(&Path, &File, &[FileReceipt]) -> Result<MacosGraphCompiled, MacosPackError>,
{
    input
        .metadata
        .validate()
        .map_err(|error| MacosPackError::new("metadata", error))?;
    let app_name = artifact_name(&input.metadata.name, "app")?;
    let dmg_name = artifact_name(&input.metadata.name, "dmg")?;
    let capture = if finalize.is_some() {
        Capture::plan_graph(input)?
    } else {
        Capture::plan(input)?
    };
    let (output, output_parent, output_name) = output_path(&input.project_root, &input.out_dir)?;
    capture.reject_output_overlap(&output, input)?;
    let parent = open_absolute(&output_parent, true)?;
    let parent_identity = parent
        .metadata()
        .map_err(|error| MacosPackError::new("output parent", error))?;
    let staging = tempfile::Builder::new()
        .prefix(".keld-macos-build-")
        .tempdir_in(&output_parent)
        .map_err(|error| MacosPackError::new("owned staging", error))?;
    let publish = staging.path().join("publish");
    let dmg_source = staging.path().join("image-source");
    fs::create_dir(&publish)
        .and_then(|()| fs::create_dir(&dmg_source))
        .map_err(|error| MacosPackError::new("owned staging", error))?;
    let app = dmg_source.join(&app_name);
    let mut assembly = assemble_signed_app(input, &capture, staging.path(), &app, finalize)?;
    symlink("/Applications", dmg_source.join("Applications"))
        .map_err(|error| MacosPackError::new("Applications shortcut", error))?;
    let dmg = publish.join(&dmg_name);
    let full = staging.path().join("uncompressed.dmg");
    let created = match create_image(&dmg_source, &input.metadata.name, &assembly.signed, &full) {
        Ok(output) => output,
        Err(failure) => return Err(failure.finish(staging)),
    };
    assembly.tools.insert("dmg-create", created);
    assembly
        .tools
        .insert("dmg-compress", compress_image(&full, &dmg)?);
    fs::remove_file(&full).map_err(|error| MacosPackError::new("owned staging", error))?;
    assembly.tools.insert(
        "dmg-verify",
        run(
            command("/usr/bin/hdiutil")
                .args(["verify", "-nocache"])
                .arg(&dmg),
            "DMG integrity",
        )?,
    );
    let dmg_round_trip = match verify_dmg_copy(
        staging.path(),
        &dmg,
        &app_name,
        &assembly.signed,
        assembly.supervised_sha256,
    ) {
        Ok(outputs) => outputs,
        Err(failure) => return Err(failure.finish(staging)),
    };
    assembly.tools.extend(dmg_round_trip);
    write_receipt(input, &app, &dmg, &app_name, &assembly, &publish)?;
    fs::rename(&app, publish.join(&app_name))
        .map_err(|error| MacosPackError::new("final bundle staging", error))?;
    let reopened_parent = open_absolute(&output_parent, true)?;
    let current_identity = reopened_parent
        .metadata()
        .map_err(|error| MacosPackError::new("output parent recheck", error))?;
    if (parent_identity.dev(), parent_identity.ino())
        != (current_identity.dev(), current_identity.ino())
    {
        return Err(MacosPackError::new(
            "output parent recheck",
            "destination parent changed during the build",
        ));
    }
    let staging_root = open_absolute(staging.path(), true)?;
    renameat_with(
        &staging_root,
        "publish",
        &parent,
        &output_name,
        RenameFlags::NOREPLACE,
    )
    .map_err(|error| MacosPackError::new("exclusive atomic publication", error))?;
    Ok(ProducedMacosLocal {
        app: output.join(app_name),
        dmg: output.join(dmg_name),
        receipt: output.join("artifact-receipt.json"),
        directory: output,
        main: assembly.main,
    })
}

/// Assemble and sign one app candidate; the returned inventory reflects bytes
/// and modes observed after the outer signature, never the unsigned inputs.
fn assemble_signed_app<F>(
    input: &MacosPackageInput,
    capture: &Capture,
    work: &Path,
    app: &Path,
    finalize: Option<F>,
) -> Result<AppAssembly, MacosPackError>
where
    F: FnOnce(&Path, &File, &[FileReceipt]) -> Result<MacosGraphCompiled, MacosPackError>,
{
    for directory in [
        PathBuf::new(),
        PathBuf::from("Contents"),
        PathBuf::from("Contents/MacOS"),
        PathBuf::from("Contents/Helpers"),
        PathBuf::from("Contents/Resources"),
        PathBuf::from(MACOS_APP_RELATIVE_PATH),
    ] {
        let target = app.join(directory);
        create_0755_directory(&target)
            .map_err(|error| MacosPackError::new("bundle layout", error))?;
    }
    let app_root = app.join(MACOS_APP_RELATIVE_PATH);
    let captured = capture.materialize(&app_root)?;
    let (captured, graph_snapshot) = match finalize {
        Some(compile) => {
            let mut snapshot = CopiedTree::capture(&app_root)?;
            if snapshot.observation.members != captured {
                return Err(MacosPackError::new(
                    "copied graph inputs",
                    "copied content differs from the sole capture owner's receipt",
                ));
            }
            let compiled = compile(&app_root, &snapshot.root, &captured)?;
            snapshot.recheck()?;
            snapshot.write_compiled(compiled)?;
            (snapshot.observation.members.clone(), Some(snapshot))
        }
        None => (captured, None),
    };
    if let Some(icon) = &input.icon {
        capture.copy_icon(icon, &app.join("Contents/Resources/app.icns"))?;
    }
    let host_path = app.join("Contents/MacOS").join(MACOS_HOST_EXECUTABLE);
    let bun_path = app.join(MACOS_BUN_RELATIVE_PATH);
    let input_host = copy_executable(&input.project_root, &input.host, &host_path)?;
    let input_bun = copy_executable(&input.project_root, &input.bun, &bun_path)?;
    let mut tools = BTreeMap::new();
    tools.insert(
        "host-build-commands",
        verify_macho(&host_path, &input.metadata.minimum_system_version)?,
    );
    tools.insert(
        "bun-build-commands",
        verify_macho(&bun_path, &input.metadata.minimum_system_version)?,
    );
    let main = select_main(input, work, &app_root, &bun_path, graph_snapshot.is_some())?;
    let compiled_main = matches!(main, MacosMain::Compiled { .. });
    let supervised_sha256 = if compiled_main {
        tools.insert(
            "compiled-main-build-commands",
            verify_macho(&bun_path, &input.metadata.minimum_system_version)?,
        );
        digest_file(&bun_path)?
    } else {
        input.bun.sha256
    };
    tools.insert("plist", write_metadata(input, compiled_main, app)?);
    if let Some(snapshot) = &graph_snapshot {
        snapshot.recheck()?;
    }
    tools.extend(sign_bundle(input, app, &bun_path)?);
    // Signing may update the Host outside the graph, but never its retained
    // app payload. Detect even byte-identical member replacement during sealing.
    if let Some(snapshot) = &graph_snapshot {
        snapshot.recheck()?;
    }
    // Apple's codesign may create its signature directory and CodeResources
    // under the caller's restrictive umask. Normalize owned metadata through
    // no-follow handles before final signature and copied-inventory verification.
    normalize_bundle_directories(app)?;
    for path in [
        "Contents/Info.plist",
        "Contents/_CodeSignature/CodeResources",
    ] {
        normalize_generated_file_mode(&app.join(path))?;
    }
    tools.insert("outer-verification", verify_app(app)?);
    executable_mode(&host_path)?;
    executable_mode(&bun_path)?;
    if digest_file(&bun_path)? != supervised_sha256 {
        return Err(MacosPackError::new(
            "post-sign Bun pin",
            "outer signing changed the pinned Bun or the compiled main",
        ));
    }
    Ok(AppAssembly {
        input_host,
        input_bun,
        main,
        supervised_sha256,
        captured,
        signed: inventory(app)?,
        tools,
    })
}

/// Writes the sealed Info.plist. It starts the digest chain that installed
/// admission follows, so it names the files as they are in the bundle.
fn write_metadata(
    input: &MacosPackageInput,
    compiled_main: bool,
    app: &Path,
) -> Result<ToolOutput, MacosPackError> {
    let mut metadata = input.metadata.clone();
    metadata.compiled_main = compiled_main;
    let bun = open_absolute(&app.join(MACOS_BUN_RELATIVE_PATH), false)?;
    metadata.bun_tree_sha256 = bun
        .metadata()
        .and_then(|found| macos_bun_tree_sha256(&bun, found.len()))
        .map_err(|error| MacosPackError::new("bundled Bun digest", error))?;
    metadata.boot_sha256 = digest_file(&app.join(MACOS_APP_RELATIVE_PATH).join("keld.boot.json"))?;
    metadata.icon_sha256 = match &input.icon {
        Some(_) => Some(digest_file(&app.join("Contents/Resources/app.icns"))?),
        None => None,
    };
    let plist = metadata
        .to_plist()
        .map_err(|error| MacosPackError::new("metadata", error))?;
    let plist_path = app.join("Contents/Info.plist");
    write_new(&plist_path, &plist)?;
    run(
        command("/usr/bin/plutil").arg("-lint").arg(&plist_path),
        "Info.plist validation",
    )
}

/// Builds the main that the request names, once and before signing (GH-1704 D-1).
///
/// A compiled program takes the place of the copied Bun, so installed admission
/// binds it like an ordinary Bun.
fn select_main(
    input: &MacosPackageInput,
    work: &Path,
    app_root: &Path,
    bun_path: &Path,
    graph: bool,
) -> Result<MacosMain, MacosPackError> {
    let MacosMainRequest::Compiled(request) = &input.main else {
        return Ok(MacosMain::Ordinary { reasons: vec![] });
    };
    if !graph {
        return Ok(MacosMain::Ordinary {
            reasons: vec![String::from(
                "the application has no approved module graph (graphSource in keld.build.ts)",
            )],
        });
    }
    let staged = Staged {
        app_root,
        bun: bun_path,
        work,
        entry: &input.entry,
        generated: input.generated.iter().map(|file| &*file.path).collect(),
    };
    match compile_main(&staged, request)? {
        Compilation::Ineligible(reasons) => Ok(MacosMain::Ordinary { reasons }),
        Compilation::Program(program) => {
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755))
                .and_then(|()| fs::rename(&program, bun_path))
                .map_err(|error| MacosPackError::new("compiled main", error))?;
            Ok(MacosMain::Compiled {
                accepted_warnings: request.accepted_warnings.clone(),
            })
        }
    }
}

/// Verify already signed nested Bun before signing the containing application.
/// Sign the outer app once, without recursive signing of nested code.
fn sign_bundle(
    input: &MacosPackageInput,
    app: &Path,
    bun_path: &Path,
) -> Result<BTreeMap<&'static str, ToolOutput>, MacosPackError> {
    let mut tools = BTreeMap::new();
    tools.insert(
        "bun-input-signature",
        run(
            command("/usr/bin/codesign")
                .args(["--verify", "--strict", "--verbose=2"])
                .arg(bun_path),
            "nested Bun signature",
        )?,
    );
    tools.insert(
        "bun-signature-facts",
        run(
            command("/usr/bin/codesign")
                .args(["--display", "--verbose=4", "--entitlements", "-"])
                .arg(bun_path),
            "nested Bun signature facts",
        )?,
    );
    tools.insert(
        "outer-sign",
        run(
            command("/usr/bin/codesign")
                .args(["--sign", "-", "--force", "--timestamp=none", "--identifier"])
                .arg(&input.metadata.app_id)
                .arg(app),
            "outer application signing",
        )?,
    );
    let facts = run(
        command("/usr/bin/codesign")
            .args(["--display", "--verbose=4"])
            .arg(app),
        "outer signature facts",
    )?;
    verify_signature_facts(&facts, &input.metadata.app_id)?;
    tools.insert("outer-signature-facts", facts);
    Ok(tools)
}

fn normalize_bundle_directories(root: &Path) -> Result<(), MacosPackError> {
    enforce_0755_directory(root)?;
    for entry in
        fs::read_dir(root).map_err(|error| MacosPackError::new("signed directories", error))?
    {
        let entry = entry.map_err(|error| MacosPackError::new("signed directories", error))?;
        let metadata = fs::symlink_metadata(entry.path())
            .map_err(|error| MacosPackError::new("signed directories", error))?;
        if metadata.is_dir() {
            normalize_bundle_directories(&entry.path())?;
        } else if !metadata.is_file() {
            return Err(MacosPackError::new(
                "signed directories",
                "bundle contains a symlink or special file while normalizing directory modes",
            ));
        }
    }
    Ok(())
}

fn normalize_generated_file_mode(path: &Path) -> Result<(), MacosPackError> {
    let file = open_absolute(path, false)?;
    if !file
        .metadata()
        .map_err(|error| MacosPackError::new("generated metadata mode", error))?
        .is_file()
    {
        return Err(MacosPackError::new(
            "generated metadata mode",
            "generated signed metadata must remain a regular file",
        ));
    }
    file.set_permissions(fs::Permissions::from_mode(0o644))
        .map_err(|error| MacosPackError::new("generated metadata mode", error))?;
    if file
        .metadata()
        .map_err(|error| MacosPackError::new("generated metadata mode", error))?
        .mode()
        & 0o7777
        != 0o644
    {
        return Err(MacosPackError::new(
            "generated metadata mode",
            "generated signed metadata must have exact mode 0644",
        ));
    }
    Ok(())
}

/// Writes one staged folder to an uncompressed disk image.
///
/// Left alone, `hdiutil` sizes its working volume from the disk blocks the
/// files occupy at that moment. A file with fewer blocks than its length then
/// fails with "No space left on device" on a disk that has room.
///
/// A failed or killed `hdiutil create` can leave its working volume attached,
/// so a failure recovers that exact image before the caller drops the staging.
///
/// Another process, such as Spotlight or a malware scan, can hold that volume for
/// longer than `hdiutil` waits to detach it. That "Resource busy" is not about the
/// input, so the whole step runs again, three times at most.
pub(super) fn create_image(
    source: &Path,
    volume: &str,
    members: &[FileReceipt],
    image: &Path,
) -> Result<ToolOutput, DmgCopyFailure> {
    create_image_with(source, volume, members, image, run)
}

pub(super) fn retry_busy_creation(
    image: &Path,
    mut create: impl FnMut() -> Result<ToolOutput, DmgCopyFailure>,
) -> Result<ToolOutput, DmgCopyFailure> {
    // Only a file that these attempts wrote may be removed.
    let ours = !image.exists();
    let mut attempt = 1;
    loop {
        match create() {
            Err(DmgCopyFailure::Clean(mut error))
                if ours && error.detail.ends_with("Resource busy") =>
            {
                // Some `hdiutil` versions leave the unfinished image behind, and
                // the next attempt refuses a path that exists.
                if let Err(cause) = fs::remove_file(image)
                    && cause.kind() != std::io::ErrorKind::NotFound
                {
                    let note = format!("; the unfinished image stays: {cause}");
                    error.detail.push_str(&note);
                    return Err(DmgCopyFailure::Clean(error));
                }
                if attempt == 3 {
                    error.detail.push_str(" on each of 3 attempts");
                    return Err(DmgCopyFailure::Clean(error));
                }
                attempt += 1;
            }
            Ok(mut output) if attempt > 1 => {
                // The build receipt keeps this line.
                let note = format!("keld: created on attempt {attempt}\n");
                output.stderr.push_str(&note);
                return Ok(output);
            }
            settled => return settled,
        }
    }
}

pub(super) fn create_image_with(
    source: &Path,
    volume: &str,
    members: &[FileReceipt],
    image: &Path,
    mut create: impl FnMut(
        &mut std::process::Command,
        &'static str,
    ) -> Result<ToolOutput, MacosPackError>,
) -> Result<ToolOutput, DmgCopyFailure> {
    retry_busy_creation(image, || {
        create(
            command("/usr/bin/hdiutil")
                .args(["create", "-srcfolder"])
                .arg(source)
                .args(["-format", "UDRO", "-volname"])
                .arg(volume)
                .arg("-size")
                .arg(format!("{}k", image_kib(members)))
                .arg(image),
            "DMG creation",
        )
        .map_err(|error| cleanup_early_attachment(error, image, image))
    })
}

/// Compresses a finished image with LZMA, which every supported macOS can open.
///
/// `hdiutil create` compresses while it still writes the volume, so its result keeps
/// what was overwritten: 16 MB of draw.io's image. A separate step has none of it.
fn compress_image(full: &Path, image: &Path) -> Result<ToolOutput, MacosPackError> {
    run(
        command("/usr/bin/hdiutil")
            .arg("convert")
            .arg(full)
            .args(["-format", "ULMO", "-o"])
            .arg(image),
        "DMG compression",
    )
}

/// Working volume size from exact file lengths: whole 4 KiB blocks, one more
/// per member for its records, then a tenth and 16 MiB for the file system.
/// Unused space compresses away.
fn image_kib(members: &[FileReceipt]) -> u64 {
    let blocks = members.iter().fold(0_u64, |total, member| {
        total.saturating_add(member.size.unwrap_or(0).div_ceil(4096).saturating_add(1))
    });
    let content = blocks.saturating_mul(4);
    content
        .saturating_add(content / 10)
        .saturating_add(16 * 1024)
}

/// An external evidence record: only the installed Core/Guardian seal and
/// same opened inputs may grant launch authority, never this JSON receipt.
fn write_receipt(
    input: &MacosPackageInput,
    app: &Path,
    dmg: &Path,
    app_name: &str,
    assembly: &AppAssembly,
    publish: &Path,
) -> Result<(), MacosPackError> {
    let final_host = hex(&digest_file(
        &app.join("Contents/MacOS").join(MACOS_HOST_EXECUTABLE),
    )?);
    let final_bun = hex(&digest_file(&app.join(MACOS_BUN_RELATIVE_PATH))?);
    let dmg_sha256 = hex(&digest_file(dmg)?);
    let os = run(
        command("/usr/bin/sw_vers").arg("-productVersion"),
        "OS version receipt",
    )?;
    let developer_tools = run(
        command("/usr/bin/xcrun").arg("--version"),
        "developer tools receipt",
    )?;
    let tool_digests = [
        "/usr/bin/codesign",
        "/usr/bin/hdiutil",
        "/usr/bin/plutil",
        "/usr/bin/ditto",
    ]
    .into_iter()
    .map(|path| Ok((path, hex(&digest_file(Path::new(path))?))))
    .collect::<Result<BTreeMap<_, _>, MacosPackError>>()?;
    let receipt = serde_json::json!({
        "schema": 1,
        "artifactClass": "local-adhoc",
        "target": MACOS_LOCAL_TARGET,
        "application": { "id": input.metadata.app_id, "name": input.metadata.name, "declaredVersion": input.metadata.version, "declaredBundleVersion": input.metadata.bundle_version, "declaredMinimumSystemVersion": input.metadata.minimum_system_version },
        "inputHost": { "declaredVersion": input.host.version, "file": assembly.input_host },
        "inputBun": { "declaredVersion": input.bun.version, "file": assembly.input_bun },
        "imagePayload": { "application": app_name, "applicationsShortcut": "/Applications" },
        "capturedApplicationFiles": assembly.captured,
        "signedApplicationFiles": assembly.signed,
        "main": assembly.main,
        "finalHostSha256": final_host, "finalBunSha256": final_bun,
        "dmgSha256": dmg_sha256,
        "osVersion": os.stdout.trim(), "developerTools": developer_tools.stdout.trim(),
        "toolSha256": tool_digests, "nativeToolResults": assembly.tools,
        "versionQualification": "declared labels only; externally qualified input versions and original app/provider commits require independent evidence",
        "installedWorkflowQualification": "required separately; assembly and copy checks do not establish application behavior"
    });
    let receipt_bytes = serde_json::to_vec_pretty(&receipt)
        .map_err(|error| MacosPackError::new("artifact receipt", error))?;
    write_new(&publish.join("artifact-receipt.json"), &receipt_bytes)
}

fn artifact_name(name: &str, extension: &str) -> Result<String, MacosPackError> {
    if name.len() > 240 || matches!(name, "." | "..") || name.contains(['/', '\\', ':']) {
        return Err(MacosPackError::new(
            "artifact name",
            "application name cannot form a macOS artifact filename",
        ));
    }
    Ok(format!("{name}.{extension}"))
}

fn output_path(
    root: &Path,
    configured: &Path,
) -> Result<(PathBuf, PathBuf, std::ffi::OsString), MacosPackError> {
    let full = root.join(configured);
    if full.components().any(|part| {
        !matches!(
            part,
            std::path::Component::RootDir | std::path::Component::Normal(_)
        )
    }) {
        return Err(MacosPackError::new(
            "output path",
            "output contains a non-normal component",
        ));
    }
    let name = full
        .file_name()
        .ok_or_else(|| MacosPackError::new("output path", "output must name a new directory"))?
        .to_owned();
    let parent = full
        .parent()
        .ok_or_else(|| MacosPackError::new("output path", "output parent is missing"))?;
    let parent = fs::canonicalize(parent).map_err(|error| {
        MacosPackError::new(
            "output path",
            format!("output parent must already exist: {error}"),
        )
    })?;
    let output = parent.join(&name);
    match fs::symlink_metadata(&output) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Ok(_) => {
            return Err(MacosPackError::new(
                "output path",
                "output already exists; refusing overwrite or reuse",
            ));
        }
        Err(error) => return Err(MacosPackError::new("output path", error)),
    }
    Ok((output, parent, name))
}

fn version_tuple(value: &str) -> Result<[u32; 3], MacosPackError> {
    let mut tuple = [0; 3];
    let pieces: Vec<_> = value.split('.').collect();
    if pieces.is_empty() || pieces.len() > tuple.len() {
        return Err(MacosPackError::new("minimum OS", "invalid version tuple"));
    }
    for (slot, piece) in tuple.iter_mut().zip(pieces) {
        *slot = piece
            .parse()
            .map_err(|error| MacosPackError::new("minimum OS", error))?;
    }
    Ok(tuple)
}

fn verify_macho(path: &Path, configured_minimum: &str) -> Result<ToolOutput, MacosPackError> {
    let architectures = run(
        command("/usr/bin/xcrun").args(["lipo", "-archs"]).arg(path),
        "input architecture",
    )?;
    if architectures.stdout.trim() != "arm64" {
        return Err(MacosPackError::new(
            "input architecture",
            "first native cell accepts exactly arm64 Mach-O inputs",
        ));
    }
    let build = run(
        command("/usr/bin/xcrun")
            .args(["vtool", "-show-build"])
            .arg(path),
        "input deployment floor",
    )?;
    let mut platforms = Vec::new();
    let mut minimums = Vec::new();
    for line in build.stdout.lines() {
        let words: Vec<_> = line.split_whitespace().collect();
        if let ["platform", platform] = words.as_slice() {
            platforms.push(*platform);
        }
        if let ["minos", minimum] = words.as_slice() {
            minimums.push(*minimum);
        }
    }
    if platforms.as_slice() != ["MACOS"] || minimums.len() != 1 {
        return Err(MacosPackError::new(
            "input deployment floor",
            "input must declare one macOS LC_BUILD_VERSION floor",
        ));
    }
    if version_tuple(configured_minimum)? < version_tuple(minimums[0])? {
        return Err(MacosPackError::new(
            "input deployment floor",
            "minimumSystemVersion understates a pinned executable requirement",
        ));
    }
    Ok(build)
}

fn verify_app(app: &Path) -> Result<ToolOutput, MacosPackError> {
    run(
        command("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict", "--verbose=2"])
            .arg(app),
        "full application signature",
    )
}

fn verify_signature_facts(facts: &ToolOutput, app_id: &str) -> Result<(), MacosPackError> {
    let combined = format!("{}\n{}", facts.stdout, facts.stderr);
    let identifiers: Vec<_> = combined
        .lines()
        .filter_map(|line| line.strip_prefix("Identifier="))
        .collect();
    if identifiers.as_slice() != [app_id] || !combined.lines().any(|line| line == "Signature=adhoc")
    {
        return Err(MacosPackError::new(
            "outer signature facts",
            "outer signature must be ad-hoc with the configured canonical identifier",
        ));
    }
    Ok(())
}

pub(super) fn inventory(root: &Path) -> Result<Vec<FileReceipt>, MacosPackError> {
    Ok(CopiedTree::capture(root)?.observation.members)
}

/// One inventory owner supplies both copy comparison and the stronger physical
/// stability proof required around the graph compiler. It never copies data.
#[derive(Debug, PartialEq, Eq)]
struct TreeObservation {
    members: Vec<FileReceipt>,
    identities: BTreeMap<String, Identity>,
}

struct CopiedTree {
    path: PathBuf,
    root: File,
    observation: TreeObservation,
}

impl CopiedTree {
    fn capture(path: &Path) -> Result<Self, MacosPackError> {
        let root = open_absolute(path, true)?;
        let observation = observe_tree(path, &root)?;
        Ok(Self {
            path: path.to_owned(),
            root,
            observation,
        })
    }

    fn recheck(&self) -> Result<(), MacosPackError> {
        if observe_tree(&self.path, &self.root)? != self.observation {
            return Err(MacosPackError::new(
                "copied graph identity",
                "copied root or member identity, membership, bytes or modes changed",
            ));
        }
        Ok(())
    }

    fn write_compiled(&mut self, compiled: MacosGraphCompiled) -> Result<(), MacosPackError> {
        if compiled.graph.is_empty()
            || compiled.graph.len() > 8 * 1024 * 1024
            || compiled.boot.is_empty()
            || compiled.boot.len() > 64 * 1024
        {
            return Err(MacosPackError::new(
                "compiled graph bounds",
                "graph must contain 1..=8 MiB and boot 1..=64 KiB; empty placeholders are forbidden",
            ));
        }
        super::capture::require_inert_generated("keld.stage-graph.json", &compiled.graph)?;
        super::capture::require_inert_generated("keld.boot.json", &compiled.boot)?;
        for (name, bytes) in [
            ("keld.stage-graph.json", compiled.graph),
            ("keld.boot.json", compiled.boot),
        ] {
            let mut file: File = openat(
                &self.root,
                name,
                OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::RUSR | Mode::WUSR,
            )
            .map_err(|error| MacosPackError::new("exclusive graph leaf", error))?
            .into();
            file.write_all(&bytes)
                .and_then(|()| file.set_permissions(fs::Permissions::from_mode(0o644)))
                .and_then(|()| file.sync_all())
                .map_err(|error| MacosPackError::new("compiled graph write", error))?;
            let metadata = file
                .metadata()
                .map_err(|error| MacosPackError::new("compiled graph identity", error))?;
            if metadata.len() != bytes.len() as u64 || metadata.mode() & 0o7777 != 0o644 {
                return Err(MacosPackError::new(
                    "compiled graph identity",
                    "generated leaf length or mode changed",
                ));
            }
            let digest = digest_retained_file(&file)?;
            if digest != <[u8; 32]>::from(sha2::Sha256::digest(&bytes)) {
                return Err(MacosPackError::new(
                    "compiled graph identity",
                    "generated bytes changed while written",
                ));
            }
            self.observation.members.push(FileReceipt::file(
                name.to_owned(),
                bytes.len() as u64,
                0o644,
                hex(&digest),
            ));
            if self
                .observation
                .identities
                .insert(name.to_owned(), Identity::of(&metadata))
                .is_some()
            {
                return Err(MacosPackError::new(
                    "compiled graph identity",
                    "generated authority leaf was already present",
                ));
            }
        }
        // Only these two exclusive root-leaf creates may change directory times.
        // The retained root's inode and mode, and every pre-existing member's
        // complete identity, remain fixed. Do not recapture a replaced tree.
        let current_root = Identity::of(
            &self
                .root
                .metadata()
                .map_err(|error| MacosPackError::new("compiled graph root", error))?,
        );
        let expected_root = self.observation.identities.get_mut(".").ok_or_else(|| {
            MacosPackError::new("compiled graph root", "retained root identity missing")
        })?;
        if !expected_root.same_object_and_mode(&current_root) {
            return Err(MacosPackError::new(
                "compiled graph root",
                "copied root changed during fixed leaf writes",
            ));
        }
        *expected_root = current_root;
        self.observation.members.sort_by(|a, b| a.path.cmp(&b.path));
        self.recheck()
    }
}

fn observe_tree(path: &Path, root: &File) -> Result<TreeObservation, MacosPackError> {
    let before = Identity::of(
        &root
            .metadata()
            .map_err(|error| MacosPackError::new("inventory root", error))?,
    );
    check_root_path(path, &before)?;
    let mut observation = TreeObservation {
        members: Vec::new(),
        identities: BTreeMap::new(),
    };
    let mut bytes = 0_u64;
    observe_member(root, ".", &mut observation, &mut bytes)?;
    if Identity::of(
        &root
            .metadata()
            .map_err(|error| MacosPackError::new("inventory root", error))?,
    ) != before
    {
        return Err(MacosPackError::new(
            "inventory root",
            "root changed while observed",
        ));
    }
    check_root_path(path, &before)?;
    observation.members.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(observation)
}

fn check_root_path(path: &Path, expected: &Identity) -> Result<(), MacosPackError> {
    let reopened = open_absolute(path, true)?;
    if Identity::of(
        &reopened
            .metadata()
            .map_err(|error| MacosPackError::new("inventory root path", error))?,
    ) != *expected
    {
        return Err(MacosPackError::new(
            "inventory root path",
            "path no longer identifies the retained copied root",
        ));
    }
    Ok(())
}

fn inventory_names(file: &File, count: usize) -> Result<Vec<String>, MacosPackError> {
    let mut names = Vec::new();
    for entry in
        Dir::read_from(file).map_err(|error| MacosPackError::new("inventory directory", error))?
    {
        let entry = entry.map_err(|error| MacosPackError::new("inventory directory", error))?;
        let name = entry
            .file_name()
            .to_str()
            .map_err(|error| MacosPackError::new("inventory name", error))?;
        if matches!(name, "." | "..") {
            continue;
        }
        if names.len() + count >= 100_032 {
            return Err(MacosPackError::new(
                "inventory bound",
                "bundle inventory member limit exceeded",
            ));
        }
        names.push(name.to_owned());
    }
    names.sort();
    Ok(names)
}

fn observe_member(
    file: &File,
    relative: &str,
    observed: &mut TreeObservation,
    bytes: &mut u64,
) -> Result<(), MacosPackError> {
    if observed.members.len() >= 100_032 || relative.split('/').count() > MAX_BUNDLE_COMPONENTS {
        return Err(MacosPackError::new(
            "inventory bound",
            "bundle inventory member or depth limit exceeded",
        ));
    }
    if relative != "." {
        super::capture::relative(relative)?;
    }
    let metadata = file
        .metadata()
        .map_err(|error| MacosPackError::new("inventory member", error))?;
    let identity = Identity::of(&metadata);
    if metadata.is_dir() {
        if metadata.mode() & 0o7777 != 0o755 {
            return Err(MacosPackError::new(
                "directory mode",
                "owned bundle directory must have exact mode 0755",
            ));
        }
        observed
            .members
            .push(FileReceipt::directory(relative.to_owned(), 0o755));
        for name in inventory_names(file, observed.members.len())? {
            let child: File = openat(
                file,
                name.as_str(),
                OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|error| MacosPackError::new("inventory no-follow open", error))?
            .into();
            let child_name = if relative == "." {
                name
            } else {
                format!("{relative}/{name}")
            };
            observe_member(&child, &child_name, observed, bytes)?;
        }
    } else if metadata.is_file() {
        *bytes = bytes
            .checked_add(metadata.len())
            .filter(|size| *size <= 10 * 1024 * 1024 * 1024)
            .ok_or_else(|| {
                MacosPackError::new("inventory bound", "bundle inventory byte limit exceeded")
            })?;
        observed.members.push(FileReceipt::file(
            relative.to_owned(),
            metadata.len(),
            metadata.mode() & 0o7777,
            hex(&digest_retained_file(file)?),
        ));
    } else {
        return Err(MacosPackError::new(
            "inventory member",
            "bundle contains a symlink or special file",
        ));
    }
    if Identity::of(
        &file
            .metadata()
            .map_err(|error| MacosPackError::new("inventory recheck", error))?,
    ) != identity
    {
        return Err(MacosPackError::new(
            "inventory recheck",
            "member changed while observed",
        ));
    }
    if observed
        .identities
        .insert(relative.to_owned(), identity)
        .is_some()
    {
        return Err(MacosPackError::new(
            "inventory member",
            "duplicate member name",
        ));
    }
    Ok(())
}

/// How long one cleanup command may run, and how long a busy one may start again.
const CLEANUP_LIMIT: Duration = Duration::from_secs(15);

struct MountedImage {
    device: String,
    attached: bool,
}

fn valid_disk_device(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("/dev/disk") else {
        return false;
    };
    let disk_digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let rest = &rest[disk_digits..];
    disk_digits > 0
        && (rest.is_empty()
            || rest.strip_prefix('s').is_some_and(|partition| {
                !partition.is_empty() && partition.bytes().all(|byte| byte.is_ascii_digit())
            }))
}

fn attached_device(entities: &[serde_json::Value]) -> Option<String> {
    let devices: Vec<_> = entities
        .iter()
        .filter_map(|entity| entity.get("dev-entry").and_then(serde_json::Value::as_str))
        .filter(|device| valid_disk_device(device))
        .collect();
    // hdiutil may report a whole image device followed by a mounted partition.
    // Detach the owning image device, never a guessed disk or a mountpoint string.
    devices
        .iter()
        .copied()
        .find(|path| {
            path.strip_prefix("/dev/disk")
                .is_some_and(|suffix| suffix.bytes().all(|byte| byte.is_ascii_digit()))
        })
        .or_else(|| devices.first().copied())
        .map(str::to_owned)
}

fn observed_image_path_matches(image: &serde_json::Value, expected: &str) -> bool {
    image.get("image-path").and_then(serde_json::Value::as_str) == Some(expected)
}

fn recover_observed_attachment(dmg: &Path) -> Result<Option<String>, MacosPackError> {
    let expected = dmg
        .to_str()
        .ok_or_else(|| MacosPackError::new("DMG attachment recovery", "image path is not UTF-8"))?;
    let output = run_with_timeout(
        command("/usr/bin/hdiutil").args(["info", "-plist"]),
        "DMG attachment recovery",
        Duration::from_secs(15),
    )?;
    let value = plist_json(&output.stdout, "DMG attachment recovery")?;
    let images = value
        .get("images")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| MacosPackError::new("DMG attachment recovery", "missing images array"))?;
    let mut observed = None;
    for image in images {
        if !observed_image_path_matches(image, expected) {
            continue;
        }
        let Some(entities) = image
            .get("system-entities")
            .and_then(serde_json::Value::as_array)
        else {
            return Err(MacosPackError::new(
                "DMG attachment recovery",
                "matching image is missing system entities",
            ));
        };
        // The image path is unique to this transaction. An attach failure can
        // leave a device with no mounted volume; ownership is still observable
        // through hdiutil's exact backing image identity.
        let device = attached_device(entities).ok_or_else(|| {
            MacosPackError::new(
                "DMG attachment recovery",
                "observed image device is invalid",
            )
        })?;
        if observed.replace(device).is_some() {
            return Err(MacosPackError::new(
                "DMG attachment recovery",
                "multiple matching attached images require manual inspection",
            ));
        }
    }
    Ok(observed)
}

#[derive(Debug)]
pub(super) enum DmgCopyFailure {
    Clean(MacosPackError),
    Unconfirmed(MacosPackError),
}

impl DmgCopyFailure {
    fn after_detach_failure(
        error: &MacosPackError,
        device: &str,
        mountpoint: &Path,
        retry: Result<(), MacosPackError>,
    ) -> Self {
        let detail = format!(
            "{error}; observed device {device}; owned mount path {}",
            mountpoint.display()
        );
        match retry {
            Ok(()) => Self::Clean(MacosPackError::new("DMG cleanup", detail)),
            Err(retry) => Self::Unconfirmed(MacosPackError::new(
                "DMG cleanup",
                format!("{detail}; bounded cleanup not confirmed: {retry}"),
            )),
        }
    }

    fn finish(self, staging: tempfile::TempDir) -> MacosPackError {
        match self {
            Self::Clean(error) => error,
            Self::Unconfirmed(error) => {
                let path = staging.keep();
                MacosPackError::new(
                    "DMG cleanup",
                    format!(
                        "{error}; attachment cleanup unconfirmed; retained staging at {}",
                        path.display()
                    ),
                )
            }
        }
    }
}

fn cleanup_early_attachment(
    failure: MacosPackError,
    dmg: &Path,
    mountpoint: &Path,
) -> DmgCopyFailure {
    match recover_observed_attachment(dmg) {
        Ok(Some(device)) => {
            let mut observed = MountedImage {
                device,
                attached: true,
            };
            match observed.detach() {
                Ok(_) => DmgCopyFailure::Clean(failure),
                Err(error) => match observed.retry_owned_detach(dmg) {
                    Ok(()) => DmgCopyFailure::Clean(failure),
                    retry => DmgCopyFailure::after_detach_failure(
                        &MacosPackError::new("DMG cleanup", format!("{failure}; {error}")),
                        &observed.device,
                        mountpoint,
                        retry,
                    ),
                },
            }
        }
        Ok(None) => DmgCopyFailure::Clean(failure),
        Err(error) => DmgCopyFailure::Unconfirmed(MacosPackError::new(
            "DMG cleanup",
            format!(
                "{failure}; could not establish attachment state at {}: {error}",
                mountpoint.display()
            ),
        )),
    }
}

impl MountedImage {
    fn detach(&mut self) -> Result<ToolOutput, MacosPackError> {
        let output = run(
            command("/usr/bin/hdiutil").arg("detach").arg(&self.device),
            "DMG exact-device detach",
        )?;
        self.attached = false;
        Ok(output)
    }

    fn retry_owned_detach(&mut self, dmg: &Path) -> Result<(), MacosPackError> {
        // Explicit recovery takes over from Drop. Never retry a device number
        // without confirming it still belongs to the exact backing image.
        self.attached = false;
        let started = Instant::now();
        loop {
            let device = match recover_observed_attachment(dmg)? {
                None => return Ok(()),
                Some(device) if device == self.device => device,
                Some(device) => {
                    return Err(MacosPackError::new(
                        "DMG attachment recovery",
                        format!("backing image now reports a different device {device}"),
                    ));
                }
            };
            // Another process can hold a file of this private volume, which
            // `-force` overrides, or its disk device, which only time frees.
            match run_with_timeout(
                command("/usr/bin/hdiutil")
                    .args(["detach", "-force"])
                    .arg(&device),
                "DMG bounded error cleanup",
                CLEANUP_LIMIT,
            ) {
                Err(error)
                    if error.detail.ends_with("Resource busy")
                        && started.elapsed() < CLEANUP_LIMIT => {}
                settled => return settled.map(|_| ()),
            }
        }
    }
}

impl Drop for MountedImage {
    fn drop(&mut self) {
        if self.attached {
            // Error cleanup owns only this observed attachment. The normal path
            // reports detach failures; this best-effort retry cannot block Drop
            // forever or claim that an unconfirmed attachment was removed.
            let _ = run_with_timeout(
                command("/usr/bin/hdiutil").arg("detach").arg(&self.device),
                "DMG bounded error cleanup",
                Duration::from_secs(15),
            );
        }
    }
}

fn verify_dmg_copy(
    staging: &Path,
    dmg: &Path,
    app_name: &str,
    expected: &[FileReceipt],
    bun_digest: [u8; 32],
) -> Result<BTreeMap<&'static str, ToolOutput>, DmgCopyFailure> {
    if dmg.to_str().is_none() {
        return Err(DmgCopyFailure::Clean(MacosPackError::new(
            "DMG attachment identity",
            "image path is not UTF-8",
        )));
    }
    let mountpoint = staging.join("mounted-image");
    fs::create_dir(&mountpoint)
        .map_err(|error| DmgCopyFailure::Clean(MacosPackError::new("DMG mountpoint", error)))?;
    let attachment = run(
        command("/usr/bin/hdiutil")
            .args([
                "attach",
                "-readonly",
                "-nobrowse",
                "-noautoopen",
                "-plist",
                "-mountpoint",
            ])
            .arg(&mountpoint)
            .arg(dmg),
        "read-only DMG attach",
    )
    .map_err(|error| cleanup_early_attachment(error, dmg, &mountpoint))?;
    let value = plist_json(&attachment.stdout, "DMG attachment identity")
        .map_err(|error| cleanup_early_attachment(error, dmg, &mountpoint))?;
    let entities = value
        .get("system-entities")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| {
            cleanup_early_attachment(
                MacosPackError::new("DMG attachment identity", "missing system entities"),
                dmg,
                &mountpoint,
            )
        })?;
    let device = attached_device(entities).ok_or_else(|| {
        cleanup_early_attachment(
            MacosPackError::new("DMG attachment identity", "no valid observed device"),
            dmg,
            &mountpoint,
        )
    })?;
    let mut mounted_image = MountedImage {
        device,
        attached: true,
    };
    let checks = (|| {
        let status = verify_readonly_mount(entities, &mountpoint, &mounted_image.device)?;
        let (ditto, signature) =
            verify_mounted_app(staging, &mountpoint, app_name, expected, bun_digest)?;
        Ok(BTreeMap::from([
            ("dmg-attach", attachment),
            ("dmg-mount-facts", status),
            ("dmg-ditto", ditto),
            ("copied-app-signature", signature),
        ]))
    })();
    let detached = mounted_image.detach().map_err(|detach| {
        let retry = mounted_image.retry_owned_detach(dmg);
        (detach, retry)
    });
    finish_dmg_checks(checks, detached, &mounted_image.device, &mountpoint)
}

fn finish_dmg_checks(
    checks: Result<BTreeMap<&'static str, ToolOutput>, MacosPackError>,
    detached: Result<ToolOutput, (MacosPackError, Result<(), MacosPackError>)>,
    device: &str,
    mountpoint: &Path,
) -> Result<BTreeMap<&'static str, ToolOutput>, DmgCopyFailure> {
    match (checks, detached) {
        (Ok(mut outputs), Ok(detach)) => {
            outputs.insert("dmg-detach", detach);
            Ok(outputs)
        }
        (Err(check), Ok(_)) => Err(DmgCopyFailure::Clean(check)),
        (checks, Err((detach, retry))) => {
            let failure = match checks {
                Ok(_) => detach,
                Err(check) => MacosPackError::new(
                    "DMG cleanup",
                    format!("{check}; observed-device detach also failed: {detach}"),
                ),
            };
            Err(DmgCopyFailure::after_detach_failure(
                &failure, device, mountpoint, retry,
            ))
        }
    }
}

fn verify_readonly_mount(
    entities: &[serde_json::Value],
    mountpoint: &Path,
    device: &str,
) -> Result<ToolOutput, MacosPackError> {
    let mounts: Vec<_> = entities
        .iter()
        .filter_map(|entry| entry.get("mount-point").and_then(serde_json::Value::as_str))
        .collect();
    if mounts.as_slice()
        != [mountpoint.to_str().ok_or_else(|| {
            MacosPackError::new("DMG attachment identity", "non-UTF-8 mountpoint")
        })?]
    {
        return Err(MacosPackError::new(
            "DMG attachment identity",
            "expected exactly one mount at this transaction's mountpoint",
        ));
    }
    let status = run(
        command("/usr/sbin/diskutil")
            .args(["info", "-plist"])
            .arg(device),
        "read-only mount facts",
    )?;
    let facts = plist_json(&status.stdout, "read-only mount facts")?;
    if facts.get("Writable").and_then(serde_json::Value::as_bool) != Some(false) {
        return Err(MacosPackError::new(
            "read-only mount facts",
            "attached filesystem is not confirmed read-only",
        ));
    }
    Ok(status)
}

/// Compare a copied application with the finalized signed source through an
/// independent filesystem inventory and an Apple signature check.
fn verify_mounted_app(
    staging: &Path,
    mountpoint: &Path,
    app_name: &str,
    expected: &[FileReceipt],
    bun_digest: [u8; 32],
) -> Result<(ToolOutput, ToolOutput), MacosPackError> {
    let mut names = fs::read_dir(mountpoint)
        .map_err(|error| MacosPackError::new("DMG contents", error))?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| MacosPackError::new("DMG contents", error))?;
    names.sort();
    // HFS metadata leaves are native container bookkeeping, not payload inputs.
    names.retain(|name| {
        !matches!(
            name.to_str(),
            Some(".fseventsd" | ".Trashes" | ".Spotlight-V100")
        )
    });
    let mut expected_names = vec![
        OsStr::new(app_name).to_owned(),
        OsStr::new("Applications").to_owned(),
    ];
    expected_names.sort();
    if names != expected_names
        || fs::read_link(mountpoint.join("Applications"))
            .map_err(|error| MacosPackError::new("Applications shortcut", error))?
            != Path::new("/Applications")
    {
        return Err(MacosPackError::new(
            "DMG contents",
            "image payload or Applications shortcut differs from the finalized app set",
        ));
    }
    let copied = staging.join("copied-app").join(app_name);
    fs::create_dir(
        copied
            .parent()
            .ok_or_else(|| MacosPackError::new("DMG copy", "copy parent missing"))?,
    )
    .map_err(|error| MacosPackError::new("DMG copy", error))?;
    let ditto = run(
        command("/usr/bin/ditto")
            .arg(mountpoint.join(app_name))
            .arg(&copied),
        "mounted application copy",
    )?;
    let signature = verify_app(&copied)?;
    executable_mode(&copied.join("Contents/MacOS").join(MACOS_HOST_EXECUTABLE))?;
    executable_mode(&copied.join(MACOS_BUN_RELATIVE_PATH))?;
    if digest_file(&copied.join(MACOS_BUN_RELATIVE_PATH))? != bun_digest
        || inventory(&copied)? != expected
    {
        return Err(MacosPackError::new(
            "DMG copy inventory",
            "copied application bytes or modes differ from the finalized signed app",
        ));
    }
    Ok((ditto, signature))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        MacosPackError, ToolOutput, attached_device, finish_dmg_checks,
        observed_image_path_matches, valid_disk_device, verify_signature_facts,
    };

    #[test]
    fn dmg_copy_failure_retains_staging_only_when_detach_is_unconfirmed() {
        for (detached, recovered) in [(true, false), (false, true), (false, false)] {
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().to_owned();
            let dmg = path.join("image.dmg");
            std::fs::write(&dmg, b"fixture").unwrap();
            let detach = if detached {
                Ok(ToolOutput {
                    stdout: String::new(),
                    stderr: String::new(),
                })
            } else {
                Err((
                    MacosPackError::new("detach", "fixture detach failure"),
                    if recovered {
                        Ok(())
                    } else {
                        Err(MacosPackError::new("retry", "fixture retry failure"))
                    },
                ))
            };
            let Err(failure) = finish_dmg_checks(
                Err(MacosPackError::new("verification", "fixture check failure")),
                detach,
                "/dev/disk42",
                &path.join("fixture-mounted"),
            ) else {
                panic!("verification failure must not publish");
            };
            let error = failure.finish(temp).to_string();
            assert!(error.contains("fixture check failure"));
            if !detached {
                assert!(error.contains("observed device /dev/disk42"));
                assert!(error.contains("fixture-mounted"));
            }
            if detached || recovered {
                assert!(!path.exists());
                assert!(!error.contains("retained staging"));
            } else {
                assert_eq!(std::fs::read(&dmg).unwrap(), b"fixture");
                assert!(error.contains("fixture detach failure"));
                assert!(error.contains(&*path.to_string_lossy()));
                std::fs::remove_dir_all(path).unwrap();
            }
        }
    }

    #[test]
    fn observed_image_path_requires_a_present_exact_match() {
        let expected = "/images/owned.dmg";
        let missing = serde_json::json!({});
        let different = serde_json::json!({ "image-path": "/images/other.dmg" });
        let exact = serde_json::json!({ "image-path": expected });

        assert!(!observed_image_path_matches(&missing, expected));
        assert!(!observed_image_path_matches(&different, expected));
        assert!(observed_image_path_matches(&exact, expected));
    }

    #[test]
    fn attached_image_detach_identity_is_observed_and_does_not_accept_commands() {
        for valid in ["/dev/disk0", "/dev/disk123", "/dev/disk123s5"] {
            assert!(valid_disk_device(valid), "real device syntax: {valid}");
        }
        for hostile in [
            "/Volumes/Fixture",
            "/dev/disk",
            "/dev/disk0s",
            "/dev/disk0s2/extra",
            "/dev/disk0;echo x",
            "/dev/disk0\n",
            "/dev/rdisk3",
        ] {
            assert!(!valid_disk_device(hostile), "invalid device: {hostile}");
        }
        let entities = vec![
            json!({"dev-entry": "/dev/disk123s1", "mount-point": "/private/tmp/owned"}),
            json!({"dev-entry": "/dev/disk123", "content-hint": "GUID_partition_scheme"}),
        ];
        assert_eq!(attached_device(&entities).as_deref(), Some("/dev/disk123"));
    }

    #[test]
    fn outer_signing_facts_require_exact_adhoc_identifier() {
        let facts = ToolOutput {
            stdout: String::new(),
            stderr: "Identifier=org.example.test\nSignature=adhoc\n".to_owned(),
        };
        assert!(verify_signature_facts(&facts, "org.example.test").is_ok());
        assert!(verify_signature_facts(&facts, "org.example.other").is_err());
        let developer_id = ToolOutput {
            stderr: facts
                .stderr
                .replace("Signature=adhoc", "Authority=Developer ID"),
            ..facts
        };
        assert!(verify_signature_facts(&developer_id, "org.example.test").is_err());
    }
}
