/**
 * `@keld/electron` — Electron module alias target (architecture 04 §3.1).
 *
 * Bundler-side alias (`keld build`) is deferred: `keld build` is not live.
 * Dev module alias: Bun 1.3.14 honors `tsconfig.json` `compilerOptions.paths`
 * (`electron` → this file). `bunfig.toml` `[alias]` is the spec-named file
 * but does not remap runtime `import "electron"` on this Bun version.
 *
 * Main-role `process.*` facts (`type`, `defaultApp`, `versions.electron`) are
 * installed by `./process-facts` at import so `import "electron"` is enough to
 * observe them — they do not wait on kipc. A Host-selected preload may install
 * them earlier through that same module (GH-570 spec T2).
 *
 * GH-565: nine further bindings draw.io's main imports by name link here
 * (`./unsupported-bindings.ts`); each of their members refuses with
 * `KELD-COMPAT-013` naming its owning issue until that slice lands. `ipcMain`
 * arrives with the GH-466 registration slice (PR #1365). Evaluating this module
 * sends no kipc frame.
 */

import { app } from "./app";
import { BrowserWindow } from "./browser-window";
import {
  ELECTRON_VERSION_SHIM,
  installMainProcessFacts,
} from "./process-facts";
import {
  ClipboardItem,
  Menu,
  clipboard,
  dialog,
  nativeImage,
  nativeTheme,
  screen,
  session,
  shell,
} from "./unsupported-bindings";

installMainProcessFacts();

export {
  app,
  BrowserWindow,
  ClipboardItem,
  Menu,
  clipboard,
  dialog,
  nativeImage,
  nativeTheme,
  screen,
  session,
  shell,
};
export { ELECTRON_VERSION_SHIM };
export type {
  BrowserWindowEventMap,
  BrowserWindowOptions,
  CloseEvent,
  WebContents,
  WebContentsEventMap,
  WebPreferences,
} from "./browser-window";
export { isCallError, type KeldCallError } from "./link";
export {
  UNSUPPORTED_MEMBER_CODE,
  UnsupportedMemberError,
  isUnsupportedMemberError,
  type TrackingIssue,
  type UnsupportedKind,
} from "./unsupported";

const electron = {
  app,
  BrowserWindow,
  ClipboardItem,
  Menu,
  clipboard,
  dialog,
  nativeImage,
  nativeTheme,
  screen,
  session,
  shell,
};
export default electron;
