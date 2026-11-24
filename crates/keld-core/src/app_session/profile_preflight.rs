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

#[cfg(windows)]
pub(super) fn validate_windows_graph_preflight(
    schema: u8,
    verified: &keld_guard::verified_manifest::VerifiedManifest,
) -> Result<(ProfileState, keld_guard::ResolvedWindowCsp), HostAppError> {
    if schema != super::boot_contract::WINDOWS_GRAPH_BOOT_SCHEMA
        || verified.manifest().declared_profile() != Some(keld_guard::DeclaredProfile::Legacy)
    {
        return Err(super::boot_error(
            "Windows development graph boot requires schema 8 and an explicit Legacy permission manifest",
            "Use the qualified development graph and its explicit Legacy policy.",
        ));
    }
    let profile =
        keld_guard::admit_uncontained(ProfileState::Legacy).map_err(HostAppError::admission)?;
    let policy = verified
        .resolve_unique_original_window_csp()
        .map_err(HostAppError::manifest)?;
    Ok((profile, policy))
}

/// Local qualification of the owner-approved, bounded Legacy XML development
/// slice. The exact BOOT8 bytes bind its selected entry, preload, app metadata,
/// graph and policy. The graph and policy must also be the actual validated
/// retained inputs, not hashes supplied by the application as authority.
///
/// Owner decisions: GH1184/6801094337, GH1185/6798699680, GH1187/6796682432.
/// Reviewed plan 5e286fddd945a6ccad8a599d938421afaf14f5ea. Independent
/// 2026-11-24 canonical stage observation SHA256
/// 7b494708df907b426e10302c468399d47109898b4b143fb410bb91a932f81579.
/// This is a development qualification candidate, not a release, Strict,
/// installer, generic migration or arbitrary-app approval.
#[cfg(windows)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct LegacyGraphIdentity {
    boot: [u8; 32],
    graph: [u8; 32],
    permissions: [u8; 32],
}

#[cfg(windows)]
const QUALIFIED_LEGACY_XML_DEVELOPMENT: LegacyGraphIdentity = LegacyGraphIdentity {
    boot: [
        0xc2, 0x1f, 0x1a, 0xf4, 0x88, 0x40, 0x98, 0xa6, 0x5c, 0x72, 0xe2, 0x77, 0xa7, 0x3e, 0xd6,
        0xe3, 0x58, 0xb2, 0x5a, 0x89, 0xd9, 0xb9, 0xa3, 0xb7, 0xde, 0xba, 0xb6, 0xc0, 0xdf, 0x21,
        0xb2, 0xd6,
    ],
    graph: [
        0x7f, 0xd7, 0x2b, 0x9e, 0x08, 0x58, 0x51, 0x5f, 0x33, 0x69, 0x89, 0x5b, 0x63, 0xb4, 0x43,
        0x68, 0x87, 0x24, 0xda, 0xce, 0xee, 0x3b, 0x78, 0x68, 0x78, 0xed, 0xeb, 0x85, 0xb9, 0x1e,
        0x78, 0xbb,
    ],
    permissions: [
        0x47, 0xcc, 0xfd, 0x12, 0xd0, 0x81, 0x62, 0x75, 0xe8, 0x31, 0x22, 0x6a, 0xa4, 0x1b, 0xa0,
        0xb1, 0x9a, 0x2c, 0x6a, 0x24, 0x14, 0x0e, 0x41, 0x4b, 0xe5, 0xe4, 0x8a, 0x9f, 0x88, 0xfc,
        0x15, 0xf6,
    ],
};

#[cfg(windows)]
fn require_qualified_legacy_graph(identity: LegacyGraphIdentity) -> Result<(), HostAppError> {
    if identity != QUALIFIED_LEGACY_XML_DEVELOPMENT {
        return Err(super::app_detail(
            "Windows development graph startup",
            "the retained BOOT8, graph and permissions are outside the independently qualified Legacy XML development selection",
        ));
    }
    Ok(())
}

/// Called only on a validated schema-8 development graph after explicit
/// Legacy profile validation. The canonical graph owner and verified manifest
/// supply these facts; neither the project nor an environment variable can
/// select the qualification. This does not supply native or Runtime authority.
#[cfg(windows)]
pub(super) fn validate_qualified_legacy_graph(
    boot_sha256: [u8; 32],
    graph: &super::graph_contract::AdmittedStageGraph,
    verified: &keld_guard::verified_manifest::VerifiedManifest,
) -> Result<(), HostAppError> {
    require_qualified_legacy_graph(LegacyGraphIdentity {
        boot: boot_sha256,
        graph: graph.graph_sha256(),
        permissions: verified.verified_sha256(),
    })
}

#[cfg(all(test, windows))]
mod legacy_graph_qualification_tests {
    use super::*;

    #[test]
    fn legacy_graph_admission_requires_each_exact_qualification_identity() {
        let approved = QUALIFIED_LEGACY_XML_DEVELOPMENT;
        assert!(require_qualified_legacy_graph(approved).is_ok());

        let mut wrong_boot = approved;
        wrong_boot.boot[0] ^= 1;
        let mut wrong_graph = approved;
        wrong_graph.graph[0] ^= 1;
        let mut wrong_policy = approved;
        wrong_policy.permissions[0] ^= 1;
        for changed in [wrong_boot, wrong_graph, wrong_policy] {
            let result = require_qualified_legacy_graph(changed);
            assert!(result.is_err(), "each identity independently gates startup");
        }
    }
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
        if facade || manifest.declared_profile().is_some() {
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
    use std::io::Write as _;

    let phase = if bound { "bound primary" } else { "requested" };
    let mut output = std::io::stderr().lock();
    writeln!(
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
    })
    .map_err(|source| {
        HostAppError::io(
            "KELD-CORE-037",
            "security profile disclosure",
            &source,
            "Restore the host diagnostic sink before launching; the Legacy forfeit must be visible.",
        )
    })
}
