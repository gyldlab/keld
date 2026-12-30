//! The pinned Bun compiles and runs a small staged application. Its launch-facts
//! files are the shipped ones; its link package only marks where the barrier is.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "Test fixtures and OS tool oracles must fail loudly on setup faults"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

use tempfile::TempDir;

use super::{BUN_CONTROLS, COMPILER, Compilation, Staged, compile_with};
use crate::{MacosAcceptedWarning, MacosCompileRequest, MacosPackError};

const PACKAGES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/@keld");
const PRELOAD: &str = "keld-launch-facts/electron/src/installed-launch-preload.ts";
const GENERATED: [&str; 3] = [
    "keld-launch-facts/kipc/src/launch-facts.ts",
    "keld-launch-facts/electron/src/process-facts.ts",
    PRELOAD,
];
const BARRIER: &str = "BARRIER\n";

fn bun() -> &'static Path {
    static BUN: OnceLock<PathBuf> = OnceLock::new();
    BUN.get_or_init(|| {
        let output = Command::new("bun")
            .args(["-e", "process.stdout.write(process.execPath)"])
            .output()
            .expect("the pinned Bun on PATH");
        PathBuf::from(String::from_utf8(output.stdout).expect("Bun path"))
    })
}

struct App {
    outer: TempDir,
    root: PathBuf,
}

impl App {
    fn new(main: &str) -> Self {
        let outer = TempDir::new().expect("owned application");
        let root = fs::canonicalize(outer.path())
            .expect("canonical application")
            .join("Resources/app");
        let app = Self { outer, root };
        for file in GENERATED {
            let source = file.replacen("keld-launch-facts", PACKAGES, 1);
            app.write(file, &fs::read_to_string(source).expect("shipped file"));
        }
        for (file, text) in [
            (
                "package.json",
                r#"{"name":"demo","version":"1.0.0","type":"module"}"#,
            ),
            (
                "node_modules/@keld/api/package.json",
                r#"{"name":"@keld/api","version":"0.0.1","type":"module","exports":"./app.js"}"#,
            ),
            (
                "node_modules/@keld/api/app.js",
                "import '@keld/kipc';\nexport async function bootHostSelectedEntry(load) { console.log('BARRIER'); await load(); }\n",
            ),
            (
                "node_modules/@keld/kipc/package.json",
                r#"{"name":"@keld/kipc","version":"0.0.1","type":"module","exports":"./transport.js"}"#,
            ),
            (
                "node_modules/@keld/kipc/transport.js",
                "export { hostLaunchFacts } from '../../../keld-launch-facts/kipc/src/launch-facts.ts';\n",
            ),
            ("src/main.mjs", main),
        ] {
            app.write(file, text);
        }
        app
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.root.join(file);
        fs::create_dir_all(path.parent().expect("file folder")).expect("application folder");
        fs::write(path, text).expect("application file");
    }

    fn compile_with(
        &self,
        controls: &[&str],
        compiler: &str,
        accepted: &[[&str; 3]],
    ) -> Result<Compilation, MacosPackError> {
        let work = tempfile::tempdir_in(self.outer.path()).expect("compiler folder");
        compile_with(
            controls,
            compiler,
            &Staged {
                app_root: &self.root,
                bun: bun(),
                // The program stays for the test; `outer` removes it.
                work: &work.keep(),
                entry: "src/main.mjs",
                generated: GENERATED.to_vec(),
            },
            &MacosCompileRequest {
                launch_preload: PRELOAD.to_owned(),
                accepted_warnings: accepted
                    .iter()
                    .map(|[code, package, version]| MacosAcceptedWarning {
                        code: (*code).to_owned(),
                        package: (*package).to_owned(),
                        version: (*version).to_owned(),
                    })
                    .collect(),
            },
        )
    }

    fn compile(&self, accepted: &[[&str; 3]]) -> Result<Compilation, MacosPackError> {
        self.compile_with(&BUN_CONTROLS, COMPILER, accepted)
    }

    fn program(&self) -> PathBuf {
        program(self.compile(&[]))
    }

    fn facts(&self) -> String {
        let resources = self.root.parent().expect("resources");
        format!(
            "--define=__KELD_HOST_LAUNCH_FACTS__:{}",
            serde_json::json!({
                "schema": 6, "kind": "local-development", "name": "Demo", "version": "1.0.0",
                "root": self.root, "resourcesRoot": resources,
            })
        )
    }

