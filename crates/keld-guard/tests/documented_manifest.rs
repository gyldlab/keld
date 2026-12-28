//! The security architecture's example manifest is a contract: it must parse.
use keld_guard::{
    Decision, DenyReason, ManifestError, Principal, capability, evaluate, parse_manifest,
};

const SECURITY: &str = include_str!("../../../docs/architecture/03-security.md");

#[test]
fn documented_manifest_example_parses_and_grants_what_it_names() {
    let example = SECURITY
        .split_once("```jsonc\n")
        .and_then(|(_, rest)| rest.split_once("```"))
        .map(|(example, _)| example)
        .expect("03-security.md keeps its jsonc example");
    let manifest = parse_manifest(example).expect("the documented example is accepted");
    for (operation, literal) in [(capability::DIALOG, "dialog"), (capability::MENU, "menu")] {
        assert!(
            matches!(
                evaluate(&manifest, Principal::AppProcess, operation, literal),
                Decision::Allow(_)
            ),
            "{literal}"
        );
    }
    assert!(
        manifest
            .window_channel_grants("main")
            .window_key()
            .is_some()
    );
}

#[test]
fn undelivered_window_values_are_refused_not_ignored() {
    for windows in [
        r#"{"main":{"channels":["notes.*"]}}"#,
        r#"{"main":{"channels":["el:*"]}}"#,
        r#"{"main":{"web":{"csp":"default"}}}"#,
        r#"{"main":{"web":{"csp":"static-only"}}}"#,
    ] {
        let error = parse_manifest(&format!(r#"{{"windows":{windows}}}"#)).expect_err(windows);
        assert!(matches!(error, ManifestError::Parse { .. }), "{windows}");
        assert_eq!(error.code(), "KELD-GUARD005", "{windows}");
    }
}

#[test]
fn mixed_system_list_denial_names_the_entries_to_remove() {
    let manifest = parse_manifest(r#"{"app":{"system":["dialog","tray"]}}"#).expect("parses");
    let Decision::Deny(reason @ DenyReason::NotGranted { .. }) = evaluate(
        &manifest,
        Principal::AppProcess,
        capability::DIALOG,
        "dialog",
    ) else {
        panic!("a mixed list grants nothing");
    };
    assert!(
        reason
            .fix()
            .contains("nothing except \"dialog\" and \"menu\""),
        "{}",
        reason.fix()
    );
}
