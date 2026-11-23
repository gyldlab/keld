/** Selected CompatSource state contract; scripted facts do not prove native admission. */
import { expect, test } from "bun:test";
import { COMPAT_CONTROL_CHANNEL } from "@keld/kipc";
import {
  encodeCompatControlEvent,
  type CompatControlEvent,
} from "@keld/kipc/compat-control";
import { WindowSource } from "./window-source.ts";
import { CompatSource } from "./compat-source.ts";

const ref = { id: 7, incarnation: 300n };
const other = { id: 8, incarnation: 301n };
const state = {
  bounds: { x: 0, y: 0, width: 640, height: 480 },
  focused: true,
  maximized: false,
  full_screen: false,
};
function setup() {
  const windows = new WindowSource(() => {}, true, true);
  for (const [window, webview] of [
    [ref, 5],
    [other, 6],
  ] as const) {
    windows.apply({ variant: "Created", window, state, pending_close: null });
    windows.apply({ variant: "OriginalRendererViewBound", window, webview });
    windows.apply({
      variant: "NavigationCommitted",
      window,
      document_generation: 1,
      native_url: "file:///same",
    });
  }
  const senders = new Map<number, object>();
  const deliveries: Array<{
    sender: object;
    current: boolean;
    id: number;
    navigation: number;
  }> = [];
  const releases: unknown[] = [];
  const source = new CompatSource(
    COMPAT_CONTROL_CHANNEL,
    windows,
    (window) => senders.get(window.id),
    (event, window, sender, current) => {
      deliveries.push({
        sender,
        current: current(window, event.webview, event.navigation),
        id: window.id,
        navigation: event.navigation,
      });
      return { variant: "Consumed" };
    },
    (release) => {
      releases.push(release);
    },
  );
  const event = (webview = 5, navigation = 1): CompatControlEvent => ({
    variant: "RendererMessage",
    webview,
    navigation,
    message: 1,
    url: "file:///same",
    origin: "file://",
    topic: "event",
    payload: Uint8Array.of(0),
  });
  const fact = (value: CompatControlEvent) =>
    source.decode(encodeCompatControlEvent(value));
  return {
    windows,
    source,
    senders,
    deliveries,
    releases,
    event,
    fact,
  };
}

test("applied DATA retains its exact original sender after retirement and release follows dispatch", () => {
  const f = setup();
  const sender = {};
  f.senders.set(ref.id, sender);
  const a = f.fact(f.event());
  f.source.apply(a);
  expect(f.deliveries).toEqual([]);
  const retired = f.fact({
    variant: "DocumentRetired",
    webview: 5,
    navigation: 1,
  });
  f.source.apply(retired);
  f.windows.apply({
    variant: "NavigationCommitted",
    window: ref,
    document_generation: 2,
    native_url: "file:///same",
  });
  f.senders.set(ref.id, {});
  f.source.dispatch(a);
  expect(f.deliveries).toEqual([
    { sender, current: false, id: 7, navigation: 1 },
  ]);
  expect(f.releases).toEqual([]);
  f.source.released(a);
  f.source.released(a);
  expect(f.releases).toEqual([
    {
      variant: "ReleaseConsumed",
      webview: 5,
      navigation: 1,
      message: 1,
      disposition: { variant: "Consumed" },
    },
  ]);
});

test("facade materialized after blocking Create binds retained DATA before synchronous Destroy", () => {
  const f = setup();
  const sender = {};
  const a = f.fact(f.event());
  f.source.apply(a);
  f.source.bindPendingFacade(a, { id: 7, incarnation: 301n }, {});
  f.source.bindPendingFacade(a, ref, sender);
  f.windows.apply({ variant: "Destroyed", window: ref });
  f.source.dispatch(a);
  expect(f.deliveries).toEqual([
    { sender, current: false, id: 7, navigation: 1 },
  ]);
});

test("same URL and generation select by physical view, never numeric coincidence", () => {
  const f = setup();
  const senderA = {},
    senderB = {};
  f.senders.set(7, senderA);
  f.senders.set(8, senderB);
  const b = f.fact(f.event(6));
  f.source.apply(b);
  f.source.dispatch(b);
  expect(f.deliveries).toEqual([
    { sender: senderB, current: true, id: 8, navigation: 1 },
  ]);
  const missing = f.fact(f.event(7));
  expect(() => f.source.apply(missing)).toThrow();
});

test("rejected DATA creates no phantom outstanding release", () => {
  const f = setup();
  const invalid = f.fact(f.event(7));
  expect(() => f.source.apply(invalid)).toThrow();
  expect(f.source.hasPendingReleases).toBe(false);
});

test("missing original facade is terminal and is not a listenerless success", () => {
  const f = setup();
  const a = f.fact(f.event());
  f.source.apply(a);
  f.source.dispatch(a);
  expect(f.deliveries).toEqual([]);
  expect(() => f.source.apply(f.fact(f.event()))).toThrow("KELD-IPC-005");
  expect(() => f.source.released(a)).toThrow("KELD-IPC-005");
  expect(f.releases).toEqual([]);
});

test("aborting partially materialized records prevents all callbacks during terminal drain", () => {
  const f = setup();
  const a = f.fact(f.event());
  f.source.apply(a);
  f.source.bindPendingFacade(a, ref, {});
  f.source.abort(new Error("materialization scan failed"));
  f.source.dispatch(a);
  expect(f.deliveries).toEqual([]);
  expect(() => f.source.released(a)).toThrow("materialization scan failed");
  expect(f.releases).toEqual([]);
});

