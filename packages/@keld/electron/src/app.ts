/**
 * Electron app compatibility facade over @keld/api (KEL-72 / KEL-142).
 *
 * Generic lifecycle/session ownership lives in @keld/api. This file owns only
 * Electron event names, listener behavior, the default quit on
 * window-all-closed when no user listener is registered, and the Electron
 * member names of the GH-452 session facts (`./app-session-facts.ts` owns their
 * fail-closed contract).
 */
import {
  app as apiApp,
  captureOriginalWindowQuitScope,
  type OriginalWindowQuitScope,
  getWindowSnapshots,
  hasObservedHostReady,
  onWindowFactApplied,
  onNativeQuitRequested,
} from "@keld/api/internal/app";

import {
  nativeFacadeBootSelected,
  linkError,
  stateApply,
  stateDefineProperty,
  stateMap,
  stateMapDelete,
  stateMapGet,
  stateMapSet,
} from "@keld/kipc";

import {
  defineSessionFactAccessors,
  readSingleInstanceVerdict,
  readSessionFact,
  readSessionPath,
} from "./app-session-facts.ts";

import { UnsupportedMemberError } from "./unsupported.ts";
import type { WindowRef } from "@keld/api/internal/window-codec";

type AppListener = (...args: never[]) => void;

const listeners = stateMap<string, AppListener[]>();
// The canonical Host-preloaded transport captures the launch selection before
// application dependencies. Ready/Subscribe and Host ownership still authorize
// window access; this immutable hint only selects the fail-closed Quit policy.
let readyEventEmitted = false;
let readyObservation: Promise<void> | undefined;

function emit(event: string, ...args: unknown[]): boolean {
  const snapshot = stateMapGet(listeners, event);
  if (!snapshot) return false;
  // Snapshot listener membership before user callbacks can add or remove it.
  // Application code may replace Array.prototype.slice or Reflect.apply.
  const callbacks: AppListener[] = [];
  for (let index = 0; index < snapshot.length; index += 1)
    stateDefineProperty(callbacks, index, {
      __proto__: null,
      value: snapshot[index]!,
      writable: true,
      enumerable: true,
      configurable: true,
    } as PropertyDescriptor);
  let listenerFailed = false;
  for (let index = 0; index < callbacks.length; index += 1) {
    try {
      stateApply(
        callbacks[index]! as (...args: unknown[]) => void,
        undefined,
        args,
      );
    } catch {
      listenerFailed = true;
      // A user callback must not break lifecycle delivery.
    }
  }
  return listenerFailed;
}

/** Listener failures have the same canceling effect as preventDefault. */
function emitCancelable(eventName: string): boolean {
  let prevented = false;
  const event = {
    get defaultPrevented(): boolean {
      return prevented;
    },
    preventDefault(): void {
      prevented = true;
    },
  };
  // A listener cannot replace the next listener's veto method or spoof the
  // veto-state getter. Never use application-mutable global intrinsics here.
  stateDefineProperty(event, "preventDefault", {
    writable: false,
    configurable: false,
  });
  stateDefineProperty(event, "defaultPrevented", {
    configurable: false,
  });
  return emit(eventName, event) || prevented;
}

/** Electron event names and application listeners have this single owner. */
export function emitNativeAppEvent(event: string, ...args: unknown[]): void {
  emit(event, ...args);
}

function ignoreIfUnawaited(promise: Promise<unknown>): void {
  void promise.catch(() => {});
}

function observeReady(): Promise<void> {
  if (readyEventEmitted) return Promise.resolve();
  if (readyObservation) return readyObservation;
  // The API has already consumed the one-shot Host Ready when it is true
  // here. An observer installed later cannot retroactively emit Electron
  // `ready`, even though whenReady() must remain fulfilled.
  const hostWasReady = hasObservedHostReady();
  const ready = apiApp.whenReady();
  readyObservation = ready;
  ignoreIfUnawaited(ready);
  if (hostWasReady) {
    readyEventEmitted = true;
    return ready;
  }
  void ready.then(
    () => {
      if (readyEventEmitted) return;
      readyEventEmitted = true;
      emit("ready");
    },
    () => {
      if (readyObservation === ready) readyObservation = undefined;
    },
  );
  return ready;
}

