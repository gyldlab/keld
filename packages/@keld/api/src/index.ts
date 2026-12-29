/** Backend-independent application API (KEL-142). */
export { app } from "./app.ts";
export { channels, echoChannel } from "./channels.ts";
export type { EchoRequest, EchoResponse } from "./echo.generated.ts";
export { isCallError, type KeldCallError } from "./link.ts";
export { fs } from "./fs.ts";
export { auth } from "./auth.ts";
export type { AppLifecycle, Unsubscribe } from "./types/app.ts";
export type {
  AuthBeginRequest,
  AuthBeginResult,
  AuthCallOptions,
  AuthTokenRequest,
  AuthTokenResult,
} from "./types/auth.ts";
export type {
  AppChannel,
  AppChannelHandler,
  Channels,
} from "./types/channels.ts";
