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
    mode === "zero"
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
      selected.onReady();
      if (mode === "same-drain" || mode === "same-drain-retired") {
        selected.onQuitRequested?.(session as unknown as LifecycleLink);
        selected.onQuitRequested?.(session as unknown as LifecycleLink);
        if (mode === "same-drain-retired") admitted = false;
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
  assert.ok(handlers);
  handlers.onQuitRequested?.(session as unknown as LifecycleLink);
  handlers.onQuitRequested?.(session as unknown as LifecycleLink);
  if (mode === "late-observer-retired") {
    handlers.onLinkDead(
      new Error("KELD-IPC-004: controlled pending owner ended"),
    );
  } else if (mode === "late-observer-quit") {
    await apiApp.quit();
  }
}
const { app, cancelQuitAfterClose, joinOriginalQuitBeforeClose } =
  await import("../src/app.ts");
const { captureOriginalWindowQuitScope, invokeWindow } =
  await import("../../api/src/app.ts");
let before = 0;
let nested: Promise<void> | undefined;
app.on("before-quit", (event: unknown) => {
  before++;
  nested = app.quit();
  if (mode === "veto" || lateObserver)
    (event as { preventDefault(): void }).preventDefault();
});
const ready = app.whenReady();
if (mode !== "pre-ready") await ready;
assert.ok(handlers);
if (lateObserver) {
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.equal(before, mode === "late-observer" ? 1 : 0);
  assert.equal(requests, 0);
  assert.equal(terminals, mode === "late-observer-quit" ? 1 : 0);
  await nested;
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
    assert.equal(allClosed, quit ? 0 : 1);
    assert.equal(terminals, quit ? 1 : 0);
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
