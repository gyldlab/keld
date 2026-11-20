// Controlled source-extracted GH451 lifecycle fixture; never an authenticated Host.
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

export function sourceModel() {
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
