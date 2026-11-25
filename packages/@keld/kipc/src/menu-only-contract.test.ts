import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import {
  decodeLifecycleEvent,
  encodeRuntimeProcessInit,
  decodeRuntimeInitialized,
  encodeMenuQuitIntent,
  decodeMenuQuitIntent,
  encodeMenuQuitRequest,
  decodeMenuQuitRequest,
  encodeMenuQuitReply,
  decodeMenuQuitReply,
  validateMenuQuitReplyForRequest,
  validateMenuQuitQueryReply,
  type MenuQuitOperation,
  type MenuQuitReply,
} from "./runtime-process.generated.ts";
import { captureHostLaunchFacts } from "./launch-facts.ts";
const bytes = (v: number[]) => Uint8Array.from(v);
const V = (variant: string) => ({ variant });
const window = { id: 7, incarnation: 9n };
const requestVectors: readonly [MenuQuitOperation, number[]][] = [
  [{ variant: "Begin", sequence: 1n, native_intent: null }, [3, 0, 1, 0]],
  [
    { variant: "Begin", sequence: 1n, native_intent: 128n },
    [3, 0, 1, 1, 128, 1],
  ],
  [{ variant: "BindNative", sequence: 1n, native_intent: 2n }, [3, 1, 1, 2]],
  [{ variant: "SweepClose", sequence: 1n, window }, [3, 2, 1, 7, 9]],
  [{ variant: "Prepare", sequence: 1n }, [3, 3, 1]],
  [{ variant: "Cancel", sequence: 1n, prepared: null }, [3, 4, 1, 0]],
  [{ variant: "Cancel", sequence: 1n, prepared: 7n }, [3, 4, 1, 1, 7]],
  [{ variant: "Commit", sequence: 1n, prepared: 7n }, [3, 5, 1, 7]],
  [
    { variant: "Query", sequence: 1n, receipt_kind: { variant: "Prepare" } },
    [3, 6, 1, 3],
  ],
  [
    { variant: "Settle", sequence: 1n, outcome: { variant: "Canceled" } },
    [3, 7, 1, 0],
  ],
  [
    { variant: "Settle", sequence: 1n, outcome: { variant: "Retained" } },
    [3, 7, 1, 1],
  ],
  [{ variant: "RetireUnadmitted", sequence: 1n }, [3, 8, 1]],
];
const replies: readonly [MenuQuitReply, number[]][] = [
  [
    {
      sequence: 1n,
      phase: { variant: "Begun" },
      native_intent: 2n,
      receipt: { variant: "Begun", native_intent: 2n },
    },
    [4, 1, 1, 1, 2, 1, 1, 2],
  ],
  [
    {
      sequence: 1n,
      phase: { variant: "Begun" },
      native_intent: 2n,
      receipt: { variant: "Begun", native_intent: null },
    },
    [4, 1, 1, 1, 2, 1, 0],
  ],
  [
    {
      sequence: 1n,
      phase: { variant: "Prepared", prepared: 7n },
      native_intent: null,
      receipt: { variant: "Prepared", prepared: 7n },
    },
    [4, 1, 3, 7, 0, 5, 7],
  ],
  [
    {
      sequence: 1n,
      phase: { variant: "Invalidated", prepared: 7n },
      native_intent: null,
      receipt: { variant: "Prepared", prepared: 7n },
    },
    [4, 1, 4, 7, 0, 5, 7],
  ],
  [
    {
      sequence: 1n,
      phase: { variant: "Retained" },
      native_intent: null,
      receipt: { variant: "Retained", prepared: 7n },
    },
    [4, 1, 7, 0, 7, 1, 7],
  ],
  [
    {
      sequence: 1n,
      phase: { variant: "Accepted" },
      native_intent: null,
      receipt: { variant: "Accepted", prepared: 7n },
    },
    [4, 1, 9, 0, 8, 7],
  ],
  [
    {
      sequence: 1n,
      phase: { variant: "Canceled" },
      native_intent: null,
      receipt: { variant: "Canceled", prepared: null },
    },
    [4, 1, 6, 0, 6, 0],
  ],
  [
    {
      sequence: 1n,
      phase: { variant: "Settled", outcome: { variant: "RetiredUnadmitted" } },
      native_intent: null,
      receipt: { variant: "RetiredUnadmitted" },
    },
    [4, 1, 11, 2, 0, 10],
  ],
  [
    {
      sequence: 1n,
      phase: { variant: "NotAdmitted" },
      native_intent: null,
      receipt: { variant: "NoReceipt" },
    },
    [4, 1, 0, 0, 0],
  ],
  [
    {
      sequence: 1n,
      phase: { variant: "Sweeping" },
      native_intent: null,
      receipt: { variant: "CloseRequested", window, close_seq: 4n },
    },
    [4, 1, 2, 0, 3, 7, 9, 4],
  ],
  [
    {
      sequence: 1n,
      phase: { variant: "Sweeping" },
      native_intent: 2n,
      receipt: { variant: "CloseMerged", window, close_seq: 4n },
    },
    [4, 1, 2, 1, 2, 4, 7, 9, 4],
  ],
  [
    {
      sequence: 1n,
      phase: { variant: "Begun" },
      native_intent: 2n,
      receipt: { variant: "NativeBound", native_intent: 2n },
    },
    [4, 1, 1, 1, 2, 2, 2],
  ],
  [
    {
      sequence: 1n,
      phase: { variant: "Stale" },
      native_intent: null,
      receipt: { variant: "Refused", reason: { variant: "Sequence" } },
    },
    [4, 1, 12, 0, 11, 0],
  ],
];
test("legacy bytes and unit decoder unchanged", () => {
  expect(decodeLifecycleEvent(bytes([0]))).toBe("ready");
  expect(decodeLifecycleEvent(bytes([1]))).toBe("last-window-closed");
  expect(decodeLifecycleEvent(bytes([2]))).toBe("quit-requested");
  expect(encodeRuntimeProcessInit({ versions: { bun: "1" } })).toEqual(
    bytes([2, 1, 3, 98, 117, 110, 1, 49]),
  );
  expect(() => decodeRuntimeInitialized(bytes([3]))).not.toThrow();
  for (const bad of [[3], [3, 1], [2, 0], [0, 0], []])
    expect(() => decodeLifecycleEvent(bytes(bad))).toThrow("KELD-IPC-003");
});
test("intent literal vectors and u64 bound", () => {
  expect(encodeMenuQuitIntent(1n)).toEqual(bytes([3, 1]));
  expect(decodeMenuQuitIntent(bytes([3, 1]))).toBe(1n);
  const max = bytes([3, 255, 255, 255, 255, 255, 255, 255, 255, 255, 1]);
  expect(encodeMenuQuitIntent(0xffffffffffffffffn)).toEqual(max);
  expect(decodeMenuQuitIntent(max)).toBe(0xffffffffffffffffn);
  for (const bad of [
    [3, 0],
    [3],
    [3, 1, 0],
    [3, 129, 0],
    [2],
    [3, 255, 255, 255, 255, 255, 255, 255, 255, 255, 2],
  ])
    expect(() => decodeMenuQuitIntent(bytes(bad))).toThrow("KELD-IPC-003");
  for (const bad of [0n, -1n, 0x10000000000000000n])
    expect(() => encodeMenuQuitIntent(bad)).toThrow("KELD-IPC-003");
});
for (const [value, wire] of requestVectors) {
  test("literal request " + value.variant + " " + wire.join(","), () => {
    expect(encodeMenuQuitRequest(value)).toEqual(bytes(wire));
    expect(decodeMenuQuitRequest(bytes(wire))).toEqual(value);
    for (let i = 0; i < wire.length; i++)
      expect(() => decodeMenuQuitRequest(bytes(wire.slice(0, i)))).toThrow(
        "KELD-IPC-003",
      );
    expect(() => decodeMenuQuitRequest(bytes([...wire, 0]))).toThrow(
      "KELD-IPC-003",
    );
  });
}
for (const [value, wire] of replies) {
  test(
    "literal response " +
      value.phase.variant +
      "/" +
      value.receipt.variant +
      " " +
      wire.join(","),
    () => {
      expect(encodeMenuQuitReply(value)).toEqual(bytes(wire));
      expect(decodeMenuQuitReply(bytes(wire))).toEqual(value);
      for (let i = 0; i < wire.length; i++)
        expect(() => decodeMenuQuitReply(bytes(wire.slice(0, i)))).toThrow(
          "KELD-IPC-003",
        );
      expect(() => decodeMenuQuitReply(bytes([...wire, 0]))).toThrow(
        "KELD-IPC-003",
      );
    },
  );
}
test("request domain rejects unknown tags, zero identities, noncanonical and forbidden settlement", () => {
  for (const bad of [
    [3, 9, 1],
    [3, 0, 0, 0],
    [3, 0, 1, 2],
    [3, 0, 1, 1, 0],
    [3, 1, 1, 0],
    [3, 2, 1, 0, 9],
    [3, 2, 1, 7, 0],
    [3, 4, 1, 1, 0],
    [3, 5, 1, 0],
    [3, 6, 1, 8],
    [3, 7, 1, 2],
    [3, 7, 1, 3],
    [3, 3, 129, 0],
    [131, 0, 3, 1],
    [3, 3, 255, 255, 255, 255, 255, 255, 255, 255, 255, 2],
    Array(65).fill(0),
  ])
    expect(() => decodeMenuQuitRequest(bytes(bad))).toThrow("KELD-IPC-003");
  for (const bad of [
    { variant: "Prepare", sequence: 1 },
    { variant: "Prepare", sequence: 0n },
    { variant: "Prepare", sequence: 1n, extra: 1 },
    { variant: "Commit", sequence: 1n, prepared: null },
    { variant: "Begin", sequence: 1n },
    {
      variant: "Settle",
      sequence: 1n,
      outcome: { variant: "RetiredUnadmitted" },
    },
    { variant: "SweepClose", sequence: 1n, window: { ...window, id: 0 } },
  ])
    expect(() => encodeMenuQuitRequest(bad as MenuQuitOperation)).toThrow(
      "KELD-IPC-003",
    );
  let called = 0;
  const getter = {
    variant: "Prepare" as const,
    get sequence() {
      called++;
      return 1n;
    },
  };
  expect(() => encodeMenuQuitRequest(getter)).toThrow("KELD-IPC-003");
  expect(called).toBe(0);
  expect(() =>
    encodeMenuQuitRequest(new Proxy({ variant: "Prepare", sequence: 1n }, {})),
  ).toThrow("KELD-IPC-003");
  expect(() =>
    decodeMenuQuitRequest(new Int32Array([3, 3, 1]) as unknown as Uint8Array),
  ).toThrow("KELD-IPC-003");
});
test("reply rejects conflicting token, native binding, phase, outcome and zero identities", () => {
  for (const bad of [
    [4, 1, 3, 7, 0, 5, 8],
    [4, 1, 0, 1, 2, 0],
    [4, 1, 1, 1, 2, 2, 3],
    [4, 1, 11, 0, 0, 9, 1],
    [4, 1, 1, 0, 8, 7],
    [4, 1, 9, 0, 8, 0],
    [4, 0, 0, 0, 0],
    [4, 1, 13, 0, 0],
    [4, 1, 0, 0, 12],
    [4, 1, 2, 0, 3, 7, 9, 0],
    [4, 1, 3, 0, 0, 0],
    [4, 1, 12, 0, 11, 9],
    [4, 1, 11, 1, 0, 10],
  ])
    expect(() => decodeMenuQuitReply(bytes(bad))).toThrow("KELD-IPC-003");
});
test("operation and original query correlation retain exact Q/P/N/window", () => {
  const op: MenuQuitOperation = {
    variant: "Commit",
    sequence: 1n,
    prepared: 7n,
  };
  const accepted = replies[5]![0];
  validateMenuQuitReplyForRequest(op, accepted);
  expect(() =>
    validateMenuQuitReplyForRequest({ ...op, sequence: 2n }, accepted),
  ).toThrow("KELD-IPC-003");
  expect(() =>
    validateMenuQuitReplyForRequest({ ...op, prepared: 8n }, accepted),
  ).toThrow("KELD-IPC-003");
  expect(() =>
    validateMenuQuitReplyForRequest(
      { variant: "Prepare", sequence: 1n },
      accepted,
    ),
  ).toThrow("KELD-IPC-003");
  const q: MenuQuitOperation = {
    variant: "Query",
    sequence: 1n,
    receipt_kind: { variant: "Commit" },
  };
  validateMenuQuitQueryReply(op, q, accepted);
  expect(() =>
    validateMenuQuitQueryReply({ ...op, prepared: 8n }, q, accepted),
  ).toThrow("KELD-IPC-003");
  const begun = replies[1]![0];
  validateMenuQuitReplyForRequest(
    { variant: "Begin", sequence: 1n, native_intent: null },
    begun,
  );
  expect(() =>
    validateMenuQuitReplyForRequest(
      { variant: "Begin", sequence: 1n, native_intent: 2n },
      begun,
    ),
  ).toThrow("KELD-IPC-003");
  const close = replies[9]![0];
  validateMenuQuitReplyForRequest(
    { variant: "SweepClose", sequence: 1n, window },
    close,
  );
  expect(() =>
    validateMenuQuitReplyForRequest(
      {
        variant: "SweepClose",
        sequence: 1n,
        window: { ...window, incarnation: 10n },
      },
      close,
    ),
  ).toThrow("KELD-IPC-003");
});
const legacy = () =>
  JSON.parse(
    readFileSync(
      new URL(
        "../test/fixtures/installed-launch-facts-v7.json",
        import.meta.url,
      ),
      "utf8",
    ),
  );
