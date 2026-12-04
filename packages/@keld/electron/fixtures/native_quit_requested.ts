// Actual API/Electron owners with controlled Source/transport inputs only.
// No authenticated Host/native/menu/original-editor milestone is fabricated.
import assert from "node:assert/strict";
import { LifecycleLink, type LifecycleHandler } from "../../api/src/link.ts";
import type { WindowRef, WindowRequest } from "../../api/src/window-codec.ts";
const mode = process.argv[2];
const requestFailure = new Error(
  "KELD-IPC-006: controlled original RequestClose failure",
);
let handlers: LifecycleHandler | undefined;
let admitted = true,
  requests = 0,
  terminals = 0;
let replacementAppeared = false;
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
    mode?.startsWith("zero") && !replacementAppeared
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
    if (mode?.startsWith("zero-duplicate") && terminalAccepted)
      return terminalAccepted;
    terminals++;
    admitted = false;
    const result = Promise.resolve();
    if (mode?.startsWith("zero-duplicate")) terminalAccepted = result;
    return result;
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
const { app } = await import("../src/app.ts");
const { captureOriginalWindowQuitScope } = await import("../../api/src/app.ts");
let before = 0;
let willQuit = 0;
let quitEvents = 0;
let allClosed = 0;
let quitArgs: unknown[] | undefined;
const sequence: string[] = [];
let nested: Promise<void> | undefined;
let reentrantAccepted: Promise<void> | undefined;
let terminalAccepted: Promise<void> | undefined;
app.on("before-quit", (event: unknown) => {
  before++;
  sequence.push("before-quit");
  nested = app.quit();
  if (
    mode === "veto" ||
    mode === "same-drain-intents-quit-veto" ||
    mode === "capacity-byte-quit-veto" ||
    mode === "capacity-record-quit-veto"
  )
    (event as { preventDefault(): void }).preventDefault();
});
const sameDrainEffects: unknown[] = [];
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
if (mode?.startsWith("zero-will") || mode?.startsWith("zero-duplicate")) {
  app.on("will-quit", (event: unknown) => {
    willQuit++;
    sequence.push("will-quit");
    if (mode === "zero-will-create") {
      replacementAppeared = true;
      return;
    }
    if (mode === "zero-will-throw" && willQuit === 1)
      throw new Error("controlled will-quit listener failure");
    if (
      mode === "zero-will-veto" ||
      (willQuit === 1 && !mode?.startsWith("zero-duplicate"))
    )
      (event as { preventDefault(): void }).preventDefault();
  });
  app.on("window-all-closed", () => {
    allClosed++;
  });
  app.on("quit", (...args: unknown[]) => {
    quitEvents++;
    sequence.push("quit");
    if (mode?.startsWith("zero-duplicate")) reentrantAccepted = app.quit();
    // Listener exceptions are intentionally isolated. Check arguments
    // outside the callback so a regression cannot swallow the assertion.
    quitArgs = args;
  });
}
const ready = app.whenReady();
if (mode?.startsWith("same-drain-intents")) {
  if (mode === "same-drain-intents-late-listener")
    void ready.then(registerIntentListeners);
  else if (
    mode === "same-drain-intents-quit-veto" ||
    mode === "same-drain-intents-overflow"
  ) {
    // Hold actual enrollment beyond Ready.
  } else registerIntentListeners();
}
if (mode !== "pre-ready") await ready;
assert.ok(handlers);
if (mode === "same-drain-intents-late-listener") {
  assert.deepEqual(
    sameDrainEffects,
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
if (mode === "same-drain-intents-quit-veto") {
  assert.deepEqual(sameDrainEffects, []);
  handlers.onQuitRequested?.(session as unknown as LifecycleLink);
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.equal(before, 1, "missing optional listener must not withhold Quit");
  assert.equal(requests, 0);
  assert.equal(terminals, 0);
  await nested;
  registerIntentListeners();
  await new Promise<void>((resolve) => setImmediate(resolve));
}
if (mode === "same-drain-intents-overflow") {
  assert.deepEqual(sameDrainEffects, []);
  const path = "/" + "a".repeat(4095);
  for (let index = 0; index < 100; index += 1)
    handlers.onOpenFileRequested?.(session as unknown as LifecycleLink, path);
  assert.equal(
    admitted,
    false,
    "startup enrollment byte budget must retire the link",
  );
  registerIntentListeners();
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.deepEqual(sameDrainEffects, []);
}
if (mode === "optional-file-missing") {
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
    sameDrainEffects,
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
  assert.deepEqual(sameDrainEffects, [
    ["open-file", "/private/tmp/first-only-file.drawio"],
    ["open-file", "/private/tmp/second-only-file.drawio"],
  ]);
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
    sameDrainEffects,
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
  assert.equal(scope.isCurrentPending(window, 1n), false);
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
  } else if (mode === "zero") {
    await nested;
    assert.equal(before, 1);
    assert.equal(requests, 0);
    assert.equal(terminals, 1);
    handlers.onQuitRequested?.(session as unknown as LifecycleLink);
    assert.equal(
      terminals,
      1,
      "queued predecessor intent cannot run after terminal admission",
    );
  } else if (
    mode === "zero-will-veto" ||
    mode === "zero-will-retry" ||
    mode === "zero-will-throw"
  ) {
    handlers.onLastWindowClosed();
    assert.equal(
      allClosed,
      1,
      "same-turn notification survives a will-quit veto",
    );
    await nested;
    assert.equal(before, 1);
    assert.equal(willQuit, 1, "will-quit must fire before terminal Quit");
    assert.equal(terminals, 0, "preventDefault retains the Host and role");
    assert.equal(quitEvents, 0, "a veto cannot emit quit");
    handlers.onQuitRequested?.(session as unknown as LifecycleLink);
    await nested;
    assert.equal(before, 2, "retry must emit a fresh before-quit");
    assert.equal(willQuit, 2, "retry must emit a fresh will-quit");
    assert.equal(terminals, mode === "zero-will-veto" ? 0 : 1);
    assert.equal(quitEvents, mode === "zero-will-veto" ? 0 : 1);
    if (mode === "zero-will-veto") {
      assert.equal(quitArgs, undefined);
    } else {
      assert.equal(quitArgs?.length, 2);
      const event = quitArgs?.[0] as {
        defaultPrevented: boolean;
        preventDefault(): void;
      };
      assert.equal(event.defaultPrevented, false);
      assert.equal(quitArgs?.[1], 0);
      event.preventDefault();
      assert.equal(event.defaultPrevented, true);
      assert.equal(admitted, false, "quit listeners cannot undo acceptance");
    }
    assert.deepEqual(
      sequence,
      mode === "zero-will-veto"
        ? ["before-quit", "will-quit", "before-quit", "will-quit"]
        : ["before-quit", "will-quit", "before-quit", "will-quit", "quit"],
    );
  } else if (mode?.startsWith("zero-duplicate")) {
    if (mode === "zero-duplicate-legacy") {
      await app.quit();
    } else {
      assert.ok(nested, "native Quit intent must dispatch before-quit");
      await nested;
    }
    assert.ok(reentrantAccepted, "accepted Quit must invoke its listener");
    await reentrantAccepted;
    await app.quit();
    assert.equal(terminals, 1, "one accepted terminal request");
    assert.equal(
      quitEvents,
      1,
      "reentrant and later calls cannot emit quit twice",
    );
    assert.deepEqual(sequence, ["before-quit", "will-quit", "quit"]);
  } else if (mode === "zero-will-create") {
    await assert.rejects(nested, /KELD-COMPAT-012/);
    assert.deepEqual(sequence, ["before-quit", "will-quit"]);
    assert.equal(willQuit, 1);
    assert.equal(requests, 0);
    assert.equal(terminals, 0, "a created window blocks terminal teardown");
    assert.equal(quitEvents, 0);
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
