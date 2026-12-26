/** Real socket/Worker/Source ordering; scripted peer proves no native or Guard effect. */
import { expect, test } from "bun:test";
import { chmodSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  COMPAT_CONTROL_CHANNEL,
  DrainSignal,
  FrameKind,
  FrameReader,
  LIFECYCLE_CHANNEL,
  WINDOW_CHANNEL,
  WriteQueue,
  encodeCallError,
  withIoDeadline,
} from "@keld/kipc";
import { freshWin32AppLinkPipe } from "../../kipc/test/app-link-host.ts";
import { encodeWindowEvent } from "./window-codec.ts";

async function exerciseTerminals(
  reader: FrameReader,
  writer: WriteQueue,
): Promise<void> {
  const responses = [
    Uint8Array.of(0, 1),
    Uint8Array.of(0, 2),
    Uint8Array.of(0, 3, ...encodeCallError("KELD-COMPAT-101", "private-text")),
    Uint8Array.of(0, 4, 0),
    Uint8Array.of(0, 4, 1),
    encodeCallError("KELD-IPC-005", "guarded call capacity is exhausted"),
    Uint8Array.of(0, 0),
  ];
  const correlations = new Set<number>();
  for (const [index, response] of responses.entries()) {
    const { header, payload } = await withIoDeadline(reader.readFrame());
    expect(header.kind).toBe(FrameKind.Call);
    expect(header.channel).toBe(COMPAT_CONTROL_CHANNEL);
    expect(correlations.has(header.corr)).toBe(false);
    correlations.add(header.corr);
    // Canonical original target 1/2, topic "result", fresh byte per request.
    expect(payload).toEqual(
      Uint8Array.of(1, 1, 2, 6, 114, 101, 115, 117, 108, 116, 1, index + 1),
    );
    await writer.writeFrame(
      index === 5 ? FrameKind.Err : FrameKind.Reply,
      0,
      COMPAT_CONTROL_CHANNEL,
      header.corr,
      response,
    );
  }
}

/** One Host lane serves every window. The peer answers like Core: one at a time. */
async function exerciseConcurrent(
  reader: FrameReader,
  writer: WriteQueue,
): Promise<void> {
  const delivery = async (value: number) => {
    const { header, payload } = await withIoDeadline(reader.readFrame());
    expect(header.channel).toBe(COMPAT_CONTROL_CHANNEL);
    expect(payload).toEqual(
      Uint8Array.of(1, value, 2, 6, 114, 101, 115, 117, 108, 116, 1, value),
    );
    return header.corr;
  };
  const settle = (corr: number, response: Uint8Array) =>
    writer.writeFrame(
      FrameKind.Reply,
      0,
      COMPAT_CONTROL_CHANNEL,
      corr,
      response,
    );
  const first = await delivery(1);
  const marker = await withIoDeadline(reader.readFrame());
  expect(marker.header.channel).toBe(WINDOW_CHANNEL);
  await writer.writeFrame(
    FrameKind.Err,
    0,
    WINDOW_CHANNEL,
    marker.header.corr,
    encodeCallError("KELD-GUARD003", "ordering marker only"),
  );
  // A refused delivery still hands the lane on; a retired one takes no turn.
  await settle(first, Uint8Array.of(0, 1));
  await settle(await delivery(2), Uint8Array.of(0, 0));
  await settle(await delivery(4), Uint8Array.of(0, 0));
}

