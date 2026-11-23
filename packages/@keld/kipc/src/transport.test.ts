/**
 * Contract tests for the shared TypeScript app-link transport (KEL-136).
 *
 * Oracles: keld-ipc constants and error codes, the canonical TSV path (no row
 * copy), chunk-queue shape, and fail-closed unknown kind / wrong-channel Err.
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, test } from "bun:test";

import {
  ALLOCATED_CHANNELS,
  AUTH_CHANNEL,
  APP_LINK_IO_DEADLINE_MS,
  COMPAT_CONTROL_CHANNEL,
  DrainSignal,
  DIALOG_CHANNEL,
  ECHO_CHANNEL,
  FLAG_RAW,
  FS_CHANNEL,
  FrameKind,
  FrameReader,
  HANDSHAKE_CHANNEL,
  HEADER_LEN,
  LIFECYCLE_CHANNEL,
  MAX_FRAME_LEN,
  MAX_PENDING_CHUNKS,
  PROTOCOL_VERSION,
  RECEIVE_POLICIES,
  WINDOW_CHANNEL,
  WriteQueue,
  connectKipcSocket,
  decodePostcardStringAt,
  decodeHeader,
  decodeVarint,
  echoReplyWaiter,
  encodeHeader,
  eventReceiver,
  isAllocatedChannel,
  kipcError,
  lifecycleReplyWaiter,
  replyWaiter,
  validateReceivedHeader,
  withIoDeadline,
  type AllocatedChannel,
} from "./transport.ts";

const REPO_ROOT = join(import.meta.dir, "../../../..");
function encodeFrame(
  kind: number,
  channel: number,
  corr: number,
  payload: Uint8Array,
): Uint8Array {
  const header = encodeHeader(kind, 0, channel, corr, payload.length);
  const frame = new Uint8Array(header.length + payload.length);
  frame.set(header, 0);
  frame.set(payload, header.length);
  return frame;
}

describe("wire constants match keld-ipc", () => {
  // Channel ids are generated from keld_ipc::channel_table; the drift check in
  // scripts/channel-table.test.ts replaces the old source-text parity (GH-508).
  test("Rust source pins the same numbers this module exports", () => {
    const lib = readFileSync(
      join(REPO_ROOT, "crates/keld-ipc/src/lib.rs"),
      "utf8",
    );
    const frame = readFileSync(
      join(REPO_ROOT, "crates/keld-ipc/src/frame.rs"),
      "utf8",
    );
    expect(lib).toContain("pub const PROTOCOL_VERSION: u8 = 2;");
    expect(lib).toContain("pub const HEADER_LEN: usize = 16;");
    expect(lib).toContain("pub const MAX_FRAME_LEN: usize = 16 * 1024 * 1024;");
    expect(lib).toContain("Duration::from_secs(5)");
    expect(frame).toContain("pub const FLAG_RAW: u16 = 1 << 0;");
    expect(frame).toContain("Ping = 10");
    expect(PROTOCOL_VERSION).toBe(2);
    expect(HEADER_LEN).toBe(16);
    expect(MAX_FRAME_LEN).toBe(16 * 1024 * 1024);
    expect(APP_LINK_IO_DEADLINE_MS).toBe(5_000);
    expect(FLAG_RAW).toBe(1);
    expect(HANDSHAKE_CHANNEL).toBe(0);
    expect(ECHO_CHANNEL).toBe(1);
    expect(FS_CHANNEL).toBe(2);
    expect(LIFECYCLE_CHANNEL).toBe(3);
    expect(FrameKind.Ping).toBe(10);
  });
});

describe("outbound header numeric domain", () => {
  test("preserves the full declared integer domain without truncation", () => {
    const encoded = encodeHeader({
      kind: FrameKind.Ping,
      flags: 0xffff,
      channel: 0xffff,
      corr: 0xffff_ffff,
      len: 0xffff_ffff,
    });
    expect(decodeHeader(encoded)).toEqual({
      kind: FrameKind.Ping,
      flags: 0xffff,
      channel: 0xffff,
      corr: 0xffff_ffff,
      len: 0xffff_ffff,
    });
  });

  test("rejects values JavaScript typed arrays would silently wrap or truncate", () => {
    const invalid = [
      { field: "kind", value: 257 },
      { field: "kind", value: 11 },
      { field: "kind", value: -1 },
      { field: "kind", value: 1.5 },
      { field: "kind", value: Number.NaN },
      { field: "flags", value: -1 },
      { field: "flags", value: 0x1_0000 },
      { field: "channel", value: 0x1_0000 },
      { field: "channel", value: 1.5 },
      { field: "corr", value: 0x1_0000_0000 },
      { field: "corr", value: Number.POSITIVE_INFINITY },
      { field: "len", value: -1 },
      { field: "len", value: 0x1_0000_0000 },
      { field: "len", value: Number.NaN },
    ] as const;

    const base = {
      kind: FrameKind.Call,
      flags: 0,
      channel: 1,
      corr: 1,
      len: 0,
    };
    for (const { field, value } of invalid) {
      expect(() => encodeHeader({ ...base, [field]: value })).toThrow(
        "KELD-IPC-003",
      );
    }
  });

  test("the positional overload rejects the same lossy or missing values", () => {
    expect(() => encodeHeader(FrameKind.Call, 0, 0x1_0000, 1, 0)).toThrow(
      "KELD-IPC-003",
    );
    expect(() => encodeHeader(FrameKind.Call, 0, 1, 0x1_0000_0000, 0)).toThrow(
      "KELD-IPC-003",
    );
    const encodeUnchecked = encodeHeader as unknown as (
      ...args: unknown[]
    ) => Uint8Array;
    expect(() => encodeUnchecked(FrameKind.Call, null, 1, 1, 0)).toThrow(
      "KELD-IPC-003",
    );
    expect(() => encodeUnchecked(FrameKind.Call, 0, 1, 1)).toThrow(
      "KELD-IPC-003",
    );
  });

  test("does not coerce non-numeric runtime input before rejection", () => {
    let coerced = false;
    const hostile = {
      valueOf() {
        coerced = true;
        return 1;
      },
      toString() {
        coerced = true;
        return "1";
      },
    };
    const input = {
      kind: FrameKind.Call,
      flags: 0,
      channel: hostile as unknown as number,
      corr: 1,
      len: 0,
    };
    expect(() => encodeHeader(input)).toThrow("KELD-IPC-003");
    expect(coerced).toBe(false);
    const encodeUnchecked = encodeHeader as unknown as (
      header: unknown,
    ) => Uint8Array;
    expect(() => encodeUnchecked(null)).toThrow("KELD-IPC-003");
  });
});

describe("fail-closed header semantics", () => {
  test("unknown kind is KELD-IPC-002", () => {
    const encoded = encodeHeader({
      kind: FrameKind.Ping,
      flags: 0,
      channel: 0,
      corr: 0,
      len: 0,
    });
    encoded[3] = 11;
    expect(() => decodeHeader(encoded)).toThrow("KELD-IPC-002");
    expect(() => decodeHeader(encoded)).toThrow("unknown kipc frame kind: 11");
  });

  test("wrong-channel Err fails closed as KELD-IPC-005", () => {
    const waiter = lifecycleReplyWaiter(7);
    const wrongChannelErr = {
      kind: FrameKind.Err,
      flags: 0,
      channel: ECHO_CHANNEL,
      corr: 7,
      len: 4,
    };
    expect(() => validateReceivedHeader(waiter, wrongChannelErr)).toThrow(
      "KELD-IPC-005",
    );
    expect(() => validateReceivedHeader(waiter, wrongChannelErr)).toThrow(
      "wrong channel",
    );
    const good = {
      kind: FrameKind.Err,
      flags: 0,
      channel: LIFECYCLE_CHANNEL,
      corr: 7,
      len: 4,
    };
    expect(validateReceivedHeader(waiter, good)).toEqual(good);
  });
});

describe("GH-527 receive policy mirrors", () => {
  function frame(kind: number, channel: number, corr: number) {
    return { kind, flags: 0, channel, corr, len: 4 };
  }

  test("replyWaiter is the row-7 shape on its channel; lifecycle is its channel-3 call", () => {
    const fs = replyWaiter(2, 7);
    expect(validateReceivedHeader(fs, frame(FrameKind.Reply, 2, 7)).corr).toBe(
      7,
    );
    expect(validateReceivedHeader(fs, frame(FrameKind.Err, 2, 7)).kind).toBe(
      FrameKind.Err,
    );
    expect(() =>
      validateReceivedHeader(fs, frame(FrameKind.Reply, 2, 8)),
    ).toThrow("KELD-IPC-005: correlation does not match the awaited call");
    expect(() =>
      validateReceivedHeader(fs, frame(FrameKind.Reply, 3, 7)),
    ).toThrow("KELD-IPC-005: wrong channel for the session policy");
    expect(() =>
      validateReceivedHeader(fs, { ...frame(FrameKind.Ping, 2, 7), len: 0 }),
    ).toThrow("KELD-IPC-005: frame kind is not declared by the session policy");
    expect(lifecycleReplyWaiter(9)).toEqual(replyWaiter(LIFECYCLE_CHANNEL, 9));
  });

  test("replyWaiter refuses the HELLO channel and the REPLY-only echo channel", () => {
    expect(() =>
      replyWaiter(HANDSHAKE_CHANNEL as number as AllocatedChannel, 7),
    ).toThrow("KELD-IPC-005: channel 0 carries only HELLO");
    expect(() => replyWaiter(ECHO_CHANNEL, 7)).toThrow(
      "KELD-IPC-005: echo replies use the REPLY-only echo reply waiter",
    );
  });

  test("replyWaiter accepts only channel table ids, by type and at runtime (GH-597)", () => {
    expect(ALLOCATED_CHANNELS).toEqual([
      ECHO_CHANNEL,
      FS_CHANNEL,
      LIFECYCLE_CHANNEL,
      AUTH_CHANNEL,
      WINDOW_CHANNEL,
      DIALOG_CHANNEL,
      COMPAT_CONTROL_CHANNEL,
    ]);
    for (const channel of [
      ECHO_CHANNEL,
      FS_CHANNEL,
      LIFECYCLE_CHANNEL,
      AUTH_CHANNEL,
      WINDOW_CHANNEL,
      DIALOG_CHANNEL,
      COMPAT_CONTROL_CHANNEL,
    ]) {
      expect(isAllocatedChannel(channel)).toBe(true);
    }
    for (const unallocated of [HANDSHAKE_CHANNEL, 8, 9, 0xffff, 2.5, -1]) {
      expect(isAllocatedChannel(unallocated)).toBe(false);
    }
    // Type-level negative control: if `replyWaiter` widened its parameter to
    // `number`, this directive would be unused and `bun run typecheck` fails.
    // @ts-expect-error 8 is not an allocated channel
    expect(() => replyWaiter(8, 7)).toThrow(
      "KELD-IPC-005: channel is not allocated by the channel table",
    );
    for (const unallocated of [9, 0xffff]) {
      expect(() => replyWaiter(unallocated as AllocatedChannel, 7)).toThrow(
        "KELD-IPC-005: channel is not allocated by the channel table",
      );
    }
  });

  test("eventReceiver equals the lifecycle event policy and refuses other channels", () => {
    expect(eventReceiver(LIFECYCLE_CHANNEL)).toEqual(
      RECEIVE_POLICIES.lifecycleEventReceiver,
    );
    for (const channel of [0, ECHO_CHANNEL, 2, 0xffff]) {
      expect(() => eventReceiver(channel)).toThrow(
        "KELD-IPC-005: channel carries no host EVENTs",
      );
    }
  });
});

describe("FrameReader chunk queue", () => {
  test("the admitted compat header budget rejects max plus one without reading a body", async () => {
    for (const [kind, corr, max, policy] of [
      [FrameKind.Event, 0, 16_384, eventReceiver(COMPAT_CONTROL_CHANNEL)],
      [FrameKind.Reply, 7, 4_096, replyWaiter(COMPAT_CONTROL_CHANNEL, 7)],
      [FrameKind.Err, 7, 4_096, replyWaiter(COMPAT_CONTROL_CHANNEL, 7)],
    ] as const) {
      const header = {
        kind,
        flags: 0,
        channel: COMPAT_CONTROL_CHANNEL,
        corr,
        len: max,
      };
      expect(validateReceivedHeader(policy, header)).toEqual(header);
      expect(() =>
        validateReceivedHeader(policy, { ...header, len: max + 1, corr: 6 }),
      ).toThrow("KELD-IPC-005");
      const reader = new FrameReader();
      const pending = reader.readFrame((received) => {
        validateReceivedHeader(policy, received);
      });
      const sentinel = Uint8Array.of(0xab);
      reader.push(encodeHeader({ ...header, len: max + 1 }));
      expect(reader.pendingChunkCount()).toBe(0);
      await expect(pending).rejects.toThrow("KELD-IPC-004");
      reader.push(sentinel);
      expect(reader.bufferedBytes()).toBe(0);
      expect(sentinel).toEqual(Uint8Array.of(0xab));
    }
  });

  test("overlapping readFrame() rejects; the first waiter still gets the frame", async () => {
    const reader = new FrameReader();
    const first = reader.readFrame();
    await expect(reader.readFrame()).rejects.toThrow("KELD-IPC-005");
    reader.push(encodeFrame(FrameKind.Ping, 0, 1, new Uint8Array()));
    const frame = await first;
    expect(frame.header.kind).toBe(FrameKind.Ping);
    expect(frame.header.corr).toBe(1);
  });

  test("first byte starts one frame deadline that later fragments cannot renew", async () => {
    const reader = new FrameReader();
    const pending = reader.readFrame();
    const header = encodeHeader({
      kind: FrameKind.Event,
      flags: 0,
      channel: LIFECYCLE_CHANNEL,
      corr: 0,
      len: 1,
    });
    let offset = 0;
    const started = performance.now();
    reader.push(header.subarray(offset, ++offset));
    const drip = setInterval(() => {
      if (offset < header.length - 1)
        reader.push(header.subarray(offset, ++offset));
    }, 400);
    try {
      await expect(pending).rejects.toThrow("KELD-IPC-006");
    } finally {
      clearInterval(drip);
    }
    const elapsed = performance.now() - started;
    expect(elapsed).toBeGreaterThanOrEqual(APP_LINK_IO_DEADLINE_MS);
    expect(elapsed).toBeLessThan(APP_LINK_IO_DEADLINE_MS + 2_000);
  }, 8_000);

  test("deadline census progress survives later arrivals, consumption, and compaction", async () => {
    const reader = new FrameReader();
    const batchSize = 1_024;
    for (let i = 0; i < batchSize; i += 1) {
      reader.push(encodeFrame(FrameKind.Ping, 17, i + 1, new Uint8Array()));
    }
    const originalSubarray = Uint8Array.prototype.subarray;
    let chunkVisits = 0;
    Object.defineProperty(Uint8Array.prototype, "subarray", {
      configurable: true,
      value(this: Uint8Array, begin?: number, end?: number): Uint8Array {
        chunkVisits += 1;
        return originalSubarray.call(this, begin, end);
      },
    });
    try {
      await new Promise((resolve) =>
        setTimeout(resolve, APP_LINK_IO_DEADLINE_MS + 100),
      );
      for (let i = 0; i < batchSize; i += 1) {
        reader.push(
          encodeFrame(FrameKind.Ping, 17, batchSize + i + 1, new Uint8Array()),
        );
      }
      await new Promise((resolve) =>
        setTimeout(resolve, APP_LINK_IO_DEADLINE_MS + 100),
      );
    } finally {
      Reflect.deleteProperty(Uint8Array.prototype, "subarray");
    }
    expect(Uint8Array.prototype.subarray).toBe(originalSubarray);
    expect(chunkVisits).toBeLessThanOrEqual(batchSize * 2 + 4);
    const consumeCount = batchSize + 512;
    for (let i = 0; i < consumeCount; i += 1) {
      expect((await reader.readFrame()).header.corr).toBe(i + 1);
    }
    expect(reader.pendingChunkCount()).toBe(batchSize * 2 - consumeCount);
    reader.push(new Uint8Array([0x4b]));
    await new Promise((resolve) =>
      setTimeout(resolve, APP_LINK_IO_DEADLINE_MS + 100),
    );
    await expect(reader.readFrame()).rejects.toThrow("KELD-IPC-006");
  }, 19_000);

  test("arrival is captured before copy and late completion cannot beat a delayed timer", async () => {
    const reader = new FrameReader();
    const pending = reader.readFrame();
    const frame = encodeFrame(FrameKind.Ping, 17, 23, new Uint8Array());
    const started = 100;
    let now = started;
    const clockDescriptor = Object.getOwnPropertyDescriptor(performance, "now");
    const constructorDescriptor = Object.getOwnPropertyDescriptor(
      globalThis,
      "Uint8Array",
    );
    if (constructorDescriptor === undefined)
      throw new Error("global Uint8Array missing");
    const originalConstructor = globalThis.Uint8Array;
    let delayCopy = true;
    const delayedConstructor = new Proxy(originalConstructor, {
      construct(target, args, newTarget) {
        if (delayCopy && args[0] instanceof originalConstructor) {
          delayCopy = false;
          // Copy time must fall outside the first fragment's arrival timestamp.
          now += 25;
        }
        return Reflect.construct(target, args, newTarget);
      },
    });
    Object.defineProperty(performance, "now", {
      configurable: true,
      value: () => now,
    });
    try {
      Object.defineProperty(globalThis, "Uint8Array", {
        ...constructorDescriptor,
        value: delayedConstructor,
      });
      reader.push(frame.subarray(0, 1));
      expect(delayCopy).toBe(false);
      // Complete in the same turn, after the arrival deadline and before the
      // deadline calculated from the end of the copy.
      now = started + APP_LINK_IO_DEADLINE_MS + 10;
      reader.push(frame.subarray(1));
    } finally {
      Object.defineProperty(globalThis, "Uint8Array", constructorDescriptor);
      if (clockDescriptor === undefined) {
        Reflect.deleteProperty(performance, "now");
      } else {
        Object.defineProperty(performance, "now", clockDescriptor);
      }
    }
    await expect(pending).rejects.toThrow("KELD-IPC-006");
  });

  test("wall-clock rollback cannot extend a monotonic frame deadline", async () => {
    const originalDateNow = Date.now;
    const reader = new FrameReader();
    const pending = reader.readFrame();
    const started = performance.now();
    try {
      Date.now = () => -60_000;
      reader.push(new Uint8Array([0x4b]));
      await expect(pending).rejects.toThrow("KELD-IPC-006");
    } finally {
      Date.now = originalDateNow;
    }
    const elapsed = performance.now() - started;
    expect(elapsed).toBeGreaterThanOrEqual(APP_LINK_IO_DEADLINE_MS - 25);
    expect(elapsed).toBeLessThan(APP_LINK_IO_DEADLINE_MS + 1_500);
  }, 8_000);

  test("no-waiter late completion keeps deadline precedence over a later bad header", async () => {
    const reader = new FrameReader();
    const frame = encodeFrame(FrameKind.Ping, 17, 23, new Uint8Array());
    const malformed = encodeHeader({
      kind: FrameKind.Ping,
      flags: 0,
      channel: 0,
      corr: 0,
      len: 0,
    });
    malformed[3] = 99;
    reader.push(frame.subarray(0, 1));
    const started = performance.now();
    while (performance.now() - started < APP_LINK_IO_DEADLINE_MS + 10) {
      // Keep the overdue timer queued until both later inputs are present.
    }
    reader.push(frame.subarray(1));
    reader.push(malformed);
    await new Promise((resolve) => setTimeout(resolve, 1));
    await expect(reader.readFrame()).rejects.toThrow("KELD-IPC-006");
  }, 8_000);

  test("active waiter checks a late malformed header against the deadline first", async () => {
    const reader = new FrameReader();
    const pending = reader.readFrame();
    const malformed = encodeHeader({
      kind: FrameKind.Ping,
      flags: 0,
      channel: 0,
      corr: 0,
      len: 0,
    });
    malformed[3] = 99;
    reader.push(malformed.subarray(0, 1));
    const started = performance.now();
    while (performance.now() - started < APP_LINK_IO_DEADLINE_MS + 10) {
      // Hold the JS turn so the overdue callback cannot decide first.
    }
    reader.push(malformed.subarray(1));
    await expect(pending).rejects.toThrow("KELD-IPC-006");
  }, 8_000);

  test("queued partial frame keeps its first-byte clock before a waiter exists", async () => {
    const reader = new FrameReader();
    const complete = encodeFrame(FrameKind.Ping, 17, 23, new Uint8Array());
    const partial = encodeHeader({
      kind: FrameKind.Event,
      flags: 0,
      channel: LIFECYCLE_CHANNEL,
      corr: 0,
      len: 1,
    });
    reader.push(complete);
    await new Promise((resolve) => setTimeout(resolve, 300));
    reader.push(partial.subarray(0, 1));
    const partialArrived = performance.now();

    await new Promise((resolve) => setTimeout(resolve, 1_000));
    expect((await reader.readFrame()).header.kind).toBe(FrameKind.Ping);
    const waiterStarted = performance.now();
    await expect(reader.readFrame()).rejects.toThrow("KELD-IPC-006");
    const failedAt = performance.now();
    expect(failedAt - partialArrived).toBeGreaterThanOrEqual(
      APP_LINK_IO_DEADLINE_MS - 25,
    );
    expect(failedAt - partialArrived).toBeLessThan(
      APP_LINK_IO_DEADLINE_MS + 1_500,
    );
    expect(failedAt - waiterStarted).toBeLessThan(
      APP_LINK_IO_DEADLINE_MS - 500,
    );
  }, 8_000);

  test("deadline census follows the logical head after in-chunk consumption", async () => {
    const reader = new FrameReader();
    const firstPending = reader.readFrame();
    const first = encodeFrame(FrameKind.Ping, 17, 1, new Uint8Array());
    const second = encodeFrame(FrameKind.Ping, 17, 2, new Uint8Array());
    const prefix = new Uint8Array(first.length + 1);
    prefix.set(first, 0);
    prefix[first.length] = second[0];
    reader.push(prefix);
    expect((await firstPending).header.corr).toBe(1);
    reader.push(second.subarray(1));

    const originalSubarray = Uint8Array.prototype.subarray;
    const starts: Array<number | undefined> = [];
    Object.defineProperty(Uint8Array.prototype, "subarray", {
      configurable: true,
      value(this: Uint8Array, begin?: number, end?: number): Uint8Array {
        starts.push(begin);
        return originalSubarray.call(this, begin, end);
      },
    });
    try {
      await new Promise((resolve) =>
        setTimeout(resolve, APP_LINK_IO_DEADLINE_MS + 100),
      );
    } finally {
      Reflect.deleteProperty(Uint8Array.prototype, "subarray");
    }
    expect(starts[0]).toBe(first.length);
    expect((await reader.readFrame()).header.corr).toBe(2);
  }, 8_000);

  test("fragmented pushes keep a chunk queue, not a merged prefix", async () => {
    const payload = new Uint8Array(4096).fill(0x5a);
    const frame = encodeFrame(FrameKind.Reply, ECHO_CHANNEL, 1, payload);
    const reader = new FrameReader();
    const pending = reader.readFrame();
    const chunkSize = 1;
    for (let i = 0; i < frame.length; i += chunkSize) {
      reader.push(frame.subarray(i, i + chunkSize));
    }
    // After the last byte the frame resolves and the queue is consumed.
    const decoded = await pending;
    expect(decoded.payload.length).toBe(4096);
    expect(reader.bufferedBytes()).toBe(0);
    expect(reader.pendingChunkCount()).toBe(0);
  });

  test("an incomplete fragmented frame reports N chunks, not one concatenated buffer", () => {
    const reader = new FrameReader();
    const n = 64;
    for (let i = 0; i < n; i += 1) {
      reader.push(new Uint8Array([i & 0xff]));
    }
    expect(reader.bufferedBytes()).toBe(n);
    expect(reader.pendingChunkCount()).toBe(n);
  });

  test("an incomplete max-size frame reports exact byte and fragment counts without prefix concatenation", async () => {
    const header = encodeHeader({
      kind: FrameKind.Reply,
      flags: 0,
      channel: ECHO_CHANNEL,
      corr: 1,
      len: MAX_FRAME_LEN,
    });
    const reader = new FrameReader();
    const pending = reader.readFrame();
    for (let i = 0; i < header.length; i += 1) {
      reader.push(header.subarray(i, i + 1));
    }
    const extra = 128;
    try {
      for (let i = 0; i < extra; i += 1) {
        reader.push(new Uint8Array([i & 0xff]));
      }
      expect(reader.bufferedBytes()).toBe(HEADER_LEN + extra);
      expect(reader.pendingChunkCount()).toBe(HEADER_LEN + extra);
      expect(reader.bufferedBytes()).toBeLessThan(MAX_FRAME_LEN);
    } finally {
      // Always release the reader: a leaked 5 s deadline timer would otherwise
      // reject an unobserved promise inside a later deadline test.
      reader.fail(new Error("test teardown: incomplete max-size frame"));
    }
    await expect(pending).rejects.toThrow("test teardown");
  });

  test("retains an owned copy when a borrowed socket chunk is still incomplete", async () => {
    const reader = new FrameReader();
    const pending = reader.readFrame();
    reader.push(encodeHeader(FrameKind.Reply, 0, ECHO_CHANNEL, 1, 2));
    const borrowed = new Uint8Array([0x41]);
    reader.push(borrowed);
    borrowed[0] = 0x5a;
    reader.push(new Uint8Array([0x42]));
    expect((await pending).payload).toEqual(new Uint8Array([0x41, 0x42]));
  });

  test("consumes fragmented chunks without calling Array.shift", async () => {
    const shift = Object.getOwnPropertyDescriptor(Array.prototype, "shift");
    if (shift === undefined)
      throw new Error("Array.prototype.shift descriptor is missing");
    Object.defineProperty(Array.prototype, "shift", {
      ...shift,
      value(): never {
        throw new Error("Array.shift reindexes the frame queue");
      },
    });
    try {
      const reader = new FrameReader();
      const pending = reader.readFrame();
      reader.push(encodeHeader(FrameKind.Reply, 0, ECHO_CHANNEL, 1, 2));
      reader.push(new Uint8Array([0x41]));
      reader.push(new Uint8Array([0x42]));
      expect((await pending).payload).toEqual(new Uint8Array([0x41, 0x42]));
    } finally {
      Object.defineProperty(Array.prototype, "shift", shift);
    }
  });

  test("fails closed instead of retaining more than one maximum frame envelope", async () => {
    const reader = new FrameReader();
    reader.push(encodeHeader(FrameKind.Reply, 0, ECHO_CHANNEL, 1, 0));
    reader.push(new Uint8Array(MAX_FRAME_LEN + 1));
    expect(reader.bufferedBytes()).toBe(0);
    await expect(reader.readFrame()).rejects.toThrow("KELD-IPC-004");
  });

  test("fails closed when tiny fragments exceed the pending-chunk cap", async () => {
    const reader = new FrameReader();
    for (let i = 0; i <= MAX_PENDING_CHUNKS; i += 1) {
      reader.push(new Uint8Array([i & 0xff]));
    }
    expect(reader.bufferedBytes()).toBe(0);
    expect(reader.pendingChunkCount()).toBe(0);
    await expect(reader.readFrame()).rejects.toThrow("KELD-IPC-004");
  });
});

describe("FrameReader direct payload fill", () => {
  test("a fragmented payload is copied once with no per-fragment allocation", async () => {
    const payloadBytes = 64 * 1024;
    const chunkBytes = 256;
    const expected = new Uint8Array(payloadBytes);
    for (let i = 0; i < payloadBytes; i += 1) expected[i] = (i * 7) & 0xff;
    // Views are built before the census so the producer's own `subarray`
    // calls are not attributed to the reader.
    const fragments: Uint8Array[] = [];
    for (let offset = 0; offset < payloadBytes; offset += chunkBytes) {
      fragments.push(expected.subarray(offset, offset + chunkBytes));
    }
    const reader = new FrameReader();
    const pending = reader.readFrame();
    reader.push(
      encodeHeader(FrameKind.Reply, 0, ECHO_CHANNEL, 1, payloadBytes),
    );
    const constructorDescriptor = Object.getOwnPropertyDescriptor(
      globalThis,
      "Uint8Array",
    );
    if (constructorDescriptor === undefined)
      throw new Error("global Uint8Array missing");
    const originalConstructor = globalThis.Uint8Array;
    const originalSet = Uint8Array.prototype.set;
    let constructions = 0;
    let copiedBytes = 0;
    Object.defineProperty(globalThis, "Uint8Array", {
      ...constructorDescriptor,
      value: new Proxy(originalConstructor, {
        construct(target, args, newTarget) {
          constructions += 1;
          return Reflect.construct(target, args, newTarget);
        },
      }),
    });
    Object.defineProperty(Uint8Array.prototype, "set", {
      configurable: true,
      writable: true,
      value(this: Uint8Array, source: ArrayLike<number>, offset?: number) {
        copiedBytes += source.length;
        originalSet.call(this, source, offset);
      },
    });
    try {
      for (const fragment of fragments) reader.push(fragment);
    } finally {
      Object.defineProperty(globalThis, "Uint8Array", constructorDescriptor);
      Object.defineProperty(Uint8Array.prototype, "set", {
        configurable: true,
        writable: true,
        value: originalSet,
      });
    }
    expect(Uint8Array.prototype.set).toBe(originalSet);
    const frame = await pending;
    expect(frame.payload).toEqual(expected);
    // Every payload byte moved exactly once, from the callback buffer into the
    // payload, and no fragment allocated anything.
    expect(copiedBytes).toBe(payloadBytes);
    expect(constructions).toBe(0);
    expect(reader.bufferedBytes()).toBe(0);
    expect(reader.pendingChunkCount()).toBe(0);
  });

  test("a fragment that completes one frame and starts the next keeps both exact", async () => {
    const reader = new FrameReader();
    const first = reader.readFrame();
    const opening = new Uint8Array(HEADER_LEN + 2);
    opening.set(encodeHeader(FrameKind.Reply, 0, ECHO_CHANNEL, 1, 4), 0);
    opening.set([0xa0, 0xa1], HEADER_LEN);
    reader.push(opening);
    expect(reader.bufferedBytes()).toBe(HEADER_LEN + 2);
    expect(reader.pendingChunkCount()).toBe(1);
    const straddle = new Uint8Array(2 + HEADER_LEN + 1);
    straddle.set([0xa2, 0xa3], 0);
    straddle.set(encodeHeader(FrameKind.Reply, 0, ECHO_CHANNEL, 2, 2), 2);
    straddle[2 + HEADER_LEN] = 0xb0;
    reader.push(straddle);
    // The producer's buffer is reused after push returns: both the completed
    // frame and the queued remainder must already be owned copies.
    straddle.fill(0xff);
    const a = await first;
    expect(a.header.corr).toBe(1);
    expect(a.payload).toEqual(new Uint8Array([0xa0, 0xa1, 0xa2, 0xa3]));
    expect(reader.bufferedBytes()).toBe(HEADER_LEN + 1);
    expect(reader.pendingChunkCount()).toBe(1);
    const second = reader.readFrame();
    reader.push(new Uint8Array([0xb1]));
    const b = await second;
    expect(b.header.corr).toBe(2);
    expect(b.payload).toEqual(new Uint8Array([0xb0, 0xb1]));
    expect(reader.bufferedBytes()).toBe(0);
    expect(reader.pendingChunkCount()).toBe(0);
  });

  test("an incomplete direct fill expires on the frame deadline", async () => {
    const reader = new FrameReader();
    const pending = reader.readFrame();
    const started = performance.now();
    reader.push(encodeHeader(FrameKind.Reply, 0, ECHO_CHANNEL, 1, 2));
    reader.push(new Uint8Array([0x41]));
    expect(reader.bufferedBytes()).toBe(HEADER_LEN + 1);
    await expect(pending).rejects.toThrow("KELD-IPC-006");
    const elapsed = performance.now() - started;
    expect(elapsed).toBeGreaterThanOrEqual(APP_LINK_IO_DEADLINE_MS - 25);
    expect(elapsed).toBeLessThan(APP_LINK_IO_DEADLINE_MS + 1_500);
    expect(reader.bufferedBytes()).toBe(0);
  }, 8_000);

  test("late completion of a direct fill cannot beat the frame deadline", async () => {
    const reader = new FrameReader();
    const pending = reader.readFrame();
    reader.push(encodeHeader(FrameKind.Reply, 0, ECHO_CHANNEL, 1, 1));
    const started = performance.now();
    while (performance.now() - started < APP_LINK_IO_DEADLINE_MS + 10) {
      // Hold the JS turn so the already-due timer callback cannot decide first.
    }
    reader.push(new Uint8Array([0x41]));
    await expect(pending).rejects.toThrow("KELD-IPC-006");
  }, 8_000);

  test("a peer close during a direct fill rejects the truncated frame and releases it", async () => {
    const reader = new FrameReader();
    const pending = reader.readFrame();
    reader.push(encodeHeader(FrameKind.Reply, 0, ECHO_CHANNEL, 1, 4));
    reader.push(new Uint8Array([0x41, 0x42]));
    expect(reader.bufferedBytes()).toBe(HEADER_LEN + 2);
    reader.end(new Error("KELD-IPC-001: connection closed by peer"));
    await expect(pending).rejects.toThrow("KELD-IPC-001");
    expect(reader.bufferedBytes()).toBe(0);
    expect(reader.pendingChunkCount()).toBe(0);
    await expect(reader.readFrame()).rejects.toThrow("KELD-IPC-001");
  });
});

describe("u32 postcard varint bounds", () => {
  test("rejects overflow in the fifth byte and any sixth byte", () => {
    expect(() =>
      decodeVarint(new Uint8Array([0x80, 0x80, 0x80, 0x80, 0x10]), 0),
    ).toThrow("KELD-IPC-003");
    expect(() =>
      decodeVarint(new Uint8Array([0x80, 0x80, 0x80, 0x80, 0x80, 0x00]), 0),
    ).toThrow("KELD-IPC-003");
    expect(
      decodeVarint(new Uint8Array([0xff, 0xff, 0xff, 0xff, 0x0f]), 0),
    ).toEqual([0xffff_ffff, 5]);
  });

  test("rejects non-integer and out-of-range offsets", () => {
    const bytes = new Uint8Array([0]);
    for (const offset of [-1, 0.5, 2]) {
      expect(() => decodeVarint(bytes, offset)).toThrow("KELD-IPC-003");
    }
  });

  test("postcard strings reuse the bounded decoder", () => {
    expect(() =>
      decodePostcardStringAt(new Uint8Array([0x80, 0x80, 0x80, 0x80, 0x10]), 0),
    ).toThrow("KELD-IPC-003");
  });
});

describe("DrainSignal / WriteQueue", () => {
  test("one fire wakes every waiter", async () => {
    const drain = new DrainSignal();
    const first = drain.wait();
    const second = drain.wait();
    drain.fire();
    await Promise.all([first, second]);
  });

  test("wall-clock jumps do not expire a progressing write", async () => {
    const originalDateNow = Date.now;
    let wallOffsetMs = 0;
    let writes = 0;
    let allowCompletion = false;
    let pending: Promise<void> | undefined;
    let observeFirstWrite!: () => void;
    let observeSecondWrite!: () => void;
    const firstWrite = new Promise<void>((resolve) => {
      observeFirstWrite = resolve;
    });
    const secondWrite = new Promise<void>((resolve) => {
      observeSecondWrite = resolve;
    });
    const beforeWatchdog = async <T>(
      promise: Promise<T>,
      stage: string,
    ): Promise<T> => {
      let timer: ReturnType<typeof setTimeout> | undefined;
      const watchdog = new Promise<T>((_resolve, reject) => {
        timer = setTimeout(
          () => reject(new Error(`test watchdog expired: ${stage}`)),
          500,
        );
      });
      try {
        return await Promise.race([promise, watchdog]);
      } finally {
        if (timer !== undefined) clearTimeout(timer);
      }
    };
    const drain = new DrainSignal();
    const queue = new WriteQueue(
      {
        write(data: Uint8Array): number {
          writes += 1;
          if (writes === 1) observeFirstWrite();
          if (writes === 2) observeSecondWrite();
          return allowCompletion ? data.length : 0;
        },
        end(): void {},
      },
      drain,
    );
    Date.now = () => originalDateNow() + wallOffsetMs;

    try {
      const writing = queue.writeFrame(
        FrameKind.Ping,
        0,
        0,
        1,
        new Uint8Array(),
      );
      pending = writing;
      await beforeWatchdog(firstWrite, "first write");
      expect(writes).toBe(1);

      wallOffsetMs = -60_000;
      drain.fire();
      await beforeWatchdog(secondWrite, "second write after rollback");
      expect(writes).toBe(2);

      wallOffsetMs = 60_000;
      allowCompletion = true;
      drain.fire();
      await expect(
        beforeWatchdog(writing, "write completion after forward jump"),
      ).resolves.toBeUndefined();
      expect(writes).toBe(3);
    } finally {
      Date.now = originalDateNow;
      allowCompletion = true;
      drain.fire();
      await pending?.catch(() => undefined);
    }
  });

  test("a failed mid-frame write poisons later writes", async () => {
    const out: number[] = [];
    let writes = 0;
    const queue = new WriteQueue(
      {
        write(data: Uint8Array): number {
          writes += 1;
          if (writes === 1) {
            for (let i = 0; i < 8; i += 1) out.push(data[i]!);
            return 8;
          }
          if (writes === 2) return -1;
          for (let i = 0; i < data.length; i += 1) out.push(data[i]!);
          return data.length;
        },
        end(): void {},
      },
      new DrainSignal(),
    );
    await expect(
      queue.writeFrame(FrameKind.Ping, 0, 0, 1, new Uint8Array()),
    ).rejects.toThrow("KELD-IPC-001");
    await expect(
      queue.writeFrame(FrameKind.Ping, 0, 0, 2, new Uint8Array()),
    ).rejects.toThrow("KELD-IPC-001");
    expect(out.length).toBe(8);
  });

  test("an oversized payload fails before socket effects without poisoning later writes", async () => {
    let writes = 0;
    const queue = new WriteQueue(
      {
        write(data: Uint8Array): number {
          writes += 1;
          return data.length;
        },
        end(): void {},
      },
      new DrainSignal(),
    );
    await expect(
      queue.writeFrame(
        FrameKind.Call,
        0,
        ECHO_CHANNEL,
        1,
        new Uint8Array(MAX_FRAME_LEN + 1),
      ),
    ).rejects.toThrow("KELD-IPC-004");
    expect(writes).toBe(0);
    await expect(
      queue.writeFrame(FrameKind.Ping, 0, 0, 2, new Uint8Array()),
    ).resolves.toBeUndefined();
    expect(writes).toBe(1);
  });
});

describe("deadline leftover I/O", () => {
  test("withIoDeadline leaves FrameReader.#pending until fail() closes it", async () => {
    const reader = new FrameReader();
    await expect(withIoDeadline(reader.readFrame(), 20)).rejects.toThrow(
      "KELD-IPC-006",
    );
    await expect(reader.readFrame()).rejects.toThrow("KELD-IPC-005");
    reader.fail(kipcError("KELD-IPC-001", "session is closed"));
    await expect(reader.readFrame()).rejects.toThrow("KELD-IPC-001");
  });

  test("end() still returns complete buffered frames in order, then the close error", async () => {
    const reader = new FrameReader();
    const first = encodeFrame(
      FrameKind.Event,
      LIFECYCLE_CHANNEL,
      0,
      new Uint8Array([0]),
    );
    const second = encodeFrame(
      FrameKind.Event,
      LIFECYCLE_CHANNEL,
      0,
      new Uint8Array([1]),
    );
    const partial = encodeFrame(
      FrameKind.Event,
      LIFECYCLE_CHANNEL,
      0,
      new Uint8Array([2, 3]),
    ).subarray(0, 17);
    const bytes = new Uint8Array(first.length + second.length + partial.length);
    bytes.set(first, 0);
    bytes.set(second, first.length);
    bytes.set(partial, first.length + second.length);
    reader.push(bytes);
    reader.end(kipcError("KELD-IPC-001", "connection closed by peer"));
    reader.push(
      encodeFrame(FrameKind.Event, LIFECYCLE_CHANNEL, 0, new Uint8Array([9])),
    );
    expect((await reader.readFrame()).payload).toEqual(new Uint8Array([0]));
    expect((await reader.readFrame()).payload).toEqual(new Uint8Array([1]));
    await expect(reader.readFrame()).rejects.toThrow(
      "KELD-IPC-001: connection closed by peer",
    );
    await expect(reader.readFrame()).rejects.toThrow(
      "KELD-IPC-001: connection closed by peer",
    );
  });

  test("end() with a parked read and nothing buffered rejects it at once", async () => {
    const reader = new FrameReader();
    const pending = reader.readFrame();
    reader.end(kipcError("KELD-IPC-001", "connection closed by peer"));
    await expect(pending).rejects.toThrow("KELD-IPC-001");
  });

  test("fail() then drain.fire() rejects the parked read and wakes writers", async () => {
    const reader = new FrameReader();
    const drain = new DrainSignal();
    const pending = reader.readFrame();
    const waiting = drain.wait();
    reader.fail(kipcError("KELD-IPC-001", "connection closed by peer"));
    drain.fire();
    await expect(pending).rejects.toThrow("KELD-IPC-001");
    await waiting;
  });

  test("connect failure handlers reject the reader before waking writers", async () => {
    const originalConnect = Bun.connect;
    let handlers: Record<string, (...args: never[]) => void> = {};
    Bun.connect = (async (opts: {
      socket?: Record<string, (...args: never[]) => void>;
    }) => {
      handlers = opts.socket ?? {};
      return { write: () => 1, end: () => undefined };
    }) as unknown as typeof Bun.connect;

    try {
      for (const name of ["error", "close", "connectError"] as const) {
        const reader = new FrameReader();
        const drain = new DrainSignal();
        const endpoint =
          process.platform === "win32" ? "9000" : "/tmp/keld-kipc-test.sock";
        await connectKipcSocket(endpoint, reader, drain);

        const outcomes: string[] = [];
        const read = reader.readFrame().then(
          () => outcomes.push("read-resolved"),
          () => outcomes.push("read-rejected"),
        );
        const waiting = drain
          .wait()
          .then(() => outcomes.push("drain-resolved"));
        const handler = handlers[name];
        expect(handler).toBeDefined();
        if (name === "close") {
          handler?.();
        } else {
          handler?.(undefined as never, new Error(`${name} test`) as never);
        }
        await Promise.all([read, waiting]);
        expect(outcomes).toEqual(["read-rejected", "drain-resolved"]);
      }
    } finally {
      Bun.connect = originalConnect;
    }
  });
});

describe("synchronous Worker ingress uses the canonical reader", () => {
  test("a coalesced callback owns only its header before header refusal", () => {
    const reader = new FrameReader();
    let observed = -1;
    let frames = 0;
    let failure: Error | undefined;
    reader.consumeFrames({
      admitHeader: (header) => {
        observed = reader.bufferedBytes();
        validateReceivedHeader(eventReceiver(COMPAT_CONTROL_CHANNEL), header);
      },
      admitPrefix: () => true,
      frame: () => {
        frames += 1;
      },
      error: (error) => {
        failure = error;
      },
    });
    const callback = new Uint8Array(300_000);
    callback.set(
      encodeHeader(FrameKind.Event, 0, COMPAT_CONTROL_CHANNEL, 0, 16_385),
    );
    reader.push(callback);
    expect(observed).toBe(HEADER_LEN);
    expect(failure?.message).toContain("compat DATA exceeds");
    expect(frames).toBe(0);
    expect(reader.bufferedBytes()).toBe(0);
  });

  test("one callback is consumed in order without an owned remainder", () => {
    const reader = new FrameReader();
    const body = new Uint8Array(8192);
    const frame = encodeFrame(FrameKind.Event, WINDOW_CHANNEL, 0, body);
    const callback = new Uint8Array(frame.length * 40);
    for (let index = 0; index < 40; index++) {
      callback.set(frame, index * frame.length);
      callback[index * frame.length + HEADER_LEN] = index;
    }
    const seen: number[] = [];
    let failure: Error | undefined;
    reader.consumeFrames({
      admitHeader: (header) => {
        validateReceivedHeader(eventReceiver(WINDOW_CHANNEL), header);
      },
      admitPrefix: () => true,
      frame: (received) => {
        expect(reader.bufferedBytes()).toBe(0);
        seen.push(received.payload[0]);
      },
      error: (error) => {
        failure = error;
      },
    });
    reader.push(callback);
    expect(failure).toBeUndefined();
    expect(seen).toEqual(Array.from({ length: 40 }, (_, index) => index));
    expect(reader.bufferedBytes()).toBe(0);
    reader.fail(kipcError("KELD-IPC-001", "fixture complete"));
  });

  test("fragmented class prefix precedes exact body allocation and preserves overlong varints", () => {
    const reader = new FrameReader();
    const admittedAt: number[] = [];
    let frames = 0;
    let failure: Error | undefined;
    reader.consumeFrames({
      admitHeader: () => {},
      admitPrefix: (_header, prefix) => {
        if (prefix.length === 0 || (prefix[prefix.length - 1] & 0x80) !== 0)
          return false;
        expect(decodeVarint(prefix, 0)[0]).toBe(0);
        admittedAt.push(reader.bufferedBytes());
        return true;
      },
      frame: (frame) => {
        expect(frame.payload).toEqual(Uint8Array.of(0x80, 0, 7));
        frames += 1;
      },
      error: (error) => {
        failure = error;
      },
    });
    const wire = encodeFrame(
      FrameKind.Event,
      COMPAT_CONTROL_CHANNEL,
      0,
      Uint8Array.of(0x80, 0, 7),
    );
    for (const byte of wire) reader.push(Uint8Array.of(byte));
    expect(failure).toBeUndefined();
    expect(admittedAt).toEqual([HEADER_LEN + 2]);
    expect(frames).toBe(1);
    reader.fail(kipcError("KELD-IPC-001", "fixture complete"));
  });
});
