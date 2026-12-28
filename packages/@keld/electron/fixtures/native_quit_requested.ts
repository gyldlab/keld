// Actual API/Electron owners with controlled Source/transport inputs only.
// No authenticated Host/native/menu/original-editor milestone is fabricated.
import assert from "node:assert/strict";
import { LifecycleLink } from "../../api/src/link.ts";
import type { LifecycleHandler } from "../../api/src/types/link.ts";
import type { WindowRef, WindowRequest } from "../../api/src/types/wire.ts";
const mode = process.argv[2];
const requestFailure = new Error(
  "KELD-IPC-006: controlled original RequestClose failure",
);
let handlers: LifecycleHandler | undefined;
let replacement = false;
let admitted = true,
  requests = 0,
  terminals = 0;
const outbound: WindowRequest[] = [];
let resolveClose: ((value: unknown) => void) | undefined;
let reportRequest: (() => void) | undefined;
const requestObserved = new Promise<void>((resolve) => {
  reportRequest = resolve;
});
const window = { id: 7, incarnation: 258n };
const snapshot = {
  window,
  host_destroyed: false,
  document: { current: true, finished: true, generation: 1 },
  pending_close: null as bigint | null,
};
const source = {
  desktop: () => ({}),
  get: (ref: WindowRef) =>
    ref.id === snapshot.window.id &&
    ref.incarnation === snapshot.window.incarnation
      ? snapshot
      : undefined,
  all: () =>
    mode?.startsWith("zero") && !replacement
      ? []
      : mode === "multi"
        ? [snapshot, { ...snapshot, window: { id: 8, incarnation: 259n } }]
        : [snapshot],
};
const session = {
  get windowAdmissionOpen() {
    return admitted;
  },
  windowSource: source,
  callWindow(request: WindowRequest) {
    outbound.push(request);
    requests++;
    reportRequest?.();
    if (mode === "request-error") return Promise.reject(requestFailure);
    return new Promise((resolve) => {
      resolveClose = resolve;
    });
  },
  quit() {
    terminals++;
    admitted = false;
    return Promise.resolve();
  },
  close() {
    admitted = false;
  },
};
LifecycleLink.connect = (async (
  _target: string,
  selected: LifecycleHandler,
) => {
  handlers = selected;
  selected.onConnected?.(session as unknown as LifecycleLink);
  if (mode !== "pre-ready") {
    queueMicrotask(() => {
      const current = session as unknown as LifecycleLink;
      selected.onRawReady?.(current);
      if (mode === "same-drain-intents-replay-gap") {
        selected.onReopenRequested?.(current);
        selected.onOpenFileRequested?.(current, "/private/tmp/replay.drawio");
      }
      selected.onReady();
      if (mode === "listener-enroll-during-flush") {
        selected.onOpenFileRequested?.(
          current,
          "/private/tmp/reentrant-first.drawio",
        );
        selected.onReopenRequested?.(current);
        selected.onOpenFileRequested?.(
          current,
          "/private/tmp/reentrant-second.drawio",
        );
      }
      if (
        mode === "listener-reenroll-during-flush" ||
        mode === "listener-continuous-during-flush"
      ) {
        selected.onReopenRequested?.(current);
        selected.onOpenFileRequested?.(
          current,
          "/private/tmp/reentrant-first.drawio",
        );
        selected.onReopenRequested?.(current);
        selected.onOpenFileRequested?.(
          current,
          "/private/tmp/reentrant-second.drawio",
        );
      }
      if (mode === "full-data-quit-before-live-activate") {
        // Retain one pre-enrollment reopen through the first delivery pass.
        // Later activate enrollment makes it eligible and schedules a drain.
        selected.onReopenRequested?.(current);
      }
      if (mode === "same-drain" || mode === "same-drain-retired") {
        selected.onQuitRequested?.(session as unknown as LifecycleLink);
        selected.onQuitRequested?.(session as unknown as LifecycleLink);
        if (mode === "same-drain-retired") admitted = false;
      }
      if (mode?.startsWith("same-drain-intents")) {
        const current = session as unknown as LifecycleLink;
        selected.onReopenRequested?.(current);
        selected.onOpenFileRequested?.(current, "/private/tmp/first.drawio");
        selected.onReopenRequested?.(current);
        selected.onOpenFileRequested?.(current, "/private/tmp/second.drawio");
        if (mode === "same-drain-intents-retired") admitted = false;
        if (mode === "same-drain-intents-replaced")
          selected.onConnected?.({ ...session } as unknown as LifecycleLink);
      }
    });
  }
  return session as unknown as LifecycleLink;
}) as typeof LifecycleLink.connect;
process.env.KELD_APP_LINK = "controlled-model-only";
if (mode === "observer-retires") {
  const { onNativeQuitRequested } = await import("../../api/src/app.ts");
  onNativeQuitRequested(() => {
    admitted = false;
  });
}
const lateObserver = mode?.startsWith("late-observer") ?? false;
if (lateObserver) {
  const { app: apiApp } = await import("../../api/src/app.ts");
  await apiApp.whenReady();
  // Finish the initial Ready drain before admitting a Quit without a
  // consumer. The actual Electron import below enrolls the late owner.
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.ok(handlers);
  const current = session as unknown as LifecycleLink;
  handlers.onQuitRequested?.(current);
  handlers.onQuitRequested?.(current);
  assert.equal(admitted, true);
  if (mode === "late-observer-retired") {
    handlers.onLinkDead(
      new Error("KELD-IPC-004: controlled pending owner ended"),
    );
  } else if (mode === "late-observer-quit") {
    await apiApp.quit();
  }
}
if (mode === "same-drain-intents-will-finish-launching-after-ready") {
  // After a restart the Host is ready before the app's main module runs.
  const { app: apiApp } = await import("../../api/src/app.ts");
  await apiApp.whenReady();
}
const { app, cancelQuitAfterClose, joinOriginalQuitBeforeClose } =
  await import("../src/app.ts");
