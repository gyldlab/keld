import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { captureHostLaunchFacts } from "./launch-facts.ts";

const originalFixtureText = readFileSync(
  join(import.meta.dir, "../test/fixtures/installed-launch-facts-v7.json"),
  "utf8",
);

function installedOriginal() {
  return JSON.parse(originalFixtureText) as Record<string, unknown>;
}

function installed() {
  return {
    schema: 6,
    kind: "local-development",
    name: "Facts",
    version: "1.2.3",
    root: "/Applications/Facts.app/Contents/Resources/app",
    resourcesRoot: "/Applications/Facts.app/Contents/Resources",
  };
}

test("installed codec captures immutable own fields and preserves omitted facts", () => {
  const input = installed();
  const facts = captureHostLaunchFacts(input)!;
  input.name = "changed";
  expect(facts.name).toBe("Facts");
  expect(Object.isFrozen(facts)).toBe(true);
  expect(Object.getPrototypeOf(facts)).toBeNull();
  expect(Reflect.has(facts, "locale")).toBe(false);
  expect(captureHostLaunchFacts(undefined)).toBeUndefined();
});

test("installed codec rejects missing unknown mixed and oversized fields", () => {
  for (const key of ["name", "root", "version", "resourcesRoot"]) {
    const missing: Record<string, unknown> = installed();
    delete missing[key];
    expect(() => captureHostLaunchFacts(missing)).toThrow("KELD-IPC-029");
    expect(() =>
      captureHostLaunchFacts({ ...installed(), [key]: null }),
    ).toThrow("KELD-IPC-029");
  }
  for (const input of [
    null,
    [],
    true,
    { ...installed(), schema: 4 },
    { ...installed(), schema: 5 },
    { ...installed(), schema: 7 },
    { ...installed(), kind: "development" },
    { ...installed(), root: "/foreign/app" },
    { ...installed(), resourcesRoot: "/foreign" },
    { ...installed(), paths: {} },
    { ...installed(), locale: "en" },
    { ...installed(), grant: "all" },
    { ...installed(), version: "" },
    { ...installed(), version: "a".repeat(4097) },
    { ...installed(), name: "\0bad" },
    Object.assign(installed(), { [Symbol("extra")]: true }),
  ])
    expect(() => captureHostLaunchFacts(input)).toThrow("KELD-IPC-029");
});

test("the closed codec does not invoke accessors or proxy traps", () => {
  let reads = 0;
  const accessor = Object.defineProperty(installed(), "schema", {
    get() {
      reads++;
      return 6;
    },
  });
  expect(() => captureHostLaunchFacts(accessor)).toThrow("KELD-IPC-029");
  const proxy = new Proxy(installed(), {
    ownKeys() {
      reads++;
      return [];
    },
  });
  expect(() => captureHostLaunchFacts(proxy)).toThrow("KELD-IPC-029");
  expect(reads).toBe(0);
});

test("missing own schema is rejected without reading an inherited schema accessor", () => {
  let reads = 0;
  const prototype = Object.defineProperty({}, "schema", {
    get() {
      reads++;
      return 6;
    },
  });
  const input: Record<string, unknown> = installed();
  delete input.schema;
  Object.setPrototypeOf(input, prototype);
  expect(() => captureHostLaunchFacts(input)).toThrow("KELD-IPC-029");
  expect(reads).toBe(0);
});

test("installed extension preserves development schemas without relabeling them", () => {
  for (const schema of [1, 2, 3, 4, 5]) {
    const input = {
      schema,
      kind: "development",
      name: "Dev",
      root: "/stage",
      ...(schema >= 2 ? { version: "1", paths: {} } : {}),
      ...(schema >= 3 ? { locale: "fr-CA" } : {}),
      ...(schema >= 4 ? { singleInstance: { verdict: "acquired" } } : {}),
      ...(schema === 5
        ? { originalResourcePolicy: installedOriginal().originalResourcePolicy }
        : {}),
    };
    const facts = captureHostLaunchFacts(input)!;
    expect(facts.kind).toBe("development");
    expect<unknown>(facts).toEqual(input);
    expect(Reflect.has(facts, "resourcesRoot")).toBe(false);
    // Preserve the legacy string contract rather than applying schema 7's
    // Unicode-scalar rule to already admitted older records.
    expect(captureHostLaunchFacts({ ...input, name: "\uD800" })?.name).toBe(
      "\uD800",
    );
    expect(() =>
      captureHostLaunchFacts({ ...input, resourcesRoot: "/stage" }),
    ).toThrow("KELD-IPC-029");
  }
});