/** Holds the first delivery of each phase until the role has met its bound. */
async function exerciseSaturation(
  reader: FrameReader,
  writer: WriteQueue,
): Promise<void> {
  let held: number | undefined;
  let sequence = 0;
  for (;;) {
    const { header, payload } = await withIoDeadline(reader.readFrame());
    if (header.channel === WINDOW_CHANNEL) {
      await writer.writeFrame(
        FrameKind.Err,
        0,
        WINDOW_CHANNEL,
        header.corr,
        encodeCallError("KELD-GUARD003", "ordering marker only"),
      );
      if (held === undefined) throw new Error("no delivery was held");
      // A failed terminal returns its reservation too.
      await writer.writeFrame(
        FrameKind.Reply,
        0,
        COMPAT_CONTROL_CHANNEL,
        held,
        Uint8Array.of(0, 1),
      );
      held = undefined;
      continue;
    }
    expect(header.channel).toBe(COMPAT_CONTROL_CHANNEL);
    expect(held).toBeUndefined();
    const last = payload[1] === 1;
    const webview = last ? 1 : (payload[1]! & 0x7f) | (payload[2]! << 7);
    if (webview === 1_000) {
      held = header.corr;
      sequence = webview;
      continue;
    }
    if (!last) expect(webview).toBe(++sequence);
    await writer.writeFrame(
      FrameKind.Reply,
      0,
      COMPAT_CONTROL_CHANNEL,
      header.corr,
      Uint8Array.of(0, 0),
    );
    if (last) return;
  }
}

