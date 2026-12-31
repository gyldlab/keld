/** Child-only mutations: the independent oracle is hook count plus exact fact. */
import { attachMirror } from "./mirror.ts";
import { WindowSource } from "./window-source.ts";
import { CompatSource } from "./compat-source.ts";
import { encodeWindowEvent } from "./window-codec.ts";
import { encodeCompatControlEvent } from "@keld/kipc/compat-control";
import {
  COMPAT_CONTROL_CHANNEL,
  decodeCallError,
  encodeCallError,
  linkError,
  nativeFacadeBootSelected,
  stateFreeze,
  stateMap,
  stateMapGet,
  stateMapSet,
  WorkerLink,
} from "@keld/kipc";
import type { WindowEvent } from "./types/wire.ts";
const mode = process.argv[2];
let state: (bytes: Uint8Array) => void = () => {
  throw new Error("missing applier");
};
let dispatch: () => void = () => {
  throw new Error("missing dispatcher");
};
let fact: WindowEvent | undefined;
const link = {
  stateFactCapacity: 2,
  setStateApplier(_channel: number, callback: typeof state) {
    state = callback;
  },
  onEvent(_channel: number, callback: () => void) {
    dispatch = callback;
  },
} as unknown as WorkerLink;
const source = new WindowSource((value) => {
  fact = value;
});

