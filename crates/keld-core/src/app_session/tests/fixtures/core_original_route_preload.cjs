// Real original-preload registration for the Core/native route fixture.
// Application DATA is outside this fixture; unexpected entry must stay visible.
const { contextBridge } = require("electron");
const unexpected = () => {
  throw new Error("Core route fixture entered an application DATA method");
};
contextBridge.exposeInMainWorld("electron", {
  request: unexpected,
  registerMsgListener: unexpected,
  sendMessage: unexpected,
  listenOnce: unexpected,
});
contextBridge.exposeInMainWorld("process", {
  type: process.type,
  versions: process.versions,
});
