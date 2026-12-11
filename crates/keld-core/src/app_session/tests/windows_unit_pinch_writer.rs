//! A real inert primary observes the selected document through the complete direct session.
#![forbid(unsafe_code)]

use super::graph_contract::tests::prepared_original_window_source;
use super::{
    DirectSessionEnd, DirectSessionInputs, GuardSnapshot, SessionShutdownState, WindowsProfileMode,
    run_direct_app_session,
};
use keld_guard::{AdmittedRootUrl, RootRelativeComponents};
use keld_runtime::primary::PrimaryRoleConfig;
use keld_wv::ApplicationNameForUserAgent;
use std::path::Path;

pub(crate) fn run() {
    let version = keld_wv::webview2::runtime_version().expect("actual WebView2 Runtime");
    println!("KELD_GH459_WEBVIEW2 {version}");
    let host = keld_runtime::windows_job::install_host_death_job().expect("real host-death Job");
    let (stage, source, preload) = prepared_original_window_source(
        ApplicationNameForUserAgent::new("unit-pinch/1.0".into()).expect("fixture name"),
    );
    let root = stage.path().join("copied-app");
    let policy = stage.path().join("verified-policy.json");
    let verified = keld_guard::verified_manifest::load_verified_manifest(
        std::fs::File::open(&policy).expect("same retained fixture policy"),
        policy,
        source.launch_policy().verified_sha256(),
    )
    .expect("same Guard receipt as selected source");
    let guard = GuardSnapshot::prepare(verified).expect("prepare real Guard");
    let code_root = root
        .join("client/assets")
        .canonicalize()
        .expect("selected root");
    let url = AdmittedRootUrl::from_normalized_drive_path(&code_root)
        .expect("admitted root")
        .url_for(
            &RootRelativeComponents::from_graph_path("nested/editor.html").expect("entry"),
            Some("gh459=writer"),
        )
        .expect("selected document URL");
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/app_session/tests/fixtures/windows_unit_pinch_writer.ts");
    let report = stage.path().join("writer-observation.json");
    let resolver = stage.path().join("fixture-tsconfig.json");
    let transport = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/@keld/kipc/src/transport.ts")
        .display()
        .to_string()
        .replace(std::path::MAIN_SEPARATOR, "/");
    std::fs::write(
        &resolver,
        serde_json::to_vec(
            &serde_json::json!({"compilerOptions":{"paths":{"@keld/kipc":[transport]}}}),
        )
        .expect("fixture resolver JSON"),
    )
    .expect("fixture resolver");
    let config = PrimaryRoleConfig::primary("bun")
        .source_recheck(source.launch_graph().clone())
        .arg(format!("--tsconfig-override={}", resolver.display()))
        .arg("--no-env-file")
        .arg("--no-install")
        .arg("--define=__KELD_RUNTIME_PROCESS_FACTS__:true")
        .arg(&script)
        .arg(&preload)
        .arg(&url)
        .arg(&report)
        .require_runtime_process_facts();
    let inputs = DirectSessionInputs {
        root: &root,
        name: "GH459 inert document",
        entry_path: &script,
        html: None,
        windows_profile_mode: WindowsProfileMode::EphemeralDev,
        original_source: Some(&source),
        pre_init_terminal: |err| {
            eprintln!("{err}");
            std::process::exit(2)
        },
        host_death_job: &host,
        guard_snapshot: Some(&guard),
    };
    let mut retained = None;
    let result = run_direct_app_session(
        &inputs,
        &SessionShutdownState::new(),
        None,
        Some(config),
        false,
        &mut retained,
    );
    assert!(
        matches!(result, Ok(DirectSessionEnd::Ordinary)),
        "session result {result:?}"
    );
    assert!(retained.is_none(), "native session still retained");
    let observed: serde_json::Value = serde_json::from_slice(
        &std::fs::read(&report).expect("primary produced its wire observation"),
    )
    .expect("valid actual report");
    assert_eq!(observed["url"], url, "primary report {observed}");
    let marker = std::fs::read_to_string(report.with_extension("json.attempt"))
        .expect("one Runtime attempt");
    assert_eq!(
        observed["pid"].as_u64().expect("Bun PID").to_string(),
        marker
    );
    assert_eq!(observed["tags"], serde_json::json!([8, 11]));
    assert_eq!(observed["result"], "Loaded");
    assert_eq!(observed["terminalTags"], serde_json::json!([8, 11]));
    println!("KELD_GH459_NATIVE_WRITER {observed}");
}
