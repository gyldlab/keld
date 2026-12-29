/** Local dispatch semantics only; no native/Host provenance or grants are proved. */
import { expect, test } from "bun:test";
import {
  decodeEndpointArguments,
  decodeEndpointValue,
  encodeEndpointValue,
} from "@keld/kipc/endpoint-value-codec";
import type {
  CompatControlEvent,
  CompatControlRequest,
} from "@keld/kipc/compat-control";
import {
  awaitOriginalIpcCloseVeto,
  destroyOriginalIpcDocument,
  installIpcMainDelivery,
  ipcMain,
  isCurrentOriginalIpcDocument,
} from "./ipc-main.ts";
import type { WebContents } from "./types/browser-window.ts";
import type { IpcMainEvent } from "./types/ipc-main.ts";

let consume:
  ((event: CompatControlEvent, current: () => boolean) => unknown) | undefined;
let live = true;
let pair = { id: 7, incarnation: 258n };
const sent: CompatControlRequest[] = [];
let sendFailure: Error | undefined;
const reports: unknown[][] = [];
const destroyed: {
  request: {
    variant: "DestroyOriginalDocument";
    window: { id: number; incarnation: bigint };
    document_generation: number;
    close_seq: bigint;
  };
  current: () => boolean;
}[] = [];
const vetoWaits: {
  window: { id: number; incarnation: bigint };
  closeSeq: bigint;
  current: () => boolean;
}[] = [];
let closeSeq = 3n;
let vetoResult: Promise<void> = Promise.resolve();
let destroyResult: Promise<void> = Promise.resolve();
let pageUrl = "keld-app://actual/index.html";
const sender = {
  isDestroyed: () => false,
  getURL: () => pageUrl,
} as WebContents;
installIpcMainDelivery({
  register(consumer) {
    consume = consumer;
  },
  findSender(ref) {
    return ref.id === pair.id && ref.incarnation === pair.incarnation
      ? sender
      : undefined;
  },
  send(request) {
    sent.push(request);
    if (sendFailure) return Promise.reject(sendFailure);
    return Promise.resolve();
  },
  destroyOriginalDocument(request, current) {
    destroyed.push({ request, current });
    return destroyResult;
  },
  captureCloseSeq: () => closeSeq,
  awaitCloseVeto(window, attempt, current) {
    vetoWaits.push({ window, closeSeq: attempt, current });
    return vetoResult;
  },
  report(...facts) {
    reports.push(facts);
  },
});
function message(): Extract<
  CompatControlEvent,
  { variant: "RendererMessage" }
> {
  return {
    variant: "RendererMessage",
    webview: 1,
    navigation: 2,
    message: 3,
    window_id: 7,
    window_incarnation: 258n,
    url: "keld-app://actual/index.html",
    origin: "keld-app://actual",
    topic: "rendererReq",
    payload: encodeEndpointValue([{ action: "isFullscreen", reqId: 73 }]),
  };
}

test("actual shared registry receives decoded values and replies to captured original document", () => {
  live = true;
  sent.length = 0;
  let seen: IpcMainEvent | undefined;
  ipcMain.once("rendererReq", (event, arg) => {
    seen = event;
    expect(event.sender).toBe(sender);
    expect(event.senderFrame).toEqual({
      url: "keld-app://actual/index.html",
      origin: "keld-app://actual",
    });
    expect(arg).toEqual({ action: "isFullscreen", reqId: 73 });
    event.reply("mainResp", { success: true, data: false, reqId: 73 });
  });
  expect(consume!(message(), () => live)).toEqual({ variant: "Consumed" });
  expect(ipcMain.listenerCount("rendererReq")).toBe(0);
  expect(sent).toHaveLength(1);
  const response = sent[0]!;
  expect(response).toMatchObject({
    variant: "DeliverToOriginalDocument",
    webview: 1,
    navigation: 2,
    topic: "mainResp",
  });
  if (response.variant !== "ReleaseConsumed")
    expect(decodeEndpointValue(response.payload)).toEqual([
      { success: true, data: false, reqId: 73 },
    ]);
  // A held event must still agree with `sender.getURL()` after the page changes its
  // own fragment: draw.io drops a message when the two differ.
  pageUrl = "keld-app://actual/index.html#moved";
  expect(seen!.senderFrame!.url).toBe(seen!.sender.getURL());
  pageUrl = "keld-app://actual/index.html";
  live = false;
  expect(seen!.senderFrame).toBeNull();
  seen!.reply("mainResp", { reqId: 73 });
  expect(sent).toHaveLength(1);
  expect(() => seen!.processId).toThrow("KELD-COMPAT-013");
});

