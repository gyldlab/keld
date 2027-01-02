import { expect, test } from "bun:test";
import { installMainProcessFacts } from "./process-facts.ts";

const resourcesPath = "/Applications/Demo.app/Contents/Resources";
const describe = (owner: object) => Object.getOwnPropertyDescriptors(owner);
const readOnly = (value: unknown, configurable: boolean) => ({
  value,
  writable: false,
  enumerable: true,
  configurable,
});

test("only defaultApp is non-configurable, as in Electron", () => {
  const target = { versions: {} };
  installMainProcessFacts(target, { resourcesPath });
  installMainProcessFacts(target, { resourcesPath });
  expect(describe(target)).toMatchObject({
    type: readOnly("browser", true),
    defaultApp: readOnly(true, false),
    resourcesPath: readOnly(resourcesPath, true),
  });
  expect(describe(target.versions)).toEqual({
    electron: readOnly("0.0.1", true),
  });
});

test("an equal value that the application defined becomes read-only", () => {
  const target = { type: "browser", versions: { electron: "0.0.1" } };
  Object.defineProperty(target.versions, "electron", { enumerable: false });
  installMainProcessFacts(target);
  expect(Object.getOwnPropertyDescriptor(target, "type")).toEqual(
    readOnly("browser", true),
  );
  expect(describe(target.versions)).toEqual({
    electron: readOnly("0.0.1", true),
  });
});

test("a conflict never runs code of the application's value and writes nothing", () => {
  const value = {
    toString() {
      throw new Error("application code ran");
    },
  };
  for (const foreign of [value, Object.assign(() => {}, value)]) {
    const target = { versions: { electron: foreign } };
    expect(() => installMainProcessFacts(target)).toThrow(
      `KELD-COMPAT-014: process.versions.electron is already an application ${typeof foreign}`,
    );
    expect(Object.keys(target)).toEqual(["versions"]);
  }
});

test("an equal value that is not configurable becomes read-only when it is enumerable", () => {
  const target = { versions: {} };
  const locked = { value: "browser", writable: true, configurable: false };
  Object.defineProperty(target, "type", { ...locked, enumerable: true });
  installMainProcessFacts(target);
  expect(Object.getOwnPropertyDescriptor(target, "type")).toEqual(
    readOnly("browser", false),
  );
});

test("a hidden fact that cannot be redefined is refused with the typed error", () => {
  const target = { versions: {} };
  Object.defineProperty(target, "type", {
    value: "browser",
    writable: true,
    enumerable: false,
    configurable: false,
  });
  expect(() => installMainProcessFacts(target)).toThrow("KELD-COMPAT-014");
  expect(Object.keys(target.versions)).toEqual([]);
});
