/**
 * Child-only role for `detached-transfer.test.ts`. Its transport Worker starts
 * from this file, so the Worker half can watch the payload its reader returned.
 */
import { mock } from "bun:test";
import * as threads from "node:worker_threads";

if (threads.isMainThread) {
  await mock.module("node:worker_threads", () => ({
    ...threads,
    Worker: class extends threads.Worker {
      constructor(_entry: URL, options: threads.WorkerOptions) {
        super(new URL(import.meta.url), options);
      }
    },
  }));
  const { COMPAT_CONTROL_CHANNEL, ECHO_CHANNEL, WorkerLink } =
    await import("../src/transport.ts");
  const link = await WorkerLink.open({
    link: process.env.KELD_APP_LINK!,
    receive: { eventChannels: [COMPAT_CONTROL_CHANNEL], callReceivers: [] },
  });
  const received = new Promise<Uint8Array>((resolve) =>
    link.onEvent(COMPAT_CONTROL_CHANNEL, resolve),
  );
  await link.call(ECHO_CHANNEL, new Uint8Array(1), 10_000);
  const payload = await received;
  console.log(
    JSON.stringify({
      bytes: payload.length,
      exact: payload.every((byte, index) => byte === index % 251),
    }),
  );
  link.close();
} else {
  const { FrameReader, FrameKind } = await import("../src/transport.ts");
  const readFrame = FrameReader.prototype.readFrame;
  FrameReader.prototype.readFrame = async function () {
    const frame = await readFrame.call(this);
    if (frame.header.kind === FrameKind.Event)
      // Runs after the Worker has handled this frame.
      setImmediate(() =>
        console.log(JSON.stringify({ leftInWorker: frame.payload.byteLength })),
      );
    return frame;
  };
}