function hasListeners(event: string): boolean {
  const list = stateMapGet(listeners, event);
  return list !== undefined && list.length > 0;
}

/** Read the authenticated mirror without mutable Array prototype methods. */
function liveWindowSnapshots() {
  const snapshots = getWindowSnapshots();
  const live: Array<(typeof snapshots)[number]> = [];
  for (let index = 0; index < snapshots.length; index += 1) {
    const window = snapshots[index];
    if (!window)
      throw new Error("KELD-COMPAT-012: native window census is incomplete");
    if (!window.host_destroyed)
      stateDefineProperty(live, live.length, {
        __proto__: null,
        value: window,
        writable: true,
        enumerable: true,
        configurable: true,
      } as PropertyDescriptor);
  }
  return live;
}

function removeAppListener(event: string, listener: AppListener): void {
  const list = stateMapGet(listeners, event);
  if (!list) return;
  for (let i = list.length - 1; i >= 0; i -= 1) {
    if (list[i] === listener) {
      list.splice(i, 1);
      break;
    }
  }
  if (list.length === 0) stateMapDelete(listeners, event);
}

// A `window-all-closed` listener that does not quit keeps the app alive, except at a
// Keld profile handover (an in-session update), where the host closes the window,
// delivers this event and ends the application session 10 s later if it has not
// requested quit by then (KEL-53 §4 "Profile handover", the quit deadline D).
function onLastWindowClosed(): void {
  const sweep = pendingOriginalQuitSweep;
  if (sweep) {
    if (!sweepOwnsCurrentGeneration(sweep)) {
      pendingOriginalQuitSweep = undefined;
      // A retired generation cannot consume its successor's final close.
    } else {
      if (!apiApp.isReady()) return;
      let live;
      try {
        live = liveWindowSnapshots();
      } catch {
        return;
      }
      if (live.length !== 0) {
        // A replacement or an Opening member survives. The exhausted sweep
        // does not authorize Quit; a future genuine close owns its event.
        for (let i = 0; i < live.length; i += 1) {
          const current = live[i];
          if (current && !findSweepEntry(sweep, current.window)) {
            pendingOriginalQuitSweep = undefined;
            break;
          }
        }
        return;
      }
      if (
        !sweep.vetoed &&
        !sweep.terminalStarted &&
        sweepHasAllDestroyedReceipts(sweep)
      ) {
        sweep.terminalStarted = true;
        completeOriginalSweepAfterDestroyed(sweep);
      }
      // Host LastWindowClosed belongs to the active sweep only when its own
      // actual Destroyed receipts and current registry agree.
      return;
    }
  }
  const original = pendingOriginalQuitClose;
  if (original) {
    // The actual Host LastWindowClosed, with no surviving native window, is
    // the only suppression receipt. A delayed G1 event cannot consume G2.
    if (!original.scope.ownsCurrentGeneration()) {
      pendingOriginalQuitClose = undefined;
      // The API proved this LastWindowClosed belongs to its current link.
      // A stale original handoff cannot swallow the successor's event.
    } else {
      if (!apiApp.isReady()) return;
      try {
        const live = liveWindowSnapshots();
        if (live.length !== 0) {
          // An early Host callback while the original is still alive proves
          // nothing. Once only a replacement remains, this Quit's suppression
          // has no authority over that replacement's later final close.
          let originalLive = false;
          for (let i = 0; i < live.length; i += 1) {
            const current = live[i];
            if (
              current &&
              sameOriginalWindow(current.window, original.window)
            ) {
              originalLive = true;
            }
          }
          if (!originalLive) pendingOriginalQuitClose = undefined;
          return;
        }
      } catch {
        return;
      }
      if (original.closeSeq !== null) {
        // The current Host issued its real LastWindowClosed after the original
        // CloseRequested sequence and the authoritative Source has no live
        // members. Only this completed original handoff can enter terminal
        // evaluation. A Veto/retired source already cleared the claim.
        if (!original.terminalStarted) {
          original.terminalStarted = true;
          completeOriginalQuitAfterDestroyed(original);
        }
      } else {
        // An unbound close sequence cannot promote a native terminal intent.
        pendingOriginalQuitClose = undefined;
      }
      return;
    }
  }
  // Only an admitted Quit suppresses this notification. A `before-quit`
  // listener can close the final window synchronously and then veto Quit;
  // suppressing at preflight entry would lose its `window-all-closed` event.
  if (activeQuitAttempt?.closing) return;
  // GH531's Host wrote LastWindowClosed when the registry reached zero, but
  // a synchronous `closed` listener may construct a replacement BrowserWindow
  // before that event reaches this Bun role. Electron's native window list
  // checks the *current* membership after closed callbacks. Recheck the
  // authenticated Host mirror before notifying user `window-all-closed`
  // listeners as well as before the default quit. An unready/retired Source is
  // unknown, not proof of zero windows; fail closed instead of fabricating
  // application-wide closure while a dirty replacement may still be live.
  if (nativeFacadeBootSelected) {
    if (!apiApp.isReady()) return;
    try {
      if (liveWindowSnapshots().length !== 0) return;
    } catch {
      return;
    }
  }
  if (hasListeners("window-all-closed")) {
    emit("window-all-closed");
    return;
  }
  // A synchronous `closed` listener can create a replacement window after
  // the Host wrote LastWindowClosed but before this queued notification is
  // delivered. Recheck the *current* mirror using the same guarded facade
  // Quit; direct API Quit would destroy that replacement without veto.
  const quitting = app.quit();
  ignoreIfUnawaited(quitting);
}

