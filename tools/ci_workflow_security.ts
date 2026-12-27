import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { createHash } from "node:crypto";

type Mapping = Record<string, unknown>;
const baseRef =
  "${{ github.event.pull_request.base.sha || github.event.before }}";
const headRef = "${{ github.event.pull_request.head.sha || github.sha }}";
const windowsMediaOracle = "crates/keld-wv/tests/windows_media_guard.ps1";
const windowsMediaOracleSha256 =
  "3657f3b87a1f28f7902ba23f74b9492d9194a91b50bd2802ece9ffeab0f6ff47";

function fail(message: string): never {
  throw new Error(`CI-HYGIENE: ${message}`);
}

export function checkWindowsMediaOracle(source: Uint8Array): void {
  const actual = createHash("sha256").update(source).digest("hex");
  if (actual !== windowsMediaOracleSha256) {
    fail(
      `${windowsMediaOracle} changed without updating its reviewed SHA-256 owner; expected ${windowsMediaOracleSha256}, got ${actual}.`,
    );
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
  if (
    value === null ||
    typeof value !== "object" ||
    Array.isArray(value) ||
    ![Object.prototype, null].includes(Object.getPrototypeOf(value))
  ) {
    fail(
      `${label} must be a plain mapping; this workflow shape is not admitted.`,
    );
  }
  return value as Mapping;
}

function scalar(value: unknown): string | undefined {
  return ["string", "boolean", "number"].includes(typeof value)
    ? String(value)
    : undefined;
}

function exactKeys(value: Mapping, keys: string[], label: string): void {
  if (
    Object.keys(value).length !== keys.length ||
    keys.some((key) => !Object.hasOwn(value, key))
  ) {
    fail(
      `${label} must contain only ${keys.join(", ")}; conditions or unknown controls are not admitted.`,
    );
  }
}

function finiteGraph(
  value: unknown,
  active = new Set<object>(),
  seen = new Set<object>(),
  depth = 0,
): void {
  if (value === null || typeof value !== "object") {
    if (
      value !== null &&
      !["string", "number", "boolean"].includes(typeof value)
    )
      fail("unsupported YAML value is not admitted.");
    if (typeof value === "number" && !Number.isFinite(value))
      fail("non-finite YAML numbers are not admitted.");
    return;
  }
  if (active.has(value)) fail("cyclic YAML aliases are not admitted.");
  if (seen.has(value)) return;
  if (depth > 100 || seen.size >= 10000)
    fail("workflow object graph exceeds the bounded validation budget.");
  if (!Array.isArray(value)) mapping(value, "YAML object");
  active.add(value);
  seen.add(value);
  for (const child of Object.values(value))
    finiteGraph(child, active, seen, depth + 1);
  active.delete(value);
}

function actionRef(value: unknown, label: string): string {
  if (
    typeof value !== "string" ||
    (!value.startsWith("./") &&
      !value.startsWith("docker://") &&
      !/^[^\s@]+\/[\w./-]+@[0-9a-f]{40}$/.test(value))
  ) {
    fail(
      `${label} must use an immutable 40-character action SHA or an existing local/container action reference.`,
    );
  }
  return value;
}

function actionName(reference: string): string {
  const [owner = "", repository = "", ...path] = reference
    .split("@", 1)[0]!
    .split("/");
  // GitHub repository identity is case-insensitive; paths within it retain case.
  return [owner.toLowerCase(), repository.toLowerCase(), ...path].join("/");
}

function inputsMatch(
  actual: Mapping,
  expected: Record<string, string>,
  label: string,
): void {
  exactKeys(actual, Object.keys(expected), label);
  for (const [key, expectedValue] of Object.entries(expected)) {
    const value = scalar(actual[key]);
    const matches =
      key === "fail-on-scopes"
        ? value
            ?.split(",")
            .map((scope) => scope.trim())
            .sort()
            .join(",") === "development,runtime,unknown"
        : value === expectedValue;
    if (!matches)
      fail(
        `${label}.${key} must preserve ${expectedValue}; restore the blocking security input.`,
      );
  }
}

function namedStep(steps: Mapping[], name: string): Mapping {
  const matches = steps.filter((step) => step.name === name);
  if (matches.length !== 1)
    fail(`${name} must occur exactly once in its job's actual steps.`);
  return matches[0]!;
}

function requiredAction(
  steps: Mapping[],
  name: string,
  action: string,
  expected: Record<string, string>,
): Mapping {
  const step = namedStep(steps, name);
  exactKeys(step, ["name", "uses", "with"], name);
  if (actionName(actionRef(step.uses, name)) !== action)
    fail(`${name} must execute ${action}.`);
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
    fail(
      `${label} runs apt without step timeout-minutes: ${aptStepTimeoutMinutes}; a hung Ubuntu mirror must fail the step, and a shorter bound fails slow but healthy downloads. Do not retry or continue on error.`,
    );
  }
  const jobMinutes = scalar(job["timeout-minutes"]);
  if (
    jobMinutes !== undefined &&
    !(
      /^[1-9][0-9]*$/.test(jobMinutes) &&
      Number(jobMinutes) > aptStepTimeoutMinutes
    )
  ) {
    fail(
      `${label} runs apt in a job whose timeout-minutes (${jobMinutes}) does not exceed the ${aptStepTimeoutMinutes}-minute apt step bound; raise the job timeout so the step bound is the one that applies.`,
    );
  }
}

/** Jobs that install WebKitGTK on Ubuntu through the verified .deb cache (#645). */
export const webkitgtkAptJobs = ["check", "linux-gui-smoke"] as const;
export const webkitgtkDebCachePath = "~/.cache/keld-webkitgtk-debs";
const webkitgtkKeyOutput = "${{ steps.webkitgtk-apt-key.outputs.key }}";
const webkitgtkCacheHitGuard =
  "steps.webkitgtk-apt-cache.outputs.cache-hit != 'true'";
const b3ProtectedMainCacheSaveCondition =
  "github.event_name == 'push' && github.ref == 'refs/heads/main'";
const b3ProtectedMainCacheSaveIf =
  "${{ github.event_name == 'push' && github.ref == 'refs/heads/main' }}";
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
function checkWebkitgtkAptCache(
  jobs: Mapping,
  stepsByJob: Map<string, Mapping[]>,
): void {
  const owners = new Set<string>(webkitgtkAptJobs);
  for (const [jobName, steps] of stepsByJob) {
    for (const step of steps) {
      const uses = typeof step.uses === "string" ? actionName(step.uses) : "";
      if (
        uses.startsWith("actions/cache") &&
        !(
          owners.has(jobName) &&
          [
            "Restore WebKitGTK .deb cache",
            "Save WebKitGTK .deb cache",
          ].includes(String(step.name))
        )
      ) {
        fail(
          `jobs.${jobName} uses actions/cache outside the WebKitGTK .deb cache steps; apt index lists and other paths must not be cached.`,
        );
      }
    }
  }
  for (const jobName of webkitgtkAptJobs) {
    const steps = stepsByJob.get(jobName);
    if (!steps)
      fail(`jobs.${jobName} must exist with the WebKitGTK .deb cache steps.`);
    const job = mapping(jobs[jobName], `jobs.${jobName}`);
    const env = mapping(job.env, `jobs.${jobName}.env`);
    const packages = scalar(env.KELD_WEBKITGTK_PACKAGES);
    if (
      !packages ||
      !/^[a-z0-9][a-z0-9.+-]*( [a-z0-9][a-z0-9.+-]*)*$/.test(packages)
    ) {
      fail(
        `jobs.${jobName}.env.KELD_WEBKITGTK_PACKAGES must list the exact WebKitGTK packages, the one source for the cache key and the install.`,
      );
    }
    const key = namedStep(steps, "Resolve WebKitGTK apt cache key");
    const restore = namedStep(steps, "Restore WebKitGTK .deb cache");
    const install = steps.find(
      (step) => typeof step.run === "string" && aptInvocation.test(step.run),
    );
    const save = namedStep(steps, "Save WebKitGTK .deb cache");
    if (!install)
      fail(
        `jobs.${jobName} must install WebKitGTK through tools/ci_webkitgtk_apt.sh install.`,
      );
    const condition = key.if;
    for (const [step, keys] of [
      [key, ["name", "id", "run"]],
      [restore, ["name", "id", "timeout-minutes", "env", "uses", "with"]],
      [install, ["name", "timeout-minutes", "run"]],
    ] as const) {
      exactKeys(
        step,
        condition === undefined ? [...keys] : [...keys, "if"],
        `jobs.${jobName} ${String(step.name)}`,
      );
      if (step.if !== condition)
        fail(
          `jobs.${jobName} ${String(step.name)} must share the key step's condition, so the cache and the install apply to the same legs.`,
        );
    }
    if (
      key.id !== "webkitgtk-apt-key" ||
      String(key.run).trim() !==
        'tools/ci_webkitgtk_apt.sh key >> "$GITHUB_OUTPUT"'
    ) {
      fail(
        `jobs.${jobName} must resolve the cache key with exactly \`tools/ci_webkitgtk_apt.sh key >> "$GITHUB_OUTPUT"\` (id webkitgtk-apt-key): the runner image plus the exact package list.`,
      );
    }
    if (
      String(install.run).trim() !==
      `tools/ci_webkitgtk_apt.sh install ${webkitgtkDebCachePath}`
    ) {
      fail(
        `jobs.${jobName} must install with exactly \`tools/ci_webkitgtk_apt.sh install ${webkitgtkDebCachePath}\`, which still runs apt-get update and verifies every cached .deb against the signed indexes.`,
      );
    }
    for (const [step, action, id] of [
      [restore, "actions/cache/restore", "webkitgtk-apt-cache"],
      [save, "actions/cache/save", undefined],
    ] as const) {
      if (
        actionName(actionRef(step.uses, String(step.name))) !== action ||
        (id !== undefined && step.id !== id)
      ) {
        fail(
          `jobs.${jobName} ${String(step.name)} must use ${action}${id ? ` with id ${id}` : ""}.`,
        );
      }
      inputsMatch(
        mapping(step.with, `${String(step.name)}.with`),
        { path: webkitgtkDebCachePath, key: webkitgtkKeyOutput },
        `jobs.${jobName} ${String(step.name)}`,
      );
    }
    exactKeys(
      save,
      ["name", "if", "timeout-minutes", "uses", "with"],
      `jobs.${jobName} Save WebKitGTK .deb cache`,
    );
    for (const step of [restore, save]) {
      if (
        scalar(step["timeout-minutes"]) !==
        String(webkitgtkCacheStepTimeoutMinutes)
      ) {
        fail(
          `jobs.${jobName} ${String(step.name)} must set timeout-minutes: ${webkitgtkCacheStepTimeoutMinutes}; a stuck cache service must not hold the job.`,
        );
      }
    }
    inputsMatch(
      mapping(restore.env, `jobs.${jobName} Restore WebKitGTK .deb cache env`),
      {
        SEGMENT_DOWNLOAD_TIMEOUT_MINS: String(
          webkitgtkCacheSegmentTimeoutMinutes,
        ),
      },
      `jobs.${jobName} Restore WebKitGTK .deb cache env (a stuck download must abort as a miss before the step bound)`,
    );
    const saveIf = `${
      condition === undefined
        ? webkitgtkCacheHitGuard
        : `${String(condition)} && ${webkitgtkCacheHitGuard}`
    } && ${b3ProtectedMainCacheSaveCondition}`;
    if (save.if !== saveIf)
      fail(
        `jobs.${jobName} Save WebKitGTK .deb cache must run only on a miss; B3 WebKitGTK cache save must require trusted protected-main push: \`if: ${saveIf}\`.`,
      );
    const order = [key, restore, install, save].map((step) =>
      steps.indexOf(step),
    );
    if (order.some((index, i) => i > 0 && index <= order[i - 1]!)) {
      fail(
        `jobs.${jobName} must order the WebKitGTK cache steps key, restore, install, save.`,
      );
    }
  }
}

