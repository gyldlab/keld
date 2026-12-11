//! Windows BOOT8 admission on the existing retained graph owner.
//! A provider receipt is separate from CLI's exact Host-image receipt,
//! avoiding a self-hash cycle in the running Host.

use super::{
    AdmittedStageGraph, GRAPH_FILE, HostAppError, MAX_GRAPH_BYTES, PACKAGES,
    SelectedRendererSource, bind_bound_graph, borrow_retained_root, file_metadata, graph_error,
    graph_hash, open_relative_file, parse_bound_graph, parse_sha, path_metadata, read_bounded,
    read_hash, root_identity, same_identity, verify_provider_rows, verify_selected_rows,
};
use crate::app_session::original_runtime_entry::{
    ORIGINAL_RUNTIME_ENTRY_PATH, windows_original_entry_bootstrap_source,
};
use keld_update::{WindowsGraphChildKind, open_retained_graph_child};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};

/// Read-only distribution qualification for an exact target/provider set.
/// Fields are private; no project, environment, or wire constructor exists.
/// This receipt does not qualify a Host image or an application's own source.
#[derive(Debug, Clone, Copy)]
pub struct WindowsDistributionQualification {
    pub(super) target: &'static str,
    pub(super) provider_trees: [[u8; 32]; 3],
}

impl WindowsDistributionQualification {
    /// The independently qualified build target.
    #[must_use]
    pub const fn target(&self) -> &'static str {
        self.target
    }
    /// Fixed provider order: electron, @keld/api, @keld/kipc.
    #[must_use]
    pub const fn provider_trees(&self) -> &[[u8; 32]; 3] {
        &self.provider_trees
    }
}

/// Fixed `x86_64` Windows providers, independent of the exact Host-image receipt.
/// The release owner enables this tuple only after its required acceptance receipts.
/// Local candidate: canonical SDK 6f337967b33d4184822b85bcb696a34683c9c1fc;
/// GH-528 approved original Create waiter restoration. Exact retained provider
/// bytes were independently measured; native product qualification is separate.
#[must_use]
pub const fn qualified_windows_distribution() -> Option<WindowsDistributionQualification> {
    #[cfg(all(target_arch = "x86_64", target_env = "msvc"))]
    {
        Some(WindowsDistributionQualification {
            target: "x86_64-pc-windows-msvc",
            provider_trees: [
                [
                    0x7b, 0x53, 0x61, 0x9f, 0x4b, 0x2c, 0xa4, 0xde, 0xd3, 0xcb, 0x0f, 0xdf, 0x83,
                    0xfb, 0x1d, 0xa6, 0x6b, 0x39, 0x0e, 0x7c, 0x34, 0x75, 0x96, 0xa5, 0xc4, 0x46,
                    0xcc, 0xa3, 0x75, 0x10, 0x0c, 0xa8,
                ],
                [
                    0x34, 0xd4, 0x64, 0x89, 0x4b, 0x9b, 0x96, 0xd6, 0xed, 0x1c, 0x8a, 0x7b, 0x71,
                    0xee, 0x64, 0xe2, 0x0b, 0x98, 0x58, 0xf2, 0x9d, 0x03, 0x4f, 0xe0, 0xc4, 0x04,
                    0x97, 0x42, 0x46, 0xd4, 0xfc, 0x12,
                ],
                [
                    0xeb, 0x8e, 0x17, 0xc8, 0xf7, 0x28, 0x3f, 0xe3, 0x30, 0x95, 0x26, 0x49, 0x9d,
                    0x95, 0xf6, 0x99, 0x7f, 0xeb, 0x44, 0xb4, 0x52, 0xf9, 0x8e, 0xe1, 0x7d, 0xd9,
                    0x94, 0x5f, 0x2c, 0xae, 0x8b, 0xd6,
                ],
            ],
        })
    }
    #[cfg(not(all(target_arch = "x86_64", target_env = "msvc")))]
    {
        None
    }
}

/// The supported Windows target spelling shared by CLI and Host.
#[must_use]
pub const fn windows_graph_target() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    {
        "x86_64-pc-windows-msvc"
    }
    #[cfg(target_arch = "aarch64")]
    {
        "aarch64-pc-windows-msvc"
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        "unsupported-windows-target"
    }
}

/// Binds retained files to an exact BOOT8 graph and compiled provider receipt.
///
/// # Errors
/// Rejects a changed root, digest, source, bootstrap or unqualified provider.
pub fn read_windows_bound_graph_from_retained_root(
    root_path: &Path,
    root_fd: &File,
    expected_graph_sha256: [u8; 32],
    main_entry: &Path,
    selected: &SelectedRendererSource,
) -> Result<AdmittedStageGraph, HostAppError> {
    bind_with_qualification(
        root_path,
        root_fd,
        expected_graph_sha256,
        main_entry,
        selected,
        qualified_windows_distribution().as_ref(),
    )
}

