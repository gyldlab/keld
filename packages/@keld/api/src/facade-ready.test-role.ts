import assert from "node:assert/strict";
import { mock } from "bun:test";
import * as transport from "@keld/kipc";

const mode = process.argv[2];
assert(mode === "win32" || mode === "darwin" || mode === "darwin-refused");
assert(transport.nativeFacadeBootSelected);
const mac = mode.startsWith("darwin");
const { COMPAT_CONTROL_CHANNEL, LIFECYCLE_CHANNEL, WINDOW_CHANNEL } = transport;
const calls: number[] = [];
let ready = 0;
let closed = 0;
let lifecycleEvent: ((payload: Uint8Array) => void) | undefined;
const peer = {
  stateFactCapacity: 16,
  setStateApplier() {},
  onEvent(channel: number, listener: typeof lifecycleEvent) {
    if (channel === LIFECYCLE_CHANNEL) lifecycleEvent = listener;
  },
  onEventAfterRingRelease() {},
  setCallHandler() {},
  onEnd() {},
  async call(channel: number, payload: Uint8Array) {
    assert.equal(channel, LIFECYCLE_CHANNEL);
    assert.equal(payload[0], 1);
    calls.push(payload[1]!);
    if (calls.length === 1) {
      lifecycleEvent!(Uint8Array.of(0));
      assert.equal(ready, 0, "window replay must finish before Ready");
    }
    if (payload[1] === COMPAT_CONTROL_CHANNEL) {
      assert.equal(ready, 0, "compat replay must finish before macOS Ready");
      if (!mac || mode === "darwin-refused") return Uint8Array.of(2, 0);
    }
    return Uint8Array.of(1);
  },
  close() {
    closed++;
  },
};
mock.module("@keld/kipc", () => ({
  ...transport,
  WorkerLink: { open: async () => peer },
}));
const { LifecycleLink } = await import("./link.ts");
const descriptor = Object.getOwnPropertyDescriptor(process, "platform")!;
Object.defineProperty(process, "platform", { value: mac ? "darwin" : "win32" });
try {
  const connected = LifecycleLink.connect("controlled-link", {
    onReady() {
      ready++;
    },
    onLastWindowClosed() {},
    onLinkDead(error) {
      throw error;
    },
  });
  if (mode === "darwin-refused") {
    await assert.rejects(connected, /Host refused the compat subscription/);
    assert.equal(ready, 0);
    assert.equal(closed, 1);
  } else {
    assert((await connected).windowSource);
    assert.equal(ready, 1);
    assert.equal(closed, 0);
  }
  assert.deepEqual(
    calls,
    mac ? [WINDOW_CHANNEL, COMPAT_CONTROL_CHANNEL] : [WINDOW_CHANNEL],
  );
} finally {
  Object.defineProperty(process, "platform", descriptor);
}
console.log("PASS facade readiness", mode);
