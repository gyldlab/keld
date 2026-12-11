import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { createHash } from "node:crypto";

type Mapping = Record<string, unknown>;
const baseRef = "${{ github.event.pull_request.base.sha || github.event.before }}";
const headRef = "${{ github.event.pull_request.head.sha || github.sha }}";
const windowsMediaOracle = "crates/keld-wv/tests/windows_media_guard.ps1";
const windowsMediaOracleSha256 = "c78794b25f446e52c38b25448cc10a75e006f846ba97fdc7c52fbc5925a5b680";

function fail(message: string): never {
  throw new Error(`CI-HYGIENE: ${message}`);
}

export function checkWindowsMediaOracle(source: Uint8Array): void {
  const actual = createHash("sha256").update(source).digest("hex");
  if (actual !== windowsMediaOracleSha256) {
    fail(`${windowsMediaOracle} changed without updating its reviewed SHA-256 owner; expected ${windowsMediaOracleSha256}, got ${actual}.`);
  }
}

const windowsJustExtractor = "tools/ci_windows_just_unzip.ps1";
const windowsJustExtractorSha256 =
  "dbf6f9b0c7b0d133fc3a4fed9d23b26027b8cce8d8322e4475a4e9bb6535e614";

export function checkWindowsJustExtractor(source: Uint8Array): void {
  const actual = createHash("sha256").update(source).digest("hex");
  if (actual !== windowsJustExtractorSha256) {
    fail(
      "Windows just ZIP extractor changed without updating its reviewed SHA-256 owner.",
    );
  }
}

const windowsJustControls = "tools/ci_windows_just_unzip.test.ps1";
const windowsJustControlsSha256 =
  "cfb61a72fc34cb52b7e649575d6b46d83a08a31fa225b76b1a4e08a22bb2cf37";

export function checkWindowsJustControls(source: Uint8Array): void {
  const actual = createHash("sha256").update(source).digest("hex");
  if (actual !== windowsJustControlsSha256) {
    fail(
      "Windows just ZIP regression controls changed without updating their reviewed SHA-256 owner.",
    );
  }
}

function mapping(value: unknown, label: string): Mapping {
  if (value === null || typeof value !== "object" || Array.isArray(value)
    || ![Object.prototype, null].includes(Object.getPrototypeOf(value))) {
    fail(`${label} must be a plain mapping; this workflow shape is not admitted.`);
  }
  return value as Mapping;
}

function scalar(value: unknown): string | undefined {
  return ["string", "boolean", "number"].includes(typeof value) ? String(value) : undefined;
}

function exactKeys(value: Mapping, keys: string[], label: string): void {
  if (Object.keys(value).length !== keys.length || keys.some(key => !Object.hasOwn(value, key))) {
    fail(`${label} must contain only ${keys.join(", ")}; conditions or unknown controls are not admitted.`);
  }
}

function finiteGraph(value: unknown, active = new Set<object>(), seen = new Set<object>(), depth = 0): void {
  if (value === null || typeof value !== "object") {
    if (value !== null && !["string", "number", "boolean"].includes(typeof value)) fail("unsupported YAML value is not admitted.");
    if (typeof value === "number" && !Number.isFinite(value)) fail("non-finite YAML numbers are not admitted.");
    return;
  }
  if (active.has(value)) fail("cyclic YAML aliases are not admitted.");
  if (seen.has(value)) return;
  if (depth > 100 || seen.size >= 10000) fail("workflow object graph exceeds the bounded validation budget.");
  if (!Array.isArray(value)) mapping(value, "YAML object");
  active.add(value);
  seen.add(value);
  for (const child of Object.values(value)) finiteGraph(child, active, seen, depth + 1);
  active.delete(value);
}

function actionRef(value: unknown, label: string): string {
  if (typeof value !== "string" || (!value.startsWith("./") && !value.startsWith("docker://")
    && !/^[^\s@]+\/[\w./-]+@[0-9a-f]{40}$/.test(value))) {
    fail(`${label} must use an immutable 40-character action SHA or an existing local/container action reference.`);
  }
  return value;
}

function actionName(reference: string): string {
  const [owner = "", repository = "", ...path] = reference.split("@", 1)[0]!.split("/");
  // GitHub repository identity is case-insensitive; paths within it retain case.
  return [owner.toLowerCase(), repository.toLowerCase(), ...path].join("/");
}

function inputsMatch(actual: Mapping, expected: Record<string, string>, label: string): void {
  exactKeys(actual, Object.keys(expected), label);
  for (const [key, expectedValue] of Object.entries(expected)) {
    const value = scalar(actual[key]);
    const matches = key === "fail-on-scopes"
      ? value?.split(",").map(scope => scope.trim()).sort().join(",") === "development,runtime,unknown"
      : value === expectedValue;
    if (!matches) fail(`${label}.${key} must preserve ${expectedValue}; restore the blocking security input.`);
  }
}

