import type { DesktopFact, Rect, WindowRef, WindowState } from "./wire.ts";

export interface DeliveredWindowClose {
  readonly closeSeq: bigint;
  readonly window: Readonly<WindowRef>;
}

/** Owned immutable desktop observation; an absent value means unavailable. */
export interface DesktopSnapshot {
  readonly displays: readonly (Readonly<
    Omit<DesktopFact, "bounds" | "work_area">
  > & {
    readonly bounds: Readonly<Rect>;
    readonly work_area: Readonly<Rect>;
  })[];
  readonly primary_id: number;
  readonly should_use_dark_colors: boolean;
}

/** Source-owned immutable host facts; Electron-facing tombstones are separate. */
export interface WindowSnapshot {
  readonly document?: Readonly<{
    current: boolean;
    finished: boolean;
    generation: number;
    native_url: string;
  }>;
  readonly host_destroyed: boolean;
  readonly pending_close: bigint | null;
  readonly state: Readonly<Omit<WindowState, "bounds">> & {
    readonly bounds: Readonly<Rect>;
  };
  readonly window: Readonly<WindowRef>;
}
