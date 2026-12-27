import type { WindowEvent } from "./wire.ts";
import type { LifecycleLink } from "../link.ts";

export type LifecycleEventName = "ready" | "last-window-closed";

export type LifecycleHandler = {
  onApplicationCall?: (
    channel: number,
    payload: Uint8Array,
  ) => Promise<Uint8Array>;
  /** The singleton belongs to @keld/api before a Ready callback may construct. */
  onConnected?: (session: LifecycleLink) => void;
  onLastWindowClosed: () => void;
  /**
   * The link ended after HELLO without a local `close()` or `quit()`.
   * `app.whenReady()` waiters must reject here.
   */
  onLinkDead: (err: Error) => void;
  onReady: () => void;
  /** Host-owned window facts, dispatched only after the mirror applied them. */
  onWindowFact?: (fact: WindowEvent) => void;
};

/** Framework-owned facts; each production source requires its own heap/alias review. */
export interface MirrorSource<Fact> {
  /** Synchronous mirror mutation only, with no application callbacks. */
  apply(fact: Fact): void;
  /** An admitted host-event channel from the generated channel constants. */
  readonly channel: number;
  /** Decodes once in the state phase; unknown or malformed facts throw. */
  decode(payload: Uint8Array): Fact;
  /** Application callbacks, invoked only by the existing event dispatcher. */
  dispatch(fact: Fact): void;
}
