// Actual original private Functions, executed only by native app-call publication.
const { contextBridge, ipcRenderer } = require("electron");
contextBridge.exposeInMainWorld("electron", {
  request() {
    throw new Error("unexpected request in one-way roundtrip fixture");
  },
  registerMsgListener(channel, callback) {
    ipcRenderer.on(channel, (_event, ...args) => callback(...args));
  },
  sendMessage(channel, ...args) {
    ipcRenderer.send(channel, ...args);
  },
  listenOnce(channel, callback) {
    ipcRenderer.once(channel, (_event, ...args) => callback(...args));
  },
});
contextBridge.exposeInMainWorld("process", {
  type: process.type,
  versions: process.versions,
});