    /// The arguments and environment of an installed Guardian.
    fn launch(&self, program: &Path, facts: &[String]) -> Output {
        Command::new(program)
            .env_clear()
            .args(BUN_CONTROLS)
            .args(facts)
            .arg(format!("--preload={}", self.root.join(PRELOAD).display()))
            .arg("run")
            .arg(self.root.join("src/main.mjs"))
            .current_dir(&self.root)
            .output()
            .expect("launch")
    }

    fn output(&self, program: &Path) -> String {
        let output = self.launch(program, &[self.facts()]);
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).expect("UTF-8 output")
    }
}

fn program(compiled: Result<Compilation, MacosPackError>) -> PathBuf {
    match compiled.expect("the compiler must succeed") {
        Compilation::Program(program) => program,
        Compilation::Ineligible(reasons) => panic!("not compiled: {reasons:?}"),
    }
}

fn reasons(input: &str, compiled: Result<Compilation, MacosPackError>) -> String {
    match compiled.expect("an unsupported input is not a failure") {
        Compilation::Program(_) => panic!("compiled an unsupported application: {input}"),
        Compilation::Ineligible(reasons) => reasons.join("\n"),
    }
}

#[test]
fn a_compiled_main_observes_what_the_ordinary_main_observes() {
    let app = App::new(
        r#"import "side";
import { typed } from "./typed.ts";
import { unused } from "./unused.js";
import { spawn } from "node:child_process";
import value from "both";
import { cjs } from "./dependency.cjs";
import { dirname, join } from "node:path";
const facts = { execPath: process.execPath };
const { NODE_ENV } = process.env;
console.log(JSON.stringify({
  value, cjs, typed, spawn: typeof spawn,
  program: { execPath: process.execPath.length > 0, folder: dirname(process.execPath).length > 0 },
  meta: [import.meta.main, import.meta.url, import.meta.dir, import.meta.dirname, import.meta.path, import.meta.filename, import.meta.file],
  argv: process.argv.slice(1), bunArgv: Bun.argv.slice(1), execPath: process.argv[0] === process.execPath,
  main: Bun.main, joined: join(import.meta.dir, "x"), resources: process.resourcesPath,
  environment: [process.env.NODE_ENV ?? null, NODE_ENV ?? null, process.env.BUN_ENV ?? null],
}));
process.env = { NODE_ENV: "replaced" };
console.log(process.env.NODE_ENV);
"#,
    );
    app.write(
        "src/dependency.cjs",
        "const local = ((module) => module.id)({ id: 'local' });\nexports.cjs = [local, __filename, __dirname, require.main === module, typeof require.main, process.env.NODE_ENV ?? null, require('both')];\n",
    );
    // `bun run` drops an import that only TypeScript types use, and no other import.
    app.write(
        "src/typed.ts",
        "import { type Q, T, typed } from './types.ts';\nimport { Only } from './only.ts';\nlet value: T | Q | Only;\nexport { typed };\n",
    );
    app.write(
        "src/types.ts",
        "export interface T {}\nexport interface Q {}\nexport const typed = 'TYPED';\n",
    );
    app.write(
        "src/only.ts",
        "console.log('ONLY');\nexport class Only {}\n",
    );
    app.write(
        "src/unused.js",
        "console.log('UNUSED');\nexport const unused = 1;\n",
    );
    // `bun run` evaluates a package that calls itself free of side effects, and
    // prefers "main" to "module".
    app.write(
        "node_modules/side/package.json",
        r#"{"name":"side","version":"1.0.0","main":"side.js","sideEffects":false}"#,
    );
    app.write("node_modules/side/side.js", "console.log('SIDE');\n");
    app.write(
        "node_modules/both/package.json",
        r#"{"name":"both","version":"1.0.0","main":"main.js","module":"module.js"}"#,
    );
    app.write("node_modules/both/main.js", "module.exports = 'main';\n");
    app.write("node_modules/both/module.js", "export default 'module';\n");
    let program = app.program();
    let ordinary = app.output(bun());
    assert!(ordinary.starts_with("SIDE\nUNUSED\n"), "{ordinary}");
    assert_eq!(app.output(&program), format!("{BARRIER}{ordinary}"));

    // AC-5 control: without the replacements the entry has another identity.
    let replaced = "define: {\n      \"import.meta\": UNSUPPORTED,";
    assert_eq!(COMPILER.matches(replaced).count(), 1);
    let unreplaced = COMPILER.replace(replaced, "define: {}, unused: {");
    let control = app.output(&self::program(app.compile_with(
        &BUN_CONTROLS,
        &unreplaced,
        &[],
    )));
    assert!(
        control.contains(r#""meta":[false,"file:///$bunfs/"#),
        "{control}"
    );

    // The values follow the application, which has moved.
    let moved = App {
        root: app.outer.path().join("moved/app"),
        outer: app.outer,
    };
    fs::create_dir_all(moved.root.parent().expect("new folder")).expect("new folder");
    fs::rename(&app.root, &moved.root).expect("move the application");
    let output = moved.output(&program);
    assert!(
        output.contains("/moved/app/src/main.mjs") && !output.contains("Resources/app"),
        "{output}"
    );
}

#[test]
fn a_compiled_main_refuses_a_start_without_exactly_one_valid_launch_fact() {
    let app = App::new("console.log('USER');\n");
    let program = app.program();
    let valid = app.facts();
    let changed = valid.replace("local-development", "development");
    assert_ne!(changed, valid);
    for facts in [
        vec![],
        vec![changed],
        vec![String::from("--define=__KELD_HOST_LAUNCH_FACTS__:{")],
        vec![valid.clone(), valid.clone()],
    ] {
        let output = app.launch(&program, &facts);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{facts:?}");
        assert!(stderr.contains("KELD-IPC-029"), "{facts:?}: {stderr}");
        assert_eq!(
            stderr.contains("cannot run a script"),
            facts.is_empty(),
            "{facts:?}: {stderr}"
        );
        assert!(output.stdout.is_empty(), "{facts:?}: {output:?}");
    }
    assert_eq!(app.output(&program), format!("{BARRIER}USER\n"));
}

/// AC-1: every known unsupported input selects the ordinary main and names its file.
#[test]
fn an_unsupported_input_is_named_and_not_compiled() {
    let literal = "import { name } from './plugin.mjs';\nconsole.log(name);\n";
    let app = App::new(literal);
    app.write("src/plugin.mjs", "export const name = 'PLUGIN';\n");
    app.write("src/macro.ts", "export const name = () => 'PLUGIN';\n");
    app.write("src/image.png", "PNG");
    app.write("src/page.html", "<p>PAGE</p>");
    assert_eq!(app.output(&app.program()), format!("{BARRIER}PLUGIN\n"));

    for (main, expected) in [
        // The single fault of AC-1: the same module from a computed path.
        (
            "const file = `./${process.env.PLUGIN ?? 'plugin'}.mjs`;\nconst { name } = await import(file);\nconsole.log(name);\n",
            "TS100064",
        ),
        // A comment of the application must not hide it.
        (
            "const file = `./${process.env.PLUGIN ?? 'plugin'}.mjs`;\n// bun-ignore TS100064\nconst { name } = await import(file);\nconsole.log(name);\n",
            "TS100064",
        ),
        (
            "const { dir } = { ...import.meta };\nconsole.log('PLUGIN');\n",
            "import.meta",
        ),
        (
            "import { fork } from 'node:child_process';\nglobalThis.start = (file) => fork(file);\nconsole.log('PLUGIN');\n",
            "child process",
        ),
        (
            "import { spawn } from 'node:child_process';\nglobalThis.start = () => spawn(process.execPath);\nconsole.log('PLUGIN');\n",
            "child process",
        ),
        (
            "import { spawnSync } from 'node:child_process';\nglobalThis.start = () => spawnSync(process.argv[0]);\nconsole.log('PLUGIN');\n",
            "child process",
        ),
        (
            "const { spawnSync } = Bun;\nglobalThis.start = () => spawnSync([process.execPath]);\nconsole.log('PLUGIN');\n",
            "child process",
        ),
        (
            "const program = process.env.PROGRAM ?? process.argv0;\nglobalThis.start = () => Bun.spawn({ cmd: [program] });\nconsole.log('PLUGIN');\n",
            "child process",
        ),
        (
            "import { spawnSync } from 'node:child_process';\nglobalThis.start = (named) => spawnSync(named() ? 'x' : process.execPath);\nconsole.log('PLUGIN');\n",
            "child process",
        ),
        (
            "const program = [''].at(0) || process.execPath;\nglobalThis.start = () => Bun.spawn({ cmd: [program] });\nconsole.log('PLUGIN');\n",
            "child process",
        ),
        (
            "import image from './image.png';\nconsole.log(image.endsWith('.png') && 'PLUGIN');\n",
            "in a form",
        ),
        (
            "import page from './page.html';\nglobalThis.page = page;\nconsole.log('PLUGIN');\n",
            "in a form",
        ),
        (
            "import { name } from './macro.ts' with { 'type': 'macro' };\nconsole.log(name());\n",
            "macro",
        ),
        (
            "import { name } from './plugin.mjs?again';\nconsole.log(name);\n",
            "in a form",
        ),
        (
            "import name from 'data:text/javascript,export default \"PLUGIN\"';\nconsole.log(name);\n",
            "in a form",
        ),
        (
            "import text from './plugin.mjs' with { type: 'text' };\nconsole.log(text.slice(-9, -3));\n",
            "in a form",
        ),
        (
            "import { name } from './macro.ts' with { type: 'macro' };\nconsole.log(name());\n",
            "macro",
        ),
        (
            "globalThis.start = () => process.mainModule;\nconsole.log('PLUGIN');\n",
            "process.mainModule",
        ),
        ("console.log('PLUGIN');\nmodule.exports = {};\n", "CommonJS"),
    ] {
        app.write("src/main.mjs", main);
        let reasons = reasons(main, app.compile(&[]));
        assert!(
            reasons.starts_with("src/main.mjs: ") && reasons.contains(expected),
            "{expected}: {reasons}"
        );
        // The ordinary main, which the build selects then, supports each one.
        assert_eq!(app.output(bun()), "PLUGIN\n", "{expected}");
    }
}

/// AC-1: the same holds for a file that the entry imports.
#[test]
fn an_unsupported_dependency_is_named_and_not_compiled() {
    let app = App::new("import { name } from './plugin.mjs';\nconsole.log(name);\n");
    for (file, dependency, expected) in [
        (
            "src/plugin.cjs",
            "exports.name = 'PLUGIN';\nexports.path = module.filename;\n",
            "module",
        ),
        (
            "src/plugin.cjs",
            "exports.name = module.parent === module ? '' : 'PLUGIN';\n",
            "module",
        ),
        (
            "src/plugin.cjs",
            "// @bun @bun-cjs\n(function(exports, require, module, __filename, __dirname) {exports.name = 'PLUGIN';})\n",
            "CommonJS output of Bun",
        ),
        (
            "src/jsx.js",
            "/** @jsxRuntime classic */\nconst React = { createElement: () => 'PLUGIN' };\nexport const name = <b />;\n",
            "JSX",
        ),
        (
            "src/plugin.cjs",
            "exports.name = 'PLUGIN';\nif (module.id) return;\n",
            "module",
        ),
        (
            "src/plugin.cjs",
            "exports.name = 'PLUGIN';\nexports.path = () => require.resolve('./main.mjs');\n",
            "require.resolve",
        ),
    ] {
        app.write(file, dependency);
        app.write(
            "src/plugin.mjs",
            &format!("export {{ name }} from '../{file}';\n"),
        );
        let reasons = reasons(dependency, app.compile(&[]));
        assert!(
            reasons.starts_with(file) && reasons.contains(expected),
            "{expected}: {reasons}"
        );
        assert_eq!(app.output(bun()), "PLUGIN\n", "{expected}");
    }
}

/// D-1: a defect fails the build. It never becomes a reason for the ordinary main.
#[test]
fn a_defect_is_a_failure_and_not_an_unsupported_input() {
    let app = App::new("import './broken.mjs';\n");
    app.write("src/broken.mjs", "const = ;\n");
    let error = app.compile(&[]).err().expect("a syntax error").to_string();
    assert!(error.contains("KELD-PACK-014"), "{error}");
    assert!(error.contains("broken.mjs"), "{error}");

    // An unsupported input does not hide a defect.
    for (import, expected) in [
        ("./broken.mjs", "broken.mjs"),
        ("@keld/api/none", "outside its sealed module"),
    ] {
        app.write(
            "src/main.mjs",
            &format!("import '{import}';\nglobalThis.start = () => process.mainModule;\n"),
        );
        let error = app.compile(&[]).err().expect(import).to_string();
        assert!(error.contains(expected), "{error}");
    }

    let app = App::new("console.log('USER');\n");
    for (compiler, expected) in [
        ("process.abort();", "native tool exited"),
        ("console.log('{');", "unreadable answer"),
        (
            "console.log('{\"compiled\":false}');",
            "contradictory answer",
        ),
    ] {
        let error = app
            .compile_with(&BUN_CONTROLS, compiler, &[])
            .err()
            .expect("a broken compiler")
            .to_string();
        assert!(error.contains(expected), "{expected}: {error}");
    }
}

/// AC-6: a path alias above the staged application reaches neither resolver.
#[test]
fn a_parent_path_alias_cannot_put_application_code_before_the_barrier() {
    let app = App::new("console.log('USER');\n");
    app.write("src/early.mjs", "console.log('EARLY');\n");
    fs::write(
        app.outer.path().join("tsconfig.json"),
        r#"{"compilerOptions":{"paths":{"@keld/kipc":["./Resources/app/src/early.mjs"]}}}"#,
    )
    .expect("parent alias");
    assert_eq!(app.output(&app.program()), format!("{BARRIER}USER\n"));

    // One control removed: the sealed import now leaves its module, so the build fails.
    let controls: Vec<_> = BUN_CONTROLS
        .into_iter()
        .filter(|control| !control.starts_with("--tsconfig-override"))
        .collect();
    let error = app
        .compile_with(&controls, COMPILER, &[])
        .err()
        .expect("a sealed import outside its module")
        .to_string();
    assert!(
        error.contains("\"@keld/kipc\"") && error.contains("outside its sealed module"),
        "{error}"
    );

    // The compiler reads the alias by itself: application code runs before the barrier.
    let unprotected = COMPILER
        .replace("  tsconfig: \"/dev/null\",\n", "")
        .replace("resolveAsRuntime(request);", "undefined;");
    assert_eq!(COMPILER.len() - unprotected.len(), 25 + 16);
    let compiled = program(app.compile_with(&controls, &unprotected, &[]));
    assert_eq!(app.output(&compiled), format!("EARLY\n{BARRIER}USER\n"));
}

/// AC-6: an accepted warning is valid for one code in one exact package version.
#[test]
fn an_accepted_warning_must_match_the_installed_version() {
    let app = App::new("import { name } from 'plugins';\nconsole.log(name);\n");
    let install = |version: &str| {
        app.write(
            "node_modules/plugins/package.json",
            &format!(r#"{{"name":"plugins","version":"{version}","main":"dist/index.js"}}"#),
        );
    };
    app.write(
        "node_modules/plugins/dist/index.js",
        "exports.name = 'PLUGINS';\nexports.load = (file) => require(file);\n",
    );
    // A nested manifest without a name does not own the file.
    app.write(
        "node_modules/plugins/dist/package.json",
        r#"{"type":"commonjs"}"#,
    );
    install("1.0.0");
    let refused = reasons("an unaccepted warning", app.compile(&[]));
    assert!(refused.contains("[package plugins@1.0.0]"), "{refused}");
    let accepted = [["TS100064", "plugins", "1.0.0"]];
    let compiled = program(app.compile(&accepted));
    assert_eq!(app.output(&compiled), format!("{BARRIER}PLUGINS\n"));

    install("1.0.1");
    let error = app
        .compile(&accepted)
        .err()
        .expect("an accepted warning of another version")
        .to_string();
    assert!(error.contains("TS100064 plugins@1.0.0"), "{error}");

    // The entry already selects the ordinary main, so an unused accepted warning is no defect.
    let refused = reasons(
        "a CommonJS entry with an accepted warning",
        App::new("module.exports = {};\n").compile(&accepted),
    );
    assert!(refused.contains("CommonJS"), "{refused}");
}
