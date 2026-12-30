//! A real local `.app`, built and signed by the shipping `keld build`.
use crate::support::TITLE;
use crate::support::product::ProductFixture;
use crate::support::recovery_cycle::RecoveryCycle;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// `keld build` works on its current directory, so it needs a process of its own.
#[test]
fn keld_build_helper_process() {
    if let Ok(options) = std::env::var("KELD_BUNDLE_HELPER") {
        let mut args = vec![String::from("--target=macos-arm64")];
        args.extend(options.split_whitespace().map(str::to_owned));
        if let Err(error) = keld_cli::build::run_build(&args) {
            panic!("{error}");
        }
    }
}

/// Runs the shipping `keld build` in `project`.
pub(crate) fn keld_build(project: &Path, options: &str) -> Output {
    Command::new(std::env::current_exe().expect("this test executable"))
        .args([
            "--exact",
            "installed_bundle::keld_build_helper_process",
            "--nocapture",
        ])
        .env("KELD_BUNDLE_HELPER", options)
        .current_dir(project)
        .output()
        .expect("run keld build")
}

/// The one application in the output folder of `project`.
pub(crate) fn built_app(project: &Path) -> PathBuf {
    fs::read_dir(project.join("output"))
        .expect("build output")
        .map(|entry| entry.expect("build output entry").path())
        .find(|path| path.extension().is_some_and(|kind| kind == "app"))
        .expect("one built bundle")
        // The Host compares its own path with the one macOS reports.
        .canonicalize()
        .expect("real bundle path")
}

pub(crate) fn sha256(file: &Path) -> String {
    let output = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .arg(file)
        .output()
        .expect("hash a build input");
    assert!(output.status.success(), "shasum failed: {output:?}");
    String::from_utf8_lossy(&output.stdout[..64]).into_owned()
}

/// Copies the Host and Bun under test into `project`; returns their pins for `keld.build.ts`.
pub(crate) fn executable_pins(project: &Path) -> String {
    let bun = Command::new("bun")
        .args(["-e", "process.stdout.write(process.execPath)"])
        .output()
        .expect("locate Bun");
    let bun = PathBuf::from(String::from_utf8(bun.stdout).expect("Bun path"));
    for (source, name) in [
        (Path::new(env!("CARGO_BIN_EXE_keld-host")), "host"),
        (bun.as_path(), "bun"),
    ] {
        fs::copy(source, project.join(name)).expect("copy a build input");
    }
    format!(
        "host:{{path:'host',sha256:'{}',version:'1'}},bun:{{path:'bun',sha256:'{}',version:'1'}}",
        sha256(&project.join("host")),
        sha256(&project.join("bun")),
    )
}

fn build_bundle(fixture: &ProductFixture, control: &str) -> PathBuf {
    let project = &fixture.project;
    // An installed application gets none of the caller's Keld variables.
    let entry = format!(
        "process.env.KELD_T1B_CONTROL = {};\n{}",
        serde_json::json!(fixture.root.path().join(format!("{control}.sock"))),
        fixture.entry_source
    );
    let config = format!(
        "export default {{name:'{TITLE}',id:'dev.keld.installed-bundle-test',version:'1.0.0',entry:'src/main.ts',renderer:'index.html'}} as const;"
    );
    let build = format!(
        "export default {{target:'macos-arm64',signing:'adhoc-local',bundleVersion:'1',minimumSystemVersion:'14.0',resources:['src'],{},outDir:'output'}} as const;",
        executable_pins(project),
    );
    for (name, text) in [
        ("src/main.ts", entry.as_str()),
        ("keld.config.ts", &config),
        ("keld.build.ts", &build),
        ("keld.permissions.jsonc", r#"{"profile":"legacy"}"#),
    ] {
        fs::write(project.join(name), text).expect("write a build input");
    }
    let packed = keld_build(project, "");
    assert!(packed.status.success(), "keld build failed: {packed:?}");
    built_app(project)
}

/// The first generation runs what its own admission has just checked. Every
/// later one checks the bundle again, however long after the first it starts.
#[test]
fn a_replacement_generation_refuses_a_bundle_changed_since_launch() {
    let fixture = ProductFixture::new("installed-bundle");
    let mut app = PathBuf::new();
    let mut cycle = RecoveryCycle::launch_host(&fixture, "installed", || {
        app = build_bundle(&fixture, "installed");
        Command::new(app.join("Contents/MacOS/keld-host"))
    });
    cycle.crash_and_recover();

    OpenOptions::new()
        .append(true)
        .open(app.join("Contents/Resources/app/src/main.ts"))
        .and_then(|mut entry| entry.write_all(b"// changed after launch\n"))
        .expect("change a sealed file");
    let current = cycle.current.as_mut().expect("second generation");
    current.writer.write_all(b"CRASH\n").expect("crash Bun");
    let output = cycle.wait_host();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(stderr.contains("KELD-CORE-036"), "{stderr}");
    assert!(
        matches!(cycle.listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock),
        "the changed bundle ran"
    );
    cycle.assert_current_group_gone();
}

/// The Python helpers that inspect signed bundles have tests of their own, which no
/// other gate runs. Each module is separate, so they run side by side.
#[test]
fn the_python_bundle_helpers_pass_their_own_tests() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let running = [
        "identity",
        "launch_facts",
        "original_graph_refusal",
        "security",
    ]
    .map(|name| {
        Command::new("/usr/bin/python3")
            .arg("-B")
            .arg(format!("macos_local_package_{name}_tests.py"))
            .current_dir(&fixtures)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run a Python helper's tests")
    });
    for child in running {
        let output = child.wait_with_output().expect("Python test result");
        assert!(output.status.success(), "{output:?}");
    }
}
