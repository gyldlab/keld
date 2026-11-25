/** No Host authentication, native effect, or grant is simulated by this fixture.
 * The real SDK mirror and delivery owner consume disposable decoded facts. */
import { expect, test } from "bun:test";
import {
  encodeCompatControlEvent,
  type CompatControlEvent,
} from "@keld/kipc/compat-control";
import { encodeEndpointValue } from "@keld/kipc/endpoint-value-codec";
import {
  CompatSource,
  type CompatConsumer,
} from "../../api/src/compat-source.ts";
import { WindowSource } from "../../api/src/window-source.ts";
import type { WebContents } from "./browser-window.ts";
import {
  ipcMain,
  installIpcMainDelivery,
  type IpcMainEvent,
} from "./ipc-main.ts";
import { sameRetainedOriginalDocument as same } from "./original-ipc.ts";

let consume: CompatConsumer | undefined;
const originalSender = { isDestroyed: () => false } as WebContents;
let sender = originalSender;
const ref = { id: 7, incarnation: 258n };
const topic = "retained-comparator-private-fixture";
let effectCalls = 0;
const noEffect = (): Promise<void> => {
  effectCalls++;
  return Promise.reject(new Error("effect forbidden in this fixture"));
};
installIpcMainDelivery({
  register(callback) {
    consume = callback;
  },
  findSender(pair) {
    return pair.id === ref.id && pair.incarnation === ref.incarnation
      ? sender
      : undefined;
  },
  send: noEffect,
  destroyOriginalDocument: noEffect,
  awaitCloseVeto: noEffect,
  report() {},
});

function message(navigation: number, sequence: number): CompatControlEvent {
  return {
    variant: "RendererMessage",
    webview: 1,
    navigation,
    message: sequence,
    window_id: ref.id,
    window_incarnation: ref.incarnation,
    url: "keld-app://actual/index.html",
    origin: "keld-app://actual",
    topic,
    payload: encodeEndpointValue([{ marker: "fixture" }]),
  };
}

function fixture(ownerEvidence = true) {
  const windows = new WindowSource(() => {});
  windows.apply({
    variant: "Created",
    window: ref,
    state: {
      bounds: { x: 0, y: 0, width: 640, height: 480 },
      focused: true,
      maximized: false,
      full_screen: false,
    },
    pending_close: null,
  });
  let roleCurrent = true;
  const commit = (generation: number) =>
    windows.apply({
      variant: "NavigationCommitted",
      window: ref,
      document_generation: generation,
      native_url: "keld-app://actual/index.html",
    });
  commit(2);
  const source = new CompatSource(
    22,
    windows,
    (event, current, retained) => consume!(event, current, retained),
    () => {},
    ownerEvidence ? () => roleCurrent : undefined,
  );
  const apply = (event: CompatControlEvent) => {
    const fact = source.decode(encodeCompatControlEvent(event));
    source.apply(fact);
    return fact;
  };
  const bind = (navigation = 2, webview = 1) =>
    apply({
      variant: "DocumentBound",
      webview,
      navigation,
      window_id: ref.id,
      window_incarnation: ref.incarnation,
    });
  bind();
  function deliver(sequence: number, navigation = 2, applied = true) {
    const event = message(navigation, sequence);
    const fact = applied
      ? apply(event)
      : source.decode(encodeCompatControlEvent(event));
    let captured: IpcMainEvent | undefined;
    ipcMain.once(topic, (event) => {
      captured = event;
    });
    try {
      source.dispatch(fact);
      expect(fact.disposition).toEqual({ variant: "Consumed" });
      source.released(fact);
      expect(captured).toBeDefined();
      return captured!;
    } finally {
      ipcMain.removeAllListeners(topic);
    }
  }
  return {
    windows,
    source,
    commit,
    apply,
    bind,
    deliver,
    retireRole: () => {
      roleCurrent = false;
    },
  };
}

