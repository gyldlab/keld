/** GH540/GH1184: actual WorkerLink and genuine facade; no native-authority claim. */
import assert from "node:assert/strict";
import { test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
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
  withIoDeadline,
  encodeCallError,
  encodeHeader,
} from "@keld/kipc";
import {
  decodeCompatControlRequest,
  encodeCompatControlEvent,
  encodeCompatControlResponse,
} from "@keld/kipc/compat-control";
import {
  encodeEndpointArguments,
  decodeEndpointArguments,
} from "@keld/kipc/endpoint-value-codec";
import { decodeRuntimeProcessInit } from "@keld/kipc/runtime-process-facts";
import {
  decodeWindowRequest,
  encodeWindowCarrierEvent,
  encodeWindowResponse,
} from "@keld/api/internal/window-codec";
import { freshWin32AppLinkPipe } from "../../kipc/test/app-link-host.ts";

type Message = {
  kind: string;
  entered?: boolean;
  ready?: boolean;
  consumed?: number;
  closed?: number;
  contentsDestroyed?: number;
  code?: string;
};
const facts = {
  schema: 8,
  kind: "development",
  name: "Selected fixture",
  root: "\\\\?\\D:\\retained-stage",
  paths: {},
  originalResourcePolicy: {
    contract: "gh473-original-editor-offline/v1",
    graphSha256:
      "sha256:abababababababababababababababababababababababababababababababab",
    policySha256:
      "sha256:cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd",
    windowKey: "editor",
    selector: "original-editor-offline",
  },
};

