/** GH467/GH484 original-only runtime. Native owns all document/role authority. */
import {
  decodeEndpointArguments,
  encodeEndpointArguments,
  ENDPOINT_VALUE_LIMIT,
} from "@keld/kipc/endpoint-value-codec";
import type { PreloadFacts } from "./types/preload-runtime.ts";

type Local =
  | null
  | boolean
  | number
  | string
  | { k: "undefined" }
  | { k: "callback"; id: number }
  | { k: "array"; values: Local[] }
  | { k: "object"; entries: [string, Local][] };
type Method = "request" | "registerMsgListener" | "sendMessage" | "listenOnce";
type Listener = (...args: unknown[]) => void;
type Row = { fn: Listener; once: boolean; call?: number };
interface IpcRendererFacade {
  send(topic: string, ...args: unknown[]): void;
  on(topic: string, fn: Listener): IpcRendererFacade;
  addListener(topic: string, fn: Listener): IpcRendererFacade;
  once(topic: string, fn: Listener): IpcRendererFacade;
  off(topic: string, fn: Listener): IpcRendererFacade;
  removeListener(topic: string, fn: Listener): IpcRendererFacade;
  removeAllListeners(topic?: string): IpcRendererFacade;
}
interface NativePort {
  postMessage(text: string): void;
}
interface RuntimeWindow extends Window {
  readonly webkit?: {
    readonly messageHandlers?: Readonly<Record<string, NativePort>>;
  };
  readonly __keldHostDocumentCredential?: string;
  __keldAppNativeBind?: (value: { document: string; ready: boolean }) => void;
  __keldAppTryBind?: () => void;
  __keldAppNativeRegistered?: (document: string) => void;
  __keldAppNativeRefusal?: (document: string, call: number) => void;
  __keldAppParse?: (text: string) => unknown;
  __keldAppNativeCall?: (call: NativeCall) => void;
  __keldAppNativeEvent?: (value: NativeEvent) => void;
  __keldAppRouteState?: (document: string, ready: boolean) => void;
  __keldAppNativeTerminal?: (value: {
    document: string;
    message: number;
    localBeforeEnqueue?: true;
    disposition: { status: string; code?: string; message?: string };
  }) => number | undefined;
}
interface NativeCall {
  document: string;
  call: number;
  method: Method;
  args: Local[];
}
interface NativeEvent {
  document: string;
  delivery: number;
  channel: string;
  payload: string;
}
const METHODS: readonly Method[] = [
  "request",
  "registerMsgListener",
  "sendMessage",
  "listenOnce",
];
const READY_EVENT = "__keld_app_ready_data_v1";
const READY_QUERY = "__keld_page_ready_query_v1";
const PAGE_CALL_EVENT = "__keld_page_call_data_v1";
const PAGE_REFUSAL_EVENT = "__keld_page_refusal_data_v1";
const PAGE_UNANSWERED_EVENT = "__keld_page_unanswered_data_v1";
const PAGE_KEPT_EVENT = "__keld_page_kept_data_v1";
const PAGE_PROCESS_ENDED_EVENT = "__keld_page_process_ended_v1";
const CALLBACK_EVENT = "__keld_app_callback_data_v1";
const CALLBACK_RESULT = "__keld_page_callback_result_v1";
// The page is refused, before its message leaves, before the endpoint
// value (this text plus its tags, lengths and topic arguments) can overflow.
const MAX_LOCAL_TEXT = ENDPOINT_VALUE_LIMIT - 65_536;
// A quote, backslash or newline doubles when it is escaped. Bounds one call, and
// every call this page has open, below what the native queue can retain.
const MAX_PAGE_CALL_TEXT = 2 * ENDPOINT_VALUE_LIMIT + 448 * 1024;
// One maximum call is charged twice its text; smaller calls keep their room.
const MAX_RETAINED = 2 * MAX_PAGE_CALL_TEXT + 524_288;
const MAX_CALLBACK_TEXT = 2 * ENDPOINT_VALUE_LIMIT;
const MAX_KEYS = 256;
const MAX_KEY_TEXT = 65_535; // The endpoint codec writes a key length as u16.
const MAX_LOCAL_ARGUMENTS = 16; // Matches the native BoundedLocalArguments limit.
// draw.io keeps one unused `listenOnce` listener after every export, so kept listeners
// must not use up the slots for requests. They still share MAX_RETAINED with them.
const MAX_LISTENERS = 4_096;
// One less than the native queue's 64 records. A call gives up its place here while its
// function still runs, and the Host drops the record only after that function returns.
// A listener counts until it is in place.
const MAX_OPEN_CALLS = 63;
// Calls past that limit wait in the page, in order: a burst is backpressure, not an
// error. The wait is bounded like the one for deliveries, and by MAX_PAGE_CALL_TEXT.
const MAX_WAITING_CALLS = 4_096;
// Open calls keep room for their few callbacks, and waiting requests for their two,
// when every listener slot is taken.
const MAX_CALLBACKS =
  MAX_LISTENERS + 8 * MAX_OPEN_CALLS + 2 * MAX_WAITING_CALLS;
// The endpoint value nests every argument inside its argument array, which is level 1.
const MAX_LOCAL_DEPTH = 15;
const apply = Reflect.apply;
const ownKeys = Reflect.ownKeys;
const descriptor = Object.getOwnPropertyDescriptor;
const getPrototypeOf = Object.getPrototypeOf;
const ordinaryObjectPrototype = Object.prototype;
const dateGetTime = Date.prototype.getTime;
const mapSize = descriptor(Map.prototype, "size")?.get;
const setSize = descriptor(Set.prototype, "size")?.get;
const define = Object.defineProperty;
const freeze = Object.freeze;
const isArray = Array.isArray;
const stringify = JSON.stringify;
const parse = JSON.parse;
const encoder = new TextEncoder();
const encodeText = TextEncoder.prototype.encode;
const isWellFormed = (
  String.prototype as { isWellFormed?: (this: string) => boolean }
).isWellFormed;
// WebKit before 16.4 has no native scalar check. Keep the prior round trip there.
const decoder = isWellFormed
  ? undefined
  : new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });
