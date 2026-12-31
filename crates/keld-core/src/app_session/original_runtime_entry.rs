//! One canonical generated original-entry source for CLI and Host admission.
//! This pure renderer grants no graph, profile, provider, or native authority.

use super::HostAppError;

/// Fixed app-root ESM preload with Core-compiled, exact-checked bytes.
/// The Host selects it before Bun executes the verified original main.
pub const ORIGINAL_RUNTIME_ENTRY_PATH: &str = "keld-installed-runtime-entry.mjs";
const BOOT_ENTRY_MARKER: &str = "__KELD_SELECTED_ENTRY__";
pub(super) const BOOT_ENTRY_TEMPLATE: &str =
    include_str!("../../../../packages/@keld/api/src/installed-runtime-entry.mjs");

/// Bind the one graph/boot-selected original to an exact compiled relative
/// path in the pre-sign app-root preload. The original becomes Bun main only
/// after the authenticated preload completes.
///
/// This renderer is shared by CLI producer and Core installed admission; a
/// caller cannot supply new executable source bytes. Boot/graph validation
/// independently binds the original path before either use.
///
/// # Errors
/// Refuses noncanonical or escaping paths; the selected graph path is a
/// filesystem path, not an ESM import specifier.
pub fn original_entry_bootstrap_source(original_relative: &str) -> Result<Vec<u8>, HostAppError> {
    super::graph_selection::validate_graph_relative_path(original_relative)?;
    // Pinned Bun 1.5.0 refuses `bun run <existing-file-with-?>` with
    // "Module not found" even though the literal path is an ordinary
    // filename. Never sign an original-graph boot that cannot reach Ready.
    if original_relative.contains('?') {
        return Err(HostAppError::new(
            "KELD-CORE-036",
            "installed original entry path",
            "Bun 1.5.0 cannot launch an original entry containing '?'",
            "Rename the original entry to a literal filename without '?' before building.",
        ));
    }
    // The Bun preload resolves a signed *filesystem* path with realpathSync.
    // Serialize the graph-approved spelling as one JavaScript string literal,
    // not as an import URL or an unescaped insertion into quoted source.
    let escaped_relative = serde_json::to_string(original_relative).map_err(|error| {
        HostAppError::new(
            "KELD-CORE-036",
            "original entry literal",
            error.to_string(),
            "Rebuild the original graph from reviewed inputs.",
        )
    })?;
    if BOOT_ENTRY_TEMPLATE.matches(BOOT_ENTRY_MARKER).count() != 1 {
        return Err(HostAppError::new(
            "KELD-CORE-036",
            "original entry template",
            "compiled KELD owner template has unexpected replacement slots",
            "Rebuild an intact KELD Host and Pack from reviewed sources.",
        ));
    }
    Ok(BOOT_ENTRY_TEMPLATE
        .replace(BOOT_ENTRY_MARKER, &escaped_relative)
        .into_bytes())
}

#[cfg(test)]
mod tests;