const { captureOriginalWindowQuitScope, invokeWindow } =
  await import("../../api/src/app.ts");
let before = 0;
let will = 0;
let quitEvents = 0;
let terminalReentry: Promise<void> | undefined;
const quitOrder: string[] = [];
app.on("will-quit", (event: unknown) => {
  assert.equal(
    (event as { defaultPrevented: boolean }).defaultPrevented,
    false,
  );
  will++;
  quitOrder.push("will-quit");
  if (mode === "zero-veto-retry" && will === 1)
    (event as { preventDefault(): void }).preventDefault();
  if (mode === "zero-throw-retry" && will === 1)
    throw new Error("controlled will-quit throw");
  if (mode === "zero-replace" && will === 1) replacement = true;
});
app.on("quit", (event: unknown, code: unknown) => {
  assert.equal(code, 0);
  assert.equal(
    typeof (event as { preventDefault(): void }).preventDefault,
    "function",
  );
  quitEvents++;
  quitOrder.push("quit");
  if (mode === "zero-duplicate") terminalReentry = app.quit();
});
let nested: Promise<void> | undefined;
const controlOrder: string[] = [];
app.on("before-quit", (event: unknown) => {
  before++;
  quitOrder.push("before-quit");
  if (mode === "full-data-quit-before-live-activate") controlOrder.push("quit");
  nested = app.quit();
  if (
    mode === "veto" ||
    lateObserver ||
    mode === "same-drain-intents-quit-veto" ||
    mode === "capacity-byte-quit-veto" ||
    mode === "capacity-record-quit-veto" ||
    mode === "full-data-quit-before-live-activate"
  )
    (event as { preventDefault(): void }).preventDefault();
});
if (mode === "late-observer-duplicate") {
  assert.ok(handlers);
  assert.equal(before, 0, "late owner has not drained the retained Quit");
  // This is a duplicate of the still-pending control, not a fresh attempt
  // after its veto. Keep the arrival in the enrollment turn.
  handlers.onQuitRequested?.(session as unknown as LifecycleLink);
}
const sameDrainEffects: unknown[] = [];
if (mode === "listener-enroll-during-flush") {
  app.on("activate", () => {
    sameDrainEffects.push(["activate"]);
    app.on("open-file", (_event: unknown, path: unknown) => {
      sameDrainEffects.push(["open-file", path]);
    });
  });
}
if (
  mode === "listener-reenroll-during-flush" ||
  mode === "listener-continuous-during-flush"
) {
  const file = (_event: unknown, path: unknown) => {
    sameDrainEffects.push(["open-file", path]);
  };
  app.on("open-file", file);
  let activations = 0;
  app.on("activate", () => {
    activations += 1;
    sameDrainEffects.push(["activate", activations]);
    if (mode === "listener-reenroll-during-flush") {
      if (activations === 1) app.removeListener("open-file", file);
      else if (activations === 2) app.on("open-file", file);
    }
  });
}
function registerIntentListeners() {
  app.on("activate", (_event: unknown, visible: unknown) => {
    assert.equal(app.isReady(), true);
    sameDrainEffects.push(["activate", visible]);
    if (mode === "same-drain-intents-observer-retires") admitted = false;
  });
  app.on("open-file", (_event: unknown, path: unknown) => {
    assert.equal(app.isReady(), true);
    sameDrainEffects.push(["open-file", path]);
  });
}
const launchOrder: string[] = [];
if (mode?.startsWith("same-drain-intents-will-finish-launching"))
  // draw.io enrolls its only `open-file` listener here.
  app.on("will-finish-launching", () => {
    launchOrder.push("will-finish-launching");
    app.on("ready", () => launchOrder.push("ready from launch"));
    app.on("open-file", (_event: unknown, path: unknown) => {
      launchOrder.push(String(path));
    });
  });