function namedStep(steps: Mapping[], name: string): Mapping {
  const matches = steps.filter(step => step.name === name);
  if (matches.length !== 1) fail(`${name} must occur exactly once in its job's actual steps.`);
  return matches[0]!;
}

function requiredAction(steps: Mapping[], name: string, action: string, expected: Record<string, string>): Mapping {
  const step = namedStep(steps, name);
  exactKeys(step, ["name", "uses", "with"], name);
  if (actionName(actionRef(step.uses, name)) !== action) fail(`${name} must execute ${action}.`);
  inputsMatch(mapping(step.with, `${name}.with`), expected, name);
  return step;
}

/**
 * The `timeout-minutes` every step whose `run` script invokes apt must set
 * (#624): above the slowest observed successful apt step (642 s), far below
 * the hangs that ran to the 45-minute job timeout. A shorter bound turned a
 * slow but progressing mirror download into a failure.
 */
export const aptStepTimeoutMinutes = 15;
const aptInvocation = /\bapt(-get)?\b|tools\/ci_webkitgtk_apt\.sh install\b/;

/**
 * A step whose `run` script mentions `apt` or `apt-get` must bound itself with
 * exactly `aptStepTimeoutMinutes`, and its job must allow longer, so that the
 * step bound (not the job timeout) is what ends a hung Ubuntu mirror. Only the
 * parsed `run` string counts (never the step name); local actions and scripts
 * the step calls are outside this check.
 */
function checkAptStepTimeout(step: Mapping, job: Mapping, label: string): void {
  if (typeof step.run !== "string" || !aptInvocation.test(step.run)) return;
  if (scalar(step["timeout-minutes"]) !== String(aptStepTimeoutMinutes)) {
    fail(`${label} runs apt without step timeout-minutes: ${aptStepTimeoutMinutes}; a hung Ubuntu mirror must fail the step, and a shorter bound fails slow but healthy downloads. Do not retry or continue on error.`);
  }
  const jobMinutes = scalar(job["timeout-minutes"]);
  if (jobMinutes !== undefined && !(/^[1-9][0-9]*$/.test(jobMinutes) && Number(jobMinutes) > aptStepTimeoutMinutes)) {
    fail(`${label} runs apt in a job whose timeout-minutes (${jobMinutes}) does not exceed the ${aptStepTimeoutMinutes}-minute apt step bound; raise the job timeout so the step bound is the one that applies.`);
  }
}

/** Jobs that install WebKitGTK on Ubuntu through the verified .deb cache (#645). */
export const webkitgtkAptJobs = ["check", "linux-gui-smoke"] as const;
export const webkitgtkDebCachePath = "~/.cache/keld-webkitgtk-debs";
const webkitgtkKeyOutput = "${{ steps.webkitgtk-apt-key.outputs.key }}";
const webkitgtkCacheHitGuard = "steps.webkitgtk-apt-cache.outputs.cache-hit != 'true'";
/** Hard bound on each cache step; a stuck restore download gives up sooner and proceeds as a miss. */
export const webkitgtkCacheStepTimeoutMinutes = 5;
export const webkitgtkCacheSegmentTimeoutMinutes = 2;

/**
 * The WebKitGTK .deb cache (#645): key, restore, install and save, in that
 * order, under one condition. The key comes from tools/ci_webkitgtk_apt.sh,
 * which binds the runner image and the job's exact package list; the install
 * goes through the same script, which refreshes apt's signed indexes and stages
 * a cached .deb only when its SHA256 matches them; the save runs only on a miss.
 * No other step may use actions/cache, so apt index lists are never cached.
 */
