// The Host-owned API evaluates before user code and before the late Electron
// facade. Capture the browser-safe endpoint codec's native collection probes
// here, while Map and WeakMap are still the trusted runtime intrinsics. The
// later facade import must reuse this exact module, not trust mutated globals.
import "@keld/kipc/endpoint-value-codec";
import type { MenuInstallReceipt, MenuRequestV1 } from "./menu.generated.ts";
import { isMainThread, parentPort } from "node:worker_threads";
/**
 * Backend-independent application lifecycle over the canonical app-link.
 *
 * This package owns the singleton lifecycle session. Compatibility layers
 * such as @keld/electron delegate to this object instead of opening another
 * socket or reader.
 */
import { dispatchApplicationCall } from "./channels.ts";
import { LifecycleLink } from "./link.ts";
import type {
  DialogReplyV1,
  MessageOptions,
  OpenDialogOptions,
  SaveDialogOptions,
} from "./dialog.generated.ts";
import {
  DEFAULT_RING_BYTES,
  DEFAULT_RING_RECORDS,
  hostLaunchFacts,
  linkError,
  nativeFacadeBootSelected,
  runtimeProcessFactsSelected,
  stateFreeze,
  stateMap,
  stateMapClear,
  stateMapDelete,
  stateMapGet,
  stateMapSet,
  stateMapSize,
  stateMapValues,
  stateOwnData,
} from "@keld/kipc";
import { WindowCloseReceipts } from "./window-close-receipts.ts";
import { DialogFocusHold } from "./dialog-focus-hold.ts";
import {
  type CompatControlRequest,
  encodeCompatControlRequest,
} from "@keld/kipc/compat-control";

import {
  encodeRuntimeProcessInit,
  snapshotRuntimeProcessFacts,
} from "@keld/kipc/runtime-process-facts";
import type {
  AppLifecycle,
  OriginalWindowQuitScope,
  Unsubscribe,
} from "./types/app.ts";
import type { CompatConsumer } from "./types/compat-source.ts";
import type { DesktopSnapshot, WindowSnapshot } from "./types/window.ts";
import type {
  WindowEvent,
  WindowRef,
  WindowRequest,
  WindowResponse,
} from "./types/wire.ts";
export type { DesktopSnapshot } from "./types/window.ts";
export type { OriginalWindowQuitScope } from "./types/app.ts";
// The Host-selected preload evaluates this module before any application code.
// Do not consult a replaceable global when committing public Ready after the
// remaining authenticated WorkerLink records in the current task.
const intrinsicQueueMicrotask = queueMicrotask;
const intrinsicSetImmediate = setImmediate;
let runtimeInitPayload: Uint8Array | undefined;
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

let compatConsumer: CompatConsumer | undefined;
/** Internal facade registration; no connection, sender or permission is created. */
export function registerCompatMainConsumer(consumer: CompatConsumer): void {
  if (compatConsumer !== undefined)
    throw linkError(
      "KELD-IPC-005",
      "compat main consumer is already registered",
    );
  compatConsumer = consumer;
}
/** Recheck the captured original target after the existing link's async readiness. */
export function sendCompatRequest(
  request: CompatControlRequest,
  current: () => boolean,
): Promise<void> {
  // Synchronous snapshot/refusal is preserved before any async link readiness.
  const payload = encodeCompatControlRequest(request);
  if (!current()) return Promise.resolve();
  const send = (link: LifecycleLink): Promise<void> =>
    current()
      ? link.callCompat(request, current, payload).then(() => undefined)
      : Promise.resolve();
  return connectedLink ? send(connectedLink) : ensureLink().then(send);
}

/** @internal Main-to-renderer send using only a native-observed current view.
 * This is the same link and final Host Guard as original IPC replies; unlike
 * event.reply, it selects the *current* window document at call admission.
 */
export function sendCurrentWindowEvent(
  window: Readonly<WindowRef>,
  topic: string,
  payload: Uint8Array,
): Promise<void> {
  const session = connectedLink;
  if (
    !nativeFacadeBootSelected ||
    !runtimeProcessFactsSelected ||
    !hostReady ||
    linkDead !== undefined ||
    !session?.windowAdmissionOpen
  ) {
    throw linkError(
      "KELD-CORE-043",
      "authenticated main-to-renderer window route unavailable",
    );
  }
  const current = (): boolean =>
    connectedLink === session &&
    hostReady &&
    linkDead === undefined &&
    session.windowAdmissionOpen;
  return session.sendToCurrentWindow(window, topic, payload, current);
}

