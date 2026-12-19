/** Real WorkerLink; peer identities are fixtures, not native authentication proof. */
import assert from "node:assert/strict";
import { LifecycleLink } from "./link.ts";

const outcome = process.argv[2];
async function checkDeliveryTerminals(link: LifecycleLink): Promise<void> {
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
