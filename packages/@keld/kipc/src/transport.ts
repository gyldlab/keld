// @keld/kipc-transport sha256:3491bc35e33f98036170c00ae324fd68692546d4e6566493362633ed53ad6620
/**
 * Canonical TypeScript kipc v2 app-link transport (KEL-136).
 *
 * Wire constants match `keld_ipc::{frame,lib}` — not reverse-engineered — and the channel ids
 * are generated from `keld_ipc::channel_table` into the region below (GH-508).
 * `keld create` embeds this file as `src/kipc-transport.ts`. `@keld/electron` imports
 * it. Do not add a second reader/writer/constant owner.
 *
 * Frame layout: 16-byte LE header, HELLO token is raw 32 bytes, payloads are postcard.
 *
 * GH-527 `WorkerLink` (end of file) moves the role's link into a transport
 * Worker whose entry is this same file; see that section for its contract.
 *
 * Line 1 is the transport stamp (#653): `bun run echo:generate` rewrites it after
 * any edit, and `keld create` restamps the copy it writes. `WorkerLink.open`
 * refuses a file whose stamp does not match its bytes.
 */

import {
  isMainThread,
  MessageChannel,
  MessagePort,
  parentPort,
  receiveMessageOnPort,
  Worker,
  workerData,
} from "node:worker_threads";

/** @internal Host-selected launch mode captured by the qualified native preload. */
export const nativeFacadeBootSelected =
  process.env.KELD_NATIVE_WINDOW_FACADE === "1";

/** @internal Trusted Host selection; metadata never grants a principal or Ready. */
declare const __KELD_RUNTIME_PROCESS_FACTS__: boolean;
export const runtimeProcessFactsSelected =
  typeof __KELD_RUNTIME_PROCESS_FACTS__ !== "undefined" &&
  __KELD_RUNTIME_PROCESS_FACTS__ === true;

// @generated-begin host-launch-facts: packages/@keld/kipc/scripts/echo-codegen.ts from
// packages/@keld/kipc/src/launch-facts.ts. Do not edit by hand.
/**
 * Closed, non-authority Host launch facts (GH-452; GH-1404 §4.5).
 *
 * This is the single JavaScript codec. echo-codegen embeds this module intact in
 * the standalone canonical transport. Installed bootstrap imports this same
 * source as a separately generated, exact-byte-checked module.
 */
import { isProxy as isLaunchFactsProxy } from "node:util/types";

// The qualified Host fixes this parse-time constant before application imports.
declare const __KELD_HOST_LAUNCH_FACTS__: unknown;

// The same Windows Host launch pins this literal before imports. It selects
// only bounded development schemas 1–3 and original-development 8; it grants no access.
declare const __KELD_WINDOWS_HOST__: boolean;
declare const __KELD_WINDOWS_DESKTOP_SNAPSHOT__: boolean;

/** @internal Captured by the canonical preload before any preprocessed app bundle. */
export const windowsHostSelected =
  typeof __KELD_WINDOWS_HOST__ === "boolean" && __KELD_WINDOWS_HOST__;

/** @internal Host-selected native capability; no environment or app setter. */
export const windowsDesktopSnapshotSelected =
  windowsHostSelected &&
  typeof __KELD_WINDOWS_DESKTOP_SNAPSHOT__ === "boolean" &&
  __KELD_WINDOWS_DESKTOP_SNAPSHOT__;

/** Exact retained Windows local-drive spelling; never normalize or probe it. */
function windowsDevelopmentRoot(value: string): boolean {
  return value.startsWith("\\\\?\\") && windowsDrivePath(value.slice(4));
}

function windowsDrivePath(value: string): boolean {
  if (
    value.length < 3 ||
    !/^[A-Za-z]$/.test(value.slice(0, 1)) ||
    value[1] !== ":" ||
    value[2] !== "\\"
  )
    return false;
  const tail = value.slice(3);
  return tail === "" || tail.split("\\").every(windowsPathComponent);
}

