// Controlled authenticated role: existing WorkerLink and owning scaffold codec.
import { createConnection } from "node:net";
import { createInterface } from "node:readline";
import {
  WorkerLink,
  ECHO_CHANNEL,
  LIFECYCLE_CHANNEL,
  DIALOG_CHANNEL,
  WINDOW_CHANNEL,
  COMPAT_CONTROL_CHANNEL,
  runtimeProcessFactsSelected,
} from "../../../../../../packages/@keld/kipc/src/transport.ts";
import {
  decodeRuntimeInitialized,
  encodeRuntimeProcessInit,
  snapshotRuntimeProcessFacts,
} from "../../../../../../packages/@keld/kipc/src/runtime-process.generated.ts";
import { encodeDialogRequest } from "../../../../../../packages/@keld/api/src/dialog.generated.ts";
import { echoChannel } from "../../../../../../packages/@keld/api/src/channels.ts";
import { resolveEchoCall } from "../../../../../../packages/@keld/api/src/echo-call.ts";
import {
  encodeEchoRequest,
  decodeEchoResponse,
} from "../../../../../keld-cli/templates/hello/src/kipc.ts";

import {
  encodeWindowRequest,
  decodeWindowResponse,
  type WindowRequest,
} from "../../../../../../packages/@keld/api/src/window-codec.ts";

import {
  encodeCompatControlRequest,
  decodeCompatControlResponse,
} from "../../../../../../packages/@keld/kipc/src/compat-control.generated.ts";
import { encodeEndpointArguments } from "../../../../../../packages/@keld/kipc/src/endpoint-value-codec.ts";

declare const __KELD_CORE_ROUTE_ACCEPTANCE__: boolean;
declare const __KELD_CORE_ROUNDTRIP_ACCEPTANCE__: boolean;
declare const __KELD_CORE_NUMERIC_ACCEPTANCE__: boolean;
declare const __KELD_CORE_NUMERIC_ERROR_ACCEPTANCE__: boolean;
declare const __KELD_CORE_NUMERIC_HELD_ACCEPTANCE__: boolean;
const roundtripAcceptance =
  typeof __KELD_CORE_ROUNDTRIP_ACCEPTANCE__ !== "undefined" &&
  __KELD_CORE_ROUNDTRIP_ACCEPTANCE__;
const routeAcceptance =
  typeof __KELD_CORE_ROUTE_ACCEPTANCE__ !== "undefined" &&
  __KELD_CORE_ROUTE_ACCEPTANCE__;
const numericAcceptance =
  typeof __KELD_CORE_NUMERIC_ACCEPTANCE__ !== "undefined" &&
  __KELD_CORE_NUMERIC_ACCEPTANCE__;
const numericErrorAcceptance =
  typeof __KELD_CORE_NUMERIC_ERROR_ACCEPTANCE__ !== "undefined" &&
  __KELD_CORE_NUMERIC_ERROR_ACCEPTANCE__;
const numericHeldAcceptance =
  typeof __KELD_CORE_NUMERIC_HELD_ACCEPTANCE__ !== "undefined" &&
  __KELD_CORE_NUMERIC_HELD_ACCEPTANCE__;

// The request acceptance exercises the production Electron adapter and its
// own canonical LifecycleLink. Keep the older manual probe roles independent.
declare const __KELD_CORE_REQUEST_ROUNDTRIP_ACCEPTANCE__: boolean;
const requestRoundtripAcceptance =
  typeof __KELD_CORE_REQUEST_ROUNDTRIP_ACCEPTANCE__ !== "undefined" &&
  __KELD_CORE_REQUEST_ROUNDTRIP_ACCEPTANCE__;