/** B3: only protected-main push may save any reviewed Cargo build cache. */
function checkB3RustCacheWritePolicy(stepsByJob: Map<string, Mapping[]>): void {
  const owners = new Set(["check", "windows-media", "linux-gui-smoke", "deny"]);
  const withFailureCache = new Set([
    "check",
    "windows-media",
    "linux-gui-smoke",
  ]);
  for (const [jobName, steps] of stepsByJob) {
    const caches = steps.filter(
      (step) =>
        typeof step.uses === "string" &&
        actionName(step.uses).startsWith("swatinem/rust-cache"),
    );
    if (jobName === "macos-gui") {
      const label = "Mac GUI must use the read-only check cache";
      if (caches.length !== 1) fail(label);
      exactKeys(caches[0]!, ["uses", "with"], label);
      inputsMatch(
        mapping(caches[0]!.with, label),
        { "shared-key": "check", "save-if": "false" },
        label,
      );
      continue;
    }
    if (jobName === "macos-router") {
      const label = "B3 macOS docs-only Cargo cache";
      if (caches.length !== 1) fail(label + " must appear exactly once.");
      const cache = caches[0]!;
      exactKeys(cache, ["uses", "if", "with"], label);
      if (
        cache.uses !==
          "Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0" ||
        cache.if !==
          "needs.changes.outputs.doctest == 'true' && !contains(fromJSON(needs.changes.outputs.check_os || '[]'), 'macos-latest')"
      ) {
        fail(
          label +
            " must use the pinned action and exact native fallback condition.",
        );
      }
      inputsMatch(
        mapping(cache.with, label + " inputs"),
        {
          key: "docs-only-fallback-v1",
          "cache-bin": "false",
          "save-if": b3ProtectedMainCacheSaveIf,
        },
        label +
          " must use the dedicated key, no cached binaries, and protected-main-only writes",
      );
      continue;
    }
    if (!owners.has(jobName) && caches.length > 0)
      fail(`B3 Cargo cache action not approved in job ${jobName}.`);
    if (owners.has(jobName) && caches.length !== 1)
      fail(
        `B3 Cargo cache action must appear exactly once in its reviewed job ${jobName}.`,
      );
    if (!owners.has(jobName)) continue;
    const cache = caches[0]!;
    exactKeys(
      cache,
      ["uses", "with"],
      `B3 Cargo cache save must require trusted protected-main push in ${jobName}`,
    );
    inputsMatch(
      mapping(cache.with, `jobs.${jobName} B3 Cargo cache inputs`),
      withFailureCache.has(jobName)
        ? {
            "save-if": b3ProtectedMainCacheSaveIf,
            "cache-on-failure": "true",
          }
        : { "save-if": b3ProtectedMainCacheSaveIf },
      `B3 Cargo cache save must require trusted protected-main push in ${jobName}`,
    );
  }
}

const reviewedMacosRouterInstallerIf =
  "needs.changes.outputs.rust == 'true' && contains(fromJSON(needs.changes.outputs.check_os || '[]'), 'macos-latest')";

/** B3: the pinned setup-bun post hook must not save on PR or untrusted pushes. */
function checkB3BunCachePolicy(stepsByJob: Map<string, Mapping[]>): void {
  const bunOwners = new Set([
    "check",
    "bun-test",
    "hygiene",
    "macos-gui",
    "macos-router",
  ]);
  const noCacheForUntrustedEvents =
    "${{ github.event_name != 'push' || github.ref != 'refs/heads/main' }}";
  for (const [jobName, steps] of stepsByJob) {
    const bunActions = steps.filter(
      (step) =>
        typeof step.uses === "string" &&
        actionName(step.uses) === "oven-sh/setup-bun",
    );
    if (!bunOwners.has(jobName) && bunActions.length > 0) {
      fail(`B3 Bun cache action not approved in job ${jobName}.`);
    }
    if (!bunOwners.has(jobName)) continue;
    if (bunActions.length !== 1) {
      fail(`B3 Bun cache setup must appear exactly once in ${jobName}.`);
    }
    const bunSetup = bunActions[0]!;
    const isMacosRouter = jobName === "macos-router";
    exactKeys(
      bunSetup,
      isMacosRouter ? ["uses", "if", "with"] : ["uses", "with"],
      "B3 Bun cache must be disabled outside protected-main pushes",
    );
    if (
      bunSetup.uses !==
      "oven-sh/setup-bun@0c5077e51419868618aeaa5fe8019c62421857d6"
    ) {
      fail("B3 Bun cache action must use the reviewed immutable SHA.");
    }
    inputsMatch(
      mapping(bunSetup.with, `jobs.${jobName} Bun setup inputs`),
      {
        "bun-version": "1.5.0",
        "no-cache":
          jobName === "macos-gui" || jobName === "macos-router"
            ? "true"
            : noCacheForUntrustedEvents,
      },
      "B3 Bun cache must be disabled outside protected-main pushes",
    );
  }
}

/** GH-502: the installed-package oracle must run on one pinned, uncached Node. */
function checkGH502NodeOracle(
  jobs: Mapping,
  stepsByJob: Map<string, Mapping[]>,
): void {
  const label = "GH502 Node oracle";
  const bunAction =
    "oven-sh/setup-bun@0c5077e51419868618aeaa5fe8019c62421857d6";
  const nodeAction =
    "actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce";
  for (const [jobName, steps] of stepsByJob) {
    const nodeSteps = steps.filter(
      (step) =>
        typeof step.uses === "string" &&
        actionName(step.uses) === "actions/setup-node",
    );
    if (jobName !== "bun-test") {
      if (nodeSteps.length) {
        fail(`${label} must not run outside the reviewed bun-test lane.`);
      }
      continue;
    }
    if (nodeSteps.length !== 1) {
      fail(`${label} setup must appear exactly once in bun-test.`);
    }
    const nodeStep = nodeSteps[0]!;
    exactKeys(nodeStep, ["uses", "with"], label);
    if (nodeStep.uses !== nodeAction) {
      fail(`${label} must use the exact reviewed setup-node action SHA.`);
    }
    inputsMatch(
      mapping(nodeStep.with, `${label} inputs`),
      {
        "node-version": "26.10.0",
        "check-latest": "false",
        "package-manager-cache": "false",
      },
      label,
    );
    const index = steps.indexOf(nodeStep);
    if (
      index < 1 ||
      steps[index - 1]?.uses !== bunAction ||
      steps[index + 1]?.name !== "frozen install, typecheck, and bun test"
    ) {
      fail(
        `${label} must run immediately after pinned Bun setup and before the installed-package oracle.`,
      );
    }
  }
  // The Node setup is not an oracle if the next named step is replaced by a
  // no-op, made conditional, or given NODE_OPTIONS/PATH from an extra job env.
  // Freeze both the selected lane's routing and its complete parsed executable
  // inventory, not just the immediate neighbors' action/name fields.
  const bunJob = mapping(jobs["bun-test"], "jobs.bun-test");
  exactKeys(
    bunJob,
    ["name", "runs-on", "timeout-minutes", "needs", "strategy", "if", "steps"],
    label,
  );
  if (
    bunJob.name !== "bun test (TypeScript, ${{ matrix.os }})" ||
    bunJob["runs-on"] !== "${{ matrix.os }}" ||
    scalar(bunJob["timeout-minutes"]) !== "10" ||
    bunJob.needs !== "changes" ||
    bunJob.if !== "needs.changes.outputs.ts == 'true'"
  ) {
    fail(`${label} must retain its reviewed runner, router and timeout.`);
  }
  const strategy = mapping(bunJob.strategy, `${label} strategy`);
  exactKeys(strategy, ["fail-fast", "matrix"], label);
  const matrix = mapping(strategy.matrix, `${label} platform matrix`);
  exactKeys(matrix, ["os"], label);
  if (
    strategy["fail-fast"] !== false ||
    !Array.isArray(matrix.os) ||
    JSON.stringify(matrix.os) !==
      JSON.stringify(["ubuntu-latest", "macos-latest", "windows-latest"])
  ) {
    fail(`${label} must run its complete reviewed three-platform matrix.`);
  }
  const reviewedBunTestStepsSha256 =
    "499ceb55a2173e3f74a6f547f01ea5e7f592a8bc73788699d88b67be7596bdb8";
  const bunSteps = stepsByJob.get("bun-test");
  if (
    !bunSteps ||
    createHash("sha256").update(JSON.stringify(bunSteps)).digest("hex") !==
      reviewedBunTestStepsSha256
  ) {
    fail(
      `${label} must preserve the full reviewed Bun test-step inventory, commands, environment and ordering.`,
    );
  }
}

/** The CodeQL languages, each analysed by its own job `codeql-<language>`. */
export const codeqlLanguages = [
  "rust",
  "javascript-typescript",
  "actions",
] as const;

