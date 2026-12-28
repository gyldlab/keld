/** Both host-minted identity halves, compared without numeric coercion. */
export interface WindowRef {
  id: number;
  incarnation: bigint;
}

/** Outer-frame bounds in logical points from the primary display's top-left. */
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Host-confirmed state; wire names follow the Rust owner. */
export interface WindowState {
  bounds: Rect;
  focused: boolean;
  maximized: boolean;
  full_screen: boolean;
}

/** Application verdict on one host-minted pending close sequence. */
export type CloseVerdict = "Allow" | "Veto";

/** Host-to-app facts, in the Rust enum's append-only declaration order. */
export type WindowEvent =
  | {
      variant: "Created";
      window: WindowRef;
      state: WindowState;
      pending_close: bigint | null;
    }
  | { variant: "Bounds"; window: WindowRef; bounds: Rect }
  | { variant: "Focus"; window: WindowRef; focused: boolean }
  | { variant: "Maximized"; window: WindowRef; maximized: boolean }
  | { variant: "FullScreen"; window: WindowRef; full_screen: boolean }
  | { variant: "CloseRequested"; window: WindowRef; close_seq: bigint }
  | { variant: "Destroyed"; window: WindowRef };

/** App-to-host calls; optional positions use explicit null, matching postcard. */
export type WindowRequest =
  | {
      variant: "Create";
      width: number;
      height: number;
      x: number | null;
      y: number | null;
    }
  | { variant: "SetMaximized"; window: WindowRef; maximized: boolean }
  | { variant: "SetFullScreen"; window: WindowRef; full_screen: boolean }
  | { variant: "RequestClose"; window: WindowRef }
  | {
      variant: "CloseReply";
      window: WindowRef;
      close_seq: bigint;
      verdict: CloseVerdict;
    }
  | { variant: "Destroy"; window: WindowRef };

/** Host replies; failures use the existing CallError payload instead. */
export type WindowResponse =
  | { variant: "Created"; window: WindowRef }
  | { variant: "Accepted" }
  | { variant: "CloseRequested"; close_seq: bigint }
  | { variant: "Merged"; close_seq: bigint }
  | { variant: "AlreadyClosing" }
  | { variant: "ReplyApplied" }
  | { variant: "ReplyStale" }
  | { variant: "Destroyed" }
  | { variant: "Adopted"; window: WindowRef };
