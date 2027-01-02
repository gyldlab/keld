/** Real socket and transport Worker: a document leaves the Worker without a copy. */
import { expect, test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  COMPAT_CONTROL_CHANNEL,
  encodeHeader,
  FrameKind,
  FrameReader,
} from "../src/transport.ts";

const DOCUMENT = Uint8Array.from({ length: 1_000_000 }, (_, i) => i % 251);

function frame(
  kind: number,
  channel: number,
  corr: number,
  payload: Uint8Array,
): Uint8Array {
  return Buffer.concat([
    encodeHeader(kind, 0, channel, corr, payload.length),
    payload,
  ]);
}

test("a payload read whole or in pieces owns exactly its buffer", async () => {
  const bytes = frame(FrameKind.Event, COMPAT_CONTROL_CHANNEL, 0, DOCUMENT);
  for (const cut of [bytes.length, 100_000]) {
    const reader = new FrameReader();
    const read = reader.readFrame();
    reader.push(bytes.subarray(0, cut));
    reader.push(bytes.subarray(cut));
    const { payload } = await read;
    expect(payload.byteOffset).toBe(0);
    expect(payload.buffer.byteLength).toBe(DOCUMENT.length);
  }
});

test("the Worker moves a detached payload to main and keeps no copy", async () => {
  const root = mkdtempSync(join(tmpdir(), "kdt-"));
  const path = join(root, "a.s");
  const reader = new FrameReader();
  let peer: Bun.Socket<undefined> | undefined;
  let unsent: Uint8Array = new Uint8Array(0);
  const flush = (): void => {
    unsent = unsent.subarray(Math.max(0, peer!.write(unsent)));
  };
  const send = (bytes: Uint8Array): void => {
    unsent = Buffer.concat([unsent, bytes]);
    flush();
  };
  const socket: Bun.SocketHandler<undefined> = {
    binaryType: "uint8array",
    open(opened) {
      peer = opened;
    },
    data(_socket, bytes) {
      reader.push(bytes);
    },
    drain: flush,
    close() {
      reader.end(new Error("role socket closed"));
    },
    error(_socket, error) {
      reader.fail(error);
    },
  };
  const tcp =
    process.platform === "win32"
      ? Bun.listen<undefined>({ hostname: "127.0.0.1", port: 0, socket })
      : undefined;
  const listener = tcp ?? Bun.listen<undefined>({ unix: path, socket });
  const endpoint = tcp === undefined ? path : String(tcp.port);
  const host = (async () => {
    const hello = await reader.readFrame();
    send(frame(FrameKind.Hello, 0, 0, hello.payload));
    const { header, payload } = await reader.readFrame();
    send(frame(FrameKind.Event, COMPAT_CONTROL_CHANNEL, 0, DOCUMENT));
    send(frame(FrameKind.Reply, header.channel, header.corr, payload));
  })();
  const child = Bun.spawn(
    [process.execPath, join(import.meta.dir, "detached-transfer.test-role.ts")],
    {
      env: {
        ...process.env,
        KELD_APP_LINK: `${endpoint}#${"72".repeat(32)}`,
      },
      stdin: "ignore",
      stdout: "pipe",
      stderr: "pipe",
    },
  );
  const deadline = setTimeout(() => child.kill(), 15_000);
  // A child that fails before connecting must also release the host reader.
  void child.exited.then(() => reader.end(new Error("role process exited")));
  try {
    const [exit, stdout, stderr] = await Promise.all([
      child.exited,
      new Response(child.stdout).text(),
      new Response(child.stderr).text(),
      host,
    ]);
    expect({ exit, stderr }).toEqual({ exit: 0, stderr: "" });
    const facts = stdout
      .trim()
      .split("\n")
      .map((line) => JSON.parse(line));
    expect(Object.assign({}, ...facts)).toEqual({
      bytes: DOCUMENT.length,
      exact: true,
      leftInWorker: 0,
    });
  } finally {
    clearTimeout(deadline);
    child.kill();
    listener.stop(true);
    rmSync(root, { recursive: true, force: true });
  }
}, 20_000);
