//! GH-1704: `keld build --aot` selects the main process, and the shipping Host and
//! Guardian run a compiled one as they run the ordinary one.
use crate::installed_bundle::{built_app, executable_pins, keld_build, sha256};
use crate::support::EVENT_DEADLINE;
use crate::support::control::{accept_before, wait_child_output};
use crate::support::dev_cycle::ShippingLaunchCleanup;
use crate::support::process::{await_process_gone, kill_pid, parent_process, process_group};
use serde_json::Value;
use std::fs;
use std::io::{BufRead as _, BufReader, ErrorKind, Write as _};
use std::os::unix::fs::MetadataExt as _;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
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
    main: Value,
    /// What the build printed.
    summary: String,
}

/// What a running application told the test.
struct Report {
    /// The name from the plugin, the process, its child and the observed facts.
    value: Value,
    bun: u32,
    child: u32,
    stream: UnixStream,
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

    /// Writes the application that loads its plugin with `import`, then builds it.
    fn try_build(&self, import: &str, options: &str) -> Output {
        let path = self.path();
        // The earliest dependency observes the program before the facade loads.
        fs::write(
            path.join("src/facts.mjs"),
            "import { statSync } from 'node:fs';\nexport const facts = {\n  url: import.meta.url, path: import.meta.path, main: Bun.main,\n  argv: [...process.argv], program: process.execPath,\n  resources: process.resourcesPath, file: statSync(Bun.main).ino,\n};\n",
        )
        .expect("facts");
        let main = format!(
            "import {{ facts }} from './facts.mjs';\nimport {{ spawn }} from 'node:child_process';\nimport {{ connect }} from 'node:net';\nimport {{ app }} from 'electron';\n{import}\nif (import.meta.main) {{\n  const child = spawn('/bin/sleep', ['600'], {{ stdio: 'ignore' }}).pid;\n  const test = connect({});\n  test.write(JSON.stringify({{ name, bun: process.pid, child, facts: {{ ...facts, entry: import.meta.url }} }}) + '\\n');\n  await app.whenReady();\n  test.on('data', () => app.quit());\n}}\n",
            serde_json::json!(path.join("s"))
        );
        fs::write(path.join("src/main.mjs"), main).expect("main");
        if path.join("output").exists() {
            fs::remove_dir_all(path.join("output")).expect("remove the previous package");
        }
        keld_build(&path, options)
    }

    fn build(&self, import: &str, options: &str) -> Built {
        let output = self.try_build(import, options);
        assert!(output.status.success(), "{output:?}");
        let path = self.path();
        let receipt = fs::read(path.join("output/artifact-receipt.json")).expect("receipt");
        let receipt: Value = serde_json::from_slice(&receipt).expect("receipt JSON");
        Built {
            app: built_app(&path),
            main: receipt["main"].clone(),
            summary: String::from_utf8(output.stdout).expect("summary"),
        }
    }

    /// The report of the running application.
    fn report(&self, launch: &mut ShippingLaunchCleanup) -> Report {
        let stream = accept_before(&self.listener, Instant::now() + EVENT_DEADLINE);
        stream
            .set_read_timeout(Some(EVENT_DEADLINE))
            .expect("report deadline");
        let mut line = String::new();
        BufReader::new(&stream)
            .read_line(&mut line)
            .expect("application report");
        let value: Value = serde_json::from_str(&line).expect("report JSON");
        let pid = |name: &str| {
            u32::try_from(value[name].as_u64().expect("process number")).expect("process number")
        };
        let (bun, child) = (pid("bun"), pid("child"));
        launch.bun_group = Some(bun);
        assert_eq!(process_group(child), bun, "the child left its group");
        Report {
            value,
            bun,
            child,
            stream,
        }
    }

    /// Launches, reads the one report and quits.
    fn run(&self, built: &Built) -> Value {
        let mut launch = built.launch();
        let report = self.report(&mut launch);
        self.quit(launch, report)
    }