const newFacts = () => ({
  ...legacy(),
  schema: 9,
  menuQuitCapability: {
    contract: "gh451-menu-only/v1",
    pairSha256: "sha256:" + "a".repeat(64),
    permissionsSha256: "sha256:" + "b".repeat(64),
  },
});
test("closed launch facts9 retain structural graph, freeze candidate and preserve old schema7", () => {
  const f = newFacts();
  const captured = captureHostLaunchFacts(f)!;
  expect(captured.schema).toBe(9);
  if (captured.schema !== 9) throw new Error("schema9 required");
  expect(captured.menuQuitCapability).toEqual(f.menuQuitCapability);
  expect(Object.getPrototypeOf(captured.menuQuitCapability)).toBe(null);
  expect(Object.isFrozen(captured.menuQuitCapability)).toBe(true);
  f.menuQuitCapability.pairSha256 = "forged";
  expect(captured.menuQuitCapability.pairSha256).toBe(
    "sha256:" + "a".repeat(64),
  );
  expect(captureHostLaunchFacts(legacy())!.schema).toBe(7);
  expect(() => captureHostLaunchFacts({ ...newFacts(), schema: 7 })).toThrow(
    "KELD-IPC-029",
  );
  expect(() => captureHostLaunchFacts({ ...newFacts(), schema: 8 })).toThrow(
    "KELD-IPC-029",
  ); // this Mac branch never owns Windows 8
});
test("schema9 rejects missing/mixed/foreign fields and unbounded or invalid digests", () => {
  for (const key of [
    "menuQuitCapability",
    "originalResourcePolicy",
    "paths",
    "root",
  ]) {
    const f = newFacts();
    delete f[key];
    expect(() => captureHostLaunchFacts(f)).toThrow("KELD-IPC-029");
  }
  for (const bad of [
    null,
    {},
    {
      contract: "gh451-menu-only/v2",
      pairSha256: "sha256:" + "a".repeat(64),
      permissionsSha256: "sha256:" + "b".repeat(64),
    },
    {
      ...newFacts().menuQuitCapability,
      pairSha256: "sha256:" + "A".repeat(64),
    },
    {
      ...newFacts().menuQuitCapability,
      permissionsSha256: "sha256:" + "b".repeat(63),
    },
    { ...newFacts().menuQuitCapability, enableAppKitLater: true },
    new Proxy(newFacts().menuQuitCapability, {}),
  ]) {
    expect(() =>
      captureHostLaunchFacts({ ...newFacts(), menuQuitCapability: bad }),
    ).toThrow("KELD-IPC-029");
  }
  let called = 0;
  const capability = {
    ...newFacts().menuQuitCapability,
    get pairSha256() {
      called++;
      return "sha256:" + "a".repeat(64);
    },
  };
  expect(() =>
    captureHostLaunchFacts({ ...newFacts(), menuQuitCapability: capability }),
  ).toThrow("KELD-IPC-029");
  expect(called).toBe(0);
});