test("a failed reply reports only its immutable source IDs once and allows a follow-up", async () => {
  live = true;
  reports.length = 0;
  sent.length = 0;
  const failure = Object.assign(new Error("capacity"), {
    code: "KELD-IPC-005",
  });
  const first = message();
  ipcMain.once("rendererReq", (event) => {
    first.message = 999;
    first.navigation = 777;
    event.reply("private-topic", "private-value");
  });
  sendFailure = failure;
  try {
    expect(consume!(first, () => live)).toEqual({ variant: "Consumed" });
  } finally {
    sendFailure = undefined;
  }
  await Promise.resolve();
  ipcMain.once("rendererReq", (event) => event.reply("next", true));
  expect(consume!({ ...message(), message: 4 }, () => live)).toEqual({
    variant: "Consumed",
  });
  await Promise.resolve();
  expect(sent).toHaveLength(2);
  expect(reports).toEqual([
    [failure, { webview: 1, navigation: 2, message: 3 }],
  ]);
});

test("wrong pair and stale original perform zero callback/send; async callback return is no reply", async () => {
  sent.length = 0;
  live = true;
  let calls = 0;
  ipcMain.on("rendererReq", (async () => {
    calls += 1;
    return true;
  }) as () => unknown);
  pair = { id: 7, incarnation: 259n };
  expect(consume!(message(), () => live)).toEqual({ variant: "NoListener" });
  pair = { id: 7, incarnation: 258n };
  expect(consume!(message(), () => false)).toEqual({ variant: "NoListener" });
  expect(calls).toBe(0);
  expect(sent).toEqual([]);
  consume!(message(), () => true);
  await Promise.resolve();
  expect(calls).toBe(1);
  expect(sent).toEqual([]);
  ipcMain.removeAllListeners("rendererReq");
});

test("a reply that cannot be encoded is reported and never thrown at the listener", async () => {
  live = true;
  reports.length = 0;
  sent.length = 0;
  let survived = false;
  ipcMain.once("rendererReq", (event) => {
    event.reply("mainResp", () => {});
    survived = true;
  });
  expect(consume!(message(), () => live)).toEqual({ variant: "Consumed" });
  expect(survived).toBe(true);
  expect(sent).toEqual([]);
  expect(reports).toHaveLength(1);
  expect(String(reports[0]![0])).toContain("KELD-COMPAT-100");
});

for (const [name, data, code] of [
  ["over the size limit", "x".repeat(8_388_608), "KELD-COMPAT-102"],
  // draw.io answers a .vsdx open with the file's Buffer.
  ["with a Buffer", Buffer.from("PK"), "KELD-COMPAT-100"],
] as const)
  test(`a reply ${name} is thrown, so the listener can answer with the error`, () => {
    live = true;
    reports.length = 0;
    sent.length = 0;
    // draw.io's shape: its page waits for one `mainResp` with this `reqId`.
    ipcMain.once("rendererReq", (event) => {
      try {
        event.reply("mainResp", { reqId: 9, data });
      } catch (error) {
        event.reply("mainResp", { reqId: 9, error: true, msg: String(error) });
      }
    });
    expect(consume!(message(), () => live)).toEqual({ variant: "Consumed" });
    expect(reports).toEqual([]);
    expect(sent).toHaveLength(1);
    const [answer] = decodeEndpointArguments(
      (sent[0] as { payload: Uint8Array }).payload,
    );
    expect(answer).toMatchObject({ reqId: 9, error: true });
    expect((answer as { msg: string }).msg).toContain(code);
  });

test("reply after an actual async listener continuation cannot target a retired document", async () => {
  live = true;
  sent.length = 0;
  let release: () => void = () => undefined;
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  ipcMain.once("rendererReq", (async (event) => {
    await held;
    event.reply("mainResp", { reqId: 73 });
  }) satisfies (event: IpcMainEvent) => unknown as (
    event: IpcMainEvent,
  ) => unknown);
  consume!(message(), () => live);
  live = false;
  release();
  await held;
  await Promise.resolve();
  expect(sent).toEqual([]);
});

