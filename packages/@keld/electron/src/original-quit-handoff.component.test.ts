// Actual source-owned Promise logic with pure scope/transport inputs. No Host,
// Ready, native document or CloseRequested EVENT is fabricated or authenticated.
// The real BrowserWindow/Host/native composition is a separate root-run gate.
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import vm from "node:vm";

const app = readFileSync(new URL("./app.ts", import.meta.url), "utf8");
const start = app.indexOf("interface QuitAttempt {");
const quitState = app.slice(
  app.indexOf("interface QuitWindow {"),
  app.indexOf("function onLastWindowClosed()"),
);
const end = app.indexOf(
  "\napiApp.onLastWindowClosed(onLastWindowClosed);",
  start,
);
expect(start).toBeGreaterThan(0);
expect(end).toBeGreaterThan(start);
let code = app
  .slice(start, end)
  .replace(
    "export function joinOriginalQuitBeforeClose",
    "function joinOriginalQuitBeforeClose",
  );
const mutation = process.env.KELD_QUIT_HANDOFF_MUTATION;
if (mutation === "omit-handoff-resolve")
  code = code.replace("  attempt.resolve();", "");
if (mutation === "omit-scope-check")
  code = code.replace("asked.scope.isCurrentPending(window, closeSeq)", "true");
if (mutation === "omit-late-fatal")
  code = code.replace(/scope\.failAfterHandoff\([\s\S]*?\);/, "void error;");
if (mutation === "premature-detach")
  code = code.replace(
    "void terminal(attempt).then(",
    "activeQuitAttempt = undefined;\n    void terminal(attempt).then(",
  );
const transpiler = new Bun.Transpiler({ loader: "ts" });
const js = transpiler.transformSync(code);
const quitAfterCloseState = transpiler.transformSync(
  quitState.replace("export function", "function"),
);
const lastWindowClosed = transpiler.transformSync(
  app.slice(
    app.indexOf("function onLastWindowClosed()"),
    app.indexOf("\n// One facade attempt owns"),
  ),
);

function setup() {
  const ctx = vm.createContext(Object.create(null), {
    codeGeneration: { strings: false, wasm: false },
  });
  vm.runInContext(
    `
let beforeCalls=0;
function emit(name) { if (name === "before-quit") beforeCalls++; return false; }
const trace=[], lateErrors=[];
let live=true, closeSeq=3n, finishRpc, failRpc, reported;
const reportedPromise=new Promise(resolve=>{reported=resolve;});
const rpc=new Promise((resolve,reject)=>{finishRpc=resolve;failRpc=reject;});
const selectedWindow={id:7,incarnation:258n};
const scope={window:selectedWindow,
 isCurrentPending(window,seq){return live && window.id===7 && window.incarnation===258n && seq===closeSeq;},
 failAfterHandoff(error){lateErrors.push(error);trace.push('retired-original-link');reported(error);}
};
const reason=new Error('KELD-IPC-006: actual deferred request failure input');
var windows=[selectedWindow], nativeFacadeBootSelected=true, terminalQuits=0;
var getWindowSnapshots=()=>windows.map((window)=>({window,host_destroyed:false}));
var captureOriginalWindowQuitScope=()=>scope;
var apiApp={isReady:()=>true,quit:()=>{trace.push('host-quit');return Promise.resolve();}};
var hasListeners=()=>true, observeReady=()=>Promise.resolve(), ignoreIfUnawaited=(p)=>void p.catch(()=>{}), reportNativeCallbackError=()=>{trace.push('reported');};
scope.dispatchedPendingClose=()=>null;
scope.requestClose=()=>rpc;
${quitAfterCloseState}
${js}
`,
    ctx,
    { timeout: 500 },
  );
  return {
    run(code: string): unknown {
      return vm.runInContext(code, ctx, { timeout: 500 });
    },
    read(code: string): unknown {
      return JSON.parse(
        vm.runInContext(`JSON.stringify(${code})`, ctx, { timeout: 500 }),
      );
    },
  };
}

test("pending handoff keeps exact D2 nested/concurrent Promise sharing", async () => {
  const f = setup();
  const first = f.run("const first=quit(); first");
  expect(f.run("requestQuitAfterBeforeEvent(()=>Promise.resolve())")).toBe(
    first,
  );
  expect(f.read("beforeCalls")).toBe(1);
  f.run("finishRpc({variant:'CloseRequested'})");
  await first;
});

test("witnessed handoff settles before callback while RPC reply is still pending", async () => {
  const f = setup();
  const first = f.run("const first=quit(); first");
  expect(f.run("joinOriginalQuitBeforeClose(selectedWindow,3n)")).toBe(true);
  const second = f.run(
    "const second=requestQuitAfterBeforeEvent(()=>Promise.resolve()); second",
  );
  expect(second).not.toBe(first);
  await first;
  expect(f.read("beforeCalls")).toBe(2);
  f.run("finishRpc({variant:'CloseRequested'})");
  await second;
});

