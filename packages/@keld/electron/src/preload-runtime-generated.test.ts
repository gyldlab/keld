import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { runInNewContext } from "node:vm";

const root = resolve(import.meta.dir, "../../../..");
const output = resolve(
  root,
  "crates/keld-wv/src/wkwebview/macos_preload_runtime.generated.js",
);

test("embedded preload is the exact pinned generator output", () => {
  const result = Bun.spawnSync(
    [
      process.execPath,
      resolve(
        root,
        "packages/@keld/electron/scripts/preload-runtime-codegen.ts",
      ),
      "check",
    ],
    { cwd: root, timeout: 30_000 },
  );
  expect(result.exitCode, result.stderr.toString()).toBe(0);
});

test.each([true, false])(
  "embedded codec preserves Unicode and rejects native Map contents (native=%s)",
  (native) => {
    const bundle = readFileSync(output, "utf8");
    const anchor = "  function encodeEndpointArguments(args) {";
    expect(bundle.split(anchor).length).toBe(2);
    // Observe the existing bundled functions without replacing their implementation.
    // This is a JS VM contract check, not native WebKit acceptance.
    const observed = bundle.replace(
      anchor,
      "  globalThis.observeEncode = encodeEndpointArguments;\n" +
        "  globalThis.observeDecode = decodeEndpointArguments;\n" +
        anchor,
    );
    const context = { TextEncoder, TextDecoder, atob, btoa, setTimeout };
    const load = native
      ? observed
      : `
      (() => {
        const descriptor = Object.getOwnPropertyDescriptor(String.prototype, "isWellFormed");
        Reflect.deleteProperty(String.prototype, "isWellFormed");
        try { ${observed} } finally {
          if (descriptor) Object.defineProperty(String.prototype, "isWellFormed", descriptor);
        }
      })();`;
    runInNewContext(load, context, { timeout: 5_000 });
    const result = runInNewContext(
      `
      (() => {
        const plain = Array.from(observeEncode([{}]));
        const map = new Map([["retained", 42]]);
        Object.setPrototypeOf(map, null);
        let code;
        try { observeEncode([map]); } catch (error) { code = error.code; }
        const topic = "\\uFEFF\\uD83D\\uDE00";
        const values = [topic, { [topic]: "é" }];
        const roundtrip = observeDecode(observeEncode(values));
        const invalid = ["a\\uD800", "\\uDC00b", "\\uD800x", { "\\uD800": 1 }];
        const invalidCodes = invalid.map(value => {
          try { observeEncode([value]); } catch (error) { return error.code; }
        });
        let invalidWireCode;
        try { observeDecode(Uint8Array.of(6, 1, 0, 5, 3, 0, 0xed, 0xa0, 0x80)); }
        catch (error) { invalidWireCode = error.code; }
        return { plain, code, roundtrip, invalidCodes, invalidWireCode };
      })()
      `,
      context,
      { timeout: 5_000 },
    );
    expect(Array.from(result.plain)).toEqual([6, 1, 0, 7, 0, 0]);
    expect(result.code).toBe("KELD-COMPAT-100");
    expect(result.roundtrip).toEqual([
      "\uFEFF\uD83D\uDE00",
      { "\uFEFF\uD83D\uDE00": "é" },
    ]);
    expect(Array.from(result.invalidCodes)).toEqual(
      Array(4).fill("KELD-COMPAT-101"),
    );
    expect(result.invalidWireCode).toBe("KELD-COMPAT-101");
  },
);
