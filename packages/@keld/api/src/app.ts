import { isMainThread, parentPort } from "node:worker_threads";
/**
 * Backend-independent application lifecycle over the canonical app-link.
 *
 * This package owns the singleton lifecycle session. Compatibility layers
 * such as @keld/electron delegate to this object instead of opening another
 * socket or reader.
 */
import { dispatchApplicationCall } from "./channels.ts";
import { validateCompatTopic } from "@keld/kipc/compat-control";
import {
  LifecycleLink,
  type OriginalCompatDispatcher,
  type CompatDeliveryRequest,
} from "./link.ts";
import type {
  DialogReplyV1,
  MessageOptions,
  OpenDialogOptions,
  SaveDialogOptions,
} from "./dialog.generated.ts";
import {
  linkError,
  hostLaunchFacts,
  runtimeProcessFactsSelected,
  windowsOriginalDevelopmentSelected,
  windowsDesktopSnapshotSelected,
  stateMap,
  stateApply,
  stateFreeze,
  stateMapDelete,
  stateMapSet,
  stateMapValues,
} from "@keld/kipc";
import type {
  WindowEvent,
  WindowCarrierEvent,
  WindowRef,
  WindowRequest,
  WindowResponse,
} from "./window-codec.ts";
import type { DesktopSnapshot, WindowSnapshot } from "./window-source.ts";
import { WindowCloseReceipts } from "./window-close-receipts.ts";

import {
  encodeRuntimeProcessInit,
  snapshotRuntimeProcessFacts,
} from "@keld/kipc/runtime-process-facts";
const bindOriginalFacade = LifecycleLink.prototype?.materializeCompatFacade;
let runtimeInitPayload: Uint8Array | undefined;
let originalCompatDispatcher: OriginalCompatDispatcher | undefined;
let originalCompatInstallationSpent = false;

/** @internal Called once by the verified facade import, before Runtime Init. */
export function installOriginalCompatDispatcher(
  captureSender: OriginalCompatDispatcher["captureSender"],
  consume: OriginalCompatDispatcher["consume"],
): void {
  if (!windowsOriginalDevelopmentSelected || hostLaunchFacts?.schema !== 8)
    return;
  if (
    originalCompatInstallationSpent ||
    linkPromise !== undefined ||
    runtimeInitPayload !== undefined
  )
    throw linkError(
      "KELD-IPC-005",
      "Original facade dispatcher installation is already spent.",
    );
  originalCompatInstallationSpent = true;
  if (typeof captureSender !== "function" || typeof consume !== "function")
    throw linkError(
      "KELD-IPC-005",
      "Original facade requires its complete private dispatcher.",
    );
  originalCompatDispatcher = stateFreeze({ captureSender, consume });
}

/** @internal Primitive selector only; a caller cannot supply a sender object. */
export function materializeOriginalCompatFacade(
  id: number,
  incarnation: bigint,
): void {
  if (originalCompatDispatcher === undefined || connectedLink === undefined)
    return;
  if (bindOriginalFacade === undefined)
    throw linkError(
      "KELD-IPC-005",
      "Original facade requires the matched lifecycle owner.",
    );
  stateApply(bindOriginalFacade, connectedLink, [id, incarnation]);
}

/** @internal Sole selected link; request data never mints Host authority. */
export function invokeOriginalCompat(
  request: CompatDeliveryRequest,
  current: () => boolean,
): Promise<void> {
  const session = connectedLink;
  if (!hostReady || linkDead !== undefined || !session)
    return Promise.reject(
      linkDead ??
        linkError("KELD-CORE-040", "Original compat requires Host Ready."),
    );
  return session.callCompatDelivery(request, current);
}

/** @internal Resolve the current observed view through the canonical Window mirror. */
export function sendCurrentWindowEvent(
  window: WindowRef,
  topic: string,
  payload: Uint8Array,
): Promise<void> {
  // Local channel validity is independent of the selected document's liveness.
  validateCompatTopic(topic);
  const session = connectedLink;
  const snapshot = session?.windowSource?.get(window);
  if (
    !session ||
    !hostReady ||
    !snapshot?.webview ||
    snapshot.host_destroyed ||
    !snapshot.document?.current
  )
    return Promise.reject(
      linkError("KELD-CORE-043", "Native document is no longer current."),
    );
  const webview = snapshot.webview,
    navigation = snapshot.document.generation;
  const current = (): boolean => {
    if (
      connectedLink !== session ||
      linkDead !== undefined ||
      !session.windowAdmissionOpen
    )
      return false;
    try {
      const observed = session.windowSource?.get(window);
      return (
        observed?.host_destroyed === false &&
        observed.webview === webview &&
        observed.document?.current === true &&
        observed.document.generation === navigation
      );
    } catch {
      return false;
    }
  };
  return session.callCompatDelivery(
    { variant: "DeliverToCurrentMain", webview, topic, payload },
    current,
  );
}

