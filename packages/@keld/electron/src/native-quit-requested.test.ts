// Source contracts only; injected selection/Source data is not Host/native qualification.
import { expect, test } from "bun:test";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

test("spawned Bun fixtures use native paths, including URL-escaped names", () => {
  const directory = mkdtempSync(join(tmpdir(), "keld-electron-url-path-"));
  try {
    const script = join(directory, "fixture space %.ts");
    writeFileSync(script, 'console.log("FIXTURE_PATH_OK");\n');
    const scriptURL = pathToFileURL(script);
    const run = (filename: string) =>
      Bun.spawnSync({
        cmd: [process.execPath, "--no-install", "--no-env-file", filename],
        stdout: "pipe",
        stderr: "pipe",
        timeout: 4000,
      });
    const valid = run(fileURLToPath(scriptURL));
    expect(valid.exitCode, valid.stderr.toString()).toBe(0);
    expect(valid.stdout.toString()).toBe("FIXTURE_PATH_OK\n");

    // The legacy URL pathname is not a native path on Windows and leaves URL
    // escapes in the filename on POSIX. A missing file must also fail closed.
    const malformed = run(scriptURL.pathname);
    expect(malformed.exitCode).not.toBe(0);
    expect(malformed.stdout.toString()).not.toContain("FIXTURE_PATH_OK");
    const missing = run(fileURLToPath(new URL("./missing.ts", scriptURL)));
    expect(missing.exitCode).not.toBe(0);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

const developmentFacts = {
  schema: 5,
  kind: "development",
  name: "model",
  root: "/selected",
  paths: {},
  originalResourcePolicy: {
    contract: "gh473-original-editor-offline/v1",
    graphSha256: `sha256:${"1".repeat(64)}`,
    policySha256: `sha256:${"2".repeat(64)}`,
    windowKey: "editor",
    selector: "original-editor-offline",
  },
};
const installedFacts = JSON.parse(
  readFileSync(
    new URL(
      "../../kipc/test/fixtures/installed-launch-facts-v7.json",
      import.meta.url,
    ),
    "utf8",
  ),
) as Record<string, unknown>;
const modes = [
  "request",
  "request-error",
  "closed-after-quit",
  "kept-after-quit",
  "veto",
  "zero",
  "zero-veto-retry",
  "zero-throw-retry",
  "zero-replace",
  "zero-duplicate",
  "multi",
  "missing-selection",
  "pre-ready",
  "same-drain",
  "same-drain-retired",
  "late-observer",
  "late-observer-duplicate",
  "late-observer-retired",
  "late-observer-quit",
  "same-drain-intents",
  "same-drain-intents-retired",
  "same-drain-intents-replaced",
  "same-drain-intents-observer-retires",
  "same-drain-intents-late-listener",
  "same-drain-intents-replay-gap",
  "same-drain-intents-ended-after-ready",
  "same-drain-intents-quit-veto",
  "same-drain-intents-overflow",
  "same-drain-intents-will-finish-launching",
  "same-drain-intents-will-finish-launching-after-ready",
  "optional-file-missing",
  "optional-reopen-missing",
  "capacity-byte-quit-veto",
  "capacity-record-quit-veto",
  "full-data-quit-before-live-activate",
  "listener-enroll-during-flush",
  "listener-reenroll-during-flush",
  "listener-continuous-during-flush",
  "retired",
  "ended",
  "wrong-session",
  "observer-retires",
  "facade-disabled",
  "runtime-disabled",
  "scope-stale-window",
  "scope-noncurrent-document",
  "scope-unfinished-document",
  "scope-destroyed-window",
  "scope-refused-close",
  "scope-retired",
  "scope-ended",
  "scope-replaced-session",
];
const cases = [developmentFacts, installedFacts].flatMap((facts) =>
  modes.map((mode) => ({ facts, mode })),
);
cases.push({
  mode: "schema-denied",
  facts: {
    schema: 6,
    kind: installedFacts.kind,
    name: installedFacts.name,
    version: installedFacts.version,
    root: installedFacts.root,
    resourcesRoot: installedFacts.resourcesRoot,
  },
});

for (const { facts, mode } of cases) {
  test(`qualified native Quit intent uses the existing Source/app.quit owner: schema ${facts.schema}, ${mode}`, () => {
    const selected =
      mode === "missing-selection"
        ? {
            schema: 4,
            kind: "development",
            name: "model",
            root: "/selected",
            paths: {},
          }
        : facts;
    const child = Bun.spawnSync({
      cmd: [
        process.execPath,
        "--no-install",
        "--no-env-file",
        `--define=__KELD_HOST_LAUNCH_FACTS__:${JSON.stringify(selected)}`,
        `--define=__KELD_RUNTIME_PROCESS_FACTS__:${mode !== "runtime-disabled"}`,
        fileURLToPath(
          new URL("../fixtures/native_quit_requested.ts", import.meta.url),
        ),
        mode,
      ],
      env: {
        ...process.env,
        KELD_NATIVE_WINDOW_FACADE: mode === "facade-disabled" ? "0" : "1",
      },
      stdout: "pipe",
      stderr: "pipe",
      timeout: 4000,
    });
    expect(
      child.exitCode,
      child.stdout.toString() + child.stderr.toString(),
    ).toBe(0);
    if (mode === "request-error") {
      expect(child.stderr.toString()).toContain(
        "KELD native menu Quit failed;",
      );
      expect(child.stderr.toString()).toContain(
        "KELD-IPC-006: controlled original RequestClose failure",
      );
    } else if (mode === "zero-throw-retry") {
      expect(child.stderr.toString()).toContain("controlled will-quit throw");
    } else if (mode === "zero-replace") {
      expect(child.stderr.toString()).toContain("KELD-COMPAT-012");
    } else if (mode === "multi") {
      expect(child.stderr.toString()).toContain(
        "KELD native menu Quit failed;",
      );
      expect(child.stderr.toString()).toContain("KELD-COMPAT-012");
    } else expect(child.stderr.toString()).toBe("");
    expect(child.stdout.toString()).toBe(
      `PASS native-quit-requested-source ${mode}\n`,
    );
  }, 5_000);
}