// One facade attempt owns both D2 coalescing and the bounded original handoff.
interface QuitAttempt {
  readonly promise: Promise<void>;
  readonly resolve: () => void;
  readonly reject: (error: unknown) => void;
  settled: boolean;
  closing: boolean;
  handoff?: OriginalWindowQuitScope;
}
let activeQuitAttempt: QuitAttempt | undefined;

// The nonterminal original close handoff settles its JS Promise at an
// authenticated CloseRequested, but that is neither a native Destroyed nor
// a Veto. Keep one session-bound suppression owner until the actual outcome.
interface OriginalQuitClose {
  readonly attempt: QuitAttempt;
  readonly scope: OriginalWindowQuitScope;
  readonly window: Readonly<WindowRef>;
  closeSeq: bigint | null;
  terminalStarted: boolean;
}
let pendingOriginalQuitClose: OriginalQuitClose | undefined;

interface OriginalQuitSweepEntry {
  readonly scope: OriginalWindowQuitScope;
  readonly window: Readonly<WindowRef>;
  closeSeq: bigint | null;
  destroyed: boolean;
}
interface OriginalQuitSweep {
  readonly attempt: QuitAttempt;
  readonly entries: OriginalQuitSweepEntry[];
  vetoed: boolean;
  terminalStarted: boolean;
}
let pendingOriginalQuitSweep: OriginalQuitSweep | undefined;

// Capture before application imports run. A later replacement of Promise.all,
// Array.prototype.map/find/every/some or an inherited numeric setter must not
// change the authority of a native close sweep or manufacture an Allow.
const sweepPromiseAll = Promise.all.bind(Promise) as typeof Promise.all;
const sweepPromiseResolve = Promise.resolve.bind(
  Promise,
) as typeof Promise.resolve;
const sweepPromiseReject = Promise.reject.bind(
  Promise,
) as typeof Promise.reject;
const sweepPromiseThen = Promise.prototype.then;

/** A late application Promise.then override cannot fake or drop Host receipts. */
function chainCapturedQuitPromise<T, R>(
  promise: Promise<T>,
  fulfilled: (value: T) => R | PromiseLike<R>,
  rejected?: (error: unknown) => R | PromiseLike<R>,
): Promise<R> {
  return stateApply(
    sweepPromiseThen as unknown as (
      ok: (value: T) => R | PromiseLike<R>,
      err?: (error: unknown) => R | PromiseLike<R>,
    ) => Promise<R>,
    promise,
    [fulfilled, rejected],
  );
}

