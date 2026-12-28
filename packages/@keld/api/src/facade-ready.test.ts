import { expect, test } from "bun:test";
import { join } from "node:path";

for (const mode of ["win32", "darwin", "darwin-refused"]) {
  test(`native facade readiness: ${mode}`, () => {
    const child = Bun.spawnSync({
      cmd: [
        process.execPath,
        join(import.meta.dir, "facade-ready.test-role.ts"),
        mode,
      ],
      env: { ...process.env, KELD_NATIVE_WINDOW_FACADE: "1" },
      stdin: "ignore",
      stdout: "pipe",
      stderr: "pipe",
      timeout: 5000,
    });
    expect(child.exitCode, child.stderr.toString()).toBe(0);
    expect(child.stdout.toString().trim()).toBe(
      `PASS facade readiness ${mode}`,
    );
  });
}
