import assert from "node:assert/strict";
import {
  ECHO_CHANNEL,
  LIFECYCLE_CHANNEL,
  WorkerLink,
  WORKER_LINK_TEST_WORDS,
  WORKER_LINK_CONTROL,
  isCallError,
  withIoDeadline,
} from "../src/transport.ts";
import { openWorkerLinkForTest } from "../src/test-hooks.ts";

const mode = process.argv[2];
const words = new Int32Array(
  new SharedArrayBuffer(WORKER_LINK_TEST_WORDS.LENGTH * 4),
);
const held =
  mode === "worker-delayed" ||
  mode === "main-first" ||
  mode === "max" ||
  mode === "max-plus-one";
const prefix = "KELD-IPC-003: original peer ";
const diagnostic =
  mode === "max" || mode === "max-plus-one"
    ? prefix + "x".repeat((mode === "max" ? 4096 : 4097) - prefix.length)
    : undefined;
const { link, control } = await openWorkerLinkForTest(
  {
    link: process.env.KELD_APP_LINK!,
    receive: { eventChannels: [LIFECYCLE_CHANNEL], callReceivers: [] },
    // Odd reply size verifies diagnostic alignment independently of the ring.
    replyBytes: 4097,
  },
  {
    words,
    terminalBarrier: held
      ? mode === "main-first"
        ? "before-state"
        : "before-cause"
      : undefined,
    terminalCauseForTest: diagnostic,
  },
);
const ended = new Promise<Error>((resolve) => link.onEnd(resolve));
const encoder = new TextEncoder();
let mutations = 0;
let terminal: unknown;
const mutate = () => {
  mutations++;
  throw new Proxy(
    {},
    {
      get() {
        throw new Error("thrown-value inspection ran");
      },
    },
  );
};
function caught(run: () => void): unknown {
  try {
    run();
  } catch (error) {
    return error;
  }
  assert.fail("expected the canonical terminal");
}
function releaseBarrier() {
  Atomics.store(words, WORKER_LINK_TEST_WORDS.TERMINAL_RELEASE, 1);
  Atomics.notify(words, WORKER_LINK_TEST_WORDS.TERMINAL_RELEASE);
}
try {
  if (held) {
    const pending = link
      .call(ECHO_CHANNEL, encoder.encode("fault"), 10_000)
      .then(
        () => {
          throw new Error("malformed peer unexpectedly answered");
        },
        (error) => error,
      );
    assert.notEqual(
      Atomics.wait(words, WORKER_LINK_TEST_WORDS.TERMINAL_BARRIER, 0, 8_000),
      "timed-out",
      "Worker did not reach the explicit terminal barrier",
    );
    if (mode === "main-first") {
      assert.equal(Atomics.load(control, WORKER_LINK_CONTROL.STATE), 0);
      terminal = caught(() => link.runStateMutation(mutate));
      assert.equal(mutations, 1);
    } else {
      assert.equal(Atomics.load(control, WORKER_LINK_CONTROL.STATE), 22);
      // Existing blocking-call contract must already retain the original cause.
      const pendingError = caught(() =>
        link.callBlocking(ECHO_CHANNEL, encoder.encode("never-written"), 1_000),
      );
      assert.ok(isCallError(pendingError));
      assert.equal(pendingError.code, "KELD-IPC-022");
      assert.ok(
        pendingError.message.includes(diagnostic ? prefix : "KELD-IPC-005"),
        "the winning Worker cause is missing while its MessagePort message is held",
      );
      terminal = caught(() => link.runStateMutation(mutate));
      assert.equal(mutations, 0, "a terminal link ran the state mutation");
    }
    releaseBarrier();
    const pendingError = await withIoDeadline(pending, 10_000);
    assert.ok(isCallError(pendingError));
    assert.equal(pendingError.code, "KELD-IPC-022");
    const end = await withIoDeadline(ended, 10_000);
    assert.ok(isCallError(end));
    assert.ok(isCallError(terminal));
    assert.equal(terminal.message, end.message);
    assert.equal(terminal.code, diagnostic ? "KELD-IPC-003" : "KELD-IPC-005");
    if (mode === "main-first")
      assert.equal(
        terminal.message,
        "KELD-IPC-005: framework state mutation failed",
      );
    if (diagnostic) {
      assert.equal(terminal.message.length, 4096);
      if (mode === "max") assert.equal(terminal.message, diagnostic);
      else
        assert.ok(
          terminal.message.endsWith("\n[terminal diagnostic truncated]"),
        );
    }
  } else if (mode === "partial-binding") {
    let applied = 0;
    let callbacks = 0;
    let poisoned = false;
    link.setStateApplier(LIFECYCLE_CHANNEL, () => {
      applied++;
    });
    link.onEvent(LIFECYCLE_CHANNEL, () => {
      if (!poisoned) callbacks++;
    });
    const earlier = link.call(ECHO_CHANNEL, encoder.encode("earlier"), 10_000);
    const reply = link.callBlocking(
      ECHO_CHANNEL,
      encoder.encode("park"),
      10_000,
    );
    assert.equal(new TextDecoder().decode(reply), "parked-answer");
    assert.equal(applied, 1);
    assert.equal(callbacks, 0);
    terminal = caught(() =>
      link.runStateMutation(() => {
        try {
          mutate();
        } catch (error) {
          poisoned = true;
          throw error;
        }
      }),
    );
    assert.equal(
      new TextDecoder().decode(await withIoDeadline(earlier, 10_000)),
      "earlier-answer",
    );
    const end = await withIoDeadline(ended, 10_000);
    assert.ok(isCallError(terminal));
    assert.equal(terminal.message, end.message);
    assert.equal(callbacks, 0);
    assert.equal(
      Atomics.load(control, WORKER_LINK_CONTROL.R_BYTES),
      Atomics.load(control, WORKER_LINK_CONTROL.W_BYTES),
    );
    assert.equal(
      Atomics.load(control, WORKER_LINK_CONTROL.R_RECS),
      Atomics.load(control, WORKER_LINK_CONTROL.W_RECS),
    );
  } else if (mode === "success") {
    link.runStateMutation(() => {
      mutations++;
      const reentry = caught(() =>
        link.callBlocking(ECHO_CHANNEL, encoder.encode("forbidden"), 1_000),
      );
      assert.ok(isCallError(reentry));
      assert.equal(reentry.code, "KELD-IPC-005");
    });
    assert.equal(mutations, 1);
    const result = await link.call(
      ECHO_CHANNEL,
      encoder.encode("healthy"),
      10_000,
    );
    assert.equal(new TextDecoder().decode(result), "healthy-answer");
  } else {
    terminal = caught(() => link.runStateMutation(mutate));
    assert.ok(isCallError(terminal));
    assert.equal(terminal.code, "KELD-IPC-005");
    assert.equal(
      terminal.message,
      "KELD-IPC-005: framework state mutation failed",
    );
    assert.equal(mutations, 1);
    const end = await withIoDeadline(ended, 10_000);
    assert.equal(terminal.message, end.message);
  }
  console.log(JSON.stringify({ mode, passed: true }));
} finally {
  releaseBarrier();
  link.close();
}