function windowsPathComponent(value: string): boolean {
  return (
    value !== "" &&
    value !== "." &&
    value !== ".." &&
    !/[\u0000-\u001f/:*?"<>|]/.test(value)
  );
}

/** Actual KnownFolder metadata may be redirected to a native UNC path. */
function windowsKnownFolderPath(value: string): boolean {
  const unc = value.startsWith("\\\\?\\UNC\\")
    ? value.slice(8)
    : value.startsWith("\\\\") && !value.startsWith("\\\\?\\")
      ? value.slice(2)
      : undefined;
  if (unc !== undefined) {
    const parts = unc.split("\\");
    return parts.length >= 2 && parts.every(windowsPathComponent);
  }
  return value.startsWith("\\\\?\\")
    ? windowsDrivePath(value.slice(4))
    : windowsDrivePath(value);
}

export interface DevelopmentHostLaunchFacts {
  readonly schema: 1 | 2 | 3 | 4 | 5;
  readonly kind: "development";
  readonly name: string;
  readonly root: string;
  readonly version?: string;
  readonly locale?: string;
  readonly singleInstance?: HostSingleInstanceFact;
  readonly originalResourcePolicy?: HostOriginalResourcePolicy;
  readonly paths?: Readonly<
    Partial<Record<"appData" | "userData" | "documents", string>>
  >;
}

/** A captured kernel-lock result; the descriptor and ownership stay with Host. */
export interface HostSingleInstanceFact {
  readonly verdict: "acquired" | "contended";
}

/** Prepared-source data; each native operation still needs its own Guard grant. */
export interface HostOriginalResourcePolicy {
  readonly contract: "gh473-original-editor-offline/v1";
  readonly graphSha256: string;
  readonly policySha256: string;
  readonly windowKey: string;
  readonly selector:
    "original-editor-offline" | "original-editor-offline-empty-style";
}

export interface InstalledHostLaunchFacts {
  readonly schema: 6;
  readonly kind: "local-development";
  readonly name: string;
  readonly root: string;
  readonly version: string;
  readonly resourcesRoot: string;
  readonly locale?: never;
  readonly paths?: never;
  readonly singleInstance?: never;
  readonly originalResourcePolicy?: never;
}

/** Closed installed-original extension; schema 6 retains its original meaning. */
export interface InstalledOriginalHostLaunchFacts {
  readonly schema: 7;
  readonly kind: "local-development";
  readonly name: string;
  readonly root: string;
  readonly version: string;
  readonly resourcesRoot: string;
  readonly paths: Readonly<
    Partial<Record<"appData" | "userData" | "documents", string>>
  >;
  readonly locale?: string;
  readonly singleInstance?: HostSingleInstanceFact;
  readonly originalResourcePolicy: HostOriginalResourcePolicy;
}

/** Closed Windows original-development facts; schema 3 remains generic metadata. */
export interface WindowsOriginalDevelopmentHostLaunchFacts {
  readonly schema: 8;
  readonly kind: "development";
  readonly name: string;
  readonly root: string;
  readonly version?: string;
  readonly locale?: string;
  readonly paths: Readonly<
    Partial<Record<"appData" | "userData" | "documents", string>>
  >;
  readonly originalResourcePolicy: HostOriginalResourcePolicy;
  readonly resourcesRoot?: never;
  readonly singleInstance?: never;
}

/** Data only. Neither a path nor a packaged-state fact grants access. */
export type HostLaunchFacts =
  | DevelopmentHostLaunchFacts
  | InstalledHostLaunchFacts
  | InstalledOriginalHostLaunchFacts
  | WindowsOriginalDevelopmentHostLaunchFacts;

function invalidLaunchFacts(): never {
  // Define the typed code directly: inherited setters or read-only fields
  // must not intercept refusal. Keep the former own property attributes.
  const descriptor = {
    __proto__: null,
    value: "KELD-IPC-029",
    writable: true,
    enumerable: true,
    configurable: true,
  };
  throw Object.defineProperty(
    new Error(
      "KELD-IPC-029: invalid Host launch facts; restage through the qualified Host startup path",
    ),
    "code",
    descriptor,
  );
}

/** @internal The single closed decoder, also used by the installed preload. */
export function captureHostLaunchFacts(
  value: unknown,
): HostLaunchFacts | undefined {
  if (value === undefined) return undefined;
  if (
    value === null ||
    typeof value !== "object" ||
    isLaunchFactsProxy(value) ||
    Array.isArray(value)
  )
    return invalidLaunchFacts();
  const keys = Reflect.ownKeys(value);
  const baseKeys = ["schema", "kind", "name", "root"];
  for (const key of keys) {
    const descriptor = Object.getOwnPropertyDescriptor(value, key);
    if (descriptor === undefined || !Object.hasOwn(descriptor, "value"))
      return invalidLaunchFacts();
  }
  const record = value as Record<string, unknown>;
  // Decide the closed variant from an own data descriptor. A missing schema
  // must not read a prototype accessor before the required-key refusal below.
  const schema = Object.getOwnPropertyDescriptor(value, "schema")?.value;
  const installed = schema === 6 || schema === 7;
  const windowsOriginal = schema === 8;
  if (windowsOriginal && !windowsHostSelected) return invalidLaunchFacts();
  const required = installed
    ? [
        ...baseKeys,
        "version",
        "resourcesRoot",
        ...(schema === 7 ? ["paths", "originalResourcePolicy"] : []),
      ]
    : windowsOriginal
      ? [...baseKeys, "paths", "originalResourcePolicy"]
      : baseKeys;
  const allowed = installed
    ? [...required, ...(schema === 7 ? ["locale", "singleInstance"] : [])]
    : windowsOriginal
      ? [...required, "version", "locale"]
      : [
          ...baseKeys,
          "version",
          "paths",
          "locale",
          "singleInstance",
          "originalResourcePolicy",
        ];
  if (
    required.some((key) => !keys.includes(key)) ||
    keys.some((key) => typeof key !== "string" || !allowed.includes(key))
  )
    return invalidLaunchFacts();
  const encoder = new TextEncoder();
  const validText = (text: unknown): text is string =>
    typeof text === "string" &&
    text.length > 0 &&
    // UTF-8 uses at least as many bytes as the input has UTF-16 code units.
    // Refuse an already overlong string before allocating an encoded copy.
    text.length <= 4096 &&
    !text.includes("\0") &&
    // Native installed-original facts contain Unicode scalar values only.
    // Older schema admission retains its original string contract.
    (schema !== 7 || text.isWellFormed()) &&
    encoder.encode(text).byteLength <= 4096;
  if (
    !validText(record.name) ||
    !validText(record.root) ||
    !(windowsHostSelected
      ? (schema === 1 || schema === 2 || schema === 3 || windowsOriginal) &&
        windowsDevelopmentRoot(record.root)
      : record.root.startsWith("/"))
  )
    return invalidLaunchFacts();

  if (
    installed
      ? record.kind !== "local-development"
      : (schema !== 1 &&
          schema !== 2 &&
          schema !== 3 &&
          schema !== 4 &&
          schema !== 5 &&
          !windowsOriginal) ||
        record.kind !== "development"
  )
    return invalidLaunchFacts();
  if (schema === 1 && keys.length !== baseKeys.length)
    return invalidLaunchFacts();

  // Only the new installed schema has these canonical native-path requirements.
  // Earlier schemas retain their existing lexical contract.
  const canonicalPath = (path: string): boolean =>
    path === "/" ||
    (path.startsWith("/") &&
      path
        .slice(1)
        .split("/")
        .every((part) => part !== "" && part !== "." && part !== ".."));
  let version: string | undefined;
  if (keys.includes("version")) {
    if (!validText(record.version)) return invalidLaunchFacts();
    version = record.version;
  }
  let locale: string | undefined;
  if (keys.includes("locale")) {
    if (
      (schema !== 3 &&
        schema !== 4 &&
        schema !== 5 &&
        schema !== 7 &&
        schema !== 8) ||
      !validText(record.locale)
    )
      return invalidLaunchFacts();
    // The native owner already selected the first ordered preference. Preserve
    // those bounded UTF-8 bytes; do not invent a second localization policy.
    locale = record.locale;
  }
  let paths: DevelopmentHostLaunchFacts["paths"];
  if (schema !== 1 && schema !== 6) {
    if (!keys.includes("paths")) return invalidLaunchFacts();
    const input = record.paths;
    if (
      input === null ||
      typeof input !== "object" ||
      isLaunchFactsProxy(input) ||
      Array.isArray(input)
    )
      return invalidLaunchFacts();
    const copied: Partial<
      Record<"appData" | "userData" | "documents", string>
    > = Object.create(null);
    for (const key of Reflect.ownKeys(input)) {
      if (key !== "appData" && key !== "userData" && key !== "documents")
        return invalidLaunchFacts();
      const descriptor = Object.getOwnPropertyDescriptor(input, key);
      if (descriptor === undefined || !Object.hasOwn(descriptor, "value"))
        return invalidLaunchFacts();
      const path: unknown = descriptor.value;
      if (
        !validText(path) ||
        (windowsHostSelected
          ? !windowsKnownFolderPath(path)
          : !path.startsWith("/")) ||
        (schema === 7 && !canonicalPath(path))
      )
        return invalidLaunchFacts();
      copied[key] = path;
    }
    paths = Object.freeze(copied);
  }
  let singleInstance: HostSingleInstanceFact | undefined;
  if (keys.includes("singleInstance")) {
    const input = record.singleInstance;
    if (
      (schema !== 4 && schema !== 5 && schema !== 7) ||
      input === null ||
      typeof input !== "object" ||
      isLaunchFactsProxy(input) ||
      Array.isArray(input)
    )
      return invalidLaunchFacts();
    const fields = Reflect.ownKeys(input);
    const descriptor = Object.getOwnPropertyDescriptor(input, "verdict");
    if (
      fields.length !== 1 ||
      fields[0] !== "verdict" ||
      descriptor === undefined ||
      !Object.hasOwn(descriptor, "value") ||
      (descriptor.value !== "acquired" && descriptor.value !== "contended")
    )
      return invalidLaunchFacts();
    const copy = Object.create(null) as { verdict: "acquired" | "contended" };
    copy.verdict = descriptor.value;
    singleInstance = Object.freeze(copy);
  }
  let originalResourcePolicy: HostOriginalResourcePolicy | undefined;
  if (
    (schema === 5 || schema === 7 || windowsOriginal) !==
    keys.includes("originalResourcePolicy")
  )
    return invalidLaunchFacts();
  if (keys.includes("originalResourcePolicy")) {
    const input = record.originalResourcePolicy;
    if (
      input === null ||
      typeof input !== "object" ||
      isLaunchFactsProxy(input) ||
      Array.isArray(input)
    )
      return invalidLaunchFacts();
    const fields = [
      "contract",
      "graphSha256",
      "policySha256",
      "windowKey",
      "selector",
    ] as const;
    const own = Reflect.ownKeys(input);
    if (
      own.length !== fields.length ||
      own.some(
        (key) =>
          typeof key !== "string" ||
          !fields.includes(key as (typeof fields)[number]),
      )
    )
      return invalidLaunchFacts();
    const copied = Object.create(null) as Record<
      (typeof fields)[number],
      string
    >;
    for (const key of fields) {
      const descriptor = Object.getOwnPropertyDescriptor(input, key);
      if (
        descriptor === undefined ||
        !Object.hasOwn(descriptor, "value") ||
        !validText(descriptor.value)
      )
        return invalidLaunchFacts();
      copied[key] = descriptor.value;
    }
    if (
      copied.contract !== "gh473-original-editor-offline/v1" ||
      (copied.selector !== "original-editor-offline" &&
        !(
          (schema === 7 || windowsOriginal) &&
          copied.selector === "original-editor-offline-empty-style"
        )) ||
      !/^sha256:[0-9a-f]{64}$/.test(copied.graphSha256) ||
      !/^sha256:[0-9a-f]{64}$/.test(copied.policySha256)
    )
      return invalidLaunchFacts();
    originalResourcePolicy = Object.freeze(
      copied,
    ) as HostOriginalResourcePolicy;
  }

  let captured: HostLaunchFacts;
  if (installed) {
    if (
      !validText(version) ||
      !validText(record.resourcesRoot) ||
      !record.resourcesRoot.startsWith("/") ||
      record.root !== record.resourcesRoot + "/app"
    )
      return invalidLaunchFacts();
    const metadata = {
      kind: "local-development" as const,
      name: record.name,
      root: record.root,
      version,
      resourcesRoot: record.resourcesRoot,
    };
    if (schema === 7) {
      if (
        paths === undefined ||
        originalResourcePolicy === undefined ||
        record.name === "." ||
        record.name === ".." ||
        record.name.includes("/") ||
        !canonicalPath(record.root) ||
        !canonicalPath(record.resourcesRoot)
      )
        return invalidLaunchFacts();
      if (singleInstance !== undefined && paths.appData === undefined)
        return invalidLaunchFacts();
      if (
        paths.userData !== undefined &&
        (paths.appData === undefined ||
          paths.userData !==
            (paths.appData === "/" ? "/" : paths.appData + "/") + record.name)
      )
        return invalidLaunchFacts();
      captured = {
        schema: 7,
        ...metadata,
        paths,
        ...(locale === undefined ? {} : { locale }),
        ...(singleInstance === undefined ? {} : { singleInstance }),
        originalResourcePolicy,
      };
    } else {
      captured = { schema: 6, ...metadata };
    }
  } else if (windowsOriginal) {
    if (paths === undefined || originalResourcePolicy === undefined)
      return invalidLaunchFacts();
    captured = {
      schema: 8,
      kind: "development",
      name: record.name,
      root: record.root,
      ...(version === undefined ? {} : { version }),
      ...(locale === undefined ? {} : { locale }),
      paths,
      originalResourcePolicy,
    };
  } else {
    captured = {
      schema,
      kind: "development",
      name: record.name,
      root: record.root,
      ...(version === undefined ? {} : { version }),
      ...(locale === undefined ? {} : { locale }),
      ...(paths === undefined ? {} : { paths }),
      ...(singleInstance === undefined ? {} : { singleInstance }),
      ...(originalResourcePolicy === undefined
        ? {}
        : { originalResourcePolicy }),
    };
  }
  // Do this before serialization too: an inherited toJSON must not run.
  Object.setPrototypeOf(captured, null);
  if (encoder.encode(JSON.stringify(captured)).byteLength > 16 * 1024)
    return invalidLaunchFacts();
  // Missing facts must not become readable through later prototype writes.
  return Object.freeze(captured);
}

/** @internal Eligibility of already-decoded data, never a native grant or live-session check. */
export function hasOriginalResourcePolicy(
  facts: HostLaunchFacts | undefined,
): boolean {
  return (
    (facts?.schema === 5 || facts?.schema === 7 || facts?.schema === 8) &&
    facts.originalResourcePolicy !== undefined
  );
}

/** @internal Frozen at preload/import; the application has no setter. */
export const hostLaunchFacts = captureHostLaunchFacts(
  typeof __KELD_HOST_LAUNCH_FACTS__ === "undefined"
    ? undefined
    : __KELD_HOST_LAUNCH_FACTS__,
);
// @generated-end host-launch-facts

// The macOS guardian preloads this sidecar before application dependencies. These
// immutable operations own §4.6 state/wake-drain/copy and Source failure; consumers
// never invoke a saved method through mutable Function.prototype methods.
const intrinsicApply = Reflect.apply;
const IntrinsicError = Error;
const IntrinsicUint8Array = Uint8Array;
const IntrinsicInt32Array = Int32Array;
const IntrinsicSharedArrayBuffer = SharedArrayBuffer;
const IntrinsicMap = Map;
const IntrinsicWeakMap = WeakMap;
const IntrinsicArray = Array;
const intrinsicIsArray = Array.isArray;
const IntrinsicDataView = DataView;
const intrinsicGetFloat64 = DataView.prototype.getFloat64;
const intrinsicFreeze = Object.freeze;
const intrinsicSetPrototypeOf = Object.setPrototypeOf;
const intrinsicDefineProperty = Object.defineProperty;
const intrinsicDescriptor = Object.getOwnPropertyDescriptor;
const intrinsicIsProxy = isLaunchFactsProxy;
const intrinsicInteger = Number.isInteger;
const intrinsicBigInt = BigInt;
const intrinsicMin = Math.min;
const intrinsicMax = Math.max;
const intrinsicPerformance = performance;
const intrinsicNow = performance.now;
const intrinsicFloor = Math.floor;
const intrinsicMapGet = Map.prototype.get;
const intrinsicMapHas = Map.prototype.has;
const intrinsicMapSet = Map.prototype.set;
const intrinsicMapDelete = Map.prototype.delete;
const intrinsicMapClear = Map.prototype.clear;
const intrinsicMapValues = Map.prototype.values;
const intrinsicMapNext = Object.getPrototypeOf(
  new IntrinsicMap().values(),
).next;
const intrinsicMapSize = intrinsicDescriptor(Map.prototype, "size")!.get!;
const intrinsicArraySort = Array.prototype.sort;
const intrinsicWeakMapGet = WeakMap.prototype.get;
const intrinsicWeakMapSet = WeakMap.prototype.set;
const typedArrayPrototype = Object.getPrototypeOf(Uint8Array.prototype);
const intrinsicByteLength = intrinsicDescriptor(
  typedArrayPrototype,
  "byteLength",
)!.get!;
const intrinsicBuffer = intrinsicDescriptor(
  typedArrayPrototype,
  "buffer",
)!.get!;
const intrinsicByteOffset = intrinsicDescriptor(
  typedArrayPrototype,
  "byteOffset",
)!.get!;
const intrinsicTypedTag = intrinsicDescriptor(
  typedArrayPrototype,
  Symbol.toStringTag,
)!.get!;
const intrinsicStartsWith = String.prototype.startsWith;
const intrinsicExec = RegExp.prototype.exec;
const intrinsicSlice = String.prototype.slice;
const IntrinsicMessageChannel = MessageChannel;
const intrinsicChannelPort1 = intrinsicDescriptor(
  MessageChannel.prototype,
  "port1",
)?.get;
const intrinsicChannelPort2 = intrinsicDescriptor(
  MessageChannel.prototype,
  "port2",
)?.get;
const intrinsicPortPost = MessagePort.prototype.postMessage;
const intrinsicTerminate = Worker.prototype.terminate;
const IntrinsicTextDecoder = TextDecoder;
const intrinsicTextDecode = TextDecoder.prototype.decode;
const intrinsicSetImmediate = setImmediate;
const intrinsicConsole = console;
const intrinsicConsoleError = console.error;
const atomicLoad = Atomics.load;
const atomicStore = Atomics.store;
const atomicAdd = Atomics.add;
const atomicNotify = Atomics.notify;
const atomicCompareExchange = Atomics.compareExchange;
const atomicWait = Atomics.wait;

/** @internal Invoke a captured framework method without late Function lookups. */
export function stateApply<A extends unknown[], R>(
  method: (...args: A) => R,
  receiver: unknown,
  args: A,
): R {
  return intrinsicApply(method, receiver, args);
}
/** @internal Freeze an internal own-data fact/snapshot. */
export const stateFreeze: <T>(value: T) => Readonly<T> = intrinsicFreeze;
/** @internal Sort a Source-owned dense array with the captured preload method. */
export function stateArraySort<T>(
  values: T[],
  compare: (a: T, b: T) => number,
): void {
  intrinsicApply(intrinsicArraySort, values, [compare]);
}
/** @internal Define an own framework property without application hooks. */
export const stateDefineProperty: typeof Object.defineProperty =
  intrinsicDefineProperty;
/** @internal Read an optional own-data Source property without inherited hooks. */
export function stateOwnData<T extends object, K extends keyof T & string>(
  value: T | undefined,
  name: K,
): T[K] | undefined {
  return stateErrorData(value, name) as T[K] | undefined;
}
/** @internal Construct Source-owned state with the captured native constructor. */
export function stateMap<K, V>(): Map<K, V> {
  return new IntrinsicMap<K, V>();
}
/** @internal Native Source/transport lookup without application method lookup. */
export const stateMapGet: <K, V>(
  map: ReadonlyMap<K, V>,
  key: K,
) => V | undefined = intrinsicApply(
  Function.prototype.bind,
  Function.prototype.call,
  [intrinsicMapGet],
);
/** @internal Native Source membership lookup. */
export function stateMapHas<K, V>(map: Map<K, V>, key: K): boolean {
  return intrinsicApply(intrinsicMapHas, map, [key]);
}
/** @internal Native Source mutation. */
export function stateMapSet<K, V>(map: Map<K, V>, key: K, value: V): void {
  intrinsicApply(intrinsicMapSet, map, [key, value]);
}
/** @internal Remove private Source state without application method lookup. */
export function stateMapDelete<K, V>(map: Map<K, V>, key: K): boolean {
  return intrinsicApply(intrinsicMapDelete, map, [key]);
}
/** @internal Construct the private facade identity ledger. */
export function stateWeakMap<K extends object, V>(): WeakMap<K, V> {
  return new IntrinsicWeakMap<K, V>();
}
/** @internal Read identity without exposing the private ledger receiver. */
export const stateWeakMapGet: <K extends object, V>(
  map: WeakMap<K, V>,
  key: K,
) => V | undefined = intrinsicApply(
  Function.prototype.bind,
  Function.prototype.call,
  [intrinsicWeakMapGet],
);
/** @internal Record facade identity without application method lookup. */
export function stateWeakMapSet<K extends object, V>(
  map: WeakMap<K, V>,
  key: K,
  value: V,
): void {
  intrinsicApply(intrinsicWeakMapSet, map, [key, value]);
}
/** @internal Clear the private Source map without exposing its receiver. */
export function stateMapClear<K, V>(map: Map<K, V>): void {
  intrinsicApply(intrinsicMapClear, map, []);
}
/** @internal Copy values without exposing the private map or its iterator. */
export function stateMapValues<K, V>(map: ReadonlyMap<K, V>): V[] {
  const iterator = intrinsicApply(intrinsicMapValues, map, []);
  const values: V[] = [];
  for (;;) {
    const step = intrinsicApply(
      intrinsicMapNext,
      iterator,
      [],
    ) as IteratorResult<V>;
    if (step.done) return values;
    intrinsicDefineProperty(values, values.length, {
      __proto__: null,
      value: step.value,
      writable: true,
      enumerable: true,
      configurable: true,
    } as PropertyDescriptor);
  }
}
/** @internal Native Source census. */
export function stateMapSize<K, V>(map: Map<K, V>): number {
  return intrinsicApply(intrinsicMapSize, map, []);
}
/** @internal Intrinsic brand check; does not invoke constructor @@hasInstance. */
export function stateIsUint8Array(value: unknown): value is Uint8Array {
  return intrinsicApply(intrinsicTypedTag, value, []) === "Uint8Array";
}
/** @internal Read native storage length without an application getter. */
export function stateByteLength(value: Uint8Array): number {
  return intrinsicApply(intrinsicByteLength, value, []);
}
/** @internal Array brand test captured before application dependencies. */
export const stateIsArray: typeof Array.isArray = intrinsicIsArray;
/** @internal Decode one little-endian f64 without late buffer/offset/native hooks. */
export function stateFloat64At(value: Uint8Array, offset: number): number {
  const buffer = intrinsicApply(intrinsicBuffer, value, []) as ArrayBuffer;
  const byteOffset = intrinsicApply(intrinsicByteOffset, value, []) as number;
  const byteLength = intrinsicApply(intrinsicByteLength, value, []) as number;
  const view = new IntrinsicDataView(buffer, byteOffset, byteLength);
  return intrinsicApply(intrinsicGetFloat64, view, [offset, true]);
}
/** @internal Private dense helper backing; bounded own indices preserve its shape. */
export function stateSlots<T>(capacity: number): (T | undefined)[] {
  const slots = new IntrinsicArray<T | undefined>(capacity);
  intrinsicSetPrototypeOf(slots, null);
  for (let index = 0; index < capacity; index += 1) slots[index] = undefined;
  return slots;
}

const MAGIC_BYTES = new Uint8Array([0x4b, 0x49]); // "KI", matches Rust `u16::from_le_bytes(*b"KI")`
/** Mirrors `keld_ipc::PROTOCOL_VERSION`. */
export const PROTOCOL_VERSION = 2;
/** Mirrors `keld_ipc::HEADER_LEN`. */
export const HEADER_LEN = 16;
/** Control-plane frame payload cap — mirrors `keld_ipc::MAX_FRAME_LEN` (16 MiB). */
export const MAX_FRAME_LEN = 16 * 1024 * 1024;
// @generated-begin channel-table: packages/@keld/kipc/scripts/echo-codegen.ts from
// crates/keld-ipc/src/channel_table.rs. Do not edit by hand; run bun run echo:generate.
/** Reserved `HELLO` channel (`keld_ipc::channel_table::HANDSHAKE_CHANNEL`). */
export const HANDSHAKE_CHANNEL = 0;
/** Channel `echo` (`keld_ipc::channel_table::ECHO`). */
export const ECHO_CHANNEL = 1;
/** Channel `fs` (`keld_ipc::channel_table::FS`). */
export const FS_CHANNEL = 2;
/** Channel `lifecycle` (`keld_ipc::channel_table::LIFECYCLE`). */
export const LIFECYCLE_CHANNEL = 3;
/** Channel `auth` (`keld_ipc::channel_table::AUTH`). */
export const AUTH_CHANNEL = 4;
/** Channel `window` (`keld_ipc::channel_table::WINDOW`). */
export const WINDOW_CHANNEL = 5;
/** Channel `dialog` (`keld_ipc::channel_table::DIALOG`). */
export const DIALOG_CHANNEL = 6;
/** Channel `compat-control` (`keld_ipc::channel_table::COMPAT_CONTROL`). */
export const COMPAT_CONTROL_CHANNEL = 7;
/** Channel `menu` (`keld_ipc::channel_table::MENU`). */
export const MENU_CHANNEL = 8;
/** An allocated channel id (`keld_ipc::channel_table::CHANNEL_TABLE`). */
export type AllocatedChannel =
  | typeof ECHO_CHANNEL
  | typeof FS_CHANNEL
  | typeof LIFECYCLE_CHANNEL
  | typeof AUTH_CHANNEL
  | typeof WINDOW_CHANNEL
  | typeof DIALOG_CHANNEL
  | typeof COMPAT_CONTROL_CHANNEL
  | typeof MENU_CHANNEL;
/** Every allocated channel id, in table order. */
export const ALLOCATED_CHANNELS: readonly AllocatedChannel[] = Object.freeze([
  ECHO_CHANNEL,
  FS_CHANNEL,
  LIFECYCLE_CHANNEL,
  AUTH_CHANNEL,
  WINDOW_CHANNEL,
  DIALOG_CHANNEL,
  COMPAT_CONTROL_CHANNEL,
  MENU_CHANNEL,
]);
/** Channels whose receive class carries host `EVENT`s (`ReceiveClass::carries_host_events`). */
export const HOST_EVENT_CHANNELS: readonly AllocatedChannel[] = Object.freeze([
  LIFECYCLE_CHANNEL,
  WINDOW_CHANNEL,
  COMPAT_CONTROL_CHANNEL,
]);
// @generated-end channel-table
/** Mirrors `keld_ipc::APP_LINK_IO_DEADLINE` (arch/02 §7). Bun has no `SO_RCVTIMEO`. */
export const APP_LINK_IO_DEADLINE_MS = 5_000;
/** Header flag mirroring `keld_ipc::frame::FLAG_RAW`. */
export const FLAG_RAW = 1 << 0;

/** Frame kinds carried in the header's `kind` byte — mirrors `keld_ipc::FrameKind`. */
export const FrameKind = {
  Hello: 0,
  Call: 1,
  Reply: 2,
  Err: 3,
  Event: 4,
  StreamOpen: 5,
  StreamChunk: 6,
  StreamClose: 7,
  Cancel: 8,
  Grant: 9,
  Ping: 10,
} as const;

// Save the canonical owner's values for protected branches without changing
// the public readonly object's descriptors or introducing wire literals.
const stateEventKind = FrameKind.Event;
const stateErrKind = FrameKind.Err;

export type FrameKindValue = (typeof FrameKind)[keyof typeof FrameKind];

const KNOWN_FRAME_KINDS: ReadonlySet<number> = new Set(
  Object.values(FrameKind),
);

export interface FrameHeader {
  kind: number;
  flags: number;
  channel: number;
  corr: number;
  len: number;
}

export interface DecodedFrame {
  header: FrameHeader;
  payload: Uint8Array;
}

export interface AppLink {
  endpoint: string;
  token: Uint8Array;
}

export interface KipcSocket {
  write(data: Uint8Array): number;
  end(): void;
}

/**
 * Mirror of `keld_ipc::receive::ReceivePolicy` (KEL-133 spec §4): the
 * host/app-selected static semantic contract for one receiver state. The
 * shared corpus `crates/keld-ipc/tests/fixtures/receiver-semantics-v0.tsv`
 * is the single semantic table both languages are tested against; this
 * implementation is a consumer of that contract, not a second owner.
 */
export interface ReceivePolicy {
  /** Declared channel for the structured kinds. */
  channel: number;
  /** Second declared channel for the one multiplexed primary session. */
  alsoChannel?: number;
  /** Structured frame kinds this policy admits. */
  kinds: readonly number[];
  /** Correlation rule: exact zero, any nonzero, or one awaited id. */
  corr:
    { rule: "zero" } | { rule: "non-zero" } | { rule: "exactly"; id: number };
  /** Exact declared payload length, if the policy pins one. */
  exactLen?: number;
  /** Canonical per-kind bound checked before any body allocation/read. */
  maxLen?: number;
  /** Whether the payload must be empty. */
  emptyPayload?: boolean;
  /** Whether the live v0 `PING` probe is admissible. */
  allowPing?: boolean;
}

// The source generator imports stamping primitives before it regenerates new
// table exports. Defer this one factory until first use; retain one stable policy.
let lifecycleEventPolicy: ReceivePolicy | undefined;
export const RECEIVE_POLICIES = {
  serverPreAuthHello: {
    channel: HANDSHAKE_CHANNEL,
    kinds: [FrameKind.Hello],
    corr: { rule: "zero" },
    exactLen: 32,
  } as ReceivePolicy,
  clientAwaitHello: {
    channel: HANDSHAKE_CHANNEL,
    kinds: [FrameKind.Hello],
    corr: { rule: "zero" },
    exactLen: 32,
  } as ReceivePolicy,
  echoReceiver: {
    channel: ECHO_CHANNEL,
    kinds: [FrameKind.Call],
    corr: { rule: "non-zero" },
    allowPing: true,
  } as ReceivePolicy,
  lifecycleReceiver: {
    channel: LIFECYCLE_CHANNEL,
    kinds: [FrameKind.Call],
    corr: { rule: "non-zero" },
    allowPing: true,
  } as ReceivePolicy,
  get lifecycleEventReceiver(): ReceivePolicy {
    return (lifecycleEventPolicy ??= eventReceiverOn(LIFECYCLE_CHANNEL));
  },
} as const;

/**
 * Host-side window CALL receiver, mirroring `ReceivePolicy::window_receiver`.
 * Reuses the lifecycle structured CALL rules and the generated window id;
 * Core owns authenticated principal and subscription admission.
 */
export function windowReceiver(): ReceivePolicy {
  return { ...RECEIVE_POLICIES.lifecycleReceiver, channel: WINDOW_CHANNEL };
}

export function echoReplyWaiter(corr: number): ReceivePolicy {
  return {
    channel: ECHO_CHANNEL,
    kinds: [FrameKind.Reply],
    corr: { rule: "exactly", id: corr },
  };
}

export function lifecycleReplyWaiter(corr: number): ReceivePolicy {
  return replyWaiter(LIFECYCLE_CHANNEL, corr);
}

/**
 * Mirror of `keld_ipc::receive::ReceivePolicy::reply_waiter` (GH-527 §4.7,
 * corpus `reply-waiter:<channel>:<corr>`): `REPLY` or the CallError-carrying
 * `ERR` on `channel` with exactly `corr`, no `PING`. Like the Rust waiter,
 * which takes a table entry, `channel` must be an allocated table id (the
 * generated `AllocatedChannel`, checked again at runtime); channel 0 carries
 * only `HELLO`, and echo replies keep KEL-133 row 4's REPLY-only
 * `echoReplyWaiter`, so each is `KELD-IPC-005`.
 */
export function replyWaiter(
  channel: AllocatedChannel,
  corr: number,
): ReceivePolicy {
  // The type admits only table ids; a caller's cast cannot widen the runtime rule.
  const id: number = channel;
  if (id === HANDSHAKE_CHANNEL) {
    throw kipcError("KELD-IPC-005", "channel 0 carries only HELLO");
  }
  if (!isAllocatedChannel(id)) {
    throw kipcError(
      "KELD-IPC-005",
      "channel is not allocated by the channel table",
    );
  }
  if (channel === ECHO_CHANNEL) {
    throw kipcError(
      "KELD-IPC-005",
      "echo replies use the REPLY-only echo reply waiter",
    );
  }
  return {
    channel,
    kinds: [FrameKind.Reply, FrameKind.Err],
    corr: { rule: "exactly", id: corr },
    maxLen: compatControlPayloadLimit(channel, FrameKind.Reply),
  };
}

function eventReceiverOn(channel: number): ReceivePolicy {
  return {
    channel,
    kinds: [FrameKind.Event],
    corr: { rule: "zero" },
    maxLen: compatControlPayloadLimit(channel, FrameKind.Event),
    allowPing: true,
  };
}

/**
 * Mirror of `keld_ipc::receive::ReceivePolicy::event_receiver` (GH-527 §4.7,
 * corpus `event-receiver:<channel>`): uncorrelated `EVENT`s on `channel` plus
 * the live `PING` probe. Only a channel whose table class carries host EVENTs
 * (the generated `HOST_EVENT_CHANNELS`) is admitted; any other channel is
 * `KELD-IPC-005`.
 */
/**
 * Whether `channel` is an allocated table id (the generated `ALLOCATED_CHANNELS`;
 * Rust's `keld_ipc::channel_table::entry`).
 */
export function isAllocatedChannel(
  channel: number,
): channel is AllocatedChannel {
  return (ALLOCATED_CHANNELS as readonly number[]).includes(channel);
}

export function eventReceiver(channel: number): ReceivePolicy {
  if (!(HOST_EVENT_CHANNELS as readonly number[]).includes(channel)) {
    throw kipcError("KELD-IPC-005", "channel carries no host EVENTs");
  }
  return eventReceiverOn(channel);
}

export function privilegedCallReceiver(channel: number): ReceivePolicy {
  return { channel, kinds: [FrameKind.Call], corr: { rule: "non-zero" } };
}

export function primaryAppReceiver(): ReceivePolicy {
  return {
    channel: ECHO_CHANNEL,
    alsoChannel: LIFECYCLE_CHANNEL,
    kinds: [FrameKind.Call],
    corr: { rule: "non-zero" },
    allowPing: true,
  };
}

export function kipcError(code: string, detail: string): Error {
  return new IntrinsicError(`${code}: ${detail}`);
}

const FRAME_PAYLOAD_REMEDY =
  "Shrink the payload to fit one frame. App-link has no bulk transport.";

function payloadTooLarge(detail?: string): Error {
  return kipcError(
    "KELD-IPC-004",
    detail ??
      `frame payload exceeds MAX_FRAME_LEN (${MAX_FRAME_LEN} bytes). ` +
        FRAME_PAYLOAD_REMEDY,
  );
}

/** Compat CALL/EVENT payload budget; equals keld-ipc's `COMPAT_DATA_FRAME_BYTES`. */
const COMPAT_DATA_FRAME_BYTES = 8_400_896;

// Fixed transport envelope only. Worker role, channel subscriptions and
// pending-correlation policy are still selected separately by the dispatcher.
function compatControlPayloadLimit(
  channel: number,
  kind: number,
): number | undefined {
  if (channel !== COMPAT_CONTROL_CHANNEL) return undefined;
  if (kind === FrameKind.Call || kind === FrameKind.Event)
    return COMPAT_DATA_FRAME_BYTES;
  if (kind === FrameKind.Reply || kind === FrameKind.Err) return 4_096;
  return undefined;
}

function validateReadPayloadLen(header: FrameHeader): void {
  if (header.len > MAX_FRAME_LEN) throw payloadTooLarge();
  const limit = compatControlPayloadLimit(header.channel, header.kind);
  if (limit !== undefined && header.len > limit)
    throw payloadTooLarge(
      "compat-control header exceeds its admitted per-kind bound",
    );
}

function ioDeadlineExceeded(): Error {
  return kipcError(
    "KELD-IPC-006",
    "app-link I/O deadline exceeded. Check the peer is still running and sending kipc frames; a silent or wedged process will not be waited on forever.",
  );
}

function requireHeaderInteger(
  field: string,
  value: unknown,
  max: number,
): number {
  if (
    typeof value !== "number" ||
    !Number.isInteger(value) ||
    value < 0 ||
    value > max
  ) {
    throw kipcError(
      "KELD-IPC-003",
      `${field} must be an unsigned integer no greater than ${max}`,
    );
  }
  return value;
}

function validateHeaderForEncoding(header: unknown): FrameHeader {
  if (header === null || typeof header !== "object") {
    throw kipcError("KELD-IPC-003", "frame header must be an object");
  }
  const candidate = header as Partial<FrameHeader>;
  const kind = requireHeaderInteger("frame kind", candidate.kind, 0xff);
  if (!KNOWN_FRAME_KINDS.has(kind)) {
    throw kipcError(
      "KELD-IPC-003",
      `frame kind ${kind} is not declared by kipc v${PROTOCOL_VERSION}`,
    );
  }
  return {
    kind,
    flags: requireHeaderInteger("frame flags", candidate.flags, 0xffff),
    channel: requireHeaderInteger("frame channel", candidate.channel, 0xffff),
    corr: requireHeaderInteger(
      "frame correlation",
      candidate.corr,
      0xffff_ffff,
    ),
    len: requireHeaderInteger(
      "frame payload length",
      candidate.len,
      0xffff_ffff,
    ),
  };
}

export function encodeHeader(header: FrameHeader): Uint8Array;
export function encodeHeader(
  kind: number,
  flags: number,
  channel: number,
  corr: number,
  len: number,
): Uint8Array;
export function encodeHeader(
  kindOrHeader: number | FrameHeader,
  flags?: number,
  channel?: number,
  corr?: number,
  len?: number,
): Uint8Array {
  const candidate: unknown =
    typeof kindOrHeader === "object"
      ? kindOrHeader
      : {
          kind: kindOrHeader,
          flags,
          channel,
          corr,
          len,
        };
  const header = validateHeaderForEncoding(candidate);
  const out = new Uint8Array(HEADER_LEN);
  const view = new DataView(out.buffer);
  out.set(MAGIC_BYTES, 0);
  out[2] = PROTOCOL_VERSION;
  out[3] = header.kind;
  view.setUint16(4, header.flags, true);
  view.setUint16(6, header.channel, true);
  view.setUint32(8, header.corr, true);
  view.setUint32(12, header.len, true);
  return out;
}

export function decodeHeader(bytes: Uint8Array): FrameHeader {
  if (bytes.length < HEADER_LEN) {
    throw kipcError(
      "KELD-IPC-002",
      `short frame header: ${bytes.length} bytes (expected ${HEADER_LEN})`,
    );
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (bytes[0] !== MAGIC_BYTES[0] || bytes[1] !== MAGIC_BYTES[1]) {
    const magic = view.getUint16(0, true);
    throw kipcError(
      "KELD-IPC-002",
      `bad kipc magic: 0x${magic.toString(16).padStart(4, "0")} (expected 0x494b 'KI')`,
    );
  }
  const version = bytes[2];
  if (version !== PROTOCOL_VERSION) {
    throw kipcError(
      "KELD-IPC-002",
      `unsupported kipc version: ${version} (expected ${PROTOCOL_VERSION})`,
    );
  }
  const kindByte = bytes[3];
  if (!KNOWN_FRAME_KINDS.has(kindByte)) {
    throw kipcError(
      "KELD-IPC-002",
      `unknown kipc frame kind: ${kindByte} (valid kinds are 0..=10)`,
    );
  }
  return {
    kind: kindByte,
    flags: view.getUint16(4, true),
    channel: view.getUint16(6, true),
    corr: view.getUint32(8, true),
    len: view.getUint32(12, true),
  };
}

/**
 * Mirror of `keld_ipc::receive::validate_received_header` with the same
 * fixed check order (kind → flags → channel → correlation → declared length)
 * and the same `KELD-IPC-005` details, so both languages produce identical
 * corpus results. Throws; returns the header unchanged on admission.
 */
export function validateReceivedHeader(
  policy: ReceivePolicy,
  header: FrameHeader,
): FrameHeader {
  if (policy.allowPing === true && header.kind === FrameKind.Ping) {
    if (header.flags !== 0) {
      throw kipcError("KELD-IPC-005", "PING flags must be 0");
    }
    if (header.len !== 0) {
      throw kipcError("KELD-IPC-005", "PING payload must be empty");
    }
    return header;
  }
  if (!policy.kinds.includes(header.kind)) {
    throw kipcError(
      "KELD-IPC-005",
      "frame kind is not declared by the session policy",
    );
  }
  if ((header.flags & FLAG_RAW) !== 0) {
    throw kipcError(
      "KELD-IPC-005",
      "FLAG_RAW is invalid for a structured session",
    );
  }
  if (header.flags !== 0) {
    throw kipcError("KELD-IPC-005", "unknown flag bits are reserved");
  }
  if (
    header.channel !== policy.channel &&
    header.channel !== policy.alsoChannel
  ) {
    throw kipcError("KELD-IPC-005", "wrong channel for the session policy");
  }
  switch (policy.corr.rule) {
    case "zero":
      if (header.corr !== 0) {
        throw kipcError("KELD-IPC-005", "correlation must be 0 for this frame");
      }
      break;
    case "non-zero":
      if (header.corr === 0) {
        throw kipcError("KELD-IPC-005", "correlation 0 is reserved");
      }
      break;
    case "exactly":
      if (header.corr !== policy.corr.id) {
        throw kipcError(
          "KELD-IPC-005",
          "correlation does not match the awaited call",
        );
      }
      break;
  }
  if (policy.exactLen !== undefined && header.len !== policy.exactLen) {
    throw kipcError(
      "KELD-IPC-005",
      "payload length does not match the declared exact shape",
    );
  }
  if (policy.emptyPayload === true && header.len !== 0) {
    throw kipcError("KELD-IPC-005", "payload must be empty for this frame");
  }
  if (policy.maxLen !== undefined && header.len > policy.maxLen)
    throw payloadTooLarge(
      "compat-control header exceeds its admitted per-kind bound",
    );
  return header;
}

/** Parses `<endpoint>#<64 hex chars>` — splits on the LAST `#`, matching `parse_app_link`. */
export function parseAppLink(link: string): AppLink {
  const hashIndex = link.lastIndexOf("#");
  if (hashIndex <= 0) {
    throw kipcError(
      "KELD-IPC-007",
      "KELD_APP_LINK must be <endpoint>#<64 hex chars>",
    );
  }
  const endpoint = link.slice(0, hashIndex);
  const hex = link.slice(hashIndex + 1);
  if (!/^[0-9a-fA-F]{64}$/.test(hex)) {
    throw kipcError(
      "KELD-IPC-007",
      "KELD_APP_LINK token must be 64 hex characters",
    );
  }
  const token = new Uint8Array(32);
  for (let i = 0; i < 32; i += 1) {
    token[i] = Number.parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  }
  return { endpoint, token };
}

/** True only for a host-minted Keld Windows named-pipe endpoint. */
export function isWin32PipeEndpoint(endpoint: string): boolean {
  return /^\\\\\.\\pipe\\keld-[0-9a-f]{64}$/.test(endpoint);
}

/**
 * Legacy Windows diagnostic `KELD_APP_LINK` endpoints are strict decimal
 * loopback ports — not `Number.parseInt`, which accepts `"127.0.0.1:9000"` as `127`.
 */
export function parseWin32DiagnosticPort(endpoint: string): number {
  if (!/^[1-9][0-9]{0,4}$/.test(endpoint)) {
    throw kipcError(
      "KELD-IPC-007",
      "KELD_APP_LINK Windows endpoint must be an exact Keld pipe or decimal diagnostic port",
    );
  }
  const port = Number(endpoint);
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    throw kipcError(
      "KELD-IPC-007",
      "KELD_APP_LINK Windows endpoint must be an exact Keld pipe or decimal diagnostic port",
    );
  }
  return port;
}

/** Alias retained for `@keld/electron` call sites. */
export const parseWin32Port = parseWin32DiagnosticPort;

export function timingSafeEqual(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i += 1) diff |= a[i] ^ b[i];
  return diff === 0;
}