test("two distinct delivered events retain one current source allocation; copied events cannot inherit it", () => {
  const f = fixture();
  const a = f.deliver(1);
  f.bind();
  const b = f.deliver(2);
  expect(a).not.toBe(b);
  expect(a.sender).toBe(b.sender);
  expect(a.senderFrame).toEqual(b.senderFrame);
  expect(same(a, b)).toBe(true);
  expect(same(b, a)).toBe(true);
  expect(same(a, a)).toBe(true);
  expect(same(a, Object.create(a) as IpcMainEvent)).toBe(false);
  expect(same(a, new Proxy(a, {}))).toBe(false);
  expect(effectCalls).toBe(0);
  f.source.end();
  expect(same(a, b)).toBe(false);
});

test("separate live sources with identical numeric fields, URL and sender do not compare equal", () => {
  const f = fixture();
  const g = fixture();
  const a = f.deliver(1);
  const b = g.deliver(1);
  expect(a.sender).toBe(b.sender);
  expect(a.senderFrame).toEqual(b.senderFrame);
  expect(same(a, a)).toBe(true);
  expect(same(b, b)).toBe(true);
  expect(same(a, b)).toBe(false);
  f.source.end();
  g.source.end();
});

test("navigation replaces the source observation and native retirement never revives it", () => {
  const f = fixture();
  const a = f.deliver(1);
  f.commit(3);
  f.bind(3);
  const b = f.deliver(1, 3);
  expect(same(a, b)).toBe(false);
  expect(same(a, a)).toBe(false);
  expect(same(b, b)).toBe(true);
  f.apply({ variant: "DocumentRetired", webview: 1, navigation: 3 });
  f.bind(3);
  expect(same(b, b)).toBe(false);
  f.source.end();
});

test("role retirement, sender replacement, and ambiguous native binding independently refuse", () => {
  const f = fixture();
  const a = f.deliver(1);
  const b = f.deliver(2);
  expect(same(a, b)).toBe(true);
  try {
    sender = { isDestroyed: () => false } as WebContents;
    expect(same(a, b)).toBe(false);
  } finally {
    sender = originalSender;
  }
  const g = fixture();
  const c = g.deliver(1);
  const d = g.deliver(2);
  expect(same(c, d)).toBe(true);
  g.bind(2, 2);
  expect(same(c, d)).toBe(false);
  f.retireRole();
  expect(same(a, b)).toBe(false);
  expect(effectCalls).toBe(0);
  f.source.end();
  g.source.end();
});

test("absent owner evidence, unapplied fact and legacy callback cannot mint comparison eligibility", () => {
  const f = fixture(false);
  const a = f.deliver(1);
  expect(same(a, a)).toBe(false);
  const g = fixture();
  const b = g.deliver(1);
  const c = g.deliver(2, 2, false);
  expect(same(b, b)).toBe(true);
  expect(same(c, c)).toBe(false);
  expect(same(b, c)).toBe(false);
  let legacy: IpcMainEvent | undefined;
  ipcMain.once(topic, (event) => {
    legacy = event;
  });
  expect(consume!(message(2, 3), () => true)).toEqual({ variant: "Consumed" });
  expect(legacy).toBeDefined();
  expect(same(legacy!, legacy!)).toBe(false);
  f.source.end();
  g.source.end();
});

test("a retained event from a refused dispatch loses comparison eligibility", () => {
  const f = fixture();
  const a = f.deliver(1);
  const bad = f.apply(message(2, 2));
  let refused: IpcMainEvent | undefined;
  ipcMain.once(topic, (event) => {
    refused = event;
    throw new Error("fixture listener refusal");
  });
  f.source.dispatch(bad);
  expect(bad.disposition?.variant).toBe("Refused");
  expect(refused).toBeDefined();
  expect(same(a, refused!)).toBe(false);
  expect(same(refused!, refused!)).toBe(false);
  expect(same(a, a)).toBe(true);
  expect(effectCalls).toBe(0);
  f.source.end();
});
