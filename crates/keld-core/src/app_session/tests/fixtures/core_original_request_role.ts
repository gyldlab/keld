// Real Windows Bun application role: selected `@keld/electron` implementation,
// the one authenticated WorkerLink, and the actual original document callbacks.
import assert from "node:assert/strict";
import { createConnection } from "node:net";
import { createInterface } from "node:readline";
import {
  app,
  BrowserWindow,
  ipcMain,
} from "../../../../../../packages/@keld/electron/src/index.ts";
import {
  preloadRuntimeProcessFacts,
  getWindowSnapshot,
  invokeWindow,
  invokeOriginalCompat,
} from "@keld/api/internal/app";
import { encodeEndpointArguments } from "../../../../../../packages/@keld/kipc/src/endpoint-value-codec.ts";
import type {
  WindowRequest,
  WindowRef,
} from "../../../../../../packages/@keld/api/src/window-codec.ts";

const control = createConnection({
  host: "127.0.0.1",
  port: Number(process.argv[2]),
});
await new Promise<void>((resolve, reject) => {
  control.once("connect", resolve);
  control.once("error", reject);
});
const lines = createInterface({ input: control });
let window: WindowRef | undefined;
let expectedUrl: string | undefined;
let initialRequestId: number | undefined;
let mainRequests = 0;
let pageAcknowledgments = 0;
let localReplyRefusals = 0;
let actualSender: object | undefined;
let actualFrame: { url: string; origin: string } | null = null;
const response = "original-main-response";

ipcMain.on("rendererReq", (event, data) => {
  assert.ok(window, "Host created a real original window");
  assert.equal(++mainRequests, 1, "one original request entered main");
  const message = data as {
    action?: unknown;
    value?: unknown;
    reqId?: unknown;
  };
  assert.equal(message.action, "actual-original-request");
  assert.equal(message.value, 17);
  assert.equal(message.reqId, 1);
  initialRequestId = message.reqId;
  assert.ok(
    BrowserWindow.getAllWindows().some(
      (view) => view.webContents === event.sender,
    ),
  );
  assert.ok(!event.sender.isDestroyed());
  assert.deepEqual(event.senderFrame, { url: expectedUrl, origin: "file://" });
  actualSender = event.sender;
  actualFrame = event.senderFrame;
  // Negative control: a malformed reply topic must be refused before Host delivery.
  assert.throws(
    () => event.reply("\uD800", { reqId: message.reqId, data: "forbidden" }),
    /KELD-IPC-003/,
  );
  localReplyRefusals += 1;
  event.reply("mainResp", { reqId: message.reqId, data: response });
});
ipcMain.on("requestAck", (event, value) => {
  assert.ok(actualSender && event.sender === actualSender);
  assert.equal(value, "original-callback-consumed");
  assert.equal(++pageAcknowledgments, 1);
});

// Start the real authenticated lifecycle link, but let the Host start its Router
// after HELLO before awaiting Runtime Init and both native subscriptions.
const starting = preloadRuntimeProcessFacts(process.versions);
control.write("BOUND\n");
// Read control commands immediately. Readline would otherwise drop a Create
// line that arrives while Runtime Init or public Ready is still pending.
const selectedReady = starting.then(async () => {
  await app.whenReady();
});

