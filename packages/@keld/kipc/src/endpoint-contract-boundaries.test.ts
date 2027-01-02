import { readFileSync } from "node:fs";
import { expect, test } from "bun:test";
import * as codec from "./endpoint-value-codec.ts";

function nested(count: number): unknown {
  let value: unknown = null;
  for (let index = 0; index < count; index += 1) value = [value];
  return value;
}
function nestedBytes(count: number): Uint8Array {
  return Uint8Array.from([
    ...Array.from({ length: count }, () => [6, 1, 0]).flat(),
    1,
  ]);
}
function objectWire(count: number, extraChild = false): Uint8Array {
  const bytes = [7, count & 255, count >>> 8];
  for (let index = 0; index < count; index += 1) {
    bytes.push(
      4,
      0,
      ...new TextEncoder().encode("k" + index.toString().padStart(3, "0")),
    );
    bytes.push(...(extraChild && index === count - 1 ? [6, 1, 0, 1] : [1]));
  }
  return Uint8Array.from(bytes);
}
function objectValue(
  count: number,
  extraChild = false,
): Record<string, unknown> {
  return Object.fromEntries(
    Array.from({ length: count }, (_, index) => [
      "k" + index.toString().padStart(3, "0"),
      extraChild && index === count - 1 ? [null] : null,
    ]),
  );
}
test("wire depth16 includes root and scalar leaf independently at both endpoints", () => {
  expect(codec.encodeEndpointValue(nested(15))).toEqual(nestedBytes(15));
  expect(codec.decodeEndpointValue(nestedBytes(15))).toEqual(nested(15));
  expect(() => codec.encodeEndpointValue(nested(16))).toThrow(
    "KELD-COMPAT-102",
  );
  expect(() => codec.decodeEndpointValue(nestedBytes(16))).toThrow(
    "KELD-COMPAT-102",
  );
});
test("aggregate object key plus tagged-value visits 255/256 pass and257 refuse", () => {
  for (const extra of [false, true]) {
    expect(codec.encodeEndpointValue(objectValue(127, extra))).toEqual(
      objectWire(127, extra),
    );
    expect(codec.decodeEndpointValue(objectWire(127, extra))).toEqual(
      objectValue(127, extra),
    );
  }
  expect(() => codec.encodeEndpointValue(objectValue(128))).toThrow(
    "KELD-COMPAT-102",
  );
  expect(() => codec.decodeEndpointValue(objectWire(128))).toThrow(
    "KELD-COMPAT-102",
  );
});
test("sixteen IPC arguments are separate from a valid seventeen-element data array", () => {
  const args = codec as typeof codec & {
    encodeEndpointArguments?: (args: readonly unknown[]) => Uint8Array;
    decodeEndpointArguments?: (bytes: Uint8Array) => unknown[];
  };
  expect(typeof args.encodeEndpointArguments).toBe("function");
  expect(typeof args.decodeEndpointArguments).toBe("function");
  const sixteen = Array(16).fill(null),
    seventeen = Array(17).fill(null);
  expect(
    args.decodeEndpointArguments!(args.encodeEndpointArguments!(sixteen)),
  ).toEqual(sixteen);
  expect(() => args.encodeEndpointArguments!(seventeen)).toThrow(
    "KELD-COMPAT-102",
  );
  expect(() =>
    args.decodeEndpointArguments!(codec.encodeEndpointValue(seventeen)),
  ).toThrow("KELD-COMPAT-102");
  expect(
    codec.decodeEndpointValue(codec.encodeEndpointValue(seventeen)),
  ).toEqual(seventeen);
});

