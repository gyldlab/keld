/**
 * #528 T3 (owner decision recorded on #528): a release build of the transport
 * has no WorkerLink test-hook code path. The release build is this file built
 * on its own (never inlined into an app entry, §4.2) with the build-time
 * constant `KELD_KIPC_RELEASE` defined as `true` and syntax minification, so
 * every `TEST_HOOKS` branch is dead code and removed. GH-1287: these tests use
 * the packer's own `buildReleaseTransport`, so they check the shipped build.
 */
import { describe, expect, test } from "bun:test";
import { existsSync, mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import {
  buildReleaseTransport,
  buildReleaseTransportFromSourceRoot,
  checkedSourceExports,
  TEST_HOOK_NAMES,
} from "../scripts/package-artifacts.ts";

import {
  DrainSignal,
  FrameKind,
  HANDSHAKE_CHANNEL,
  stampTransport,
  withIoDeadline,
  WriteQueue,
} from "./transport.ts";
import {
  LayoutCleanupError,
  type LayoutOutputReader,
  runLayout,
  TOKEN_HEX,
  withLayoutOutput,
} from "../test/bundle-layout.ts";

// Immutable header from receiver-semantics-v0.tsv's hello-valid row.
const HELLO_HEADER_HEX = "4b490200000000000000000020000000";

/** Stage a release transport and observe its exact HELLO, refusal, and natural exit. */
async function runRelease(stamped: boolean, validReceive = true) {
  const expected = Buffer.from(HELLO_HEADER_HEX + TOKEN_HEX, "hex");
  const observed = Buffer.alloc(expected.length);
  const drain = new DrainSignal();
  let bytes = 0;
  let hellos = 0;
  let hostError: Error | undefined;
  let helloReply: Promise<void> | undefined;
  let peerCloses = 0;
  const { promise: closed, resolve: peerClosed } =
    Promise.withResolvers<void>();
  const outcome = await runLayout({
    ready: (stdout) => stdout.includes('"done":true'),
    waitForExit: true,
    socketObserver: {
      data(socket, chunk) {
        if (bytes + chunk.length > observed.length || hellos !== 0) {
          hostError = new Error(
            "release transport sent more than one HELLO envelope",
          );
          socket.end();
          return;
        }
        observed.set(chunk, bytes);
        bytes += chunk.length;
        if (bytes !== observed.length) return;
        if (!observed.equals(expected)) {
          hostError = new Error(
            `release HELLO bytes differ: ${observed.toString("hex")}`,
          );
          socket.end();
          return;
        }
        hellos += 1;
        helloReply = new WriteQueue(socket, drain).writeFrame(
          FrameKind.Hello,
          0,
          HANDSHAKE_CHANNEL,
          0,
          new Uint8Array(Buffer.from(TOKEN_HEX, "hex")),
        );
        void helloReply.catch((error: unknown) => {
          hostError = error instanceof Error ? error : new Error(String(error));
          socket.end();
        });
      },
      drain() {
        drain.fire();
      },
      close() {
        peerCloses += 1;
        peerClosed();
      },
      error(error) {
        hostError = error;
      },
    },
    async beforeCleanup(result) {
      // A refused open has no peer. Connected cases must close naturally
      // before listener.stop(true) could supply the close being observed.
      if (result.connections !== 0) {
        if (helloReply !== undefined) await withIoDeadline(helloReply);
        await withIoDeadline(closed);
      }
    },
    async write(dir) {
      const text = await buildReleaseTransport();
      await Bun.write(
        join(dir, "kipc-transport.js"),
        stamped ? stampTransport(text) : text,
      );
      await Bun.write(
        join(dir, "probe.ts"),
        String.raw`import { appendFileSync } from "node:fs";
import { WorkerLink, isCallError } from "./kipc-transport.js";
appendFileSync(process.env.KELD_TEST_EVALS!, "app-entry\n");
const seam = Symbol.for("keld.kipc.worker-link-test-seam/v1") in globalThis;
try {
  const link = await WorkerLink.open({ link: process.env.KELD_APP_LINK!, receive: ${validReceive ? "{ eventChannels: [3], callReceivers: [] }" : "undefined as never"} });
  const ended = new Promise((resolve) => link.onEnd((error) => resolve(error.code)));
  console.log(JSON.stringify({ seam, opened: true }));
  link.close();
  console.log(JSON.stringify({ done: true, endCode: await ended }));
} catch (error) {
  console.log(JSON.stringify({ done: true, seam, code: isCallError(error) ? error.code : "untyped", message: error instanceof Error ? error.message : String(error) }));
}
`,
      );
      return "probe.ts";
    },
  });
  return {
    ...outcome,
    bytes: Buffer.from(observed.subarray(0, bytes)),
    hellos,
    hostError,
    peerCloses,
  };
}

test("flat source exports use exact mappings, not their input order", () => {
  const expected = { ".": "./src/index.ts", "./a": "./src/a.ts" };
  const check = (exports: unknown) =>
    checkedSourceExports({ name: "fixture", exports }, expected);
  const reordered = { "./a": "./src/a.ts", ".": "./src/index.ts" };
  expect(Object.entries(check(reordered))).toEqual(Object.entries(expected));
  for (const invalid of [
    undefined,
    null,
    [],
    { ".": "./src/index.ts" },
    { ...expected, "./extra": "./src/extra.ts" },
    { ...expected, "./a": "./src/changed.ts" },
    { ...expected, "./a": { default: "./src/a.ts" } },
  ]) {
    expect(() => check(invalid)).toThrow("Unexpected source package exports");
  }
});

test("the retained compiler runner imports the actual release builder", async () => {
  const dir = mkdtempSync(join(tmpdir(), "keld-compiler-import-"));
  try {
    const runner = resolve(
      import.meta.dir,
      "../../../../crates/keld-cli/tools/closed-app-runner.ts",
    );
    // Use the package's frozen compiler dependency, not ambient resolution.
    // The native compiler owner supplies these same three explicit aliases.
    const paths = Object.fromEntries(
      ["ast", "async", "fs"].map((name) => {
        const specifier = `typescript/unstable/${name}`;
        return [
          specifier,
          [Bun.resolveSync(specifier, import.meta.dir).replaceAll("\\", "/")],
        ];
      }),
    );
    const config = join(dir, "tsconfig.json");
    await Bun.write(config, JSON.stringify({ compilerOptions: { paths } }));
    const child = Bun.spawnSync(
      [
        process.execPath,
        "--no-install",
        "--no-env-file",
        "--tsconfig-override",
        config,
        "-e",
        `await import(${JSON.stringify(pathToFileURL(runner).href)}); console.log("runner imported");`,
      ],
      { cwd: dir, stdout: "pipe", stderr: "pipe", timeout: 10_000 },
    );
    expect({
      exit: child.exitCode,
      stdout: child.stdout.toString().trim(),
      stderr: child.stderr.toString(),
    }).toEqual({ exit: 0, stdout: "runner imported", stderr: "" });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}, 15_000);

test("retained KIPC root produces the canonical release bytes", async () => {
  const sourceRoot = resolve(import.meta.dir, "..");
  const cwd = process.cwd();
  expect(await buildReleaseTransportFromSourceRoot(sourceRoot)).toBe(
    await buildReleaseTransport(),
  );
  expect(process.cwd()).toBe(cwd);
});

test("retained KIPC root mismatch refuses instead of building ambient sources", async () => {
  const foreignRoot = mkdtempSync(join(tmpdir(), "keld-foreign-root-"));
  const cwd = process.cwd();
  try {
    await expect(
      buildReleaseTransportFromSourceRoot(foreignRoot),
    ).rejects.toThrow("Retained KIPC source root does not match");
    await expect(buildReleaseTransportFromSourceRoot(".")).rejects.toThrow(
      "Retained KIPC source root does not match",
    );
    await expect(
      buildReleaseTransportFromSourceRoot(join(foreignRoot, "missing")),
    ).rejects.toThrow();
    expect(process.cwd()).toBe(cwd);
  } finally {
    rmSync(foreignRoot, { recursive: true, force: true });
  }
});

describe("a release build of the transport strips the WorkerLink test hooks", () => {
  test("it names no hook, and keeps the link, its Worker entry and the Quit", async () => {
    const text = await buildReleaseTransport();
    expect(TEST_HOOK_NAMES.filter((name) => text.includes(name))).toEqual([]);
    expect(text).toContain("class WorkerLink");
    expect(text).toContain("keld-kipc-worker-link/v1");
    expect(text).toContain("quitAndCloseLink");
  });

  test("overlapping release builds preserve the caller directory and emit the same bytes", async () => {
    const dir = mkdtempSync(join(tmpdir(), "keld-rel-cwd-"));
    try {
      const probe = join(dir, "build.ts");
      const helper = Bun.fileURLToPath(
        new URL("../scripts/package-artifacts.ts", import.meta.url),
      );
      await Bun.write(
        probe,
        `import { buildReleaseTransport } from ${JSON.stringify(helper)};\n` +
          "const before = process.cwd();\n" +
          "const builds = [buildReleaseTransport(), buildReleaseTransport()];\n" +
          "const during = process.cwd();\n" +
          "const [first, second] = await Promise.all(builds);\n" +
          "console.log(JSON.stringify({ before, during, after: process.cwd(), same: first === second }));\n",
      );
      const child = Bun.spawn([process.execPath, probe], {
        cwd: dir,
        stdout: "pipe",
        stderr: "pipe",
      });
      const [stdout, stderr, exit] = await Promise.all([
        new Response(child.stdout).text(),
        new Response(child.stderr).text(),
        child.exited,
      ]);
      expect({ exit, stderr }).toEqual({ exit: 0, stderr: "" });
      const cwd = realpathSync(dir);
      expect(JSON.parse(stdout)).toEqual({
        before: cwd,
        during: cwd,
        after: cwd,
        same: true,
      });
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }, 30_000);

  test("negative control: the same build without the constant keeps every hook", async () => {
    const text = await buildReleaseTransport(false);
    expect(TEST_HOOK_NAMES.filter((name) => !text.includes(name))).toEqual([]);
  });

  test("a stamped release transport completes HELLO without replaying the app", async () => {
    const outcome = await runRelease(true);
    expect(outcome.connections).toBe(1);
    expect(outcome.hellos).toBe(1);
    expect(outcome.bytes.toString("hex")).toBe(HELLO_HEADER_HEX + TOKEN_HEX);
    expect(outcome.hostError).toBeUndefined();
    expect(
      outcome.stdout
        .trim()
        .split("\n")
        .map((line) => JSON.parse(line)),
    ).toEqual([
      { seam: false, opened: true },
      { done: true, endCode: "KELD-IPC-022" },
    ]);
    expect(outcome.evals).toBe(1);
    expect(outcome.peerCloses).toBe(1);
    expect(outcome.exitCode).toBe(0);
    expect(outcome.stderr).toBe("");
    expect(existsSync(outcome.root)).toBe(false);
  }, 30_000);

  const invalidReceiveMessage =
    "KELD-IPC-005: receive must declare eventChannels and callReceivers arrays";
  for (const [name, stamped, validReceive, message] of [
    [
      "an unstamped release with valid receive config is refused before HELLO",
      false,
      true,
      expect.stringContaining("not the stamped canonical transport"),
    ],
    [
      "invalid receive config is distinct from a release stamp refusal",
      true,
      false,
      invalidReceiveMessage,
    ],
    [
      "the release build runs as a staged kipc-transport file: invalid receive takes precedence over missing stamp",
      false,
      false,
      invalidReceiveMessage,
    ],
  ] as const) {
    test(
      name,
      async () => {
        const outcome = await runRelease(stamped, validReceive);
        expect({
          connections: outcome.connections,
          hellos: outcome.hellos,
          bytes: outcome.bytes.length,
        }).toEqual({
          connections: 0,
          hellos: 0,
          bytes: 0,
        });
        expect(JSON.parse(outcome.stdout.trim())).toEqual({
          done: true,
          seam: false,
          code: "KELD-IPC-005",
          message,
        });
        expect(outcome.exitCode).toBe(0);
        expect(existsSync(outcome.root)).toBe(false);
      },
      30_000,
    );
  }

  test("aggregate failure joins stdout terminal work and preserves the original error", async () => {
    type ReadResult = Awaited<ReturnType<LayoutOutputReader["read"]>>;
    const events: string[] = [];
    const { promise: reading, resolve: readEntered } =
      Promise.withResolvers<void>();
    const { promise: terminalRead, resolve: finishRead } =
      Promise.withResolvers<ReadResult>();
    const { promise: cancelling, resolve: cancelEntered } =
      Promise.withResolvers<void>();
    const { promise: cancelBarrier, resolve: finishCancel } =
      Promise.withResolvers<void>();
    const { promise: cancelled, resolve: cancelCompleted } =
      Promise.withResolvers<void>();
    let released = false;
    // Owned fake reader: cancellation completion and terminal read completion
    // are separate barriers. This proves task ownership, not an OS leak.
    const reader: LayoutOutputReader = {
      read() {
        events.push("read");
        readEntered();
        return terminalRead;
      },
      async cancel() {
        events.push("cancel");
        cancelEntered();
        await cancelBarrier;
        events.push("cancelled");
        cancelCompleted();
      },
      releaseLock() {
        released = true;
        events.push("released");
      },
    };
    const original = new Error(
      "intentional aggregate rejection while stdout is pending",
    );
    let returned = false;
    const task = withLayoutOutput(
      reader,
      { ready: () => false, waitForExit: true },
      async () => {
        await reading;
        throw original;
      },
      async () => {
        events.push("stop");
      },
    );
    const finish = (error: unknown) => {
      returned = true;
      events.push("returned");
      return error;
    };
    const result = task.then(() => finish(undefined), finish);
    try {
      await withIoDeadline(cancelling);
      finishCancel();
      await withIoDeadline(cancelled);
      // One scheduled task after cancellation, with the read barrier held:
      // a missing join has returned by now. No elapsed-time predicate.
      await new Promise<void>((resolve) => setImmediate(resolve));
      expect(returned).toBe(false);
      expect(released).toBe(true);
      finishRead({ done: true, value: undefined });
      expect(await withIoDeadline(result)).toBe(original);
      expect(released).toBe(true);
      expect(events).toEqual([
        "read",
        "stop",
        "cancel",
        "cancelled",
        "released",
        "returned",
      ]);
    } finally {
      finishCancel();
      finishRead({ done: true, value: undefined });
      await withIoDeadline(result);
    }
  }, 30_000);

  test("a real stream reports incomplete source cancellation with the original failure", async () => {
    const { promise: reading, resolve: readEntered } =
      Promise.withResolvers<void>();
    const { promise: pullBarrier, resolve: finishPull } =
      Promise.withResolvers<void>();
    const { promise: cancelling, resolve: cancelEntered } =
      Promise.withResolvers<void>();
    const { promise: cancelBarrier, resolve: finishCancel } =
      Promise.withResolvers<void>();
    const stream = new ReadableStream<Uint8Array>({
      pull() {
        readEntered();
        return pullBarrier;
      },
      cancel() {
        cancelEntered();
        return cancelBarrier;
      },
    });
    const reader = stream.getReader();
    const original = new Error(
      "intentional aggregate failure with pending source cancellation",
    );
    let cleanup: LayoutCleanupError | undefined;
    const task = withLayoutOutput(
      reader,
      { ready: () => false, waitForExit: true },
      async () => {
        await reading;
        throw original;
      },
      async () => {},
    );
    const result = task.then(
      () => undefined,
      (error: unknown) => error,
    );
    try {
      await withIoDeadline(cancelling);
      const error = await result;
      expect(error).toBeInstanceOf(LayoutCleanupError);
      if (!(error instanceof LayoutCleanupError))
        throw new Error("missing incomplete-cleanup report");
      cleanup = error;
      expect(error.cause).toBe(original);
      expect(error.errors[0]).toBe(original);
      expect(
        error.errors.some(
          (fault: unknown) =>
            fault instanceof Error && fault.message.startsWith("KELD-IPC-006"),
        ),
      ).toBe(true);
      expect(error.cleanup.incomplete).toBe(true);
      expect(error.cleanup.reader).toBe(reader);
      expect(error.cleanup.readerReleased).toBe(true);
      expect(error.cleanup.stopChild.state).toBe("fulfilled");
      expect(error.cleanup.output.state).toBe("fulfilled");
      expect(error.cleanup.cancellation.state).toBe("pending");
      expect(stream.locked).toBe(false);
    } finally {
      finishPull();
      finishCancel();
      if (cleanup !== undefined)
        await withIoDeadline(cleanup.cleanup.cancellation.promise);
      await withIoDeadline(result);
    }
  }, 30_000);
});

describe("Node cold import and accessor admission (#1289)", () => {
  test("the emitted release module imports in Node and refuses setup before reading options", async () => {
    const dir = mkdtempSync(join(tmpdir(), "keld-node-cold-"));
    try {
      const staged = join(dir, "transport.mjs");
      await Bun.write(staged, await buildReleaseTransport());
      const clean = Bun.spawn(
        [
          "node",
          "-e",
          `import(${JSON.stringify(Bun.pathToFileURL(staged).href)}).then(m => { const c = require(${JSON.stringify(staged)}); if (m.WorkerLink !== c.WorkerLink) process.exitCode = 1; }).catch(e => { console.error(e); process.exitCode = 1; })`,
        ],
        { stdout: "pipe", stderr: "pipe" },
      );
      const [cleanStderr, cleanExit] = await Promise.all([
        new Response(clean.stderr).text(),
        clean.exited,
      ]);
      expect({ cleanExit, cleanStderr }).toEqual({
        cleanExit: 0,
        cleanStderr: "",
      });
      const probe = join(dir, "probe.cjs");
      await Bun.write(
        probe,
        `
        (async () => {
          let setups = 0;
          const threads = require('node:worker_threads');
          for (const name of ['MessageChannel', 'Worker']) {
            threads[name] = new Proxy(threads[name], { construct(target, args, newTarget) { setups++; return Reflect.construct(target, args, newTarget); } });
          }
          require('node:module').syncBuiltinESMExports();
          globalThis.SharedArrayBuffer = new Proxy(SharedArrayBuffer, { construct(target, args, newTarget) { setups++; return Reflect.construct(target, args, newTarget); } });
          const esm = await import(${JSON.stringify(Bun.pathToFileURL(staged).href)});
          const cjs = require(${JSON.stringify(staged)});
          let hits = 0;
          const options = { get link() { hits++; throw Error('options read'); } };
          Object.defineProperty(require('node:worker_threads').MessageChannel.prototype, 'port1', { configurable: true, get() { hits++; } });
          Object.defineProperty(require('node:worker_threads').MessageChannel.prototype, 'port2', { configurable: true, get() { hits++; } });
          const error = await esm.WorkerLink.open(options).then(() => null, e => e);
          console.log(JSON.stringify({ same: esm.WorkerLink === cjs.WorkerLink, code: error?.code, message: error?.message, hits, setups }));
        })().catch(e => { console.error(e); process.exitCode = 1; });
      `,
      );
      const proc = Bun.spawn(["node", probe], {
        stdout: "pipe",
        stderr: "pipe",
      });
      const [stdout, stderr, exit] = await Promise.all([
        new Response(proc.stdout).text(),
        new Response(proc.stderr).text(),
        proc.exited,
      ]);
      expect({ exit, stderr }).toEqual({ exit: 0, stderr: "" });
      const result = JSON.parse(stdout);
      expect(result.same).toBe(true);
      expect(result.code).toBe("KELD-IPC-005");
      expect(result.message).toContain("Bun");
      expect(result.hits).toBe(0);
      expect(result.setups).toBe(0);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  for (const port of ["port1", "port2"]) {
    for (const shape of ["missing", "noncallable"]) {
      test(`${port} ${shape} at capture refuses before options or construction`, async () => {
        const dir = mkdtempSync(join(tmpdir(), "keld-capture-"));
        try {
          const staged = join(dir, "transport.mjs");
          await Bun.write(staged, await buildReleaseTransport());
          const probe = join(dir, "probe.ts");
          await Bun.write(
            probe,
            `
            import { MessageChannel } from 'node:worker_threads';
            const descriptor = Object.getOwnPropertyDescriptor;
            Object.getOwnPropertyDescriptor = (object, key) => object === MessageChannel.prototype && key === ${JSON.stringify(port)}
              ? (${JSON.stringify(shape)} === 'missing' ? undefined : { get: 1 }) : descriptor(object, key);
            const module = await import(${JSON.stringify(Bun.pathToFileURL(staged).href)});
            let hits = 0;
            const options = { get link() { hits++; throw Error('options read'); } };
            const error = await module.WorkerLink.open(options).then(() => null, e => e);
            console.log(JSON.stringify({ code: error?.code, message: error?.message, hits }));
          `,
          );
          const proc = Bun.spawn(["bun", probe], {
            stdout: "pipe",
            stderr: "pipe",
          });
          const [stdout, stderr, exit] = await Promise.all([
            new Response(proc.stdout).text(),
            new Response(proc.stderr).text(),
            proc.exited,
          ]);
          expect({ exit, stderr }).toEqual({ exit: 0, stderr: "" });
          const result = JSON.parse(stdout);
          expect(result.code).toBe("KELD-IPC-005");
          expect(result.message).toContain("Bun");
          expect(result.hits).toBe(0);
        } finally {
          rmSync(dir, { recursive: true, force: true });
        }
      });
    }
  }
});
