// GH-563 pending witness. Launch this as the entry of an ordinary app through
// the real macOS Host with the native Window facade selected, not as a Bun
// subprocess with a simulated Host and not as an admitted original graph.
// Use a disposable one-window stage with Menu install/activation allowed.
//
// Retain the Host and role logs and the exact launched artifact identity. After
// HELD_MENU_READY, confirm the window is visible and activate "Held Quit" in the
// actual app menu exactly once. Before the deadline require:
// - Host activation diagnostic KELD-COMPAT-054 (ticket GH563), with the owned
//   Quit command and a matching current native menu tree.
// - A later HELD_MENU_SAMPLE with the same role PID, no event, and the same
//   live BrowserWindow, plus an external observation of the same Host and
//   native window still present. The role counters alone cannot establish this.
// No click, another refusal, or samples before the click cannot qualify this
// test. Stop the fixture through the ordinary operator cleanup after capture.
// This is not GH-563 parity; it only witnesses the held state.
import assert from "node:assert/strict";
import { writeSync } from "node:fs";
import { app, BrowserWindow, Menu } from "electron";

assert.equal(process.platform, "darwin");
assert.equal(process.env.KELD_NATIVE_WINDOW_FACADE, "1");
await app.whenReady();

let beforeQuit = 0;
let closed = 0;
let allClosed = 0;
let quitting = 0;
app.on("before-quit", () => {
  beforeQuit++;
});
app.on("will-quit", () => {
  quitting++;
});
app.on("window-all-closed", () => {
  allClosed++;
});
const window = new BrowserWindow({ width: 480, height: 320 });
window.on("closed", () => {
  closed++;
});
Menu.setApplicationMenu(
  Menu.buildFromTemplate([
    {
      label: "Held Quit Test",
      submenu: [{ label: "Held Quit", role: "quit" }],
    },
  ]),
);

const sample = (phase: string): void => {
  writeSync(
    1,
    phase +
      " " +
      JSON.stringify({
        pid: process.pid,
        beforeQuit,
        quitting,
        closed,
        allClosed,
        sameLiveWindow:
          !window.isDestroyed() &&
          BrowserWindow.getAllWindows().length === 1 &&
          BrowserWindow.getAllWindows()[0] === window,
      }) +
      "\n",
  );
};

sample("HELD_MENU_READY");
const timer = setInterval(() => sample("HELD_MENU_SAMPLE"), 250);
setTimeout(() => {
  clearInterval(timer);
  sample("HELD_MENU_DEADLINE");
}, 30000);
