import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import * as current from "./preload-runtime";
import {
  decodeEndpointArguments,
  encodeEndpointArguments,
} from "@keld/kipc/endpoint-value-codec";
import type { PreloadFacts } from "./types/preload-runtime.ts";

// Pure runtime/copy observations. This fake native port cannot prove WK realm,
// Host identity, grants, credits, physical retirement or product acceptance.
const source = JSON.parse(
  readFileSync(
    resolve(
      import.meta.dir,
      "../../../../crates/keld-wv/tests/fixtures/drawio-original-preload.json",
    ),
    "utf8",
  ),
) as string;
// Built, not written as a literal: an all-zero 32-byte hex string next to a
// `token` name is indistinguishable from a credential to secret scanners.
const token = "0".repeat(32);
const facts: PreloadFacts = {
  argv: ["--initial-adaptive-colors=auto"],
  versions: { keld: "canonical-test-facts", bun: "1.4.4" },
};
type Message = Record<string, unknown>;
/** Node's decoder is the independent oracle for the runtime's own base64. */
const wireBytes = (payload: unknown) =>
  new Uint8Array(Buffer.from(payload as string, "base64"));
/** The page's error callbacks run in a task of their own. */
const nextTask = () => new Promise((done) => setTimeout(done, 0));
/** The runtime as macOS 14 loads it: WebKit has no base64 functions for bytes there. */
async function withoutNativeBase64(): Promise<typeof current> {
  const natives: [object, string][] = [
    [Uint8Array.prototype, "toBase64"],
    [Uint8Array, "fromBase64"],
  ];
  const found = natives.map(([owner, name]) =>
    Object.getOwnPropertyDescriptor(owner, name)!,
  );
  for (const [owner, name] of natives) Reflect.deleteProperty(owner, name);
  try {
    const path = "./preload-runtime.ts?without-native-base64";
    return (await import(path)) as typeof current;
  } finally {
    natives.forEach(([owner, name], i) =>
      Object.defineProperty(owner, name, found[i]!),
    );
  }
}
/** Load the fallback used by WebKit before String#isWellFormed. */
async function withoutNativeWellFormed(): Promise<typeof current> {
  const native = Object.getOwnPropertyDescriptor(
    String.prototype,
    "isWellFormed",
  )!;
  Reflect.deleteProperty(String.prototype, "isWellFormed");
  try {
    const path = "./preload-runtime.ts?without-native-well-formed";
    return (await import(path)) as typeof current;
  } finally {
    Object.defineProperty(String.prototype, "isWellFormed", native);
  }
}
function fixture(
  seed?: string,
  bound = true,
  routeReady = true,
  beforePreload?: (load: (name: string) => unknown) => void,
  { installApp, installPage } = current,
) {
  const dom = new EventTarget();
  const appMessages: Message[] = [];
  const pageMessages: Message[] = [];
  const stored = new Map<string, string>();
  if (seed !== undefined) stored.set(".configuration", seed);
  const port = (receive: (value: Message) => void) => ({
    postMessage: (text: string) => receive(JSON.parse(text) as Message),
  });
  const common = {
    document: dom,
    addEventListener: dom.addEventListener.bind(dom),
    removeEventListener: dom.removeEventListener.bind(dom),
    dispatchEvent: dom.dispatchEvent.bind(dom),
  };
  const page = { ...common } as unknown as Window & Record<string, unknown>;
  const app = {
    ...common,
    localStorage: {
      getItem: (key: string) => stored.get(key) ?? null,
      setItem: (key: string, value: string) => {
        stored.set(key, value);
      },
    },
    webkit: {
      messageHandlers: {
        __keld_app_world: port((value) => {
          appMessages.push(value);
          if (value.kind === "call") pageMessages.push(value);
        }),
      },
    },
  } as unknown as Window & Record<string, unknown>;
  const originalWindow = globalThis.window;
  Object.defineProperty(globalThis, "window", {
    value: page,
    configurable: true,
    writable: true,
  });
  installPage(facts);
  Object.defineProperty(globalThis, "window", {
    value: app,
    configurable: true,
    writable: true,
  });
  const original = new Function(
    "require",
    "process",
    "exports",
    "module",
    "Buffer",
    "global",
    "setImmediate",
    "clearImmediate",
    source,
  ) as Parameters<typeof installApp>[1];
  Object.defineProperty(app, "__keldHostDocumentCredential", {
    value: token,
    writable: false,
    configurable: false,
  });
  installApp(facts, (load, ...rest) => {
    beforePreload?.(load);
    original(load, ...rest);
  });
  if (bound) {
    (app.__keldAppNativeBind as (v: unknown) => void)({
      document: token,
      ready: routeReady,
    });
    (app.__keldAppNativeRegistered as (document: string) => void)(token);
  }
  const call = (name: string, ...args: unknown[]) => {
    (page.electron as Record<string, (...values: unknown[]) => void>)[name]!(
      ...args,
    );
    const value = pageMessages.at(-1)!;
    (app.__keldAppNativeCall as (v: unknown) => void)(value);
    return value;
  };
  const sends = () => appMessages.filter((value) => value.kind === "send");
  const event = (topic: string, args: unknown[], delivery = 1) => {
    (app.__keldAppNativeEvent as (v: unknown) => void)({
      document: token,
      delivery,
      channel: topic,
      payload: Buffer.from(encodeEndpointArguments(args)).toString("base64"),
    });
    return appMessages.at(-1)!;
  };
  const restore = () =>
    Object.defineProperty(globalThis, "window", {
      value: originalWindow,
      configurable: true,
      writable: true,
    });
  return {
    page,
    app,
    stored,
    appMessages,
    pageMessages,
    call,
    sends,
    event,
    restore,
  };
}

