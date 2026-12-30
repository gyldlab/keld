//! Compiles a staged main process with the pinned Bun (GH-1704 D-1).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::capture::write_new;
use super::tool_output::{command, run};
use super::{MacosAcceptedWarning, MacosCompileRequest, MacosPackError};

const PHASE: &str = "main compilation";
const COMPILER: &str = include_str!("compile_main.mjs");
/// The start of an installed main has the same four controls: no configuration
/// file, path alias, environment file or package download reaches the compiler.
const BUN_CONTROLS: [&str; 4] = [
    "--config=/dev/null",
    "--tsconfig-override=/dev/null",
    "--no-env-file",
    "--no-install",
];

/// The staged inputs of one compilation.
pub(super) struct Staged<'a> {
    /// The application root as it will be installed. The compiler only reads it.
    pub(super) app_root: &'a Path,
    /// The copied Bun, already compared with its input pin.
    pub(super) bun: &'a Path,
    /// An owned folder outside the bundle for the compiler's own files.
    pub(super) work: &'a Path,
    /// Entry below `app_root`.
    pub(super) entry: &'a str,
    /// Paths of the generated Keld files below `app_root`.
    pub(super) generated: Vec<&'a str>,
}

pub(super) enum Compilation {
    /// The program, not yet in the bundle.
    Program(PathBuf),
    /// Each unsupported input, with its file.
    Ineligible(Vec<String>),
}

#[derive(Serialize)]
struct Request<'a> {
    entry: &'a str,
    generated: &'a [&'a str],
    preload: &'a str,
    accepted: &'a [MacosAcceptedWarning],
    out: &'a Path,
}

#[derive(Deserialize)]
struct Answer {
    compiled: bool,
    #[serde(default)]
    reasons: Vec<String>,
}

/// # Errors
/// Refuses a defect of an input, a sealed Keld import that leaves its module, an
/// accepted warning that matches nothing, and every failure of the compiler.
pub(super) fn compile_main(
    staged: &Staged<'_>,
    request: &MacosCompileRequest,
) -> Result<Compilation, MacosPackError> {
    compile_with(&BUN_CONTROLS, COMPILER, staged, request)
}

/// Tests replace one control here to show what it prevents.
fn compile_with(
    controls: &[&str],
    compiler: &str,
    staged: &Staged<'_>,
    request: &MacosCompileRequest,
) -> Result<Compilation, MacosPackError> {
    let script = staged.work.join("compile-main.mjs");
    let out = staged.work.join("compiled-main");
    write_new(&script, compiler.as_bytes())?;
    let bun = staged
        .bun
        .to_str()
        .ok_or_else(|| MacosPackError::new(PHASE, "the staging path is not UTF-8"))?;
    let input = serde_json::to_string(&Request {
        entry: staged.entry,
        generated: &staged.generated,
        preload: &request.launch_preload,
        accepted: &request.accepted_warnings,
        out: &out,
    })
    .map_err(|error| MacosPackError::new(PHASE, error))?;
    let output = run(
        command(bun)
            .env("BUN_RUNTIME_TRANSPILER_CACHE_PATH", "0")
            .current_dir(staged.app_root)
            .args(controls)
            .arg("run")
            .arg(&script)
            .arg(input),
        PHASE,
    )?;
    let answer: Answer = serde_json::from_str(&output.stdout)
        .map_err(|error| MacosPackError::new(PHASE, format!("unreadable answer: {error}")))?;
    match (answer.compiled, answer.reasons.is_empty()) {
        (true, true) => Ok(Compilation::Program(out)),
        (false, false) => Ok(Compilation::Ineligible(answer.reasons)),
        _ => Err(MacosPackError::new(PHASE, "contradictory answer")),
    }
}

#[cfg(all(test, target_arch = "aarch64"))]
#[path = "compile_tests.rs"]
mod tests;