/** Internal cold preload entry: captures before any link attempt or user entry. */
export function preloadRuntimeProcessFacts(versions: unknown): Promise<void> {
  if (!runtimeProcessFactsSelected)
    return Promise.reject(
      linkError(
        "KELD-IPC-005",
        "Runtime facts require trusted Host launch selection.",
      ),
    );
  if (linkPromise !== undefined || runtimeInitPayload !== undefined)
    return Promise.reject(
      linkError(
        "KELD-IPC-005",
        "Runtime facts must precede the role's one link attempt.",
      ),
    );
  runtimeInitPayload = encodeRuntimeProcessInit(
    snapshotRuntimeProcessFacts(versions),
  );
  return ensureLink().then(() => undefined);
}

/**
 * Host-owned entry graph for runtimes where CLI --preload and application
 * entry do not share the same module cache. A previously verified loader is
 * supplied by the Host's admitted boot path, never read from mutable argv or
 * environment. The real Init ACK and subscriptions must finish before user
 * modules are evaluated, and both phases use this module's one app instance.
 *
 * This introduces no alternate link or permission source: the original
 * trusted launch define, Host-minted endpoint and WorkerLink remain mandatory.
 */
export async function bootHostSelectedEntry(
  loadVerifiedEntry: () => Promise<unknown>,
): Promise<void> {
  if (!isMainThread || parentPort !== null)
    throw linkError(
      "KELD-IPC-005",
      "Host-selected runtime entry must execute in the role main thread.",
    );
  if (typeof loadVerifiedEntry !== "function")
    throw linkError(
      "KELD-IPC-005",
      "Host-selected runtime entry requires a verified loader function.",
    );
  await preloadRuntimeProcessFacts(process.versions);
  await loadVerifiedEntry();
}

export type Unsubscribe = () => void;

export interface AppLifecycle {
  whenReady(): Promise<void>;
  isReady(): boolean;
  onLastWindowClosed(listener: () => void): Unsubscribe;
  quit(): Promise<void>;
}

type ReadyWaiter = {
  resolve: () => void;
  reject: (err: Error) => void;
};

let hostReady = false;
let nativeReadyQueued = false;

/** An authenticated raw Host Ready has arrived, even before public Ready. */
export function hasObservedHostReady(): boolean {
  return hostReady || nativeReadyQueued;
}
let linkDead: Error | undefined;
let readyWaiters: ReadyWaiter[] = [];
/**
 * The role's one link attempt (GH-527 §4.2: a realm opens one link). Never
 * reset: a failed connect, or a link that died before Ready, stays the answer,
 * so every later `whenReady` or `quit` rethrows that same typed error instead
 * of retrying into `KELD-IPC-005`.
 */
let linkPromise: Promise<LifecycleLink> | undefined;
let connectedLink: LifecycleLink | undefined;

let nextListenerId = 1;
const lastWindowClosedListeners = stateMap<number, () => void>();
type OriginalFinish = Extract<
  WindowCarrierEvent,
  { variant: "NavigationFinished" | "NavigationFinishedUnitPinchV1" }
>;
type ObservedWindowFact = WindowEvent | OriginalFinish;
const windowFactListeners = new Set<(fact: ObservedWindowFact) => void>();
const deliveredWindowCloses = new WindowCloseReceipts();
const readyWindowCatchUps = new Set<() => void>();

function onWindowFact(fact: ObservedWindowFact): void {
  const originalFinish =
    fact.variant === "NavigationFinished" ||
    fact.variant === "NavigationFinishedUnitPinchV1";
  if (!originalFinish) deliveredWindowCloses.observe(fact);
  for (const listener of [...windowFactListeners]) {
    // A listener may synchronously retire the link before the next dispatch.
    // Never forward an original document fact from a dead or unready session.
    if (
      originalFinish &&
      (!hostReady ||
        linkDead !== undefined ||
        !connectedLink?.windowAdmissionOpen)
    )
      return;
    try {
      listener(fact);
    } catch (error) {
      // One application's event callback cannot stop later Host facts.
      // Even console.error can be replaced by app code: its failure cannot
      // escape the authenticated WorkerLink drain and kill the Bun role.
      try {
        console.error("KELD window listener error:", error);
      } catch {
        // Diagnostic delivery has no Host authority or lifecycle effect.
      }
    }
  }
}

