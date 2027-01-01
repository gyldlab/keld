//! keld-native — native OS API modules.
//!
//! The destination native-service contract routes privileged operations through
//! `keld-guard` and exposes them as typed kipc channels. See [`fs`] for the implemented
//! filesystem broker, [`MODULES`] for the declared surface, and
//! `docs/engineering/product-status.tsv` for current coverage and evidence. Normative
//! spec: `docs/architecture/05-webview-and-native.md` §3.

/// Authentication contracts; the guarded runtime broker is being implemented.
pub mod auth;
/// The retained `keld dev` stage directory.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub mod dev_stage;
/// Typed, bounded native dialog wire contracts.
pub mod dialog;
pub mod fs;
/// Bounded native application menu projection contracts.
pub mod menu;

#[cfg(test)]
#[path = "../build.rs"]
mod build_eligibility;

#[cfg(all(test, windows))]
#[path = "../tests/support/windows_handle_census.rs"]
mod windows_handle_census;

/// Native modules planned for the v0.x surface, used by doctor/manifest tooling.
pub const MODULES: &[&str] = &[
    "window",
    "menu",
    "tray",
    "dialog",
    "notify",
    "clipboard",
    "shortcut",
    "screen",
    "power",
    "shell",
    "fs",
    "secrets",
    "deeplink",
    "autostart",
    "dock",
];
