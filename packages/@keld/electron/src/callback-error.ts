import { CompatCodecError } from "@keld/kipc/endpoint-value-codec";

/** Electron's own test for a value that a message can carry. */
function electronWouldSend(values: unknown[]): boolean {
  try {
    structuredClone(values);
    return true;
  } catch {
    return false;
  }
}

/** @internal Settles a main-to-page message that could not be sent. As in Electron it
 * is reported, never thrown: a page may be navigating while a main-process timer
 * fires. Only a value that Electron would have delivered is thrown: one over Keld's
 * limits, or of a type Keld does not carry, such as a Buffer. Nothing else could tell
 * the app that the page still waits for its answer. */
export function settleUnsentMessage(
  error: unknown,
  values: unknown[],
  report: (error: unknown) => void,
): void {
  if (
    error instanceof CompatCodecError &&
    (error.kind === "CodecLimit" || electronWouldSend(values))
  )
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
