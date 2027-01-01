import { expect, test } from "bun:test";
import { DialogFocusHold } from "./dialog-focus-hold.ts";
import type { WindowEvent } from "./types/wire.ts";

const PARENT = { id: 4, incarnation: 9n };
const OTHER = { id: 5, incarnation: 2n };
const focus = (window: typeof PARENT, focused: boolean): WindowEvent => ({
  variant: "Focus",
  window,
  focused,
});

test("a parent's focus gain waits for its pending dialog's reply", async () => {
  const hold = new DialogFocusHold(() => true);
  const delivered: WindowEvent[] = [];
  let reply!: (value: number) => void;
  const dialog = hold.around(
    PARENT,
    new Promise<number>((resolve) => (reply = resolve)),
    (fact) => delivered.push(fact),
  );
  expect(hold.hold(focus(PARENT, false))).toBe(false);
  expect(hold.hold(focus(OTHER, true))).toBe(false);
  expect(hold.hold(focus(PARENT, true))).toBe(true);
  expect(delivered).toEqual([]);
  reply(1);
  expect(await dialog).toBe(1);
  expect(delivered).toEqual([focus(PARENT, true)]);
  expect(hold.hold(focus(PARENT, true))).toBe(false);
});

test("a blur drops the held gain and a failed dialog still releases", async () => {
  const hold = new DialogFocusHold(() => true);
  const delivered: WindowEvent[] = [];
  const dialog = hold.around(
    PARENT,
    Promise.reject(new Error("KELD-NATIVE-012")),
    (fact) => delivered.push(fact),
  );
  expect(hold.hold(focus(PARENT, true))).toBe(true);
  expect(hold.hold(focus(PARENT, false))).toBe(true);
  await expect(dialog).rejects.toThrow("KELD-NATIVE-012");
  expect(delivered).toEqual([]);
  expect(hold.hold(focus(PARENT, true))).toBe(false);
});

test("a blur that drops a held gain is swallowed: listeners see one blur", async () => {
  let focused = true;
  const hold = new DialogFocusHold(() => focused);
  const listeners: WindowEvent[] = [];
  const dispatch = (fact: WindowEvent): void => {
    // The mirror applies each fact before its listener dispatch.
    if (fact.variant === "Focus") focused = fact.focused;
    if (!hold.hold(fact)) listeners.push(fact);
  };
  let reply!: (value: number) => void;
  const dialog = hold.around(
    PARENT,
    new Promise<number>((resolve) => (reply = resolve)),
    (fact) => listeners.push(fact),
  );
  dispatch(focus(PARENT, false)); // the dialog takes focus
  dispatch(focus(PARENT, true)); // the closing dialog returns it
  dispatch(focus(PARENT, false)); // focus leaves before the reply
  reply(0);
  await dialog;
  expect(listeners).toEqual([focus(PARENT, false)]);
});

test("a parentless dialog holds nothing", async () => {
  const hold = new DialogFocusHold(() => true);
  expect(await hold.around(null, Promise.resolve(3), () => {})).toBe(3);
  expect(hold.hold(focus(PARENT, true))).toBe(false);
});

for (const loss of [
  { variant: "CloseRequested", window: PARENT, close_seq: 1n },
  { variant: "Destroyed", window: PARENT },
] satisfies WindowEvent[]) {
  test(`${loss.variant} drops the parent's held gain`, async () => {
    const hold = new DialogFocusHold(() => true);
    const delivered: WindowEvent[] = [];
    let reply!: (value: number) => void;
    const dialog = hold.around(
      PARENT,
      new Promise<number>((resolve) => (reply = resolve)),
      (fact) => delivered.push(fact),
    );
    expect(hold.hold(focus(PARENT, true))).toBe(true);
    expect(hold.hold(loss)).toBe(false);
    reply(0);
    await dialog;
    expect(delivered).toEqual([]);
  });
}

test("a later incarnation of the parent's id is not held", async () => {
  const hold = new DialogFocusHold(() => true);
  let reply!: (value: number) => void;
  const dialog = hold.around(
    PARENT,
    new Promise<number>((resolve) => (reply = resolve)),
    () => {},
  );
  expect(hold.hold(focus({ id: PARENT.id, incarnation: 10n }, true))).toBe(
    false,
  );
  reply(0);
  await dialog;
});

test("a held gain is dropped when the mirror already applied a later blur", async () => {
  // The mirror applies a fact before its listener dispatch, so the reply can
  // settle between a blur's apply and that blur's hold() check.
  let focused = true;
  const hold = new DialogFocusHold(() => focused);
  const delivered: WindowEvent[] = [];
  let reply!: (value: number) => void;
  const dialog = hold.around(
    PARENT,
    new Promise<number>((resolve) => (reply = resolve)),
    (fact) => delivered.push(fact),
  );
  expect(hold.hold(focus(PARENT, true))).toBe(true);
  focused = false;
  reply(0);
  await dialog;
  expect(delivered).toEqual([]);
});
