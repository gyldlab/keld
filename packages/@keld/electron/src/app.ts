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
  getWindowSnapshots,
  hasObservedHostReady,
  onNativeOpenFileRequested,
  onNativeQuitRequested,
  onNativeReopenRequested,
  type OriginalWindowQuitScope,
} from "@keld/api/internal/app";

import {
  linkError,
  nativeFacadeBootSelected,
  stateMap,
  stateMapDelete,
  stateMapGet,
  stateMapSet,
} from "@keld/kipc";

import {
  defineSessionFactAccessors,
  readSessionFact,
  readSessionPath,
  readSingleInstanceVerdict,
} from "./app-session-facts.ts";

import { reportNativeCallbackError } from "./callback-error.ts";
import { UnsupportedMemberError } from "./unsupported.ts";
import type { WindowRef } from "@keld/api/internal/window-codec";

type AppListener = (...args: never[]) => void;

const listeners = stateMap<string, AppListener[]>();
// The canonical Host-preloaded transport captures the launch selection before
// application dependencies. Ready/Subscribe and Host ownership still authorize
// window access; this immutable hint only selects the fail-closed Quit policy.
let readyEventEmitted = false;
let readyObservation: Promise<void> | undefined;
let stopNativeReopen: (() => void) | undefined;
let stopNativeOpenFile: (() => void) | undefined;

function emit(event: string, ...args: unknown[]): boolean {
  const snapshot = stateMapGet(listeners, event);
  if (!snapshot) return false;
  let listenerFailed = false;
  for (const listener of snapshot.slice()) {
    try {
      Reflect.apply(listener, undefined, args);
    } catch (error) {
      listenerFailed = true;
      // A user callback must not break lifecycle delivery.
      reportNativeCallbackError("KELD application listener error:", error);
    }
  }
  return listenerFailed;
}

// Every event this facade emits. A listener for any other name can never run, so
// registering one says so once instead of leaving the app waiting for it.
const announcedEvents = new Set([
  "will-finish-launching",
  "ready",
  "window-all-closed",
  "before-quit",
  "will-quit",
  "quit",
  "activate",
  "open-file",
  "web-contents-created",
  "browser-window-created",
]);
function warnUndeliveredEvent(event: string): void {
  if (announcedEvents.has(event)) return;
  announcedEvents.add(event);
  console.warn(
    `KELD-COMPAT-013: @keld/electron does not deliver the app event "${event}" yet, so its listener will not run.`,
  );
}

/** Electron event names and application listeners have this single owner. */
export function emitNativeAppEvent(event: string, ...args: unknown[]): void {
  emit(event, ...args);
}

function ignoreIfUnawaited(promise: Promise<unknown>): void {
  void promise.catch(() => {});
}

/** True while `will-finish-launching` listeners run ahead of the `ready` event. */
let readyFollowsAnnouncement = false;

