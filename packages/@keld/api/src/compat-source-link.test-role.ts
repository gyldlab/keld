/** Real WorkerLink and mirror fixture. The peer does not prove native admission. */
import assert from "node:assert/strict";
import {
  COMPAT_CONTROL_CHANNEL,
  ECHO_CHANNEL,
  WINDOW_CHANNEL,
  WORKER_LINK_CONTROL,
  WORKER_LINK_TEST_WORDS,
  withIoDeadline,
} from "@keld/kipc";
import {
  decodeCompatControlResponse,
  encodeCompatControlRequest,
} from "@keld/kipc/compat-control";
import { openWorkerLinkForTest } from "../../kipc/src/test-hooks.ts";
import { attachMirror } from "./mirror.ts";
import { CompatSource } from "./compat-source.ts";
import { WindowSource } from "./window-source.ts";

const ref = { id: 7, incarnation: 300n };
const missing = process.argv[2] === "missing";
const materialize = process.argv[2] === "materialize";
const sender = {};
const windows = new WindowSource(() => {}, true, true);
const { link, control } = await openWorkerLinkForTest(
  {
    link: process.env.KELD_APP_LINK!,
    receive: {
      eventChannels: [WINDOW_CHANNEL, COMPAT_CONTROL_CHANNEL],
      callReceivers: [],
    },
  },
  {
    words: new Int32Array(
      new SharedArrayBuffer(WORKER_LINK_TEST_WORDS.LENGTH * 4),
    ),
  },
);
const completed = Promise.withResolvers<void>();
let dispatched = 0;
let beforeRelease = 0;
let beforeReleaseBytes = 0;
const source = new CompatSource(
  COMPAT_CONTROL_CHANNEL,
  windows,
  (window) =>
    !missing &&
    !materialize &&
    window.id === ref.id &&
    window.incarnation === ref.incarnation
      ? sender
      : undefined,
  (event, window, captured, current) => {
    assert.equal(captured, sender);
    assert.deepEqual(window, ref);
    assert.equal(event.navigation, 1);
    assert.equal(current(window, event.webview, event.navigation), false);
    dispatched += 1;
    beforeRelease = Atomics.load(control, WORKER_LINK_CONTROL.R_RECS) >>> 0;
    beforeReleaseBytes =
      Atomics.load(control, WORKER_LINK_CONTROL.R_BYTES) >>> 0;
    return { variant: "Consumed" };
  },
  (request) => {
    assert.equal(
      missing,
      false,
      "no CONTROL operation is sent after source failure",
    );
    assert.equal(
      Atomics.load(control, WORKER_LINK_CONTROL.R_RECS) >>> 0,
      beforeRelease + 1,
    );
    // The literal fixture is 16 header bytes and 33 encoded payload bytes.
    assert.equal(
      Atomics.load(control, WORKER_LINK_CONTROL.R_BYTES) >>> 0,
      beforeReleaseBytes + 49,
    );
    void link
      .call(COMPAT_CONTROL_CHANNEL, encodeCompatControlRequest(request), 30_000)
      .then((bytes) => {
        assert.deepEqual(decodeCompatControlResponse(bytes), {
          variant: "Released",
        });
        source.confirmRelease();
        completed.resolve();
      }, completed.reject);
  },
);
link.onEnd((error) => {
  if (!missing) return;
  try {
    assert.equal(error.code, "KELD-IPC-005");
    assert.match(error.message, /compat DATA lost its original facade/);
    assert.equal(dispatched, 0);
    assert.equal(Atomics.load(control, WORKER_LINK_CONTROL.R_RECS) >>> 0, 5);
    assert.equal(Atomics.load(control, WORKER_LINK_CONTROL.R_BYTES) >>> 0, 153);
    completed.resolve();
  } catch (error) {
    completed.reject(error);
  }
});
attachMirror(link, windows);
const pending = attachMirror(link, source, (fact) => {
  if (missing && fact.event.variant === "RendererMessage") {
    assert.equal(Atomics.load(control, WORKER_LINK_CONTROL.R_RECS) >>> 0, 4);
    assert.equal(Atomics.load(control, WORKER_LINK_CONTROL.R_BYTES) >>> 0, 134);
  }
  source.released(fact);
});
assert.deepEqual(
  link.callBlocking(ECHO_CHANNEL, Uint8Array.of(9), 30_000),
  Uint8Array.of(7),
);
assert.equal(
  dispatched,
  0,
  "application callbacks stay deferred during the blocking call",
);
if (materialize) {
  pending.visitPending((fact) => source.bindPendingFacade(fact, ref, sender));
  assert.deepEqual(
    link.callBlocking(ECHO_CHANNEL, Uint8Array.of(8), 30_000),
    Uint8Array.of(8),
  );
  assert.equal(windows.get(ref)?.host_destroyed, true);
} else {
  assert.equal(windows.get(ref)?.document?.current, false);
}
await withIoDeadline(completed.promise);
assert.equal(dispatched, missing ? 0 : 1);
if (!missing) assert.equal(source.hasPendingReleases, false);
source.end();
link.close();
console.log(
  missing
    ? "PASS missing sender terminal and physical drain"
    : materialize
      ? "PASS retained fact materialized before destroy"
      : "PASS actual WorkerLink apply, deferred sender, and physical release",
);
