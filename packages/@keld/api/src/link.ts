/**
 * Host-lifecycle channel adapter over the canonical kipc transport (KEL-72 / KEL-136).
 *
 * The link is the GH-527 `WorkerLink`: its transport Worker owns the socket,
 * framing, HELLO, deadlines and writes. This file owns lifecycle postcard
 * enums, the Quit, and Electron-facing listener isolation. It does not import
 * Electron at runtime.
 */
export {
  APP_LINK_IO_DEADLINE_MS,
  DrainSignal,
  ECHO_CHANNEL,
  FLAG_RAW,
  FrameKind,
  FrameReader,
  LIFECYCLE_CHANNEL,
  RECEIVE_POLICIES,
  WriteQueue,
  decodeCallError,
  echoReplyWaiter,
  errorFromErrFrame,
  encodeHeader,
  isCallError,
  isWin32PipeEndpoint,
  lifecycleReplyWaiter,
  parseAppLink,
  parseWin32Port,
  primaryAppReceiver,
  privilegedCallReceiver,
  validateReceivedHeader,
  withIoDeadline,
  type KeldCallError,
  type ReceivePolicy,
} from "@keld/kipc";

import { decodeRuntimeInitialized } from "@keld/kipc/runtime-process-facts";
import { resolveEchoCall } from "./echo-call.ts";
import {
  decodeDialogReply,
  encodeDialogRequest,
  type DialogReplyV1,
  type DialogRequestV1,
  type MessageOptions,
  type OpenDialogOptions,
  type SaveDialogOptions,
} from "./dialog.generated.ts";
import type { WindowRef } from "./window-codec.ts";
import { attachMirror, type PendingMirror } from "./mirror.ts";
import {
  CompatSource,
  type CompatConsumer,
  type CompatFact,
} from "./compat-source.ts";
import {
  decodeCompatControlResponse,
  encodeCompatControlRequest,
  type CompatControlRequest,
} from "@keld/kipc/compat-control";
import { WindowSource, type OriginalFinish } from "./window-source.ts";
import {
  decodeWindowResponse,
  encodeWindowRequest,
  type WindowEvent,
  type WindowRequest,
  type WindowResponse,
} from "./window-codec.ts";

import {
  APP_LINK_IO_DEADLINE_MS,
  ECHO_CHANNEL,
  FS_CHANNEL,
  AUTH_CHANNEL,
  COMPAT_CONTROL_CHANNEL,
  DIALOG_CHANNEL,
  LIFECYCLE_CHANNEL,
  WINDOW_CHANNEL,
  WorkerLink,
  encodeVarint,
  kipcError,
  linkError,
  isCallError,
  isLocalCallTimeout,
  stateCallTerminalFailure,
  nativeFacadeBootSelected,
  runtimeProcessFactsSelected,
  windowsOriginalDevelopmentSelected,
  hostLaunchFacts,
  stateApply,
  stateFreeze,
  windowsDesktopSnapshotSelected,
  quitAndCloseLink,
  stateByteLength,
  type KeldCallError,
  type WorkerReceiveTable,
} from "@keld/kipc";

// GH446: the selected caller has one absolute Subscribe deadline, separate
// from native Init and the Host's aggregate writer settlement.
const DESKTOP_SUBSCRIBE_DEADLINE_MS = 30_000;
// GH540: missing terminal receipt retires this role; never renew or refund it.
const COMPAT_RECEIPT_DEADLINE_MS = 5_000;

/** Complete private dispatcher installed by the verified pre-user facade import. */
export interface OriginalCompatDispatcher {
  readonly captureSender: (window: Readonly<WindowRef>) => object | undefined;
  readonly consume: CompatConsumer;
}
export type CompatDeliveryRequest = Exclude<
  CompatControlRequest,
  { variant: "ReleaseConsumed" }
>;

// Capture before original app code can replace a transport prototype method.
const mutateState = WorkerLink.prototype?.runStateMutation;
const closeWorker = WorkerLink.prototype?.close;
const monotonicNow = performance.now.bind(performance);

export type LifecycleEventName = "ready" | "last-window-closed";