test("future DATA without commit is rejected even when the prior document retired", () => {
  const f = setup();
  f.source.apply(
    f.fact({ variant: "DocumentRetired", webview: 5, navigation: 1 }),
  );
  expect(() => f.source.apply(f.fact(f.event(5, 2)))).toThrow();
  expect(f.source.hasPendingReleases).toBe(false);
});

test("late retirement cannot revoke a newer observed document", () => {
  const f = setup();
  f.windows.apply({
    variant: "NavigationCommitted",
    window: ref,
    document_generation: 2,
    native_url: "file:///same",
  });
  f.source.apply(
    f.fact({ variant: "DocumentRetired", webview: 5, navigation: 1 }),
  );
  expect(f.windows.get(ref)?.document?.current).toBe(true);
  const sender = {};
  f.senders.set(ref.id, sender);
  const newer = f.fact(f.event(5, 2));
  f.source.apply(newer);
  f.source.dispatch(newer);
  expect(f.deliveries).toEqual([
    { sender, current: true, id: 7, navigation: 2 },
  ]);
});

test("same-generation retired DATA is discarded without reactivating the document", () => {
  const f = setup();
  f.source.apply(
    f.fact({ variant: "DocumentRetired", webview: 5, navigation: 1 }),
  );
  const stale = f.fact(f.event());
  f.source.apply(stale);
  f.source.dispatch(stale);
  f.source.released(stale);
  expect(f.deliveries).toEqual([]);
  expect(f.windows.get(ref)?.document?.current).toBe(false);
  expect(f.releases).toEqual([
    {
      variant: "ReleaseConsumed",
      webview: 5,
      navigation: 1,
      message: 1,
      disposition: { variant: "NoListener" },
    },
  ]);
});

test("duplicate discarded DATA is not given a second release receipt", () => {
  const f = setup();
  f.source.apply(
    f.fact({ variant: "DocumentRetired", webview: 5, navigation: 1 }),
  );
  const stale = f.fact(f.event());
  f.source.apply(stale);
  expect(() => f.source.apply(f.fact(f.event()))).toThrow("KELD-IPC-005");
  expect(f.releases).toEqual([]);
});

test("duplicate DATA is refused without sending a receipt for another retained record", () => {
  const f = setup();
  f.senders.set(ref.id, {});
  const first = f.fact(f.event());
  const duplicate = f.fact(f.event());
  f.source.apply(first);
  expect(() => f.source.apply(duplicate)).toThrow("KELD-IPC-005");
  f.source.dispatch(first);
  expect(f.deliveries).toHaveLength(1);
  expect(f.releases).toEqual([]);
});

test("decoded DATA metadata cannot be changed before the physical release receipt", () => {
  const f = setup();
  const message = f.fact(f.event());
  expect(() =>
    Object.assign(message.event, { webview: 6, navigation: 2, message: 2 }),
  ).toThrow();
  f.senders.set(ref.id, {});
  f.source.apply(message);
  f.source.dispatch(message);
  f.source.released(message);
  expect(f.releases).toEqual([
    {
      variant: "ReleaseConsumed",
      webview: 5,
      navigation: 1,
      message: 1,
      disposition: { variant: "Consumed" },
    },
  ]);
});

test("same-document URL fragment does not invent a new document generation", () => {
  const f = setup();
  const sender = {};
  f.senders.set(ref.id, sender);
  const base = f.event();
  if (base.variant !== "RendererMessage")
    throw new Error("expected DATA fixture");
  const message = f.fact({ ...base, url: "file:///same#section" });
  f.source.apply(message);
  f.source.dispatch(message);
  expect(f.deliveries).toEqual([
    { sender, current: true, id: 7, navigation: 1 },
  ]);
});

test("link retirement abandons unconfirmed releases without inventing confirmation", () => {
  const f = setup();
  f.senders.set(ref.id, {});
  const fact = f.fact(f.event());
  f.source.apply(fact);
  expect(f.source.hasPendingReleases).toBe(true);
  f.source.end();
  expect(f.source.hasPendingReleases).toBe(false);
  expect(() => f.source.confirmRelease()).toThrow("KELD-IPC-005");
  f.source.dispatch(fact);
  f.source.released(fact);
  expect(f.deliveries).toEqual([]);
  expect(f.releases).toEqual([]);
});

test("compat state observes captured WindowSource owners after prototype poisoning", () => {
  const f = setup();
  const senderA = {},
    senderB = {};
  f.senders.set(ref.id, senderA);
  f.senders.set(other.id, senderB);
  const foreign = f.windows.get(other)!;
  const prototype = WindowSource.prototype;
  const saved = {
    get: prototype.get,
    getByWebview: prototype.getByWebview,
    retire: prototype.retireNativeDocument,
  };
  let poisonedCalls = 0;
  try {
    prototype.get = () => {
      poisonedCalls += 1;
      return foreign;
    };
    prototype.getByWebview = () => {
      poisonedCalls += 1;
      return foreign;
    };
    prototype.retireNativeDocument = () => {
      poisonedCalls += 1;
    };
    const fact = f.fact(f.event());
    f.source.apply(fact);
    f.source.apply(
      f.fact({ variant: "DocumentRetired", webview: 5, navigation: 1 }),
    );
    f.source.dispatch(fact);
    expect(poisonedCalls).toBe(0);
    expect(f.deliveries).toEqual([
      { sender: senderA, current: false, id: 7, navigation: 1 },
    ]);
  } finally {
    prototype.get = saved.get;
    prototype.getByWebview = saved.getByWebview;
    prototype.retireNativeDocument = saved.retire;
  }
});