for (const variant of ["AlreadyClosing", "CloseRequested", "Merged"])
  test(`a quit answered ${variant} ends the app with its window, not before`, async () => {
    const f = setup();
    f.run(`${lastWindowClosed}
      emit=(name)=>{trace.push(name);return false;};
      scope.requestClose=()=>Promise.resolve({variant:"${variant}"});`);
    await f.run("quit()");
    expect(f.read("trace")).toEqual(["before-quit"]);
    f.run("windows=[]; onLastWindowClosed()");
    await new Promise<void>((resolve) => setImmediate(resolve));
    expect(f.read("trace")).toEqual([
      "before-quit",
      "will-quit",
      "host-quit",
      "quit",
    ]);
  });

for (const [order, replaced] of [
  ["before", false],
  ["after", false],
  ["before", true],
] as const)
  test(`the last window ${replaced ? "is replaced and" : ""} ends ${order} its AlreadyClosing answer`, async () => {
    const f = setup();
    f.run(`${lastWindowClosed}
      emit=(name)=>{trace.push(name);return false;};
      var answer;
      scope.requestClose=()=>new Promise((resolve)=>{answer=resolve;});`);
    const quitting = f.run("quit()");
    const close = () =>
      f.run(
        `windows=${replaced ? "[{id:8,incarnation:259n}]" : "[]"}; onLastWindowClosed()`,
      );
    // One read of the link can carry the answer and the event, and then the event is
    // handled before anything that waits for the answer.
    f.run('answer({variant:"AlreadyClosing"})');
    if (order === "before") close();
    await quitting;
    if (order === "after") close();
    await new Promise<void>((resolve) => setImmediate(resolve));
    expect(f.read("trace")).toEqual(
      replaced
        ? ["before-quit"]
        : ["before-quit", "will-quit", "host-quit", "quit"],
    );
    expect(f.run("quitAfterClose")).toBeUndefined();
  });

// After a main process restart the window's close can arrive before Ready. It is
// then held, a quit joins it, and the held close joins the same quit once more.
for (const vetoed of [false, true])
  test(`a held close that joins its quit twice ${vetoed ? "and is refused keeps the app" : "ends the app"}`, async () => {
    const f = setup();
    f.run(`${lastWindowClosed}
      emit=(name)=>{trace.push(name);return false;};
      scope.dispatchedPendingClose=()=>3n;`);
    await f.run("quit()");
    f.run("joinOriginalQuitBeforeClose(selectedWindow,3n)");
    if (vetoed) f.run("cancelQuitAfterClose()");
    f.run("windows=[]; onLastWindowClosed()");
    await new Promise<void>((resolve) => setImmediate(resolve));
    expect(f.read("trace")).toEqual(
      vetoed
        ? ["before-quit", "window-all-closed"]
        : ["before-quit", "will-quit", "host-quit", "quit"],
    );
  });

test("a later close of the window or of another one does not inherit a joined quit", async () => {
  for (const other of ["selectedWindow,4n", "{id:8,incarnation:258n},3n"]) {
    const f = setup();
    void f.run("quit()");
    expect(f.run("joinOriginalQuitBeforeClose(selectedWindow,3n)")).toBe(true);
    expect(f.run("joinOriginalQuitBeforeClose(selectedWindow,3n)")).toBe(true);
    expect(f.run(`joinOriginalQuitBeforeClose(${other})`)).toBe(false);
    expect(f.run("joinOriginalQuitBeforeClose(selectedWindow,3n)")).toBe(false);
  }
});

/** Two windows, 7 and 8, each with its own answer and close number 3. */
function setupTwo() {
  const f = setup();
  f.run(`${lastWindowClosed}
    emit=(name)=>{trace.push(name);return false;};
    windows=[selectedWindow,{id:8,incarnation:259n}];
    var answers={}, captureOriginalWindowQuitScope=(window)=>({window,
      isCurrentPending:(ref,seq)=>ref.id===window.id&&seq===3n,
      dispatchedPendingClose:()=>null,
      requestClose:()=>{trace.push('ask '+window.id);return new Promise((resolve,reject)=>{answers[window.id]={resolve,reject};});},
      failAfterHandoff:()=>{trace.push('retired '+window.id);}});
    var closing=(id)=>joinOriginalQuitBeforeClose(windows.find((window)=>window.id===id),3n);
    var closed=(id)=>{windows=windows.filter((window)=>window.id!==id);if(!windows.length)onLastWindowClosed();};`);
  return f;
}

