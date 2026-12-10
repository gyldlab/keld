// Positive source-import observations. Do not execute application modules,
// infer missing edges, or use this output as authority for CI exclusions.
import { readFileSync, lstatSync, realpathSync } from "node:fs";
import { isAbsolute, relative, resolve, sep } from "node:path";

const root = realpathSync(process.cwd());
const paths: string[] = JSON.parse(await Bun.stdin.text());
const rows: Record<
  string,
  { imports: { path: string; kind: string }[]; status: string }
> = {};
const scanner = new Bun.Transpiler({ loader: "ts" });
for (const name of paths) {
  // The caller supplies a Git-tracked, canonical source inventory.
  const file = resolve(root, name);
  const within = relative(root, file);
  if (
    !within ||
    isAbsolute(within) ||
    within === ".." ||
    within.startsWith(".." + sep)
  )
    throw new Error("source is outside checkout");
  if (!lstatSync(file).isFile() || realpathSync(file) !== file)
    throw new Error("source is not a regular checkout file");
  try {
    rows[name] = {
      status: "observed",
      imports: scanner.scanImports(readFileSync(file, "utf8")),
    };
  } catch {
    rows[name] = { status: "unavailable", imports: [] };
  }
}
console.log(JSON.stringify({ version: Bun.version, rows }));