function appendOwnedSweepItem<T>(items: T[], item: T): void {
  stateDefineProperty(items, items.length, {
    __proto__: null,
    value: item,
    writable: true,
    enumerable: true,
    configurable: true,
  } as PropertyDescriptor);
}

function findSweepEntry(
  sweep: OriginalQuitSweep,
  window: Readonly<WindowRef>,
): OriginalQuitSweepEntry | undefined {
  for (let i = 0; i < sweep.entries.length; i += 1) {
    const entry = sweep.entries[i];
    if (entry && sameOriginalWindow(entry.window, window)) return entry;
  }
  return undefined;
}

function sweepOwnsCurrentGeneration(sweep: OriginalQuitSweep): boolean {
  for (let i = 0; i < sweep.entries.length; i += 1) {
    const entry = sweep.entries[i];
    if (!entry?.scope.ownsCurrentGeneration()) return false;
  }
  return sweep.entries.length !== 0;
}

function sweepHasAllDestroyedReceipts(sweep: OriginalQuitSweep): boolean {
  for (let i = 0; i < sweep.entries.length; i += 1) {
    const entry = sweep.entries[i];
    if (!entry || entry.closeSeq === null || !entry.destroyed) return false;
  }
  return sweep.entries.length !== 0;
}

/** The existing Host terminal link owns any accepted Quit and its event. */
function submitZeroWindowTerminalQuit(): Promise<void> {
  ignoreIfUnawaited(observeReady());
  return chainCapturedQuitPromise(apiApp.quit(), () => {
    emit("quit");
  });
}

/** One terminal owner for the zero-window and confirmed original-close paths. */
function finishZeroWindowQuit(onVeto?: () => void): Promise<void> {
  if (emitCancelable("will-quit")) {
    // D2 must retire before any retry microtask queued by that listener.
    onVeto?.();
    return Promise.resolve();
  }
  // A will-quit listener may synchronously create another native window.
  // The earlier empty Source snapshot is no authority for terminal Quit.
  if (
    nativeFacadeBootSelected &&
    (!apiApp.isReady() || liveWindowSnapshots().length !== 0)
  ) {
    return Promise.reject(
      new Error(
        "KELD-COMPAT-012: a window appeared during will-quit; retry through its cancelable close path",
      ),
    );
  }
  return submitZeroWindowTerminalQuit();
}

/** Called only after the current original Host's actual LastWindowClosed. */
function completeOriginalQuitAfterDestroyed(claim: OriginalQuitClose): void {
  // Retain this exact session-bound claim through the terminal decision so a
  // duplicate LastWindowClosed or reentrant app.quit cannot start a second
  // transaction. The already-fulfilled D2 Promise is a nonterminal receipt.
  const clear = (): void => {
    if (pendingOriginalQuitClose === claim)
      pendingOriginalQuitClose = undefined;
  };
  if (emitCancelable("will-quit")) {
    // Native close was real, but the will-quit listener vetoed termination.
    clear();
    return;
  }
  try {
    // A synchronous user will-quit listener may retire the original role or
    // recover a new document without creating a visible replacement window.
    // The old claim cannot spend the successor's terminal authority.
    if (
      !claim.scope.ownsCurrentGeneration() ||
      !apiApp.isReady() ||
      liveWindowSnapshots().length !== 0
    ) {
      // A replacement (including one created by will-quit) retains its own
      // close/veto ownership. Never force it through the old Quit attempt.
      clear();
      return;
    }
  } catch {
    clear();
    return;
  }
  let accepted: Promise<void>;
  try {
    accepted = submitZeroWindowTerminalQuit();
  } catch (error) {
    clear();
    claim.scope.failAfterHandoff(
      error instanceof Error ? error : new Error(String(error)),
    );
    return;
  }
  void chainCapturedQuitPromise(accepted, clear, (error: unknown) => {
    clear();
    // The first Promise already settled on CloseRequested. Preserve a genuine
    // later failure on its existing original role, never a false successful Quit.
    claim.scope.failAfterHandoff(
      error instanceof Error ? error : new Error(String(error)),
    );
  });
}

