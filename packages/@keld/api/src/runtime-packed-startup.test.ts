/**
 * Cross-platform installed-artifact boundary: a genuinely packed API/KIPC
 * distribution must resolve its bare exports and enter the real stamped
 * transport before reporting a missing Host link. This independent regression
 * provides subprocess stderr when Windows packaging fails before HELLO; it
 * does not replace the existing positive same-link Init/ACK oracle.
 */
import { expect, test } from "bun:test";
import {
  copyFileSync,
  linkSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { freshWin32AppLinkPipe } from "../../kipc/test/app-link-host.ts";
import {
  COMPAT_CONTROL_CHANNEL,
  DrainSignal,
  FrameKind,
  FrameReader,
  LIFECYCLE_CHANNEL,
  WINDOW_CHANNEL,
  withIoDeadline,
  WriteQueue,
} from "@keld/kipc";
import { decodeRuntimeProcessInit } from "@keld/kipc/runtime-process-facts";

type Message = {
  kind: string;
  entryStarted?: boolean;
  entryStartedAtNs?: string;
  probeObservedAtNs?: string;
  before?: Record<string, string>;
  appReady?: boolean;
  observedHostReady?: boolean;
  entryIdentity?: {
    importMetaMain: boolean;
    bunMainMatchesArgv1: boolean;
    originalMatchesArgv2: boolean;
    argc: number;
  };
  payload?: number[];
};

/** A calibrated interval proves early execution only if its entire interval
 * precedes the Host reply write. An overlap is uncertainty, not evidence. */
function classifyEntryTime(
  entry: bigint,
  lowerOffset: bigint,
  upperOffset: bigint,
  replyStart: bigint,
): "early" | "after" | "overlap" {
  if (lowerOffset > upperOffset) throw new Error("invalid clock calibration");
  if (entry + upperOffset < replyStart) return "early";
  if (entry + lowerOffset >= replyStart) return "after";
  return "overlap";
}

test("clock interval distinguishes proven early execution from uncertainty", () => {
  expect(classifyEntryTime(1n, -2n, 1n, 0n)).toBe("overlap");
  expect(classifyEntryTime(-2n, -2n, 1n, 0n)).toBe("early");
  expect(classifyEntryTime(2n, -2n, 1n, 0n)).toBe("after");
  expect(() => classifyEntryTime(0n, 1n, -2n, 0n)).toThrow(
    "invalid clock calibration",
  );
});

function withEntryMainIdentityProbe(source: string): string {
  const anchor =
    'process.send?.({ kind: "entry", before, after: { ...process.versions } });';
  expect(source.includes(anchor)).toBe(true);
  return (
    'import { statSync } from "node:fs";\n' +
    'import { fileURLToPath } from "node:url";\n' +
    "const __keld_entry_started_at_ns = process.hrtime.bigint().toString();\n" +
    `function sameUsablePhysicalFile(a, b) {
  const first = statSync(a, { bigint: true });
  const second = statSync(b, { bigint: true });
  // An unavailable device/inode is not authority to call two paths equal.
  // This matches the package artifact's strict portable file-ID contract.
  return first.dev !== 0n && first.ino !== 0n &&
    second.dev !== 0n && second.ino !== 0n &&
    first.dev === second.dev && first.ino === second.ino;
}
` +
    source.replace(
      anchor,
      `process.send?.({
  kind: "entry",
  before,
  after: { ...process.versions },
  entryStartedAtNs: __keld_entry_started_at_ns,
  entryIdentity: {
    importMetaMain: import.meta.main,
    bunMainMatchesArgv1:
      sameUsablePhysicalFile(Bun.main, process.argv[1]),
    originalMatchesArgv2:
      process.argv[2] !== undefined &&
      sameUsablePhysicalFile(process.argv[2], fileURLToPath(import.meta.url)),
    argc: process.argv.length,
  },
});`,
    )
  );
}

/** Reports from inside the child whether the original has started. */
const ENTRY_OBSERVER = `process.on("message", (message) => {
  if (message?.kind === "probe-entry-execution") {
    process.send?.({
      kind: "entry-execution-observed",
      entryStarted: globalThis.__keld_test_entry_executed === true,
      probeObservedAtNs: process.hrtime.bigint().toString(),
    });
  }
});`;

/** Packs the real API and KIPC distributions and installs them in `stage`. */
function installPackedSdk(stage: string): void {
  const producer = join(
    import.meta.dir,
    "../../kipc/scripts/package-artifacts.ts",
  );
  const packed = Bun.spawnSync([process.execPath, producer, stage], {
    stdout: "pipe",
    stderr: "pipe",
  });
  expect(
    packed.exitCode,
    packed.stdout.toString() + packed.stderr.toString(),
  ).toBe(0);
  for (const name of ["api", "kipc"]) {
    const manifest = JSON.parse(
      readFileSync(join(import.meta.dir, `../../${name}/package.json`), "utf8"),
    );
    mkdirSync(join(stage, "node_modules", "@keld", name), {
      recursive: true,
    });
    const extracted = Bun.spawnSync(
      [
        "tar",
        "-xzf",
        `keld-${name}-${manifest.version}.tgz`,
        "--strip-components=1",
        "-C",
        `node_modules/@keld/${name}`,
      ],
      { cwd: stage, stdout: "pipe", stderr: "pipe" },
    );
    expect(extracted.exitCode, extracted.stderr.toString()).toBe(0);
  }
}

/** The real entry fixture with the readiness and identity probes. */
function writeProbedEntry(entry: string): void {
  writeFileSync(
    entry,
    readFileSync(
      join(import.meta.dir, "runtime-preload-entry.fixture.mjs"),
      "utf8",
    )
      .replace('"./app.ts"', '"@keld/api"')
      .replace(
        "await app.whenReady();",
        `import { hasObservedHostReady } from "@keld/api/internal/app";
process.on("message", message => {
  if (message?.kind === "probe-ready") {
  process.send?.({
    kind: "probe-ready",
    appReady: app.isReady(),
    observedHostReady: hasObservedHostReady(),
  });
  }
});
await app.whenReady();`,
      ),
  );
  writeFileSync(entry, withEntryMainIdentityProbe(readFileSync(entry, "utf8")));
}

/** An independent raw WorkerLink EVENT oracle, without API Ready mediation. */
async function provePackedRawEvent(
  stage: string,
  withPriorCalls = false,
  fullReceiveTable = false,
): Promise<void> {
  const local = mkdtempSync(join(tmpdir(), "krp-packed-raw-"));
  const endpoint =
    process.platform === "win32"
      ? freshWin32AppLinkPipe()
      : join(local, "raw.sock");
  const reader = new FrameReader();
  const drain = new DrainSignal();
  let accept!: (socket: Bun.Socket<undefined>) => void;
  const opened = new Promise<Bun.Socket<undefined>>((resolve) => {
    accept = resolve;
  });
  const server = Bun.listen<undefined>({
    unix: endpoint,
    socket: {
      binaryType: "uint8array",
      open(socket) {
        accept(socket);
      },
      data(_socket, bytes) {
        reader.push(bytes);
      },
      drain() {
        drain.fire();
      },
      close() {
        reader.end(new Error("raw peer closed"));
      },
      error() {},
    },
  });
  const rawEntry = join(stage, "raw-event.mjs");
  writeFileSync(
    rawEntry,
    `import {
  WorkerLink,
  LIFECYCLE_CHANNEL,
  WINDOW_CHANNEL,
  COMPAT_CONTROL_CHANNEL,
} from "@keld/kipc";
const fullReceive = process.env.KELD_RAW_FULL_RECEIVE === "1";
const link = await WorkerLink.open({
  link: process.env.KELD_APP_LINK,
  receive: {
    eventChannels: fullReceive
      ? [LIFECYCLE_CHANNEL, WINDOW_CHANNEL, COMPAT_CONTROL_CHANNEL]
      : [LIFECYCLE_CHANNEL],
    callReceivers: fullReceive ? [{ policy: "echoReceiver" }] : [],
  },
});
link.onEvent(LIFECYCLE_CHANNEL, (bytes) => {
  process.send?.({ kind: "raw-event", payload: [...bytes] });
});
if (process.env.KELD_RAW_PRIOR_CALLS === "1") {
  for (const value of [41, 42]) {
    const reply = await link.call(LIFECYCLE_CHANNEL, Uint8Array.of(value), 5000);
    if (reply.length !== 1 || reply[0] !== value) {
      throw new Error("raw packed call reply was not identical");
    }
  }
}
process.on("message", message => {
  if (message?.kind === "finish") {
    link.close();
    process.exit(0);
  }
});
process.send?.({ kind: "listening" });
`,
  );
  let listening!: (message: Message) => void;
  let evented!: (message: Message) => void;
  const listeningReady = new Promise<Message>((resolve) => {
    listening = resolve;
  });
  const eventReady = new Promise<Message>((resolve) => {
    evented = resolve;
  });
  const child = Bun.spawn(
    [process.execPath, "--no-env-file", "--no-install", rawEntry],
    {
      cwd: stage,
      env: {
        ...process.env,
        KELD_APP_LINK: endpoint + "#" + "72".repeat(32),
        KELD_RAW_PRIOR_CALLS: withPriorCalls ? "1" : "0",
        KELD_RAW_FULL_RECEIVE: fullReceiveTable ? "1" : "0",
      },
      stdout: "pipe",
      stderr: "pipe",
      ipc(message) {
        const value = message as Message;
        if (value.kind === "listening") listening(value);
        if (value.kind === "raw-event") evented(value);
      },
    },
  );
  let socket: Bun.Socket<undefined> | undefined;
  let phase = "hello";
  try {
    socket = await withIoDeadline(opened);
    const writer = new WriteQueue(socket, drain);
    const hello = await withIoDeadline(reader.readFrame());
    expect(hello.header.kind).toBe(FrameKind.Hello);
    await writer.writeFrame(
      FrameKind.Hello,
      0,
      0,
      0,
      new Uint8Array(32).fill(0x72),
    );
    if (withPriorCalls) {
      for (const expected of [41, 42]) {
        phase = `call-${expected}`;
        const call = await withIoDeadline(reader.readFrame());
        expect(call.header.kind).toBe(FrameKind.Call);
        expect(call.header.channel).toBe(LIFECYCLE_CHANNEL);
        expect([...call.payload]).toEqual([expected]);
        await writer.writeFrame(
          FrameKind.Reply,
          0,
          LIFECYCLE_CHANNEL,
          call.header.corr,
          Uint8Array.of(expected),
        );
      }
    }
    phase = "listen";
    expect((await withIoDeadline(listeningReady)).kind).toBe("listening");
    phase = "raw-event";
    await writer.writeFrame(
      FrameKind.Event,
      0,
      LIFECYCLE_CHANNEL,
      0,
      Uint8Array.of(0),
    );
    const received = await withIoDeadline(eventReady);
    expect(received.kind).toBe("raw-event");
    expect(received.payload).toEqual([0]);
    phase = "exit";
    child.send({ kind: "finish" });
    expect(await withIoDeadline(child.exited)).toBe(0);
  } catch (error) {
    child.kill();
    await child.exited;
    const stderr = await new Response(child.stderr).text();
    throw new Error(
      `packed raw WorkerLink phase=${phase}, error=${String(error)}, child_stderr=${stderr.slice(-1800)}`,
      { cause: error },
    );
  } finally {
    child.kill();
    await child.exited;
    socket?.end();
    server.stop(true);
    rmSync(local, { recursive: true, force: true });
  }
}

/** A compiled main (GH-1704) in the place of Bun and its arguments. */
interface CompiledMain {
  command: string[];
  cwd: string;
  /** Also withhold the Init acknowledgement, for the probe or for ever. */
  holdInit?: "probe" | "forever";
}

async function provePackedHandshake(
  stage: string,
  wrapper: string,
  entry: string,
  inheritCwd = false,
  preloadByAlias = false,
  preloadRelative = false,
  singleGraphBootstrap = false,
  rejectInitAck = false,
  verifiedOriginalEntry?: string,
  signedPreloadMode = false,
  probeEntryBeforeLastSubscription = false,
  compiled?: CompiledMain,
): Promise<void> {
  if (probeEntryBeforeLastSubscription) {
    expect(signedPreloadMode).toBe(true);
  }
  const socketDir = mkdtempSync(join(tmpdir(), "krp-packed-live-"));
  const endpoint =
    process.platform === "win32"
      ? freshWin32AppLinkPipe()
      : join(socketDir, "live.sock");
  const reader = new FrameReader();
  const secondaryReader = new FrameReader();
  const drain = new DrainSignal();
  const secondaryDrain = new DrainSignal();
  const timeline: string[] = [];
  let primarySocket: Bun.Socket<undefined> | undefined;
  let secondarySocket: Bun.Socket<undefined> | undefined;
  let secondaryClassification: Promise<string> | undefined;
  const classifySecondary = async (socket: Bun.Socket<undefined>) => {
    try {
      // Observe the extra link while its own HELLO deadline is still live.
      // Never advance its application lifecycle or send a synthetic Ready.
      const hello = await withIoDeadline(secondaryReader.readFrame());
      expect(hello.header).toMatchObject({
        kind: FrameKind.Hello,
        channel: 0,
        corr: 0,
        flags: 0,
      });
      expect(hello.payload).toEqual(new Uint8Array(32).fill(0x72));
      const writer = new WriteQueue(socket, secondaryDrain);
      await writer.writeFrame(
        FrameKind.Hello,
        0,
        0,
        0,
        new Uint8Array(32).fill(0x72),
      );
      const first = await withIoDeadline(secondaryReader.readFrame());
      expect(first.header).toMatchObject({
        kind: FrameKind.Call,
        channel: LIFECYCLE_CHANNEL,
        corr: 1,
        flags: 0,
      });
      if (
        first.payload.length === 2 &&
        first.payload[0] === 1 &&
        first.payload[1] === WINDOW_CHANNEL
      ) {
        return "second-link-subscribe-without-runtime-init";
      }
      try {
        decodeRuntimeProcessInit(first.payload);
        return "second-link-runtime-process-init";
      } catch {
        return `unrecognized-lifecycle-call-len=${first.payload.length}`;
      }
    } catch (error) {
      return `secondary-probe-error=${String(error)}`;
    }
  };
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
        connections++;
        timeline.push(`socket-open-${connections}`);
        if (connections === 1) {
          primarySocket = socket;
          accept(socket);
        } else {
          secondarySocket = socket;
          if (connections === 2)
            secondaryClassification = classifySecondary(socket);
        }
      },
      data(socket, bytes) {
        if (socket === primarySocket) reader.push(bytes);
        else secondaryReader.push(bytes);
      },
      drain() {
        drain.fire();
        secondaryDrain.fire();
      },
      close() {
        reader.end(new Error("packed test peer closed"));
      },
      error() {},
    },
  });
  const messages: Message[] = [];
  let authenticated = false;
  let enteredBeforeAuth = 0;
  let finalReplyWriteStartNs: bigint | undefined;
  let childToHostOffsetLowerNs: bigint | undefined;
  let childToHostOffsetUpperNs: bigint | undefined;
  let pending: ((message: Message) => void) | undefined;
  let pendingProbe: ((message: Message) => void) | undefined;
  let pendingEntryProbe: ((message: Message) => void) | undefined;
  // A separate test-owned preload registers this observer before the signed
  // preload begins. The original main sets its own flag on first evaluation.
  // This checks execution *in the child*, rather than when IPC reaches Host.
  const entryProbe = join(stage, "test-entry-execution-observer.mjs");
  if (probeEntryBeforeLastSubscription) {
    writeFileSync(entryProbe, ENTRY_OBSERVER);
  }
  const child = Bun.spawn(
    compiled?.command ?? [
      process.execPath,
      "--no-env-file",
      "--no-install",
      "--define=__KELD_RUNTIME_PROCESS_FACTS__:true",
      ...(probeEntryBeforeLastSubscription ? [`--preload=${entryProbe}`] : []),
      ...(signedPreloadMode
        ? [`--preload=${entry}`]
        : singleGraphBootstrap
          ? []
          : [
              "--preload",
              preloadRelative
                ? "./node_modules/@keld/api/runtime-preload.js"
                : preloadByAlias
                  ? "@keld/api/runtime-preload"
                  : wrapper,
            ]),
      ...(verifiedOriginalEntry === undefined || signedPreloadMode
        ? []
        : ["run"]),
      signedPreloadMode ? verifiedOriginalEntry! : entry,
      // Bun receives only its verified main at argv[1], with no user tokens.
    ],
    {
      ...(inheritCwd ? {} : { cwd: compiled?.cwd ?? stage }),
      env: {
        ...process.env,
        KELD_APP_LINK: endpoint + "#" + "72".repeat(32),
        KELD_NATIVE_WINDOW_FACADE: "1",
      },
      stdout: "pipe",
      stderr: "pipe",
      ipc(message) {
        const value = message as Message;
        timeline.push(`child-${value.kind}`);
        if (value.kind === "entry" && !authenticated) enteredBeforeAuth++;
        if (value.kind === "entry-execution-observed") {
          const resolve = pendingEntryProbe;
          pendingEntryProbe = undefined;
          resolve?.(value);
          return;
        }
        if (value.kind === "probe-ready") {
          const resolve = pendingProbe;
          pendingProbe = undefined;
          resolve?.(value);
          return;
        }
        if (pending) {
          const resolve = pending;
          pending = undefined;
          resolve(value);
        } else {
          messages.push(value);
        }
      },
    },
  );
  const next = () =>
    messages.shift() ??
    new Promise<Message>((resolve) => {
      pending = resolve;
    });
  async function probeReadyState(): Promise<Message> {
    if (pendingProbe !== undefined)
      throw new Error("only one diagnostic probe may be in flight");
    const outcome = new Promise<Message>((resolve) => {
      pendingProbe = resolve;
    });
    child.send({ kind: "probe-ready" });
    try {
      return await withIoDeadline(outcome, 1_500);
    } finally {
      pendingProbe = undefined;
    }
  }
  /** The child answers on another path while the Host withholds `reply`. */
  async function expectEntryNotStarted(reply: string): Promise<void> {
    // Bun process.hrtime bigint values have process-dependent origins.
    // Calibrate the child clock to the Host clock through three causally
    // bounded IPC round trips while the final Host ACK is withheld.
    // Intersect the offset intervals; an unsupported or drifting clock
    // must fail instead of returning a false negative.
    for (let probe = 0; probe < 3; probe++) {
      const observation = new Promise<Message>((resolve) => {
        pendingEntryProbe = resolve;
      });
      const probeSentAtNs = process.hrtime.bigint();
      child.send({ kind: "probe-entry-execution" });
      const observed = await withIoDeadline(observation, 1_500);
      const probeReceivedAtNs = process.hrtime.bigint();
      expect(observed.kind).toBe("entry-execution-observed");
      const observedAtNs = BigInt(observed.probeObservedAtNs ?? "0");
      const lower = probeSentAtNs - observedAtNs;
      const upper = probeReceivedAtNs - observedAtNs;
      if (
        childToHostOffsetLowerNs === undefined ||
        lower > childToHostOffsetLowerNs
      )
        childToHostOffsetLowerNs = lower;
      if (
        childToHostOffsetUpperNs === undefined ||
        upper < childToHostOffsetUpperNs
      )
        childToHostOffsetUpperNs = upper;
      expect(childToHostOffsetLowerNs <= childToHostOffsetUpperNs!).toBe(true);
      if (observed.entryStarted !== false)
        throw new Error(`original executed before ${reply}`);
    }
  }
  let socket: Bun.Socket<undefined> | undefined;
  let step = "accept";
  try {
    socket = await Promise.race([
      withIoDeadline(accepted),
      child.exited.then((code) => {
        throw new Error(`child exited before Host accepted it: ${code}`);
      }),
    ]);
    const writer = new WriteQueue(socket, drain);
    step = "hello";
    const hello = await withIoDeadline(reader.readFrame());
    expect(hello.header.kind).toBe(FrameKind.Hello);
    await writer.writeFrame(
      FrameKind.Hello,
      0,
      0,
      0,
      new Uint8Array(32).fill(0x72),
    );
    step = "init";
    const init = await withIoDeadline(reader.readFrame());
    expect(init.header).toMatchObject({
      kind: FrameKind.Call,
      channel: LIFECYCLE_CHANNEL,
      corr: 1,
      flags: 0,
    });
    const captured = decodeRuntimeProcessInit(init.payload);
    if (compiled?.holdInit !== undefined) {
      step = "entry-before-init-acknowledgement";
      await expectEntryNotStarted("Init acknowledgement");
    }
    if (compiled?.holdInit === "forever") {
      // The child ends by its own deadline and never evaluates the original.
      step = "timed-out-init";
      expect(await withIoDeadline(child.exited, 20_000)).not.toBe(0);
      expect(messages.some((value) => value.kind === "entry")).toBe(false);
      expect(enteredBeforeAuth).toBe(0);
      expect(connections).toBe(1);
      return;
    }
    await writer.writeFrame(
      FrameKind.Reply,
      0,
      LIFECYCLE_CHANNEL,
      1,
      Uint8Array.of(rejectInitAck ? 1 : 3),
    );
    if (rejectInitAck) {
      // A host refusal must retire the one link before any user entry. No
      // subscriptions, Ready, second socket or successfully-loaded user code.
      step = "rejected-init";
      expect(await withIoDeadline(child.exited)).not.toBe(0);
      expect(await new Response(child.stderr).text()).toContain(
        "Runtime facts require",
      );
      expect(messages.some((value) => value.kind === "entry")).toBe(false);
      expect(enteredBeforeAuth).toBe(0);
      expect(connections).toBe(1);
      return;
    }
    for (const channel of process.platform === "darwin"
      ? [WINDOW_CHANNEL, COMPAT_CONTROL_CHANNEL]
      : [WINDOW_CHANNEL]) {
      step = `subscribe-${channel}`;
      const call = await withIoDeadline(reader.readFrame());
      expect(call.header.kind).toBe(FrameKind.Call);
      expect(call.header.channel).toBe(LIFECYCLE_CHANNEL);
      expect([...call.payload]).toEqual([1, channel]);
      if (
        probeEntryBeforeLastSubscription &&
        channel === COMPAT_CONTROL_CHANNEL
      ) {
        // Hold the LAST subscription reply. The child probe runs on an
        // independent IPC message path while this Host frame is withheld.
        // A missing await in the signed preload exposes true here.
        step = "entry-before-final-subscription-reply";
        await expectEntryNotStarted("final subscription reply");
      }
      if (
        probeEntryBeforeLastSubscription &&
        channel === COMPAT_CONTROL_CHANNEL
      ) {
        // Capture the entire withheld-reply interval, not only the preceding
        // probe instant. A child can send its `entry` IPC notification late;
        // compare its first *execution* timestamp after receiving the entry.
        finalReplyWriteStartNs = process.hrtime.bigint();
      }
      await writer.writeFrame(
        FrameKind.Reply,
        0,
        LIFECYCLE_CHANNEL,
        call.header.corr,
        Uint8Array.of(1),
      );
    }
    authenticated = true;
    await writer.writeFrame(
      FrameKind.Event,
      0,
      LIFECYCLE_CHANNEL,
      0,
      Uint8Array.of(0),
    );
    // Windows named-pipe writes can remain queued after an otherwise
    // successful socket.write. Test whether a real flush exposes the Ready
    // record without a second frame, timer delay or forged readiness.
    if (process.platform === "win32") socket.flush();
    step = "entry";
    const entered = await withIoDeadline(Promise.resolve(next()));
    expect(entered.kind).toBe("entry");
    expect(enteredBeforeAuth).toBe(0);
    if (probeEntryBeforeLastSubscription) {
      expect(finalReplyWriteStartNs).toBeDefined();
      expect(childToHostOffsetLowerNs).toBeDefined();
      expect(childToHostOffsetUpperNs).toBeDefined();
      // A later-delivered IPC entry cannot hide a start during the entire
      // period when the last Subscribe reply was still withheld. Use the
      // whole calibrated interval. The independent held-ACK probes above
      // still prove that the child did not enter at those observation points.
      expect(entered.entryStartedAtNs).toMatch(/^\d+$/);
      const classification = classifyEntryTime(
        BigInt(entered.entryStartedAtNs!),
        childToHostOffsetLowerNs!,
        childToHostOffsetUpperNs!,
        finalReplyWriteStartNs!,
      );
      if (classification === "early")
        throw new Error("original executed before final subscription reply");
    }
    expect(entered.before).toEqual(captured.versions);
    // One real Bun main must share the authenticated SDK with its preloader.
    // The signed Mac preload leaves import.meta.main truthful for the original.
    expect(entered.entryIdentity?.bunMainMatchesArgv1).toBe(true);
    if (signedPreloadMode) {
      expect(entered.entryIdentity).toEqual({
        importMetaMain: true,
        bunMainMatchesArgv1: true,
        originalMatchesArgv2: false,
        argc: 2,
      });
    } else if (verifiedOriginalEntry) {
      expect(entered.entryIdentity).toEqual({
        importMetaMain: false,
        bunMainMatchesArgv1: true,
        originalMatchesArgv2: false,
        argc: 2,
      });
    } else if (singleGraphBootstrap) {
      expect(entered.entryIdentity).toEqual({
        importMetaMain: false,
        bunMainMatchesArgv1: true,
        originalMatchesArgv2: false,
        argc: 2,
      });
    } else {
      expect(entered.entryIdentity).toEqual({
        importMetaMain: true,
        bunMainMatchesArgv1: true,
        originalMatchesArgv2: false,
        argc: 2,
      });
    }
    // Test-only IPC introspection must itself respond before a failure is
    // trusted; it never mutates Host state or supplies a synthetic Ready.
    const observation = await probeReadyState();
    expect(typeof observation.appReady).toBe("boolean");
    expect(typeof observation.observedHostReady).toBe("boolean");
    step = "ready";
    expect((await withIoDeadline(Promise.resolve(next()))).kind).toBe("ready");
    expect(connections).toBe(1);
    step = "clean exit";
    child.send({ kind: "finish" });
    expect(await withIoDeadline(child.exited)).toBe(0);
    // No other thread of the program evaluated the original again.
    expect(messages).toEqual([]);
    expect(connections).toBe(1);
  } catch (error) {
    let observed = "unavailable";
    if (step === "ready" && child.exitCode === null) {
      try {
        const state = await probeReadyState();
        observed = `appReady=${String(state.appReady)}, observedHostReady=${String(state.observedHostReady)}`;
      } catch (probeError) {
        observed = `probe-error=${String(probeError)}`;
      }
    }
    let second = "none";
    if (secondaryClassification) second = await secondaryClassification;
    child.kill();
    const exitCode = await child.exited;
    const stderr = await new Response(child.stderr).text();
    const stdout = await new Response(child.stdout).text();
    throw new Error(
      `packed app-link mode=${compiled ? "compiled" : signedPreloadMode ? "sealed-preload-true-main" : verifiedOriginalEntry === undefined ? (singleGraphBootstrap ? "bootstrap" : "preload") : "root-signed-bootstrap"}, preload=${preloadRelative ? "relative" : preloadByAlias ? "export" : "absolute"}, cwd=${inheritCwd ? "inherited" : "stage"}, stage=${step}, host_connections=${connections}, order=${timeline.join(">")}, secondary_first=${second}, child_exit=${exitCode}, observed=${observed}, cause=${String(error)}; child_stdout=${stdout.slice(-1000)}; child_stderr=${stderr.slice(-2500)}`,
      { cause: error },
    );
  } finally {
    child.kill();
    await child.exited;
    socket?.end();
    secondarySocket?.end();
    server.stop(true);
    rmSync(socketDir, { recursive: true, force: true });
  }
}

