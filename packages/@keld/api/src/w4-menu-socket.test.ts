import { expect, test } from "bun:test";
import { chmodSync, mkdtempSync, rmSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  FrameKind,
  FrameReader,
  WriteQueue,
  DrainSignal,
  LIFECYCLE_CHANNEL,
  WINDOW_CHANNEL,
  COMPAT_CONTROL_CHANNEL,
  withIoDeadline,
} from "@keld/kipc";
import {
  decodeMenuQuitRequest,
  encodeMenuQuitReply,
  encodeMenuQuitIntent,
  decodeRuntimeProcessInit,
  type MenuQuitReply,
  type MenuQuitOperation,
} from "@keld/kipc/runtime-process-facts";
import {
  encodeWindowEvent,
  encodeWindowResponse,
  decodeWindowRequest,
} from "./window-codec.ts";
const base = JSON.parse(
  readFileSync(
    new URL(
      "../../kipc/test/fixtures/installed-launch-facts-v7.json",
      import.meta.url,
    ),
    "utf8",
  ),
);
const facts = {
  ...base,
  schema: 9,
  menuQuitCapability: {
    contract: "gh451-menu-only/v1",
    pairSha256: "sha256:" + "a".repeat(64),
    permissionsSha256: "sha256:" + "b".repeat(64),
  },
};
const win = { id: 1, incarnation: 2n };
const created = encodeWindowEvent({
  variant: "Created",
  window: win,
  state: {
    bounds: { x: 0, y: 0, width: 800, height: 600 },
    focused: true,
    maximized: false,
    full_screen: false,
  },
  pending_close: null,
});
type Message = {
  kind: string;
  events?: string[];
  ok?: boolean;
  message?: string;
  attempt?: number;
};
async function exchange(
  mode: string,
  drive: (s: any) => Promise<void>,
  hasWindow = false,
  deadline = 12000,
) {
  const root = mkdtempSync(join(tmpdir(), "w4m"));
  chmodSync(root, 0o700);
  const endpoint = join(root, "s");
  const reader = new FrameReader();
  const drain = new DrainSignal();
  let accept!: (socket: Bun.Socket<undefined>) => void;
  const opened = new Promise<Bun.Socket<undefined>>((r) => (accept = r));
  let connections = 0;
  const listener = Bun.listen<undefined>({
    unix: endpoint,
    socket: {
      binaryType: "uint8array",
      open(socket) {
        connections++;
        accept(socket);
      },
      data(_s, b) {
        reader.push(b);
      },
      drain() {
        drain.fire();
      },
      close() {
        reader.end(Error("peer closed"));
      },
      error(_s, e) {
        reader.end(e);
      },
    },
  });
  const messages: Message[] = [];
  let notify: () => void = () => {};
  const role = Bun.spawn(
    [
      process.execPath,
      "--no-install",
      "--no-env-file",
      "--define=__KELD_RUNTIME_PROCESS_FACTS__:true",
      "--define=__KELD_HOST_LAUNCH_FACTS__:" + JSON.stringify(facts),
      join(import.meta.dir, "w4-menu-socket.test-role.ts"),
      mode,
    ],
    {
      env: {
        ...process.env,
        KELD_NATIVE_WINDOW_FACADE: "1",
        KELD_APP_LINK: endpoint + "#" + "73".repeat(32),
      },
      stdin: "ignore",
      stdout: "pipe",
      stderr: "pipe",
      ipc(m) {
        messages.push(m as Message);
        notify();
      },
    },
  );
  let stdout = "";
  const out = (async () => {
      const decoder = new TextDecoder();
      let pending = "";
      for await (const chunk of role.stdout) {
        const text = decoder.decode(chunk, { stream: true });
        stdout += text;
        pending += text;
        for (;;) {
          const nl = pending.indexOf("\n");
          if (nl < 0) break;
          const line = pending.slice(0, nl);
          pending = pending.slice(nl + 1);
          try {
            messages.push(JSON.parse(line));
            notify();
          } catch {}
        }
      }
      return stdout;
    })(),
    err = new Response(role.stderr).text();
  const received = async (kind: string, attempt?: number) => {
    for (;;) {
      const i = messages.findIndex(
        (m) =>
          m.kind === kind && (attempt === undefined || m.attempt === attempt),
      );
      if (i >= 0) return messages.splice(i, 1)[0]!;
      await withIoDeadline(new Promise<void>((r) => (notify = r)), deadline);
    }
  };
  try {
    const socket = await withIoDeadline(opened);
    const writer = new WriteQueue(socket, drain);
    const read = () => withIoDeadline(reader.readFrame(), deadline);
    const hello = await read();
    expect(hello.header.kind).toBe(FrameKind.Hello);
    expect(hello.payload).toEqual(new Uint8Array(32).fill(0x73));
    await writer.writeFrame(FrameKind.Hello, 0, 0, 0, hello.payload);
    const replyRaw = (f: any, p: Uint8Array) =>
      writer.writeFrame(FrameKind.Reply, 0, f.header.channel, f.header.corr, p);
    const ev = (channel: number, p: Uint8Array) =>
      writer.writeFrame(FrameKind.Event, 0, channel, 0, p);
    const init = await read();
    expect(init.header.corr).toBe(1);
    expect(init.header.channel).toBe(LIFECYCLE_CHANNEL);
    expect(decodeRuntimeProcessInit(init.payload).versions.bun).toBe(
      process.versions.bun,
    );
    await replyRaw(init, Uint8Array.of(3));
    const sub = await read();
    expect([...sub.payload]).toEqual([1, WINDOW_CHANNEL]);
    if (hasWindow) await ev(WINDOW_CHANNEL, created);
    await replyRaw(sub, Uint8Array.of(1));
    const compat = await read();
    expect([...compat.payload]).toEqual([1, COMPAT_CONTROL_CHANNEL]);
    await replyRaw(compat, Uint8Array.of(1));
    await ev(LIFECYCLE_CHANNEL, Uint8Array.of(0));
    await received("ready");
    const call = async (kind: MenuQuitOperation["variant"], q?: bigint) => {
      const f = await read();
      expect(f.header.kind).toBe(FrameKind.Call);
      expect(f.header.channel).toBe(LIFECYCLE_CHANNEL);
      const op = decodeMenuQuitRequest(f.payload);
      expect(op.variant).toBe(kind);
      if (q !== undefined) expect(op.sequence).toBe(q);
      return { f, op };
    };
    const reply = (f: any, v: MenuQuitReply) =>
      replyRaw(f, encodeMenuQuitReply(v));
    await drive({
      socket,
      writer,
      read,
      replyRaw,
      reply,
      ev,
      call,
      received,
      messages,
    });
    expect(connections).toBe(1);
    if (role.exitCode === null) role.send({ kind: "finish" });
    expect(await withIoDeadline(role.exited, deadline)).toBe(0);
  } catch (e) {
    console.error("socket scenario failed", mode, messages);
    throw e;
  } finally {
    if (role.exitCode === null) role.kill();
    await role.exited;
    listener.stop(true);
    rmSync(root, { recursive: true, force: true });
    const stderr = await err;
    const stdout = await out;
    if (stderr || stdout) console.log(mode, "child output", stdout, stderr);
  }
}
const begun = (q: bigint, n: bigint | null = null): MenuQuitReply => ({
  sequence: q,
  phase: { variant: "Begun" },
  native_intent: n,
  receipt: { variant: "Begun", native_intent: n },
});
const prep = (q: bigint, n: bigint | null = null): MenuQuitReply => ({
  sequence: q,
  phase: { variant: "Prepared", prepared: 7n },
  native_intent: n,
  receipt: { variant: "Prepared", prepared: 7n },
});
const accepted = (q: bigint, n: bigint | null = null): MenuQuitReply => ({
  sequence: q,
  phase: { variant: "Accepted" },
  native_intent: n,
  receipt: { variant: "Accepted", prepared: 7n },
});
test(
  "authenticated accepted commit survives ACK and immediate EOF",
  () =>
    exchange("reentry", async (s) => {
      const b = await s.call("Begin", 1n);
      await s.reply(b.f, begun(1n));
      const p = await s.call("Prepare", 1n);
      await s.reply(p.f, prep(1n));
      const c = await s.call("Commit", 1n);
      await s.reply(c.f, accepted(1n));
      s.socket.end();
      const result = await s.received("result");
      expect(result.ok).toBe(true);
      expect(result.events).toEqual(["before", "will", "quit:0"]);
    }),
  15000,
);
test(
  "Prepare followed by EOF cannot produce terminal success",
  () =>
    exchange("early-eof", async (s) => {
      const b = await s.call("Begin", 1n);
      await s.reply(b.f, begun(1n));
      const p = await s.call("Prepare", 1n);
      await s.reply(p.f, prep(1n));
      s.socket.end();
      const result = await s.received("result");
      expect(result.ok).toBe(false);
      expect(result.events?.[0]).toBe("before");
      expect(result.events?.includes("quit:0")).toBe(false);
    }),
  15000,
);
test(
  "direct refused Begin obtains ordered absence Query before retirement",
  () =>
    exchange("refused", async (s) => {
      const b = await s.call("Begin", 1n);
      await s.reply(b.f, {
        sequence: 1n,
        phase: { variant: "NotAdmitted" },
        native_intent: null,
        receipt: {
          variant: "Refused",
          reason: { variant: "IntentUnavailable" },
        },
      });
      const q = await s.call("Query", 1n);
      expect(q.op.receipt_kind.variant).toBe("Begin");
      await s.reply(q.f, {
        sequence: 1n,
        phase: { variant: "NotAdmitted" },
        native_intent: null,
        receipt: { variant: "NoReceipt" },
      });
      const r = await s.call("RetireUnadmitted", 1n);
      await s.reply(r.f, {
        sequence: 1n,
        phase: {
          variant: "Settled",
          outcome: { variant: "RetiredUnadmitted" },
        },
        native_intent: null,
        receipt: { variant: "RetiredUnadmitted" },
      });
      const result = await s.received("result");
      expect(result.ok).toBe(false);
      expect(result.message).toContain("sequence retired");
    }),
  15000,
);
test(
  "cross-Q SweepClose Retained settles safely",
  () =>
    exchange(
      "retained",
      async (s) => {
        const b = await s.call("Begin", 1n);
        await s.reply(b.f, begun(1n));
        const c = await s.call("SweepClose", 1n);
        await s.reply(c.f, {
          sequence: 1n,
          phase: { variant: "Retained" },
          native_intent: null,
          receipt: { variant: "Retained", prepared: null },
        });
        const settle = await s.call("Settle", 1n);
        expect(settle.op.outcome.variant).toBe("Retained");
        await s.reply(settle.f, {
          sequence: 1n,
          phase: { variant: "Settled", outcome: { variant: "Retained" } },
          native_intent: null,
          receipt: { variant: "Settled", outcome: { variant: "Retained" } },
        });
        const result = await s.received("result");
        expect(result.ok).toBe(true);
        expect(result.events).toEqual(["before"]);
      },
      true,
    ),
  15000,
);
test(
  "lost Begin response uses one ordered Query on same socket",
  () =>
    exchange("timeout", async (s) => {
      const b = await s.call("Begin", 1n);
      const q = await s.call("Query", 1n);
      expect(q.op.receipt_kind.variant).toBe("Begin");
      expect(q.f.header.corr).not.toBe(b.f.header.corr);
      await s.reply(b.f, begun(1n));
      await s.reply(q.f, begun(1n));
      const p = await s.call("Prepare", 1n);
      await s.reply(p.f, prep(1n));
      const c = await s.call("Commit", 1n);
      await s.reply(c.f, accepted(1n));
      s.socket.end();
      const result = await s.received("result");
      expect(result.ok).toBe(true);
      expect(result.events).toEqual(["before", "will", "quit:0"]);
    }),
  20000,
);
test(
  "two genuine native intents, early close fact and veto before Sweep ACK, then fresh terminal",
  () =>
    exchange(
      "native-two",
      async (s) => {
        await s.ev(LIFECYCLE_CHANNEL, encodeMenuQuitIntent(11n));
        let b = await s.call("Begin", 1n);
        expect(b.op.native_intent).toBe(11n);
        await s.reply(b.f, begun(1n, 11n));
        let c = await s.call("SweepClose", 1n);
        await s.ev(
          WINDOW_CHANNEL,
          encodeWindowEvent({
            variant: "CloseRequested",
            window: win,
            close_seq: 3n,
          }),
        );
        const v = await s.read();
        expect(v.header.channel).toBe(WINDOW_CHANNEL);
        expect(decodeWindowRequest(v.payload)).toEqual({
          variant: "CloseReply",
          window: win,
          close_seq: 3n,
          verdict: "Veto",
        });
        await s.replyRaw(v, encodeWindowResponse({ variant: "ReplyApplied" }));
        await s.reply(c.f, {
          sequence: 1n,
          phase: { variant: "Sweeping" },
          native_intent: 11n,
          receipt: { variant: "CloseRequested", window: win, close_seq: 3n },
        });
        const cancel = await s.call("Cancel", 1n);
        await s.reply(cancel.f, {
          sequence: 1n,
          phase: { variant: "Canceled" },
          native_intent: 11n,
          receipt: { variant: "Canceled", prepared: null },
        });
        const settle = await s.call("Settle", 1n);
        await s.reply(settle.f, {
          sequence: 1n,
          phase: { variant: "Settled", outcome: { variant: "Canceled" } },
          native_intent: null,
          receipt: { variant: "Settled", outcome: { variant: "Canceled" } },
        });
        expect((await s.received("settled", 1)).events).toEqual(["before"]);
        await s.ev(LIFECYCLE_CHANNEL, encodeMenuQuitIntent(12n));
        b = await s.call("Begin", 2n);
        expect(b.op.native_intent).toBe(12n);
        await s.reply(b.f, begun(2n, 12n));
        c = await s.call("SweepClose", 2n);
        await s.ev(
          WINDOW_CHANNEL,
          encodeWindowEvent({
            variant: "CloseRequested",
            window: win,
            close_seq: 4n,
          }),
        );
        await s.ev(
          WINDOW_CHANNEL,
          encodeWindowEvent({ variant: "Destroyed", window: win }),
        );
        await s.ev(LIFECYCLE_CHANNEL, Uint8Array.of(1));
        await s.reply(c.f, {
          sequence: 2n,
          phase: { variant: "Sweeping" },
          native_intent: 12n,
          receipt: { variant: "CloseRequested", window: win, close_seq: 4n },
        });
        const p = await s.call("Prepare", 2n);
        await s.reply(p.f, prep(2n, 12n));
        const commit = await s.call("Commit", 2n);
        await s.reply(commit.f, accepted(2n, 12n));
        s.socket.end();
        expect((await s.received("settled", 2)).events).toEqual([
          "before",
          "before",
          "will",
          "quit:0",
        ]);
      },
      true,
    ),
  15000,
);