function checkWebkitgtkAptCache(jobs: Mapping, stepsByJob: Map<string, Mapping[]>): void {
  const owners = new Set<string>(webkitgtkAptJobs);
  for (const [jobName, steps] of stepsByJob) {
    for (const step of steps) {
      const uses = typeof step.uses === "string" ? actionName(step.uses) : "";
      if (uses.startsWith("actions/cache") && !(owners.has(jobName) && ["Restore WebKitGTK .deb cache", "Save WebKitGTK .deb cache"].includes(String(step.name)))) {
        fail(`jobs.${jobName} uses actions/cache outside the WebKitGTK .deb cache steps; apt index lists and other paths must not be cached.`);
      }
    }
  }
  for (const jobName of webkitgtkAptJobs) {
    const steps = stepsByJob.get(jobName);
    if (!steps) fail(`jobs.${jobName} must exist with the WebKitGTK .deb cache steps.`);
    const job = mapping(jobs[jobName], `jobs.${jobName}`);
    const env = mapping(job.env, `jobs.${jobName}.env`);
    const packages = scalar(env.KELD_WEBKITGTK_PACKAGES);
    if (!packages || !/^[a-z0-9][a-z0-9.+-]*( [a-z0-9][a-z0-9.+-]*)*$/.test(packages)) {
      fail(`jobs.${jobName}.env.KELD_WEBKITGTK_PACKAGES must list the exact WebKitGTK packages, the one source for the cache key and the install.`);
    }
    const key = namedStep(steps, "Resolve WebKitGTK apt cache key");
    const restore = namedStep(steps, "Restore WebKitGTK .deb cache");
    const install = steps.find(step => typeof step.run === "string" && aptInvocation.test(step.run));
    const save = namedStep(steps, "Save WebKitGTK .deb cache");
    if (!install) fail(`jobs.${jobName} must install WebKitGTK through tools/ci_webkitgtk_apt.sh install.`);
    const condition = key.if;
    for (const [step, keys] of [[key, ["name", "id", "run"]], [restore, ["name", "id", "timeout-minutes", "env", "uses", "with"]], [install, ["name", "timeout-minutes", "run"]]] as const) {
      exactKeys(step, condition === undefined ? [...keys] : [...keys, "if"], `jobs.${jobName} ${String(step.name)}`);
      if (step.if !== condition) fail(`jobs.${jobName} ${String(step.name)} must share the key step's condition, so the cache and the install apply to the same legs.`);
    }
    if (key.id !== "webkitgtk-apt-key" || String(key.run).trim() !== 'tools/ci_webkitgtk_apt.sh key >> "$GITHUB_OUTPUT"') {
      fail(`jobs.${jobName} must resolve the cache key with exactly \`tools/ci_webkitgtk_apt.sh key >> "$GITHUB_OUTPUT"\` (id webkitgtk-apt-key): the runner image plus the exact package list.`);
    }
    if (String(install.run).trim() !== `tools/ci_webkitgtk_apt.sh install ${webkitgtkDebCachePath}`) {
      fail(`jobs.${jobName} must install with exactly \`tools/ci_webkitgtk_apt.sh install ${webkitgtkDebCachePath}\`, which still runs apt-get update and verifies every cached .deb against the signed indexes.`);
    }
    for (const [step, action, id] of [[restore, "actions/cache/restore", "webkitgtk-apt-cache"], [save, "actions/cache/save", undefined]] as const) {
      if (actionName(actionRef(step.uses, String(step.name))) !== action || (id !== undefined && step.id !== id)) {
        fail(`jobs.${jobName} ${String(step.name)} must use ${action}${id ? ` with id ${id}` : ""}.`);
      }
      inputsMatch(mapping(step.with, `${String(step.name)}.with`), { path: webkitgtkDebCachePath, key: webkitgtkKeyOutput }, `jobs.${jobName} ${String(step.name)}`);
    }
    exactKeys(save, ["name", "if", "timeout-minutes", "uses", "with"], `jobs.${jobName} Save WebKitGTK .deb cache`);
    for (const step of [restore, save]) {
      if (scalar(step["timeout-minutes"]) !== String(webkitgtkCacheStepTimeoutMinutes)) {
        fail(`jobs.${jobName} ${String(step.name)} must set timeout-minutes: ${webkitgtkCacheStepTimeoutMinutes}; a stuck cache service must not hold the job.`);
      }
    }
    inputsMatch(mapping(restore.env, `jobs.${jobName} Restore WebKitGTK .deb cache env`), {
      SEGMENT_DOWNLOAD_TIMEOUT_MINS: String(webkitgtkCacheSegmentTimeoutMinutes),
    }, `jobs.${jobName} Restore WebKitGTK .deb cache env (a stuck download must abort as a miss before the step bound)`);
    const saveIf = condition === undefined ? webkitgtkCacheHitGuard : `${String(condition)} && ${webkitgtkCacheHitGuard}`;
    if (save.if !== saveIf) fail(`jobs.${jobName} Save WebKitGTK .deb cache must run only on a miss: \`if: ${saveIf}\`.`);
    const order = [key, restore, install, save].map(step => steps.indexOf(step));
    if (order.some((index, i) => i > 0 && index <= order[i - 1]!)) {
      fail(`jobs.${jobName} must order the WebKitGTK cache steps key, restore, install, save.`);
    }
  }
}

/** The CodeQL languages, each analysed by its own job `codeql-<language>`. */
export const codeqlLanguages = ["rust", "javascript-typescript", "actions"] as const;

/**
 * One language's job condition: its router output (tools/ci_changes.sh), or a
 * push whose router job did not succeed and so published no outputs. The push
 * clause keeps main's baseline when the router fails; it never overrides a
 * router that ran.
 */
