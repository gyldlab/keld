/**
 * GH-1189 T-3: a parent's `focus` fires only after its pending async dialog
 * settles. Real API singleton, readiness, fact dispatch, BrowserWindow brand
 * and Electron dialog facade; only LifecycleLink's Host seam is controlled.
 */
import assert from "node:assert/strict";
import { LifecycleLink } from "./link.ts";
import { WindowSource } from "./window-source.ts";
import { encodeWindowEvent } from "./window-codec.ts";
import type { DialogReplyV1 } from "./dialog.generated.ts";
import type { LifecycleHandler } from "./types/link.ts";
import type { WindowRef } from "./types/wire.ts";

const ref: WindowRef = { id: 72, incarnation: 8002n };
const source = new WindowSource(() => {});
let callbacks: LifecycleHandler | undefined;
let reply: ((value: DialogReplyV1) => void) | undefined;
const pending = (): Promise<DialogReplyV1> =>
  new Promise((resolve) => (reply = resolve));
const sent = (): boolean => reply !== undefined;
function settle(value: DialogReplyV1): void {
  assert.ok(reply);
  reply(value);
}

const session = {
  windowSource: source,
  windowAdmissionOpen: true,
  close() {},
  async quit() {},
  consumeAppliedLastWindowClosed: () => false,
  callMessageDialog: pending,
  callFileDialog: pending,
};

LifecycleLink.connect = (async (
  _address: string,
  handlers: LifecycleHandler,
) => {
  callbacks = handlers;
  handlers.onConnected?.(session as unknown as LifecycleLink);
  return session as unknown as LifecycleLink;
}) as typeof LifecycleLink.connect;
process.env.KELD_APP_LINK = "/controlled-gh1189-no-socket#" + "a".repeat(64);

const api = await import("./app.ts");
const ready = api.app.whenReady();
assert.ok(callbacks);
source.apply(
  source.decode(
    encodeWindowEvent({
      variant: "Created",
      window: ref,
      state: {
        bounds: { x: 5, y: 10, width: 640, height: 480 },
        focused: false,
        maximized: false,
        full_screen: false,
      },
      pending_close: null,
    }),
  ),
);
callbacks.onReady();
await ready;

const electron = await import(
  new URL("../../electron/src/index.ts", import.meta.url).href
);
const parent = electron.BrowserWindow.getAllWindows()[0];
assert.equal(parent?.id, ref.id);
let focusEvents = 0;
parent.on("focus", () => (focusEvents += 1));

for (const [name, show, settled] of [
  [
    "message",
    () => electron.dialog.showMessageBox(parent, { message: "m" }),
    { variant: "Message", response: 0, checkbox_checked: false },
  ],
  [
    "open",
    () => electron.dialog.showOpenDialog(parent, {}),
    { variant: "Open", canceled: true, file_paths: [] },
  ],
] as const) {
  focusEvents = 0;
  reply = undefined;
  const call: Promise<unknown> = show();
  while (!sent()) await Promise.resolve();
  // Production applies a fact to the mirror before its listener dispatch.
  const focus = { variant: "Focus", window: ref, focused: true } as const;
  source.apply(source.decode(encodeWindowEvent(focus)));
  callbacks.onWindowFact?.(focus);
  assert.equal(focusEvents, 0, name + ": focus fired before the reply");
  settle(settled as DialogReplyV1);
  await call;
  assert.equal(focusEvents, 1, name + ": focus fired after the reply");
}
console.log("PASS GH1189 dialog focus hold");
