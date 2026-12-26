import { expect, test } from "bun:test";
import {
  isUnsupportedMemberError,
  UnsupportedMemberError,
} from "./unsupported.ts";

test("unsupported member diagnostics retain their declared kind", () => {
  for (const kind of [
    "method",
    "promise",
    "property",
    "constructor",
  ] as const) {
    const refusal = new UnsupportedMemberError(kind, "example", "GH-553");
    expect(isUnsupportedMemberError(refusal)).toBe(true);
    expect(refusal.kind).toBe(kind);
  }
  const incomplete = new UnsupportedMemberError("method", "example", "GH-553");
  expect(Reflect.deleteProperty(incomplete, "kind")).toBe(true);
  expect(isUnsupportedMemberError(incomplete)).toBe(false);
  expect(
    isUnsupportedMemberError(new Error("ordinary application error")),
  ).toBe(false);
});
