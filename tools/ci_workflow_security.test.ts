import { expect, test } from "bun:test";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, dirname, join } from "node:path";
import { aptStepTimeoutMinutes, cargoDenyArchiveSha256, cargoDenyChecks, cargoDenyInstallStep, cargoDenyVersion, webkitgtkAptJobs, webkitgtkDebCachePath, checkPullRequestTargetWorkflow, checkWindowsMediaOracle, checkWindowsJustExtractor, checkWindowsJustControls, checkWorkflowSecurity, checkRustToolchainPins, codeqlLanguages, codeqlRoute } from "./ci_workflow_security";

type Step = Record<string, unknown>;
type FixtureJob = {
  steps: Step[];
  env?: Record<string, unknown>;
  permissions?: Record<string, unknown>;
  strategy?: { matrix: Record<string, unknown> };
  needs?: unknown;
  if?: unknown;
  "timeout-minutes"?: unknown;
};
type Fixture = { jobs: Record<string, FixtureJob>; env?: Record<string, unknown> };
const source = readFileSync(join(import.meta.dir, "../.github/workflows/ci.yml"), "utf8");
const windowsMediaOracle = readFileSync(join(import.meta.dir, "../crates/keld-wv/tests/windows_media_guard.ps1"));
const selectedRustToolchain = readFileSync(join(import.meta.dir, "../rust-toolchain.toml"), "utf8");
const checkout = "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1";
const requiredRustInstallerJobs = [
  "changes", "fmt", "check", "doctest", "linux-gui-smoke",
  "msrv", "deny", "hygiene", "mermaid", "codeql-rust",
];

function fixture(): Fixture {
  checkWorkflowSecurity(source);
  return Bun.YAML.parse(source) as Fixture;
}

function step(f: Fixture, job: string, name: string): Step {
  const found = f.jobs[job]!.steps.find(candidate => candidate.name === name);
  if (!found) throw new Error(`missing fixture step: ${name}`);
  return found;
}

function check(f: Fixture): void { checkWorkflowSecurity(Bun.YAML.stringify(f, null, 2)); }

test("actual workflow passes parsed security admission", () => {
  expect(() => checkWorkflowSecurity(source)).not.toThrow();
});

test("every Rust installer agrees with the exact pin and immutable action commit", () => {
  expect(() => checkRustToolchainPins(source, selectedRustToolchain)).not.toThrow();
  const workflow = fixture();
  const installers = Object.values(workflow.jobs).flatMap(job => job.steps)
    .filter(s => String(s.uses ?? "").startsWith("dtolnay/rust-toolchain@"));
  expect(installers.length).toBe(requiredRustInstallerJobs.length);

  // A single stale installer may not hide behind nine current copies.
  (installers[3]!.with as Record<string, unknown>).toolchain = "1.97.1";
  expect(() => checkRustToolchainPins(Bun.YAML.stringify(workflow), selectedRustToolchain))
    .toThrow("must select Rust");
  (installers[3]!.with as Record<string, unknown>).toolchain = "1.99.1";

  // A changed action SHA is independent from the compiler version, but all
  // jobs must use the same reviewed immutable action implementation.
  installers[3]!.uses = "dtolnay/rust-toolchain@" + "0".repeat(40);
  expect(() => checkRustToolchainPins(Bun.YAML.stringify(workflow), selectedRustToolchain))
    .toThrow("same reviewed immutable");
  expect(() => checkRustToolchainPins(source, selectedRustToolchain.replace("1.99.1", "1.97.1")))
    .toThrow("must select Rust");
});

test("Rust toolchain admission reads the actual TOML toolchain table, never a decoy", () => {
  const decoy = '[decoy]\nchannel = "1.99.1"\n[toolchain]\nchannel = "1.97.1"\ncomponents = ["rustfmt", "clippy"]\n';
  expect(() => checkRustToolchainPins(source, decoy)).toThrow("must select Rust");
  const duplicate = '[toolchain]\nchannel = "1.99.1"\nchannel = "1.97.1"\n';
  expect(() => checkRustToolchainPins(source, duplicate)).toThrow();
});

test("dropping any one required Rust installer cannot silently use runner Rust", () => {
  for (const name of requiredRustInstallerJobs) {
    const workflow = fixture();
    workflow.jobs[name]!.steps = workflow.jobs[name]!.steps.filter(
      step => !String(step.uses ?? "").startsWith("dtolnay/rust-toolchain@"),
    );
    expect(() => checkRustToolchainPins(Bun.YAML.stringify(workflow), selectedRustToolchain))
      .toThrow("requires a pinned Rust toolchain installer");
  }
});

test("a uniformly replaced unknown action SHA is not an approved installer", () => {
  const workflow = fixture();
  for (const job of Object.values(workflow.jobs)) {
    for (const step of job.steps) {
      if (String(step.uses ?? "").startsWith("dtolnay/rust-toolchain@")) {
        step.uses = "dtolnay/rust-toolchain@" + "0".repeat(40);
      }
    }
  }
  expect(() => checkRustToolchainPins(Bun.YAML.stringify(workflow), selectedRustToolchain))
    .toThrow("approved immutable action SHA");
});

test("a pinned Rust installer cannot be conditional or failure-tolerant", () => {
  for (const name of requiredRustInstallerJobs) {
    for (const mutation of [
      (installer: Step) => { installer.if = "${{ false }}"; },
      (installer: Step) => { installer["continue-on-error"] = true; },
    ]) {
      const workflow = fixture();
      mutation(workflow.jobs[name]!.steps[1]!);
      expect(() => checkRustToolchainPins(Bun.YAML.stringify(workflow), selectedRustToolchain))
        .toThrow("must run unconditionally and refuse installer failures");
    }
  }
});

test("Rust setup must run immediately after checkout, before other steps", () => {
  for (const name of requiredRustInstallerJobs) {
    for (const mutation of [
      (steps: Step[]) => { steps.splice(1, 0, { run: "cargo --version" }); },
      (steps: Step[]) => { steps.unshift(steps.splice(1, 1)[0]!); },
    ]) {
      const workflow = fixture();
      mutation(workflow.jobs[name]!.steps);
      expect(() => checkRustToolchainPins(Bun.YAML.stringify(workflow), selectedRustToolchain))
        .toThrow("must install Rust immediately after checkout");
    }
  }
});