const decodeText = TextDecoder.prototype.decode;
function refuse(detail: string): never {
  throw new Error("KELD-COMPAT-103: " + detail);
}
const later = setTimeout;
const toBase64 = btoa;
const fromBase64 = atob;
const charCodeAt = String.prototype.charCodeAt;
const fromCharCode = String.fromCharCode;
// WebKit has native conversions from macOS 15.2 on. The loops below them serve macOS 14.
const nativeToBase64 = (
  Uint8Array.prototype as { toBase64?: (this: Uint8Array) => string }
).toBase64;
const nativeFromBase64 = (
  Uint8Array as unknown as { fromBase64?: (text: string) => Uint8Array }
).fromBase64;
const NativeUint8Array = Uint8Array;
/** Encodes in 3-byte multiples, so the pieces concatenate without padding. */
function encodeBase64(bytes: Uint8Array): string {
  if (nativeToBase64) return apply(nativeToBase64, bytes, []);
  let text = "";
  for (let start = 0; start < bytes.length; start += 8_190) {
    const end = Math.min(start + 8_190, bytes.length);
    const units: number[] = [];
    for (let i = start; i < end; i++) units[i - start] = bytes[i]!;
    text += toBase64(apply(fromCharCode, undefined, units) as string);
  }
  return text;
}
function decodeBase64(text: string): Uint8Array {
  if (nativeFromBase64)
    return apply(nativeFromBase64, NativeUint8Array, [text]);
  const binary = fromBase64(text);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++)
    bytes[i] = apply(charCodeAt, binary, [i]) as number;
  return bytes;
}
function boundedText(value: string): number {
  if (value.length > MAX_LOCAL_TEXT)
    refuse("local crossing string exceeds " + MAX_LOCAL_TEXT + " bytes");
  if (isWellFormed && !apply(isWellFormed, value, []))
    refuse("local crossing contains invalid Unicode scalar data");
  const encoded = apply(encodeText, encoder, [value]) as Uint8Array;
  if (!isWellFormed && apply(decodeText, decoder, [encoded]) !== value)
    refuse("local crossing contains invalid Unicode scalar data");
  const bytes = encoded.byteLength;
  if (bytes > MAX_LOCAL_TEXT)
    refuse("local crossing string exceeds " + MAX_LOCAL_TEXT + " bytes");
  return bytes;
}
function method(value: unknown): value is Method {
  return typeof value === "string" && METHODS.includes(value as Method);
}
function frozenFacts(facts: PreloadFacts): {
  type: "renderer";
  versions: Readonly<Record<string, string>>;
} {
  const versions: Record<string, string> = Object.create(null);
  for (const key of Object.keys(facts.versions))
    define(versions, key, { value: facts.versions[key], enumerable: true });
  return freeze({ type: "renderer", versions: freeze(versions) });
}