function observeReady(): Promise<void> {
  // Suppressing a late ready event does not settle the pending API promise.
  if (readyObservation) return readyObservation;
  if (readyEventEmitted) return Promise.resolve();
  // The API has already consumed the one-shot Host Ready when it is true
  // here. An observer installed later cannot retroactively emit Electron
  // `ready`, even though whenReady() must remain fulfilled.
  const hostWasReady = hasObservedHostReady();
  const ready = apiApp.whenReady();
  readyObservation = ready;
  ignoreIfUnawaited(ready);
  // Electron announces the launch once, before `ready`, and apps enroll `open-file`
  // in it. The Host may be ready before the main module runs, always so after a
  // restart, so the first observation announces it once that module has run.
  if (hostWasReady) readyEventEmitted = true;
  void ready.then(
    () => {
      readyFollowsAnnouncement = !readyEventEmitted;
      emit("will-finish-launching");
      readyFollowsAnnouncement = false;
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

function removeAppListener(event: string, listener: AppListener): void {
  const list = stateMapGet(listeners, event);
  if (!list) return;
  for (let i = list.length - 1; i >= 0; i -= 1) {
    if (list[i] === listener) {
      list.splice(i, 1);
      break;
    }
  }
  if (list.length === 0) {
    stateMapDelete(listeners, event);
    if (event === "activate") {
      stopNativeReopen?.();
      stopNativeReopen = undefined;
    } else if (event === "open-file") {
      stopNativeOpenFile?.();
      stopNativeOpenFile = undefined;
    }
  }
}

// A `window-all-closed` listener that does not quit keeps the app alive, except at a
// Keld profile handover (an in-session update), where the host closes the window,
// delivers this event and ends the application session 10 s later if it has not
// requested quit by then (KEL-53 §4 "Profile handover", the quit deadline D).
/** One window that a quit asked to close, and the close it answered with. */
interface QuitWindow {
  readonly scope: OriginalWindowQuitScope;
  closeSeq: bigint | undefined;
}
/** The windows a quit asked to close. As in Electron, the quit stays in force until
 * a window refuses, and the last window to close then ends the application. */
let quitAfterClose: readonly QuitWindow[] | undefined;

/** @internal The window's `close` listener kept it open, so the quit is over. */
export function cancelQuitAfterClose(): void {
  quitAfterClose = undefined;
}

function onLastWindowClosed(): void {
  if (terminalQuitAccepted) return;
  const attempt = activeQuitAttempt;
  if (attempt?.closes && !attempt.settled) {
    // The answer to this quit's close request decides what the last window means. It
    // was sent first, but whatever waits for it runs only after this event.
    void attempt.promise.then(onLastWindowClosed, onLastWindowClosed);
    return;
  }
  const finishingQuit = quitAfterClose !== undefined;
  quitAfterClose = undefined;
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
      if (hasLiveWindow()) return;
    } catch {
      return;
    }
  }
  // Electron does not emit `window-all-closed` for a quit: it goes on to end
  // the application, whose `before-quit` has already run.
  if (finishingQuit) {
    ignoreIfUnawaited(requestQuitAfterBeforeEvent(finishTerminalQuit, false));
    return;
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
  closes?: readonly QuitWindow[];
}
let activeQuitAttempt: QuitAttempt | undefined;
// The terminal Host ACK, not a close request or listener callback, owns this latch.
let terminalQuitAccepted = false;

function createAppEvent() {
  let prevented = false;
  return {
    get defaultPrevented(): boolean {
      return prevented;
    },
    preventDefault(): void {
      prevented = true;
    },
  };
}

/** Read the authenticated dense snapshot without application-owned Array methods. */
function hasLiveWindow(ref?: WindowRef): boolean {
  const windows = getWindowSnapshots();
  for (let index = 0; index < windows.length; index++) {
    const current = windows[index]!;
    if (
      !current.host_destroyed &&
      (!ref ||
        (current.window.id === ref.id &&
          current.window.incarnation === ref.incarnation))
    )
      return true;
  }
  return false;
}

/** Both a zero-window quit and the final admitted close use this terminal path. */
function finishTerminalQuit(attempt: QuitAttempt): Promise<void> {
  const event = createAppEvent();
  const listenerFailed = emit("will-quit", event);
  if (event.defaultPrevented || listenerFailed) {
    // Synchronously retire the veto: later same-turn window closure is ordinary.
    fulfillQuitAttempt(attempt);
    return attempt.promise;
  }
  // A will-quit listener may create a new window; never force it closed.
  if (nativeFacadeBootSelected && (!apiApp.isReady() || hasLiveWindow()))
    return Promise.reject(
      new Error(
        "KELD-COMPAT-012: a window appeared during will-quit; retry through its cancelable close path",
      ),
    );
  ignoreIfUnawaited(observeReady());
  return apiApp.quit().then(() => {
    if (terminalQuitAccepted) return;
    terminalQuitAccepted = true;
    emit("quit", createAppEvent(), 0);
  });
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
  const attempt = activeQuitAttempt;
  const closes = quitAfterClose;
  for (let index = 0; closes && index < closes.length; index++) {
    const asked = closes[index]!;
    const target = asked.scope.window;
    if (target.id !== window.id || target.incarnation !== window.incarnation)
      continue;
    // A close held until Ready joins its quit twice: when the quit finds it, and
    // when it is delivered.
    const joins =
      asked.closeSeq === undefined
        ? asked.scope.isCurrentPending(window, closeSeq)
        : asked.closeSeq === closeSeq;
    if (!joins) break;
    asked.closeSeq = closeSeq;
    if (attempt?.closes === closes) fulfillQuitAttempt(attempt);
    return true;
  }
  // Any other close is not part of the quit. One that comes before the quit has an
  // answer says nothing about it.
  if (!attempt?.closes) quitAfterClose = undefined;
  return false;
}

function requestQuitAfterBeforeEvent(
  terminal: (attempt: QuitAttempt) => Promise<void>,
  announceBefore = true,
): Promise<void> {
  if (activeQuitAttempt) return activeQuitAttempt.promise;
  if (terminalQuitAccepted) return Promise.resolve();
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
  };
  activeQuitAttempt = attempt;
  if (announceBefore) {
    const event = createAppEvent();
    const listenerFailed = emit("before-quit", event);
    if (event.defaultPrevented || listenerFailed) {
      if (!event.defaultPrevented)
        reportNativeCallbackError(
          "KELD did not quit: a before-quit listener threw. Fix the listener; Electron would quit here, Keld keeps the app open so that no unsaved work is lost.",
          "",
        );
      fulfillQuitAttempt(attempt);
      return promise;
    }
  }
  const failed = (error: unknown): void => {
    if (attempt.closes && quitAfterClose === attempt.closes)
      quitAfterClose = undefined;
    if (attempt.settled) {
      // Another window already answered this quit, so its caller has been told. The
      // window that could not be asked stays open. A fresh attempt is not cleared.
      reportNativeCallbackError(
        "KELD did not quit: a window could not be asked to close:",
        error,
      );
      return;
    }
    attempt.settled = true;
    attempt.reject(error);
    if (activeQuitAttempt === attempt) activeQuitAttempt = undefined;
  };
  try {
    // Same-turn terminal admission remains essential for the zero-window path.
    void terminal(attempt).then(() => fulfillQuitAttempt(attempt), failed);
  } catch (error) {
    failed(error);
  }
  return promise;
}

/** Every window is asked, even after another one refused, as in Electron. */
function askToClose(asked: QuitWindow): Promise<void> {
  const { scope } = asked;
  return scope
    .requestClose()
    .then((reply) => {
      if (
        reply.variant !== "CloseRequested" &&
        reply.variant !== "Merged" &&
        reply.variant !== "AlreadyClosing"
      )
        throw linkError(
          "KELD-IPC-003",
          "original window Quit handoff received an invalid close response",
        );
    })
    .catch((error: unknown) => {
      // The close itself was already seen, so what the request did is unknown.
      if (asked.closeSeq !== undefined)
        scope.failAfterHandoff(
          error instanceof Error ? error : new Error(String(error)),
        );
      // A window that closed before it was asked needs no answer.
      else if (hasLiveWindow(scope.window)) throw error;
    });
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
      const windows = getWindowSnapshots();
      const closes: QuitWindow[] = [];
      // On macOS Electron asks the newest window first.
      for (let index = windows.length - 1; index >= 0; index--) {
        const current = windows[index]!;
        if (current.host_destroyed) continue;
        const scope = captureOriginalWindowQuitScope(current.window);
        if (!scope)
          return Promise.reject(
            new Error(
              "KELD-COMPAT-012: app.quit() closed no window, because one of them cannot be asked now: its page is still loading or already gone, or this app does not run as an installed Keld app. Quit again in a moment, or close each window first; GH451 owns the full quit choreography.",
            ),
          );
        closes[closes.length] = { scope, closeSeq: undefined };
      }
      if (closes.length !== 0) {
        attempt.closes = closes;
        quitAfterClose = closes;
        const answers: Promise<void>[] = [];
        for (let index = 0; index < closes.length; index++) {
          const { scope } = closes[index]!;
          const pending = scope.dispatchedPendingClose();
          if (
            pending === null ||
            !joinOriginalQuitBeforeClose(scope.window, pending)
          )
            answers[answers.length] = askToClose(closes[index]!);
        }
        return Promise.all(answers).then(() => undefined);
      }
    } catch (error) {
      return Promise.reject(error);
    }
    return finishTerminalQuit(attempt);
  });
}