const rendererMessage = encodeCompatControlEvent({
  variant: "RendererMessage",
  webview: 5,
  navigation: 1,
  message: 1,
  url: "file:///same",
  origin: "null",
  topic: "roundtrip",
  payload: encodeEndpointArguments([{ request: 17 }]),
});
// Opt-in, knowingly RED until the independent reentrant transport owner
// reviews the controlled authenticated peer result. Never silently weaken the
// regular compatibility suite or claim a native HWND was exercised.
const gh531Reentrant = process.env.KELD_TEST_GH531_REENTRANT === "1";
for (const mode of [
  "accept",
  "refuse",
  "delivery",
  ...(gh531Reentrant
    ? (["reentrant-destroy", "reentrant-destroy-coalesced"] as const)
    : []),
  "live",
  "receipt-timeout",
  "receipt-worker-first",
  "receipt-malformed-first",
  "receipt-host-022-first",
  "release-timeout",
  "release-mismatch",
  "release-error",
  "receipt-malformed",
  "receipt-mismatch",
  "receipt-refused",
  "receipt-error",
  "listener-throw",
  "topic-live",
  "topic-retired",
] as const)
  test(`original SDK complete dispatcher and subscriptions: ${mode}`, async () => {
    const terminalRace =
      mode === "receipt-worker-first" ||
      mode === "receipt-malformed-first" ||
      mode === "receipt-host-022-first";
    const terminalCode =
      mode === "receipt-malformed-first" ? "KELD-IPC-003" : "KELD-IPC-005";
    const dir = mkdtempSync(join(tmpdir(), "keld-original-compat-"));
    const endpoint =
      process.platform === "win32" ? freshWin32AppLinkPipe() : join(dir, "s");
    const reader = new FrameReader();
    const drain = new DrainSignal();
    const opened = Promise.withResolvers<Bun.Socket<undefined>>();
    let connections = 0;
    const server = Bun.listen<undefined>({
      unix: endpoint,
      socket: {
        binaryType: "uint8array",
        open(socket) {
          connections += 1;
          opened.resolve(socket);
        },
        data(_socket, bytes) {
          reader.push(bytes);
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
    const queued: Message[] = [];
    let receive: ((message: Message) => void) | undefined;
    const role = Bun.spawn(
      [
        process.execPath,
        "--no-install",
        "--no-env-file",
        "--define=__KELD_WINDOWS_HOST__:true",
        "--define=__KELD_RUNTIME_PROCESS_FACTS__:true",
        `--define=__KELD_HOST_LAUNCH_FACTS__:${JSON.stringify(facts)}`,
        join(import.meta.dir, "original-compat-link.test-role.ts"),
        mode,
        String(16 + rendererMessage.byteLength),
      ],
      {
        env: {
          ...process.env,
          KELD_NATIVE_WINDOW_FACADE: "1",
          KELD_KIPC_TEST_HOOKS: "1",
          KELD_APP_LINK: endpoint + "#" + "74".repeat(32),
        },
        stdin: "ignore",
        stdout: "pipe",
        stderr: "pipe",
        ipc(message: Message) {
          if (receive) {
            const done = receive;
            receive = undefined;
            done(message);
          } else queued.push(message);
        },
      },
    );
    const stdout = new Response(role.stdout).text(),
      stderr = new Response(role.stderr).text();
    const message = () =>
      queued.length
        ? Promise.resolve(queued.shift()!)
        : withIoDeadline(
            Promise.race([
              new Promise<Message>((resolve) => {
                receive = resolve;
              }),
              exit,
            ]),
            10_000,
          );
    const exit = role.exited.then(async (code) => {
      throw new Error(`role exited ${code}: ${await stderr}; ${await stdout}`);
    });
    void exit.catch(() => {});
    const next = () => withIoDeadline(Promise.race([reader.readFrame(), exit]));
    try {
      const socket = await withIoDeadline(Promise.race([opened.promise, exit]));
      const writer = new WriteQueue(socket, drain);
      const hello = await next();
      assert.equal(hello.header.kind, FrameKind.Hello);
      await writer.writeFrame(FrameKind.Hello, 0, 0, 0, hello.payload);
      const init = await next();
      assert.equal(init.header.channel, LIFECYCLE_CHANNEL);
      assert.equal(init.header.corr, 1);
      assert.equal(
        typeof decodeRuntimeProcessInit(init.payload).versions.bun,
        "string",
      );
      role.send({ kind: "probe" });
      assert.deepEqual(await message(), {
        kind: "probe",
        entered: false,
        ready: false,
        consumed: 0,
      });
      await writer.writeFrame(
        FrameKind.Reply,
        0,
        LIFECYCLE_CHANNEL,
        init.header.corr,
        Uint8Array.of(3),
      );
      const windowSubscribe = await next();
      assert.deepEqual([...windowSubscribe.payload], [1, WINDOW_CHANNEL]);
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
        windowSubscribe.header.corr,
        Uint8Array.of(1),
      );
      const waitingMessage = message();
      const following = await Promise.race([
        next().then((frame) => ({ kind: "frame" as const, frame })),
        waitingMessage.then((value) => ({ kind: "message" as const, value })),
      ]);
      assert.equal(
        following.kind,
        "frame",
        `entry must wait for channel7: ${JSON.stringify(following)}`,
      );
      if (following.kind !== "frame")
        throw new Error("missing compat subscription");
      const compat = following.frame;
      assert.equal(compat.header.channel, LIFECYCLE_CHANNEL);
      assert.deepEqual([...compat.payload], [1, COMPAT_CONTROL_CHANNEL]);
      assert.notEqual(compat.header.corr, windowSubscribe.header.corr);
      // The pending message read from the race is still waiting for this probe.
      role.send({ kind: "probe" });
      const probe = await waitingMessage;
      assert.deepEqual(probe, {
        kind: "probe",
        entered: false,
        ready: false,
        consumed: 0,
      });
      await writer.writeFrame(
        FrameKind.Reply,
        0,
        LIFECYCLE_CHANNEL,
        compat.header.corr,
        mode === "refuse" ? Uint8Array.of(2, 0) : Uint8Array.of(1),
      );
      if (mode === "refuse") {
        assert.deepEqual(await message(), {
          kind: "failed",
          code: "KELD-CORE-045",
          entered: false,
          ready: false,
        });
        assert.equal(await withIoDeadline(role.exited), 0);
      } else {
        assert.equal((await message()).kind, "entry");
        if (mode === "accept") assert.equal((await message()).kind, "ready");
        else {
          const create = await next();
          assert.equal(create.header.channel, WINDOW_CHANNEL);
          assert.deepEqual(decodeWindowRequest(create.payload), {
            variant: "CreateWithPreload",
            width: 800,
            height: 600,
            x: null,
            y: null,
            preload_absolute: "D:/retained-stage/fixture-preload.js",
            additional_arguments: [],
          });
          const window = { id: 7, incarnation: 300n };
          const state = {
            bounds: { x: 0, y: 0, width: 640, height: 480 },
            focused: true,
            maximized: false,
            full_screen: false,
          };
          for (const event of [
            { variant: "Created" as const, window, state, pending_close: null },
            {
              variant: "OriginalRendererViewBound" as const,
              window,
              webview: 5,
            },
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
              encodeWindowCarrierEvent(event),
            );
          await writer.writeFrame(
            FrameKind.Event,
            0,
            COMPAT_CONTROL_CHANNEL,
            0,
            rendererMessage,
          );
          if (mode === "topic-retired")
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
            WINDOW_CHANNEL,
            create.header.corr,
            encodeWindowResponse({ variant: "Created", window }),
          );
          if (mode.startsWith("receipt-")) {
            const first = await next();
            assert.equal(first.header.channel, COMPAT_CONTROL_CHANNEL);
            const firstRequest = decodeCompatControlRequest(first.payload);
            assert.equal(firstRequest.variant, "DeliverToCurrentMain");
            if (firstRequest.variant !== "DeliverToCurrentMain")
              throw new Error("missing first delivery");
            assert.equal(firstRequest.topic, "push");
            const released = await next();
            assert.deepEqual(decodeCompatControlRequest(released.payload), {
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
              released.header.corr,
              encodeCompatControlResponse({ variant: "Released" }),
            );
            if (mode !== "receipt-timeout" && !terminalRace) {
              const denial = {
                code: "KELD-GUARD003",
                message: "Fixture topic is denied.",
              };
              await writer.writeFrame(
                mode === "receipt-error" ? FrameKind.Err : FrameKind.Reply,
                0,
                COMPAT_CONTROL_CHANNEL,
                first.header.corr,
                mode === "receipt-malformed"
                  ? Uint8Array.of(255)
                  : mode === "receipt-mismatch"
                    ? encodeCompatControlResponse({ variant: "Released" })
                    : mode === "receipt-error"
                      ? encodeCallError(denial.code, denial.message)
                      : encodeCompatControlResponse({
                          variant: "Deliver",
                          disposition: { variant: "Refused", error: denial },
                        }),
              );
            }
            if (terminalRace) {
              const frame = (
                kind: number,
                channel: number,
                corr: number,
                payload: Uint8Array,
              ): Uint8Array => {
                const header = encodeHeader(
                  kind,
                  0,
                  channel,
                  corr,
                  payload.length,
                );
                const bytes = new Uint8Array(header.length + payload.length);
                bytes.set(header);
                bytes.set(payload, header.length);
                return bytes;
              };
              const forbidden = frame(
                FrameKind.Event,
                65535,
                0,
                Uint8Array.of(0),
              );
              const receipt = frame(
                mode === "receipt-host-022-first"
                  ? FrameKind.Err
                  : FrameKind.Reply,
                COMPAT_CONTROL_CHANNEL,
                first.header.corr,
                mode === "receipt-host-022-first"
                  ? encodeCallError(
                      "KELD-IPC-022",
                      "Host receipt before later terminal",
                    )
                  : Uint8Array.of(255),
              );
              // Both terminal orders are explicit on the wire, while main
              // dispatch is held. A valid earlier ERR022 is not a local close.
              const ordered =
                mode === "receipt-worker-first"
                  ? [forbidden, receipt]
                  : [receipt, forbidden];
              const bytes = new Uint8Array(
                ordered[0].length + ordered[1].length,
              );
              bytes.set(ordered[0]);
              bytes.set(ordered[1], ordered[0].length);
              assert.equal(socket.write(bytes), bytes.length);
              role.send({ kind: "resume-terminal" });
            }
            assert.deepEqual(await message(), {
              kind: "diagnostic",
              code:
                mode === "receipt-timeout"
                  ? "KELD-IPC-006"
                  : mode === "receipt-host-022-first"
                    ? "KELD-IPC-022"
                    : terminalRace
                      ? terminalCode
                      : mode === "receipt-malformed" ||
                          mode === "receipt-mismatch"
                        ? "KELD-IPC-003"
                        : "KELD-GUARD003",
            });
            if (mode === "receipt-refused" || mode === "receipt-error") {
              const second = await next();
              const request = decodeCompatControlRequest(second.payload);
              assert.equal(request.variant, "DeliverToCurrentMain");
              if (request.variant !== "DeliverToCurrentMain")
                throw new Error("missing healthy follow-up");
              assert.equal(request.topic, "after-receipt");
              await writer.writeFrame(
                FrameKind.Reply,
                0,
                COMPAT_CONTROL_CHANNEL,
                second.header.corr,
                encodeCompatControlResponse({
                  variant: "Deliver",
                  disposition: { variant: "Consumed" },
                }),
              );
              role.send({ kind: "quit-request" });
              const quitting = await next();
              assert.equal(quitting.header.channel, LIFECYCLE_CHANNEL);
              assert.deepEqual([...quitting.payload], [0]);
              await writer.writeFrame(
                FrameKind.Reply,
                0,
                LIFECYCLE_CHANNEL,
                quitting.header.corr,
                Uint8Array.of(0),
              );
              assert.equal((await message()).kind, "quit");
            } else {
              const ended = await withIoDeadline(
                reader.readFrame().then(
                  (frame) => ({ kind: "frame" as const, frame }),
                  (error) => ({ kind: "closed" as const, error }),
                ),
              );
              assert.equal(
                ended.kind,
                "closed",
                "failed receipt must retire without admitting a second CALL",
              );
              assert.equal((await message()).kind, "diagnostic");
              if (terminalRace)
                assert.deepEqual(await message(), {
                  kind: "canonical-terminal",
                  code: terminalCode,
                });
              role.send({ kind: "stop" });
              assert.equal(await withIoDeadline(role.exited), 0);
            }
            assert.equal(connections, 1);
            return;
          }
          if (mode === "delivery" || mode.startsWith("reentrant-destroy")) {
            if (mode.startsWith("reentrant-destroy")) {
              console.error("GH531_HOST_AWAIT_CALLBACK_ENTERED");
              assert.deepEqual(await message(), {
                kind: "reentrant-destroy-entered",
              });
              console.error("GH531_HOST_CALLBACK_ENTERED");
            }
            const destroy = await next();
            if (mode.startsWith("reentrant-destroy"))
              console.error("GH531_HOST_RECEIVED_DESTROY", destroy.header.corr);
            assert.equal(destroy.header.channel, WINDOW_CHANNEL);
            assert.ok(destroy.header.corr !== 0);
            assert.deepEqual(decodeWindowRequest(destroy.payload), {
              variant: "Destroy",
              window,
            });
            // This controlled peer sends the protocol's genuine encoded
            // Destroyed EVENT and correlated REPLY while the callback retains
            // DATA. It does not prove a native HWND was physically released.
            // Only the WorkerLink itself may issue genuine ReleaseConsumed.
            const eventPayload = encodeWindowCarrierEvent({
              variant: "Destroyed",
              window,
            });
            const replyPayload = encodeWindowResponse({
              variant: "Destroyed",
            });
            if (mode === "reentrant-destroy-coalesced") {
              // Same authenticated peer, ONE real socket write. Falsifies a
              // claim that two separate await/writeFrame turns caused RED.
              const eventHeader = encodeHeader(
                FrameKind.Event,
                0,
                WINDOW_CHANNEL,
                0,
                eventPayload.length,
              );
              const replyHeader = encodeHeader(
                FrameKind.Reply,
                0,
                WINDOW_CHANNEL,
                destroy.header.corr,
                replyPayload.length,
              );
              const joined = new Uint8Array(
                eventHeader.length +
                  eventPayload.length +
                  replyHeader.length +
                  replyPayload.length,
              );
              let cursor = 0;
              for (const part of [
                eventHeader,
                eventPayload,
                replyHeader,
                replyPayload,
              ]) {
                joined.set(part, cursor);
                cursor += part.length;
              }
              assert.equal(socket.write(joined), joined.length);
              console.error(
                "GH531_HOST_WROTE_DESTROYED_AND_REPLY coalesced=true",
              );
            } else {
              await writer.writeFrame(
                FrameKind.Event,
                0,
                WINDOW_CHANNEL,
                0,
                eventPayload,
              );
              await writer.writeFrame(
                FrameKind.Reply,
                0,
                WINDOW_CHANNEL,
                destroy.header.corr,
                replyPayload,
              );
              if (mode.startsWith("reentrant-destroy"))
                console.error(
                  "GH531_HOST_WROTE_DESTROYED_AND_REPLY coalesced=false",
                );
            }
          } else if (mode === "live") {
            const sent = await next();
            assert.equal(sent.header.channel, COMPAT_CONTROL_CHANNEL);
            const sending = decodeCompatControlRequest(sent.payload);
            assert.equal(sending.variant, "DeliverToCurrentMain");
            if (sending.variant !== "DeliverToCurrentMain")
              throw new Error("wrong main-frame send operation");
            assert.equal(sending.webview, 5);
            assert.equal(sending.topic, "push");
            assert.deepEqual(decodeEndpointArguments(sending.payload), [
              { from: "main" },
            ]);
            await writer.writeFrame(
              FrameKind.Reply,
              0,
              COMPAT_CONTROL_CHANNEL,
              sent.header.corr,
              encodeCompatControlResponse({
                variant: "Deliver",
                disposition: { variant: "Consumed" },
              }),
            );
            const reply = await next();
            assert.equal(reply.header.channel, COMPAT_CONTROL_CHANNEL);
            const request = decodeCompatControlRequest(reply.payload);
            assert.equal(request.variant, "DeliverToOriginalDocument");
            if (request.variant !== "DeliverToOriginalDocument")
              throw new Error("wrong target operation");
            assert.equal(request.webview, 5);
            assert.equal(request.navigation, 1);
            assert.equal(request.topic, "reply");
            assert.deepEqual(decodeEndpointArguments(request.payload), ["old"]);
            await writer.writeFrame(
              FrameKind.Reply,
              0,
              COMPAT_CONTROL_CHANNEL,
              reply.header.corr,
              encodeCompatControlResponse({
                variant: "Deliver",
                disposition: { variant: "Consumed" },
              }),
            );
          }
          const release = await next();
          assert.equal(release.header.channel, COMPAT_CONTROL_CHANNEL);
          assert.deepEqual(decodeCompatControlRequest(release.payload), {
            variant: "ReleaseConsumed",
            webview: 5,
            navigation: 1,
            message: 1,
            disposition: { variant: "Consumed" },
          });
          if (mode.startsWith("release-")) {
            assert.equal((await message()).kind, "consumed");
            if (mode !== "release-timeout")
              await writer.writeFrame(
                mode === "release-error" ? FrameKind.Err : FrameKind.Reply,
                0,
                COMPAT_CONTROL_CHANNEL,
                release.header.corr,
                mode === "release-error"
                  ? encodeCallError("KELD-IPC-003", "Fixture release refusal.")
                  : encodeCompatControlResponse({
                      variant: "Deliver",
                      disposition: { variant: "Consumed" },
                    }),
              );
            assert.deepEqual(await message(), {
              kind: "quit-failed",
              code:
                mode === "release-timeout" ? "KELD-IPC-006" : "KELD-IPC-003",
            });
            assert.equal(await withIoDeadline(role.exited), 0);
            const unexpected = await withIoDeadline(
              reader.readFrame().then(
                (frame) => frame,
                () => undefined,
              ),
            );
            assert.equal(
              unexpected,
              undefined,
              "unconfirmed custody must never write Quit",
            );
            assert.equal(connections, 1);
            return;
          }
          if (mode === "listener-throw") {
            assert.equal((await message()).kind, "physical-release");
            assert.deepEqual(await message(), {
              kind: "listener-thrown",
              consumed: 1,
            });
          } else assert.equal((await message()).kind, "consumed");
          role.send({ kind: "probe" });
          assert.deepEqual(await message(), {
            kind: "probe",
            entered: true,
            ready: true,
            consumed: 1,
          });
          await writer.writeFrame(
            FrameKind.Reply,
            0,
            COMPAT_CONTROL_CHANNEL,
            release.header.corr,
            encodeCompatControlResponse({ variant: "Released" }),
          );
          if (mode.startsWith("reentrant-destroy")) {
            role.send({ kind: "probe-native-reentrant-destroy" });
            assert.deepEqual(await message(), {
              kind: "native-destroy-tombstones",
              closed: 1,
              contentsDestroyed: 1,
            });
          }
          if (mode === "listener-throw" || mode.startsWith("reentrant-destroy"))
            role.send({ kind: "quit-request" });
          const quit = await next();
          assert.equal(quit.header.channel, LIFECYCLE_CHANNEL);
          assert.deepEqual([...quit.payload], [0]);
          await writer.writeFrame(
            FrameKind.Reply,
            0,
            LIFECYCLE_CHANNEL,
            quit.header.corr,
            Uint8Array.of(0),
          );
          assert.equal((await message()).kind, "quit");
        }
      }
      assert.equal(connections, 1);
    } finally {
      role.kill();
      await role.exited;
      server.stop(true);
      rmSync(dir, { recursive: true, force: true });
    }
  }, 20_000);
