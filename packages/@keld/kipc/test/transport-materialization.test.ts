/** Actual Worker and authenticated OS pipe/socket, isolated role for each terminal race. */
import { expect, test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { freshWin32AppLinkPipe } from "./app-link-host.ts";
import {
  DrainSignal,
  ECHO_CHANNEL,
  FrameKind,
  FrameReader,
  LIFECYCLE_CHANNEL,
  WriteQueue,
  withIoDeadline,
} from "../src/transport.ts";

for (const mode of [
  "worker-delayed",
  "live-zero",
  "main-first",
  "partial-binding",
  "success",
  "max",
  "max-plus-one",
]) {
  test(
    "canonical materialization terminal: " + mode,
    async () => {
      const root = mkdtempSync(join(tmpdir(), "kmt-"));
      const endpoint =
        process.platform === "win32"
          ? freshWin32AppLinkPipe()
          : join(root, "a.s");
      const reader = new FrameReader();
      const drain = new DrainSignal();
      let peer: Bun.Socket<undefined> | undefined;
      let writer: WriteQueue | undefined;
      const server = Bun.listen<undefined>({
        unix: endpoint,
        socket: {
          binaryType: "uint8array",
          open(socket) {
            peer = socket;
            writer = new WriteQueue(socket, drain);
          },
          data(_socket, data) {
            reader.push(data);
          },
          drain() {
            drain.fire();
          },
          close() {
            reader.end(new Error("role socket closed"));
          },
          error(_socket, error) {
            reader.fail(error);
          },
        },
      });
      const host = (async () => {
        const hello = await withIoDeadline(reader.readFrame());
        expect(hello.header.kind).toBe(FrameKind.Hello);
        expect([...hello.payload]).toEqual(new Array(32).fill(0x72));
        await writer!.writeFrame(FrameKind.Hello, 0, 0, 0, hello.payload);
        if (mode !== "live-zero") {
          const call = await withIoDeadline(reader.readFrame());
          expect(call.header.kind).toBe(FrameKind.Call);
          expect(call.header.channel).toBe(ECHO_CHANNEL);
          if (mode === "partial-binding") {
            const parked = await withIoDeadline(reader.readFrame());
            await writer!.writeFrame(
              FrameKind.Reply,
              0,
              ECHO_CHANNEL,
              call.header.corr,
              new TextEncoder().encode("earlier-answer"),
            );
            await writer!.writeFrame(
              FrameKind.Event,
              0,
              LIFECYCLE_CHANNEL,
              0,
              Uint8Array.of(1),
            );
            await writer!.writeFrame(
              FrameKind.Reply,
              0,
              ECHO_CHANNEL,
              parked.header.corr,
              new TextEncoder().encode("parked-answer"),
            );
          } else if (mode === "success") {
            await writer!.writeFrame(
              FrameKind.Reply,
              0,
              ECHO_CHANNEL,
              call.header.corr,
              new TextEncoder().encode("healthy-answer"),
            );
          } else {
            // The actual canonical receiver must reject this EVENT correlation.
            await writer!.writeFrame(
              FrameKind.Event,
              0,
              LIFECYCLE_CHANNEL,
              9,
              Uint8Array.of(0),
            );
          }
        }
      })();
      const child = Bun.spawn(
        [
          process.execPath,
          "--no-env-file",
          "--no-install",
          join(import.meta.dir, "transport-materialization.test-role.ts"),
          mode,
        ],
        {
          env: {
            ...process.env,
            KELD_APP_LINK: endpoint + "#" + "72".repeat(32),
            KELD_KIPC_TEST_HOOKS: "1",
          },
          stdin: "ignore",
          stdout: "pipe",
          stderr: "pipe",
        },
      );
      const kill = setTimeout(() => child.kill(), 15_000);
      void child.exited.then(() =>
        reader.end(new Error("role process exited")),
      );
      try {
        const [exit, stdout, stderr] = await Promise.all([
          child.exited,
          new Response(child.stdout).text(),
          new Response(child.stderr).text(),
          host,
        ]);
        expect({ exit, stderr }).toEqual({
          exit: 0,
          stderr: expect.any(String),
        });
        const result = JSON.parse(stdout);
        expect(result.mode).toBe(mode);
        expect(result.passed).toBe(true);
      } finally {
        clearTimeout(kill);
        child.kill();
        peer?.end();
        server.stop(true);
        rmSync(root, { recursive: true, force: true });
      }
    },
    20_000,
  );
}