/** The sole page handler carries untrusted copied values; it has no credential. */
export function installPage(facts: PreloadFacts): void {
  const w = window as RuntimeWindow;
  if (Object.hasOwn(w, "electron") || Object.hasOwn(w, "process"))
    refuse("page publication conflicts with an existing property");
  const dom = w.document; // Captured actual Document; never re-read a WindowProxy after navigation.
  const post = (text: string) =>
    dom.dispatchEvent(new CustomEvent(PAGE_CALL_EVENT, { detail: text }));
  const callbacks = new Map<number, Listener>();
  // How many calls hold each callback.
  const callbackOwners = new Map<number, number>();
  const functionIds = new WeakMap<Listener, number>();
  const calls = new Map<
    number,
    { ids: number[]; bytes: number; registers: boolean; failed?: Listener }
  >();
  // Listeners the page has registered or asked for.
  let listening = 0;
  // Calls that have ended and keep their callbacks: listeners and running watches.
  const kept = new Set<number>();
  // Calls that wait for a place among the MAX_OPEN_CALLS, oldest first.
  const waiting = new Map<number, string>();
  let sendingWaiting = false;
  let openText = 0,
    serial = 0,
    callbackSerial = 0,
    ready = false;
  // Electron's bridge works from the first page script on. Here the Host connects a
  // document in a round trip that a page script can win, so its calls wait, in order.
  dom.addEventListener(READY_EVENT, () => {
    ready = true;
    sendWaiting();
  });
  const releasePageCall = (call: number) => {
    const released = calls.get(call);
    if (!released) return;
    calls.delete(call);
    kept.delete(call);
    waiting.delete(call);
    openText -= released.bytes;
    if (released.registers) listening--;
    for (const id of released.ids) {
      const owners = callbackOwners.get(id)! - 1;
      if (owners > 0) callbackOwners.set(id, owners);
      else {
        callbackOwners.delete(id);
        callbacks.delete(id);
      }
    }
    sendWaiting();
  };
  // Posting can end a call at once, which comes back here: one loop sends them all.
  const sendWaiting = (): void => {
    if (sendingWaiting || !ready) return;
    sendingWaiting = true;
    try {
      for (const [call, text] of waiting) {
        if (calls.size - kept.size - waiting.size >= MAX_OPEN_CALLS) return;
        waiting.delete(call);
        post(text);
      }
    } finally {
      sendingWaiting = false;
    }
  };
  // A request ends in one of its callbacks. draw.io, for example, holds a save lock
  // that only they release, so a silent end or a throw would stop saving for good.
  // It runs in a task of its own. A callback that asks again at once would otherwise
  // keep the page from hearing that the next app process is ready.
  // The page's own data can throw anything, even a value that cannot be read.
  const fail = (failed: Listener, thrown: unknown): void => {
    let error = thrown;
    let message: unknown;
    try {
      message = (thrown as Error).message;
    } catch {
      message = undefined; // Answered below.
    }
    if (typeof message !== "string") {
      message = "KELD-COMPAT-103: the request's data could not be read";
      error = new Error(message as string);
    }
    later(() => apply(failed, undefined, [message, error]), 0);
  };
  dom.addEventListener(PAGE_UNANSWERED_EVENT, (event: Event) => {
    const call = calls.get((event as CustomEvent<number>).detail);
    if (!call?.failed) return;
    fail(
      call.failed,
      new Error(
        "KELD-COMPAT-103: the request ended without an answer, so it may or may not have run",
      ),
    );
    call.failed = undefined;
  });
  // A waiting request or message was meant for the process that ended, and the Host never
  // hands an open one to the next process. Without a process each is refused at once.
  dom.addEventListener(PAGE_PROCESS_ENDED_EVENT, () => {
    for (const [call, text] of waiting) {
      if (calls.get(call)!.registers) continue;
      waiting.delete(call);
      post(text);
    }
  });
  dom.addEventListener(PAGE_KEPT_EVENT, (event: Event) => {
    const call = (event as CustomEvent<number>).detail;
    if (!calls.has(call)) return;
    kept.add(call);
    sendWaiting();
  });
  function snapshot(values: unknown[], call: number, method: Method): string {
    let keys = 0,
      bytes = 0;
    const seen = new WeakSet<object>();
    const registers =
      method === "registerMsgListener" || method === "listenOnce";
    if (registers && listening >= MAX_LISTENERS)
      refuse("document callback-registration limit exhausted");
    if (waiting.size >= MAX_WAITING_CALLS)
      refuse("document unanswered-call limit exhausted");
    const owned: number[] = [];
    const newlyOwned: number[] = [];
    const chargeText = (value: string): number => {
      const size = boundedText(value);
      bytes += size;
      if (bytes > MAX_LOCAL_TEXT)
        refuse("local crossing data exceeds " + MAX_LOCAL_TEXT + " bytes");
      return size;
    };
    function copy(value: unknown, depth: number): Local {
      if (depth > MAX_LOCAL_DEPTH || ++keys > MAX_KEYS)
        refuse("local crossing depth/key bound exceeded");
      if (value === undefined) return { k: "undefined" };
      if (value === null || typeof value === "boolean") return value;
      if (typeof value === "number") {
        if (!Number.isFinite(value)) refuse("nonfinite local number");
        return value;
      }
      if (typeof value === "string") {
        chargeText(value);
        return value;
      }
      if (typeof value === "function") {
        const fn = value as Listener;
        const existing = functionIds.get(fn);
        if (existing !== undefined && callbacks.has(existing)) {
          if (!owned.includes(existing)) owned.push(existing);
          return { k: "callback", id: existing };
        }
        if (callbacks.size >= MAX_CALLBACKS || callbackSerial === 0xffffffff)
          refuse("local callback limit exhausted");
        const id = ++callbackSerial;
        callbacks.set(id, fn);
        functionIds.set(fn, id);
        owned.push(id);
        newlyOwned.push(id);
        return { k: "callback", id };
      }
      if (typeof value !== "object" || seen.has(value))
        refuse("unsupported or cyclic local crossing");
      seen.add(value);
      const names = ownKeys(value);
      if (names.length > MAX_KEYS - keys) refuse("local key bound exceeded");
      if (isArray(value)) {
        const length = descriptor(value, "length")?.value as unknown;
        if (
          typeof length !== "number" ||
          length > 256 ||
          names.some(
            (key) =>
              key !== "length" &&
              (typeof key !== "string" || !/^(0|[1-9][0-9]*)$/.test(key)),
          )
        )
          refuse("invalid local array");
        const result: Local[] = [];
        for (let i = 0; i < length; i++) {
          const d = descriptor(value, String(i));
          if (!d || !("value" in d)) refuse("sparse or accessor local array");
          result.push(copy(d.value, depth + 1));
        }
        return { k: "array", values: result };
      }
      const prototype = getPrototypeOf(value);
      if (prototype !== ordinaryObjectPrototype && prototype !== null)
        refuse("unsupported local object prototype");
      // Replacing a Map's prototype does not remove its internal slots.
      // Probe built-in brands through captured native methods, never user getters.
      const hasBrand = (probe: (...args: unknown[]) => unknown): boolean => {
        try {
          apply(probe, value, []);
          return true;
        } catch {
          return false;
        }
      };
      if (
        hasBrand(dateGetTime) ||
        (mapSize !== undefined && hasBrand(mapSize)) ||
        (setSize !== undefined && hasBrand(setSize))
      )
        refuse("unsupported local object brand");
      const entries: [string, Local][] = [];
      for (const key of names) {
        if (
          typeof key !== "string" ||
          key === "__proto__" ||
          key === "constructor" ||
          key === "prototype"
        )
          refuse("unsupported local key");
        if (++keys > MAX_KEYS) refuse("local key bound exceeded");
        if (chargeText(key) > MAX_KEY_TEXT)
          refuse("local crossing key exceeds " + MAX_KEY_TEXT + " bytes");
        const d = descriptor(value, key);
        if (!d || !("value" in d)) refuse("local accessors are unsupported");
        entries.push([key, copy(d.value, depth + 1)]);
      }
      return { k: "object", entries };
    }
    try {
      const args = values.map((value) => copy(value, 1));
      const text = stringify({ v: 1, kind: "call", call, method, args });
      const size = (apply(encodeText, encoder, [text]) as Uint8Array)
        .byteLength;
      if (size > MAX_PAGE_CALL_TEXT)
        refuse(
          "local crossing with its escapes exceeds " +
            MAX_PAGE_CALL_TEXT +
            " bytes",
        );
      if (size > MAX_PAGE_CALL_TEXT - openText)
        refuse(
          "unanswered local crossings together exceed " +
            MAX_PAGE_CALL_TEXT +
            " bytes",
        );
      calls.set(call, { ids: owned, bytes: size, registers });
      if (registers) listening++;
      for (const id of owned)
        callbackOwners.set(id, (callbackOwners.get(id) ?? 0) + 1);
      openText += size;
      return text;
    } catch (error) {
      for (const id of newlyOwned) callbacks.delete(id);
      throw error;
    }
  }
  const pageApi = Object.create(null) as Record<
    Method,
    (...args: unknown[]) => void
  >;
  for (const name of METHODS)
    define(pageApi, name, {
      enumerable: true,
      value: freeze((...args: unknown[]): void => {
        if (args.length > MAX_LOCAL_ARGUMENTS)
          refuse("local crossing argument count exceeded");
        if (serial === 0xffffffff) refuse("local call sequence exhausted");
        const call = ++serial;
        const failed =
          name === "request" && typeof args[2] === "function"
            ? (args[2] as Listener)
            : undefined;
        let text: string;
        try {
          text = snapshot(args, call, name);
        } catch (error) {
          if (!failed) throw error;
          fail(failed, error);
          return;
        }
        calls.get(call)!.failed = failed;
        waiting.set(call, text);
        sendWaiting();
      }),
    });
  dom.addEventListener(PAGE_REFUSAL_EVENT, (event: Event) => {
    const call = (event as CustomEvent<unknown>).detail;
    if (typeof call === "number") releasePageCall(call);
  });
  dom.addEventListener(CALLBACK_EVENT, (event: Event) => {
    const text = (event as CustomEvent<unknown>).detail;
    if (typeof text !== "string" || text.length > MAX_CALLBACK_TEXT) return;
    let response: { id: number; ok: boolean; message?: string } | undefined;
    try {
      const data = parse(text) as { id: number; payload: unknown };
      const fn = callbacks.get(data.id);
      if (!fn || typeof data.payload !== "string") return;
      const args = decodeEndpointArguments(decodeBase64(data.payload));
      try {
        apply(fn, undefined, args);
        response = { id: data.id, ok: true };
      } catch {
        response = { id: data.id, ok: false, message: "page callback threw" };
      }
    } catch {
      return;
    }
    if (response)
      dom.dispatchEvent(
        new CustomEvent(CALLBACK_RESULT, { detail: stringify(response) }),
      );
  });
  define(w, "electron", {
    value: freeze(pageApi),
    enumerable: true,
    writable: false,
    configurable: false,
  });
  define(w, "process", {
    value: frozenFacts(facts),
    enumerable: true,
    writable: false,
    configurable: false,
  });
  dom.dispatchEvent(new CustomEvent(READY_QUERY));
}