/** Internal read of the selected role's already-applied desktop facts. */
export function getDesktopSnapshot(): DesktopSnapshot {
  if (linkDead) throw linkDead;
  if (
    !windowsDesktopSnapshotSelected ||
    !hostReady ||
    !connectedLink?.windowSource
  )
    throw linkError(
      "KELD-CORE-040",
      "Desktop facts require selected Host Ready and desktop replay.",
    );
  const snapshot = connectedLink.windowSource.desktop();
  if (snapshot === undefined)
    throw linkError(
      "KELD-CORE-049",
      "The native desktop snapshot is unavailable. Correct the Host display or appearance capture and relaunch.",
    );
  return snapshot;
}

/** Only delivered Host close records, never merely mirror-applied frames. */
export function getDispatchedPendingWindowCloses(): ReturnType<
  WindowCloseReceipts["pending"]
> {
  return hostReady ? deliveredWindowCloses.pending() : [];
}
function onHostReady(): void {
  if (hostReady || nativeReadyQueued || linkDead) return;
  nativeReadyQueued = true;
  // The canonical WorkerLink can drain Ready followed by Bounds/Focus in one
  // synchronous task. Delay only *public* Ready publication by one microtask,
  // never its genuine Host Init source: these later facts remain pre-Ready and
  // cannot flush a recovered close before application whenReady continuations.
  // WindowSource applies every record in-order in the existing bounded ring;
  // no extra fact queue, timer/polling, or second dispatch authority is added.
  queueMicrotask(() => {
    nativeReadyQueued = false;
    if (hostReady || linkDead) return;
    if (windowsDesktopSnapshotSelected) {
      const failure = connectedLink
        ? connectedLink.desktopReadyFailure()
        : linkError("KELD-IPC-005", "Selected desktop Ready has no Host link.");
      if (failure !== undefined) {
        connectedLink?.close();
        failReadyWaiters(failure);
        return;
      }
    }
    hostReady = true;
    const waiters = readyWaiters;
    readyWaiters = [];
    for (const waiter of waiters) waiter.resolve();
    // Late Electron imports get a one-shot authenticated mirror catch-up.
    for (const catchUp of [...readyWindowCatchUps]) {
      setImmediate(() => safelyCatchUpWindow(catchUp));
    }
  });
}

function safelyCatchUpWindow(catchUp: () => void): void {
  if (!hostReady || linkDead !== undefined) return;
  try {
    catchUp();
  } catch (error) {
    try {
      console.error("KELD authenticated window catch-up failed:", error);
    } catch {
      // User logging must never crash the source/Host lifecycle.
    }
  }
}

function onLastWindowClosed(): void {
  const snapshot = stateMapValues(lastWindowClosedListeners);
  for (let index = 0; index < snapshot.length; index += 1) {
    const listener = snapshot[index]!;
    try {
      listener();
    } catch {
      // Host events share the app-link read loop; isolate user callbacks.
    }
  }
}
function failReadyWaiters(err: Error): void {
  originalCompatDispatcher = undefined;
  linkDead = err;
  const waiters = readyWaiters;
  readyWaiters = [];
  for (const waiter of waiters) {
    try {
      waiter.reject(err);
    } catch {
      // One waiter must not prevent the session from being retired.
    }
  }
}

function ignoreIfUnawaited(promise: Promise<unknown>): void {
  void promise.catch(() => {});
}

function ensureLink(): Promise<LifecycleLink> {
  if (linkPromise) return linkPromise;
  const envLink = process.env.KELD_APP_LINK;
  if (!envLink) {
    return Promise.reject(
      new Error(
        "KELD-IPC-007: KELD_APP_LINK is unset. Run under a Keld host so the host mints <endpoint>#<64 hex chars>.",
      ),
    );
  }
  linkPromise = LifecycleLink.connect(
    envLink,
    {
      onReady: onHostReady,
      onLastWindowClosed,
      onConnected: (session) => {
        connectedLink = session;
      },
      onWindowFact,
      onOriginalFinish: onWindowFact,
      onApplicationCall: dispatchApplicationCall,
      onLinkDead: failReadyWaiters,
    },
    runtimeInitPayload,
    originalCompatDispatcher,
  ).catch((err: unknown) => {
    // The first connect failure is sticky: its typed error answers every
    // later `whenReady` and `quit`.
    originalCompatDispatcher = undefined;
    if (err instanceof Error) linkDead ??= err;
    throw err;
  });
  ignoreIfUnawaited(linkPromise);
  return linkPromise;
}
/** The typed close a `whenReady` still waiting sees once a Quit closed the link. */
function closedByQuit(): Error {
  return Object.assign(
    new Error(
      "KELD-IPC-022: the app quit before the host was ready; the role's link is closed",
    ),
    { code: "KELD-IPC-022" },
  );
}

