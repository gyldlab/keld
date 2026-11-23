/**
 * Electron ipcMain registration and the selected original-document consumer.
 * The existing EventEmitter owns listeners; invoke handlers remain separate.
 * Only the graph-verified pre-user facade import installs the canonical consumer.
 * Core/native retain exact document, role and topic Guard authority.
 */
import { EventEmitter } from "node:events";
import { stateMap, stateMapDelete, stateMapHas, stateMapSet } from "@keld/kipc";
import type { WebContents } from "./browser-window.ts";
import type { OriginalCompatDispatcher } from "@keld/api/internal/link";
import { invokeOriginalCompat } from "@keld/api/internal/app";
import { encodeCompatControlRequest } from "@keld/kipc/compat-control";
import {
  CompatCodecError,
  decodeEndpointArguments,
  encodeEndpointArguments,
} from "@keld/kipc/endpoint-value-codec";
import { refuse } from "./unsupported.ts";

/** Native document metadata for the original admitted message. */
export interface WebFrameMain {
  readonly url: string;
  readonly origin: string;
}

/**
 * Selected original-document event from the authenticated canonical source.
 * processId/frameId remain typed refusals until native identities exist.
 * Window, navigation and OS IDs never substitute for those fields.
 * Synchronous returnValue and transferred ports remain outside this send slice.
 */
export interface IpcMainEvent {
  readonly type: "frame";
  readonly processId: number;
  readonly frameId: number;
  readonly sender: WebContents;
  readonly senderFrame: WebFrameMain | null;
  reply(channel: string, ...args: unknown[]): void;
}

/**
 * Electron `IpcMainInvokeEvent` (`docs/api/structures/ipc-main-invoke-event.md`
 * at the pin); a type only, minted by GH-547.
 */
export interface IpcMainInvokeEvent {
  readonly type: "frame";
  readonly processId: number;
  readonly frameId: number;
  readonly sender: WebContents;
  readonly senderFrame: WebFrameMain | null;
}

/**
 * A main-process message listener. Message arguments stay `unknown` until the
 * GH-544 endpoint codec names the supported value domain.
 */
export type IpcMainListener = (event: IpcMainEvent, ...args: unknown[]) => void;

/** An invoke handler. Its return value becomes a reply only once GH-547 dispatches invokes. */
export type IpcMainInvokeHandler = (
  event: IpcMainInvokeEvent,
  ...args: unknown[]
) => unknown;

/** The public `ipcMain` surface (`docs/api/ipc-main.md` at the pin). */
export interface IpcMain extends EventEmitter {
  on(channel: string, listener: IpcMainListener): this;
  once(channel: string, listener: IpcMainListener): this;
  addListener(channel: string, listener: IpcMainListener): this;
  off(channel: string, listener: IpcMainListener): this;
  removeListener(channel: string, listener: IpcMainListener): this;
  removeAllListeners(channel?: string): this;
  handle(channel: string, listener: IpcMainInvokeHandler): void;
  handleOnce(channel: string, listener: IpcMainInvokeHandler): void;
  removeHandler(channel: string): void;
}

class IpcMainImpl extends EventEmitter implements IpcMain {
  /** One invoke handler per channel, separate from the listener registry. */
  readonly #invokeHandlers = stateMap<string, IpcMainInvokeHandler>();

  constructor() {
    super();
    // Electron: a message on the channel named "error" must not raise the
    // EventEmitter unhandled-error exception in the main process.
    this.on("error", () => {});
  }

  // Own properties, as in Electron, so `const { handle } = ipcMain` stays bound.
  handle = (channel: string, listener: IpcMainInvokeHandler): void => {
    // Electron checks for a second handler before it checks the type.
    if (stateMapHas(this.#invokeHandlers, channel)) {
      throw new Error(
        `KELD-COMPAT-098: Attempted to register a second handler for '${channel}'. Call ipcMain.removeHandler('${channel}') before registering a replacement; Electron keeps one invoke handler per channel.`,
      );
    }
    if (typeof listener !== "function") {
      throw new TypeError(
        `KELD-COMPAT-099: Expected handler to be a function, but found type '${typeof listener}'. Pass the invoke handler function as the second argument of ipcMain.handle(channel, handler).`,
      );
    }
    stateMapSet(this.#invokeHandlers, channel, listener);
  };

  handleOnce = (channel: string, listener: IpcMainInvokeHandler): void => {
    // Pinned Electron wraps without checking `listener`; the wrapper removes
    // itself before the first call. Nothing invokes it in this slice.
    this.handle(channel, (event, ...args) => {
      this.removeHandler(channel);
      return listener(event, ...args);
    });
  };

  removeHandler(channel: string): void {
    stateMapDelete(this.#invokeHandlers, channel);
  }
}

/** The one main-process `ipcMain`, shared by the named and default `electron` exports. */
export const ipcMain: IpcMain = new IpcMainImpl();

function reportDeliveryError(error: unknown): void {
  try {
    console.error("KELD ipcMain delivery failed:", error);
  } catch {}
}

/** @internal Only the verified bootstrap installs this exact consumer. */
export const consumeOriginalRendererMessage: OriginalCompatDispatcher["consume"] =
  (event, window, capturedSender, current) => {
    const sender = capturedSender as WebContents;
    let args: unknown[];
    try {
      args = decodeEndpointArguments(event.payload);
    } catch (error) {
      const code =
        error instanceof CompatCodecError ? error.code : "KELD-COMPAT-101";
      return {
        variant: "Refused",
        error: {
          code,
          message:
            code +
            ": renderer arguments are invalid. Fix endpoint values or limits.",
        },
      };
    }
    const webview = event.webview,
      navigation = event.navigation;
    const url = event.url,
      origin = event.origin;
    const eligible = (): boolean => current(window, webview, navigation);
    const hostEvent: IpcMainEvent = {
      type: "frame",
      sender,
      get processId(): number {
        return refuse("property", "IpcMainEvent.processId", "GH-466");
      },
      get frameId(): number {
        return refuse("property", "IpcMainEvent.frameId", "GH-466");
      },
      get senderFrame(): WebFrameMain | null {
        return eligible() ? { url, origin } : null;
      },
      reply(topic: string, ...values: unknown[]): void {
        const payload = encodeEndpointArguments(values);
        const request = {
          variant: "DeliverToOriginalDocument" as const,
          webview,
          navigation,
          topic,
          payload,
        };
        // Validate local topic/shape even when the retained original is stale.
        encodeCompatControlRequest(request);
        if (!eligible()) return;
        void invokeOriginalCompat(request, eligible).catch(reportDeliveryError);
      },
    };
    if (ipcMain.listenerCount(event.topic) === 0)
      return { variant: "NoListener" };
    ipcMain.emit(event.topic, hostEvent, ...args);
    return { variant: "Consumed" };
  };
