import { test, expect } from "bun:test";
import {
  createMenuOnlyClient,
  type MenuOnlyAdmittedLink,
} from "./menu-quit-client.ts";
import type {
  MenuQuitOperation,
  MenuQuitReply,
  MenuQuitWindowRef,
  MenuQuitPhase,
} from "@keld/kipc/runtime-process-facts";
const w = { id: 1, incarnation: 2n } as MenuQuitWindowRef;
function fixture() {
  let q = 0n,
    n: bigint | null = null,
    phase: MenuQuitPhase = { variant: "NotAdmitted" },
    history: MenuQuitOperation[] = [],
    window = true,
    close: "VetoApplied" | "Destroyed" | "Unknown" = "VetoApplied",
    before = false,
    will = false,
    throws = false,
    log: string[] = [],
    dead = false,
    lose: string | null = null,
    queryUnavailable = false,
    preparedInvalidated = false,
    refuseBegin = false;
  const response = (op: MenuQuitOperation): MenuQuitReply => {
    history.push(op);
    switch (op.variant) {
      case "Begin":
        q = op.sequence;
        n = op.native_intent;
        if (refuseBegin) {
          refuseBegin = false;
          phase = { variant: "NotAdmitted" };
          return {
            sequence: q,
            phase,
            native_intent: null,
            receipt: {
              variant: "Refused",
              reason: { variant: "IntentUnavailable" },
            },
          };
        }
        phase = { variant: "Begun" };
        return {
          sequence: q,
          phase,
          native_intent: n,
          receipt: { variant: "Begun", native_intent: op.native_intent },
        };
      case "SweepClose":
        phase = { variant: "Sweeping" };
        return {
          sequence: q,
          phase,
          native_intent: n,
          receipt: {
            variant: "CloseRequested",
            window: op.window,
            close_seq: 1n,
          },
        };
      case "Prepare":
        phase = {
          variant: preparedInvalidated ? "Invalidated" : "Prepared",
          prepared: 7n,
        };
        return {
          sequence: q,
          phase,
          native_intent: n,
          receipt: { variant: "Prepared", prepared: 7n },
        };
      case "Cancel":
        phase = { variant: "Canceled" };
        return {
          sequence: q,
          phase,
          native_intent: n,
          receipt: { variant: "Canceled", prepared: op.prepared },
        };
      case "Commit":
        phase = { variant: "Accepted" };
        return {
          sequence: q,
          phase,
          native_intent: n,
          receipt: { variant: "Accepted", prepared: op.prepared },
        };
      case "Settle":
        phase = { variant: "Settled", outcome: op.outcome };
        return {
          sequence: q,
          phase,
          native_intent: null,
          receipt: { variant: "Settled", outcome: op.outcome },
        };
      case "RetireUnadmitted":
        phase = {
          variant: "Settled",
          outcome: { variant: "RetiredUnadmitted" },
        };
        return {
          sequence: op.sequence,
          phase,
          native_intent: null,
          receipt: { variant: "RetiredUnadmitted" },
        };
      case "BindNative":
        n = op.native_intent;
        return {
          sequence: q,
          phase,
          native_intent: n,
          receipt: { variant: "NativeBound", native_intent: n },
        };
      default:
        throw Error("unexpected operation");
    }
  };
  let lost: MenuQuitReply | null = null;
  let queries = 0;
  const link: MenuOnlyAdmittedLink = {
    isCurrent: () => !dead,
    ownsGeneration: () => true,
    call: async (op) => {
      const r = response(op);
      if (op.variant === "Begin" && r.phase.variant === "NotAdmitted") lost = r;
      if (lose === op.variant) {
        lose = null;
        lost = r;
        throw Error("lost response");
      }
      return r;
    },
    orderedQuery: async () => {
      queries++;
      if (queryUnavailable || !lost) throw Error("unproven order");
      return lost;
    },
    liveWindows: () => (window ? [w] : []),
    observeClose: async () => {
      if (close === "Destroyed") window = false;
      return close;
    },
  };
  const events = {
    beforeQuit() {
      log.push("before");
      if (throws) throw Error("listener");
      return before;
    },
    willQuit() {
      log.push("will");
      return will;
    },
    quit(c: 0) {
      log.push("quit:" + c);
    },
  };
  const c = createMenuOnlyClient(link, events);
  return {
    c,
    history,
    log,
    get queries() {
      return queries;
    },
    before(v: boolean) {
      before = v;
    },
    will(v: boolean) {
      will = v;
    },
    throws(v: boolean) {
      throws = v;
    },
    close(v: typeof close) {
      close = v;
    },
    noWindow() {
      window = false;
    },
    lose(v: string, unknown = false) {
      lose = v;
      queryUnavailable = unknown;
    },
    invalidate() {
      preparedInvalidated = true;
    },
    refuse() {
      refuseBegin = true;
    },
    dead() {
      dead = true;
    },
  };
}
test("two distinct native intents: exact veto and fresh natural terminal receipt", async () => {
  const f = fixture();
  await f.c.nativeIntent(11n);
  expect(f.log).toEqual(["before"]);
  expect(f.history.map((x) => x.variant)).toEqual([
    "Begin",
    "SweepClose",
    "Cancel",
    "Settle",
  ]);
  f.close("Destroyed");
  await f.c.nativeIntent(12n);
  expect(f.log).toEqual(["before", "before", "will", "quit:0"]);
  expect(
    f.history.filter((x) => x.variant === "Begin").map((x) => x.sequence),
  ).toEqual([1n, 2n]);
  await expect(f.c.quit()).rejects.toThrow();
});
test("programmatic local veto is synchronous and consumes no Q", async () => {
  const f = fixture();
  f.before(true);
  const p = f.c.quit();
  expect(f.log).toEqual(["before"]);
  await p;
  expect(f.history).toHaveLength(0);
  f.before(false);
  await f.c.quit();
  expect(f.history[0]?.sequence).toBe(1n);
});
test("native veto before close is bound and settled", async () => {
  const f = fixture();
  f.before(true);
  await f.c.nativeIntent(9n);
  expect(f.history.map((x) => x.variant)).toEqual([
    "Begin",
    "Cancel",
    "Settle",
  ]);
});
test("listener exception cancels, not close", async () => {
  const f = fixture();
  f.throws(true);
  await f.c.nativeIntent(9n);
  expect(f.history.map((x) => x.variant)).toEqual([
    "Begin",
    "Cancel",
    "Settle",
  ]);
});
test("allow/request is not physical Destroyed", async () => {
  const f = fixture();
  f.close("Unknown");
  await expect(f.c.nativeIntent(9n)).rejects.toThrow("physical close");
  expect(f.history.map((x) => x.variant)).toEqual(["Begin", "SweepClose"]);
  await expect(f.c.nativeIntent(10n)).rejects.toThrow("unresolved");
});
test("will veto cancels prepared token", async () => {
  const f = fixture();
  f.close("Destroyed");
  f.will(true);
  await f.c.nativeIntent(9n);
  expect(f.history.map((x) => x.variant)).toEqual([
    "Begin",
    "SweepClose",
    "Prepare",
    "Cancel",
    "Settle",
  ]);
  expect(f.log).toEqual(["before", "will"]);
  expect(f.history[3]).toMatchObject({ prepared: 7n });
});
test("historical Prepared invalidated before callback never commits", async () => {
  const f = fixture();
  f.noWindow();
  f.invalidate();
  await f.c.nativeIntent(9n);
  expect(f.log).toEqual(["before"]);
  expect(f.history.map((x) => x.variant)).toEqual([
    "Begin",
    "Prepare",
    "Cancel",
    "Settle",
  ]);
});
test("lost Begin reply uses one ordered query, not duplicate Begin", async () => {
  const f = fixture();
  f.lose("Begin");
  await f.c.nativeIntent(9n);
  expect(f.queries).toBe(1);
  expect(f.history.filter((x) => x.variant === "Begin")).toHaveLength(1);
});
test("unknown Begin preserves sequence and prohibits fresh attempt", async () => {
  const f = fixture();
  f.lose("Begin", true);
  await expect(f.c.nativeIntent(9n)).rejects.toThrow();
  await expect(f.c.nativeIntent(10n)).rejects.toThrow();
  expect(f.history).toHaveLength(1);
  expect(f.log).toHaveLength(0);
});
test("lost commit reply accepted only after correlated query", async () => {
  const f = fixture();
  f.close("Destroyed");
  f.lose("Commit");
  await f.c.nativeIntent(9n);
  expect(f.log).toEqual(["before", "will", "quit:0"]);
  expect(f.queries).toBe(1);
  expect(f.history.filter((x) => x.variant === "Commit")).toHaveLength(1);
});
test("duplicate native intent shares exact promise and no extra sweep", async () => {
  const f = fixture();
  const a = f.c.nativeIntent(9n);
  expect(f.c.nativeIntent(9n)).toBe(a);
  await a;
  expect(f.history.filter((x) => x.variant === "Begin")).toHaveLength(1);
});
test("role loss refuses before callback", async () => {
  const f = fixture();
  f.dead();
  await expect(f.c.nativeIntent(9n)).rejects.toThrow();
  expect(f.history).toHaveLength(0);
});

test("definitive unadmitted refusal rejects public promise, consumes Q only on retirement", async () => {
  const f = fixture();
  f.refuse();
  await expect(f.c.nativeIntent(9n)).rejects.toThrow("sequence retired");
  expect(f.log).toHaveLength(0);
  expect(f.history.map((x) => x.variant)).toEqual([
    "Begin",
    "RetireUnadmitted",
  ]);
  await f.c.nativeIntent(10n);
  expect(
    f.history.filter((x) => x.variant === "Begin").map((x) => x.sequence),
  ).toEqual([1n, 2n]);
});