describe("original preload runtime only", () => {
  test("unavailable current event is explicitly refused and only current readiness permits listener entry", () => {
    const f = fixture();
    try {
      let entered = 0;
      f.call("registerMsgListener", "local", () => {
        entered++;
      });
      (f.app.__keldAppRouteState as (document: string, ready: boolean) => void)(
        token,
        false,
      );
      const unavailable = f.event("local", ["blocked"]);
      expect(unavailable.kind).toBe("consumed");
      expect(unavailable.disposition).toEqual({
        status: "refused",
        code: "KELD-COMPAT-103",
        message: "current renderer route is unavailable",
      });
      expect(entered).toBe(0);
      (f.app.__keldAppRouteState as (document: string, ready: boolean) => void)(
        "ffffffffffffffffffffffffffffffff",
        true,
      );
      expect(
        (f.event("local", ["stale"], 2).disposition as { status: string })
          .status,
      ).toBe("refused");
      expect(entered).toBe(0);
      (f.app.__keldAppRouteState as (document: string, ready: boolean) => void)(
        token,
        true,
      );
      expect(f.event("local", ["allowed"], 3).disposition).toEqual({
        status: "consumed",
      });
      expect(entered).toBe(1);
      (f.app.__keldAppRouteState as (document: string, ready: boolean) => void)(
        token,
        false,
      );
      expect(
        (f.event("local", ["retired"], 4).disposition as { status: string })
          .status,
      ).toBe("refused");
      expect(entered).toBe(1);
    } finally {
      f.restore();
    }
  });
  test("app install without an isolated native port refuses before original entry", () => {
    const previous = globalThis.window;
    let entered = false;
    Object.defineProperty(globalThis, "window", {
      value: { document: new EventTarget() },
      configurable: true,
      writable: true,
    });
    try {
      expect(() =>
        current.installApp(facts, () => {
          entered = true;
        }),
      ).toThrow("KELD-COMPAT-103: isolated native app port is unavailable");
      expect(entered).toBe(false);
    } finally {
      Object.defineProperty(globalThis, "window", {
        value: previous,
        configurable: true,
        writable: true,
      });
    }
  });
  test("original body seeds preference, registers real functions and mutates only copied request", () => {
    const f = fixture();
    try {
      expect(
        JSON.parse(f.stored.get(".configuration")!).defaultAdaptiveColors,
      ).toBe("auto");
      expect(f.appMessages.some((value) => value.kind === "registered")).toBe(
        true,
      );
      expect(Object.keys(f.page.electron as object)).toEqual([
        "request",
        "registerMsgListener",
        "sendMessage",
        "listenOnce",
      ]);
      expect(Object.isFrozen(f.page.process)).toBe(true);
      const values: unknown[] = [];
      const msg = { action: "isFullscreen" };
      f.call(
        "request",
        msg,
        (value: unknown) => values.push(value),
        () => {},
      );
      expect(Object.hasOwn(msg, "reqId")).toBe(false);
      const first = decodeEndpointArguments(
        wireBytes(f.sends()[0]!.payload),
      )[0] as { reqId: number };
      expect(first.reqId).toBe(1);
      f.event("mainResp", [{ reqId: first.reqId, data: false }]);
      expect(values).toEqual([false]);
      f.call(
        "request",
        msg,
        (value: unknown) => values.push(value),
        () => {},
      );
      const second = decodeEndpointArguments(
        wireBytes(f.sends()[1]!.payload),
      )[0] as { reqId: number };
      expect(second.reqId).toBe(2);
      expect(second.reqId).not.toBe(first.reqId);
    } finally {
      f.restore();
    }
  });
  test("original nested watch callback survives acknowledgement and two event values", () => {
    const f = fixture();
    try {
      const changes: unknown[][] = [];
      const listener = (...args: unknown[]) => changes.push(args);
      const original = {
        action: "watchFile",
        path: "/test/owned.xml",
        listener,
      };
      f.call(
        "request",
        original,
        () => {},
        () => {},
      );
      expect(original.listener).toBe(listener);
      const sent = decodeEndpointArguments(
        wireBytes(f.sends()[0]!.payload),
      )[0] as { reqId: number; listener?: unknown };
      expect(Object.hasOwn(sent, "listener")).toBe(false);
      f.event("mainResp", [{ reqId: sent.reqId, data: true }]);
      f.event(
        "fileChanged",
        [{ path: original.path, curr: { size: 1 }, prev: { size: 0 } }],
        2,
      );
      f.event(
        "fileChanged",
        [{ path: original.path, curr: { size: 2 }, prev: { size: 1 } }],
        3,
      );
      expect(changes).toEqual([
        [{ size: 1 }, { size: 0 }],
        [{ size: 2 }, { size: 1 }],
      ]);
    } finally {
      f.restore();
    }
  });
  test("refused empty-path watches retain no document capacity", () => {
    const f = fixture();
    try {
      const watch = (path: string) =>
        f.call(
          "request",
          { action: "watchFile", path, listener: () => {} },
          () => {},
          () => {},
        );
      for (let i = 0; i < 100; i++) watch("");
      expect(f.sends()).toHaveLength(0);
      watch("/test/after.xml");
      expect(f.sends()).toHaveLength(1);
    } finally {
      f.restore();
    }
  });
  test("an acknowledged unwatch releases its watch owner but a failed unwatch preserves it", () => {
    const f = fixture();
    try {
      const path = "/test/watch-lifecycle.xml";
      const released: number[] = [];
      f.page.document.addEventListener(
        "__keld_page_refusal_data_v1",
        (event) => {
          released.push((event as CustomEvent<number>).detail);
        },
      );
      let events = 0;
      function request(action: string, listener?: () => void) {
        const call = f.call(
          "request",
          { action, path, listener },
          () => {},
          () => {},
        );
        const { reqId } = decodeEndpointArguments(
          wireBytes(f.sends().at(-1)!.payload),
        )[0] as { reqId: number };
        return { call: call.call as number, reqId };
      }
      const watch = request("watchFile", () => events++);
      f.event("mainResp", [{ reqId: watch.reqId, data: true }]);
      const denied = request("unwatchFile");
      f.event("mainResp", [{ reqId: denied.reqId, error: "not stopped" }], 2);
      expect(released).not.toContain(watch.call);
      f.event("fileChanged", [{ path, curr: 1, prev: 0 }], 3);
      expect(events).toBe(1);
      const stopped = request("unwatchFile");
      f.event("mainResp", [{ reqId: stopped.reqId, data: true }], 4);
      expect(released.filter((call) => call === watch.call)).toHaveLength(1);
    } finally {
      f.restore();
    }
  });

  test("throwing callbacks release refused requests without retiring the acknowledged watcher", () => {
    const f = fixture();
    try {
      const path = "/test/watch-callback-failure.xml";
      const released: number[] = [];
      let events = 0;
      let refusedEvents = 0;
      f.page.document.addEventListener(
        "__keld_page_refusal_data_v1",
        (event) => {
          released.push((event as CustomEvent<number>).detail);
        },
      );
      function request(
        action: string,
        success: () => void,
        failure: () => void,
        listener = () => {
          events++;
        },
      ) {
        const call = f.call(
          "request",
          action === "watchFile"
            ? { action, path, listener }
            : { action, path },
          success,
          failure,
        );
        const { reqId } = decodeEndpointArguments(
          wireBytes(f.sends().at(-1)!.payload),
        )[0] as { reqId: number };
        return { call: call.call as number, reqId };
      }
      const throwing = () => {
        throw new Error("page callback failure");
      };
      const noop = () => {};
      const watch = request("watchFile", noop, noop);
      f.event("mainResp", [{ reqId: watch.reqId, data: true }]);
      const failedStop = request("unwatchFile", noop, throwing);
      expect(
        f.event(
          "mainResp",
          [{ reqId: failedStop.reqId, error: "not stopped" }],
          2,
        ).disposition,
      ).toMatchObject({ status: "refused", message: "original handler threw" });
      expect(released).toEqual([failedStop.call]);
      const denied = request(
        "watchFile",
        noop,
        throwing,
        () => refusedEvents++,
      );
      expect(
        f.event("mainResp", [{ reqId: denied.reqId, error: "not replaced" }], 3)
          .disposition,
      ).toMatchObject({ status: "refused", message: "original handler threw" });
      expect(released).toEqual([failedStop.call, denied.call]);
      expect(
        f.event("fileChanged", [{ path, curr: 1, prev: 0 }], 4).disposition,
      ).toEqual({ status: "consumed" });
      expect(events).toBe(1);
      expect(refusedEvents).toBe(0);
      const stopped = request("unwatchFile", throwing, noop);
      expect(
        f.event("mainResp", [{ reqId: stopped.reqId, data: true }], 5)
          .disposition,
      ).toMatchObject({ status: "refused", message: "original handler threw" });
      expect(released).toEqual([
        failedStop.call,
        denied.call,
        watch.call,
        stopped.call,
      ]);
    } finally {
      f.restore();
    }
  });

  test("an acknowledged stop does not retire a newer watch on the same path", () => {
    const f = fixture();
    try {
      const path = "/test/watch-renewed.xml";
      const released: number[] = [];
      f.page.document.addEventListener(
        "__keld_page_refusal_data_v1",
        (event) => {
          released.push((event as CustomEvent<number>).detail);
        },
      );
      function request(action: string) {
        const call = f.call(
          "request",
          action === "watchFile"
            ? { action, path, listener: () => {} }
            : { action, path },
          () => {},
          () => {},
        );
        const { reqId } = decodeEndpointArguments(
          wireBytes(f.sends().at(-1)!.payload),
        )[0] as { reqId: number };
        return { call: call.call as number, reqId };
      }
      const pending = request("watchFile");
      const stopped = request("unwatchFile");
      const newer = request("watchFile");
      f.event("mainResp", [{ reqId: newer.reqId, data: true }]);
      f.event("mainResp", [{ reqId: stopped.reqId, data: true }], 2);
      expect(released).not.toContain(pending.call);
      expect(released).not.toContain(newer.call);
      f.event("mainResp", [{ reqId: pending.reqId, data: true }], 3);
      expect(released.filter((call) => call === pending.call)).toHaveLength(1);
      expect(
        f.event("fileChanged", [{ path, curr: 1, prev: 0 }], 4).disposition,
      ).toEqual({
        status: "consumed",
      });
    } finally {
      f.restore();
    }
  });
  test("replacing completed same-path watches retires prior callbacks without losing other paths", () => {
    const f = fixture();
    try {
      const path = "/test/owned.xml";
      const other = "/test/other.xml";
      let oldEvents = 0;
      let latestEvents = 0;
      let otherEvents = 0;
      const acknowledge = (delivery: number) => {
        const send = f.sends().at(-1)!;
        const request = decodeEndpointArguments(wireBytes(send.payload))[0] as {
          reqId: number;
        };
        f.event("mainResp", [{ reqId: request.reqId, data: true }], delivery);
      };
      f.call(
        "request",
        { action: "watchFile", path: other, listener: () => otherEvents++ },
        () => {},
        () => {},
      );
      acknowledge(1);
      for (let i = 0; i < 85; i++) {
        const before = f.sends().length;
        f.call(
          "request",
          {
            action: "watchFile",
            path,
            listener: i === 84 ? () => latestEvents++ : () => oldEvents++,
          },
          () => {},
          () => {},
        );
        expect(f.sends()).toHaveLength(before + 1);
        acknowledge(i + 2);
      }
      f.event(
        "fileChanged",
        [{ path, curr: { size: 1 }, prev: { size: 0 } }],
        100,
      );
      f.event(
        "fileChanged",
        [{ path: other, curr: { size: 2 }, prev: { size: 1 } }],
        101,
      );
      expect(oldEvents).toBe(0);
      expect(latestEvents).toBe(1);
      expect(otherEvents).toBe(1);
      const before = f.sends().length;
      f.call(
        "request",
        { action: "isFullscreen" },
        () => {},
        () => {},
      );
      expect(f.sends()).toHaveLength(before + 1);
    } finally {
      f.restore();
    }
  });
  test("a replaced watch retains its response callbacks until the older response completes", () => {
    const f = fixture();
    try {
      const path = "/test/pending.xml";
      let oldResponse = 0;
      let oldEvents = 0;
      let latestEvents = 0;
      f.call(
        "request",
        { action: "watchFile", path, listener: () => oldEvents++ },
        () => oldResponse++,
        () => {},
      );
      const first = decodeEndpointArguments(
        wireBytes(f.sends().at(-1)!.payload),
      )[0] as { reqId: number };
      f.call(
        "request",
        { action: "watchFile", path, listener: () => latestEvents++ },
        () => {},
        () => {},
      );
      const second = decodeEndpointArguments(
        wireBytes(f.sends().at(-1)!.payload),
      )[0] as { reqId: number };
      f.event("mainResp", [{ reqId: second.reqId, data: true }], 1);
      f.event("mainResp", [{ reqId: first.reqId, data: true }], 2);
      expect(oldResponse).toBe(1);
      f.event(
        "fileChanged",
        [{ path, curr: { size: 3 }, prev: { size: 2 } }],
        3,
      );
      expect(oldEvents).toBe(0);
      expect(latestEvents).toBe(1);
    } finally {
      f.restore();
    }
  });
  test("denied watches release callbacks and leave later requests usable", () => {
    const f = fixture();
    try {
      for (let i = 0; i < 70; i++) {
        const path = `/test/denied-${i}.xml`;
        const before = f.sends().length;
        f.call(
          "request",
          { action: "watchFile", path, listener: () => {} },
          () => {},
          () => {},
        );
        expect(f.sends()).toHaveLength(before + 1);
        const sent = decodeEndpointArguments(
          wireBytes(f.sends().at(-1)!.payload),
        )[0] as { reqId: number };
        expect(
          f.event("mainResp", [{ reqId: sent.reqId, error: "denied" }], i + 1)
            .disposition,
        ).toEqual({ status: "consumed" });
        expect(
          (
            f.event("fileChanged", [{ path }], 100 + i).disposition as {
              status: string;
            }
          ).status,
        ).toBe("refused");
      }
      const observed: unknown[] = [];
      f.call(
        "request",
        { action: "isFullscreen" },
        (value: unknown) => observed.push(value),
        () => {},
      );
      const sent = decodeEndpointArguments(
        wireBytes(f.sends().at(-1)!.payload),
      )[0] as { reqId: number };
      f.event("mainResp", [{ reqId: sent.reqId, data: false }], 200);
      expect(observed).toEqual([false]);
      expect(f.sends()).toHaveLength(71);
    } finally {
      f.restore();
    }
  });
  test("denied same-path replacement retains the acknowledged callback owner", () => {
    const f = fixture();
    try {
      const path = "/test/keep-existing.xml";
      const released: number[] = [];
      f.page.document.addEventListener(
        "__keld_page_refusal_data_v1",
        (event) => {
          released.push((event as CustomEvent<number>).detail);
        },
      );
      let earlierEvents = 0;
      let deniedEvents = 0;
      const earlier = f.call(
        "request",
        { action: "watchFile", path, listener: () => earlierEvents++ },
        () => {},
        () => {},
      );
      const first = decodeEndpointArguments(
        wireBytes(f.sends().at(-1)!.payload),
      )[0] as { reqId: number };
      f.event("mainResp", [{ reqId: first.reqId, data: true }], 1);
      const denied = f.call(
        "request",
        { action: "watchFile", path, listener: () => deniedEvents++ },
        () => {},
        () => {},
      );
      const replacement = decodeEndpointArguments(
        wireBytes(f.sends().at(-1)!.payload),
      )[0] as { reqId: number };
      f.event("mainResp", [{ reqId: replacement.reqId, error: "denied" }], 2);
      expect(released).toContain(denied.call as number);
      expect(released).not.toContain(earlier.call as number);
      // An unacknowledged same-path replacement MUST NOT overwrite the
      // callback of the last acknowledged watch. Test delivery before another
      // successful registration can conceal the stale original map.
      expect(
        f.event(
          "fileChanged",
          [{ path, curr: { size: 1 }, prev: { size: 0 } }],
          3,
        ).disposition,
      ).toEqual({ status: "consumed" });
      expect(earlierEvents).toBe(1);
      expect(deniedEvents).toBe(0);
      let newestEvents = 0;
      f.call(
        "request",
        { action: "watchFile", path, listener: () => newestEvents++ },
        () => {},
        () => {},
      );
      const latest = decodeEndpointArguments(
        wireBytes(f.sends().at(-1)!.payload),
      )[0] as { reqId: number };
      f.event("mainResp", [{ reqId: latest.reqId, data: true }], 4);
      expect(
        f.event(
          "fileChanged",
          [{ path, curr: { size: 1 }, prev: { size: 0 } }],
          5,
        ).disposition,
      ).toEqual({ status: "consumed" });
      expect(newestEvents).toBe(1);
    } finally {
      f.restore();
    }
  });
  test("acknowledged watch replacement changes event owner despite a throwing response callback", () => {
    const f = fixture();
    try {
      const path = "/test/throwing-replacement.xml";
      let earlierEvents = 0;
      let replacementEvents = 0;
      f.call(
        "request",
        { action: "watchFile", path, listener: () => earlierEvents++ },
        () => {},
        () => {},
      );
      const first = decodeEndpointArguments(
        wireBytes(f.sends().at(-1)!.payload),
      )[0] as { reqId: number };
      expect(
        f.event("mainResp", [{ reqId: first.reqId, data: true }], 1)
          .disposition,
      ).toEqual({ status: "consumed" });
      f.call(
        "request",
        { action: "watchFile", path, listener: () => replacementEvents++ },
        () => {
          throw new Error("controlled original response callback failure");
        },
        () => {},
      );
      const second = decodeEndpointArguments(
        wireBytes(f.sends().at(-1)!.payload),
      )[0] as { reqId: number };
      expect(
        f.event("mainResp", [{ reqId: second.reqId, data: true }], 2)
          .disposition,
      ).toMatchObject({ status: "refused", code: "KELD-COMPAT-103" });
      // The Host's successful registration is committed even when the page's
      // response callback throws. The prior acknowledged callback is retired.
      expect(
        f.event(
          "fileChanged",
          [{ path, curr: { size: 2 }, prev: { size: 1 } }],
          3,
        ).disposition,
      ).toEqual({ status: "consumed" });
      expect(earlierEvents).toBe(0);
      expect(replacementEvents).toBe(1);
    } finally {
      f.restore();
    }
  });
  test("page-facing methods refuse Date and Map brands without erasing values", () => {
    const f = fixture();
    try {
      const page = f.page.electron as Record<
        string,
        (...args: unknown[]) => void
      >;
      const map = new Map([["preserved", 3]]);
      const erasedMap = new Map([["preserved", 4]]);
      Object.setPrototypeOf(erasedMap, Object.prototype);
      for (const method of [
        "request",
        "registerMsgListener",
        "sendMessage",
        "listenOnce",
      ]) {
        for (const input of [new Date(0), map, erasedMap]) {
          const before = f.pageMessages.length;
          expect(() => page[method]!(input)).toThrow("KELD-COMPAT-103");
          expect(f.pageMessages).toHaveLength(before);
        }
      }
      const guarded = Object.create(null) as object;
      let getterCalls = 0;
      Object.defineProperty(guarded, Symbol.toStringTag, {
        get() {
          getterCalls++;
          throw new Error("hostile tag getter");
        },
      });
      expect(() => page.request!(guarded)).toThrow("KELD-COMPAT-103");
      expect(getterCalls).toBe(0);
      page.sendMessage!({ plain: [1, null, { ok: true }] });
      expect(f.pageMessages.at(-1)?.args).toEqual([
        {
          k: "object",
          entries: [
            [
              "plain",
              {
                k: "array",
                values: [1, null, { k: "object", entries: [["ok", true]] }],
              },
            ],
          ],
        },
      ]);
    } finally {
      f.restore();
    }
  });
  test.each([true, false])(
    "page crossing preserves Unicode validation (native=%s)",
    async (native) => {
      const runtime = native ? current : await withoutNativeWellFormed();
      const f = fixture(undefined, true, true, undefined, runtime);
      try {
        const page = f.page.electron as {
          sendMessage: (...args: unknown[]) => void;
          registerMsgListener: (topic: string, callback: () => void) => void;
        };
        const topic = "\uFEFF\uD83D\uDE00";
        const heard: unknown[] = [];
        expect(() =>
          f.call("registerMsgListener", topic, (value: unknown) => {
            heard.push(value);
          }),
        ).not.toThrow();
        expect(f.event(topic, [topic]).disposition).toEqual({
          status: "consumed",
        });
        expect(heard).toEqual([topic]);
        const before = f.pageMessages.length;
        for (const input of ["a\uD800", "\uDC00b", { "\uD800": 1 }])
          expect(() => page.sendMessage(input)).toThrow(
            "local crossing contains invalid Unicode scalar data",
          );
        expect(() => page.registerMsgListener("a\uD800", () => {})).toThrow(
          "local crossing contains invalid Unicode scalar data",
        );
        expect(f.pageMessages).toHaveLength(before);
        page.sendMessage(topic);
        expect(f.pageMessages.at(-1)?.args).toEqual([topic]);
      } finally {
        f.restore();
      }
    },
  );
  test("page crossing shares one UTF-8 budget across keys and values", () => {
    const f = fixture();
    try {
      const page = f.page.electron as {
        sendMessage: (...args: unknown[]) => void;
      };
      const label = "é".repeat((8_388_608 - 65_536) / 2 - 1);
      page.sendMessage({ ab: label });
      expect(f.pageMessages).toHaveLength(1);
      expect(() => page.sendMessage(() => {}, { abc: label })).toThrow(
        "local crossing data exceeds 8323072 bytes",
      );
      expect(f.pageMessages).toHaveLength(1);
      page.sendMessage("subsequent request", () => {});
      expect(f.pageMessages).toHaveLength(2);
    } finally {
      f.restore();
    }
  });
  test.each([
    ["the current WebKit", () => current],
    ["macOS 14", withoutNativeBase64],
  ])(
    "a document larger than draw.io ships is whole on %s",
    async (_, load) => {
      const f = fixture(undefined, true, true, undefined, await load());
      try {
        // The largest bundled template is 3,436,350 bytes. Quotes, newlines and
        // multi-byte text exercise JSON escaping and every base64 remainder.
        const cell = '<mxCell value="é😀 &lt;b&gt;"\n\tstyle="a\\b"/>';
        const base = cell.repeat(90_000);
        for (const xml of [base, base + "x", base + "xy"]) {
          const opened: unknown[] = [];
          f.call(
            "request",
            { action: "saveFile", fileObject: { data: xml } },
            (value: unknown) => opened.push(value),
            () => {},
          );
          const sent = decodeEndpointArguments(
            wireBytes(f.sends().at(-1)!.payload),
          )[0] as { reqId: number; fileObject: { data: string } };
          expect(sent.fileObject.data === xml).toBe(true);
          expect(
            f.event("mainResp", [{ reqId: sent.reqId, data: xml }]).disposition,
          ).toEqual({ status: "consumed" });
          expect(opened.length === 1 && opened[0] === xml).toBe(true);
        }
      } finally {
        f.restore();
      }
    },
    30_000,
  );
  test("an oversize save fails through its own error callback and strands nothing", async () => {
    const f = fixture();
    try {
      const page = f.page.electron as {
        request: (...args: unknown[]) => void;
      };
      const large = { action: "saveFile", data: "x".repeat(8_323_073) };
      const failures: unknown[][] = [];
      page.request(
        large,
        () => failures.push(["answered"]),
        (...values: unknown[]) => failures.push(values),
      );
      expect(failures).toEqual([]);
      await nextTask();
      expect(failures).toHaveLength(1);
      expect(failures[0]![0]).toContain("exceeds 8323072 bytes");
      expect(failures[0]![1]).toBeInstanceOf(Error);
      // Without an error callback only the page's own call can say so.
      expect(() => page.request(large, () => {})).toThrow(
        "exceeds 8323072 bytes",
      );
      expect(f.pageMessages).toHaveLength(0);
      f.call(
        "request",
        { action: "saveFile", data: "x" },
        () => {},
        () => {},
      );
      expect(f.sends()).toHaveLength(1);
    } finally {
      f.restore();
    }
  });
  test("a request whose data throws anything still ends once in its error callback", async () => {
    const f = fixture();
    try {
      const { request } = f.page.electron as {
        request: (...args: unknown[]) => void;
      };
      const unreadable = Object.defineProperty({}, "message", {
        get() {
          throw new Error("message getter");
        },
      });
      for (const thrown of [null, undefined, "text", unreadable]) {
        const failures: unknown[][] = [];
        const data = new Proxy(
          {},
          {
            ownKeys() {
              throw thrown;
            },
          },
        );
        request(
          data,
          () => failures.push(["answered"]),
          (...values: unknown[]) => failures.push(values),
        );
        expect(failures).toEqual([]);
        await nextTask();
        expect(failures).toHaveLength(1);
        expect(failures[0]![0]).toContain("KELD-COMPAT-103");
        expect(failures[0]![1]).toBeInstanceOf(Error);
      }
      expect(f.pageMessages).toHaveLength(0);
      f.call(
        "request",
        { action: "saveFile", data: "x" },
        () => {},
        () => {},
      );
      expect(f.sends()).toHaveLength(1);
    } finally {
      f.restore();
    }
  });
  test("a request that can never be answered ends once in its error callback", async () => {
    const f = fixture();
    const previousError = console.error;
    console.error = () => {};
    try {
      const outcomes: unknown[] = [];
      const save = () =>
        f.call(
          "request",
          { action: "saveFile", data: "x" },
          () => outcomes.push("saved"),
          (text: string, error: unknown) => {
            expect(error).toBeInstanceOf(Error);
            outcomes.push(text);
          },
        );
      const setRoute = f.app.__keldAppRouteState as (
        document: string,
        ready: boolean,
      ) => void;
      const endedOnce = async () => {
        expect(outcomes).toEqual([]);
        await nextTask();
        expect(outcomes).toHaveLength(1);
        expect(outcomes.pop()).toContain("may or may not have run");
      };
      // The app process ends while the page waits for its answer, and then
      // refuses the next call until its replacement is ready.
      save();
      setRoute(token, false);
      await endedOnce();
      save();
      await endedOnce();
      setRoute(token, true);
      // The app has no listener for it, or the Host refuses it.
      for (const status of ["no-listener", "refused"]) {
        save();
        const message = f.sends().at(-1)!.message;
        for (const _ of [1, 2])
          (f.app.__keldAppNativeTerminal as (v: unknown) => void)({
            document: token,
            message,
            disposition: { status },
          });
        await endedOnce();
      }
      const refused = save();
      (f.app.__keldAppNativeRefusal as (d: string, c: unknown) => void)(
        token,
        refused.call,
      );
      await endedOnce();
      // An answered request never ends a second time.
      save();
      const [request] = decodeEndpointArguments(
        wireBytes(f.sends().at(-1)!.payload),
      ) as [{ reqId: number }];
      f.event("mainResp", [{ reqId: request.reqId, data: true }]);
      setRoute(token, false);
      await nextTask();
      expect(outcomes).toEqual(["saved"]);
    } finally {
      console.error = previousError;
      f.restore();
    }
  });
  test("text the native side could not hold is refused by name", async () => {
    const f = fixture();
    try {
      const page = f.page.electron as {
        request: (...args: unknown[]) => void;
      };
      const none = () => {};
      const save = async (data: unknown) => {
        const failures: unknown[] = [];
        page.request({ action: "saveFile", data }, none, (text: unknown) =>
          failures.push(text),
        );
        await nextTask();
        expect(failures).toHaveLength(1);
        return failures[0];
      };
      // Control characters grow sixfold when escaped, past the text limit.
      expect(await save("\u0001".repeat(3_000_000))).toContain(
        "with its escapes exceeds 17235968 bytes",
      );
      expect(await save({ ["k".repeat(65_536)]: 1 })).toContain(
        "key exceeds 65535 bytes",
      );
      expect(f.pageMessages).toHaveLength(0);
      // Two whole documents may wait for their answers; a third is refused,
      // and answering one makes room again.
      const answers: number[] = [];
      for (const id of [1, 2])
        f.call(
          "request",
          { action: "saveFile", data: "x".repeat(8_300_000) },
          () => answers.push(id),
          none,
        );
      expect(await save("x".repeat(8_300_000))).toContain(
        "together exceed 17235968 bytes",
      );
      const [first] = decodeEndpointArguments(
        wireBytes(f.sends()[0]!.payload),
      ) as [{ reqId: number }];
      f.event("mainResp", [{ reqId: first.reqId, data: true }]);
      expect(answers).toEqual([1]);
      f.call(
        "request",
        { action: "saveFile", data: "x".repeat(8_300_000) },
        none,
        none,
      );
      expect(f.sends()).toHaveLength(3);
    } finally {
      f.restore();
    }
  });
  test("page argument bound rejects before reserving a call slot", () => {
    const f = fixture();
    try {
      const page = f.page.electron as {
        sendMessage: (...args: unknown[]) => void;
      };
      const accepted = Array.from({ length: 16 }, (_, index) => index);
      expect(() => page.sendMessage(...accepted, () => {})).toThrow(
        "local crossing argument count exceeded",
      );
      expect(f.pageMessages).toHaveLength(0);
      page.sendMessage(...accepted);
      expect(f.pageMessages).toEqual([
        expect.objectContaining({ call: 1, args: accepted }),
      ]);
    } finally {
      f.restore();
    }
  });
  test("a page value has at most 256 keys and values", () => {
    const f = fixture();
    try {
      const page = f.page.electron as {
        sendMessage: (...args: unknown[]) => void;
      };
      // The object counts as one. Each entry counts as one key and one value.
      const withEntries = (count: number) =>
        Object.fromEntries(
          Array.from({ length: count }, (_, i) => [`k${i}`, i]),
        );
      expect(() => page.sendMessage(withEntries(128))).toThrow(
        "key bound exceeded",
      );
      expect(f.pageMessages).toHaveLength(0);
      page.sendMessage(withEntries(127));
      expect(f.pageMessages).toHaveLength(1);
    } finally {
      f.restore();
    }
  });
  test("local registration has no send dependency and once removes before reentry", () => {
    const f = fixture();
    try {
      const values: unknown[] = [];
      f.call("registerMsgListener", "local", (value: unknown) =>
        values.push(value),
      );
      f.call("listenOnce", "once", (value: unknown) => values.push(value));
      expect(f.sends()).toHaveLength(0);
      f.event("local", ["a"]);
      f.event("once", ["b"], 2);
      f.event("once", ["c"], 3);
      expect(values).toEqual(["a", "b"]);
      expect(f.appMessages.at(-1)!.disposition).toEqual({
        status: "no-listener",
      });
    } finally {
      f.restore();
    }
  });
  test("once removes its own registration, not a later on with the same callback", () => {
    type Registry = Record<"on" | "once" | "off", (...args: unknown[]) => void>;
    let ipc: Registry | undefined;
    const f = fixture(undefined, true, true, (load) => {
      ipc = (load("electron") as { ipcRenderer: Registry }).ipcRenderer;
    });
    try {
      let calls = 0;
      const refresh = () => calls++;
      ipc!.once("refresh", refresh);
      ipc!.on("refresh", refresh);
      const counts = [1, 2, 3, 4].map((delivery) => {
        expect(f.event("refresh", [], delivery).disposition).toEqual({
          status: "consumed",
        });
        return calls;
      });
      expect(counts).toEqual([2, 3, 4, 5]);

      // The public removal still takes the newest match, which is the once here.
      ipc!.once("refresh", refresh);
      ipc!.off("refresh", refresh);
      f.event("refresh", [], 5);
      f.event("refresh", [], 6);
      expect(calls).toBe(7);
    } finally {
      f.restore();
    }
  });
  test("listener aliases, removal and the event object follow Electron", () => {
    type Registry = Record<
      "on" | "addListener" | "removeListener" | "removeAllListeners",
      (...args: unknown[]) => unknown
    >;
    let ipc: Registry | undefined;
    const f = fixture(undefined, true, true, (load) => {
      ipc = (load("electron") as { ipcRenderer: Registry }).ipcRenderer;
    });
    try {
      const seen: string[] = [];
      const events: { sender: unknown; ports: unknown }[] = [];
      const first = (event: (typeof events)[number], value: string) => {
        events.push(event);
        seen.push(`first ${value}`);
      };
      const second = (_event: unknown, value: string) =>
        seen.push(`second ${value}`);
      const consumed = { disposition: { status: "consumed" } };
      const unheard = { disposition: { status: "no-listener" } };

      // Each method returns ipcRenderer, and the listeners run in order.
      expect(ipc!.addListener("news", first)).toBe(ipc);
      expect(ipc!.on("news", second)).toBe(ipc);
      expect(f.event("news", ["a"], 1)).toMatchObject(consumed);
      expect(seen).toEqual(["first a", "second a"]);
      expect(events[0]!.sender).toBe(ipc);
      expect(events[0]!.ports).toEqual([]);

      expect(ipc!.removeListener("news", first)).toBe(ipc);
      f.event("news", ["b"], 2);
      expect(seen.slice(2)).toEqual(["second b"]);

      // With a name, only the listeners of that name go.
      ipc!.on("other", second);
      expect(ipc!.removeAllListeners("news")).toBe(ipc);
      expect(f.event("news", ["c"], 3)).toMatchObject(unheard);
      expect(f.event("other", ["d"], 4)).toMatchObject(consumed);
      ipc!.removeAllListeners();
      expect(f.event("other", ["e"], 5)).toMatchObject(unheard);
      expect(seen.slice(3)).toEqual(["second d"]);
    } finally {
      f.restore();
    }
  });
  test("a throwing ordinary response callback settles wrapper custody without re-entry", () => {
    const f = fixture();
    try {
      let entered = 0;
      const released: number[] = [];
      f.page.document.addEventListener(
        "__keld_page_refusal_data_v1",
        (event) => {
          released.push((event as CustomEvent<number>).detail);
        },
      );
      const call = f.call(
        "request",
        { action: "isFullscreen" },
        () => {
          entered++;
          throw new Error("page callback failure");
        },
        () => {},
      );
      const request = decodeEndpointArguments(
        wireBytes(f.sends()[0]!.payload),
      )[0] as { reqId: number };
      f.event("mainResp", [{ reqId: request.reqId, data: true }]);
      expect(
        (f.appMessages.at(-1)!.disposition as { status: string }).status,
      ).toBe("refused");
      f.event("mainResp", [{ reqId: request.reqId, data: false }], 2);
      const callId = call.call;
      if (typeof callId !== "number")
        throw new Error("missing numeric call ID");
      expect(released).toEqual([callId]);
      expect(entered).toBe(1); // terminal delivery never re-enters the original callback
      expect(
        (f.appMessages.at(-1)!.disposition as { status: string }).status,
      ).toBe("refused");
    } finally {
      f.restore();
    }
  });
  test("the Host's messages are read also when app code replaced JSON.parse", () => {
    const f = fixture("");
    const original = JSON.parse;
    JSON.parse = () => "changed by the app";
    try {
      const parse = f.app.__keldAppParse as (text: string) => unknown;
      expect(parse('{"topic":"mainResp"}')).toEqual({ topic: "mainResp" });
    } finally {
      JSON.parse = original;
      f.restore();
    }
  });

  test("a one-way Send refusal does not synthesize a response or stop a later Send", () => {
    const f = fixture();
    const errors: unknown[] = [];
    const observed: unknown[] = [];
    const released: unknown[] = [];
    f.page.document.addEventListener("__keld_page_refusal_data_v1", (event) => {
      released.push((event as CustomEvent<unknown>).detail);
    });
    const previousError = console.error;
    console.error = (...values: unknown[]) => errors.push(...values);
    try {
      const request = () =>
        f.call(
          "request",
          { action: "isFullscreen" },
          (value: unknown) => observed.push(value),
          (value: unknown) => observed.push(value),
        );
      const other = request();
      const otherMessage = f.sends().at(-1)!.message;
      const refused = request();
      const first = f.sends().at(-1)!;
      const terminal = f.app.__keldAppNativeTerminal as (
        value: unknown,
      ) => number | undefined;
      const disposition = {
        status: "refused",
        code: "KELD-WV-011",
        message:
          "original send was not dispatched: renderer endpoint unavailable",
      };
      const receipt = {
        v: 2,
        kind: "send-result",
        document: token,
        disposition,
      };
      expect(terminal({ ...receipt, message: otherMessage })).toBe(
        other.call as number,
      );
      expect(released).toEqual([other.call]);
      const setRoute = f.app.__keldAppRouteState as (
        document: string,
        ready: boolean,
      ) => void;
      const local = {
        ...receipt,
        message: first.message,
        localBeforeEnqueue: true,
      };
      expect(terminal({ ...local, document: "1".repeat(32) })).toBeUndefined();
      expect(terminal({ ...local, message: 1000 })).toBeUndefined();
      expect(released).toEqual([other.call]);
      expect(terminal(local)).toBe(refused.call as number);
      expect(errors).toEqual([
        "KELD-WV-011: original send was not dispatched: renderer endpoint unavailable",
        "KELD-WV-011: original send was not dispatched: renderer endpoint unavailable",
      ]);
      expect(observed).toEqual([]);
      expect(released).toEqual([other.call, refused.call]);
      expect(terminal(local)).toBeUndefined();
      expect(released).toEqual([other.call, refused.call]);
      // A duplicate private terminal is neither a second callback cleanup
      // nor a second observable refusal. The original response map is intact.
      expect(errors).toHaveLength(2);

      setRoute(token, false);
      setRoute(token, true);
      request();
      const second = f.sends().at(-1)!;
      expect(f.sends()).toHaveLength(3);
      expect(second.message).not.toBe(first.message);
      expect(
        decodeEndpointArguments(wireBytes(second.payload))[0],
      ).toMatchObject({ action: "isFullscreen" });
      expect(observed).toEqual([]);
    } finally {
      console.error = previousError;
      f.restore();
    }
  });
  test("local watch refusal releases both charges", () => {
    const f = fixture();
    const previous = console.error;
    console.error = () => {};
    try {
      const terminal = f.app.__keldAppNativeTerminal as (
        value: unknown,
      ) => void;
      for (let i = 0; i < 100; i++) {
        f.call(
          "request",
          {
            action: "watchFile",
            path: "/test/refused.xml",
            listener: () => {},
          },
          () => {},
          () => {},
        );
        expect(f.sends()).toHaveLength(i + 1);
        terminal({
          document: token,
          message: f.sends().at(-1)!.message,
          localBeforeEnqueue: true,
          disposition: { status: "refused", code: "KELD-WV-011" },
        });
      }
    } finally {
      console.error = previous;
      f.restore();
    }
  });
  test("a request that ends without a response gives its callbacks back", () => {
    const f = fixture();
    const previousError = console.error;
    console.error = () => {};
    try {
      const callback = () => {};
      const request = () =>
        f.call("request", { action: "isFullscreen" }, callback, callback);
      const terminal = f.app.__keldAppNativeTerminal as (v: unknown) => void;
      // Far more requests than the page may hold open at one time.
      for (const status of ["no-listener", "refused", "stale"])
        for (let count = 0; count < 70; count += 1) {
          request();
          const message = f.sends().at(-1)!.message;
          terminal({ document: token, message, disposition: { status } });
        }
      // A main process that restarts can never answer what it left open.
      const setRoute = f.app.__keldAppRouteState as (
        document: string,
        ready: boolean,
      ) => void;
      for (let count = 0; count < 70; count += 1) {
        request();
        setRoute(token, false);
        setRoute(token, true);
      }
      expect(f.sends()).toHaveLength(280);
    } finally {
      console.error = previousError;
      f.restore();
    }
  });
  test("a late result for the previous main process keeps the next one connected", () => {
    const f = fixture();
    try {
      const observed: unknown[] = [];
      f.call("registerMsgListener", "action", (value: unknown) =>
        observed.push(value),
      );
      const terminal = f.app.__keldAppNativeTerminal as (v: unknown) => void;
      const setRoute = f.app.__keldAppRouteState as (
        document: string,
        ready: boolean,
      ) => void;
      f.call("request", { action: "isFullscreen" }, observed.push, () => {});
      const message = f.sends().at(-1)!.message;
      setRoute(token, false);
      setRoute(token, true);
      f.event("action", ["before"], 1);
      terminal({
        document: token,
        message,
        disposition: { status: "route-retired", certainty: "not-dispatched" },
      });
      f.event("action", ["after"], 2);
      expect(observed).toEqual(["before", "after"]);
    } finally {
      f.restore();
    }
  });
  test("prequeue refusal frees only the current document's copied callbacks", () => {
    const f = fixture();
    try {
      const releases: number[] = [];
      f.page.document.addEventListener(
        "__keld_page_refusal_data_v1",
        (event) => {
          releases.push((event as CustomEvent<number>).detail);
        },
      );
      const pageRequest = (
        f.page.electron as { request: (...args: unknown[]) => void }
      ).request;
      const reject = f.app.__keldAppNativeRefusal as (
        document: string,
        call: number,
      ) => void;
      let entered = 0;
      for (let index = 0; index < 100; index++) {
        // Post the page copy, but never enter the original Function: native
        // prequeue refusal is a cleanup receipt, not an application response.
        pageRequest(
          { action: "busy" },
          () => {
            entered++;
          },
          () => {
            entered++;
          },
        );
        const id = f.pageMessages.at(-1)!.call as number;
        reject("f".repeat(32), id);
        expect(releases).toHaveLength(index);
        reject(token, id);
        expect(releases.at(-1)).toBe(id);
      }
      expect(releases).toHaveLength(100);
      expect(entered).toBe(0);
      expect(f.sends()).toHaveLength(0);
    } finally {
      f.restore();
    }
  });
  test("completed original requests reuse bounded callback capacity without synthetic cleanup", () => {
    const f = fixture();
    try {
      let callbacks = 0;
      for (let i = 0; i < 100; i++) {
        f.call(
          "request",
          { action: "isFullscreen" },
          () => {
            callbacks++;
          },
          () => {},
        );
        const sent = decodeEndpointArguments(
          wireBytes(f.sends().at(-1)!.payload),
        )[0] as { reqId: number };
        f.event("mainResp", [{ reqId: sent.reqId, data: false }], i + 1);
      }
      expect(callbacks).toBe(100);
      expect(f.sends()).toHaveLength(100);
    } finally {
      f.restore();
    }
  });
  test("listeners an export leaves behind do not use up the slots for a save", () => {
    const f = fixture();
    try {
      // draw.io registers both outcomes of every export and only one ever fires.
      for (let round = 0; round < 1_000; round++) {
        f.call("listenOnce", "export-success", () => {});
        f.call("listenOnce", "export-error", () => {});
        f.call("sendMessage", "export", {});
        f.event("export-success", [round], round + 1);
      }
      const saved: unknown[] = [];
      f.call(
        "request",
        { action: "saveFile", data: "x".repeat(4_000_000) },
        (value: unknown) => saved.push(value),
        (message: string) => saved.push(message),
      );
      const sent = decodeEndpointArguments(
        wireBytes(f.sends().at(-1)!.payload),
      )[0] as { reqId: number };
      f.event("mainResp", [{ success: true, data: "ok", reqId: sent.reqId }]);
      expect(saved).toEqual(["ok"]);
    } finally {
      f.restore();
    }
  });
  test("page calls past the Host's record limit wait and are sent in order", () => {
    const f = fixture();
    try {
      const { listenOnce } = f.page.electron as {
        listenOnce: (topic: string, listener: () => void) => void;
      };
      const start = f.pageMessages.length;
      for (let i = 0; i < 1_000; i++) listenOnce("burst-" + i, () => {});
      expect(f.pageMessages).toHaveLength(start + 63);
      // Every call that ends gives its place to the oldest call that waits.
      for (let i = start; i < f.pageMessages.length; i++)
        (f.app.__keldAppNativeCall as (v: unknown) => void)(f.pageMessages[i]);
      expect(
        f.pageMessages
          .slice(start)
          .map((call) => (call as { args: unknown[] }).args[0]),
      ).toEqual(Array.from({ length: 1_000 }, (_, i) => "burst-" + i));
    } finally {
      f.restore();
    }
  });
  test("the wait for a place is bounded", () => {
    const f = fixture();
    try {
      const { sendMessage } = f.page.electron as {
        sendMessage: (action: string) => void;
      };
      for (let i = 0; i < 63 + 4_096; i++) sendMessage("burst");
      expect(() => sendMessage("burst")).toThrow("unanswered-call limit");
    } finally {
      f.restore();
    }
  });
  test("waiting requests keep their callbacks up to the same bound", async () => {
    const f = fixture();
    try {
      const { request } = f.page.electron as {
        request: (...args: unknown[]) => void;
      };
      const failures: string[] = [];
      const save = () =>
        request(
          { action: "saveFile", data: "x" },
          () => {},
          (text: string) => failures.push(text),
        );
      for (let i = 0; i < 63 + 4_096; i++) save();
      await nextTask();
      expect(failures).toEqual([]);
      save();
      await nextTask();
      expect(failures).toHaveLength(1);
      expect(failures[0]).toContain("unanswered-call limit");
    } finally {
      f.restore();
    }
  });
  test("listeners that wait count toward the listener limit", () => {
    const f = fixture();
    try {
      const { listenOnce } = f.page.electron as {
        listenOnce: (topic: string, listener: () => void) => void;
      };
      const listener = () => {};
      for (let i = 0; i < 4_096; i++) listenOnce("export", listener);
      expect(() => listenOnce("export", listener)).toThrow(
        "callback-registration limit",
      );
    } finally {
      f.restore();
    }
  });
  test("calls that wait when the app process ends never reach the next one", async () => {
    const f = fixture();
    const previousError = console.error;
    const errors: string[] = [];
    console.error = (text: string) => errors.push(text);
    try {
      const page = f.page.electron as Record<
        string,
        (...args: unknown[]) => void
      >;
      const failures: string[] = [];
      const save = () =>
        page.request!(
          { action: "saveFile", data: "x" },
          () => {},
          (text: string) => failures.push(text),
        );
      const start = f.pageMessages.length;
      const run = (call: unknown) =>
        (f.app.__keldAppNativeCall as (v: unknown) => void)(call);
      for (let i = 0; i < 63; i++) save();
      for (const call of f.pageMessages.slice(start)) run(call);
      save();
      page.sendMessage!("for the process that ends");
      page.registerMsgListener!("topic", () => {});
      expect(f.pageMessages).toHaveLength(start + 63);
      const route = f.app.__keldAppRouteState as (
        document: string,
        ready: boolean,
      ) => void;
      route(token, false);
      await nextTask();
      expect(failures).toHaveLength(64);
      // Without a process a call ends at once, so none waits for the next one.
      for (let i = 0; i < 100; i++) save();
      await nextTask();
      expect(failures).toHaveLength(164);
      expect(
        errors.filter((text) => text.includes("app process has ended")),
      ).toHaveLength(102);
      route(token, true);
      expect(
        f.pageMessages
          .slice(start + 63)
          .map((call) => (call as { method: string }).method),
      ).toEqual(["registerMsgListener"]);
      page.sendMessage!("for the next process");
      expect(f.pageMessages).toHaveLength(start + 65);
    } finally {
      console.error = previousError;
      f.restore();
    }
  });
  test("a page that asks again at once still hears of the next app process", async () => {
    const f = fixture();
    const previousError = console.error;
    console.error = () => {};
    try {
      const { request } = f.page.electron as {
        request: (...args: unknown[]) => void;
      };
      const route = f.app.__keldAppRouteState as (
        document: string,
        ready: boolean,
      ) => void;
      let tries = 0;
      const ask = () => {
        if (++tries < 1_000)
          request({ action: "saveFile", data: "x" }, () => {}, ask);
      };
      route(token, false);
      const start = f.pageMessages.length;
      ask();
      await nextTask();
      route(token, true);
      await nextTask();
      expect(tries).toBeLessThan(10);
      expect(f.pageMessages).toHaveLength(start + 1);
    } finally {
      console.error = previousError;
      f.restore();
    }
  });
  test("neither running watches nor kept listeners take the slots of a save", () => {
    const f = fixture();
    try {
      let delivery = 0;
      const answer = (value: Record<string, unknown>, error?: () => void) => {
        const answered: unknown[] = [];
        f.call(
          "request",
          value,
          () => answered.push(true),
          error ?? (() => {}),
        );
        const { reqId } = decodeEndpointArguments(
          wireBytes(f.sends().at(-1)!.payload),
        )[0] as { reqId: number };
        f.event("mainResp", [{ reqId, data: true }], ++delivery);
        expect(answered).toEqual([true]);
      };
      const path = (i: number) => `/test/${i}.xml`;
      for (let i = 0; i < 64; i++)
        answer({ action: "watchFile", path: path(i), listener: () => {} });
      answer({ action: "saveFile", data: "with 64 watches" });
      answer({ action: "unwatchFile", path: path(0) });
      expect(() => {
        for (;;) f.call("listenOnce", "export-error", () => {});
      }).toThrow("callback-registration limit");
      answer({ action: "saveFile", data: "with every listener slot taken" });
    } finally {
      f.restore();
    }
  });
  test("a page value nested deeper than a message carries is refused at the page", () => {
    const nested = (depth: number): unknown =>
      depth === 0 ? "leaf" : [nested(depth - 1)];
    const f = fixture();
    try {
      f.call("sendMessage", "topic", nested(14));
      expect(f.sends()).toHaveLength(1);
      expect(() => f.call("sendMessage", "topic", nested(15))).toThrow(
        "depth/key bound",
      );
    } finally {
      f.restore();
    }
  });
  test("sync original request failures release each call without retiring pending replies or acknowledged watches", () => {
    const f = fixture();
    const refused: number[] = [];
    f.page.document.addEventListener("__keld_page_refusal_data_v1", (event) => {
      refused.push((event as CustomEvent<number>).detail);
    });
    const previousError = console.error;
    let originalThrows = 0;
    console.error = (...values: unknown[]) => {
      if (values[0] === "KELD-COMPAT-103: original preload call refused")
        originalThrows++;
      else previousError(...values);
    };
    try {
      const pageErrors: string[] = [];
      for (let i = 0; i < 70; i++) {
        try {
          f.call(
            "request",
            null,
            () => {},
            () => {},
          );
        } catch (error) {
          pageErrors.push(String(error));
        }
      }
      expect(pageErrors).toEqual([]);
      expect(originalThrows).toBe(70); // Actual unmodified draw.io request(null) threw.
      expect(refused).toHaveLength(70);
      expect(new Set(refused).size).toBe(70);
      expect(f.sends()).toHaveLength(0);
      expect(
        f.appMessages.filter((value) => value.kind === "call-finished"),
      ).toHaveLength(70);

      const observed: unknown[] = [];
      f.call(
        "request",
        { action: "isFullscreen" },
        (value: unknown) => {
          observed.push(value);
        },
        () => {},
      );
      const first = decodeEndpointArguments(
        wireBytes(f.sends().at(-1)!.payload),
      )[0] as { reqId: number };
      f.event("mainResp", [{ reqId: first.reqId, data: false }], 1);
      expect(observed).toEqual([false]);

      const pending: unknown[] = [];
      f.call(
        "request",
        { action: "isFullscreen" },
        (value: unknown) => {
          pending.push(value);
        },
        () => {},
      );
      const pendingReq = decodeEndpointArguments(
        wireBytes(f.sends().at(-1)!.payload),
      )[0] as { reqId: number };
      const watchPath = "/test/preserved-after-throw.xml";
      let watchEvents = 0;
      f.call(
        "request",
        { action: "watchFile", path: watchPath, listener: () => watchEvents++ },
        () => {},
        () => {},
      );
      const watchReq = decodeEndpointArguments(
        wireBytes(f.sends().at(-1)!.payload),
      )[0] as { reqId: number };
      f.event("mainResp", [{ reqId: watchReq.reqId, data: true }], 2);

      f.call(
        "request",
        null,
        () => {},
        () => {},
      );
      expect(originalThrows).toBe(71);
      expect(refused).toHaveLength(72); // Valid response and failed call both release.
      expect(f.sends()).toHaveLength(3); // No native send for 71 failed calls.
      f.event("mainResp", [{ reqId: pendingReq.reqId, data: true }], 3);
      f.event("fileChanged", [{ path: watchPath, curr: 1, prev: 0 }], 4);
      expect(pending).toEqual([true]);
      expect(watchEvents).toBe(1);
    } finally {
      console.error = previousError;
      f.restore();
    }
  });
  test("native fixture payload vectors are the sole endpoint codec output", () => {
    expect(Array.from(encodeEndpointArguments(["old"]))).toEqual([
      6, 1, 0, 5, 3, 0, 111, 108, 100,
    ]);
    expect(Array.from(encodeEndpointArguments(["fresh"]))).toEqual([
      6, 1, 0, 5, 5, 0, 102, 114, 101, 115, 104,
    ]);
  });
  test("stale bootstrap before the fresh reply cannot poison native-installed recipient binding", () => {
    const f = fixture(undefined, false);
    try {
      const stale = "ffffffffffffffffffffffffffffffff";
      (f.app.__keldAppNativeBind as (v: unknown) => void)({
        document: stale,
        ready: true,
      });
      (f.app.__keldAppNativeRegistered as (document: string) => void)(stale);
      expect(
        f.appMessages.filter((value) => value.kind === "registered"),
      ).toHaveLength(0);
      (f.app.__keldAppNativeBind as (v: unknown) => void)({
        document: token,
        ready: true,
      });
      (f.app.__keldAppNativeRegistered as (document: string) => void)(token);
      f.call(
        "request",
        { action: "isFullscreen" },
        () => {},
        () => {},
      );
      expect(f.sends()).toHaveLength(1);
      const sent = decodeEndpointArguments(
        wireBytes(f.sends()[0]!.payload),
      )[0] as { reqId: number };
      expect(sent.reqId).toBe(1);
    } finally {
      f.restore();
    }
  });
  test("losing the app process releases every acknowledged file watch", () => {
    const f = fixture();
    try {
      const released: number[] = [];
      f.page.document.addEventListener("__keld_page_refusal_data_v1", (event) =>
        released.push((event as CustomEvent<number>).detail),
      );
      let delivery = 0;
      let events = 0;
      const watch = (path: string) => {
        const sent = f.sends().length;
        const call = f.call(
          "request",
          { action: "watchFile", path, listener: () => events++ },
          () => {},
          () => {},
        ).call as number;
        expect(f.sends()).toHaveLength(sent + 1);
        const { reqId } = decodeEndpointArguments(
          wireBytes(f.sends().at(-1)!.payload),
        )[0] as { reqId: number };
        f.event("mainResp", [{ reqId, data: true }], ++delivery);
        return call;
      };
      const route = f.app.__keldAppRouteState as (
        document: string,
        ready: boolean,
      ) => void;
      // Far more watches than one document may hold at once, spread over
      // successive app processes that never answered an unwatch.
      for (let process = 0; process < 8; process++) {
        const calls = Array.from({ length: 20 }, (_, i) =>
          watch(`/test/${process}-${i}.xml`),
        );
        route(token, false);
        for (const call of calls)
          expect(released.filter((id) => id === call)).toHaveLength(1);
        route(token, true);
      }
      const path = "/test/7-0.xml";
      f.event("fileChanged", [{ path, curr: 1, prev: 0 }], ++delivery);
      expect(events).toBe(0);
      watch(path);
      f.event("fileChanged", [{ path, curr: 1, prev: 0 }], ++delivery);
      expect(events).toBe(1);
    } finally {
      f.restore();
    }
  });
  test("old private call and route controls cannot enter a successor original function", () => {
    const f = fixture();
    try {
      const values: unknown[] = [];
      const first = f.call(
        "request",
        { action: "isFullscreen" },
        (value: unknown) => values.push(value),
        () => {},
      );
      const before = f.appMessages.length;
      const stale = "ffffffffffffffffffffffffffffffff";
      (f.app.__keldAppNativeCall as (v: unknown) => void)({
        ...first,
        document: stale,
      });
      (f.app.__keldAppRouteState as (document: string, ready: boolean) => void)(
        stale,
        false,
      );
      expect(f.appMessages).toHaveLength(before);
      expect(f.sends()).toHaveLength(1);
      f.call(
        "request",
        { action: "isFullscreen" },
        (value: unknown) => values.push(value),
        () => {},
      );
      const sent = decodeEndpointArguments(
        wireBytes(f.sends()[1]!.payload),
      )[0] as { reqId: number };
      expect(sent.reqId).toBe(2);
      f.event("mainResp", [{ reqId: sent.reqId, data: false }]);
      expect(values).toEqual([false]);
    } finally {
      f.restore();
    }
  });
  test("the calls that wait for the Host have a limit", async () => {
    const f = fixture(undefined, false);
    try {
      const page = f.page.electron as Record<string, (...a: unknown[]) => void>;
      for (let i = 0; i < 4096; i++) page.sendMessage!("app-load-finished", i);
      expect(() => page.sendMessage!("app-load-finished")).toThrow(
        "KELD-COMPAT-103",
      );
      const errors: unknown[] = [];
      page.request!(
        { action: "saveFile" },
        () => {},
        (error: unknown) => errors.push(error),
      );
      await nextTask();
      expect(errors).toHaveLength(1);
      expect(f.pageMessages).toHaveLength(0);
    } finally {
      f.restore();
    }
  });
  // Without an end, the application would wait for the answer to a save for good.
  test("a request ends when the application's preload failed", async () => {
    const original = console.error;
    console.error = () => {};
    const f = fixture(undefined, false, true, () => {
      throw new Error("the application's preload failed");
    });
    try {
      const errors: unknown[] = [];
      const page = f.page.electron as Record<string, (...a: unknown[]) => void>;
      page.request!(
        { action: "saveFile" },
        () => {},
        (error: unknown) => errors.push(error),
      );
      expect(errors).toHaveLength(0);
      await nextTask();
      expect(errors).toHaveLength(1);
    } finally {
      console.error = original;
      f.restore();
    }
  });
  // Electron publishes a working bridge before the first page script runs. The
  // native registration here is a round trip that such a script can win.
  test("calls the page makes before the Host connects it run once and in order", () => {
    const f = fixture(undefined, false);
    try {
      const heard: unknown[] = [];
      const page = f.page.electron as Record<string, (...a: unknown[]) => void>;
      const data = { action: "isFullscreen" };
      page.registerMsgListener!("args-obj", (value: unknown) =>
        heard.push(value),
      );
      page.sendMessage!("app-load-finished", { ready: true });
      page.request!(
        data,
        (value: unknown) => heard.push(value),
        (error: unknown) => heard.push(error),
      );
      data.action = "changed after the call";
      expect(f.pageMessages).toHaveLength(0);

      (f.app.__keldAppNativeBind as (v: unknown) => void)({
        document: token,
        ready: false,
      });
      (f.app.__keldAppNativeRegistered as (d: string) => void)(token);
      // The Host cancels a send that no app process can receive yet.
      expect(f.pageMessages).toHaveLength(0);
      const route = f.app.__keldAppRouteState as (
        d: string,
        r: boolean,
      ) => void;
      route(token, true);
      route(token, true);
      expect(f.pageMessages.map((value) => value.method)).toEqual([
        "registerMsgListener",
        "sendMessage",
        "request",
      ]);
      expect(JSON.stringify(f.pageMessages[2]!.args)).toContain("isFullscreen");
      for (const value of [...f.pageMessages])
        (f.app.__keldAppNativeCall as (v: unknown) => void)(value);
      expect(f.sends().map((value) => value.channel)).toEqual([
        "app-load-finished",
        "rendererReq",
      ]);
      f.event("args-obj", [1], 1);
      f.event("mainResp", [{ reqId: 1, data: 2 }], 2);
      expect(heard).toEqual([1, 2]);
    } finally {
      f.restore();
    }
  });
  test("forged A2 page carrier cannot mint native authority before app binding", () => {
    const f = fixture(undefined, false);
    try {
      const before = f.appMessages.length;
      f.page.document.dispatchEvent(
        new CustomEvent("__keld_page_call_data_v1", {
          detail: JSON.stringify({
            v: 1,
            kind: "call",
            call: 900,
            method: "sendMessage",
            args: ["rendererReq", { action: "isFullscreen" }],
            document: "f".repeat(32),
          }),
        }),
      );
      expect(f.appMessages).toHaveLength(before);
      expect(f.pageMessages).toHaveLength(0);
      expect(f.sends()).toHaveLength(0);
      expect(Object.hasOwn(f.page, "__keldHostDocumentCredential")).toBe(false);
    } finally {
      f.restore();
    }
  });
  test("forged A2 carrier cannot send during Bun retirement and healthy recovery works", () => {
    const f = fixture(undefined, true, false);
    try {
      const spoofedDocument = "f".repeat(32);
      const dispatch = (value: unknown) =>
        f.page.document.dispatchEvent(
          new CustomEvent("__keld_page_call_data_v1", {
            detail: JSON.stringify(value),
          }),
        );
      const forged = {
        v: 1,
        kind: "call",
        call: 901,
        method: "request",
        args: [{ k: "object", entries: [["action", "isFullscreen"]] }],
        document: spoofedDocument,
      };
      const before = f.pageMessages.length;
      dispatch({ ...forged, method: "__keld_app_world" });
      dispatch({ ...forged, args: {} });
      expect(f.pageMessages).toHaveLength(before);

      // A2 is untrusted data, not a document token. The app world supplies its
      // own binding to native; native role admission is still a separate gate.
      dispatch(forged);
      expect(f.pageMessages).toHaveLength(before + 1);
      const offered = f.pageMessages.at(-1)!;
      expect(offered.document).toBe(token);
      expect(offered.document).not.toBe(spoofedDocument);
      expect(f.sends()).toHaveLength(0);

      // This fake invokes the private callback directly; production must
      // additionally check native frame/role/credit before invoking it.
      (f.app.__keldAppNativeCall as (value: unknown) => void)(offered);
      expect(f.sends()).toHaveLength(0);

      (f.app.__keldAppRouteState as (document: string, ready: boolean) => void)(
        spoofedDocument,
        true,
      );
      expect(f.sends()).toHaveLength(0);
      (f.app.__keldAppRouteState as (document: string, ready: boolean) => void)(
        token,
        true,
      );
      const values: unknown[] = [];
      f.call(
        "request",
        { action: "isFullscreen" },
        (value: unknown) => values.push(value),
        () => {},
      );
      expect(f.sends()).toHaveLength(1);
      const sent = decodeEndpointArguments(
        wireBytes(f.sends()[0]!.payload),
      )[0] as { reqId: number };
      f.event("mainResp", [{ reqId: sent.reqId, data: false }]);
      expect(values).toEqual([false]);
    } finally {
      f.restore();
    }
  });
});
