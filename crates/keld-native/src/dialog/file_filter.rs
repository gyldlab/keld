//! Pure native file-filter group ownership, prior to native panel creation
//! (`NSOpenPanel` on macOS, Common Item dialogs on Windows).
//! A group switch replaces the one active allowed-type set, never a union.

use std::collections::HashSet;
use std::path::Path;

use keld_ipc::IpcError;

use super::{FileDialogFilter, validate_filter_groups};

#[derive(Debug, Clone, PartialEq, Eq)]
struct FilterGroup {
    label: String,
    /// `None` is the exact unrestricted `*` selection, not another extension.
    suffixes: Option<Vec<String>>,
    // Native UTType preferred extensions apply only to Save's generated name.
    // Open must continue requiring the exact selected filter group.
    save_preferred_suffixes: Vec<String>,
}

/// One selected native accessory filter group. No `AppKit` objects or effect
/// authority are retained by this model. The main-thread UI owner will bind
/// the selected group to the real native panel and its observable popup state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacFileFilterModel {
    groups: Vec<FilterGroup>,
    selected: Option<usize>,
}

impl MacFileFilterModel {
    /// Prepare one immutable ordered list of first-proof native file types.
    ///
    /// # Errors
    ///
    /// Rejects malformed groups before any `NSOpenPanel`/`NSSavePanel` exists.
    pub fn new(filters: &[FileDialogFilter]) -> Result<Self, IpcError> {
        validate_filter_groups(filters)?;
        let mut groups = Vec::with_capacity(filters.len());
        for filter in filters {
            let suffixes = if filter.extensions == ["*"] {
                None
            } else {
                let mut seen = HashSet::new();
                let mut suffixes = Vec::with_capacity(filter.extensions.len());
                for extension in &filter.extensions {
                    // A compound extension like `draw.io` has an effective
                    // `io` type in the pinned macOS first proof. The complete
                    // source spelling remains untouched in the wire DTO.
                    let suffix = extension.rsplit('.').next().ok_or(IpcError::Protocol {
                        detail: "native file extension has no terminal suffix",
                    })?;
                    if suffix.is_empty() {
                        return Err(IpcError::Protocol {
                            detail: "native file extension has an empty terminal suffix",
                        });
                    }
                    let suffix = suffix.to_ascii_lowercase();
                    if seen.insert(suffix.clone()) {
                        suffixes.push(suffix);
                    }
                }
                Some(suffixes)
            };
            groups.push(FilterGroup {
                label: filter.name.clone(),
                suffixes,
                save_preferred_suffixes: Vec::new(),
            });
        }
        let selected = (!groups.is_empty()).then_some(0);
        Ok(Self { groups, selected })
    }

    /// Every presented accessory label, in the original filter group order.
    #[must_use]
    pub fn labels(&self) -> Vec<&str> {
        self.groups
            .iter()
            .map(|group| group.label.as_str())
            .collect()
    }

    /// The selected `NSPopUpButton` item, or no accessory when unfiltered.
    #[must_use]
    pub const fn selected_index(&self) -> Option<usize> {
        self.selected
    }

    /// The selected group's native extension restrictions. `None` means no
    /// restriction, either because no group exists or `All Files` is selected.
    #[must_use]
    pub fn active_suffixes(&self) -> Option<&[String]> {
        self.selected
            .and_then(|index| self.groups.get(index))
            .and_then(|group| group.suffixes.as_deref())
    }

    /// Do not treat a native `UTType`'s conformance as an exact file-extension
    /// match. `AppKit` can enable `.svg` for an XML-only `allowedContentTypes`
    /// group; selected file paths must never inherit that wider admission.
    #[must_use]
    pub fn accepts_selected_path(
        &self,
        path: &Path,
        native_is_directory: bool,
        allow_files: bool,
        allow_directories: bool,
    ) -> bool {
        self.accepts_selected_path_at(
            self.selected,
            path,
            native_is_directory,
            allow_files,
            allow_directories,
        )
    }