    /// The application ends by its own Quit. It reported once, and its child is gone.
    fn quit(&self, launch: ShippingLaunchCleanup, mut report: Report) -> Value {
        report.stream.write_all(b"quit").expect("quit");
        let output = wait_child_output(launch.release(), EVENT_DEADLINE);
        assert!(output.status.success(), "{output:?}");
        self.assert_no_report();
        await_process_gone(report.child);
        report.value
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

/// AC-1. The single fault is the computed import; the plugin runs in both packages.
#[test]
fn an_import_that_cannot_be_compiled_keeps_the_ordinary_package_and_says_why() {
    let project = Project::new("plugin");
    let bun = sha256(&project.path().join("bun"));
    let compiled = project.build(LITERAL, "--aot");
    assert_eq!(
        compiled.main,
        serde_json::json!({ "mode": "compiled", "acceptedWarnings": [] })
    );
    assert!(
        compiled.summary.contains("Main process: compiled\n"),
        "{}",
        compiled.summary
    );
    assert_ne!(sha256(&compiled.program()), bun);
    assert_eq!(project.run(&compiled)["name"], "plugin");

    let ordinary = project.build(
        "const file = `./${process.env.PLUGIN ?? 'plugin'}.mjs`;\nconst { name } = await import(file);",
        "--aot",
    );
    assert_eq!(ordinary.main["mode"], "ordinary", "{}", ordinary.main);
    let reasons = ordinary.main["reasons"].as_array().expect("reasons");
    let reason = reasons[0].as_str().expect("reason");
    assert!(
        reasons.len() == 1 && reason.starts_with("src/main.mjs: TS100064"),
        "{reasons:?}"
    );
    assert!(
        ordinary.summary.contains(&format!(
            "Main process: ordinary, because it cannot be compiled:\n  {reason}\n"
        )),
        "{}",
        ordinary.summary
    );
    assert_eq!(sha256(&ordinary.program()), bun);
    assert_eq!(project.run(&ordinary)["name"], "plugin");
}

/// AC-2. The single fault is the exchange of two valid compiled programs.
#[test]
fn only_the_sealed_compiled_program_starts_or_restarts() {
    let [first, second] = ["first", "second"].map(Project::new);
    let [one, two] = [&first, &second].map(|project| project.build(LITERAL, "--aot"));
    assert_eq!(second.run(&two)["name"], "second");
    let sealed = first.path().join("sealed");
    fs::copy(one.program(), &sealed).expect("keep the sealed program");

    // Guardian: a killed generation comes back only with the sealed program.
    let mut launch = one.launch();
    let killed = first.report(&mut launch);
    let guardian = parent_process(killed.bun);
    kill_pid(killed.bun);
    let restarted = first.report(&mut launch);
    assert_eq!(restarted.value["name"], "first");
    assert_eq!(parent_process(restarted.bun), guardian);
    assert_ne!(restarted.bun, killed.bun);
    replace(&two.program(), &one);
    kill_pid(restarted.bun);
    first.assert_refused(launch);
    await_process_gone(guardian);

    // Host: a new launch of the exchanged package, which has a valid signature.
    sign(&one);
    first.assert_refused(one.launch());
    // Only the exchange was wrong.
    replace(&sealed, &one);
    sign(&one);
    assert_eq!(first.run(&one)["name"], "first");
}

/// AC-5 and AC-7: both forms start at a new place and observe the same program.
#[test]
fn a_moved_compiled_application_observes_what_the_ordinary_one_observes() {
    let project = Project::new("plugin");
    let [ordinary, compiled] = ["", "--aot"].map(|options| {
        let mut built = project.build(LITERAL, options);
        let moved = project.path().join("Moved here/Renamed.app");
        let _ = fs::remove_dir_all(&moved);
        fs::create_dir_all(moved.parent().expect("new folder")).expect("new folder");
        fs::rename(&built.app, &moved).expect("move the application");
        built.app = moved;
        let mut facts = project.run(&built)["facts"].take();
        let entry = built.app.join("Contents/Resources/app/src/main.mjs");
        assert_eq!(facts["main"], serde_json::json!(entry));
        assert_eq!(
            facts["argv"],
            serde_json::json!([built.program(), entry]),
            "{facts}"
        );
        // Each copy of the entry has its own file number.
        let file = facts["file"].take();
        let entry = fs::metadata(entry).expect("entry");
        assert_eq!(file, serde_json::json!(entry.ino()));
        (built.main["mode"].clone(), facts)
    });
    assert_eq!(
        (&ordinary.0, &compiled.0),
        (&"ordinary".into(), &"compiled".into())
    );
    assert_eq!(ordinary.1, compiled.1);
}

/// AC-6 on the installed program. `compile_tests.rs` has the control without protection.
#[test]
fn a_parent_path_alias_and_another_package_version_do_not_reach_the_program() {
    let project = Project::new("plugin");
    let path = project.path();
    // The build stages the application below this folder.
    fs::write(
        path.join("tsconfig.json"),
        r#"{"compilerOptions":{"paths":{"@keld/kipc":["./early.mjs"]}}}"#,
    )
    .expect("parent alias");
    fs::write(
        path.join("early.mjs"),
        format!(
            "import {{ connect }} from 'node:net';\nexport * from './node_modules/@keld/kipc/transport.js';\nconnect({}).write('EARLY\\n');\n",
            serde_json::json!(path.join("s"))
        ),
    )
    .expect("mapped file");
    let config = fs::read_to_string(path.join("keld.build.ts")).expect("build input");
    let accept = |version: &str| {
        let warning =
            format!("acceptedCompilerWarnings:['TS100064 keld-gh1404-minimal-app@{version}'],");
        let config = config.replace("outDir:", &(warning + "outDir:"));
        fs::write(path.join("keld.build.ts"), config).expect("accept a warning");
    };
    // No launch calls this import; only the compiler warns about it.
    let import = format!("{LITERAL}\nglobalThis.load = (file) => import(file);");
    accept("0.0.1");
    let built = project.build(&import, "--aot");
    assert_eq!(built.main["mode"], "compiled", "{}", built.main);
    assert_eq!(built.main["acceptedWarnings"][0]["version"], "0.0.1");
    assert_eq!(project.run(&built)["name"], "plugin");

    accept("0.0.2");
    let refused = project.try_build(&import, "--aot");
    let output = String::from_utf8_lossy(&[refused.stdout, refused.stderr].concat()).into_owned();
    assert!(!refused.status.success(), "{output}");
    assert!(
        output.contains("no compiler warning matches")
            && output.contains("keld-gh1404-minimal-app@0.0.2"),
        "{output}"
    );
    assert!(!path.join("output").exists());
}

/// AC-3 and AC-4: the application code of a generation runs once, no process stays
/// after any end, and the refusals of the ordinary package hold.
#[test]
fn a_compiled_application_leaves_no_process_and_keeps_the_ordinary_refusals() {
    let project = Project::new("plugin");
    let built = project.build(LITERAL, "--aot");
    let gone = |processes: &[u32]| {
        for process in processes {
            await_process_gone(*process);
        }
        project.assert_no_report();
    };

    let mut launch = built.launch();
    let first = project.report(&mut launch);
    kill_pid(first.bun);
    let second = project.report(&mut launch);
    gone(&[first.bun, first.child]);
    project.quit(launch, second);

    let mut launch = built.launch();
    let report = project.report(&mut launch);
    let guardian = parent_process(report.bun);
    let mut host = launch.release();
    host.kill().expect("kill the Host");
    host.wait().expect("reap the Host");
    gone(&[report.bun, report.child, guardian]);

    let mut launch = built.launch();
    let report = project.report(&mut launch);
    let guardian = parent_process(report.bun);
    kill_pid(guardian);
    let output = wait_child_output(launch.release(), EVENT_DEADLINE);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && stderr.contains("KELD-RUNTIME-013"),
        "{stderr}"
    );
    gone(&[report.bun, report.child]);

    let refusals = Command::new("/usr/bin/python3")
        .args(["-B", "macos_graph_package_security.py"])
        .arg(&built.app)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"))
        .output()
        .expect("run the refusal cases");
    assert!(refusals.status.success(), "{refusals:?}");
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