export function codeqlRoute(language: string): string {
  const output = `needs.changes.outputs.codeql_${language.replaceAll("-", "_")}`;
  return `\${{ !cancelled() && (${output} == 'true' || (github.event_name == 'push' && needs.changes.result != 'success')) }}`;
}

/**
 * One job per language, because a job-level `if` cannot read `matrix` (#624).
 * Each job keeps its upload category, minimal permissions and blocking analysis,
 * and is gated only on its own router output. No other job may run CodeQL, so a
 * successful job cannot stand in for a missing or duplicated category.
 */
function checkCodeqlJobs(jobs: Mapping, stepsByJob: Map<string, Mapping[]>): void {
  const owners = new Set<string>(codeqlLanguages.map(language => `codeql-${language}`));
  for (const [jobName, steps] of stepsByJob) {
    if (owners.has(jobName)) continue;
    if (steps.some(step => typeof step.uses === "string" && actionName(step.uses).startsWith("github/codeql-action/"))) {
      fail(`jobs.${jobName} runs CodeQL outside the per-language jobs; restore one codeql-<language> job per scan category.`);
    }
  }
  for (const language of codeqlLanguages) {
    const jobName = `codeql-${language}`;
    const steps = stepsByJob.get(jobName);
    if (!steps) fail(`CodeQL job ${jobName} must exist; rust, javascript-typescript and actions each need their scan category.`);
    const job = mapping(jobs[jobName], `jobs.${jobName}`);
    inputsMatch(mapping(job.permissions, "CodeQL job permissions"), {
      contents: "read", "security-events": "write",
    }, "CodeQL job permissions");
    if (Object.hasOwn(job, "strategy")) fail(`CodeQL job ${jobName} must not set strategy; one job analyses exactly one language.`);
    const needs = Array.isArray(job.needs) && job.needs.length === 1 ? job.needs[0] : job.needs;
    if (needs !== "changes" || job.if !== codeqlRoute(language)) {
      fail(`CodeQL job ${jobName} must need changes and run only on \`${codeqlRoute(language)}\`; the router owns push and fallback selection.`);
    }
    const init = requiredAction(steps, "Initialize CodeQL", "github/codeql-action/init", {
      languages: language, "build-mode": "none",
    });
    const analyze = requiredAction(steps, "Analyze and upload CodeQL results", "github/codeql-action/analyze", {
      category: `/language:${language}`, upload: "always", "skip-queries": "false", "wait-for-processing": "true",
    });
    if (steps.indexOf(init) >= steps.indexOf(analyze)) fail("CodeQL initialization must precede analysis.");
  }
}

/**
 * cargo-deny runs from the upstream release binary at this exact version, and only
 * after `sha256sum -c` matches this SHA-256 (#676). The Docker-based
 * EmbarkStudios/cargo-deny-action built its image from a Docker Hub base, whose
 * anonymous pull limit failed the lane; a release binary pulls no image. cargo-deny
 * still fetches the advisory database itself, from its default GitHub URL.
 */
export const cargoDenyVersion = "0.20.2";
export const cargoDenyArchiveSha256 = "9f12ed4c49936e09b48bf862b595cde2fe64fcbd9d74dfacac6131ca824c8d5f";
export const cargoDenyInstallStep = `Install cargo-deny ${cargoDenyVersion}`;
const cargoDenyInstallCommands = [
  "set -euo pipefail",
  `version=${cargoDenyVersion}`,
  'release="cargo-deny-${version}-x86_64-unknown-linux-musl"',
  'cd "$RUNNER_TEMP"',
  'curl -fsSL -o "${release}.tar.gz" \\',
  '"https://github.com/EmbarkStudios/cargo-deny/releases/download/${version}/${release}.tar.gz"',
  `echo "${cargoDenyArchiveSha256}  \${release}.tar.gz" | sha256sum -c -`,
  "mkdir cargo-deny",
  'tar -xzf "${release}.tar.gz" -C cargo-deny --strip-components=1 "${release}/cargo-deny"',
  "cargo-deny/cargo-deny --version",
];
const cargoDenyBinary = '"$RUNNER_TEMP/cargo-deny/cargo-deny"';
/**
 * The two policy runs, by absolute path to the verified binary so a `cargo-deny`
 * earlier on PATH (a restored `~/.cargo/bin`, say) cannot stand in for it: the
 * workspace against `deny.toml`, then the updater helper as the sole graph root
 * against its own ban list (KEL-53 §4). The arguments are the ones the action ran.
 */
export const cargoDenyChecks = [
  ["cargo-deny check", `${cargoDenyBinary} --log-level warn --manifest-path ./Cargo.toml --all-features check`],
  ["Updater helper edge set (KEL-53 T4d S9c)", `${cargoDenyBinary} --log-level warn --manifest-path crates/keld-updater-helper/Cargo.toml --all-features --config crates/keld-updater-helper/deny.toml check bans`],
] as const;
/**
 * The deny job's exact steps, in order: three setup actions (none of them a Docker
 * action), the verified install, then both policy runs. No other step may sit between
 * the install and the runs, where it could replace the verified binary.
 */