/** Source-only multiwindow candidate; each CloseReply is still GH531-owned. */
function completeOriginalSweepAfterDestroyed(sweep: OriginalQuitSweep): void {
  const clear = (): void => {
    if (pendingOriginalQuitSweep === sweep)
      pendingOriginalQuitSweep = undefined;
  };
  if (emitCancelable("will-quit")) {
    clear();
    return;
  }
  try {
    // Re-check EVERY selected generation after synchronous will-quit user
    // code. An empty Source alone cannot authorize the retired G1 to quit G2.
    if (
      !sweepOwnsCurrentGeneration(sweep) ||
      !apiApp.isReady() ||
      liveWindowSnapshots().length !== 0
    ) {
      clear();
      return;
    }
  } catch {
    clear();
    return;
  }
  let accepted: Promise<void>;
  try {
    accepted = submitZeroWindowTerminalQuit();
  } catch (error) {
    clear();
    sweep.entries[0]?.scope.failAfterHandoff(
      error instanceof Error ? error : new Error(String(error)),
    );
    return;
  }
  void chainCapturedQuitPromise(accepted, clear, (error: unknown) => {
    clear();
    sweep.entries[0]?.scope.failAfterHandoff(
      error instanceof Error ? error : new Error(String(error)),
    );
  });
}

function sameOriginalWindow(
  left: Readonly<WindowRef>,
  right: Readonly<WindowRef>,
): boolean {
  return left.id === right.id && left.incarnation === right.incarnation;
}

/** @internal The existing close owner calls only after Host ReplyApplied(Veto). */
export function noteOriginalQuitVetoApplied(
  window: WindowRef,
  closeSeq: bigint,
): void {
  const sweep = pendingOriginalQuitSweep;
  if (sweep) {
    const entry = findSweepEntry(sweep, window);
    if (
      entry &&
      entry.closeSeq === closeSeq &&
      entry.scope.ownsCurrentGeneration()
    ) {
      sweep.vetoed = true;
      pendingOriginalQuitSweep = undefined;
      // The remaining selected GH531 requests were already submitted. A
      // fresh user Quit may begin without inheriting the vetoed transaction.
      fulfillQuitAttempt(sweep.attempt);
    }
  }
  const claim = pendingOriginalQuitClose;
  if (
    claim &&
    sameOriginalWindow(window, claim.window) &&
    claim.closeSeq === closeSeq &&
    claim.scope.ownsCurrentGeneration()
  )
    pendingOriginalQuitClose = undefined;
}

/** @internal The existing BrowserWindow owner calls after actual Host Destroyed. */
export function noteOriginalQuitWindowDestroyed(window: WindowRef): void {
  const sweep = pendingOriginalQuitSweep;
  if (sweep) {
    const entry = findSweepEntry(sweep, window);
    if (entry && entry.scope.ownsCurrentGeneration()) entry.destroyed = true;
    else if (entry) pendingOriginalQuitSweep = undefined;
  }
  const claim = pendingOriginalQuitClose;
  if (!claim) return;
  if (!claim.scope.ownsCurrentGeneration()) {
    pendingOriginalQuitClose = undefined;
    return;
  }
  try {
    const live = liveWindowSnapshots();
    if (sameOriginalWindow(window, claim.window)) {
      // An original window's Destroyed with a surviving replacement cannot
      // produce LastWindowClosed. Do not suppress the replacement's later close.
      if (live.length !== 0) pendingOriginalQuitClose = undefined;
      return;
    }
    // A different window was destroyed. Retain the claim only while its
    // original native window is still a member of this exact generation.
    let originalLive = false;
    for (let i = 0; i < live.length; i += 1) {
      const current = live[i];
      if (current && sameOriginalWindow(current.window, claim.window))
        originalLive = true;
    }
    if (!originalLive) pendingOriginalQuitClose = undefined;
  } catch {
    // An unproven Source cannot release a pending Quit suppression.
  }
}

function fulfillQuitAttempt(attempt: QuitAttempt): void {
  if (attempt.settled) return;
  attempt.settled = true;
  attempt.resolve();
  if (activeQuitAttempt === attempt) activeQuitAttempt = undefined;
}

