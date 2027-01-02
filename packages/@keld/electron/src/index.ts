/**
 * `@keld/electron` — Electron module alias target (architecture 04 §3.1).
 *
 * The installed `electron` dependency alias and its four subpaths share one
 * synchronous ESM entry. The existing SDK producer emits `dist/index.js` with
 * declared API/KIPC dependencies; the transport remains its own stamped Worker.
 *
 * `process.versions.electron` / `process.type` are installed at import so
 * `import "electron"` is enough to observe them — they do not wait on kipc.
 *
 * GH-565: eight further bindings draw.io's main imports by name link here
 * (`./unsupported-bindings.ts`); each of their members refuses with
 * `KELD-COMPAT-013` naming its owning issue until that slice lands. GH-478's
 * dialog module supplies the async methods and retains its remaining refusals. `ipcMain`
 * arrives with the GH-466 registration slice (PR #1365). Evaluating this module
 * sends no kipc frame.
 */

import "./entry-identity.ts";
import { app } from "./app.ts";
import {
  awaitOriginalIpcWindowCloseVeto,
  BrowserWindow,
  captureOriginalIpcWindowCloseSeq,
  destroyOriginalIpcWindowDocument,
  findIpcSenderContents,
} from "./browser-window.ts";
import { dialog } from "./dialog.ts";
import { Menu, MenuItem } from "./menu.ts";
import { nativeTheme } from "./native-theme.ts";
import { screen } from "./screen.ts";
import { session } from "./session.ts";
import { installIpcMainDelivery, ipcMain } from "./ipc-main.ts";
import {
  app as hostApp,
  registerCompatMainConsumer,
  sendCompatRequest,
} from "@keld/api/internal/app";
import { hostLaunchFacts } from "@keld/kipc";

installIpcMainDelivery({
  register: registerCompatMainConsumer,
  findSender: findIpcSenderContents,
  send: sendCompatRequest,
  captureCloseSeq: captureOriginalIpcWindowCloseSeq,
  awaitCloseVeto: awaitOriginalIpcWindowCloseVeto,
  destroyOriginalDocument: destroyOriginalIpcWindowDocument,
  report(error, source) {
    try {
      if (source) {
        console.error("KELD main IPC delivery failed:", source, error);
      } else {
        console.error("KELD main IPC delivery failed:", error);
      }
    } catch {
      /* diagnostic only */
    }
  },
});
// Electron keeps the main process alive when a promise nobody awaits rejects,
// and prints a warning; Bun ends the process. An application's own listener
// replaces this one. This one runs first, so that it still counts a one-time
// listener added before this import. A throw or awaited rejection in the entry
// module never reaches it, so that still ends the process.
process.prependListener("unhandledRejection", (reason) => {
  if (process.listenerCount("unhandledRejection") > 1) return;
  try {
    console.error("KELD unhandled promise rejection:", reason);
  } catch {
    /* diagnostic only */
  }
});
// Electron also outlives an uncaught exception: it shows the error in a dialog.
// Keld reports it. An application that fails before it is ready still ends. So
// does one whose entry module fails later: Bun gives that failure the origin
// "unhandledRejection", and an ordinary rejection goes to the listener above.
process.prependListener("uncaughtException", (error, origin) => {
  if (process.listenerCount("uncaughtException") > 1) return;
  const running = hostApp.isReady() && origin !== "unhandledRejection";
  try {
    console.error("KELD uncaught exception:", error);
  } catch {
    /* diagnostic only */
  }
  if (!running) process.exit(1);
});
import {
  clipboard,
  ClipboardItem,
  nativeImage,
  shell,
} from "./unsupported-bindings.ts";

// One property owner is shared with the installed pre-entry bootstrap.
import { installMainProcessFacts } from "./process-facts.ts";
export type {
  BrowserWindowEventMap,
  BrowserWindowOptions,
  CloseEvent,
  LoadFileOptions,
  WebContents,
  WebContentsEventMap,
  WebPreferences,
} from "./types/browser-window.ts";
export type {
  MessageBoxOptions,
  MessageBoxResult,
  OpenDialogOptions,
  OpenDialogResult,
  SaveDialogOptions,
  SaveDialogResult,
} from "./types/dialog.ts";
export type {
  IpcMain,
  IpcMainEvent,
  IpcMainListener,
  WebFrameMain,
} from "./types/ipc-main.ts";
export type {
  MenuItemClick,
  MenuItemConstructorOptions,
  MenuItemType,
} from "./types/menu.ts";
export type {
  DefaultSession,
  WebRequestFilter,
  WebRequestListener,
} from "./types/session.ts";
export type { TrackingIssue, UnsupportedKind } from "./types/unsupported.ts";
installMainProcessFacts(
  process,
  hostLaunchFacts?.kind === "local-development"
    ? { resourcesPath: hostLaunchFacts.resourcesRoot }
    : {},
);
export {
  app,
  BrowserWindow,
  ClipboardItem,
  Menu,
  MenuItem,
  clipboard,
  dialog,
  nativeImage,
  nativeTheme,
  screen,
  session,
  shell,
  ipcMain,
};
export { isCallError, type KeldCallError } from "@keld/kipc";
export { ELECTRON_VERSION_SHIM } from "./process-facts.ts";
export {
  UNSUPPORTED_MEMBER_CODE,
  UnsupportedMemberError,
  isUnsupportedMemberError,
} from "./unsupported.ts";

const electron = {
  ipcMain,
  app,
  BrowserWindow,
  ClipboardItem,
  Menu,
  MenuItem,
  clipboard,
  dialog,
  nativeImage,
  nativeTheme,
  screen,
  session,
  shell,
};
export default electron;
