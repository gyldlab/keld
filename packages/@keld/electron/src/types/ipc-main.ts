import type { WebContents } from "./browser-window.ts";
import type { WindowRef, WindowRequest } from "@keld/api/internal/window-codec";
import type {
  CompatControlEvent,
  CompatControlRequest,
  ConsumerDisposition,
} from "@keld/kipc/compat-control";
import type { EventEmitter } from "node:events";

/** The public `ipcMain` surface (`docs/api/ipc-main.md` at the pin). */
export interface IpcMain extends EventEmitter {
  addListener(channel: string, listener: IpcMainListener): this;
  handle(channel: string, listener: IpcMainInvokeHandler): void;
  handleOnce(channel: string, listener: IpcMainInvokeHandler): void;
  off(channel: string, listener: IpcMainListener): this;
  on(channel: string, listener: IpcMainListener): this;
  once(channel: string, listener: IpcMainListener): this;
  removeAllListeners(channel?: string): this;
  removeHandler(channel: string): void;
  removeListener(channel: string, listener: IpcMainListener): this;
}

/** Internal composition only. No method here authenticates supplied event data. */
export interface IpcMainDeliveryOwner {
  awaitCloseVeto(
    window: WindowRef,
    closeSeq: bigint,
    current: () => boolean,
  ): Promise<void>;
  /** Existing exact close attempt settlement; never derives a generation from
   * the latest mirror or infers Host acceptance from a local dialog Promise. */
  captureCloseSeq(window: WindowRef): bigint | undefined;
  /** Close owner awaits the exact Veto ReplyApplied where relevant, rechecks
   * current before admission and resolves only after physical Destroyed ACK.
   * A failure after admission keeps its existing unknown-effect semantics. */
  destroyOriginalDocument(
    request: Extract<WindowRequest, { variant: "DestroyOriginalDocument" }>,
    current: () => boolean,
  ): Promise<void>;
  findSender(ref: WindowRef): WebContents | undefined;
  register(
    consumer: (
      event: CompatControlEvent,
      current: () => boolean,
    ) => ConsumerDisposition,
  ): void;
  report(
    error: unknown,
    source?: Readonly<{ message: number; navigation: number; webview: number }>,
  ): void;
  send(request: CompatControlRequest, current: () => boolean): Promise<void>;
}

/**
 * First-proof native-source event. senderFrame/reply retain the admitted original
 * document. processId/frameId remain typed refusals until their native owner
 * supplies actual opaque identities; view/nav/OS ids are never substituted.
 */
export interface IpcMainEvent {
  readonly frameId: number;
  readonly processId: number;
  reply(channel: string, ...args: unknown[]): void;
  readonly sender: WebContents;
  readonly senderFrame: WebFrameMain | null;
  readonly type: "frame";
}

/**
 * Electron `IpcMainInvokeEvent` (`docs/api/structures/ipc-main-invoke-event.md`
 * at the pin); a type only, minted by GH-547.
 */
export interface IpcMainInvokeEvent {
  readonly frameId: number;
  readonly processId: number;
  readonly sender: WebContents;
  readonly senderFrame: WebFrameMain | null;
  readonly type: "frame";
}

/** An invoke handler. Its return value becomes a reply only once GH-547 dispatches invokes. */
export type IpcMainInvokeHandler = (
  event: IpcMainInvokeEvent,
  ...args: unknown[]
) => unknown;

/**
 * A main-process message listener. Message arguments stay `unknown` until the
 * GH-544 endpoint codec names the supported value domain.
 */
export type IpcMainListener = (event: IpcMainEvent, ...args: unknown[]) => void;

/**
 * The `WebFrameMain` subset GH-466 names: the host-minted `url` and `origin`
 * of the native document that admitted the message; it is null after retirement.
 */
export interface WebFrameMain {
  readonly origin: string;
  readonly url: string;
}