/** @internal Called only in the existing authenticated native-close path, before user listeners. */
export function joinOriginalQuitBeforeClose(
  window: WindowRef,
  closeSeq: bigint,
): boolean {
  const sweep = pendingOriginalQuitSweep;
  if (sweep) {
    const entry = findSweepEntry(sweep, window);
    if (entry?.scope.isCurrentPending(window, closeSeq)) {
      if (entry.closeSeq !== null && entry.closeSeq !== closeSeq) {
        pendingOriginalQuitSweep = undefined;
        return false;
      }
      entry.closeSeq = closeSeq;
      return true;
    }
  }
  const claim = pendingOriginalQuitClose;
  if (claim && sameOriginalWindow(window, claim.window)) {
    if (
      !claim.scope.ownsCurrentGeneration() ||
      (claim.closeSeq !== null && claim.closeSeq !== closeSeq)
    ) {
      // The prior close was vetoed or retired; a later user close owns
      // its own LastWindowClosed notification.
      pendingOriginalQuitClose = undefined;
    } else if (claim.scope.isCurrentPending(window, closeSeq)) {
      claim.closeSeq = closeSeq;
    }
  }
  const attempt = activeQuitAttempt;
  if (!attempt?.handoff?.isCurrentPending(window, closeSeq)) return false;
  fulfillQuitAttempt(attempt);
  return true;
}

function requestQuitAfterBeforeEvent(
  terminal: (attempt: QuitAttempt) => Promise<void>,
): Promise<void> {
  if (activeQuitAttempt) return activeQuitAttempt.promise;
  const stillClosing = pendingOriginalQuitClose;
  if (stillClosing) {
    if (stillClosing.scope.ownsCurrentGeneration())
      return stillClosing.attempt.promise;
    pendingOriginalQuitClose = undefined;
  }
  const outstandingSweep = pendingOriginalQuitSweep;
  if (outstandingSweep) {
    if (sweepOwnsCurrentGeneration(outstandingSweep))
      return outstandingSweep.attempt.promise;
    pendingOriginalQuitSweep = undefined;
  }
  let resolveAttempt!: () => void;
  let rejectAttempt!: (error: unknown) => void;
  const promise = new Promise<void>((resolve, reject) => {
    resolveAttempt = resolve;
    rejectAttempt = reject;
  });
  const attempt: QuitAttempt = {
    promise,
    resolve: resolveAttempt,
    reject: rejectAttempt,
    settled: false,
    closing: false,
  };
  activeQuitAttempt = attempt;
  if (emitCancelable("before-quit")) {
    fulfillQuitAttempt(attempt);
    return promise;
  }
  // GH531 criterion 34: suppress LastWindowClosed while the facade Quit
  // attempt is active, including a reentrant will-quit listener.
  attempt.closing = true;
  const failed = (error: unknown): void => {
    if (pendingOriginalQuitClose?.attempt === attempt)
      pendingOriginalQuitClose = undefined;
    if (pendingOriginalQuitSweep?.attempt === attempt)
      pendingOriginalQuitSweep = undefined;
    if (attempt.settled) {
      // This request may fail after its genuine close fact already completed
      // the nonterminal handoff. A fresh active attempt must not be cleared.
      attempt.handoff?.failAfterHandoff(
        error instanceof Error ? error : new Error(String(error)),
      );
      return;
    }
    attempt.settled = true;
    attempt.reject(error);
    if (activeQuitAttempt === attempt) activeQuitAttempt = undefined;
  };
  try {
    // Same-turn terminal admission remains essential for the zero-window path.
    void chainCapturedQuitPromise(
      terminal(attempt),
      () => fulfillQuitAttempt(attempt),
      failed,
    );
  } catch (error) {
    failed(error);
  }
  return promise;
}