test("private original teardown retains immutable A selector through app mutation and coalesces while physical ACK is held", async () => {
  live = true;
  destroyed.length = 0;
  let event: IpcMainEvent | undefined;
  const original = message();
  let finish!: () => void;
  destroyResult = new Promise<void>((resolve) => {
    finish = resolve;
  });
  ipcMain.once("rendererReq", (value) => {
    event = value;
  });
  consume!(original, () => live);
  if (original.variant === "RendererMessage") {
    original.navigation = 999;
    original.window_id = 99;
    original.window_incarnation = 999n;
  }
  const pending = destroyOriginalIpcDocument(event!);
  expect(destroyOriginalIpcDocument(event!)).toBe(pending);
  expect(destroyed).toHaveLength(1);
  expect(destroyed[0]!.request).toEqual({
    variant: "DestroyOriginalDocument",
    window: { id: 7, incarnation: 258n },
    document_generation: 2,
    close_seq: 3n,
  });
  expect(Object.isFrozen(destroyed[0]!.request)).toBe(true);
  expect(Object.isFrozen(destroyed[0]!.request.window)).toBe(true);
  let complete = false;
  void pending.then(() => {
    complete = true;
  });
  await Promise.resolve();
  expect(complete).toBe(false);
  // Successful destruction itself retires A; its authentic physical ACK may
  // settle after current() becomes false and must not become a fake stale error.
  live = false;
  finish();
  await pending;
  expect(complete).toBe(true);
});
test("retained A event cannot acquire B's same-window generation and forged events delegate nothing", async () => {
  destroyed.length = 0;
  live = true;
  let a: IpcMainEvent | undefined, b: IpcMainEvent | undefined;
  let originalCurrent = true;
  ipcMain.once("rendererReq", (value) => {
    a = value;
  });
  consume!(message(), () => originalCurrent);
  originalCurrent = false;
  const successor = message();
  if (successor.variant === "RendererMessage") successor.navigation = 3;
  ipcMain.once("rendererReq", (value) => {
    b = value;
  });
  consume!(successor, () => true);
  await expect(destroyOriginalIpcDocument(a!)).rejects.toMatchObject({
    code: "KELD-CORE-054",
  });
  await expect(
    destroyOriginalIpcDocument(Object.create(a!) as IpcMainEvent),
  ).rejects.toMatchObject({ code: "KELD-CORE-054" });
  expect(destroyed).toEqual([]);
  destroyResult = Promise.resolve();
  await destroyOriginalIpcDocument(b!);
  expect(destroyed).toHaveLength(1);
  expect(destroyed[0]!.request.document_generation).toBe(3);
});
test("changed WindowRef incarnation and stale original callback admit zero scoped destruction", async () => {
  destroyed.length = 0;
  live = true;
  let event: IpcMainEvent | undefined;
  ipcMain.once("rendererReq", (value) => {
    event = value;
  });
  consume!(message(), () => live);
  pair = { id: 7, incarnation: 259n };
  await expect(destroyOriginalIpcDocument(event!)).rejects.toMatchObject({
    code: "KELD-CORE-054",
  });
  expect(destroyed).toEqual([]);
  pair = { id: 7, incarnation: 258n };
});
test("post-admission failure retains exact unknown outcome and never retries original event", async () => {
  destroyed.length = 0;
  live = true;
  let event: IpcMainEvent | undefined;
  const unknown = new Error("KELD-IPC-006: outcome unknown after admission");
  ipcMain.once("rendererReq", (value) => {
    event = value;
  });
  consume!(message(), () => live);
  destroyResult = Promise.reject(unknown);
  const failed = destroyOriginalIpcDocument(event!);
  await expect(failed).rejects.toBe(unknown);
  expect(destroyOriginalIpcDocument(event!)).toBe(failed);
  expect(destroyed).toHaveLength(1);
});

test("original event capability and frozen selector use existing captured intrinsics after app mutation", async () => {
  destroyed.length = 0;
  live = true;
  destroyResult = Promise.resolve();
  let event: IpcMainEvent | undefined;
  const freeze = Object.getOwnPropertyDescriptor(Object, "freeze")!;
  const get = Object.getOwnPropertyDescriptor(WeakMap.prototype, "get")!,
    set = Object.getOwnPropertyDescriptor(WeakMap.prototype, "set")!;
  try {
    Object.defineProperty(Object, "freeze", {
      ...freeze,
      value() {
        throw new Error("poison freeze");
      },
    });
    Object.defineProperty(WeakMap.prototype, "get", {
      ...get,
      value() {
        throw new Error("poison weak get");
      },
    });
    Object.defineProperty(WeakMap.prototype, "set", {
      ...set,
      value() {
        throw new Error("poison weak set");
      },
    });
    ipcMain.once("rendererReq", (value) => {
      event = value;
    });
    consume!(message(), () => live);
    await destroyOriginalIpcDocument(event!);
  } finally {
    Object.defineProperty(Object, "freeze", freeze);
    Object.defineProperty(WeakMap.prototype, "get", get);
    Object.defineProperty(WeakMap.prototype, "set", set);
  }
  expect(destroyed).toHaveLength(1);
  expect(Object.isFrozen(destroyed[0]!.request)).toBe(true);
  expect(Object.isFrozen(destroyed[0]!.request.window)).toBe(true);
});