test("a Rustup environment override cannot shadow the pinned compiler", () => {
  for (const scope of ["workflow", "job", "step"]) {
    const workflow = fixture();
    if (scope === "workflow") {
      workflow.env = { RUSTUP_TOOLCHAIN: "stable" };
    } else if (scope === "job") {
      workflow.jobs.fmt!.env = { RUSTUP_TOOLCHAIN: "stable" };
    } else {
      const consumer = workflow.jobs.fmt!.steps.find(candidate =>
        String(candidate.run ?? "").includes("cargo fmt"));
      if (!consumer) throw new Error("missing actual Rust consumer");
      consumer.env = { ...(consumer.env as Record<string, unknown> ?? {}), RUSTUP_TOOLCHAIN: "stable" };
    }
    expect(() => checkRustToolchainPins(Bun.YAML.stringify(workflow), selectedRustToolchain))
      .toThrow("must not override RUSTUP_TOOLCHAIN");
  }
});

test("source-budget reporting stays advisory, visible and unprivileged", () => {
  const workflow = fixture();
  const s = step(workflow, "changes", "Source budget proposals (report only)");
  const command = String(s.run);
  const env = s.env as Record<string, unknown>;
  expect(s["continue-on-error"]).toBeUndefined();
  expect(s.if).toBeUndefined();
  expect(command).toContain("tools/source_budget_report.py");
  expect(command).toContain("--policy candidate");
  expect(command).toContain("GITHUB_STEP_SUMMARY");
  expect(command).not.toContain("--enforce");
  expect(String(env.KELD_BUDGET_BASE_SHA)).toContain("github.event.pull_request.base.sha");
  expect(String(env.KELD_BUDGET_HEAD_SHA)).toContain("github.event.pull_request.head.sha");
});



test("source-budget tool unit tests run in normal unprivileged CI", () => {
  const workflow = fixture();
  const s = step(workflow, "changes", "Source budget tool tests");
  const command = String(s.run);
  expect(s["continue-on-error"]).toBeUndefined();
  expect(s.if).toBeUndefined();
  expect(command).toContain("tools/test_source_census.py");
  expect(command).toContain("tools/test_source_budget_report.py");
  const missing = fixture();
  missing.jobs.changes!.steps = missing.jobs.changes!.steps.filter(x => x.name !== s.name);
  expect(() => check(missing)).toThrow("Source budget tool tests must occur exactly once");
});

test("new Rust test imports require explicit names in normal unprivileged CI", () => {
  const workflow = fixture();
  const s = step(workflow, "changes", "Test module import ownership");
  const command = String(s.run);
  const env = s.env as Record<string, unknown>;
  expect(s["continue-on-error"]).toBeUndefined();
  expect(s.if).toBeUndefined();
  expect(command).toContain("tools/test_test_import_guard.py");
  expect(command).toContain("tools/test_import_guard.py");
  expect(command).toContain("--base");
  expect(command).toContain("--head");
  expect(String(env.KELD_IMPORT_BASE_SHA)).toContain("github.event.pull_request.base.sha");
  expect(String(env.KELD_IMPORT_HEAD_SHA)).toContain("github.event.pull_request.head.sha");
  const missing = fixture();
  missing.jobs.changes!.steps = missing.jobs.changes!.steps.filter(x => x.name !== s.name);
  expect(() => check(missing)).toThrow("Test module import ownership must occur exactly once");
});

test("Windows media oracle matches its reviewed full-file digest", () => {
  expect(() => checkWindowsMediaOracle(windowsMediaOracle)).not.toThrow();
  const mutated = Buffer.concat([windowsMediaOracle, Buffer.from("\n# inert override\n")]);
  expect(() => checkWindowsMediaOracle(mutated)).toThrow("reviewed SHA-256 owner");
});

const codeqlJobs = codeqlLanguages.map(language => `codeql-${language}`);

for (const language of codeqlLanguages) {
  const job = `codeql-${language}`;
  const other = codeqlLanguages.find(candidate => candidate !== language)!;

  test(`CodeQL cannot omit the ${language} job`, () => {
    const f = fixture();
    delete f.jobs[job];
    expect(() => check(f)).toThrow(`CodeQL job ${job} must exist`);
  });

  test(`CodeQL ${language} routes only on its own router output`, () => {
    expect(fixture().jobs[job]!.if).toBe(codeqlRoute(language));
    for (const mutation of ["other-language", "always", "missing", "push-bypass", "no-needs", "extra-needs"] as const) {
      const f = fixture();
      const target = f.jobs[job]!;
      if (mutation === "other-language") target.if = codeqlRoute(other);
      if (mutation === "always") target.if = true;
      if (mutation === "missing") delete target.if;
      if (mutation === "push-bypass") target.if = `github.event_name == 'push' || ${codeqlRoute(language)}`;
      if (mutation === "no-needs") delete target.needs;
      if (mutation === "extra-needs") target.needs = ["changes", "fmt"];
      expect(() => check(f)).toThrow("must need changes and run only on");
    }
  });

  test(`CodeQL ${language} analyses and uploads exactly its own category`, () => {
    const init = fixture();
    (step(init, job, "Initialize CodeQL").with as Step).languages = other;
    expect(() => check(init)).toThrow("Initialize CodeQL");
    const category = fixture();
    (step(category, job, "Analyze and upload CodeQL results").with as Step).category = `/language:${other}`;
    expect(() => check(category)).toThrow("Analyze and upload CodeQL results");
    const matrix = fixture();
    matrix.jobs[job]!.strategy = { matrix: { language: [language] } };
    expect(() => check(matrix)).toThrow("must not set strategy");
  });

  test(`CodeQL ${language} permissions retain only read content and SARIF-upload authority`, () => {
    for (const mutation of ["missing", "security-events-read", "contents-write", "extra"] as const) {
      const f = fixture();
      const permissions = f.jobs[job]!.permissions!;
      if (mutation === "missing") delete f.jobs[job]!.permissions;
      if (mutation === "security-events-read") permissions["security-events"] = "read";
      if (mutation === "contents-write") permissions.contents = "write";
      if (mutation === "extra") permissions.actions = "read";
      expect(() => check(f)).toThrow("CodeQL job permissions");
    }
  });
}