test("a quit asks every window, newest first, and ends the app after the last one", async () => {
  const f = setupTwo();
  const quitting = f.run("quit()");
  expect(f.read("trace")).toEqual(["before-quit", "ask 8", "ask 7"]);
  expect(f.run("closing(8)")).toBe(true);
  await quitting;
  f.run("closed(8)");
  expect(f.run("closing(7)")).toBe(true);
  expect(f.read("trace.length")).toBe(3);
  f.run("closed(7)");
  await new Promise<void>((resolve) => setImmediate(resolve));
  expect(f.read("trace")).toEqual([
    "before-quit",
    "ask 8",
    "ask 7",
    "will-quit",
    "host-quit",
    "quit",
  ]);
});

for (const refusing of [8, 7])
  test(`window ${refusing} of two that refuses keeps the app after both close later`, async () => {
    const f = setupTwo();
    const quitting = f.run("quit()");
    for (const id of [8, 7]) {
      f.run(`closing(${id})`);
      f.run(id === refusing ? "cancelQuitAfterClose()" : `closed(${id})`);
    }
    await quitting;
    f.run(`closing(${refusing}); closed(${refusing})`);
    expect(f.read("trace.slice(3)")).toEqual(["window-all-closed"]);
  });

for (const gone of [true, false])
  test(`a window that cannot be asked ${gone ? "because it is gone does not stop the quit" : "drops the quit and keeps the main process"}`, async () => {
    const f = setupTwo();
    const quitting = f.run("quit()");
    f.run("closing(8); closed(8)");
    await quitting;
    if (gone) f.run("windows=[]");
    f.run("answers[7].reject(reason)");
    await new Promise<void>((resolve) => setImmediate(resolve));
    f.run("windows=[]; onLastWindowClosed()");
    await new Promise<void>((resolve) => setImmediate(resolve));
    expect(f.read("trace.slice(3)")).toEqual(
      gone
        ? ["will-quit", "host-quit", "quit"]
        : ["reported", "window-all-closed"],
    );
  });

test("a window whose page is not ready keeps every window open", async () => {
  const f = setupTwo();
  f.run(`var ready=captureOriginalWindowQuitScope;
    captureOriginalWindowQuitScope=(window)=>window.id===7?undefined:ready(window);`);
  await expect(f.run("quit()")).rejects.toThrow("KELD-COMPAT-012");
  expect(f.read("trace")).toEqual(["before-quit"]);
});

test("unrelated WindowRef, incarnation or close sequence cannot settle an attempt", async () => {
  const f = setup();
  const first = f.run("const first=quit(); first");
  expect(f.run("joinOriginalQuitBeforeClose({id:8,incarnation:258n},3n)")).toBe(
    false,
  );
  expect(f.run("joinOriginalQuitBeforeClose({id:7,incarnation:259n},3n)")).toBe(
    false,
  );
  expect(f.run("joinOriginalQuitBeforeClose(selectedWindow,2n)")).toBe(false);
  expect(f.run("requestQuitAfterBeforeEvent(()=>Promise.resolve())")).toBe(
    first,
  );
  f.run("finishRpc({variant:'CloseRequested'})");
  await first;
});

test("retired scope input and absent handoff scope cannot settle", async () => {
  const f = setup();
  const first = f.run("const first=quit(); live=false; first");
  expect(f.run("joinOriginalQuitBeforeClose(selectedWindow,3n)")).toBe(false);
  expect(f.run("requestQuitAfterBeforeEvent(()=>Promise.resolve())")).toBe(
    first,
  );
  f.run("finishRpc({variant:'CloseRequested'})");
  await first;
  const second = f.run(
    "const second=requestQuitAfterBeforeEvent(()=>rpc); second",
  );
  expect(f.run("joinOriginalQuitBeforeClose(selectedWindow,3n)")).toBe(false);
  await second;
});

test("actual deferred rejection before handoff rejects with the same error and permits fresh attempt", async () => {
  const f = setup();
  const first = f.run("const first=quit(); first");
  f.run("failRpc(reason)");
  await expect(first).rejects.toBe(f.run("reason"));
  expect(f.read("lateErrors.length")).toBe(0);
  const next = f.run("requestQuitAfterBeforeEvent(()=>Promise.resolve())");
  expect(next).not.toBe(first);
  await next;
});

