import assert from "node:assert/strict";
import { Worker } from "node:worker_threads";
import { app } from "electron";

assert.equal(typeof app, "object");
const worker = new Worker(new URL("./independent-worker.mjs", import.meta.url));
const result = await new Promise((resolve, reject) => {
  let received = false;
  let receivedValue;
  const timer = setTimeout(() => {
    void worker.terminate();
    reject(new Error("Worker realm timed out"));
  }, 5000);
  worker.once("message", (value) => {
    received = true;
    receivedValue = value;
  });
  worker.once("error", (error) => {
    clearTimeout(timer);
    reject(error);
  });
  worker.once("exit", (code) => {
    clearTimeout(timer);
    if (code !== 0) {
      reject(new Error("Worker exit " + code));
    } else if (!received) {
      reject(new Error("Worker exited without a realm observation"));
    } else {
      resolve(receivedValue);
    }
  });
});
assert.equal(result.sameApp, true);
assert.deepEqual(result.keys, [
  "BrowserWindow",
  "ClipboardItem",
  "Menu",
  "MenuItem",
  "app",
  "clipboard",
  "dialog",
  "ipcMain",
  "nativeImage",
  "nativeTheme",
  "screen",
  "session",
  "shell",
]);
console.log("INDEPENDENT_WORKER_REALM");