const cargoDenyJobSequence = [
  "actions/checkout", "dtolnay/rust-toolchain", "swatinem/rust-cache",
  cargoDenyInstallStep, ...cargoDenyChecks.map(([name]) => name),
];
/** Job keys that can change what the verified binary runs (`BASH_ENV`, a default shell) or pull an image. */
const cargoDenyForbiddenJobKeys = ["env", "defaults", "container", "services"];

function runLines(step: Mapping): string[] {
  return typeof step.run === "string" ? step.run.trim().split(/\r?\n/).map(line => line.trim()) : [];
}

/** The deny job: one verified install, then both policy runs, unconditional and unwrapped. */
function checkCargoDenyJob(jobs: Mapping, stepsByJob: Map<string, Mapping[]>): void {
  const steps = stepsByJob.get("deny");
  if (!steps) fail("jobs.deny must exist; cargo-deny owns the Cargo advisory, ban, license and source policy.");
  const job = mapping(jobs.deny, "jobs.deny");
  const forbidden = cargoDenyForbiddenJobKeys.filter(key => Object.hasOwn(job, key));
  if (forbidden.length) {
    fail(`jobs.deny must not set ${forbidden.join(", ")}: job environment or defaults (BASH_ENV, a shell) can change what the verified binary runs, and a container or service pulls an image.`);
  }
  const sequence = steps.map(step => Object.hasOwn(step, "uses") ? actionName(String(step.uses)) : String(step.name));
  if (JSON.stringify(sequence) !== JSON.stringify(cargoDenyJobSequence)) {
    fail(`jobs.deny must run exactly ${cargoDenyJobSequence.join(", ")}, in that order: no Docker action such as EmbarkStudios/cargo-deny-action (#676), and no other step that could replace the verified binary before it runs.`);
  }
  inputsMatch(mapping(steps[0]!.with, "jobs.deny checkout.with"), { "persist-credentials": "false" },
    "jobs.deny checkout (the policy reads the event's own tree)");
  const [install, ...checks] = steps.slice(3);
  exactKeys(install!, ["name", "run"], cargoDenyInstallStep);
  if (JSON.stringify(runLines(install!)) !== JSON.stringify(cargoDenyInstallCommands)) {
    fail(`${cargoDenyInstallStep} must download release ${cargoDenyVersion} from its GitHub release URL and pass \`sha256sum -c\` against ${cargoDenyArchiveSha256} before extracting it; an unpinned version, a missing or different checksum, or a wrapper is not admitted.`);
  }
  for (const [index, [name, command]] of cargoDenyChecks.entries()) {
    const check = checks[index]!;
    exactKeys(check, ["name", "run"], name);
    if (JSON.stringify(runLines(check)) !== JSON.stringify([command])) {
      fail(`${name} must run exactly \`${command}\`: the verified binary with the reviewed policy arguments, and no wrapper or suppression.`);
    }
  }
}

/** The trigger names of a parsed workflow, whichever `on:` form it uses. */
function workflowTriggers(workflow: Mapping): string[] {
  const on = workflow.on;
  if (typeof on === "string") return [on];
  if (Array.isArray(on)) return on.map(String);
  if (on !== null && typeof on === "object") return Object.keys(on);
  fail("workflow has no parseable `on:` trigger.");
}

/**
 * A `pull_request_target` workflow runs with the base repository's token and
 * writes the default branch's caches. It must never run pull-request code: no
 * checkout of any ref, no `run:` shell step and no reusable-workflow job (#645).
 * This keeps main-scoped caches (the WebKitGTK .deb cache, rust-cache) from
 * being written by untrusted code.
 */
export function checkPullRequestTargetWorkflow(source: string, label: string): void {
  if (Buffer.byteLength(source) > 1024 * 1024) fail(`${label} exceeds the 1 MiB parsing budget.`);
  let parsed: unknown;
  try { parsed = Bun.YAML.parse(source); }
  catch (error) { fail(`cannot parse ${label}: ${error instanceof Error ? error.message : String(error)}`); }
  finiteGraph(parsed);
  const workflow = mapping(parsed, `${label} (one YAML document)`);
  if (!workflowTriggers(workflow).includes("pull_request_target")) return;
  const jobs = mapping(workflow.jobs, `${label} jobs`);
  for (const [jobName, value] of Object.entries(jobs)) {
    const job = mapping(value, `${label} jobs.${jobName}`);
    if (Object.hasOwn(job, "uses") || !Array.isArray(job.steps)) {
      fail(`${label} jobs.${jobName} under pull_request_target must be concrete steps; a reusable workflow could run pull-request code.`);
    }
    for (const [index, value] of job.steps.entries()) {
      const step = mapping(value, `${label} jobs.${jobName}.steps[${index}]`);
      if (Object.hasOwn(step, "run")) {
        fail(`${label} jobs.${jobName}.steps[${index}] is a run: step under pull_request_target; this secret-bearing trigger must not run shell code.`);
      }
      const identity = actionName(actionRef(step.uses, `${label} jobs.${jobName}.steps[${index}]`));
      if (identity === "actions/checkout" || identity.startsWith("actions/checkout/")) {
        fail(`${label} jobs.${jobName}.steps[${index}] checks out code under pull_request_target; never run pull-request code with the base repository's token and caches.`);
      }
    }
  }
}