/**
 * Desktop S1 is read-only native display/appearance data, not a Guard grant.
 * Retain the established development lane; separately admit only the actual
 * Host-authenticated installed-original schema-7 facade with its closed,
 * verified original resource policy. Generic schema 6, renderer and missing
 * facts cannot select a desktop mirror or invent display/appearance values.
 */
const desktopS1Selected =
  nativeFacadeBootSelected &&
  (hostLaunchFacts?.kind === "development" ||
    (hostLaunchFacts?.schema === 7 &&
      hostLaunchFacts.kind === "local-development" &&
      hostLaunchFacts.originalResourcePolicy.contract ===
        "gh473-original-editor-offline/v1"));

/** Shared scope for the facade's first-read refusal and public Ready commit. */
export function isDesktopS1Selected(): boolean {
  return desktopS1Selected;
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
let rawReadySession: LifecycleLink | undefined;
type NativeIntent =
  | { kind: "quit-requested" | "reopen-requested" }
  | { kind: "open-file-requested"; path: string };
type NativeDataIntent = Exclude<NativeIntent, { kind: "quit-requested" }>;
type PendingNativeIntent = {
  id: number;
  bytes: number;
  intent: NativeDataIntent;
};
// One bounded owner from authenticated raw Ready through replay and actual
// initial consumer enrollment. Public Ready alone is NOT evidence that an
// asynchronously evaluated original main has installed its listeners.
const pendingNativeIntents = stateMap<number, PendingNativeIntent>();
let pendingNativeSession: LifecycleLink | undefined;
let pendingNativeBytes = 0;
let pendingNativeQuitAt: number | undefined;
let pendingNativeNextId = 0;
let pendingNativeReopenCount = 0;
let pendingNativeOpenFileCount = 0;
let nativeIntentDeliveryReady = false;
let nativeIntentFlushScheduled = false;
let nativeIntentFlushing = false;
let nativeReopenEnrolled = false;
let nativeOpenFileEnrolled = false;

function clearPendingNativeIntents(): void {
  stateMapClear(pendingNativeIntents);
  pendingNativeSession = undefined;
  pendingNativeBytes = 0;
  pendingNativeQuitAt = undefined;
  pendingNativeNextId = 0;
  pendingNativeReopenCount = 0;
  pendingNativeOpenFileCount = 0;
}

let nextListenerId = 1;
type ObservedLifecycleEvent =
  "last-window-closed" | "quit-requested" | "reopen-requested";
const lifecycleListeners = stateMap<
  number,
  { event: ObservedLifecycleEvent; listener: () => void }
>();
const nativeOpenFileListeners = stateMap<number, (path: string) => void>();
const windowFactListeners = new Set<(fact: WindowEvent) => void>();
const deliveredWindowCloses = new WindowCloseReceipts();
const dialogFocusHold = new DialogFocusHold((window) => {
  const snapshot = getWindowSnapshot(window);
  return snapshot?.state.focused === true && !snapshot.host_destroyed;
});
const readyWindowCatchUps = new Set<() => void>();

function onWindowFact(fact: WindowEvent): void {
  deliveredWindowCloses.observe(fact);
  if (dialogFocusHold.hold(fact)) return;
  dispatchWindowFact(fact);
}

function dispatchWindowFact(fact: WindowEvent): void {
  for (const listener of [...windowFactListeners]) {
    try {
      listener(fact);
    } catch (error) {
      // One application's event callback cannot stop later Host facts.
      reportListenerError("KELD window listener error:", error);
    }
  }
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
  intrinsicQueueMicrotask(() => {
    nativeReadyQueued = false;
    if (hostReady || linkDead) return;
    if (desktopS1Selected) {
      let failure: Error | undefined;
      try {
        if (!connectedLink?.windowSource) {
          failure = linkError(
            "KELD-CORE-045",
            "The native window subscription has no admitted mirror source.",
          );
        } else if (!connectedLink.windowSource.desktop()) {
          failure = linkError(
            "KELD-CORE-049",
            "The native desktop snapshot is unavailable. Correct the Host display/appearance capture and relaunch.",
          );
        }
      } catch (error) {
        failure =
          error instanceof Error
            ? error
            : linkError("KELD-IPC-005", "desktop mirror has ended");
      }
      if (failure) {
        // Failure belongs to the same generation and is terminal. A later
        // valid capture cannot revive its earlier public Ready promise.
        failReadyWaiters(failure);
        connectedLink?.close();
        return;
      }
    }
    hostReady = true;
    const waiters = readyWaiters;
    readyWaiters = [];
    for (const waiter of waiters) waiter.resolve();
    scheduleNativeIntentFlush();
    // Late Electron imports get a one-shot authenticated mirror catch-up.
    for (const catchUp of [...readyWindowCatchUps]) {
      setImmediate(() => safelyCatchUpWindow(catchUp));
    }
  });
}

function hasNativeIntentConsumer(kind: NativeIntent["kind"]): boolean {
  if (kind === "open-file-requested")
    return stateMapSize(nativeOpenFileListeners) !== 0;
  const listeners = stateMapValues(lifecycleListeners);
  for (let index = 0; index < listeners.length; index += 1)
    if (listeners[index]!.event === kind) return true;
  return false;
}

function hasEligiblePendingNativeIntent(): boolean {
  return (
    (pendingNativeQuitAt !== undefined &&
      hasNativeIntentConsumer("quit-requested")) ||
    (pendingNativeReopenCount !== 0 &&
      hasNativeIntentConsumer("reopen-requested")) ||
    (pendingNativeOpenFileCount !== 0 &&
      hasNativeIntentConsumer("open-file-requested"))
  );
}

function scheduleNativeIntentFlush(): void {
  if (
    !hostReady ||
    linkDead !== undefined ||
    nativeIntentFlushScheduled ||
    nativeIntentFlushing ||
    (nativeIntentDeliveryReady && !hasEligiblePendingNativeIntent())
  )
    return;
  nativeIntentFlushScheduled = true;
  // This task only avoids reentrant listener registration and orders Ready
  // continuations. It is not a clock-based startup enrollment deadline.
  intrinsicSetImmediate(flushNativeIntents);
}

function flushNativeIntents(): void {
  nativeIntentFlushScheduled = false;
  if (!hostReady || linkDead !== undefined) {
    clearPendingNativeIntents();
    return;
  }
  nativeIntentDeliveryReady = true;
  const session = pendingNativeSession;
  if (!session) return;
  // A kind that starts without a consumer, or whose earlier retained record
  // cannot be delivered, remains blocked for this entire pass. Re-enrollment
  // inside another callback must not allow a later record to overtake it.
  // Independent kinds and the cancelable Quit control can still make progress.
  let reopenBlocked = !hasNativeIntentConsumer("reopen-requested");
  let openFileBlocked = !hasNativeIntentConsumer("open-file-requested");
  const quitEligibleAtStart = hasNativeIntentConsumer("quit-requested");
  nativeIntentFlushing = true;
  try {
    const pending = stateMapValues(pendingNativeIntents);
    let quitAt = pendingNativeQuitAt;
    const dispatchQuit = (): boolean => {
      if (
        quitAt === undefined ||
        !quitEligibleAtStart ||
        !hasNativeIntentConsumer("quit-requested")
      )
        return false;
      pendingNativeQuitAt = undefined;
      quitAt = undefined;
      dispatchNativeIntent(session, { kind: "quit-requested" });
      return true;
    };
    for (let index = 0; index < pending.length; index += 1) {
      if (currentOriginalWindowSession() !== session) {
        clearPendingNativeIntents();
        return;
      }
      const record = pending[index]!;
      if (stateMapGet(pendingNativeIntents, record.id) !== record) continue;
      if (quitAt !== undefined && quitAt < record.id) {
        dispatchQuit();
        if (currentOriginalWindowSession() !== session) {
          clearPendingNativeIntents();
          return;
        }
      }
      const intent = record.intent;
      // Optional data event kinds have independent consumers. Preserve order
      // within each kind, but do not let an absent file-open consumer starve
      // an enrolled reopen consumer (or vice versa).
      const blocked =
        intent.kind === "reopen-requested" ? reopenBlocked : openFileBlocked;
      if (blocked || !hasNativeIntentConsumer(intent.kind)) {
        if (intent.kind === "reopen-requested") reopenBlocked = true;
        else openFileBlocked = true;
        continue;
      }
      stateMapDelete(pendingNativeIntents, record.id);
      pendingNativeBytes -= record.bytes;
      if (intent.kind === "reopen-requested") pendingNativeReopenCount -= 1;
      else pendingNativeOpenFileCount -= 1;
      dispatchNativeIntent(session, intent);
    }
    dispatchQuit();
    if (
      currentOriginalWindowSession() !== session ||
      (stateMapSize(pendingNativeIntents) === 0 &&
        pendingNativeQuitAt === undefined)
    )
      clearPendingNativeIntents();
  } finally {
    nativeIntentFlushing = false;
  }
  // A reentrant arrival/registration may make the retained head eligible.
  // An unregistered consumer leaves the queue parked with no polling.
  scheduleNativeIntentFlush();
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

function dispatchObservedLifecycle(
  event: ObservedLifecycleEvent,
  current?: () => boolean,
): void {
  const snapshot = stateMapValues(lifecycleListeners);
  for (let index = 0; index < snapshot.length; index += 1) {
    const observed = snapshot[index]!;
    if (observed.event !== event) continue;
    if (current && !current()) return;
    try {
      observed.listener();
    } catch (error) {
      // Host events share the app-link read loop; isolate user callbacks.
      reportListenerError("KELD application listener error:", error);
    }
  }
}
/** Even console.error can be replaced by app code: its failure cannot escape
 * the authenticated WorkerLink drain and kill the Bun role. */
function reportListenerError(message: string, error: unknown): void {
  try {
    console.error(message, error);
  } catch {
    // Diagnostic delivery has no Host authority or lifecycle effect.
  }
}
function onLastWindowClosed(): void {
  dispatchObservedLifecycle("last-window-closed");
}
function receiveNativeIntent(
  session: LifecycleLink,
  intent: NativeIntent,
): void {
  if (
    currentOriginalWindowSession(
      hostReady || nativeReadyQueued || rawReadySession === session,
    ) !== session
  )
    return;
  // Coalesce at admission, before any direct delivery can drain and consume
  // the pending slot. A duplicate that arrived while this Quit was pending
  // must not become a second attempt just because the drain completes a veto.
  // A distinct arrival after consumption still gets the usual fresh attempt.
  if (
    intent.kind === "quit-requested" &&
    pendingNativeSession === session &&
    pendingNativeQuitAt !== undefined
  ) {
    scheduleNativeIntentFlush();
    return;
  }
  const hasConsumer = hasNativeIntentConsumer(intent.kind);
  const enrolled =
    intent.kind === "reopen-requested"
      ? nativeReopenEnrolled
      : intent.kind === "open-file-requested"
        ? nativeOpenFileEnrolled
        : false;
  // Enrollment belongs to this kind, not to the shared retention map.
  // Drop new absent-listener data without touching records already retained.
  if (enrolled && !hasConsumer) return;
  if (nativeIntentDeliveryReady && !nativeIntentFlushing && hasConsumer) {
    // A live consumer must not be charged to an unrelated parked optional
    // backlog. Drain every older *eligible* callback first (including the
    // separately admitted Quit control), then deliver this new event directly.
    // Each pass is finite: it removes at least one currently eligible record;
    // listener enrollment created by a callback becomes eligible next pass.
    while (hasEligiblePendingNativeIntent()) {
      flushNativeIntents();
      if (currentOriginalWindowSession() !== session) return;
    }
    if (hasNativeIntentConsumer(intent.kind)) {
      dispatchNativeIntent(session, intent);
      return;
    }
    // A callback may have removed this kind's last consumer while draining
    // older work. Once enrolled, ordinary absent-listener events are not
    // replayed on a later re-enrollment.
    if (enrolled) return;
  }
  {
    // Reopen/file-open share bounded optional-data budgets. Quit has one
    // separately bounded coalesced control slot so a legally full data queue
    // cannot suppress the first cancelable native Quit.
    if (pendingNativeSession !== session) clearPendingNativeIntents();
    if (pendingNativeNextId === 9_007_199_254_740_991) {
      failReadyWaiters(
        linkError("KELD-IPC-026", "native lifecycle intent ordinal exhausted"),
      );
      session.close();
      return;
    }
    if (intent.kind === "quit-requested") {
      if (pendingNativeQuitAt !== undefined) return;
      pendingNativeSession = session;
      pendingNativeQuitAt = pendingNativeNextId++;
      scheduleNativeIntentFlush();
      return;
    }
    const count = stateMapSize(pendingNativeIntents);
    // UTF-8 costs at most three bytes per UTF-16 code unit; include the
    // lifecycle tag and bounded postcard length/header allowance.
    const bytes =
      8 + (intent.kind === "open-file-requested" ? intent.path.length * 3 : 0);
    if (
      count >= DEFAULT_RING_RECORDS ||
      pendingNativeBytes + bytes > DEFAULT_RING_BYTES
    ) {
      // These are optional notices. An app that never listens for them must not
      // lose its session, and any open document, because they piled up.
      reportListenerError(
        "KELD-WV-015: a native notice was dropped because the app has not listened for the earlier ones:",
        intent.kind,
      );
      return;
    }
    pendingNativeSession = session;
    const id = pendingNativeNextId++;
    const record = { id, bytes, intent };
    stateMapSet(pendingNativeIntents, id, record);
    pendingNativeBytes += bytes;
    if (intent.kind === "reopen-requested") pendingNativeReopenCount += 1;
    else pendingNativeOpenFileCount += 1;
    scheduleNativeIntentFlush();
  }
}
function dispatchNativeIntent(
  session: LifecycleLink,
  intent: NativeIntent,
): void {
  const current = () =>
    connectedLink === session && currentOriginalWindowSession() === session;
  if (intent.kind !== "open-file-requested") {
    dispatchObservedLifecycle(intent.kind, current);
    return;
  }
  const listeners = stateMapValues(nativeOpenFileListeners);
  for (let index = 0; index < listeners.length; index += 1) {
    if (!current()) return;
    try {
      listeners[index]!(intent.path);
    } catch {
      /* isolate app callbacks */
    }
  }
}
function onHostQuitRequested(session: LifecycleLink): void {
  receiveNativeIntent(session, { kind: "quit-requested" });
}
function onHostReopenRequested(session: LifecycleLink): void {
  receiveNativeIntent(session, { kind: "reopen-requested" });
}
function onHostOpenFileRequested(session: LifecycleLink, path: string): void {
  receiveNativeIntent(session, { kind: "open-file-requested", path });
}
/** @internal Actual Host original-app reopen intent. */
export function onNativeReopenRequested(listener: () => void): Unsubscribe {
  nativeReopenEnrolled = true;
  const unsubscribe = observeLifecycle("reopen-requested", listener);
  scheduleNativeIntentFlush();
  return unsubscribe;
}
/** @internal Actual Host local file-open intent, not a filesystem grant. */
export function onNativeOpenFileRequested(
  listener: (path: string) => void,
): Unsubscribe {
  const id = nextListenerId;
  nextListenerId += 1;
  stateMapSet(nativeOpenFileListeners, id, listener);
  nativeOpenFileEnrolled = true;
  scheduleNativeIntentFlush();
  return () => {
    stateMapDelete(nativeOpenFileListeners, id);
  };
}
function observeLifecycle(
  event: ObservedLifecycleEvent,
  listener: () => void,
): Unsubscribe {
  const id = nextListenerId;
  nextListenerId += 1;
  stateMapSet(lifecycleListeners, id, { event, listener });
  let active = true;
  return () => {
    if (!active) return;
    active = false;
    stateMapDelete(lifecycleListeners, id);
  };
}
/** @internal Framework observer on the existing lifecycle owner; not menu authority. */
export function onNativeQuitRequested(listener: () => void): Unsubscribe {
  const unsubscribe = observeLifecycle("quit-requested", listener);
  scheduleNativeIntentFlush();
  return unsubscribe;
}
function failReadyWaiters(err: Error): void {
  clearPendingNativeIntents();
  rawReadySession = undefined;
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
      linkError(
        "KELD-IPC-007",
        "KELD_APP_LINK is unset. Run under a Keld host so the host mints <endpoint>#<64 hex chars>.",
      ),
    );
  }
  linkPromise = LifecycleLink.connect(
    envLink,
    {
      onRawReady: (session) => {
        if (connectedLink === session && linkDead === undefined)
          rawReadySession = session;
      },
      onReady: onHostReady,
      onLastWindowClosed,
      onQuitRequested: onHostQuitRequested,
      onReopenRequested: onHostReopenRequested,
      onOpenFileRequested: onHostOpenFileRequested,
      onConnected: (session) => {
        connectedLink = session;
        if (rawReadySession !== session) rawReadySession = undefined;
        if (pendingNativeSession !== session) clearPendingNativeIntents();
      },
      onWindowFact,
      onApplicationCall: dispatchApplicationCall,
      onCompatEvent: (event, current) =>
        compatConsumer?.(event, current) ?? { variant: "NoListener" },
      onCompatError: (error) => {
        try {
          console.error("KELD compat link failed:", error);
        } catch {
          /* diagnostic only */
        }
      },
      onLinkDead: failReadyWaiters,
    },
    runtimeInitPayload,
  ).catch((err: unknown) => {
    // The first connect failure is sticky: its typed error answers every
    // later `whenReady` and `quit`.
    if (err instanceof Error && linkDead === undefined) failReadyWaiters(err);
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
  clearPendingNativeIntents();
  const requested =
    hostReady && connectedLink
      ? connectedLink.quit()
      : ensureLink().then((link) => link.quit());
  const done = requested.finally(() => {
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
    return observeLifecycle("last-window-closed", listener);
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

/** Where this document's page last said it is, in a Host-qualified message. The
 * commit's URL goes stale when the page itself moves to a fragment. */
export function getWindowPageUrl(
  ref: WindowRef,
  generation: number,
): string | undefined {
  const seen = connectedLink?.captureCurrentWindowDocument(ref);
  return seen?.navigation === generation ? seen.url : undefined;
}

/** Returns host identities, never locally allocated BrowserWindow ids. */
export function getWindowSnapshots(): readonly WindowSnapshot[] {
  if (!hostReady) return [];
  return connectedLink?.windowSource?.all() ?? [];
}

/** Select existing original-runtime metadata plus the actual current native Source. */
function currentOriginalWindowSession(
  ready = hostReady,
): LifecycleLink | undefined {
  const session = connectedLink;
  if (
    !nativeFacadeBootSelected ||
    !runtimeProcessFactsSelected ||
    (hostLaunchFacts?.schema !== 5 && hostLaunchFacts?.schema !== 7) ||
    hostLaunchFacts.originalResourcePolicy === undefined ||
    !ready ||
    linkDead !== undefined ||
    !session?.windowAdmissionOpen
  )
    return undefined;
  if (!session.windowSource) return undefined;
  return session;
}

/** @internal Read-only observation of one actual finished original document.
 * Uses the existing qualified session and its Host mirror; no URL or grant mint. */
export function captureOriginalWindowRecoveryDocument(
  window: WindowRef,
): (() => boolean) | undefined {
  const session = currentOriginalWindowSession();
  const source = session?.windowSource;
  if (!session || !source) return undefined;
  const ref = stateFreeze({ id: window.id, incarnation: window.incarnation });
  let generation: number | undefined;
  try {
    generation = stateOwnData(source.get(ref), "document")?.generation;
  } catch {
    return undefined;
  }
  if (generation === undefined) return undefined;
  const binding = session.captureCurrentWindowDocument(ref);
  if (!binding || binding.navigation !== generation) return undefined;
  const current = (): boolean => {
    if (
      currentOriginalWindowSession() !== session ||
      session.windowSource !== source ||
      !binding.current()
    )
      return false;
    try {
      const snapshot = source.get(ref);
      const document = stateOwnData(snapshot, "document");
      return (
        snapshot !== undefined &&
        !snapshot.host_destroyed &&
        document?.current === true &&
        document.finished &&
        document.generation === generation
      );
    } catch {
      return false;
    }
  };
  return current() ? current : undefined;
}

/** Read-only scope for the same admitted original session and current window. */
export function captureOriginalWindowQuitScope(
  window: WindowRef,
): OriginalWindowQuitScope | undefined {
  const session = currentOriginalWindowSession();
  if (!session) return undefined;
  const source = session.windowSource;
  if (!source) return undefined;
  const ref = Object.freeze({ id: window.id, incarnation: window.incarnation });
  const live = (): WindowSnapshot | undefined => {
    if (
      connectedLink !== session ||
      linkDead !== undefined ||
      !session.windowAdmissionOpen
    )
      return undefined;
    try {
      const snapshot = source.get(ref);
      return snapshot?.host_destroyed === false ? snapshot : undefined;
    } catch {
      return undefined;
    }
  };
  // Only a new request needs the finished page. A close that was already asked for
  // stays this window's answer while its page reloads or goes away.
  const askable = (): boolean => {
    const document = stateOwnData(live(), "document");
    return document?.current === true && document.finished;
  };
  const isCurrentPending = (candidate: WindowRef, closeSeq: bigint): boolean =>
    candidate.id === ref.id &&
    candidate.incarnation === ref.incarnation &&
    live()?.pending_close === closeSeq;
  // Mirror application alone is insufficient: this existing owner records only
  // genuine already-dispatched Host facts and their acknowledged sequence.
  const dispatchedPendingClose = (): bigint | null => {
    const closeSeq = deliveredWindowCloses.open(ref);
    return closeSeq !== null && isCurrentPending(ref, closeSeq)
      ? closeSeq
      : null;
  };
  if (!askable() && dispatchedPendingClose() === null) return undefined;
  return {
    window: ref,
    isCurrentPending,
    dispatchedPendingClose,
    requestClose(): Promise<WindowResponse> {
      if (!askable())
        return Promise.reject(
          linkError(
            "KELD-CORE-043",
            "original Quit window scope retired before close admission",
          ),
        );
      return invokeWindow({ variant: "RequestClose", window: ref });
    },
    failAfterHandoff(error: Error): void {
      // First completion cannot be undone. Preserve its actual later cause and
      // fence the same original role/link instead of pretending that it succeeded.
      if (connectedLink === session) failReadyWaiters(error);
      session.retireWindowHandoffFailure(error);
      try {
        console.error(
          "KELD original Quit RequestClose failed after witnessed handoff; effect unknown; original role link retired:",
          error,
        );
      } catch {
        /* The actual link retirement above is independent of logging. */
      }
    },
  };
}

/** Current admitted desktop facts. Reads are local and issue zero app-link frames. */
export function getDesktopSnapshot(): DesktopSnapshot {
  if (linkDead) throw linkDead;
  if (!hostReady || !connectedLink?.windowSource)
    throw linkError(
      "KELD-CORE-040",
      "desktop facts require the admitted Host Ready and desktop replay barrier",
    );
  const facts = connectedLink.windowSource.desktop();
  if (!facts)
    throw linkError(
      "KELD-CORE-049",
      "The native desktop snapshot is unavailable. Correct the Host display/appearance capture and relaunch.",
    );
  return facts;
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
  listener: (fact: WindowEvent) => void,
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
  if (verdict === "Veto")
    deliveredWindowCloses.refuse({ id, incarnation }, close_seq);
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

/** Synchronous Message consumes the existing Ready session without connecting
 * or awaiting it. The link owners retain closed/Quit and terminal admission. */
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
  return dialogFocusHold.around(
    parent,
    link.callMessageDialog(parent, options),
    dispatchWindowFact,
  );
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
  return dialogFocusHold.around(
    parent,
    link.callFileDialog(variant, parent, options),
    dispatchWindowFact,
  );
}

/** One native application-menu installation over this role's existing link. */
export async function invokeMenuInstall(
  request: MenuRequestV1,
): Promise<MenuInstallReceipt> {
  await app.whenReady();
  const link = await ensureLink();
  return link.callMenu(request);
}