if (requestRoundtripAcceptance) {
  await import("./core_original_request_role.ts");
} else {
  const control = createConnection({
    host: "127.0.0.1",
    port: Number(process.argv[2]),
  });
  await new Promise<void>((resolve, reject) => {
    control.once("connect", resolve);
    control.once("error", reject);
  });
  const lines = createInterface({ input: control });
  const link = await WorkerLink.open({
    link: process.env.KELD_APP_LINK!,
    receive: {
      eventChannels: routeAcceptance
        ? [LIFECYCLE_CHANNEL, WINDOW_CHANNEL, COMPAT_CONTROL_CHANNEL]
        : [LIFECYCLE_CHANNEL],
      callReceivers: numericAcceptance ? [{ policy: "echoReceiver" }] : [],
    },
  });
  let numericEchoCalls = 0;
  let releaseNumericEcho: (() => void) | undefined;
  let markNumericHeld: (() => void) | undefined;
  const numericHeldReady = new Promise<void>((resolve) => {
    markNumericHeld = resolve;
  });
  if (numericAcceptance) {
    link.setCallHandler(ECHO_CHANNEL, (payload) =>
      resolveEchoCall(ECHO_CHANNEL, payload, async (channel, raw) => {
        if (channel !== ECHO_CHANNEL) throw new Error("foreign numeric Echo");
        const request = echoChannel.decodeRequest(raw);
        if (request.message !== "native-echo" || request.count !== 17)
          throw new Error(
            "numeric Echo payload changed before the Bun handler",
          );
        numericEchoCalls += 1;
        if (numericHeldAcceptance) {
          await new Promise<void>((resolve) => {
            releaseNumericEcho = resolve;
            markNumericHeld?.();
          });
        }
        if (numericErrorAcceptance)
          throw new Error("test-selected real Echo handler failure");
        return echoChannel.encodeResponse({
          message: "native-echo-ok",
          count: 18,
        });
      }),
    );
  }
  if (runtimeProcessFactsSelected) {
    decodeRuntimeInitialized(
      await link.call(
        LIFECYCLE_CHANNEL,
        encodeRuntimeProcessInit(snapshotRuntimeProcessFacts(process.versions)),
        5000,
      ),
    );
  }
  const roundtrip = roundtripAcceptance
    ? (await import("./core_original_roundtrip_main.ts")).attachRoundtrip(link)
    : undefined;
  control.write("BOUND\n");
  for await (const command of lines) {
    if (command === "CRASH") process.exit(17);
    if (
      routeAcceptance &&
      (command === "SUBSCRIBE_WINDOW" || command === "SUBSCRIBE_COMPAT")
    ) {
      const channel =
        command === "SUBSCRIBE_WINDOW"
          ? WINDOW_CHANNEL
          : COMPAT_CONTROL_CHANNEL;
      const reply = await link.call(
        LIFECYCLE_CHANNEL,
        Uint8Array.of(1, channel),
        5000,
      );
      if (reply.length !== 1 || reply[0] !== 1)
        throw new Error("unexpected unit Subscribed receipt");
      control.write(`${command}-OK\n`);
    } else if (routeAcceptance && command.startsWith("ROUTE_WINDOW ")) {
      const value = JSON.parse(command.slice("ROUTE_WINDOW ".length));
      if (value.window)
        value.window.incarnation = BigInt(value.window.incarnation);
      if (value.variant === "LoadUrl") roundtrip?.expectUrl(value.uri);
      const reply = decodeWindowResponse(
        await link.call(
          WINDOW_CHANNEL,
          encodeWindowRequest(value as WindowRequest),
          35000,
        ),
      );
      if (reply.variant === "Created") roundtrip?.expectWindow(reply.window);
      control.write(
        `ROUTE_WINDOW ${JSON.stringify(reply, (_key, item) =>
          typeof item === "bigint" ? item.toString() : item,
        )}\n`,
      );
    } else if (routeAcceptance && command.startsWith("ROUTE_DELIVER ")) {
      const value = JSON.parse(command.slice("ROUTE_DELIVER ".length));
      const reply = decodeCompatControlResponse(
        await link.call(
          COMPAT_CONTROL_CHANNEL,
          encodeCompatControlRequest({
            variant: "DeliverToOriginalDocument",
            webview: value.webview,
            navigation: value.navigation,
            topic: "nativeProbe",
            payload: encodeEndpointArguments(["actual-native-event"]),
          }),
          35000,
        ),
      );
      control.write("ROUTE_DELIVER " + JSON.stringify(reply) + "\n");
    } else if (roundtrip && command === "ROUTE_ROUNDTRIP_REPORT") {
      control.write(
        "ROUTE_ROUNDTRIP " + JSON.stringify(await roundtrip.report()) + "\n",
      );
    } else if (numericHeldAcceptance && command === "ROUTE_NUMERIC_WAIT_HELD") {
      await numericHeldReady;
      control.write("ROUTE_NUMERIC_HELD\n");
    } else if (numericHeldAcceptance && command === "ROUTE_NUMERIC_RELEASE") {
      const release = releaseNumericEcho;
      if (!release)
        throw new Error("no observed held numeric Echo request to release");
      releaseNumericEcho = undefined;
      release();
      control.write("ROUTE_NUMERIC_RELEASED\n");
    } else if (numericAcceptance && command === "ROUTE_NUMERIC_REPORT") {
      control.write(
        "ROUTE_NUMERIC " +
          JSON.stringify({ echo_calls: numericEchoCalls }) +
          "\n",
      );
    } else if (command === "ECHO") {
      const response = decodeEchoResponse(
        await link.call(
          ECHO_CHANNEL,
          encodeEchoRequest({ message: "accepted-g2", count: 97 }),
          5000,
        ),
      );
      control.write(
        response.message === "accepted-g2" && response.count === 97
          ? "ECHO-OK\n"
          : "ECHO-BAD\n",
      );
    } else if (
      command === "DIALOG_DENIED" ||
      command === "DIALOG_ALLOWED_PARENTLESS" ||
      command === "DIALOG_UNKNOWN_CANCEL"
    ) {
      // A denied manifest must refuse even malformed payload before any native
      // effect. The allowed control uses the real generated Message codec and
      // expects the typed, not-yet-supported parentless outcome. The last case
      // exercises Cancel decoding without creating a new native reservation.
      const payload =
        command === "DIALOG_DENIED"
          ? Uint8Array.of(0xff)
          : encodeDialogRequest(
              command === "DIALOG_UNKNOWN_CANCEL"
                ? { variant: "Cancel", nonce: 9n }
                : {
                    variant: "Message",
                    nonce: 1n,
                    parent: null,
                    options: {
                      message: "Unsaved changes",
                      kind: "Question",
                      buttons: ["Save", "Cancel", "Discard Changes"],
                      default_id: 0,
                      cancel_id: 1,
                      normalize_access_keys: true,
                      title: "Confirm",
                      detail: null,
                      no_link: true,
                      checkbox_label: null,
                      checkbox_checked: null,
                    },
                  },
            );
      try {
        await link.call(DIALOG_CHANNEL, payload, 5000);
        control.write("DIALOG-UNEXPECTED-SUCCESS\n");
      } catch (error) {
        const code = (error as { code?: unknown } | null)?.code;
        control.write(
          `DIALOG-${typeof code === "string" ? code : "UNKNOWN-ERROR"}\n`,
        );
      }
    } else if (command === "STOP") {
      link.close();
      process.exit(0);
    } else {
      throw new Error("unknown identity fixture command");
    }
  }
}