function isolatedCaptureProbe(body: string): unknown {
  const codec = join(import.meta.dir, "launch-facts.ts");
  const child = Bun.spawnSync({
    cmd: [
      process.execPath,
      "--no-install",
      "--no-env-file",
      "-e",
      `import { captureHostLaunchFacts } from ${JSON.stringify(codec)};\n${body}`,
    ],
    stdout: "pipe",
    stderr: "pipe",
    timeout: 4000,
  });
  expect(child.exitCode).toBe(0);
  expect(child.stderr.toString()).toBe("");
  return JSON.parse(child.stdout.toString());
}

test("typed refusal owns its code despite inherited setters and read-only data", () => {
  const result = isolatedCaptureProbe(`
const results = [];
for (const prototype of [Object.prototype, Error.prototype]) {
  for (const mode of ["setter", "read-only"]) {
    const saved = Object.getOwnPropertyDescriptor(prototype, "code");
    let calls = 0;
    let result;
    try {
      Object.defineProperty(prototype, "code", mode === "setter"
        ? { configurable: true, set() { calls++; } }
        : { configurable: true, value: "foreign-code", writable: false });
      try { captureHostLaunchFacts(null); }
      catch (error) {
        result = {
          name: error.name,
          descriptor: Object.getOwnPropertyDescriptor(error, "code") ?? null,
        };
      }
    } finally {
      if (saved) Object.defineProperty(prototype, "code", saved);
      else delete prototype.code;
    }
    results.push({ calls, result });
  }
}
console.log(JSON.stringify(results));
  `);
  expect(result).toEqual(
    Array.from({ length: 4 }, () => ({
      calls: 0,
      result: {
        name: "Error",
        descriptor: {
          value: "KELD-IPC-029",
          writable: true,
          enumerable: true,
          configurable: true,
        },
      },
    })),
  );
});

test("oversized string is refused before UTF-8 allocation", () => {
  const result = isolatedCaptureProbe(`
const installed = ${JSON.stringify(installed())};
const original = ${originalFixtureText};
const overlong = "x".repeat(4097);
const encode = TextEncoder.prototype.encode;
const results = [];
let calls = 0;
TextEncoder.prototype.encode = function (value) {
  if (value === overlong) {
    calls++;
    throw new Error("unexpected encoding of oversized field");
  }
  return encode.call(this, value);
};
try {
  for (const input of [installed, original]) {
    try { captureHostLaunchFacts({ ...input, version: overlong }); }
    catch (error) { results.push(error.code ?? null); }
  }
} finally { TextEncoder.prototype.encode = encode; }
console.log(JSON.stringify({ calls, results }));
  `);
  expect(result).toEqual({
    calls: 0,
    results: ["KELD-IPC-029", "KELD-IPC-029"],
  });
});

test("schema7 admits supplementary Unicode at byte limits, not lone UTF-16 units", () => {
  const source = installedOriginal();
  const policy = source.originalResourcePolicy as Record<string, unknown>;
  const supplementary = "\u{1F642}".repeat(1024);
  for (const field of ["version", "locale"]) {
    const accepted = captureHostLaunchFacts({
      ...source,
      [field]: supplementary,
    });
    expect(accepted?.schema).toBe(7);
    expect(Reflect.get(accepted!, field)).toBe(supplementary);
    expect(() =>
      captureHostLaunchFacts({
        ...source,
        [field]: supplementary + "\u{1F642}",
      }),
    ).toThrow("KELD-IPC-029");
  }
  const lone = "\uD800";
  for (const changed of [
    { ...source, version: lone },
    { ...source, locale: "\uDC00" },
    { ...source, version: "a\uD800b" },
    {
      ...source,
      name: lone,
      paths: { appData: "/data", userData: "/data/" + lone },
    },
    { ...source, root: "/" + lone + "/app", resourcesRoot: "/" + lone },
    { ...source, paths: { appData: "/" + lone } },
    { ...source, paths: { appData: "/data", documents: "/" + lone } },
    { ...source, originalResourcePolicy: { ...policy, windowKey: lone } },
  ]) {
    let failure: unknown;
    try {
      captureHostLaunchFacts(changed);
    } catch (error) {
      failure = error;
    }
    expect(failure).toMatchObject({ code: "KELD-IPC-029" });
  }
  // Schema 6 keeps its existing contract, including this legacy string input.
  expect(
    captureHostLaunchFacts({ ...installed(), version: "\uD800" })?.version,
  ).toBe("\uD800");
});
