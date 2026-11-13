/** GH-570 / GH-1404 source-owner reconciliation: independent descriptor/fact oracles. */
import { expect, test } from "bun:test";
import { installMainProcessFacts } from "./process-facts.ts";

test("Electron owns read-only configurable type/electron and frozen defaultApp", () => {
  const target = { versions: {} };
  installMainProcessFacts(target);
  expect(Object.getOwnPropertyDescriptor(target, "type")).toEqual({
    value: "browser",
    enumerable: true,
    writable: false,
    configurable: true,
  });
  expect(Object.getOwnPropertyDescriptor(target, "defaultApp")).toEqual({
    value: true,
    enumerable: true,
    writable: false,
    configurable: false,
  });
  expect(Object.getOwnPropertyDescriptor(target.versions, "electron")).toEqual({
    value: "0.0.1",
    enumerable: true,
    writable: false,
    configurable: true,
  });
});

test("Host-minted resourcesPath survives the GH-570 descriptor correction", () => {
  const target = { versions: {} };
  const resourcesPath = "/Applications/Same Source.app/Contents/Resources";
  installMainProcessFacts(target, { resourcesPath });
  expect(Object.getOwnPropertyDescriptor(target, "resourcesPath")).toEqual({
    value: resourcesPath,
    enumerable: true,
    writable: false,
    configurable: false,
  });
  expect(Object.getOwnPropertyDescriptor(target, "type")?.configurable).toBe(
    true,
  );
});

test("non-extensible versions owner is denied with typed error before any writes", () => {
  const versions = Object.preventExtensions({});
  const target = { versions };
  expect(() => installMainProcessFacts(target)).toThrow("KELD-COMPAT-014");
  expect(Object.hasOwn(target, "type")).toBe(false);
  expect(Object.hasOwn(target, "defaultApp")).toBe(false);
  expect(Object.hasOwn(versions, "electron")).toBe(false);
});

test("a conflicting non-configurable native descriptor fails atomically", () => {
  const versions = {};
  Object.defineProperty(versions, "electron", {
    value: "0.0.1",
    writable: false,
    enumerable: true,
    configurable: false,
  });
  const target = { versions };
  expect(() => installMainProcessFacts(target)).toThrow("KELD-COMPAT-014");
  expect(Object.hasOwn(target, "type")).toBe(false);
  expect(Object.hasOwn(target, "defaultApp")).toBe(false);
});

test("hostile value-coercion hooks are never invoked while refusing a second owner", () => {
  let coerced = 0;
  const poisoned = {
    [Symbol.toPrimitive]() {
      coerced++;
      throw new Error("hostile user-owned coercion");
    },
  };
  const versions = {};
  Object.defineProperty(versions, "electron", {
    value: poisoned,
    writable: false,
    enumerable: true,
    configurable: true,
  });
  const target = { versions };
  expect(() => installMainProcessFacts(target)).toThrow("KELD-COMPAT-014");
  expect(coerced).toBe(0);
  expect(Object.hasOwn(target, "type")).toBe(false);
});