/** Application-world runtime. The only executable argument is the native-authenticated image. */
export function installApp(
  facts: PreloadFacts,
  original: (
    require: (name: string) => unknown,
    process: object,
    exports: object,
    module: object,
    Buffer: unknown,
    global: unknown,
    setImmediate: unknown,
    clearImmediate: unknown,
  ) => void,
): void {
  const w = window as RuntimeWindow;
  const dom = w.document;
  const native = w.webkit?.messageHandlers?.__keld_app_world;
  if (!native || typeof native.postMessage !== "function")
    refuse("isolated native app port is unavailable");
  let credential: string | undefined,
    ready = false,
    processEnded = false,
    message = 0,
    charged = 0;
  let registry: Record<Method, Listener> | undefined;
  let processPublished = false,
    nativeRegistered = false;
  const listeners = new Map<string, Row[]>();
  const callbackProxies = new Map<number, Listener>();
  const callProxies = new Map<number, Set<number>>();
  const localCharges = new Map<number, number>();
  const watchCharges = new Map<number, number>();
  let copyingCall: number | undefined;
  /** Tells the page that no response can reach this call. Precedes its release. */
  function keepCall(call: number): void {
    dom.dispatchEvent(new CustomEvent(PAGE_KEPT_EVENT, { detail: call }));
  }
  function endUnanswered(call: number): void {
    dom.dispatchEvent(new CustomEvent(PAGE_UNANSWERED_EVENT, { detail: call }));
  }
  function releaseCall(call: number): void {
    const ids = callProxies.get(call);
    callProxies.delete(call);
    if (ids)
      for (const id of ids)
        if (![...callProxies.values()].some((owned) => owned.has(id)))
          callbackProxies.delete(id);
    dom.dispatchEvent(new CustomEvent(PAGE_REFUSAL_EVENT, { detail: call }));
  }
  const requests = new Map<
    number,
    {
      call: number;
      bytes: number;
      active: boolean;
      message: number;
      watchPath?: string;
      watchListener?: Listener;
      watchStopped?: boolean;
      unwatchPath?: string;
    }
  >();
  const watches = new Map<string, number>();
  const activeWatches = new Set<string>();
  // The unchanged original preload overwrites fileChangedListeners[path]
  // *before* the Host acknowledges watchFile. Store one stable dispatcher per
  // path so a refused replacement cannot silently replace the last accepted
  // page callback. Only an acknowledged request changes its current target.
  const watchRoutes = new Map<
    string,
    { dispatch: Listener; accepted?: Listener }
  >();
  function routeWatch(path: string): Listener {
    let route = watchRoutes.get(path);
    if (!route) {
      if (watchRoutes.size >= 64)
        refuse("document watch dispatcher limit exhausted");
      const created: { dispatch: Listener; accepted?: Listener } = {
        dispatch: (...args: unknown[]) => {
          if (!created.accepted)
            refuse("file watch has no acknowledged callback");
          apply(created.accepted, undefined, args);
        },
      };
      watchRoutes.set(path, created);
      route = created;
    }
    return route.dispatch;
  }
  // This releases the bridge's own route, not the original preload's private
  // fileChangedListeners[path]. The unchanged original retains those entries
  // until document teardown; whole-document retention is a separate native
  // Source/memory acceptance obligation, not proven by this local map bound.
  function retireIdleWatchRoute(path: string): void {
    const route = watchRoutes.get(path);
    if (
      route?.accepted ||
      [...requests.values()].some((req) => req.watchPath === path)
    )
      return;
    watchRoutes.delete(path);
  }
  let invoking:
    | {
        call: number;
        bytes: number;
        watch: boolean;
        watchBytes: number;
        watchListener?: Listener;
      }
    | undefined;
  function retireUnownedWatch(call: number): void {
    // The prior original listener no longer owns this path. A still-pending
    // response, however, must retain its own callbacks until it completes.
    if (
      [...watches.values()].includes(call) ||
      [...requests.values()].some((request) => request.call === call)
    )
      return;
    const bytes = watchCharges.get(call);
    if (bytes === undefined) return;
    watchCharges.delete(call);
    charged -= bytes;
    releaseCall(call);
  }
  /** No response can reach this request any more, so its call's callbacks and
   * bytes go back to the page. Returns the call once nothing holds it. The original preload's own maps stay untouched. */
  function retireRequest(id: number): number | undefined {
    const request = requests.get(id);
    if (!request) return undefined;
    request.active = false;
    requests.delete(id);
    charged -= request.bytes;
    const owned = callProxies.has(request.call);
    if (request.watchPath !== undefined) {
      retireIdleWatchRoute(request.watchPath);
      retireUnownedWatch(request.call);
    } else {
      releaseCall(request.call);
    }
    return owned && !callProxies.has(request.call) ? request.call : undefined;
  }
  const post = (value: unknown) => native.postMessage(stringify(value));
  function reserve(bytes: number): void {
    if (bytes > MAX_RETAINED - charged)
      refuse(
        "document retention limit exhausted; explicitly close or reload this document to reclaim retained state",
      );
    charged += bytes;
  }
  function listenerCount(): number {
    let count = 0;
    for (const rows of listeners.values()) count += rows.length;
    return count;
  }
  const ipcRenderer: IpcRendererFacade = {
    send(topic: string, ...args: unknown[]): void {
      if (!credential || !ready)
        refuse("current document app binding or Bun role unavailable");
      if (typeof topic !== "string" || encoder.encode(topic).length > 256)
        refuse("invalid literal IPC topic");
      const payload = encodeEndpointArguments(args);
      if (message === 0xffffffff) refuse("named send sequence exhausted");
      // Observe original bookkeeping after it was created by the unchanged Function.
      if (invoking && topic === "rendererReq") {
        const value = args[0] as {
          reqId?: unknown;
          action?: unknown;
          path?: unknown;
        };
        if (typeof value?.reqId !== "number" || !Number.isInteger(value.reqId))
          refuse("original request did not assign an id");
        requests.set(value.reqId, {
          call: invoking.call,
          bytes: invoking.bytes,
          active: true,
          message: message + 1,
          watchPath:
            invoking.watch && typeof value.path === "string"
              ? value.path
              : undefined,
          watchListener: invoking.watchListener,
          unwatchPath:
            value.action === "unwatchFile" && typeof value.path === "string"
              ? value.path
              : undefined,
        });
        if (invoking.watch && typeof value.path === "string") {
          watchCharges.set(invoking.call, invoking.watchBytes);
          // Keep the acknowledged watcher until the replacement succeeds.
          // Denied registration must not displace its retained callback.
        }
      }
      post({
        v: 2,
        kind: "send",
        document: credential,
        message: ++message,
        channel: topic,
        payload: encodeBase64(payload),
      });
    },
    on(topic: string, fn: Listener) {
      add(topic, fn, false);
      return ipcRenderer;
    },
    addListener(topic: string, fn: Listener) {
      add(topic, fn, false);
      return ipcRenderer;
    },
    once(topic: string, fn: Listener) {
      add(topic, fn, true);
      return ipcRenderer;
    },
    off(topic: string, fn: Listener) {
      remove(topic, (row) => row.fn === fn);
      return ipcRenderer;
    },
    removeListener(topic: string, fn: Listener) {
      remove(topic, (row) => row.fn === fn);
      return ipcRenderer;
    },
    removeAllListeners(topic?: string) {
      if (topic === undefined) listeners.clear();
      else listeners.delete(topic);
      return ipcRenderer;
    },
  };
  function add(topic: string, fn: Listener, once: boolean): void {
    if (
      typeof topic !== "string" ||
      typeof fn !== "function" ||
      // The page keeps to MAX_LISTENERS; the original preload adds its own few.
      listenerCount() >= MAX_LISTENERS + 64
    )
      refuse("bounded renderer listener registration refused");
    const rows = listeners.get(topic) ?? [];
    rows.push({ fn, once, call: invoking?.call });
    listeners.set(topic, rows);
  }
  function remove(topic: string, matches: (row: Row) => boolean): void {
    const rows = listeners.get(topic);
    if (!rows) return;
    for (let i = rows.length - 1; i >= 0; i--)
      if (matches(rows[i]!)) {
        rows.splice(i, 1);
        break;
      }
    if (!rows.length) listeners.delete(topic);
  }
  function revive(
    value: Local,
    depth = 1,
    state = { keys: 0, bytes: 0 },
  ): unknown {
    if (depth > 16 || ++state.keys > 256)
      refuse("local argument graph bound exceeded");
    if (
      value === null ||
      typeof value === "boolean" ||
      typeof value === "number"
    )
      return value;
    if (typeof value === "string") {
      state.bytes += boundedText(value);
      if (state.bytes > MAX_LOCAL_TEXT) refuse("local byte bound exceeded");
      return value;
    }
    if (!value || typeof value !== "object") refuse("malformed local argument");
    if (value.k === "undefined") return undefined;
    if (value.k === "callback") {
      if (!Number.isInteger(value.id) || value.id <= 0)
        refuse("invalid local callback slot");
      if (copyingCall !== undefined)
        callProxies.get(copyingCall)?.add(value.id);
      const existing = callbackProxies.get(value.id);
      if (existing) return existing;
      if (callbackProxies.size >= MAX_CALLBACKS)
        refuse("local callback slot limit exhausted");
      const callback: Listener = (...args: unknown[]) => {
        const payload = encodeBase64(encodeEndpointArguments(args));
        let result: { id: number; ok: boolean; message?: string } | undefined;
        const receive = (event: Event) => {
          const text = (event as CustomEvent<unknown>).detail;
          if (typeof text !== "string" || text.length > 2_048) return;
          try {
            const data = parse(text) as typeof result;
            if (data?.id === value.id) result = data;
          } catch {
            return;
          }
        };
        dom.addEventListener(CALLBACK_RESULT, receive);
        try {
          dom.dispatchEvent(
            new CustomEvent(CALLBACK_EVENT, {
              detail: stringify({ id: value.id, payload }),
            }),
          );
        } finally {
          dom.removeEventListener(CALLBACK_RESULT, receive);
        }
        if (!result?.ok)
          throw new Error(
            result?.message ??
              "KELD-COMPAT-103: page callback did not complete",
          );
      };
      callbackProxies.set(value.id, callback);
      return callback;
    }
    if (value.k === "array") {
      if (value.values.length > 256) refuse("local array bound exceeded");
      return value.values.map((item) => revive(item, depth + 1, state));
    }
    if (value.k === "object") {
      const result: Record<string, unknown> = {};
      for (const [key, item] of value.entries) {
        if (
          ++state.keys > 256 ||
          key === "__proto__" ||
          key === "constructor" ||
          key === "prototype"
        )
          refuse("local key refused");
        state.bytes += boundedText(key);
        if (state.bytes > MAX_LOCAL_TEXT) refuse("local byte bound exceeded");
        define(result, key, {
          value: revive(item, depth + 1, state),
          enumerable: true,
          writable: true,
          configurable: true,
        });
      }
      return result;
    }
    refuse("unknown local value tag");
  }
  const contextBridge = {
    exposeInMainWorld(key: string, api: unknown): void {
      if (key === "process") {
        const value = api as { type?: unknown; versions?: unknown };
        if (
          processPublished ||
          value?.type !== "renderer" ||
          value.versions !== process.versions
        )
          refuse("original process publication mismatched canonical facts");
        processPublished = true;
        return;
      }
      if (key !== "electron" || registry || !api || typeof api !== "object")
        refuse("only one exact original electron registration is admitted");
      const names = ownKeys(api);
      if (names.length !== 4 || names.some((name) => !method(name)))
        refuse("original electron registry shape mismatch");
      const own = Object.create(null) as Record<Method, Listener>;
      for (const name of METHODS) {
        const d = descriptor(api, name);
        if (!d || !("value" in d) || typeof d.value !== "function")
          refuse("original method was not a Function");
        own[name] = d.value;
      }
      registry = freeze(own);
    },
  };
  const unsupported = (): never =>
    refuse("renderer member is outside the approved first-proof subset");
  const unavailable = new Proxy(freeze({}), { get: unsupported });
  const electron = freeze({
    contextBridge: freeze(contextBridge),
    ipcRenderer: freeze(ipcRenderer),
    crashReporter: unavailable,
    nativeImage: unavailable,
    sharedTexture: unavailable,
    webFrame: unavailable,
    webUtils: unavailable,
  });
  // These named sandbox module entries are bounded pure-JS objects, with unsupported operations explicit.
  const events = freeze({
    EventEmitter: class {
      constructor() {
        unsupported();
      }
    },
  });
  const timers = freeze({
    setTimeout: unsupported,
    setInterval: unsupported,
    setImmediate: unsupported,
    clearTimeout: unsupported,
    clearInterval: unsupported,
    clearImmediate: unsupported,
  });
  const url = freeze({ URL, URLSearchParams });
  const modules = new Map<string, unknown>([
    ["electron", electron],
    ["electron/common", electron],
    ["electron/renderer", electron],
    ["events", events],
    ["node:events", events],
    ["timers", timers],
    ["node:timers", timers],
    ["url", url],
    ["node:url", url],
  ]);
  const require = (name: string): unknown => {
    if (!modules.has(name)) throw new Error("module not found: " + name);
    return modules.get(name);
  };
  const process = freeze({
    ...frozenFacts(facts),
    sandboxed: true,
    contextIsolated: true,
    argv: freeze([...facts.argv]),
    env: freeze(Object.create(null)),
  });
  dom.addEventListener(PAGE_CALL_EVENT, (event: Event) => {
    const text = (event as CustomEvent<unknown>).detail;
    if (typeof text !== "string" || text.length > MAX_PAGE_CALL_TEXT) return;
    let data: NativeCall & { v?: unknown; kind?: unknown };
    try {
      data = parse(text) as typeof data;
    } catch {
      return;
    }
    if (
      !data ||
      data.v !== 1 ||
      data.kind !== "call" ||
      !method(data.method) ||
      !Number.isInteger(data.call) ||
      data.call <= 0 ||
      !isArray(data.args)
    )
      return;
    const registers =
      data.method === "registerMsgListener" || data.method === "listenOnce";
    const early =
      !credential || !registry || !processPublished || !nativeRegistered;
    if (early || (processEnded && !registers)) {
      console.error(
        early
          ? "KELD-COMPAT-103: early page request refused without retention"
          : "KELD-COMPAT-103: page request refused because the app process has ended",
      );
      endUnanswered(data.call);
      dom.dispatchEvent(
        new CustomEvent(PAGE_REFUSAL_EVENT, { detail: data.call }),
      );
      return;
    }
    // DOM data is untrusted. The private credential is appended only here and
    // never put into a page/DOM event or used as a page-function identity.
    post({
      v: 1,
      kind: "call",
      document: credential,
      call: data.call,
      method: data.method,
      args: data.args,
    });
  });
  // The page may call once the Host has this document's registration and an app
  // process serves it. The Host cancels an earlier send, which has no receiver.
  let connected = false;
  const connect = () => {
    if (connected || !nativeRegistered || !ready) return;
    connected = true;
    dom.dispatchEvent(new CustomEvent(READY_EVENT));
  };
  dom.addEventListener(READY_QUERY, () => {
    if (connected) dom.dispatchEvent(new CustomEvent(READY_EVENT));
  });
  w.__keldAppNativeRefusal = (document, call) => {
    if (document !== credential) return;
    console.error(
      "KELD-COMPAT-103: the Host refused a page request; if a permission is missing, the application log names it",
    );
    endUnanswered(call);
    dom.dispatchEvent(new CustomEvent(PAGE_REFUSAL_EVENT, { detail: call }));
  };
  w.__keldAppNativeRegistered = (document) => {
    if (document === credential && credential && registry && processPublished) {
      nativeRegistered = true;
      connect();
    }
  };
  // The Host sends its messages as text, and app code can replace JSON.parse.
  w.__keldAppParse = parse;
  w.__keldAppTryBind = () => post({ v: 2, kind: "bind" });
  w.__keldAppNativeBind = (value) => {
    if (
      credential !== undefined ||
      value.document !== w.__keldHostDocumentCredential ||
      !registry ||
      !processPublished ||
      typeof value.document !== "string" ||
      !/^[0-9a-f]{32}$/.test(value.document)
    )
      return;
    credential = value.document;
    ready = value.ready === true;
    // Registration is world/native authenticated and document-bound only now.
    post({ v: 1, kind: "registered", document: credential, methods: METHODS });
  };
  w.__keldAppRouteState = (document, value) => {
    if (!credential || document !== credential) return;
    ready = value === true;
    // Not "!ready": at the first start the Host serves calls before it says so here.
    processEnded = !ready;
    connect();
    if (!ready) {
      // First, so that no place given up below sends one of them.
      dom.dispatchEvent(new CustomEvent(PAGE_PROCESS_ENDED_EVENT));
      activeWatches.clear();
      for (const [id, request] of [...requests]) {
        endUnanswered(request.call);
        retireRequest(id);
      }
      // The app process that watched these files is gone, so no event can reach
      // their callbacks. The page watches again through the next process.
      for (const [path, call] of [...watches]) {
        watches.delete(path);
        const route = watchRoutes.get(path);
        if (route) route.accepted = undefined;
        retireIdleWatchRoute(path);
        retireUnownedWatch(call);
      }
    }
  };
  w.__keldAppNativeTerminal = (value) => {
    if (value.document !== credential) return;
    let matchedLiveRequest = false;
    let releasedCall: number | undefined;
    // Only the Host's route state says that no app process serves this page. A
    // late result can name a process whose successor is already connected.
    if (value.disposition.status !== "consumed") {
      for (const [id, record] of requests) {
        if (record.message !== value.message) continue;
        matchedLiveRequest = true;
        endUnanswered(record.call);
        releasedCall = retireRequest(id);
        break;
      }
    }
    // A stale, foreign or duplicate terminal has no matching live Send.
    // It must not look like a second refusal delivered to the caller.
    if (value.disposition.status === "refused" && matchedLiveRequest)
      console.error(
        (value.disposition.code ?? "KELD-COMPAT-103") +
          ": " +
          (value.disposition.message ?? "one-way send refused"),
      );
    // A terminal one-way result never fabricates mainResp or deletes original maps.
    // Only the private WebKit evaluation can observe this local copy's release.
    return releasedCall;
  };
  w.__keldAppNativeCall = (call) => {
    if (
      !credential ||
      call.document !== credential ||
      !registry ||
      !nativeRegistered ||
      !method(call.method)
    )
      return;
    let reserved = 0,
      entered = false;
    let attemptedWatchPath: string | undefined;
    try {
      const ids = new Set<number>();
      let censusNodes = 0;
      const census = (value: Local, depth = 1): void => {
        if (depth > 16 || ++censusNodes > 256)
          refuse("local admission graph bound exceeded");
        if (!value || typeof value !== "object") return;
        if (value.k === "callback") ids.add(value.id);
        else if (value.k === "array") {
          if (!isArray(value.values) || value.values.length > 256)
            refuse("local array admission refused");
          for (const child of value.values) census(child, depth + 1);
        } else if (value.k === "object") {
          if (!isArray(value.entries) || value.entries.length > 256)
            refuse("local object admission refused");
          for (const pair of value.entries) {
            if (
              !isArray(pair) ||
              pair.length !== 2 ||
              typeof pair[0] !== "string"
            )
              refuse("invalid local data pair");
            if (++censusNodes > 256)
              refuse("local key admission bound exceeded");
            census(pair[1], depth + 1);
          }
        }
      };
      for (const value of call.args) census(value);
      const bytes = stringify(call.args).length * 2 + ids.size * 2_048 + 1_024;
      const local =
        call.method === "registerMsgListener" || call.method === "listenOnce";
      const first = call.args[0];
      const watch =
        call.method === "request" &&
        first !== null &&
        typeof first === "object" &&
        first.k === "object" &&
        first.entries.some(
          ([key, value]) => key === "action" && value === "watchFile",
        );
      const extra = watch ? 1_024 : 0;
      reserve(bytes + extra);
      reserved = bytes + extra;
      if (callProxies.size >= MAX_CALLBACKS + MAX_OPEN_CALLS)
        refuse("document registration limit exhausted");
      callProxies.set(call.call, new Set());
      copyingCall = call.call;
      const state = { keys: 0, bytes: 0 };
      const args = call.args.map((value) => revive(value, 1, state));
      copyingCall = undefined;
      let watchListener: Listener | undefined;
      if (watch) {
        const request = args[0] as {
          path?: unknown;
          listener?: unknown;
        };
        if (
          typeof request?.path !== "string" ||
          request.path === "" ||
          typeof request.listener !== "function"
        )
          refuse("original watch requires a path and callback");
        watchListener = request.listener as Listener;
        attemptedWatchPath = request.path;
        // The original will store this dispatcher and delete msg.listener.
        // The actual page proxy remains private until Host success commits it.
        request.listener = routeWatch(request.path);
      }
      invoking = {
        call: call.call,
        bytes: watch ? 1_024 : bytes,
        watch,
        watchBytes: bytes,
        watchListener,
      };
      entered = true;
      if (local) localCharges.set(call.call, bytes);
      apply(registry[call.method], undefined, args);
      if (call.method === "sendMessage") {
        charged -= bytes;
        releaseCall(call.call);
      }
    } catch (error) {
      // Only a pending native request or acknowledged watch can retain a
      // failed original call. A partially installed local listener cannot.
      const pending =
        [...requests.values()].some((request) => request.call === call.call) ||
        [...watches.values()].includes(call.call);
      if (!entered || !pending) {
        for (const [topic, rows] of listeners) {
          const otherCalls = rows.filter((row) => row.call !== call.call);
          if (otherCalls.length) listeners.set(topic, otherCalls);
          else listeners.delete(topic);
        }
        charged -= reserved;
        localCharges.delete(call.call);
        watchCharges.delete(call.call);
        if (attemptedWatchPath) retireIdleWatchRoute(attemptedWatchPath);
        // releaseCall removes only this call's unshared callback proxies and
        // signals the page to release its matching callback registration.
        endUnanswered(call.call);
        releaseCall(call.call);
      }
      console.error("KELD-COMPAT-103: original preload call refused", error);
    } finally {
      copyingCall = undefined;
      invoking = undefined;
      post({
        v: 1,
        kind: "call-finished",
        document: credential,
        call: call.call,
      });
      // After the Host has the end of this call, so the page cannot overrun its queue.
      if (localCharges.has(call.call)) keepCall(call.call);
    }
  };
  w.__keldAppNativeEvent = (event) => {
    if (!credential || event.document !== credential) return;
    if (!ready) {
      post({
        v: 2,
        kind: "consumed",
        document: credential,
        delivery: event.delivery,
        disposition: {
          status: "refused",
          code: "KELD-COMPAT-103",
          message: "current renderer route is unavailable",
        },
      });
      return;
    }
    let disposition: {
      status: "consumed" | "no-listener" | "refused";
      code?: string;
      message?: string;
    } = { status: "no-listener" };
    let settleTerminalResponse: (() => void) | undefined;
    try {
      const topic = event.channel;
      const args = decodeEndpointArguments(decodeBase64(event.payload));
      if (topic === "mainResp") {
        const response = args[0] as { reqId?: unknown; error?: unknown };
        const id = response?.reqId;
        const request = typeof id === "number" ? requests.get(id) : undefined;
        if (typeof id !== "number" || !request?.active)
          refuse("response belongs to an absent or retired original request");
        if (!response.error && request.watchPath && !request.watchStopped) {
          // Host success is irreversible. Commit the acknowledged event owner
          // before invoking the original response callback, which may throw.
          // Its separate request callback remains held if the original does
          // not finish, but it cannot keep the previous watch in charge.
          activeWatches.add(request.watchPath);
          const previous = watches.get(request.watchPath);
          if (previous === undefined || previous < request.call) {
            const route = watchRoutes.get(request.watchPath);
            if (!route || !request.watchListener)
              refuse("acknowledged watch is missing its original listener");
            route.accepted = request.watchListener;
            watches.set(request.watchPath, request.call);
            if (previous !== undefined) retireUnownedWatch(previous);
          }
        }
        const path = request.unwatchPath;
        if (!response.error && path) {
          // Capture the admitted Host acknowledgment before user callbacks can
          // throw or mutate their arguments. They own delivery, not the stop.
          settleTerminalResponse = () => {
            if (requests.get(id) !== request) return;
            requests.delete(id);
            charged -= request.bytes;
            const owner = watches.get(path);
            if (owner === undefined || owner < request.call) {
              activeWatches.delete(path);
              if (owner !== undefined) {
                watches.delete(path);
                retireUnownedWatch(owner);
              }
              const route = watchRoutes.get(path);
              if (route) {
                route.accepted = undefined;
                // A newer pending watch can still need the same dispatcher.
                retireIdleWatchRoute(path);
              }
            }
            // Keep earlier pending response callbacks until they settle,
            // without letting them reacquire acknowledged event delivery.
            for (const pending of requests.values())
              if (pending.watchPath === path && pending.call < request.call)
                pending.watchStopped = true;
            releaseCall(request.call);
          };
        } else if (
          response.error ||
          (!request.watchPath && !request.unwatchPath)
        ) {
          // A refused watch or stop changes no acknowledged event owner.
          // Settle this wrapper's request even if the original callback
          // throws, without touching the original preload's private map.
          settleTerminalResponse = () => {
            if (requests.get(id) === request) retireRequest(id);
          };
        }
      }
      if (topic === "fileChanged") {
        const response = args[0] as { path?: unknown };
        if (
          typeof response?.path !== "string" ||
          !activeWatches.has(response.path)
        )
          refuse("file event belongs to a retired or unacknowledged watch");
      }
      const rows = [...(listeners.get(topic) ?? [])];
      if (rows.length) {
        for (const row of rows) {
          if (row.once) remove(topic, (other) => other === row);
          try {
            apply(row.fn, undefined, [
              freeze({ sender: ipcRenderer, ports: freeze([]) }),
              ...args,
            ]);
          } finally {
            if (row.once && row.call !== undefined) {
              charged -= localCharges.get(row.call) ?? 0;
              localCharges.delete(row.call);
              releaseCall(row.call);
            }
          }
        }
        disposition = { status: "consumed" };
        if (topic === "mainResp" && !settleTerminalResponse) {
          const response = args[0] as { reqId?: unknown; error?: unknown };
          const req =
            typeof response?.reqId === "number"
              ? requests.get(response.reqId)
              : undefined;
          if (req && typeof response.reqId === "number") {
            requests.delete(response.reqId);
            charged -= req.bytes;
            if (req.watchPath) retireIdleWatchRoute(req.watchPath);
            if (req.watchPath) {
              retireUnownedWatch(req.call);
              if (watchCharges.has(req.call)) keepCall(req.call);
            } else if (![...watches.values()].includes(req.call))
              releaseCall(req.call);
          }
        }
      }
    } catch {
      disposition = {
        status: "refused",
        code: "KELD-COMPAT-103",
        message: "original handler threw",
      };
    } finally {
      settleTerminalResponse?.();
    }
    post({
      v: 2,
      kind: "consumed",
      document: credential,
      delivery: event.delivery,
      disposition,
    });
  };
  const exports = {};
  const module = { exports };
  try {
    original(
      require,
      process,
      exports,
      module,
      unsupported,
      globalThis,
      unsupported,
      unsupported,
    );
  } catch (error) {
    console.error("Unable to load preload script:", error);
  }
  if (registry && processPublished) w.__keldAppTryBind();
  else {
    // A failed preload never connects this page, so its waiting calls end here.
    connected = true;
    dom.dispatchEvent(new CustomEvent(READY_EVENT));
  }
}

// This factory is embedded in a native-owned closure and removed immediately.
Object.defineProperty(globalThis, "__keldOriginalPreloadRuntime", {
  value: Object.freeze({ installApp, installPage }),
  configurable: true,
});
