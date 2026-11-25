// Private Core runtime component: real API, Electron, transport and Init.
// The parent owns the synthetic desktop sample and terminal owner ACKs.
import assert from "node:assert/strict";
import { createConnection } from "node:net";
import { createInterface } from "node:readline";
import {
  app as api,
  getDesktopSnapshot,
  getWindowSnapshots,
  preloadRuntimeProcessFacts,
} from "./app.ts";
import {
  hostLaunchFacts,
  nativeFacadeBootSelected,
  runtimeProcessFactsSelected,
} from "@keld/kipc";
import { app } from "../../electron/src/app.ts";

assert.equal(hostLaunchFacts?.schema, 9);
assert(nativeFacadeBootSelected && runtimeProcessFactsSelected);
await preloadRuntimeProcessFacts(process.versions);
await app.whenReady();
assert(api.isReady());
assert.equal(getDesktopSnapshot().primary_id, 17);
assert.deepEqual(getWindowSnapshots(), []);

const control = createConnection({
  host: "127.0.0.1",
  port: Number(process.argv[2]),
});
await new Promise<void>((resolve, reject) => {
  control.once("connect", resolve);
  control.once("error", reject);
});
const lines = createInterface({ input: control });
const events: string[] = [];
let veto = true;
app.on("before-quit", () => events.push("before"));
app.on("will-quit", (event: { preventDefault(): void }) => {
  events.push("will");
  if (veto) event.preventDefault();
});
app.on("quit", (_event, code) => events.push("quit:" + code));
control.write("READY\n");
for await (const command of lines) {
  if (command === "VETO") {
    await app.quit();
    assert.deepEqual(events, ["before", "will"]);
    assert(api.isReady());
    assert.deepEqual(getWindowSnapshots(), []);
    control.write("VETO-SETTLED\n");
  } else if (command === "DENY") {
    await assert.rejects(app.quit());
    assert.deepEqual(events, ["before"]);
    control.end("DENIED\n");
    break;
  } else if (command === "COMMIT") {
    veto = false;
    await app.quit();
    assert.deepEqual(events, ["before", "will", "before", "will", "quit:0"]);
    control.end("ACCEPTED\n");
    break;
  } else {
    throw new Error("unknown test command");
  }
}
lines.close();
// No process.exit, kill, forced Worker close or fabricated Quit response.
console.log("MENU-ONLY-FIXTURE-NATURAL-RETURN");