test("text above the u16 length uses tag 10 and shorter text keeps its bytes", () => {
  for (const [size, head] of [
    [65_535, [5, 0xff, 0xff]],
    [65_536, [10, 0, 0, 1, 0]],
    [3_436_350, [10, 0x3e, 0x6f, 0x34, 0]],
  ] as const) {
    const value = "x".repeat(size);
    const wire = codec.encodeEndpointValue(value);
    expect(Array.from(wire.subarray(0, head.length))).toEqual([...head]);
    expect(wire.length).toBe(head.length + size);
    expect(codec.decodeEndpointValue(wire) === value).toBe(true);
  }
  // Tag 10 may not restate what tag 5 can carry, or claim absent bytes.
  const short = new Uint8Array(5 + 65_535).fill(120);
  short.set([10, 0xff, 0xff, 0, 0]);
  expect(() => codec.decodeEndpointValue(short)).toThrow("KELD-COMPAT-101");
  expect(() =>
    codec.decodeEndpointValue(Uint8Array.of(10, 0, 0, 1, 0, 120)),
  ).toThrow("KELD-COMPAT-101");
});
test("one document-sized value is admitted exactly to the limit", () => {
  const rust = readFileSync(
    new URL(
      "../../../../crates/keld-ipc/src/compat_control.rs",
      import.meta.url,
    ),
    "utf8",
  );
  expect(rust).toContain("COMPAT_VALUE_BYTES: usize = 8_388_608;");
  expect(codec.ENDPOINT_VALUE_LIMIT).toBe(8_388_608);
  const largest = "x".repeat(8_388_608 - 5);
  const wire = codec.encodeEndpointValue(largest);
  expect(wire.length).toBe(8_388_608);
  expect(codec.decodeEndpointValue(wire) === largest).toBe(true);
  expect(() => codec.encodeEndpointValue(largest + "x")).toThrow(
    "KELD-COMPAT-102",
  );
  expect(() => codec.decodeEndpointValue(new Uint8Array(8_388_609))).toThrow(
    "KELD-COMPAT-102",
  );
});
test("decoded strings keep their BOM and end at their declared length", () => {
  // Two keys and values inside a larger buffer, at a nonzero view offset.
  const wire = [7, 2, 0, 1, 0, 97, 5, 4, 0, 0xef, 0xbb, 0xbf, 120, 1, 0, 98, 1];
  const framed = Uint8Array.from([255, ...wire, 255]).subarray(1, -1);
  expect(codec.decodeEndpointValue(framed)).toEqual({ a: "\uFEFFx", b: null });
  for (const bad of [
    [5, 3, 0, 0xed, 0xa0, 0x80], // encoded lone surrogate
    [5, 1, 0, 0xc3, 0xa9], // length splits a two-byte scalar
    [5, 2, 0, 120], // length runs past the value
    [7, 2, 0, 1, 0, 98, 1, 1, 0, 97, 1], // keys out of order
  ]) {
    const view = Uint8Array.from([...bad, 0xa9]).subarray(0, -1);
    expect(() => codec.decodeEndpointValue(view)).toThrow("KELD-COMPAT-101");
  }
});
test("GH-544 literal golden vectors pin byte order, sign and key order", () => {
  // Derived by hand from the GH-544 tag table. Do not copy encoder output.
  const error = (stack?: string): Error => {
    const value = new Error("x");
    if (stack === undefined) delete value.stack;
    else value.stack = stack;
    return value;
  };
  const errorHead = [9, 5, 0, 0x45, 0x72, 0x72, 0x6f, 0x72, 1, 0, 0x78];
  const one = [4, 0, 0, 0, 0, 0, 0, 0xf0, 0x3f];
  const vectors: [unknown, number[]][] = [
    [undefined, [0]],
    [null, [1]],
    [false, [2]],
    [true, [3]],
    [1, one],
    [-0, [4, 0, 0, 0, 0, 0, 0, 0, 0x80]],
    ["a", [5, 1, 0, 0x61]],
    [
      [null, undefined],
      [6, 2, 0, 1, 0],
    ],
    [{ a: 1 }, [7, 1, 0, 1, 0, 0x61, ...one]],
    [new Date(0), [8, 0, 0, 0, 0, 0, 0, 0, 0]],
    [new Date(1), [8, 1, 0, 0, 0, 0, 0, 0, 0]],
    [new Date(-1), [8, ...Array<number>(8).fill(0xff)]],
    [{ z: null, aa: true }, [7, 2, 0, 2, 0, 0x61, 0x61, 3, 1, 0, 0x7a, 1]],
    [
      { "\u{10000}": true, "\uE000": null },
      [7, 2, 0, 3, 0, 0xee, 0x80, 0x80, 1, 4, 0, 0xf0, 0x90, 0x80, 0x80, 3],
    ],
    [error(), [...errorHead, 0]],
    [error("z"), [...errorHead, 1, 1, 0, 0x7a]],
  ];
  for (const [value, bytes] of vectors) {
    expect(Array.from(codec.encodeEndpointValue(value))).toEqual(bytes);
    const decoded = codec.decodeEndpointValue(Uint8Array.from(bytes));
    if (value instanceof Error) {
      expect(decoded).toBeInstanceOf(Error);
      const { name, message, stack } = decoded as Error;
      expect([name, message, stack]).toEqual(["Error", "x", value.stack]);
    } else {
      // toEqual separates -0 from 0 and compares Date times.
      expect(decoded).toEqual(value);
    }
  }
  const proto = [0x5f, 0x5f, 0x70, 0x72, 0x6f, 0x74, 0x6f, 0x5f, 0x5f];
  for (const [bytes, code] of [
    [[0xff], "KELD-COMPAT-101"], // unknown tag
    [[4, 0], "KELD-COMPAT-101"], // truncated number
    [[0, 0], "KELD-COMPAT-101"], // trailing byte
    [[7, 1, 0, 9, 0, ...proto, 1], "KELD-COMPAT-101"],
    // UTF-16 code unit order, then order by length-prefixed key bytes.
    [
      [7, 2, 0, 4, 0, 0xf0, 0x90, 0x80, 0x80, 3, 3, 0, 0xee, 0x80, 0x80, 1],
      "KELD-COMPAT-101",
    ],
    [[7, 2, 0, 1, 0, 0x7a, 1, 2, 0, 0x61, 0x61, 3], "KELD-COMPAT-101"],
    [[10, 1, 0, 0, 0, 0x61], "KELD-COMPAT-101"], // text that tag 5 carries
    [[6, 0xff, 0xff], "KELD-COMPAT-102"], // count above the node limit
  ] as const)
    expect(() => codec.decodeEndpointValue(Uint8Array.from(bytes))).toThrow(
      code,
    );
});
test("values round-trip while the writer's scratch grows", () => {
  for (let length = 0; length <= 600; length++) {
    const value = ["x".repeat(length), length, "é".repeat(length % 70)];
    expect(codec.decodeEndpointValue(codec.encodeEndpointValue(value))).toEqual(
      value,
    );
  }
});
