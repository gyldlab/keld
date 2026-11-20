// GH-451 proposed AC2–AC5 terminal transaction: source-only admission
// oracles. PR #1432 is draft. RED means the implementation has not landed.
// These inputs are controlled lifecycle observations, never authenticated Host
// messages, signed-app events, or evidence of native Destroyed/AppleEvent Quit.
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const source = readFileSync(new URL("./app.ts", import.meta.url), "utf8");

function sourceRegion(begin: string, end: string): string {
  const from = source.indexOf(begin);
  const through = source.indexOf(end, from);
  if (from < 0 || through <= from)
    throw new Error("GH451 source owner changed; re-review the source oracle");
  return source.slice(from, through);
}

// Execute the actual production quit/veto/LastWindowClosed bodies. All
// external lifecycle events are separately supplied test inputs.
const implementation = new Bun.Transpiler({ loader: "ts" }).transformSync(
  [
    sourceRegion(
      "function emitCancelable(",
      "\n/** Electron event names and application listeners",
    ),
    sourceRegion(
      "function onLastWindowClosed(): void {",
      "\n// One facade attempt",
    ),
    sourceRegion(
      "interface QuitAttempt {",
      "\napiApp.onLastWindowClosed(onLastWindowClosed);",
    ).replaceAll("export function ", "function "),
    sourceRegion(
      "onWindowFactApplied((fact) => {",
      "\nonNativeQuitRequested(() => {",
    ),
  ].join("\n"),
);

function sourceModel() {
  const context = vm.createContext(Object.create(null), {
    codeGeneration: { strings: false, wasm: false },
  });
  vm.runInContext(
    `
const trace = [];
const sourceErrors = [];
let roleGeneration = 1;
let beforeVeto = false;
let willVetoRemaining = 0;
let replacementDuringWill = false;
let retireGenerationDuringWill = false;
let poisonNumericAfterFirstClose = false;
let ready = true;
let terminalCalls = 0;
let rejectTerminal = false;
const pendingRpc = new Map();
const windows = [{
  window: {id: 7, incarnation: 258n},
  generation: 1, documentGeneration: 1,
  host_destroyed: false, pending_close: null, dirty: false,
}];
const stateDefineProperty = Object.defineProperty;
const capturedReflectApply = Reflect.apply;
function stateApply(method, receiver, args) {
  return capturedReflectApply(method, receiver, args);
}
const nativeFacadeBootSelected = true;
const apiApp = {
  isReady: () => ready,
  quit: () => {
    terminalCalls++;
    trace.push("model-terminal-link-request");
    return rejectTerminal
      ? Promise.reject(new Error("controlled Host terminal refusal"))
      : Promise.resolve();
  },
};
function emit(name, event) {
  trace.push(name);
  if (name === "before-quit" && beforeVeto) event.preventDefault();
  if (name === "will-quit" && willVetoRemaining-- > 0)
    event.preventDefault();
  if (name === "will-quit" && replacementDuringWill) {
    replacementDuringWill = false;
    windows.push({
      window: {id: 8, incarnation: 259n},
      generation: roleGeneration, documentGeneration: 1,
      host_destroyed: false, pending_close: null, dirty: false,
    });
  }
  if (name === "will-quit" && retireGenerationDuringWill) {
    retireGenerationDuringWill = false;
    // Test-owned same-turn replacement of the selected role generation.
    // Whether this transition can occur during real AppKit delivery is a
    // separate native qualification gate, never claimed by this source model.
    roleGeneration++;
  }
  return false;
}
function hasListeners(name) { return name === "window-all-closed"; }
function liveWindowSnapshots() {
  return windows.filter(entry => !entry.host_destroyed)
    .map(entry => ({ window: entry.window, host_destroyed: false }));
}
function captureOriginalWindowQuitScope(ref) {
  const member = windows.find(entry =>
    entry.window.id === ref.id &&
    entry.window.incarnation === ref.incarnation &&
    !entry.host_destroyed && entry.generation === roleGeneration);
  if (!member) return undefined;
  const ownedGeneration = member.generation;
  const ownedDocument = member.documentGeneration;
  return {
    window: member.window,
    ownsCurrentGeneration() {
      // Host Destroyed does not retire the app link or its document binding.
      // The production scope also accepts a destroyed/missing tombstone until
      // an actual role/document generation change invalidates its ownership.
      return ownedGeneration === roleGeneration &&
        ownedDocument === member.documentGeneration;
    },
    isCurrentPending(window, sequence) {
      return this.ownsCurrentGeneration() &&
        !member.host_destroyed &&
        window.id === member.window.id &&
        window.incarnation === member.window.incarnation &&
        member.pending_close === sequence;
    },
    dispatchedPendingClose() { return member.pending_close; },
    requestClose() {
      trace.push("model-request-close:" + member.window.id);
      if (member.window.id === 8 && poisonNumericAfterFirstClose) {
        poisonNumericAfterFirstClose = false;
        // Attacker installs an inherited index setter after the first
        // request. The pending second request must remain an own array slot.
        Object.defineProperty(Array.prototype, "1", {
          configurable: true,
          set(_value) {},
        });
      }
      let resolveClose, rejectClose;
      const actual = new Promise((resolve, reject) => {
        resolveClose = resolve; rejectClose = reject;
      });
      pendingRpc.set(member, {resolve: resolveClose, reject: rejectClose, promise: actual});
      return actual;
    },
    failAfterHandoff(error) { sourceErrors.push(String(error)); },
  };
}
function linkError(code, detail) { return new Error(code + ": " + detail); }
function ignoreIfUnawaited(promise) { void promise.catch(() => {}); }
function observeReady() { return Promise.resolve(); }
function onWindowFactApplied(_callback) {}
const app = { quit };
${implementation}
// Explicit test-owned observations. These do not call a real Host or mint
// authenticated WindowFacts; real native acceptance is separately required.
function observeCloseRequested(index, sequence) {
  const member = windows[index];
  const seq = BigInt(sequence);
  member.pending_close = seq;
  const joined = joinOriginalQuitBeforeClose(member.window, seq);
  pendingRpc.get(member)?.resolve({variant: "CloseRequested", close_seq: seq});
  return joined;
}
function observeVetoApplied(index, sequence) {
  const member = windows[index];
  member.pending_close = null;
  noteOriginalQuitVetoApplied(member.window, BigInt(sequence));
}
function observeDestroyed(index) {
  const member = windows[index];
  member.host_destroyed = true;
  noteOriginalQuitWindowDestroyed(member.window);
  if (windows.every(entry => entry.host_destroyed)) onLastWindowClosed();
}
    `,
    context,
    { timeout: 1000 },
  );
  return {
    run<T = unknown>(code: string): T {
      return vm.runInContext(code, context, { timeout: 1000 }) as T;
    },
    read<T>(expression: string): T {
      return JSON.parse(
        vm.runInContext(`JSON.stringify(${expression})`, context, {
          timeout: 1000,
        }),
      ) as T;
    },
  };
}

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