test(
  "hostile Promise constructor cannot fabricate a terminal ACK",
  () =>
    exchange("forge-promise", async (s) => {
      const b = await s.call("Begin", 1n);
      // Deliberately hold genuine Begin ACK. The application cannot manufacture
      // successful completion of Begin, Prepare or Commit while it is held.
      await Bun.sleep(150);
      expect(
        s.messages.filter(
          (m: Message) => m.kind === "quit" || m.kind === "result",
        ),
      ).toEqual([]);
      await s.reply(b.f, begun(1n));
      const p = await s.call("Prepare", 1n);
      await s.reply(p.f, prep(1n));
      const c = await s.call("Commit", 1n);
      await s.reply(c.f, accepted(1n));
      s.socket.end();
      const result = await s.received("result");
      expect(result.ok).toBe(true);
      expect(result.events).toEqual(["before", "will", "quit:0"]);
    }),
  15000,
);

test(
  "expired Commit is Canceled and settles, never emits quit",
  () =>
    exchange("expired", async (s) => {
      const b = await s.call("Begin", 1n);
      await s.reply(b.f, begun(1n));
      const p = await s.call("Prepare", 1n);
      await s.reply(p.f, prep(1n));
      const c = await s.call("Commit", 1n);
      await s.reply(c.f, {
        sequence: 1n,
        phase: { variant: "Canceled" },
        native_intent: null,
        receipt: { variant: "Canceled", prepared: 7n },
      });
      const settle = await s.call("Settle", 1n);
      expect(settle.op.outcome.variant).toBe("Canceled");
      await s.reply(settle.f, {
        sequence: 1n,
        phase: { variant: "Settled", outcome: { variant: "Canceled" } },
        native_intent: null,
        receipt: { variant: "Settled", outcome: { variant: "Canceled" } },
      });
      const result = await s.received("result");
      expect(result.ok).toBe(true);
      expect(result.events).toEqual(["before", "will"]);
    }),
  15000,
);

