import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderRuntimeProcessBinding } from "./echo-codegen.ts";
const owner = readFileSync(
  new URL("../../../../crates/keld-ipc/src/lifecycle.rs", import.meta.url),
  "utf8",
);
const generated = readFileSync(
  new URL("../src/runtime-process.generated.ts", import.meta.url),
  "utf8",
);
test("new binding is generated from the exact existing Rust owner", () => {
  expect(renderRuntimeProcessBinding(owner)).toBe(generated);
});
test("private ledger rejects variant reorder and field drift", () => {
  const start = owner.indexOf("pub enum MenuQuitOperation {");
  const end = owner.indexOf("\n}", start);
  const region = owner.slice(start, end);
  const wrong = region.replace(
    /(    \/\/\/ Prepare[^\n]*\n    Prepare \{[\s\S]*?\n    \},\n)(    \/\/\/ Cancel[^\n]*\n    Cancel \{[\s\S]*?\n    \},\n)/,
    "$2$1",
  );
  expect(wrong).not.toBe(region);
  expect(() =>
    renderRuntimeProcessBinding(
      owner.slice(0, start) + wrong + owner.slice(end),
    ),
  ).toThrow("order changed");
  const changed = region.replace("prepared: Option<u64>", "prepared: u64");
  expect(changed).not.toBe(region);
  expect(() =>
    renderRuntimeProcessBinding(
      owner.slice(0, start) + changed + owner.slice(end),
    ),
  ).toThrow("fields differ");
});
