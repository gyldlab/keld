/**
 * GH-567 F07-T4 staged facade-boundary corpus.
 *
 * A test-owned authenticated app-link Host captures the actual Window Create
 * request bytes. These tests prove only that the current BrowserWindow facade
 * asks the Host to admit the exact path and ordered arguments in that one
 * request. They do NOT run WKWebView, observe first-inline execution, admit a
 * preload path, or inspect renderer argv.
 * All three compatibility cells remain expected-fail under GH-484.
 */
import { describe, expect, test } from "bun:test";
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { freshWin32AppLinkPipe } from "../../kipc/test/app-link-host.ts";
import {
  APP_LINK_IO_DEADLINE_MS,
  COMPAT_CONTROL_CHANNEL,
  DrainSignal,
  FrameKind,
  FrameReader,
  HEADER_LEN,
  LIFECYCLE_CHANNEL,
  WINDOW_CHANNEL,
  WriteQueue,
  encodeVarint,
  withIoDeadline,
} from "../../kipc/src/transport.ts";
import {
  encodeWindowEvent,
  encodeWindowResponse,
} from "../../api/src/window-codec.ts";
import type { BrowserWindowOptions } from "./index.ts";

const TOKEN_HEX = "72".repeat(32);
const TOKEN = new Uint8Array(32).fill(0x72);
const WINDOW = { id: 7, incarnation: 300n } as const;
// Geometry bytes match the Rust-owned request-create-positioned golden in
// crates/keld-ipc/tests/fixtures/window-v0.tsv; tag 6 is CreateWithPreload.
const CREATE_WITH_PRELOAD_GEOMETRY = [
  0x06, 0x80, 0x05, 0xe0, 0x03, 0x01, 0x05, 0x01, 0x08,
];

// Built here, not by the facade's own encoder, so a codec fault cannot agree
// with itself.
function admissionBytes(preload: string, args: readonly string[]): Uint8Array {
  const text = (value: string) => {
    const bytes = new TextEncoder().encode(value);
    return [...encodeVarint(bytes.byteLength), ...bytes];
  };
  return Uint8Array.from([
    ...CREATE_WITH_PRELOAD_GEOMETRY,
    ...text(preload),
    ...encodeVarint(args.length),
    ...args.flatMap(text),
  ]);
}

function reportSecondaryCleanupFailure(): void {
  try {
    console.warn("GH567 fixture cleanup failed after an earlier error");
  } catch {
    // Preserve the original failure even if the diagnostic cannot be written.
  }
}

async function withPreloadFixture(
  run: (preload: string) => Promise<void>,
): Promise<void> {
  const root = mkdtempSync(join(import.meta.dir, ".gh567-preload-"));
  const preload = join(root, "preload.cjs");
  let hasPrimaryFailure = false;
  try {
    writeFileSync(preload, "globalThis.__gh567_preload__ = true;\n");
    await run(preload);
  } catch (error) {
    hasPrimaryFailure = true;
    throw error;
  } finally {
    try {
      rmSync(root, { recursive: true, force: true });
    } catch (cleanupError) {
      if (!hasPrimaryFailure) throw cleanupError;
      reportSecondaryCleanupFailure();
    }
  }
}