apiApp.onLastWindowClosed(onLastWindowClosed);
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
// Importing the facade is not application listener enrollment. Register the
// bridge only while the actual user-facing event has a consumer. The existing
// API owner retains startup intents until enrollment; no default file grant.
function enrollNativeDataListener(event: string): void {
  if (event === "activate" && stopNativeReopen === undefined) {
    stopNativeReopen = onNativeReopenRequested(() => {
      emit("activate", { preventDefault() {} }, false);
    });
  } else if (event === "open-file" && stopNativeOpenFile === undefined) {
    stopNativeOpenFile = onNativeOpenFileRequested((path) => {
      let prevented = false;
      emit(
        "open-file",
        {
          get defaultPrevented() {
            return prevented;
          },
          preventDefault() {
            prevented = true;
          },
        },
        path,
      );
    });
  }
}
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
    // listeners remain enrolled in the existing one-shot observer, and so do
    // those that a `will-finish-launching` listener adds.
    if (
      event === "ready" &&
      hasObservedHostReady() &&
      !readyFollowsAnnouncement
    )
      return;
    warnUndeliveredEvent(event);
    const list = stateMapGet(listeners, event) ?? [];
    list.push(listener);
    stateMapSet(listeners, event, list);
    enrollNativeDataListener(event);
    if (event === "ready" || event === "will-finish-launching")
      ignoreIfUnawaited(observeReady());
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