/**
 * All CI toolchain installers must select the canonical compiler pin.
 * The action commit and its `with: toolchain` input are separate identities:
 * each update to the reviewed immutable action SHA is a separate security
 * decision, and no job may fall back to runner-installed Rust.
 */
const approvedRustToolchainAction =
  "dtolnay/rust-toolchain@683b588c487a69d01f6c6ddf40f036ff682cc2c8";
const rustToolchainInstallerJobs = new Set([
  "changes", "fmt", "check", "doctest", "linux-gui-smoke",
  "msrv", "deny", "hygiene", "mermaid", "codeql-rust",
]);

function refuseRustupToolchainOverride(env: unknown, label: string): void {
  if (env === undefined) return;
  const values = mapping(env, label);
  if (Object.keys(values).some(name => name.toUpperCase() === "RUSTUP_TOOLCHAIN")) {
    fail(`${label} must not override RUSTUP_TOOLCHAIN; environment overrides outrank rust-toolchain.toml.`);
  }
}

export function checkRustToolchainPins(source: string, toolchainToml: string): void {
  let parsedToolchain: unknown;
  try { parsedToolchain = Bun.TOML.parse(toolchainToml); }
  catch (error) { fail(`cannot parse rust-toolchain.toml: ${error instanceof Error ? error.message : String(error)}`); }
  const toolchain = mapping(mapping(parsedToolchain, "rust-toolchain.toml").toolchain, "rust-toolchain.toml [toolchain]");
  const selected = toolchain.channel;
  if (typeof selected !== "string" || !/^[0-9]+\.[0-9]+\.[0-9]+$/.test(selected)) {
    fail("rust-toolchain.toml [toolchain].channel must select an exact stable X.Y.Z release.");
  }
  let parsed: unknown;
  try { parsed = Bun.YAML.parse(source); }
  catch (error) { fail(`cannot parse workflow YAML: ${error instanceof Error ? error.message : String(error)}`); }
  finiteGraph(parsed);
  const workflow = mapping(parsed, "workflow");
  refuseRustupToolchainOverride(workflow.env, "workflow.env");
  const jobs = mapping(workflow.jobs, "workflow.jobs");
  let pinnedAction: string | undefined;
  const installedJobs = new Set<string>();
  for (const [jobName, value] of Object.entries(jobs)) {
    const job = mapping(value, `jobs.${jobName}`);
    refuseRustupToolchainOverride(job.env, `jobs.${jobName}.env`);
    if (!Array.isArray(job.steps)) fail(`jobs.${jobName} must contain concrete steps.`);
    for (const [index, value] of job.steps.entries()) {
      const step = mapping(value, `jobs.${jobName}.steps[${index}]`);
      refuseRustupToolchainOverride(step.env, `jobs.${jobName}.steps[${index}].env`);
      if (!Object.hasOwn(step, "uses")) continue;
      const label = `jobs.${jobName}.steps[${index}]`;
      const action = actionRef(step.uses, label);
      if (actionName(action) !== "dtolnay/rust-toolchain") continue;
      if (!rustToolchainInstallerJobs.has(jobName) || installedJobs.has(jobName)) {
        fail(`${label} is not the single approved Rust toolchain installer for its job.`);
      }
      // The selected compiler must be installed before any executable work.
      // A skipped or fail-open setup step silently falls back to runner Rust.
      const firstStep = mapping(job.steps[0], `jobs.${jobName}.steps[0]`);
      if (index !== 1 || actionName(actionRef(firstStep.uses, `jobs.${jobName}.steps[0]`)) !== "actions/checkout") {
        fail(`${label} must install Rust immediately after checkout, before any other step.`);
      }
      if (Object.hasOwn(step, "if") || Object.hasOwn(step, "continue-on-error")) {
        fail(`${label} must run unconditionally and refuse installer failures.`);
      }
      if (pinnedAction && action !== pinnedAction) {
        fail(`${label} must use the same reviewed immutable dtolnay/rust-toolchain action SHA as every other job.`);
      }
      pinnedAction = action;
      installedJobs.add(jobName);
      const inputs = mapping(step.with, `${label}.with`);
      if (scalar(inputs.toolchain) !== selected) {
        fail(`${label}.with.toolchain must select Rust ${selected} from rust-toolchain.toml; a stale compiler pin changes cache and MSRV behavior.`);
      }
    }
  }
  for (const jobName of rustToolchainInstallerJobs) {
    if (!installedJobs.has(jobName)) {
      fail(`jobs.${jobName} requires a pinned Rust toolchain installer; runner-default Rust is not admitted.`);
    }
  }
  if (pinnedAction !== approvedRustToolchainAction) {
    fail("all Rust toolchain installers must use the approved immutable action SHA.");
  }
}

