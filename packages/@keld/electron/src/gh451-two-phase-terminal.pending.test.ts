// GH451 source-only conformance: controlled lifecycle inputs are not native acceptance.
import { expect, test } from "bun:test";
import { sourceModel } from "./gh451-two-phase-terminal.fixture.ts";

test("GH451 proposed: terminal will-quit/quit follows actual Destroyed, never CloseRequested alone", async () => {
  const model = sourceModel();
  const active = model.run<Promise<void>>("quit()");
  expect(model.read<string[]>("trace")).toEqual([
    "before-quit",
    "model-request-close:7",
  ]);
  model.run("observeCloseRequested(0, 3)");
  await active;
  expect(model.read<number>("terminalCalls")).toBe(0);
  model.run("observeDestroyed(0)");
  // The terminal link's accepted Promise publishes `quit` on its microtask.
  await Promise.resolve();
  expect(model.read<string[]>("trace")).toEqual([
    "before-quit",
    "model-request-close:7",
    "will-quit",
    "model-terminal-link-request",
    "quit",
  ]);
});
test("GH451 proposed: dirty-document CloseReply(Veto) preserves the native member and forbids terminal Quit", async () => {
  const model = sourceModel();
  model.run("windows[0].dirty = true");
  const active = model.run<Promise<void>>("quit()");
  model.run("observeCloseRequested(0, 3)");
  await active;
  model.run("observeVetoApplied(0, 3)");
  // If the ReplyApplied(Veto) callback is removed, a stale suppression owner
  // survives and may swallow the later user's genuine final close.
  expect(model.read<boolean>("pendingOriginalQuitClose===undefined")).toBe(
    true,
  );
  expect(model.read<boolean>("windows[0].host_destroyed")).toBe(false);
  expect(model.read<number>("terminalCalls")).toBe(0);
  expect(model.read<string[]>("trace")).toEqual([
    "before-quit",
    "model-request-close:7",
  ]);
});
test("GH451 proposed: after dirty veto, clean retry reaches terminal only after its own Destroyed", async () => {
  const model = sourceModel();
  model.run("windows[0].dirty = true");
  const first = model.run<Promise<void>>("quit()");
  model.run("observeCloseRequested(0, 3)");
  await first;
  model.run("observeVetoApplied(0, 3); windows[0].dirty = false");
  const retry = model.run<Promise<void>>("quit()");
  expect(retry).not.toBe(first);
  model.run("observeCloseRequested(0, 4)");
  await retry;
  expect(model.read<number>("terminalCalls")).toBe(0);
  model.run("observeDestroyed(0)");
  await Promise.resolve();
  expect(model.read<string[]>("trace")).toEqual([
    "before-quit",
    "model-request-close:7",
    "before-quit",
    "model-request-close:7",
    "will-quit",
    "model-terminal-link-request",
    "quit",
  ]);
});
test("GH451 proposed: multiwindow Quit requests both closes without an unpermitted terminal force", async () => {
  const model = sourceModel();
  model.run(`windows.push({
    window: {id: 8, incarnation: 259n},
    generation: 1, documentGeneration: 1,
    host_destroyed: false, pending_close: null, dirty: false,
  })`);
  const cycle = model.run<Promise<void>>("quit()");
  expect(model.read<number>("terminalCalls")).toBe(0);
  // Pinned Electron 44.4.5 closes the second created window before the first.
  // An implementation must queue both requests even if the first vetoes.
  expect(
    model.read<string[]>(
      "trace.filter(x => x.startsWith('model-request-close:'))",
    ),
  ).toEqual(["model-request-close:8", "model-request-close:7"]);
  // Two independently observed CloseRequested receipts still do not authorize
  // terminal work. Only Host Destroyed of both members can finish the sweep.
  model.run("observeCloseRequested(1, 4)");
  model.run("observeCloseRequested(0, 3)");
  await cycle;
  expect(model.read<number>("terminalCalls")).toBe(0);
  model.run("observeDestroyed(1)");
  expect(model.read<number>("terminalCalls")).toBe(0);
  model.run("observeDestroyed(0)");
  await Promise.resolve();
  expect(model.read<string[]>("trace")).toEqual([
    "before-quit",
    "model-request-close:8",
    "model-request-close:7",
    "will-quit",
    "model-terminal-link-request",
    "quit",
  ]);
});
test("GH451 proposed: multiwindow will-quit veto retains Host and a later zero-window retry", async () => {
  const model = sourceModel();
  model.run(`willVetoRemaining=1; windows.push({
    window: {id: 8, incarnation: 259n},
    generation: 1, documentGeneration: 1,
    host_destroyed: false, pending_close: null, dirty: false,
  })`);
  const first = model.run<Promise<void>>("quit()");
  model.run("observeCloseRequested(1, 4); observeCloseRequested(0, 3)");
  await first;
  model.run("observeDestroyed(1); observeDestroyed(0)");
  expect(model.read<number>("terminalCalls")).toBe(0);
  expect(model.read<boolean>("pendingOriginalQuitSweep===undefined")).toBe(
    true,
  );
  await model.run<Promise<void>>("quit()");
  expect(model.read<number>("terminalCalls")).toBe(1);
  expect(model.read<string[]>("trace")).toEqual([
    "before-quit",
    "model-request-close:8",
    "model-request-close:7",
    "will-quit",
    "before-quit",
    "will-quit",
    "model-terminal-link-request",
    "quit",
  ]);
});
test("GH451 proposed: multiwindow replacement during will-quit blocks terminal submission", async () => {
  const model = sourceModel();
  model.run(`replacementDuringWill=true; windows.push({
    window: {id: 8, incarnation: 259n},
    generation: 1, documentGeneration: 1,
    host_destroyed: false, pending_close: null, dirty: false,
  })`);
  const first = model.run<Promise<void>>("quit()");
  model.run("observeCloseRequested(1, 4); observeCloseRequested(0, 3)");
  await first;
  model.run("observeDestroyed(1); observeDestroyed(0)");
  expect(model.read<number>("terminalCalls")).toBe(0);
  expect(model.read<boolean>("pendingOriginalQuitSweep===undefined")).toBe(
    true,
  );
  expect(model.read<number>("windows.length")).toBe(3);
  model.run("observeDestroyed(2)");
  expect(model.read<string[]>("trace")).toContain("window-all-closed");
  expect(model.read<number>("terminalCalls")).toBe(0);
});
test("GH451 proposed: multiwindow unbound AlreadyClosing answer refuses terminal Quit", async () => {
  const model = sourceModel();
  model.run(`windows.push({
    window: {id: 8, incarnation: 259n},
    generation: 1, documentGeneration: 1,
    host_destroyed: false, pending_close: null, dirty: false,
  })`);
  const first = model.run<Promise<void>>("quit()");
  model.run(`pendingRpc.get(windows[1]).resolve({variant:'AlreadyClosing'});
    observeCloseRequested(0, 3)`);
  await expect(first).rejects.toThrow("KELD-CORE-054");
  expect(model.read<boolean>("pendingOriginalQuitSweep===undefined")).toBe(
    true,
  );
  expect(model.read<number>("terminalCalls")).toBe(0);
  expect(model.read<string[]>("trace")).toContain("model-request-close:7");
});
test("GH451 proposed: stale G1 CloseRequested cannot resolve recovered G2 or authorize terminal", async () => {
  const model = sourceModel();
  const old = model.run<Promise<void>>("quit()");
  model.run("observeCloseRequested(0, 3)");
  await old;
  model.run(`roleGeneration = 2; windows[0].host_destroyed = true;
    windows.push({
      window: {id: 7, incarnation: 259n},
      generation: 2, documentGeneration: 2,
      host_destroyed: false, pending_close: null, dirty: false,
    })`);
  const current = model.run<Promise<void>>("quit()");
  expect(
    model.run<boolean>("joinOriginalQuitBeforeClose(windows[0].window, 3n)"),
  ).toBe(false);
  expect(model.read<number>("terminalCalls")).toBe(0);
  expect(model.read<string[]>("trace")).toEqual([
    "before-quit",
    "model-request-close:7",
    "before-quit",
    "model-request-close:7",
  ]);
  model.run("observeCloseRequested(1, 4); observeVetoApplied(1, 4)");
  await current;
  expect(model.read<number>("terminalCalls")).toBe(0);
});
test("GH451 proposed: zero-window will-quit veto retains Host and fresh retry", async () => {
  const model = sourceModel();
  model.run("windows.length = 0; willVetoRemaining = 1");
  await model.run<Promise<void>>("quit()");
  expect(model.read<number>("terminalCalls")).toBe(0);
  await model.run<Promise<void>>("quit()");
  expect(model.read<string[]>("trace")).toEqual([
    "before-quit",
    "will-quit",
    "before-quit",
    "will-quit",
    "model-terminal-link-request",
    "quit",
  ]);
  expect(model.read<number>("terminalCalls")).toBe(1);
});
test("GH451 proposed: original Host Destroyed then will-quit veto keeps the role alive for a new attempt", async () => {
  const model = sourceModel();
  model.run("willVetoRemaining = 1");
  const first = model.run<Promise<void>>("quit()");
  model.run("observeCloseRequested(0, 3)");
  await first;
  model.run("observeDestroyed(0)");
  expect(model.read<number>("terminalCalls")).toBe(0);
  expect(model.read<boolean>("pendingOriginalQuitClose === undefined")).toBe(
    true,
  );
  await model.run<Promise<void>>("quit()");
  expect(model.read<string[]>("trace")).toEqual([
    "before-quit",
    "model-request-close:7",
    "will-quit",
    "before-quit",
    "will-quit",
    "model-terminal-link-request",
    "quit",
  ]);
  expect(model.read<number>("terminalCalls")).toBe(1);
});
test("GH451 proposed: an opening replacement during will-quit prevents original terminal submission", async () => {
  const model = sourceModel();
  model.run("replacementDuringWill = true");
  const original = model.run<Promise<void>>("quit()");
  model.run("observeCloseRequested(0, 3)");
  await original;
  model.run("observeDestroyed(0)");
  expect(model.read<number>("terminalCalls")).toBe(0);
  expect(model.read<boolean>("pendingOriginalQuitClose === undefined")).toBe(
    true,
  );
  expect(model.read<string[]>("trace")).toEqual([
    "before-quit",
    "model-request-close:7",
    "will-quit",
  ]);
  model.run("observeDestroyed(1)");
  expect(model.read<number>("terminalCalls")).toBe(0);
  expect(model.read<string[]>("trace")).toContain("window-all-closed");
});
test("GH451 proposed: a rejected Host terminal receipt cannot forge quit after original handoff", async () => {
  const model = sourceModel();
  model.run("rejectTerminal = true");
  const original = model.run<Promise<void>>("quit()");
  model.run("observeCloseRequested(0, 3)");
  await original;
  model.run("observeDestroyed(0)");
  await Promise.resolve();
  await Promise.resolve();
  expect(model.read<number>("terminalCalls")).toBe(1);
  expect(model.read<string[]>("trace")).not.toContain("quit");
  expect(model.read<string[]>("sourceErrors")).toEqual([
    "Error: controlled Host terminal refusal",
  ]);
});
