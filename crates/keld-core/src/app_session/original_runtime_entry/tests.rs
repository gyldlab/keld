//! The shared renderer changes only the graph-selected filesystem literal.
use super::*;

#[test]
fn installed_original_literal_entry_is_deterministic_and_rejects_url_authority() {
    assert_eq!(
        ORIGINAL_RUNTIME_ENTRY_PATH,
        "keld-installed-runtime-entry.mjs"
    );
    let (prefix, suffix) = BOOT_ENTRY_TEMPLATE
        .split_once(BOOT_ENTRY_MARKER)
        .expect("one compiled original-entry literal slot");
    assert!(
        !suffix.contains(BOOT_ENTRY_MARKER),
        "no second selector slot"
    );
    for relative in [
        "main.js",
        "src/main.ts",
        "src/deep/main.mjs",
        "src/main.cjs",
        "src/with space.mjs",
        "src/with\"quote.mjs",
        "src/entry#fragment.mjs",
        "src/%2e%2e/not-traversal.mjs",
        "src/entry\nline.mjs",
        "src/über.mjs",
    ] {
        let bytes =
            original_entry_bootstrap_source(relative).expect("graph-approved main can be rendered");
        let literal = serde_json::to_string(relative).expect("string literal is encodable");
        let expected = [prefix.as_bytes(), literal.as_bytes(), suffix.as_bytes()].concat();
        assert_eq!(
            bytes, expected,
            "only the graph-selected filesystem literal may change"
        );
        assert_eq!(
            bytes,
            original_entry_bootstrap_source(relative)
                .expect("render cannot depend on mutable state"),
            "producer and installed reader need identical bytes"
        );
    }
    for invalid in [
        "",
        "/absolute.js",
        ".",
        "src/../other.mjs",
        "src/./entry.js",
        "src\\entry.js",
        "src//entry.js",
        "src/entry:stream.mjs",
        "src/entry?query.mjs",
        "src/folder?name/entry.mjs",
        "src/entry\0.js",
    ] {
        assert!(
            original_entry_bootstrap_source(invalid).is_err(),
            "the shared graph path contract must refuse: {invalid:?}"
        );
    }
    assert!(
        original_entry_bootstrap_source(&"a".repeat(4097)).is_err(),
        "graph path length budget must be preserved"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn historical_macos_aliases_preserve_the_same_owner_bytes() {
    use super::super::launch_facts;
    assert_eq!(
        launch_facts::MACOS_LOCAL_RUNTIME_ENTRY_PATH,
        ORIGINAL_RUNTIME_ENTRY_PATH
    );
    for relative in ["main.js", "src/main.ts"] {
        assert_eq!(
            launch_facts::macos_local_original_entry_bootstrap_source(relative).expect("renders"),
            original_entry_bootstrap_source(relative).expect("renders")
        );
    }
    let sources = launch_facts::macos_local_launch_bootstrap_sources();
    assert_eq!(sources.len(), 4);
    assert_eq!(
        sources[3],
        (ORIGINAL_RUNTIME_ENTRY_PATH, BOOT_ENTRY_TEMPLATE.as_bytes())
    );
}