function quit(): Promise<void> {
  return requestQuitAfterBeforeEvent((attempt) => {
    // GH451's full cancelable before-quit/window-close/will-quit choreography
    // has not passed its independent spec gate. Never translate Electron
    // app.quit() into the Host's *forceful* teardown while a native document
    // window still exists: that would bypass close.preventDefault() and may
    // discard unsaved edits. A typed refusal is safer than false compatibility.
    // During a native facade recovery/Subscribe, the mirror deliberately
    // returns [] until the authenticated Ready barrier. That means 'unknown',
    // not 'no live windows'. Refuse a pre-Ready facade Quit too. Legacy
    // renderer boots keep their existing Quit contract unchanged.
    if (nativeFacadeBootSelected && !apiApp.isReady()) {
      return Promise.reject(
        new Error(
          "KELD-COMPAT-012: native facade Quit is not authorized before Host Ready; the current window census has not been authenticated",
        ),
      );
    }
    try {
      const live = liveWindowSnapshots();
      if (live.length === 1) {
        const scope = captureOriginalWindowQuitScope(live[0]!.window);
        if (scope) {
          attempt.handoff = scope;
          pendingOriginalQuitClose = {
            attempt,
            scope,
            window: scope.window,
            closeSeq: null,
            terminalStarted: false,
          };
          const pending = scope.dispatchedPendingClose();
          if (
            pending !== null &&
            joinOriginalQuitBeforeClose(scope.window, pending)
          )
            return Promise.resolve();
          return chainCapturedQuitPromise(scope.requestClose(), (reply) => {
            if (
              reply.variant !== "CloseRequested" &&
              reply.variant !== "Merged" &&
              reply.variant !== "AlreadyClosing"
            )
              throw linkError(
                "KELD-IPC-003",
                "original single-window Quit handoff received an invalid close response",
              );
            if (
              reply.variant === "AlreadyClosing" &&
              pendingOriginalQuitClose?.attempt === attempt &&
              pendingOriginalQuitClose.closeSeq === null
            ) {
              throw linkError(
                "KELD-CORE-054",
                "original Quit cannot bind an already-closing window without its dispatched close sequence",
              );
            }
            if (reply.variant !== "AlreadyClosing") {
              const claim = pendingOriginalQuitClose;
              if (claim?.attempt === attempt && claim.closeSeq === null)
                claim.closeSeq = reply.close_seq;
            }
          });
        }
      }
      if (live.length > 1) {
        const entries: OriginalQuitSweepEntry[] = [];
        // Authenticated Source.all() returns a stable Host ID order. The
        // pinned two-window oracle requests the later member first (W2, W1).
        for (let i = live.length - 1; i >= 0; i -= 1) {
          const current = live[i];
          const scope =
            current && captureOriginalWindowQuitScope(current.window);
          if (!scope) {
            return Promise.reject(
              new Error(
                "KELD-COMPAT-012: multiwindow Quit requires every original native document's current authenticated close owner",
              ),
            );
          }
          appendOwnedSweepItem(entries, {
            scope,
            window: scope.window,
            closeSeq: null,
            destroyed: false,
          });
        }
        // One selected attempt owns all requests and their eventual native
        // Destroyed receipts. No implicit Host force/Destroy is issued here.
        const sweep: OriginalQuitSweep = {
          attempt,
          entries,
          vetoed: false,
          terminalStarted: false,
        };
        attempt.handoff = entries[0]?.scope;
        pendingOriginalQuitSweep = sweep;
        const requests: Promise<void>[] = [];
        for (let i = 0; i < entries.length; i += 1) {
          const entry = entries[i]!;
          const pending = entry.scope.dispatchedPendingClose();
          if (pending !== null) {
            if (!entry.scope.isCurrentPending(entry.window, pending)) {
              appendOwnedSweepItem(
                requests,
                sweepPromiseReject(
                  linkError(
                    "KELD-CORE-054",
                    "a selected multiwindow close sequence is no longer current",
                  ),
                ),
              );
            } else {
              entry.closeSeq = pending;
              appendOwnedSweepItem(requests, sweepPromiseResolve());
            }
            continue;
          }
          let sent: Promise<
            Awaited<ReturnType<OriginalWindowQuitScope["requestClose"]>>
          >;
          try {
            sent = entry.scope.requestClose();
          } catch (error) {
            appendOwnedSweepItem(requests, sweepPromiseReject(error));
            continue;
          }
          appendOwnedSweepItem(
            requests,
            chainCapturedQuitPromise(sent, (reply) => {
              if (
                reply.variant !== "CloseRequested" &&
                reply.variant !== "Merged" &&
                reply.variant !== "AlreadyClosing"
              )
                throw linkError(
                  "KELD-IPC-003",
                  "multiwindow Quit received an invalid close response",
                );
              if (reply.variant === "AlreadyClosing") {
                if (entry.closeSeq === null)
                  throw linkError(
                    "KELD-CORE-054",
                    "multiwindow Quit cannot bind an unobserved already-closing window",
                  );
              } else if (entry.closeSeq === null)
                entry.closeSeq = reply.close_seq;
            }),
          );
        }
        return chainCapturedQuitPromise(
          sweepPromiseAll(requests),
          () => undefined,
        );
      }
      if (live.length !== 0) {
        return Promise.reject(
          new Error(
            "KELD-COMPAT-012: app.quit() with live native windows is not yet a cancelable Electron Quit. Close each window with its veto policy before retrying; GH451 owns the full quit choreography.",
          ),
        );
      }
    } catch (error) {
      return Promise.reject(error);
    }
    // The shared terminal helper is also used by a witnessed original close.
    return finishZeroWindowQuit(() => fulfillQuitAttempt(attempt));
  });
}

