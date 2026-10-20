//! Optional KEL89 body-proof fixture; never part of the default public auth selector.
use super::{CASES, QuitBodyReceipt, SmokeResult, require, run_case_with_receipt};
use std::path::{Path, PathBuf};

// Only the separate native diagnostic app receives this extra causal hop.
// The normal KEL89 source is bundled verbatim and keeps its original timing.
pub(super) fn opt_in_body_verified_source(
    body: &str,
    receipt: &QuitBodyReceipt,
) -> SmokeResult<String> {
    const AFTER_REAL_BODY: &str = "if (!quit.ok || await quit.text() !== \"quit\") throw new Error(\"invalid ordinary fixture Quit command\");\n";
    require(
        body.matches(AFTER_REAL_BODY).count() == 1
            && !body.contains("keld-body-verified/")
            && body.contains("const quit = await fetch(observation + \"/quit\");")
            && body.contains("await app.quit();"),
        "opt-in receipt requires an unmodified real HTTP Quit before native verification",
    )?;
    let hook = format!(
        "const bodyReceipt = await fetch(\"http://127.0.0.1:{}/keld-body-verified/{}\");\nif (!bodyReceipt.ok || await bodyReceipt.text() !== \"ack\") throw new Error(\"native body receipt rejected\");\n",
        receipt.port(),
        receipt.token(),
    );
    Ok(body.replacen(AFTER_REAL_BODY, &format!("{AFTER_REAL_BODY}{hook}"), 1))
}

#[test]
fn opt_in_consecutive_auth_quit_observes_native_bun_body_receipt() -> SmokeResult<()> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .ok_or("workspace root")?;
    let host = PathBuf::from(env!("CARGO_BIN_EXE_keld-host"));
    let cli = host.parent().ok_or("host installation root")?.join("keld");
    require(
        cli.is_file() && host.is_file(),
        "shipping CLI and Host must exist",
    )?;
    let owned = tempfile::Builder::new()
        .prefix("kel89-native-body-")
        .tempdir_in("/tmp")?;
    for case in &CASES {
        let mut receipt = QuitBodyReceipt::arm();
        let _ = run_case_with_receipt(
            owned.path(),
            repo,
            &cli,
            &host,
            None,
            case,
            Some(&mut receipt),
        )?;
        receipt.assert_verified();
    }
    Ok(())
}

#[test]
fn opt_in_native_body_receipt_is_after_real_body_and_before_public_quit() {
    let receipt = QuitBodyReceipt::arm();
    let original = include_str!("../../../../fixtures/public_auth_app.ts");
    let instrumented =
        opt_in_body_verified_source(original, &receipt).expect("one opt-in source boundary");
    let body_end = instrumented.find("await quit.text() !== \"quit\"").unwrap();
    let native_get = instrumented
        .find("const bodyReceipt = await fetch(")
        .unwrap();
    let public_quit = instrumented.find("await app.quit();").unwrap();
    assert!(body_end < native_get && native_get < public_quit);
    assert!(!original.contains("keld-body-verified/"));
    let no_get = original.replace(
        "const quit = await fetch(observation + \"/quit\");",
        "const quit = new Response(\"quit\");",
    );
    assert!(
        opt_in_body_verified_source(&no_get, &receipt).is_err(),
        "a synthetic Quit body must never satisfy the selected integration"
    );
    let forged = original.replacen(
        "const quit = await fetch(observation + \"/quit\");",
        "await fetch('http://127.0.0.1:9/keld-body-verified/forged');\nconst quit = await fetch(observation + \"/quit\");",
        1,
    );
    assert!(
        opt_in_body_verified_source(&forged, &receipt).is_err(),
        "a pre-body forged native GET must not enter the verified fixture"
    );
    let wrong_body = original.replace(
        "await quit.text() !== \"quit\"",
        "await quit.text() !== \"wrong\"",
    );
    assert!(
        opt_in_body_verified_source(&wrong_body, &receipt).is_err(),
        "mutating the real HTTP body oracle must be rejected"
    );
}
