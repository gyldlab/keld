/** Production SDK classes; the controlled peer is not Host/Guard/provider proof. */
import assert from "node:assert/strict";
import {
  bootHostSelectedEntry,
  app as apiApp,
  installOriginalCompatDispatcher,
  materializeOriginalCompatFacade,
} from "@keld/api/internal/app";
import { app, BrowserWindow, ipcMain } from "./index.ts";
import type { IpcMainEvent, WebContents } from "./index.ts";
import {
  COMPAT_CONTROL_CHANNEL,
  WorkerLink,
  WORKER_LINK_CONTROL,
  WORKER_LINK_TEST_WORDS,
} from "@keld/kipc";
import { decodeCompatControlRequest } from "@keld/kipc/compat-control";
import { openWorkerLinkForTest } from "../../kipc/src/test-hooks.ts";

const mode = process.argv[2];
let entered = false;
let ready = false;
let consumed = 0;
let sender: WebContents | undefined;
let originalWindow: BrowserWindow | undefined;
let originalContents: WebContents | undefined;
let closedEvents = 0;
let destroyedContentsEvents = 0;
const receipt = mode?.startsWith("receipt-") ?? false;
const terminalRace =
  mode === "receipt-worker-first" ||
  mode === "receipt-malformed-first" ||
  mode === "receipt-host-022-first";
const terminalCode =
  mode === "receipt-malformed-first" ? "KELD-IPC-003" : "KELD-IPC-005";
let hostReceiptError: unknown;
const topicCheck = mode?.startsWith("topic-") ?? false;
const sentinel = new Error("original listener identity sentinel");
let control: Int32Array | undefined;
let words: Int32Array | undefined;
let worker: WorkerLink | undefined;

