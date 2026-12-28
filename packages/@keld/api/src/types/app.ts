import type { WindowRef, WindowResponse } from "./wire.ts";

export interface AppLifecycle {
  isReady(): boolean;
  onLastWindowClosed(listener: () => void): Unsubscribe;
  quit(): Promise<void>;
  whenReady(): Promise<void>;
}

/** Package-private, read-only scope for the root-approved original single-window handoff. */
export interface OriginalWindowQuitScope {
  dispatchedPendingClose(): bigint | null;
  failAfterHandoff(error: Error): void;
  isCurrentPending(window: WindowRef, closeSeq: bigint): boolean;
  requestClose(): Promise<WindowResponse>;
  readonly window: Readonly<WindowRef>;
}

export type Unsubscribe = () => void;
