import { expect, test } from "bun:test";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const repo = resolve(import.meta.dir, "../../../..");
const driver = join(import.meta.dir, "../fixtures/staged-api-bundle.ts");

function bundle(entry: string, sibling?: string): string {
  const stage = mkdtempSync(join(tmpdir(), "keld-staged-api-bundle-"));
  try {
    const source = join(stage, "entry.ts");
    const output = join(stage, "main.ts");
    writeFileSync(source, entry);
    if (sibling !== undefined) {
      writeFileSync(join(stage, "transport.ts"), sibling);
    }
    const result = Bun.spawnSync(
      [process.execPath, "--no-install", driver, source, output],
      { cwd: repo, stdout: "pipe", stderr: "pipe" },
    );
    expect({
      exit: result.exitCode,
      stderr: new TextDecoder().decode(result.stderr),
    }).toEqual({ exit: 0, stderr: "" });
    return readFileSync(output, "utf8");
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
}

test("staged API bundle retains a single external transport sidecar", () => {
  const app = JSON.stringify(join(repo, "packages/@keld/api/src/app.ts"));
  const transport = JSON.stringify(
    join(repo, "packages/@keld/kipc/src/transport.ts"),
  );
  const output = bundle(
    [
      "import { app } from " + app + ";",
      "import { nativeFacadeBootSelected, isCallError } from " +
        transport +
        ";",
      "console.log(app.whenReady, nativeFacadeBootSelected, isCallError);",
    ].join("\n"),
  );
  expect(output).toContain('from "./kipc-transport.ts"');
  expect(output).not.toContain("class WorkerLink");
});

test("staged API bundle leaves unrelated relative transport imports local", () => {
  const output = bundle(
    'import { marker } from "./transport.ts"; console.log(marker);',
    'export const marker = "W09_UNRELATED_TRANSPORT_CONTROL";',
  );
  expect(output).toContain("W09_UNRELATED_TRANSPORT_CONTROL");
  expect(output).not.toContain("./kipc-transport.ts");
});