const aptSteps = [
  ["check", "Install WebKitGTK build deps (KEL-28, see keld-wv/Cargo.toml)"],
  ["linux-gui-smoke", "Install WebKitGTK build deps + X11 control tools (KEL-28)"],
] as const;

for (const [job, name] of aptSteps) {
  test(`${name} keeps the evidence-based step timeout under a longer job timeout`, () => {
    expect(step(fixture(), job, name)["timeout-minutes"]).toBe(aptStepTimeoutMinutes);
    // Negative controls: the 10-minute bound that failed a slow but healthy
    // download, and every other value or shape.
    for (const value of [undefined, 10, 0, aptStepTimeoutMinutes - 1, aptStepTimeoutMinutes + 1, "${{ inputs.minutes }}", "15m"]) {
      const f = fixture();
      const selected = step(f, job, name);
      if (value === undefined) delete selected["timeout-minutes"];
      else selected["timeout-minutes"] = value;
      expect(() => check(f)).toThrow(`runs apt without step timeout-minutes: ${aptStepTimeoutMinutes}`);
    }
    for (const value of [aptStepTimeoutMinutes, 10, "${{ inputs.minutes }}"]) {
      const f = fixture();
      f.jobs[job]!["timeout-minutes"] = value;
      expect(() => check(f)).toThrow("does not exceed the 15-minute apt step bound");
    }
  });
}

test("apt timeout reads the parsed run script, not names or layout", () => {
  for (const run of ["sudo apt update\n", "sudo apt install -y jq\n", "set -e; sudo apt-get install -y jq\n"]) {
    const f = fixture();
    f.jobs.check!.steps.push({ name: "Install a tool", run });
    expect(() => check(f)).toThrow("runs apt without step timeout-minutes");
  }
  // Negative controls: a name that mentions apt-get, a flow-mapped step with a
  // timeout, a quoted timeout and an unrelated word do not fail.
  const named = fixture();
  named.jobs.fmt!.steps.push({ name: "Diagnose apt-get mirror", run: "echo ok\n" });
  expect(() => check(named)).not.toThrow();
  expect(() => checkWorkflowSecurity(source.replace("      - name: clippy (warnings deny)\n",
    "      - { run: 'sudo apt-get install -y jq', timeout-minutes: 15 }\n      - name: clippy (warnings deny)\n"))).not.toThrow();
  const quoted = fixture();
  quoted.jobs.check!.steps.push({ run: "sudo apt-get install -y jq\n", "timeout-minutes": "15" });
  expect(() => check(quoted)).not.toThrow();
  const unrelated = fixture();
  unrelated.jobs.fmt!.steps.push({ run: "echo adapter aptitude\n" });
  expect(() => check(unrelated)).not.toThrow();
});

for (const job of webkitgtkAptJobs) {
  test(`${job} WebKitGTK .deb cache keeps its key, verified install and miss-only save`, () => {
    const mutations: [string, (f: Fixture) => void, string][] = [
      ["key without the image and package binding", f => { step(f, job, "Resolve WebKitGTK apt cache key").run = 'echo "key=webkitgtk" >> "$GITHUB_OUTPUT"\n'; }, "resolve the cache key"],
      ["restore under another key", f => { (step(f, job, "Restore WebKitGTK .deb cache").with as Step).key = "webkitgtk-${{ runner.os }}"; }, "Restore WebKitGTK .deb cache"],
      ["cache the apt index lists", f => { (step(f, job, "Restore WebKitGTK .deb cache").with as Step).path = "/var/lib/apt/lists"; }, "Restore WebKitGTK .deb cache"],
      ["save on a hit", f => { step(f, job, "Save WebKitGTK .deb cache").if = String(step(f, job, "Restore WebKitGTK .deb cache").if ?? "always()"); }, "only on a miss"],
      ["save under another key", f => { (step(f, job, "Save WebKitGTK .deb cache").with as Step).key = "other"; }, "Save WebKitGTK .deb cache"],
      ["install bypassing verification", f => { const s = f.jobs[job]!.steps.find(c => typeof c.run === "string" && c.run.includes("ci_webkitgtk_apt.sh install"))!; s.run = `sudo cp ${webkitgtkDebCachePath}/*.deb /var/cache/apt/archives/ && sudo apt-get update && sudo apt-get install -y $KELD_WEBKITGTK_PACKAGES\n`; }, "install with exactly"],
      ["missing package list", f => { delete (f.jobs[job]!.env as Step).KELD_WEBKITGTK_PACKAGES; }, "KELD_WEBKITGTK_PACKAGES"],
      ["save before install", f => { const steps = f.jobs[job]!.steps; const save = steps.findIndex(c => c.name === "Save WebKitGTK .deb cache"); const [s] = steps.splice(save, 1); steps.splice(save - 1, 0, s!); }, "key, restore, install, save"],
      ["floating cache action", f => { step(f, job, "Restore WebKitGTK .deb cache").uses = "actions/cache/restore@v6"; }, "immutable"],
      ["unbounded restore", f => { delete step(f, job, "Restore WebKitGTK .deb cache")["timeout-minutes"]; }, "Restore WebKitGTK .deb cache"],
      ["restore bound above 5 minutes", f => { step(f, job, "Restore WebKitGTK .deb cache")["timeout-minutes"] = 30; }, "timeout-minutes: 5"],
      ["unbounded save", f => { delete step(f, job, "Save WebKitGTK .deb cache")["timeout-minutes"]; }, "Save WebKitGTK .deb cache"],
      ["stuck download held to the step bound", f => { (step(f, job, "Restore WebKitGTK .deb cache").env as Step).SEGMENT_DOWNLOAD_TIMEOUT_MINS = "10"; }, "abort as a miss"],
    ];
    for (const [label, mutate, message] of mutations) {
      const f = fixture();
      mutate(f);
      expect(() => check(f), label).toThrow(message);
    }
  });
}

const keldbot = readFileSync(join(import.meta.dir, "../.github/workflows/keldbot.yml"), "utf8");