/**
 * Buffers socket chunks as a queue plus cursor (linear work, bounded memory).
 * Prefix-concatenating the whole buffer on every chunk is quadratic on a
 * fragmented max-size frame.
 *
 * While a waiter is set and the head frame's header is complete but its
 * payload is not, the reader allocates that payload once (its declared length
 * is already capped by `MAX_FRAME_LEN`) and copies each later callback buffer
 * straight into it: one copy per byte, no per-fragment allocation, and no
 * second gather at completion. Bytes past the frame's end are queued as owned
 * chunks for the next frame. Fragments that arrive while no waiter is set, or
 * before a header is complete, are queued as owned chunks as before.
 *
 * One in-flight `readFrame()` only. A second call while a waiter is set is
 * `KELD-IPC-005`; it must not overwrite the waiter. An idle waiter has no
 * deadline; its first buffered byte starts one absolute frame deadline that
 * later chunks cannot renew.
 */
const CHUNK_COMPACT_THRESHOLD = 1024;

/**
 * Maximum unread socket fragments counted against one in-flight frame. A
 * fragment copied straight into a payload still counts until that frame is
 * delivered, so the bound does not depend on how the bytes are stored.
 */
export const MAX_PENDING_CHUNKS = 65_536;

export class FrameReader {
  #chunks: Array<Uint8Array | undefined> = [];
  #chunkArrivals: Array<number | undefined> = [];
  #chunkIndex = 0;
  #head = 0;
  /** Bytes held in the chunk queue; `bufferedBytes()` adds the active fill. */
  #length = 0;
  #censusChunkIndex = 0;
  #censusOffset = 0;
  #censusBytes = 0;
  #pending: {
    resolve: (f: DecodedFrame) => void;
    reject: (e: Error) => void;
  } | null = null;
  #closed = false;
  #closeError: Error | null = null;
  #ending: Error | null = null;
  #frameDeadline: ReturnType<typeof setTimeout> | undefined;
  // The frame the waiter is receiving once its header is decoded: the exact
  // payload, how much of it has arrived, the arrival of its first byte (the
  // frame deadline clock), the arrival that completed it, and how many socket
  // fragments it has consumed (header fragments included) so
  // `pendingChunkCount()` is unchanged by where the bytes live.
  #fillHeader: FrameHeader | null = null;
  #fill: Uint8Array | null = null;
  #fillOffset = 0;
  #fillStartedAt = 0;
  #fillCompletedAt = 0;
  #fillChunks = 0;

  /** Unread buffered bytes. Independent of how many socket chunks carried them. */
  bufferedBytes(): number {
    return this.#fill === null
      ? this.#length
      : this.#length + HEADER_LEN + this.#fillOffset;
  }

  /**
   * Unread socket chunks. A prefix-concat reader collapses this to 1 after the
   * second `push`; this reader counts one per fragment until its frame is
   * delivered, whether the fragment is queued or already in the payload.
   */
  pendingChunkCount(): number {
    return this.#chunks.length - this.#chunkIndex + this.#fillChunks;
  }

  push(chunk: Uint8Array): void {
    const arrivedAt = performance.now();
    if (this.#closed || this.#ending !== null || chunk.byteLength === 0) return;
    const fill = this.#fill;
    if (fill === null) {
      // Bun documents the callback value's type but not a retain-after-callback
      // lifetime. Own each queued chunk so a reused/mutated producer buffer
      // cannot rewrite a partially received frame after `push` returns.
      this.#enqueue(new Uint8Array(chunk), arrivedAt);
    } else {
      // The header is decoded and the payload allocated: copy the callback
      // bytes into it now (the one copy; the callback buffer is not retained).
      // A complete fill resolves synchronously below, so `room` is positive.
      const room = fill.byteLength - this.#fillOffset;
      this.#fillChunks += 1;
      if (chunk.byteLength <= room) {
        fill.set(chunk, this.#fillOffset);
        this.#fillOffset += chunk.byteLength;
      } else {
        fill.set(chunk.subarray(0, room), this.#fillOffset);
        this.#fillOffset += room;
        // The rest starts the next frame: queue an owned copy, same arrival.
        this.#enqueue(new Uint8Array(chunk.subarray(room)), arrivedAt);
      }
      if (this.#fillOffset === fill.byteLength)
        this.#fillCompletedAt = arrivedAt;
    }
    this.#ensureFrameDeadline();
    this.#tryResolve();
    if (!this.#closed && this.bufferedBytes() > HEADER_LEN + MAX_FRAME_LEN) {
      this.fail(
        payloadTooLarge(
          `buffered app-link data exceeds one maximum frame envelope (${HEADER_LEN + MAX_FRAME_LEN} bytes). ` +
            "Stop the flooding peer and open a fresh app-link.",
        ),
      );
    }
    if (!this.#closed && this.pendingChunkCount() > MAX_PENDING_CHUNKS) {
      this.fail(
        payloadTooLarge(
          `buffered app-link data exceeds ${MAX_PENDING_CHUNKS} unread fragments. ` +
            "Stop the fragment-flooding peer and open a fresh app-link.",
        ),
      );
    }
  }

  /**
   * The peer closed the stream. Complete frames already buffered are still
   * returned in arrival order; once none remains (a truncated frame included),
   * reads fail with `err`. `fail` stays the abort path, which drops them.
   */
  end(err: Error): void {
    if (this.#closed || this.#ending !== null) return;
    this.#ending = err;
    if (this.#pending === null) return;
    this.#tryResolve();
    if (this.#pending !== null && !this.#closed) this.fail(err);
  }

  fail(err: Error): void {
    this.#clearFrameDeadline();
    this.#closed = true;
    this.#closeError = err;
    this.#chunks = [];
    this.#chunkArrivals = [];
    this.#chunkIndex = 0;
    this.#head = 0;
    this.#length = 0;
    this.#censusChunkIndex = 0;
    this.#censusOffset = 0;
    this.#censusBytes = 0;
    this.#dropFill();
    const pending = this.#pending;
    this.#pending = null;
    pending?.reject(err);
  }

  #enqueue(owned: Uint8Array, arrivedAt: number): void {
    this.#chunks.push(owned);
    this.#chunkArrivals.push(arrivedAt);
    this.#length += owned.byteLength;
  }

  #dropFill(): void {
    this.#fillHeader = null;
    this.#fill = null;
    this.#fillOffset = 0;
    this.#fillStartedAt = 0;
    this.#fillCompletedAt = 0;
    this.#fillChunks = 0;
  }

  /** Copies the next `n` unread queue bytes into `out` at `at` without consuming them. */
  #copyInto(out: Uint8Array, at: number, n: number): void {
    let written = 0;
    let idx = this.#chunkIndex;
    let offset = this.#head;
    while (written < n) {
      const chunk = this.#chunks[idx];
      if (chunk === undefined)
        throw kipcError("KELD-IPC-001", "frame reader underrun");
      const take = Math.min(chunk.byteLength - offset, n - written);
      out.set(chunk.subarray(offset, offset + take), at + written);
      written += take;
      idx += 1;
      offset = 0;
    }
  }

  #copyOut(n: number): Uint8Array {
    const out = new Uint8Array(n);
    this.#copyInto(out, 0, n);
    return out;
  }

  #arrivalAt(skip: number): number {
    let idx = this.#chunkIndex;
    let offset = this.#head;
    let leftToSkip = skip;
    while (true) {
      const chunk = this.#chunks[idx];
      const arrival = this.#chunkArrivals[idx];
      if (chunk === undefined || arrival === undefined) {
        throw kipcError("KELD-IPC-001", "frame reader arrival underrun");
      }
      const available = chunk.byteLength - offset;
      if (leftToSkip < available) return arrival;
      leftToSkip -= available;
      idx += 1;
      offset = 0;
    }
  }

  #consume(n: number): void {
    const resetCensus = n > this.#censusBytes;
    this.#censusBytes = Math.max(0, this.#censusBytes - n);
    let left = n;
    this.#length -= n;
    while (left > 0) {
      const chunk = this.#chunks[this.#chunkIndex];
      if (chunk === undefined) {
        throw kipcError("KELD-IPC-001", "frame reader underrun");
      }
      const avail = chunk.byteLength - this.#head;
      if (left < avail) {
        this.#head += left;
        break;
      }
      left -= avail;
      // Release consumed bytes immediately and advance the logical queue head
      // without relying on Array.shift() reindexing behavior.
      this.#chunks[this.#chunkIndex] = undefined;
      this.#chunkArrivals[this.#chunkIndex] = undefined;
      this.#chunkIndex += 1;
      this.#head = 0;
    }
    this.#compactChunks();
    if (resetCensus) {
      this.#censusChunkIndex = this.#chunkIndex;
      this.#censusOffset = this.#head;
    }
  }

  #compactChunks(): void {
    if (this.#chunkIndex === this.#chunks.length) {
      this.#chunks = [];
      this.#chunkArrivals = [];
      this.#chunkIndex = 0;
      this.#censusChunkIndex = 0;
      this.#censusOffset = 0;
      return;
    }
    if (
      this.#chunkIndex >= CHUNK_COMPACT_THRESHOLD &&
      this.#chunkIndex * 2 >= this.#chunks.length
    ) {
      const removed = this.#chunkIndex;
      this.#chunks = this.#chunks.slice(this.#chunkIndex);
      this.#chunkArrivals = this.#chunkArrivals.slice(this.#chunkIndex);
      this.#censusChunkIndex -= removed;
      this.#chunkIndex = 0;
    }
  }

  #tryResolve(): void {
    if (!this.#pending) return;
    if (this.#fill !== null) {
      if (this.#fillOffset < this.#fill.byteLength) return;
      this.#resolveFill();
      return;
    }
    if (this.#length < HEADER_LEN) return;
    const startedAt = this.#arrivalAt(0);
    const headerCompletedAt = this.#arrivalAt(HEADER_LEN - 1);
    if (headerCompletedAt - startedAt >= APP_LINK_IO_DEADLINE_MS) {
      this.fail(ioDeadlineExceeded());
      return;
    }
    let header: FrameHeader;
    try {
      header = decodeHeader(this.#copyOut(HEADER_LEN));
      validateReadPayloadLen(header);
    } catch (err) {
      this.fail(
        err instanceof Error ? err : kipcError("KELD-IPC-002", String(err)),
      );
      return;
    }
    const total = HEADER_LEN + header.len;
    if (this.#length < total) {
      this.#startFill(header, startedAt);
      return;
    }
    const completedAt = this.#arrivalAt(total - 1);
    if (completedAt - startedAt >= APP_LINK_IO_DEADLINE_MS) {
      this.fail(
        kipcError(
          "KELD-IPC-006",
          "started app-link frame did not finish within the I/O deadline",
        ),
      );
      return;
    }
    this.#consume(HEADER_LEN);
    const payload =
      header.len === 0 ? new Uint8Array(0) : this.#copyOut(header.len);
    if (header.len > 0) this.#consume(header.len);
    this.#clearFrameDeadline();
    this.#ensureFrameDeadline();
    const pending = this.#pending;
    this.#pending = null;
    pending?.resolve({ header, payload });
  }

  /**
   * The waiter's frame has a complete header but an incomplete payload: move
   * the frame out of the chunk queue into its exact-size payload so later
   * fragments are copied once, straight from the callback buffer. The queue is
   * empty afterwards (only this frame's bytes could precede its completion),
   * and the frame keeps its first-byte deadline clock and fragment count.
   */
  #startFill(header: FrameHeader, startedAt: number): void {
    const payload = new Uint8Array(header.len);
    const prefix = this.#length - HEADER_LEN;
    this.#fillChunks = this.pendingChunkCount();
    this.#consume(HEADER_LEN);
    if (prefix > 0) {
      this.#copyInto(payload, 0, prefix);
      this.#consume(prefix);
    }
    this.#fillHeader = header;
    this.#fill = payload;
    this.#fillOffset = prefix;
    this.#fillStartedAt = startedAt;
  }

  #resolveFill(): void {
    const header = this.#fillHeader;
    const payload = this.#fill;
    if (header === null || payload === null) return;
    if (
      this.#fillCompletedAt - this.#fillStartedAt >=
      APP_LINK_IO_DEADLINE_MS
    ) {
      this.fail(
        kipcError(
          "KELD-IPC-006",
          "started app-link frame did not finish within the I/O deadline",
        ),
      );
      return;
    }
    this.#dropFill();
    this.#clearFrameDeadline();
    this.#ensureFrameDeadline();
    const pending = this.#pending;
    this.#pending = null;
    pending?.resolve({ header, payload });
  }

  readFrame(): Promise<DecodedFrame> {
    if (this.#closed) {
      return Promise.reject(
        this.#closeError ?? kipcError("KELD-IPC-001", "connection closed"),
      );
    }
    if (this.#pending) {
      return Promise.reject(
        kipcError(
          "KELD-IPC-005",
          "overlapping readFrame(); FrameReader allows one in-flight read. Await the first read before calling readFrame again.",
        ),
      );
    }
    return new Promise((resolve, reject) => {
      this.#pending = { resolve, reject };
      this.#ensureFrameDeadline();
      this.#tryResolve();
      if (this.#pending !== null && this.#ending !== null && !this.#closed)
        this.fail(this.#ending);
    });
  }

  #ensureFrameDeadline(): void {
    if (this.#frameDeadline !== undefined) return;
    if (this.#fill !== null) {
      this.#scheduleFrameDeadline(this.#fillStartedAt);
      return;
    }
    if (this.#censusBytes >= this.#length) return;
    this.#scheduleFrameDeadline(this.#censusArrival());
  }

  #censusArrival(): number {
    const value = this.#chunkArrivals[this.#censusChunkIndex];
    if (value === undefined) {
      throw kipcError("KELD-IPC-001", "frame reader deadline census underrun");
    }
    return value;
  }

  #scheduleFrameDeadline(startedAt: number): void {
    if (this.#frameDeadline !== undefined) return;
    const remaining = Math.max(
      0,
      startedAt + APP_LINK_IO_DEADLINE_MS - performance.now(),
    );
    this.#frameDeadline = setTimeout(() => {
      this.#frameDeadline = undefined;
      // After end() no byte can arrive: the next read reports the close.
      if (this.#ending !== null) return;
      let incompleteStartedAt: number | undefined;
      try {
        incompleteStartedAt = this.#incompleteFrameStartedAt();
      } catch (err) {
        this.fail(
          err instanceof Error ? err : kipcError("KELD-IPC-002", String(err)),
        );
        return;
      }
      if (incompleteStartedAt === undefined) return;
      if (performance.now() < incompleteStartedAt + APP_LINK_IO_DEADLINE_MS) {
        this.#scheduleFrameDeadline(incompleteStartedAt);
        return;
      }
      this.fail(
        kipcError(
          "KELD-IPC-006",
          "started app-link frame did not finish within the I/O deadline",
        ),
      );
    }, remaining);
  }

  #incompleteFrameStartedAt(): number | undefined {
    // The waiter's frame is the only incomplete one while it is being filled;
    // its first byte's arrival left the queue with the header.
    if (this.#fill !== null) return this.#fillStartedAt;
    let idx = this.#censusChunkIndex;
    let chunkOffset = this.#censusOffset;
    let remaining = this.#length - this.#censusBytes;

    const currentArrival = (): number => {
      const value = this.#chunkArrivals[idx];
      if (value === undefined) {
        throw kipcError(
          "KELD-IPC-001",
          "frame reader deadline census underrun",
        );
      }
      return value;
    };

    const advance = (n: number, copy?: Uint8Array): number => {
      let left = n;
      let written = 0;
      let lastArrival = currentArrival();
      while (left > 0) {
        const chunk = this.#chunks[idx];
        const arrival = this.#chunkArrivals[idx];
        if (chunk === undefined || arrival === undefined) {
          throw kipcError(
            "KELD-IPC-001",
            "frame reader deadline census underrun",
          );
        }
        lastArrival = arrival;
        const take = Math.min(chunk.byteLength - chunkOffset, left);
        copy?.set(chunk.subarray(chunkOffset, chunkOffset + take), written);
        written += take;
        left -= take;
        chunkOffset += take;
        if (chunkOffset === chunk.byteLength) {
          idx += 1;
          chunkOffset = 0;
        }
      }
      remaining -= n;
      return lastArrival;
    };

    const encodedHeader = new Uint8Array(HEADER_LEN);
    while (remaining > 0) {
      const startedAt = currentArrival();
      if (remaining < HEADER_LEN) return startedAt;
      const headerCompletedAt = advance(HEADER_LEN, encodedHeader);
      if (headerCompletedAt - startedAt >= APP_LINK_IO_DEADLINE_MS) {
        throw ioDeadlineExceeded();
      }
      const header = decodeHeader(encodedHeader);
      validateReadPayloadLen(header);
      if (remaining < header.len) return startedAt;
      const completedAt =
        header.len === 0 ? headerCompletedAt : advance(header.len);
      if (completedAt - startedAt >= APP_LINK_IO_DEADLINE_MS) {
        throw ioDeadlineExceeded();
      }
      this.#censusChunkIndex = idx;
      this.#censusOffset = chunkOffset;
      this.#censusBytes += HEADER_LEN + header.len;
    }
    return undefined;
  }

  #clearFrameDeadline(): void {
    if (this.#frameDeadline === undefined) return;
    clearTimeout(this.#frameDeadline);
    this.#frameDeadline = undefined;
  }
}

/**
 * Wakes every waiter parked on `wait()`. A single-slot signal drops the
 * first waiter when ping-reply and `quit()` both hit backpressure.
 */
export class DrainSignal {
  #waiters: Array<() => void> = [];

  fire(): void {
    const waiters = this.#waiters;
    this.#waiters = [];
    for (const waiter of waiters) waiter();
  }

  wait(): Promise<void> {
    return new Promise((resolve) => {
      this.#waiters.push(resolve);
    });
  }
}

async function writeOneFrame(
  socket: KipcSocket,
  drain: DrainSignal,
  kind: number,
  flags: number,
  channel: number,
  corr: number,
  payload: Uint8Array,
): Promise<void> {
  const header = encodeHeader(kind, flags, channel, corr, payload.length);
  const frame = new Uint8Array(header.length + payload.length);
  frame.set(header, 0);
  frame.set(payload, header.length);
  const deadlineAt = performance.now() + APP_LINK_IO_DEADLINE_MS;
  let offset = 0;
  while (offset < frame.length) {
    const remaining = deadlineAt - performance.now();
    if (remaining <= 0) {
      throw ioDeadlineExceeded();
    }
    const written = socket.write(frame.subarray(offset));
    if (written < 0) {
      throw kipcError("KELD-IPC-001", "socket closed during write");
    }
    offset += written;
    if (written === 0) {
      await withIoDeadline(drain.wait(), remaining);
    }
  }
}

/**
 * One-at-a-time frame writer. Concurrent `writeOneFrame` calls interleave
 * bytes on the stream. The first failure poisons the queue.
 */
export class WriteQueue {
  #chain: Promise<void> = Promise.resolve();
  #socket: KipcSocket;
  #drain: DrainSignal;
  #poison: Error | null = null;

  constructor(socket: KipcSocket, drain: DrainSignal) {
    this.#socket = socket;
    this.#drain = drain;
  }

  writeFrame(
    kind: number,
    flags: number,
    channel: number,
    corr: number,
    payload: Uint8Array,
  ): Promise<void> {
    // Admission failures emit no bytes and leave this queue usable. Only a
    // failure from the serialized write chain can imply a partial frame and
    // poison subsequent writes.
    if (payload.byteLength > MAX_FRAME_LEN) {
      return Promise.reject(payloadTooLarge());
    }
    if (this.#poison) {
      return Promise.reject(this.#poison);
    }
    const run = this.#chain.then(() => {
      if (this.#poison) {
        throw this.#poison;
      }
      return writeOneFrame(
        this.#socket,
        this.#drain,
        kind,
        flags,
        channel,
        corr,
        payload,
      );
    });
    this.#chain = run.then(
      () => undefined,
      () => {
        this.#poison ??= kipcError(
          "KELD-IPC-001",
          "write queue stopped after a previous write failed. Close the session and open a new app-link; do not send another frame after a truncated write.",
        );
      },
    );
    return run;
  }
}

