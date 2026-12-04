import { expect, test } from "bun:test";
import { randomUUID } from "node:crypto";
import {
  closeSync,
  existsSync,
  mkdtempSync,
  openSync,
  rmSync,
  readFileSync,
  writeFileSync,
  mkdirSync,
} from "node:fs";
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
import { decodeRuntimeProcessInit } from "@keld/kipc/runtime-process-facts";

import { freshWin32AppLinkPipe } from "../../kipc/test/app-link-host.ts";

type Message = {
  kind: string;
  entered?: boolean;
  before?: Record<string, string>;
  after?: Record<string, string>;
};
async function launch(
  observer: boolean,
  mutant = false,
  installed?: { wrapper: string; entry: string; bootstrap?: string },
  observe?: (
    stage: string,
    resources: {
      dir: string;
      wrapper?: string;
      server?: Bun.SocketListener<undefined>;
      proc?: Bun.Subprocess<"ignore", "pipe", "pipe">;
    },
  ) => void,
) {
  const dir = mkdtempSync(join(tmpdir(), "krp-"));
  let closeHost = () => {};
  let stopChild = () => {};
  let awaitExit: (() => Promise<unknown>) | undefined;
  let mutantWrapper: string | undefined;
  let disposal: Promise<void> | undefined;
  function dispose(): Promise<void> {
    return (disposal ??= (async () => {
      const errors: unknown[] = [];
      for (const action of [closeHost, stopChild]) {
        try {
          action();
        } catch (error) {
          errors.push(error);
        }
      }
      let reaped = !awaitExit;
      try {
        await awaitExit?.();
        reaped = true;
      } catch (error) {
        errors.push(error);
      }
      // Preserve the fixture if child ownership could not be discharged.
      if (reaped) {
        for (const path of [dir, mutantWrapper]) {
          if (path === undefined) continue;
          try {
            rmSync(path, { recursive: true, force: true });
          } catch (error) {
            errors.push(error);
          }
        }
      }
      if (errors.length)
        throw new AggregateError(errors, "Launch cleanup failed");
    })());
  }
  try {
    observe?.("directory", { dir });
    const endpoint =
      process.platform === "win32" ? freshWin32AppLinkPipe() : join(dir, "s");
    const reader = new FrameReader();
    const drain = new DrainSignal();
    let connections = 0;
    let open!: (socket: Bun.Socket<undefined>) => void;
    const opened = new Promise<Bun.Socket<undefined>>((resolve) => {
      open = resolve;
    });
    const server = Bun.listen<undefined>({
      unix: endpoint,
      socket: {
        binaryType: "uint8array",
        open(socket) {
          connections++;
          open(socket);
        },
        data(_socket, data) {
          reader.push(data);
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
    closeHost = () => server.stop(true);
    observe?.("listener", { dir, server });
    const messages: Message[] = [];
    let pending: ((message: Message) => void) | undefined;
    let wrapper =
      installed?.wrapper ?? join(import.meta.dir, "runtime-preload.ts");
    if (mutant) {
      // Keep relative SDK imports on the same module graph, but own a unique
      // sibling file so independent test runs cannot overwrite or remove it.
      const source = readFileSync(
        join(import.meta.dir, "runtime-preload.ts"),
        "utf8",
      );
      const marker = "await preloadRuntimeProcessFacts(process.versions)";
      expect(source.split(marker)).toHaveLength(2);
      wrapper = join(
        import.meta.dir,
        `.runtime-preload-no-await-${randomUUID()}.fixture.ts`,
      );
      const output = openSync(wrapper, "wx", 0o600);
      mutantWrapper = wrapper;
      try {
        writeFileSync(
          output,
          source.replace(
            marker,
            "void preloadRuntimeProcessFacts(process.versions)",
          ),
        );
      } finally {
        closeSync(output);
      }
    }
    const command = [
      process.execPath,
      "--no-env-file",
      "--no-install",
      "--define=__KELD_RUNTIME_PROCESS_FACTS__:true",
      ...(observer
        ? [
            "--preload",
            join(import.meta.dir, "runtime-preload-observer.fixture.mjs"),
          ]
        : []),
      ...(installed?.bootstrap ? [] : ["--preload", wrapper]),
      ...(installed?.bootstrap
        ? ["run", installed.bootstrap, installed.entry]
        : [
            installed?.entry ??
              join(import.meta.dir, "runtime-preload-entry.fixture.mjs"),
          ]),
    ];
    const proc = Bun.spawn(command, {
      env: {
        ...process.env,
        KELD_APP_LINK: endpoint + "#" + "72".repeat(32),
        KELD_NATIVE_WINDOW_FACADE: "1",
      },
      stdout: "pipe",
      stderr: "pipe",
      ipc(message: Message) {
        if (pending) {
          const resolve = pending;
          pending = undefined;
          resolve(message);
        } else messages.push(message);
      },
    });
    stopChild = () => {
      if (proc.exitCode === null && proc.signalCode === null) proc.kill();
    };
    awaitExit = () => withIoDeadline(proc.exited);
    observe?.("spawn", { dir, wrapper: mutantWrapper, server, proc });
    async function message(): Promise<Message> {
      return (
        messages.shift() ??
        withIoDeadline(
          new Promise<Message>((resolve) => {
            pending = resolve;
          }),
        )
      );
    }
    const socket = await withIoDeadline(opened);
    closeHost = () => {
      try {
        socket.end();
      } finally {
        server.stop(true);
      }
    };
    observe?.("connected", { dir, wrapper: mutantWrapper, server, proc });
    const writer = new WriteQueue(socket, drain);
    const hello = await withIoDeadline(reader.readFrame());
    observe?.("hello", { dir, wrapper: mutantWrapper, server, proc });
    expect(hello.header.kind).toBe(FrameKind.Hello);
    await writer.writeFrame(
      FrameKind.Hello,
      0,
      0,
      0,
      new Uint8Array(32).fill(0x72),
    );
    const init = await withIoDeadline(reader.readFrame());
    expect(init.header).toMatchObject({
      kind: FrameKind.Call,
      channel: LIFECYCLE_CHANNEL,
      corr: 1,
      flags: 0,
    });
    observe?.("init", { dir, wrapper: mutantWrapper, server, proc });
    const captured = decodeRuntimeProcessInit(init.payload);
    const saved = init.payload.slice();
    return {
      proc,
      reader,
      writer,
      captured,
      saved,
      message,
      connections: () => connections,
      async ack(value = 3) {
        await writer.writeFrame(
          FrameKind.Reply,
          0,
          LIFECYCLE_CHANNEL,
          1,
          Uint8Array.of(value),
        );
      },
      async subscribe() {
        for (const channel of process.platform === "darwin"
          ? [WINDOW_CHANNEL, COMPAT_CONTROL_CHANNEL]
          : [WINDOW_CHANNEL]) {
          const call = await withIoDeadline(reader.readFrame());
          expect(call.header.kind).toBe(FrameKind.Call);
          expect(call.header.channel).toBe(LIFECYCLE_CHANNEL);
          expect([...call.payload]).toEqual([1, channel]);
          await writer.writeFrame(
            FrameKind.Reply,
            0,
            LIFECYCLE_CHANNEL,
            call.header.corr,
            Uint8Array.of(1),
          );
        }
        await writer.writeFrame(
          FrameKind.Event,
          0,
          LIFECYCLE_CHANNEL,
          0,
          Uint8Array.of(0),
        );
      },
      dispose,
    };
  } catch (error) {
    try {
      await dispose();
    } catch (cleanupError) {
      console.error("Startup cleanup failed", cleanupError);
    }
    throw error;
  }
}

test("one real API preload holds entry through Init ACK then reuses one WorkerLink", async () => {
  const run = await launch(false);
  try {
    await run.ack();
    await run.subscribe();
    const entered = await run.message();
    expect(entered.kind).toBe("entry");
    expect(run.captured.versions).toEqual(entered.before!);
    expect(entered.after!.__keld_late).toBe("changed-after-entry");
    expect(run.captured.versions.__keld_late).toBeUndefined();
    expect(decodeRuntimeProcessInit(run.saved)).toEqual(run.captured);
    expect((await run.message()).kind).toBe("ready");
    expect(run.connections()).toBe(1);
  } finally {
    await run.dispose();
  }
}, 15000);

test("independent main-realm probe proves entry cannot run while ACK is held", async () => {
  const run = await launch(true);
  try {
    run.proc.send({ kind: "probe" });
    expect(await run.message()).toEqual({ kind: "probe", entered: false });
    await run.ack();
    await run.subscribe();
    expect((await run.message()).kind).toBe("entry");
    expect((await run.message()).kind).toBe("ready");
  } finally {
    await run.dispose();
  }
}, 15000);

test("dropping wrapper await is detected by the same main-realm entry probe", async () => {
  const run = await launch(true, true);
  try {
    expect((await run.message()).kind).toBe("entry");
    run.proc.send({ kind: "probe" });
    expect(await run.message()).toEqual({ kind: "probe", entered: true });
    await run.ack();
    await run.subscribe();
    expect((await run.message()).kind).toBe("ready");
  } finally {
    await run.dispose();
  }
}, 15000);

test("wrong Init acknowledgement closes the link before application entry", async () => {
  const run = await launch(true);
  try {
    run.proc.send({ kind: "probe" });
    expect(await run.message()).toEqual({ kind: "probe", entered: false });
    await run.ack(1);
    expect(await withIoDeadline(run.proc.exited)).not.toBe(0);
    const stderr = await new Response(run.proc.stderr).text();
    expect(stderr).toContain("Runtime facts require");
    expect(run.connections()).toBe(1);
  } finally {
    await run.dispose();
  }
}, 15000);

test("packed API captures and ACKs through the supported installed entry", async () => {
  const stage = mkdtempSync(join(tmpdir(), "krp-sdk-"));
  try {
    const producer = join(
      import.meta.dir,
      "../../kipc/scripts/package-artifacts.ts",
    );
    const built = Bun.spawnSync([process.execPath, producer, stage], {
      stdout: "pipe",
      stderr: "pipe",
    });
    expect(
      built.exitCode,
      built.stdout.toString() + built.stderr.toString(),
    ).toBe(0);
    for (const name of ["api", "kipc"]) {
      const target = join(stage, "node_modules/@keld", name);
      mkdirSync(target, { recursive: true });
      const version = JSON.parse(
        readFileSync(
          join(import.meta.dir, `../../${name}/package.json`),
          "utf8",
        ),
      ).version;
      const unpacked = Bun.spawnSync(
        [
          "tar",
          "-xzf",
          `keld-${name}-${version}.tgz`,
          "--strip-components=1",
          "-C",
          `node_modules/@keld/${name}`,
        ],
        { cwd: stage, stdout: "pipe", stderr: "pipe" },
      );
      expect(unpacked.exitCode, unpacked.stderr.toString()).toBe(0);
    }
    const entry = join(stage, "entry.mjs");
    writeFileSync(
      entry,
      readFileSync(
        join(import.meta.dir, "runtime-preload-entry.fixture.mjs"),
        "utf8",
      ).replace('"./app.ts"', '"@keld/api"'),
    );
    const wrapper = join(stage, "node_modules/@keld/api/runtime-preload.js");
    const text = readFileSync(wrapper, "utf8");
    expect(text).toContain('from "@keld/kipc"');
    expect(text).toContain('from "./app.js"');
    // Bun 1.4.4 Windows does not share the app singleton between --preload
    // and main. The signed Host selects this app-root bootstrap as Bun main,
    // keeping the original and the API in one ESM graph. Keep the legacy
    // wrapper-positive path on platforms where both phases share the cache.
    const bootstrap =
      process.platform === "win32"
        ? join(stage, "keld-installed-runtime-entry.mjs")
        : undefined;
    if (bootstrap) {
      const template = readFileSync(
        join(import.meta.dir, "installed-runtime-entry.mjs"),
        "utf8",
      );
      expect(template.split("__KELD_SELECTED_ENTRY__")).toHaveLength(3);
      writeFileSync(
        bootstrap,
        template.replaceAll("__KELD_SELECTED_ENTRY__", "entry.mjs"),
      );
    }
    const run = await launch(false, false, { wrapper, entry, bootstrap });
    try {
      await run.ack();
      await run.subscribe();
      const entered = await run.message();
      expect(entered.kind).toBe("entry");
      expect(run.captured.versions).toEqual(entered.before!);
      expect(run.captured.versions.__keld_late).toBeUndefined();
      expect((await run.message()).kind).toBe("ready");
      expect(run.connections()).toBe(1);
    } finally {
      await run.dispose();
    }
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
}, 15000);

test("startup rejection releases every acquired resource and preserves its error", async () => {
  for (const phase of [
    "directory",
    "listener",
    "spawn",
    "connected",
    "hello",
    "init",
  ]) {
    const original = new Error(`injected ${phase} failure`);
    let resources:
      | {
          dir: string;
          wrapper?: string;
          server?: Bun.SocketListener<undefined>;
          proc?: Bun.Subprocess<"ignore", "pipe", "pipe">;
        }
      | undefined;
    let stopped = 0;
    let caught: unknown;
    try {
      await launch(false, phase === "spawn", undefined, (stage, value) => {
        resources = value;
        if (stage === "listener") {
          const stop = value.server!.stop.bind(value.server);
          value.server!.stop = (...args) => {
            stopped++;
            return stop(...args);
          };
        }
        if (stage === phase) throw original;
      });
    } catch (error) {
      caught = error;
    }
    try {
      expect(caught).toBe(original);
      expect(stopped).toBe(phase === "directory" ? 0 : 1);
      expect(resources).toBeDefined();
      expect(existsSync(resources!.dir)).toBe(false);
      if (resources!.wrapper)
        expect(existsSync(resources!.wrapper!)).toBe(false);
      if (resources!.proc)
        expect(
          resources!.proc!.exitCode !== null ||
            resources!.proc!.signalCode !== null,
        ).toBe(true);
    } finally {
      resources?.server?.stop(true);
      const child = resources?.proc;
      if (child) {
        if (child.exitCode === null && child.signalCode === null) child.kill();
        await withIoDeadline(child.exited);
      }
      if (resources) rmSync(resources.dir, { recursive: true, force: true });
      if (resources?.wrapper) rmSync(resources.wrapper, { force: true });
    }
  }
}, 30000);

test("successful launch transfers one concurrent-safe disposer", async () => {
  let dir = "";
  const run = await launch(false, false, undefined, (_stage, resource) => {
    dir = resource.dir;
  });
  try {
    expect(existsSync(dir)).toBe(true);
    expect(run.proc.exitCode).toBeNull();
    await run.ack();
    await run.subscribe();
    expect((await run.message()).kind).toBe("entry");
    await Promise.all([run.dispose(), run.dispose(), run.dispose()]);
    expect(run.proc.exitCode !== null || run.proc.signalCode !== null).toBe(
      true,
    );
    expect(existsSync(dir)).toBe(false);
  } finally {
    await run.dispose();
  }
}, 15000);

test("startup error identity survives a secondary cleanup error", async () => {
  const original = new Error("original startup failure");
  const cleanup = new Error("secondary stop failure");
  let dir = "";
  let caught: unknown;
  try {
    await launch(false, false, undefined, (stage, value) => {
      dir = value.dir;
      if (stage === "listener") {
        const stop = value.server!.stop.bind(value.server);
        value.server!.stop = (...args) => {
          stop(...args);
          throw cleanup;
        };
        throw original;
      }
    });
  } catch (error) {
    caught = error;
  }
  expect(caught).toBe(original);
  expect(existsSync(dir)).toBe(false);
});
