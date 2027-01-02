/**
 * GH-569: the one-`electron`-module contract and the main-role `process.*` facts, one
 * case per cell of `electron-module-process-v1`
 * (`crates/keld-compat/fixtures/module-process-corpus/`). Each case derives a verdict
 * from what Keld does and compares it with the cell's `expected_verdict`, so an
 * unexpected pass fails like a regression: the implementing change flips the cell.
 * Goldens come from Electron 44.4.5 (`electron-reference.json`). The cells declare
 * macOS only, so their cases are skipped, and `unknown`, elsewhere.
 */
import { afterAll, expect, test } from "bun:test";
import {
  mkdirSync,
  mkdtempSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import manifest from "../../../../crates/keld-compat/fixtures/module-process-corpus/corpus.json";
import golden from "../../../../crates/keld-compat/fixtures/module-process-corpus/electron-reference.json";

const FLAGS = {
  "process.default-app.domain": "defaultApp",
  "process.mas.domain": "mas",
  "process.windows-store.domain": "windowsStore",
  "process.sandboxed.domain": "sandboxed",
  "process.context-isolated.main": "contextIsolated",
} as const;

interface Fact {
  kind: string;
  value?: unknown;
}
type Facts = Record<
  (typeof FLAGS)[keyof typeof FLAGS] | "type" | "resourcesPath",
  Fact
>;
interface Observation {
  early: Facts & { argv: string[] };
  after: Facts;
  same: Record<string, boolean>;
  namespace: string[];
  defaultKeys: string[];
  electron: string;
}

// A dependency the app imports before `electron`, in the launch shape of `keld dev`:
// the transport preload and the Host's development launch facts.
function observe(): Observation {
  const root = mkdtempSync(join(tmpdir(), "keld-gh569-"));
  afterAll(() => rmSync(root, { recursive: true, force: true }));
  const early = join(root, "node_modules/early");
  mkdirSync(early, { recursive: true });
  symlinkSync(
    join(import.meta.dir, ".."),
    join(root, "node_modules/electron"),
    "junction",
  );
  writeFileSync(
    join(early, "index.js"),
    `export const read = () => Object.fromEntries(
  ["type", "defaultApp", "mas", "windowsStore", "sandboxed", "contextIsolated", "resourcesPath"]
    .map((name) => [name, { kind: typeof process[name], value: process[name] }]),
);
export const early = { ...read(), argv: [...process.argv] };
`,
  );
  writeFileSync(
    join(root, "main.mjs"),
    `import { early, read } from "early";
const load = (name) => import(name).catch(() => undefined);
const electron = await load("electron");
const same = {};
for (const name of ["main", "renderer", "common", "utility"])
  same[name] = (await load("electron/" + name)) === electron;
console.log(JSON.stringify({
  early,
  after: read(),
  same,
  namespace: Object.keys(electron).filter((key) => key !== "default"),
  defaultKeys: Object.keys(electron.default),
  electron: process.versions.electron,
}));
`,
  );
  const facts = { schema: 1, kind: "development", name: "gh569", root };
  const child = Bun.spawnSync({
    cmd: [
      process.execPath,
      "--no-install",
      "--no-env-file",
      `--define=__KELD_HOST_LAUNCH_FACTS__:${JSON.stringify(facts)}`,
      `--preload=${join(import.meta.dir, "../../kipc/src/transport.ts")}`,
      join(root, "main.mjs"),
      ...golden.userArgs,
    ],
    env: { ...process.env, KELD_NATIVE_WINDOW_FACADE: "1" },
    timeout: 10_000,
  });
  if (child.exitCode !== 0) throw new Error(child.stderr.toString());
  return JSON.parse(child.stdout.toString()) as Observation;
}

const macos = process.platform === "darwin";
const seen = macos ? observe() : (undefined as unknown as Observation);
const verdict = (ok: boolean) => (ok ? "pass" : "fail");
/** A cell with no admitted Electron sentence cannot pass; a broken one still fails. */
const unscored = (holds: boolean) => (holds ? "unknown" : "fail");

function observed(operation: string): string {
  switch (operation) {
    case "resolver.documented-aliases.identity":
      return verdict(seen.same.main && seen.same.renderer && seen.same.common);
    case "resolver.utility.identity":
      return unscored(seen.same.utility);
    case "resolver.esm-export-set": {
      const equal =
        seen.namespace.toSorted().join() === seen.defaultKeys.toSorted().join();
      return equal ? "pass" : "unknown";
    }
    case "process.early.type":
      return verdict(seen.early.type.value === golden.earlyType);
    case "process.argv.default-app.user-args": {
      const offset = seen.early.defaultApp.value === true ? 2 : 1;
      return verdict(
        Bun.deepEquals(seen.early.argv.slice(offset), golden.userArgs),
      );
    }
    case "process.resources-path.string":
      return verdict(
        seen.early.resourcesPath.kind === golden.facts.resourcesPath.kind,
      );
    case "process.versions.electron.honesty":
      return unscored(seen.electron !== golden.electron);
    default: {
      // Electron's main process has each flag `true` or `undefined`, never `false`.
      const name = FLAGS[operation as keyof typeof FLAGS];
      const reference: Fact = golden.facts[name];
      return verdict(
        [seen.early[name], seen.after[name]].every(
          (fact) => fact.kind === "undefined" || fact.value === reference.value,
        ),
      );
    }
  }
}

for (const cell of manifest.cells) {
  test.skipIf(!macos)(cell.operation_id, () => {
    expect(observed(cell.operation_id)).toBe(cell.expected_verdict);
  });
}

test("the Electron reference slices its own arguments correctly", () => {
  const offset = golden.facts.defaultApp.value === true ? 2 : 1;
  expect(golden.argv.slice(offset)).toEqual(golden.userArgs);
});