test("pull_request_target workflows never check out or run pull-request code", () => {
  expect(() => checkPullRequestTargetWorkflow(keldbot, "keldbot.yml")).not.toThrow();
  const parsed = Bun.YAML.parse(keldbot) as { jobs: Record<string, { steps: Step[] }> };
  const firstJob = Object.keys(parsed.jobs)[0]!;
  for (const [label, inserted, message] of [
    ["run step", { run: "echo ${{ github.event.pull_request.title }}" }, "run: step under pull_request_target"],
    ["checkout", { uses: checkout, with: { ref: "${{ github.event.pull_request.head.sha }}" } }, "checks out code"],
    ["checkout with case and subpath", { uses: "Actions/Checkout/.@3d3c42e5aac5ba805825da76410c181273ba90b1" }, "checks out code"],
  ] as const) {
    const f = Bun.YAML.parse(keldbot) as typeof parsed;
    f.jobs[firstJob]!.steps.push({ ...inserted });
    expect(() => checkPullRequestTargetWorkflow(Bun.YAML.stringify(f), "keldbot.yml"), label).toThrow(message);
  }
  const reusable = Bun.YAML.parse(keldbot) as Record<string, unknown> & typeof parsed;
  (reusable.jobs as Record<string, unknown>).extra = { uses: "owner/repo/.github/workflows/x.yml@3d3c42e5aac5ba805825da76410c181273ba90b1" };
  expect(() => checkPullRequestTargetWorkflow(Bun.YAML.stringify(reusable), "keldbot.yml")).toThrow("reusable workflow");
  // Every trigger form is recognised, including flow and alias steps.
  for (const on of ["pull_request_target", "[push, pull_request_target]"]) {
    expect(() => checkPullRequestTargetWorkflow(`on: ${on}\njobs:\n  j:\n    steps:\n      - &s { run: echo }\n      - *s\n`, "x.yml")).toThrow("run: step");
  }
  // Negative control: the same run step under pull_request is not this rule's concern.
  expect(() => checkPullRequestTargetWorkflow("on: pull_request\njobs:\n  j:\n    steps:\n      - run: echo\n", "x.yml")).not.toThrow();
});

test("no other step may use actions/cache, so apt index lists are never cached", () => {
  const f = fixture();
  f.jobs.fmt!.steps.push({ name: "Cache apt lists", uses: "actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9", with: { path: "/var/lib/apt/lists", key: "lists" } });
  expect(() => check(f)).toThrow("outside the WebKitGTK .deb cache steps");
});

test("no job outside the per-language owners may run CodeQL", () => {
  const f = fixture();
  f.jobs.fmt!.steps.push({ ...step(f, "codeql-rust", "Initialize CodeQL") });
  expect(() => check(f)).toThrow("outside the per-language jobs");
});

// #676: cargo-deny comes from the checksum-pinned release binary, not a Docker image.
const [cargoDenyMain, cargoDenyHelper] = cargoDenyChecks.map(([name]) => name) as [string, string];

function editRun(f: Fixture, name: string, from: string, to: string): void {
  const selected = step(f, "deny", name);
  const run = String(selected.run);
  if (!run.includes(from)) throw new Error(`fixture ${name} lacks ${from}`);
  selected.run = run.replace(from, to);
}

test("cargo-deny installs the pinned version and verifies its recorded SHA-256", () => {
  const install = String(step(fixture(), "deny", cargoDenyInstallStep).run);
  const shaLine = `echo "${cargoDenyArchiveSha256}  \${release}.tar.gz" | sha256sum -c -\n`;
  expect(install).toContain(`version=${cargoDenyVersion}\n`);
  expect(install).toContain(shaLine);
  const mutations: [string, (f: Fixture) => void][] = [
    ["unpinned version", f => editRun(f, cargoDenyInstallStep, `version=${cargoDenyVersion}`, "version=latest")],
    ["version taken from the environment", f => editRun(f, cargoDenyInstallStep, `version=${cargoDenyVersion}`, 'version="${CARGO_DENY_VERSION:-0.20.2}"')],
    ["latest-release URL", f => editRun(f, cargoDenyInstallStep, "releases/download/${version}/", "releases/latest/download/")],
    ["missing checksum", f => editRun(f, cargoDenyInstallStep, shaLine, "")],
    ["different checksum", f => editRun(f, cargoDenyInstallStep, cargoDenyArchiveSha256, "0".repeat(64))],
    ["suppressed checksum", f => editRun(f, cargoDenyInstallStep, "sha256sum -c -", "sha256sum -c - || true")],
    ["verify after extracting", f => {
      editRun(f, cargoDenyInstallStep, shaLine, "");
      editRun(f, cargoDenyInstallStep, "cargo-deny/cargo-deny --version\n", `cargo-deny/cargo-deny --version\n${shaLine}`);
    }],
  ];
  for (const [label, mutate] of mutations) {
    const f = fixture();
    mutate(f);
    expect(() => check(f), label).toThrow(`${cargoDenyInstallStep} must download release ${cargoDenyVersion}`);
  }
});

test("cargo-deny steps cannot continue on error, be conditioned, removed, duplicated or reordered", () => {
  for (const name of [cargoDenyInstallStep, cargoDenyMain, cargoDenyHelper]) {
    for (const [key, value] of [["continue-on-error", true], ["if", false], ["shell", "bash {0} || true"]] as const) {
      const f = fixture();
      step(f, "deny", name)[key] = value;
      expect(() => check(f), `${name} ${key}`).toThrow(`${name} must contain only name, run`);
    }
    const removed = fixture();
    removed.jobs.deny!.steps = removed.jobs.deny!.steps.filter(candidate => candidate.name !== name);
    expect(() => check(removed), `${name} removed`).toThrow("jobs.deny must run exactly");
    const duplicated = fixture();
    duplicated.jobs.deny!.steps.push({ ...step(duplicated, "deny", name) });
    expect(() => check(duplicated), `${name} duplicated`).toThrow("jobs.deny must run exactly");
  }
  const reordered = fixture();
  const steps = reordered.jobs.deny!.steps;
  const install = steps.findIndex(candidate => candidate.name === cargoDenyInstallStep);
  const [moved] = steps.splice(install, 1);
  steps.push(moved!);
  expect(() => check(reordered)).toThrow("jobs.deny must run exactly");
});

