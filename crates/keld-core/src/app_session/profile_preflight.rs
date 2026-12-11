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
/// Local nonrelease review candidate: exact measured marked BOOT8/graph/policy.
/// W5 approved policy inputs: GH1189/7048754018; stage qualification boundary:
/// GH499/7241372483. The previous triple is replaced, never a fallback.
/// Actual marked stage observation: B2.09 witness V5, SHA-256
/// 0c069e517410259478851b8024d50cd5b6035953208d1de763abf03f995d5bbe.
/// The marker-stripped control is not eligible for this distribution.
/// This candidate requires independent Host/Guard eligibility before launch.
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
        0xb7, 0x40, 0xd4, 0x5c, 0x3f, 0x12, 0xdc, 0x80, 0xbb, 0xd8, 0xf5, 0x73, 0xa3, 0xd2, 0x00,
        0x32, 0xdd, 0x4c, 0x6e, 0x5c, 0xda, 0xb5, 0x1e, 0x90, 0xb0, 0x1b, 0x8c, 0x87, 0x19, 0x29,
        0x4d, 0x34,
    ],
    graph: [
        0xdd, 0xa7, 0xed, 0x34, 0x41, 0xa0, 0x45, 0xfa, 0x35, 0x0a, 0x40, 0x36, 0x47, 0xe7, 0x62,
        0xfb, 0xe0, 0x94, 0xd2, 0x31, 0x6b, 0xb5, 0x1a, 0xa9, 0x90, 0x72, 0xcc, 0x37, 0x4a, 0x6f,
        0x64, 0x0d,
    ],
    permissions: [
        0xcf, 0x8b, 0x3d, 0xca, 0x76, 0x7d, 0x8d, 0x54, 0xaf, 0x03, 0x89, 0xf9, 0x00, 0x44, 0x1f,
        0xa2, 0x7a, 0xed, 0xff, 0x31, 0xb4, 0x0b, 0xd6, 0xd3, 0xcf, 0xf6, 0x8d, 0x5e, 0x96, 0x79,
        0xf6, 0xbd,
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
    fn measured_marked_qualification_replaces_historical_and_stripped_triples() {
        // Frozen actual B2.09 stage measurements, separately read and reviewed.
        let marked = LegacyGraphIdentity {
            boot: [
                0xb7, 0x40, 0xd4, 0x5c, 0x3f, 0x12, 0xdc, 0x80, 0xbb, 0xd8, 0xf5, 0x73, 0xa3, 0xd2,
                0x00, 0x32, 0xdd, 0x4c, 0x6e, 0x5c, 0xda, 0xb5, 0x1e, 0x90, 0xb0, 0x1b, 0x8c, 0x87,
                0x19, 0x29, 0x4d, 0x34,
            ],
            graph: [
                0xdd, 0xa7, 0xed, 0x34, 0x41, 0xa0, 0x45, 0xfa, 0x35, 0x0a, 0x40, 0x36, 0x47, 0xe7,
                0x62, 0xfb, 0xe0, 0x94, 0xd2, 0x31, 0x6b, 0xb5, 0x1a, 0xa9, 0x90, 0x72, 0xcc, 0x37,
                0x4a, 0x6f, 0x64, 0x0d,
            ],
            permissions: [
                0xcf, 0x8b, 0x3d, 0xca, 0x76, 0x7d, 0x8d, 0x54, 0xaf, 0x03, 0x89, 0xf9, 0x00, 0x44,
                0x1f, 0xa2, 0x7a, 0xed, 0xff, 0x31, 0xb4, 0x0b, 0xd6, 0xd3, 0xcf, 0xf6, 0x8d, 0x5e,
                0x96, 0x79, 0xf6, 0xbd,
            ],
        };
        let stripped = LegacyGraphIdentity {
            boot: [
                0x4f, 0x7d, 0xda, 0xca, 0x2c, 0x1e, 0x26, 0xe8, 0x87, 0xbd, 0xf3, 0x8a, 0x57, 0x7e,
                0x16, 0xfb, 0xf2, 0x02, 0x51, 0x87, 0x77, 0x4f, 0x89, 0xd5, 0xfa, 0xbe, 0xa7, 0xb5,
                0x7f, 0xdc, 0x0f, 0x9c,
            ],
            graph: [
                0xdd, 0xa7, 0xed, 0x34, 0x41, 0xa0, 0x45, 0xfa, 0x35, 0x0a, 0x40, 0x36, 0x47, 0xe7,
                0x62, 0xfb, 0xe0, 0x94, 0xd2, 0x31, 0x6b, 0xb5, 0x1a, 0xa9, 0x90, 0x72, 0xcc, 0x37,
                0x4a, 0x6f, 0x64, 0x0d,
            ],
            permissions: [
                0xd3, 0x65, 0x69, 0xd1, 0x5e, 0xed, 0x0b, 0xec, 0x79, 0x84, 0x7c, 0x2f, 0x2e, 0xc3,
                0x48, 0x24, 0xd5, 0x08, 0x25, 0x72, 0x61, 0x42, 0xe5, 0x67, 0x8f, 0x16, 0x84, 0xd6,
                0x41, 0xc2, 0xb1, 0x2b,
            ],
        };
        let historical = LegacyGraphIdentity {
            boot: [
                0x60, 0x58, 0x27, 0x98, 0xf3, 0xa6, 0xed, 0x69, 0xc5, 0x6a, 0x1e, 0x77, 0xc9, 0xca,
                0xf1, 0xdd, 0x21, 0xbf, 0x12, 0x7c, 0x83, 0x9f, 0x1e, 0x3e, 0x1a, 0x30, 0xa8, 0x33,
                0x4e, 0x98, 0x2f, 0xb6,
            ],
            graph: [
                0xfe, 0xba, 0x17, 0xb8, 0x48, 0xce, 0x3a, 0xb5, 0xb7, 0x0f, 0x06, 0x7e, 0xed, 0xae,
                0x4d, 0x90, 0x63, 0xa2, 0xd7, 0xfc, 0x96, 0xeb, 0x8e, 0x70, 0x3b, 0x6c, 0x1d, 0xa1,
                0x05, 0xfc, 0x72, 0xfd,
            ],
            permissions: [
                0xd3, 0x65, 0x69, 0xd1, 0x5e, 0xed, 0x0b, 0xec, 0x79, 0x84, 0x7c, 0x2f, 0x2e, 0xc3,
                0x48, 0x24, 0xd5, 0x08, 0x25, 0x72, 0x61, 0x42, 0xe5, 0x67, 0x8f, 0x16, 0x84, 0xd6,
                0x41, 0xc2, 0xb1, 0x2b,
            ],
        };
        assert!(require_qualified_legacy_graph(marked).is_ok());
        assert!(require_qualified_legacy_graph(stripped).is_err());
        assert!(require_qualified_legacy_graph(historical).is_err());
        for rejected in [
            LegacyGraphIdentity {
                boot: stripped.boot,
                ..marked
            },
            LegacyGraphIdentity {
                permissions: stripped.permissions,
                ..marked
            },
            LegacyGraphIdentity {
                graph: historical.graph,
                ..marked
            },
            LegacyGraphIdentity {
                boot: historical.boot,
                ..marked
            },
        ] {
            assert!(require_qualified_legacy_graph(rejected).is_err());
        }
    }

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
