/** Electron's main process outlives an error nobody handled; Bun's does not. */
import { expect, test } from "bun:test";
import { fileURLToPath } from "node:url";

function run(
  body: string,
  ready = false,
  before = "",
): { code: number; out: string; err: string } {
  const entry = fileURLToPath(new URL("./index.ts", import.meta.url));
  const app = fileURLToPath(new URL("./app.ts", import.meta.url));
  const host = fileURLToPath(new URL("../../api/src/app.ts", import.meta.url));
  const child = Bun.spawnSync({
    cmd: [
      process.execPath,
      "--no-install",
      "--no-env-file",
      "-e",
      before
        ? `${before}\nawait import(${JSON.stringify(entry)});\n${body}`
        : `import { app } from ${JSON.stringify(entry)};
       import { app as host } from ${JSON.stringify(host)};
       import { emitNativeAppEvent } from ${JSON.stringify(app)};
       void app; void emitNativeAppEvent; ${ready ? "host.isReady = () => true;" : ""}\n${body}`,
    ],
    stdout: "pipe",
    stderr: "pipe",
    timeout: 4_000,
  });
  return {
    code: child.exitCode,
    out: child.stdout.toString(),
    err: child.stderr.toString(),
  };
}
const ALIVE = `setTimeout(() => console.log("ALIVE"), 50);`;

test("an unawaited rejection is reported and the application keeps running", () => {
  const { code, out, err } = run(
    `${ALIVE} (async () => { throw new Error("load refused"); })();`,
  );
  expect(code, err).toBe(0);
  expect(out).toBe("ALIVE\n");
  expect(err).toContain("KELD unhandled promise rejection:");
  expect(err).toContain("load refused");
});

test("the application's own listener replaces the default report", () => {
  const { code, out, err } = run(
    `${ALIVE} process.on("unhandledRejection", (e) => console.log("own", e.message));
     (async () => { throw new Error("load refused"); })();`,
  );
  expect(code, err).toBe(0);
  expect(out).toBe("own load refused\nALIVE\n");
  expect(err).toBe("");
});

test("an application that fails to start still ends with a failure", () => {
  for (const ready of [false, true])
    for (const failure of [
      `throw new Error("startup")`,
      `await Promise.reject(new Error("startup"))`,
    ]) {
      const { code, out, err } = run(`${ALIVE} ${failure};`, ready);
      expect(code).toBe(1);
      expect(out).toBe("");
      expect(err).toContain("startup");
    }
});

test("an uncaught exception is reported and a started application keeps running", () => {
  for (const later of ["setTimeout", "queueMicrotask", "process.nextTick"]) {
    const { code, out, err } = run(
      `${ALIVE} ${later}(() => { throw new Error("listener failed"); }, 1);`,
      true,
    );
    expect(code, `${later} ${err}`).toBe(0);
    expect(out).toBe("ALIVE\n");
    expect(err).toContain("KELD uncaught exception:");
    expect(err).toContain("listener failed");
  }
});

test("the application's own exception listener replaces the default report", () => {
  const { code, out, err } = run(
    `${ALIVE} process.on("uncaughtException", (e) => console.log("own", e.message));
     setTimeout(() => { throw new Error("listener failed"); }, 1);`,
    true,
  );
  expect(code, err).toBe(0);
  expect(out).toBe("own listener failed\nALIVE\n");
  expect(err).toBe("");
});

test("a one-time listener replaces the default report wherever it was added", () => {
  for (const [event, failure] of [
    [
      "uncaughtException",
      `setTimeout(() => { throw new Error("early"); }, 1);`,
    ],
    ["unhandledRejection", `(async () => { throw new Error("early"); })();`],
  ] as const) {
    const listen = `process.once("${event}", (e) => console.log("own", e.message));`;
    for (const { code, out, err } of [
      run(`${ALIVE} ${failure}`, false, listen),
      run(`${ALIVE} ${listen} ${failure}`),
    ]) {
      expect(code, `${event} ${err}`).toBe(0);
      expect(out).toBe("own early\nALIVE\n");
      expect(err).toBe("");
    }
  }
});

test("an uncaught exception before the application is ready ends it", () => {
  const { code, out, err } = run(
    `${ALIVE} setTimeout(() => { throw new Error("too early"); }, 1);`,
  );
  expect(code).toBe(1);
  expect(out).toBe("");
  expect(err).toContain("too early");
});

test("an exception in an application listener is reported and stops nothing", () => {
  for (const ready of [false, true]) {
    const { code, out, err } = run(
      `${ALIVE}
       app.on("activate", () => { throw new Error("listener failed"); });
       app.on("activate", () => console.log("next listener"));
       emitNativeAppEvent("activate");`,
      ready,
    );
    expect(code, err).toBe(0);
    expect(out).toBe("next listener\nALIVE\n");
    expect(err).toContain("KELD application listener error:");
    expect(err).toContain("listener failed");
  }
});