test("packed SDK resolves, fails closed unbound and authenticates over its stamped link", async () => {
  const stage = mkdtempSync(join(tmpdir(), "krp-packed-startup-"));
  try {
    installPackedSdk(stage);

    // Isolate Bun's process-phase module cache without any Host socket or
    // patched release module. A preloaded app object and entry-owned app
    // object must be identical, regardless of ESM/CommonJS loading form.
    // Collect all four outcomes before asserting, so one Windows failure
    // cannot hide whether a different loader form shares the same owner.
    const esmPreload = join(stage, "cache-preload.mjs");
    const cjsPreload = join(stage, "cache-preload.cjs");
    const esmEntry = join(stage, "cache-entry.mjs");
    const cjsEntry = join(stage, "cache-entry.cjs");
    writeFileSync(
      esmPreload,
      'import { app } from "@keld/api/internal/app"; globalThis.__keld_cache_probe_app = app;\n',
    );
    writeFileSync(
      cjsPreload,
      'globalThis.__keld_cache_probe_app = require("@keld/api/internal/app").app;\n',
    );
    writeFileSync(
      esmEntry,
      'import { app } from "@keld/api"; console.log(JSON.stringify({ same: app === globalThis.__keld_cache_probe_app }));\n',
    );
    writeFileSync(
      cjsEntry,
      'const { app } = require("@keld/api"); console.log(JSON.stringify({ same: app === globalThis.__keld_cache_probe_app }));\n',
    );
    const cacheIdentity: Record<string, unknown> = {};
    for (const [label, preload, script] of [
      ["esm-esm", esmPreload, esmEntry],
      ["commonjs-esm", cjsPreload, esmEntry],
      ["esm-commonjs", esmPreload, cjsEntry],
      ["commonjs-commonjs", cjsPreload, cjsEntry],
    ] as const) {
      const checked = Bun.spawnSync(
        [
          process.execPath,
          "--no-env-file",
          "--no-install",
          "--preload",
          preload,
          script,
        ],
        { cwd: stage, stdout: "pipe", stderr: "pipe", timeout: 9_000 },
      );
      if (checked.exitCode !== 0) {
        cacheIdentity[label] = {
          exit: checked.exitCode,
          stderr: checked.stderr.toString().slice(-400),
        };
      } else {
        try {
          cacheIdentity[label] = JSON.parse(
            checked.stdout.toString().trim(),
          ).same;
        } catch {
          cacheIdentity[label] = "invalid-cached-identity-output";
        }
      }
    }
    // Only test-owned booleans and typed module-load failures are logged.
    console.info(
      "PACKED_CROSS_PHASE_APP_IDENTITY",
      JSON.stringify(cacheIdentity),
    );
    // Bun 1.4.4 on Windows intentionally does NOT support a shared
    // application singleton across CLI --preload and main module phases.
    // The supported signed Host route instead runs the immutable app-root
    // bootstrap as Bun main and imports the original in ONE ESM graph; the
    // strict positive below independently proves authentic Init/ACK/Ready,
    // exactly one link and clean exit. Preserve this *negative* cross-phase
    // oracle so a later runtime change cannot silently reenable that route
    // without reevaluating the dedicated Host entry/argv contracts.
    const expectedCrossPhase = process.platform === "win32" ? false : true;
    expect(cacheIdentity).toEqual({
      "esm-esm": expectedCrossPhase,
      "commonjs-esm": expectedCrossPhase,
      "esm-commonjs": expectedCrossPhase,
      "commonjs-commonjs": expectedCrossPhase,
    });

    // Bun must deduplicate the preload's relative app.js import and the
    // installed package's public + internal export paths on every OS.
    // Otherwise Ready is published on one app singleton but awaited on another.
    const identity = join(stage, "module-identity.mjs");
    writeFileSync(
      identity,
      `import { app as publicApp } from "@keld/api";
import { app as internalApp } from "@keld/api/internal/app";
import { app as relativeApp } from "./node_modules/@keld/api/app.js";
console.log(JSON.stringify([
  publicApp === internalApp,
  publicApp === relativeApp,
  internalApp === relativeApp,
]));`,
    );
    const checkedIdentity = Bun.spawnSync(
      [process.execPath, "--no-env-file", "--no-install", identity],
      { cwd: stage, stdout: "pipe", stderr: "pipe", timeout: 9_000 },
    );
    expect(checkedIdentity.exitCode, checkedIdentity.stderr.toString()).toBe(0);
    expect(checkedIdentity.stdout.toString()).toBe("[true,true,true]\n");
    expect(checkedIdentity.stderr.toString()).toBe("");

    await provePackedRawEvent(stage);
    await provePackedRawEvent(stage, true);
    await provePackedRawEvent(stage, true, true);
    const entry = join(stage, "entry.mjs");
    writeFileSync(
      entry,
      'import {app} from "@keld/api"; console.log("API_IMPORT", typeof app.whenReady);\n',
    );
    const importResult = Bun.spawnSync(
      [process.execPath, "--no-env-file", "--no-install", entry],
      { cwd: stage, stdout: "pipe", stderr: "pipe", timeout: 9_000 },
    );
    expect(importResult.exitCode, importResult.stderr.toString()).toBe(0);
    expect(importResult.stdout.toString()).toBe("API_IMPORT function\n");
    expect(importResult.stderr.toString()).toBe("");

    const wrapper = join(stage, "node_modules/@keld/api/runtime-preload.js");
    const missingEndpoint =
      process.platform === "win32"
        ? freshWin32AppLinkPipe()
        : join(stage, "unbound.sock");
    const preloadResult = Bun.spawnSync(
      [
        process.execPath,
        "--no-env-file",
        "--no-install",
        "--define=__KELD_RUNTIME_PROCESS_FACTS__:true",
        "--preload",
        wrapper,
        entry,
      ],
      {
        cwd: stage,
        env: {
          ...process.env,
          KELD_APP_LINK: missingEndpoint + "#" + "72".repeat(32),
          KELD_NATIVE_WINDOW_FACADE: "1",
        },
        stdout: "pipe",
        stderr: "pipe",
        timeout: 9_000,
      },
    );
    expect(
      preloadResult.exitCode,
      preloadResult.stdout.toString() + preloadResult.stderr.toString(),
    ).toBe(1);
    expect(preloadResult.stdout.toString()).toBe("");
    expect(preloadResult.stderr.toString()).toContain("KELD-IPC-001");

    // Keep the authenticated positive path as strict as the existing
    // owner-controlled ACK test, but include stage-specific child stderr.
    // This proves whether Windows fails before connection, at Init, or later.
    writeProbedEntry(entry);
    if (process.platform === "win32") {
      // Bun 1.4.4 Windows has a known CLI --preload/main module-cache split.
      // Do NOT treat its dual-phase path as a valid Ready oracle. Instead
      // execute a test-owned one-graph bootstrap as Bun main,
      // with the static sealed original, and enforce the unchanged real
      // HELLO/Init ACK/both subscriptions/Ready/one-link/clean-exit contract
      // under both stage-owned and inherited working-directory conditions.
      // The independent packed test below additionally tests bad Init ACK,
      // unauthorized selector and all malformed original-entry controls.
      const supported = join(stage, "test-owned-single-graph-bootstrap.mjs");
      writeFileSync(
        supported,
        'import { bootHostSelectedEntry } from "@keld/api/internal/app";\nawait bootHostSelectedEntry(() => import("./entry.mjs"));\n',
      );
      await provePackedHandshake(
        stage,
        wrapper,
        supported,
        false,
        false,
        false,
        true,
        false,
        entry,
      );
      await provePackedHandshake(
        stage,
        wrapper,
        supported,
        true,
        false,
        false,
        true,
        false,
        entry,
      );
    } else {
      // Legacy CLI preload remains a supported positive path where the
      // runtime shares its preload and entry cache. Preserve every existing
      // spelling and inherited-cwd acceptance without weakening assertions.
      await provePackedHandshake(stage, wrapper, entry, false, false, true);
      await provePackedHandshake(stage, wrapper, entry, false, true);
      await provePackedHandshake(stage, wrapper, entry);
      await provePackedHandshake(stage, wrapper, entry, true);
    }
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
}, 30_000);

test("single-graph entry boots the installed API before user code on one Host link", async () => {
  const stage = mkdtempSync(join(tmpdir(), "krp-single-graph-"));
  try {
    installPackedSdk(stage);
    const entry = join(stage, "real-user-entry.mjs");
    writeProbedEntry(entry);
    // Two different files with byte-identical sources must not pass a
    // physical identity oracle merely because they share a volume, content,
    // basename shape or a Windows normalization rule. The signed bootstrap
    // additionally binds the exact original through its compiled literal.
    const distinctDecoy = join(stage, "byte-identical-unselected.mjs");
    writeFileSync(distinctDecoy, readFileSync(entry));
    const selectedIdentity = statSync(entry, { bigint: true });
    const decoyIdentity = statSync(distinctDecoy, { bigint: true });
    expect(selectedIdentity.dev !== 0n && selectedIdentity.ino !== 0n).toBe(
      true,
    );
    expect(decoyIdentity.dev !== 0n && decoyIdentity.ino !== 0n).toBe(true);
    expect(
      selectedIdentity.dev === decoyIdentity.dev &&
        selectedIdentity.ino === decoyIdentity.ino,
    ).toBe(false);
    const bootstrap = join(stage, "host-selected-bootstrap.mjs");
    writeFileSync(
      bootstrap,
      `// A candidate Host-owned entry: no app selected path or privileged global.
import { bootHostSelectedEntry } from "@keld/api/internal/app";
await bootHostSelectedEntry(() => import("./real-user-entry.mjs"));
`,
    );
    const wrapper = join(stage, "node_modules/@keld/api/runtime-preload.js");

    // An app-selected invocation without the Host's immutable launch define
    // must be refused before executing even the first user dependency.
    const unselected = Bun.spawnSync(
      [process.execPath, "--no-env-file", "--no-install", bootstrap],
      {
        cwd: stage,
        env: {
          ...process.env,
          KELD_APP_LINK: "not-a-qualified-host-link",
          KELD_NATIVE_WINDOW_FACADE: "1",
        },
        stdout: "pipe",
        stderr: "pipe",
        timeout: 9_000,
      },
    );
    expect(
      unselected.exitCode,
      unselected.stdout.toString() + unselected.stderr.toString(),
    ).toBe(1);
    expect(unselected.stdout.toString()).toBe("");
    expect(unselected.stderr.toString()).toContain("KELD-IPC-005");

    // Invalid loader arguments must be rejected locally *before* the trusted
    // bootstrap can contact its endpoint or evaluate a user module.
    const invalidBootstrap = join(stage, "invalid-bootstrap.mjs");
    writeFileSync(
      invalidBootstrap,
      'import { bootHostSelectedEntry } from "@keld/api/internal/app";\nawait bootHostSelectedEntry(null);\n',
    );
    const invalidLoader = Bun.spawnSync(
      [
        process.execPath,
        "--no-env-file",
        "--no-install",
        "--define=__KELD_RUNTIME_PROCESS_FACTS__:true",
        invalidBootstrap,
      ],
      {
        cwd: stage,
        env: {
          ...process.env,
          KELD_APP_LINK: "not-a-qualified-host-link",
          KELD_NATIVE_WINDOW_FACADE: "1",
        },
        stdout: "pipe",
        stderr: "pipe",
        timeout: 9_000,
      },
    );
    expect(
      invalidLoader.exitCode,
      invalidLoader.stdout.toString() + invalidLoader.stderr.toString(),
    ).toBe(1);
    expect(invalidLoader.stdout.toString()).toBe("");
    expect(invalidLoader.stderr.toString()).toContain("KELD-IPC-005");

    // This fail-closed bootstrap must NOT evaluate the user entry when its
    // Host-minted endpoint is absent. No locally fabricated Ready or session.
    const missingEndpoint =
      process.platform === "win32"
        ? freshWin32AppLinkPipe()
        : join(stage, "unbound.sock");
    const refused = Bun.spawnSync(
      [
        process.execPath,
        "--no-env-file",
        "--no-install",
        "--define=__KELD_RUNTIME_PROCESS_FACTS__:true",
        bootstrap,
      ],
      {
        cwd: stage,
        env: {
          ...process.env,
          KELD_APP_LINK: missingEndpoint + "#" + "72".repeat(32),
          KELD_NATIVE_WINDOW_FACADE: "1",
        },
        stdout: "pipe",
        stderr: "pipe",
        timeout: 9_000,
      },
    );
    expect(
      refused.exitCode,
      refused.stdout.toString() + refused.stderr.toString(),
    ).toBe(1);
    expect(refused.stdout.toString()).toBe("");
    expect(refused.stderr.toString()).toContain("KELD-IPC-001");

    await provePackedHandshake(
      stage,
      wrapper,
      bootstrap,
      false,
      false,
      false,
      true,
    );
    // The same supported entry path must never start user code when Host Init
    // is rejected; do not turn an ACK-denial into a local Ready or retry.
    await provePackedHandshake(
      stage,
      wrapper,
      bootstrap,
      false,
      false,
      false,
      true,
      true,
    );
    // Render the same compile-time template marker as Core's deterministic
    // source producer, from this fixture's boot-selected relative main. The
    // Core unit contract independently checks these exact generated bytes,
    // marker count, and rejects unsafe import names before Pack signs them.
    // Unlike an SDK package-local entry, this source stays at the app root.
    const installedBootstrap = join(stage, "keld-installed-runtime-entry.mjs");
    const ownerTemplate = readFileSync(
      join(import.meta.dir, "installed-runtime-entry.mjs"),
      "utf8",
    );
    const marker = "__KELD_SELECTED_ENTRY__";
    expect(ownerTemplate.split(marker)).toHaveLength(2);
    const selectedOriginal = "real-user-entry.mjs";
    writeFileSync(
      installedBootstrap,
      ownerTemplate.replaceAll(marker, JSON.stringify(selectedOriginal)),
    );
    expect(readFileSync(installedBootstrap, "utf8")).toContain(
      "await bootHostSelectedEntry(async () => undefined);",
    );
    if (process.platform === "darwin") {
      // A main-only original must really execute as Bun's main. The existing
      // bootstrap-as-main route makes this original fail before its entry IPC.
      writeFileSync(
        entry,
        "globalThis.__keld_test_entry_executed = true;\n" +
          'if (!import.meta.main) throw new Error("original main identity changed");\n' +
          readFileSync(entry, "utf8"),
      );
      await provePackedHandshake(
        stage,
        wrapper,
        installedBootstrap,
        false,
        false,
        false,
        true,
        false,
        entry,
        true,
      );
      await provePackedHandshake(
        stage,
        wrapper,
        installedBootstrap,
        false,
        false,
        false,
        true,
        true,
        entry,
        true,
      );
      await provePackedHandshake(
        stage,
        wrapper,
        installedBootstrap,
        false,
        false,
        false,
        true,
        false,
        entry,
        true,
        true,
      );
      const savedBootstrap = readFileSync(installedBootstrap, "utf8");
      const noAwaitBootstrap = savedBootstrap.replace(
        "await bootHostSelectedEntry(async () => undefined);",
        "void bootHostSelectedEntry(async () => undefined);",
      );
      expect(noAwaitBootstrap).not.toBe(savedBootstrap);
      writeFileSync(installedBootstrap, noAwaitBootstrap);
      try {
        await expect(
          provePackedHandshake(
            stage,
            wrapper,
            installedBootstrap,
            false,
            false,
            false,
            true,
            false,
            entry,
            true,
            true,
          ),
        ).rejects.toThrow("original executed before final subscription reply");
      } finally {
        writeFileSync(installedBootstrap, savedBootstrap);
      }

      // The signed selector is a filesystem pathname, not an import URL.
      // Graph admission permits spaces: run that exact physical original as
      // Bun's truthful main, after both Host subscriptions and Ready, rather
      // than stopping at a Core-only acceptance assertion.
      const spacedOriginal = "real user entry.mjs";
      const spacedEntry = join(stage, spacedOriginal);
      writeFileSync(spacedEntry, readFileSync(entry, "utf8"));
      writeFileSync(
        installedBootstrap,
        ownerTemplate.replaceAll(marker, JSON.stringify(spacedOriginal)),
      );
      await provePackedHandshake(
        stage,
        wrapper,
        installedBootstrap,
        false,
        false,
        false,
        true,
        false,
        spacedEntry,
        true,
        true,
      );
      writeFileSync(installedBootstrap, savedBootstrap);
    }

    // Extra argv cannot select another original, even when a different file
    // physically exists inside the app. The literal is the only selector.
    const specialEntry = join(stage, "original#percent%.mjs");
    writeFileSync(specialEntry, readFileSync(entry));

    // %2e%2e is a literal admissible directory name, not an encoded parent
    // traversal. It must load the exact graph-selected in-root file or fail;
    // it may never escape the app root to a different module.
    const encodedParentLiteral = join(stage, "%2e%2e");
    mkdirSync(encodedParentLiteral, { recursive: true });
    const encodedEntry = join(encodedParentLiteral, "literal-original.mjs");
    writeFileSync(encodedEntry, readFileSync(entry));

    // The '?' name is a valid graph pathname on Unix, not an import URL.
    // Selecting a different physical main must fail by identity even though
    // its literal is legal. On Windows the absent filename must fail closed.
    const unsupportedEntry = join(stage, "original?query.mjs");
    if (process.platform !== "win32") {
      writeFileSync(unsupportedEntry, readFileSync(entry));
    }
    writeFileSync(
      installedBootstrap,
      ownerTemplate.replaceAll(marker, JSON.stringify("original?query.mjs")),
    );
    const refusedQuestion = Bun.spawnSync(
      [
        process.execPath,
        "--no-env-file",
        "--no-install",
        "--define=__KELD_RUNTIME_PROCESS_FACTS__:true",
        `--preload=${installedBootstrap}`,
        "run",
        entry,
      ],
      {
        cwd: stage,
        env: {
          ...process.env,
          KELD_APP_LINK: "not-a-qualified-host-link",
          KELD_NATIVE_WINDOW_FACADE: "1",
        },
        stdout: "pipe",
        stderr: "pipe",
        timeout: 9_000,
      },
    );
    expect(refusedQuestion.exitCode).toBe(1);
    expect(refusedQuestion.stdout.toString()).toBe("");
    expect(refusedQuestion.stderr.toString()).toContain("KELD-IPC-005");
    writeFileSync(
      installedBootstrap,
      ownerTemplate.replaceAll(marker, JSON.stringify(selectedOriginal)),
    );

    // A valid-arity Host bootstrap must fail before importing its original
    // when a signed source leaf is absent, a directory, a self-alias or an
    // escaping symlink. These check the actual compiled literal, not only
    // rejected extra command-line arguments.
    const signedDirectory = join(stage, "signed-directory");
    mkdirSync(signedDirectory);
    const hardlinkSelf = join(stage, "hardlink-bootstrap.mjs");
    linkSync(installedBootstrap, hardlinkSelf);
    const outsideDirectory = mkdtempSync(join(tmpdir(), "krp-signed-outside-"));
    try {
      const outsideEntry = join(outsideDirectory, "outside.mjs");
      writeFileSync(outsideEntry, 'console.log("UNAUTHORIZED_ORIGINAL");\n');
      const escapedEntry = join(stage, "symlink-escaped-original.mjs");
      if (process.platform !== "win32") symlinkSync(outsideEntry, escapedEntry);
      const signedLiteralNegatives = [
        [
          "missing",
          "missing-original.mjs",
          entry,
          "Host-admitted entry cannot be resolved.",
        ],
        [
          "directory",
          "signed-directory",
          entry,
          "Host-admitted entry requires a usable regular file identity.",
        ],
        // Selecting the preload itself as Bun main can change its import.meta
        // shape. Instead exercise the owning alias guard before main identity.
        [
          "self",
          "keld-installed-runtime-entry.mjs",
          entry,
          "Host-admitted entry aliases the sealed bootstrap.",
        ],
        [
          "hardlink-self",
          "hardlink-bootstrap.mjs",
          entry,
          "Host-admitted entry aliases the sealed bootstrap.",
        ],
        [
          "parent-traversal",
          "../outside.mjs",
          entry,
          "Sealed original entry has an invalid relative source path.",
        ],
        [
          "encoded-parent",
          "%2e%2e/literal-original.mjs",
          entry,
          "Bun main is not the sealed original entry.",
        ],
        ...(process.platform === "win32"
          ? []
          : [
              [
                "symlink-outside-root",
                "symlink-escaped-original.mjs",
                outsideEntry,
                "Host-selected original entry is outside its app root.",
              ],
            ]),
      ];
      for (const [name, literal, main, detail] of signedLiteralNegatives) {
        writeFileSync(
          installedBootstrap,
          ownerTemplate.replaceAll(marker, JSON.stringify(literal)),
        );
        const denied = Bun.spawnSync(
          [
            process.execPath,
            "--no-env-file",
            "--no-install",
            "--define=__KELD_RUNTIME_PROCESS_FACTS__:true",
            `--preload=${installedBootstrap}`,
            "run",
            main,
          ],
          {
            cwd: stage,
            env: {
              ...process.env,
              KELD_APP_LINK: "not-a-qualified-host-link",
              KELD_NATIVE_WINDOW_FACADE: "1",
            },
            stdout: "pipe",
            stderr: "pipe",
            timeout: 9_000,
          },
        );
        expect(
          denied.exitCode,
          `${name}: ${denied.stdout.toString()} ${denied.stderr.toString()}`,
        ).toBe(1);
        expect(denied.stdout.toString(), name).toBe("");
        expect(denied.stderr.toString(), name).toContain("KELD-IPC-005");
        expect(denied.stderr.toString(), name).toContain(detail);
      }
    } finally {
      rmSync(outsideDirectory, { recursive: true, force: true });
    }
    writeFileSync(
      installedBootstrap,
      ownerTemplate.replaceAll(marker, JSON.stringify(selectedOriginal)),
    );

    // An unselected or malformed invocation of the exact generated module
    // must not load arbitrary original code or start an app-link handshake.
    const outsideRoot = join(stage, "outside-selected.mjs");
    writeFileSync(outsideRoot, 'console.log("UNAUTHORIZED_ORIGINAL");\n');
    for (const [name, hasHostSelector, selected, extra] of [
      ["without-host-selector", false, entry, []],
      ["unexpected-relative-user-argument", true, "./outside-selected.mjs", []],
      ["unexpected-absolute-user-argument", true, outsideRoot, []],
      ["unexpected-alternate-user-argument", true, specialEntry, []],
      ["unexpected-encoded-user-argument", true, encodedEntry, []],
      ["extra-argument", true, entry, ["another-app.mjs"]],
    ] as const) {
      const denied = Bun.spawnSync(
        [
          process.execPath,
          "--no-env-file",
          "--no-install",
          ...(hasHostSelector
            ? ["--define=__KELD_RUNTIME_PROCESS_FACTS__:true"]
            : []),
          `--preload=${installedBootstrap}`,
          "run",
          selected,
          ...extra,
        ],
        {
          cwd: stage,
          env: {
            ...process.env,
            KELD_APP_LINK: "not-a-qualified-host-link",
            KELD_NATIVE_WINDOW_FACADE: "1",
          },
          stdout: "pipe",
          stderr: "pipe",
          timeout: 9_000,
        },
      );
      expect(
        denied.exitCode,
        `${name}: ${denied.stdout.toString()} ${denied.stderr.toString()}`,
      ).toBe(1);
      expect(denied.stdout.toString()).toBe("");
      expect(denied.stderr.toString()).toContain("KELD-IPC-005");
    }
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
}, 30_000);

// GH-1704 AC-3 and AC-7: the program that the shipping generator compiles, on the
// Host boundary that a real Host cannot hold. The installed runs are in
// crates/keld-host/tests/no_flag/macos/compiled_main.rs.
test.skipIf(process.platform !== "darwin" || process.arch !== "arm64")(
  "a compiled main keeps the original behind the barrier and checks its transport",
  async () => {
    const outer = realpathSync(mkdtempSync(join(tmpdir(), "krp-compiled-")));
    try {
      const stage = join(outer, "built/app");
      mkdirSync(stage, { recursive: true });
      installPackedSdk(stage);
      const entry = join(stage, "real-user-entry.mjs");
      writeProbedEntry(entry);
      const started = "globalThis.__keld_test_entry_executed = true;\n";
      writeFileSync(entry, started + readFileSync(entry, "utf8"));
      const facts = [
        "kipc/src/launch-facts.ts",
        "electron/src/process-facts.ts",
        "electron/src/installed-launch-preload.ts",
      ];
      for (const file of facts) {
        const target = join(stage, "keld-launch-facts", file);
        mkdirSync(dirname(target), { recursive: true });
        copyFileSync(join(import.meta.dir, "../..", file), target);
      }
      // The compiled preload also registers the observer of the held replies.
      const preload = "test-observed-preload.mjs";
      writeFileSync(
        join(stage, preload),
        `import "./keld-launch-facts/${facts[2]}";\n${ENTRY_OBSERVER}`,
      );
      const generator = readFileSync(
        join(
          import.meta.dir,
          "../../../../crates/keld-pack/src/macos/compile_main.mjs",
        ),
        "utf8",
      );
      const compile = (name: string, source = generator): string => {
        const script = join(outer, `${name}.mjs`);
        const out = join(outer, name);
        writeFileSync(script, source);
        const request = {
          entry: "real-user-entry.mjs",
          generated: [
            preload,
            ...facts.map((file) => `keld-launch-facts/${file}`),
          ],
          preload,
          accepted: [],
          out,
        };
        const compiled = Bun.spawnSync(
          [
            process.execPath,
            "--config=/dev/null",
            "--tsconfig-override=/dev/null",
            "--no-env-file",
            "--no-install",
            "run",
            script,
            JSON.stringify(request),
          ],
          { cwd: stage, stdout: "pipe", stderr: "pipe" },
        );
        expect(
          compiled.stdout.toString().trim(),
          compiled.stderr.toString(),
        ).toBe('{"compiled":true}');
        return out;
      };
      const program = compile("program");
      // The single fault of AC-3. This original only marks its start, because an
      // early use of the facade would open the link without the Init call.
      const app = join(outer, "moved/app");
      mkdirSync(app, { recursive: true });
      copyFileSync(entry, join(app, "real-user-entry.mjs"));
      writeFileSync(entry, started);
      const original = "await import(${JSON.stringify(`./${entry}`)});";
      expect(generator.split(original)).toHaveLength(2);
      const early = compile(
        "early",
        generator.replace(
          original,
          original.replace("await import(", "import ").replace(");", ";"),
        ),
      );
      // The single fault of AC-7: one byte after the stamp.
      const transport = join(stage, "node_modules/@keld/kipc/transport.js");
      const stamped = readFileSync(transport, "utf8");
      writeFileSync(transport, `${stamped}\n`);
      const edited = compile("edited");

      // Only the first original stays, at a new place; every other source is gone.
      rmSync(join(outer, "built"), { recursive: true });
      const run = (
        executable: string,
        holdInit?: CompiledMain["holdInit"],
        rejectInitAck = false,
      ) =>
        provePackedHandshake(
          outer,
          "",
          "",
          false,
          false,
          false,
          true,
          rejectInitAck,
          "",
          true,
          true,
          {
            command: [
              executable,
              `--define=__KELD_HOST_LAUNCH_FACTS__:${JSON.stringify({
                schema: 6,
                kind: "local-development",
                name: "Demo",
                version: "1.0.0",
                root: app,
                resourcesRoot: dirname(app),
              })}`,
            ],
            cwd: app,
            holdInit,
          },
        );
      await run(program);
      await run(program, "probe");
      await run(program, undefined, true);
      await run(program, "forever");
      await expect(run(early, "probe")).rejects.toThrow(
        "original executed before Init acknowledgement",
      );
      await expect(run(early)).rejects.toThrow(
        "original executed before final subscription reply",
      );
      const refused = run(edited);
      await expect(refused).rejects.toThrow("KELD-IPC-005");
      await expect(refused).rejects.toThrow("host_connections=0");
    } finally {
      rmSync(outer, { recursive: true, force: true });
    }
  },
  60_000,
);