function checkPinnedWindowsJust(steps: Mapping[]): void {
  const label = "jobs.check pinned native tools";
  const action = "taiki-e/install-action@b4a0145386adfac90a0e85917a881f5755a52721";
  const installers = steps.filter(step => typeof step.uses === "string" && actionName(step.uses) === "taiki-e/install-action");
  if (installers.length !== 2) fail(`${label} requires exactly two reviewed installer routes.`);
  const windows = "matrix.os == 'windows-latest'";
  const unix = "matrix.os != 'windows-latest'";
  for (const [index, condition, tool] of [[0, unix, "nextest@0.9.149,just@1.58.0"], [1, windows, "nextest@0.9.149"]] as const) {
    const step = installers[index]!;
    exactKeys(step, ["uses", "if", "with"], label);
    if (step.uses !== action || step.if !== condition) fail(`${label} must use the exact reviewed complementary routes.`);
    inputsMatch(mapping(step.with, label), { tool, fallback: "none" }, label);
  }
  const verifyNextest = namedStep(steps, "Verify cargo-nextest 0.9.149");
  exactKeys(verifyNextest, ["name", "shell", "run"], label);
  if (verifyNextest.shell !== "bash" || verifyNextest.run !== "cargo nextest --version | grep -E '^cargo-nextest 0[.]9[.]149 [(]'") {
    fail(`${label} must verify the pinned Nextest version.`);
  }
  const install = namedStep(steps, "Install pinned Windows just 1.58.0");
  const verify = namedStep(steps, "Verify installed Windows just 1.58.0");
  for (const [step, command] of [
    [install, 'pwsh.exe -NoProfile -NonInteractive -File tools/ci_windows_just_unzip.ps1 -Mode Install -CargoBin "$(cygpath -w "$(dirname "$(type -P cargo)")")"'],
    [verify, 'pwsh.exe -NoProfile -NonInteractive -File tools/ci_windows_just_unzip.ps1 -Mode Verify -InstalledPath "$(cygpath -w "$(type -P just)")" -CargoBin "$(cygpath -w "$(dirname "$(type -P cargo)")")"'],
  ] as const) {
    exactKeys(step, ["name", "if", "shell", "run"], label);
    if (step.if !== windows || step.shell !== "bash" || step.run !== "set -euo pipefail\n" + command + "\n") {
      fail(`${label} must execute the reviewed Windows ZIP command.`);
    }
  }
  const ordered = [namedStep(steps, "Ensure cargo bin dir exists"), ...installers, verifyNextest, install, verify, namedStep(steps, "Worktree cache tool provenance test")];
  const first = steps.indexOf(ordered[0]!);
  if (ordered.some((step, index) => steps.indexOf(step) !== first + index)) {
    fail(`${label} must preserve the adjacent installation, verification and consumer sequence.`);
  }
}