if (mode?.startsWith("same-drain-intents-will-finish-launching"))
  app.on("ready", () => launchOrder.push("ready"));
const ready = app.whenReady();
if (mode?.startsWith("same-drain-intents")) {
  if (mode === "same-drain-intents-late-listener")
    void ready.then(registerIntentListeners);
  else if (
    mode === "same-drain-intents-quit-veto" ||
    mode?.startsWith("same-drain-intents-will-finish-launching") ||
    mode === "same-drain-intents-overflow"
  ) {
    // Hold actual enrollment beyond Ready.
  } else registerIntentListeners();
}
if (mode !== "pre-ready") await ready;
assert.ok(handlers);
if (mode === "same-drain-intents-late-listener") {
  assert.deepEqual(
    [...sameDrainEffects],
    [],
    "delivery precedes Ready continuations",
  );
  handlers.onOpenFileRequested?.(
    session as unknown as LifecycleLink,
    "/private/tmp/after-ready.drawio",
  );
}
if (mode === "same-drain-intents-ended-after-ready")
  handlers.onLinkDead(new Error("KELD-IPC-004: controlled retirement"));
// The Ready continuations precede the single deferred intent delivery task.
if (mode !== "pre-ready")
  await new Promise<void>((resolve) => setImmediate(resolve));