export async function withIoDeadline<T>(
  promise: Promise<T>,
  deadlineMs: number = APP_LINK_IO_DEADLINE_MS,
): Promise<T> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const timeout = new Promise<never>((_, reject) => {
    timer = setTimeout(() => {
      reject(ioDeadlineExceeded());
    }, deadlineMs);
  });
  try {
    return await Promise.race([promise, timeout]);
  } finally {
    if (timer !== undefined) clearTimeout(timer);
    void promise.catch(() => undefined);
  }
}

/**
 * Connects the v0 app-link socket. Windows named pipes use the same `unix:`
 * option as Unix domain sockets (KEL-101); only the retained decimal diagnostic
 * port uses TCP loopback.
 */
export async function connectKipcSocket(
  endpoint: string,
  reader: FrameReader,
  drain: DrainSignal,
): Promise<KipcSocket> {
  const handlers = {
    binaryType: "uint8array" as const,
    data(_socket: unknown, data: Uint8Array) {
      reader.push(data);
    },
    drain(_socket: unknown) {
      drain.fire();
    },
    error(_socket: unknown, err: Error) {
      reader.fail(kipcError("KELD-IPC-001", err.message));
      drain.fire();
    },
    close(_socket: unknown) {
      reader.end(kipcError("KELD-IPC-001", "connection closed by peer"));
      drain.fire();
    },
    connectError(_socket: unknown, err: Error) {
      reader.fail(kipcError("KELD-IPC-001", err.message));
      drain.fire();
    },
  };
  const socket =
    process.platform === "win32" && !isWin32PipeEndpoint(endpoint)
      ? await Bun.connect({
          hostname: "127.0.0.1",
          port: parseWin32DiagnosticPort(endpoint),
          socket: handlers,
        })
      : await Bun.connect({
          unix: endpoint,
          socket: handlers,
        });
  return socket;
}

/** Encodes a `u32` as an unsigned LEB128 varint. Rejects anything outside that range. */
export function encodeVarint(n: number): Uint8Array {
  if (
    typeof n !== "number" ||
    !Number.isInteger(n) ||
    n < 0 ||
    n > 0xffff_ffff
  ) {
    throw kipcError(
      "KELD-IPC-003",
      `varint value must be an integer in [0, 4294967295], got ${typeof n === "number" ? n : typeof n}`,
    );
  }
  const bytes: number[] = [];
  let v = n;
  do {
    let byte = v % 128;
    v = Math.floor(v / 128);
    if (v !== 0) byte |= 0x80;
    bytes.push(byte);
  } while (v !== 0);
  return new Uint8Array(bytes);
}

/** Encodes an exact Rust u64 as an unsigned LEB128 varint without Number conversion. */
export function encodeU64Varint(n: bigint): Uint8Array {
  if (typeof n !== "bigint" || n < 0n || n > 0xffff_ffff_ffff_ffffn) {
    throw kipcError(
      "KELD-IPC-003",
      "u64 varint value must be a bigint in [0, 18446744073709551615]",
    );
  }
  const bytes: number[] = [];
  let value = n;
  do {
    let byte = Number(value & 0x7fn);
    value >>= 7n;
    if (value !== 0n) byte |= 0x80;
    bytes.push(byte);
  } while (value !== 0n);
  return new Uint8Array(bytes);
}

function decodeVarintAt(
  bytes: Uint8Array,
  offset: number,
  truncatedDetail: string,
): [number, number];
function decodeVarintAt(
  bytes: Uint8Array,
  offset: number,
  truncatedDetail: string,
  width: 64,
): [bigint, number];
function decodeVarintAt(
  bytes: Uint8Array,
  offset: number,
  truncatedDetail: string,
  width: 32 | 64 = 32,
): [number | bigint, number] {
  if (
    !intrinsicInteger(offset) ||
    offset < 0 ||
    offset > stateByteLength(bytes)
  ) {
    throw kipcError(
      "KELD-IPC-003",
      "varint offset must be an integer in [0, " +
        stateByteLength(bytes) +
        "], got " +
        offset,
    );
  }
  let result = 0;
  let wideResult: bigint | undefined;
  let placeValue = 1;
  let pos = offset;
  const maximumBytes = width === 32 ? 5 : 10;
  const finalMaximum = width === 32 ? 0x0f : 0x01;
  for (let byteIndex = 0; byteIndex < maximumBytes; byteIndex += 1) {
    if (pos >= stateByteLength(bytes))
      throw kipcError("KELD-IPC-003", truncatedDetail);
    const byte = bytes[pos];
    pos += 1;
    if (byteIndex === maximumBytes - 1 && byte > finalMaximum) {
      throw kipcError(
        "KELD-IPC-003",
        width === 32
          ? "u32 varint exceeds five bytes or overflows its fifth byte"
          : "u64 varint exceeds ten bytes or overflows its tenth byte",
      );
    }
    if (width === 32) result += (byte & 0x7f) * placeValue;
    else
      wideResult =
        (wideResult ?? 0n) |
        (intrinsicBigInt(byte & 0x7f) << intrinsicBigInt(byteIndex * 7));
    if ((byte & 0x80) === 0)
      return [width === 32 ? result : (wideResult ?? 0n), pos];
    placeValue *= 128;
  }
  throw kipcError(
    "KELD-IPC-003",
    width === 32
      ? "u32 varint exceeds five bytes"
      : "u64 varint exceeds ten bytes",
  );
}

/** Decode an exact Rust u64 as bigint; no Number conversion loses its precision. */
export function decodeU64Varint(
  bytes: Uint8Array,
  offset: number,
): [bigint, number] {
  return decodeVarintAt(bytes, offset, "truncated u64 varint", 64);
}

/** Decodes an unsigned LEB128 varint starting at `offset`. Returns `[value, nextOffset]`. */
export function decodeVarint(
  bytes: Uint8Array,
  offset: number,
): [number, number] {
  return decodeVarintAt(bytes, offset, "truncated varint");
}

/**
 * Reads one postcard string starting at `offset`; returns it with the index
 * one past its last byte. Preserves every Unicode scalar, including U+FEFF.
 */
export function decodePostcardStringAt(
  bytes: Uint8Array,
  offset: number,
): [string, number] {
  const lengthRecord = decodeVarintAt(
    bytes,
    offset,
    "truncated postcard string",
  );
  const len = lengthRecord[0];
  const afterLen = lengthRecord[1];
  const end = afterLen + len;
  if (end > stateByteLength(bytes)) {
    throw kipcError(
      "KELD-IPC-003",
      "postcard string length does not match payload",
    );
  }
  const text = new IntrinsicUint8Array(
    intrinsicApply(intrinsicBuffer, bytes, []),
    intrinsicApply(intrinsicByteOffset, bytes, []) + afterLen,
    len,
  );
  try {
    // A postcard String carries data, not a text-file encoding signature.
    // Preserve U+FEFF rather than consuming it as a byte-order mark.
    return [
      intrinsicApply(
        intrinsicTextDecode,
        new IntrinsicTextDecoder("utf-8", { fatal: true, ignoreBOM: true }),
        [text],
      ),
      end,
    ];
  } catch {
    throw kipcError("KELD-IPC-003", "invalid UTF-8 in postcard string");
  }
}

/**
 * A rejected privileged `Call`: the `Error` carries the registered `KELD-*`
 * code as a field, so callers branch on `code` instead of parsing `message`.
 */
export type KeldCallError = Error & {
  code: string;
  /** Decoder-marked peer ERR diagnostic; never authentication or effect certainty. */
  readonly origin?: "peer";
};

/** True when `e` is a rejected `Call` carrying a registered `KELD-*` code. */
export function isCallError(e: unknown): e is KeldCallError {
  if (!(e instanceof Error)) return false;
  const { code } = e as Error & { code?: unknown };
  return typeof code === "string" && code.startsWith("KELD-");
}

export function encodePostcardString(
  value: string,
  field = "postcard string",
): Uint8Array {
  if (typeof value !== "string") {
    throw kipcError("KELD-IPC-003", `${field} must be a string`);
  }
  for (let i = 0; i < value.length; i += 1) {
    const unit = value.charCodeAt(i);
    if (unit >= 0xd800 && unit <= 0xdbff) {
      const next = value.charCodeAt(i + 1);
      if (!(next >= 0xdc00 && next <= 0xdfff)) {
        throw kipcError(
          "KELD-IPC-003",
          `${field} contains an unpaired UTF-16 surrogate`,
        );
      }
      i += 1;
    } else if (unit >= 0xdc00 && unit <= 0xdfff) {
      throw kipcError(
        "KELD-IPC-003",
        `${field} contains an unpaired UTF-16 surrogate`,
      );
    }
  }
  const utf8 = new TextEncoder().encode(value);
  const prefix = encodeVarint(utf8.length);
  const out = new Uint8Array(prefix.length + utf8.length);
  out.set(prefix, 0);
  out.set(utf8, prefix.length);
  return out;
}

export function encodeCallError(code: string, message: string): Uint8Array {
  if (!code.startsWith("KELD-")) {
    throw kipcError(
      "KELD-IPC-003",
      "CallError code is not a KELD-* identifier",
    );
  }
  const encodedCode = encodePostcardString(code, "CallError code");
  const encodedMessage = encodePostcardString(message, "CallError message");
  const out = new Uint8Array(encodedCode.length + encodedMessage.length);
  out.set(encodedCode, 0);
  out.set(encodedMessage, encodedCode.length);
  return out;
}

export function decodeCallError(payload: Uint8Array): {
  code: string;
  message: string;
} {
  const codeRecord = decodePostcardStringAt(payload, 0);
  const code = codeRecord[0];
  const afterCode = codeRecord[1];
  const messageRecord = decodePostcardStringAt(payload, afterCode);
  const message = messageRecord[0];
  const end = messageRecord[1];
  if (end !== stateByteLength(payload)) {
    throw kipcError("KELD-IPC-003", "trailing bytes after CallError");
  }
  if (!intrinsicApply(intrinsicStartsWith, code, ["KELD-"])) {
    throw kipcError(
      "KELD-IPC-003",
      "CallError code is not a KELD-* identifier",
    );
  }
  return { code, message };
}

export function errorFromErrFrame(payload: Uint8Array): Error {
  if (stateByteLength(payload) === 0) {
    return kipcError("KELD-IPC-005", "peer sent Err with empty payload");
  }
  let call: { code: string; message: string };
  try {
    call = decodeCallError(payload);
  } catch {
    return kipcError(
      "KELD-IPC-005",
      "peer sent an Err payload that is not a CallError",
    );
  }
  const error = codedError(call.code, call.message);
  // The normal caller has validated the matching authenticated reply waiter.
  // Calling this public decoder alone does not authenticate supplied bytes.
  // Provenance is distinct from whether the Host committed, canceled or even
  // dispatched the operation; the original typed outcome/fix keeps that meaning.
  intrinsicDefineProperty(error, "origin", {
    __proto__: null,
    value: "peer",
    enumerable: false,
    writable: false,
    configurable: false,
  } as PropertyDescriptor);
  return error;
}

// ---------------------------------------------------------------------------
// GH-527 WorkerLink (spec docs/specs/gh527-worker-owned-blocking-call-transport.md).
//
// A transport Worker owns the role generation's one authenticated link. It
// drains the socket into one bounded, ordered SharedArrayBuffer ring, puts the
// one blocking reply in its own slot, and wakes a parked main thread with
// Atomics.notify. The Worker entry is this file (self-entry, §4.2); it runs only
// when `WorkerLink.open` passes WORKER_LINK_MARKER in `workerData`.
// ---------------------------------------------------------------------------

/** Default ring byte capacity (§4.3). */
export const DEFAULT_RING_BYTES = 1 << 20;
/** Default ring record capacity (§4.3). */
export const DEFAULT_RING_RECORDS = 16_384;
/** Default blocking-reply slot size (§4.3). */
export const DEFAULT_REPLY_BYTES = 1 << 16;
/** Largest ring byte capacity; keeps `(W - R) >>> 0` unambiguous (§4.3). */
export const MAX_RING_BYTES = 1 << 30;
/** Largest deadline `callBlocking` and `call` accept (§4.5). */
export const MAX_BLOCKING_CALL_DEADLINE_MS = 24 * 60 * 60 * 1000;
/**
 * Transport Worker heartbeat period while a call is parked; a parked main
 * re-checks at least this often.
 */
export const WORKER_HEARTBEAT_INTERVAL_MS = 100;
/** A heartbeat unchanged this long while parked is `KELD-IPC-025` (§4.5). */
export const WORKER_LIVENESS_WINDOW_MS = 1_000;
/** Abandoned (expired, unanswered) calls the Worker tracks before `KELD-IPC-027`. */
export const MAX_ABANDONED_CALLS = 256;

const MIN_RING_BYTES = 1 << 16;
const MIN_REPLY_BYTES = 4_096;
const CONTROL_BYTES = 64;
const CONTROL_WORDS = CONTROL_BYTES / 4;

/** Control-block word indices (§4.3). Words 2 and 15 are reserved and stay zero. */
export const WORKER_LINK_CONTROL = Object.freeze({
  SEQ: 0,
  STATE: 1,
  W_BYTES: 3,
  A_BYTES: 4,
  R_BYTES: 5,
  W_RECS: 6,
  R_RECS: 7,
  HEARTBEAT: 8,
  BLOCKING: 9,
  REPLY_READY: 10,
  REPLY_KIND: 11,
  REPLY_LEN: 12,
  REPLY_AT: 13,
  KICK: 14,
});
const SEQ = WORKER_LINK_CONTROL.SEQ;
const STATE = WORKER_LINK_CONTROL.STATE;
const W_BYTES = WORKER_LINK_CONTROL.W_BYTES;
const A_BYTES = WORKER_LINK_CONTROL.A_BYTES;
const R_BYTES = WORKER_LINK_CONTROL.R_BYTES;
const W_RECS = WORKER_LINK_CONTROL.W_RECS;
const R_RECS = WORKER_LINK_CONTROL.R_RECS;
const HEARTBEAT = WORKER_LINK_CONTROL.HEARTBEAT;
const BLOCKING = WORKER_LINK_CONTROL.BLOCKING;
const REPLY_READY = WORKER_LINK_CONTROL.REPLY_READY;
const REPLY_KIND = WORKER_LINK_CONTROL.REPLY_KIND;
const REPLY_LEN = WORKER_LINK_CONTROL.REPLY_LEN;
const REPLY_AT = WORKER_LINK_CONTROL.REPLY_AT;
const KICK = WORKER_LINK_CONTROL.KICK;