async function captureCreateRequest(
  options: BrowserWindowOptions,
): Promise<Uint8Array> {
  const root =
    process.platform === "win32"
      ? undefined
      : mkdtempSync(join(tmpdir(), "krp"));
  let stopListener: (() => void) | undefined;
  let stopRole: (() => Promise<void>) | undefined;
  let hasPrimaryFailure = false;
  try {
    if (root !== undefined) chmodSync(root, 0o700);
    const endpoint =
      root === undefined ? freshWin32AppLinkPipe() : join(root, "a.s");
    const reader = new FrameReader();
    let receivedBytes = 0;
    const drain = new DrainSignal();
    let resolveOpen: (socket: Bun.Socket<undefined>) => void = () => undefined;
    const opened = new Promise<Bun.Socket<undefined>>((resolveOpenPromise) => {
      resolveOpen = resolveOpenPromise;
    });
    let resolveClosed: () => void = () => undefined;
    const closed = new Promise<void>((resolveClosedPromise) => {
      resolveClosed = resolveClosedPromise;
    });
    const listener = Bun.listen<undefined>({
      unix: endpoint,
      socket: {
        binaryType: "uint8array",
        open(socket) {
          resolveOpen(socket);
        },
        data(_socket, data) {
          receivedBytes += data.byteLength;
          reader.push(data);
        },
        drain() {
          drain.fire();
        },
        error(_socket, error) {
          reader.end(error);
        },
        close() {
          reader.end(new Error("KELD-IPC-001: GH567 role closed the app-link"));
          resolveClosed();
        },
      },
    });
    stopListener = () => {
      listener.stop(true);
    };
    const roleScript = join(import.meta.dir, "renderer-preload.test-role.ts");
    const role = Bun.spawn(
      [process.execPath, roleScript, JSON.stringify(options)],
      {
        env: {
          ...process.env,
          KELD_APP_LINK: `${endpoint}#${TOKEN_HEX}`,
          KELD_NATIVE_WINDOW_FACADE: "1",
        },
        stdout: "pipe",
        stderr: "pipe",
      },
    );
    let roleExited = false;
    stopRole = async () => {
      if (!roleExited) {
        role.kill();
        await withIoDeadline(role.exited, APP_LINK_IO_DEADLINE_MS);
      }
    };
    const socket = await withIoDeadline(opened, APP_LINK_IO_DEADLINE_MS);
    const writer = new WriteQueue(socket, drain);
    const next = () =>
      withIoDeadline(reader.readFrame(), APP_LINK_IO_DEADLINE_MS);

    const hello = await next();
    expect(hello.header.kind).toBe(FrameKind.Hello);
    expect(hello.payload).toEqual(TOKEN);
    await writer.writeFrame(FrameKind.Hello, 0, 0, 0, TOKEN);

    const subscribe = await next();
    expect(subscribe.header.kind).toBe(FrameKind.Call);
    expect(subscribe.header.channel).toBe(LIFECYCLE_CHANNEL);
    expect(Array.from(subscribe.payload)).toEqual([
      1,
      ...encodeVarint(WINDOW_CHANNEL),
    ]);
    await writer.writeFrame(
      FrameKind.Event,
      0,
      LIFECYCLE_CHANNEL,
      0,
      Uint8Array.of(0),
    );
    await writer.writeFrame(
      FrameKind.Reply,
      0,
      LIFECYCLE_CHANNEL,
      subscribe.header.corr,
      Uint8Array.of(1),
    );

    // The macOS facade enrolls its renderer channel before any native window
    // exists; the other hosts have no compat route yet.
    let compatBytes = 0;
    if (process.platform === "darwin") {
      const compat = await next();
      expect(compat.header.kind).toBe(FrameKind.Call);
      expect(compat.header.channel).toBe(LIFECYCLE_CHANNEL);
      expect(Array.from(compat.payload)).toEqual([
        1,
        ...encodeVarint(COMPAT_CONTROL_CHANNEL),
      ]);
      await writer.writeFrame(
        FrameKind.Reply,
        0,
        LIFECYCLE_CHANNEL,
        compat.header.corr,
        Uint8Array.of(1),
      );
      compatBytes = HEADER_LEN + compat.payload.byteLength;
    }

    const create = await next();
    expect(create.header.kind).toBe(FrameKind.Call);
    expect(create.header.channel).toBe(WINDOW_CHANNEL);
    const requestBytes = new Uint8Array(create.payload);

    const state = {
      bounds: { x: -3, y: 4, width: 640, height: 480 },
      focused: true,
      maximized: false,
      full_screen: false,
    };
    await writer.writeFrame(
      FrameKind.Event,
      0,
      WINDOW_CHANNEL,
      0,
      encodeWindowEvent({
        variant: "Created",
        window: WINDOW,
        state,
        pending_close: null,
      }),
    );
    await writer.writeFrame(
      FrameKind.Reply,
      0,
      WINDOW_CHANNEL,
      create.header.corr,
      encodeWindowResponse({ variant: "Created", window: WINDOW }),
    );

    const [exitCode, stdout, stderr] = await withIoDeadline(
      Promise.all([
        role.exited,
        new Response(role.stdout as ReadableStream<Uint8Array>).text(),
        new Response(role.stderr as ReadableStream<Uint8Array>).text(),
      ]),
      APP_LINK_IO_DEADLINE_MS,
    );
    roleExited = true;
    expect(exitCode).toBe(0);
    expect(stdout).toContain("GH567_WINDOW_CREATED id=7");
    // A warning is deliberately not an oracle; stderr is captured only to
    // prevent a child pipe from filling and hiding the process exit.
    void stderr;

    await withIoDeadline(closed, APP_LINK_IO_DEADLINE_MS);
    // Count bytes independently: a reader failure can discard unread input.
    // Exactly the Hello, Subscribe and Create frames, plus the macOS compat
    // Subscribe, must have arrived.
    expect(receivedBytes).toBe(
      3 * HEADER_LEN +
        hello.payload.byteLength +
        subscribe.payload.byteLength +
        compatBytes +
        create.payload.byteLength,
    );
    expect(reader.bufferedBytes()).toBe(0);
    return requestBytes;
  } catch (error) {
    hasPrimaryFailure = true;
    throw error;
  } finally {
    try {
      try {
        await stopRole?.();
      } finally {
        try {
          stopListener?.();
        } finally {
          if (root !== undefined)
            rmSync(root, { recursive: true, force: true });
        }
      }
    } catch (cleanupError) {
      if (!hasPrimaryFailure) throw cleanupError;
      reportSecondaryCleanupFailure();
    }
  }
}

describe("GH-567 pending renderer preload conformance", () => {
  test("renderer.preload.before-first-inline facade requests preload admission in Create only", async () => {
    await withPreloadFixture(async (preload) => {
      const request = await captureCreateRequest({
        width: 640,
        height: 480,
        x: -3,
        y: 4,
        webPreferences: { contextIsolation: true, preload },
      });
      expect(request).toEqual(admissionBytes(preload, []));
    });
  }, 30_000);

  test("renderer.preload.absolute-file-path facade requests admission of the exact absolute path", async () => {
    await withPreloadFixture(async (preload) => {
      const request = await captureCreateRequest({
        width: 640,
        height: 480,
        x: -3,
        y: 4,
        webPreferences: { contextIsolation: true, preload },
      });
      expect(request).toEqual(admissionBytes(preload, []));
    });
  }, 30_000);

  test("renderer.additional-arguments.argv facade requests admission of the ordered arguments", async () => {
    await withPreloadFixture(async (preload) => {
      const additionalArguments = ["--gh567=first", "second arg with spaces"];
      const request = await captureCreateRequest({
        width: 640,
        height: 480,
        x: -3,
        y: 4,
        webPreferences: {
          contextIsolation: true,
          preload,
          additionalArguments,
        },
      });
      expect(request).toEqual(admissionBytes(preload, additionalArguments));
    });
  }, 30_000);
});