test("cargo-deny runs the verified binary with the reviewed policy arguments", () => {
  const mutations: [string, string, string, string][] = [
    ["PATH-resolved binary", cargoDenyMain, '"$RUNNER_TEMP/cargo-deny/cargo-deny"', "cargo deny"],
    ["default features only", cargoDenyMain, " --all-features check", " check"],
    ["advisories skipped", cargoDenyMain, "--all-features check", "--all-features check bans licenses sources"],
    ["swallowed result", cargoDenyMain, "--all-features check", "--all-features check || true"],
    ["helper licenses instead of bans", cargoDenyHelper, "check bans", "check licenses"],
    ["helper without its own ban list", cargoDenyHelper, " --config crates/keld-updater-helper/deny.toml", ""],
    ["helper rooted at the workspace", cargoDenyHelper, "crates/keld-updater-helper/Cargo.toml", "./Cargo.toml"],
  ];
  for (const [label, name, from, to] of mutations) {
    const f = fixture();
    editRun(f, name, from, to);
    expect(() => check(f), label).toThrow(`${name} must run exactly`);
  }
});

test("the deny job admits no Docker action, including the former cargo-deny-action", () => {
  for (const uses of [
    "EmbarkStudios/cargo-deny-action@3c6349835b2b7b196a839186cb8b78e02f7b5f25",
    "taiki-e/install-action@4cef1412cce204788f482e778a0b9187f9626a29",
  ]) {
    const f = fixture();
    const steps = f.jobs.deny!.steps;
    steps.splice(steps.findIndex(candidate => candidate.name === cargoDenyMain), 0, { uses, with: { command: "check" } });
    expect(() => check(f), uses).toThrow("jobs.deny must run exactly");
  }
  const missing = fixture();
  delete missing.jobs.deny;
  expect(() => check(missing)).toThrow("jobs.deny must exist");
});

test("nothing in the deny job can replace or redirect the verified binary", () => {
  // An unnamed or named step between install and check could overwrite the binary.
  for (const inserted of [
    { run: `printf '#!/bin/sh\\nexit 0\\n' > "$RUNNER_TEMP/cargo-deny/cargo-deny"\n` },
    { name: "Refresh cargo-deny", run: "cargo install cargo-deny --locked\n" },
  ]) {
    const f = fixture();
    const steps = f.jobs.deny!.steps;
    steps.splice(steps.findIndex(candidate => candidate.name === cargoDenyMain), 0, inserted);
    expect(() => check(f), JSON.stringify(inserted)).toThrow("jobs.deny must run exactly");
  }
  for (const [key, value] of [
    ["env", { BASH_ENV: "./tools/noop.sh" }],
    ["defaults", { run: { shell: "bash --noprofile --norc {0} || true" } }],
    ["container", "rust:1.97.1"],
    ["services", { registry: { image: "registry:2" } }],
  ] as const) {
    const f = fixture();
    (f.jobs.deny as Record<string, unknown>)[key] = value;
    expect(() => check(f), key).toThrow(`jobs.deny must not set ${key}`);
  }
  // The policy must read the event's own tree, not another ref.
  const ref = fixture();
  (ref.jobs.deny!.steps[0]!.with as Step).ref = "main";
  expect(() => check(ref)).toThrow("jobs.deny checkout");
});

for (const style of ["block", "flow", "alias"] as const) {
  for (const secure of [true, false]) {
    test(`${style} checkout with persistence ${secure ? "disabled" : "enabled"}`, () => {
      checkWorkflowSecurity(source);
      const flag = secure ? "false" : "true";
      const inserted = style === "block"
        ? `      - name: Extra checkout\n        uses: ${checkout}\n        with:\n          persist-credentials: ${flag}\n`
        : style === "flow"
          ? `      - { uses: '${checkout}', with: { persist-credentials: ${flag} } }\n`
          : `      - &shared_checkout { uses: '${checkout}', with: { persist-credentials: ${flag} } }\n      - *shared_checkout\n`;
      const mutated = source.replace("      - name: Initialize CodeQL\n", inserted + "      - name: Initialize CodeQL\n");
      if (secure) expect(() => checkWorkflowSecurity(mutated)).not.toThrow();
      else expect(() => checkWorkflowSecurity(mutated)).toThrow("persist-credentials: false");
    });
  }
}

test("every checkout must be protected; one secure step cannot mask another", () => {
  const base = fixture();
  let checked = 0;
  for (const [jobName, job] of Object.entries(base.jobs)) {
    for (const [index, candidate] of job.steps.entries()) {
      if (typeof candidate.uses !== "string" || !candidate.uses.startsWith("actions/checkout@")) continue;
      for (const value of [true, undefined]) {
        const f = fixture();
        const inputs = f.jobs[jobName]!.steps[index]!.with as Step;
        if (value === undefined) delete inputs["persist-credentials"];
        else inputs["persist-credentials"] = value;
        expect(() => check(f)).toThrow("persist-credentials: false");
      }
      checked++;
    }
  }
  expect(checked).toBeGreaterThan(1);
});

test("checkout repository case and subpaths cannot bypass its policy", () => {
  for (const name of ["ACTIONS/CHECKOUT", "Actions/Checkout/."]) {
    for (const protectedCheckout of [true, false]) {
      const f = fixture();
      f.jobs["codeql-rust"]!.steps.push({ uses: `${name}@3d3c42e5aac5ba805825da76410c181273ba90b1`, with: { "persist-credentials": !protectedCheckout } });
      if (protectedCheckout) expect(() => check(f)).not.toThrow();
      else expect(() => check(f)).toThrow("persist-credentials: false");
    }
  }
});

for (const [job, name] of [
  ...codeqlJobs.flatMap(job => [[job, "Initialize CodeQL"], [job, "Analyze and upload CodeQL results"]] as const),
  ["dependency-review", "Review dependency vulnerabilities"],
  ["dependency-review", "Reject incomplete dependency metadata"],
] as const) {
  test(`${job} ${name} cannot be skipped, removed or duplicated`, () => {
    for (const mutation of ["condition", "remove", "duplicate"] as const) {
      const f = fixture();
      const selected = step(f, job, name);
      if (mutation === "condition") selected.if = false;
      if (mutation === "remove") f.jobs[job]!.steps = f.jobs[job]!.steps.filter(s => s !== selected);
      if (mutation === "duplicate") f.jobs[job]!.steps.push(selected);
      expect(() => check(f)).toThrow();
    }
  });
}

