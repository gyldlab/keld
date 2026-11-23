/** GH553 source conformance over the real API Ready path and a controlled Host link. */
import assert from "node:assert/strict";
import * as host from "@keld/kipc";
import { decodeRuntimeProcessInit } from "@keld/kipc/runtime-process-facts";

const mode = process.argv[2];
const clockControlled =
  mode === "subscription-near-deadline" || mode === "subscription-expired";
let now = 1_000;
if (clockControlled) performance.now = () => now;
let applyDesktop: ((payload: Uint8Array) => void) | undefined;
let rawReady: ((payload: Uint8Array) => void) | undefined;
let calls = 0;
let closes = 0;
const original =
  host.windowsOriginalDevelopmentSelected && host.hostLaunchFacts?.schema === 8;
const worker = {
  stateFactCapacity: 16,
  setStateApplier(channel: number, callback: (payload: Uint8Array) => void) {
    if (channel === host.WINDOW_CHANNEL) applyDesktop = callback;
  },
  onEvent(channel: number, callback: (payload: Uint8Array) => void) {
    if (channel === host.LIFECYCLE_CHANNEL) rawReady = callback;
  },
  onEventAfterRingRelease() {
    return () => {};
  },
  setCallHandler() {},
  onEnd() {},
  async call(
    channel: number,
    payload: Uint8Array,
    deadline: number,
    beforeReply?: () => void,
  ) {
    calls += 1;
    assert.equal(channel, host.LIFECYCLE_CHANNEL);
    if (original && calls === 1)
      assert.equal(deadline, host.APP_LINK_IO_DEADLINE_MS);
    else if (clockControlled) assert.equal(deadline, calls === 3 ? 1 : 30_000);
    else assert.ok(deadline > 0 && deadline <= 30_000);
    if (original && calls === 1) {
      assert.equal(
        typeof decodeRuntimeProcessInit(payload).versions.bun,
        "string",
      );
      return Uint8Array.of(3);
    }
    if (original && calls === 3) {
      assert.notEqual(
        mode,
        "subscription-expired",
        "expired Window budget must not start compat",
      );
      assert.deepEqual([...payload], [1, host.COMPAT_CONTROL_CHANNEL]);
      if (clockControlled)
        throw host.linkError(
          "KELD-IPC-006",
          "controlled remaining budget expired",
        );
      return Uint8Array.of(1);
    }
    assert.equal(calls, original ? 2 : 1);
    assert.deepEqual([...payload], [1, host.WINDOW_CHANNEL]);
    applyDesktop!(
      Uint8Array.from(
        Buffer.from(
          "07ac02011101110000a00b84070030a00bec06000000000000004000",
          "hex",
        ),
      ),
    );
    beforeReply?.();
    rawReady!(Uint8Array.of(0));
    if (clockControlled)
      now += mode === "subscription-expired" ? 30_000 : 29_999;
    return Uint8Array.of(1);
  },
  close() {
    closes += 1;
  },
};
host.WorkerLink.open = async () => worker as unknown as host.WorkerLink;
if (mode === "late-import") {
  // Keep Session itself late while preloading the genuine private dispatcher.
  const { app, installOriginalCompatDispatcher, preloadRuntimeProcessFacts } =
    await import("@keld/api/internal/app");
  const { captureOriginalContents } = await import("./browser-window.ts");
  const { consumeOriginalRendererMessage } = await import("./ipc-main.ts");
  installOriginalCompatDispatcher(
    captureOriginalContents,
    consumeOriginalRendererMessage,
  );
  await preloadRuntimeProcessFacts(process.versions);
  await app.whenReady();
  assert.equal(app.isReady(), true);
  const warn = console.warn;
  const ownKeys = Reflect.ownKeys;
  const descriptor = Object.getOwnPropertyDescriptor;
  const hasOwn = Object.hasOwn;
  const isArray = Array.isArray;
  let traps = 0;
  const poison = () => {
    traps += 1;
    throw new Error("late Session reached application hook");
  };
  const poisonedWarn = Object.assign(poison, { bind: poison });
  let invoked = 0;
  try {
    console.warn = poisonedWarn;
    Reflect.ownKeys = poison;
    Object.getOwnPropertyDescriptor = poison;
    Object.hasOwn = poison;
    Array.isArray = (value: unknown): value is unknown[] => poison();
    const { session } = await import("./session.ts");
    session.defaultSession.webRequest.onBeforeRequest(
      { urls: ["file://*"] },
      () => {
        invoked += 1;
      },
    );
  } finally {
    console.warn = warn;
    Reflect.ownKeys = ownKeys;
    Object.getOwnPropertyDescriptor = descriptor;
    Object.hasOwn = hasOwn;
    Array.isArray = isArray;
  }
  assert.equal(traps, 0);
  assert.equal(invoked, 0);
  assert.equal(calls, 3);
  process.exit(0);
}

