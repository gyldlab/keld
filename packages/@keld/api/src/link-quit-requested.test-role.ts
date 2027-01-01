/** Real LifecycleLink with a controlled socket Worker: authenticated applier vs dispatch. */
import assert from "node:assert/strict";
import { mock } from "bun:test";
import * as transport from "@keld/kipc";

const appliers = new Map<number, (payload: Uint8Array) => void>();
const listeners = new Map<number, (payload: Uint8Array) => void>();
const replayGap = process.argv[2] === "replay-gap";
const channel = transport.LIFECYCLE_CHANNEL;
const apply = (bytes: Uint8Array) => appliers.get(channel)?.(bytes);
const dispatch = (bytes: Uint8Array) => listeners.get(channel)?.(bytes);
const openFile = Buffer.concat([
  Uint8Array.of(4),
  transport.encodePostcardString("/private/tmp/owned.drawio"),
]);
const seen: string[] = [];
let admission = true;
const worker = {
  stateFactCapacity: 16,
  setStateApplier(channel: number, handler: (payload: Uint8Array) => void) {
    appliers.set(channel, handler);
  },
  onEvent(channel: number, handler: (payload: Uint8Array) => void) {
    listeners.set(channel, handler);
  },
  onEventAfterRingRelease(
    channel: number,
    dispatch: (payload: Uint8Array) => () => void,
  ) {
    // This lifecycle fixture never emits compat messages. The real ring-release
    // ordering is verified separately against the actual WorkerLink.
    assert.equal(channel, transport.COMPAT_CONTROL_CHANNEL);
    listeners.set(channel, (payload) => dispatch(payload)());
    return () => {
      listeners.delete(channel);
    };
  },
  setCallHandler() {},
  onEnd() {},
  async call(_channel: number, payload: Uint8Array) {
    if (
      replayGap &&
      payload[0] === 1 &&
      payload[1] ===
        (process.platform === "darwin"
          ? transport.COMPAT_CONTROL_CHANNEL
          : transport.WINDOW_CHANNEL)
    ) {
      // The last Subscribe reply is still withheld. Only authenticated raw
      // Ready opens the API's retention path, never public Ready itself.
      for (const bytes of [
        Uint8Array.of(3),
        Uint8Array.of(2),
        openFile,
        Uint8Array.of(0),
        Uint8Array.of(3),
        Uint8Array.of(2),
        openFile,
      ]) {
        apply(bytes);
        dispatch(bytes);
      }
      assert.deepEqual(seen, [
        "raw-ready",
        "reopen-requested",
        "quit-requested",
        "open-file:/private/tmp/owned.drawio",
      ]);
    }
    if (payload[0] === 1) return Uint8Array.of(1);
    throw new Error("no outbound window calls in this lifecycle contract");
  },
  close() {
    admission = false;
  },
  get callAdmissionOpen() {
    return admission;
  },
};
await mock.module("@keld/kipc", () => ({
  ...transport,
  WorkerLink: { open: async () => worker },
}));
assert.equal(
  transport.nativeFacadeBootSelected,
  true,
  "launch-selected native mode",
);
const { LifecycleLink } = await import("./link.ts");

let dispatchedSession: unknown;
let connectedSession: unknown;
const session = await LifecycleLink.connect("controlled-link", {
  onConnected(current) {
    connectedSession = current;
  },
  onRawReady(current) {
    assert.equal(current, connectedSession);
    if (replayGap) seen.push("raw-ready");
  },
  onReady() {
    seen.push("ready");
  },
  onLastWindowClosed() {
    seen.push("last-window");
  },
  onQuitRequested(current) {
    dispatchedSession = current;
    seen.push("quit-requested");
  },
  onReopenRequested(current) {
    assert.equal(current, connectedSession);
    seen.push("reopen-requested");
  },
  onOpenFileRequested(current, path) {
    assert.equal(current, connectedSession);
    seen.push("open-file:" + path);
  },
  onLinkDead() {
    throw new Error("unexpected link death");
  },
});
if (replayGap) {
  assert.deepEqual(seen, [
    "raw-ready",
    "reopen-requested",
    "quit-requested",
    "open-file:/private/tmp/owned.drawio",
    "ready",
  ]);
  session.close();
  console.log("PASS scoped-lifecycle-quit-requested-current-link");
  process.exit(0);
}
apply(Uint8Array.of(3));
dispatch(Uint8Array.of(3));
apply(openFile);
dispatch(openFile);
apply(Uint8Array.of(2));
dispatch(Uint8Array.of(2));
assert.deepEqual(seen, [], "pre-Ready intent cannot invoke an endpoint");
apply(Uint8Array.of(0));
dispatch(Uint8Array.of(0));
apply(Uint8Array.of(2));
dispatch(Uint8Array.of(2));
assert.deepEqual(seen, ["ready", "quit-requested"]);
assert.equal(
  dispatchedSession,
  session,
  "dispatch retains the exact admitted link object",
);
apply(Uint8Array.of(1));
dispatch(Uint8Array.of(1));
assert.deepEqual(seen, ["ready", "quit-requested", "last-window"]);
apply(Uint8Array.of(3));
dispatch(Uint8Array.of(3));
apply(openFile);
dispatch(openFile);
assert.deepEqual(seen, [
  "ready",
  "quit-requested",
  "last-window",
  "reopen-requested",
  "open-file:/private/tmp/owned.drawio",
]);
for (const malformed of [
  Uint8Array.of(4),
  Uint8Array.of(5),
  Uint8Array.of(2, 0),
  Uint8Array.of(0x82, 0),
])
  assert.throws(() => apply(malformed), /KELD-IPC-003/);
admission = false;
const beforeRetirement = [...seen];
apply(Uint8Array.of(3));
dispatch(Uint8Array.of(3));
apply(openFile);
dispatch(openFile);
assert.deepEqual(seen, beforeRetirement);
apply(Uint8Array.of(2));
dispatch(Uint8Array.of(2));
assert.equal(
  seen.filter((v) => v === "quit-requested").length,
  1,
  "terminal-admission buffered intent is not dispatched",
);
session.close();
apply(Uint8Array.of(2));
dispatch(Uint8Array.of(2));
assert.equal(
  seen.filter((v) => v === "quit-requested").length,
  1,
  "closed predecessor cannot gain a later callback",
);
console.log("PASS scoped-lifecycle-quit-requested-current-link");
