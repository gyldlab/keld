// Real original Functions; the early page call must install this actual listener.
const { contextBridge, ipcRenderer } = require("electron");
const unexpected = () => {
  throw new Error("unexpected effectful early-listener call");
};
contextBridge.exposeInMainWorld("electron", {
  request: unexpected,
  registerMsgListener(channel, callback) {
    ipcRenderer.on(channel, (_event, ...args) => callback(...args));
  },
  sendMessage: unexpected,
  listenOnce(channel, callback) {
    ipcRenderer.once(channel, (_event, ...args) => callback(...args));
  },
});
contextBridge.exposeInMainWorld("process", {
  type: process.type,
  versions: process.versions,
});
