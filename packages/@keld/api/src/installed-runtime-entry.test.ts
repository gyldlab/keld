// Exercises the generated entry and the original argv handoff only.
// The tiny test provider cannot qualify Host admission or the native package.
import { expect, test } from "bun:test";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

test("installed bootstrap exposes the original entry without the internal selector", () => {
  const root = mkdtempSync(join(tmpdir(), "keld installed entry-"));
  try {
    const bootstrap = join(root, "keld-installed-runtime-entry.mjs");
    const original = join(root, "original.mjs");
    for (const pkg of ["api", "kipc"]) {
      const provider = join(root, "node_modules", "@keld", pkg);
      mkdirSync(provider, { recursive: true });
      writeFileSync(join(provider, "package.json"), '{"type":"module"}');
    }
    writeFileSync(
      join(root, "node_modules", "@keld", "api", "app.js"),
      `export async function bootHostSelectedEntry(load) {
        globalThis.testArgv = process.argv;
        await load();
      }`,
    );
    writeFileSync(
      join(root, "node_modules", "@keld", "kipc", "transport.js"),
      `export const runtimeProcessFactsSelected = true;
       export function linkError(code, detail) { return new Error(code + ": " + detail); }`,
    );
    writeFileSync(
      original,
      `console.log(JSON.stringify({
        entry: process.argv[1],
        args: process.argv.slice(2),
        sameArray: process.argv === globalThis.testArgv
      }));`,
    );
    writeFileSync(
      bootstrap,
      readFileSync(
        new URL("./installed-runtime-entry.mjs", import.meta.url),
        "utf8",
      ).replaceAll("__KELD_SELECTED_ENTRY__", "original.mjs"),
    );
    const child = Bun.spawnSync({
      cmd: [
        process.execPath,
        "--no-install",
        "--no-env-file",
        bootstrap,
        original,
      ],
      env: { ...process.env, BUN_OPTIONS: "", NODE_OPTIONS: "" },
      stdout: "pipe",
      stderr: "pipe",
      timeout: 4_000,
    });
    expect(child.exitCode).toBe(0);
    expect(child.stderr.toString()).toBe("");
    expect(JSON.parse(child.stdout.toString())).toEqual({
      entry: original,
      args: [],
      sameArray: true,
    });
  } finally {
    rmSync(root, { force: true, recursive: true });
  }
});