function decodeUnitEnum(bytes: Uint8Array): number {
  if (stateByteLength(bytes) !== 1) {
    throw kipcError(
      "KELD-IPC-003",
      "lifecycle enum must be a single postcard varint byte",
    );
  }
  return bytes[0];
}

function decodeEvent(bytes: Uint8Array): LifecycleEventName {
  const disc = decodeUnitEnum(bytes);
  if (disc === 0) return "ready";
  if (disc === 1) return "last-window-closed";
  throw kipcError(
    "KELD-IPC-003",
    `unknown LifecycleEvent discriminant ${disc}`,
  );
}

export type LifecycleHandler = {
  onReady: () => void;
  onLastWindowClosed: () => void;
  /** The singleton belongs to @keld/api before a Ready callback may construct. */
  onConnected?: (session: LifecycleLink) => void;
  /** Host-owned window facts, dispatched only after the mirror applied them. */
  onWindowFact?: (fact: WindowEvent) => void;
  /** Selected native finish after its exact live document was applied. */
  onOriginalFinish?: (fact: OriginalFinish) => void;
  onApplicationCall?: (
    channel: number,
    payload: Uint8Array,
  ) => Promise<Uint8Array>;
  /**
   * The link ended after HELLO without a local `close()` or `quit()`.
   * `app.whenReady()` waiters must reject here.
   */
  onLinkDead: (err: Error) => void;
};

/** What the host may send this role besides replies to its own calls (GH-527 §4.7). */
const LIFECYCLE_RECEIVE: WorkerReceiveTable = {
  eventChannels: [LIFECYCLE_CHANNEL],
  callReceivers: [{ policy: "echoReceiver" }],
};

// GH-528 pairs this caller wait with the Host's 55-second publication cut.
const WINDOWS_ORIGINAL_CREATE_WAIT_MS = 60_000;

/**
 * The role's one app-link, owned by the GH-527 transport Worker: lifecycle
 * EVENTs, host Echo CALLs, and the role's Quit. Pings are answered by the
 * Worker.
 */
export class LifecycleLink {
  readonly #link: WorkerLink;
  readonly #windowSource: WindowSource | undefined;
  #compatSource: CompatSource | undefined;
  #compatPending: PendingMirror<CompatFact> | undefined;
  #compatResolver: OriginalCompatDispatcher["captureSender"] | undefined;
  #quitWait:
    | {
        resolve: (result: Promise<void>) => void;
        reject: (error: unknown) => void;
        until: number;
        timer: ReturnType<typeof setTimeout>;
      }
    | undefined;
  #closed = false;
  /** The error that ended the link without a local close: later quits rethrow it. */
  #dead: KeldCallError | undefined;
  #quitPromise: Promise<void> | undefined;
  /** The one authenticated WorkerLink generation alone allocates nonces. */
  #nextDialogNonce = 1n;
  /** Authenticated lifecycle apply/dispatch ordinals across a parked CALL. */
  #appliedLastWindowClosed = 0;
  #dispatchedLastWindowClosed = 0;
  #handledLastWindowClosed = 0;

  private constructor(link: WorkerLink, windowSource?: WindowSource) {
    this.#link = link;
    this.#windowSource = windowSource;
  }

  /** Only a completed, accepted replay makes the native window mirror observable. */
  get windowSource(): WindowSource | undefined {
    return this.#windowSource;
  }

  /** @internal Observation of this link's existing window admission state. */
  get windowAdmissionOpen(): boolean {
    return (
      !this.#closed &&
      this.#dead === undefined &&
      this.#quitPromise === undefined &&
      this.#windowSource !== undefined &&
      this.#link.callAdmissionOpen
    );
  }

