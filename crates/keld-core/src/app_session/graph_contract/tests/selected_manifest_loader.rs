//! Shipping boot-mode selection must preserve the selected Legacy contract.
use super::{bind, fixture_with_entry, qualification};
use crate::app_session::{WindowsBootMode, WindowsGraphSelection, load_windows_boot_manifest};
use keld_guard::{DeclaredProfile, DenyReason, ManifestError, Principal, RendererChannelQuery};
use keld_ipc::guard_dispatch::typed::dispatch_privileged;
use sha2::{Digest as _, Sha256};
use std::{fs, fs::File, sync::Arc};

// Fixed policy inputs; the retained graph is a fixture, not product admission.
const MARKED: &str = r#"{"profile":"legacy","$keldWindowChannelGrants":1,"windows":{"editor":{"channels":["el:open"],"web":{"csp":"original-editor-offline"}}}}"#;

#[test]
fn windows_boot_manifest_respects_selected_legacy_marker() {
    let fixture = fixture_with_entry();
    let graph = bind(&fixture, Some(&qualification())).expect("retained graph fixture");
    let selected = WindowsBootMode::DevelopmentGraph(Box::new(WindowsGraphSelection {
        boot_sha256: [0x42; 32],
        graph: Arc::new(graph),
        version: None,
        single_instance: None,
        application_name_for_user_agent: None,
    }));
    let stripped = MARKED.replace(r#""$keldWindowChannelGrants":1,"#, "");
    let inactive = MARKED.replace(
        r#""$keldWindowChannelGrants":1"#,
        r#""$keldWindowChannelGrants":"1""#,
    );
    let bad = MARKED.replace("el:open", "el:*");
    let owned = tempfile::tempdir().expect("owned policy directory");
    let path = owned.path().join("policy.json");
    let open = || File::open(&path).expect("retained policy handle");
    let mut header = None;
    for (mode, bytes, allowed) in [
        (&selected, MARKED, true),
        (&selected, stripped.as_str(), false),
        (&selected, inactive.as_str(), false),
        (&WindowsBootMode::DevStage, stripped.as_str(), true),
    ] {
        fs::write(&path, bytes).expect("exact policy bytes");
        let digest: [u8; 32] = Sha256::digest(bytes.as_bytes()).into();
        let verified = load_windows_boot_manifest(mode, open(), path.clone(), digest)
            .expect("verified manifest");
        assert_eq!(verified.verified_sha256(), digest);
        assert_eq!(
            verified.manifest().declared_profile(),
            Some(DeclaredProfile::Legacy)
        );
        let csp = verified
            .resolve_unique_original_window_csp()
            .expect("verified CSP");
        if let Some(expected) = &header {
            assert_eq!(&csp.response_header(), expected);
        } else {
            header = Some(csp.response_header());
        }
        let manifest = verified.manifest();
        let mut effects = 0;
        let result = dispatch_privileged(
            manifest,
            Principal::Webview {
                id: 1,
                generation: 1,
            },
            RendererChannelQuery {
                channel: "open",
                current_window: manifest.window_channel_grants("editor"),
            },
            |_| effects += 1,
        );
        if allowed {
            assert!(result.is_ok());
            assert_eq!(effects, 1);
        } else {
            let reason = result.expect_err("unmarked selected policy must deny the literal");
            assert_eq!(
                reason,
                DenyReason::ChannelForbidden {
                    channel: "el:open".into()
                }
            );
            assert_eq!(reason.code(), "KELD-GUARD003");
            assert_eq!(effects, 0);
        }
        let mut wrong = digest;
        wrong[0] ^= 1;
        assert!(matches!(
            load_windows_boot_manifest(mode, open(), path.clone(), wrong),
            Err(ManifestError::IntegrityMismatch { .. })
        ));
        assert_unrelated_denied(manifest);
    }
    fs::write(&path, &bad).expect("malformed marked policy");
    assert!(matches!(
        load_windows_boot_manifest(
            &selected,
            open(),
            path.clone(),
            Sha256::digest(bad.as_bytes()).into()
        ),
        Err(ManifestError::Parse { .. })
    ));
}

fn assert_unrelated_denied(manifest: &keld_guard::PermissionsManifest) {
    let unrelated = dispatch_privileged(
        manifest,
        Principal::Webview {
            id: 1,
            generation: 1,
        },
        RendererChannelQuery {
            channel: "other",
            current_window: manifest.window_channel_grants("editor"),
        },
        |_| panic!("ungranted effect"),
    );
    assert_eq!(unrelated.expect_err("default deny").code(), "KELD-GUARD003");
}
