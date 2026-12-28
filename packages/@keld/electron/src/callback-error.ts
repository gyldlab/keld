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