function gh531TransportSnapshot(phase: string): void {
  const c = control;
  const w = words;
  assert.ok(
    c && w,
    "only original authenticated test link owns these controls",
  );
  const value = {
    W_BYTES: Atomics.load(c, WORKER_LINK_CONTROL.W_BYTES) >>> 0,
    R_BYTES: Atomics.load(c, WORKER_LINK_CONTROL.R_BYTES) >>> 0,
    W_RECS: Atomics.load(c, WORKER_LINK_CONTROL.W_RECS) >>> 0,
    R_RECS: Atomics.load(c, WORKER_LINK_CONTROL.R_RECS) >>> 0,
    BLOCKING: Atomics.load(c, WORKER_LINK_CONTROL.BLOCKING) >>> 0,
    REPLY_READY: Atomics.load(c, WORKER_LINK_CONTROL.REPLY_READY),
    HEARTBEAT: Atomics.load(c, WORKER_LINK_CONTROL.HEARTBEAT) >>> 0,
    STATE: Atomics.load(c, WORKER_LINK_CONTROL.STATE),
    CLAIMED: Atomics.load(w, WORKER_LINK_TEST_WORDS.CLAIMED),
  };
  console.error("GH531_TRANSPORT_" + phase + " " + JSON.stringify(value));
}
let holdReceiptDispatch = false;
let heldDispatch: (() => void) | undefined;
let workerWinner: { code?: string; message: string } | undefined;
let beforeReleaseRecords = 0;
let beforeReleaseBytes = 0;
let physicalReleases = 0;
let exceptions = 0;
if (
  mode === "listener-throw" ||
  terminalRace ||
  mode?.startsWith("reentrant-destroy")
) {
  // Preserve the real allocator, Worker, pipe, and facade. The existing test
  // seam exposes only this link's actual physical control words.
  WorkerLink.open = async (options) => {
    words = new Int32Array(
      new SharedArrayBuffer(WORKER_LINK_TEST_WORDS.LENGTH * 4),
    );
    const owned = await openWorkerLinkForTest(options, {
      words,
      deferDispatch(run) {
        if (holdReceiptDispatch) heldDispatch = run;
        else run();
      },
    });
    control = owned.control;
    worker = owned.link;
    if (mode === "receipt-host-022-first") {
      const call = owned.link.call.bind(owned.link);
      owned.link.call = (...args) => {
        const request =
          args[0] === COMPAT_CONTROL_CHANNEL
            ? decodeCompatControlRequest(args[1])
            : undefined;
        const result = call(...args);
        return request?.variant === "DeliverToCurrentMain" &&
          request.topic === "push"
          ? result.catch((error: unknown) => {
              hostReceiptError = error;
              throw error;
            })
          : result;
      };
      owned.link.onEnd((error) => {
        assert.equal(error.code, workerWinner?.code);
        assert.equal(error.message, workerWinner?.message);
        process.send?.({ kind: "canonical-terminal", code: error.code });
      });
    }
    if (mode !== "listener-throw") return owned.link;
    const call = owned.link.call.bind(owned.link);
    owned.link.call = (...args) => {
      if (
        args[0] === COMPAT_CONTROL_CHANNEL &&
        decodeCompatControlRequest(args[1]).variant === "ReleaseConsumed"
      ) {
        assert.equal(
          Atomics.load(control!, WORKER_LINK_CONTROL.R_RECS) >>> 0,
          beforeReleaseRecords + 1,
        );
        assert.equal(
          Atomics.load(control!, WORKER_LINK_CONTROL.R_BYTES) >>> 0,
          beforeReleaseBytes + Number(process.argv[3]),
        );
        physicalReleases += 1;
        assert.equal(physicalReleases, 1);
        process.send?.({ kind: "physical-release" });
      }
      return call(...args);
    };
    return owned.link;
  };
}
if (mode === "listener-throw") {
  process.on("uncaughtException", (error) => {
    assert.equal(
      error,
      sentinel,
      "the original application exception reaches its observer",
    );
    assert.equal(++exceptions, 1);
    assert.equal(
      physicalReleases,
      1,
      "release occurs before application exception observation",
    );
    process.send?.({ kind: "listener-thrown", consumed: exceptions });
  });
}
if (receipt) {
  const report = console.error;
  let diagnostics = 0;
  console.error = (label, error, ...rest) => {
    if (label !== "KELD webContents.send failed:") {
      report(label, error, ...rest);
      return;
    }
    process.send?.({
      kind: "diagnostic",
      code:
        (error as { code?: string }).code ??
        /^KELD-[A-Z]+-\d{3}/.exec(String((error as Error).message))?.[0],
    });
    if (++diagnostics === 1) {
      if (mode === "receipt-host-022-first") {
        assert.equal(
          error,
          hostReceiptError,
          "earlier Host ERR keeps its exact object",
        );
        assert.equal((error as { code?: string }).code, "KELD-IPC-022");
        assert.match(
          (error as Error).message,
          /Host receipt before later terminal/,
        );
      }
      assert.equal(sender!.send("after-receipt", { sequence: 2 }), undefined);
    } else if (terminalRace && mode !== "receipt-host-022-first") {
      void apiApp.quit().then(
        () => {
          throw new Error(
            "retired Quit must preserve the canonical worker failure",
          );
        },
        (error: { code?: string; message: string }) => {
          assert.equal(error.code, workerWinner?.code);
          assert.equal(error.message, workerWinner?.message);
          process.send?.({ kind: "canonical-terminal", code: error.code });
        },
      );
    }
  };
}
const quit = async () => {
  await apiApp.quit();
  process.send?.({ kind: "quit" });
  process.exit(0);
};
process.on("message", (message: { kind: string }) => {
  if (message.kind === "probe")
    process.send?.({ kind: "probe", entered, ready, consumed });
  if (message.kind === "resume-terminal") {
    const until = performance.now() + 5_000;
    while (Atomics.load(control!, WORKER_LINK_CONTROL.STATE) === 0) {
      const seq = Atomics.load(control!, WORKER_LINK_CONTROL.SEQ);
      assert.ok(
        performance.now() < until,
        "real Worker must publish terminal before dispatch",
      );
      if (Atomics.load(control!, WORKER_LINK_CONTROL.STATE) === 0)
        Atomics.wait(control!, WORKER_LINK_CONTROL.SEQ, seq, 50);
    }
    try {
      worker!.runStateMutation(() => {});
    } catch (error) {
      workerWinner = error as { code?: string; message: string };
    }
    assert.equal(workerWinner?.code, terminalCode);
    holdReceiptDispatch = false;
    const run = heldDispatch;
    heldDispatch = undefined;
    run?.();
  }
  if (message.kind === "probe-native-reentrant-destroy") {
    assert.equal(originalWindow?.isDestroyed(), true);
    assert.equal(originalContents?.isDestroyed(), true);
    process.send?.({
      kind: "native-destroy-tombstones",
      closed: closedEvents,
      contentsDestroyed: destroyedContentsEvents,
    });
  }
  if (message.kind === "quit-request") void quit();
  if (message.kind === "stop") process.exit(0);
});
try {
  await bootHostSelectedEntry(async () => {
    entered = true;
    process.send?.({ kind: "entry" });
    await app.whenReady();
    ready = true;
    let forgedCalls = 0;
    assert.throws(
      () =>
        installOriginalCompatDispatcher(
          () => {
            forgedCalls += 1;
            return {};
          },
          () => {
            forgedCalls += 1;
            return { variant: "Consumed" };
          },
        ),
      /KELD-IPC-005/,
    );
    const hostile = new Proxy(
      {},
      {
        get() {
          forgedCalls += 1;
          throw new Error("coercion");
        },
      },
    );
    materializeOriginalCompatFacade(hostile as never, 1n);
    materializeOriginalCompatFacade(7, hostile as never);
    materializeOriginalCompatFacade(NaN, 300n);
    materializeOriginalCompatFacade(7.5, 300n);
    materializeOriginalCompatFacade(0, 300n);
    materializeOriginalCompatFacade(7, 0n);
    assert.equal(forgedCalls, 0);
    if (mode !== "accept" && mode !== "refuse") {
      ipcMain.on("roundtrip", (event: IpcMainEvent, value: unknown) => {
        assert.equal(event.sender, sender);
        assert.deepEqual(value, { request: 17 });
        if (mode === "delivery" || mode === "topic-retired")
          assert.equal(event.senderFrame, null);
        else
          assert.deepEqual(event.senderFrame, {
            url: "file:///same",
            origin: "null",
          });
        assert.throws(() => event.processId, /KELD-COMPAT-013/);
        assert.throws(() => event.frameId, /KELD-COMPAT-013/);
        if (mode?.startsWith("reentrant-destroy")) {
          // This is the original *real* WorkerLink RendererMessage callback,
          // not a simulated ipcMain.emit or a forged Consumed acknowledgment.
          // The controlled authenticated peer supplies an encoded Destroyed
          // fact/REPLY, not an actual native HWND. The SDK must still verify
          // its exact tombstone order; ReleaseConsumed follows callback return.
          const owned = originalWindow;
          assert.ok(owned, "real Created original facade must exist");
          assert.equal(event.sender, originalContents);
          // Earlier original Create already claimed its legitimate reply.
          // Reset ONLY the opt-in TEST observer's sticky CLAIMED word so a
          // later 1 proves this nested Destroy reply was newly claimed.
          assert.ok(words);
          Atomics.store(words, WORKER_LINK_TEST_WORDS.CLAIMED, 0);
          process.send?.({ kind: "reentrant-destroy-entered" });
          gh531TransportSnapshot("BEFORE_DESTROY");
          try {
            owned.destroy();
          } catch (error) {
            gh531TransportSnapshot("AFTER_TIMEOUT");
            throw error; // preserve real KELD-IPC-006; never fake success
          }
          assert.equal(Atomics.load(words, WORKER_LINK_TEST_WORDS.CLAIMED), 1);
          assert.equal(owned.isDestroyed(), true);
          assert.equal(closedEvents, 1);
          assert.equal(originalContents?.isDestroyed(), false);
          consumed += 1;
          process.send?.({ kind: "consumed", consumed });
          return;
        }
        if (mode === "listener-throw") {
          beforeReleaseRecords =
            Atomics.load(control!, WORKER_LINK_CONTROL.R_RECS) >>> 0;
          beforeReleaseBytes =
            Atomics.load(control!, WORKER_LINK_CONTROL.R_BYTES) >>> 0;
          consumed += 1;
          throw sentinel;
        }
        if (receipt) {
          if (terminalRace) holdReceiptDispatch = true;
          assert.equal(event.sender.send("push", { from: "main" }), undefined);
          consumed += 1;
          return;
        }
        if (mode?.startsWith("release-")) {
          consumed += 1;
          process.send?.({ kind: "consumed", consumed });
          void apiApp.quit().then(
            () => {
              throw new Error("unconfirmed release must not complete Quit");
            },
            (error: { code?: string }) => {
              process.send?.({ kind: "quit-failed", code: error.code });
              process.exit(0);
            },
          );
          return;
        }
        if (topicCheck) {
          assert.equal(event.sender.isDestroyed(), false);
          for (const channel of [
            42,
            "\ud800",
            "x".repeat(257),
            "é".repeat(129),
          ]) {
            assert.throws(
              () => event.sender.send(channel as string, "value"),
              /KELD-IPC-003/,
            );
            assert.throws(
              () => event.reply(channel as string, "value"),
              /KELD-IPC-003/,
            );
          }
          assert.throws(
            () => event.sender.send("valid", () => {}),
            /KELD-COMPAT-/,
          );
          if (mode === "topic-retired") {
            assert.equal(event.reply("valid", "retired"), undefined);
            assert.equal(event.sender.send("valid", "retired"), undefined);
          }
        } else {
          if (mode === "live")
            assert.equal(
              event.sender.send("push", { from: "main" }),
              undefined,
            );
          assert.equal(event.reply("reply", "old"), undefined);
        }
        consumed += 1;
        process.send?.({ kind: "consumed", consumed });
        void apiApp.quit().then(() => {
          assert.throws(
            () =>
              installOriginalCompatDispatcher(
                () => ({}),
                () => ({ variant: "Consumed" }),
              ),
            /KELD-IPC-005/,
          );
          process.send?.({ kind: "quit" });
          process.exit(0);
        });
      });
      app.on("web-contents-created", ((
        _event: unknown,
        contents: WebContents,
      ) => {
        sender = contents;
      }) as never);
      if (mode?.startsWith("reentrant-destroy")) {
        // Prevent the default last-window Quit from racing the exact
        // ReleaseConsumed receipt; this is an ordinary app-owned listener.
        app.on("window-all-closed", () => {});
      }
      app.on("browser-window-created", ((
        _event: unknown,
        window: BrowserWindow,
      ) => {
        if (mode?.startsWith("reentrant-destroy")) {
          originalWindow = window;
          originalContents = window.webContents;
          window.on("closed", () => {
            assert.equal(window.isDestroyed(), true);
            assert.equal(originalContents?.isDestroyed(), false);
            closedEvents += 1;
          });
          originalContents.on("destroyed", () => {
            assert.equal(originalContents?.isDestroyed(), true);
            destroyedContentsEvents += 1;
          });
        }
        if (mode === "delivery") window.destroy();
      }) as never);
      new BrowserWindow({
        webPreferences: { preload: "D:/retained-stage/fixture-preload.js" },
      });
      assert.equal(
        consumed,
        0,
        "DATA stays deferred through synchronous Create/Destroy",
      );
    } else {
      process.send?.({ kind: "ready" });
    }
  });
} catch (error) {
  process.send?.({
    kind: "failed",
    code: (error as { code?: string }).code,
    entered,
    ready,
  });
  process.exit(0);
}
