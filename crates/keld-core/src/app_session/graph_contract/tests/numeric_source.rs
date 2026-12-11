//! Native-only numeric Echo app fixture. W6's request()/mainResp image is untouched.
use super::*;
use crate::app_session::GuardSnapshot;
use crate::app_session::original_webapp::PreparedOriginalSource;
use std::sync::Arc;

/// Bind a separately verified immutable channel policy to the same actual
/// retained Windows graph and preload. This is a fixture, not a release grant.
pub(in crate::app_session) fn prepared_numeric_route_source(
    name: keld_wv::ApplicationNameForUserAgent,
    numeric_case: &str,
) -> (
    tempfile::TempDir,
    Arc<PreparedOriginalSource>,
    PathBuf,
    GuardSnapshot,
) {
    // A and B both use the SAME unchanged original preload and public Invoke.
    // Only the separate qualified numeric page is a replay fixture.
    let fixture = Fixture::with_preload(include_bytes!(
        "../../tests/fixtures/core_original_roundtrip_preload.cjs"
    ));
    let html = format!(
        "<!doctype html><html data-numeric-case=\"{}\"><body>Numeric original<script src=\"numeric-echo.js\"></script></body></html>\n",
        numeric_case
    );
    Fixture::write(
        &fixture.root,
        "client/assets/nested/editor.html",
        html.as_bytes(),
    );
    Fixture::write(
        &fixture.root,
        "client/assets/nested/numeric-echo.js",
        match numeric_case {
            "replay" => {
                include_bytes!("../../tests/fixtures/core_numeric_replay_page.js").as_slice()
            }
            "iframe" => {
                include_bytes!("../../tests/fixtures/core_numeric_iframe_csp_page.js").as_slice()
            }
            _ => include_bytes!("../../tests/fixtures/core_numeric_invoke_page.js").as_slice(),
        },
    );
    if numeric_case == "iframe" {
        Fixture::write(
            &fixture.root,
            "client/assets/nested/foreign-frame.html",
            b"<!doctype html><html><body>Foreign frame<script src=\"foreign-frame.js\"></script></body></html>",
        );
        Fixture::write(
            &fixture.root,
            "client/assets/nested/foreign-frame.js",
            include_bytes!("../../tests/fixtures/core_numeric_foreign_frame.js"),
        );
    }
    Fixture::write(
        &fixture.root,
        ORIGINAL_RUNTIME_ENTRY_PATH,
        &windows_original_entry_bootstrap_source(MAIN)
            .expect("canonical accepted Windows bootstrap"),
    );
    let graph = Arc::new(bind(&fixture, Some(&qualification())).expect("real pinned app graph"));
    let policy_bytes: &[u8] = if numeric_case != "deny" {
        br#"{"profile":"legacy","windows":{"editor":{"channels":["el:nativeProbe","el:1"],"web":{"csp":"original-editor-offline"}}}}"#
    } else {
        br#"{"profile":"legacy","windows":{"editor":{"channels":["el:nativeProbe"],"web":{"csp":"original-editor-offline"}}}}"#
    };
    let path = fixture.owned.path().join("numeric-echo-policy.json");
    fs::write(&path, policy_bytes).expect("separately frozen numeric policy");
    let verified = keld_guard::verified_manifest::load_verified_manifest(
        File::open(&path).expect("retained selected numeric policy"),
        path,
        Sha256::digest(policy_bytes).into(),
    )
    .expect("actual immutable manifest digest");
    let window_policy = verified
        .resolve_unique_original_window_csp()
        .expect("one original numeric window key");
    let guard = GuardSnapshot::prepare(verified).expect("real immutable Guard");
    let prepared = PreparedOriginalSource::prepare(graph, window_policy, Some(name))
        .expect("same qualified original graph and Guard policy");
    let preload = fixture.root.join(PRELOAD);
    (fixture.owned, Arc::new(prepared), preload, guard)
}
