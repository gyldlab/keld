import { test, expect } from "bun:test";
import { MenuQuitCloseObservation } from "./menu-quit-close-observation.ts";
const w = { id: 7, incarnation: 4n };
const arm = () => new MenuQuitCloseObservation(1n, w);
test("veto before SweepClose ACK remains sticky after direct Destroy", async () => {
  const a = arm();
  a.observe({ variant: "CloseRequested", window: w, close_seq: 8n });
  a.vetoApplied(w, 8n);
  a.observe({ variant: "Destroyed", window: w });
  expect(await a.wait(1n, w, 8n)).toBe("VetoApplied");
});
test("genuine matching physical Destroyed before ACK is retained", async () => {
  const a = arm();
  a.observe({ variant: "CloseRequested", window: w, close_seq: 8n });
  a.observe({ variant: "Destroyed", window: w });
  expect(await a.wait(1n, w, 8n)).toBe("Destroyed");
});
test("foreign incarnation cannot settle exact observer", async () => {
  const a = arm();
  a.observe({ variant: "CloseRequested", window: w, close_seq: 8n });
  a.observe({ variant: "Destroyed", window: { ...w, incarnation: 5n } });
  const p = a.wait(1n, w, 8n);
  a.end();
  expect(await p).toBe("Unknown");
});
test("foreign sequence is not borrowed and duplicate waiter does not change identity", async () => {
  const a = arm();
  a.observe({ variant: "CloseRequested", window: w, close_seq: 7n });
  a.vetoApplied(w, 7n);
  expect(await a.wait(1n, w, 8n)).toBe("Unknown");
  expect(await a.wait(2n, w, 8n)).toBe("Unknown");
});
test("link loss before waiter fails closed even with later facts", async () => {
  const a = arm();
  a.end();
  a.observe({ variant: "CloseRequested", window: w, close_seq: 8n });
  a.observe({ variant: "Destroyed", window: w });
  expect(await a.wait(1n, w, 8n)).toBe("Unknown");
});
