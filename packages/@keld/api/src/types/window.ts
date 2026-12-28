import type { Rect, WindowRef, WindowState } from "./wire.ts";

export interface DeliveredWindowClose {
  readonly closeSeq: bigint;
  readonly window: Readonly<WindowRef>;
}

/** Source-owned immutable host facts; Electron-facing tombstones are separate. */
export interface WindowSnapshot {
  readonly host_destroyed: boolean;
  readonly pending_close: bigint | null;
  readonly state: Readonly<Omit<WindowState, "bounds">> & {
    readonly bounds: Readonly<Rect>;
  };
  readonly window: Readonly<WindowRef>;
}
