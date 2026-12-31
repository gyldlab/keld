/**
 * GH-1189: a native dialog returns focus to its parent while it is still
 * closing, so the parent's Focus fact reaches this role before the dialog's
 * own reply. The mirror applies that fact at once (`isFocused()` is right),
 * but a `focus` listener that opened its next dialog then would find the
 * Host's one dialog slot still held and get KELD-NATIVE-013, where Electron
 * shows the dialog. While an async dialog on a parent is pending, only the
 * listener dispatch of that parent's focus gain waits, until the reply
 * proves the Host freed the slot. A blur is never held and drops a held
 * gain. A synchronous caller needs none: its listeners run after return.
 * Bound: at most one held fact per parent with a pending dialog.
 */
import { stateMap, stateMapDelete, stateMapGet, stateMapSet } from "@keld/kipc";
import type { WindowEvent, WindowRef } from "./types/wire.ts";

interface Hold {
  pending: number;
  held?: WindowEvent;
}

export class DialogFocusHold {
  readonly #holds = stateMap<number, Hold>();

  /** `true` when the fact's listener dispatch must wait. */
  hold(fact: WindowEvent): boolean {
    if (fact.variant !== "Focus") return false;
    const hold = stateMapGet(this.#holds, fact.window.id);
    if (hold === undefined) return false;
    if (!fact.focused) {
      hold.held = undefined;
      return false;
    }
    hold.held = fact;
    return true;
  }

  /** Track `pending` for `parent`; `deliver` gets the held gain once it settles. */
  around<T>(
    parent: WindowRef | null,
    pending: Promise<T>,
    deliver: (fact: WindowEvent) => void,
  ): Promise<T> {
    if (parent === null) return pending;
    const id = parent.id;
    const hold = stateMapGet(this.#holds, id);
    if (hold === undefined) stateMapSet(this.#holds, id, { pending: 1 });
    else hold.pending += 1;
    const release = (): void => {
      const current = stateMapGet(this.#holds, id);
      if (current === undefined) return;
      current.pending -= 1;
      if (current.pending > 0) return;
      stateMapDelete(this.#holds, id);
      if (current.held !== undefined) deliver(current.held);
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