/** `STATE` values: the KELD-IPC number that ended the link (§4.5). */
const STATE_CLOSED = 22;
const STATE_WORKER_LOST = 25;
const STATE_OVERFLOW = 26;
const STATE_ABANDONED = 27;

/**
 * Message and fix guidance per terminal code (§4.4). Literal codes keep the
 * `crates/keld-cli/tests/error_registry.rs` scan exact.
 */
const TERMINAL_CODES: ReadonlyMap<number, { code: string; text: string }> =
  new Map([
    [
      STATE_CLOSED,
      {
        code: "KELD-IPC-022",
        text:
          "link closed before the host replied; no reply was received and the call's host effect is unknown. " +
          "Treat the call as not answered: the role's link is gone and cannot reconnect, so check the host log " +
          "for the close cause and do not retry on this link",
      },
    ],
    [
      STATE_WORKER_LOST,
      {
        code: "KELD-IPC-025",
        text:
          "transport Worker dead or unresponsive; the role's link is lost. The role cannot reconnect: report the " +
          "crash (the host restarts the role per its policy) and check the role log for the Worker's last error",
      },
    ],
    [
      STATE_OVERFLOW,
      {
        code: "KELD-IPC-026",
        text:
          "parked ring or reply slot full; the link was closed rather than drop a frame. Raise ringBytes, " +
          "ringRecords or replyBytes at WorkerLink.open, or reduce the host event rate toward this role; " +
          "retained events were delivered in order",
      },
    ],
    [
      STATE_ABANDONED,
      {
        code: "KELD-IPC-027",
        text:
          "too many unanswered calls; the link was closed rather than track another abandoned id. The host is " +
          "not answering this role's calls: check the host log for the stalled handler, and raise call deadlines " +
          "only if the host is slow rather than stuck. The role's link is gone and cannot reconnect",
      },
    ],
  ]);

/** Builds an `Error` that carries its registered code as a field. */
function codedError(code: string, message: string): KeldCallError {
  const error = new IntrinsicError(
    intrinsicApply(intrinsicStartsWith, message, [code])
      ? message
      : `${code}: ${message}`,
  );
  intrinsicDefineProperty(error, "code", {
    __proto__: null,
    value: code,
    enumerable: true,
    writable: true,
    configurable: true,
  } as PropertyDescriptor);
  return error as KeldCallError;
}

function terminalError(
  state: number,
  cause: string | undefined,
): KeldCallError {
  const entry = stateMapGet(TERMINAL_CODES, state);
  if (entry === undefined) {
    return codedError(
      "KELD-IPC-005",
      `link ended with an unknown state ${state}`,
    );
  }
  const detail = cause === undefined ? "" : ` (cause: ${cause})`;
  return codedError(entry.code, `${entry.code}: ${entry.text}${detail}`);
}

