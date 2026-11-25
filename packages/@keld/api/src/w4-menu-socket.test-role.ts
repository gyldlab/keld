import assert from "node:assert/strict";
import {
  preloadRuntimeProcessFacts,
  invokeWindow,
  onWindowFactApplied,
  app as apiApp,
} from "./app.ts";
import {
  hostLaunchFacts,
  nativeFacadeBootSelected,
  runtimeProcessFactsSelected,
} from "@keld/kipc";
import { encodeMenuQuitReply } from "@keld/kipc/runtime-process-facts";
import { app } from "../../electron/src/app.ts";
import { LifecycleLink } from "./link.ts";
const mode = process.argv[2]!;
assert.equal(hostLaunchFacts?.schema, 9);
assert.equal(nativeFacadeBootSelected, true);
assert.equal(runtimeProcessFactsSelected, true);
let observed: LifecycleLink | undefined;
if (mode === "query-failed") {
  const connect = LifecycleLink.connect;
  LifecycleLink.connect = async function (...args: Parameters<typeof connect>) {
    const result = await connect(...args);
    observed = result;
    return result;
  };
}
await preloadRuntimeProcessFacts({ bun: process.versions.bun! });
await app.whenReady();
const events: string[] = [];
const send = (msg: object) => console.log(JSON.stringify(msg));
let inner: Promise<void> | undefined;
let beforeCount = 0;
app.on("before-quit", () => {
  beforeCount++;
  events.push("before");
  if (mode === "native-two") {
    inner = app.quit();
    assert.equal(app.quit(), inner);
    void inner.then(
      () =>
        send({ kind: "settled", attempt: beforeCount, events: [...events] }),
      (e) =>
        send({ kind: "rejected", message: String(e), events: [...events] }),
    );
  }
});
app.on("will-quit", () => {
  events.push("will");
  if (mode === "reentry") assert.equal(app.quit(), inner);
});
app.on("quit", (_e, code) => {
  events.push("quit:" + code);
  send({ kind: "quit", events: [...events] });
});
app.on("window-all-closed", () => events.push("all-closed"));
onWindowFactApplied((fact) => {
  if (
    mode === "native-two" &&
    fact.variant === "CloseRequested" &&
    beforeCount === 1
  ) {
    // Existing API sends actual close reply, no synthetic state.
    void invokeWindow({
      variant: "CloseReply",
      window: fact.window,
      close_seq: fact.close_seq,
      verdict: "Veto",
    });
  }
});
send({ kind: "ready" });
if (mode === "native-two") {
  await new Promise<void>((resolve) =>
    process.on("message", (m) => {
      if (m && typeof m === "object" && "kind" in m && m.kind === "finish")
        resolve();
    }),
  );
} else {
  const Real = Promise;
  if (mode === "forge-promise") {
    const replies = [
      encodeMenuQuitReply({
        sequence: 1n,
        phase: { variant: "Begun" },
        native_intent: null,
        receipt: { variant: "Begun", native_intent: null },
      }),
      encodeMenuQuitReply({
        sequence: 1n,
        phase: { variant: "Prepared", prepared: 7n },
        native_intent: null,
        receipt: { variant: "Prepared", prepared: 7n },
      }),
      encodeMenuQuitReply({
        sequence: 1n,
        phase: { variant: "Accepted" },
        native_intent: null,
        receipt: { variant: "Accepted", prepared: 7n },
      }),
    ];
    let next = 0;
    function Hostile(executor: any) {
      return new Real((resolve, reject) => {
        executor(() => {}, reject);
        resolve(replies[next++] ?? new Uint8Array());
      });
    }
    Object.setPrototypeOf(Hostile, Real);
    Hostile.prototype = Real.prototype;
    (globalThis as any).Promise = Hostile;
  }
  let err: unknown;
  try {
    inner = app.quit();
    await inner;
  } catch (error) {
    err = error;
  } finally {
    (globalThis as any).Promise = Real;
  }
  send({
    kind: "result",
    ok: err === undefined,
    message: err === undefined ? "" : String(err),
    events,
  });
  if (mode === "query-failed") {
    assert.ok(observed);
    send({
      kind: "admission",
      ordinary: observed.windowAdmissionOpen,
      menu: observed.menuOnlyAdmissionOpen,
    });
    const reply = await invokeWindow({
      variant: "SetMaximized",
      window: { id: 1, incarnation: 2n },
      maximized: true,
    });
    send({ kind: "ordinary-reply", variant: reply.variant });
    await assert.rejects(app.quit());
  }
  await new (globalThis as any).Promise((resolve: any) =>
    process.on("message", (m) => {
      if (m && typeof m === "object" && "kind" in m && m.kind === "finish")
        resolve();
    }),
  );
}

process.exit(0); // test child only, never product acceptance
