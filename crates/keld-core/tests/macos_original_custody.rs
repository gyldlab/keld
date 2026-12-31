//! The original-preload cases on a real `WKWebView`.
//!
//! `AppKit` needs the main thread, which libtest never gives a test. So this
//! binary has no harness: it answers nextest's listing itself, runs the one case
//! it is asked for on its main thread, and otherwise runs each case in a child.

#[cfg(all(target_os = "macos", debug_assertions))]
const CASES: [&str; 29] = [
    "blocked-destroy",
    "blocked-quit",
    "native-task-stop",
    "page-collection",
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
    "preload-page-reload",
    "preload-resource-fanout",
    "preload-postbind-effect-burst",
    "preload-postbind-refusal-order",
    "preload-postbind-retire-order",
    "preload-control-error",
    "preload-replay",
    "preload-stale-close-cut",
    "preload-held-conditional-destroy",
    "preload-held-bootstrap",
    "preload-attempt-hook-denied",
    "preload-attempt-hook-reentrant",
];

// The native fixture these cases drive exists in debug builds only.
#[cfg(not(all(target_os = "macos", debug_assertions)))]
fn main() {}

#[cfg(all(target_os = "macos", debug_assertions))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut list, mut exact, mut ignored) = (false, false, false);
    let (mut names, mut skips) = (Vec::new(), Vec::new());
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let (option, inline) = match arg.split_once('=') {
            Some((option, value)) if arg.starts_with('-') => (option, Some(value.to_owned())),
            _ => (arg.as_str(), None),
        };
        match option {
            "--list" => list = true,
            "--exact" => exact = true,
            "--ignored" => ignored = true,
            "--nocapture" | "--no-capture" | "--show-output" | "--include-ignored" | "--quiet"
            | "-q" => {}
            "--skip" => skips.extend(inline.or_else(|| args.next())),
            // Accepted for `cargo test`; the cases always run one at a time.
            "--format" | "--color" | "--test-threads" => {
                drop(inline.or_else(|| args.next()));
            }
            _ if arg.starts_with('-') => {
                return Err(format!("unsupported option {arg}").into());
            }
            _ => names.push(arg),
        }
    }
    let matches = |case: &str, name: &String| case == name || (!exact && case.contains(name));
    let cases: Vec<&str> = CASES
        .into_iter()
        .filter(|case| {
            !ignored && (names.is_empty() || names.iter().any(|name| matches(case, name)))
        })
        .filter(|case| !skips.iter().any(|name| matches(case, name)))
        .collect();
    if list {
        for case in cases {
            println!("{case}: test");
        }
        return Ok(());
    }
    println!("running {} tests", cases.len());
    if let ([case], true) = (cases.as_slice(), exact) {
        let driven = std::env::var_os(DRIVEN).is_some();
        return if driven && *case == "page-collection" {
            println!(
                "{}",
                keld_wv::wkwebview::run_page_collection_fixture_child()?
            );
            Ok(())
        } else if case.starts_with("preload-") || driven {
            run(case)
        } else {
            // These hold a real file read open, so they take commands as they go.
            drive(case)
        };
    }
    for case in cases {
        let status = std::process::Command::new(std::env::current_exe()?)
            .args([case, "--exact"])
            .status()?;
        if !status.success() {
            return Err(format!("{case}: {status}").into());
        }
    }
    Ok(())
}

#[cfg(all(target_os = "macos", debug_assertions))]
const DRIVEN: &str = "KELD_CUSTODY_CASE_DRIVEN";

/// Answers each reported phase of one held-read case with its next command.
#[cfg(all(target_os = "macos", debug_assertions))]
fn drive(case: &str) -> Result<(), Box<dyn std::error::Error>> {
    use std::io::{BufRead as _, BufReader, Write as _};
    use std::process::{Command, Stdio};

    let mut command = Command::new(std::env::current_exe()?);
    command.args([case, "--exact"]).env(DRIVEN, "1");
    if case == "page-collection" {
        // WebKit's own timer would free the same garbage.
        command.env("__XPC_JSC_percentCPUPerMBForFullTimer", "0.000000001");
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut commands = child.stdin.take().ok_or("no command pipe")?;
    let phases = BufReader::new(child.stdout.take().ok_or("no phase pipe")?);
    for line in phases.lines() {
        let line = line?;
        println!("{line}");
        let Ok(report) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        let command = match report["phase"].as_str() {
            Some("held") => "cancel",
            Some("cancel-pending" | "task-stopped") => "release",
            Some("stopped-drained") => "finish",
            Some("released") if case == "blocked-destroy" => "finish",
            Some("owners-dropped") => "exit",
            _ => continue,
        };
        writeln!(commands, "{command}")?;
    }
    let status = child.wait()?;
    if !status.success() {
        return Err(format!("{case}: {status}").into());
    }
    Ok(())
}

#[cfg(all(target_os = "macos", debug_assertions))]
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
    // All requests start in one turn, far more than one window can read at once.
    const FANOUT_PAGE: &[u8] =
        b"<!doctype html><html><body><script src=\"fanout.js\"></script></body></html>\n";
    const FANOUT_SCRIPT: &[u8] = br"let loaded = 0, failed = 0;
const settled = () => {
  if (loaded + failed === 300) location.hash = `#loaded-${loaded}-failed-${failed}`;
};
for (let index = 0; index < 300; index += 1) {
  const image = new Image();
  image.onload = () => { loaded += 1; settled(); };
  image.onerror = () => { failed += 1; settled(); };
  image.src = `leak.svg?${index}`;
}
";
    const IMAGE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"></svg>"#;
    const POLICY: &[u8] =
        br#"{"profile":"legacy","windows":{"fixture":{"web":{"csp":"original-editor-offline"}}}}"#;
    // Too large for the budget that the case leaves free while it holds the rest.
    let large_page = [HTML, " ".repeat(128 * 1024).as_bytes()].concat();
    let files: &[(&str, &[u8])] = if case == "preload-call-flood-loading" {
        &[("index.html", FLOOD_PAGE), ("flood.js", FLOOD_SCRIPT)]
    } else if case == "preload-resource-budget" {
        &[("index.html", &large_page)]
    } else if case == "preload-resource-fanout" {
        &[
            ("fanout.js", FANOUT_SCRIPT),
            ("index.html", FANOUT_PAGE),
            ("leak.svg", IMAGE),
        ]
    } else if !case.starts_with("preload-") {
        &[("index.html", HTML), ("leak.svg", IMAGE)]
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
