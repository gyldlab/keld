/** Public original-window API contract with controlled authenticated CALL boundary.
 * This fixture does not claim native navigation, source or Guard authority.
 * The original source selection and Loaded/error settlement belong to the Host.
 */
import assert from "node:assert/strict";
import { mock } from "bun:test";
import { linkError } from "../../kipc/src/transport.ts";
import type {
  WindowCarrierEvent,
  WindowRef,
  WindowRequest,
  WindowResponse,
} from "../../api/src/window-codec.ts";

let selected = true;
let listener: (fact: WindowCarrierEvent) => void = () => {};
const ref: Readonly<WindowRef> = Object.freeze({ id: 41, incarnation: 9001n });
const snapshot = {
  window: ref,
  state: {
    bounds: { x: 12, y: 24, width: 640, height: 480 },
    focused: false,
    maximized: false,
    full_screen: false,
  },
  pending_close: null,
  host_destroyed: false,
};
const calls: WindowRequest[] = [];
const pending: Array<ReturnType<typeof Promise.withResolvers<WindowResponse>>> =
  [];
let nextId = ref.id;
mock.module("../../api/src/app.ts", () => ({
  app: { isReady: () => true, whenReady: async () => {} },
  flushAppliedLastWindowClosedAfterDestroy: () => {},
  getDispatchedPendingWindowCloses: () => [],
  getWindowSnapshots: () => [snapshot],
  getWindowSnapshot: (window: WindowRef) =>
    window.id === snapshot.window.id &&
    window.incarnation === snapshot.window.incarnation
      ? snapshot
      : undefined,
  materializeOriginalCompatFacade: () => {},
  sendCurrentWindowEvent: async () => {},
  isWindowsOriginalUnitPinchSelected: () => selected,
  isCurrentUnitPinchFinish: () => false,
  onWindowFactApplied: (callback: (fact: WindowCarrierEvent) => void) => {
    listener = callback;
    return () => {};
  },
  invokeWindowBlocking: (request: WindowRequest): WindowResponse => {
    calls.push(request);
    if (
      request.variant === "Create" ||
      request.variant === "CreateWithPreload"
    ) {
      snapshot.window = { id: nextId++, incarnation: ref.incarnation };
      snapshot.host_destroyed = false;
      return { variant: "Created", window: snapshot.window };
    }
    if (request.variant === "Destroy") {
      snapshot.host_destroyed = true;
      return { variant: "Destroyed" };
    }
    throw new Error("unexpected blocking call");
  },
  invokeWindow: (request: WindowRequest): Promise<WindowResponse> => {
    calls.push(request);
    const call = Promise.withResolvers<WindowResponse>();
    pending.push(call);
    return call.promise;
  },
}));
mock.module("./app.ts", () => ({ emitNativeAppEvent: () => {} }));

const { BrowserWindow } = await import("./browser-window.ts");
const preload = "C:/qualified/app/src/main/electron-preload.js";
const uri = "file:///C:/qualified/app/drawio/index.html?appLang=en&x=%20";
const args = ["--initial-adaptive-colors=1"];
const win = new BrowserWindow({
  width: 640,
  height: 480,
  x: 12,
  y: 24,
  webPreferences: { preload, additionalArguments: args },
});
assert.deepEqual(calls[0], {
  variant: "CreateWithPreload",
  width: 640,
  height: 480,
  x: 12,
  y: 24,
  preload_absolute: preload,
  additional_arguments: args,
});
assert.equal(typeof win.loadURL, "function");

const load = win.loadURL(uri);
assert.ok(load instanceof Promise);
assert.deepEqual(calls[1], {
  variant: "LoadUrl",
  window: ref,
  uri,
});
let done = false;
void load.then(() => {
  done = true;
});
await Promise.resolve();
assert.equal(done, false, "no optimistic or public-event completion");
Reflect.apply(
  (win.webContents as unknown as { emit: (name: string) => boolean }).emit,
  win.webContents,
  ["did-finish-load"],
);
await Promise.resolve();
assert.equal(
  done,
  false,
  "public EventEmitter cannot settle authenticated load",
);
pending.shift()!.resolve({ variant: "Loaded" });
await load;
assert.equal(done, true);

// Distinct operations remain owned by their correlated Host CALL.
const a = win.loadURL(uri);
const b = win.loadURL(uri + "&second=1");
const refused = linkError("KELD-CORE-053", "original load interrupted");
pending.shift()!.reject(refused);
await assert.rejects(a, (error: unknown) => error === refused);
pending.shift()!.resolve({ variant: "Loaded" });
await b;

const wrong = win.loadURL(uri);
pending.shift()!.resolve({ variant: "Accepted" });
await assert.rejects(wrong, /unexpected.*LoadUrl.*Accepted/i);
const denied = win.loadURL("file:///C:/unselected/other.html");
const hostRefusal = linkError("KELD-CORE-052", "Host refused navigation");
pending.shift()!.reject(hostRefusal);
await assert.rejects(denied, (error: unknown) => error === hostRefusal);
assert.equal(calls.at(-1)?.variant, "LoadUrl");

const count = calls.length;
await assert.rejects(win.loadURL(5 as unknown as string), /KELD-COMPAT/);
await assert.rejects(win.loadURL(""), /KELD-COMPAT/);
await assert.rejects(
  Reflect.apply(win.loadURL, win, [uri, { extraHeaders: "x: y" }]),
  /KELD-COMPAT/,
);
assert.equal(calls.length, count, "invalid arguments must never reach Host");
win.destroy();
await assert.rejects(win.loadURL(uri), /KELD-COMPAT-011/);

selected = false;
const ordinary = new BrowserWindow({ webPreferences: { preload } });
assert.equal(calls.at(-1)?.variant, "Create");
const ordinaryCount = calls.length;
await assert.rejects(ordinary.loadURL(uri), /KELD-COMPAT/);
assert.equal(calls.length, ordinaryCount);
ordinary.destroy();
selected = true;
const missing = calls.length;
assert.throws(() => new BrowserWindow(), /KELD-COMPAT/);
assert.equal(calls.length, missing);
assert.throws(
  () =>
    new BrowserWindow({
      webPreferences: {
        preload,
        additionalArguments: [5 as unknown as string],
      },
    }),
  /KELD-COMPAT/,
);
assert.equal(calls.length, missing);
void listener;
console.log("PASS original-window-load-url");