test(
  "failed ordered Query freezes menu only; ordinary admitted link survives",
  () =>
    exchange(
      "query-failed",
      async (s) => {
        const b = await s.call("Begin", 1n);
        await s.reply(b.f, {
          sequence: 1n,
          phase: { variant: "NotAdmitted" },
          native_intent: null,
          receipt: {
            variant: "Refused",
            reason: { variant: "IntentUnavailable" },
          },
        });
        const q = await s.call("Query", 1n);
        await s.replyRaw(q.f, Uint8Array.of(0xff));
        const result = await s.received("result");
        expect(result.ok).toBe(false);
        const admission = await s.received("admission");
        expect(admission).toEqual({
          kind: "admission",
          ordinary: true,
          menu: false,
        });
        const ordinary = await s.read();
        expect(ordinary.header.channel).toBe(WINDOW_CHANNEL);
        expect(decodeWindowRequest(ordinary.payload)).toEqual({
          variant: "SetMaximized",
          window: win,
          maximized: true,
        });
        await s.replyRaw(
          ordinary,
          encodeWindowResponse({ variant: "Accepted" }),
        );
        expect(await s.received("ordinary-reply")).toEqual({
          kind: "ordinary-reply",
          variant: "Accepted",
        });
      },
      true,
    ),
  15000,
);
