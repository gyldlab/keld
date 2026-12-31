//! Explicit-profile eligibility before application resources are acquired.

use keld_guard::PermissionsManifest;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
use keld_guard::ProfileState;

use super::HostAppError;

/// Direct diagnostics have no compiled digest. Their caller uses the bounded
/// project loader and this same refusal, without inventing verified provenance.
pub(crate) fn reject_diagnostic_profile(
    manifest: &PermissionsManifest,
) -> Result<(), HostAppError> {
    if manifest.declared_profile().is_some() {
        return Err(HostAppError::new(
            "KELD-CORE-035",
            "diagnostic profile preflight",
            "an explicit security profile cannot run through the unprivileged diagnostic entry",
            "Use the supported compiled no-flag primary host; do not remove a profile to bypass admission.",
        ));
    }
    Ok(())
}

/// Installed provenance selects this entry only after current-code bundle and
/// boot admission. The general development/diagnostic parser still rejects 6.
#[cfg(target_os = "macos")]
pub(super) fn validate_installed_profile(
    schema: u8,
    verified: &keld_guard::verified_manifest::VerifiedManifest,
) -> Result<ProfileState, HostAppError> {
    if schema != 6 {
        return validate_profile(schema, verified, false);
    }
    if verified.manifest().declared_profile() != Some(keld_guard::DeclaredProfile::Legacy) {
        return Err(super::boot_error(
            "installed graph boot requires an explicit Legacy permission manifest",
            "Rebuild the same selected graph and explicit Legacy policy; never remove a declaration or downgrade the boot schema.",
        ));
    }
    keld_guard::admit_uncontained(ProfileState::Legacy).map_err(HostAppError::admission)
}

/// BOOT8 is admitted only through the retained Windows development graph path.
/// The declared profile is checked here before native/child/listener resources.
#[cfg(windows)]
pub(super) fn validate_windows_graph_profile(
    schema: u8,
    verified: &keld_guard::verified_manifest::VerifiedManifest,
) -> Result<ProfileState, HostAppError> {
    if schema != 8
        || verified.manifest().declared_profile() != Some(keld_guard::DeclaredProfile::Legacy)
    {
        return Err(super::boot_error(
            "Windows graph boot requires schema 8 and an explicit Legacy permission manifest",
            "Rebuild the same qualified graph and explicit Legacy policy; never strip the declaration or downgrade the schema.",
        ));
    }
    keld_guard::admit_uncontained(ProfileState::Legacy).map_err(HostAppError::admission)
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
pub(super) fn validate_profile(
    schema: u8,
    verified: &keld_guard::verified_manifest::VerifiedManifest,
    diagnostic: bool,
) -> Result<ProfileState, HostAppError> {
    let manifest = verified.manifest();
    let facade = match schema {
        1 | 3 => false,
        2 | 4 => true,
        _ => {
            return Err(super::boot_error(
                "unsupported compiled boot schema in profile preflight",
                "Recompile with a supporting exact compiler and host pair.",
            ));
        }
    };
    if schema != super::boot_schema(facade, manifest.declared_profile()) {
        return Err(super::boot_error(
            "boot schema and verified /profile presence disagree",
            "Recompile the same policy and window mode with a matching host; never strip the declaration or downgrade the schema.",
        ));
    }
    if diagnostic {
        reject_diagnostic_profile(manifest)?;
        if facade {
            return Err(super::boot_error(
                "the renderer-only diagnostic entry cannot execute a facade boot",
                "Use the supported guarded no-flag primary host; do not change window ownership to bypass admission.",
            ));
        }
        return Ok(ProfileState::Unverified);
    }
    // Called only by the validated no-flag primary host, never by an addon or
    // secondary-role launcher. State values are not launch capabilities.
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        // Existing platform facade admission remains its separate owner. This
        // shared schema preflight must not veto the already-admitted Windows
        // debug qualification route merely because the boot has no renderer.
        if manifest.declared_profile().is_some() {
            return Err(HostAppError::new(
                "KELD-CORE-034",
                "explicit profile availability",
                "explicit security profiles are not qualified for this platform's primary launch",
                "Use a qualified macOS primary host for this profile; do not discard the requested policy.",
            ));
        }
        // Preserve existing Windows/Linux containment; do not infer a newly
        // declared Strict receipt from platform choice.
        Ok(ProfileState::Unverified)
    }
    #[cfg(any(target_os = "macos", windows))]
    {
        let requested = manifest
            .declared_profile()
            .map_or(ProfileState::Unverified, ProfileState::from);
        keld_guard::admit_uncontained(requested).map_err(HostAppError::admission)
    }
}

#[cfg(any(target_os = "macos", windows))]
pub(super) fn disclose_profile(profile: ProfileState, bound: bool) -> Result<(), HostAppError> {
    disclose_profile_to(&mut std::io::stderr().lock(), profile, bound)
}

#[cfg(any(target_os = "macos", windows))]
fn disclose_profile_to(
    output: &mut impl std::io::Write,
    profile: ProfileState,
    bound: bool,
) -> Result<(), HostAppError> {
    let phase = if bound { "bound primary" } else { "requested" };
    let written = writeln!(
        output,
        "Keld security profile ({phase}; source keld.permissions.jsonc /profile): {}",
        profile.as_report_str()
    )
    .and_then(|()| {
        if profile == ProfileState::Legacy && !bound {
            writeln!(output, "{}", keld_guard::LEGACY_PROFILE_FORFEIT)
        } else {
            Ok(())
        }
    });
    match written {
        Err(source) if profile == ProfileState::Legacy => Err(HostAppError::io(
            "KELD-CORE-037",
            "security profile disclosure",
            &source,
            "Restore the host diagnostic sink before launching; the Legacy forfeit must be visible.",
        )),
        // Only a forfeit must be seen. Without one, a closed sink is no reason
        // to refuse an application that asked for no profile.
        _ => Ok(()),
    }
}

#[cfg(all(test, any(target_os = "macos", windows)))]
mod tests {
    use super::*;

    #[test]
    fn a_closed_log_refuses_only_a_launch_that_must_show_its_forfeit() {
        for bound in [false, true] {
            let mut no_room = [0_u8; 0];
            let mut closed = &mut no_room[..];
            disclose_profile_to(&mut closed, ProfileState::Unverified, bound)
                .expect("nothing had to be shown");
            let error = disclose_profile_to(&mut closed, ProfileState::Legacy, bound)
                .expect_err("the forfeit was not shown");
            assert!(error.to_string().contains("KELD-CORE-037"), "{error}");
        }
    }
}
