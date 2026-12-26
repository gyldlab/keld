//! The original-preload cases on a real `WKWebView`.
//!
//! `AppKit` needs the main thread, which libtest never gives a test. So this
//! binary has no harness: it answers nextest's listing itself, runs the one case
//! it is asked for on its main thread, and otherwise runs each case in a child.

#[cfg(target_os = "macos")]
const CASES: [&str; 13] = [
    "preload-origin",
    "preload-preflight-facts",
    "preload-postbind-burst",
    "preload-send-backpressure",
    "preload-event-retired",
    "preload-event-page-killed",
    "preload-event-page-stuck",
    "preload-page-stuck",
    "preload-call-flood",
    "preload-call-flood-loading",
    "preload-resource-budget",
    "preload-held-quit",
    "preload-held-destroy",
];

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().any(|arg| arg == name);
    if flag("--ignored") {
        return;
    }
    if flag("--list") {
        for case in CASES {
            println!("{case}: test");
        }
        return;
    }
    let named = args.iter().find(|arg| !arg.starts_with("--"));
    let chosen = |case: &&str| {
        named
            .is_none_or(|name| *name == *case || (!flag("--exact") && case.contains(name.as_str())))
    };
    let cases: Vec<&str> = CASES.into_iter().filter(chosen).collect();
    if let ([case], true) = (cases.as_slice(), flag("--exact")) {
        run(case).unwrap_or_else(|error| panic!("{case}: {error}"));
        return;
    }
    for case in cases {
        let status = std::process::Command::new(std::env::current_exe().expect("this test binary"))
            .args([case, "--exact"])
            .status()
            .expect("run one case");
        assert!(status.success(), "{case}: {status}");
    }
}

#[cfg(target_os = "macos")]
fn run(case: &str) -> Result<(), Box<dyn std::error::Error>> {
    use keld_wv::wkwebview::{VerifiedWebAsset, run_s1_resource_fixture_child};
    use sha2::{Digest as _, Sha256};
    use std::fs::{self, File};
    use std::path::PathBuf;

    const HTML: &[u8] = b"<!doctype html><html><head><meta charset=\"utf-8\"></head><body>Native custody fixture</body></html>\n";
    // Its first document floods the bridge before the page has finished loading:
    // each failed image starts the next, which holds the load open meanwhile.
    const FLOOD_PAGE: &[u8] =
        b"<!doctype html><html><body><script src=\"flood.js\"></script></body></html>\n";
    const FLOOD_SCRIPT: &[u8] = br#"const image = new Image();
image.onerror = () => {
  if (performance.now() < 500) image.src = "missing.png?" + performance.now();
  else if (!sessionStorage.getItem("flooded")) {
    sessionStorage.setItem("flooded", "1");
    for (let call = 1; call <= 200; call += 1)
      document.dispatchEvent(new CustomEvent("__keld_page_call_data_v1", {
        detail: JSON.stringify({ v: 1, kind: "call", call, method: "sendMessage", args: [] }),
      }));
  }
};
image.src = "missing.png";
"#;
    const POLICY: &[u8] =
        br#"{"profile":"legacy","windows":{"fixture":{"web":{"csp":"original-editor-offline"}}}}"#;
    // Too large for the budget that the case leaves free while it holds the rest.
    let large_page = [HTML, " ".repeat(128 * 1024).as_bytes()].concat();
    let files: &[(&str, &[u8])] = if case == "preload-call-flood-loading" {
        &[("index.html", FLOOD_PAGE), ("flood.js", FLOOD_SCRIPT)]
    } else if case == "preload-resource-budget" {
        &[("index.html", &large_page)]
    } else {
        &[("index.html", HTML)]
    };
    let directory = tempfile::tempdir()?;
    let root = directory.path().canonicalize()?;
    let webapp = root.join("webapp");
    fs::create_dir(&webapp)?;
    let mut assets = Vec::new();
    for (name, bytes) in files {
        fs::write(webapp.join(name), bytes)?;
        assets.push(VerifiedWebAsset {
            path: PathBuf::from(name),
            size: bytes.len() as u64,
            sha256: Sha256::digest(bytes).into(),
        });
    }
    let policy_path = root.join("keld.permissions.jsonc");
    fs::write(&policy_path, POLICY)?;
    let manifest = keld_guard::verified_manifest::load_verified_manifest(
        File::open(&policy_path)?,
        policy_path,
        Sha256::digest(POLICY).into(),
    )?;
    let report = run_s1_resource_fixture_child(
        &webapp,
        assets,
        Sha256::digest(b"gh1404-held-native-quit-fixture-v1").into(),
        manifest.resolve_window_csp("fixture")?,
        case,
    )?;
    println!("{}", serde_json::to_string(&report)?);
    Ok(())
}
