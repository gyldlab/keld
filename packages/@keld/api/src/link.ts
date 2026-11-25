import {
  encodeMenuRequest,
  decodeMenuInstallReceipt,
  type MenuRequestV1,
  type MenuInstallReceipt,
} from "./menu.generated.ts";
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

import {
  decodeRuntimeInitialized,
  decodeLifecycleEvent as decodeEvent,
  decodeMenuQuitIntent,
  decodeMenuQuitReply,
  encodeMenuQuitRequest,
  validateMenuQuitReplyForRequest,
  validateMenuQuitQueryReply,
  type MenuQuitOperation,
  type MenuQuitReply,
} from "@keld/kipc/runtime-process-facts";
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
import { attachMirror } from "./mirror.ts";
import { WindowSource } from "./window-source.ts";
import {
  MenuQuitCloseObservation,
  type MenuQuitCloseFact,
} from "./menu-quit-close-observation.ts";
import { CompatSource, type CompatConsumer } from "./compat-source.ts";
import {
  decodeCompatControlResponse,
  encodeCompatControlRequest,
  type CompatControlRequest,
  type CompatControlResponse,
} from "@keld/kipc/compat-control";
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
  MENU_CHANNEL,
  LIFECYCLE_CHANNEL,
  WINDOW_CHANNEL,
  WorkerLink,
  encodeVarint,
  kipcError,
  linkError,
  nativeFacadeBootSelected,
  runtimeProcessFactsSelected,
  hostLaunchFacts,
  isCallError,
  quitAndCloseLink,
  stateApply,
  stateFreeze,
  type KeldCallError,
  type WorkerReceiveTable,
} from "@keld/kipc";

export type { LifecycleEventName } from "@keld/kipc/runtime-process-facts";