async function exchange(
  outcome:
    "fresh" | "successor" | "denied" | "terminals" | "concurrent" | "saturated",
): Promise<void> {
  const root =
    process.platform === "win32"
      ? undefined
      : mkdtempSync(join(tmpdir(), "kcb"));
  if (root) chmodSync(root, 0o700);
  const endpoint =
    root === undefined ? freshWin32AppLinkPipe() : join(root, "a.s");
  const reader = new FrameReader();
  const drain = new DrainSignal();
  let accept!: (socket: Bun.Socket<undefined>) => void;
  const accepted = new Promise<Bun.Socket<undefined>>((resolve) => {
    accept = resolve;
  });
  let connections = 0;
  const listener = Bun.listen<undefined>({
    unix: endpoint,
    socket: {
      binaryType: "uint8array",
      open(socket) {
        connections++;
        accept(socket);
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
      error(_socket, error) {
        reader.end(error);
      },
    },
  });
  const role = Bun.spawn(
    [
      process.execPath,
      join(import.meta.dir, "compat-source-link.test-role.ts"),
      outcome,
    ],
    {
      env: {
        ...process.env,
        KELD_APP_LINK: `${endpoint}#${"73".repeat(32)}`,
        KELD_NATIVE_WINDOW_FACADE: "1",
      },
      stdin: "ignore",
      stdout: "pipe",
      stderr: "pipe",
    },
  );
  try {
    const socket = await withIoDeadline(accepted);
    const writer = new WriteQueue(socket, drain);
    const hello = await withIoDeadline(reader.readFrame());
    expect(hello.header.kind).toBe(FrameKind.Hello);
    expect(hello.payload).toEqual(new Uint8Array(32).fill(0x73));
    await writer.writeFrame(FrameKind.Hello, 0, 0, 0, hello.payload);
    await writer.writeFrame(
      FrameKind.Event,
      0,
      LIFECYCLE_CHANNEL,
      0,
      Uint8Array.of(0),
    );
    const windows = await withIoDeadline(reader.readFrame());
    expect(windows.header.channel).toBe(LIFECYCLE_CHANNEL);
    expect(windows.payload).toEqual(Uint8Array.of(1, WINDOW_CHANNEL));
    const window = { id: 7, incarnation: 258n };
    await writer.writeFrame(
      FrameKind.Event,
      0,
      WINDOW_CHANNEL,
      0,
      encodeWindowEvent({
        variant: "Created",
        window,
        state: {
          bounds: { x: 0, y: 0, width: 640, height: 480 },
          focused: true,
          maximized: false,
          full_screen: false,
        },
        pending_close: null,
      }),
    );
    await writer.writeFrame(
      FrameKind.Event,
      0,
      WINDOW_CHANNEL,
      0,
      encodeWindowEvent({
        variant: "NavigationCommitted",
        window,
        document_generation: 2,
        native_url: "keld-app://actual/index.html",
      }),
    );
    await writer.writeFrame(
      FrameKind.Reply,
      0,
      LIFECYCLE_CHANNEL,
      windows.header.corr,
      Uint8Array.of(1),
    );
    const compat = await withIoDeadline(reader.readFrame());
    expect(compat.header.channel).toBe(LIFECYCLE_CHANNEL);
    expect(compat.payload).toEqual(Uint8Array.of(1, COMPAT_CONTROL_CHANNEL));
    // No RendererMessage is sent anywhere in this exchange.
    await writer.writeFrame(
      FrameKind.Event,
      0,
      COMPAT_CONTROL_CHANNEL,
      0,
      Uint8Array.of(2, 1, 2, 7, 0x82, 2),
    );
    if (outcome === "successor") {
      await writer.writeFrame(
        FrameKind.Event,
        0,
        WINDOW_CHANNEL,
        0,
        encodeWindowEvent({
          variant: "NavigationCommitted",
          window,
          document_generation: 4,
          native_url: "keld-app://actual/index.html",
        }),
      );
      await writer.writeFrame(
        FrameKind.Event,
        0,
        COMPAT_CONTROL_CHANNEL,
        0,
        Uint8Array.of(2, 1, 4, 7, 0x82, 2),
      );
      await writer.writeFrame(
        FrameKind.Event,
        0,
        COMPAT_CONTROL_CHANNEL,
        0,
        Uint8Array.of(1, 1, 2),
      );
    }
    await writer.writeFrame(
      FrameKind.Reply,
      0,
      LIFECYCLE_CHANNEL,
      compat.header.corr,
      Uint8Array.of(1),
    );
    if (outcome === "terminals") {
      await exerciseTerminals(reader, writer);
    } else if (outcome === "concurrent") {
      await exerciseConcurrent(reader, writer);
    } else if (outcome === "saturated") {
      await exerciseSaturation(reader, writer);
    } else {
      const call = await withIoDeadline(reader.readFrame());
      expect(call.header.kind).toBe(FrameKind.Call);
      expect(call.header.channel).toBe(COMPAT_CONTROL_CHANNEL);
      // Exact DeliverToOriginalDocument: real view 1, never WindowRef.id 7.
      expect(call.payload).toEqual(
        Uint8Array.of(
          1,
          1,
          outcome === "successor" ? 4 : 2,
          10,
          105,
          115,
          77,
          111,
          100,
          105,
          102,
          105,
          101,
          100,
          1,
          0,
        ),
      );
      await writer.writeFrame(
        outcome === "denied" ? FrameKind.Err : FrameKind.Reply,
        0,
        COMPAT_CONTROL_CHANNEL,
        call.header.corr,
        outcome === "denied"
          ? encodeCallError(
              "KELD-GUARD003",
              "channel is forbidden by the final Host grant",
            )
          : Uint8Array.of(0, 0),
      );
    }
    const [status, stdout, stderr] = await withIoDeadline(
      Promise.all([
        role.exited,
        new Response(role.stdout).text(),
        new Response(role.stderr).text(),
      ]),
    );
    expect(status).toBe(0);
    expect(stderr).toBe("");
    expect(stdout).toBe(
      "PASS bound-before-first-renderer-message " + outcome + "\n",
    );
    expect(connections).toBe(1);
  } finally {
    if (role.exitCode === null) role.kill();
    await role.exited;
    listener.stop(true);
    if (root) rmSync(root, { recursive: true, force: true });
  }
}

// The installed compat route is macOS-only; other facades have a separate Ready regression.
const nativeCompatTest = test.skipIf(process.platform !== "darwin");
nativeCompatTest(
  "only Consumed confirms delivery and a refusal leaves the same link usable",
  () => exchange("terminals"),
);
nativeCompatTest(
  "concurrent deliveries wait for the shared Host lane instead of losing one",
  () => exchange("concurrent"),
);
nativeCompatTest(
  "waiting deliveries are bounded by count and bytes, and capacity returns",
  () => exchange("saturated"),
);
nativeCompatTest(
  "main sends from Ready over the existing link before any renderer DATA",
  () => exchange("fresh"),
);
nativeCompatTest(
  "late A retirement cannot redirect the first link delivery from B",
  () => exchange("successor"),
);
nativeCompatTest(
  "bound target does not turn a final Host denial into delivery success",
  () => exchange("denied"),
);
