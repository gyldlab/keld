//! Dedicated debug child for bounded real-WK original-preload fixture cases.

#[cfg(all(target_os = "macos", feature = "profile-test-hooks"))]
fn main() {
    if let Err(error) = run() {
        eprintln!("native custody fixture: {error}");
        std::process::exit(1);
    }
}

#[cfg(not(all(target_os = "macos", feature = "profile-test-hooks")))]
fn main() {
    eprintln!("requires macOS and debug profile-test-hooks; no native proof performed");
    std::process::exit(2);
}

#[cfg(all(target_os = "macos", feature = "profile-test-hooks"))]
fn run() -> Result<(), Box<dyn std::error::Error>> {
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
    let args: Vec<_> = std::env::args_os().collect();
    if !(2..=3).contains(&args.len()) {
        return Err("expected one new absolute fixture directory and optional fixed case".into());
    }
    let case = if args.len() == 2 {
        "preload-held-quit"
    } else {
        args[2].to_str().ok_or("fixture case is not UTF-8")?
    };
    if !matches!(
        case,
        "preload-held-quit"
            | "preload-origin"
            | "preload-preflight-facts"
            | "preload-postbind-burst"
            | "preload-send-backpressure"
            | "preload-event-retired"
            | "preload-event-page-killed"
            | "preload-call-flood"
            | "preload-call-flood-loading"
            | "preload-resource-budget"
    ) {
        return Err("unsupported original preload native fixture case".into());
    }
    // Too large for the budget that the case leaves free while it holds the rest.
    let large_page = [HTML, " ".repeat(128 * 1024).as_bytes()].concat();
    let files: &[(&str, &[u8])] = if case == "preload-call-flood-loading" {
        &[("index.html", FLOOD_PAGE), ("flood.js", FLOOD_SCRIPT)]
    } else if case == "preload-resource-budget" {
        &[("index.html", &large_page)]
    } else {
        &[("index.html", HTML)]
    };
    let root = PathBuf::from(&args[1]);
    if !root.is_absolute() {
        return Err("fixture directory must be absolute".into());
    }
    fs::create_dir(&root)?;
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
