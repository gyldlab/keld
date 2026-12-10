//! Separately selectable KEL89 Bun response-body tests. The default suite
//! includes them; they do not arm a receipt in the original four-case test.
use super::quit_diagnostics::initial_bun_body_stage;
use super::{
    AUTH_QUIT_RECEIPT_ANCHOR, CASES, QuitBodyReceipt, SmokeResult, require,
    run_case_with_body_receipt, with_auth_quit_body_receipt,
};
use crate::support::EVENT_DEADLINE;
use crate::support::control::wait_child_output;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const AUTH_FIXTURE: &str = include_str!("../../../../fixtures/public_auth_app.ts");

#[test]
fn actual_default_deny_quit_body_is_verified_by_real_bun_before_kernel_exit() -> SmokeResult<()> {
    // This separately named test never changes the original KEL89 four-case test.
    // The same real Host/Guardian/Bun chain and original per-CLI 20s clock
    // remain mandatory. A native one-use GET/ACK proves body consumption
    // before the fixture reaches its actual app.quit() callsite.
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
        .prefix("kel89-body-receipt-")
        .tempdir_in("/tmp")?;
    let mut receipt = QuitBodyReceipt::arm();
    let _ = run_case_with_body_receipt(
        owned.path(),
        repo,
        &cli,
        &host,
        None,
        &CASES[0],
        Some(&mut receipt),
    )?;
    Ok(())
}

#[test]
fn shipping_auth_fixture_really_checks_quit_body_before_native_ack_and_app_quit() {
    let body = AUTH_FIXTURE
        .find("await quit.text() !== \"quit\"")
        .expect("original real Bun body comparison before native receipt");
    let receipt_anchor = AUTH_FIXTURE
        .find(AUTH_QUIT_RECEIPT_ANCHOR)
        .expect("real Bun post-body marker used by the separate selector");
    let quit = AUTH_FIXTURE
        .find("await app.quit();")
        .expect("shipping ordinary API Quit callsite");
    assert!(
        body < receipt_anchor && receipt_anchor < quit,
        "real Bun quit.text() must precede the test-only ACK and public app.quit()"
    );
}

#[test]
fn initial_body_diagnostic_distinguishes_armed_from_unarmed() {
    assert_eq!(initial_bun_body_stage(false), "not_armed");
    assert_eq!(initial_bun_body_stage(true), "armed_not_sampled");
}

#[test]
fn generated_auth_fixture_only_publishes_after_the_expected_synthetic_body() -> SmokeResult<()> {
    // Test the exact body's generated verifier with a local stub, not a live
    // auth request, listener, launcher, or an altered shipping fixture.
    let rendered = with_auth_quit_body_receipt(AUTH_FIXTURE, 1, "fixture-only")?;
    let verifier = rendered
        .split_once("const quit = await fetch(observation + \"/quit\");\n")
        .expect("actual fixture response acquisition")
        .1
        .split_once(AUTH_QUIT_RECEIPT_ANCHOR)
        .expect("end of the generated verification and receipt fragment")
        .0;
    let script = format!(
        r#"
const check = async (text, expected) => {{
  const quit = new Response(text);
  let sent = 0;
  const fetch = async () => {{
    sent++;
    return new Response("ack");
  }};
  try {{
    {verifier}
    if (!expected) throw new Error("incorrect synthetic body was accepted");
  }} catch (error) {{
    if (expected || error.message !== "invalid ordinary fixture Quit command") throw error;
  }}
  if (sent !== Number(expected)) throw new Error("incorrect synthetic receipt count");
}};
await check("quit", true);
await check("keep-open", false);
"#
    );
    let child = Command::new("bun")
        .args(["-e", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let output = wait_child_output(child, EVENT_DEADLINE);
    require(
        output.status.success(),
        "synthetic auth Quit verifier failed",
    )?;
    Ok(())
}