test("actual deferred ERR after handoff reaches fatal owner with identical cause and cannot clear a new attempt", async () => {
  const f = setup();
  const first = f.run("const first=quit(); first");
  f.run("joinOriginalQuitBeforeClose(selectedWindow,3n)");
  await first;
  const next = f.run(
    "let finishNext; const next=requestQuitAfterBeforeEvent(()=>new Promise(resolve=>{finishNext=resolve;})); next",
  );
  f.run("failRpc(reason)");
  expect(await f.run("reportedPromise")).toBe(f.run("reason"));
  expect(f.read("trace")).toEqual(["retired-original-link"]);
  expect(f.run("requestQuitAfterBeforeEvent(()=>Promise.resolve())")).toBe(
    next,
  );
  f.run("finishNext()");
  await next;
});

test("handoff hook is placed before real BrowserWindow close listener dispatch", () => {
  const source = readFileSync(
    new URL("./browser-window.ts", import.meta.url),
    "utf8",
  );
  const begin = source.indexOf("  #nativeClose(close_seq: bigint): void {");
  const hook = source.indexOf(
    "joinOriginalQuitBeforeClose(this.#ref, close_seq);",
    begin,
  );
  const user = source.indexOf('this.emit("close", event);', begin);
  expect(hook).toBeGreaterThan(begin);
  expect(user).toBeGreaterThan(hook);
});

test("actual fatal link method preserves cause and closes its owning link", () => {
  const link = readFileSync(
    new URL("../../api/src/link.ts", import.meta.url),
    "utf8",
  );
  const from = link.indexOf(
    "  retireWindowHandoffFailure(error: Error): void {",
  );
  const to = link.indexOf("\n  /**", from);
  let method = link.slice(from, to);
  if (mutation === "omit-fatal-close")
    method = method.replace("    this.#link.close();", "");
  const ownerCode = `class Owner { #dead; #closed=false; #link; constructor(link){this.#link=link;}
${method}
get error(){return this.#dead;} get closed(){return this.#closed;} }
let closes=0; const owner=new Owner({close(){closes++;}}); const cause=new Error('KELD-IPC-006: deferred'); owner.retireWindowHandoffFailure(cause);
`;
  const ctx = vm.createContext(Object.create(null), {
    codeGeneration: { strings: false, wasm: false },
  });
  vm.runInContext(
    new Bun.Transpiler({ loader: "ts" }).transformSync(ownerCode),
    ctx,
    { timeout: 500 },
  );
  expect(
    vm.runInContext("owner.error===cause && owner.closed && closes===1", ctx),
  ).toBe(true);
});

for (const native of ["0", "1"] as const) {
  test(`actual unqualified source keeps ${native === "1" ? "COMPAT012" : "IPC007"}`, () => {
    const env: Record<string, string | undefined> = {
      ...process.env,
      KELD_NATIVE_WINDOW_FACADE: native,
    };
    delete env.KELD_APP_LINK;
    delete env.BUN_OPTIONS;
    delete env.NODE_OPTIONS;
    const child = Bun.spawnSync({
      cmd: [
        process.execPath,
        "--no-install",
        "--no-env-file",
        fileURLToPath(
          new URL(
            "../fixtures/original_quit_handoff_unqualified.ts",
            import.meta.url,
          ),
        ),
      ],
      env,
      stdout: "pipe",
      stderr: "pipe",
      timeout: 4_000,
    });
    expect(child.exitCode).toBe(0);
    expect(child.stderr.toString()).toBe("");
    expect(child.stdout.toString()).toContain(
      "ORIGINAL_HANDOFF_UNQUALIFIED_REFUSAL_OK",
    );
  });
}

test("will-quit veto after the last admitted close permits a fresh Quit without replay", async () => {
  const f = setupTwo();
  f.run(
    `var vetoWill=true; emit=(name,event)=>{trace.push(name);if(name==="will-quit"&&vetoWill)event.preventDefault();return false;};`,
  );
  const first = f.run("quit()");
  f.run("closing(8); closed(8); closing(7); closed(7)");
  await first;
  await new Promise<void>((resolve) => setImmediate(resolve));
  expect(f.read("trace")).toEqual([
    "before-quit",
    "ask 8",
    "ask 7",
    "will-quit",
  ]);
  f.run("vetoWill=false");
  await f.run("quit()");
  expect(f.read("trace")).toEqual([
    "before-quit",
    "ask 8",
    "ask 7",
    "will-quit",
    "before-quit",
    "will-quit",
    "host-quit",
    "quit",
  ]);
});

test("will-quit replacement census ignores poisoned Array.some", async () => {
  const f = setup();
  f.run(
    `windows=[];emit=(name)=>{trace.push(name);if(name==="will-quit"){windows=[selectedWindow];Array.prototype.some=()=>false;}return false;};`,
  );
  await expect(f.run("quit()") as Promise<void>).rejects.toThrow(
    "KELD-COMPAT-012",
  );
  expect(f.read("trace")).toEqual(["before-quit", "will-quit"]);
});