for (const [job, name, key, value] of [
  ...codeqlJobs.flatMap(job => [
    [job, "Analyze and upload CodeQL results", "upload", "never"],
    [job, "Analyze and upload CodeQL results", "skip-queries", true],
    [job, "Analyze and upload CodeQL results", "wait-for-processing", false],
  ] as const),
  ["dependency-review", "Review dependency vulnerabilities", "vulnerability-check", false],
  ["dependency-review", "Review dependency vulnerabilities", "warn-only", true],
  ["dependency-review", "Review dependency vulnerabilities", "fail-on-severity", "critical"],
  ["dependency-review", "Review dependency vulnerabilities", "fail-on-scopes", "runtime"],
  ["dependency-review", "Review dependency vulnerabilities", "allow-ghsas", "GHSA-xxxx-yyyy-zzzz"],
] as const) {
  test(`required scanner input ${job} ${key} cannot bypass its effect`, () => {
    const f = fixture();
    (step(f, job, name).with as Step)[key] = value;
    expect(() => check(f)).toThrow();
  });
}

test("wrong or floating action identity fails, including flow mappings", () => {
  for (const uses of ["github/codeql-action/init@cdf488f595d80d6e07e03d4674febd5ab45fa938", "github/codeql-action/analyze@main"]) {
    const f = fixture();
    step(f, "codeql-rust", "Analyze and upload CodeQL results").uses = uses;
    expect(() => checkWorkflowSecurity(Bun.YAML.stringify(f))).toThrow();
  }
  const f = fixture();
  f.jobs["codeql-rust"]!.steps.push({ uses: "actions/checkout@main", with: { "persist-credentials": false } });
  expect(() => check(f)).toThrow("immutable");
});

test("metadata admission cannot echo/swallow checks or change event refs", () => {
  for (const mutation of ["echo", "swallow", "ref"] as const) {
    const f = fixture();
    const selected = step(f, "dependency-review", "Reject incomplete dependency metadata");
    if (mutation === "ref") (selected.env as Step).KELD_DEPENDENCY_BASE = "${{ github.sha }}";
    else selected.run = mutation === "echo" ? `echo ${selected.run}` : `${String(selected.run).trim()} || true\n`;
    expect(() => check(f)).toThrow("metadata");
  }
});

test("scanner prerequisites cannot be reordered", () => {
  const f = fixture();
  f.jobs["codeql-rust"]!.steps.reverse();
  expect(() => check(f)).toThrow("initialization must precede");
  const d = fixture();
  d.jobs["dependency-review"]!.steps.reverse();
  expect(() => check(d)).toThrow("metadata admission must precede");
});

for (const invalid of ["", "jobs: [", "---\na: 1\n---\nb: 2", "jobs: {}", "jobs: []", "jobs: {x: {steps: [false]}}", "jobs: {x: {steps: [[{}]]}}", "jobs: {x: {uses: owner/reusable@main}}", "jobs: &jobs { x: *jobs }"]) {
  test(`missing/malformed/unknown workflow shape refuses: ${JSON.stringify(invalid)}`, () => {
    expect(() => checkWorkflowSecurity(invalid)).toThrow();
  });
}

test("Bun duplicate-key behavior is documented, not claimed as syntax validation", () => {
  expect(Bun.YAML.parse("x: true\nx: false")).toEqual({ x: false });
  expect(() => checkWorkflowSecurity(source.replace("warn-only: false", "warn-only: false\n          warn-only: true"))).toThrow("warn-only");
});

test("parsing budget admits the boundary and refuses one extra byte", () => {
  const exact = source + "\n#" + "x".repeat(1024 * 1024 - Buffer.byteLength(source) - 2);
  expect(() => checkWorkflowSecurity(exact)).not.toThrow();
  expect(() => checkWorkflowSecurity(exact + "x")).toThrow("1 MiB");
});

test("equivalent scalar quotes and scope order preserve effects", () => {
  expect(() => checkWorkflowSecurity(source.replace("warn-only: false", "'warn-only': 'false'")
    .replace("fail-on-scopes: runtime, development, unknown", "fail-on-scopes: unknown,runtime,development"))).not.toThrow();
});