/** Validate security effects over parsed workflow objects, never YAML line shapes. */
export function checkWorkflowSecurity(source: string): void {
  if (Buffer.byteLength(source) > 1024 * 1024) fail("workflow exceeds the 1 MiB parsing budget.");
  let parsed: unknown;
  try { parsed = Bun.YAML.parse(source); }
  catch (error) { fail(`cannot parse workflow YAML: ${error instanceof Error ? error.message : String(error)}`); }
  finiteGraph(parsed);
  const workflow = mapping(parsed, "workflow (one YAML document)");
  const jobs = mapping(workflow.jobs, "workflow.jobs");
  if (Object.keys(jobs).length === 0) fail("workflow.jobs must not be empty.");
  const stepsByJob = new Map<string, Mapping[]>();
  let checkouts = 0;
  for (const [jobName, value] of Object.entries(jobs)) {
    const job = mapping(value, `jobs.${jobName}`);
    if (!Array.isArray(job.steps) || job.steps.length === 0 || Object.hasOwn(job, "uses")) {
      fail(`jobs.${jobName} requires a nonempty concrete steps array; opaque/reusable job shapes need a reviewed contract.`);
    }
    const steps = job.steps.map((step, index) => mapping(step, `jobs.${jobName}.steps[${index}]`));
    stepsByJob.set(jobName, steps);
    for (const [index, step] of steps.entries()) {
      const label = `jobs.${jobName}.steps[${index}]`;
      const uses = Object.hasOwn(step, "uses");
      if (uses === Object.hasOwn(step, "run")) fail(`${label} must contain exactly one action or executable run string.`);
      if (!uses) {
        if (typeof step.run !== "string" || !step.run.trim()) fail(`${label}.run must be a nonempty string.`);
        checkAptStepTimeout(step, job, `${label} (${typeof step.name === "string" ? step.name : "unnamed"})`);
        continue;
      }
      const action = actionRef(step.uses, label);
      const identity = actionName(action);
      if (identity === "actions/checkout" || identity.startsWith("actions/checkout/")) {
        checkouts++;
        const inputs = mapping(step.with, `${label}.with`);
        if (scalar(inputs["persist-credentials"]) !== "false") {
          fail(`${label} actions/checkout must set persist-credentials: false; every checkout is checked.`);
        }
      }
    }
  }
  if (checkouts === 0) fail("workflow must contain its audited checkout steps.");
  checkCodeqlJobs(jobs, stepsByJob);
  checkWebkitgtkAptCache(jobs, stepsByJob);
  checkCargoDenyJob(jobs, stepsByJob);
  const nativeChecks = stepsByJob.get("check");
  if (!nativeChecks) fail("the native check job must exist.");
  checkPinnedWindowsJust(nativeChecks);
  const dependencies = stepsByJob.get("dependency-review");
  if (!dependencies) fail("CodeQL and dependency-review jobs must exist.");
  const changes = stepsByJob.get("changes");
  if (!changes) fail("the changes job must exist.");
  namedStep(changes, "Test module import ownership");
  namedStep(changes, "Source budget tool tests");
  const review = requiredAction(dependencies, "Review dependency vulnerabilities", "actions/dependency-review-action", {
    "base-ref": baseRef, "head-ref": headRef, "fail-on-severity": "low",
    "fail-on-scopes": "runtime, development, unknown", "vulnerability-check": "true",
    "license-check": "false", "comment-summary-in-pr": "never", "retry-on-snapshot-warnings": "false",
    "warn-only": "false", "show-openssf-scorecard": "false",
  });
  const metadata = namedStep(dependencies, "Reject incomplete dependency metadata");
  exactKeys(metadata, ["name", "env", "run"], "dependency metadata admission");
  inputsMatch(mapping(metadata.env, "dependency metadata env"), {
    GH_TOKEN: "${{ github.token }}", KELD_DEPENDENCY_REPOSITORY: "${{ github.repository }}",
    KELD_DEPENDENCY_BASE: baseRef, KELD_DEPENDENCY_HEAD: headRef,
  }, "dependency metadata env");
  const commands = typeof metadata.run === "string" ? metadata.run.trim().split(/\r?\n/).map(line => line.trim()) : [];
  const expectedCommands = [
    "tools/dependency_review_metadata.sh test",
    'tools/dependency_review_metadata.sh check "$KELD_DEPENDENCY_REPOSITORY" "$KELD_DEPENDENCY_BASE" "$KELD_DEPENDENCY_HEAD"',
  ];
  if (JSON.stringify(commands) !== JSON.stringify(expectedCommands)) fail("dependency metadata admission must execute its exact checks without wrappers.");
  if (dependencies.indexOf(metadata) >= dependencies.indexOf(review)) fail("metadata admission must precede dependency review.");
}

if (import.meta.main) {
  try {
    const [, , command, root = ".", ...extra] = process.argv;
    if (command !== "check" || extra.length) fail("use ci_workflow_security.ts check [workspace].");
    const workflowSource = readFileSync(resolve(root, ".github/workflows/ci.yml"), "utf8");
    checkWorkflowSecurity(workflowSource);
    checkRustToolchainPins(workflowSource, readFileSync(resolve(root, "rust-toolchain.toml"), "utf8"));
    const workflowsDir = resolve(root, ".github/workflows");
    for (const name of readdirSync(workflowsDir).filter(entry => /\.ya?ml$/.test(entry)).sort()) {
      checkPullRequestTargetWorkflow(readFileSync(resolve(workflowsDir, name), "utf8"), `.github/workflows/${name}`);
    }
    checkWindowsMediaOracle(readFileSync(resolve(root, windowsMediaOracle)));
    checkWindowsJustExtractor(readFileSync(resolve(root, windowsJustExtractor)));
    checkWindowsJustControls(readFileSync(resolve(root, windowsJustControls)));
    console.log("CI workflow security semantics ok");
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exit(1);
  }
}
