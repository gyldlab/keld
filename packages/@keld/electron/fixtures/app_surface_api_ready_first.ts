/**
 * Observer for a `ready` subscriber registered only after the API has received
 * Host Ready but before public Ready is published. Electron must not replay
 * its one-shot `ready` event, or settle either waiter before the API owner.
 *
 * The intercepted app-link reports Host Ready through the same handler interface
 * as the live link. A separate process isolates the module's singleton state.
 */
import { writeSync } from "node:fs";
import { LifecycleLink } from "../src/link.ts";

type Handlers = Parameters<typeof LifecycleLink.connect>[1];

let handlers: Handlers | undefined;
LifecycleLink.connect = (async (_link: string, received: Handlers) => {
  handlers = received;
  return {
    async quit() {},
    close() {},
  };
}) as typeof LifecycleLink.connect;

const { app: apiApp } = await import("../../api/src/app.ts");
const { app } = await import("../src/index.ts");
const apiReady = apiApp.whenReady();
await new Promise<void>((resolve) => setImmediate(resolve));
if (!handlers) {
  writeSync(2, "GH445_LINK_NOT_OPENED\n");
  process.exit(2);
}

handlers.onReady();
const first = app.whenReady();
const second = app.whenReady();
if (app.isReady()) {
  throw new Error("GH445_READY_PUBLISHED_BEFORE_API_MICROTASK");
}
let lateListener = 0;
app.on("ready", () => {
  lateListener += 1;
});

if (process.argv[2] === "link-death") {
  const error = new Error("KELD-IPC-001: link closed before public Ready");
  handlers.onLinkDead(error);
  const rejections = await Promise.allSettled([apiReady, first, second]);
  if (
    rejections.some(
      (result) => result.status !== "rejected" || result.reason !== error,
    ) ||
    app.isReady() ||
    lateListener !== 0
  ) {
    throw new Error("GH445_LATE_WAITERS_DISAGREED_ON_LINK_DEATH");
  }
  writeSync(
    1,
    "GH445_API_FIRST_READY_REJECTED hostReady=false lateListener=0\n",
  );
} else {
  if (first !== second) {
    throw new Error("GH445_LATE_WAITERS_DID_NOT_SHARE_API_READINESS");
  }
  await Promise.all([apiReady, first, second]);
  if (!apiApp.isReady() || !app.isReady()) {
    throw new Error("GH445_API_HOST_NOT_READY");
  }
  await new Promise<void>((resolve) => setImmediate(resolve));
  await new Promise<void>((resolve) => setImmediate(resolve));
  writeSync(
    1,
    `GH445_API_FIRST_READY hostReady=true lateListener=${lateListener}\n`,
  );
}
process.exit(0);