function errorText(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

/** The `KELD-*` code an error carries (its `code` field or leading code), else `KELD-IPC-005`. */
function keldCodeOf(err: unknown): string {
  if (isCallError(err)) return err.code;
  return /^KELD-[A-Z]+-\d{3}/.exec(errorText(err))?.[0] ?? "KELD-IPC-005";
}

/** An error's text without its leading `KELD-*` code, for a cause that states the code once. */
function uncodedText(err: unknown): string {
  return errorText(err).replace(/^KELD-[A-Z]+-\d{3}: /, "");
}

function codeOfText(text: string): string {
  const match = /^KELD-[A-Z]+-\d{3}/.exec(text);
  return match === null ? "KELD-IPC-001" : match[0];
}

function stateErrorData(error: unknown, name: string): unknown {
  if (
    error === null ||
    (typeof error !== "object" && typeof error !== "function") ||
    // A captured descriptor operation still invokes a Proxy's application trap.
    // The native brand predicate rejects even revoked proxies without hooks;
    // ordinary own-data diagnostics keep their existing code/text contract.
    intrinsicIsProxy(error)
  )
    return undefined;
  const descriptor = intrinsicDescriptor(error, name);
  return descriptor === undefined
    ? undefined
    : intrinsicDescriptor(descriptor, "value")?.value;
}
function stateErrorMessage(error: unknown): string {
  const message = stateErrorData(error, "message");
  return typeof message === "string"
    ? message
    : typeof error === "string"
      ? error
      : "state applier failed";
}
function stateFailureCode(error: unknown): string {
  const code = stateErrorData(error, "code");
  if (typeof code === "string") return code;
  const message = stateErrorData(error, "message");
  return typeof message === "string"
    ? (intrinsicApply(intrinsicExec, /^KELD-[A-Z]+-\d{3}/, [message])?.[0] ??
        "KELD-IPC-005")
    : "KELD-IPC-005";
}
function stateFailureText(error: unknown): string {
  const message = stateErrorData(error, "message");
  if (typeof message !== "string") return "state applier failed";
  const prefix = intrinsicApply(intrinsicExec, /^KELD-[A-Z]+-\d{3}: /, [
    message,
  ]);
  return prefix === null
    ? message
    : intrinsicApply(intrinsicSlice, message, [prefix[0].length]);
}

/** Role-supplied inbound frames beyond replies to its own calls; narrows, never grants (§4.7). */
export interface WorkerReceiveTable {
  /** Channels on which the host may send EVENT frames (correlation id 0). */
  readonly eventChannels: readonly number[];
  /** Host-originated CALL receivers, named by KEL-133 constructor, at most one per channel. */
  readonly callReceivers: readonly WorkerCallReceiver[];
}

/** Names a KEL-133 constructor; the Worker builds the policy, never the caller. */
export type WorkerCallReceiver =
  | { readonly policy: "echoReceiver" }
  | { readonly policy: "privilegedCallReceiver"; readonly channel: number };

/** How main answers one host CALL: REPLY bytes, or an ERR's encoded CallError. */
export interface WorkerCallReply {
  readonly kind: typeof FrameKind.Reply | typeof FrameKind.Err;
  readonly payload: Uint8Array;
}

/** `WorkerLink.open` options; bounds are fixed for the link's lifetime (§4.3). */
export interface WorkerLinkOptions {
  /** `KELD_APP_LINK` text; parsed only in the Worker. */
  readonly link: string;
  /** Role-supplied inbound table (§4.7). */
  readonly receive: WorkerReceiveTable;
  /** Ring byte capacity: a power of two from 65,536 to `MAX_RING_BYTES`. */
  readonly ringBytes?: number;
  /** Ring record capacity: a positive integer. */
  readonly ringRecords?: number;
  /** Blocking-reply slot size: an integer from 4,096 to `MAX_FRAME_LEN`. */
  readonly replyBytes?: number;
}

/** One `receive` table after validation: the policies the Worker selects from. */
export interface InboundTable {
  readonly eventChannels: ReadonlySet<number>;
  readonly callPolicies: ReadonlyMap<number, ReceivePolicy>;
}

/** One Worker-owned pending-CALL map entry (§4.5). */
export interface PendingCallEntry {
  readonly channel: number;
  readonly blocking: boolean;
  abandoned: boolean;
}

/** What the Worker does with one inbound frame after its policy admits it (§4.7). */
export type InboundAction = "ping" | "append" | "claim" | "discard";

/** A policy that admits no kind: validating under it is the §4.7 "no match" `KELD-IPC-005`. */
const NO_FRAME_POLICY: ReceivePolicy = {
  channel: HANDSHAKE_CHANNEL,
  kinds: [],
  corr: { rule: "zero" },
};

/**
 * The GH-527 §4.7 per-frame selection: trusted state (the frame's kind and
 * channel, the role's `receive` table and the Worker's pending-CALL map) picks
 * one existing-shape KEL-133 policy, and the unchanged validator then runs
 * under it. Wire bytes never select their own policy. A frame with no selected
 * policy gets one that admits no kind, so the validator's first check is the
 * `KELD-IPC-005`.
 */
export function selectInboundPolicy(
  header: FrameHeader,
  table: InboundTable,
  pending: ReadonlyMap<number, PendingCallEntry>,
): { policy: ReceivePolicy; action: InboundAction } {
  switch (header.kind) {
    case FrameKind.Ping:
      return {
        policy: RECEIVE_POLICIES.lifecycleEventReceiver,
        action: "ping",
      };
    case FrameKind.Reply:
    case FrameKind.Err: {
      const entry = pending.get(header.corr);
      if (entry === undefined)
        return { policy: NO_FRAME_POLICY, action: "append" };
      // An unallocated pending channel has no waiter: its reply is "no match".
      const policy =
        entry.channel === ECHO_CHANNEL
          ? echoReplyWaiter(header.corr)
          : isAllocatedChannel(entry.channel)
            ? replyWaiter(entry.channel, header.corr)
            : NO_FRAME_POLICY;
      if (entry.abandoned) return { policy, action: "discard" };
      return { policy, action: entry.blocking ? "claim" : "append" };
    }
    case FrameKind.Event:
      return table.eventChannels.has(header.channel)
        ? { policy: eventReceiver(header.channel), action: "append" }
        : { policy: NO_FRAME_POLICY, action: "append" };
    case FrameKind.Call:
      return {
        policy: table.callPolicies.get(header.channel) ?? NO_FRAME_POLICY,
        action: "append",
      };
    default:
      return { policy: NO_FRAME_POLICY, action: "append" };
  }
}

/** @internal Construct a typed local transport/admission failure without copying its code mapping. */
export function linkError(code: string, detail: string): KeldCallError {
  return codedError(code, `${code}: ${detail}`);
}

/** Runs a shared policy rule and re-raises its `kipcError` with the code as a field. */
function withCode<T>(rule: () => T): T {
  try {
    return rule();
  } catch (err) {
    const text = errorText(err);
    throw codedError(codeOfText(text), text);
  }
}

function requirePositiveInteger(
  name: string,
  value: number,
  min: number,
  max: number,
): number {
  if (
    typeof value !== "number" ||
    !Number.isInteger(value) ||
    value < min ||
    value > max
  ) {
    throw linkError(
      "KELD-IPC-005",
      `${name} must be an integer from ${min} to ${max}; got ${String(value)}`,
    );
  }
  return value;
}

function requireChannel(name: string, value: unknown): number {
  if (
    typeof value !== "number" ||
    !Number.isInteger(value) ||
    value < 1 ||
    value > 0xffff
  ) {
    throw linkError(
      "KELD-IPC-005",
      `${name} must be a channel from 1 to 65535; got ${String(value)}`,
    );
  }
  return value;
}

/** The validated, fixed configuration of one `WorkerLink` (§4.3, §4.7). */
interface WorkerLinkConfig {
  link: string;
  ringBytes: number;
  ringRecords: number;
  replyBytes: number;
  eventChannels: number[];
  callReceivers: Array<{
    policy: "echoReceiver" | "privilegedCallReceiver";
    channel: number;
  }>;
  table: InboundTable;
}

/** Validates every open bound and the `receive` table before the Worker spawns (§4.3, §4.7). */
function validateWorkerLinkOptions(
  options: WorkerLinkOptions,
): WorkerLinkConfig {
  if (options === null || typeof options !== "object") {
    throw linkError("KELD-IPC-005", "WorkerLink.open needs an options object");
  }
  if (typeof options.link !== "string") {
    throw linkError(
      "KELD-IPC-005",
      "WorkerLink.open needs the KELD_APP_LINK text as `link`",
    );
  }
  const ringBytes = options.ringBytes ?? DEFAULT_RING_BYTES;
  if (
    typeof ringBytes !== "number" ||
    !Number.isInteger(ringBytes) ||
    ringBytes < MIN_RING_BYTES ||
    ringBytes > MAX_RING_BYTES ||
    (ringBytes & (ringBytes - 1)) !== 0
  ) {
    throw linkError(
      "KELD-IPC-005",
      `ringBytes must be a power of two from ${MIN_RING_BYTES} to ${MAX_RING_BYTES}; got ${String(ringBytes)}`,
    );
  }
  const ringRecords = requirePositiveInteger(
    "ringRecords",
    options.ringRecords ?? DEFAULT_RING_RECORDS,
    1,
    Number.MAX_SAFE_INTEGER,
  );
  const replyBytes = requirePositiveInteger(
    "replyBytes",
    options.replyBytes ?? DEFAULT_REPLY_BYTES,
    MIN_REPLY_BYTES,
    MAX_FRAME_LEN,
  );
  const receive = options.receive;
  if (
    receive === null ||
    typeof receive !== "object" ||
    !Array.isArray(receive.eventChannels) ||
    !Array.isArray(receive.callReceivers)
  ) {
    throw linkError(
      "KELD-IPC-005",
      "receive must declare eventChannels and callReceivers arrays",
    );
  }
  const seen = new Set<number>();
  const claim = (channel: number | undefined): void => {
    if (channel === undefined) return;
    if (channel === HANDSHAKE_CHANNEL || seen.has(channel)) {
      throw linkError(
        "KELD-IPC-005",
        `receive table names channel ${channel} ${channel === HANDSHAKE_CHANNEL ? "(reserved for HELLO)" : "twice"}`,
      );
    }
    seen.add(channel);
  };
  const eventChannels: number[] = [];
  for (const value of receive.eventChannels) {
    const channel = requireChannel("an eventChannels entry", value);
    withCode(() => eventReceiver(channel));
    claim(channel);
    eventChannels.push(channel);
  }
  const callReceivers: WorkerLinkConfig["callReceivers"] = [];
  const callPolicies = new Map<number, ReceivePolicy>();
  for (const receiver of receive.callReceivers) {
    let policy: ReceivePolicy;
    if (receiver?.policy === "echoReceiver") {
      policy = RECEIVE_POLICIES.echoReceiver;
    } else if (receiver?.policy === "privilegedCallReceiver") {
      policy = privilegedCallReceiver(
        requireChannel("a privilegedCallReceiver channel", receiver.channel),
      );
    } else {
      throw linkError(
        "KELD-IPC-005",
        "a callReceivers entry must name echoReceiver or privilegedCallReceiver",
      );
    }
    claim(policy.channel);
    claim(policy.alsoChannel);
    callReceivers.push({ policy: receiver.policy, channel: policy.channel });
    callPolicies.set(policy.channel, policy);
    if (policy.alsoChannel !== undefined)
      callPolicies.set(policy.alsoChannel, policy);
  }
  return {
    link: options.link,
    ringBytes,
    ringRecords,
    replyBytes,
    eventChannels,
    callReceivers,
    table: { eventChannels: new Set(eventChannels), callPolicies },
  };
}

function inboundTable(
  eventChannels: readonly number[],
  callReceivers: WorkerLinkConfig["callReceivers"],
): InboundTable {
  const callPolicies = new Map<number, ReceivePolicy>();
  for (const receiver of callReceivers) {
    const policy =
      receiver.policy === "echoReceiver"
        ? RECEIVE_POLICIES.echoReceiver
        : privilegedCallReceiver(receiver.channel);
    callPolicies.set(policy.channel, policy);
    if (policy.alsoChannel !== undefined)
      callPolicies.set(policy.alsoChannel, policy);
  }
  return { eventChannels: new Set(eventChannels), callPolicies };
}

/** @internal Shared finite caller-deadline policy; public adapters validate before bootstrap. */
export function requireDeadline(deadlineMs: number): void {
  if (
    typeof deadlineMs !== "number" ||
    !Number.isFinite(deadlineMs) ||
    deadlineMs <= 0 ||
    deadlineMs > MAX_BLOCKING_CALL_DEADLINE_MS
  ) {
    throw linkError(
      "KELD-IPC-005",
      `a call deadline must be a finite number of milliseconds above 0 and at most ` +
        `${MAX_BLOCKING_CALL_DEADLINE_MS}; got ${String(deadlineMs)}. Every call needs a finite deadline`,
    );
  }
}

function requireOutboundFrame(channel: number, payload: Uint8Array): void {
  if (
    typeof channel !== "number" ||
    !Number.isInteger(channel) ||
    channel < 0 ||
    channel > 0xffff
  ) {
    throw linkError(
      "KELD-IPC-003",
      "frame channel must be an unsigned integer no greater than 65535",
    );
  }
  if (channel === HANDSHAKE_CHANNEL) {
    throw linkError("KELD-IPC-005", "channel 0 carries only HELLO");
  }
  if (!(payload instanceof Uint8Array)) {
    throw linkError("KELD-IPC-003", "frame payload must be a Uint8Array");
  }
  if (payload.byteLength > MAX_FRAME_LEN) {
    throw linkError(
      "KELD-IPC-004",
      `frame payload exceeds MAX_FRAME_LEN (${MAX_FRAME_LEN} bytes). ${FRAME_PAYLOAD_REMEDY}`,
    );
  }
}

/**
 * Build-time constant for release bundles (#528 T3). A release build of this
 * file defines `KELD_KIPC_RELEASE` as `true` (`Bun.build`'s `define`, with
 * syntax minification); the source and dev builds leave it undefined, so the
 * hooks stay, behind `KELD_KIPC_TEST_HOOKS=1`. Every test-hook site tests
 * `typeof KELD_KIPC_RELEASE === "undefined"` itself, because the bundler folds
 * that expression at each site and removes the branch, while it does not
 * inline a module constant that holds it in this file (measured, Bun 1.4.2;
 * `src/release-build.test.ts` pins the result).
 */
declare const KELD_KIPC_RELEASE: boolean | undefined;

/** Test-only words shared by main, the Worker and a test thread (criteria 8, 18, 26). */
export const WORKER_LINK_TEST_WORDS = Object.freeze({
  /** Main's liveness branch ran (count). */
  LIVENESS_BRANCH: 0,
  /** The Worker's exit handler ran (count). */
  EXIT_HANDLER: 1,
  /** Main's deadline compare-and-exchange on `BLOCKING` failed (set to 1, notified). */
  DEADLINE_CAS_FAILED: 2,
  /** Main's post-claim bound ran (count). */
  POST_CLAIM_BRANCH: 3,
  /** Word a wedged test Worker waits on. */
  WEDGE: 4,
  /** Free for the test's own synchronization. */
  TEST_0: 5,
  /** The Worker's claim compare-and-exchange on `BLOCKING` succeeded (set to 1, notified). */
  CLAIMED: 6,
  /** The Worker holds `KICK` and is about to wedge (`wedgeHoldingKick`; set to 1, notified). */
  KICK_HELD: 7,
  LENGTH: 8,
});

/** Fault the test Worker injects after it writes a blocking CALL (criteria 8 and 14). */
export interface WorkerBlockingFault {
  readonly kind: "throw" | "exit" | "wedge" | "stall-then-close";
  readonly delayMs: number;
  /** For `stall-then-close`: how long the Worker's loop stops before it closes. */
  readonly stallMs?: number;
}

/**
 * Test-only hooks; accepted only by `openWorkerLinkForTest`
 * (`src/test-hooks.ts`) under `KELD_KIPC_TEST_HOOKS=1`, and absent from a
 * release build.
 */
export interface WorkerLinkTestHooks {
  /** `WORKER_LINK_TEST_WORDS.LENGTH` words on a SharedArrayBuffer. */
  readonly words: Int32Array;
  /** Start value of every byte counter (criterion 25). */
  readonly counterStart?: number;
  /** Runs each time a dispatch task returns without requesting another (criterion 19). */
  readonly onDispatchIdle?: (rRecs: number, wRecs: number) => void;
  /** Runs on wake before the step-1 drain (criterion 25). */
  readonly beforeWakeDrain?: () => void;
  /** Runs in the park between the `REPLY_READY` and `STATE` loads (reply-then-close order). */
  readonly beforeStateCheck?: () => void;
  /**
   * Receives every dispatch task instead of running it, and runs it when it
   * chooses: withholding the task after wake lets an overdue `call()` timer run
   * first, an event-loop order the runtime does not specify (§4.6).
   */
  readonly deferDispatch?: (run: () => void) => void;
  /**
   * Runs in the park just before main's deadline compare-and-exchange on
   * `BLOCKING`. Holding it until the Worker sets `CLAIMED` makes "the claim
   * came first" a fact at any host round-trip speed (criteria 18 and 26).
   * Returning `false` skips the deadline step for this pass, so the park's own
   * `STATE` and liveness checks run first (a Worker that died before its claim).
   */
  readonly beforeDeadlineCas?: () => boolean;
  readonly onBlockingCall?: WorkerBlockingFault;
  /** Claim-step faults (criteria 18 and 26). */
  readonly claimFault?: "skip-publish" | "throw" | "stall-until-deadline-cas";
  /** Hold the Worker's message handling until `BLOCKING` is nonzero (criterion 20). */
  readonly holdMessagesUntilBlocking?: boolean;
  /** The Worker wedges right after it takes `KICK`, before it posts its kick (Fable review of #643). */
  readonly wedgeHoldingKick?: boolean;
  /** Runs when the transport Worker exits. */
  readonly onWorkerExit?: (code: number) => void;
  /**
   * Runs after the stamp check passed and before the transport Worker is
   * spawned (#653). Removing the module's file here proves that the Worker's
   * self-entry loads that file itself, past the check that already read it.
   */
  readonly beforeWorkerSpawn?: () => void;
}

interface WorkerHookData {
  words: SharedArrayBuffer;
  onBlockingCall?: WorkerBlockingFault;
  claimFault?: WorkerLinkTestHooks["claimFault"];
  holdMessagesUntilBlocking?: boolean;
  wedgeHoldingKick?: boolean;
}

const WORKER_LINK_MARKER = "keld-kipc-worker-link/v1";

/**
 * The file names this module may run from (GH-527 §4.2): the canonical
 * `transport.ts`, or the `kipc-transport.ts` an app stages beside its entry.
 * The transport Worker's entry is this module's own file, so a module that a
 * bundler inlined into an app entry would start a Worker running that whole
 * app; `WorkerLink.open` refuses it instead.
 */
const TRANSPORT_FILE = /^(?:kipc-)?transport\.(?:ts|js|mjs)$/;

/**
 * The first line of every file a transport Worker may evaluate (#653, GH-527
 * §4.13): this prefix, then the lowercase hex SHA-256 of exactly the bytes after
 * that line. A name proves nothing, because a bundle can be named `transport.js`.
 * A bundle cannot carry a valid stamp by accident, because its bytes are not the
 * stamped bytes; anything that stages the transport stamps what it writes.
 */
export const TRANSPORT_STAMP_PREFIX = "// @keld/kipc-transport sha256:";

const STAMP_DIGEST = /^[0-9a-f]{64}$/;

function sha256Hex(bytes: string | Uint8Array): string {
  return new Bun.CryptoHasher("sha256").update(bytes).digest("hex");
}

/** Returns `unstamped`, the whole file after its stamp line, behind that stamp line. */
export function stampTransport(unstamped: string): string {
  return `${TRANSPORT_STAMP_PREFIX}${sha256Hex(unstamped)}\n${unstamped}`;
}

/**
 * Throws `KELD-IPC-005` unless `source` starts with a stamp line whose digest is
 * the SHA-256 of exactly the bytes after that line. `file` names it in the error.
 */
export function verifyTransportStamp(source: Uint8Array, file: string): void {
  const newline = source.indexOf(0x0a);
  const line =
    newline < 0 ? "" : new TextDecoder().decode(source.subarray(0, newline));
  const digest = line.startsWith(TRANSPORT_STAMP_PREFIX)
    ? line.slice(TRANSPORT_STAMP_PREFIX.length)
    : "";
  if (
    !STAMP_DIGEST.test(digest) ||
    digest !== sha256Hex(source.subarray(newline + 1))
  ) {
    throw linkError(
      "KELD-IPC-005",
      `the kipc transport file \`${file}\` is not the stamped canonical transport (line 1 must be ` +
        `\`${TRANSPORT_STAMP_PREFIX}<sha256 of the rest of the file>\`), so the transport Worker would evaluate ` +
        "foreign code: a bundle, an edited copy, or a stale stamp. Write the transport with `keld create` (or run " +
        "`bun run echo:generate` in the Keld repo), stage it as its own file, and never bundle it",
    );
  }
}

/**
 * Checks this module's own file stamp before any transport Worker can evaluate
 * that file (#653). The bytes come from the module loader (a text import of this
 * module's own URL), the same reader the Worker's self-entry uses, not from the
 * Node filesystem module, which a scaffolded app never imports (KEL-71).
 */
async function requireStampedTransportFile(file: string): Promise<void> {
  let text: string;
  try {
    const own = (await import(import.meta.url, { with: { type: "text" } })) as {
      default: unknown;
    };
    if (typeof own.default !== "string")
      throw new TypeError("the text import returned no string");
    text = own.default;
  } catch (err) {
    throw linkError(
      "KELD-IPC-005",
      `the kipc transport cannot read its own file \`${file}\` to check its stamp (${uncodedText(err)}), and the ` +
        "transport Worker would evaluate that file. Stage the transport as a readable file beside the entry",
    );
  }
  verifyTransportStamp(new TextEncoder().encode(text), file);
}

/** The staged file's name; `WorkerLink.open` then checks its stamp (#653). */
function requireStagedTransport(): string {
  // A transport Worker evaluating this module again (a bundle that carries app
  // code) must never open a link of its own: that would recurse.
  if (isWorkerLinkBoot(workerData)) {
    throw linkError(
      "KELD-IPC-005",
      "WorkerLink.open ran inside a transport Worker: the transport was bundled with app code, which the " +
        "Worker evaluated. Stage the transport as src/kipc-transport.ts beside the entry and import it",
    );
  }
  // A bundle run as the process entry is that entry, whatever its file name.
  if (Bun.main === import.meta.path) {
    throw linkError(
      "KELD-IPC-005",
      "the kipc transport is the process entry: it was bundled into the app entry, so the transport Worker " +
        "would load the whole app. Stage it as src/kipc-transport.ts beside the entry and import it",
    );
  }
  const file = new URL(import.meta.url).pathname.split("/").pop() ?? "";
  if (!TRANSPORT_FILE.test(file)) {
    throw linkError(
      "KELD-IPC-005",
      `the kipc transport runs from \`${file}\`, not its own staged file: the transport Worker would load that ` +
        "whole file. Stage the transport as src/kipc-transport.ts beside the entry and import it; never bundle " +
        "it into the app entry",
    );
  }
  return file;
}

interface WorkerLinkBoot {
  marker: typeof WORKER_LINK_MARKER;
  sab: SharedArrayBuffer;
  link: string;
  ringBytes: number;
  ringRecords: number;
  replyBytes: number;
  eventChannels: number[];
  callReceivers: WorkerLinkConfig["callReceivers"];
  causePort: MessagePort;
  hooks?: WorkerHookData;
}

type ToWorker =
  | {
      t: "call";
      corr: number;
      channel: number;
      payload: Uint8Array;
      blocking: boolean;
    }
  | { t: "event"; channel: number; payload: Uint8Array }
  | {
      t: "answer";
      channel: number;
      corr: number;
      kind: number;
      payload: Uint8Array;
    }
  | { t: "abandon"; corr: number }
  | { t: "close" };

type FromWorker =
  { t: "open" } | { t: "open-failed"; message: string } | { t: "kick" };

/**
 * A compat EVENT payload above this travels beside the ring (GH-545). The ring
 * keeps its record header, so order and release are unchanged, and a role that
 * never receives a document does not pay for a document-sized ring.
 */
const DETACHED_PAYLOAD_BYTES = 65_536;

function isDetached(header: FrameHeader): boolean {
  return (
    header.channel === COMPAT_CONTROL_CHANNEL &&
    header.kind === FrameKind.Event &&
    header.len > DETACHED_PAYLOAD_BYTES
  );
}

/** Ring bytes one record occupies. */
function recordBytes(header: FrameHeader): number {
  return HEADER_LEN + (isDetached(header) ? 0 : header.len);
}

/** A cause the Worker posts before its `STATE` compare-and-exchange (§4.4 detail). */
interface WorkerCause {
  state: number;
  detail: string;
}

function isWorkerLinkBoot(data: unknown): data is WorkerLinkBoot {
  return (
    data !== null &&
    typeof data === "object" &&
    (data as { marker?: unknown }).marker === WORKER_LINK_MARKER
  );
}

function readU32(bytes: Uint8Array, mask: number, pos: number): number {
  return (
    (bytes[pos & mask] |
      (bytes[(pos + 1) & mask] << 8) |
      (bytes[(pos + 2) & mask] << 16) |
      (bytes[(pos + 3) & mask] << 24)) >>>
    0
  );
}

/** Reads the 16-byte frame header of the ring record starting at counter `pos`. */
function ringHeader(ring: Uint8Array, mask: number, pos: number): FrameHeader {
  return {
    kind: ring[(pos + 3) & mask],
    flags: ring[(pos + 4) & mask] | (ring[(pos + 5) & mask] << 8),
    channel: ring[(pos + 6) & mask] | (ring[(pos + 7) & mask] << 8),
    corr: readU32(ring, mask, pos + 8),
    len: readU32(ring, mask, pos + 12),
  };
}

/** Copies `len` ring bytes starting at counter `pos` into a fresh array. */
function ringCopy(
  ring: Uint8Array,
  mask: number,
  pos: number,
  len: number,
): Uint8Array {
  const out = new IntrinsicUint8Array(len);
  for (let index = 0; index < len; index += 1)
    out[index] = ring[(pos + index) & mask];
  return out;
}

let workerLinkOpened = false;

interface PendingAsyncCall {
  resolve: (bytes: Uint8Array) => void;
  reject: (err: Error) => void;
  timer: ReturnType<typeof setTimeout>;
}

/**
 * The role's one link, owned by a transport Worker (GH-527 §4.5).
 *
 * Every main-thread frame passes through the Worker. Outbound frames are
 * posted to it in send order; inbound frames reach main through the ring (the
 * blocking reply through its slot). `callBlocking` parks the calling thread and
 * returns the host's real REPLY bytes or throws a `KeldCallError`; it never
 * returns a fabricated value.
 */
export class WorkerLink {
  readonly #ctrl: Int32Array;
  readonly #slot: Uint8Array;
  readonly #ring: Uint8Array;
  readonly #mask: number;
  /** @internal Upper bound already imposed by normalized ring bytes/records. */
  declare readonly stateFactCapacity: number;
  readonly #worker: Worker;
  readonly #causePort: MessagePort;
  readonly #table: InboundTable;
  readonly #hooks: WorkerLinkTestHooks | undefined;
  readonly #pending = new Map<number, PendingAsyncCall>();
  readonly #appliers = stateMap<number, (payload: Uint8Array) => void>();
  readonly #listeners = new Map<number, Set<(payload: Uint8Array) => void>>();
  /** One framework consumer whose receipt follows this ring's physical release. */
  #releasedEventHandler:
    | { channel: number; dispatch: (payload: Uint8Array) => () => void }
    | undefined;
  readonly #callHandlers = new Map<
    number,
    (payload: Uint8Array) => Promise<WorkerCallReply>
  >();
  readonly #endListeners = new Set<(error: KeldCallError) => void>();
  #nextCorr = 1;
  #blockingInFlight = false;
  #applying = false;
  #blockingCorr = 0;
  #localCause: string | undefined;
  #workerCause: string | undefined;
  /** Received ahead of its record; the Worker keeps at most one outstanding. */
  #detachedPayload: Uint8Array | undefined;
  #deliveryStopAt: number | undefined;
  #deliveryStopped = false;
  #finalized = false;
  #terminated = false;
  #opened:
    | { resolve: (link: WorkerLink) => void; reject: (err: Error) => void }
    | undefined;

  // The only path to the private open with hooks: a seam that `src/test-hooks.ts`
  // reads. A release build has neither the seam nor any hook branch.
  static {
    if (typeof KELD_KIPC_RELEASE === "undefined") {
      const seam = (
        options: WorkerLinkOptions,
        hooks: WorkerLinkTestHooks,
      ): Promise<{ link: WorkerLink; control: Int32Array }> => {
        if (process.env.KELD_KIPC_TEST_HOOKS !== "1") {
          return Promise.reject(
            linkError(
              "KELD-IPC-005",
              "openWorkerLinkForTest runs only under KELD_KIPC_TEST_HOOKS=1; roles open their link with WorkerLink.open",
            ),
          );
        }
        if (
          !(hooks?.words instanceof Int32Array) ||
          !(hooks.words.buffer instanceof SharedArrayBuffer) ||
          hooks.words.length < WORKER_LINK_TEST_WORDS.LENGTH
        ) {
          return Promise.reject(
            linkError(
              "KELD-IPC-005",
              "test hooks need WORKER_LINK_TEST_WORDS.LENGTH Int32 words on a SharedArrayBuffer",
            ),
          );
        }
        return WorkerLink.#open(options, hooks).then((link) => ({
          link,
          control: link.#ctrl,
        }));
      };
      (globalThis as unknown as Record<symbol, unknown>)[
        Symbol.for("keld.kipc.worker-link-test-seam/v1")
      ] = seam;
    }
  }

  private constructor(
    sab: SharedArrayBuffer,
    config: WorkerLinkConfig,
    worker: Worker,
    causePort: MessagePort,
    hooks: WorkerLinkTestHooks | undefined,
  ) {
    this.#ctrl = new IntrinsicInt32Array(sab, 0, CONTROL_WORDS);
    this.#slot = new IntrinsicUint8Array(sab, CONTROL_BYTES, config.replyBytes);
    this.#ring = new IntrinsicUint8Array(
      sab,
      CONTROL_BYTES + config.replyBytes,
      config.ringBytes,
    );
    this.#mask = config.ringBytes - 1;
    intrinsicDefineProperty(this, "stateFactCapacity", {
      __proto__: null,
      value: intrinsicMin(
        config.ringRecords,
        intrinsicFloor(config.ringBytes / HEADER_LEN),
      ),
    } as PropertyDescriptor);
    this.#worker = worker;
    this.#causePort = causePort;
    this.#table = config.table;
    this.#hooks = typeof KELD_KIPC_RELEASE === "undefined" ? hooks : undefined;
    worker.on("message", (message: FromWorker) =>
      this.#onWorkerMessage(message),
    );
    worker.on("error", (err: Error) =>
      this.#onWorkerGone(`transport Worker error: ${errorText(err)}`),
    );
    worker.on("exit", (code: number) => {
      this.#onWorkerGone(`transport Worker exited with code ${code}`);
      if (typeof KELD_KIPC_RELEASE === "undefined")
        this.#hooks?.onWorkerExit?.(code);
    });
  }

  /** Spawns the transport Worker, which connects and completes HELLO. At most once per realm. */
  static open(options: WorkerLinkOptions): Promise<WorkerLink> {
    return WorkerLink.#open(options, undefined);
  }

  static async #open(
    options: WorkerLinkOptions,
    hooks: WorkerLinkTestHooks | undefined,
  ): Promise<WorkerLink> {
    if (
      typeof intrinsicChannelPort1 !== "function" ||
      typeof intrinsicChannelPort2 !== "function"
    ) {
      throw linkError(
        "KELD-IPC-005",
        "This runtime has no early-captured MessageChannel accessor pair. Open the app link under the qualified Bun runtime",
      );
    }
    const config = validateWorkerLinkOptions(options);
    // The name is not identity: a bundle named transport.js passes every check
    // in requireStagedTransport, so the file's bytes must be the stamped
    // transport before the Worker that would evaluate them exists (#653).
    await requireStampedTransportFile(requireStagedTransport());
    if (workerLinkOpened) {
      throw linkError(
        "KELD-IPC-005",
        "WorkerLink.open runs at most once per realm: a role generation has one link. Reuse the open WorkerLink",
      );
    }
    workerLinkOpened = true;
    const sab = new IntrinsicSharedArrayBuffer(
      CONTROL_BYTES + config.replyBytes + config.ringBytes,
    );
    if (
      typeof KELD_KIPC_RELEASE === "undefined" &&
      hooks?.counterStart !== undefined
    ) {
      const ctrl = new IntrinsicInt32Array(sab, 0, CONTROL_WORDS);
      for (const word of [W_BYTES, A_BYTES, R_BYTES])
        atomicStore(ctrl, word, hooks.counterStart | 0);
    }
    const channel = new IntrinsicMessageChannel();
    const port1 = intrinsicApply(
      intrinsicChannelPort1,
      channel,
      [],
    ) as MessagePort;
    const port2 = intrinsicApply(
      intrinsicChannelPort2,
      channel,
      [],
    ) as MessagePort;
    const boot: WorkerLinkBoot = {
      marker: WORKER_LINK_MARKER,
      sab,
      link: config.link,
      ringBytes: config.ringBytes,
      ringRecords: config.ringRecords,
      replyBytes: config.replyBytes,
      eventChannels: config.eventChannels,
      callReceivers: config.callReceivers,
      causePort: port2,
      hooks:
        typeof KELD_KIPC_RELEASE !== "undefined" || hooks === undefined
          ? undefined
          : {
              words: hooks.words.buffer as SharedArrayBuffer,
              onBlockingCall: hooks.onBlockingCall,
              claimFault: hooks.claimFault,
              holdMessagesUntilBlocking: hooks.holdMessagesUntilBlocking,
              wedgeHoldingKick: hooks.wedgeHoldingKick,
            },
    };
    if (typeof KELD_KIPC_RELEASE === "undefined") hooks?.beforeWorkerSpawn?.();
    const worker = new Worker(new URL(import.meta.url), {
      workerData: boot,
      transferList: [port2],
    });
    const link = new WorkerLink(sab, config, worker, port1, hooks);
    return new Promise((resolve, reject) => {
      link.#opened = { resolve, reject };
    });
  }

  /** Parks the calling thread; returns the host REPLY bytes or throws a KeldCallError. */
  callBlocking(
    channel: number,
    payload: Uint8Array,
    deadlineMs: number,
  ): Uint8Array {
    requireDeadline(deadlineMs);
    if (this.#blockingInFlight || this.#applying) {
      throw linkError(
        "KELD-IPC-005",
        "a blocking call is already in flight, or a state applier is running; an applier must not call callBlocking",
      );
    }
    requireOutboundFrame(channel, payload);
    this.#throwIfTerminal();
    this.#blockingInFlight = true;
    try {
      const corr = this.#allocateCorr();
      this.#blockingCorr = corr;
      atomicStore(this.#ctrl, BLOCKING, corr | 0);
      this.#post({ t: "call", corr, channel, payload, blocking: true });
      return this.#park(corr, deadlineMs);
    } finally {
      this.#blockingCorr = 0;
      this.#blockingInFlight = false;
    }
  }

  /** @internal Read-only admission observation; never a Host/native authority. */
  get callAdmissionOpen(): boolean {
    return (
      atomicLoad(this.#ctrl, STATE) === 0 &&
      !this.#finalized &&
      !this.#terminated
    );
  }

  /** Same correlation and ring path, Promise-shaped, for non-blocking callers. */
  call(
    channel: number,
    payload: Uint8Array,
    deadlineMs: number,
  ): Promise<Uint8Array> {
    try {
      requireDeadline(deadlineMs);
      requireOutboundFrame(channel, payload);
      this.#throwIfTerminal();
    } catch (err) {
      return Promise.reject(err);
    }
    const corr = this.#allocateCorr();
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        if (this.#pending.get(corr)?.timer !== timer) return;
        // A reply retained in the ring before this decision is the call's
        // answer, whichever task the event loop ran first after a park (§4.6):
        // run the dispatch step first, exactly as the dispatch task would.
        this.#drainRing();
        if (this.#pending.get(corr)?.timer !== timer) return;
        // The link already ended: every end path requests a dispatch task,
        // whose finalize rejects this call with the code STATE records (§4.6),
        // never 006, and no abandon goes to an ended Worker.
        if (atomicLoad(this.#ctrl, STATE) !== 0) return;
        this.#pending.delete(corr);
        this.#post({ t: "abandon", corr });
        reject(
          linkError(
            "KELD-IPC-006",
            `call deadline of ${deadlineMs} ms expired with no host reply`,
          ),
        );
      }, deadlineMs);
      this.#pending.set(corr, { resolve, reject, timer });
      this.#post({ t: "call", corr, channel, payload, blocking: false });
    });
  }

  /** Sends one EVENT through the Worker's write queue, in send order. */
  sendEvent(channel: number, payload: Uint8Array): void {
    requireOutboundFrame(channel, payload);
    this.#throwIfTerminal();
    this.#post({ t: "event", channel, payload });
  }

  /** Framework-only synchronous state applier; at most one per channel; never user code. */
  setStateApplier(
    channel: number,
    applier: (payload: Uint8Array) => void,
  ): void {
    this.#requireEventChannel(channel);
    if (stateMapHas(this.#appliers, channel)) {
      throw linkError(
        "KELD-IPC-005",
        `channel ${channel} already has a state applier`,
      );
    }
    stateMapSet(this.#appliers, channel, applier);
  }

  /** Framework-only answer to host CALLs on a `receive.callReceivers` channel; at most one per channel. */
  setCallHandler(
    channel: number,
    handler: (payload: Uint8Array) => Promise<WorkerCallReply>,
  ): void {
    if (!this.#table.callPolicies.has(channel)) {
      throw linkError(
        "KELD-IPC-005",
        `receive.callReceivers does not name channel ${channel}`,
      );
    }
    if (this.#callHandlers.has(channel)) {
      throw linkError(
        "KELD-IPC-005",
        `channel ${channel} already has a call handler`,
      );
    }
    this.#callHandlers.set(channel, handler);
  }

  /** Registers an EVENT listener; it runs after the caller's synchronous continuation. */
  onEvent(
    channel: number,
    listener: (payload: Uint8Array) => void,
  ): () => void {
    this.#requireEventChannel(channel);
    if (this.#releasedEventHandler?.channel === channel) {
      throw linkError("KELD-IPC-005", "EVENT already has a post-ring consumer");
    }
    let set = this.#listeners.get(channel);
    if (set === undefined) {
      set = new Set();
      this.#listeners.set(channel, set);
    }
    set.add(listener);
    return () => {
      set.delete(listener);
    };
  }

  /** One framework consumer; its returned receipt runs after R_BYTES/R_RECS advance. */
  onEventAfterRingRelease(
    channel: number,
    dispatch: (payload: Uint8Array) => () => void,
  ): () => void {
    this.#requireEventChannel(channel);
    if (
      this.#releasedEventHandler !== undefined ||
      (this.#listeners.get(channel)?.size ?? 0) > 0
    ) {
      throw linkError("KELD-IPC-005", "EVENT already has a consumer");
    }
    const owner = { channel, dispatch };
    this.#releasedEventHandler = owner;
    return () => {
      if (this.#releasedEventHandler === owner)
        this.#releasedEventHandler = undefined;
    };
  }

  /**
   * Runs `listener` once with the error that ended the link, in a task after
   * the link ended, every retained record was delivered and every pending call
   * rejected (their rejection handlers run first). That error is the typed
   * failure when the end had one (`KELD-IPC-005` for a frame the session
   * refused, `KELD-IPC-006` for a stalled frame, an applier's own code), else
   * the recorded code: `KELD-IPC-022` for a plain close, 25 to 27 for a lost
   * Worker, a full ring or too many abandoned calls. Pending calls still
   * reject with the recorded code (§4.4). A listener added later runs in a
   * later task. One that throws is isolated, as an EVENT listener is. Returns
   * a function that removes it.
   */
  onEnd(listener: (error: KeldCallError) => void): () => void {
    if (!this.#finalized) {
      this.#endListeners.add(listener);
      return () => {
        this.#endListeners.delete(listener);
      };
    }
    const state = atomicLoad(this.#ctrl, STATE);
    let removed = false;
    intrinsicSetImmediate(() => {
      if (!removed) listener(this.#endError(state));
    });
    return () => {
      removed = true;
    };
  }

  /** Ends the link; pending calls reject with `KELD-IPC-022` once retained records are delivered. */
  close(): void {
    if (this.#recordMain(STATE_CLOSED, "WorkerLink.close() ended the link")) {
      this.#post({ t: "close" });
    }
    this.#forceDispatch();
  }

  #requireEventChannel(channel: number): void {
    if (!this.#table.eventChannels.has(channel)) {
      throw linkError(
        "KELD-IPC-005",
        `receive.eventChannels does not name channel ${channel}`,
      );
    }
  }

  #post(message: ToWorker): void {
    // The node Worker wrapper looks up its hidden public port's method late.
    // Reuse our existing owned port with one native FIFO for all ToWorker data.
    intrinsicApply(intrinsicPortPost, this.#causePort, [message]);
  }

  #allocateCorr(): number {
    for (;;) {
      const corr = this.#nextCorr;
      this.#nextCorr = corr === 0xffff_ffff ? 1 : corr + 1;
      if (corr !== this.#blockingCorr && !this.#pending.has(corr)) return corr;
    }
  }

  /** Records a main-side terminal code; the first compare-and-exchange on `STATE` wins (§4.5). */
  #recordMain(state: number, cause: string): boolean {
    if (atomicCompareExchange(this.#ctrl, STATE, 0, state) !== 0) return false;
    this.#localCause = cause;
    atomicAdd(this.#ctrl, SEQ, 1);
    atomicNotify(this.#ctrl, SEQ);
    return true;
  }

  /** The error for the code `STATE` records, with the cause its recorder gave. */
  #terminalError(state: number): KeldCallError {
    return terminalError(
      state,
      this.#localCause ?? this.#readWorkerCause(state),
    );
  }

  #readWorkerCause(state: number): string | undefined {
    while (this.#workerCause === undefined) {
      const received = receiveMessageOnPort(this.#causePort);
      if (received === undefined) break;
      const cause = received.message as WorkerCause | Uint8Array;
      if (stateIsUint8Array(cause)) {
        this.#detachedPayload = cause;
        continue;
      }
      if (cause.state === state) this.#workerCause = cause.detail;
    }
    return this.#workerCause;
  }

  /**
   * One record's payload, for its state applier and then its delivery. A
   * detached payload is kept until `#drainRing` releases the record; the Worker
   * admits no second one before that. `undefined` means the link has failed.
   */
  #recordPayload(pos: number, header: FrameHeader): Uint8Array | undefined {
    if (!isDetached(header))
      return ringCopy(this.#ring, this.#mask, pos + HEADER_LEN, header.len);
    while (this.#detachedPayload === undefined) {
      const received = receiveMessageOnPort(this.#causePort);
      if (received === undefined) break;
      const message = received.message as WorkerCause | Uint8Array;
      if (stateIsUint8Array(message)) this.#detachedPayload = message;
      else this.#workerCause ??= message.detail;
    }
    const payload = this.#detachedPayload;
    if (payload !== undefined && stateByteLength(payload) === header.len)
      return payload;
    this.#deliveryStopAt = pos;
    this.#deliveryStopped = true;
    this.#failLink("a detached EVENT record has no matching payload");
    return undefined;
  }

  /**
   * The error `onEnd` reports: the typed failure that ended the link when it
   * had one (a refused or stalled frame, an applier's own code), else the
   * recorded code: `KELD-IPC-022` for a plain close, 25 to 27 for the others.
   */
  #endError(state: number): KeldCallError {
    const cause = this.#localCause ?? this.#readWorkerCause(state);
    if (state === STATE_CLOSED && cause !== undefined) {
      const code = /^KELD-[A-Z]+-\d{3}/.exec(cause)?.[0];
      if (
        code !== undefined &&
        code !== "KELD-IPC-001" &&
        code !== "KELD-IPC-022"
      ) {
        return codedError(code, cause);
      }
    }
    return terminalError(state, cause);
  }

  #throwIfTerminal(): void {
    const state = atomicLoad(this.#ctrl, STATE);
    if (state !== 0) throw this.#terminalError(state);
  }

  /** Fails the link from main with a session-contract violation, recorded as 22 (§4.4). */
  /**
   * Fails the link from main, recorded as 22 (§4.4). The cause is `code`:
   * `KELD-IPC-005` for a session-contract violation, or the typed code that a
   * throwing applier or call handler raised.
   */
  #failLink(detail: string, code = "KELD-IPC-005"): void {
    const cause = `${code}: ${detail}`;
    if (this.#recordMain(STATE_CLOSED, cause)) {
      intrinsicApply(intrinsicConsoleError, intrinsicConsole, [
        `kipc WorkerLink: ${cause}`,
      ]);
      this.#post({ t: "close" });
    }
    this.#forceDispatch();
  }

  /**
   * Takes the dispatcher whatever `KICK` holds, so an end that main records
   * always finalizes: a wedged Worker can hold `KICK` set and never post its
   * kick (§4.6). A second dispatch task is harmless.
   */
  #forceDispatch(): void {
    atomicStore(this.#ctrl, KICK, 1);
    intrinsicSetImmediate(() => this.#runDispatchTask());
  }

  #terminateWorker(): void {
    if (this.#terminated) return;
    this.#terminated = true;
    void intrinsicApply(intrinsicTerminate, this.#worker, []);
  }

  /** Main's wait loop (§4.5 step 3). */
  #park(corr: number, deadlineMs: number): Uint8Array {
    const ctrl = this.#ctrl;
    const words =
      typeof KELD_KIPC_RELEASE === "undefined" ? this.#hooks?.words : undefined;
    const started = intrinsicApply(intrinsicNow, intrinsicPerformance, []);
    const deadlineAt = started + deadlineMs;
    let heartbeat = atomicLoad(ctrl, HEARTBEAT);
    let heartbeatAt = started;
    let claimedAt: number | undefined;
    for (;;) {
      const seen = atomicLoad(ctrl, SEQ);
      if (atomicLoad(ctrl, REPLY_READY) === 1) return this.#takeReply();
      if (typeof KELD_KIPC_RELEASE === "undefined")
        this.#hooks?.beforeStateCheck?.();
      if (atomicLoad(ctrl, STATE) !== 0) return this.#endPark(corr);
      const now = intrinsicApply(intrinsicNow, intrinsicPerformance, []);
      const beat = atomicLoad(ctrl, HEARTBEAT);
      if (beat !== heartbeat) {
        heartbeat = beat;
        heartbeatAt = now;
      } else if (now - heartbeatAt >= WORKER_LIVENESS_WINDOW_MS) {
        if (typeof KELD_KIPC_RELEASE === "undefined" && words !== undefined) {
          atomicAdd(words, WORKER_LINK_TEST_WORDS.LIVENESS_BRANCH, 1);
        }
        this.#recordMain(
          STATE_WORKER_LOST,
          `the transport Worker heartbeat did not move for ${WORKER_LIVENESS_WINDOW_MS} ms while a call was parked`,
        );
        this.#terminateWorker();
        this.#requestDispatch();
        return this.#endPark(corr);
      }
      if (claimedAt === undefined && now >= deadlineAt) {
        if (
          typeof KELD_KIPC_RELEASE === "undefined" &&
          this.#hooks?.beforeDeadlineCas?.() === false
        )
          continue;
        if (atomicCompareExchange(ctrl, BLOCKING, corr | 0, 0) === (corr | 0)) {
          this.#post({ t: "abandon", corr });
          throw linkError(
            "KELD-IPC-006",
            `blocking call deadline of ${deadlineMs} ms expired with no host reply`,
          );
        }
        // The Worker already claimed the reply: wait for its publish, bounded.
        claimedAt = intrinsicApply(intrinsicNow, intrinsicPerformance, []);
        if (typeof KELD_KIPC_RELEASE === "undefined" && words !== undefined) {
          atomicStore(words, WORKER_LINK_TEST_WORDS.DEADLINE_CAS_FAILED, 1);
          atomicNotify(words, WORKER_LINK_TEST_WORDS.DEADLINE_CAS_FAILED);
        }
      }
      if (
        claimedAt !== undefined &&
        now - claimedAt >= WORKER_LIVENESS_WINDOW_MS
      ) {
        if (typeof KELD_KIPC_RELEASE === "undefined" && words !== undefined) {
          atomicAdd(words, WORKER_LINK_TEST_WORDS.POST_CLAIM_BRANCH, 1);
        }
        this.#recordMain(
          STATE_WORKER_LOST,
          `the transport Worker claimed the reply but did not publish it within ${WORKER_LIVENESS_WINDOW_MS} ms`,
        );
        this.#terminateWorker();
        this.#requestDispatch();
        return this.#endPark(corr);
      }
      const nextCheck =
        claimedAt === undefined
          ? deadlineAt
          : claimedAt + WORKER_LIVENESS_WINDOW_MS;
      const slice = intrinsicMax(
        1,
        intrinsicMin(WORKER_HEARTBEAT_INTERVAL_MS, nextCheck - now),
      );
      atomicWait(ctrl, SEQ, seen, slice);
    }
  }

  /**
   * Leaves a park once `STATE` is not 0. The Worker publishes a claimed reply
   * before it records any code, so a reply visible now arrived before the end
   * and wins (§4.1 edge A8 to A6); otherwise the call throws the recorded code.
   */
  #endPark(corr: number): Uint8Array {
    atomicCompareExchange(this.#ctrl, BLOCKING, corr | 0, 0);
    if (atomicLoad(this.#ctrl, REPLY_READY) === 1) return this.#takeReply();
    throw this.#terminalError(atomicLoad(this.#ctrl, STATE));
  }

  /** Wake drain and copy-out (§4.5 step 3, §4.6 step 1). */
  #takeReply(): Uint8Array {
    const ctrl = this.#ctrl;
    const kind = atomicLoad(ctrl, REPLY_KIND);
    const len = atomicLoad(ctrl, REPLY_LEN);
    const at = atomicLoad(ctrl, REPLY_AT) >>> 0;
    let bytes: Uint8Array;
    try {
      if (typeof KELD_KIPC_RELEASE === "undefined")
        this.#hooks?.beforeWakeDrain?.();
      this.#applyUpTo(at);
      bytes = new IntrinsicUint8Array(len);
      for (let index = 0; index < len; index += 1)
        bytes[index] = this.#slot[index];
    } finally {
      atomicStore(ctrl, REPLY_READY, 0);
      this.#requestDispatch();
    }
    if (kind === stateErrKind) throw this.#callErrorOrFail(bytes);
    return bytes;
  }

  /** The `CallError` an ERR carries; a malformed payload ends the link (§4.4). */
  #callErrorOrFail(payload: Uint8Array): KeldCallError {
    try {
      decodeCallError(payload);
    } catch (err) {
      this.#failLink(
        `an ERR payload is not a CallError: ${stateErrorMessage(err)}`,
      );
      return this.#terminalError(atomicLoad(this.#ctrl, STATE));
    }
    return errorFromErrFrame(payload) as KeldCallError;
  }

  /** Runs state appliers for EVENT records from `A_BYTES` up to `limit` (§4.6 step 1). */
  #applyUpTo(limit: number): void {
    let a = atomicLoad(this.#ctrl, A_BYTES) >>> 0;
    while (a !== limit) {
      const header = ringHeader(this.#ring, this.#mask, a);
      if (!this.#applyRecord(a, header)) {
        throw this.#terminalError(atomicLoad(this.#ctrl, STATE));
      }
      a = (a + recordBytes(header)) >>> 0;
      atomicStore(this.#ctrl, A_BYTES, a | 0);
    }
  }

  /** Applies one record's state fact; a throwing applier ends the link (§4.6). */
  #applyRecord(pos: number, header: FrameHeader): boolean {
    if (header.kind !== stateEventKind) return true;
    const applier = stateMapGet(this.#appliers, header.channel);
    if (applier === undefined) return true;
    const payload = this.#recordPayload(pos, header);
    if (payload === undefined) return false;
    this.#applying = true;
    try {
      applier(payload);
      return true;
    } catch (err) {
      // A mirror that cannot apply a fact must not serve stale state: stop
      // delivery at this record and end the link.
      this.#deliveryStopAt = pos;
      this.#failLink(
        `the state applier for channel ${header.channel} threw: ${stateFailureText(err)}`,
        stateFailureCode(err),
      );
      return false;
    } finally {
      this.#applying = false;
    }
  }

  #requestDispatch(): void {
    if (atomicCompareExchange(this.#ctrl, KICK, 0, 1) === 0) {
      intrinsicSetImmediate(() => this.#runDispatchTask());
    }
  }

  #runDispatchTask(): void {
    const defer =
      typeof KELD_KIPC_RELEASE === "undefined"
        ? this.#hooks?.deferDispatch
        : undefined;
    if (defer === undefined) this.#dispatch();
    else defer(() => this.#dispatch());
  }

  /** One dispatch task (§4.6 steps 2 and 3); runs only while this side holds `KICK`. */
  #dispatch(): void {
    const ctrl = this.#ctrl;
    const r = this.#drainRing();
    atomicStore(ctrl, KICK, 0);
    // STATE is loaded before W_BYTES: every record appended before the Worker
    // recorded STATE is then visible to the W_BYTES load (§4.6 step 3).
    const state = atomicLoad(ctrl, STATE);
    if (atomicLoad(ctrl, W_BYTES) >>> 0 !== r) {
      this.#requestDispatch();
    } else {
      if (typeof KELD_KIPC_RELEASE === "undefined") {
        this.#hooks?.onDispatchIdle?.(
          atomicLoad(ctrl, R_RECS) >>> 0,
          atomicLoad(ctrl, W_RECS) >>> 0,
        );
      }
      if (state !== 0) this.#finalize(state);
    }
  }

  /**
   * The dispatch step (§4.6 step 2): delivers the records from `R_BYTES` up to
   * the `W_BYTES` loaded at the start, in issue order, and returns the new
   * `R_BYTES`. It owns no `KICK` state: the dispatch task runs it, and so does an
   * expiring `call()` timer before it decides, so the requested task still
   * re-checks the ring afterwards and no record is stranded.
   */
  #drainRing(): number {
    const ctrl = this.#ctrl;
    const end = atomicLoad(ctrl, W_BYTES) >>> 0;
    let r = atomicLoad(ctrl, R_BYTES) >>> 0;
    let rRecs = atomicLoad(ctrl, R_RECS) >>> 0;
    let failed = false;
    let firstError: unknown;
    while (r !== end) {
      const header = ringHeader(this.#ring, this.#mask, r);
      const envelope = recordBytes(header);
      if (r === this.#deliveryStopAt) this.#deliveryStopped = true;
      // After finalize only frames that arrived after a main-recorded end
      // remain; the link is gone, so they are released, never delivered.
      let deliver = !this.#deliveryStopped && !this.#finalized;
      if (deliver && atomicLoad(ctrl, A_BYTES) >>> 0 === r) {
        deliver = this.#applyRecord(r, header);
        if (deliver) atomicStore(ctrl, A_BYTES, (r + envelope) | 0);
        else this.#deliveryStopped = true;
      }
      const payload = deliver ? this.#recordPayload(r, header) : undefined;
      if (isDetached(header)) this.#detachedPayload = undefined;
      const release = (): void => {
        r = (r + envelope) >>> 0;
        rRecs = (rRecs + 1) >>> 0;
        atomicStore(ctrl, R_BYTES, r | 0);
        atomicStore(ctrl, R_RECS, rRecs | 0);
      };
      if (payload === undefined) {
        release();
        continue;
      }
      switch (header.kind) {
        case FrameKind.Event: {
          const dispatch =
            this.#releasedEventHandler?.channel === header.channel
              ? this.#releasedEventHandler.dispatch
              : undefined;
          let afterRelease: (() => void) | undefined;
          if (dispatch !== undefined) {
            try {
              const candidate = dispatch(payload);
              if (typeof candidate !== "function")
                throw linkError(
                  "KELD-IPC-005",
                  "EVENT consumer returned no release callback",
                );
              afterRelease = candidate;
            } catch (err) {
              if (!failed) {
                failed = true;
                firstError = err;
              }
            }
          }
          for (const listener of this.#listeners.get(header.channel) ?? []) {
            try {
              listener(payload);
            } catch (err) {
              if (!failed) {
                failed = true;
                firstError = err;
              }
            }
          }
          release();
          if (afterRelease)
            intrinsicSetImmediate(() => {
              try {
                afterRelease();
              } catch (err) {
                intrinsicSetImmediate(() => {
                  throw err;
                });
              }
            });
          break;
        }
        case FrameKind.Reply:
        case FrameKind.Err: {
          release();
          const waiter = this.#pending.get(header.corr);
          if (waiter === undefined) break; // already rejected at its deadline
          this.#pending.delete(header.corr);
          clearTimeout(waiter.timer);
          if (header.kind === FrameKind.Reply) waiter.resolve(payload);
          else waiter.reject(this.#callErrorOrFail(payload));
          break;
        }
        case FrameKind.Call:
          release();
          this.#startCallHandler(header, payload);
          break;
        default:
          release();
          break;
      }
    }
    if (failed) {
      intrinsicSetImmediate(() => {
        throw firstError;
      });
    }
    return r;
  }

  /** Runs the host-CALL handler; its answer goes back through the Worker (§4.6). */
  #startCallHandler(header: FrameHeader, payload: Uint8Array): void {
    const handler = this.#callHandlers.get(header.channel);
    if (handler === undefined) {
      this.#failLink(
        `host CALL on channel ${header.channel} has no call handler`,
      );
      return;
    }
    let answer: Promise<WorkerCallReply>;
    try {
      answer = handler(payload);
    } catch (err) {
      this.#failLink(
        `the call handler for channel ${header.channel} threw: ${uncodedText(err)}`,
        keldCodeOf(err),
      );
      return;
    }
    Promise.resolve(answer).then(
      (reply) => {
        if (reply === null || typeof reply !== "object") {
          this.#failLink(
            `the call handler for channel ${header.channel} returned no WorkerCallReply`,
          );
          return;
        }
        if (reply.kind !== FrameKind.Reply && reply.kind !== FrameKind.Err) {
          this.#failLink(
            `the call handler for channel ${header.channel} returned kind ${String(reply.kind)}`,
          );
          return;
        }
        if (
          !(reply.payload instanceof Uint8Array) ||
          reply.payload.byteLength > MAX_FRAME_LEN
        ) {
          this.#failLink(
            `the call handler for channel ${header.channel} returned an invalid payload`,
          );
          return;
        }
        if (atomicLoad(this.#ctrl, STATE) !== 0) return;
        this.#post({
          t: "answer",
          channel: header.channel,
          corr: header.corr,
          kind: reply.kind,
          payload: reply.payload,
        });
      },
      (err: unknown) => {
        this.#failLink(
          `the call handler for channel ${header.channel} failed: ${uncodedText(err)}`,
          keldCodeOf(err),
        );
      },
    );
  }

  /** Once every retained record is delivered, each unresolved call rejects with the recorded code. */
  #finalize(state: number): void {
    if (this.#finalized) return;
    this.#finalized = true;
    const pending = [...this.#pending.values()];
    this.#pending.clear();
    for (const waiter of pending) {
      clearTimeout(waiter.timer);
      waiter.reject(this.#terminalError(state));
    }
    // In a later task, so every pending call's rejection handlers ran first.
    intrinsicSetImmediate(() => {
      const listeners = [...this.#endListeners];
      this.#endListeners.clear();
      for (const listener of listeners) {
        try {
          listener(this.#endError(state));
        } catch (err) {
          intrinsicSetImmediate(() => {
            throw err;
          });
        }
      }
    });
    // Ends a Worker that is still alive past its own close (wedged, or a peer
    // that never completes the close), so it cannot keep the role running.
    setTimeout(() => this.#terminateWorker(), APP_LINK_IO_DEADLINE_MS).unref();
  }

  #onWorkerMessage(message: FromWorker): void {
    switch (message.t) {
      case "open": {
        const opened = this.#opened;
        this.#opened = undefined;
        opened?.resolve(this);
        return;
      }
      case "open-failed": {
        const opened = this.#opened;
        this.#opened = undefined;
        opened?.reject(
          codedError(codeOfText(message.message), message.message),
        );
        return;
      }
      case "kick":
        // The Worker won KICK's 0 -> 1 exchange: this task owns the dispatcher.
        this.#runDispatchTask();
        return;
    }
  }

  #onWorkerGone(cause: string): void {
    const opened = this.#opened;
    this.#opened = undefined;
    if (opened !== undefined) {
      opened.reject(
        linkError("KELD-IPC-025", `${cause} before HELLO completed`),
      );
    }
    this.#recordMain(STATE_WORKER_LOST, cause);
    this.#forceDispatch();
  }
}

/**
 * The role's lifecycle `Quit` (GH-527 §4.9), the one owner of its request and
 * reply: one asynchronous CALL carrying `LifecycleRequest::Quit` that never
 * parks the caller (PANEL-P2, #419: `app.quit` returns immediately), and the
 * link closes fully the moment its REPLY or typed failure settles, on every
 * OS. A call still pending then rejects with `KELD-IPC-022`; its execution
 * outcome can be unknown, so callers must not replay it. A host drain's
 * `KELD-IPC-024` is separate proof of nonexecution (§4.4, GH-531 O11).
 * The host reads EOF at once, so its post-Quit drain ends without waiting on
 * its backstop. Resolves once the REPLY is `LifecycleResponse::Quit`; any other
 * REPLY rejects with `KELD-IPC-003`, and a host ERR with its own `CallError`.
 */
export async function quitAndCloseLink(
  link: WorkerLink,
  deadlineMs: number,
): Promise<void> {
  try {
    const reply = await link.call(
      LIFECYCLE_CHANNEL,
      new Uint8Array([0x00]),
      deadlineMs,
    );
    if (reply.length !== 1 || reply[0] !== 0) {
      throw linkError(
        "KELD-IPC-003",
        "the Quit REPLY must contain LifecycleResponse::Quit",
      );
    }
  } finally {
    link.close();
  }
}

/**
 * The transport Worker (GH-527 §4.2): owns the socket from connect to close,
 * validates every inbound frame under its §4.7 policy, appends to the ring or
 * fills the reply slot, and writes every outbound frame through one
 * `WriteQueue`. It runs no application code.
 */
class TransportWorker {
  readonly #port: MessagePort;
  readonly #causePort: MessagePort;
  readonly #ctrl: Int32Array;
  readonly #slot: Uint8Array;
  readonly #ring: Uint8Array;
  readonly #mask: number;
  readonly #ringBytes: number;
  readonly #ringRecords: number;
  readonly #replyBytes: number;
  readonly #table: InboundTable;
  readonly #pending = new Map<number, PendingCallEntry>();
  readonly #reader = new FrameReader();
  readonly #drain = new DrainSignal();
  readonly #header = new Uint8Array(HEADER_LEN);
  readonly #headerView = new DataView(this.#header.buffer);
  /** Ring position after a detached record main has not been seen to release. */
  #detachedEnd: number | undefined;
  readonly #words: Int32Array | undefined;
  readonly #hooks: WorkerHookData | undefined;
  /** Runs only from a blocking CALL to its settlement: only a parked main reads it. */
  #heartbeat: ReturnType<typeof setInterval> | undefined;
  #socket: KipcSocket | undefined;
  #writes: WriteQueue | undefined;
  #lastWrite: Promise<void> = Promise.resolve();
  #abandoned = 0;
  #ended = false;
  #released = false;

  constructor(port: MessagePort, boot: WorkerLinkBoot) {
    this.#port = port;
    this.#causePort = boot.causePort;
    this.#ctrl = new Int32Array(boot.sab, 0, CONTROL_WORDS);
    this.#slot = new Uint8Array(boot.sab, CONTROL_BYTES, boot.replyBytes);
    this.#ring = new Uint8Array(
      boot.sab,
      CONTROL_BYTES + boot.replyBytes,
      boot.ringBytes,
    );
    this.#mask = boot.ringBytes - 1;
    this.#ringBytes = boot.ringBytes;
    this.#ringRecords = boot.ringRecords;
    this.#replyBytes = boot.replyBytes;
    this.#table = inboundTable(boot.eventChannels, boot.callReceivers);
    this.#hooks =
      typeof KELD_KIPC_RELEASE === "undefined" ? boot.hooks : undefined;
    this.#words =
      typeof KELD_KIPC_RELEASE === "undefined" && boot.hooks !== undefined
        ? new Int32Array(boot.hooks.words)
        : undefined;
  }

  #startHeartbeat(): void {
    clearInterval(this.#heartbeat);
    this.#heartbeat = setInterval(() => {
      Atomics.add(this.#ctrl, HEARTBEAT, 1);
    }, WORKER_HEARTBEAT_INTERVAL_MS);
  }

  /** Connects, completes HELLO, then drains the link until it ends. */
  async run(link: string): Promise<void> {
    // The Worker's exit handler (§4.5 "orderly exit"): an uncaught error
    // records 25, or keeps the code recorded first.
    const onFault = (err: unknown): void => {
      if (
        typeof KELD_KIPC_RELEASE === "undefined" &&
        this.#words !== undefined
      ) {
        Atomics.add(this.#words, WORKER_LINK_TEST_WORDS.EXIT_HANDLER, 1);
      }
      this.#end(STATE_WORKER_LOST, `transport Worker fault: ${errorText(err)}`);
    };
    process.on("uncaughtException", onFault);
    process.on("unhandledRejection", onFault);
    this.#causePort.on("message", (message: ToWorker) =>
      this.#onMessage(message),
    );
    try {
      const { endpoint, token } = parseAppLink(link);
      this.#socket = await connectKipcSocket(
        endpoint,
        this.#reader,
        this.#drain,
      );
      this.#writes = new WriteQueue(this.#socket, this.#drain);
      await withIoDeadline(
        this.#writes.writeFrame(
          FrameKind.Hello,
          0,
          HANDSHAKE_CHANNEL,
          0,
          token,
        ),
      );
      const hello = await withIoDeadline(this.#reader.readFrame());
      validateReceivedHeader(RECEIVE_POLICIES.clientAwaitHello, hello.header);
      if (!timingSafeEqual(hello.payload, token)) {
        throw kipcError("KELD-IPC-007", "HELLO session token mismatch");
      }
    } catch (err) {
      this.#port.postMessage({
        t: "open-failed",
        message: errorText(err),
      } satisfies FromWorker);
      this.#ended = true;
      clearInterval(this.#heartbeat);
      this.#socket?.end();
      process.exit(0);
      return;
    }
    this.#port.postMessage({ t: "open" } satisfies FromWorker);
    await this.#readLoop();
  }

  async #readLoop(): Promise<void> {
    for (;;) {
      let frame: DecodedFrame;
      try {
        frame = await this.#reader.readFrame();
      } catch (err) {
        this.#end(STATE_CLOSED, errorText(err));
        process.exit(0);
        return;
      }
      if (this.#ended) continue; // stopped reading; wait for the close
      try {
        this.#onFrame(frame);
      } catch (err) {
        // A frame the selected policy rejects closes the link before any
        // append (§4.7); its KELD-IPC-005 is the 22's cause (§4.4).
        this.#end(STATE_CLOSED, errorText(err));
      }
      Atomics.add(this.#ctrl, HEARTBEAT, 1);
    }
  }

  #onFrame(frame: DecodedFrame): void {
    // Main recorded an end (close, applier or handler failure, liveness): no
    // inbound frame is retained after it. Its queued `close` ends the socket.
    if (Atomics.load(this.#ctrl, STATE) !== 0) return;
    const header = frame.header;
    const { policy, action } = selectInboundPolicy(
      header,
      this.#table,
      this.#pending,
    );
    validateReceivedHeader(policy, header);
    switch (action) {
      case "ping":
        this.#write(
          FrameKind.Ping,
          header.channel,
          header.corr,
          new Uint8Array(0),
        );
        return;
      case "discard":
        // A late reply for an abandoned call: discarded, never returned (§4.5).
        this.#pending.delete(header.corr);
        this.#abandoned -= 1;
        return;
      case "claim":
        this.#pending.delete(header.corr);
        this.#claim(frame);
        return;
      case "append":
        if (header.kind === FrameKind.Reply || header.kind === FrameKind.Err) {
          this.#pending.delete(header.corr);
        }
        this.#append(frame);
        return;
    }
  }

  /** Claim, copy and publish the blocking reply in one synchronous step (§4.5 step 2). */
  #claim(frame: DecodedFrame): void {
    const ctrl = this.#ctrl;
    const corr = frame.header.corr | 0;
    // A failed claim means main abandoned the call at its deadline: a late
    // reply, discarded whatever its size.
    if (Atomics.compareExchange(ctrl, BLOCKING, corr, 0) !== corr) {
      clearInterval(this.#heartbeat);
      return;
    }
    if (typeof KELD_KIPC_RELEASE === "undefined" && this.#words !== undefined) {
      Atomics.store(this.#words, WORKER_LINK_TEST_WORDS.CLAIMED, 1);
      Atomics.notify(this.#words, WORKER_LINK_TEST_WORDS.CLAIMED);
    }
    if (frame.payload.byteLength > this.#replyBytes) {
      this.#end(
        STATE_OVERFLOW,
        `a blocking reply of ${frame.payload.byteLength} payload bytes exceeds replyBytes (${this.#replyBytes})`,
      );
      return;
    }
    try {
      if (
        typeof KELD_KIPC_RELEASE === "undefined" &&
        this.#hooks?.claimFault === "throw"
      ) {
        throw new Error("test-only claim-step fault");
      }
      Atomics.store(ctrl, REPLY_AT, Atomics.load(ctrl, W_BYTES));
      this.#slot.set(frame.payload, 0);
      Atomics.store(ctrl, REPLY_KIND, frame.header.kind);
      Atomics.store(ctrl, REPLY_LEN, frame.payload.byteLength);
      if (
        typeof KELD_KIPC_RELEASE === "undefined" &&
        this.#hooks?.claimFault === "skip-publish"
      )
        return;
      if (
        typeof KELD_KIPC_RELEASE === "undefined" &&
        this.#hooks?.claimFault === "stall-until-deadline-cas" &&
        this.#words !== undefined
      ) {
        Atomics.wait(
          this.#words,
          WORKER_LINK_TEST_WORDS.DEADLINE_CAS_FAILED,
          0,
          60_000,
        );
      }
      Atomics.store(ctrl, REPLY_READY, 1);
      Atomics.add(ctrl, SEQ, 1);
      Atomics.notify(ctrl, SEQ);
      clearInterval(this.#heartbeat);
    } catch (err) {
      this.#end(
        STATE_WORKER_LOST,
        `the claim step failed after the reply was claimed: ${errorText(err)}`,
      );
    }
  }

  /** Appends one admitted frame as a ring record, or fails closed with 26 (§4.7). */
  #append(frame: DecodedFrame): void {
    const ctrl = this.#ctrl;
    const envelope = recordBytes(frame.header);
    const detached = isDetached(frame.header);
    const w = Atomics.load(ctrl, W_BYTES) >>> 0;
    const free =
      this.#ringBytes - ((w - (Atomics.load(ctrl, R_BYTES) >>> 0)) >>> 0);
    const wRecs = Atomics.load(ctrl, W_RECS) >>> 0;
    const records = (wRecs - (Atomics.load(ctrl, R_RECS) >>> 0)) >>> 0;
    if (envelope > free) {
      this.#end(
        STATE_OVERFLOW,
        `a ${envelope}-byte frame did not fit the ${free} free ring bytes`,
      );
      return;
    }
    if (records >= this.#ringRecords) {
      this.#end(
        STATE_OVERFLOW,
        `the ring already held ringRecords (${this.#ringRecords}) records`,
      );
      return;
    }
    // Checked on every record: positions wrap at 2^32, so the comparison holds
    // only while the two are less than half of that apart.
    if (
      this.#detachedEnd !== undefined &&
      ((Atomics.load(ctrl, R_BYTES) - this.#detachedEnd) | 0) >= 0
    )
      this.#detachedEnd = undefined;
    if (detached && this.#detachedEnd !== undefined) {
      this.#end(
        STATE_OVERFLOW,
        "a second document-sized EVENT arrived before the first was released",
      );
      return;
    }
    const view = this.#headerView;
    const header = frame.header;
    this.#header.set(MAGIC_BYTES, 0);
    this.#header[2] = PROTOCOL_VERSION;
    this.#header[3] = header.kind;
    view.setUint16(4, header.flags, true);
    view.setUint16(6, header.channel, true);
    view.setUint32(8, header.corr, true);
    view.setUint32(12, header.len, true);
    this.#ringWrite(w, this.#header);
    if (detached) {
      // Posted before W_BYTES publishes the record, as a cause is before STATE.
      // FrameReader allocated this payload at its exact size and nothing in the
      // Worker reads it again, so its buffer moves to main without a copy.
      const { payload } = frame;
      this.#causePort.postMessage(payload, [payload.buffer as ArrayBuffer]);
      this.#detachedEnd = (w + envelope) >>> 0;
    } else {
      this.#ringWrite((w + HEADER_LEN) >>> 0, frame.payload);
    }
    Atomics.store(ctrl, W_BYTES, (w + envelope) | 0);
    Atomics.store(ctrl, W_RECS, (wRecs + 1) | 0);
    this.#kick();
  }

  #ringWrite(pos: number, bytes: Uint8Array): void {
    const at = pos & this.#mask;
    const first = Math.min(bytes.length, this.#ringBytes - at);
    this.#ring.set(bytes.subarray(0, first), at);
    if (first < bytes.length) this.#ring.set(bytes.subarray(first), 0);
  }

  /** Requests one main dispatch task: only the side that sets KICK 0 -> 1 posts (§4.6 step 3). */
  #kick(): void {
    if (Atomics.compareExchange(this.#ctrl, KICK, 0, 1) === 0) {
      if (
        typeof KELD_KIPC_RELEASE === "undefined" &&
        this.#hooks?.wedgeHoldingKick === true &&
        this.#words !== undefined
      ) {
        // Test hook: wedge while holding KICK, never posting the kick.
        Atomics.store(this.#words, WORKER_LINK_TEST_WORDS.KICK_HELD, 1);
        Atomics.notify(this.#words, WORKER_LINK_TEST_WORDS.KICK_HELD);
        Atomics.wait(this.#words, WORKER_LINK_TEST_WORDS.WEDGE, 0);
        return;
      }
      this.#port.postMessage({ t: "kick" } satisfies FromWorker);
    }
  }

  #write(
    kind: number,
    channel: number,
    corr: number,
    payload: Uint8Array,
  ): void {
    const writes = this.#writes;
    if (writes === undefined || this.#ended) return;
    const write = writes.writeFrame(kind, 0, channel, corr, payload);
    this.#lastWrite = write;
    write.catch((err: unknown) => {
      this.#end(STATE_CLOSED, `app-link write failed: ${errorText(err)}`);
    });
  }

  #onMessage(message: ToWorker): void {
    if (
      typeof KELD_KIPC_RELEASE === "undefined" &&
      this.#hooks?.holdMessagesUntilBlocking === true &&
      !this.#released
    ) {
      // Test hook (criterion 20): every frame main posts is queued before any is handled.
      while (Atomics.load(this.#ctrl, BLOCKING) === 0) {
        Atomics.wait(this.#ctrl, BLOCKING, 0, 5);
      }
      this.#released = true;
    }
    // Frames main posted before it recorded an end are still written in post
    // order; main posts `close` after every end it records itself (§4.2).
    if (this.#ended) return;
    switch (message.t) {
      case "call": {
        if (this.#pending.has(message.corr)) {
          this.#end(
            STATE_CLOSED,
            `KELD-IPC-005: correlation id ${message.corr} is still pending; the CALL was not written`,
          );
          return;
        }
        if (message.blocking) this.#startHeartbeat();
        this.#pending.set(message.corr, {
          channel: message.channel,
          blocking: message.blocking,
          abandoned: false,
        });
        this.#write(
          FrameKind.Call,
          message.channel,
          message.corr,
          message.payload,
        );
        if (typeof KELD_KIPC_RELEASE === "undefined" && message.blocking)
          this.#armBlockingFault();
        return;
      }
      case "event":
        this.#write(FrameKind.Event, message.channel, 0, message.payload);
        return;
      case "answer":
        this.#write(
          message.kind,
          message.channel,
          message.corr,
          message.payload,
        );
        return;
      case "abandon": {
        const entry = this.#pending.get(message.corr);
        if (entry === undefined || entry.abandoned) return; // already answered or discarded
        if (entry.blocking) clearInterval(this.#heartbeat);
        entry.abandoned = true;
        this.#abandoned += 1;
        if (this.#abandoned > MAX_ABANDONED_CALLS) {
          this.#end(
            STATE_ABANDONED,
            `${this.#abandoned} calls are abandoned unanswered`,
          );
        }
        return;
      }
      case "close":
        this.#end(STATE_CLOSED, "WorkerLink.close() ended the link");
        return;
    }
  }

  /** Test hook (criteria 8 and 14): a fault after the Worker has written a blocking CALL. */
  #armBlockingFault(): void {
    if (typeof KELD_KIPC_RELEASE !== "undefined") return;
    const fault = this.#hooks?.onBlockingCall;
    const words = this.#words;
    if (fault === undefined || words === undefined) return;
    setTimeout(() => {
      switch (fault.kind) {
        case "throw":
          throw new Error("test-only uncaught transport Worker error");
        case "exit":
          process.exit(3);
          break;
        case "wedge":
          Atomics.wait(words, WORKER_LINK_TEST_WORDS.WEDGE, 0);
          break;
        case "stall-then-close":
          Atomics.wait(
            words,
            WORKER_LINK_TEST_WORDS.WEDGE,
            0,
            fault.stallMs ?? WORKER_LIVENESS_WINDOW_MS,
          );
          this.#end(STATE_CLOSED, "test-only close after a stall");
          break;
      }
    }, fault.delayMs);
  }

  /**
   * Ends the link from the Worker: one `STATE` compare-and-exchange (the first
   * recorder wins), a wake, a dispatch request, then the socket closes (§4.5).
   */
  #end(state: number, detail: string): void {
    if (this.#ended) return;
    this.#ended = true;
    clearInterval(this.#heartbeat);
    const ctrl = this.#ctrl;
    this.#causePort.postMessage({ state, detail } satisfies WorkerCause);
    if (Atomics.compareExchange(ctrl, STATE, 0, state) === 0) {
      const code = TERMINAL_CODES.get(state)?.code ?? "KELD-IPC-005";
      console.error(`kipc transport Worker: ${code}: ${detail}`);
    }
    Atomics.add(ctrl, SEQ, 1);
    Atomics.notify(ctrl, SEQ);
    this.#kick();
    const socket = this.#socket;
    void this.#lastWrite
      .then(
        () => undefined,
        () => undefined,
      )
      .then(() => {
        socket?.end();
        // The socket close fails the reader, which exits this Worker; this
        // bound covers a peer that never completes the close.
        setTimeout(() => process.exit(0), APP_LINK_IO_DEADLINE_MS).unref();
      });
  }
}

/** Self-entry (§4.2): runs only in a Worker that `WorkerLink.open` spawned with the marker. */
if (!isMainThread && parentPort !== null && isWorkerLinkBoot(workerData)) {
  const boot = workerData;
  void new TransportWorker(parentPort, boot).run(boot.link);
}
