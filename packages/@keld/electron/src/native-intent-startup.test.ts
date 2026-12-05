/** Actual packed SDK + sealed preload + true main, with an authenticated test
 * peer. The child dependency is causally held; no elapsed-time assumption
 * defines listener enrollment. This is not native Host/signature acceptance. */
import { expect, test } from "bun:test";
import {
  mkdtempSync,
  mkdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { encodeWindowEvent } from "@keld/api/internal/window-codec";
import {
  COMPAT_CONTROL_CHANNEL,
  DrainSignal,
  encodePostcardString,
  FrameKind,
  FrameReader,
  LIFECYCLE_CHANNEL,
  WINDOW_CHANNEL,
  WriteQueue,
  withIoDeadline,
} from "@keld/kipc";
import { decodeRuntimeProcessInit } from "@keld/kipc/runtime-process-facts";

const sourceRoot = join(import.meta.dir, "../..");
const startupPath = "/private/tmp/startup-é.drawio";
const laterPath = "/private/tmp/after-listener.drawio";

async function runHeldDependency(
  stage: string,
  retire: boolean,
): Promise<void> {
  const socketRoot = mkdtempSync("/tmp/keld-intent-");
  const endpoint = join(socketRoot, "peer.sock");
  const reader = new FrameReader();
  const drain = new DrainSignal();
  let connections = 0;
  let accept!: (socket: Bun.Socket<undefined>) => void;
  const accepted = new Promise<Bun.Socket<undefined>>((resolve) => {
    accept = resolve;
  });
  const server = Bun.listen<undefined>({
    unix: endpoint,
    socket: {
      binaryType: "uint8array",
      open(socket) {
        connections += 1;
        if (connections === 1) accept(socket);
        else socket.terminate();
      },
      data(_socket, bytes) {
        reader.push(bytes);
      },
      drain() {
        drain.fire();
      },
      close() {
        reader.end(new Error("test peer closed"));
      },
      error() {},
    },
  });
  type Report = {
    kind: string;
    events?: string[];
    trueMain?: boolean;
    ready?: boolean;
  };
  const inbox: Report[] = [];
  let wake: ((value: Report) => void) | undefined;
  const entry = join(stage, "main.mjs");
  const preload = join(stage, "keld-installed-runtime-entry.mjs");
  const facts = JSON.parse(
    readFileSync(
      join(sourceRoot, "kipc/test/fixtures/installed-launch-facts-v7.json"),
      "utf8",
    ),
  );
  facts.root = stage;
  facts.resourcesRoot = join(stage, "..");
  const child = Bun.spawn(
    [
      process.execPath,
      "--no-install",
      "--no-env-file",
      "--define=__KELD_RUNTIME_PROCESS_FACTS__:true",
      `--define=__KELD_HOST_LAUNCH_FACTS__:${JSON.stringify(facts)}`,
      `--preload=${preload}`,
      "run",
      entry,
    ],
    {
      cwd: stage,
      env: {
        ...process.env,
        KELD_NATIVE_WINDOW_FACADE: "1",
        KELD_APP_LINK: endpoint + "#" + "72".repeat(32),
      },
      stdout: "pipe",
      stderr: "pipe",
      ipc(value) {
        const message = value as Report;
        if (wake) {
          const resolve = wake;
          wake = undefined;
          resolve(message);
        } else inbox.push(message);
      },
    },
  );
  const next = () =>
    withIoDeadline(
      Promise.race([
        Promise.resolve(
          inbox.shift() ??
            new Promise<Report>((resolve) => {
              wake = resolve;
            }),
        ),
        child.exited.then((code) => {
          throw new Error("child exited before observation: " + code);
        }),
      ]),
    );
  let socket: Bun.Socket<undefined> | undefined;
  let step = "hello";
  try {
    socket = await withIoDeadline(accepted);
    const writer = new WriteQueue(socket, drain);
    const hello = await withIoDeadline(reader.readFrame());
    expect(hello.header.kind).toBe(FrameKind.Hello);
    expect(hello.payload).toEqual(new Uint8Array(32).fill(0x72));
    await writer.writeFrame(FrameKind.Hello, 0, 0, 0, hello.payload);
    step = "init";
    const init = await withIoDeadline(reader.readFrame());
    expect(init.header).toMatchObject({
      kind: FrameKind.Call,
      channel: LIFECYCLE_CHANNEL,
      corr: 1,
    });
    decodeRuntimeProcessInit(init.payload);
    await writer.writeFrame(
      FrameKind.Reply,
      0,
      LIFECYCLE_CHANNEL,
      1,
      Uint8Array.of(3),
    );
    const subscription = await withIoDeadline(reader.readFrame());
    expect([...subscription.payload]).toEqual([1, WINDOW_CHANNEL]);
    await writer.writeFrame(
      FrameKind.Event,
      0,
      WINDOW_CHANNEL,
      0,
      encodeWindowEvent({
        variant: "DesktopSnapshot",
        epoch: 1n,
        snapshot: {
          primary_id: 17,
          displays: [
            {
              id: 17,
              bounds: { x: 0, y: 0, width: 1440, height: 900 },
              work_area: { x: 0, y: 24, width: 1440, height: 876 },
              scale_factor: 2,
            },
          ],
          should_use_dark_colors: false,
        },
      }),
    );
    await writer.writeFrame(
      FrameKind.Reply,
      0,
      LIFECYCLE_CHANNEL,
      subscription.header.corr,
      Uint8Array.of(1),
    );
    step = "compat replay";
    const compat = await withIoDeadline(reader.readFrame());
    expect([...compat.payload]).toEqual([1, COMPAT_CONTROL_CHANNEL]);
    const open = (path: string) =>
      Buffer.concat([Uint8Array.of(4), encodePostcardString(path)]);
    const event = (bytes: Uint8Array) =>
      writer.writeFrame(FrameKind.Event, 0, LIFECYCLE_CHANNEL, 0, bytes);
    // Real wire order: all three records precede the final subscription ACK.
    await event(Uint8Array.of(0));
    await event(open(startupPath));
    await event(Uint8Array.of(3));
    await writer.writeFrame(
      FrameKind.Reply,
      0,
      LIFECYCLE_CHANNEL,
      compat.header.corr,
      Uint8Array.of(1),
    );
    step = "held first dependency";
    expect(await next()).toEqual({ kind: "held", ready: true, events: [] });
    child.send({ kind: "probe-held" });
    expect(await next()).toEqual({ kind: "still-held", events: [] });
    if (retire) {
      socket.terminate();
      child.send({ kind: "retire-held" });
      expect(await next()).toEqual({ kind: "retired", events: [] });
      expect(await next()).toEqual({
        kind: "main",
        trueMain: true,
        events: [],
      });
    } else {
      child.send({ kind: "enroll-activate" });
      // Consumer streams are independent once one consumer is enrolled: the
      // queued reopen is delivered, while file-open remains retained for its
      // own first consumer.
      expect(await next()).toEqual({
        kind: "activate-only",
        events: ["activate"],
      });
      child.send({ kind: "remove-activate" });
      expect(await next()).toEqual({
        kind: "activate-removed",
        events: ["activate"],
      });
      await event(Uint8Array.of(3));
      // Same-link order proves the absent-listener reopen arrived before
      // re-enrollment. The other kind's startup file remains retained.
      await event(Uint8Array.of(1));
      expect(await next()).toEqual({
        kind: "absent-observed",
        events: ["activate"],
      });
      child.send({ kind: "re-enroll-activate" });
      expect(await next()).toEqual({
        kind: "activate-re-enrolled",
        events: ["activate"],
      });
      child.send({ kind: "enroll-file" });
      expect(await next()).toEqual({
        kind: "startup",
        events: ["activate", startupPath],
      });
      expect(await next()).toEqual({
        kind: "main",
        trueMain: true,
        events: ["activate", startupPath],
      });
      await event(open(laterPath));
      await event(Uint8Array.of(3));
      expect(await next()).toEqual({
        kind: "later",
        events: ["activate", startupPath, laterPath, "activate"],
      });
    }
    expect(connections).toBe(1);
    child.send({ kind: "finish" });
    expect(await withIoDeadline(child.exited)).toBe(0);
  } catch (error) {
    if (child.exitCode === null) child.kill();
    await child.exited;
    throw new Error(
      `held dependency (${retire ? "retired" : "live"}) at ${step}: ${String(error)}; ${await new Response(child.stderr).text()}`,
      { cause: error },
    );
  } finally {
    if (child.exitCode === null) child.kill();
    await child.exited;
    socket?.terminate();
    server.stop(true);
    rmSync(socketRoot, { recursive: true, force: true });
  }
}

test.skipIf(process.platform !== "darwin")(
  "packed original startup waits for actual listener enrollment and never replays retired intents",
  async () => {
    const root = realpathSync(mkdtempSync("/tmp/keld-packed-intents-"));
    const stage = join(root, "app");
    try {
      mkdirSync(stage);
      const packed = Bun.spawnSync(
        [
          process.execPath,
          join(sourceRoot, "kipc/scripts/package-artifacts.ts"),
          root,
          "--electron",
        ],
        { stdout: "pipe", stderr: "pipe" },
      );
      expect(packed.exitCode, packed.stderr.toString()).toBe(0);
      for (const name of ["api", "kipc", "electron"]) {
        const manifest = JSON.parse(
          readFileSync(join(sourceRoot, name, "package.json"), "utf8"),
        );
        const destination = join(stage, "node_modules", "@keld", name);
        mkdirSync(destination, { recursive: true });
        const extracted = Bun.spawnSync(
          [
            "tar",
            "-xzf",
            join(root, `keld-${name}-${manifest.version}.tgz`),
            "--strip-components=1",
            "-C",
            destination,
          ],
          { stdout: "pipe", stderr: "pipe" },
        );
        expect(extracted.exitCode, extracted.stderr.toString()).toBe(0);
      }
      writeFileSync(
        join(stage, "keld-installed-runtime-entry.mjs"),
        readFileSync(
          join(sourceRoot, "api/src/installed-runtime-entry.mjs"),
          "utf8",
        ).replace("__KELD_SELECTED_ENTRY__", JSON.stringify("main.mjs")),
      );
      writeFileSync(
        join(stage, "first.mjs"),
        `
import assert from "node:assert/strict";
import { app } from "@keld/electron";
import { getWindowSnapshots } from "@keld/api/internal/app";
const events = [];
const turn = () => new Promise(resolve => setImmediate(resolve));
const messages = [];
let waiting;
process.on("message", message => {
  if (message.kind === "finish") process.exit(0);
  if (waiting) { const resolve = waiting; waiting = undefined; resolve(message.kind); }
  else messages.push(message.kind);
});
const next = () => messages.shift() ?? new Promise(resolve => { waiting = resolve; });
const report = kind => process.send({kind, events:[...events]});
const activate = () => { events.push("activate"); check(); };
const file = (_event, path) => { events.push(path); check(); };
let startupResolve;
const startup = new Promise(resolve => { startupResolve = resolve; });
function check() {
  if (events.length === 2) startupResolve();
  else if (events.length === 4) report("later");
}
await app.whenReady();
process.send({kind:"held", ready:app.isReady(), events:[...events]});
assert.equal(await next(), "probe-held");
await turn(); await turn();
report("still-held");
const action = await next();
if (action === "retire-held") {
  // Wait for the real Source's terminal observation, not for an assumed
  // duration. Parent IPC deadline bounds the subprocess if it never ends.
  for (;;) {
    try { getWindowSnapshots(); } catch { break; }
    await turn();
  }
  await app.whenReady().then(() => {
    app.on("activate", activate);
    app.on("open-file", file);
  });
  await turn(); await turn();
  assert.deepEqual(events, []);
  report("retired");
} else {
  assert.equal(action, "enroll-activate");
  await app.whenReady().then(() => app.on("activate", activate));
  await turn(); await turn();
  report("activate-only");
  assert.equal(await next(), "remove-activate");
  app.removeListener("activate", activate);
  const observeAbsent = () => {
    app.removeListener("window-all-closed", observeAbsent);
    report("absent-observed");
  };
  app.on("window-all-closed", observeAbsent);
  report("activate-removed");
  assert.equal(await next(), "re-enroll-activate");
  app.on("activate", activate);
  await turn(); await turn();
  report("activate-re-enrolled");
  assert.equal(await next(), "enroll-file");
  await app.whenReady().then(() => app.on("open-file", file));
  await startup;
  report("startup");
}
export { events };
`,
      );
      writeFileSync(
        join(stage, "main.mjs"),
        `import {events} from "./first.mjs"; process.send({kind:"main",trueMain:import.meta.main,events:[...events]});`,
      );
      await runHeldDependency(stage, false);
      await runHeldDependency(stage, true);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  },
  30_000,
);
