import { CompatCodecError } from "@keld/kipc/endpoint-value-codec";

/** @internal Settles a main-to-page message that could not be sent. As in Electron it
 * is reported, never thrown: a page may be navigating while a main-process timer
 * fires. Only a value over Keld's own limits is thrown. Electron has no such limits, so
 * nothing else could tell the app that the page still waits for its answer. */
export function settleUnsentMessage(
  error: unknown,
  report: (error: unknown) => void,
): void {
  if (error instanceof CompatCodecError && error.kind === "CodecLimit")
    throw error;
  report(error);
}

/** @internal The one report for an error thrown by application callbacks. */
export function reportNativeCallbackError(
  message: string,
  error: unknown,
): void {
  // Application code can replace even console.error. A failed diagnostic may
  // never stop a Host close verdict or crash the deferred Destroy lifecycle.
  try {
    console.error(message, error);
  } catch {
    // Logging has no native authority.
  }
}