// Both actions must use the same *reviewed* immutable revision. Merely
// requiring equal 40-hex SHAs would allow all six init/analyze uses to drift
// together to an unreviewed action while the security admission stays green.
const approvedCodeqlActionSha = "536ab0cf61cdc964bbc218ac93b5274e7c297b2c"; // v4.39.7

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
function checkCodeqlJobs(
  jobs: Mapping,
  stepsByJob: Map<string, Mapping[]>,
): void {
  const owners = new Set<string>(
    codeqlLanguages.map((language) => `codeql-${language}`),
  );
  for (const [jobName, steps] of stepsByJob) {
    if (owners.has(jobName)) continue;
    if (
      steps.some(
        (step) =>
          typeof step.uses === "string" &&
          actionName(step.uses).startsWith("github/codeql-action/"),
      )
    ) {
      fail(
        `jobs.${jobName} runs CodeQL outside the per-language jobs; restore one codeql-<language> job per scan category.`,
      );
    }
  }
  for (const language of codeqlLanguages) {
    const jobName = `codeql-${language}`;
    const steps = stepsByJob.get(jobName);
    if (!steps)
      fail(
        `CodeQL job ${jobName} must exist; rust, javascript-typescript and actions each need their scan category.`,
      );
    const job = mapping(jobs[jobName], `jobs.${jobName}`);
    inputsMatch(
      mapping(job.permissions, "CodeQL job permissions"),
      {
        contents: "read",
        "security-events": "write",
      },
      "CodeQL job permissions",
    );
    if (Object.hasOwn(job, "strategy"))
      fail(
        `CodeQL job ${jobName} must not set strategy; one job analyses exactly one language.`,
      );
    if (Object.hasOwn(job, "continue-on-error"))
      fail(`CodeQL job ${jobName} must fail on analyzer errors.`);
    if (scalar(job["runs-on"]) !== "ubuntu-latest") {
      fail("CodeQL job runner must remain the reviewed hosted Ubuntu runner.");
    }
    const needs =
      Array.isArray(job.needs) && job.needs.length === 1
        ? job.needs[0]
        : job.needs;
    if (needs !== "changes" || job.if !== codeqlRoute(language)) {
      fail(
        `CodeQL job ${jobName} must need changes and run only on \`${codeqlRoute(language)}\`; the router owns push and fallback selection.`,
      );
    }
    const init = requiredAction(
      steps,
      "Initialize CodeQL",
      "github/codeql-action/init",
      {
        languages: language,
        "build-mode": "none",
      },
    );
    const analyze = requiredAction(
      steps,
      "Analyze and upload CodeQL results",
      "github/codeql-action/analyze",
      {
        category: `/language:${language}`,
        upload: "always",
        "skip-queries": "false",
        "wait-for-processing": "true",
      },
    );
    if (
      String(init.uses).split("@")[1] !== String(analyze.uses).split("@")[1]
    ) {
      fail("CodeQL init and analyze must use the same pinned commit.");
    }
    if (String(init.uses).split("@")[1] !== approvedCodeqlActionSha) {
      fail("CodeQL init and analyze must use the reviewed pinned commit.");
    }
    if (steps.indexOf(init) >= steps.indexOf(analyze))
      fail("CodeQL initialization must precede analysis.");
    if (language === "rust") {
      const prepare = "Prepare macOS analysis target";
      directRunStep(
        steps,
        prepare,
        [
          "rustup target add aarch64-apple-darwin",
          "echo 'CODEQL_EXTRACTOR_RUST_OPTION_CARGO_TARGET=aarch64-apple-darwin' >> \"$GITHUB_ENV\"",
          "",
        ].join("\n"),
        "CodeQL Rust macOS analysis target",
      );
      if (steps.indexOf(namedStep(steps, prepare)) >= steps.indexOf(init)) {
        fail("CodeQL Rust macOS analysis target must precede initialization.");
      }
    }
    if (
      ["env", "defaults", "container", "services"].some((key) =>
        Object.hasOwn(job, key),
      )
    ) {
      fail(
        "CodeQL job environment must not override shell, PATH, BASH_ENV, container, or services.",
      );
    }
    if (
      job.name !== `CodeQL (${language})` ||
      scalar(job["timeout-minutes"]) !== "30"
    ) {
      fail(
        "CodeQL job execution context must preserve the reviewed name and deadline.",
      );
    }
    exactKeys(
      job,
      [
        "name",
        "runs-on",
        "timeout-minutes",
        "needs",
        "if",
        "permissions",
        "steps",
      ],
      "CodeQL job executable context",
    );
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
export const cargoDenyArchiveSha256 =
  "9f12ed4c49936e09b48bf862b595cde2fe64fcbd9d74dfacac6131ca824c8d5f";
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
  [
    "cargo-deny check",
    `${cargoDenyBinary} --log-level warn --manifest-path ./Cargo.toml --all-features check`,
  ],
  [
    "Updater helper edge set (KEL-53 T4d S9c)",
    `${cargoDenyBinary} --log-level warn --manifest-path crates/keld-updater-helper/Cargo.toml --all-features --config crates/keld-updater-helper/deny.toml check bans`,
  ],
] as const;
/**
 * The deny job's exact steps, in order: three setup actions (none of them a Docker
 * action), the verified install, then both policy runs. No other step may sit between
 * the install and the runs, where it could replace the verified binary.
 */
const cargoDenyJobSequence = [
  "actions/checkout",
  "dtolnay/rust-toolchain",
  "swatinem/rust-cache",
  cargoDenyInstallStep,
  ...cargoDenyChecks.map(([name]) => name),
];
/** Job keys that can change what the verified binary runs (`BASH_ENV`, a default shell) or pull an image. */
const cargoDenyForbiddenJobKeys = ["env", "defaults", "container", "services"];

function runLines(step: Mapping): string[] {
  return typeof step.run === "string"
    ? step.run
        .trim()
        .split(/\r?\n/)
        .map((line) => line.trim())
    : [];
}

/** The deny job: one verified install, then both policy runs, unconditional and unwrapped. */
function checkCargoDenyJob(
  jobs: Mapping,
  stepsByJob: Map<string, Mapping[]>,
): void {
  const steps = stepsByJob.get("deny");
  if (!steps)
    fail(
      "jobs.deny must exist; cargo-deny owns the Cargo advisory, ban, license and source policy.",
    );
  const job = mapping(jobs.deny, "jobs.deny");
  const forbidden = cargoDenyForbiddenJobKeys.filter((key) =>
    Object.hasOwn(job, key),
  );
  if (forbidden.length) {
    fail(
      `jobs.deny must not set ${forbidden.join(", ")}: job environment or defaults (BASH_ENV, a shell) can change what the verified binary runs, and a container or service pulls an image.`,
    );
  }
  const sequence = steps.map((step) =>
    Object.hasOwn(step, "uses")
      ? actionName(String(step.uses))
      : String(step.name),
  );
  if (JSON.stringify(sequence) !== JSON.stringify(cargoDenyJobSequence)) {
    fail(
      `jobs.deny must run exactly ${cargoDenyJobSequence.join(", ")}, in that order: no Docker action such as EmbarkStudios/cargo-deny-action (#676), and no other step that could replace the verified binary before it runs.`,
    );
  }
  inputsMatch(
    mapping(steps[0]!.with, "jobs.deny checkout.with"),
    { "persist-credentials": "false" },
    "jobs.deny checkout (the policy reads the event's own tree)",
  );
  const [install, ...checks] = steps.slice(3);
  exactKeys(install!, ["name", "run"], cargoDenyInstallStep);
  if (
    JSON.stringify(runLines(install!)) !==
    JSON.stringify(cargoDenyInstallCommands)
  ) {
    fail(
      `${cargoDenyInstallStep} must download release ${cargoDenyVersion} from its GitHub release URL and pass \`sha256sum -c\` against ${cargoDenyArchiveSha256} before extracting it; an unpinned version, a missing or different checksum, or a wrapper is not admitted.`,
    );
  }
  for (const [index, [name, command]] of cargoDenyChecks.entries()) {
    const check = checks[index]!;
    exactKeys(check, ["name", "run"], name);
    if (JSON.stringify(runLines(check)) !== JSON.stringify([command])) {
      fail(
        `${name} must run exactly \`${command}\`: the verified binary with the reviewed policy arguments, and no wrapper or suppression.`,
      );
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
export function checkPullRequestTargetWorkflow(
  source: string,
  label: string,
): void {
  if (Buffer.byteLength(source) > 1024 * 1024)
    fail(`${label} exceeds the 1 MiB parsing budget.`);
  let parsed: unknown;
  try {
    parsed = Bun.YAML.parse(source);
  } catch (error) {
    fail(
      `cannot parse ${label}: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
  finiteGraph(parsed);
  const workflow = mapping(parsed, `${label} (one YAML document)`);
  if (!workflowTriggers(workflow).includes("pull_request_target")) return;
  // This event has access to default-branch token/caches. Even an otherwise
  // harmless workflow must not acquire an unreviewed write-capable cache mode.
  if (Object.hasOwn(workflow, "cache-mode")) {
    fail(
      `${label} pull_request_target workflow must not override cache-mode; write-capable cache policy is forbidden.`,
    );
  }
  const jobs = mapping(workflow.jobs, `${label} jobs`);
  for (const [jobName, value] of Object.entries(jobs)) {
    const job = mapping(value, `${label} jobs.${jobName}`);
    if (Object.hasOwn(job, "cache-mode")) {
      fail(
        `${label} jobs.${jobName} under pull_request_target must not override cache-mode.`,
      );
    }
    if (Object.hasOwn(job, "uses") || !Array.isArray(job.steps)) {
      fail(
        `${label} jobs.${jobName} under pull_request_target must be concrete steps; a reusable workflow could run pull-request code.`,
      );
    }
    for (const [index, value] of job.steps.entries()) {
      const step = mapping(value, `${label} jobs.${jobName}.steps[${index}]`);
      if (Object.hasOwn(step, "run")) {
        fail(
          `${label} jobs.${jobName}.steps[${index}] is a run: step under pull_request_target; this secret-bearing trigger must not run shell code.`,
        );
      }
      const identity = actionName(
        actionRef(step.uses, `${label} jobs.${jobName}.steps[${index}]`),
      );
      if (
        identity === "actions/checkout" ||
        identity.startsWith("actions/checkout/")
      ) {
        fail(
          `${label} jobs.${jobName}.steps[${index}] checks out code under pull_request_target; never run pull-request code with the base repository's token and caches.`,
        );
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
  "dtolnay/rust-toolchain@d915a31d3cb64096b97269d1c7dd6373c82e7d31";
const rustToolchainInstallerJobs = new Set([
  "changes",
  "router-contracts",
  "fmt",
  "check",
  "macos-gui",
  "macos-router",
  "windows-media",
  "linux-gui-smoke",
  "deny",
  "hygiene",
  "mermaid",
  "codeql-rust",
]);

// The required-result command consumes these bindings in the documented
// 36-argument order. Keep the environment and complete shell script bound to
// one reviewed contract: injected BASH_ENV/PATH or a prepended exit 0 must fail.
const reviewedRequiredResultBindings: Record<string, string> = {
  KELD_RESULT_CHANGES: "${{ needs.changes.result }}",
  KELD_RESULT_FMT: "${{ needs.fmt.result }}",
  KELD_RESULT_CHECK: "${{ needs.check.result }}",
  KELD_RESULT_BUN: "${{ needs['bun-test'].result }}",
  KELD_RESULT_GUI: "${{ needs['linux-gui-smoke'].result }}",
  KELD_RESULT_MSRV: "${{ needs.check.result }}",
  KELD_RESULT_DENY: "${{ needs.deny.result }}",
  KELD_RESULT_SECRETS: "${{ needs.secrets.result }}",
  KELD_RESULT_HYGIENE: "${{ needs.hygiene.result }}",
  KELD_RESULT_MERMAID: "${{ needs.mermaid.result }}",
  KELD_ROUTE_RUST: "${{ needs.changes.outputs.rust }}",
  KELD_ROUTE_TS: "${{ needs.changes.outputs.ts }}",
  KELD_ROUTE_GUI: "${{ needs.changes.outputs.gui }}",
  KELD_ROUTE_MSRV: "${{ needs.changes.outputs.msrv }}",
  KELD_ROUTE_DENY: "${{ needs.changes.outputs.deny }}",
  KELD_ROUTE_HYGIENE: "${{ needs.changes.outputs.hygiene }}",
  KELD_ROUTE_DOCS: "${{ needs.changes.outputs.docs }}",
  KELD_ROUTE_MERMAID: "${{ needs.changes.outputs.mermaid }}",
  KELD_RESULT_CODEQL_RUST: "${{ needs['codeql-rust'].result }}",
  KELD_RESULT_CODEQL_JAVASCRIPT_TYPESCRIPT:
    "${{ needs['codeql-javascript-typescript'].result }}",
  KELD_RESULT_CODEQL_ACTIONS: "${{ needs['codeql-actions'].result }}",
  KELD_ROUTE_CODEQL_RUST: "${{ needs.changes.outputs.codeql_rust }}",
  KELD_ROUTE_CODEQL_JAVASCRIPT_TYPESCRIPT:
    "${{ needs.changes.outputs.codeql_javascript_typescript }}",
  KELD_ROUTE_CODEQL_ACTIONS: "${{ needs.changes.outputs.codeql_actions }}",
  KELD_RESULT_DEPENDENCY_REVIEW: "${{ needs['dependency-review'].result }}",
  KELD_RESULT_WORKSPACE: "${{ needs['workspace-contracts'].result }}",
  KELD_ROUTE_WORKSPACE: "${{ needs.changes.outputs.workspace }}",
  KELD_EVENT_NAME: "${{ github.event_name }}",
  KELD_ROUTE_RUST_DOCUMENTATION_ONLY:
    "${{ needs.changes.outputs.rust_documentation_only }}",
  KELD_ROUTE_CHECK_OS: "${{ needs.changes.outputs.check_os }}",
  KELD_RESULT_DOCTEST: "${{ needs.check.result }}",
  KELD_ROUTE_DOCTEST: "${{ needs.changes.outputs.doctest }}",
  KELD_RESULT_MEDIA: "${{ needs['windows-media'].result }}",
  KELD_ROUTE_MEDIA:
    "${{ needs.changes.outputs.rust == 'true' && contains(needs.changes.outputs.packages, 'keld-wv') }}",
  KELD_RESULT_ROUTER_CONTRACTS: "${{ needs['router-contracts'].result }}",
  KELD_ROUTE_RUSTFMT: "${{ needs.changes.outputs.rustfmt }}",
};

const reviewedRequiredResultNames = Object.keys(reviewedRequiredResultBindings);
const reviewedRequiredMacosBindings = {
  KELD_MACOS_PACKAGES: "${{ needs.changes.outputs.packages }}",
  KELD_RESULT_MACOS_GUI: "${{ needs['macos-gui'].result }}",
  KELD_RESULT_MACOS_ROUTER: "${{ needs['macos-router'].result }}",
  KELD_MACOS_INVENTORY_1: "${{ needs['macos-gui'].outputs.inventory_1 }}",
  KELD_MACOS_INVENTORY_2: "${{ needs['macos-gui'].outputs.inventory_2 }}",
  KELD_MACOS_INVENTORY_3: "${{ needs['macos-gui'].outputs.inventory_3 }}",
};
const reviewedRequiredMacosRun =
  'tools/ci_required.sh check-macos "$KELD_ROUTE_RUST" "$KELD_ROUTE_CHECK_OS" "$KELD_MACOS_PACKAGES" "$KELD_RESULT_MACOS_GUI" "$KELD_RESULT_MACOS_ROUTER" "$KELD_MACOS_INVENTORY_1" "$KELD_MACOS_INVENTORY_2" "$KELD_MACOS_INVENTORY_3" "$KELD_ROUTE_WORKSPACE" "$KELD_ROUTE_DOCTEST"';
const reviewedRequiredRun =
  [
    "tools/ci_required.sh test",
    "tools/ci_required.sh check \\",
    ...reviewedRequiredResultNames.map(
      (name, index) =>
        '  "$' +
        name +
        '"' +
        (index + 1 === reviewedRequiredResultNames.length ? "" : " \\"),
    ),
    reviewedRequiredMacosRun,
  ].join("\n") + "\n";

function refuseRustupToolchainOverride(env: unknown, label: string): void {
  if (env === undefined) return;
  const values = mapping(env, label);
  if (
    Object.keys(values).some(
      (name) => name.toUpperCase() === "RUSTUP_TOOLCHAIN",
    )
  ) {
    fail(
      `${label} must not override RUSTUP_TOOLCHAIN; environment overrides outrank rust-toolchain.toml.`,
    );
  }
}

/**
 * A run step can shadow the pin for itself and every later step without an
 * `env:` key: by exporting RUSTUP_TOOLCHAIN (inline or via $GITHUB_ENV), or
 * through a Rustup default or directory override. Explicit `cargo +<version>`
 * and `rustup toolchain install` stay admitted: they name their compiler at
 * the call site (the MSRV job) and change nothing for other commands.
 */
function refuseRustupRunOverride(run: unknown, label: string): void {
  if (run === undefined) return;
  const text = scalar(run);
  if (text === undefined) fail(`${label} must be a scalar shell script.`);
  // Bash removes line continuations, unquoted escapes and quote delimiters
  // before resolving command names. Inspect that conservative spelling too:
  // quoted "override" and RUSTUP_\\<newline>TOOLCHAIN must not evade the pin.
  const joined = text
    .replace(/\\\r?\n/g, "")
    .replace(/\\(?=[A-Za-z_])/g, "")
    .replace(/['"]/g, "");
  if (/RUSTUP_TOOLCHAIN/i.test(joined)) {
    fail(
      `${label} must not set RUSTUP_TOOLCHAIN; environment overrides outrank rust-toolchain.toml.`,
    );
  }
  if (/\brustup(?:[ \t]+-\S+)*[ \t]+(?:default|override)\b/.test(joined)) {
    fail(
      `${label} must not change the Rustup default or directory override; either outranks or replaces the pinned toolchain.`,
    );
  }
}

function refuseInheritedCustomShell(owner: Mapping, label: string): void {
  if (!Object.hasOwn(owner, "defaults")) return;
  const defaults = mapping(owner.defaults, `${label}.defaults`);
  if (Object.hasOwn(defaults, "run")) {
    const run = mapping(defaults.run, `${label}.defaults.run`);
    if (Object.hasOwn(run, "shell")) {
      fail(
        `${label} must not set defaults.run.shell; an inherited custom shell can hide failed required gates.`,
      );
    }
    if (Object.hasOwn(run, "working-directory")) {
      fail(
        `${label} must not set defaults.run.working-directory; a redirected relative script can bypass the reviewed CI gate.`,
      );
    }
  }
  // The current workflow has no defaults. Admit no other inherited execution
  // settings, even if a future syntax adds more than shell/working-directory.
  fail(
    `${label} must not set defaults; executable CI commands require their reviewed execution context.`,
  );
}

/** Preserve the branch-protection entry points and the default token scope. */
function checkWorkflowAdmission(workflow: Mapping): void {
  const events = workflow.on;
  if (events === null || typeof events !== "object" || Array.isArray(events)) {
    fail(
      "CI workflow must run on main pushes and all pull requests without filters.",
    );
  }
  const triggers = mapping(events, "workflow.on");
  const push = triggers.push;
  if (push === null || typeof push !== "object" || Array.isArray(push)) {
    fail(
      "CI workflow must run on main pushes and all pull requests without filters.",
    );
  }
  const pushTrigger = mapping(push, "workflow.on.push");
  if (
    Object.keys(triggers).length !== 2 ||
    !Object.hasOwn(triggers, "push") ||
    !Object.hasOwn(triggers, "pull_request") ||
    triggers.pull_request !== null ||
    Object.keys(pushTrigger).length !== 1 ||
    !Object.hasOwn(pushTrigger, "branches") ||
    !Array.isArray(pushTrigger.branches) ||
    pushTrigger.branches.length !== 1 ||
    pushTrigger.branches[0] !== "main"
  ) {
    fail(
      "CI workflow must run on main pushes and all pull requests without filters.",
    );
  }

  const rawPermissions = workflow.permissions;
  if (
    rawPermissions === null ||
    typeof rawPermissions !== "object" ||
    Array.isArray(rawPermissions)
  ) {
    fail("CI workflow permissions must remain read-only.");
  }
  const permissions = mapping(rawPermissions, "workflow.permissions");
  if (
    Object.keys(permissions).length !== 1 ||
    permissions.contents !== "read"
  ) {
    fail("CI workflow permissions must remain read-only.");
  }
  // The required-result script inherits workflow-level environment variables.
  // An extra BASH_ENV, PATH or shell option can bypass an otherwise exact run
  // step. Bind the three existing global settings and refuse all other inputs.
  inputsMatch(
    mapping(workflow.env, "CI workflow environment"),
    {
      CARGO_TERM_COLOR: "always",
      RUST_BACKTRACE: "1",
      CARGO_INCREMENTAL: "0",
    },
    "CI workflow environment",
  );
}

function directRunStep(
  steps: Mapping[],
  name: string,
  expectedRun: string,
  label: string,
): void {
  const step = namedStep(steps, name);
  // No condition, custom shell, or failure-tolerant wrapper may shadow this
  // literal, reviewed test invocation.
  if (
    Object.keys(step).length !== 2 ||
    !Object.hasOwn(step, "name") ||
    !Object.hasOwn(step, "run") ||
    step.run !== expectedRun
  ) {
    fail(
      `${label} must execute exactly, with no skip or failure-swallowing controls.`,
    );
  }
}

export function checkRustToolchainPins(
  source: string,
  toolchainToml: string,
): void {
  let parsedToolchain: unknown;
  try {
    parsedToolchain = Bun.TOML.parse(toolchainToml);
  } catch (error) {
    fail(
      `cannot parse rust-toolchain.toml: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
  const toolchain = mapping(
    mapping(parsedToolchain, "rust-toolchain.toml").toolchain,
    "rust-toolchain.toml [toolchain]",
  );
  const selected = toolchain.channel;
  if (
    typeof selected !== "string" ||
    !/^[0-9]+\.[0-9]+\.[0-9]+$/.test(selected)
  ) {
    fail(
      "rust-toolchain.toml [toolchain].channel must select an exact stable X.Y.Z release.",
    );
  }
  let parsed: unknown;
  try {
    parsed = Bun.YAML.parse(source);
  } catch (error) {
    fail(
      `cannot parse workflow YAML: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
  finiteGraph(parsed);
  const workflow = mapping(parsed, "workflow");
  refuseRustupToolchainOverride(workflow.env, "workflow.env");
  const jobs = mapping(workflow.jobs, "workflow.jobs");
  let pinnedAction: string | undefined;
  const installedJobs = new Set<string>();
  for (const [jobName, value] of Object.entries(jobs)) {
    const job = mapping(value, `jobs.${jobName}`);
    refuseRustupToolchainOverride(job.env, `jobs.${jobName}.env`);
    if (!Array.isArray(job.steps))
      fail(`jobs.${jobName} must contain concrete steps.`);
    for (const [index, value] of job.steps.entries()) {
      const step = mapping(value, `jobs.${jobName}.steps[${index}]`);
      refuseRustupToolchainOverride(
        step.env,
        `jobs.${jobName}.steps[${index}].env`,
      );
      refuseRustupRunOverride(step.run, `jobs.${jobName}.steps[${index}].run`);
      if (!Object.hasOwn(step, "uses")) continue;
      const label = `jobs.${jobName}.steps[${index}]`;
      const action = actionRef(step.uses, label);
      if (actionName(action) !== "dtolnay/rust-toolchain") continue;
      if (
        !rustToolchainInstallerJobs.has(jobName) ||
        installedJobs.has(jobName)
      ) {
        fail(
          `${label} is not the single approved Rust toolchain installer for its job.`,
        );
      }
      // The selected compiler must be installed before any executable work.
      // A skipped or fail-open setup step silently falls back to runner Rust.
      const firstStep = mapping(job.steps[0], `jobs.${jobName}.steps[0]`);
      if (
        index !== 1 ||
        actionName(actionRef(firstStep.uses, `jobs.${jobName}.steps[0]`)) !==
          "actions/checkout"
      ) {
        fail(
          `${label} must install Rust immediately after checkout, before any other step.`,
        );
      }
      if (
        Object.hasOwn(step, "if") ||
        Object.hasOwn(step, "continue-on-error")
      ) {
        fail(
          `${label} must run unconditionally and refuse installer failures.`,
        );
      }
      if (pinnedAction && action !== pinnedAction) {
        fail(
          `${label} must use the same reviewed immutable dtolnay/rust-toolchain action SHA as every other job.`,
        );
      }
      pinnedAction = action;
      installedJobs.add(jobName);
      const inputs = mapping(step.with, `${label}.with`);
      if (scalar(inputs.toolchain) !== selected) {
        fail(
          `${label}.with.toolchain must select Rust ${selected} from rust-toolchain.toml; a stale compiler pin changes cache and MSRV behavior.`,
        );
      }
    }
  }
  for (const jobName of rustToolchainInstallerJobs) {
    if (!installedJobs.has(jobName)) {
      fail(
        `jobs.${jobName} requires a pinned Rust toolchain installer; runner-default Rust is not admitted.`,
      );
    }
  }
  if (pinnedAction !== approvedRustToolchainAction) {
    fail(
      "all Rust toolchain installers must use the approved immutable action SHA.",
    );
  }
}

// The installer selects a reviewed exact version, never a mutable range,
// unreviewed mirror, or ambient interpreter. The local pin must agree.
const approvedPythonAction =
  "actions/setup-python@6d4fd22b20465ccc0f7354476588e8df7c9ca0e0";
const approvedPythonVersion = "3.15.3";
const pythonInstallerPositions = new Map([
  ["changes", 2],
  ["router-contracts", 2],
  ["check", 2],
  ["workspace-contracts", 1],
  // B-82 uses the runner Python before the pinned workspace Python installer.
  ["hygiene", 3],
  ["macos-gui", 2],
  ["macos-router", 2],
]);

export function checkPythonToolchainPin(pin: string): void {
  if (pin !== `${approvedPythonVersion}\n`)
    fail(
      `.python-version must contain exactly ${approvedPythonVersion} and a newline.`,
    );
}

function checkPythonInstallers(stepsByJob: Map<string, Mapping[]>): void {
  const seen = new Set<string>();
  for (const [jobName, steps] of stepsByJob) {
    for (const [index, step] of steps.entries()) {
      if (
        typeof step.uses !== "string" ||
        actionName(step.uses) !== "actions/setup-python"
      )
        continue;
      const label = `jobs.${jobName} Python installer`;
      if (
        pythonInstallerPositions.get(jobName) !== index ||
        seen.has(jobName) ||
        step.uses !== approvedPythonAction
      )
        fail(
          `${label} must be the single reviewed immutable setup in the required position.`,
        );
      exactKeys(step, ["uses", "with"], label);
      inputsMatch(
        mapping(step.with, `${label}.with`),
        { "python-version": approvedPythonVersion },
        label,
      );
      seen.add(jobName);
    }
  }
  for (const jobName of pythonInstallerPositions.keys()) {
    if (!seen.has(jobName))
      fail(`jobs.${jobName} requires its exact Python installer.`);
  }
}

// Only these source-reviewed, immutable Actions may execute in the privileged
// CI workflow. An arbitrary 40-hex action or mutable docker://image:tag is
// still unreviewed code; the SHA syntax check alone is not an allowlist.
const reviewedWorkflowActionRefs = new Set([
  "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
  approvedRustToolchainAction,
  approvedPythonAction,
  "Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0",
  "actions/cache/restore@55cc8345863c7cc4c66a329aec7e433d2d1c52a9",
  "actions/cache/save@55cc8345863c7cc4c66a329aec7e433d2d1c52a9",
  "oven-sh/setup-bun@0c5077e51419868618aeaa5fe8019c62421857d6",
  // The installed-package oracle needs Node 26 (GH-502) and the hosted runner
  // ships Node 24. This SHA is the commit actions/setup-node v7.2.0 resolves to
  // (verified against the tag), pinned the same way as setup-bun above.
  "actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce",
  "taiki-e/install-action@8ec25d6ca4de8cb6c8261af8377a9b9bab4fa112",
  `github/codeql-action/init@${approvedCodeqlActionSha}`,
  `github/codeql-action/analyze@${approvedCodeqlActionSha}`,
  "actions/dependency-review-action@bbc44d14a204704ccc493733616cd1e93a0321ec",
]);

function reviewedWorkflowActionUse(value: string): boolean {
  if (reviewedWorkflowActionRefs.has(value)) return true;
  // GitHub repository identity is case-insensitive. A harmless "/." suffix
  // at checkout's own pinned repo root must not defeat its existing checkout
  // credentials policy or be treated as a new third-party action.
  const revision = value.split("@");
  return (
    revision.length === 2 &&
    revision[1] === "3d3c42e5aac5ba805825da76410c181273ba90b1" &&
    ["actions/checkout", "actions/checkout/."].includes(actionName(value))
  );
}

/** Validate security effects over parsed workflow objects, never YAML line shapes. */
export function checkWorkflowSecurity(source: string): void {
  if (Buffer.byteLength(source) > 1024 * 1024)
    fail("workflow exceeds the 1 MiB parsing budget.");
  let parsed: unknown;
  try {
    parsed = Bun.YAML.parse(source);
  } catch (error) {
    fail(
      `cannot parse workflow YAML: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
  finiteGraph(parsed);
  const workflow = mapping(parsed, "workflow (one YAML document)");
  checkWorkflowAdmission(workflow);
  refuseInheritedCustomShell(workflow, "workflow");
  const jobs = mapping(workflow.jobs, "workflow.jobs");
  if (Object.keys(jobs).length === 0) fail("workflow.jobs must not be empty.");
  if (
    workflow["run-name"] !==
    "${{ github.event_name == 'pull_request' && format('CI PR {0} {1}', github.event.number, github.sha) || github.event.head_commit.message }}"
  )
    fail("PR impact identity must bind the event number and tested merge");
  const changesJob = mapping(jobs.changes, "jobs.changes");
  const changesContract =
    "change router job must preserve its reviewed executable steps and context";
  // jobs.changes publishes the router's authority to select native OSes,
  // packages, scanners, and required lanes. Freezing consumers is insufficient
  // if a PR can replace the producer bindings with false or Windows-only.
  const routerOutputNames = [
    "test_focus",
    "test_proofs",
    "rust",
    "rustfmt",
    "docs",
    "mermaid",
    "hygiene",
    "gui",
    "msrv",
    "deny",
    "ts",
    "webkitgtk",
    "packages",
    "nongtk_packages",
    "ubuntu_packages",
    "ts_packages",
    "codeql_rust",
    "codeql_javascript_typescript",
    "codeql_actions",
    "workspace",
    "check_os",
    "rust_documentation_only",
    "doctest",
    "doctest_packages",
  ];
  inputsMatch(
    mapping(changesJob.outputs, "jobs.changes.outputs"),
    Object.fromEntries(
      routerOutputNames.map((name) => [
        name,
        "${{ steps.classify.outputs." + name + " }}",
      ]),
    ),
    "change router outputs must match the trusted classifier bindings",
  );
  const stepsByJob = new Map<string, Mapping[]>();
  let checkouts = 0;
  for (const [jobName, value] of Object.entries(jobs)) {
    const job = mapping(value, `jobs.${jobName}`);
    refuseInheritedCustomShell(job, `jobs.${jobName}`);
    // A job-level token override replaces the read-only workflow default.
    // CodeQL's three exact job names are the only reviewed exception; each
    // receives its own restricted SARIF-upload permission check below.
    if (
      !codeqlLanguages.some((language) => jobName === `codeql-${language}`) &&
      Object.hasOwn(job, "permissions")
    ) {
      fail("non-CodeQL jobs must inherit read-only workflow permissions.");
    }
    if (
      !Array.isArray(job.steps) ||
      job.steps.length === 0 ||
      Object.hasOwn(job, "uses")
    ) {
      fail(
        `jobs.${jobName} requires a nonempty concrete steps array; opaque/reusable job shapes need a reviewed contract.`,
      );
    }
    const steps = job.steps.map((step, index) =>
      mapping(step, `jobs.${jobName}.steps[${index}]`),
    );
    stepsByJob.set(jobName, steps);
    for (const [index, step] of steps.entries()) {
      const label = `jobs.${jobName}.steps[${index}]`;
      const uses = Object.hasOwn(step, "uses");
      if (uses === Object.hasOwn(step, "run"))
        fail(
          `${label} must contain exactly one action or executable run string.`,
        );
      if (!uses) {
        if (typeof step.run !== "string" || !step.run.trim())
          fail(`${label}.run must be a nonempty string.`);
        checkAptStepTimeout(
          step,
          job,
          `${label} (${typeof step.name === "string" ? step.name : "unnamed"})`,
        );
        continue;
      }
      const action = actionRef(step.uses, label);
      const identity = actionName(action);
      // These two installers may run only with their existing native consumer.
      if (
        jobName === "macos-router" &&
        (identity === "oven-sh/setup-bun" ||
          identity === "taiki-e/install-action") &&
        step.if !== reviewedMacosRouterInstallerIf
      ) {
        fail(label + " must use the exact macOS router installer condition.");
      }
      if (
        identity === "actions/checkout" ||
        identity.startsWith("actions/checkout/")
      ) {
        checkouts++;
        const inputs = mapping(step.with, `${label}.with`);
        if (scalar(inputs["persist-credentials"]) !== "false") {
          fail(
            `${label} actions/checkout must set persist-credentials: false; every checkout is checked.`,
          );
        }
        // Every CI lane must test the event's source tree. A pinned checkout
        // action can still select a different ref, repository or partial tree
        // through its inputs. Admit only the existing reviewed settings.
        const reviewedInputs = Object.hasOwn(inputs, "fetch-depth")
          ? ["persist-credentials", "fetch-depth"]
          : ["persist-credentials"];
        exactKeys(
          inputs,
          reviewedInputs,
          label + " event-owned checkout inputs",
        );
        if (
          Object.hasOwn(inputs, "fetch-depth") &&
          scalar(inputs["fetch-depth"]) !== "0"
        ) {
          fail(
            label +
              " event-owned checkout permits fetch-depth only 0 when specified.",
          );
        }
      }
      if (identity === "taiki-e/install-action") {
        // An approved action SHA alone cannot protect its binary trust policy:
        // checksum:false or fallback:cargo-install bypasses reviewed defaults.
        // Only the exact reviewed job-specific tool sets are admitted.
        const tool =
          jobName === "check"
            ? step.if === "matrix.os == 'windows-latest'"
              ? "nextest@0.9.149"
              : step.if === "matrix.os != 'windows-latest'"
                ? "nextest@0.9.149,just@1.58.0"
                : undefined
            : jobName === "windows-media" || jobName === "macos-gui"
              ? "nextest@0.9.149"
              : jobName === "macos-router"
                ? "just@1.58.0"
                : undefined;
        if (!tool)
          fail(`${label} taiki installer is not approved in jobs.${jobName}.`);
        const isMacosRouter = jobName === "macos-router";
        exactKeys(
          step,
          jobName === "check" || isMacosRouter
            ? ["uses", "if", "with"]
            : ["uses", "with"],
          `${label} reviewed taiki installer step`,
        );
        inputsMatch(
          mapping(step.with, `${label}.with`),
          { tool, fallback: "none" },
          `${label} reviewed taiki installer inputs`,
        );
      }
    }
  }
  if (checkouts === 0)
    fail("workflow must contain its audited checkout steps.");
  // The output references above are trustworthy only when their sole
  // producer remains the real, event-bound classifier. A second step with
  // id: classify or an echoed GITHUB_OUTPUT can forge native lane selection.
  const classifierSteps = stepsByJob.get("changes") ?? [];
  const classifier = namedStep(
    classifierSteps,
    "Classify changed-path ownership",
  );
  if (classifierSteps.filter((step) => step.id === "classify").length !== 1) {
    fail("change router classifier must run the reviewed command and source.");
  }
  exactKeys(
    classifier,
    ["name", "id", "env", "run"],
    "change router classifier must run the reviewed command and source",
  );
  if (
    classifier.id !== "classify" ||
    classifier.run !== "tools/ci_changes.sh github"
  ) {
    fail("change router classifier must run the reviewed command and source.");
  }
  inputsMatch(
    mapping(classifier.env, "changes classifier env"),
    {
      KELD_CI_LOOKUP_TOKEN:
        "${{ github.event.action == 'synchronize' && github.event.pull_request.head.repo.full_name == github.repository && github.token || '' }}",
      KELD_CI_PR: "${{ github.event.number || '' }}",
      KELD_CI_EVENT_NAME: "${{ github.event_name }}",
      KELD_CI_BASE_SHA: "${{ github.event.pull_request.base.sha || '' }}",
      KELD_CI_HEAD_SHA:
        "${{ github.event.pull_request.head.sha || github.sha }}",
      KELD_CI_BEFORE_SHA: "${{ github.event.before || '' }}",
    },
    "change router classifier must run the reviewed command and source",
  );
  // Every selected native test runner must install its reviewed executables.
  // Inspecting only the inputs of an existing action is insufficient: deleting
  // that action could fall back to an ambient, unreviewed Nextest/just binary.
  for (const [jobName, consumers] of [
    ["check", ["Worktree cache tool provenance test", "test"]],
    ["windows-media", ["Windows media guard acceptance (KEL-132)"]],
    [
      "macos-gui",
      [
        "Build and verify exact test inventory",
        "Run native GUI shard serially",
      ],
    ],
  ] as const) {
    const steps = stepsByJob.get(jobName);
    if (!steps) fail(`jobs.${jobName} must exist to run its native tests.`);
    const installers = steps.flatMap((step, index) =>
      typeof step.uses === "string" &&
      actionName(step.uses) === "taiki-e/install-action"
        ? [index]
        : [],
    );
    const expectedInstallers = jobName === "check" ? 2 : 1;
    if (installers.length !== expectedInstallers) {
      fail(
        `jobs.${jobName} must contain exactly ${expectedInstallers} reviewed taiki installer steps, never runner-default native tools.`,
      );
    }
    if (jobName === "check") {
      const routes = installers.map((index) => steps[index]!.if);
      if (
        routes[0] !== "matrix.os != 'windows-latest'" ||
        routes[1] !== "matrix.os == 'windows-latest'" ||
        installers[1] !== installers[0]! + 1
      )
        fail(
          "native check installer routes must be complementary and adjacent.",
        );
    }
    const lastInstaller = installers[installers.length - 1]!;
    for (const consumer of consumers) {
      if (steps.indexOf(namedStep(steps, consumer)) <= lastInstaller) {
        fail(
          `jobs.${jobName} reviewed taiki installer must precede ${consumer}.`,
        );
      }
    }
    // Installed release must match the frozen source manifest on every OS.
    // A step skipped, swallowed, moved or redirected cannot earn required-green.
    const verifierIndices = steps.flatMap((step, index) =>
      step.name === "Verify cargo-nextest 0.9.149" ? [index] : [],
    );
    if (
      verifierIndices.length !== 1 ||
      verifierIndices[0] !== lastInstaller + 1
    ) {
      fail(
        `jobs.${jobName} must verify the pinned Nextest version immediately after installation.`,
      );
    }
    const verifier = steps[verifierIndices[0]!]!;
    exactKeys(
      verifier,
      ["name", "shell", "run"],
      `jobs.${jobName} reviewed Nextest version verification step`,
    );
    if (
      verifier.shell !== "bash" ||
      verifier.run !==
        "cargo nextest --version | grep -E '^cargo-nextest 0[.]9[.]149 [(]'"
    ) {
      fail(
        `jobs.${jobName} must execute exact fail-closed Nextest version assertion.`,
      );
    }
  }
  // The required native checker must execute its actual Clippy/Nextest work.
  // A skipped consumer, shell-init injection or altered run command could
  // otherwise produce a green job without executing any native test.
  const nativeCheck = mapping(jobs.check, "jobs.check");
  for (const jobName of ["check", "windows-media", "router-contracts"]) {
    const nativeJob = mapping(jobs[jobName], `jobs.${jobName}`);
    if (
      ["container", "services"].some((key) => Object.hasOwn(nativeJob, key))
    ) {
      fail(
        `jobs.${jobName} must not set container or services; an unreviewed image could replace native tools.`,
      );
    }
  }
  const nativeStrategy = mapping(nativeCheck.strategy, "jobs.check.strategy");
  const nativeMatrix = mapping(
    nativeStrategy.matrix,
    "jobs.check.strategy.matrix",
  );
  if (
    nativeCheck["runs-on"] !== "${{ matrix.os }}" ||
    Object.keys(nativeStrategy).length !== 2 ||
    nativeStrategy["fail-fast"] !== false ||
    Object.keys(nativeMatrix).length !== 1 ||
    nativeMatrix.os !== "${{ fromJSON(needs.changes.outputs.check_os) }}"
  ) {
    fail(
      "native check must use the router-owned OS matrix without exclusions.",
    );
  }
  inputsMatch(
    mapping(nativeCheck.env, "jobs.check.env"),
    {
      KELD_WEBKITGTK_PACKAGES:
        "libgtk-3-dev libwebkit2gtk-4.1-dev libjavascriptcoregtk-4.1-dev libsoup-3.0-dev pkg-config build-essential xvfb xauth",
    },
    "jobs.check reviewed native job environment",
  );
  const nativeSteps = stepsByJob.get("check")!;
  const linuxProof = namedStep(
    nativeSteps,
    "Real Linux foreign-owner refusal (KEL-167)",
  );
  exactKeys(
    linuxProof,
    ["name", "if", "shell", "env", "run"],
    "KEL-167 Linux security proof step",
  );
  const reviewedLinuxProof = [
    "set -euo pipefail",
    "# An --exact filter with zero selected tests succeeds unless the pass count is checked.",
    'if ! out="$(cargo test -p keld-cli --test project_owner_linux real_linux_second_account_refuses_foreign_owned_project -- --ignored --exact --nocapture 2>&1)"; then',
    "  printf '%s\\n' \"$out\"",
    "  exit 1",
    "fi",
    "printf '%s\\n' \"$out\"",
    "grep -q 'test result: ok\\. 1 passed;' <<<\"$out\"",
    "",
  ].join("\n");
  if (
    linuxProof.if !==
      "matrix.os == 'ubuntu-latest' && contains(needs.changes.outputs.ubuntu_packages, 'keld-cli')" ||
    linuxProof.shell !== "bash" ||
    linuxProof.run !== reviewedLinuxProof
  ) {
    fail(
      "KEL-167 Linux security proof must retain exact selected-OS condition, test command and one-pass assertion.",
    );
  }
  inputsMatch(
    mapping(linuxProof.env, "KEL-167 Linux proof environment"),
    { KELD_REAL_LINUX_OWNER_PROOF: "1" },
    "KEL-167 Linux proof environment",
  );
  for (const [name, script] of [
    [
      "clippy (warnings deny)",
      'packages="$KELD_CI_PACKAGES"\nif [ "${{ matrix.os }}" = ubuntu-latest ]; then\n  packages="$KELD_CI_UBUNTU_PACKAGES"\nfi\nfor package in $packages; do\n  cargo clippy -p "$package" --all-targets -- -D warnings\ndone\n',
    ],
    [
      "test",
      [
        "set -euo pipefail",
        'packages="$KELD_CI_PACKAGES"',
        'if [ "${{ matrix.os }}" = ubuntu-latest ]; then',
        '  packages="$KELD_CI_UBUNTU_PACKAGES"',
        "fi",
        "python_command=python3",
        'if [ "${{ matrix.os }}" = windows-latest ]; then',
        "  python_command=python",
        "fi",
        "# Only this wrapper publishes receipt status, not its child commands.",
        'readonly receipt_output="$GITHUB_OUTPUT"',
        "unset GITHUB_OUTPUT",
        'if [[ -n "${KELD_CI_FOCUS:-}" ]]; then',
        '  "$python_command" -B tools/ci_impact.py run "$receipt_output"',
        '  echo "receipt_ok=true" >> "$receipt_output"',
        "  exit 0",
        "fi",
        'KELD_TIA_HOSTED_INVOCATION="$("$python_command" -B tools/ci_validation_hosted_receipt.py begin)"',
        "export KELD_TIA_HOSTED_INVOCATION",
        "for package in $packages; do",
        '  reporting="$("$python_command" -B tools/ci_validation_hosted_receipt.py prepare "$package")"',
        '  if [ "${{ matrix.os }}" = ubuntu-latest ] && [ "$package" = keld-host ]; then',
        '    xvfb-run -a cargo nextest run -p "$package" --profile ci --no-tests=pass --tool-config-file "$reporting"',
        '  elif [ "${{ matrix.os }}" = macos-latest ] && [ "$package" = keld-host ]; then',
        "    # The required macos-gui matrix owns this exact binary.",
        '    cargo nextest run -p "$package" --profile ci --no-tests=pass -E \'!binary(=no_flag_macos)\' --tool-config-file "$reporting"',
        "  else",
        '    cargo nextest run -p "$package" --profile ci --no-tests=pass --tool-config-file "$reporting"',
        "  fi",
        '  "$python_command" -B tools/ci_validation_hosted_receipt.py complete "$package"',
        "done",
        'if "$python_command" -B tools/ci_validation_hosted_receipt.py finish; then',
        '  echo "receipt_ok=true" >> "$receipt_output"',
        "fi",
        "",
      ].join("\n"),
    ],
  ] as const) {
    const selected = namedStep(nativeSteps, name);
    exactKeys(
      selected,
      name === "test"
        ? ["name", "id", "shell", "env", "run"]
        : ["name", "shell", "env", "run"],
      `jobs.check ${name} unskippable gate`,
    );
    if (
      selected.shell !== "bash" ||
      selected.run !== script ||
      (name === "test" && selected.id !== "native_tests")
    ) {
      fail(
        `jobs.check ${name} must execute the exact reviewed native commands.`,
      );
    }
    inputsMatch(
      mapping(selected.env, `jobs.check ${name}.env`),
      {
        ...(name === "test"
          ? {
              KELD_CI_FOCUS: "${{ needs.changes.outputs.test_focus }}",
              KELD_CI_PROOFS: "${{ needs.changes.outputs.test_proofs }}",
            }
          : {}),
        KELD_CI_PACKAGES: "${{ needs.changes.outputs.packages }}",
        KELD_CI_UBUNTU_PACKAGES: "${{ needs.changes.outputs.ubuntu_packages }}",
      },
      `jobs.check ${name} reviewed native environment`,
    );
  }
  if (
    Object.hasOwn(mapping(jobs["windows-media"], "jobs.windows-media"), "env")
  ) {
    fail(
      "jobs.windows-media must not accept a job environment that can shadow its native tests.",
    );
  }
  // GitHub treats a skipped step in an otherwise successful job as SUCCESS.
  // CI required sees only the job result, so the selected media oracle must
  // not have an independent step-level skip or failure-masking control.
  // Rust hygiene owns the exact, independently reviewed PowerShell body.
  const mediaAcceptance = namedStep(
    stepsByJob.get("windows-media")!,
    "Windows media guard acceptance (KEL-132)",
  );
  exactKeys(
    mediaAcceptance,
    ["name", "shell", "run"],
    "Windows media acceptance step",
  );
  if (mediaAcceptance.shell !== "pwsh") {
    fail("Windows media acceptance step must use the reviewed pwsh shell.");
  }
  checkCodeqlJobs(jobs, stepsByJob);
  checkWebkitgtkAptCache(jobs, stepsByJob);
  checkCargoDenyJob(jobs, stepsByJob);
  const dependencies = stepsByJob.get("dependency-review");
  if (!dependencies) fail("CodeQL and dependency-review jobs must exist.");
  const changes = stepsByJob.get("changes");
  if (!changes) fail("the changes job must exist.");
  // A 56-second suite used to gate the outputs of every OS and CodeQL lane.
  // It now has its own always-created runner, but remains a mandatory result.
  const routerJob = mapping(jobs["router-contracts"], "jobs.router-contracts");
  exactKeys(
    routerJob,
    ["name", "runs-on", "timeout-minutes", "steps"],
    "router contract regression job",
  );
  if (
    routerJob.name !== "Router contract tests" ||
    routerJob["runs-on"] !== "ubuntu-latest" ||
    scalar(routerJob["timeout-minutes"]) !== "10"
  ) {
    fail(
      "router contract regression job must run unconditionally on hosted Ubuntu with the reviewed 10-minute bound.",
    );
  }
  const routerSteps = stepsByJob.get("router-contracts")!;
  if (
    routerSteps.length !== 4 ||
    actionName(actionRef(routerSteps[0]!.uses, "router contracts checkout")) !==
      "actions/checkout" ||
    scalar(
      mapping(routerSteps[0]!.with, "router contracts checkout inputs")[
        "fetch-depth"
      ],
    ) !== "0" ||
    actionName(actionRef(routerSteps[1]!.uses, "router contracts compiler")) !==
      "dtolnay/rust-toolchain"
  ) {
    fail(
      "router contract regression job must have full-history checkout, reviewed Rust and Python toolchains and exact test in that order.",
    );
  }
  directRunStep(
    routerSteps,
    "Router contract tests",
    "tools/ci_changes_test.sh",
    "independent router contract regression tests",
  );
  if (
    routerSteps[3]!.name !== "Router contract tests" ||
    changes.some(
      (step) =>
        step.name === "Router contract tests" ||
        (typeof step.run === "string" &&
          step.run.includes("tools/ci_changes_test.sh")),
    )
  ) {
    fail(
      "router contracts must run only in the independent regression job, not block change-router outputs.",
    );
  }
  namedStep(changes, "Test module import ownership");
  namedStep(changes, "Source budget tool tests");
  directRunStep(
    changes,
    "CI attempt timing reporter regression tests",
    "python3 -B tools/test_ci_attempt_metrics.py",
    "CI attempt timing reporter tests",
  );
  const fmt = stepsByJob.get("fmt");
  if (!fmt) fail("rustfmt job must exist.");
  const fmtJob = mapping(jobs.fmt, "jobs.fmt");
  if (
    fmtJob.if !== "needs.changes.outputs.rustfmt == 'true'" ||
    Object.hasOwn(fmtJob, "continue-on-error")
  ) {
    fail(
      "rustfmt job must preserve its changed-Rust routing and failing exit status.",
    );
  }
  // The formatter is merge-critical. An injected BASH_ENV, PATH, container
  // or job setting can replace the executed binary without changing cargo fmt.
  const fmtContext = "rustfmt job must preserve its reviewed execution context";
  exactKeys(
    fmtJob,
    ["name", "runs-on", "timeout-minutes", "needs", "if", "steps"],
    fmtContext,
  );
  if (
    fmtJob.name !== "rustfmt" ||
    fmtJob["runs-on"] !== "ubuntu-latest" ||
    scalar(fmtJob["timeout-minutes"]) !== "10" ||
    fmtJob.needs !== "changes"
  ) {
    fail(fmtContext);
  }
  const fmtCommands = fmt.filter((step) => Object.hasOwn(step, "run"));
  // Preserve the exact unwrapped Cargo formatter invocation and included-file
  // checks. The full step inventory is frozen below to reject any prelude.
  const cargoFmtCommands = fmtCommands.filter(
    (step) => step.run === "cargo fmt --all --check",
  );
  if (
    cargoFmtCommands.length !== 1 ||
    Object.keys(cargoFmtCommands[0]).length !== 1
  ) {
    fail(
      "rustfmt cargo fmt command must execute exactly and fail on format drift.",
    );
  }
  directRunStep(
    fmt,
    "rustfmt include!d and macro-body #[path] files",
    "tools/fmt_included.sh test\ntools/fmt_included.sh --check\n",
    "rustfmt included-file commands",
  );
  if (
    fmt.some(
      (step) =>
        typeof step.uses === "string" &&
        actionName(step.uses).startsWith("swatinem/rust-cache"),
    )
  ) {
    fail("rustfmt must not restore or save a compiled Cargo cache.");
  }
  // Perform the B3 cache-owner/write-policy pass after the formatter-specific
  // negative controls, preserving their established fail-closed diagnostics.
  checkB3RustCacheWritePolicy(stepsByJob);
  // The hygiene step owns the only Ubuntu workspace run.
  const hygieneJob = mapping(jobs.hygiene, "jobs.hygiene");
  if (hygieneJob["runs-on"] !== "ubuntu-latest" || "strategy" in hygieneJob)
    fail("Ubuntu workspace contracts require a single Ubuntu hygiene job.");
  // Freeze the routed runner eligibility, matrix count and executable order.
  for (const [name, digest] of Object.entries({
    "macos-gui":
      "8472adb580a5feef4810f651887bf185022b4a68a861c6b81e91212c9787e255",
    "macos-router":
      "35d37c96da3e673e511473c5c1a1b613733a4f6d80ecf22904658f16eb2f33cf",
    "workspace-contracts":
      "fd0a149e9ec4e5eb6b438751e13ec0e161d2cf5f97659a2ed038a303c169951d",
  })) {
    if (
      !jobs[name] ||
      createHash("sha256").update(JSON.stringify(jobs[name])).digest("hex") !==
        digest
    ) {
      fail(
        `jobs.${name} must match the reviewed macOS routing and execution contract.`,
      );
    }
  }
  const required = stepsByJob.get("required");
  if (!required) fail("CI required job must exist.");
  const requiredJob = mapping(jobs.required, "jobs.required");
  if (requiredJob.if !== "${{ always() }}") {
    fail(
      "CI required must use exact always() condition so failed dependencies cannot skip merge admission.",
    );
  }
  if (Object.hasOwn(requiredJob, "env")) {
    fail(
      "CI required job must not set env; its evaluator has only reviewed result bindings.",
    );
  }
  if (Object.hasOwn(requiredJob, "continue-on-error")) {
    fail("CI required must not tolerate failures.");
  }
  exactKeys(
    requiredJob,
    ["name", "if", "needs", "runs-on", "timeout-minutes", "steps"],
    "CI required job",
  );
  if (
    requiredJob.name !== "CI required" ||
    requiredJob["runs-on"] !== "ubuntu-latest" ||
    scalar(requiredJob["timeout-minutes"]) !== "10"
  ) {
    fail(
      "CI required job must use the reviewed name, hosted Ubuntu runner and 10-minute bound.",
    );
  }
  const requiredNeeds = [
    "changes",
    "router-contracts",
    "fmt",
    "check",
    "bun-test",
    "linux-gui-smoke",
    "deny",
    "secrets",
    "hygiene",
    "mermaid",
    "codeql-rust",
    "codeql-javascript-typescript",
    "codeql-actions",
    "dependency-review",
    "workspace-contracts",
    "windows-media",
    "macos-gui",
    "macos-router",
  ];
  const actualNeeds = requiredJob.needs;
  if (
    !Array.isArray(actualNeeds) ||
    actualNeeds.length !== requiredNeeds.length ||
    requiredNeeds.some((name, index) => actualNeeds[index] !== name)
  ) {
    fail(
      "CI required must depend on every reviewed routed and unconditional job, exactly once.",
    );
  }
  if (required.length !== 2) {
    fail(
      "CI required must retain exactly two ordered steps: event checkout and result evaluator.",
    );
  }
  const checkout = required[0]!;
  exactKeys(checkout, ["uses", "with"], "CI required checkout");
  if (
    actionName(actionRef(checkout.uses, "CI required checkout")) !==
    "actions/checkout"
  ) {
    fail(
      "CI required checkout must read the event-owned source with the reviewed action.",
    );
  }
  inputsMatch(
    mapping(checkout.with, "CI required checkout inputs"),
    { "persist-credentials": "false" },
    "CI required checkout",
  );
  const evaluator = namedStep(required, "Verify required CI results");
  if (
    required[1] !== evaluator ||
    Object.keys(evaluator).length !== 3 ||
    !Object.hasOwn(evaluator, "name") ||
    !Object.hasOwn(evaluator, "env") ||
    typeof evaluator.run !== "string"
  ) {
    fail(
      "CI required evaluator must execute directly without shell, condition or failure swallowing.",
    );
  }
  inputsMatch(
    mapping(evaluator.env, "CI required evaluator environment"),
    { ...reviewedRequiredResultBindings, ...reviewedRequiredMacosBindings },
    "CI required evaluator environment",
  );
  if (evaluator.run !== reviewedRequiredRun) {
    fail(
      "CI required evaluator must run exact reviewed script with the 35 core inputs, macOS applicability and results, and no injected commands.",
    );
  }
  const review = requiredAction(
    dependencies,
    "Review dependency vulnerabilities",
    "actions/dependency-review-action",
    {
      "base-ref": baseRef,
      "head-ref": headRef,
      "fail-on-severity": "low",
      "fail-on-scopes": "runtime, development, unknown",
      "vulnerability-check": "true",
      "license-check": "false",
      "comment-summary-in-pr": "never",
      "retry-on-snapshot-warnings": "false",
      "warn-only": "false",
      "show-openssf-scorecard": "false",
    },
  );
  const metadata = namedStep(
    dependencies,
    "Reject incomplete dependency metadata",
  );
  exactKeys(metadata, ["name", "env", "run"], "dependency metadata admission");
  inputsMatch(
    mapping(metadata.env, "dependency metadata env"),
    {
      GH_TOKEN: "${{ github.token }}",
      KELD_DEPENDENCY_REPOSITORY: "${{ github.repository }}",
      KELD_DEPENDENCY_BASE: baseRef,
      KELD_DEPENDENCY_HEAD: headRef,
    },
    "dependency metadata env",
  );
  const commands =
    typeof metadata.run === "string"
      ? metadata.run
          .trim()
          .split(/\r?\n/)
          .map((line) => line.trim())
      : [];
  const expectedCommands = [
    "tools/dependency_review_metadata.sh test",
    'tools/dependency_review_metadata.sh check "$KELD_DEPENDENCY_REPOSITORY" "$KELD_DEPENDENCY_BASE" "$KELD_DEPENDENCY_HEAD"',
  ];
  if (JSON.stringify(commands) !== JSON.stringify(expectedCommands))
    fail(
      "dependency metadata admission must execute its exact checks without wrappers.",
    );
  if (dependencies.indexOf(metadata) >= dependencies.indexOf(review))
    fail("metadata admission must precede dependency review.");

  // Parsed traversal catches flow-style YAML (e.g. "- {run: 'exit 1',
  // continue-on-error: true}") that the separate line-oriented Rust hygiene
  // scanner cannot interpret. A selected failed step must never pass CI required.
  for (const [jobName, value] of Object.entries(jobs)) {
    const job = mapping(value, `jobs.${jobName}`);
    if (Object.hasOwn(job, "continue-on-error")) {
      fail("CI workflow jobs and steps must not tolerate failures.");
    }
    for (const [index, step] of (stepsByJob.get(jobName) ?? []).entries()) {
      if (Object.hasOwn(step, "continue-on-error")) {
        fail("CI workflow jobs and steps must not tolerate failures.");
      }
      if (
        Object.hasOwn(step, "uses") &&
        !reviewedWorkflowActionUse(String(step.uses))
      ) {
        fail(
          `CI workflow steps must use only reviewed immutable action refs: jobs.${jobName}.steps[${index}].`,
        );
      }
    }
  }
  // Globally reject unknown Actions SHAs before checking approved Bun cache
  // owners. This preserves the upstream unreviewed-action failure diagnostic.
  checkB3BunCachePolicy(stepsByJob);
  // B-82 runs candidate-owned Python only after its trusted checkout and
  // verifier checks. Pin the COMPLETE preflight execution context: a job or
  // step BASH_ENV runs before Bash reads the first `set -euo pipefail`,
  // so an apparently unchanged run script can be skipped with `exit 0`.
  const hygieneContext =
    "KEL-270 B-82 hygiene gate must preserve its reviewed execution context";
  const hygieneJob = mapping(jobs.hygiene, "jobs.hygiene");
  exactKeys(
    hygieneJob,
    ["name", "runs-on", "timeout-minutes", "needs", "if", "steps"],
    hygieneContext,
  );
  const soleChangesDependency =
    hygieneJob.needs === "changes" ||
    (Array.isArray(hygieneJob.needs) &&
      hygieneJob.needs.length === 1 &&
      hygieneJob.needs[0] === "changes");
  if (
    hygieneJob.name !== "CODEOWNERS + templates" ||
    hygieneJob["runs-on"] !== "ubuntu-24.04" ||
    scalar(hygieneJob["timeout-minutes"]) !== "10" ||
    !soleChangesDependency ||
    hygieneJob.if !==
      "needs.changes.outputs.hygiene == 'true' || needs.changes.outputs.docs == 'true'"
  ) {
    fail(hygieneContext);
  }
  const hygieneSteps = stepsByJob.get("hygiene");
  if (!hygieneSteps || hygieneSteps.length < 3) fail(hygieneContext);
  const hygieneCheckout = hygieneSteps[0]!;
  exactKeys(hygieneCheckout, ["uses", "with"], hygieneContext);
  if (
    hygieneCheckout.uses !==
    "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1"
  ) {
    fail(hygieneContext);
  }
  inputsMatch(
    mapping(hygieneCheckout.with, "KEL-270 B-82 hygiene checkout inputs"),
    { "fetch-depth": "0", "persist-credentials": "false" },
    hygieneContext,
  );
  const hygieneRustInstaller = hygieneSteps[1]!;
  exactKeys(hygieneRustInstaller, ["uses", "with"], hygieneContext);
  if (
    hygieneRustInstaller.uses !==
    "dtolnay/rust-toolchain@683b588c487a69d01f6c6ddf40f036ff682cc2c8"
  ) {
    fail(hygieneContext);
  }
  const rustInputs = mapping(
    hygieneRustInstaller.with,
    "KEL-270 B-82 Rust installer inputs",
  );
  exactKeys(rustInputs, ["toolchain", "components"], hygieneContext);
  // The workspace TOML-derived checkRustToolchainPins owns the exact Rust
  // version. The B-82 gate only owns the immutable installer and components.
  if (
    !/^[0-9]+\.[0-9]+\.[0-9]+$/.test(scalar(rustInputs.toolchain) ?? "") ||
    scalar(rustInputs.components) !== "rustfmt, clippy"
  ) {
    fail(hygieneContext);
  }
  const evidenceStep = hygieneSteps[2]!;
  exactKeys(evidenceStep, ["name", "shell", "run"], hygieneContext);
  if (
    evidenceStep.name !== "KEL-270 definition evidence (read-only)" ||
    evidenceStep.shell !== "bash" ||
    typeof evidenceStep.run !== "string"
  ) {
    fail(hygieneContext);
  }
  // An unchanged name/shell does not prove the executed body. Bind the full
  // reviewed B-82 program, including receipt/verifier/source checks and
  // failure handling. This check is defense-in-depth: candidate-owned CI
  // cannot grant itself trusted-base authorization.
  const reviewedB82RunSha256 =
    "461c9a7404f00eaf0d297fe0b49f86c05d4ac3e8062a56a0e4c4b13f298dd78c";
  if (
    createHash("sha256").update(evidenceStep.run).digest("hex") !==
    reviewedB82RunSha256
  ) {
    fail(hygieneContext);
  }
  checkGH502NodeOracle(jobs, stepsByJob);
  // This broad safety net runs AFTER the narrower, previously reviewed
  // executable-step checks. That keeps their deterministic negative-control
  // diagnostics while also rejecting an otherwise permitted earlier step
  // that would overwrite the router before its exact classifier invocation.
  exactKeys(
    changesJob,
    ["name", "runs-on", "timeout-minutes", "outputs", "steps"],
    changesContract,
  );
  if (
    changesJob.name !== "change router" ||
    changesJob["runs-on"] !== "ubuntu-latest" ||
    scalar(changesJob["timeout-minutes"]) !== "10"
  ) {
    fail(changesContract);
  }
  const routerStepsSha256 =
    "a0faacfebf87d781643e7b78d5236f0fd2fd65ef82365db9fb5be0bc23b33879";
  if (
    createHash("sha256")
      .update(JSON.stringify(classifierSteps))
      .digest("hex") !== routerStepsSha256
  ) {
    fail(changesContract);
  }
  // These jobs execute native tests or hold security-events:write. The
  // existing targeted checks remain first for precise diagnostics; freezing
  // the complete parsed steps afterwards also rejects inserted executable
  // steps, changed ordering, and environment/PATH writers between gates.
  const reviewedStepInventories: Record<string, string> = {
    fmt: "7fdff545205cf47383c9394f75f56ab92cf811e1830f864af8c0d052f0f02d76",
    "windows-media":
      "4d9979d522577c6bd851c79b8cb7e717874cacebe92851fe247e2ab32071c8fb",
    check: "b5906f81c19d1ee27abfa5a921143388f1f9ec387d4f792034664cf3d8c65629",
    "codeql-rust":
      "69450afae9f191ffd42488c4fc89d5d6ff9585263b363e47c7ca42d401722ab6",
    "codeql-javascript-typescript":
      "24393adaf86b052be252da161bb6ed510e6612a039dcd6247e64de09b315b717",
    "codeql-actions":
      "dfeebfc8b55e306e8d0d0c680c6fe76c8e7c700c6c336fca0423c9d4039d4a4e",
  };
  for (const [jobName, digest] of Object.entries(reviewedStepInventories)) {
    const steps = stepsByJob.get(jobName);
    if (
      !steps ||
      createHash("sha256").update(JSON.stringify(steps)).digest("hex") !==
        digest
    ) {
      fail(
        jobName === "fmt"
          ? "rustfmt reviewed step inventory/order must not acquire unreviewed executable or environment writers."
          : jobName === "windows-media"
            ? "Windows media reviewed step inventory/order must not acquire unreviewed executable or environment writers."
            : jobName === "check"
              ? "native check reviewed step inventory/order must not acquire unreviewed executable or environment writers."
              : "CodeQL reviewed step inventory must not acquire unreviewed executable or environment writers.",
      );
    }
  }
  checkPythonInstallers(stepsByJob);
}

// The hygiene gate runs candidate-owned workflow steps before its own
// checkout validator. Read the event commit object, not only the mutable
// worktree: a prior step could restore approved bytes after executing an
// unreviewed program. This is a same-job false-green guard, not a replacement
// for separately enforced protected-base admission before execution.
export function checkCommittedWorkflowSnapshot(
  root: string,
  eventSha: string,
  checkoutSource: string,
): void {
  const mismatch = "CI workflow checkout differs from exact Git event commit";
  if (!/^[0-9a-f]{40}$/.test(eventSha)) fail(mismatch);
  const head = Bun.spawnSync([
    "git",
    "-C",
    root,
    "rev-parse",
    "--verify",
    "HEAD",
  ]);
  if (
    head.exitCode !== 0 ||
    new TextDecoder().decode(head.stdout).trim() !== eventSha
  ) {
    fail(mismatch);
  }
  const object = Bun.spawnSync([
    "git",
    "-C",
    root,
    "show",
    eventSha + ":.github/workflows/ci.yml",
  ]);
  if (
    object.exitCode !== 0 ||
    new TextDecoder().decode(object.stdout) !== checkoutSource
  ) {
    fail(mismatch);
  }
  checkWorkflowSecurity(new TextDecoder().decode(object.stdout));
}

if (import.meta.main) {
  try {
    const [, , command, root = ".", ...extra] = process.argv;
    if (command !== "check" || extra.length)
      fail("use ci_workflow_security.ts check [workspace].");
    const workflowSource = readFileSync(
      resolve(root, ".github/workflows/ci.yml"),
      "utf8",
    );
    if (
      process.env.GITHUB_ACTIONS === "true" &&
      process.env.GITHUB_WORKSPACE &&
      resolve(root) === resolve(process.env.GITHUB_WORKSPACE)
    ) {
      checkCommittedWorkflowSnapshot(
        root,
        process.env.GITHUB_SHA ?? "",
        workflowSource,
      );
    }
    checkWorkflowSecurity(workflowSource);
    checkPythonToolchainPin(
      readFileSync(resolve(root, ".python-version"), "utf8"),
    );
    checkRustToolchainPins(
      workflowSource,
      readFileSync(resolve(root, "rust-toolchain.toml"), "utf8"),
    );
    const workflowsDir = resolve(root, ".github/workflows");
    for (const name of readdirSync(workflowsDir)
      .filter((entry) => /\.ya?ml$/.test(entry))
      .sort()) {
      checkPullRequestTargetWorkflow(
        readFileSync(resolve(workflowsDir, name), "utf8"),
        `.github/workflows/${name}`,
      );
    }
    checkWindowsMediaOracle(readFileSync(resolve(root, windowsMediaOracle)));
    checkWindowsJustExtractor(
      readFileSync(resolve(root, windowsJustExtractor)),
    );
    checkWindowsJustControls(readFileSync(resolve(root, windowsJustControls)));
    console.log("CI workflow security semantics ok");
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exit(1);
  }
}
