//! GH-1704 T-1: the build selects the main process, and the shipping Host and
//! Guardian admit exactly the executable that this build sealed.
use crate::installed_bundle::{executable_pins, sha256};
use crate::support::EVENT_DEADLINE;
use crate::support::control::{accept_before, wait_child_output};
use crate::support::dev_cycle::ShippingLaunchCleanup;
use crate::support::process::{await_process_gone, kill_pid, parent_process};
use keld_cli::build::{MainMode, build_macos_main};
use std::fs;
use std::io::{BufRead as _, BufReader, ErrorKind, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../keld-cli/tests/fixtures/gh1404-minimal-app"
);
/// Installs the packed SDK, then prints its three provider pins.
const INSTALL_SDK: &str = r#"
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync } from "node:fs";
const [packer, project] = process.argv.slice(1);
const run = (...command) => {
  if (Bun.spawnSync(command, { stdout: "ignore", stderr: "inherit" }).exitCode !== 0) process.exit(1);
};
run(process.execPath, packer, `${project}/sdk`, "--electron");
const sha256 = () => createHash("sha256");
const pins = ["electron", "@keld/api", "@keld/kipc"].map((name) => {
  const folder = `${project}/node_modules/${name}`;
  const short = name.replace("@keld/", "");
  mkdirSync(folder, { recursive: true });
  run("/usr/bin/tar", "-xzf", `${project}/sdk/keld-${short}-0.0.1.tgz`, "--strip-components=1", "-C", folder);
  const tree = sha256();
  for (const file of [...new Bun.Glob("**/*").scanSync({ cwd: folder, dot: true })].sort()) {
    const bytes = readFileSync(`${folder}/${file}`);
    tree.update(`${file}\0${bytes.length}\0`).update(sha256().update(bytes).digest()).update("\0");
  }
  return `${short}:'${tree.digest("hex")}'`;
});
process.stdout.write(pins.join());
"#;

/// The shared minimal application with a main that reports its imported module.
/// It opens no window and stays alive until the test answers.
struct Project {
    root: tempfile::TempDir,
    listener: UnixListener,
}

struct Built {
    app: PathBuf,
    /// The `main` record of the build receipt.
    main: serde_json::Value,
}