    /// Validate against the *live* native popup index without mutating the
    /// canonical selected group. An invalid index cannot mean All Files.
    #[must_use]
    pub(crate) fn accepts_selected_path_at(
        &self,
        active: Option<usize>,
        path: &Path,
        native_is_directory: bool,
        allow_files: bool,
        allow_directories: bool,
    ) -> bool {
        let suffixes = match active {
            Some(index) => match self.groups.get(index) {
                Some(group) => group.suffixes.as_deref(),
                None => return false,
            },
            None if self.groups.is_empty() => None,
            None => return false,
        };
        // The native panel owns directory-versus-file classification. macOS
        // packages can be directories on disk but selectable *files* in the
        // panel; this pure group model must not redo that OS decision.
        if native_is_directory {
            return allow_directories;
        }
        if !allow_files {
            return false;
        }
        let Some(suffixes) = suffixes else {
            return true;
        };
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                suffixes
                    .iter()
                    .any(|suffix| ext.eq_ignore_ascii_case(suffix))
            })
    }

    /// Store the system-preferred Save extensions from the types already
    /// installed in this exact native group. No alias affects Open validation.
    ///
    /// # Errors
    ///
    /// An invalid group index cannot widen native admission.
    #[cfg(target_os = "macos")]
    pub(crate) fn set_save_preferred_suffixes(
        &mut self,
        index: usize,
        preferred: Vec<String>,
    ) -> Result<(), IpcError> {
        let group = self.groups.get_mut(index).ok_or(IpcError::Protocol {
            detail: "native Save preferred suffix index is outside declared groups",
        })?;
        group.save_preferred_suffixes = preferred;
        Ok(())
    }

    /// Save's native type may append its preferred suffix, even when the
    /// caller supplied another suffix for the same `UTType`. Only the live
    /// group's exact native preferred values are admitted as alternatives.
    #[cfg(target_os = "macos")]
    #[must_use]
    pub(crate) fn accepts_selected_save_path_at(
        &self,
        active: Option<usize>,
        path: &Path,
        native_is_directory: bool,
    ) -> bool {
        if self.accepts_selected_path_at(active, path, native_is_directory, true, false) {
            return true;
        }
        if native_is_directory {
            return false;
        }
        let Some(group) = active.and_then(|index| self.groups.get(index)) else {
            return false;
        };
        let Some(extension) = path.extension().and_then(|ext| ext.to_str()) else {
            return false;
        };
        group
            .save_preferred_suffixes
            .iter()
            .any(|preferred| extension.eq_ignore_ascii_case(preferred))
    }

    /// Replace the active group only if the requested item actually exists.
    ///
    /// # Errors
    ///
    /// A forged/out-of-range index leaves the current group unchanged.
    pub fn select(&mut self, index: usize) -> Result<bool, IpcError> {
        if index >= self.groups.len() {
            return Err(IpcError::Protocol {
                detail: "native file filter selection is outside declared groups",
            });
        }
        if self.selected == Some(index) {
            return Ok(false);
        }
        self.selected = Some(index);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::{super::FileDialogFilter, MacFileFilterModel};
    use std::path::Path;

    #[test]
    fn live_native_index_is_exact_and_does_not_mutate_cached_group() {
        let filter = |name: &str, extensions: &[&str]| FileDialogFilter {
            name: name.to_owned(),
            extensions: extensions.iter().map(|ext| (*ext).to_owned()).collect(),
        };
        let model = MacFileFilterModel::new(&[
            filter("XML", &["xml"]),
            filter("SVG", &["svg"]),
            filter("All Files", &["*"]),
        ])
        .expect("three distinct native groups");
        let svg = Path::new("/tmp/diagram.svg");
        assert!(!model.accepts_selected_path_at(Some(0), svg, false, true, false));
        assert!(model.accepts_selected_path_at(Some(1), svg, false, true, false));
        assert!(model.accepts_selected_path_at(Some(2), svg, false, true, false));
        assert!(!model.accepts_selected_path_at(None, svg, false, true, false));
        assert!(!model.accepts_selected_path_at(Some(3), svg, false, true, false));
        assert_eq!(model.selected_index(), Some(0));
    }
}
