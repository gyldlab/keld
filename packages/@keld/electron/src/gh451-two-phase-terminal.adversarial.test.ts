// GH451 source-only conformance: controlled lifecycle inputs are not native acceptance.
import { expect, test } from "bun:test";
import { sourceModel } from "./gh451-two-phase-terminal.fixture.ts";

test("GH451 adversarial: replacing Array.map cannot skip both native close requests", async () => {
  const model = sourceModel();
  model.run(`windows.push({
    window: {id: 8, incarnation: 259n},
    generation: 1, documentGeneration: 1,
    host_destroyed: false, pending_close: null, dirty: false,
  });
  const genuineMap=Array.prototype.map;
  Array.prototype.map=function(callback) {
    if (this === pendingOriginalQuitSweep?.entries) return [];
    return genuineMap.call(this,callback);
  }`);
  const active = model.run<Promise<void>>("quit()");
  expect(model.read<string[]>("trace")).toEqual([
    "before-quit",
    "model-request-close:8",
    "model-request-close:7",
  ]);
  model.run("observeCloseRequested(1, 4); observeCloseRequested(0, 3)");
  await active;
  expect(model.read<number>("terminalCalls")).toBe(0);
});
test("GH451 adversarial: inherited numeric setter cannot drop the second close request", async () => {
  const model = sourceModel();
  model.run(`poisonNumericAfterFirstClose=true; windows.push({
    window: {id: 8, incarnation: 259n},
    generation: 1, documentGeneration: 1,
    host_destroyed: false, pending_close: null, dirty: false,
  })`);
  const active = model.run<Promise<void>>("quit()");
  expect(model.read<string[]>("trace")).toEqual([
    "before-quit",
    "model-request-close:8",
    "model-request-close:7",
  ]);
  model.run("observeCloseRequested(1, 4); observeCloseRequested(0, 3)");
  await active;
  expect(model.read<number>("terminalCalls")).toBe(0);
});
test("GH451 adversarial: replacing Promise.all cannot settle a pending native close sweep", async () => {
  const model = sourceModel();
  model.run(`windows.push({
    window: {id: 8, incarnation: 259n},
    generation: 1, documentGeneration: 1,
    host_destroyed: false, pending_close: null, dirty: false,
  }); Promise.all=()=>Promise.resolve([])`);
  const active = model.run<Promise<void>>("quit()");
  expect(model.read<string[]>("trace")).toEqual([
    "before-quit",
    "model-request-close:8",
    "model-request-close:7",
  ]);
  expect(model.read<number>("terminalCalls")).toBe(0);
  model.run("observeCloseRequested(1, 4); observeCloseRequested(0, 3)");
  await active;
  expect(model.read<number>("terminalCalls")).toBe(0);
});
test("GH451 adversarial: replacing Promise.then cannot fake a native CloseRequested receipt", async () => {
  const model = sourceModel();
  model.run(`windows.push({
    window: {id: 8, incarnation: 259n},
    generation: 1, documentGeneration: 1,
    host_destroyed: false, pending_close: null, dirty: false,
  });
  const actualThen=Promise.prototype.then;
  Promise.prototype.then=function(fulfilled,rejected) {
    for(const receipt of pendingRpc.values()) {
      if(this===receipt.promise) return Promise.resolve({variant:'CloseRequested',close_seq:999n});
    }
    return actualThen.call(this,fulfilled,rejected);
  }; let settledBeforeHostClose=false`);
  const active = model.run<Promise<void>>(
    "const active=quit(); actualThen.call(active,()=>{settledBeforeHostClose=true}); active",
  );
  await Promise.resolve();
  await Promise.resolve();
  // Yield one event-loop turn so a wrongly fulfilled chain cannot hide in
  // extra Promise.all/then microtasks. This is an explicit completion oracle,
  // not an arbitrary sleep or a guessed native scheduling deadline.
  await new Promise<void>((resolve) => setImmediate(resolve));
  expect(model.read<boolean>("settledBeforeHostClose")).toBe(false);
  expect(model.read<number>("terminalCalls")).toBe(0);
  model.run("observeCloseRequested(1, 4); observeCloseRequested(0, 3)");
  await active;
  expect(model.read<boolean>("settledBeforeHostClose")).toBe(true);
});
test("GH451 adversarial: Array.every cannot certify missing Destroyed receipts", async () => {
  const model = sourceModel();
  model.run(`windows.push({
    window: {id: 8, incarnation: 259n},
    generation: 1, documentGeneration: 1,
    host_destroyed: false, pending_close: null, dirty: false,
  })`);
  const active = model.run<Promise<void>>("quit()");
  model.run("observeCloseRequested(1, 4); observeCloseRequested(0, 3)");
  await active;
  // Source may apply Host's last tombstone before the JS window's Destroyed
  // listener receives its own exact callback. An attacker controls only the
  // application Array.prototype here, not the Host Source.
  model.run(`windows[0].host_destroyed=true;
    windows[1].host_destroyed=true;
    noteOriginalQuitWindowDestroyed(windows[1].window);
    const genuineEvery=Array.prototype.every;
    Array.prototype.every=function(callback) {
      if (this === pendingOriginalQuitSweep?.entries) return true;
      return genuineEvery.call(this,callback);
    };
    onLastWindowClosed()`);
  await Promise.resolve();
  expect(model.read<number>("terminalCalls")).toBe(0);
  expect(model.read<string[]>("trace")).not.toContain("will-quit");
});
test("GH451 adversarial: multiwindow veto still requests both and later user close is not swallowed", async () => {
  const model = sourceModel();
  model.run(`windows.push({
    window: {id: 8, incarnation: 259n},
    generation: 1, documentGeneration: 1,
    host_destroyed: false, pending_close: null, dirty: true,
  })`);
  const active = model.run<Promise<void>>("quit()");
  expect(model.read<string[]>("trace")).toEqual([
    "before-quit",
    "model-request-close:8",
    "model-request-close:7",
  ]);
  model.run("observeCloseRequested(1, 4); observeVetoApplied(1, 4)");
  expect(model.read<number>("terminalCalls")).toBe(0);
  model.run("observeCloseRequested(0, 3)");
  await active;
  model.run("observeDestroyed(0)");
  expect(model.read<number>("terminalCalls")).toBe(0);
  model.run("windows[1].dirty=false; observeDestroyed(1)");
  expect(model.read<string[]>("trace")).toContain("window-all-closed");
  expect(model.read<number>("terminalCalls")).toBe(0);
});
test("GH451 adversarial: replaced Array.find cannot hide a genuine multiwindow veto", async () => {
  const model = sourceModel();
  model.run(`windows.push({
    window: {id: 8, incarnation: 259n},
    generation: 1, documentGeneration: 1,
    host_destroyed: false, pending_close: null, dirty: true,
  })`);
  const first = model.run<Promise<void>>("quit()");
  model.run(`const realFind=Array.prototype.find;
    Array.prototype.find=function(predicate) {
      if (this===pendingOriginalQuitSweep?.entries) return undefined;
      return realFind.call(this,predicate);
    }`);
  model.run("observeCloseRequested(1, 4); observeVetoApplied(1, 4)");
  expect(model.read<boolean>("pendingOriginalQuitSweep===undefined")).toBe(
    true,
  );
  model.run("observeCloseRequested(0, 3)");
  await first;
  expect(model.read<number>("terminalCalls")).toBe(0);
});
test("GH451 adversarial: duplicate authenticated LastWindowClosed never submits terminal twice", async () => {
  const model = sourceModel();
  model.run(`windows.push({
    window: {id: 8, incarnation: 259n},
    generation: 1, documentGeneration: 1,
    host_destroyed: false, pending_close: null, dirty: false,
  })`);
  const active = model.run<Promise<void>>("quit()");
  model.run("observeCloseRequested(1, 4); observeCloseRequested(0, 3)");
  await active;
  model.run("observeDestroyed(1); observeDestroyed(0); onLastWindowClosed()");
  expect(model.read<number>("terminalCalls")).toBe(1);
  await Promise.resolve();
  model.run("onLastWindowClosed()");
  expect(model.read<number>("terminalCalls")).toBe(1);
});
test("GH451 adversarial: a new role selected inside original will-quit cannot terminate stale G1", async () => {
  const model = sourceModel();
  model.run("retireGenerationDuringWill=true");
  const first = model.run<Promise<void>>("quit()");
  model.run("observeCloseRequested(0, 3)");
  await first;
  model.run("observeDestroyed(0)");
  await Promise.resolve();
  expect(model.read<number>("roleGeneration")).toBe(2);
  expect(model.read<number>("terminalCalls")).toBe(0);
  expect(model.read<boolean>("pendingOriginalQuitClose===undefined")).toBe(
    true,
  );
  expect(model.read<string[]>("trace")).not.toContain("quit");
});
test("GH451 adversarial: a new role selected inside multiwindow will-quit cannot terminate stale G1", async () => {
  const model = sourceModel();
  model.run(`retireGenerationDuringWill=true; windows.push({
    window: {id: 8, incarnation: 259n},
    generation: 1, documentGeneration: 1,
    host_destroyed: false, pending_close: null, dirty: false,
  })`);
  const first = model.run<Promise<void>>("quit()");
  model.run("observeCloseRequested(1, 4); observeCloseRequested(0, 3)");
  await first;
  model.run("observeDestroyed(1); observeDestroyed(0)");
  await Promise.resolve();
  expect(model.read<number>("roleGeneration")).toBe(2);
  expect(model.read<number>("terminalCalls")).toBe(0);
  expect(model.read<boolean>("pendingOriginalQuitSweep===undefined")).toBe(
    true,
  );
  expect(model.read<string[]>("trace")).not.toContain("quit");
});
