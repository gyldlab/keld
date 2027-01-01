/**
 * GH-1189: a native dialog returns focus to its parent while it is still
 * closing, so the parent's Focus fact reaches this role before the dialog's
 * own reply. The mirror applies that fact at once (`isFocused()` is right),
 * but a `focus` listener that opened its next dialog then would find the
 * Host's one dialog slot still held and get KELD-NATIVE-013, where Electron
 * shows the dialog. While an async dialog on a parent is pending, only the
 * listener dispatch of that parent's focus gain waits, until the reply
 * proves the Host freed the slot. CloseRequested or Destroyed is never held
 * and drops a held gain. A blur drops a held gain and is swallowed with it:
 * listeners saw the blur when the dialog took focus, so they see neither
 * fact. The mirror applies a fact before its
 * listener dispatch, so at release a held gain is delivered only while the
 * mirror still reports that exact parent focused; a blur it already applied
 * drops the gain. Holds are keyed by window incarnation.
 * A synchronous caller needs none: its listeners run after return.
 * Bound: at most one held fact per parent with a pending dialog.
 * Known gap: a role-local timeout settles the call before the Host confirms
 * its best-effort Cancel, so a held gain may then still meet a held slot.
 */
import { stateMap, stateMapDelete, stateMapGet, stateMapSet } from "@keld/kipc";
import type { WindowEvent, WindowRef } from "./types/wire.ts";

interface Hold {
  pending: number;
  held?: WindowEvent;
}

export class DialogFocusHold {
  readonly #holds = stateMap<string, Hold>();
  readonly #focused: (window: WindowRef) => boolean;

  /** `focused` reads the mirror's current state for that exact incarnation. */
  constructor(focused: (window: WindowRef) => boolean) {
    this.#focused = focused;
  }

  /** `true` when the fact's listener dispatch must wait. */
  hold(fact: WindowEvent): boolean {
    if (!("window" in fact)) return false;
    const hold = stateMapGet(this.#holds, key(fact.window));
    if (hold === undefined) return false;
    if (fact.variant === "Focus") {
      if (fact.focused) {
        hold.held = fact;
        return true;
      }
      const cancelled = hold.held !== undefined;
      hold.held = undefined;
      return cancelled;
    }
    if (fact.variant === "CloseRequested" || fact.variant === "Destroyed") {
      hold.held = undefined;
    }
    return false;
  }

  /** Track `pending` for `parent`; `deliver` gets the held gain once it settles. */
  around<T>(
    parent: WindowRef | null,
    pending: Promise<T>,
    deliver: (fact: WindowEvent) => void,
  ): Promise<T> {
    if (parent === null) return pending;
    const id = key(parent);
    const hold = stateMapGet(this.#holds, id);
    if (hold === undefined) stateMapSet(this.#holds, id, { pending: 1 });
    else hold.pending += 1;
    const release = (): void => {
      const current = stateMapGet(this.#holds, id);
      if (current === undefined) return;
      current.pending -= 1;
      if (current.pending > 0) return;
      stateMapDelete(this.#holds, id);
      if (current.held !== undefined && this.#focused(parent))
        deliver(current.held);
    };
    return pending.then(
      (value) => {
        release();
        return value;
      },
      (error: unknown) => {
        release();
        throw error;
      },
    );
  }
}

function key(window: WindowRef): string {
  return `${window.id}:${window.incarnation}`;
}