// The only nonproduction caller is the private retained-filesystem fixture.
// Production always uses the compiled getter, never descriptor receipts.
pub(super) fn bind_with_qualification(
    root_path: &Path,
    root_fd: &File,
    expected_graph_sha256: [u8; 32],
    main_entry: &Path,
    selected: &SelectedRendererSource,
    qualification: Option<&WindowsDistributionQualification>,
) -> Result<AdmittedStageGraph, HostAppError> {
    let retained = borrow_retained_root(root_path, root_fd)?;
    let file = open_relative_file(&retained, Path::new(GRAPH_FILE), "graph leaf")?;
    let bytes = read_bounded(file, MAX_GRAPH_BYTES, "graph size")?;
    let graph = parse_bound_graph(&bytes, expected_graph_sha256, main_entry)?;
    verify_selected_rows(&graph, selected)?;
    let qualified = qualification.ok_or_else(|| {
        graph_error(
            "Windows distribution qualification",
            "no independently qualified Windows target/provider tuple is compiled",
        )
    })?;
    if qualified.target != windows_graph_target() {
        return Err(graph_error(
            "Windows distribution qualification",
            "foreign build target",
        ));
    }
    verify_provider_rows(&graph.files, &qualified.provider_trees)?;
    // One physical census/package validation owns the same parsed graph.
    let mut admitted =
        bind_bound_graph(root_path, &retained, &bytes, expected_graph_sha256, graph)?;
    admitted.bind_selected_source(selected)?;
    admitted.retain_windows_runtime_entry()?;
    admitted.retain_windows_providers()?;
    if root_identity(&admitted.root, &admitted.retained_root)? != admitted.root_identity {
        return Err(graph_error(
            "retained root",
            "root replaced after Windows binding",
        ));
    }
    Ok(admitted)
}

impl AdmittedStageGraph {
    pub(super) fn retain_windows_providers(&mut self) -> Result<(), HostAppError> {
        if self.windows_provider_custody.is_some() {
            return Err(graph_error("Windows provider custody", "already retained"));
        }
        let mut directories = BTreeMap::<String, File>::new();
        let mut files = Vec::new();
        for row in self.graph.files.iter().filter(|row| {
            PACKAGES.iter().any(|(prefix, _)| {
                row.path
                    .strip_prefix(prefix)
                    .is_some_and(|suffix| suffix.starts_with('/'))
            })
        }) {
            let mut parent_path = String::new();
            let mut components = row.path.split('/').peekable();
            while let Some(name) = components.next() {
                let parent = if parent_path.is_empty() {
                    &self.retained_root
                } else {
                    directories.get(&parent_path).ok_or_else(|| {
                        graph_error("Windows provider custody", "missing retained parent")
                    })?
                };
                if components.peek().is_some() {
                    let path = if parent_path.is_empty() {
                        name.to_owned()
                    } else {
                        format!("{parent_path}/{name}")
                    };
                    if !directories.contains_key(&path) {
                        let child = open_retained_graph_child(
                            parent,
                            name,
                            WindowsGraphChildKind::Directory,
                        )
                        .map_err(|error| graph_error("Windows provider directory", error))?;
                        directories.insert(path.clone(), child);
                    }
                    parent_path = path;
                } else {
                    let file =
                        open_retained_graph_child(parent, name, WindowsGraphChildKind::RegularFile)
                            .map_err(|error| graph_error("Windows provider file", error))?;
                    let metadata = file_metadata(&file)
                        .map_err(|error| graph_error("Windows provider identity", error))?;
                    let named = path_metadata(self.root.join(&row.path))
                        .map_err(|error| graph_error("Windows provider identity", error))?;
                    if !same_identity(&metadata, &named) || metadata.len() != row.size {
                        return Err(graph_error("Windows provider identity", &row.path));
                    }
                    let reader = file
                        .try_clone()
                        .map_err(|error| graph_error("Windows provider file", error))?;
                    let (digest, size) = read_hash(reader)?;
                    if size != row.size || digest != parse_sha(&row.sha256)? {
                        return Err(graph_error("Windows provider digest", &row.path));
                    }
                    files.push(file);
                }
            }
        }
        files.extend(directories.into_values());
        self.windows_provider_custody = Some(files);
        Ok(())
    }

    fn retain_windows_runtime_entry(&mut self) -> Result<(), HostAppError> {
        if self.windows_runtime_entry.is_some() {
            return Err(graph_error(
                "Windows runtime entry",
                "entry already retained",
            ));
        }
        let expected = windows_original_entry_bootstrap_source(&self.graph.entry)?;
        let row = self
            .graph
            .files
            .iter()
            .find(|row| row.path == ORIGINAL_RUNTIME_ENTRY_PATH)
            .ok_or_else(|| graph_error("Windows runtime entry", "canonical entry is absent"))?;
        if row.size != expected.len() as u64 || parse_sha(&row.sha256)? != graph_hash(&expected) {
            return Err(graph_error(
                "Windows runtime entry",
                "graph does not pin canonical bytes",
            ));
        }
        let file = open_relative_file(
            &self.retained_root,
            Path::new(ORIGINAL_RUNTIME_ENTRY_PATH),
            "Windows runtime entry",
        )?;
        let read = file
            .try_clone()
            .map_err(|e| graph_error("Windows runtime entry", e))?;
        let actual = read_bounded(read, expected.len(), "Windows runtime entry")?;
        if actual != expected {
            return Err(graph_error(
                "Windows runtime entry",
                "physical canonical bytes differ",
            ));
        }
        // The existing Windows adapter opened FILE_SHARE_READ only. Keep this
        // exact File; a path/hash alone cannot prevent write/delete replacement.
        self.windows_runtime_entry = Some(file);
        Ok(())
    }

    /// Returns the pinned canonical wrapper for this original entry.
    ///
    /// # Errors
    /// Rejects a different root, original entry or retained root identity.
    pub fn windows_runtime_entry(
        &self,
        root: &Path,
        main_entry: &Path,
    ) -> Result<PathBuf, HostAppError> {
        if self.windows_runtime_entry.is_none()
            || root != self.root
            || main_entry != Path::new(&self.graph.entry)
        {
            return Err(graph_error(
                "Windows runtime entry",
                "unbound root/entry selection",
            ));
        }
        if root_identity(&self.root, &self.retained_root)? != self.root_identity {
            return Err(graph_error(
                "Windows runtime entry",
                "retained root changed",
            ));
        }
        Ok(self.root.join(ORIGINAL_RUNTIME_ENTRY_PATH))
    }
}