impl Built {
    fn launch(&self) -> ShippingLaunchCleanup {
        let host = Command::new(self.app.join("Contents/MacOS/keld-host"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("launch the installed Host");
        ShippingLaunchCleanup::new(host)
    }

    fn program(&self) -> PathBuf {
        self.app.join("Contents/Helpers/bun")
    }
}

impl Project {
    fn new(plugin: &str) -> Self {
        let root = tempfile::tempdir().expect("project");
        let listener = UnixListener::bind(root.path().join("s")).expect("sentinel listener");
        listener
            .set_nonblocking(true)
            .expect("nonblocking sentinel");
        let project = Self { root, listener };
        let path = project.path();
        fs::create_dir_all(path.join("web/pages")).expect("page folder");
        fs::create_dir(path.join("src")).expect("source folder");
        for file in [
            "package.json",
            "package-lock.json",
            "keld.config.ts",
            "keld.permissions.jsonc",
            "src/preload.mjs",
            "web/pages/index.html",
        ] {
            fs::copy(Path::new(FIXTURE).join(file), path.join(file)).expect("copy the fixture");
        }
        fs::write(
            path.join("src/plugin.mjs"),
            format!("export const name = '{plugin}';\n"),
        )
        .expect("plugin");
        let installed = Command::new("bun")
            .args(["-e", INSTALL_SDK])
            .arg(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../packages/@keld/kipc/scripts/package-artifacts.ts"),
            )
            .arg(&path)
            .output()
            .expect("install the packed SDK");
        assert!(installed.status.success(), "{installed:?}");
        let pin = |file: &str| sha256(&path.join(file));
        let build = format!(
            "export default {{target:'macos-arm64',signing:'adhoc-local',bundleVersion:'1',minimumSystemVersion:'14.0',resources:['src','web','package.json','package-lock.json','node_modules'],{},graphSource:{{packageSha256:'{}',lockSha256:'{}',providerTrees:{{{}}},preload:{{path:'src/preload.mjs',sha256:'{}'}}}},outDir:'output'}} as const;",
            executable_pins(&path),
            pin("package.json"),
            pin("package-lock.json"),
            String::from_utf8(installed.stdout).expect("provider pins"),
            pin("src/preload.mjs"),
        );
        fs::write(path.join("keld.build.ts"), build).expect("build input");
        project
    }

    fn path(&self) -> PathBuf {
        self.root.path().canonicalize().expect("real project path")
    }

    /// Builds the application that loads its plugin with `import`.
    fn build(&self, import: &str, mode: MainMode) -> Built {
        let path = self.path();
        let main = format!(
            "import {{ connect }} from 'node:net';\nimport {{ app }} from 'electron';\n{import}\nconst test = connect({});\ntest.write(`${{name}} ${{process.pid}}\\n`);\nawait app.whenReady();\ntest.on('data', () => app.quit());\n",
            serde_json::json!(path.join("s"))
        );
        fs::write(path.join("src/main.mjs"), main).expect("main");
        if path.join("output").exists() {
            fs::remove_dir_all(path.join("output")).expect("remove the previous package");
        }
        let built = build_macos_main(path, mode).expect("build the package");
        let receipt = fs::read(&built.receipt).expect("receipt");
        let receipt: serde_json::Value = serde_json::from_slice(&receipt).expect("receipt JSON");
        Built {
            app: built.app.canonicalize().expect("real bundle path"),
            main: receipt["main"].clone(),
        }
    }

    /// The report of the running application, and its process.
    fn report(&self, launch: &mut ShippingLaunchCleanup) -> (String, u32, UnixStream) {
        let stream = accept_before(&self.listener, Instant::now() + EVENT_DEADLINE);
        stream
            .set_read_timeout(Some(EVENT_DEADLINE))
            .expect("report deadline");
        let mut line = String::new();
        BufReader::new(&stream)
            .read_line(&mut line)
            .expect("application report");
        let (name, pid) = line.trim().split_once(' ').expect("name and process");
        let pid = pid.parse().expect("process number");
        launch.bun_group = Some(pid);
        (name.to_owned(), pid, stream)
    }

    /// Launches, reads the one report and quits.
    fn run(&self, built: &Built) -> String {
        let mut launch = built.launch();
        let (name, _, mut stream) = self.report(&mut launch);
        stream.write_all(b"quit").expect("quit the application");
        let output = wait_child_output(launch.release(), EVENT_DEADLINE);
        assert!(output.status.success(), "{output:?}");
        self.assert_no_report();
        name
    }

    fn assert_no_report(&self) {
        assert!(
            matches!(self.listener.accept(), Err(error) if error.kind() == ErrorKind::WouldBlock),
            "application code ran"
        );
    }

    /// The Host must stop for the identity of the executable, before application code.
    fn assert_refused(&self, launch: ShippingLaunchCleanup) {
        let output = wait_child_output(launch.release(), EVENT_DEADLINE);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{stderr}");
        assert!(
            stderr.contains("KELD-CORE-036") && stderr.contains("bunTreeSha256"),
            "{stderr}"
        );
        self.assert_no_report();
    }
}

const LITERAL: &str = "import { name } from './plugin.mjs';";
const COMPILED: MainMode = MainMode::Compiled { trim: false };

/// AC-1. The single fault is the computed import; the plugin runs in both packages.
#[test]
fn an_import_that_cannot_be_compiled_keeps_the_ordinary_package_and_says_why() {
    let project = Project::new("plugin");
    let compiled = project.build(LITERAL, MainMode::Compiled { trim: true });
    assert_eq!(
        compiled.main,
        serde_json::json!({
            "mode": "compiled",
            "acceptedWarnings": [],
            "untrimmedReason": "no trimmed main is qualified yet (GH-1704 D-3)",
        })
    );
    assert_ne!(
        sha256(&compiled.program()),
        sha256(&project.path().join("bun"))
    );
    assert_eq!(project.run(&compiled), "plugin");

    let ordinary = project.build(
        "const file = `./${process.env.PLUGIN ?? 'plugin'}.mjs`;\nconst { name } = await import(file);",
        COMPILED,
    );
    assert_eq!(ordinary.main["mode"], "ordinary", "{}", ordinary.main);
    let reasons = ordinary.main["reasons"].as_array().expect("reasons");
    let reason = reasons[0].as_str().expect("reason");
    assert!(
        reasons.len() == 1 && reason.starts_with("src/main.mjs: TS100064"),
        "{reasons:?}"
    );
    assert_eq!(
        sha256(&ordinary.program()),
        sha256(&project.path().join("bun"))
    );
    assert_eq!(project.run(&ordinary), "plugin");
}

/// AC-2. The single fault is the exchange of two valid compiled programs.
#[test]
fn only_the_sealed_compiled_program_starts_or_restarts() {
    let [first, second] = ["first", "second"].map(Project::new);
    let [one, two] = [&first, &second].map(|project| project.build(LITERAL, COMPILED));
    assert_eq!(second.run(&two), "second");
    let sealed = first.path().join("sealed");
    fs::copy(one.program(), &sealed).expect("keep the sealed program");

    // Guardian: a killed generation comes back only with the sealed program.
    let mut launch = one.launch();
    let (name, killed, _stream) = first.report(&mut launch);
    assert_eq!(name, "first");
    let guardian = parent_process(killed);
    kill_pid(killed);
    let (name, restarted, _stream) = first.report(&mut launch);
    assert_eq!((&*name, parent_process(restarted)), ("first", guardian));
    assert_ne!(restarted, killed);
    replace(&two.program(), &one);
    kill_pid(restarted);
    first.assert_refused(launch);
    await_process_gone(guardian);

    // Host: a new launch of the exchanged package, which has a valid signature.
    sign(&one);
    first.assert_refused(one.launch());
    // Only the exchange was wrong.
    replace(&sealed, &one);
    sign(&one);
    assert_eq!(first.run(&one), "first");
}

/// Puts `program` in the place of the packaged one; the metadata stays.
fn replace(program: &Path, package: &Built) {
    let staged = package.app.with_extension("program");
    fs::copy(program, &staged).expect("copy the other program");
    fs::rename(&staged, package.program()).expect("exchange the program");
}

/// Signs the package again, so that only its metadata can refuse the program.
fn sign(package: &Built) {
    for arguments in [
        &["--force", "--timestamp=none", "--sign", "-"][..],
        &["--verify", "--deep", "--strict"],
    ] {
        let output = Command::new("/usr/bin/codesign")
            .args(arguments)
            .arg(&package.app)
            .output()
            .expect("codesign");
        assert!(output.status.success(), "{output:?}");
    }
}