apiApp.onLastWindowClosed(onLastWindowClosed);
onWindowFactApplied((fact) => {
  const claim = pendingOriginalQuitClose;
  if (!claim || fact.variant === "DesktopSnapshot") return;
  // This callback observes the actual Source AFTER a Host fact is applied
  // but BEFORE a Destroyed tombstone is removed. A new document generation
  // in the same native WindowRef revokes the earlier Quit suppression.
  if (
    sameOriginalWindow(fact.window, claim.window) &&
    !claim.scope.ownsCurrentGeneration()
  )
    pendingOriginalQuitClose = undefined;
});
onNativeQuitRequested(() => {
  // Same framework Quit owner/D2 preflight, never a caller MenuItem click or
  // a forceful Host terminal request while the original document is live.
  void quit().catch((error: unknown) => {
    try {
      console.error(
        "KELD native menu Quit failed; inspect the current original role/link:",
        error,
      );
    } catch {
      /* Diagnostic replacement cannot retry, force Quit or change the actual cause. */
    }
  });
});
// `name` and `isPackaged` are defined below as non-enumerable accessors, as
// Electron defines them; literal getters would be enumerable and make a spread
// or JSON.stringify of `app` throw.
export const app = defineSessionFactAccessors({
  /** GH453 no-argument subset; the Host acquired before this role ran. */
  requestSingleInstanceLock(...args: readonly unknown[]): boolean {
    if (args.length > 1 || args[0] !== undefined) {
      throw new UnsupportedMemberError(
        "method",
        "app.requestSingleInstanceLock(additionalData)",
        "GH-453",
      );
    }
    return readSingleInstanceVerdict();
  },

  whenReady(): Promise<void> {
    return observeReady();
  },

  isReady(): boolean {
    return apiApp.isReady();
  },

  quit,

  on(event: string, listener: AppListener): void {
    // A late registration must not join a queued facade Ready notification
    // if the underlying API already observed the Host event. Pre-Ready
    // listeners remain enrolled in the existing one-shot observer.
    if (event === "ready" && hasObservedHostReady()) return;
    const list = stateMapGet(listeners, event) ?? [];
    list.push(listener);
    stateMapSet(listeners, event, list);
    if (event === "ready") ignoreIfUnawaited(observeReady());
  },

  removeListener: removeAppListener,
  off: removeAppListener,

  // GH-452 session facts (docs/specs/gh452-app-session-facts.md, T1). The Host
  // owns every value; until it delivers the payload each read fails closed with
  // KELD-COMPAT-040 naming the missing fact. Nothing here reads the environment.
  getPath(name: string): string {
    return readSessionPath(name);
  },

  getVersion(): string {
    return readSessionFact("version", "app.getVersion()");
  },

  getName(): string {
    return readSessionFact("name", "app.getName()");
  },

  getAppPath(): string {
    return readSessionFact("appPath", "app.getAppPath()");
  },

  /** Legal only after `ready` in Electron; without a payload it fails closed at any time. */
  getLocale(): string {
    return readSessionFact("locale", "app.getLocale()");
  },
});
