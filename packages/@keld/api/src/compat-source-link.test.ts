/** Scripted peer over a real Windows pipe and WorkerLink; not native Guard evidence. */
import { expect, test } from "bun:test";
import { chmodSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  COMPAT_CONTROL_CHANNEL,
  DrainSignal,
  ECHO_CHANNEL,
  FrameKind,
  FrameReader,
  WINDOW_CHANNEL,
  WriteQueue,
  withIoDeadline,
} from "@keld/kipc";
import {
  decodeCompatControlRequest,
  encodeCompatControlEvent,
  encodeCompatControlResponse,
} from "@keld/kipc/compat-control";
import {
  freshWin32AppLinkPipe,
  rejectionOf,
} from "../../kipc/test/app-link-host.ts";
import { encodeWindowCarrierEvent } from "./window-codec.ts";

for (const mode of ["success", "missing", "materialize"] as const)
  test(`real WorkerLink ${mode} preserves terminal and physical ring semantics`, async () => {
    const root =
      process.platform === "win32"
        ? undefined
        : mkdtempSync(join(tmpdir(), "kcb"));
    if (root) chmodSync(root, 0o700);
    const endpoint =
      root === undefined ? freshWin32AppLinkPipe() : join(root, "link.sock");
    const reader = new FrameReader();
    const drain = new DrainSignal();
    const accepted = Promise.withResolvers<Bun.Socket<undefined>>();
    const listener = Bun.listen<undefined>({
      unix: endpoint,
      socket: {
        binaryType: "uint8array",
        open(socket) {
          accepted.resolve(socket);
        },
        data(_socket, data) {
          reader.push(data);
        },
        drain() {
          drain.fire();
        },
        close() {
          reader.end(new Error("peer closed"));
        },
        end(socket) {
          reader.end(new Error("peer closed"));
          socket.end();
        },
        error(_socket, error) {
          reader.end(error);
        },
      },
    });
    const role = Bun.spawn(
      [
        process.execPath,
        join(import.meta.dir, "compat-source-link.test-role.ts"),
        mode,
      ],
      {
        env: {
          ...process.env,
          KELD_APP_LINK: `${endpoint}#${"73".repeat(32)}`,
          KELD_KIPC_TEST_HOOKS: "1",
        },
        stdin: "ignore",
        stdout: "pipe",
        stderr: "pipe",
      },
    );
    const output = new Response(role.stdout).text();
    const errors = new Response(role.stderr).text();
    try {
      const socket = await withIoDeadline(accepted.promise);
      const writer = new WriteQueue(socket, drain);
      const hello = await withIoDeadline(reader.readFrame());
      expect(hello.header.kind).toBe(FrameKind.Hello);
      expect(hello.payload).toEqual(new Uint8Array(32).fill(0x73));
      await writer.writeFrame(FrameKind.Hello, 0, 0, 0, hello.payload);
      const call = await withIoDeadline(reader.readFrame());
      expect(call.header.channel).toBe(ECHO_CHANNEL);
      const window = { id: 7, incarnation: 300n };
      const state = {
        bounds: { x: 0, y: 0, width: 640, height: 480 },
        focused: true,
        maximized: false,
        full_screen: false,
      };
      for (const fact of [
        { variant: "Created" as const, window, state, pending_close: null },
        { variant: "OriginalRendererViewBound" as const, window, webview: 5 },
        {
          variant: "NavigationCommitted" as const,
          window,
          document_generation: 1,
          native_url: "file:///same",
        },
      ])
        await writer.writeFrame(
          FrameKind.Event,
          0,
          WINDOW_CHANNEL,
          0,
          encodeWindowCarrierEvent(fact),
        );
      await writer.writeFrame(
        FrameKind.Event,
        0,
        COMPAT_CONTROL_CHANNEL,
        0,
        encodeCompatControlEvent({
          variant: "RendererMessage",
          webview: 5,
          navigation: 1,
          message: 1,
          url: "file:///same",
          origin: "file://",
          topic: "event",
          payload: Uint8Array.of(0),
        }),
      );
      if (mode !== "materialize")
        await writer.writeFrame(
          FrameKind.Event,
          0,
          COMPAT_CONTROL_CHANNEL,
          0,
          encodeCompatControlEvent({
            variant: "DocumentRetired",
            webview: 5,
            navigation: 1,
          }),
        );
      await writer.writeFrame(
        FrameKind.Reply,
        0,
        ECHO_CHANNEL,
        call.header.corr,
        Uint8Array.of(7),
      );
      if (mode === "materialize") {
        const destroy = await withIoDeadline(reader.readFrame());
        expect(destroy.header.channel).toBe(ECHO_CHANNEL);
        await writer.writeFrame(
          FrameKind.Event,
          0,
          WINDOW_CHANNEL,
          0,
          encodeWindowCarrierEvent({ variant: "Destroyed", window }),
        );
        await writer.writeFrame(
          FrameKind.Reply,
          0,
          ECHO_CHANNEL,
          destroy.header.corr,
          Uint8Array.of(8),
        );
      }
      if (mode !== "missing") {
        const release = await withIoDeadline(reader.readFrame());
        expect(release.header.channel).toBe(COMPAT_CONTROL_CHANNEL);
        expect(decodeCompatControlRequest(release.payload)).toEqual({
          variant: "ReleaseConsumed",
          webview: 5,
          navigation: 1,
          message: 1,
          disposition: { variant: "Consumed" },
        });
        await writer.writeFrame(
          FrameKind.Reply,
          0,
          COMPAT_CONTROL_CHANNEL,
          release.header.corr,
          encodeCompatControlResponse({ variant: "Released" }),
        );
      } else {
        // A frame here would be an illicit CONTROL operation after failure.
        expect(
          await rejectionOf(withIoDeadline(reader.readFrame())),
        ).toBeInstanceOf(Error);
      }
      expect(await withIoDeadline(role.exited)).toBe(0);
      expect(await output).toContain(
        mode === "missing"
          ? "PASS missing sender terminal and physical drain"
          : mode === "materialize"
            ? "PASS retained fact materialized before destroy"
            : "PASS actual WorkerLink apply, deferred sender, and physical release",
      );
      if (mode === "missing")
        expect(await errors).toContain(
          "KELD-IPC-005: compat DATA lost its original facade",
        );
      else expect(await errors).toBe("");
    } catch (error) {
      role.kill();
      throw new Error(
        `fixture failed: ${String(error)}; role output: ${await output}; role errors: ${await errors}`,
      );
    } finally {
      role.kill();
      listener.stop(true);
      if (root) rmSync(root, { recursive: true, force: true });
    }
  }, 60_000);