function sendQuit(): Promise<void> {
  // The already-Ready role owns one connected LifecycleLink. Close its public
  // admission *synchronously* before returning from app.quit(). Waiting on a
  // resolved `ensureLink().then(...)` inserts a microtask in which app code
  // can create a fresh BrowserWindow after a zero-window Quit preflight and
  // before the role's terminal link actually closes. That discards the new
  // window without its close/veto listener (real Mac RED oracle). Pre-Ready
  // and not-yet-connected roles retain the existing lazy single-link path.
  const requested =
    hostReady && connectedLink
      ? connectedLink.quit()
      : ensureLink().then((link) => link.quit());
  const done = requested.finally(() => {
    originalCompatDispatcher = undefined;
    // The Quit closed the link, which suppresses onLinkDead: a whenReady
    // still waiting can never see Ready, so it rejects with the close.
    if (!hostReady && linkDead === undefined) failReadyWaiters(closedByQuit());
  });
  ignoreIfUnawaited(done);
  return done;
}

export const app: AppLifecycle = {
  whenReady(): Promise<void> {
    if (hostReady) return Promise.resolve();
    const ready = ensureLink().then(() => {
      if (hostReady) return;
      if (linkDead) return Promise.reject(linkDead);
      return new Promise<void>((resolve, reject) => {
        if (hostReady) {
          resolve();
          return;
        }
        if (linkDead) {
          reject(linkDead);
          return;
        }
        readyWaiters.push({ resolve, reject });
      });
    });
    ignoreIfUnawaited(ready);
    return ready;
  },
  isReady(): boolean {
    return hostReady;
  },

  onLastWindowClosed(listener: () => void): Unsubscribe {
    const id = nextListenerId;
    nextListenerId += 1;
    stateMapSet(lastWindowClosedListeners, id, listener);
    let active = true;
    return () => {
      if (!active) return;
      active = false;
      stateMapDelete(lastWindowClosedListeners, id);
    };
  },

  quit(): Promise<void> {
    return sendQuit();
  },
};

/** The same host-confirmed mirror exposed as a read-only facade snapshot. */
export function getWindowSnapshot(ref: WindowRef): WindowSnapshot | undefined {
  if (!hostReady) return undefined;
  return connectedLink?.windowSource?.get(ref);
}

/** Returns host identities, never locally allocated BrowserWindow ids. */
export function getWindowSnapshots(): readonly WindowSnapshot[] {
  if (!hostReady) return [];
  return connectedLink?.windowSource?.all() ?? [];
}

/**
 * A blocking native Destroy may return with authenticated LastWindowClosed
 * already applied, but its user listener still parked in WorkerLink's ring.
 * Publish that Host milestone only after the JS window emitted `closed`,
 * never inside the transport state applier or from a guessed window count.
 */
export function flushAppliedLastWindowClosedAfterDestroy(): void {
  const session = connectedLink;
  if (!session) return;
  if (session.consumeAppliedLastWindowClosed()) onLastWindowClosed();
}

/** Observe window facts only after their state was applied by the one WorkerLink. */
export function onWindowFactApplied(
  listener: (fact: ObservedWindowFact) => void,
  onReadyCatchUp?: () => void,
): Unsubscribe {
  windowFactListeners.add(listener);
  if (onReadyCatchUp) {
    readyWindowCatchUps.add(onReadyCatchUp);
    if (hostReady) setImmediate(() => safelyCatchUpWindow(onReadyCatchUp));
  }
  return () => {
    windowFactListeners.delete(listener);
    if (onReadyCatchUp) readyWindowCatchUps.delete(onReadyCatchUp);
  };
}

/** @internal Only the admitted original Windows launch may expose this acknowledgement. */
export function isWindowsOriginalUnitPinchSelected(): boolean {
  return windowsOriginalDevelopmentSelected && hostLaunchFacts?.schema === 8;
}

