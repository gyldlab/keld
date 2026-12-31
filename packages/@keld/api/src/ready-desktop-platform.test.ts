import { expect, test } from "bun:test";
import {
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const role = join(import.meta.dir, "ready-desktop-platform.test-role.ts");
const transport = resolve(import.meta.dir, "../../kipc/src/transport.ts");
const apiRoot = realpathSync(resolve(import.meta.dir, ".."));
const electronSource = realpathSync(
  resolve(import.meta.dir, "../../electron/src"),
);
const electronFiles = [
  "screen.ts",
  "native-theme.ts",
  "unsupported.ts",
  "session.ts",
  "session-unsupported.ts",
] as const;
const apiManifest = JSON.parse(
  readFileSync(join(apiRoot, "package.json"), "utf8"),
) as { exports?: Record<string, string> };
const appExport = apiManifest.exports?.["./internal/app"];
if (appExport !== "./src/app.ts")
  throw new Error(
    "GH481 test requires the canonical ./internal/app source export",
  );
const canonicalApp = realpathSync(resolve(apiRoot, appExport));
if (canonicalApp !== realpathSync(join(import.meta.dir, "app.ts")))
  throw new Error(
    "GH481 test resolved ./internal/app outside canonical app.ts",
  );

function sourceFixture(withMapping: boolean): {
  root: string;
  sourceRoot: string;
} {
  const root = realpathSync(
    mkdtempSync(join(tmpdir(), "keld-gh481-electron-source-")),
  );
  const sourceRoot = join(root, "src");
  mkdirSync(sourceRoot);
  for (const name of electronFiles) {
    const source = join(electronSource, name);
    const sourceMetadata = lstatSync(source);
    if (!sourceMetadata.isFile() || sourceMetadata.isSymbolicLink())
      throw new Error(
        "GH481 Electron source must be a regular non-symlink file",
      );
    if (realpathSync(source) !== source)
      throw new Error("GH481 Electron source realpath changed unexpectedly");
    const bytes = readFileSync(source);
    const destination = join(sourceRoot, name);
    writeFileSync(destination, bytes);
    expect(readFileSync(destination)).toEqual(bytes);
    expect(realpathSync(destination)).toBe(destination);
  }
  if (withMapping)
    writeFileSync(
      join(root, "tsconfig.json"),
      JSON.stringify(
        {
          compilerOptions: {
            module: "Preserve",
            moduleResolution: "Bundler",
            paths: {
              "@keld/api/internal/app": [canonicalApp],
              "@keld/kipc": [transport],
            },
          },
        },
        null,
        2,
      ) + "\n",
    );
  return { root, sourceRoot };
}

const qualifiedMacDevFacts = {
  schema: 3,
  kind: "development",
  name: "gh481-s1",
  root: "/qualified-native-stage",
  paths: {},
  locale: "en-US",
};

const qualifiedWindowsDevFacts = {
  schema: 3,
  kind: "development",
  name: "gh1184-windows-s1",
  root: "\\\\?\\D:\\qualified-native-stage",
  version: "31.7.0",
  paths: {},
  locale: "en-US",
};

test("GH481 real Electron source fails closed without the test-owned API export mapping", () => {
  const fixture = sourceFixture(false);
  try {
    const child = Bun.spawnSync({
      cmd: [
        process.execPath,
        "--no-install",
        "--no-env-file",
        "-e",
        `await import(${JSON.stringify(pathToFileURL(join(fixture.sourceRoot, "screen.ts")).href)})`,
      ],
      cwd: apiRoot,
      stdin: "ignore",
      stdout: "pipe",
      stderr: "pipe",
      timeout: 5_000,
    });
    const stderr = child.stderr.toString();
    expect(child.exitCode).not.toBe(0);
    expect(stderr).toContain("Cannot find module '@keld/api/internal/app'");
    expect(stderr).toContain(join(fixture.sourceRoot, "screen.ts"));
  } finally {
    rmSync(fixture.root, { recursive: true, force: true });
  }
});

for (const mode of [
  "other-facade",
  "other-renderer",
  "windows-facts",
  "windows-no-mirror",
  "windows-desktop-valid",
  "windows-desktop-missing",
  "windows-desktop-invalidated",
  "windows-desktop-no-mirror",
  "installed-basic",
  "installed-original",
  "installed-original-missing",
  "installed-original-invalidated",
  "installed-original-no-mirror",
  "installed-renderer",
  "mac-valid",
  "mac-missing",
  "mac-no-mirror",
  "mac-invalidated",
]) {
  test(`GH481 S1 platform/Ready/zero-effect ${mode}`, () => {
    const fixture = sourceFixture(true);
    try {
      // Use the same immutable target and canonical schema3 decoder as Host.
      // Facts alone do not select Windows desktop S1. The added modes carry
      // its separate immutable Host capability; the old nine oracles remain.
      // Synthetic development facts exercise the selector, not a shipping
      // producer: historical Guardian dev currently emits undefined. Installed
      // input reuses the codec fixture. No case claims native qualification.
      const windows = mode.startsWith("windows-");
      const installed = JSON.parse(
        readFileSync(
          resolve(
            import.meta.dir,
            "../../kipc/test/fixtures/installed-launch-facts-v7.json",
          ),
          "utf8",
        ),
      );
      const payload = windows
        ? JSON.stringify(qualifiedWindowsDevFacts)
        : mode === "installed-basic"
          ? JSON.stringify({
              schema: 6,
              kind: installed.kind,
              name: installed.name,
              version: installed.version,
              root: installed.root,
              resourcesRoot: installed.resourcesRoot,
            })
          : mode.startsWith("installed-")
            ? JSON.stringify(installed)
            : mode.startsWith("mac-")
              ? JSON.stringify(qualifiedMacDevFacts)
              : "undefined";
      const child = Bun.spawnSync({
        cmd: [
          process.execPath,
          "--no-install",
          "--no-env-file",
          `--define=process.env.KELD_NATIVE_WINDOW_FACADE:"${mode.endsWith("renderer") ? "0" : "1"}"`,
          `--define=__KELD_WINDOWS_HOST__:${windows}`,
          `--define=__KELD_WINDOWS_DESKTOP_SNAPSHOT__:${mode.startsWith("windows-desktop-")}`,
          `--define=__KELD_HOST_LAUNCH_FACTS__:${payload}`,
          `--preload=${transport}`,
          role,
          mode,
          fixture.sourceRoot,
        ],
        stdin: "ignore",
        stdout: "pipe",
        stderr: "pipe",
        timeout: 5_000,
      });
      expect(
        child.exitCode,
        child.stdout.toString() + child.stderr.toString(),
      ).toBe(0);
      expect(child.stdout.toString()).toBe(`PASS GH481 ${mode}\n`);
      expect(child.stderr.toString()).toBe("");
    } finally {
      rmSync(fixture.root, { recursive: true, force: true });
    }
  });
}