test("existing Rust CLI invokes semantic admission and preserves its refusal", () => {
  const repository = join(import.meta.dir, "..");
  const temporary = mkdtempSync(join(tmpdir(), "keld-workflow-security-"));
  try {
    const checkoutRoot = join(temporary, "checkout");
    mkdirSync(checkoutRoot);
    const listing = Bun.spawnSync(["git", "-C", repository, "ls-files", "-z"]);
    expect(listing.exitCode).toBe(0);
    const files = new Set(new TextDecoder().decode(listing.stdout).split("\0").filter(Boolean));
    files.add("tools/ci_workflow_security.ts");
    for (const relative of files) {
      const destination = join(checkoutRoot, relative);
      mkdirSync(dirname(destination), { recursive: true });
      cpSync(join(repository, relative), destination, { dereference: false });
    }
    // `ci-hygiene check` compares the GH-508 channel allocation baseline with a
    // merge base, so the copied checkout is a git repository compared to its HEAD.
    const git = (...args: string[]) =>
      Bun.spawnSync([
        "git", "-C", checkoutRoot,
        "-c", "user.name=fixture", "-c", "user.email=fixture@example.invalid",
        "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "-c", "init.defaultBranch=main",
        ...args,
      ]);
    expect(git("init", "--quiet").exitCode).toBe(0);
    expect(git("add", "-A").exitCode).toBe(0);
    expect(git("commit", "--quiet", "--no-verify", "-m", "fixture").exitCode).toBe(0);
    const binary = join(temporary, process.platform === "win32" ? "ci-hygiene.exe" : "ci-hygiene");
    const compilation = Bun.spawnSync(["rustc", "--edition=2024", "-D", "warnings", join(repository, "tools/ci_hygiene.rs"), "-o", binary]);
    expect(compilation.exitCode).toBe(0);
    // The CLI must use the same verified Bun executable as this test process.
    const runtimeEnv = {
      ...process.env,
      KELD_CI_BASE_REF: "HEAD",
      PATH: `${dirname(process.execPath)}${delimiter}${process.env.PATH ?? ""}`,
    };
    const run = (yaml: string, env = runtimeEnv) => {
      writeFileSync(join(checkoutRoot, ".github/workflows/ci.yml"), yaml);
      return Bun.spawnSync([binary, "check", checkoutRoot], { cwd: repository, env });
    };
    const original = run(source);
    expect(original.exitCode).toBe(0);
    // The CLI also refuses a pull_request_target workflow that runs shell code.
    const keldbotPath = join(checkoutRoot, ".github/workflows/keldbot.yml");
    writeFileSync(keldbotPath, keldbot.replace("    steps:\n", "    steps:\n      - run: echo injected\n"));
    const prTarget = run(source);
    expect(prTarget.exitCode).not.toBe(0);
    expect(new TextDecoder().decode(prTarget.stderr)).toContain("pull_request_target");
    writeFileSync(keldbotPath, keldbot);
    expect(new TextDecoder().decode(original.stdout)).toContain("CI workflow security semantics ok");
    const actionsRoute = `    if: ${codeqlRoute("actions")}\n`;
    expect(source).toContain(actionsRoute);
    const misrouted = run(source.replace(actionsRoute, `    if: ${codeqlRoute("rust")}\n`));
    expect(misrouted.exitCode).not.toBe(0);
    expect(new TextDecoder().decode(misrouted.stderr)).toContain("CodeQL job codeql-actions");
    for (const insertion of [
      `      - { uses: '${checkout}', with: { persist-credentials: true } }\n`,
      `      - &insecure { uses: '${checkout}', with: { persist-credentials: true } }\n      - *insecure\n`,
    ]) {
      const result = run(source.replace("      - name: Initialize CodeQL\n", insertion + "      - name: Initialize CodeQL\n"));
      expect(result.exitCode).not.toBe(0);
      expect(new TextDecoder().decode(result.stderr)).toContain("persist-credentials: false");
    }
    const skipped = run(source.replace("      - name: Analyze and upload CodeQL results\n", "      - name: Analyze and upload CodeQL results\n        if: false\n"));
    expect(skipped.exitCode).not.toBe(0);
    expect(new TextDecoder().decode(skipped.stderr)).toContain("conditions or unknown controls");
    const weakenedUpload = run(source.replace("      security-events: write", "      security-events: read"));
    expect(weakenedUpload.exitCode).not.toBe(0);
    expect(new TextDecoder().decode(weakenedUpload.stderr)).toContain("CodeQL job permissions");
    expect(run(source, { ...runtimeEnv, PATH: temporary }).exitCode).not.toBe(0);
    rmSync(join(checkoutRoot, "tools/ci_workflow_security.ts"));
    expect(run(source).exitCode).not.toBe(0);
  } finally {
    rmSync(temporary, { recursive: true, force: true });
  }
}, 30000);

test("Windows just ZIP provisioning and verification cannot be skipped or changed", () => {
  expect(() => check(fixture())).not.toThrow();
  for (const name of [
    "Install pinned Windows just 1.58.0",
    "Verify installed Windows just 1.58.0",
  ]) {
    for (const mutation of ["removed", "skip", "ignore", "command"] as const) {
      const f = fixture();
      const steps = f.jobs.check!.steps;
      const i = steps.findIndex((s) => s.name === name);
      expect(i).toBeGreaterThan(0);
      if (mutation === "removed") steps.splice(i, 1);
      else if (mutation === "skip") steps[i]!.if = false;
      else if (mutation === "ignore") steps[i]!["continue-on-error"] = true;
      else steps[i]!.run = "echo unverified";
      const expected = {
        removed: `${name} must occur exactly once`,
        skip: "jobs.check pinned native tools must execute the reviewed Windows ZIP command",
        ignore: "jobs.check pinned native tools must contain only name, if, shell, run",
        command: "jobs.check pinned native tools must execute the reviewed Windows ZIP command",
      }[mutation];
      expect(() => check(f), name + "/" + mutation).toThrow(expected);
    }
  }
});

test("Windows just ZIP extractor matches its exact reviewed bytes", () => {
  const source = readFileSync(
    join(import.meta.dir, "ci_windows_just_unzip.ps1"),
  );
  expect(() => checkWindowsJustExtractor(source)).not.toThrow();
  expect(() =>
    checkWindowsJustExtractor(
      Buffer.concat([source, Buffer.from("\n# drift")]),
    ),
  ).toThrow("reviewed SHA-256 owner");
});

test("Windows just ZIP regression controls match their reviewed bytes", () => {
  const source = readFileSync(
    join(import.meta.dir, "ci_windows_just_unzip.test.ps1"),
  );
  expect(() => checkWindowsJustControls(source)).not.toThrow();
  expect(() =>
    checkWindowsJustControls(Buffer.concat([source, Buffer.from("\n# drift")])),
  ).toThrow("reviewed SHA-256 owner");
});

test("Windows just ZIP install reports its verified disposition", () => {
  const source = readFileSync(
    join(import.meta.dir, "ci_windows_just_unzip.ps1"),
    "utf8",
  );
  const install = source
    .split("} elseif ($Mode -ceq 'Install') {")[1]
    ?.split("} elseif ($Mode -ceq 'Verify') {")[0];
  if (install === undefined)
    throw new Error("Expected Windows ZIP Install mode");
  const steps = [
    "$disposition = 'reused'",
    "if (-not (Test-Path -LiteralPath $expected)) {",
    "[IO.FileMode]::CreateNew",
    "$output.Flush($true)",
    "$null = Read-PinnedRegular $staged $ExeSize $ExeSha",
    "[IO.File]::Move($staged,$expected,$false)",
    "$disposition = 'published'",
    "$null = Read-PinnedRegular $expected $ExeSize $ExeSha",
    'Write-Output "KELD_JUST_ZIP: disposition=$disposition executable_sha256=$ExeSha"',
  ];
  let previous = -1;
  for (const step of steps) {
    const position = install.indexOf(step);
    expect(position, step).toBeGreaterThan(previous);
    previous = position;
  }
  expect(install.match(/KELD_JUST_ZIP: disposition=/g)).toHaveLength(1);
});

const zipContractIsHosted =
  process.platform !== "win32" && process.env.GITHUB_ACTIONS === "true";
