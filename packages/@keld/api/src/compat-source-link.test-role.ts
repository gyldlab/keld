/** Real WorkerLink; peer identities are fixtures, not native authentication proof. */
import assert from "node:assert/strict";
import { encodeCompatControlRequest } from "@keld/kipc/compat-control";
import { WorkerLink } from "@keld/kipc";
import { LifecycleLink } from "./link.ts";

const outcome = process.argv[2];
/** A page may take longer to load than any ordinary Host answer. */
async function checkLoadDeadline(link: LifecycleLink): Promise<void> {
  const original = WorkerLink.prototype.call;
  const deadlines: unknown[] = [];
  WorkerLink.prototype.call = function (_channel, _payload, deadline) {
    deadlines.push(deadline);
    return Promise.reject(new Error("captured"));
  };
  const window = { id: 7, incarnation: 258n };
  try {
    await assert.rejects(
      link.callWindow({ variant: "LoadUrl", window, uri: "file:///a" }),
      /captured/,
    );
    await assert.rejects(
      link.callWindow({ variant: "Destroy", window }),
      /captured/,
    );
  } finally {
    WorkerLink.prototype.call = original;
  }
  assert.deepEqual(deadlines, [600_000, 5_000]);
}
async function checkDeliveryTerminals(link: LifecycleLink): Promise<void> {
  await checkLoadDeadline(link);
  const send = (value: number) => {
    const request = {
      variant: "DeliverToOriginalDocument" as const,
      webview: 1,
      navigation: 2,
      topic: "result",
      payload: Uint8Array.of(value),
    };
    const sent = link.callCompat(request, () => true);
    // A later mutation cannot change which operation owns this terminal.
    if (value === 2)
      Object.assign(request, { variant: "DeliverToCurrentMain" });
    return sent;
  };
  // NoListener, Stale, Refused and both retirement certainties are not ACKs.
  const expected = [
    ["KELD-COMPAT-103", "NoListener"],
    ["KELD-COMPAT-103", "Stale"],
    ["KELD-COMPAT-101", "Refused"],
    ["KELD-CORE-043", "NotDispatched"],
    ["KELD-CORE-043", "OutcomeUnknown"],
  ] as const;
  for (const [index, [code, detail]] of expected.entries()) {
    await assert.rejects(send(index + 1), {
      code,
      message: new RegExp(`^(?!.*private-text).*${detail}`),
    });
  }
  await assert.rejects(send(6), { code: "KELD-IPC-005" });
  assert.deepEqual(await send(7), {
    variant: "Deliver",
    disposition: { variant: "Consumed" },
  });
}
/** Two windows reply at once: the shared Host lane must queue, never lose one. */
async function checkConcurrentDeliveries(link: LifecycleLink): Promise<void> {
  let successorCurrent = true;
  const send = (value: number, current = () => true) =>
    link.callCompat(
      {
        variant: "DeliverToOriginalDocument",
        webview: value,
        navigation: 2,
        topic: "result",
        payload: Uint8Array.of(value),
      },
      current,
    );
  const refused = assert.rejects(send(1), { code: "KELD-COMPAT-103" });
  const second = send(2);
  const retired = assert.rejects(
    send(3, () => successorCurrent),
    { code: "KELD-CORE-043" },
  );
  const last = send(4);
  // Posted after all four: it reaches the peer second only if 2..4 waited.
  const marker = assert.rejects(
    link.callWindow({
      variant: "SetMaximized",
      window: { id: 7, incarnation: 258n },
      maximized: true,
    }),
    { code: "KELD-GUARD003" },
  );
  successorCurrent = false;
  await marker;
  await refused;
  await retired;
  for (const delivery of [second, last])
    assert.deepEqual(await delivery, {
      variant: "Deliver",
      disposition: { variant: "Consumed" },
    });
}
/** A page that stops consuming cannot make the main process retain without limit. */
async function checkSaturation(link: LifecycleLink): Promise<void> {
  const send = (sequence: number, size: number) => {
    const request = {
      variant: "DeliverToOriginalDocument" as const,
      webview: sequence,
      navigation: 2,
      topic: "result",
      payload: new Uint8Array(size),
    };
    const encoded = encodeCompatControlRequest(request);
    return {
      bytes: encoded.length,
      sent: link.callCompat(request, () => true, encoded),
    };
  };
  // Small deliveries meet the count bound, large ones the byte bound. The
  // second phase needs every reservation of the first one back.
  for (const [size, admitted] of [
    [0, 4_096],
    [1_048_576, undefined],
    [8_388_608, 4],
  ] as const) {
    // One sequence width, so every frame of a phase has one length.
    const first = send(1_000, size);
    const bound =
      admitted ?? Math.floor((4 * 8_388_608 + 65_536) / first.bytes);
    const order: number[] = [];
    const settled = [
      assert.rejects(first.sent, { code: "KELD-COMPAT-103" }).then(() => {
        order.push(0);
      }),
    ];
    for (let index = 1; index < bound; index++)
      settled.push(
        send(1_000 + index, size).sent.then(() => {
          order.push(index);
        }),
      );
    // Refused while the first delivery is still held, and nothing else ended.
    for (let extra = 0; extra < 3; extra++)
      await assert.rejects(send(9_000, size).sent, {
        code: "KELD-IPC-005",
        message: /delivery was not queued/,
      });
    assert.deepEqual(order, []);
    await assert.rejects(
      link.callWindow({
        variant: "SetMaximized",
        window: { id: 7, incarnation: 258n },
        maximized: true,
      }),
      { code: "KELD-GUARD003" },
    );
    await Promise.all(settled);
    assert.deepEqual(
      order,
      Array.from({ length: bound }, (_, index) => index),
    );
  }
  await send(1, 0).sent;
}
let connected: LifecycleLink | undefined;
let complete!: () => void;
let fail!: (error: unknown) => void;
const completed = new Promise<void>((resolve, reject) => {
  complete = resolve;
  fail = reject;
});
const session = await LifecycleLink.connect(process.env.KELD_APP_LINK!, {
  onConnected(value) {
    connected = value;
  },
  onReady() {
    try {
      assert(connected);
      if (outcome === "terminals") {
        void checkDeliveryTerminals(connected).then(complete, fail);
        return;
      }
      if (outcome === "concurrent") {
        void checkConcurrentDeliveries(connected).then(complete, fail);
        return;
      }
      if (outcome === "saturated") {
        void checkSaturation(connected).then(complete, fail);
        return;
      }
      // Capture directly in Ready: all ordered replay facts must already apply.
      connected
        .sendToCurrentWindow(
          { id: 7, incarnation: 258n },
          "isModified",
          Uint8Array.of(0),
          () => true,
        )
        .then(
          () => {
            if (outcome === "denied")
              fail(new Error("denied delivery resolved"));
            else complete();
          },
          (error: unknown) => {
            if (
              outcome === "denied" &&
              error !== null &&
              typeof error === "object" &&
              "code" in error &&
              error.code === "KELD-GUARD003"
            )
              complete();
            else fail(error);
          },
        );
    } catch (error) {
      fail(error);
    }
  },
  onCompatEvent() {
    fail(new Error("binding metadata reached an application listener"));
    return { variant: "NoListener" };
  },
  onCompatError(error) {
    fail(error);
  },
  onLastWindowClosed() {
    fail(new Error("unexpected window closure"));
  },
  onLinkDead(error) {
    fail(error);
  },
});
await completed;
session.close();
console.log("PASS bound-before-first-renderer-message " + outcome);
process.exit(0);
