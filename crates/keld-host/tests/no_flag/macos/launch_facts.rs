//! A real no-flag dev Host delivers the application's facts to the Electron facade.

use std::fs;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::renderer_bridge::bundle_public_api_entry;
use crate::support::EVENT_DEADLINE;
use crate::support::control::wait_child_output;
use crate::support::dev_cycle::ShippingLaunchCleanup;

fn independent_native_facts() -> serde_json::Value {
    // Independent public URL-returning Foundation API, not Core's path-query
    // helper or the emitted launch record. This observer creates no directory.
    const SCRIPT: &str = r#"
import Foundation
let manager = FileManager.default
let appData = manager.urls(for: .applicationSupportDirectory, in: .userDomainMask)
let documents = manager.urls(for: .documentDirectory, in: .userDomainMask)
guard appData.count == 1 && documents.count == 1 else { exit(2) }
// These unbundled test processes use the same native preferences context.
// This observes preferred language, not Chromium/WebKit locale negotiation.
guard let locale = Locale.preferredLanguages.first else { exit(3) }
let result = ["appData": appData[0].path, "documents": documents[0].path, "locale": locale]
FileHandle.standardOutput.write(try JSONSerialization.data(withJSONObject: result))
"#;
    let child = Command::new("/usr/bin/xcrun")
        .args(["swift", "-e", SCRIPT])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("independent native facts observer");
    let output = wait_child_output(child, EVENT_DEADLINE);
    assert!(
        output.status.success(),
        "native facts observer failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("native facts JSON")
}

#[test]
fn shipping_host_delivers_development_facts_before_ready_and_quits_cleanly() {
    let temp = tempfile::tempdir().expect("launch-facts project");
    let project = temp.path().join("project");
    fs::create_dir_all(project.join("src")).expect("source directory");
    let native = independent_native_facts();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root");
    let facade = serde_json::to_string(&repo.join("packages/@keld/electron/src/app.ts"))
        .expect("facade import");
    let api = serde_json::to_string(&repo.join("packages/@keld/api/src/app.ts"))
        .expect("lifecycle import");
    let observed = serde_json::to_string(temp.path().to_str().expect("test root UTF-8"))
        .expect("observer path");
    let entry = format!(
        r#"import {{ app as facade }} from {facade};
import {{ app }} from {api};
import {{ writeFileSync }} from "node:fs";
process.env.HOME = "/not-the-native-home";
process.env.LANG = "zz_TEST.UTF-8";
process.env.LC_ALL = "zz_TEST.UTF-8";
const read = () => ({{ name: facade.getName(), property: facade.name,
    root: facade.getAppPath(), packaged: facade.isPackaged,
    version: facade.getVersion(), appData: facade.getPath("appData"),
    userData: facade.getPath("userData"), documents: facade.getPath("documents"),
    locale: facade.getLocale() }});
const record = (file) => writeFileSync({observed} + file,
    JSON.stringify({{...read(), ready: app.isReady()}}));
record("/before.json");
await app.whenReady();
record("/after.json");
await app.quit();
console.error("GH452_QUIT_ACK");
"#
    );
    bundle_public_api_entry(&project, repo, "gh452-launch-facts", &entry);
    fs::write(
        project.join("keld.config.ts"),
        "export default {\n  name: \"GH452 native values\",\n  version: \"29.1.7-native+initial\",\n  entry: \"src/main.ts\",\n  initialWindow: \"none\",\n} as const;\n",
    ).expect("facade development config");
    let stage =
        keld_cli::boot::stage_dev_boot(&project, Path::new(env!("CARGO_BIN_EXE_keld-host")))
            .expect("shipping stage compiler");
    let child = Command::new(stage.host())
        .process_group(0)
        .current_dir(temp.path()) // A different cwd must not become the app path.
        .env("KELD_DEV_LEASE", "stdin-v1")
        .env("KELD_DEV_STAGE_ID", crate::dev_stage_id(stage.root()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("shipping no-flag Host");
    let mut cleanup = ShippingLaunchCleanup::new(child);
    let lease = cleanup
        .cli
        .as_mut()
        .expect("live Host")
        .stdin
        .take()
        .expect("retained dev lease");
    let output = wait_child_output(cleanup.release(), EVENT_DEADLINE);
    drop(lease);
    let stderr = String::from_utf8(output.stderr).expect("Host output UTF-8");
    assert!(output.status.success(), "Host failed: {stderr}");
    for (file, ready) in [("before.json", false), ("after.json", true)] {
        let observed: serde_json::Value =
            serde_json::from_slice(&fs::read(temp.path().join(file)).expect("observed facts"))
                .expect("observed data");
        assert_eq!(
            observed,
            serde_json::json!({
                "name": "GH452 native values", "property": "GH452 native values",
                "root": stage.root().to_str().expect("test root UTF-8"), "packaged": false, "ready": ready,
                "version": "29.1.7-native+initial", "appData": native["appData"],
                "documents": native["documents"],
                "locale": native["locale"],
                "userData": Path::new(native["appData"].as_str().expect("native appData")).join("GH452 native values"),
            })
        );
    }
    assert_eq!(
        stderr
            .lines()
            .filter(|line| *line == "GH452_QUIT_ACK")
            .count(),
        1,
        "{stderr}"
    );
    assert!(
        !stage.root().exists(),
        "normal Host teardown must remove the private stage"
    );
}