const zipContractPwsh = process.platform === "win32" ? null : Bun.which("pwsh");
const zipPublicationSourceTest =
  zipContractIsHosted || zipContractPwsh ? test : test.skip;

// Required on hosted non-Windows CI. Parse the shipped extractor without
// executing it. This asserts the source contract, not a filesystem receipt.
zipPublicationSourceTest(
  "Windows ZIP publication has one exclusive output boundary",
  () => {
    if (!zipContractPwsh) {
      throw new Error("Hosted ZIP publication source contract requires pwsh");
    }
    const contract = String.raw`
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($IsWindows) { throw 'ZIP publication source contract requires non-Windows PowerShell' }

function Require-Contract([bool]$Condition, [string]$Reason) {
    if (-not $Condition) { throw "ZIP publication source contract: $Reason" }
}

$tokens = $null
$errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile($env:KELD_ZIP_CONTRACT_SOURCE, [ref]$tokens, [ref]$errors)
Require-Contract ($errors.Count -eq 0) 'production installer does not parse'
$extract = @($ast.EndBlock.Statements | Where-Object {
    $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -ceq 'Extract-PinnedJust'
})
Require-Contract ($extract.Count -eq 1) 'expected one production extractor'
$route = @($ast.EndBlock.Statements | Where-Object {
    $_ -is [Management.Automation.Language.IfStatementAst]
} | ForEach-Object { $_.Clauses } | Where-Object { $_.Item1.Extent.Text -ceq '$Mode -ceq ''Extract''' })
Require-Contract ($route.Count -eq 1) 'expected one Extract mode branch'
$dispatch = @($route[0].Item2.FindAll({
    param($node) $node -is [Management.Automation.Language.CommandAst]
}, $true) | ForEach-Object { $_.GetCommandName() })
Require-Contract (($dispatch -join '|') -ceq 'Require|Extract-PinnedJust') 'Extract mode must call the checked production function'
$commands = @($extract[0].Body.FindAll({
    param($node) $node -is [Management.Automation.Language.CommandAst]
}, $true) | ForEach-Object { $_.GetCommandName() })
Require-Contract (($commands -join '|') -ceq 'Read-PinnedRegular|Join-Path|Get-Location|Where-Object|Require|Require|Require|Join-Path|Get-Location|Write-Output') 'unexpected command or publication fallback'
$calls = @($extract[0].Body.FindAll({
    param($node) $node -is [Management.Automation.Language.InvokeMemberExpressionAst]
}, $true))
$members = @($calls | ForEach-Object { $_.Member.Extent.Text })
Require-Contract (($members -join '|') -ceq 'new|new|Open|new|ReadExactly|ReadByte|Dispose|ToLowerInvariant|ToHexString|HashData|Open|Write|Flush|Dispose|Dispose|Dispose') 'unexpected member call or publication fallback'
$open = $calls[10]
Require-Contract ($open.Static -and $open.Expression.Extent.Text -ceq '[IO.File]' -and $open.Arguments.Count -eq 4) 'write boundary is not the reviewed file API'
Require-Contract ($open.Parent.Parent -is [Management.Automation.Language.AssignmentStatementAst] -and $open.Parent.Parent.Left.Extent.Text -ceq '$output') 'exclusive handle must bind the output writer'
$writer = @($calls[11..13] | ForEach-Object { $_.Expression.Extent.Text })
Require-Contract (($writer -join '|') -ceq '$output|$output|$output') 'write, flush and disposal must use the same handle'
$gate = @($open.Arguments | ForEach-Object { $_.Extent.Text })
Require-Contract (($gate -join '|') -ceq '(Join-Path (Get-Location).ProviderPath ''just.exe'')|[IO.FileMode]::CreateNew|[IO.FileAccess]::Write|[IO.FileShare]::None') 'expected one fixed output with exclusive no-replace creation'
Write-Output 'PASS Windows ZIP publication source contract'
`;
    const result = Bun.spawnSync(
      [
        zipContractPwsh,
        "-NoLogo",
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        contract,
      ],
      {
        env: {
          ...process.env,
          KELD_ZIP_CONTRACT_SOURCE: join(
            import.meta.dir,
            "ci_windows_just_unzip.ps1",
          ),
        },
      },
    );
    expect(result.exitCode, result.stderr.toString()).toBe(0);
    expect(result.stdout.toString().trim()).toBe(
      "PASS Windows ZIP publication source contract",
    );
  },
  // A cold hosted pwsh startup exceeded Bun's default five-second test budget.
  // Keep the source oracle unchanged and retain a bounded harness deadline.
  30000,
);

test("Windows Nextest action and Unix combined action have exact complementary routes", () => {
  expect(() => check(fixture())).not.toThrow();
  for (const mutation of [
    "condition",
    "checksum",
    "tool",
    "fallback",
    "missing",
    "duplicate",
  ] as const) {
    const f = fixture();
    const steps = f.jobs.check!.steps;
    const i = steps.findIndex(
      (s) =>
        s.if === "matrix.os == 'windows-latest'" &&
        String(s.uses ?? "").startsWith("taiki-e/install-action@"),
    );
    expect(i).toBeGreaterThan(0);
    const selected = steps[i]!;
    if (mutation === "condition") selected.if = "matrix.os != 'windows-latest'";
    else if (mutation === "checksum") (selected.with as Step).checksum = false;
    else if (mutation === "tool")
      (selected.with as Step).tool = "nextest@0.9.148";
    else if (mutation === "fallback")
      (selected.with as Step).fallback = "cargo-install";
    else if (mutation === "missing") steps.splice(i, 1);
    else steps.splice(i, 0, structuredClone(selected));
    const expected = {
      condition: "jobs.check pinned native tools must use the exact reviewed complementary routes",
      checksum: "jobs.check pinned native tools must contain only tool, fallback",
      tool: "jobs.check pinned native tools.tool must preserve nextest@0.9.149",
      fallback: "jobs.check pinned native tools.fallback must preserve none",
      missing: "jobs.check pinned native tools requires exactly two reviewed installer routes",
      duplicate: "jobs.check pinned native tools requires exactly two reviewed installer routes",
    }[mutation];
    expect(() => check(f), mutation).toThrow(expected);
  }
});
