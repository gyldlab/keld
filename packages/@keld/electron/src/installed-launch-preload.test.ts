/** Real Bun ordering probes; native installed admission is a separate Host gate. */
import { expect, test } from "bun:test";
import {
  mkdirSync,
  mkdtempSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { installMainProcessFacts } from "./process-facts.ts";

const entry = join(
  import.meta.dir,
  "../fixtures/installed_launch_early_entry.ts",
);
const preload = join(import.meta.dir, "installed-launch-preload.ts");
const sidecar = join(
  import.meta.dir,
  "../fixtures/installed_launch_sidecar_probe.ts",
);
const record = {
  schema: 6,
  kind: "local-development",
  name: "Early Facts",
  root: "/Applications/Early Facts.app/Contents/Resources/app",
  version: "1.2.3",
  resourcesRoot: "/Applications/Early Facts.app/Contents/Resources",
};

function observe(
  value: unknown,
  withPreload = true,
  sidecarOrder: "none" | "first" | "last" = "none",
) {
  return Bun.spawnSync({
    cmd: [
      process.execPath,
      `--define=__KELD_HOST_LAUNCH_FACTS__:${value === undefined ? "undefined" : JSON.stringify(value)}`,
      '--define=process.env.KELD_NATIVE_WINDOW_FACADE:"0"',
      ...(sidecarOrder === "first" ? [`--preload=${sidecar}`] : []),
      ...(withPreload ? [`--preload=${preload}`] : []),
      ...(sidecarOrder === "last" ? [`--preload=${sidecar}`] : []),
      "run",
      entry,
    ],
    env: {
      ...process.env,
      BUN_OPTIONS: "",
      KELD_APP_LINK: `1#${"ab".repeat(32)}`,
      KELD_RESOURCES_PATH: "/decoy",
      KELD_IS_PACKAGED: "true",
    },
    stdout: "pipe",
    stderr: "pipe",
    timeout: 4_000,
  });
}

function result(child: ReturnType<typeof observe>) {
  expect(child.exitCode).toBe(0);
  expect(child.stderr.toString()).toBe("");
  const line = child.stdout
    .toString()
    .split("\n")
    .find((value) => value.startsWith("GH1404_EARLY_FACTS "));
  expect(line).toBeDefined();
  return JSON.parse(line!.slice("GH1404_EARLY_FACTS ".length));
}

test("installed preload supplies immutable process facts before an entry dependency and preserves Bun argv", () => {
  const observed = result(observe(record));
  expect(observed).toEqual({
    early: {
      type: "browser",
      defaultApp: true,
      resourcesPath: record.resourcesRoot,
      execPath: process.execPath,
      argv: [process.execPath, entry],
      defaultDescriptor: {
        value: true,
        writable: false,
        enumerable: true,
        configurable: false,
      },
      resourcesDescriptor: {
        value: record.resourcesRoot,
        writable: false,
        enumerable: true,
        configurable: true,
      },
    },
    isPackaged: true,
    appPath: record.root,
    resourcesPath: record.resourcesRoot,
    sameArgvObject: true,
    userArguments: [],
  });
});

test("without the installed preload the early dependency misses facts even though facade import later supplies them", () => {
  const observed = result(observe(record, false));
  expect(observed.early.type).toBeNull();
  expect(observed.early.defaultApp).toBeNull();
  expect(observed.early.resourcesPath).toBeNull();
  expect(observed.isPackaged).toBe(true);
  expect(observed.resourcesPath).toBe(record.resourcesRoot);
});

test("installed Host two-preload order supplies facts before an application-side transport dependency", () => {
  const observed = result(observe(record, true, "last"));
  expect(observed.early.defaultApp).toBe(true);
  expect(observed.early.resourcesPath).toBe(record.resourcesRoot);
});

test("the old sidecar-first order is a negative control that misses early facts", () => {
  const observed = result(observe(record, true, "first"));
  expect(observed.early.defaultApp).toBeNull();
  expect(observed.early.resourcesPath).toBeNull();
  expect(observed.isPackaged).toBe(true);
  expect(observed.resourcesPath).toBe(record.resourcesRoot);
});

test("missing forged mixed and unsupported installed facts refuse before the first entry dependency", () => {
  for (const rejected of [
    undefined,
    { ...record, kind: "development" },
    { ...record, schema: 4 },
    { ...record, schema: 5 },
    { ...record, schema: 7 },
    { ...record, resourcesRoot: "/foreign" },
    { ...record, root: "/foreign/app" },
    { ...record, grant: "all" },
    { schema: 3, kind: "development", name: "Dev", root: "/stage", paths: {} },
  ]) {
    const child = observe(rejected);
    expect(child.exitCode).not.toBe(0);
    expect(child.stderr.toString()).toContain("KELD-IPC-029:");
    expect(child.stdout.toString()).not.toContain("GH1404_DEPENDENCY_REACHED");
  }
});

test("a conflicting resourcesPath prevents every process-property write", () => {
  const target = { versions: {} };
  Object.defineProperty(target, "resourcesPath", {
    value: "/foreign",
    enumerable: true,
    configurable: true,
  });
  expect(() =>
    installMainProcessFacts(target, { resourcesPath: record.resourcesRoot }),
  ).toThrow("KELD-COMPAT-014");
  expect(Object.hasOwn(target, "type")).toBe(false);
  expect(Object.hasOwn(target, "defaultApp")).toBe(false);
  expect(Object.hasOwn(target.versions, "electron")).toBe(false);
  expect(Reflect.get(target, "resourcesPath")).toBe("/foreign");
});

test("a non-extensible versions owner refuses before any process fact write", () => {
  const target = { versions: Object.preventExtensions({}) };
  expect(() =>
    installMainProcessFacts(target, { resourcesPath: record.resourcesRoot }),
  ).toThrow("KELD-COMPAT-014: process.versions.electron");
  expect(Reflect.ownKeys(target)).toEqual(["versions"]);
  expect(Reflect.ownKeys(target.versions)).toEqual([]);
});

test("a non-extensible owner with every fact installed permits an idempotent read", () => {
  const target = { versions: {} };
  installMainProcessFacts(target, { resourcesPath: record.resourcesRoot });
  Object.preventExtensions(target);
  Object.preventExtensions(target.versions);
  expect(() =>
    installMainProcessFacts(target, { resourcesPath: record.resourcesRoot }),
  ).not.toThrow();
});

// Only an installed macOS application starts with this preload.
test.skipIf(process.platform === "win32")(
  "application code cannot load a package from a folder above the application",
  () => {
    const folder = realpathSync(mkdtempSync(join(tmpdir(), "keld-outside-")));
    const resourcesRoot = join(folder, "Demo.app/Contents/Resources");
    const root = join(resourcesRoot, "app");
    const write = (path: string, text: string) => {
      const file = join(folder, path);
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(file, text);
    };
    const app = "Demo.app/Contents/Resources/app";
    const requireOnly = '{"exports":{"require":"./index.js"}}';
    const extension = join(folder, "user-data/extension.cjs");
    try {
      write("node_modules/outside/index.js", "module.exports = 'outside';");
      write("node_modules/outside/sub.js", "module.exports = 'outside';");
      write("node_modules/.outside/index.js", "module.exports = 'outside';");
      write("node_modules/outside-cjs/package.json", requireOnly);
      write("node_modules/outside-cjs/index.js", "module.exports = 'outside';");
      write("user-data/node_modules/own/index.js", "module.exports = 'own';");
      write("user-data/extension.cjs", "module.exports = require('own');");
      write(
        `${app}/node_modules/inside/index.js`,
        "module.exports = 'inside';",
      );
      write(
        `${app}/node_modules/inside.js/index.js`,
        "module.exports = 'inside.js';",
      );
      write(`${app}/node_modules/inside-cjs/package.json`, requireOnly);
      write(
        `${app}/node_modules/inside-cjs/index.js`,
        "module.exports = 'inside';",
      );
      write(
        `${app}/package.json`,
        JSON.stringify({
          imports: {
            "#import-outside": { import: "outside", require: "inside" },
            "#require-outside": { import: "inside", require: "outside" },
          },
        }),
      );
      write(`${app}/index.js`, "module.exports = 'index';");
      write(`${app}/static.mjs`, "import 'outside'; console.log('LOADED');");
      write(
        `${app}/main.cjs`,
        `const seen = {};
const load = async (name, run) => {
  try { seen[name] = await run(); } catch (error) { seen[name] = error.code; }
};
(async () => {
  await load("require", () => require("outside"));
  await load("requireOnly", () => require("outside-cjs"));
  await load("createRequire", () => require("node:module").createRequire(__filename)("outside"));
  await load("resolve", () => require.resolve("outside"));
  await load("import", async () => (await import("outside")).default);
  for (const name of ["#import-outside", "#require-outside"]) {
    await load("require " + name, () => require(name));
    await load("import " + name, async () => (await import(name)).default);
  }
  await load("missing", () => require("no-such-package"));
  await load("missingDotted", () => require("no-such-package.js"));
  await load("missingDottedImport", () => import("no-such-package.js"));
  await load("outsideDotted", () => require("outside/sub.js"));
  await load("outsideDotFirst", () => require(".outside"));
  await load("relative", () => [require("."), require("./"), require("../app")].join());
  await load("insideDotted", () => require("inside.js"));
  const resolve = Bun.resolveSync;
  let calls = 0;
  Bun.resolveSync = (...input) => (calls++, resolve(...input));
  await load("insideDottedImport", async () => (await import("inside.js")).default);
  Bun.resolveSync = resolve;
  seen.resolverCalls = calls;
  await load("inside", () => require("inside"));
  await load("insideRequireOnly", () => require("inside-cjs"));
  await load("builtin", () => typeof require("fs").readFileSync);
  await load("chosenPath", () => require(${JSON.stringify(extension)}));
  await load("chosenUrl", async () => (await import(${JSON.stringify(pathToFileURL(extension).href)})).default);
  console.log(JSON.stringify(seen));
})();
`,
      );
      const facts = { ...record, name: "Demo", root, resourcesRoot };
      const run = (entry: string) =>
        Bun.spawnSync({
          cmd: [
            process.execPath,
            "--no-install",
            `--define=__KELD_HOST_LAUNCH_FACTS__:${JSON.stringify(facts)}`,
            `--preload=${preload}`,
            entry,
          ],
          cwd: root,
          env: { ...process.env, BUN_OPTIONS: "" },
          stdout: "pipe",
          stderr: "pipe",
          timeout: 4_000,
        });
      const main = run("main.cjs");
      expect(main.stderr.toString()).toBe("");
      expect(JSON.parse(main.stdout.toString())).toEqual({
        require: "MODULE_NOT_FOUND",
        requireOnly: "MODULE_NOT_FOUND",
        createRequire: "MODULE_NOT_FOUND",
        resolve: "MODULE_NOT_FOUND",
        import: "ERR_MODULE_NOT_FOUND",
        "require #import-outside": "inside",
        "import #import-outside": "ERR_MODULE_NOT_FOUND",
        "require #require-outside": "MODULE_NOT_FOUND",
        "import #require-outside": "inside",
        missing: "MODULE_NOT_FOUND",
        missingDotted: "MODULE_NOT_FOUND",
        missingDottedImport: "ERR_MODULE_NOT_FOUND",
        outsideDotted: "MODULE_NOT_FOUND",
        outsideDotFirst: "MODULE_NOT_FOUND",
        relative: "index,index,index",
        insideDotted: "inside.js",
        insideDottedImport: "inside.js",
        // More calls mean that the rule calls itself for a name with a dot.
        resolverCalls: 1,
        inside: "inside",
        insideRequireOnly: "inside",
        builtin: "function",
        chosenPath: "own",
        chosenUrl: "own",
      });
      const statically = run("static.mjs");
      expect(statically.exitCode).not.toBe(0);
      expect(statically.stdout.toString()).toBe("");
      expect(statically.stderr.toString()).toContain(
        'Cannot find package "outside" in this application',
      );
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  },
);