function encode(value: unknown): string {
  return JSON.stringify(value, (_name, item) =>
    typeof item === "bigint" ? item.toString() : item,
  );
}
for await (const command of lines) {
  await selectedReady;
  if (command.startsWith("ROUTE_WINDOW ")) {
    const request = JSON.parse(
      command.slice("ROUTE_WINDOW ".length),
    ) as WindowRequest;
    if ("window" in request && request.window) {
      request.window.incarnation = BigInt(request.window.incarnation);
    }
    if (request.variant === "LoadUrl") expectedUrl = request.uri;
    const outcome = await invokeWindow(request);
    if (outcome.variant === "Created" || outcome.variant === "Adopted") {
      window = outcome.window;
      const matches = BrowserWindow.getAllWindows();
      assert.equal(
        matches.length,
        1,
        "real Host window materialized into Electron facade",
      );
      assert.equal(matches[0]?.id, window.id);
    }
    control.write("ROUTE_WINDOW " + encode(outcome) + "\n");
  } else if (command === "ROUTE_REQUEST_NEGATIVES") {
    assert.ok(window && initialRequestId && actualSender);
    const document = getWindowSnapshot(window)?.document;
    assert.ok(document?.current);
    assert.ok(
      document.generation > 1,
      "real navigation follows a previous generation",
    );
    const checkedCurrent = () =>
      getWindowSnapshot(window!)?.document?.current === true;
    const payload = encodeEndpointArguments([
      { reqId: initialRequestId, data: "forbidden" },
    ]);
    const stale = await invokeOriginalCompat(
      {
        variant: "DeliverToOriginalDocument",
        webview: getWindowSnapshot(window)?.webview ?? 0,
        navigation: document.generation - 1,
        topic: "mainResp",
        payload,
      },
      checkedCurrent,
    ).then(
      () => "HOST_RECEIPT_SETTLED",
      (error: { code?: unknown }) => String(error.code),
    );
    const wrongView = await invokeOriginalCompat(
      {
        variant: "DeliverToOriginalDocument",
        webview: (getWindowSnapshot(window)?.webview ?? 0) + 1,
        navigation: document.generation,
        topic: "mainResp",
        payload,
      },
      checkedCurrent,
    ).then(
      () => "HOST_RECEIPT_SETTLED",
      (error: { code?: unknown }) => String(error.code),
    );
    // The adapter settles the Host no-effect receipt for both foreign bindings;
    // its public Promise does not expose the internal Stale disposition.
    // the physical oracle is no extra native response or page callback.
    assert.equal(stale, "HOST_RECEIPT_SETTLED");
    assert.equal(wrongView, "HOST_RECEIPT_SETTLED");
    // A valid current document still cannot receive a topic absent from
    // the verified manifest. This one must return a Host refusal.
    const denied = await invokeOriginalCompat(
      {
        variant: "DeliverToOriginalDocument",
        webview: getWindowSnapshot(window)?.webview ?? 0,
        navigation: document.generation,
        topic: "ungrantedReply",
        payload,
      },
      checkedCurrent,
    ).then(
      () => "UNEXPECTED-HOST-ACCEPT",
      (error: { code?: unknown }) => String(error.code),
    );
    assert.match(denied, /^KELD-/);
    assert.equal(mainRequests, 1);
    assert.equal(pageAcknowledgments, 1);
    control.write(
      "ROUTE_REQUEST_NEGATIVES " + encode({ stale, wrongView, denied }) + "\n",
    );
  } else if (command === "ROUTE_REQUEST_CANCEL_CLOSE") {
    assert.ok(window);
    const facade = BrowserWindow.getAllWindows().find(
      (candidate) => candidate.id === window!.id,
    );
    assert.ok(
      facade,
      "real authenticated Host window retains its Electron facade",
    );
    let closeCallbacks = 0;
    let killSwitch: ReturnType<typeof setTimeout> | undefined;
    const observedClose = new Promise<void>((resolve, reject) => {
      killSwitch = setTimeout(
        () => reject(new Error("bounded public close callback absent")),
        10_000,
      );
      facade.once("close", (...args: unknown[]) => {
        const event = args[0] as { preventDefault: () => void };
        event.preventDefault(); // dirty Cancel, sent as the canonical Host Veto
        closeCallbacks += 1;
        resolve();
      });
    });
    facade.close(); // public RequestClose; Core publishes its real CloseRequested
    try {
      await observedClose;
    } finally {
      if (killSwitch !== undefined) clearTimeout(killSwitch);
    }
    // Wait on the actual Host mirror's accepted CloseReply, not just the JS handler.
    const deadline = Date.now() + 10_000;
    while (getWindowSnapshot(window)?.pending_close != null) {
      if (Date.now() > deadline)
        throw new Error("Host did not settle dirty Cancel");
      await new Promise<void>((resolve) => setImmediate(resolve));
    }
    const stillLive = getWindowSnapshot(window);
    assert.ok(
      stillLive && !stillLive.host_destroyed && stillLive.document?.current,
    );
    assert.equal(closeCallbacks, 1);
    assert.equal(facade.isDestroyed(), false);
    control.write(
      "ROUTE_REQUEST_CANCEL_CLOSE " +
        encode({
          close_callbacks: closeCallbacks,
          host_destroyed: stillLive.host_destroyed,
          pending_close: stillLive.pending_close != null,
          facade_destroyed: facade.isDestroyed(),
          current_document: stillLive.document?.current,
        }) +
        "\n",
    );
  } else if (command === "ROUTE_REQUEST_REPORT") {
    assert.equal(mainRequests, 1);
    assert.equal(pageAcknowledgments, 1);
    assert.equal(localReplyRefusals, 1);
    assert.ok(window && actualFrame && initialRequestId);
    control.write(
      "ROUTE_REQUEST_REPORT " +
        encode({
          main_requests: mainRequests,
          page_acknowledgments: pageAcknowledgments,
          local_reply_refusals: localReplyRefusals,
          req_id: initialRequestId,
          url: actualFrame.url,
          origin: actualFrame.origin,
          window_id: window.id,
          window_incarnation: window.incarnation,
        }) +
        "\n",
    );
  } else if (command === "STOP") {
    await app.quit();
    break;
  } else {
    throw new Error("unexpected real application role command");
  }
}
