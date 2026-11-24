// An inert primary observes physically received Window facts and its own LoadUrl reply.
import { writeFileSync } from "node:fs";
import {
  WorkerLink,
  LIFECYCLE_CHANNEL,
  WINDOW_CHANNEL,
} from "../../../../../../packages/@keld/kipc/src/transport.ts";
import {
  decodeRuntimeInitialized,
  encodeRuntimeProcessInit,
  snapshotRuntimeProcessFacts,
} from "../../../../../../packages/@keld/kipc/src/runtime-process.generated.ts";
import {
  decodeWindowCarrierEvent,
  decodeWindowResponse,
  encodeWindowRequest,
  type WindowRef,
} from "../../../../../../packages/@keld/api/src/window-codec.ts";

const [preload, uri, report] = process.argv.slice(2);
const bound = 35_000;
// A successor must not reuse an observation from a previous attempt.
writeFileSync(report + ".attempt", String(process.pid), { flag: "wx" });
const link = await WorkerLink.open({
  link: process.env.KELD_APP_LINK!,
  receive: {
    eventChannels: [LIFECYCLE_CHANNEL, WINDOW_CHANNEL],
    callReceivers: [],
  },
});
const navigation: {
  tag: number;
  window: WindowRef;
  generation: number;
  url?: string;
}[] = [];
let ready!: () => void;
const initialized = new Promise<void>((resolve, reject) => {
  const timer = setTimeout(
    () => reject(new Error("missing lifecycle Ready")),
    bound,
  );
  timer.unref();
  ready = () => {
    clearTimeout(timer);
    resolve();
  };
});
link.setStateApplier(LIFECYCLE_CHANNEL, (payload) => {
  if (payload.length === 1 && payload[0] === 0) ready();
});
link.setStateApplier(WINDOW_CHANNEL, (payload) => {
  if (![8, 9, 11].includes(payload[0])) return;
  const event = decodeWindowCarrierEvent(payload);
  if (
    event.variant !== "NavigationCommitted" &&
    event.variant !== "NavigationFinished" &&
    event.variant !== "NavigationFinishedUnitPinchV1"
  )
    throw new Error("window navigation tag disagreed with decoder");
  navigation.push({
    tag: payload[0],
    window: event.window,
    generation: event.document_generation,
    url: event.variant === "NavigationCommitted" ? event.native_url : undefined,
  });
});

try {
  decodeRuntimeInitialized(
    await link.call(
      LIFECYCLE_CHANNEL,
      encodeRuntimeProcessInit(snapshotRuntimeProcessFacts(process.versions)),
      5000,
    ),
  );
  const subscription = await link.call(
    LIFECYCLE_CHANNEL,
    Uint8Array.of(1, WINDOW_CHANNEL),
    bound,
  );
  if (subscription.length !== 1 || subscription[0] !== 1)
    throw new Error("window subscription refused");
  await initialized;
  const creation = decodeWindowResponse(
    await link.call(
      WINDOW_CHANNEL,
      encodeWindowRequest({
        variant: "CreateWithPreload",
        width: 640,
        height: 480,
        x: null,
        y: null,
        preload_absolute: preload,
        additional_arguments: [],
      }),
      bound,
    ),
  );
  if (creation.variant !== "Created") throw new Error("managed Create failed");

  // WorkerLink executes beforeReply while draining this exact correlated response.
  let terminalTags: number[] = [];
  const result = decodeWindowResponse(
    await link.call(
      WINDOW_CHANNEL,
      encodeWindowRequest({ variant: "LoadUrl", window: creation.window, uri }),
      bound,
      () => {
        terminalTags = navigation.map((n) => n.tag);
      },
    ),
  );
  // The acknowledged Destroy fences later navigation records from this view.
  const destroy = decodeWindowResponse(
    await link.call(
      WINDOW_CHANNEL,
      encodeWindowRequest({ variant: "Destroy", window: creation.window }),
      bound,
    ),
  );
  if (destroy.variant !== "Destroyed")
    throw new Error("managed Destroy failed");
  const [commit, finish] = navigation;
  if (
    commit?.tag !== 8 ||
    finish?.tag !== 11 ||
    commit.url !== uri ||
    !commit.generation ||
    finish.generation !== commit.generation ||
    ![commit, finish].every(
      ({ window }) =>
        window.id === creation.window.id &&
        window.incarnation === creation.window.incarnation,
    )
  )
    throw new Error("current document/window mismatch");
  writeFileSync(
    report,
    JSON.stringify({
      pid: process.pid,
      url: commit.url,
      generation: commit.generation,
      window: creation.window.id,
      incarnation: String(creation.window.incarnation),
      tags: navigation.map((n) => n.tag),
      terminalTags,
      result: result.variant,
    }),
  );
} catch (error) {
  writeFileSync(
    report,
    JSON.stringify({
      error: String(error),
      tags: navigation.map((n) => n.tag),
    }),
  );
} finally {
  await link.call(LIFECYCLE_CHANNEL, Uint8Array.of(0), 5000);
  link.close();
}
