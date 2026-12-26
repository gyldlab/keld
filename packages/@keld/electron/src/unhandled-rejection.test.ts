/** Electron's main process outlives a promise nobody awaited; Bun's does not. */
import { expect, test } from "bun:test";
import { fileURLToPath } from "node:url";

function run(body: string): { code: number; out: string; err: string } {
  const entry = fileURLToPath(new URL("./index.ts", import.meta.url));
  const child = Bun.spawnSync({
    cmd: [
      process.execPath,
      "--no-install",
      "--no-env-file",
      "-e",
      `import { app } from ${JSON.stringify(entry)}; void app;\n${body}`,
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
  for (const failure of [
    `throw new Error("startup")`,
    `await Promise.reject(new Error("startup"))`,
  ]) {
    const { code, out, err } = run(`${ALIVE} ${failure};`);
    expect(code).toBe(1);
    expect(out).toBe("");
    expect(err).toContain("startup");
  }
});