export type LifecycleHandler = {
  /** Endpoint consumer of native-stamped facts; never an authority minter. */
  onCompatEvent?: CompatConsumer;
  onCompatError?: (error: unknown) => void;
  onReady: () => void;
  /** Native milestone carries its exact app-link owner, like quit-requested. */
  onLastWindowClosed: (session: LifecycleLink) => void;
  /** Scoped Host intent; the captured live session is rechecked by the consumer. */
  onQuitRequested?: (session: LifecycleLink) => void;
  /** Actual authenticated correlated native MenuOnly intent. */
  onMenuQuitIntent?: (session: LifecycleLink, intent: bigint) => void;
  /** The singleton belongs to @keld/api before a Ready callback may construct. */
  onConnected?: (session: LifecycleLink) => void;
  /** Host-owned window facts, dispatched only after the mirror applied them. */
  onWindowFact?: (fact: WindowEvent) => void;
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

/**
 * Window response decoding must use the pre-application native Promise
 * settlement method. A post-preload override must not forge a Host reply.
 */
const trustedWindowLinkThen = Promise.prototype.then;

/**
 * The role's one app-link, owned by the GH-527 transport Worker: lifecycle
 * EVENTs, host Echo CALLs, and the role's Quit. Pings are answered by the
 * Worker.
 */
export class LifecycleLink {
  readonly #link: WorkerLink;
  readonly #windowSource: WindowSource | undefined;
  #compatSource: CompatSource | undefined;
  #closed = false;
  /** The error that ended the link without a local close: later quits rethrow it. */
  #dead: Error | undefined;
  #quitPromise: Promise<void> | undefined;
  /** The one authenticated WorkerLink generation alone allocates nonces. */
  #nextDialogNonce = 1n;
  /** Authenticated lifecycle apply/dispatch ordinals across a parked CALL. */
  #appliedLastWindowClosed = 0;
  #dispatchedLastWindowClosed = 0;
  #handledLastWindowClosed = 0;
  readonly #menuSelected = hostLaunchFacts?.schema === 9;
  #menuTerminal = false;
  #menuUnresolved = false;
  #menuCallBusy = false;
  #menuUncertain: Exclude<MenuQuitOperation, { variant: "Query" }> | undefined;
  #menuClose: MenuQuitCloseObservation | undefined;

  private constructor(link: WorkerLink, windowSource?: WindowSource) {
    this.#link = link;
    this.#windowSource = windowSource;
  }

  /** Only a completed, accepted replay makes the native window mirror observable. */
  get windowSource(): WindowSource | undefined {
    return this.#windowSource;
  }

  /** @internal The existing role/link owns this observation, not a new generation mint. */
  get windowAdmissionOpen(): boolean {
    return (
      !this.#closed &&
      this.#dead === undefined &&
      this.#quitPromise === undefined &&
      !this.#menuTerminal &&
      this.#windowSource !== undefined &&
      this.#link.callAdmissionOpen
    );
  }

  /** @internal Retire only this original link with its actual post-handoff cause. */
  retireWindowHandoffFailure(error: Error): void {
    this.#dead ??= error;
    this.#closed = true;
    // Existing onEnd still disposes Sources after the earlier ring records drain.
    this.#link.close();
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
  ): Promise<LifecycleLink> {
    // A verified schema-two Host sets the role hint before the Guardian spawns
    // Bun. This hint does not grant window authority: the existing authenticated
    // primary link, host Subscribe admission and per-window owner still do that.
    const facadeWindows = nativeFacadeBootSelected;
    if (
      hostLaunchFacts?.schema === 9 &&
      (!facadeWindows ||
        !runtimeProcessFactsSelected ||
        runtimeInitPayload === undefined)
    )
      throw linkError(
        "KELD-IPC-005",
        "MenuOnly requires qualified pre-app native facade admission",
      );
    const workerLink = await WorkerLink.open({
      link,
      receive: facadeWindows
        ? {
            ...LIFECYCLE_RECEIVE,
            eventChannels: [
              LIFECYCLE_CHANNEL,
              WINDOW_CHANNEL,
              COMPAT_CONTROL_CHANNEL,
            ],
          }
        : LIFECYCLE_RECEIVE,
    });
    const windowSource = facadeWindows
      ? new WindowSource((fact) => {
          session.#menuClose?.observe(fact);
          handlers.onWindowFact?.(fact);
        })
      : undefined;
    const session = new LifecycleLink(workerLink, windowSource);
    const lifecycleEvent = (payload: Uint8Array) => {
      if (session.#menuSelected && payload[0] === 3)
        return {
          kind: "menu-intent" as const,
          intent: decodeMenuQuitIntent(payload),
        };
      const kind = decodeEvent(payload);
      if (session.#menuSelected && kind === "quit-requested")
        throw linkError(
          "KELD-IPC-003",
          "legacy native Quit intent is invalid for MenuOnly",
        );
      return { kind };
    };
    if (windowSource) attachMirror(workerLink, windowSource);
    if (windowSource) {
      const compatSource: CompatSource = new CompatSource(
        COMPAT_CONTROL_CHANNEL,
        windowSource,
        (event, current, retained) =>
          handlers.onCompatEvent?.(event, current, retained) ?? {
            variant: "NoListener",
          },
        (request) => {
          if (session.#closed) return;
          void workerLink
            .call(
              COMPAT_CONTROL_CHANNEL,
              encodeCompatControlRequest(request),
              APP_LINK_IO_DEADLINE_MS,
            )
            .then((raw) => {
              if (decodeCompatControlResponse(raw).variant !== "Released")
                throw linkError(
                  "KELD-IPC-003",
                  "compat release received a delivery terminal",
                );
            })
            .catch((error: unknown) => {
              // Unconfirmed release never refunds Host capacity or retries.
              session.close();
              try {
                handlers.onCompatError?.(error);
              } catch {
                /* diagnostic only */
              }
            });
        },
        () =>
          session.windowAdmissionOpen && session.#compatSource === compatSource,
      );
      session.#compatSource = compatSource;
      attachMirror(workerLink, compatSource);
    }
    let rawReady = false;
    let replayComplete = !facadeWindows;
    let readyPublished = false;
    const maybePublishReady = (): void => {
      if (!rawReady || !replayComplete || readyPublished) return;
      readyPublished = true;
      handlers.onReady();
    };
    // A lifecycle EVENT this role cannot decode ends the link (a throwing
    // applier, §4.6) before any listener runs; the listener then dispatches it.
    workerLink.setStateApplier(LIFECYCLE_CHANNEL, (payload) => {
      if (lifecycleEvent(payload).kind === "last-window-closed") {
        session.#appliedLastWindowClosed += 1;
      }
    });
    workerLink.onEvent(LIFECYCLE_CHANNEL, (payload) => {
      const value = lifecycleEvent(payload);
      if (value.kind === "menu-intent") {
        if (readyPublished && session.menuOnlyAdmissionOpen)
          handlers.onMenuQuitIntent?.(session, value.intent);
        return;
      }
      const event = value.kind;
      if (event === "ready") {
        rawReady = true;
        maybePublishReady();
      } else if (event === "quit-requested") {
        // A buffered old/terminal event cannot become a successor's app effect.
        // The API owner additionally selects the exact original composition.
        if (readyPublished && session.windowAdmissionOpen)
          handlers.onQuitRequested?.(session);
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
          handlers.onLastWindowClosed(session);
        }
      }
    });
    workerLink.setCallHandler(ECHO_CHANNEL, (payload) =>
      resolveEchoCall(ECHO_CHANNEL, payload, handlers.onApplicationCall),
    );
    workerLink.onEnd((err: KeldCallError) => {
      session.#compatSource?.end();
      session.#menuClose?.end();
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
        const reply = await workerLink.call(
          LIFECYCLE_CHANNEL,
          request,
          APP_LINK_IO_DEADLINE_MS,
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
        const compatReply = await workerLink.call(
          LIFECYCLE_CHANNEL,
          Uint8Array.of(1, ...encodeVarint(COMPAT_CONTROL_CHANNEL)),
          APP_LINK_IO_DEADLINE_MS,
        );
        if (compatReply.length !== 1 || compatReply[0] !== 1)
          throw linkError(
            "KELD-CORE-045",
            "Host refused the compat subscription",
          );
        replayComplete = true;
        maybePublishReady();
      } catch (error) {
        session.close();
        throw error;
      }
    }
    return session;
  }

  /** Existing single-link carriage; native/role/Guard admission remains Host-owned. */
  async callCompat(
    request: CompatControlRequest,
    current: () => boolean,
    payload = encodeCompatControlRequest(request),
  ): Promise<CompatControlResponse> {
    if (
      this.#closed ||
      this.#quitPromise !== undefined ||
      !this.#compatSource ||
      !current()
    )
      throw (
        this.#dead ??
        linkError(
          "KELD-CORE-043",
          "compat original target is no longer current",
        )
      );
    if (!current())
      throw linkError(
        "KELD-CORE-043",
        "compat target retired before link admission",
      );
    const raw = await this.#link.call(
      COMPAT_CONTROL_CHANNEL,
      payload,
      APP_LINK_IO_DEADLINE_MS,
    );
    const response = decodeCompatControlResponse(raw);
    const expected =
      request.variant === "ReleaseConsumed" ? "Released" : "Deliver";
    if (response.variant !== expected) {
      this.close();
      throw linkError(
        "KELD-IPC-003",
        "compat reply variant does not match its operation",
      );
    }
    return response;
  }

  /** @internal Observe the existing unique, authenticated document association.
   * This reads the compat owner; it grants no delivery or filesystem authority. */
  captureCurrentWindowDocument(
    ref: Readonly<WindowRef>,
  ):
    | Readonly<{ webview: number; navigation: number; current(): boolean }>
    | undefined {
    const source = this.#compatSource;
    if (!this.windowAdmissionOpen || !source) return undefined;
    const selected = source.captureForWindow(ref);
    if (!selected) return undefined;
    return stateFreeze({
      webview: selected.webview,
      navigation: selected.navigation,
      current: (): boolean =>
        this.windowAdmissionOpen &&
        this.#compatSource === source &&
        selected.current(),
    });
  }

  /** Target an existing native document from this link's single Host-fact map.
   * The outbound call carries the exact captured view/navigation; a newer
   * window or document cannot inherit this event after an async link yield.
   */
  sendToCurrentWindow(
    ref: Readonly<WindowRef>,
    topic: string,
    payload: Uint8Array,
    sessionCurrent: () => boolean,
  ): Promise<void> {
    const selected = this.captureCurrentWindowDocument(ref);
    if (
      !selected ||
      this.#closed ||
      this.#quitPromise !== undefined ||
      !sessionCurrent()
    ) {
      throw linkError(
        "KELD-CORE-043",
        "no unique current Host-authenticated renderer target",
      );
    }
    const { webview, navigation } = selected;
    const request: CompatControlRequest = {
      variant: "DeliverToOriginalDocument",
      webview,
      navigation,
      topic,
      payload,
    };
    // Encode before yielding and before returning to the original caller.
    // An invalid channel or endpoint cannot become an unhandled async reject.
    const encoded = encodeCompatControlRequest(request);
    const current = (): boolean =>
      !this.#closed &&
      this.#quitPromise === undefined &&
      sessionCurrent() &&
      selected.current();
    return this.callCompat(request, current, encoded).then((reply) => {
      if (
        reply.variant !== "Deliver" ||
        reply.disposition.variant !== "Consumed"
      ) {
        throw linkError(
          "KELD-CORE-043",
          "original renderer event was not confirmed consumed by its current document",
        );
      }
    });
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
    return decodeWindowResponse(
      this.#link.callBlocking(
        WINDOW_CHANNEL,
        encodeWindowRequest(request),
        APP_LINK_IO_DEADLINE_MS,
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
    // The raw WorkerLink Promise is the only completion source. Do not trust
    // a late, application-replaced Promise.prototype.then to decode a fake reply.
    return stateApply(
      trustedWindowLinkThen,
      this.#link.call(
        WINDOW_CHANNEL,
        encodeWindowRequest(request),
        APP_LINK_IO_DEADLINE_MS,
      ),
      [decodeWindowResponse],
    ) as Promise<WindowResponse>;
  }

  /** Immutable Host selection plus the existing authenticated live window link. */
  get menuOnlyAdmissionOpen(): boolean {
    return (
      this.#menuSelected &&
      !this.#menuUnresolved &&
      runtimeProcessFactsSelected &&
      nativeFacadeBootSelected &&
      this.windowAdmissionOpen
    );
  }

  /** Caller owns this role's current GH531 observation. Not a window grant. */
  noteMenuQuitVeto(window: WindowRef, closeSeq: bigint): void {
    this.#menuClose?.vetoApplied(window, closeSeq);
  }

  observeMenuQuitClose(
    sequence: bigint,
    window: WindowRef,
    closeSeq: bigint,
  ): Promise<MenuQuitCloseFact> {
    const observation = this.#menuClose;
    if (!observation || !this.menuOnlyAdmissionOpen)
      return Promise.resolve("Unknown");
    return observation.wait(sequence, window, closeSeq);
  }

  /** One bounded Call through the existing WorkerLink. Never probe an old peer. */
  async callMenuQuit(
    operation: Exclude<MenuQuitOperation, { variant: "Query" }>,
  ): Promise<MenuQuitReply> {
    if (
      !this.menuOnlyAdmissionOpen ||
      this.#menuCallBusy ||
      this.#menuUncertain
    )
      throw linkError(
        "KELD-IPC-005",
        "MenuOnly call is not admitted or a prior outcome is unresolved",
      );
    const payload = encodeMenuQuitRequest(operation);
    if (operation.variant === "SweepClose") {
      const prior = this.#menuClose;
      if (
        prior &&
        (prior.sequence !== operation.sequence ||
          prior.window.id !== operation.window.id ||
          prior.window.incarnation !== operation.window.incarnation)
      )
        throw linkError(
          "KELD-IPC-005",
          "another exact MenuOnly sweep owns observation",
        );
      this.#menuClose ??= new MenuQuitCloseObservation(
        operation.sequence,
        operation.window,
      );
    }
    this.#menuCallBusy = true;
    try {
      let raw: Uint8Array;
      try {
        raw = await this.#link.call(
          LIFECYCLE_CHANNEL,
          payload,
          APP_LINK_IO_DEADLINE_MS,
        );
      } catch (error) {
        // WorkerLink posts CALL then abandon on its one FIFO. The Worker
        // never removes a queued write on abandon. WriteQueue poisons on
        // partial failure. A subsequent same-link Query reply therefore
        // follows the original write, or this link fails closed.
        if (
          this.menuOnlyAdmissionOpen &&
          isCallError(error) &&
          error.code === "KELD-IPC-006" &&
          error.origin !== "peer"
        )
          this.#menuUncertain = operation;
        throw error;
      }
      const reply = decodeMenuQuitReply(raw);
      validateMenuQuitReplyForRequest(operation, reply);
      // A direct no-admission Begin receipt is not the Core owner's ordered
      // absence barrier. Retain the exact operation for one explicit Query.
      if (
        operation.variant === "Begin" &&
        reply.phase.variant === "NotAdmitted"
      )
        this.#menuUncertain = operation;
      this.#acceptMenuQuitReply(operation, reply);
      return reply;
    } finally {
      this.#menuCallBusy = false;
    }
  }

  /** One ordered, read-only reconciliation after a local Call timeout or exact unadmitted Begin receipt. */
  async queryMenuQuit(
    original: Exclude<MenuQuitOperation, { variant: "Query" }>,
    query: Extract<MenuQuitOperation, { variant: "Query" }>,
  ): Promise<MenuQuitReply> {
    if (
      !this.menuOnlyAdmissionOpen ||
      this.#menuCallBusy ||
      this.#menuUncertain !== original ||
      query.sequence !== original.sequence ||
      query.receipt_kind.variant !== original.variant
    )
      throw linkError(
        "KELD-IPC-005",
        "no exact ordered MenuOnly reconciliation is available",
      );
    this.#menuCallBusy = true;
    // Spend the sole Query before yielding, retain the uncertainty on failure.
    this.#menuUncertain = undefined;
    try {
      const raw = await this.#link.call(
        LIFECYCLE_CHANNEL,
        encodeMenuQuitRequest(query),
        APP_LINK_IO_DEADLINE_MS,
      );
      const reply = decodeMenuQuitReply(raw);
      validateMenuQuitQueryReply(original, query, reply);
      this.#acceptMenuQuitReply(original, reply);
      return reply;
    } catch (error) {
      // Do not make an unresolved original replayable or start another Query.
      // Unknown menu outcome is not proof of a terminal reserve.
      this.#menuUnresolved = true;
      this.#menuClose?.end();
      throw error;
    } finally {
      this.#menuCallBusy = false;
    }
  }

  #acceptMenuQuitReply(
    operation: Exclude<MenuQuitOperation, { variant: "Query" }>,
    reply: MenuQuitReply,
  ): void {
    if (
      (operation.variant === "Settle" ||
        operation.variant === "RetireUnadmitted") &&
      reply.phase.variant === "Settled"
    ) {
      this.#menuClose?.end();
      this.#menuClose = undefined;
    }
    if (
      operation.variant === "Commit" &&
      reply.phase.variant === "Accepted" &&
      reply.receipt.variant === "Accepted"
    ) {
      // Host owns the terminal tail and natural exit. Never close or kill it here.
      this.#menuTerminal = true;
      this.#menuClose?.end();
    }
  }

  /** One bounded guarded install, with the actual Host generation as its receipt. */
  callMenu(request: MenuRequestV1): Promise<MenuInstallReceipt> {
    if (this.#closed || this.#quitPromise !== undefined) {
      return Promise.reject(
        this.#dead ??
          linkError("KELD-IPC-005", "menu installation link has ended"),
      );
    }
    const payload = encodeMenuRequest(request);
    return this.#link
      .call(MENU_CHANNEL, payload, APP_LINK_IO_DEADLINE_MS)
      .then(decodeMenuInstallReceipt);
  }

  /**
   * Sends the role's Quit without parking (PANEL-P2: `app.quit` returns
   * immediately) and closes the link once its REPLY or typed failure settles
   * (GH-527 §4.9). Resolves on `LifecycleResponse::Quit`; a host ERR rejects
   * with that error, any other REPLY with `KELD-IPC-003`. Concurrent calls
   * share one Quit.
   */
  quit(): Promise<void> {
    if (this.#menuSelected)
      return Promise.reject(
        linkError("KELD-IPC-005", "legacy Quit is forbidden for MenuOnly"),
      );
    if (this.#quitPromise) return this.#quitPromise;
    if (this.#closed) {
      return Promise.reject(
        this.#dead ?? kipcError("KELD-IPC-001", "session is closed"),
      );
    }
    this.#closed = true;
    this.#quitPromise = quitAndCloseLink(this.#link, APP_LINK_IO_DEADLINE_MS);
    return this.#quitPromise;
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
      throw this.#dead ?? kipcError("KELD-IPC-001", "session is closed");
    }
    if (this.#nextDialogNonce > 0xffff_ffff_ffff_ffffn) {
      throw kipcError(
        "KELD-IPC-003",
        "dialog generation nonce exhausted; restart the role",
      );
    }
    const nonce = this.#nextDialogNonce++;
    const payload = encodeDialogRequest(request(nonce));
    const deadlineMs = 600_000;
    const receive = (raw: Uint8Array): DialogReplyV1 => {
      const value = decodeDialogReply(raw);
      if (value.variant !== expected) {
        throw kipcError(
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
      if (
        !this.#closed &&
        (error as { code?: unknown } | null)?.code === "KELD-IPC-006"
      ) {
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
    this.#compatSource?.end();
    this.#menuClose?.end();
    this.#link.close();
  }
}