/** @internal Recheck the exact currently dispatched native qualification. */
export function isCurrentUnitPinchFinish(
  fact: Extract<OriginalFinish, { variant: "NavigationFinishedUnitPinchV1" }>,
): boolean {
  if (linkDead !== undefined) throw linkDead;
  return (
    isWindowsOriginalUnitPinchSelected() &&
    hostReady &&
    connectedLink?.windowAdmissionOpen === true &&
    connectedLink.windowSource?.isDispatchingUnitPinch(fact) === true
  );
}

/** Host-minted synchronous Create / Destroy, unavailable until the full Ready barrier. */
export function invokeWindowBlocking(request: WindowRequest): WindowResponse {
  if (!hostReady || !connectedLink?.windowSource) {
    throw linkError(
      "KELD-CORE-040",
      "native window access requires Host Ready and accepted replay",
    );
  }
  const session = connectedLink;
  const frozenRequest = snapshotHostCloseVerdict(request);
  const response = session.callWindowBlocking(frozenRequest);
  acceptHostCloseReply(frozenRequest, response, session);
  return response;
}

/** Copy the exact pair/sequence/verdict sent before a mutable caller can act. */
function snapshotHostCloseVerdict(request: WindowRequest): WindowRequest {
  if (request.variant !== "CloseReply") return request;
  const { id, incarnation } = request.window;
  const close_seq = request.close_seq;
  const verdict = request.verdict;
  return Object.freeze({
    variant: "CloseReply" as const,
    window: Object.freeze({ id, incarnation }),
    close_seq,
    verdict,
  });
}

/** Host reply, not a locally requested verdict, is the only clearing oracle. */
function acceptHostCloseReply(
  request: WindowRequest,
  response: WindowResponse,
  session: LifecycleLink,
): void {
  if (request.variant !== "CloseReply" || response.variant !== "ReplyApplied")
    return;
  if (
    session.windowSource?.acceptHostCloseReply(
      request.window,
      request.close_seq,
    )
  )
    deliveredWindowCloses.acceptHostCloseReply(
      request.window,
      request.close_seq,
    );
}

/** Asynchronous setters and close verdicts do not block the application's event loop. */
export function invokeWindow(request: WindowRequest): Promise<WindowResponse> {
  if (!hostReady || !connectedLink?.windowSource) {
    return Promise.reject(
      linkError(
        "KELD-CORE-040",
        "native window access requires Host Ready and accepted replay",
      ),
    );
  }
  const session = connectedLink;
  const frozenRequest = snapshotHostCloseVerdict(request);
  return session.callWindow(frozenRequest).then((response) => {
    acceptHostCloseReply(frozenRequest, response, session);
    return response;
  });
}

/** Package-private FS invocation; public exports expose only typed read/write. */
export async function invokeFs(payload: Uint8Array): Promise<Uint8Array> {
  await app.whenReady();
  const link = await ensureLink();
  return link.callFs(payload);
}

/** Package-private auth invocation on the existing role singleton link. */
export async function invokeAuth(
  payload: Uint8Array,
  deadlineMs: number,
): Promise<Uint8Array> {
  await app.whenReady();
  const link = await ensureLink();
  return link.callAuth(payload, deadlineMs);
}

/** Consume the existing Ready session synchronously without connecting. */
export function invokeMessageDialogBlocking(
  parent: WindowRef | null,
  options: MessageOptions,
): DialogReplyV1 {
  if (linkDead !== undefined) throw linkDead;
  const session = connectedLink;
  if (!hostReady || session === undefined) {
    throw linkError(
      "KELD-CORE-040",
      "native message dialog requires Host Ready on the existing app link",
    );
  }
  return session.callMessageDialogBlocking(parent, options);
}

/** Native Message request over the already-connected, authenticated app link.
 * Nonces and both call correlations belong to LifecycleLink/WorkerLink, not
 * Electron or a second socket; the Host decides actual native authority. */
export async function invokeMessageDialog(
  parent: WindowRef | null,
  options: MessageOptions,
): Promise<DialogReplyV1> {
  await app.whenReady();
  const link = await ensureLink();
  return link.callMessageDialog(parent, options);
}

/** Path-only native file chooser over the same verified lifecycle app-link.
 * The Host, not the Electron adapter, grants/denies the actual OS panel. */
export async function invokeFileDialog(
  variant: "Open" | "Save",
  parent: WindowRef | null,
  options: OpenDialogOptions | SaveDialogOptions,
): Promise<DialogReplyV1> {
  await app.whenReady();
  const link = await ensureLink();
  return link.callFileDialog(variant, parent, options);
}