test("current predicate uses the same genuine retained capability and no exposed event getters", async () => {
  live = true;
  let event: IpcMainEvent | undefined;
  ipcMain.once("rendererReq", (value) => {
    event = value;
  });
  consume!(message(), () => live);
  expect(isCurrentOriginalIpcDocument(event!)).toBe(true);
  const forged = Object.create(event!);
  expect(isCurrentOriginalIpcDocument(forged)).toBe(false);
  expect(isCurrentOriginalIpcDocument({} as IpcMainEvent)).toBe(false);
  live = false;
  expect(isCurrentOriginalIpcDocument(event!)).toBe(false);
  await expect(awaitOriginalIpcCloseVeto(forged)).rejects.toMatchObject({
    code: "KELD-CORE-054",
  });
});
test("original veto wait shares the held owner verdict, never local completion or destruction", async () => {
  live = true;
  vetoWaits.length = 0;
  destroyed.length = 0;
  let event: IpcMainEvent | undefined, finish!: () => void;
  vetoResult = new Promise<void>((resolve) => {
    finish = resolve;
  });
  ipcMain.once("rendererReq", (value) => {
    event = value;
  });
  consume!(message(), () => live);
  const waiting = awaitOriginalIpcCloseVeto(event!);
  expect(awaitOriginalIpcCloseVeto(event!)).toBe(waiting);
  let settled = false;
  void waiting.then(() => {
    settled = true;
  });
  await Promise.resolve();
  expect(settled).toBe(false);
  expect(vetoWaits).toHaveLength(1);
  expect(destroyed).toEqual([]);
  finish();
  await waiting;
  expect(settled).toBe(true);
  expect(vetoWaits[0]!.window).toEqual({ id: 7, incarnation: 258n });
  // The event's retained selector does not change when the owner advances.
  closeSeq = 4n;
  try {
    await awaitOriginalIpcCloseVeto(event!);
    expect(vetoWaits).toHaveLength(2);
    expect(vetoWaits.map((wait) => wait.closeSeq)).toEqual([3n, 3n]);
  } finally {
    closeSeq = 3n;
  }
});
test("original veto continuation rechecks retirement after the actual async owner settlement", async () => {
  live = true;
  vetoWaits.length = 0;
  destroyed.length = 0;
  let event: IpcMainEvent | undefined, finish!: () => void;
  vetoResult = new Promise<void>((resolve) => {
    finish = resolve;
  });
  ipcMain.once("rendererReq", (value) => {
    event = value;
  });
  consume!(message(), () => live);
  const waiting = awaitOriginalIpcCloseVeto(event!);
  live = false;
  finish();
  await expect(waiting).rejects.toMatchObject({ code: "KELD-CORE-054" });
  expect(destroyed).toEqual([]);
  expect(isCurrentOriginalIpcDocument(event!)).toBe(false);
});
test("private export shares the three existing IPC capabilities and the original recovery owner", async () => {
  const internal = await import("./original-ipc.ts");
  expect(Object.keys(internal).sort()).toEqual([
    "awaitOriginalIpcCloseVeto",
    "consumeOriginalRecoveryStartup",
    "destroyOriginalIpcDocument",
    "isCurrentOriginalIpcDocument",
  ]);
  expect(internal.destroyOriginalIpcDocument).toBe(destroyOriginalIpcDocument);
  expect(internal.awaitOriginalIpcCloseVeto).toBe(awaitOriginalIpcCloseVeto);
  expect(internal.isCurrentOriginalIpcDocument).toBe(
    isCurrentOriginalIpcDocument,
  );
  const { BrowserWindow, consumeOriginalRecoveryStartup } =
    await import("./browser-window.ts");
  expect(internal.consumeOriginalRecoveryStartup).toBe(
    consumeOriginalRecoveryStartup,
  );
  for (const forged of [
    undefined,
    null,
    7,
    {},
    Object.create(BrowserWindow.prototype),
  ]) {
    expect(internal.consumeOriginalRecoveryStartup(forged)).toBe(false);
  }
  // This local delivery fixture has no authenticated original recovery
  // document; an actual IPC event cannot impersonate a BrowserWindow.
  live = true;
  let observed: IpcMainEvent | undefined;
  ipcMain.once("rendererReq", (event) => {
    observed = event;
  });
  expect(consume!(message(), () => live)).toEqual({ variant: "Consumed" });
  expect(observed).toBeDefined();
  expect(internal.consumeOriginalRecoveryStartup(observed)).toBe(false);
});
