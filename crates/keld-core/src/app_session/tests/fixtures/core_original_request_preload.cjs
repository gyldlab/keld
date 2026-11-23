// Exact original preload Function shape: request -> rendererReq -> mainResp.
// The native original bridge executes this source from the verified graph.
const { contextBridge, ipcRenderer } = require("electron");
let nextRequest = 1;
const pending = new Map();
ipcRenderer.on("mainResp", (_event, response) => {
  if (!response || !Number.isInteger(response.reqId)) {
    throw new Error("original request response has no integer id");
  }
  const pair = pending.get(response.reqId);
  if (!pair) throw new Error("original request response has no live callback");
  pending.delete(response.reqId);
  if (response.error) pair.error(response.msg, response.e);
  else pair.callback(response.data);
});
contextBridge.exposeInMainWorld("electron", {
  request(message, callback, error) {
    if (
      !message ||
      typeof message !== "object" ||
      typeof callback !== "function" ||
      typeof error !== "function"
    ) {
      throw new Error("original request arguments are invalid");
    }
    message.reqId = nextRequest++;
    pending.set(message.reqId, { callback, error });
    ipcRenderer.send("rendererReq", message);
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
