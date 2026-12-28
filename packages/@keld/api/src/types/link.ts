import type { LifecycleLink } from "../link.ts";
import type { CompatConsumer } from "./compat-source.ts";
import type { WindowEvent } from "./wire.ts";

export type LifecycleHandler = {
  onApplicationCall?: (
    channel: number,
    payload: Uint8Array,
  ) => Promise<Uint8Array>;
  onCompatError?: (error: unknown) => void;
  /** Endpoint consumer of native-stamped facts; never an authority minter. */
  onCompatEvent?: CompatConsumer;
  /** The singleton belongs to @keld/api before a Ready callback may construct. */
  onConnected?: (session: LifecycleLink) => void;
  onLastWindowClosed: () => void;
  /**
   * The link ended after HELLO without a local `close()` or `quit()`.
   * `app.whenReady()` waiters must reject here.
   */
  onLinkDead: (err: Error) => void;
  onOpenFileRequested?: (session: LifecycleLink, path: string) => void;
  /** Scoped Host intent; the captured live session is rechecked by the consumer. */
  onQuitRequested?: (session: LifecycleLink) => void;
  /** Authenticated raw Ready handoff. This consumer owns original-intent retention before public Ready. */
  onRawReady?: (session: LifecycleLink) => void;
  onReady: () => void;
  onReopenRequested?: (session: LifecycleLink) => void;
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
  /** Optional physical-ring completion; does not assert native quiescence. */
  released?(fact: Fact): void;
}