const { app, session, default: alias } = await import("./index.ts");
if (clockControlled) {
  const { bootHostSelectedEntry } = await import("@keld/api/internal/app");
  let entered = false;
  await assert.rejects(
    bootHostSelectedEntry(async () => {
      entered = true;
    }),
    (error) => host.isCallError(error) && error.code === "KELD-IPC-006",
  );
  assert.equal(calls, mode === "subscription-expired" ? 2 : 3);
  assert.equal(closes, 1);
  assert.equal(entered, false);
  assert.equal(app.isReady(), false);
  process.exit(0);
}
const { UnsupportedMemberError } = await import("./unsupported.ts");
const refused =
  (kind: "property" | "method", member: string) => (error: unknown) => {
    assert.ok(host.isCallError(error));
    assert.equal(error.code, "KELD-COMPAT-013");
    assert.equal(error.name, "UnsupportedMemberError");
    assert.ok(error instanceof UnsupportedMemberError);
    assert.ok("member" in error && "ticket" in error && "kind" in error);
    assert.equal(error.member, member);
    assert.equal(error.ticket, "GH-553");
    assert.equal(error.kind, kind);
    return true;
  };
const propertyRefused = refused("property", "session.defaultSession");
const methodRefused = (method: string) =>
  refused("method", `session.defaultSession.webRequest.${method}`);
assert.equal(session, alias.session);
assert.throws(() => session.defaultSession, propertyRefused);
if (original) {
  const { preloadRuntimeProcessFacts } = await import("@keld/api/internal/app");
  await preloadRuntimeProcessFacts(process.versions);
}
await app.whenReady();
assert.equal(app.isReady(), true);

let invoked = 0;
const listener = () => {
  invoked += 1;
};
if (mode === "wrong-profile") {
  assert.throws(() => session.defaultSession, propertyRefused);
} else {
  const selected = session.defaultSession;
  assert.equal(session.defaultSession, selected);
  assert.ok(Object.isFrozen(selected.webRequest));
  const requests = selected.webRequest;
  if (mode === "missing-policy") {
    assert.throws(
      () => requests.onHeadersReceived(listener),
      methodRefused("onHeadersReceived"),
    );
    assert.throws(
      () => requests.onBeforeRequest({ urls: ["file://*"] }, listener),
      methodRefused("onBeforeRequest"),
    );
  } else if (mode === "invalidated") {
    applyDesktop!(Uint8Array.of(7, 0xad, 2, 0));
    assert.throws(
      () => requests.onHeadersReceived(listener),
      (error) => host.isCallError(error) && error.code === "KELD-CORE-049",
    );
  } else {
    assert.equal(requests.onHeadersReceived(listener), undefined);
    assert.equal(
      requests.onBeforeRequest({ urls: ["file://*"] }, listener),
      undefined,
    );
    assert.equal(requests.onBeforeRequest(null), undefined);
    let reads = 0;
    const getter = {
      get urls() {
        reads += 1;
        return [];
      },
    };
    const proxy = new Proxy(
      {},
      {
        ownKeys() {
          reads += 1;
          return [];
        },
      },
    );
    const sparse = new Array<string>(1);
    for (const input of [
      getter,
      proxy,
      { urls: sparse },
      { urls: ["file://*"], types: [] },
    ])
      assert.throws(
        () =>
          Reflect.apply(requests.onBeforeRequest, requests, [input, listener]),
        methodRefused("onBeforeRequest"),
      );
    for (const method of [
      "onBeforeSendHeaders",
      "onSendHeaders",
      "onResponseStarted",
      "onBeforeRedirect",
      "onCompleted",
      "onErrorOccurred",
    ] as const)
      assert.throws(() => requests[method](), methodRefused(method));
    assert.equal(
      reads,
      0,
      "malformed registration must not evaluate getters or Proxy traps",
    );
  }
}
assert.equal(invoked, 0);
assert.equal(
  calls,
  original ? 3 : 1,
  "registrations issue zero IPC after the exact startup sequence",
);
