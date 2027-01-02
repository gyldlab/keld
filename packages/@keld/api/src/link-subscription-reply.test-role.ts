/** Real LifecycleLink with a controlled Worker: a bad window subscription reply ends the link. */
import assert from "node:assert/strict";
import { mock } from "bun:test";
import * as transport from "@keld/kipc";

let answer: () => Uint8Array = () => Uint8Array.of(1);
let closes = 0;
const worker = {
  stateFactCapacity: 16,
  setStateApplier() {},
  onEvent() {},
  onEventAfterRingRelease: () => () => {},
  setCallHandler() {},
  onEnd() {},
  call: async () => answer(),
  close() {
    closes += 1;
  },
};
await mock.module("@keld/kipc", () => ({
  ...transport,
  WorkerLink: { open: async () => worker },
}));
assert.equal(transport.nativeFacadeBootSelected, true);
const { LifecycleLink } = await import("./link.ts");
const connect = () =>
  LifecycleLink.connect("controlled-link", {
    onReady() {
      throw new Error("a refused subscription must not become Ready");
    },
    onLastWindowClosed() {},
    onLinkDead() {},
  });

// Control: the accepted reply connects and does not close the link.
await connect();
assert.equal(closes, 0);

const reply =
  (...bytes: number[]) =>
  () =>
    Uint8Array.from(bytes);
const fail = (message: string) => () => {
  throw new Error(message);
};
const cases: [() => Uint8Array, RegExp][] = [
  // Malformed or wrong replies.
  ...[[], [0], [1, 0], [2], [2, 0, 0], [3], [0x80]].map(
    (bytes): [() => Uint8Array, RegExp] => [reply(...bytes), /^KELD-IPC-003: /],
  ),
  // Typed refusals keep their reason.
  ...[0, 1, 2, 3].map((reason): [() => Uint8Array, RegExp] => [
    reply(2, reason),
    new RegExp(`^KELD-CORE-045: .*\\(reason ${reason}\\)`),
  ]),
  // Peer close and deadline keep the transport's own error.
  [fail("KELD-IPC-022: peer closed"), /^KELD-IPC-022: peer closed$/],
  [fail("KELD-IPC-006: deadline"), /^KELD-IPC-006: deadline$/],
];
for (const [index, [next, message]] of cases.entries()) {
  answer = next;
  closes = 0;
  await assert.rejects(connect(), { message }, `case ${index}`);
  assert.equal(closes, 1, `case ${index} closes the link once`);
}
console.log(`PASS ${cases.length} subscription failures`);
