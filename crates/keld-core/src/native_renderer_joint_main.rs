//! Opt-in process-main acceptance executable; production owns every actual facility.
#[cfg(all(
    keld_core_native_renderer_main,
    any(target_os = "macos", windows),
    debug_assertions
))]
pub mod app_session;

#[cfg(all(keld_core_native_renderer_main, windows, debug_assertions))]
pub use keld_core::SingleInstanceDeclaration;

#[cfg(all(keld_core_native_renderer_main, target_os = "macos", debug_assertions))]
mod macos_profile_identity;

// The owning source's Linux-only documentation points to this existing public primitive.
#[cfg(all(keld_core_native_renderer_main, target_os = "macos", debug_assertions))]
pub use keld_core::prepare_webview_process;

#[cfg(not(windows))]
const NATIVE_RENDERER_CASE: &str = "actual_renderer_native_held_same_document_recovers_g2";
#[cfg(windows)]
const NATIVE_RENDERER_CASE: &str = "actual_windows_core_original_route";
#[cfg(windows)]
const GH459_NATIVE_WRITER_CASE: &str = "windows_original_native_unit_finish_reaches_primary_writer";

fn requested_case(args: &[String]) -> &'static str {
    #[cfg(windows)]
    if args.iter().any(|arg| arg == GH459_NATIVE_WRITER_CASE) {
        return GH459_NATIVE_WRITER_CASE;
    }
    let _ = args;
    NATIVE_RENDERER_CASE
}

fn select_native_renderer_case(args: &[String]) -> Result<bool, &'static str> {
    let case = requested_case(args);
    if args.iter().any(|arg| arg == "--list") {
        println!("{NATIVE_RENDERER_CASE}: test");
        #[cfg(windows)]
        println!("{GH459_NATIVE_WRITER_CASE}: test");
        let terse = args.iter().any(|arg| arg == "--format=terse")
            || args.windows(2).any(|pair| pair == ["--format", "terse"]);
        if !terse {
            #[cfg(windows)]
            println!("\n2 tests, 0 benchmarks");
            #[cfg(not(windows))]
            println!("\n1 test, 0 benchmarks");
        }
        return Ok(false);
    }
    let exact = args.iter().any(|arg| arg == "--exact");
    let ignored = args.iter().any(|arg| arg == "--ignored");
    let selected = args.iter().enumerate().any(|(index, arg)| {
        arg == case
            && (index == 0
                || !matches!(
                    args[index - 1].as_str(),
                    "--skip" | "--format" | "--color" | "--test-threads"
                ))
    });
    if ignored && exact && !selected {
        return Err("physical joint execution requires the literal case selector");
    }
    let skip_matches = |pattern: &str| {
        if exact {
            pattern == case
        } else {
            case.contains(pattern)
        }
    };
    let skipped = args
        .windows(2)
        .any(|pair| pair[0] == "--skip" && skip_matches(pair[1].as_str()))
        || args
            .iter()
            .any(|arg| arg.strip_prefix("--skip=").is_some_and(skip_matches));
    if skipped || !selected || !ignored {
        println!(
            "{case} ... ignored, explicit physical joint lane\ntest result: ok. 0 passed; 0 failed; 1 ignored;"
        );
        return Ok(false);
    }
    if !exact
        || !args.iter().all(|arg| {
            matches!(
                arg.as_str(),
                "--exact" | "--ignored" | "--nocapture" | "--test-threads=1"
            ) || arg == case
        })
    {
        return Err(
            "physical joint execution requires the exact ignored selector and known arguments",
        );
    }
    Ok(true)
}

fn main() -> std::process::ExitCode {
    // Refuse non-Unicode argv with the shared KELD-CLI-051 decoder.
    let args = match keld_core::unicode_args(std::env::args_os()) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("{error}");
            return std::process::ExitCode::from(2);
        }
    };
    let case = requested_case(args.get(1..).unwrap_or_default());
    match select_native_renderer_case(args.get(1..).unwrap_or_default()) {
        Ok(false) => return std::process::ExitCode::SUCCESS,
        Ok(true) => {}
        Err(detail) => {
            eprintln!("KELD-TEST-MAIN: {detail}");
            return std::process::ExitCode::FAILURE;
        }
    }
    #[cfg(all(
        keld_core_native_renderer_main,
        any(target_os = "macos", windows),
        debug_assertions
    ))]
    {
        #[cfg(windows)]
        if case == GH459_NATIVE_WRITER_CASE {
            #[cfg(all(test, feature = "native-renderer-acceptance"))]
            {
                app_session::windows_unit_pinch_writer::run();
                return std::process::ExitCode::SUCCESS;
            }
            #[cfg(not(all(test, feature = "native-renderer-acceptance")))]
            {
                eprintln!(
                    "KELD-TEST-MAIN: GH459 native writer needs checked opt-in main and native-renderer-acceptance feature."
                );
                return std::process::ExitCode::FAILURE;
            }
        }
        let _ = case;
        app_session::native_renderer_main_thread_entry();
        return std::process::ExitCode::SUCCESS;
    }
    #[cfg(not(all(
        keld_core_native_renderer_main,
        any(target_os = "macos", windows),
        debug_assertions
    )))]
    {
        let _ = case;
        eprintln!(
            "KELD-TEST-MAIN: missing checked platform debug acceptance-target identity. Build exact opt-in process main with --cfg keld_core_native_renderer_main. The GH459 case also requires native-renderer-acceptance and a qualified Windows manifest."
        );
        std::process::ExitCode::FAILURE
    }
}