const bytes = encodeWindowEvent({
  variant: "Created",
  window: { id: 7, incarnation: 300n },
  state: {
    bounds: { x: -3, y: 4, width: 640, height: 480 },
    focused: true,
    maximized: false,
    full_screen: true,
  },
  pending_close: null,
});
const errMode = mode.startsWith("err-");
const errBytes = errMode ? encodeCallError("KELD-CORE-045", "denied") : bytes;
let decodedError: { code: string; message: string } | undefined;
const failing = mode.startsWith("failure-");
if (failing) bytes[0] = 0xff;
let hits = 0;
if (mode === "compat-record-custody") {
  const window = { id: 7, incarnation: 300n };
  const native_url =
    "keld-resource://0123456789abcdef0123456789abcdef/index.html";
  const windows = new WindowSource(() => {});
  attachMirror(link, windows);
  const windowState = state;
  const windowDispatch = dispatch;
  windowState(bytes);
  windowDispatch();
  const commit = (generation: number) => {
    windowState(
      encodeWindowEvent({
        variant: "NavigationCommitted",
        window,
        document_generation: generation,
        native_url,
      }),
    );
    windowDispatch();
  };
  commit(5);
  let consumers = 0;
  let releases = 0;
  const compat = new CompatSource(
    COMPAT_CONTROL_CHANNEL,
    windows,
    () => {
      consumers += 1;
      return { variant: "Consumed" };
    },
    () => {
      releases += 1;
    },
  );
  attachMirror(
    {
      ...link,
      onEventAfterRingRelease(_channel: number, callback: () => () => void) {
        dispatch = () => callback()();
      },
    } as unknown as WorkerLink,
    compat,
  );
  const bind = (navigation: number, webview = 1) =>
    encodeCompatControlEvent({
      variant: "DocumentBound",
      webview,
      navigation,
      window_id: window.id,
      window_incarnation: window.incarnation,
    });
  const retireA = encodeCompatControlEvent({
    variant: "DocumentRetired",
    webview: 1,
    navigation: 5,
  });
  if (compat.captureForWindow(window) !== undefined)
    throw new Error("unbound window selected");
  state(bind(5));
  dispatch();
  const capturedA = compat.captureForWindow(window);
  if (
    capturedA?.webview !== 1 ||
    capturedA.navigation !== 5 ||
    !capturedA.current()
  )
    throw new Error("positive native binding control failed");

  const original = Array.prototype[Symbol.iterator];
  const control = [42];
  let controlHits = 0;
  let escaped: object | undefined;
  let selected: ReturnType<CompatSource["captureForWindow"]>;
  let selectedCurrent: boolean;
  Array.prototype[Symbol.iterator] = function () {
    if (this === control) controlHits += 1;
    else {
      hits += 1;
      for (let i = 0; i < this.length; i++) {
        const value = this[i];
        if (
          value?.webview === 1 &&
          value.windowId === 7 &&
          value.incarnation === 300n &&
          value.navigation === 5
        )
          escaped = value;
      }
    }
    return Reflect.apply(original, this, []);
  };
  try {
    if (control[Symbol.iterator]().next().value !== 42)
      throw new Error("iterator control changed values");
    selected = compat.captureForWindow(window);
    selectedCurrent = selected?.current() === true;
  } finally {
    Array.prototype[Symbol.iterator] = original;
  }
  // If custody escaped, install a getter that preserves the genuine scalar.
  // Count only the calls during the actual attached state appliers.
  let stateHits = 0;
  let inState = false;
  if (escaped)
    Object.defineProperty(escaped, "windowId", {
      get() {
        if (inState) stateHits += 1;
        return window.id;
      },
    });
  const applyCompat = (payload: Uint8Array) => {
    inState = true;
    try {
      state(payload);
    } finally {
      inState = false;
    }
    dispatch();
  };
  applyCompat(retireA);
  const retirementHits = stateHits;
  if (
    windows.get(window)?.document?.current !== false ||
    capturedA.current() ||
    compat.captureForWindow(window) !== undefined
  )
    throw new Error("retirement failed");
  commit(6);
  applyCompat(bind(6));
  const rebindHits = stateHits - retirementHits;
  const capturedB = compat.captureForWindow(window);
  applyCompat(retireA);
  if (
    capturedB?.webview !== 1 ||
    capturedB.navigation !== 6 ||
    !capturedB.current() ||
    capturedA.current() ||
    windows.get(window)?.document?.generation !== 6 ||
    windows.get(window)?.document?.current !== true
  )
    throw new Error("rebind or stale retirement failed");
  applyCompat(bind(6, 2));
  if (compat.captureForWindow(window) !== undefined || capturedB.current())
    throw new Error("ambiguous native binding admitted");
  if (
    controlHits !== 1 ||
    selected?.webview !== 1 ||
    selected.navigation !== 5 ||
    !selectedCurrent ||
    escaped !== undefined ||
    hits !== 0 ||
    stateHits !== 0 ||
    consumers !== 0 ||
    releases !== 0
  )
    throw new Error(
      JSON.stringify({
        mode,
        controlHits,
        hits,
        escaped: escaped !== undefined,
        retirementHits,
        rebindHits,
        stateHits,
        consumers,
        releases,
      }),
    );
  console.log(JSON.stringify({ mode, hits, variant: "Created" }));
  process.exit(0);
}
if (mode.startsWith("navigation-iterator-")) {
  const window = { id: 7, incarnation: 300n };
  const native_url =
    "keld-resource://0123456789abcdef0123456789abcdef/index.html";
  const generation = 5;
  for (const variant of [
    "NavigationCommitted",
    "NavigationFinished",
    "DocumentRecovered",
  ] as const) {
    if (mode !== `navigation-iterator-${variant}`) continue;
    const delivered: WindowEvent[] = [];
    const current = new WindowSource((value) => delivered.push(value));
    attachMirror(link, current);
    state(bytes);
    dispatch();
    const committed = {
      variant: "NavigationCommitted",
      window,
      document_generation: generation,
      native_url,
    } as const;
    if (variant === "NavigationFinished") {
      state(encodeWindowEvent(committed));
      dispatch();
    }
    const event: WindowEvent =
      variant === "NavigationFinished"
        ? { variant, window, document_generation: generation }
        : { variant, window, document_generation: generation, native_url };
    const payload = encodeWindowEvent(event);
    const original = Array.prototype[Symbol.iterator];
    const before = delivered.length;
    const hookCount = hits;
    Array.prototype[Symbol.iterator] = function () {
      hits += 1;
      return Reflect.apply(original, this, []);
    };
    try {
      state(payload);
    } finally {
      Array.prototype[Symbol.iterator] = original;
    }
    const observed = current.get(window)?.document;
    if (
      hits !== hookCount ||
      delivered.length !== before ||
      observed?.generation !== generation ||
      observed.native_url !== native_url ||
      !observed.current ||
      observed.finished !== (variant !== "NavigationCommitted")
    )
      throw new Error(
        `navigation state phase: ${variant}; hook calls=${hits - hookCount}`,
      );
    dispatch();
    if (
      delivered.length !== before + 1 ||
      delivered[before]?.variant !== variant ||
      JSON.stringify(delivered[before], (_key, value) =>
        typeof value === "bigint" ? value.toString() : value,
      ) !==
        JSON.stringify(event, (_key, value) =>
          typeof value === "bigint" ? value.toString() : value,
        )
    )
      throw new Error(`navigation dispatch: ${variant}`);
  }
  console.log(JSON.stringify({ mode, hits, variant: "Created" }));
  process.exit(0);
}
if (mode === "document-own" || mode === "document-receipt") {
  const window = { id: 7, incarnation: 300n };
  const native_url =
    "keld-resource://0123456789abcdef0123456789abcdef/index.html";
  const focus = encodeWindowEvent({ variant: "Focus", window, focused: false });
  const close = encodeWindowEvent({
    variant: "CloseRequested",
    window,
    close_seq: 301n,
  });
  const committed = encodeWindowEvent({
    variant: "NavigationCommitted",
    window,
    document_generation: 5,
    native_url,
  });
  const delivered: WindowEvent[] = [];
  const current = new WindowSource((value) => delivered.push(value));
  attachMirror(link, current);
  state(bytes);
  dispatch();
  if (mode === "document-receipt") {
    state(close);
    dispatch();
  }
  const original = Object.getOwnPropertyDescriptor(
    Object.prototype,
    "document",
  );
  let observed: ReturnType<WindowSource["get"]>;
  Object.defineProperty(Object.prototype, "document", {
    configurable: true,
    get() {
      hits += 1;
      throw new Error("application document getter");
    },
  });
  try {
    if (mode === "document-own") {
      state(focus);
      observed = current.get(window);
      if (
        !observed ||
        observed.state.focused ||
        Object.getOwnPropertyDescriptor(observed, "document") !== undefined ||
        delivered.length !== 1
      )
        throw new Error("absent document changed during Focus");
      dispatch();
      state(close);
      dispatch();
    }
    const absentBefore = current.get(window);
    if (
      !current.acceptHostCloseReply(window, 300n) ||
      current.get(window) !== absentBefore ||
      absentBefore?.pending_close !== 301n
    )
      throw new Error("stale receipt changed absent-document snapshot");
    const receipt = current.acceptHostCloseReply(window, 301n);
    observed = current.get(window);
    if (
      !receipt ||
      observed?.pending_close !== null ||
      Object.getOwnPropertyDescriptor(observed, "document") !== undefined
    )
      throw new Error("absent document changed during close receipt");
    state(committed);
    dispatch();
    state(close);
    dispatch();
    const before = current.get(window);
    if (
      !current.acceptHostCloseReply(window, 300n) ||
      current.get(window) !== before ||
      before?.pending_close !== 301n
    )
      throw new Error("stale receipt changed the pending close");
    if (!current.acceptHostCloseReply(window, 301n))
      throw new Error("exact present-document receipt refused");
    observed = current.get(window);
    if (
      observed?.pending_close !== null ||
      observed.document?.generation !== 5 ||
      observed.document.native_url !== native_url ||
      !observed.document.current
    )
      throw new Error("present document lost during close receipt");
  } finally {
    if (original) Object.defineProperty(Object.prototype, "document", original);
    else delete (Object.prototype as { document?: unknown }).document;
  }
  if (
    hits !== 0 ||
    delivered[1]?.variant !==
      (mode === "document-own" ? "Focus" : "CloseRequested")
  )
    throw new Error(`document state hook calls=${hits}`);
  console.log(JSON.stringify({ mode, hits, variant: "Created" }));
  process.exit(0);
}
if (mode === "integer") {
  for (const variant of ["NavigationCommitted", "DocumentRecovered"] as const) {
    const current = new WindowSource(() => {});
    attachMirror(link, current);
    const document = encodeWindowEvent({
      variant,
      window: { id: 7, incarnation: 300n },
      document_generation: 5,
      native_url: "keld-resource://0123456789abcdef0123456789abcdef/index.html",
    });
    const original = Number.isInteger;
    Number.isInteger = (value: unknown) => {
      hits += 1;
      return original(value);
    };
    try {
      state(bytes);
      state(document);
    } finally {
      Number.isInteger = original;
    }
    const observed = current.get({ id: 7, incarnation: 300n })?.document;
    if (
      hits !== 0 ||
      observed?.generation !== 5 ||
      observed.current !== true ||
      observed.finished !== (variant === "DocumentRecovered")
    )
      throw new Error(JSON.stringify({ mode, variant, hits, observed }));
    dispatch();
    dispatch();
    for (const generation of [0, -1, 1.5, NaN, Infinity, 0x1_0000_0000]) {
      const invalid = new WindowSource(() => {});
      invalid.apply(invalid.decode(bytes));
      let refused: unknown;
      Number.isInteger = () => {
        hits += 1;
        return true;
      };
      try {
        invalid.apply({
          variant,
          window: { id: 7, incarnation: 300n },
          document_generation: generation,
          native_url:
            "keld-resource://0123456789abcdef0123456789abcdef/index.html",
        });
      } catch (error) {
        refused = error;
      } finally {
        Number.isInteger = original;
      }
      if (
        hits !== 0 ||
        !(refused instanceof Error) ||
        !refused.message.startsWith("KELD-IPC-005:")
      )
        throw new Error(
          `invalid generation admitted or invoked app: ${generation}`,
        );
    }
  }
  console.log(JSON.stringify({ mode, hits, variant: "Created" }));
  process.exit(0);
}
if (mode === "lifecycle-length") {
  const { mock } = await import("bun:test");
  const canonical = await import("@keld/kipc");
  await mock.module("@keld/kipc", () => ({
    ...canonical,
    WorkerLink: {
      open: async () => ({
        ...link,
        setCallHandler() {},
        onEnd() {},
        close() {},
      }),
    },
  }));
  if (nativeFacadeBootSelected)
    throw new Error("expected legacy launch selection");
  const { LifecycleLink } = await import("./link.ts");
  const session = await LifecycleLink.connect("controlled", {
    onReady() {},
    onLastWindowClosed() {},
    onLinkDead() {},
  });
  const prototype = Object.getPrototypeOf(Uint8Array.prototype);
  const descriptor = Object.getOwnPropertyDescriptor(prototype, "length")!;
  Object.defineProperty(prototype, "length", {
    ...descriptor,
    get() {
      hits += 1;
      return Reflect.apply(descriptor.get!, this, []);
    },
  });
  try {
    state(Uint8Array.of(0));
    state(Uint8Array.of(1));
  } finally {
    Object.defineProperty(prototype, "length", descriptor);
  }
  if (hits !== 0 || !session.consumeAppliedLastWindowClosed())
    throw new Error(`lifecycle state getter calls=${hits}`);
  console.log(JSON.stringify({ mode, hits, variant: "Created" }));
  process.exit(0);
}
if (mode === "public-copy-slot") {
  attachMirror(link, source);
  state(bytes);
  dispatch();
  state(
    encodeWindowEvent({
      variant: "Created",
      window: { id: 3, incarnation: 900n },
      state: {
        bounds: { x: 0, y: 0, width: 800, height: 600 },
        focused: false,
        maximized: false,
        full_screen: false,
      },
      pending_close: null,
    }),
  );
  dispatch();
  const original = Object.getOwnPropertyDescriptor(Array.prototype, "0");
  let snapshots: ReturnType<WindowSource["all"]> | undefined;
  Object.defineProperty(Array.prototype, "0", {
    configurable: true,
    set() {
      hits += 1;
    },
  });
  try {
    snapshots = source.all();
  } finally {
    if (original) Object.defineProperty(Array.prototype, "0", original);
    else delete Array.prototype[0];
  }
  const first = snapshots[0];
  const second = snapshots[1];
  const index = Object.getOwnPropertyDescriptor(snapshots, "0");
  const length = Object.getOwnPropertyDescriptor(snapshots, "length");
  if (
    hits !== 0 ||
    snapshots.length !== 2 ||
    first?.window.id !== 3 ||
    second?.window.id !== 7 ||
    first !== source.get({ id: 3, incarnation: 900n }) ||
    second !== source.get({ id: 7, incarnation: 300n }) ||
    Object.getPrototypeOf(snapshots) !== Array.prototype ||
    !Object.isFrozen(snapshots) ||
    index?.value !== first ||
    index.writable !== false ||
    index.enumerable !== true ||
    index.configurable !== false ||
    length?.value !== 2 ||
    length.writable !== false ||
    length.enumerable !== false ||
    length.configurable !== false
  )
    throw new Error(
      `public snapshot copy changed: count=${snapshots.length}; setterCalls=${hits}`,
    );
  console.log(JSON.stringify({ mode, hits, variant: "Created" }));
  process.exit(0);
}
if (mode === "native-primitives") {
  const nativeTarget = /\{\s*\[native code\]\s*\}/;
  const mapTarget = Reflect.apply(Function.prototype.toString, stateMapGet, []);
  if (stateFreeze !== Object.freeze || !nativeTarget.test(mapTarget))
    throw new Error(
      "snapshot operations must reuse captured native targets without JS return-forwarders",
    );
  const map = stateMap<number, unknown>();
  const value = { identity: 7 };
  stateMapSet(map, 7, value);
  stateMapSet(map, 8, undefined);
  stateMapSet(map, NaN, "nan");
  if (
    stateMapGet(map, 7) !== value ||
    stateMapGet(map, 8) !== undefined ||
    stateMapGet(map, 9) !== undefined ||
    stateMapGet(map, NaN) !== "nan"
  )
    throw new Error("native Map lookup changed values or key semantics");
  let wrongReceiver = false;
  try {
    stateMapGet({} as Map<number, unknown>, 7);
  } catch (error) {
    wrongReceiver = error instanceof TypeError;
  }
  if (!wrongReceiver) throw new Error("native Map brand error changed");
  const frozen = stateFreeze(value);
  const descriptor = Object.getOwnPropertyDescriptor(frozen, "identity");
  if (
    frozen !== value ||
    stateFreeze(7) !== 7 ||
    !Object.isFrozen(frozen) ||
    descriptor?.value !== 7 ||
    descriptor.writable !== false ||
    descriptor.enumerable !== true ||
    descriptor.configurable !== false
  )
    throw new Error(
      "native freeze changed identity, primitive return or descriptors",
    );
  console.log(JSON.stringify({ mode, hits, variant: "Created" }));
  process.exit(0);
}
if (mode === "view-custody") {
  const nativeUint8 = Uint8Array;
  const nativeInt32 = Int32Array;
  const sab = new SharedArrayBuffer(64 + 4096 + 65536);
  globalThis.Uint8Array = new Proxy(nativeUint8, {
    construct(target, args, newTarget) {
      if (args[0] === sab) hits += 1;
      return Reflect.construct(target, args, newTarget);
    },
  });
  globalThis.Int32Array = new Proxy(nativeInt32, {
    construct(target, args, newTarget) {
      if (args[0] === sab) hits += 1;
      return Reflect.construct(target, args, newTarget);
    },
  });
  // Only the real constructor's view ownership is exercised. The inert worker
  // supplies registration, and is never claimed as Worker/process acceptance.
  const Constructor = WorkerLink as unknown as new (
    ...args: unknown[]
  ) => WorkerLink;
  const owned = new Constructor(
    sab,
    { replyBytes: 4096, ringBytes: 65536, ringRecords: 2, table: undefined },
    { on() {} },
    undefined,
    undefined,
  );
  globalThis.Uint8Array = nativeUint8;
  globalThis.Int32Array = nativeInt32;
  if (hits !== 0 || owned.stateFactCapacity !== 2)
    throw new Error(`private shared views escaped: ${hits}`);
  console.log(JSON.stringify({ mode, hits, variant: "Created" }));
  process.exit(0);
}
if (
  mode === "escape-values" ||
  mode === "escape-clear" ||
  mode === "escape-iterator"
) {
  attachMirror(link, source);
  state(bytes);
  dispatch();
  let escaped: Map<number, unknown> | undefined;
  const originalValues = Map.prototype.values;
  const originalClear = Map.prototype.clear;
  if (mode === "escape-values") {
    Map.prototype.values = function () {
      escaped = this;
      return Reflect.apply(originalValues, this, []);
    };
    try {
      source.all();
    } finally {
      Map.prototype.values = originalValues;
    }
    if (escaped !== undefined) {
      const prior = source.get({ id: 7, incarnation: 300n })!;
      escaped.set(7, {
        ...prior,
        window: {
          id: 7,
          get incarnation() {
            hits += 1;
            return 300n;
          },
        },
      });
    }
    state(
      encodeWindowEvent({
        variant: "Focus",
        window: { id: 7, incarnation: 300n },
        focused: false,
      }),
    );
    dispatch();
  } else if (mode === "escape-iterator") {
    const prototype = Object.getPrototypeOf(new Map().values());
    const next = prototype.next;
    prototype.next = function () {
      hits += 1;
      return Reflect.apply(next, this, []);
    };
    try {
      source.all();
    } finally {
      prototype.next = next;
    }
  } else {
    Map.prototype.clear = function () {
      escaped = this;
      return Reflect.apply(originalClear, this, []);
    };
    try {
      source.end(linkError("KELD-IPC-022", "after drain"));
    } finally {
      Map.prototype.clear = originalClear;
    }
  }
  if (escaped !== undefined || hits !== 0)
    throw new Error(
      `private Source Map escaped: ${mode}; getter calls=${hits}`,
    );
  console.log(JSON.stringify({ mode, hits, variant: "Created" }));
  process.exit(0);
}
const hook = () => {
  hits += 1;
};
let restore: () => void;
if (mode === "push") {
  const original = Array.prototype.push;
  Array.prototype.push = function <T>(this: T[], ...values: T[]) {
    hook();
    return Reflect.apply(original, this, values);
  };
  restore = () => {
    Array.prototype.push = original;
  };
} else if (mode === "freeze") {
  const original = Object.freeze;
  Object.freeze = ((value: object) => {
    hook();
    return original(value);
  }) as typeof Object.freeze;
  restore = () => {
    Object.freeze = original;
  };
} else if (mode === "get") {
  const original = Map.prototype.get;
  Map.prototype.get = function (key: unknown) {
    hook();
    return Reflect.apply(original, this, [key]);
  };
  restore = () => {
    Map.prototype.get = original;
  };
} else if (mode === "iterator" || mode === "err-iterator") {
  const original = Array.prototype[Symbol.iterator];
  Array.prototype[Symbol.iterator] = function () {
    hook();
    return Reflect.apply(original, this, []);
  };
  restore = () => {
    Array.prototype[Symbol.iterator] = original;
  };
} else if (mode === "integer") {
  const original = Number.isInteger;
  Number.isInteger = (value: unknown) => {
    hook();
    return original(value);
  };
  restore = () => {
    Number.isInteger = original;
  };
} else if (mode === "bigint") {
  const original = BigInt;
  globalThis.BigInt = ((value: string | number | bigint | boolean) => {
    hook();
    return original(value);
  }) as BigIntConstructor;
  restore = () => {
    globalThis.BigInt = original;
  };
} else if (mode === "byteLength") {
  const proto = Object.getPrototypeOf(Uint8Array.prototype);
  const original = Object.getOwnPropertyDescriptor(proto, "byteLength")!;
  Object.defineProperty(proto, "byteLength", {
    ...original,
    get() {
      hook();
      return Reflect.apply(original.get!, this, []);
    },
  });
  restore = () => {
    Object.defineProperty(proto, "byteLength", original);
  };
} else if (mode === "brand") {
  Object.defineProperty(Uint8Array, Symbol.hasInstance, {
    configurable: true,
    value(value: unknown) {
      hook();
      return Reflect.apply(Function.prototype[Symbol.hasInstance], this, [
        value,
      ]);
    },
  });
  restore = () => {
    delete (Uint8Array as unknown as Record<symbol, unknown>)[
      Symbol.hasInstance
    ];
  };
} else if (mode === "failure-error") {
  const original = Error;
  globalThis.Error = new Proxy(original, {
    construct(target, args, newTarget) {
      hook();
      return Reflect.construct(target, args, newTarget);
    },
  });
  restore = () => {
    globalThis.Error = original;
  };
} else if (mode === "failure-define") {
  const original = Object.defineProperty;
  Object.defineProperty = ((
    ...args: Parameters<typeof Object.defineProperty>
  ) => {
    hook();
    return Reflect.apply(original, Object, args);
  }) as typeof Object.defineProperty;
  restore = () => {
    Object.defineProperty = original;
  };
} else if (mode === "failure-startsWith" || mode === "err-startsWith") {
  const original = String.prototype.startsWith;
  String.prototype.startsWith = function (...args) {
    hook();
    return Reflect.apply(original, this, args);
  };
  restore = () => {
    String.prototype.startsWith = original;
  };
} else if (mode === "err-subarray") {
  const original = Uint8Array.prototype.subarray;
  Uint8Array.prototype.subarray = function (...args) {
    hook();
    return Reflect.apply(original, this, args);
  };
  restore = () => {
    Uint8Array.prototype.subarray = original;
  };
} else if (mode === "err-length") {
  const prototype = Object.getPrototypeOf(Uint8Array.prototype);
  const descriptor = Object.getOwnPropertyDescriptor(prototype, "length")!;
  Object.defineProperty(prototype, "length", {
    ...descriptor,
    get() {
      hook();
      return Reflect.apply(descriptor.get!, this, []);
    },
  });
  restore = () => {
    Object.defineProperty(prototype, "length", descriptor);
  };
} else if (mode === "err-textdecoder") {
  const original = TextDecoder;
  globalThis.TextDecoder = new Proxy(original, {
    construct(target, args, newTarget) {
      hook();
      return Reflect.construct(target, args, newTarget);
    },
  });
  restore = () => {
    globalThis.TextDecoder = original;
  };
} else if (mode === "err-decode") {
  const original = TextDecoder.prototype.decode;
  TextDecoder.prototype.decode = function (...args) {
    hook();
    return Reflect.apply(original, this, args);
  };
  restore = () => {
    TextDecoder.prototype.decode = original;
  };
} else if (mode === "invocation") {
  const call = Function.prototype.call;
  const apply = Function.prototype.apply;
  const bind = Function.prototype.bind;
  Function.prototype.call = function (...args: unknown[]) {
    hook();
    return Reflect.apply(call, this, args);
  };
  Function.prototype.apply = function (...args: unknown[]) {
    hook();
    return Reflect.apply(apply, this, args);
  };
  Function.prototype.bind = function (...args: unknown[]) {
    hook();
    return Reflect.apply(bind, this, args);
  } as typeof Function.prototype.bind;
  restore = () => {
    Function.prototype.call = call;
    Function.prototype.apply = apply;
    Function.prototype.bind = bind;
  };
} else if (mode === "inherited-slot") {
  const original = Object.getOwnPropertyDescriptor(Array.prototype, "0");
  Object.defineProperty(Array.prototype, "0", {
    configurable: true,
    set() {
      hook();
    },
  });
  restore = () => {
    if (original) Object.defineProperty(Array.prototype, "0", original);
    else delete Array.prototype[0];
  };
} else throw new Error("unknown mutation");
let error: unknown;
try {
  if (errMode) decodedError = decodeCallError(errBytes);
  else {
    attachMirror(link, source);
    state(bytes);
  }
} catch (caught) {
  error = caught;
} finally {
  restore();
}
if (errMode) {
  if (error !== undefined) throw error;
  if (
    hits !== 0 ||
    decodedError?.code !== "KELD-CORE-045" ||
    decodedError.message !== "denied"
  )
    throw new Error(JSON.stringify({ mode, hits, decodedError }));
  console.log(JSON.stringify({ mode, hits, variant: "Created" }));
  process.exit(0);
}
if (failing) {
  if (
    hits !== 0 ||
    !(error instanceof Error) ||
    !error.message.startsWith("KELD-IPC-005:")
  )
    throw new Error(JSON.stringify({ mode, hits, error }));
  console.log(JSON.stringify({ mode, hits, variant: "rejected" }));
  process.exit(0);
}
dispatch();
if (error !== undefined) throw error;
if (
  hits !== 0 ||
  fact?.variant !== "Created" ||
  fact.window.id !== 7 ||
  fact.state.bounds.width !== 640
)
  throw new Error(JSON.stringify({ mode, hits, fact }));
console.log(JSON.stringify({ mode, hits, variant: fact.variant }));