if (mode === "listener-enroll-during-flush") {
  await new Promise<void>((resolve) => setImmediate(resolve));
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.deepEqual(
    [...sameDrainEffects],
    [
      ["activate"],
      ["open-file", "/private/tmp/reentrant-first.drawio"],
      ["open-file", "/private/tmp/reentrant-second.drawio"],
    ],
  );
}
if (
  mode === "listener-reenroll-during-flush" ||
  mode === "listener-continuous-during-flush"
) {
  await new Promise<void>((resolve) => setImmediate(resolve));
  const first = ["open-file", "/private/tmp/reentrant-first.drawio"];
  const second = ["open-file", "/private/tmp/reentrant-second.drawio"];
  assert.deepEqual(
    [...sameDrainEffects],
    mode === "listener-reenroll-during-flush"
      ? [["activate", 1], ["activate", 2], first, second]
      : [["activate", 1], first, ["activate", 2], second],
    "same-kind order must survive listener removal and re-enrollment",
  );
  assert.equal(admitted, true);
  assert.equal(requests, 0);
  assert.equal(terminals, 0);
}
if (mode === "full-data-quit-before-live-activate") {
  const current = session as unknown as LifecycleLink;
  app.on("activate", () => {
    controlOrder.push("activate");
  });
  // The first retained reopen is now eligible and has a scheduled flush, but
  // that task has not run yet. Fill the unrelated optional file budget to
  // 1,048,575 bytes (one byte below the legal limit, including the older
  // 8-byte reopen), then admit Quit and another live reopen in this same turn.
  const maximum = "/" + "a".repeat(4095);
  for (let index = 0; index < 85; index += 1)
    handlers.onOpenFileRequested?.(current, maximum);
  handlers.onOpenFileRequested?.(current, "/" + "b".repeat(1132));
  assert.equal(admitted, true, "legal full optional-data queue must stay live");
  handlers.onQuitRequested?.(current);
  handlers.onReopenRequested?.(current);
  await new Promise<void>((resolve) => setImmediate(resolve));
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.deepEqual(
    controlOrder,
    ["activate", "quit", "activate"],
    "older activation, admitted Quit veto, then live activation must keep order",
  );
  assert.equal(before, 1);
  assert.equal(admitted, true, "Quit veto must preserve the live session");
  assert.equal(requests, 0);
  assert.equal(terminals, 0);
  await nested;
}
if (mode === "same-drain-intents-quit-veto") {
  assert.deepEqual([...sameDrainEffects], []);
  handlers.onQuitRequested?.(session as unknown as LifecycleLink);
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.equal(before, 1, "missing optional listener must not withhold Quit");
  assert.equal(requests, 0);
  assert.equal(terminals, 0);
  await nested;
  registerIntentListeners();
  await new Promise<void>((resolve) => setImmediate(resolve));
}
if (mode?.startsWith("same-drain-intents-will-finish-launching")) {
  handlers.onOpenFileRequested?.(
    session as unknown as LifecycleLink,
    "/private/tmp/warm.drawio",
  );
  app.on("will-finish-launching", () => launchOrder.push("late"));
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.deepEqual(launchOrder, [
    "will-finish-launching",
    ...(mode.endsWith("-after-ready") ? [] : ["ready", "ready from launch"]),
    "/private/tmp/first.drawio",
    "/private/tmp/second.drawio",
    "/private/tmp/warm.drawio",
  ]);
}
if (mode === "same-drain-intents-overflow") {
  assert.deepEqual([...sameDrainEffects], []);
  const path = "/" + "a".repeat(4095);
  const consoleError = console.error;
  let reported = 0;
  console.error = () => void (reported += 1);
  for (let index = 0; index < 100; index += 1)
    handlers.onOpenFileRequested?.(session as unknown as LifecycleLink, path);
  console.error = consoleError;
  assert.equal(admitted, true, "unheard notices must not end the session");
  assert.ok(reported > 0, "a dropped notice is reported");
  registerIntentListeners();
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.equal(
    sameDrainEffects.length,
    4 + 100 - reported,
    "every notice that was kept is delivered",
  );
}
if (
  mode === "listener-enroll-during-flush" ||
  mode === "listener-reenroll-during-flush" ||
  mode === "listener-continuous-during-flush" ||
  mode === "full-data-quit-before-live-activate" ||
  mode?.startsWith("same-drain-intents-will-finish-launching") ||
  mode === "same-drain-intents-overflow"
) {
  // Assertions for these dedicated scheduler regressions run above.
} else if (lateObserver) {
  const live = mode === "late-observer" || mode === "late-observer-duplicate";
  assert.equal(before, live ? 1 : 0, "pending Quit must coalesce");
  assert.equal(requests, 0);
  assert.equal(terminals, mode === "late-observer-quit" ? 1 : 0);
  await nested;
  if (live) {
    assert.equal(admitted, true, "veto retains the same live session");
    handlers.onQuitRequested?.(session as unknown as LifecycleLink);
    assert.equal(before, 2, "a distinct post-veto Quit is a fresh attempt");
    await nested;
    assert.equal(admitted, true);
    assert.equal(requests, 0);
    assert.equal(terminals, 0);
  }
} else if (mode === "optional-file-missing") {
  const activate = (_event: unknown, visible: unknown) => {
    assert.equal(visible, false);
    sameDrainEffects.push(["activate", false]);
  };
  app.on("activate", activate);
  handlers.onOpenFileRequested?.(
    session as unknown as LifecycleLink,
    "/private/tmp/parked.drawio",
  );
  handlers.onReopenRequested?.(session as unknown as LifecycleLink);
  handlers.onReopenRequested?.(session as unknown as LifecycleLink);
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.deepEqual(
    [...sameDrainEffects],
    [
      ["activate", false],
      ["activate", false],
    ],
    "missing file consumer cannot starve enrolled activate",
  );
  const openFile = (_event: unknown, path: unknown) =>
    sameDrainEffects.push(["open-file", path]);
  app.on("open-file", openFile);
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.deepEqual(sameDrainEffects.at(-1), [
    "open-file",
    "/private/tmp/parked.drawio",
  ]);
  app.removeListener("open-file", openFile);
  handlers.onOpenFileRequested?.(
    session as unknown as LifecycleLink,
    "/private/tmp/dropped-after-removal.drawio",
  );
  handlers.onReopenRequested?.(session as unknown as LifecycleLink);
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.deepEqual(sameDrainEffects.at(-1), ["activate", false]);
  assert.equal(
    sameDrainEffects.some(
      (value) =>
        Array.isArray(value) &&
        value[1] === "/private/tmp/dropped-after-removal.drawio",
    ),
    false,
  );
} else if (mode === "optional-reopen-missing") {
  app.on("open-file", (_event: unknown, path: unknown) => {
    sameDrainEffects.push(["open-file", path]);
  });
  handlers.onReopenRequested?.(session as unknown as LifecycleLink);
  handlers.onOpenFileRequested?.(
    session as unknown as LifecycleLink,
    "/private/tmp/first-only-file.drawio",
  );
  handlers.onOpenFileRequested?.(
    session as unknown as LifecycleLink,
    "/private/tmp/second-only-file.drawio",
  );
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.deepEqual(
    [...sameDrainEffects],
    [
      ["open-file", "/private/tmp/first-only-file.drawio"],
      ["open-file", "/private/tmp/second-only-file.drawio"],
    ],
  );
  app.on("activate", (_event: unknown, visible: unknown) =>
    sameDrainEffects.push(["activate", visible]),
  );
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.deepEqual(sameDrainEffects.at(-1), ["activate", false]);
} else if (
  mode === "capacity-byte-quit-veto" ||
  mode === "capacity-record-quit-veto"
) {
  const current = session as unknown as LifecycleLink;
  let expected = 0;
  if (mode === "capacity-byte-quit-veto") {
    const maximum = "/" + "a".repeat(4095);
    for (let index = 0; index < 85; index += 1) {
      handlers.onOpenFileRequested?.(current, maximum);
      expected += 1;
    }
    handlers.onOpenFileRequested?.(current, "/" + "b".repeat(1135));
    expected += 1;
  } else {
    for (let index = 0; index < 16_384; index += 1) {
      handlers.onOpenFileRequested?.(current, "/");
      expected += 1;
    }
  }
  assert.equal(admitted, true, "legal data capacity must keep the link live");
  let activated = 0;
  app.on("activate", () => {
    activated += 1;
  });
  handlers.onReopenRequested?.(current);
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.equal(activated, 1, "parked file-open must not block activate");
  assert.equal(admitted, true, "activate must retain the same live session");
  handlers.onQuitRequested?.(current);
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.equal(before, 1, "full optional data capacity must not suppress Quit");
  assert.equal(admitted, true, "veto must keep the same session admitted");
  assert.equal(requests, 0);
  assert.equal(terminals, 0);
  await nested;
  let delivered = 0;
  app.on("open-file", () => {
    delivered += 1;
  });
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.equal(delivered, expected, "veto must preserve the retained data");
} else if (mode?.startsWith("same-drain-intents")) {
  const baseEffects = [
    ["activate", false],
    ["open-file", "/private/tmp/first.drawio"],
    ["activate", false],
    ["open-file", "/private/tmp/second.drawio"],
  ];
  assert.deepEqual(
    [...sameDrainEffects],
    mode === "same-drain-intents" || mode === "same-drain-intents-quit-veto"
      ? baseEffects
      : mode === "same-drain-intents-replay-gap"
        ? [
            ["activate", false],
            ["open-file", "/private/tmp/replay.drawio"],
            ...baseEffects,
          ]
        : mode === "same-drain-intents-late-listener"
          ? [...baseEffects, ["open-file", "/private/tmp/after-ready.drawio"]]
          : mode === "same-drain-intents-observer-retires"
            ? [["activate", false]]
            : [],
  );
  assert.equal(requests, 0);
  assert.equal(terminals, 0);
} else if (mode === "same-drain" || mode === "same-drain-retired") {
  if (mode === "same-drain") {
    assert.equal(
      before,
      1,
      "the same-drain intent reaches the Quit owner once",
    );
    await requestObserved;
    assert.equal(requests, 1);
    assert.ok(resolveClose);
    resolveClose({ variant: "CloseRequested", close_seq: 1n });
    await nested;
  } else {
    assert.equal(before, 0, "retirement discards the pending intent");
    assert.equal(requests, 0);
  }
  assert.equal(terminals, 0);
} else if (mode?.startsWith("scope-")) {
  snapshot.pending_close = 1n;
  const scope = captureOriginalWindowQuitScope(window);
  assert.ok(
    scope,
    "approved original graph facts must capture the current scope",
  );
  assert.deepEqual(scope.window, window);
  assert.equal(scope.isCurrentPending(window, 1n), true);
  if (mode === "scope-refused-close") {
    handlers.onWindowFact?.({
      variant: "Created",
      window,
      state: {
        bounds: { x: 0, y: 0, width: 640, height: 480 },
        focused: false,
        maximized: false,
        full_screen: false,
      },
      pending_close: 1n,
    });
    assert.equal(scope.dispatchedPendingClose(), 1n);
    // The page may go away while the close is still open.
    snapshot.document.current = false;
    assert.equal(
      captureOriginalWindowQuitScope(window)?.dispatchedPendingClose(),
      1n,
    );
    snapshot.document.current = true;
    // The Veto is sent and not yet acknowledged, so a quit has to ask again.
    void invokeWindow({
      variant: "CloseReply",
      window,
      close_seq: 1n,
      verdict: "Veto",
    });
    assert.equal(scope.dispatchedPendingClose(), null);
    void scope.requestClose();
    assert.equal(outbound.at(-1)?.variant, "RequestClose");
    snapshot.pending_close = 2n;
    handlers.onWindowFact?.({
      variant: "CloseRequested",
      window,
      close_seq: 2n,
    });
    assert.equal(scope.dispatchedPendingClose(), 2n);
    console.log("PASS native-quit-requested-source " + mode);
    process.exit(0);
  }
  if (mode === "scope-stale-window")
    snapshot.window = { ...window, incarnation: window.incarnation + 1n };
  else if (mode === "scope-noncurrent-document")
    snapshot.document.current = false;
  else if (mode === "scope-unfinished-document")
    snapshot.document.finished = false;
  else if (mode === "scope-destroyed-window") snapshot.host_destroyed = true;
  else if (mode === "scope-retired") admitted = false;
  else if (mode === "scope-ended")
    handlers.onLinkDead(
      new Error("KELD-IPC-004: controlled captured scope ended"),
    );
  else if (mode === "scope-replaced-session")
    handlers.onConnected?.({ ...session } as unknown as LifecycleLink);
  else throw new Error("unknown scope mode: " + mode);
  // A close that was already asked for outlives the page it belongs to.
  assert.equal(
    scope.isCurrentPending(window, 1n),
    mode === "scope-noncurrent-document" ||
      mode === "scope-unfinished-document",
  );
  if (mode !== "scope-replaced-session")
    assert.equal(captureOriginalWindowQuitScope(window), undefined);
  await assert.rejects(scope.requestClose(), /KELD-CORE-043/);
  assert.equal(requests, 0, "retired scope cannot send a RequestClose");
  assert.equal(terminals, 0, "retired scope cannot fall back to forceful Quit");
} else {
  if (mode === "retired") admitted = false;
  if (mode === "ended")
    handlers.onLinkDead(
      new Error("KELD-IPC-004: controlled predecessor ended"),
    );
  const current = mode === "wrong-session" ? { ...session } : session;
  const lifecycleEffects: unknown[] = [];
  app.on("activate", (_event: unknown, visible: unknown) =>
    lifecycleEffects.push(["activate", visible]),
  );
  app.on("open-file", (event: unknown, path: unknown) => {
    (event as { preventDefault(): void }).preventDefault();
    lifecycleEffects.push(["open-file", path]);
  });
  handlers.onReopenRequested?.(current as unknown as LifecycleLink);
  handlers.onOpenFileRequested?.(
    current as unknown as LifecycleLink,
    "/private/tmp/owned.drawio",
  );
  const deniedLifecycle = [
    "missing-selection",
    "schema-denied",
    "facade-disabled",
    "runtime-disabled",
    "pre-ready",
    "retired",
    "ended",
    "wrong-session",
  ].includes(mode!);
  assert.deepEqual(
    lifecycleEffects,
    deniedLifecycle
      ? []
      : [
          ["activate", false],
          ["open-file", "/private/tmp/owned.drawio"],
        ],
  );
  handlers.onQuitRequested?.(current as unknown as LifecycleLink);
  if (
    [
      "missing-selection",
      "schema-denied",
      "facade-disabled",
      "runtime-disabled",
      "pre-ready",
      "retired",
      "ended",
      "wrong-session",
      "observer-retires",
    ].includes(mode!)
  ) {
    if (mode !== "wrong-session" && mode !== "observer-retires")
      assert.equal(captureOriginalWindowQuitScope(window), undefined);
    assert.equal(before, 0);
    assert.equal(requests, 0);
    assert.equal(terminals, 0);
  } else if (mode === "veto") {
    assert.equal(before, 1);
    assert.equal(requests, 0);
    assert.equal(terminals, 0);
    await nested;
    handlers.onQuitRequested?.(session as unknown as LifecycleLink);
    assert.equal(
      before,
      2,
      "a new native intent after veto can enter a fresh D2 attempt",
    );
    await nested;
  } else if (mode === "zero-veto-retry" || mode === "zero-throw-retry") {
    await nested;
    assert.deepEqual(quitOrder, ["before-quit", "will-quit"]);
    assert.equal(terminals, 0);
    assert.equal(quitEvents, 0);
    await app.quit();
    assert.deepEqual(quitOrder, [
      "before-quit",
      "will-quit",
      "before-quit",
      "will-quit",
      "quit",
    ]);
    assert.equal(terminals, 1);
    assert.equal(quitEvents, 1);
  } else if (mode === "zero-replace") {
    await assert.rejects(nested!, /KELD-COMPAT-012/);
    assert.equal(terminals, 0);
    assert.equal(quitEvents, 0);
    assert.equal(will, 1);
    assert.equal(replacement, true);
    replacement = false;
    await app.quit();
    assert.equal(terminals, 1);
    assert.equal(quitEvents, 1);
  } else if (mode === "zero" || mode === "zero-duplicate") {
    await nested;
    assert.equal(before, 1);
    assert.equal(will, 1);
    assert.equal(requests, 0);
    assert.equal(terminals, 1);
    assert.equal(quitEvents, 1);
    assert.deepEqual(quitOrder, ["before-quit", "will-quit", "quit"]);
    if (mode === "zero-duplicate") {
      assert.ok(terminalReentry);
      await terminalReentry;
      await app.quit();
      assert.equal(quitEvents, 1);
      assert.equal(before, 1);
    }
    handlers.onQuitRequested?.(session as unknown as LifecycleLink);
    assert.equal(
      terminals,
      1,
      "queued predecessor intent cannot run after terminal admission",
    );
  } else if (mode === "multi") {
    assert.ok(nested);
    await assert.rejects(nested, /KELD-COMPAT-012/);
    assert.equal(before, 1);
    assert.equal(requests, 0);
    assert.equal(terminals, 0);
  } else if (mode === "request-error") {
    await requestObserved;
    assert.ok(nested);
    await assert.rejects(nested, (error) => error === requestFailure);
    assert.equal(before, 1);
    assert.equal(requests, 1);
    assert.equal(terminals, 0);
  } else if (mode === "closed-after-quit" || mode === "kept-after-quit") {
    // The standard macOS listener: a closed window alone must not end the app.
    let allClosed = 0;
    app.on("window-all-closed", () => void allClosed++);
    await requestObserved;
    snapshot.pending_close = 1n;
    assert.equal(joinOriginalQuitBeforeClose(window, 1n), true);
    await nested;
    if (mode === "kept-after-quit") {
      // The listener kept the window; the user closes it later without Quit.
      cancelQuitAfterClose();
      snapshot.pending_close = 2n;
      assert.equal(joinOriginalQuitBeforeClose(window, 2n), false);
    }
    snapshot.host_destroyed = true;
    handlers.onLastWindowClosed();
    const quit = mode === "closed-after-quit";
    await new Promise<void>((resolve) => setImmediate(resolve));
    assert.equal(allClosed, quit ? 0 : 1);
    assert.equal(terminals, quit ? 1 : 0);
    assert.equal(will, quit ? 1 : 0);
    assert.equal(quitEvents, quit ? 1 : 0);
    assert.equal(before, 1, "one Quit runs before-quit once");
  } else {
    assert.equal(mode, "request");
    handlers.onQuitRequested?.(session as unknown as LifecycleLink);
    assert.equal(
      before,
      1,
      "pending native intents reuse the existing D2 attempt",
    );
    // Observe the actual outbound call edge, never a guessed number of turns.
    await requestObserved;
    assert.equal(requests, 1);
    assert.deepEqual(outbound, [{ variant: "RequestClose", window }]);
    assert.equal(terminals, 0);
    assert.ok(resolveClose);
    resolveClose({ variant: "CloseRequested", close_seq: 1n });
    await nested;
  }
}
console.log("PASS native-quit-requested-source " + mode);