  /** Internal recheck after deferred public readiness publication. */
  desktopReadyFailure(): KeldCallError | undefined {
    try {
      if (this.#windowSource?.desktop() !== undefined) return undefined;
      return linkError(
        "KELD-IPC-005",
        "Selected desktop Ready requires an available Host snapshot. Check the matched Host and SDK before restarting the role.",
      );
    } catch (error) {
      return isCallError(error)
        ? error
        : linkError(
            "KELD-IPC-005",
            "Selected desktop state could not be read.",
          );
    }
  }

  /**
   * Claim authenticated Host LastWindowClosed milestones pre-applied during
   * synchronous Destroy, after JS `closed` but before Destroy returns. The
   * cumulative watermark coalesces older pending milestones into one public
   * callback; their later ring dispatch cannot duplicate the notification.
   */
  consumeAppliedLastWindowClosed(): boolean {
    if (this.#closed) return false;
    if (
      this.#appliedLastWindowClosed <=
      Math.max(this.#dispatchedLastWindowClosed, this.#handledLastWindowClosed)
    )
      return false;
    this.#handledLastWindowClosed = this.#appliedLastWindowClosed;
    return true;
  }

  static async connect(
    link: string,
    handlers: LifecycleHandler,
    runtimeInitPayload?: Uint8Array,
    dispatcher?: OriginalCompatDispatcher,
  ): Promise<LifecycleLink> {
    // A verified schema-two Host sets the role hint before the Guardian spawns
    // Bun. This hint does not grant window authority: the existing authenticated
    // primary link, host Subscribe admission and per-window owner still do that.
    const facadeWindows = nativeFacadeBootSelected;
    const desktopSelected = windowsDesktopSnapshotSelected;
    const originalSelected =
      windowsOriginalDevelopmentSelected && hostLaunchFacts?.schema === 8;
    if (
      originalSelected &&
      (!runtimeProcessFactsSelected ||
        runtimeInitPayload === undefined ||
        dispatcher === undefined)
    )
      throw linkError(
        "KELD-IPC-005",
        "Selected original delivery requires its verified facade dispatcher before Runtime Init.",
      );
    const workerLink = await WorkerLink.open({
      link,
      receive: facadeWindows
        ? {
            ...LIFECYCLE_RECEIVE,
            eventChannels: originalSelected
              ? [LIFECYCLE_CHANNEL, WINDOW_CHANNEL, COMPAT_CONTROL_CHANNEL]
              : [LIFECYCLE_CHANNEL, WINDOW_CHANNEL],
          }
        : LIFECYCLE_RECEIVE,
    });
    const windowSource = facadeWindows
      ? new WindowSource(
          (fact) => handlers.onWindowFact?.(fact),
          desktopSelected,
          originalSelected,
          handlers.onOriginalFinish,
        )
      : undefined;
    const session = new LifecycleLink(workerLink, windowSource);
    if (windowSource) attachMirror(workerLink, windowSource);
    if (originalSelected && windowSource && dispatcher) {
      session.#compatResolver = dispatcher.captureSender;
      const source = new CompatSource(
        COMPAT_CONTROL_CHANNEL,
        windowSource,
        dispatcher.captureSender,
        dispatcher.consume,
        (request) => {
          if (session.#closed && session.#quitWait === undefined) return;
          try {
            void workerLink
              .call(
                COMPAT_CONTROL_CHANNEL,
                encodeCompatControlRequest(request),
                COMPAT_RECEIPT_DEADLINE_MS,
              )
              .then((raw) => {
                if (decodeCompatControlResponse(raw).variant !== "Released")
                  throw linkError(
                    "KELD-IPC-003",
                    "Compat ReleaseConsumed received a different operation's reply.",
                  );
                source.confirmRelease();
                if (!source.hasPendingReleases) session.#sendWaitingQuit();
              })
              .catch((error: unknown) => session.#failCompatReceipt(error));
          } catch (error) {
            session.#failCompatReceipt(error);
          }
        },
      );
      session.#compatSource = source;
      session.#compatPending = attachMirror(workerLink, source, (fact) =>
        source.released(fact),
      );
    }
    let rawReady = false;
    let replayComplete = !facadeWindows;
    let readyFinished = false;
    const maybePublishReady = (): KeldCallError | undefined => {
      if (!rawReady || !replayComplete || readyFinished) return undefined;
      readyFinished = true;
      if (desktopSelected) {
        const failure = session.desktopReadyFailure();
        if (failure !== undefined) return failure;
      }
      handlers.onReady();
      return undefined;
    };
    // A lifecycle EVENT this role cannot decode ends the link (a throwing
    // applier, §4.6) before any listener runs; the listener then dispatches it.
    workerLink.setStateApplier(LIFECYCLE_CHANNEL, (payload) => {
      if (decodeEvent(payload) === "last-window-closed") {
        session.#appliedLastWindowClosed += 1;
      }
    });
    workerLink.onEvent(LIFECYCLE_CHANNEL, (payload) => {
      if (decodeEvent(payload) === "ready") {
        rawReady = true;
        const failure = maybePublishReady();
        if (failure !== undefined) {
          session.close();
          handlers.onLinkDead(failure);
        }
      } else {
        session.#dispatchedLastWindowClosed += 1;
        // A native Destroy may already have claimed this Host milestone
        // before returning to JS. Mark an ordinary event handled *before*
        // application callbacks, which may reenter Destroy or Quit.
        if (
          session.#dispatchedLastWindowClosed > session.#handledLastWindowClosed
        ) {
          session.#handledLastWindowClosed =
            session.#dispatchedLastWindowClosed;
          handlers.onLastWindowClosed();
        }
      }
    });
    workerLink.setCallHandler(ECHO_CHANNEL, (payload) =>
      resolveEchoCall(ECHO_CHANNEL, payload, handlers.onApplicationCall),
    );
    workerLink.onEnd((err: KeldCallError) => {
      session.#takeQuitWait()?.reject(err);
      session.#compatSource?.end();
      session.#compatResolver = undefined;
      session.#compatPending = undefined;
      // onEnd follows the earlier-record drain even when local Quit already
      // marked the session closed. Always release the retained source here.
      windowSource?.end(err);
      if (session.#closed) return;
      session.#closed = true;
      session.#dead = err;
      try {
        handlers.onLinkDead(err);
      } catch {
        // Isolate: a throwing listener must not escape the transport's task.
      }
    });
    handlers.onConnected?.(session);
    if (runtimeInitPayload !== undefined) {
      try {
        // The ordinary allocator yields correlation 1: no Subscribe or app call
        // precedes this private admission handshake on the same WorkerLink.
        decodeRuntimeInitialized(
          await workerLink.call(
            LIFECYCLE_CHANNEL,
            runtimeInitPayload,
            APP_LINK_IO_DEADLINE_MS,
          ),
        );
      } catch (error) {
        session.close();
        throw error;
      }
    }
    if (windowSource) {
      try {
        // Postcard LifecycleRequest::Subscribe { channel } discriminant=1.
        // The channel id itself comes only from the generated table. The Host
        // writes every replayed Created fact before its Subscribed reply on
        // this same authenticated link; call() applies them before settling.
        const request = Uint8Array.of(1, ...encodeVarint(WINDOW_CHANNEL));
        const subscribeBudget =
          desktopSelected || originalSelected
            ? DESKTOP_SUBSCRIBE_DEADLINE_MS
            : APP_LINK_IO_DEADLINE_MS;
        const subscribeUntil = monotonicNow() + subscribeBudget;
        let desktopAtReply = false;
        const reply = await workerLink.call(
          LIFECYCLE_CHANNEL,
          request,
          subscribeBudget,
          desktopSelected
            ? () => {
                desktopAtReply = windowSource.desktop() !== undefined;
              }
            : undefined,
        );
        if (reply.length !== 1 || reply[0] !== 1) {
          throw reply[0] === 2 && reply.length === 2
            ? linkError(
                "KELD-CORE-045",
                `Host refused native window subscription (reason ${reply[1]}). Do not publish facade Ready.`,
              )
            : linkError(
                "KELD-IPC-003",
                "Host returned an invalid native window subscription reply",
              );
        }
        if (desktopSelected && !desktopAtReply) {
          throw linkError(
            "KELD-IPC-005",
            "Host acknowledged selected desktop Subscribe before an available snapshot. Check the matched Host and SDK before restarting the role.",
          );
        }
        if (originalSelected) {
          const remaining = subscribeUntil - monotonicNow();
          if (remaining <= 0)
            throw linkError(
              "KELD-IPC-006",
              "Original subscription deadline expired.",
            );
          const compatReply = await workerLink.call(
            LIFECYCLE_CHANNEL,
            Uint8Array.of(1, ...encodeVarint(COMPAT_CONTROL_CHANNEL)),
            remaining,
          );
          if (compatReply.length !== 1 || compatReply[0] !== 1)
            throw compatReply.length === 2 && compatReply[0] === 2
              ? linkError(
                  "KELD-CORE-045",
                  "Host refused original compat subscription (reason " +
                    compatReply[1] +
                    ").",
                )
              : linkError("KELD-IPC-003", "Invalid compat subscription reply.");
        }
        replayComplete = true;
        const failure = maybePublishReady();
        if (failure !== undefined) throw failure;
      } catch (error) {
        session.close();
        throw error;
      }
    }
    return session;
  }

  /** Bind only genuine private registry contents before any creation callback. */
  materializeCompatFacade(id: number, incarnation: bigint): void {
    if (
      typeof id !== "number" ||
      id < 1 ||
      id > 0xffff_ffff ||
      id % 1 !== 0 ||
      typeof incarnation !== "bigint" ||
      incarnation < 1n ||
      incarnation > 0xffff_ffff_ffff_ffffn
    )
      return;
    const source = this.#compatSource,
      pending = this.#compatPending;
    const resolver = this.#compatResolver;
    if (!source || !pending || !resolver) return;
    const window = stateFreeze({ id, incarnation });
    stateApply(mutateState, this.#link, [
      () => {
        try {
          const sender = resolver(window);
          if (sender === undefined) return;
          pending.visitPending((fact) =>
            source.bindPendingFacade(fact, window, sender),
          );
        } catch {
          const failure = linkError(
            "KELD-IPC-005",
            "Original facade state binding failed.",
          );
          source.abort(failure);
          throw failure;
        }
      },
    ]);
  }

  /** One existing app-link call; Host rechecks exact role, target and topic grant. */
  callCompatDelivery(
    request: CompatDeliveryRequest,
    current: () => boolean,
  ): Promise<void> {
    // Validate and copy synchronously, before application send returns.
    const payload = encodeCompatControlRequest(request);
    if (!this.windowAdmissionOpen || !this.#compatSource || !current())
      return Promise.reject(
        this.#dead ??
          linkError(
            "KELD-CORE-043",
            "Original compat target is no longer current.",
          ),
      );
    return this.#link
      .call(COMPAT_CONTROL_CHANNEL, payload, COMPAT_RECEIPT_DEADLINE_MS)
      .then(
        (raw) => {
          let response: ReturnType<typeof decodeCompatControlResponse>;
          try {
            response = decodeCompatControlResponse(raw);
            if (response.variant !== "Deliver")
              throw linkError(
                "KELD-IPC-003",
                "Compat delivery received a release reply.",
              );
          } catch (error) {
            this.#failCompatReceipt(error);
            throw error;
          }
          // A checked Host refusal settles this operation without poisoning
          // healthy admission. It is not a missing or malformed receipt.
          if (response.disposition.variant === "Refused")
            throw linkError(
              response.disposition.error.code,
              response.disposition.error.message,
            );
        },
        (error: unknown) => {
          // A Worker-validated bad receipt has no retained REPLY to decode.
          // Only this exact link's local terminal rejection has that meaning:
          // an earlier Host ERR (including code 022) keeps its own identity.
          const terminal = stateCallTerminalFailure(this.#link, error);
          if (isLocalCallTimeout(error) || terminal !== undefined)
            this.#failCompatReceipt(terminal ?? error);
          throw terminal ?? error;
        },
      );
  }

  /** Synchronous Electron constructor/Destroy over the existing authenticated link. */
  callWindowBlocking(request: WindowRequest): WindowResponse {
    if (this.#closed || !this.#windowSource) {
      throw (
        this.#dead ??
        linkError(
          "KELD-CORE-045",
          "this role has no live native window subscription",
        )
      );
    }
    const deadlineMs =
      process.platform === "win32" && request.variant === "CreateWithPreload"
        ? WINDOWS_ORIGINAL_CREATE_WAIT_MS
        : APP_LINK_IO_DEADLINE_MS;
    return decodeWindowResponse(
      this.#link.callBlocking(
        WINDOW_CHANNEL,
        encodeWindowRequest(request),
        deadlineMs,
      ),
    );
  }

  /** Non-blocking state changes and close verdicts share the same window owner. */
  callWindow(request: WindowRequest): Promise<WindowResponse> {
    if (this.#closed || !this.#windowSource) {
      return Promise.reject(
        this.#dead ??
          linkError(
            "KELD-CORE-045",
            "this role has no live native window subscription",
          ),
      );
    }
    return this.#link
      .call(
        WINDOW_CHANNEL,
        encodeWindowRequest(request),
        APP_LINK_IO_DEADLINE_MS,
      )
      .then(decodeWindowResponse);
  }

  /**
   * Sends the role's Quit without parking (PANEL-P2: `app.quit` returns
   * immediately) and closes the link once its REPLY or typed failure settles
   * (GH-527 §4.9). Resolves on `LifecycleResponse::Quit`; a host ERR rejects
   * with that error, any other REPLY with `KELD-IPC-003`. Concurrent calls
   * share one Quit.
   */
  quit(): Promise<void> {
    if (this.#quitPromise) return this.#quitPromise;
    if (this.#closed) {
      return Promise.reject(
        this.#dead ?? kipcError("KELD-IPC-001", "session is closed"),
      );
    }
    this.#closed = true;
    if (this.#compatSource?.hasPendingReleases) {
      const { promise, resolve, reject } = Promise.withResolvers<void>();
      const until = monotonicNow() + APP_LINK_IO_DEADLINE_MS;
      const timer = setTimeout(() => {
        this.#failCompatReceipt(
          linkError(
            "KELD-IPC-006",
            "Quit deadline expired waiting for compat release.",
          ),
        );
      }, APP_LINK_IO_DEADLINE_MS);
      this.#quitWait = { resolve, reject, until, timer };
      this.#quitPromise = promise;
    } else {
      this.#quitPromise = quitAndCloseLink(this.#link, APP_LINK_IO_DEADLINE_MS);
    }
    return this.#quitPromise;
  }

  #takeQuitWait() {
    const waiting = this.#quitWait;
    if (waiting) {
      this.#quitWait = undefined;
      clearTimeout(waiting.timer);
    }
    return waiting;
  }

  #sendWaitingQuit(): void {
    const waiting = this.#takeQuitWait();
    if (!waiting) return;
    const remaining = waiting.until - monotonicNow();
    if (remaining <= 0) {
      waiting.reject(
        linkError("KELD-IPC-006", "Quit release deadline expired."),
      );
      this.#link.close();
      return;
    }
    waiting.resolve(quitAndCloseLink(this.#link, remaining));
  }

  #failCompatReceipt(error: unknown): void {
    const receiptFailure = stateCallTerminalFailure(this.#link, error) ?? error;
    const operationFailure = isCallError(receiptFailure)
      ? receiptFailure
      : linkError(
          "KELD-IPC-005",
          "Compat terminal receipt could not be confirmed.",
        );
    let failure = operationFailure;
    try {
      // close owns the existing first-terminal CAS. The state mutation
      // boundary returns that canonical winner even if the Worker won first.
      stateApply(mutateState, this.#link, [
        () => stateApply(closeWorker, this.#link, []),
      ]);
    } catch (terminal) {
      if (isCallError(terminal)) failure = terminal;
    }
    failure = this.#dead ??= failure;
    this.#compatSource?.abort(failure);
    // A Quit already waiting for this release keeps its operation-specific
    // receipt failure; later calls observe the shared canonical terminal.
    this.#takeQuitWait()?.reject(operationFailure);
    this.#closed = true;
  }

  /** Package-private outbound FS call, admitted only while this session is open. */
  callFs(payload: Uint8Array): Promise<Uint8Array> {
    if (this.#closed || this.#quitPromise !== undefined) {
      return Promise.reject(
        this.#dead ?? kipcError("KELD-IPC-001", "session is closed"),
      );
    }
    return this.#link.call(FS_CHANNEL, payload, APP_LINK_IO_DEADLINE_MS);
  }

  /** Package-private auth call with an explicit finite caller reply deadline. */
  callAuth(payload: Uint8Array, deadlineMs: number): Promise<Uint8Array> {
    if (this.#closed || this.#quitPromise !== undefined) {
      return Promise.reject(
        this.#dead ?? kipcError("KELD-IPC-001", "session is closed"),
      );
    }
    return this.#link.call(AUTH_CHANNEL, payload, deadlineMs);
  }

  /** Async native Message uses the existing authenticated WorkerLink. A
   * timeout posts a fresh Cancel CALL(c_cancel); its acknowledgement never
   * substitutes for the original terminal CALL(c_original). */
  async callMessageDialog(
    parent: WindowRef | null,
    options: MessageOptions,
  ): Promise<DialogReplyV1> {
    return this.#callNativeDialog(
      (nonce) => ({
        variant: "Message",
        nonce,
        parent,
        options,
      }),
      "Message",
    );
  }

  /** Only the transport invocation blocks; Message policy and cancellation
   * remain owned by the same private path as all asynchronous dialogs. */
  callMessageDialogBlocking(
    parent: WindowRef | null,
    options: MessageOptions,
  ): DialogReplyV1 {
    return this.#callNativeDialog(
      (nonce) => ({ variant: "Message", nonce, parent, options }),
      "Message",
      true,
    );
  }

  /** Both file operations use the same role nonce high-water, Guard and
   * WorkerLink correlations as Message; no second file-dialog channel. */
  async callFileDialog(
    variant: "Open" | "Save",
    parent: WindowRef | null,
    options: OpenDialogOptions | SaveDialogOptions,
  ): Promise<DialogReplyV1> {
    return this.#callNativeDialog(
      (nonce) =>
        variant === "Open"
          ? { variant, nonce, parent, options: options as OpenDialogOptions }
          : { variant, nonce, parent, options: options as SaveDialogOptions },
      variant,
    );
  }

  #callNativeDialog(
    request: (nonce: bigint) => DialogRequestV1,
    expected: "Message" | "Open" | "Save",
    blocking: true,
  ): DialogReplyV1;
  #callNativeDialog(
    request: (nonce: bigint) => DialogRequestV1,
    expected: "Message" | "Open" | "Save",
    blocking?: false,
  ): Promise<DialogReplyV1>;
  #callNativeDialog(
    request: (nonce: bigint) => DialogRequestV1,
    expected: "Message" | "Open" | "Save",
    blocking = false,
  ): DialogReplyV1 | Promise<DialogReplyV1> {
    if (this.#closed || this.#quitPromise !== undefined) {
      throw this.#dead ?? linkError("KELD-IPC-001", "session is closed");
    }
    if (this.#nextDialogNonce > 0xffff_ffff_ffff_ffffn) {
      throw linkError(
        "KELD-IPC-003",
        "dialog generation nonce exhausted; restart the role",
      );
    }
    const nonce = this.#nextDialogNonce++;
    const payload = encodeDialogRequest(request(nonce));
    const deadlineMs = 600_000;
    const receive = (raw: Uint8Array): DialogReplyV1 => {
      let value: DialogReplyV1;
      try {
        value = decodeDialogReply(raw);
      } catch {
        throw linkError(
          "KELD-IPC-003",
          "native dialog reply could not be decoded",
        );
      }
      if (value.variant !== expected) {
        throw linkError(
          "KELD-IPC-003",
          "native dialog original correlation received a different operation's reply",
        );
      }
      return value;
    };
    const fail = (error: unknown): never => {
      // A role-local timeout does not prove whether the Host opened a sheet.
      // Never replay the original effect, and do not await Cancel from a
      // synchronous caller or overwrite its original typed failure.
      if (!this.#closed && isLocalCallTimeout(error)) {
        const cancel = encodeDialogRequest({ variant: "Cancel", nonce });
        void this.#link
          .call(DIALOG_CHANNEL, cancel, APP_LINK_IO_DEADLINE_MS)
          .then(decodeDialogReply)
          .catch(() => {
            // Link failure independently retires the generation. The Host
            // cleanup is not claimed from this best-effort relay.
          });
      }
      throw error;
    };
    try {
      if (blocking) {
        return receive(
          this.#link.callBlocking(DIALOG_CHANNEL, payload, deadlineMs),
        );
      }
      return this.#link
        .call(DIALOG_CHANNEL, payload, deadlineMs)
        .then(receive)
        .catch(fail);
    } catch (error) {
      return fail(error);
    }
  }

  close(): void {
    if (this.#closed) return;
    this.#closed = true;
    this.#link.close();
  }
}
