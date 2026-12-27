import type { Unsubscribe } from "./app.ts";

export interface AppChannel<Request, Response> {
  decodeRequest(payload: Uint8Array): Request;
  encodeResponse(value: Response): Uint8Array;
  readonly id: number;
}

export type AppChannelHandler<Request, Response> = (
  request: Request,
) => Response | Promise<Response>;

export interface Channels {
  handle<Request, Response>(
    channel: AppChannel<Request, Response>,
    handler: AppChannelHandler<Request, Response>,
  ): Unsubscribe;
}

export type EchoCallHandler = (
  channel: number,
  payload: Uint8Array,
) => Promise<Uint8Array>;
